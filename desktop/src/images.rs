//! Images in notes: where an image's file is, the web images the preview downloads, and the
//! images you insert, paste or drop into a note. Inserted images go to `attachments/` in the
//! notes folder, and the note links them with a path relative to its own folder.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use rune::{FileDialogOptions, Tx};

use crate::app::App;
use crate::md::{self, Img};

/// The folder inside the notes folder that takes inserted images.
pub const ATTACHMENTS: &str = "attachments";
/// Larger files neither insert nor sync.
pub const MAX_BYTES: u64 = 50 * 1024 * 1024;

/// Where an image's pixels come from.
pub enum Source {
    File(PathBuf),
    Url(String),
    /// No file at the path the note gives.
    Missing(String),
}

/// A web image: on its way, here, or failed.
#[derive(Clone)]
pub enum Remote {
    Loading,
    Ready(Picture),
    Failed(String),
}

/// An image, and how many of its pixels make one point of its own size.
#[derive(Clone)]
pub struct Picture {
    pub image: rune::Image,
    density: f32,
}

impl Picture {
    /// The framework draws an SVG at twice its own size, so that it is sharp on a dense screen.
    fn load(cache: &rune::ImageCache, bytes: Vec<u8>) -> Picture {
        if is_svg(&bytes) {
            return Picture { image: cache.load(alone(&bytes)), density: 2.0 };
        }
        Picture { image: cache.load(bytes), density: 1.0 }
    }

    /// The own width of the image in points. None until it has loaded.
    pub fn width(&self) -> Option<f32> {
        self.image.size().map(|[w, _]| w as f32 / self.density)
    }
}

/// Gzip as in SVGZ, or markup. No other image format starts with these bytes.
fn is_svg(bytes: &[u8]) -> bool {
    let text = bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(bytes);
    bytes.starts_with(&[0x1f, 0x8b]) || text.iter().find(|b| !b.is_ascii_whitespace()) == Some(&b'<')
}

/// An SVG without the files that it names. The framework reads each of them, also a device such
/// as `/dev/zero` that has no end. As in a browser, a link to a part of the drawing or to `data:`
/// stays. A compressed SVG is not text, and it does not show.
fn alone(svg: &[u8]) -> Vec<u8> {
    let Ok(mut rest) = std::str::from_utf8(svg) else { return Vec::new() };
    let mut out = String::with_capacity(rest.len());
    while let Some(i) = rest.find("href") {
        let (name, after) = rest.split_at(i + 4);
        out.push_str(name);
        rest = after;
        let Some(value) = after.trim_start().strip_prefix('=').map(str::trim_start) else { continue };
        let Some(quote) = value.chars().next().filter(|c| matches!(c, '"' | '\'')) else { continue };
        let Some((link, end)) = value[1..].split_once(quote) else { continue };
        let link = link.trim_start();
        let data = link.contains(',') && link.get(..5).is_some_and(|s| s.eq_ignore_ascii_case("data:"));
        if !data && !link.starts_with('#') {
            out.push_str("=\"\"");
            rest = end;
        }
    }
    out.push_str(rest);
    out.into_bytes()
}

/// The bytes of an SVG file. The framework also draws an SVG that has the name of another format.
fn svg_file(path: &Path) -> Option<Vec<u8>> {
    use std::io::Read;
    let mut file = std::fs::File::open(path).ok()?;
    let mut bytes = Vec::new();
    file.by_ref().take(1024).read_to_end(&mut bytes).ok()?;
    let named = path.extension().is_some_and(|e| e.eq_ignore_ascii_case("svg"));
    if !named && !is_svg(&bytes) && !bytes.iter().all(u8::is_ascii_whitespace) {
        return None;
    }
    file.read_to_end(&mut bytes).ok()?;
    Some(bytes)
}

/// The image cache and the web images, made when the app gets its waker.
#[derive(Default)]
pub struct Images {
    pub cache: Option<Arc<rune::ImageCache>>,
    remote: Arc<Mutex<HashMap<String, Remote>>>,
    waker: Option<rune::Waker>,
    /// The image files in the open notes folder, for `![[name]]` embeds. Made on first use.
    index: std::cell::RefCell<Option<Vec<String>>>,
    /// Handles of the files the preview shows, by path and file time. The cache frees an image
    /// when its last handle drops, so these keep a loading image alive between frames.
    files: std::cell::RefCell<HashMap<(PathBuf, u128), Picture>>,
    /// How many kept images had loaded at the last poll.
    done: std::cell::Cell<usize>,
}

