# RustyDookie

Fast, lightweight, modern Windows Media Player replacement.

- **Tauri 2** — Rust backend + clean HTML/CSS/TypeScript frontend
- **libmpv** (`libmpv-2.dll`) — plays MKV, MP4, WebM, AVI, MOV, FLAC, MP3, Opus, and everything mpv supports
- **Hardware decoding** (`hwdec=auto-safe`) on by default
- **Zero telemetry / fully offline** — no analytics, no network calls on startup
- **15 themes** — midnight, neon, aurora, void, crimson, emerald, cobalt, amethyst, obsidian, plasma, frost, ember, slate, neon-cyan, deep-space

## Project structure

```
RustyDookie/
├── Cargo.toml                  # Rust manifest (tauri 2 + libmpv bindings)
├── tauri.conf.json             # Tauri 2 app config (permissions, windows, bundle)
├── README.md
├── .github/workflows/build.yml # CI: Windows x64 release + portable zip
├── src/main.rs                 # Entry point (GUI subsystem, single instance, CLI args)
├── src/commands.rs             # Tauri IPC command handlers
├── src/mpv/mod.rs              # libmpv FFI bindings + render context
├── src/mpv/player.rs           # High-level libmpv player + event loop
└── frontend/
    ├── index.html
    ├── css/main.css            # Layout & components
    ├── css/themes.css          # 15 themes (CSS variables)
    └── js/app.js               # Frontend application logic
```

## Features

- Video + audio playback via embedded libmpv
- Auto-detects matching local subtitles (`.srt`, `.ass`, `.vtt`) next to the file or in a `Subs/` folder
- Audio track switcher, subtitle track switcher + delay, playback speed `0.25x`–`4x`
- Remembers window size/position and volume
- Smart folder playlist (natural sort), Next/Previous, Shuffle, Loop One / Loop All
- Edge-to-edge video canvas, auto-hiding top bar, floating bottom control bar
- Welcome state with Open File / Open Folder / Recent Files
- Keyboard shortcuts: `Space`, `Left/Right`, `Up/Down`, `F`, `M`, `Esc`, double-click
- Drag-and-drop, CLI file args, Windows "Open With", single-instance

## Local build (Windows)

### Prerequisites

1. **Rust** — https://rustup.rs (MSVC toolchain)
2. **Tauri CLI** — `cargo install tauri-cli --version 2`
3. **libmpv** — download `mpv-dev-x86_64` from
   https://github.com/shinchiro/mpv-winbuild-cmake/releases
   and place `libmpv-2.dll` beside `target/release/RustyDookie.exe`.

### Build

```powershell
# Clone / open the repo
cd RustyDookie

# Build the Rust backend + Tauri frontend (release, no console window)
cargo tauri build

# The executable lands at:
#   target/release/bundle/msi/RustyDookie.exe   (or target/release/RustyDookie.exe)
```

### Running portably

Copy `target/release/RustyDookie.exe` and `libmpv-2.dll` into the same folder, then run the exe. No installer required.

## Set as the default Windows media player

1. Build the app (above) and place `RustyDookie.exe` somewhere permanent (e.g. `C:\Program Files\RustyDookie\`).
2. Open **Settings → Apps → Default apps → Choose defaults by file type**.
3. Find video/audio extensions (`.mp4`, `.mkv`, `.mp3`, `.flac`, …) and set the default to `RustyDookie.exe`.
4. Alternatively, right-click any media file → **Open with → Choose another app** → pick `RustyDookie.exe` → check **Always use this app**.

To register file associations system-wide you can build the MSI/Wix bundle from `cargo tauri build` (the `bundle` config enables `registerFileExtension`).

## GitHub Actions CI

`.github/workflows/build.yml` builds the Windows x64 release:

1. Installs stable Rust + Tauri CLI
2. Downloads `mpv-dev-x86_64` from `shinchiro/mpv-winbuild-cmake`
3. Generates `mpv.lib` via `dumpbin` + `lib.exe`
4. Sets `RUSTFLAGS="-L native=<mpv-lib>"` and runs `cargo tauri build`
5. Zips `RustyDookie.exe` + `libmpv-2.dll` into a portable package
6. Uploads the zip as a workflow artifact (`RustyDookie-Windows-x64`)

## Notes

- The app is compiled with `windows_subsystem = "windows"` so no console/terminal flashes on launch.
- Subprocesses spawned on Windows use `CREATE_NO_WINDOW` (`0x0800_0000`).
- No analytics, telemetry, or startup network calls.
- Offline-first: all media is played locally via libmpv.

## License

MIT