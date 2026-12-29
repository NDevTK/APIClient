//! Clipboard API and events §7 Asynchronous Clipboard API, as Blink's ClipboardPromise: what scripts write to the clipboard and read there. What is
//! on it comes to a script from who runs the page alone, who asks the person: for a document that has the focus, whose policies allow it, and
//! within the event of the person's own paste without a question. Measured in Chrome 159.
//!
//! Where nobody has the page before them the person's leave is a source of theirs, and so is the text, which no attacker sets: both answers are
//! paths, and none of them has a word of a clipboard that there is.
//!
//! Residual. Not covered: that another program wrote to the clipboard after a document read it, which the item of that read does not hear. The next
//! diff builds: `clipboardchange`, by which it does. Absence shows as: a ClipboardItem that gives a text that is there no more.

use crate::editing::clipboard::puts;
use crate::editing::clipboard_item::{
    self, HTML, PLAIN, PNG, cell, count, is_supported, reacts, row,
};
use crate::given::{Given, GivenText};
use crate::member::{Built, does, steps, thread, web};
use crate::url_record::answer;
use crate::visit::{Clip, Copied, Happened, Permits, Permitted, happened};
use crate::{
    address, blob, body, browser, exception, frames, page_focus, permissions_policy, tasks, window,
};
use csp::permissions::{Feature, To};
use renderer_content::code::Compare;
use renderer_dom::attributes::{self, Attributes};
use renderer_dom::node::{self, Node};
use renderer_dom::{Kind, QName, Tree};
use renderer_heap::{List, Mem, Ref, Value, record};
use renderer_js::builtins::Call;
use renderer_js::interpret::Interpreter;
use renderer_js::machine::{A, B, C, Machine, Next, OWN, Step};
use renderer_js::object::{ObjectValue, Row, tag};
use renderer_js::realm::{Realm, realm_value};
use renderer_js::store::{Name, Store};
use renderer_js::unknown::{self, Question};
use renderer_js::{need, text};
use url::Url;

record! {
    /// What the windows of one origin in one agent may do with the clipboard.
    pub struct Leave = 169 {
        /// What the person allows the site of the page: a `Permits`, packed.
        permits: u16,
        /// How many reads were asked for, and the promises that wait for the last one, each with its realm.
        reads: u32,
        awaits: List<Value>,
        /// How often its documents wrote to the clipboard.
        pub writes: u32,
        gap: u32,
        /// What the path has of the leave to show notifications, a NotificationPermission, or a hole until something asks: see `notification`.
        pub notifies: Value,
        /// What the person pastes, as `came` has it, while its event is heard.
        pub pasted: Value,
        /// Each `PermissionStatus` that may change, with its realm.
        pub statuses: List<Value>,
    }
}

pub fn leave(interpreter: &Interpreter<'_>, mem: &mut Mem) -> Ref<Leave> {
    let site = window::site(interpreter, mem);
    if let Some(of) = mem.get(site).leave.some() {
        return of;
    }
    let (of, new) = mem.make::<Leave>(0);
    new.notifies = Value::HOLE;
    mem.edit(site).leave = of;
    of
}

fn permits_of(interpreter: &Interpreter<'_>, mem: &Mem) -> Permits {
    let of = mem.get(window::site(interpreter, mem)).leave.some();
    of.map_or(Permits::default(), |of| Permits::of(mem.get(of).permits))
}

fn permitted(interpreter: &Interpreter<'_>, mem: &Mem) -> Permitted {
    permits_of(interpreter, mem).clipboard_read
}

const UNFOCUSED: &str = "Document is not focused.";
const DENIED: &str = "Read permission denied.";

