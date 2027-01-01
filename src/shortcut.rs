//! The keys that start Just Speak, as the settings name them: `control+option`,
//! `right-command`, `option+space`, `f5` or `fn`.

/// Those that are held with others. On Windows, Option is Alt and Command is
/// the Windows key.
const HELD: [[&str; 2]; 4] = [
    ["control", "ctrl"],
    ["option", "alt"],
    ["shift", "shift"],
    ["command", "win"],
];
const TITLES: [&str; 4] = if cfg!(windows) {
    ["Ctrl", "Alt", "Shift", "Win"]
} else {
    ["Control", "Option", "Shift", "Command"]
};
const FN: &str = "fn";

/// All others: the name, and the number of its place on the keyboard for the
/// Mac and for Windows.
#[rustfmt::skip]
const KEYS: [(&str, u16, u16); 57] = [
    ("a", 0, 0x1e), ("b", 11, 0x30), ("c", 8, 0x2e), ("d", 2, 0x20), ("e", 14, 0x12), ("f", 3, 0x21),
    ("g", 5, 0x22), ("h", 4, 0x23), ("i", 34, 0x17), ("j", 38, 0x24), ("k", 40, 0x25), ("l", 37, 0x26),
    ("m", 46, 0x32), ("n", 45, 0x31), ("o", 31, 0x18), ("p", 35, 0x19), ("q", 12, 0x10), ("r", 15, 0x13),
    ("s", 1, 0x1f), ("t", 17, 0x14), ("u", 32, 0x16), ("v", 9, 0x2f), ("w", 13, 0x11), ("x", 7, 0x2d),
    ("y", 16, 0x15), ("z", 6, 0x2c),
    ("0", 29, 0x0b), ("1", 18, 0x02), ("2", 19, 0x03), ("3", 20, 0x04), ("4", 21, 0x05), ("5", 23, 0x06),
    ("6", 22, 0x07), ("7", 26, 0x08), ("8", 28, 0x09), ("9", 25, 0x0a), ("space", 49, 0x39),
    ("f1", 122, 0x3b), ("f2", 120, 0x3c), ("f3", 99, 0x3d), ("f4", 118, 0x3e), ("f5", 96, 0x3f), ("f6", 97, 0x40),
    ("f7", 98, 0x41), ("f8", 100, 0x42), ("f9", 101, 0x43), ("f10", 109, 0x44), ("f11", 103, 0x57), ("f12", 111, 0x58),
    ("f13", 105, 0x64), ("f14", 107, 0x65), ("f15", 113, 0x66), ("f16", 106, 0x67), ("f17", 64, 0x68), ("f18", 79, 0x69),
    ("f19", 80, 0x6a), ("f20", 90, 0x6b),
];

#[derive(Clone, Copy, Debug, PartialEq)]
enum Side {
    Any,
    Left,
    Right,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Shortcut {
    /// In the order of `HELD`.
    held: [Option<Side>; 4],
    globe: bool,
    /// Its place in `KEYS`.
    key: Option<usize>,
}

/// The Fn key is held.
pub const GLOBE: u16 = 1 << 8;
/// The shortcut's own letter, number, Space or F key is held.
pub const KEY: u16 = 1 << 9;

impl Shortcut {
    /// Nothing for keys that cannot be a shortcut: a letter alone is for
    /// writing.
    pub fn read(text: &str) -> Option<Self> {
        let mut all = Self::default();
        for part in text.split('+') {
            let (side, name) = match part.split_once('-') {
                Some(("left", name)) => (Side::Left, name),
                Some(("right", name)) => (Side::Right, name),
                _ => (Side::Any, part),
            };
            if let Some(place) = HELD.iter().position(|names| names.contains(&name)) {
                if all.held[place].replace(side).is_some() {
                    return None;
                }
            } else if part == FN && !all.globe {
                all.globe = true;
            } else {
                let place = KEYS.iter().position(|(name, ..)| *name == part)?;
                if all.key.replace(place).is_some() {
                    return None;
                }
            }
        }
        let [control, option, _, command] = all.held;
        let strong = control.or(option).or(command).is_some();
        let writes = all.key.is_some() && !all.is_f();
        let good = if all.globe {
            all.key.is_none() && all.held == [None; 4]
        } else {
            !writes || strong
        };
        good.then_some(all)
    }

    /// What the settings say, or what is usual on this system (`Control + Option`
    /// on macOS, `Ctrl + Alt` on Windows & Linux).
    pub fn chosen(text: &str) -> Self {
        Self::read(text).unwrap_or(Self {
            held: [Some(Side::Any), Some(Side::Any), None, None],
            ..Self::default()
        })
    }

    /// F1 to F20: they write nothing, so they can stand alone.
    fn is_f(&self) -> bool {
        self.key
            .is_some_and(|place| KEYS[place].0.starts_with('f') && KEYS[place].0.len() > 1)
    }

