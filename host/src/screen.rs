//! What the window shows beside its two documents: the tab and the toolbar (toolbar.rs), and below them the page's area with the panel's at
//! its right, over which the page and the panel are drawn (page_view.rs), so that here are only the words for a page that there is none of,
//! and the edge between them.

use std::cell::RefCell;

use apiclient_window::{Frame, FrameLaid};
use raster::path::{Area, Rect};

use url::Url;

use crate::download_box;
use crate::downloads;
use crate::edit_line::{EditLine, Field};
use crate::find_bar;
use crate::full_screen;
use crate::lettering::{Color, Sheet, plain};
use crate::marker::{self, Colour};
use crate::own_list::OwnList;
use crate::own_text::OwnTexts;
use crate::page_dialog::{self, Part};
use crate::page_view::Place;
use crate::panel_state::Solver;
use crate::solving::Root;
use crate::status_bubble;
use crate::suggestions;
use crate::tab_strip_model::TabId;
use crate::text_edit::TextEdit;
use crate::toolbar;
use crate::tooltip;
use crate::window_frame;
use crate::zoom_levels::Zooms;

/// What the window shows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Shown {
    pub tabs: Vec<TabShown>,
    /// The one before the person, and its page.
    pub active: TabId,
    pub front: Option<Root>,
    /// The address as the person edits it; None while they do not.
    pub editing: Option<TextEdit>,
    /// It is words that are looked for, by the engine of this name, or by one that is still to be chosen.
    pub search: Option<String>,
    /// What is proposed for that.
    pub suggestions: Option<suggestions::Shown>,
    pub can_back: bool,
    pub can_forward: bool,
    /// What stands in the page's area.
    pub page: Page,
    /// Why what the person asked for last was not done.
    pub refused: Option<String>,
    /// Whether the solver panel stands beside the page, which it covers no part of.
    pub is_panel_open: bool,
    /// The window has the whole screen, and the page all of it.
    pub is_full: bool,
    /// How often that was asked of it, or taken back.
    pub asked: u32,
    /// See `full_screen::FullScreen::words`.
    pub full: Option<[String; 2]>,
    /// It is a popup, whose page has nothing above it but its address.
    pub is_popup: bool,
    /// Whether its process ended and is not started again by itself.
    pub is_panel_gone: bool,
    /// The person writes in a field of it.
    pub is_panel_written: bool,
    /// What the page asks the person.
    pub dialog: Option<page_dialog::Shown>,
    /// Where the link under the pointer leads, and the words that the page has for that place.
    pub link: Option<status_bubble::Shown>,
    pub tip: Option<String>,
    pub downloads: Vec<downloads::Line>,
    pub find: Option<find_bar::Shown>,
    /// Whether the page is of a site that the person can allow something.
    pub has_site: bool,
    /// Whether the person isolated that: see `isolation`.
    pub is_isolated: bool,
    /// What stands before the address for the page's origin, where it has one.
    pub marker: Option<marker::Shown>,
    /// How large the site before the person is, in hundredths of what it is by itself.
    pub zoom: u32,
    /// How many attacks and how many requests the solver has.
    pub findings: usize,
    pub requests: usize,
    pub solver: Solver,
}

/// What the strip shows of a tab.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TabShown {
    pub id: TabId,
    /// The address of its page, or of the one that loads, without a name and a password. None of a tab that is at none.
    pub address: Option<Url>,
    /// Anybody on the way may have read and changed what its page is: `security_state::GetSecurityLevel` of Chrome 159 has a warning for it.
    pub is_insecure: bool,
    /// The page's own title, which is text that it wrote.
    pub title: String,
    pub is_loading: bool,
    /// That of the marker of its page's origin.
    pub marker: Option<Colour>,
    pub sound: Sound,
}

/// What is heard of a tab.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Sound {
    #[default]
    None,
    Loud,
    /// Nothing, by the person's word.
    Silent,
}

