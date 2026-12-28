//! The welcome screen: the folders that were open before, and two buttons for another one.

use rune::{El, ScrollSpec, col, el, icon, row, text, text_input};

use super::scroll_bar::scroll_area;
use super::widgets::{CLOSE, MARK, MARK_ON_INK, field_box, icon_button, label, primary_button, quiet_button};
use super::{BAR_H, V, baseline_shift};
use crate::app::App;
use crate::store::tilde;
use crate::theme::sans;

/// The size of the mark. The letters of the name are as high as the mark.
const MARK_SIZE: f32 = 32.0;

pub fn welcome(v: V) -> El {
    let p = v.p;
    let s = v.s;
    let brand = col()
        .key("brand")
        .gap(8.0)
        .child(
            row()
                .key("lockup")
                .gap(MARK_SIZE * 0.28)
                .center_y()
                .label("Quire")
                // The mark stands in from the edge of its box by 16 of 100. The left edge of its
                // front sheet lines up with the text under it.
                .child(icon(if p.dark { &MARK_ON_INK } else { &MARK }, MARK_SIZE).ml(-MARK_SIZE * 0.16).a11y_hidden())
                .child(label("quire", sans(35.0, 600.0).lh(MARK_SIZE).tracking(-0.045 * 35.0), p.ink).a11y_hidden()),
        )
        .child(label("A plain editor for folders of Markdown files.", sans(13.0, 400.0), p.mute));

    let (name_style, small) = (sans(13.0, 500.0), sans(12.0, 400.0));
    let shift = baseline_shift(name_style, small);
    let mut recent = col().key("recent");
    for (i, r) in s.persist.vaults.iter().enumerate() {
        let n = s.counts.get(&r.path).copied().unwrap_or(0);
        let (path, forget) = (r.path.clone(), r.path.clone());
        recent = recent.child(
            row()
                .key(format!("recent-{i}"))
                .h(36.0)
                .gap(12.0)
                .center_y()
                .px(10.0)
                .mx(-10.0)
                .radius(6.0)
                .hover(p.hover)
                .press(p.act)
                .hover_group()
                .role("button")
                .label(r.name.clone())
                .on_press_tx(move |s: &mut App, tx| s.open_vault(path.clone(), tx))
                .child(label(r.name.clone(), name_style, p.ink))
                .child(text(tilde(&r.path)).font(small).color(p.mute).group_color(p.hint).truncate().grow(1.0).shrink().min_w(0.0).mt(shift))
                .child(label(format!("{n} {}", if n == 1 { "note" } else { "notes" }), small, p.mute).mt(shift).group_opacity(1.0, 0.0))
                // The cross takes the place of the count under the pointer.
                .child(
                    icon_button(p, "forget", &CLOSE, 9.0, "Remove from this list")
                        .pin(None, Some(4.0), Some(1.0), None)
                        .group_opacity(0.0, 1.0)
                        .on_press(move |s: &mut App| s.forget_vault(&forget)),
                ),
        );
    }

    let mut inner = col().key("welcome-inner").w_full().max_w(420.0).gap(28.0).child(brand);
    if !s.persist.vaults.is_empty() {
        inner = inner.child(recent);
    }
    let content = col().key("welcome-content").w_full().min_h((v.vh - BAR_H).max(0.0)).pt(24.0).px(24.0).pb(24.0 + BAR_H).center().child(inner.child(actions(v)));
    col()
        .key("welcome")
        .grow(1.0)
        .min_h(0.0)
        .w_full()
        .child(el().key("welcome-bar").h(BAR_H).w_full().window_drag())
        .child(scroll_area(v, "welcome-scroll", col().scroll(ScrollSpec { stick_bottom: false }).child(content)))
}

/// The two ways to another folder. A new one gets its name in place of the buttons.
fn actions(v: V) -> El {
    let p = v.p;
    let Some(edit) = &v.s.creating else {
        return row()
            .key("actions")
            .gap(8.0)
            .child(primary_button(p, "open", "Open a folder…", |s, tx| s.open_folder_dialog(tx)))
            .child(quiet_button(p, "create", "New folder…", |s, tx| {
                let mut e = rune::TextEdit::new("");
                e.focused = true;
                s.creating = Some(e);
                tx.focus("new-vault", false);
            }));
    };
    let field = field_box(p, "new-vault-box", false).px(10.0).grow(1.0).child(
        text_input(edit, sans(13.0, 400.0))
            .key("new-vault")
            .single_line()
            .grow(1.0)
            .min_w(0.0)
            .color(p.ink)
            .placeholder("Folder name", p.hint)
            .caret(p.ink, p.sel)
            .label("Folder name")
            .on_edit(|s: &mut App| s.creating.as_mut().unwrap_or(&mut s.closed_field))
            .on_submit(|s: &mut App, tx| s.create_vault(tx)),
    );
    col()
        .key("creating")
        .gap(8.0)
        .child(
            row()
                .key("create-row")
                .gap(8.0)
                .center_y()
                .child(field)
                .child(quiet_button(p, "cancel", "Cancel", |s, _| s.creating = None))
                .child(primary_button(p, "create-go", "Create", |s, tx| s.create_vault(tx))),
        )
        .child(text(tilde(&v.s.new_vault_path())).font(sans(12.0, 400.0)).color(p.mute).truncate())
}
