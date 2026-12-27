//! What the window shows: the page's title and the toolbar (toolbar.rs), and below them the page's area with the solver panel at its right.
//! The panel is laid out in cells of one character each, and a part of the window that the person can act on keeps what an act on it asks.
//!
//! The page itself is drawn over its area (page_view.rs), so that here are only the words for a page that there is none of.

use std::cell::RefCell;

use raster::path::{Area as Pixels, Rect};

use crate::lettering::{self, Sheet, Type, plain};
use crate::page_view::Place;
use crate::panel_state::{
    PanelIntent, PanelState, ROW, Room, RowTone, RowView, Solver, Sort, TABS, Tab,
};
use crate::record_detail::{COPY_FORMS, LABEL_COLUMNS, LABEL_GAP, Tone, columns};
use crate::text_edit::TextEdit;
use crate::toolbar;

/// What the window shows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Shown {
    /// The address of the page before the person, or of the one that loads.
    pub address: String,
    /// The page's own title, which is text that it wrote.
    pub title: String,
    /// The address as the person edits it; None while they do not.
    pub editing: Option<TextEdit>,
    pub loading: bool,
    pub can_back: bool,
    pub can_forward: bool,
    /// What stands in the page's area.
    pub page: Page,
    /// Why what the person asked for last was not done.
    pub refused: Option<String>,
    /// Whether the solver panel stands beside the page, which it covers no part of.
    pub is_panel_open: bool,
    pub panel: PanelState,
}

/// What of a page there is to show.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Page {
    /// None was asked for yet, or its document is on its way.
    None,
    /// It runs, or has run.
    Runs,
    /// Its renderer ended before its work was done.
    Crashed,
    /// A document of another type than HTML, by its MIME type.
    Other(String),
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
    /// Opens or closes the solver panel, as F12 does.
    TogglePanel,
    Panel(PanelIntent),
}

pub const PAPER: u32 = 0x00ff_ffff;
const BAR: u32 = 0x00f1_f3f4;
pub const CHOSEN: u32 = 0x00e8_f0fe;
pub const INK: u32 = 0x0020_2124;
pub const MUTED: u32 = 0x005f_6368;
pub const FAINT: u32 = 0x00bd_c1c6;
pub const BLUE: u32 = 0x001a_73e8;
pub const RED: u32 = 0x00b3_261e;
const BROWN: u32 = 0x008a_4b00;
const GREEN: u32 = 0x0018_8038;

/// The lines of the panel that are not the list's or the detail's: the tabs, the filter or the detail's title, what can be done
/// with the detail, and the foot.
const HEAD: usize = 3;
const FOOT: usize = 1;
/// The columns before a row's text, which hold the method.
const LEAD: usize = 9;

/// The width of the panel in logical pixels where the person gave it none, and the least that it or the page's area is given.
const PANEL_WIDTH: f64 = 720.0;
const LEAST_WIDTH: f64 = 320.0;

/// The width that the panel has in a window `window` logical pixels wide where the person gave it `wanted`: it leaves the page's
/// area as little as the panel itself can be given, or half of a window too narrow for both.
pub fn panel_width(window: f64, wanted: Option<f64>) -> f64 {
    let most = (window - LEAST_WIDTH).max(window / 2.0).max(1.0);
    let wanted = wanted.unwrap_or(PANEL_WIDTH);
    wanted.clamp(LEAST_WIDTH.min(most), most)
}

/// The cells of a window, which begin below the toolbar.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Grid {
    /// What stands in them.
    own: Type,
    /// The width and the height of a cell in window pixels.
    cell: (u32, u32),
    /// How wide the panel's edge is.
    edge: u32,
    /// The window pixel at which they begin.
    top: u32,
    scale: f64,
    pub columns: usize,
    pub lines: usize,
    /// The first column of the panel, which stands behind the one of its edge.
    panel: usize,
}