impl Shown {
    /// The tab before the person.
    pub fn front_tab(&self) -> &TabShown {
        let mut all = self.tabs.iter();
        all.find(|of| of.id == self.active)
            .expect("one of them is before the person")
    }
}

/// What of a page there is to show.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Page {
    /// None was asked for yet, or its document is on its way.
    #[default]
    None,
    /// It runs, or has run.
    Runs,
    /// One of the lists of what the profile keeps.
    List(OwnList),
    /// Its renderer ended before its work was done.
    Crashed,
    /// Why the address shows none.
    Failed(String),
}

/// What a part of the window asks when the person acts on it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Act {
    Back,
    Forward,
    Reload,
    Stop,
    Address,
    /// Goes where a row of what is proposed below the address leads.
    Suggestion(usize),
    Tab(TabId),
    CloseTab(TabId),
    /// Has the tab be silent, or heard again.
    Silences(TabId),
    NewTab,
    /// Has the page larger or smaller, as the keys for that do.
    Zoom(Zooms),
    /// Opens or closes the solver panel, as F12 does.
    TogglePanel,
    /// Shows what the person allows the site.
    Site,
    /// Has the marker of the page's origin be written, in its place, and by a colour for it.
    Marker,
    MarkerField,
    MarkerColour(Colour),
    /// Ends the download of this number, or takes the line of one that is over away, or that of a text that was copied.
    EndsLine(Option<u32>),
    /// Acts in the bar that finds words.
    Find(find_bar::Part),
    /// None: the press is on nothing of the browser's own, over which a dialog stands.
    Beside,
    /// Answers the dialog over the page, by OK or not.
    Answers(bool),
    /// The person writes into this one of its fields.
    DialogField(usize),
    /// Something of its list: a press on this row, or on the button beside the others, or so many rows on by the wheel.
    DialogRow(usize),
    DialogOther,
    /// The cross of a question: neither yes nor no.
    DialogCloses,
    DialogTurn(i32),
}

/// What a box over the page and a page of the browser's own are on, and what the toolbar is.
pub const PAPER: Color = Color(0x00ff_ffff, 0x001f_1f1f);
pub const BAR: Color = Color(0x00ff_ffff, 0x003c_3c3c);
pub const CHOSEN: Color = Color(0x00e8_f0fe, 0x0000_4a77);
pub const INK: Color = Color(0x0020_2124, 0x00e3_e3e3);
pub const MUTED: Color = Color(0x005f_6368, 0x00c7_c7c7);
pub const FAINT: Color = Color(0x00bd_c1c6, 0x005e_5e5e);
pub const BLUE: Color = Color(0x001a_73e8, 0x00a8_c7fa);
pub const RED: Color = Color(0x00b3_261e, 0x00f2_b8b5);

/// The width of the panel in logical pixels where the person gave it none, and the least that it or the page's area is given.
const PANEL_WIDTH: f64 = 640.0;
const LEAST_WIDTH: f64 = 320.0;

/// The width that the panel has in a window `window` logical pixels wide where the person gave it `wanted`: it leaves the page's
/// area as little as the panel itself can be given, or half of a window too narrow for both.
pub fn panel_width(window: f64, wanted: Option<f64>) -> f64 {
    let most = (window - LEAST_WIDTH).max(window / 2.0).max(1.0);
    let wanted = wanted.unwrap_or(PANEL_WIDTH);
    wanted.clamp(LEAST_WIDTH.min(most), most)
}

/// What the window has above its page.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Above {
    /// The tabs and the toolbar.
    #[default]
    Tabs,
    /// The page's address.
    Address,
    /// It has the whole screen.
    Nothing,
}

impl Shown {
    pub fn above(&self) -> Above {
        match (self.is_full, self.is_popup) {
            (true, _) => Above::Nothing,
            (false, true) => Above::Address,
            (false, false) => Above::Tabs,
        }
    }
}

