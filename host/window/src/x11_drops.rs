//! What other programs drag over the windows on X11: the target's side of XDND, version 5, in place of winit's, which knows files alone. A window
//! names a proxy (its §"XdndProxy"), which hears the messages for it: a window here, on a connection and a thread of its own. x11rb is the connection
//! that winit links.

use std::collections::BTreeSet;
use std::sync::{Mutex, OnceLock, PoisonError};

use x11rb::connection::Connection;
use x11rb::protocol::Event;
use x11rb::protocol::xproto::{
    Atom, AtomEnum, ConnectionExt, CreateWindowAux, EventMask, MapState, PropMode, Property,
    SelectionNotifyEvent, Timestamp, Window, WindowClass,
};
use x11rb::rust_connection::RustConnection;
use x11rb::wrapper::ConnectionExt as _;

use crate::drag_over::{self, Carried, Does, Said, Tells};
use crate::drop_forms::{NAMES, wanted};
use crate::xdnd::{self, Atoms, Failed, OLDEST, VERSION};

/// How many names of forms are read of a program.
const FORMS: u32 = 1 << 10;

struct Link {
    c: &'static RustConnection,
    own: Window,
    atoms: Atoms,
}

static LINK: OnceLock<Option<Link>> = OnceLock::new();
/// The windows that `takes` was told of.
static OWN: Mutex<BTreeSet<Window>> = Mutex::new(BTreeSet::new());

/// Whether the window is one of this process.
pub fn is_own(window: Window) -> bool {
    let own = OWN.lock().unwrap_or_else(PoisonError::into_inner);
    own.contains(&window)
}

fn link() -> Option<&'static Link> {
    LINK.get()?.as_ref()
}

/// Hears what is dragged over the windows that `takes` is told of.
pub fn follow(tells: Tells) {
    let made = open().and_then(|(link, names)| {
        let mut drops = Drops {
            c: link.c,
            own: link.own,
            atoms: link.atoms,
            names,
            tells,
            over: None,
        };
        let thread = std::thread::Builder::new().name("drops".to_owned());
        thread.spawn(move || {
            // The connection ends with the X server.
            while let Ok(event) = drops.c.wait_for_event() {
                // A request to a program that went away meanwhile is an error of its window alone.
                let _ = drops.event(&event);
            }
        })?;
        Ok(link)
    });
    let made = made.map_err(|why| eprintln!("[window] nothing can be dropped here: {why}"));
    let is_first = LINK.set(made.ok()).is_ok();
    debug_assert!(is_first, "a process has one event loop");
}

fn open() -> Result<(Link, [Atom; NAMES.len()]), Failed> {
    let (c, screen) = x11rb::connect(None)?;
    // The thread that waits on it ends with the process.
    let c: &RustConnection = Box::leak(Box::new(c));
    let atoms = Atoms::new(c)?.reply()?;
    let mut names = [x11rb::NONE; NAMES.len()];
    for (atom, (name, _)) in names.iter_mut().zip(NAMES) {
        *atom = c.intern_atom(false, name.as_bytes())?.reply()?.atom;
    }
    let own = c.generate_id()?;
    let root = c.setup().roots[screen].root;
    let aux = CreateWindowAux::new().event_mask(EventMask::PROPERTY_CHANGE);
    let class = WindowClass::INPUT_ONLY;
    c.create_window(0, own, root, 0, 0, 1, 1, 0, class, 0, &aux)?;
    let (replaces, words) = (PropMode::REPLACE, AtomEnum::ATOM);
    c.change_property32(replaces, own, atoms.XdndAware, words, &[VERSION])?;
    c.change_property32(replaces, own, atoms.XdndProxy, AtomEnum::WINDOW, &[own])?
        .check()?;
    Ok((Link { c, own, atoms }, names))
}

/// What is dragged over this window is heard here from now on.
pub fn takes(window: Window) {
    let mut all = OWN.lock().unwrap_or_else(PoisonError::into_inner);
    all.insert(window);
    drop(all);
    let Some(Link { c, own, atoms }) = link() else {
        return;
    };
    let (proxy, kind) = (atoms.XdndProxy, AtomEnum::WINDOW);
    let set = c.change_property32(PropMode::REPLACE, window, proxy, kind, &[*own]);
    // Without it winit hears of the drag, whom nobody listens to.
    if let Err(why) = set.map_err(Failed::from).and_then(|of| Ok(of.check()?)) {
        eprintln!("[window] nothing can be dropped on a window: {why}");
    }
}

