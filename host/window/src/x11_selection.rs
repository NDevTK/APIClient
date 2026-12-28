//! The X11 selections (ICCCM §2 Peer-to-Peer Communication by Means of Selections) CLIPBOARD and PRIMARY: what is owned is
//! held here and handed to each client that asks, and what another client owns is asked of it. x11rb is the connection winit
//! already links.
//!
//! One thread waits on a connection and a window of its own for as long as the process runs. A command reaches it as an
//! empty change of the window's own property, whose event also states the server's time, by which ICCCM §2.1 Acquiring
//! Selection Ownership and §2.4 Requesting a Selection date a request.

use std::collections::VecDeque;
use std::error::Error;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use x11rb::connection::Connection;
use x11rb::protocol::Event;
use x11rb::protocol::xfixes::{ConnectionExt as _, SelectionEventMask};
use x11rb::protocol::xproto::{
    Atom, AtomEnum, ChangeWindowAttributesAux, ConnectionExt, CreateWindowAux, EventMask, PropMode,
    Property, PropertyNotifyEvent, SELECTION_NOTIFY_EVENT, SelectionNotifyEvent,
    SelectionRequestEvent, Timestamp, Window, WindowClass,
};
use x11rb::rust_connection::RustConnection;
use x11rb::wrapper::ConnectionExt as _;

use super::{
    Contents, Done, MOST, MOST_CUSTOM, MOST_MARKUP, MOST_PICTURE, Markup, Picture, Selection, Stamp,
};

x11rb::atom_manager! {
    Atoms: AtomsCookie {
        CLIPBOARD, TARGETS, TIMESTAMP, UTF8_STRING, INCR,
        MIME: b"text/plain;charset=utf-8",
        HTML: b"text/html",
        PNG: b"image/png",
        CUSTOM: b"chromium/x-web-custom-data",
        COMMAND: b"_APICLIENT_COMMAND",
        TRANSFER: b"_APICLIENT_TRANSFER",
        MARKUP: b"_APICLIENT_MARKUP",
        PICTURE: b"_APICLIENT_PICTURE",
        OWN: b"_APICLIENT_CUSTOM",
        OFFERS: b"_APICLIENT_OFFERS",
    }
}

type Failed = Box<dyn Error>;

/// How long the program that holds a selection may send nothing before it is given up: Chromium's
/// ui/base/x/selection_requester.cc's kRequestTimeout, 159.0.8154.112.
const SILENCE: Duration = Duration::from_secs(5);

enum Command {
    Write(Selection, Contents, Sender<Result<(), String>>),
    Read(Selection, Stamp, Done),
    /// The `Stamp` of this number is of what is there now.
    Stamps(u64),
    /// Read `0` has heard nothing for SILENCE.
    Silent(u64),
}

/// Another thread's way to the selections' thread.
struct Link {
    connection: Arc<RustConnection>,
    window: Window,
    atoms: Atoms,
    commands: Arc<Mutex<Sender<Command>>>,
    /// Whether the server tells of each change of owner, by the XFixes extension.
    counts: bool,
}

/// The numbers that `stamp` gave.
static STAMPS: AtomicU64 = AtomicU64::new(0);

/// For how many of the last ones the thread knows what they were of.
const STAMPED: usize = 64;

/// XFixes §6 "Selection Tracking", from version 1 on.
fn counts(c: &RustConnection, window: Window, atoms: Atoms) -> Result<(), Failed> {
    c.xfixes_query_version(1, 0)?.reply()?;
    for selection in [atoms.CLIPBOARD, AtomEnum::PRIMARY.into()] {
        let all = SelectionEventMask::SET_SELECTION_OWNER
            | SelectionEventMask::SELECTION_WINDOW_DESTROY
            | SelectionEventMask::SELECTION_CLIENT_CLOSE;
        c.xfixes_select_selection_input(window, selection, all)?
            .check()?;
    }
    Ok(())
}

static LINK: Mutex<Option<Link>> = Mutex::new(None);

impl Link {
    fn send(&self, command: Command) -> Result<(), Failed> {
        post(
            &self.commands,
            &self.connection,
            self.window,
            self.atoms,
            command,
        )
    }
}

/// `command` handed to the selections' thread, and that one woken, whose event states the time it was at. Both happen
/// under the lock, so the k-th event is the k-th command's: one taken at an earlier event would be answered before
/// what the server had sent by its own, such as another program's taking the clipboard.
fn post(
    commands: &Mutex<Sender<Command>>,
    c: &RustConnection,
    window: Window,
    atoms: Atoms,
    command: Command,
) -> Result<(), Failed> {
    let commands = commands.lock().unwrap_or_else(PoisonError::into_inner);
    commands.send(command).map_err(|_| "the X server is gone")?;
    c.change_property8(
        PropMode::APPEND,
        window,
        atoms.COMMAND,
        AtomEnum::STRING,
        &[],
    )?;
    c.flush()?;
    Ok(())
}

