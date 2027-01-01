//! Whether there is a newer Just Speak: once a day its website is asked for one
//! line, the number of the newest. Nothing is sent with it.

use std::{
    process::Stdio,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    thread,
    time::{Duration, SystemTime},
};

use crate::shelf;

/// Where the user gets it.
pub const SITE: &str = "https://github.com/rimubhai/just-speak";
const DAY: Duration = Duration::from_hours(24);
/// When a day is over is looked at this often: a computer that slept does not
/// count the time. After a start the internet is often not there at once.
const LOOK: Duration = Duration::from_mins(10);
const FIRST: Duration = Duration::from_secs(15);

#[derive(Clone, Default)]
pub struct Newer {
    /// The user wants to know.
    on: Arc<AtomicBool>,
    found: Arc<Mutex<Option<String>>>,
}

impl Newer {
    /// Looks from now on, beside everything else.
    pub fn look(&self) {
        let own = self.clone();
        thread::spawn(move || {
            let mut last: Option<SystemTime> = None;
            thread::sleep(FIRST);
            loop {
                let over = last.is_none_or(|last| last.elapsed().is_ok_and(|time| time >= DAY));
                if over
                    && own.on.load(Ordering::Relaxed)
                    && let Some(line) = ask()
                {
                    last = Some(SystemTime::now());
                    own.found(&line);
                }
                thread::sleep(LOOK);
            }
        });
    }

    pub fn turn(&self, on: bool) {
        self.on.store(on, Ordering::Relaxed);
    }

    pub fn found(&self, line: &str) {
        let number = numbers(line).filter(|new| Some(*new) > numbers(env!("CARGO_PKG_VERSION")));
        let text = number.map(|[a, b, c]| format!("{a}.{b}.{c}"));
        *self.found.lock().unwrap_or_else(|e| e.into_inner()) = text;
    }

    /// Its number.
    pub fn get(&self) -> Option<String> {
        let on = self.on.load(Ordering::Relaxed);
        let found = self.found.lock().unwrap_or_else(|e| e.into_inner());
        found.clone().filter(|_| on)
    }
}

/// `1.2.3`, and nothing else: it comes from the internet.
fn numbers(line: &str) -> Option<[u16; 3]> {
    let mut parts = line.trim().split('.').map(|part| {
        let good = part.bytes().all(|one| one.is_ascii_digit());
        good.then(|| part.parse().ok()).flatten()
    });
    let all = [parts.next()??, parts.next()??, parts.next()??];
    parts.next().is_none().then_some(all)
}

fn ask() -> Option<String> {
    // To try it out with a site on this computer.
    let own = cfg!(debug_assertions).then(|| std::env::var("JUST_SPEAK_SITE").ok());
    let site = own.flatten();
    let proto = if site.is_some() { "=http" } else { "=https" };
    let site = site.as_deref().unwrap_or(SITE);
    let out = shelf::curl()
        .args(["-q", "-fsS", "--proto", proto])
        .args(["--max-time", "20", "--max-filesize", "100"])
        .arg(format!("{site}/version.txt"))
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .ok()?;
    out.status.success().then_some(())?;
    String::from_utf8(out.stdout).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_newer_one_is_told() {
        let newer = Newer::default();
        newer.turn(true);
        newer.found("999.0.10\n");
        assert_eq!(newer.get().as_deref(), Some("999.0.10"));
        newer.turn(false);
        assert_eq!(newer.get(), None);
        newer.turn(true);
        for line in [
            env!("CARGO_PKG_VERSION"),
            "0.6.1",
            "",
            "999",
            "999.1.x",
            "999.1.1.1",
            "<html>",
            "+999.1.1",
        ] {
            newer.found(line);
            assert_eq!(newer.get(), None, "{line}");
        }
        assert!(numbers("0.10.0") > numbers("0.9.9"));
    }
}
