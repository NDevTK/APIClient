//! The selections of a Wayland session: wl_data_device's (the Wayland protocol, "wl_data_device_manager") as the clipboard and that of
//! `primary-selection-unstable-v1`. A compositor tells them to the client whose window has the keys, and takes them from it by the serial of an
//! input that it had, so they are asked for on the connection of winit's windows, by a listener with a queue and a thread of its own.
//!
//! wayland-client and the protocols' declarations are the versions that winit has locked. A client of our own could not share that
//! connection, whose reading libwayland parts among its queues. They go as the window's input becomes this crate's own, with winit's.
//!
//! What is dragged over a window comes to the same device, "wl_data_device: drag-and-drop", which winit leaves alone, and what the shell has dragged
//! goes out by it: see drop_forms.rs for the forms.

use std::collections::{BTreeMap, VecDeque};
use std::fs::File;
use std::io::{Read, Write};
use std::os::fd::{AsFd, OwnedFd};
use std::os::unix::net::UnixStream;
use std::sync::atomic::{AtomicU32, AtomicU64, AtomicUsize, Ordering};
use std::sync::mpsc::{Sender, channel};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError};
use std::time::Duration;

use wayland_client::backend::ObjectId;
use wayland_client::globals::{Global, GlobalList, GlobalListContents, registry_queue_init};
use wayland_client::protocol::wl_data_device_manager::DndAction;
use wayland_client::protocol::{
    wl_callback, wl_data_device, wl_data_device_manager, wl_data_offer, wl_data_source,
    wl_keyboard, wl_pointer, wl_registry, wl_seat, wl_surface,
};
use wayland_client::{
    Connection, Dispatch, EventQueue, Proxy, QueueHandle, WEnum, delegate_noop, event_created_child,
};
use wayland_protocols::wp::primary_selection::zv1::client::{
    zwp_primary_selection_device_manager_v1 as primary_manager,
    zwp_primary_selection_device_v1 as primary_device,
    zwp_primary_selection_offer_v1 as primary_offer,
    zwp_primary_selection_source_v1 as primary_source,
};

use super::{
    Contents, Done, MOST, MOST_CUSTOM, MOST_MARKUP, MOST_PICTURE, Markup, Picture, Selection, Stamp,
};
use crate::drag_over::{self, Carried, Does, Said, Tells, effect};
use crate::drop_forms::{NAMES, wanted};

/// How long the program that holds a selection may send nothing before it is given up, as x11_selection.rs has it.
const SILENCE: Duration = Duration::from_secs(5);

/// How long the compositor has for an answer.
const ANSWER: Duration = Duration::from_secs(2);

/// The version of a seat from which on its devices can be let go, which every compositor of today has.
const RELEASES: u32 = 3;

/// To how many programs at once something is sent: one that asks and takes nothing holds a thread.
const SENDS: usize = 8;

/// The names of a text, the best first. Programs of X11 have the last ones behind Xwayland.
const TEXTS: [&str; 5] = [
    "text/plain;charset=utf-8",
    "UTF8_STRING",
    "text/plain",
    "TEXT",
    "STRING",
];
const HTML: &str = "text/html";
const PNG: &str = "image/png";
const CUSTOM: &str = "chromium/x-web-custom-data";

/// What a selection has, as the program that has it names its forms.
#[derive(Clone)]
enum Offer {
    Clipboard(wl_data_offer::WlDataOffer),
    Primary(primary_offer::ZwpPrimarySelectionOfferV1),
}

/// The forms of an offer, which come one by one, and what the program allows that has it dragged, as bits of `DndAction`.
#[derive(Default)]
struct Forms(Mutex<Vec<String>>, AtomicU32);

/// How many of them are kept: no program has so many.
const FORMS: usize = 256;

impl Forms {
    fn add(&self, form: String) {
        let mut all = lock(&self.0);
        if all.len() < FORMS {
            all.push(form);
        }
    }
}

impl Offer {
    fn has(&self, form: &str) -> bool {
        let forms = match self {
            Offer::Clipboard(of) => of.data::<Forms>(),
            Offer::Primary(of) => of.data::<Forms>(),
        };
        forms.is_some_and(|forms| lock(&forms.0).iter().any(|of| of == form))
    }

