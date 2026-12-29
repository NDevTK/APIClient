//! HTML §4.2.5.3 Pragma directives, the refresh state, and what the header `Refresh` says as well: a document that goes to another address, or
//! to its own once more, some seconds after it was loaded.

use crate::address::{self, Resolved};
use crate::body::{self, Response};
use crate::frames;
use crate::headers::Headers;
use crate::history;
use crate::member::web;
use crate::referrer;
use crate::request::Aim;
use crate::scheme;
use crate::security_policy;
use crate::tasks;
use crate::window;
use renderer_dom::node::Node;
use renderer_dom::{QName, Tree, attributes};
use renderer_heap::{List, Mem, Ref, Value};
use renderer_js::interpret::Interpreter;
use renderer_js::machine::{A, B, Next, Step};
use renderer_js::object::Row;
use renderer_js::store::Name;
use renderer_js::text;

/// A meta element came into the page's document, or an attribute of it changed there.
pub fn meta(interpreter: &mut Interpreter<'_>, mem: &mut Mem, r: Ref<Node>) {
    if mem.get(r).owner() != window::document(interpreter, mem)
        || !crate::tree::is_connected(mem, r)
    {
        return;
    }
    scheme::meta(interpreter.store, mem, r);
    referrer::meta(interpreter, mem, r);
    security_policy::meta(interpreter, mem, r);
    let store = interpreter.store;
    let get = |name| {
        let v = attributes::get(mem, r, QName::plain(store.name(name)))?;
        Some(text::whole(store, mem, v).to_string())
    };
    // Chrome 159 asks the sandbox as the element comes and of no header, where the standard asks as the refresh comes due.
    let is_one = get("http-equiv").is_some_and(|word| word.eq_ignore_ascii_case("refresh"))
        && frames::flags(interpreter, mem).acts_alone();
    if let Some(content) = get("content").filter(|_| is_one) {
        plan(interpreter, mem, &content);
    }
}

/// What the header of the reply says that the document of a frame was made of.
pub fn of_reply(interpreter: &mut Interpreter<'_>, mem: &mut Mem, r: Ref<Response>) {
    let headers = body::headers(mem, r);
    if let Some(value) = Headers::get(interpreter.store, mem, headers, "refresh") {
        let value = text::whole(interpreter.store, mem, value).to_string();
        plan(interpreter, mem, &value);
    }
}

/// The "shared declarative refresh steps": the first that says an address is the one that comes.
pub fn plan(interpreter: &mut Interpreter<'_>, mem: &mut Mem, given: &str) {
    let window = window::window(interpreter, mem);
    if mem.get(window).refresh != Value::HOLE {
        return;
    }
    let Some((seconds, address)) = read(given) else {
        return;
    };
    let address = match address {
        None => window::visited_value(interpreter, mem, "location.href"),
        Some(address) => {
            let given = text::of_str(mem, address);
            let document = mem.get(window).document;
            match address::resolve(interpreter, mem, document, given) {
                Resolved::Is(address) => address,
                Resolved::Bad => return,
            }
        }
    };
    let whole = text::whole(interpreter.store, mem, address).to_string();
    if whole.starts_with("javascript:") {
        return;
    }
    let cells = List::default().extend(mem, [Value::number(seconds * 1000.0), address]);
    let row = Row::value(Row::of(mem, cells));
    mem.edit(window).refresh = row;
    if tasks::is_loaded(interpreter, mem) {
        loaded(interpreter, mem);
    }
}

/// What is planned does not come.
pub fn is_canceled(interpreter: &Interpreter<'_>, mem: &mut Mem) {
    let window = window::window(interpreter, mem);
    if mem.get(window).refresh != Value::HOLE {
        mem.edit(window).refresh = Value::TRUE;
    }
    tasks::drops(interpreter, mem, web(interpreter.store).refresh);
}

