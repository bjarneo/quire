//! A Model Context Protocol server for one notes folder.
//!
//! `quire mcp --folder <path>` serves it over stdio, one JSON-RPC message per line. While the
//! app runs with the HTTP transport on, the same handler answers `POST /mcp` on 127.0.0.1.
//! Settings (tools, access, hidden folders) are read again for every call, so changes made in
//! the app apply at once.

use std::io::{BufRead, Read, Write};
use std::net::{Shutdown, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use serde_json::{Value, json};

use crate::md;
use crate::store::{self, MCP_TOOLS, Mcp};

/// The versions of the protocol that the server speaks. A client that asks for another one gets
/// the last one here, and decides.
const VERSIONS: [&str; 4] = ["2024-11-05", "2025-03-26", "2025-06-18", "2025-11-25"];

type Files = std::collections::BTreeMap<String, String>;

pub struct Ctx {
    pub root: PathBuf,
    pub mcp: Mcp,
    pub update_links: bool,
}

fn tool_schema(id: &str) -> Value {
    let path = json!({ "type": "string", "description": "Note path relative to the folder, such as Drafts/Ideas.md" });
    match id {
        "list_notes" => json!({ "type": "object", "properties": { "folder": { "type": "string", "description": "Only list notes in this folder" } } }),
        "read_note" | "get_backlinks" | "delete_note" => json!({ "type": "object", "properties": { "path": path }, "required": ["path"] }),
        "search_notes" => json!({ "type": "object", "properties": { "query": { "type": "string", "description": "Text to find, or #tag" } }, "required": ["query"] }),
        "create_note" => json!({ "type": "object", "properties": { "path": path, "content": { "type": "string" } }, "required": ["path"] }),
        "update_note" => json!({ "type": "object", "properties": { "path": path, "content": { "type": "string" }, "mode": { "type": "string", "enum": ["replace", "append"] } }, "required": ["path", "content"] }),
        "rename_note" => json!({ "type": "object", "properties": { "path": path, "new_name": { "type": "string", "description": "The new file name, without a folder" } }, "required": ["path", "new_name"] }),
        _ => json!({ "type": "object" }),
    }
}

/// Whether folder `d` is the hidden folder `h` or inside it. An empty `h` is the root's own notes.
pub fn hides(h: &str, d: &str) -> bool {
    if h.is_empty() { d.is_empty() } else { d == h || d.starts_with(&format!("{h}/")) }
}

fn visible(mcp: &Mcp, rel: &str) -> bool {
    !mcp.hidden.iter().any(|h| hides(h, md::dir(rel)))
}

/// A safe note path inside the folder: relative, no `..`, ending in `.md`.
fn clean_path(p: &str) -> Result<String, String> {
    let p = p.trim().trim_start_matches("./").replace('\\', "/");
    if p.is_empty() || p.starts_with('/') || p.split('/').any(|c| c == ".." || c.is_empty() || c.starts_with('.')) {
        return Err(format!("Not a note path inside the folder: {p}"));
    }
    Ok(if p.to_lowercase().ends_with(".md") { p } else { format!("{p}.md") })
}

/// The path for a new note. Its folders and its name are safe on every system, as in the app, and
/// Quire shows a note there.
fn new_path(ctx: &Ctx, p: &str) -> Result<String, String> {
    let p = clean_path(p)?.split('/').map(md::clean_name).collect::<Vec<_>>().join("/");
    if p.contains(char::is_control) || p.split('/').any(|c| c.is_empty() || crate::vault::skip(c)) {
        return Err(format!("Quire does not show a note at {p}. Pick another name."));
    }
    // macOS and Windows open "private" for "Private", so the case of a letter does not count here.
    let d = md::dir(&p).to_lowercase();
    if ctx.mcp.hidden.iter().any(|h| hides(&h.to_lowercase(), &d)) {
        return Err(format!("Quire hides {} from AI apps. Pick another folder.", if d.is_empty() { "the root notes".into() } else { format!("the folder {}", md::dir(&p)) }));
    }
    // A linked folder can lead out of the notes folder, and Quire does not read it.
    let mut at = ctx.root.clone();
    for part in md::dir(&p).split('/') {
        at.push(part);
        match std::fs::symlink_metadata(&at) {
            Ok(m) if !m.is_dir() => return Err(format!("{part} is not a folder that Quire reads. Pick another folder.")),
            _ => {}
        }
    }
    Ok(p)
}

/// Whether something has this path, a broken link too.
fn taken(ctx: &Ctx, rel: &str) -> bool {
    std::fs::symlink_metadata(ctx.root.join(rel)).is_ok()
}

/// The text argument `k`. None when the call leaves it out.
fn opt<'a>(a: &'a Value, k: &str) -> Result<Option<&'a str>, String> {
    match a.get(k) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(s)) => Ok(Some(s)),
        Some(_) => Err(format!("The argument \"{k}\" must be text.")),
    }
}

