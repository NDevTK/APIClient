//! What tells the forms of an endpoint's request apart: the fields in which the page's code has different constants, the one first that parts the most
//! forms, then the same among those that have the shown form's constant there, and so on. What no constant tells apart is left to its fields.

use std::collections::{HashMap, HashSet};

use super::{Known, Leaf, Leaves, Request, Way};

/// How many such fields are said of one form. A placeholder that no measurement stands behind: a page may have a field for each of its forms.
const SAID: usize = 6;

/// What a form has in such a field, in the order in which that is said.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum Holds {
    Constant(String),
    /// Anything that is none, as a time or what the page read somewhere.
    Other,
    Nothing,
}

/// The forms that have one thing there: their places among the requests of the endpoint.
#[derive(PartialEq, Eq, Debug)]
pub struct Part {
    pub holds: Holds,
    pub forms: Vec<usize>,
}

pub struct Level {
    pub name: String,
    /// The most first.
    pub parts: Vec<Part>,
    /// Which of them the shown form is in.
    pub shown: usize,
}

fn at_way<'a>(leaves: &'a Leaves, way: &Way) -> impl Iterator<Item = &'a Leaf> {
    leaves.all.iter().filter(move |leaf| leaf.place.way == *way)
}

/// `computed`: what the paths of the page's code have there, where any has something. A request that the page sent says of no value where it is from,
/// so one there is a constant if a path has it as one.
fn holds(leaves: &Leaves, way: &Way, computed: Option<&HashSet<&str>>) -> Holds {
    let mut own = at_way(leaves, way);
    let is_so = |text: &str| computed.is_none_or(|all| all.contains(text));
    let constant = |leaf: &Leaf| match leaf.known {
        Known::Sent => leaf.text.clone().filter(|text| is_so(text)),
        _ => constant(leaf).map(str::to_owned),
    };
    match (own.next(), own.next()) {
        (None, _) => Holds::Nothing,
        (Some(leaf), None) => constant(leaf).map_or(Holds::Other, Holds::Constant),
        // A list has several.
        (Some(_), Some(_)) => Holds::Other,
    }
}

fn constant(leaf: &Leaf) -> Option<&str> {
    let is_one = leaf.known == Known::Computed && !leaf.is_count && !leaf.is_drawn;
    leaf.text.as_deref().filter(|_| is_one && !leaf.is_earlier)
}

