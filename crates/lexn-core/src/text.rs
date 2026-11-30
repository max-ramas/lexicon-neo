//! Text-level helpers shared by the codecs, search and session storage.

use std::ops::Range;

/// Byte encoding of a `.lex` file. Plain text files are always UTF-8.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum LexEncoding {
    /// DOS Cyrillic (classic Lexicon documents).
    #[default]
    Cp866,
    /// Windows-1251.
    Windows1251,
    /// Modern UTF-8 `.lex`.
    Utf8,
}

impl LexEncoding {
    pub const ALL: [LexEncoding; 3] = [Self::Cp866, Self::Windows1251, Self::Utf8];

    pub fn parse(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "cp866" | "866" | "dos" => Some(Self::Cp866),
            "cp1251" | "windows-1251" | "1251" => Some(Self::Windows1251),
            "utf8" | "utf-8" => Some(Self::Utf8),
            _ => None,
        }
    }

    /// Stable id used by the CLI, pick lists and recovery files.
    pub fn id(self) -> &'static str {
        match self {
            Self::Cp866 => "cp866",
            Self::Windows1251 => "cp1251",
            Self::Utf8 => "utf8",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Cp866 => "CP866 (DOS)",
            Self::Windows1251 => "Windows-1251",
            Self::Utf8 => "UTF-8",
        }
    }
}

/// FNV-1a: a small hash that stays the same across builds (file names, change detection).
pub fn stable_hash(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf2_9ce4_8422_2325, |hash, b| {
        (hash ^ u64::from(*b)).wrapping_mul(0x0000_0100_0000_01b3)
    })
}

/// Length of the match of `needle` (already lowercased) at the start of `hay`.
fn match_len_ci(hay: &str, needle: &[char]) -> Option<usize> {
    let mut wanted = needle.iter();
    let mut next = wanted.next()?;
    for (at, c) in hay.char_indices() {
        let mut lower = c.to_lowercase().peekable();
        while let Some(l) = lower.next() {
            if l != *next {
                return None;
            }
            match wanted.next() {
                Some(n) => next = n,
                // A match may not end inside a multi-char lowercase expansion.
                None if lower.peek().is_none() => return Some(at + c.len_utf8()),
                None => return None,
            }
        }
    }
    None
}

/// First case-insensitive (Unicode) match at or after the char boundary `from`.
pub fn find_ci(hay: &str, needle: &str, from: usize) -> Option<Range<usize>> {
    let needle: Vec<char> = needle.chars().flat_map(char::to_lowercase).collect();
    hay.get(from..)?.char_indices().find_map(|(at, _)| {
        let start = from + at;
        match_len_ci(&hay[start..], &needle).map(|len| start..start + len)
    })
}

/// Case-insensitive (Unicode) replace; returns `(new_text, replacements)`.
pub fn replace_ci(hay: &str, needle: &str, repl: &str) -> (String, usize) {
    let mut out = String::with_capacity(hay.len());
    let mut done = 0;
    let mut count = 0;
    while let Some(found) = find_ci(hay, needle, done) {
        out.push_str(&hay[done..found.start]);
        out.push_str(repl);
        done = found.end;
        count += 1;
    }
    out.push_str(&hay[done..]);
    (out, count)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn search_folds_cyrillic_and_ascii() {
        assert_eq!(find_ci("Мир и МИР", "мир", 0), Some(0..6));
        assert_eq!(find_ci("Мир и МИР", "мир", 6).map(|r| r.start), Some(10));
        assert_eq!(
            replace_ci("Да, ДА и da", "да", "нет"),
            ("нет, нет и da".into(), 2)
        );
        assert_eq!(replace_ci("abc", "", "x"), ("abc".into(), 0));
        assert_eq!(find_ci("abc", "abcd", 0), None);
    }

    #[test]
    fn expanding_lowercase_never_splits_a_char() {
        assert_eq!(find_ci("İ", "i", 0), None);
        assert_eq!(find_ci("İ", "İ", 0), Some(0..2));
    }

    #[test]
    fn encoding_ids_round_trip() {
        for enc in LexEncoding::ALL {
            assert_eq!(LexEncoding::parse(enc.id()), Some(enc));
        }
        assert_eq!(stable_hash(b""), 0xcbf2_9ce4_8422_2325);
    }
}