    fn receive(&self, form: &str, to: &UnixStream) {
        match self {
            Offer::Clipboard(of) => of.receive(form.to_owned(), to.as_fd()),
            Offer::Primary(of) => of.receive(form.to_owned(), to.as_fd()),
        }
    }

    fn destroy(&self) {
        match self {
            Offer::Clipboard(of) => of.destroy(),
            Offer::Primary(of) => of.destroy(),
        }
    }
}

/// One of the two, by Selection's order.
#[derive(Default)]
struct Held {
    offer: Option<Offer>,
    /// What this process put there, while it holds it, and its source's number.
    own: Option<(u64, Arc<Contents>)>,
    /// How often it was told.
    changes: u64,
}

#[derive(Default)]
struct State {
    held: [Held; 2],
    /// What another program drags over a window.
    over: Option<Over>,
    /// The last press of a button, by the same.
    pressed: Option<(usize, u32)>,
    /// The last press or key, or the coming of the keys, and in which seat it was.
    serial: Option<(usize, u32)>,
    seats: Vec<Seat>,
    /// How often each had changed where the last stamps were made, by their numbers.
    stamps: VecDeque<(u64, [u64; 2])>,
    last: u64,
}

struct Over {
    offer: wl_data_offer::WlDataOffer,
    serial: u32,
    surface: usize,
    /// The loop has it, as far as it could be read.
    is_read: bool,
    falls: bool,
    /// What the compositor heard that it does, of `effect`.
    told: u32,
}

impl Over {
    /// It fell, and the other program hears that it was taken, which is an error of the protocol where the compositor heard before that it is not.
    fn is_through(&self, tells: &Tells) {
        let (window, does) = (self.surface, Does::Falls);
        tells(Said { window, does });
        if self.told != 0 {
            self.offer.finish();
        }
        self.offer.destroy();
    }

    /// "wl_data_offer: accept" and "set_actions".
    fn answers(&mut self, does: u32) {
        let action = match does {
            effect::COPY => DndAction::Copy,
            effect::MOVE => DndAction::Move,
            _ => DndAction::None,
        };
        self.told = if action.is_empty() { 0 } else { does };
        // Which form is named says nothing but that it is taken.
        let form = self.offer.data::<Forms>();
        let form = form.and_then(|forms| lock(&forms.0).first().cloned());
        self.offer
            .accept(self.serial, form.filter(|_| self.told != 0));
        self.offer.set_actions(action, action);
    }
}

struct Seat {
    seat: wl_seat::WlSeat,
    clipboard: wl_data_device::WlDataDevice,
    primary: Option<primary_device::ZwpPrimarySelectionDeviceV1>,
    keyboard: Option<wl_keyboard::WlKeyboard>,
    pointer: Option<wl_pointer::WlPointer>,
}

/// For how many of the last ones it is known what they were of.
const STAMPED: usize = 64;

pub struct Link {
    connection: Connection,
    queue: QueueHandle<Listener>,
    clipboards: wl_data_device_manager::WlDataDeviceManager,
    primaries: Option<primary_manager::ZwpPrimarySelectionDeviceManagerV1>,
    state: Arc<Mutex<State>>,
    tells: Tells,
}

struct Listener {
    state: Arc<Mutex<State>>,
}

static LINK: OnceLock<Link> = OnceLock::new();
static STAMPS: AtomicU64 = AtomicU64::new(0);
static SENDING: AtomicUsize = AtomicUsize::new(0);

fn lock<T>(of: &Mutex<T>) -> MutexGuard<'_, T> {
    of.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The session's, where it is one of Wayland.
pub fn link() -> Option<&'static Link> {
    LINK.get()
}

/// Listens on the connection of winit's windows.
pub fn follow(connection: Connection, tells: Tells) {
    match open(connection, tells) {
        Ok((link, listener, queue)) => {
            if LINK.set(link).is_ok() {
                listens(listener, queue);
            }
        }
        // The compositor has no selections, and a copy says so.
        Err(why) => eprintln!("[window] the session has no clipboard: {why}"),
    }
}

type Opened = (Link, Listener, EventQueue<Listener>);

