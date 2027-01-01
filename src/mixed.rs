//! One time of speaking, in one language or in several, one after the other.
//! The model hears one language at a time. So when speaking begins, and after
//! each short pause, the sound waits until it is clear which one it is.

use tinyasr::VadState;

use crate::{
    engine::{Listen, Voice},
    languages::Language,
};

const SECOND: usize = 16_000;
/// The detector of quiet takes so much at once.
const PIECE: usize = 512;
/// Speech begins above the first, and ends below the second.
const SPEAKS: (f32, f32) = (0.5, 0.35);
/// After such a pause another language may come.
const PAUSE: usize = SECOND * 2 / 5;
/// So much quiet before the first word goes with it.
const BEFORE: usize = SECOND * 3 / 10;
/// So much speech tells the language, when it is sure enough,
const TELLS: usize = SECOND * 6 / 5;
const SURE: f32 = 0.6;
/// and so much in any case.
const ENOUGH: usize = SECOND * 5 / 2;
/// It is a language that the user did not choose: so sure, and after so much
/// speech, or when all was said and there is less.
const STRANGE: f32 = 0.7;
const STRANGE_TELLS: usize = SECOND * 4;
const STRANGE_LEAST: usize = SECOND;

pub struct Mixed<'a> {
    voice: &'a Voice,
    languages: Vec<&'static Language>,
    /// Look at which language it is.
    look: bool,
    /// Name a language that is none of them.
    strange: bool,
    quiet: VadState,
    /// Sound that is less than a piece.
    rest: Vec<f32>,
    speaks: bool,
    /// How long nobody speaks now.
    pause: usize,
    /// The sound that waits for its language.
    waits: Vec<f32>,
    /// It waits now; else all goes to `now`.
    open: bool,
    /// How much speech is in it, and how much was there at the last look.
    speech: usize,
    looked: usize,
    now: Option<(&'static Language, Listen<'a>)>,
    /// The words of those that ended, all and the steady ones.
    words: String,
    steady: String,
    /// The languages that were heard.
    heard: Vec<&'static str>,
}

