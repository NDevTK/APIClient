//! Names of the store for the names in markup. A thread keeps the ones it met last, since the store is asked under a lock,
//! and the tables of HTML §13.2.6 that change a name.

use crate::unit::Unit;
use renderer_base::Text;
use renderer_content::store::{Name, Store};
use renderer_dom::{QName, Space};
use std::collections::HashMap;

/// HTML §13.2.6.5: the SVG elements whose names are not all lowercase.
const SVG_ELEMENTS: &str = "altGlyph altGlyphDef altGlyphItem animateColor animateMotion animateTransform clipPath feBlend \
     feColorMatrix feComponentTransfer feComposite feConvolveMatrix feDiffuseLighting feDisplacementMap feDistantLight \
     feDropShadow feFlood feFuncA feFuncB feFuncG feFuncR feGaussianBlur feImage feMerge feMergeNode feMorphology feOffset \
     fePointLight feSpecularLighting feSpotLight feTile feTurbulence foreignObject glyphRef linearGradient radialGradient \
     textPath";
/// HTML §13.2.6.1 "adjust SVG attributes".
const SVG_ATTRIBUTES: &str = "attributeName attributeType baseFrequency baseProfile calcMode clipPathUnits diffuseConstant \
     edgeMode filterUnits glyphRef gradientTransform gradientUnits kernelMatrix kernelUnitLength keyPoints keySplines \
     keyTimes lengthAdjust limitingConeAngle markerHeight markerUnits markerWidth maskContentUnits maskUnits numOctaves \
     pathLength patternContentUnits patternTransform patternUnits pointsAtX pointsAtY pointsAtZ preserveAlpha \
     preserveAspectRatio primitiveUnits refX refY repeatCount repeatDur requiredExtensions requiredFeatures \
     specularConstant specularExponent spreadMethod startOffset stdDeviation stitchTiles surfaceScale systemLanguage \
     tableValues targetX targetY textLength viewBox viewTarget xChannelSelector yChannelSelector zoomAndPan";
/// HTML §13.2.6.1 "adjust foreign attributes": the namespace, and the names with its prefix that lie in it.
const FOREIGN: [(Space, &str, &str); 3] = [
    (
        Space::XLink,
        "xlink:",
        "actuate arcrole href role show title type",
    ),
    (Space::Xml, "xml:", "lang space"),
    (Space::Xmlns, "xmlns:", "xlink"),
];

/// 2 to the 10th, the bits `find` leaves of a hash.
const SLOTS: usize = 1024;
/// Bytes of the names a thread keeps, with their length.
const SHORT: usize = 24;
type Spelling = [u64; SHORT / 8];

pub struct Names {
    /// The last name met of each hash, with its bytes: one with a unit past Latin-1 or a long one is always asked for.
    slots: Box<[(Spelling, Name); SLOTS]>,
    svg_elements: HashMap<Name, Name>,
    svg_attributes: HashMap<Name, QName>,
    foreign_attributes: HashMap<Name, QName>,
    definition_url: (Name, QName),
    /// The attribute that makes an element of HTML a custom one: HTML §4.13.1.
    pub is: QName,
    /// SVG 2 §5.6 The use element, which may ask for a file, and those of SMIL Animation 3, which begin by themselves.
    pub of_drawings: [QName; 5],
    /// Of the names of attributes that were asked about whether they are judged, each at the place of its number.
    judged: Box<[(Name, bool); JUDGED]>,
}

const JUDGED: usize = 256;

