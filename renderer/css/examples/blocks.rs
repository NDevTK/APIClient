//! blocks <file>: each line is a style attribute's text; prints it as `cssText` gives it.

use renderer_base::Work;
use renderer_css::block::BlockReader;
use renderer_js::store::Store;
use std::task::Poll;

fn main() {
    let file = std::env::args().nth(1).expect("a file");
    let lines = std::fs::read_to_string(file).expect("the file is there");
    let store = Store::new();
    let mut out = String::new();
    for line in lines.lines() {
        let units: Vec<u16> = line.encode_utf16().collect();
        let mut reader = BlockReader::new(false);
        let block = loop {
            if let Poll::Ready(block) = reader.step(&units[..], &store, &mut Work::new(7)) {
                break block;
            }
        };
        out += &String::from_utf16_lossy(&block.css_text(&store));
        out.push('\n');
    }
    print!("{out}");
}
