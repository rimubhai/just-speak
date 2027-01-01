//! What happens when, the same on every system: hold the key and speak, or
//! press it once and again when done, and the words are written while they
//! are said; or speak in Just Speak's own window.

use std::{path::PathBuf, sync::mpsc::Sender, time::Duration};

use serde_json::{Value, json};

use crate::{
    languages::{AUTO, Language, find},
    newer::Newer,
    page::{Ask, System},
    settings::Settings,
    shelf::Shelf,
    shortcut::Shortcut,
    store::{List, Store},
    worker::{self, Done, Heard, Job, Now},
};

/// Held this long, alone, before the microphone opens: a shortcut that begins
/// with the same keys does not open it.
const HOLD: Duration = Duration::from_millis(160);
/// Held longer than this, it is not a press.
const PRESS: Duration = Duration::from_millis(1000);
/// How long a note stays.
const NOTE: Duration = Duration::from_secs(4);
/// The words are ready long before this.
const LATE: Duration = Duration::from_secs(60);

#[derive(Clone, Copy, Debug, PartialEq)]
enum Stage {
    Quiet,
    /// The key went down.
    Down(Duration),
    /// It begins at the next look.
    Begins,
    /// The microphone is open.
    Hearing,
    /// Let go: the last words come.
    Ending(Duration),
    /// Another key came: wait until everything is let go.
    Spoiled,
}

#[derive(Clone, Copy)]
struct Press {
    since: Duration,
    /// No other key or button came with it.
    alone: bool,
}

/// What the bubble shows.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Shown {
    pub words: String,
    /// The bars beside the words, while it hears.
    pub level: Option<f32>,
}

/// Where everything is kept.
pub struct Places {
    pub settings: PathBuf,
    pub words: PathBuf,
    pub languages: PathBuf,
}

pub struct App {
    pub settings: Settings,
    pub store: Store,
    pub shelf: Shelf,
    pub newer: Newer,
    /// Sound waits for this language to come.
    pub waits: Option<&'static Language>,
    /// The user wants it.
    wanted: bool,
    settings_file: PathBuf,
    stage: Stage,
    /// Began with the button in the window, so the key says nothing.
    by_hand: bool,
    /// The keys are down, when they are only to be pressed.
    pressed: Option<Press>,
    /// The user chooses new keys on the page now.
    records: bool,
    jobs: Sender<Job>,
    now: Now,
    count: u64,
    /// What of this time's words was given out to be written.
    written: String,
    note: Option<(String, Duration)>,
    /// For the page: what came new.
    news: Vec<Value>,
}

impl App {
    pub fn new(places: Places) -> Self {
        let shelf = Shelf::new(places.languages);
        let (jobs, now) = worker::start(shelf.clone());
        let app = Self::with(places.settings, places.words, shelf, jobs, now);
        app.newer.look();
        app
    }

    fn with(settings: PathBuf, words: PathBuf, shelf: Shelf, jobs: Sender<Job>, now: Now) -> Self {
        let newer = Newer::default();
        let settings_file = settings;
        let settings = Settings::read(&settings_file);
        newer.turn(settings.updates);
        Self {
            settings,
            store: Store::read(words),
            shelf,
            newer,
            waits: None,
            wanted: false,
            settings_file,
            stage: Stage::Quiet,
            by_hand: false,
            pressed: None,
            records: false,
            jobs,
            now,
            count: 0,
            written: String::new(),
            note: None,
            news: Vec::new(),
        }
    }

    pub fn save(&self) {
        self.settings.save(&self.settings_file);
    }

    /// What the chosen languages need comes by itself, also the first time.
    pub fn bring(&self) {
        for code in self.codes() {
            self.shelf.get(code);
        }
    }

