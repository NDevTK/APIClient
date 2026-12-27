//! css-transitions-1 §3 "before-change style" of a world that is parked: its styles are made again by the tree once it runs on, which
//! cannot say what they were at the last style change event. So a park has beside it which elements have another style by now, with
//! what it was, and which had none: docs/renderer-design.md §13 "Animations". Like the park it is of one session.

use crate::block::{Block, Declaration, Of};
use crate::cascade::{Origin, is_logical};
use crate::containers::Size;
use crate::keywords::kw;
use crate::matching::Matching;
use crate::properties::LONGHANDS;
use crate::recalc::{Past, children};
use crate::resolver::{How, Maker, Resolver, Subject};
use crate::scopes::Scopes;
use crate::style::{Computed, Style};
use crate::value::Item;
use crate::value_text;
use crate::variables::Variables;
use renderer_base::{Text, Work};
use renderer_content::store::{Name, Store};
use renderer_dom::{Node, node, shadow};
use renderer_heap::{Mem, Ref};
use std::cell::Cell;
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

/// How the style of an element stands to that of the last style change event, where it is not the same one.
#[derive(Clone, Debug)]
pub enum Stand {
    /// It has none, and nothing in it has.
    None,
    /// It had none.
    New,
    /// It had another.
    Was(Before),
    /// It has none that is of now, and had one that differs in these, or in nothing.
    Behind(Before),
}

/// What another style had instead.
#[derive(Clone, Debug)]
pub struct Before {
    /// The declarations of longhands.
    text: Text,
    /// The custom properties, those without a value with none. An open block may be in one, so they are no text together.
    customs: Vec<(Name, Option<Computed>)>,
}

/// Those of the elements of a document, each before what is in it.
#[derive(Clone, Default, Debug)]
pub struct Stands {
    pub all: Vec<(Ref<Node>, Stand)>,
    /// Nodes with a change whose reach goes by what the path has no answer to yet.
    pub pending: Vec<Ref<Node>>,
    /// The sizes of the containers, which the styles of what is in them went by.
    pub sizes: Vec<(Ref<Node>, Size)>,
}

impl Stands {
    /// How much a park has to hold for it.
    pub fn bytes(&self) -> usize {
        let text = |(_, stand): &(Ref<Node>, Stand)| match stand {
            Stand::Was(before) | Stand::Behind(before) => {
                let customs = before
                    .customs
                    .iter()
                    .filter_map(|(_, value)| value.as_ref());
                let customs = customs.flat_map(|value| &value.values().texts);
                let texts: usize = customs.map(Text::len).sum();
                before.text.len() + texts + size_of_val(&before.customs[..])
            }
            _ => 0,
        };
        let texts: usize = self.all.iter().map(text).sum();
        let sizes = size_of_val(&self.sizes[..]);
        texts + sizes + size_of_val(&self.all[..]) + size_of_val(&self.pending[..])
    }
}

/// The custom properties that the two have others of, and what the first has.
fn customs(maker: &Maker, before: &Style, now: &Style) -> Vec<(Name, Option<Computed>)> {
    let mut names: HashSet<Name> = HashSet::new();
    for [own, other] in [
        [&before.variables, &now.variables],
        [&before.alone, &now.alone],
    ] {
        if !Variables::are_same(own, other) {
            names.extend(own.names().into_iter().chain(other.names()));
        }
    }
    let all = names.into_iter().filter_map(|name| {
        let [own, other] = [before, now].map(|of| maker.styles.value(of, Of::Custom(name)));
        (own != other).then_some((name, own))
    });
    all.collect()
}

/// What of `before` differs from `now`, to be put over all others.
fn differs(maker: &Maker, store: &Store, before: &Style, now: &Style) -> Before {
    let mut text = String::new();
    for (at, longhand) in LONGHANDS.iter().enumerate() {
        let at = at as u16;
        let value = before.get(at);
        if is_logical(at) || value == now.get(at) {
            continue;
        }
        if !text.is_empty() {
            text.push_str(" !important;");
        }
        let value = value_text::write_exactly(store, value.values(), value.items());
        text.extend([longhand.name, ":", &String::from_utf16_lossy(&value)]);
    }
    Before {
        text: Text::from(text.as_str()),
        customs: customs(maker, before, now),
    }
}

fn is_like(maker: &Maker, store: &Store, one: &Style, other: &Style) -> bool {
    let all = (0..LONGHANDS.len() as u16).filter(|at| !is_logical(*at));
    let is_like = customs(maker, one, other).is_empty();
    is_like
        && all.into_iter().all(|at| {
            let texts = [one, other].map(|of| {
                let value = of.get(at);
                value_text::write_exactly(store, value.values(), value.items())
            });
            texts[0] == texts[1]
        })
}

/// The elements in one, those of its shadow tree with them.
fn within(mem: &Mem, r: Ref<Node>) -> Vec<Ref<Node>> {
    let root = node::shadow(mem, r).some();
    let all = root.into_iter().chain([r]).map(|r| children(mem, r));
    all.flat_map(|all| all.to_vec()).collect()
}

