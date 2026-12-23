//! Strings as fontconfig compares them (fcstr.c): with no regard to case, by Unicode's full case folding, and where a caller says
//! so to blanks.

use std::sync::Arc;

/// A string, and it folded: with its blanks and without.
#[derive(Clone, Debug)]
pub struct Text(Arc<Folded>);

#[derive(Debug)]
struct Folded {
    is: String,
    folded: String,
    tight: String,
}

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

impl Text {
    pub fn new(s: &str) -> Text {
        let folded = fold(s);
        Text(Arc::new(Folded {
            is: s.to_owned(),
            tight: folded.replace(' ', ""),
            folded,
        }))
    }

    pub fn as_str(&self) -> &str {
        &self.0.is
    }

    /// Folded, which FcStrCmpIgnoreCase compares.
    pub fn folded(&self) -> &str {
        &self.0.folded
    }

    /// Folded and without its blanks, which FcStrCmpIgnoreBlanksAndCase compares.
    pub fn tight(&self) -> &str {
        &self.0.tight
    }
}

impl PartialEq for Text {
    fn eq(&self, other: &Text) -> bool {
        self.0.is == other.0.is
    }
}

/// FcStrGlobMatch: `*` for any bytes and `?` for one, over the whole string.
pub fn glob(glob: &[u8], s: &[u8]) -> bool {
    // The last `*` met and what of the string it takes, which a mismatch after it lengthens.
    let (mut g, mut at, mut star) = (0, 0, None);
    while at < s.len() {
        match glob.get(g) {
            Some(b'*') => {
                star = Some((g, at));
                g += 1;
            }
            Some(&c) if c == b'?' || c == s[at] => {
                g += 1;
                at += 1;
            }
            _ => {
                let Some((from, taken)) = star else {
                    return false;
                };
                star = Some((from, taken + 1));
                g = from + 1;
                at = taken + 1;
            }
        }
    }
    glob[g..].iter().all(|&c| c == b'*')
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
        assert_eq!(Text::new("Noto  Sans CJK").tight(), "notosanscjk");
    }

    #[test]
    fn globs() {
        for (g, s, want) in [
            ("/usr/*.ttf", "/usr/share/a.ttf", true),
            ("/usr/*.ttf", "/usr/share/a.otf", false),
            ("*a*b", "xaab", true),
            ("*a*b", "xaabc", false),
            ("?b*", "ab", true),
            ("", "", true),
            ("", "a", false),
            ("*", "", true),
        ] {
            assert_eq!(glob(g.as_bytes(), s.as_bytes()), want, "{g} {s}");
        }
    }
}
