//! "Developing OpenType Fonts for Arabic Script": which form a letter has beside those that it joins with.
//!
//! Residual. Not covered: the feature `stch`, whose sign goes over a word of any length, and a font without GSUB, whose forms are those that
//! Unicode has as characters. The next diff builds: both. Absence shows as: a Syriac abbreviation without its line, and an old font whose
//! letters stand apart.

use super::Font;
use super::buffer::Buffer;
use super::plan::{Builder, Plan, wants};
use unicode::character::{Joining, Script, joining};

const FORMS: [&[u8; 4]; 7] = [
    b"isol", b"fina", b"fin2", b"fin3", b"medi", b"med2", b"init",
];
const ISOL: u8 = 0;
const FINA: u8 = 1;
const FIN2: u8 = 2;
const FIN3: u8 = 3;
const MEDI: u8 = 4;
const MED2: u8 = 5;
const INIT: u8 = 6;
const NONE: u8 = 7;

/// What a letter does by the state that the one before it left: the form that this has now, its own, and the next state. The columns are U,
/// L, R, D (and C), ALAPH, and DALATH RISH.
type Step = (u8, u8, u8);
const STEPS: [[Step; 6]; 7] = [
    // Before it was U: nothing joins.
    [
        (NONE, NONE, 0),
        (NONE, ISOL, 2),
        (NONE, ISOL, 1),
        (NONE, ISOL, 2),
        (NONE, ISOL, 1),
        (NONE, ISOL, 6),
    ],
    // R, or ALAPH by itself.
    [
        (NONE, NONE, 0),
        (NONE, ISOL, 2),
        (NONE, ISOL, 1),
        (NONE, ISOL, 2),
        (NONE, FIN2, 5),
        (NONE, ISOL, 6),
    ],
    // D or L by itself, which joins with the next.
    [
        (NONE, NONE, 0),
        (NONE, ISOL, 2),
        (INIT, FINA, 1),
        (INIT, FINA, 3),
        (INIT, FINA, 4),
        (INIT, FINA, 6),
    ],
    // D at the end of others, which joins with the next.
    [
        (NONE, NONE, 0),
        (NONE, ISOL, 2),
        (MEDI, FINA, 1),
        (MEDI, FINA, 3),
        (MEDI, FINA, 4),
        (MEDI, FINA, 6),
    ],
    // ALAPH at the end of others.
    [
        (NONE, NONE, 0),
        (NONE, ISOL, 2),
        (MED2, ISOL, 1),
        (MED2, ISOL, 2),
        (MED2, FIN2, 5),
        (MED2, ISOL, 6),
    ],
    // ALAPH in its second or third form at the end.
    [
        (NONE, NONE, 0),
        (NONE, ISOL, 2),
        (ISOL, ISOL, 1),
        (ISOL, ISOL, 2),
        (ISOL, FIN2, 5),
        (ISOL, ISOL, 6),
    ],
    // DALATH or RISH.
    [
        (NONE, NONE, 0),
        (NONE, ISOL, 2),
        (NONE, ISOL, 1),
        (NONE, ISOL, 2),
        (NONE, FIN3, 5),
        (NONE, ISOL, 6),
    ],
];

fn step(state: u8, c: u32) -> Option<Step> {
    let column = match joining(c) {
        Joining::Through => return None,
        Joining::Never => 0,
        Joining::Next => 1,
        Joining::Last => 2,
        Joining::Both | Joining::Causes => 3,
        Joining::Alaph => 4,
        Joining::Dalath => 5,
    };
    Some(STEPS[usize::from(state)][column])
}

pub fn wants(builder: &mut Builder<'_>, script: Script) {
    let is_arabic = script.code() == b"Arab";
    builder.all(&[b"stch"], 0);
    builder.pause();
    builder.all(&[b"ccmp", b"locl"], wants::JOINERS);
    builder.pause();
    for tag in FORMS {
        builder.add(*tag, wants::JOINERS, 1);
        builder.pause();
    }
    builder.pause();
    builder.all(&[b"rlig"], wants::JOINERS);
    if is_arabic {
        builder.pause();
    }
    builder.all(&[b"calt"], wants::JOINERS);
    if !builder.has(b"rclt") {
        builder.pause();
    }
    builder.all(&[b"liga", b"clig", b"mset"], wants::JOINERS);
}

pub fn masks(buffer: &mut Buffer, font: &Font<'_>, plan: &Plan, script: Script) {
    let [before, after] = &font.around;
    let mut state = 0;
    if let Some((.., next)) = before.iter().find_map(|c| step(0, *c)) {
        state = next;
    }
    let mut last: Option<usize> = None;
    let count = buffer.info.len();
    for i in 0..count {
        let Some((of_last, own, next)) = step(state, buffer.info[i].c) else {
            buffer.info[i].own[0] = NONE;
            continue;
        };
        if let Some(last) = last.filter(|_| of_last != NONE) {
            buffer.info[last].own[0] = of_last;
            buffer.hold(last, i + 1);
        }
        buffer.info[i].own[0] = own;
        (last, state) = (Some(i), next);
    }
    let of_last = after.iter().find_map(|c| step(state, *c));
    if let (Some(last), Some((of_last, ..))) = (last, of_last)
        && of_last != NONE
    {
        buffer.info[last].own[0] = of_last;
        buffer.hold(last, count);
    }
    if script.code() == b"Mong" {
        for i in 1..count {
            if matches!(buffer.info[i].c, 0x180B..=0x180D | 0x180F) {
                buffer.info[i].own[0] = buffer.info[i - 1].own[0];
            }
        }
    }
    let bits = FORMS.map(|tag| plan.with(tag, 1));
    for info in &mut buffer.info {
        info.mask |= bits.get(usize::from(info.own[0])).copied().unwrap_or(0);
    }
}

/// UTR #53 Unicode Arabic Mark Rendering: marks that belong to the letter come before the others of their class.
pub fn reorder(buffer: &mut Buffer, mut start: usize, end: usize) {
    let is_own = |c: u32| {
        matches!(
            c,
            0x654 | 0x655 | 0x658 | 0x6DC | 0x6E3 | 0x6E7 | 0x6E8 | 0x8CA | 0x8CB | 0x8CD
                ..=0x8CF | 0x8D3 | 0x8F3
        )
    };
    let mut at = start;
    for (class, new) in [(220, 25), (230, 26)] {
        while at < end && buffer.info[at].class < class {
            at += 1;
        }
        let rest = &buffer.info[at..end];
        let own = rest
            .iter()
            .take_while(|info| info.class == class && is_own(info.c));
        let count = own.count();
        if count == 0 {
            continue;
        }
        buffer.merge(start, at + count);
        buffer.info[start..at + count].rotate_right(count);
        for info in &mut buffer.info[start..start + count] {
            info.class = new;
        }
        start += count;
        at += count;
    }
}