/// The text argument `k` of a tool that needs it.
fn arg<'a>(a: &'a Value, k: &str) -> Result<&'a str, String> {
    opt(a, k)?.ok_or_else(|| format!("The argument \"{k}\" is missing."))
}

/// Answers a tool call. An error is a result too, so the model can read it and try again.
fn call(ctx: &Ctx, name: &str, a: &Value) -> Value {
    match run(ctx, name, a) {
        Ok(t) => json!({ "content": [{ "type": "text", "text": t }] }),
        Err(e) => json!({ "content": [{ "type": "text", "text": e }], "isError": true }),
    }
}

fn run(ctx: &Ctx, name: &str, a: &Value) -> Result<String, String> {
    // Quire does not run the HTTP server then, but an AI app can still start `quire mcp`.
    if !ctx.mcp.enabled {
        return Err("Quire's MCP server is turned off. Turn it on in Quire, under Settings, MCP.".into());
    }
    if !ctx.mcp.allows(name) {
        return Err(format!("The tool {name} is turned off in Quire's settings."));
    }
    let write = MCP_TOOLS.iter().any(|t| t.0 == name && t.2);
    if write && ctx.mcp.confirm {
        return Err("Quire is set to ask before changes, and this version cannot show that prompt yet. Turn off \"Ask before changes\" in Quire's MCP settings to allow edits.".into());
    }
    let _one = write.then(|| crate::vault::lock_notes(&ctx.root, crate::vault::LOCK_WAIT));
    let vault = crate::vault::load(&ctx.root).map_err(|e| format!("Cannot read the folder: {e}"))?;
    let (files, hidden): (Files, Files) = vault.files.into_iter().partition(|(p, _)| visible(&ctx.mcp, p));
    let get = |p: &str| -> Result<String, String> {
        if files.contains_key(p) {
            return Ok(p.to_string());
        }
        let p = clean_path(p)?;
        if files.contains_key(&p) { Ok(p) } else { Err(format!("No note at {p}")) }
    };
    match name {
        "list_notes" => {
            let f = opt(a, "folder")?.unwrap_or("").trim_matches('/');
            let list: Vec<&String> = files.keys().filter(|p| f.is_empty() || md::dir(p) == f || md::dir(p).starts_with(&format!("{f}/"))).collect();
            Ok(serde_json::to_string_pretty(&json!({ "notes": list, "folders": vault.folders.iter().filter(|d| visible(&ctx.mcp, &format!("{d}/x.md"))).collect::<Vec<_>>() })).unwrap_or_default())
        }
        "read_note" => Ok(files[&get(arg(a, "path")?)?].clone()),
        "search_notes" => {
            let q = arg(a, "query")?.trim();
            if q.is_empty() {
                return Err("The query is empty.".into());
            }
            let (found, ql) = (md::search(&files, q), q.to_lowercase());
            let mut out = String::new();
            for r in found.iter().take(50) {
                out.push_str(&format!("{}\n", r.path));
                let lines: Vec<&str> = files[&r.path].split('\n').collect();
                let hits: Vec<usize> = (0..lines.len()).filter(|i| r.count > 0 && lines[*i].to_lowercase().contains(&ql)).collect();
                for h in hits.iter().take(5) {
                    out.push_str(&format!("  {}: {}\n", h + 1, lines.get(*h).unwrap_or(&"").trim()));
                }
                if hits.len() > 5 {
                    out.push_str(&format!("  These are 5 of {} lines.\n", hits.len()));
                }
            }
            if found.len() > 50 {
                out.push_str(&format!("These are 50 of {} notes. A longer query finds fewer notes.\n", found.len()));
            }
            Ok(if out.is_empty() { "No matches.".into() } else { out })
        }
        "get_backlinks" => {
            let b: Vec<String> = md::backlinks(&files, &get(arg(a, "path")?)?).into_iter().map(|(p, n)| format!("{p} ({n})")).collect();
            Ok(if b.is_empty() { "No notes link here.".into() } else { b.join("\n") })
        }
        "create_note" => {
            let p = new_path(ctx, arg(a, "path")?)?;
            let content = opt(a, "content")?.unwrap_or("");
            if taken(ctx, &p) {
                return Err(format!("A note already exists at {p}"));
            }
            write_file(&ctx.root, &p, content).map_err(|e| e.to_string())?;
            Ok(format!("Created {p}"))
        }
        "update_note" => {
            let p = get(arg(a, "path")?)?;
            // Without a text, "replace" would empty the note.
            let content = arg(a, "content")?;
            if crate::lock::is_locked(&files[&p]) {
                return Err(format!("{p} is locked with a password. Only Quire can change it, after you unlock it there."));
            }
            let new = match opt(a, "mode")?.unwrap_or("replace") {
                "replace" => content.to_string(),
                "append" => {
                    let old = &files[&p];
                    if old.is_empty() || old.ends_with('\n') { format!("{old}{content}") } else { format!("{old}\n{content}") }
                }
                m => return Err(format!("The mode is \"replace\" or \"append\", not \"{m}\".")),
            };
            write_file(&ctx.root, &p, &new).map_err(|e| e.to_string())?;
            Ok(format!("Updated {p}"))
        }
        "rename_note" => {
            let p = get(arg(a, "path")?)?;
            let name = md::clean_name(md::strip_md(arg(a, "new_name")?));
            if name.is_empty() {
                return Err("The new name is empty.".into());
            }
            if name.starts_with('.') {
                return Err("The new name starts with a dot, and Quire does not show such a note.".into());
            }
            let np = md::join(md::dir(&p), &format!("{name}.md"));
            if taken(ctx, &np) {
                return Err(format!("A note already exists at {np}"));
            }
            std::fs::rename(ctx.root.join(&p), ctx.root.join(&np)).map_err(|e| e.to_string())?;
            let mut changed = 0;
            let mut failed = String::new();
            if ctx.update_links {
                // The links in hidden notes follow the rename too, but the answer keeps those notes out.
                let mut all = files;
                all.extend(hidden);
                let before = md::Names::build(&all);
                let text = all.remove(&p).unwrap_or_default();
                all.insert(np.clone(), text);
                let after = md::Names::build(&all);
                for (q, nt) in md::relink(&all, &before, &after, &p, &np) {
                    match write_file(&ctx.root, &q, &nt) {
                        Ok(()) if visible(&ctx.mcp, &q) => changed += 1,
                        Err(e) if visible(&ctx.mcp, &q) => failed.push_str(&format!(" The links in {q} are still the old ones: {e}.")),
                        _ => {}
                    }
                }
            }
            Ok(format!("Renamed {p} to {np}. Updated links in {changed} {}.{failed}", if changed == 1 { "note" } else { "notes" }))
        }
        "delete_note" => {
            let p = get(arg(a, "path")?)?;
            crate::vault::delete_note(&ctx.root, &p).map_err(|e| e.to_string())?;
            Ok(format!("Moved {p} to the folder's .trash"))
        }
        _ => Err("Unknown tool".into()),
    }
}