    /// The languages that may be spoken, and finding out which.
    pub fn codes(&self) -> Vec<&'static str> {
        let auto = self.settings.auto.then_some(AUTO);
        let all = self.settings.spoken();
        auto.into_iter()
            .chain(all.iter().map(|one| one.code))
            .collect()
    }

    pub fn shortcut(&self) -> Shortcut {
        Shortcut::chosen(&self.settings.shortcut)
    }

    /// Whether the keys belong to Just Speak now.
    pub fn takes_keys(&self) -> bool {
        self.settings.on && !self.records
    }

    /// The user chooses new keys now.
    #[cfg(windows)]
    pub fn records(&self) -> bool {
        self.records
    }

    /// What to do with the keys, for the user.
    pub fn how(&self) -> String {
        let keys = self.shortcut().title();
        if self.settings.hands_free {
            format!("Press {keys} to speak, and again to stop")
        } else {
            format!("Hold {keys} and speak")
        }
    }

    pub fn note(&mut self, words: &str, now: Duration) {
        self.note = Some((words.into(), now + NOTE));
    }

    /// The last words that were said.
    pub fn last(&self) -> &str {
        self.store.said.last().map_or("", |note| &note.text)
    }

    /// Whether the keys of the shortcut are down, and nothing else with them.
    pub fn keys(&mut self, down: bool, now: Duration) {
        // What the button began, a press can end too.
        if self.records || self.by_hand && !self.settings.hands_free {
            return;
        }
        if self.stage == Stage::Spoiled {
            if !down {
                self.stage = Stage::Quiet;
            }
            return;
        }
        if self.settings.hands_free {
            if !self.press(down, now) {
                return;
            }
            match self.stage {
                Stage::Quiet if self.settings.on => self.stage = Stage::Begins,
                Stage::Hearing => self.end(now),
                _ => {}
            }
            return;
        }
        match (self.stage, down) {
            (Stage::Quiet, true) if self.settings.on => self.stage = Stage::Down(now),
            (Stage::Down(_), false) => self.stage = Stage::Quiet,
            (Stage::Hearing, false) => self.end(now),
            _ => {}
        }
    }

    /// Whether the keys were pressed and let go just now. Only then, as they
    /// may be the beginning of another shortcut.
    fn press(&mut self, down: bool, now: Duration) -> bool {
        if down {
            self.pressed.get_or_insert(Press {
                since: now,
                alone: true,
            });
            return false;
        }
        let press = self.pressed.take();
        press.is_some_and(|one| one.alone && now.saturating_sub(one.since) <= PRESS)
    }

    fn end(&mut self, now: Duration) {
        self.stage = Stage::Ending(now);
        let _ = self.jobs.send(Job::End);
    }

    /// Another key: it was a shortcut, or the user wants to stop.
    pub fn other_key(&mut self, escape: bool) {
        if self.records {
            return;
        }
        if let Some(press) = &mut self.pressed {
            press.alone = false;
        }
        match self.stage {
            _ if self.by_hand => {}
            Stage::Down(_) => self.stage = Stage::Spoiled,
            // With free hands one can type and speak.
            Stage::Hearing if escape || !self.settings.hands_free => self.stop(),
            _ => {}
        }
    }

    /// The mouse was used with the keys down: that means something else.
    pub fn click(&mut self) {
        if let Some(press) = &mut self.pressed {
            press.alone = false;
        }
        if matches!(self.stage, Stage::Down(_)) && !self.by_hand {
            self.stage = Stage::Spoiled;
        }
    }

    /// Nothing more is written this time. What is there stays, and all that
    /// was heard is in the window.
    pub fn stop(&mut self) {
        let words = self.heard().words;
        if !words.is_empty() {
            // Which language it was is not known yet when there are more.
            let language = match self.settings.spoken()[..] {
                [one] => one.code,
                _ => "",
            };
            self.said(&words, language);
        }
        self.cancel();
    }

    fn cancel(&mut self) {
        let _ = self.jobs.send(Job::Cancel);
        self.rest();
    }

    /// Wait for the key to be let go, if it was the key.
    fn rest(&mut self) {
        self.stage = if self.by_hand || self.settings.hands_free {
            Stage::Quiet
        } else {
            Stage::Spoiled
        };
        self.by_hand = false;
    }

    fn said(&mut self, words: &str, language: &str) {
        let note = self.store.add(List::Said, words, language);
        self.news.push(json!({ "said": note }));
    }

    /// Whether it has to be called again soon.
    pub fn busy(&self) -> bool {
        self.stage != Stage::Quiet
            || self.pressed.is_some()
            || self.note.is_some()
            || self.shelf.busy()
            || self.wanted
    }

    /// Some times a second while it is busy. `ready`: why it may not hear
    /// now, asked only when it would begin. Gives what is to be written now.
    pub fn tick(
        &mut self,
        now: Duration,
        ready: impl FnOnce() -> Result<(), String>,
    ) -> Option<String> {
        if self.note.as_ref().is_some_and(|(_, until)| now >= *until) {
            self.note = None;
        }
        match self.stage {
            Stage::Quiet if self.wanted => self.look_for_wanted(now),
            Stage::Down(since) if now.saturating_sub(since) < HOLD => {}
            Stage::Down(_) | Stage::Begins => {
                if let Err(why) = ready().and_then(|()| self.languages_here()) {
                    self.note(&why, now);
                    self.rest();
                    return None;
                }
                self.note = None;
                self.waits = None;
                self.wanted = false;
                self.stage = Stage::Hearing;
                let number = self.next();
                let _ = self.jobs.send(Job::Begin {
                    number,
                    microphone: self.settings.microphone.clone(),
                    languages: self.here(),
                    look: self.settings.auto,
                    idle_unload_minutes: self.settings.idle_unload_minutes,
                });
            }
            Stage::Hearing => {
                let heard = self.heard();
                // A microphone that failed, or the longest time.
                if let Some(done) = heard.done {
                    let words = self.finish(done, &heard.steady, now);
                    self.rest();
                    return words;
                }
                return self.new_words(&heard.steady);
            }
            Stage::Ending(since) => {
                let heard = self.heard();
                if let Some(done) = heard.done {
                    let words = self.finish(done, &heard.steady, now);
                    self.stage = Stage::Quiet;
                    self.by_hand = false;
                    return words;
                }
                if now.saturating_sub(since) > LATE {
                    self.stage = Stage::Quiet;
                    self.by_hand = false;
                    self.note("That took too long. Try again.", now);
                    return None;
                }
                return self.new_words(&heard.steady);
            }
            _ => {}
        }
        None
    }

    fn next(&mut self) -> u64 {
        self.count += 1;
        self.written.clear();
        self.count
    }

    /// Those of the chosen languages that are on this computer.
    fn here(&self) -> Vec<&'static Language> {
        let mut all = self.settings.spoken();
        all.retain(|one| self.shelf.ready(one.code));
        all
    }

    /// Those that come are waited for. One that did not come stops nothing,
    /// as long as there is another.
    fn languages_here(&self) -> Result<(), String> {
        let codes = self.codes();
        let coming = |code: &&&str| self.shelf.percent(code).is_some();
        let missing = codes.iter().find(coming).or_else(|| {
            let lacks = self.here().is_empty() || self.settings.auto && !self.shelf.ready(AUTO);
            let lacks = lacks.then(|| codes.iter().find(|code| !self.shelf.ready(code)));
            lacks.flatten()
        });
        let Some(code) = missing else {
            return Ok(());
        };
        self.bring();
        let name = find(code).map_or("Finding out the language", |one| one.name);
        let percent = self.shelf.percent(code).unwrap_or(0);
        Err(format!("{name} is still coming: {percent}%."))
    }

    /// Its language came: write down what waited.
    fn look_for_wanted(&mut self, now: Duration) {
        let Some(language) = self.waits else {
            self.wanted = false;
            return;
        };
        if self.shelf.ready(language.code) {
            self.write_waiting(now);
        } else if !self.shelf.busy() {
            self.wanted = false;
        }
    }

    /// The sound that waited is written down in the languages that are here.
    fn write_waiting(&mut self, now: Duration) {
        self.wanted = false;
        self.waits = None;
        self.by_hand = true;
        self.stage = Stage::Ending(now);
        let number = self.next();
        let languages = self.here();
        let _ = self.jobs.send(Job::Waited { number, languages });
    }

    fn heard(&self) -> Heard {
        let heard = self.now.get();
        if heard.number == self.count {
            heard
        } else {
            Heard::default()
        }
    }

    /// What came to the words since the last time.
    fn new_words(&mut self, words: &str) -> Option<String> {
        let new = words.strip_prefix(&self.written)?.to_owned();
        self.written.push_str(&new);
        (!new.is_empty()).then_some(new)
    }

    fn finish(&mut self, done: Done, steady: &str, now: Duration) -> Option<String> {
        match done {
            Done::Nothing => self.note("I heard no words.", now),
            Done::Said(said) => {
                let rest = self.new_words(steady).unwrap_or_default();
                self.said(&said.words, &said.language);
                self.tell_of_newer(now);
                // A space, so the next words do not stick to these.
                return Some(rest + " ");
            }
            Done::Missing(language) => {
                self.waits = Some(language);
                let name = language.name;
                self.note(
                    &format!("That sounds like {name}. Get it in Just Speak's window."),
                    now,
                );
            }
            Done::Failed(why) => self.note(&why, now),
        }
        None
    }

    /// Once for each newer Just Speak, when the user has just spoken: then they look,
    /// and nothing is in the way.
    fn tell_of_newer(&mut self, now: Duration) {
        let Some(number) = self.newer.get() else {
            return;
        };
        if self.settings.told != number {
            let words = format!("Just Speak {number} is here. Click Just Speak's icon to get it.");
            // In the window there is a line with a button for it.
            if !self.by_hand {
                self.note(&words, now);
            }
            self.news.push(json!({ "newer": number }));
            self.settings.told = number;
            self.save();
        }
    }

    /// For the bubble. What the user does in the window is shown there.
    pub fn shown(&self) -> Option<Shown> {
        let hears = matches!(self.stage, Stage::Hearing | Stage::Ending(_));
        if hears {
            if self.by_hand {
                return None;
            }
            let heard = self.heard();
            // Then the words stand in the text field, and only the bars stay.
            let words = if heard.words.is_empty() {
                "Speak…".into()
            } else {
                String::new()
            };
            return Some(Shown {
                words,
                level: Some(heard.level),
            });
        }
        self.note.as_ref().map(|(words, _)| Shown {
            words: words.clone(),
            level: None,
        })
    }

    pub fn hears(&self) -> bool {
        self.stage == Stage::Hearing
    }

    pub fn ends(&self) -> bool {
        matches!(self.stage, Stage::Ending(_))
    }

    pub fn by_hand(&self) -> bool {
        self.by_hand
    }

    /// For the page: whether it hears, the words, and how loud.
    pub fn hearing(&self) -> (bool, String, f32) {
        if !self.hears() && !self.ends() {
            return (false, String::new(), 0.0);
        }
        let heard = self.heard();
        (self.hears(), heard.words, heard.level)
    }

    pub fn noted(&self) -> Option<&str> {
        self.note.as_ref().map(|(words, _)| words.as_str())
    }

    pub fn news(&mut self) -> Vec<Value> {
        std::mem::take(&mut self.news)
    }

    /// The user did something in the window. Gives what is left for the
    /// system to do.
    pub fn ask(&mut self, ask: Ask, now: Duration) -> Option<System> {
        match ask {
            Ask::Ready => {}
            Ask::Speak => {
                if self.stage == Stage::Quiet {
                    self.by_hand = true;
                    self.stage = Stage::Begins;
                }
            }
            Ask::End => match self.stage {
                Stage::Hearing => self.end(now),
                Stage::Down(_) | Stage::Begins => self.rest(),
                _ => {}
            },
            Ask::Cancel => {
                if matches!(self.stage, Stage::Hearing | Stage::Ending(_)) {
                    self.cancel();
                }
            }
            Ask::Language { code } => {
                self.settings.choose(&code);
                self.save();
                self.bring();
            }
            Ask::Auto => {
                self.settings.turn_auto();
                self.save();
                self.bring();
            }
            Ask::Get { code } => {
                self.wanted = self.waits.is_some_and(|one| one.code == code);
                // From now on it is one of the user's own.
                if self.wanted && !self.settings.languages.contains(&code) {
                    self.settings.choose(&code);
                    self.save();
                }
                self.shelf.get(&code);
            }
            Ask::Remove { code } => self.shelf.remove(&code),
            Ask::Forget => {
                if self.waits.is_some() && self.stage == Stage::Quiet {
                    self.write_waiting(now);
                }
            }
            Ask::Add { list, text } => {
                let note = self.store.add(list, &text, "");
                let list = if list == List::Said { "said" } else { "kept" };
                self.news.push(json!({ list: note }));
            }
            Ask::Edit { list, id, text } => self.store.edit(list, id, text),
            Ask::Delete { list, id } => self.store.delete(list, id),
            Ask::Restore { list, place, note } => self.store.restore(list, place, note),
            Ask::On => {
                self.settings.on = !self.settings.on;
                self.save();
            }
            Ask::Shortcut { name } => {
                self.record(false);
                match Shortcut::read(&name) {
                    Some(keys) => {
                        self.settings.shortcut = keys.name();
                        self.save();
                    }
                    None => self.note("Add Control, Option or Command to that key.", now),
                }
            }
            Ask::Record { on } => self.record(on),
            Ask::Free => {
                self.settings.hands_free = !self.settings.hands_free;
                self.save();
            }
            Ask::Microphone { name } => {
                self.settings.microphone = name;
                self.save();
            }
            Ask::Look { name } => {
                self.settings.look = name;
                self.save();
            }
            Ask::Idle { minutes } => {
                self.settings.idle_unload_minutes = minutes;
                self.save();
            }
            Ask::Updates => {
                self.settings.updates = !self.settings.updates;
                self.newer.turn(self.settings.updates);
                self.save();
            }
            Ask::Later => {
                self.settings.later = self.newer.get().unwrap_or_default();
                self.save();
            }
            Ask::System(what) => return Some(what),
        }
        None
    }

    /// While the user chooses new keys, they start nothing.
    pub fn record(&mut self, on: bool) {
        if self.records && !on && self.stage == Stage::Quiet {
            // They may still be down.
            self.stage = Stage::Spoiled;
        }
        self.records = on;
        self.pressed = None;
    }
}

