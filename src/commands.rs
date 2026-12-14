//! Tauri command handlers exposed to the frontend.

use crate::{
    is_media, natural_sort, AppState, LoopMode, Playlist, PlaylistItem, Settings,
};
use std::path::Path;
use tauri::State;

// ---------------------------------------------------------------------------
// Player commands
// ---------------------------------------------------------------------------

#[tauri::command]
pub fn player_loadfile(state: State<'_, AppState>, path: String) -> Result<String, String> {
    let p = state.player.lock();
    let player = p.as_ref().ok_or("player not initialized")?;
    player.loadfile(&path, true)?;
    state.settings.lock().recent_files.push(path.clone());
    let mut s = state.settings.lock();
    if s.recent_files.len() > 50 {
        s.recent_files.drain(0..s.recent_files.len() - 50);
    }
    Ok("ok".into())
}

#[tauri::command]
pub fn player_playpause(state: State<'_, AppState>) -> Result<String, String> {
    let p = state.player.lock();
    let player = p.as_ref().ok_or("player not initialized")?;
    player.playpause()?;
    Ok("ok".into())
}

#[tauri::command]
pub fn player_seek(
    state: State<'_, AppState>,
    seconds: f64,
    absolute: bool,
) -> Result<String, String> {
    let p = state.player.lock();
    let player = p.as_ref().ok_or("player not initialized")?;
    player.seek(seconds, absolute)?;
    Ok("ok".into())
}

#[tauri::command]
pub fn player_volume(state: State<'_, AppState>, volume: f64) -> Result<String, String> {
    let p = state.player.lock();
    let player = p.as_ref().ok_or("player not initialized")?;
    player.set_volume(volume)?;
    state.settings.lock().volume = volume;
    Ok("ok".into())
}

#[tauri::command]
pub fn player_mute(state: State<'_, AppState>, mute: bool) -> Result<String, String> {
    let p = state.player.lock();
    let player = p.as_ref().ok_or("player not initialized")?;
    player.set_mute(mute)?;
    state.settings.lock().muted = mute;
    Ok("ok".into())
}

#[tauri::command]
pub fn player_speed(state: State<'_, AppState>, speed: f64) -> Result<String, String> {
    let p = state.player.lock();
    let player = p.as_ref().ok_or("player not initialized")?;
    player.set_speed(speed)?;
    state.settings.lock().speed = speed;
    Ok("ok".into())
}

#[tauri::command]
pub fn player_fullscreen(
    state: State<'_, AppState>,
    fullscreen: bool,
) -> Result<String, String> {
    let p = state.player.lock();
    let player = p.as_ref().ok_or("player not initialized")?;
    player.set_fullscreen(fullscreen)?;
    let w = state.window_handle.lock();
    if let Some(win) = w.as_ref() {
        win.set_fullscreen(fullscreen)?;
    }
    Ok("ok".into())
}

#[tauri::command]
pub fn player_track(
    state: State<'_, AppState>,
    track_type: String,
    id: i64,
) -> Result<String, String> {
    let p = state.player.lock();
    let player = p.as_ref().ok_or("player not initialized")?;
    player.set_track(&track_type, id)?;
    Ok("ok".into())
}

#[tauri::command]
pub fn player_sub_delay(state: State<'_, AppState>, delay: f64) -> Result<String, String> {
    let p = state.player.lock();
    let player = p.as_ref().ok_or("player not initialized")?;
    player.set_sub_delay(delay)?;
    Ok("ok".into())
}

#[tauri::command]
pub fn player_hwdec(state: State<'_, AppState>, hwdec: String) -> Result<String, String> {
    let p = state.player.lock();
    let player = p.as_ref().ok_or("player not initialized")?;
    player.set_hwdec(&hwdec)?;
    state.settings.lock().hwdec = hwdec;
    Ok("ok".into())
}

#[tauri::command]
pub fn player_stop(state: State<'_, AppState>) -> Result<String, String> {
    let p = state.player.lock();
    let player = p.as_ref().ok_or("player not initialized")?;
    player.stop()?;
    Ok("ok".into())
}

// ---------------------------------------------------------------------------
// Settings commands
// ---------------------------------------------------------------------------

#[tauri::command]
pub fn settings_get(state: State<'_, AppState>) -> Result<Settings, String> {
    Ok(state.settings.lock().clone())
}

#[tauri::command]
pub fn settings_set_theme(state: State<'_, AppState>, theme: String) -> Result<String, String> {
    state.settings.lock().theme = theme;
    Ok("ok".into())
}

#[tauri::command]
pub fn settings_save_window(
    state: State<'_, AppState>,
    w: i32,
    h: i32,
    x: i32,
    y: i32,
) -> Result<String, String> {
    let mut s = state.settings.lock();
    s.window_width = Some(w);
    s.window_height = Some(h);
    s.window_x = Some(x);
    s.window_y = Some(y);
    Ok("ok".into())
}

#[tauri::command]
pub fn initial_file(state: State<'_, AppState>) -> Result<Option<String>, String> {
    Ok(state.initial_file.lock().clone())
}

#[tauri::command]
pub fn recent_add(state: State<'_, AppState>, path: String) -> Result<String, String> {
    state.settings.lock().recent_files.push(path);
    Ok("ok".into())
}

