//! A drag that a page began (HTML §6.11), as Chromium's browser process has it: from there on the pointer is no page's, and the document that it is over
//! is told of the drag instead. It hears of what types the data are, and has the data once the person drops them there. The one that they came
//! from hears of the end, with what became of it.
//!
//! As in Chrome 159 a drag that begins in a page goes to no document of another origin in the same tab: `DragSecurityInfo::IsValidDragTarget`.
//!
//! Residual. Not covered: a drag to another program, or from one. The next diff builds: the system's own drags in `host/window`, whose data come here as
//! those of a page do. Absence shows as: a file that is dragged over the window, of which no page hears.

use std::time::{Duration, Instant};

use apiclient_messages::List;
use apiclient_messages::visit::{Act, Dragged, Input, Place, Pointer, Stores};

use super::pointing::Space;
use super::{PageId, Root, Solving};

/// How often a drag that stands still is told again: kRepeatMouseMoveTimeout of Chromium's x11_drag_drop_client, where the person's system has no such.
const AGAIN: Duration = Duration::from_millis(350);
/// How long a page may take to say what the drag does over it once the button is let go.
const ANSWERS: Duration = Duration::from_secs(1);

pub struct Drag {
    /// The document that it began in, and the tab of that.
    source: Root,
    tab: Root,
    space: Space,
    data: Dragged,
    /// Where the pointer is, in the tab before the person.
    at: Pointer,
    /// The document that hears of it, and the last act that it was told of, until it answered that.
    over: Option<Root>,
    asked: Option<u32>,
    /// The pointer went on since.
    is_behind: bool,
    /// What it does there.
    effect: u32,
    told: Instant,
    /// When the button was let go.
    dropped: Option<Instant>,
}

/// The data without what they are.
fn types(of: &Dragged) -> Dragged {
    let texts = of.texts.iter().map(|of| {
        let mut of = of.clone();
        of.text = apiclient_messages::Str::cut("");
        of
    });
    Dragged {
        texts: List::new(texts.collect()).expect("as many as there were"),
        ..of.clone()
    }
}

impl Drag {
    pub fn effect(&self) -> u32 {
        self.effect
    }

    /// The document of the tab before the person.
    pub fn tab(&self) -> Root {
        self.tab
    }
}

impl Solving {
    /// A document says that the person drags this out of it. It is so where the last press went to that document, and it is told that it is over
    /// where it is not.
    /// Answers how far the document stands from the corner of the tab.
    pub fn drags(&mut self, source: Root, data: Dragged) -> Option<[f64; 2]> {
        let page = self.pages.get(&source.0);
        let own = page.map(|page| (source.0, page.outer_of(source.1)));
        let held = self.held.as_ref().filter(|held| Some(held.to()) == own);
        let last = self.last_pointer.clone();
        let (Some(held), Some((at, buttons)), None) = (held, last, &self.drag) else {
            self.drag_is_over(source, 0);
            return None;
        };
        let now = Instant::now();
        let corner = held.space().out([0.0; 2]);
        self.drag = Some(Drag {
            source: own.expect("it holds the press"),
            tab: held.tab(),
            space: held.space(),
            data,
            at,
            over: None,
            asked: None,
            is_behind: false,
            effect: 0,
            told: now,
            // The person may have let go before the page came to say it.
            dropped: (buttons & 1 == 0).then_some(now),
        });
        self.held = None;
        self.goes_over();
        Some(corner)
    }

    pub fn dragged(&self) -> Option<&Drag> {
        self.drag.as_ref()
    }

