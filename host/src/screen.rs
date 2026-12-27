//! What the window shows, as lines of text in the zone's own bitmap font: the page's title, the toolbar, and below them the page's
//! area with the solver panel at its right. It is laid out in cells of one glyph each, and a part of it that the person can act on
//! keeps what an act on it asks.
//!
//! The page itself is drawn over its area (page_view.rs), so that here are only the words for a page that there is none of.

use crate::bitmap_font::{self, COLUMNS, ROWS};
use crate::page_view::Place;
use crate::panel_state::{
    PanelIntent, PanelState, ROW, Room, RowTone, RowView, Solver, Sort, TABS, Tab,
};
use crate::record_detail::{COPY_FORMS, LABEL_COLUMNS, LABEL_GAP, Tone, columns};
use crate::record_row::counted;
use crate::text_edit::TextEdit;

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

const PAPER: u32 = 0x00ff_ffff;
const BAR: u32 = 0x00f1_f3f4;
const CHOSEN: u32 = 0x00e8_f0fe;
const INK: u32 = 0x0020_2124;
const MUTED: u32 = 0x005f_6368;
const FAINT: u32 = 0x00bd_c1c6;
const BLUE: u32 = 0x001a_73e8;
const RED: u32 = 0x00b3_261e;
const BROWN: u32 = 0x008a_4b00;
const GREEN: u32 = 0x0018_8038;

/// The lines above the page's area and the panel: the title's and the toolbar's.
const BAND: usize = 2;
/// The lines of the panel that are not the list's or the detail's: the tabs, the filter or the detail's title, what can be done
/// with the detail, and the foot.
const HEAD: usize = 3;
const FOOT: usize = 1;
/// The columns before a row's text, which hold the method.
const LEAD: usize = 9;

/// The width of the panel in logical pixels where the person gave it none, and the least that it or the page's area is given: the
/// panel's text is as wide as its cells, so it needs more than a document's would.
const PANEL_WIDTH: f64 = 840.0;
const LEAST_WIDTH: f64 = 320.0;

/// The width that the panel has in a window `window` logical pixels wide where the person gave it `wanted`: it leaves the page's
/// area as little as the panel itself can be given, or half of a window too narrow for both.
pub fn panel_width(window: f64, wanted: Option<f64>) -> f64 {
    let most = (window - LEAST_WIDTH).max(window / 2.0).max(1.0);
    let wanted = wanted.unwrap_or(PANEL_WIDTH);
    wanted.clamp(LEAST_WIDTH.min(most), most)
}

/// The cells of a window.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Grid {
    /// Window pixels to one of the font's.
    px: u32,
    pub columns: usize,
    pub lines: usize,
    /// The first column of the panel, which stands behind the one of its edge.
    panel: usize,
}

impl Grid {
    /// Of a window `width` by `height` pixels, `scale` of them to a logical pixel, whose panel the person gave this width.
    pub fn of(width: u32, height: u32, scale: f64, wanted: Option<f64>) -> Grid {
        let px = ((2.0 * scale).round() as u32).max(1);
        let cell = (COLUMNS + 1) * px;
        let panel = panel_width(f64::from(width) / scale, wanted) * scale;
        let columns = (width / cell) as usize;
        let left = (f64::from(width) - panel) / f64::from(cell);
        Grid {
            px,
            columns,
            lines: (height / ((ROWS + 3) * px)) as usize,
            panel: (left.max(0.0) as usize + 1).min(columns),
        }
    }

    /// The room that the panel's list or detail has.
    pub fn room(self) -> Room {
        let lines = self.lines.saturating_sub(BAND + HEAD + FOOT);
        Room::of(self.columns - self.panel, lines)
    }

    /// The width and the height of a cell in window pixels.
    pub fn cell(self) -> (u32, u32) {
        ((COLUMNS + 1) * self.px, (ROWS + 3) * self.px)
    }

    /// The window pixel at which the panel's edge stands.
    fn edge(self) -> u32 {
        (self.panel as u32 * self.cell().0).saturating_sub(self.px)
    }

    /// The page's area of a window `width` by `height` pixels.
    pub fn page(self, width: u32, height: u32, is_panel_open: bool) -> Place {
        let top = (BAND as u32 * self.cell().1).min(height);
        let right = if is_panel_open { self.edge() } else { width };
        Place {
            left: 0,
            top,
            width: right.min(width),
            height: height - top,
        }
    }

    fn whole(self) -> Area {
        Area {
            line: 0,
            from: 0,
            to: self.columns,
        }
    }
}

/// A part of the window that text is laid out in, by its own lines and columns.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Area {
    /// The window's line that is its first, and its columns.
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
}

