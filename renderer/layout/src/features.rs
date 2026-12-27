//! css-fonts-4 §6 Font Feature Properties: the features of a font that a style asks for, or has off, each as OpenType names it.
//!
//! Residual. Not covered: capitals and raised figures of a font that has none, which Chrome makes of the others; and
//! `font-variant-alternates`, whose names are those of `@font-feature-values`. The next diffs build: a text in parts of other sizes; and
//! that rule. Absence shows as: small capitals that are small letters.

use crate::style::{word, words};
use renderer_css::grammar::Grammar;
use renderer_css::style::Style;
use renderer_css::value::Item;

type Feature = ([u8; 4], u32);

/// §7.2 Feature and variation precedence: what comes later counts more. `is_spaced`: the letters stand further apart than the font has it.
pub fn of(style: &Style, is_spaced: bool) -> Vec<Feature> {
    let mut all: Vec<Feature> = Vec::new();
    if word(style, "font-kerning") == "none" {
        all.push((*b"kern", 0));
    }
    let ligatures = words(style.named("font-variant-ligatures"));
    // css-text-4 §9.2: optional ligatures are none between letters that are spaced. Chrome 159 has it so whatever the property says, for
    // contextual forms too, and for a text whose speed counts.
    let is_off = is_spaced
        || ligatures.contains(&"none")
        || word(style, "text-rendering").eq_ignore_ascii_case("optimizespeed");
    if is_off {
        all.extend([b"liga", b"clig", b"calt"].map(|tag| (*tag, 0)));
    }
    for (name, of) in PROPERTIES {
        for word in words(style.named(name)) {
            let row = of.iter().find(|row| row.0 == word);
            if name == &"font-variant-ligatures" && is_off {
                continue;
            }
            for (tag, value) in row.map_or(&[][..], |row| row.1) {
                all.push((**tag, *value));
            }
        }
    }
    let settings = style.named("font-feature-settings");
    for setting in settings.items().split(|item| *item == Item::Comma) {
        let [Item::String(tag), value @ ..] = setting else {
            continue;
        };
        let tag: Vec<u8> = settings.values().texts[*tag as usize].to_string().into();
        let number = |item: &Item| settings.values().number(*item);
        let value = match value.first() {
            None => 1,
            Some(Item::Keyword(word)) => u32::from(Grammar::get().keywords.name(*word) != "off"),
            Some(item) => number(item).map_or(1, |(value, _)| value.max(0.0) as u32),
        };
        if let Ok(tag) = tag.try_into() {
            all.push((tag, value));
        }
    }
    all
}

type Row = (&'static str, &'static [(&'static [u8; 4], u32)]);

/// What each word of a property asks for.
const PROPERTIES: &[(&str, &[Row])] = &[
    (
        "font-variant-ligatures",
        &[
            ("common-ligatures", &[(b"liga", 1), (b"clig", 1)]),
            ("no-common-ligatures", &[(b"liga", 0), (b"clig", 0)]),
            ("discretionary-ligatures", &[(b"dlig", 1)]),
            ("no-discretionary-ligatures", &[(b"dlig", 0)]),
            ("historical-ligatures", &[(b"hlig", 1)]),
            ("no-historical-ligatures", &[(b"hlig", 0)]),
            ("contextual", &[(b"calt", 1)]),
            ("no-contextual", &[(b"calt", 0)]),
        ],
    ),
    (
        "font-variant-caps",
        &[
            ("small-caps", &[(b"smcp", 1)]),
            ("all-small-caps", &[(b"smcp", 1), (b"c2sc", 1)]),
            ("petite-caps", &[(b"pcap", 1)]),
            ("all-petite-caps", &[(b"pcap", 1), (b"c2pc", 1)]),
            ("unicase", &[(b"unic", 1)]),
            ("titling-caps", &[(b"titl", 1)]),
        ],
    ),
    (
        "font-variant-numeric",
        &[
            ("lining-nums", &[(b"lnum", 1)]),
            ("oldstyle-nums", &[(b"onum", 1)]),
            ("proportional-nums", &[(b"pnum", 1)]),
            ("tabular-nums", &[(b"tnum", 1)]),
            ("diagonal-fractions", &[(b"frac", 1)]),
            ("stacked-fractions", &[(b"afrc", 1)]),
            ("ordinal", &[(b"ordn", 1)]),
            ("slashed-zero", &[(b"zero", 1)]),
        ],
    ),
    (
        "font-variant-east-asian",
        &[
            ("jis78", &[(b"jp78", 1)]),
            ("jis83", &[(b"jp83", 1)]),
            ("jis90", &[(b"jp90", 1)]),
            ("jis04", &[(b"jp04", 1)]),
            ("simplified", &[(b"smpl", 1)]),
            ("traditional", &[(b"trad", 1)]),
            ("full-width", &[(b"fwid", 1)]),
            ("proportional-width", &[(b"pwid", 1)]),
            ("ruby", &[(b"ruby", 1)]),
        ],
    ),
    (
        "font-variant-position",
        &[("sub", &[(b"subs", 1)]), ("super", &[(b"sups", 1)])],
    ),
];
