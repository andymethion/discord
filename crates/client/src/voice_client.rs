use livekit::prelude::*;
use livekit::webrtc::audio_source::native::NativeAudioSource;
use livekit::webrtc::prelude::*;
use livekit::webrtc::video_frame::{I420Buffer, VideoFrame, VideoRotation};
use livekit::webrtc::video_source::native::NativeVideoSource;
use std::collections::HashMap;
use std::sync::Mutex;
use tokio_stream::StreamExt;

/// Latest decoded video frame per participant identity ("local" for ours).
pub type VideoFrames = Arc<Mutex<HashMap<String, Arc<gpui::RenderImage>>>>;

/// LiveKit identities (user ids) currently speaking, shared between the
/// session thread and the UI.
pub type SpeakingIdentities = Arc<Mutex<std::collections::HashSet<String>>>;

pub(crate) fn speaking_set_changed(
    previous: &std::collections::HashSet<String>,
    current: &std::collections::HashSet<String>,
) -> bool {
    previous != current
}

pub const CAMERA_WIDTH: u32 = 640;
pub const CAMERA_HEIGHT: u32 = 360;
pub const SCREEN_WIDTH: u32 = 1280;
pub const SCREEN_HEIGHT: u32 = 720;

/// Converts packed RGB24 into the planes of an I420 buffer (BT.601).
pub fn rgb_to_i420_into(buffer: &mut I420Buffer, rgb: &[u8], width: u32, height: u32) {
    let (stride_y, stride_u, stride_v) = buffer.strides();
    let (data_y, data_u, data_v) = buffer.data_mut();
    let at = |x: u32, y: u32| -> (i32, i32, i32) {
        let i = ((y * width + x) * 3) as usize;
        (rgb[i] as i32, rgb[i + 1] as i32, rgb[i + 2] as i32)
    };
    for y in 0..height {
        for x in 0..width {
            let (r, g, b) = at(x, y);
            let yy = (66 * r + 129 * g + 25 * b + 128) >> 8;
            data_y[(y * stride_y + x) as usize] = yy.clamp(0, 255) as u8;
            if x % 2 == 0 && y % 2 == 0 {
                let uu = ((-38 * r - 74 * g + 112 * b + 128) >> 8) + 128;
                let vv = ((112 * r - 94 * g - 18 * b + 128) >> 8) + 128;
                let cy = y / 2;
                let cx = x / 2;
                data_u[(cy * stride_u + cx) as usize] = uu.clamp(0, 255) as u8;
                data_v[(cy * stride_v + cx) as usize] = vv.clamp(0, 255) as u8;
            }
        }
    }
}

/// Converts I420 planes to packed RGBA8.
pub fn i420_to_rgba(
    y_plane: &[u8],
    u_plane: &[u8],
    v_plane: &[u8],
    stride_y: u32,
    stride_u: u32,
    stride_v: u32,
    width: u32,
    height: u32,
) -> Vec<u8> {
    let mut rgba = vec![0u8; (width * height * 4) as usize];
    for y in 0..height {
        for x in 0..width {
            let yy = y_plane[(y * stride_y + x) as usize] as i32;
            let uu = u_plane[((y / 2) * stride_u + x / 2) as usize] as i32 - 128;
            let vv = v_plane[((y / 2) * stride_v + x / 2) as usize] as i32 - 128;
            let r = yy + ((359 * vv) >> 8);
            let g = yy - ((88 * uu + 183 * vv) >> 8);
            let b = yy + ((454 * uu) >> 8);
            let i = ((y * width + x) * 4) as usize;
            rgba[i] = r.clamp(0, 255) as u8;
            rgba[i + 1] = g.clamp(0, 255) as u8;
            rgba[i + 2] = b.clamp(0, 255) as u8;
            rgba[i + 3] = 255;
        }
    }
    rgba
}

fn render_image_from_rgba(
    rgba: Vec<u8>,
    width: u32,
    height: u32,
) -> Option<Arc<gpui::RenderImage>> {
    let buffer = image::ImageBuffer::<image::Rgba<u8>, Vec<u8>>::from_raw(width, height, rgba)?;
    let frame = image::Frame::new(buffer);
    Some(Arc::new(gpui::RenderImage::new(
        smallvec::SmallVec::from_elem(frame, 1),
    )))
}
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc;
use std::sync::Arc;
use std::time::Duration;

/// A running voice session on its own thread with a dedicated tokio runtime.
/// Dropping it (or calling `stop`) disconnects from the room.
pub struct VoiceClient {
    stop: Arc<AtomicBool>,
    handle: Option<std::thread::JoinHandle<()>>,
    frames: VideoFrames,
    mic_muted: Arc<AtomicBool>,
    camera_muted: Arc<AtomicBool>,
    screen_muted: Arc<AtomicBool>,
    speaking: SpeakingIdentities,
    connected: Arc<AtomicBool>,
}

