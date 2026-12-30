//! What a page finds, from the zone's message to the solver's terms, and what it did on the visit, from those to the zone's.

use crate::caches;
use crate::databases;
use crate::films;
use crate::locks;
use crate::service_workers;
use crate::standing;
use apiclient_messages::films::Film;
use apiclient_messages::ports::{self, Port};
use apiclient_messages::records::Long;
use apiclient_messages::timing as told_timing;
use apiclient_messages::timing::Delivery;
use apiclient_messages::visit::{
    self as told, Area, Bounds, Choice, Copied, DIALOG, Delta, Dialog, Did, Disposition, DragText,
    Dragged, Goes, Header, How, Input as Given, Item, Menu, Opens, Owner, PIECE, Place, Rows, Size,
    Stores, Target, Window as Sizes, Zoom, effect,
};
use apiclient_messages::visited::Seen;
use apiclient_messages::windows::{
    self, Change, Entered as Stated, From, Navigable, Post, Posted, Proposed, To,
};
use apiclient_messages::{Bytes, List, Str, custom_data};
use encoding::Encoding;
use raster::image::Pixels;
use renderer_solver::service_workers::{Registration, Runs, Says as OfService};
use renderer_solver::{
    Act, Aim, Area as Kind, Around, Asks, Became, Browser, Choice as Chosen, Copied as Copies,
    Did as Done, Disposition as Stands, Edit, Entry, File, FilmDoes, Flags, Framing, Happened,
    Hints, How as Entered, Inherited, Input, Keys, Left, Navigated, NavigationType, Noted, Permits,
    Permitted, Pointer, Proposal, Routed, Says, Sender, Sent, Sizes as Lengths, Steps, Timing,
    Typed, Visit, Window, others,
};

/// What the person allows, in the page's terms.
fn permits(of: &told::Permits) -> Permits {
    let one = |of: &told::Permitted| match of {
        told::Permitted::Asks => Permitted::Asks,
        told::Permitted::Allowed => Permitted::Allowed,
        told::Permitted::Blocked => Permitted::Blocked,
    };
    Permits {
        clipboard_read: one(&of.clipboard_read),
        local_network: one(&of.local_network),
        loopback_network: one(&of.loopback_network),
    }
}

/// Units of UTF-16 of a text that a dialog shows, as in Chrome 159.
const SHOWN: usize = 2000;

