//! UAX #15 Unicode Normalization Forms.

use crate::names;
use crate::texts::Texts;
use std::sync::OnceLock;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Form {
    Nfc,
    Nfd,
    Nfkc,
    Nfkd,
}

/// The Canonical_Combining_Class of a code point.
pub fn class(code_point: u32) -> u8 {
    static CLASSES: OnceLock<Texts> = OnceLock::new();
    if code_point < 0x300 {
        return 0;
    }
    let classes = CLASSES.get_or_init(|| Texts::new(names::CLASSES));
    classes.get(code_point).map_or(0, |class| class[0] as u8)
}

/// What a code point is made of in one step of its canonical decomposition: another, or one with a mark or a jamo behind it.
pub fn parted(code_point: u32) -> Option<(u32, Option<u32>)> {
    static STEPS: OnceLock<Texts> = OnceLock::new();
    if code_point < 0xA0 {
        return None;
    }
    if let Some([Some(first), Some(vowel), last]) = hangul::decomposed(code_point) {
        return Some(match last {
            Some(last) => (code_point - (last - hangul::T), Some(last)),
            None => (first, Some(vowel)),
        });
    }
    let steps = STEPS.get_or_init(|| Texts::new(names::STEPS));
    let parts = steps.get(code_point)?;
    Some((parts[0], parts.get(1).copied()))
}

/// The one that two become, by the first and the second.
pub fn composed(first: u32, second: u32) -> Option<u32> {
    static PAIRS: OnceLock<Box<[(u32, u32, u32)]>> = OnceLock::new();
    if let Some(syllable) = hangul::composed(first, second) {
        return Some(syllable);
    }
    let pairs = PAIRS.get_or_init(|| {
        let mut numbers = crate::Numbers(names::PAIRS as usize);
        let count = numbers.next();
        let mut pairs: Vec<_> = (0..count)
            .map(|_| (numbers.next(), numbers.next(), numbers.next()))
            .collect();
        pairs.sort_unstable();
        pairs.into()
    });
    let at = pairs.binary_search_by_key(&(first, second), |pair| (pair.0, pair.1));
    at.ok().map(|at| pairs[at].2)
}

/// The Unicode Standard §3.12 Conjoining Jamo Behavior.
mod hangul {
    const S: u32 = 0xAC00;
    const L: u32 = 0x1100;
    const V: u32 = 0x1161;
    pub const T: u32 = 0x11A7;
    const VS: u32 = 21;
    const TS: u32 = 28;
    const LS: u32 = 19;

    pub fn decomposed(code_point: u32) -> Option<[Option<u32>; 3]> {
        let at = code_point.checked_sub(S).filter(|at| *at < LS * VS * TS)?;
        let last = at % TS;
        Some([
            Some(L + at / (VS * TS)),
            Some(V + at % (VS * TS) / TS),
            (last != 0).then_some(T + last),
        ])
    }

    pub fn composed(first: u32, second: u32) -> Option<u32> {
        let place = |c: u32, base: u32, count: u32| c.checked_sub(base).filter(|at| *at < count);
        if let (Some(l), Some(v)) = (place(first, L, LS), place(second, V, VS)) {
            return Some(S + (l * VS + v) * TS);
        }
        let open = place(first, S, LS * VS * TS).filter(|at| at % TS == 0)?;
        let last = place(second, T, TS).filter(|at| *at != 0)?;
        Some(S + open + last)
    }
}

/// Normalizes a text a code point at a time. A surrogate that is no half of a pair is one like any other.
pub struct Normalizer {
    form: Form,
    /// A starter and the marks behind it, whose order and composition what comes next still decides; each with its class.
    held: Vec<(u32, u8)>,
}

impl Normalizer {
    pub fn new(form: Form) -> Normalizer {
        Normalizer {
            form,
            held: Vec::new(),
        }
    }

    pub fn push(&mut self, code_point: u32, out: &mut Vec<u32>) {
        static CANONICAL: OnceLock<Texts> = OnceLock::new();
        static COMPATIBILITY: OnceLock<Texts> = OnceLock::new();
        // Nothing below it comes apart or has a class.
        if code_point < 0xA0 {
            return self.put(code_point, out);
        }
        if let Some(parts) = hangul::decomposed(code_point) {
            return parts.into_iter().flatten().for_each(|c| self.put(c, out));
        }
        let compatible = matches!(self.form, Form::Nfkc | Form::Nfkd)
            .then(|| COMPATIBILITY.get_or_init(|| Texts::new(names::COMPATIBILITY)))
            .and_then(|texts| texts.get(code_point));
        let canonical = || CANONICAL.get_or_init(|| Texts::new(names::CANONICAL));
        match compatible.or_else(|| canonical().get(code_point)) {
            Some(parts) => parts.iter().for_each(|c| self.put(*c, out)),
            None => self.put(code_point, out),
        }
    }

