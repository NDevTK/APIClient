//! HTML §8.9.1 Simple dialogs, as the window shows them: what a page says stands as text in a box of the zone's own, below a line that says
//! whose it is, over the page's area and the edge of the toolbar, where no page can draw. What becomes of one is that of Chromium's
//! TabModalDialogManager (components/javascript_dialogs/tab_modal_dialog_manager.cc, 159.0.8154.112), measured in Chrome 159: a frame of
//! another origin may ask too, a later dialog takes the place of the one that stands, and none offers to keep a page from asking again.
//!
//! Residual. Not covered: a text longer than the page's area, whose end is not seen. The next diff builds: the text as a document of its own that
//! turns, as Chrome's scrolls. Absence shows as: a long alert that ends with three dots.

use std::borrow::Cow;
use std::time::{Duration, Instant};

use apiclient_messages::visit::{Dialog, Permission};
use apiclient_net_stack::base::auth::AuthChallengeInfo;
use apiclient_zone::request_referrer::url_potentially_trustworthy;
use fetch_metadata::Origin;
use raster::path::{Area, Rect};
use url::Url;

use crate::confirmation::PROTECTION;
use crate::edit_line::{self, EditLine};
use crate::fetch::{FetchId, serialized_origin};
use crate::file_chooser::PAGE;
use crate::isolation::Stopped;
use crate::lettering::{self, Color, Sheet, Type, plain};
use crate::marker::Colour;
use crate::own_text::{Found, OwnTexts, Writer};
use crate::page_view::Place;
use crate::permission_store::PermittedOrigin;
use crate::screen::{BLUE, CHOSEN, FAINT, INK, MUTED, PAPER};
use crate::site::Site;
use crate::solving::{PageId, Root};
use crate::text_edit::TextEdit;

/// What the window shows of one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Shown {
    pub title: String,
    pub said: String,
    /// What stands on the button that the page or the person waits for, and on another that says no, where there is one.
    pub ok: Cow<'static, str>,
    pub cancel: Option<Cow<'static, str>>,
    /// It has a cross that says neither, and the button that Tab has chosen, or the cross. Enter alone does nothing then.
    pub is_question: bool,
    pub on: Option<Part>,
    /// What the person writes into, and which of them has the keys.
    pub fields: Vec<Field>,
    pub at: usize,
    pub rows: Option<Rows>,
    /// Nothing is seen of the page behind it.
    pub covers: bool,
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
    pub writer: Writer,
    pub end: End,
    /// What it is one of, before its name.
    pub sign: Option<Sign>,
    /// Whether it is marked, where several may be.
    pub mark: Option<bool>,
}

/// What stands at the right end of a row.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum End {
    Note(String),
    /// What a press on the row does.
    Act(&'static str),
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Sign {
    File,
    Dir,
    /// That of a marker.
    Colour(Colour),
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
    /// The zone, whether a form goes out in the clear: see `sends_plainly`.
    Form,
    /// The person themselves, who look at what holds for a site: see `site_box`.
    Site,
    /// A server or a proxy, for credentials.
    SignIn(SignIn),
    /// A control of a page, for files: see `file_chooser`.
    Files(Asker),
    /// A document, for what its page's site may not have by itself: see `permission_store`.
    Permission(Option<Asker>, Permission),
    /// The zone, about what another site began: see `stopped`.
    Stopped,
    /// The zone, whether the person waits for a page that does not answer: see `solving::silent`.
    Silent(PageId),
    /// The zone, for the person's password, or about what that locks: see `session::locking`.
    Lock(Locks),
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Locks {
    /// The site of the box is to be behind the password.
    Protects,
    /// It is not to be any more.
    Frees,
    /// The person goes there.
    Opens,
    /// Its tabs close, and it is locked with that.
    Now,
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
            | By::Form
            | By::Site
            | By::SignIn(_)
            | By::Files(_)
            | By::Stopped
            | By::Silent(_)
            | By::Lock(_)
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
            Permission::LocalNetwork => "Let it reach your network?".to_owned(),
            Permission::LoopbackNetwork => "Let it reach this computer?".to_owned(),
        },
        said: match what {
            Permission::ClipboardRead => {
                format!("{origin} wants to see the text that you copied, now and later.")
            }
            Permission::LocalNetwork => {
                format!(
                    "{origin} wants to access other devices on your local network, now and later."
                )
            }
            Permission::LoopbackNetwork => {
                format!(
                    "{origin} wants to access other apps and services on this computer, now and later."
                )
            }
        },
        ok: "Allow".into(),
        cancel: Some("Block".into()),
        is_question: true,
        on: None,
        fields: Vec::new(),
        at: 0,
        rows: None,
        covers: false,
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
        ok: "Wait".into(),
        cancel: Some("Exit page".into()),
        is_question: false,
        on: None,
        fields: Vec::new(),
        at: 0,
        rows: None,
        covers: false,
    }
}

