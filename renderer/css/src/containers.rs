//! css-conditional-5 §5 Container Queries: which rules hold for an element by the containers around it, and the elements whose style
//! goes by the size of one. Layout says the sizes, each before the styles of what is in the container are asked for: they are of the
//! world that the resolver is of.
//!
//! Residual. Not covered: vertical lines, in which `inline-size` is the height; and `style()` of a container by its name, where one between
//! has the property as it was. The next diffs build: both axes by the container's own writing mode, and a look for those that asked by
//! name. Absence shows as: a rule by `inline-size` that goes by the width of a box with vertical text.

use crate::grammar::Grammar;
use crate::matching::Matching;
use crate::media::container::{Container, Query};
use crate::numeric::Unit;
use crate::resolver::{Maker, Resolver};
use crate::rules::{Found, Rules};
use crate::scopes::{Scopes, heirs};
use crate::sheet::{Rule, Sheet};
use crate::style::{Computed, Style};
use crate::styles::Near;
use crate::value::Item;
use renderer_base::{Text, Work};
use renderer_dom::{Node, shadow};
use renderer_heap::Ref;
use std::borrow::Cow;
use std::cell::Cell;
use std::rc::Rc;
use std::sync::Arc;

/// The width and the height of a content box in pixels, along the axes that a container answers for.
pub type Size = [Option<f64>; 2];

/// Whether a text may have a unit that is relative to a container.
pub(crate) fn names_unit(text: &Text) -> bool {
    has(text, b"cq")
}

/// Whether a text has this word, which is in lower case, in whatever case.
fn has(text: &Text, word: &[u8]) -> bool {
    fn is_in<U: Copy + Into<u16>>(units: &[U], word: &[u8]) -> bool {
        let is = |(unit, own): (&U, &u8)| {
            let unit: u16 = (*unit).into();
            unit == u16::from(*own) || unit == u16::from(own.to_ascii_uppercase())
        };
        units
            .windows(word.len())
            .any(|units| units.iter().zip(word).all(is))
    }
    match text {
        Text::Latin1(units) => is_in(units, word),
        Text::Units(units) => is_in(units, word),
    }
}

/// What the style that a rule is part of may go by.
#[derive(Clone, Copy, Debug)]
pub(crate) struct May {
    /// It stands in a condition of a container, or a value of it may have their units.
    ask: bool,
    /// A value of it names something else, which may have them.
    name: bool,
}

impl May {
    pub(crate) fn of(sheet: &Sheet, rule: &Rule, is_within: bool) -> May {
        use Unit::{Cqb, Cqh, Cqi, Cqmax, Cqmin, Cqw};
        let mut may = May {
            ask: is_within,
            name: false,
        };
        let own = rule.declarations.start as usize..rule.declarations.end as usize;
        for item in (sheet.declarations[own].iter()).flat_map(|own| sheet.values.get(own.value)) {
            match item {
                Item::Numeric(unit, ..) | Item::Wide(unit, _) => {
                    may.ask |= matches!(unit, Cqw | Cqh | Cqi | Cqb | Cqmin | Cqmax);
                }
                Item::Tokens(at) | Item::Shorthand(_, at) => {
                    let text = &sheet.values.texts[*at as usize];
                    may.ask |= names_unit(text) || has(text, b"attr(");
                    may.name |= has(text, b"var(");
                }
                _ => {}
            }
        }
        may
    }

    pub(crate) fn asks(self, style: &Style) -> bool {
        self.ask || self.name && (style.variables.may_ask || style.alone.may_ask)
    }
}

/// §5.1 `container-type`: the axes along which the element is a container for size queries, if its box may be one.
pub fn axes(style: &Style) -> [bool; 2] {
    let kinds = kinds(style);
    match kinds[0] && contains_size(style) {
        true => kinds,
        false => [false; 2],
    }
}

/// css-contain-2 §3.1 Size Containment: whether the element may have it. A table, a part of one and an inline box do not.
pub fn contains_size(style: &Style) -> bool {
    const NONE: [&str; 9] = [
        "none",
        "contents",
        "inline",
        "table",
        "inline-table",
        "ruby",
        "block ruby",
        "math",
        "inline math",
    ];
    let display: Vec<&str> = words(style.named("display")).collect();
    let display = display.join(" ");
    let is_part = ["table-", "ruby-"].iter().any(|of| display.starts_with(of));
    !is_part && !NONE.contains(&&*display)
}

fn words(value: &Computed) -> impl Iterator<Item = &'static str> {
    let word = |item: &Item| match item {
        Item::Keyword(word) => Some(Grammar::get().keywords.name(*word)),
        _ => None,
    };
    value.items().iter().filter_map(word)
}

/// The axes that `container-type` names.
fn kinds(style: &Style) -> [bool; 2] {
    let has = |name: &str| words(style.named("container-type")).any(|word| word == name);
    let both = has("size");
    [both || has("inline-size"), both]
}

/// Whether what asks for two styles as those of a container finds the same.
pub(crate) fn is_alike(one: &Style, other: &Style) -> bool {
    let of = |name| one.named(name) == other.named(name);
    let is_none = [one, other].iter().all(|of| kinds(of) == [false; 2]);
    of("container-type")
        && of("container-name")
        && axes(one) == axes(other)
        && Arc::ptr_eq(&one.alone, &other.alone)
        && (is_none || of("font-size") && of("line-height"))
}