/// Where the parts of a window are, in its pixels.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Parts {
    width: u32,
    height: u32,
    /// How many of its pixels are a logical one.
    pub scale: f64,
    /// Where the page and the panel begin.
    top: u32,
    /// The first pixel of the panel's edge, and how wide that is. The page ends before it, and the panel begins behind it.
    edge: u32,
    line: u32,
    /// Who draws the window's frame.
    pub frame: Frame,
    /// The button of it that the system says the pointer is on, and whether that is held down.
    pub pointed: Option<(window_frame::Part, bool)>,
    /// The person writes in another window.
    pub is_behind: bool,
    /// The system is dark.
    pub is_dark: bool,
}

impl Parts {
    /// Of a window whose panel the person gave this width.
    pub fn of([width, height]: [u32; 2], scale: f64, wanted: Option<f64>, above: Above) -> Parts {
        let panel = panel_width(f64::from(width) / scale, wanted) * scale;
        let line = (scale.round() as u32).max(1);
        let edge = (f64::from(width) - panel).round().max(0.0) as u32;
        Parts {
            width,
            height,
            scale,
            top: toolbar::height(above, scale).min(height),
            edge: edge.saturating_sub(line),
            line,
            frame: Frame::default(),
            pointed: None,
            is_behind: false,
            is_dark: false,
        }
    }

    /// The place among so many tabs that the pointer is over there, or beside which of the outer ones.
    pub fn tab_at(self, x: f64, count: usize) -> usize {
        let buttons = toolbar::buttons(self.frame, self.scale);
        let width = self.width.saturating_sub(buttons);
        toolbar::tab_at(width, self.scale, x, count)
    }

    /// See `toolbar::drop_at`.
    pub fn drop_at(self, x: f64, count: usize) -> (usize, bool) {
        let buttons = toolbar::buttons(self.frame, self.scale);
        toolbar::drop_at(self.width.saturating_sub(buttons), self.scale, x, count)
    }

    /// The page's area.
    pub fn page(self, is_panel_open: bool) -> Place {
        Place {
            left: 0,
            top: self.top,
            width: if is_panel_open { self.edge } else { self.width },
            height: self.height - self.top,
        }
    }

    /// The panel's, where it is open.
    pub fn panel(self) -> Place {
        let left = (self.edge + self.line).min(self.width);
        Place {
            left,
            top: self.top,
            width: self.width - left,
            height: self.height - self.top,
        }
    }

    /// How far the pointer is from the panel's edge, where it can take hold of it.
    pub fn edge_at(self, (x, y): (f64, f64)) -> Option<f64> {
        /// How near it has to be, in logical pixels.
        const NEAR: f64 = 4.0;
        let from = x - f64::from(self.edge);
        let is_near = from.abs() <= NEAR * self.scale;
        (y >= f64::from(self.top) && is_near).then_some(from)
    }
}

/// The window laid out.
pub struct Screen {
    parts: Parts,
    bar: toolbar::Laid,
    sheet: Sheet,
    dialog: Option<page_dialog::Layout>,
    downloads: Option<download_box::Layout>,
    find: Option<find_bar::Layout>,
    suggestions: Option<suggestions::Layout>,
    marker: Option<marker::Layout>,
    tooltip: tooltip::Layout,
    bubble: status_bubble::Layout,
    full: full_screen::Layout,
    /// Its pixels, once they were made.
    drawn: RefCell<Option<Vec<u32>>>,
}

impl Screen {
    /// Whether the pointer went where something that it is not to be under is laid out.
    pub fn is_in_the_way(&self, pointer: (f64, f64)) -> bool {
        self.bubble.is_elsewhere(pointer)
    }