fn open(connection: Connection, tells: Tells) -> Result<Opened, Box<dyn std::error::Error>> {
    let (globals, queue) = registry_queue_init::<Listener>(&connection)?;
    let handle = queue.handle();
    let state = Arc::new(Mutex::new(State::default()));
    let link = Link {
        clipboards: globals.bind(&handle, 3..=3, ())?,
        primaries: globals.bind(&handle, 1..=1, ()).ok(),
        connection,
        queue: handle,
        state: Arc::clone(&state),
        tells,
    };
    link.seats(&globals);
    Ok((link, Listener { state }, queue))
}

fn listens(mut listener: Listener, mut queue: EventQueue<Listener>) {
    let thread = std::thread::Builder::new().name("clipboard".to_owned());
    // It ends with the connection.
    let of = move || while queue.blocking_dispatch(&mut listener).is_ok() {};
    if let Err(why) = thread.spawn(of) {
        eprintln!("[window] the clipboard has no thread: {why}");
    }
}

impl Link {
    fn seats(&self, globals: &GlobalList) {
        let all = globals.contents().clone_list();
        let is_one = |of: &&Global| of.interface == "wl_seat" && of.version >= RELEASES;
        let seats = all.iter().filter(is_one);
        for (at, global) in seats.enumerate() {
            let registry = globals.registry();
            let seat: wl_seat::WlSeat = registry.bind(global.name, RELEASES, &self.queue, at);
            let clipboard = self.clipboards.get_data_device(&seat, &self.queue, ());
            let primary = self.primaries.as_ref();
            let primary = primary.map(|of| of.get_device(&seat, &self.queue, ()));
            lock(&self.state).seats.push(Seat {
                seat,
                clipboard,
                primary,
                keyboard: None,
                pointer: None,
            });
        }
    }

    /// Waits until the listener heard of all that the compositor said before this.
    fn is_heard(&self) -> Result<(), String> {
        let (tell, told) = channel();
        self.connection
            .display()
            .sync(&self.queue, Heard::Tells(Mutex::new(Some(tell))));
        self.flush()?;
        let answer = told.recv_timeout(ANSWER);
        answer.map_err(|_| "the compositor does not answer".to_owned())
    }

    fn flush(&self) -> Result<(), String> {
        self.connection.flush().map_err(|why| why.to_string())
    }

    pub fn write(&self, on: Selection, contents: Contents) -> Result<(), String> {
        // The input that this is of may be on its way to the listener yet.
        self.is_heard()?;
        let contents = Arc::new(contents);
        let mut state = lock(&self.state);
        let Some((seat, serial)) = state.serial else {
            return Err("no window here had the keys yet".to_owned());
        };
        state.last += 1;
        let number = state.last;
        let given = Given(on, number, Arc::clone(&contents));
        let forms = forms(&contents);
        match on {
            Selection::Clipboard => {
                let source = self.clipboards.create_data_source(&self.queue, given);
                forms.for_each(|form| source.offer(form.to_owned()));
                state.seats[seat]
                    .clipboard
                    .set_selection(Some(&source), serial);
            }
            Selection::Primary => {
                let Some((manager, device)) = self
                    .primaries
                    .as_ref()
                    .zip(state.seats[seat].primary.as_ref())
                else {
                    return Err("the compositor has no primary selection".to_owned());
                };
                let source = manager.create_source(&self.queue, given);
                forms.for_each(|form| source.offer(form.to_owned()));
                device.set_selection(Some(&source), serial);
            }
        }
        state.held[on as usize].own = Some((number, contents));
        drop(state);
        // A stamp that is made from now on is of this.
        self.is_heard()?;
        let own = &lock(&self.state).held[on as usize].own;
        match own.as_ref().is_some_and(|(own, _)| *own == number) {
            true => Ok(()),
            false => Err("another program holds the clipboard".to_owned()),
        }
    }

    /// The number of a mark among the changes, made where the listener comes to it: by then it heard of all that was before.
    pub fn stamp(&self) -> Option<u64> {
        let n = STAMPS.fetch_add(1, Ordering::Relaxed);
        self.connection
            .display()
            .sync(&self.queue, Heard::Stamps(n));
        self.flush().ok()?;
        Some(n)
    }

