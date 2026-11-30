//! Lightweight wiki helpers: `[[wikilinks]]` and `#tags`.

use std::ops::Range;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WikiLink {
    /// Target note / path fragment inside `[[…]]`.
    pub target: String,
    /// Optional display label `[[target|label]]`.
    pub label: Option<String>,
    /// Byte range of the full `[[…]]` in the source text.
    pub range: Range<usize>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tag {
    pub name: String,
    pub range: Range<usize>,
}

/// Scan `text` for `[[target]]` / `[[target|label]]`.
pub fn find_wikilinks(text: &str) -> Vec<WikiLink> {
    let bytes = text.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i + 1 < bytes.len() {
        if bytes[i] == b'[' && bytes[i + 1] == b'[' {
            let start = i;
            i += 2;
            let content_start = i;
            while i + 1 < bytes.len() {
                if bytes[i] == b']' && bytes[i + 1] == b']' {
                    let content = &text[content_start..i];
                    let (target, label) = match content.split_once('|') {
                        Some((t, l)) => (t.trim().to_string(), Some(l.trim().to_string())),
                        None => (content.trim().to_string(), None),
                    };
                    if !target.is_empty() {
                        out.push(WikiLink {
                            target,
                            label,
                            range: start..i + 2,
                        });
                    }
                    i += 2;
                    break;
                }
                i += 1;
            }
            continue;
        }
        i += 1;
    }
    out
}

/// Scan for `#tag` tokens (ASCII word chars + `_` / `-` / Cyrillic letters).
pub fn find_tags(text: &str) -> Vec<Tag> {
    let mut out = Vec::new();
    let mut chars = text.char_indices().peekable();
    while let Some((i, c)) = chars.next() {
        if c != '#' {
            continue;
        }
        // Skip markdown headings: `# ` at line start / after newline.
        if matches!(chars.peek(), Some((_, ' ' | '\t'))) {
            continue;
        }
        let start = i;
        let mut end = i + c.len_utf8();
        while let Some(&(j, ch)) = chars.peek() {
            if is_tag_char(ch) {
                end = j + ch.len_utf8();
                chars.next();
            } else {
                break;
            }
        }
        if end > start + 1 {
            out.push(Tag {
                name: text[start + 1..end].to_string(),
                range: start..end,
            });
        }
    }
    out
}

fn is_tag_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_' || c == '-' || c.is_alphabetic()
}

/// Wikilink whose range contains `byte`, if any.
pub fn link_at(text: &str, byte: usize) -> Option<WikiLink> {
    find_wikilinks(text)
        .into_iter()
        .find(|l| l.range.start <= byte && byte < l.range.end)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wikilinks_and_labels() {
        let t = "see [[Note]] and [[Other|label]]";
        let links = find_wikilinks(t);
        assert_eq!(links.len(), 2);
        assert_eq!(links[0].target, "Note");
        assert_eq!(links[1].label.as_deref(), Some("label"));
    }

    #[test]
    fn tags_skip_headings() {
        let t = "# Title\nbody #inbox #to-do";
        let tags = find_tags(t);
        assert_eq!(tags.len(), 2);
        assert_eq!(tags[0].name, "inbox");
        assert_eq!(tags[1].name, "to-do");
    }
}
