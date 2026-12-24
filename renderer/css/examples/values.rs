//! values <file> [work of a step]: for each line `property<TAB>value`, the longhands it sets as the CSSOM writes them, or `-`.

use renderer_base::Work;
use renderer_css::declaration::DeclarationReader;
use renderer_css::parser::Text;
use renderer_css::properties::{LONGHANDS, Property};
use renderer_css::token::Source;
use renderer_css::tokenizer::Tokens;
use renderer_css::value::Values;
use renderer_css::value_text;
use renderer_js::store::Store;
use std::task::Poll;

fn main() {
    let file = std::env::args().nth(1).expect("a file");
    let lines = std::fs::read_to_string(file).expect("the file is there");
    let piece = std::env::args()
        .nth(2)
        .map_or(7, |p| p.parse().expect("a number"));
    let store = Store::new();
    let mut out = String::new();
    for line in lines.lines() {
        let (name, value) = line.split_once('\t').expect("a property and a value");
        let units: Vec<u16> = value.encode_utf16().collect();
        let mut tokens = Tokens::default();
        while !tokens.step(&units[..], &mut Work::new(piece)) {}
        let text = Text {
            source: Source { units: &units[..] },
            tokens: &tokens.list,
        };
        let property = Property::of(name).unwrap_or_else(|| panic!("{name} is no property"));
        let mut values = Values::default();
        let mut reader = DeclarationReader::new(property, text.trimmed(0..text.end()));
        let sets = loop {
            if let Poll::Ready(sets) =
                reader.step(text, &store, false, &mut values, &mut Work::new(piece))
            {
                break sets;
            }
        };
        let written = sets.map(|sets| {
            let write = |(longhand, value): &(u16, _)| {
                let text = value_text::write(&store, &values, values.get(*value));
                let text = String::from_utf16_lossy(&text);
                if property.shorthand().is_none() {
                    text
                } else {
                    format!("{}: {text}", LONGHANDS[usize::from(*longhand)].name)
                }
            };
            sets.iter().map(write).collect::<Vec<_>>().join("; ")
        });
        out += written.as_deref().unwrap_or("-");
        out.push('\n');
    }
    print!("{out}");
}
