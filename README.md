<p align="center">
  <img src="assets/icon.png" width="128" alt="Just Speak icon">
</p>

<h1 align="center">Just Speak</h1>

<p align="center">
  Private, local voice-to-text right in your menu bar or system tray.<br>
  Powered by Telegram's native Rust <strong>TinyASR</strong> across 75+ languages.
</p>

Just Speak is a lightweight, native Rust dictation app derived from [Bolo](https://github.com/ferdousmikdad/bolo). It runs silently in the macOS menu bar (no Dock icon) or Windows system tray (no console window), listens only when you trigger your shortcut, transcribes entirely on your computer, and writes directly where your cursor is.

## Features

- **Native & Lean:** Pure Rust + vendored Apache-2.0 `tinyasr` engine. No Electron, no Tauri, no cloud account.
- **75+ Languages + `tinylid` Auto-Detection:** Download only the `.tzf` language packs you need (~30–40 MB each) from `TelegramMessenger/TinyASR`, with Silero VAD silence filtering.
- **Configurable Idle Unload:** Models stay warm on a dedicated background thread and unload automatically after `idle_unload_minutes` (default `5`; set `0` to keep warm forever).
- **Offline Model Directory:** Point `JUST_SPEAK_MODELS_DIR` to a local folder of `.tzf`, `tinylid.bin`, and `silero_vad.onnx` files for 100% offline use.
- **Modifier-Only Global Hotkey:**
  - **macOS default:** `Control + Option`
  - **Windows / Linux default:** `Ctrl + Alt`
  - **Modes:** `Hold-to-Talk` (default) or `Tap-to-Toggle`, switchable in the UI or `settings.txt` (`press_once=yes`).
  - Pressing any other key while holding modifiers cancels the chord immediately so IDE/window-snapping shortcuts are never hijacked.
- **Unicode-Safe Injection:** Streams text directly into the active app (Latin, Bengali, Arabic, CJK, Cyrillic, Devanagari, and more) while staying out of password fields.
- **Local History & Saved Notes:** Stored only on your machine in `words.json`.

## Permissions (macOS)

Open **System Settings > Privacy & Security** and enable:
1. **Microphone** — required to capture speech.
2. **Accessibility** — required for global shortcut detection and typing into other apps.

## Build & Run

```sh
# Check, lint, and run offline unit tests
cargo check --all-targets
cargo clippy --all-targets -- -D warnings
cargo test -- --skip it_hears_while_one_speaks_and_after --skip mixed::tests::

# Release build
cargo build --release

# Bundle macOS app (target/installer/Just Speak.app)
sh scripts/bundle_macos.sh

# Build Windows installer (requires mingw-w64 & makensis)
sh installer/windows/build.sh
```

## CLI Diagnostics

```sh
just-speak --help
just-speak --test-mic
just-speak --test-hotkey
just-speak --transcribe path/to/audio.wav en   # or bn, en+bn
```

## Data Locations

| Platform | Settings & History | Models |
|---|---|---|
| **macOS** | `~/Library/Application Support/Just Speak/` | `~/Library/Application Support/Just Speak/languages/` |
| **Windows** | `%APPDATA%\Just Speak\` | `%LOCALAPPDATA%\Just Speak\languages\` |

## Credits & Licensing

Just Speak's code is released under the [MIT License](LICENSE). Full attribution is preserved in [THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md):

- **Upstream app:** [Bolo](https://github.com/ferdousmikdad/bolo) by Ferdous Mikdad (MIT)
- **Speech engine:** [tinyasr](https://github.com/dkaraush/tinyasr) by dkaraush (Apache-2.0, vendored at commit `c2e03f26442ab2e4b9e14c3919a85eede2f86d84`)
- **Models & language detection:** [TelegramMessenger/TinyASR](https://huggingface.co/TelegramMessenger/TinyASR) (Apache-2.0)
- **Voice activity detection:** [Silero VAD](https://github.com/snakers4/silero-vad) (MIT)
