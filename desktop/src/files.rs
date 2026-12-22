//! The notes of a folder with their text, and what the panels work out from all of them: the
//! links to a note, the tags and a search. The panels ask each time the view runs, so a result
//! stays until a note changes.

use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap, btree_map};
use std::ops::Deref;
use std::rc::Rc;

use crate::md::{self, SearchResult};

/// Each note's path and its text. It reads as a map. A change goes through `insert` or `remove`,
/// which drop the results made from the old text, so no result can be stale.
#[derive(Default)]
pub struct Files {
    notes: BTreeMap<String, String>,
    kept: RefCell<Kept>,
}

/// Results made from the notes as they are now.
#[derive(Default)]
struct Kept {
    /// The links and the tags in each note. They stay when another note changes, so a key press
    /// reads one note again and not the whole folder.
    links: HashMap<String, Vec<String>>,
    tags: HashMap<String, Vec<String>>,
    /// The notes that link to the note with this path.
    linked_from: Option<(String, Rc<Vec<(String, usize)>>)>,
    all_tags: Option<Rc<Vec<(String, usize)>>>,
    /// The text of each note in lower case, while there is a search.
    lower: HashMap<String, String>,
    /// The last query and its results.
    found: Option<(String, Rc<Vec<SearchResult>>)>,
}

impl Deref for Files {
    type Target = BTreeMap<String, String>;
    fn deref(&self) -> &Self::Target {
        &self.notes
    }
}

impl std::fmt::Debug for Files {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.notes.fmt(f)
    }
}

impl Clone for Files {
    fn clone(&self) -> Self {
        self.notes.clone().into()
    }
}

impl From<BTreeMap<String, String>> for Files {
    fn from(notes: BTreeMap<String, String>) -> Self {
        Files { notes, kept: RefCell::default() }
    }
}

impl IntoIterator for Files {
    type Item = (String, String);
    type IntoIter = btree_map::IntoIter<String, String>;
    fn into_iter(self) -> Self::IntoIter {
        self.notes.into_iter()
    }
}

impl Files {
    pub fn insert(&mut self, path: String, text: String) -> Option<String> {
        self.changed(&path);
        self.notes.insert(path, text)
    }

    pub fn remove(&mut self, path: &str) -> Option<String> {
        self.changed(path);
        self.notes.remove(path)
    }

    /// Any note can change here, so nothing is kept.
    #[cfg(test)]
    pub fn iter_mut(&mut self) -> btree_map::IterMut<'_, String, String> {
        *self.kept.get_mut() = Kept::default();
        self.notes.iter_mut()
    }

    /// The text of the note at `path` changed, or the note came or went.
    fn changed(&mut self, path: &str) {
        let k = self.kept.get_mut();
        k.links.remove(path);
        k.tags.remove(path);
        k.lower.remove(path);
        k.all_tags = None;
        k.found = None;
        // A note's links to itself do not count, so its own text cannot change who links to it.
        k.linked_from.take_if(|(p, _)| p != path);
    }

    /// The tags in these notes, with the number of notes using each.
    pub fn tags(&self) -> Rc<Vec<(String, usize)>> {
        let k = &mut *self.kept.borrow_mut();
        if let Some(r) = &k.all_tags {
            return r.clone();
        }
        for (p, t) in &self.notes {
            if !k.tags.contains_key(p) {
                k.tags.insert(p.clone(), md::note_tags(t));
            }
        }
        let r = Rc::new(md::tags(k.tags.values()));
        k.all_tags = Some(r.clone());
        r
    }

    /// The notes that link to the note at `path`, with the number of links in each.
    pub fn backlinks(&self, path: &str) -> Rc<Vec<(String, usize)>> {
        let k = &mut *self.kept.borrow_mut();
        if let Some((_, r)) = k.linked_from.as_ref().filter(|(p, _)| p == path) {
            return r.clone();
        }
        for (p, t) in &self.notes {
            if !k.links.contains_key(p) {
                k.links.insert(p.clone(), md::note_links(t));
            }
        }
        let r = Rc::new(md::linked_from(self.notes.keys().filter_map(|p| Some((p, k.links.get(p)?))), path));
        k.linked_from = Some((path.to_string(), r.clone()));
        r
    }

    /// `md::search` in these notes. An empty query ends the search.
    pub fn search(&self, query: &str) -> Rc<Vec<SearchResult>> {
        let k = &mut *self.kept.borrow_mut();
        if query.is_empty() {
            (k.lower, k.found) = Default::default();
            return Rc::default();
        }
        if let Some((_, r)) = k.found.as_ref().filter(|(q, _)| q == query) {
            return r.clone();
        }
        #[cfg(test)]
        crate::speed_tests::ran("search");
        let ql = query.to_lowercase();
        let mut found = Vec::new();
        for (p, t) in &self.notes {
            if !k.lower.contains_key(p) {
                k.lower.insert(p.clone(), t.to_lowercase());
            }
            found.extend(md::search_note(p, t, &k.lower[p], &ql));
        }
        let r = Rc::new(md::by_rank(found));
        k.found = Some((query.to_string(), r.clone()));
        r
    }
}

