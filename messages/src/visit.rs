//! What the host gives a page as it opens, and what of it the host hears while the person has it before them. Both are longer than
//! a message may be, and go in parts of it.

use crate::caches;
use crate::custom_data::CUSTOM;
use crate::databases;
use crate::field::{choice, record};
use crate::films::{Break, Film};
use crate::locks;
use crate::ports::{self, Port};
use crate::service_workers::{self, Registration, Runs};
use crate::standing::{self, Connects, Stands, Thrown};
use crate::timing::Timing;
use crate::windows::{Change, Navigable, Post};
use crate::{Bytes, Document, Field, List, Piece, Str, ToRenderer, Wrong};

/// The most bytes of one thing that a page did, and so of a text in it: an item that fills Chrome's quota of 5 Mi units
/// (renderer/web/src/storage.rs), three bytes each.
pub const LONGEST: usize = 16 * 1024 * 1024;

/// The longest name that a page gives a file, and how much of the file it says at once.
pub const NAME: usize = 4096;
pub const PIECE: usize = 1 << 20;
/// The most bytes of what a person looks for in a page.
pub const WORDS: usize = 4096;

/// The most bytes of a text that an input method has the person write at once, or has under way.
pub const COMPOSED: usize = 1 << 14;

/// The most bytes of a text that a page puts on the system's clipboard or gets from there, and of markup.
pub const CLIPBOARD: usize = 1 << 20;
pub const MARKUP: usize = 1 << 22;
/// The most bytes that the file of a picture has which a page gets from there, and that the pixels have of one that it puts there.
pub const PICTURE: usize = 1 << 27;

type Text = Str<LONGEST>;

record! {
    /// What the page finds: HTML §7.4.1.1 "document state" and "session history entry", and the stores of its origin.
    pub struct Opens {
        /// As URL §4.5 "URL serializing" writes it, with its fragment.
        pub address: Text,
        /// The essence of its type, which has a document by `mime_sniff::Comes`.
        pub kind: Str<256>,
        /// HTML §7.3.1: the target name of the navigable that shows it.
        pub name: Text,
        /// `document.referrer`, empty without one.
        pub referrer: Text,
        /// A set-cookie-string for each cookie that a script of the page may see.
        pub cookies: List<Text, 4096>,
        pub local: List<Item, { 1 << 20 }>,
        pub session: List<Item, { 1 << 20 }>,
        /// The states and the names of the entry as `Did::Entry` gave them, empty for an entry that has none yet.
        pub state: Bytes<LONGEST>,
        /// How many entries of the session history are before and behind it.
        pub before: u32,
        pub behind: u32,
        pub browser: Browser,
        pub window: Window,
        /// When the page begins, in milliseconds since 1970, which its clock counts from.
        pub time: u64,
        /// How much earlier the navigation began that led to it, in tenths of a millisecond, how that did, and what is said of its request.
        pub lead: u32,
        pub how: NavigationType,
        pub timing: Timing,
        /// The value of the response's header `Refresh`, or empty.
        pub refresh: Text,
        /// The status of its response, and 0 where none brought it.
        pub status: u32,
        pub policies: List<Policy, 1024>,
        /// The values of its header `Permissions-Policy`, or nothing.
        pub permissions: Text,
        /// Those of its header `Reporting-Endpoints`, or nothing.
        pub endpoints: Text,
        /// The parameter `charset` of its Content-Type, or empty.
        pub charset: Str<64>,
        /// Whether who opens the page has no hold on its window: no message is posted to it, and nobody gave it a name.
        pub apart: bool,
        /// Whether its scripts may share memory: HTML §8.1.3.5 "cross-origin isolated capability".
        pub isolated: bool,
        /// Whether they open windows without an act of the person: the host's `--disable-popup-blocking`.
        pub popups: bool,
        /// The worker that it is there for: no script is to see the document, which the zone made for that.
        pub stands: Option<Stands>,
        /// What a service worker is, of one that has this renderer: the document is there for it alone.
        pub runs: Option<Runs>,
        /// The registration whose active worker serves the document.
        pub served: Option<Registration>,
        /// Of a document that a frame shows what is around it, or none of the page's own.
        pub within: Option<Within>,
        /// The other windows that it can reach, each as it is there, and who opened its own.
        pub others: List<Change, WINDOWS>,
        /// What its random numbers are drawn from, another one at each visit: `Math.random`'s, and `crypto`'s, whose key no number
        /// of the former tells.
        pub seed: u64,
        pub secret: [u64; 4],
        pub permits: Permits,
    }
}

record! {
    /// What the person allows the site of the page beyond what every page may do. That a renderer knows it authorizes nothing: the zone asks its own
    /// store at each act.
    #[derive(Copy)]
    pub struct Permits {
        pub clipboard_read: Permitted,
        pub local_network: Permitted,
        pub loopback_network: Permitted,
    }
}

choice! {
    /// What a site asks the person for: Permissions §3.3 "powerful feature".
    #[derive(Copy, PartialOrd, Ord)]
    pub enum Permission {
        ClipboardRead = 1,
        /// Local Network Access §3.3: the servers of the network around this machine, and those of the machine.
        LocalNetwork = 2,
        LoopbackNetwork = 3,
    }
}

choice! {
    /// Permissions §3.1 "permission state".
    #[derive(Copy)]
    pub enum Permitted {
        /// The person is asked first.
        Asks = 1,
        Allowed = 2,
        Blocked = 3,
    }
}