    fn parts(&self, held: impl Fn(usize, Side) -> String, key: impl Fn(&str) -> String) -> String {
        let sides = self.held.iter().enumerate();
        let mut all: Vec<String> = sides
            .filter_map(|(place, side)| Some(held(place, (*side)?)))
            .collect();
        all.extend(self.globe.then(|| key(FN)));
        all.extend(self.key.map(|place| key(KEYS[place].0)));
        all.join("+")
    }

    /// For the settings.
    pub fn name(&self) -> String {
        let held = |place: usize, side| {
            let name = HELD[place][usize::from(cfg!(windows))];
            match side {
                Side::Any => name.to_owned(),
                Side::Left => format!("left-{name}"),
                Side::Right => format!("right-{name}"),
            }
        };
        self.parts(held, str::to_owned)
    }

    /// For the user.
    pub fn title(&self) -> String {
        let held = |place: usize, side| match side {
            Side::Any => TITLES[place].to_owned(),
            Side::Left => format!("Left {}", TITLES[place]),
            Side::Right => format!("Right {}", TITLES[place]),
        };
        let key = |name: &str| match name {
            FN => "Fn (Globe)".to_owned(),
            "space" => "Space".to_owned(),
            _ => name.to_uppercase(),
        };
        self.parts(held, key).replace('+', " + ")
    }

    /// Whether exactly these are held. `hand`: from the lowest bit the left
    /// and the right Control, Option, Shift and Command, then `GLOBE`, `KEY`.
    pub fn held(&self, hand: u16) -> bool {
        let sides = self.held.iter().enumerate().all(|(place, side)| {
            let now = hand >> (2 * place) & 3;
            match side {
                None => now == 0,
                Some(Side::Any) => now != 0,
                Some(Side::Left) => now == 1,
                Some(Side::Right) => now == 2,
            }
        });
        // On many keyboards an F key needs the Fn key.
        let globe = self.key.is_some() || self.globe == (hand & GLOBE != 0);
        sides && globe && self.key.is_some() == (hand & KEY != 0)
    }

    /// The number of its own key on this system's keyboards.
    pub fn code(&self) -> Option<u16> {
        let (_, mac, windows) = KEYS[self.key?];
        Some(if cfg!(windows) { windows } else { mac })
    }

    /// Which of Control, Option, Shift and Command it has.
    #[cfg(target_os = "macos")]
    pub fn with(&self) -> [bool; 4] {
        self.held.map(|side| side.is_some())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const CONTROL: u16 = 1;
    const RIGHT_CONTROL: u16 = 1 << 1;
    const OPTION: u16 = 1 << 2;
    const RIGHT_OPTION: u16 = 1 << 3;
    const SHIFT: u16 = 1 << 4;

    #[test]
    fn names_are_read_and_come_back() {
        for name in [
            "control+option",
            "left-option",
            "right-command",
            "fn",
            "f5",
            "shift+f12",
            "option+space",
            "control+shift+b",
            "option+5",
        ] {
            let one = Shortcut::read(name).expect(name);
            assert_eq!(Shortcut::read(&one.name()), Some(one));
            assert!(!one.title().is_empty());
        }
        // Legacy alias and cross-platform shortcut names.
        assert_eq!(
            Shortcut::read("ctrl+win"),
            Shortcut::read("control+command")
        );
        for name in [
            "",
            "a",
            "space",
            "shift+a",
            "5",
            "a+b",
            "fn+a",
            "fn+option",
            "option+option",
            "f21",
            "left-a",
            "option+",
        ] {
            assert_eq!(Shortcut::read(name), None, "{name}");
        }
        assert_eq!(
            Shortcut::chosen("?").name(),
            if cfg!(windows) {
                "ctrl+alt"
            } else {
                "control+option"
            }
        );
        #[cfg(not(windows))]
        assert_eq!(Shortcut::chosen("option+space").title(), "Option + Space");
    }

    #[test]
    fn only_these_keys_and_no_more() {
        let both = Shortcut::chosen("control+option");
        assert!(both.held(CONTROL | OPTION) && both.held(RIGHT_CONTROL | RIGHT_OPTION));
        assert!(!both.held(CONTROL) && !both.held(CONTROL | OPTION | SHIFT));
        assert!(!both.held(CONTROL | OPTION | GLOBE) && !both.held(0));
        let right = Shortcut::chosen("right-option");
        assert!(right.held(RIGHT_OPTION));
        assert!(!right.held(OPTION) && !right.held(OPTION | RIGHT_OPTION));
        let globe = Shortcut::chosen("fn");
        assert!(globe.held(GLOBE) && !globe.held(GLOBE | SHIFT));
        let f = Shortcut::chosen("f5");
        assert!(f.held(KEY) && f.held(KEY | GLOBE) && !f.held(KEY | OPTION) && !f.held(0));
        let space = Shortcut::chosen("option+space");
        assert!(space.held(KEY | OPTION) && !space.held(OPTION) && !space.held(KEY));
    }
}
