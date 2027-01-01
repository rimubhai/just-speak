<p align="center">
  <img src="assets/icon.png" width="112" alt="Just Speak">
</p>

<h1 align="center">Just Speak</h1>

<p align="center">
  <strong>Private, offline voice-to-text in your menu bar or system tray.</strong><br>
  Press a shortcut, speak, and your words appear right where your cursor is.<br>
  Built in pure Rust with Telegram's native <strong>TinyASR</strong> across 75+ languages.
</p>

<p align="center">
  <a href="https://github.com/rimubhai/just-speak/actions/workflows/ci.yml"><img src="https://github.com/rimubhai/just-speak/actions/workflows/ci.yml/badge.svg" alt="CI"></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-MIT-black.svg" alt="MIT License"></a>
  <img src="https://img.shields.io/badge/binary-1.6%20MB-10b981.svg" alt="1.6 MB binary">
  <img src="https://img.shields.io/badge/languages-75%2B-3b82f6.svg" alt="75+ languages">
</p>

---

## Why Just Speak

- **Zero cloud, zero account** — Speech is recognized 100% locally on your CPU. Your voice never leaves your device.
- **Tiny & native** — Pure Rust (~1.6 MB binary) + vendored Apache-2.0 `tinyasr`. No Electron, no Tauri, no background web server.
- **Instant global shortcut** — Hold (or tap) `Control + Option` on macOS or `Ctrl + Alt` on Windows to dictate into any app. Any other key cancels the chord immediately so IDE and window-snapping shortcuts stay untouched.
- **75+ languages with auto-detect** — Download only the ~30–40 MB language packs you use (`.tzf`), powered by `tinylid` language detection and Silero VAD silence filtering.
- **Unicode-safe everywhere** — Types cleanly into Latin, Bengali, Arabic, CJK, Cyrillic, Devanagari, and more, while automatically staying out of password fields.
- **Light when idle** — Keeps models warm on a background thread and unloads them automatically after `idle_unload_minutes` (default `5` min, configurable in Settings, `0` = never unload).

---

## Platform Support

| Platform | Status | Default Shortcut |
|---|---|---|
| **macOS** (13+, Apple Silicon & Intel) | Full menu bar app (`Just Speak.app`), no Dock icon | `Control + Option` |
| **Windows** (10 / 11, 64-bit) | Full system tray app, no console window, WebView2 panel | `Ctrl + Alt` |
| **Linux** | XDG config/data paths + CLI diagnostics (`--transcribe`, `--test-mic`, `--test-hotkey`). Tray/hotkey daemon planned. | `Ctrl + Alt` |

---

## Quick Start (macOS)

```sh
git clone https://github.com/rimubhai/just-speak.git
cd just-speak
sh scripts/bundle_macos.sh
open "target/installer/Just Speak.app"
```

Then open **System Settings → Privacy & Security** and enable:
1. **Microphone** — to capture your voice.
2. **Accessibility** — to detect global shortcuts and type into other apps.

> **Tip:** Right-click the menu bar waveform icon to quickly toggle between **Hold-to-Talk** and **Tap-to-Toggle**, open **Settings**, or quit.
> If you rebuild `Just Speak.app` with ad-hoc signing, toggle **Just Speak** off and back on in **Accessibility** so macOS trusts the new binary hash.

---

## Build from Source

Requires [Rust](https://rustup.rs) (edition 2024).

```sh
# Check, lint, and run offline unit tests
cargo check --all-targets
cargo clippy --all-targets -- -D warnings
cargo test -- --skip it_hears_while_one_speaks_and_after --skip mixed::tests::

# Release build
cargo build --release

# macOS app bundle (target/installer/Just Speak.app)
sh scripts/bundle_macos.sh

# Windows installer (cross-compile with mingw-w64 & makensis)
sh installer/windows/build.sh
```

---

## CLI Diagnostics

```sh
just-speak --help                        # Usage summary
just-speak --test-mic                    # List mics and measure live peak/RMS for 2s
just-speak --test-hotkey                 # Show shortcut, mode, paths, and macOS permissions
just-speak --transcribe audio.wav en     # Transcribe a 16-bit WAV file (en, bn, en+bn)
```

For **100% offline** deployments, point `JUST_SPEAK_MODELS_DIR` at a folder containing your `.tzf` language pack, `silero_vad.onnx`, and optionally `tinylid.bin`.

---

## Data Locations

| Platform | Settings & Transcripts | Downloaded Models |
|---|---|---|
| **macOS** | `~/Library/Application Support/Just Speak/` | `~/Library/Application Support/Just Speak/languages/` |
| **Windows** | `%APPDATA%\Just Speak\` | `%LOCALAPPDATA%\Just Speak\languages\` |
| **Linux** | `$XDG_CONFIG_HOME/just-speak/` | `$XDG_DATA_HOME/just-speak/languages/` |

---

## Credits & License

Just Speak's code is released under the [MIT License](LICENSE). Full attributions are in [THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md).

- **Upstream app:** [Bolo](https://github.com/ferdousmikdad/bolo) by Ferdous Mikdad (MIT)
- **Speech engine:** [tinyasr](https://github.com/dkaraush/tinyasr) by dkaraush (Apache-2.0)
- **Speech models & language detection:** [TelegramMessenger/TinyASR](https://huggingface.co/TelegramMessenger/TinyASR) (Apache-2.0)
- **Voice activity detection:** [Silero VAD](https://github.com/snakers4/silero-vad) (MIT)