#[cfg(test)]
mod tests {
    use std::{
        fs,
        path::Path,
        sync::{
            atomic::{AtomicU32, Ordering},
            mpsc::{Receiver, channel},
        },
    };

    use super::*;
    use crate::{languages::needs, worker::Said};

    const fn ms(time: u64) -> Duration {
        Duration::from_millis(time)
    }

    fn put(folder: &Path, code: &str) {
        fs::create_dir_all(folder).unwrap();
        for file in needs(code) {
            fs::write(folder.join(file.name), "").unwrap();
        }
    }

    /// With English there, as far as it looks.
    fn app() -> (App, Receiver<Job>, Now) {
        static COUNT: AtomicU32 = AtomicU32::new(0);
        let number = COUNT.fetch_add(1, Ordering::Relaxed);
        let name = format!("just-speak-app-{}-{number}", std::process::id());
        let folder = std::env::temp_dir().join(name);
        put(&folder, "en");
        let (jobs, todo) = channel();
        let now = Now::default();
        let shelf = Shelf::new(folder.clone());
        let (settings, words) = (folder.join("settings.txt"), folder.join("words.json"));
        let mut app = App::with(settings, words, shelf, jobs, now.clone());
        // Most of these hold the key.
        app.settings.hands_free = false;
        (app, todo, now)
    }