#[cfg(test)]
impl Files {
    /// Compares each kept result with a new one, made from the notes as they are now.
    pub(crate) fn assert_not_stale(&self) {
        let new = self.clone();
        assert_eq!(self.tags(), new.tags(), "the tags");
        for q in ["å", "Hav", "[[å", "borte"] {
            assert_eq!(*self.search(q), md::search(self, q), "the search for {q}");
        }
        for p in self.keys() {
            assert_eq!(self.backlinks(p), new.backlinks(p), "the links to {p}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::speed_tests::runs;

    fn files(notes: &[(&str, &str)]) -> Files {
        notes.iter().map(|(p, t)| (p.to_string(), t.to_string())).collect::<BTreeMap<_, _>>().into()
    }

    #[test]
    fn kept_results_follow_each_change() {
        let texts = ["", "[[Å]] og [[å|igjen]], #hav", "[[Mappe/Ø]] #hav #skog/lys", "`[[Å]]` ```\n#nei\n``` #ja", "[[borte]] [[Ø]] 🙂 #Hav"];
        let paths = ["Å.md", "Mappe/Ø.md", "Mappe/Å.md", "Borte.md", "Notat.md"];
        let mut f = files(&[("Å.md", texts[1]), ("Mappe/Ø.md", texts[2])]);
        // A fixed sequence that looks random: the same changes on each run.
        let mut n: usize = 7;
        let mut next = |of: usize| {
            n = (n * 1_103_515_245 + 12_345) % (1 << 31);
            (n >> 8) % of
        };
        for _ in 0..400 {
            let (p, t) = (paths[next(paths.len())], texts[next(texts.len())]);
            match next(6) {
                0 => _ = f.remove(p),
                1 => {
                    for (_, x) in f.iter_mut() {
                        *x = x.replace("[[Ø]]", "[[Å]]");
                    }
                }
                // Asks for one result before the change, so that it is the one that is kept.
                2 => _ = (f.backlinks(p), f.search("å")),
                _ => _ = f.insert(p.to_string(), t.to_string()),
            }
            f.assert_not_stale();
        }
    }

    #[test]
    fn a_change_reads_only_the_changed_note() {
        let mut f = files(&[("A.md", "[[B]] #x"), ("B.md", "[[A]] #x"), ("C.md", "[[A]] #y")]);
        assert!(Rc::ptr_eq(&f.search("a"), &f.search("a")), "the same search in the same notes");
        let read = |f: &Files| {
            let before = (runs("note_links"), runs("note_tags"));
            _ = (f.backlinks("A.md"), f.tags());
            (runs("note_links") - before.0, runs("note_tags") - before.1)
        };
        assert_eq!(read(&f), (3, 3));
        assert_eq!(read(&f), (0, 0), "the same notes");
        f.insert("B.md".into(), "[[A]] [[A]] #x".into());
        assert_eq!(read(&f), (1, 1), "one note changed");
        assert_eq!(*f.backlinks("A.md"), [("B.md".to_string(), 2), ("C.md".to_string(), 1)]);
        // The open note changes with each key, and its own text cannot change who links to it.
        f.insert("A.md".into(), "[[B]] #x and more".into());
        assert_eq!(read(&f), (0, 1), "the note that the links go to");
    }
}
