//! A PoC as one HTML page the attacker hosts: the ordered list of its steps as a JSON block, which a person reads, edits or
//! hands to a tool, and one fixed script that plays it (poc_page.html). The list is poc_steps.rs's, so the page and the
//! sentences the panel shows are two renderings of one order. An act of the attacker's is run by the script under a button;
//! an act of the person's is a line that says what to do, with a button they press once it is done, since a page of
//! another origin sees none of it. The page runs no code on the target's origin and performs no act of the victim's.
//!
//! The block: `target`, the origin its messages are posted to; `host`, where the page has to stand (`origin`, or the
//! `address` whose own bytes are the payload); `look`, what tells that it worked; and `steps` (AttackPage::step).

use serde_json::{Value, json};

use crate::poc_steps::{self, Actor, Part};

/// The attacker's site the engine composes addresses and senders of where the person configured none
/// (qjs_set_attacker_site): RFC 2606's name, which no victim lists.
pub const ATTACKER_SITE: &str = "attacker.test";

/// The bytes a request's verifying run delivers in the attacker's place (solver/witness_verify.h's
/// WITNESS_VERIFY_MARKER).
pub const WITNESS_BYTES: &str = "apiclientverify";

/// What the page is generated from.
pub struct AttackPage<'a> {
    /// The acts and the attack, as `poc_steps::steps` reads them.
    pub acts: Option<&'a str>,
    pub attack: Option<&'a str>,
    /// The address of the page the steps are performed in, opened where the attack has no open step.
    pub page: &'a str,
    /// The origin of the page the steps are performed in, serialized: the target of its messages.
    pub origin: &'a str,
    /// The referrer policy the attacker's page is served under, for a payload in its address.
    pub policy: Option<&'a str>,
    /// Why nothing has fired, or None where the solver ran these steps and they worked.
    pub unfired: Option<String>,
    /// What the run rested on beside its steps.
    pub needs: Vec<String>,
    pub look: Look<'a>,
}

/// What tells that it worked.
pub enum Look<'a> {
    /// The payload posts this number to the window that opened its page, or to the one that frames it.
    Marker(&'a str),
    /// The target's page sends a request, said in words.
    Request(String),
    /// Nothing tells it.
    Unseen,
}

/// `s` as text of the document: no byte of it begins markup or a character reference.
fn html(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            c => out.push(c),
        }
    }
    out
}

/// `v` as the text of a script element's data block: no byte of it ends the element or begins a comment in it (HTML
/// §4.12.1.3 Restrictions for contents of script elements), and a mark a reader of the source would not see is spelled.
/// Every such character stands in a string of the JSON, where an escape is the same character.
fn block(v: &Value) -> String {
    let text = serde_json::to_string_pretty(v).expect("a Value serializes");
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '<'
            | '>'
            | '\u{7f}'..='\u{9f}'
            | '\u{200b}'..='\u{200f}'
            | '\u{2028}'..='\u{202e}'
            | '\u{2060}'..='\u{2069}'
            | '\u{feff}' => out.push_str(&format!("\\u{:04x}", u32::from(c))),
            c => out.push(c),
        }
    }
    out
}

/// A message's data as the block holds it, which the script's `decode` reads. It is structured data (HTML §2.7.1
/// Serializable objects), which JSON does not hold whole. A value outside JSON is an object whose key `$` names what it is:
/// `{"$":"undefined"}`; `{"$":"number","value":"NaN"}`, or `Infinity`, `-Infinity`, `-0`; `{"$":"bigint","value":"1"}`;
/// `{"$":"date","value":<milliseconds>}`; `{"$":"bytes","type":"Uint8Array","value":<base64>}`, of any view's name or
/// `ArrayBuffer`; and `{"$":"object","value":[[key, value],…]}` for an object that has a key `$` of its own.
/// Named residual. Not covered: the engine states a message as JSON (solver/message_compose.c refuses any other value), so
/// the last form alone is written, and the order of an object's keys, which `Value` sorts. Next diff builds: the engine's
/// statement of such a value in this form. Absence shows as: a page that checks a message for a Date stated as a refused
/// composition, or one that reads its first key answering otherwise here.
fn tagged(v: &Value) -> Value {
    match v {
        Value::Array(a) => a.iter().map(tagged).collect(),
        Value::Object(o) if o.contains_key("$") => {
            let of: Vec<Value> = o.iter().map(|(k, v)| json!([k, tagged(v)])).collect();
            json!({"$": "object", "value": of})
        }
        Value::Object(o) => o.iter().map(|(k, v)| (k.clone(), tagged(v))).collect(),
        v => v.clone(),
    }
}

