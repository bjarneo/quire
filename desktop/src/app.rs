//! Quire's state and the actions that change it.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use rune::{FileDialogOptions, TextEdit, Tx};

use crate::md::{self, Names};
use crate::store::{self, Persist, Session, Settings, VaultRef};
use crate::vault::{self, Op, Vault, Writer};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Screen {
    Welcome,
    Vault,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Source,
    Preview,
}

/// What the sidebar shows: the tree, or the search with the tags under an empty field.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Panel {
    Files,
    Search,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PalMode {
    Files,
    Commands,
}

pub struct Palette {
    pub mode: PalMode,
    pub q: TextEdit,
    pub idx: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sec {
    Appearance,
    Editor,
    Files,
    Sync,
    Mcp,
    Keys,
}

pub const SECS: [(Sec, &str); 6] = [
    (Sec::Appearance, "Appearance"),
    (Sec::Editor, "Editor"),
    (Sec::Files, "Files & links"),
    (Sec::Sync, "Sync & backup"),
    (Sec::Mcp, "MCP"),
    (Sec::Keys, "Shortcuts"),
];

#[derive(Clone, Debug, PartialEq)]
pub enum SyncStatus {
    Idle,
    Testing { msg: String },
    Error { msg: String, missing: Vec<String> },
    Ok { msg: String },
}

/// Where to put the caret after opening a note.
#[derive(Clone, Copy, Debug, Default)]
pub struct Sel {
    pub start: usize,
    pub end: usize,
    pub line: Option<usize>,
    pub force_source: bool,
}

pub struct App {
    pub screen: Screen,
    pub persist: Persist,
    pub vault: Option<Vault>,
    pub names: Names,
    pub tabs: Vec<String>,
    pub active: Option<String>,
    pub recent: Vec<String>,
    pub expanded: BTreeSet<String>,
    /// Pinned notes (`pins.rs`), in the order they were pinned.
    pub pinned: Vec<String>,
    /// The Pinned group in the tree is open.
    pub pins_open: bool,
    pub mode: Mode,
    pub left_panel: Panel,
    /// The sidebar lies over the note of a narrow window. It closes after a choice.
    pub drawer: bool,
    /// The search opened the sidebar, so it closes the sidebar again.
    side_for_search: bool,
    pub query: TextEdit,
    pub palette: Option<Palette>,
    pub settings_open: bool,
    pub set_sec: Sec,
    pub focus: bool,
    pub vault_menu: bool,
    /// The menu with the other formats, over the buttons under the note.
    pub fmt_menu: bool,
    /// The list of a select in the settings that is open, by the key of its button.
    pub picking: Option<String>,
    /// The search field is about to take the keys. It has them once it is on screen.
    search_waits: bool,
    pub renaming: Option<TextEdit>,
    pub creating: Option<TextEdit>,
    /// Takes the last focus change of a field that a handler has just closed. The field itself
    /// must not come back for it.
    pub closed_field: TextEdit,
    /// The heading at the top of the preview, for the outline's dot.
    pub prev_head: usize,
    /// One editor per open note, so each keeps its caret and undo history.
    pub edits: HashMap<String, TextEdit>,
    /// Single-line fields in settings, by key.
    pub fields: HashMap<String, TextEdit>,
    pub reveal: BTreeSet<String>,
    pub sync_status: SyncStatus,
    pub mcp_copied: bool,
    pub notice: Option<String>,
    /// The update check and the update itself (`update.rs`).
    pub update: crate::update::UpdateState,
    /// The toolbar's dictation button (`dictation.rs`).
    pub dictation: crate::dictation::Dictation,
    pub writer: Writer,
    pub(crate) dirty: BTreeSet<String>,
    /// The text that each unsaved note had before the edits, or None for a new note.
    was: HashMap<String, Option<String>>,
    save_at: Option<f64>,
    state_at: Option<f64>,
    /// The app clock in seconds, from `poll` (virtual in headless runs).
    pub(crate) now: std::cell::Cell<f64>,
    /// Note counts for the welcome screen's recent list, read once per visit.
    pub counts: HashMap<PathBuf, usize>,
    /// The note on screen closed and the next one took its place, so that one starts at its top.
    pub(crate) from_top: bool,
    /// The note whose tab the strip last scrolled to.
    tab_in_sight: Option<String>,
    /// The system appearance as the last view saw it, for commands run from keys.
    pub sys_dark: std::cell::Cell<bool>,
    /// The size of the window as the last view saw it.
    pub view_w: std::cell::Cell<f32>,
    pub view_h: std::cell::Cell<f32>,
    pub mcp_copied_at: Option<Instant>,
    pub mcp_http: Option<crate::mcp::HttpServer>,
    pub mcp_http_error: Option<String>,
    /// The port that the server could not take, and when to try it again.
    mcp_http_retry: Option<(u16, f64)>,
    /// The editor's caret as the last frame saw it: note, anchor, focus, text length.
    last_caret: Option<(String, usize, usize, usize)>,
    /// A key reached the editor since the last frame.
    pub key_moved: bool,
    pub(crate) waker: Option<rune::Waker>,
    pub(crate) watcher: Option<crate::watch::Watcher>,
    /// Counts name lookups rebuilt, so cached lines redraw when a link's target appears.
    pub names_gen: u64,
    /// Set by the theme watcher when Omarchy switches themes.
    theme_changed: Option<std::sync::Arc<std::sync::atomic::AtomicBool>>,
    pub dragging: Option<crate::folders::DragNote>,
    pub tree_menu: Option<crate::folders::TreeMenu>,
    pub new_folder: Option<crate::folders::NewFolder>,
    pub sync: crate::sync::app::SyncState,
    pub images: crate::images::Images,
    /// Files are dragged over the note.
    pub drop_over: bool,
    /// Locked notes open for reading and editing, by path. The plain text lives only here and
    /// in the note's editor. The folder copy in `vault.files` stays sealed.
    pub unlocked: HashMap<String, Unlocked>,
    /// The "Lock this note" dialog is open, with this error, or an empty string for none.
    pub lock_dialog: Option<String>,
    /// Why the last unlock failed.
    pub unlock_error: Option<String>,
    /// The scroll bars (`ui/scroll_bar.rs`).
    pub bars: crate::ui::scroll_bar::Bars,
}

/// A locked note while it is open.
pub struct Unlocked {
    pub key: crate::lock::Key,
    pub text: String,
}

pub fn init() -> App {
    let unreadable = store::keep_unreadable();
    let mut persist = store::load();
    let writer = Writer::start();
    seed_sample(&mut persist);
    let mut app = App {
        screen: Screen::Welcome,
        persist,
        vault: None,
        names: Names::default(),
        tabs: Vec::new(),
        active: None,
        recent: Vec::new(),
        expanded: BTreeSet::new(),
        pinned: Vec::new(),
        pins_open: true,
        mode: Mode::Source,
        left_panel: Panel::Files,
        drawer: false,
        side_for_search: false,
        query: TextEdit::new(""),
        palette: None,
        settings_open: false,
        set_sec: Sec::Appearance,
        focus: false,
        vault_menu: false,
        fmt_menu: false,
        picking: None,
        search_waits: false,
        renaming: None,
        creating: None,
        closed_field: TextEdit::new(""),
        prev_head: 0,
        edits: HashMap::new(),
        fields: HashMap::new(),
        reveal: BTreeSet::new(),
        sync_status: SyncStatus::Idle,
        mcp_copied: false,
        notice: None,
        update: Default::default(),
        dictation: crate::dictation::Dictation::new(),
        writer,
        dirty: BTreeSet::new(),
        was: HashMap::new(),
        save_at: None,
        state_at: None,
        now: std::cell::Cell::new(0.0),
        counts: HashMap::new(),
        from_top: false,
        tab_in_sight: None,
        sys_dark: std::cell::Cell::new(false),
        view_w: std::cell::Cell::new(1280.0),
        view_h: std::cell::Cell::new(800.0),
        mcp_copied_at: None,
        mcp_http: None,
        mcp_http_error: None,
        mcp_http_retry: None,
        last_caret: None,
        key_moved: false,
        waker: None,
        watcher: None,
        names_gen: 0,
        theme_changed: None,
        dragging: None,
        tree_menu: None,
        new_folder: None,
        sync: Default::default(),
        images: Default::default(),
        drop_over: false,
        unlocked: HashMap::new(),
        lock_dialog: None,
        unlock_error: None,
        bars: Default::default(),
    };
    crate::theme::reload_omarchy();
    crate::update::clean_up();
    if let Some(old) = unreadable {
        app.notice = Some(format!("Quire could not read its settings, so it starts with new ones. The old file is {}.", store::tilde(&old)));
    }
    if let Some(from) = app.persist.updated_from.take() {
        if from != crate::update::CURRENT {
            app.notice = Some(format!("Quire is updated to {}.", crate::update::CURRENT));
        }
        app.persist_later();
    }
    // The remote folder used to be one value for every notes folder. Each folder has its own now.
    for c in app.persist.settings.sync.cfg.values_mut() {
        c.remove("prefix");
    }
    app.mode = if app.persist.mode == "preview" { Mode::Preview } else { Mode::Source };
    let target = crate::cli::start_target().unwrap_or_else(|gone| {
        eprintln!("quire: {} does not exist", gone.display());
        app.notice = Some(format!("Quire could not find {}.", gone.display()));
        None
    });
    let note = target.as_ref().and_then(|t| t.1.clone());
    let start = target.map(|t| t.0).or_else(|| app.persist.last.clone());
    if let Some(p) = start {
        if let Err(e) = app.load_vault(&p) {
            app.screen = Screen::Welcome;
            app.notice = Some(format!("Could not open {}: {e}", store::tilde(&p)));
        } else if let Some(n) = note.filter(|n| app.files().contains_key(n)) {
            if !app.tabs.contains(&n) {
                app.tabs.push(n.clone());
            }
            app.active = Some(n);
            app.ensure_edit();
        }
    }
    if app.screen == Screen::Welcome {
        app.refresh_counts();
    }
    app
}

/// Puts a note's new text in its editor as one undo step. The caret stays at the same words.
pub(crate) fn put_text(e: &mut TextEdit, text: &str) {
    if e.text == text {
        return;
    }
    let same = |a: &mut dyn Iterator<Item = char>, b: &mut dyn Iterator<Item = char>| a.zip(b).take_while(|(x, y)| x == y).map(|(x, _)| x.len_utf8()).sum::<usize>();
    let start = same(&mut e.text.chars(), &mut text.chars());
    let tail = same(&mut e.text[start..].chars().rev(), &mut text[start..].chars().rev());
    let (old, new) = (e.text.len() - tail, text.len() - tail);
    let at = |p: usize| match p {
        p if p <= start => p,
        p if p >= old => p - old + new,
        p => p.min(new),
    };
    let (anchor, focus) = (at(e.anchor), at(e.focus));
    e.undo_group(|e| {
        e.set_selection(start, old);
        e.insert(&text[start..new]);
    });
    e.set_selection(anchor, focus);
}

/// The sample folder: `~/Documents/Field Notes`, as the design has it. If a folder with that
/// name already exists and is not Quire's sample, the sample goes to Quire's data folder.
fn sample_path(p: &Persist) -> PathBuf {
    let docs = store::documents_dir().join(crate::sample::NAME);
    let fallback = store::dirs().map(|d| d.data().join(crate::sample::NAME));
    if let Some(known) = p.vaults.iter().find(|v| v.name == crate::sample::NAME && (v.path == docs || Some(&v.path) == fallback.as_ref())) {
        return known.path.clone();
    }
    if !docs.exists() {
        return docs;
    }
    fallback.unwrap_or(docs)
}

fn seed_sample(p: &mut Persist) {
    if p.seeded {
        return;
    }
    let path = sample_path(p);
    if !path.exists() && vault::write_sample(&path).is_err() {
        return;
    }
    p.seeded = true;
    if !p.vaults.iter().any(|v| v.path == path) {
        p.vaults.push(VaultRef { name: crate::sample::NAME.into(), path: path.clone() });
    }
    let tabs: Vec<String> = crate::sample::TABS.iter().map(|s| s.to_string()).collect();
    p.sessions.insert(
        path.to_string_lossy().into_owned(),
        Session { tabs: tabs.clone(), active: Some(tabs[0].clone()), recent: tabs, expanded: vec!["Drafts".into(), "Journal".into()], ..Default::default() },
    );
    p.last = Some(path);
    let _ = store::save(p);
}

impl App {
    pub fn settings(&self) -> &Settings {
        &self.persist.settings
    }