    /// The pointer did something in this tab while something is dragged, of which the pages hear as `goes_over` has it.
    pub(super) fn drags_on(&mut self, tab: Root, pointer: &Pointer) -> bool {
        let Some(drag) = self.drag.as_mut() else {
            return false;
        };
        if matches!(pointer.act, Act::Wheel { .. }) {
            return true;
        }
        let is_there = drag.dropped.is_none();
        if is_there {
            let is_let_go = matches!(pointer.act, Act::Release { button: 0, .. });
            let was = (drag.tab, drag.at.at);
            let act = Act::Move;
            drag.tab = tab;
            drag.at = Pointer {
                act,
                ..pointer.clone()
            };
            if is_let_go {
                drag.dropped = Some(Instant::now());
            }
            match drag.asked {
                // The document said by now what the drag does there.
                None if is_let_go && was == (tab, pointer.at) => self.drops(),
                None => self.goes_over(),
                Some(_) => drag.is_behind |= was != (tab, pointer.at),
            }
        }
        true
    }

    /// The document that would hear of the drag where the pointer is, and where it is in that.
    fn under_drag(&self) -> Option<(Root, [f64; 2])> {
        let drag = self.drag.as_ref()?;
        let at = [drag.at.at.0, drag.at.at.1];
        let is_in = |root: Root, at: [f64; 2]| {
            let size = self.size_of(root).map(f64::from);
            (0..2).all(|axis| (0.0..size[axis]).contains(&at[axis]))
        };
        if !is_in(drag.tab, at) {
            return None;
        }
        // In the tab of the source its own renderer alone hears of it.
        if self.top_of(drag.source) != Some(drag.tab) || drag.source.0 == drag.tab.0 {
            return Some((drag.tab, at));
        }
        let own = drag.space.into(at);
        is_in(drag.source, own).then_some((drag.source, own))
    }

    /// Tells the document under the pointer of the drag, and the one that it was over before that it is no more, or ends it.
    fn goes_over(&mut self) {
        let under = self.under_drag();
        let is_hidden = self.is_over_another();
        let Some(drag) = self.drag.as_mut() else {
            return;
        };
        drag.is_behind = false;
        drag.told = Instant::now();
        let (over, pointer) = (drag.over, drag.at.clone());
        // A frame of another renderer is over none, and what was under it before is so still.
        if is_hidden && drag.dropped.is_none() {
            return;
        }
        if over != under.map(|of| of.0) {
            drag.effect = 0;
            drag.over = under.map(|of| of.0);
            if let Some(over) = over {
                self.leaves(over, &pointer);
            }
            if let Some((root, at)) = under {
                let drag = self.drag.as_ref().expect("just seen");
                let data = types(&drag.data);
                self.tells_stores(vec![(root, Stores::Dragged { data })]);
                self.acts(root, Act::Drag, &pointer, at);
            }
        }
        let asked = under.and_then(|(root, at)| self.acts(root, Act::Drag, &pointer, at));
        let drag = self.drag.as_mut().expect("just seen");
        drag.asked = asked;
        if asked.is_none() && drag.dropped.is_some() {
            self.drops();
        }
    }

    /// Whether the pointer is over a frame of the tab that is not to hear of the drag: the document that it came from is in another one there.
    fn is_over_another(&self) -> bool {
        let Some(drag) = self.drag.as_ref() else {
            return false;
        };
        let is_frame = self.top_of(drag.source) == Some(drag.tab) && drag.source.0 != drag.tab.0;
        is_frame && self.under_drag().is_none()
    }

    /// Gives a document an act of the drag. Its number, or none where nobody has it.
    fn acts(&mut self, root: Root, act: Act, pointer: &Pointer, [x, y]: [f64; 2]) -> Option<u32> {
        self.acts_at += 1;
        let number = self.acts_at;
        let pointer = Pointer {
            number,
            act,
            at: Place(x, y),
            moved: Place(0.0, 0.0),
            ..pointer.clone()
        };
        let window = self.shown_with(root.0, root.1)?.window;
        let is_there = self.person_at(root.0, (window, root.1), Input::Pointer { pointer });
        is_there.then_some(number)
    }