fn open() -> Result<Link, Failed> {
    let (connection, screen) = x11rb::connect(None)?;
    let atoms = Atoms::new(&connection)?.reply()?;
    let window = connection.generate_id()?;
    let root = connection.setup().roots[screen].root;
    let aux = CreateWindowAux::new().event_mask(EventMask::PROPERTY_CHANGE);
    connection.create_window(
        0,
        window,
        root,
        0,
        0,
        1,
        1,
        0,
        WindowClass::INPUT_ONLY,
        0,
        &aux,
    )?;
    let counts = counts(&connection, window, atoms).is_ok();
    let connection = Arc::new(connection);
    let (commands, taken) = channel();
    let commands = Arc::new(Mutex::new(commands));
    let mut thread = Selections {
        c: Arc::clone(&connection),
        window,
        atoms,
        commands: taken,
        own: Arc::clone(&commands),
        held: [None, None],
        reads: VecDeque::new(),
        sends: Vec::new(),
        asked: 0,
        changes: [0; 2],
        stamps: VecDeque::new(),
    };
    std::thread::Builder::new()
        .name("clipboard".to_owned())
        .spawn(move || {
            // The connection's end is the X server's, which has no client left to answer.
            while let Ok(event) = thread.c.wait_for_event() {
                // A request to a client that went away meanwhile is an error of its window alone.
                let _ = thread.event(&event);
            }
        })?;
    Ok(Link {
        connection,
        window,
        atoms,
        commands,
        counts,
    })
}

/// `command` sent to the selections' thread, started where none runs. A connection that failed is not kept, so the next
/// command opens another.
fn send(command: Command) -> Result<(), String> {
    let mut link = LINK.lock().unwrap_or_else(PoisonError::into_inner);
    let held = match link.take() {
        Some(l) => l,
        None => open().map_err(|e| e.to_string())?,
    };
    held.send(command).map_err(|e| e.to_string())?;
    *link = Some(held);
    Ok(())
}

pub fn write(on: Selection, contents: Contents) -> Result<(), String> {
    let (to, answer) = channel();
    send(Command::Write(on, contents, to))?;
    answer
        .recv()
        .unwrap_or_else(|_| Err("the X server is gone".to_owned()))
}

/// The number of a mark among the changes of the owner. It is made where the thread hears of the command: by then it heard of all that the server
/// did before, so what another program copied is in it however late the thread runs. None where the server does not tell of the changes.
pub fn stamp(_: Selection) -> Option<u64> {
    let mut link = LINK.lock().unwrap_or_else(PoisonError::into_inner);
    if link.is_none() {
        *link = Some(open().ok()?);
    }
    link.as_ref().filter(|link| link.counts)?;
    drop(link);
    let n = STAMPS.fetch_add(1, Ordering::Relaxed);
    send(Command::Stamps(n)).ok()?;
    Some(n)
}

pub fn read(on: Selection, of: Stamp, done: Done) {
    // One that cannot be sent is dropped with its asker, which the drop answers.
    let _ = send(Command::Read(
        on,
        of,
        Box::new(Once(Some(done)).into_done()),
    ));
}

/// The places among `Selections::targets`: what the owner has at all, the texts, the best first, the markup, the picture and the types
/// of a site's own.
const OFFERS: usize = 0;
const FIRST: usize = 1;
const LATIN: usize = 3;
const MARKUP: usize = 4;
const PICTURE: usize = 5;
const CUSTOM: usize = 6;

/// The most bytes that the conversion of this place among `Selections::targets` brings.
fn most(target: usize) -> usize {
    match target {
        MARKUP => MOST_MARKUP,
        PICTURE => MOST_PICTURE,
        CUSTOM => MOST_CUSTOM,
        _ => MOST,
    }
}

/// Markup of any program, as Chrome reads it from UTF-8, or by the mark of UTF-16 at its beginning, which older programs write.
fn markup(bytes: &[u8]) -> String {
    let text = match bytes {
        [0xFF, 0xFE, units @ ..] => {
            let units = units.as_chunks().0.iter().map(|of| u16::from_le_bytes(*of));
            String::from_utf16_lossy(&units.collect::<Vec<_>>())
        }
        _ => String::from_utf8_lossy(bytes).into_owned(),
    };
    text.trim_end_matches('\0').to_owned()
}

/// A `Done` answered with nothing where it is dropped unanswered, as when the X server goes.
struct Once(Option<Done>);

