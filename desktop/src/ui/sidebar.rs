//! The left sidebar: the tree of the notes folder, or the search with the tags under it.

use std::collections::BTreeMap;
use std::rc::Rc;

use rune::{Color, El, GrowthSpec, ScrollSpec, Span, col, el, icon, rich, row, text, text_input};

use super::scroll_bar::scroll_area;
use super::titlebar::LEFT;
use super::widgets::{CHEVRON_DOWN, CHEVRON_RIGHT, CLOSE, PLUS, SEARCH, floating, icon_button, label, menu_item, menu_keys, menu_line, menu_motion, menu_panel};
use super::{BAR_H, ROW_H, SIDE_W, V};
use crate::app::{App, Panel, Sel};
use crate::folders::{MenuOn, row_key};
use crate::keys::k;
use crate::md::{self, Hit, SearchResult};
use crate::theme::{self, Pal, sans};

/// Where the names start in the sidebar. The folder name and the search field start there too.
const NAME_X: f32 = 38.0;
/// The centre of the arrow before the name of a folder. It is the centre of the sidebar button.
const ARROW_X: f32 = 20.0;
/// How far each level of the tree stands in.
const STEP: f32 = 16.0;
/// The space between a row's fill and the edges of the sidebar.
const EDGE: f32 = 6.0;
/// The width of the menus.
pub const MENU_W: f32 = 212.0;

pub fn sidebar(v: V) -> El {
    let s = v.s;
    let files = s.left_panel == Panel::Files;
    let body = if files { files_panel(v) } else { search_panel(v) };
    let mut list = scroll_area(v, "side-scroll", col().scroll(ScrollSpec { stick_bottom: false }).scroll_edge_fade(20.0).scroll_margin(20.0).child(col().key("side-list").w_full().pt(14.0).pb(14.0).child(body)));
    if files {
        // The space under the rows belongs to the folder root.
        list = list.on_secondary_press(|s: &mut App, at, _| s.open_tree_menu(MenuOn::Root, at.x, at.y));
    }
    // A press on a bar around the note leaves the keys in the note. A press on a text field takes
    // them.
    col().key("sidebar").preserve_focus_on_press(true).w(SIDE_W).h_full().min_h(0.0).child(list)
}

/// The row over the tree: the folder name, which opens the folder menu, and the search button.
/// During a search it is the search field, and the button closes it.
pub fn head(v: V) -> El {
    let p = v.p;
    let s = v.s;
    let r = row().key("vault-head").grow(1.0).min_w(0.0).h(BAR_H).pl(NAME_X - 34.0).pr(8.0).gap(4.0).center_y();
    if s.left_panel == Panel::Search {
        return r
            .child(
                text_input(&s.query, sans(13.0, 400.0))
                    .key("search")
                    .single_line()
                    .grow(1.0)
                    .min_w(0.0)
                    .color(p.ink)
                    .placeholder("Search notes", p.mute)
                    .caret(p.ink, p.sel)
                    .label("Search notes")
                    .on_edit(|s: &mut App| &mut s.query)
                    // The field would give up the keys with Escape.
                    .on_input_key(|s: &mut App, ev: &rune::KeyEvent, tx| {
                        let escape = ev.key == rune::Key::Escape;
                        if escape {
                            s.escape(tx);
                        }
                        escape
                    }),
            )
            .child(icon_button(p, "search-close", &CLOSE, 9.0, "Close search").help_keys(["Esc"]).on_press_tx(|s: &mut App, tx| s.close_search(tx)));
    }
    let name = s.vault.as_ref().map_or(String::new(), |v| v.name.clone());
    let path = s.vault.as_ref().map_or(String::new(), |x| crate::store::tilde(&x.path));
    r.child(
        row()
            .key("vault-button")
            .h(ROW_H)
            .shrink()
            .min_w(0.0)
            .gap(5.0)
            .center_y()
            .hover_group()
            .role("button")
            .label(name.clone())
            .help(path)
            .on_press(|s: &mut App| s.vault_menu = !s.vault_menu)
            .child(text(name).font(sans(13.0, 600.0)).color(p.ink).truncate().shrink().min_w(0.0))
            .child(icon(&CHEVRON_DOWN, 10.0).color(p.mute).group_color(p.ink)),
    )
    .child(el().grow(1.0))
    .child(icon_button(p, "panel-search", &SEARCH, 15.0, "Search").help_keys([k(&["Mod", "Shift", "F"])]).on_press_tx(|s: &mut App, tx| s.open_search(tx)))
}

