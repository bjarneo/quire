//! Watches the open folder for changes made by other apps (an editor, a sync tool, the MCP
//! server) by checking file times every 1.5 s on its own thread.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime};

/// The time between two looks at the folder.
const EVERY: Duration = Duration::from_millis(if cfg!(test) { 50 } else { 1500 });

/// What changed on disk since the last look: new or changed notes with their text, removed
/// notes, and folders.
#[derive(Default, Debug)]
pub struct Changes {
    pub changed: Vec<(String, String)>,
    pub removed: Vec<String>,
    pub new_folders: Vec<String>,
    pub gone_folders: Vec<String>,
}

impl Changes {
    pub fn is_empty(&self) -> bool {
        self.changed.is_empty() && self.removed.is_empty() && self.new_folders.is_empty() && self.gone_folders.is_empty()
    }
}

pub struct Watcher {
    pub inbox: Arc<Mutex<Changes>>,
    stop: Arc<AtomicBool>,
}

impl Drop for Watcher {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
    }
}

/// The time and the size of a file.
type Stamp = (SystemTime, u64);

/// A stamp that no file has, for a note that the next look reads again.
const AGAIN: Stamp = (SystemTime::UNIX_EPOCH, u64::MAX);

/// What one look at the folder found.
#[derive(Default, PartialEq)]
struct Look {
    notes: BTreeMap<String, Stamp>,
    folders: BTreeSet<String>,
    /// The disk that the folder is on.
    disk: u64,
}

fn stamp(m: &std::fs::Metadata) -> Stamp {
    (m.modified().unwrap_or(SystemTime::UNIX_EPOCH), m.len())
}

/// Lists the notes that `vault::load` reads. None when the folder cannot be read now.
fn look(root: &Path) -> Option<Look> {
    let mut out = Look::default();
    #[cfg(unix)]
    {
        out.disk = std::os::unix::fs::MetadataExt::dev(&std::fs::metadata(root).ok()?);
    }
    let mut stack = vec![(root.to_path_buf(), String::new())];
    while let Some((dir, rel)) = stack.pop() {
        let rd = match std::fs::read_dir(&dir) {
            Ok(rd) => rd,
            Err(_) if rel.is_empty() => return None,
            Err(_) => continue,
        };
        for e in rd.flatten() {
            let Ok(name) = e.file_name().into_string() else { continue };
            if crate::vault::skip(&name) {
                continue;
            }
            let child = crate::md::join(&rel, &name);
            let Ok(m) = e.metadata() else { continue };
            if m.is_dir() {
                out.folders.insert(child.clone());
                stack.push((e.path(), child));
            } else if m.is_file() && name.to_lowercase().ends_with(".md") {
                out.notes.insert(child, stamp(&m));
            }
        }
        if out.notes.len() > 20_000 {
            break;
        }
    }
    Some(out)
}

/// What changed between two looks. A file that another program writes now gets the stamp
/// `AGAIN` in `now`.
fn changes(root: &Path, last: &Look, now: &mut Look) -> Changes {
    let mut c = Changes::default();
    for (rel, s) in &mut now.notes {
        if last.notes.get(rel) == Some(s) {
            continue;
        }
        let path = root.join(rel);
        match crate::vault::read_note(&path) {
            Ok(t) if std::fs::symlink_metadata(&path).is_ok_and(|m| stamp(&m) == *s) => c.changed.push((rel.clone(), t)),
            // Not UTF-8: Quire does not show such a file.
            Err(e) if e.kind() == std::io::ErrorKind::InvalidData => {}
            _ => *s = AGAIN,
        }
    }
    c.removed = last.notes.keys().filter(|k| !now.notes.contains_key(*k)).cloned().collect();
    c.new_folders = now.folders.difference(&last.folders).cloned().collect();
    c.gone_folders = last.folders.difference(&now.folders).cloned().collect();
    c
}

impl Watcher {
    /// A watcher with no thread, for tests that fill the inbox themselves.
    #[cfg(test)]
    pub fn idle() -> Watcher {
        Watcher { inbox: Arc::default(), stop: Arc::new(AtomicBool::new(true)) }
    }
}

pub fn start(root: PathBuf, waker: Option<rune::Waker>) -> Watcher {
    let inbox: Arc<Mutex<Changes>> = Arc::default();
    let stop = Arc::new(AtomicBool::new(false));
    let (inbox2, stop2) = (inbox.clone(), stop.clone());
    let _ = std::thread::Builder::new().name("quire-watch".into()).spawn(move || {
        let mut last = look(&root).unwrap_or_default();
        // A file can change between the load of the folder and this look. The first report has
        // each file that changed a moment ago, and the app knows the texts that it has.
        let recent = SystemTime::now() - Duration::from_secs(10);
        for s in last.notes.values_mut().filter(|s| s.0 > recent) {
            *s = AGAIN;
        }
        while !stop2.load(Ordering::SeqCst) {
            std::thread::sleep(EVERY);
            if stop2.load(Ordering::SeqCst) {
                break;
            }
            let Some(mut now) = look(&root) else { continue };
            // A drive that is gone can leave an empty folder of another disk. Nobody removed
            // the notes.
            if now == last || (now.notes.is_empty() && now.disk != last.disk) {
                continue;
            }
            let c = changes(&root, &last, &mut now);
            last = now;
            if c.is_empty() {
                continue;
            }
            if let Ok(mut b) = inbox2.lock() {
                b.changed.extend(c.changed);
                b.removed.extend(c.removed);
                b.new_folders.extend(c.new_folders);
                b.gone_folders.extend(c.gone_folders);
            }
            if let Some(w) = &waker {
                w();
            }
        }
    });
    Watcher { inbox, stop }
}

