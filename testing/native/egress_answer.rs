//! The egress decision as a process, for testing/egress_native.mjs: one zone built from the statements on stdin,
//! answering each question in safe-fetch.js's vocabulary. Tab-separated lines; a malformed one is refused:
//!   attacker-site <site> | row <origin> <name> <v,v,...> | stated | permit <origin> <signal> <value> <allow|withdraw>
//!   widen <origin> | unwiden <origin> | cross <target origin> <marks> <reach>,<driven>,<pinned>
//!   decide url= destination= provenance= doc=<reach>,<driven>,<pinned> pinned= actor= driven= address= body=
//!          method= credentialed=<yes|no> headers=<absent|class,class,...>
//! A question answers `vector <signal>=<value>...`, then `admitted default <arm> <why>`, `admitted widened
//! <origin>` or `refused <signal>=<value>`.

use std::io::{BufRead, Write};

use apiclient_zone::egress_policy::{
    ALL_SIGNALS, Actor, Admission, Body, Bytes, Decision, DocRecord, Driven, Facts, Pinned, Reach,
    Zone, signal_name, signal_value_name,
};

fn word<T: Copy>(words: &[(&str, T)], w: &str) -> T {
    words
        .iter()
        .find(|(k, _)| *k == w)
        .map(|&(_, v)| v)
        .unwrap_or_else(|| panic!("egress_answer: `{w}` is outside its vocabulary"))
}

const REACH: [(&str, Reach); 3] = [
    ("observed", Reach::Observed),
    ("derived", Reach::Derived),
    ("forced", Reach::Forced),
];
const PINNED: [(&str, Pinned); 3] = [
    ("pinned", Pinned::Pinned),
    ("unpinned", Pinned::Unpinned),
    ("unstated", Pinned::Unstated),
];
const ACTOR: [(&str, Actor); 2] = [("page", Actor::Page), ("tool", Actor::Tool)];
const DRIVEN: [(&str, Driven); 3] = [
    ("driven", Driven::Driven),
    ("undriven", Driven::Undriven),
    ("unstated", Driven::Unstated),
];
const BYTES: [(&str, Bytes); 4] = [
    ("concrete", Bytes::Concrete),
    ("example", Bytes::Example),
    ("unknown", Bytes::Unknown),
    ("unstated", Bytes::Unstated),
];
const BODY: [(&str, Body); 4] = [
    ("none", Body::None),
    ("concrete", Body::Concrete),
    ("example", Body::Example),
    ("unknown", Body::Unknown),
];
const MARK: [(&str, bool); 4] = [
    ("driven", true),
    ("undriven", false),
    ("pinned", true),
    ("unpinned", false),
];

fn doc_of(s: &str) -> DocRecord {
    let f: Vec<&str> = s.split(',').collect();
    assert!(
        f.len() == 3,
        "egress_answer: a document record is <reach>,<driven>,<pinned>"
    );
    assert!(
        matches!(f[1], "driven" | "undriven") && matches!(f[2], "pinned" | "unpinned"),
        "egress_answer: a document record's marks are driven|undriven and pinned|unpinned"
    );
    DocRecord {
        reach: word(&REACH, f[0]),
        driven: word(&MARK, f[1]),
        pinned: word(&MARK, f[2]),
    }
}

/// A decision, or `unparsed <error>` for an address the zone's URL parser refuses.
fn answer(out: &mut impl Write, decided: &Result<Decision, url::ParseError>) {
    let d = match decided {
        Ok(d) => d,
        Err(e) => {
            writeln!(out, "unparsed\t{e}").expect("egress_answer: stdout is writable");
            return;
        }
    };
    let mut s = String::from("vector");
    for sig in ALL_SIGNALS {
        s.push_str(&format!(
            "\t{}={}",
            signal_name(sig),
            signal_value_name(sig, d.vector[sig as usize])
        ));
    }
    match &d.admitted {
        Admission::Default(arm, why) => s.push_str(&format!("\nadmitted\tdefault\t{arm}\t{why}\n")),
        Admission::Widened(origin) => s.push_str(&format!("\nadmitted\twidened\t{origin}\n")),
        Admission::Refused(sig) => s.push_str(&format!(
            "\nrefused\t{}={}\n",
            signal_name(*sig),
            signal_value_name(*sig, d.vector[*sig as usize])
        )),
    }
    out.write_all(s.as_bytes())
        .expect("egress_answer: stdout is writable");
}

fn decide(zone: &Zone, rest: &str, out: &mut impl Write) {
    let mut fields = std::collections::HashMap::new();
    for field in rest.split('\t') {
        let (k, v) = field
            .split_once('=')
            .expect("egress_answer: a decide field is name=value");
        assert!(
            fields.insert(k, v).is_none(),
            "egress_answer: a decide field is stated twice"
        );
    }
    assert!(
        fields.len() == 12,
        "egress_answer: a decide line states every one of its twelve facts"
    );
    let get = |k: &str| {
        *fields
            .get(k)
            .unwrap_or_else(|| panic!("egress_answer: a decide line states no `{k}`"))
    };
    let headers = get("headers");
    let classes: Option<Vec<Bytes>> = match headers {
        "absent" => None,
        "" => Some(Vec::new()),
        list => Some(list.split(',').map(|c| word(&BYTES, c)).collect()),
    };
    let f = Facts {
        url: get("url"),
        destination: get("destination"),
        provenance: word(&REACH, get("provenance")),
        doc: doc_of(get("doc")),
        pinned: word(&PINNED, get("pinned")),
        actor: word(&ACTOR, get("actor")),
        driven: word(&DRIVEN, get("driven")),
        address: word(&BYTES, get("address")),
        body: word(&BODY, get("body")),
        method: get("method"),
        credentialed: get("credentialed") == "yes",
        headers: classes.as_deref(),
    };
    answer(out, &zone.decide(&f));
}

fn main() {
    let mut zone = Zone::new();
    let stdout = std::io::stdout();
    let mut out = stdout.lock();
    for line in std::io::stdin().lock().lines() {
        let line = line.expect("egress_answer: stdin is UTF-8 lines");
        let (verb, rest) = line.split_once('\t').unwrap_or((line.as_str(), ""));
        match verb {
            "attacker-site" => zone.set_attacker_site(Some(rest)),
            "stated" => zone.stated(),
            "row" => {
                let f: Vec<&str> = rest.splitn(3, '\t').collect();
                assert!(
                    f.len() == 3,
                    "egress_answer: a row is <origin> <name> <values>"
                );
                let values: Vec<&str> = if f[2].is_empty() {
                    Vec::new()
                } else {
                    f[2].split(',').collect()
                };
                zone.state_row(f[0], f[1], &values);
            }
            "permit" => {
                let f: Vec<&str> = rest.split('\t').collect();
                assert!(
                    f.len() == 4,
                    "egress_answer: a permit is <origin> <signal> <value> <allow>"
                );
                zone.permit(f[0], f[1], f[2], f[3] == "allow");
            }
            "widen" => zone.widen(rest),
            "unwiden" => {
                zone.unwiden(rest);
            }
            "decide" => decide(&zone, rest, &mut out),
            "cross" => {
                let f: Vec<&str> = rest.split('\t').collect();
                assert!(
                    f.len() == 3,
                    "egress_answer: a cross is <target origin> <marks> <doc>"
                );
                answer(
                    &mut out,
                    &zone.decide_cross_document(f[0], f[1], doc_of(f[2])),
                );
            }
            _ => panic!("egress_answer: an unknown statement `{verb}`"),
        }
    }
}