// ---------------------------------------------------------------------------
// Playlist commands
// ---------------------------------------------------------------------------

#[tauri::command]
pub fn scan_folder(
    state: State<'_, AppState>,
    folder: String,
) -> Result<Vec<PlaylistItem>, String> {
    let mut items = Vec::new();
    let path = Path::new(&folder);
    if let Ok(read_dir) = std::fs::read_dir(path) {
        for entry in read_dir.flatten() {
            let p = entry.path();
            if p.is_file() && is_media(&p) {
                items.push(PlaylistItem {
                    path: p.to_string_lossy().to_string(),
                    name: p
                        .file_name()
                        .unwrap_or_default()
                        .to_string_lossy()
                        .to_string(),
                    duration: None,
                });
            }
        }
    }
    natural_sort(&mut items);
    *state.playlist.lock() = Playlist {
        items,
        index: None,
        shuffle: false,
        loop_mode: LoopMode::default(),
    };
    Ok(state.playlist.lock().items.clone())
}

#[tauri::command]
pub fn discover_subtitles(
    state: State<'_, AppState>,
    video_path: String,
) -> Result<Vec<String>, String> {
    let _ = state;
    let video = Path::new(&video_path);
    let mut subs = Vec::new();
    if let Some(parent) = video.parent() {
        // Same folder: exact stem match
        if let Some(stem) = video.file_stem().and_then(|s| s.to_str()) {
            for ext in &["srt", "ass", "vtt", "sub", "smi"] {
                let candidate = parent.join(format!("{}.{}", stem, ext));
                if candidate.is_file() {
                    subs.push(candidate.to_string_lossy().to_string());
                }
            }
        }
        // Subs/ subfolder: fuzzy match by stem prefix
        let subs_dir = parent.join("Subs");
        if subs_dir.is_dir() {
            if let Ok(read_dir) = std::fs::read_dir(&subs_dir) {
                if let Some(stem) = video.file_stem().and_then(|s| s.to_str()) {
                    for entry in read_dir.flatten() {
                        let p = entry.path();
                        if p.is_file() {
                            if let Some(name) = p.file_name().and_then(|n| n.to_str()) {
                                if name.starts_with(stem) {
                                    if let Some(ext) = p.extension().and_then(|e| e.to_str()) {
                                        if matches!(ext, "srt" | "ass" | "vtt" | "sub" | "smi") {
                                            subs.push(p.to_string_lossy().to_string());
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
    Ok(subs)
}

#[tauri::command]
pub fn playlist_next(state: State<'_, AppState>) -> Result<Option<PlaylistItem>, String> {
    let mut pl = state.playlist.lock();
    let len = pl.items.len();
    if len == 0 {
        return Ok(None);
    }
    let idx = pl.index.unwrap_or(0);
    let next = match pl.loop_mode {
        LoopMode::All => (idx + 1) % len,
        LoopMode::None => {
            if idx + 1 < len { idx + 1 } else { idx }
        }
        LoopMode::One => idx,
    };
    pl.index = Some(next);
    let item = pl.items.get(next).cloned();
    if let Some(ref item) = item {
        if let Some(player) = state.player.lock().as_ref() {
            let _ = player.loadfile(&item.path, true);
        }
    }
    Ok(item)
}

#[tauri::command]
pub fn playlist_prev(state: State<'_, AppState>) -> Result<Option<PlaylistItem>, String> {
    let mut pl = state.playlist.lock();
    let len = pl.items.len();
    if len == 0 {
        return Ok(None);
    }
    let idx = pl.index.unwrap_or(0);
    let prev = if idx == 0 { len - 1 } else { idx - 1 };
    pl.index = Some(prev);
    let item = pl.items.get(prev).cloned();
    if let Some(ref item) = item {
        if let Some(player) = state.player.lock().as_ref() {
            let _ = player.loadfile(&item.path, true);
        }
    }
    Ok(item)
}

#[tauri::command]
pub fn playlist_toggle_shuffle(state: State<'_, AppState>) -> Result<bool, String> {
    let mut pl = state.playlist.lock();
    pl.shuffle = !pl.shuffle;
    Ok(pl.shuffle)
}

#[tauri::command]
pub fn playlist_toggle_loop(state: State<'_, AppState>) -> Result<String, String> {
    let mut pl = state.playlist.lock();
    pl.loop_mode = match pl.loop_mode {
        LoopMode::None => LoopMode::One,
        LoopMode::One => LoopMode::All,
        LoopMode::All => LoopMode::None,
    };
    Ok(format!("{:?}", pl.loop_mode))
}

#[tauri::command]
pub fn playlist_get(state: State<'_, AppState>) -> Result<Playlist, String> {
    Ok(state.playlist.lock().clone())
}

#[tauri::command]
pub fn playlist_set_index(
    state: State<'_, AppState>,
    index: usize,
) -> Result<Option<PlaylistItem>, String> {
    let mut pl = state.playlist.lock();
    if index < pl.items.len() {
        pl.index = Some(index);
        let item = pl.items.get(index).cloned();
        if let Some(ref item) = item {
            if let Some(player) = state.player.lock().as_ref() {
                let _ = player.loadfile(&item.path, true);
            }
        }
        Ok(item)
    } else {
        Ok(None)
    }
}