impl Names {
    pub fn new(store: &Store) -> Names {
        let lower = |name: &str| store.name(&name.to_ascii_lowercase());
        let mut foreign_attributes: HashMap<_, _> = FOREIGN
            .iter()
            .flat_map(|(space, prefix, names)| {
                names.split_ascii_whitespace().map(move |name| {
                    let whole = store.name(&format!("{prefix}{name}"));
                    (whole, QName::new(*space, store.name(name)))
                })
            })
            .collect();
        foreign_attributes.insert(Name::XMLNS, QName::new(Space::Xmlns, Name::XMLNS));
        Names {
            // No name is as long as these say.
            slots: Box::new([([u64::MAX; SHORT / 8], Name::EMPTY); SLOTS]),
            svg_elements: SVG_ELEMENTS
                .split_ascii_whitespace()
                .map(|name| (lower(name), store.name(name)))
                .collect(),
            svg_attributes: SVG_ATTRIBUTES
                .split_ascii_whitespace()
                .map(|name| (lower(name), QName::plain(store.name(name))))
                .collect(),
            foreign_attributes,
            definition_url: (
                lower("definitionURL"),
                QName::plain(store.name("definitionURL")),
            ),
            is: QName::plain(store.name("is")),
            of_drawings: ["use", "animate", "animateMotion", "animateTransform", "set"]
                .map(|name| QName::svg(store.name(name))),
            judged: Box::new([(Name::EMPTY, false); JUDGED]),
        }
    }

    /// Whether an attribute of this name may be one that Content Security Policy has a word on: `style`, `nonce`, and all that begin as the
    /// name of an event handler does.
    pub fn is_judged(&mut self, store: &Store, name: QName) -> bool {
        let local = name.local();
        let known = &mut self.judged[local.0 as usize % JUDGED];
        if known.0 != local {
            let text = store.text(local).to_string();
            *known = (
                local,
                text.starts_with("on") || matches!(&text[..], "style" | "nonce"),
            );
        }
        known.1
    }

    /// The name of `units` with its ASCII letters in lowercase.
    pub fn lower<U: Unit>(&mut self, store: &Store, units: &[U]) -> Name {
        self.find::<U, true>(store, units)
    }

    /// The name of `units` as they are.
    pub fn exact<U: Unit>(&mut self, store: &Store, units: &[U]) -> Name {
        self.find::<U, false>(store, units)
    }

    #[inline]
    fn find<U: Unit, const FOLD: bool>(&mut self, store: &Store, units: &[U]) -> Name {
        let mut bytes = [0; SHORT];
        let mut all = 0;
        for (byte, unit) in bytes.iter_mut().zip(units) {
            let unit = form::<FOLD>(unit.unit());
            *byte = unit as u8;
            all |= unit;
        }
        if units.len() >= SHORT || all > 0xFF {
            let units: Vec<u16> = units.iter().map(|u| form::<FOLD>(u.unit())).collect();
            return store.intern(Text::from_units(&units));
        }
        // The length is the last byte, which no name reaches.
        bytes[SHORT - 1] = units.len() as u8;
        let words: Spelling = std::array::from_fn(|i| {
            let eight = bytes[i * 8..i * 8 + 8].try_into();
            u64::from_le_bytes(eight.expect("eight bytes"))
        });
        let hash = words.iter().fold(0, |hash: u64, word| {
            (hash.rotate_left(29) ^ word).wrapping_mul(0x9E37_79B9_7F4A_7C15)
        });
        let slot = &mut self.slots[(hash >> 54) as usize];
        if slot.0 != words {
            let name = store.intern(Text::Latin1(bytes[..units.len()].into()));
            *slot = (words, name);
        }
        slot.1
    }

    pub fn svg_element(&self, name: Name) -> Name {
        self.svg_elements.get(&name).copied().unwrap_or(name)
    }

    /// The name an attribute of markup has on an element of `space`, which is not HTML's.
    pub fn foreign_attribute(&self, space: Space, name: Name) -> QName {
        if let Some(foreign) = self.foreign_attributes.get(&name) {
            return *foreign;
        }
        let own = match space {
            Space::Svg => self.svg_attributes.get(&name).copied(),
            Space::MathMl => (name == self.definition_url.0).then_some(self.definition_url.1),
            _ => None,
        };
        own.unwrap_or(QName::plain(name))
    }
}

pub fn lower(unit: u16) -> u16 {
    if (0x41..=0x5A).contains(&unit) {
        unit + 0x20
    } else {
        unit
    }
}

#[inline(always)]
fn form<const FOLD: bool>(unit: u16) -> u16 {
    if FOLD { lower(unit) } else { unit }
}