/// ClipboardPromise::ValidatePreconditions: why what is for this feature is refused at once, if it is. As in Chrome 159 the focus comes before
/// the policy.
fn why_not(interpreter: &Interpreter<'_>, mem: &Mem, feature: &str) -> Option<&'static str> {
    if !page_focus::has(interpreter, mem) {
        return Some(UNFOCUSED);
    }
    let feature = Feature::named(feature).expect("Chrome has it");
    let is_blocked = !permissions_policy::own(interpreter, mem).allows(feature, To::Own);
    is_blocked.then_some(
        "The Clipboard API has been blocked because of a permissions policy applied to the current document. See https://crbug.com/414348233 for more details.",
    )
}

fn refuses(interpreter: &mut Interpreter<'_>, mem: &mut Mem, promise: Value, said: (&str, &str)) {
    fails(interpreter, mem, promise, "NotAllowedError", said);
}

fn fails(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    promise: Value,
    name: &str,
    (member, why): (&str, &str),
) {
    let said = format!("Failed to execute '{member}' on 'Clipboard': {why}");
    let error = exception::object(interpreter, mem, name, &said);
    interpreter.reject(mem, promise, Value::object(error));
}

pub const CLIPBOARD: &[Built] = &[
    does("writeText", |call: &mut Call<'_, '_>| {
        let promise = call.interpreter.new_promise(call.mem);
        let said = call.text_of(0).expect("it was converted").to_string();
        let is_active = window::is_active(call.interpreter, call.mem);
        let denied = (!is_active).then_some("Write permission denied.");
        if let Some(why) = why_not(call.interpreter, call.mem, "clipboard-write").or(denied) {
            refuses(call.interpreter, call.mem, promise, ("writeText", why));
        } else {
            let clip = Copied {
                text: Some(said),
                ..Copied::default()
            };
            puts(call.interpreter, call.mem, clip);
            call.interpreter.fulfil(call.mem, promise, Value::UNDEFINED);
        }
        Ok(promise)
    }),
    steps("readText", 2, |s| reads(s, What::Text)),
    steps("read", 2, |s| {
        let store = s.interpreter.store;
        let raw = s.given_field(0, 0);
        if raw == Value::HOLE || raw == Value::UNDEFINED {
            return reads(s, What::Items);
        }
        let wrong = (0..count(s.mem, raw))
            .map(|at| cell(s.mem, raw, at))
            .find_map(|form| {
                let form = text::whole(store, s.mem, form).to_string();
                (form != HTML).then_some(form)
            });
        if let Some(form) = wrong {
            let why = format!("The unsanitized type {form} is not supported.");
            return exception::next(s, "NotAllowedError", &why);
        }
        let is_raw = count(s.mem, raw) != 0;
        reads(s, if is_raw { What::RawItems } else { What::Items })
    }),
    steps("write", 0, writes),
];

/// What a read is for.
#[derive(Clone, Copy, PartialEq, Eq)]
enum What {
    Text,
    Items,
    /// With the markup as another program wrote it.
    RawItems,
}

impl What {
    fn of(v: Value) -> What {
        let all = [What::Text, What::Items, What::RawItems];
        all[v.as_int().expect("one of them") as usize]
    }

    fn member(self) -> &'static str {
        match self {
            What::Text => "readText",
            What::Items | What::RawItems => "read",
        }
    }
}

/// write()
fn writes(s: &mut Step<'_, '_>) -> Next {
    let store = s.interpreter.store;
    let given = s.given(0);
    let promise = s.interpreter.new_promise(s.mem);
    let refused = |s: &mut Step<'_, '_>, why: &str| {
        refuses(s.interpreter, s.mem, promise, ("write", why));
        Next::Return(promise)
    };
    match count(s.mem, given) {
        0 => {
            s.interpreter.fulfil(s.mem, promise, Value::UNDEFINED);
            return Next::Return(promise);
        }
        1 => {}
        _ => {
            let why = "Support for multiple ClipboardItems is not implemented.";
            return refused(s, why);
        }
    }
    let is_active = window::is_active(s.interpreter, s.mem);
    let denied = (!is_active).then_some("Write permission denied.");
    if let Some(why) = why_not(s.interpreter, s.mem, "clipboard-write").or(denied) {
        return refused(s, why);
    }
    let item = cell(s.mem, given, 0);
    let forms = clipboard_item::parts(s.mem, item);
    let name = |of: Name| store.text(of).to_string();
    if let Some((form, _)) = forms.iter().find(|of| !is_supported(&name(of.0))) {
        let why = format!("Type {} not supported on write.", name(*form));
        return refused(s, &why);
    }
    // Web IDL §3.2.24.2 "wait for all".
    let kinds: Vec<_> = forms.iter().map(|of| Value::name(of.0.0)).collect();
    let kinds = row(s.mem, kinds);
    let there = row(s.mem, forms.iter().map(|_| Value::HOLE));
    let left = Value::int(forms.len() as i32);
    let state = row(s.mem, [promise, kinds, there, left]);
    for (at, (_, waits)) in forms.into_iter().enumerate() {
        let with = row(s.mem, [state, Value::int(at as i32)]);
        let machine = web(store).clipboard_writes;
        reacts(s.interpreter, s.mem, (waits, with), machine);
    }
    Next::Return(promise)
}

