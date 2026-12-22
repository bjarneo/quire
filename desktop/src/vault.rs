//! A notes folder on disk: reading it, and a writer thread that keeps disk work off the UI thread.

use std::collections::{BTreeMap, HashMap, VecDeque};
use std::fs::{File, TryLockError};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{RecvTimeoutError, Sender, channel};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

#[derive(Clone, Debug)]
pub struct Vault {
    pub name: String,
    pub path: PathBuf,
    /// Folders relative to the root, `/`-separated, including empty ones.
    pub folders: Vec<String>,
    /// Note path relative to the root (`Drafts/On slow software.md`) to its text.
    pub files: crate::files::Files,
    /// Creation order of each note (file birth time, else modification time), for lists the
    /// design keeps in the order notes were made, such as backlinks.
    pub born: std::collections::HashMap<String, u128>,
    /// Files and folders that are here but that Quire did not read: a note that is not UTF-8, a
    /// folder without read permission, a link. Sync must not take them for deleted notes.
    pub unread: std::collections::BTreeSet<String>,
}

/// A file or a folder that Quire does not show.
pub fn skip(name: &str) -> bool {
    name.starts_with('.') || name == "node_modules"
}

/// Some editors put this mark at the start of a file.
const BOM: &str = "\u{feff}";

/// A file's text as the app holds it: `\n` line ends and no byte order mark. `write_note` puts
/// both back the way the file had them.
fn plain(t: &str) -> String {
    t.strip_prefix(BOM).unwrap_or(t).replace("\r\n", "\n")
}

/// Reads a note as the app holds it.
pub fn read_note(path: &Path) -> std::io::Result<String> {
    Ok(plain(&std::fs::read_to_string(path)?))
}

/// Reads every `.md` file under `root`. Hidden folders (`.git`, `.trash`) stay out.
pub fn load(root: &Path) -> std::io::Result<Vault> {
    let mut files = BTreeMap::new();
    let mut born = std::collections::HashMap::new();
    let mut folders = Vec::new();
    let mut unread = std::collections::BTreeSet::new();
    let mut stack = vec![(root.to_path_buf(), String::new())];
    let mut count = 0usize;
    while let Some((dir, rel)) = stack.pop() {
        let rd = match std::fs::read_dir(&dir) {
            Ok(r) => r,
            Err(e) if rel.is_empty() => return Err(e),
            Err(_) => {
                unread.insert(rel);
                continue;
            }
        };
        for entry in rd.flatten() {
            // A name that is not UTF-8 has no note path, and a save would make a second file.
            let Ok(name) = entry.file_name().into_string() else { continue };
            if skip(&name) {
                continue;
            }
            let Ok(ft) = entry.file_type() else { continue };
            let child = if rel.is_empty() { name.clone() } else { format!("{rel}/{name}") };
            if ft.is_dir() {
                folders.push(child.clone());
                stack.push((entry.path(), child));
            } else if ft.is_file() && name.to_lowercase().ends_with(".md") {
                count += 1;
                if count > 20_000 {
                    unread.insert(child);
                    continue;
                }
                if let Ok(t) = read_note(&entry.path()) {
                    let meta = entry.metadata().ok();
                    let when = meta.and_then(|m| m.created().or_else(|_| m.modified()).ok());
                    let ns = when.and_then(|w| w.duration_since(std::time::UNIX_EPOCH).ok()).map_or(0, |d| d.as_nanos());
                    born.insert(child.clone(), ns);
                    files.insert(child, t);
                } else {
                    unread.insert(child);
                }
            } else if !ft.is_file() {
                unread.insert(child);
            }
        }
    }
    folders.sort();
    let name = root.file_name().map_or_else(|| root.to_string_lossy().into_owned(), |n| n.to_string_lossy().into_owned());
    Ok(Vault { name, path: root.to_path_buf(), folders, files: files.into(), born, unread })
}

/// True when nothing is at `path`. A path that gives another error, for example on a network
/// drive that is away, can still have its file.
pub fn is_gone(path: &Path) -> bool {
    use std::io::ErrorKind::{NotADirectory, NotFound};
    std::fs::symlink_metadata(path).is_err_and(|e| matches!(e.kind(), NotFound | NotADirectory))
}

