//! High-level libmpv player handle.
//!
//! Owns one `mpv_handle`, exposes the commands and properties RustyDookie
//! drives from the frontend (loadfile, play/pause, seek, volume, tracks,
//! speed, fullscreen, hwdec, etc.) plus an event loop that forwards
//! mpv events to consumers via a channel.

use crate::mpv::*;
use std::ffi::CStr;
use std::os::raw::c_char;
use std::ptr;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread;

// ---------------------------------------------------------------------------
// Public events forwarded to the frontend
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, serde::Serialize)]
#[serde(tag = "event", content = "data")]
pub enum PlayerEvent {
    StartFile { filename: String },
    EndFile { reason: String },
    FileLoaded,
    Tick { time_pos: f64, duration: f64 },
    PropertyChange { name: String, value: serde_json::Value },
    TracksChanged,
    ChapterChange,
    Seek {},
    PlaybackRestart {},
    Log { level: String, text: String },
}

// ---------------------------------------------------------------------------
// Player
// ---------------------------------------------------------------------------

pub struct Player {
    handle: *mut mpv_handle,
    _event_thread: Option<std::thread::JoinHandle<()>>,
    event_tx: std::sync::mpsc::Sender<PlayerEvent>,
    event_rx: std::sync::mpsc::Receiver<PlayerEvent>,
    closed: Arc<AtomicBool>,
    render_ctx: parking_lot::Mutex<Option<RenderContext>>,
}

impl Player {
    /// Create and initialize an mpv instance with sane defaults for a
    /// media player: hardware decoding, quiet terminal, no config file.
    pub fn new() -> Result<Self, String> {
        unsafe {
            let handle = mpv_create()?;
            if handle.is_null() {
                return Err("mpv_create returned null".into());
            }

            // Core options
            mpv_set_option_string(handle, "terminal", "no");
            mpv_set_option_string(handle, "msg-level", "all=v");
            mpv_set_option_string(handle, "force-window", "yes");
            mpv_set_option_string(handle, "idle", "yes");
            mpv_set_option_string(handle, "hwdec", "auto-safe");
            mpv_set_option_string(handle, "hr-seek", "yes");
            mpv_set_option_string(handle, "force-media-title", "no");
            mpv_set_option_string(handle, "keep-open", "yes");
            mpv_set_option_string(handle, "keep-open-pause", "yes");
            mpv_set_option_string(handle, "sub-auto", "fuzzy");
            mpv_set_option_string(handle, "sub-codepage", "utf8");

            let rc = mpv_initialize(handle);
            if rc < 0 {
                mpv_terminate_destroy(handle);
                return Err(format!("mpv_initialize failed: {}", rc));
            }

            let (event_tx, event_rx) = std::sync::mpsc::channel();
            let closed = Arc::new(AtomicBool::new(false));

            // Observe key properties so we can push changes to the frontend.
            macro_rules! observe {
        ($id:expr, $name:expr, $fmt:expr) => {{
            let r = mpv_observe_property(handle, $id, $name, $fmt);
            if r < 0 {
                eprintln!("[rustydookie] failed to observe property {} (code {})", $name, r);
            }
        }}
    }

            observe!(1, "time-pos", mpv_format::MPV_FORMAT_DOUBLE);
            observe!(2, "duration", mpv_format::MPV_FORMAT_DOUBLE);
            observe!(3, "pause", mpv_format::MPV_FORMAT_FLAG);
            observe!(4, "volume", mpv_format::MPV_FORMAT_DOUBLE);
            observe!(5, "mute", mpv_format::MPV_FORMAT_FLAG);
            observe!(6, "speed", mpv_format::MPV_FORMAT_DOUBLE);
            observe!(7, "fullscreen", mpv_format::MPV_FORMAT_FLAG);
            observe!(8, "filename", mpv_format::MPV_FORMAT_STRING);
            observe!(9, "track-list", mpv_format::MPV_FORMAT_NODE);
            observe!(10, "current-tracks", mpv_format::MPV_FORMAT_NODE);
            observe!(11, "chapter-list", mpv_format::MPV_FORMAT_NODE);

            // Event thread.
            let closed_c = closed.clone();
            let tx = event_tx.clone();
            let h = handle;
            let event_thread = thread::spawn(move || {
                event_loop(h, tx, closed_c);
            });

            Ok(Player {
                handle,
                _event_thread: Some(event_thread),
                event_tx,
                event_rx,
                closed,
                render_ctx: parking_lot::Mutex::new(None),
            })
        }
    }

    /// Load a file (clears playlist, plays immediately).
    pub fn loadfile(&self, path: &str, replace: bool) -> Result<(), String> {
        let action = if replace { "replace" } else { "append-play" };
        let cmd = format!("loadfile {} {}", path, action);
        let rc = unsafe { mpv_command_string(self.handle, &cmd) };
        if rc < 0 {
            return Err(format!("loadfile failed: {}", rc));
        }
        Ok(())
    }

