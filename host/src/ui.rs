//! The host's window, kept on its event loop's thread: it draws what the zone's thread hands it (screen.rs) and hands the person's
//! acts back, each with what the person saw when they made it. It holds no byte of a page but as text to draw. An act that
//! carries authority is confirmed on a surface drawn over everything else (confirmation.rs), which takes all input while shown.

use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender};
use std::time::Instant;

use apiclient_messages::visit;
use apiclient_sandbox::platform;
use apiclient_sandbox::pump::Waker;
use apiclient_window::{Button, Cursor, CursorIcon, Display, Input, Key, Shell};

use crate::confirmation::{Answer, Confirmation, Shown as Confirming};
use crate::lettering::{Sheet, plain};
use crate::page_view::{PageView, Picture, Place, Sees};
use crate::panel::ConfirmLink;
use crate::panel_state::Room;
use crate::pointer::{Area, Pointer};
use crate::quit_watch::QuitWatch;
use crate::screen::{Act, Grid, MUTED, PAPER, Page, Screen, Shown, panel_width};
use crate::solving::PageId;

/// What the person did in the window.
pub enum PersonAct {
    /// An act on a part of what was shown, by the pointer.
    On(Act, Arc<Shown>),
    /// A key pressed or let go.
    Key(Key),
    /// The wheel turned over the panel by so many lines of text, down where positive.
    Wheel(f64),
    /// The pointer or the wheel over this page.
    Page(PageId, visit::Pointer),
    /// The panel has this room now.
    Room(Room),
    /// The person gave the panel this width, in logical pixels.
    PanelWidth(u32),
    /// The window is so large now, and on this screen.
    Display(Display),
    /// The page's area has this size now, in the window's pixels.
    Area([u32; 2]),
    /// The window shows this of the page.
    Sees(Sees),
}

