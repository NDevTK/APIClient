//! A PoC as one HTML page the attacker hosts: the ordered list of its steps as a JSON block, which a person reads, edits or
//! hands to a tool, and one fixed script that plays it (poc_page.html). An act of the attacker's is run by the script under a button;
//! an act of the person's is a line that says what to do (poc_steps.rs), with a button they press once it is done, since a page of
//! another origin sees none of it. The page runs no code on the target's origin and performs no act of the victim's.
//!
//! The block: `target`, the origin its messages are posted to; `host`, where the page has to stand (`origin`, or the
//! `address` whose own bytes are the payload); and `steps` (`AttackPage::step`).

use apiclient_net_stack::base::base64::base64_encode;
use apiclient_net_stack::base::json::json_writer::write_pretty;
use apiclient_net_stack::base::values::{DictValue, Value};
use apiclient_view::attack::{Data, Place, Step};

use crate::poc_steps::{self, literal};

/// What the page is generated from.
pub struct AttackPage<'a> {
    pub attack: &'a [Step],
    /// The origin of the page that is attacked, serialized: the target of its messages.
    pub origin: &'a str,
    /// What no run asked the server of the address the steps open.
    pub not_asked: Option<String>,
    pub look: Look,
}

/// What tells that it worked.
pub enum Look {
    /// The target's page sends a request, said in words.
    Request(String),
    /// The payload shows an alert on the target's page, which nothing tells this one.
    Alert,
    /// The same where a sandbox lets none be shown.
    Console,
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
    let text = write_pretty(v);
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

/// A message's data as the block holds it, which the script's `decode` reads. JSON does not hold all of it: a value outside JSON is an
/// object whose key `$` names what it is, with its `value`, and an object that has a key `$` of its own is one of those.
pub fn tagged(data: &Data) -> Value {
    let named = |name: &str, value: Value| Value::from([("$", name.into()), ("value", value)]);
    match data {
        Data::Undefined => Value::from([("$", "undefined".into())]),
        Data::Null => Value::None,
        Data::Bool(is) => (*is).into(),
        Data::Number(number) => match number.get() {
            n if n.is_finite() && !(n == 0.0 && n.is_sign_negative()) => Value::Double(n),
            _ => named("number", literal(data).into()),
        },
        Data::BigInt(digits) => named("bigint", digits.into()),
        Data::Date(at) => named("date", tagged(&Data::Number(*at))),
        Data::Text(text) => text.into(),
        Data::Bytes(kind, bytes) => Value::from([
            ("$", "bytes".into()),
            ("type", kind.into()),
            ("value", base64_encode(bytes).into()),
        ]),
        Data::List(all) => Value::List(all.iter().map(tagged).collect()),
        // A page may read the keys in their order, which a DictValue does not keep.
        Data::Object(all) => {
            let all = all.iter();
            let all = all.map(|(key, of)| Value::List(vec![key.into(), tagged(of)]));
            named("object", Value::List(all.collect()))
        }
    }
}

impl AttackPage<'_> {
    /// Where its messages go: the origin of the target's document, or any where that serializes to `null`, which names none.
    fn message_target(&self) -> &str {
        match self.origin.contains("://") {
            true => self.origin,
            false => "*",
        }
    }

