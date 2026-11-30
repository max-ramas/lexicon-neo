//! Lexicon `.lex` codec: CP866 / UTF-8 (+ optional CP1251) + `0xFF` formatting → MarkupSpans.
//!
//! Command bytes after `0xFF` (xlexview / Lexicon 1.4):
//! - `0x30`–`0x39` — font slot 0–9
//! - `0x5F` (`_`) — underline on
//! - `0x2E` (`.`) — underline off
//! - `0xFF` — literal byte 0xFF in the file's code page
//!
//! Font slots (practical mapping):
//! 0 normal, 1 italic, 2 bold, 3 bold+italic, 4 subscript, 5 superscript.

use encoding_rs::Encoding;
use lexn_core::{Document, LexEncoding, MarkupAttr, MarkupSpan, MarkupSpans};

use crate::IoError;

const CMD: u8 = 0xFF;

/// Single-byte code page behind an encoding; `None` for UTF-8.
fn code_page(enc: LexEncoding) -> Option<&'static Encoding> {
    match enc {
        LexEncoding::Cp866 => Some(encoding_rs::IBM866),
        LexEncoding::Windows1251 => Some(encoding_rs::WINDOWS_1251),
        LexEncoding::Utf8 => None,
    }
}

#[derive(Debug, Clone, Default)]
struct AttrState {
    font: u8,
    underline: bool,
}

impl AttrState {
    fn attrs(&self) -> Vec<MarkupAttr> {
        let mut v = Vec::new();
        match self.font {
            1 => v.push(MarkupAttr::Italic),
            2 => v.push(MarkupAttr::Bold),
            3 => {
                v.push(MarkupAttr::Bold);
                v.push(MarkupAttr::Italic);
            }
            4 => v.push(MarkupAttr::Subscript),
            5 => v.push(MarkupAttr::Superscript),
            n @ 6..=9 => v.push(MarkupAttr::Font(n)),
            _ => {}
        }
        if self.underline {
            v.push(MarkupAttr::Underline);
        }
        v
    }
}

/// Strip `0xFF` command pairs; remaining bytes are the text payload for encoding detect.
pub fn lex_payload_bytes(bytes: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == CMD {
            i += 1;
            if i < bytes.len() {
                // Skip command byte (including escaped 0xFF).
                i += 1;
            }
            continue;
        }
        out.push(bytes[i]);
        i += 1;
    }
    out
}

fn is_cyrillic(c: char) -> bool {
    matches!(c, '\u{0400}'..='\u{04FF}')
}

fn cyrillic_score(text: &str) -> i32 {
    let mut score = 0i32;
    for c in text.chars() {
        if is_cyrillic(c) {
            score += 2;
        } else if c == '\u{FFFD}' {
            score -= 3;
        } else if c.is_ascii_alphanumeric() || c.is_whitespace() || c.is_ascii_punctuation() {
            score += 0;
        } else if ('\u{2500}'..='\u{257F}').contains(&c) {
            // Box drawing often appears when UTF-8 is misread as CP866 — mild penalty.
            score -= 1;
        }
    }
    score
}

fn decode_payload_single_byte(payload: &[u8], enc: &'static Encoding) -> String {
    let (cow, _, _) = enc.decode(payload);
    cow.into_owned()
}

