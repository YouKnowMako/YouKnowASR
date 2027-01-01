<div align="center">

<img src="assets/icons/png/youknowasr-128.png" alt="YouKnowASR logo" width="96" height="96" />

# YouKnowASR

**Private, offline, CPU-only voice dictation powered by TinyASR v10.**

</div>

---

YouKnowASR is a local-first desktop dictation app for Windows, macOS, and Linux. Speech recognition runs fully offline on the CPU, with no account, no cloud API, and no telemetry.

## What’s new in 0.4.2

- **Fixed Ctrl+Space freeze**: starting dictation no longer re-enters the global-shortcut plugin from its own callback; Escape-to-cancel now uses a background key watcher and never blocks the UI or steals Escape.
- **Refined native overlays**: Hex Dot Scope / Hex Classic bubbles keep the newest words with proper right padding and fade out cleanly; Handy Pill is bottom-anchored, clipped above its controls, and masks overflow. Hex Classic is larger with live text.
- **Word timestamps**: file transcription now shows timed segments with per-word start/end tooltips, and timed words are saved to history (expand a history entry to see them).
- **Cleaner Dictate and auto-mix UI**: minimal start/cancel card, compact language chips, and a dedicated auto-mix section in Settings.
- **History controls**: expand long transcripts, copy with “Copied” feedback, and delete individual entries with their audio.
- **Custom tooltips** replace native browser tooltips throughout the app.
- **Startup controls**: “Start with Windows” plus “Start in tray” (`--minimized`) so the window opens reliably when you launch it normally.
- **Esc cancels dictation** while recording.
- **Full YouKnowASR branding** across the app, docs, build artifacts, and Android keyboard; prerelease and draft releases are gone.

## Download

Grab the latest desktop build from the [Releases page](https://github.com/YouKnowMako/YouKnowASR/releases).

- **Windows 10/11 (x64)**: NSIS setup EXE and MSI installer (unsigned).
- **Linux (amd64)**: `.deb` package (unsigned).

The app is distributed under ****. The full source for each release is this repository at the release tag.

## Features

- **100% offline & private**: CPU-only TinyASR v10 running inside an isolated worker process. No cloud API, no account, no telemetry. History is off by default.
- **0 KiB model RAM when idle**: the worker process exits automatically after your configured idle timeout so the OS reclaims model memory.
- **Tiny ~30–38 MiB language packs**: 38 pinned packs (75+ languages and script variants) downloaded from Hugging Face with SHA-256 verification, safe resume, and local import.
- **Use multiple languages at once**: mix languages inside a single dictation session with pause-based switching via Silero VAD + `tinylid`.
- **Floating overlay themes** with live text and configurable placement.
- **Reliable paste + optional live typing**, plus synthesized start/stop/cancel cues.
- **Global shortcuts** including KDE Plasma Wayland `kglobalaccel` registration.

## How to Use

1. **Install models**: Open **Models** and download `silero-vad` plus at least one language pack (for example `en-ru-uk`). Add `tiny-lid` for multi-language mixing.
2. **Check your shortcut**: Open **Settings → Global shortcut** and confirm it is active.
3. **Dictate**: Focus any text field, press your shortcut to start, speak, and press it again to stop and insert the transcript.

## Build from source

Install Rust stable, Node.js, and pnpm. Then:

```bash
pnpm install --frozen-lockfile
pnpm tauri build
```

The desktop installers are written to `src-tauri/target/release/bundle/`.

Platform notes:

- **Linux**: install Tauri v2 dependencies (`libwebkit2gtk-4.1-dev`, `libgtk-3-dev`, `libayatana-appindicator3-dev`, `librsvg2-dev`, `patchelf`); `libgtk-layer-shell0` is recommended for true floating overlays.
- **macOS**: `bash scripts/build-macos-dmg.sh` builds an unsigned `.dmg` for the host architecture.
- **Windows**: build on Windows with the MSVC toolchain; Tauri produces NSIS and MSI installers.

## Tests

```bash
pnpm run build
cargo test --manifest-path core/youknowasr-core/Cargo.toml --offline
cargo test --manifest-path src-tauri/Cargo.toml --lib --offline
python3 scripts/generate-tinyasr-catalog.py --check
```

## Credits

Built and maintained by **YouKnowMako** — https://github.com/YouKnowMako