pub fn count_notes(root: &Path) -> usize {
    let mut n = 0;
    let mut stack = vec![root.to_path_buf()];
    while let Some(d) = stack.pop() {
        let Ok(rd) = std::fs::read_dir(&d) else { continue };
        for e in rd.flatten() {
            let Ok(name) = e.file_name().into_string() else { continue };
            if skip(&name) {
                continue;
            }
            match e.file_type() {
                Ok(t) if t.is_dir() => stack.push(e.path()),
                Ok(t) if t.is_file() && name.to_lowercase().ends_with(".md") => n += 1,
                _ => {}
            }
        }
        if n > 99_999 {
            break;
        }
    }
    n
}

#[derive(Debug)]
pub enum Op {
    Write { root: PathBuf, rel: String, text: Arc<str> },
    /// Saves the last text of a note that goes to the trash next.
    Last { root: PathBuf, rel: String, last: Waiting },
    /// Gives a note's file a new path, and answers when that is done.
    Rename { root: PathBuf, from: String, to: String, done: Sender<std::io::Result<()>> },
    Delete { root: PathBuf, rel: String },
    /// Writes a file that is not a note, such as an image from sync.
    WriteBytes { root: PathBuf, rel: String, bytes: Vec<u8> },
    /// Moves a folder, with every file in it, to `.trash`.
    DeleteFolder { root: PathBuf, rel: String },
    Mkdir { root: PathBuf, rel: String },
    SaveState(Box<crate::store::Persist>),
    /// Answers once every operation sent before it is done.
    Barrier(std::sync::mpsc::Sender<()>),
    /// Saves a sync's base record after the sync's writes. If any operation failed after
    /// `failures_before`, it deletes the record, so the next sync keeps both texts of a note
    /// instead of taking the old one for an edit.
    SaveSyncBase { path: PathBuf, bytes: Vec<u8>, failures_before: usize },
}

/// Disk work runs on this thread in the order it was sent. Errors land in `errors`.
#[derive(Clone)]
pub struct Writer {
    tx: Sender<Op>,
    pub errors: Arc<Mutex<Vec<String>>>,
    /// How many operations failed since the start. It only goes up.
    pub failed: Arc<std::sync::atomic::AtomicUsize>,
    /// The note texts this app sent to disk in the last minute, by file. The folder watcher
    /// reads these saves back, and a read can be one save behind the editor.
    own: Arc<Mutex<OwnSaves>>,
    /// The note texts that are not on disk: the save waits in the queue, or it failed.
    unsaved: Arc<Mutex<Unsaved>>,
    /// Wakes the app to show an error. The app sets it when it has a window.
    waker: Arc<Mutex<Option<rune::Waker>>>,
}

/// The notes that are not on disk, by folder and note path.
type Unsaved = BTreeMap<(PathBuf, String), Waiting>;

/// The text of a note that is not on disk.
#[derive(Clone, Debug)]
pub struct Waiting {
    text: Arc<str>,
    /// One value for each copy of this. A note can go to the trash while the writer still saves
    /// the text before its last words.
    was: Arc<Mutex<Was>>,
}

/// The text that a note's file had when Quire last read or wrote it: `Some(None)` for no file,
/// and `None` when that is not known.
pub type Was = Option<Option<String>>;

/// How long the writer waits before it tries a failed save again.
const RETRY: Duration = if cfg!(test) { Duration::from_millis(50) } else { Duration::from_secs(5) };

/// Each file's recent saves: the hash of the text and the time it was sent.
type OwnSaves = HashMap<PathBuf, VecDeque<(u64, Instant)>>;

/// How long the app knows a save as its own.
const OWN_FOR: Duration = Duration::from_secs(60);

fn text_hash(text: &str) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    text.hash(&mut h);
    h.finish()
}

