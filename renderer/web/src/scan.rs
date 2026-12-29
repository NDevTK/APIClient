//! HTML §13.2.8 Speculative HTML parsing: what markup asks for is asked as soon as it comes, before the parser is there and whatever
//! holds that up. The element that asks for it later takes the answer of the request that is out (`request::ask`).
//!
//! Chrome 159 reads each piece of a document ahead before a script in it runs. It asks for scripts, images and style sheets, and
//! leaves out images that are lazy, scripts that it would not run, and what lies in a template or a comment.
//!
//! Residual. Not covered: what a script writes is not read ahead. The next diff builds: a reader ahead of what `document.write` gives.
//! Absence shows as: of a page whose script writes others, those behind the first are asked for one by one.

use crate::address::{self, Resolved};
use crate::document;
use crate::links;
use crate::referrer;
use crate::request::{self, Ahead, How, Use};
use crate::script::{self, Sort};
use crate::security_policy;
use crate::sheets;
use crate::source_set;
use crate::tasks;
use crate::window;
use csp::mixed_content::Mixed;
use encoding::Encoding;
use renderer_dom::node::{self, Node};
use renderer_dom::{QName, Tree, attributes};
use renderer_heap::{Mem, Ref, Value};
use renderer_html::{Parser, Start};
use renderer_idl::Home;
use renderer_js::interpret::Interpreter;
use renderer_js::store::Name;
use renderer_js::text;

/// Gives the parser of the page's document one that reads ahead of it, with a document of the same address.
pub fn begin(interpreter: &Interpreter<'_>, mem: &mut Mem, parser: Ref<Parser>, start: Start) {
    let document = node::document(mem, Home::HTMLDocument, interpreter.realm);
    let address = window::visited_value(interpreter, mem, "location.href");
    node::set_address(mem, document, address);
    let scout = Parser::new(mem, Start { document, ..start });
    Parser::looks_ahead(mem, parser, scout);
    let all = tasks::of(interpreter, mem);
    let of = mem.edit(all);
    (of.scouted, of.scouted_base) = (document, address);
}

/// The input is read: the document that was made of it goes.
pub fn end(interpreter: &Interpreter<'_>, mem: &mut Mem, parser: Ref<Parser>) {
    Parser::looks_no_more(mem, parser);
    let all = tasks::of(interpreter, mem);
    let of = mem.edit(all);
    (of.scouted, of.scouted_base) = (Ref::NONE, Value::HOLE);
    of.scouted_policy = 0;
}

/// "Speculative fetch" for the elements that were made ahead, in their order.
pub fn found(interpreter: &mut Interpreter<'_>, mem: &mut Mem, made: Vec<Ref<Node>>) {
    let all = tasks::of(interpreter, mem);
    let document = mem.get(all).scouted;
    // What lies in a template is of another document.
    for r in made
        .into_iter()
        .filter(|r| mem.get(*r).owner() == document)
        .collect::<Vec<_>>()
    {
        let given = mem.get(all).scouted_base;

        if mem.get(r).name() == QName::html(Name::BASE) {
            let href = attributes::get(mem, r, QName::plain(interpreter.store.name("href")));
            // The first one counts.
            if let Some(href) =
                href.filter(|_| given == window::visited_value(interpreter, mem, "location.href"))
                && let Resolved::Is(to) =
                    address::resolve_with(interpreter, mem, (given, Encoding::UTF_8), href)
            {
                mem.edit(all).scouted_base = to;
            }
            continue;
        }
        if mem.get(r).name() == QName::html(Name::META) {
            let policy = referrer::stated(interpreter, mem, r);
            if policy != 0 {
                mem.edit(all).scouted_policy = policy as u8;
            }
            continue;
        }
        if sheets::is_style(mem, r) {
            imported(interpreter, mem, r, given);
            continue;
        }
        let Some((purpose, src, how)) = wanted(interpreter, mem, r) else {
            continue;
        };
        let encoding = node::encoding(mem, window::document(interpreter, mem));
        if let Resolved::Is(to) = address::resolve_with(interpreter, mem, (given, encoding), src) {
            let is_image = purpose == Use::Image && !source_set::is_used(interpreter, mem, r);
            if security_policy::becomes(interpreter, mem, to, is_image) == Mixed::Blocked {
                continue;
            }
            let integrity = QName::plain(interpreter.store.name("integrity"));
            let integrity = attributes::get(mem, r, integrity).filter(|_| purpose != Use::Image);
            let integrity = integrity.unwrap_or(Value::name(Name::EMPTY.0));
            let nonce = security_policy::nonce_of(interpreter, mem, r).unwrap_or(Value::HOLE);
            let policy =
                referrer::ahead(interpreter, mem, r, u16::from(mem.get(all).scouted_policy));
            let given = ([integrity, nonce, policy], true);
            let out = request::ask_ahead(interpreter, mem, purpose, to, how, given);
            if let Some(out) = out {
                let what = is_for(interpreter, mem, r, purpose);
                request::is_ahead_for(mem, out, what);
            }
        }
    }
}