/// What the sound that waits is.
enum Found {
    It(&'static Language),
    /// One that the user did not choose.
    Strange(&'static Language),
    /// More has to be heard.
    Wait,
    /// No speech.
    Nothing,
}

impl<'a> Mixed<'a> {
    /// `look`: find out which of the languages it is, else it is the first.
    pub fn new(
        voice: &'a Voice,
        languages: &[&'static Language],
        look: bool,
    ) -> Result<Self, String> {
        let mut mixed = Self {
            voice,
            languages: languages.to_vec(),
            look,
            strange: look,
            quiet: VadState::new(),
            rest: Vec::new(),
            speaks: false,
            pause: 0,
            waits: Vec::new(),
            open: true,
            speech: 0,
            looked: 0,
            now: None,
            words: String::new(),
            steady: String::new(),
            heard: Vec::new(),
        };
        if !look {
            mixed.begin(languages.first().ok_or("Choose a language.")?)?;
        }
        Ok(mixed)
    }

    /// It is one of the languages, whatever it sounds like.
    pub fn no_other(mut self) -> Self {
        self.strange = false;
        self
    }

    fn begin(&mut self, language: &'static Language) -> Result<(), String> {
        self.close();
        let listen = Listen::new(self.voice.models(language)?, language)?;
        self.now = Some((language, listen));
        if !self.heard.contains(&language.code) {
            self.heard.push(language.code);
        }
        Ok(())
    }

    /// The language that was spoken until now ends.
    fn close(&mut self) {
        if let Some((_, mut listen)) = self.now.take() {
            listen.end();
            self.words = both(&self.words, &listen.words());
            self.steady = both(&self.steady, listen.steady());
        }
    }

    /// One channel, 16,000 a second.
    pub fn hear(&mut self, sound: &[f32]) -> Result<(), String> {
        if !self.look {
            if let Some((_, listen)) = &mut self.now {
                listen.hear(sound);
            }
            return Ok(());
        }
        self.rest.extend(sound);
        let all = std::mem::take(&mut self.rest);
        let (pieces, rest) = all.as_chunks::<PIECE>();
        for piece in pieces {
            self.piece(piece)?;
        }
        self.rest = rest.to_vec();
        Ok(())
    }

    fn piece(&mut self, piece: &[f32]) -> Result<(), String> {
        let sure = self.voice.quiet()?.chunk(&mut self.quiet, piece);
        self.speaks = sure > if self.speaks { SPEAKS.1 } else { SPEAKS.0 };
        self.pause = if self.speaks { 0 } else { self.pause + PIECE };
        if !self.open {
            if let Some((_, listen)) = &mut self.now {
                listen.hear(piece);
            }
            // With one language there is nothing to look for any more.
            self.open = self.pause >= PAUSE && self.languages.len() > 1;
            return Ok(());
        }
        self.waits.extend(piece);
        if self.speaks {
            self.speech += PIECE;
        }
        if self.speech == 0 {
            // The quiet ends the sentence before it.
            let much = self.waits.len().saturating_sub(BEFORE);
            if let Some((_, listen)) = &mut self.now
                && much > 0
            {
                listen.hear(&self.waits[..much]);
            }
            self.waits.drain(..much);
            return Ok(());
        }
        let paused = self.pause >= PAUSE;
        let more = self.speech - self.looked;
        // The longer it is, the longer each look takes.
        let next = (SECOND / 5).max(self.looked / 4);
        if self.speech >= TELLS && more >= next || paused && more > 0 {
            self.looked = self.speech;
            let found = self.which(paused, false)?;
            self.go_on(found)?;
        }
        Ok(())
    }

    fn go_on(&mut self, found: Found) -> Result<(), String> {
        let language = match found {
            Found::It(one) => one,
            Found::Nothing if self.now.is_none() => {
                let much = self.waits.len().saturating_sub(BEFORE);
                self.waits.drain(..much);
                (self.speech, self.looked) = (0, 0);
                return Ok(());
            }
            Found::Nothing => self.now.as_ref().map_or(self.languages[0], |now| now.0),
            Found::Wait | Found::Strange(_) => return Ok(()),
        };
        if self.now.as_ref().is_none_or(|(one, _)| *one != language) {
            self.begin(language)?;
        }
        if let Some((_, listen)) = &mut self.now {
            listen.hear(&self.waits);
        }
        self.waits.clear();
        (self.speech, self.looked) = (0, 0);
        self.open = self.pause >= PAUSE && self.languages.len() > 1;
        Ok(())
    }

    fn which(&self, paused: bool, end: bool) -> Result<Found, String> {
        // Only what is said first can wait for a language to come down: later
        // some of it is written already.
        if self.now.is_none() && self.strange {
            match self.voice.which_of_all(&self.waits, &self.languages)? {
                None => return Ok(Found::Nothing),
                Some((one, sure)) if sure >= STRANGE && !self.languages.contains(&one) => {
                    let much = self.speech >= STRANGE_TELLS;
                    if much || end && self.speech >= STRANGE_LEAST {
                        return Ok(Found::Strange(one));
                    }
                    if !end {
                        return Ok(Found::Wait);
                    }
                }
                _ => {}
            }
        }
        if self.languages.len() == 1 {
            return Ok(Found::It(self.languages[0]));
        }
        let Some((one, sure)) = self.voice.which(&self.waits, &self.languages)? else {
            return Ok(Found::Nothing);
        };
        if paused || end || self.speech >= ENOUGH || sure >= SURE {
            Ok(Found::It(one))
        } else {
            Ok(Found::Wait)
        }
    }

    /// Nothing more is said. Gives the language when it is one that the user
    /// did not choose: then nothing was written, and the sound is in `sound`.
    pub fn end(&mut self) -> Result<Option<&'static Language>, String> {
        if self.look {
            self.waits.append(&mut self.rest);
            if self.speech > 0 {
                let found = self.which(false, true)?;
                if let Found::Strange(one) = found {
                    return Ok(Some(one));
                }
                self.go_on(found)?;
            } else if let Some((_, listen)) = &mut self.now {
                listen.hear(&self.waits);
            }
        }
        self.close();
        Ok(None)
    }

    pub fn sound(self) -> Vec<f32> {
        self.waits
    }

    /// As good as it is known now.
    pub fn words(&self) -> String {
        let now = self.now.as_ref().map(|(_, listen)| listen.words());
        both(&self.words, &now.unwrap_or_default())
    }

    /// What can be written already. It only grows.
    pub fn steady(&self) -> String {
        let now = self.now.as_ref().map_or("", |(_, listen)| listen.steady());
        both(&self.steady, now)
    }

    /// The codes of the languages that were heard: `en+bn`.
    pub fn languages(&self) -> String {
        self.heard.join("+")
    }
}

fn both(one: &str, two: &str) -> String {
    let space = if one.is_empty() || two.is_empty() {
        ""
    } else {
        " "
    };
    format!("{one}{space}{two}")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        engine::tests::{plain, sound, voice},
        languages::find,
    };

    fn say(voice: &Voice, codes: &[&str], sounds: &[&[f32]]) -> (String, String) {
        let languages: Vec<_> = codes.iter().map(|code| find(code).unwrap()).collect();
        let mut mixed = Mixed::new(voice, &languages, true).unwrap();
        let mut before = String::new();
        for piece in sounds.concat().chunks(480) {
            mixed.hear(piece).unwrap();
            // What was written into another program stays as it is.
            assert!(mixed.steady().starts_with(&before), "{before}");
            before = mixed.steady();
        }
        assert_eq!(mixed.end(), Ok(None));
        assert!(mixed.steady().starts_with(&before), "{before}");
        println!("{}: {}", mixed.languages(), mixed.words());
        println!("steady: {}", mixed.steady());
        (mixed.languages(), plain(&mixed.words()))
    }

    #[test]
    fn it_moves_between_languages() {
        let voice = voice();
        let (bangla, english) = (sound("1.wav"), sound("2.wav"));
        let pause = [0.0; SECOND / 2];
        let (has, also) = (plain("তোমার দেশের জন্য"), "what you can do for your country");
        let all = [&bangla[..], &pause, &english, &pause, &bangla];
        let (languages, words) = say(&voice, &["en", "bn"], &all);
        assert_eq!(languages, "bn+en");
        assert!(words.contains(also) && words.matches(&has).count() == 2);
        // Those that are not chosen are not looked for.
        let (languages, words) = say(&voice, &["en", "bn"], &[&english, &pause, &english]);
        assert_eq!(languages, "en");
        assert_eq!(words.matches(also).count(), 2);
    }

    #[test]
    fn quiet_is_no_language() {
        let voice = voice();
        let (languages, words) = say(&voice, &["en", "bn"], &[&[0.0; 3 * SECOND]]);
        assert!(languages.is_empty() && words.is_empty());
    }

    #[test]
    fn a_language_that_is_not_chosen_is_named() {
        let voice = voice();
        let sound = sound("1.wav");
        let mut mixed = Mixed::new(&voice, &[find("en").unwrap()], true).unwrap();
        for piece in sound.chunks(480) {
            mixed.hear(piece).unwrap();
        }
        assert!(mixed.steady().is_empty());
        assert_eq!(mixed.end(), Ok(find("bn")));
        assert!(mixed.sound().len() + SECOND > sound.len());
    }
}