    pub fn playpause(&self) -> Result<(), String> {
        let rc = unsafe { mpv_command_string(self.handle, "cycle pause") };
        if rc < 0 {
            return Err(format!("pause failed: {}", rc));
        }
        Ok(())
    }

    pub fn set_pause(&self, pause: bool) -> Result<(), String> {
        let v = if pause { "yes" } else { "no" };
        let rc = unsafe { mpv_set_property_string(self.handle, "pause", v) };
        if rc < 0 {
            return Err(format!("set pause failed: {}", rc));
        }
        Ok(())
    }

    pub fn stop(&self) -> Result<(), String> {
        let rc = unsafe { mpv_command_string(self.handle, "stop") };
        if rc < 0 {
            return Err(format!("stop failed: {}", rc));
        }
        Ok(())
    }

    pub fn seek(&self, seconds: f64, absolute: bool) -> Result<(), String> {
        let mode = if absolute { "absolute" } else { "relative" };
        let cmd = format!("seek {} {}", seconds, mode);
        let rc = unsafe { mpv_command_string(self.handle, &cmd) };
        if rc < 0 {
            return Err(format!("seek failed: {}", rc));
        }
        Ok(())
    }

    pub fn set_volume(&self, volume: f64) -> Result<(), String> {
        let rc = unsafe {
            mpv_set_property(
                self.handle,
                "volume",
                mpv_format::MPV_FORMAT_DOUBLE,
                volume,
            )
        };
        if rc < 0 {
            return Err(format!("set volume failed: {}", rc));
        }
        Ok(())
    }

    pub fn set_mute(&self, mute: bool) -> Result<(), String> {
        let v = if mute { "yes" } else { "no" };
        let rc = unsafe { mpv_set_property_string(self.handle, "mute", v) };
        if rc < 0 {
            return Err(format!("set mute failed: {}", rc));
        }
        Ok(())
    }

    pub fn set_speed(&self, speed: f64) -> Result<(), String> {
        let rc = unsafe {
            mpv_set_property(
                self.handle,
                "speed",
                mpv_format::MPV_FORMAT_DOUBLE,
                speed,
            )
        };
        if rc < 0 {
            return Err(format!("set speed failed: {}", rc));
        }
        Ok(())
    }

    pub fn set_fullscreen(&self, fullscreen: bool) -> Result<(), String> {
        let v = if fullscreen { "yes" } else { "no" };
        let rc = unsafe { mpv_set_property_string(self.handle, "fullscreen", v) };
        if rc < 0 {
            return Err(format!("set fullscreen failed: {}", rc));
        }
        Ok(())
    }

    pub fn cycle_fullscreen(&self) -> Result<(), String> {
        let rc = unsafe { mpv_command_string(self.handle, "cycle fullscreen") };
        if rc < 0 {
            return Err(format!("cycle fullscreen failed: {}", rc));
        }
        Ok(())
    }

    pub fn set_property_string(&self, name: &str, value: &str) -> Result<(), String> {
        let rc = unsafe { mpv_set_property_string(self.handle, name, value) };
        if rc < 0 {
            return Err(format!("set_property {} failed: {}", name, rc));
        }
        Ok(())
    }

    pub fn get_property_string(&self, name: &str) -> Option<String> {
        unsafe { mpv_get_property_string(self.handle, name) }
    }

    pub fn set_track(&self, track_type: &str, id: i64) -> Result<(), String> {
        let cmd = format!("set {}-track {}", track_type, id);
        let rc = unsafe { mpv_command_string(self.handle, &cmd) };
        if rc < 0 {
            return Err(format!("set track failed: {}", rc));
        }
        Ok(())
    }

    pub fn set_sub_delay(&self, delay: f64) -> Result<(), String> {
        let rc = unsafe {
            mpv_set_property(
                self.handle,
                "sub-delay",
                mpv_format::MPV_FORMAT_DOUBLE,
                delay,
            )
        };
        if rc < 0 {
            return Err(format!("set sub-delay failed: {}", rc));
        }
        Ok(())
    }

    pub fn set_hwdec(&self, hwdec: &str) -> Result<(), String> {
        let rc = unsafe { mpv_set_property_string(self.handle, "hwdec", hwdec) };
        if rc < 0 {
            return Err(format!("set hwdec failed: {}", rc));
        }
        Ok(())
    }

    pub fn get_time_pos(&self) -> Option<f64> {
        unsafe {
            mpv_get_property::<f64>(self.handle, "time-pos", mpv_format::MPV_FORMAT_DOUBLE).ok()
        }
    }