/// The menu under the folder name. It belongs at the end of the window's view: everything after
/// an open menu counts as a part of it, so a press there would not close it.
pub fn vault_menu(v: V) -> El {
    let p = v.p;
    let item = |key: &str, t: &str, run: fn(&mut App, &mut rune::Tx)| {
        menu_item(p, key, t, p.ink).on_press_tx(move |s: &mut App, tx| {
            s.vault_menu = false;
            run(s, tx);
        })
    };
    let panel = menu_panel(p, "vault-menu", MENU_W)
        // The words of the menu stand under the folder name.
        .absolute(LEFT - EDGE + NAME_X - 15.0, BAR_H - 4.0)
        .modal(true, |s: &mut App| s.vault_menu = false)
        .child(item("menu-folder", "New folder", |s, tx| s.start_new_folder("", tx)))
        .child(item("menu-switch", "Switch folder…", |s, tx| s.go_welcome(tx)))
        .child(menu_line(p, "line"))
        .child(menu_keys(p, item("menu-settings", "Settings", |s, _| s.open_settings()), &["Mod", ","]));
    el().key("vault-menu-layer").pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0)).paint_order(31).child(panel)
}

struct Node {
    folders: BTreeMap<String, Node>,
    files: Vec<String>,
    path: String,
}

impl Node {
    fn new(path: String) -> Node {
        Node { folders: BTreeMap::new(), files: Vec::new(), path }
    }
    fn add(&mut self, path: &str) -> &mut Node {
        let mut n = self;
        for part in path.split('/') {
            let child = if n.path.is_empty() { part.to_string() } else { format!("{}/{part}", n.path) };
            n = n.folders.entry(part.to_string()).or_insert_with(|| Node::new(child));
        }
        n
    }
}

fn files_panel(v: V) -> El {
    let p = v.p;
    let s = v.s;
    let Some(vault) = &s.vault else { return col() };
    let mut root = Node::new(String::new());
    for f in &vault.folders {
        root.add(f);
    }
    let pinned = s.pinned_notes();
    for f in vault.files.keys().filter(|f| !pinned.contains(f)) {
        let d = md::dir(f);
        let n = if d.is_empty() { &mut root } else { root.add(d) };
        n.files.push(f.clone());
    }
    let mut rows = Vec::new();
    if !pinned.is_empty() {
        rows.push(pins_group(v, &pinned));
    }
    walk(v, &root, 0, &mut rows);
    let root_target = s.dragging.as_ref().is_some_and(|d| d.active && d.target.as_deref() == Some(""));
    let mut c = col().key("tree").w_full().role("tree");
    if root_target {
        c = c.fill(p.soft.alpha(0.5)).radius(6.0);
    }
    if vault.files.is_empty() && s.new_folder.is_none() {
        c = c.child(quiet(p, "No notes yet"));
    }
    c.children(rows)
}

/// A line of muted text where the names of the sidebar start.
fn quiet(p: &Pal, t: &str) -> El {
    row().min_h(ROW_H).pl(NAME_X).pr(EDGE + 8.0).center_y().child(text(t).font(sans(13.0, 400.0).lh(18.0)).color(p.mute).wrap())
}

fn walk(v: V, n: &Node, depth: usize, rows: &mut Vec<El>) {
    let s = v.s;
    if let Some(nf) = &s.new_folder {
        if nf.parent == n.path {
            rows.push(new_folder_row(v, depth, &nf.edit));
        }
    }
    let mut names: Vec<&String> = n.folders.keys().collect();
    names.sort_by_cached_key(|n| crate::order::key(n));
    for name in names {
        let f = &n.folders[name];
        let open = s.expanded.contains(&f.path);
        let (path, menu_path, add_path) = (f.path.clone(), f.path.clone(), f.path.clone());
        let add = row()
            .key("add")
            .size(20.0, 20.0)
            .center()
            .radius(6.0)
            .hover(v.p.hover)
            .press(v.p.act)
            .role("button")
            .label("New note in this folder")
            .help("New note here")
            .group_opacity(0.0, 1.0)
            .on_press_tx(move |s: &mut App, tx| s.new_note_in(Some(&add_path), None, tx))
            .child(icon(&PLUS, 10.0).color(v.p.mute));
        rows.push(
            tree_row(v, &row_key("dir", &f.path), name, depth, Some(open), false)
                .on_press(move |s: &mut App| s.toggle_folder(&path))
                .on_secondary_press(move |s: &mut App, at, _| s.open_tree_menu(MenuOn::Folder(menu_path.clone()), at.x, at.y))
                .child(add),
        );
        if open {
            walk(v, f, depth + 1, rows);
        }
    }
    let mut files: Vec<&String> = n.files.iter().collect();
    files.sort_by_cached_key(|f| crate::order::key(md::base(f)));
    for f in files {
        rows.push(note_row(v, f, depth));
    }
}

