//! Content Security Policy Level 3 §2.2 "Policies" of a document: the policies of its `policy container` (HTML §7.1.7), which its response,
//! a `meta` element and the document that it comes from state. What they say is `csp`'s to read.
//!
//! Residual. Not covered: that a policy blocks anything, so a finding says which there were. The next diff builds: the checks of §4 where a
//! script, a style, an address or a request is about to be used, and the violations. Absence shows as: a script that runs in spite of a policy
//! with `script-src 'none'`.

use crate::headers::Headers;
use crate::window;
use csp::Policy as Parsed;
use renderer_dom::node::Node;
use renderer_dom::{QName, Tree, attributes};
use renderer_heap::{Mem, Ref, Value, record};
use renderer_js::interpret::Interpreter;
use renderer_js::object::tag;
use renderer_js::store::Store;
use renderer_js::text;

record! {
    /// §2.2 "content security policy object".
    pub struct Policy = 150 {
        /// Its "disposition": 1 for "enforce", 0 for "report".
        pub is_enforced: u16,
        /// Its "source": 1 where a `meta` element states it.
        pub is_meta: u32,
        /// As it was stated, without the space around it.
        pub text: Value,
        /// Its "self-origin", serialized.
        pub own: Value,
    }
}

/// The names of the headers, each with whether what it states is enforced, in the order of §2.2.2 "Parse a response's CSPs".
pub const HEADERS: [(&str, bool); 2] = [
    ("content-security-policy", true),
    ("content-security-policy-report-only", false),
];

fn at(v: Value) -> Ref<Policy> {
    v.as_handle::<{ tag::STATE }, _>()
        .expect("a list of policies")
}

/// The window's document has these too, one header after the other.
pub fn state(interpreter: &Interpreter<'_>, mem: &mut Mem, headers: &[(bool, &str)]) {
    for (is_enforced, header) in headers {
        let all = csp::split(header).filter(|text| Parsed::parse(text).is_some());
        for text in all {
            add(interpreter, mem, text, (*is_enforced, false));
        }
    }
}

/// The same of a response's.
pub fn of_reply(interpreter: &Interpreter<'_>, mem: &mut Mem, headers: Ref<Headers>) {
    for (name, is_enforced) in HEADERS {
        if let Some(value) = Headers::get(interpreter.store, mem, headers, name) {
            let value = text::whole(interpreter.store, mem, value).to_string();
            state(interpreter, mem, &[(is_enforced, &value)]);
        }
    }
}

fn add(
    interpreter: &Interpreter<'_>,
    mem: &mut Mem,
    text: &str,
    (is_enforced, is_meta): (bool, bool),
) {
    let own = window::origin(interpreter, mem);
    let (r, new) = mem.make::<Policy>(0);
    (new.is_enforced, new.is_meta) = (is_enforced.into(), is_meta.into());
    new.text = Value::name(interpreter.store.name(text).0);
    new.own = own;
    let window = window::window(interpreter, mem);
    let all = mem.get(window).policies;
    let all = all.extend(mem, [Value::handle::<{ tag::STATE }, _>(r)]);
    mem.edit(window).policies = all;
}

/// HTML §4.2.5.3 Pragma directives, the "Content security policy state": a meta element came into the window's document, or an attribute of
/// it changed there, which Chrome 159 takes for another policy.
pub fn meta(interpreter: &Interpreter<'_>, mem: &mut Mem, r: Ref<Node>) {
    let store: &Store = interpreter.store;
    let get = |name| {
        let v = attributes::get(mem, r, QName::plain(store.name(name)))?;
        Some(text::whole(store, mem, v).to_string())
    };
    let is_one = |word: String| word.eq_ignore_ascii_case(HEADERS[0].0);
    if !get("http-equiv").is_some_and(is_one) || !is_in_head(interpreter, mem, r) {
        return;
    }
    let content = get("content").unwrap_or_default();
    for text in csp::split(&content).filter(|text| Parsed::of_meta(text).is_some()) {
        add(interpreter, mem, text, (true, true));
    }
}

fn is_in_head(interpreter: &Interpreter<'_>, mem: &Mem, r: Ref<Node>) -> bool {
    let document = window::document(interpreter, mem);
    let head = crate::document::head(mem, document);
    std::iter::successors(Some(r), |r| mem.get(*r).parent().some()).any(|r| r == head)
}

/// The texts of the window's policies that are enforced and forbid something that a document does.
pub fn narrowing(interpreter: &Interpreter<'_>, mem: &Mem) -> Vec<String> {
    let all = mem.get(window::window(interpreter, mem)).policies;
    let all = all.iter(mem).map(|v| mem.get(at(v)));
    let of = all.filter(|of| of.is_enforced != 0).map(|of| {
        let text = text::whole(interpreter.store, mem, of.text).to_string();
        let parsed = match of.is_meta {
            0 => Parsed::parse(&text),
            _ => Parsed::of_meta(&text),
        };
        (text, parsed.expect("it was one as it was stated"))
    });
    let of = of.filter(|(_, parsed)| parsed.restricts());
    of.map(|(text, _)| text).collect()
}