    pub fn read(&'static self, on: Selection, of: Stamp, done: Done) {
        let thread = std::thread::Builder::new().name("clipboard read".to_owned());
        // Where there is none, who asks is told by the drop of what it gave.
        let _ = thread.spawn(move || done(self.found(on, of).unwrap_or_default()));
    }

    /// What is there now, if it is what it was as `of` was made.
    fn found(&self, on: Selection, of: Stamp) -> Option<Contents> {
        self.is_heard().ok()?;
        let state = lock(&self.state);
        let held = &state.held[on as usize];
        if let Some(n) = of.0 {
            let made = state.stamps.iter().find(|made| made.0 == n)?;
            if made.1[on as usize] != held.changes {
                return None;
            }
        }
        if let Some((_, own)) = &held.own {
            return Some(Contents::clone(own));
        }
        let offer = held.offer.clone()?;
        drop(state);
        let mut found = Contents::default();
        // A program that goes silent half way has none of the rest asked either, and what came of that form is nothing.
        let take = |form: &str, most| match offer.has(form) {
            true => self.takes(&offer, form, most),
            false => Ok(None),
        };
        let _ = (|| {
            for form in TEXTS {
                let Some(bytes) = take(form, MOST)? else {
                    continue;
                };
                let text = match String::from_utf8(bytes) {
                    Ok(text) => Some(text),
                    Err(of) if form == "STRING" => {
                        Some(of.into_bytes().into_iter().map(char::from).collect())
                    }
                    Err(_) => None,
                };
                found.text = text.filter(|text: &String| text.len() <= MOST);
                if found.text.is_some() {
                    break;
                }
            }
            let html = take(HTML, MOST_MARKUP)?.map(|bytes| super::markup(&bytes));
            let html = html.filter(|text| text.len() <= MOST_MARKUP);
            found.html = html.map(|text| Markup { text, part: None });
            let file = take(PNG, MOST_PICTURE)?.filter(|file| !file.is_empty());
            found.picture = file.map(|file| Picture { file, bitmap: None });
            found.custom = take(CUSTOM, MOST_CUSTOM)?;
            Ok::<(), Silent>(())
        })();
        Some(found)
    }

    /// Reads what is dragged over a window and tells the loop of it, in a thread of its own, since its program takes its time.
    fn reads_over(&'static self, over: &wl_data_offer::WlDataOffer, surface: usize) {
        let over = over.clone();
        let of = move || {
            let offer = Offer::Clipboard(over.clone());
            let actions = over.data::<Forms>();
            let actions = actions.map_or(0, |of| of.1.load(Ordering::Relaxed));
            let mut carried = Carried::default();
            for (action, its) in ACTIONS {
                if actions & u32::from(action) != 0 {
                    carried.allowed |= its;
                }
            }
            for at in wanted(|at| offer.has(NAMES[at].0)) {
                let (name, form) = NAMES[at];
                match self.takes(&offer, name, form.most()) {
                    Ok(Some(bytes)) => carried.takes(form, bytes),
                    Ok(None) => {}
                    Err(Silent) => break,
                }
            }
            carried.is_whole();
            let mut state = lock(&self.state);
            let Some(own) = state.over.as_mut().filter(|own| own.offer == over) else {
                return;
            };
            own.is_read = true;
            let (window, does) = (surface, Does::Comes(carried));
            (self.tells)(Said { window, does });
            if own.falls
                && let Some(own) = state.over.take()
            {
                own.is_through(&self.tells);
            }
        };
        let thread = std::thread::Builder::new().name("drops".to_owned());
        // Where there is none, nothing is said of it.
        let _ = thread.spawn(of);
    }