impl VoiceClient {
    /// Connects to a LiveKit room and publishes the microphone when
    /// `use_microphone` is set and a capture device is available; otherwise
    /// publishes a silent native track so the plumbing stays testable.
    /// Remote audio plays automatically through the platform audio device.
    pub fn join(
        url: &str,
        token: &str,
        use_microphone: bool,
        camera: bool,
        screen: bool,
        e2ee_key: Option<Vec<u8>>,
    ) -> Result<Self, String> {
        let stop = Arc::new(AtomicBool::new(false));
        let connected = Arc::new(AtomicBool::new(true));
        let mic_muted = Arc::new(AtomicBool::new(false));
        let camera_muted = Arc::new(AtomicBool::new(false));
        let screen_muted = Arc::new(AtomicBool::new(false));
        let frames: VideoFrames = Arc::new(Mutex::new(HashMap::new()));
        let frames_for_thread = frames.clone();
        let connected_for_thread = connected.clone();
        let mic_muted_for_thread = mic_muted.clone();
        let camera_muted_for_thread = camera_muted.clone();
        let screen_muted_for_thread = screen_muted.clone();
        let (ready_tx, ready_rx) = mpsc::channel::<Result<SpeakingIdentities, String>>();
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
            let frames = frames_for_thread.clone();
            let outcome = runtime.block_on(async move {
                let mut session = connect_room(
                    &url,
                    &token,
                    use_microphone,
                    camera,
                    screen,
                    frames,
                    e2ee_key,
                )
                .await?;
                let _ = inner_tx.send(Ok(session.speaking.clone()));
                session
                    .pump_until_stopped(
                        &thread_stop,
                        &mic_muted_for_thread,
                        &camera_muted_for_thread,
                        &screen_muted_for_thread,
                    )
                    .await;
                connected_for_thread.store(false, Ordering::SeqCst);
                Ok::<(), String>(())
            });
            if let Err(error) = outcome {
                let _ = ready_tx.send(Err(error));
            }
        });
        match ready_rx.recv_timeout(Duration::from_secs(20)) {
            Ok(Ok(speaking)) => Ok(Self {
                stop,
                handle: Some(handle),
                frames,
                mic_muted,
                camera_muted,
                screen_muted,
                speaking,
                connected,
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

    /// Mutes or unmutes the local microphone track in real time; the
    /// session thread applies it on its next loop iteration.
    pub fn set_mic_muted(&self, muted: bool) {
        self.mic_muted.store(muted, Ordering::SeqCst);
    }

    /// Mutes or unmutes the local camera track in real time (no-op when
    /// no camera track was published at join).
    pub fn set_camera_muted(&self, muted: bool) {
        self.camera_muted.store(muted, Ordering::SeqCst);
    }

    /// Mutes or unmutes the local screen-share track in real time (no-op
    /// when no screen track was published at join).
    pub fn set_screen_muted(&self, muted: bool) {
        self.screen_muted.store(muted, Ordering::SeqCst);
    }

    /// False once the session thread has exited (room disconnected).
    pub fn is_connected(&self) -> bool {
        self.connected.load(Ordering::SeqCst)
    }

    /// Snapshot of the identities currently flagged as speaking.
    pub fn speaking_identities(&self) -> std::collections::HashSet<String> {
        self.speaking
            .lock()
            .map(|set| set.clone())
            .unwrap_or_default()
    }

    /// Snapshot of the latest video frame per participant.
    pub fn video_frames(&self) -> Vec<(String, Arc<gpui::RenderImage>)> {
        self.frames
            .lock()
            .map(|map| {
                map.iter()
                    .map(|(id, frame)| (id.clone(), frame.clone()))
                    .collect()
            })
            .unwrap_or_default()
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
    frames: VideoFrames,
    speaking: SpeakingIdentities,
    screen_stop: Arc<AtomicBool>,
    camera_stop: Arc<AtomicBool>,
    camera_source: Option<NativeVideoSource>,
    screen_source: Option<NativeVideoSource>,
    camera_generation: Arc<AtomicU64>,
    screen_generation: Arc<AtomicU64>,
    camera_alive: bool,
    screen_alive: bool,
    _silence_task: Option<tokio::task::JoinHandle<()>>,
    _video_tasks: Vec<tokio::task::JoinHandle<()>>,
}

/// The mute state to apply now, given what was last applied: `None`
/// means the desired state is already in effect.
fn should_restart_capture(
    was_muted: bool,
    now_muted: bool,
    capture_alive: bool,
    has_source: bool,
) -> bool {
    was_muted && !now_muted && !capture_alive && has_source
}

fn mic_mute_to_apply(applied: Option<bool>, desired: bool) -> Option<bool> {
    if applied == Some(desired) {
        None
    } else {
        Some(desired)
    }
}

impl RoomSession {
    async fn pump_until_stopped(
        &mut self,
        stop: &AtomicBool,
        mic_muted: &AtomicBool,
        camera_muted: &AtomicBool,
        screen_muted: &AtomicBool,
    ) {
        let mut applied_mute: Option<bool> = None;
        let mut applied_camera_mute: Option<bool> = None;
        let mut applied_screen_mute: Option<bool> = None;
        loop {
            if stop.load(Ordering::SeqCst) {
                return;
            }
            if let Some(muted) = mic_mute_to_apply(applied_mute, mic_muted.load(Ordering::SeqCst)) {
                for publication in self.room.local_participant().track_publications().values() {
                    let is_audio = publication
                        .track()
                        .is_some_and(|track| matches!(track, LocalTrack::Audio(_)));
                    if is_audio {
                        if muted {
                            publication.mute();
                        } else {
                            publication.unmute();
                        }
                    }
                }
                applied_mute = Some(muted);
            }
            if let Some(muted) =
                mic_mute_to_apply(applied_camera_mute, camera_muted.load(Ordering::SeqCst))
            {
                for publication in self.room.local_participant().track_publications().values() {
                    if publication.source() == TrackSource::Camera {
                        if muted {
                            publication.mute();
                        } else {
                            publication.unmute();
                        }
                    }
                }
                let was_camera_muted = applied_camera_mute == Some(true);
                applied_camera_mute = Some(muted);
                if muted {
                    self.camera_stop.store(true, Ordering::SeqCst);
                    self.camera_alive = false;
                } else if should_restart_capture(
                    was_camera_muted,
                    muted,
                    self.camera_alive,
                    self.camera_source.is_some(),
                ) {
                    self.camera_generation.fetch_add(1, Ordering::SeqCst);
                    self.camera_stop.store(false, Ordering::SeqCst);
                    if let Some(source) = self.camera_source.clone() {
                        self._video_tasks.push(spawn_camera_capture(
                            source,
                            self.frames.clone(),
                            self.camera_stop.clone(),
                            self.camera_generation.clone(),
                        ));
                    }
                    self.camera_alive = true;
                }
            }
            if let Some(muted) =
                mic_mute_to_apply(applied_screen_mute, screen_muted.load(Ordering::SeqCst))
            {
                for publication in self.room.local_participant().track_publications().values() {
                    if publication.source() == TrackSource::Screenshare {
                        if muted {
                            publication.mute();
                        } else {
                            publication.unmute();
                        }
                    }
                }
                let was_screen_muted = applied_screen_mute == Some(true);
                applied_screen_mute = Some(muted);
                if muted {
                    self.screen_stop.store(true, Ordering::SeqCst);
                    self.screen_alive = false;
                }
                #[cfg(feature = "capture")]
                if should_restart_capture(
                    was_screen_muted,
                    muted,
                    self.screen_alive,
                    self.screen_source.is_some(),
                ) {
                    self.screen_generation.fetch_add(1, Ordering::SeqCst);
                    self.screen_stop.store(false, Ordering::SeqCst);
                    if let Some(source) = self.screen_source.clone() {
                        self._video_tasks.push(spawn_screen_capture(
                            source,
                            self.frames.clone(),
                            self.screen_stop.clone(),
                            self.screen_generation.clone(),
                        ));
                    }
                    self.screen_alive = true;
                }
                #[cfg(not(feature = "capture"))]
                let _ = was_screen_muted;
            }
            match tokio::time::timeout(Duration::from_millis(200), self.events.recv()).await {
                Ok(Some(RoomEvent::TrackSubscribed {
                    track: RemoteTrack::Video(video_track),
                    participant,
                    ..
                })) => {
                    let frames = self.frames.clone();
                    let identity = participant.identity().to_string();
                    tokio::spawn(async move {
                        let mut stream =
                            livekit::webrtc::video_stream::native::NativeVideoStream::new(
                                video_track.rtc_track(),
                            );
                        while let Some(frame) = stream.next().await {
                            if let Some(i420) = frame.buffer.as_i420() {
                                let (stride_y, stride_u, stride_v) = i420.strides();
                                let (data_y, data_u, data_v) = i420.data();
                                let rgba = i420_to_rgba(
                                    data_y,
                                    data_u,
                                    data_v,
                                    stride_y,
                                    stride_u,
                                    stride_v,
                                    i420.width(),
                                    i420.height(),
                                );
                                if let Some(image) =
                                    render_image_from_rgba(rgba, i420.width(), i420.height())
                                {
                                    if let Ok(mut map) = frames.lock() {
                                        map.insert(identity.clone(), image);
                                    }
                                }
                            }
                        }
                    });
                }
                Ok(Some(RoomEvent::ActiveSpeakersChanged { speakers })) => {
                    if let Ok(mut speaking) = self.speaking.lock() {
                        *speaking = speakers
                            .iter()
                            .map(|speaker| speaker.identity().to_string())
                            .collect();
                    }
                }
                Ok(Some(_event)) => {}
                Ok(None) => return,
                Err(_) => {}
            }
        }
    }
}

fn spawn_camera_capture(
    source: NativeVideoSource,
    frames: VideoFrames,
    stop: Arc<AtomicBool>,
    generation: Arc<AtomicU64>,
) -> tokio::task::JoinHandle<()> {
    tokio::task::spawn(async move {
        let generation_at_start = generation.load(Ordering::SeqCst);
        let generation = generation.clone();
        let generation_for_capture = generation.clone();
        let capture =
            tokio::task::spawn_blocking(move || -> Option<tokio::sync::mpsc::Receiver<Vec<u8>>> {
                use nokhwa::pixel_format::RgbFormat;
                use nokhwa::utils::{CameraIndex, RequestedFormat, RequestedFormatType};
                let (tx, rx) = tokio::sync::mpsc::channel::<Vec<u8>>(4);
                std::thread::spawn(move || {
                    let mut camera = match nokhwa::Camera::new(
                        CameraIndex::Index(0),
                        RequestedFormat::new::<RgbFormat>(
                            RequestedFormatType::AbsoluteHighestResolution,
                        ),
                    ) {
                        Ok(camera) => camera,
                        Err(_) => return,
                    };
                    while !stop.load(Ordering::SeqCst)
                        && generation_for_capture.load(Ordering::SeqCst) == generation_at_start
                    {
                        match camera.frame() {
                            Ok(buffer) => {
                                if let Ok(image) = buffer.decode_image::<RgbFormat>() {
                                    let resized = image::imageops::resize(
                                        &image,
                                        CAMERA_WIDTH,
                                        CAMERA_HEIGHT,
                                        image::imageops::FilterType::Triangle,
                                    );
                                    if tx.blocking_send(resized.into_raw()).is_err() {
                                        break;
                                    }
                                }
                            }
                            Err(_) => break,
                        }
                    }
                });
                Some(rx)
            })
            .await;
        let mut rx = match capture {
            Ok(Some(rx)) => rx,
            _ => return,
        };
        loop {
            match tokio::time::timeout(Duration::from_millis(100), rx.recv()).await {
                Ok(Some(rgb)) => {
                    if generation.load(Ordering::SeqCst) != generation_at_start {
                        break;
                    }
                    let mut buffer = I420Buffer::new(CAMERA_WIDTH, CAMERA_HEIGHT);
                    rgb_to_i420_into(&mut buffer, &rgb, CAMERA_WIDTH, CAMERA_HEIGHT);
                    let frame = VideoFrame::new(VideoRotation::VideoRotation0, buffer);
                    source.capture_frame(&frame);
                    let rgba: Vec<u8> = rgb
                        .chunks_exact(3)
                        .flat_map(|px| [px[0], px[1], px[2], 255])
                        .collect();
                    if let Some(image) = render_image_from_rgba(rgba, CAMERA_WIDTH, CAMERA_HEIGHT) {
                        if let Ok(mut map) = frames.lock() {
                            map.insert("local".to_string(), image);
                        }
                    }
                }
                Ok(None) => break,
                Err(_) => {
                    if generation.load(Ordering::SeqCst) != generation_at_start {
                        break;
                    }
                    continue;
                }
            }
        }
    })
}

#[cfg(feature = "capture")]
fn spawn_screen_capture(
    source: NativeVideoSource,
    frames: VideoFrames,
    stop: Arc<AtomicBool>,
    generation: Arc<AtomicU64>,
) -> tokio::task::JoinHandle<()> {
    tokio::task::spawn(async move {
        let generation_at_start = generation.load(Ordering::SeqCst);
        let generation = generation.clone();
        let generation_for_capture = generation.clone();
        let capture =
            tokio::task::spawn_blocking(move || -> Option<tokio::sync::mpsc::Receiver<Vec<u8>>> {
                let (tx, rx) = tokio::sync::mpsc::channel::<Vec<u8>>(4);
                std::thread::spawn(move || {
                    let monitor = match xcap::Monitor::all() {
                        Ok(mut monitors) if !monitors.is_empty() => monitors.remove(0),
                        _ => return,
                    };
                    while !stop.load(Ordering::SeqCst)
                        && generation_for_capture.load(Ordering::SeqCst) == generation_at_start
                    {
                        match monitor.capture_image() {
                            Ok(image) => {
                                let resized = image::imageops::resize(
                                    &image,
                                    SCREEN_WIDTH,
                                    SCREEN_HEIGHT,
                                    image::imageops::FilterType::Triangle,
                                );
                                let rgb: Vec<u8> = resized
                                    .pixels()
                                    .flat_map(|px| [px[0], px[1], px[2]])
                                    .collect();
                                if tx.blocking_send(rgb).is_err() {
                                    break;
                                }
                                std::thread::sleep(Duration::from_millis(66));
                            }
                            Err(_) => break,
                        }
                    }
                });
                Some(rx)
            })
            .await;
        let mut rx = match capture {
            Ok(Some(rx)) => rx,
            _ => return,
        };
        loop {
            match tokio::time::timeout(Duration::from_millis(100), rx.recv()).await {
                Ok(Some(rgb)) => {
                    if generation.load(Ordering::SeqCst) != generation_at_start {
                        break;
                    }
                    let mut buffer = I420Buffer::new(SCREEN_WIDTH, SCREEN_HEIGHT);
                    rgb_to_i420_into(&mut buffer, &rgb, SCREEN_WIDTH, SCREEN_HEIGHT);
                    let frame = VideoFrame::new(VideoRotation::VideoRotation0, buffer);
                    source.capture_frame(&frame);
                    let rgba: Vec<u8> = rgb
                        .chunks_exact(3)
                        .flat_map(|px| [px[0], px[1], px[2], 255])
                        .collect();
                    if let Some(image) = render_image_from_rgba(rgba, SCREEN_WIDTH, SCREEN_HEIGHT) {
                        if let Ok(mut map) = frames.lock() {
                            map.insert("local-screen".to_string(), image);
                        }
                    }
                }
                Ok(None) => break,
                Err(_) => {
                    if generation.load(Ordering::SeqCst) != generation_at_start {
                        break;
                    }
                    continue;
                }
            }
        }
    })
}

pub fn e2ee_options(key: Vec<u8>) -> livekit::e2ee::E2eeOptions {
    livekit::e2ee::E2eeOptions {
        encryption_type: livekit::e2ee::EncryptionType::Gcm,
        key_provider: livekit::e2ee::key_provider::KeyProvider::with_shared_key(
            livekit::e2ee::key_provider::KeyProviderOptions::default(),
            key,
        ),
    }
}

/// LiveKit's bundled libwebrtc resolves its PipeWire symbols lazily via
/// `webrtc::InitializePipeWire()` (dlopen of libpipewire-0.3.so.0). The
/// static stubs in libwebrtc.a interpose on every `pw_*` symbol in this
/// binary, including the ones the `pipewire` crate (via xcap) calls, so
/// we must run that loader once before touching xcap or the first
/// `pw_init` call jumps through a null pointer.
#[cfg(all(feature = "capture", target_os = "linux"))]
fn initialize_webrtc_pipewire() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        extern "C" {
            #[link_name = "_ZN6webrtc18InitializePipeWireEv"]
            fn initialize_pipe_wire() -> bool;
        }
        unsafe {
            let _ = initialize_pipe_wire();
        }
    });
}