    pub fn files(&self) -> &BTreeMap<String, String> {
        static EMPTY: BTreeMap<String, String> = BTreeMap::new();
        self.vault.as_ref().map_or(&EMPTY, |v| &v.files)
    }

    /// The active note's text. An unlocked note gives its plain text, and a locked note none.
    pub fn active_text(&self) -> &str {
        let Some(a) = &self.active else { return "" };
        if let Some(u) = self.unlocked.get(a) {
            return &u.text;
        }
        self.files().get(a).map_or("", |t| if crate::lock::is_locked(t) { "" } else { t.as_str() })
    }

    /// The note at `p` is locked and not open: its text needs the password.
    pub fn note_locked(&self, p: &str) -> bool {
        !self.unlocked.contains_key(p) && self.files().get(p).is_some_and(|t| crate::lock::is_locked(t))
    }

    /// The note at `p` is locked and open now.
    pub fn note_unlocked(&self, p: &str) -> bool {
        self.unlocked.contains_key(p)
    }

    pub fn is_dark(&self, system_dark: bool) -> bool {
        self.palette(system_dark).dark
    }

    /// Light or dark mode now. On Omarchy, "Match system" follows the Omarchy theme's mode.
    pub fn dark_mode(&self, system_dark: bool) -> bool {
        match self.settings().theme.as_str() {
            "dark" => true,
            "system" => crate::theme::omarchy().map_or(system_dark, |o| o.dark),
            _ => false,
        }
    }

    /// The theme picked for dark or light mode. Without a pick it is Paper or Ink, or the
    /// Omarchy theme under "Match system" when its mode matches.
    pub fn theme_id(&self, dark: bool) -> String {
        let set = self.settings();
        if let Some(id) = if dark { &set.dark_theme } else { &set.light_theme } {
            return id.clone();
        }
        if set.theme == "system" && crate::theme::omarchy().is_some_and(|o| o.dark == dark) {
            "omarchy".into()
        } else if dark {
            "ink".into()
        } else {
            "paper".into()
        }
    }

    /// The colours to draw with: the theme of the current mode, with the accent from the settings.
    pub fn palette(&self, system_dark: bool) -> &'static crate::theme::Pal {
        let dark = self.dark_mode(system_dark);
        crate::theme::themed(&self.theme_id(dark), dark, &self.settings().accent)
    }

    pub(crate) fn rebuild_names_pub(&mut self) {
        self.rebuild_names();
    }

