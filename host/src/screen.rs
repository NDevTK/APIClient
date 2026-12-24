//! What the window shows, as lines of text in the zone's own bitmap font: the address, and the solver panel's state under it. It
//! is laid out in cells of one glyph each, and a part of it that the person can act on keeps what an act on it asks.
//!
//! Residual. Not covered: the page itself, which the renderer does not draw yet. The next diff that has its pixels gives them
//! the area beside the panel. Absence shows as a window that holds only what the solver found.

use crate::bitmap_font::{self, COLUMNS, ROWS};
use crate::panel_state::{
    PanelIntent, PanelState, ROW, Room, RowTone, RowView, Solver, Sort, TABS, Tab,
};
use crate::record_detail::{COPY_FORMS, LABEL_COLUMNS, LABEL_GAP, Tone, columns};
use crate::text_edit::TextEdit;

/// What the window shows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Shown {
    /// The address of the page before the person, or of the one that loads.
    pub address: String,
    /// The address as the person edits it; None while they do not.
    pub editing: Option<TextEdit>,
    pub loading: bool,
    pub can_back: bool,
    pub can_forward: bool,
    /// Why the address that was asked for shows no page.
    pub failed: Option<String>,
    pub panel: PanelState,
}

/// What a part of the window asks when the person acts on it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Act {
    Back,
    Forward,
    Reload,
    Stop,
    Address,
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

/// The lines of the window that are not the list's or the detail's: the address, the tabs, the filter or the detail's title,
/// what can be done with the detail, and the foot.
const HEAD: usize = 4;
const FOOT: usize = 1;
/// The columns before a row's text, which hold the method.
const LEAD: usize = 9;

/// The cells of a window.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Grid {
    /// Window pixels to one of the font's.
    px: u32,
    pub columns: usize,
    pub lines: usize,
}

impl Grid {
    /// Of a window `width` by `height` pixels, `scale` of them to a logical pixel.
    pub fn of(width: u32, height: u32, scale: f64) -> Grid {
        let px = ((2.0 * scale).round() as u32).max(1);
        Grid {
            px,
            columns: (width / ((COLUMNS + 1) * px)) as usize,
            lines: (height / ((ROWS + 3) * px)) as usize,
        }
    }

    /// The room that the panel's list or detail has.
    pub fn room(self) -> Room {
        Room::of(self.columns, self.lines.saturating_sub(HEAD + FOOT))
    }

    /// The width and the height of a cell in window pixels.
    pub fn cell(self) -> (u32, u32) {
        ((COLUMNS + 1) * self.px, (ROWS + 3) * self.px)
    }
}

/// A run of text on a line.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Span {
    line: usize,
    at: usize,
    text: String,
    ink: u32,
    act: Option<Act>,
}