impl Grid {
    /// Of a window `width` by `height` pixels, `scale` of them to a logical pixel, whose panel the person gave this width.
    pub fn of(width: u32, height: u32, scale: f64, wanted: Option<f64>) -> Grid {
        let (own, cell, line) = lettering::code(scale);
        let panel = panel_width(f64::from(width) / scale, wanted) * scale;
        let columns = (width / cell) as usize;
        let left = (f64::from(width) - panel) / f64::from(cell);
        let top = toolbar::height(scale);
        Grid {
            own,
            cell: (cell, line),
            edge: (scale.round() as u32).max(1),
            top,
            scale,
            columns,
            lines: (height.saturating_sub(top) / line) as usize,
            panel: (left.max(0.0) as usize + 1).min(columns),
        }
    }

    /// The room that the panel's list or detail has.
    pub fn room(self) -> Room {
        let lines = self.lines.saturating_sub(HEAD + FOOT);
        Room::of(self.columns - self.panel, lines)
    }

    /// The width and the height of a cell in window pixels.
    pub fn cell(self) -> (u32, u32) {
        self.cell
    }

    /// The window pixel at which the panel's edge stands.
    fn edge(self) -> u32 {
        (self.panel as u32 * self.cell.0).saturating_sub(self.cell.0 / 2)
    }

    /// The page's area of a window `width` by `height` pixels.
    pub fn page(self, width: u32, height: u32, is_panel_open: bool) -> Place {
        let top = self.top.min(height);
        let right = if is_panel_open { self.edge() } else { width };
        Place {
            left: 0,
            top,
            width: right.min(width),
            height: height - top,
        }
    }

    /// The first window pixel of a line.
    fn line_top(self, line: usize) -> u32 {
        self.top + line as u32 * self.cell.1
    }
}

/// A part of the window that text is laid out in, by its own lines and columns.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Area {
    /// The line of the grid that is its first, and its columns.
    line: usize,
    from: usize,
    to: usize,
}

/// A run of text on a line.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Span {
    line: usize,
    at: usize,
    /// The column that nothing of it goes beyond.
    to: usize,
    text: String,
    ink: u32,
    act: Option<Act>,
}

/// The window laid out.
pub struct Screen {
    grid: Grid,
    /// Where the text goes that is laid out now.
    area: Area,
    spans: Vec<Span>,
    /// The ground of an area's line, where it is not the paper's.
    grounds: Vec<(Area, u32)>,
    /// What an act anywhere on an area's line asks, where no run of it asks another.
    whole: Vec<(Area, Act)>,
    is_panel_open: bool,
    /// The places of the toolbar.
    bar: toolbar::Places,
    sheet: Sheet,
    /// Its pixels, once they were made for a window of a size.
    drawn: RefCell<Option<([u32; 2], Vec<u32>)>>,
}

impl Screen {
    /// Of a window so many pixels wide, whose cells are these.
    pub fn of(shown: &Shown, grid: Grid, width: u32) -> Screen {
        let mut sheet = Sheet::default();
        let bar = toolbar::lay_out(shown, width, grid.scale, &mut sheet);
        let mut screen = Screen {
            grid,
            area: Area {
                line: 0,
                from: grid.panel,
                to: grid.columns,
            },
            spans: Vec::new(),
            grounds: Vec::new(),
            whole: Vec::new(),
            is_panel_open: shown.is_panel_open,
            bar,
            sheet,
            drawn: RefCell::default(),
        };
        let right = match shown.is_panel_open {
            true => grid.edge(),
            false => width,
        };
        screen.page(&shown.page, right);
        if shown.is_panel_open {
            screen.panel(&shown.panel);
            screen.lay_cells(width);
        }
        screen
    }

    fn panel(&mut self, panel: &PanelState) {
        self.ground(self.last_line(), BAR);
        self.tabs(panel);
        match &panel.detail {
            Some(_) => self.detail(panel),
            None => self.list(panel),
        }
        self.foot(panel);
    }

    /// The area's last line.
    fn last_line(&self) -> usize {
        self.grid.lines.saturating_sub(self.area.line + 1)
    }