    /// The compositor has what the shell of this window has dragged from here on, and the pointer until it is let go: "wl_data_device: start_drag".
    /// Whether it does.
    pub fn drags(&self, window: usize, carried: &Carried) -> bool {
        // SAFETY: the surface is winit's, of this connection and of this interface, and lives as long as its window, whose loop calls this.
        let surface = unsafe {
            let of = wl_surface::WlSurface::interface();
            ObjectId::from_ptr(of, std::ptr::with_exposed_provenance_mut(window))
        };
        let surface = surface.ok();
        let surface =
            surface.and_then(|of| wl_surface::WlSurface::from_id(&self.connection, of).ok());
        let state = lock(&self.state);
        let Some((surface, (seat, serial))) = surface.zip(state.pressed) else {
            return false;
        };
        let forms: BTreeMap<_, _> = carried.forms().into_iter().collect();
        let names: Vec<&str> = forms.keys().copied().collect();
        let given = GivenOut {
            forms: Arc::new(forms),
            window,
            does: AtomicU32::new(0),
        };
        let source = self.clipboards.create_data_source(&self.queue, given);
        names
            .iter()
            .for_each(|form| source.offer((*form).to_owned()));
        let mut actions = DndAction::None;
        for (action, its) in ACTIONS {
            if carried.allowed & its != 0 {
                actions |= action;
            }
        }
        source.set_actions(actions);
        let device = &state.seats[seat].clipboard;
        device.start_drag(Some(&source), &surface, None, serial);
        self.flush().is_ok()
    }

    /// `drag_over::does` is another now.
    pub fn is_answered(&self) {
        let does = drag_over::does();
        let mut state = lock(&self.state);
        if let Some(over) = state.over.as_mut().filter(|of| !of.falls) {
            over.answers(does);
            // The connection has ended with the compositor, or takes it.
            let _ = self.flush();
        }
    }

    /// The bytes of a form, or none where they are more than that.
    fn takes(&self, offer: &Offer, form: &str, most: usize) -> Result<Option<Vec<u8>>, Silent> {
        let (ours, theirs) = UnixStream::pair().map_err(|_| Silent)?;
        offer.receive(form, &theirs);
        self.flush().map_err(|_| Silent)?;
        drop(theirs);
        taken(ours, most)
    }
}

/// Its program did not go on, or the connection ended.
#[derive(Debug, PartialEq, Eq)]
struct Silent;

/// All that comes until the other end closes, or none where that is more. A pair of sockets stands for the pipe since it can be read with a limit
/// of time.
fn taken(mut from: UnixStream, most: usize) -> Result<Option<Vec<u8>>, Silent> {
    from.set_read_timeout(Some(SILENCE)).map_err(|_| Silent)?;
    let mut all = Vec::new();
    let mut piece = vec![0; 1 << 16];
    loop {
        match from.read(&mut piece) {
            Ok(0) => return Ok(Some(all)),
            Ok(count) if all.len() + count > most => return Ok(None),
            Ok(count) => all.extend_from_slice(&piece[..count]),
            Err(why) if why.kind() == std::io::ErrorKind::Interrupted => {}
            Err(_) => return Err(Silent),
        }
    }
}

/// The names of what is offered.
fn forms(contents: &Contents) -> impl Iterator<Item = &'static str> {
    let text = contents.text.iter().flat_map(|_| TEXTS);
    let html = contents.html.iter().map(|_| HTML);
    let picture = contents.picture.iter().map(|_| PNG);
    let custom = contents.custom.iter().map(|_| CUSTOM);
    text.chain(html).chain(picture).chain(custom)
}

/// The effects that a compositor knows. A link is none of them.
const ACTIONS: [(DndAction, u32); 2] = [
    (DndAction::Copy, effect::COPY),
    (DndAction::Move, effect::MOVE),
];

/// What the source of a drag has, whose shell this window has, and what the other program would do with it by now.
struct GivenOut {
    forms: Arc<BTreeMap<&'static str, Vec<u8>>>,
    window: usize,
    does: AtomicU32,
}

/// Sends the bytes that `of` has on a thread of their own, since who asks takes them in its own time.
fn sends(to: OwnedFd, of: impl FnOnce(&mut dyn FnMut(&[u8])) + Send + 'static) {
    if SENDING.fetch_add(1, Ordering::Relaxed) >= SENDS {
        SENDING.fetch_sub(1, Ordering::Relaxed);
        return;
    }
    let run = move || {
        let mut to = File::from(to);
        // One that closed its end wants no more.
        of(&mut |bytes| _ = to.write_all(bytes));
        SENDING.fetch_sub(1, Ordering::Relaxed);
    };
    let thread = std::thread::Builder::new().name("clipboard send".to_owned());
    if thread.spawn(run).is_err() {
        SENDING.fetch_sub(1, Ordering::Relaxed);
    }
}

/// What a source has.
struct Given(Selection, u64, Arc<Contents>);