impl Images {
    pub fn start(&mut self, waker: rune::Waker) {
        self.cache = Some(Arc::new(rune::ImageCache::new(waker.clone())));
        self.waker = Some(waker);
    }

    /// An image file, loaded once and kept while the preview shows it. A file that changed on
    /// disk loads again.
    pub fn file(&self, path: &Path) -> Option<Picture> {
        let cache = self.cache.as_ref()?;
        let t = std::fs::metadata(path).and_then(|m| m.modified()).ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map_or(0, |d| d.as_nanos());
        let mut files = self.files.borrow_mut();
        if files.len() > 96 {
            files.clear();
        }
        let load = || match svg_file(path) {
            Some(bytes) => Picture::load(cache, bytes),
            None => Picture { image: cache.file(path, 1200.0, crate::theme::scale()), density: 1.0 },
        };
        Some(files.entry((path.to_path_buf(), t)).or_insert_with(load).clone())
    }

    /// True when an image loaded since the last call, so the view runs again with its size.
    pub fn poll(&self) -> bool {
        let n = self.files.borrow().values().filter(|i| i.image.is_ready()).count()
            + self.remote.lock().unwrap_or_else(std::sync::PoisonError::into_inner).values().filter(|r| !matches!(r, Remote::Loading)).count();
        let changed = n != self.done.get();
        self.done.set(n);
        changed
    }

    /// The folder's image files changed: the next embed lookup lists them again.
    pub fn forget_index(&self) {
        *self.index.borrow_mut() = None;
    }

    /// A web image, downloaded once on another thread. Later calls get it from memory.
    pub fn remote(&self, url: &str) -> Remote {
        let mut map = self.remote.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        if let Some(r) = map.get(url) {
            return r.clone();
        }
        let Some(cache) = self.cache.clone() else { return Remote::Failed("No image cache.".into()) };
        map.insert(url.to_string(), Remote::Loading);
        let (slot, waker, url2) = (self.remote.clone(), self.waker.clone(), url.to_string());
        let _ = std::thread::Builder::new().name("quire-image".into()).spawn(move || {
            let got = fetch(&url2).map(|bytes| Picture::load(&cache, bytes));
            let r = match got {
                Ok(img) => Remote::Ready(img),
                Err(e) => Remote::Failed(e),
            };
            slot.lock().unwrap_or_else(std::sync::PoisonError::into_inner).insert(url2, r);
            if let Some(w) = waker {
                w();
            }
        });
        Remote::Loading
    }
}

fn fetch(url: &str) -> Result<Vec<u8>, String> {
    use std::io::Read;
    let agent = ureq::AgentBuilder::new().timeout_connect(std::time::Duration::from_secs(10)).timeout(std::time::Duration::from_secs(30)).build();
    let resp = agent.get(url).call().map_err(|e| e.to_string())?;
    let mut out = Vec::new();
    resp.into_reader().take(MAX_BYTES).read_to_end(&mut out).map_err(|e| e.to_string())?;
    Ok(out)
}

/// Every image file under `root`, as paths relative to it. Hidden folders stay out.
pub fn list(root: &Path) -> Vec<String> {
    let mut out = Vec::new();
    let mut stack = vec![(root.to_path_buf(), String::new())];
    while let Some((dir, rel)) = stack.pop() {
        let Ok(rd) = std::fs::read_dir(&dir) else { continue };
        for e in rd.flatten() {
            let name = e.file_name().to_string_lossy().into_owned();
            if name.starts_with('.') || name == "node_modules" {
                continue;
            }
            let child = if rel.is_empty() { name.clone() } else { format!("{rel}/{name}") };
            match e.file_type() {
                Ok(t) if t.is_dir() => stack.push((e.path(), child)),
                Ok(t) if t.is_file() && md::is_image(&name) => out.push(child),
                _ => {}
            }
        }
    }
    out.sort();
    out
}

/// An image outside the notes folder, by its absolute path. A device such as `/dev/zero` has no
/// end, and the files in `/proc` give no size, so only a file with a size counts.
fn outside(path: &str) -> Source {
    let p = PathBuf::from(path);
    if p.metadata().is_ok_and(|m| m.is_file() && m.len() > 0) { Source::File(p) } else { Source::Missing(path.to_string()) }
}

