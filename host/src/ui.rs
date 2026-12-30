//! The host's window, kept on its event loop's thread: it draws what the zone's thread hands it (screen.rs), with the pictures of the page
//! and of the panel, and hands the person's acts back. It holds no byte of a page but as text to draw. An act that
//! carries authority is confirmed on a surface drawn over everything else (confirmation.rs), which takes all input while shown.

use std::collections::BTreeMap;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender};
use std::time::Instant;

use apiclient_messages::visit::{self, Bounds};
use apiclient_sandbox::platform;
use apiclient_sandbox::pump::Waker;
use apiclient_window::clipboard::Contents;
use apiclient_window::{
    Button, Carried, Cursor, CursorIcon, Display, Frame, FrameLaid, Frames, Input, Key, Modifiers,
    Part, Shell, Writes,
};

use crate::confirmation::{Answer, Confirmation, Shown as Confirming};
use crate::context_menu::{self, Came};
use crate::drag_picture::{DragPicture, Seen};
use crate::edit_line::Field;
use crate::embeds::TabView;
use crate::lettering::{Sheet, plain};
use crate::own_text::{Asked, OwnTexts, Writer};
use crate::page_view::{PageView, Picture, Place, Sees};
use crate::panel::ConfirmLink;
use crate::picker::{Offer, Open, Picked};
use crate::pointer::{Area, Pointer, PointerInput, PointerKind};
use crate::quit_watch::{QuitWatch, Rests};
use crate::screen::{Above, Act, MUTED, PAPER, Page, Parts, Screen, Shown, panel_width};
use crate::solving::{Hearer, Root};
use crate::tab_strip_model::TabId;
use crate::text_edit::Points;
use crate::toolbar;
use crate::window_frame::{self, Hold};

/// What a page has dragged.
pub struct Dragged {
    /// For other programs.
    pub carried: Carried,
    /// What is seen of it under the pointer.
    pub seen: Option<Seen>,
}

/// Where something is dragged to that no page has.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Onto {
    /// The line of the address.
    Address,
    Tab(TabId),
    /// The strip, before the tab at that place or behind the last one.
    Strip(usize),
}

/// What the person did in the window.
pub enum PersonAct {
    /// The window has the keys from now on.
    Comes,
    /// They ask to close it.
    Closes,
    /// They leave the machine: see `Input::Away`.
    Away,
    /// An act on a part of the toolbar, by the pointer.
    On(Act),
    /// What the pointer does in a line that the person writes in.
    Points(Field, Points),
    /// A key pressed or let go.
    Key(Key),
    /// This comes out of another program and is over the window with the pointer, or nothing any more.
    Carries(Option<Box<Carried>>),
    /// What is dragged is over this now, or over nothing of the browser's own any more.
    Onto(Option<Onto>),
    /// What a page has dragged is over another program: see `Input::Outside`.
    Outside(Option<u32>),
    /// They let go of it.
    Falls,
    /// The pointer or the wheel over this page, which the panel's is too.
    Page(Root, visit::Pointer),
    /// The person took a tab to another place among the others.
    MovesTab(TabId, usize),
    /// Lets a tab go beside the strip, there on the screen.
    TakesTab(TabId, (f64, f64)),
    /// The person gave the panel this width, in logical pixels.
    PanelWidth(u32),
    /// The window is so large now, and on this screen.
    Display(Display),
    /// The page's area and the panel's have these sizes now, in the window's pixels.
    Areas([[u32; 2]; 2]),
    /// The window is done with so many of the changes of `Link::full_screen`, and those of `Areas` are the areas by that.
    Follows(u32),
    /// The browser's own faces lack these texts, which a renderer draws.
    Texts(Asked),
    /// The window is painted for the first time, so that it is as large as the system has it.
    Painted,
    /// The window shows this of the page.
    Sees(Sees),
    /// The window wants to know, by this number, when the document is drawn as it is now.
    Draws(Root, u32),
    Picker(Picked),
    /// What the clipboard has came, for a paste of theirs into this of a page, or into the field of the window's own that has the keys.
    Pastes(Option<Hearer>, Contents),
    /// The same for a read of this document, which the person allows.
    Clipboard(Root, Contents),
    /// What `Shell::permits` says.
    Permits([String; 3]),
    /// The menu of this number is closed, by this choice or none.
    Menu(u32, Option<context_menu::Does>),
}

/// The zone's end of the window.
pub struct Link {
    /// Shows a state of it.
    pub show: Box<dyn Fn(Arc<Shown>) + Send>,
    /// Takes a picture of a page, or shows one of the panel, or none, or of the texts that the browser's faces lack.
    pub show_page: Box<dyn Fn(Picture) + Send>,
    pub show_panel: Box<dyn Fn(Option<Picture>) + Send>,
    pub show_texts: Box<dyn Fn(Writer, Option<Picture>) + Send>,
    /// Shows the picker of a field over the page, or none.
    pub pick: Box<dyn Fn(Option<Offer>) + Send>,
    /// Opens the browser's own menu over a page.
    pub open_menu: Box<dyn Fn(context_menu::Offer) + Send>,
    /// This document, of a tab or of a frame in one, is there no more.
    pub lets_go: Box<dyn Fn(Root) + Send>,
    /// Another window shows this page from now on.
    pub hands: Box<dyn Fn(Root, Takes) + Send>,
    /// Has this one show such a page.
    pub takes: Takes,
    /// The document has what `PersonAct::Draws` asked by the first number in its frame of the second.
    pub is_drawn: Box<dyn Fn(Root, u32, u32) + Send>,
    /// Says why nothing else is shown yet.
    pub say: Says,
    /// Has the pointer look so over the page or the panel.
    pub point: Box<dyn Fn(Area, Cursor) + Send>,
    /// A page has this dragged, or nothing any more.
    pub drags: Box<dyn Fn(Option<Dragged>) + Send>,
    /// What would become of what `PersonAct::Carries` said, were it let go: see `Shell::drag_does`.
    pub drag_does: Box<dyn Fn(u32) + Send>,
    /// Brings the window to the person's front.
    pub raise: Box<dyn Fn() + Send>,
    /// Gives it the whole screen, or as much as it had before.
    pub full_screen: Box<dyn Fn(bool) + Send>,
    /// Has it stand there and be so large.
    pub stands: Box<dyn Fn(Bounds) + Send>,
    /// Gives it a title for the system's list of windows.
    pub names: Box<dyn Fn(&str) + Send>,
    /// Closes it, or lets it go where the zone's thread is held.
    pub quit: Arc<QuitWatch>,
    pub acts: Receiver<PersonAct>,
    /// For what of an act comes later.
    pub later: Sender<PersonAct>,
    /// Takes the waker of the zone's thread, once there is one.
    pub waker: Sender<Waker>,
}

