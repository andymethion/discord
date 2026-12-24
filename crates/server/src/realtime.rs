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
use discord_core::messages::MessageSummary;
use futures_util::{SinkExt, StreamExt};
use redis::AsyncCommands;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use tokio::sync::broadcast;
use uuid::Uuid;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RealtimeEvent {
    #[serde(rename = "type")]
    pub event_type: String,
    pub channel_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub author_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub message: Option<MessageSummary>,
}

impl RealtimeEvent {
    pub fn message_created(message: MessageSummary) -> Self {
        Self {
            event_type: "message.created".to_string(),
            channel_id: message.channel_id.clone(),
            author_id: Some(message.author_id.clone()),
            message: Some(message),
        }
    }

    pub fn typing_start(channel_id: &str, author_id: &str) -> Self {
        Self {
            event_type: "typing.start".to_string(),
            channel_id: channel_id.to_string(),
            author_id: Some(author_id.to_string()),
            message: None,
        }
    }
}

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
                    Ok(false) => {}
                    Err(error) => {
                        tracing::warn!(error = %error, "channel subscription check failed");
                    }
                }
            }
        }
    }

    let receiver = state.events_tx.subscribe();
    ws.on_upgrade(move |socket| handle_socket(socket, receiver, subscribed, state))
}

async fn handle_socket(
    socket: WebSocket,
    mut receiver: broadcast::Receiver<RealtimeEvent>,
    subscribed: HashSet<String>,
    state: AppState,
) {
    let (mut sender, mut incoming) = socket.split();

    loop {
        tokio::select! {
            event = receiver.recv() => {
                match event {
                    Ok(event) => {
                        if subscribed.contains(&event.channel_id) {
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

#[cfg(test)]
mod tests {
    use super::RealtimeEvent;
    use discord_core::messages::MessageSummary;

    #[test]
    fn message_created_event_round_trips_as_json() {
        let event = RealtimeEvent::message_created(MessageSummary {
            id: "msg1".to_string(),
            channel_id: "chan1".to_string(),
            author_id: "user1".to_string(),
            body: "hello".to_string(),
            created_at_ms: 123,
            edited_at_ms: None,
        });

        let json = serde_json::to_string(&event).unwrap();
        let parsed: RealtimeEvent = serde_json::from_str(&json).unwrap();

        assert_eq!(parsed.event_type, "message.created");
        assert_eq!(parsed.channel_id, "chan1");
        assert_eq!(parsed.author_id.as_deref(), Some("user1"));
        assert_eq!(parsed.message.unwrap().body, "hello");
    }
}
