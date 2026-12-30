//! Who has a window's whole screen, as chrome/browser/ui/exclusive_access of Chromium has it: the person by F11, or a page for an element. What
//! stands over the page then says whose it is and how to leave it, since a page can draw all that a browser shows.

use std::collections::{BTreeMap, VecDeque};
use std::time::{Duration, Instant};

use apiclient_messages::windows::Navigable;
use fetch_metadata::Origin;
use raster::path::{Area, Rect};

use crate::lettering::{Color, Sheet, plain};
use crate::page_dialog;
use crate::page_view::Place;
use crate::solving::{PageId, Root};
use crate::tab_strip_model::TabId;

/// How much waits for one document at the most, whose renderer may ask as often as it likes. The first is told then, whatever is around it.
const WAIT: usize = 64;

/// How long the words stand there.
const SAID: Duration = Duration::from_secs(5);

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

/// What documents are told once the window is as large as it is to be.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Then {
    /// The document has the screen that it asked for by this number, and so has each container around it.
    Has(Root, u32),
    /// None of the tab has, as this one asked by its number, or nobody did.
    Left(TabId, Option<(Root, u32)>),
}

/// What a document is told: that it has the screen or has it no more, as the answer to its asking of this number or by 0 to none, or that so does
/// what this window of its frames shows.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tells {
    Own(bool, u32),
    Frame(Navigable, bool),
}

/// One of these to a document. `frames`: those that others wait for, each by its window and the number that `has_settled` is to say.
pub struct Tell {
    pub root: Root,
    pub tells: Tells,
    pub frames: Vec<(Navigable, u32)>,
}

/// Fullscreen §3 has the window resized before the documents hear of it, and a document in a frame gets its size from the one around it. So each
/// is told once the window has its size, and once the document around it is laid out by what that was told.
#[derive(Default)]
pub struct FullScreen {
    of: Option<For>,
    /// Until when the words stand there.
    said: Option<Instant>,
    /// How often the window was asked for its other size, and how many of these it was done with.
    asked: u32,
    had: u32,
    then: VecDeque<(u32, Then)>,
    owed: Vec<(Root, Tells)>,
    /// The documents that wait until the one around them is laid out: that one, and the number of the asking.
    waits: BTreeMap<Root, (Root, u32)>,
    last: u32,
    /// The act of the person's that a page had it for last. Each is good for one.
    act: Option<Instant>,
}

/// What came of an act: whether the window is to have the screen where that is another than now.
pub type Becomes = Option<bool>;

impl FullScreen {
    pub fn is_on(&self) -> bool {
        self.of.is_some()
    }

    /// How often the window was asked for its other size.
    pub fn asked(&self) -> u32 {
        self.asked
    }

    /// The document that has it, and its tab.
    pub fn page(&self) -> Option<(TabId, Root)> {
        match &self.of {
            Some(For::Page { tab, root, .. }) => Some((*tab, *root)),
            _ => None,
        }
    }

    /// F11, which leaves a page's as well.
    pub fn is_pressed(&mut self, now: Instant) -> Becomes {
        match &self.of {
            Some(For::Page { .. }) => self.leaves(None),
            Some(For::Person) => self.ends(),
            None => {
                (self.of, self.said) = (Some(For::Person), Some(now + SAID));
                self.asks(true)
            }
        }
    }

    fn ends(&mut self) -> Becomes {
        (self.of, self.said) = (None, None);
        self.asks(false)
    }

    fn asks(&mut self, is_full: bool) -> Becomes {
        self.asked += 1;
        Some(is_full)
    }

    /// Whether a page may have it for this act.
    pub fn takes_act(&mut self, act: Instant) -> bool {
        self.act.replace(act) != Some(act)
    }

    /// An element of this document gets it, for which that asked by this number.
    pub fn enters(
        &mut self,
        (tab, root, number): (TabId, Root, u32),
        origin: &Origin,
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
        let becomes = if is_on { None } else { self.asks(true) };
        self.then.push_back((self.asked, Then::Has(root, number)));
        becomes
    }

    /// The page's is over. `by`: the document that ended it, and the number of its asking.
    pub fn leaves(&mut self, by: Option<(Root, u32)>) -> Becomes {
        let Some(For::Page { tab, was_full, .. }) = self.of else {
            return None;
        };
        let becomes = if was_full { None } else { self.asks(false) };
        self.then.push_back((self.asked, Then::Left(tab, by)));
        self.said = None;
        self.of = was_full.then_some(For::Person);
        becomes
    }

    /// The window is done with so many of the changes that it was asked for, and the page before the person has the size that it has by that.
    pub fn follows(&mut self, had: u32) {
        debug_assert!(had <= self.asked, "{had} of {}", self.asked);
        self.had = had;
    }

    /// The next that is due by the size of the window.
    pub fn then(&mut self) -> Option<Then> {
        let had = self.had;
        self.then.pop_front_if(|(at, _)| *at <= had).map(|of| of.1)
    }

    /// The document is to be told this, once.
    pub fn owes(&mut self, root: Root, tells: Tells) {
        if !self.owed.contains(&(root, tells)) {
            self.owed.push((root, tells));
        }
    }

    /// What is to be told now. That one has the screen no more waits as well for a window that is to have another size. `around`: the document around
    /// one, where another renderer has that, and the window there. `is_seen`: whether the person sees it, without which it has no layout.
    pub fn next(
        &mut self,
        around: impl Fn(Root) -> Option<(Root, Navigable)>,
        is_seen: impl Fn(Root) -> bool,
    ) -> Option<Tell> {
        self.waits.retain(|_, (of, _)| is_seen(*of));
        let is_owed = |of: Root| self.owed.iter().any(|(root, _)| *root == of);
        let mut all = self.owed.iter();
        let at = all.position(|(root, tells)| {
            let (Tells::Own(is_on, _) | Tells::Frame(_, is_on)) = tells;
            let its = self.owed.iter().filter(|(of, _)| of == root);
            if its.count() > WAIT {
                return true;
            }
            (*is_on || self.then.is_empty())
                && !self.waits.contains_key(root)
                && !around(*root).is_some_and(|(of, _)| is_owed(of))
        })?;
        let (root, tells) = self.owed.remove(at);
        let mut frames = Vec::new();
        for (of, _) in &self.owed {
            if let Some((_, window)) = around(*of).filter(|(around, _)| *around == root) {
                self.last += 1;
                self.waits.insert(*of, (root, self.last));
                frames.push((window, self.last));
            }
        }
        Some(Tell {
            root,
            tells,
            frames,
        })
    }

    /// A document of this page is laid out as it was to be at the asking of this number.
    pub fn has_settled(&mut self, page: PageId, number: u32) {
        self.waits
            .retain(|_, ((of, _), last)| *of != page || *last != number);
    }

    /// Whether the words stood there long enough.
    pub fn is_said_enough(&self, now: Instant) -> bool {
        self.said.is_some_and(|until| until <= now)
    }

    /// When they stood there long enough.
    pub fn due(&self) -> Option<Instant> {
        self.said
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
        const DARK: Color = Color::one(0x0020_2124);
        const LIGHT: Color = Color::one(0x00ff_ffff);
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
