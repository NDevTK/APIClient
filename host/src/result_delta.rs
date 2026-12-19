//! The solving root's partial surface as deltas: each partial states only what changed in the surface document
//! since the last, so a growing surface costs stdout its changes rather than its whole size at each partial. The
//! whole document is printed once, at the session's end, as `@RESULT`.
//!
//! A delta is one JSON object, printed as `@RESULTDELTA <json>`. Folded in print order over an empty document,
//! each applying `unset`, `drop`, `del`, `set`, `add` and `put` in that order, the deltas give the document the
//! last partial read, with each array in the order its elements were first stated:
//! - `unset`: `[key, ...]`, top-level members gone, or changed kind (array, object or other value);
//! - `drop`: `{key: [id, ...]}`, array elements gone, by the id their `add` gave them;
//! - `del`: `{key: [name, ...]}`, object members gone;
//! - `set`: `{key: value}`, a top-level member that is neither an array nor an object, new or changed;
//! - `add`: `{key: [[id, element], ...]}`, array elements new, each under an id no earlier element had;
//! - `put`: `{key: {name: value}}`, object members new or changed.

use std::collections::{BTreeMap, HashMap};

use serde_json::{Map, Value};
use sha2::{Digest, Sha256};

type Digest32 = [u8; 32];

fn digest(v: &Value) -> Digest32 {
    let text = serde_json::to_vec(v).expect("a parsed JSON value serializes");
    Sha256::digest(&text).into()
}

/// A top-level member as the partials printed it.
enum Member {
    Value(Digest32),
    /// Each element's content digest, with the ids its occurrences were added under, oldest first.
    Array(HashMap<Digest32, Vec<u64>>),
    Object(BTreeMap<String, Digest32>),
}

fn kind_of(v: &Value) -> u8 {
    match v {
        Value::Array(_) => 1,
        Value::Object(_) => 2,
        _ => 0,
    }
}

impl Member {
    fn kind(&self) -> u8 {
        match self {
            Member::Value(_) => 0,
            Member::Array(_) => 1,
            Member::Object(_) => 2,
        }
    }
}

/// What the partials printed so far stated, and the next id an array element is added under.
#[derive(Default)]
pub struct Ledger {
    members: BTreeMap<String, Member>,
    next: u64,
}

/// One delta's six parts, each left out of the line when it is empty.
#[derive(Default)]
struct Delta {
    unset: Vec<Value>,
    drop: Map<String, Value>,
    del: Map<String, Value>,
    set: Map<String, Value>,
    add: Map<String, Value>,
    put: Map<String, Value>,
}

impl Ledger {
    /// The delta from what the partials printed so far to `doc`, the surface document's members; None when
    /// nothing changed. Either way, `doc` is what they have printed after it.
    pub fn delta(&mut self, doc: &Map<String, Value>) -> Option<Value> {
        let mut d = Delta::default();
        let gone: Vec<String> = self
            .members
            .iter()
            .filter(|(k, m)| doc.get(*k).is_none_or(|v| kind_of(v) != m.kind()))
            .map(|(k, _)| k.clone())
            .collect();
        for k in gone {
            self.members.remove(&k);
            d.unset.push(Value::String(k));
        }
        for (k, v) in doc {
            match v {
                Value::Array(els) => self.array(k, els, &mut d),
                Value::Object(o) => self.object(k, o, &mut d),
                _ => {
                    let h = digest(v);
                    let had = self.members.insert(k.clone(), Member::Value(h));
                    if !matches!(had, Some(Member::Value(x)) if x == h) {
                        d.set.insert(k.clone(), v.clone());
                    }
                }
            }
        }
        let mut out = Map::new();
        if !d.unset.is_empty() {
            out.insert("unset".to_owned(), Value::Array(d.unset));
        }
        for (name, part) in [
            ("drop", d.drop),
            ("del", d.del),
            ("set", d.set),
            ("add", d.add),
            ("put", d.put),
        ] {
            if !part.is_empty() {
                out.insert(name.to_owned(), Value::Object(part));
            }
        }
        (!out.is_empty()).then_some(Value::Object(out))
    }

