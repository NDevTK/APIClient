//! What a character is to the shaping of a text: its General_Category (The Unicode Standard §4.5), its script (UAX #24), how it joins with
//! the letters beside it (§9.2 Arabic), and what it is in a text from the right (UAX #9 L4).

use crate::texts::Texts;
use crate::{Runs, asked, mapping, names};
use std::sync::OnceLock;

/// The values of General_Category, in the order of the table.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Category {
    Cc,
    Cf,
    Cn,
    Co,
    Cs,
    Ll,
    Lm,
    Lo,
    Lt,
    Lu,
    Mc,
    Me,
    Mn,
    Nd,
    Nl,
    No,
    Pc,
    Pd,
    Pe,
    Pf,
    Pi,
    Po,
    Ps,
    Sc,
    Sk,
    Sm,
    So,
    Zl,
    Zp,
    Zs,
}

impl Category {
    pub fn is_mark(self) -> bool {
        matches!(self, Category::Mc | Category::Me | Category::Mn)
    }

    pub fn is_letter(self) -> bool {
        matches!(
            self,
            Category::Ll | Category::Lm | Category::Lo | Category::Lt | Category::Lu
        )
    }
}

pub fn category(code_point: u32) -> Category {
    use Category::*;
    const ALL: [Category; 30] = [
        Cc, Cf, Cn, Co, Cs, Ll, Lm, Lo, Lt, Lu, Mc, Me, Mn, Nd, Nl, No, Pc, Pd, Pe, Pf, Pi, Po, Ps,
        Sc, Sk, Sm, So, Zl, Zp, Zs,
    ];
    static RUNS: OnceLock<Runs> = OnceLock::new();
    let runs = RUNS.get_or_init(|| Runs::of(names::CATEGORY));
    ALL[usize::from(runs.class(code_point))]
}

/// A script, by its number in the table.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct Script(u8);

impl Script {
    /// The script of ISO 15924's code, none for one that the database does not have.
    pub fn of_code(code: &[u8; 4]) -> Option<Script> {
        let at = names::SCRIPT_CODES.binary_search(code).ok()?;
        Some(Script(at as u8))
    }

    pub fn code(self) -> &'static [u8; 4] {
        &names::SCRIPT_CODES[usize::from(self.0)]
    }

    /// Whether it is Common or Inherited, which a character of any script may be beside.
    pub fn is_shared(self) -> bool {
        matches!(self.code(), b"Zyyy" | b"Zinh")
    }
}

/// The property Script.
pub fn script(code_point: u32) -> Script {
    static RUNS: OnceLock<Runs> = OnceLock::new();
    let runs = RUNS.get_or_init(|| Runs::of(names::SCRIPT));
    Script(runs.class(code_point))
}

/// The property Script_Extensions, where it names others than the property Script.
pub fn scripts(code_point: u32) -> Option<impl Iterator<Item = Script>> {
    static ALSO: OnceLock<Texts> = OnceLock::new();
    let also = ALSO.get_or_init(|| Texts::new(names::ALSO));
    let all = also.get(code_point)?;
    Some(all.iter().map(|number| Script(*number as u8)))
}

/// The property Joining_Type, with Syriac's letters that have forms of their own beside them (The Unicode Standard §9.3).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Joining {
    /// U
    Never,
    /// T: it is passed over.
    Through,
    /// L: with the letter behind it.
    Next,
    /// R: with the letter before it.
    Last,
    /// D
    Both,
    /// C: with both, and it has no other form.
    Causes,
    /// R, of the group ALAPH.
    Alaph,
    /// R, of the group DALATH RISH.
    Dalath,
}

pub fn joining(code_point: u32) -> Joining {
    use Joining::*;
    const ALL: [Joining; 8] = [Never, Through, Next, Last, Both, Causes, Alaph, Dalath];
    static RUNS: OnceLock<Runs> = OnceLock::new();
    let runs = RUNS.get_or_init(|| Runs::of(names::JOINS));
    ALL[usize::from(runs.class(code_point))]
}

/// The property Default_Ignorable_Code_Point: what shows nothing where a font has no glyph of it.
pub fn is_ignorable(code_point: u32) -> bool {
    code_point >= 0xAD && asked!("Default_Ignorable_Code_Point").has(code_point)
}

/// The property Extended_Pictographic of UTS #51.
pub fn is_pictographic(code_point: u32) -> bool {
    code_point >= 0xA9 && asked!("Extended_Pictographic").has(code_point)
}

/// The property Bidi_Mirroring_Glyph: the character that looks as this one does in a mirror.
pub fn mirrored(code_point: u32) -> Option<u32> {
    static MIRRORS: OnceLock<Box<[(u32, u32)]>> = OnceLock::new();
    let mirrors = MIRRORS.get_or_init(|| mapping(names::MIRRORS));
    let at = mirrors.binary_search_by_key(&code_point, |pair| pair.0);
    at.ok().map(|at| mirrors[at].1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn characters_are_what_the_database_has() {
        let of = |c: char| u32::from(c);
        assert_eq!(category(of('a')), Category::Ll);
        assert_eq!(category(0x301), Category::Mn);
        assert_eq!(category(0x10FFFF), Category::Cn);
        assert_eq!(
            ['a', 'ع', '1', '\u{301}'].map(|c| script(of(c)).code()),
            [b"Latn", b"Arab", b"Zyyy", b"Zinh"]
        );
        let also: Vec<_> = scripts(0x3001).expect("it has").map(Script::code).collect();
        assert!(also.contains(&b"Hani") && also.contains(&b"Kana"));
        assert!(scripts(of('a')).is_none());
        assert_eq!(
            ['ب', 'ا', '\u{64E}', '\u{640}', 'a', '\u{710}'].map(|c| joining(of(c))),
            [
                Joining::Both,
                Joining::Last,
                Joining::Through,
                Joining::Causes,
                Joining::Never,
                Joining::Alaph
            ]
        );
        assert_eq!(
            (mirrored(of('(')), mirrored(of('a'))),
            (Some(of(')')), None)
        );
    }

    #[test]
    fn a_character_comes_apart_by_steps() {
        use crate::normal::parted;
        assert_eq!(parted(0x1E69), Some((0x1E63, Some(0x307))));
        assert_eq!(parted(0x212B), Some((0xC5, None)));
        assert_eq!(parted(0xAC01), Some((0xAC00, Some(0x11A8))));
        assert_eq!(parted(0xAC00), Some((0x1100, Some(0x1161))));
        assert_eq!((parted(0x61), parted(0xFB01)), (None, None));
    }
}
