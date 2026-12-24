//! A question to the machine's fonts, in font_platform.c's form. A page chooses it.

use crate::Refused;

/// SkFontStyle: a CSS weight of 1 to 1000, a width of 1 to 9 and a slant.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Style {
    pub weight: i32,
    pub width: i32,
    pub slant: i32,
}

impl Style {
    fn is_one(self) -> bool {
        (1..=1000).contains(&self.weight)
            && (1..=9).contains(&self.width)
            && (0..=2).contains(&self.slant)
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum Question<'a> {
    /// SkFontMgr::matchFamilyStyle.
    Family(&'a str, Style),
    /// gfx::GetFallbackFontForChar.
    Character(u32, &'a str),
    /// The font service's MatchFontByPostscriptNameOrFullFontName.
    Unique(&'a str),
}

/// The longest name a question holds: Skia's kMaxFontFamilyLength.
const NAME_MAX: usize = 2048;
/// Five words, then the name.
const QUESTION_HEAD: usize = 20;
pub const QUESTION_MAX: usize = QUESTION_HEAD + NAME_MAX;

fn word(b: &[u8], at: usize) -> u32 {
    u32::from_le_bytes(b[at..at + 4].try_into().expect("four bytes"))
}

impl Question<'_> {
    pub fn of(b: &[u8]) -> Result<Question<'_>, Refused> {
        if b.len() < QUESTION_HEAD || b.len() > QUESTION_MAX {
            return Err(Refused("a font question of no question's length"));
        }
        let name = std::str::from_utf8(&b[QUESTION_HEAD..])
            .map_err(|_| Refused("a font question whose name is not UTF-8"))?;
        if name.contains('\0') {
            return Err(Refused("a font question whose name holds a NUL"));
        }
        let style = Style {
            weight: word(b, 4) as i32,
            width: word(b, 8) as i32,
            slant: word(b, 12) as i32,
        };
        if !style.is_one() {
            return Err(Refused("a font question of a style that is none"));
        }
        match word(b, 0) {
            0 => Ok(Question::Family(name, style)),
            1 if word(b, 16) <= 0x10_FFFF => Ok(Question::Character(word(b, 16), name)),
            2 => Ok(Question::Unique(name)),
            _ => Err(Refused("a font question of no kind")),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn question(kind: u32, style: Style, c: u32, name: &str) -> Vec<u8> {
        let mut q = Vec::new();
        for v in [
            kind,
            style.weight as u32,
            style.width as u32,
            style.slant as u32,
            c,
        ] {
            q.extend_from_slice(&v.to_le_bytes());
        }
        q.extend_from_slice(name.as_bytes());
        q
    }

    const REGULAR: Style = Style {
        weight: 400,
        width: 5,
        slant: 0,
    };

    #[test]
    fn a_question_is_input() {
        let thin = Style {
            weight: 0,
            ..REGULAR
        };
        for (q, why) in [
            (vec![0; 19], "length"),
            (vec![0; QUESTION_MAX + 1], "length"),
            (question(3, REGULAR, 0, "a"), "kind"),
            (question(1, REGULAR, 0x11_0000, ""), "kind"),
            (question(0, REGULAR, 0, "a\0b"), "NUL"),
            (question(0, thin, 0, "a"), "style"),
        ] {
            let m = Question::of(&q).expect_err("a malformed question was taken");
            assert!(m.0.contains(why), "{} for {why}", m.0);
        }
    }
}
