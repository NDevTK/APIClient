//! media <file>: each line is a media query list, as JSON has a string; prints it as the CSSOM writes it, and whether a window of
//! 1280 by 720 pixels matches it.

use renderer_base::Work;
use renderer_css::media::{Machine, Media};
use renderer_css::parser::Text;
use renderer_css::token::Source;
use renderer_css::tokenizer::Tokens;
use renderer_js::store::Store;

fn main() {
    let file = std::env::args().nth(1).expect("a file");
    let lines = std::fs::read_to_string(file).expect("the file is there");
    let (store, mut out) = (Store::new(), String::new());
    let machine = Machine {
        viewport: [1280.0, 720.0],
        screen: [1280.0, 720.0],
        scale: 1.0,
        color: 8.0,
        words: Vec::new(),
    };
    for line in lines.lines() {
        let units: Vec<u16> = line.encode_utf16().collect();
        let mut tokens = Tokens::default();
        while !tokens.step(&units[..], &mut Work::new(1000)) {}
        let text = Text {
            source: Source { units: &units[..] },
            tokens: &tokens.list,
        };
        let media = Media::read(&store, text, 0..text.end());
        out += &format!("{}\t{}\n", media.text(), media.matches(&machine));
    }
    print!("{out}");
}
