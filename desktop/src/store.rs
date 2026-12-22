//! What Quire keeps between runs: settings, known folders and each folder's open tabs.
//! It lives in the user's config folder as `state.json`, never inside a notes folder.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use serde::{Deserialize, Serialize};
use serde_json::Value;

fn yes() -> bool {
    true
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Settings {
    /// light, dark or system.
    pub theme: String,
    /// The theme for light mode. None picks Paper, or Omarchy's theme under "Match system".
    pub light_theme: Option<String>,
    /// The theme for dark mode. None picks Ink, or Omarchy's theme under "Match system".
    pub dark_theme: Option<String>,
    /// `#rrggbb`, or empty for the theme's own accent.
    pub accent: String,
    pub font: String,
    pub size: u32,
    pub width: String,
    pub preview_font: String,
    pub spellcheck: bool,
    pub continue_lists: bool,
    pub dim_focus: bool,
    pub typewriter: bool,
    /// The formatting toolbar at the bottom of the note, in source mode.
    pub toolbar: bool,
    pub update_links: bool,
    pub new_folder: String,
    /// Ask GitHub for new releases, and show the Update button.
    pub check_updates: bool,
    pub sync: Sync,
    pub mcp: Mcp,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            theme: "light".into(),
            light_theme: None,
            dark_theme: None,
            accent: String::new(),
            font: "plex".into(),
            size: 16,
            width: "readable".into(),
            preview_font: "serif".into(),
            spellcheck: false,
            continue_lists: true,
            dim_focus: true,
            typewriter: true,
            toolbar: true,
            update_links: true,
            new_folder: String::new(),
            check_updates: true,
            sync: Sync::default(),
            mcp: Mcp::default(),
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Sync {
    pub provider: String,
    /// Provider id to field key to value.
    pub cfg: BTreeMap<String, BTreeMap<String, String>>,
    pub when: String,
    pub encrypt: bool,
    pub pass: String,
    /// The last "Test connection" passed with these settings.
    pub connected: bool,
    /// When the last sync finished, in milliseconds since 1970.
    pub last_sync: Option<i64>,
    /// The remote folder of each notes folder, by its path. A notes folder without one uses
    /// `quire/<folder name>/`, so two notes folders never share a remote folder by accident.
    pub folders: BTreeMap<String, String>,
}

impl Default for Sync {
    fn default() -> Self {
        Sync { provider: "none".into(), cfg: BTreeMap::new(), when: "save".into(), encrypt: false, pass: String::new(), connected: false, last_sync: None, folders: BTreeMap::new() }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Mcp {
    pub enabled: bool,
    pub transport: String,
    pub port: String,
    pub access: String,
    pub confirm: bool,
    /// Folders apps cannot see. An empty string is the folder root.
    pub hidden: Vec<String>,
    pub token: String,
    pub tools: BTreeMap<String, bool>,
}

pub const MCP_TOOLS: [(&str, &str, bool); 8] = [
    ("list_notes", "List notes and folders", false),
    ("read_note", "Read a note as Markdown", false),
    ("search_notes", "Full-text and tag search", false),
    ("get_backlinks", "Find notes that link to a note", false),
    ("create_note", "Create a new note", true),
    ("update_note", "Replace or append to a note", true),
    ("rename_note", "Rename a note and update links", true),
    ("delete_note", "Move a note to the trash", true),
];

impl Default for Mcp {
    fn default() -> Self {
        let on = ["list_notes", "read_note", "search_notes", "get_backlinks", "create_note", "update_note"];
        Mcp {
            enabled: false,
            transport: "stdio".into(),
            port: "3917".into(),
            access: "read".into(),
            confirm: true,
            hidden: Vec::new(),
            token: new_token(),
            tools: MCP_TOOLS.iter().map(|(id, _, _)| (id.to_string(), on.contains(id))).collect(),
        }
    }
}

impl Mcp {
    /// Whether a connected app may call `tool`, given the access level.
    pub fn allows(&self, tool: &str) -> bool {
        let write = MCP_TOOLS.iter().find(|t| t.0 == tool).is_some_and(|t| t.2);
        (!write || self.access == "write") && self.tools.get(tool).copied().unwrap_or(false)
    }
}

/// A random `qk_` token, 28 characters from an unambiguous alphabet.
pub fn new_token() -> String {
    let a = b"abcdefghijkmnopqrstuvwxyz23456789";
    let mut t = String::from("qk_");
    for b in crate::sync::crypto::random(28) {
        t.push(a[b as usize % a.len()] as char);
    }
    t
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct VaultRef {
    pub name: String,
    pub path: PathBuf,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Default)]
#[serde(default)]
pub struct Session {
    pub tabs: Vec<String>,
    pub active: Option<String>,
    pub recent: Vec<String>,
    pub expanded: Vec<String>,
    /// Pinned notes, in the order they were pinned.
    pub pinned: Vec<String>,
    /// The Pinned group in the tree is closed.
    pub pins_closed: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Persist {
    pub vaults: Vec<VaultRef>,
    /// The folder open when Quire quit. None opens the welcome screen.
    pub last: Option<PathBuf>,
    pub sessions: BTreeMap<String, Session>,
    pub mode: String,
    #[serde(default = "yes")]
    pub left_open: bool,
    #[serde(default = "yes")]
    pub right_open: bool,
    pub settings: Settings,
    /// Set once the sample folder exists, so deleting it does not bring it back.
    pub seeded: bool,
    /// The version that installed an update and restarted. The new version reads it once.
    pub updated_from: Option<String>,
    #[serde(skip)]
    known: Known,
}

/// The state as this copy of Quire last read or saved it. Two copies can run at the same time,
/// and the difference from this one tells what changed here.
#[derive(Clone, Debug, Default)]
struct Known(Arc<Mutex<Value>>);

impl PartialEq for Known {
    fn eq(&self, _: &Known) -> bool {
        true
    }
}

impl Default for Persist {
    fn default() -> Self {
        Persist {
            vaults: Vec::new(),
            last: None,
            sessions: BTreeMap::new(),
            mode: "source".into(),
            left_open: true,
            right_open: true,
            settings: Settings::default(),
            seeded: false,
            updated_from: None,
            known: Known::default(),
        }
    }
}

pub fn dirs() -> Option<rune::dirs::AppDirs> {
    rune::dirs::AppDirs::new("quire")
}

fn state_path() -> Option<PathBuf> {
    if let Ok(p) = std::env::var("QUIRE_STATE") {
        return Some(PathBuf::from(p));
    }
    dirs().map(|d| d.config().join("state.json"))
}

pub fn load() -> Persist {
    let p: Persist = state_path().and_then(|p| std::fs::read(p).ok()).and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
    p.known.set(serde_json::to_value(&p).unwrap_or_default());
    p
}

/// Renames a state file that Quire cannot read, before a save replaces it. The file can be the
/// only place with a sync passphrase. Gives the new path.
pub fn keep_unreadable() -> Option<PathBuf> {
    let path = state_path()?;
    let fine = match std::fs::read(&path) {
        Ok(b) => serde_json::from_slice::<Persist>(&b).is_ok(),
        Err(e) => e.kind() == std::io::ErrorKind::NotFound,
    };
    if fine {
        return None;
    }
    let kept = path.with_extension("json.bad");
    std::fs::rename(&path, &kept).ok()?;
    Some(kept)
}

/// Writes the state file, readable only by the user (it can hold sync keys). What another
/// running copy of Quire changed in the file stays.
pub fn save(p: &Persist) -> std::io::Result<()> {
    let Some(path) = state_path() else { return Ok(()) };
    let ours = serde_json::to_value(p)?;
    // A file that no Quire can read has nothing to keep (see `keep_unreadable`).
    let disk = std::fs::read(&path).ok().filter(|b| serde_json::from_slice::<Persist>(b).is_ok()).and_then(|b| serde_json::from_slice(&b).ok());
    let all = match &disk {
        Some(disk) => merge(&p.known.get(), &ours, disk),
        None => ours.clone(),
    };
    crate::vault::write_private(&path, &serde_json::to_vec_pretty(&all)?)?;
    p.known.set(ours);
    Ok(())
}

impl Known {
    fn get(&self) -> Value {
        self.0.lock().map_or(Value::Null, |v| v.clone())
    }
    fn set(&self, v: Value) {
        if let Ok(mut k) = self.0.lock() {
            *k = v;
        }
    }
}

/// The state with the changes of two copies of Quire: what changed here since `known`, and the
/// rest as it is on disk. The value from here wins when both changed one value.
fn merge(known: &Value, ours: &Value, disk: &Value) -> Value {
    if ours == known {
        return disk.clone();
    }
    match (ours, disk) {
        (Value::Object(o), Value::Object(d)) => {
            let mut out = serde_json::Map::new();
            for k in o.keys().chain(d.keys().filter(|k| !o.contains_key(*k))) {
                let was = known.get(k);
                let v = match (o.get(k), d.get(k)) {
                    (Some(o), Some(d)) => merge(was.unwrap_or(&Value::Null), o, d),
                    // One copy has no value: it removed the value, or the other one added it.
                    (Some(v), None) | (None, Some(v)) if was != Some(v) => v.clone(),
                    _ => continue,
                };
                out.insert(k.clone(), v);
            }
            Value::Object(out)
        }
        // A list, such as the known folders, gets and loses items from both copies.
        (Value::Array(o), Value::Array(d)) => {
            let was = known.as_array().map_or(&[][..], Vec::as_slice);
            let mut out: Vec<Value> = o.iter().filter(|v| d.contains(v) || !was.contains(v)).cloned().collect();
            out.extend(d.iter().filter(|v| !o.contains(v) && !was.contains(v)).cloned());
            Value::Array(out)
        }
        _ => ours.clone(),
    }
}

/// `~/Documents`, or the XDG documents folder on Linux.
pub fn documents_dir() -> PathBuf {
    let home = std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE")).map(PathBuf::from).unwrap_or_default();
    if cfg!(target_os = "linux") {
        if let Ok(conf) = std::fs::read_to_string(home.join(".config/user-dirs.dirs")) {
            for line in conf.lines() {
                if let Some(v) = line.strip_prefix("XDG_DOCUMENTS_DIR=") {
                    let v = v.trim_matches('"').replace("$HOME", &home.to_string_lossy());
                    if !v.is_empty() {
                        return PathBuf::from(v);
                    }
                }
            }
        }
    }
    home.join("Documents")
}

/// A path with the home folder written as `~`.
pub fn tilde(p: &std::path::Path) -> String {
    let home = std::env::var_os("HOME").map(PathBuf::from);
    match home {
        Some(h) if !h.as_os_str().is_empty() && p.starts_with(&h) => {
            let rest = p.strip_prefix(&h).unwrap_or(p);
            if rest.as_os_str().is_empty() { "~".into() } else { format!("~/{}", rest.to_string_lossy()) }
        }
        _ => p.to_string_lossy().into_owned(),
    }
}
