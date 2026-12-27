use crate::auth::api::AuthUser;
use crate::messages::user_can_read_channel;
use crate::AppState;
use anyhow::Context;
use axum::{
    extract::{
        ws::{Message, WebSocket, WebSocketUpgrade},
        Query, State,
    },
    response::Response,
};
use futures_util::{SinkExt, StreamExt};
use redis::AsyncCommands;
use std::collections::HashSet;
use tokio::sync::broadcast;
use uuid::Uuid;

pub use discord_core::realtime::RealtimeEvent;

pub async fn publish_event(state: &AppState, event: RealtimeEvent) {
    if let Some(connection) = &state.valkey {
        let mut connection = connection.clone();
        let payload = serde_json::to_string(&event).unwrap_or_default();
        match connection
            .publish::<String, String, i64>(format!("channel:{}", event.channel_id), payload)
            .await
        {
            Ok(_) => return,
            Err(error) => {
                tracing::warn!(error = %error, "publish to Valkey failed; falling back to local broadcast");
            }
        }
    }
    let _ = state.events_tx.send(event);
}

pub async fn start_valkey_forwarder(
    client: redis::Client,
    sender: broadcast::Sender<RealtimeEvent>,
) -> anyhow::Result<tokio::task::JoinHandle<()>> {
    let mut pubsub = client
        .get_async_pubsub()
        .await
        .context("connect Valkey pub/sub")?;
    pubsub
        .psubscribe("channel:*")
        .await
        .context("subscribe to Valkey channels")?;
    pubsub
        .psubscribe("presence:*")
        .await
        .context("subscribe to Valkey presence channels")?;

    Ok(tokio::spawn(async move {
        while let Some(message) = pubsub.on_message().next().await {
            if let Ok(payload) = message.get_payload::<String>() {
                if let Ok(event) = serde_json::from_str::<RealtimeEvent>(&payload) {
                    let _ = sender.send(event);
                }
            }
        }
    }))
}

#[derive(Debug, serde::Deserialize)]
pub struct WsQuery {
    pub channels: Option<String>,
}

pub async fn websocket_handler(
    State(state): State<AppState>,
    user: AuthUser,
    ws: WebSocketUpgrade,
    Query(query): Query<WsQuery>,
) -> Response {
    let mut subscribed: HashSet<String> = HashSet::new();
    if let Some(channels) = &query.channels {
        for raw in channels.split(',') {
            if let Ok(channel_id) = Uuid::parse_str(raw.trim()) {
                match user_can_read_channel(&state.pool, channel_id, user.user_id).await {
                    Ok(true) => {
                        subscribed.insert(channel_id.to_string());
                    }
                    Ok(false) => {
                        if crate::conversations::user_is_direct_participant(
                            &state.pool,
                            channel_id,
                            user.user_id,
                        )
                        .await
                        .unwrap_or(false)
                            || crate::groups::user_is_group_participant(
                                &state.pool,
                                channel_id,
                                user.user_id,
                            )
                            .await
                            .unwrap_or(false)
                        {
                            subscribed.insert(channel_id.to_string());
                        }
                    }
                    Err(error) => {
                        tracing::warn!(error = %error, "channel subscription check failed");
                    }
                }
            }
        }
    }

    let presence_servers: HashSet<String> =
        sqlx::query_scalar("SELECT server_id FROM server_members WHERE user_id = $1")
            .bind(user.user_id)
            .fetch_all(&state.pool)
            .await
            .unwrap_or_default()
            .into_iter()
            .map(|server_id: Uuid| server_id.to_string())
            .collect();

    let receiver = state.events_tx.subscribe();
    ws.on_upgrade(move |socket| {
        handle_socket(socket, receiver, subscribed, presence_servers, user, state)
    })
}

fn presence_key(user_id: Uuid, session_id: Uuid) -> String {
    format!("presence:{user_id}:{session_id}")
}

