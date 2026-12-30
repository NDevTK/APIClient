//! What the shell has the person drag, over the windows of other programs on X11: the source's side of XDND, version 5, as Chromium's
//! ui/base/x/x11_drag_drop_client.cc has it. The button that is down gives the pointer to the window that it went down in, so the shell hears of it all the
//! while, and each drag has a connection and a thread of its own that see which window the pointer is over. A window of this process is no such: its
//! shell has the pointer.
//!
//! Residual. Not covered: another window of the browser's, over which a drag does nothing; and the picture of what is dragged outside of the window. The
//! next diffs build: a drag that goes on in the window that the pointer is over, and a window for the picture that the pointer goes through. Absence
//! shows as: a link that cannot be dragged from one window to the other, and that has only the pointer's own shape over other programs.

use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

use x11rb::connection::{Connection, RequestConnection};
use x11rb::protocol::Event;
use x11rb::protocol::xproto::{
    Atom, AtomEnum, ConnectionExt, CreateWindowAux, EventMask, PropMode, Property,
    SELECTION_NOTIFY_EVENT, SelectionNotifyEvent, SelectionRequestEvent, Timestamp, Window,
    WindowClass,
};
use x11rb::rust_connection::RustConnection;
use x11rb::wrapper::ConnectionExt as _;

use crate::drag_over::{Carried, Does, Said, Tells, effect};
use crate::xdnd::{self, Atoms, Failed, OLDEST, VERSION};

/// How often it is looked where the pointer is, and how long a place holds until it is told again: kRepeatMouseMoveTimeout.
const LOOKS: Duration = Duration::from_millis(15);
const AGAIN: Duration = Duration::from_millis(350);
/// How long the other program may say nothing once the button is up, while it asks for nothing either.
const SILENCE: Duration = Duration::from_secs(5);
/// How deep the window of a program may lie in those of a window manager.
const DEEPEST: usize = 32;

enum Command {
    LetsGo,
    GivesUp,
}

/// The drag that is under way.
static DRAG: Mutex<Option<Sender<Command>>> = Mutex::new(None);

/// The shell of this window has this dragged from here on.
pub fn begins(window: Window, carried: Carried, tells: Tells) {
    let (to, commands) = channel();
    let before = DRAG
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .replace(to);
    if let Some(before) = before {
        // One that ended hears nothing.
        let _ = before.send(Command::GivesUp);
    }
    let of = move || {
        let says = |does| {
            tells(Said {
                window: window as usize,
                does,
            });
        };
        let took = Drag::of(&carried, &says).and_then(|mut drag| drag.runs(&commands));
        let took = took.unwrap_or_else(|why| {
            eprintln!("[window] nothing is dragged to another program: {why}");
            Some(0)
        });
        // It is said to who let the button go outside, whatever came between.
        if let Some(effect) = took {
            says(Does::Took(effect));
        }
    };
    let thread = std::thread::Builder::new().name("drag".to_owned());
    if let Err(why) = thread.spawn(of) {
        eprintln!("[window] nothing is dragged to another program: {why}");
    }
}

/// The button is up, over a window of another program. Whether `Does::Took` follows.
pub fn lets_go() -> bool {
    tells_drag(Command::LetsGo)
}

/// The drag is over in this program.
pub fn gives_up() {
    tells_drag(Command::GivesUp);
}

fn tells_drag(command: Command) -> bool {
    let drag = DRAG.lock().unwrap_or_else(PoisonError::into_inner).take();
    drag.is_some_and(|drag| drag.send(command).is_ok())
}

/// A window of another program that takes drags.
#[derive(Clone, Copy, PartialEq, Eq)]
struct Target {
    window: Window,
    /// Who hears the messages for it.
    proxy: Window,
    version: u32,
}

struct Drag<'a> {
    c: RustConnection,
    root: Window,
    own: Window,
    atoms: Atoms,
    /// The names of its forms, each with what that is.
    forms: Vec<(Atom, Vec<u8>)>,
    allowed: u32,
    since: Timestamp,
    says: &'a dyn Fn(Does),
    over: Option<Target>,
    /// Where it was told to be and when, what was answered to that, and whether the answer is still to come.
    told: Option<([i16; 2], Instant)>,
    does: u32,
    waits: bool,
    /// When the button was let go, or the other program asked for something last since.
    dropped: Option<Instant>,
    /// It was let go before the answer to the last place.
    is_let_go: bool,
}

