//! Web Animations §5.3.4 The effect value of a keyframe effect and §5.4 Combining effects: the style of an element with what its
//! animations and transitions make of it, over the one that the rules give.
//!
//! What is mixed goes into the cascade as declarations of its own: css-cascade-5 §6.1 has animations behind the author's normal ones, and
//! transitions behind all. What a keyframe names, a custom property or the size of the font, may move as well and is found first.

use crate::block::{Block, Declaration, Of};
use crate::cascade::{Declared, Origin, is_logical};
use crate::interpolate::Way;
use crate::properties::{LONGHANDS, Property, longhand};
use crate::registered::has_font_unit;
use crate::resolver::{self, How, Maker, Subject};
use crate::style::{Computed, Style};
use crate::styles::{Kind, On, is_apart};
use crate::value::Values;
use renderer_base::Text;
use renderer_base::hash::Seeded;
use renderer_content::store::Name;
use renderer_dom::QName;
use renderer_js::store::Store;
use std::collections::HashSet;
use std::sync::{Arc, OnceLock};

/// Web Animations §6.7 The CompositeOperation enumeration.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Composite {
    Replace,
    Add,
    Accumulate,
}

/// What one animation makes of one longhand or custom property at a moment.
#[derive(Clone, PartialEq, Debug)]
pub struct Layer {
    pub of: Of,
    /// The declarations of the two keyframes around the moment, or none where the value beneath is meant.
    pub from: Option<Text>,
    pub to: Option<Text>,
    /// How each of the two goes with the value beneath.
    pub composites: [Composite; 2],
    /// How far it is from the one to the other.
    pub share: f64,
    pub is_transition: bool,
}

impl Layer {
    pub fn longhand(&self) -> Option<u16> {
        match self.of {
            Of::Property(property) => Some(property.0),
            Of::Custom(_) => None,
        }
    }
}

/// Those that say what a unit of the element's font is, and what `currentcolor` is.
struct First {
    fonts: [Of; 6],
    color: Of,
}

fn first() -> &'static First {
    static FIRST: OnceLock<First> = OnceLock::new();
    FIRST.get_or_init(|| {
        let of = |name| Of::Property(Property(longhand(name)));
        First {
            fonts: [
                of("font-family"),
                of("font-size"),
                of("font-stretch"),
                of("font-style"),
                of("font-weight"),
                of("line-height"),
            ],
            color: of("color"),
        }
    })
}

/// All layers of one property, the strongest last, and what their keyframes name.
struct Group<'a> {
    of: Of,
    layers: Vec<&'a Layer>,
    names: HashSet<Name, Seeded>,
    /// One of them may have a unit of the element's own font.
    is_by_font: bool,
}

impl Group<'_> {
    /// Whether another one has to be known before this is.
    fn waits(&self, other: &Group<'_>) -> bool {
        let is_longhand = matches!(self.of, Of::Property(_));
        let is_font = first().fonts.contains(&self.of);
        match other.of {
            Of::Custom(name) => {
                // One that is named by another way moves too.
                let is_before = is_longhand || other.names.is_empty();
                self.names.contains(&name) || !self.names.is_empty() && is_before
            }
            of if first().fonts.contains(&of) => self.is_by_font && !is_font,
            of => of == first().color && is_longhand && !is_font,
        }
    }

    /// Whether what it comes to goes by the style of the moment.
    fn asks(&self) -> bool {
        let is_beneath = |layer: &&Layer| {
            layer.from.is_none()
                || layer.to.is_none()
                || layer.composites != [Composite::Replace; 2]
        };
        !self.names.is_empty() || self.is_by_font || self.layers.iter().any(is_beneath)
    }
}

/// What a property is by its layers, and whether the last one is a transition.
struct Moving {
    of: Of,
    value: Computed,
    is_transition: bool,
}

/// What these are in the cascade.
fn declared(moving: &[Moving]) -> [(Arc<Block>, Origin); 2] {
    [(false, Origin::Animation), (true, Origin::Transition)].map(|(is_transition, origin)| {
        let mut block = Block::default();
        for one in moving {
            if one.is_transition != is_transition {
                continue;
            }
            let items = block.values.copy(one.value.values(), one.value.items());
            let value = block.values.put(&items);
            block.declarations.push(Declaration {
                of: one.of,
                value,
                important: is_transition,
            });
        }
        (Arc::new(block), origin)
    })
}