/// `name` with a number before the extension until no file in `dir` has it.
fn unique(dir: &Path, name: &str) -> String {
    let (stem, ext) = name.rsplit_once('.').map_or((name, ""), |(s, e)| (s, e));
    let mut n = 1;
    loop {
        let cand = match (n, ext.is_empty()) {
            (1, true) => stem.to_string(),
            (1, false) => format!("{stem}.{ext}"),
            (_, true) => format!("{stem} {n}"),
            (_, false) => format!("{stem} {n}.{ext}"),
        };
        if !dir.join(&cand).exists() {
            return cand;
        }
        n += 1;
    }
}

/// The image file that the path `src` means in a note in the folder `dir`: relative to the
/// note, as Markdown means it, then relative to the notes folder.
pub fn find(root: &Path, dir: &str, src: &str) -> Option<String> {
    [dir, ""].iter().filter_map(|base| md::resolve(base, src)).find(|rel| root.join(rel).is_file())
}

/// The text of a note that moves from the folder `from` to `to`. A relative image path that
/// does not find its image from there changes.
pub fn move_note(root: &Path, text: &str, from: &str, to: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut done = 0;
    for (at, _) in text.match_indices("![") {
        let Some((img, used)) = (at >= done).then(|| md::image_at(&text[at..])).flatten().filter(|(i, _)| !i.embed) else { continue };
        let Some(file) = find(root, from, &img.src) else { continue };
        if find(root, to, &img.src).as_ref() == Some(&file) || md::in_code(text, at) {
            continue;
        }
        // The alt text and the title stay as they are.
        let raw = at + 2 + img.alt.len() + 2..at + used - 1;
        let title = text[raw.clone()].find(" \"").map_or(raw.end, |i| raw.start + i);
        out.push_str(&text[done..raw.start]);
        out.push_str(&md::link_path(&md::relative(to, &file)));
        done = if text[raw.clone()].trim_start().starts_with('<') { raw.end } else { title };
    }
    out.push_str(&text[done..]);
    out
}

impl App {
    /// Where the pixels of an image in the active note come from.
    pub fn image_source(&self, img: &Img) -> Source {
        let src = img.src.trim();
        if src.starts_with("http://") || src.starts_with("https://") {
            return Source::Url(src.to_string());
        }
        let Some(v) = &self.vault else { return Source::Missing(src.to_string()) };
        let dir = self.active.as_deref().map_or("", md::dir);
        if img.embed {
            let mut idx = self.images.index.borrow_mut();
            let all = idx.get_or_insert_with(|| list(&v.path));
            let want = src.to_lowercase();
            let name = want.rsplit('/').next().unwrap_or(&want).to_string();
            // The exact path first, then the same name in the note's folder, then anywhere.
            let hit = all
                .iter()
                .find(|p| p.to_lowercase() == want)
                .or_else(|| all.iter().find(|p| md::dir(p) == dir && p.to_lowercase().ends_with(&name)))
                .or_else(|| all.iter().find(|p| p.rsplit('/').next().is_some_and(|n| n.to_lowercase() == name)));
            return hit.map_or_else(|| Source::Missing(src.to_string()), |p| Source::File(v.path.join(p)));
        }
        if let Some(p) = src.strip_prefix("file://") {
            return outside(p);
        }
        if Path::new(src).is_absolute() {
            return outside(src);
        }
        find(&v.path, dir, src).map_or_else(|| Source::Missing(src.to_string()), |rel| Source::File(v.path.join(rel)))
    }

    /// Links image files at the caret of the active note. Files from outside the notes folder
    /// are copied into `attachments/` first. False when none of the files is an image.
    pub fn insert_images(&mut self, paths: &[PathBuf], tx: &mut Tx) -> bool {
        let Some(root) = self.vault.as_ref().map(|v| v.path.clone()) else { return false };
        if self.active.is_none() {
            self.notice = Some("Open a note first, then add the image to it.".into());
            return false;
        }
        if self.active.as_deref().is_some_and(|a| self.note_locked(a)) {
            self.notice = Some("Unlock the note first, then add the image to it.".into());
            return false;
        }
        let images: Vec<&PathBuf> = paths.iter().filter(|p| md::is_image(&p.to_string_lossy())).collect();
        if images.is_empty() {
            if !paths.is_empty() {
                self.notice = Some("Only images can go into a note: PNG, JPEG, GIF, WebP, BMP, SVG or AVIF.".into());
            }
            return false;
        }
        let mut rels = Vec::new();
        for p in images {
            let inside = p.canonicalize().ok().zip(root.canonicalize().ok()).and_then(|(p, r)| p.strip_prefix(&r).ok().map(Path::to_path_buf));
            let rel = match inside {
                Some(r) if !r.components().any(|c| c.as_os_str().to_string_lossy().starts_with('.')) => r.to_string_lossy().replace('\\', "/"),
                _ => {
                    if std::fs::metadata(p).map_or(0, |m| m.len()) > MAX_BYTES {
                        self.notice = Some(format!("{} is larger than 50 MB, so Quire did not add it.", p.file_name().map_or_else(String::new, |n| n.to_string_lossy().into_owned())));
                        continue;
                    }
                    let dir = root.join(ATTACHMENTS);
                    let name = p.file_name().map_or_else(|| "image.png".to_string(), |n| n.to_string_lossy().into_owned());
                    let name = unique(&dir, &name);
                    if let Err(e) = std::fs::create_dir_all(&dir).and_then(|_| std::fs::copy(p, dir.join(&name))) {
                        self.notice = Some(format!("Could not copy {name}: {e}"));
                        continue;
                    }
                    format!("{ATTACHMENTS}/{name}")
                }
            };
            rels.push(rel);
        }
        self.link_images(&rels, tx)
    }