impl<'a> Drag<'a> {
    fn of(carried: &Carried, says: &'a dyn Fn(Does)) -> Result<Drag<'a>, Failed> {
        let (c, screen) = x11rb::connect(None)?;
        let atoms = Atoms::new(&c)?.reply()?;
        let (own, root) = (c.generate_id()?, c.setup().roots[screen].root);
        let aux = CreateWindowAux::new().event_mask(EventMask::PROPERTY_CHANGE);
        let class = WindowClass::INPUT_ONLY;
        c.create_window(0, own, root, 0, 0, 1, 1, 0, class, 0, &aux)?;
        let mut forms = Vec::new();
        for (name, bytes) in carried.forms() {
            forms.push((c.intern_atom(false, name.as_bytes())?.reply()?.atom, bytes));
        }
        let names: Vec<Atom> = forms.iter().map(|of| of.0).collect();
        let actions = [effect::COPY, effect::LINK, effect::MOVE].into_iter();
        let actions = actions.filter(|of| carried.allowed & of != 0);
        let actions: Vec<Atom> = actions.map(|of| atoms.action(of)).collect();
        let (replaces, kind) = (PropMode::REPLACE, AtomEnum::ATOM);
        c.change_property32(replaces, own, atoms.XdndTypeList, kind, &names)?;
        c.change_property32(replaces, own, atoms.XdndActionList, kind, &actions)?;
        c.flush()?;
        // ICCCM §2.1 Acquiring Selection Ownership: by the server's time, which a change of a property says.
        let since = loop {
            if let Event::PropertyNotify(of) = c.wait_for_event()?
                && of.state == Property::NEW_VALUE
            {
                break of.time;
            }
        };
        c.set_selection_owner(own, atoms.XdndSelection, since)?
            .check()?;
        Ok(Drag {
            c,
            root,
            own,
            atoms,
            forms,
            allowed: carried.allowed,
            since,
            says,
            over: None,
            told: None,
            does: 0,
            waits: false,
            dropped: None,
            is_let_go: false,
        })
    }

    /// Until it is over. What became of it, where the button was let go over another program.
    fn runs(&mut self, commands: &Receiver<Command>) -> Result<Option<u32>, Failed> {
        loop {
            while let Some(event) = self.c.poll_for_event()? {
                if let Some(effect) = self.event(&event)? {
                    return Ok(Some(effect));
                }
            }
            match commands.recv_timeout(LOOKS) {
                Ok(Command::GivesUp) => {
                    self.goes(None)?;
                    return Ok(None);
                }
                Ok(Command::LetsGo) => {
                    self.is_let_go = true;
                    self.dropped = Some(Instant::now());
                }
                // Another drag began, or it was let go.
                Err(_) if self.dropped.is_none() => self.looks()?,
                Err(_) => std::thread::sleep(LOOKS),
            }
            if self.is_let_go && !self.waits {
                self.is_let_go = false;
                let Some(over) = self.over.filter(|_| self.does != 0) else {
                    self.goes(None)?;
                    return Ok(Some(0));
                };
                let data = [self.own, 0, self.since, 0, 0];
                self.says_to(over, self.atoms.XdndDrop, data)?;
            }
            if self.dropped.is_some_and(|at| at.elapsed() >= SILENCE) {
                return Ok(Some(0));
            }
        }
    }

    fn says_to(&self, to: Target, kind: Atom, data: [u32; 5]) -> Result<(), Failed> {
        match xdnd::says(&self.c, (to.proxy, to.window), kind, data) {
            // Its window is gone.
            Err(_) => Ok(()),
            is => is,
        }
    }

    /// The pointer went over this window, or out of the one before.
    fn goes(&mut self, to: Option<Target>) -> Result<(), Failed> {
        if self.over == to {
            return Ok(());
        }
        if let Some(over) = self.over {
            self.says_to(over, self.atoms.XdndLeave, [self.own, 0, 0, 0, 0])?;
        }
        (self.over, self.told) = (to, None);
        (self.does, self.waits) = (0, false);
        if let Some(over) = to {
            let first = |at: usize| self.forms.get(at).map_or(x11rb::NONE, |of| of.0);
            let version = over.version.min(VERSION);
            let flags = (version << 24) | u32::from(self.forms.len() > 3);
            let data = [self.own, flags, first(0), first(1), first(2)];
            self.says_to(over, self.atoms.XdndEnter, data)?;
        }
        (self.says)(Does::Outside(to.map(|_| 0)));
        Ok(())
    }

    /// Sees what the pointer is over, and tells that where it is there.
    fn looks(&mut self) -> Result<(), Failed> {
        let of = self.c.query_pointer(self.root)?.reply()?;
        let at = [of.root_x, of.root_y];
        let target = self.target(of.child)?;
        self.goes(target)?;
        let is_told = self
            .told
            .is_some_and(|(there, when)| there == at && when.elapsed() < AGAIN);
        let Some(over) = self.over.filter(|_| !is_told && !self.waits) else {
            return Ok(());
        };
        (self.told, self.waits) = (Some((at, Instant::now())), true);
        let place = (u32::from(at[0] as u16) << 16) | u32::from(at[1] as u16);
        let data = [self.own, 0, place, self.since, self.asked()];
        self.says_to(over, self.atoms.XdndPosition, data)
    }

    /// What it would do by itself: the first that is allowed.
    fn asked(&self) -> Atom {
        let mut all = [effect::COPY, effect::MOVE, effect::LINK].into_iter();
        let first = all.find(|of| self.allowed & of != 0);
        self.atoms.action(first.unwrap_or_default())
    }

    /// The first window that takes drags, from that child of the root on inwards to where the pointer is. None for one of this process.
    fn target(&self, mut window: Window) -> Result<Option<Target>, Failed> {
        for _ in 0..DEEPEST {
            if window == x11rb::NONE {
                return Ok(None);
            }
            if crate::x11_drops::is_own(window) {
                return Ok(None);
            }
            if let Some(found) = self.takes(window) {
                return Ok(Some(found));
            }
            // It may be gone by now.
            let Ok(of) = self.c.query_pointer(window)?.reply() else {
                return Ok(None);
            };
            window = of.child;
        }
        Ok(None)
    }

    fn word(&self, of: Window, name: Atom) -> Option<u32> {
        let kind = AtomEnum::ANY;
        let asked = self.c.get_property(false, of, name, kind, 0, 1).ok()?;
        asked.reply().ok()?.value32()?.next()
    }

    fn takes(&self, window: Window) -> Option<Target> {
        let proxy = self.word(window, self.atoms.XdndProxy);
        // One that names itself is there still: the property stays behind a program that ended.
        let proxy = proxy.filter(|of| self.word(*of, self.atoms.XdndProxy) == Some(*of));
        let proxy = proxy.unwrap_or(window);
        let version = self.word(proxy, self.atoms.XdndAware)?;
        (version >= OLDEST).then_some(Target {
            window,
            proxy,
            version,
        })
    }

    /// What came of it, once that is known.
    fn event(&mut self, event: &Event) -> Result<Option<u32>, Failed> {
        match event {
            Event::ClientMessage(of) if of.format == 32 => {
                let data = of.data.as_data32();
                if self.over.is_none_or(|over| over.window != data[0]) {
                    return Ok(None);
                }
                if of.type_ == self.atoms.XdndStatus {
                    let does = self.atoms.effect(data[4]) & self.allowed;
                    let does = if data[1] & 1 == 0 { 0 } else { does };
                    self.waits = false;
                    if std::mem::replace(&mut self.does, does) != does {
                        (self.says)(Does::Outside(Some(does)));
                    }
                } else if of.type_ == self.atoms.XdndFinished {
                    // Before version 5 it says nothing of that.
                    let is_old = self.over.is_some_and(|over| over.version < VERSION);
                    let does = match is_old {
                        true => self.does,
                        false if data[1] & 1 == 0 => 0,
                        false => self.atoms.effect(data[2]) & self.allowed,
                    };
                    return Ok(self.dropped.map(|_| does));
                }
            }
            Event::SelectionRequest(ask) => {
                if let Some(at) = &mut self.dropped {
                    *at = Instant::now();
                }
                self.gives(ask)?;
            }
            _ => {}
        }
        Ok(None)
    }

    /// ICCCM §2.2 Responsibilities of the Selection Owner.
    fn gives(&self, ask: &SelectionRequestEvent) -> Result<(), Failed> {
        let property = match ask.property {
            x11rb::NONE => ask.target,
            property => property,
        };
        let (to, replaces) = (ask.requestor, PropMode::REPLACE);
        let form = self.forms.iter().find(|of| of.0 == ask.target);
        // The head of the request, and what the server takes in one.
        let most = self.c.maximum_request_bytes().saturating_sub(64);
        let is_given = if ask.target == self.atoms.TARGETS {
            let names: Vec<Atom> = self.forms.iter().map(|of| of.0).collect();
            self.c
                .change_property32(replaces, to, property, AtomEnum::ATOM, &names)?;
            true
        } else if let Some((name, bytes)) = form.filter(|of| of.1.len() <= most) {
            self.c
                .change_property8(replaces, to, property, *name, bytes)?;
            true
        } else {
            false
        };
        let notify = SelectionNotifyEvent {
            response_type: SELECTION_NOTIFY_EVENT,
            sequence: 0,
            time: ask.time,
            requestor: to,
            selection: ask.selection,
            target: ask.target,
            property: if is_given { property } else { x11rb::NONE },
        };
        self.c.send_event(false, to, EventMask::NO_EVENT, notify)?;
        self.c.flush()?;
        Ok(())
    }
}
