//! Characters of every class of UAX #29 in random order, and the units of each segment as `Intl.Segmenter` of Chrome 159 has them, with
//! a `+` behind those that are like a word. The first letter says which of the three algorithms.

use unicode::segment::{Kind, Segment};

fn segments(kind: Kind, text: &[u32]) -> String {
    let mut lengths = Vec::new();
    let mut rest = text;
    while !rest.is_empty() {
        let mut segment = Segment::new(kind, false);
        let mut ended = None;
        for c in rest {
            ended = segment.push(*c).expect("no word of a dictionary");
            if ended.is_some() {
                break;
            }
            segment = Segment::new(kind, false).restore(segment.save());
        }
        let length = ended.unwrap_or(segment.end());
        let mark = if segment.is_wordlike() { "+" } else { "" };
        lengths.push(format!("{length}{mark}"));
        let mut left = length;
        while left > 0 {
            left -= if rest[0] > 0xFFFF { 2 } else { 1 };
            rest = &rest[1..];
        }
    }
    lengths.join(" ")
}

#[test]
fn texts_are_segmented_as_in_chrome() {
    for line in include_str!("segments.txt").lines() {
        let [kind, text, expected] = line.split('\t').collect::<Vec<_>>()[..] else {
            panic!("three fields: {line}");
        };
        let kind = match kind {
            "g" => Kind::Grapheme,
            "w" => Kind::Word,
            _ => Kind::Sentence,
        };
        let text: Vec<u32> = text
            .split(' ')
            .map(|c| u32::from_str_radix(c, 16).expect("a code point"))
            .collect();
        assert_eq!(segments(kind, &text), expected, "{line}");
    }
}

#[test]
fn a_word_of_a_dictionary_is_refused() {
    let mut segment = Segment::new(Kind::Word, false);
    assert_eq!(segment.push(0x6F22), Ok(None));
    assert!(segment.push(0x5B57).is_err());
}