/// `drag_over::does` is another now.
pub fn is_answered() {
    if let Some(Link { c, own, atoms }) = link() {
        let kind = AtomEnum::CARDINAL;
        // Nobody drags anything where the server is gone.
        let _ = c.change_property32(PropMode::REPLACE, *own, atoms.ANSWERED, kind, &[]);
        let _ = c.flush();
    }
}

/// What is over a window now.
struct Over {
    source: Window,
    /// The window that the messages are for, and which the answers name.
    to: Window,
    /// The one that the pointer is over: Chromium's browsers name the proxy (crbug.com/41278320), which stands for all of ours. None before the first
    /// place, and beside them.
    window: Option<Window>,
    /// What the shell is to have, of which `forms` are still to come, by their places in `NAMES`, the last first.
    carried: Carried,
    forms: Vec<usize>,
    /// The time of the first place, by which the forms are asked for.
    since: Option<Timestamp>,
    /// What came of a form that is sent in parts.
    parts: Option<Vec<u8>>,
    is_read: bool,
    falls: bool,
    /// What its program heard last.
    told: Option<u32>,
}

struct Drops {
    c: &'static RustConnection,
    own: Window,
    atoms: Atoms,
    names: [Atom; NAMES.len()],
    tells: Tells,
    over: Option<Over>,
}

impl Drops {
    fn tells(&self, window: Window, does: Does) {
        let window = window as usize;
        (self.tells)(Said { window, does });
    }

    fn event(&mut self, event: &Event) -> Result<(), Failed> {
        let atoms = self.atoms;
        match event {
            Event::ClientMessage(e) if e.format == 32 => {
                let (data, to, kind) = (e.data.as_data32(), e.window, e.type_);
                if kind == atoms.XdndEnter {
                    return self.enters(to, data);
                }
                let is_its = |over: &Over| (over.source, over.to) == (data[0], to);
                if !self.over.as_ref().is_some_and(is_its) {
                    return Ok(());
                }
                match kind {
                    of if of == atoms.XdndPosition => self.moves(data),
                    of if of == atoms.XdndLeave => {
                        self.leaves();
                        Ok(())
                    }
                    of if of == atoms.XdndDrop => {
                        let over = self.over.as_mut().expect("just seen");
                        over.falls = true;
                        self.is_through()
                    }
                    _ => Ok(()),
                }
            }
            Event::SelectionNotify(e) if e.requestor == self.own => self.converted(e),
            Event::PropertyNotify(e) if e.state == Property::NEW_VALUE => {
                let parted = self.over.as_ref().is_some_and(|of| of.parts.is_some());
                match e.atom {
                    of if of == atoms.ANSWERED => self.answers(false),
                    of if of == atoms.TRANSFER && parted => self.part(),
                    _ => Ok(()),
                }
            }
            _ => Ok(()),
        }
    }

    fn leaves(&mut self) {
        if let Some(window) = self.over.take().and_then(|over| over.window) {
            self.tells(window, Does::Leaves);
        }
    }

    /// Which of our windows is at this place of the screen, the uppermost of them, where the messages are for the proxy. What stands over it is no matter:
    /// the picture of what is dragged does.
    fn window_at(&self, root: Window, [x, y]: [i16; 2]) -> Result<Option<Window>, Failed> {
        let own = OWN.lock().unwrap_or_else(PoisonError::into_inner).clone();
        let mut there = Vec::new();
        for window in own {
            // One that closed is an error, and is nowhere.
            let Ok(shown) = self.c.get_window_attributes(window)?.reply() else {
                continue;
            };
            let size = self.c.get_geometry(window)?.reply();
            let at = self.c.translate_coordinates(root, window, x, y)?.reply();
            let is_in = |at: i16, side: u16| (0..i32::from(side)).contains(&at.into());
            if let (Ok(size), Ok(at)) = (size, at)
                && shown.map_state == MapState::VIEWABLE
                && is_in(at.dst_x, size.width)
                && is_in(at.dst_y, size.height)
            {
                there.push(window);
            }
        }
        if there.len() < 2 {
            return Ok(there.pop());
        }
        // From the lowest on up, each perhaps in a frame of the window manager's.
        let all = self.c.query_tree(root)?.reply()?.children;
        let mut heights = Vec::new();
        for window in there {
            let mut top = window;
            while let of = self.c.query_tree(top)?.reply()?.parent
                && of != root
                && of != x11rb::NONE
            {
                top = of;
            }
            heights.push((all.iter().position(|of| *of == top), window));
        }
        Ok(heights.into_iter().max().map(|of| of.1))
    }

