//! Shortcut labels and the window's shortcuts.

use rune::{Key, KeyEvent, Tx};

use crate::app::{App, PalMode, Screen};
use crate::format::Fmt;

pub fn is_mac() -> bool {
    cfg!(target_os = "macos")
}

/// A shortcut label as the platform writes it: `⌘⇧F` on macOS, `Ctrl+Shift+F` elsewhere.
pub fn k(keys: &[&str]) -> String {
    let mac = is_mac();
    let parts: Vec<String> = keys
        .iter()
        .map(|x| match (*x, mac) {
            ("Mod", true) => "⌘".into(),
            ("Shift", true) => "⇧".into(),
            ("Alt", true) => "⌥".into(),
            ("Mod", false) => "Ctrl".into(),
            (s, _) if s.chars().count() == 1 => s.to_uppercase(),
            (s, _) => s.into(),
        })
        .collect();
    if mac { parts.concat() } else { parts.join("+") }
}

pub fn mod_click() -> String {
    format!("{}-click", if is_mac() { "⌘" } else { "Ctrl" })
}

/// The window's shortcuts (`AppSpec::on_key`). Keys reach this when the focused control
/// does not take them.
pub fn on_key(s: &mut App, ev: &KeyEvent, tx: &mut Tx) -> bool {
    if ev.key == Key::Escape {
        return s.escape(tx);
    }
    // No shortcut has Alt.
    if !ev.mods.cmd || ev.mods.alt {
        return false;
    }
    let shift = ev.mods.shift;
    let Key::Command(c) = ev.key else { return false };
    // macOS quits from its app menu.
    if !cfg!(target_os = "macos") && !shift && c == 'q' {
        s.quit(tx);
        return true;
    }
    // The password dialog locks the note under it, so that note stays until the dialog closes.
    if s.screen != Screen::Vault || s.lock_dialog.is_some() {
        return false;
    }
    // The format shortcuts are for the note. They wait while something lies over it or another
    // field has the focus.
    let in_note = !s.note_covered() && tx.focused().is_none_or(|f| f == "editor");
    let run: fn(&mut App, &mut Tx) = match (c, shift) {
        ('b', false) if in_note => |s, tx| s.format(Fmt::Bold, tx),
        ('i', false) if in_note => |s, tx| s.format(Fmt::Italic, tx),
        ('k', false) if in_note => |s, tx| s.format(Fmt::Link, tx),
        ('i', true) if in_note => |s, tx| s.pick_image(tx),
        ('f', true) => |s, tx| s.open_search(tx),
        ('o', false) => |s, tx| s.open_palette(PalMode::Files, tx),
        ('p', false) => |s, tx| s.open_palette(PalMode::Commands, tx),
        ('e', false) => |s, tx| s.toggle_mode(tx),
        (',', false) => |s, tx| s.toggle_settings(tx),
        ('.', false) => |s, tx| s.toggle_focus(tx),
        ('\\', false) => |s, _| s.toggle_left(),
        ('n', false) => |s, tx| s.new_note(None, tx),
        _ => return false,
    };
    // A shortcut closes an open menu, as a press beside the menu does.
    s.vault_menu = false;
    s.fmt_menu = false;
    s.tree_menu = None;
    run(s, tx);
    true
}