/// Writes a note in one step, as the app does. A read-only note stays as it is. The folders that
/// a new note adds go away again when the note cannot be written.
fn write_file(root: &Path, rel: &str, t: &str) -> std::io::Result<()> {
    let p = root.join(rel);
    // The app puts a new file in the place of the old one, and that also works for a read-only note.
    if let Err(e) = std::fs::OpenOptions::new().write(true).open(&p)
        && e.kind() != std::io::ErrorKind::NotFound
    {
        return Err(e);
    }
    let added: Vec<&Path> = p.ancestors().skip(1).take_while(|d| !d.exists()).collect();
    crate::vault::write_note(root, rel, t).inspect_err(|_| {
        for d in added {
            let _ = std::fs::remove_dir(d);
        }
    })
}

fn error(id: Option<&Value>, code: i32, message: String) -> Value {
    json!({ "jsonrpc": "2.0", "id": id, "error": { "code": code, "message": message } })
}

/// Answers one JSON-RPC message. Notifications get no answer.
pub fn handle(ctx: &Ctx, msg: &Value) -> Option<Value> {
    let Some(method) = msg.get("method").and_then(Value::as_str) else {
        // The server asks the client for nothing, so it does not wait for an answer either.
        let answer = msg.get("result").or(msg.get("error")).is_some();
        return (!answer).then(|| error(msg.get("id"), -32600, "This is not a JSON-RPC request.".into()));
    };
    let id = msg.get("id")?;
    let result = match method {
        "initialize" => {
            let asked = msg.pointer("/params/protocolVersion").and_then(Value::as_str);
            let v = VERSIONS.iter().find(|v| Some(**v) == asked).unwrap_or(&VERSIONS[VERSIONS.len() - 1]);
            json!({ "protocolVersion": v, "capabilities": { "tools": { "listChanged": false } }, "serverInfo": { "name": "quire", "version": env!("CARGO_PKG_VERSION") },
                "instructions": "Notes are Markdown files. Link notes with [[Note name]] and tag them with #tag." })
        }
        "ping" => json!({}),
        "tools/list" => {
            let tools: Vec<Value> = MCP_TOOLS
                .iter()
                .filter(|t| ctx.mcp.allows(t.0))
                .map(|(id, desc, write)| json!({ "name": id, "description": desc, "inputSchema": tool_schema(id), "annotations": { "readOnlyHint": !write } }))
                .collect();
            json!({ "tools": tools })
        }
        "tools/call" => {
            let name = msg.pointer("/params/name").and_then(Value::as_str).unwrap_or("");
            if !MCP_TOOLS.iter().any(|t| t.0 == name) {
                return Some(error(Some(id), -32602, format!("Unknown tool: {name}")));
            }
            call(ctx, name, msg.pointer("/params/arguments").unwrap_or(&Value::Null))
        }
        _ => return Some(error(Some(id), -32601, format!("Unknown method {method}"))),
    };
    Some(json!({ "jsonrpc": "2.0", "id": id, "result": result }))
}

