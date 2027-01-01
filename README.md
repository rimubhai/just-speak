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
  <a href="https://github.com/rimubhai/just-speak/releases/latest"><img src="https://img.shields.io/github/v/release/rimubhai/just-speak?color=10b981" alt="Latest Release"></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-MIT-black.svg" alt="MIT License"></a>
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

## Download

Grab the latest prebuilt release for **macOS**, **Windows**, or **Linux** from [GitHub Releases](https://github.com/rimubhai/just-speak/releases/latest).

| Platform | Asset | Status | Default Shortcut |
|---|---|---|---|
| **macOS** (13+, Apple Silicon & Intel) | `Just-Speak-macOS.zip` | Full menu bar app (`Just Speak.app`), no Dock icon | `Control + Option` |
| **Windows** (10 / 11, 64-bit) | `just-speak-windows.exe` | Full system tray app, no console window, WebView2 panel | `Ctrl + Alt` |
| **Linux** (x86_64) | `just-speak-linux` | XDG config/data paths + CLI (`--transcribe`, `--test-mic`, `--test-hotkey`). Tray/hotkey daemon planned. | `Ctrl + Alt` |

---

## Quick Start

### macOS

1. Download `Just-Speak-macOS.zip` from [Releases](https://github.com/rimubhai/just-speak/releases/latest), unzip it, and move `Just Speak.app` to `/Applications` (or build locally with `sh scripts/bundle_macos.sh`).
2. Launch `Just Speak.app`.
3. Open **System Settings → Privacy & Security** and enable:
   - **Microphone** — to capture your voice.
   - **Accessibility** — to detect global shortcuts and type into other apps.

> **Tip:** Right-click the menu bar waveform icon to toggle between **Hold-to-Talk** and **Tap-to-Toggle**, open **Settings**, or quit. If you rebuild `Just Speak.app` with ad-hoc signing, toggle **Just Speak** off and back on in **Accessibility**.

### Windows

1. Download `just-speak-windows.exe` from [Releases](https://github.com/rimubhai/just-speak/releases/latest) (Windows 10/11 64-bit with Edge WebView2).
2. Run `just-speak-windows.exe` — it appears in the system tray near the clock with no console window.
3. Press `Ctrl + Alt` in any text field to dictate (or right-click the tray icon for Settings and Quit).

### Linux

1. Install the ALSA runtime library for your distro (see below).
2. Download `just-speak-linux` from [Releases](https://github.com/rimubhai/just-speak/releases/latest) and install it:
   ```sh
   mkdir -p ~/.local/bin
   curl -L -o ~/.local/bin/just-speak \
     https://github.com/rimubhai/just-speak/releases/download/v0.7.0/just-speak-linux
   chmod +x ~/.local/bin/just-speak
   just-speak --help
   ```
   *(Make sure `~/.local/bin` is in your `$PATH`.)*
3. Run diagnostics or transcribe audio directly:
   ```sh
   just-speak --test-mic
   just-speak --test-hotkey
   just-speak --transcribe audio.wav en   # or bn, en+bn
   ```
   *(Native Linux GUI tray/hotkey/paste daemon integration is planned as a follow-up.)*

### Install on Different Linux Distros

| Distro | Runtime dep (prebuilt binary) | Build deps (from source) |
|---|---|---|
| **Ubuntu / Debian / Mint / Pop!_OS** | `sudo apt update && sudo apt install -y libasound2` | `sudo apt install -y libasound2-dev pkg-config` |
| **Fedora / RHEL / Nobara** | `sudo dnf install -y alsa-lib` | `sudo dnf install -y alsa-lib-devel pkgconf-pkg-config` |
| **Arch / Manjaro / EndeavourOS** | `sudo pacman -S --needed alsa-lib` | `sudo pacman -S --needed alsa-lib pkgconf` |
| **openSUSE (Tumbleweed / Leap)** | `sudo zypper install -y libasound2` | `sudo zypper install -y alsa-devel pkg-config` |
| **Alpine Linux** | `sudo apk add alsa-lib` | `sudo apk add alsa-lib-dev pkgconfig` |

> **Tip (Ubuntu 24.04+):** If `libasound2` is unavailable, install `libasound2t64` instead (`sudo apt install -y libasound2t64`).

To install from source with the `.desktop` autostart entry on any distro:
```sh
cargo build --release
sh scripts/install_linux.sh
```

---

## Build from Source

Requires [Rust](https://rustup.rs) (edition 2024). On Linux, also install `libasound2-dev pkg-config`.

```sh
git clone https://github.com/rimubhai/just-speak.git
cd just-speak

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

# Linux install (.desktop entry + ~/.local/bin/just-speak)
sh scripts/install_linux.sh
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
