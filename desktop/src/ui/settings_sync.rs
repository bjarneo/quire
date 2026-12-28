//! Settings: Sync & backup. "Test connection" checks the form, then reaches the store; once it
//! passes, notes sync on save, every 5 minutes or by hand.

use std::rc::Rc;

use rune::{Align, El, TextEdit, col, el, row, text, text_input};

use super::V;
use super::settings::{block, line, line_seg, line_wide, note_text, page, stacked};
use super::select::{Choice, Pick, select};
use super::widgets::{CONTROL, field_box, label, primary_button, quiet_button, seg, segmented, switch};
use crate::app::{App, SyncStatus};
use crate::theme::{mono, sans};

pub struct Provider {
    pub id: &'static str,
    pub name: &'static str,
    pub regions: &'static [(&'static str, &'static str)],
}

pub const PROVIDERS: [Provider; 12] = [
    Provider { id: "none", name: "This computer only", regions: &[] },
    Provider { id: "s3", name: "Amazon S3", regions: &[("us-east-1", "us-east-1"), ("us-west-2", "us-west-2"), ("eu-west-1", "eu-west-1"), ("eu-central-1", "eu-central-1"), ("ap-southeast-1", "ap-southeast-1")] },
    Provider { id: "hetzner", name: "Hetzner Object Storage", regions: &[("fsn1", "fsn1 · Falkenstein"), ("nbg1", "nbg1 · Nuremberg"), ("hel1", "hel1 · Helsinki")] },
    Provider { id: "azure", name: "Azure Blob Storage", regions: &[] },
    Provider { id: "gcs", name: "Google Cloud Storage", regions: &[] },
    Provider { id: "r2", name: "Cloudflare R2", regions: &[] },
    Provider { id: "b2", name: "Backblaze B2", regions: &[("us-west-004", "us-west-004"), ("us-east-005", "us-east-005"), ("eu-central-003", "eu-central-003")] },
    Provider { id: "do", name: "DigitalOcean Spaces", regions: &[("ams3", "ams3"), ("fra1", "fra1"), ("nyc3", "nyc3"), ("sfo3", "sfo3"), ("sgp1", "sgp1")] },
    Provider { id: "wasabi", name: "Wasabi", regions: &[("us-east-1", "us-east-1"), ("eu-central-1", "eu-central-1"), ("ap-northeast-1", "ap-northeast-1")] },
    Provider { id: "scaleway", name: "Scaleway Object Storage", regions: &[("fr-par", "fr-par"), ("nl-ams", "nl-ams"), ("pl-waw", "pl-waw")] },
    Provider { id: "ovh", name: "OVHcloud Object Storage", regions: &[("gra", "gra"), ("sbg", "sbg"), ("de", "de"), ("uk", "uk"), ("waw", "waw"), ("bhs", "bhs")] },
    Provider { id: "custom", name: "Another S3 server", regions: &[] },
];

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Text,
    Secret,
    Choice,
    Area,
    Read,
}

pub struct Field {
    pub key: &'static str,
    pub label: &'static str,
    pub kind: Kind,
    pub req: bool,
    pub def: String,
    pub hint: &'static str,
    pub ph: &'static str,
    pub opts: Vec<(&'static str, &'static str)>,
    pub value: String,
}

fn f(key: &'static str, label: &'static str) -> Field {
    Field { key, label, kind: Kind::Text, req: true, def: String::new(), hint: "", ph: "", opts: Vec::new(), value: String::new() }
}

impl Field {
    fn kind(mut self, k: Kind) -> Self {
        self.kind = k;
        self
    }
    fn opt(mut self) -> Self {
        self.req = false;
        self
    }
    fn def(mut self, d: impl Into<String>) -> Self {
        self.def = d.into();
        self
    }
    fn ph(mut self, p: &'static str) -> Self {
        self.ph = p;
        self
    }
    fn hint(mut self, h: &'static str) -> Self {
        self.hint = h;
        self
    }
    fn opts(mut self, o: Vec<(&'static str, &'static str)>) -> Self {
        self.opts = o;
        self
    }
    fn value(mut self, v: String) -> Self {
        self.value = v;
        self
    }
}

pub fn provider(id: &str) -> &'static Provider {
    PROVIDERS.iter().find(|p| p.id == id).unwrap_or(&PROVIDERS[0])
}

