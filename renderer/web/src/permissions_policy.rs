//! Permissions Policy §4.2 Policies: what the document of a window may use, and §9.1 Introspection from script. `csp::permissions` has the
//! algorithms, by which the zone judges for itself what a document of its record may use.
//!
//! Residual. Not covered: what keeps to a policy beside the clipboard: a synchronous XMLHttpRequest (`sync-xhr`), the event `unload`, media that
//! play by themselves (`autoplay`), `getGamepads()`. The next diff builds: the question to `own` in each. Absence shows as: a frame without `allow`
//! that does one of these where Chrome refuses it.

use crate::address::{self, Resolved};
use crate::body::{self, Response};
use crate::frames::{self, Frame};
use crate::given::{Given, GivenText};
use crate::headers::Headers;
use crate::member::{Built, does};
use crate::script::attribute_of;
use crate::{platform, window};
use csp::permissions::{Attributes, Feature, Inherited, Policy, To};
use csp::sandbox::Flags;
use renderer_dom::Tree;
use renderer_dom::node::{self, Node};
use renderer_heap::{List, Mem, Ref, Value};
use renderer_idl::Home;
use renderer_js::builtins::{Call, Stop};
use renderer_js::interpret::Interpreter;
use renderer_js::object::ObjectValue;
use renderer_js::store::Store;
use renderer_js::text;
use url::Url;

/// The document whose realm runs has these from the one around it, and its response this header, or nothing.
pub fn begin(
    interpreter: &Interpreter<'_>,
    mem: &mut Mem,
    withheld: Inherited,
    header: Option<&str>,
) {
    let header = header.map_or(Value::HOLE, |header| {
        Value::name(interpreter.store.name(header).0)
    });
    let own = frames::current(interpreter, mem);
    let of = mem.edit(own);
    (of.withheld, of.permissions) = (withheld.parts(), header);
}

/// The document whose realm runs is one that the frame shows, from this response or from none: what its container hands down is taken once, as
/// it comes. To the window of a tab nobody hands anything down.
pub fn of_frame(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    frame: Ref<Frame>,
    reply: Option<Ref<Response>>,
) {
    let element = mem.get(frame).element;
    let is_alone = frames::flags(interpreter, mem).is_alone();
    let given = match element.is_none() {
        true => Inherited::default(),
        false => {
            let around = mem.get(element).owner();
            frames::within_that_of(interpreter, mem, around, |interpreter, mem| {
                let stated = Stated::of(interpreter, mem, element);
                // A document of another origin than its container's is in another renderer.
                let to = if is_alone { To::Opaque } else { To::Own };
                own(interpreter, mem).hands_down(&stated.attributes(), to)
            })
        }
    };
    let header = reply.and_then(|reply| {
        let headers = body::headers(mem, reply);
        Headers::get(interpreter.store, mem, headers, "permissions-policy")
    });
    let header = header.map(|of| text::whole(interpreter.store, mem, of).to_string());
    begin(interpreter, mem, given, header.as_deref());
}

/// That of the document whose realm runs.
pub fn own(interpreter: &Interpreter<'_>, mem: &Mem) -> Policy {
    let of = mem.get(frames::current(interpreter, mem));
    let header = match of.permissions {
        Value::HOLE => String::new(),
        header => text::whole(interpreter.store, mem, header).to_string(),
    };
    let origin = window::origin(interpreter, mem);
    let origin = text::whole(interpreter.store, mem, origin).to_string();
    let own = Url::parse(&origin, None);
    Policy::new(Inherited::of_parts(of.withheld), own, &header)
}

/// What an iframe says of what its document may use.
pub struct Stated {
    pub allow: String,
    pub allows_full_screen: bool,
    /// Its "declared origin", as an address, or none for one that is no one else's.
    pub declared: Option<Url>,
}

