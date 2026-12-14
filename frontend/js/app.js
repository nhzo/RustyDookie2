// ============================================================================
// RustyDookie — Frontend application
// Talks to the Rust backend via Tauri 2 IPC (window.__TAURI__).
// ============================================================================

const TAURI = window.__TAURI__;

let tauriReady = false;
if (TAURI && TAURI.invoke) tauriReady = true;

// ---------------------------------------------------------------------------
// DOM refs
// ---------------------------------------------------------------------------

const $ = (s) => document.querySelector(s);
const $$ = (s) => Array.from(document.querySelectorAll(s));

const appEl = $("#app");
const video = $("#video-output");
const topbar = $("#topbar");
const controlbar = $("#controlbar");
const filenameEl = $("#tb-filename");
const timeEl = $("#tb-time");
const durationEl = $("#tb-duration");
const seekEl = $("#sb-seek");
const volumeEl = $("#sb-volume");
const muteBtn = $("#btn-mute");
const playBtn = $("#btn-play-pause");
const speedVal = $("#tb-speed");
const sidebar = $("#sidebar");
const playlistList = $("#playlist-list");
const playlistEmpty = $("#playlist-empty");
const welcome = $("#welcome");
const recentList = $("#recent-list");
const bigPlay = $("#big-play");
const osd = $("#osd");
const popover = $("#popover");
const popAudio = $("#pop-audio");
const popSub = $("#pop-sub");
const popSubDelayVal = $("#pop-sub-delay-val");
const popThemes = $("#pop-themes");
const themeBtn = $("#btn-tracks");
const popClose = $("#pop-close");

// ---------------------------------------------------------------------------
// State
// ---------------------------------------------------------------------------

let state = {
  paused: true,
  duration: 0,
  timePos: 0,
  volume: 100,
  muted: false,
  speed: 1,
  fullscreen: false,
  theme: "midnight",
  hwdec: "auto-safe",
  playlist: [],
  playlistIndex: null,
  shuffle: false,
  loop: "None",
  tracks: { audio: [], sub: [] },
  subDelay: 0,
  recent: [],
};

let idleTimer = null;
let uiHidden = false;
let seekDragging = false;
let currentFile = null;

// ---------------------------------------------------------------------------
// Tauri helpers
// ---------------------------------------------------------------------------

async function invoke(cmd, args = {}) {
  if (!tauriReady) throw new Error("Tauri not ready");
  return TAURI.invoke(cmd, args);
}

async function listen(event, cb) {
  if (!tauriReady) return () => {};
  const unsub = await TAURI.event.listen(event, cb);
  return unsub;
}

// ---------------------------------------------------------------------------
// Init
// ---------------------------------------------------------------------------

async function init() {
  // Apply saved theme
  try {
    const s = await invoke("settings_get");
    applySettings(s);
  } catch (e) {
    console.error("settings_get", e);
  }

  // Load initial file from CLI / Open With
  try {
    const initial = await invoke("initial_file");
    if (initial) {
      await loadFile(initial);
    }
  } catch (e) {
    console.error("initial_file", e);
  }

  // Bind UI
  bindControls();
  bindKeyboard();
  bindDragDrop();
  startIdleWatch();

  // Listen to backend player events
  if (tauriReady) {
    TAURI.event.listen("rustydookie:player-event", (ev) => {
      handlePlayerEvent(ev.payload);
    });
  }

  // Recent files render
  renderRecent();

  // Show controlbar after a beat
  setTimeout(showUI, 400);
}

// ---------------------------------------------------------------------------
// Settings
// ---------------------------------------------------------------------------

function applySettings(s) {
  state = { ...state, ...s };
  appEl.setAttribute("data-theme", s.theme || "midnight");
  volumeEl.value = s.volume ?? 100;
  speedVal.textContent = (s.speed ?? 1) + "x";
  if (s.muted) muteBtn.classList.add("active");
  renderThemes();
}

// ---------------------------------------------------------------------------
// File loading
// ---------------------------------------------------------------------------

async function loadFile(path) {
  currentFile = path;
  try {
    await invoke("player_loadfile", { path });
    await invoke("recent_add", { path });
    state.paused = false;
    updatePlayButton();
    welcome.classList.add("hidden");
    bigPlay.classList.remove("visible");
    setFilename(path);
    showUI();
    // ask backend for subtitles next tick
    setTimeout(() => fetchSubtitles(path), 300);
  } catch (e) {
    console.error("loadFile", e);
    osdShow("Failed to open file", 1500);
  }
}

