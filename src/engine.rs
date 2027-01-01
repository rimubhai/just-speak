//! Speech to words with tinyasr. All of it on this computer.

use std::cell::OnceCell;

use tinyasr::{Event, Models, Options, Session, Transcription, Vad, Word, lid};

use crate::{
    languages::{ALL, FILES, Language, QUIET, WHICH, find},
    shelf::Shelf,
    steady::Steady,
};

const BROKEN: &str = "The language cannot be read. Remove it in the list and get it again.";

/// What is in memory. Each is read when it is first needed.
pub struct Voice {
    shelf: Shelf,
    /// One place for each of `FILES`.
    models: Vec<OnceCell<Models>>,
    which: OnceCell<lid::Model>,
    quiet: OnceCell<Vad>,
}

/// What is there already, or else what `read` brings.
fn once<T>(
    place: &OnceCell<T>,
    read: impl FnOnce() -> Result<T, &'static str>,
) -> Result<&T, String> {
    if place.get().is_none() {
        let _ = place.set(read()?);
    }
    Ok(place.get().ok_or(BROKEN)?)
}

impl Voice {
    pub fn new(shelf: Shelf) -> Self {
        Self {
            shelf,
            models: FILES.iter().map(|_| OnceCell::new()).collect(),
            which: OnceCell::new(),
            quiet: OnceCell::new(),
        }
    }

    /// Only these stay in memory.
    pub fn keep(&mut self, languages: &[&Language]) {
        for (file, models) in FILES.iter().zip(&mut self.models) {
            if !languages.iter().any(|one| one.file() == file) {
                models.take();
            }
        }
        if languages.is_empty() {
            self.which.take();
            self.quiet.take();
        }
    }

    /// The first time it takes a fifth of a second.
    pub fn models(&self, language: &Language) -> Result<&Models, String> {
        let file = language.file();
        let place = FILES.iter().position(|one| one == file).ok_or(BROKEN)?;
        once(&self.models[place], || {
            let (asr, quiet) = (self.shelf.path(file), self.shelf.path(&QUIET));
            let mut models = Models::load_file(asr, quiet).map_err(|_| BROKEN)?;
            models.set_threads(threads());
            Ok(models)
        })
    }

    /// Tells speech from quiet.
    pub fn quiet(&self) -> Result<&Vad, String> {
        once(&self.quiet, || {
            let file = std::fs::read(self.shelf.path(&QUIET)).map_err(|_| BROKEN)?;
            Vad::from_onnx(&file).map_err(|_| BROKEN)
        })
    }

    fn detector(&self) -> Result<&lid::Model, String> {
        once(&self.which, || {
            let read = |file| std::fs::read(self.shelf.path(file)).map_err(|_| BROKEN);
            let mut which = lid::Model::from_bytes(&read(&WHICH)?).map_err(|_| BROKEN)?;
            which.set_vad(&read(&QUIET)?).map_err(|_| BROKEN)?;
            which.set_threads(threads());
            Ok(which)
        })
    }

    /// Which of these is spoken, and how sure that is. Nothing when nobody
    /// speaks.
    pub fn which(
        &self,
        sound: &[f32],
        languages: &[&'static Language],
    ) -> Result<Option<(&'static Language, f32)>, String> {
        let codes: Vec<&str> = languages.iter().map(|one| one.code).collect();
        let found = self.detector()?.detect(sound, &codes);
        Ok(found.and_then(|(code, sure)| Some((find(&code)?, sure))))
    }

    /// The same among all languages there are.
    pub fn which_of_all(
        &self,
        sound: &[f32],
        languages: &[&'static Language],
    ) -> Result<Option<(&'static Language, f32)>, String> {
        // Some differ only in how they are written: then the first counts.
        let others = ALL.iter().filter(|one| !languages.contains(one));
        let all: Vec<_> = languages.iter().copied().chain(others).collect();
        self.which(sound, &all)
    }

    /// All the words of a sound that ended.
    pub fn whole(&self, language: &Language, sound: &[f32]) -> Result<String, String> {
        let models = self.models(language)?;
        let mut all = Transcription::new(models, language.code, 0)?;
        all.push(sound);
        all.finish();
        let words: String = all.flatten().map(|word| written(&word)).collect();
        Ok(words.trim().to_owned())
    }
}

/// More than the fast cores make it slower.
fn threads() -> usize {
    let all = std::thread::available_parallelism().map_or(2, usize::from);
    (all / 2).clamp(1, 4)
}

/// With its space before it, where there is one.
fn written(word: &Word) -> String {
    if word.join {
        word.text.clone()
    } else {
        format!(" {}", word.text)
    }
}

/// `before`: what stands before them.
fn all(before: &str, words: &[Word]) -> Vec<String> {
    let mut last = before.chars().next_back();
    let mut all = Vec::new();
    for mut word in words.iter().map(written) {
        // After a long pause the model may end a sentence twice: `।.`
        if let Some(bare) = word.strip_suffix('.')
            && bare.trim().chars().next_back().or(last) == Some('।')
        {
            word = bare.trim_end().to_owned();
        }
        if !word.is_empty() {
            last = word.chars().next_back();
            all.push(word);
        }
    }
    all
}

/// One time of speaking, in one language.
pub struct Listen<'a> {
    session: Session<'a>,
    steady: Steady,
    /// The sentences that ended.
    sure: String,
    /// The words that may still change.
    open: String,
}

impl<'a> Listen<'a> {
    pub fn new(models: &'a Models, language: &Language) -> Result<Self, String> {
        Ok(Self {
            session: Session::new(models, language.code, Options::default())?,
            steady: Steady::default(),
            sure: String::new(),
            open: String::new(),
        })
    }

