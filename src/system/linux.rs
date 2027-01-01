//! Just Speak on Linux.
//!
//! Provides XDG-compliant configuration/model paths and full CLI support
//! (`--test-mic`, `--test-hotkey`, `--transcribe`). Native tray/global-hotkey
//! daemon integration is planned as a follow-up.

use std::path::PathBuf;

use crate::app::Places;

#[allow(dead_code)]
pub const NO_SOUND: &str =
    "I hear nothing. Check your microphone settings and PipeWire/PulseAudio permissions.";

fn xdg_dir(env: &str, fallback_suffix: &str) -> PathBuf {
    std::env::var_os(env)
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(fallback_suffix)))
        .unwrap_or_else(|| PathBuf::from("."))
        .join("just-speak")
}

/// XDG standard directories for settings, transcripts, and downloaded models.
pub fn places() -> Places {
    let config = xdg_dir("XDG_CONFIG_HOME", ".config");
    let data = xdg_dir("XDG_DATA_HOME", ".local/share");
    let languages = std::env::var_os("JUST_SPEAK_MODELS_DIR")
        .map_or_else(|| data.join("languages"), PathBuf::from);
    Places {
        settings: config.join("settings.txt"),
        words: data.join("words.json"),
        languages,
    }
}

pub fn run() {
    let places = places();
    eprintln!(
        "Just Speak Linux GUI tray/hotkey daemon is not yet implemented.\n\
         CLI diagnostics and offline transcription work now:\n\
         \tjust-speak --test-mic\n\
         \tjust-speak --test-hotkey\n\
         \tjust-speak --transcribe <file.wav> [lang]\n\
         Config: {}\n\
         Models: {}",
        places.settings.display(),
        places.languages.display()
    );
}