    /// "XdndEnter": the source, its version with whether it has more than three forms, and the first three.
    fn enters(&mut self, to: Window, data: [u32; 5]) -> Result<(), Failed> {
        self.leaves();
        let (source, version) = (data[0], data[1] >> 24);
        if version < OLDEST {
            return Ok(());
        }
        let atoms = |property| -> Result<Vec<Atom>, Failed> {
            let kind = AtomEnum::ATOM;
            let asked = self.c.get_property(false, source, property, kind, 0, FORMS);
            Ok(asked?.reply()?.value32().into_iter().flatten().collect())
        };
        let offered = match data[1] & 1 {
            0 => data[2..].to_vec(),
            _ => atoms(self.atoms.XdndTypeList)?,
        };
        let mut forms = wanted(|at| offered.contains(&self.names[at]));
        forms.reverse();
        let allowed = atoms(self.atoms.XdndActionList)?;
        let allowed = allowed.into_iter().map(|of| self.atoms.effect(of));
        let allowed = allowed.fold(0, |all, of| all | of);
        drag_over::begins();
        self.over = Some(Over {
            source,
            to,
            window: (to != self.own).then_some(to),
            carried: Carried {
                allowed,
                ..Carried::default()
            },
            forms,
            since: None,
            parts: None,
            is_read: false,
            falls: false,
            told: None,
        });
        Ok(())
    }

    /// "XdndPosition": where the pointer is on the screen, the time and the action that the person asks for.
    fn moves(&mut self, [_, _, at, time, action]: [u32; 5]) -> Result<(), Failed> {
        let its = self.atoms.effect(action);
        let over = self.over.as_mut().expect("the caller saw it");
        if over.since.is_none() {
            over.since = Some(time);
            over.carried.allowed |= its;
            self.asks()?;
        }
        let root = self.c.query_tree(self.own)?.reply()?.root;
        let (x, y) = ((at >> 16) as i16, at as i16);
        let to = self.over.as_ref().expect("just seen").to;
        let window = match to == self.own {
            true => self.window_at(root, [x, y])?,
            false => Some(to),
        };
        self.stands_over(window);
        if let Some(window) = window {
            let at = self.c.translate_coordinates(root, window, x, y)?.reply()?;
            self.tells(window, Does::Moves(at.dst_x.into(), at.dst_y.into()));
        }
        self.answers(true)
    }

    /// It is over this one of our windows now.
    fn stands_over(&mut self, window: Option<Window>) {
        let over = self.over.as_mut().expect("the caller saw it");
        let was = std::mem::replace(&mut over.window, window);
        if was == window {
            return;
        }
        drag_over::begins();
        let carried = over.is_read.then(|| over.carried.clone());
        if let Some(was) = was {
            self.tells(was, Does::Leaves);
        }
        if let Some((window, carried)) = window.zip(carried) {
            self.tells(window, Does::Comes(carried));
        }
    }

    /// "XdndStatus", which each place has for an answer, and which follows it where the shell says another thing later.
    fn answers(&mut self, is_asked: bool) -> Result<(), Failed> {
        let does = drag_over::does();
        let action = self.atoms.action(does);
        let Some(over) = self.over.as_mut().filter(|of| of.since.is_some()) else {
            return Ok(());
        };
        if !is_asked && (over.falls || over.told == Some(does)) {
            return Ok(());
        }
        over.told = Some(does);
        // Bit 1: each place is wanted, and not those alone that are outside of a part of the window.
        let flags = u32::from(action != x11rb::NONE) | 2;
        let (source, to) = (over.source, over.to);
        let data = [to, flags, 0, 0, action];
        xdnd::says(self.c, (source, source), self.atoms.XdndStatus, data)
    }