impl Resolver {
    fn whole_style(&mut self, maker: &mut Maker, rules: &Scopes, of: Matching<'_>, r: Ref<Node>) {
        let work = &mut Work::new(u32::MAX);
        while self.style(maker, rules, of, r, work).is_pending() {}
    }

    /// The style that the rules give an element that has its own, with these declarations over them.
    fn with(
        &self,
        maker: &mut Maker,
        rules: &Scopes,
        of: Matching<'_>,
        element: Ref<Node>,
        before: &Before,
    ) -> Option<Arc<Style>> {
        let entry = self.entries.get(element)?;
        if before.text.is_empty() && before.customs.is_empty() {
            return Some(entry.plain.clone());
        }
        let around = shadow::around(of.store, of.mem, element);
        let around = around.and_then(|r| self.entries.get(r));
        let root = self.root_style(of.mem, element);
        let subject = Subject {
            rules,
            of,
            element,
            around: around.map(|entry| &entry.passed),
            root: root.as_ref(),
            found: &self.holding(
                maker,
                rules,
                of,
                (element, false),
                &entry.rules,
                &Cell::new(false),
            ),
            containers: &|| self.sizes(of, element, false),
        };
        let block = maker.over_all(of.store, &before.text);
        let mut block = Block::clone(&block);
        for (name, value) in &before.customs {
            let items = match value {
                Some(value) => block.values.copy(value.values(), value.items()),
                None => vec![Item::Keyword(kw::INITIAL)],
            };
            block.declarations.push(Declaration {
                of: Of::Custom(*name),
                value: block.values.put(&items),
                important: true,
            });
        }
        let over = [(Arc::new(block), Origin::Transition)];
        Some(maker.made_over(&subject, &over, How::Past).0)
    }

    /// What a park has beside it of the styles in this node. It is asked of a copy, which it follows the changes up in.
    pub fn stands(
        mut self,
        maker: &mut Maker,
        rules: &Scopes,
        of: Matching<'_>,
        document: Ref<Node>,
    ) -> Stands {
        let mut stands = Stands {
            all: Vec::new(),
            pending: self.round.changes().to_vec(),
            sizes: Vec::new(),
        };
        self.round.keeps_all = true;
        let work = &mut Work::new(u32::MAX);
        while self.follow(maker, rules, of, work).is_pending() {}
        let there = self.entries.clone();
        let moved = std::mem::take(&mut self.round.moved);
        let mut open = within(of.mem, document);
        while let Some(r) = open.pop() {
            stands.sizes.extend(self.size(r).map(|size| (r, size)));
            let before = match there.get(r) {
                Some(_) => moved.get(&r).cloned(),
                None => match self.round.past.as_ref().and_then(|past| past.of(r)) {
                    Some(before) => Some(Some(before)),
                    None => {
                        stands.all.push((r, Stand::None));
                        continue;
                    }
                },
            };
            open.extend(within(of.mem, r));
            let stand = match before {
                None => continue,
                Some(None) => Stand::New,
                Some(Some(was)) => {
                    self.whole_style(maker, rules, of, r);
                    let now = &self.entries.get(r).expect("it was made").plain;
                    let before = differs(maker, of.store, &was, now);
                    debug_assert!(
                        self.with(maker, rules, of, r, &before)
                            .is_some_and(|with| is_like(maker, of.store, &with, &was)),
                        "a style is what its declarations make: {before:?}"
                    );
                    match there.get(r) {
                        Some(_) => Stand::Was(before),
                        None => Stand::Behind(before),
                    }
                }
            };
            stands.all.push((r, stand));
        }
        stands
    }

    /// Has a resolver that knows of no style yet stand as the one did that this was asked of.
    pub fn stand_again(
        &mut self,
        maker: &mut Maker,
        rules: &Scopes,
        of: Matching<'_>,
        document: Ref<Node>,
        stands: &Stands,
    ) {
        for (r, size) in &stands.sizes {
            self.sizes.entry(*r, || *size);
        }
        let all: HashMap<Ref<Node>, &Stand> = stands.all.iter().map(|(r, s)| (*r, s)).collect();
        let mut open = within(of.mem, document);
        while let Some(r) = open.pop() {
            if !matches!(all.get(&r), Some(Stand::None)) {
                self.whole_style(maker, rules, of, r);
                open.extend(within(of.mem, r));
            }
        }
        let (mut moved, mut behind) = (HashMap::default(), HashMap::default());
        for (r, stand) in &stands.all {
            let mut with = |before| {
                let style = self.with(maker, rules, of, *r, before);
                Some(style.expect("its style was made"))
            };
            match stand {
                Stand::None => {}
                Stand::New => drop(moved.insert(*r, None)),
                Stand::Was(before) => drop(moved.insert(*r, with(before))),
                Stand::Behind(before) => drop(behind.insert(*r, with(before))),
            }
        }
        for r in behind.keys() {
            self.entries.remove(*r);
        }
        self.round.moved = moved;
        if !behind.is_empty() {
            self.round.past = Some(Arc::new(Past::only(of.mem.heap(), behind)));
        }
        self.changed(stands.pending.iter().copied());
    }
}