    pub fn get_duration(&self) -> Option<f64> {
        unsafe {
            mpv_get_property::<f64>(self.handle, "duration", mpv_format::MPV_FORMAT_DOUBLE).ok()
        }
    }

    pub fn get_pause(&self) -> Option<bool> {
        unsafe {
            mpv_get_property::<i32>(self.handle, "pause", mpv_format::MPV_FORMAT_FLAG)
                .ok()
                .map(|v| v != 0)
        }
    }

    pub fn get_volume(&self) -> Option<f64> {
        unsafe {
            mpv_get_property::<f64>(self.handle, "volume", mpv_format::MPV_FORMAT_DOUBLE).ok()
        }
    }

    pub fn get_speed(&self) -> Option<f64> {
        unsafe {
            mpv_get_property::<f64>(self.handle, "speed", mpv_format::MPV_FORMAT_DOUBLE).ok()
        }
    }

    pub fn get_filename(&self) -> Option<String> {
        unsafe { mpv_get_property_string(self.handle, "filename") }
    }

    pub fn wakeup(&self) {
        unsafe { mpv_wakeup(self.handle) };
    }

    /// Receiver for events forwarded from the mpv event thread.
    pub fn event_receiver(&self) -> &std::sync::mpsc::Receiver<PlayerEvent> {
        &self.event_rx
    }

    pub fn sender(&self) -> std::sync::mpsc::Sender<PlayerEvent> {
        self.event_tx.clone()
    }

    pub fn render_ctx(&self) -> &parking_lot::Mutex<Option<RenderContext>> {
        &self.render_ctx
    }

    pub fn handle(&self) -> *mut mpv_handle {
        self.handle
    }
}

impl Drop for Player {
    fn drop(&mut self) {
        self.closed.store(true, Ordering::SeqCst);
        unsafe { mpv_wakeup(self.handle) };
        if let Some(thread) = self._event_thread.take() {
            let _ = thread.join();
        }
        unsafe { mpv_terminate_destroy(self.handle) };
    }
}

// ---------------------------------------------------------------------------
// Event loop
// ---------------------------------------------------------------------------

fn event_loop(handle: *mut mpv_handle, tx: std::sync::mpsc::Sender<PlayerEvent>, closed: Arc<AtomicBool>) {
    while !closed.load(Ordering::SeqCst) {
        let ev = unsafe { mpv_event_wait(handle, 0.1) };
        match ev {
            Some(ev) => {
                let event_id = ev.event_id;
                if let Some(evt) = translate_event(handle, ev) {
                    if tx.send(evt).is_err() {
                        break;
                    }
                }
                match event_id {
                    mpv_event_id::MPV_EVENT_SHUTDOWN => break,
                    _ => {}
                }
            }
            None => {}
        }
    }
}

fn translate_event(_handle: *mut mpv_handle, ev: &mpv_event) -> Option<PlayerEvent> {
    use mpv_event_id::*;
    match ev.event_id {
        MPV_EVENT_START_FILE => {
            let filename = unsafe { mpv_get_property_string(_handle, "filename") }
                .unwrap_or_default();
            Some(PlayerEvent::StartFile { filename })
        }
        MPV_EVENT_END_FILE => {
            let reason_ptr = ev.data as *const c_char;
            let reason = if !reason_ptr.is_null() {
                unsafe { CStr::from_ptr(reason_ptr).to_string_lossy().into_owned() }
            } else {
                "eof".into()
            };
            Some(PlayerEvent::EndFile { reason })
        }
        MPV_EVENT_FILE_LOADED => Some(PlayerEvent::FileLoaded),
        MPV_EVENT_TICK => {
            let time_pos =
                unsafe { mpv_get_property::<f64>(_handle, "time-pos", mpv_format::MPV_FORMAT_DOUBLE).unwrap_or(0.0) };
            let duration = unsafe {
                mpv_get_property::<f64>(_handle, "duration", mpv_format::MPV_FORMAT_DOUBLE).unwrap_or(0.0)
            };
            Some(PlayerEvent::Tick { time_pos, duration })
        }
        MPV_EVENT_PROPERTY_CHANGE => {
            unsafe {
                let name_ptr = ev.data as *const c_char;
                if name_ptr.is_null() {
                    return None;
                }
                let name = CStr::from_ptr(name_ptr).to_string_lossy().into_owned();
                let value =
                    mpv_get_property_string(_handle, &name).map(serde_json::Value::String);
                Some(PlayerEvent::PropertyChange {
                    name,
                    value: value.unwrap_or(serde_json::Value::Null),
                })
            }
        }
        MPV_EVENT_TRACKS_CHANGED => Some(PlayerEvent::TracksChanged),
        MPV_EVENT_SEEK => Some(PlayerEvent::Seek {}),
        MPV_EVENT_PLAYBACK_RESTART => Some(PlayerEvent::PlaybackRestart {}),
        _ => None,
    }
}