    /// One channel, 16,000 a second.
    pub fn hear(&mut self, sound: &[f32]) {
        let events = self.session.push(sound);
        self.take(events);
    }

    pub fn end(&mut self) {
        let events = self.session.finish();
        self.take(events);
        self.open.clear();
    }

    fn take(&mut self, events: Vec<Event>) {
        for event in events {
            match event {
                Event::Commit(words) => {
                    let words = all(&self.sure, &words);
                    self.steady.sure(&words);
                    self.sure.extend(words);
                    self.open.clear();
                }
                Event::Partial { open, tail } => {
                    let open = all(&self.sure, &open);
                    let sure = open.concat();
                    self.open = all(&sure, &tail).concat();
                    self.open.insert_str(0, &sure);
                    self.steady.open(open);
                }
                _ => {}
            }
        }
    }

    /// As good as it is known now.
    pub fn words(&self) -> String {
        format!("{}{}", self.sure, self.open).trim().to_owned()
    }

    /// What can be written already. It only grows.
    pub fn steady(&self) -> &str {
        self.steady.out.trim_start()
    }
}

#[cfg(test)]
pub mod tests {
    use std::path::{Path, PathBuf};

    use super::*;
    use crate::{languages::needs, sixteen::Sixteen, wav};

    fn root() -> &'static Path {
        Path::new(env!("CARGO_MANIFEST_DIR"))
    }

    pub fn sound(file: &str) -> Vec<f32> {
        let (sound, rate) = wav::read(&root().join("tests/sound").join(file)).unwrap();
        Sixteen::new(rate).take(&sound)
    }

    /// The first time it takes them from the internet.
    fn bring(folder: PathBuf, codes: &[&str]) -> Voice {
        let shelf = Shelf::new(folder);
        for file in codes.iter().flat_map(|code| needs(code)) {
            if !shelf.has(file) {
                shelf.bring(file).unwrap();
            }
        }
        Voice::new(shelf)
    }

    /// Bangla, English, and finding out which.
    pub fn voice() -> Voice {
        static ONE: std::sync::Mutex<()> = std::sync::Mutex::new(());
        let _one = ONE.lock().unwrap();
        bring(root().join("target/languages"), &["bn", "en", "auto"])
    }

    /// The model may write য় in one sign or two.
    pub fn plain(text: &str) -> String {
        text.replace("\u{9af}\u{9bc}", "\u{9df}")
    }

    #[test]
    fn it_hears_while_one_speaks_and_after() {
        let voice = voice();
        let both = [find("en").unwrap(), find("bn").unwrap()];
        for (file, code, has) in [
            ("0.wav", "bn", "ঘণ্টায় টুইট করছেন"),
            ("1.wav", "bn", "তোমার দেশের জন্য"),
            ("2.wav", "en", "what you can do for your country"),
        ] {
            let (sound, language) = (sound(file), find(code).unwrap());
            let is = |found: Option<(&Language, f32)>| found.unwrap().0.code == code;
            assert!(is(voice.which(&sound, &both).unwrap()));
            assert!(is(voice.which_of_all(&sound, &both).unwrap()));
            let whole = voice.whole(language, &sound).unwrap();
            let mut listen = Listen::new(voice.models(language).unwrap(), language).unwrap();
            let mut before = String::new();
            for piece in sound.chunks(480) {
                listen.hear(piece);
                assert!(listen.steady().starts_with(&before));
                before = listen.steady().to_owned();
            }
            println!("steady: {before}");
            assert!(
                before.chars().count() > 20,
                "nothing was written while speaking"
            );
            listen.end();
            let words = listen.words();
            println!(
                "words:  {words}\nout:    {}\nwhole:  {whole}",
                listen.steady()
            );
            assert!(plain(&words).contains(&plain(has)), "{words}");
            assert!(plain(&whole).contains(&plain(has)), "{whole}");
            assert!(listen.steady().starts_with(&before));
            let count = |text: &str| text.split(' ').count();
            assert!(count(listen.steady()).abs_diff(count(&words)) <= 1);
        }
        assert_eq!(voice.which(&[0.0; 32_000], &both), Ok(None));
    }

    #[test]
    fn a_sentence_ends_once() {
        let word = |text: &str| Word {
            text: text.into(),
            start: 0.0,
            end: 0.0,
            join: false,
        };
        assert_eq!(all("", &[word("জন্য।.")]), [" জন্য।"]);
        assert_eq!(all("", &[word("জন্য।"), word(".")]), [" জন্য।"]);
        assert!(all(" জন্য।", &[word(".")]).is_empty());
        assert_eq!(all(" জন্য।", &[word("U.S.")]), [" U.S."]);
        assert_eq!(all("", &[word("me"), word("too.")]), [" me", " too."]);
    }

    #[test]
    fn a_language_that_is_not_here_cannot_be_read() {
        let voice = Voice::new(Shelf::new(root().join("target/no-languages")));
        assert!(voice.whole(find("bn").unwrap(), &sound("1.wav")).is_err());
    }
}