/// What the page finds, with what of it the solver borrows.
pub struct Found<'a> {
    of: &'a Opens,
    file: &'a [u8],
    /// None of one that no response brought.
    timing: Option<Timing>,
    sources: [(&'static str, &'a str); 3],
    cookies: Vec<&'a str>,
    local: Vec<(&'a str, &'a str)>,
    session: Vec<(&'a str, &'a str)>,
    languages: Vec<&'a str>,
    brands: Vec<[&'a str; 3]>,
    policies: Vec<(bool, &'a str)>,
    origins: Vec<&'a str>,
    windows: Vec<u32>,
    others: Vec<Became>,
    runs: Option<Runs>,
    served: Option<Registration>,
}

impl<'a> Found<'a> {
    /// `file`: the bytes of a document that is a picture, or nothing.
    pub fn new(of: &'a Opens, file: &'a [u8]) -> Found<'a> {
        let items = |items: &'a [Item]| items.iter().map(|of| (&of.key[..], &of.value[..]));
        Found {
            of,
            file,
            timing: (of.status != 0).then(|| timing(&of.timing)),
            // By their names in the renderer (renderer/page/src/source.rs).
            sources: [
                ("location.href", &of.address),
                ("window.name", &of.name),
                ("document.referrer", &of.referrer),
            ],
            cookies: of.cookies.iter().map(|of| &of[..]).collect(),
            local: items(&of.local).collect(),
            session: items(&of.session).collect(),
            policies: of
                .policies
                .iter()
                .map(|of| (of.is_enforced, &of.header[..]))
                .collect(),
            origins: match &of.within {
                Some(within) => within.around.iter().map(|of| &of[..]).collect(),
                None => Vec::new(),
            },
            windows: match &of.within {
                Some(within) => within.windows.iter().map(|of| of.0).collect(),
                None => Vec::new(),
            },
            others: of.others.iter().map(became).collect(),
            runs: of.runs.as_ref().map(service_workers::runs),
            served: of.served.as_ref().map(service_workers::registration),
            languages: of.browser.languages.iter().map(|of| &of[..]).collect(),
            brands: of
                .browser
                .hints
                .brands
                .iter()
                .map(|of| [&of.name[..], &of.version[..], &of.full_version[..]])
                .collect(),
        }
    }

    /// `is_plain`: nothing of it is unknown. `encoding`: what the document's bytes were in.
    pub fn visit(&'a self, is_plain: bool, encoding: Encoding, lengths: Lengths) -> Visit<'a> {
        Visit {
            sources: &self.sources,
            kind: &self.of.kind,
            file: self.file,
            cookies: &self.cookies,
            local: &self.local,
            session: &self.session,
            entry: Entry {
                state: &self.of.state,
                before: self.of.before,
                behind: self.of.behind,
            },
            browser: Browser {
                user_agent: &self.of.browser.user_agent,
                platform: &self.of.browser.platform,
                languages: &self.languages,
                time_zone: &self.of.browser.time_zone,
                hints: Hints {
                    brands: &self.brands,
                    full_version: &self.of.browser.hints.full_version,
                    platform: &self.of.browser.hints.platform,
                    platform_version: &self.of.browser.hints.platform_version,
                    architecture: &self.of.browser.hints.architecture,
                    bitness: &self.of.browser.hints.bitness,
                    model: &self.of.browser.hints.model,
                    form_factors: &self.of.browser.hints.form_factors,
                    mobile: self.of.browser.hints.mobile,
                    wow64: self.of.browser.hints.wow64,
                },
            },
            window: sizes(&self.of.window),
            time: Some(self.of.time as f64),
            refresh: &self.of.refresh,
            status: self.of.status,
            policies: &self.policies,
            permissions: &self.of.permissions,
            permits: permits(&self.of.permits),
            endpoints: &self.of.endpoints,
            seed: Some(self.of.seed),
            secret: Some(self.of.secret),
            is_plain,
            is_apart: self.of.apart,
            is_isolated: self.of.isolated,
            stands: self.of.stands.as_ref().map(standing::stands),
            runs: self.runs.as_ref(),
            served: self.served.as_ref(),
            opens_freely: self.of.popups,
            encoding,
            others: &self.others,
            by: self.navigated(),
            sizes: lengths,
            within: self.of.within.as_ref().map(|of| Around {
                origins: &self.origins,
                windows: &self.windows,
                sandbox: Flags::held(of.sandbox),
                withheld: Inherited::of_parts(of.withheld),
                base: &of.base,
                own: &of.own,
                is_cross_site: of.is_cross_site,
                opens_alone: of.opens_alone,
                site: &of.site,
            }),
        }
    }
}

impl<'a> Found<'a> {
    fn navigated(&'a self) -> Navigated<'a> {
        Navigated {
            lead: tenths(self.of.lead),
            how: match self.of.how {
                told::NavigationType::Navigates => NavigationType::Navigates,
                told::NavigationType::Reloads => NavigationType::Reloads,
                told::NavigationType::Traverses => NavigationType::Traverses,
            },
            timing: self.timing.as_ref(),
        }
    }
}

fn tenths(of: u32) -> f64 {
    f64::from(of) / 10.0
}

pub fn routed(of: &told_timing::Routed) -> Routed {
    let word = |of: Option<told_timing::Source>| match of {
        None => "",
        Some(told_timing::Source::Cache) => "cache",
        Some(told_timing::Source::FetchEvent) => "fetch-event",
        Some(told_timing::Source::Network) => "network",
        Some(told_timing::Source::Race) => "race-network-and-fetch-handler",
    };
    Routed {
        evaluated: tenths(of.evaluated),
        looked: tenths(of.looked),
        matched: word(of.matched),
        by: word(of.by),
    }
}

/// When the parts of a request were done, as the page has it.
pub fn timing(of: &told_timing::Timing) -> Timing {
    let span = |of: &told_timing::Span| [tenths(of.start), tenths(of.end)];
    Timing {
        redirects: of.redirects,
        redirect: span(&of.redirect),
        fetch: tenths(of.fetch),
        lookup: span(&of.lookup),
        connect: span(&of.connect),
        secure: tenths(of.secure),
        request: tenths(of.request),
        response: tenths(of.response),
        interim: tenths(of.interim),
        head: tenths(of.head),
        protocol: of.protocol.to_string(),
        delivery: match of.delivery {
            Delivery::Server => "",
            Delivery::Cache => "cache",
            Delivery::CacheStorage => "cache-storage",
        },
        worker: tenths(of.worker),
        routed: routed(&of.routed),
        encoding: of.encoding.to_string(),
        server: of.server.to_string(),
    }
}

fn size(of: &Size) -> [u32; 2] {
    [of.width, of.height]
}

pub fn sizes(of: &Sizes) -> Window {
    Window {
        view: size(&of.page),
        zoom: of.zoom.get(),
        scale: of.scale.get(),
        bounds: renderer_solver::Bounds {
            at: [of.whole.left, of.whole.top],
            size: [of.whole.width, of.whole.height],
        },
        screen: size(&of.screen),
        prefers_dark: of.owner.asks_dark,
        is_hidden: of.is_hidden,
        is_popup: of.is_popup,
        is_full: of.is_full,
        owner: Framing {
            is_dark: of.owner.is_dark,
            has_bars: of.owner.has_bars,
            margins: [of.owner.margin_width, of.owner.margin_height],
        },
    }
}

/// What the person did to a document, whose window has the number `own` in its page.
pub fn done(own: u32, input: &Given) -> Input {
    match input {
        Given::Window { window } => Input::Window(own, sizes(window)),
        Given::AsksToLeave => Input::AsksToLeave(own),
        Given::Retires => Input::Retires(own),
        Given::Finds { number, text } => Input::Finds {
            window: own,
            number: *number,
            text: text.to_string(),
        },
        Given::FindsNext {
            number,
            is_on,
            is_anew,
            wraps,
        } => Input::FindsNext {
            window: own,
            number: *number,
            how: [*is_on, *is_anew, *wraps],
        },
        Given::Permits { now } => Input::Permits {
            window: own,
            now: permits(now),
        },
        Given::ReadsNothing { number } => Input::HasClipboard {
            window: own,
            number: *number,
            clip: None,
        },
        Given::EndsFind { selects } => Input::EndsFind {
            window: own,
            selects: *selects,
        },
        Given::Pings { number } => Input::Pings {
            window: own,
            number: *number,
        },
        Given::DragEnds { pointer, effect } => Input::DragEnds(own, points(pointer), *effect),
        Given::Fills { is_on, number } => Input::Fills {
            window: own,
            is_on: *is_on,
            number: *number,
        },
        Given::FrameFills { window, is_on } => Input::FrameFills {
            window: window.0,
            is_on: *is_on,
        },
        Given::FrameSettles { window, number } => Input::FrameSettles {
            window: window.0,
            number: *number,
        },
        Given::Menu { choice } => Input::Menu(match choice {
            Choice::Copies => Chosen::Copies,
            Choice::Cuts => Chosen::Cuts,
            Choice::SelectsAll => Chosen::SelectsAll,
            Choice::OpensLink => Chosen::OpensLink,
            Choice::OpensImage => Chosen::OpensImage,
            Choice::OpensLinkApart => Chosen::OpensLinkApart,
            Choice::CopiesImage => Chosen::CopiesImage,
        }),
        Given::Composes {
            text,
            selected,
            now,
        } => Input::Composes(text.to_string(), [*selected, *now]),
        Given::Writes { text } => Input::Writes(text.to_string()),
        Given::EndsComposing => Input::EndsComposing,
        Given::PickerRefused { picker } => Input::PickerRefused(*picker),
        Given::FilmBreaks { film, at } => Input::FilmBreaks(film.0, films::broken(at)),
        Given::Pointer { pointer } => Input::Pointer(own, points(pointer)),
        Given::History {
            window,
            at,
            count,
            is_joint,
            heard,
        } => Input::History {
            window: window.0,
            steps: Steps {
                at: *at,
                count: *count,
            },
            is_joint: *is_joint,
            heard: *heard,
        },
        Given::Windows { change } => Input::Windows(became(change)),
        Given::FrameGoes {
            window,
            number,
            is_first,
        } => Input::FrameGoes {
            window: window.0,
            number: *number,
            is_first: *is_first,
        },
        Given::Moves { address, replaces } => Input::Moves {
            window: own,
            address: address.to_string(),
            replaces: *replaces,
        },
        Given::PostsTaken { weight } => Input::PostsTaken(*weight),
        Given::PortCloses { port } => Input::PortCloses(port.0),
        Given::Connects { port } => Input::Connects(port.0),
        Given::ConnectFails { port, thrown } => {
            Input::ConnectFails(port.0, thrown.as_ref().map(standing::threw))
        }
        Given::Focuses { window, is_left } => Input::Focuses {
            window: window.0,
            is_left: *is_left,
        },
        Given::Tabs { window, is_on } => Input::Tabs {
            window: window.0,
            is_on: *is_on,
        },
        Given::Holds { window, is_held } => Input::Holds {
            window: window.0,
            is_held: *is_held,
        },
        Given::Turns { window, by } => Input::Turns {
            window: window.0,
            delta: [by.0, by.1],
        },
        Given::Touches => Input::Touched,
        Given::Stops => Input::Stops(own),
        Given::Answers {
            number,
            is_ok,
            text,
        } => Input::Answers {
            number: *number,
            is_ok: *is_ok,
            text: text.to_string(),
        },
        Given::Stands { .. } => unreachable!("the document takes it: `Document::stands`"),
        Given::Chosen { .. } | Given::Draws { .. } => {
            unreachable!("the document takes it: `Document::person`")
        }
        Given::Key { key } => Input::Key(Typed {
            act: key.act,
            is_down: key.is_down,
            key: key.key.to_string(),
            code: key.code.to_string(),
            number: key.number,
            location: key.location,
            repeats: key.repeats,
            text: key.text.to_string(),
            keys: held(&key.keys),
        }),
    }
}

fn became(of: &Change) -> Became {
    match of {
        Change::Enters {
            window,
            around,
            place,
            name,
            entered: _,
        } => Became::Enters {
            window: window.0,
            around: around.0,
            place: *place,
            name: name.to_string(),
            entered: others::Entered::Script,
        },
        Change::Named { window, name } => Became::Named {
            window: window.0,
            name: name.to_string(),
        },
        Change::Leaves { window } => Became::Leaves { window: window.0 },
        Change::Local { window } => Became::Local { window: window.0 },
        Change::Shows { window, origin } => Became::Shows {
            window: window.0,
            origin: origin.to_string(),
        },
        Change::Opens {
            window,
            opener,
            name,
            popup: _,
        } => Became::Opens {
            window: window.0,
            opener: opener.map(|of| of.0),
            name: name.to_string(),
            popup: None,
        },
        Change::Opener { window, opener } => Became::Opener {
            window: window.0,
            opener: opener.map(|of| of.0),
        },
    }
}

fn bounds(of: &renderer_solver::Bounds) -> Bounds {
    let ([left, top], [width, height]) = (of.at, of.size);
    Bounds {
        left,
        top,
        width,
        height,
    }
}

/// The same the other way.
fn change(of: Became) -> Change {
    match of {
        Became::Enters {
            window,
            around,
            place,
            name,
            entered,
        } => Change::Enters {
            window: Navigable(window),
            around: Navigable(around),
            place,
            name: Str::cut(&name),
            entered: match entered {
                others::Entered::Script => Stated::Script,
                others::Entered::Asks => Stated::Asks,
                others::Entered::Rests => Stated::Rests,
            },
        },
        Became::Named { window, name } => Change::Named {
            window: Navigable(window),
            name: Str::cut(&name),
        },
        Became::Leaves { window } => Change::Leaves {
            window: Navigable(window),
        },
        Became::Local { window } => Change::Local {
            window: Navigable(window),
        },
        Became::Opens {
            window,
            opener,
            name,
            popup,
        } => Change::Opens {
            window: Navigable(window),
            opener: opener.map(Navigable),
            name: Str::cut(&name),
            popup: popup.as_ref().map(bounds),
        },
        Became::Opener { window, opener } => Change::Opener {
            window: Navigable(window),
            opener: opener.map(Navigable),
        },
        Became::Shows { .. } => unreachable!("a renderer says no origin"),
    }
}

pub fn goes(of: &others::PortGoes) -> ports::Goes {
    ports::Goes {
        port: Port(of.number),
        is_new: of.is_new,
        heard: of.heard,
    }
}

/// What the page does for a traversal of its history.
pub fn goes_on(of: Goes) -> Input {
    Input::Goes(match of {
        Goes::Within {
            window,
            delta,
            address,
            state,
            at,
        } => renderer_solver::Goes::Within {
            window: window.0,
            delta: delta.0,
            address: address.to_string(),
            state: state.to_vec(),
            at,
        },
        Goes::Frame { window, state } => renderer_solver::Goes::Frame {
            window: window.0,
            state: state.to_vec(),
        },
        Goes::Blank {
            window,
            address,
            text,
            is_first,
        } => renderer_solver::Goes::Blank {
            window: window.0,
            address: address.to_string(),
            markup: text.to_vec(),
            is_first,
        },
    })
}

/// A message from a document of another renderer.
pub fn posted(of: Posted) -> Input {
    Input::Posted(renderer_solver::Posted {
        from: match of.from {
            From::Window { from, to } => Sender::Window([from.0, to.0]),
            From::Port { port } => Sender::Port(port.0),
            From::Client { number, client } => {
                Sender::Client(number, service_workers::client(&client))
            }
            From::Fellow { number, worker } => {
                Sender::Fellow(number, service_workers::worker(&worker))
            }
            From::Worker { to, worker } => Sender::Worker(to.0, service_workers::worker(&worker)),
            From::Channel { to, name } => Sender::Channel(to.0, name.to_string()),
        },
        origin: of.origin.to_string(),
        number: of.number,
        read: of.read,
        place: of.place,
        is_acted: of.is_acted,
        value: of.value.to_vec(),
        ports: of.ports.iter().map(|port| port.0).collect(),
    })
}

/// What a path of another document's solver said.
pub fn proposed(of: &Proposed) -> Proposal {
    Proposal {
        windows: [of.own.0, of.other.0],
        origin: of.origin.to_string(),
        value: of.value.to_vec(),
        is: event(of.is),
        before: event(of.before),
        heard: event(of.heard),
        is_forced: of.is_forced,
        with: of.with.iter().map(|of| of.to_string()).collect(),
    }
}

fn event(of: windows::Event) -> renderer_solver::Event {
    renderer_solver::Event {
        place: of.place,
        digest: of.digest,
    }
}

/// The same of a path of this one's, for the other. `None` where no message holds it.
pub fn proposes(of: Proposal) -> Option<Long> {
    let event = |of: renderer_solver::Event| windows::Event {
        place: of.place,
        digest: of.digest,
    };
    let with = of.with.into_iter().map(Str::new);
    let of = Proposed {
        own: Navigable(of.windows[0]),
        other: Navigable(of.windows[1]),
        origin: Str::new(of.origin)?,
        value: Bytes::new(of.value)?,
        is: event(of.is),
        before: event(of.before),
        heard: event(of.heard),
        is_forced: of.is_forced,
        with: List::new(with.collect::<Option<Vec<_>>>()?)?,
    };
    Some(Long::Proposes { of })
}

/// What the visit of the page did, for its solver.
pub fn seen(of: &Seen) -> renderer_solver::Seen {
    let text = |of: &str| of.to_owned();
    match of {
        Seen::Asked { visited: of } => renderer_solver::Seen::Asked(renderer_solver::Visited {
            method: text(&of.method),
            address: text(&of.address),
            headers: of
                .headers
                .iter()
                .map(|of| (text(&of.name), text(&of.value)))
                .collect(),
            body: of.body.as_deref().map(text),
            reply: of.reply.as_deref().map(text),
        }),
        Seen::Cookie { cookie } => renderer_solver::Seen::Cookie(text(cookie)),
        Seen::Stored { area, key, value } => renderer_solver::Seen::Stored {
            is_local: *area == Area::Local,
            key: text(key),
            value: text(value),
        },
    }
}

/// What the stores of the document in this window have by another. `files` came for it.
pub fn stored(window: u32, stores: Stores, files: &mut Vec<File>) -> Input {
    match stores {
        Stores::Cookies { all, written } => Input::Cookies {
            window,
            all: all.iter().map(|cookie| cookie.to_string()).collect(),
            written,
        },
        Stores::Stored {
            area,
            key,
            value,
            by,
        } => Input::Stored {
            window,
            kind: match area {
                Area::Local => Kind::Local,
                Area::Session => Kind::Session,
            },
            key: key.map(|key| key.to_string()),
            value: value.map(|value| value.to_string()),
            by: by.to_string(),
        },
        Stores::Dragged { data } => Input::Dragged {
            window,
            texts: (data.texts.iter())
                .map(|of| [of.kind.to_string(), of.text.to_string()])
                .collect(),
            allowed: data.allowed & effect::EVERY,
            files: data.files.iter().map(|kind| kind.to_string()).collect(),
            given: data.is_dropped.then(|| std::mem::take(files)),
        },
        Stores::Caches { change } => Input::Caches {
            window,
            change: caches::change(&change),
        },
        Stores::Databases { change } => Input::Databases {
            window,
            change: databases::change(&change),
        },
        Stores::Locks { change } => Input::Locks {
            window,
            change: locks::broken(&change),
        },
        Stores::Workers { change } => Input::Workers {
            window,
            change: service_workers::change(&change),
        },
        Stores::Event { event } => Input::Event(service_workers::event(event)),
    }
}

/// What a page of the browser's own holds.
pub fn filled(of: &told::Content) -> Input {
    let edits = of.edits.iter().map(|of| Edit {
        of: of.of.to_string(),
        at: of.at,
        drops: of.drops,
        puts: of.puts.to_string(),
    });
    Input::Content {
        edits: edits.collect(),
        seen: of.seen.to_string(),
    }
}

fn held(of: &told::Keys) -> Keys {
    let told::Keys {
        alt,
        control,
        meta,
        shift,
    } = *of;
    Keys {
        alt,
        control,
        meta,
        shift,
    }
}

fn points(of: &told::Pointer) -> Pointer {
    let pair = |of: Place| [of.0, of.1];
    Pointer {
        number: of.number,
        act: match of.act {
            told::Act::Move => Act::Move,
            told::Act::Leave => Act::Leave,
            told::Act::Over => Act::Over,
            told::Act::Drag => Act::Drag,
            told::Act::DragLeave => Act::DragLeave,
            told::Act::Drop => Act::Drop,
            told::Act::Press { button, clicks } => Act::Press(button, clicks),
            told::Act::Release { button, clicks } => Act::Release(button, clicks),
            told::Act::Wheel { by, scrolls } => Act::Wheel(pair(by), pair(scrolls)),
        },
        at: pair(of.at),
        screen: pair(of.screen),
        moved: pair(of.moved),
        buttons: of.buttons,
        keys: held(&of.keys),
    }
}

/// What is said of a document, by the solver's number for it.
pub enum Told {
    /// None for what is longer than there may be.
    Did(u32, Option<Box<Long>>),
    /// No frame shows any more what the request of this number led to.
    Gone(u32),
    /// The content box of that frame is so large and of this owner.
    Sized(u32, (Size, Zoom, Owner)),
    /// The film of this number does this, of this document. Its file is named by the number of the page's request.
    Film(u32, Film, FilmDoes),
    /// With the request of this number, at this moment: a socket, or one that it gives up.
    Says {
        at: f64,
        number: u32,
        says: Says,
        bytes: Vec<u8>,
    },
    /// A service worker says this of itself at this moment, which may name a request.
    Service {
        document: u32,
        at: u32,
        says: OfService,
    },
    /// It read so many more bytes of the answer to the request of this number.
    Took { number: u32, bytes: u32 },
}

/// What the page did at this moment, behind the rows of the picture that it copies, if it does that.
pub fn all_of((at, mut did): (f64, Done)) -> Vec<Told> {
    let mut all = Vec::new();
    if let Done::Here(Noted {
        document,
        what: Happened::Copies(Copies { picture, .. }),
        ..
    }) = &mut did
    {
        // One whose row is no piece goes nowhere.
        *picture = picture.take_if(|of| of.size[0] as usize * 4 <= PIECE);
        for rows in picture.iter().flat_map(rows_of) {
            let at = at as u32;
            let did = Did::CopiesRows { rows };
            all.push(Told::Did(*document, Some(Box::new(Long::Did { at, did }))));
        }
    }
    all.push(self::did((at, did)));
    all
}

fn rows_of(picture: &Pixels) -> impl Iterator<Item = Rows> {
    let size = picture.size.map(|side| side as u32);
    let count = PIECE / 4 / size[0] as usize;
    let is_opaque = picture.pixels.iter().all(|pixel| pixel[3] == 255);
    let pieces = picture.pixels.chunks(count * size[0] as usize);
    pieces.enumerate().map(move |(at, pixels)| Rows {
        size,
        is_opaque,
        from: (at * count) as u32,
        pixels: Bytes::new(pixels.as_flattened()).expect("it is no longer than a piece"),
    })
}

/// What the page did at this moment.
fn did((at, did): (f64, Done)) -> Told {
    let (document, did) = match did {
        Done::Here(Noted {
            what: Happened::FrameGone(number),
            ..
        }) => return Told::Gone(number),
        Done::Here(Noted {
            what: Happened::FrameSized(number, ([width, height], zoom), (of, asks_dark)),
            ..
        }) => {
            let owner = Owner {
                is_dark: of.is_dark,
                asks_dark,
                has_bars: of.has_bars,
                margin_width: of.margins[0],
                margin_height: of.margins[1],
            };
            return Told::Sized(number, (Size { width, height }, Zoom::near(zoom), owner));
        }
        Done::Here(Noted {
            document,
            what: Happened::Film(film, does),
        }) => return Told::Film(document, Film(film), does),
        Done::Here(Noted {
            document,
            what: Happened::Service(says),
        }) => {
            let at = at as u32;
            return Told::Service { document, at, says };
        }
        Done::Here(of) => (of.document, happened(of.what)),
        Done::Left(of) => {
            let document = match &of {
                Left::To { sent, .. } => sent.document,
                Left::Reload(document) | Left::Go(document, _) => *document,
            };
            (document, left(of))
        }
        Done::Took { number, bytes } => return Told::Took { number, bytes },
        Done::Says {
            number,
            says,
            bytes,
        } => {
            return Told::Says {
                at,
                number,
                says,
                bytes,
            };
        }
    };
    let at = at as u32;
    Told::Did(document, did.map(|did| Box::new(Long::Did { at, did })))
}

/// As much of a text as a dialog shows.
fn shown(mut of: String) -> Str<DIALOG> {
    let units = of.char_indices().scan(0, |units, (at, c)| {
        *units += c.len_utf16();
        Some((at, *units))
    });
    let end = units.into_iter().find(|(_, units)| *units > SHOWN);
    if let Some((at, _)) = end {
        of.truncate(at);
    }
    Str::new(of).expect("no unit of UTF-16 takes more than 3 bytes")
}

fn happened(of: Happened) -> Option<Did> {
    Some(match of {
        Happened::Title(title) => Did::Title {
            title: Str::new(title)?,
        },
        Happened::Cursor(name) => Did::Cursor {
            name: Str::new(name)?,
        },
        Happened::Under { link, title } => Did::Under {
            link: Str::cut(&link),
            title: Str::cut(&title),
        },
        Happened::Asks {
            number,
            kind,
            said,
            first,
        } => Did::Asks {
            number,
            kind: match kind {
                Asks::Alert => Dialog::Alert,
                Asks::Confirm => Dialog::Confirm,
                Asks::Prompt => Dialog::Prompt,
            },
            said: shown(said),
            first: shown(first),
        },
        Happened::Saves(of) => Did::Saves {
            file: told::Saved {
                number: of.number,
                from: of.from,
                whole: of.whole,
                name: Str::new(of.name)?,
                address: Str::new(of.address)?,
                kind: Str::new(of.kind)?,
                bytes: Bytes::new(of.bytes)?,
            },
        },
        Happened::MayLeave(asks) => Did::MayLeave { asks },
        Happened::Found {
            number,
            count,
            active,
        } => Did::Found {
            number,
            count,
            active,
        },
        Happened::Menu(of) => {
            // One whose address is longer than any may be is none here.
            let address = |of: Option<String>| of.and_then(Str::new);
            Did::Menu {
                asked: Menu {
                    at: Place(of.at[0], of.at[1]),
                    is_by_key: of.is_by_key,
                    link: address(of.link),
                    image: address(of.image),
                    has_text: of.has_text,
                    field: of.field,
                },
            }
        }
        // Markup that is too long is left out, and its text goes alone.
        Happened::Copies(clip) => Did::Copies {
            clip: Copied {
                text: clip.text.and_then(Str::new),
                html: clip.html.and_then(Str::new),
                has_picture: clip.picture.is_some(),
                custom: (!clip.custom.is_empty())
                    .then(|| custom_data::write(&clip.custom))
                    .and_then(Bytes::new),
            },
        },
        Happened::Places(to) => Did::Places {
            bounds: bounds(&to),
        },
        Happened::Icon(address) => Did::Icon {
            address: Str::new(address)?,
        },
        Happened::Entry {
            address,
            state,
            how,
        } => Did::Entry {
            address: Str::new(address)?,
            state: Bytes::new(state)?,
            how: match how {
                Entered::Pushed => How::Pushed,
                Entered::Replaced => How::Replaced,
                Entered::Went(delta) => How::Went {
                    delta: Delta(delta),
                },
            },
        },
        Happened::FrameStands {
            window,
            address,
            markup,
            replaces,
        } => Did::FrameStands {
            window: Navigable(window),
            address: Str::new(address)?,
            text: Bytes::new(markup)?,
            replaces,
        },
        Happened::Windows(of) => Did::Windows { change: change(of) },
        Happened::Posts(of) => Did::Posts {
            post: Post {
                to: match of.to {
                    others::To::Window { from, to, target } => To::Window {
                        from: Navigable(from),
                        to: Navigable(to),
                        target: Str::new(target)?,
                    },
                    others::To::Port(number) => To::Port { port: Port(number) },
                    others::To::Worker { from, worker } => To::Worker {
                        from: Navigable(from),
                        worker,
                    },
                    others::To::Client(client) => To::Client {
                        client: Str::new(client)?,
                    },
                    others::To::Channel { from, name } => To::Channel {
                        from: Navigable(from),
                        name: Str::new(name)?,
                    },
                },
                ports: List::new(of.ports.iter().map(goes).collect())?,
                value: Bytes::new(of.value)?,
                came: of.came,
            },
        },
        Happened::Closes(window) => Did::Closes {
            window: Navigable(window),
        },
        Happened::LeavesKey(act) => Did::LeavesKey { act },
        Happened::HadKey(act) => Did::HadKey { act },
        Happened::Fills(is_on, number) => Did::Fills { is_on, number },
        Happened::Drags {
            texts,
            files,
            allowed,
            area,
            at,
        } => {
            let texts = texts.into_iter().filter_map(|[kind, text]| {
                Some(DragText {
                    kind: Str::new(kind)?,
                    text: Str::new(text)?,
                })
            });
            let files = files.into_iter().filter_map(Str::new).take(4096);
            let area = area.map(|[left, top, width, height]| Bounds {
                left: left.round() as i32,
                top: top.round() as i32,
                width: width.round() as u32,
                height: height.round() as u32,
            });
            let corner = area.map_or([0; 2], |area| [area.left, area.top]);
            Did::Drags {
                data: Dragged {
                    texts: List::new(texts.take(64).collect()).expect("so many were taken"),
                    files: List::new(files.collect()).expect("so many were taken"),
                    allowed,
                    is_dropped: false,
                },
                area,
                at: Place(at[0] - f64::from(corner[0]), at[1] - f64::from(corner[1])),
            }
        }
        Happened::DragIs { act, effect } => Did::DragIs { act, effect },
        Happened::DropOpens(act) => Did::DropOpens { act },
        Happened::HadPing(number) => Did::HadPing { number },
        Happened::FrameSettled(number) => Did::FrameSettled { number },
        Happened::LeavesWheel(act) => Did::LeavesWheel { act },
        Happened::Captures(is_held) => Did::Captures { is_held },
        Happened::Stops => Did::Stops,
        Happened::Focuses { window, is_left } => Did::Focuses {
            window: Navigable(window),
            is_left,
        },
        Happened::Tabs { window, is_on } => Did::Tabs {
            window: Navigable(window),
            is_on,
        },
        Happened::Turns([across, down]) => Did::Turns {
            by: Place(across, down),
        },
        Happened::Passes {
            act,
            window,
            at: [across, down],
            enters,
            leaves,
        } => Did::Passes {
            act,
            window: Navigable(window),
            at: Place(across, down),
            enters,
            leaves,
        },
        Happened::Connects(of) => Did::Connects {
            to: standing::connects(of)?,
        },
        Happened::Worker(does) => Did::Worker {
            does: standing::does(does),
        },
        Happened::WorkerEnds => Did::WorkerEnds,
        Happened::Service(_) => unreachable!("it is told with the numbers of requests"),
        Happened::Port(does) => Did::Ports {
            does: match does {
                others::Does::Starts(of) => ports::Does::Starts { port: Port(of) },
                others::Does::Closes(of) => ports::Does::Closes { port: Port(of) },
                others::Does::Heard(of, count) => ports::Does::Heard {
                    port: Port(of),
                    count,
                },
            },
        },
        Happened::Picks {
            number,
            field: [left, top, right, bottom],
            size: [width, height],
            bar,
            is_rtl,
            is_loose,
        } => Did::Picks {
            picker: told::Picks {
                number,
                field: told::Sides {
                    left,
                    top,
                    right,
                    bottom,
                },
                size: Size { width, height },
                bar,
                is_rtl,
                is_loose,
            },
        },
        Happened::ReadsClipboard(number) => Did::ReadsClipboard { number },
        Happened::Chooses {
            number,
            accept,
            is_several,
        } => Did::Chooses {
            number,
            accept: Str::cut(&accept),
            is_several,
        },
        Happened::PickerGone(picker) => Did::PickerGone { picker },
        Happened::ContentLoaded => Did::ContentLoaded,
        Happened::Loaded => Did::Loaded,
        Happened::Cookie(cookie) => Did::Cookie {
            cookie: Str::new(cookie)?,
        },
        Happened::Stored { kind, key, value } => Did::Stored {
            area: match kind {
                Kind::Local => Area::Local,
                Kind::Session => Area::Session,
            },
            key: maybe(key)?,
            value: maybe(value)?,
        },
        Happened::FrameGone(_)
        | Happened::FrameSized(..)
        | Happened::Film(..)
        | Happened::Took { .. } => {
            unreachable!("it has a message of its own")
        }
    })
}

fn left(of: Left) -> Option<Did> {
    Some(match of {
        Left::To { sent, aim } => Did::Leaves {
            to: target(*sent, aim)?,
        },
        Left::Reload(_) => Did::Reloads,
        Left::Go(_, delta) => Did::Goes {
            delta: Delta(delta),
        },
    })
}

fn target(sent: Sent, aim: Aim) -> Option<Target> {
    let header = |(name, value): (String, String)| {
        Some(Header {
            name: Str::new(name)?,
            value: Str::new(value)?,
        })
    };
    let headers: Option<Vec<_>> = sent.headers.into_iter().map(header).collect();
    Some(Target {
        method: Str::new(sent.method)?,
        address: Str::new(sent.address)?,
        headers: List::new(headers?)?,
        body: match sent.body {
            Some(body) => Some(Bytes::new(body)?),
            None => None,
        },
        replaces: aim.replaces,
        window: Str::new(aim.window)?,
        stands: match aim.stands {
            Stands::Front => Disposition::Front,
            Stands::Behind => Disposition::Behind,
            Stands::Window => Disposition::Window,
        },
        popup: aim.popup.as_ref().map(bounds),
        policy: Str::new(aim.policy)?,
        download: match aim.download {
            Some(name) => Some(Str::new(name)?),
            None => None,
        },
        other: (aim.other != 0).then_some(Navigable(aim.other)),
        is_of_link: aim.is_of_link,
        is_of_form: aim.is_of_form,
    })
}

/// `None` for what is none, and an outer `None` where it is too long.
#[expect(
    clippy::option_option,
    reason = "one says that there is none and one that it is too long"
)]
fn maybe<const N: usize>(of: Option<String>) -> Option<Option<Str<N>>> {
    match of {
        None => Some(None),
        Some(of) => Str::new(of).map(Some),
    }
}
