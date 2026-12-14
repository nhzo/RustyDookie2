//! RustyDookie — Tauri 2 backend.
//!
//! Compiled as a GUI subsystem on Windows (no console flash). Single-instance:
//! a second launch forwards its file argument to the running window via a
//! named mutex + temp activation file, then exits.

#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

use serde::{Deserialize, Serialize};
use std::path::Path;
use tauri::{generate_context, Manager, State};

mod mpv;
mod commands;

// ---------------------------------------------------------------------------
// State
// ---------------------------------------------------------------------------

#[derive(Default)]
pub struct AppState {
    pub player: parking_lot::Mutex<Option<mpv::player::Player>>,
    pub settings: parking_lot::Mutex<Settings>,
    pub playlist: parking_lot::Mutex<Playlist>,
    pub window_handle: parking_lot::Mutex<Option<tauri::WebviewWindow>>,
    /// File path passed via CLI / "Open With" / single-instance activation.
    pub initial_file: parking_lot::Mutex<Option<String>>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct Settings {
    pub volume: f64,
    pub muted: bool,
    pub speed: f64,
    pub hwdec: String,
    pub window_width: Option<i32>,
    pub window_height: Option<i32>,
    pub window_x: Option<i32>,
    pub window_y: Option<i32>,
    pub theme: String,
    pub recent_files: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlaylistItem {
    pub path: String,
    pub name: String,
    pub duration: Option<f64>,
}

#[derive(Default)]
pub struct Playlist {
    pub items: Vec<PlaylistItem>,
    pub index: Option<usize>,
    pub shuffle: bool,
    pub loop_mode: LoopMode,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub enum LoopMode {
    None,
    One,
    All,
}

impl Default for LoopMode {
    fn default() -> Self {
        LoopMode::None
    }
}

impl Settings {
    pub fn theme_list() -> Vec<String> {
        vec![
            "midnight".into(),
            "neon".into(),
            "aurora".into(),
            "void".into(),
            "crimson".into(),
            "emerald".into(),
            "cobalt".into(),
            "amethyst".into(),
            "obsidian".into(),
            "plasma".into(),
            "frost".into(),
            "ember".into(),
            "slate".into(),
            "neon-cyan".into(),
            "deep-space".into(),
        ]
    }
}

// ---------------------------------------------------------------------------
// Entry point
// ---------------------------------------------------------------------------

fn main() {
    let _primary = try_single_instance();

    // Capture the very first file argument (CLI / "Open With" / activation)
    // so the frontend can load it after the window is ready.
    let initial_file: Option<String> = std::env::args().skip(1).find(|a| {
        let p = Path::new(a);
        p.is_file() && is_media(p)
    });

    tauri::Builder::default()
        .manage(AppState {
            initial_file: parking_lot::Mutex::new(initial_file),
            ..Default::default()
        })
        .manage(AppState::default())
        .setup(|app| {
            let window = app.get_webview_window("main").unwrap();
            let state: State<'_, AppState> = app.state();
            *state.window_handle.lock() = Some(window.clone());

            // Restore window size / position.
            let settings = state.settings.lock();
            if let (Some(w), Some(h)) = (settings.window_width, settings.window_height) {
                let _ = window.set_size(tauri::Size::Logical(tauri::LogicalSize {
                    width: w as f64,
                    height: h as f64,
                }));
            }
            if let (Some(x), Some(y)) = (settings.window_x, settings.window_y) {
                let _ = window.set_position(tauri::Position::Logical(tauri::LogicalPosition { x, y }));
            }
            drop(settings);

            // Initialize libmpv player.
            let player = mpv::player::Player::new()
                .map_err(|e| format!("failed to init mpv: {}", e))?;
            state.player.lock().replace(player);

            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::player_loadfile,
            commands::player_playpause,
            commands::player_seek,
            commands::player_volume,
            commands::player_mute,
            commands::player_speed,
            commands::player_fullscreen,
            commands::player_track,
            commands::player_sub_delay,
            commands::player_hwdec,
            commands::player_stop,
            commands::playlist_next,
            commands::playlist_prev,
            commands::playlist_toggle_shuffle,
            commands::playlist_toggle_loop,
            commands::playlist_get,
            commands::playlist_set_index,
            commands::initial_file,
            commands::settings_get,
            commands::settings_set_theme,
            commands::settings_save_window,
            commands::recent_add,
            commands::scan_folder,
            commands::discover_subtitles,
        ])
        .on_window_event(|_window, event| {
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                // Allow close; keep the hook for future minimize-to-tray.
                let _ = api.prevent_close();
            }
        })
        .run(generate_context!())
        .expect("error while running tauri application");
}

/// Try to become the single primary instance. Returns true if we hold the
/// lock (primary), false if another instance is running (secondary).
fn try_single_instance() -> bool {
    #[cfg(windows)]
    {
        use winapi::um::synchapi::{CreateMutexW, WaitForSingleObject, CloseHandle};
        use winapi::um::winbase::INFINITE;
        use std::ffi::OsStr;
        use std::os::windows::ffi::OsStrExt;

        let name: Vec<u16> = OsStr::new("Global\\RustyDookie_SingleInstance_Mutex")
            .encode_wide()
            .chain(Some(0))
            .collect();
        unsafe {
            let mutex = CreateMutexW(std::ptr::null_mut(), 0, name.as_ptr());
            if mutex.is_null() {
                return true;
            }
            let result = WaitForSingleObject(mutex, 0);
            if result == 0 {
                // We own it: primary instance. Keep the mutex alive for the
                // lifetime of the process by leaking it (intentional).
                let _ = Box::into_raw(Box::new(mutex));
                true
            } else {
                // Another instance owns it: secondary. Forward CLI args.
                CloseHandle(mutex);
                forward_to_primary();
                false
            }
        }
    }
    #[cfg(not(windows))]
    {
        true
    }
}

/// Secondary instance: write CLI file paths to a well-known temp file the
/// primary instance picks up, then exit.
fn forward_to_primary() {
    let paths: Vec<String> = std::env::args().skip(1).collect();
    if paths.is_empty() {
        return;
    }
    if let Ok(dir) = std::env::temp_dir().canonicalize() {
        let activation = dir.join("rustydookie_activate.txt");
        let content = paths.join("\n");
        let _ = std::fs::write(&activation, content);
    }
}

// ---------------------------------------------------------------------------
// Helpers (shared)
// ---------------------------------------------------------------------------

pub fn is_media(path: &Path) -> bool {
    matches!(
        path.extension()
            .and_then(|e| e.to_str())
            .unwrap_or("")
            .to_lowercase()
            .as_str(),
        "mkv" | "mp4" | "webm" | "avi" | "mov" | "flv" | "wmv" | "mpg" | "mpeg"
            | "mp3" | "flac" | "opus" | "ogg" | "wav" | "aac" | "m4a" | "wma"
    )
}

pub fn natural_sort(items: &mut Vec<commands::PlaylistItem>) {
    items.sort_by(|a, b| natural_cmp(&a.name, &b.name));
}

fn natural_cmp(a: &str, b: &str) -> std::cmp::Ordering {
    let mut ai = a.chars().peekable();
    let mut bi = b.chars().peekable();
    loop {
        match (ai.peek(), bi.peek()) {
            (Some(ca), Some(cb)) if ca.is_ascii_digit() && cb.is_ascii_digit() => {
                let na: u64 = ai
                    .by_ref()
                    .take_while(|c| c.is_ascii_digit())
                    .collect::<String>()
                    .parse()
                    .unwrap_or(0);
                let nb: u64 = bi
                    .by_ref()
                    .take_while(|c| c.is_ascii_digit())
                    .collect::<String>()
                    .parse()
                    .unwrap_or(0);
                match na.cmp(&nb) {
                    std::cmp::Ordering::Equal => continue,
                    other => return other,
                }
            }
            (Some(_), Some(_)) => {
                let ca = ai.next().unwrap();
                let cb = bi.next().unwrap();
                match ca.cmp(&cb) {
                    std::cmp::Ordering::Equal => continue,
                    other => return other,
                }
            }
            (None, None) => return std::cmp::Ordering::Equal,
            (None, _) => return std::cmp::Ordering::Less,
            (_, None) => return std::cmp::Ordering::Greater,
        }
    }
}
