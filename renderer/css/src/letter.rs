//! css-pseudo-4 §2.2.4 Styling the First-Letter Pseudo-elements: the properties that apply to `::first-letter`, those of Chrome 159. A
//! declaration of any other one there is as if it were not.

use crate::properties::longhand;
use std::sync::OnceLock;

/// As getComputedStyle() of Chrome 159 tells of each longhand that is declared for one.
#[rustfmt::skip]
const APPLIES: &[&str] = &[
    "-webkit-border-horizontal-spacing", "-webkit-border-image", "-webkit-border-vertical-spacing", "-webkit-font-smoothing",
    "background-attachment", "background-blend-mode", "background-clip", "background-color", "background-image",
    "background-origin", "background-repeat", "background-size", "border-block-end-color", "border-block-end-style",
    "border-block-end-width", "border-block-start-color", "border-block-start-style", "border-block-start-width",
    "border-bottom-color", "border-bottom-left-radius", "border-bottom-right-radius", "border-bottom-style",
    "border-bottom-width", "border-end-end-radius", "border-end-start-radius", "border-image-outset", "border-image-repeat",
    "border-image-slice", "border-image-source", "border-image-width", "border-inline-end-color", "border-inline-end-style",
    "border-inline-end-width", "border-inline-start-color", "border-inline-start-style", "border-inline-start-width",
    "border-left-color", "border-left-style", "border-left-width", "border-right-color", "border-right-style",
    "border-right-width", "border-start-end-radius", "border-start-start-radius", "border-top-color", "border-top-left-radius",
    "border-top-right-radius", "border-top-style", "border-top-width", "box-shadow", "color", "corner-bottom-left-shape",
    "corner-bottom-right-shape", "corner-end-end-shape", "corner-end-start-shape", "corner-start-end-shape",
    "corner-start-start-shape", "corner-top-left-shape", "corner-top-right-shape", "float", "font-family",
    "font-feature-settings", "font-kerning", "font-optical-sizing", "font-palette", "font-size", "font-size-adjust",
    "font-stretch", "font-style", "font-synthesis-small-caps", "font-synthesis-style", "font-synthesis-weight",
    "font-variant-alternates", "font-variant-caps", "font-variant-east-asian", "font-variant-emoji", "font-variant-ligatures",
    "font-variant-numeric", "font-variant-position", "font-variation-settings", "font-weight", "initial-letter",
    "letter-spacing", "line-height", "margin-block-end", "margin-block-start", "margin-bottom", "margin-inline-end",
    "margin-inline-start", "margin-left", "margin-right", "margin-top", "opacity", "padding-bottom", "padding-left",
    "padding-right", "padding-top", "text-decoration-color", "text-decoration-inset", "text-decoration-line",
    "text-decoration-skip-ink", "text-decoration-style", "text-decoration-thickness", "text-justify", "text-shadow",
    "text-transform", "text-underline-offset", "text-underline-position", "vertical-align", "visibility", "word-spacing",
];

/// Whether a longhand applies to it.
pub fn applies(at: u16) -> bool {
    static ALL: OnceLock<Vec<u16>> = OnceLock::new();
    // Both are in the order of the names.
    let all = ALL.get_or_init(|| APPLIES.iter().map(|name| longhand(name)).collect());
    all.binary_search(&at).is_ok()
}