/// A character as the font draws it. One that it has no glyph for is a hollow box, as a browser draws one that no font has.
fn glyph(c: char) -> Option<char> {
    Some(match c {
        ' '..='~' => c,
        '\u{B7}' => '-',
        '\u{2013}' | '\u{2014}' | '\u{2212}' => '-',
        '\u{2018}' | '\u{2019}' => '\'',
        '\u{201C}' | '\u{201D}' => '"',
        '\u{2190}' => '<',
        '\u{2192}' => '>',
        '\u{2026}' => '~',
        '\u{25BE}' => 'v',
        '\u{25B8}' => '>',
        _ => return None,
    })
}

impl Screen {
    pub fn of(shown: &Shown, grid: Grid) -> Screen {
        let mut screen = Screen {
            grid,
            area: grid.whole(),
            spans: Vec::new(),
            grounds: Vec::new(),
            whole: Vec::new(),
            is_panel_open: shown.is_panel_open,
        };
        screen.strip(shown);
        screen.toolbar(shown);
        screen.area = Area {
            line: BAND,
            to: match shown.is_panel_open {
                true => grid.panel.saturating_sub(1),
                false => grid.columns,
            },
            from: 0,
        };
        screen.page(&shown.page);
        if shown.is_panel_open {
            screen.area = Area {
                line: BAND,
                from: grid.panel,
                to: grid.columns,
            };
            screen.panel(&shown.panel);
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

    /// The page's title, or its address where it has none, with a mark while a document is on its way.
    fn strip(&mut self, shown: &Shown) {
        self.ground(0, CHOSEN);
        let mark = if shown.loading { "~" } else { "" };
        let title = match shown.title.trim() {
            "" => &shown.address,
            title => title,
        };
        let at = self.put(0, 1, mark, BLUE, None);
        self.put(0, at.max(2) + 1, title, INK, None);
    }

    fn page(&mut self, page: &Page) {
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
        let line = match title {
            "" => 1,
            title => self.words(1, title, RED) + 1,
        };
        self.words(line, &said, MUTED);
    }

    /// A button, and the gap behind it.
    fn button(&mut self, line: usize, at: usize, word: &str, ink: u32, act: Act) -> usize {
        self.put(line, at, &format!("[{word}]"), ink, Some(act)) + 1
    }

    fn toolbar(&mut self, shown: &Shown) {
        self.ground(1, BAR);
        let ink = |can: bool| if can { INK } else { FAINT };
        // What the solver has, beside the address on every page: the panel says the rest.
        let [findings, requests, ..] = shown.panel.counts.map(|(held, _)| held);
        let word = format!(
            "[{findings} proven, {}]",
            counted(requests as u64, "request")
        );
        let found = if findings > 0 { RED } else { BLUE };
        let right = self.area.to.saturating_sub(word.chars().count() + 1);
        self.put(1, right, &word, found, Some(Act::TogglePanel));
        self.area.to = right.saturating_sub(1);
        self.acts(1, Act::Address);
        let at = self.button(1, 1, "<", ink(shown.can_back), Act::Back);
        let at = self.button(1, at, ">", ink(shown.can_forward), Act::Forward);
        let at = match shown.loading {
            true => self.button(1, at, "stop", INK, Act::Stop),
            false => self.button(1, at, "reload", INK, Act::Reload),
        };
        match &shown.editing {
            None => {
                let at = self.put(1, at, &shown.address, INK, None);
                let why = shown.refused.as_deref().unwrap_or_default();
                self.put(1, at + 2, why, RED, None)
            }
            Some(edit) if edit.all => self.put(1, at, &edit.text, BLUE, None),
            Some(edit) => self.edited(1, at, edit.halves()),
        };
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
        let (width, height) = self.grid.cell();
        let (column, line) = (x as usize / width as usize, y as usize / height as usize);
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
        /// How near it has to be, in the font's pixels.
        const NEAR: u32 = 2;
        let from = x - f64::from(self.grid.edge());
        let is_below = y >= f64::from(BAND as u32 * self.grid.cell().1);
        let is_near = from.abs() <= f64::from(NEAR * self.grid.px);
        (self.is_panel_open && is_below && is_near).then_some(from)
    }

    /// Draws it over a window's pixels, `width` to a row.
    pub fn paint(&self, target: &mut [u32], width: u32) {
        target.fill(PAPER);
        let (cell, height) = self.grid.cell();
        let px = self.grid.px;
        let shown = self
            .grounds
            .iter()
            .filter(|(area, _)| area.line < self.grid.lines);
        for (area, ground) in shown {
            // The last column's goes on to the window's edge, where a part of a cell is left.
            let to = match area.to == self.grid.columns {
                true => width,
                false => area.to as u32 * cell,
            };
            for y in area.line as u32 * height..(area.line as u32 + 1) * height {
                let row = (y * width) as usize;
                target[row + (area.from as u32 * cell) as usize..row + to as usize].fill(*ground);
            }
        }
        if self.is_panel_open {
            let from = (BAND as u32 * height * width) as usize;
            for row in target
                .chunks_exact_mut(width as usize)
                .skip(from / width as usize)
            {
                for x in self.grid.edge()..self.grid.edge() + px {
                    if let Some(pixel) = row.get_mut(x as usize) {
                        *pixel = FAINT;
                    }
                }
            }
        }
        let whole = |span: &&Span| span.line < self.grid.lines;
        for span in self.spans.iter().filter(whole) {
            let y = span.line as u32 * height + px;
            let mut at = span.at;
            for c in span.text.chars() {
                let wide = columns(c);
                if at + wide > span.to {
                    break;
                }
                let x = at as u32 * cell;
                match glyph(c) {
                    Some(c) => {
                        let text = c.encode_utf8(&mut [0; 4]).to_owned();
                        bitmap_font::draw(target, width, x, y, px, span.ink, &text);
                    }
                    None => hollow(target, width, (x, y), wide as u32 * cell - px, px, span.ink),
                }
                at += wide;
            }
        }
    }
}

/// A hollow box of the font's height.
fn hollow(target: &mut [u32], width: u32, (x, y): (u32, u32), wide: u32, px: u32, ink: u32) {
    let tall = (ROWS - 1) * px;
    for row in 0..tall {
        for column in 0..wide {
            let edge = row < px || column < px || row >= tall - px || column >= wide - px;
            let at = ((y + row) * width + x + column) as usize;
            if edge && at < target.len() {
                target[at] = ink;
            }
        }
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

    fn middle(grid: Grid, column: usize, line: usize) -> (f64, f64) {
        let (width, height) = grid.cell();
        let at = |n: usize, size: u32| (n as f64 + 0.5) * f64::from(size);
        (at(column, width), at(line, height))
    }

    /// An act on a row, on a button and on the address asks what stands there, and the page's area nothing.
    #[test]
    fn an_act_finds_what_it_is_on() {
        let grid = Grid::of(1200, 800, 1.0, None);
        let screen = Screen::of(&shown(2), grid);
        let at = |column, line| screen.at(middle(grid, column, line));
        assert_eq!((at(2, 1), at(60, 1)), (Some(Act::Back), Some(Act::Address)));
        assert_eq!(at(grid.columns - 4, 1), Some(Act::TogglePanel));
        let row = |k| Some(Act::Panel(PanelIntent::Row(k)));
        let panel = |column, line| at(grid.panel + column, BAND + line);
        assert_eq!((panel(50, HEAD), panel(3, HEAD + 1)), (row(0), row(0)));
        assert_eq!(panel(3, HEAD + 2), row(1));
        assert_eq!((panel(3, HEAD + 4), at(3, BAND + HEAD)), (None, None));
        let findings = Act::Panel(PanelIntent::Tab(Tab::Findings));
        assert_eq!(panel(3, 0), Some(findings));
        assert_eq!(screen.at((-1.0, 5.0)), None);
        let closed = Shown {
            is_panel_open: false,
            ..shown(2)
        };
        let closed = Screen::of(&closed, grid);
        assert_eq!(closed.at(middle(grid, grid.panel + 3, BAND + HEAD)), None);
    }

    /// The panel's edge is where the panel begins, and is taken hold of below the toolbar alone.
    #[test]
    fn the_panel_has_an_edge() {
        let grid = Grid::of(1200, 800, 1.0, Some(480.0));
        assert_eq!((grid.columns, grid.panel), (100, 61));
        let screen = Screen::of(&shown(2), grid);
        let edge = f64::from(grid.edge());
        assert_eq!(screen.edge_at((edge + 1.0, 300.0)), Some(1.0));
        assert_eq!(screen.edge_at((edge + 1.0, 30.0)), None);
        assert_eq!(screen.edge_at((edge + 30.0, 300.0)), None);
        assert_eq!(panel_width(1200.0, Some(5.0)), LEAST_WIDTH);
        assert_eq!(panel_width(1200.0, Some(5000.0)), 1200.0 - LEAST_WIDTH);
        assert_eq!(panel_width(400.0, None), 200.0);
    }

    /// A window of any size is painted, a character without a glyph too, and what lies beyond its edge is not.
    #[test]
    fn a_window_of_any_size_is_painted() {
        for (width, height) in [(1200, 800), (90, 40), (3, 1)] {
            let grid = Grid::of(width, height, 1.0, None);
            let mut shown = shown(3);
            shown.editing = Some(TextEdit::of("https://b.test/"));
            shown.panel.selected = Some(1);
            let mut target = vec![0; (width * height) as usize];
            Screen::of(&shown, grid).paint(&mut target, width);
            assert!(!target.contains(&0), "{width}x{height}");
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