impl Given {
    /// Sends one form.
    fn sends(&self, form: &str, to: OwnedFd) {
        let contents = Arc::clone(&self.2);
        let form = form.to_owned();
        sends(to, move |to| {
            let bytes = match &form[..] {
                HTML => contents.html.as_ref().map(|html| html.text.as_bytes()),
                PNG => contents.picture.as_ref().map(|of| &of.file[..]),
                CUSTOM => contents.custom.as_deref(),
                _ => contents.text.as_ref().map(String::as_bytes),
            };
            to(bytes.unwrap_or_default());
        });
    }

    /// Somebody else holds the selection.
    fn ends(&self, state: &mut State) {
        let own = &mut state.held[self.0 as usize].own;
        own.take_if(|(number, _)| *number == self.1);
    }
}

/// What the listener does once it heard of all before that.
enum Heard {
    Tells(Mutex<Option<Sender<()>>>),
    Stamps(u64),
}

impl Dispatch<wl_callback::WlCallback, Heard> for Listener {
    fn event(
        own: &mut Listener,
        _: &wl_callback::WlCallback,
        _: wl_callback::Event,
        heard: &Heard,
        _: &Connection,
        _: &QueueHandle<Listener>,
    ) {
        match heard {
            Heard::Tells(to) => {
                // Who waited may have given up.
                let _ = lock(to).take().map(|to| to.send(()));
            }
            Heard::Stamps(n) => {
                let mut state = lock(&own.state);
                if state.stamps.len() == STAMPED {
                    state.stamps.pop_front();
                }
                let changes = [0, 1].map(|at: usize| state.held[at].changes);
                state.stamps.push_back((*n, changes));
            }
        }
    }
}

impl Dispatch<wl_registry::WlRegistry, GlobalListContents> for Listener {
    /// A seat that comes later, as with a screen that is shared, has no clipboard here: the session's own is there from the beginning.
    fn event(
        _: &mut Listener,
        _: &wl_registry::WlRegistry,
        _: wl_registry::Event,
        _: &GlobalListContents,
        _: &Connection,
        _: &QueueHandle<Listener>,
    ) {
    }
}

impl Dispatch<wl_seat::WlSeat, usize> for Listener {
    fn event(
        own: &mut Listener,
        seat: &wl_seat::WlSeat,
        event: wl_seat::Event,
        at: &usize,
        _: &Connection,
        queue: &QueueHandle<Listener>,
    ) {
        let wl_seat::Event::Capabilities {
            capabilities: WEnum::Value(has),
        } = event
        else {
            return;
        };
        let mut state = lock(&own.state);
        let Some(of) = state.seats.get_mut(*at) else {
            return;
        };
        debug_assert!(of.seat == *seat, "each seat is told by its place");
        match has.contains(wl_seat::Capability::Keyboard) {
            true if of.keyboard.is_none() => of.keyboard = Some(seat.get_keyboard(queue, *at)),
            false => of.keyboard.take().iter().for_each(|of| of.release()),
            true => {}
        }
        match has.contains(wl_seat::Capability::Pointer) {
            true if of.pointer.is_none() => of.pointer = Some(seat.get_pointer(queue, *at)),
            false => of.pointer.take().iter().for_each(|of| of.release()),
            true => {}
        }
    }
}

impl Dispatch<wl_keyboard::WlKeyboard, usize> for Listener {
    fn event(
        own: &mut Listener,
        _: &wl_keyboard::WlKeyboard,
        event: wl_keyboard::Event,
        seat: &usize,
        _: &Connection,
        _: &QueueHandle<Listener>,
    ) {
        if let wl_keyboard::Event::Enter { serial, .. } | wl_keyboard::Event::Key { serial, .. } =
            event
        {
            lock(&own.state).serial = Some((*seat, serial));
        }
    }
}

impl Dispatch<wl_pointer::WlPointer, usize> for Listener {
    fn event(
        own: &mut Listener,
        _: &wl_pointer::WlPointer,
        event: wl_pointer::Event,
        seat: &usize,
        _: &Connection,
        _: &QueueHandle<Listener>,
    ) {
        if let wl_pointer::Event::Button { serial, state, .. } = event {
            let mut own = lock(&own.state);
            own.serial = Some((*seat, serial));
            if state == WEnum::Value(wl_pointer::ButtonState::Pressed) {
                own.pressed = Some((*seat, serial));
            }
        }
    }
}