impl Writer {
    pub fn start() -> Writer {
        let (tx, rx) = channel::<Op>();
        let w = Writer { tx, errors: Arc::default(), failed: Arc::default(), own: Arc::default(), unsaved: Arc::default(), waker: Arc::default() };
        let (errs, failed, unsaved, waker) = (w.errors.clone(), w.failed.clone(), w.unsaved.clone(), w.waker.clone());
        let tell = move |m: String| {
            if let Ok(mut v) = errs.lock() {
                v.push(m);
            }
            if let Some(w) = waker.lock().ok().and_then(|w| w.clone()) {
                w();
            }
        };
        std::thread::Builder::new()
            .name("quire-writer".into())
            .spawn(move || {
                // When to try the failed saves again.
                let mut retry: Option<Instant> = None;
                loop {
                    let next = match retry {
                        Some(at) => rx.recv_timeout(at.saturating_duration_since(Instant::now())),
                        None => rx.recv().map_err(|_| RecvTimeoutError::Disconnected),
                    };
                    let op = match next {
                        Ok(op) => op,
                        Err(RecvTimeoutError::Disconnected) => return,
                        Err(RecvTimeoutError::Timeout) => {
                            let (lines, left) = save_unsaved(&unsaved);
                            retry = (!left.is_empty()).then(|| Instant::now() + RETRY);
                            if !lines.is_empty() {
                                tell(lines.join(" "));
                            }
                            continue;
                        }
                    };
                    if let Op::Barrier(done) = &op {
                        let _ = done.send(());
                        continue;
                    }
                    if let Op::Write { root, rel, text } = op {
                        // A slow disk gets only the newest text of a note.
                        let newest = |w: &Waiting| Arc::ptr_eq(&w.text, &text);
                        if !unsaved.lock().is_ok_and(|un| un.get(&(root.clone(), rel.clone())).is_some_and(newest)) {
                            continue;
                        }
                        match save_waiting(&unsaved, &root, &rel) {
                            Ok(None) => {}
                            Ok(Some(copy)) => tell(both_kept(&rel, &copy)),
                            Err(e) => {
                                failed.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                                retry = Some(Instant::now() + RETRY);
                                tell(format!("Could not save {rel}: {e}. Quire tries again."));
                            }
                        }
                        continue;
                    }
                    if let Op::Rename { root, from, to, done } = op {
                        let mut r = rename_note(&root, &from, &to);
                        // The text of a failed save follows the note. Such a note can have no
                        // file yet.
                        if let Ok(mut un) = unsaved.lock()
                            && let Some(text) = un.remove(&(root.clone(), from.clone()))
                        {
                            if r.as_ref().is_err_and(|e| e.kind() == std::io::ErrorKind::NotFound) {
                                r = Ok(());
                            }
                            let rel = if r.is_ok() { to } else { from.clone() };
                            un.entry((root, rel)).or_insert(text);
                            retry = Some(Instant::now());
                        }
                        // The app does not wait for a slow disk any more.
                        if let Err(std::sync::mpsc::SendError(Err(e))) = done.send(r) {
                            tell(format!("Could not rename {from}: {e}."));
                        }
                        continue;
                    }
                    if let Op::SaveSyncBase { path, bytes, failures_before } = &op {
                        let r = if failed.load(std::sync::atomic::Ordering::SeqCst) > *failures_before {
                            std::fs::remove_file(path).or_else(|e| if e.kind() == std::io::ErrorKind::NotFound { Ok(()) } else { Err(e) })
                        } else {
                            write_atomic(path, bytes)
                        };
                        if let Err(e) = r {
                            eprintln!("quire: could not save the sync record: {e}");
                        }
                        continue;
                    }
                    if let Err(e) = apply(&op) {
                        failed.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                        let what = match &op {
                            Op::Last { rel, .. } | Op::WriteBytes { rel, .. } => format!("save {rel}"),
                            Op::Delete { rel, .. } | Op::DeleteFolder { rel, .. } => format!("delete {rel}"),
                            Op::Mkdir { rel, .. } => format!("make the folder {rel}"),
                            Op::SaveState(_) => "save the settings".into(),
                            Op::Write { .. } | Op::Rename { .. } | Op::Barrier(_) | Op::SaveSyncBase { .. } => String::new(),
                        };
                        tell(format!("Could not {what}: {e}."));
                    }
                }
            })
            .ok();
        w
    }

    /// The app has a window: errors wake it from now on.
    pub fn set_waker(&self, w: rune::Waker) {
        if let Ok(mut slot) = self.waker.lock() {
            *slot = Some(w);
        }
    }

    /// Saves a note. `was` is the text that its file had before the edits. When another app
    /// changed the file since then, the other text stays in a conflict copy beside the note.
    pub fn save(&self, root: &Path, rel: &str, text: &str, was: Was) {
        let text: Arc<str> = text.into();
        self.wait_to_save(root, rel, &text, was);
        let _ = self.tx.send(Op::Write { root: root.to_path_buf(), rel: rel.to_string(), text });
    }