    /// The area's line of this number, as an area.
    fn line(&self, line: usize) -> Area {
        Area {
            line: self.area.line + line,
            ..self.area
        }
    }

    fn ground(&mut self, line: usize, of: u32) {
        self.grounds.push((self.line(line), of));
    }

    fn acts(&mut self, line: usize, act: Act) {
        self.whole.push((self.line(line), act));
    }

    /// Text at a column of a line. The column behind it.
    fn put(&mut self, line: usize, at: usize, text: &str, ink: u32, act: Option<Act>) -> usize {
        self.spans.push(Span {
            line: self.area.line + line,
            at: self.area.from + at,
            to: self.area.to,
            text: text.to_owned(),
            ink,
            act,
        });
        at + text.chars().map(columns).sum::<usize>()
    }

    /// Words over as many lines as they take. The line behind them.
    fn words(&mut self, mut line: usize, text: &str, ink: u32) -> usize {
        let most = (self.area.to - self.area.from).saturating_sub(2).max(1);
        let mut at = 1;
        for word in text.split(' ') {
            let wide: usize = word.chars().map(columns).sum();
            if at > 1 && at + wide > most {
                (line, at) = (line + 1, 1);
            }
            at = self.put(line, at, word, ink, None) + 1;
        }
        line + 1
    }

    /// The words in the page's area, which goes to this window pixel, for a page that there is none of.
    fn page(&mut self, page: &Page, right: u32) {
        /// How wide the words are at the most, and how far they are from the edges of a narrower area.
        const WIDTH: f32 = 600.0;
        const APART: f32 = 24.0;
        let (title, said) = match page {
            Page::None | Page::Runs => return,
            Page::Crashed => (
                "This page stopped",
                "The process that ran it ended. Reload to try again.".to_owned(),
            ),
            Page::Other(kind) => (
                "",
                format!("A document of the type {kind} is not shown yet."),
            ),
            // Chrome's words for a refused connection.
            Page::Failed(why) => ("This site can\u{2019}t be reached", why.clone()),
        };
        let scale = self.grid.scale as f32;
        let whole = right as f32;
        let room = (whole - 2.0 * APART * scale).clamp(1.0, WIDTH * scale);
        let left = ((whole - room) / 2.0).round();
        let mut baseline = self.grid.top as f32 + 96.0 * scale;
        for (text, size, high, ink) in [(title, 24.0, 32.0, INK), (&said, 15.0, 24.0, MUTED)] {
            let own = plain(size * scale);
            for line in own.lines(text, room) {
                self.sheet.text(own, [left, baseline.round()], &line, ink);
                baseline += high * scale;
            }
            baseline += 8.0 * scale;
        }
    }

    /// A button, and the gap behind it.
    fn button(&mut self, line: usize, at: usize, word: &str, ink: u32, act: Act) -> usize {
        self.put(line, at, &format!("[{word}]"), ink, Some(act)) + 1
    }

    /// A text that the person edits, with the caret between its halves.
    fn edited(&mut self, line: usize, at: usize, (before, after): (&str, &str)) -> usize {
        let at = self.put(line, at, before, INK, None);
        let at = self.put(line, at, "|", BLUE, None);
        self.put(line, at, after, INK, None)
    }

    fn tabs(&mut self, panel: &PanelState) {
        let mut at = 1;
        for ((tab, name), (held, passed)) in TABS.iter().zip(panel.counts) {
            let count = match panel.filter.is_empty() {
                true => held.to_string(),
                false => format!("{passed}/{held}"),
            };
            // What was proven, and unbuilt code everything beside it rests on, stand in red on every tab.
            let ink = match tab {
                Tab::Findings | Tab::Gaps if held > 0 => RED,
                _ if *tab == panel.tab => INK,
                _ => MUTED,
            };
            let text = format!("{name} {count}");
            if *tab == panel.tab {
                let to = self.put(0, at, &format!("[{text}]"), ink, None);
                at = to + 1;
            } else {
                let act = Act::Panel(PanelIntent::Tab(*tab));
                at = self.put(0, at, &format!(" {text} "), ink, Some(act)) + 1;
            }
        }
        let run = match panel.solver {
            Solver::Running => "the solver works",
            Solver::Done => "the solver is done",
            Solver::Stopped => "the solver stopped",
            Solver::Paused => "the solver is paused",
            Solver::Full => "solver out of memory",
        };
        self.put(0, at + 2, run, MUTED, None);
    }