async fn publish_presence(state: &AppState, event: RealtimeEvent) {
    if let Some(connection) = &state.valkey {
        let mut connection = connection.clone();
        let payload = serde_json::to_string(&event).unwrap_or_default();
        match connection
            .publish::<String, String, i64>(format!("presence:{}", event.channel_id), payload)
            .await
        {
            Ok(_) => return,
            Err(error) => {
                tracing::warn!(error = %error, "publish presence to Valkey failed; falling back to local broadcast");
            }
        }
    }
    let _ = state.events_tx.send(event);
}

async fn mark_presence_online(
    state: &AppState,
    user: &AuthUser,
    presence_servers: &HashSet<String>,
    key: &str,
) {
    let Some(connection) = &state.valkey else {
        return;
    };
    let mut connection = connection.clone();
    let pattern = format!("presence:{}:*", user.user_id);
    let existing: Vec<String> = connection.keys(pattern).await.unwrap_or_default();
    let was_offline = existing.is_empty();
    let _ = connection.set_ex::<_, _, i64>(key, "online", 45).await;
    if was_offline {
        for server_id in presence_servers {
            publish_presence(
                state,
                RealtimeEvent::presence_online(server_id, &user.user_id.to_string()),
            )
            .await;
        }
    }
}

async fn mark_presence_offline(
    state: &AppState,
    user: &AuthUser,
    presence_servers: &HashSet<String>,
    key: &str,
) {
    let Some(connection) = &state.valkey else {
        return;
    };
    let mut connection = connection.clone();
    let _ = connection.del::<_, i64>(key).await;
    let pattern = format!("presence:{}:*", user.user_id);
    let remaining: Vec<String> = connection.keys(pattern).await.unwrap_or_default();
    if remaining.is_empty() {
        for server_id in presence_servers {
            publish_presence(
                state,
                RealtimeEvent::presence_offline(server_id, &user.user_id.to_string()),
            )
            .await;
        }
    }
}

/// (server_id, user_id) pairs for members currently marked online.
fn online_member_pairs(
    members: &[(Uuid, Uuid)],
    online_users: &HashSet<Uuid>,
) -> Vec<(Uuid, Uuid)> {
    members
        .iter()
        .filter(|(_, user_id)| online_users.contains(user_id))
        .copied()
        .collect()
}

/// Members of the given servers who currently hold a Valkey presence key.
async fn snapshot_online_members(
    state: &AppState,
    presence_servers: &HashSet<String>,
) -> Vec<(String, String)> {
    let Some(connection) = &state.valkey else {
        return Vec::new();
    };
    let server_ids: Vec<Uuid> = presence_servers
        .iter()
        .filter_map(|id| Uuid::parse_str(id).ok())
        .collect();
    if server_ids.is_empty() {
        return Vec::new();
    }
    let members: Vec<(Uuid, Uuid)> =
        sqlx::query_as("SELECT server_id, user_id FROM server_members WHERE server_id = ANY($1)")
            .bind(&server_ids)
            .fetch_all(&state.pool)
            .await
            .unwrap_or_default();
    let mut connection = connection.clone();
    let mut online_users: HashSet<Uuid> = HashSet::new();
    let mut seen: HashSet<Uuid> = HashSet::new();
    for (_, user_id) in &members {
        if seen.insert(*user_id) {
            let keys: Vec<String> = connection
                .keys(format!("presence:{user_id}:*"))
                .await
                .unwrap_or_default();
            if !keys.is_empty() {
                online_users.insert(*user_id);
            }
        }
    }
    online_member_pairs(&members, &online_users)
        .into_iter()
        .map(|(server_id, user_id)| (server_id.to_string(), user_id.to_string()))
        .collect()
}

