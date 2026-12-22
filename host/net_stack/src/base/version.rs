//! base::Version (Chromium base/version.cc at 159.0.8154.112): a dotted list of unsigned components.

use std::cmp::Ordering;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Version {
    components: Vec<u32>,
}

impl Version {
    /// Version(string): None where base::Version is invalid. Every component is decimal digits that fit 32 bits
    /// with no sign, and the first has no leading zero.
    pub fn parse(version_str: &str) -> Option<Self> {
        let mut components = Vec::new();
        for (i, number) in version_str.split('.').enumerate() {
            if number.is_empty() || !number.bytes().all(|b| b.is_ascii_digit()) {
                return None;
            }
            let num: u32 = number.parse().ok()?;
            if i == 0 && num.to_string() != number {
                return None;
            }
            components.push(num);
        }
        Some(Self { components })
    }

    pub fn components(&self) -> &[u32] {
        &self.components
    }
}

impl Ord for Version {
    /// CompareTo: component by component; the longer version is greater only if a component past the shorter
    /// one's length is non-zero.
    fn cmp(&self, other: &Self) -> Ordering {
        let (a, b) = (&self.components, &other.components);
        let count = a.len().min(b.len());
        a[..count].cmp(&b[..count]).then_with(|| {
            if a[count..].iter().any(|&c| c > 0) {
                Ordering::Greater
            } else if b[count..].iter().any(|&c| c > 0) {
                Ordering::Less
            } else {
                Ordering::Equal
            }
        })
    }
}

impl PartialOrd for Version {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

/// base/version_unittest.cc's GetVersionFromString and Compare rows that a component-only Version can take (it
/// has no wildcard comparison).
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn get_version_from_string() {
        let cases: &[(&str, &[u32])] = &[
            ("", &[]),
            (" ", &[]),
            ("\t", &[]),
            ("\n", &[]),
            ("  ", &[]),
            (".", &[]),
            (" . ", &[]),
            ("0", &[0]),
            ("0.", &[]),
            ("0.0", &[0, 0]),
            ("4294967295.0", &[4294967295, 0]),
            ("4294967296.0", &[]),
            ("-1.0", &[]),
            ("1.-1.0", &[]),
            ("1,--1.0", &[]),
            ("+1.0", &[]),
            ("1.+1.0", &[]),
            ("1+1.0", &[]),
            ("++1.0", &[]),
            ("1.0a", &[]),
            ("1.2.3.4.5.6.7.8.9.0", &[1, 2, 3, 4, 5, 6, 7, 8, 9, 0]),
            ("02.1", &[]),
            ("0.01", &[0, 1]),
            ("f.1", &[]),
            ("15.007.20011", &[15, 7, 20011]),
            ("15.5.28.130162", &[15, 5, 28, 130162]),
        ];
        for &(input, components) in cases {
            let version = Version::parse(input);
            if components.is_empty() {
                assert!(version.is_none(), "{input:?}");
            } else {
                assert_eq!(version.unwrap().components(), components, "{input:?}");
            }
        }
    }

    #[test]
    fn compare() {
        let cases: &[(&str, &str, Ordering)] = &[
            ("1.0", "1.0", Ordering::Equal),
            ("1.0", "0.0", Ordering::Greater),
            ("1.0", "2.0", Ordering::Less),
            ("1.0", "1.1", Ordering::Less),
            ("1.1", "1.0", Ordering::Greater),
            ("1.0", "1.0.1", Ordering::Less),
            ("1.1", "1.0.1", Ordering::Greater),
            ("1.1", "1.0.1", Ordering::Greater),
            ("1.0.0", "1.0", Ordering::Equal),
            ("1.0.3", "1.0.20", Ordering::Less),
            ("11.0.10", "15.007.20011", Ordering::Less),
            ("11.0.10", "15.5.28.130162", Ordering::Less),
            ("15.5.28.130162", "15.5.28.130162", Ordering::Equal),
        ];
        for &(lhs, rhs, expected) in cases {
            let (a, b) = (Version::parse(lhs).unwrap(), Version::parse(rhs).unwrap());
            assert_eq!(a.cmp(&b), expected, "{lhs} vs {rhs}");
        }
    }
}
