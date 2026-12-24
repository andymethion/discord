use livekit::prelude::*;
use livekit::webrtc::audio_source::native::NativeAudioSource;
use livekit::webrtc::prelude::*;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
use std::sync::Arc;
use std::time::Duration;

/// A running voice session on its own thread with a dedicated tokio runtime.
/// Dropping it (or calling `stop`) disconnects from the room.
pub struct VoiceClient {
    stop: Arc<AtomicBool>,
    handle: Option<std::thread::JoinHandle<()>>,
}

impl VoiceClient {
    /// Connects to a LiveKit room and publishes the microphone when
    /// `use_microphone` is set and a capture device is available; otherwise
    /// publishes a silent native track so the plumbing stays testable.
    /// Remote audio plays automatically through the platform audio device.
    pub fn join(url: &str, token: &str, use_microphone: bool) -> Result<Self, String> {
        let stop = Arc::new(AtomicBool::new(false));
        let (ready_tx, ready_rx) = mpsc::channel::<Result<(), String>>();
        let thread_stop = stop.clone();
        let url = url.to_string();
        let token = token.to_string();
        let handle = std::thread::spawn(move || {
            let runtime = match tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
            {
                Ok(runtime) => runtime,
                Err(error) => {
                    let _ = ready_tx.send(Err(format!("runtime: {error}")));
                    return;
                }
            };
            let inner_tx = ready_tx.clone();
            let outcome = runtime.block_on(async move {
                let mut session = connect_room(&url, &token, use_microphone).await?;
                let _ = inner_tx.send(Ok(()));
                session.pump_until_stopped(&thread_stop).await;
                Ok::<(), String>(())
            });
            if let Err(error) = outcome {
                let _ = ready_tx.send(Err(error));
            }
        });
        match ready_rx.recv_timeout(Duration::from_secs(20)) {
            Ok(Ok(())) => Ok(Self {
                stop,
                handle: Some(handle),
            }),
            Ok(Err(error)) => {
                stop.store(true, Ordering::SeqCst);
                let _ = handle.join();
                Err(error)
            }
            Err(_) => {
                stop.store(true, Ordering::SeqCst);
                Err("voice connection timed out".to_string())
            }
        }
    }

    pub fn stop(mut self) {
        self.stop.store(true, Ordering::SeqCst);
        if let Some(handle) = self.handle.take() {
            let _ = handle.join();
        }
    }
}

impl Drop for VoiceClient {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
    }
}

struct RoomSession {
    room: Room,
    _platform_audio: Option<PlatformAudio>,
    events: tokio::sync::mpsc::UnboundedReceiver<RoomEvent>,
    _silence_task: Option<tokio::task::JoinHandle<()>>,
}

impl RoomSession {
    async fn pump_until_stopped(&mut self, stop: &AtomicBool) {
        loop {
            if stop.load(Ordering::SeqCst) {
                return;
            }
            match tokio::time::timeout(Duration::from_millis(200), self.events.recv()).await {
                Ok(Some(_event)) => {}
                Ok(None) => return,
                Err(_) => {}
            }
        }
    }
}

