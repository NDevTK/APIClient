//! The row driver for testing/url_rows.mjs over the zone's URL parser (rust-url), in the protocol
//! the engine's `--url-rows` (engine/host/test_forced.c) answers: a line is `<input hex>\t<base hex or ->`, and the answer is
//! `failure`, or `<href hex>\t<search hex>\t<hash hex>`, search and hash as URL §6.1's getters return them.

use std::io::{BufRead, Write};

use url::Url;

fn unhex(s: &str) -> String {
    let bytes: Vec<u8> = (0..s.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&s[i..i + 2], 16).expect("zone_url_rows: a field is hex"))
        .collect();
    String::from_utf8(bytes).expect("zone_url_rows: a row's text is UTF-8")
}

fn hex(s: &str) -> String {
    s.bytes().map(|b| format!("{b:02x}")).collect()
}

/// URL §6.1 URL class, the search and hash getters: "" when the component is null or empty, else the component
/// after its delimiter.
fn getter(delim: char, c: Option<&str>) -> String {
    c.filter(|c| !c.is_empty())
        .map_or_else(String::new, |c| format!("{delim}{c}"))
}

fn main() {
    let stdout = std::io::stdout();
    let mut out = stdout.lock();
    for line in std::io::stdin().lock().lines() {
        let line = line.expect("zone_url_rows: stdin is lines");
        let (input, base) = line
            .split_once('\t')
            .expect("zone_url_rows: a row is <input>\\t<base>");
        let input = unhex(input);
        // URL §4.4 URL parsing: the basic URL parser with a base, which rust-url spells as a join onto the base.
        let parsed = match base {
            "-" => Url::parse(&input),
            b => Url::parse(&unhex(b)).and_then(|base| base.join(&input)),
        };
        let answer = match parsed {
            Err(_) => String::from("failure"),
            Ok(u) => format!(
                "{}\t{}\t{}",
                hex(u.as_str()),
                hex(&getter('?', u.query())),
                hex(&getter('#', u.fragment()))
            ),
        };
        writeln!(out, "{answer}").expect("zone_url_rows: stdout is writable");
    }
}
