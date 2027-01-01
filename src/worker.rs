//! Hears and writes down, on a thread of its own. The language is read when
//! the user first speaks and leaves the memory after some minutes of quiet.

use std::{
    sync::{
        Arc, Mutex, MutexGuard,
        mpsc::{Receiver, RecvTimeoutError, Sender, TryRecvError, channel},
    },
    thread,
    time::{Duration, Instant},
};

use crate::{
    engine::Voice, languages::Language, mic, mixed::Mixed, shelf::Shelf, sixteen::Sixteen,
};

/// Default minutes before unloading models from memory when idle.
const DEFAULT_IDLE: Duration = Duration::from_secs(300);
/// The end of the last word often comes after the key was let go.
const TAIL: Duration = Duration::from_millis(250);
/// A microphone that gives nothing for this long is not there.
const DEAF: Duration = Duration::from_secs(3);
const LONGEST: Duration = Duration::from_secs(600);
const TURN: Duration = Duration::from_millis(30);

pub enum Job {
    /// Open this microphone and hear these languages. `look`: find out which
    /// of them it is.
    Begin {
        number: u64,
        microphone: String,
        languages: Vec<&'static Language>,
        look: bool,
        idle_unload_minutes: u32,
    },
    End,
    Cancel,
    /// Write down what waited for its language to come.
    Waited {
        number: u64,
        languages: Vec<&'static Language>,
    },
}

#[derive(Clone, Debug, PartialEq)]
pub struct Said {
    pub words: String,
    /// Its code, or more than one: `en+bn`.
    pub language: String,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Done {
    Said(Said),
    Nothing,
    /// The sound waits until this language is here.
    Missing(&'static Language),
    Failed(String),
}

/// What of one time of speaking is known.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Heard {
    /// Which time it is.
    pub number: u64,
    /// All the words, the newest may still change.
    pub words: String,
    /// Those that can be written into other programs. It only grows.
    pub steady: String,
    /// How loud it is now, 0 to 1.
    pub level: f32,
    pub done: Option<Done>,
}

#[derive(Clone, Default)]
pub struct Now(Arc<Mutex<Heard>>);

impl Now {
    fn lock(&self) -> MutexGuard<'_, Heard> {
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub fn get(&self) -> Heard {
        self.lock().clone()
    }

    #[cfg(test)]
    pub fn set(&self, heard: Heard) {
        *self.lock() = heard;
    }

    fn begin(&self, number: u64) {
        *self.lock() = Heard {
            number,
            ..Heard::default()
        };
    }

    fn done(&self, done: Result<Done, String>) {
        let mut heard = self.lock();
        heard.level = 0.0;
        heard.done = Some(done.unwrap_or_else(Done::Failed));
    }
}

pub fn start(shelf: Shelf) -> (Sender<Job>, Now) {
    let (jobs, todo) = channel();
    let now = Now::default();
    let ours = now.clone();
    thread::spawn(move || run(Voice::new(shelf), &todo, &ours));
    (jobs, now)
}

fn run(mut voice: Voice, todo: &Receiver<Job>, now: &Now) {
    // Sound of a language that is not here yet.
    let mut waits = Vec::new();
    let mut idle = Some(DEFAULT_IDLE);
    loop {
        let next = match idle {
            Some(duration) => todo.recv_timeout(duration),
            None => todo.recv().map_err(|_| RecvTimeoutError::Disconnected),
        };
        match next {
            Err(RecvTimeoutError::Timeout) => voice.keep(&[]),
            Err(RecvTimeoutError::Disconnected) => return,
            Ok(Job::Begin {
                number,
                microphone,
                languages,
                look,
                idle_unload_minutes,
            }) => {
                idle = (idle_unload_minutes > 0)
                    .then(|| Duration::from_secs(u64::from(idle_unload_minutes) * 60));
                now.begin(number);
                waits.clear();
                voice.keep(&languages);
                let mut ear = match Ear::new(&microphone, todo, now) {
                    Ok(ear) => ear,
                    Err(why) => {
                        now.done(Err(why));
                        continue;
                    }
                };
                now.done(hear(&voice, &mut ear, &languages, look, now, &mut waits));
            }
            Ok(Job::Waited { number, languages }) => {
                now.begin(number);
                voice.keep(&languages);
                now.done(written(&voice, &waits, &languages));
            }
            Ok(Job::End | Job::Cancel) => {}
        }
    }
}

/// The words of a sound that ended.
pub fn written(
    voice: &Voice,
    sound: &[f32],
    languages: &[&'static Language],
) -> Result<Done, String> {
    if let [one] = languages {
        return Ok(said(voice.whole(one, sound)?, one.code.into()));
    }
    let mut mixed = Mixed::new(voice, languages, true)?.no_other();
    mixed.hear(sound)?;
    mixed.end()?;
    Ok(said(mixed.words(), mixed.languages()))
}

fn said(words: String, language: String) -> Done {
    if words.is_empty() {
        Done::Nothing
    } else {
        Done::Said(Said { words, language })
    }
}

enum Piece {
    Sound(Vec<f32>),
    /// The last piece.
    End(Vec<f32>),
    Cancel,
}

/// The open microphone, until the user is done.
struct Ear<'a> {
    open: Option<mic::Open>,
    sixteen: Sixteen,
    todo: &'a Receiver<Job>,
    now: &'a Now,
    start: Instant,
    last: Instant,
    ends: Option<Instant>,
    any: bool,
}

impl<'a> Ear<'a> {
    fn new(microphone: &str, todo: &'a Receiver<Job>, now: &'a Now) -> Result<Self, String> {
        let open = mic::open(microphone)?;
        Ok(Self {
            sixteen: Sixteen::new(open.rate),
            open: Some(open),
            todo,
            now,
            start: Instant::now(),
            last: Instant::now(),
            ends: None,
            any: false,
        })
    }