    /// The page, with a step of the block for each of the attack: `by` (`attacker`, `person` or `server`) and `says`, the end of a
    /// sentence about them. An attacker's holds `open`, an address, with the window's `name` or `in`, `frame` or `same`, or `post`, the
    /// message, with the path to the frame that takes it (`windows`) and that frame's origin (`to`); a server's its answer.
    pub fn page(&self) -> String {
        let mut opened: Vec<&str> = Vec::new();
        let said = poc_steps::said(self.attack);
        let steps = self.attack.iter().zip(said).map(|(step, said)| match step {
            Step::Serve {
                method,
                address,
                body,
            } => Value::from([
                ("by", "server".into()),
                (
                    "says",
                    format!("has to give this answer at {address}:").into(),
                ),
                ("method", method.into()),
                ("url", address.into()),
                ("status", Value::Int(200)),
                // A request of the target's page reads the answer only past Fetch's CORS check.
                (
                    "headers",
                    Value::from([("Access-Control-Allow-Origin", "*".into())]),
                ),
                ("body", body.into()),
            ]),
            Step::Open { address, place, .. } => {
                let again = if opened.contains(&address.as_str()) {
                    " again"
                } else {
                    ""
                };
                opened.push(address);
                let mut step = DictValue::new();
                step.set("by", "attacker".into());
                step.set("open", address.into());
                let says = match place {
                    Place::Window(None) => format!("opens {address}{again} in a new window."),
                    Place::Opened => {
                        format!("opens {address}{again} in a new window, whose opener it is.")
                    }
                    Place::Window(Some(name)) => {
                        step.set("name", name.into());
                        format!("opens {address}{again} in a window named {name}.")
                    }
                    Place::Frame => {
                        step.set("in", "frame".into());
                        format!("opens {address}{again} in the frame below.")
                    }
                    Place::Same => {
                        step.set("in", "same".into());
                        format!("sends that window on to {address}.")
                    }
                };
                step.set("says", says.into());
                Value::Dict(step)
            }
            Step::Post { data, to, .. } => {
                let whom = to.as_ref().map_or("it", |_| "a frame of it");
                let says = format!("posts {} to {whom}.", literal(data));
                let mut step = DictValue::new();
                step.set("by", "attacker".into());
                step.set("says", says.into());
                step.set("post", tagged(data));
                if let Some(to) = to {
                    // Its origin is not the page's, and no record names it.
                    step.set("windows", to.windows.clone().into());
                    step.set("to", "*".into());
                }
                Value::Dict(step)
            }
            Step::Act(_) => Value::from([
                ("by", "person".into()),
                ("says", format!("{}.", said.text).into()),
            ]),
        });
        let mut held = DictValue::new();
        held.set("steps", Value::List(steps.collect()));
        held.set("target", self.message_target().into());
        let from = self.attack.iter().find_map(|step| match step {
            Step::Open { from, .. } => from.as_deref(),
            _ => None,
        });
        let sender = self.attack.iter().find_map(|step| match step {
            Step::Post { from, .. } => from.as_ref(),
            _ => None,
        });
        let place = match (from, sender) {
            (Some(address), _) => {
                held.set("host", Value::from([("address", address.into())]));
                format!(
                    "Host this page on the origin of {address}. Its own address is what the target reads."
                )
            }
            (None, Some(sender)) => {
                held.set("host", Value::from([("origin", (&sender.origin).into())]));
                format!(
                    "Host this page on {}. The target reads who sent the message.",
                    sender.origin
                )
            }
            (None, None) => String::new(),
        };
        let mut top = vec![format!(
            "The solver ran these steps in its browser and {}.",
            match self.look {
                Look::Request(_) => "the page made the request",
                Look::Alert | Look::Console => "they worked there",
            }
        )];
        if let Some(what) = &self.not_asked {
            top.push(format!("Not asked: {what}."));
        }
        let look = match &self.look {
            Look::Request(said) => said,
            Look::Alert => "When it works, the target's page shows an alert.",
            Look::Console => {
                "When it works, the console of the target's page says that a call to alert() was ignored: its sandbox shows no dialog."
            }
        };
        let notes = top
            .iter()
            .map(|line| format!("<p class=\"note\">{}</p>\n", html(line)));
        let notes: String = notes.collect();
        let place = match place.is_empty() {
            true => place,
            false => format!("<p class=\"note\" id=\"place\">{}</p>\n", html(&place)),
        };
        // A run that states no referrer had none, which the page's own navigation repeats only under this policy.
        let policy = match from {
            Some(_) => "unsafe-url",
            None => "no-referrer",
        };
        format!(
            "<!doctype html>\n<meta charset=\"utf-8\">\n<meta name=\"referrer\" content=\"{policy}\">\n<title>Steps for {origin}</title>\n\
             <h1>Steps for {origin}</h1>\n{notes}{place}<ol id=\"list\"></ol>\n<p id=\"look\">{}</p>\n<iframe id=\"frame\" hidden></iframe>\n\
             <script type=\"application/json\" id=\"poc\">\n{}\n</script>\n{PLAYER}",
            html(look),
            block(&Value::Dict(held)),
            origin = html(self.origin),
        )
    }
}