/// How `forms` are told apart by one field, where a constant does that.
fn parted(forms: &[Request<'_>], way: &Way) -> Option<Vec<Part>> {
    let mut parts: Vec<Part> = Vec::new();
    let mut places: HashMap<Holds, usize> = HashMap::new();
    let own = forms.iter().flat_map(|(_, leaves)| at_way(leaves, way));
    let mut computed = own.filter(|leaf| leaf.known != Known::Sent).peekable();
    let is_any = computed.peek().is_some();
    let constants: HashSet<&str> = computed.filter_map(constant).collect();
    for (at, leaves) in forms {
        let holds = holds(leaves, way, is_any.then_some(&constants));
        let place = *places.entry(holds.clone()).or_insert_with(|| {
            let forms = Vec::new();
            parts.push(Part { holds, forms });
            parts.len() - 1
        });
        parts[place].forms.push(*at);
    }
    let is_constant = |part: &Part| matches!(part.holds, Holds::Constant(_));
    (parts.len() > 1 && parts.iter().any(is_constant)).then_some(parts)
}

/// The fields by which the form at `shown` is told from the others, and the forms that none of them tells from it, itself among them.
pub fn levels(forms: &[Request<'_>], shown: usize) -> (Vec<Level>, Vec<usize>) {
    let (mut left, mut levels) = (forms.to_vec(), Vec::new());
    while levels.len() < SAID {
        // Each field once, in the order in which the forms have them.
        let mut ways: Vec<(&Way, &str)> = Vec::new();
        let mut known: HashMap<&Way, ()> = HashMap::new();
        for leaf in left.iter().flat_map(|(_, leaves)| &leaves.all) {
            if known.insert(&leaf.place.way, ()).is_none() {
                ways.push((&leaf.place.way, &leaf.place.name));
            }
        }
        // Two forms are parted where they have not the same there: the fewer such pairs a field leaves the more it parts.
        let together = |parts: &[Part]| {
            let pairs = parts.iter().map(|part| part.forms.len() * part.forms.len());
            pairs.sum::<usize>()
        };
        let all = ways
            .into_iter()
            .filter_map(|(way, name)| Some((name, parted(&left, way)?)));
        let Some((name, mut parts)) = all.min_by_key(|(_, parts)| together(parts)) else {
            break;
        };
        parts.sort_by(|a, b| {
            let is_other = |part: &Part| !matches!(part.holds, Holds::Constant(_));
            (is_other(a), b.forms.len(), &a.holds).cmp(&(is_other(b), a.forms.len(), &b.holds))
        });
        let own = parts.iter().position(|part| part.forms.contains(&shown));
        let own = own.expect("the shown form is one of those that are left");
        left.retain(|(at, _)| parts[own].forms.contains(at));
        let name = name.to_owned();
        levels.push(Level {
            name,
            parts,
            shown: own,
        });
    }
    (levels, left.iter().map(|(at, _)| *at).collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::field_values::{Place, Step, own_leaf};

    fn form(fields: &[(&str, &str, Known)]) -> Leaves {
        let leaf = |(at, (name, text, known)): (usize, &(&str, &str, Known))| Leaf {
            text: Some((*text).to_owned()),
            ..own_leaf(
                Place {
                    way: Way {
                        part: "query",
                        steps: vec![Step::Name((*name).to_owned())],
                    },
                    name: (*name).to_owned(),
                    at,
                    nth: vec![0],
                },
                *known,
            )
        };
        Leaves {
            all: fields.iter().enumerate().map(leaf).collect(),
            ..Leaves::default()
        }
    }

    #[test]
    fn the_constant_that_parts_the_most_forms_is_first() {
        const C: Known = Known::Computed;
        let forms = [
            form(&[("kind", "i", C), ("ct", "silk", C), ("m", "back", C)]),
            form(&[("kind", "i", C), ("ct", "silk", C), ("m", "vibrate", C)]),
            form(&[("kind", "i", C), ("ct", "slh", C)]),
            form(&[("kind", "csi", C), ("t", "17", Known::Example)]),
            form(&[("kind", "csi", C), ("t", "18", Known::Example)]),
        ];
        let forms: Vec<Request<'_>> = forms.iter().enumerate().collect();
        let said = |shown: usize| {
            let (levels, left) = levels(&forms, shown);
            let said = levels.iter().map(|level| {
                let part = |part: &Part| (part.holds.clone(), part.forms.len());
                let parts: Vec<_> = level.parts.iter().map(part).collect();
                (level.name.clone(), parts, level.shown)
            });
            (said.collect::<Vec<_>>(), left)
        };
        let word = |text: &str| Holds::Constant(text.to_owned());
        let ct = |shown: usize| {
            let parts = vec![(word("silk"), 2), (word("slh"), 1), (Holds::Nothing, 2)];
            ("ct".to_owned(), parts, shown)
        };
        let m = vec![(word("back"), 1), (word("vibrate"), 1)];
        assert_eq!(said(1), (vec![ct(0), ("m".to_owned(), m, 1)], vec![1]));
        // A time tells none apart.
        assert_eq!(said(3), (vec![ct(2)], vec![3, 4]));
    }

    #[test]
    fn what_the_page_sent_is_a_constant_where_a_path_has_it_as_one() {
        let forms = [
            form(&[("act", "load", Known::Sent), ("t", "17", Known::Sent)]),
            form(&[
                ("act", "load", Known::Computed),
                ("t", "18", Known::Example),
            ]),
            form(&[
                ("act", "drop", Known::Computed),
                ("t", "19", Known::Example),
            ]),
        ];
        let forms: Vec<Request<'_>> = forms.iter().enumerate().collect();
        let names = |forms: &[Request<'_>]| {
            let levels = levels(forms, 0).0.into_iter();
            levels
                .map(|level| (level.name, level.parts.len()))
                .collect::<Vec<_>>()
        };
        assert_eq!(names(&forms), [("act".to_owned(), 2)]);
        // No path says what else there may be.
        assert_eq!(names(&[forms[0], (1, forms[0].1)]), []);
    }
}