/// Hands a window what another had of a page.
pub type Takes = Arc<dyn Fn(Root, Box<TabView>) + Send + Sync>;
/// Gives a window words to stand in place of a page.
pub type Says = Box<dyn Fn(&'static str) + Send + Sync>;

/// What the zone hands the window's thread.
enum Told {
    Shows(Arc<Shown>),
    Page(Picture),
    Panel(Option<Picture>),
    Texts(Writer, Option<Picture>),
    Picks(Option<Offer>),
    Menu(context_menu::Offer),
    Drags(Option<Option<Seen>>),
    DragDoes(u32),
    Gone(Root),
    /// The page of this document is shown by another window from now on, which takes what is here of it.
    Hands(Root, Takes),
    Takes(Root, Box<TabView>),
    Drawn(Root, u32, u32),
    Says(&'static str),
    /// The pointer looks so over the page or the panel.
    Cursor(Area, Cursor),
    Confirm(Option<Confirmation>),
}

pub struct Ui {
    told: Receiver<Told>,
    acts: Sender<PersonAct>,
    answers: Sender<Answer>,
    wakers: Receiver<Waker>,
    zone: Option<Waker>,
    quit: Arc<QuitWatch>,
    shown: Option<(Arc<Shown>, Screen)>,
    /// Whether the solver panel stands beside the page before a state was shown, and whether the window was painted.
    opens_panel: bool,
    is_painted: bool,
    /// The pages of all tabs, by the document of each, and which of them stands before the person.
    pages: BTreeMap<Root, TabView>,
    front: Option<Root>,
    panel: PageView,
    texts: OwnTexts,
    /// Where the page and the panel are.
    places: [Place; 2],
    said: &'static str,
    parts: Parts,
    above: Above,
    /// The window's size in its pixels.
    width: u32,
    height: u32,
    scale: f64,
    /// Where the pointer is, in window pixels.
    pointer: (f64, f64),
    /// The width in logical pixels that the person gave the panel.
    panel_width: Option<f64>,
    /// How far from the panel's edge the pointer took hold of it, while the person drags it.
    dragged: Option<f64>,
    /// The tab that the person holds, while the pointer that pressed it is down.
    held: Option<TabId>,
    /// The line of the browser's own that it was pressed in, and the char of its text that it was at last.
    writes: Option<(Field, usize)>,
    /// What the pointer looks like over the page, and over the panel.
    cursors: [Cursor; 2],
    /// The pointer as the page and what is around it hear of it.
    hand: Pointer,
    /// The same of the picker, while there is one.
    picker_hand: Pointer,
    /// Where the window's inside begins on the screen, in logical pixels.
    origin: (f64, f64),
    confirming: Option<Confirming>,
    menu: Option<context_menu::Open>,
    /// What is dragged: its picture, once the window was painted since that was said.
    drags: Option<Result<DragPicture, Seen>>,
    /// Something is dragged, of a page, or of another program with this effect.
    has_drag: bool,
    carries: bool,
    drag_does: u32,
    onto: Option<Onto>,
    frame: Frame,
    /// The pointer on the window's own frame.
    hold: Hold,
    /// The button of it that the system says the pointer is on, and whether that is held down.
    pointed: Option<(window_frame::Part, bool)>,
    /// The person writes in another window.
    is_behind: bool,
    /// The system is dark.
    is_dark: bool,
    window: apiclient_window::Waker,
    /// Something of the window is another than the pictures in it.
    is_other: bool,
    /// The last number of `PersonAct::Draws`, and what it was asked of while somebody waits for that: each document with the frame that has it.
    asks: u32,
    asked: BTreeMap<Root, Option<u32>>,
    /// How many changes to or from the whole screen the window is done with, and of how many of them the zone knows.
    followed: u32,
    follows: u32,
}

/// The pointer over what says nothing of it.
const PLAIN: Cursor = Cursor::Named(CursorIcon::Default);

/// Both ends of a window whose event loop `window` wakes, with the panel as wide as the person made it last.
pub fn ends(
    window: apiclient_window::Waker,
    rests: Arc<Rests>,
    (panel_width, is_panel_open, is_popup): (Option<u32>, bool, bool),
) -> (Ui, Link, ConfirmLink) {
    let (tell, told) = std::sync::mpsc::channel();
    let (do_act, acts) = std::sync::mpsc::channel();
    let (answer, answers) = std::sync::mpsc::channel();
    let (give, wakers) = std::sync::mpsc::channel();
    let closer = window.clone();
    let quit = QuitWatch::new(rests, move || {
        closer.close();
    });
    let later = do_act.clone();
    let ui = Ui {
        quit: quit.clone(),
        told,
        acts: do_act,
        answers: answer,
        wakers,
        zone: None,
        shown: None,
        opens_panel: is_panel_open,
        is_painted: false,
        pages: BTreeMap::new(),
        front: None,
        panel: PageView::default(),
        texts: OwnTexts::default(),
        places: [Place::default(); 2],
        said: "",
        parts: Parts::default(),
        above: match is_popup {
            true => Above::Address,
            false => Above::Tabs,
        },
        width: 0,
        height: 0,
        scale: 1.0,
        pointer: (0.0, 0.0),
        panel_width: panel_width.map(f64::from),
        dragged: None,
        held: None,
        writes: None,
        cursors: [PLAIN, PLAIN],
        hand: Pointer::default(),
        picker_hand: Pointer::default(),
        origin: (0.0, 0.0),
        confirming: None,
        menu: None,
        drags: None,
        has_drag: false,
        carries: false,
        drag_does: 0,
        onto: None,
        frame: Frame::default(),
        hold: Hold::default(),
        pointed: None,
        is_behind: false,
        is_dark: false,
        window: window.clone(),
        is_other: true,
        asks: 0,
        asked: BTreeMap::new(),
        followed: 0,
        follows: 0,
    };
    // A window whose loop has ended is told nothing.
    let teller = || {
        let (tell, window) = (tell.clone(), window.clone());
        move |told| {
            if tell.send(told).is_ok() {
                window.wake();
            }
        }
    };
    let (shows, says, confirms) = (teller(), teller(), teller());
    let (pictures, panels, texts, cursors) = (teller(), teller(), teller(), teller());
    let (goes, picks) = (teller(), teller());
    let (hands, takes) = (teller(), teller());
    let (raises, fills) = (window.clone(), window.clone());
    let (stands, names, goes_out) = (window.clone(), window.clone(), window.clone());
    let (menus, drawn, drags, does) = (teller(), teller(), teller(), teller());
    let link = Link {
        show: Box::new(move |shown| shows(Told::Shows(shown))),
        show_page: Box::new(move |picture| pictures(Told::Page(picture))),
        show_panel: Box::new(move |picture| panels(Told::Panel(picture))),
        show_texts: Box::new(move |whose, picture| texts(Told::Texts(whose, picture))),
        pick: Box::new(move |offer| picks(Told::Picks(offer))),
        open_menu: Box::new(move |offer| menus(Told::Menu(offer))),
        lets_go: Box::new(move |root| goes(Told::Gone(root))),
        hands: Box::new(move |root, to| hands(Told::Hands(root, to))),
        takes: Arc::new(move |root, of| takes(Told::Takes(root, of))),
        is_drawn: Box::new(move |root, number, frame| drawn(Told::Drawn(root, number, frame))),
        say: Box::new(move |text| says(Told::Says(text))),
        point: Box::new(move |over, cursor| cursors(Told::Cursor(over, cursor))),
        drags: Box::new(move |of| {
            let (carried, seen) = of.map(|of: Dragged| (of.carried, of.seen)).unzip();
            goes_out.drags(carried);
            drags(Told::Drags(seen));
        }),
        drag_does: Box::new(move |of| does(Told::DragDoes(of))),
        raise: Box::new(move || {
            raises.raise();
        }),
        stands: Box::new(move |to: Bounds| {
            stands.stands(apiclient_window::Rect {
                x: to.left.into(),
                y: to.top.into(),
                width: to.width.into(),
                height: to.height.into(),
            });
        }),
        names: Box::new(move |title| {
            names.names(title);
        }),
        full_screen: Box::new(move |is_full| {
            fills.fills_screen(is_full);
        }),
        quit: quit.clone(),
        acts,
        later,
        waker: give,
    };
    let confirm = ConfirmLink {
        confirm: Box::new(move |asked| confirms(Told::Confirm(asked))),
        answers,
    };
    (ui, link, confirm)
}

impl Ui {
    fn wake_zone(&mut self) {
        if let Ok(waker) = self.wakers.try_recv() {
            self.zone = Some(waker);
        }
        if let Some(zone) = &self.zone {
            zone.wake();
        }
    }

    /// Hands the zone an act; one that has ended takes none.
    fn act(&mut self, act: PersonAct) {
        if self.acts.send(act).is_ok() {
            self.wake_zone();
        }
    }

    fn answer(&mut self, answer: Answer) {
        self.confirming = None;
        if self.answers.send(answer).is_ok() {
            self.wake_zone();
        }
    }

    /// Input while a confirmation is shown, which takes all of it.
    fn confirm(&mut self, input: Input) {
        let at = self.pointer;
        let Some(asked) = &mut self.confirming else {
            unreachable!("asked while a confirmation is shown");
        };
        let answer = match input {
            Input::PointerButton {
                button: Button::Primary,
                pressed,
                ..
            } => match pressed {
                true => {
                    asked.press(at);
                    None
                }
                false => asked.release(at, Instant::now()),
            },
            Input::Key(key) if key.pressed && key.key == "Escape" => Some(asked.escape()),
            _ => None,
        };
        if let Some(answer) = answer {
            self.answer(answer);
        }
    }

    /// The window is this large now.
    fn sized(&mut self, display: &Display) {
        self.scale = display.scale_factor;
        self.origin = (display.inner.x, display.inner.y);
        (self.frame, self.is_dark) = (display.frame, display.is_dark);
        self.act(PersonAct::Display(*display));
        let px = |of: f64| (of * self.scale).round() as u32;
        self.lay_out(px(display.inner.width), px(display.inner.height));
        if let Some(asked) = &mut self.confirming {
            asked.moved(Instant::now());
        }
    }

    fn lay_out(&mut self, width: u32, height: u32) {
        let shown = self.shown.as_ref();
        self.above = shown.map_or(self.above, |(shown, _)| shown.above());
        let mut parts = Parts::of([width, height], self.scale, self.panel_width, self.above);
        parts.frame = self.frame;
        (parts.pointed, parts.is_behind) = (self.pointed, self.is_behind);
        parts.is_dark = self.is_dark;
        (self.width, self.height) = (width, height);
        if parts != self.parts {
            self.parts = parts;
            self.lays_again();
        }
        self.place_pages();
    }

    /// Lays out what the window draws itself, and says which texts of that a renderer is to draw.
    fn lays(&mut self, shown: Arc<Shown>) {
        self.texts.is_laid();
        let screen = Screen::of(&shown, self.parts, self.pointer, &mut self.texts);
        self.shown = Some((shown, screen));
        for asked in self.texts.asks() {
            self.act(PersonAct::Texts(asked));
        }
    }

    fn lays_again(&mut self) {
        if let Some((shown, _)) = &self.shown {
            self.lays(shown.clone());
        }
    }

    /// Gives the page and the panel the areas that the toolbar leaves.
    fn place_pages(&mut self) {
        let is_open = self.is_panel_open();
        let parts = self.parts;
        let places = [parts.page(is_open), parts.panel()];
        if places != self.places {
            self.places = places;
            self.closes_menu(None);
            self.leaves_picker();
            self.panel.place(places[1]);
            let sizes = places.map(|place| [place.width, place.height]);
            self.act(PersonAct::Areas(sizes));
        }
        let asked = self.shown.as_ref().map_or(0, |(shown, _)| shown.asked);
        let follows = self.followed.min(asked);
        if follows != self.follows {
            self.follows = follows;
            self.act(PersonAct::Follows(follows));
        }
        if let Some(page) = self.page() {
            page.place(places[0]);
        }
        self.sees();
    }

    /// The page before the person.
    fn page(&mut self) -> Option<&mut TabView> {
        self.pages.get_mut(&self.front?)
    }

    fn has_dialog(&self) -> bool {
        let shown = self.shown.as_ref();
        shown.is_some_and(|(_, screen)| screen.has_dialog())
    }

    fn is_over_page(&self, at: (f64, f64)) -> bool {
        let shown = self.shown.as_ref();
        shown.is_some_and(|(_, screen)| screen.is_over_page(at))
    }

    fn is_panel_open(&self) -> bool {
        let shown = self.shown.as_ref();
        shown.map_or(self.opens_panel, |(shown, _)| shown.is_panel_open)
    }

    /// Tells the zone what of them is seen, where that is another part or another picture.
    fn sees(&mut self) {
        // Nothing is seen of the others, whose renderers draw nothing further.
        let mut seen = self.page().map_or(Vec::new(), TabView::sees);
        seen.extend(self.panel.sees());
        for sees in seen {
            self.act(PersonAct::Sees(sees));
        }
    }

    /// The document at this place of the window.
    ///
    /// A press on a page that has no picture yet is lost, as in Chrome 159, which keeps none for a page whose style sheet it waits for. A key
    /// reaches that page all the same.
    fn over(&self, at: (f64, f64)) -> Area {
        let page = self.front.and_then(|of| self.pages.get(&of));
        let loose = page.and_then(|of| of.picker.as_ref());
        if loose.is_some_and(|of| of.offer.is_loose && of.holds(at)) {
            return Area::Picker;
        }
        // One that asks something hears nothing before it is answered.
        let is_covered = self.has_dialog() || self.is_over_page(at);
        if self.shows_page() && !is_covered && page.is_some_and(|of| of.page.holds(at)) {
            return Area::Page;
        }
        let is_shown = self.is_panel_open() && !self.panel.is_empty();
        match is_shown && self.panel.holds(at) {
            true => Area::Panel,
            false => Area::Browser,
        }
    }

    fn view(&mut self, of: Area) -> Option<&mut PageView> {
        match of {
            Area::Page => self.page().map(|of| &mut of.page),
            Area::Panel => Some(&mut self.panel),
            Area::Picker => self.picker().map(Open::view),
            Area::Browser => None,
        }
    }

    /// Whether the page's area shows the page and no words.
    fn shows_page(&self) -> bool {
        let shown = self.shown.as_ref();
        let page = self.front.and_then(|of| self.pages.get(&of));
        shown.is_some_and(|(shown, _)| shown.page == Page::Runs)
            && page.is_some_and(|of| !of.page.is_empty())
    }
}

impl Ui {
    /// An input. Whether the window is to be painted again for it.
    fn hears(&mut self, input: Input) -> bool {
        if input == Input::Came {
            self.act(PersonAct::Comes);
            return false;
        }
        if input == Input::Away {
            self.act(PersonAct::Away);
            return false;
        }
        if let Input::Carries(of) = input {
            self.closes_menu(None);
            self.leaves_picker();
            // A question of the browser's own is before the page.
            let is_free = self.confirming.is_none();
            let of = of.filter(|_| is_free);
            (self.drag_does, self.carries) = (0, of.is_some());
            self.act(PersonAct::Carries(of));
            self.goes_onto();
            return true;
        }
        if let Input::Outside(of) = input {
            self.act(PersonAct::Outside(of));
            return false;
        }
        if input == Input::Falls {
            self.act(PersonAct::Falls);
            self.carries = false;
            self.goes_onto();
            return false;
        }
        if let Input::PointerMoved { x, y, .. } = input {
            self.pointer = (x, y);
            self.goes_onto();
            let screen = self.shown.as_ref().map(|(_, screen)| screen);
            if screen.is_some_and(|screen| screen.is_in_the_way(self.pointer)) {
                self.lays_again();
                self.is_other = true;
            }
            if let Some(held) = self.dragged {
                self.drag(held);
                return true;
            }
            if let Some(held) = self.held {
                self.drag_tab(held);
                return false;
            }
        }
        if self.menu.is_some() {
            self.is_other |= self.in_menu(&input);
            return self.is_other;
        }
        if self.confirming.is_none() && self.has_picker() && self.picks(&input) {
            return self.is_other;
        }
        if self.is_loose() && self.over(self.pointer) != Area::Picker {
            // They are gone as the person does something else, which is the page's all the same.
            if let Input::PointerButton { pressed: true, .. } | Input::Wheel { .. } | Input::Left =
                input
            {
                self.leaves_picker();
            }
        }
        if self.in_frame(&input) {
            return false;
        }
        if self.confirming.is_none() && self.edge().is_none() && self.dragged.is_none() {
            self.point(&input);
        }
        if let Input::PointerMoved { .. } = input {
            return self.drags.is_some();
        }
        if self.confirming.is_some() {
            self.confirm(input);
            return true;
        }
        match input {
            Input::PointerButton {
                button: Button::Primary,
                pressed: false,
                ..
            } => {
                if let Some(tab) = self.held.take().filter(|_| self.is_off_strip()) {
                    let [x, y] = [self.pointer.0, self.pointer.1].map(|at| at / self.scale);
                    let at = (self.origin.0 + x, self.origin.1 + y);
                    self.act(PersonAct::TakesTab(tab, at));
                }
                if let (Some(_), Some(width)) = (self.dragged.take(), self.panel_width) {
                    self.act(PersonAct::PanelWidth(width.round() as u32));
                }
            }
            Input::PointerButton {
                button: Button::Primary,
                pressed: true,
                ..
            } if self.edge().is_some() => self.dragged = self.edge(),
            Input::PointerButton {
                button: Button::Primary,
                pressed: true,
                ..
            } => {
                let shown = self.shown.as_ref().filter(|_| self.writes.is_none());
                let beside = || shown.filter(|_| self.has_dialog()).map(|_| Act::Beside);
                let act = shown.and_then(|(_, screen)| screen.at(self.pointer));
                if let Some(act) = act.or_else(beside) {
                    if let Act::Tab(tab) = act {
                        self.takes(tab);
                    }
                    self.act(PersonAct::On(act));
                }
            }
            Input::PointerButton {
                button: Button::Auxiliary,
                pressed: true,
                ..
            } => {
                let shown = self.shown.as_ref();
                let on = shown.and_then(|(_, screen)| screen.at(self.pointer));
                if let Some(Act::Tab(tab) | Act::CloseTab(tab)) = on {
                    self.act(PersonAct::On(Act::CloseTab(tab)));
                }
            }
            Input::Wheel { delta, modifiers } => {
                let over = self.over(self.pointer);
                let (at, scale) = (self.pointer, self.scale);
                // With Ctrl it moves nothing, and each side counts it.
                let by = if modifiers.control { 0.0 } else { scale };
                let pixels = (delta.0 * by, delta.1 * by);
                let moved = match over {
                    Area::Page => self.page().is_some_and(|of| of.turn(at, pixels)),
                    Area::Panel => self.panel.turn(at, pixels),
                    Area::Picker => self.picker().is_some_and(|of| of.view().turn(at, pixels)),
                    Area::Browser => false,
                };
                if self.has_dialog() && delta.1 != 0.0 {
                    let rows = (delta.1 / 40.0).abs().ceil().copysign(delta.1);
                    self.act(PersonAct::On(Act::DialogTurn(rows as i32)));
                }
                let act = self.hand.wheel(at, delta, modifiers, scale);
                self.tell(over, &act);
                self.sees();
                return moved;
            }
            Input::Key(key) => self.act(PersonAct::Key(key)),
            _ => {}
        }
        // What an act changes comes from the zone.
        false
    }

    /// The pointer took hold of a tab. One that is alone takes the window along, where the system does not say where windows are.
    fn takes(&mut self, tab: TabId) {
        let shown = self.shown.as_ref();
        let is_alone = shown.is_some_and(|(shown, _)| shown.tabs.len() == 1);
        if is_alone && self.frame != Frame::System {
            let at = self.logical();
            self.hold = Hold::default();
            self.hold
                .presses(at, window_frame::Part::Grip, Instant::now());
        } else {
            self.held = Some(tab);
        }
    }

    fn logical(&self) -> (f64, f64) {
        (self.pointer.0 / self.scale, self.pointer.1 / self.scale)
    }

    /// An input on the frame that the window draws itself, or of a button that went down there. Whether nobody else hears of it. A question of the
    /// browser's keeps nobody from it, as from the frame of a system.
    fn in_frame(&mut self, input: &Input) -> bool {
        let at = self.logical();
        let shown = self.shown.as_ref();
        let part = shown.and_then(|(_, screen)| screen.frame_at(self.pointer));
        let came = match (input, part) {
            (Input::PointerMoved { .. }, _) if self.hold.is_down() => self.hold.moves(at),
            (
                Input::PointerButton {
                    button, pressed, ..
                },
                _,
            ) => match (button, *pressed, part) {
                (Button::Primary, true, Some(part)) => self.hold.presses(at, part, Instant::now()),
                (Button::Primary, false, _) if self.hold.is_down() => self.hold.releases(part),
                (Button::Secondary, true, Some(window_frame::Part::Grip)) => {
                    window_frame::Came::Does(Frames::Menu(self.pointer.0, self.pointer.1))
                }
                _ => return false,
            },
            _ => return false,
        };
        match came {
            window_frame::Came::Nothing => {}
            window_frame::Came::Does(does) => {
                if does == Frames::Moves {
                    // The system has the pointer from now on.
                    self.hand.dropped();
                }
                self.window.frames(does);
            }
            window_frame::Came::Closes => self.closed(),
        }
        true
    }

    /// The panel's edge follows the pointer that holds it.
    fn drag(&mut self, held: f64) {
        let right = f64::from(self.width) - (self.pointer.0 - held);
        let window = f64::from(self.width) / self.scale;
        self.panel_width = Some(panel_width(window, Some(right / self.scale)));
        self.lay_out(self.width, self.height);
    }

    /// Whether the pointer is so far from the tab strip that a tab it holds comes off (tab_drag_controller.cc, `GetDetachY`).
    fn is_off_strip(&self) -> bool {
        const MAGNETISM: f64 = 15.0;
        let [x, y] = [self.pointer.0, self.pointer.1].map(|at| at / self.scale);
        let width = f64::from(self.width) / self.scale;
        let is_on = |at: f64, most: f64| (-MAGNETISM..most + MAGNETISM).contains(&at);
        !(is_on(x, width) && is_on(y, f64::from(toolbar::STRIP_HEIGHT)))
    }

    /// The tab that the pointer holds goes where that is, on the strip.
    fn drag_tab(&mut self, held: TabId) {
        if self.is_off_strip() {
            return;
        }
        let Some((shown, _)) = &self.shown else {
            return;
        };
        let tabs = &shown.tabs;
        let is = tabs.iter().position(|of| of.id == held);
        let to = self.parts.tab_at(self.pointer.0, tabs.len());
        if is.is_some_and(|is| is != to) {
            self.act(PersonAct::MovesTab(held, to));
        }
    }

    /// Says where on the browser's own something is that is dragged.
    fn goes_onto(&mut self) {
        let is_on = (self.has_drag || self.carries) && self.confirming.is_none();
        let onto = self.onto_what().filter(|_| is_on);
        if onto != self.onto {
            self.onto = onto;
            self.act(PersonAct::Onto(onto));
        }
    }

    fn onto_what(&self) -> Option<Onto> {
        let (shown, screen) = self.shown.as_ref()?;
        if self.over(self.pointer) != Area::Browser {
            return None;
        }
        if screen.field_at(self.pointer) == Some(Field::Address) {
            return Some(Onto::Address);
        }
        let height = f64::from(toolbar::STRIP_HEIGHT) * self.scale;
        let is_on = self.above == Above::Tabs && (0.0..height).contains(&self.pointer.1);
        let tabs = &shown.tabs;
        let (at, is_tab) = self.parts.drop_at(self.pointer.0, tabs.len());
        is_on.then(|| match is_tab {
            true => Onto::Tab(tabs[at].id),
            false => Onto::Strip(at),
        })
    }

    fn is_over_line(&self) -> bool {
        let shown = self.shown.as_ref();
        self.writes.is_some() || shown.is_some_and(|(_, of)| of.field_at(self.pointer).is_some())
    }

    fn edge(&self) -> Option<f64> {
        let is_open = self.shown.as_ref()?.0.is_panel_open;
        self.parts.edge_at(self.pointer).filter(|_| is_open)
    }
}

impl Ui {
    /// Tells the page or the panel of the pointer where that is over it, or began there and is still down.
    fn point(&mut self, input: &Input) {
        let mut hand = std::mem::take(&mut self.hand);
        let scale = self.scale;
        let area = |at| Some(self.over(at));
        let acts = match *input {
            Input::PointerMoved { x, y, modifiers } => hand.moved((x, y), modifiers, scale, area),
            Input::PointerLeft { modifiers } => hand.left(modifiers, scale),
            Input::PointerButton {
                button,
                pressed,
                modifiers,
            } => hand.button(button, pressed, modifiers, scale, Instant::now(), area),
            _ => Vec::new(),
        };
        self.hand = hand;
        for (area, act) in acts {
            self.tell(area, &act);
        }
    }

    /// What the pointer does where the browser draws: a press in a line that the person writes in has it until its release.
    fn writes(&mut self, act: &PointerInput) {
        let Some((_, screen)) = &self.shown else {
            return;
        };
        let place = |field| screen.char_at(field, act.client.0);
        let told = match (act.kind, act.button, self.writes) {
            (PointerKind::Press, 0, _) => {
                let field = screen.field_at(act.client);
                field.and_then(|field| {
                    let at = place(field)?;
                    self.writes = Some((field, at));
                    let (clicks, is_shift) = (act.clicks, act.modifiers.shift);
                    let press = Points::Press {
                        at,
                        clicks,
                        is_shift,
                    };
                    Some((field, press))
                })
            }
            (PointerKind::Move, _, Some((field, was))) => {
                let at = place(field).filter(|at| *at != was);
                self.writes = Some((field, at.unwrap_or(was)));
                at.map(|at| (field, Points::Drag { at }))
            }
            (PointerKind::Release, 0, Some((field, _))) => {
                self.writes = None;
                Some((field, Points::Release))
            }
            _ => None,
        };
        if let Some((field, points)) = told {
            self.act(PersonAct::Points(field, points));
        }
    }

    /// Tells the page of an area what the pointer did in it.
    fn tell(&mut self, area: Area, act: &PointerInput) {
        if area == Area::Browser {
            return self.writes(act);
        }
        let (scale, origin) = (self.scale, self.origin);
        let view = self.view(area);
        let found = view.and_then(|view| Some((view.corner(), view.root()?)));
        // A page that no picture came of yet stands there all the same.
        let place = &self.places[0];
        let corner = (f64::from(place.left), f64::from(place.top));
        let front = self.front.filter(|_| area == Area::Page);
        let Some((corner, root)) = found.or_else(|| Some((corner, front?))) else {
            return;
        };
        let act = act.person(corner, scale, origin);
        let number = self.picker().map(|picker| picker.offer.number);
        self.act(match number.filter(|_| area == Area::Picker) {
            Some(number) => PersonAct::Picker(Picked::Pointer(root.0, number, act)),
            None => PersonAct::Page(root, act),
        });
    }
}

/// The browser's own menu, which has the pointer and the keys as long as it is open.
impl Ui {
    fn opens_menu(&mut self, offer: context_menu::Offer) {
        let number = offer.number;
        let is_free = self.confirming.is_none() && self.shows_page() && !self.has_dialog();
        let is_seen = is_free && self.front == Some(offer.top);
        self.closes_menu(None);
        let (at, scale) = ((self.pointer, [self.width, self.height]), self.scale);
        let page = self.front.and_then(|of| self.pages.get(&of));
        let menu = page.filter(|_| is_seen);
        self.menu = menu.and_then(|page| context_menu::Open::new(offer, page, at, scale));
        self.is_other = true;
        match self.menu {
            // The release of the button that asked is the menu's.
            Some(_) => self.hand.dropped(),
            None => self.act(PersonAct::Menu(number, None)),
        }
    }

    fn closes_menu(&mut self, does: Option<context_menu::Does>) {
        if let Some(menu) = self.menu.take() {
            self.is_other = true;
            self.act(PersonAct::Menu(menu.number, does));
        }
    }

    /// An input while it is open, of which nobody else hears. Whether something looks other than before.
    fn in_menu(&mut self, input: &Input) -> bool {
        let (at, scale) = (self.pointer, self.scale);
        let Some(menu) = &mut self.menu else {
            unreachable!("asked while it is open");
        };
        let came = match input {
            Input::PointerMoved { x, y, .. } => return menu.moves((*x, *y)),
            Input::PointerLeft { .. } => return menu.moves((-1.0, -1.0)),
            Input::PointerButton { pressed, .. } => menu.button(at, *pressed),
            Input::Key(key) if key.pressed => menu.key(&key.key),
            Input::Left => Came::Closes(None),
            _ => return false,
        };
        let Came::Closes(does) = came else {
            return true;
        };
        self.closes_menu(does);
        // As the press that closes a picker, this one does nothing else to the page, which hears of its release: Chrome 159 on Linux.
        if let Input::PointerButton {
            button,
            pressed: true,
            modifiers,
        } = *input
            && self.over(at) == Area::Page
        {
            let (now, hand) = (Instant::now(), &mut self.hand);
            let acts = hand.after_picker(at, button, modifiers, scale, now, Area::Page);
            for (area, act) in acts {
                self.tell(area, &act);
            }
        } else {
            self.page_has_pointer();
        }
        true
    }
}

/// The picker of a field, which has the pointer as long as it is open.
impl Ui {
    fn picker(&mut self) -> Option<&mut Open> {
        self.page()?.picker.as_mut()
    }

    /// Whether there is one that has the pointer wherever that is.
    fn has_picker(&self) -> bool {
        self.offered().is_some_and(|offer| !offer.is_loose)
    }

    /// Whether there is one that has it only where it is.
    fn is_loose(&self) -> bool {
        self.offered().is_some_and(|offer| offer.is_loose)
    }

    fn offered(&self) -> Option<&Offer> {
        let page = self.front.and_then(|of| self.pages.get(&of));
        page.and_then(|of| Some(&of.picker.as_ref()?.offer))
    }

    /// An input while there is one. Whether nobody else hears of it: as in Chrome 159 on Linux the press that closes the picker does nothing
    /// else to the page, and neither does a turn of the wheel.
    fn picks(&mut self, input: &Input) -> bool {
        let (at, scale) = (self.pointer, self.scale);
        let is_over = self.picker().is_some_and(|of| of.holds(at));
        let mut hand = std::mem::take(&mut self.picker_hand);
        let area = |_| is_over.then_some(Area::Picker);
        let acts = match *input {
            Input::Key(_)
            | Input::Came
            | Input::Carries(_)
            | Input::Outside(_)
            | Input::Falls
            | Input::Away => None,
            Input::Left => {
                self.leaves_picker();
                self.page_has_pointer();
                None
            }
            Input::PointerMoved { x, y, modifiers } => {
                Some(hand.moved((x, y), modifiers, scale, area))
            }
            Input::PointerLeft { modifiers } => Some(hand.left(modifiers, scale)),
            Input::PointerButton {
                button,
                pressed: true,
                modifiers,
            } if !is_over => {
                self.leaves_picker();
                let over = self.over(at);
                match over {
                    Area::Page => {
                        let now = Instant::now();
                        let hand = &mut self.hand;
                        let acts = hand.after_picker(at, button, modifiers, scale, now, over);
                        for (area, act) in acts {
                            self.tell(area, &act);
                        }
                        Some(Vec::new())
                    }
                    _ => None,
                }
            }
            Input::PointerButton {
                button,
                pressed,
                modifiers,
            } => {
                let now = Instant::now();
                Some(hand.button(button, pressed, modifiers, scale, now, area))
            }
            Input::Wheel { delta, modifiers } => {
                if !is_over {
                    self.leaves_picker();
                    self.page_has_pointer();
                    return true;
                }
                if let Some(picker) = self.picker() {
                    let by = if modifiers.control { 0.0 } else { scale };
                    let pixels = (delta.0 * by, delta.1 * by);
                    let is_moved = picker.view().turn(at, pixels);
                    self.is_other |= is_moved;
                }
                Some(vec![(
                    Area::Picker,
                    hand.wheel(at, delta, modifiers, scale),
                )])
            }
        };
        if self.has_picker() {
            self.picker_hand = hand;
        }
        let is_taken = acts.is_some();
        for (area, act) in acts.into_iter().flatten() {
            self.tell(area, &act);
        }
        self.sees();
        is_taken
    }

    /// The page has the pointer again, which moved over it meanwhile.
    fn page_has_pointer(&mut self) {
        let mut hand = std::mem::take(&mut self.hand);
        let area = |at| Some(self.over(at));
        let acts = hand.moved(self.pointer, Modifiers::default(), self.scale, area);
        self.hand = hand;
        for (area, act) in acts {
            self.tell(area, &act);
        }
    }

    /// The person is done with it: they pressed something else, or the window is another.
    fn leaves_picker(&mut self) {
        if let Some(picker) = self.page().and_then(|page| page.picker.take()) {
            self.is_other = true;
            let left = Picked::Left(picker.offer.of.0, picker.offer.number);
            self.act(PersonAct::Picker(left));
        }
    }

    /// A page asks for one, or says that it is closed.
    fn is_picked(&mut self, offer: Option<Offer>) {
        self.is_other = true;
        let of = offer.as_ref().map(|offer| (offer.of.0, offer.number));
        let front = self.front;
        let had_pointer = self.has_picker() || self.over(self.pointer) == Area::Picker;
        // One that is asked for meanwhile a confirmation is shown would be over that.
        let offer = offer
            .filter(|_| self.confirming.is_none() && self.shows_page())
            .filter(|offer| front == Some(offer.top));
        let size = self.page().and_then(|page| page.pick(offer));
        if let Some((page, number)) = of {
            let act = match size {
                Some(size) => {
                    if self.has_picker() {
                        self.picker_hand = self.hand.handed();
                    }
                    Picked::Shown(page, number, size)
                }
                None => Picked::Left(page, number),
            };
            self.act(PersonAct::Picker(act));
        } else if had_pointer {
            self.page_has_pointer();
        }
    }
}

impl Shell for Ui {
    fn input(&mut self, input: Input) -> bool {
        let is_turn = matches!(input, Input::Wheel { .. });
        let is_behind = match input {
            Input::Came => false,
            Input::Left => true,
            _ => self.is_behind,
        };
        let is_other = is_behind != self.is_behind;
        self.is_behind = is_behind;
        if is_other {
            self.lay_out(self.width, self.height);
        }
        let repaint = self.hears(input) || is_other;
        self.is_other |= repaint && !is_turn;
        repaint
    }

    /// With a menu or an open select all of the window is the shell's, so a press on the strip closes that.
    fn frame_laid(&self) -> FrameLaid {
        let shown = self.shown.as_ref();
        let shown = shown.filter(|_| self.menu.is_none() && !self.is_loose());
        shown.map_or_else(FrameLaid::new, |(_, screen)| screen.frame_laid())
    }

    fn frame_pointed(&mut self, at: Option<(window_frame::Part, bool)>) {
        if self.pointed != at {
            self.pointed = at;
            self.lay_out(self.width, self.height);
            self.is_other = true;
        }
    }

    fn woken(&mut self) -> bool {
        let mut repaint = false;
        while let Ok(told) = self.told.try_recv() {
            let is_picture = matches!(told, Told::Page(_) | Told::Panel(_) | Told::Gone(_));
            let is_seen = !matches!(told, Told::Cursor(..) | Told::Drawn(..));
            self.is_other |= !is_picture && is_seen;
            repaint |= is_seen;
            match told {
                Told::Shows(shown) => {
                    let has_dialog = shown.dialog.is_some();
                    if self.front != shown.front || has_dialog {
                        self.closes_menu(None);
                    }
                    if self.front != shown.front {
                        self.leaves_picker();
                        self.front = shown.front;
                        // Another page says its own once the pointer moves over it.
                        self.cursors[0] = PLAIN;
                    }
                    self.lays(shown);
                    self.lay_out(self.width, self.height);
                }
                Told::Page(picture) => {
                    let is_front = self.front == Some(picture.top);
                    let place = self.places[0];
                    let of = self.pages.entry(picture.top).or_default();
                    let is_first = of.page.is_empty();
                    of.show(picture);
                    if is_first {
                        of.place(place);
                        self.is_other |= is_front;
                    }
                    self.sees();
                }
                Told::Panel(picture) => {
                    self.is_other |= picture.is_none() || self.panel.is_empty();
                    self.panel.show(picture);
                    self.sees();
                }
                Told::Texts(whose, picture) => {
                    if let Some(sees) = self.texts.show(whose, picture) {
                        self.act(PersonAct::Sees(sees));
                    }
                    self.lays_again();
                }
                Told::Picks(offer) => self.is_picked(offer),
                Told::Menu(offer) => self.opens_menu(offer),
                Told::Drags(of) => {
                    self.is_other |= self.drags.is_some();
                    self.has_drag = of.is_some();
                    self.drags = of.flatten().map(Err);
                    self.goes_onto();
                }
                Told::DragDoes(of) => self.drag_does = of,
                Told::Gone(root) => {
                    self.is_other |= self.front.is_some_and(|front| front == root);
                    let is_its = |_: &Root, of: &mut TabView| of.page.root() == Some(root);
                    self.pages.extract_if(.., is_its).for_each(drop);
                    self.pages.values_mut().for_each(|of| of.gone(root));
                }
                Told::Hands(root, to) => {
                    if let Some(mut of) = self.pages.remove(&root) {
                        of.picker = None;
                        to(root, Box::new(of));
                    }
                }
                Told::Takes(root, mut of) => {
                    // A picture of it may have come here before.
                    let newer = self.pages.remove(&root);
                    newer
                        .iter()
                        .flat_map(TabView::pictures)
                        .for_each(|new| of.show(new));
                    self.pages.insert(root, *of);
                    self.is_other = true;
                    self.place_pages();
                }
                Told::Drawn(root, number, frame) => {
                    if number == self.asks
                        && let Some(of) = self.asked.get_mut(&root)
                    {
                        *of = Some(frame);
                    }
                }
                Told::Says(text) => self.said = text,
                Told::Cursor(over, cursor) => {
                    self.cursors[usize::from(over == Area::Panel)] = cursor;
                }
                Told::Confirm(asked) => {
                    // A press in progress lands nowhere: a surface came over the window.
                    self.leaves_picker();
                    self.closes_menu(None);
                    self.dragged = None;
                    self.hand.dropped();
                    self.confirming = asked.map(|asked| Confirming::new(asked, Instant::now()));
                }
            }
        }
        repaint
    }

    fn opened(&mut self, display: Display) {
        self.sized(&display);
    }

    fn resized(&mut self, display: Display) {
        self.sized(&display);
    }

    fn paint(&mut self, target: &mut [u32], width: u32, height: u32, has_last: bool) -> Vec<Part> {
        let shown = self.shown.as_ref();
        let is_covered = shown.is_some_and(|(_, screen)| screen.covers());
        let has_last = has_last && !std::mem::take(&mut self.is_other);
        let has_last = has_last && self.confirming.is_none() && !is_covered;
        let has_last = has_last && self.menu.is_none() && self.drags.is_none();
        self.lay_out(width, height);
        if !std::mem::replace(&mut self.is_painted, true) {
            self.act(PersonAct::Painted);
        }
        let mut others = Vec::new();
        match &self.shown {
            Some((_, screen)) => {
                if !has_last {
                    screen.paint(target);
                }
                if self.shows_page()
                    && let Some(page) = self.front.and_then(|of| self.pages.get_mut(&of))
                {
                    others.extend(page.paint(target, width, has_last));
                }
                if self.is_panel_open() && !self.panel.is_empty() {
                    others.extend(self.panel.paint(target, width, has_last));
                }
            }
            None => {
                target.fill(PAPER.seen(self.is_dark));
                let mut sheet = Sheet::of(self.is_dark);
                let own = plain((15.0 * self.scale) as f32);
                for (k, text) in self.said.lines().enumerate() {
                    let at = [1.6 * own.size, (k as f32 + 2.0) * 1.6 * own.size];
                    sheet.text(own, at, text, MUTED);
                }
                let side = |of: u32| i32::try_from(of).expect("a window's side");
                let whole = raster::path::Area {
                    left: 0,
                    top: 0,
                    right: side(width),
                    bottom: side(height),
                };
                sheet.draw(target, width, whole);
            }
        }
        if let Some(Err(of)) = &self.drags {
            let cut = DragPicture::cut(target, width as usize, self.places[0], *of);
            self.drags = cut.map(Ok);
        }
        if let Some(Ok(picture)) = &self.drags {
            picture.paint(target, width as usize, self.pointer);
            self.is_other = true;
        }
        if let Some((_, screen)) = self.shown.as_ref().filter(|_| is_covered) {
            screen.paint_over(target, self.places[0]);
            self.is_other = true;
        }
        if let Some(menu) = &self.menu {
            menu.paint(target, width, self.is_dark);
        }
        if let Some(asked) = &mut self.confirming {
            asked.paint(target, [width, height], (self.scale, self.is_dark));
            // What it stood over is drawn again once it is gone.
            self.is_other = true;
        }
        // Where nothing is another the system asks for all of it.
        if !has_last || others.is_empty() {
            return vec![Part {
                left: 0,
                top: 0,
                width,
                height,
            }];
        }
        let part = |of: raster::path::Area| Part {
            left: of.left as u32,
            top: of.top as u32,
            width: of.width() as u32,
            height: of.height() as u32,
        };
        others.into_iter().map(part).collect()
    }

    fn followed(&mut self) {
        self.followed += 1;
        self.place_pages();
    }

    fn cursor(&self) -> Cursor {
        if self.dragged.is_some() || self.edge().is_some() {
            return Cursor::Named(CursorIcon::EwResize);
        }
        if self.has_drag {
            return self.cursors[0].clone();
        }
        match self.over(self.pointer) {
            _ if self.confirming.is_some() || self.has_picker() || self.menu.is_some() => PLAIN,
            Area::Page => self.cursors[0].clone(),
            Area::Panel => self.cursors[1].clone(),
            Area::Browser if self.is_over_line() => Cursor::Named(CursorIcon::Text),
            Area::Picker | Area::Browser => PLAIN,
        }
    }

    fn drag_does(&self) -> u32 {
        match self.over(self.pointer) {
            Area::Page => self.drag_does,
            _ if self.onto.is_some() => self.drag_does,
            _ => 0,
        }
    }

    fn writes_at(&self) -> Option<Writes> {
        if self.confirming.is_some() || self.menu.is_some() {
            return None;
        }
        let (shown, screen) = self.shown.as_ref()?;
        let part = |left: f32, top: f32, right: f32, bottom: f32| {
            let side = |of: f32| of.max(0.0) as u32;
            Part {
                left: side(left),
                top: side(top),
                width: side(right - left).max(1),
                height: side(bottom - top).max(1),
            }
        };
        let hash = |of: &dyn Fn(&mut DefaultHasher)| {
            let mut hasher = DefaultHasher::new();
            of(&mut hasher);
            hasher.finish()
        };
        if let Some((field, at)) = screen.caret() {
            let at = part(at.left, at.top, at.right, at.bottom);
            let number = hash(&|to| (0, field, shown.active).hash(to));
            let is_secret = false;
            return Some(Writes {
                at,
                number,
                is_secret,
            });
        }
        if shown.is_panel_written {
            // Residual. Not covered: the place of the caret in a field of the panel, whose page is drawn by a renderer. The next diff builds: the
            // caret of an own page as a field of its own. Absence shows as: the candidates of an input method below the pointer.
            let [x, y] = [self.pointer.0 as f32, self.pointer.1 as f32];
            let at = part(x, y, x + 1.0, y + 20.0 * self.scale as f32);
            return Some(Writes {
                at,
                number: 1,
                is_secret: false,
            });
        }
        if shown.dialog.is_some() || !self.shows_page() {
            return None;
        }
        let page = self.front.and_then(|of| self.pages.get(&of))?;
        let (at, of, is_secret) = page.writes_at()?;
        let at = part(
            at.left as f32,
            at.top as f32,
            at.right as f32,
            at.bottom as f32,
        );
        let number = hash(&|to| (1, of, is_secret).hash(to));
        Some(Writes {
            at,
            number,
            is_secret,
        })
    }

    fn is_whole(&mut self) -> bool {
        if !self.texts.is_whole() {
            return false;
        }
        let Some((shown, _)) = &self.shown else {
            return false;
        };
        if shown.page != Page::Runs {
            // Words of the browser's, or nothing.
            return !shown.front_tab().is_loading;
        }
        let page = self.front.and_then(|of| self.pages.get(&of));
        let page = page.filter(|of| self.shows_page() && of.is_whole());
        let Some(page) = page else {
            return false;
        };
        let shown = page.frames();
        if !shown.keys().eq(self.asked.keys()) {
            self.asks += 1;
            self.asked = shown.into_keys().map(|root| (root, None)).collect();
            for root in self.asked.keys().copied().collect::<Vec<_>>() {
                self.act(PersonAct::Draws(root, self.asks));
            }
            return false;
        }
        let has = |(root, shown): (&Root, &u32)| self.asked[root].is_some_and(|of| of <= *shown);
        let is_whole = shown.iter().all(has);
        if is_whole {
            self.asked.clear();
        }
        is_whole
    }

    fn permits(&mut self, said: [&str; 3]) {
        self.act(PersonAct::Permits(said.map(str::to_owned)));
    }

    fn closed(&mut self) {
        self.quit.watch();
        self.act(PersonAct::Closes);
        if self.zone.is_none() {
            // The session has not begun, and is not to.
            platform::raise_close_request();
        }
    }
}
