//! A few choices in a small file.

use std::path::{Path, PathBuf};

use crate::languages::{AUTO, Language, find};

#[derive(Clone, Debug, PartialEq)]
pub struct Settings {
    pub on: bool,
    /// The keys, as `Shortcut` names them. Empty: those usual on the system.
    pub shortcut: String,
    /// Press the keys once to start and again to stop, and hold nothing.
    pub hands_free: bool,
    /// Empty: the computer's own choice.
    pub microphone: String,
    /// The code of the one language, when it is not to be found out.
    pub language: String,
    /// Find out which of the user's languages is spoken.
    pub auto: bool,
    /// The codes of those the user speaks: at least one.
    pub languages: Vec<String>,
    /// `computer`, `light` or `dark`.
    pub look: String,
    /// Look for a newer Just Speak.
    pub updates: bool,
    /// The newer one that the bubble told of: it does so once.
    pub told: String,
    /// The newer one that the user does not want now.
    pub later: String,
    /// Minutes of inactivity before unloading speech models from RAM (0 = never unload).
    pub idle_unload_minutes: u32,
    /// It was started before.
    pub known: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            on: true,
            shortcut: String::new(),
            hands_free: false,
            microphone: String::new(),
            language: "en".into(),
            auto: false,
            languages: vec!["en".into()],
            look: "computer".into(),
            updates: true,
            told: String::new(),
            later: String::new(),
            idle_unload_minutes: 5,
            known: false,
        }
    }
}

impl Settings {
    pub fn read(file: &Path) -> Self {
        Self::from_text(&std::fs::read_to_string(file).unwrap_or_default())
    }

    fn from_text(text: &str) -> Self {
        let mut all = Self::default();
        for (name, value) in text.lines().filter_map(|line| line.split_once('=')) {
            match name {
                "on" => all.on = value != "no",
                "shortcut" => all.shortcut = value.into(),
                "microphone" => all.microphone = value.into(),
                // Under `hands_free` 0.5.0 wrote "no" for everyone, chosen or
                // not: that is not read any more.
                "press_once" => all.hands_free = value == "yes",
                // As it was written before.
                "language" if value == AUTO => all.auto = true,
                "language" if find(value).is_some() => all.language = value.into(),
                "auto" => all.auto = value == "yes",
                "languages" => {
                    let known = value.split(' ').filter(|code| find(code).is_some());
                    let known: Vec<String> = known.map(str::to_owned).collect();
                    if !known.is_empty() {
                        all.languages = known;
                    }
                }
                "look" => all.look = value.into(),
                "updates" => all.updates = value != "no",
                "told" => all.told = value.into(),
                "later" => all.later = value.into(),
                "idle_unload_minutes" => {
                    if let Ok(mins) = value.parse::<u32>() {
                        all.idle_unload_minutes = mins;
                    }
                }
                "known" => all.known = value == "yes",
                _ => {}
            }
        }
        all
    }

    fn text(&self) -> String {
        let yes = |on: bool| if on { "yes" } else { "no" };
        let line = |text: &str| text.replace(['\n', '\r'], " ");
        format!(
            "on={}\nshortcut={}\npress_once={}\nmicrophone={}\nlanguage={}\nauto={}\nlanguages={}\nlook={}\nupdates={}\ntold={}\nlater={}\nidle_unload_minutes={}\nknown={}\n",
            yes(self.on),
            line(&self.shortcut),
            yes(self.hands_free),
            line(&self.microphone),
            line(&self.language),
            yes(self.auto),
            line(&self.languages.join(" ")),
            line(&self.look),
            yes(self.updates),
            line(&self.told),
            line(&self.later),
            self.idle_unload_minutes,
            yes(self.known)
        )
    }

    /// All that may be spoken now.
    pub fn spoken(&self) -> Vec<&'static Language> {
        let codes = if self.auto {
            &self.languages[..]
        } else {
            std::slice::from_ref(&self.language)
        };
        codes.iter().filter_map(|code| find(code)).collect()
    }

    /// The user chose this language: the only one, or one more of those to be
    /// found out, or one less.
    pub fn choose(&mut self, code: &str) {
        if find(code).is_none() {
            return;
        }
        if !self.auto {
            self.language = code.into();
        } else if !self.languages.iter().any(|one| one == code) {
            self.languages.push(code.into());
        } else if self.languages.len() > 1 {
            self.languages.retain(|one| one != code);
        }
    }

    pub fn turn_auto(&mut self) {
        self.auto = !self.auto;
        let has = self.languages.contains(&self.language);
        if self.auto && !has {
            self.languages.push(self.language.clone());
        } else if !self.auto && !has {
            self.language = self.languages[0].clone();
        }
    }

    pub fn save(&self, file: &PathBuf) {
        if let Some(folder) = file.parent() {
            let _ = std::fs::create_dir_all(folder);
        }
        let _ = std::fs::write(file, self.text());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_come_back() {
        let some = Settings {
            on: false,
            shortcut: "fn".into(),
            hands_free: false,
            microphone: "a=b".into(),
            language: "no-Bokmål".into(),
            auto: true,
            languages: vec!["en".into(), "bn".into()],
            look: "dark".into(),
            updates: false,
            told: "0.8.0".into(),
            later: "0.7.1".into(),
            idle_unload_minutes: 10,
            known: true,
        };
        assert_eq!(Settings::from_text(&some.text()), some);
        assert_eq!(Settings::from_text("bad"), Settings::default());
        assert_eq!(Settings::from_text("language=xx").language, "en");
        assert_eq!(Settings::from_text("languages=xx").languages, ["en"]);
        let old = Settings::from_text("language=auto");
        assert!(old.auto && old.language == "en");
        assert!(!Settings::from_text("hands_free=yes").hands_free);
        assert!(Settings::from_text("press_once=yes").hands_free);
    }

    #[test]
    fn languages_are_chosen_one_or_many() {
        let mut some = Settings::default();
        let codes = |some: &Settings| some.spoken().iter().map(|one| one.code).collect::<Vec<_>>();
        some.choose("bn");
        assert_eq!(codes(&some), ["bn"]);
        some.turn_auto();
        assert_eq!(codes(&some), ["en", "bn"]);
        some.choose("de");
        some.choose("bn");
        assert_eq!(codes(&some), ["en", "de"]);
        // One always stays.
        some.choose("en");
        some.choose("de");
        assert_eq!(codes(&some), ["de"]);
        some.turn_auto();
        assert_eq!(codes(&some), ["de"]);
    }
}
