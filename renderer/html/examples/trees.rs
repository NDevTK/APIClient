//! Judges the parser by files of html5lib's form: `trees <file.dat>...` names each case whose tree is another, with both trees.
//! `tests/chrome.mjs` writes such files with Chrome's trees.

#[path = "../tests/parser/harness.rs"]
mod harness;

use harness::{Trees, WHOLE, cases};
use renderer_js::store::Store;

fn main() {
    let store = Store::new();
    let mut trees = Trees::new(&store);
    let (mut count, mut wrong) = (0, 0);
    for path in std::env::args().skip(1) {
        let bytes = std::fs::read(&path).unwrap_or_else(|error| panic!("{path}: {error}"));
        let file = String::from_utf8(bytes).unwrap_or_else(|error| panic!("{path}: {error}"));
        for (i, case) in cases(&file).iter().enumerate() {
            for scripting in [false, true] {
                if !(if scripting { case.on } else { case.off }) {
                    continue;
                }
                count += 1;
                let tree = trees.tree(case, scripting, WHOLE);
                if tree != case.tree {
                    wrong += 1;
                    println!(
                        "{path} case {} scripting {scripting} context {:?}\n{:?}\nexpected\n{}\nbuilt\n{tree}\n",
                        i + 1,
                        case.context,
                        case.data,
                        case.tree
                    );
                }
            }
        }
    }
    println!("{wrong} of {count} trees are others");
    std::process::exit(i32::from(wrong != 0));
}
