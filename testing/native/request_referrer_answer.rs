//! request_referrer.rs as a process, for testing/referrer_native_rows.mjs: one question per tab-separated line,
//!   referrer <referrer> <policy> <client url> <current url>
//!   origin <serialized origin> <method> <mode> <url> <policy>
//! each answered with the header value, or `-` for none.

use std::io::{BufRead, Write};

use apiclient_zone::request_referrer::{ReferrerPolicy, request_origin_header, request_referrer};

fn policy(token: &str) -> ReferrerPolicy {
    ReferrerPolicy::named(token)
        .unwrap_or_else(|| panic!("request_referrer_answer: `{token}` is not a referrer policy"))
}

fn main() {
    let stdout = std::io::stdout();
    let mut out = stdout.lock();
    for line in std::io::stdin().lock().lines() {
        let line = line.expect("request_referrer_answer: stdin is UTF-8 lines");
        let f: Vec<&str> = line.split('\t').collect();
        let v = match f.as_slice() {
            ["referrer", r, p, client, current] => request_referrer(r, policy(p), client, current),
            ["origin", o, m, mode, url, p] => request_origin_header(o, m, mode, url, policy(p)),
            _ => panic!("request_referrer_answer: an unknown question"),
        };
        writeln!(out, "{}", v.as_deref().unwrap_or("-"))
            .expect("request_referrer_answer: stdout is writable");
    }
}