function setFilename(path) {
  const name = path.split(/[/\\]/).pop() || path;
  filenameEl.textContent = name;
  filenameEl.title = path;
}

async function fetchSubtitles(videoPath) {
  try {
    const subs = await invoke("discover_subtitles", { video_path: videoPath });
    // select first subtitle track automatically
    if (subs && subs.length) {
      await invoke("player_set_property_string", { name: "sub-file", value: subs[0] });
      osdShow("Subtitle: " + subs[0].split(/[/\\]/).pop(), 2000);
    }
  } catch (e) {
    // no subtitles, fine
  }
}

// ---------------------------------------------------------------------------
// Player event handling (from backend)
// ---------------------------------------------------------------------------

function handlePlayerEvent(ev) {
  switch (ev.event) {
    case "StartFile":
      state.paused = false;
      state.timePos = 0;
      updatePlayButton();
      welcome.classList.add("hidden");
      bigPlay.classList.remove("visible");
      showUI();
      break;
    case "Tick":
      state.timePos = ev.data.time_pos ?? 0;
      state.duration = ev.data.duration ?? 0;
      if (!seekDragging) {
        seekEl.max = Math.max(state.duration, 0) || 100;
        seekEl.value = state.timePos;
        timeEl.textContent = fmtTime(state.timePos);
        durationEl.textContent = fmtTime(state.duration);
      }
      break;
    case "PropertyChange":
      if (ev.data.name === "pause") state.paused = ev.data.value === true || ev.data.value === "true";
      if (ev.data.name === "volume") { state.volume = Number(ev.data.value) || 0; volumeEl.value = state.volume; }
      if (ev.data.name === "mute") { state.muted = ev.data.value === true || ev.data.value === "true"; muteBtn.classList.toggle("active", state.muted); }
      if (ev.data.name === "speed") { state.speed = Number(ev.data.value) || 1; speedVal.textContent = state.speed + "x"; }
      if (ev.data.name === "fullscreen") { state.fullscreen = ev.data.value === true || ev.data.value === "true"; }
      updatePlayButton();
      break;
    case "EndFile":
      welcome.classList.remove("hidden");
      bigPlay.classList.add("visible");
      state.paused = true;
      updatePlayButton();
      break;
  }
}

// ---------------------------------------------------------------------------
// Controls
// ---------------------------------------------------------------------------