/// How many seconds the text says, and the address behind them if there is one.
fn read(given: &str) -> Option<(f64, Option<&str>)> {
    let is_space = |c: char| matches!(c, '\t' | '\n' | '\x0C' | '\r' | ' ');
    let given = given.trim_start_matches(is_space);
    let end = given
        .find(|c: char| !c.is_ascii_digit())
        .unwrap_or(given.len());
    let (digits, rest) = given.split_at(end);
    if digits.is_empty() && !rest.starts_with('.') {
        return None;
    }
    let seconds = digits.parse().unwrap_or(0.0);
    let rest = rest.trim_start_matches(|c: char| c.is_ascii_digit() || c == '.');
    if rest.is_empty() {
        return Some((seconds, None));
    }
    if !rest.starts_with(|c| matches!(c, ';' | ',') || is_space(c)) {
        return None;
    }
    let rest = rest.trim_start_matches(is_space);
    let rest = rest.strip_prefix([';', ',']).unwrap_or(rest);
    let whole = rest.trim_start_matches(is_space);
    if whole.is_empty() {
        return Some((seconds, None));
    }
    // "url" and its equals sign may lack, but where a part of them stands the whole is an address.
    let word = whole
        .get(..3)
        .filter(|word| word.eq_ignore_ascii_case("url"));
    let named = word.and_then(|_| whole[3..].trim_start_matches(is_space).strip_prefix('='));
    let begins = whole.starts_with(['u', 'U']);
    let address = match named {
        Some(rest) => rest.trim_start_matches(is_space),
        None if begins => return Some((seconds, Some(whole))),
        None => whole,
    };
    let quote = address.chars().next().filter(|c| matches!(c, '\'' | '"'));
    Some((
        seconds,
        Some(match quote {
            Some(quote) => address[1..].split(quote).next().expect("a first part"),
            None => address,
        }),
    ))
}

/// The document is loaded: the seconds of what was planned begin.
pub fn loaded(interpreter: &mut Interpreter<'_>, mem: &mut Mem) {
    let window = window::window(interpreter, mem);
    let planned = mem.get(window).refresh;
    let Some(row) = planned.as_handle::<{ renderer_js::object::tag::STATE }, Row>() else {
        return;
    };
    let cells = *mem.get(row).cells;
    let get = |i| cells.get(mem, i).expect("a delay and an address");
    let (delay, address) = (get(0).as_number().expect("milliseconds"), get(1));
    mem.edit(window).refresh = Value::TRUE;
    let machine = web(interpreter.store).refresh;
    tasks::queue_later(interpreter, mem, machine, [address, Value::TRUE], delay);
}

/// A document of another renderer has the page's own go to a fragment of itself.
pub fn moves(interpreter: &Interpreter<'_>, mem: &mut Mem, address: &str, replaces: bool) {
    let address = Value::name(interpreter.store.name(address).0);
    let machine = web(interpreter.store).refresh;
    tasks::queue(
        interpreter,
        mem,
        machine,
        [address, Value::boolean(replaces)],
    );
}

/// The refresh "has come due", to the address in `A`, or what `moves` was told. `B`: whether the entry takes the place of the one that is.
pub fn refresh(s: &mut Step<'_, '_>) -> Next {
    let to = s.at(A);
    let aim = Aim {
        replaces: s.at(B) == Value::TRUE,
        ..Aim::default()
    };
    history::follow(s, to, aim, (Value::NULL, false))
}

/// Whether the element is a meta of HTML.
pub fn is_meta(mem: &Mem, r: Ref<Node>) -> bool {
    mem.get(r).name() == QName::html(Name::META)
}

#[cfg(test)]
mod tests {
    use super::read;

    /// The steps of the algorithm, one text for each way through it.
    #[test]
    fn a_text_says_seconds_and_an_address() {
        for (text, expected) in [
            ("5", Some((5.0, None))),
            (" 5.5.5 ", Some((5.0, None))),
            (".5", Some((0.0, None))),
            ("x", None),
            ("", None),
            ("5x", None),
            ("0;url=a", Some((0.0, Some("a")))),
            ("0; URL = 'a b' c", Some((0.0, Some("a b")))),
            ("0,\"a\"b", Some((0.0, Some("a")))),
            ("0 a", Some((0.0, Some("a")))),
            ("0;", Some((0.0, None))),
            ("0;u", Some((0.0, Some("u")))),
            ("0;ur=a", Some((0.0, Some("ur=a")))),
            ("0;url a", Some((0.0, Some("url a")))),
            ("0;url=", Some((0.0, Some("")))),
        ] {
            assert_eq!(read(text), expected, "{text}");
        }
    }
}
