use discord_core::realtime::RealtimeEvent;
use futures_util::{SinkExt, StreamExt};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
use std::time::Duration;
use tokio_tungstenite::tungstenite::client::IntoClientRequest;

pub fn websocket_url(base_url: &str, channel_ids: &[String]) -> String {
    let (scheme, rest) = if let Some(rest) = base_url.strip_prefix("https://") {
        ("wss", rest)
    } else if let Some(rest) = base_url.strip_prefix("http://") {
        ("ws", rest)
    } else {
        ("ws", base_url)
    };
    let rest = rest.trim_end_matches('/');
    format!("{scheme}://{rest}/ws?channels={}", channel_ids.join(","))
}

/// Runs a reconnecting WebSocket listener on a dedicated thread. Incoming
/// events are forwarded through a channel; strings sent on the returned
/// sender are written to the socket (used for typing indicators).
pub fn spawn_listener(
    base_url: String,
    access_token: String,
    channel_ids: Vec<String>,
    stop: std::sync::Arc<AtomicBool>,
) -> (
    mpsc::Receiver<RealtimeEvent>,
    tokio::sync::mpsc::Sender<String>,
    std::thread::JoinHandle<()>,
) {
    let (sender, receiver) = mpsc::channel();
    let (outbound_sender, mut outbound_receiver) = tokio::sync::mpsc::channel::<String>(64);
    let handle = std::thread::spawn(move || {
        let runtime = match tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
        {
            Ok(runtime) => runtime,
            Err(_) => return,
        };
        runtime.block_on(async move {
            while !stop.load(Ordering::SeqCst) {
                let url = websocket_url(&base_url, &channel_ids);
                let mut request = match url.into_client_request() {
                    Ok(request) => request,
                    Err(_) => {
                        tokio::time::sleep(Duration::from_secs(1)).await;
                        continue;
                    }
                };
                if let Ok(value) = format!("Bearer {access_token}").parse() {
                    request.headers_mut().insert("Authorization", value);
                }

                match tokio_tungstenite::connect_async(request).await {
                    Ok((mut socket, _)) => {
                        let resync = RealtimeEvent::connection_resynced(
                            channel_ids.first().map(|id| id.as_str()).unwrap_or_default(),
                        );
                        if sender.send(resync).is_err() {
                            return;
                        }
                        while !stop.load(Ordering::SeqCst) {
                            tokio::select! {
                                incoming = socket.next() => {
                                    match incoming {
                                        Some(Ok(tokio_tungstenite::tungstenite::Message::Text(text))) => {
                                            if let Ok(event) = serde_json::from_str::<RealtimeEvent>(&text) {
                                                if sender.send(event).is_err() {
                                                    return;
                                                }
                                            }
                                        }
                                        Some(Ok(_)) => {}
                                        Some(Err(_)) | None => break,
                                    }
                                }
                                outbound = outbound_receiver.recv() => {
                                    match outbound {
                                        Some(text) => {
                                            if socket.send(tokio_tungstenite::tungstenite::Message::Text(text.into())).await.is_err() {
                                                break;
                                            }
                                        }
                                        None => break,
                                    }
                                }
                            }
                        }
                    }
                    Err(_) => {
                        tokio::time::sleep(Duration::from_secs(1)).await;
                    }
                }
            }
        });
    });
    (receiver, outbound_sender, handle)
}

#[cfg(test)]
mod tests {
    use super::websocket_url;

    #[test]
    fn websocket_url_converts_http_and_appends_channels() {
        assert_eq!(
            websocket_url(
                "http://127.0.0.1:8080",
                &["chan1".to_string(), "chan2".to_string()]
            ),
            "ws://127.0.0.1:8080/ws?channels=chan1,chan2"
        );
        assert_eq!(
            websocket_url("http://192.168.1.10:8080/api/", &["chan1".to_string()]),
            "ws://192.168.1.10:8080/api/ws?channels=chan1"
        );
    }
}