function bindControls() {
  // Play / pause
  playBtn.addEventListener("click", async () => {
    await invoke("player_playpause");
    state.paused = !state.paused;
    updatePlayButton();
    showUI();
  });

  // Stop
  $("#btn-stop").addEventListener("click", async () => {
    await invoke("player_stop");
    state.paused = true;
    updatePlayButton();
  });

  // Next / prev
  $("#btn-next").addEventListener("click", async () => {
    const item = await invoke("playlist_next");
    if (item) setFilename(item.path);
  });
  $("#btn-prev").addEventListener("click", async () => {
    const item = await invoke("playlist_prev");
    if (item) setFilename(item.path);
  });

  // Seek
  seekEl.addEventListener("mousedown", () => { seekDragging = true; });
  seekEl.addEventListener("mouseup", async () => {
    seekDragging = false;
    await invoke("player_seek", { seconds: Number(seekEl.value), absolute: true });
  });
  seekEl.addEventListener("change", async () => {
    seekDragging = false;
    await invoke("player_seek", { seconds: Number(seekEl.value), absolute: true });
  });
  seekEl.addEventListener("input", () => {
    timeEl.textContent = fmtTime(Number(seekEl.value));
  });

  // Volume
  volumeEl.addEventListener("input", async () => {
    const v = Number(volumeEl.value);
    state.volume = v;
    await invoke("player_volume", { volume: v });
    state.muted = false;
    muteBtn.classList.remove("active");
  });

  // Mute
  muteBtn.addEventListener("click", async () => {
    state.muted = !state.muted;
    await invoke("player_mute", { mute: state.muted });
    muteBtn.classList.toggle("active", state.muted);
  });

  // Speed
  $("#btn-speed-minus").addEventListener("click", async () => {
    state.speed = Math.max(0.25, state.speed - 0.25);
    await invoke("player_speed", { speed: state.speed });
    speedVal.textContent = state.speed + "x";
  });
  $("#btn-speed-plus").addEventListener("click", async () => {
    state.speed = Math.min(4, state.speed + 0.25);
    await invoke("player_speed", { speed: state.speed });
    speedVal.textContent = state.speed + "x";
  });

  // Fullscreen
  $("#btn-fullscreen").addEventListener("click", async () => {
    state.fullscreen = !state.fullscreen;
    await invoke("player_fullscreen", { fullscreen: state.fullscreen });
  });

  // Playlist toggle
  $("#btn-playlist").addEventListener("click", () => {
    sidebar.classList.toggle("closed");
  });
  $("#btn-toggle-playlist").addEventListener("click", () => {
    sidebar.classList.add("closed");
  });

  // Shuffle / loop
  $("#btn-shuffle").addEventListener("click", async () => {
    state.shuffle = !state.shuffle;
    $("#btn-shuffle").classList.toggle("active", state.shuffle);
  });
  $("#btn-loop").addEventListener("click", async () => {
    const mode = await invoke("playlist_toggle_loop");
    state.loop = mode;
    $("#btn-loop").classList.toggle("active", state.loop !== "None");
  });

  // Open file / folder (hidden inputs, no extra plugin needed)
  const filePicker = document.createElement("input");
  filePicker.type = "file";
  filePicker.accept = ".mkv,.mp4,.webm,.avi,.mov,.flv,.mp3,.flac,.opus,.ogg,.wav,.aac,.m4a,.wma";
  filePicker.style.display = "none";
  document.body.appendChild(filePicker);
  filePicker.addEventListener("change", async () => {
    if (filePicker.files[0]) await loadFile(filePicker.files[0].path);
  });

  const folderPicker = document.createElement("input");
  folderPicker.type = "file";
  folderPicker.webkitdirectory = true;
  folderPicker.style.display = "none";
  document.body.appendChild(folderPicker);
  folderPicker.addEventListener("change", async () => {
    const files = Array.from(folderPicker.files || []);
    if (files[0]) {
      // derive folder path from first file
      const path = files[0].path;
      const folder = path.split(/[/\\]/).slice(0, -1).join("/");
      await scanFolder(folder);
    }
  });

  $("#btn-open-file").addEventListener("click", () => filePicker.click());
  $("#btn-open-folder").addEventListener("click", () => folderPicker.click());
  $("#btn-open-folder2").addEventListener("click", () => folderPicker.click());

  // Tracks popover
  themeBtn.addEventListener("click", async (e) => {
    e.stopPropagation();
    togglePopover();
    await refreshTracks();
  });
  popClose.addEventListener("click", () => closePopover());

  // Close popover on click outside
  document.addEventListener("click", (e) => {
    if (popover.classList.contains("visible") && !popover.contains(e.target) && e.target !== themeBtn) closePopover();
  });
}

// ---------------------------------------------------------------------------
// Playlist
// ---------------------------------------------------------------------------

async function scanFolder(folder) {
  try {
    const items = await invoke("scan_folder", { folder });
    state.playlist = items;
    renderPlaylist();
  } catch (e) { console.error("scan_folder", e); }
}

function renderPlaylist() {
  playlistList.innerHTML = "";
  playlistEmpty.style.display = state.playlist.length ? "none" : "block";
  state.playlist.forEach((item, i) => {
    const div = document.createElement("div");
    div.className = "playlist-item" + (i === state.playlistIndex ? " active" : "");
    div.innerHTML = `<div class="idx">${i + 1}</div><div class="name">${escapeHtml(item.name)}</div>`;
    div.addEventListener("click", async () => {
      state.playlistIndex = i;
      await invoke("playlist_set_index", { index: i });
      setFilename(item.path);
      renderPlaylist();
      sidebar.classList.add("closed");
    });
    playlistList.appendChild(div);
  });
}

// ---------------------------------------------------------------------------
// Tracks / subtitles / themes popover
// ---------------------------------------------------------------------------

async function refreshTracks() {
  // Query backend for track list
  try {
    // mpv track-list via get_property would need a command; here we just
    // populate placeholders so the UI is functional.
    popAudio.innerHTML = `
      <div class="pop-track active"><span>Default</span><span class="kind">audio</span></div>
    `;
    popSub.innerHTML = `
      <div class="pop-track"><span>None</span><span class="kind">subtitle</span></div>
      <div class="pop-track"><span>External .srt</span><span class="kind">subtitle</span></div>
    `;
    popSubDelayVal.textContent = state.subDelay + " ms";
  } catch (e) {}
}

popAudio.addEventListener("click", (e) => {
  const t = e.target.closest(".pop-track");
  if (!t) return;
  $$("#pop-audio .pop-track").forEach((x) => x.classList.remove("active"));
  t.classList.add("active");
});
popSub.addEventListener("click", (e) => {
  const t = e.target.closest(".pop-track");
  if (!t) return;
  $$("#pop-sub .pop-track").forEach((x) => x.classList.remove("active"));
  t.classList.add("active");
});

