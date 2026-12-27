//! "Developing OpenType Fonts for Thai Script" and for Lao: a sara am comes apart, and its nikhahit goes below the marks above the letter.
//! A font without GSUB for it has some marks a second time, lower or further to the left, among the characters for private use.

use super::buffer::{Buffer, is};
use super::{Font, Plan};
use unicode::character::{Category, Script};

pub fn prepare(buffer: &mut Buffer, font: &Font<'_>, script: Script, plan: &Plan) {
    // Lao's letters are 0x80 further.
    let is_sara_am = |c: u32| c & !0x80 == 0xE33;
    let is_above = |c: u32| matches!(c & !0x80, 0xE34..=0xE37 | 0xE47..=0xE4E | 0xE31 | 0xE3B);
    buffer.begin();
    while buffer.at < buffer.info.len() {
        let c = buffer.now().c;
        if !is_sara_am(c) {
            buffer.next();
            continue;
        }
        let mut nikhahit = *buffer.now();
        nikhahit.become_character(c - 0xE33 + 0xE4D);
        nikhahit.is |= is::CONTINUES;
        nikhahit.category = Category::Mn;
        let mut sara_aa = *buffer.now();
        sara_aa.become_character(c - 1);
        buffer.out.extend([nikhahit, sara_aa]);
        buffer.at += 1;
        let end = buffer.out.len();
        let own = buffer.out[..end - 2].iter().rev();
        let above = own.take_while(|info| is_above(info.c)).count();
        let start = end - 2 - above;
        if above > 0 {
            buffer.merge_out(start, end);
            buffer.out[start..end - 1].rotate_right(1);
        }
        if start > 0 {
            buffer.merge_out(start - 1, end);
        }
    }
    buffer.end();
    if script.code() == b"Thai" && !plan.has_script {
        private(buffer, font);
    }
}

/// What a mark or a letter becomes.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Moved {
    Not,
    Down,
    Left,
    DownLeft,
    /// The letter is without its lower part.
    Cut,
}

/// The characters for private use of Windows' and of Macintosh's fonts.
fn other(c: u32, moved: Moved, font: &Font<'_>) -> u32 {
    const DOWN: &[(u32, [u32; 2])] = &[
        (0xE48, [0xF70A, 0xF88B]),
        (0xE49, [0xF70B, 0xF88E]),
        (0xE4A, [0xF70C, 0xF891]),
        (0xE4B, [0xF70D, 0xF894]),
        (0xE4C, [0xF70E, 0xF897]),
        (0xE38, [0xF718, 0xF89B]),
        (0xE39, [0xF719, 0xF89C]),
        (0xE3A, [0xF71A, 0xF89D]),
    ];
    const DOWN_LEFT: &[(u32, [u32; 2])] = &[
        (0xE48, [0xF705, 0xF88C]),
        (0xE49, [0xF706, 0xF88F]),
        (0xE4A, [0xF707, 0xF892]),
        (0xE4B, [0xF708, 0xF895]),
        (0xE4C, [0xF709, 0xF898]),
    ];
    const LEFT: &[(u32, [u32; 2])] = &[
        (0xE48, [0xF713, 0xF88A]),
        (0xE49, [0xF714, 0xF88D]),
        (0xE4A, [0xF715, 0xF890]),
        (0xE4B, [0xF716, 0xF893]),
        (0xE4C, [0xF717, 0xF896]),
        (0xE31, [0xF710, 0xF884]),
        (0xE34, [0xF701, 0xF885]),
        (0xE35, [0xF702, 0xF886]),
        (0xE36, [0xF703, 0xF887]),
        (0xE37, [0xF704, 0xF888]),
        (0xE47, [0xF712, 0xF889]),
        (0xE4D, [0xF711, 0xF899]),
    ];
    const CUT: &[(u32, [u32; 2])] = &[(0xE0D, [0xF70F, 0xF89A]), (0xE10, [0xF700, 0xF89E])];
    let table = match moved {
        Moved::Not => return c,
        Moved::Down => DOWN,
        Moved::Left => LEFT,
        Moved::DownLeft => DOWN_LEFT,
        Moved::Cut => CUT,
    };
    let row = table.iter().find(|row| row.0 == c);
    let own = row.and_then(|row| row.1.into_iter().find(|c| font.glyph(*c).is_some()));
    own.unwrap_or(c)
}

fn private(buffer: &mut Buffer, font: &Font<'_>) {
    use Moved::{Cut, Down, DownLeft, Left, Not};
    /// By how much room there is above the letter and below it: what a mark above, one below and a tone become, and what is left then.
    const ABOVE: [[(Moved, usize); 3]; 4] = [
        [(Not, 3), (Not, 0), (Down, 3)],
        [(Left, 2), (Not, 1), (DownLeft, 2)],
        [(Not, 3), (Not, 2), (Left, 3)],
        [(Not, 3); 3],
    ];
    const BELOW: [[(Moved, usize); 3]; 3] = [
        [(Not, 0), (Not, 2), (Not, 0)],
        [(Not, 1), (Cut, 2), (Not, 1)],
        [(Not, 2), (Down, 2), (Not, 2)],
    ];
    let (mut above, mut below, mut base) = (3, 2, 0);
    for i in 0..buffer.info.len() {
        let c = buffer.info[i].c;
        let kind = match c {
            0xE31 | 0xE34..=0xE37 | 0xE47 | 0xE4D | 0xE4E => 0,
            0xE38..=0xE3A => 1,
            0xE48..=0xE4C => 2,
            _ => {
                (above, below) = match c {
                    0xE1B | 0xE1D | 0xE1F => (1, 0),
                    0xE0D | 0xE10 => (0, 1),
                    0xE0E | 0xE0F => (0, 2),
                    0xE01..=0xE2E => (0, 0),
                    _ => (3, 2),
                };
                base = i;
                continue;
            }
        };
        let (up, down) = (ABOVE[above][kind], BELOW[below][kind]);
        (above, below) = (up.1, down.1);
        let moved = if up.0 == Not { down.0 } else { up.0 };
        buffer.hold(base, i);
        let at = if moved == Cut { base } else { i };
        buffer.info[at].c = other(buffer.info[at].c, moved, font);
    }
}
