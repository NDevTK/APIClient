//! What a page that a frame of another renderer shows knows of the documents around it: their windows, by HTML §7.2.1.3 "cross-origin
//! objects", their origins, and what HTML §7.1.5 Sandboxing leaves it.

use crate::frames::{self, Frame};
use crate::others::{self, Became};
use crate::window;
use csp::sandbox::Flags;
use renderer_heap::{List, Mem, Ref, Value, record};
use renderer_js::interpret::Interpreter;
use renderer_js::object::Row;
use renderer_js::text;
use url::Url;

/// The same as who gives the page to the renderer says it.
#[derive(Clone, Copy, Debug)]
pub struct Around<'a> {
    /// The origins of the documents around it, the innermost first.
    pub origins: &'a [&'a str],
    /// The numbers of their windows, in the same order: see `others`.
    pub windows: &'a [u32],
    /// The other windows of the page, each as it is there.
    pub others: &'a [Became],
    /// The words that all sandboxes around it allow, or none where it is in none.
    pub sandbox: Option<&'a str>,
    /// "Fallback base URL", or nothing where that is the document's address.
    pub base: &'a str,
    /// The origin that 'self' is in the policies that it has from the document around it, or nothing.
    pub own: &'a str,
    /// Whether it, or a document around it, is of another site than the outermost.
    pub is_cross_site: bool,
    /// The site of the outermost, as a scheme and a host.
    pub site: &'a str,
}

record! {
    pub struct Outside = 157 {
        /// 1 where its origin is no one else's by a sandbox.
        is_alone: u16,
        is_cross_site: u32,
        /// The navigable whose document has its container.
        frame: Ref<Frame>,
        /// The texts of the origins.
        origins: Ref<Row>,
        /// How an origin that is no one else's is written, and the base URL or a hole.
        null: Value,
        base: Value,
        /// `Around::site`.
        site: Value,
    }
}

/// Says what is around the page. Before anything of it runs.
pub fn begin(interpreter: &mut Interpreter<'_>, mem: &mut Mem, around: &Around<'_>) {
    let store = interpreter.store;
    let origins = around.origins.iter();
    let origins: Vec<Value> = origins.map(|of| Value::name(store.name(of).0)).collect();
    let frame = others::begin(interpreter, mem, around.windows);
    let origins = List::default().extend(mem, origins);
    let origins = Row::of(mem, origins);
    let flags = Flags::of(around.sandbox);
    let (r, new) = mem.make::<Outside>(0);
    new.is_alone = flags.is_alone().into();
    (new.is_cross_site, new.frame) = (around.is_cross_site.into(), frame);
    (new.origins, new.null) = (origins, Value::name(store.name("null").0));
    new.base = match around.base {
        "" => Value::HOLE,
        base => Value::name(store.name(base).0),
    };
    new.site = Value::name(store.name(around.site).0);
    let site = window::site(interpreter, mem);
    // Who runs the page says which window has the focus.
    let of = mem.edit(site);
    (of.outside, of.focus) = (r, Ref::NONE);
    for of in around.others {
        others::changed(interpreter, mem, of);
    }
    frames::keeps(interpreter, mem, flags);
}

fn of<'m>(interpreter: &Interpreter<'_>, mem: &'m Mem) -> Option<&'m Outside> {
    let outside = mem.get(window::site(interpreter, mem)).outside;
    outside.some().map(|outside| mem.get(outside))
}

/// The navigable around the page, if a frame shows it.
pub fn frame(interpreter: &Interpreter<'_>, mem: &Mem) -> Option<Ref<Frame>> {
    of(interpreter, mem).and_then(|of| of.frame.some())
}

/// The origin of the windows of this site, where a sandbox says it.
pub fn origin(mem: &Mem, outside: Ref<Outside>) -> Option<Value> {
    let of = mem.get(outside.some()?);
    (of.is_alone != 0).then_some(of.null)
}

pub fn base(interpreter: &Interpreter<'_>, mem: &Mem) -> Option<Value> {
    let base = of(interpreter, mem)?.base;
    (base != Value::HOLE).then_some(base)
}

pub fn is_cross_site(interpreter: &Interpreter<'_>, mem: &Mem) -> bool {
    of(interpreter, mem).is_some_and(|of| of.is_cross_site != 0)
}

/// Whether the address is of the site of the outermost document, where another renderer has that. Of a site that is a public suffix itself more
/// is said to be than is: who runs the page judges it again.
pub fn is_of_site(interpreter: &Interpreter<'_>, mem: &Mem, address: &str) -> bool {
    let Some(of) = of(interpreter, mem) else {
        return false;
    };
    let site = text::whole(interpreter.store, mem, of.site).to_string();
    let (Some(url), Some((scheme, host))) = (Url::parse(address, None), site.split_once("://"))
    else {
        return false;
    };
    let below = |own: &str| own.strip_suffix(host).is_some_and(|own| own.ends_with('.'));
    let is_its = |own: &str| own == host || below(own);
    url.scheme() == scheme && url.host_str().is_some_and(is_its)
}

/// §7.2.4 `location.ancestorOrigins` of the page's own document.
pub fn origins(interpreter: &Interpreter<'_>, mem: &Mem) -> Vec<Value> {
    let origins = of(interpreter, mem).map(|of| mem.get(of.origins).cells);
    origins.map_or(Vec::new(), |of| of.iter(mem).collect())
}

/// The message of the SecurityError for what a document without an origin of its own does not have. `what`: that in Chrome's words.
pub fn refuses(interpreter: &Interpreter<'_>, mem: &Mem, what: &str) -> Option<String> {
    let is_alone = of(interpreter, mem).is_some_and(|of| of.is_alone != 0);
    if is_alone {
        return Some(
            "The document is sandboxed and lacks the 'allow-same-origin' flag.".to_owned(),
        );
    }
    let is_data = window::principal_part(interpreter, mem, "location.protocol") == "data:";
    is_data.then(|| format!("{what} disabled inside 'data:' URLs."))
}

/// Whether the origin of the realm that runs is one that others have too.
pub fn has_origin(interpreter: &Interpreter<'_>, mem: &Mem) -> bool {
    let origin = window::origin(interpreter, mem);
    text::whole(interpreter.store, mem, origin).to_string() != "null"
}
