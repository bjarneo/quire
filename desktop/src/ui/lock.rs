//! Locked notes on screen: the panel that asks for the password, and the dialog that sets one.

use rune::{El, TextEdit, Tx, col, el, row, text, text_input};

use super::V;
use super::widgets::{dialog_motion, field_box, floating, label, primary_button, quiet_button};
use crate::app::App;
use crate::theme::{self, sans};

/// A password field kept in `App::fields`. Enter runs `submit`.
fn password(v: V, key: &'static str, ph: &'static str, bad: bool, submit: fn(&mut App, &mut Tx)) -> El {
    let p = v.p;
    let edit = v.s.fields.get(key).cloned().unwrap_or_else(|| TextEdit::new("")).secure();
    field_box(p, format!("box-{key}"), bad).child(
        text_input(&edit, sans(13.0, 400.0))
            .key(key)
            .single_line()
            .grow(1.0)
            .min_w(0.0)
            .px(10.0)
            .color(p.ink)
            .placeholder(ph, p.hint)
            .caret(p.ink, p.sel)
            .label(ph)
            .on_edit(move |s: &mut App| s.field(key, String::new))
            .on_submit(submit),
    )
}

/// What is wrong with a password, under its field.
fn wrong(v: V, words: String) -> El {
    text(words).font(sans(12.0, 400.0).lh(17.0)).color(v.p.err).wrap()
}

/// In place of a locked note's text: the password field and the Unlock button.
pub fn panel(v: V) -> El {
    let p = v.p;
    let err = v.s.unlock_error.clone();
    let mut c = col()
        .key("lock-panel")
        .w_full()
        .max_w(320.0)
        .gap(12.0)
        .child(label("This note is locked.", sans(13.0, 500.0), p.ink))
        .child(
            row()
                .w_full()
                .gap(8.0)
                .center_y()
                .child(el().grow(1.0).min_w(0.0).child(password(v, "unlock-pass", "Password", err.is_some(), |s, tx| s.unlock(tx))))
                .child(primary_button(p, "unlock", "Unlock", |s, tx| s.unlock(tx))),
        );
    if let Some(e) = err {
        c = c.child(wrong(v, e));
    }
    // The column of the note is wider than the panel. The panel sits at its left edge.
    row().key("lock-wrap").w_full().child(c)
}

/// The dialog that locks the active note with a new password.
pub fn dialog(v: V) -> El {
    let p = v.p;
    let err = v.s.lock_dialog.clone().filter(|e| !e.is_empty());
    let field = |key: &'static str, ph: &'static str| password(v, key, ph, err.is_some(), |s, tx| s.lock_note(tx));
    let mut panel = floating(p, col(), theme::settings_shadows(p))
        .key("lock-dialog")
        .w_full()
        .max_w(360.0)
        .padding(20.0)
        .gap(8.0)
        .radius(12.0)
        .transition(dialog_motion())
        .role("dialog")
        .label("Lock this note")
        .modal_tx(true, |s: &mut App, tx| s.cancel_lock(tx))
        .child(
            col()
                .gap(5.0)
                .pb(8.0)
                .child(label("Lock this note", sans(13.0, 600.0), p.ink))
                .child(text("Quire encrypts the note with this password. If you forget it, nobody can open the note.").font(sans(13.0, 400.0).lh(19.0)).color(p.hint).wrap()),
        )
        .child(field("lock-pass", "Password, at least 8 characters"))
        .child(field("lock-repeat", "The same password again"));
    if let Some(e) = err {
        panel = panel.child(wrong(v, e));
    }
    panel = panel.child(
        row()
            .w_full()
            .gap(8.0)
            .mt(10.0)
            .justify_end()
            .child(quiet_button(p, "lock-cancel", "Cancel", |s, tx| s.cancel_lock(tx)))
            .child(primary_button(p, "lock-ok", "Lock", |s, tx| s.lock_note(tx))),
    );
    col().key("lock-layer").pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0)).paint_order(60).fill(p.scrim_settings).padding(24.0).center().child(panel)
}