/// A note's row: a press opens it, a drag moves it, and a right-click opens its menu.
fn note_row(v: V, f: &str, depth: usize) -> El {
    let on = v.s.active.as_deref() == Some(f);
    let (path, drag_path, menu_path) = (f.to_string(), f.to_string(), f.to_string());
    tree_row(v, &row_key("file", f), md::base(f), depth, None, on)
        .on_press_tx(move |s: &mut App, tx| s.open_file(&path, None, tx))
        .on_drag(move |s: &mut App, d: &mut rune::Drag, tx| s.drag_note(&drag_path, d, tx))
        .on_secondary_press(move |s: &mut App, at, _| s.open_tree_menu(MenuOn::Note(menu_path.clone()), at.x, at.y))
}

/// The Pinned group at the top of the tree. A note dropped on the group gets a pin. The folder
/// of a pinned note shows only when another pinned note has the same name.
fn pins_group(v: V, pinned: &[String]) -> El {
    let p = v.p;
    let s = v.s;
    let open = s.pins_open;
    let target = s.dragging.as_ref().is_some_and(|d| d.active && d.pin);
    let mut head = tree_row(v, "pins-head", "Pinned", 0, Some(open), false).on_press(|s: &mut App| s.toggle_pins_open());
    if target {
        head = head.fill(p.soft);
    }
    let mut c = col().key(crate::pins::GROUP).w_full().pb(ROW_H / 2.0).child(head);
    if open {
        for f in pinned {
            let mut r = note_row(v, f, 1);
            let dir = md::dir(f);
            if !dir.is_empty() && pinned.iter().any(|o| o != f && md::base(o) == md::base(f)) {
                let name = dir.rsplit('/').next().unwrap_or(dir);
                r = r.child(label(name.to_string(), sans(12.0, 400.0), p.mute).group_color(p.hint).shrink().min_w(0.0).truncate());
            }
            c = c.child(r);
        }
    }
    c
}

/// A row of the tree. `folder` is None for a note, and says whether a folder is open. The note
/// on screen is in the ink colour, and the rest is muted.
fn tree_row(v: V, key: &str, name: &str, depth: usize, folder: Option<bool>, on: bool) -> El {
    let p = v.p;
    let left = depth as f32 * STEP - EDGE;
    let dragging = v.s.dragging.as_ref().filter(|d| d.active);
    let dragged = dragging.is_some_and(|d| key == row_key("file", &d.path));
    let target = folder.is_some() && dragging.is_some_and(|d| d.target.as_ref().is_some_and(|t| key == row_key("dir", t)));
    let mut r = row()
        .key(key)
        .h(ROW_H)
        .mx(EDGE)
        .pl(NAME_X + left)
        .pr(if folder.is_some() { 4.0 } else { 8.0 })
        .gap(8.0)
        .center_y()
        .radius(6.0)
        .hover(p.hover)
        .press(p.act)
        .hover_group()
        .role("treeitem")
        .label(name.to_string());
    if target {
        r = r.fill(p.soft);
    }
    if dragged {
        r = r.opacity(0.5);
    }
    if let Some(open) = folder {
        let turn = if open { std::f32::consts::FRAC_PI_2 } else { 0.0 };
        let arrow = icon(&CHEVRON_RIGHT, 8.0).color(p.mute).group_color(p.ink).rotate(turn).rotate_motion(rune::Spring::new(0.12, 0.0));
        r = r.expanded(open).child(row().key("arrow").absolute(ARROW_X + left - 6.0, (ROW_H - 12.0) / 2.0).size(12.0, 12.0).center().child(arrow));
    }
    r.child(
        text(name)
            .font(sans(13.0, if on { 500.0 } else { 400.0 }))
            .color(if on { p.ink } else { p.mute })
            .group_color(p.ink)
            .truncate()
            .help_when_truncated(name)
            .grow(1.0)
            .shrink()
            .min_w(0.0),
    )
}