    fn wait_to_save(&self, root: &Path, rel: &str, text: &Arc<str>, was: Was) {
        if let Ok(mut own) = self.own.lock() {
            let now = Instant::now();
            own.retain(|_, v| {
                v.retain(|(_, t)| now.duration_since(*t) < OWN_FOR);
                !v.is_empty()
            });
            let v = own.entry(root.join(rel)).or_default();
            v.push_back((text_hash(text), now));
            if v.len() > 64 {
                v.pop_front();
            }
        }
        if let Ok(mut un) = self.unsaved.lock() {
            // A text that still waits was never on disk, so its `was` stays.
            un.entry((root.to_path_buf(), rel.to_string())).or_insert_with(|| Waiting { text: text.clone(), was: Arc::new(Mutex::new(was)) }).text = text.clone();
        }
    }

    pub fn send(&self, op: Op) {
        match &op {
            Op::Write { root, rel, text } => self.wait_to_save(root, rel, text, None),
            // The trash gets the last text. A deleted note must not come back with a later try.
            Op::Delete { root, rel } | Op::DeleteFolder { root, rel } => {
                let pre = format!("{rel}/");
                let gone = |(r, p): &(PathBuf, String)| r == root && (p == rel || p.starts_with(&pre));
                let mut waiting = Unsaved::new();
                if let Ok(mut un) = self.unsaved.lock() {
                    (waiting, *un) = std::mem::take(&mut *un).into_iter().partition(|(k, _)| gone(k));
                }
                for ((root, rel), last) in waiting {
                    let _ = self.tx.send(Op::Last { root, rel, last });
                }
            }
            _ => {}
        }
        let _ = self.tx.send(op);
    }

    /// Gives a note's file a new path and waits for it, so the app never shows a path that the
    /// disk refused. After 5 seconds on a slow disk the rename stays in the queue.
    pub fn rename(&self, root: &Path, from: &str, to: &str) -> std::io::Result<()> {
        let (done, answer) = channel();
        self.send(Op::Rename { root: root.to_path_buf(), from: from.to_string(), to: to.to_string(), done });
        answer.recv_timeout(Duration::from_secs(5)).unwrap_or(Ok(()))
    }

    /// True while the newest text of `root/rel` is not on disk.
    pub fn is_unsaved(&self, root: &Path, rel: &str) -> bool {
        self.unsaved.lock().is_ok_and(|un| un.contains_key(&(root.to_path_buf(), rel.to_string())))
    }

    /// The texts under `root` that are not on disk, by note path.
    pub fn unsaved_in(&self, root: &Path) -> Vec<(String, String)> {
        self.unsaved.lock().map_or_else(|_| Vec::new(), |un| un.iter().filter(|((r, _), _)| r == root).map(|((_, p), w)| (p.clone(), w.text.to_string())).collect())
    }

    /// Writes the unsaved notes on this thread, for quitting. Gives the notes that failed.
    pub fn save_now(&self) -> Vec<(String, std::io::Error)> {
        save_unsaved(&self.unsaved).1
    }

    /// True when this app saved `text` to `root/rel` in the last minute. The folder watcher
    /// then reports the app's own save, not a change from another app.
    pub fn saved_here(&self, root: &Path, rel: &str, text: &str) -> bool {
        let h = text_hash(text);
        let now = Instant::now();
        self.own.lock().is_ok_and(|own| {
            own.get(&root.join(rel)).is_some_and(|v| v.iter().any(|(x, t)| *x == h && now.duration_since(*t) < OWN_FOR))
        })
    }

    /// Another app changed the note after the saves so far. If the file gets one of their texts
    /// again, that is a change from another app too.
    pub fn forget_saves(&self, root: &Path, rel: &str) {
        if let Ok(mut own) = self.own.lock() {
            own.remove(&root.join(rel));
        }
    }
}

/// Saves the text that waits for `root/rel`, if one does. Gives the path of the conflict copy
/// when another app changed the file too.
fn save_waiting(unsaved: &Mutex<Unsaved>, root: &Path, rel: &str) -> std::io::Result<Option<String>> {
    let key = (root.to_path_buf(), rel.to_string());
    let Some(now) = unsaved.lock().ok().and_then(|un| un.get(&key).cloned()) else { return Ok(None) };
    let copy = save_over(root, rel, &now)?;
    // The file has this text now. A newer text can wait for its turn already.
    if let Ok(mut was) = now.was.lock() {
        *was = Some(Some(now.text.to_string()));
    }
    if let Ok(mut un) = unsaved.lock()
        && un.get(&key).is_some_and(|w| Arc::ptr_eq(&w.text, &now.text))
    {
        un.remove(&key);
    }
    Ok(copy)
}