    fn list(&mut self, panel: &PanelState) {
        let at = self.put(1, 1, "Filter: ", MUTED, None);
        self.acts(1, Act::Panel(PanelIntent::Filter));
        match &panel.typing {
            Some((before, after)) => self.edited(1, at, (before, after)),
            None if panel.filter.is_empty() => {
                let what = "an address, a field, a value, a source";
                self.put(1, at, what, FAINT, None)
            }
            None => self.put(1, at, &panel.filter, INK, None),
        };
        let mut at = 1;
        let mut chip = |word: &str, ink, intent| {
            at = self.button(2, at, word, ink, Act::Panel(intent));
        };
        if !panel.filter.is_empty() {
            chip("clear", BLUE, PanelIntent::FilterClear);
        }
        if let Some(only) = panel.attacker {
            let ink = if only { BROWN } else { MUTED };
            chip("attacker", ink, PanelIntent::Attacker);
        }
        if let Some(sort) = panel.sort {
            let word = match sort {
                Sort::Address => "by address",
                Sort::Learned => "as found",
            };
            chip(word, MUTED, PanelIntent::Sort);
        }
        for (slot, row) in panel.rows.iter().enumerate() {
            let line = HEAD + slot * ROW;
            self.row(line, row);
            for line in line..line + ROW {
                self.acts(line, Act::Panel(PanelIntent::Row(slot)));
                if panel.selected == Some(slot) {
                    self.ground(line, CHOSEN);
                }
            }
        }
        if panel.total == 0 {
            self.words(HEAD, &empty(panel), MUTED);
        }
    }

    fn row(&mut self, line: usize, row: &RowView) {
        let ink = match row.tone {
            RowTone::Plain | RowTone::Heading => INK,
            RowTone::Proven => RED,
            RowTone::Attacker => BROWN,
        };
        if row.tone == RowTone::Heading {
            self.ground(line, BAR);
            self.ground(line + 1, BAR);
        }
        let at = match row.lead.is_empty() {
            true => 1,
            false => LEAD,
        };
        self.put(line, 1, &row.lead, MUTED, None);
        self.put(line, at, &row.main, ink, None);
        self.put(line + 1, at, &row.sub, MUTED, None);
    }

    fn detail(&mut self, panel: &PanelState) {
        let detail = panel.detail.as_ref().expect("a detail is shown");
        let back = match detail.form {
            true => "Request",
            false => {
                let mut tabs = TABS.iter();
                let of = tabs.find(|(tab, _)| *tab == panel.tab);
                of.expect("TABS lists every tab").1
            }
        };
        let list = Act::Panel(PanelIntent::List);
        let at = self.button(1, 1, &format!("< {back}"), BLUE, list);
        let gone = match detail.gone {
            true => " (no longer in the store)",
            false => "",
        };
        self.put(1, at, &format!("{}{gone}", detail.title), INK, None);
        let mut at = 1;
        let mut button = |word: &str, intent| {
            at = self.button(2, at, word, BLUE, Act::Panel(intent));
        };
        if let Some(word) = detail.send {
            button(word, PanelIntent::Send);
        }
        if detail.grant.is_some() && !detail.gone {
            button("Grant...", PanelIntent::Grant);
        }
        if detail.open {
            button("Open it", PanelIntent::Open);
        }
        for (form, word) in COPY_FORMS {
            if detail.copies.contains(&form) {
                button(&format!("Copy {word}"), PanelIntent::Copy(form));
            }
        }
        self.put(2, at, &detail.said, GREEN, None);
        for (k, of) in detail.lines.iter().enumerate() {
            let line = HEAD + k;
            if of.act.is_some() || matches!(of.tone, Tone::Input | Tone::Editing) {
                self.acts(line, Act::Panel(PanelIntent::Line(k)));
            }
            if of.heading {
                self.put(line, 1, &of.label, BLUE, None);
                continue;
            }
            let ink = match of.tone {
                Tone::Plain => INK,
                Tone::Attacker => BROWN,
                Tone::Unknown => MUTED,
                Tone::Input | Tone::Editing | Tone::Link => BLUE,
            };
            if of.tone == Tone::Editing {
                self.ground(line, CHOSEN);
            }
            self.put(line, 1, &of.label, MUTED, None);
            self.put(line, 1 + LABEL_COLUMNS + LABEL_GAP, &of.value, ink, None);
        }
    }