/// The form for one provider.
pub fn spec(s: &App, pid: &str) -> Vec<Field> {
    let cfg = s.settings().sync.cfg.get(pid).cloned().unwrap_or_default();
    let val = |k: &str, d: &str| cfg.get(k).filter(|v| !v.is_empty()).cloned().unwrap_or_else(|| d.to_string());
    let vault = s.vault.as_ref().map_or(String::new(), |v| v.name.clone());
    let prefix = || f("prefix", "Remote folder").opt().def(format!("quire/{vault}/"));
    let mut out = Vec::new();
    match pid {
        "none" => return out,
        "azure" => {
            out.push(f("account", "Storage account").ph("mynotesstorage"));
            out.push(f("container", "Container").ph("notes"));
            out.push(f("azAuth", "Sign in with").kind(Kind::Choice).opt().def("key").opts(vec![("key", "Account key"), ("sas", "SAS token")]));
            out.push(f("azKey", if val("azAuth", "key") == "sas" { "SAS token" } else { "Account key" }).kind(Kind::Secret));
            out.push(prefix());
            let ep = format!("https://{}.blob.core.windows.net/{}", val("account", "<account>"), val("container", "<container>"));
            out.push(f("ep", "Endpoint").kind(Kind::Read).opt().value(ep));
            return out;
        }
        "gcs" => {
            out.push(f("bucket", "Bucket").ph("my-notes"));
            out.push(prefix());
            out.push(f("gcsAuth", "Sign in with").kind(Kind::Choice).opt().def("sa").opts(vec![("sa", "Service account key"), ("hmac", "HMAC keys")]));
            if val("gcsAuth", "sa") == "sa" {
                out.push(f("gcsJson", "Service account key").kind(Kind::Area).hint("Paste the text of the JSON key file.").ph("{ \"type\": \"service_account\", \"project_id\": \"…\" }"));
            } else {
                out.push(f("hmacId", "Access ID"));
                out.push(f("hmacSecret", "Secret").kind(Kind::Secret));
            }
            let ep = format!("https://storage.googleapis.com/{}", val("bucket", "<bucket>"));
            out.push(f("ep", "Endpoint").kind(Kind::Read).opt().value(ep));
            return out;
        }
        _ => {}
    }
    let pv = provider(pid);
    if !pv.regions.is_empty() {
        out.push(f("region", "Region").kind(Kind::Choice).opt().opts(pv.regions.to_vec()).def(pv.regions[0].0));
    }
    if pid == "r2" {
        out.push(f("accountId", "Account ID").ph("from the R2 overview page"));
    }
    if pid == "custom" {
        out.push(f("endpoint", "Endpoint").ph("https://minio.example.com:9000"));
        out.push(f("region", "Region").opt().def("us-east-1"));
        out.push(f("addressing", "Addressing").kind(Kind::Choice).opt().def("path").opts(vec![("path", "Path-style"), ("vhost", "Virtual-hosted")]));
    }
    out.push(f("bucket", if pid == "do" { "Space name" } else { "Bucket" }).ph("my-notes"));
    out.push(prefix());
    out.push(f("accessKey", if pid == "b2" { "Key ID" } else { "Access key ID" }));
    out.push(f("secretKey", if pid == "b2" { "Application key" } else { "Secret access key" }).kind(Kind::Secret));
    let region = val("region", pv.regions.first().map_or("", |r| r.0));
    let ep = match pid {
        "s3" => Some(format!("https://s3.{region}.amazonaws.com")),
        "hetzner" => Some(format!("https://{region}.your-objectstorage.com")),
        "r2" => Some(format!("https://{}.r2.cloudflarestorage.com", val("accountId", "<account-id>"))),
        "b2" => Some(format!("https://s3.{region}.backblazeb2.com")),
        "do" => Some(format!("https://{region}.digitaloceanspaces.com")),
        "wasabi" => Some(format!("https://s3.{region}.wasabisys.com")),
        "scaleway" => Some(format!("https://s3.{region}.scw.cloud")),
        "ovh" => Some(format!("https://s3.{region}.io.cloud.ovh.net")),
        _ => None,
    };
    if let Some(ep) = ep {
        out.push(f("ep", "Endpoint").kind(Kind::Read).opt().value(ep));
    }
    out
}