/// Answers one line or one HTTP body: a message, or a batch of them.
fn reply(ctx: &Ctx, bytes: &[u8]) -> Option<Value> {
    match serde_json::from_slice::<Value>(bytes) {
        Ok(Value::Array(batch)) if !batch.is_empty() => {
            let r: Vec<Value> = batch.iter().filter_map(|m| handle(ctx, m)).collect();
            (!r.is_empty()).then(|| Value::Array(r))
        }
        Ok(m) => handle(ctx, &m),
        Err(e) => Some(error(None, -32700, e.to_string())),
    }
}

fn ctx_for(root: &Path) -> Ctx {
    let p = store::load();
    Ctx { root: root.to_path_buf(), mcp: p.settings.mcp, update_links: p.settings.update_links }
}

/// `quire mcp --folder <path>`: serves the folder over stdio until stdin closes.
pub fn serve_stdio(root: PathBuf) -> std::io::Result<()> {
    serve_lines(|| ctx_for(&root), std::io::stdin().lock(), std::io::stdout().lock())
}

/// Answers each line of `input` with a line in `out`. A line is bytes here, because one that is
/// not UTF-8 is a mistake to answer, not the end of the input.
pub fn serve_lines(ctx: impl Fn() -> Ctx, mut input: impl BufRead, mut out: impl Write) -> std::io::Result<()> {
    let mut line = Vec::new();
    while input.read_until(b'\n', &mut line)? > 0 {
        if !line.trim_ascii().is_empty()
            && let Some(r) = reply(&ctx(), &line)
        {
            writeln!(out, "{r}")?;
            out.flush()?;
        }
        line.clear();
    }
    Ok(())
}

