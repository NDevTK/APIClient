//! UAX #14 Unicode Line Breaking Algorithm §6: where a line of a text may end.

use crate::{Numbers, names};
use std::sync::OnceLock;

/// The classes of §5 as rule LB1 leaves them, in the order of tables.bin. Behind them quotation marks by their categories, characters to
/// come that will be pictures, and U+25CC DOTTED CIRCLE.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[expect(clippy::upper_case_acronyms, reason = "the standard's names")]
#[rustfmt::skip]
enum Class {
    AK, AL, AP, AS, B2, BA, BB, BK, CB, CL, CM, CP, CR, EB, EM, EX, GL, H2, H3, HH, HL, HY, ID, IN, IS, JL, JT, JV, LF, NL, NS, NU,
    OP, PO, PR, QU, RI, SP, SY, VF, VI, WJ, ZW, ZWJ, QuPi, QuPf, IdCn, AlCn, Dotted,
}
use Class::*;

#[rustfmt::skip]
const CLASSES: [Class; 49] = [
    AK, AL, AP, AS, B2, BA, BB, BK, CB, CL, CM, CP, CR, EB, EM, EX, GL, H2, H3, HH, HL, HY, ID, IN, IS, JL, JT, JV, LF, NL, NS, NU,
    OP, PO, PR, QU, RI, SP, SY, VF, VI, WJ, ZW, ZWJ, QuPi, QuPf, IdCn, AlCn, Dotted,
];

/// The class of a code point, and whether its East_Asian_Width is F, W or H.
fn class(code_point: u32) -> (Class, bool) {
    static RUNS: OnceLock<Vec<(u32, u8)>> = OnceLock::new();
    let runs = RUNS.get_or_init(|| {
        let mut numbers = Numbers(names::BREAKS as usize);
        let count = numbers.next();
        let mut at = 0;
        let run = |_| {
            let (of, start) = (numbers.next() as u8, at);
            at += numbers.next();
            (start, of)
        };
        (0..count).map(run).collect()
    });
    let at = runs.partition_point(|run| run.0 <= code_point) - 1;
    let of = runs[at].1;
    (CLASSES[usize::from(of / 2)], of % 2 == 1)
}

/// A character with the marks that go with it: rule LB9.
#[derive(Clone, Copy)]
struct Base {
    class: Class,
    is_wide: bool,
}

/// How far the characters gone by are a number: rule LB25.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Number {
    None,
    /// NU ( SY | IS )*
    Digits,
    /// And a bracket behind them.
    Closed,
}

/// For each code point whether a line may end before it, the first one's answer being no.
pub fn opportunities(text: &[u32]) -> Vec<bool> {
    let mut bases: Vec<Base> = Vec::with_capacity(text.len());
    // Which of them each code point begins, if one.
    let mut begins: Vec<Option<usize>> = Vec::with_capacity(text.len());
    for code_point in text {
        let (class, is_wide) = class(*code_point);
        let is_mark = matches!(class, CM | ZWJ);
        let holds = |base: &Base| !matches!(base.class, BK | CR | LF | NL | SP | ZW);
        if is_mark && bases.last().is_some_and(holds) {
            begins.push(None);
            continue;
        }
        begins.push(Some(bases.len()));
        // LB10.
        let base = Base {
            class: if is_mark { AL } else { class },
            is_wide: is_wide && !is_mark,
        };
        bases.push(base);
    }
    let mut rules = Rules {
        all: &bases,
        solid: None,
        number: Number::None,
        flags: 0,
    };
    let mut may_end = Vec::with_capacity(text.len());
    for (at, base) in begins.into_iter().enumerate() {
        let Some(base) = base else {
            may_end.push(false);
            continue;
        };
        // LB8a: a joiner behind the last character holds this one.
        let is_joined = at > 0 && class(text[at - 1]).0 == ZWJ;
        may_end.push(base > 0 && rules.may_end(base, is_joined));
        rules.go_by(base);
    }
    may_end
}

