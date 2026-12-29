//! HTML §8.9.1 Simple dialogs, as the window shows them: what a page says stands as text in a box of the zone's own, below a line that says
//! whose it is, over the page's area and the edge of the toolbar, where no page can draw. What becomes of one is that of Chromium's
//! TabModalDialogManager (components/javascript_dialogs/tab_modal_dialog_manager.cc, 159.0.8154.112), measured in Chrome 159: a frame of
//! another origin may ask too, a later dialog takes the place of the one that stands, and none offers to keep a page from asking again.
//!
//! Residual. Not covered: a text longer than the page's area, whose end is not seen. The next diff builds: the text as a document of its own that
//! turns, as Chrome's scrolls. Absence shows as: a long alert that ends with three dots.

use crate::permission_store::PermittedOrigin;
use std::time::{Duration, Instant};

use apiclient_messages::visit::{Dialog, Permission, Permitted};
use apiclient_net_stack::base::auth::AuthChallengeInfo;
use apiclient_zone::request_referrer::url_potentially_trustworthy;
use fetch_metadata::Origin;
use raster::path::{Area, Rect};

use crate::confirmation::PROTECTION;
use crate::edit_line::{self, EditLine};
use crate::fetch::{FetchId, serialized_origin};
use crate::file_chooser::PAGE;
use crate::lettering::{self, Sheet, Type, plain};
use crate::own_text::{Found, OwnTexts, Writer};
use crate::page_view::Place;
use crate::screen::{BLUE, CHOSEN, FAINT, INK, MUTED, PAPER};
use crate::solving::{PageId, Root};
use crate::text_edit::TextEdit;

/// What the window shows of one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Shown {
    pub title: String,
    pub said: String,
    /// What stands on the button that the page or the person waits for, and on another that says no, where there is one.
    pub ok: &'static str,
    pub cancel: Option<&'static str>,
    /// It has a cross that says neither, and the button that Tab has chosen, or the cross. Enter alone does nothing then.
    pub is_question: bool,
    pub on: Option<Part>,
    /// What the person writes into, and which of them has the keys.
    pub fields: Vec<Field>,
    pub at: usize,
    pub rows: Option<Rows>,
}

/// A list to choose from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Rows {
    pub all: Vec<Row>,
    /// The one that the keys are at, and the first that is seen.
    pub at: usize,
    pub first: usize,
    /// What the button beside the others says, where there is one.
    pub other: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Row {
    pub name: String,
    /// It stands at the right end.
    pub note: String,
    pub is_dir: bool,
    /// Whether it is marked, where several may be.
    pub mark: Option<bool>,
}

#[derive(Clone, PartialEq, Eq)]
pub struct Field {
    /// It stands before it, or is empty.
    pub label: &'static str,
    pub edit: TextEdit,
    /// It is seen as so many dots.
    pub is_secret: bool,
}

impl Field {
    pub fn plain(edit: TextEdit) -> Field {
        Field {
            label: "",
            edit,
            is_secret: false,
        }
    }
}

/// Without what the person wrote, which no log has.
impl std::fmt::Debug for Field {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Field({:?})", self.label)
    }
}

/// Who asks the person.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum By {
    Page(Asker),
    /// The zone, whether the page may be left: see `page_leave`.
    Leave,
    /// The zone, whether a form is sent once more: see `sends_again`.
    Resend,
    /// The person themselves, who look at what they allowed a site: see `of_site`.
    Site,
    /// A server or a proxy, for credentials.
    SignIn(SignIn),
    /// A control of a page, for files: see `file_chooser`.
    Files(Asker),
    /// A document, for what its page's site may not have by itself: see `permission_store`.
    Permission(Asker, Permission),
    /// The zone, whether the person waits for a page that does not answer: see `solving::silent`.
    Silent(PageId),
}

/// What waits for credentials.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SignIn {
    Server(FetchId),
    /// A tunnel through a proxy, by the number of its connect job.
    Proxy(u64),
}

impl By {
    /// The script that waits, where one does.
    pub fn asker(self) -> Option<Asker> {
        match self {
            By::Page(asker) => Some(asker),
            By::Leave
            | By::Resend
            | By::Site
            | By::SignIn(_)
            | By::Files(_)
            | By::Silent(_)
            | By::Permission(..) => None,
        }
    }
}

pub const CANCEL: &str = "Cancel";