/// How long a change waits for another one. A copy of Quire that hangs must not stop a save.
pub const LOCK_WAIT: Duration = Duration::from_secs(5);

/// Holds off every other change in `root`, for up to `max`. A change reads a note and then writes
/// it, and the app, its MCP server and the `quire mcp` of each AI app can change the same note.
/// Windows has no lock for a folder, so there this is for one process only.
pub fn lock_notes(root: &Path, max: Duration) -> (MutexGuard<'static, ()>, Option<File>) {
    static HERE: Mutex<()> = Mutex::new(());
    let here = HERE.lock().unwrap_or_else(|e| e.into_inner());
    let until = Instant::now() + max;
    let folder = File::open(root).ok().filter(|f| {
        loop {
            match f.try_lock() {
                Err(TryLockError::WouldBlock) if Instant::now() < until => std::thread::sleep(Duration::from_millis(2)),
                r => return r.is_ok(),
            }
        }
    });
    (here, folder)
}

/// Writes a note. A text that Quire does not know stays in a conflict copy with the name that
/// sync gives one.
fn save_over(root: &Path, rel: &str, now: &Waiting) -> std::io::Result<Option<String>> {
    let _one = lock_notes(root, LOCK_WAIT);
    let copy = keep_other_text(root, rel, now)?;
    write_note(root, rel, &now.text)?;
    Ok(copy)
}

fn keep_other_text(root: &Path, rel: &str, now: &Waiting) -> std::io::Result<Option<String>> {
    let Some(was) = now.was.lock().ok().and_then(|w| w.clone()) else { return Ok(None) };
    let path = root.join(rel);
    match read_note(&path) {
        Ok(t) if t == plain(&now.text) || was.as_ref().is_some_and(|w| t == plain(w)) => return Ok(None),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        // Another text, or a file that is not UTF-8 any more.
        _ => {}
    }
    let bytes = std::fs::read(&path)?;
    let device = crate::sync::device_name();
    let mut taken = std::collections::BTreeSet::new();
    loop {
        let copy = crate::sync::conflict_path(rel, &device, &taken);
        let to = root.join(&copy);
        // A try that failed after this point made the copy already.
        if std::fs::read(&to).is_ok_and(|b| b == bytes) {
            return Ok(Some(copy));
        }
        if std::fs::symlink_metadata(&to).is_err() {
            write_atomic(&to, &bytes)?;
            return Ok(Some(copy));
        }
        taken.insert(copy);
    }
}

fn both_kept(rel: &str, copy: &str) -> String {
    format!("Another app changed {rel}. Quire kept both versions: {copy}.")
}

/// Writes every unsaved note. Gives lines for the user when notes are on disk now, and the
/// notes that failed.
fn save_unsaved(unsaved: &Mutex<Unsaved>) -> (Vec<String>, Vec<(String, std::io::Error)>) {
    let todo: Vec<_> = unsaved.lock().map_or_else(|_| Vec::new(), |un| un.keys().cloned().collect());
    let (mut saved, mut lines, mut left) = (Vec::new(), Vec::new(), Vec::new());
    for (root, rel) in todo {
        match save_waiting(unsaved, &root, &rel) {
            Ok(copy) => {
                lines.extend(copy.map(|c| both_kept(&rel, &c)));
                saved.push(rel);
            }
            Err(e) => left.push((rel, e)),
        }
    }
    if !saved.is_empty() {
        lines.insert(0, format!("Quire saved {}.", saved.join(", ")));
    }
    (lines, left)
}

/// Writes a file through a temporary file next to it and a rename, so a reader never sees half.
/// The new file has the permissions of the old one.
pub fn write_atomic(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    replace_file(path, bytes, false)
}

/// Writes a file with secrets the same way. Only the user can read it, from its first byte.
pub fn write_private(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    replace_file(path, bytes, true)
}