choice! {
    /// Navigation Timing §4.4 "navigation type".
    pub enum NavigationType {
        Navigates = 1,
        Reloads = 2,
        /// To an entry of the session history.
        Traverses = 3,
    }
}

/// How many documents a frame may be in, one in the other.
pub const DEEPEST: usize = 1000;

/// How many changes tell a document of all windows that it can reach.
pub const WINDOWS: usize = 1 << 16;

record! {
    /// What a document in a frame knows of the documents around it, which are none of its renderer's.
    pub struct Within {
        /// HTML §7.2.4 `location.ancestorOrigins`: each document's origin as its serialization, the innermost first.
        pub around: List<Str<1024>, DEEPEST>,
        /// Their windows, in the same order.
        pub windows: List<Navigable, DEEPEST>,
        /// HTML §7.1.5 Sandboxing: what the sandboxes around it forbid, as the number of `csp::sandbox::Flags`.
        pub sandbox: u32,
        /// Permissions Policy §4.3: which features they withhold from it, as the numbers of `csp::permissions::Inherited`.
        pub withheld: [u32; 4],
        /// Whether it, or a document around it, is of another site than the page: it is no "same-site" one to cookies.
        pub is_cross_site: bool,
        /// HTML §7.3.1.7 "The rules for choosing a navigable": the windows that it opens are as if by `noopener`, since its origin is another than
        /// that of the page, whose opener policy is "same-origin".
        pub opens_alone: bool,
        /// The site of the page, as a scheme and a host.
        pub site: Str<1024>,
        /// "Fallback base URL", for a document whose address is none that others are resolved by, or empty.
        pub base: Text,
        /// The origin that 'self' is in the policies that the document has from the one around it, or empty where it has its own.
        pub own: Str<1024>,
    }
}

record! {
    /// A header of the document's response that states policies of Content Security Policy, in their order there.
    pub struct Policy {
        /// `Content-Security-Policy`, and not `Content-Security-Policy-Report-Only`.
        pub is_enforced: bool,
        pub header: Text,
    }
}

record! {
    /// What a page can ask of the browser and the machine: the same that its requests say.
    pub struct Browser {
        /// `navigator.userAgent` and `navigator.platform`.
        pub user_agent: Str<1024>,
        pub platform: Str<64>,
        /// `navigator.languages`, the most preferred first.
        pub languages: List<Str<64>, 64>,
        /// The IANA name of the machine's time zone.
                pub time_zone: Str<64>,
        pub hints: Hints,
    }
}

record! {
    /// `navigator.userAgentData`: User-Agent Client Hints §3.
    pub struct Hints {
        /// Each with its version and its full version.
        pub brands: List<Brand, 16>,
        pub full_version: Str<64>,
        pub platform: Str<64>,
        pub platform_version: Str<64>,
        pub architecture: Str<64>,
        pub bitness: Str<64>,
        pub model: Str<64>,
        /// With a space between two.
        pub form_factors: Str<256>,
        pub mobile: bool,
        pub wow64: bool,
    }
}

record! {
    pub struct Brand {
        pub name: Str<64>,
        pub version: Str<64>,
        pub full_version: Str<64>,
    }
}

record! {
    /// What the person has the page in.
    pub struct Window {
        /// What shows the page, in pixels of the screen, and how many of these a CSS pixel is wide there.
        pub page: Size,
        pub zoom: Zoom,
        /// What of that is the screen's own.
        pub scale: Zoom,
        /// `screenX`, `screenY`, `outerWidth` and `outerHeight`, which with the screen's are in CSS pixels at no zoom.
        pub whole: Bounds,
        pub screen: Size,
        pub owner: Owner,
        /// HTML §6.2 "Page visibility": it is in a tab behind the one that the person has before them.
        pub is_hidden: bool,
        /// HTML §7.2.2.5 "Script access to browser interface elements": it is a popup, which has none of the bars.
        pub is_popup: bool,
        /// mediaqueries-5 §5.7 "display-mode": the browser's window has the whole screen.
        pub is_full: bool,
    }
}

record! {
    /// A window's place on the screen and its size, in CSS pixels.
    #[derive(Copy)]
    pub struct Bounds {
        pub left: i32,
        pub top: i32,
        pub width: u32,
        pub height: u32,
    }
}

record! {
    /// What a frame's document has of its container beside its size: Blink's FrameOwnerProperties.
    #[derive(Copy)]
    pub struct Owner {
        /// css-color-adjust-1 §2.3 "Effects of the used color scheme": whether that is of the dark scheme, so that a document which is not has a
        /// ground of its own.
        pub is_dark: bool,
        /// Whether the document is asked for the dark one.
        pub asks_dark: bool,
        /// HTML §15.3.2 "The page": whether its window may have scroll bars, and the margins of its body from the edges at the left and right and
        /// from those above and below.
        pub has_bars: bool,
        pub margin_width: Option<u32>,
        pub margin_height: Option<u32>,
    }
}

/// `devicePixelRatio`, and of a frame that of the page times what `zoom` says of its container: css-viewport-1 §6.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Zoom(f32);

// None that there is is a NaN.
impl Eq for Zoom {}

impl Zoom {
    pub const ONE: Zoom = Zoom(1.0);
    /// What `zoom` may say has no end, and lengths have one.
    const ENDS: [f32; 2] = [0.01, 1000.0];

    /// The nearest one that there is.
    pub fn near(zoom: f64) -> Zoom {
        let [least, most] = Zoom::ENDS;
        let zoom = zoom as f32;
        Zoom(if zoom.is_nan() {
            1.0
        } else {
            zoom.clamp(least, most)
        })
    }