    /// `pointer`: where that is, in the window's pixels.
    pub fn of(shown: &Shown, parts: Parts, pointer: (f64, f64), texts: &mut OwnTexts) -> Screen {
        (texts.is_behind, texts.is_dark) = (parts.is_behind, parts.is_dark);
        let mut sheet = Sheet::of(parts.is_dark);
        let whole = toolbar::Over {
            width: parts.width,
            frame: parts.frame,
            pointed: parts.pointed,
            is_behind: parts.is_behind,
        };
        let bar = toolbar::lay_out(shown, whole, parts.scale, &mut sheet, texts);
        let mut screen = Screen {
            parts,
            bar,
            sheet,
            dialog: None,
            downloads: None,
            find: None,
            suggestions: None,
            marker: None,
            tooltip: tooltip::Layout::default(),
            bubble: status_bubble::Layout::default(),
            full: full_screen::Layout::default(),
            drawn: RefCell::default(),
        };
        let page = parts.page(shown.is_panel_open);
        let is_panel = shown.is_panel_open && pointer.0 >= f64::from(parts.panel().left);
        let within = if is_panel { parts.panel() } else { page };
        let tip = shown.tip.as_deref();
        screen.tooltip = tooltip::Layout::of(tip, (within, pointer), parts.scale, texts);
        let (link, look) = (shown.link.as_ref(), parts);
        screen.bubble = status_bubble::Layout::of(link, (page, pointer), look);
        screen.full = full_screen::Layout::of(shown.full.as_ref(), page, parts.scale);
        let dialog = shown.dialog.as_ref();
        screen.dialog = dialog.map(|of| page_dialog::Layout::of(of, page, parts.scale, texts));
        let find = shown.find.as_ref();
        screen.downloads = download_box::Layout::of(&shown.downloads, page, parts.scale, texts);
        // Beside what is said of the downloads.
        let beside = screen
            .downloads
            .as_ref()
            .map_or(0, download_box::Layout::width);
        let room = Place {
            width: page.width.saturating_sub(beside),
            ..page
        };
        let area_of = |act: Act| {
            let mut bar = screen.bar.places.iter();
            bar.find(|(_, own)| *own == act)
        };
        if let Some(marker::Shown::Written(_, colour)) = shown.marker
            && let Some((below, _)) = area_of(Act::MarkerField)
        {
            screen.marker = Some(marker::Layout::of(colour, *below, parts));
        }
        let below = area_of(Act::Address);
        let suggestions = shown.suggestions.as_ref().zip(below);
        screen.suggestions = suggestions
            .map(|(of, (area, _))| suggestions::Layout::of(of, *area, parts.scale, texts));
        screen.find = find.map(|of| find_bar::Layout::of(of, room, parts.scale, texts));
        let (title, said) = match &shown.page {
            Page::None | Page::Runs | Page::List(_) => ("", String::new()),
            Page::Crashed => (
                "This page stopped",
                "The process that ran it ended. Reload to try again.".to_owned(),
            ),
            // Chrome's words for a refused connection.
            Page::Failed(why) => ("This site can\u{2019}t be reached", why.clone()),
        };
        screen.words(page, title, &said);
        if shown.is_panel_open {
            if shown.is_panel_gone {
                let said = "The process that shows it ended. Close and open it to try again.";
                screen.words(parts.panel(), "The panel stopped", said);
            }
            let edge = Place {
                left: parts.edge,
                width: parts.line,
                ..page
            };
            screen.sheet.fill(area(edge), FAINT);
        }
        screen
    }

    /// Words in the middle of an area.
    fn words(&mut self, of: Place, title: &str, said: &str) {
        /// How wide they are at the most, and how far they are from the edges of a narrower area.
        const WIDTH: f32 = 600.0;
        const APART: f32 = 24.0;
        let scale = self.parts.scale as f32;
        let whole = area(of);
        let room = whole.right - whole.left;
        let wide = (room - 2.0 * APART * scale).clamp(1.0, WIDTH * scale);
        let left = (whole.left + (room - wide) / 2.0).round();
        let mut baseline = whole.top + 96.0 * scale;
        self.sheet.keep_in(Some(whole));
        for (text, size, high, ink) in [(title, 24.0, 32.0, INK), (said, 15.0, 24.0, MUTED)] {
            let own = plain(size * scale);
            for line in own.lines(text, wide) {
                self.sheet.text(own, [left, baseline.round()], &line, ink);
                baseline += high * scale;
            }
            baseline += 8.0 * scale;
        }
        self.sheet.keep_in(None);
    }