/// Asks the person whether a site may have something. `origin`: that of the page before them, whose the answer is, whatever frame of it asks. It
/// stands in the text, which turns, so that all of it is seen however long it is.
pub fn asks_for(what: Permission, origin: &PermittedOrigin) -> Shown {
    Shown {
        title: match what {
            Permission::ClipboardRead => "Share the clipboard?".to_owned(),
        },
        said: match what {
            Permission::ClipboardRead => {
                format!("{origin} wants to see the text that you copied, now and later.")
            }
        },
        ok: "Allow",
        cancel: Some("Block"),
        is_question: true,
        on: None,
        fields: Vec::new(),
        at: 0,
        rows: None,
    }
}

/// The box over a page that does not answer, in the words of Chrome's (chrome/browser/ui/views/hung_renderer_view.cc). `frame`: the host of the
/// document in it that does not, where that is not its own, and the title of the page.
pub fn waits(frame: Option<(&str, &str)>) -> Shown {
    let mut said = "You can wait for it to become responsive or exit the page.".to_owned();
    if let Some((host, title)) = frame {
        said += &format!("\n{host}, in {title}.");
    }
    Shown {
        title: "Page Unresponsive".to_owned(),
        said,
        ok: "Wait",
        cancel: Some("Exit page"),
        is_question: false,
        on: None,
        fields: Vec::new(),
        at: 0,
        rows: None,
    }
}

/// What a site may have by the person's word, which they can take back.
pub fn of_site(origin: &PermittedOrigin, may_read: Permitted) -> Shown {
    let (said, ok, cancel) = match may_read {
        Permitted::Allowed => (
            "It may see the text that you copied.",
            "Ask again",
            Some("Close"),
        ),
        Permitted::Blocked => (
            "It may not see the text that you copied.",
            "Ask again",
            Some("Close"),
        ),
        Permitted::Asks => (
            "It has to ask you before it sees the text that you copied.",
            "Close",
            None,
        ),
    };
    Shown {
        title: "This site".to_owned(),
        said: format!("{origin}\n{said}"),
        ok,
        cancel,
        is_question: false,
        on: None,
        fields: Vec::new(),
        at: 0,
        rows: None,
    }
}

/// The box before a form is sent once more, in Chrome's words.
pub fn sends_again() -> Shown {
    Shown {
        title: "Confirm Form Resubmission".to_owned(),
        said: "The page that you're looking for used information that you entered. Returning to that page might cause any action you took to be repeated. Do you want to continue?".to_owned(),
        ok: "Continue",
        cancel: Some(CANCEL),
        is_question: false,
        on: None,
        fields: Vec::new(),
        at: 0,
        rows: None,
    }
}

/// A box that asks for credentials, in Chrome's words.
pub fn sign_in(info: &AuthChallengeInfo) -> Shown {
    let at = info.challenger.serialize();
    let mut said = match info.is_proxy {
        true => format!("The proxy {at} requires a username and password."),
        false => at.clone(),
    };
    if !url_potentially_trustworthy(&at) {
        said += "\nYour connection to this site is not private";
    }
    let field = |label, is_secret| Field {
        label,
        edit: TextEdit::default(),
        is_secret,
    };
    Shown {
        title: "Sign in".to_owned(),
        said,
        ok: "Sign in",
        cancel: Some(CANCEL),
        is_question: false,
        on: None,
        fields: vec![field("Username", false), field("Password", true)],
        at: 0,
        rows: None,
    }
}

/// A script that waits for the answer to one.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Asker {
    pub root: Root,
    pub number: u32,
}

/// One that stands over a tab's page.
pub struct PageDialog {
    pub shown: Shown,
    pub by: By,
    /// The script behind it goes on already.
    pub is_answered: bool,
    /// Writer the answer is, where it is kept.
    pub origin: Option<PermittedOrigin>,
    /// Since when it stands before the person.
    since: Option<Instant>,
}

impl Shown {
    /// Tab goes on among the buttons of a question, or back.
    pub fn turns(&mut self, is_back: bool) {
        let all = [Part::Button(false), Part::Button(true), Part::Cross];
        let at = self
            .on
            .and_then(|on| all.iter().position(|part| *part == on));
        let next = match (at, is_back) {
            (None, false) => 0,
            (None, true) => all.len() - 1,
            (Some(at), false) => (at + 1) % all.len(),
            (Some(at), true) => (at + all.len() - 1) % all.len(),
        };
        self.on = Some(all[next]);
    }
}