    pub fn get(self) -> f64 {
        self.0.into()
    }
}

impl Field for Zoom {
    const MOST: usize = u32::MOST;

    fn write(&self, to: &mut Vec<u8>) {
        self.0.to_bits().write(to);
    }

    fn read(from: &mut Piece<'_>) -> Result<Zoom, Wrong> {
        let zoom = f32::from_bits(u32::read(from)?);
        let [least, most] = Zoom::ENDS;
        (least..=most)
            .contains(&zoom)
            .then_some(Zoom(zoom))
            .ok_or(Wrong::Infinite)
    }
}

record! {
    pub struct Size {
        pub width: u32,
        pub height: u32,
    }
}

impl Owner {
    /// That of a page, whose window is light until there is a setting.
    pub const NONE: Owner = Owner {
        is_dark: false,
        asks_dark: false,
        has_bars: true,
        margin_width: None,
        margin_height: None,
    };
}

impl Window {
    /// Chrome's window of 1280 by 720 on a common screen: for a page that no window shows.
    pub const COMMON: Window = Window {
        page: Size {
            width: 1280,
            height: 720,
        },
        zoom: Zoom::ONE,
        scale: Zoom::ONE,
        whole: Bounds {
            left: 0,
            top: 0,
            width: 1280,
            height: 807,
        },
        screen: Size {
            width: 1920,
            height: 1080,
        },
        owner: Owner::NONE,
        is_hidden: false,
        is_popup: false,
        is_full: false,
    };
}

record! {
    /// An item of a storage area.
    pub struct Item {
        pub key: Text,
        pub value: Text,
    }
}

record! {
    /// What became of one, in the file of an area: it is gone where there is no value, and all are where there is no key.
    pub struct Written {
        pub key: Option<Text>,
        pub value: Option<Text>,
    }
}

record! {
    /// Another content of an element of a page of the browser's own.
    pub struct Edit {
        /// The id of the element, a child of the body, or nothing for the body itself.
        pub of: Str<16>,
        /// Behind so many of its children, so many go, and these come in their place.
        pub at: u32,
        pub drops: u32,
        /// Whole elements, written by the zone, in which every text that a site wrote is no markup.
        pub puts: Text,
    }
}

record! {
    /// What a page of the browser's own holds from now on.
    pub struct Content {
        /// One after the other, each of what those before left.
        pub edits: List<Edit, { 1 << 16 }>,
        /// The id of the element that is to be seen of it, or nothing.
        pub seen: Text,
    }
}

choice! {
    /// What the person does to the page that they have before them.
    pub enum Input {
        /// The window that the document is in has these sizes from now on.
        Window { window: Window, } = 1,
        Pointer { pointer: Pointer, } = 2,
        Key { key: Key, } = 3,
        /// The session history of the page around all, whose window is this one, has so many entries, of which so many are before the current one.
        /// `is_joint`: some are of its frames alone, so where one of its documents goes in it is asked for by `Did::Goes`. `heard`: how many the
        /// renderer had made by then, by its `Did::Entry`. Those behind that come on top.
        History { window: Navigable, at: u32, count: u32, is_joint: bool, heard: u32, } = 4,
        /// A window of the page that another renderer shows, or whose container it has, is another one now.
        Windows { change: Change, } = 5,
        /// So much of the messages that the page posted to other renderers went on, by `Post::weight`, so it may say as much more.
        PostsTaken { weight: u32, } = 6,
        /// A document of another renderer has a window go somewhere whose container is in this one, which asks for it as a frame's document, with
        /// this number. `is_first`: it stood there before its page was left, and does not go where it went somewhere by itself meanwhile.
        FrameGoes { window: Navigable, number: u32, is_first: bool, } = 7,
        /// A document of another renderer has this one go to this address, which is its own but for the fragment.
        Moves { address: Str<{ ToRenderer::ADDRESS }>, replaces: bool, } = 8,
        /// The other end of this port, or its owner, is gone, and all that it posted came.
        PortCloses { port: Port, } = 9,
        /// What `Did` has of these names, in another renderer. The window is the page's own where Tab comes into it.
        Focuses { window: Navigable, is_left: bool, } = 10,
        Tabs { window: Navigable, is_on: bool, } = 11,
        /// The wheel was turned so far over this window.
        Turns { window: Navigable, by: Place, } = 12,
        /// They did something in a document in one of its frames that another renderer has: HTML §6.4.2 "activation notification".
        Touches = 13,
        /// Another renderer has the next document of its window, or none is left there: it hears of that and is gone.
        Retires = 14,
        /// Whether the document that another renderer has in this window may have a use for the wheel: something in it goes, or a script of it hears
        /// of turns and may cancel them. It may until this is said.
        Holds { window: Navigable, is_held: bool, } = 15,
        /// Nobody shows the picker of this number that the page asked for: see `Did::Picks`.
        PickerRefused { picker: u32, } = 16,
        /// A film of the document's stops at this picture: see `films`.
        FilmBreaks { film: Film, at: Break, } = 61,
        /// They answer the dialog of this number, by OK or not, with this in the field of a prompt.
        Answers { number: u32, is_ok: bool, text: Str<{ DIALOG }>, } = 17,
        /// They look for these words in the documents that are here of this one's window and of those in it. The answers have the number.
        Finds { number: u32, text: Str<WORDS>, } = 45,
        /// They go to the next place of that search, or to the one before: from the end of these documents, and from their last place to the first.
        FindsNext { number: u32, is_on: bool, is_anew: bool, wraps: bool, } = 46,
        /// They are done with it, and the place that they were at is selected, or nothing.
        EndsFind { selects: bool, } = 47,
        /// They chose this in the menu for what `Did::Menu` had last.
        Menu { choice: Choice, } = 44,
        /// The window that one of the documents opened is a tab, of these sizes, and the `about:blank` that it shows has this number.
        Stands { document: Document, window: Navigable, sizes: Window, } = 40,
        /// Another document is to take the place of this one: HTML §7.5.9 Unloading documents, "steps to fire beforeunload". `Did::MayLeave` says what
        /// came of it.
        AsksToLeave = 18,
        /// They stop the document, HTML §7.2.2.1 `window.stop()`.
        Stops = 41,
        /// Blink's InsertVisualStateCallback: who runs the page wants to know when it is drawn as it is now, with the pictures in it that are there.
        Draws { number: u32, } = 48,
        /// It stands behind something that the person did, and `Did::HadPing` answers it once the page came to it: see host/src/solving/silent.rs.
        Pings { number: u32, } = 51,
        /// They chose the files that came by `ToRenderer::File` before this, or left without any, where `Did::Chooses` asked under this number.
        Chosen { number: u32, is_left: bool, } = 19,
        /// The person allows the site of the page this from now on.
        Permits { now: Permits, } = 49,
        /// The document does not get what is on the clipboard, for which `Did::ReadsClipboard` asked under this number.
        ReadsNothing { number: u32, } = 50,
        /// An input method has this text under way where the person writes, in place of the one that it had there, or none any more. Of its units of
        /// UTF-16 those from one of `selected` to the other are selected, and the method is at those of `now`.
        Composes { text: Str<COMPOSED>, selected: [u32; 2], now: [u32; 2], } = 52,
        /// It writes this, in place of what it has under way.
        Writes { text: Str<COMPOSED>, } = 53,
        /// What is under way is written as it stands.
        EndsComposing = 54,
        /// A document connects to the worker that this renderer is there for, which has this port from now on.
        Connects { port: Port, } = 55,
        /// The worker did not run to which the document connects by this port, or its script threw.
        ConnectFails { port: Port, thrown: Option<Thrown>, } = 56,
        /// The document has the screen, or has it no more, or did not get it: the answer to its `Did::Fills` of this number. By 0 the screen is taken
        /// from it, whatever it asked for since.
        Fills { is_on: bool, number: u32, } = 57,
        /// The drag that `Did::Drags` began is over, with this of `effect`, where the pointer was then. What it had is on nobody's way any more.
        DragEnds { pointer: Pointer, effect: u32, } = 59,
        /// The same of what another renderer shows in this window, whose container then has it in the document around, or no more.
        FrameFills { window: Navigable, is_on: bool, } = 58,
        /// Who runs the page wants to know, by `Did::FrameSettled`, when the container of this window is laid out as it is by all that was said before.
        FrameSettles { window: Navigable, number: u32, } = 60,
    }
}

