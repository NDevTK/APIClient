//! What a glyph of CFF draws: Adobe Technical Note #5177 "The Type 2 Charstring Format", with the operators that OpenType 1.9.1 "CFF2
//! CharString Format" adds. Rounded, and forgiving, as skrifa 0.49 is, which Chrome 159 draws with.

use crate::fixed::{of, over, times};
use crate::table::Bytes;

/// Skrifa's limits: a glyph past them is not painted.
const DEPTH: usize = 11;
const STEPS: u32 = 1_000_000;
const HELD: usize = 513;
const KEPT: usize = 32;

/// The font around a glyph's program.
pub trait Font<'a> {
    /// A subroutine by the number that calls it.
    fn local(&self, number: i32) -> Option<Bytes<'a>>;
    fn global(&self, number: i32) -> Option<Bytes<'a>>;
    /// The program of a glyph by its code in StandardEncoding.
    fn standard(&self, code: i32) -> Option<Bytes<'a>>;
    /// What each region of a list of the variation store counts for at the place, none in a font without a store.
    fn weights(&self, list: u16) -> Option<Vec<i32>>;
}

/// Where the points go, in font units with 16 bits behind the point.
pub trait Sink {
    fn go(&mut self, to: [i32; 2]);
    fn line(&mut self, to: [i32; 2]);
    fn cubic(&mut self, points: [[i32; 2]; 3]);
    fn close(&mut self);
}

/// The operands, each a whole number or one with 16 bits behind the point. One that is asked for and was not given is what lay there
/// before, or 0.
struct Operands {
    all: Box<[(i32, bool); HELD]>,
    count: usize,
}

impl Operands {
    fn push(&mut self, v: i32, is_fixed: bool) -> Option<()> {
        *self.all.get_mut(self.count)? = (v, is_fixed);
        self.count += 1;
        Some(())
    }

    fn get(&self, i: usize) -> i32 {
        match self.all.get(i) {
            Some((v, true)) => *v,
            Some((v, false)) => of(*v),
            None => 0,
        }
    }

    fn pop_place(&mut self) -> usize {
        self.count = self.count.saturating_sub(1);
        self.count
    }

    fn pop(&mut self) -> i32 {
        let at = self.pop_place();
        self.get(at)
    }

    /// The last as a whole number, which one with a fraction is not.
    fn pop_whole(&mut self) -> Option<i32> {
        let (v, is_fixed) = self.all[self.pop_place()];
        (!is_fixed).then_some(v)
    }

    /// As `blend` of the CFF2 format has it: of the operands the values come first, and then for each its change in each region.
    fn blend(&mut self, weights: &[i32]) -> Option<()> {
        let values = usize::try_from(self.pop_whole()?).ok()?;
        let count = values.checked_mul(weights.len() + 1)?;
        let start = self.count.checked_sub(count)?;
        for i in start..self.count {
            self.all[i] = (self.get(i), true);
        }
        for i in 0..values {
            for (region, weight) in weights.iter().enumerate() {
                let change = self.all[start + values + i * weights.len() + region].0;
                let v = &mut self.all[start + i].0;
                *v = v.wrapping_add(times(change, *weight));
            }
        }
        self.count = start + values;
        Some(())
    }

    fn roll(&mut self, count: i32, by: i32) -> Option<()> {
        if count < 2 {
            return Some(());
        }
        let count = count.unsigned_abs() as usize;
        let start = self.count.checked_sub(count)?;
        let by = by.rem_euclid(count as i32).unsigned_abs() as usize;
        self.all[start..self.count].rotate_right(by);
        Some(())
    }
}

/// How the end of a piece of a curve is given: which operands it takes.
#[derive(Clone, Copy)]
enum By {
    Both,
    X,
    Y,
    /// `x`, and `y` goes back to where the operator began.
    XBack,
    /// The larger of the two ways gone so far, and the other goes back.
    Larger,
    /// `x`, and `y` too where one is left at the end.
    XMaybeY(bool),
    YMaybeX(bool),
}

