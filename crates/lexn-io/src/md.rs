//! Convert a Document (UTF-8 + MarkupSpans, including `.lex` loads) to Markdown.

use lexn_core::{Document, MarkupAttr};

/// Emit Markdown approximating Lexicon font/underline markup.
pub fn document_to_markdown(doc: &Document) -> String {
    let text = doc.rope.to_string();
    if doc.markup.is_empty() {
        return text;
    }

    let len = text.len();
    let mut bold = vec![false; len];
    let mut italic = vec![false; len];
    let mut underline = vec![false; len];

    for span in doc.markup.iter() {
        let start = span.range.start.min(len);
        let end = span.range.end.min(len);
        for i in start..end {
            match span.attr {
                MarkupAttr::Bold | MarkupAttr::Font(2) | MarkupAttr::Font(3) => bold[i] = true,
                MarkupAttr::Italic | MarkupAttr::Font(1) => italic[i] = true,
                MarkupAttr::Underline => underline[i] = true,
                MarkupAttr::Font(n) if n >= 3 => {
                    bold[i] = true;
                    if n == 3 {
                        italic[i] = true;
                    }
                }
                _ => {}
            }
        }
    }
    // Font(3) is bold+italic — handled above via Bold|Italic attrs from decode,
    // but also Font(3) alone:
    for span in doc.markup.iter() {
        if matches!(span.attr, MarkupAttr::Font(3)) {
            let start = span.range.start.min(len);
            let end = span.range.end.min(len);
            for i in start..end {
                bold[i] = true;
                italic[i] = true;
            }
        }
    }

    let mut out = String::with_capacity(text.len() + 32);
    let mut i = 0usize;
    while i < text.len() {
        let ch = text[i..].chars().next().unwrap();
        let ch_len = ch.len_utf8();
        // Determine active marks at i (use first byte of char).
        let b = bold[i];
        let it = italic[i];
        let ul = underline[i];

        // Extend run while attrs stay the same.
        let mut j = i + ch_len;
        while j < text.len() {
            let nch = text[j..].chars().next().unwrap();
            let nlen = nch.len_utf8();
            if bold[j] == b && italic[j] == it && underline[j] == ul {
                j += nlen;
            } else {
                break;
            }
        }
        let slice = &text[i..j];
        let wrapped = wrap_md(slice, b, it, ul);
        out.push_str(&wrapped);
        i = j;
    }
    out
}

fn wrap_md(s: &str, bold: bool, italic: bool, underline: bool) -> String {
    if s.is_empty() {
        return String::new();
    }
    // Preserve newlines outside markers when possible: split by lines.
    if s.contains('\n') {
        return s
            .split_inclusive('\n')
            .map(|part| {
                let (body, nl) = part
                    .strip_suffix('\n')
                    .map(|b| (b, true))
                    .unwrap_or((part, false));
                let mut w = wrap_md_line(body, bold, italic, underline);
                if nl {
                    w.push('\n');
                }
                w
            })
            .collect();
    }
    wrap_md_line(s, bold, italic, underline)
}

fn wrap_md_line(s: &str, bold: bool, italic: bool, underline: bool) -> String {
    if s.is_empty() {
        return String::new();
    }
    let mut t = s.to_string();
    if underline {
        t = format!("<u>{t}</u>");
    }
    if bold && italic {
        t = format!("***{t}***");
    } else if bold {
        t = format!("**{t}**");
    } else if italic {
        t = format!("*{t}*");
    }
    t
}

#[cfg(test)]
mod tests {
    use super::*;
    use lexn_core::{MarkupAttr, MarkupSpan};

    #[test]
    fn bold_round_trip_shape() {
        let mut doc = Document::from_text("Hi");
        doc.markup.push(MarkupSpan {
            range: 0..2,
            attr: MarkupAttr::Bold,
        });
        assert_eq!(document_to_markdown(&doc), "**Hi**");
    }
}
