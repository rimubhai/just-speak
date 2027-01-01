//! The language files on this computer. They come down once, when a language
//! is first chosen; Windows' and the Mac's own `curl` brings them.

use std::{
    collections::{HashMap, HashSet},
    fs,
    io::{self, Read},
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    sync::{Arc, Mutex, MutexGuard},
    thread,
    time::Duration,
};

use sha2::{Digest, Sha256};

use crate::languages::{ALL, FROM, File, QUIET, WHICH, find, needs};

#[derive(Default)]
struct Now {
    /// What comes, and how many bytes of it are here.
    coming: HashMap<&'static str, u64>,
    failed: Option<String>,
    here: HashSet<&'static str>,
}

#[derive(Clone)]
pub struct Shelf {
    folder: PathBuf,
    now: Arc<Mutex<Now>>,
}

impl Shelf {
    pub fn new(folder: PathBuf) -> Self {
        let shelf = Self {
            folder,
            now: Arc::default(),
        };
        let all = ALL.iter().map(|one| one.file()).chain([&QUIET, &WHICH]);
        shelf.lock().here = all
            .filter(|file| shelf.path(file).is_file())
            .map(|file| file.name)
            .collect();
        shelf
    }

    fn lock(&self) -> MutexGuard<'_, Now> {
        self.now.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub fn path(&self, file: &File) -> PathBuf {
        self.folder.join(file.name)
    }

    pub fn has(&self, file: &File) -> bool {
        self.lock().here.contains(file.name)
    }

    /// Whether this language, or finding out which, can be used now.
    pub fn ready(&self, code: &str) -> bool {
        needs(code).into_iter().all(|file| self.has(file))
    }

    pub fn busy(&self) -> bool {
        !self.lock().coming.is_empty()
    }

    /// How much of what this language needs is here, 0 to 100, while it comes.
    pub fn percent(&self, code: &str) -> Option<u64> {
        let files = needs(code);
        let now = self.lock();
        if !files.iter().any(|file| now.coming.contains_key(file.name)) {
            return None;
        }
        let here: u64 = files
            .iter()
            .map(|file| match now.coming.get(file.name) {
                Some(got) => *got,
                None if now.here.contains(file.name) => file.size,
                None => 0,
            })
            .sum();
        Some(here * 100 / files.iter().map(|file| file.size).sum::<u64>())
    }

    /// Why the last one did not come.
    pub fn failed(&self) -> Option<String> {
        self.lock().failed.clone()
    }

    /// Bring what this language needs and is not here.
    pub fn get(&self, code: &str) {
        let mut now = self.lock();
        now.failed = None;
        for file in needs(code) {
            if now.here.contains(file.name) || now.coming.contains_key(file.name) {
                continue;
            }
            now.coming.insert(file.name, 0);
            let own = self.clone();
            thread::spawn(move || {
                let done = own.bring(file);
                let mut now = own.lock();
                now.coming.remove(file.name);
                if let Err(why) = done {
                    now.failed = Some(why);
                }
            });
        }
    }

    pub fn remove(&self, code: &str) {
        if let Some(one) = find(code) {
            let _ = fs::remove_file(self.path(one.file()));
            self.lock().here.remove(one.file().name);
        }
    }

    pub fn bring(&self, file: &'static File) -> Result<(), String> {
        const ROOM: &str = "I cannot keep the language here. Is the disk full?";
        const NET: &str = "The language did not come. Look at the internet and try again.";
        fs::create_dir_all(&self.folder).map_err(|_| ROOM)?;
        // What came before the internet went away is kept, and it goes on
        // from there.
        let part = self.folder.join(format!("{}.part", file.name));
        let here = || fs::metadata(&part).map_or(0, |data| data.len());
        if here() > file.size {
            let _ = fs::remove_file(&part);
        }
        if here() < file.size {
            let mut child = load(file, &part).map_err(|_| NET)?;
            let done = loop {
                match child.try_wait() {
                    Ok(Some(done)) => break done.success(),
                    Ok(None) => thread::sleep(Duration::from_millis(100)),
                    Err(_) => break false,
                }
                if let Some(got) = self.lock().coming.get_mut(file.name) {
                    *got = here().min(file.size);
                }
            };
            if !done {
                return Err(NET.into());
            }
        }
        if sum(&part).map_err(|_| ROOM)? != file.sum {
            let _ = fs::remove_file(&part);
            return Err("The language came broken. Try again.".into());
        }
        // Under its own name only when it is whole.
        let whole = self.folder.join(format!("{}.new", file.name));
        let unpacked = unpack(&part, &whole).and_then(|()| fs::rename(&whole, self.path(file)));
        if unpacked.is_err() {
            let _ = fs::remove_file(&whole);
            return Err(ROOM.into());
        }
        let _ = fs::remove_file(&part);
        self.lock().here.insert(file.name);
        Ok(())
    }
}

/// The system's own.
pub fn curl() -> Command {
    #[cfg(not(windows))]
    let curl = Command::new("/usr/bin/curl");
    #[cfg(windows)]
    let curl = {
        use std::os::windows::process::CommandExt;
        const NO_WINDOW: u32 = 0x0800_0000;
        let root = std::env::var_os("SystemRoot").unwrap_or_else(|| r"C:\Windows".into());
        let mut curl = Command::new(Path::new(&root).join(r"System32\curl.exe"));
        curl.creation_flags(NO_WINDOW);
        curl
    };
    curl
}

fn load(file: &File, to: &Path) -> io::Result<Child> {
    // Give up when nothing comes for half a minute.
    curl()
        .args([
            "-q",
            "-fsSL",
            "--proto",
            "=https",
            "--connect-timeout",
            "20",
        ])
        .args(["--speed-limit", "500", "--speed-time", "30", "--retry", "3"])
        .args(["-C", "-", "-o"])
        .arg(to)
        .arg(format!("{FROM}/{}.gz", file.name))
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
}

fn sum(path: &Path) -> io::Result<String> {
    let mut file = fs::File::open(path)?;
    let (mut sum, mut piece) = (Sha256::new(), vec![0; 1 << 16]);
    loop {
        let count = file.read(&mut piece)?;
        if count == 0 {
            break;
        }
        sum.update(&piece[..count]);
    }
    Ok(sum
        .finalize()
        .iter()
        .map(|one| format!("{one:02x}"))
        .collect())
}

fn unpack(from: &Path, to: &Path) -> io::Result<()> {
    let mut from = flate2::read::GzDecoder::new(io::BufReader::new(fs::File::open(from)?));
    let mut to = fs::File::create(to)?;
    io::copy(&mut from, &mut to)?;
    to.sync_all()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_broken_file_is_not_used() {
        let folder = std::env::temp_dir().join(format!("just-speak-shelf-{}", std::process::id()));
        fs::create_dir_all(&folder).unwrap();
        let shelf = Shelf::new(folder.clone());
        let file = &crate::languages::QUIET;
        // As long as the right one, so nothing is asked from the internet.
        let part = folder.join("silero_vad.onnx.part");
        fs::write(&part, vec![0; file.size as usize]).unwrap();
        assert!(shelf.bring(file).unwrap_err().contains("broken"));
        assert!(!part.exists() && !shelf.has(file) && !shelf.ready("en"));
        fs::remove_dir_all(folder).unwrap();
    }
}