    /// What the person's act at this window pixel asks.
    pub fn at(&self, (x, y): (f64, f64)) -> Option<Act> {
        let suggestions = self.suggestions.as_ref();
        if let Some(suggestions) = suggestions.filter(|of| of.holds((x, y))) {
            return suggestions.at((x, y)).map(Act::Suggestion);
        }
        if let Some(colours) = self.marker.as_ref().filter(|of| of.holds((x, y))) {
            return colours.at((x, y)).map(Act::MarkerColour);
        }
        if let Some(find) = self.find.as_ref().filter(|of| of.holds((x, y))) {
            return find.at((x, y)).map(Act::Find);
        }
        if self.is_over_page((x, y)) {
            let downloads = self.downloads.as_ref();
            return downloads.and_then(|of| of.at((x, y))).map(Act::EndsLine);
        }
        match self.dialog.as_ref().and_then(|of| of.at((x, y))) {
            Some(Part::Button(is_ok)) => return Some(Act::Answers(is_ok)),
            Some(Part::Field(place)) => return Some(Act::DialogField(place)),
            Some(Part::Row(place)) => return Some(Act::DialogRow(place)),
            Some(Part::Other) => return Some(Act::DialogOther),
            Some(Part::Cross) => return Some(Act::DialogCloses),
            None => {}
        }
        let places = &self.bar.places;
        let on = places.iter().rfind(|(area, _)| holds(area, (x, y)));
        on.map(|(_, act)| *act)
    }

    /// What of the window's own frame is there.
    pub fn frame_at(&self, at: (f64, f64)) -> Option<window_frame::Part> {
        let frame = &self.bar.frame;
        let on = frame.iter().rfind(|(area, _)| holds(area, at));
        let part = on.map(|(_, part)| *part)?;
        match part {
            window_frame::Part::Grip if self.at(at).is_some() => None,
            part => Some(part),
        }
    }

    /// The parts of that frame for a system that asks for them.
    pub fn frame_laid(&self) -> FrameLaid {
        let place =
            |area: &Rect| [area.left, area.top, area.right, area.bottom].map(|of| of as i32);
        let is_grip = |of: &&(Rect, window_frame::Part)| of.1 == window_frame::Part::Grip;
        let part = |of: &(Rect, window_frame::Part)| (place(&of.0), Some(of.1));
        let own = self.bar.places.iter().map(|(area, _)| (place(area), None));
        let frame = &self.bar.frame;
        let grips = frame.iter().filter(is_grip).map(part);
        let buttons = frame.iter().filter(|of| !is_grip(of)).map(part);
        grips.chain(own).chain(buttons).collect()
    }

    /// The line that the person writes in at this window pixel.
    pub fn field_at(&self, at: (f64, f64)) -> Option<Field> {
        match self.at(at)? {
            Act::Address => Some(Field::Address),
            Act::MarkerField => Some(Field::Marker),
            Act::Find(find_bar::Part::Field) => Some(Field::Find),
            Act::DialogField(place) => Some(Field::Dialog(place)),
            _ => None,
        }
    }

    fn lines(&self) -> impl Iterator<Item = &EditLine> {
        let dialog = self.dialog.iter().flat_map(|of| &of.lines);
        let find = self.find.iter().filter_map(|of| of.line.as_ref());
        self.bar.lines.iter().chain(find).chain(dialog)
    }

    /// Which char of its text is there.
    pub fn char_at(&self, field: Field, x: f64) -> Option<usize> {
        Some(self.lines().find(|of| of.field == field)?.at(x))
    }

    /// Where the caret is in the line that has the keys, of those that an input method may write in.
    pub fn caret(&self) -> Option<(Field, Rect)> {
        self.lines().find_map(|of| Some((of.field, of.caret?)))
    }

    pub fn has_dialog(&self) -> bool {
        self.dialog.is_some()
    }

    /// Whether something of the browser's own stands over the page.
    pub fn covers(&self) -> bool {
        self.dialog.is_some()
            || self.downloads.is_some()
            || self.find.is_some()
            || self.suggestions.is_some()
            || self.marker.is_some()
            || !self.tooltip.is_empty()
            || !self.bubble.is_empty()
            || !self.full.is_empty()
    }

