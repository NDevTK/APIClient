//! css-animations-1 §3 Keyframes: what the rule of a name has at each of its places.

use crate::block::{Declaration, Of};
use crate::interpolate::is_animatable;
use crate::motion;
use crate::properties::{LONGHANDS, Property};
use crate::rules::Rules;
use crate::sheet::{RuleKind, Sheet};
use crate::value::Item;
use crate::value_text;
use renderer_content::store::{Name, Store};
use std::collections::BTreeSet;

/// What a rule says for one place with one easing function: css-animations-2 §3.2 "group together".
#[derive(Clone, Default, PartialEq, Debug)]
pub struct Frame {
    pub offset: f64,
    /// The easing function up to the next one, where it says so.
    pub easing: Option<Vec<u16>>,
    /// `animation-composition`, where it has one.
    pub composite: Option<String>,
    /// Names of properties, longhands but where a shorthand waits for a variable, and the texts of their values, or none where the value
    /// beneath is meant.
    pub values: Vec<(String, Option<Vec<u16>>)>,
}

/// css-animations-2 §3.2 "Generate Initial and Final Frames": the properties that no keyframe at an end has are those beneath there, up to
/// the next one by the easing function that the element's style has.
pub fn with_ends(frames: &mut Vec<Frame>, easing: &[u16]) {
    let parts = |name: &str| match Property::of(name) {
        Some(property) => {
            let longhands = property.longhands().into_iter();
            let names = longhands.map(|at| LONGHANDS[usize::from(at)].name.to_owned());
            names.collect()
        }
        None => vec![name.to_owned()],
    };
    let of = |frame: &Frame| -> Vec<String> {
        let names = frame.values.iter();
        names.flat_map(|(name, _)| parts(name)).collect()
    };
    let all: BTreeSet<String> = frames.iter().flat_map(of).collect();
    for offset in [0.0, 1.0] {
        let own = frames.iter().filter(|frame| frame.offset == offset);
        let own: BTreeSet<String> = own.flat_map(of).collect();
        let missing = all.difference(&own).map(|name| (name.clone(), None));
        let missing: Vec<(String, Option<Vec<u16>>)> = missing.collect();
        if missing.is_empty() {
            continue;
        }
        let is_like = |frame: &Frame| {
            frame.offset == offset
                && frame.composite.is_none()
                && frame.easing.as_deref().is_none_or(|own| own == easing)
        };
        if let Some(at) = frames.iter().position(is_like) {
            frames[at].values.extend(missing);
            continue;
        }
        let new = Frame {
            offset,
            easing: Some(easing.to_vec()),
            composite: Some("replace".to_owned()),
            values: missing,
        };
        let at = match offset == 0.0 {
            true => frames.iter().filter(|frame| frame.offset == 0.0).count(),
            false => frames.len(),
        };
        frames.insert(at, new);
    }
}

impl Rules {
    /// The keyframes of the last rule with the name, by their places, or none where there is no such rule.
    pub fn keyframes(&self, store: &Store, name: Name) -> Option<Vec<Frame>> {
        let (sheet, at) = *self.keyframes.get(&name)?;
        let sheet = &self.sheets()[sheet as usize].sheet;
        let mut frames: Vec<Frame> = Vec::new();
        let mut next = at + 1;
        while next < sheet.rules[at as usize].behind {
            let rule = &sheet.rules[next as usize];
            next = rule.behind;
            let RuleKind::Keyframe(offsets) = &rule.kind else {
                continue;
            };
            let own = rule.declarations.start as usize..rule.declarations.end as usize;
            let own = declared(store, sheet, &sheet.declarations[own]);
            for offset in &sheet.offsets[offsets.start as usize..offsets.end as usize] {
                let offset = *offset;
                let is_it = |frame: &Frame| {
                    frame.offset == offset
                        && (&frame.easing, &frame.composite) == (&own.easing, &own.composite)
                };
                let at = frames.iter().position(is_it).unwrap_or_else(|| {
                    frames.push(Frame {
                        offset,
                        values: Vec::new(),
                        ..own.clone()
                    });
                    frames.len() - 1
                });
                let frame = &mut frames[at];
                for (name, text) in &own.values {
                    frame.values.retain(|(own, _)| own != name);
                    frame.values.push((name.clone(), text.clone()));
                }
            }
        }
        frames.sort_by(|a, b| a.offset.total_cmp(&b.offset));
        Some(frames)
    }
}

/// What a keyframe's declarations say, wherever it stands.
fn declared(store: &Store, sheet: &Sheet, all: &[Declaration]) -> Frame {
    let mut own = Frame::default();
    // An important one is ignored.
    for declaration in all.iter().filter(|declaration| !declaration.important) {
        let items = sheet.values.get(declaration.value);
        let text = || value_text::write(store, &sheet.values, items);
        let (name, text) = match (declaration.of, items) {
            (_, [Item::Shorthand(of, text)]) => {
                let text = &sheet.values.texts[*text as usize];
                let name = Property(*of).name().to_owned();
                (name, text.units().collect())
            }
            (Of::Custom(name), _) => (store.text(name).to_string(), text()),
            (Of::Property(property), _) => (property.name().to_owned(), text()),
        };
        if name == "animation-timing-function" {
            // As Chrome 159 has it, one with a variable is none.
            let text = renderer_base::Text::from_units(&text);
            own.easing = motion::read_easing(store, &text).map(|(_, text)| text);
            continue;
        }
        if name == "animation-composition" {
            own.composite = Some(String::from_utf16_lossy(&text));
            continue;
        }
        let is_longhand = Property::of(&name).is_some_and(|of| of.longhand().is_some());
        if !is_longhand || is_animatable(&name) {
            own.values.push((name, Some(text)));
        }
    }
    own
}