record! {
    /// Pointer Events 4 §11.1 MouseEvent interface. `at` and a wheel's way are in pixels of the screen, the other two in CSS pixels at no zoom.
    pub struct Pointer {
        /// By this the page names it: see `Did::Passes`.
        pub number: u32,
        pub act: Act,
        /// Where it is in the page's window, and on the screen.
        pub at: Place,
        pub screen: Place,
        /// How far it came since the act before, by the window's count: a page has its own.
        pub moved: Place,
        /// `buttons` behind the act.
        pub buttons: u32,
        pub keys: Keys,
    }
}

choice! {
    pub enum Act {
        Move = 1,
        /// It went out of the page.
        Leave = 2,
        /// `button`, and how many presses there were in a row with this one.
        Press { button: u32, clicks: u32, } = 3,
        Release { button: u32, clicks: u32, } = 4,
        /// How far the wheel turns, to the right and down, and how far that scrolls the document: less by as much as its container makes it larger.
        Wheel { by: Place, scrolls: Place, } = 5,
        /// It is there though it did not move, since another document had it until now: what it comes into or goes out of by that hears of it.
        Over = 6,
        /// A drag goes on over the document, goes out of it, or ends there: see `Stores::Dragged`.
        Drag = 7,
        DragLeave = 8,
        Drop = 9,
    }
}

record! {
    /// UI Events §3.5.1 Interface KeyboardEvent.
    pub struct Key {
        /// Greater than that of the act before it. By this a page says what it left of it: `Did::LeavesKey`.
        pub act: u32,
        pub is_down: bool,
        pub key: Str<32>,
        pub code: Str<32>,
        /// `keyCode` and `location`.
        pub number: u32,
        pub location: u32,
        pub repeats: bool,
        /// What it types, a carriage return for Enter, or nothing.
        pub text: Str<32>,
        pub keys: Keys,
    }
}

record! {
    /// The keys that are down and change what another key or the pointer does.
    pub struct Keys {
        pub alt: bool,
        pub control: bool,
        pub meta: bool,
        pub shift: bool,
    }
}

/// So far to the right and down, or so much further where it is a way: in pixels of any size, so either may have a fraction or be less
/// than none.
#[derive(Clone, Copy, PartialEq, Default, Debug)]
pub struct Place(pub f64, pub f64);

// No place that is read is a NaN.
impl Eq for Place {}

impl Field for Place {
    const MOST: usize = 2 * u64::MOST;

    fn write(&self, to: &mut Vec<u8>) {
        self.0.to_bits().write(to);
        self.1.to_bits().write(to);
    }