    fn rebuild_names(&mut self) {
        self.names = Names::build(self.files());
        self.names_gen += 1;
    }

    pub fn folder_list(&self) -> Vec<String> {
        let Some(v) = &self.vault else { return Vec::new() };
        let mut set: BTreeSet<String> = v.folders.iter().cloned().collect();
        // A note from another app can bring new folders, one in the other.
        for p in v.files.keys() {
            set.extend(p.match_indices('/').map(|(i, _)| p[..i].to_string()));
        }
        let mut list: Vec<String> = set.into_iter().collect();
        list.sort_by_cached_key(|f| crate::order::key(f));
        list
    }

    // ---------- Persistence ----------

    pub fn persist_later(&mut self) {
        self.state_at = Some(self.now.get() + 0.4);
    }

    fn session(&self) -> Session {
        Session {
            tabs: self.tabs.clone(),
            active: self.active.clone(),
            recent: self.recent.iter().take(30).cloned().collect(),
            expanded: self.expanded.iter().cloned().collect(),
            pinned: self.pinned.clone(),
            pins_closed: !self.pins_open,
        }
    }

    fn store_session(&mut self) {
        if let Some(v) = &self.vault {
            let key = v.path.to_string_lossy().into_owned();
            let s = self.session();
            self.persist.sessions.insert(key, s);
        }
        self.persist.mode = if self.mode == Mode::Preview { "preview" } else { "source" }.into();
    }

    /// Runs before each frame: writes due notes and settings, and picks up writer errors.
    pub fn poll(&mut self, t: f64, tx: &mut Tx) -> bool {
        self.now.set(t);
        let now = Instant::now();
        // Changes from other apps come first. A note with unsaved edits is still marked, so its
        // edits win over a change read at the same moment.
        let mut changed = self.apply_outside_changes();
        // A wider window has room for the sidebar beside the note.
        if self.drawer && self.docks() {
            self.drawer = false;
            changed = true;
        }
        // A rename is done when its field loses the focus.
        if self.renaming.as_ref().is_some_and(|e| !e.focused) {
            self.finish_rename();
            changed = true;
        }
        // A press on an empty part of the window takes the keys from every field. The note takes
        // them back, so the next words are not lost.
        if tx.focused().is_some() {
            self.search_waits = false;
        } else if self.note_waits() {
            self.focus_editor(tx);
        }
        if self.save_at.is_some_and(|due| t >= due) {
            self.flush_notes();
        } else if let Some(due) = self.save_at {
            tx.wake_after(Duration::from_secs_f64(due - t));
        }
        if self.state_at.is_some_and(|due| t >= due) {
            self.flush_state();
        } else if let Some(due) = self.state_at {
            tx.wake_after(Duration::from_secs_f64(due - t));
        }
        if self.mcp_copied_at.is_some_and(|t| now >= t + Duration::from_millis(1600)) {
            self.mcp_copied_at = None;
            self.mcp_copied = false;
            changed = true;
        }
        changed |= self.sync_mcp_http(t, tx);
        changed |= self.check_link_click(tx);
        changed |= self.poll_sync(t, tx);
        changed |= self.poll_update(t, tx);
        changed |= self.images.poll();
        changed |= self.poll_dictation(tx);
        if self.theme_changed.as_ref().is_some_and(|f| f.swap(false, std::sync::atomic::Ordering::SeqCst)) {
            changed |= crate::theme::reload_omarchy();
        }
        if let Ok(mut e) = self.writer.errors.lock() {
            if let Some(m) = e.pop() {
                self.notice = Some(m);
                e.clear();
                changed = true;
            }
        }
        self.start_at_top(tx);
        // The tab of the note on screen stays in sight when the strip scrolls.
        if self.tab_in_sight != self.active {
            self.tab_in_sight = self.active.clone();
            if let Some(a) = &self.active {
                tx.scroll_into_view(format!("tab:{a}"));
            }
        }
        changed
    }

    pub fn set_waker(&mut self, w: rune::Waker) {
        self.images.start(w.clone());
        self.dictation.look(w.clone());
        self.theme_changed = Some(crate::watch::watch_theme(w.clone()));
        self.writer.set_waker(w.clone());
        self.waker = Some(w);
        self.watch_vault();
    }

    fn watch_vault(&mut self) {
        self.watcher = self.vault.as_ref().map(|v| crate::watch::start(v.path.clone(), self.waker.clone()));
    }

    /// Takes changes other apps made to the folder. A note with edits not yet saved, or with a
    /// save that failed, keeps the edits. The save then keeps the other text in a conflict copy.
    pub(crate) fn apply_outside_changes(&mut self) -> bool {
        let Some(w) = &self.watcher else { return false };
        let c = match w.inbox.lock() {
            Ok(mut b) => std::mem::take(&mut *b),
            Err(_) => return false,
        };
        if c.is_empty() {
            return false;
        }
        let mut any = false;
        let root = self.vault.as_ref().map(|v| v.path.clone()).unwrap_or_default();
        if let Some(v) = &mut self.vault {
            let n = v.folders.len();
            v.folders.retain(|f| !c.gone_folders.contains(f) || !vault::is_gone(&root.join(f)));
            any |= v.folders.len() != n;
            for f in c.new_folders {
                if !v.folders.contains(&f) && root.join(&f).is_dir() {
                    v.folders.push(f);
                    any = true;
                }
            }
            v.folders.sort();
        }
        for (rel, text) in c.changed {
            if self.dirty.contains(&rel) || self.writer.is_unsaved(&root, &rel) || self.files().get(&rel) == Some(&text) {
                continue;
            }
            // Quire's own save, read back by the watcher. The editor can already hold newer
            // words, and the old text must not replace them. Another app can also bring that
            // text back, and then it is still in the file.
            if self.writer.saved_here(&root, &rel, &text) && vault::read_note(&root.join(&rel)).ok().as_ref() != Some(&text) {
                continue;
            }
            self.writer.forget_saves(&root, &rel);
            if self.unlocked.contains_key(&rel) {
                self.outside_locked_text(&rel, text);
                any = true;
                continue;
            }
            let new = !self.files().contains_key(&rel);
            self.show_text(&rel, &text);
            if let Some(v) = &mut self.vault {
                if new {
                    v.born.insert(rel.clone(), now_ns());
                }
                v.files.insert(rel, text);
            }
            any = true;
        }
        for rel in c.removed {
            // Some programs remove a file for a moment while they save it.
            let gone = vault::is_gone(&root.join(&rel));
            if !gone || self.dirty.contains(&rel) || self.writer.is_unsaved(&root, &rel) {
                continue;
            }
            self.writer.forget_saves(&root, &rel);
            if let Some(v) = &mut self.vault {
                if v.files.remove(&rel).is_some() {
                    any = true;
                }
            }
            if self.tabs.contains(&rel) {
                self.close_tab(&rel);
            }
            self.recent.retain(|x| x != &rel);
            self.pinned.retain(|x| x != &rel);
        }
        if any {
            self.rebuild_names();
            self.ensure_edit();
        }
        any
    }

    /// A text field gives no click event, so a click shows as a caret that moved with no key
    /// and no text change. With Ctrl (⌘ on macOS) held, that click follows the link under it.
    fn check_link_click(&mut self, tx: &mut Tx) -> bool {
        let Some(a) = self.active.clone() else {
            self.last_caret = None;
            return false;
        };
        let Some(e) = self.edits.get(&a) else { return false };
        let cur = (a.clone(), e.anchor, e.focus, e.text.len());
        let clicked = self.last_caret.as_ref().is_some_and(|l| l.0 == cur.0 && l.3 == cur.3 && (l.1, l.2) != (cur.1, cur.2))
            && !self.key_moved
            && cur.1 == cur.2
            && e.focused
            && self.mode == Mode::Source
            && tx.mods().cmd;
        self.last_caret = Some(cur);
        self.key_moved = false;
        if clicked {
            crate::ui::follow_link_at_caret(self, tx);
            return true;
        }
        false
    }

