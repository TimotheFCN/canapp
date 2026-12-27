//! Turning names into comparable keys, in any alphabet.

use unicode_normalization::{UnicodeNormalization, char::is_combining_mark};

/// Accents are optional spelling in these scripts; elsewhere (Devanagari,
/// Thai...) a combining mark is part of the word and must stay.
fn accents_are_optional(base: char) -> bool {
    matches!(base as u32, 0..=0x06FF | 0x1E00..=0x1FFF)
}

/// Scripts written without spaces: each character stands for a word.
fn is_unspaced(c: char) -> bool {
    matches!(c as u32, 0x3040..=0x30FF | 0x3400..=0x4DBF | 0x4E00..=0x9FFF | 0xF900..=0xFAFF)
}

/// A full-text search of a key: every word must be there, and each may be the
/// start of a longer one.
pub fn query(key: &str) -> String {
    key.split_whitespace().map(|w| format!("\"{w}\"*")).collect::<Vec<_>>().join(" ")
}

/// Lowercase words separated by one space, without accents or punctuation.
/// "+" is kept as a word because it distinguishes names ("Ciné+").
pub fn key(name: &str) -> String {
    let mut spaced = String::with_capacity(name.len());
    let mut base = ' ';
    for c in name.nfkd() {
        if is_combining_mark(c) {
            if !accents_are_optional(base) {
                spaced.push(c);
            }
            continue;
        }
        base = c;
        match c {
            '+' => spaced.push_str(" plus "),
            'œ' | 'Œ' => spaced.push_str("oe"),
            'æ' | 'Æ' => spaced.push_str("ae"),
            'ß' => spaced.push_str("ss"),
            'ø' | 'Ø' => spaced.push('o'),
            'ł' | 'Ł' => spaced.push('l'),
            'đ' | 'Đ' => spaced.push('d'),
            'ı' => spaced.push('i'),
            c if is_unspaced(c) => spaced.extend([' ', c, ' ']),
            c if c.is_alphanumeric() => spaced.extend(c.to_lowercase()),
            _ => spaced.push(' '),
        }
    }
    let words: Vec<&str> = spaced.split_whitespace().collect();
    // Lowercasing can introduce marks ("İ"), so compose at the very end.
    words.join(" ").nfc().collect()
}

fn numbers(key: &str) -> Vec<&str> {
    key.split(' ').filter(|w| w.chars().all(|c| c.is_numeric())).collect()
}

/// The same name up to a typo. "Alien" and "Alien 2" are not.
pub fn nearly_equal(a: &str, b: &str) -> bool {
    a == b || (numbers(a) == numbers(b) && strsim::normalized_levenshtein(a, b) >= 0.9)
}

/// Plausibly two spellings of one title: a typo, or one with a subtitle.
pub fn similar(a: &str, b: &str) -> bool {
    if nearly_equal(a, b) {
        return true;
    }
    if numbers(a) != numbers(b) {
        return false;
    }
    let (short, long) = if a.len() <= b.len() { (a, b) } else { (b, a) };
    let words: Vec<&str> = long.split(' ').collect();
    (!short.is_empty() && short.split(' ').all(|w| words.contains(&w))) || strsim::normalized_levenshtein(a, b) >= 0.8
}
