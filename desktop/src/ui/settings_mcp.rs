//! Settings: MCP. `quire mcp --folder <path>` is the stdio server an AI app starts; the HTTP
//! transport runs inside this window while it is open.

use rune::{El, col, el, row, text};

use super::V;
use super::settings::{block, line, line_seg, line_wide, page};
use super::settings_sync::{reveal_button, text_box};
use super::widgets::{check_line, field_box, label, quiet_button, seg, segmented, switch};
use crate::app::App;
use crate::store::{MCP_TOOLS, new_token};
use crate::theme::{mono, sans};

pub fn config_json(v: V) -> String {
    let s = v.s;
    let m = &s.settings().mcp;
    let path = s.vault.as_ref().map_or_else(String::new, |x| x.path.to_string_lossy().into_owned());
    let exe = crate::update::current_exe().map_or_else(|_| "quire".to_string(), |p| p.to_string_lossy().into_owned());
    let server = if m.transport == "http" {
        // Claude Code refuses an address without a type.
        serde_json::json!({ "type": "http", "url": url(v), "headers": { "Authorization": format!("Bearer {}", m.token) } })
    } else {
        serde_json::json!({ "command": exe, "args": ["mcp", "--folder", path] })
    };
    serde_json::to_string_pretty(&serde_json::json!({ "mcpServers": { "quire": server } })).unwrap_or_default()
}

fn url(v: V) -> String {
    format!("http://127.0.0.1:{}/mcp", v.s.settings().mcp.port)
}

pub fn mcp(v: V) -> El {
    let p = v.p;
    let s = v.s;
    let m = &s.settings().mcp;
    let on = line(
        v,
        "mcp-on",
        "MCP server",
        Some("AI apps, such as Claude Desktop or Cursor, can then work with the notes in this folder."),
        switch(p, "mcp-switch", m.enabled, "MCP server", |s, _| {
            let e = s.settings().mcp.enabled;
            s.settings_mut().mcp.enabled = !e;
        }),
    );
    if !m.enabled {
        return page("mcp-set", vec![vec![on]]);
    }
    let http = m.transport == "http";
    let tr = |id: &'static str, l: &str| seg(l, m.transport == id, move |s, _| s.settings_mut().mcp.transport = id.into());
    let mut start = vec![
        on,
        line_seg(
            v,
            "transport",
            "Transport",
            Some("With stdio, the app starts Quire's helper itself. With HTTP, this window answers while it is open."),
            segmented(p, "tr-seg", vec![tr("stdio", "stdio"), tr("http", "HTTP")]),
        ),
    ];
    if http {
        let port = text_box(v, "mcp-port", "Port", m.port.clone(), "", false, false, |s, t| {
            let digits: String = t.chars().filter(|c| c.is_ascii_digit()).take(5).collect();
            s.settings_mut().mcp.port = digits;
        });
        start.push(line(v, "port", "Port", Some(&url(v)), el().w(84.0).child(port)));
        start.push(line_wide(v, "token", "Access token", None, token(v)));
    }

    let access = |id: &'static str, l: &str| seg(l, (if m.access == "write" { "write" } else { "read" }) == id, move |s, _| s.settings_mut().mcp.access = id.into());
    let write = m.access == "write";
    let mut may = vec![
        line_seg(v, "access", "Access", None, segmented(p, "access-seg", vec![access("read", "Read only"), access("write", "Read & write")])),
        block(v, "tools-block", "Tools", None, tools(v, write)),
    ];
    if write {
        may.push(line(
            v,
            "confirm",
            "Ask before changes",
            Some("Quire has no prompt for this yet. While this is on, tools that write give an error."),
            switch(p, "confirm-switch", m.confirm, "Ask before changes", |s, _| {
                let e = s.settings().mcp.confirm;
                s.settings_mut().mcp.confirm = !e;
            }),
        ));
    }
    page("mcp-set", vec![start, vec![client(v)], may, vec![block(v, "visible", "Folders that apps see", Some("A hidden folder hides the folders in it too."), folders(v))]])
}