    fn fine() -> Result<(), String> {
        Ok(())
    }

    fn said(words: &str, steady: &str, done: bool) -> Heard {
        let said = Said {
            words: words.into(),
            language: "en".into(),
        };
        Heard {
            number: 1,
            words: words.into(),
            steady: steady.into(),
            level: 0.5,
            done: done.then_some(Done::Said(said)),
        }
    }

    #[test]
    fn words_are_written_while_they_are_said() {
        let (mut app, todo, now) = app();
        assert!(!app.busy());
        app.keys(true, ms(0));
        assert_eq!(app.tick(ms(100), fine), None);
        assert!(todo.try_recv().is_err() && app.shown().is_none());
        app.tick(ms(230), fine);
        assert!(matches!(todo.try_recv(), Ok(Job::Begin { number: 1, .. })));
        assert_eq!(app.shown().unwrap().words, "Speak…");
        now.set(said("আমি ভাল", "আমি", false));
        assert_eq!(app.tick(ms(500), fine).as_deref(), Some("আমি"));
        assert_eq!(app.shown().unwrap().words, "");
        // Each word once.
        assert_eq!(app.tick(ms(530), fine), None);
        now.set(said("আমি ভালো আছি", "আমি ভালো", false));
        assert_eq!(app.tick(ms(800), fine).as_deref(), Some(" ভালো"));
        app.keys(false, ms(900));
        assert!(matches!(todo.try_recv(), Ok(Job::End)));
        now.set(said("আমি ভালো আছি।", "আমি ভালো আছি।", true));
        assert_eq!(app.tick(ms(1200), fine).as_deref(), Some(" আছি। "));
        assert_eq!(app.last(), "আমি ভালো আছি।");
        assert_eq!(app.news()[0]["said"]["language"], "en");
        assert!(!app.busy() && app.shown().is_none());
        // The next time starts with nothing of the last.
        app.keys(true, ms(2000));
        assert_eq!(app.tick(ms(2300), fine), None);
        assert_eq!(app.shown().unwrap().words, "Speak…");
        assert_eq!(app.tick(ms(2330), fine), None);
    }