    /// The array member `k` against what was printed: an element is known by its content, so a changed one is
    /// dropped and added anew, and a repeated one is added once per occurrence.
    fn array(&mut self, k: &str, els: &[Value], d: &mut Delta) {
        let next = &mut self.next;
        let m = self
            .members
            .entry(k.to_owned())
            .or_insert_with(|| Member::Array(HashMap::new()));
        let Member::Array(had) = m else {
            unreachable!("a member of another kind was unset above")
        };
        let hs: Vec<Digest32> = els.iter().map(digest).collect();
        let mut now: HashMap<Digest32, usize> = HashMap::new();
        for h in &hs {
            *now.entry(*h).or_default() += 1;
        }
        let mut dropped = Vec::new();
        had.retain(|h, ids| {
            let keep = now.get(h).copied().unwrap_or(0).min(ids.len());
            dropped.extend(ids.drain(keep..).map(Value::from));
            !ids.is_empty()
        });
        let mut added = Vec::new();
        for (e, h) in els.iter().zip(&hs) {
            let ids = had.entry(*h).or_default();
            if ids.len() < now[h] {
                ids.push(*next);
                added.push(Value::Array(vec![Value::from(*next), e.clone()]));
                *next += 1;
            }
        }
        if !dropped.is_empty() {
            d.drop.insert(k.to_owned(), Value::Array(dropped));
        }
        if !added.is_empty() {
            d.add.insert(k.to_owned(), Value::Array(added));
        }
    }