impl Stated {
    /// Of an element of the document whose realm runs.
    pub fn of(interpreter: &mut Interpreter<'_>, mem: &mut Mem, element: Ref<Node>) -> Stated {
        let store: &Store = interpreter.store;
        let attribute = |mem: &Mem, name| {
            let v = attribute_of(interpreter, mem, element, name)?;
            Some(text::whole(store, mem, v).to_string())
        };
        let allow = attribute(mem, "allow").unwrap_or_default();
        let allows_full_screen = attribute(mem, "allowfullscreen").is_some();
        let is_alone = Flags::of(attribute(mem, "sandbox").as_deref()).is_alone();
        let src = attribute_of(interpreter, mem, element, "src");
        let src = src.filter(|_| attribute(mem, "srcdoc").is_none());
        let document = mem.get(element).owner();
        let to = src.map(|src| address::resolve(interpreter, mem, document, src));
        let to = match to {
            Some(Resolved::Is(to)) => text::whole(store, mem, to).to_string(),
            _ => "about:blank".to_owned(),
        };
        let own = window::origin(interpreter, mem);
        let own = || Url::parse(&text::whole(store, mem, own).to_string(), None);
        let declared = match to.starts_with("about:") {
            true => own(),
            false => {
                let origin = Url::parse(&to, None).map(|url| url.origin().to_string());
                origin.and_then(|origin| Url::parse(&origin, None))
            }
        };
        Stated {
            allow,
            allows_full_screen,
            declared: declared.filter(|_| !is_alone),
        }
    }

    pub fn attributes(&self) -> Attributes<'_> {
        Attributes {
            allow: &self.allow,
            allows_full_screen: self.allows_full_screen,
            declared: self.declared.as_ref(),
        }
    }
}

pub const DOCUMENT: &[Built] = &[does("featurePolicy", |call| {
    platform::same(call, "featurePolicy", Home::PermissionsPolicy)
})];

/// §7.1.2 "Frame policies", of an iframe.
pub const FRAME: &[Built] = &[does("featurePolicy", |call| {
    let policy = platform::same(call, "featurePolicy", Home::PermissionsPolicy)?;
    let r = policy.as_object().expect("it was made one");
    let element = Value::object(call.this_node());
    platform::set(call.mem, r, Home::PermissionsPolicy, element);
    Ok(policy)
})];

/// The policy that a script asks: of an iframe as it is now, or of the document.
fn asked(call: &mut Call<'_, '_>) -> Policy {
    let of = call.this.as_object().expect("checked by who calls");
    let own = own(call.interpreter, call.mem);
    match platform::state(call.mem, of) {
        Value::HOLE => own,
        element => {
            let element = node::of_value(element);
            let stated = Stated::of(call.interpreter, call.mem, element);
            own.observed(&stated.attributes())
        }
    }
}

fn names(call: &mut Call<'_, '_>, all: impl Iterator<Item = String>) -> Result<Value, Stop> {
    let store = call.interpreter.store;
    let all = all.map(|name| Value::name(store.name(&name).0));
    let all = List::default().extend(call.mem, all);
    Ok(call.interpreter.array(call.mem, all))
}

fn feature(call: &Call<'_, '_>) -> Option<Feature> {
    let name = call.text_of(0).expect("a DOMString").to_string();
    Feature::named(&name)
}

pub const MEMBERS: &[Built] = &[
    does("allowsFeature", |call| {
        let policy = asked(call);
        let Some(feature) = feature(call) else {
            return Ok(Value::FALSE);
        };
        let origin = call
            .text_of(1)
            .map(|origin| Url::parse(&origin.to_string(), None));
        let allows = match &origin {
            None => policy.allows(feature, To::Own),
            Some(Some(origin)) => policy.allows(feature, To::Of(origin)),
            Some(None) => false,
        };
        Ok(Value::boolean(allows))
    }),
    does("features", |call| {
        names(call, Feature::all().map(|of| of.name().to_owned()))
    }),
    does("allowedFeatures", |call| {
        let policy = asked(call);
        let allowed = Feature::all().filter(|of| policy.allows(*of, To::Own));
        names(call, allowed.map(|of| of.name().to_owned()))
    }),
    does("getAllowlistForFeature", |call| {
        let policy = asked(call);
        let all = feature(call).map_or(Vec::new(), |feature| policy.allowlist(feature));
        names(call, all.into_iter())
    }),
];
