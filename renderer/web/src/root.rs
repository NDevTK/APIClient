//! A tree of documents of this renderer, whose outermost container, if it has any, is in another one: what each of them knows of what is around
//! that. Their windows are those of HTML §7.2.1.3 "cross-origin objects", and §7.1.5 Sandboxing says what the documents may do.
//!
//! All documents of one origin in a page are in one renderer (§8.1.2 "agent clusters"), so that has a root for each that no document of its own
//! contains.

use crate::caches::Caches;
use crate::cookie::Cookies;
use crate::frames::{self, Frame};
use crate::indexed_db::Factory;
use crate::storage::Area;
use crate::window::{self, Site};
pub use csp::permissions::Inherited;
pub use csp::sandbox::Flags;
use renderer_heap::{List, Mem, Ref, Value, record};
use renderer_js::interpret::Interpreter;
use renderer_js::object::{Row, tag};
use renderer_js::text;
use url::Url;

/// What is around a document, as who gives it to the renderer says it.
#[derive(Clone, Copy, Debug, Default)]
pub struct Around<'a> {
    /// The origins of the documents around it, the innermost first.
    pub origins: &'a [&'a str],
    /// The numbers of their windows, in the same order: see `others`.
    pub windows: &'a [u32],
    /// What the sandboxes around it forbid, all together.
    pub sandbox: Flags,
    /// "Fallback base URL", or nothing where that is the document's address.
    pub base: &'a str,
    /// The origin that 'self' is in the policies that it has from the document around it, or nothing.
    pub own: &'a str,
    /// See `csp::permissions`: what they withhold from it.
    pub withheld: Inherited,
    /// Whether it, or a document around it, is of another site than the outermost.
    pub is_cross_site: bool,
    /// See `opens_alone`.
    pub opens_alone: bool,
    /// The site of the outermost, as a scheme and a host.
    pub site: &'a str,
}

record! {
    pub struct Root = 157 {
        /// 1 where its origin is no one else's by a sandbox, and 2 where `opens_alone`.
        flags: u16,
        /// 1 where it, or a document around it, is of another site than the outermost.
        is_cross_site: u32,
        /// Its navigable.
        pub frame: Ref<Frame>,
        pub partition: Ref<Partition>,
        /// The texts of the origins around it.
        origins: Ref<Row>,
        /// How an origin that is no one else's is written, and the base URL or a hole.
        null: Value,
        base: Value,
        /// `Around::site`, or a hole.
        site: Value,
    }
}

record! {
    /// What the documents of one origin keep together where they are in the same way within pages: Storage §4.4 "storage key", which in Chrome 159
    /// tells one of the outermost site from one that a document of another site is around, and these by the outermost site. What
    /// lies in it is made when it is first asked for.
    pub struct Partition = 159 {
        gap: u16,
        /// The greatest number of a `service_workers::Done::Has` that came to one of its realms.
        pub answered: u32,
        /// The site of the outermost documents around those of another site, or nothing for one that no document of another site is around.
        around: Value,
        /// Its `localStorage`, once one was made.
        pub local: Ref<Area>,
        /// Its `sessionStorage` in each tab: the `Frame` of the tab's own window, and the `Area` behind that.
        pub sessions: List<Value>,
        pub cookies: Ref<Cookies>,
        /// See `locks`: a `Row` of the requests.
        pub locks: Ref<Row>,
        /// The channels of `broadcast` that are open.
        pub channels: List<Value>,
        /// Those of `service_workers`, one of each realm that has one.
        pub containers: List<Value>,
        pub caches: Ref<Caches>,
        /// See `indexed_db`.
        pub databases: Ref<Factory>,
    }
}