/// A program that is being run, the innermost last.
enum Frame<'a> {
    Code(Bytes<'a>, usize),
    /// One of the two glyphs of an accented one, which begins here.
    Part(Bytes<'a>, [i32; 2]),
}

struct Machine<'a, 'b, F, S> {
    font: &'b F,
    sink: &'b mut S,
    operands: Operands,
    /// The first operand that no curve has taken.
    next: usize,
    at: [i32; 2],
    is_open: bool,
    stems: usize,
    weights: Option<Vec<i32>>,
    kept: [i32; KEPT],
    is_accented: bool,
    frames: Vec<Frame<'a>>,
}

/// Runs a glyph's program. None where it does not hold together, and nothing of it is drawn.
pub fn run<'a>(
    program: Bytes<'a>,
    font: &impl Font<'a>,
    list: u16,
    sink: &mut impl Sink,
) -> Option<()> {
    let mut machine = Machine {
        font,
        sink,
        operands: Operands {
            all: Box::new([(0, false); HELD]),
            count: 0,
        },
        next: 0,
        at: [0; 2],
        is_open: false,
        stems: 0,
        weights: font.weights(list),
        kept: [0; KEPT],
        is_accented: false,
        frames: vec![Frame::Code(program, 0)],
    };
    let mut has_ended = false;
    let mut steps = 0;
    while let Some(frame) = machine.frames.last_mut() {
        let (bytes, at) = match frame {
            Frame::Code(bytes, at) => (*bytes, at),
            Frame::Part(bytes, from) => {
                let (bytes, from) = (*bytes, *from);
                *frame = Frame::Code(bytes, 0);
                machine.begin(from);
                continue;
            }
        };
        let Some(first) = bytes.u8(*at) else {
            machine.frames.pop();
            if machine.frames.is_empty() && !std::mem::replace(&mut has_ended, true) {
                machine.end()?;
            }
            continue;
        };
        steps += 1;
        (steps <= STEPS).then_some(())?;
        *at += 1;
        if let Some(size) = number(first) {
            let v = match first {
                255 => bytes.u32(*at)?.cast_signed(),
                28 => bytes.i16(*at)?.into(),
                32..=246 => i32::from(first) - 139,
                247..=250 => (i32::from(first) - 247) * 256 + i32::from(bytes.u8(*at)?) + 108,
                _ => -(i32::from(first) - 251) * 256 - i32::from(bytes.u8(*at)?) - 108,
            };
            *at += size;
            machine.operands.push(v, first == 255)?;
            continue;
        }
        let second = match first {
            12 => {
                *at += 1;
                bytes.u8(*at - 1).unwrap_or(0xFF)
            }
            _ => 0,
        };
        // A glyph ends where its own program says so, and not one that it calls.
        has_ended |= first == 14 && machine.frames.len() == 1;
        machine.operator(first, second)?;
    }
    if machine.is_open {
        machine.sink.close();
    }
    Some(())
}

/// How many bytes of a number stand behind its first, none for an operator.
fn number(first: u8) -> Option<usize> {
    match first {
        28 => Some(2),
        32..=246 => Some(0),
        247..=254 => Some(1),
        255 => Some(4),
        _ => None,
    }
}

impl<'a, F: Font<'a>, S: Sink> Machine<'a, '_, F, S> {
    fn begin(&mut self, at: [i32; 2]) {
        self.clear();
        self.stems = 0;
        self.at = at;
    }

    fn clear(&mut self) {
        (self.operands.count, self.next) = (0, 0);
    }

    fn call(&mut self, program: Option<Bytes<'a>>) -> Option<()> {
        self.frames.push(Frame::Code(program?, 0));
        (self.frames.len() <= DEPTH).then_some(())
    }

    fn leave(&mut self) {
        if let Some(Frame::Code(bytes, at)) = self.frames.last_mut() {
            *at = bytes.0.len();
        }
    }

    /// `endchar`, which with four operands is an accented glyph: "Appendix C: Compatibility and Deprecated Operators".
    fn end(&mut self) -> Option<()> {
        let count = self.operands.count;
        self.leave();
        if count > 1 {
            (!self.is_accented).then_some(())?;
            self.is_accented = true;
            let accent = self.operands.pop_whole()?;
            let base = self.operands.pop_whole()?;
            let [base, accent] = [base, accent].map(|code| self.font.standard(code));
            let (y, x) = (self.operands.pop(), self.operands.pop());
            // The accent is drawn first.
            self.frames.push(Frame::Part(base?, self.at));
            self.frames.push(Frame::Part(accent?, [x, y]));
            (self.frames.len() <= DEPTH).then_some(())?;
        }
        Some(())
    }

    /// The hints, which are only counted. One operand more than pairs is the width, which `hmtx` has too.
    fn stem(&mut self) {
        self.stems += self.operands.count / 2;
        self.clear();
    }

