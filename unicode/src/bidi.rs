//! UAX #9, Table 4 Bidirectional Character Types, as far as a text's own direction asks it.

use crate::{asked, names};

/// The direction that a character has strongly: whether it goes from right to left (R and AL), or none for one that goes with others.
pub fn strong(code_point: u32) -> Option<bool> {
    if asked!(names::BIDI_L).has(code_point) {
        return Some(false);
    }
    asked!(names::BIDI_R).has(code_point).then_some(true)
}

#[cfg(test)]
mod tests {
    use super::strong;

    #[test]
    fn letters_have_one_and_digits_have_none() {
        let of = |c: char| strong(c.into());
        assert_eq!(['a', 'é', '中'].map(of), [Some(false); 3]);
        assert_eq!(['א', 'ع', '\u{200F}'].map(of), [Some(true); 3]);
        assert_eq!(['1', ' ', '.', '١', '\u{301}'].map(of), [None; 5]);
    }
}