/// What the HTTP server needs, shared with the app so changes apply at once.
#[derive(Clone, Debug, PartialEq)]
pub struct HttpCfg {
    pub root: PathBuf,
    pub mcp: Mcp,
    pub update_links: bool,
}

pub struct HttpServer {
    pub port: u16,
    pub cfg: Arc<Mutex<HttpCfg>>,
    stop: Arc<AtomicBool>,
    thread: Option<std::thread::JoinHandle<()>>,
}

impl Drop for HttpServer {
    /// Closes the port before it returns, so the next server can take the same one.
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        // The thread waits for a connection, so this one lets it see the flag.
        let woken = TcpStream::connect_timeout(&([127, 0, 0, 1], self.port).into(), Duration::from_secs(1)).is_ok();
        if let Some(t) = self.thread.take().filter(|_| woken) {
            let _ = t.join();
        }
    }
}

/// The most connections at the same time. Each one holds a thread and an open file, and the app
/// needs open files to save notes.
const MAX_CONNS: usize = 32;

/// Serves `POST /mcp` on 127.0.0.1:`port` with the Streamable HTTP transport's JSON replies.
pub fn serve_http(port: u16, cfg: HttpCfg) -> std::io::Result<HttpServer> {
    let listener = TcpListener::bind(("127.0.0.1", port))?;
    let port = listener.local_addr()?.port();
    let cfg = Arc::new(Mutex::new(cfg));
    let stop = Arc::new(AtomicBool::new(false));
    let (c2, s2) = (cfg.clone(), stop.clone());
    let thread = std::thread::Builder::new().name("quire-mcp-http".into()).spawn(move || {
        // Every open connection holds a copy, so the count goes down when its thread ends.
        let open = Arc::new(());
        loop {
            let conn = listener.accept();
            if s2.load(Ordering::SeqCst) {
                return;
            }
            let Ok((mut stream, _)) = conn else {
                std::thread::sleep(Duration::from_millis(150));
                continue;
            };
            if Arc::strong_count(&open) > MAX_CONNS {
                let _ = respond(&mut stream, Err(503));
                continue;
            }
            let c = c2.lock().map(|g| g.clone()).ok();
            if let Some(c) = c {
                let held = open.clone();
                let _ = std::thread::Builder::new().name("quire-mcp-conn".into()).spawn(move || {
                    let _held = held;
                    let _ = http_conn(stream, &c);
                });
            }
        }
    })?;
    Ok(HttpServer { port, cfg, stop, thread: Some(thread) })
}

fn http_conn(stream: TcpStream, cfg: &HttpCfg) -> std::io::Result<()> {
    let mut req = Request { stream, buf: Vec::new(), until: Instant::now() + Duration::from_secs(30) };
    let answer = http_answer(&mut req, cfg);
    respond(&mut req.stream, answer)?;
    // The client can still send its body. A close with unread bytes resets the connection, and then
    // the client can lose the answer. So read what comes, for a short time.
    req.stream.shutdown(Shutdown::Write)?;
    req.until = Instant::now() + Duration::from_secs(1);
    while req.more().is_ok() {
        req.buf.clear();
    }
    Ok(())
}

/// What a client sends on one connection. An error is the status code of the answer.
struct Request {
    stream: TcpStream,
    buf: Vec<u8>,
    /// The client has to send the whole request before this.
    until: Instant,
}

