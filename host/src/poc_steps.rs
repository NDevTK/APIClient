//! A PoC written out as the steps a person performs to reproduce it: the attacker's acts with their exact bytes
//! and the person's acts, one ordered list.
//! The person stands in for the victim, so each act the engine states for a page user is an instruction to them:
//! a click, a scroll, typing, a drop or a key names what to do and where. The attack's serve steps come first,
//! since the attacker's server holds its answer before the victim is opened, then its open step, then the acts,
//! each of the attack's posts after the number of other acts its `after` states. The texts are the engine's
//! statements: one that does not parse, or an act kind this file does not name, is shown as the engine wrote it.

use serde_json::{Map, Value};

use Actor::Attacker;

use crate::poc_page::ATTACKER_SITE;

/// Who performs a step.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Actor {
    /// The person reproducing the PoC, acting as the victim.
    Person,
    /// The attacker's page or server.
    Attacker,
}

/// One step of a PoC as the person reads it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Step {
    pub actor: Actor,
    pub text: String,
}

/// A JSON value's text: a string as its own text, anything else as compact JSON.
pub fn text(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        v => v.to_string(),
    }
}

fn get(o: &Map<String, Value>, name: &str) -> Option<String> {
    o.get(name).map(text)
}

/// The element a listener act's `target` locator names (listener_act.c's `#id` or element path, `document` or
/// `window` for the page itself).
fn target(t: &str) -> String {
    match t {
        "document" | "window" => "the page".to_owned(),
        t => format!("the element {t}"),
    }
}

/// What a person does to cause a `type` event at `at` (listener_act.c's ACT_TYPES), per UI Events' and HTML's
/// definitions of each type's trigger; None for a type that list does not hold.
fn cause(kind: &str, ty: &str, at: &str) -> Option<String> {
    Some(match (kind, ty) {
        ("click", _) => format!("Click {at}"),
        ("drop", _) => format!("Drop a file onto {at}"),
        ("input", "change") => format!("Type into {at}, then move the focus out of it"),
        ("input", _) => format!("Type into {at}"),
        (_, "dblclick") => format!("Double-click {at}"),
        (_, "auxclick") => format!("Middle-click {at}"),
        (_, "contextmenu") => format!("Right-click {at}"),
        (_, "mousedown" | "pointerdown") => format!("Press the mouse button on {at}"),
        (_, "mouseup" | "pointerup") => format!("Release the mouse button over {at}"),
        (_, "mouseover" | "mouseenter" | "pointerover") => format!("Move the pointer onto {at}"),
        (_, "mouseout" | "mouseleave" | "pointerout") => {
            format!("Move the pointer onto {at}, then off it")
        }
        (_, "focus" | "focusin") => format!("Focus {at}: click it or Tab to it"),
        (_, "blur" | "focusout") => format!("Focus {at}, then move the focus elsewhere"),
        (_, "input" | "change") => format!("Change the value of {at}"),
        (_, "keydown" | "keypress") => format!("Press a key in {at}"),
        (_, "keyup") => format!("Press and release a key in {at}"),
        (_, "submit") => format!("Submit the form {at}"),
        _ => return None,
    })
}

/// Where an act or a post goes when the opened page frames its document: the frames' locators, outermost first.
fn in_frame(step: &Value) -> String {
    match step.get("frames").and_then(Value::as_array) {
        Some(f) if !f.is_empty() => {
            let path: Vec<String> = f.iter().map(text).collect();
            format!(" in the frame {}", path.join(" > "))
        }
        _ => String::new(),
    }
}

/// Field `name` of what the window relayed of an act of the person's.
fn detail<'a>(o: &'a Map<String, Value>, name: &str) -> Option<&'a Value> {
    o.get("detail")?.get(name)
}