    /// Saves pasted PNG bytes into `attachments/` and links them at the caret.
    pub fn paste_image(&mut self, png: &[u8], tx: &mut Tx) -> bool {
        let Some(root) = self.vault.as_ref().map(|v| v.path.clone()) else { return false };
        if self.active.is_none() {
            return false;
        }
        let ms = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis() as i64);
        let t = rune::LocalTime::at(ms);
        let name = format!("Pasted image {:04}-{:02}-{:02} {:02}.{:02}.{:02}.png", t.year, t.month, t.day, t.hour, t.minute, t.second);
        let dir = root.join(ATTACHMENTS);
        let name = unique(&dir, &name);
        if let Err(e) = std::fs::create_dir_all(&dir).and_then(|_| crate::vault::write_atomic(&dir.join(&name), png)) {
            self.notice = Some(format!("Could not save the pasted image: {e}"));
            return false;
        }
        self.link_images(&[format!("{ATTACHMENTS}/{name}")], tx)
    }

    /// A paste into the editor:
    /// - Image files and a copied image become links.
    /// - Formatted text from a web page or a document goes in as Markdown.
    /// - A web address pasted over selected text links that text.
    ///
    /// Other pastes, and every paste inside a code block, go to the text field as usual.
    pub fn paste_content(&mut self, content: &rune::ClipboardContent, tx: &mut Tx) -> bool {
        if content.files().iter().any(|f| md::is_image(&f.to_string_lossy())) {
            return self.insert_images(content.files(), tx);
        }
        if let Some(img) = content.image().filter(|_| content.text().trim().is_empty()) {
            return self.paste_image(img.png(), tx);
        }
        let e = self.cur_edit();
        let (a, b) = (e.anchor.min(e.focus), e.anchor.max(e.focus).min(e.text.len()));
        if md::in_code(&e.text, a) {
            return false;
        }
        let insert = if let Some(html) = content.html().filter(|h| crate::html2md::has_formatting(h)) {
            crate::html2md::convert(html)
        } else {
            let url = content.text().trim();
            let sel = &e.text[a..b];
            if !is_web_address(url) || a == b || sel.contains('\n') || is_web_address(sel.trim()) {
                return false;
            }
            format!("[{sel}]({url})")
        };
        if insert.trim().is_empty() {
            return false;
        }
        self.cur_edit().paste(&insert);
        self.after_edit();
        self.focus_editor(tx);
        true
    }

    /// Asks for an image file, then links it in the active note.
    pub fn pick_image(&mut self, tx: &mut Tx) {
        if self.active.is_none() {
            return;
        }
        let options = FileDialogOptions { title: "Insert an image".into(), directory: Some(crate::store::documents_dir()), ..Default::default() }.filter("Images", &md::IMAGE_EXT);
        tx.open_file(options, |s: &mut App, result, tx| match result {
            Ok(Some(path)) => {
                s.insert_images(&[path], tx);
            }
            Ok(None) => {}
            Err(e) => s.notice = Some(format!("Could not show the file picker: {e}")),
        });
    }

    /// Writes `![name](path)` lines at the caret, each on a line of its own.
    fn link_images(&mut self, rels: &[String], tx: &mut Tx) -> bool {
        if rels.is_empty() {
            return false;
        }
        let dir = self.active.as_deref().map_or("", md::dir).to_string();
        let lines: Vec<String> = rels
            .iter()
            .map(|r| {
                let file = r.rsplit('/').next().unwrap_or(r);
                let alt = file.rsplit_once('.').map_or(file, |(b, _)| b);
                format!("![{}]({})", alt.replace(['[', ']'], ""), md::link_path(&md::relative(&dir, r)))
            })
            .collect();
        let e = self.cur_edit();
        let caret = e.focus.min(e.text.len());
        let before = e.text[..caret].chars().last();
        let after = e.text[caret..].chars().next();
        let mut s = String::new();
        if before.is_some_and(|c| c != '\n') {
            s.push('\n');
        }
        s.push_str(&lines.join("\n"));
        if after.is_none_or(|c| c != '\n') {
            s.push('\n');
        }
        e.paste(&s);
        self.after_edit();
        self.images.forget_index();
        self.focus_editor(tx);
        true
    }
}