impl State {
    fn is_told(&mut self, on: Selection, offer: Option<Offer>) {
        let held = &mut self.held[on as usize];
        held.changes += 1;
        let old = std::mem::replace(&mut held.offer, offer);
        old.iter().for_each(Offer::destroy);
    }
}

impl Dispatch<wl_data_device::WlDataDevice, ()> for Listener {
    fn event(
        own: &mut Listener,
        _: &wl_data_device::WlDataDevice,
        event: wl_data_device::Event,
        (): &(),
        _: &Connection,
        _: &QueueHandle<Listener>,
    ) {
        match event {
            wl_data_device::Event::Selection { id } => {
                lock(&own.state).is_told(Selection::Clipboard, id.map(Offer::Clipboard));
            }
            wl_data_device::Event::Enter {
                serial,
                surface,
                x,
                y,
                id: Some(offer),
            } => {
                let Some(link) = link() else {
                    return offer.destroy();
                };
                let surface = surface.id().as_ptr() as usize;
                let (does, over) = (Does::Moves(x, y), offer.clone());
                drag_over::begins();
                (link.tells)(Said {
                    window: surface,
                    does,
                });
                let mut own = lock(&own.state);
                let over_now = own.over.insert(Over {
                    offer,
                    serial,
                    surface,
                    is_read: false,
                    falls: false,
                    told: 0,
                });
                over_now.answers(0);
                drop(own);
                link.reads_over(&over, surface);
            }
            wl_data_device::Event::Motion { x, y, .. } => {
                if let (Some(over), Some(link)) = (&lock(&own.state).over, link()) {
                    let (window, does) = (over.surface, Does::Moves(x, y));
                    (link.tells)(Said { window, does });
                }
            }
            wl_data_device::Event::Leave => {
                // It leaves what it fell on too, which has it by then.
                let over = lock(&own.state).over.take_if(|over| !over.falls);
                if let (Some(over), Some(link)) = (over, link()) {
                    let (window, does) = (over.surface, Does::Leaves);
                    (link.tells)(Said { window, does });
                    over.offer.destroy();
                }
            }
            wl_data_device::Event::Drop => {
                let mut state = lock(&own.state);
                if let Some(over) = &mut state.over {
                    over.falls = true;
                }
                if let (Some(over), Some(link)) = (state.over.take_if(|of| of.is_read), link()) {
                    over.is_through(&link.tells);
                }
            }
            _ => {}
        }
    }

    event_created_child!(Listener, wl_data_device::WlDataDevice, [
        wl_data_device::EVT_DATA_OFFER_OPCODE => (wl_data_offer::WlDataOffer, Forms::default()),
    ]);
}

impl Dispatch<wl_data_offer::WlDataOffer, Forms> for Listener {
    fn event(
        _: &mut Listener,
        _: &wl_data_offer::WlDataOffer,
        event: wl_data_offer::Event,
        forms: &Forms,
        _: &Connection,
        _: &QueueHandle<Listener>,
    ) {
        match event {
            wl_data_offer::Event::Offer { mime_type } => forms.add(mime_type),
            wl_data_offer::Event::SourceActions { source_actions } => {
                forms.1.store(source_actions.into(), Ordering::Relaxed);
            }
            _ => {}
        }
    }
}

impl Dispatch<wl_data_source::WlDataSource, Given> for Listener {
    fn event(
        own: &mut Listener,
        source: &wl_data_source::WlDataSource,
        event: wl_data_source::Event,
        given: &Given,
        _: &Connection,
        _: &QueueHandle<Listener>,
    ) {
        match event {
            wl_data_source::Event::Send { mime_type, fd } => given.sends(&mime_type, fd),
            wl_data_source::Event::Cancelled => {
                given.ends(&mut lock(&own.state));
                source.destroy();
            }
            _ => {}
        }
    }
}