/// The step an act of the `acts` array states, or None for a message act, which is the attacker's post.
fn act_step(act: &Value) -> Option<Step> {
    let raw = || Step {
        actor: Actor::Person,
        text: format!("Perform the act {act}"),
    };
    let Value::Object(o) = act else {
        return Some(raw());
    };
    let kind = get(o, "kind").unwrap_or_default();
    let at = target(&get(o, "target").unwrap_or_default()) + &in_frame(act);
    let person = |text: String| {
        Some(Step {
            actor: Actor::Person,
            text,
        })
    };
    match kind.as_str() {
        "message" => None,
        "scroll" => person(format!("Scroll {at}")),
        "press" => person(format!(
            "Tab to {at} and press {}",
            get(o, "key").unwrap_or_default()
        )),
        "close-request" => person("Press Escape: a close request".to_owned()),
        "activation" => {
            let frames: Vec<String> = match o.get("frames") {
                Some(Value::Array(f)) => f.iter().map(text).collect(),
                _ => Vec::new(),
            };
            person(if frames.is_empty() {
                "Click anywhere in the page".to_owned()
            } else {
                format!("Click inside the frame {}", frames.join(" > "))
            })
        }
        // A page of the site that uses what the one before it stored.
        "open" if o.contains_key("address") => {
            let page = get(o, "address").unwrap_or_default();
            if get(o, "window").as_deref() == Some("same") {
                Some(Step {
                    actor: Attacker,
                    text: format!("The attacker's page sends the window it opened to {page}"),
                })
            } else {
                person(format!(
                    "Click the attacker's page: its click opens {page} in a new window"
                ))
            }
        }
        // The attacker's page opens the address only with transient activation.
        "open" => person("Click the attacker's page: its click opens the address again".to_owned()),
        // person_gesture.c: what the person did in the visit the solver ran again.
        "keys" => person(format!(
            "Type {} into {at}",
            get(o, "text").unwrap_or_default()
        )),
        "wheel" => person(format!("Scroll {at} with the wheel")),
        "traverse" => person(
            if detail(o, "delta").and_then(Value::as_i64) < Some(0) {
                "Go back"
            } else {
                "Go forward"
            }
            .to_owned(),
        ),
        "fragment" => person(format!(
            "Go to {} from the address field",
            detail(o, "url").map(text).unwrap_or_default()
        )),
        "command" => person(format!(
            "Use the {} command",
            detail(o, "command").map(text).unwrap_or_default()
        )),
        "resize" => person("Resize the window".to_owned()),
        "navigate" | "leave" | "quit" => person("Leave the page".to_owned()),
        "unload-prompt" => person(
            if detail(o, "confirmed") == Some(&Value::Bool(true)) {
                "Choose Leave when the page asks"
            } else {
                "Choose Stay when the page asks"
            }
            .to_owned(),
        ),
        _ => match cause(&kind, &get(o, "type").unwrap_or_default(), &at) {
            Some(t) => person(t),
            None => Some(raw()),
        },
    }
}

/// A message act of a world that has no attack: the post it stands for, whose bytes no fire composed.
fn unsolved_post(act: &Value) -> Step {
    Step {
        actor: Attacker,
        text: format!(
            "The attacker's page posts a message to the page{}",
            in_frame(act)
        ),
    }
}

/// An attack step: a serve, an open, what a person types or hands over, or a post.
fn attack_step(step: &Value) -> Step {
    let g = |name: &str| step.get(name).map(text);
    let text = match g("step").as_deref() {
        Some("serve") => format!(
            "The attacker's server answers {} {} with {}",
            g("method").unwrap_or_default(),
            g("url").unwrap_or_default(),
            g("body").unwrap_or_default()
        ),
        Some("file") => {
            return Step {
                actor: Actor::Person,
                text: format!("The file holds {}", g("text").unwrap_or_default()),
            };
        }
        Some("open") => {
            // attack.h's `notAsked`: no run asked the server for the page at this address.
            let asked = g("notAsked").map_or("", |_| ", if the server sends this page there");
            let address = g("address").unwrap_or_default() + asked;
            let page = g("referrer").map_or_else(String::new, |r| format!(" {r}"));
            let (actor, text) = match g("name") {
                Some(n) => (
                    Attacker,
                    format!("The attacker's page{page} opens {address} in a window named {n}"),
                ),
                None if page.is_empty() => (Actor::Person, format!("Open {address}")),
                None => (
                    Actor::Person,
                    format!("Follow a link to {address} on the attacker's page{page}"),
                ),
            };
            return Step { actor, text };
        }
        Some("post") => {
            let registers = match g("originOwned").as_deref() {
                Some("registered-domain") => ", a domain the attacker registers",
                _ => "",
            };
            let origin = g("origin").filter(|o| o.strip_prefix("https://") != Some(ATTACKER_SITE));
            format!(
                "The attacker's page posts {} to it{}{}",
                g("data").unwrap_or_default(),
                in_frame(step),
                origin.map_or_else(String::new, |o| format!(", from {o}{registers}"))
            )
        }
        _ => format!("Perform the attack step {step}"),
    };
    Step {
        actor: Attacker,
        text,
    }
}