/// What to paste into the AI app, and whether the server is ready for it.
fn client(v: V) -> El {
    let p = v.p;
    let s = v.s;
    let m = &s.settings().mcp;
    let n = MCP_TOOLS.iter().filter(|t| m.allows(t.0)).count();
    let (state, color) = match s.mcp_http_error.as_ref().filter(|_| m.transport == "http") {
        Some(e) => (e.clone(), p.err),
        None => (format!("The server is ready with {n} {}.", if n == 1 { "tool" } else { "tools" }), p.mute),
    };
    let cfg = config_json(v);
    let copy = cfg.clone();
    let head = line(
        v,
        "client",
        "Client configuration",
        Some("Paste this into the MCP settings of the AI app."),
        quiet_button(p, "copy", if s.mcp_copied { "Copied" } else { "Copy" }, move |s, tx| {
            tx.copy(copy.clone());
            s.mcp_copied = true;
            tx.wake_after(std::time::Duration::from_millis(1600));
            s.mcp_copied_at = Some(std::time::Instant::now());
        }),
    );
    col()
        .key("client-block")
        .w_full()
        .child(head)
        .child(el().key("cfg").w_full().mt(4.0).radius(6.0).fill(p.code).scroll_x().child(text(cfg).font(mono(11.5, 400.0).lh(18.0)).color(p.ink2).py(10.0).px(14.0)))
        .child(text(state).key("mcp-status").font(sans(12.0, 400.0).lh(17.0)).color(color).wrap().mt(8.0))
}

/// The tools that an app may call. A tool that writes needs the access for it.
fn tools(v: V, write: bool) -> El {
    let p = v.p;
    let m = &v.s.settings().mcp;
    let mut c = col().key("tools").w_full();
    for (id, words, _) in MCP_TOOLS.into_iter().filter(|t| write || !t.2) {
        let on = m.tools.get(id).copied().unwrap_or(false);
        let mut line = check_line(p, format!("tool-{id}"), words, on).on_press(move |s: &mut App| {
            let cur = s.settings().mcp.tools.get(id).copied().unwrap_or(false);
            s.settings_mut().mcp.tools.insert(id.into(), !cur);
        });
        line = line.child(el().grow(1.0)).child(label(id, sans(12.0, 400.0), p.mute).group_color(p.hint));
        c = c.child(line);
    }
    c
}

/// The folders with a tick for each one that apps see.
fn folders(v: V) -> El {
    let p = v.p;
    let s = v.s;
    let hidden = &s.settings().mcp.hidden;
    let mut c = col().key("mcp-folders").w_full();
    let mut list = vec![(String::new(), "Notes in the folder root".to_string())];
    list.extend(s.folder_list().into_iter().map(|f| (f.clone(), f)));
    for (i, (val, words)) in list.into_iter().enumerate() {
        let on = !hidden.iter().any(|h| crate::mcp::hides(h, &val));
        c = c.child(check_line(p, format!("mf-{i}"), &words, on).on_press(move |s: &mut App| {
            let h = &mut s.settings_mut().mcp.hidden;
            if let Some(k) = h.iter().position(|x| *x == val) {
                h.remove(k);
            } else if on {
                h.push(val.clone());
            }
        }));
    }
    c
}

/// The access token, and the button that makes a new one.
fn token(v: V) -> El {
    let p = v.p;
    let s = v.s;
    let token = &s.settings().mcp.token;
    let revealed = s.reveal.contains("mcp-token");
    let shown = if revealed { token.clone() } else { "•".repeat(token.chars().count()) };
    let field = field_box(p, "token-box", false)
        .child(text(shown).font(sans(13.0, 400.0)).color(p.ink).selectable(revealed).truncate().grow(1.0).shrink().min_w(0.0).pl(10.0))
        .child(reveal_button(v, "mcp-token"));
    row().key("token-row").gap(8.0).center_y().child(el().w(190.0).child(field)).child(quiet_button(p, "regen", "New token", |s, _| s.settings_mut().mcp.token = new_token()))
}