/// Auto-detect text encoding for a `.lex` file: UTF-8 vs CP866 (zero-config open).
///
/// Rules (payload = bytes with `0xFF` commands stripped):
/// 1. UTF-8 BOM → UTF-8
/// 2. Invalid UTF-8 → CP866 (classic DOS Lexicon)
/// 3. Valid UTF-8 with multi-byte sequences → compare Cyrillic scores; prefer UTF-8
///    unless CP866 scores clearly higher (rare accidental-valid case)
/// 4. ASCII-only valid UTF-8 → CP866 (historical `.lex` default; identical glyphs)
pub fn detect_lex_encoding(bytes: &[u8]) -> LexEncoding {
    let payload = lex_payload_bytes(bytes);

    if payload.starts_with(&[0xEF, 0xBB, 0xBF]) {
        return LexEncoding::Utf8;
    }

    match std::str::from_utf8(&payload) {
        Err(_) => LexEncoding::Cp866,
        Ok(utf8_text) => {
            let has_multibyte = payload.iter().any(|&b| b >= 0x80);
            if !has_multibyte {
                // Pure ASCII — both encodings agree; keep classic default.
                return LexEncoding::Cp866;
            }
            let cp866_text = decode_payload_single_byte(&payload, encoding_rs::IBM866);
            let score_utf8 = cyrillic_score(utf8_text);
            let score_cp866 = cyrillic_score(&cp866_text);
            // Prefer UTF-8 when it looks at least as Cyrillic-friendly.
            if score_utf8 + 2 >= score_cp866 {
                LexEncoding::Utf8
            } else {
                LexEncoding::Cp866
            }
        }
    }
}

/// Decode raw `.lex` bytes into a Document (UTF-8 rope + markup).
pub fn decode_lex(bytes: &[u8], enc: LexEncoding) -> Document {
    let mut out = String::new();
    let mut markup = MarkupSpans::new();
    let mut state = AttrState::default();
    let mut run_start = 0usize;
    let mut i = 0usize;
    let mut unknown = 0usize;

    let flush = |out: &str, markup: &mut MarkupSpans, run_start: &mut usize, state: &AttrState| {
        let end = out.len();
        if end > *run_start {
            for attr in state.attrs() {
                markup.push(MarkupSpan {
                    range: *run_start..end,
                    attr,
                });
            }
        }
        *run_start = end;
    };

    while i < bytes.len() {
        let b = bytes[i];
        if b == CMD {
            i += 1;
            if i >= bytes.len() {
                break;
            }
            let cmd = bytes[i];
            i += 1;
            flush(&out, &mut markup, &mut run_start, &state);
            match cmd {
                CMD => match code_page(enc) {
                    Some(page) => out.push_str(&page.decode_without_bom_handling(&[CMD]).0),
                    None => out.push('\u{FFFD}'),
                },
                b'0'..=b'9' => {
                    state.font = cmd - b'0';
                }
                b'_' => state.underline = true,
                b'.' => state.underline = false,
                _ => unknown += 1,
            }
            continue;
        }

        match enc {
            LexEncoding::Utf8 => {
                let rest = &bytes[i..];
                match std::str::from_utf8(rest) {
                    Ok(s) => {
                        let ch = s.chars().next().unwrap();
                        let len = ch.len_utf8();
                        out.push(ch);
                        i += len;
                    }
                    Err(e) => {
                        let valid_up_to = e.valid_up_to();
                        if valid_up_to > 0 {
                            let s = std::str::from_utf8(&rest[..valid_up_to]).unwrap();
                            let ch = s.chars().next().unwrap();
                            let len = ch.len_utf8();
                            out.push(ch);
                            i += len;
                        } else {
                            out.push('\u{FFFD}');
                            i += e.error_len().unwrap_or(1);
                        }
                    }
                }
            }
            LexEncoding::Cp866 | LexEncoding::Windows1251 => {
                i += 1;
                let encoding = code_page(enc).expect("single-byte encoding");
                let raw = [b];
                let (ch, _) = encoding.decode_without_bom_handling(&raw);
                if ch == "\u{FFFD}" && b < 0x80 {
                    out.push(b as char);
                } else {
                    out.push_str(ch.as_ref());
                }
            }
        }
    }
    flush(&out, &mut markup, &mut run_start, &state);

    let mut doc = Document::from_text(&out);
    doc.markup = markup;
    doc.syntax_enabled = false;
    doc.language.clear();
    doc.lex_encoding = enc;
    doc.unknown_commands = unknown;
    doc
}