fn cfg_value(s: &App, pid: &str, key: &str) -> Option<String> {
    if key == "prefix" {
        return Some(s.remote_folder());
    }
    s.settings().sync.cfg.get(pid).and_then(|c| c.get(key)).cloned()
}

/// The text field's key. The remote folder belongs to the open notes folder, so its field does too.
fn field_key(s: &App, pid: &str, key: &str) -> String {
    match (key, &s.vault) {
        ("prefix", Some(v)) => format!("sync:prefix:{}", v.path.display()),
        _ => format!("sync:{pid}:{key}"),
    }
}

pub fn set_cfg(s: &mut App, key: &str, v: String) {
    let pid = s.settings().sync.provider.clone();
    if key == "prefix" {
        if let Some(path) = s.vault.as_ref().map(|v| v.path.to_string_lossy().into_owned()) {
            s.settings_mut().sync.folders.insert(path, v);
        }
    } else {
        s.settings_mut().sync.cfg.entry(pid).or_default().insert(key.to_string(), v);
    }
    s.sync_changed();
    s.sync_status = match std::mem::replace(&mut s.sync_status, SyncStatus::Idle) {
        SyncStatus::Error { msg, missing } => SyncStatus::Error { msg, missing: missing.into_iter().filter(|m| m != key).collect() },
        _ => SyncStatus::Idle,
    };
}

pub fn test_sync(s: &mut App) {
    let pid = s.settings().sync.provider.clone();
    let fields = spec(s, &pid);
    let missing: Vec<&Field> = fields
        .iter()
        .filter(|d| d.req && cfg_value(s, &pid, d.key).filter(|v| !v.trim().is_empty()).is_none() && d.def.trim().is_empty())
        .collect();
    if !missing.is_empty() {
        let mut names = missing.iter().map(|d| d.label).collect::<Vec<_>>().join(", ");
        if let Some(i) = names.rfind(", ") {
            names.replace_range(i..i + 2, " and ");
        }
        s.sync_status = SyncStatus::Error { msg: format!("Fill in {names}."), missing: missing.iter().map(|d| d.key.to_string()).collect() };
        return;
    }
    if s.settings().sync.encrypt && s.settings().sync.pass.chars().count() < 12 {
        s.sync_status = SyncStatus::Error { msg: "The passphrase needs at least 12 characters.".into(), missing: Vec::new() };
        return;
    }
    s.start_test();
}

/// The list behind a select of this page, by the key of its button.
pub fn pick(v: V, key: &str) -> Option<Pick> {
    let pid = &v.s.settings().sync.provider;
    match key {
        "pick-provider" => Some(Pick {
            of: "Storage",
            choices: PROVIDERS.iter().map(|p| Choice::new(p.id, p.name)).collect(),
            value: provider(pid).id.into(),
            run: Rc::new(|s, id, _| {
                if s.settings().sync.provider != id {
                    s.settings_mut().sync.provider = id.into();
                    s.sync_changed();
                    s.sync_status = SyncStatus::Idle;
                }
            }),
        }),
        "pick-region" => {
            let field = spec(v.s, pid).into_iter().find(|f| f.key == "region")?;
            Some(Pick {
                of: "Region",
                value: cfg_value(v.s, pid, "region").filter(|r| !r.is_empty()).unwrap_or(field.def),
                choices: field.opts.iter().map(|(id, words)| Choice::new(*id, *words)).collect(),
                run: Rc::new(|s, id, _| set_cfg(s, "region", id.into())),
            })
        }
        _ => None,
    }
}

