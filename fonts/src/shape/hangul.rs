//! "Developing OpenType Fonts for Korean Hangul Script": a syllable is one glyph where the font has that, or else its jamo, each in the form
//! of its place, and a tone mark stands before its syllable.

use super::buffer::{Buffer, Info};
use super::{Font, Plan};
use unicode::normal::{composed, parted};

pub const FEATURES: [[u8; 4]; 3] = [*b"ljmo", *b"vjmo", *b"tjmo"];

fn is_lead(c: u32) -> bool {
    matches!(c, 0x1100..=0x115F | 0xA960..=0xA97C)
}

fn is_vowel(c: u32) -> bool {
    matches!(c, 0x1160..=0x11A7 | 0xD7B0..=0xD7C6)
}

fn is_tail(c: u32) -> bool {
    matches!(c, 0x11A8..=0x11FF | 0xD7CB..=0xD7FB)
}

const CIRCLE: u32 = 0x25CC;

pub fn prepare(buffer: &mut Buffer, font: &Font<'_>) {
    buffer.begin();
    // Where the last syllable is among those done, if it is the last thing there.
    let mut syllable = 0..0;
    while buffer.at < buffer.info.len() {
        let info = *buffer.now();
        let start = buffer.out.len();
        if matches!(info.c, 0x302E | 0x302F) {
            tone(buffer, font, info, syllable);
            syllable = buffer.out.len()..buffer.out.len();
            continue;
        }
        let next = |by: usize| buffer.info.get(buffer.at + by).map_or(0, |info| info.c);
        let (vowel, tail) = (next(1), next(2));
        let is_open = parted(info.c).is_some_and(|(_, last)| last.is_some_and(is_vowel));
        let is_whole = matches!(info.c, 0xAC00..=0xD7A3);
        let mut count = 1;
        let mut parts = None;
        if is_lead(info.c) && is_vowel(vowel) {
            let tail = Some(tail).filter(|c| is_tail(*c));
            count = 2 + usize::from(tail.is_some());
            let one = composed(info.c, vowel);
            let one = one.and_then(|one| tail.map_or(Some(one), |tail| composed(one, tail)));
            buffer.hold_from(start, buffer.at + count);
            parts = Some(match one.filter(|one| font.glyph(*one).is_some()) {
                Some(one) => vec![one],
                None => [info.c, vowel].into_iter().chain(tail).collect(),
            });
        } else if is_whole {
            let tail = Some(vowel).filter(|c| is_open && is_tail(*c));
            let one = tail.and_then(|tail| composed(info.c, tail));
            if let Some(one) = one.filter(|one| font.glyph(*one).is_some()) {
                (count, parts) = (2, Some(vec![one]));
            } else {
                if tail.is_some() {
                    buffer.hold_from(start, buffer.at + 2);
                }
                if tail.is_some() || font.glyph(info.c).is_none() {
                    let own = apart(info.c);
                    if own.iter().all(|c| font.glyph(*c).is_some()) {
                        count = 1 + usize::from(tail.is_some());
                        parts = Some(own.into_iter().chain(tail).collect());
                    }
                }
                if parts.is_none() && font.glyph(info.c).is_some() {
                    parts = Some(vec![info.c]);
                }
            }
        }
        let Some(parts) = parts else {
            buffer.next();
            syllable = 0..0;
            continue;
        };
        let taken = buffer.info[buffer.at..buffer.at + count].iter();
        let cluster = taken.clone().map(|info| info.cluster).min();
        let is_unsafe = taken.clone().any(|info| info.is_unsafe);
        let is_split = parts.len() > 1;
        for (place, c) in parts.into_iter().enumerate() {
            let mut new = info;
            new.cluster = cluster.expect("it has one");
            new.is_unsafe = is_unsafe;
            new.become_character(c);
            new.own[0] = if is_split { place as u8 + 1 } else { 0 };
            buffer.out.push(new);
        }
        buffer.at += count;
        syllable = start..buffer.out.len();
    }
    buffer.end();
}

fn apart(c: u32) -> Vec<u32> {
    let Some((first, Some(last))) = parted(c) else {
        return vec![c];
    };
    match parted(first) {
        Some((lead, Some(vowel))) => vec![lead, vowel, last],
        _ => vec![first, last],
    }
}

/// A tone mark goes before its syllable, unless it takes no room, and one without any has a circle for it.
fn tone(buffer: &mut Buffer, font: &Font<'_>, info: Info, syllable: std::ops::Range<usize>) {
    let is_flat = font
        .glyph(info.c)
        .is_some_and(|glyph| font.advance(glyph) == 0);
    if !syllable.is_empty() && syllable.end == buffer.out.len() {
        buffer.hold_from(syllable.start, buffer.at);
        buffer.next();
        if !is_flat {
            buffer.merge_out(syllable.start, syllable.end + 1);
            buffer.out[syllable.start..=syllable.end].rotate_right(1);
        }
        return;
    }
    if font.glyph(CIRCLE).is_none() {
        return buffer.next();
    }
    let mut circle = info;
    circle.become_character(CIRCLE);
    let both = if is_flat {
        [circle, info]
    } else {
        [info, circle]
    };
    buffer.out.extend(both);
    buffer.at += 1;
}

pub fn masks(buffer: &mut Buffer, plan: &Plan) {
    let bits = FEATURES.map(|tag| plan.with(&tag, 1));
    let calt = plan.mask(b"calt");
    for info in &mut buffer.info {
        if let Some(place) = usize::from(info.own[0]).checked_sub(1) {
            info.mask |= bits[place];
        }
        if is_lead(info.c) || is_vowel(info.c) || is_tail(info.c) {
            info.mask &= !calt;
        }
    }
}
