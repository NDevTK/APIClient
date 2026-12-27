//! Which characters of a cluster are shown by which: a font may have a letter with its accent as one glyph or as two, and a text either way
//! too. The three rounds of HarfBuzz's hb-ot-shape-normalize.cc over UAX #15's canonical equivalence.

use super::buffer::{Buffer, Info, is};
use super::{Font, Shaper};
use unicode::normal::{composed, parted};

/// How many marks in a row are put into order. That of HarfBuzz.
const MOST: usize = 32;

/// How a script has it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Mode {
    /// Whatever the font has a glyph for stays.
    Never,
    /// Letters with their marks become one where the font has that.
    Composed,
    /// The same, but all come apart first.
    Recomposed,
}

fn is_selector(c: u32) -> bool {
    matches!(c, 0xFE00..=0xFE0F | 0xE0100..=0xE01EF)
}

pub fn normalize(buffer: &mut Buffer, font: &Font<'_>, script: Shaper) {
    let mode = script.mode();
    let is_simple = apart(buffer, font, mode);
    if is_simple {
        return;
    }
    let mut at = 0;
    while at < buffer.info.len() {
        let rest = &buffer.info[at..];
        let count = rest.iter().take_while(|info| info.class != 0).count();
        if (1..=MOST).contains(&count) {
            sort(buffer, at, at + count);
            script.reorder(buffer, at, at + count);
        }
        at += count.max(1);
    }
    // A joiner of graphemes that kept no marks apart is passed over.
    for i in 1..buffer.info.len().max(1) - 1 {
        let [last, next] = [i - 1, i + 1].map(|at| buffer.info[at].class);
        if buffer.info[i].c == 0x34F && (next == 0 || last <= next) {
            buffer.info[i].is &= !is::HIDDEN;
        }
    }
    if mode != Mode::Never {
        together(buffer, font, script);
    }
}

/// Takes apart what the font has no glyph for, and of what has marks behind it anything where that is wanted. Whether nothing has marks.
fn apart(buffer: &mut Buffer, font: &Font<'_>, mode: Mode) -> bool {
    let mut is_simple = true;
    buffer.begin();
    let stays = mode != Mode::Recomposed;
    while buffer.at < buffer.info.len() {
        let rest = &buffer.info[buffer.at + 1..];
        let marks = rest.iter().take_while(|info| info.is_mark()).count();
        let end = buffer.at + 1 + marks;
        if marks == 0 {
            part(buffer, font, stays);
            continue;
        }
        is_simple = false;
        if buffer.info[buffer.at..end]
            .iter()
            .any(|info| is_selector(info.c))
        {
            selected(buffer, font, end);
        }
        while buffer.at < end {
            part(buffer, font, mode == Mode::Never);
        }
    }
    buffer.end();
    is_simple
}

/// A cluster with a variation selector is left as it is: the font has a glyph for both, or GSUB may.
fn selected(buffer: &mut Buffer, font: &Font<'_>, end: usize) {
    while buffer.at < end {
        let at = buffer.at;
        let c = buffer.info[at].c;
        let next = buffer.info.get(at + 1).filter(|_| at + 1 < end);
        let next = next.map(|info| info.c).filter(|c| is_selector(*c));
        if let Some(selector) = next
            && let Some(glyph) = font.selected(c, selector)
        {
            buffer.merge(at, at + 2);
            buffer.replace(glyph);
            buffer.at += 1;
            continue;
        }
        buffer.now().glyph = font.glyph(c).unwrap_or(0);
        buffer.next();
    }
}

/// The character in turn, whole if the font has it and it `stays`, or else its parts.
fn part(buffer: &mut Buffer, font: &Font<'_>, stays: bool) {
    let c = buffer.now().c;
    let own = font.glyph(c);
    if let Some(glyph) = own.filter(|_| stays) {
        return buffer.replace(glyph);
    }
    if let Some(parts) = parts(font, c, stays) {
        for (c, glyph) in parts {
            let mut new = *buffer.now();
            new.become_character(c);
            new.glyph = glyph;
            buffer.out.push(new);
        }
        buffer.at += 1;
        return;
    }
    if own.is_none()
        && super::space(c).is_some()
        && let Some(space) = font.glyph(0x20)
    {
        buffer.now().is |= is::SPACE;
        return buffer.replace(space);
    }
    // The hyphen that no line ends at is one like the other.
    let other = own.or_else(|| font.glyph(0x2010).filter(|_| c == 0x2011));
    buffer.replace(other.unwrap_or(0));
}

/// What a character is made of, with the glyphs that the font has for all of it: the first step that the font has, or the last one.
fn parts(font: &Font<'_>, c: u32, is_shortest: bool) -> Option<Vec<(u32, u16)>> {
    let mut found = None;
    let mut marks = Vec::new();
    let mut now = c;
    while let Some((first, mark)) = parted(now) {
        if let Some(mark) = mark {
            let Some(glyph) = font.glyph(mark) else {
                break;
            };
            marks.push((mark, glyph));
        }
        if let Some(glyph) = font.glyph(first) {
            let all = [(first, glyph)].into_iter();
            found = Some(all.chain(marks.iter().rev().copied()).collect());
            if is_shortest {
                break;
            }
        }
        now = first;
    }
    found
}

/// The Canonical Ordering Algorithm by the classes that a glyph has here.
fn sort(buffer: &mut Buffer, start: usize, end: usize) {
    for i in start + 1..end {
        let class = buffer.info[i].class;
        let own = &buffer.info[start..i];
        let to = start + own.partition_point(|info| info.class <= class);
        if to < i {
            // What is moved over is of one cluster with it.
            buffer.merge(to, i + 1);
            buffer.info[to..=i].rotate_right(1);
        }
    }
}

/// Makes one of a letter and a mark where the font has a glyph for that.
fn together(buffer: &mut Buffer, font: &Font<'_>, script: Shaper) {
    buffer.begin();
    let mut starter = 0;
    buffer.next();
    while buffer.at < buffer.info.len() {
        let now = buffer.info[buffer.at];
        let last = buffer.out.len() - 1;
        let is_free = starter == last || buffer.out[last].class < now.class;
        if now.is_mark() && is_free {
            let first = buffer.out[starter].c;
            let one = composed(first, now.c).or_else(|| script.composed(first, now.c, font));
            if let Some(one) = one
                && let Some(glyph) = font.glyph(one)
            {
                buffer.next();
                buffer.merge_out(starter, buffer.out.len());
                buffer.out.pop();
                let own: &mut Info = &mut buffer.out[starter];
                own.become_character(one);
                own.glyph = glyph;
                continue;
            }
        }
        buffer.next();
        if now.class == 0 {
            starter = buffer.out.len() - 1;
        }
    }
    buffer.end();
}
