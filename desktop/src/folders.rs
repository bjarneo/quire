//! Folders: new notes inside a folder, new folders, moving notes by drag, and the tree's menu.

use rune::{Drag, Phase, TextEdit, Tx};

use crate::app::{App, Sel};
use crate::md;
use crate::vault::Op;

/// A note being dragged in the file tree.
#[derive(Clone, Debug)]
pub struct DragNote {
    pub path: String,
    /// The pointer, in window points.
    pub x: f32,
    pub y: f32,
    /// Past the threshold: a drag, not a click.
    pub active: bool,
    /// The folder under the pointer (`""` is the root), if the note can go there.
    pub target: Option<String>,
    /// The pointer is over the Pinned group, and the note is not pinned yet.
    pub pin: bool,
}

/// What a menu was opened on. The menu of a note opens on its row in the tree, on its tab, and
/// from the button at the end of the title bar.
#[derive(Clone, Debug, PartialEq)]
pub enum MenuOn {
    Folder(String),
    Note(String),
    Tab(String),
    Bar(String),
    Root,
}

#[derive(Clone, Debug)]
pub struct TreeMenu {
    pub x: f32,
    pub y: f32,
    pub on: MenuOn,
    /// The menu asks before it deletes the folder it was opened on.
    pub confirm: bool,
}

/// A folder being named in the tree.
pub struct NewFolder {
    pub parent: String,
    pub edit: TextEdit,
}

/// A tree row key holds its path with `|` for `/`, since `/` separates keys in element paths.
pub fn row_key(kind: &str, path: &str) -> String {
    format!("{kind}:{}", path.replace('/', "|"))
}

/// The folder an element path points into: a folder row is that folder, a note row is its
/// note's folder, and the tree's empty space or the folder name is the root.
pub fn folder_at(path: &str) -> Option<String> {
    for seg in path.split('/').rev() {
        if let Some(p) = seg.strip_prefix("dir:") {
            return Some(p.replace('|', "/"));
        }
        if let Some(p) = seg.strip_prefix("file:") {
            return Some(md::dir(&p.replace('|', "/")).to_string());
        }
    }
    path.split('/').any(|s| matches!(s, "sidebar" | "side-scroll" | "vault-head")).then(String::new)
}

/// A folder's name at the start of a message.
pub(crate) fn place(folder: &str) -> &str {
    if folder.is_empty() { "The folder root" } else { folder }
}

/// Splits `Drafts/Ideas/Name` into a clean folder path and a clean note name.
pub(crate) fn split_path(name: &str) -> (String, String) {
    let parts: Vec<String> = name.split('/').map(md::clean_name).filter(|p| !p.is_empty() && p != "." && p != "..").collect();
    match parts.split_last() {
        Some((last, dirs)) => (dirs.join("/"), note_name(last)),
        None => (String::new(), String::new()),
    }
}

/// A clean note name from typed text, which can end in `.md`.
pub(crate) fn note_name(s: &str) -> String {
    let name = md::clean_name(s);
    match md::strip_md(&name).trim_end() {
        "" => name,
        n => n.to_string(),
    }
}

impl App {
    /// A new note in `folder` (`None`: the folder from settings). A `name` with slashes, such as
    /// `Drafts/Idea`, makes the note in that folder, creating any folders it names.
    pub fn new_note_in(&mut self, folder: Option<&str>, name: Option<&str>, tx: &mut Tx) {
        if self.vault.is_none() {
            return;
        }
        let mut base_folder = match folder {
            Some(f) => f.to_string(),
            None => {
                let f = self.settings().new_folder.clone();
                if !f.is_empty() && !self.folder_list().contains(&f) { String::new() } else { f }
            }
        };
        let (sub, bn) = match name {
            Some(n) if n.contains('/') => {
                let (d, b) = split_path(n);
                // A path from the root wins over the settings folder.
                base_folder = String::new();
                (d, b)
            }
            Some(n) => (String::new(), note_name(n)),
            None => (String::new(), String::new()),
        };
        let folder = if sub.is_empty() { base_folder } else { md::join(&base_folder, &sub) };
        let bn = if bn.is_empty() { "Untitled".to_string() } else { bn };
        let p = self.unique_path(&folder, &bn);
        if self.refuse_name(&p, "notes") {
            return;
        }
        let content = if name.is_some() { format!("# {bn}\n\n") } else { String::new() };
        self.change(&p, content.clone());
        if let Some(v) = &mut self.vault {
            v.born.insert(p.clone(), crate::app::now_ns());
            let mut d = folder.clone();
            while !d.is_empty() {
                if !v.folders.contains(&d) {
                    v.folders.push(d.clone());
                }
                d = md::dir(&d).to_string();
            }
            v.folders.sort();
        }
        self.rebuild_names_pub();
        self.screen = crate::app::Screen::Vault;
        self.settings_open = false;
        self.tree_menu = None;
        let end = content.len();
        self.open_file(&p, Some(Sel { start: end, end, line: None, force_source: false }), tx);
        if name.is_none() {
            self.mode = crate::app::Mode::Source;
            self.focus = false;
            self.start_rename(tx);
        }
    }