    fn foot(&mut self, panel: &PanelState) {
        let (first, shown, total, unit) = match &panel.detail {
            Some(detail) => (detail.first, detail.lines.len(), detail.total, "lines"),
            None => (panel.first, panel.rows.len(), panel.total, "rows"),
        };
        if total == 0 {
            return;
        }
        let line = self.last_line();
        let ink = |can: bool| if can { INK } else { FAINT };
        let up = Act::Panel(PanelIntent::PageUp);
        let down = Act::Panel(PanelIntent::PageDown);
        let at = self.button(line, 1, "up", ink(first > 0), up);
        let at = self.button(line, at, "down", ink(first + shown < total), down);
        let range = format!("{unit} {} to {} of {total}", first + 1, first + shown);
        self.put(line, at, &range, MUTED, None);
    }

    /// What the person's act at this window pixel asks.
    pub fn at(&self, (x, y): (f64, f64)) -> Option<Act> {
        if x < 0.0 || y < 0.0 {
            return None;
        }
        let holds = |area: &Rect| {
            (f64::from(area.left)..f64::from(area.right)).contains(&x)
                && (f64::from(area.top)..f64::from(area.bottom)).contains(&y)
        };
        let below = y - f64::from(self.grid.top);
        if below < 0.0 {
            let on = self.bar.iter().rfind(|(area, _)| holds(area));
            return on.map(|(_, act)| *act);
        }
        let (width, height) = self.grid.cell;
        let (column, line) = (
            x as usize / width as usize,
            below as usize / height as usize,
        );
        let holds = |span: &&Span| {
            let to = span.at + span.text.chars().map(columns).sum::<usize>();
            let to = to.min(span.to);
            span.line == line && (span.at..to).contains(&column) && span.act.is_some()
        };
        let is_on = |area: &Area| area.line == line && (area.from..area.to).contains(&column);
        let whole = self.whole.iter().find(|(area, _)| is_on(area));
        let span = self.spans.iter().find(holds).and_then(|span| span.act);
        span.or(whole.map(|(_, act)| *act))
    }

    /// How far the pointer is from the panel's edge, in window pixels, where it can take hold of it.
    pub fn edge_at(&self, (x, y): (f64, f64)) -> Option<f64> {
        /// How near it has to be, in logical pixels.
        const NEAR: f64 = 4.0;
        let from = x - f64::from(self.grid.edge());
        let is_below = y >= f64::from(self.grid.top);
        let is_near = from.abs() <= NEAR * self.grid.scale;
        (self.is_panel_open && is_below && is_near).then_some(from)
    }

