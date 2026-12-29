//! The selections of a Wayland session: wl_data_device's (the Wayland protocol, "wl_data_device_manager") as the clipboard and that of
//! `primary-selection-unstable-v1`. A compositor tells them to the client whose window has the keys, and takes them from it by the serial of an
//! input that it had, so they are asked for on the connection of winit's windows, by a listener with a queue and a thread of its own.
//!
//! wayland-client and the protocols' declarations are the versions that winit has locked. A client of our own could not share that
//! connection, whose reading libwayland parts among its queues. They go as the window's input becomes this crate's own, with winit's.
//!
//! What is dragged over a window comes to the same device, "wl_data_device: drag-and-drop", which winit leaves alone: files are taken, by their list
//! as `text/uri-list` (RFC 2483 §5), and nothing else.

use std::collections::VecDeque;
use std::ffi::OsString;
use std::fs::File;
use std::io::{Read, Write};
use std::os::fd::{AsFd, OwnedFd};
use std::os::unix::ffi::OsStringExt;
use std::os::unix::net::UnixStream;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::mpsc::{Sender, channel};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError};
use std::time::Duration;

use wayland_client::globals::{Global, GlobalList, GlobalListContents, registry_queue_init};
use wayland_client::protocol::wl_data_device_manager::DndAction;
use wayland_client::protocol::{
    wl_callback, wl_data_device, wl_data_device_manager, wl_data_offer, wl_data_source,
    wl_keyboard, wl_pointer, wl_registry, wl_seat,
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
use crate::files_over::{Does, Said};
use crate::wayland::Tells;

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
const FILES: &str = "text/uri-list";

/// What a selection has, as the program that has it names its forms.
#[derive(Clone)]
enum Offer {
    Clipboard(wl_data_offer::WlDataOffer),
    Primary(primary_offer::ZwpPrimarySelectionOfferV1),
}

/// The forms of an offer, which come one by one.
#[derive(Default)]
struct Forms(Mutex<Vec<String>>);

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
    /// The last press or key, or the coming of the keys, and in which seat it was.
    serial: Option<(usize, u32)>,
    seats: Vec<Seat>,
    /// How often each had changed where the last stamps were made, by their numbers.
    stamps: VecDeque<(u64, [u64; 2])>,
    last: u64,
}

struct Over {
    offer: wl_data_offer::WlDataOffer,
    surface: usize,
    /// The loop has the files, or there are none that could be read.
    is_read: bool,
    falls: bool,
}