/// Watches the Omarchy theme for switches. The flag turns on, and the app wakes, when the
/// theme's files change.
pub fn watch_theme(waker: rune::Waker) -> Arc<AtomicBool> {
    let flag = Arc::new(AtomicBool::new(false));
    let f2 = flag.clone();
    let _ = std::thread::Builder::new().name("quire-theme".into()).spawn(move || {
        let stamp = || {
            let d = crate::theme::omarchy_dir()?;
            let generation = d.parent().map(|p| p.join("theme.generation"));
            let m = |p: &std::path::Path| std::fs::metadata(p).and_then(|m| m.modified()).ok();
            Some((generation.as_deref().and_then(m), m(&d.join("colors.toml")), d))
        };
        let mut last = stamp();
        loop {
            std::thread::sleep(Duration::from_millis(1500));
            let now = stamp();
            if now != last {
                last = now;
                f2.store(true, Ordering::SeqCst);
                waker();
            }
        }
    });
    flag
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A folder with the notes `A.md` and `Sub/B.md` that are not new.
    fn folder(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("quire-watch-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("Sub")).unwrap();
        for (p, t) in [("A.md", "one"), ("Sub/B.md", "two")] {
            std::fs::write(dir.join(p), t).unwrap();
            let old = SystemTime::now() - Duration::from_secs(60);
            std::fs::File::options().write(true).open(dir.join(p)).unwrap().set_modified(old).unwrap();
        }
        dir
    }

    /// The reports of the watcher, until `done` says that they are complete.
    fn reports(w: &Watcher, done: impl Fn(&Changes) -> bool) -> Changes {
        let end = std::time::Instant::now() + Duration::from_secs(5);
        while !done(&w.inbox.lock().unwrap()) && std::time::Instant::now() < end {
            std::thread::sleep(Duration::from_millis(5));
        }
        std::mem::take(&mut *w.inbox.lock().unwrap())
    }

    /// A watcher that made its first look: it reports a note that is new.
    fn started(dir: &Path) -> Watcher {
        std::fs::write(dir.join("Now.md"), "new").unwrap();
        let w = start(dir.to_path_buf(), None);
        assert_eq!(reports(&w, |c| !c.changed.is_empty()).changed.len(), 1);
        w
    }

    #[test]
    fn reports_outside_edits_and_removals() {
        let dir = folder("edits");
        let w = started(&dir);
        std::fs::write(dir.join("A.md"), "one, edited elsewhere").unwrap();
        std::fs::remove_dir_all(dir.join("Sub")).unwrap();
        std::fs::create_dir(dir.join("New")).unwrap();
        let c = reports(&w, |c| !c.changed.is_empty() && !c.removed.is_empty() && !c.new_folders.is_empty());
        assert_eq!(c.changed, [("A.md".to_string(), "one, edited elsewhere".to_string())]);
        assert_eq!((c.removed, c.new_folders, c.gone_folders), (vec!["Sub/B.md".to_string()], vec!["New".to_string()], vec!["Sub".to_string()]));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_folder_that_goes_away_for_a_moment_loses_no_notes() {
        let dir = folder("away");
        let w = started(&dir);
        std::fs::rename(&dir, dir.with_extension("away")).unwrap();
        std::thread::sleep(EVERY * 4);
        std::fs::rename(dir.with_extension("away"), &dir).unwrap();
        std::fs::write(dir.join("A.md"), "one, and the rest").unwrap();
        let c = reports(&w, |c| !c.changed.is_empty());
        assert_eq!((c.changed.len(), c.removed), (1, vec![]));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Another program can write a file in two steps. The report waits for the whole text.
    #[test]
    fn a_file_that_changes_during_the_look_waits_for_the_next_look() {
        let dir = folder("steps");
        let last = look(&dir).unwrap();
        std::fs::write(dir.join("A.md"), "one, ").unwrap();
        let mut now = look(&dir).unwrap();
        std::fs::write(dir.join("A.md"), "one, and the rest").unwrap();
        assert!(changes(&dir, &last, &mut now).is_empty());
        let mut next = look(&dir).unwrap();
        assert_eq!(changes(&dir, &now, &mut next).changed, [("A.md".to_string(), "one, and the rest".to_string())]);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A folder can change between its load and the first look.
    #[test]
    fn a_note_that_changed_just_before_the_first_look_is_reported() {
        let dir = folder("first");
        std::fs::write(dir.join("A.md"), "new").unwrap();
        let w = start(dir.clone(), None);
        assert_eq!(reports(&w, |c| !c.changed.is_empty()).changed, [("A.md".to_string(), "new".to_string())]);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The watcher and `vault::load` see the same notes, so a note does not come and go.
    #[cfg(unix)]
    #[test]
    fn the_watcher_sees_the_notes_that_load_sees() {
        let dir = folder("same");
        std::os::unix::fs::symlink(dir.join("A.md"), dir.join("Link.md")).unwrap();
        std::os::unix::fs::symlink(dir.join("Sub"), dir.join("Linked")).unwrap();
        for p in ["C.MD", ".hidden.md", "node_modules/D.md", "note.txt"] {
            std::fs::create_dir_all(dir.join(p).parent().unwrap()).unwrap();
            std::fs::write(dir.join(p), "x").unwrap();
        }
        let v = crate::vault::load(&dir).unwrap();
        let l = look(&dir).unwrap();
        assert!(v.files.keys().eq(l.notes.keys()), "{:?} {:?}", v.files.keys(), l.notes.keys());
        assert!(v.folders.iter().eq(l.folders.iter()), "{:?} {:?}", v.folders, l.folders);
        assert_eq!(v.files.keys().collect::<Vec<_>>(), ["A.md", "C.MD", "Sub/B.md"]);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