/// ClipboardPromise::WriteClipboardItemData, once all is there: one form of an item that is written came, in `B`, or failed by that where `C` is
/// true. `A`: what `writes` made for it.
pub fn has_form(s: &mut Step<'_, '_>) -> Next {
    const GOT: usize = OWN;
    const PLAIN_TEXT: usize = OWN + 1;
    const AT: usize = OWN + 2;
    const PICTURE: usize = OWN + 3;
    const PROMISE: u32 = 0;
    const KINDS: u32 = 1;
    const THERE: u32 = 2;
    const LEFT: u32 = 3;
    const CONVERTED: i32 = 1;
    const PARSED: i32 = 2;
    const WHOLE: i32 = 3;
    const WRITTEN: i32 = 4;
    const THREW: i32 = 5;
    /// Nodes that a step goes past.
    const PIECE: usize = 256;
    let store = s.interpreter.store;
    let [state, at] = [0, 1].map(|at| cell(s.mem, s.at(A), at));
    let [promise, kinds, there, left] =
        [PROMISE, KINDS, THERE, LEFT].map(|at| cell(s.mem, state, at));
    let left = left.as_int().expect("how many are to come");
    let done = Next::Return(Value::UNDEFINED);
    let puts_left = |s: &mut Step<'_, '_>, left: i32| {
        let cells = *s.mem.get(Row::at(state)).cells;
        cells.set(s.mem, LEFT, Value::int(left));
    };
    match s.stage() {
        // Another one failed.
        0 if left == 0 => done,
        0 if s.at(C) == Value::TRUE => {
            puts_left(s, 0);
            s.interpreter.reject(s.mem, promise, s.at(B));
            done
        }
        0 => {
            s.catch_at(THREW);
            let to = Value::int(renderer_idl::TEXT_OR_BLOB.into());
            s.run(
                web(store).convert,
                [s.at(B), to, Value::int(0)],
                GOT,
                CONVERTED,
            )
        }
        THREW => {
            let why = s.caught();
            puts_left(s, 0);
            s.interpreter.reject(s.mem, promise, why);
            done
        }
        CONVERTED => {
            s.catch_no_more();
            let cells = *s.mem.get(Row::at(there)).cells;
            cells.set(s.mem, at.as_int().expect("its place") as u32, s.at(GOT));
            puts_left(s, left - 1);
            if left > 1 {
                return done;
            }
            let mut texts = [Value::NULL; 3];
            for at in 0..count(s.mem, kinds) {
                let form = cell(s.mem, kinds, at).as_name().expect("its name");
                let form = store.text(Name(form)).to_string();
                let of = cell(s.mem, there, at);
                let said = match blob::of(store, s.mem, of) {
                    None if form == PNG => return no_picture(s, promise),
                    None => of,
                    Some(blob) => {
                        let (bytes, kind) = (s.mem.get(blob).bytes, s.mem.get(blob).kind);
                        let kind = text::whole(store, s.mem, kind).to_string();
                        if !kind.contains(&form) {
                            let why = format!("Type {form} does not match the blob's type {kind}");
                            refuses(s.interpreter, s.mem, promise, ("write", &why));
                            return done;
                        }
                        match form == PNG {
                            true => bytes,
                            false => body::decoded(store, s.mem, bytes),
                        }
                    }
                };
                let all = [PLAIN, HTML, PNG].iter();
                let at = all.zip(&mut texts).find(|(own, _)| **own == form);
                *at.expect("it is supported").1 = said;
            }
            let [plain, html, picture] = texts;
            s.set(PLAIN_TEXT, plain);
            s.set(PICTURE, picture);
            if html == Value::NULL {
                s.set(GOT, html);
                return s.to(WRITTEN);
            }
            // ClipboardHtmlWriter: what the markup is as a document, with its addresses whole.
            let own = window::document(s.interpreter, s.mem);
            let address = node::address(s.mem, own);
            s.run(web(store).parse_document, [html, address], GOT, PARSED)
        }
        PARSED => {
            let document = s.object(GOT);
            let base = address::base_of(s.interpreter, s.mem, document);
            let base = text::whole(store, s.mem, base).to_string();
            let base = Url::parse(&base, None);
            let mut at = match s.at(AT) {
                Value::HOLE => Some(document),
                at => Some(node::of_value(at)),
            };
            for _ in 0..PIECE {
                let Some(r) = at else { break };
                is_whole(store, s.mem, r, base.as_ref());
                at = node::after(s.mem, document, r).map(|next| next.0);
            }
            s.work.charge(PIECE as u64);
            let Some(at) = at else { return s.to(WHOLE) };
            s.set(AT, Value::object(at));
            Next::More
        }
        WHOLE => {
            let given = [Value::UNDEFINED, s.at(GOT)];
            s.run(web(store).serialize, given, GOT, WRITTEN)
        }
        _ => {
            let said = |of: Value| {
                let of = Some(of).filter(|of| *of != Value::NULL && *of != Value::HOLE);
                // The bytes of a blob may be an unknown: its example is written, or nothing.
                let of = of.map(|of| unknown::example(s.mem, of).filter(|of| text::is_text(*of)));
                let of = of.map(|of| of.unwrap_or(Value::name(Name::EMPTY.0)));
                of.map(|of| text::whole(store, s.mem, of).to_string())
            };
            let mut clip = Copied {
                text: said(s.at(PLAIN_TEXT)),
                html: said(s.at(GOT)),
                ..Copied::default()
            };
            if s.at(PICTURE) != Value::NULL {
                // The clipboard gets the pixels, made anew, and never the bytes that the page has.
                let file = body::bytes(store, s.mem, s.at(PICTURE));
                let images = thread(s.interpreter).images.as_ref();
                let picture = images.and_then(|images| images.whole(file));
                let Some(picture) = picture else {
                    return no_picture(s, promise);
                };
                s.work.charge(picture.pixels.len() as u64 / 4);
                clip.picture = Some(picture);
            }
            puts(s.interpreter, s.mem, clip);
            s.interpreter.fulfil(s.mem, promise, Value::UNDEFINED);
            done
        }
    }
}

