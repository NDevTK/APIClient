//! What goes into the text of a program so that a call runs there: what ends or joins the place it stands in.
//!
//! The page's own text says which of them are any good: with one in its place the whole is still a program, and with two words there that no
//! program has side by side it is none, so the place is no string, comment or pattern. Whether the call runs is no fact of the text, as in
//! markup: every proposal is fired by running the page.

use renderer_base::Text;
use renderer_compile::compiler;
use renderer_content::source::Entry;
use renderer_js::store::Store;
use std::sync::Arc;

/// What stands before the call and behind it, the likeliest first: those that leave the text behind them as it was, and then those that make
/// a comment of its line.
const AROUND: [[&str; 2]; 20] = [
    ["", ""],
    ["'-", "-'"],
    ["\"-", "-\""],
    ["${", "}"],
    // Behind a name or a number, before one, and between two.
    ["0-", ""],
    ["", "-0"],
    ["0-", "-0"],
    // Behind an operand or a statement.
    ["-", ""],
    [";", ";"],
    // Where a name is bound, and where a member is named.
    ["a=", ",b"],
    ["[", "]"],
    ["/-", "-/"],
    ["*/", "/*"],
    ["\n", "\n"],
    ["", "//"],
    [";", "//"],
    ["';", "//"],
    ["\";", "//"],
    ["`;", "//"],
    ["\n", "//"],
];

/// The places in [`AROUND`] that fit where the units `at` to `end` of the text stand.
pub fn places(store: &Store, text: &Text, entry: &Entry, [at, end]: [u32; 2]) -> Vec<usize> {
    let units: Vec<u16> = text.units().collect();
    let [before, behind] = [&units[..at as usize], &units[end as usize..]];
    let reads = |of: String| {
        let whole: Vec<u16> = before
            .iter()
            .copied()
            .chain(of.encode_utf16())
            .chain(behind.iter().copied())
            .collect();
        let entry = match entry {
            // Its parameters end where they did: only a text behind them is another.
            Entry::Function {
                parameters_end,
                site,
            } if at < *parameters_end => Entry::Function {
                parameters_end: parameters_end + of.encode_utf16().count() as u32 - (end - at),
                site: *site,
            },
            entry => entry.clone(),
        };
        compiler::is_program(store, Arc::new(Text::from_units(&whole)), entry)
    };
    let fits = |[from, to]: &[&str; 2]| {
        reads(format!("{from}alert(0){to}")) && !reads(format!("{from}alert 0{to}"))
    };
    (0..AROUND.len()).filter(|of| fits(&AROUND[*of])).collect()
}

/// The text of one of them around the program.
pub fn text(place: usize, program: &str) -> String {
    let [from, to] = AROUND[place];
    format!("{from}{program}{to}")
}