impl Once {
    fn into_done(mut self) -> impl FnOnce(Contents) + Send {
        move |contents| {
            let done = self.0.take().expect("a read is answered once");
            done(contents);
        }
    }
}

impl Drop for Once {
    fn drop(&mut self) {
        if let Some(done) = self.0.take() {
            done(Contents::default());
        }
    }
}

/// What is owned, and the time it was from.
struct Held {
    contents: Contents,
    since: Timestamp,
}

/// What a client gets in pieces, each once it has the one before: ICCCM §2.7.2 INCR Properties.
struct Gift {
    to: Window,
    property: Atom,
    target: Atom,
    bytes: Vec<u8>,
    /// How many it has, and None once it was told that these are all.
    sent: Option<usize>,
}

/// The bytes of a piece.
const PIECE: usize = 1 << 18;

/// What another client was asked for: its text, then its markup, and its picture.
struct Read {
    n: u64,
    on: Selection,
    done: Done,
    /// The conversion asked, in `Selections::targets`' order.
    target: usize,
    /// Those that the owner makes, where it says so: ICCCM §2.6.2 Target Atoms.
    offers: Option<Vec<Atom>>,
    found: Contents,
    /// How often the selection had changed its owner as the read began.
    changes: u64,
    /// What came of a text sent in parts (ICCCM §2.7.2 INCR Properties); None until its first.
    parts: Option<Vec<u8>>,
    /// How often its owner was heard, and u64::MAX once the read has ended.
    heard: Arc<AtomicU64>,
}

struct Selections {
    c: Arc<RustConnection>,
    window: Window,
    atoms: Atoms,
    commands: Receiver<Command>,
    own: Arc<Mutex<Sender<Command>>>,
    /// By Selection's order.
    held: [Option<Held>; 2],
    /// The first is asked; the others wait for it, since each is answered in the one property.
    reads: VecDeque<Read>,
    sends: Vec<Gift>,
    asked: u64,
    /// How often each selection changed its owner, by Selection's order, and how often it had where the last stamps were made, by their numbers.
    changes: [u64; 2],
    stamps: VecDeque<(u64, [u64; 2])>,
}

impl Selections {
    fn atom(&self, s: Selection) -> Atom {
        match s {
            Selection::Clipboard => self.atoms.CLIPBOARD,
            Selection::Primary => AtomEnum::PRIMARY.into(),
        }
    }

    fn of(&self, atom: Atom) -> Option<Selection> {
        [Selection::Clipboard, Selection::Primary]
            .into_iter()
            .find(|s| self.atom(*s) == atom)
    }

    /// Whether the owner is the one it was as `of` was made.
    fn stands(&self, on: Selection, of: Stamp) -> bool {
        let is_so = |n| {
            let made = self.stamps.iter().find(|made| made.0 == n);
            made.is_some_and(|made| made.1[on as usize] == self.changes[on as usize])
        };
        of.0.is_none_or(is_so)
    }

    /// The conversions that are asked for, one after the other.
    fn targets(&self) -> [Atom; CUSTOM + 1] {
        [
            self.atoms.TARGETS,
            self.atoms.UTF8_STRING,
            self.atoms.MIME,
            AtomEnum::STRING.into(),
            self.atoms.HTML,
            self.atoms.PNG,
            self.atoms.CUSTOM,
        ]
    }

    /// The property that the first read's answer comes in: another one for each form, as the parts of one that was given up go on coming in its own.
    fn transfer(&self) -> Atom {
        match self.reads.front().map(|r| r.target) {
            Some(OFFERS) => self.atoms.OFFERS,
            Some(MARKUP) => self.atoms.MARKUP,
            Some(PICTURE) => self.atoms.PICTURE,
            Some(CUSTOM) => self.atoms.OWN,
            _ => self.atoms.TRANSFER,
        }
    }

    fn event(&mut self, event: &Event) -> Result<(), Failed> {
        match event {
            Event::PropertyNotify(e) if e.window == self.window => self.property(e),
            Event::PropertyNotify(e) if e.state == Property::DELETE => self.sends(e),
            Event::DestroyNotify(e) => {
                self.sends.retain(|send| send.to != e.window);
                Ok(())
            }
            Event::SelectionRequest(ask) => self.answer(ask),
            Event::SelectionClear(e) => {
                if let Some(s) = self.of(e.selection) {
                    self.held[s as usize] = None;
                }
                Ok(())
            }
            Event::XfixesSelectionNotify(e) => {
                if let Some(s) = self.of(e.selection) {
                    self.changes[s as usize] += 1;
                }
                Ok(())
            }
            Event::SelectionNotify(e) if e.requestor == self.window => self.converted(e),
            _ => Ok(()),
        }
    }