/// ClipboardPromise::RejectFromReadOrDecodeFailure
fn no_picture(s: &mut Step<'_, '_>, promise: Value) -> Next {
    let why = "Failed to read or decode ClipboardItemData for type image/png.";
    fails(s.interpreter, s.mem, promise, "DataError", ("write", why));
    Next::Return(Value::UNDEFINED)
}

/// MarkupFormatter::ResolveURLIfNeeded, of each address that an element has.
fn is_whole(store: &Store, mem: &mut Mem, r: Ref<Node>, base: Option<&Url>) {
    if !mem.get(r).is_a(Kind::Element) || !mem.get(r).name().is_html() {
        return;
    }
    let element = store.text(mem.get(r).name().local()).to_string();
    let all: Vec<_> = Attributes::all(mem, node::attributes(mem, r)).collect();
    for (name, value) in all {
        let own = store.text(name.local()).to_string();
        let said = text::whole(store, mem, value).to_string();
        let is_one = name == QName::plain(name.local()) && !said.is_empty();
        if !is_one || !attributes::is_address(&element, &own) {
            continue;
        }
        if let Some(whole) = Url::parse(&said, base) {
            let whole = text::of_str(mem, &whole.to_string());
            attributes::set(store, mem, r, name, whole);
        }
    }
}