impl Request {
    /// Reads the next bytes into `buf`. They have to come within 10 seconds.
    fn more(&mut self) -> Result<(), u16> {
        let left = self.until.saturating_duration_since(Instant::now()).min(Duration::from_secs(10));
        if left.is_zero() || self.stream.set_read_timeout(Some(left)).is_err() {
            return Err(408);
        }
        let mut tmp = [0u8; 8192];
        match self.stream.read(&mut tmp) {
            Ok(0) => Err(400),
            Ok(n) => {
                self.buf.extend_from_slice(&tmp[..n]);
                Ok(())
            }
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => Ok(()),
            Err(_) => Err(408),
        }
    }

    /// Where `end` comes, from `at` on. `code` is for a client that sends more than `max` bytes
    /// without it.
    fn find(&mut self, at: usize, end: &[u8], max: usize, code: u16) -> Result<usize, u16> {
        loop {
            if let Some(i) = self.buf[at..].windows(end.len()).position(|w| w == end) {
                return Ok(at + i);
            }
            if self.buf.len() - at > max {
                return Err(code);
            }
            self.more()?;
        }
    }

    /// The `n` bytes from `at` on.
    fn take(&mut self, at: usize, n: usize) -> Result<&[u8], u16> {
        while self.buf.len() < at + n {
            self.more()?;
        }
        Ok(&self.buf[at..at + n])
    }

    /// A body in chunks, from `at` on. A line with the size comes before each chunk, and the size 0
    /// ends the body.
    fn chunks(&mut self, mut at: usize) -> Result<Vec<u8>, u16> {
        let mut out = Vec::new();
        loop {
            let end = self.find(at, b"\r\n", 1024, 400)?;
            let line = String::from_utf8_lossy(&self.buf[at..end]);
            let size = usize::from_str_radix(line.split(';').next().unwrap_or("").trim(), 16).map_err(size_code)?;
            if size > MAX_BODY - out.len() {
                return Err(413);
            }
            if size == 0 {
                return Ok(out);
            }
            let chunk = self.take(end + 2, size + 2)?;
            out.extend_from_slice(chunk.strip_suffix(b"\r\n").ok_or(400u16)?);
            at = end + 2 + size + 2;
        }
    }
}

/// The status code for a size that Quire cannot read as a number.
fn size_code(e: std::num::ParseIntError) -> u16 {
    if *e.kind() == std::num::IntErrorKind::PosOverflow { 413 } else { 400 }
}

/// The largest request body, and the largest head of a request.
const MAX_BODY: usize = 8 << 20;
const MAX_HEAD: usize = 64 << 10;

fn http_answer(req: &mut Request, cfg: &HttpCfg) -> Result<Option<Value>, u16> {
    let end = req.find(0, b"\r\n\r\n", MAX_HEAD, 431)?;
    let head = String::from_utf8_lossy(&req.buf[..end]).to_string();
    let mut first = head.lines().next().unwrap_or("").split_whitespace();
    let (method, path) = (first.next().unwrap_or(""), first.next().unwrap_or(""));
    let header = |name: &str| head.lines().skip(1).filter_map(|l| l.split_once(':')).find(|(k, _)| k.trim().eq_ignore_ascii_case(name)).map(|(_, v)| v.trim());
    if path.split('?').next() != Some("/mcp") {
        return Err(404);
    }
    if header("origin").is_some_and(|o| !local_origin(o)) {
        return Err(403);
    }
    let (scheme, token) = header("authorization").and_then(|a| a.split_once(' ')).unwrap_or_default();
    if cfg.mcp.token.is_empty() || !scheme.eq_ignore_ascii_case("Bearer") || !constant_eq(token.trim().as_bytes(), cfg.mcp.token.as_bytes()) {
        return Err(401);
    }
    if method != "POST" {
        return Err(405);
    }
    let len = match (header("transfer-encoding"), header("content-length")) {
        (Some(t), _) if t.eq_ignore_ascii_case("chunked") => None,
        (Some(_), _) => return Err(501),
        (None, Some(l)) => Some(l.parse::<usize>().map_err(size_code)?),
        (None, None) => return Err(411),
    };
    if len.is_some_and(|n| n > MAX_BODY) {
        return Err(413);
    }
    if header("expect").is_some_and(|e| e.eq_ignore_ascii_case("100-continue")) {
        req.stream.write_all(b"HTTP/1.1 100 Continue\r\n\r\n").map_err(|_| 408u16)?;
    }
    let body = match len {
        Some(n) => req.take(end + 4, n)?.to_vec(),
        None => req.chunks(end + 4)?,
    };
    let ctx = Ctx { root: cfg.root.clone(), mcp: cfg.mcp.clone(), update_links: cfg.update_links };
    Ok(reply(&ctx, &body))
}