async fn handle_socket(
    socket: WebSocket,
    mut receiver: broadcast::Receiver<RealtimeEvent>,
    subscribed: HashSet<String>,
    presence_servers: HashSet<String>,
    user: AuthUser,
    state: AppState,
) {
    let (mut sender, mut incoming) = socket.split();
    let key = presence_key(user.user_id, user.session_id);
    mark_presence_online(&state, &user, &presence_servers, &key).await;

    // Snapshot: tell the newcomer who is already online in their servers.
    let mut snapshot_failed = false;
    for (server_id, member_id) in snapshot_online_members(&state, &presence_servers).await {
        if member_id == user.user_id.to_string() {
            continue;
        }
        let event = RealtimeEvent::presence_online(&server_id, &member_id);
        if let Ok(text) = serde_json::to_string(&event) {
            if sender.send(Message::Text(text.into())).await.is_err() {
                snapshot_failed = true;
                break;
            }
        }
    }

    let mut heartbeat = tokio::time::interval(std::time::Duration::from_secs(15));

    if !snapshot_failed {
        loop {
            tokio::select! {
                _ = heartbeat.tick() => {
                    if let Some(connection) = &state.valkey {
                        let mut connection = connection.clone();
                        let _ = connection.set_ex::<_, _, i64>(&key, "online", 45).await;
                    }
                }
                event = receiver.recv() => {
                    match event {
                        Ok(event) => {
                            let is_presence = event.event_type.starts_with("presence.");
                            if subscribed.contains(&event.channel_id)
                                || (is_presence && presence_servers.contains(&event.channel_id))
                            {
                                if let Ok(text) = serde_json::to_string(&event) {
                                    if sender.send(Message::Text(text.into())).await.is_err() {
                                        break;
                                    }
                                }
                            }
                        }
                        Err(broadcast::error::RecvError::Lagged(skipped)) => {
                            tracing::warn!(skipped, "websocket client lagged behind realtime events");
                            break;
                        }
                        Err(broadcast::error::RecvError::Closed) => break,
                    }
                }
                incoming_message = incoming.next() => {
                    match incoming_message {
                        Some(Ok(Message::Text(text))) => {
                            if let Ok(event) = serde_json::from_str::<RealtimeEvent>(&text) {
                                if event.event_type == "typing.start" && subscribed.contains(&event.channel_id) {
                                    publish_event(&state, event).await;
                                }
                            }
                        }
                        Some(Ok(Message::Close(_))) | None => break,
                        Some(Ok(_)) => {}
                        Some(Err(_)) => break,
                    }
                }
            }
        }
    }
    mark_presence_offline(&state, &user, &presence_servers, &key).await;
}

#[cfg(test)]
mod tests {
    use super::{online_member_pairs, presence_key, RealtimeEvent};
    use discord_core::messages::MessageSummary;
    use uuid::Uuid;

    #[test]
    fn presence_key_scopes_user_and_session() {
        let user_id = Uuid::nil();
        let session_id = Uuid::nil();

        assert_eq!(
            presence_key(user_id, session_id),
            "presence:00000000-0000-0000-0000-000000000000:00000000-0000-0000-0000-000000000000"
        );
    }

    #[test]
    fn online_snapshot_pairs_filter_to_online_members() {
        let s1 = Uuid::from_u128(1);
        let s2 = Uuid::from_u128(2);
        let alice = Uuid::from_u128(10);
        let bob = Uuid::from_u128(11);
        let carol = Uuid::from_u128(12);
        let members = vec![(s1, alice), (s1, bob), (s2, bob), (s2, carol)];
        let online: std::collections::HashSet<Uuid> = [alice, carol].into_iter().collect();
        assert_eq!(
            online_member_pairs(&members, &online),
            vec![(s1, alice), (s2, carol)]
        );
        assert!(online_member_pairs(&members, &std::collections::HashSet::new()).is_empty());
    }

    #[test]
    fn message_created_event_round_trips_as_json() {
        let event = RealtimeEvent::message_created(MessageSummary {
            id: "msg1".to_string(),
            channel_id: "chan1".to_string(),
            author_id: "user1".to_string(),
            body: "hello".to_string(),
            created_at_ms: 123,
            edited_at_ms: None,
            attachment_ids: Vec::new(),
            reply_to_id: None,
            webhook_name: None,
        });

        let json = serde_json::to_string(&event).unwrap();
        let parsed: RealtimeEvent = serde_json::from_str(&json).unwrap();

        assert_eq!(parsed.event_type, "message.created");
        assert_eq!(parsed.channel_id, "chan1");
        assert_eq!(parsed.author_id.as_deref(), Some("user1"));
        assert_eq!(parsed.message.unwrap().body, "hello");
    }
}