    /// A client took what one of its properties had, which may be a piece that another follows.
    fn sends(&mut self, e: &PropertyNotifyEvent) -> Result<(), Failed> {
        let is_its = |send: &Gift| (send.to, send.property) == (e.window, e.atom);
        let Some(at) = self.sends.iter().position(is_its) else {
            return Ok(());
        };
        let send = &mut self.sends[at];
        let Some(sent) = send.sent else {
            self.sends.remove(at);
            return Ok(());
        };
        let to = send.bytes.len().min(sent + PIECE);
        // An empty one says that there are no more.
        let piece = &send.bytes[sent..to];
        send.sent = (!piece.is_empty()).then_some(to);
        self.c.change_property8(
            PropMode::REPLACE,
            send.to,
            send.property,
            send.target,
            piece,
        )?;
        self.c.flush()?;
        Ok(())
    }

    /// Has a client have these bytes in its property, or the first word of them.
    fn gives(
        &mut self,
        ask: &SelectionRequestEvent,
        property: Atom,
        bytes: Vec<u8>,
    ) -> Result<(), Failed> {
        let (to, target) = (ask.requestor, ask.target);
        if bytes.len() <= PIECE {
            self.c
                .change_property8(PropMode::REPLACE, to, property, target, &bytes)?;
            return Ok(());
        }
        let hears = EventMask::PROPERTY_CHANGE | EventMask::STRUCTURE_NOTIFY;
        let aux = ChangeWindowAttributesAux::new().event_mask(hears);
        self.c.change_window_attributes(to, &aux)?;
        let count = [u32::try_from(bytes.len()).expect("a form of 32 bits")];
        self.c
            .change_property32(PropMode::REPLACE, to, property, self.atoms.INCR, &count)?;
        self.sends
            .retain(|send| (send.to, send.property) != (to, property));
        self.sends.push(Gift {
            to,
            property,
            target,
            bytes,
            sent: Some(0),
        });
        Ok(())
    }

    fn property(&mut self, e: &PropertyNotifyEvent) -> Result<(), Failed> {
        if e.state != Property::NEW_VALUE {
            return Ok(());
        }
        if e.atom == self.atoms.COMMAND {
            // Another client can write the property too, and brings no command.
            let Ok(command) = self.commands.try_recv() else {
                return Ok(());
            };
            match command {
                Command::Write(on, contents, to) => {
                    let owned = self.own(on, contents, e.time).map_err(|e| e.to_string());
                    // An asker that has gone takes nothing.
                    let _ = to.send(owned);
                }
                Command::Stamps(n) => {
                    if self.stamps.len() == STAMPED {
                        self.stamps.pop_front();
                    }
                    self.stamps.push_back((n, self.changes));
                }
                Command::Read(on, of, _) if !self.stands(on, of) => {}
                Command::Read(on, _, done) => self.read(on, done, e.time)?,
                Command::Silent(n) => {
                    if self.reads.front().is_some_and(|r| r.n == n) {
                        self.end(e.time)?;
                    }
                }
            }
            return Ok(());
        }
        let parted = self.reads.front().is_some_and(|r| r.parts.is_some());
        if e.atom == self.transfer() && parted {
            return self.part(e.time);
        }
        Ok(())
    }

    fn own(&mut self, on: Selection, contents: Contents, time: Timestamp) -> Result<(), Failed> {
        let selection = self.atom(on);
        self.c.set_selection_owner(self.window, selection, time)?;
        if self.c.get_selection_owner(selection)?.reply()?.owner != self.window {
            return Err("another program holds the clipboard".into());
        }
        self.held[on as usize] = Some(Held {
            contents,
            since: time,
        });
        Ok(())
    }

