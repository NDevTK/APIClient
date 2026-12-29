//! The boxes that follow changes of a tree are those that the tree has when all are made anew.

#[allow(dead_code, reason = "the cases ask the rest")]
mod common;

#[path = "../../css/tests/common/change.rs"]
mod change;
#[path = "../../css/tests/common/random.rs"]
mod random;

use change::change;
use common::page::{self, Page};
use common::{Styled, rules};
use random::Random;
use renderer_base::Work;
use renderer_css::compute::Environment;
use renderer_css::resolver::{Maker, Resolver};
use renderer_css::selector::Selectors;
use renderer_dom::node::{self, Change, Changes};
use renderer_layout::store::Contents;
use renderer_layout::tree::{Boxes, Builder, root};
use std::collections::HashSet;

const RULES: [&str; 24] = [
    ".a { display: flex }",
    ".b { display: none }",
    ".c { display: inline-block }",
    "#x { position: absolute }",
    ".a .b { display: block }",
    "[data-k] { display: contents }",
    ".b + .c { display: inline }",
    "span { display: block }",
    "li:first-child { margin: 1px }",
    ".c::before { content: attr(title) 'x'; display: block }",
    "::after { content: attr(title) }",
    "div:has(.c) { overflow: hidden }",
    "[title] { white-space: pre }",
    "p { display: inline }",
    ":lang(en) { font-size: 20px }",
    "fieldset, legend { display: contents }",
    ".a > * { order: 1 }",
    "body.a { overflow: scroll }",
    ".a { counter-reset: n 2 }",
    "[title] { counter-increment: n }",
    "#x { counter-set: n 7 }",
    "p::before { content: counters(n, '.') open-quote }",
    ".c::after { content: counter(n) close-quote }",
    "li { list-style: inside decimal }",
];

fn build(
    source: &mut Styled<'_>,
    contents: &mut Contents,
    old: Option<Boxes>,
    piece: u32,
) -> (Boxes, usize) {
    let mem = &source.page.world.mem;
    let root = root(mem, source.page.document).expect("a document has a root");
    let mut builder = Builder::new(mem, root, old);
    while builder
        .step(source, contents, &mut Work::new(piece))
        .is_pending()
    {}
    let made = builder.made;
    (builder.finish(), made)
}

#[test]
fn boxes_follow_changes() {
    let mut made = [0, 0];
    for seed in 1..=8 {
        let mut random = Random::new(seed);
        let css: String = RULES
            .iter()
            .filter(|_| random.below(2) == 0)
            .copied()
            .collect();
        let mut page = Page::parse(&change::html());
        let rules = rules(&page, &css);
        let mut maker = Maker::new(&page.store, rules.document(), Environment::default());
        let mut resolver = Resolver::new(&page.heap, &page.store);
        let mut contents = Contents::default();
        let mut boxes: Option<Boxes> = None;
        let mut seen = Changes::count(&page.world.mem, page.document);
        let mut outside = Vec::new();
        for turn in 0..40 {
            let changes: Vec<String> = (0..random.of(&[1, 1, 1, 2, 4]))
                .map(|_| change(&mut page, &mut random, &mut outside))
                .collect();
            let changed = Changes::told(&page.world.mem, page.document, seen);
            seen = Changes::count(&page.world.mem, page.document);
            let (own, others): (Vec<_>, Vec<_>) =
                { changed.into_iter() }.partition(|(_, what)| *what == Change::Style);
            resolver.changed(others.into_iter().map(|(r, _)| r));
            resolver.restyled(own.into_iter().map(|(r, _)| r));
            let plain = page.plain();
            let mut source = Styled {
                faces: Default::default(),
                page: &page,
                rules: &rules,
                plain: &plain,
                maker,
                resolver,
            };
            let none = Selectors::default();
            let of = page.matching(&none, &plain);
            let work = &mut Work::new(u32::MAX);
            let step = source.resolver.follow(&mut source.maker, &rules, of, work);
            assert!(step.is_ready(), "it rests with work left");
            let told = source.resolver.take_told();
            let mem = &page.world.mem;
            let old = boxes.take().zip(told).map(|(mut boxes, told)| {
                boxes.changed(&mut source, &mut contents, &told);
                boxes
            });
            // One that is let go of before it is done leaves what it began with as it was.
            if let Some(old) = old.clone().filter(|_| random.below(3) == 0) {
                let root = root(mem, page.document).expect("a document has a root");
                let mut builder = Builder::new(mem, root, Some(old));
                for _ in 0..random.below(20) {
                    let _ = builder.step(&mut source, &mut contents, &mut Work::new(3));
                }
            }
            let piece = random.of(&[1, 7, u32::MAX]);
            let (ours, some) = build(&mut source, &mut contents, old, piece);
            let new = Resolver::new(&page.heap, &page.store);
            resolver = std::mem::replace(&mut source.resolver, new);
            let (theirs, all) = build(&mut source, &mut contents, None, u32::MAX);
            made = [made[0] + some, made[1] + all];
            let place = format!("seed {seed}, turn {turn}, behind {changes:?}");
            assert_eq!(ours.root, theirs.root, "{place}");
            assert_eq!(ours.window, theirs.window, "{place}");
            let mut at = Some(page.document);
            while let Some(r) = at {
                let ways = [&ours, &theirs].map(|of| {
                    let way: Vec<_> = of.way(r).collect();
                    let is_whole = way.last().is_some_and(|last| last.of.is_none());
                    is_whole.then_some(way)
                });
                assert_eq!(ways[0], ways[1], "{place}");
                at = node::after(mem, page.document, r).map(|(r, _)| r);
            }
            // A text is shown as what it is in.
            let mut seen = HashSet::new();
            let mut open: Vec<_> = ours
                .root
                .map(|_| (ours.first_shown, theirs.first_shown))
                .into_iter()
                .collect();
            while let Some((one, other)) = open.pop() {
                assert_eq!(one, other, "{place}");
                if !seen.insert((one.of, one.part)) {
                    continue;
                }
                let (one, other) = (ours.shown(one), theirs.shown(other));
                assert_eq!(
                    (one.of, one.kids.len()),
                    (other.of, other.kids.len()),
                    "{place}"
                );
                match (&one.style, &other.style) {
                    (Some(one), Some(other)) => assert!(one.is(other), "{place}"),
                    (one, other) => assert_eq!(one.is_some(), other.is_some(), "{place}"),
                }
                open.extend(
                    one.kids
                        .iter()
                        .zip(&other.kids)
                        .filter_map(|(a, b)| a.zip(*b)),
                );
            }
            boxes = Some(ours);
            maker = source.maker;
        }
    }
    // Most of the page stays, though it is a small one.
    assert!(made[0] * 2 < made[1], "{made:?}");
}