    fn read(from: &mut Piece<'_>) -> Result<Place, Wrong> {
        let mut side = || {
            let side = f64::from_bits(u64::read(from)?);
            side.is_finite().then_some(side).ok_or(Wrong::Infinite)
        };
        Ok(Place(side()?, side()?))
    }
}

/// Bytes of a text that a dialog shows, and of what a person writes there.
pub const DIALOG: usize = 8000;

choice! {
    pub enum Dialog {
        Alert = 1,
        Confirm = 2,
        Prompt = 3,
    }
}

choice! {
    /// What the page did on the path that is the visit.
    pub enum Did {
        /// `document.title` is another.
        Title { title: Text, } = 1,
        /// The same document has this address now, and these states and names of its entry.
        Entry { address: Text, state: Bytes<LONGEST>, how: How, } = 2,
        /// Its DOMContentLoaded event and its load event were fired.
        ContentLoaded = 3,
        Loaded = 4,
        /// A script gave `document.cookie` this set-cookie-string.
        Cookie { cookie: Text, } = 5,
        /// A script wrote an item, took it away where there is no value, or took all away where there is no key.
        Stored { area: Area, key: Option<Text>, value: Option<Text>, } = 6,
        /// It asks for another document. Nothing changes for it before that one is there.
        Leaves { to: Target, } = 7,
        /// `location.reload()`
        Reloads = 8,
        /// It goes so many entries on, or back, to one of another document, or in a history that is joint.
        Goes { delta: Delta, } = 9,
        /// The page's icon is another, or it has none where the address is empty.
        Icon { address: Text, } = 10,
        /// The pointer looks so where it is now: one of css-ui-4 §5.1.1's keywords, but `auto`.
        Cursor { name: Str<16>, } = 11,
        /// What is under the pointer from now on leads to this address and has these words in its `title`, each empty for none.
        Under { link: Str<{ DIALOG }>, title: Str<{ DIALOG }>, } = 53,
        /// A window whose container it has is there, or gone, or has another name, or its own has.
        Windows { change: Change, } = 12,
        /// It posts a message to a window or a port of another renderer.
        Posts { post: Post, } = 13,
        Ports { does: ports::Does, } = 14,
        /// HTML §6.6.2: this window has the focus of the page from now on. `is_left`: whether what had it in the document that loses it is to have it
        /// no more.
        Focuses { window: Navigable, is_left: bool, } = 15,
        /// Tab goes on into this window of another renderer, or from the page's own to what is behind its container; or back, with `is_on` not
        /// true.
        Tabs { window: Navigable, is_on: bool, } = 16,
        /// The wheel was turned so far, for which the page has no use: it is for the document around it.
        Turns { by: Place, } = 17,
        /// The pointer is over a container whose document another renderer has, at this place of its content box, so that the act of this number
        /// is for that document: it comes there first, or leaves where `leaves`.
        Passes { act: u32, window: Navigable, at: Place, enters: bool, leaves: bool, } = 18,
        /// A field opens its picker, HTML §4.10.5.4 "show the picker, if applicable", which is a document of its own that the window shows above
        /// all others. The answer is `ToRenderer::Picker` or `Input::PickerRefused`.
        Picks { picker: Picks, } = 19,
        /// The picker of this number is closed. Its document stands until `Input::Retires`.
        PickerGone { picker: u32, } = 20,
        /// HTML §8.9.1 Simple dialogs: a script of the document stands still until the dialog of this number is answered. `said` is its text, and `first`
        /// what is in the field of a prompt at first.
        Asks { number: u32, kind: Dialog, said: Str<{ DIALOG }>, first: Str<{ DIALOG }>, } = 21,
        /// The document that the last press of the pointer went to has all that it does until its last button is let go, wherever that is, or no more
        /// than what is over it: Pointer Events §4 "pointer capture", and what Chrome does by itself for a press in a frame.
        Captures { is_held: bool, } = 40,
        /// A script closes the window of a tab, its own or another: HTML §7.2.2.1 `close()`.
        Closes { window: Navigable, } = 41,
        /// The document made a SharedWorker. The answer is what comes by the port, or `Input::ConnectFails`.
        Connects { to: Connects, } = 57,
        /// What became of the worker that this renderer is there for.
        Worker { does: standing::Does, } = 56,
        /// The service worker of this renderer says this.
        Service { says: service_workers::Says, } = 58,
        /// The dedicated worker that has this document ended.
        WorkerEnds = 62,
        /// To an `Input::Finds`, and then to each `Input::FindsNext`: how many places there are, and at which the person is, from 1 on, or 0.
        Found { number: u32, count: u32, active: u32, } = 46,
        /// A script moves or resizes the window that its page is in, which it may where that is a popup.
        Places { bounds: Bounds, } = 49,
        /// The person asked for the menu of the browser, and the page kept nothing back.
        Menu { asked: Menu, } = 44,
        /// This is to go to the system's clipboard, which it does for something that the person did in the page just now.
        Copies { clip: Copied, } = 45,
        /// Some rows of the picture that the next `Copies` is of, after all those above them.
        CopiesRows { rows: Rows, } = 54,
        /// A script of the document wants what is on the system's clipboard, by what the zone knows of the document and what the person allows its site
        /// or is asked now. The answer is a `ToRenderer::Pasted` or an `Input::ReadsNothing`. One waits at a time.
        ReadsClipboard { number: u32, } = 51,
        /// The document, or one of its frames in this renderer, wants the person to be asked before another takes its place, or none does.
        MayLeave { asks: bool, } = 22,
        /// A control asks for files of the person's, or for one, under this number: HTML §4.10.5.1.17 File Upload state. `accept`: its attribute of
        /// that name. The answer is `Input::Chosen`.
        Chooses { number: u32, accept: Str<{ DIALOG }>, is_several: bool, } = 47,
        /// The document has the person keep a file whose bytes it has itself.
        Saves { file: Saved, } = 23,
        /// No listener held this keydown back, by its `Key::act`, and the page itself had no use for it: the browser may have one.
        LeavesKey { act: u32, } = 42,
        /// The page is through with this keydown, by its `Key::act`, whether it left it or not: the next key may go on.
        HadKey { act: u32, } = 50,
        /// The page came to the `Input::Pings` of this number.
        HadPing { number: u32, } = 52,
        /// To the `Input::FrameSettles` of this number: the size of what the window shows was said before this where it is another now.
        FrameSettled { number: u32, } = 63,
        /// No listener held back this turn of the wheel, by its `Pointer::number`, which came with Ctrl: the browser zooms by it.
        LeavesWheel { act: u32, } = 48,
        /// A script or the person stopped the document: nothing more of its text is wanted, and what it goes to by itself is not either.
        Stops = 43,
        /// A frame shows an `about:` document that the renderer made without asking for it. `text`: the markup of an `about:srcdoc`.
        FrameStands { window: Navigable, address: Text, text: Bytes<LONGEST>, replaces: bool, } = 55,
        /// Fullscreen §3: an element of the document asks for the whole screen, or the document gives it back. `Input::Fills` is the answer.
        Fills { is_on: bool, number: u32, } = 59,
        /// The person drags this of the document from here on: see `Input::DragEnds`. `area`: where it stands in the window, and `at`: how far from its
        /// corner the pointer is.
        Drags { data: Dragged, area: Option<Bounds>, at: Place, } = 60,
        /// What a drag does where it is by the act of this number, as one of `effect`, or 0.
        DragIs { act: u32, effect: u32, } = 61,
        /// The document has no use for the link that fell on it by the act of this number: who runs the page opens it.
        DropOpens { act: u32, } = 64,
    }
}

