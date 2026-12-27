//! Each encoding both ways, and decoders whose bytes come in pieces. The texts in legacy encodings were written by Python's codecs.

use encoding::{Decoder, Encoder, Encoding, encoded};

fn named(label: &str) -> Encoding {
    Encoding::of_label(label).expect("a label of the standard")
}

fn decoded(label: &str, bytes: &[u8]) -> String {
    let mut units = Vec::new();
    Decoder::new(named(label)).decode(bytes, true, &mut units);
    String::from_utf16(&units).expect("no half of a pair")
}

/// Texts with their bytes.
const TEXTS: [(&str, &str, &[u8]); 12] = [
    (
        "shift_jis",
        "日本語ｱ～",
        b"\x93\xFA\x96\x7B\x8C\xEA\xB1\x81\x60",
    ),
    ("euc-jp", "日本語ｱ", b"\xC6\xFC\xCB\xDC\xB8\xEC\x8E\xB1"),
    ("iso-2022-jp", "a日本b", b"a\x1B$BF|K\\\x1B(Bb"),
    ("gbk", "中文€", b"\xD6\xD0\xCE\xC4\x80"),
    ("gb18030", "中é😀", b"\xD6\xD0\xA8\xA6\x94\x39\xFC\x36"),
    ("big5", "中文", b"\xA4\xA4\xA4\xE5"),
    ("euc-kr", "한국어똠", b"\xC7\xD1\xB1\xB9\xBE\xEE\x8C\x63"),
    ("windows-1251", "Привет", b"\xCF\xF0\xE8\xE2\xE5\xF2"),
    ("koi8-r", "Привет", b"\xF0\xD2\xC9\xD7\xC5\xD4"),
    ("iso-8859-2", "žluťoučký", b"\xBElu\xBBou\xE8k\xFD"),
    ("windows-874", "ไทย", b"\xE4\xB7\xC2"),
    ("x-user-defined", "a\u{F780}\u{F7FF}", b"a\x80\xFF"),
];

#[test]
fn a_text_is_written_and_read_in_pieces() {
    for (label, text, bytes) in TEXTS {
        assert_eq!(encoded(named(label), text), bytes, "{label}");
        for cut in 0..=bytes.len() {
            for next in cut..=bytes.len() {
                let mut decoder = Decoder::new(named(label));
                let mut units = Vec::new();
                for (piece, last) in [
                    (&bytes[..cut], false),
                    (&bytes[cut..next], false),
                    (&bytes[next..], true),
                ] {
                    assert!(decoder.decode(piece, last, &mut units));
                    decoder = Decoder::from_bits(decoder.bits());
                }
                assert_eq!(
                    String::from_utf16(&units).expect("characters"),
                    text,
                    "{label} cut at {cut} and {next}"
                );
            }
        }
    }
}

/// All that two bytes can be, and all that four can in gb18030: what is a character is written as one that is read so again.
#[test]
fn what_is_read_is_written_so_that_it_is_read_again() {
    let mut characters = 0;
    for label in [
        "shift_jis",
        "euc-jp",
        "gbk",
        "gb18030",
        "big5",
        "euc-kr",
        "iso-8859-7",
        "windows-1255",
    ] {
        let of = named(label);
        for one in 0x80..=0xFF_u8 {
            for two in 0..=0xFF_u8 {
                let mut units = Vec::new();
                if !Decoder::new(of).decode(&[one, two], true, &mut units) {
                    continue;
                }
                let text = String::from_utf16(&units).expect("no half of a pair");
                let mut bytes = Vec::new();
                let mut encoder = Encoder::new(of);
                // Big5's of Hong Kong are read alone, as those of private use are.
                if text.chars().all(|c| encoder.encode(c, &mut bytes).is_ok()) {
                    assert_eq!(decoded(label, &bytes), text, "{label} {one:02X} {two:02X}");
                    characters += 1;
                }
            }
        }
    }
    assert!(characters > 90_000, "{characters}");
    for c in (0x80..=0x10_FFFF).step_by(7).filter_map(char::from_u32) {
        let bytes = encoded(named("gb18030"), &c.to_string());
        // Those of private use that GB18030-2005 had go to bytes that are other characters now.
        if !('\u{E5E5}'..='\u{E864}').contains(&c) {
            assert_eq!(
                decoded("gb18030", &bytes),
                c.to_string(),
                "{c:?} as {bytes:02X?}"
            );
        }
    }
}