    /// ICCCM §2.2 Responsibilities of the Selection Owner: the conversion stored in the property the asker names, then a
    /// SelectionNotify that says so, or that none was made.
    /// Named residual. Not covered: MULTIPLE, which §2.6.2 Target Atoms asks of every owner. Next diff: each pair of its
    /// list converted here. Absence shows as a program that asks for several conversions at once pasting nothing.
    fn answer(&mut self, ask: &SelectionRequestEvent) -> Result<(), Failed> {
        let held = self
            .of(ask.selection)
            .and_then(|s| self.held[s as usize].as_ref());
        // An obsolete asker names no property and reads the target's.
        let property: Atom = if ask.property == x11rb::NONE {
            ask.target
        } else {
            ask.property
        };
        let text = held.and_then(|h| h.contents.text.as_ref());
        let latin: Option<Vec<u8>> = text.and_then(|text| {
            let bytes = text.chars().map(|c| u8::try_from(c).ok());
            bytes.collect()
        });
        let html = held.and_then(|h| h.contents.html.as_ref());
        let picture = held.and_then(|h| h.contents.picture.as_ref());
        let custom = held.and_then(|h| h.contents.custom.as_deref());
        let made = match held {
            Some(_) if ask.target == self.atoms.TARGETS => {
                let mut targets = vec![self.atoms.TARGETS, self.atoms.TIMESTAMP];
                let end = match (text, &latin) {
                    (None, _) => FIRST,
                    (_, None) => LATIN,
                    _ => LATIN + 1,
                };
                targets.extend(&self.targets()[FIRST..end]);
                targets.extend(html.map(|_| self.atoms.HTML));
                targets.extend(picture.map(|_| self.atoms.PNG));
                targets.extend(custom.map(|_| self.atoms.CUSTOM));
                self.atoms_property(ask.requestor, property, AtomEnum::ATOM, &targets)?;
                property
            }
            Some(h) if ask.target == self.atoms.TIMESTAMP => {
                self.atoms_property(ask.requestor, property, AtomEnum::INTEGER, &[h.since])?;
                property
            }
            Some(_) if self.targets()[FIRST..].contains(&ask.target) => {
                let latin_asked = ask.target == Atom::from(AtomEnum::STRING);
                let bytes = match ask.target {
                    _ if latin_asked => latin.as_deref(),
                    target if target == self.atoms.HTML => html.map(|html| html.text.as_bytes()),
                    target if target == self.atoms.PNG => picture.map(|of| &of.file[..]),
                    target if target == self.atoms.CUSTOM => custom,
                    _ => text.map(String::as_bytes),
                };
                match bytes.map(<[u8]>::to_vec) {
                    Some(bytes) => {
                        self.gives(ask, property, bytes)?;
                        property
                    }
                    None => x11rb::NONE,
                }
            }
            _ => x11rb::NONE,
        };
        let notify = SelectionNotifyEvent {
            response_type: SELECTION_NOTIFY_EVENT,
            sequence: 0,
            time: ask.time,
            requestor: ask.requestor,
            selection: ask.selection,
            target: ask.target,
            property: made,
        };
        self.c
            .send_event(false, ask.requestor, EventMask::NO_EVENT, notify)?;
        self.c.flush()?;
        Ok(())
    }

    fn atoms_property(
        &self,
        window: Window,
        property: Atom,
        kind: AtomEnum,
        values: &[u32],
    ) -> Result<(), Failed> {
        self.c
            .change_property32(PropMode::REPLACE, window, property, kind, values)?;
        Ok(())
    }

    /// The text on `on` asked for, or answered where it is held here.
    fn read(&mut self, on: Selection, done: Done, time: Timestamp) -> Result<(), Failed> {
        if let Some(h) = &self.held[on as usize] {
            done(h.contents.clone());
            return Ok(());
        }
        self.asked += 1;
        self.reads.push_back(Read {
            n: self.asked,
            on,
            done,
            target: OFFERS,
            offers: None,
            found: Contents::default(),
            changes: self.changes[on as usize],
            parts: None,
            heard: Arc::new(AtomicU64::new(0)),
        });
        if self.reads.len() == 1 {
            self.ask(time)?;
        }
        Ok(())
    }

    /// The first read's text asked of the selection's owner, and the read given up once that one is silent.
    fn ask(&mut self, time: Timestamp) -> Result<(), Failed> {
        let Some(r) = self.reads.front() else {
            return Ok(());
        };
        if r.target == OFFERS {
            let (n, heard, own) = (r.n, Arc::clone(&r.heard), self.own.clone());
            let (c, window, atoms) = (Arc::clone(&self.c), self.window, self.atoms);
            std::thread::Builder::new()
                .name("clipboard wait".to_owned())
                .spawn(move || {
                    let mut last = 0;
                    loop {
                        std::thread::sleep(SILENCE);
                        match heard.load(Ordering::Relaxed) {
                            u64::MAX => return,
                            now if now == last => break,
                            now => last = now,
                        }
                    }
                    // The thread that waits on the connection goes with it.
                    let _ = post(&own, &c, window, atoms, Command::Silent(n));
                })?;
        }
        let target = self.targets()[r.target];
        self.c
            .convert_selection(self.window, self.atom(r.on), target, self.transfer(), time)?;
        self.c.flush()?;
        Ok(())
    }

