//! What was said, and what the user keeps for later: a file on this computer
//! only.

use std::{
    fs,
    path::PathBuf,
    time::{SystemTime, UNIX_EPOCH},
};

use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Default, Deserialize, PartialEq, Serialize)]
pub struct Note {
    pub id: u64,
    pub text: String,
    /// Milliseconds since 1970.
    pub time: u64,
    /// The language it was said in, if it was said.
    #[serde(default)]
    pub language: String,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum List {
    /// All that was said, oldest first.
    Said,
    /// Kept for later, newest first.
    Kept,
}

#[derive(Debug, Default, Deserialize, Serialize)]
pub struct Store {
    #[serde(default)]
    pub said: Vec<Note>,
    #[serde(default)]
    pub kept: Vec<Note>,
    #[serde(skip)]
    file: PathBuf,
}

impl Store {
    pub fn read(file: PathBuf) -> Self {
        let mut store = match fs::read(&file).map(|text| serde_json::from_slice(&text)) {
            Ok(Ok(store)) => store,
            Ok(Err(_)) => {
                // Not ours to throw away.
                let _ = fs::rename(&file, file.with_extension("broken.json"));
                Self::default()
            }
            Err(_) => Self::default(),
        };
        store.file = file;
        store
    }

    fn save(&self) {
        if let Some(folder) = self.file.parent() {
            let _ = fs::create_dir_all(folder);
        }
        // The old one stays whole until the new one is.
        let new = self.file.with_extension("new");
        if let Ok(text) = serde_json::to_vec(self)
            && fs::write(&new, text).is_ok()
        {
            let _ = fs::rename(new, &self.file);
        }
    }

    fn list(&mut self, list: List) -> &mut Vec<Note> {
        match list {
            List::Said => &mut self.said,
            List::Kept => &mut self.kept,
        }
    }

    pub fn add(&mut self, list: List, text: &str, language: &str) -> Note {
        let time = SystemTime::now().duration_since(UNIX_EPOCH);
        let time = time.map_or(0, |time| time.as_millis() as u64);
        let last = self.said.iter().chain(&self.kept).map(|note| note.id).max();
        let note = Note {
            id: time.max(last.unwrap_or(0) + 1),
            text: text.into(),
            time,
            language: language.into(),
        };
        let place = if list == List::Said {
            self.said.len()
        } else {
            0
        };
        self.list(list).insert(place, note.clone());
        self.save();
        note
    }

    pub fn edit(&mut self, list: List, id: u64, text: String) {
        if let Some(note) = self.list(list).iter_mut().find(|note| note.id == id)
            && note.text != text
        {
            note.text = text;
            self.save();
        }
    }

    pub fn delete(&mut self, list: List, id: u64) {
        self.list(list).retain(|note| note.id != id);
        self.save();
    }

    /// Back to where it was.
    pub fn restore(&mut self, list: List, place: usize, note: Note) {
        let notes = self.list(list);
        if notes.iter().all(|other| other.id != note.id) {
            notes.insert(place.min(notes.len()), note);
            self.save();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn notes_come_back_and_a_broken_file_is_kept() {
        let folder = std::env::temp_dir().join(format!("just-speak-store-{}", std::process::id()));
        let file = folder.join("words.json");
        let mut store = Store::read(file.clone());
        let one = store.add(List::Said, "আমি", "bn");
        let two = store.add(List::Said, "two", "en");
        assert!(two.id > one.id);
        store.add(List::Kept, "old", "");
        let new = store.add(List::Kept, "new", "");
        assert_eq!(store.kept[0], new);
        store.edit(List::Said, two.id, "zwei".into());
        store.delete(List::Said, one.id);
        assert_eq!(Store::read(file.clone()).said.len(), 1);
        store.restore(List::Said, 0, one.clone());
        store.restore(List::Said, 0, one.clone());
        let again = Store::read(file.clone());
        assert_eq!((again.said.len(), again.kept.len()), (2, 2));
        assert_eq!(again.said[0], one);
        assert_eq!(again.said[1].text, "zwei");
        fs::write(&file, "{ no").unwrap();
        assert!(Store::read(file).said.is_empty());
        assert!(folder.join("words.broken.json").is_file());
        fs::remove_dir_all(folder).unwrap();
    }
}