struct Rules<'a> {
    all: &'a [Base],
    /// The last one that is no space.
    solid: Option<usize>,
    number: Number,
    /// How many regional indicators stand in a row.
    flags: usize,
}

impl Rules<'_> {
    fn class(&self, at: usize) -> Option<Class> {
        self.all.get(at).map(|base| base.class)
    }

    /// The class so many before, or none at the start of the text.
    fn before(&self, at: usize, by: usize) -> Option<Class> {
        at.checked_sub(by).map(|at| self.all[at].class)
    }

    fn go_by(&mut self, at: usize) {
        let class = self.all[at].class;
        self.number = match (class, self.number) {
            (NU, _) | (SY | IS, Number::Digits) => Number::Digits,
            (CL | CP, Number::Digits) => Number::Closed,
            _ => Number::None,
        };
        self.flags = if class == RI { self.flags + 1 } else { 0 };
        if class != SP {
            self.solid = Some(at);
        }
    }

    /// Whether a line may end before the character `at`, by the first rule that says so or not.
    fn may_end(&self, at: usize, is_joined: bool) -> bool {
        let (last, next) = (self.all[at - 1], self.all[at]);
        let (a, b) = (last.class, next.class);
        let is_quote = |class: Class| matches!(class, QU | QuPi | QuPf);
        let is_letter = |class: Class| matches!(class, AL | HL | AlCn | Dotted);
        let is_syllable = |class: Class| matches!(class, AK | Dotted | AS);
        let behind = self.class(at + 1);
        // Behind spaces the character before them counts.
        let solid = self.solid.map(|at| (self.all[at].class, at));
        // LB4 to LB8a.
        match (a, b) {
            (CR, LF) => return false,
            (BK | CR | LF | NL, _) => return true,
            (_, BK | CR | LF | NL | SP | ZW) => return false,
            _ => {}
        }
        if solid.is_some_and(|(class, _)| class == ZW) {
            return true;
        }
        if is_joined {
            return false;
        }
        // LB11 to LB13.
        if a == WJ || b == WJ || a == GL || b == GL && !matches!(a, SP | BA | HY | HH) {
            return false;
        }
        if matches!(b, CL | CP | EX | SY) {
            return false;
        }
        // LB14 and LB15.
        if let Some((class, place)) = solid {
            if class == OP {
                return false;
            }
            let opens = |before: Option<Class>| {
                before.is_none_or(|class| {
                    matches!(class, BK | CR | LF | NL | OP | GL | SP | ZW) || is_quote(class)
                })
            };
            if class == QuPi && opens(self.before(place, 1)) {
                return false;
            }
        }
        let closes = |behind: Option<Class>| {
            behind.is_none_or(|class| {
                matches!(
                    class,
                    SP | GL | WJ | CL | CP | EX | IS | SY | BK | CR | LF | NL | ZW
                ) || is_quote(class)
            })
        };
        if b == QuPf && closes(behind) {
            return false;
        }
        if a == SP && b == IS && behind == Some(NU) {
            return true;
        }
        if b == IS {
            return false;
        }
        // LB16 to LB18.
        if let Some((class, _)) = solid
            && matches!((class, b), (CL | CP, NS) | (B2, B2))
        {
            return false;
        }
        if a == SP {
            return true;
        }
        // LB19 and LB19a.
        let is_wide = |at: usize| self.all.get(at).is_some_and(|base| base.is_wide);
        if matches!(b, QU | QuPf) || matches!(a, QU | QuPi) {
            return false;
        }
        if is_quote(b) && (!last.is_wide || !is_wide(at + 1)) {
            return false;
        }
        if is_quote(a) && (!next.is_wide || at < 2 || !is_wide(at - 2)) {
            return false;
        }
        // LB20 to LB22.
        if a == CB || b == CB {
            return true;
        }
        let two = self.before(at, 2);
        let begins = two.is_none_or(|class| matches!(class, BK | CR | LF | NL | SP | ZW | CB | GL));
        if matches!(a, HY | HH) && begins && is_letter(b) {
            return false;
        }
        if matches!(b, BA | HH | HY | NS | IN) || a == BB || (a, b) == (SY, HL) {
            return false;
        }
        if two == Some(HL) && matches!(a, HY | HH) && b != HL {
            return false;
        }
        // LB23 and LB24.
        let is_picture = |class: Class| matches!(class, ID | EB | EM | IdCn);
        if is_letter(a) && b == NU || a == NU && is_letter(b) {
            return false;
        }
        if a == PR && is_picture(b) || is_picture(a) && b == PO {
            return false;
        }
        let is_sign = |class: Class| matches!(class, PR | PO);
        if is_sign(a) && is_letter(b) || is_letter(a) && is_sign(b) {
            return false;
        }
        // LB25.
        if self.number != Number::None && is_sign(b) || self.number == Number::Digits && b == NU {
            return false;
        }
        let is_number = match b {
            NU => true,
            OP => behind == Some(NU) || behind == Some(IS) && self.class(at + 2) == Some(NU),
            _ => false,
        };
        if is_sign(a) && is_number || matches!(a, HY | IS) && b == NU {
            return false;
        }
        // LB26 to LB29.
        let is_hangul = |class: Class| matches!(class, JL | JV | JT | H2 | H3);
        let holds = match (a, b) {
            (JL, JL | JV | H2 | H3) | (JV | H2, JV | JT) | (JT | H3, JT) => true,
            (a, PO) if is_hangul(a) => true,
            (PR, b) if is_hangul(b) => true,
            (a, b) if (is_letter(a) || a == IS) && is_letter(b) => true,
            (AP, b) if is_syllable(b) => true,
            (a, VF | VI) if is_syllable(a) => true,
            (VI, AK | Dotted) => two.is_some_and(is_syllable),
            (a, b) if is_syllable(a) && is_syllable(b) => behind == Some(VF),
            _ => false,
        };
        if holds {
            return false;
        }
        // LB30 to LB31.
        let is_word = |class: Class| is_letter(class) || class == NU;
        if is_word(a) && b == OP && !next.is_wide || a == CP && !last.is_wide && is_word(b) {
            return false;
        }
        if a == RI && b == RI && self.flags % 2 == 1 {
            return false;
        }
        !(matches!(a, EB | IdCn | AlCn) && b == EM)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn check(line: &str) {
        let mut text = Vec::new();
        let mut expected = Vec::new();
        for part in line.split_whitespace() {
            match part {
                "÷" | "×" => expected.push(part == "÷"),
                code_point => text.push(u32::from_str_radix(code_point, 16).expect("a number")),
            }
        }
        // The end of a text is always one, and its start never.
        assert_eq!(expected.pop(), Some(true));
        assert_eq!(opportunities(&text), expected, "{line}");
    }

    /// Lines of LineBreakTest.txt 17.0.0.
    #[test]
    fn lines_end_where_the_standard_says() {
        for line in [
            "× 0061 × 0308 × 0020 ÷ 0062 ÷",
            "× 0028 × 0020 × 0061 × 0029 × 0021 ÷",
            "× 25CC × 1F8FF ÷",
        ] {
            check(line);
        }
    }

    /// All of them: `UCD=<directory with LineBreakTest.txt> cargo test -- --ignored`.
    #[test]
    #[ignore = "the file is not kept here"]
    fn all_lines_of_the_standards_test() {
        let directory = std::env::var("UCD").expect("a directory");
        let all = std::fs::read_to_string(format!("{directory}/LineBreakTest.txt")).expect("it");
        let lines = all
            .lines()
            .map(|line| line.split('#').next().expect("a part"));
        let mut count = 0;
        for line in lines.filter(|line| !line.trim().is_empty()) {
            check(line);
            count += 1;
        }
        assert!(count > 10_000);
    }
}
