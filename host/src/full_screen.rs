//! Who has a window's whole screen, as chrome/browser/ui/exclusive_access of Chromium has it: the person by F11, or a page for an element. What
//! stands over the page then says whose it is and how to leave it, since a page can draw all that a browser shows.

use std::time::{Duration, Instant};

use fetch_metadata::Origin;
use raster::path::{Area, Rect};

use crate::lettering::{Sheet, plain};
use crate::page_dialog;
use crate::page_view::Place;
use crate::solving::Root;
use crate::tab_strip_model::TabId;

/// How long the words stand there, and how long an answer waits at the most for the window to have its other size, by which a page draws as it
/// hears of it.
const SAID: Duration = Duration::from_secs(5);
const RESIZES: Duration = Duration::from_millis(500);

/// What the window has the screen for.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum For {
    /// The person's own F11.
    Person,
    /// An element of the document, which is of this site. `was_full`: the person had it so before.
    Page {
        tab: TabId,
        root: Root,
        site: String,
        was_full: bool,
    },
}

/// Who is told once it has its size: of the first two the window, and of the others the document.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Owed {
    /// The document has the screen, whose containers hear of it first.
    Has(Root),
    /// None of the tab has. This one had it.
    Left(TabId, Root),
    /// One in a frame has it, or has it no more.
    Frame(Root, bool),
}

#[derive(Default)]
pub struct FullScreen {
    of: Option<For>,
    /// Until when the words stand there.
    said: Option<Instant>,
    /// Each with the size before, and until when it waits.
    owed: Vec<(Owed, [u32; 2], Instant)>,
    /// The act of the person's that a page had it for last. Each is good for one.
    act: Option<Instant>,
}

/// What came of an act: whether the window is to have the screen where that is another than now.
pub type Becomes = Option<bool>;

impl FullScreen {
    pub fn is_on(&self) -> bool {
        self.of.is_some()
    }

    /// The document that has it, and its tab.
    pub fn page(&self) -> Option<(TabId, Root)> {
        match &self.of {
            Some(For::Page { tab, root, .. }) => Some((*tab, *root)),
            _ => None,
        }
    }

    /// F11, which leaves a page's as well.
    pub fn is_pressed(&mut self, size: [u32; 2], now: Instant) -> Becomes {
        match &self.of {
            Some(For::Page { .. }) => self.leaves(size, now),
            Some(For::Person) => self.ends(),
            None => {
                (self.of, self.said) = (Some(For::Person), Some(now + SAID));
                Some(true)
            }
        }
    }

    fn ends(&mut self) -> Becomes {
        (self.of, self.said) = (None, None);
        Some(false)
    }

    /// Whether a page may have it for this act.
    pub fn takes_act(&mut self, act: Instant) -> bool {
        self.act.replace(act) != Some(act)
    }

    /// An element of this document gets it.
    pub fn enters(
        &mut self,
        (tab, root): (TabId, Root),
        origin: &Origin,
        size: [u32; 2],
        now: Instant,
    ) -> Becomes {
        let was_full = match &self.of {
            Some(For::Page { was_full, .. }) => *was_full,
            of => of.is_some(),
        };
        let is_on = self.is_on();
        self.of = Some(For::Page {
            tab,
            root,
            site: page_dialog::name(origin),
            was_full,
        });
        self.said = Some(now + SAID);
        let until = if is_on { now } else { now + RESIZES };
        self.owed.push((Owed::Has(root), size, until));
        (!is_on).then_some(true)
    }

    /// The page's is over, whoever ended it.
    pub fn leaves(&mut self, size: [u32; 2], now: Instant) -> Becomes {
        let Some(For::Page {
            tab,
            root,
            was_full,
            ..
        }) = self.of
        else {
            return None;
        };
        self.owed.push((Owed::Left(tab, root), size, now + RESIZES));
        self.said = None;
        self.of = was_full.then_some(For::Person);
        (!was_full).then_some(false)
    }