    /// Starts, updates or stops the HTTP MCP server to match the settings.
    fn sync_mcp_http(&mut self, t: f64, tx: &mut Tx) -> bool {
        let m = &self.persist.settings.mcp;
        let want = m.enabled && m.transport == "http" && self.vault.is_some();
        let port: Option<u16> = m.port.parse().ok().filter(|p| *p > 0);
        if !want || port.is_none() {
            let had = self.mcp_http.take().is_some() || self.mcp_http_error.is_some();
            self.mcp_http_retry = None;
            if want && port.is_none() {
                let msg = Some("The server does not run. The port must be a number from 1 to 65535.".to_string());
                let changed = self.mcp_http_error != msg;
                self.mcp_http_error = msg;
                return changed;
            }
            self.mcp_http_error = None;
            return had;
        }
        let port = port.unwrap_or(3917);
        let cfg = crate::mcp::HttpCfg {
            root: self.vault.as_ref().map(|v| v.path.clone()).unwrap_or_default(),
            mcp: m.clone(),
            update_links: self.persist.settings.update_links,
        };
        if let Some(srv) = &self.mcp_http {
            if srv.port == port {
                if let Ok(mut c) = srv.cfg.lock() {
                    if *c != cfg {
                        *c = cfg;
                    }
                }
                return false;
            }
            self.mcp_http = None;
        }
        if let Some((failed, again)) = self.mcp_http_retry
            && failed == port
            && t < again
        {
            tx.wake_after(Duration::from_secs_f64(again - t));
            return false;
        }
        let error = match crate::mcp::serve_http(port, cfg) {
            Ok(srv) => {
                self.mcp_http = Some(srv);
                self.mcp_http_retry = None;
                None
            }
            // Another copy of Quire can have the port. After an update that copy quits soon.
            Err(e) => {
                self.mcp_http_retry = Some((port, t + 5.0));
                tx.wake_after(Duration::from_secs(5));
                Some(format!("The server does not run on port {port}: {e}."))
            }
        };
        let changed = self.mcp_http.is_some() || self.mcp_http_error != error;
        self.mcp_http_error = error;
        changed
    }

    pub fn flush_notes(&mut self) {
        self.save_at = None;
        if self.send_unsaved() {
            self.sync_after_save();
        }
    }

    /// Saves unsaved notes and waits for the disk, for code that reads or replaces a folder next.
    fn save_and_wait(&mut self) {
        self.flush_notes();
        self.writer.wait(Duration::from_secs(5));
    }

    /// Gives the unsaved notes to the writer. True when there were any.
    pub(crate) fn send_unsaved(&mut self) -> bool {
        let Some(v) = &self.vault else { return false };
        let any = !self.dirty.is_empty();
        for rel in std::mem::take(&mut self.dirty) {
            if let Some(text) = v.files.get(&rel) {
                self.writer.save(&v.path, &rel, text, self.was.remove(&rel));
            }
        }
        self.was.clear();
        any
    }

    /// Puts a note's new text in the folder copy, to save soon.
    pub(crate) fn change(&mut self, rel: &str, text: String) {
        let Some(v) = &mut self.vault else { return };
        let was = v.files.insert(rel.to_string(), text);
        if !self.dirty.contains(rel) {
            self.was.insert(rel.to_string(), was);
        }
        self.mark_dirty(rel);
    }

    pub fn flush_state(&mut self) {
        self.state_at = None;
        self.store_session();
        self.writer.send(Op::SaveState(Box::new(self.persist.clone())));
    }

    /// Saves everything now, for quitting: queued disk work finishes, then notes that are still
    /// unsaved are written on this thread, so nothing is lost when the process ends.
    pub fn flush_all(&mut self) {
        self.finish_rename();
        self.flush_notes();
        self.writer.wait(Duration::from_secs(5));
        for (rel, e) in self.writer.save_now() {
            eprintln!("quire: could not save {rel}: {e}");
        }
        self.store_session();
        // From the welcome screen, Quire starts there again.
        if let Some(v) = self.vault.as_ref().filter(|_| self.screen == Screen::Vault) {
            self.persist.last = Some(v.path.clone());
        }
        if let Err(e) = store::save(&self.persist) {
            eprintln!("quire: could not save the settings: {e}");
        }
    }

    fn mark_dirty(&mut self, rel: &str) {
        self.dirty.insert(rel.to_string());
        if self.save_at.is_none() {
            self.save_at = Some(self.now.get() + 0.5);
        }
    }

    /// Changes a note's text from outside the editor (a task box, a link rewrite).
    pub fn set_text(&mut self, rel: &str, text: String) {
        // Another device can lock a note between a frame and the press on its task box.
        if self.note_locked(rel) {
            return;
        }
        if let Some(e) = self.edits.get_mut(rel) {
            put_text(e, &text);
        }
        if self.unlocked.contains_key(rel) {
            self.store_unlocked(rel, text);
            return;
        }
        self.change(rel, text);
    }

    // ---------- Folders ----------

    pub fn refresh_counts(&mut self) {
        self.counts = self.persist.vaults.iter().map(|v| (v.path.clone(), vault::count_notes(&v.path))).collect();
    }

    pub fn load_vault(&mut self, path: &Path) -> std::io::Result<()> {
        // The folder can be the one that is open now, so its notes go to disk first.
        self.save_and_wait();
        let mut v = vault::load(path)?;
        for (rel, text) in self.writer.unsaved_in(path) {
            v.born.entry(rel.clone()).or_insert_with(now_ns);
            v.files.insert(rel, text);
        }
        self.store_session();
        let key = path.to_string_lossy().into_owned();
        let ses = self.persist.sessions.get(&key).cloned().unwrap_or_default();
        self.tabs = ses.tabs.into_iter().filter(|p| v.files.contains_key(p)).collect();
        self.active = ses.active.filter(|a| v.files.contains_key(a)).or_else(|| self.tabs.first().cloned());
        self.recent = ses.recent.into_iter().filter(|p| v.files.contains_key(p)).collect();
        if self.recent.is_empty() {
            self.recent = self.tabs.clone();
        }
        self.expanded = ses.expanded.into_iter().collect();
        self.pinned = ses.pinned.into_iter().filter(|p| v.files.contains_key(p)).collect();
        self.pins_open = !ses.pins_closed;
        if !self.persist.vaults.iter().any(|r| r.path == path) {
            self.persist.vaults.push(VaultRef { name: v.name.clone(), path: path.to_path_buf() });
        }
        self.persist.last = Some(path.to_path_buf());
        self.vault = Some(v);
        self.edits.clear();
        self.forget_folder();
        self.rebuild_names();
        if self.waker.is_some() {
            self.watch_vault();
        }
        self.screen = Screen::Vault;
        self.creating = None;
        self.query = TextEdit::new("");
        self.left_panel = Panel::Files;
        self.side_for_search = false;
        self.focus = false;
        self.settings_open = false;
        self.close_menus();
        self.renaming = None;
        self.ensure_edit();
        if self.mode == Mode::Source {
            if let Some(e) = self.cur_edit_opt() {
                e.focused = true;
            }
        }
        self.persist_later();
        self.sync_auto(0.5);
        Ok(())
    }