impl PageDialog {
    pub fn new(
        asker: Asker,
        title: String,
        (kind, said, first): (&Dialog, String, &str),
    ) -> PageDialog {
        let shown = Shown {
            title,
            said,
            ok: "OK",
            cancel: (*kind != Dialog::Alert).then_some(CANCEL),
            is_question: false,
            on: None,
            fields: match kind {
                Dialog::Prompt => vec![Field::plain(TextEdit::of_all(first))],
                Dialog::Alert | Dialog::Confirm => Vec::new(),
            },
            at: 0,
            rows: None,
        };
        PageDialog::of(shown, By::Page(asker))
    }

    pub fn of(shown: Shown, by: By) -> PageDialog {
        PageDialog {
            shown,
            by,
            is_answered: false,
            origin: None,
            since: None,
        }
    }

    pub fn is_shown(&mut self, now: Instant) {
        self.since.get_or_insert(now);
    }

    /// Whether an act now is one that the person meant for it, who may have been about to click or to type where it came up.
    pub fn is_meant(&self, now: Instant) -> bool {
        const NONE: Duration = Duration::ZERO;
        let stood = self.since.map_or(NONE, |since| now.duration_since(since));
        stood >= PROTECTION
    }
}

/// The same for files that a control of a document asks for.
pub fn for_files(origin: &Origin, top: &Origin) -> String {
    let title = title(origin, top);
    let whose = title.strip_suffix(" says").expect("each ends so");
    format!("{whose} asks for files")
}

/// What is seen of an origin: its host and port, or nothing where it has none.
fn host(origin: &Origin) -> Option<String> {
    let whole = serialized_origin(origin);
    let host = whole.split_once("://").map(|(_, host)| host.to_owned());
    host.filter(|host| !host.is_empty())
}

pub fn name(origin: &Origin) -> String {
    host(origin).unwrap_or_else(|| "This page".to_owned())
}

/// Writer it is, in Chrome's words. `top`: the origin of the page that it stands over.
pub fn title(origin: &Origin, top: &Origin) -> String {
    match (origin == top, host(origin)) {
        (true, Some(name)) => format!("{name} says"),
        (true, None) => "This page says".to_owned(),
        (false, Some(name)) => format!("An embedded page at {name} says"),
        (false, None) => "An embedded page on this page says".to_owned(),
    }
}

/// The lines of a text of a page: it breaks them itself too, and a word that is wider than the box is cut.
fn lines(own: Type, text: &str, room: f32) -> Vec<String> {
    let mut all = Vec::new();
    for part in text.replace("\r\n", "\n").split(['\n', '\r']) {
        for line in own.lines(&part.replace('\t', "    "), room) {
            let mut now = String::new();
            for c in line.chars() {
                now.push(c);
                if own.width(&now) > room && now.chars().count() > 1 {
                    now.pop();
                    all.push(std::mem::replace(&mut now, c.to_string()));
                }
            }
            all.push(now);
        }
    }
    all
}

