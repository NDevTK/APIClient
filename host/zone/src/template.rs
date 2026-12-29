//! An address's path as an endpoint's template (docs/spec/tool-output.md): which of its segments are parameters.

use std::cmp::Ordering;
use std::collections::{HashMap, HashSet};

use apiclient_view::endpoint::{Basis, Part};

/// The shortest hexadecimal string read as an identifier: 64 bits, which a word spelled in a to f does not reach.
const LONG_HEX: usize = 16;

/// The identifier the segment `s` is by its look, and the file extensions after it: a UUID (RFC 9562 §4 UUID Format)
/// with any, a long hexadecimal string, or a decimal number, which a file's address holds as a size or a folder and is
/// no guess there. The user's judgment, and for a file the addresses counted in docs/spec/tool-output.md; no other look
/// of a segment decides a group.
pub fn identifier(s: &str, file: bool) -> Option<(&str, &str)> {
    let hex = |t: &str| !t.is_empty() && t.bytes().all(|b| b.is_ascii_hexdigit());
    let uuid = |t: &str| {
        let groups: Vec<&str> = t.split('-').collect();
        let lengths: Vec<usize> = groups.iter().map(|g| g.len()).collect();
        lengths == [8, 4, 4, 4, 12] && groups.into_iter().all(hex)
    };
    let extension = |t: &str| !t.is_empty() && t.bytes().all(|b| b.is_ascii_alphanumeric());
    let (id, behind) = s.split_at(s.find('.').unwrap_or(s.len()));
    if uuid(id) && behind.split('.').skip(1).all(extension) {
        return Some((id, behind));
    }
    let number = !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
    let named = if number {
        !file
    } else {
        s.len() >= LONG_HEX && hex(s)
    };
    named.then_some((s, ""))
}

/// Part of a path: the page's bytes, or an unknown it holds.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Piece {
    Text(String),
    Hole {
        /// The member that it was read from, where it was from one.
        name: Option<String>,
        values: Vec<String>,
    },
}

/// Params' names in one template, each called once.
#[derive(Default)]
struct Names {
    /// The segment before, where it is a plain word: letters, with `-` or `_` between them.
    after: String,
    taken: HashSet<String>,
    /// How many wanted each name.
    wanted: HashMap<String, usize>,
}

impl Names {
    fn param(&mut self, (before, behind): (String, String), wanted: String, basis: Basis) -> Part {
        self.after.clear();
        let count = self.wanted.entry(wanted.clone()).or_default();
        let name = loop {
            *count += 1;
            let name = match *count {
                1 => wanted.clone(),
                k => format!("{wanted} {k}"),
            };
            if self.taken.insert(name.clone()) {
                break name;
            }
        };
        Part::Param {
            before,
            behind,
            name,
            basis,
        }
    }

    fn literal(&mut self, text: &str) {
        let mut words = text.split(['-', '_']);
        let plain = words.all(|w| !w.is_empty() && w.bytes().all(|b| b.is_ascii_alphabetic()));
        self.after = if plain { text } else { "" }.to_owned();
    }

    /// `what`, after the segment before.
    fn after(&self, what: &str) -> String {
        if self.after.is_empty() {
            what.to_owned()
        } else {
            format!("{} {what}", self.after)
        }
    }
}

/// The template of a path of `pieces`, a file's or not, and the values it holds at each of its params, in their order. A
/// segment that holds an unknown is one param, called after what the unknown is.
pub fn of_pieces(pieces: &[Piece], file: bool) -> (Vec<Part>, Vec<Vec<String>>) {
    // Each segment's pieces.
    let mut segments: Vec<Vec<Piece>> = vec![Vec::new()];
    for p in pieces {
        match p {
            Piece::Hole { .. } => segments
                .last_mut()
                .expect("a path has a segment")
                .push(p.clone()),
            Piece::Text(t) => {
                for (k, s) in t.split('/').enumerate() {
                    if k > 0 {
                        segments.push(Vec::new());
                    }
                    if !s.is_empty() {
                        let last = segments.last_mut().expect("a path has a segment");
                        last.push(Piece::Text(s.to_owned()));
                    }
                }
            }
        }
    }
    let mut names = Names::default();
    let mut values = Vec::new();
    let template = segments
        .iter()
        .map(|s| {
            if s.iter().any(|p| matches!(p, Piece::Hole { .. })) {
                let (part, v) = computed(s, &mut names);
                values.push(v);
                return part;
            }
            let texts = s.iter().map(|p| match p {
                Piece::Text(t) => t.as_str(),
                Piece::Hole { .. } => unreachable!("a segment with a hole was taken above"),
            });
            let text: String = texts.collect();
            if let Some((id, behind)) = identifier(&text, file) {
                values.push(vec![id.to_owned()]);
                let around = (String::new(), behind.to_owned());
                return names.param(around, names.after("id"), Basis::Likely);
            }
            names.literal(&text);
            Part::Literal(text)
        })
        .collect();
    (template, values)
}

