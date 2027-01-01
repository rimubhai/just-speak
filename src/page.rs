//! What the window shows and what the user does there. The window is one page,
//! `page.html`, the same on every system; this is what goes to it and comes
//! from it.

use serde::Deserialize;
use serde_json::{Value, json};

use crate::{
    app::App,
    languages::{ALL, AUTO, QUIET, needs},
    shortcut::Shortcut,
    store::{List, Note},
};

pub const HTML: &str = include_str!("page.html");

/// What the user did.
#[derive(Debug, Deserialize)]
#[serde(tag = "do", rename_all = "lowercase")]
pub enum Ask {
    /// The page is there and wants to know everything.
    Ready,
    Speak,
    /// Done speaking.
    End,
    /// Throw away what is said now.
    Cancel,
    Language {
        code: String,
    },
    /// Find out which language is spoken, or not any more.
    Auto,
    /// Bring this language.
    Get {
        code: String,
    },
    Remove {
        code: String,
    },
    Add {
        list: List,
        text: String,
    },
    Edit {
        list: List,
        id: u64,
        text: String,
    },
    Delete {
        list: List,
        id: u64,
    },
    Restore {
        list: List,
        place: usize,
        note: Note,
    },
    /// The missing language is not wanted: write it with those that are here.
    Forget,
    On,
    /// Press the keys once and again, or hold them.
    Free,
    /// The user chooses new keys now, or is done.
    Record {
        on: bool,
    },
    Shortcut {
        name: String,
    },
    Microphone {
        name: String,
    },
    Look {
        name: String,
    },
    /// Minutes of inactivity before unloading speech models (0 = never).
    Idle {
        minutes: u32,
    },
    /// Tell of a newer Just Speak, or not any more.
    Updates,
    /// Not this newer one, now.
    Later,
    #[serde(untagged)]
    System(System),
}

/// What only the system can do.
#[derive(Debug, Deserialize, PartialEq)]
#[serde(tag = "do", rename_all = "lowercase")]
pub enum System {
    Copy {
        text: String,
    },
    /// Start with the computer, or not any more.
    Start,
    /// Show where it is allowed.
    Allow,
    /// Show where the newer Just Speak is.
    Update,
    /// Move the window with the mouse.
    Drag,
    /// Make a large window of the small panel, or the other way round.
    Resize,
    /// Put the panel away.
    Close,
    Quit,
}

/// What only the system knows.
pub struct Around {
    pub name: &'static str,
    /// The shortcuts to choose from, beside the user's own.
    pub shortcuts: &'static [&'static str],
    pub starts: bool,
    /// What is not allowed yet.
    pub missing: Option<&'static str>,
}

/// Everything but the notes.
pub fn choices(app: &App, around: &Around) -> Value {
    let settings = &app.settings;
    let title = |name: &&str| {
        (
            Shortcut::chosen(name).name(),
            Shortcut::chosen(name).title(),
        )
    };
    let shortcuts: Vec<_> = around.shortcuts.iter().map(title).collect();
    json!({
        "system": around.name,
        "language": settings.language,
        "on": settings.on,
        "auto": settings.auto,
        "ticked": settings.languages,
        "shortcut": app.shortcut().name(),
        "keys": app.shortcut().title(),
        "how": app.how(),
        "free": settings.hands_free,
        "shortcuts": shortcuts,
        "microphone": settings.microphone,
        "microphones": crate::mic::all(),
        "look": settings.look,
        "idle": settings.idle_unload_minutes,
        "starts": around.starts,
        "missing": around.missing,
        "version": env!("CARGO_PKG_VERSION"),
        "updates": settings.updates,
        "newer": app.newer.get(),
        "later": settings.later,
    })
}

pub fn all(app: &App, around: &Around) -> Value {
    let size = |code: &str| {
        // What every language needs is small, and comes once.
        let files = needs(code).into_iter().filter(|file| **file != QUIET);
        let sum: u64 = files.map(|file| file.size).sum();
        sum.div_ceil(1_000_000)
    };
    let language = |code: &str, name: &str, own: &str, file: &str| json!({ "code": code, "name": name, "own": own, "size": size(code), "file": file });
    let languages: Vec<_> = ALL
        .iter()
        .map(|one| language(one.code, one.name, one.own, one.file().name))
        .collect();
    json!({
        "languages": languages,
        "said": app.store.said,
        "kept": app.store.kept,
        "choices": choices(app, around),
    })
}

/// What changes from moment to moment.
pub fn live(app: &App) -> Value {
    let codes = || ALL.iter().map(|one| one.code).chain([AUTO]);
    let here: Vec<&str> = codes().filter(|code| app.shelf.ready(code)).collect();
    let coming: serde_json::Map<String, Value> = codes()
        .filter_map(|code| Some((code.to_owned(), app.shelf.percent(code)?.into())))
        .collect();
    let (hears, words, level) = app.hearing();
    json!({
        "hears": hears,
        "ends": app.ends(),
        "words": words,
        "level": (level * 50.0).round() / 50.0,
        "note": app.noted(),
        "uses": app.codes(),
        "waits": app.waits.map(|one| one.code),
        "here": here,
        "coming": coming,
        "failed": app.shelf.failed(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_the_page_says_is_understood() {
        let ask = |text: &str| serde_json::from_str::<Ask>(text);
        assert!(matches!(ask(r#"{"do":"speak"}"#), Ok(Ask::Speak)));
        assert!(matches!(
            ask(r#"{"do":"edit","list":"kept","id":5,"text":"a"}"#),
            Ok(Ask::Edit {
                list: List::Kept,
                id: 5,
                ..
            })
        ));
        let copy = ask(r#"{"do":"copy","text":"আমি"}"#);
        assert!(matches!(copy, Ok(Ask::System(System::Copy { text })) if text == "আমি"));
        assert!(matches!(
            ask(r#"{"do":"quit"}"#),
            Ok(Ask::System(System::Quit))
        ));
        assert!(matches!(
            ask(r#"{"do":"update"}"#),
            Ok(Ask::System(System::Update))
        ));
        assert!(matches!(ask(r#"{"do":"updates"}"#), Ok(Ask::Updates)));
        assert!(ask(r#"{"do":"other"}"#).is_err());
    }
}
