//! What a script element is: HTML §4.12.1.1 Processing model, "prepare the script element", up to where its text is fetched or
//! run.

use renderer_dom::{Node, QName, attributes};
use renderer_heap::{Mem, Ref};
use renderer_js::store::Store;
use renderer_js::text;

/// WHATWG MIME Sniffing §4.6 MIME type groups: the essences of a JavaScript MIME type.
const SCRIPTS: [&str; 16] = [
    "application/ecmascript",
    "application/javascript",
    "application/x-ecmascript",
    "application/x-javascript",
    "text/ecmascript",
    "text/javascript",
    "text/javascript1.0",
    "text/javascript1.1",
    "text/javascript1.2",
    "text/javascript1.3",
    "text/javascript1.4",
    "text/javascript1.5",
    "text/jscript",
    "text/livescript",
    "text/x-ecmascript",
    "text/x-javascript",
];

/// Whether the text that a script element holds is a classic script that runs.
///
/// Residual: a module and an import map are not told from data, and one with a `src` is not fetched. The diff that fetches
/// scripts gives the kind; until then what such a script would do is missing from the page.
pub(crate) fn is_classic_inline(store: &Store, mem: &Mem, element: Ref<Node>) -> bool {
    let get = |name: &str| {
        let value = attributes::get(mem, element, QName::plain(store.name(name)))?;
        Some(text::whole(store, mem, value).to_string())
    };
    let kind = match (get("type"), get("language")) {
        (Some(kind), _) if kind.is_empty() => SCRIPTS[5].to_owned(),
        (Some(kind), _) => {
            let space = |c: char| matches!(c, '\t' | '\n' | '\x0C' | '\r' | ' ');
            kind.trim_matches(space).to_owned()
        }
        (None, Some(language)) if !language.is_empty() => format!("text/{language}"),
        (None, _) => SCRIPTS[5].to_owned(),
    };
    let for_load = match (get("for"), get("event")) {
        (Some(object), Some(event)) => {
            let space = |c: char| matches!(c, '\t' | '\n' | '\x0C' | '\r' | ' ');
            let event = event.trim_matches(space).to_ascii_lowercase();
            object.trim_matches(space).eq_ignore_ascii_case("window")
                && matches!(&event[..], "onload" | "onload()")
        }
        _ => true,
    };
    SCRIPTS
        .iter()
        .any(|script| kind.eq_ignore_ascii_case(script))
        && get("nomodule").is_none()
        && for_load
        && get("src").is_none()
}
