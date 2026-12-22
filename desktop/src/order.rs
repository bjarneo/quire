//! The order of names in a list, as a reader expects it: "école" is beside "Ecole", and not after
//! "zoo". The design uses `localeCompare` for this, and the Android app the collator of the phone.

use std::cmp::Reverse;
use std::sync::OnceLock;

/// The signs that come before the digits, in the order of the Unicode collation.
const SIGNS: &str = " _-,;:!?.'\"()[]{}@*/\\&#%`^+<=>|~$";

/// Sorts a name. Signs come first, then digits, then letters. An accent counts only when all the
/// letters are the same, and the case of a letter only after that.
pub fn key(name: &str) -> impl Ord + use<> {
    static LATE: OnceLock<&str> = OnceLock::new();
    let late = LATE.get_or_init(|| {
        let set = ["LC_ALL", "LC_COLLATE", "LANG"].iter().filter_map(|k| std::env::var(k).ok()).find(|v| !v.is_empty());
        late_letters(&set.unwrap_or_default())
    });
    key_in(late, name)
}

/// The letters that a language puts after z, in their order.
fn late_letters(language: &str) -> &'static str {
    match language.split(['_', '-', '.', '@']).next() {
        Some("nb" | "nn" | "no" | "da") => "æøå",
        Some("sv" | "fi") => "åäö",
        _ => "",
    }
}

fn key_in(late: &str, name: &str) -> impl Ord + use<> {
    let nfd = icu_normalizer::DecomposingNormalizerBorrowed::new_nfd();
    let lower = name.to_lowercase();
    let mut letters: Vec<u32> = Vec::with_capacity(lower.len());
    for c in lower.chars() {
        if let Some(i) = SIGNS.find(c) {
            letters.push(i as u32);
        } else if let Some(i) = late.chars().position(|l| l == c) {
            letters.push('z' as u32 + 1 + i as u32);
        } else {
            // A letter with an accent becomes the letter and its accent, which does not count here.
            for d in nfd.normalize_iter(std::iter::once(c)).filter(|d| !('\u{300}'..='\u{36f}').contains(d)) {
                match d {
                    'æ' => letters.extend(['a' as u32, 'e' as u32]),
                    'œ' => letters.extend(['o' as u32, 'e' as u32]),
                    'ß' => letters.extend(['s' as u32; 2]),
                    'ø' => letters.push('o' as u32),
                    'đ' | 'ð' => letters.push('d' as u32),
                    'ł' => letters.push('l' as u32),
                    _ => letters.push(d as u32),
                }
            }
        }
    }
    (letters, lower, Reverse(name.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sorted(language: &str, names: &str) -> String {
        let mut v: Vec<&str> = names.split(", ").collect();
        v.sort_by_cached_key(|n| key_in(late_letters(language), n));
        v.join(", ")
    }

    #[test]
    fn names_sort_as_a_reader_expects() {
        let names = "zoo, école, Ideas, Ecole, 2026, _index, ideas, edge, A note, A-note, Łódź, lodge";
        assert_eq!(sorted("en_US.UTF-8", names), "_index, 2026, A note, A-note, Ecole, école, edge, ideas, Ideas, lodge, Łódź, zoo");
    }

    #[test]
    fn a_language_can_put_letters_after_z() {
        let names = "Østers, Ås, Zebra, Ærlig, Olav, Arne";
        assert_eq!(sorted("nb_NO.UTF-8", names), "Arne, Olav, Zebra, Ærlig, Østers, Ås");
        assert_eq!(sorted("en", names), "Ærlig, Arne, Ås, Olav, Østers, Zebra");
        assert_eq!(sorted("sv_SE", "Öl, Zon, Äpple, Ål"), "Zon, Ål, Äpple, Öl");
    }
}