record! {
    /// HTML §6.11.2 "drag data store", as far as another document may know it.
    pub struct Dragged {
        pub texts: List<DragText, 64>,
        /// The type of each file. Where they are dropped those come by `ToRenderer::File` before.
        pub files: List<Str<1024>, 4096>,
        /// Of `effect`, what the source allows.
        pub allowed: u32,
        /// The person let it go: the texts are told, and the files came.
        pub is_dropped: bool,
    }
}

record! {
    /// A text of the store by its type, which is empty until the drag is dropped.
    pub struct DragText {
        pub kind: Str<1024>,
        pub text: Str<CLIPBOARD>,
    }
}

/// What a drag does where it is dropped, as bits.
pub mod effect {
    pub const COPY: u32 = 1;
    pub const LINK: u32 = 2;
    pub const MOVE: u32 = 4;
    pub const EVERY: u32 = COPY | LINK | MOVE;
}

record! {
    /// What is copied, in each of the forms that it has.
    pub struct Copied {
        pub text: Option<Str<CLIPBOARD>>,
        pub html: Option<Str<MARKUP>>,
        /// `CopiesRows` said the picture.
        pub has_picture: bool,
        /// What `custom_data` writes.
        pub custom: Option<Bytes<CUSTOM>>,
    }
}

record! {
    /// Rows of a picture, whole ones, of pixels that are multiplied by their alpha.
    pub struct Rows {
        pub size: [u32; 2],
        /// No pixel of the picture lets anything through.
        pub is_opaque: bool,
        /// Which row is the first of these.
        pub from: u32,
        pub pixels: Bytes<PIECE>,
    }
}

record! {
    /// What the system's clipboard has, in each of the forms that a page may have.
    pub struct Clip {
        pub text: Option<Str<CLIPBOARD>>,
        pub html: Option<Str<MARKUP>>,
        /// From which unit of UTF-16 of the markup to which another program copied it, where that says so.
        pub part: Option<[u32; 2]>,
        /// The file of a picture, as the program that put it there made it.
        pub picture: Option<Bytes<PICTURE>>,
        /// What `custom_data` reads, if it is that.
        pub custom: Option<Bytes<CUSTOM>>,
    }
}

record! {
    /// A piece of a file: those bytes of `whole` that begin at `from`, after all before them.
    pub struct Saved {
        /// Which of the document's files it is of.
        pub number: u32,
        pub from: u32,
        pub whole: u32,
        /// What it is called by the element, or empty.
        pub name: Str<{ NAME }>,
        /// It begins with `blob:`.
        pub address: Text,
        pub kind: Str<1024>,
        pub bytes: Bytes<PIECE>,
    }
}

record! {
    /// What is there that the menu of the browser may be for.
    pub struct Menu {
        /// Where it was asked for, in the window of the document that says this, and whether by a key.
        pub at: Place,
        pub is_by_key: bool,
        /// Where a link leads, and the address of an image, if the menu is on one.
        pub link: Option<Text>,
        pub image: Option<Text>,
        /// It is on a text that is selected and that may be copied.
        pub has_text: bool,
        /// It is on a field that the person writes in, with whether there is anything in it.
        pub field: Option<bool>,
    }
}

choice! {
    /// What of the menu a page does itself.
    #[derive(Copy)]
    pub enum Choice {
        Copies = 1,
        Cuts = 2,
        SelectsAll = 3,
        /// Each of these two in a tab behind the one before the person, as a link by the button in the middle.
        OpensLink = 4,
        OpensImage = 5,
        /// In a window of its own.
        OpensLinkApart = 6,
        CopiesImage = 7,
    }
}