/// Whether a browser sent the request from a page on this computer. The whole host counts, because
/// "http://localhost.example.com" is somewhere else.
fn local_origin(origin: &str) -> bool {
    let host = origin.strip_prefix("http://").map(|h| h.split_once(':').map_or(h, |(h, _)| h));
    matches!(host, Some("127.0.0.1" | "localhost"))
}

fn constant_eq(a: &[u8], b: &[u8]) -> bool {
    a.len() == b.len() && a.iter().zip(b).fold(0u8, |acc, (x, y)| acc | (x ^ y)) == 0
}

fn respond(s: &mut TcpStream, answer: Result<Option<Value>, u16>) -> std::io::Result<()> {
    let (code, body) = match answer {
        Ok(Some(v)) => (200, v.to_string()),
        Ok(None) => (202, String::new()),
        Err(401) => (401, r#"{"error":"missing or wrong token"}"#.to_string()),
        Err(code) => (code, String::new()),
    };
    // The second text is a header that the code needs.
    let (reason, extra) = match code {
        200 => ("OK", ""),
        202 => ("Accepted", ""),
        400 => ("Bad Request", ""),
        401 => ("Unauthorized", "WWW-Authenticate: Bearer\r\n"),
        403 => ("Forbidden", ""),
        404 => ("Not Found", ""),
        405 => ("Method Not Allowed", "Allow: POST\r\n"),
        408 => ("Request Timeout", ""),
        411 => ("Length Required", ""),
        413 => ("Payload Too Large", ""),
        431 => ("Request Header Fields Too Large", ""),
        501 => ("Not Implemented", ""),
        503 => ("Service Unavailable", ""),
        _ => ("Error", ""),
    };
    let ctype = if body.is_empty() { "" } else { "Content-Type: application/json\r\n" };
    let len = body.len();
    let answer = format!("HTTP/1.1 {code} {reason}\r\nContent-Length: {len}\r\nConnection: close\r\n{extra}{ctype}\r\n{body}");
    send(s, answer.as_bytes(), Duration::from_secs(30))
}

/// Sends an answer. A client that does not read it holds the thread, so it has only `time` for that.
fn send(s: &mut TcpStream, mut bytes: &[u8], time: Duration) -> std::io::Result<()> {
    let until = Instant::now() + time;
    while !bytes.is_empty() {
        let left = until.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return Err(std::io::ErrorKind::TimedOut.into());
        }
        s.set_write_timeout(Some(left))?;
        match s.write(bytes) {
            Ok(n) => bytes = &bytes[n..],
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => {}
            Err(e) => return Err(e),
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ctx(root: &Path) -> Ctx {
        let mut m = Mcp::default();
        m.enabled = true;
        m.access = "write".into();
        m.confirm = false;
        m.tools.insert("rename_note".into(), true);
        Ctx { root: root.to_path_buf(), mcp: m, update_links: true }
    }

    #[test]
    fn lists_reads_and_renames_with_link_updates() {
        let dir = std::env::temp_dir().join(format!("quire-mcp-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("Docs")).unwrap();
        std::fs::write(dir.join("A.md"), "# A\n\nSee [[B]].").unwrap();
        std::fs::write(dir.join("Docs/B.md"), "# B").unwrap();
        let c = ctx(&dir);
        let init = handle(&c, &json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-06-18"}})).unwrap();
        assert_eq!(init["result"]["serverInfo"]["name"], "quire");
        let list = handle(&c, &json!({"jsonrpc":"2.0","id":2,"method":"tools/list"})).unwrap();
        assert!(list["result"]["tools"].as_array().unwrap().iter().any(|t| t["name"] == "read_note"));
        let r = handle(&c, &json!({"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"read_note","arguments":{"path":"Docs/B"}}})).unwrap();
        assert_eq!(r["result"]["content"][0]["text"], "# B");
        let r = handle(&c, &json!({"jsonrpc":"2.0","id":4,"method":"tools/call","params":{"name":"rename_note","arguments":{"path":"Docs/B.md","new_name":"C"}}})).unwrap();
        assert!(r["result"].get("isError").is_none(), "{r}");
        assert_eq!(std::fs::read_to_string(dir.join("A.md")).unwrap(), "# A\n\nSee [[C]].");
        let bad = handle(&c, &json!({"jsonrpc":"2.0","id":5,"method":"tools/call","params":{"name":"read_note","arguments":{"path":"../etc/passwd"}}})).unwrap();
        assert_eq!(bad["result"]["isError"], true);
        assert!(handle(&c, &json!({"jsonrpc":"2.0","method":"notifications/initialized"})).is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A name without `.md` can have a letter such as `ø` where the extension would start.
    #[test]
    fn a_note_gets_a_norwegian_name() {
        let dir = std::env::temp_dir().join(format!("quire-mcp-name-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("A.md"), "# A").unwrap();
        let c = ctx(&dir);
        let r = handle(&c, &json!({"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"rename_note","arguments":{"path":"A.md","new_name":"Møte"}}})).unwrap();
        assert!(r["result"].get("isError").is_none(), "{r}");
        assert_eq!(std::fs::read_to_string(dir.join("Møte.md")).unwrap(), "# A");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn http_needs_the_token_and_answers_json_rpc() {
        let dir = std::env::temp_dir().join(format!("quire-mcp-http-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("A.md"), "# A").unwrap();
        let mcp = Mcp::default();
        let token = mcp.token.clone();
        let srv = serve_http(0, HttpCfg { root: dir.clone(), mcp, update_links: true }).unwrap();
        let post = |auth: &str| {
            let body = r#"{"jsonrpc":"2.0","id":1,"method":"tools/list"}"#;
            let mut s = TcpStream::connect(("127.0.0.1", srv.port)).unwrap();
            write!(s, "POST /mcp HTTP/1.1\r\nHost: x\r\nAuthorization: {auth}\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{body}", body.len()).unwrap();
            let mut out = String::new();
            s.read_to_string(&mut out).unwrap();
            out
        };
        assert!(post("Bearer nope").starts_with("HTTP/1.1 401"));
        let ok = post(&format!("Bearer {token}"));
        assert!(ok.starts_with("HTTP/1.1 200"), "{ok}");
        assert!(ok.contains("read_note"));
        drop(srv);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_slow_client_runs_out_of_time() {
        let l = TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let mut client = TcpStream::connect(l.local_addr().unwrap()).unwrap();
        let start = Instant::now();
        let mut req = Request { stream: l.accept().unwrap().0, buf: Vec::new(), until: start + Duration::from_millis(200) };
        let slow = std::thread::spawn(move || {
            while client.write_all(b"x").is_ok() {
                std::thread::sleep(Duration::from_millis(10));
            }
        });
        assert_eq!(req.find(0, b"\r\n\r\n", MAX_HEAD, 431), Err(408));
        assert!(start.elapsed() < Duration::from_secs(5));
        drop(req);
        slow.join().unwrap();
    }

    #[test]
    fn a_client_that_does_not_read_loses_the_connection() {
        let l = TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let _client = TcpStream::connect(l.local_addr().unwrap()).unwrap();
        let mut s = l.accept().unwrap().0;
        let start = Instant::now();
        // More than the system keeps for a client that is late.
        send(&mut s, &vec![b'x'; 64 << 20], Duration::from_millis(200)).unwrap_err();
        assert!(start.elapsed() < Duration::from_secs(5));
    }
}
