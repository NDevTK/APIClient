//! What a sheet holds, by Chrome's CSSOM.

#[path = "common/outline.rs"]
mod outline;

use renderer_content::store::Store;

/// Behind `= ` a sheet, and below it a line for each rule that Chrome 159.0.8154.112 has of it, as `outline` writes them.
#[test]
fn as_chrome_has_them() {
    let store = Store::new();
    let mut wrong = 0;
    let all = format!("\n{}", include_str!("chrome/outlines.txt"));
    for case in all.split("\n= ").skip(1) {
        let (text, rules) = case.split_once('\n').unwrap_or((case, ""));
        for work in [u32::MAX, 1] {
            let sheet = outline::read(&store, text, work);
            let found = outline::outline(&store, &sheet).join("\n");
            if found != rules.trim_end() {
                wrong += 1;
                println!("{text}\n  here\n{found}\n  in Chrome\n{rules}");
                break;
            }
        }
    }
    assert_eq!(wrong, 0);
}