    /// Starts naming a new folder inside `parent` (`""` is the root).
    pub fn start_new_folder(&mut self, parent: &str, tx: &mut Tx) {
        let mut edit = TextEdit::new("");
        edit.focused = true;
        if !parent.is_empty() {
            self.expanded.insert(parent.to_string());
        }
        self.close_menus();
        self.show_sidebar(crate::app::Panel::Files);
        self.new_folder = Some(NewFolder { parent: parent.to_string(), edit });
        tx.focus("new-folder", false);
    }

    pub fn commit_new_folder(&mut self) {
        let Some(nf) = self.new_folder.take() else { return };
        let name = md::clean_name(&nf.edit.text);
        let path = md::join(&nf.parent, &name);
        if name.is_empty() || self.refuse_name(&path, "folders") {
            return;
        }
        let Some(v) = &mut self.vault else { return };
        if v.folders.contains(&path) {
            self.notice = Some(format!("A folder named {name} is already there."));
            return;
        }
        v.folders.push(path.clone());
        v.folders.sort();
        let root = v.path.clone();
        self.writer.send(Op::Mkdir { root, rel: path.clone() });
        self.expanded.insert(path);
        if !nf.parent.is_empty() {
            self.expanded.insert(nf.parent);
        }
        self.persist_later();
        self.sync_after_save();
    }

    pub(crate) fn say_name_taken(&mut self, folder: &str, name: &str) {
        self.notice = Some(format!("{} already has a note named {name}.", place(folder)));
    }

    /// True, with a notice, when a name in the path `p` would make the note or folder vanish at
    /// the next start: Quire hides the name, or the disk refuses it.
    pub(crate) fn refuse_name(&mut self, p: &str, what: &str) -> bool {
        // The longest file name that disks take, in bytes.
        const MAX: usize = 255;
        let Some(bad) = p.split('/').find(|n| crate::vault::skip(n) || n.len() > MAX) else { return false };
        self.notice = Some(if bad.len() > MAX {
            "This name is too long. Pick a shorter name.".into()
        } else if bad.starts_with('.') {
            format!("Quire hides {what} that start with a dot. Pick another name.")
        } else {
            format!("Quire hides folders named {bad}. Pick another name.")
        });
        true
    }

    /// Moves a note into `folder` (`""` is the root), keeping its tab, caret and history.
    pub fn move_note(&mut self, from: &str, folder: &str, tx: &mut Tx) {
        if md::dir(from) == folder || !self.files().contains_key(from) {
            return;
        }
        let name = from.rsplit('/').next().unwrap_or(from).to_string();
        let to = md::join(folder, &name);
        if self.files().contains_key(&to) {
            self.say_name_taken(folder, md::base(&name));
            return;
        }
        self.move_file(from, &to);
        if !folder.is_empty() {
            self.expanded.insert(folder.to_string());
        }
        let _ = tx;
    }

    /// A file row's drag: past 6 points it becomes a move, and the folder under the pointer
    /// takes the note when the button comes up.
    pub fn drag_note(&mut self, path: &str, d: &Drag, tx: &mut Tx) {
        if d.cancelled() {
            self.dragging = None;
            return;
        }
        match d.phase {
            Phase::Down => {
                self.dragging = Some(DragNote { path: path.to_string(), x: d.window_point()[0], y: d.window_point()[1], active: false, target: None, pin: false });
            }
            Phase::Move => {
                let Some(dn) = &mut self.dragging else { return };
                dn.x = d.window_point()[0];
                dn.y = d.window_point()[1];
                if !dn.active && d.dx.abs() + d.dy.abs() > 6.0 {
                    dn.active = true;
                }
                if dn.active {
                    let (x, y) = (dn.x, dn.y);
                    tx.element_at(x, y, |s: &mut App, picked, _| {
                        let pin = picked.as_ref().is_some_and(|p| crate::pins::in_group(p.path()));
                        let target = if pin { None } else { picked.and_then(|p| folder_at(p.path())) };
                        let pinned = s.dragging.as_ref().is_some_and(|dn| s.is_pinned(&dn.path));
                        if let Some(dn) = &mut s.dragging {
                            dn.pin = pin && !pinned;
                            dn.target = target.filter(|f| *f != md::dir(&dn.path));
                        }
                    });
                }
            }
            Phase::Up => {
                if let Some(dn) = self.dragging.take() {
                    if dn.active {
                        if dn.pin {
                            self.pin(&dn.path);
                        } else if let Some(t) = dn.target {
                            self.move_note(&dn.path, &t, tx);
                        }
                    }
                }
            }
        }
    }

