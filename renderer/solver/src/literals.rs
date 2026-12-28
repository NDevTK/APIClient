//! The objects that the page's code spells, by their members: one that has the members of a request's body, or most of them, is what the page
//! puts there elsewhere, and its values are examples of them. Nothing follows from it but that: a person is told that the page's code has it.

use crate::record::Kind;
use renderer_content::tree::{At, Node, Tree, Unary};
use renderer_js::spot::Sort;
use renderer_js::store::{Name, Store};
use std::collections::HashMap;

/// What the code has for a member.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Spelled {
    /// And where.
    Value(Kind, String, String),
    /// Something that is of this sort whatever it is.
    Sort(Sort),
}

#[derive(Default)]
pub(crate) struct Literals {
    /// Of each name, the objects that have it, each by its script and its node there.
    by_name: HashMap<Name, Vec<(u32, At)>>,
    /// How many scripts were looked through.
    count: u32,
}

/// What part of the members that one of two objects has both have to have, for one to be an example of the other.
///
/// A placeholder: a member alone, as `id` or `url`, had `div[data-type="callout"]` and `index.html` from Open WebUI's code.
const LIKE: f64 = 0.5;

/// What an expression is, as far as its text says.
fn spelled(store: &Store, tree: &Tree, at: At) -> Option<Spelled> {
    let value = |kind, text: String| Some(Spelled::Value(kind, text, String::new()));
    match tree.node(tree.bare(at)) {
        Node::Text(name) => match store.text(name) {
            text if text.is_empty() => Some(Spelled::Sort(Sort::Text)),
            text => value(Kind::Text, text.to_string()),
        },
        Node::Number(of) if of.is_finite() => value(Kind::Number, renderer_js::number::text(of)),
        Node::Boolean(of) => value(Kind::Truth, of.to_string()),
        Node::Array(all) if all.count == 0 => value(Kind::Json, "[]".to_owned()),
        Node::Object(all) if all.count == 0 => value(Kind::Json, "{}".to_owned()),
        Node::Unary {
            unary: Unary::Not,
            a,
        } => match tree.node(tree.bare(a)) {
            Node::Number(of) => value(Kind::Truth, (of == 0.0).to_string()),
            _ => Some(Spelled::Sort(Sort::Boolean)),
        },
        Node::Array(_) => Some(Spelled::Sort(Sort::List)),
        Node::Object(_) => Some(Spelled::Sort(Sort::Members)),
        Node::Template(_) => Some(Spelled::Sort(Sort::Text)),
        Node::Compare { .. } | Node::In { .. } | Node::InstanceOf { .. } => {
            Some(Spelled::Sort(Sort::Boolean))
        }
        // A target and what it gets by default, in a pattern.
        Node::Default { value, .. } => match tree.node(tree.bare(value)) {
            Node::Default { .. } => None,
            _ => spelled(store, tree, value),
        },
        _ => None,
    }
}

/// The members of an object or a pattern whose names the text says.
fn members(tree: &Tree, at: At) -> impl Iterator<Item = (Name, At)> {
    let all = match tree.node(at) {
        Node::Object(all) | Node::ObjectPattern(all) => tree.items(all),
        _ => &[],
    };
    all.iter().filter_map(|item| match tree.node(*item) {
        Node::Property { key, value, .. } => match tree.node(key) {
            Node::Text(name) => Some((name, value)),
            _ => None,
        },
        _ => None,
    })
}

impl Literals {
    /// Residual. Each script is looked through in one go, as it is parsed. The next diff that has a parse rest has this rest too. Absence shows as:
    /// a turn as long as a script of megabytes has nodes, once for each.
    fn looks(&mut self, store: &Store) {
        while let Some(source) = store.find_source(self.count) {
            let number = self.count;
            self.count += 1;
            let tree = &source.tree;
            for at in (0..).take(tree.nodes.len()) {
                for (name, _) in members(tree, at) {
                    self.by_name.entry(name).or_default().push((number, at));
                }
            }
        }
    }

    /// What the page's code has for this member in the object that has all of these, two at the least, and the fewest others.
    pub fn find(&mut self, store: &Store, name: &str, all: &[String]) -> Option<Spelled> {
        self.looks(store);
        let name = store.name(name);
        let all: Vec<Name> = all.iter().map(|name| store.name(name)).collect();
        let mut best: Option<((bool, f64), _, _)> = None;
        for (source, at) in self.by_name.get(&name)? {
            let tree = &store.source(*source).tree;
            let of: Vec<(Name, At)> = members(tree, *at).collect();
            let common = of.iter().filter(|(name, _)| all.contains(name)).count();
            let like = common as f64 / (all.len() + of.len() - common) as f64;
            if common < 2 || common < all.len() || like < LIKE {
                continue;
            }
            let value = of.iter().rev().find(|(of, _)| *of == name);
            let Some(value) = value.and_then(|(_, at)| spelled(store, tree, *at)) else {
                continue;
            };
            let is_value = matches!(value, Spelled::Value(..));
            let rank = (is_value, like);
            if best.as_ref().is_none_or(|(best, ..)| rank > *best) {
                best = Some((rank, value, (*source, *at)));
            }
        }
        let (_, mut value, (source, at)) = best?;
        if let Spelled::Value(.., said) = &mut value {
            let script = store.source(source);
            let (line, column) = script.position(script.tree.places[at as usize]);
            *said = format!("the page's code at {line}:{column} of script {source}");
        }
        Some(value)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use renderer_base::{Text, Work};
    use renderer_compile::compiler::{Compiler, Step};
    use renderer_content::source::Entry;
    use std::sync::Arc;

    #[test]
    fn the_object_that_is_the_most_alike() {
        let store = renderer_page::asked_store();
        let text = "a({ type: 'button', name: 'x' }); b({ name: 'My folder', type: 'chat', data: {}, is: !0 }); c({ url: `${d}/e`, to: '' });
            function f({ limit: l = 20, page: p }) {} g({ only: 1, other: 2 });";
        let text = Arc::new(Text::from(text));
        let mut compiler = Compiler::text(text, Entry::Script);
        let done = compiler.step(&store, &mut Work::new(u32::MAX >> 1));
        assert!(matches!(done, Step::Done(_)));
        let mut literals = Literals::default();
        let mut find = |name: &str, all: &[&str]| {
            let all: Vec<String> = all.iter().map(|name| (*name).to_owned()).collect();
            literals.find(&store, name, &all)
        };
        let mut find = |name: &str, all: &[&str]| match find(name, all)? {
            Spelled::Value(kind, text, said) => {
                assert!(said.starts_with("the page's code at "), "{said}");
                Some((kind, text))
            }
            Spelled::Sort(_) => None,
        };
        let value = |kind, text: &str| Some((kind, text.to_owned()));
        let all = ["type", "name", "data"];
        assert_eq!(find("type", &all), value(Kind::Text, "chat"));
        assert_eq!(find("data", &all), value(Kind::Json, "{}"));
        assert_eq!(
            find("is", &["is", "name", "type"]),
            value(Kind::Truth, "true")
        );
        assert_eq!(find("limit", &["page", "limit"]), value(Kind::Number, "20"));
        assert_eq!(find("url", &["url", "to"]), None);
        assert_eq!(find("only", &["only"]), None);
        assert_eq!(find("type", &["type", "name", "data", "meta"]), None);
    }
}