/// Encode Document → `.lex` bytes.
///
/// Fails with [`IoError::Unrepresentable`] rather than writing replacement text
/// when a character does not exist in the chosen code page.
pub fn encode_lex(doc: &Document, enc: LexEncoding) -> Result<Vec<u8>, IoError> {
    let text = doc.rope.to_string();
    if let Some(page) = code_page(enc) {
        let mut buf = [0u8; 4];
        let mut missing = text
            .chars()
            .filter(|c| page.encode(c.encode_utf8(&mut buf)).2);
        if let Some(first) = missing.next() {
            return Err(IoError::Unrepresentable {
                first,
                count: missing.count() + 1,
                encoding: enc,
            });
        }
    }
    let mut out = Vec::with_capacity(text.len() + doc.markup.iter().count() * 2);

    let bytes_len = text.len();
    let mut bold = vec![false; bytes_len];
    let mut italic = vec![false; bytes_len];
    let mut underline = vec![false; bytes_len];
    let mut font = vec![0u8; bytes_len];
    let mut sub = vec![false; bytes_len];
    let mut sup = vec![false; bytes_len];

    for span in doc.markup.iter() {
        let start = span.range.start.min(bytes_len);
        let end = span.range.end.min(bytes_len);
        for i in start..end {
            match span.attr {
                MarkupAttr::Bold => bold[i] = true,
                MarkupAttr::Italic => italic[i] = true,
                MarkupAttr::Underline => underline[i] = true,
                MarkupAttr::Font(n) => font[i] = n,
                MarkupAttr::Subscript => sub[i] = true,
                MarkupAttr::Superscript => sup[i] = true,
            }
        }
    }

    let font_slot = |i: usize| -> u8 {
        if sub[i] {
            4
        } else if sup[i] {
            5
        } else if bold[i] && italic[i] {
            3
        } else if bold[i] {
            2
        } else if italic[i] {
            1
        } else if font[i] != 0 {
            font[i]
        } else {
            0
        }
    };

    let mut cur_font = 0u8;
    let mut cur_ul = false;
    let mut i = 0usize;
    while i < text.len() {
        let ch = text[i..].chars().next().unwrap();
        let ch_len = ch.len_utf8();

        let f = font_slot(i);
        let ul = underline.get(i).copied().unwrap_or(false);
        if f != cur_font {
            out.push(CMD);
            out.push(b'0' + f);
            cur_font = f;
        }
        if ul != cur_ul {
            out.push(CMD);
            out.push(if ul { b'_' } else { b'.' });
            cur_ul = ul;
        }

        match enc {
            LexEncoding::Utf8 => {
                let mut buf = [0u8; 4];
                let s = ch.encode_utf8(&mut buf);
                if s.as_bytes() == [CMD] {
                    out.push(CMD);
                    out.push(CMD);
                } else {
                    out.extend_from_slice(s.as_bytes());
                }
            }
            LexEncoding::Cp866 | LexEncoding::Windows1251 => {
                let encoding = code_page(enc).expect("single-byte encoding");
                let s = ch.to_string();
                let (encoded, _, _) = encoding.encode(&s);
                if encoded.len() == 1 && encoded[0] == CMD {
                    out.push(CMD);
                    out.push(CMD);
                } else {
                    out.extend_from_slice(encoded.as_ref());
                }
            }
        }
        i += ch_len;
    }
    Ok(out)
}

/// Load `.lex` bytes with automatic CP866 / UTF-8 detection.
pub fn load_lex_bytes(bytes: &[u8]) -> Document {
    let enc = detect_lex_encoding(bytes);
    decode_lex(bytes, enc)
}

#[cfg(test)]
mod tests {
    use super::*;
    use lexn_core::MarkupAttr;