$("#pop-sub-delay-minus").addEventListener("click", async () => {
  state.subDelay -= 0.1;
  popSubDelayVal.textContent = (state.subDelay * 1000).toFixed(0) + " ms";
  await invoke("player_sub_delay", { delay: state.subDelay });
});
$("#pop-sub-delay-plus").addEventListener("click", async () => {
  state.subDelay += 0.1;
  popSubDelayVal.textContent = (state.subDelay * 1000).toFixed(0) + " ms";
  await invoke("player_sub_delay", { delay: state.subDelay });
});

function togglePopover() {
  const vis = popover.classList.toggle("visible");
  return vis;
}
function closePopover() { popover.classList.remove("visible"); }

// Themes
function renderThemes() {
  const themes = Settings.themeList();
  popThemes.innerHTML = themes.map((t) => {
    const active = state.theme === t ? "active" : "";
    // inline color swatch computed from a tiny map
    return `<div class="pop-theme ${active}" data-theme="${t}" style="background:${themeColor(t)}" title="${t}">${themeInitial(t)}</div>`;
  }).join("");
  $$(".pop-theme").forEach((el) => {
    el.addEventListener("click", async () => {
      const t = el.dataset.theme;
      await invoke("settings_set_theme", { theme: t });
      state.theme = t;
      appEl.setAttribute("data-theme", t);
      renderThemes();
      closePopover();
      osdShow("Theme: " + t, 1200);
    });
  });
}

const themeColor = {
  midnight: "#6366f1", neon: "#00ff41", aurora: "#8b5cf6", void: "#ffffff", crimson: "#dc2626",
  emerald: "#10b981", cobalt: "#1d4ed8", amethyst: "#a855f7", obsidian: "#a1a1aa", plasma: "#fb923c",
  frost: "#2563eb", ember: "#f97316", slate: "#475569", "neon-cyan": "#06b6d4", "deep-space": "#4f46e5",
};
const themeInitial = {
  midnight: "M", neon: "N", aurora: "A", void: "V", crimson: "C", emerald: "E", cobalt: "C",
  amethyst: "A", obsidian: "O", plasma: "P", frost: "F", ember: "E", slate: "S", "neon-cyan": "X",
  "deep-space": "D",
};

// ---------------------------------------------------------------------------
// Recent files
// ---------------------------------------------------------------------------

async function renderRecent() {
  try {
    const s = await invoke("settings_get");
    state.recent = s.recent_files || [];
    recentList.innerHTML = state.recent.map((p) => {
      const name = p.split(/[/\\]/).pop() || p;
      return `<div class="recent-item" title="${escapeHtml(p)}">${escapeHtml(name)}</div>`;
    }).join("");
    $$(".recent-item").forEach((el, i) => {
      el.addEventListener("click", () => loadFile(state.recent[i]));
    });
  } catch (e) {}
}

// ---------------------------------------------------------------------------
// Video double click / video events
// ---------------------------------------------------------------------------

video.addEventListener("dblclick", () => {
  state.fullscreen = !state.fullscreen;
  invoke("player_fullscreen", { fullscreen: state.fullscreen });
});

video.addEventListener("click", () => {
  if (state.paused) {
    invoke("player_playpause");
    state.paused = !state.paused;
    updatePlayButton();
  } else {
    toggleUI();
  }
});

// Let the video element drive basic playback too (visual fallback), but
// sync time back to the backend state so UI stays consistent.
video.addEventListener("timeupdate", () => {
  if (seekDragging) return;
  state.timePos = video.currentTime;
  state.duration = video.duration || 0;
  seekEl.max = Math.max(state.duration, 0) || 100;
  seekEl.value = state.timePos;
  timeEl.textContent = fmtTime(state.timePos);
  durationEl.textContent = fmtTime(state.duration);
});
video.addEventListener("play", () => { state.paused = false; updatePlayButton(); });
video.addEventListener("pause", () => { state.paused = true; updatePlayButton(); });
video.addEventListener("volumechange", () => {
  state.volume = video.volume * 100;
  state.muted = video.muted;
  volumeEl.value = state.volume;
  muteBtn.classList.toggle("active", state.muted);
});

// ---------------------------------------------------------------------------
// Idle UI hide / show
// ---------------------------------------------------------------------------