    pub fn open_tree_menu(&mut self, on: MenuOn, x: f32, y: f32) {
        self.tree_menu = Some(TreeMenu { x, y, on, confirm: false });
        self.vault_menu = false;
        self.fmt_menu = false;
    }

    /// The notes inside `folder`, its subfolders included.
    pub fn notes_in(&self, folder: &str) -> Vec<String> {
        let pre = format!("{folder}/");
        self.files().keys().filter(|p| p.starts_with(&pre)).cloned().collect()
    }

    /// Deletes a folder from the menu: an empty folder goes at once, and a folder with notes
    /// asks first.
    pub fn ask_delete_folder(&mut self, folder: &str, x: f32, y: f32) {
        if self.notes_in(folder).is_empty() {
            self.tree_menu = None;
            self.delete_folder(folder);
        } else {
            self.tree_menu = Some(TreeMenu { x, y, on: MenuOn::Folder(folder.to_string()), confirm: true });
        }
    }

    /// Moves a folder, with every file in it, to `.trash` in the notes folder. Unsaved notes
    /// go to disk first, so the trash holds their last text.
    pub fn delete_folder(&mut self, folder: &str) {
        self.remove_folder(folder);
        self.sync_after_save();
    }

    /// `delete_folder` without the sync after it, for a delete that came from a sync.
    pub(crate) fn remove_folder(&mut self, folder: &str) {
        if folder.is_empty() {
            return;
        }
        let pre = format!("{folder}/");
        let inside = |p: &str| p == folder || p.starts_with(&pre);
        self.flush_notes();
        let Some(v) = &mut self.vault else { return };
        let root = v.path.clone();
        let gone: Vec<String> = v.files.keys().filter(|p| inside(p)).cloned().collect();
        for p in &gone {
            v.files.remove(p);
            v.born.remove(p);
        }
        v.folders.retain(|f| !inside(f));
        self.writer.send(Op::DeleteFolder { root, rel: folder.to_string() });
        for p in &gone {
            self.close_tab(p);
            self.edits.remove(p);
        }
        self.recent.retain(|p| !inside(p));
        self.pinned.retain(|p| !inside(p));
        self.unlocked.retain(|p, _| !inside(p));
        self.expanded.retain(|p| !inside(p));
        if self.new_folder.as_ref().is_some_and(|nf| inside(&nf.parent)) {
            self.new_folder = None;
        }
        if self.active.as_deref().is_some_and(inside) {
            self.active = None;
        }
        self.rebuild_names_pub();
        self.persist_later();
    }

    /// Moves a note to `.trash` in the folder, open or not.
    pub fn delete_path(&mut self, p: &str) {
        let was = self.active.clone();
        self.active = Some(p.to_string());
        self.delete_note();
        if was.as_deref() != Some(p) {
            self.active = was.filter(|a| self.files().contains_key(a));
            self.from_top = false;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn element_paths_name_their_folder() {
        assert_eq!(folder_at("root/body/sidebar/side-scroll/side-list/tree/dir:Docs|Specs/#2"), Some("Docs/Specs".into()));
        assert_eq!(folder_at("root/body/sidebar/side-scroll/side-list/tree/file:Journal|2026.md/#1"), Some("Journal".into()));
        assert_eq!(folder_at("root/body/sidebar/side-scroll/side-list"), Some(String::new()));
        assert_eq!(folder_at("root/body/sheet/doc-scroll"), None);
    }

    #[test]
    fn paths_split_into_folder_and_name() {
        assert_eq!(split_path("Drafts/Ideas/A: b"), ("Drafts/Ideas".into(), "A- b".into()));
        assert_eq!(split_path("../x"), (String::new(), "x".into()));
    }
}
