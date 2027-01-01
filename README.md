<div align="center">

<img src="assets/icons/png/youknowasr-128.png" alt="YouKnowASR logo" width="96" height="96" />

# YouKnowASR

**Private, offline, CPU-only voice dictation powered by TinyASR v10.**

</div>

---

YouKnowASR is a local-first desktop dictation app for **Windows and Linux**. Speech recognition runs fully offline on the CPU, with no account, no cloud API, and no telemetry.

## What’s new in 0.4.4

- **Handy-style settings**: shortcut behavior (Auto / Hold / Toggle) with configurable hold threshold, cancel shortcut, keyboard backend (Tauri global shortcuts or Handy keys), launch on startup, start hidden, tray icon and close-to-tray, model unload timeout, audio feedback output device, volume and mute-while-recording, paste method, clipboard handling, auto submit, filler-word removal, trailing space, history limit with connected auto-delete, and 29 application languages with RTL support.
- **Overlay fixes**: only Hex Dot Scope and Handy Pill remain. Handy Pill stays compact when live text is off, expands and collapses smoothly, filters blank lines, supports Persian/RTL shaping, and centers its timer. Hex live text slides and fades in/out, clears between sessions, and auto-fades after 3 seconds of silence. Overlay position can be Top or Bottom; live text sits above the overlay on Bottom and below it on Top.
- **History playback**: pause and resume from the paused position, stop, seek by dragging or clicking the scrubber, click words/segments to jump, hover timestamps on words, active-word highlighting, and smooth Show more / Show less expansion.
- **Vocabulary**: Hex-style “Spell as” / “Misheard as” fields with concise cappuccino/capuchin examples.
- **Smoother UI**: hover-only tooltips, click-to-record shortcut buttons without modifier chips, animated settings tabs and controls.
- **Removed**: live typing in the input field, Titanium Orb and Frosted Glass Pill overlays, old clipboard copy-only mode, and obsolete license/attribution screens.

## Download

Grab the latest desktop build from the [Releases page](https://github.com/YouKnowMako/YouKnowASR/releases).

- **Windows 10/11 (x64)**: NSIS setup EXE and MSI installer.
- **Linux (amd64)**: `.deb` package.

## Features

- **100% offline & private**: CPU-only TinyASR v10 running inside an isolated worker process. No cloud API, no account, no telemetry. History is off by default.
- **0 KiB model RAM when idle**: the worker process exits after your configured unload timeout so the OS reclaims model memory.
- **Tiny language packs**: 38 pinned packs (75+ languages and script variants) downloaded with SHA-256 verification, safe resume, and local import.
- **Use multiple languages at once**: two-language packs configure auto-mix automatically, switching languages on natural pauses.
- **Native Rust overlays** with live text, full Unicode shaping, smooth Handy animations, and configurable placement.
- **Seekable, pausable history playback** with a Rust playback cursor, progress events, and a draggable timeline.
- **Reliable clipboard-preserving paste**, optional auto submit, synthesized start/stop/cancel cues, and custom vocabulary.
- **Global shortcuts** with Handy-style Auto/Hold/Toggle behavior and KDE Plasma Wayland `kglobalaccel` registration.

## How to Use

1. **Install a language pack**: Open **Models** and download at least one language pack (for example `en-fa` or `en-ru-uk`). Required runtime components install automatically in the background.
2. **Check your shortcut**: Open **Settings → General** and confirm your shortcut is active.
3. **Dictate**: Focus any text field, use your shortcut to start, speak, and stop to insert the transcript.
4. **Replay recordings**: Open **History**, play a recording, pause/resume, and drag the timeline or click words to jump.

Two-language packs enable auto-mix automatically. You can also turn auto-mix on or off under **Settings → Transcription** or in the Dictate card.

## Build from source

Install Rust stable, Node.js, and pnpm. Then:

```bash
pnpm install --frozen-lockfile
pnpm tauri build
```

The desktop installers are written to `src-tauri/target/release/bundle/`.

Platform notes:

- **Linux**: install Tauri v2 dependencies (`libwebkit2gtk-4.1-dev`, `libgtk-3-dev`, `libayatana-appindicator3-dev`, `librsvg2-dev`, `patchelf`); `libgtk-layer-shell0` is recommended for true floating overlays.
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

Speech engine: **TinyASR v10**.
