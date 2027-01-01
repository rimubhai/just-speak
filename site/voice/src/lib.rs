//! What site/public/listen.js calls. The page gives a language and sound, and
//! gets words. One language for each time this is started.

use std::cell::{Cell, RefCell};

use tinyasr::{Event, Files, Models, Options, Session, Word};

#[path = "../../../src/sixteen.rs"]
mod sixteen;
use sixteen::Sixteen;

#[link(wasm_import_module = "env")]
unsafe extern "C" {
    /// Seconds, by the clock of the browser.
    safe fn now() -> f64;
}

struct Listen {
    session: Session<'static>,
    sixteen: Sixteen,
    /// The sentences that ended.
    sure: String,
    /// The words that may still change.
    open: String,
}

thread_local! {
    static MODELS: Cell<Option<&'static Models>> = const { Cell::new(None) };
    static LISTEN: RefCell<Option<Listen>> = const { RefCell::new(None) };
    static WORDS: RefCell<String> = const { RefCell::new(String::new()) };
}

/// Room for `count` numbers of 4 bytes, which the page fills.
#[unsafe(no_mangle)]
pub extern "C" fn room(count: usize) -> *mut f32 {
    Vec::leak(vec![0.0; count]).as_mut_ptr()
}

/// # Safety
/// `at` is from `room(count)` and is not used after this.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn leave(at: *mut f32, count: usize) {
    // SAFETY: `room` made it with this size.
    drop(unsafe { Vec::from_raw_parts(at, count, count) });
}

/// Reads the files, given in bytes, into memory.
///
/// # Safety
/// Both are in memory for the time of this call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn load(asr: *const u8, asr_size: usize, quiet: *const u8, quiet_size: usize) -> bool {
    // SAFETY: the caller sees to it.
    let files = unsafe {
        Files {
            asr: std::slice::from_raw_parts(asr, asr_size),
            vad: std::slice::from_raw_parts(quiet, quiet_size),
        }
    };
    let Ok(models) = Models::load(files) else {
        return false;
    };
    MODELS.set(Some(Box::leak(Box::new(models))));
    true
}

/// Someone begins to speak, in this language.
///
/// # Safety
/// The code is in memory for the time of this call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn start(code: *const u8, size: usize, rate: u32) -> bool {
    // SAFETY: the caller sees to it.
    let code = String::from_utf8_lossy(unsafe { std::slice::from_raw_parts(code, size) });
    let options = Options {
        clock: Some(Box::new(|| now())),
        ..Options::default()
    };
    let listen = MODELS.get().and_then(|models| Session::new(models, &code, options).ok()).map(|session| Listen {
        session,
        sixteen: Sixteen::new(rate),
        sure: String::new(),
        open: String::new(),
    });
    let good = listen.is_some();
    LISTEN.set(listen);
    good
}

/// # Safety
/// The sound is in memory for the time of this call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn hear(sound: *const f32, count: usize) {
    // SAFETY: the caller sees to it.
    let sound = unsafe { std::slice::from_raw_parts(sound, count) };
    LISTEN.with_borrow_mut(|listen| {
        if let Some(listen) = listen {
            let sound = listen.sixteen.take(sound);
            let events = listen.session.push(&sound);
            listen.take(events);
        }
    });
}

#[unsafe(no_mangle)]
pub extern "C" fn end() {
    LISTEN.with_borrow_mut(|listen| {
        if let Some(listen) = listen {
            let events = listen.session.finish();
            listen.take(events);
            listen.open.clear();
        }
    });
}

/// How long the words up to now are; `words_at` says where.
#[unsafe(no_mangle)]
pub extern "C" fn words() -> usize {
    let words = LISTEN.with_borrow(|listen| {
        listen.as_ref().map_or(String::new(), |one| format!("{}{}", one.sure, one.open).trim().to_owned())
    });
    let size = words.len();
    WORDS.set(words);
    size
}

#[unsafe(no_mangle)]
pub extern "C" fn words_at() -> *const u8 {
    WORDS.with_borrow(|words| words.as_ptr())
}

impl Listen {
    fn take(&mut self, events: Vec<Event>) {
        for event in events {
            match event {
                Event::Commit(words) => {
                    self.sure += &written(&words);
                    self.open.clear();
                }
                Event::Partial { open, tail } => self.open = written(&open) + &written(&tail),
                _ => {}
            }
        }
    }
}

/// Each word has its space before it, where the language has one.
fn written(words: &[Word]) -> String {
    words.iter().map(|word| if word.join { word.text.clone() } else { format!(" {}", word.text) }).collect()
}