    /// Drops what belongs to the folder that was open: its unlocked notes, its menus and
    /// dialogs, and its image list. Another folder can have notes and images at the same paths.
    fn forget_folder(&mut self) {
        self.unlocked.clear();
        self.forget_passwords();
        self.tree_menu = None;
        self.new_folder = None;
        self.dragging = None;
        self.prev_head = 0;
        self.last_caret = None;
        self.images.forget_index();
    }

    pub fn open_vault(&mut self, path: PathBuf, tx: &mut Tx) {
        match self.load_vault(&path) {
            Ok(()) => {
                if let Some(v) = &self.vault {
                    tx.set_title(format!("{} · Quire", v.name));
                }
                self.focus_editor(tx);
            }
            Err(e) => self.notice = Some(format!("Could not open {}: {e}", store::tilde(&path))),
        }
    }

    pub fn open_folder_dialog(&mut self, tx: &mut Tx) {
        let options = FileDialogOptions { title: "Open a folder of notes".into(), directory: Some(store::documents_dir()), ..Default::default() };
        tx.open_folder(options, |s: &mut App, result, tx| match result {
            Ok(Some(path)) => s.open_vault(path, tx),
            Ok(None) => {}
            Err(e) => s.notice = Some(format!("Could not show the folder picker: {e}")),
        });
    }

    pub fn go_welcome(&mut self, tx: &mut Tx) {
        self.flush_notes();
        self.store_session();
        self.screen = Screen::Welcome;
        self.settings_open = false;
        self.close_menus();
        self.focus = false;
        self.renaming = None;
        self.persist.last = None;
        self.watcher = None;
        self.refresh_counts();
        self.persist_later();
        tx.set_title("Quire");
    }

    pub fn new_vault_path(&self) -> PathBuf {
        let name = md::clean_name(self.creating.as_ref().map_or("", |e| &e.text));
        // A name of dots alone is no name: ".." is the folder above.
        let name = if name.trim_matches('.').is_empty() { "Untitled notebook" } else { &name };
        store::documents_dir().join(name)
    }

    pub fn create_vault(&mut self, tx: &mut Tx) {
        let path = self.new_vault_path();
        if let Err(e) = std::fs::create_dir_all(&path) {
            self.notice = Some(format!("Could not create {}: {e}", store::tilde(&path)));
            return;
        }
        self.open_vault(path, tx);
    }

    pub fn forget_vault(&mut self, path: &Path) {
        self.persist.vaults.retain(|v| v.path != path);
        self.persist_later();
    }

    pub fn reset_sample(&mut self, tx: &mut Tx) {
        // The open folder keeps its last edits and its tabs. It can be the sample folder, so its
        // saves finish before the sample goes over them.
        self.save_and_wait();
        self.store_session();
        let path = sample_path(&self.persist);
        if let Err(e) = vault::write_sample(&path) {
            self.notice = Some(format!("Could not restore the sample notes: {e}"));
            return;
        }
        let tabs: Vec<String> = crate::sample::TABS.iter().map(|s| s.to_string()).collect();
        self.persist.sessions.insert(
            path.to_string_lossy().into_owned(),
            Session { tabs: tabs.clone(), active: Some(tabs[0].clone()), recent: tabs, expanded: vec!["Drafts".into(), "Journal".into()], ..Default::default() },
        );
        // Load without storing the current session over the one just written.
        self.vault = None;
        self.open_vault(path, tx);
        if let Some(e) = self.cur_edit_opt() {
            e.set_selection(0, 0);
        }
    }

    // ---------- Notes ----------

    pub fn ensure_edit(&mut self) {
        if let Some(a) = self.active.clone() {
            let text = match self.unlocked.get(&a) {
                Some(u) => u.text.clone(),
                None => self.files().get(&a).filter(|t| !crate::lock::is_locked(t)).cloned().unwrap_or_default(),
            };
            self.edits.entry(a).or_insert_with(|| {
                let mut e = TextEdit::new(text);
                e.set_selection(0, 0);
                e
            });
        }
    }

    /// Puts a note's new text from the disk or from another device in its editor. The editor of a
    /// locked note is empty, so a note that is locked before or after the change gets a new one.
    /// Ctrl+Z then never brings back that empty text, or a text that has a password now.
    pub(crate) fn show_text(&mut self, rel: &str, text: &str) {
        if self.note_locked(rel) || crate::lock::is_locked(text) {
            self.edits.remove(rel);
        } else if let Some(e) = self.edits.get_mut(rel) {
            put_text(e, text);
        }
    }

    pub fn cur_edit_opt(&mut self) -> Option<&mut TextEdit> {
        let a = self.active.clone()?;
        self.edits.get_mut(&a)
    }

    /// The active note's editor. The view only builds the editor while a note is active.
    pub fn cur_edit(&mut self) -> &mut TextEdit {
        self.ensure_edit();
        let key = self.active.clone().unwrap_or_default();
        self.edits.entry(key).or_insert_with(|| TextEdit::new(""))
    }

    /// The editor's text changed: keep the folder copy in step and save soon.
    pub fn after_edit(&mut self) {
        let Some(a) = self.active.clone() else { return };
        let Some(text) = self.edits.get(&a).map(|e| e.text.clone()) else { return };
        if self.unlocked.contains_key(&a) {
            self.store_unlocked(&a, text);
            return;
        }
        if self.note_locked(&a) {
            return;
        }
        if self.files().get(&a) != Some(&text) {
            self.change(&a, text);
        }
    }

    /// Gives the keys to the note. A locked note takes them in its password field.
    /// Whether the next keys belong to the note: it is on screen, nothing lies over it, and no
    /// field asks for words.
    fn note_waits(&self) -> bool {
        self.screen == Screen::Vault && self.active.is_some() && !self.note_covered() && self.renaming.is_none() && self.new_folder.is_none() && !self.search_waits
    }

    pub fn focus_editor(&mut self, tx: &mut Tx) {
        let Some(a) = &self.active else { return };
        if self.note_locked(a) {
            tx.focus("unlock-pass", false);
        } else if self.mode == Mode::Source {
            tx.focus("editor", false);
        }
    }

    pub fn open_file(&mut self, path: &str, sel: Option<Sel>, tx: &mut Tx) {
        if self.files().get(path).is_none() {
            return;
        }
        // A press on another note also ends a rename, and it comes before the field's blur.
        if self.active.as_deref() != Some(path) {
            self.finish_rename();
        }
        if !self.tabs.iter().any(|t| t == path) {
            self.tabs.push(path.to_string());
        }
        let changed = self.active.as_deref() != Some(path);
        if changed {
            self.forget_passwords();
        }
        self.active = Some(path.to_string());
        let mut d = md::dir(path).to_string();
        while !d.is_empty() {
            self.expanded.insert(d.clone());
            d = md::dir(&d).to_string();
        }
        self.recent.retain(|x| x != path);
        self.recent.insert(0, path.to_string());
        self.recent.truncate(30);
        self.renaming = None;
        self.close_menus();
        self.prev_head = 0;
        if sel.is_some_and(|s| s.force_source) {
            self.mode = Mode::Source;
        }
        self.ensure_edit();
        if let Some(s) = sel {
            if let Some(e) = self.cur_edit_opt() {
                let n = e.text.len();
                e.set_selection(s.start.min(n), s.end.min(n));
                e.break_history_group();
            }
            if let Some(line) = s.line {
                tx.scroll_key_to(format!("ln-{line}"), 120.0);
            }
        } else if changed {
            tx.scroll_to_instant("doc-scroll", 0.0, 0.0);
        }
        self.focus_editor(tx);
        self.persist_later();
    }

