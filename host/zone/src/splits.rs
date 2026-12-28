//! The likely unknowns a reader split (docs/spec/tool-output.md): a segment whose value has an identifier's form is
//! grouped by a guess, and where the reader says it is wrong each value there is an endpoint of its own. A split is of an
//! origin, a template and a segment, is the person's own setting, is kept in the profile and is undone the same way. The
//! file holds one JSON line a change, the last one of a segment standing.

use std::collections::{BTreeMap, BTreeSet};
use std::fs::{File, OpenOptions};
use std::io::Write;
use std::path::Path;

use apiclient_net_stack::base::json::json_reader::{ABSOLUTE_MAX_DEPTH, JSON_PARSE_RFC, read_dict};
use apiclient_net_stack::base::values::Value;
use apiclient_net_stack::json_object;
use apiclient_view::endpoint::{Basis, GroupKey, Part};

use crate::template;

/// A template before any split, with its origin: every segment of an identifier's form an unknown.
type Whole = (String, Vec<Part>);

#[derive(Debug)]
pub struct Splits {
    of: BTreeMap<Whole, BTreeSet<usize>>,
    /// Where a change is kept; None for a test's.
    file: Option<File>,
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
    /// The profile's splits in the file at `path`, made if it does not exist. A last line cut in its writing is dropped.
    pub fn load(path: &Path) -> Splits {
        let text = match std::fs::read_to_string(path) {
            Ok(t) => t,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
            Err(e) => panic!("{} cannot be read: {e}", path.display()),
        };
        let complete = text.rfind('\n').map_or("", |at| &text[..=at]);
        let mut of: BTreeMap<Whole, BTreeSet<usize>> = BTreeMap::new();
        for l in complete.lines() {
            let Some((whole, segment, split)) = read(l) else {
                panic!("{} holds a line that is no split: {l:?}", path.display())
            };
            let at = of.entry(whole).or_default();
            if split {
                at.insert(segment);
            } else {
                at.remove(&segment);
            }
        }
        if complete.len() < text.len() {
            std::fs::write(path, complete)
                .unwrap_or_else(|e| panic!("{} cannot be cut: {e}", path.display()));
        }
        let file = OpenOptions::new().create(true).append(true).open(path);
        Splits {
            of,
            file: Some(file.unwrap_or_else(|e| panic!("{} cannot be opened: {e}", path.display()))),
        }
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
        let at = self.of.entry(w.clone()).or_default();
        let changed = if split {
            at.insert(segment)
        } else {
            at.remove(&segment)
        };
        if let Some(f) = self.file.as_mut().filter(|_| changed) {
            f.write_all(line(&w, segment, split).as_bytes())
                .unwrap_or_else(|e| panic!("a split cannot be written: {e}"));
        }
        changed
    }

    /// No splits, and no file that keeps any: a test's.
    pub fn none() -> Splits {
        Splits {
            of: BTreeMap::new(),
            file: None,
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
