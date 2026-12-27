//! UAX #9 Unicode Bidirectional Algorithm: the level of each character of a paragraph, from which a line's order comes.

use crate::texts::Texts;
use crate::{Runs, asked, names};
use std::sync::OnceLock;

/// The Bidirectional Character Types of Table 4, in the order of the table that has them.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Class {
    L,
    R,
    Al,
    En,
    Es,
    Et,
    An,
    Cs,
    Nsm,
    Bn,
    B,
    S,
    Ws,
    On,
    Lre,
    Lro,
    Rle,
    Rlo,
    Pdf,
    Lri,
    Rli,
    Fsi,
    Pdi,
}

fn class(code_point: u32) -> Class {
    use Class::*;
    const ALL: [Class; 23] = [
        L, R, Al, En, Es, Et, An, Cs, Nsm, Bn, B, S, Ws, On, Lre, Lro, Rle, Rlo, Pdf, Lri, Rli,
        Fsi, Pdi,
    ];
    static RUNS: OnceLock<Runs> = OnceLock::new();
    let runs = RUNS.get_or_init(|| Runs::of(names::BIDI));
    ALL[usize::from(runs.class(code_point))]
}

impl Class {
    fn begins_isolate(self) -> bool {
        matches!(self, Class::Lri | Class::Rli | Class::Fsi)
    }

    /// What X9 takes out of the text.
    fn is_removed(self) -> bool {
        use Class::*;
        matches!(self, Lre | Lro | Rle | Rlo | Pdf | Bn)
    }

    /// "NI"
    fn is_neutral(self) -> bool {
        use Class::*;
        matches!(self, B | S | Ws | On | Lri | Rli | Fsi | Pdi)
    }
}

/// BD2: how deep embeddings go.
const DEEPEST: u8 = 125;

/// The level of each code point of a text, whose paragraphs begin at `base` where that is given, or else at what P2 and P3 find for each.
/// What X9 takes out has the level of what is behind it. A paragraph ends with a separator (B).
pub fn levels(text: &[u32], base: Option<bool>) -> Vec<u8> {
    let classes: Vec<Class> = text.iter().map(|c| class(*c)).collect();
    let mut levels = Vec::with_capacity(text.len());
    let paragraphs = classes.split_inclusive(|class| *class == Class::B);
    for classes in paragraphs {
        let start = levels.len();
        let text = &text[start..start + classes.len()];
        let base = base.unwrap_or_else(|| first_strong(classes) == Some(true));
        paragraph(text, classes, u8::from(base), &mut levels);
    }
    levels
}

/// The direction of a paragraph by P2 and P3, or none for one without a strong character.
pub fn base(text: &[u32]) -> Option<bool> {
    first_strong(&text.iter().map(|c| class(*c)).collect::<Vec<_>>())
}

/// P2 and P3: whether the first strong character that is in no isolate goes from the right. For X5c the classes from the isolate's own on.
fn first_strong(classes: &[Class]) -> Option<bool> {
    let mut depth = 0_usize;
    for class in classes {
        match class {
            Class::L if depth == 0 => return Some(false),
            Class::R | Class::Al if depth == 0 => return Some(true),
            Class::Pdi if depth == 0 => return None,
            Class::Pdi => depth -= 1,
            class if class.begins_isolate() => depth += 1,
            _ => {}
        }
    }
    None
}

/// An entry of the "directional status stack".
struct Status {
    level: u8,
    overrides: Option<Class>,
    is_isolate: bool,
}

fn paragraph(text: &[u32], given: &[Class], base: u8, levels: &mut Vec<u8>) {
    let start = levels.len();
    let mut classes = given.to_vec();
    levels.extend(explicit(given, &mut classes, base));
    let levels = &mut levels[start..];
    let runs: Vec<_> = sequences(given, levels)
        .into_iter()
        .map(|run| (beside(given, levels, &run, base), run))
        .collect();
    for (beside, run) in runs {
        resolve(text, &mut classes, levels, &run, beside);
    }
    // L1 1 and 2: separators, with the spaces before them.
    let mut is_end = false;
    for i in (0..given.len()).rev() {
        let class = given[i];
        is_end = matches!(class, Class::B | Class::S)
            || is_end && (class == Class::Ws || class.begins_isolate() || class == Class::Pdi)
            || is_end && class.is_removed();
        if is_end {
            levels[i] = base;
        }
    }
    // X9: what was taken out goes with what is behind it, as ICU has it in Chrome 159.
    let mut last = base;
    for (level, class) in levels.iter_mut().zip(given).rev() {
        if class.is_removed() {
            *level = last;
        }
        last = *level;
    }
}

