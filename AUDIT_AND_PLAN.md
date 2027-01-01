# Audit & Migration Plan: `bolo` -> `Just Speak` (`just-speak`)

## 1. Repository & Git State (Phase 0)
- **Current branch:** `main`
- **Current HEAD:** `bd992c2` (original `ferdousmikdad/bolo` commit history intact, starting from `cfa84ff`)
- **Current `origin`:** `https://github.com/ferdousmikdad/bolo.git`
  - *Note:* Target remote URL was provided as placeholder `[YOUR_NEW_GIT_REMOTE_URL]`. `.git` is preserved untouched; run `git remote set-url origin <URL>` once you create your repo.
- **Rust toolchain:** `rustc 1.100.1`, `cargo 1.100.1`
- **Upstream licensing:**
  - `bolo`: MIT License (`Copyright (c) 2026 Ferdous Mikdad`) — preserved in `LICENSE` / `NOTICE` attribution.
  - `tinyasr/`: Vendored Apache-2.0 source copied unchanged from `https://github.com/dkaraush/tinyasr` at commit `c2e03f26442ab2e4b9e14c3919a85eede2f86d84` (already Apache-2.0, NOT the older GPL-3.0 crates.io `0.1.0` release).
  - Silero VAD: MIT License.
  - `tinylid`: derived from OpenAI Whisper tiny encoder (MIT).
  - WebView2 loader (Windows only): BSD License.
  - Full third-party notices preserved in `THIRD-PARTY-NOTICES.md`.

## 2. Current Stack & Architecture Audit
`bolo` is **already a lean, native, pure-Rust application** — no Electron, no Tauri, no heavy JS runtime:
- **Edition:** Rust 2024
- **Dependencies:**
  - `cpal = "0.18.2"` (cross-platform microphone capture)
  - `flate2 = "1.1.11"` (gzip decompression for `.tzf.gz` model packs)
  - `sha2 = "0.11.3"` (SHA-256 verification of downloaded models)
  - `serde = "1"`, `serde_json = "1.0.157"` (history/notes JSON storage + webview IPC)
  - `tinyasr = { path = "tinyasr" }` (Apache-2.0 vendored native Rust ASR, `opt-level = 3` in both dev and release)
  - macOS: `block2`, `objc2`, `objc2-app-kit`, `objc2-core-foundation`, `objc2-core-graphics`, `objc2-foundation`, `objc2-web-kit`
  - Windows: `raw-window-handle`, `wry`, `windows`, `windows-sys`
- **ASR Engine (`src/engine.rs`, `src/mixed.rs`, `tinyasr/`):**
  - Already supports all 75+ languages (37 `.tzf` packs), `tinylid` auto-detection, Silero VAD filtering, streaming partial/committed words (`Session`), and full-context final transcription (`Transcription`).
  - Downloads `.tzf.gz`, `tinylid.bin`, and `silero_vad.onnx` on demand from `TelegramMessenger/TinyASR` (Hugging Face) with `.part` resume and SHA-256 verification via system `curl`.
  - Runs on a dedicated background worker thread (`src/worker.rs`) with automatic idle unload after 5 minutes.
- **UI & System Integration (`src/system/`):**
  - macOS: `NSApplicationActivationPolicy::Accessory` (no Dock icon), `NSStatusItem` menu bar icon with monochrome template images (`menu.png`, `menu-on.png`), right-click `NSMenu`, floating recording bubble, optional `WKWebView` popover/window for history/notes/settings, `Carbon` `RegisterEventHotKey` + `NSEvent` global/local monitors for modifier-only shortcuts (e.g. `Control + Option`), `CGEvent` unicode typing with secure-input password guard.
  - Windows: `#![cfg_attr(all(windows, not(test)), windows_subsystem = "windows")]`, system tray icon, `WH_KEYBOARD_LL` / key watcher, `SendInput` unicode typing, `wry` WebView2 panel.
  - Linux: **Missing** (`src/system/mod.rs` only declares `mac` and `windows`).

