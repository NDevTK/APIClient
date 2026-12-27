//! HTML §8.9.1 Simple dialogs, as the window shows them: what a page says stands as text in a box of the zone's own, below a line that says
//! whose it is, over the page's area and the edge of the toolbar, where no page can draw. What becomes of one is that of Chromium's
//! TabModalDialogManager (components/javascript_dialogs/tab_modal_dialog_manager.cc, 159.0.8154.112), measured in Chrome 159: a frame of
//! another origin may ask too, a later dialog takes the place of the one that stands, and none offers to keep a page from asking again.
//!
//! Residual. Not covered: a text that the product's faces lack, which is hollow boxes (lettering.rs), and one longer than the page's area, whose
//! end is not seen. The next diff builds: the text as a document of its own as titles are (title_page.rs), which turns. Absence shows as: an alert in
//! Chinese that is a row of boxes.

use std::time::{Duration, Instant};

use apiclient_messages::visit::Dialog;
use fetch_metadata::Origin;
use raster::path::{Area, Rect};

use crate::confirmation::PROTECTION;
use crate::fetch::serialized_origin;
use crate::lettering::{Sheet, Type, plain};
use crate::page_view::Place;
use crate::screen::{BLUE, FAINT, INK, PAPER};
use crate::solving::Root;
use crate::text_edit::TextEdit;
use crate::toolbar;

/// What the window shows of one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Shown {
    pub title: String,
    pub said: String,
    /// What stands on the button that the page or the person waits for, and whether there is another that cancels.
    pub ok: &'static str,
    pub may_cancel: bool,
    /// What the person writes into a prompt.
    pub field: Option<TextEdit>,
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
    /// None where the zone asks for itself whether the page may be left: see `page_leave`.
    pub asker: Option<Asker>,
    /// The script behind it goes on already.
    pub is_answered: bool,
    /// Since when it stands before the person.
    since: Option<Instant>,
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
            may_cancel: *kind != Dialog::Alert,
            field: (*kind == Dialog::Prompt).then(|| TextEdit::of_all(first)),
        };
        PageDialog::of(shown, Some(asker))
    }

    pub fn of(shown: Shown, asker: Option<Asker>) -> PageDialog {
        PageDialog {
            shown,
            asker,
            is_answered: false,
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

/// Whose it is, in Chrome's words. `top`: the origin of the page that it stands over.
pub fn title(origin: &Origin, top: &Origin) -> String {
    let name = |origin: &Origin| {
        let whole = serialized_origin(origin);
        let host = whole.split_once("://").map(|(_, host)| host.to_owned());
        host.filter(|host| !host.is_empty())
    };
    match (origin == top, name(origin)) {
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

/// The box laid out: its picture, where that is, and its buttons with whether each is that of OK.
pub struct Layout {
    sheet: Sheet,
    frame: Rect,
    buttons: Vec<(Rect, bool)>,
}

const WIDTH: f32 = 450.0;
const PAD: f32 = 20.0;
const LINE: f32 = 21.0;
const BUTTON: f32 = 38.0;
/// How far it covers the toolbar.
const OVER: f32 = 5.0;

impl Layout {
    pub fn of(shown: &Shown, page: Place, scale: f64) -> Layout {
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
        let field = if shown.field.is_some() { 56.0 } else { 0.0 };
        let rest = (PAD + 30.0 + field + 18.0 + BUTTON + PAD) * by;
        let bottom = side(page.top + page.height);
        let most = ((bottom - top - rest) / (LINE * by)).floor().max(1.0) as usize;
        let own = plain(14.0 * by);
        let mut said = lines(own, &shown.said, room);
        if said.len() > most {
            said.truncate(most);
            let last = said.last_mut().expect("one at least");
            last.push('\u{2026}');
        }
        let height = rest + said.len() as f32 * LINE * by;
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
        let title = head.cut(&shown.title, room);
        sheet.text(head, [from, head.baseline(at, at + 24.0 * by)], &title, INK);
        at += 30.0 * by;
        for line in &said {
            sheet.text(own, [from, own.baseline(at, at + LINE * by)], line, INK);
            at += LINE * by;
        }
        if let Some(edit) = &shown.field {
            let area = Rect {
                left: from,
                top: (at + 9.0 * by).round(),
                right: from + room,
                bottom: (at + 47.0 * by).round(),
            };
            sheet.frame_round(area, 8.0 * by, 2.0 * by, BLUE);
            let within = Rect {
                left: area.left + 10.0 * by,
                right: area.right - 10.0 * by,
                ..area
            };
            if !within.is_empty() {
                let begins = [within.left, own.baseline(area.top, area.bottom)];
                sheet.keep_in(Some(within));
                toolbar::edited(&mut sheet, by, own, (begins, within), edit);
                sheet.keep_in(None);
            }
        }
        let mut buttons = Vec::new();
        let mut right = frame.right - PAD * by;
        let cancel = shown.may_cancel.then_some(("Cancel", false));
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
            buttons.push((area, is_ok));
            right = area.left - 10.0 * by;
        }
        Layout {
            sheet,
            frame,
            buttons,
        }
    }

    /// Whether the act at this place is one of OK, where it is on a button.
    pub fn at(&self, (x, y): (f64, f64)) -> Option<bool> {
        let holds = |area: &Rect| {
            (f64::from(area.left)..f64::from(area.right)).contains(&x)
                && (f64::from(area.top)..f64::from(area.bottom)).contains(&y)
        };
        let on = self.buttons.iter().find(|(area, _)| holds(area));
        on.map(|(_, is_ok)| *is_ok)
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
            may_cancel: field.is_some(),
            field,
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
            let of = Layout::of(&shown(said, Some(TextEdit::of_all("y"))), PAGE, 1.0);
            assert!(of.frame.bottom <= 580.0, "{}", of.frame.bottom);
            let [(ok, _), (cancel, _)] = of.buttons[..] else {
                panic!("two buttons");
            };
            assert_eq!(
                of.at((f64::from(ok.left + 3.0), f64::from(ok.top + 3.0))),
                Some(true)
            );
            let at = (f64::from(cancel.left + 3.0), f64::from(cancel.top + 3.0));
            assert_eq!(of.at(at), Some(false));
            let mut target = vec![0x00ff_ffff; 900 * 600];
            of.paint(&mut target, 900, PAGE);
            assert_eq!(target[900 * 570 + 5], 0x007f_7f7f, "the page is darker");
        }
    }

    #[test]
    fn an_act_right_as_it_comes_up_is_not_meant_for_it() {
        let mut of = PageDialog::of(shown("a", None), None);
        let now = Instant::now();
        assert!(!of.is_meant(now));
        of.is_shown(now);
        assert!(!of.is_meant(now + Duration::from_millis(100)));
        assert!(of.is_meant(now + PROTECTION));
    }
}