/// The row where a new folder gets its name.
fn new_folder_row(v: V, depth: usize, edit: &rune::TextEdit) -> El {
    let p = v.p;
    let left = depth as f32 * STEP - EDGE;
    row().key("new-folder-row").h(ROW_H).mx(EDGE).pl(NAME_X + left - 8.0).center_y().child(
        row().key("new-folder-box").grow(1.0).min_w(0.0).h(24.0).px(8.0).center_y().radius(6.0).fill(p.act).child(
            text_input(edit, sans(13.0, 400.0))
                .key("new-folder")
                .single_line()
                .w_full()
                .color(p.ink)
                .placeholder("Folder name", p.hint)
                .caret(p.ink, p.sel)
                .label("New folder name")
                .on_edit(|s: &mut App| s.new_folder.as_mut().map_or(&mut s.closed_field, |nf| &mut nf.edit))
                .on_submit(|s: &mut App, tx| {
                    s.commit_new_folder();
                    s.focus_editor(tx);
                })
                .on_input_key(|s: &mut App, ev: &rune::KeyEvent, tx| {
                    if ev.key == rune::Key::Escape {
                        s.new_folder = None;
                        s.focus_editor(tx);
                        return true;
                    }
                    false
                }),
        ),
    )
}

type Run = Box<dyn Fn(&mut App, &mut rune::Tx)>;

/// One line of a menu: its key, its words, and what it does.
struct Item(&'static str, &'static str, Run);

fn item(id: &'static str, words: &'static str, run: impl Fn(&mut App, &mut rune::Tx) + 'static) -> Item {
    Item(id, words, Box::new(run))
}

/// The lines of a menu, in groups with a line between them.
fn menu_groups(v: V, on: &MenuOn, x: f32, y: f32) -> Vec<Vec<Item>> {
    match on {
        MenuOn::Root => vec![vec![
            item("tm-new", "New note", |s, tx| s.new_note_in(Some(""), None, tx)),
            item("tm-folder", "New folder", |s, tx| s.start_new_folder("", tx)),
        ]],
        MenuOn::Folder(f) => {
            let (f1, f2, f3) = (f.clone(), f.clone(), f.clone());
            vec![
                vec![
                    item("tm-new", "New note here", move |s, tx| s.new_note_in(Some(&f1), None, tx)),
                    item("tm-folder", "New folder here", move |s, tx| s.start_new_folder(&f2, tx)),
                ],
                vec![item("tm-trash", "Delete folder", move |s, _| s.ask_delete_folder(&f3, x, y))],
            ]
        }
        MenuOn::Note(n) | MenuOn::Tab(n) | MenuOn::Bar(n) => note_groups(v, on, n),
    }
}

/// The menu of a note. The button at the end of the title bar opens it for the note on screen,
/// with the outline and the lock.
fn note_groups(v: V, on: &MenuOn, n: &str) -> Vec<Vec<Item>> {
    let s = v.s;
    let path = || n.to_string();
    let mut groups = Vec::new();
    let bar = matches!(on, MenuOn::Bar(_));
    if bar && s.outline_fits() {
        groups.push(vec![item("tm-outline", if s.persist.right_open { "Hide outline" } else { "Show outline" }, |s, _| s.toggle_right())]);
    }
    let (n1, n2, n3) = (path(), path(), path());
    let mut own = vec![
        item("tm-rename", "Rename", move |s, tx| {
            s.open_file(&n1, None, tx);
            s.start_rename(tx);
        }),
        item("tm-pin", if s.is_pinned(n) { "Unpin" } else { "Pin" }, move |s, _| s.toggle_pin(&n2)),
    ];
    if bar {
        if s.note_unlocked(n) {
            own.push(item("tm-lock", "Lock now", |s, _| s.relock()));
            own.push(item("tm-unlock", "Remove password", |s, tx| s.remove_password(tx)));
        } else if !s.note_locked(n) {
            own.push(item("tm-lock", "Lock with a password…", |s, tx| s.ask_lock(tx)));
        }
    }
    if matches!(on, MenuOn::Tab(_)) {
        own.push(item("tm-close", "Close", move |s, tx| s.press_close_tab(&n3, tx)));
    } else if !bar {
        own.push(item("tm-new", "New note here", move |s, tx| s.new_note_in(Some(md::dir(&n3)), None, tx)));
        if !md::dir(n).is_empty() {
            let n4 = path();
            own.push(item("tm-root", "Move to folder root", move |s, tx| s.move_note(&n4, "", tx)));
        }
    }
    groups.push(own);
    let n5 = path();
    groups.push(vec![item("tm-trash", "Delete note", move |s, _| s.delete_path(&n5))]);
    groups
}