fn text<'a>(step: &'a Value, name: &str) -> Option<&'a str> {
    step.get(name).and_then(Value::as_str)
}

fn of(part: &Part) -> &Value {
    match part {
        Part::Attack(s) | Part::Act(s) => s,
    }
}

impl AttackPage<'_> {
    /// Where its messages go: the origin of the target's document, or any where that serializes to `null`, which names
    /// none.
    fn message_target(&self) -> &str {
        if self.origin.contains("://") {
            self.origin
        } else {
            "*"
        }
    }

    /// `part` as a step of the block: `by` (`attacker`, `person`, `server`, or `already` for what the browser holds
    /// before) and `says`, its sentence. An attacker's holds
    /// `open`, an address, with the window's `name` or `in`, `frame`, where it opens in this page's frame, or `post`, the
    /// message, with the path to the frame that takes it (`windows`) and that frame's origin (`to`) where the page opened
    /// does not; a server's its answer. It is for a target opened at `address`, in a frame where one of its messages reaches it
    /// only framed. What this page or its server does is said as the end of a sentence about them; an act of the
    /// person's is the panel's own sentence.
    fn step(&self, part: &Part, address: &str, framed: bool) -> Value {
        let mut out = serde_json::Map::new();
        let mut put = |name: &str, v: Value| {
            out.insert(name.to_owned(), v);
        };
        let (by, says) = match (part, text(of(part), "step"), text(of(part), "kind")) {
            (Part::Attack(s), Some("serve"), _) => {
                for name in ["method", "url", "body"] {
                    put(name, s.get(name).cloned().unwrap_or_default());
                }
                put("status", 200.into());
                // A request of the target's page reads the answer only past Fetch's CORS check.
                put("headers", json!({"Access-Control-Allow-Origin": "*"}));
                let at = text(s, "url").unwrap_or_default();
                ("server", format!("has to give this answer at {at}:"))
            }
            (Part::Attack(s), Some("open"), _) => {
                put("open", address.into());
                let place = if let Some(name) = text(s, "name") {
                    put("name", name.into());
                    format!(" in a window named {name}")
                } else if framed {
                    put("in", "frame".into());
                    " in the frame below".to_owned()
                } else {
                    " in a new window".to_owned()
                };
                ("attacker", format!("opens {address}{place}."))
            }
            (Part::Act(_), _, Some("open")) => {
                put("open", address.into());
                (
                    "attacker",
                    format!("opens {address} again in a new window."),
                )
            }
            (Part::Attack(s), Some("post"), _) | (Part::Act(s), _, Some("message")) => {
                let data = s.get("data").unwrap_or(&Value::Null);
                put("post", tagged(data));
                // A frame of the page opened receives it: its origin is not the page's, and no record names it.
                let path = s.get("windows").filter(|w| w.is_array());
                if let Some(path) = path {
                    put("windows", path.clone());
                    put("to", "*".into());
                }
                let to = path.map_or("it", |_| "a frame of it");
                let data = poc_steps::text(data);
                ("attacker", format!("posts {data} to {to}."))
            }
            _ => {
                let said = poc_steps::step_of(part);
                let by = match said.actor {
                    Actor::Person => "person",
                    Actor::Attacker => "attacker",
                    Actor::State => "already",
                };
                (by, format!("{}.", said.text))
            }
        };
        put("by", by.into());
        put("says", says.into());
        out.into()
    }

    /// The page, or None where a text does not parse as the grammar states it.
    pub fn page(&self) -> Option<String> {
        let mut parts = poc_steps::parts(self.acts, self.attack)?;
        let opens = |p: &Part| match p {
            Part::Attack(s) => text(s, "step") == Some("open"),
            Part::Act(_) => false,
        };
        if !parts.iter().any(opens) {
            // A path no fire verified states its acts alone: they are performed in its page.
            let step = json!({"step": "open", "address": self.page});
            parts.insert(0, Part::Attack(step));
        }
        let open = of(parts.iter().find(|p| opens(p)).expect("a page is opened"));
        let address = text(open, "address").unwrap_or(self.page);
        let framed = parts.iter().any(|p| text(of(p), "route") == Some("frame"));
        // An origin of the attacker's own site, bare, is one the engine chose for a page that names none.
        let sender = parts.iter().find_map(|p| {
            text(of(p), "origin").filter(|o| o.strip_prefix("https://") != Some(ATTACKER_SITE))
        });
        let referrer = text(open, "referrer");
        let mut top = Vec::new();
        match &self.unfired {
            Some(why) => top.push(format!("Nothing has fired: {why}.")),
            None => top.push(format!(
                "The solver ran these steps in its browser and {}.",
                match self.look {
                    Look::Request(_) => "the page made the request",
                    _ => "they worked there",
                }
            )),
        }
        if !self.needs.is_empty() {
            top.push(format!("Works if {}.", self.needs.join(", and ")));
        }
        let mut block_of = json!({
            "target": self.message_target(),
            "steps": parts.iter().map(|p| self.step(p, address, framed)).collect::<Vec<_>>(),
        });
        let mut place = String::new();
        if let Some(r) = referrer {
            block_of["host"] = json!({"address": r});
            place = format!(
                "Host this page on the origin of {r}. Its own address is what the target reads."
            );
        } else if let Some(o) = sender {
            block_of["host"] = json!({"origin": o});
            place = format!("Host this page on {o}. The target reads who sent the message.");
        }
        let look = match &self.look {
            Look::Marker(m) => {
                block_of["look"] = json!({"marker": m});
                "When it works, the proof tells this page and a line appears here."
            }
            Look::Request(said) => said,
            Look::Unseen => "Nothing tells this page when it works.",
        };
        let paragraphs = |lines: &[String]| -> String {
            lines
                .iter()
                .map(|l| format!("<p class=\"note\">{}</p>\n", html(l)))
                .collect()
        };
        if !place.is_empty() {
            place = format!("<p class=\"note\" id=\"place\">{}</p>\n", html(&place));
        }
        // A run that states no referrer had none, which the page's own navigation repeats only under this policy.
        let policy = match (self.policy, referrer) {
            (Some(p), _) => p,
            (None, Some(_)) => "unsafe-url",
            (None, None) => "no-referrer",
        };
        let policy = format!("<meta name=\"referrer\" content=\"{}\">\n", html(policy));
        Some(format!(
            "<!doctype html>\n<meta charset=\"utf-8\">\n{policy}<title>Steps for {origin}</title>\n<h1>Steps for \
             {origin}</h1>\n{}{place}<ol id=\"list\"></ol>\n<p id=\"look\">{}</p>\n<iframe id=\"frame\" hidden></iframe>\n\
             <script type=\"application/json\" id=\"poc\">\n{}\n</script>\n{PLAYER}",
            paragraphs(&top),
            html(look),
            block(&block_of),
            origin = html(self.origin),
        ))
    }
}