    fn next(&mut self) -> Piece {
        loop {
            match self.todo.try_recv() {
                Ok(Job::End) => self.ends = Some(Instant::now() + TAIL),
                Ok(Job::Cancel) | Err(TryRecvError::Disconnected) => return Piece::Cancel,
                _ => {}
            }
            if self.start.elapsed() > LONGEST && self.ends.is_none() {
                self.ends = Some(Instant::now());
            }
            let Some(open) = &self.open else {
                return Piece::End(Vec::new());
            };
            let mut end = false;
            let mut sound = Vec::new();
            match open.sound.recv_timeout(TURN) {
                Ok(first) => {
                    // What waited comes in one go.
                    sound = first;
                    self.last = Instant::now();
                }
                // Its end, as when it is pulled out: keep what was said.
                Err(RecvTimeoutError::Disconnected) => end = true,
                Err(RecvTimeoutError::Timeout) => end = self.last.elapsed() > DEAF,
            }
            sound.extend(open.sound.try_iter().flatten());
            end |= self.ends.is_some_and(|end| Instant::now() >= end);
            if sound.is_empty() && !end {
                continue;
            }
            self.any |= sound.iter().any(|one| *one != 0.0);
            self.now.lock().level = loud(&sound);
            let sound = self.sixteen.take(&sound);
            if end {
                // The microphone closes now, not when the words are ready.
                self.open = None;
                return Piece::End(sound);
            }
            return Piece::Sound(sound);
        }
    }

    /// Whether there was only nothing: macOS and Windows give that when the
    /// microphone is not allowed.
    fn deaf(&self) -> bool {
        !self.any && self.start.elapsed() > Duration::from_millis(700)
    }
}

/// From the open microphone to the last word. What is said while the
/// language is read waits.
fn hear(
    voice: &Voice,
    ear: &mut Ear,
    languages: &[&'static Language],
    look: bool,
    now: &Now,
    waits: &mut Vec<f32>,
) -> Result<Done, String> {
    let mut mixed = Mixed::new(voice, languages, look)?;
    let mut end = false;
    while !end {
        let sound = match ear.next() {
            Piece::Cancel => return Ok(Done::Nothing),
            Piece::Sound(sound) => sound,
            Piece::End(sound) => {
                end = true;
                sound
            }
        };
        mixed.hear(&sound)?;
        show(now, &mixed);
    }
    if ear.deaf() {
        return Err(crate::system::NO_SOUND.into());
    }
    if let Some(one) = mixed.end()? {
        *waits = mixed.sound();
        return Ok(Done::Missing(one));
    }
    show(now, &mixed);
    Ok(said(mixed.words(), mixed.languages()))
}

fn show(now: &Now, mixed: &Mixed) {
    let (words, steady) = (mixed.words(), mixed.steady());
    let mut heard = now.lock();
    heard.words = words;
    heard.steady = steady;
}

/// How loud speech is, with quiet speech still well above nothing.
fn loud(sound: &[f32]) -> f32 {
    let power = sound.iter().map(|one| one * one).sum::<f32>() / sound.len().max(1) as f32;
    let decibel = 10.0 * power.max(1e-9).log10();
    ((decibel + 55.0) / 40.0).clamp(0.0, 1.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn loud_goes_from_nothing_to_one() {
        assert_eq!(loud(&[]), 0.0);
        assert_eq!(loud(&[0.0; 100]), 0.0);
        let quiet = loud(&[0.01; 100]);
        assert!(quiet > 0.2 && quiet < 0.6, "{quiet}");
        assert_eq!(loud(&[1.0; 100]), 1.0);
    }
}