/// X1 to X8.
fn explicit(given: &[Class], classes: &mut [Class], base: u8) -> Vec<u8> {
    let mut levels = Vec::with_capacity(given.len());
    let mut open = vec![Status {
        level: base,
        overrides: None,
        is_isolate: false,
    }];
    let (mut more_isolates, mut more_embeddings, mut isolates) = (0_usize, 0_usize, 0_usize);
    for (i, class) in given.iter().copied().enumerate() {
        let last = open.last().expect("the paragraph's own stays");
        let (level, overrides) = (last.level, last.overrides);
        // The least level above it that is odd, or even.
        let next = |is_rtl: bool| match is_rtl {
            true => (level + 1) | 1,
            false => (level + 2) & !1,
        };
        levels.push(level);
        match class {
            Class::Rle | Class::Lre | Class::Rlo | Class::Lro => {
                let is_rtl = matches!(class, Class::Rle | Class::Rlo);
                let new = next(is_rtl);
                if new <= DEEPEST && more_isolates == 0 && more_embeddings == 0 {
                    open.push(Status {
                        level: new,
                        overrides: match class {
                            Class::Rlo => Some(Class::R),
                            Class::Lro => Some(Class::L),
                            _ => None,
                        },
                        is_isolate: false,
                    });
                } else if more_isolates == 0 {
                    more_embeddings += 1;
                }
            }
            Class::Rli | Class::Lri | Class::Fsi => {
                let is_rtl = match class {
                    Class::Fsi => first_strong(&given[i + 1..]) == Some(true),
                    class => class == Class::Rli,
                };
                if let Some(own) = overrides {
                    classes[i] = own;
                }
                let new = next(is_rtl);
                if new <= DEEPEST && more_isolates == 0 && more_embeddings == 0 {
                    isolates += 1;
                    open.push(Status {
                        level: new,
                        overrides: None,
                        is_isolate: true,
                    });
                } else {
                    more_isolates += 1;
                }
            }
            Class::Pdi => {
                if more_isolates > 0 {
                    more_isolates -= 1;
                } else if isolates > 0 {
                    more_embeddings = 0;
                    while !open.pop().expect("an isolate is open").is_isolate {}
                    isolates -= 1;
                }
                let last = open.last().expect("the paragraph's own stays");
                levels[i] = last.level;
                if let Some(own) = last.overrides {
                    classes[i] = own;
                }
            }
            Class::Pdf => {
                if more_isolates > 0 {
                } else if more_embeddings > 0 {
                    more_embeddings -= 1;
                } else if !last.is_isolate && open.len() > 1 {
                    open.pop();
                }
            }
            Class::B => levels[i] = base,
            Class::Bn => {}
            _ => {
                if let Some(own) = overrides {
                    classes[i] = own;
                }
            }
        }
    }
    levels
}

/// X10: the isolating run sequences, each as the places of its characters.
fn sequences(given: &[Class], levels: &[u8]) -> Vec<Vec<usize>> {
    // Runs of one level, those that an isolate goes on from waiting for its end.
    let mut all: Vec<Vec<usize>> = Vec::new();
    let mut waiting: Vec<usize> = Vec::new();
    let mut now: Option<usize> = None;
    let mut last = None;
    for (i, class) in given.iter().copied().enumerate() {
        if class.is_removed() {
            continue;
        }
        let is_new = last.is_none_or(|last: usize| levels[last] != levels[i]);
        if is_new {
            let ends = class == Class::Pdi;
            let own = waiting.last().copied().filter(|_| ends);
            // The end of an isolate that is as deep as its beginning.
            let own = own.filter(|own| {
                let begins = *all[*own].last().expect("a sequence has a character");
                levels[begins] == levels[i]
            });
            now = Some(own.unwrap_or_else(|| {
                all.push(Vec::new());
                all.len() - 1
            }));
        }
        let own = now.expect("the first one is new");
        if class == Class::Pdi && waiting.last() == Some(&own) {
            waiting.pop();
        }
        all[own].push(i);
        if class.begins_isolate() {
            waiting.push(own);
        }
        last = Some(i);
    }
    all
}

/// X10: the levels of what is before a sequence and behind it, by which its ends have a direction.
fn beside(given: &[Class], levels: &[u8], run: &[usize], base: u8) -> [u8; 2] {
    let (first, last) = (run[0], run[run.len() - 1]);
    let is_there = |i: &usize| !given[*i].is_removed();
    let before = (0..first).rev().find(is_there);
    let after = match given[last].begins_isolate() {
        true => None,
        false => (last + 1..given.len()).find(is_there),
    };
    [before, after].map(|i| i.map_or(base, |i| levels[i]))
}