    /// Asks for the next form, or tells the shell of the drag where all came.
    fn asks(&mut self) -> Result<(), Failed> {
        let over = self.over.as_mut().expect("the caller saw it");
        let time = over.since.expect("it came with a place");
        if let Some(form) = over.forms.last() {
            let (atoms, target) = (self.atoms, self.names[*form]);
            let (selection, property) = (atoms.XdndSelection, atoms.TRANSFER);
            self.c
                .convert_selection(self.own, selection, target, property, time)?;
            self.c.flush()?;
            return Ok(());
        }
        over.is_read = true;
        over.carried.is_whole();
        let of = over.window.map(|window| (window, over.carried.clone()));
        if let Some((window, of)) = of {
            self.tells(window, Does::Comes(of));
        }
        self.is_through()
    }

    /// The form that is asked for came, or the first of its parts, or its program does not make it.
    fn converted(&mut self, e: &SelectionNotifyEvent) -> Result<(), Failed> {
        let Some(over) = self.over.as_mut().filter(|of| of.parts.is_none()) else {
            return Ok(());
        };
        // An answer to what was asked for a drag before this one.
        let asked = over.forms.last().map(|at| self.names[*at]);
        if over.since != Some(e.time) || asked != Some(e.target) {
            return Ok(());
        }
        if e.property == x11rb::NONE {
            return self.came(None);
        }
        let (kind, bytes) = self.taken()?;
        if kind == self.atoms.INCR {
            // ICCCM §2.7.2 INCR Properties.
            self.over.as_mut().expect("just seen").parts = Some(Vec::new());
            return Ok(());
        }
        self.came(bytes)
    }

    /// What the property has, which is empty then. No bytes where they are more than the form may have.
    fn taken(&self) -> Result<(Atom, Option<Vec<u8>>), Failed> {
        let form = self.over.as_ref().and_then(|over| over.forms.last());
        let most = form.map_or(0, |at| NAMES[*at].1.most());
        let words = u32::try_from(most / 4).expect("a bound of 32 bits");
        let (own, property) = (self.own, self.atoms.TRANSFER);
        let asked = self
            .c
            .get_property(true, own, property, AtomEnum::ANY, 0, words);
        let of = asked?.reply()?;
        if of.bytes_after > 0 {
            self.c.delete_property(own, property)?;
            self.c.flush()?;
        }
        // Mozilla's programs say that the units of their texts have 16 bits.
        let is_whole = of.bytes_after == 0 && matches!(of.format, 8 | 16);
        Ok((of.type_, is_whole.then_some(of.value)))
    }

    /// A part came. An empty one is the last.
    fn part(&mut self) -> Result<(), Failed> {
        let (_, bytes) = self.taken()?;
        let over = self.over.as_mut().expect("the caller saw it");
        let form = NAMES[*over.forms.last().expect("a form in parts")].1;
        let parts = over.parts.as_mut().expect("the caller saw them");
        match bytes {
            Some(bytes) if bytes.is_empty() => {
                let whole = over.parts.take();
                self.came(whole)
            }
            Some(bytes) if parts.len() + bytes.len() <= form.most() => {
                parts.extend(bytes);
                Ok(())
            }
            _ => {
                over.parts = None;
                self.came(None)
            }
        }
    }

    fn came(&mut self, bytes: Option<Vec<u8>>) -> Result<(), Failed> {
        let over = self.over.as_mut().expect("the caller saw it");
        let form = over.forms.pop().expect("a form was asked for");
        if let Some(bytes) = bytes {
            over.carried.takes(NAMES[form].1, bytes);
        }
        self.asks()
    }

    /// Where it fell and all of it is there, the shell hears so, and its program by "XdndFinished" what became of it.
    fn is_through(&mut self) -> Result<(), Failed> {
        let Some(over) = self.over.take_if(|of| of.falls && of.is_read) else {
            return Ok(());
        };
        // What it does now: the shell is through with it once it hears of the fall.
        let action = self.atoms.action(drag_over::does());
        if let Some(window) = over.window {
            self.tells(window, Does::Falls);
        }
        let is_taken = u32::from(action != x11rb::NONE);
        let data = [over.to, is_taken, action, 0, 0];
        let to = (over.source, over.source);
        xdnd::says(self.c, to, self.atoms.XdndFinished, data)
    }
}