    /// The document hears that the drag is over it no more. Chrome 159 says no place of that.
    fn leaves(&mut self, root: Root, pointer: &Pointer) {
        let pointer = Pointer {
            screen: Place(0.0, 0.0),
            buttons: 1,
            ..pointer.clone()
        };
        self.acts(root, Act::DragLeave, &pointer, [0.0; 2]);
    }

    /// A document says what the drag does over it, by the act of this number.
    pub fn drag_is(&mut self, (page, _): Root, act: u32, does: u32) {
        let Some(drag) = self.drag.as_mut() else {
            return;
        };
        let is_its = drag.over.is_some_and(|over| over.0 == page) && drag.asked == Some(act);
        if !is_its {
            return;
        }
        drag.asked = None;
        // One of those that the source allows, and no more than one.
        let does = does & drag.data.allowed;
        drag.effect = if does.count_ones() == 1 { does } else { 0 };
        if drag.is_behind {
            self.goes_over();
        } else if drag.dropped.is_some() {
            self.drops();
        }
    }

    /// The button was let go, and what is under the pointer said what that does.
    fn drops(&mut self) {
        let under = self.under_drag();
        let Some(drag) = self.drag.take() else {
            return;
        };
        if let Some(over) = drag.over {
            match under.filter(|(root, _)| *root == over && drag.effect != 0) {
                Some((root, at)) => {
                    let data = drag.data.clone();
                    self.tells_stores(vec![(root, Stores::Dragged { data })]);
                    let pointer = Pointer {
                        buttons: 1,
                        ..drag.at.clone()
                    };
                    self.acts(root, Act::Drop, &pointer, at);
                }
                None => self.leaves(over, &drag.at),
            }
        }
        self.is_dragged(drag);
    }

    /// The source hears that the drag is over, and what is under the pointer hears of that again.
    fn is_dragged(&mut self, drag: Drag) {
        let (page, document) = drag.source;
        let [x, y] = drag.space.into([drag.at.at.0, drag.at.at.1]);
        let pointer = Pointer {
            buttons: 0,
            at: Place(x, y),
            ..drag.at.clone()
        };
        let effect = drag.effect;
        self.tells(page, document, Input::DragEnds { pointer, effect });
        let pointer = Pointer {
            act: Act::Move,
            ..drag.at
        };
        self.gives_person(drag.tab, Input::Pointer { pointer });
    }

    /// The document is told that what it says is dragged is not.
    fn drag_is_over(&mut self, (page, document): Root, effect: u32) {
        if let Some((pointer, _)) = self.last_pointer.clone() {
            self.tells(page, document, Input::DragEnds { pointer, effect });
        }
    }

    /// The person gives it up, by Escape.
    pub fn drag_ends(&mut self) -> bool {
        let Some(mut drag) = self.drag.take() else {
            return false;
        };
        if let Some(over) = drag.over {
            self.leaves(over, &drag.at);
        }
        drag.effect = 0;
        self.is_dragged(drag);
        true
    }

    /// A page is gone, which a drag may have come from or be over.
    pub(super) fn drag_loses(&mut self, page: PageId) {
        match self.drag.as_mut() {
            Some(drag) if drag.source.0 == page => self.drag = None,
            Some(drag) if drag.over.is_some_and(|over| over.0 == page) => {
                (drag.over, drag.asked, drag.effect) = (None, None, 0);
            }
            _ => {}
        }
    }

    /// Tells it again where the pointer stands still, and drops where nobody answers. When that is next.
    pub fn drag_goes_on(&mut self) -> Option<Instant> {
        let due = |drag: &Drag| match drag.dropped {
            Some(at) => at + ANSWERS,
            None => drag.told + AGAIN,
        };
        let drag = self.drag.as_ref()?;
        if due(drag) <= Instant::now() {
            match (drag.dropped, drag.asked) {
                (Some(_), _) => self.drops(),
                (None, None) => self.goes_over(),
                (None, Some(_)) => {
                    self.drag.as_mut().expect("just seen").told = Instant::now();
                }
            }
        }
        self.drag.as_ref().map(due)
    }
}