/// W1 to W7, N0 to N2, and I1 and I2 over one sequence.
fn resolve(
    text: &[u32],
    classes: &mut [Class],
    levels: &mut [u8],
    run: &[usize],
    [before, after]: [u8; 2],
) {
    let level = levels[run[0]];
    let of = |level: u8| if level & 1 == 1 { Class::R } else { Class::L };
    let ends = [of(level.max(before)), of(level.max(after))];
    let own = of(level);
    let mut of_run: Vec<Class> = run.iter().map(|i| classes[*i]).collect();
    weak(&mut of_run, ends[0]);
    brackets(text, run, &mut of_run, own, ends[0], |i| {
        classes[i] == Class::Nsm
    });
    // N1 and N2.
    let mut i = 0;
    while i < of_run.len() {
        if !of_run[i].is_neutral() {
            i += 1;
            continue;
        }
        let rest = &of_run[i..];
        let end = i + rest.iter().take_while(|class| class.is_neutral()).count();
        let sides = [
            if i == 0 {
                ends[0]
            } else {
                strong_of(of_run[i - 1])
            },
            of_run.get(end).map_or(ends[1], |class| strong_of(*class)),
        ];
        let new = if sides[0] == sides[1] { sides[0] } else { own };
        of_run[i..end].fill(new);
        i = end;
    }
    for (i, class) in run.iter().zip(of_run) {
        levels[*i] += match (level & 1, class) {
            (0, Class::R) | (1, Class::L | Class::En | Class::An) => 1,
            (0, Class::En | Class::An) => 2,
            _ => 0,
        };
    }
}

/// Numbers count as R beside neutrals and brackets.
fn strong_of(class: Class) -> Class {
    match class {
        Class::En | Class::An | Class::Al => Class::R,
        class => class,
    }
}

/// W1 to W7
fn weak(classes: &mut [Class], begins: Class) {
    use Class::*;
    let mut last = begins;
    for class in classes.iter_mut() {
        if *class == Nsm {
            *class = if last.begins_isolate() || last == Pdi {
                On
            } else {
                last
            };
        }
        last = *class;
    }
    let mut strong = begins;
    for class in classes.iter_mut() {
        match class {
            L | R | Al => strong = *class,
            En if strong == Al => *class = An,
            _ => {}
        }
    }
    classes
        .iter_mut()
        .filter(|class| **class == Al)
        .for_each(|class| *class = R);
    for i in 1..classes.len().max(1) - 1 {
        classes[i] = match [classes[i - 1], classes[i], classes[i + 1]] {
            [En, Es | Cs, En] => En,
            [An, Cs, An] => An,
            [_, own, _] => own,
        };
    }
    let mut i = 0;
    while i < classes.len() {
        if classes[i] != Et {
            i += 1;
            continue;
        }
        let end = i + classes[i..]
            .iter()
            .take_while(|class| **class == Et)
            .count();
        let is_beside = i > 0 && classes[i - 1] == En || classes.get(end) == Some(&En);
        classes[i..end].fill(if is_beside { En } else { On });
        i = end;
    }
    let mut strong = begins;
    for class in classes {
        match class {
            Es | Cs => *class = On,
            L | R => strong = *class,
            En if strong == L => *class = L,
            _ => {}
        }
    }
}

/// The other half of a bracket, and whether this one opens: Bidi_Paired_Bracket, with the canonical equivalents of angle brackets as one.
pub fn bracket(c: u32) -> Option<(u32, bool)> {
    static ALL: OnceLock<Texts> = OnceLock::new();
    let row = ALL.get_or_init(|| Texts::new(names::BRACKETS)).get(c)?[0];
    Some((plain(row / 2), row & 1 == 1))
}

fn plain(c: u32) -> u32 {
    match c {
        0x2329 => 0x3008,
        0x232A => 0x3009,
        c => c,
    }
}