    /// The panel as shapes: its grounds, its edge and its texts.
    fn lay_cells(&mut self, width: u32) {
        let grid = self.grid;
        let (cell, high) = grid.cell;
        let side = |of: u32| of as f32;
        let is_seen = |line: usize| line < grid.lines;
        for (area, ground) in self.grounds.iter().filter(|(area, _)| is_seen(area.line)) {
            let top = grid.line_top(area.line);
            let area = Rect {
                left: side(grid.edge()),
                top: side(top),
                right: side(width),
                bottom: side(top + high),
            };
            self.sheet.fill(area, *ground);
        }
        for span in self.spans.iter().filter(|span| is_seen(span.line)) {
            let mut at = span.at;
            let shown = span.text.chars().take_while(|c| {
                at += columns(*c);
                at <= span.to
            });
            let shown: String = shown.collect();
            let top = grid.line_top(span.line);
            let baseline = grid.own.baseline(side(top), side(top + high));
            let place = [side(span.at as u32 * cell), baseline];
            self.sheet.cells(grid.own, place, cell, &shown, span.ink);
        }
        let edge = Rect {
            left: side(grid.edge()),
            top: side(grid.top),
            right: side(grid.edge() + grid.edge),
            bottom: side(grid.line_top(grid.lines + 1)),
        };
        self.sheet.fill(edge, FAINT);
    }

    /// Draws it over a window's pixels, `width` to a row.
    pub fn paint(&self, target: &mut [u32], width: u32, height: u32) {
        let mut drawn = self.drawn.borrow_mut();
        let made = drawn.take().filter(|(size, _)| *size == [width, height]);
        let (size, pixels) = made.unwrap_or_else(|| {
            let mut pixels = vec![PAPER; target.len()];
            let side = |of: u32| i32::try_from(of).expect("a window's side");
            let whole = Pixels {
                left: 0,
                top: 0,
                right: side(width),
                bottom: side(height),
            };
            self.sheet.draw(&mut pixels, width, whole);
            ([width, height], pixels)
        });
        target.copy_from_slice(&pixels);
        *drawn = Some((size, pixels));
    }
}