/// One step as the engine states it.
#[derive(Clone, Debug, PartialEq)]
pub enum Part {
    /// An attack step.
    Attack(Value),
    /// An act: a person's, the attacker's open, or the post of a world that has no attack.
    Act(Value),
}

/// The steps of a PoC in the order they are performed, from its `acts` (None where the engine states none) and its
/// `attack` (None for a witness no fire verified); None where a text does not parse as the array its grammar states.
/// Its sentences (`steps`) and its page (poc_page.rs) are two renderings of this list.
pub fn parts(acts: Option<&str>, attack: Option<&str>) -> Option<Vec<Part>> {
    let array = |s: &str| match serde_json::from_str::<Value>(s) {
        Ok(Value::Array(a)) => Some(a),
        _ => None,
    };
    let acts = match acts {
        Some(a) => array(a)?,
        None => Vec::new(),
    };
    let Some(attack) = attack else {
        return Some(acts.into_iter().map(Part::Act).collect());
    };
    let (posts, before): (Vec<Value>, Vec<Value>) = array(attack)?
        .into_iter()
        .partition(|s| s.get("step").and_then(Value::as_str) == Some("post"));
    let mut out: Vec<Part> = before.into_iter().map(Part::Attack).collect();
    let mut posts = posts.into_iter().peekable();
    let mut done = 0u64;
    for act in acts {
        // A message act is one of the attack's posts.
        if act_step(&act).is_none() {
            continue;
        }
        while let Some(p) = posts.next_if(|p| p.get("after").and_then(Value::as_u64) <= Some(done))
        {
            out.push(Part::Attack(p));
        }
        out.push(Part::Act(act));
        done += 1;
    }
    out.extend(posts.map(Part::Attack));
    Some(out)
}

/// `part` as the person reads it.
pub fn step_of(part: &Part) -> Step {
    match part {
        Part::Attack(s) => attack_step(s),
        Part::Act(a) => act_step(a).unwrap_or_else(|| unsolved_post(a)),
    }
}