/// readText() and read()
fn reads(s: &mut Step<'_, '_>, what: What) -> Next {
    const PROMISE: usize = OWN;
    const GOT: usize = OWN + 1;
    const ANSWERED: i32 = 1;
    const READ: i32 = 2;
    let store = s.interpreter.store;
    let source = |of: &str, number: u32| {
        let of = format!("{of} {number}");
        Value::name(store.name(&of).0)
    };
    let leave = leave(s.interpreter, s.mem);
    match s.stage() {
        0 => {
            let promise = s.interpreter.new_promise(s.mem);
            let state = permitted(s.interpreter, s.mem);
            let refused = why_not(s.interpreter, s.mem, "clipboard-read");
            let denied = || (state == Permitted::Blocked).then_some(DENIED);
            let pasted = s.mem.get(leave).pasted.as_handle::<{ tag::STATE }, Row>();
            if let (None, Some(pasted)) = (refused, pasted) {
                let given = [promise, Row::value(pasted), Value::int(what as i32)];
                tasks::queue(s.interpreter, s.mem, web(store).clipboard_settles, given);
                return Next::Return(promise);
            }
            if let Some(why) = refused.or_else(denied) {
                refuses(s.interpreter, s.mem, promise, (what.member(), why));
                return Next::Return(promise);
            }
            if thread(s.interpreter).has_person {
                asks(s.interpreter, s.mem, promise, what);
                return Next::Return(promise);
            }
            s.set(PROMISE, promise);
            let of = s.mem.edit(leave);
            of.reads += 1;
            let number = of.reads;
            let given = [
                source("answer to a read of the clipboard", number),
                Value::name(store.name("false").0),
            ];
            s.run(Machine::ReadSource, given, GOT, ANSWERED)
        }
        ANSWERED => {
            let yes = Value::name(store.name("true").0);
            let is_ok = Question::Compare(Compare::StrictEqual, s.at(GOT), yes);
            if !need!(answer(s, is_ok)) {
                let promise = s.at(PROMISE);
                refuses(s.interpreter, s.mem, promise, (what.member(), DENIED));
                return Next::Return(promise);
            }
            let number = s.mem.get(leave).reads;
            let given = [
                source("text of the clipboard at read", number),
                Value::name(Name::EMPTY.0),
            ];
            s.run(Machine::ReadSource, given, GOT, READ)
        }
        _ => {
            let none = Value::NULL;
            let forms = [s.at(GOT), none, Value::HOLE, Value::HOLE, none, none];
            let came = row(s.mem, forms);
            let given = [s.at(PROMISE), came, Value::int(what as i32)];
            tasks::queue(s.interpreter, s.mem, web(store).clipboard_settles, given);
            Next::Return(s.at(PROMISE))
        }
    }
}

/// Has who runs the page answer a read, once for all that wait at the same time.
fn asks(interpreter: &mut Interpreter<'_>, mem: &mut Mem, promise: Value, what: What) {
    let leave = leave(interpreter, mem);
    let what = Value::int(what as i32);
    let waits = row(mem, [promise, realm_value(interpreter.realm), what]);
    let all = std::mem::take(&mut mem.edit(leave).awaits);
    let is_first = all.is_empty();
    let all = all.push(mem, waits);
    let of = mem.edit(leave);
    of.awaits = all;
    if is_first {
        of.reads += 1;
        let number = of.reads;
        happened(interpreter, mem, || Happened::ReadsClipboard(number));
    }
}

/// The answer to the read of this number: what is on the clipboard, or nothing where the person did not allow it.
pub fn answered(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    number: u32,
    clip: Option<&Clip>,
) {
    let leave = leave(interpreter, mem);
    if mem.get(leave).reads != number {
        return;
    }
    let came = clip.map_or(Value::NULL, |clip| came(interpreter.store, mem, clip));
    let all = std::mem::take(&mut mem.edit(leave).awaits);
    for at in 0..all.len() {
        let waits = all.get(mem, at).expect("one of them");
        let [promise, realm, what] = [0, 1, 2].map(|at| cell(mem, waits, at));
        let realm = realm.as_handle::<{ tag::STATE }, Realm>();
        let realm = realm.expect("`asks` gave it");
        frames::within(interpreter, mem, realm, |interpreter, mem| {
            let machine = web(interpreter.store).clipboard_settles;
            tasks::queue(interpreter, mem, machine, [promise, came, what]);
        });
    }
}

/// The text and the markup of a clipboard, which part of the markup is meant, the bytes of the picture, and a `Row` of the types of a site's own, each with
/// its data: null for each form that there is none of.
pub fn came(store: &Store, mem: &mut Mem, clip: &Clip) -> Value {
    let forms = [&clip.text, &clip.html].map(|form| {
        let form = form.as_deref().filter(|form| !form.is_empty());
        form.map_or(Value::NULL, |form| text::of_str(mem, form))
    });
    let part = clip.part.map_or([Value::HOLE; 2], |part| {
        part.map(|at| Value::number(at.into()))
    });
    let picture = clip.picture.as_deref().filter(|file| !file.is_empty());
    let picture = picture.map_or(Value::NULL, |file| text::of_latin1(mem, file));
    let custom = match &clip.custom[..] {
        [] => Value::NULL,
        all => {
            let own = |[kind, data]: &[Vec<u16>; 2]| {
                let kind = store.name(&String::from_utf16_lossy(kind));
                [Value::name(kind.0), text::of_units(mem, data)]
            };
            let all: Vec<_> = all.iter().flat_map(own).collect();
            row(mem, all)
        }
    };
    row(mem, [forms[0], forms[1], part[0], part[1], picture, custom])
}