    pub fn close_tab(&mut self, p: &str) {
        let Some(i) = self.tabs.iter().position(|x| x == p) else { return };
        self.tabs.remove(i);
        self.edits.remove(p);
        // A closed note locks again.
        self.unlocked.remove(p);
        if self.active.as_deref() == Some(p) {
            self.forget_passwords();
            self.active = self.tabs.get(i.min(self.tabs.len().saturating_sub(1))).cloned();
            if self.active.is_none() {
                self.focus = false;
            }
            // The next note can be one that this window has not shown yet. Without its text the
            // editor puts each press at the start of the note.
            self.ensure_edit();
            self.from_top = true;
        }
        self.renaming = None;
        self.persist_later();
    }

    /// Closes a tab with a press or a command. A name typed in the name field counts first.
    pub fn press_close_tab(&mut self, p: &str, tx: &mut Tx) {
        let renames = self.renaming.is_some() && self.active.as_deref() == Some(p);
        self.finish_rename();
        let p = if renames { self.active.clone().unwrap_or_default() } else { p.to_string() };
        self.close_tab(&p);
        self.start_at_top(tx);
        self.focus_editor(tx);
    }

    /// Scrolls to the top when another note took the place of a closed one.
    pub(crate) fn start_at_top(&mut self, tx: &mut Tx) {
        if std::mem::take(&mut self.from_top) {
            tx.scroll_to_instant("doc-scroll", 0.0, 0.0);
        }
    }

    pub fn toggle_folder(&mut self, p: &str) {
        if !self.expanded.remove(p) {
            self.expanded.insert(p.to_string());
        }
        self.persist_later();
    }

    pub(crate) fn unique_path(&self, folder: &str, base: &str) -> String {
        let files = self.files();
        let mut p = md::join(folder, &format!("{base}.md"));
        let mut n = 2;
        while files.contains_key(&p) || self.vault.as_ref().is_some_and(|v| v.path.join(&p).exists()) {
            p = md::join(folder, &format!("{base} {n}.md"));
            n += 1;
        }
        p
    }

    pub fn new_note(&mut self, name: Option<&str>, tx: &mut Tx) {
        self.new_note_in(None, name, tx);
    }

    pub fn delete_note(&mut self) {
        let Some(p) = self.active.clone() else { return };
        // Unsaved edits go to disk first, so the trash holds the last text.
        self.flush_notes();
        self.unlocked.remove(&p);
        let Some(v) = &mut self.vault else { return };
        v.files.remove(&p);
        let root = v.path.clone();
        self.writer.send(Op::Delete { root, rel: p.clone() });
        self.recent.retain(|x| x != &p);
        self.pinned.retain(|x| x != &p);
        self.close_tab(&p);
        self.focus = false;
        self.rebuild_names();
        self.sync_after_save();
    }