fn is_for(interpreter: &Interpreter<'_>, mem: &Mem, r: Ref<Node>, purpose: Use) -> Ahead {
    let has = |name| {
        let name = QName::plain(interpreter.store.name(name));
        attributes::get(mem, r, name).is_some()
    };
    let of = mem.get(r);
    if links::may_load(mem, r) {
        let is_first = document::body(mem, of.owner()).is_none();
        return match purpose.is_style() && is_first {
            true => Ahead::BlockingLink,
            false => Ahead::Link,
        };
    }
    match purpose == Use::Async && !has("async") && !has("defer") {
        true => Ahead::BlockingScript,
        false => Ahead::Other,
    }
}

/// The sheets that a style element imports. One that has media or a layer Chrome 159 asks for behind the element, and not ahead.
fn imported(interpreter: &mut Interpreter<'_>, mem: &mut Mem, r: Ref<Node>, given: Value) {
    let Some([own, ..]) = sheets::own(interpreter, mem, r) else {
        return;
    };
    let own = text::whole(interpreter.store, mem, own);
    let sheet = sheets::parsed(interpreter, &own, false);
    let empty = Value::name(Name::EMPTY.0);
    for import in &sheet.imports {
        if !import.is_supported || import.layer.is_some() || !import.media.text().is_empty() {
            continue;
        }
        let address = text::of_units(mem, &import.address.units().collect::<Vec<u16>>());
        let base = (given, Encoding::UTF_8);
        if let Resolved::Is(to) = address::resolve_with(interpreter, mem, base, address) {
            let how = How::of_element(None);
            let meta = mem.get(tasks::of(interpreter, mem)).scouted_policy;
            let policy = referrer::ahead(interpreter, mem, r, u16::from(meta));
            let given = ([empty, Value::HOLE, policy], true);
            request::ask_ahead(interpreter, mem, Use::Import, to, how, given);
        }
    }
}

/// What the element would ask for, if a script before it does nothing.
fn wanted(interpreter: &Interpreter<'_>, mem: &mut Mem, r: Ref<Node>) -> Option<(Use, Value, How)> {
    let store = interpreter.store;
    let get = |mem: &Mem, name| attributes::get(mem, r, QName::plain(store.name(name)));
    let word = |mem: &Mem, name| get(mem, name).map(|v| script::trimmed(store, mem, v));
    let crossorigin = word(mem, "crossorigin");
    if mem.get(r).name() == QName::html(Name::IMG) {
        let is_lazy = word(mem, "loading").is_some_and(|word| word == "lazy");
        let src = source_set::select(interpreter, mem, r, None).address;
        if src == Value::HOLE || script::trimmed(store, mem, src).is_empty() {
            return None;
        }
        return (!is_lazy).then(|| (Use::Image, src, How::of_element(crossorigin.as_deref())));
    }
    let of_media = match mem.get(r).name() {
        name if name == QName::html(Name::VIDEO) => Some("poster"),
        name if name == QName::html(Name::INPUT) => {
            word(mem, "type").and_then(|kind| (kind == "image").then_some("src"))
        }
        _ => None,
    };
    if let Some(name) = of_media {
        let src = get(mem, name)?;
        let is_one = !script::trimmed(store, mem, src).is_empty();
        return is_one.then(|| (Use::Image, src, How::of_element(crossorigin.as_deref())));
    }
    if mem.get(r).name() == QName::svg(Name::IMAGE) {
        let src = script::source_of(store, mem, r)?;
        return (text::len(store, mem, src) > 0)
            .then(|| (Use::Image, src, How::of_element(crossorigin.as_deref())));
    }
    if links::may_load(mem, r) {
        let of = links::ahead(interpreter, mem, r)?;
        return Some((of.purpose, of.href, of.how));
    }
    let is_script =
        [QName::html(Name::SCRIPT), QName::svg(Name::SCRIPT)].contains(&mem.get(r).name());
    let src = script::source_of(store, mem, r).filter(|_| is_script)?;
    if text::len(store, mem, src) == 0 {
        return None;
    }
    match script::sort_of(store, mem, r) {
        Sort::Classic if get(mem, "nomodule").is_none() => {
            Some((Use::Async, src, How::of_element(crossorigin.as_deref())))
        }
        Sort::Module => {
            let how = How::of_element(Some(crossorigin.as_deref().unwrap_or("")));
            Some((Use::Module, src, how))
        }
        _ => None,
    }
}