    fn go(&mut self) {
        if std::mem::replace(&mut self.is_open, true) {
            self.sink.close();
        }
        self.sink.go(self.at);
        self.clear();
    }

    /// A curve or a line without a `moveto` before it begins at the origin.
    fn open(&mut self) {
        if !std::mem::replace(&mut self.is_open, true) {
            self.sink.go([0; 2]);
        }
    }

    fn step(&mut self, axis: usize, operand: usize) {
        self.at[axis] = self.at[axis].wrapping_add(self.operands.get(operand));
    }

    fn line(&mut self, from: usize) {
        self.step(0, from);
        self.step(1, from + 1);
        self.open();
        self.sink.line(self.at);
    }

    fn curves<const N: usize>(&mut self, ends: [By; N]) {
        let start = self.at;
        let mut points = Vec::with_capacity(2);
        self.open();
        for by in ends {
            let at = self.next;
            self.next += match by {
                By::Both => {
                    self.step(0, at);
                    self.step(1, at + 1);
                    2
                }
                By::X | By::XBack => {
                    self.step(0, at);
                    if let By::XBack = by {
                        self.at[1] = start[1];
                    }
                    1
                }
                By::Y => {
                    self.step(1, at);
                    1
                }
                By::Larger => {
                    let way = [0, 1].map(|i| self.at[i].wrapping_sub(start[i]).wrapping_abs());
                    let axis = usize::from(way[0] <= way[1]);
                    self.step(axis, at);
                    self.at[1 - axis] = start[1 - axis];
                    1
                }
                By::XMaybeY(both) | By::YMaybeX(both) => {
                    let axis = usize::from(matches!(by, By::YMaybeX(_)));
                    self.step(axis, at);
                    if both {
                        self.step(1 - axis, at + 1);
                    }
                    1 + usize::from(both)
                }
            };
            match points[..] {
                [one, two] => {
                    self.sink.cubic([one, two, self.at]);
                    points.clear();
                }
                _ => points.push(self.at),
            }
        }
    }

    fn left(&self) -> usize {
        self.operands.count.saturating_sub(self.next)
    }

    /// Two operands to one result.
    fn two(&mut self, result: impl Fn(i32, i32) -> i32) -> Option<()> {
        let b = self.operands.pop();
        let a = self.operands.pop();
        self.operands.push(result(a, b), true)
    }

    fn operator(&mut self, first: u8, second: u8) -> Option<()> {
        use By::{Both, Larger, X, XBack, XMaybeY, Y, YMaybeX};
        match (first, second) {
            (1 | 3 | 18 | 23, _) => self.stem(),
            (19 | 20, _) => {
                self.stem();
                let size = self.stems.div_ceil(8);
                let Some(Frame::Code(bytes, at)) = self.frames.last_mut() else {
                    unreachable!("an operator is a program's");
                };
                *at += size;
                (*at <= bytes.0.len()).then_some(())?;
            }
            (21, _) => {
                let (y, x) = (self.operands.pop(), self.operands.pop());
                self.at = [self.at[0].wrapping_add(x), self.at[1].wrapping_add(y)];
                self.go();
            }
            (4 | 22, _) => {
                let axis = usize::from(first == 4);
                self.at[axis] = self.at[axis].wrapping_add(self.operands.pop());
                self.go();
            }
            (5, _) => {
                (0..self.operands.count)
                    .step_by(2)
                    .for_each(|i| self.line_or_less(i));
                self.clear();
            }
            (6 | 7, _) => {
                for i in 0..self.operands.count {
                    self.step((i + usize::from(first == 7)) % 2, i);
                    self.open();
                    self.sink.line(self.at);
                }
                self.clear();
            }
            (8 | 24, _) => {
                while self.left() >= 6 {
                    self.curves([Both; 3]);
                }
                if first == 24 {
                    self.line_or_less(self.next);
                }
                self.clear();
            }
            (25, _) => {
                while self.left() > 6 {
                    self.line_or_less(self.next);
                    self.next += 2;
                }
                while self.left() >= 6 {
                    self.curves([Both; 3]);
                }
                self.clear();
            }
            (26 | 27 | 30 | 31, _) => {
                // What does not fit into fours, but for the one that has a place of its own, is left out.
                let count = self.operands.count & !2;
                self.next = self.operands.count - count;
                let mut is_across = first == 31;
                while self.next < count {
                    let is_last = count - self.next == 5;
                    if first < 30 && !(count - self.next).is_multiple_of(2) {
                        self.step(usize::from(first == 27), self.next);
                        self.next += 1;
                    }
                    self.curves(match first {
                        26 => [Y, Both, Y],
                        27 => [X, Both, X],
                        _ if is_across => [X, Both, YMaybeX(is_last)],
                        _ => [Y, Both, XMaybeY(is_last)],
                    });
                    is_across = !is_across;
                }
                self.clear();
            }
            (10 | 29, _) => {
                let number = self.operands.pop_whole()?;
                self.call(match first {
                    10 => self.font.local(number),
                    _ => self.font.global(number),
                })?;
            }
            (11, _) => self.leave(),
            (14, _) => self.end()?,
            (15, _) => {
                let list = self.operands.pop_whole()?;
                self.weights = self.font.weights(list as u16);
                self.weights.as_ref()?;
            }
            (16, _) => self.operands.blend(self.weights.as_ref()?)?,
            (12, 34) => {
                self.curves([X, Both, X, X, XBack, X]);
                self.clear();
            }
            (12, 35) => {
                self.curves([Both; 6]);
                self.clear();
            }
            (12, 36) => {
                self.curves([Both, Both, X, X, Both, XBack]);
                self.clear();
            }
            (12, 37) => {
                self.curves([Both, Both, Both, Both, Both, Larger]);
                self.clear();
            }
            (12, _) => self.arithmetic(second)?,
            _ => self.clear(),
        }
        Some(())
    }

