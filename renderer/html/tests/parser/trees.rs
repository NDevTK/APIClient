//! html5lib's tree construction cases, each parsed whole, a unit at a time, with a rest after every state of the tokenizer,
//! from a text that script made, and through forks whose other side reads something else.

use crate::harness::{Trees, WHOLE, Way, cases};
use renderer_js::store::Store;

/// The cases whose tree is another here, each with why.
const OTHER: [(&str, usize, &str); 9] = [
    // HTML §13.2.6.4.7 has processing instructions since these files were written, and Chrome 159 makes them.
    ("html5test-com.dat", 12, "a processing instruction"),
    ("tests1.dat", 40, "a processing instruction that never ends"),
    ("tests1.dat", 44, "a processing instruction"),
    ("tests1.dat", 47, "a processing instruction"),
    // Chrome 159 inserts the input element, where the standard's rule for a select as context ignores the token.
    ("tests_innerHTML_1.dat", 76, "an input in a select"),
    // The select element, not the parser, puts a copy of the chosen option into selectedcontent, once an option is popped.
    ("webkit02.dat", 45, "selectedcontent"),
    ("webkit02.dat", 46, "selectedcontent"),
    ("webkit02.dat", 47, "selectedcontent"),
    ("webkit02.dat", 48, "selectedcontent"),
];

fn judge(way: Way, every: usize) {
    let directory = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../testing/tree_construction/html5lib"
    );
    let store = Store::new();
    let mut trees = Trees::new(&store);
    let mut files: Vec<_> = std::fs::read_dir(directory)
        .expect("the files of html5lib")
        .map(|entry| entry.expect("a file").path())
        .filter(|path| path.extension().is_some_and(|e| e == "dat"))
        .collect();
    files.sort();
    let (mut count, mut others) = (0, Vec::new());
    for path in &files {
        let file = String::from_utf8(std::fs::read(path).expect("a file")).expect("UTF-8");
        let name = path.file_name().expect("a name").to_string_lossy();
        for (i, case) in cases(&file).iter().enumerate() {
            for scripting in [false, true] {
                if !(if scripting { case.on } else { case.off }) {
                    continue;
                }
                count += 1;
                if count % every != 0 {
                    continue;
                }
                let tree = trees.tree(case, scripting, way);
                let known = OTHER.iter().any(|o| o.0 == name && o.1 == i + 1);
                if (tree != case.tree) != known {
                    others.push(format!(
                        "{name} case {} scripting {scripting}: {:?}\nexpected\n{}\nbuilt\n{tree}",
                        i + 1,
                        case.data,
                        case.tree
                    ));
                }
            }
        }
    }
    assert!(count > 3000, "{count} cases in {directory}");
    assert!(
        others.is_empty(),
        "{} of {count}\n{}",
        others.len(),
        others.join("\n\n")
    );
}

#[test]
fn whole_documents() {
    judge(WHOLE, 1);
}

#[test]
fn with_a_rest_after_every_state() {
    judge(
        Way {
            quantum: 1,
            ..WHOLE
        },
        1,
    );
}

#[test]
fn a_unit_at_a_time() {
    judge(Way { chunk: 1, ..WHOLE }, 1);
}

#[test]
fn from_a_text_of_script() {
    judge(
        Way {
            made: true,
            ..WHOLE
        },
        1,
    );
}

#[test]
fn through_forks_that_read_something_else() {
    let way = Way {
        quantum: 3,
        chunk: 7,
        made: true,
        forks: true,
    };
    judge(way, 7);
}