/// One web address and nothing else.
fn is_web_address(s: &str) -> bool {
    (s.starts_with("https://") || s.starts_with("http://")) && s.len() > 8 && !s.chars().any(char::is_whitespace)
}

#[cfg(test)]
mod paste_tests {
    use super::*;

    #[test]
    fn an_svg_has_its_own_size() {
        let cache = rune::ImageCache::new(Arc::new(|| {}));
        let svg = r#"<svg xmlns="http://www.w3.org/2000/svg" width="120" height="40"><rect width="120" height="40" fill="red"/></svg>"#;
        for text in [svg.to_string(), format!("\u{feff}\n{svg}")] {
            let p = Picture::load(&cache, text.into_bytes());
            assert!(p.image.wait().is_ok());
            assert_eq!(p.width(), Some(120.0));
        }
        assert!(!is_svg(b"\x89PNG\r\n\x1a\n"));
    }

    #[test]
    fn code_blocks_and_addresses() {
        let t = "a\n```\ncode\n```\nb";
        assert!(!md::in_code(t, 1));
        assert!(md::in_code(t, t.find("code").unwrap()));
        assert!(!md::in_code(t, t.len()));
        // A line of three marks inside a block of four is code.
        let t = "````\n```\nx\n````\ny";
        assert!(md::in_code(t, t.find('x').unwrap()));
        assert!(!md::in_code(t, t.find('y').unwrap()));
        assert!(is_web_address("https://example.com/a?b=c"));
        assert!(!is_web_address("https://example.com and more"));
        assert!(!is_web_address("example.com"));
    }
}

#[cfg(test)]
mod outside_tests {
    use super::*;

    #[test]
    fn only_a_file_with_a_size_is_an_image() {
        let dir = std::env::temp_dir().join(format!("quire-outside-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("bær.png"), "x").unwrap();
        std::fs::write(dir.join("empty.png"), "").unwrap();
        let found = |p: &str| matches!(outside(p), Source::File(_));
        let at = |name: &str| dir.join(name).to_string_lossy().into_owned();
        assert!(found(&at("bær.png")));
        for p in ["/dev/zero", "/dev/stdin", &at("empty.png"), &at("gone.png"), &at("")] {
            assert!(!found(p), "{p}");
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn an_svg_reads_no_other_file() {
        let own = |svg: &str| String::from_utf8(alone(svg.as_bytes())).unwrap();
        for link in ["/dev/zero", "\n /dev/zero", "bær.png", "file:///dev/zero", "&x;", "data:/../dev/zero", ""] {
            assert_eq!(own(&format!("<image href=\"{link}\" width=\"1\"/>")), "<image href=\"\" width=\"1\"/>", "{link}");
            assert_eq!(own(&format!("<image x:href\t=\n'{link}'/><use href='#a'/>")), "<image x:href=\"\"/><use href='#a'/>", "{link}");
        }
        for svg in ["<use href=\"#æ\"/>", "<image href = ' data:image/png;base64,AA=='/>", "<text>href, href=1, href=\"</text>"] {
            assert_eq!(own(svg), svg);
        }
        assert_eq!(alone(&[0x1f, 0x8b, 8]), b"", "a compressed SVG can hide a name");
    }

    #[test]
    fn an_svg_is_found_by_its_text() {
        let dir = std::env::temp_dir().join(format!("quire-svgfile-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = |name: &str, text: &str| {
            std::fs::write(dir.join(name), text).unwrap();
            svg_file(&dir.join(name)).map(|b| b.len())
        };
        let late = format!("{}<svg/>", " ".repeat(5000));
        assert_eq!((file("a.svg", "<svg/>"), file("b.png", "<svg/>"), file("c.png", &late)), (Some(6), Some(6), Some(5006)));
        assert_eq!((file("d.png", "\u{89}PNG"), file("e.SVG", "\u{89}PNG")), (None, Some(5)));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
