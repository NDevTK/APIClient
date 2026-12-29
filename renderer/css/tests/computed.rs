//! What Chrome 159.0.8154.112 says that values come to, by `getComputedStyle` on elements without a box.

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

/// Each line a declaration, on an element in one with a colour and a size of its own, and what the property then is.
#[test]
fn values_come_to_those_of_chrome() {
    let store = Store::new();
    let registry = Arc::new(Registry::default());
    let mut styles = Styles::new(&store, Environment::default(), registry.clone());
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
    let around = read(&store, "color:rgb(1, 2, 3);font-size:20px");
    let around = [Declared::of_block(&around, Origin::Author, None)];
    let root = styles.make(&store, &on(None, None), &[]);
    let around = styles.make(&store, &on(Some(&root), Some(&root)), &around);
    let mut wrong = Vec::new();
    for line in include_str!("chrome/computed.txt").lines() {
        let (declared, chrome) = line.split_once('\t').expect("a line has two parts");
        let block = read(&store, declared);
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
        let name = declared.split(':').next().expect("there is a first part");
        let ours = String::from_utf16_lossy(&resolved.text(name.trim()));
        if ours != chrome {
            wrong.push(format!("{declared}\n  Chrome {chrome}\n  ours   {ours}"));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}