/// The steps of a PoC (`parts`) as sentences. A page whose messages reach the target, or that opens it again, is the one
/// that opened it, which its open step does not say.
pub fn steps(acts: Option<&str>, attack: Option<&str>) -> Option<Vec<Step>> {
    let parts = parts(acts, attack)?;
    let word = |p: &Part, name: &str| match p {
        Part::Attack(s) | Part::Act(s) => s.get(name).map(text).unwrap_or_default(),
    };
    let routes: Vec<String> = parts.iter().map(|p| word(p, "route")).collect();
    let again = |p: &Part| matches!(p, Part::Act(_)) && word(p, "kind") == "open";
    let opener = routes.iter().any(|r| !r.is_empty()) || parts.iter().any(again);
    let framed = routes.iter().any(|r| r == "frame");
    let said = parts.iter().map(|p| {
        let step = step_of(p);
        match (step.actor, step.text.strip_prefix("Open ")) {
            (Actor::Person, Some(address)) if opener && word(p, "step") == "open" => Step {
                actor: Attacker,
                text: format!(
                    "The attacker's page opens {address}{}",
                    if framed { " in a frame" } else { "" }
                ),
            },
            _ => step,
        }
    });
    Some(said.collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn texts(s: &[Step]) -> Vec<(Actor, &str)> {
        s.iter().map(|x| (x.actor, x.text.as_str())).collect()
    }

    /// The person's acts read as instructions, and the attack's posts stand after the acts their `after` counts.
    #[test]
    fn acts_and_attack_interleave() {
        let acts = r##"[{"kind":"click","target":"#go","type":"click","handler":"go"},
            {"kind":"message","target":"window","type":"message","route":"opener"},
            {"kind":"scroll","target":"document","type":"scroll"},
            {"kind":"press","target":"#a","type":"click","key":"Enter"},
            {"kind":"input","target":"#q","type":"change"}]"##;
        let attack = r##"[{"step":"serve","method":"GET","url":"https://a.test/x","body":"b"},
            {"step":"open","address":"https://v.test/#p"},
            {"step":"post","route":"opener","origin":"https://a.test","originOwned":"attacker-site",
             "data":{"k":1},"frames":["#f"],"after":1}]"##;
        let s = steps(Some(acts), Some(attack)).unwrap();
        assert_eq!(
            texts(&s),
            [
                (
                    Attacker,
                    "The attacker's server answers GET https://a.test/x with b"
                ),
                (Attacker, "The attacker's page opens https://v.test/#p"),
                (Actor::Person, "Click the element #go"),
                (
                    Attacker,
                    "The attacker's page posts {\"k\":1} to it in the frame #f, from https://a.test"
                ),
                (Actor::Person, "Scroll the page"),
                (Actor::Person, "Tab to the element #a and press Enter"),
                (
                    Actor::Person,
                    "Type into the element #q, then move the focus out of it"
                ),
            ]
        );
    }

    /// A witness no fire verified states its acts alone, a message act as the post it stands for; a text outside
    /// the grammar is no list, and an act kind this file does not name is shown as the engine wrote it.
    #[test]
    fn unverified_and_unknown() {
        let s = steps(
            Some(r##"[{"kind":"message","route":"frame"},{"kind":"wave","target":"#h"}]"##),
            None,
        )
        .unwrap();
        assert_eq!(
            texts(&s),
            [
                (Attacker, "The attacker's page posts a message to the page"),
                (
                    Actor::Person,
                    "Perform the act {\"kind\":\"wave\",\"target\":\"#h\"}"
                ),
            ]
        );
        assert_eq!(steps(Some("not json"), None), None);
        let did = |act: &str| steps(Some(&format!("[{act}]")), None).unwrap().remove(0);
        assert_eq!(
            did(r##"{"kind":"keys","target":"#q","text":"ab<Enter>","by":"person"}"##).text,
            "Type ab<Enter> into the element #q"
        );
        assert_eq!(
            did(r#"{"kind":"traverse","target":"window","detail":{"delta":-1},"by":"person"}"#),
            Step {
                actor: Actor::Person,
                text: "Go back".to_owned()
            }
        );
        let onward = |window: &str| {
            let act = format!(
                r#"[{{"kind":"open","target":"address","address":"https://v.test/b","window":"{window}"}}]"#
            );
            steps(Some(&act), None).unwrap().remove(0)
        };
        assert_eq!(onward("new").actor, Actor::Person);
        assert!(
            onward("new")
                .text
                .ends_with("opens https://v.test/b in a new window")
        );
        assert_eq!(onward("same").actor, Attacker);
        assert_eq!(steps(None, Some("{}")), None);
        let named = steps(None, Some(r#"[{"step":"open","address":"u","name":"n"}]"#)).unwrap();
        assert_eq!(
            texts(&named),
            [(Attacker, "The attacker's page opens u in a window named n")]
        );
        let claimed =
            r#"[{"step":"open","address":"https://v.test/x","notAsked":[{"what":"path"}]}]"#;
        assert_eq!(
            texts(&steps(None, Some(claimed)).unwrap()),
            [(
                Actor::Person,
                "Open https://v.test/x, if the server sends this page there"
            )]
        );
    }
}