    pub fn open_today(&mut self, tx: &mut Tx) {
        let ms = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis() as i64);
        let now = rune::LocalTime::at(ms);
        let p = format!("Journal/{:04}-{:02}-{:02}.md", now.year, now.month, now.day);
        let existing = self.files().get(&p).cloned();
        let text = match existing {
            Some(t) => t,
            None => {
                // The entry can be on disk and not in the list yet, or Quire cannot read it.
                let file = self.vault.as_ref().map(|v| v.path.join(&p)).unwrap_or_default();
                let c = match vault::read_note(&file) {
                    Ok(t) => {
                        if let Some(v) = &mut self.vault {
                            v.files.insert(p.clone(), t.clone());
                        }
                        t
                    }
                    Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                        let t = format!("# {}\n\n#journal\n\n", long_date(now.year, now.month, now.day));
                        self.change(&p, t.clone());
                        t
                    }
                    Err(e) => {
                        self.notice = Some(format!("Could not open {p}: {e}."));
                        return;
                    }
                };
                if let Some(v) = &mut self.vault {
                    v.born.insert(p.clone(), now_ns());
                    if !v.folders.iter().any(|f| f == "Journal") {
                        v.folders.push("Journal".into());
                        v.folders.sort();
                    }
                }
                self.rebuild_names();
                c
            }
        };
        let end = text.len();
        self.open_file(&p, Some(Sel { start: end, end, line: None, force_source: true }), tx);
    }

    pub fn open_link(&mut self, name: &str, tx: &mut Tx) {
        let t = md::link_target(name);
        // An image file is no note, so a link to it never makes one.
        if t.is_empty() || md::is_image(&t) {
            return;
        }
        match self.names.resolve(&t).map(str::to_string) {
            Some(p) => self.open_file(&p, None, tx),
            None => self.new_note(Some(&t), tx),
        }
    }

    pub fn toggle_task(&mut self, line: usize) {
        let Some(a) = self.active.clone() else { return };
        let t = md::toggle_task(self.active_text(), line);
        self.set_text(&a, t);
    }

    pub fn start_rename(&mut self, tx: &mut Tx) {
        let Some(a) = &self.active else { return };
        let mut e = TextEdit::new(md::base(a));
        let n = e.text.len();
        e.set_selection(0, n);
        e.focused = true;
        self.renaming = Some(e);
        // Focus mode hides the name.
        self.focus = false;
        tx.focus("rename", false);
    }

    pub fn cancel_rename(&mut self, tx: &mut Tx) {
        self.renaming = None;
        self.focus_editor(tx);
    }

    /// Enter in the name field.
    pub fn commit_rename(&mut self, tx: &mut Tx) {
        self.finish_rename();
        self.focus_editor(tx);
    }

    /// Closes the name field and gives the note the name in it. An empty name changes nothing.
    pub(crate) fn finish_rename(&mut self) {
        let Some(e) = self.renaming.take() else { return };
        let Some(old) = self.active.clone() else { return };
        let val = crate::folders::note_name(&e.text);
        let np = md::join(md::dir(&old), &format!("{val}.md"));
        if val.is_empty() || np == old || self.refuse_name(&np, "notes") {
            return;
        }
        if self.files().contains_key(&np) {
            self.say_name_taken(md::dir(&old), &val);
            return;
        }
        self.move_file(&old, &np);
    }

    /// Gives the note at `from` the path `to`, on disk and in everything that knows the note by
    /// its path. The note keeps its tab, caret and history, and links to it follow. A file that
    /// cannot move stays where it is, with a notice.
    pub(crate) fn move_file(&mut self, from: &str, to: &str) {
        // Pending writes go first, so the file to rename exists on disk.
        self.flush_notes();
        let Some(root) = self.vault.as_ref().map(|v| v.path.clone()) else { return };
        if let Err(e) = self.writer.rename(&root, from, to) {
            let taken = e.kind() == std::io::ErrorKind::AlreadyExists && std::fs::symlink_metadata(root.join(to)).is_ok();
            self.notice = Some(if taken {
                format!("{} already has a file named {}.", crate::folders::place(md::dir(to)), to.rsplit('/').next().unwrap_or(to))
            } else {
                format!("Could not rename {}: {e}.", md::base(from))
            });
            return;
        }
        if let Some(v) = &mut self.vault {
            let text = v.files.remove(from).unwrap_or_default();
            v.files.insert(to.to_string(), text);
            if let Some(b) = v.born.remove(from) {
                v.born.insert(to.to_string(), b);
            }
        }
        if let Some(u) = self.unlocked.remove(from) {
            self.unlocked.insert(to.to_string(), u);
        }
        if let Some(ed) = self.edits.remove(from) {
            self.edits.insert(to.to_string(), ed);
        }
        for t in self.tabs.iter_mut().chain(self.recent.iter_mut()).chain(self.pinned.iter_mut()).chain(self.active.iter_mut()) {
            if t == from {
                *t = to.to_string();
            }
        }
        let before = self.names.clone();
        self.rebuild_names();
        if self.settings().update_links {
            // The note keeps its images in the new folder.
            let text = match self.unlocked.get(to) {
                Some(u) => Some(&u.text),
                None => self.files().get(to).filter(|t| !crate::lock::is_locked(t)),
            };
            if let Some(t) = text.filter(|_| md::dir(from) != md::dir(to)) {
                let new = crate::images::move_note(&root, t, md::dir(from), md::dir(to));
                if new != *t {
                    self.set_text(to, new);
                }
            }
            for (p, t) in md::relink(self.files(), &before, &self.names, from, to) {
                self.set_text(&p, t);
            }
        }
        self.persist_later();
        self.sync_after_save();
    }

    // ---------- Modes and panels ----------

    pub fn toggle_mode(&mut self, tx: &mut Tx) {
        if self.active.is_none() {
            return;
        }
        self.mode = if self.mode == Mode::Source { Mode::Preview } else { Mode::Source };
        if self.mode == Mode::Source {
            self.focus_editor(tx);
        }
        self.persist_later();
    }


    pub fn toggle_focus(&mut self, tx: &mut Tx) {
        if self.active.is_none() {
            return;
        }
        self.focus = !self.focus;
        self.close_menus();
        self.focus_editor(tx);
        crate::ui::editor::keep_caret_in_view(self, tx);
    }

    /// Whether the window has room for the sidebar beside the note.
    pub fn docks(&self) -> bool {
        self.view_w.get() >= crate::ui::DOCK_W
    }

    pub(crate) fn sidebar_shows(&self) -> bool {
        self.drawer || (self.docks() && self.persist.left_open)
    }

    /// Whether the note keeps a comfortable width beside the outline.
    pub fn outline_fits(&self) -> bool {
        crate::ui::outline_fits(self.view_w.get(), self.docks() && self.persist.left_open)
    }

    /// Closes the menus, the palette, and the sidebar of a narrow window.
    pub(crate) fn close_menus(&mut self) {
        self.palette = None;
        self.vault_menu = false;
        self.fmt_menu = false;
        self.picking = None;
        self.tree_menu = None;
        self.drawer = false;
    }

    /// Shows the sidebar with `panel`: beside the note, or over it in a narrow window.
    pub(crate) fn show_sidebar(&mut self, panel: Panel) {
        if self.docks() {
            if panel == Panel::Search && !self.persist.left_open {
                self.side_for_search = true;
            }
            self.persist.left_open = true;
        } else {
            self.drawer = true;
        }
        self.left_panel = panel;
        self.focus = false;
    }

    pub fn toggle_left(&mut self) {
        self.side_for_search = false;
        if self.docks() {
            self.persist.left_open = !self.persist.left_open;
            self.persist_later();
        } else {
            self.drawer = !self.drawer;
            self.left_panel = Panel::Files;
        }
    }

    pub fn toggle_right(&mut self) {
        self.persist.right_open = !self.persist.right_open;
        self.persist_later();
    }

    pub fn toggle_settings(&mut self, _tx: &mut Tx) {
        self.settings_open = !self.settings_open;
        self.close_menus();
    }

    /// A toolbar action on the active note's selection, as one undo step.
    pub fn format(&mut self, f: crate::format::Fmt, tx: &mut Tx) {
        if self.active.is_none() || self.mode != Mode::Source || self.active.as_deref().is_some_and(|a| self.note_locked(a)) {
            return;
        }
        let e = self.cur_edit();
        let ed = crate::format::apply(&e.text, e.anchor, e.focus, f);
        e.undo_group(|e| {
            e.set_selection(ed.start, ed.end);
            e.insert(&ed.insert);
            e.set_selection(ed.sel.0, ed.sel.1);
        });
        self.after_edit();
        self.focus_editor(tx);
    }

    /// The toolbar's microphone. The editor keeps the focus, so the words land at its caret.
    pub fn dictate(&mut self, tx: &mut Tx) {
        let Some(kind) = self.dictation.kind else { return };
        if self.active.is_none() || self.mode != Mode::Source || self.active.as_deref().is_some_and(|a| self.note_locked(a)) {
            return;
        }
        self.focus_editor(tx);
        match kind {
            // macOS dictation starts after the frame that resets the input method.
            crate::dictation::Kind::Mac => {
                self.dictation.start_at = Some(Instant::now() + crate::dictation::MAC_DELAY);
                tx.wake_after(crate::dictation::MAC_DELAY);
            }
            crate::dictation::Kind::Omarchy => self.dictation.run(self.waker.clone()),
        }
    }

    /// Shows the button when the system has dictation, starts macOS dictation when it is due, and
    /// shows a failed start.
    fn poll_dictation(&mut self, tx: &mut Tx) -> bool {
        if let Some(due) = self.dictation.start_at {
            let now = Instant::now();
            if now >= due {
                self.dictation.start_at = None;
                self.dictation.run(None);
            } else {
                tx.wake_after(due - now);
            }
        }
        let found = self.dictation.found();
        match self.dictation.take_error() {
            Some(m) => {
                self.notice = Some(m);
                true
            }
            None => found,
        }
    }

    /// Saves everything, then closes the window.
    pub fn quit(&mut self, tx: &mut Tx) {
        self.flush_all();
        tx.close_window();
    }

    pub fn open_settings(&mut self) {
        self.settings_open = true;
        self.close_menus();
    }

    pub fn open_search(&mut self, tx: &mut Tx) {
        self.close_menus();
        self.show_sidebar(Panel::Search);
        self.settings_open = false;
        let n = self.query.text.len();
        self.query.set_selection(0, n);
        // The editor must not take the words meant for the field.
        tx.blur();
        tx.focus("search", false);
        self.search_waits = true;
    }

    pub fn search_tag(&mut self, tag: &str) {
        self.close_menus();
        self.show_sidebar(Panel::Search);
        self.query = TextEdit::new(format!("#{tag}"));
        let n = self.query.text.len();
        self.query.set_selection(n, n);
    }

    /// Leaves the search. The tree comes back, and the note gets the keys.
    pub fn close_search(&mut self, tx: &mut Tx) {
        self.left_panel = Panel::Files;
        self.drawer = false;
        if std::mem::take(&mut self.side_for_search) {
            self.persist.left_open = false;
        }
        self.focus_editor(tx);
        self.persist_later();
    }

    pub fn open_palette(&mut self, mode: PalMode, tx: &mut Tx) {
        self.close_menus();
        self.palette = Some(Palette { mode, q: TextEdit::new(""), idx: 0 });
        self.settings_open = false;
        tx.focus("pal-input", false);
    }

    pub fn close_palette(&mut self, tx: &mut Tx) {
        self.palette = None;
        self.focus_editor(tx);
    }

    /// Whether a sheet, a menu or a dialog lies over the note.
    pub fn note_covered(&self) -> bool {
        self.palette.is_some() || self.settings_open || self.vault_menu || self.fmt_menu || self.tree_menu.is_some() || self.drawer || self.lock_dialog.is_some()
    }

    /// Escape closes the topmost thing, as in the design.
    pub fn escape(&mut self, tx: &mut Tx) -> bool {
        if self.palette.is_some() {
            self.close_palette(tx);
        } else if self.picking.is_some() {
            self.picking = None;
        } else if self.settings_open {
            self.settings_open = false;
        } else if self.vault_menu {
            self.vault_menu = false;
        } else if self.fmt_menu {
            self.fmt_menu = false;
        } else if self.tree_menu.is_some() {
            self.tree_menu = None;
        } else if self.new_folder.is_some() {
            self.new_folder = None;
        } else if self.renaming.is_some() {
            self.cancel_rename(tx);
        } else if self.creating.is_some() {
            self.creating = None;
        } else if self.focus {
            self.toggle_focus(tx);
        } else if self.left_panel == Panel::Search && self.sidebar_shows() {
            self.close_search(tx);
        } else if self.drawer {
            self.drawer = false;
        } else {
            return false;
        }
        true
    }

    /// Moves the caret, or the preview, to line `line`.
    pub fn jump(&mut self, line: usize, tx: &mut Tx) {
        if self.mode == Mode::Source {
            let pos = md::line_start(self.active_text(), line);
            if let Some(e) = self.cur_edit_opt() {
                e.set_selection(pos, pos);
                e.break_history_group();
            }
            tx.scroll_key_to(format!("ln-{line}"), 120.0);
            self.focus_editor(tx);
        } else {
            tx.scroll_key_to(format!("pv-{line}"), 32.0);
        }
    }

    pub fn set_theme(&mut self, theme: &str) {
        self.persist.settings.theme = theme.into();
        self.persist_later();
    }

    pub fn settings_mut(&mut self) -> &mut Settings {
        self.persist_later();
        &mut self.persist.settings
    }

    /// A settings text field, made on first use with `init`.
    pub fn field(&mut self, key: &str, init: impl FnOnce() -> String) -> &mut TextEdit {
        self.fields.entry(key.to_string()).or_insert_with(|| TextEdit::new(init()))
    }
}