impl Over {
    /// It fell, and the other program hears that it was taken.
    fn is_through(&self, tells: &Tells) {
        let (surface, does) = (self.surface, Does::Falls);
        tells(Said { surface, does });
        self.offer.finish();
        self.offer.destroy();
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

    /// Reads the files that are dragged over a window and tells the loop of them, in a thread of its own, since their program takes its time.
    fn reads_files(&'static self, over: &wl_data_offer::WlDataOffer, surface: usize) {
        let offer = Offer::Clipboard(over.clone());
        let over = over.clone();
        let of = move || {
            let list = self.takes(&offer, FILES, MOST).ok().flatten();
            let files = files(&list.unwrap_or_default());
            let mut state = lock(&self.state);
            let Some(own) = state.over.as_mut().filter(|own| own.offer == over) else {
                return;
            };
            own.is_read = true;
            let does = Does::Comes(files);
            (self.tells)(Said { surface, does });
            if own.falls
                && let Some(own) = state.over.take()
            {
                own.is_through(&self.tells);
            }
        };
        let thread = std::thread::Builder::new().name("files over".to_owned());
        // Where there is none, nothing is said of them.
        let _ = thread.spawn(of);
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

/// The files of a `text/uri-list`, whose lines are addresses or begin with `#`. Those of this machine, by their paths.
fn files(list: &[u8]) -> Vec<PathBuf> {
    let lines = list.split(|byte| matches!(byte, b'\r' | b'\n'));
    let paths = lines.filter_map(|line| {
        let rest = line.strip_prefix(b"file://")?;
        // A host stands before the path, or none.
        let path = &rest[rest.iter().position(|byte| *byte == b'/')?..];
        let mut bytes = Vec::with_capacity(path.len());
        let mut all = path.iter();
        while let Some(byte) = all.next() {
            let hex = |at: usize| char::from(*all.as_slice().get(at)?).to_digit(16);
            match (*byte, hex(0), hex(1)) {
                (b'%', Some(high), Some(low)) => {
                    bytes.push((high * 16 + low) as u8);
                    all.nth(1);
                }
                _ => bytes.push(*byte),
            }
        }
        (!bytes.contains(&0)).then(|| PathBuf::from(OsString::from_vec(bytes)))
    });
    paths.collect()
}

/// The names of what is offered.
fn forms(contents: &Contents) -> impl Iterator<Item = &'static str> {
    let text = contents.text.iter().flat_map(|_| TEXTS);
    let html = contents.html.iter().map(|_| HTML);
    let picture = contents.picture.iter().map(|_| PNG);
    let custom = contents.custom.iter().map(|_| CUSTOM);
    text.chain(html).chain(picture).chain(custom)
}

/// What a source has.
struct Given(Selection, u64, Arc<Contents>);

impl Given {
    /// Sends one form on a thread of its own, since who asks takes it in its own time.
    fn sends(&self, form: &str, to: OwnedFd) {
        let contents = Arc::clone(&self.2);
        let form = form.to_owned();
        if SENDING.fetch_add(1, Ordering::Relaxed) >= SENDS {
            SENDING.fetch_sub(1, Ordering::Relaxed);
            return;
        }
        let of = move || {
            let bytes = match &form[..] {
                HTML => contents.html.as_ref().map(|html| html.text.as_bytes()),
                PNG => contents.picture.as_ref().map(|of| &of.file[..]),
                CUSTOM => contents.custom.as_deref(),
                _ => contents.text.as_ref().map(String::as_bytes),
            };
            // One that closed its end wants no more.
            let _ = File::from(to).write_all(bytes.unwrap_or_default());
            SENDING.fetch_sub(1, Ordering::Relaxed);
        };
        let thread = std::thread::Builder::new().name("clipboard send".to_owned());
        if thread.spawn(of).is_err() {
            SENDING.fetch_sub(1, Ordering::Relaxed);
        }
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
        if let wl_pointer::Event::Button { serial, .. } = event {
            lock(&own.state).serial = Some((*seat, serial));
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
                let has_files = Offer::Clipboard(offer.clone()).has(FILES);
                let Some(link) = link().filter(|_| has_files) else {
                    // Nothing else is taken, which a destroyed offer says.
                    return offer.destroy();
                };
                offer.accept(serial, Some(FILES.to_owned()));
                offer.set_actions(DndAction::Copy, DndAction::Copy);
                let surface = surface.id().as_ptr() as usize;
                let (does, over) = (Does::Moves(x, y), offer.clone());
                (link.tells)(Said { surface, does });
                lock(&own.state).over = Some(Over {
                    offer,
                    surface,
                    is_read: false,
                    falls: false,
                });
                link.reads_files(&over, surface);
            }
            wl_data_device::Event::Motion { x, y, .. } => {
                if let (Some(over), Some(link)) = (&lock(&own.state).over, link()) {
                    let does = Does::Moves(x, y);
                    let surface = over.surface;
                    (link.tells)(Said { surface, does });
                }
            }
            wl_data_device::Event::Leave => {
                // It leaves what it fell on too, which has it by then.
                let over = lock(&own.state).over.take_if(|over| !over.falls);
                if let (Some(over), Some(link)) = (over, link()) {
                    let (surface, does) = (over.surface, Does::Leaves);
                    (link.tells)(Said { surface, does });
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
        if let wl_data_offer::Event::Offer { mime_type } = event {
            forms.add(mime_type);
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
    fn a_list_has_the_files_of_this_machine() {
        let list = b"# from a manager\r\nfile:///a%20b/%c3%a9%2x\r\nhttp://a.test/c\r\nfile://localhost/d\r\nfile:///e%00\r\n";
        let paths = ["/a b/\u{e9}%2x", "/d"].map(PathBuf::from);
        assert_eq!(files(list), paths);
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