    /// Whether what is at this place over the page hears nothing of the page's.
    pub fn is_over_page(&self, at: (f64, f64)) -> bool {
        self.downloads.as_ref().is_some_and(|of| of.holds(at))
            || self.find.as_ref().is_some_and(|of| of.holds(at))
            || self.suggestions.as_ref().is_some_and(|of| of.holds(at))
            || self.marker.as_ref().is_some_and(|of| of.holds(at))
    }

    /// Draws what stands over the page over what is there.
    pub fn paint_over(&self, target: &mut [u32], page: Place) {
        self.bubble.paint(target, self.parts.width);
        self.tooltip.paint(target, self.parts.width);
        self.full.paint(target, self.parts.width);
        if let Some(dialog) = &self.dialog {
            dialog.paint(target, self.parts.width, page);
        }
        if let Some(downloads) = &self.downloads {
            downloads.paint(target, self.parts.width);
        }
        if let Some(find) = &self.find {
            find.paint(target, self.parts.width);
        }
        if let Some(suggestions) = &self.suggestions {
            suggestions.paint(target, self.parts.width);
        }
        if let Some(colours) = &self.marker {
            colours.paint(target, self.parts.width);
        }
    }

    /// Draws it over the pixels of the window that it was laid out for.
    pub fn paint(&self, target: &mut [u32]) {
        let Parts { width, height, .. } = self.parts;
        let mut drawn = self.drawn.borrow_mut();
        let pixels = drawn.get_or_insert_with(|| {
            let mut pixels = vec![PAPER.seen(self.parts.is_dark); target.len()];
            let side = |of: u32| i32::try_from(of).expect("a window's side");
            let whole = Area {
                left: 0,
                top: 0,
                right: side(width),
                bottom: side(height),
            };
            self.sheet.draw(&mut pixels, width, whole);
            pixels
        });
        target.copy_from_slice(pixels);
    }
}

fn holds(area: &Rect, (x, y): (f64, f64)) -> bool {
    (f64::from(area.left)..f64::from(area.right)).contains(&x)
        && (f64::from(area.top)..f64::from(area.bottom)).contains(&y)
}

