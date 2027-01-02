<div align="center">

<img src="assets/icons/png/youknowasr-128.png" alt="YouKnowASR logo" width="96" height="96" />

# YouKnowASR

**Private, offline, CPU-only voice dictation powered by TinyASR v10.**

</div>

---

YouKnowASR is a local-first desktop dictation app for **Windows and Linux**. Speech recognition runs fully offline on the CPU, with no account, no cloud API, and no telemetry.

## What’s new in 0.4.3

- **Native overlay text shaping for every language**: Hex Dot Scope and Handy Pill now use full Unicode shaping, bidirectional text layout, and system font fallback in Rust. Persian/Arabic joins correctly and renders right-to-left; all supported languages render without missing-glyph boxes.
- **Handy Pill polish**: live text grows and scrolls smoothly, supports wheel scroll-back through older lines, fades the top edge only when overflowing, centers the recording timer vertically, and fades away cleanly when dictation stops instead of flashing a processing state. Processing only appears if finalization is actually taking time.
- **Seekable history playback**: recordings in History have a scrubber line with elapsed/total time. Click or drag to move backward or forward; clicking a recording’s timeline starts playback from that point. Playback position, seeking, and progress events are handled in Rust.
- **Hover-only tooltips**: tooltips now hide as soon as the pointer leaves instead of sticking around after a button click.
- **Accurate model status indicator**: the bottom-left model dot is gray when no model is loaded and green only when a model is loaded in the worker.
- **Automatic companion components**: Silero VAD, TinyLID, and TinyPar download automatically in the background and stay out of the Models list. TinyPar paragraph and line-break formatting is now loaded and applied by the speech engine.
- **Auto-mix from two-language packs**: choosing a two-language pack such as English + Persian automatically configures auto-mix with the same pack and the other language. The second-language picker also allows selecting the same pack and another of its languages.
- **Clipboard-preserving paste**: pasting a transcript no longer replaces what was on your clipboard; your previous clipboard contents are restored after insertion. Copy-only mode still copies the transcript.
- **Settings cleanup**: the live-text toggle now sits under Floating overlay beside the overlay picker. About no longer shows the app ID or paste-tool diagnostics.
- **Four overlay styles**: Hex Dot Scope, Handy Pill, Frosted Glass Pill, and Titanium Orb.
- **History polish**: only genuinely long transcripts show “Show more”, and history playback uses a subdued control style without bright highlights or word-by-word tooltip overlays.
- **Windows and Linux only**: the app, repository, and build now target Windows and Linux desktops.

## Download

Grab the latest desktop build from the [Releases page](https://github.com/YouKnowMako/YouKnowASR/releases).

- **Windows 10/11 (x64)**: NSIS setup EXE and MSI installer (unsigned).
- **Linux (amd64)**: `.deb` package (unsigned).

The app is distributed under **GPL-3.0-or-later**. The full source for each release is this repository at the release tag.

## Features

- **100% offline & private**: CPU-only TinyASR v10 running inside an isolated worker process. No cloud API, no account, no telemetry. History is off by default.
- **0 KiB model RAM when idle**: the worker process exits automatically after your configured idle timeout so the OS reclaims model memory.
- **Tiny ~30–38 MiB language packs**: 38 pinned packs (75+ languages and script variants) downloaded from Hugging Face with SHA-256 verification, safe resume, and local import.
- **Use multiple languages at once**: two-language packs configure auto-mix automatically, switching languages on natural pauses with Silero VAD + TinyLID.
- **Native Rust overlays** with live text, full Unicode shaping, smooth Handy animations, and configurable placement.
- **Seekable history playback** with a Rust playback cursor, progress events, and a draggable timeline.
- **Reliable clipboard-preserving paste**, plus synthesized start/stop/cancel cues.
- **Global shortcuts** including KDE Plasma Wayland `kglobalaccel` registration.

## How to Use

1. **Install a language pack**: Open **Models** and download at least one language pack (for example `en-fa` or `en-ru-uk`). Required voice detection, language ID, and paragraphing components install automatically in the background.
2. **Check your shortcut**: Open **Settings → Global shortcut** and confirm it is active.
3. **Dictate**: Focus any text field, press your shortcut to start, speak, and press it again to stop and insert the transcript.
4. **Replay recordings**: Open **History**, play a recording, and drag the timeline to jump backward or forward.

Two-language packs enable auto-mix automatically. You can also turn auto-mix on or off under **Settings → Auto-mix languages** or in the Dictate card.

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