    /// The document in a frame, which is of this size, is to hear that it has the screen, or has it no more.
    pub fn frame(&mut self, root: Root, is_on: bool, size: [u32; 2], now: Instant) {
        let owed = Owed::Frame(root, is_on);
        // However often its renderer says so.
        if !self.owed.iter().any(|of| of.0 == owed) {
            self.owed.push((owed, size, now + RESIZES));
        }
    }

    /// The first who is to be told now, by how large each is.
    pub fn owes(&mut self, size: impl Fn(Owed) -> [u32; 2], now: Instant) -> Option<Owed> {
        let is_due = |of: &(Owed, [u32; 2], Instant)| of.1 != size(of.0) || of.2 <= now;
        let at = self.owed.iter().position(is_due)?;
        Some(self.owed.remove(at).0)
    }

    /// Whether the words stood there long enough.
    pub fn is_said_enough(&self, now: Instant) -> bool {
        self.said.is_some_and(|until| until <= now)
    }

    /// When something of it is due.
    pub fn due(&self) -> Option<Instant> {
        let owed = self.owed.iter().map(|of| of.2);
        self.said.into_iter().chain(owed).min()
    }

    /// What stands over the page now: the site, or nothing for the person's own, and how to leave it.
    pub fn words(&mut self, now: Instant) -> Option<[String; 2]> {
        self.said = self.said.filter(|until| *until > now);
        self.said?;
        Some(match self.of.as_ref()? {
            For::Person => [String::new(), "To exit full screen, press F11".to_owned()],
            For::Page { site, .. } => [
                site.clone(),
                " is now full screen. To exit full screen, press Esc".to_owned(),
            ],
        })
    }
}

/// The words laid out, in the middle of the page's upper edge.
#[derive(Default)]
pub struct Layout(Option<(Sheet, Rect)>);

impl Layout {
    pub fn of(words: Option<&[String; 2]>, page: Place, scale: f64) -> Layout {
        const DARK: u32 = 0x0020_2124;
        const LIGHT: u32 = 0x00ff_ffff;
        const HIGH: f32 = 48.0;
        const PAD: f32 = 24.0;
        const DOWN: f32 = 45.0;
        let by = scale as f32;
        let [left, top, width] = [page.left, page.top, page.width].map(|side| side as f32);
        let Some([site, rest]) = words.filter(|_| width > 4.0 * PAD * by) else {
            return Layout::default();
        };
        let own = plain(15.0 * by);
        // Whose a host is stands at its end.
        let room = width - 2.0 * PAD * by - own.width(rest);
        let mut starts = site.char_indices().map(|(at, _)| at).skip(1);
        let mut seen = site.clone();
        while own.width(&seen) > room
            && let Some(at) = starts.next()
        {
            seen = format!("\u{2026}{}", &site[at..]);
        }
        let line = format!("{seen}{rest}");
        let wide = (own.width(&line) + 2.0 * PAD * by).ceil();
        let x = (left + (width - wide) / 2.0).max(left).round();
        let y = (top + DOWN * by).round();
        let area = Rect {
            left: x,
            top: y,
            right: x + wide,
            bottom: y + (HIGH * by).round(),
        };
        let mut sheet = Sheet::default();
        sheet.fill_round(area, [4.0 * by; 2], DARK);
        let baseline = own.baseline(area.top, area.bottom);
        sheet.text(own, [x + PAD * by, baseline], &line, LIGHT);
        Layout(Some((sheet, area)))
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_none()
    }

    /// Draws them over a window so many pixels wide.
    pub fn paint(&self, target: &mut [u32], width: u32) {
        let height = target.len() as u32 / width.max(1);
        let side = |v: f32, most: u32| (v.max(0.0) as u32).min(most) as i32;
        if let Some((sheet, area)) = &self.0 {
            let whole = Area {
                left: side(area.left, width),
                top: side(area.top, height),
                right: side(area.right, width),
                bottom: side(area.bottom, height),
            };
            sheet.draw(target, width, whole);
        }
    }
}