    /// The owner's answer to the first read: its text, the first of its parts, or that it makes no such conversion.
    fn converted(&mut self, e: &SelectionNotifyEvent) -> Result<(), Failed> {
        let targets = self.targets();
        let Some(r) = self.reads.front_mut() else {
            return Ok(());
        };
        // An answer to a read that was given up.
        if e.target != targets[r.target] || r.parts.is_some() {
            return Ok(());
        }
        r.heard.fetch_add(1, Ordering::Relaxed);
        if e.property == x11rb::NONE {
            return self.next(None, e.time);
        }
        if r.target == OFFERS {
            /// Words of a list, of which no program needs so many.
            const MOST_OFFERS: u32 = 1 << 12;
            let (window, property) = (self.window, self.atoms.OFFERS);
            let all =
                (self.c).get_property(true, window, property, AtomEnum::ANY, 0, MOST_OFFERS)?;
            let all = all.reply()?;
            let r = self.reads.front_mut().expect("the read just answered");
            let is_list = all.type_ != self.atoms.INCR;
            r.offers = all.value32().filter(|_| is_list).map(Iterator::collect);
            return self.next(None, e.time);
        }
        let (kind, bytes) = self.taken()?;
        if kind == self.atoms.INCR {
            let r = self.reads.front_mut().expect("the read just answered");
            r.parts = Some(Vec::new());
            return Ok(());
        }
        self.next(Some(bytes), e.time)
    }

    /// The transfer's property, which reading it deletes: of a text in parts, the word for the next.
    fn taken(&self) -> Result<(Atom, Vec<u8>), Failed> {
        // One word past the most, so a longer text is known to be.
        let target = self.reads.front().map_or(0, |r| r.target);
        let most = u32::try_from(most(target) / 4 + 1).expect("a bound of 32 bits");
        let property = self.transfer();
        let p = self
            .c
            .get_property(true, self.window, property, AtomEnum::ANY, 0, most)?
            .reply()?;
        if p.bytes_after > 0 {
            self.c.delete_property(self.window, property)?;
        }
        let bytes = if p.format == 8 { p.value } else { Vec::new() };
        Ok((p.type_, bytes))
    }

    fn part(&mut self, time: Timestamp) -> Result<(), Failed> {
        let (_, bytes) = self.taken()?;
        let r = self.reads.front_mut().expect("a part is of the first read");
        r.heard.fetch_add(1, Ordering::Relaxed);
        let parts = r.parts.as_mut().expect("a text in parts");
        if !bytes.is_empty() && parts.len() + bytes.len() <= most(r.target) {
            parts.extend(bytes);
            return Ok(());
        }
        // An empty part is the last.
        let whole = bytes.is_empty().then(|| std::mem::take(parts));
        if whole.is_none() {
            // It is as long in every other encoding.
            r.target = r.target.max(LATIN);
        }
        self.next(whole, time)
    }

    /// What one conversion of the first read brought, or that it brought nothing, and the next one asked, or the read's end.
    fn next(&mut self, bytes: Option<Vec<u8>>, time: Timestamp) -> Result<(), Failed> {
        let targets = self.targets();
        let r = self.reads.front_mut().expect("the read just answered");
        let longest = most(r.target).max(MOST_MARKUP);
        let bytes = bytes.filter(|bytes| bytes.len() <= longest);
        r.parts = None;
        // Its bytes in the encoding that the target names, and Latin-1 can grow past the bound as UTF-8.
        match (r.target, bytes) {
            (PICTURE, Some(file)) if !file.is_empty() => {
                r.found.picture = Some(Picture { file, bitmap: None });
            }
            (CUSTOM, bytes) => r.found.custom = bytes,
            (PICTURE, _) => {}
            (MARKUP, Some(bytes)) => {
                let text = Some(markup(&bytes)).filter(|text| text.len() <= MOST_MARKUP);
                r.found.html = text.map(|text| Markup { text, part: None });
            }
            (target, Some(bytes)) => {
                let text = match target == LATIN {
                    true => Some(bytes.into_iter().map(char::from).collect()),
                    false => String::from_utf8(bytes).ok(),
                };
                r.found.text = text.filter(|text: &String| text.len() <= MOST);
                r.target = LATIN;
            }
            _ => {}
        }
        let offers = r.offers.as_ref();
        let is_there = |at: &usize| offers.is_none_or(|all| all.contains(&targets[*at]));
        r.target = (r.target + 1..=CUSTOM).find(is_there).unwrap_or(CUSTOM + 1);
        match r.target {
            0..=CUSTOM => self.ask(time),
            _ => self.end(time),
        }
    }

    /// The first read answered with what was found, and the next one asked. What two programs put there is nothing.
    fn end(&mut self, time: Timestamp) -> Result<(), Failed> {
        let r = self.reads.pop_front().expect("a read that ends was asked");
        r.heard.store(u64::MAX, Ordering::Relaxed);
        let is_one = r.changes == self.changes[r.on as usize];
        (r.done)(if is_one { r.found } else { Contents::default() });
        self.ask(time)
    }
}

/// Two programs are two `Link`s here. Each needs an X server, `DISPLAY=:99 cargo test -p apiclient-window -- --ignored`.
#[cfg(test)]
mod tests {
    use super::*;