## 3. Brand Reference Inventory
`rg -i "bolo|ferdousmikdad|বলো"` found references across:
- **Build & Metadata:** `Cargo.toml`, `build.rs`, `README.md`, `THIRD-PARTY-NOTICES.md`
- **Rust source (`src/`):** `main.rs`, `app.rs`, `mic.rs`, `newer.rs`, `page.html`, `page.rs`, `settings.rs`, `shelf.rs`, `shortcut.rs`, `store.rs`, `wav.rs`
- **macOS system:** `src/system/mac.rs`, `bubble.rs`, `hot.rs`, `launch.rs`, `menu.rs`, `try_out.rs`, `window.rs`, `write.rs`
- **Windows system:** `src/system/windows.rs`, `bubble.rs`, `keys.rs`, `menu.rs`, `window.rs`, `write.rs`
- **Installers & Assets:** `installer/mac/Info.plist`, `installer/mac/build.sh`, `installer/windows/bolo.nsi`, `installer/windows/bolo.rc`, `installer/windows/build.sh`, `assets/bolo.ico`
- **Website & Banners (legacy upstream marketing):** `site/`, `banner/` (can be kept separate or updated during rebrand)

## 4. Key Gaps & Planned Improvements (Phases 1–5)
1. **Phase 1 — Complete Rebrand (`bolo` -> `Just Speak`)**
   - Crate/binary name: `just-speak`
   - Display name: `Just Speak`
   - Bundle ID: `dev.rimubhai.just-speak`
   - LaunchAgent label: `dev.rimubhai.just-speak.start`
   - Config/cache/data directory: `Just Speak` (macOS `~/Library/Application Support/Just Speak`, Windows `%APPDATA%\Just Speak` / `%LOCALAPPDATA%\Just Speak`, Linux `$XDG_CONFIG_HOME/just-speak` / `$XDG_DATA_HOME/just-speak`), with automatic read-fallback warning if a legacy `Bolo` directory exists.
   - Env vars: `JUST_SPEAK_SOUND`, `JUST_SPEAK_FOLDER`, `JUST_SPEAK_SITE`, `JUST_SPEAK_SIGN`.
   - Objective-C class names: `JustSpeakMenu`, `JustSpeakStart`, etc.
   - Carbon hotkey signature: `b"JSpk"`, CGEvent marker: `0x4a53_706b`.
   - Update `Cargo.toml`, `build.rs`, `installer/mac/*`, `installer/windows/*`, `README.md`, `THIRD-PARTY-NOTICES.md`, `src/page.html`, and all Rust source strings.
   - Rename `installer/windows/bolo.{nsi,rc}` -> `just-speak.{nsi,rc}` and `assets/bolo.ico` -> `just-speak.ico`.
2. **Phase 2 — Native TinyASR Engine Enhancements**
   - Configurable `idle_unload_minutes` in `Settings` (default 5 min, 0 = never unload), wired into `src/worker.rs`.
   - Local `.tzf` / `.tzf.gz` model directory override (`JUST_SPEAK_MODELS_DIR` or `models_dir` setting) for 100% offline use.
   - Keep `tinyasr` vendored Apache-2.0 source intact with `opt-level = 3`.
   - Verify `tinylid` + Silero VAD + streaming/full-context transcription paths work cleanly.
3. **Phase 3 — Hotkey Refinement & Defaults**
   - Default hotkey: `control+option` on macOS, `ctrl+alt` on Windows & Linux.
   - Configurable mode: `Hold-to-Talk` (`press_once=no`) vs `Tap-to-Toggle` (`press_once=yes`).
   - Preserve chord cancellation (`Stage::Spoiled`) when any non-modifier key or mouse click occurs while holding modifiers.
   - Preserve debounce / arming threshold and accidental tap guard.
4. **Phase 4 — Audio & Text Injection Diagnostics**
   - Add CLI diagnostics: `--test-mic`, `--test-hotkey`, `--transcribe <file.wav> [codes]` (keeping `--file` alias for backward compatibility).
   - Keep lock-free/non-blocking audio capture on its dedicated thread with dynamic sample-rate conversion (`Sixteen` sinc resampler) and mono downmixing.
   - Keep Unicode-safe native injection (non-Latin scripts like Bengali, Arabic, CJK, Cyrillic, Devanagari) and secure password-field guard.
5. **Phase 5 — Packaging & Final Verification**
   - Tune release profile in `Cargo.toml` (`lto = "thin"`, `codegen-units = 1`, `strip = true`, `opt-level = 3` — fast inference + small binary).
   - Add `scripts/bundle_macos.sh` (builds `Just Speak.app` with `LSUIElement = true`, `NSMicrophoneUsageDescription`, `NSAccessibilityUsageDescription`).
   - Add `scripts/install_linux.sh` (`.desktop` autostart entry).
   - Update `README.md` with exact permissions, CLI diagnostics, and build instructions.
   - Gate every phase with `cargo check --all-targets`, `cargo clippy --all-targets -- -D warnings`, and `cargo test`.