    #[test]
    fn a_short_press_or_a_shortcut_opens_nothing() {
        let (mut app, todo, _) = app();
        app.keys(true, ms(0));
        app.keys(false, ms(150));
        app.tick(ms(400), fine);
        app.keys(true, ms(1000));
        app.other_key(false);
        app.tick(ms(2000), fine);
        // Still held: it does not begin again.
        app.keys(true, ms(2100));
        app.tick(ms(3000), fine);
        assert!(todo.try_recv().is_err() && app.shown().is_none());
        app.keys(false, ms(3100));
        assert!(!app.busy());
        app.settings.on = false;
        app.keys(true, ms(4000));
        app.tick(ms(5000), fine);
        assert!(todo.try_recv().is_err());
    }

    #[test]
    fn another_key_while_speaking_writes_no_more() {
        let (mut app, todo, now) = app();
        app.keys(true, ms(0));
        app.tick(ms(300), fine);
        now.set(said("আমি", "", false));
        app.other_key(false);
        assert_eq!(app.last(), "আমি");
        assert!(matches!(todo.try_recv(), Ok(Job::Begin { .. })));
        assert!(matches!(todo.try_recv(), Ok(Job::Cancel)));
        now.set(said("না", "না", true));
        assert_eq!(app.tick(ms(400), fine), None);
        app.keys(false, ms(500));
        assert_eq!(app.tick(ms(600), fine), None);
        assert_eq!(app.store.said.len(), 1);
    }