/// How much of an address is said, in chars, which are ASCII.
const ADDRESS: usize = 300;

/// The page of the browser's own in place of one that another site would have opened, which the person isolated. What that one asks for is text here
/// and cannot be opened from here: its server never hears of it.
pub fn stopped(of: &Stopped) -> Shown {
    let to = Site::of_url(&of.to);
    let by = match &of.by {
        by if *by == Site::PROGRAM => "Another program".to_owned(),
        by if by.is_alone() => "A page without an address".to_owned(),
        by => by.to_string(),
    };
    let address = of.to.as_str();
    let cut = match address.get(..ADDRESS) {
        Some(first) => format!("{first}\u{2026}"),
        None => address.to_owned(),
    };
    Shown {
        title: "This page was not opened".to_owned(),
        said: format!(
            "{by} wanted to open\n{cut}\n\nYou isolated {to}, so that no other site can open it or ask it for anything. Nothing was sent there. You can go to its first page instead."
        ),
        ok: format!("Go to {}", of.first_page()).into(),
        cancel: None,
        is_question: true,
        on: None,
        fields: Vec::new(),
        at: 0,
        rows: None,
        covers: true,
    }
}

/// The boxes about the person's password for sites. `why`: what came of the last try. `count`: of the pages in the history that go, or of the tabs
/// that close.
pub fn locks(what: Locks, site: &str, (count, has_password): (usize, bool), why: &str) -> Shown {
    let secret = |label| Field {
        label,
        edit: TextEdit::default(),
        is_secret: true,
    };
    let more = if count == 1 { "" } else { "s" };
    let history = match count {
        0 => "None of its pages goes into your history from now on.".to_owned(),
        _ => format!(
            "{count} page{more} of it in your history will be forgotten, and none is kept from now on."
        ),
    };
    let away = match cfg!(windows) {
        true => ", when your screen locks and when the machine goes to sleep",
        false => "",
    };
    let (title, said, ok) = match what {
        Locks::Protects => (
            format!("Put {site} behind a password?"),
            format!(
                "What {site} keeps here, your sign-in there too, is sealed with your password. Nobody opens it here without that, and no other site can open it, show it or ask it for anything. It locks when its last tab closes{away}. That you have a password for {site} can still be seen on this computer.\n{history}\nA forgotten password cannot be had back. What the site keeps can then only be removed.{}",
                match has_password {
                    true => "\nWrite the password that you have for your other sites.",
                    false => "",
                }
            ),
            "Protect",
        ),
        Locks::Frees => (
            format!("Take {site} from behind the password?"),
            "Whoever is at this browser can open it as you then.".to_owned(),
            "Take it out",
        ),
        Locks::Opens => (
            format!("{site} is locked"),
            "Write your password for sites to open it. This box is the browser's own: no page can ask you for that password.".to_owned(),
            "Open",
        ),
        Locks::Now => (
            format!("Lock {site} now?"),
            format!(
                "{count} tab{more} of it will ask for the password again. What you wrote there and did not send is lost."
            ),
            "Lock",
        ),
    };
    Shown {
        title,
        said: match why {
            "" => said,
            why => format!("{why}\n{said}"),
        },
        ok: ok.into(),
        cancel: Some(CANCEL.into()),
        is_question: false,
        on: None,
        fields: match what {
            Locks::Now => Vec::new(),
            Locks::Protects if !has_password => vec![secret("Password"), secret("Again")],
            _ => vec![secret("Password")],
        },
        at: 0,
        rows: None,
        covers: what == Locks::Opens,
    }
}

/// The box before a form is sent once more, in Chrome's words.
pub fn sends_again() -> Shown {
    Shown {
        title: "Confirm Form Resubmission".to_owned(),
        said: "The page that you're looking for used information that you entered. Returning to that page might cause any action you took to be repeated. Do you want to continue?".to_owned(),
        ok: "Continue".into(),
        cancel: Some(CANCEL.into()),
        is_question: false,
        on: None,
        fields: Vec::new(),
        at: 0,
        rows: None,
        covers: false,
    }
}

