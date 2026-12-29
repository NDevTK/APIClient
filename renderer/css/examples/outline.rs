//! What sheets hold, a line for each rule; for a comparison with a browser's CSSOM: `outline <file>...`.

#[path = "../tests/common/outline.rs"]
mod outline;

use renderer_content::store::Store;

fn main() {
    let store = Store::new();
    for path in std::env::args().skip(1) {
        let text = std::fs::read_to_string(&path).expect("a sheet");
        let sheet = outline::read(&store, &text, 10_000);
        for line in outline::outline(&store, &sheet) {
            println!("{line}");
        }
    }
}
