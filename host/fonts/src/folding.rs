//! Names are compared with no regard to case.

/// Unicode's full case folding of `s`: what is left of a character's capital made small. The dotless i folds to itself.
pub fn fold(s: &str) -> String {
    s.chars()
        .flat_map(|c| {
            let same = (c == 'ı').then_some(c);
            let other = (c != 'ı').then(|| c.to_uppercase().flat_map(char::to_lowercase));
            same.into_iter().chain(other.into_iter().flatten())
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn folding() {
        assert_eq!(fold("DejaVu Sans"), "dejavu sans");
        assert_eq!(fold("Straße ΣΑΣς ﬁ K"), "strasse σασσ fi k");
        assert_eq!(fold("ＭＳ ゴシック"), "ｍｓ ゴシック");
        assert_eq!(fold("ı"), "ı");
    }
}
