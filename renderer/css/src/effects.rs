//! Web Animations §5.3.4 The effect value of a keyframe effect and §5.4 Combining effects: the style of an element with what its
//! animations and transitions make of it, over the one that the rules give.
//!
//! What is mixed goes into the cascade as declarations of its own, so a length in `em` follows a size that moves: css-cascade-5 §6.1 has
//! animations behind the author's normal ones, and transitions behind all.

use crate::block::{Block, Declaration, Of};
use crate::cascade::Origin;
use crate::interpolate;
use crate::properties::longhand;
use crate::resolver::{How, Maker, Subject};
use crate::style::{Computed, Style};
use crate::value::Item;
use renderer_base::Text;
use renderer_js::store::Store;
use std::sync::Arc;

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

fn custom(style: &Style, of: Of) -> Option<Text> {
    let Of::Custom(name) = of else {
        return None;
    };
    let own = style.alone.get(name).or_else(|| style.variables.get(name));
    own.map(|text| Text::clone(text))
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

    /// The style of an element that has the plain one, with these over it, the strongest last.
    pub(crate) fn moved(
        &mut self,
        subject: &Subject<'_>,
        plain: &Arc<Style>,
        layers: &[Layer],
    ) -> Arc<Style> {
        // What is mixed so far, which the next one of the same property begins with.
        let mut mixed: Vec<(Of, Computed, bool)> = Vec::new();
        let mut texts: Vec<(Of, Text, bool)> = Vec::new();
        for layer in layers {
            let ends = [&layer.from, &layer.to].map(|text| {
                let block = self.over_all(subject.of.store, text.as_ref()?);
                Some(
                    self.made_over(subject, &[(block, Origin::Transition)], How::Kept)
                        .0,
                )
            });
            let Of::Property(property) = layer.of else {
                let is_first = layer.share < 0.5;
                let end = &ends[usize::from(!is_first)];
                let text = custom(end.as_ref().unwrap_or(plain), layer.of);
                texts.retain(|(of, ..)| *of != layer.of);
                texts.extend(text.map(|text| (layer.of, text, layer.is_transition)));
                continue;
            };
            let own = mixed.iter().position(|(of, ..)| *of == layer.of);
            let beneath = match own {
                Some(at) => mixed.remove(at).1,
                None => plain.get(property.0).clone(),
            };
            let color = longhand("color");
            // css-color-4 §9.4: in `color` itself it is that of the element around.
            let current = match property.0 == color {
                true => subject.around.map_or(plain, |around| around),
                false => plain,
            };
            let current = current.get(color);
            let end = |at: usize| match (&ends[at], layer.composites[at]) {
                (None, _) => beneath.clone(),
                (Some(style), Composite::Replace) => style.get(property.0).clone(),
                (Some(style), how) => {
                    let accumulates = how == Composite::Accumulate;
                    let own = style.get(property.0);
                    interpolate::combined(property.0, &beneath, own, accumulates, current)
                }
            };
            let (from, to) = (end(0), end(1));
            let value = interpolate::animated(property.0, &from, &to, layer.share, current);
            mixed.push((layer.of, value, layer.is_transition));
        }
        let blocks = [false, true].map(|is_transition| {
            let mut block = Block::default();
            let put = |block: &mut Block, of: Of, items: &[Item]| {
                let value = block.values.put(items);
                block.declarations.push(Declaration {
                    of,
                    value,
                    important: is_transition,
                });
            };
            for (of, value, is) in &mixed {
                if *is == is_transition {
                    let items = block.values.copy(value.values(), value.items());
                    put(&mut block, *of, &items);
                }
            }
            for (of, text, is) in &texts {
                if *is == is_transition {
                    let text = Item::Tokens(block.values.text(text.clone()));
                    put(&mut block, *of, &[text]);
                }
            }
            block
        });
        let [animations, transitions] = blocks.map(Arc::new);
        let over = [
            (animations, Origin::Animation),
            (transitions, Origin::Transition),
        ];
        self.made_over(subject, &over, How::Once).0
    }
}