/// What a list without a row says: whether the solver is still looking, never that the page is safe.
fn empty(panel: &PanelState) -> String {
    if !panel.filter.is_empty() {
        return format!("Nothing here holds \"{}\".", panel.filter);
    }
    let said = match (panel.tab, panel.solver) {
        (Tab::Findings, Solver::Running) => "Nothing proven yet. The solver is still looking.",
        (Tab::Api, Solver::Running) => "No request found yet. The solver is still looking.",
        (Tab::Findings | Tab::Api, Solver::Stopped) => {
            "The solver's engine ended before it was done, so this says nothing about the page. Reload to try again."
        }
        (Tab::Findings | Tab::Api, Solver::Paused) => {
            "The solver gave its memory back before it was done, so this says nothing about the page. Reload to go on."
        }
        (Tab::Findings, Solver::Full) => {
            "The solver ran out of memory before it had run everything it could reach, and had proved nothing. That does not make the page safe."
        }
        (Tab::Api, Solver::Full) => {
            "The solver ran out of memory before it had run everything it could reach, and had found no request."
        }
        (Tab::Findings, Solver::Done) => {
            "The solver has run everything it could reach and proved nothing. That does not make the page safe."
        }
        (Tab::Api, Solver::Done) => {
            "The solver has run everything it could reach and found no request."
        }
        (Tab::NotSent, _) => {
            "No request has been held back. One the solver would send where you have not allowed it is listed here."
        }
        (Tab::Gaps, _) => {
            "No run has met a part of the browser that is not built. One that does is listed here, since what came after rests on it."
        }
    };
    said.to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::panel_state::{Heading, RowRef, Section, Site};

    fn shown(rows: usize) -> Shown {
        let row = |k: usize| RowView {
            key: RowRef::Section(Heading {
                section: Section::Requests,
                site: Site::Own,
            }),
            lead: "GET".to_owned(),
            main: format!("/caf\u{e9}/{k}"),
            sub: "sent by this page \u{B7} 200".to_owned(),
            tone: RowTone::Plain,
        };
        Shown {
            address: "https://a.test/".to_owned(),
            title: "caf\u{e9}".to_owned(),
            editing: None,
            loading: false,
            can_back: false,
            can_forward: false,
            page: Page::Runs,
            refused: None,
            is_panel_open: true,
            panel: PanelState::of(Tab::Api, (0..rows).map(row).collect()),
        }
    }

    /// The middle of a cell of the panel.
    fn middle(grid: Grid, column: usize, line: usize) -> (f64, f64) {
        let (width, height) = grid.cell();
        let at = |n: usize, size: u32| (n as f64 + 0.5) * f64::from(size);
        let down = f64::from(grid.top) + at(line, height);
        (at(grid.panel + column, width), down)
    }

    /// An act on a row, on a button and on the address asks what stands there, and the page's area nothing.
    #[test]
    fn an_act_finds_what_it_is_on() {
        let grid = Grid::of(1200, 800, 1.0, None);
        let screen = Screen::of(&shown(2), grid, 1200);
        let bar = |x: f64| screen.at((x, 58.0));
        assert_eq!(
            (bar(20.0), bar(300.0)),
            (Some(Act::Back), Some(Act::Address))
        );
        assert_eq!(
            (bar(1150.0), screen.at((20.0, 20.0))),
            (Some(Act::TogglePanel), None)
        );
        let row = |k| Some(Act::Panel(PanelIntent::Row(k)));
        let panel = |column, line| screen.at(middle(grid, column, line));
        assert_eq!((panel(50, HEAD), panel(3, HEAD + 1)), (row(0), row(0)));
        assert_eq!(panel(3, HEAD + 2), row(1));
        assert_eq!((panel(3, HEAD + 4), screen.at((40.0, 300.0))), (None, None));
        let findings = Act::Panel(PanelIntent::Tab(Tab::Findings));
        assert_eq!(panel(3, 0), Some(findings));
        assert_eq!(screen.at((-1.0, 5.0)), None);
        let closed = Shown {
            is_panel_open: false,
            ..shown(2)
        };
        let closed = Screen::of(&closed, grid, 1200);
        assert_eq!(closed.at(middle(grid, 3, HEAD)), None);
    }

    /// The panel's edge is where the panel begins, and is taken hold of below the toolbar alone.
    #[test]
    fn the_panel_has_an_edge() {
        let grid = Grid::of(1200, 800, 1.0, Some(480.0));
        assert_eq!((grid.columns, grid.panel), (150, 91));
        let screen = Screen::of(&shown(2), grid, 1200);
        let edge = f64::from(grid.edge());
        assert_eq!(screen.edge_at((edge + 1.0, 300.0)), Some(1.0));
        assert_eq!(screen.edge_at((edge + 1.0, 30.0)), None);
        assert_eq!(screen.edge_at((edge + 30.0, 300.0)), None);
        assert_eq!(panel_width(1200.0, Some(5.0)), LEAST_WIDTH);
        assert_eq!(panel_width(1200.0, Some(5000.0)), 1200.0 - LEAST_WIDTH);
        assert_eq!(panel_width(400.0, None), 200.0);
    }

    /// A window of any size and scale is painted, and what was painted for another size is not shown.
    #[test]
    fn a_window_of_any_size_is_painted() {
        for (width, height, scale) in [
            (1200, 800, 1.0),
            (1200, 800, 1.5),
            (90, 40, 1.0),
            (3, 1, 2.0),
        ] {
            let grid = Grid::of(width, height, scale, None);
            let mut shown = shown(3);
            shown.editing = Some(TextEdit::of("https://b.test/"));
            shown.panel.selected = Some(1);
            let screen = Screen::of(&shown, grid, width);
            for height in [height, height + 7] {
                let mut target = vec![0; (width * height) as usize];
                screen.paint(&mut target, width, height);
                assert!(!target.contains(&0), "{width}x{height}");
            }
        }
    }

    #[test]
    fn an_empty_list_never_says_that_a_page_is_safe() {
        let mut panel = PanelState::of(Tab::Findings, Vec::new());
        panel.solver = Solver::Done;
        assert!(empty(&panel).contains("does not make the page safe"));
        panel.filter = "a".to_owned();
        assert_eq!(empty(&panel), "Nothing here holds \"a\".");
    }
}
