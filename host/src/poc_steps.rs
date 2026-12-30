//! An attack as sentences: who does what, with the exact bytes, in the order in which it is done. The panel shows them, and the page that
//! a person hosts (poc_page.rs) says them beside what plays them. The person stands in for the victim, so what a user of the page does is
//! an instruction to them.

use apiclient_net_stack::base::json::json_writer::quoted;
use apiclient_view::attack::{Act, Data, Frame, Gesture, Place, Step};
use apiclient_view::surface::{FindingRow, Row};
use url::Url;

/// Who performs a step.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Actor {
    /// The person who repeats the attack, as the victim.
    Person,
    /// The attacker's page or server.
    Attacker,
}

/// One step of an attack as a person reads it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Said {
    pub actor: Actor,
    pub text: String,
}

fn person(text: String) -> Said {
    let actor = Actor::Person;
    Said { actor, text }
}

fn attacker(text: String) -> Said {
    let actor = Actor::Attacker;
    Said { actor, text }
}

/// A message's data as a script writes it.
pub fn literal(data: &Data) -> String {
    let list = |all: Vec<String>| all.join(",");
    match data {
        Data::Undefined => "undefined".to_owned(),
        Data::Null => "null".to_owned(),
        Data::Bool(is) => is.to_string(),
        Data::Number(number) => number_text(number.get()),
        Data::BigInt(digits) => format!("{digits}n"),
        Data::Date(at) => format!("new Date({})", number_text(at.get())),
        Data::Text(text) => quoted(text),
        Data::Bytes(kind, bytes) => {
            let bytes = list(bytes.iter().map(u8::to_string).collect());
            match kind.as_str() {
                "Uint8Array" => format!("new Uint8Array([{bytes}])"),
                "ArrayBuffer" => format!("new Uint8Array([{bytes}]).buffer"),
                kind => format!("new {kind}(new Uint8Array([{bytes}]).buffer)"),
            }
        }
        Data::List(all) => format!("[{}]", list(all.iter().map(literal).collect())),
        Data::Object(all) => {
            let all = all.iter();
            let all = all.map(|(key, of)| format!("{}:{}", quoted(key), literal(of)));
            format!("{{{}}}", list(all.collect()))
        }
    }
}

/// A number as a script writes it.
fn number_text(number: f64) -> String {
    match number {
        n if n.is_nan() => "NaN".to_owned(),
        n if n.is_infinite() && n > 0.0 => "Infinity".to_owned(),
        n if n.is_infinite() => "-Infinity".to_owned(),
        n if n == 0.0 && n.is_sign_negative() => "-0".to_owned(),
        n if n != 0.0 && !(1e-6..1e21).contains(&n.abs()) => format!("{n:e}"),
        n => n.to_string(),
    }
}

/// ` in the frame a > b`, or nothing for the page itself.
fn in_frame(elements: &[String]) -> String {
    match elements {
        [] => String::new(),
        way => format!(" in the frame {}", way.join(" > ")),
    }
}

fn act(act: &Act) -> String {
    let on = act.on.as_deref();
    let on = on.map_or("the page".to_owned(), |of| format!("the element {of}"));
    let at = on + &in_frame(&act.frames);
    match &act.gesture {
        Gesture::Click if act.on.is_none() => match act.frames.as_slice() {
            [] => "Click anywhere in the page".to_owned(),
            way => format!("Click inside the frame {}", way.join(" > ")),
        },
        Gesture::Click => format!("Click {at}"),
        Gesture::KeyClick(key) => format!("Tab to {at} and press {}", key.name()),
        Gesture::DoubleClick => format!("Double-click {at}"),
        Gesture::MiddleClick => format!("Middle-click {at}"),
        Gesture::RightClick => format!("Right-click {at}"),
        Gesture::Press => format!("Press the mouse button on {at}"),
        Gesture::Release => format!("Release the mouse button over {at}"),
        Gesture::PointOnto => format!("Move the pointer onto {at}"),
        Gesture::PointOff => format!("Move the pointer onto {at}, then off it"),
        Gesture::Focus => format!("Focus {at}: click it or Tab to it"),
        Gesture::Blur => format!("Focus {at}, then move the focus elsewhere"),
        Gesture::Type(None) => format!("Type into {at}"),
        Gesture::Type(Some(text)) => format!("Type {text} into {at}"),
        Gesture::Choose(text) => format!("Choose {text} in {at}"),
        Gesture::Enter => format!("Type into {at}, then move the focus out of it"),
        Gesture::Key => format!("Press a key in {at}"),
        Gesture::KeyUp => format!("Press and release a key in {at}"),
        Gesture::Submit => {
            let form = act.on.as_deref().unwrap_or("in the page");
            format!("Submit the form {form}{}", in_frame(&act.frames))
        }
        Gesture::Drop(None) => format!("Drop a file onto {at}"),
        Gesture::Drop(Some(holds)) => format!("Drop a file onto {at} that holds {holds}"),
        Gesture::Scroll => format!("Scroll {at}"),
        Gesture::Wheel => format!("Scroll {at} with the wheel"),
        Gesture::Escape => "Press Escape: a close request".to_owned(),
        Gesture::Back => "Go back".to_owned(),
        Gesture::Forward => "Go forward".to_owned(),
        Gesture::Fragment(url) => format!("Go to {url} from the address field"),
        Gesture::Command(command) => format!("Use the {command} command"),
        Gesture::Resize => "Resize the window".to_owned(),
        Gesture::Leave => "Leave the page".to_owned(),
        Gesture::Answer { leaves: true } => "Choose Leave when the page asks".to_owned(),
        Gesture::Answer { leaves: false } => "Choose Stay when the page asks".to_owned(),
    }
}

