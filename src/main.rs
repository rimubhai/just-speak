//! Just Speak: speak, and it is written, in its window or where the cursor is.
//! Everything happens on this computer; only the languages come from the
//! internet, once each, and optionally an update check.

#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod app;
mod engine;
mod languages;
mod mic;
mod mixed;
mod newer;
mod page;
mod settings;
mod shelf;
mod shortcut;
mod sixteen;
mod steady;
mod store;
mod system;
mod wav;
mod worker;

use std::{
    path::Path,
    time::{Duration, Instant},
};

fn main() {
    let words: Vec<String> = std::env::args().skip(1).collect();
    match words.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        ["--help"] | ["-h"] => print_help(),
        ["--test-mic"] => test_mic(),
        ["--test-hotkey"] => test_hotkey(),
        // To check languages without a microphone: `en`, `bn`, or `en+bn`.
        ["--transcribe", sound] => run_transcribe(Path::new(sound), "en"),
        ["--transcribe", sound, codes] | ["--file", sound, codes] => {
            run_transcribe(Path::new(sound), codes);
        }
        #[cfg(all(debug_assertions, target_os = "macos"))]
        ["--try-writing"] => system::try_out::run(),
        _ => system::run(),
    }
}

fn print_help() {
    println!(
        "Just Speak v{}\n\
         \n\
         Usage:\n\
         \tjust-speak                          Start the menu bar / system tray app\n\
         \tjust-speak --quiet                  Start silently without opening the panel\n\
         \tjust-speak --test-mic               List microphones and sample peak/RMS for 2s\n\
         \tjust-speak --test-hotkey            Report shortcut configuration and permissions\n\
         \tjust-speak --transcribe <wav> [lg]  Transcribe a 16-bit WAV file (default: en)\n",
        env!("CARGO_PKG_VERSION")
    );
}

fn run_transcribe(sound: &Path, codes: &str) {
    match from_file(sound, codes) {
        Ok(words) => println!("{words}"),
        Err(why) => {
            eprintln!("{why}");
            std::process::exit(1);
        }
    }
}

fn test_mic() {
    let devices = mic::all();
    println!("Input devices ({}):", devices.len());
    for (name, id) in &devices {
        println!("  - {name} ({id})");
    }
    let open = match mic::open("") {
        Ok(open) => open,
        Err(why) => {
            eprintln!("Microphone error: {why}");
            std::process::exit(1);
        }
    };
    println!("Opened default microphone at {} Hz. Listening for 2s...", open.rate);
    let deadline = Instant::now() + Duration::from_secs(2);
    let (mut samples, mut peak, mut sum_sq) = (0usize, 0.0_f32, 0.0_f64);
    while Instant::now() < deadline {
        if let Ok(chunk) = open.sound.recv_timeout(Duration::from_millis(100)) {
            for s in chunk {
                let a = s.abs();
                if a > peak {
                    peak = a;
                }
                sum_sq += f64::from(s) * f64::from(s);
                samples += 1;
            }
        }
    }
    if samples == 0 {
        println!("Received 0 samples (check Microphone permission in System Settings).");
    } else {
        let rms = (sum_sq / samples as f64).sqrt();
        println!("Captured {samples} samples — peak: {peak:.4}, rms: {rms:.4}");
    }
}

fn test_hotkey() {
    let places = system::places();
    let settings = settings::Settings::read(&places.settings);
    let shortcut = shortcut::Shortcut::chosen(&settings.shortcut);
    let mode = if settings.hands_free {
        "Tap-to-Toggle"
    } else {
        "Hold-to-Talk"
    };
    println!("Shortcut: {} ({})", shortcut.title(), shortcut.name());
    println!("Mode:     {mode}");
    println!("Enabled:  {}", settings.on);
    println!("Idle:     {} min (0 = never unload)", settings.idle_unload_minutes);
    println!("Config:   {}", places.settings.display());
    println!("Models:   {}", places.languages.display());
    #[cfg(target_os = "macos")]
    println!("{}", system::permissions_summary());
}

fn from_file(sound: &Path, codes: &str) -> Result<String, String> {
    let (sound, rate) = wav::read(sound)?;
    let shelf = shelf::Shelf::new(system::places().languages);
    let find = |code| languages::find(code).ok_or(format!("I do not know {code}."));
    let all = codes.split('+').map(find).collect::<Result<Vec<_>, _>>()?;
    let look = (all.len() > 1).then_some(languages::AUTO);
    let codes = all.iter().map(|one| one.code).chain(look);
    for file in codes.flat_map(languages::needs) {
        if !shelf.has(file) {
            shelf.bring(file)?;
        }
    }
    let sound = sixteen::Sixteen::new(rate).take(&sound);
    match worker::written(&engine::Voice::new(shelf), &sound, &all)? {
        worker::Done::Said(said) => Ok(said.words),
        _ => Ok(String::new()),
    }
}