/// The zone's end of the window.
pub struct Link {
    /// Shows a state of it.
    pub show: Box<dyn Fn(Arc<Shown>) + Send>,
    /// Shows a picture of the page, or none.
    pub show_page: Box<dyn Fn(Option<Picture>) + Send>,
    /// Says why nothing else is shown yet.
    pub say: Box<dyn Fn(&'static str) + Send>,
    /// Has the pointer look so over the page.
    pub point: Box<dyn Fn(Cursor) + Send>,
    /// Brings the window to the person's front.
    pub raise: Box<dyn Fn() + Send>,
    /// Closes it, or lets it go where the zone's thread is held.
    pub quit: Arc<QuitWatch>,
    pub acts: Receiver<PersonAct>,
    /// Takes the waker of the zone's thread, once there is one.
    pub waker: Sender<Waker>,
}

/// What the zone hands the window's thread.
enum Told {
    Shows(Arc<Shown>),
    Page(Option<Picture>),
    Says(&'static str),
    /// The pointer looks so over the page.
    Cursor(Cursor),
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
    page: PageView,
    place: Place,
    said: &'static str,
    grid: Grid,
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
    /// What the pointer looks like over the page.
    cursor: Cursor,
    /// The pointer as the page and what is around it hear of it.
    hand: Pointer,
    /// Where the window's inside begins on the screen, in logical pixels.
    origin: (f64, f64),
    confirming: Option<Confirming>,
}

/// Both ends of a window whose event loop `window` wakes, with the panel as wide as the person made it last.
pub fn ends(window: apiclient_window::Waker, panel_width: Option<u32>) -> (Ui, Link, ConfirmLink) {
    let (tell, told) = std::sync::mpsc::channel();
    let (do_act, acts) = std::sync::mpsc::channel();
    let (answer, answers) = std::sync::mpsc::channel();
    let (give, wakers) = std::sync::mpsc::channel();
    let closer = window.clone();
    let quit = QuitWatch::new(move || {
        closer.close();
    });
    let ui = Ui {
        quit: quit.clone(),
        told,
        acts: do_act,
        answers: answer,
        wakers,
        zone: None,
        shown: None,
        page: PageView::default(),
        place: Place::default(),
        said: "",
        grid: Grid::of(0, 0, 1.0, None),
        width: 0,
        height: 0,
        scale: 1.0,
        pointer: (0.0, 0.0),
        panel_width: panel_width.map(f64::from),
        dragged: None,
        cursor: Cursor::Named(CursorIcon::Default),
        hand: Pointer::default(),
        origin: (0.0, 0.0),
        confirming: None,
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
    let (pictures, cursors) = (teller(), teller());
    let raises = window.clone();
    let link = Link {
        show: Box::new(move |shown| shows(Told::Shows(shown))),
        show_page: Box::new(move |picture| pictures(Told::Page(picture))),
        say: Box::new(move |text| says(Told::Says(text))),
        point: Box::new(move |cursor| cursors(Told::Cursor(cursor))),
        raise: Box::new(move || {
            raises.raise();
        }),
        quit: quit.clone(),
        acts,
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
        self.act(PersonAct::Display(*display));
        let px = |of: f64| (of * self.scale).round() as u32;
        self.lay_out(px(display.inner.width), px(display.inner.height));
        if let Some(asked) = &mut self.confirming {
            asked.moved(Instant::now());
        }
    }

    fn lay_out(&mut self, width: u32, height: u32) {
        let grid = Grid::of(width, height, self.scale, self.panel_width);
        let was = (self.grid, self.width);
        (self.width, self.height) = (width, height);
        if (grid, width) == was {
            return self.place_page();
        }
        self.grid = grid;
        if let Some((shown, screen)) = &mut self.shown {
            *screen = Screen::of(shown, grid, width);
        }
        self.act(PersonAct::Room(grid.room()));
        self.place_page();
    }

    /// Gives the page the area that the panel and the toolbar leave.
    fn place_page(&mut self) {
        let shown = self.shown.as_ref();
        let is_open = shown.is_none_or(|(shown, _)| shown.is_panel_open);
        let place = self.grid.page(self.width, self.height, is_open);
        if place != self.place {
            self.place = place;
            self.page.place(place);
            self.act(PersonAct::Area([place.width, place.height]));
        }
        self.sees();
    }

    /// Tells the zone what of the page is seen, where that is another part or another picture.
    fn sees(&mut self) {
        if let Some(sees) = self.page.sees() {
            self.act(PersonAct::Sees(sees));
        }
    }

    /// Whether the page's area shows the page and no words.
    fn shows_page(&self) -> bool {
        let shown = self.shown.as_ref();
        shown.is_some_and(|(shown, _)| shown.page == Page::Runs) && !self.page.is_empty()
    }
}

impl Ui {
    /// The panel's edge follows the pointer that holds it.
    fn drag(&mut self, held: f64) {
        let right = f64::from(self.width) - (self.pointer.0 - held);
        let window = f64::from(self.width) / self.scale;
        self.panel_width = Some(panel_width(window, Some(right / self.scale)));
        self.lay_out(self.width, self.height);
    }

    fn edge(&self) -> Option<f64> {
        self.shown.as_ref()?.1.edge_at(self.pointer)
    }
}

impl Ui {
    /// Tells the page of the pointer where that is over it, or began there and is still down.
    fn point(&mut self, input: &Input) {
        let is_shown = self.shows_page();
        let (page, scale) = (&self.page, self.scale);
        let area = |at| {
            Some(match is_shown && page.holds(at) {
                true => Area::Page,
                false => Area::Browser,
            })
        };
        let hand = &mut self.hand;
        let acts = match *input {
            Input::PointerMoved { x, y, modifiers } => hand.moved((x, y), modifiers, scale, area),
            Input::PointerLeft { modifiers } => hand.left(modifiers, scale),
            Input::PointerButton {
                button,
                pressed,
                modifiers,
            } => hand.button(button, pressed, modifiers, scale, Instant::now(), area),
            _ => return,
        };
        let Some(id) = self.page.page() else {
            return;
        };
        let (corner, origin) = (self.page.corner(), self.origin);
        for (_, act) in acts.iter().filter(|(area, _)| *area == Area::Page) {
            self.act(PersonAct::Page(id, act.person(corner, scale, origin)));
        }
    }
}

impl Shell for Ui {
    fn input(&mut self, input: Input) -> bool {
        if let Input::PointerMoved { x, y, .. } = input {
            self.pointer = (x, y);
            if let Some(held) = self.dragged {
                self.drag(held);
                return true;
            }
        }
        if self.confirming.is_none() && self.edge().is_none() && self.dragged.is_none() {
            self.point(&input);
        }
        if let Input::PointerMoved { .. } = input {
            return false;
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
                let shown = self.shown.as_ref();
                let act = shown.and_then(|(shown, screen)| {
                    Some(PersonAct::On(screen.at(self.pointer)?, shown.clone()))
                });
                if let Some(act) = act {
                    self.act(act);
                }
            }
            Input::Wheel { delta, modifiers }
                if self.shows_page() && self.page.holds(self.pointer) =>
            {
                let pixels = (delta.0 * self.scale, delta.1 * self.scale);
                let moved = self.page.turn(self.pointer, pixels);
                let act = self.hand.wheel(self.pointer, delta, modifiers, self.scale);
                if let Some(page) = self.page.page() {
                    let act = act.person(self.page.corner(), self.scale, self.origin);
                    self.act(PersonAct::Page(page, act));
                }
                self.sees();
                return moved;
            }
            Input::Wheel { delta, .. } => {
                let line = f64::from(self.grid.cell().1) / self.scale;
                self.act(PersonAct::Wheel(delta.1 / line));
            }
            Input::Key(key) => self.act(PersonAct::Key(key)),
            _ => {}
        }
        // What an act changes comes from the zone.
        false
    }

    fn woken(&mut self) -> bool {
        let mut repaint = false;
        while let Ok(told) = self.told.try_recv() {
            repaint |= !matches!(told, Told::Cursor(_));
            match told {
                Told::Shows(shown) => {
                    let screen = Screen::of(&shown, self.grid, self.width);
                    self.shown = Some((shown, screen));
                    self.place_page();
                }
                Told::Page(picture) => {
                    let was = self.page.page();
                    self.page.show(picture);
                    if self.page.page() != was {
                        // Another page says its own once the pointer moves over it.
                        self.cursor = Cursor::Named(CursorIcon::Default);
                    }
                    self.sees();
                }
                Told::Says(text) => self.said = text,
                Told::Cursor(cursor) => self.cursor = cursor,
                Told::Confirm(asked) => {
                    // A press in progress lands nowhere: a surface came over the window.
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

    fn paint(&mut self, target: &mut [u32], width: u32, height: u32) {
        self.lay_out(width, height);
        match &self.shown {
            Some((_, screen)) => {
                screen.paint(target, width, height);
                if self.shows_page() {
                    self.page.paint(target, width);
                }
            }
            None => {
                target.fill(PAPER);
                let mut sheet = Sheet::default();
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
        if let Some(asked) = &mut self.confirming {
            asked.paint(target, width, height, self.scale);
        }
    }

    fn cursor(&self) -> Cursor {
        if self.dragged.is_some() || self.edge().is_some() {
            return Cursor::Named(CursorIcon::EwResize);
        }
        let is_over = self.shows_page() && self.page.holds(self.pointer);
        match is_over && self.confirming.is_none() {
            true => self.cursor.clone(),
            false => Cursor::Named(CursorIcon::Default),
        }
    }

    fn closed(&mut self) {
        platform::raise_close_request();
        self.quit.watch();
        self.wake_zone();
    }
}