/// The window laid out.
pub struct Screen {
    grid: Grid,
    spans: Vec<Span>,
    /// The ground of a whole line, where it is not the paper's.
    grounds: Vec<(usize, u32)>,
    /// What an act anywhere on a line asks, where no run of it asks another.
    whole: Vec<(usize, Act)>,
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
            spans: Vec::new(),
            grounds: vec![(0, BAR), (grid.lines.saturating_sub(1), BAR)],
            whole: Vec::new(),
        };
        screen.toolbar(shown);
        screen.tabs(&shown.panel);
        match &shown.panel.detail {
            Some(_) => screen.detail(&shown.panel),
            None => screen.list(shown),
        }
        screen.foot(&shown.panel);
        screen
    }

    /// Text at a column of a line. The column behind it.
    fn put(&mut self, line: usize, at: usize, text: &str, ink: u32, act: Option<Act>) -> usize {
        self.spans.push(Span {
            line,
            at,
            text: text.to_owned(),
            ink,
            act,
        });
        at + text.chars().map(columns).sum::<usize>()
    }

    /// A button, and the gap behind it.
    fn button(&mut self, line: usize, at: usize, word: &str, ink: u32, act: Act) -> usize {
        self.put(line, at, &format!("[{word}]"), ink, Some(act)) + 1
    }

    fn toolbar(&mut self, shown: &Shown) {
        let ink = |can: bool| if can { INK } else { FAINT };
        let at = self.button(0, 1, "<", ink(shown.can_back), Act::Back);
        let at = self.button(0, at, ">", ink(shown.can_forward), Act::Forward);
        let at = match shown.loading {
            true => self.button(0, at, "stop", INK, Act::Stop),
            false => self.button(0, at, "reload", INK, Act::Reload),
        };
        self.whole.push((0, Act::Address));
        match &shown.editing {
            None => self.put(0, at, &shown.address, INK, None),
            Some(edit) if edit.all => self.put(0, at, &edit.text, BLUE, None),
            Some(edit) => self.edited(0, at, edit.halves()),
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
                let to = self.put(1, at, &format!("[{text}]"), ink, None);
                at = to + 1;
            } else {
                let act = Act::Panel(PanelIntent::Tab(*tab));
                at = self.put(1, at, &format!(" {text} "), ink, Some(act)) + 1;
            }
        }
        let run = match panel.solver {
            Solver::Running => "the solver works",
            Solver::Done => "the solver is done",
            Solver::Stopped => "the solver stopped: its engine ended",
            Solver::Paused => "the solver is paused: this machine needs the memory",
        };
        self.put(1, at + 2, run, MUTED, None);
    }

    fn list(&mut self, shown: &Shown) {
        let panel = &shown.panel;
        let at = self.put(2, 1, "Filter: ", MUTED, None);
        self.whole.push((2, Act::Panel(PanelIntent::Filter)));
        let at = match &panel.typing {
            Some((before, after)) => self.edited(2, at, (before, after)),
            None if panel.filter.is_empty() => {
                let what = "an address, a field, a value, a source";
                self.put(2, at, what, FAINT, None)
            }
            None => self.put(2, at, &panel.filter, INK, None),
        };
        let mut at = at + 2;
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
        if let Some(why) = &shown.failed {
            self.put(3, 1, &format!("No page: {why}"), RED, None);
        }
        for (slot, row) in panel.rows.iter().enumerate() {
            let line = HEAD + slot * ROW;
            self.row(line, row);
            for line in line..line + ROW {
                self.whole.push((line, Act::Panel(PanelIntent::Row(slot))));
                if panel.selected == Some(slot) {
                    self.grounds.push((line, CHOSEN));
                }
            }
        }
        if panel.total == 0 {
            self.put(HEAD, 1, &empty(panel), MUTED, None);
        }
    }

    fn row(&mut self, line: usize, row: &RowView) {
        let ink = match row.tone {
            RowTone::Plain | RowTone::Heading => INK,
            RowTone::Proven => RED,
            RowTone::Attacker => BROWN,
        };
        if row.tone == RowTone::Heading {
            self.grounds.push((line, BAR));
            self.grounds.push((line + 1, BAR));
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
        let at = self.button(2, 1, &format!("< {back}"), BLUE, list);
        let gone = match detail.gone {
            true => " (no longer in the store)",
            false => "",
        };
        self.put(2, at, &format!("{}{gone}", detail.title), INK, None);
        let mut at = 1;
        let mut button = |word: &str, intent| {
            at = self.button(3, at, word, BLUE, Act::Panel(intent));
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
        self.put(3, at, &detail.said, GREEN, None);
        for (k, of) in detail.lines.iter().enumerate() {
            let line = HEAD + k;
            if of.act.is_some() || matches!(of.tone, Tone::Input | Tone::Editing) {
                self.whole.push((line, Act::Panel(PanelIntent::Line(k))));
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
                self.grounds.push((line, CHOSEN));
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
        let line = self.grid.lines.saturating_sub(1);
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
            span.line == line && (span.at..to).contains(&column) && span.act.is_some()
        };
        let whole = self.whole.iter().find(|(of, _)| *of == line);
        let span = self.spans.iter().find(holds).and_then(|span| span.act);
        span.or(whole.map(|(_, act)| *act))
    }

    /// Draws it over a window's pixels, `width` to a row.
    pub fn paint(&self, target: &mut [u32], width: u32) {
        target.fill(PAPER);
        let (cell, height) = self.grid.cell();
        let px = self.grid.px;
        for (line, ground) in &self.grounds {
            let from = (*line * (height * width) as usize).min(target.len());
            let to = (from + (height * width) as usize).min(target.len());
            target[from..to].fill(*ground);
        }
        let whole = |span: &&Span| span.line < self.grid.lines;
        for span in self.spans.iter().filter(whole) {
            let y = span.line as u32 * height + px;
            let mut at = span.at;
            for c in span.text.chars() {
                let wide = columns(c);
                if at + wide > self.grid.columns {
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
            editing: None,
            loading: false,
            can_back: false,
            can_forward: false,
            failed: None,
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
        let grid = Grid::of(1200, 800, 1.0);
        let screen = Screen::of(&shown(2), grid);
        let at = |column, line| screen.at(middle(grid, column, line));
        assert_eq!(at(2, 0), Some(Act::Back));
        assert_eq!(at(60, 0), Some(Act::Address));
        let row = |k| Some(Act::Panel(PanelIntent::Row(k)));
        assert_eq!((at(50, HEAD), at(3, HEAD + 1)), (row(0), row(0)));
        assert_eq!(at(3, HEAD + 2), row(1));
        assert_eq!(at(3, HEAD + 4), None);
        assert_eq!(at(3, 1), Some(Act::Panel(PanelIntent::Tab(Tab::Findings))));
        assert_eq!(screen.at((-1.0, 5.0)), None);
    }

    /// A window of any size is painted, a character without a glyph too, and what lies beyond its edge is not.
    #[test]
    fn a_window_of_any_size_is_painted() {
        for (width, height) in [(1200, 800), (90, 40), (3, 1)] {
            let grid = Grid::of(width, height, 1.0);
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