#[test]
fn what_no_character_is_gives_back_the_ascii_in_it() {
    for (label, bytes, text) in [
        ("shift_jis", &b"\x81<a"[..], "\u{FFFD}<a"),
        ("euc-kr", b"\xC7<a\xC7", "\u{FFFD}<a\u{FFFD}"),
        ("big5", b"\x81\x40\x88\x62", "\u{FFFD}@\u{CA}\u{304}"),
        ("gb18030", b"\x81\x30\x81<", "\u{FFFD}0\u{FFFD}<"),
        ("gb18030", b"\xFF\x81\x30", "\u{FFFD}\u{FFFD}"),
        ("euc-jp", b"\x8F\xA1<\x8E\x20", "\u{FFFD}<\u{FFFD} "),
        (
            "iso-2022-jp",
            b"\x1B(B\x1B(Ba\x1B$x\x1B$",
            "\u{FFFD}a\u{FFFD}$x\u{FFFD}$",
        ),
        ("iso-2022-jp", b"\x1B$B!", "\u{FFFD}"),
        ("utf-16le", b"\x3D\xD8a\x00\x00", "\u{FFFD}a\u{FFFD}"),
        ("utf-16be", b"\xD8\x3D\xDE\x00\xDC\x00", "\u{1F600}\u{FFFD}"),
        (
            "utf-8",
            b"\xEF\xBB\xBFa\xF0\x9F\x98b\xE2\x82",
            "\u{FEFF}a\u{FFFD}b\u{FFFD}",
        ),
        ("iso-2022-kr", b"abc", "\u{FFFD}"),
        ("windows-1253", b"\xAA\xC1", "\u{FFFD}Α"),
    ] {
        assert_eq!(decoded(label, bytes), text, "{label} {bytes:02X?}");
    }
}

#[test]
fn what_an_encoding_lacks_is_a_reference() {
    assert_eq!(
        encoded(named("windows-1252"), "a€й😀"),
        b"a\x80&#1081;&#128512;"
    );
    assert_eq!(
        encoded(named("shift_jis"), "−¥‾й\u{A9}"),
        b"\x81\x7C\x5C\x7E\x84\x7A&#169;"
    );
    assert_eq!(
        encoded(named("iso-2022-jp"), "¥a\\ｶ\x0E\u{A9}"),
        b"\x1B(J\x5Ca\x1B(B\\\x1B$B%+\x1B(B&#65533;&#169;"
    );
    assert_eq!(
        encoded(named("gb18030"), "\u{E5E5}\u{E7C7}"),
        b"&#58853;\x81\x35\xF4\x37"
    );
}

#[test]
fn labels_and_marks_name_encodings() {
    assert_eq!(named(" Latin1\n").name(), "windows-1252");
    assert_eq!(named("ISO-8859-8-I").name(), "ISO-8859-8-I");
    assert_eq!(
        decoded("iso-8859-8-i", b"\xE0"),
        decoded("iso-8859-8", b"\xE0")
    );
    assert_eq!(decoded("iso-8859-10", b"\xA1"), "Ą");
    assert_eq!(decoded("x-mac-cyrillic", b"\x80"), "А");
    assert_eq!(Encoding::of_label("utf 8"), None);
    assert_eq!(
        Encoding::of_mark(b"\xFF\xFE"),
        Some((Encoding::UTF_16LE, 2))
    );
    assert_eq!(named("utf-16").output(), Encoding::UTF_8);
}
