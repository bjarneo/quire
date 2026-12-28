//! Tests for the MCP server: its tools, the JSON-RPC rules and the HTTP transport.

use std::io::{Read, Write};
use std::net::TcpStream;
use std::path::PathBuf;
use std::time::Duration;

use serde_json::{Value, json};

use crate::mcp::{Ctx, HttpCfg, HttpServer, handle, serve_http};
use crate::store::Mcp;

/// A notes folder for one test. The folder goes away with the value.
pub(crate) struct Notes(pub(crate) PathBuf);

impl Drop for Notes {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

impl Notes {
    fn new(name: &str, files: &[(&str, &str)]) -> Notes {
        let dir = std::env::temp_dir().join(format!("quire-mcp-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let n = Notes(dir);
        for (rel, text) in files {
            n.put(rel, text);
        }
        n
    }

    fn put(&self, rel: &str, text: &str) {
        let p = self.0.join(rel);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, text).unwrap();
    }

    fn read(&self, rel: &str) -> String {
        std::fs::read_to_string(self.0.join(rel)).unwrap_or_else(|e| panic!("{rel}: {e}"))
    }

    /// Runs a tool that may write. Err is the message of a call that failed.
    fn call(&self, tool: &str, args: Value) -> Result<String, String> {
        self.call_with(settings(), tool, args)
    }

    fn call_with(&self, mcp: Mcp, tool: &str, args: Value) -> Result<String, String> {
        let ctx = Ctx { root: self.0.clone(), mcp, update_links: true };
        let r = handle(&ctx, &json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": { "name": tool, "arguments": args } })).expect("an answer");
        let text = r.pointer("/result/content/0/text").and_then(Value::as_str).unwrap_or_else(|| panic!("no text in {r}")).to_string();
        if r["result"]["isError"] == true { Err(text) } else { Ok(text) }
    }
}

/// The server on, every tool on, writes allowed without a question.
fn settings() -> Mcp {
    let mut m = Mcp { enabled: true, access: "write".into(), confirm: false, ..Mcp::default() };
    m.tools.values_mut().for_each(|on| *on = true);
    m
}

#[test]
fn a_new_name_can_hold_any_letters() {
    let n = Notes::new("letters", &[("A.md", "# A")]);
    let mut at = "A.md".to_string();
    for name in ["Møte", "Blåbær 🫐", "år", "ø", "日本", "Plan"] {
        n.call("rename_note", json!({ "path": at, "new_name": name })).unwrap();
        at = format!("{name}.md");
        assert_eq!(n.read(&at), "# A");
    }
}

#[test]
fn a_call_with_a_wrong_argument_changes_nothing() {
    let n = Notes::new("arguments", &[("A.md", "# A\n\nKeep this.")]);
    for (args, about) in [
        (json!({ "path": "A.md" }), "content"),
        (json!({ "path": "A.md", "text": "new" }), "content"),
        (json!({ "path": "A.md", "content": null }), "content"),
        (json!({ "path": "A.md", "content": 42 }), "content"),
        (json!({ "path": "A.md", "content": "new", "mode": "prepend" }), "prepend"),
        (json!({ "path": "A.md", "content": "new", "mode": 1 }), "mode"),
        (json!({ "content": "new" }), "path"),
        (json!(["A.md", "new"]), "path"),
    ] {
        let e = n.call("update_note", args.clone()).expect_err(&args.to_string());
        assert!(e.contains(about), "{args}: {e}");
        assert_eq!(n.read("A.md"), "# A\n\nKeep this.", "{args}");
    }
    let e = n.call("create_note", json!({ "path": "B.md", "content": ["new"] })).unwrap_err();
    assert!(e.contains("content") && !n.0.join("B.md").exists(), "{e}");
    assert!(n.call("list_notes", json!({ "folder": 7 })).unwrap_err().contains("folder"));
    assert!(n.call("search_notes", json!({})).unwrap_err().contains("query"));

    // What the schema calls optional can stay out, and an empty text is a text.
    n.call("create_note", json!({ "path": "B.md" })).unwrap();
    assert_eq!(n.read("B.md"), "");
    n.call("update_note", json!({ "path": "B.md", "content": "one", "mode": null })).unwrap();
    n.call("update_note", json!({ "path": "B.md", "content": "two\n", "mode": "append" })).unwrap();
    assert_eq!(n.read("B.md"), "one\ntwo\n");
    n.call("update_note", json!({ "path": "B.md", "content": "" })).unwrap();
    assert_eq!(n.read("B.md"), "");
}

#[test]
fn a_locked_note_stays_sealed() {
    let sealed = format!("{} v1 pbkdf2-sha256 1000 MDEyMzQ1Njc4OWFiY2RlZg==\n\nqqqqqqqqqqqq\n", crate::lock::MAGIC);
    let n = Notes::new("locked", &[("Diary.md", &sealed)]);
    for mode in ["replace", "append"] {
        let e = n.call("update_note", json!({ "path": "Diary.md", "mode": mode, "content": "new text" })).unwrap_err();
        assert!(e.contains("locked"), "{e}");
        assert_eq!(n.read("Diary.md"), sealed);
    }
    // The name and the place are not sealed.
    n.call("rename_note", json!({ "path": "Diary.md", "new_name": "Dagbok" })).unwrap();
    assert_eq!(n.read("Dagbok.md"), sealed);
}

#[test]
fn a_deleted_note_keeps_the_older_notes_in_the_trash() {
    let n = Notes::new("trash", &[("Docs/A.md", "first")]);
    for text in ["second", "third"] {
        n.call("delete_note", json!({ "path": "Docs/A.md" })).unwrap();
        n.put("Docs/A.md", text);
    }
    n.call("delete_note", json!({ "path": "Docs/A.md" })).unwrap();
    let mut trash: Vec<String> = std::fs::read_dir(n.0.join(".trash")).unwrap().map(|e| std::fs::read_to_string(e.unwrap().path()).unwrap()).collect();
    trash.sort();
    assert_eq!(trash, ["first", "second", "third"]);
}

#[test]
fn calls_at_the_same_time_keep_every_change() {
    let n = Notes::new("parallel", &[("Log.md", "")]);
    std::thread::scope(|s| {
        for who in 0..8 {
            let n = &n;
            s.spawn(move || {
                for i in 0..10 {
                    n.call("update_note", json!({ "path": "Log.md", "mode": "append", "content": format!("{who}-{i}\n") })).unwrap();
                }
            });
        }
    });
    let text = n.read("Log.md");
    let lines: std::collections::BTreeSet<&str> = text.lines().collect();
    assert_eq!((text.lines().count(), lines.len()), (80, 80), "{text}");
}

/// Each AI app runs a `quire mcp` of its own. A second open file has the part of that process here.
#[cfg(unix)]
#[test]
fn a_change_waits_for_another_copy_of_the_server() {
    let n = Notes::new("copies", &[("Log.md", "one\n")]);
    let other = std::fs::File::open(&n.0).unwrap();
    other.lock().unwrap();
    std::thread::scope(|s| {
        let call = s.spawn(|| n.call("update_note", json!({ "path": "Log.md", "content": "three\n", "mode": "append" })));
        std::thread::sleep(Duration::from_millis(150));
        assert_eq!(n.read("Log.md"), "one\n", "the call waits");
        n.put("Log.md", "one\ntwo\n");
        drop(other);
        call.join().unwrap().unwrap();
    });
    assert_eq!(n.read("Log.md"), "one\ntwo\nthree\n");
}

/// The app saves new words after an AI app has read the note, and before it writes.
#[cfg(unix)]
#[test]
fn words_that_the_app_saves_during_a_change_stay() {
    let n = Notes::new("window", &[("Log.md", "one\n")]);
    let other = std::fs::File::open(&n.0).unwrap();
    other.lock().unwrap();
    let app = crate::vault::Writer::start();
    app.save(&n.0, "Log.md", "one\nmy words\n", Some(Some("one\n".into())));
    std::thread::sleep(Duration::from_millis(150));
    n.put("Log.md", "one\nfrom the AI app\n");
    drop(other);
    app.wait(Duration::from_secs(5));
    let copy = crate::sync::conflict_path("Log.md", &crate::sync::device_name(), &Default::default());
    assert_eq!((n.read("Log.md").as_str(), n.read(&copy).as_str()), ("one\nmy words\n", "one\nfrom the AI app\n"));
}

#[cfg(unix)]
#[test]
fn a_copy_that_hangs_does_not_stop_the_others() {
    let n = Notes::new("hangs", &[]);
    let lock = || crate::vault::lock_notes(&n.0, Duration::from_millis(20)).1;
    let other = lock();
    assert!(other.is_some());
    assert!(lock().is_none(), "the change goes on without the lock");
    drop(other);
    assert!(lock().is_some());
}

#[test]
fn a_change_replaces_the_whole_file_at_once() {
    let old = "# A\n\nThe old text.\n".repeat(400);
    let n = Notes::new("write", &[("A.md", &old)]);
    let mut open = std::fs::File::open(n.0.join("A.md")).unwrap();
    n.call("update_note", json!({ "path": "A.md", "content": "new" })).unwrap();
    assert_eq!(n.read("A.md"), "new");
    // A reader that opened the note before the change still has every old line. A write into the
    // same file would cut the text off, and a full disk would keep it cut.
    let mut seen = String::new();
    open.read_to_string(&mut seen).unwrap();
    assert_eq!(seen, old);
    let left: Vec<_> = std::fs::read_dir(&n.0).unwrap().map(|e| e.unwrap().file_name()).collect();
    assert_eq!(left, ["A.md"], "no temporary file is left");
    // The longest name that Linux takes, 255 bytes.
    let long = format!("{}.md", "å".repeat(126));
    n.call("create_note", json!({ "path": long, "content": "one" })).unwrap();
    n.call("update_note", json!({ "path": long, "content": "two" })).unwrap();
    assert_eq!(n.read(&long), "two");
}

#[cfg(unix)]
#[test]
fn a_change_keeps_the_permissions_of_a_note() {
    use std::os::unix::fs::PermissionsExt;
    let n = Notes::new("mode", &[("Private.md", "one"), ("Fixed.md", "one")]);
    let mode = |rel: &str| std::fs::metadata(n.0.join(rel)).unwrap().permissions().mode() & 0o777;
    let set = |rel: &str, m: u32| std::fs::set_permissions(n.0.join(rel), std::fs::Permissions::from_mode(m)).unwrap();
    set("Private.md", 0o600);
    n.call("update_note", json!({ "path": "Private.md", "content": "two" })).unwrap();
    assert_eq!((n.read("Private.md").as_str(), mode("Private.md")), ("two", 0o600));
    set("Fixed.md", 0o444);
    // Root can write to any file, so there is nothing to refuse.
    if std::fs::OpenOptions::new().write(true).open(n.0.join("Fixed.md")).is_err() {
        n.call("update_note", json!({ "path": "Fixed.md", "content": "two" })).unwrap_err();
        assert_eq!((n.read("Fixed.md").as_str(), mode("Fixed.md")), ("one", 0o444));
    }
}

#[test]
fn a_new_note_goes_only_where_quire_shows_it() {
    let n = Notes::new("places", &[("Private/Secret.md", "secret"), ("File.md", "")]);
    let mut m = settings();
    m.hidden = vec!["Private".into()];
    for path in ["Private/New.md", "Private/Secret.md", "Private/Deep/New.md", "private/New.md"] {
        let e = n.call_with(m.clone(), "create_note", json!({ "path": path })).unwrap_err();
        assert!(e.contains("hides"), "{path} says nothing about the notes there: {e}");
    }
    for path in ["node_modules/x.md", "Docs/node_modules/x.md", ".git/x.md", "Docs/.x.md", "Docs/:/ .x.md", "File.md/x.md", "../x.md", "/etc/x.md", "a//b.md", "", " ", "a\nb.md"] {
        n.call_with(m.clone(), "create_note", json!({ "path": path })).expect_err(path);
    }
    let long = format!("New/Deep/{}.md", "x".repeat(300));
    n.call_with(m.clone(), "create_note", json!({ "path": long })).unwrap_err();
    let mut left: Vec<String> = std::fs::read_dir(&n.0).unwrap().map(|e| e.unwrap().file_name().to_string_lossy().into_owned()).collect();
    left.sort();
    assert_eq!(left, ["File.md", "Private"], "a refused note leaves nothing behind");
    assert_eq!(std::fs::read_dir(n.0.join("Private")).unwrap().count(), 1);

    // The app makes the same names safe in the same way. "C:" would leave the folder on Windows.
    assert_eq!(n.call("create_note", json!({ "path": "C:/Møte 10:30" })).unwrap(), "Created C-/Møte 10-30.md");
    assert!(n.0.join("C-/Møte 10-30.md").exists());
    m.hidden = vec![String::new()];
    n.call_with(m.clone(), "create_note", json!({ "path": "Root.md" })).unwrap_err();
    n.call_with(m, "create_note", json!({ "path": "Docs/Note.md" })).unwrap();
}

#[cfg(unix)]
#[test]
fn a_new_note_does_not_follow_a_link_out_of_the_folder() {
    let out = Notes::new("link-out", &[]);
    let n = Notes::new("link", &[("A.md", "# A")]);
    std::os::unix::fs::symlink(&out.0, n.0.join("Linked")).unwrap();
    std::os::unix::fs::symlink(out.0.join("gone.md"), n.0.join("Gone.md")).unwrap();
    for path in ["Linked/x.md", "Linked/Deep/x.md", "Gone.md"] {
        n.call("create_note", json!({ "path": path, "content": "x" })).expect_err(path);
    }
    n.call("rename_note", json!({ "path": "A.md", "new_name": "Gone" })).unwrap_err();
    assert_eq!(std::fs::read_dir(&out.0).unwrap().count(), 0);
}

#[test]
fn a_renamed_note_stays_in_view() {
    let n = Notes::new("rename", &[("A.md", "# A"), ("B.md", "# B"), (" C:1.md", "# C")]);
    for name in [".A", "..", "", ".md", " ", "B"] {
        n.call("rename_note", json!({ "path": "A.md", "new_name": name })).expect_err(name);
        assert_eq!((n.read("A.md").as_str(), n.read("B.md").as_str()), ("# A", "# B"));
    }
    // A note that another app gave a strange name has the path that `list_notes` shows.
    assert_eq!(n.call("read_note", json!({ "path": " C:1.md" })).unwrap(), "# C");
}

#[test]
fn a_rename_keeps_every_link_on_its_note() {
    let n = Notes::new(
        "links",
        &[
            ("A/Note.md", "# Another note"),
            ("B/Note.md", "[[Note]] is the other one, [[b/note|this]] is me."),
            ("B/Plan.md", "# Plan"),
            ("Private/Secret.md", "See [[Plan]]"),
            ("Index.md", "[[unfinished\n[[Note]] [[B/Note]]\na[[0] [[plan]] [[ Plan | the plan ]] [[B/Plan|p]]"),
        ],
    );
    let mut m = settings();
    m.hidden = vec!["Private".into()];
    // `[[Note]]` finds A/Note.md, so only the links by path mean B/Note.md.
    let said = n.call_with(m.clone(), "rename_note", json!({ "path": "B/Note.md", "new_name": "Memo" })).unwrap();
    assert_eq!(said, "Renamed B/Note.md to B/Memo.md. Updated links in 2 notes.");
    assert_eq!(n.read("B/Memo.md"), "[[Note]] is the other one, [[B/Memo|this]] is me.");
    assert_eq!(n.read("Index.md"), "[[unfinished\n[[Note]] [[B/Memo]]\na[[0] [[plan]] [[ Plan | the plan ]] [[B/Plan|p]]");

    // A hidden note keeps its links too, but the answer does not count it.
    let said = n.call_with(m.clone(), "rename_note", json!({ "path": "B/Plan.md", "new_name": "Budget" })).unwrap();
    assert_eq!(said, "Renamed B/Plan.md to B/Budget.md. Updated links in 1 note.");
    assert_eq!(n.read("Index.md"), "[[unfinished\n[[Note]] [[B/Memo]]\na[[0] [[Budget]] [[Budget| the plan ]] [[B/Budget|p]]");
    assert_eq!(n.read("Private/Secret.md"), "See [[Budget]]");

    // Another note has the new name, so the link needs the path.
    n.call_with(m, "rename_note", json!({ "path": "B/Budget.md", "new_name": "Note" })).unwrap();
    assert_eq!(n.read("Private/Secret.md"), "See [[B/Note]]");
}

#[test]
fn the_switch_in_settings_stops_the_server() {
    let n = Notes::new("off", &[("A.md", "# A")]);
    let mut m = settings();
    m.enabled = false;
    for (tool, args) in [("read_note", json!({ "path": "A.md" })), ("list_notes", json!({})), ("delete_note", json!({ "path": "A.md" }))] {
        let e = n.call_with(m.clone(), tool, args).unwrap_err();
        assert!(e.contains("turned off") && e.contains("Settings, MCP"), "{e}");
    }
    assert_eq!(n.read("A.md"), "# A");
}

/// The answer to one message, with the server on.
fn answer(msg: Value) -> Option<Value> {
    handle(&Ctx { root: PathBuf::from("/nowhere"), mcp: settings(), update_links: true }, &msg)
}

#[test]
fn messages_follow_the_json_rpc_rules() {
    let code = |msg: Value| answer(msg.clone()).unwrap_or_else(|| panic!("no answer to {msg}"))["error"]["code"].as_i64();
    // An answer has the id of its request, as text or as a number.
    for id in [json!("a-1"), json!(7), json!(0), json!("")] {
        assert_eq!(answer(json!({ "jsonrpc": "2.0", "id": id, "method": "ping" })), Some(json!({ "jsonrpc": "2.0", "id": id, "result": {} })));
    }
    // A notification and an answer from the client get no answer, even when they mean nothing here.
    for msg in [
        json!({ "jsonrpc": "2.0", "method": "notifications/initialized" }),
        json!({ "jsonrpc": "2.0", "method": "notifications/unknown", "params": [1] }),
        json!({ "jsonrpc": "2.0", "id": 5, "result": {} }),
        json!({ "jsonrpc": "2.0", "id": 5, "error": { "code": 1, "message": "no" } }),
    ] {
        assert_eq!(answer(msg.clone()), None, "{msg}");
    }
    for msg in [json!(5), json!("ping"), json!(null), json!({}), json!({ "jsonrpc": "2.0", "id": 1 }), json!({ "jsonrpc": "2.0", "id": 1, "method": 5 })] {
        assert_eq!(code(msg.clone()), Some(-32600), "{msg}");
    }
    assert_eq!(code(json!({ "jsonrpc": "2.0", "id": 1, "method": "resources/list" })), Some(-32601));
    for params in [json!({ "name": "no_such_tool", "arguments": {} }), json!({ "arguments": {} }), json!({ "name": 5 }), json!([]), json!(null)] {
        assert_eq!(code(json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": params })), Some(-32602), "{params}");
    }
}

#[test]
fn the_server_names_a_protocol_version_that_it_knows() {
    let version = |v: Value| answer(json!({ "jsonrpc": "2.0", "id": 1, "method": "initialize", "params": { "protocolVersion": v } })).unwrap()["result"]["protocolVersion"].clone();
    for v in ["2024-11-05", "2025-03-26", "2025-06-18", "2025-11-25"] {
        assert_eq!(version(json!(v)), v);
    }
    for v in [json!("2099-01-01"), json!(""), json!(5), json!(null)] {
        assert_eq!(version(v), "2025-11-25");
    }
}

#[test]
fn a_bad_line_does_not_end_the_server() {
    let ctx = || Ctx { root: PathBuf::from("/nowhere"), mcp: settings(), update_links: true };
    let ping = r#"{"jsonrpc":"2.0","id":1,"method":"ping"}"#;
    let mut input = Vec::new();
    for line in [ping.as_bytes(), b"", b"  \r", b"\xff\xfe", b"{\"jsonrpc\":", b"[]", format!("[{ping},7]").as_bytes(), b"[{\"method\":\"notifications/initialized\"}]", ping.as_bytes()] {
        input.extend_from_slice(line);
        input.push(b'\n');
    }
    input.pop(); // The last line can end without a line break.
    let mut out = Vec::new();
    crate::mcp::serve_lines(ctx, &input[..], &mut out).unwrap();
    let out: Vec<Value> = String::from_utf8(out).unwrap().lines().map(|l| serde_json::from_str(l).unwrap()).collect();
    let codes: Vec<Option<i64>> = out.iter().map(|r| r["error"]["code"].as_i64()).collect();
    assert_eq!(codes, [None, Some(-32700), Some(-32700), Some(-32600), None, None], "{out:?}");
    assert_eq!(out[4], json!([{ "jsonrpc": "2.0", "id": 1, "result": {} }, { "jsonrpc": "2.0", "id": null, "error": { "code": -32600, "message": "This is not a JSON-RPC request." } }]));
    assert_eq!(out[5]["id"], 1, "the server still answers");
}

const PING: &str = r#"{"jsonrpc":"2.0","id":1,"method":"ping"}"#;

/// An HTTP server for a folder that is not there, on a free port.
fn server() -> HttpServer {
    serve_http(0, HttpCfg { root: PathBuf::from("/nowhere"), mcp: settings(), update_links: true }).unwrap()
}

/// Sends a request with the right token, or with the `Authorization` of `head`. The answer comes
/// back as text.
fn send(srv: &HttpServer, head: &str, body: &[u8]) -> String {
    let token = srv.cfg.lock().unwrap().mcp.token.clone();
    let auth = if head.contains("Authorization") { String::new() } else { format!("Authorization: Bearer {token}\r\n") };
    let mut s = TcpStream::connect(("127.0.0.1", srv.port)).unwrap();
    s.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
    s.write_all(format!("{}{auth}\r\n", head.replace('\n', "\r\n")).as_bytes()).unwrap();
    s.write_all(body).unwrap();
    let mut out = String::new();
    s.read_to_string(&mut out).unwrap();
    out
}

fn status(answer: &str) -> &str {
    answer.split(' ').nth(1).unwrap_or(answer)
}

#[test]
fn a_page_from_another_computer_gets_no_answer() {
    let srv = server();
    let from = |origin: &str| send(&srv, &format!("POST /mcp HTTP/1.1\nHost: x\nOrigin: {origin}\nContent-Length: {}\n", PING.len()), PING.as_bytes());
    for origin in ["http://localhost", "http://localhost:3000", "http://127.0.0.1:8080"] {
        assert_eq!(status(&from(origin)), "200", "{origin}");
    }
    for origin in ["http://localhost.example.com", "http://127.0.0.1.example.com:3917", "http://localhost@example.com", "http://localhostile", "https://example.com", "null"] {
        assert_eq!(status(&from(origin)), "403", "{origin}");
    }
}

#[test]
fn a_request_body_comes_as_http_allows() {
    let srv = server();
    let post = |head: &str, body: &[u8]| send(&srv, &format!("POST /mcp HTTP/1.1\nHost: x\n{head}"), body);
    let pong = r#"{"id":1,"jsonrpc":"2.0","result":{}}"#;
    let len = format!("Content-Length: {}\n", PING.len());
    // What comes after the length is not a part of the message.
    let more = format!("{PING}more");
    assert!(post(&len, more.as_bytes()).ends_with(pong));
    // Chunks: the .NET client sends them, and a proxy may cut them anywhere.
    let (a, b) = PING.split_at(17);
    let chunks = format!("{:x}\r\n{a}\r\n{:X};name=value\r\n{b}\r\n0\r\nTrailer: x\r\n\r\n", a.len(), b.len());
    let answer = post("Transfer-Encoding: Chunked\n", chunks.as_bytes());
    assert!(answer.ends_with(pong), "{answer}");
    // The same request, one byte at a time.
    let mut s = TcpStream::connect(("127.0.0.1", srv.port)).unwrap();
    s.set_nodelay(true).unwrap();
    let token = srv.cfg.lock().unwrap().mcp.token.clone();
    for byte in format!("POST /mcp HTTP/1.1\r\nAuthorization: Bearer {token}\r\nTransfer-Encoding: chunked\r\n\r\n{chunks}").as_bytes() {
        s.write_all(&[*byte]).unwrap();
    }
    let mut answer = String::new();
    s.read_to_string(&mut answer).unwrap();
    assert!(answer.ends_with(pong), "{answer}");
    // A client that asks first waits for "100 Continue".
    let answer = post(&format!("Expect: 100-continue\n{len}"), PING.as_bytes());
    assert!(answer.starts_with("HTTP/1.1 100 Continue\r\n\r\nHTTP/1.1 200 OK\r\n"), "{answer}");
    for (head, code) in [
        ("", "411"),
        ("Content-Length: abc\n", "400"),
        ("Content-Length: -1\n", "400"),
        ("Content-Length: 10737418240\n", "413"),
        ("Content-Length: 99999999999999999999999\n", "413"),
        ("Transfer-Encoding: gzip\n", "501"),
    ] {
        assert_eq!(status(&post(head, PING.as_bytes())), code, "{head}");
    }
    for (chunks, code) in [("zz\r\n", "400"), ("\r\n", "400"), ("2\r\n[]]]\r\n0\r\n\r\n", "400"), ("800001\r\n", "413"), ("ffffffffffffffffffff\r\n", "413")] {
        assert_eq!(status(&post("Transfer-Encoding: chunked\n", chunks.as_bytes())), code, "{chunks}");
    }
}

#[test]
fn a_client_can_read_why_it_was_refused() {
    let srv = server();
    // The client still sends when the answer comes. A reset would take the answer away.
    let big = vec![b' '; 9 << 20];
    let len = format!("Content-Length: {}\n", big.len());
    let answer = send(&srv, &format!("POST /mcp HTTP/1.1\nAuthorization: Bearer wrong\n{len}"), &big);
    assert_eq!(status(&answer), "401");
    assert!(answer.contains("WWW-Authenticate: Bearer\r\n"), "{answer}");
    assert_eq!(status(&send(&srv, &format!("POST /mcp HTTP/1.1\n{len}"), &big)), "413");
    assert_eq!(status(&send(&srv, &format!("POST /mcp HTTP/1.1\nX-Big: {}\n", "a".repeat(1 << 20)), b"")), "431");
    let answer = send(&srv, "GET /mcp HTTP/1.1\n", b"");
    assert_eq!(status(&answer), "405");
    assert!(answer.contains("Allow: POST\r\n"), "{answer}");
    assert_eq!(status(&send(&srv, "POST / HTTP/1.1\n", b"")), "404");
    // The name of the scheme has no case.
    let token = srv.cfg.lock().unwrap().mcp.token.clone();
    let head = format!("POST /mcp HTTP/1.1\nAuthorization: bearer {token}\nContent-Length: {}\n", PING.len());
    assert_eq!(status(&send(&srv, &head, PING.as_bytes())), "200");
    for auth in ["", "Bearer", "Bearer ", &token, &format!("Basic {token}"), &format!("Bearer {token}x")] {
        let head = format!("POST /mcp HTTP/1.1\nAuthorization: {auth}\nContent-Length: {}\n", PING.len());
        assert_eq!(status(&send(&srv, &head, PING.as_bytes())), "401", "{auth}");
    }
}

#[test]
fn many_idle_connections_do_not_pile_up() {
    let srv = server();
    let mut all: Vec<TcpStream> = (0..100).map(|_| TcpStream::connect(("127.0.0.1", srv.port)).unwrap()).collect();
    let mut last = all.pop().unwrap();
    last.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
    let mut answer = String::new();
    last.read_to_string(&mut answer).unwrap();
    assert_eq!(status(&answer), "503");
    // The server takes connections in order, so it has decided on every one before the last.
    let open = all
        .iter()
        .filter(|s| {
            s.set_nonblocking(true).unwrap();
            matches!(s.peek(&mut [0]), Err(e) if e.kind() == std::io::ErrorKind::WouldBlock)
        })
        .count();
    assert_eq!(open, 32);
    drop(all);
    let again = || status(&send(&srv, &format!("POST /mcp HTTP/1.1\nContent-Length: {}\n", PING.len()), PING.as_bytes())) == "200";
    assert!((0..100).any(|_| again() || { std::thread::sleep(Duration::from_millis(20)); false }), "the server answers again");
}

#[test]
fn the_server_answers_at_once_and_frees_its_port() {
    let srv = server();
    let start = std::time::Instant::now();
    for _ in 0..20 {
        assert_eq!(status(&send(&srv, &format!("POST /mcp HTTP/1.1\nContent-Length: {}\n", PING.len()), PING.as_bytes())), "200");
    }
    assert!(start.elapsed() < Duration::from_secs(1), "20 calls took {:?}", start.elapsed());
    let port = srv.port;
    let cfg = srv.cfg.lock().unwrap().clone();
    drop(srv);
    serve_http(port, cfg).expect("the port is free");
}

/// An empty home folder for a test that runs the app. Other tests that read these variables wait.
pub(crate) fn home(name: &str) -> (std::sync::MutexGuard<'static, ()>, Notes) {
    let env = crate::scroll_tests::ENV.lock().unwrap_or_else(|e| e.into_inner());
    let dir = Notes::new(name, &[]);
    // SAFETY: the ENV lock keeps other tests that read these variables out.
    unsafe {
        std::env::set_var("HOME", &dir.0);
        std::env::set_var("XDG_CONFIG_HOME", dir.0.join("cfg"));
        std::env::set_var("XDG_DATA_HOME", dir.0.join("data"));
    }
    (env, dir)
}

pub(crate) fn app() -> rune::Runtime<crate::app::App> {
    rune::Runtime::new(crate::app::init(), crate::ui::view, (1280.0, 800.0), rune::Env { system_dark: false, scale: 1.0 })
}

/// After an update, the old Quire still has the port when the new one starts.
#[test]
fn the_server_starts_when_its_port_is_free_again() {
    let (_env, _home) = home("port");
    let old = std::net::TcpListener::bind(("127.0.0.1", 0)).unwrap();
    let port = old.local_addr().unwrap().port();
    let mut rt = app();
    rt.update(|s, tx| {
        let m = &mut s.settings_mut().mcp;
        (m.enabled, m.transport, m.port) = (true, "http".into(), port.to_string());
        s.poll(0.0, tx);
        assert!(s.mcp_http.is_none());
        assert!(s.mcp_http_error.as_ref().is_some_and(|e| e.contains(&format!("port {port}"))), "{:?}", s.mcp_http_error);
        // The switch, off and on again, tries the port at once.
        s.settings_mut().mcp.enabled = false;
        s.poll(1.0, tx);
        assert_eq!(s.mcp_http_error, None);
        s.settings_mut().mcp.enabled = true;
        s.poll(1.0, tx);
        assert!(s.mcp_http_error.is_some());
    });
    drop(old);
    rt.update(|s, tx| {
        s.poll(20.0, tx);
        assert!(s.mcp_http.as_ref().is_some_and(|srv| srv.port == port), "{:?}", s.mcp_http_error);
        assert_eq!(s.mcp_http_error, None);
    });
}

/// The app with the MCP page of Settings open, on a folder with these notes.
fn settings_page(notes: &Notes) -> rune::Runtime<crate::app::App> {
    let mut rt = app();
    rt.update(|s, tx| {
        s.open_vault(notes.0.clone(), tx);
        s.settings_mut().mcp = settings();
        (s.settings_open, s.set_sec) = (true, crate::app::Sec::Mcp);
    });
    for _ in 0..3 {
        rt.frame(1.0 / 60.0);
    }
    rt
}

fn press(rt: &mut rune::Runtime<crate::app::App>, key: &str) {
    let (x, y) = rt.find(key).unwrap_or_else(|| panic!("{key} is not there"));
    rt.pointer_move(x, y);
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(1.0 / 60.0);
}

/// Whether the checkbox with this name is on.
fn checked(tree: &Value, name: &str) -> Option<bool> {
    if tree["role"] == "check-box" && tree["name"] == name {
        return Some(tree["states"].as_array().is_some_and(|s| s.iter().any(|s| s == "checked")));
    }
    tree["children"].as_array()?.iter().find_map(|c| checked(c, name))
}

/// "Drafts" hides the folders in it too, so their lines show that.
#[test]
fn a_folder_in_a_hidden_folder_shows_as_hidden() {
    let (_env, _home) = home("chips");
    let notes = Notes::new("chips-notes", &[("A.md", ""), ("Drafts/B.md", ""), ("Drafts/Old/C.md", ""), ("Drafts two/D.md", "")]);
    let mut rt = settings_page(&notes);
    let shown = |rt: &rune::Runtime<crate::app::App>| ["Notes in the folder root", "Drafts", "Drafts/Old", "Drafts two"].map(|name| checked(&rt.accessibility_json(), name).expect(name));
    assert_eq!(shown(&rt), [true; 4]);
    let (x, y) = rt.find("set-scroll").unwrap();
    rt.pointer_move(x, y);
    rt.wheel(x, y, -2000.0);
    for _ in 0..60 {
        rt.frame(1.0 / 60.0);
    }
    let hidden = |rt: &mut rune::Runtime<crate::app::App>| {
        let mut h = Vec::new();
        rt.update(|s, _| h = s.settings().mcp.hidden.clone());
        h
    };
    press(&mut rt, "mf-1");
    assert_eq!(hidden(&mut rt), ["Drafts"]);
    assert_eq!(shown(&rt), [true, false, false, true]);
    // The folder inside has no choice of its own now.
    press(&mut rt, "mf-3");
    assert_eq!(hidden(&mut rt), ["Drafts"]);
    press(&mut rt, "mf-1");
    assert_eq!(hidden(&mut rt), [""; 0]);
    assert_eq!(shown(&rt), [true; 4]);
}

/// The text on the page that goes into an AI app.
fn configuration(tree: &Value) -> Option<Value> {
    match tree["name"].as_str().filter(|t| t.contains("mcpServers")) {
        Some(t) => serde_json::from_str(t).ok(),
        None => tree["children"].as_array()?.iter().find_map(configuration),
    }
}

#[test]
fn an_ai_app_can_read_the_copied_configuration() {
    let (_env, _home) = home("config");
    let notes = Notes::new("config-notater æøå", &[("A.md", "")]);
    let mut rt = settings_page(&notes);
    let server = |rt: &rune::Runtime<crate::app::App>| configuration(&rt.accessibility_json()).expect("no text to copy")["mcpServers"]["quire"].clone();
    assert_eq!(server(&rt)["args"], json!(["mcp", "--folder", notes.0]));
    rt.update(|s, _| {
        let m = &mut s.settings_mut().mcp;
        // The port 0 starts no server.
        (m.transport, m.port, m.token) = ("http".into(), "0".into(), "qk_test".into());
    });
    rt.frame(1.0 / 60.0);
    assert_eq!(server(&rt), json!({ "type": "http", "url": "http://127.0.0.1:0/mcp", "headers": { "Authorization": "Bearer qk_test" } }));
}

/// Quire has no prompt yet, so "Ask before changes" stops every change. The page says so.
#[test]
fn ask_before_changes_stops_a_change_and_says_so() {
    let (_env, _home) = home("ask");
    let notes = Notes::new("ask-notes", &[("A.md", "# A")]);
    let mut m = settings();
    m.confirm = true;
    let e = notes.call_with(m, "update_note", json!({ "path": "A.md", "content": "new" })).unwrap_err();
    assert!(e.contains("Ask before changes"), "{e}");
    assert_eq!(notes.read("A.md"), "# A");
    // Without the right to write there is no change to ask about, so the page has no such line.
    let mut rt = settings_page(&notes);
    for (access, shows) in [("read", false), ("write", true)] {
        rt.update(|s, _| s.settings_mut().mcp.access = access.into());
        rt.frame(1.0 / 60.0);
        assert_eq!(rt.accessibility_json().to_string().contains("While this is on, tools that write give an"), shows, "{access}");
    }
}

/// An AI app can make a note in new folders. Settings can hide each of them.
#[test]
fn the_folders_of_a_new_note_are_all_in_the_list() {
    let (_env, _home) = home("folders");
    let notes = Notes::new("folders-notes", &[("Drafts/A.md", "")]);
    let mut rt = app();
    rt.update(|s, tx| {
        s.open_vault(notes.0.clone(), tx);
        s.vault.as_mut().unwrap().files.insert("New/Deep/Møte.md".into(), String::new());
        assert_eq!(s.folder_list(), ["Drafts", "New", "New/Deep"]);
    });
}

#[test]
fn a_search_tells_when_it_leaves_matches_out() {
    let n = Notes::new("search", &[("Long.md", &"word word\n".repeat(8))]);
    let search = |q: &str| n.call("search_notes", json!({ "query": q })).unwrap();
    assert_eq!(search("word"), "Long.md\n  1: word word\n  2: word word\n  3: word word\n  4: word word\n  5: word word\n  These are 5 of 8 lines.\n");
    for i in 0..51 {
        n.put(&format!("Docs/{i:02}.md"), "one word");
    }
    let out = search("word");
    assert!(out.ends_with("Docs/48.md\n  1: one word\nThese are 50 of 52 notes. A longer query finds fewer notes.\n"), "{out}");
    assert_eq!(search("00"), "Docs/00.md\n");
    assert_eq!(search("nothing"), "No matches.");
}