    fn object(&mut self, k: &str, o: &Map<String, Value>, d: &mut Delta) {
        let m = self
            .members
            .entry(k.to_owned())
            .or_insert_with(|| Member::Object(BTreeMap::new()));
        let Member::Object(had) = m else {
            unreachable!("a member of another kind was unset above")
        };
        let gone: Vec<String> = had
            .keys()
            .filter(|n| !o.contains_key(*n))
            .cloned()
            .collect();
        for n in &gone {
            had.remove(n);
        }
        let mut put = Map::new();
        for (n, v) in o {
            let h = digest(v);
            if had.get(n) != Some(&h) {
                had.insert(n.clone(), h);
                put.insert(n.clone(), v.clone());
            }
        }
        if !gone.is_empty() {
            d.del.insert(
                k.to_owned(),
                Value::Array(gone.into_iter().map(Value::String).collect()),
            );
        }
        if !put.is_empty() {
            d.put.insert(k.to_owned(), Value::Object(put));
        }
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use serde_json::{Map, Value, json};

    use super::Ledger;

    /// The fold the module comment states, over an empty document.
    #[derive(Default)]
    struct Fold {
        values: BTreeMap<String, Value>,
        arrays: BTreeMap<String, BTreeMap<u64, Value>>,
        objects: BTreeMap<String, Map<String, Value>>,
    }

    impl Fold {
        fn apply(&mut self, d: &Value) {
            let part = |name: &str| {
                d.get(name)
                    .and_then(Value::as_object)
                    .cloned()
                    .unwrap_or_default()
            };
            for k in d
                .get("unset")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
            {
                let k = k.as_str().unwrap();
                let had = u8::from(self.values.remove(k).is_some())
                    + u8::from(self.arrays.remove(k).is_some())
                    + u8::from(self.objects.remove(k).is_some());
                assert_eq!(had, 1, "unset {k}, which the fold holds once");
            }
            for (k, ids) in part("drop") {
                for id in ids.as_array().unwrap() {
                    assert!(
                        self.arrays
                            .get_mut(&k)
                            .unwrap()
                            .remove(&id.as_u64().unwrap())
                            .is_some()
                    );
                }
            }
            for (k, names) in part("del") {
                for n in names.as_array().unwrap() {
                    assert!(
                        self.objects
                            .get_mut(&k)
                            .unwrap()
                            .remove(n.as_str().unwrap())
                            .is_some()
                    );
                }
            }
            for (k, v) in part("set") {
                self.values.insert(k, v);
            }
            for (k, els) in part("add") {
                let a = self.arrays.entry(k).or_default();
                for e in els.as_array().unwrap() {
                    let id = e[0].as_u64().unwrap();
                    assert!(a.insert(id, e[1].clone()).is_none(), "id {id} added twice");
                }
            }
            for (k, members) in part("put") {
                let o = self.objects.entry(k).or_default();
                for (n, v) in members.as_object().unwrap() {
                    o.insert(n.clone(), v.clone());
                }
            }
        }

        fn document(&self) -> Value {
            let mut doc = Map::new();
            for (k, v) in &self.values {
                doc.insert(k.clone(), v.clone());
            }
            for (k, a) in &self.arrays {
                doc.insert(k.clone(), Value::Array(a.values().cloned().collect()));
            }
            for (k, o) in &self.objects {
                doc.insert(k.clone(), Value::Object(o.clone()));
            }
            Value::Object(doc)
        }
    }

    /// Each delta folds to the document it was computed from, and states only what changed.
    #[test]
    fn deltas_fold_to_each_document() {
        let docs = [
            json!({"fetchCallSites": [{"identity": "a"}], "_flows": 1, "_forkAt": {"k": 1}}),
            json!({"fetchCallSites": [{"identity": "a"}, {"identity": "b"}], "_flows": 1, "_forkAt": {"k": 1}}),
            json!({"fetchCallSites": [{"identity": "a", "p": 1}, {"identity": "b"}], "_flows": 2,
                   "_forkAt": {"k": 2, "j": 1}, "pageErrors": ["e", "e"]}),
            json!({"fetchCallSites": [{"identity": "a", "p": 1}, {"identity": "b"}], "_flows": 2,
                   "_forkAt": {"j": 1}, "pageErrors": ["e"]}),
            json!({"fetchCallSites": [{"identity": "a", "p": 1}, {"identity": "b"}], "_flows": [3],
                   "_forkAt": {"j": 1}}),
        ];
        let want = [
            Some(
                json!({"set": {"_flows": 1}, "add": {"fetchCallSites": [[0, {"identity": "a"}]]},
                        "put": {"_forkAt": {"k": 1}}}),
            ),
            Some(json!({"add": {"fetchCallSites": [[1, {"identity": "b"}]]}})),
            Some(
                json!({"drop": {"fetchCallSites": [0]}, "set": {"_flows": 2},
                        "add": {"fetchCallSites": [[2, {"identity": "a", "p": 1}]], "pageErrors": [[3, "e"], [4, "e"]]},
                        "put": {"_forkAt": {"k": 2, "j": 1}}}),
            ),
            Some(json!({"drop": {"pageErrors": [4]}, "del": {"_forkAt": ["k"]}})),
            Some(json!({"unset": ["_flows", "pageErrors"], "add": {"_flows": [[5, 3]]}})),
        ];
        let (mut ledger, mut fold) = (Ledger::default(), Fold::default());
        for (doc, want) in docs.iter().zip(want) {
            let d = ledger.delta(doc.as_object().unwrap());
            assert_eq!(d, want, "the delta to {doc}");
            fold.apply(d.as_ref().unwrap());
            let mut folded = fold.document();
            // The fold keeps first-stated order; these documents reorder no array except by an edit.
            if let Some(a) = folded
                .get_mut("fetchCallSites")
                .and_then(Value::as_array_mut)
            {
                a.sort_by_key(|e| e["identity"].as_str().unwrap().to_owned());
            }
            assert_eq!(&folded, doc);
        }
        assert_eq!(
            ledger.delta(docs[4].as_object().unwrap()),
            None,
            "an unchanged document"
        );
    }
}