pub fn sync(v: V) -> El {
    let p = v.p;
    let s = v.s;
    let sy = &s.settings().sync;
    let pid = sy.provider.clone();
    let none = pid == "none";
    let note = Some("Your notes always stay on this computer. Sync keeps a copy in storage that you control.").filter(|_| none);
    let store = line(v, "backend", "Storage", note, select(v, "pick-provider"));
    if none {
        return page("sync-set", vec![vec![store]]);
    }
    let missing = match &s.sync_status {
        SyncStatus::Error { missing, .. } => missing.as_slice(),
        _ => &[],
    };
    let fields = spec(s, &pid).iter().map(|fd| field(v, &pid, fd, missing.iter().any(|m| m == fd.key))).collect();

    let when = |id: &'static str, l: &str| seg(l, sy.when == id, move |s, _| s.settings_mut().sync.when = id.into());
    let mut how = vec![
        line_seg(v, "when", "When to sync", None, segmented(p, "when-seg", vec![when("save", "On save"), when("interval", "Every 5 min"), when("manual", "Manually")])),
        line(
            v,
            "encrypt",
            "Encrypt before upload",
            Some("The storage then holds only text that nobody can read without your passphrase."),
            switch(p, "enc-switch", sy.encrypt, "Encrypt before upload", |s, _| {
                let e = s.settings().sync.encrypt;
                s.settings_mut().sync.encrypt = !e;
                s.sync_changed();
            }),
        ),
    ];
    if sy.encrypt {
        let pass = text_box(v, "pass", "Passphrase", sy.pass.clone(), "At least 12 characters", true, false, |s, t| {
            s.settings_mut().sync.pass = t;
            s.sync_changed();
        });
        how.push(line_wide(v, "pass", "Passphrase", Some("If you lose it, nobody can read the copy."), wide(v, pass)));
    }
    page("sync-set", vec![vec![store], fields, how, vec![actions(v)]])
}

/// The state of the connection, and the buttons that test it and sync.
fn actions(v: V) -> El {
    let p = v.p;
    let s = v.s;
    let sy = &s.settings().sync;
    let (msg, color) = match &s.sync_status {
        SyncStatus::Idle if sy.connected && s.sync.error.is_some() => (format!("The last sync failed. {}", s.sync.error.clone().unwrap_or_default()), p.err),
        SyncStatus::Idle if sy.connected => (
            match sy.last_sync {
                Some(t) => format!("Connected. Last synced {}.", crate::sync::app::ago(t)),
                None => "Connected. Not synced yet.".to_string(),
            },
            p.ink,
        ),
        SyncStatus::Idle => ("Not connected yet.".to_string(), p.ink),
        SyncStatus::Testing { msg } | SyncStatus::Ok { msg } => (msg.clone(), p.ink),
        SyncStatus::Error { msg, .. } => (msg.clone(), p.err),
    };
    let testing = s.sync.testing();
    let test = |s: &mut App, _: &mut rune::Tx| {
        if !s.sync.testing() {
            test_sync(s);
        }
    };
    let words = if testing { "Testing…" } else { "Test connection" };
    let mut buttons = row().key("buttons").gap(8.0).center_y();
    // Before the first connection the test is the next step. After it, the sync is.
    buttons = if sy.connected {
        let b = buttons.child(quiet_button(p, "test", words, test));
        if testing || s.sync.busy() { b } else { b.child(primary_button(p, "sync-now", "Sync now", |s, _| s.sync_now())) }
    } else {
        buttons.child(primary_button(p, "test", words, test))
    };
    let state = col()
        .key("text")
        .grow(1.0)
        .shrink()
        .min_w(0.0)
        .child(row().min_h(CONTROL).center_y().child(text(msg).key("sync-message").font(sans(13.0, 400.0).lh(18.0)).color(color).wrap().wrap_anywhere()))
        .child(note_text(v, "Quire keeps the keys in its settings file, and never in the notes folder."));
    if stacked(v) {
        return col().key("sync-actions").w_full().gap(8.0).child(state).child(buttons);
    }
    row().key("sync-actions").w_full().gap(24.0).items_start().child(state).child(buttons)
}

/// The width of a text field beside its name.
const FIELD: f32 = 256.0;

/// A field beside its name, or under it in the whole width of a narrow page.
pub fn wide(v: V, field: El) -> El {
    if stacked(v) { field } else { el().w(FIELD).child(field) }
}