fn area(of: Place) -> Rect {
    let side = |v: u32| v as f32;
    Rect {
        left: side(of.left),
        top: side(of.top),
        right: side(of.left + of.width),
        bottom: side(of.top + of.height),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::browser_list::BrowserList;
    use crate::tab_strip_model::Opened;

    fn shown() -> Shown {
        let mut tabs = BrowserList::new(());
        let active = tabs.active(tabs.front());
        tabs.adds(tabs.front(), (), Opened::ByPerson);
        let of = |id| TabShown {
            id,
            address: Url::parse("https://a.test/", None),
            is_insecure: false,
            title: "caf\u{e9}".to_owned(),
            is_loading: false,
            marker: None,
            sound: Sound::None,
        };
        Shown {
            tabs: tabs.tabs().into_iter().map(of).collect(),
            active,
            front: None,
            editing: None,
            search: None,
            suggestions: None,
            can_back: false,
            can_forward: false,
            page: Page::Runs,
            refused: None,
            is_panel_open: true,
            is_full: false,
            asked: 0,
            full: None,
            is_popup: false,
            is_panel_gone: false,
            is_panel_written: false,
            has_site: false,
            is_isolated: false,
            marker: None,
            zoom: 100,
            dialog: None,
            link: Some(status_bubble::Shown {
                address: url::Url::parse("https://c.test/", None).expect("an address"),
                is_wide: false,
            }),
            tip: Some("one\ntwo".to_owned()),
            downloads: Vec::new(),
            find: None,
            findings: 0,
            requests: 2,
            solver: Solver::Done,
        }
    }

    #[test]
    fn an_act_finds_what_it_is_on() {
        let screen = Screen::of(
            &shown(),
            Parts::of([1200, 800], 1.0, None, Above::Tabs),
            (0.0, 0.0),
            &mut OwnTexts::default(),
        );
        let bar = |x: f64| screen.at((x, 58.0));
        assert_eq!(bar(20.0), Some(Act::Back));
        assert_eq!(bar(300.0), Some(Act::Address));
        assert_eq!(bar(1150.0), Some(Act::TogglePanel));
        let shown = shown();
        let [first, second] = [0, 1].map(|at: usize| shown.tabs[at].id);
        let strip = |x: f64| screen.at((x, 20.0));
        assert_eq!(strip(20.0), Some(Act::Tab(first)));
        assert_eq!(strip(228.0), Some(Act::CloseTab(first)));
        assert_eq!(strip(300.0), Some(Act::Tab(second)));
        assert_eq!(strip(502.0), Some(Act::NewTab));
        let mut shown = shown;
        shown.tabs[1].sound = Sound::Loud;
        let parts = Parts::of([1200, 800], 1.0, None, Above::Tabs);
        let screen = Screen::of(&shown, parts, (0.0, 0.0), &mut OwnTexts::default());
        assert_eq!(screen.at((446.0, 20.0)), Some(Act::Silences(second)));
        assert_eq!(screen.at((420.0, 20.0)), Some(Act::Tab(second)));
        for nothing in [(800.0, 20.0), (40.0, 300.0), (-1.0, 58.0)] {
            assert_eq!(screen.at(nothing), None);
        }
    }

    /// The panel's edge is where the panel begins, and is taken hold of below the toolbar alone.
    #[test]
    fn the_panel_has_an_edge() {
        let parts = Parts::of([1200, 800], 1.0, Some(480.0), Above::Tabs);
        let (page, panel) = (parts.page(true), parts.panel());
        assert_eq!((page.width, panel.left, panel.width), (719, 720, 480));
        assert_eq!((page.top, page.height), (panel.top, panel.height));
        assert_eq!(parts.page(false).width, 1200);
        assert_eq!(parts.edge_at((720.0, 300.0)), Some(1.0));
        assert_eq!(parts.edge_at((720.0, 30.0)), None);
        assert_eq!(parts.edge_at((750.0, 300.0)), None);
        assert_eq!(panel_width(1200.0, Some(5.0)), LEAST_WIDTH);
        assert_eq!(panel_width(1200.0, Some(5000.0)), 1200.0 - LEAST_WIDTH);
        assert_eq!(panel_width(400.0, None), 200.0);
    }

    #[test]
    fn a_window_of_any_size_is_painted() {
        for (size, scale) in [
            ([1200, 800], 1.0),
            ([1200, 800], 1.5),
            ([90, 40], 1.0),
            ([3, 1], 2.0),
        ] {
            let shown = Shown {
                editing: Some(TextEdit::of("https://b.test/")),
                downloads: vec![downloads::Line {
                    number: Some(1),
                    name: "a.txt".to_owned(),
                    said: "1.0 KB".to_owned(),
                    is_running: false,
                }],
                page: Page::Crashed,
                is_panel_gone: true,
                dialog: Some(page_dialog::Shown {
                    title: "a.test says".to_owned(),
                    said: "one\ntwo".to_owned(),
                    ok: "OK".into(),
                    cancel: Some(page_dialog::CANCEL.into()),
                    is_question: false,
                    on: None,
                    fields: vec![page_dialog::Field::plain(TextEdit::of_all("three"))],
                    rows: None,
                    covers: false,
                    at: 0,
                }),
                ..shown()
            };
            let screen = Screen::of(
                &shown,
                Parts::of(size, scale, None, Above::Tabs),
                (9.0, 700.0),
                &mut OwnTexts::default(),
            );
            // No pixel is so once it is painted.
            let mut target = vec![u32::MAX; (size[0] * size[1]) as usize];
            screen.paint(&mut target);
            screen.paint_over(&mut target, screen.parts.page(true));
            assert!(!target.contains(&u32::MAX), "{size:?}");
        }
    }
}
