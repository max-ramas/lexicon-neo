//! The built-in `.lex` code pages must match `encoding_rs` exactly.

use encoding_rs::{Encoding, IBM866, WINDOWS_1251};
use lexn_core::{Document, LexEncoding};
use lexn_io::{decode_lex, encode_lex};

const CMD: u8 = 0xFF;

const PAGES: [(LexEncoding, &Encoding); 2] = [
    (LexEncoding::Cp866, IBM866),
    (LexEncoding::Windows1251, WINDOWS_1251),
];

#[test]
fn every_byte_decodes_the_same() {
    for (ours, reference) in PAGES {
        for byte in 0..=255u8 {
            // 0xFF starts a command; doubled it is the literal byte.
            let file: &[u8] = if byte == CMD { &[CMD, CMD] } else { &[byte] };
            let raw = [byte];
            let decoded = reference.decode_without_bom_handling(&raw).0;
            let expected = Document::from_text(&decoded).rope.to_string();
            assert_eq!(
                decode_lex(file, ours).rope.to_string(),
                expected,
                "{ours:?} byte {byte:#04x}"
            );
        }
    }
}

#[test]
fn every_character_encodes_the_same() {
    for (ours, reference) in PAGES {
        for ch in (0..=u32::from(char::MAX)).filter_map(char::from_u32) {
            let doc = Document::from_text(&ch.to_string());
            let text = doc.rope.to_string();
            let (bytes, _, unmappable) = reference.encode(&text);
            match encode_lex(&doc, ours) {
                Ok(file) => {
                    assert!(!unmappable, "{ours:?} accepted {ch:?}");
                    let mut expected = Vec::new();
                    for &b in bytes.iter() {
                        expected.extend(std::iter::repeat_n(b, 1 + usize::from(b == CMD)));
                    }
                    assert_eq!(file, expected, "{ours:?} {ch:?}");
                }
                Err(_) => assert!(unmappable, "{ours:?} rejected {ch:?}"),
            }
        }
    }
}