/// The box laid out: its picture, where that is, and its parts.
pub struct Layout {
    sheet: Sheet,
    frame: Rect,
    parts: Vec<(Rect, Part)>,
    pub lines: Vec<EditLine>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Part {
    /// Whether it is that of OK.
    Button(bool),
    Field(usize),
    /// One of the rows, by its place among all.
    Row(usize),
    /// The button beside the others.
    Other,
    /// What closes it with no answer.
    Cross,
}

const WIDTH: f32 = 450.0;
const PAD: f32 = 20.0;
const LINE: f32 = 21.0;
const BUTTON: f32 = 38.0;
const ROW: f32 = 28.0;
const FOLDER: u32 = 0x008a_b4f8;
/// How far it covers the toolbar.
const OVER: f32 = 5.0;

/// Draws so many of the rows into their area, with the one that the keys are at among them.
fn listed(
    (sheet, texts): (&mut Sheet, &mut OwnTexts),
    by: f32,
    (rows, seen): (&Rows, usize),
    whole: Rect,
    parts: &mut Vec<(Rect, Part)>,
) {
    let (own, small) = (plain(14.0 * by), plain(12.0 * by));
    let first = rows.first.max((rows.at + 1).saturating_sub(seen));
    sheet.frame_round(whole, 2.0 * by, by, FAINT);
    for (line, (place, row)) in rows
        .all
        .iter()
        .enumerate()
        .skip(first)
        .take(seen)
        .enumerate()
    {
        let top = whole.top + line as f32 * ROW * by;
        let area = Rect {
            top,
            bottom: top + ROW * by,
            ..whole
        };
        parts.push((area, Part::Row(place)));
        let inside = Rect {
            left: area.left + by,
            top: area.top + by,
            right: area.right - by,
            bottom: area.bottom - by,
        };
        if place == rows.at {
            sheet.fill(inside, CHOSEN);
        }
        let mut left = area.left + 10.0 * by;
        let middle = (area.top + area.bottom) / 2.0;
        let square = |left: f32, [wide, high]: [f32; 2], below: f32| Rect {
            left,
            top: (middle - high * by / 2.0 + below * by).round(),
            right: left + wide * by,
            bottom: (middle + high * by / 2.0 + below * by).round(),
        };
        if let Some(is_on) = row.mark {
            let area = square(left, [13.0; 2], 0.0);
            sheet.frame_round(area, 2.0 * by, by, if is_on { BLUE } else { MUTED });
            if is_on {
                sheet.fill_round(square(left + 3.0 * by, [7.0; 2], 0.0), [by; 2], BLUE);
            }
            left += 22.0 * by;
        }
        match row.is_dir {
            true => {
                sheet.fill_round(square(left, [7.0, 11.0], -1.0), [by; 2], FOLDER);
                sheet.fill_round(square(left, [16.0, 10.0], 1.0), [2.0 * by; 2], FOLDER);
            }
            false => sheet.frame_round(square(left + 2.0 * by, [12.0, 15.0], 0.0), by, by, MUTED),
        }
        left += 26.0 * by;
        let note = small.width(&row.note);
        let ends = area.right - 10.0 * by - note;
        let line = own.baseline(area.top, area.bottom);
        let within = Rect {
            left,
            right: (ends - 10.0 * by).max(left),
            ..area
        };
        texts.says((sheet, own), Writer::Page, within, (&row.name, INK));
        sheet.text(small, [ends, line], &row.note, MUTED);
    }
}

impl Layout {
    pub fn of(shown: &Shown, page: Place, scale: f64, texts: &mut OwnTexts) -> Layout {
        let by = scale as f32;
        let side = |v: u32| v as f32;
        let (left, right) = (side(page.left), side(page.left + page.width));
        let wide = (WIDTH * by).min(right - left);
        let middle = (left + right) / 2.0;
        let (left, top) = (
            (middle - wide / 2.0).round(),
            (side(page.top) - OVER * by).round(),
        );
        let (from, room) = (left + PAD * by, (wide - 2.0 * PAD * by).max(1.0));
        let mut sheet = Sheet::default();
        // What the buttons and the field need stays, however long the text is.
        let below = |count: usize| match count {
            0 => 0.0,
            count => 8.0 + 48.0 * count as f32,
        };
        let fields = below(shown.fields.len());
        let mut rest = (PAD + 30.0 + fields + 18.0 + BUTTON + PAD) * by;
        let bottom = side(page.top + page.height);
        // As many of the rows as there is room for, beside a line of the text.
        let room_for = ((bottom - top - rest - LINE * by) / (ROW * by)).floor() - 1.0;
        let seen = (room_for.max(1.0) as usize).min(PAGE);
        if shown.rows.is_some() {
            rest += (seen as f32 * ROW + 10.0) * by;
        }
        let most = ((bottom - top - rest) / (LINE * by)).floor().max(1.0) as usize;
        let own = plain(14.0 * by);
        let is_plain = lettering::draws(&shown.said.replace(char::is_control, " "));
        let drawn = match is_plain {
            true => Found::Never,
            false => {
                let text = (&shown.said[..], INK);
                texts.lines(own, Writer::Page, text, [LINE * by, room], most)
            }
        };
        let (said, high) = match &drawn {
            Found::There(line) => (Vec::new(), line.size[1] as f32),
            Found::Comes => (Vec::new(), LINE * by),
            Found::Never => {
                let mut said = lines(own, &shown.said, room);
                if said.len() > most {
                    said.truncate(most);
                    let last = said.last_mut().expect("one at least");
                    last.push('\u{2026}');
                }
                let high = said.len() as f32 * LINE * by;
                (said, high)
            }
        };
        let height = rest + high;
        let frame = Rect {
            left,
            top,
            right: left + wide,
            bottom: (top + height).round(),
        };
        sheet.fill_round(frame, [2.0 * by; 2], PAPER);
        sheet.frame_round(frame, 2.0 * by, by, FAINT);
        let mut at = top + PAD * by;
        let head = plain(17.0 * by);
        let beside = if shown.is_question { 28.0 * by } else { 0.0 };
        let title = head.cut(&shown.title, room - beside);
        sheet.text(head, [from, head.baseline(at, at + 24.0 * by)], &title, INK);
        at += 30.0 * by;
        if let Found::There(line) = &drawn {
            line.draw(&mut sheet, [from, at]);
        }
        for (line, k) in said.iter().zip(0u16..) {
            let top = at + f32::from(k) * LINE * by;
            sheet.text(own, [from, own.baseline(top, top + LINE * by)], line, INK);
        }
        at += high;
        let (mut parts, mut lines) = (Vec::new(), Vec::new());
        let labels = shown.fields.iter().map(|field| own.width(field.label));
        let beside = labels.fold(0.0, f32::max);
        let beside = if beside > 0.0 {
            beside + 16.0 * by
        } else {
            0.0
        };
        for (place, field) in shown.fields.iter().enumerate() {
            let area = Rect {
                left: (from + beside).round(),
                top: (at + 9.0 * by).round(),
                right: from + room,
                bottom: (at + 47.0 * by).round(),
            };
            parts.push((area, Part::Field(place)));
            let line = [from, own.baseline(area.top, area.bottom)];
            sheet.text(own, line, field.label, INK);
            let has_keys = place == shown.at;
            let edge = if has_keys { (2.0, BLUE) } else { (1.0, FAINT) };
            sheet.frame_round(area, 8.0 * by, edge.0 * by, edge.1);
            let hidden = field.edit.hidden('\u{2022}');
            let edit = if field.is_secret {
                &hidden
            } else {
                &field.edit
            };
            let within = Rect {
                left: area.left + 10.0 * by,
                right: area.right - 10.0 * by,
                ..area
            };
            if !within.is_empty() {
                let text = [(&edit.text[..], INK)];
                let edit = if has_keys { Ok(edit) } else { Err(&text[..]) };
                let field = edit_line::Field::Dialog(place);
                let mut line = EditLine::draw(field, (&mut sheet, texts), (own, by), within, edit);
                // No input method hears of a secret.
                line.caret.take_if(|_| shown.fields[place].is_secret);
                lines.push(line);
            }
            at += 48.0 * by;
        }
        if let Some(rows) = &shown.rows {
            let area = Rect {
                left: from,
                top: (at + 10.0 * by).round(),
                right: from + room,
                bottom: (at + (10.0 + seen as f32 * ROW) * by).round(),
            };
            listed((&mut sheet, texts), by, (rows, seen), area, &mut parts);
            if let Some(other) = &rows.other {
                let area = Rect {
                    left: from,
                    top: frame.bottom - (PAD + BUTTON) * by,
                    right: from + own.width(other),
                    bottom: frame.bottom - PAD * by,
                };
                let begins = [area.left, own.baseline(area.top, area.bottom)];
                sheet.text(own, begins, other, BLUE);
                parts.push((area, Part::Other));
            }
        }
        // What has the keys has a line around it.
        let around = |sheet: &mut Sheet, area: Rect| {
            let out = 3.0 * by;
            let area = Rect {
                left: area.left - out,
                top: area.top - out,
                right: area.right + out,
                bottom: area.bottom + out,
            };
            sheet.frame_round(area, (area.bottom - area.top) / 2.0, 2.0 * by, BLUE);
        };
        let mut right = frame.right - PAD * by;
        let cancel = shown.cancel.map(|label| (label, false));
        for (label, is_ok) in [(shown.ok, true)].into_iter().chain(cancel) {
            let wide = (own.width(label) + 48.0 * by).round();
            let area = Rect {
                left: right - wide,
                top: frame.bottom - (PAD + BUTTON) * by,
                right,
                bottom: frame.bottom - PAD * by,
            };
            let radius = (area.bottom - area.top) / 2.0;
            let (ground, ink) = if is_ok { (BLUE, PAPER) } else { (PAPER, BLUE) };
            sheet.fill_round(area, [radius; 2], ground);
            sheet.frame_round(area, radius, by, BLUE);
            let begins = [area.left + 24.0 * by, own.baseline(area.top, area.bottom)];
            sheet.text(own, begins, label, ink);
            if shown.on == Some(Part::Button(is_ok)) {
                around(&mut sheet, area);
            }
            parts.push((area, Part::Button(is_ok)));
            right = area.left - 10.0 * by;
        }
        if shown.is_question {
            let side = 28.0 * by;
            let area = Rect {
                left: frame.right - side - 12.0 * by,
                top: frame.top + 16.0 * by,
                right: frame.right - 12.0 * by,
                bottom: frame.top + 16.0 * by + side,
            };
            sheet.text(
                head,
                [
                    area.left + (side - head.width("\u{00D7}")) / 2.0,
                    head.baseline(area.top, area.bottom),
                ],
                "\u{00D7}",
                MUTED,
            );
            if shown.on == Some(Part::Cross) {
                around(&mut sheet, area);
            }
            parts.push((area, Part::Cross));
        }
        Layout {
            sheet,
            frame,
            parts,
            lines,
        }
    }