    /// A line by two operands, of which one that is not there is 0.
    fn line_or_less(&mut self, from: usize) {
        for i in from..from + 2 {
            if i >= self.operands.count && i < HELD {
                self.operands.all[i] = (0, false);
            }
        }
        self.line(from);
    }

    fn arithmetic(&mut self, operator: u8) -> Option<()> {
        match operator {
            3 | 4 | 15 => {
                let (b, a) = (self.operands.pop(), self.operands.pop());
                let v = match operator {
                    3 => a != 0 && b != 0,
                    4 => a != 0 || b != 0,
                    _ => a == b,
                };
                self.operands.push(v.into(), false)?;
            }
            5 => {
                let v = self.operands.pop() == 0;
                self.operands.push(v.into(), false)?;
            }
            9 | 14 => {
                let v = self.operands.pop();
                let v = if operator == 9 && v >= 0 {
                    v
                } else {
                    v.saturating_neg()
                };
                self.operands.push(v, true)?;
            }
            10 => self.two(i32::wrapping_add)?,
            11 => self.two(i32::wrapping_sub)?,
            12 => self.two(over)?,
            18 => {
                self.operands.pop();
            }
            20 => {
                let i = self.operands.pop_whole()?;
                let v = self.operands.pop();
                if let Some(kept) = usize::try_from(i).ok().and_then(|i| self.kept.get_mut(i)) {
                    *kept = v;
                }
            }
            21 => {
                let i = self.operands.pop_whole()?;
                if let Some(v) = usize::try_from(i).ok().and_then(|i| self.kept.get(i)) {
                    self.operands.push(*v, true)?;
                }
            }
            22 => {
                let [v2, v1, other, one] = [(); 4].map(|()| self.operands.pop());
                self.operands
                    .push(if v1 <= v2 { one } else { other }, true)?;
            }
            24 => self.two(times)?,
            26 => {
                let v = self.operands.pop();
                self.operands.push(root(v), true)?;
            }
            27 => {
                let v = self.operands.pop();
                self.operands.push(v, true)?;
                self.operands.push(v, true)?;
            }
            28 => {
                let last = self.operands.count.checked_sub(2)?;
                self.operands.all.swap(last, last + 1);
            }
            29 => {
                let i = usize::try_from(self.operands.pop_whole()?).unwrap_or(0);
                if let Some(last) = self.operands.count.checked_sub(1) {
                    let v = self.operands.get(last.saturating_sub(i));
                    self.operands.push(v, true)?;
                }
            }
            30 => {
                let by = self.operands.pop_whole()?;
                let count = self.operands.pop_whole()?;
                self.operands.roll(count, by)?;
            }
            0 => {}
            _ => self.clear(),
        }
        Some(())
    }
}

/// The square root as FreeType finds it, by halves.
fn root(v: i32) -> i32 {
    if v <= 0 {
        return 0;
    }
    let mut root = if v < 10 { v } else { v >> 1 };
    loop {
        let next = root.wrapping_add(over(v, root)).wrapping_add(1) >> 1;
        if next == root {
            return next;
        }
        root = next;
    }
}
