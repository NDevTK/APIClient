//! HTML §7.3.1 "Navigables", as far as their documents or their containers are in other renderers of the page: who runs the page says of each that
//! it is there, and hears of those whose containers are here. A script sees them as `remote` has them.
//!
//! §9.3 "Cross-document messaging" with them: a message leaves as the bytes of `kept`.

use crate::frames::{self, Frame};
use crate::member::{thread, web};
use crate::visit::{self, Happened};
use crate::{boxes, kept, tasks, window};
use renderer_dom::Tree;
use renderer_dom::shadow;
use renderer_heap::{List, Mem, Ref, Value};
use renderer_js::interpret::Interpreter;
use renderer_js::object::{ObjectValue, Row};
use renderer_js::realm::Intrinsic;
use renderer_js::text;

/// The numbers from here on are given by who runs the page, those before by `enters`, and 0 is the page's own window.
const OTHERS: u32 = 1 << 31;

/// What became of a window, by the numbers of windows.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Became {
    /// It is there, in the document that `around` shows, behind so many others.
    Enters {
        window: u32,
        around: u32,
        place: u32,
        name: String,
    },
    Named {
        window: u32,
        name: String,
    },
    /// It is gone, with all that is in it.
    Leaves {
        window: u32,
    },
    /// It shows a document of this origin.
    Shows {
        window: u32,
        origin: String,
    },
}

/// A message from a window to one of another renderer.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Post {
    pub from: u32,
    pub to: u32,
    /// The origin that alone is to have it, or `*`.
    pub target: String,
    pub value: Vec<u8>,
}

/// The windows around the page's own, the innermost first, by their numbers. The page's own is the one of the last.
pub fn begin(interpreter: &Interpreter<'_>, mem: &mut Mem, around: &[u32]) -> Ref<Frame> {
    let mut all = Vec::new();
    let mut frame = Ref::NONE;
    for number in around.iter().rev() {
        frame = frames::other(mem, frame, *number);
        all.push(frames::value(frame));
    }
    let own = frames::top(interpreter, mem);
    mem.edit(own).outer = frame;
    all.push(frames::value(own));
    let site = window::site(interpreter, mem);
    let all = List::default().extend(mem, all);
    mem.edit(site).others = all;
    frame
}

pub fn all(interpreter: &Interpreter<'_>, mem: &Mem) -> Vec<Ref<Frame>> {
    let others = mem.get(window::site(interpreter, mem)).others;
    others.iter(mem).map(frames::at).collect()
}

/// How many windows of the page are known here that none of its own frames is, but for the outermost.
pub fn count(interpreter: &Interpreter<'_>, mem: &Mem) -> u32 {
    let others = mem.get(window::site(interpreter, mem)).others;
    others.len().saturating_sub(1)
}

/// The window of this number, if it is there.
fn find(interpreter: &Interpreter<'_>, mem: &Mem, number: u32) -> Option<Ref<Frame>> {
    let all = match number {
        0 => vec![frames::top(interpreter, mem)],
        OTHERS.. => all(interpreter, mem),
        _ => frames::all(interpreter, mem),
    };
    let mut found = all
        .into_iter()
        .filter(|frame| mem.get(*frame).number == number);
    found.find(|frame| frames::is_alive(mem, *frame))
}

/// Those in the document that this one shows, in their order: it is one that another renderer shows.
pub fn below(interpreter: &Interpreter<'_>, mem: &Mem, frame: Ref<Frame>) -> Vec<Ref<Frame>> {
    let mut all = all(interpreter, mem);
    all.retain(|of| mem.get(*of).outer == frame);
    all
}

/// Its name, as far as it is known here.
pub fn name(interpreter: &mut Interpreter<'_>, mem: &mut Mem, frame: Ref<Frame>) -> String {
    match mem.get(frame).name {
        Value::HOLE => frames::target_name(interpreter, mem, frame),
        name => text::whole(interpreter.store, mem, name).to_string(),
    }
}

/// Another renderer says this of one of its windows.
pub fn changed(interpreter: &mut Interpreter<'_>, mem: &mut Mem, what: &Became) {
    let site = window::site(interpreter, mem);
    match what {
        Became::Enters {
            window,
            around,
            place,
            name,
        } => {
            // What it is in may be gone by now.
            let Some(around) = find(interpreter, mem, *around) else {
                return;
            };
            let next = below(interpreter, mem, around)
                .get(*place as usize)
                .copied();
            let frame = frames::other(mem, around, *window);
            mem.edit(frame).name = Value::name(interpreter.store.name(name).0);
            let mut all = all(interpreter, mem);
            let at = next.and_then(|next| all.iter().position(|of| *of == next));
            all.insert(at.unwrap_or(all.len()), frame);
            let all = List::default().extend(mem, all.into_iter().map(frames::value));
            mem.edit(site).others = all;
        }
        Became::Named { window, name } => {
            if let Some(frame) = find(interpreter, mem, *window) {
                mem.edit(frame).name = Value::name(interpreter.store.name(name).0);
            }
        }
        Became::Shows { window, origin } => {
            if let Some(frame) = find(interpreter, mem, *window) {
                mem.edit(frame).origin = Value::name(interpreter.store.name(origin).0);
            }
        }
        Became::Leaves { window } => {
            if let Some(frame) = find(interpreter, mem, *window) {
                frames::leaves(mem, frame);
                let mut all = all(interpreter, mem);
                all.retain(|of| frames::is_alive(mem, *of));
                let all = List::default().extend(mem, all.into_iter().map(frames::value));
                mem.edit(site).others = all;
            }
        }
    }
}