impl Maker {
    /// The block of a declaration that no other stands over, so that a style with it says what it computes to.
    pub(crate) fn over_all(&mut self, store: &Store, text: &Text) -> Arc<Block> {
        let text = match text.is_empty() {
            true => text.clone(),
            false => Text::from(format!("{text} !important").as_str()),
        };
        self.block(store, text, false)
    }

    /// The layers by their properties, each behind what it asks for.
    fn grouped<'a>(&mut self, store: &Store, layers: &'a [Layer]) -> Vec<Group<'a>> {
        let mut waiting: Vec<Group<'_>> = Vec::new();
        for layer in layers {
            let at = waiting.iter().position(|group| group.of == layer.of);
            let at = at.unwrap_or_else(|| {
                waiting.push(Group {
                    of: layer.of,
                    layers: Vec::new(),
                    names: HashSet::default(),
                    is_by_font: false,
                });
                waiting.len() - 1
            });
            let group = &mut waiting[at];
            group.layers.push(layer);
            for text in [&layer.from, &layer.to].into_iter().flatten() {
                group.names.extend(self.styles.names(store, text));
                group.is_by_font |= has_font_unit(text);
            }
        }
        let mut ordered: Vec<Group<'_>> = Vec::new();
        while !waiting.is_empty() {
            let is_ready = |at: &usize| {
                let mut others = waiting.iter().enumerate().filter(|(other, _)| other != at);
                !others.any(|(_, other)| waiting[*at].waits(other))
            };
            // Where all wait for each other the first one goes on without.
            let at = (0..waiting.len()).find(is_ready).unwrap_or_default();
            ordered.push(waiting.remove(at));
        }
        ordered
    }

    /// The style of an element that has the plain one, with these over it, the strongest last.
    pub(crate) fn moved(
        &mut self,
        subject: &Subject<'_>,
        plain: &Arc<Style>,
        layers: &[Layer],
    ) -> Arc<Style> {
        let mut moving: Vec<Moving> = Vec::new();
        // The style of the moment, once something moves that others may name.
        let mut now: Option<Arc<Style>> = None;
        for group in self.grouped(subject.of.store, layers) {
            let is_named = |one: &Moving| match one.of {
                Of::Custom(_) => true,
                of => first().fonts.contains(&of),
            };
            let over = match group.asks() && moving.iter().any(is_named) {
                true => declared(&moving).to_vec(),
                false => Vec::new(),
            };
            if !over.is_empty() && now.is_none() {
                now = Some(self.made_over(subject, &over, How::Once).0);
            }
            let beneath = now.as_ref().filter(|_| !over.is_empty()).unwrap_or(plain);
            let colored = moving.iter().find(|one| one.of == first().color);
            let current = match (group.of == first().color, colored) {
                // css-color-4 §9.4: in `color` itself it is that of the element around.
                (true, _) => subject.around.unwrap_or(plain).get(longhand("color")),
                (false, Some(moving)) => &moving.value,
                (false, None) => plain.get(longhand("color")),
            };
            let current = current.clone();
            let mut value = None;
            for layer in &group.layers {
                value = self.layered(subject, layer, (beneath, value), &over, &current);
            }
            let Some(value) = value else {
                continue;
            };
            moving.push(Moving {
                of: group.of,
                value,
                is_transition: group.layers.last().is_some_and(|layer| layer.is_transition),
            });
            if moving.last().is_some_and(is_named) {
                now = None;
            }
        }
        let how = How::Moved {
            is_styled: plain.is_styled,
        };
        self.put_over(subject, plain, &moving, how)
            .unwrap_or_else(|| self.made_over(subject, &declared(&moving), how).0)
    }

    /// The same where each value is put in beside all others, and none where one goes by another or an important declaration may stand over it.
    fn put_over(
        &mut self,
        subject: &Subject<'_>,
        plain: &Style,
        moving: &[Moving],
        how: How,
    ) -> Option<Arc<Style>> {
        let is_apart = |one: &Moving| matches!(one.of, Of::Property(Property(at)) if is_apart(at));
        if !moving.iter().all(is_apart) {
            return None;
        }
        let is_over = |of: &Declaration| {
            let is_same = |one: &Moving| !one.is_transition && one.of == of.of;
            let may_be = matches!(of.of, Of::Property(Property(at)) if is_logical(at));
            of.important && (may_be || moving.iter().any(is_same))
        };
        let own = self.own_block(subject);
        let own = own.iter().flat_map(|own| own.declarations.iter());
        let found = resolver::declared(subject.rules, subject.found);
        let found = found.iter().filter(|of| of.important);
        if found.flat_map(|of| of.declarations).chain(own).any(is_over) {
            return None;
        }
        let over = declared(moving);
        let base = self.styles.environment().base.clone();
        let all = over
            .each_ref()
            .map(|(block, origin)| Declared::of_block(block, *origin, base.as_deref()));
        let (store, mem, element) = (subject.of.store, subject.of.mem, subject.element);
        let on = On {
            around: subject.around.map(|style| &**style),
            root: subject.root.map(|style| &**style),
            attribute: &|name| resolver::attribute(store, mem, element, QName::plain(name)),
            place: &|| resolver::place_of(mem, element),
            containers: subject.containers,
            kind: Kind::Plain,
            is_past: false,
            is_styled: None,
        };
        let style = Arc::new(self.styles.over(store, &on, plain, &all));
        if cfg!(debug_assertions) {
            let mut whole = Style::clone(&self.made_over(subject, &over, how).0);
            whole.takes |= style.takes;
            let is_other = |at: &u16| style.get(*at) != whole.get(*at);
            let others = (0..LONGHANDS.len() as u16).filter(is_other);
            let others: Vec<_> = others.map(|at| LONGHANDS[usize::from(at)].name).collect();
            debug_assert!(
                style.is(&whole),
                "what moves is put over another style: {others:?}"
            );
        }
        Some(style)
    }

    /// What a layer makes of a property that is so by the layers beneath it, or by the style where there is none. `over`: what is in the
    /// cascade of its keyframes.
    fn layered(
        &mut self,
        subject: &Subject<'_>,
        layer: &Layer,
        (style, value): (&Arc<Style>, Option<Computed>),
        over: &[(Arc<Block>, Origin)],
        current: &Computed,
    ) -> Option<Computed> {
        let store = subject.of.store;
        let ends = [&layer.from, &layer.to].map(|text| Some(self.over_all(store, text.as_ref()?)));
        let is_first = layer.share < 0.5;
        if self.styles.is_any(layer.of) {
            // It has no way, and is put together with all others of the style.
            let end = ends[usize::from(!is_first)].as_ref();
            let Some((block, one)) = end.and_then(|end| Some((end, end.declarations.first()?)))
            else {
                return value;
            };
            let mut values = Values::default();
            values.items = values.copy(&block.values, block.values.get(one.value));
            return Some(Computed::of(values));
        }
        let ends = ends.map(|block| {
            let how = if over.is_empty() {
                How::Kept
            } else {
                How::Once
            };
            let over = [over, &[(block?, Origin::Transition)]].concat();
            let style = self.made_over(subject, &over, how).0;
            self.styles.value(&style, layer.of)
        });
        let beneath = value.or_else(|| self.styles.value(style, layer.of));
        let mixed = |from: &Computed, to: &Computed, way| {
            self.styles
                .between(store, layer.of, [from, to], way, current)
        };
        let [from, to] = [0, 1].map(|at: usize| {
            let (own, beneath) = (ends[at].as_ref(), beneath.as_ref());
            match (own.zip(beneath), layer.composites[at]) {
                (None, _) => own.or(beneath).cloned(),
                (Some((own, _)), Composite::Replace) => Some(own.clone()),
                (Some((own, beneath)), Composite::Add) => Some(mixed(beneath, own, Way::Add)),
                (Some((own, beneath)), _) => Some(mixed(beneath, own, Way::Accumulate)),
            }
        });
        match (from, to) {
            (Some(from), Some(to)) => Some(mixed(&from, &to, Way::Share(layer.share))),
            (from, to) => {
                if is_first {
                    from
                } else {
                    to
                }
            }
        }
    }
}