async fn connect_room(url: &str, token: &str, use_microphone: bool) -> Result<RoomSession, String> {
    let platform_audio = if use_microphone {
        PlatformAudio::new().ok()
    } else {
        None
    };
    let (room, events) = Room::connect(url, token, RoomOptions::default())
        .await
        .map_err(|error| format!("connect to LiveKit: {error}"))?;

    let mut silence_task = None;
    if let Some(audio) = &platform_audio {
        let track = LocalAudioTrack::create_audio_track("microphone", audio.rtc_source());
        room.local_participant()
            .publish_track(
                LocalTrack::Audio(track),
                TrackPublishOptions {
                    source: TrackSource::Microphone,
                    ..Default::default()
                },
            )
            .await
            .map_err(|error| format!("publish microphone: {error}"))?;
    } else {
        let source = NativeAudioSource::new(AudioSourceOptions::default(), 48_000, 1, 100);
        let track = LocalAudioTrack::create_audio_track(
            "microphone",
            RtcAudioSource::Native(source.clone()),
        );
        room.local_participant()
            .publish_track(
                LocalTrack::Audio(track),
                TrackPublishOptions {
                    source: TrackSource::Microphone,
                    ..Default::default()
                },
            )
            .await
            .map_err(|error| format!("publish audio track: {error}"))?;
        silence_task = Some(tokio::spawn(async move {
            let mut ticker = tokio::time::interval(Duration::from_millis(10));
            loop {
                ticker.tick().await;
                let frame = livekit::webrtc::audio_frame::AudioFrame::new(48_000, 1, 480);
                if source.capture_frame(&frame).await.is_err() {
                    break;
                }
            }
        }));
    }

    Ok(RoomSession {
        room,
        _platform_audio: platform_audio,
        events,
        _silence_task: silence_task,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine};
    use sha2::{Digest, Sha256};

    fn hmac_sha256(key: &[u8], message: &[u8]) -> Vec<u8> {
        let mut key_block = [0u8; 64];
        if key.len() > 64 {
            let hashed = Sha256::digest(key);
            key_block[..32].copy_from_slice(&hashed);
        } else {
            key_block[..key.len()].copy_from_slice(key);
        }
        let ipad: Vec<u8> = key_block.iter().map(|byte| byte ^ 0x36).collect();
        let opad: Vec<u8> = key_block.iter().map(|byte| byte ^ 0x5c).collect();
        let mut inner = Sha256::new();
        inner.update(&ipad);
        inner.update(message);
        let mut outer = Sha256::new();
        outer.update(&opad);
        outer.update(inner.finalize());
        outer.finalize().to_vec()
    }

    fn mint_dev_token(identity: &str, room: &str) -> String {
        let header = URL_SAFE_NO_PAD.encode(r#"{"alg":"HS256","typ":"JWT"}"#);
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_secs() as i64;
        let payload = URL_SAFE_NO_PAD.encode(format!(
            r#"{{"iss":"devkey","sub":"{identity}","name":"{identity}","iat":{now},"nbf":{now},"exp":{},"video":{{"room":"{room}","roomJoin":true,"canPublish":true,"canSubscribe":true}}}}"#,
            now + 3600
        ));
        let signing_input = format!("{header}.{payload}");
        let signature = URL_SAFE_NO_PAD.encode(hmac_sha256(
            b"local-development-secret-change-me",
            signing_input.as_bytes(),
        ));
        format!("{signing_input}.{signature}")
    }

    #[tokio::test]
    #[ignore = "requires a running LiveKit server (podman compose up -d livekit)"]
    async fn published_audio_is_received_by_another_participant() {
        let url =
            std::env::var("TEST_LIVEKIT_URL").unwrap_or_else(|_| "ws://127.0.0.1:7880".to_string());
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let room_name = format!("test-room-{nanos}");

        let mut publisher = connect_room(&url, &mint_dev_token("publisher", &room_name), false)
            .await
            .unwrap();
        let mut subscriber = connect_room(&url, &mint_dev_token("subscriber", &room_name), false)
            .await
            .unwrap();

        let mut heard_audio = false;
        let deadline = tokio::time::Instant::now() + Duration::from_secs(15);
        while tokio::time::Instant::now() < deadline && !heard_audio {
            tokio::select! {
                event = publisher.events.recv() => { let _ = event; }
                event = subscriber.events.recv() => {
                    if let Some(RoomEvent::TrackSubscribed { track, .. }) = event {
                        if track.kind() == TrackKind::Audio {
                            heard_audio = true;
                        }
                    }
                }
                _ = tokio::time::sleep(Duration::from_millis(200)) => {}
            }
        }
        assert!(heard_audio, "subscriber never received an audio track");
    }
}