/// The box before a form of a page that came by `https:` goes to this address by plain HTTP. Chrome 159 says so on a page of its own.
pub fn sends_plainly(to: &Url) -> Shown {
    let host = to.host_str().unwrap_or_default();
    Shown {
        title: "This form is not secure".to_owned(),
        said: format!(
            "The information you're about to submit goes to {host} by a connection that's not secure, so it will be visible to others."
        ),
        ok: "Send anyway".into(),
        cancel: Some("Go back".into()),
        is_question: true,
        on: None,
        fields: Vec::new(),
        at: 0,
        rows: None,
        covers: false,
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
        ok: "Sign in".into(),
        cancel: Some(CANCEL.into()),
        is_question: false,
        on: None,
        fields: vec![field("Username", false), field("Password", true)],
        at: 0,
        rows: None,
        covers: false,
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
    /// What it is about where it is `By::Stopped`, or where the person goes that wrote the password of a `By::Lock`.
    pub stopped: Option<Stopped>,
    /// Of a `By::Lock`: see `ProtectedSites`.
    pub site: Option<String>,
    /// Since when it stands before the person.
    since: Option<Instant>,
}

impl Shown {
    /// Tab goes on among the buttons of a question, or back.
    pub fn turns(&mut self, is_back: bool) {
        let cancel = self.cancel.iter().map(|_| Part::Button(false));
        let all: Vec<Part> = cancel.chain([Part::Button(true), Part::Cross]).collect();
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
            ok: "OK".into(),
            cancel: (*kind != Dialog::Alert).then_some(CANCEL.into()),
            is_question: false,
            on: None,
            fields: match kind {
                Dialog::Prompt => vec![Field::plain(TextEdit::of_all(first))],
                Dialog::Alert | Dialog::Confirm => Vec::new(),
            },
            at: 0,
            rows: None,
            covers: false,
        };
        PageDialog::of(shown, By::Page(asker))
    }

    pub fn of(shown: Shown, by: By) -> PageDialog {
        PageDialog {
            shown,
            by,
            is_answered: false,
            origin: None,
            stopped: None,
            site: None,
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
    /// See `Shown::covers`.
    covers: bool,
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
const FOLDER: Color = Color::one(0x008a_b4f8);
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
        match row.sign {
            Some(Sign::Dir) => {
                sheet.fill_round(square(left, [7.0, 11.0], -1.0), [by; 2], FOLDER);
                sheet.fill_round(square(left, [16.0, 10.0], 1.0), [2.0 * by; 2], FOLDER);
            }
            Some(Sign::File) => {
                sheet.frame_round(square(left + 2.0 * by, [12.0, 15.0], 0.0), by, by, MUTED);
            }
            Some(Sign::Colour(colour)) => {
                let area = square(left, [14.0; 2], 0.0);
                sheet.fill_round(area, [3.0 * by; 2], colour.strong());
            }
            None => {}
        }
        left += if row.sign.is_some() { 26.0 * by } else { 0.0 };
        let (end, ink) = match &row.end {
            End::Note(note) => (&note[..], MUTED),
            End::Act(act) => (*act, BLUE),
        };
        let ends = area.right - 10.0 * by - small.width(end);
        let line = own.baseline(area.top, area.bottom);
        let within = Rect {
            left,
            right: (ends - 10.0 * by).max(left),
            ..area
        };
        texts.says((sheet, own), row.writer, within, (&row.name, INK));
        sheet.text(small, [ends, line], end, ink);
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
        let mut sheet = Sheet::of(texts.is_dark);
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
        // One of files is as high however many there are.
        let has_files = shown.rows.is_some() && !shown.fields.is_empty();
        let count = shown.rows.as_ref().map_or(1, |rows| match has_files {
            true => PAGE,
            false => rows.all.len(),
        });
        let seen = (room_for.max(1.0) as usize).min(count);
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
            let edge = if has_keys && !texts.is_behind {
                (2.0, BLUE)
            } else {
                (1.0, FAINT)
            };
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
        let cancel = shown.cancel.iter().map(|label| (label, false));
        let count = if shown.cancel.is_some() { 2.0 } else { 1.0 };
        for (label, is_ok) in [(&shown.ok, true)].into_iter().chain(cancel) {
            let label = &own.cut(label, (room - 10.0 * by) / count - 48.0 * by);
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
            covers: shown.covers,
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

    /// Draws it over a window so many pixels wide, whose page is darker below it, or not seen.
    pub fn paint(&self, target: &mut [u32], width: u32, page: Place) {
        for row in page.top..page.top + page.height {
            let from = (row * width + page.left) as usize;
            for pixel in &mut target[from..from + page.width as usize] {
                *pixel = match self.covers {
                    true => self.sheet.seen(PAPER),
                    false => (*pixel >> 1) & 0x007f_7f7f,
                };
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
            ok: "OK".into(),
            cancel: field.is_some().then_some(CANCEL.into()),
            is_question: false,
            on: None,
            fields: field.map(Field::plain).into_iter().collect(),
            at: 0,
            rows: None,
            covers: false,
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