    fn put(&mut self, code_point: u32, out: &mut Vec<u32>) {
        let class = class(code_point);
        if class == 0 {
            self.settle();
            // Two starters become one only where nothing stands between them.
            if let [(first, 0)] = self.held[..]
                && matches!(self.form, Form::Nfc | Form::Nfkc)
                && let Some(one) = composed(first, code_point)
            {
                self.held[0].0 = one;
                return;
            }
            out.extend(self.held.drain(..).map(|(c, _)| c));
        }
        self.held.push((code_point, class));
    }

    /// The Canonical Ordering Algorithm and the Canonical Composition Algorithm (The Unicode Standard, D109 and D117) for what is
    /// held.
    fn settle(&mut self) {
        let marks = self.held.partition_point(|(_, class)| *class == 0);
        self.held[marks..].sort_by_key(|(_, class)| *class);
        let is_composed = matches!(self.form, Form::Nfc | Form::Nfkc);
        let Some(&(mut starter, 0)) = self.held.first().filter(|_| is_composed) else {
            return;
        };
        let mut last = 0;
        self.held.retain(|&(mark, class)| {
            if class == 0 {
                return true;
            }
            if last < class
                && let Some(one) = composed(starter, mark)
            {
                starter = one;
                return false;
            }
            last = class;
            true
        });
        self.held[0].0 = starter;
    }

    pub fn finish(mut self, out: &mut Vec<u32>) {
        self.settle();
        out.extend(self.held.into_iter().map(|(c, _)| c));
    }
}

/// The normalization of a whole text.
pub fn normalized(text: impl IntoIterator<Item = u32>, form: Form) -> Vec<u32> {
    let (mut normalizer, mut out) = (Normalizer::new(form), Vec::new());
    for code_point in text {
        normalizer.push(code_point, &mut out);
    }
    normalizer.finish(&mut out);
    out
}

#[cfg(test)]
mod tests {
    use super::{Form, normalized};

    #[test]
    fn a_text_has_four_forms() {
        let of = |text: &str, form| {
            let made = normalized(text.chars().map(u32::from), form);
            made.into_iter()
                .filter_map(char::from_u32)
                .collect::<String>()
        };
        for (text, nfc, nfd, nfkc, nfkd) in [
            ("\u{E9}", "\u{E9}", "e\u{301}", "\u{E9}", "e\u{301}"),
            (
                "\u{1E9B}\u{323}",
                "\u{1E9B}\u{323}",
                "\u{17F}\u{323}\u{307}",
                "\u{1E69}",
                "s\u{323}\u{307}",
            ),
            ("\u{FB01}", "\u{FB01}", "\u{FB01}", "fi", "fi"),
            ("\u{212B}", "\u{C5}", "A\u{30A}", "\u{C5}", "A\u{30A}"),
            (
                "\u{D55C}",
                "\u{D55C}",
                "\u{1112}\u{1161}\u{11AB}",
                "\u{D55C}",
                "\u{1112}\u{1161}\u{11AB}",
            ),
            (
                "a\u{315}\u{300}\u{5AE}b",
                "\u{E0}\u{5AE}\u{315}b",
                "a\u{5AE}\u{300}\u{315}b",
                "\u{E0}\u{5AE}\u{315}b",
                "a\u{5AE}\u{300}\u{315}b",
            ),
            (
                "\u{958}",
                "\u{915}\u{93C}",
                "\u{915}\u{93C}",
                "\u{915}\u{93C}",
                "\u{915}\u{93C}",
            ),
        ] {
            assert_eq!(of(text, Form::Nfc), nfc, "NFC of {text:?}");
            assert_eq!(of(text, Form::Nfd), nfd, "NFD of {text:?}");
            assert_eq!(of(text, Form::Nfkc), nfkc, "NFKC of {text:?}");
            assert_eq!(of(text, Form::Nfkd), nfkd, "NFKD of {text:?}");
        }
    }
}