/// The param of a segment that holds an unknown, and the values of it. Several unknowns in one segment are one param,
/// from the first one's first byte to the last one's last, with no value, since none is of the whole. Those that touch have one name, of the
/// first that has any.
fn computed(segment: &[Piece], names: &mut Names) -> (Part, Vec<String>) {
    let hole = |p: &Piece| matches!(p, Piece::Hole { .. });
    let first = segment.iter().position(hole);
    let last = segment.iter().rposition(hole);
    let (first, last) = first.zip(last).expect("a segment with an unknown");
    let bytes = |s: &[Piece]| -> String {
        s.iter()
            .map(|p| match p {
                Piece::Text(t) => t.as_str(),
                Piece::Hole { .. } => unreachable!("an unknown outside the first and the last"),
            })
            .collect()
    };
    let around = (bytes(&segment[..first]), bytes(&segment[last + 1..]));
    let touching = segment[first..=last].chunk_by(|a, b| hole(a) && hole(b));
    let called = touching.map(|all| {
        let mut own = all.iter().filter_map(|p| match p {
            Piece::Text(t) => Some(t.clone()),
            Piece::Hole { name, .. } => name.clone(),
        });
        own.next().unwrap_or_else(|| names.after("value"))
    });
    let name = called.collect();
    let values = match &segment[first] {
        Piece::Hole { values, .. } if first == last => values.clone(),
        _ => Vec::new(),
    };
    (names.param(around, name, Basis::Computed), values)
}

/// Whether the address whose template is `address` is one of `template`'s: as many segments, each literal the same, and
/// an unknown of the template's taking one segment whose bytes begin and end as the page's own around it do.
pub fn takes(template: &[Part], address: &[Part]) -> bool {
    takes_with(template, address, 1)
}

/// The same where the unknown may have been the empty text, which the solver's own request has in the place of one that it knows no text of.
pub fn takes_empty(template: &[Part], address: &[Part]) -> bool {
    takes_with(template, address, 0)
}

fn takes_with(template: &[Part], address: &[Part], least: usize) -> bool {
    let segment = |(t, a): (&Part, &Part)| match (t, a) {
        (Part::Param { before, behind, .. }, Part::Literal(s)) => {
            let around = before.len() + behind.len();
            s.len() >= around + least && s.starts_with(before) && s.ends_with(behind)
        }
        (t, a) => t == a,
    };
    template.len() == address.len() && template.iter().zip(address).all(segment)
}

/// The order of two templates that take one address, the closer one greater: the one with more bytes of its own, and
/// between equals the one with a literal at the leftmost segment where only one has it.
pub fn closer(a: &[Part], b: &[Part]) -> Ordering {
    let own = |t: &[Part]| -> usize {
        let bytes = |p: &Part| match p {
            Part::Literal(s) => s.len(),
            Part::Param { before, behind, .. } => before.len() + behind.len(),
        };
        t.iter().map(bytes).sum()
    };
    let literal =
        |t: &[Part]| -> Vec<bool> { t.iter().map(|p| matches!(p, Part::Literal(_))).collect() };
    own(a)
        .cmp(&own(b))
        .then_with(|| literal(a).cmp(&literal(b)))
}

/// The template of the path `path`, after its first `/`, whose every byte is known, and the values of its unknowns.
pub fn of(path: &str, file: bool) -> (Vec<Part>, Vec<Vec<String>>) {
    of_pieces(&[Piece::Text(path.to_owned())], file)
}

#[cfg(test)]
mod tests {
    use super::*;
    use apiclient_view::endpoint::template_text;

    fn of(path: &str) -> Vec<Part> {
        super::of(path, false).0
    }