/// The steps as a person reads them.
pub fn said(attack: &[Step]) -> Vec<Said> {
    // A page that does more than to open the target is not replaced by a link that anyone follows.
    let is_page = attack
        .iter()
        .filter(|step| matches!(step, Step::Open { .. }))
        .count()
        > 1
        || attack.iter().any(|step| matches!(step, Step::Post { .. }));
    let mut opened: Vec<&str> = Vec::new();
    let all = attack.iter().map(|step| match step {
        Step::Serve {
            method,
            address,
            body,
        } => attacker(format!(
            "The attacker's server answers {method} {address} with {body}"
        )),
        Step::Open {
            address,
            place,
            from,
        } => {
            let is_again = opened.contains(&address.as_str());
            let is_first = opened.is_empty();
            opened.push(address);
            let page = from
                .as_ref()
                .map_or(String::new(), |from| format!(" {from}"));
            match place {
                Place::Same => attacker(format!(
                    "The attacker's page sends the window it opened to {address}"
                )),
                Place::Frame => attacker(format!(
                    "The attacker's page{page} opens {address} in a frame"
                )),
                Place::Opened => attacker(format!(
                    "The attacker's page{page} opens {address} and stays its opener"
                )),
                Place::Window(Some(name)) => attacker(format!(
                    "The attacker's page{page} opens {address} in a window named {name}"
                )),
                // It opens a window once for each act of the person's.
                Place::Window(None) if is_again => person(
                    "Click the attacker's page: its click opens the address again".to_owned(),
                ),
                Place::Window(None) if !is_first => person(format!(
                    "Click the attacker's page: its click opens {address} in a new window"
                )),
                Place::Window(None) if from.is_some() => person(format!(
                    "Follow a link to {address} on the attacker's page{page}"
                )),
                Place::Window(None) if is_page => {
                    attacker(format!("The attacker's page opens {address}"))
                }
                Place::Window(None) => person(format!("Open {address}")),
            }
        }
        Step::Post { data, to, from } => {
            let to = to
                .as_ref()
                .map_or(String::new(), |to: &Frame| in_frame(&to.elements));
            let from = from.as_ref().map_or(String::new(), |from| {
                let registers = match from.is_registered {
                    true => ", a domain the attacker registers",
                    false => "",
                };
                format!(", from {}{registers}", from.origin)
            });
            let data = literal(data);
            attacker(format!("The attacker's page posts {data} to it{to}{from}"))
        }
        Step::Act(of) => person(act(of)),
    });
    all.collect()
}

/// The address of an attack whose one step is to open it, under no name and from no page of the attacker's.
pub fn opened_address(attack: &[Step]) -> Option<&str> {
    match attack {
        [
            Step::Open {
                address,
                place: Place::Window(None),
                from: None,
            },
        ] => Some(address),
        _ => None,
    }
}

/// The same, where the browser may go there at a press of the person's: no renderer has them go to another site.
pub fn address_to_open(of: &FindingRow) -> Option<&str> {
    opened_address(&of.attack).filter(|_| !of.is_elsewhere)
}