/// The new document whose realm runs is the outermost of such a tree. `around`: what is around it, or none where that is nothing. `stated`: what its
/// own policies forbid it, by §7.1.5 "CSP-derived sandboxing flags". Before anything of it runs.
pub fn begin(
    interpreter: &Interpreter<'_>,
    mem: &mut Mem,
    around: Option<&Around<'_>>,
    stated: Flags,
) {
    let store = interpreter.store;
    let around = around.copied().unwrap_or_default();
    let origins = around.origins.iter();
    let origins: Vec<Value> = origins.map(|of| Value::name(store.name(of).0)).collect();
    let origins = List::default().extend(mem, origins);
    let origins = Row::of(mem, origins);
    let (site, own) = (
        window::site(interpreter, mem),
        window::window(interpreter, mem),
    );
    let key = if around.is_cross_site {
        around.site
    } else {
        ""
    };
    let key = Value::name(store.name(key).0);
    let mut known = partitions(mem, site).into_iter();
    let known = known.find(|of| mem.get(*of).around == key);
    let partition = known.unwrap_or_else(|| {
        let (new, of) = mem.make::<Partition>(0);
        of.around = key;
        let all = std::mem::take(&mut mem.edit(site).partitions);
        let all = all.push(mem, Value::handle::<{ tag::STATE }, _>(new));
        mem.edit(site).partitions = all;
        new
    });
    let flags = around.sandbox.with(stated);
    let frame = mem.get(own).frame;
    let name = |of| match of {
        "" => Value::HOLE,
        of => Value::name(store.name(of).0),
    };
    let (r, new) = mem.make::<Root>(0);
    new.flags = u16::from(flags.is_alone()) | u16::from(around.opens_alone) << 1;
    new.is_cross_site = around.is_cross_site.into();
    (new.frame, new.partition) = (frame, partition);
    (new.origins, new.null) = (origins, name("null"));
    (new.base, new.site) = (name(around.base), name(around.site));
    mem.edit(own).root = r;
    frames::keeps(interpreter, mem, flags);
}

pub fn partitions(mem: &Mem, site: Ref<Site>) -> Vec<Ref<Partition>> {
    let of = |v: Value| v.as_handle::<{ tag::STATE }, _>().expect("a partition");
    mem.get(site).partitions.iter(mem).map(of).collect()
}

/// That of the realm that runs.
pub fn own(interpreter: &Interpreter<'_>, mem: &Mem) -> Ref<Root> {
    mem.get(window::window(interpreter, mem)).root
}

fn of<'m>(interpreter: &Interpreter<'_>, mem: &'m Mem) -> &'m Root {
    mem.get(mem.get(window::window(interpreter, mem)).root)
}

/// HTML §7.3.1.7 "The rules for choosing a navigable": whether the document whose realm runs opens windows as if by `noopener` and without a name,
/// for the opener policy of the page around it.
pub fn opens_alone(interpreter: &Interpreter<'_>, mem: &Mem) -> bool {
    of(interpreter, mem).flags & 2 != 0
}

/// What the document whose realm runs keeps with others.
pub fn partition(interpreter: &Interpreter<'_>, mem: &Mem) -> Ref<Partition> {
    of(interpreter, mem).partition
}

/// The origin of the documents of this tree, where a sandbox says it.
pub fn origin(mem: &Mem, root: Ref<Root>) -> Option<Value> {
    let of = mem.get(root);
    (of.flags & 1 != 0).then_some(of.null)
}

pub fn base(interpreter: &Interpreter<'_>, mem: &Mem) -> Option<Value> {
    let base = of(interpreter, mem).base;
    (base != Value::HOLE).then_some(base)
}

pub fn is_cross_site(interpreter: &Interpreter<'_>, mem: &Mem) -> bool {
    of(interpreter, mem).is_cross_site != 0
}

/// Whether the address is of the site of the outermost document, where another renderer has that. Of a site that is a public suffix itself more
/// is said to be than is: who runs the page judges it again.
pub fn is_of_site(interpreter: &Interpreter<'_>, mem: &Mem, address: &str) -> bool {
    let site = match of(interpreter, mem).site {
        Value::HOLE => return false,
        site => text::whole(interpreter.store, mem, site).to_string(),
    };
    let (Some(url), Some((scheme, host))) = (Url::parse(address, None), site.split_once("://"))
    else {
        return false;
    };
    let below = |own: &str| own.strip_suffix(host).is_some_and(|own| own.ends_with('.'));
    let is_its = |own: &str| own == host || below(own);
    url.scheme() == scheme && url.host_str().is_some_and(is_its)
}

/// §7.2.4 `location.ancestorOrigins` of the outermost document of this tree.
pub fn origins(interpreter: &Interpreter<'_>, mem: &Mem) -> Vec<Value> {
    let origins = *mem.get(of(interpreter, mem).origins).cells;
    origins.iter(mem).collect()
}

/// The message of the SecurityError for what a document without an origin of its own does not have. `what`: that in Chrome's words.
pub fn refuses(interpreter: &Interpreter<'_>, mem: &Mem, what: &str) -> Option<String> {
    if of(interpreter, mem).flags & 1 != 0 {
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