impl Resolver {
    /// The element is a container of this size from now on, or of none that is known.
    pub fn resize(&mut self, element: Ref<Node>, size: Option<Size>) {
        if self.sizes.get(element).copied() == size {
            return;
        }
        self.sizes.remove(element);
        if let Some(size) = size {
            self.sizes.entry(element, || size);
        }
        self.round.resized.push(element);
        // An element in it may have several styles until the next style change event, and only the first and the last of them count.
        self.round.keeps_all = true;
    }

    pub(crate) fn size(&self, element: Ref<Node>) -> Option<Size> {
        self.sizes.get(element).copied()
    }

    /// Whether the style of an element that has its own goes by the size of a container, be it by that of an element around it.
    pub fn goes_by_size(&self, of: Matching<'_>, element: Ref<Node>) -> bool {
        let around = |r: &Ref<Node>| shadow::around(of.store, of.mem, *r);
        let mut all = std::iter::successors(Some(element), around);
        let asks = |r: Ref<Node>| self.entries.get(r).is_some_and(|entry| entry.asks);
        let mut around = self.around(of, element, true);
        all.any(asks) && around.any(|(_, style)| axes(style) != [false; 2])
    }

    /// Has the styles made again that asked for something of a container that the element is in. One element of those in `Round::resized`.
    pub(crate) fn look_in(&mut self, of: Matching<'_>, r: Ref<Node>, work: &mut Work) {
        for kid in heirs(of, r) {
            work.charge(1);
            let Some(entry) = self.entries.get(kid) else {
                continue;
            };
            let (asks, has_others) = (entry.asks, entry.pseudo.is_some());
            if asks {
                self.mark(kid, false);
            }
            if asks && has_others {
                self.round.tell(kid);
            }
            self.round.resized.push(kid);
        }
    }

    /// The elements that may be a container for one, the nearest first. `itself`: a pseudo-element of it asks.
    fn around<'a>(
        &'a self,
        of: Matching<'a>,
        element: Ref<Node>,
        itself: bool,
    ) -> impl Iterator<Item = (Ref<Node>, &'a Arc<Style>)> {
        let all =
            std::iter::successors(Some(element), move |r| shadow::around(of.store, of.mem, *r));
        let all = all.skip(usize::from(!itself));
        all.filter_map(|r| Some((r, &self.entries.get(r)?.style)))
    }

    /// §7 Container Relative Lengths: along each axis the size of the nearest container that has one there.
    pub(crate) fn sizes(&self, of: Matching<'_>, element: Ref<Node>, itself: bool) -> Size {
        let mut found = [None; 2];
        for (r, style) in self.around(of, element, itself) {
            let axes = axes(style);
            for axis in 0..2 {
                if found[axis].is_none() && axes[axis] {
                    found[axis] = self.sizes.get(r).and_then(|size| size[axis]);
                }
            }
            if found.iter().all(Option::is_some) {
                break;
            }
        }
        found
    }

    /// §5.4: the nearest that has the name and is a container for what is asked, with its size as far as it has one.
    fn container<'a>(
        &'a self,
        of: Matching<'a>,
        element: Ref<Node>,
        itself: bool,
        query: &Query,
    ) -> Option<(Ref<Node>, &'a Arc<Style>, Size)> {
        let is_one = |style: &Style| {
            let kinds = kinds(style);
            let name = |name| {
                let own = style.named("container-name").items();
                own.contains(&Item::Ident(name))
            };
            (0..2).all(|axis| kinds[axis] || !query.axes[axis]) && query.name.is_none_or(name)
        };
        let mut all = self.around(of, element, itself);
        let (r, style) = all.find(|(_, style)| is_one(style))?;
        let (axes, size) = (axes(style), self.sizes.get(r).copied().unwrap_or_default());
        let size = [0, 1].map(|axis: usize| size[axis].filter(|_| axes[axis]));
        Some((r, style, size))
    }

    /// Those of the rules whose conditions hold for the element, or for a pseudo-element of it. `asked` is set where some have one.
    pub(crate) fn holding<'a>(
        &self,
        maker: &Maker,
        rules: &Scopes,
        of: Matching<'_>,
        (element, itself): (Ref<Node>, bool),
        found: &'a [Found],
        asked: &Cell<bool>,
    ) -> Cow<'a, [Found]> {
        let placed = |found: &Found| rules.get(found.set).get(found.rule).expect("it was found");
        let is_asked = |of: &Found| rules.get(of.set).asks_containers() && placed(of).within != 0;
        if !found.iter().any(is_asked) {
            return Cow::Borrowed(found);
        }
        asked.set(true);
        let holds = |found: &Found| {
            let own: &Rules = rules.get(found.set);
            own.conditions(placed(found)).all(|queries| {
                queries.hold(|query| {
                    let (r, style, size) = self.container(of, element, itself, query)?;
                    let near = Near {
                        style,
                        root: self.root_style(of.mem, r),
                        sizes: self.sizes(of, r, false),
                    };
                    let (near, styles) = (Rc::new(near), maker.styles());
                    let other = near.clone();
                    Some(Container {
                        size,
                        length: Box::new(move |value, unit| styles.length(&near, value, unit)),
                        custom: Box::new(move |name, value| {
                            styles.has_custom(of.store, &other, name, value)
                        }),
                    })
                })
            })
        };
        let all = found.iter().filter(|found| holds(found)).copied();
        Cow::Owned(all.collect())
    }
}
