//! What a rule says of itself, by Chrome's CSSOM: `rules.mjs` asked it.

use renderer_base::Work;
use renderer_content::store::Store;
use renderer_css::rule_text::{Written, kids};
use renderer_css::sheet::Reader;
use std::task::Poll;

/// A text as JSON writes it, of what stands in the cases.
fn json(units: &[u16]) -> String {
    let text = String::from_utf16_lossy(units);
    let text = text.replace('\\', "\\\\").replace('"', "\\\"");
    format!("\"{}\"", text.replace('\n', "\\n"))
}

fn texts(store: &Store, units: &[u16]) -> Vec<Vec<u16>> {
    let mut reader = Reader::new(false);
    let Poll::Ready(sheet) = reader.step(units, store, &mut Work::new(u32::MAX)) else {
        unreachable!("it rests with work left");
    };
    let written = Written {
        store,
        sheet: &sheet,
        units,
        quirks: false,
    };
    kids(&sheet, None).map(|at| written.rule(at)).collect()
}

#[test]
fn rules_are_written_as_in_chrome() {
    let store = Store::new();
    let mut wrong = Vec::new();
    let all = include_str!("chrome/rules.txt");
    for case in all.split("\n= ").skip(1) {
        let (sheet, lines) = case.split_once('\n').unwrap_or((case, ""));
        let units: Vec<u16> = sheet.encode_utf16().collect();
        let ours = texts(&store, &units);
        let found: Vec<String> = ours.iter().map(|text| json(text)).collect();
        let theirs: Vec<&str> = lines.lines().collect();
        if found != theirs {
            wrong.push(format!("{sheet}\n  {}\nnot\n  {lines}", found.join("\n  ")));
            continue;
        }
        // What is written says the same once it is read, but for a name that Chrome 159 writes as a word that is none.
        for text in ours.into_iter().filter(|_| !sheet.contains("'none'")) {
            let again = texts(&store, &text);
            if again.len() != 1 || again[0] != text {
                let again: Vec<String> = again.iter().map(|text| json(text)).collect();
                wrong.push(format!("{}\n  read again {again:?}", json(&text)));
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}