/// The menu of a note, a folder or the empty space, at the pointer or under its button.
pub fn tree_menu(v: V) -> El {
    let p = v.p;
    let Some(m) = &v.s.tree_menu else { return el() };
    if let (MenuOn::Folder(f), true) = (&m.on, m.confirm) {
        return confirm_delete_folder(v, f, m.x, m.y);
    }
    let groups = menu_groups(v, &m.on, m.x, m.y);
    let h = 10.0 + 30.0 * groups.iter().map(Vec::len).sum::<usize>() as f32 + 9.0 * (groups.len() - 1) as f32;
    let x = m.x.min(v.vw - MENU_W - 6.0).max(6.0);
    let y = m.y.min(v.vh - h - 6.0).max(6.0);
    let mut panel = menu_panel(p, "tree-menu", MENU_W).absolute(x, y).modal(true, |s: &mut App| s.tree_menu = None);
    for (g, items) in groups.into_iter().enumerate() {
        if g > 0 {
            panel = panel.child(menu_line(p, &format!("line-{g}")));
        }
        for Item(id, words, run) in items {
            // What deletes is in the error colour, and the last line.
            let color = if id == "tm-trash" { p.err } else { p.ink };
            panel = panel.child(menu_item(p, id, words, color).on_press_tx(move |s: &mut App, tx| {
                s.tree_menu = None;
                run(s, tx);
                s.start_at_top(tx);
            }));
        }
    }
    el().key("tree-menu-layer").pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0)).paint_order(55).child(panel)
}

/// The tree menu's second step for a folder with notes: what moves to the trash, and two buttons.
fn confirm_delete_folder(v: V, folder: &str, mx: f32, my: f32) -> El {
    let p = v.p;
    let n = v.s.notes_in(folder).len();
    let name = folder.rsplit('/').next().unwrap_or(folder);
    let msg = format!("Move {name} and its {n} {} to the trash?", if n == 1 { "note" } else { "notes" });
    let w = 260.0;
    // A long folder name takes more lines, about 30 letters each. The box must end inside the
    // window, so that both buttons stay in reach.
    let lines = (msg.chars().count() as f32 / 30.0).ceil().max(2.0);
    let h = 66.0 + 19.0 * lines;
    let x = mx.min(v.vw - w - 6.0).max(6.0);
    let y = my.min(v.vh - h - 6.0).max(6.0);
    let f = folder.to_string();
    let button = |key: &str, t: &str, color: Color| {
        row().key(key).h(30.0).px(12.0).center_y().radius(6.0).hover(p.hover).press(p.act).role("button").label(t).child(label(t, sans(13.0, 500.0), color))
    };
    let panel = floating(p, col(), theme::menu_shadows(p))
        .key("tree-menu")
        .absolute(x, y)
        .w(w)
        .padding(12.0)
        .gap(10.0)
        .radius(10.0)
        .transition(menu_motion())
        .role("alertdialog")
        .label(msg.clone())
        .modal(true, |s: &mut App| s.tree_menu = None)
        .child(label(msg, sans(13.0, 400.0).lh(19.0), p.ink).wrap())
        .child(
            row()
                .gap(4.0)
                .child(el().grow(1.0))
                .child(button("tm-cancel", "Cancel", p.ink).on_press(|s: &mut App| s.tree_menu = None))
                .child(button("tm-delete", "Delete", p.err).on_press_tx(move |s: &mut App, tx| {
                    s.tree_menu = None;
                    s.delete_folder(&f);
                    s.start_at_top(tx);
                })),
        );
    el().key("tree-menu-layer").pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0)).paint_order(55).child(panel)
}