/// The address that opens what the row shows an attacker do, and the request that the page then sends where that may change something.
pub fn to_open(row: &Row) -> Option<(String, Option<String>)> {
    match row {
        Row::Finding(f) => address_to_open(f).map(|address| (address.to_owned(), None)),
        Row::Api(a) => {
            let run = a.reached()?;
            let address = opened_address(&run.steps)?;
            let own = Url::parse(address, None)?.origin().to_string() == a.partition;
            let sends = (!a.safe_method).then(|| format!("{} {}", run.method, run.url));
            own.then(|| (address.to_owned(), sends))
        }
        _ => None,
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use apiclient_view::attack::{Key, Real, Sender};

    pub fn open(address: &str, place: Place) -> Step {
        Step::Open {
            address: address.to_owned(),
            place,
            from: None,
        }
    }

    pub fn does(gesture: Gesture, on: &str, frames: &[&str]) -> Step {
        Step::Act(Act {
            gesture,
            on: (!on.is_empty()).then(|| on.to_owned()),
            frames: frames.iter().map(|of| (*of).to_owned()).collect(),
        })
    }

    fn texts(steps: &[Step]) -> Vec<(Actor, String)> {
        said(steps)
            .into_iter()
            .map(|of| (of.actor, of.text))
            .collect()
    }

    #[test]
    fn an_address_alone_is_a_link() {
        let link = open("https://v.test/#x", Place::Window(None));
        let (person, attacker) = (Actor::Person, Actor::Attacker);
        let one = std::slice::from_ref(&link);
        assert_eq!(texts(one), [(person, "Open https://v.test/#x".to_owned())]);
        assert_eq!(opened_address(one), Some("https://v.test/#x"));
        let named = open("https://v.test/", Place::Window(Some("n".to_owned())));
        let from = Step::Open {
            address: "https://v.test/".to_owned(),
            place: Place::Window(None),
            from: Some("https://attacker.test/?x".to_owned()),
        };
        for (step, actor, stated) in [
            (
                named,
                attacker,
                "The attacker's page opens https://v.test/ in a window named n",
            ),
            (
                from,
                person,
                "Follow a link to https://v.test/ on the attacker's page https://attacker.test/?x",
            ),
            (
                open("https://v.test/", Place::Frame),
                attacker,
                "The attacker's page opens https://v.test/ in a frame",
            ),
            (
                open("https://v.test/", Place::Opened),
                attacker,
                "The attacker's page opens https://v.test/ and stays its opener",
            ),
        ] {
            assert_eq!(opened_address(std::slice::from_ref(&step)), None);
            assert_eq!(texts(&[step]), [(actor, stated.to_owned())]);
        }
        assert_eq!(opened_address(&[link.clone(), link]), None);
        assert_eq!(opened_address(&[]), None);
    }

    /// The steps stand in the order that they are done in, whoever does them.
    #[test]
    fn the_attackers_and_the_persons_in_one_list() {
        let posts = |to, from| Step::Post {
            data: Data::Object(vec![("k".to_owned(), Data::Number(Real::of(1.0)))]),
            to,
            from,
        };
        let frame = Frame {
            windows: vec![0, 2],
            elements: vec!["#a".to_owned(), "#b".to_owned()],
        };
        let sender = Sender {
            origin: "https://v.test.a.example".to_owned(),
            is_registered: true,
        };
        let steps = [
            Step::Serve {
                method: "GET".to_owned(),
                address: "https://attacker.test/x".to_owned(),
                body: "b".to_owned(),
            },
            open("https://v.test/p", Place::Window(None)),
            posts(None, None),
            does(Gesture::Click, "#go", &[]),
            posts(Some(frame), Some(sender)),
            open("https://v.test/p", Place::Window(None)),
            open("https://v.test/q", Place::Window(None)),
            open("https://v.test/r", Place::Same),
        ];
        let (person, attacker) = (Actor::Person, Actor::Attacker);
        let stated = [
            (
                attacker,
                "The attacker's server answers GET https://attacker.test/x with b",
            ),
            (attacker, "The attacker's page opens https://v.test/p"),
            (attacker, "The attacker's page posts {\"k\":1} to it"),
            (person, "Click the element #go"),
            (
                attacker,
                "The attacker's page posts {\"k\":1} to it in the frame #a > #b, from https://v.test.a.example, a domain the attacker registers",
            ),
            (
                person,
                "Click the attacker's page: its click opens the address again",
            ),
            (
                person,
                "Click the attacker's page: its click opens https://v.test/q in a new window",
            ),
            (
                attacker,
                "The attacker's page sends the window it opened to https://v.test/r",
            ),
        ];
        assert_eq!(
            texts(&steps),
            stated.map(|(actor, text)| (actor, text.to_owned()))
        );
    }

    #[test]
    fn each_gesture_is_an_instruction() {
        let text = |text: &str| text.to_owned();
        for (gesture, on, frames, stated) in [
            (Gesture::Click, "", &[][..], "Click anywhere in the page"),
            (Gesture::Click, "", &["#f"][..], "Click inside the frame #f"),
            (
                Gesture::Click,
                "#a",
                &["#f"],
                "Click the element #a in the frame #f",
            ),
            (
                Gesture::DoubleClick,
                "#a",
                &[],
                "Double-click the element #a",
            ),
            (
                Gesture::MiddleClick,
                "#a",
                &[],
                "Middle-click the element #a",
            ),
            (Gesture::RightClick, "", &[], "Right-click the page"),
            (
                Gesture::Press,
                "#a",
                &[],
                "Press the mouse button on the element #a",
            ),
            (
                Gesture::Release,
                "#a",
                &[],
                "Release the mouse button over the element #a",
            ),
            (
                Gesture::PointOnto,
                "#a",
                &[],
                "Move the pointer onto the element #a",
            ),
            (
                Gesture::PointOff,
                "#a",
                &[],
                "Move the pointer onto the element #a, then off it",
            ),
            (
                Gesture::Focus,
                "#a",
                &[],
                "Focus the element #a: click it or Tab to it",
            ),
            (
                Gesture::Blur,
                "#a",
                &[],
                "Focus the element #a, then move the focus elsewhere",
            ),
            (Gesture::Type(None), "#a", &[], "Type into the element #a"),
            (
                Gesture::Type(Some(text("hi"))),
                "#a",
                &[],
                "Type hi into the element #a",
            ),
            (
                Gesture::Enter,
                "#a",
                &[],
                "Type into the element #a, then move the focus out of it",
            ),
            (Gesture::Key, "", &[], "Press a key in the page"),
            (
                Gesture::KeyClick(Key::Enter),
                "#a",
                &[],
                "Tab to the element #a and press Enter",
            ),
            (
                Gesture::KeyUp,
                "#a",
                &[],
                "Press and release a key in the element #a",
            ),
            (Gesture::Submit, "#a", &[], "Submit the form #a"),
            (
                Gesture::Drop(None),
                "#a",
                &[],
                "Drop a file onto the element #a",
            ),
            (
                Gesture::Drop(Some(text("x"))),
                "",
                &[],
                "Drop a file onto the page that holds x",
            ),
            (Gesture::Scroll, "", &[], "Scroll the page"),
            (
                Gesture::Wheel,
                "#a",
                &[],
                "Scroll the element #a with the wheel",
            ),
            (Gesture::Escape, "", &[], "Press Escape: a close request"),
            (Gesture::Back, "", &[], "Go back"),
            (Gesture::Forward, "", &[], "Go forward"),
            (
                Gesture::Fragment(text("#x")),
                "",
                &[],
                "Go to #x from the address field",
            ),
            (
                Gesture::Command(text("copy")),
                "",
                &[],
                "Use the copy command",
            ),
            (Gesture::Resize, "", &[], "Resize the window"),
            (Gesture::Leave, "", &[], "Leave the page"),
            (
                Gesture::Answer { leaves: true },
                "",
                &[],
                "Choose Leave when the page asks",
            ),
            (
                Gesture::Answer { leaves: false },
                "",
                &[],
                "Choose Stay when the page asks",
            ),
        ] {
            let steps = [does(gesture, on, frames)];
            assert_eq!(texts(&steps), [(Actor::Person, stated.to_owned())]);
        }
    }

    #[test]
    fn data_is_written_as_a_script_does() {
        let bytes = |kind: &str| Data::Bytes(kind.to_owned(), vec![1, 255]);
        let all = Data::List(vec![
            Data::Undefined,
            Data::Null,
            Data::Bool(true),
            Data::Number(Real::of(-0.0)),
            Data::Number(Real::of(1.5)),
            Data::Number(Real::of(f64::NAN)),
            Data::BigInt("12".to_owned()),
            Data::Date(Real::of(0.0)),
            Data::Text("a\"\n".to_owned()),
            bytes("Uint8Array"),
            bytes("ArrayBuffer"),
            bytes("Int16Array"),
            Data::Object(vec![
                ("b".to_owned(), Data::Null),
                ("a".to_owned(), Data::Null),
            ]),
        ]);
        assert_eq!(
            literal(&all),
            "[undefined,null,true,-0,1.5,NaN,12n,new Date(0),\"a\\\"\\n\",new Uint8Array([1,255]),new Uint8Array([1,255]).buffer,\
             new Int16Array(new Uint8Array([1,255]).buffer),{\"b\":null,\"a\":null}]"
        );
    }
}