impl Dispatch<wl_data_source::WlDataSource, GivenOut> for Listener {
    fn event(
        _: &mut Listener,
        source: &wl_data_source::WlDataSource,
        event: wl_data_source::Event,
        given: &GivenOut,
        _: &Connection,
        _: &QueueHandle<Listener>,
    ) {
        let does = match event {
            wl_data_source::Event::Send { mime_type, fd } => {
                let forms = Arc::clone(&given.forms);
                return sends(fd, move |to| {
                    to(forms.get(&mime_type[..]).map_or(&[][..], |of| &of[..]));
                });
            }
            wl_data_source::Event::Action { dnd_action } => {
                let its = |of: &&(DndAction, u32)| dnd_action == WEnum::Value(of.0);
                let does = ACTIONS.iter().find(its).map_or(0, |of| of.1);
                given.does.store(does, Ordering::Relaxed);
                Some(Does::Outside(Some(does)))
            }
            wl_data_source::Event::DndFinished => {
                Some(Does::Took(given.does.load(Ordering::Relaxed)))
            }
            wl_data_source::Event::Cancelled => Some(Does::Took(0)),
            _ => None,
        };
        let is_over = matches!(does, Some(Does::Took(_)));
        if let (Some(does), Some(link)) = (does, link()) {
            let window = given.window;
            (link.tells)(Said { window, does });
        }
        if is_over {
            source.destroy();
        }
    }
}

impl Dispatch<primary_device::ZwpPrimarySelectionDeviceV1, ()> for Listener {
    fn event(
        own: &mut Listener,
        _: &primary_device::ZwpPrimarySelectionDeviceV1,
        event: primary_device::Event,
        (): &(),
        _: &Connection,
        _: &QueueHandle<Listener>,
    ) {
        if let primary_device::Event::Selection { id } = event {
            lock(&own.state).is_told(Selection::Primary, id.map(Offer::Primary));
        }
    }

    event_created_child!(Listener, primary_device::ZwpPrimarySelectionDeviceV1, [
        primary_device::EVT_DATA_OFFER_OPCODE => (primary_offer::ZwpPrimarySelectionOfferV1, Forms::default()),
    ]);
}

impl Dispatch<primary_offer::ZwpPrimarySelectionOfferV1, Forms> for Listener {
    fn event(
        _: &mut Listener,
        _: &primary_offer::ZwpPrimarySelectionOfferV1,
        event: primary_offer::Event,
        forms: &Forms,
        _: &Connection,
        _: &QueueHandle<Listener>,
    ) {
        if let primary_offer::Event::Offer { mime_type } = event {
            forms.add(mime_type);
        }
    }
}

impl Dispatch<primary_source::ZwpPrimarySelectionSourceV1, Given> for Listener {
    fn event(
        own: &mut Listener,
        source: &primary_source::ZwpPrimarySelectionSourceV1,
        event: primary_source::Event,
        given: &Given,
        _: &Connection,
        _: &QueueHandle<Listener>,
    ) {
        match event {
            primary_source::Event::Send { mime_type, fd } => given.sends(&mime_type, fd),
            primary_source::Event::Cancelled => {
                given.ends(&mut lock(&own.state));
                source.destroy();
            }
            _ => {}
        }
    }
}

delegate_noop!(Listener: ignore wl_data_device_manager::WlDataDeviceManager);
delegate_noop!(Listener: ignore primary_manager::ZwpPrimarySelectionDeviceManagerV1);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_another_program_sends_is_whole_or_nothing() {
        let sends = |bytes: &'static [u8], most: usize| {
            let (ours, mut theirs) = UnixStream::pair().expect("two sockets");
            let of = std::thread::spawn(move || {
                let _ = theirs.write_all(bytes);
            });
            let got = taken(ours, most);
            of.join().expect("it wrote");
            got
        };
        assert_eq!(sends(b"abc", 3), Ok(Some(b"abc".to_vec())));
        assert_eq!(sends(b"", 3), Ok(Some(Vec::new())));
        assert_eq!(sends(b"abcd", 3), Ok(None));
    }

    #[test]
    fn only_what_is_there_is_offered() {
        let all = |of: &Contents| forms(of).collect::<Vec<_>>();
        assert_eq!(all(&Contents::of_text("a")), TEXTS);
        let html = Some(Markup::default());
        let picture = Some(Picture::default());
        let of = Contents {
            html,
            picture,
            custom: Some(Vec::new()),
            text: None,
        };
        assert_eq!(all(&of), [HTML, PNG, CUSTOM]);
    }
}