pub(crate) fn now_ns() -> u128 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos())
}

/// "Thursday 12 November", as `toLocaleDateString('en-GB')` writes it.
fn long_date(year: i32, month: u32, day: u32) -> String {
    const DAYS: [&str; 7] = ["Sunday", "Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday"];
    const MONTHS: [&str; 12] = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];
    // Sakamoto's method: 0 is Sunday.
    const T: [i32; 12] = [0, 3, 2, 5, 0, 3, 5, 1, 4, 6, 2, 4];
    let y = if month < 3 { year - 1 } else { year };
    let w = (y + y / 4 - y / 100 + y / 400 + T[(month as usize + 11) % 12] + day as i32).rem_euclid(7);
    format!("{} {} {}", DAYS[w as usize], day, MONTHS[(month as usize + 11) % 12])
}

#[cfg(test)]
mod watch_race_tests {
    use rune::{Env, Runtime};

    /// The folder watcher reads Quire's own saves back. A read that is one save behind must not
    /// put the older text into the editor while the user types.
    #[test]
    fn an_old_save_does_not_undo_typing() {
        let _env = crate::scroll_tests::ENV.lock().unwrap_or_else(|e| e.into_inner());
        let dir = std::env::temp_dir().join(format!("quire-watchrace-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        // SAFETY: the ENV lock keeps other tests that read these variables out.
        unsafe {
            std::env::set_var("HOME", &dir);
            std::env::set_var("XDG_CONFIG_HOME", dir.join("cfg"));
            std::env::set_var("XDG_DATA_HOME", dir.join("data"));
        }
        let root = dir.join("notes");
        std::fs::create_dir_all(&root).unwrap();
        std::fs::write(root.join("Draft.md"), "one").unwrap();
        let mut rt = Runtime::new(super::init(), crate::ui::view, (1280.0, 800.0), Env { system_dark: false, scale: 1.0 });
        rt.update(|s, tx| {
            s.open_vault(root.clone(), tx);
            s.watcher = Some(crate::watch::Watcher::idle());
            s.mode = super::Mode::Source;
            s.open_file("Draft.md", None, tx);
            let type_text = |s: &mut super::App, t: &str| {
                s.cur_edit().replace_text(t.to_string());
                s.after_edit();
            };
            let feed = |s: &super::App, t: &str| {
                let w = s.watcher.as_ref().unwrap();
                w.inbox.lock().unwrap().changed.push(("Draft.md".into(), t.into()));
            };

            // The first save lands, and the watcher reads it a moment later.
            type_text(s, "one two");
            s.flush_notes();
            s.writer.wait(std::time::Duration::from_secs(5));
            feed(s, "one two");
            // More typing saves before the app takes the watcher's read.
            type_text(s, "one two three");
            s.flush_notes();
            s.apply_outside_changes();
            assert_eq!(s.active_text(), "one two three", "the editor keeps the newer words");
            assert_eq!(s.files()["Draft.md"], "one two three");

            // The same read while the newer save waits in the writer queue.
            type_text(s, "one two three four");
            feed(s, "one two three");
            s.flush_notes();
            s.apply_outside_changes();
            assert_eq!(s.active_text(), "one two three four");

            // A change another app makes still comes in.
            s.writer.wait(std::time::Duration::from_secs(5));
            feed(s, "edited in another app");
            assert!(s.apply_outside_changes());
            assert_eq!(s.active_text(), "edited in another app");
        });
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Another app changes a note, or deletes it, and then puts the old text back. Quire saved that
    /// text itself a moment before, but it is in the file again now.
    #[test]
    fn a_change_that_another_app_takes_back_comes_in() {
        let _env = crate::scroll_tests::ENV.lock().unwrap_or_else(|e| e.into_inner());
        let dir = std::env::temp_dir().join(format!("quire-watchback-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        // SAFETY: the ENV lock keeps other tests that read these variables out.
        unsafe {
            std::env::set_var("HOME", &dir);
            std::env::set_var("XDG_CONFIG_HOME", dir.join("cfg"));
            std::env::set_var("XDG_DATA_HOME", dir.join("data"));
        }
        let root = dir.join("notes");
        std::fs::create_dir_all(&root).unwrap();
        std::fs::write(root.join("Draft.md"), "one").unwrap();
        let mut rt = Runtime::new(super::init(), crate::ui::view, (1280.0, 800.0), Env { system_dark: false, scale: 1.0 });
        rt.update(|s, tx| {
            s.open_vault(root.clone(), tx);
            s.watcher = Some(crate::watch::Watcher::idle());
            s.mode = super::Mode::Source;
            s.open_file("Draft.md", None, tx);
            let save = |s: &mut super::App, t: &str| {
                s.cur_edit().replace_text(t.to_string());
                s.after_edit();
                s.flush_notes();
                // A note that still waits for the disk takes no change from outside.
                s.writer.wait(std::time::Duration::from_secs(5));
            };
            // Another app changes or deletes the file, and the watcher tells about it.
            let feed = |s: &mut super::App, text: Option<&str>| {
                let file = root.join("Draft.md");
                if let Ok(mut b) = s.watcher.as_ref().unwrap().inbox.lock() {
                    match text {
                        Some(t) => {
                            std::fs::write(file, t).unwrap();
                            b.changed.push(("Draft.md".into(), t.into()));
                        }
                        None => {
                            std::fs::remove_file(file).unwrap();
                            b.removed.push("Draft.md".into());
                        }
                    }
                }
                s.apply_outside_changes();
                assert_eq!(s.files().get("Draft.md").map(String::as_str), text);
            };
            save(s, "my own words");
            feed(s, Some("changed in another app"));
            feed(s, Some("my own words"));
            assert_eq!(s.active_text(), "my own words", "the editor shows what the file has");

            save(s, "more words");
            feed(s, None);
            feed(s, Some("more words"));
        });
        let _ = std::fs::remove_dir_all(&dir);
    }
}