    /// The server has one clipboard, which one test holds at a time.
    static SERVER: Mutex<()> = Mutex::new(());

    fn write(l: &Link, on: Selection, text: &str) {
        let (to, answer) = channel();
        l.send(Command::Write(on, Contents::of_text(text), to))
            .expect("sent");
        answer.recv().expect("answered").expect("owned");
    }

    fn read(l: &Link, on: Selection) -> Option<String> {
        let (to, answer) = channel();
        let done = move |c: Contents| to.send(c.text).expect("the reader waits");
        l.send(Command::Read(on, Stamp::default(), Box::new(done)))
            .expect("sent");
        answer.recv().expect("answered")
    }

    #[test]
    #[ignore = "needs an X server"]
    fn a_text_reaches_another_program() {
        let _held = SERVER.lock().unwrap_or_else(PoisonError::into_inner);
        let (a, b) = (open().expect("a client"), open().expect("another"));
        let long = "0123456789abcdé\n".repeat(MOST / 17);
        for text in ["one\ttwo\r\n", "漢 é", "", &long] {
            write(&a, Selection::Clipboard, text);
            assert_eq!(read(&b, Selection::Clipboard).as_deref(), Some(text));
            assert_eq!(read(&a, Selection::Clipboard).as_deref(), Some(text));
        }
        assert_eq!(read(&b, Selection::Primary), None, "nobody owns it");
        write(&a, Selection::Primary, "selected");
        write(&b, Selection::Clipboard, "taken over");
        assert_eq!(
            read(&a, Selection::Clipboard).as_deref(),
            Some("taken over")
        );
        assert_eq!(read(&b, Selection::Primary).as_deref(), Some("selected"));
    }

    #[test]
    #[ignore = "needs an X server"]
    fn each_form_goes_with_the_text() {
        let _held = SERVER.lock().unwrap_or_else(PoisonError::into_inner);
        let (a, b) = (open().expect("a client"), open().expect("another"));
        let long = "<b>é</b>".repeat(MOST_MARKUP / 9);
        for (text, html, picture) in [
            (Some("é"), Some("<b>é</b>"), None),
            (None, Some("<b>é</b>"), Some(5)),
            (Some("a"), Some(&long[..]), Some(PIECE)),
            (Some("a"), None, Some(2 * PIECE)),
            (None, None, Some(18_000_001)),
        ] {
            let html = html.map(|html| Markup {
                text: html.to_owned(),
                part: None,
            });
            let contents = Contents {
                text: text.map(str::to_owned),
                html,
                picture: picture.map(|length| Picture {
                    file: (0..length).map(|at| (at % 251) as u8).collect(),
                    bitmap: None,
                }),
                custom: picture.map(|length| vec![7; length.min(MOST_CUSTOM)]),
            };
            let (to, answer) = channel();
            let command = Command::Write(Selection::Clipboard, contents.clone(), to);
            a.send(command).expect("sent");
            answer.recv().expect("answered").expect("owned");
            let (to, answer) = channel();
            let done = move |c: Contents| to.send(c).expect("the reader waits");
            let read = Command::Read(Selection::Clipboard, Stamp::default(), Box::new(done));
            b.send(read).expect("sent");
            assert!(answer.recv().expect("answered") == contents);
        }
    }

    #[test]
    fn markup_of_an_older_program_is_read_by_its_mark() {
        let units = "\u{FEFF}<b>é</b>\0".encode_utf16();
        let bytes: Vec<u8> = units.flat_map(u16::to_le_bytes).collect();
        assert_eq!(markup(&bytes), "<b>é</b>");
        assert_eq!(markup("<b>é</b>\0".as_bytes()), "<b>é</b>");
        assert_eq!(markup(b"\xFF\xFEa"), "");
        assert_eq!(markup(b"<b>\xE9"), "<b>\u{FFFD}");
    }

    #[test]
    #[ignore = "needs an X server"]
    fn a_read_is_of_the_text_that_was_there() {
        let _held = SERVER.lock().unwrap_or_else(PoisonError::into_inner);
        let another = open().expect("a client");
        let gets = |of| {
            let (to, answer) = channel();
            super::read(
                Selection::Clipboard,
                of,
                Box::new(move |c: Contents| to.send(c.text).expect("the reader waits")),
            );
            answer.recv().expect("answered")
        };
        let mut first = Stamp::default();
        for text in ["one", "two", "first"] {
            write(&another, Selection::Clipboard, text);
            first = Stamp(stamp(Selection::Clipboard));
            assert!(first.0.is_some(), "the server has XFixes");
            assert_eq!(gets(first).as_deref(), Some(text));
        }
        write(&another, Selection::Clipboard, "second");
        assert_eq!(gets(first), None, "another text is there");
        assert_eq!(gets(Stamp::default()).as_deref(), Some("second"));
    }

