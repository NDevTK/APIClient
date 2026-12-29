//! Declarations from the standard input, a line each, `<property>: <value>`, and what `getComputedStyle` says of the property on an element
//! without a box that has it, in one whose colour is `rgb(1, 2, 3)` and whose size is 20 pixels; for a comparison with a browser's.

use renderer_base::Work;
use renderer_css::block::{Block, BlockReader};
use renderer_css::cascade::{Declared, Origin};
use renderer_css::compute::Environment;
use renderer_css::resolved::Resolved;
use renderer_css::styles::{Kind, On, Registry, Styles};
use renderer_js::store::Store;
use std::sync::Arc;
use std::task::Poll;

fn read(store: &Store, text: &str) -> Block {
    let units: Vec<u16> = text.encode_utf16().collect();
    match BlockReader::new(false).step(&units, store, &mut Work::new(u32::MAX)) {
        Poll::Ready(block) => block,
        Poll::Pending => unreachable!("it rests with work left"),
    }
}

fn main() {
    let store = Store::new();
    let registry = Arc::new(Registry::default());
    let mut styles = Styles::new(&store, Environment::default(), registry.clone());
    let around = read(&store, "color:rgb(1, 2, 3);font-size:20px");
    let on = |around, root| On {
        around,
        root,
        attribute: &|_| None,
        containers: &|| [None; 2],
        place: &|| (1, 1),
        kind: Kind::Plain,
        is_past: false,
        is_styled: None,
    };
    let around = [Declared::of_block(&around, Origin::Author, None)];
    let root = styles.make(&store, &on(None, None), &[]);
    let around = styles.make(&store, &on(Some(&root), Some(&root)), &around);
    for line in std::io::stdin().lines() {
        let line = line.expect("a line");
        let name = line
            .split(':')
            .next()
            .expect("there is a first part")
            .trim();
        let block = read(&store, &line);
        let all = [Declared::of_block(&block, Origin::Author, None)];
        let style = styles.make(&store, &on(Some(&around), Some(&root)), &all);
        let resolved = Resolved {
            store: &store,
            style: &style,
            registered: &registry,
            is_item: false,
            has_box: false,
            used: None,
            in_lines: false,
        };
        let text = String::from_utf16_lossy(&resolved.text(name));
        println!("{line}\t{text}");
    }
}