/// A frame came into the document whose realm runs.
pub fn enters(interpreter: &mut Interpreter<'_>, mem: &mut Mem, frame: Ref<Frame>) {
    let site = window::site(interpreter, mem);
    let of = mem.edit(site);
    of.windows += 1;
    let window = of.windows;
    debug_assert!(window < OTHERS, "a page has no room for so many frames");
    mem.edit(frame).number = window;
    if !thread(interpreter).notes {
        return;
    }
    let element = mem.get(frame).element;
    let is_before = |of: &Ref<Frame>| {
        let other = mem.get(*of).element;
        *of != frame
            && mem.get(other).owner() == mem.get(element).owner()
            && shadow::precedes(mem, other, element)
    };
    let place = frames::all(interpreter, mem)
        .iter()
        .filter(|of| is_before(of))
        .count() as u32;
    let around = frames::current(interpreter, mem);
    let around = mem.get(around).number;
    let name = frames::target_name(interpreter, mem, frame);
    let became = Became::Enters {
        window,
        around,
        place,
        name,
    };
    visit::happened(interpreter, mem, || Happened::Windows(became));
}

pub fn leaves(interpreter: &mut Interpreter<'_>, mem: &Mem, frame: Ref<Frame>) {
    let window = mem.get(frame).number;
    visit::happened(interpreter, mem, || {
        Happened::Windows(Became::Leaves { window })
    });
}

/// The window of the realm that runs has another name.
pub fn is_named(interpreter: &mut Interpreter<'_>, mem: &Mem, name: Value) {
    let store = interpreter.store;
    let window = mem.get(frames::current(interpreter, mem)).number;
    let named = || Became::Named {
        window,
        name: text::whole(store, mem, name).to_string(),
    };
    visit::happened(interpreter, mem, || Happened::Windows(named()));
}

/// How many bytes of messages may be with who runs the page, beside a first one of any length.
const ROOM: u32 = 1 << 20;

/// A script posts a message: `kept` is what `kept::write` laid out.
///
/// Residual. Not covered: a message of a path that is not the visit, which goes nowhere. The next diff builds: the messages of the visit as
/// answers of the path that nobody forced, and those of the others as proposals to other solvers. Absence shows as: a page whose embedded
/// documents tell it what to ask for, with none of that among its endpoints.
pub fn posts(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    [from, to]: [Ref<Frame>; 2],
    target: Value,
    kept: Ref<Row>,
) {
    if !thread(interpreter).notes {
        return;
    }
    let [from, to] = [from, to].map(|of| Value::number(mem.get(of).number.into()));
    let post = List::default().extend(mem, [from, to, target, Row::value(kept)]);
    let post = Row::value(Row::of(mem, post));
    let site = window::site(interpreter, mem);
    let posts = mem.get(site).posts.push(mem, post);
    mem.edit(site).posts = posts;
    goes_on(interpreter, mem);
}

/// So many bytes of them went on.
pub fn taken(interpreter: &mut Interpreter<'_>, mem: &mut Mem, bytes: u32) {
    let site = window::site(interpreter, mem);
    let of = mem.edit(site);
    of.posted = of.posted.saturating_sub(bytes);
    goes_on(interpreter, mem);
}

/// Says those that there is room for.
fn goes_on(interpreter: &mut Interpreter<'_>, mem: &mut Mem) {
    let site = window::site(interpreter, mem);
    let all = mem.get(site).posts;
    let mut said = 0;
    while mem.get(site).posted < ROOM
        && let Some(post) = all.get(mem, said)
    {
        said += 1;
        let cells = mem.get(Row::at(post)).cells;
        let [from, to, target, kept] =
            [0, 1, 2, 3].map(|i| cells.get(mem, i).expect("each part of a message"));
        let number = |v: Value| v.as_number().expect("the number of a window") as u32;
        let post = Post {
            from: number(from),
            to: number(to),
            target: text::whole(interpreter.store, mem, target).to_string(),
            value: kept::bytes(interpreter, mem, Row::at(kept)),
        };
        mem.edit(site).posted += post.value.len() as u32;
        visit::happened(interpreter, mem, || Happened::Posts(post));
    }
    if said > 0 {
        let rest = Vec::from_iter(all.iter(mem).skip(said as usize));
        let rest = List::default().extend(mem, rest);
        mem.edit(site).posts = rest;
    }
}

/// A message comes to one of the page's windows, from a document of this origin: §9.3.3, step 8, the task.
pub fn posted(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    [from, to]: [u32; 2],
    origin: &str,
    value: &[u8],
) {
    let Some(to) = find(interpreter, mem, to) else {
        return;
    };
    let from = find(interpreter, mem, from);
    let source = from.map_or(Value::NULL, |from| frames::global(interpreter, mem, from));
    let origin = Value::name(interpreter.store.name(origin).0);
    // Its window is made if nobody asked for it.
    frames::global(interpreter, mem, to);
    frames::inside(interpreter, mem, to, |interpreter, mem| {
        // One that says no value is an event of its own.
        let data = kept::read(interpreter, mem, value).unwrap_or(Value::HOLE);
        let global = Value::object(interpreter.intrinsic(mem, Intrinsic::Global));
        let ports = Row::value(Row::of(mem, List::default()));
        let deliver = web(interpreter.store).deliver;
        tasks::queue(
            interpreter,
            mem,
            deliver,
            [global, data, ports, source, origin],
        );
    });
}

/// What `postMessage` of a window of another renderer is told that it does not do.
pub fn lacks_ports(interpreter: &mut Interpreter<'_>) {
    boxes::missed(
        interpreter,
        "a port in a message to a document of another origin",
    );
}