/// The promise in `A` has what came, as `came` has it in `B`, for the `What` in `C`, or is refused where that is null.
pub fn settles(s: &mut Step<'_, '_>) -> Next {
    const CLEAN: usize = OWN;
    const CLEANED: i32 = 1;
    let store = s.interpreter.store;
    let (promise, came, what) = (s.at(A), s.at(B), What::of(s.at(C)));
    let done = Next::Return(Value::UNDEFINED);
    if s.stage() == 0 {
        let is_unfocused = !page_focus::has(s.interpreter, s.mem);
        let why = match came {
            Value::NULL => Some(DENIED),
            _ => is_unfocused.then_some(UNFOCUSED),
        };
        if let Some(why) = why {
            refuses(s.interpreter, s.mem, promise, (what.member(), why));
            return done;
        }
        let [plain, html, from, to] = [0, 1, 2, 3].map(|at| cell(s.mem, came, at));
        match what {
            What::Text => {
                let plain = match plain {
                    Value::NULL => Value::name(Name::EMPTY.0),
                    plain => plain,
                };
                s.interpreter.fulfil(s.mem, promise, plain);
                return done;
            }
            What::Items if html != Value::NULL => {
                return s.run(web(store).sanitizes, [html, from, to], CLEAN, CLEANED);
            }
            What::Items | What::RawItems => s.set(CLEAN, html),
        }
    }
    let [plain, html, picture] = [0, 1, 4].map(|at| cell(s.mem, came, at));
    let clean = s.at(CLEAN);
    let picture = match picture {
        Value::NULL => Value::NULL,
        bytes => {
            let of = [bytes, Value::name(store.name(PNG).0), Value::HOLE];
            Value::object(blob::make(s.interpreter, s.mem, of, 0.0))
        }
    };
    let mut forms = Vec::new();
    for (form, is_there, said) in [
        (PLAIN, plain != Value::NULL, plain),
        (HTML, html != Value::NULL, clean),
        (PNG, picture != Value::NULL, picture),
    ] {
        if !is_there {
            continue;
        }
        let waits = s.interpreter.new_promise(s.mem);
        match said {
            Value::NULL => {
                let why = "Failed to read clipboard data.";
                let error = exception::object(s.interpreter, s.mem, "InvalidStateError", why);
                s.interpreter.reject(s.mem, waits, Value::object(error));
                s.interpreter.be_quiet(s.mem, waits);
            }
            said => s.interpreter.fulfil(s.mem, waits, said),
        }
        forms.push((form, waits));
    }
    let item = clipboard_item::read(s.interpreter, s.mem, forms);
    let all = List::default().extend(s.mem, [Value::object(item)]);
    let all = s.interpreter.array(s.mem, all);
    s.interpreter.fulfil(s.mem, promise, all);
    done
}

/// Permissions §6 "permission state" for the document whose realm runs of one that a site asks the person for, or none of another.
pub fn state(interpreter: &Interpreter<'_>, mem: &Mem, name: &str) -> Option<&'static str> {
    let permitted = permits_of(interpreter, mem).named(name)?;
    let feature = Feature::named(name).expect("Chrome has it");
    let is_blocked = !permissions_policy::own(interpreter, mem).allows(feature, To::Own);
    // Local Network Access has none ask that came without encryption. Chrome 159 says so of these alone.
    let is_open = name == "clipboard-read" || window::is_secure(interpreter, mem);
    Some(match permitted {
        _ if is_blocked || !is_open => "denied",
        Permitted::Asks => "prompt",
        Permitted::Allowed => "granted",
        Permitted::Blocked => "denied",
    })
}

/// What the person allows the site of the page is this from now on, of which each PermissionStatus hears.
pub fn permits(interpreter: &mut Interpreter<'_>, mem: &mut Mem, now: Permits) {
    let leave = leave(interpreter, mem);
    mem.edit(leave).permits = now.packed();
    browser::permission_changed(interpreter, mem);
}
