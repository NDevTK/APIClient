//! What Chrome 159.0.8154.112 says of a property's value: whether it is one, and how the CSSOM writes it; of a shorthand, the
//! longhands that it sets. The lines are a part of the 960,000 that were asked, by the words of the standards' syntaxes, by those
//! syntaxes at random, and by damage done to such values.

use renderer_base::Work;
use renderer_css::block::BlockReader;
use renderer_css::declaration::DeclarationReader;
use renderer_css::parser::Text;
use renderer_css::properties::{LONGHANDS, Property};
use renderer_css::token::Source;
use renderer_css::tokenizer::Tokens;
use renderer_css::value::Values;
use renderer_css::value_text;
use renderer_js::store::Store;
use std::task::Poll;

/// The value as the CSSOM writes it, read in steps of so much work.
fn written(store: &Store, name: &str, value: &str, piece: u32) -> Option<String> {
    let units: Vec<u16> = value.encode_utf16().collect();
    let mut tokens = Tokens::default();
    while !tokens.step(&units[..], &mut Work::new(piece)) {}
    let source = Source { units: &units[..] };
    let text = Text {
        source,
        tokens: &tokens.list,
    };
    let property = Property::of(name).expect("Chrome has the property");
    let mut values = Values::default();
    let mut reader = DeclarationReader::new(property, text.trimmed(0..text.end()));
    let sets = loop {
        if let Poll::Ready(sets) =
            reader.step(text, store, false, &mut values, &mut Work::new(piece))
        {
            break sets?;
        }
    };
    let write = |(longhand, value): &(u16, _)| {
        let text = String::from_utf16_lossy(&value_text::write(store, &values, values.get(*value)));
        match property.shorthand() {
            None => text,
            Some(_) => format!("{}: {text}", LONGHANDS[usize::from(*longhand)].name),
        }
    };
    Some(sets.iter().map(write).collect::<Vec<_>>().join("; "))
}

#[test]
fn values_are_those_of_chrome() {
    let store = Store::new();
    let mut wrong = Vec::new();
    for line in include_str!("chrome/values.txt").lines() {
        let [name, value, chrome] = line.split('\t').collect::<Vec<_>>()[..] else {
            panic!("a line has three parts: {line}");
        };
        for piece in [1, 1000] {
            let ours = written(&store, name, value, piece);
            if ours.as_deref().unwrap_or("-") != chrome {
                wrong.push(format!(
                    "{name} ({piece}): {value}\n  Chrome {chrome}\n  ours   {ours:?}"
                ));
            }
        }
    }
    assert!(
        wrong.is_empty(),
        "{} differ\n{}",
        wrong.len(),
        wrong[..wrong.len().min(20)].join("\n")
    );
}

/// Its items can be read in 2^40 ways and more, none of which fits what is behind them. As in Chrome 159.
#[test]
fn a_long_list_is_refused_as_soon() {
    let store = Store::new();
    let list = |item: &str, end: &str| vec![item; 40].join(",") + end;
    for (name, item) in [
        ("animation", "a 1s ease 2s 3 both"),
        ("transition", "opacity 1s ease 2s"),
        (
            "animation",
            "a 1s linear(0,.2,.6,.9,1.1,1.1,1.1,1,1,.9,.9,.9,1) 2s 1 normal both",
        ),
    ] {
        assert!(written(&store, name, &list(item, ""), 1000).is_some());
        assert_eq!(written(&store, name, &list(item, ",'x' 'y'"), 1000), None);
    }
}

#[test]
fn each_longhand_has_an_initial_value() {
    let store = Store::new();
    for longhand in LONGHANDS {
        assert!(
            written(&store, longhand.name, longhand.initial, 1000).is_some(),
            "{}",
            longhand.name
        );
    }
}

/// The text of a style attribute, as `cssText` gives it.
#[test]
fn blocks_are_written_as_chrome_does() {
    let store = Store::new();
    for line in include_str!("chrome/blocks.txt").lines() {
        let (text, chrome) = line.split_once('\t').expect("a line has two parts");
        let units: Vec<u16> = text.encode_utf16().collect();
        let mut reader = BlockReader::new(false);
        let block = loop {
            if let Poll::Ready(block) = reader.step(&units[..], &store, &mut Work::new(1)) {
                break block;
            }
        };
        let ours = String::from_utf16_lossy(&block.css_text(&store));
        assert_eq!(ours, chrome, "{text}");
    }
}