    #[test]
    fn an_identifier_is_a_likely_param() {
        for (path, template) in [
            ("users/123/posts/9", "/users/{users id}/posts/{posts id}"),
            ("1/2/a/3/a/4", "/{id}/{id 2}/a/{a id}/a/{a id 2}"),
            ("149e9513-01fa-4FB0-aad4-566afd725d1b/mfc", "/{id}/mfc"),
            ("t/0123456789abcdef", "/t/{t id}"),
            (
                "live/149e9513-01fa-4fb0-aad4-566afd725d1b.jpg.webp",
                "/live/{live id}.jpg.webp",
            ),
            // An unknown is called after the segment before it only where that is a plain word.
            (
                "v2/7/fO02fVwoh/8/user-list/9",
                "/v2/{id}/fO02fVwoh/{id 2}/user-list/{user-list id}",
            ),
            ("", "/"),
            ("users/", "/users/"),
            // A word, a short hexadecimal string, a version, a file and a broken UUID keep their bytes.
            (
                "deadbeef/v2/1.2/app.0123456789abcdef.js",
                "/deadbeef/v2/1.2/app.0123456789abcdef.js",
            ),
            (
                "149e9513-01fa-4fb0-aad4-566afd725d1",
                "/149e9513-01fa-4fb0-aad4-566afd725d1",
            ),
            (
                "149e9513-01fa-4fb0-aad4-566afd725d1b.",
                "/149e9513-01fa-4fb0-aad4-566afd725d1b.",
            ),
        ] {
            assert_eq!(template_text(&of(path)), template);
        }
    }

    /// A number in a file's address is a size or a folder, and its other identifiers are guessed as any address's.
    #[test]
    fn a_files_number_is_no_identifier() {
        let path = "news/1024/5017/live/149e9513-01fa-4fb0-aad4-566afd725d1b.jpg/0123456789abcdef";
        let (t, v) = super::of(path, true);
        assert_eq!(template_text(&t), "/news/1024/5017/live/{live id}.jpg/{id}");
        assert_eq!(
            v,
            [
                ["149e9513-01fa-4fb0-aad4-566afd725d1b"],
                ["0123456789abcdef"]
            ]
        );
    }

    #[test]
    fn a_segment_with_an_unknown_is_a_computed_param() {
        let hole = |name: Option<&str>, v: &[&str]| Piece::Hole {
            name: name.map(str::to_owned),
            values: v.iter().map(|s| (*s).to_owned()).collect(),
        };
        let text = |t: &str| Piece::Text(t.to_owned());
        let (t, v) = of_pieces(
            &[
                text("api/u/"),
                hole(Some("id"), &["7", "9"]),
                text(".json/"),
                hole(None, &[]),
                text("/"),
                hole(Some("x"), &["1"]),
                text("-"),
                hole(None, &["3"]),
                hole(Some("y"), &["2"]),
            ],
            false,
        );
        assert_eq!(template_text(&t), "/api/u/{id}.json/{value}/{x-y}");
        assert_eq!(v, [vec!["7", "9"], vec![], vec![]]);
        assert!(t[2..].iter().all(|p| matches!(
            p,
            Part::Param {
                basis: Basis::Computed,
                ..
            }
        )));
    }

    fn hole(before: &str, behind: &str, basis: Basis) -> Part {
        Part::Param {
            before: before.to_owned(),
            behind: behind.to_owned(),
            name: format!("{basis:?}"),
            basis,
        }
    }

    fn literal(s: &str) -> Part {
        Part::Literal(s.to_owned())
    }

    #[test]
    fn a_template_takes_its_addresses() {
        let id = [literal("orders"), hole("", "", Basis::Computed)];
        assert!(takes(&id, &of("orders/42")));
        assert_eq!(
            of("orders/42"),
            id,
            "an unknown's name and basis are labels"
        );
        assert!(takes(&id, &of("orders/blue-shoe")));
        for other in ["orders", "orders/", "orders/a/b", "items/a"] {
            assert!(!takes(&id, &of(other)), "{other}");
        }
        let file = [hole("p-", ".json", Basis::Computed)];
        assert!(takes(&file, &of("p-a.json")));
        for other in ["p-.json", "q-a.json", "p-a.xml", "42"] {
            assert!(!takes(&file, &of(other)), "{other}");
        }
        assert!(!takes(&of("orders/new"), &of("orders/42")));
        assert!(takes_empty(&id, &of("orders/")) && !takes_empty(&id, &of("orders")));
    }

    #[test]
    fn the_closer_template_has_more_of_the_page_s_bytes() {
        let slug = [literal("products"), hole("", "", Basis::Computed)];
        assert_eq!(closer(&of("products/new"), &slug), Ordering::Greater);
        let early = [literal("ab"), hole("", "", Basis::Computed)];
        let late = [hole("", "", Basis::Computed), literal("cd")];
        assert_eq!(closer(&early, &late), Ordering::Greater);
        assert_eq!(closer(&late, &early), Ordering::Less);
    }
}