fn replace_file(path: &Path, bytes: &[u8], private: bool) -> std::io::Result<()> {
    use std::io::Write;
    static N: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let dir = path.parent().unwrap_or(Path::new(""));
    std::fs::create_dir_all(dir)?;
    // A short hidden name of its own hits no other file, and it fits where the note's name does.
    let tmp = dir.join(format!(".quire-{}-{}.tmp", std::process::id(), N.fetch_add(1, std::sync::atomic::Ordering::Relaxed)));
    let write = || -> std::io::Result<()> {
        let mut new = std::fs::OpenOptions::new();
        new.write(true).create(true).truncate(true);
        #[cfg(unix)]
        if private {
            std::os::unix::fs::OpenOptionsExt::mode(&mut new, 0o600);
        }
        let mut f = new.open(&tmp)?;
        #[cfg(unix)]
        if !private && let Ok(m) = std::fs::metadata(path) {
            let _ = f.set_permissions(m.permissions());
        }
        f.write_all(bytes)?;
        // The bytes reach the disk before the name does. After a power cut the file is the old
        // one or the new one, not an empty one.
        flushed(f.sync_all())?;
        std::fs::rename(&tmp, path)
    };
    write().inspect_err(|_| {
        let _ = std::fs::remove_file(&tmp);
    })
}

/// Some drives refuse the flush, such as a network drive on macOS. The bytes are written there all
/// the same, so only a full or a broken drive stops the save.
fn flushed(r: std::io::Result<()>) -> std::io::Result<()> {
    use std::io::ErrorKind::{QuotaExceeded, StorageFull};
    const EIO: i32 = 5;
    match r {
        Err(e) if matches!(e.kind(), StorageFull | QuotaExceeded) || cfg!(unix) && e.raw_os_error() == Some(EIO) => Err(e),
        _ => Ok(()),
    }
}

/// Writes a note atomically. A file with `\r\n` line ends or a byte order mark keeps them.
pub fn write_note(root: &Path, rel: &str, text: &str) -> std::io::Result<()> {
    let path = root.join(rel);
    let old = std::fs::read(&path).unwrap_or_default();
    let old = String::from_utf8_lossy(&old);
    let mark = if old.starts_with(BOM) { BOM } else { "" };
    let text = if old.contains("\r\n") { text.replace('\n', "\r\n") } else { text.to_string() };
    write_atomic(&path, format!("{mark}{text}").as_bytes())
}

/// Moves a note to `.trash`, under a name that is free there.
pub fn delete_note(root: &Path, rel: &str) -> std::io::Result<()> {
    apply(&Op::Delete { root: root.to_path_buf(), rel: rel.to_string() })
}

impl Writer {
    /// Waits, up to `max`, until every operation sent so far is done.
    pub fn wait(&self, max: Duration) {
        let (tx, rx) = std::sync::mpsc::channel();
        self.send(Op::Barrier(tx));
        let _ = rx.recv_timeout(max);
    }

    /// A barrier for another thread to wait on.
    pub fn barrier(&self) -> std::sync::mpsc::Receiver<()> {
        let (tx, rx) = std::sync::mpsc::channel();
        self.send(Op::Barrier(tx));
        rx
    }
}

fn apply(op: &Op) -> std::io::Result<()> {
    match op {
        Op::Last { root, rel, last } => save_over(root, rel, last).map(|_| ()),
        Op::WriteBytes { root, rel, bytes } => write_atomic(&root.join(rel), bytes),
        // Move it to `.trash` inside the folder, so it can come back.
        Op::Delete { root, rel } | Op::DeleteFolder { root, rel } => {
            let src = root.join(rel);
            if std::fs::symlink_metadata(&src).is_err() {
                return Ok(());
            }
            let note = matches!(op, Op::Delete { .. });
            std::fs::rename(src, trash_path(root, rel, note)?)
        }
        Op::Mkdir { root, rel } => std::fs::create_dir_all(root.join(rel)),
        Op::SaveState(p) => crate::store::save(p),
        Op::Write { .. } | Op::Rename { .. } | Op::Barrier(_) | Op::SaveSyncBase { .. } => Ok(()),
    }
}

/// A free path in `.trash` for what is at `rel`: its path with " - " for "/". A name that is
/// too long for the disk loses its start.
fn trash_path(root: &Path, rel: &str, note: bool) -> std::io::Result<PathBuf> {
    let trash = root.join(".trash");
    std::fs::create_dir_all(&trash)?;
    let name = rel.replace('/', " - ");
    let name = &name[name.ceil_char_boundary(name.len().saturating_sub(240))..];
    let (stem, ext) = if note { name.split_at(name.rfind('.').unwrap_or(name.len())) } else { (name, "") };
    let mut dst = trash.join(name);
    let mut n = 2;
    while std::fs::symlink_metadata(&dst).is_ok() {
        dst = trash.join(format!("{stem} {n}{ext}"));
        n += 1;
    }
    Ok(dst)
}