    #[test]
    fn decode_font_and_underline() {
        let raw = vec![0xFF, b'2', b'a', 0xFF, b'0', b'b'];
        let doc = decode_lex(&raw, LexEncoding::Cp866);
        assert_eq!(doc.rope.to_string(), "ab");
        let spans: Vec<_> = doc.markup.iter().cloned().collect();
        assert!(
            spans
                .iter()
                .any(|s| s.attr == MarkupAttr::Bold && s.range.start == 0 && s.range.end == 1),
            "spans={spans:?}"
        );
    }

    #[test]
    fn roundtrip_ascii_bold() {
        let mut doc = Document::from_text("Hi");
        doc.markup.push(lexn_core::MarkupSpan {
            range: 0..1,
            attr: MarkupAttr::Bold,
        });
        let bytes = encode_lex(&doc, LexEncoding::Cp866).unwrap();
        let back = decode_lex(&bytes, LexEncoding::Cp866);
        assert_eq!(back.rope.to_string(), "Hi");
        assert!(
            back.markup
                .iter()
                .any(|s| s.attr == MarkupAttr::Bold && s.range.start == 0)
        );
    }

    #[test]
    fn detect_cp866_cyrillic() {
        // CP866: 'П' = 0x8F, 'р' = 0xE0, 'и' = 0xA8, 'в' = 0xA2, 'е' = 0xA5, 'т' = 0xE2
        let raw = [0x8Fu8, 0xE0, 0xA8, 0xA2, 0xA5, 0xE2];
        assert_eq!(detect_lex_encoding(&raw), LexEncoding::Cp866);
        let doc = load_lex_bytes(&raw);
        assert_eq!(doc.rope.to_string(), "Привет");
    }

    #[test]
    fn detect_utf8_cyrillic() {
        let text = "Привет";
        let mut raw = Vec::new();
        raw.extend_from_slice(&[0xFF, b'2']); // bold
        raw.extend_from_slice(text.as_bytes());
        raw.extend_from_slice(&[0xFF, b'0']);
        assert_eq!(detect_lex_encoding(&raw), LexEncoding::Utf8);
        let doc = load_lex_bytes(&raw);
        assert_eq!(doc.rope.to_string(), "Привет");
        assert!(doc.markup.iter().any(|s| s.attr == MarkupAttr::Bold));
    }

    #[test]
    fn detect_utf8_bom() {
        let mut raw = vec![0xEF, 0xBB, 0xBF];
        raw.extend_from_slice("Hi".as_bytes());
        assert_eq!(detect_lex_encoding(&raw), LexEncoding::Utf8);
    }

    #[test]
    fn ascii_defaults_to_cp866() {
        assert_eq!(detect_lex_encoding(b"Hello"), LexEncoding::Cp866);
    }

    #[test]
    fn unrepresentable_text_is_refused_not_mangled() {
        let doc = Document::from_text("да — ✓ ✓");
        let err = encode_lex(&doc, LexEncoding::Cp866).unwrap_err();
        assert!(
            matches!(err, IoError::Unrepresentable { count: 3, .. }),
            "{err}"
        );
        let bytes = encode_lex(&doc, LexEncoding::Utf8).unwrap();
        assert_eq!(load_lex_bytes(&bytes).rope.to_string(), "да — ✓ ✓");
    }

    #[test]
    fn literal_ff_survives_every_code_page() {
        for (enc, ch) in [
            (LexEncoding::Cp866, "\u{A0}"),
            (LexEncoding::Windows1251, "я"),
        ] {
            let bytes = encode_lex(&Document::from_text(ch), enc).unwrap();
            assert_eq!(bytes, [CMD, CMD]);
            assert_eq!(decode_lex(&bytes, enc).rope.to_string(), ch);
        }
    }

    #[test]
    fn unknown_commands_are_counted() {
        let doc = decode_lex(&[b'a', CMD, 0x7A, b'b'], LexEncoding::Cp866);
        assert_eq!(doc.rope.to_string(), "ab");
        assert_eq!(doc.unknown_commands, 1);
    }
}