/// The note under the pointer while it is dragged to a folder.
pub fn drag_ghost(v: V) -> El {
    let p = v.p;
    let Some(d) = v.s.dragging.as_ref().filter(|d| d.active) else { return el() };
    let hint = match &d.target {
        _ if d.pin => "to Pinned".to_string(),
        Some(t) if t.is_empty() => "to the folder root".to_string(),
        Some(t) => format!("to {t}/"),
        None => String::new(),
    };
    let mut r = floating(p, row(), theme::bar_shadows(p))
        .key("drag-ghost")
        .absolute(d.x + 14.0, d.y + 10.0)
        .gap(8.0)
        .px(10.0)
        .h(28.0)
        .center_y()
        .radius(7.0)
        .paint_order(70)
        .inert()
        .child(label(md::base(&d.path), sans(13.0, 500.0), p.ink));
    if !hint.is_empty() {
        r = r.child(label(hint, sans(12.0, 400.0), p.hint));
    }
    r
}

/// The notes that hold the words in the field. Under an empty field it is the list of tags.
fn search_panel(v: V) -> El {
    let p = v.p;
    let s = v.s;
    if s.query.text.trim().is_empty() {
        return tags(v);
    }
    let results = search_results(s);
    let total: usize = results.iter().map(|r| r.count).sum();
    let summary = if results.is_empty() {
        "No matches".to_string()
    } else {
        format!("{total} {} in {} {}", if total == 1 { "match" } else { "matches" }, results.len(), if results.len() == 1 { "note" } else { "notes" })
    };
    // Only the results near the screen are built, because a common word is in most notes.
    let list = col().key("results").w_full().growth(GrowthSpec::default()).instant_changes().virtual_rows(
        results.len(),
        150.0,
        |_: &App, i| format!("res-{i}").into(),
        move |s: &App, i| search_results(s).get(i).map_or_else(el, |r| search_result(s, p, r)),
    );
    col().key("search-panel").w_full().child(quiet(p, &summary)).child(list)
}

fn search_results(s: &App) -> Rc<Vec<SearchResult>> {
    s.vault.as_ref().map(|v| v.files.search(s.query.text.trim())).unwrap_or_default()
}

/// How many matches of a note show their words.
const EXCERPTS: usize = 3;

fn search_result(s: &App, p: &'static Pal, r: &SearchResult) -> El {
    #[cfg(test)]
    crate::speed_tests::ran("search_result");
    let note = s.files().get(&r.path).map_or("", String::as_str);
    let sel = |h: &Hit| Sel { start: h.pos, end: h.pos + h.len, line: Some(h.line), force_source: true };
    let first = r.hits.first().map(sel);
    let path = r.path.clone();
    let line = |key: String| row().key(key).mx(EDGE).pl(NAME_X - EDGE).pr(8.0).radius(6.0).hover(p.hover).press(p.act).hover_group().role("button");
    let small = sans(12.0, 400.0);
    let mut block = col().pt(6.0).pb(8.0).child(
        line("res-head".into())
            .h(ROW_H)
            .gap(8.0)
            .center_y()
            .label(md::base(&r.path).to_string())
            .on_press_tx(move |s: &mut App, tx| s.open_file(&path, first, tx))
            .child(text(md::base(&r.path)).font(sans(13.0, 500.0)).color(p.ink).truncate().help_when_truncated(md::base(&r.path)).grow(1.0).shrink().min_w(0.0))
            .child(label(if r.count > 1 { r.count.to_string() } else { String::new() }, small, p.mute).group_color(p.hint)),
    );
    for (hi, h) in r.hits.iter().take(EXCERPTS).enumerate() {
        let ln = note[h.pos - h.col..].split('\n').next().unwrap_or("");
        let (pre, hit, post) = excerpt(ln, h.col, h.col + h.len);
        let words = format!("{pre}{hit}{post}");
        let spans = vec![Span { bg: Some(p.soft), color: Some(p.ink), bg_pad: 1.0, ..Span::new(pre.len(), pre.len() + hit.len()) }];
        let path = r.path.clone();
        let sel = sel(h);
        block = block.child(
            line(format!("hit-{hi}"))
                .py(4.0)
                .on_press_tx(move |s: &mut App, tx| s.open_file(&path, Some(sel), tx))
                .child(rich(words, spans).font(sans(12.5, 400.0).lh(18.0)).span_radius(3.0).color(p.mute).group_color(p.hint).wrap().wrap_anywhere().w_full()),
        );
    }
    if r.count > EXCERPTS {
        block = block.child(label(format!("{} more", r.count - EXCERPTS), small, p.mute).py(4.0).pl(NAME_X));
    }
    block
}