/// One line of the form of a provider.
fn field(v: V, pid: &str, fd: &Field, bad: bool) -> El {
    let p = v.p;
    let s = v.s;
    let value = if fd.kind == Kind::Read { fd.value.clone() } else { cfg_value(s, pid, fd.key).unwrap_or_else(|| fd.def.clone()) };
    let id = format!("f-{}", fd.key);
    let note = Some(fd.hint).filter(|h| !h.is_empty());
    let key = fd.key;
    let control = match fd.kind {
        Kind::Text | Kind::Secret => wide(v, text_box(v, &field_key(s, pid, key), fd.label, value, fd.ph, fd.kind == Kind::Secret, bad, move |s, t| set_cfg(s, key, t))),
        Kind::Choice if key == "region" => return line(v, &id, fd.label, note, select(v, "pick-region")),
        Kind::Choice => {
            let segs = fd.opts.iter().map(|&(ov, ol)| seg(ol, value == ov, move |s: &mut App, _: &mut rune::Tx| set_cfg(s, key, ov.into()))).collect();
            return line_seg(v, &id, fd.label, note, segmented(p, &format!("seg-{key}"), segs));
        }
        Kind::Area => {
            let fk = format!("sync:{pid}:{key}");
            let edit = s.fields.get(&fk).cloned().unwrap_or_else(|| TextEdit::new(value.clone()));
            let fk2 = fk.clone();
            let area = field_box(p, "area", bad).h(84.0).items_start().py(7.0).px(10.0).scroll(rune::ScrollSpec { stick_bottom: false }).child(
                text_input(&edit, mono(11.5, 400.0).lh(17.0))
                    .key(fk.clone())
                    .w_full()
                    .color(p.ink)
                    .placeholder(fd.ph, p.hint)
                    .caret(p.ink, p.sel)
                    .label(fd.label)
                    .on_edit(move |s: &mut App| s.field(&fk, || value.clone()))
                    .on_submit(|_: &mut App, _| {})
                    .on_input_change(move |s: &mut App, _| {
                        let t = s.fields.get(&fk2).map(|e| e.text.clone()).unwrap_or_default();
                        set_cfg(s, key, t);
                    }),
            );
            return block(v, &id, fd.label, note, area);
        }
        Kind::Read => {
            let shown = text(value).font(sans(13.0, 400.0).lh(18.0)).color(p.mute).wrap().wrap_anywhere().selectable(true);
            if stacked(v) { shown } else { shown.max_w(320.0).align(Align::End) }
        }
    };
    line_wide(v, &id, fd.label, note, control)
}

/// A single-line field, with a button that shows and hides a secret. `name` is what a screen
/// reader calls it.
pub fn text_box(v: V, fk: &str, name: &str, value: String, ph: &'static str, secret: bool, bad: bool, set: impl Fn(&mut App, String) + 'static) -> El {
    let p = v.p;
    let s = v.s;
    let revealed = s.reveal.contains(fk);
    let mut edit = s.fields.get(fk).cloned().unwrap_or_else(|| TextEdit::new(value.clone()));
    if secret && !revealed {
        edit = edit.secure();
    }
    let (fk_edit, fk_change) = (fk.to_string(), fk.to_string());
    let b = field_box(p, format!("box-{fk}"), bad).child(
        text_input(&edit, sans(13.0, 400.0))
            .key(fk.to_string())
            .single_line()
            .grow(1.0)
            .min_w(0.0)
            .px(10.0)
            .color(p.ink)
            .placeholder(ph, p.hint)
            .caret(p.ink, p.sel)
            .label(name)
            .on_edit(move |s: &mut App| s.field(&fk_edit, || value.clone()))
            .on_input_change(move |s: &mut App, _| {
                let t = s.fields.get(&fk_change).map(|e| e.text.clone()).unwrap_or_default();
                set(s, t);
            }),
    );
    if secret { b.child(reveal_button(v, fk)) } else { b }
}

/// The button at the end of a secret: it shows the text, or hides it again.
pub fn reveal_button(v: V, fk: &str) -> El {
    let p = v.p;
    let words = if v.s.reveal.contains(fk) { "Hide" } else { "Show" };
    let fk = fk.to_string();
    row()
        .key("reveal")
        .h_full()
        .px(10.0)
        .center()
        .hover_group()
        .role("button")
        .label(words)
        .on_press(move |s: &mut App| {
            if !s.reveal.remove(&fk) {
                s.reveal.insert(fk.clone());
            }
            if let Some(e) = s.fields.get_mut(&fk) {
                e.set_secure(!s.reveal.contains(&fk));
            }
        })
        .child(label(words, sans(12.0, 400.0), p.hint).group_color(p.ink))
}