/// The style and the script every such page ends with.
const PLAYER: &str = include_str!("poc_page.html");

#[cfg(test)]
mod tests {
    use super::*;

    fn proof<'a>(acts: Option<&'a str>, attack: Option<&'a str>) -> AttackPage<'a> {
        AttackPage {
            acts,
            attack,
            page: "https://v.test/p",
            origin: "https://v.test",
            policy: None,
            unfired: None,
            needs: vec![],
            look: Look::Marker("123456789012345"),
        }
    }

    /// The JSON block of `page`, which ends where HTML §13.2.5.15 script data end tag open state ends it.
    fn steps(page: &str) -> Value {
        let (_, rest) = page.split_once("id=\"poc\">").unwrap();
        let (json, after) = rest.split_once("</script").unwrap();
        assert!(
            after.ends_with(PLAYER),
            "the fixed player is the last of it"
        );
        serde_json::from_str(json).unwrap()
    }

    /// The block's steps stand in the sentences' order and say them: a post after the act its `after` counts.
    #[test]
    fn one_order_for_the_sentences_and_the_steps() {
        let acts = r##"[{"kind":"click","target":"#go","type":"click"}]"##;
        let attack = r#"[{"step":"serve","method":"GET","url":"https://attacker.test/x","body":"b"},
            {"step":"open","address":"https://v.test/p?a=1&b=2","name":"n"},
            {"step":"post","route":"opener","origin":"https://attacker.test","originOwned":"attacker-site",
             "data":{"k":[1,null,"x"],"__proto__":2,"in":{"$":"y"}},"after":1}]"#;
        let page = proof(Some(acts), Some(attack)).page().unwrap();
        let poc = steps(&page);
        let said = poc_steps::steps(Some(acts), Some(attack)).unwrap();
        let held = poc["steps"].as_array().unwrap();
        assert_eq!(held.len(), said.len());
        assert_eq!(held[2]["says"], format!("{}.", said[2].text));
        assert_eq!(
            held[3]["says"],
            r#"posts {"__proto__":2,"in":{"$":"y"},"k":[1,null,"x"]} to it."#
        );
        let by: Vec<&str> = held.iter().map(|s| s["by"].as_str().unwrap()).collect();
        assert_eq!(by, ["server", "attacker", "person", "attacker"]);
        assert_eq!(held[1]["open"], "https://v.test/p?a=1&b=2");
        assert_eq!(held[1]["name"], "n");
        assert_eq!(
            held[3]["post"],
            json!({"k": [1, null, "x"], "__proto__": 2, "in": {"$": "object", "value": [["$", "y"]]}})
        );
        assert_eq!(poc["target"], "https://v.test");
        assert_eq!(poc["look"]["marker"], "123456789012345");
        assert!(poc.get("host").is_none() && !page.contains("Host this page"));
    }

    /// Bytes of the page's are data in every place they stand.
    #[test]
    fn page_text_closes_nothing() {
        let evil = "</script><script>alert(1)</script>--><!--\"'`\\\u{2028}\u{202e}\n*/${x}]]>&lt;<img src=x onerror=alert(1)>";
        let attack = json!([
            {"step": "serve", "method": evil, "url": evil, "body": evil},
            {"step": "open", "address": evil, "name": evil, "referrer": evil},
            {"step": "post", "route": evil, "origin": evil, "originOwned": evil, "data": {evil: [evil]}, "after": 0},
        ])
        .to_string();
        let acts =
            json!([{"kind": "click", "target": evil, "type": evil}, {"kind": evil}]).to_string();
        let mut p = proof(Some(&acts), Some(&attack));
        p.origin = evil;
        p.page = evil;
        p.policy = Some(evil);
        p.unfired = Some(evil.to_owned());
        p.needs = vec![evil.to_owned()];
        p.look = Look::Request(evil.to_owned());
        let page = p.page().unwrap();
        assert_eq!(steps(&page)["steps"][1]["open"], evil);
        let body = page.strip_suffix(PLAYER).unwrap();
        assert_eq!(body.matches("<script").count(), 1);
        assert_eq!(body.matches("</script").count(), 1);
        assert!(!body.contains("<img") && !body.contains("<!--") && !body.contains("-->"));
        let shown = body.split_once("id=\"poc\">").unwrap().1;
        assert!(!shown.contains('\u{202e}') && !shown.contains('\u{2028}'));
    }

    /// What nothing proved says so first and opens the page its acts are performed in; what a proof rests on is said next;
    /// and a payload in the attacker's own address, a sender the page checks and a target reached framed are arranged.
    #[test]
    fn what_the_attacker_must_arrange() {
        let mut p = proof(
            Some(
                r#"[{"kind":"message","route":"frame","target":"window","type":"message","origin":"https://v.test.a.example","data":"d"}]"#,
            ),
            None,
        );
        p.unfired = Some("no run did".to_owned());
        p.needs = vec!["you are signed in".to_owned(), "x is stored".to_owned()];
        let page = p.page().unwrap();
        let first = page.split_once("</h1>\n").unwrap().1;
        assert!(first.starts_with(
            "<p class=\"note\">Nothing has fired: no run did.</p>\n<p class=\"note\">Works if you are signed in, and x is \
             stored.</p>\n<p class=\"note\" id=\"place\">Host this page on https://v.test.a.example."
        ));
        let poc = steps(&page);
        assert_eq!(poc["host"]["origin"], "https://v.test.a.example");
        assert_eq!(poc["steps"][0]["open"], "https://v.test/p");
        assert_eq!(poc["steps"][0]["in"], "frame");
        assert_eq!(poc["steps"][1]["post"], "d");
        let named = r#"[{"step":"open","address":"https://v.test/p","referrer":"https://attacker.test/?x"}]"#;
        let again =
            r#"[{"kind":"open","target":"address","type":"open","activation":"attacker-page"}]"#;
        let mut p = proof(Some(again), Some(named));
        p.policy = Some("unsafe-url");
        let page = p.page().unwrap();
        let poc = steps(&page);
        assert!(page.contains("<meta name=\"referrer\" content=\"unsafe-url\">"));
        assert_eq!(poc["host"]["address"], "https://attacker.test/?x");
        assert_eq!(
            poc["steps"][1]["says"],
            "opens https://v.test/p again in a new window."
        );
        let held = r#"[{"step":"state","source":"document.cookie","value":"a=1","by":["plain-http"]},
            {"step":"open","address":"https://v.test/p"}]"#;
        let page = proof(None, Some(held)).page().unwrap();
        let poc = steps(&page);
        assert_eq!(poc["steps"][0]["by"], "already");
        let says = poc["steps"][0]["says"].as_str().unwrap();
        assert!(
            says.starts_with("document.cookie must already hold a=1 ("),
            "{says}"
        );
        assert!(page.contains("<meta name=\"referrer\" content=\"no-referrer\">"));
        assert_eq!(proof(Some("not json"), None).page(), None);
    }
}