    /// An owner that speaks only Latin-1, or sends its text in parts (ICCCM §2.7.2 INCR Properties), or answers nothing.
    #[test]
    #[ignore = "needs an X server"]
    fn a_text_is_read_as_its_owner_sends_it() {
        let _held = SERVER.lock().unwrap_or_else(PoisonError::into_inner);
        let reader = open().expect("a client");
        let owner = |make: fn(
            &RustConnection,
            Atoms,
            &SelectionRequestEvent,
            &mut Vec<Vec<u8>>,
        ) -> Atom| {
            let (c, screen) = x11rb::connect(None).expect("an owner");
            let atoms = Atoms::new(&c).unwrap().reply().unwrap();
            let window = c.generate_id().unwrap();
            let root = c.setup().roots[screen].root;
            let aux = CreateWindowAux::new();
            c.create_window(
                0,
                window,
                root,
                0,
                0,
                1,
                1,
                0,
                WindowClass::INPUT_ONLY,
                0,
                &aux,
            )
            .unwrap();
            c.set_selection_owner(window, atoms.CLIPBOARD, x11rb::CURRENT_TIME)
                .unwrap()
                .check()
                .unwrap();
            std::thread::spawn(move || {
                let mut parts = Vec::new();
                let mut asker = 0;
                while let Ok(e) = c.wait_for_event() {
                    match e {
                        Event::SelectionRequest(ask) => {
                            asker = ask.requestor;
                            let property = match ask.target == atoms.TARGETS {
                                true => x11rb::NONE,
                                false => make(&c, atoms, &ask, &mut parts),
                            };
                            let notify = SelectionNotifyEvent {
                                response_type: SELECTION_NOTIFY_EVENT,
                                sequence: 0,
                                time: ask.time,
                                requestor: ask.requestor,
                                selection: ask.selection,
                                target: ask.target,
                                property,
                            };
                            c.send_event(false, ask.requestor, EventMask::NO_EVENT, notify)
                                .unwrap();
                        }
                        Event::PropertyNotify(p) if p.state == Property::DELETE => {
                            if p.atom == atoms.TRANSFER && !parts.is_empty() {
                                let part = parts.remove(0);
                                c.change_property8(
                                    PropMode::REPLACE,
                                    asker,
                                    atoms.TRANSFER,
                                    atoms.UTF8_STRING,
                                    &part,
                                )
                                .unwrap();
                            }
                        }
                        Event::SelectionClear(_) => return,
                        _ => {}
                    }
                    c.flush().unwrap();
                }
            });
        };
        owner(|c, _, ask, _| {
            let latin = Atom::from(AtomEnum::STRING);
            if ask.target != latin {
                return x11rb::NONE;
            }
            c.change_property8(
                PropMode::REPLACE,
                ask.requestor,
                ask.property,
                latin,
                b"caf\xe9",
            )
            .unwrap();
            ask.property
        });
        assert_eq!(read(&reader, Selection::Clipboard).as_deref(), Some("café"));
        owner(|c, atoms, ask, parts| {
            *parts = vec![b"in ".to_vec(), b"parts".to_vec(), Vec::new()];
            let aux = x11rb::protocol::xproto::ChangeWindowAttributesAux::new()
                .event_mask(EventMask::PROPERTY_CHANGE);
            c.change_window_attributes(ask.requestor, &aux).unwrap();
            c.change_property32(
                PropMode::REPLACE,
                ask.requestor,
                ask.property,
                atoms.INCR,
                &[8],
            )
            .unwrap();
            ask.property
        });
        assert_eq!(
            read(&reader, Selection::Clipboard).as_deref(),
            Some("in parts")
        );
        owner(|c, atoms, ask, parts| {
            *parts = vec![vec![b'x'; 1 << 19]; 4];
            let aux = x11rb::protocol::xproto::ChangeWindowAttributesAux::new()
                .event_mask(EventMask::PROPERTY_CHANGE);
            c.change_window_attributes(ask.requestor, &aux).unwrap();
            c.change_property32(
                PropMode::REPLACE,
                ask.requestor,
                ask.property,
                atoms.INCR,
                &[8],
            )
            .unwrap();
            ask.property
        });
        assert_eq!(read(&reader, Selection::Clipboard), None, "past the bound");
        owner(|_, _, _, _| x11rb::NONE);
        assert_eq!(read(&reader, Selection::Clipboard), None, "no text there");
        owner(|_, _, _, _| {
            loop {
                std::thread::sleep(SILENCE);
            }
        });
        assert_eq!(read(&reader, Selection::Clipboard), None, "a silent owner");
    }
}