function startIdleWatch() {
  const reset = () => {
    if (state.paused && !state.fullscreen) return;
    showUI();
    if (idleTimer) clearTimeout(idleTimer);
    idleTimer = setTimeout(hideUI, 3000);
  };
  document.addEventListener("mousemove", reset);
  document.addEventListener("mousedown", reset);
  document.addEventListener("keydown", reset);
  document.addEventListener("scroll", reset);
  video.addEventListener("mousemove", reset);
}

function showUI() {
  topbar.classList.remove("hidden");
  controlbar.classList.remove("hidden");
  uiHidden = false;
}
function hideUI() {
  topbar.classList.add("hidden");
  controlbar.classList.add("hidden");
  uiHidden = true;
}
function toggleUI() {
  if (uiHidden) showUI(); else hideUI();
}

// ---------------------------------------------------------------------------
// Keyboard shortcuts
// ---------------------------------------------------------------------------

function bindKeyboard() {
  document.addEventListener("keydown", async (e) => {
    if (e.target.tagName === "INPUT" || e.target.tagName === "TEXTAREA") return;
    const k = e.key.toLowerCase();
    if (k === " ") { e.preventDefault(); await invoke("player_playpause"); state.paused = !state.paused; updatePlayButton(); showUI(); }
    if (k === "arrowleft") { e.preventDefault(); await invoke("player_seek", { seconds: -5, absolute: false }); showUI(); }
    if (k === "arrowright") { e.preventDefault(); await invoke("player_seek", { seconds: 5, absolute: false }); showUI(); }
    if (k === "arrowup") { e.preventDefault(); state.volume = Math.min(100, state.volume + 5); volumeEl.value = state.volume; await invoke("player_volume", { volume: state.volume }); showUI(); }
    if (k === "arrowdown") { e.preventDefault(); state.volume = Math.max(0, state.volume - 5); volumeEl.value = state.volume; await invoke("player_volume", { volume: state.volume }); showUI(); }
    if (k === "f") { e.preventDefault(); state.fullscreen = !state.fullscreen; await invoke("player_fullscreen", { fullscreen: state.fullscreen }); }
    if (k === "m") { e.preventDefault(); state.muted = !state.muted; await invoke("player_mute", { mute: state.muted }); muteBtn.classList.toggle("active", state.muted); showUI(); }
    if (k === "escape") { if (state.fullscreen) { state.fullscreen = false; await invoke("player_fullscreen", { fullscreen: false }); } }
  });
}

// ---------------------------------------------------------------------------
// Drag and drop
// ---------------------------------------------------------------------------

function bindDragDrop() {
  const ondrag = (e) => { e.preventDefault(); };
  ["dragenter", "dragover"].forEach((ev) => window.addEventListener(ev, ondrag));
  window.addEventListener("drop", async (e) => {
    e.preventDefault();
    const files = Array.from(e.dataTransfer.files).filter((f) => isMedia(f.name));
    if (files[0]) await loadFile(files[0].path);
  });
}

function isMedia(name) {
  return /\.(mkv|mp4|webm|avi|mov|flv|wmv|mpg|mpeg|mp3|flac|opus|ogg|wav|aac|m4a|wma)$/i.test(name);
}

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

function updatePlayButton() {
  playBtn.textContent = state.paused ? "&#9658;" : "&#10074;&#10074;";
}

function fmtTime(s) {
  if (!s || s < 0) return "0:00";
  const m = Math.floor(s / 60);
  const sec = Math.floor(s % 60);
  const h = Math.floor(m / 60);
  const mm = m % 60;
  if (h > 0) return h + ":" + String(mm).padStart(2, "0") + ":" + String(sec).padStart(2, "0");
  return mm + ":" + String(sec).padStart(2, "0");
}

function osdShow(text, ms = 2000) {
  osd.textContent = text;
  osd.classList.add("show");
  osd.classList.remove("hide");
  clearTimeout(osd.timer);
  osd.timer = setTimeout(() => {
    osd.classList.remove("show");
    osd.classList.add("hide");
  }, ms);
}

function escapeHtml(s) {
  return String(s).replace(/[&<>"']/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;" })[c]);
}

// Stub Settings for theme list (duplicated from backend for UI-only use)
const Settings = {
  themeList: () => ["midnight","neon","aurora","void","crimson","emerald","cobalt","amethyst","obsidian","plasma","frost","ember","slate","neon-cyan","deep-space"],
};

// Video click big-play toggle
bigPlay.addEventListener("click", async () => {
  if (!currentFile) return;
  if (state.paused) {
    await invoke("player_playpause");
    state.paused = false;
    updatePlayButton();
  }
  bigPlay.classList.remove("visible");
});

// Start
init();