    #[test]
    fn one_press_starts_and_another_stops() {
        let (mut app, todo, now) = app();
        app.settings.hands_free = true;
        app.keys(true, ms(100));
        app.tick(ms(500), fine);
        assert!(todo.try_recv().is_err() && app.busy());
        app.keys(false, ms(600));
        app.tick(ms(630), fine);
        assert!(matches!(todo.try_recv(), Ok(Job::Begin { .. })));
        // Nothing is held, and typing does not stop it.
        app.keys(false, ms(700));
        app.other_key(false);
        now.set(said("Hello", "Hello", false));
        assert_eq!(app.tick(ms(800), fine).as_deref(), Some("Hello"));
        // A shortcut that begins with the same keys does not either.
        app.keys(true, ms(900));
        app.other_key(false);
        app.keys(false, ms(1000));
        app.keys(true, ms(1100));
        app.click();
        app.keys(false, ms(1200));
        assert!(app.hears());
        app.keys(true, ms(1300));
        app.keys(false, ms(1400));
        assert!(app.ends() && matches!(todo.try_recv(), Ok(Job::End)));
        now.set(said("Hello.", "Hello.", true));
        app.tick(ms(1500), fine);
        assert!(!app.busy() && app.last() == "Hello.");
        // Escape throws the rest away.
        app.keys(true, ms(2000));
        app.keys(false, ms(2100));
        app.tick(ms(2130), fine);
        assert!(app.hears());
        app.other_key(true);
        assert!(!app.busy());
        assert!(matches!(todo.try_iter().last(), Some(Job::Cancel)));
        // What the button began, a press ends.
        app.ask(Ask::Speak, ms(2500));
        app.tick(ms(2500), fine);
        app.keys(false, ms(2530));
        assert!(app.hears() && app.by_hand());
        app.keys(true, ms(2600));
        app.keys(false, ms(2700));
        assert!(app.ends());
        app.ask(Ask::Cancel, ms(2800));
        // Held for long it is no press.
        app.keys(true, ms(3000));
        app.keys(false, ms(4100));
        assert!(!app.busy());
    }

    #[test]
    fn new_keys_start_nothing_while_they_are_chosen() {
        let (mut app, _todo, _) = app();
        app.ask(Ask::Record { on: true }, ms(0));
        assert!(!app.takes_keys());
        app.keys(true, ms(100));
        assert!(!app.busy());
        let name = "option+space".into();
        app.ask(Ask::Shortcut { name }, ms(400));
        app.keys(true, ms(500));
        app.tick(ms(900), fine);
        assert!(!app.hears() && app.takes_keys());
        app.keys(false, ms(1000));
        assert!(!app.busy());
        assert_eq!(app.shortcut(), Shortcut::chosen("option+space"));
        // A letter alone is for writing.
        app.ask(Ask::Shortcut { name: "a".into() }, ms(1100));
        assert_eq!(app.shortcut(), Shortcut::chosen("option+space"));
        assert!(app.noted().is_some());
    }