record! {
    pub struct Picks {
        /// Greater than those before it.
        pub number: u32,
        /// What is seen of its field, in the pixels of the window of the document that says this.
        pub field: Sides,
        /// How large it is as a whole, and how much wider where the window has less room below and above the field than it is high.
        pub size: Size,
        pub bar: u32,
        /// It begins at the field's right side.
        pub is_rtl: bool,
        /// The keys and what the pointer does elsewhere are the page's while it is open: the suggestions of a field that is written in.
        pub is_loose: bool,
    }
}

record! {
    pub struct Sides {
        pub left: u32,
        pub top: u32,
        pub right: u32,
        pub bottom: u32,
    }
}

choice! {
    /// How an entry of the session history came to be the active one.
    pub enum How {
        /// Behind the one that was, and those that were there are gone.
        Pushed = 1,
        Replaced = 2,
        /// By so many of the document's own. None: it did not go where a `Goes` has it.
        Went { delta: Delta, } = 3,
    }
}

choice! {
    /// §7.4.6.1 Updating the traversable: what the zone has a document do for a traversal, in the bytes of `ToRenderer::Goes`.
    pub enum Goes {
        /// The document of this window goes so many of its own entries on, or back, to the one with this address and these states and names. One
        /// that was loaded again since has none but the one that it stands at, and that one is made of these. `at`: which of all entries of the page it is.
        Within { window: Navigable, delta: Delta, address: Text, state: Bytes<LONGEST>, at: u32, } = 1,
        /// The next document of this frame stands at an entry with these states and names.
        Frame { window: Navigable, state: Bytes<LONGEST>, } = 2,
        /// This frame goes to an `about:` address, of which `about:srcdoc` has this markup. `is_first`: see `Input::FrameGoes`.
        Blank { window: Navigable, address: Text, text: Bytes<LONGEST>, is_first: bool, } = 3,
    }
}

impl Goes {
    /// The bytes that the parts of the message carry.
    pub fn bytes(&self) -> Vec<u8> {
        let mut bytes = Vec::new();
        self.write(&mut bytes);
        bytes
    }

    pub fn of(bytes: &[u8]) -> Result<Goes, Wrong> {
        Piece::whole(bytes)
    }
}

/// So many entries on, or back where it is less than none.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Delta(pub i32);

impl Field for Delta {
    const MOST: usize = u32::MOST;

    fn write(&self, to: &mut Vec<u8>) {
        self.0.cast_unsigned().write(to);
    }

    fn read(from: &mut Piece<'_>) -> Result<Delta, Wrong> {
        u32::read(from).map(|is| Delta(is.cast_signed()))
    }
}

choice! {
    pub enum Area {
        Local = 1,
        Session = 2,
    }
}

choice! {
    /// What the stores of a document's origin have that it did not do itself.
    pub enum Stores {
        /// The cookies that a script of it may see, from now on: `Opens::cookies`. So many of the `Did::Cookie` that its page said are in it.
        Cookies { all: List<Text, 4096>, written: u32, } = 1,
        /// `Did::Stored` of the document at the address `by`, which another renderer has.
        Stored { area: Area, key: Option<Text>, value: Option<Text>, by: Text, } = 2,
        /// What another renderer's document, or the person, did to its caches.
        Caches { change: caches::Change, } = 3,
        /// A drag is to come over it with this, or is to be dropped there. It stands before the act by which that is so.
        Dragged { data: Dragged, } = 4,
        /// This became of a registration of service workers of the origin.
        Workers { change: service_workers::Change, } = 5,
        /// The service worker of this renderer is to do this.
        Event { event: service_workers::Event, } = 6,
        /// What another renderer's document, or the person, did to its databases.
        Databases { change: databases::Change, } = 7,
        /// What another renderer's document did to its locks.
        Locks { change: locks::Broken, } = 8,
    }
}

impl Stores {
    /// The bytes that its parts carry.
    pub fn bytes(&self) -> Vec<u8> {
        let mut bytes = Vec::new();
        self.write(&mut bytes);
        bytes
    }

    pub fn of(bytes: &[u8]) -> Result<Stores, Wrong> {
        Piece::whole(bytes)
    }
}

choice! {
    /// Where a navigable stands that a navigation makes: Blink's NavigationPolicy, by the keys and the button that the person followed a link with.
    #[derive(Copy)]
    pub enum Disposition {
        /// In a tab in front of the page's, and a popup in its window.
        Front = 1,
        /// In a tab behind the page's.
        Behind = 2,
        /// In a window of its own, with tabs.
        Window = 3,
    }
}

record! {
    /// HTML §7.4.2.2 "navigate", as far as the page decides it.
    pub struct Target {
        pub method: Str<256>,
        pub address: Text,
        pub headers: List<Header, 64>,
        pub body: Option<Bytes<LONGEST>>,
        /// "History handling behavior" is "replace".
        pub replaces: bool,
        /// The name of the navigable that gets the document, `_blank` for a new one, or empty for the page's own.
        pub window: Text,
        /// Where a new one stands.
        pub stands: Disposition,
        /// It is a popup, which is to stand so.
        pub popup: Option<Bounds>,
        /// The referrer policy that the element states, or empty.
        pub policy: Str<64>,
        /// HTML §4.6.6 Downloading resources: the document is to be kept as a file, with the name that the element has for it, or empty.
        pub download: Option<Str<{ NAME }>>,
        /// The window that gets the document, where that is not the page's own and its container is in another renderer.
        pub other: Option<Navigable>,
        /// The person followed a link to it, whose address another than the page's author may have written.
        pub is_of_link: bool,
        /// HTML §4.10.22.3 Form submission algorithm: a form is sent by it.
        pub is_of_form: bool,
    }
}