/// The style and the script every such page ends with.
const PLAYER: &str = include_str!("poc_page.html");

#[cfg(test)]
mod tests {
    use super::*;
    use crate::poc_steps::tests::{does, open};
    use apiclient_net_stack::base::json::json_reader::{self, JSON_PARSE_RFC};
    use apiclient_net_stack::base::json::json_writer::{quoted, write};
    use apiclient_view::attack::{Frame, Gesture, Real, Sender};

    fn proof(attack: &[Step]) -> AttackPage<'_> {
        AttackPage {
            attack,
            origin: "https://v.test",
            not_asked: None,
            look: Look::Alert,
        }
    }

    fn serve(text: &str) -> Step {
        Step::Serve {
            method: "GET".to_owned(),
            address: text.to_owned(),
            body: text.to_owned(),
        }
    }

    /// What the JSON block of `page` holds at `way`, a key or a place after the other, as a text. The block ends where HTML §13.2.5.15
    /// script data end tag open state ends it.
    fn held(page: &str, way: &str) -> Option<String> {
        let (_, rest) = page.split_once("id=\"poc\">").unwrap();
        let (json, after) = rest.split_once("</script").unwrap();
        assert!(
            after.ends_with(PLAYER),
            "the fixed player is the last of it"
        );
        let all = json_reader::read(json.as_bytes(), JSON_PARSE_RFC, 20);
        let mut at = &all.expect("the block is JSON");
        for name in way.split(' ') {
            at = match at {
                Value::Dict(all) => all.find(name)?,
                Value::List(all) => all.get(name.parse::<usize>().ok()?)?,
                _ => return None,
            };
        }
        Some(write(at))
    }

    #[test]
    fn the_block_has_the_steps_in_their_order() {
        let attack = [
            serve("https://attacker.test/x"),
            open(
                "https://v.test/p?a=1&b=2",
                Place::Window(Some("n".to_owned())),
            ),
            does(Gesture::Click, "#go", &[]),
            Step::Post {
                data: Data::List(vec![Data::Undefined, Data::Text("x".to_owned())]),
                to: None,
                from: None,
            },
        ];
        let page = proof(&attack).page();
        for (way, is) in [
            ("steps 0 by", r#""server""#),
            ("steps 1 by", r#""attacker""#),
            ("steps 2 by", r#""person""#),
            ("steps 3 by", r#""attacker""#),
            ("steps 0 body", r#""https://attacker.test/x""#),
            ("steps 1 open", r#""https://v.test/p?a=1&b=2""#),
            ("steps 1 name", r#""n""#),
            ("steps 2 says", r#""Click the element #go.""#),
            ("steps 3 says", r#""posts [undefined,\"x\"] to it.""#),
            ("steps 3 post", r#"[{"$":"undefined"},"x"]"#),
            ("target", r#""https://v.test""#),
        ] {
            assert_eq!(held(&page, way).as_deref(), Some(is), "{way}");
        }
        assert!(held(&page, "host").is_none() && !page.contains("Host this page"));
    }

    /// Each value of a message has the form that the script's `decode` takes.
    #[test]
    fn data_outside_of_json_is_named() {
        for (data, stated) in [
            (Data::Number(Real::of(1.0)), "1"),
            (
                Data::Number(Real::of(-0.0)),
                r#"{"$":"number","value":"-0"}"#,
            ),
            (
                Data::Number(Real::of(f64::NEG_INFINITY)),
                r#"{"$":"number","value":"-Infinity"}"#,
            ),
            (
                Data::BigInt("12".to_owned()),
                r#"{"$":"bigint","value":"12"}"#,
            ),
            (Data::Date(Real::of(5.0)), r#"{"$":"date","value":5}"#),
            (
                Data::Bytes("Uint8Array".to_owned(), vec![1, 2]),
                r#"{"$":"bytes","type":"Uint8Array","value":"AQI="}"#,
            ),
            (
                Data::Object(vec![
                    ("b".to_owned(), Data::Bool(true)),
                    ("$".to_owned(), Data::Null),
                ]),
                r#"{"$":"object","value":[["b",true],["$",null]]}"#,
            ),
        ] {
            assert_eq!(write(&tagged(&data)), stated);
        }
    }

    /// Bytes of the page's are data in every place they stand.
    #[test]
    fn page_text_closes_nothing() {
        let evil = "</script><script>alert(1)</script>--><!--\"'`\\\u{2028}\u{202e}\n*/${x}]]>&lt;<img src=x onerror=alert(1)>";
        let text = || evil.to_owned();
        let attack = [
            serve(evil),
            Step::Open {
                address: text(),
                place: Place::Window(Some(text())),
                from: Some(text()),
            },
            Step::Post {
                data: Data::Object(vec![(text(), Data::Text(text()))]),
                to: Some(Frame {
                    windows: vec![0],
                    elements: vec![text()],
                }),
                from: Some(Sender {
                    origin: text(),
                    is_registered: true,
                }),
            },
            does(Gesture::Type(Some(text())), evil, &[evil]),
        ];
        let page = AttackPage {
            origin: evil,
            not_asked: Some(text()),
            look: Look::Request(text()),
            ..proof(&attack)
        };
        let page = page.page();
        assert_eq!(held(&page, "steps 1 open"), Some(quoted(evil)));
        let body = page.strip_suffix(PLAYER).unwrap();
        assert_eq!(body.matches("<script").count(), 1);
        assert_eq!(body.matches("</script").count(), 1);
        assert!(!body.contains("<img") && !body.contains("<!--") && !body.contains("-->"));
        let shown = body.split_once("id=\"poc\">").unwrap().1;
        assert!(!shown.contains('\u{202e}') && !shown.contains('\u{2028}'));
    }

    /// What no run asked is said after what ran; and a payload in the attacker's own address, a sender the page checks and a target reached
    /// framed are arranged.
    #[test]
    fn what_the_attacker_must_arrange() {
        let attack = [
            open("https://v.test/p", Place::Frame),
            Step::Post {
                data: Data::Text("d".to_owned()),
                to: Some(Frame {
                    windows: vec![1],
                    elements: vec!["#f".to_owned()],
                }),
                from: Some(Sender {
                    origin: "https://v.test.a.example".to_owned(),
                    is_registered: false,
                }),
            },
            open("https://v.test/q", Place::Same),
        ];
        let page = AttackPage {
            not_asked: Some("whether it is sent".to_owned()),
            ..proof(&attack)
        };
        let page = page.page();
        let first = page.split_once("</h1>\n").unwrap().1;
        assert!(first.starts_with(
            "<p class=\"note\">The solver ran these steps in its browser and they worked there.</p>\n\
             <p class=\"note\">Not asked: whether it is sent.</p>\n\
             <p class=\"note\" id=\"place\">Host this page on https://v.test.a.example."
        ));
        for (way, is) in [
            ("host origin", r#""https://v.test.a.example""#),
            ("steps 0 in", r#""frame""#),
            ("steps 1 post", r#""d""#),
            ("steps 1 windows", "[1]"),
            ("steps 1 to", r#""*""#),
            ("steps 2 in", r#""same""#),
        ] {
            assert_eq!(held(&page, way).as_deref(), Some(is), "{way}");
        }
        let from = Step::Open {
            address: "https://v.test/p".to_owned(),
            place: Place::Window(None),
            from: Some("https://attacker.test/?x".to_owned()),
        };
        let attack = [from, open("https://v.test/p", Place::Window(None))];
        let page = proof(&attack).page();
        assert!(page.contains("<meta name=\"referrer\" content=\"unsafe-url\">"));
        assert_eq!(
            held(&page, "host address"),
            Some(quoted("https://attacker.test/?x"))
        );
        assert_eq!(
            held(&page, "steps 1 says"),
            Some(quoted("opens https://v.test/p again in a new window."))
        );
    }
}