/// Gives a note's file a new path. A file that is already there stays: Quire does not show
/// every file, for example a note that is not UTF-8.
fn rename_note(root: &Path, from: &str, to: &str) -> std::io::Result<()> {
    let (src, dst) = (root.join(from), root.join(to));
    if let Some(d) = dst.parent() {
        std::fs::create_dir_all(d)?;
    }
    if std::fs::symlink_metadata(&dst).is_err() {
        return std::fs::rename(src, dst);
    }
    if !same_file(&src, &dst) {
        return Err(std::io::ErrorKind::AlreadyExists.into());
    }
    // A disk that ignores case has one file for `Plan.md` and `plan.md`. A rename between the
    // two does nothing there, so it goes through a third name.
    let mid = src.with_file_name(format!(".quire-{}.tmp", std::process::id()));
    std::fs::rename(&src, &mid)?;
    std::fs::rename(&mid, &dst).inspect_err(|_| {
        let _ = std::fs::rename(&mid, &src);
    })?;
    // The third name stays when `dst` is a hard link to the same file.
    let _ = std::fs::remove_file(&mid);
    Ok(())
}

/// Whether two paths name one file.
fn same_file(a: &Path, b: &Path) -> bool {
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        let id = |p: &Path| std::fs::symlink_metadata(p).ok().map(|m| (m.dev(), m.ino()));
        id(a).is_some() && id(a) == id(b)
    }
    #[cfg(not(unix))]
    {
        let real = |p: &Path| std::fs::canonicalize(p).ok();
        real(a).is_some() && real(a) == real(b)
    }
}

/// Writes the sample notes into `root`, replacing files with the same names. A sample note
/// that was edited goes to `.trash` first.
pub fn write_sample(root: &Path) -> std::io::Result<()> {
    for f in crate::sample::FOLDERS {
        std::fs::create_dir_all(root.join(f))?;
    }
    // Files keep the order they were made in (some lists follow it). File times tick in
    // steps of a few milliseconds, so leave a gap between the notes.
    for (rel, text) in crate::sample::files() {
        let p = root.join(rel);
        if std::fs::read(&p).is_ok_and(|old| old != text.as_bytes()) {
            apply(&Op::Delete { root: root.to_path_buf(), rel: rel.to_string() })?;
        }
        let _ = std::fs::remove_file(&p);
        std::fs::write(&p, text)?;
        std::thread::sleep(std::time::Duration::from_millis(6));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The refusals are 22 and 95 on Linux, and 22, 25 and 45 on macOS.
    #[cfg(unix)]
    #[test]
    fn a_drive_that_refuses_the_flush_takes_the_save() {
        let flush = |code| flushed(Err(std::io::Error::from_raw_os_error(code)));
        for code in [22, 25, 45, 95] {
            flush(code).unwrap();
        }
        // A broken drive and a full one did not take the bytes.
        for code in [5, 28] {
            flush(code).unwrap_err();
        }
    }

    #[test]
    fn a_deleted_folder_moves_to_the_trash_with_its_files() {
        let root = std::env::temp_dir().join(format!("quire-delfolder-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        for p in ["Drafts/Old/A.md", "Drafts/Old/img.png"] {
            std::fs::create_dir_all(root.join(p).parent().unwrap()).unwrap();
            std::fs::write(root.join(p), "x").unwrap();
        }
        let del = |rel: &str| apply(&Op::DeleteFolder { root: root.clone(), rel: rel.into() }).unwrap();
        del("Drafts/Old");
        assert!(root.join(".trash/Drafts - Old/A.md").is_file());
        assert!(root.join(".trash/Drafts - Old/img.png").is_file(), "files that are not notes move too");
        assert!(!root.join("Drafts/Old").exists());
        // A second folder with the same path gets a number.
        std::fs::create_dir_all(root.join("Drafts/Old")).unwrap();
        del("Drafts/Old");
        assert!(root.join(".trash/Drafts - Old 2").is_dir());
        // A folder that is not on disk is no error.
        del("Missing");
        let _ = std::fs::remove_dir_all(&root);
    }
}
