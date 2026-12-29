//! The likely unknowns a reader split (docs/spec/tool-output.md): a segment whose value has an identifier's form is
//! grouped by a guess, and where the reader says it is wrong each value there is an endpoint of its own. A split is of an
//! origin, a template and a segment, is the person's own setting, is kept in the profile and is undone the same way. Its
//! text has a JSON line for each change, the last one of a segment standing.

use std::collections::{BTreeMap, BTreeSet};

use apiclient_net_stack::base::json::json_reader::{ABSOLUTE_MAX_DEPTH, JSON_PARSE_RFC, read_dict};
use apiclient_net_stack::base::values::Value;
use apiclient_net_stack::json_object;
use apiclient_view::endpoint::{Basis, GroupKey, Part};

use crate::template;

/// A template before any split, with its origin: every segment of an identifier's form an unknown.
type Whole = (String, Vec<Part>);

#[derive(Debug, Default)]
pub struct Splits {
    of: BTreeMap<Whole, BTreeSet<usize>>,
}

fn unknown(before: String, behind: String) -> Part {
    Part::Param {
        before,
        behind,
        name: String::new(),
        basis: Basis::Likely,
    }
}

/// `k` before any split. A file's number reads as an unknown here too, so a split of a number at its place says of the
/// file what it says of a call there.
fn whole(k: &GroupKey) -> Whole {
    let parts = k.template.iter().map(|p| match p {
        Part::Literal(s) => template::identifier(s, false).map_or_else(
            || p.clone(),
            |(_, behind)| unknown(String::new(), behind.to_owned()),
        ),
        p => p.clone(),
    });
    (k.origin.clone(), parts.collect())
}

/// A change as its line: a literal as its text, an unknown as the page's bytes before and behind it.
fn line((origin, t): &Whole, segment: usize, split: bool) -> String {
    let parts = t.iter().map(|p| match p {
        Part::Literal(s) => Value::from(s.as_str()),
        Part::Param { before, behind, .. } => Value::from(vec![before.as_str(), behind.as_str()]),
    });
    let parts: Vec<Value> = parts.collect();
    json_object!("origin": origin, "template": parts, "segment": segment, "split": split) + "\n"
}

fn read(line: &str) -> Option<(Whole, usize, bool)> {
    let v = read_dict(line.as_bytes(), JSON_PARSE_RFC, ABSOLUTE_MAX_DEPTH)?;
    let part = |p: &Value| match p {
        Value::String(s) => Some(Part::Literal(s.clone())),
        Value::List(a) => match a.as_slice() {
            [Value::String(b), Value::String(e)] => Some(unknown(b.clone(), e.clone())),
            _ => None,
        },
        _ => None,
    };
    let parts = v.find_list("template")?.iter().map(part);
    let whole = (
        v.find_string("origin")?.to_owned(),
        parts.collect::<Option<_>>()?,
    );
    let segment = usize::try_from(v.find_int("segment")?).ok()?;
    Some((whole, segment, v.find_bool("split")?))
}

impl Splits {
    /// Those of a text, or none where it is another's.
    pub fn read(text: &str) -> Option<Splits> {
        let mut of: BTreeMap<Whole, BTreeSet<usize>> = BTreeMap::new();
        for l in text.lines() {
            let (whole, segment, split) = read(l)?;
            let at = of.entry(whole).or_default();
            if split {
                at.insert(segment);
            } else {
                at.remove(&segment);
            }
        }
        Some(Splits { of })
    }

    pub fn text(&self) -> String {
        let all = self.of.iter();
        all.flat_map(|(whole, at)| at.iter().map(|segment| line(whole, *segment, true)))
            .collect()
    }

    /// Each origin that has some, with how many.
    pub fn all(&self) -> BTreeMap<&str, usize> {
        let mut all = BTreeMap::new();
        for ((origin, _), at) in &self.of {
            *all.entry(&origin[..]).or_default() += at.len();
        }
        all.retain(|_, count| *count > 0);
        all
    }

    /// Each split of an origin, or of all, by an endpoint that it is of.
    pub fn of_origin(&self, origin: Option<&str>) -> Vec<(GroupKey, usize)> {
        let own = self.of.iter();
        let own = own.filter(|((of, _), _)| origin.is_none_or(|origin| origin == of));
        let of = |((origin, template), at): (&Whole, &BTreeSet<usize>)| {
            let key = GroupKey {
                origin: origin.clone(),
                template: template.clone(),
                method: String::new(),
                operation: None,
            };
            at.iter().map(|at| (key.clone(), *at)).collect::<Vec<_>>()
        };
        own.flat_map(of).collect()
    }

    /// Segment `segment` of `key`'s template split, or its split undone; whether that changed it. Only a segment grouped by
    /// the guess can be split.
    pub fn set(&mut self, key: &GroupKey, segment: usize, split: bool) -> bool {
        let guessed = match key.template.get(segment) {
            Some(Part::Param { basis, .. }) => *basis == Basis::Likely,
            Some(Part::Literal(s)) => template::identifier(s, false).is_some(),
            None => false,
        };
        if !guessed {
            return false;
        }
        let w = whole(key);
        let at = self.of.entry(w).or_default();
        if split {
            at.insert(segment)
        } else {
            at.remove(&segment)
        }
    }

    /// The segments of `key` a split makes their own bytes.
    pub fn of(&self, key: &GroupKey) -> Vec<usize> {
        let at = self.of.get(&whole(key)).into_iter().flatten();
        at.copied().collect()
    }

    /// `key`, whose unknowns hold `values` in their order, with its split segments as their own bytes.
    pub fn apply(&self, key: &mut GroupKey, values: &mut Vec<Vec<String>>) {
        let at = self.of(key);
        let mut n = 0;
        for (k, p) in key.template.iter_mut().enumerate() {
            let Part::Param {
                basis,
                before,
                behind,
                ..
            } = p
            else {
                continue;
            };
            if *basis == Basis::Likely && at.contains(&k) {
                let value = values.remove(n).pop();
                let value = value.expect("a likely segment holds its value");
                *p = Part::Literal(format!("{before}{value}{behind}"));
            } else {
                n += 1;
            }
        }
    }
}

/// Whether two endpoints are of one template but for splits.
pub fn alike(a: &GroupKey, b: &GroupKey) -> bool {
    whole(a) == whole(b)
}