    #[test]
    fn what_is_wrong_is_said_and_goes_away() {
        let (mut app, todo, now) = app();
        app.keys(true, ms(0));
        app.tick(ms(300), || Err("Not in a password field.".into()));
        assert!(todo.try_recv().is_err());
        assert_eq!(app.shown().unwrap().words, "Not in a password field.");
        app.keys(false, ms(400));
        app.tick(ms(5000), fine);
        assert!(!app.busy());
        app.keys(true, ms(6000));
        app.tick(ms(6300), fine);
        now.set(Heard {
            number: 1,
            done: Some(Done::Failed("I found no microphone.".into())),
            ..Heard::default()
        });
        app.tick(ms(6400), fine);
        assert_eq!(app.shown().unwrap().words, "I found no microphone.");
        app.keys(false, ms(6500));
        app.tick(ms(12_000), fine);
        assert!(!app.busy());
    }

    #[test]
    fn a_newer_version_is_told_of_once() {
        let (mut app, _todo, now) = app();
        app.newer.found("999.0.0");
        let mut speak = |number: u64, at: u64| {
            app.keys(true, ms(at));
            app.tick(ms(at + 300), fine);
            app.keys(false, ms(at + 400));
            now.set(Heard {
                number,
                ..said("Hello.", "Hello.", true)
            });
            let words = app.tick(ms(at + 500), fine);
            assert_eq!(words.as_deref(), Some("Hello. "));
            let told = app.noted().map(str::to_owned);
            app.tick(ms(at + 5000), fine);
            told
        };
        assert!(speak(1, 0).is_some_and(|note| note.contains("999.0.0")));
        assert_eq!(speak(2, 10_000), None);
        app.ask(Ask::Later, ms(20_000));
        assert_eq!(app.settings.later, "999.0.0");
        app.ask(Ask::Updates, ms(20_000));
        assert!(app.newer.get().is_none());
    }

    #[test]
    fn the_button_does_not_need_the_key() {
        let (mut app, todo, now) = app();
        app.ask(Ask::Speak, ms(1000));
        app.tick(ms(1000), fine);
        assert!(matches!(todo.try_recv(), Ok(Job::Begin { .. })));
        // The key is not down, and typing is no reason to stop.
        app.keys(false, ms(1100));
        app.other_key(false);
        assert!(app.hears() && app.by_hand() && app.shown().is_none());
        now.set(said("Hello", "", false));
        assert_eq!(app.hearing().1, "Hello");
        app.ask(Ask::End, ms(2000));
        assert!(matches!(todo.try_recv(), Ok(Job::End)));
        now.set(said("Hello.", "Hello.", true));
        app.tick(ms(2100), fine);
        assert!(!app.busy() && !app.by_hand());
        assert_eq!(app.last(), "Hello.");
        app.ask(Ask::Speak, ms(3000));
        app.tick(ms(3000), fine);
        app.ask(Ask::Cancel, ms(3100));
        assert!(!app.busy() && app.store.said.len() == 1);
    }

    #[test]
    fn sound_waits_for_its_language() {
        let (mut app, todo, now) = app();
        app.settings.auto = true;
        put(app.settings_file.parent().unwrap(), "auto");
        app.shelf = Shelf::new(app.settings_file.parent().unwrap().to_owned());
        let bangla = find("bn").unwrap();
        app.ask(Ask::Speak, ms(1000));
        app.tick(ms(1000), fine);
        app.ask(Ask::End, ms(2000));
        now.set(Heard {
            number: 1,
            done: Some(Done::Missing(bangla)),
            ..Heard::default()
        });
        app.tick(ms(2100), fine);
        assert_eq!(app.waits, Some(bangla));
        assert!(app.noted().unwrap().contains("Bengali"));
        // It came.
        let folder = app.settings_file.parent().unwrap().to_owned();
        put(&folder, "bn");
        app.shelf = Shelf::new(folder);
        app.ask(Ask::Get { code: "bn".into() }, ms(3000));
        app.tick(ms(3100), fine);
        let Some(Job::Waited { number, languages }) = todo.try_iter().last() else {
            panic!("it does not write")
        };
        assert_eq!((number, languages), (2, vec![find("en").unwrap(), bangla]));
        assert!(app.waits.is_none() && app.ends());
        // It is one of the user's own now.
        assert_eq!(app.settings.languages, ["en", "bn"]);
    }
}