record! {
    /// A header that the page itself sets, as a form does with its `Content-Type`.
    pub struct Header {
        pub name: Str<1024>,
        pub value: Str<{ 8 * 1024 }>,
    }
}

impl Opens {
    /// A page at this address that nobody was at before, or none where the address is longer than there may be.
    pub fn at(address: &str) -> Option<Opens> {
        let none = || Str::new("").expect("it is short");
        let empty = || List::new(Vec::new()).expect("it is short");
        Some(Opens {
            address: Str::new(address)?,
            kind: Str::new("text/html")?,
            name: none(),
            referrer: none(),
            cookies: List::new(Vec::new())?,
            local: empty(),
            session: empty(),
            state: Bytes::new([])?,
            before: 0,
            behind: 0,
            time: 0,
            lead: 0,
            how: NavigationType::Navigates,
            timing: Timing::none(),
            browser: Browser {
                user_agent: Str::new("")?,
                platform: Str::new("")?,
                languages: List::new(Vec::new())?,
                time_zone: Str::new("UTC")?,
                hints: Hints {
                    brands: List::new(Vec::new())?,
                    full_version: Str::new("")?,
                    platform: Str::new("")?,
                    platform_version: Str::new("")?,
                    architecture: Str::new("")?,
                    bitness: Str::new("")?,
                    model: Str::new("")?,
                    form_factors: Str::new("")?,
                    mobile: false,
                    wow64: false,
                },
            },
            window: Window::COMMON,
            refresh: none(),
            status: 0,
            policies: List::new(Vec::new())?,
            permissions: none(),
            endpoints: none(),
            charset: Str::new("")?,
            apart: false,
            isolated: false,
            popups: false,
            stands: None,
            runs: None,
            served: None,
            within: None,
            others: List::new(Vec::new())?,
            seed: 0,
            secret: [0; 4],
            permits: Permits {
                clipboard_read: Permitted::Asks,
                local_network: Permitted::Allowed,
                loopback_network: Permitted::Blocked,
            },
        })
    }

    /// The bytes that its parts carry.
    pub fn bytes(&self) -> Vec<u8> {
        let mut bytes = Vec::new();
        self.write(&mut bytes);
        bytes
    }

    pub fn of(bytes: &[u8]) -> Result<Opens, Wrong> {
        Piece::whole(bytes)
    }
}

impl Clip {
    /// The bytes that its parts carry.
    pub fn bytes(&self) -> Vec<u8> {
        let mut bytes = Vec::new();
        self.write(&mut bytes);
        bytes
    }

    pub fn of(bytes: &[u8]) -> Result<Clip, Wrong> {
        Piece::whole(bytes)
    }
}

impl Content {
    /// The bytes that its parts carry.
    pub fn bytes(&self) -> Vec<u8> {
        let mut bytes = Vec::new();
        self.write(&mut bytes);
        bytes
    }

    pub fn of(bytes: &[u8]) -> Result<Content, Wrong> {
        Piece::whole(bytes)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::records::Long;

    #[test]
    fn a_page_opens_with_what_was_said() {
        let text = |of: &str| Str::new(of).expect("it is short");
        let item = Item {
            key: text("k"),
            value: text("\u{e9}"),
        };
        let policy = Policy {
            is_enforced: true,
            header: text("img-src *"),
        };
        let opens = Opens {
            cookies: List::new(vec![text("a=1; Path=/")]).expect("it is short"),
            session: List::new(vec![item]).expect("it is short"),
            state: Bytes::new([1, 2]).expect("it is short"),
            before: 3,
            policies: List::new(vec![policy]).expect("it is short"),
            secret: [1, 2, 3, u64::MAX],
            ..Opens::at("https://a.test/").expect("it is short")
        };
        let bytes = opens.bytes();
        assert_eq!(Opens::of(&bytes), Ok(opens));
        assert!(Opens::of(&bytes[1..]).is_err());
    }

    /// What a page did may be as long as an item of its storage, and a record as long as it was.
    #[test]
    fn a_long_act_has_its_own_limit() {
        let title = |length: usize| Long::Did {
            at: 7,
            did: Did::Title {
                title: Str::new("a".repeat(length)).expect("it is no longer"),
            },
        };
        let bytes = title(LONGEST - 100).bytes().expect("it fits");
        assert_eq!(Long::of(&bytes), Ok(title(LONGEST - 100)));
        assert_eq!(title(LONGEST).bytes(), None);
        assert!(Long::most(1) < Long::most(3));
    }

    #[test]
    fn a_place_is_somewhere() {
        let read = |place: Place| {
            let mut bytes = Vec::new();
            place.write(&mut bytes);
            Piece::whole::<Place>(&bytes)
        };
        assert_eq!(read(Place(-1.5, 40.0)), Ok(Place(-1.5, 40.0)));
        for nowhere in [f64::NAN, f64::INFINITY] {
            assert_eq!(read(Place(0.0, nowhere)), Err(Wrong::Infinite));
        }
    }

    #[test]
    fn a_page_goes_back_as_well() {
        let went = Long::Did {
            at: 0,
            did: Did::Goes { delta: Delta(-3) },
        };
        let bytes = went.bytes().expect("it is short");
        assert_eq!(Long::of(&bytes), Ok(went));
    }
}