/// N0: a pair of brackets has one direction, by what is in it and before it. `is_mark`: whether a character was NSM before W1.
fn brackets(
    text: &[u32],
    run: &[usize],
    classes: &mut [Class],
    own: Class,
    begins: Class,
    is_mark: impl Fn(usize) -> bool,
) {
    // BD16: no more than so many are open at a time.
    const MOST: usize = 63;
    let (mut open, mut pairs) = (Vec::new(), Vec::new());
    for (i, at) in run.iter().enumerate() {
        let c = text[*at];
        let Some((other, opens)) = bracket(c).filter(|_| classes[i] == Class::On) else {
            continue;
        };
        if opens {
            if open.len() == MOST {
                break;
            }
            open.push((other, i));
        } else if let Some(at) = open.iter().rposition(|(other, _)| *other == plain(c)) {
            pairs.push((open[at].1, i));
            open.truncate(at);
        }
    }
    pairs.sort_unstable();
    for (first, last) in pairs {
        let inside = classes[first + 1..last]
            .iter()
            .map(|class| strong_of(*class));
        let strong: Vec<Class> = inside
            .filter(|class| matches!(class, Class::L | Class::R))
            .collect();
        let new = if strong.contains(&own) {
            own
        } else if strong.is_empty() {
            continue;
        } else {
            let before = classes[..first].iter().rev().map(|class| strong_of(*class));
            let mut before = before.filter(|class| matches!(class, Class::L | Class::R));
            match before.next().unwrap_or(begins) {
                before if before != own => before,
                _ => own,
            }
        };
        for at in [first, last] {
            classes[at] = new;
            let marks = run[at + 1..].iter().take_while(|i| is_mark(**i)).count();
            classes[at + 1..=at + marks].fill(new);
        }
    }
}

/// L2: the order in which the parts of a line stand from the left, by their levels.
pub fn order(levels: &[u8]) -> Vec<usize> {
    let mut order: Vec<usize> = (0..levels.len()).collect();
    let most = levels.iter().copied().max().unwrap_or(0);
    let least = levels.iter().copied().filter(|level| level & 1 == 1).min();
    for level in (least.unwrap_or(1)..=most).rev() {
        let mut i = 0;
        while i < order.len() {
            let own = order[i..]
                .iter()
                .take_while(|at| levels[**at] >= level)
                .count();
            order[i..i + own].reverse();
            i += own.max(1);
        }
    }
    order
}

/// The direction that a character has strongly: whether it goes from right to left (R and AL), or none for one that goes with others.
pub fn strong(code_point: u32) -> Option<bool> {
    if asked!(names::BIDI_L).has(code_point) {
        return Some(false);
    }
    asked!(names::BIDI_R).has(code_point).then_some(true)
}

#[cfg(test)]
mod tests {
    use super::{levels, order, strong};

    #[test]
    fn letters_have_one_and_digits_have_none() {
        let of = |c: char| strong(c.into());
        assert_eq!(['a', 'é', '中'].map(of), [Some(false); 3]);
        assert_eq!(['א', 'ع', '\u{200F}'].map(of), [Some(true); 3]);
        assert_eq!(['1', ' ', '.', '١', '\u{301}'].map(of), [None; 5]);
    }

    #[test]
    fn a_text_has_the_levels_of_the_algorithm() {
        let of = |text: &str| levels(&text.chars().map(u32::from).collect::<Vec<_>>(), None);
        assert_eq!(of("a \u{5D0}1 b"), [0, 0, 1, 2, 0, 0]);
        assert_eq!(of("\u{5D0} (a) 12"), [1, 1, 1, 2, 1, 1, 2, 2]);
        assert_eq!(of("a\u{2067}b\u{2069}\u{5D0}"), [0, 0, 2, 0, 1]);
        assert_eq!(order(&[0, 1, 2, 1, 0]), [0, 3, 2, 1, 4]);
        assert_eq!(order(&[1, 1, 2, 2]), [2, 3, 1, 0]);
    }

    /// All of them: `UCD=<directory with BidiCharacterTest.txt> cargo test -- --ignored`.
    #[test]
    #[ignore = "the file is not kept here"]
    fn all_texts_of_the_standards_test() {
        let directory = std::env::var("UCD").expect("a directory");
        let all = std::fs::read_to_string(format!("{directory}/BidiCharacterTest.txt"));
        let all = all.expect("it");
        let mut count = 0;
        for line in all
            .lines()
            .filter(|line| !line.starts_with('#') && line.contains(';'))
        {
            let parts: Vec<&str> = line.split(';').collect();
            let c = |c: &str| u32::from_str_radix(c, 16).expect("a code point");
            let text: Vec<u32> = parts[0].split(' ').map(c).collect();
            let base = ["0", "1"].iter().position(|base| *base == parts[1]);
            let mut found = levels(&text, base.map(|base| base == 1));
            // L1 4: what is at the end of the line.
            let end = text.iter().rposition(|c| {
                let class = super::class(*c);
                let is_isolate = class.begins_isolate() || class == super::Class::Pdi;
                !(is_isolate || class.is_removed() || class == super::Class::Ws)
            });
            found[end.map_or(0, |end| end + 1)..].fill(parts[2].parse().expect("a level"));
            for (expected, found) in parts[3].split(' ').zip(&found) {
                assert!(expected == "x" || expected == found.to_string(), "{line}");
            }
            count += 1;
        }
        assert!(count > 90_000);
    }
}