async fn connect_room(
    url: &str,
    token: &str,
    use_microphone: bool,
    camera: bool,
    screen: bool,
    frames: VideoFrames,
    e2ee_key: Option<Vec<u8>>,
) -> Result<RoomSession, String> {
    let platform_audio = if use_microphone {
        PlatformAudio::new().ok()
    } else {
        None
    };
    let mut room_options = RoomOptions::default();
    if let Some(key) = e2ee_key {
        room_options.encryption = Some(e2ee_options(key));
    }
    #[allow(deprecated)]
    {
        let _ = &room_options.e2ee;
    }
    let (room, events) = Room::connect(url, token, room_options)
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

    let mut video_tasks = Vec::new();
    let screen_stop = Arc::new(AtomicBool::new(false));
    let camera_stop = Arc::new(AtomicBool::new(false));
    let camera_generation = Arc::new(AtomicU64::new(0));
    let screen_generation = Arc::new(AtomicU64::new(0));
    let mut camera_source: Option<NativeVideoSource> = None;
    let mut screen_source: Option<NativeVideoSource> = None;
    if camera {
        let source = NativeVideoSource::new(
            VideoResolution {
                width: CAMERA_WIDTH,
                height: CAMERA_HEIGHT,
            },
            false,
        );
        let track =
            LocalVideoTrack::create_video_track("camera", RtcVideoSource::Native(source.clone()));
        room.local_participant()
            .publish_track(
                LocalTrack::Video(track),
                TrackPublishOptions {
                    source: TrackSource::Camera,
                    ..Default::default()
                },
            )
            .await
            .map_err(|error| format!("publish camera track: {error}"))?;
        camera_source = Some(source.clone());
        video_tasks.push(spawn_camera_capture(
            source,
            frames.clone(),
            camera_stop.clone(),
            camera_generation.clone(),
        ));
    }
    if screen {
        #[cfg(feature = "capture")]
        {
            #[cfg(target_os = "linux")]
            initialize_webrtc_pipewire();
            let source = NativeVideoSource::new(
                VideoResolution {
                    width: SCREEN_WIDTH,
                    height: SCREEN_HEIGHT,
                },
                true,
            );
            let track = LocalVideoTrack::create_video_track(
                "screen",
                RtcVideoSource::Native(source.clone()),
            );
            room.local_participant()
                .publish_track(
                    LocalTrack::Video(track),
                    TrackPublishOptions {
                        source: TrackSource::Screenshare,
                        ..Default::default()
                    },
                )
                .await
                .map_err(|error| format!("publish screen track: {error}"))?;
            screen_source = Some(source.clone());
            video_tasks.push(spawn_screen_capture(
                source,
                frames.clone(),
                screen_stop.clone(),
                screen_generation.clone(),
            ));
        }
    }

    Ok(RoomSession {
        room,
        _platform_audio: platform_audio,
        events,
        frames,
        speaking: Arc::new(Mutex::new(std::collections::HashSet::new())),
        screen_stop,
        camera_stop,
        camera_alive: camera_source.is_some(),
        screen_alive: screen_source.is_some(),
        camera_source,
        screen_source,
        camera_generation,
        screen_generation,
        _silence_task: silence_task,
        _video_tasks: video_tasks,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine};
    use sha2::{Digest, Sha256};

    #[test]
    fn capture_restart_rules() {
        // Unmuting after a mute-stopped capture restarts it.
        assert!(should_restart_capture(true, false, false, true));
        // Still muted: no restart.
        assert!(!should_restart_capture(true, true, false, true));
        // Capture never stopped: unmute alone is enough.
        assert!(!should_restart_capture(true, false, true, true));
        // No source was ever published: nothing to restart.
        assert!(!should_restart_capture(true, false, false, false));
        // Muting never restarts.
        assert!(!should_restart_capture(false, true, false, true));
    }

    #[test]
    fn speaking_set_change_rules() {
        let set = |ids: &[&str]| -> std::collections::HashSet<String> {
            ids.iter().map(|id| id.to_string()).collect()
        };
        assert!(!speaking_set_changed(&set(&[]), &set(&[])));
        assert!(!speaking_set_changed(&set(&["a", "b"]), &set(&["b", "a"])));
        assert!(speaking_set_changed(&set(&[]), &set(&["a"])));
        assert!(speaking_set_changed(&set(&["a"]), &set(&[])));
        assert!(speaking_set_changed(&set(&["a"]), &set(&["b"])));
    }

    #[test]
    fn mic_mute_application_rules() {
        // Never applied yet: always apply the current desire.
        assert_eq!(mic_mute_to_apply(None, false), Some(false));
        assert_eq!(mic_mute_to_apply(None, true), Some(true));
        // Already applied: nothing to do.
        assert_eq!(mic_mute_to_apply(Some(true), true), None);
        assert_eq!(mic_mute_to_apply(Some(false), false), None);
        // Changed: apply the new desire.
        assert_eq!(mic_mute_to_apply(Some(false), true), Some(true));
        assert_eq!(mic_mute_to_apply(Some(true), false), Some(false));
    }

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

    #[test]
    fn rgb_red_converts_to_expected_i420() {
        let mut buffer = I420Buffer::new(2, 2);
        rgb_to_i420_into(
            &mut buffer,
            &[255, 0, 0, 255, 0, 0, 255, 0, 0, 255, 0, 0],
            2,
            2,
        );
        let (data_y, data_u, data_v) = buffer.data();
        // BT.601 studio-range coefficients used by rgb_to_i420_into.
        assert_eq!(data_y[0], 66);
        assert_eq!(data_u[0], 90);
        assert_eq!(data_v[0], 240);
    }

    #[test]
    fn i420_round_trips_grey() {
        let y = vec![128u8; 4];
        let u = vec![128u8; 1];
        let v = vec![128u8; 1];
        let rgba = i420_to_rgba(&y, &u, &v, 2, 1, 1, 2, 2);
        assert_eq!(
            rgba,
            vec![128, 128, 128, 255, 128, 128, 128, 255, 128, 128, 128, 255, 128, 128, 128, 255]
        );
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

        let mut publisher = connect_room(
            &url,
            &mint_dev_token("publisher", &room_name),
            false,
            false,
            false,
            Arc::new(Mutex::new(HashMap::new())),
            None,
        )
        .await
        .unwrap();
        let subscriber_frames: VideoFrames = Arc::new(Mutex::new(HashMap::new()));
        let mut subscriber = connect_room(
            &url,
            &mint_dev_token("subscriber", &room_name),
            false,
            false,
            false,
            subscriber_frames.clone(),
            None,
        )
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

    #[tokio::test]
    #[ignore = "requires a running LiveKit server (podman compose up -d livekit)"]
    async fn microphone_mute_propagates_to_other_participants() {
        fn remote_audio_muted(room: &Room) -> Option<bool> {
            for participant in room.remote_participants().values() {
                for publication in participant.track_publications().values() {
                    if publication.kind() == TrackKind::Audio {
                        return Some(publication.is_muted());
                    }
                }
            }
            None
        }

        async fn wait_for_mute(
            room: &Room,
            events: &mut tokio::sync::mpsc::UnboundedReceiver<RoomEvent>,
            want: bool,
        ) -> bool {
            let deadline = tokio::time::Instant::now() + Duration::from_secs(15);
            while tokio::time::Instant::now() < deadline {
                if remote_audio_muted(room) == Some(want) {
                    return true;
                }
                let _ = tokio::time::timeout(Duration::from_millis(200), events.recv()).await;
            }
            false
        }

        let url =
            std::env::var("TEST_LIVEKIT_URL").unwrap_or_else(|_| "ws://127.0.0.1:7880".to_string());
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let room_name = format!("test-mute-room-{nanos}");

        let mut publisher = connect_room(
            &url,
            &mint_dev_token("publisher", &room_name),
            false,
            false,
            false,
            Arc::new(Mutex::new(HashMap::new())),
            None,
        )
        .await
        .unwrap();
        let mut subscriber = connect_room(
            &url,
            &mint_dev_token("subscriber", &room_name),
            false,
            false,
            false,
            Arc::new(Mutex::new(HashMap::new())),
            None,
        )
        .await
        .unwrap();

        let mic_muted = Arc::new(AtomicBool::new(false));
        let pump_muted = mic_muted.clone();
        let pump_stop = Arc::new(AtomicBool::new(false));
        let pump_flag = pump_stop.clone();
        let pump_task = tokio::spawn(async move {
            let camera_not_muted = AtomicBool::new(false);
            let screen_not_muted = AtomicBool::new(false);
            publisher
                .pump_until_stopped(
                    &pump_flag,
                    &pump_muted,
                    &camera_not_muted,
                    &screen_not_muted,
                )
                .await;
        });

        assert!(
            wait_for_mute(&subscriber.room, &mut subscriber.events, false).await,
            "subscriber never saw the publisher audio unmuted"
        );
        mic_muted.store(true, Ordering::SeqCst);
        assert!(
            wait_for_mute(&subscriber.room, &mut subscriber.events, true).await,
            "mute did not propagate to the subscriber"
        );
        mic_muted.store(false, Ordering::SeqCst);
        assert!(
            wait_for_mute(&subscriber.room, &mut subscriber.events, false).await,
            "unmute did not propagate to the subscriber"
        );

        pump_stop.store(true, Ordering::SeqCst);
        let _ = pump_task.await;
    }

    #[tokio::test]
    #[ignore = "requires a running LiveKit server (podman compose up -d livekit)"]
    async fn camera_mute_propagates_to_other_participants() {
        fn remote_camera_muted(room: &Room) -> Option<bool> {
            for participant in room.remote_participants().values() {
                for publication in participant.track_publications().values() {
                    if publication.kind() == TrackKind::Video
                        && publication.source() == TrackSource::Camera
                    {
                        return Some(publication.is_muted());
                    }
                }
            }
            None
        }

        async fn wait_for_camera_mute(
            room: &Room,
            events: &mut tokio::sync::mpsc::UnboundedReceiver<RoomEvent>,
            want: bool,
        ) -> bool {
            let deadline = tokio::time::Instant::now() + Duration::from_secs(15);
            while tokio::time::Instant::now() < deadline {
                if remote_camera_muted(room) == Some(want) {
                    return true;
                }
                let _ = tokio::time::timeout(Duration::from_millis(200), events.recv()).await;
            }
            false
        }

        let url =
            std::env::var("TEST_LIVEKIT_URL").unwrap_or_else(|_| "ws://127.0.0.1:7880".to_string());
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let room_name = format!("test-cam-mute-room-{nanos}");

        let mut publisher = connect_room(
            &url,
            &mint_dev_token("publisher", &room_name),
            false,
            true,
            false,
            Arc::new(Mutex::new(HashMap::new())),
            None,
        )
        .await
        .unwrap();
        let mut subscriber = connect_room(
            &url,
            &mint_dev_token("subscriber", &room_name),
            false,
            false,
            false,
            Arc::new(Mutex::new(HashMap::new())),
            None,
        )
        .await
        .unwrap();

        let camera_muted = Arc::new(AtomicBool::new(false));
        let pump_camera_muted = camera_muted.clone();
        let mic_not_muted = Arc::new(AtomicBool::new(false));
        let screen_not_muted = Arc::new(AtomicBool::new(false));
        let pump_stop = Arc::new(AtomicBool::new(false));
        let pump_flag = pump_stop.clone();
        let pump_task = tokio::spawn(async move {
            publisher
                .pump_until_stopped(
                    &pump_flag,
                    &mic_not_muted,
                    &pump_camera_muted,
                    &screen_not_muted,
                )
                .await;
        });

        assert!(
            wait_for_camera_mute(&subscriber.room, &mut subscriber.events, false).await,
            "subscriber never saw the publisher camera unmuted"
        );
        camera_muted.store(true, Ordering::SeqCst);
        assert!(
            wait_for_camera_mute(&subscriber.room, &mut subscriber.events, true).await,
            "camera mute did not propagate to the subscriber"
        );
        camera_muted.store(false, Ordering::SeqCst);
        assert!(
            wait_for_camera_mute(&subscriber.room, &mut subscriber.events, false).await,
            "camera unmute did not propagate to the subscriber"
        );

        pump_stop.store(true, Ordering::SeqCst);
        let _ = pump_task.await;
    }

    #[cfg(feature = "capture")]
    #[tokio::test]
    #[ignore = "requires a running LiveKit server with the client built with the capture feature"]
    async fn screen_mute_propagates_to_other_participants() {
        fn remote_screen_muted(room: &Room) -> Option<bool> {
            for participant in room.remote_participants().values() {
                for publication in participant.track_publications().values() {
                    if publication.kind() == TrackKind::Video
                        && publication.source() == TrackSource::Screenshare
                    {
                        return Some(publication.is_muted());
                    }
                }
            }
            None
        }

        async fn wait_for_screen_mute(
            room: &Room,
            events: &mut tokio::sync::mpsc::UnboundedReceiver<RoomEvent>,
            want: bool,
        ) -> bool {
            let deadline = tokio::time::Instant::now() + Duration::from_secs(15);
            while tokio::time::Instant::now() < deadline {
                if remote_screen_muted(room) == Some(want) {
                    return true;
                }
                let _ = tokio::time::timeout(Duration::from_millis(200), events.recv()).await;
            }
            false
        }

        let url =
            std::env::var("TEST_LIVEKIT_URL").unwrap_or_else(|_| "ws://127.0.0.1:7880".to_string());
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let room_name = format!("test-screen-mute-room-{nanos}");

        let mut publisher = connect_room(
            &url,
            &mint_dev_token("publisher", &room_name),
            false,
            false,
            true,
            Arc::new(Mutex::new(HashMap::new())),
            None,
        )
        .await
        .unwrap();
        let mut subscriber = connect_room(
            &url,
            &mint_dev_token("subscriber", &room_name),
            false,
            false,
            false,
            Arc::new(Mutex::new(HashMap::new())),
            None,
        )
        .await
        .unwrap();

        let screen_muted = Arc::new(AtomicBool::new(false));
        let pump_screen_muted = screen_muted.clone();
        let mic_not_muted = Arc::new(AtomicBool::new(false));
        let camera_not_muted = Arc::new(AtomicBool::new(false));
        let pump_stop = Arc::new(AtomicBool::new(false));
        let pump_flag = pump_stop.clone();
        let pump_task = tokio::spawn(async move {
            publisher
                .pump_until_stopped(
                    &pump_flag,
                    &mic_not_muted,
                    &camera_not_muted,
                    &pump_screen_muted,
                )
                .await;
        });

        assert!(
            wait_for_screen_mute(&subscriber.room, &mut subscriber.events, false).await,
            "subscriber never saw the publisher screen unmuted"
        );
        screen_muted.store(true, Ordering::SeqCst);
        assert!(
            wait_for_screen_mute(&subscriber.room, &mut subscriber.events, true).await,
            "screen mute did not propagate to the subscriber"
        );
        screen_muted.store(false, Ordering::SeqCst);
        assert!(
            wait_for_screen_mute(&subscriber.room, &mut subscriber.events, false).await,
            "screen unmute did not propagate to the subscriber"
        );

        pump_stop.store(true, Ordering::SeqCst);
        let _ = pump_task.await;
    }

    #[tokio::test]
    #[ignore = "requires a running LiveKit server (podman compose up -d livekit)"]
    async fn published_video_is_received_and_decoded() {
        let url =
            std::env::var("TEST_LIVEKIT_URL").unwrap_or_else(|_| "ws://127.0.0.1:7880".to_string());
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let room_name = format!("test-video-room-{nanos}");

        // Publisher: connect manually and push red I420 frames.
        let (pub_room, _pub_events) = Room::connect(
            &url,
            &mint_dev_token("video-publisher", &room_name),
            RoomOptions::default(),
        )
        .await
        .unwrap();
        let source = NativeVideoSource::new(
            VideoResolution {
                width: 160,
                height: 90,
            },
            false,
        );
        let track =
            LocalVideoTrack::create_video_track("camera", RtcVideoSource::Native(source.clone()));
        pub_room
            .local_participant()
            .publish_track(
                LocalTrack::Video(track),
                TrackPublishOptions {
                    source: TrackSource::Camera,
                    ..Default::default()
                },
            )
            .await
            .unwrap();
        let feeder = tokio::spawn(async move {
            loop {
                let mut buffer = I420Buffer::new_black(160, 90);
                let (data_y, _, _) = buffer.data_mut();
                for byte in data_y.iter_mut() {
                    *byte = 76;
                }
                let frame = VideoFrame::new(VideoRotation::VideoRotation0, buffer);
                source.capture_frame(&frame);
                tokio::time::sleep(Duration::from_millis(33)).await;
            }
        });

        // Subscriber: our connect_room pump decodes remote video into frames.
        let frames: VideoFrames = Arc::new(Mutex::new(HashMap::new()));
        let mut subscriber = connect_room(
            &url,
            &mint_dev_token("video-subscriber", &room_name),
            false,
            false,
            false,
            frames.clone(),
            None,
        )
        .await
        .unwrap();

        let pump_stop = Arc::new(AtomicBool::new(false));
        let pump_flag = pump_stop.clone();
        let pump_task = tokio::spawn(async move {
            let not_muted = AtomicBool::new(false);
            let camera_not_muted = AtomicBool::new(false);
            let screen_not_muted = AtomicBool::new(false);
            subscriber
                .pump_until_stopped(&pump_flag, &not_muted, &camera_not_muted, &screen_not_muted)
                .await;
        });

        let deadline = tokio::time::Instant::now() + Duration::from_secs(15);
        let mut received = false;
        while tokio::time::Instant::now() < deadline && !received {
            if frames.lock().map(|map| !map.is_empty()).unwrap_or(false) {
                received = true;
            }
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
        pump_stop.store(true, Ordering::SeqCst);
        let _ = pump_task.await;
        feeder.abort();
        assert!(received, "subscriber never decoded a video frame");
    }
    fn mls_shared_secret() -> Vec<u8> {
        use std::sync::atomic::{AtomicU32, Ordering};
        static COUNTER: AtomicU32 = AtomicU32::new(0);
        let n = COUNTER.fetch_add(1, Ordering::SeqCst);
        let dir = std::env::temp_dir();
        let alice_path = dir.join(format!("discord-e2ee-alice-{n}.db"));
        let bob_path = dir.join(format!("discord-e2ee-bob-{n}.db"));
        let _ = std::fs::remove_file(&alice_path);
        let _ = std::fs::remove_file(&bob_path);

        let alice_provider = crate::mls_keys::MlsProvider::open(&alice_path).unwrap();
        let bob_provider = crate::mls_keys::MlsProvider::open(&bob_path).unwrap();
        let alice_keys = crate::device_keys::generate_device_keys();
        let bob_keys = crate::device_keys::generate_device_keys();
        let (bob_key_package, _) =
            crate::mls_keys::generate_key_package(&bob_provider, "user-bob", &bob_keys).unwrap();
        let (alice_credential, alice_signer) =
            crate::mls_keys::credential_and_signer(&alice_provider, "user-alice", &alice_keys)
                .unwrap();
        let (group_id, welcome, _commit) = crate::mls_session::establish_direct(
            &alice_provider,
            &alice_credential,
            &alice_signer,
            &bob_key_package,
        )
        .unwrap();
        crate::mls_session::join_direct(&bob_provider, &welcome).unwrap();
        let secret = crate::mls_session::export_group_secret(&bob_provider, &group_id).unwrap();
        let _ = std::fs::remove_file(&alice_path);
        let _ = std::fs::remove_file(&bob_path);
        secret
    }

    async fn max_abs_from_room(
        events: &mut tokio::sync::mpsc::UnboundedReceiver<RoomEvent>,
        timeout_secs: u64,
    ) -> i32 {
        use tokio_stream::StreamExt as _;
        let deadline = tokio::time::Instant::now() + Duration::from_secs(timeout_secs);
        let mut max_abs: i32 = 0;
        while tokio::time::Instant::now() < deadline {
            let event = tokio::time::timeout(Duration::from_secs(2), events.recv()).await;
            let Ok(Some(RoomEvent::TrackSubscribed {
                track: RemoteTrack::Audio(audio_track),
                ..
            })) = event
            else {
                continue;
            };
            let mut stream = livekit::webrtc::audio_stream::native::NativeAudioStream::new(
                audio_track.rtc_track(),
                48_000,
                1,
            );
            let stream_deadline = tokio::time::Instant::now() + Duration::from_secs(3);
            while tokio::time::Instant::now() < stream_deadline {
                match tokio::time::timeout(Duration::from_millis(500), stream.next()).await {
                    Ok(Some(frame)) => {
                        for sample in frame.data.iter() {
                            max_abs = max_abs.max(sample.unsigned_abs() as i32);
                        }
                        if max_abs > 1000 {
                            return max_abs;
                        }
                    }
                    _ => break,
                }
            }
        }
        max_abs
    }

    #[tokio::test]
    #[ignore = "requires a running LiveKit server (podman compose up -d livekit)"]
    async fn speaking_set_tracks_remote_tone_publisher() {
        use livekit::webrtc::audio_source::native::NativeAudioSource;

        let url =
            std::env::var("TEST_LIVEKIT_URL").unwrap_or_else(|_| "ws://127.0.0.1:7880".to_string());
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let room_name = format!("test-speaking-room-{nanos}");

        // Tone publisher (no encryption), like the E2EE test's feeder.
        let (pub_room, _pub_events) = Room::connect(
            &url,
            &mint_dev_token("tone-publisher", &room_name),
            RoomOptions::default(),
        )
        .await
        .unwrap();
        let source = NativeAudioSource::new(AudioSourceOptions::default(), 48_000, 1, 100);
        let track = LocalAudioTrack::create_audio_track(
            "microphone",
            RtcAudioSource::Native(source.clone()),
        );
        pub_room
            .local_participant()
            .publish_track(
                LocalTrack::Audio(track),
                TrackPublishOptions {
                    source: TrackSource::Microphone,
                    ..Default::default()
                },
            )
            .await
            .unwrap();
        let feeder = tokio::spawn(async move {
            let mut phase = 0f32;
            loop {
                let mut samples = vec![0i16; 480];
                for sample in samples.iter_mut() {
                    *sample = (phase.sin() * 8000.0) as i16;
                    phase += 2.0 * std::f32::consts::PI * 440.0 / 48_000.0;
                }
                let frame = livekit::webrtc::audio_frame::AudioFrame {
                    data: samples.into(),
                    sample_rate: 48_000,
                    num_channels: 1,
                    samples_per_channel: 480,
                };
                if source.capture_frame(&frame).await.is_err() {
                    break;
                }
            }
        });

        // Subscriber through our own session (its pump maintains the
        // speaking set from ActiveSpeakersChanged events).
        let mut subscriber = connect_room(
            &url,
            &mint_dev_token("active-listener", &room_name),
            false,
            false,
            false,
            Arc::new(Mutex::new(HashMap::new())),
            None,
        )
        .await
        .unwrap();
        let speaking_handle = subscriber.speaking.clone();
        let pump_stop = Arc::new(AtomicBool::new(false));
        let pump_flag = pump_stop.clone();
        let pump_task = tokio::spawn(async move {
            let not_muted = AtomicBool::new(false);
            let camera_not_muted = AtomicBool::new(false);
            let screen_not_muted = AtomicBool::new(false);
            subscriber
                .pump_until_stopped(&pump_flag, &not_muted, &camera_not_muted, &screen_not_muted)
                .await;
        });

        let deadline = tokio::time::Instant::now() + Duration::from_secs(20);
        let mut detected = false;
        while tokio::time::Instant::now() < deadline && !detected {
            if let Ok(set) = speaking_handle.lock() {
                detected = set.contains("tone-publisher");
            }
            if !detected {
                tokio::time::sleep(Duration::from_millis(200)).await;
            }
        }
        pump_stop.store(true, Ordering::SeqCst);
        let _ = pump_task.await;
        feeder.abort();
        assert!(
            detected,
            "subscriber never flagged the tone publisher as speaking"
        );
    }

    #[tokio::test]
    #[ignore = "requires a running LiveKit server (podman compose up -d livekit)"]
    async fn e2ee_audio_decrypts_with_shared_secret_only() {
        use livekit::webrtc::audio_source::native::NativeAudioSource;
        let url =
            std::env::var("TEST_LIVEKIT_URL").unwrap_or_else(|_| "ws://127.0.0.1:7880".to_string());
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let room_name = format!("test-e2ee-room-{nanos}");
        let shared_key = mls_shared_secret();

        async fn publisher(
            url: &str,
            room: &str,
            key: Vec<u8>,
        ) -> (Room, tokio::sync::mpsc::UnboundedReceiver<RoomEvent>) {
            let mut options = RoomOptions::default();
            options.encryption = Some(crate::voice_client::e2ee_options(key));
            #[allow(deprecated)]
            let _ = &options.e2ee;
            let (room_conn, events) =
                Room::connect(url, &mint_dev_token("e2ee-publisher", room), options)
                    .await
                    .unwrap();
            let source = NativeAudioSource::new(AudioSourceOptions::default(), 48_000, 1, 100);
            let track = LocalAudioTrack::create_audio_track(
                "microphone",
                RtcAudioSource::Native(source.clone()),
            );
            room_conn
                .local_participant()
                .publish_track(
                    LocalTrack::Audio(track),
                    TrackPublishOptions {
                        source: TrackSource::Microphone,
                        ..Default::default()
                    },
                )
                .await
                .unwrap();
            tokio::spawn(async move {
                let mut phase = 0f32;
                loop {
                    let mut samples = vec![0i16; 480];
                    for sample in samples.iter_mut() {
                        *sample = (phase.sin() * 8000.0) as i16;
                        phase += 2.0 * std::f32::consts::PI * 440.0 / 48_000.0;
                    }
                    let frame = livekit::webrtc::audio_frame::AudioFrame {
                        data: samples.into(),
                        sample_rate: 48_000,
                        num_channels: 1,
                        samples_per_channel: 480,
                    };
                    if source.capture_frame(&frame).await.is_err() {
                        break;
                    }
                }
            });
            (room_conn, events)
        }

        async fn subscriber(
            url: &str,
            room: &str,
            identity: &str,
            key: Vec<u8>,
        ) -> tokio::sync::mpsc::UnboundedReceiver<RoomEvent> {
            let mut options = RoomOptions::default();
            options.encryption = Some(crate::voice_client::e2ee_options(key));
            #[allow(deprecated)]
            let _ = &options.e2ee;
            let (_room, events) = Room::connect(url, &mint_dev_token(identity, room), options)
                .await
                .unwrap();
            events
        }

        // Correct shared key: the tone comes through.
        let (_pub_room, _pub_events) = publisher(&url, &room_name, shared_key.clone()).await;
        let mut good_events = subscriber(&url, &room_name, "e2ee-good", shared_key.clone()).await;
        let heard = max_abs_from_room(&mut good_events, 10).await;
        assert!(
            heard > 1000,
            "expected audible tone with shared key, got max {heard}"
        );

        // Wrong key: no audible samples.
        let wrong_room = format!("{room_name}-wrong");
        let (_pub_room2, _pub_events2) = publisher(&url, &wrong_room, shared_key.clone()).await;
        let mut bad_events = subscriber(&url, &wrong_room, "e2ee-bad", vec![7u8; 32]).await;
        let heard_wrong = max_abs_from_room(&mut bad_events, 6).await;
        assert!(
            heard_wrong <= 1000,
            "wrong key must not yield audible audio, got max {heard_wrong}"
        );
    }
}