    pub fn at(&self, (x, y): (f64, f64)) -> Option<Part> {
        let holds = |area: &Rect| {
            (f64::from(area.left)..f64::from(area.right)).contains(&x)
                && (f64::from(area.top)..f64::from(area.bottom)).contains(&y)
        };
        let on = self.parts.iter().find(|(area, _)| holds(area));
        on.map(|(_, part)| *part)
    }

    /// Draws it over a window so many pixels wide, whose page is darker below it.
    pub fn paint(&self, target: &mut [u32], width: u32, page: Place) {
        for row in page.top..page.top + page.height {
            let from = (row * width + page.left) as usize;
            for pixel in &mut target[from..from + page.width as usize] {
                *pixel = (*pixel >> 1) & 0x007f_7f7f;
            }
        }
        let height = target.len() as u32 / width.max(1);
        let side = |v: f32, most: u32| (v.round().max(0.0) as u32).min(most) as i32;
        let whole = Area {
            left: side(self.frame.left, width),
            top: side(self.frame.top, height),
            right: side(self.frame.right, width),
            bottom: side(self.frame.bottom, height),
        };
        self.sheet.draw(target, width, whole);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fetch::origin_of_url;

    fn shown(said: &str, field: Option<TextEdit>) -> Shown {
        Shown {
            title: "a.test says".to_owned(),
            said: said.to_owned(),
            ok: "OK",
            cancel: field.is_some().then_some(CANCEL),
            is_question: false,
            on: None,
            fields: field.map(Field::plain).into_iter().collect(),
            at: 0,
            rows: None,
        }
    }

    const PAGE: Place = Place {
        left: 0,
        top: 80,
        width: 900,
        height: 500,
    };

    #[test]
    fn it_says_whose_it_is() {
        let of =
            |address: &str| origin_of_url(&url::Url::parse(address, None).expect("an address"));
        let (one, other, none) = (of("https://a.test/x"), of("http://b.test:81"), of("data:,"));
        assert_eq!(title(&one, &one), "a.test says");
        assert_eq!(title(&other, &one), "An embedded page at b.test:81 says");
        assert_eq!(title(&none, &one), "An embedded page on this page says");
    }

    #[test]
    fn its_buttons_are_seen_however_long_the_text_is() {
        for said in ["", "one\ntwo", &"word ".repeat(5000), &"x".repeat(9000)] {
            let of = Layout::of(
                &shown(said, Some(TextEdit::of_all("y"))),
                PAGE,
                1.0,
                &mut OwnTexts::default(),
            );
            assert!(of.frame.bottom <= 580.0, "{}", of.frame.bottom);
            let [_, (ok, _), (cancel, _)] = of.parts[..] else {
                panic!("a field and two buttons");
            };
            assert_eq!(
                of.at((f64::from(ok.left + 3.0), f64::from(ok.top + 3.0))),
                Some(Part::Button(true))
            );
            let at = (f64::from(cancel.left + 3.0), f64::from(cancel.top + 3.0));
            assert_eq!(of.at(at), Some(Part::Button(false)));
            let mut target = vec![0x00ff_ffff; 900 * 600];
            of.paint(&mut target, 900, PAGE);
            assert_eq!(target[900 * 570 + 5], 0x007f_7f7f, "the page is darker");
        }
    }

    #[test]
    fn an_act_right_as_it_comes_up_is_not_meant_for_it() {
        let mut of = PageDialog::of(shown("a", None), By::Leave);
        let now = Instant::now();
        assert!(!of.is_meant(now));
        of.is_shown(now);
        assert!(!of.is_meant(now + Duration::from_millis(100)));
        assert!(of.is_meant(now + PROTECTION));
    }
}