/// The words around the match at `a..b` of a line: about 28 bytes before it and 90 after it. A
/// cut falls between two words, and "…" stands for the text that is left out.
fn excerpt(ln: &str, a: usize, b: usize) -> (String, &str, String) {
    let a = floor_char(ln, a.min(ln.len()));
    let b = floor_char(ln, b.clamp(a, ln.len()));
    let mut from = floor_char(ln, a.saturating_sub(28));
    if from > 0 {
        from += ln[from..a].find(char::is_whitespace).unwrap_or(0);
    }
    let mut to = floor_char(ln, (b + 90).min(ln.len()));
    if to < ln.len() {
        to = b + ln[b..to].rfind(char::is_whitespace).unwrap_or(to - b);
    }
    let pre = format!("{}{}", if from > 0 { "…" } else { "" }, ln[from..a].trim_start());
    let post = if to < ln.len() { format!("{}…", ln[b..to].trim_end()) } else { ln[b..].to_string() };
    (pre, &ln[a..b], post)
}

fn floor_char(s: &str, mut i: usize) -> usize {
    while i > 0 && !s.is_char_boundary(i) {
        i -= 1;
    }
    i
}

/// The tags of the folder. A press searches for the tag.
fn tags(v: V) -> El {
    let p = v.p;
    let tags = v.s.vault.as_ref().map(|x| x.files.tags()).unwrap_or_default();
    let mut c = col().key("tags").w_full();
    if tags.is_empty() {
        return c.child(quiet(p, "Search the notes of this folder. A #tag in a note shows here."));
    }
    for (tag, n) in tags.iter() {
        let t = tag.clone();
        c = c.child(
            row()
                .key(format!("tag-{tag}"))
                .h(ROW_H)
                .mx(EDGE)
                .pl(NAME_X - EDGE)
                .pr(8.0)
                .gap(8.0)
                .center_y()
                .radius(6.0)
                .hover(p.hover)
                .press(p.act)
                .hover_group()
                .role("button")
                .label(format!("#{tag}"))
                .on_press(move |s: &mut App| s.search_tag(&t))
                .child(text(format!("#{tag}")).font(sans(13.0, 400.0)).color(p.mute).group_color(p.ink).truncate().help_when_truncated(format!("#{tag}")).grow(1.0).shrink().min_w(0.0))
                .child(label(n.to_string(), sans(12.0, 400.0), p.mute).group_color(p.hint)),
        );
    }
    c
}

#[cfg(test)]
mod tests {
    use super::excerpt;

    #[test]
    fn an_excerpt_is_cut_between_words() {
        let ln = "The text editor I used in 2004 opened before I could lift my finger off the trackpad. The one I use now shows a splash screen, and I pay for every one of them.";
        let a = ln.find("trackpad").unwrap();
        let (pre, hit, post) = excerpt(ln, a, a + 8);
        assert_eq!((pre.as_str(), hit), ("…lift my finger off the ", "trackpad"));
        assert_eq!(post, ". The one I use now shows a splash screen, and I pay for every one of them.");
        let (pre, hit, post) = excerpt(ln, 4, 8);
        assert_eq!((pre.as_str(), hit), ("The ", "text"));
        assert_eq!(post, " editor I used in 2004 opened before I could lift my finger off the trackpad. The one I…");
    }

    #[test]
    fn an_excerpt_never_cuts_a_character() {
        let ln = "ææææææææææææææææææææ blåbær øøøøøøøøøøøøøøøøøøøøøøøøøøøøøøøøøøøøøøøøøøøøøøøøøøøøøøøøøøøø";
        let a = ln.find("blåbær").unwrap();
        let (_, hit, post) = excerpt(ln, a, a + "blåbær".len());
        assert_eq!(hit, "blåbær");
        assert!(post.ends_with('…'));
        // Offsets inside a character, or past the end, move back to a whole character.
        for i in 0..ln.len() + 4 {
            for n in 0..6 {
                excerpt(ln, i, i + n);
            }
        }
    }
}
