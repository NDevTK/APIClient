//! The one picker that the window may have open, as the zone knows it: which document asked for it, and by which number the window's pictures and
//! the person's acts go to it. `crate::picker` has where it stands.

use std::time::{Duration, Instant};

use apiclient_messages::Document;
use apiclient_messages::visit::{Act, Input, Picks, Size};
use raster::path::Area;

use super::{DOCUMENT, PageId, Root, Solving, State};
use crate::compose::side;
use crate::picker::{Offer, Picked};

/// HTML §6.4.1 "transient activation duration", as long as in Chrome 159.
const ACTIVE: Duration = Duration::from_secs(5);

pub(super) struct Picker {
    /// The document in the page's window or in that of a frame that its field is in.
    root: Root,
    /// By this its page knows it.
    number: u32,
    /// What it is to the renderer, once the window has a place for it.
    document: Option<Document>,
    /// Its page has the keys all the while.
    is_loose: bool,
}

impl Picker {
    pub fn is_of(&self, page: PageId) -> bool {
        self.root.0 == page
    }

    pub fn root(&self) -> Root {
        self.root
    }

    pub fn document(&self) -> Option<Document> {
        self.document
    }
}

impl Solving {
    /// A document of the page asks for a picker, which takes the place of the one before. None where the person did nothing in the page a
    /// moment ago, by the zone's own record: its renderer may say what it likes of that. One that has a picker before them may have it be of
    /// another size or in another place at any time.
    pub fn picks(&mut self, (page, of): Root, asked: &Picks) -> Option<Offer> {
        let own = self.pages.get(&page)?;
        let root = (page, own.outer_of(of));
        let is_active = own.pressed.is_some_and(|at| at.elapsed() < ACTIVE)
            || self.picker.as_ref().is_some_and(|own| own.root == root);
        self.leaves_picker();
        let tabs = self.top_of(root)?;
        self.picker = Some(Picker {
            root,
            number: asked.number,
            document: None,
            is_loose: asked.is_loose,
        });
        if !is_active {
            self.leaves_picker();
            return None;
        }
        let [left, top, right, bottom] = [
            asked.field.left,
            asked.field.top,
            asked.field.right,
            asked.field.bottom,
        ]
        .map(|at| side(at.into()));
        Some(Offer {
            top: tabs,
            of: root,
            number: asked.number,
            field: Area {
                left,
                top,
                right,
                bottom,
            },
            size: [asked.size.width, asked.size.height],
            bar: asked.bar,
            is_rtl: asked.is_rtl,
            is_loose: asked.is_loose,
        })
    }

    /// What the person did with the picker, or none of it where that is another by now.
    pub fn picked(&mut self, act: Picked) {
        let (Picked::Shown(page, number, _)
        | Picked::Left(page, number)
        | Picked::Pointer(page, number, _)) = act;
        let own = self.picker.as_ref();
        let own = own.filter(|own| own.root.0 == page && own.number == number);
        let Some(document) = own.map(|own| own.document) else {
            return;
        };
        match act {
            Picked::Shown(_, _, size) if document.is_none() => self.shows(page, number, size),
            // The window says it of each offer once.
            Picked::Shown(..) => {}
            Picked::Left(..) => self.leaves_picker(),
            Picked::Pointer(_, _, pointer) => {
                if let Some(document) = document {
                    // HTML §6.4.2: an act in the picker is one in the page, which may ask for another by it.
                    let is_press = matches!(pointer.act, Act::Press { .. });
                    if let Some(own) = self.pages.get_mut(&page).filter(|_| is_press) {
                        own.pressed = Some(Instant::now());
                    }
                    self.tells(page, document, Input::Pointer { pointer });
                }
            }
        }
    }

    fn shows(&mut self, page: PageId, number: u32, size: Size) {
        let mut document = None;
        self.does(page, |renderer, at| {
            document = Some(renderer.shows_picker(DOCUMENT, at, number, size));
        });
        if let Some(own) = &mut self.picker {
            own.document = document;
        }
    }

    /// The page says that its picker of this number is closed. Whether that was the one of the window.
    pub fn picker_gone(&mut self, page: PageId, number: u32) -> bool {
        let is_it = |own: &Picker| own.root.0 == page && own.number == number;
        let is_it = self.picker.as_ref().is_some_and(is_it);
        if is_it {
            self.leaves_picker();
        }
        is_it
    }

    /// It is closed, whoever wants that, and its page hears of it.
    pub fn leaves_picker(&mut self) {
        let Some(own) = self.picker.take() else {
            return;
        };
        let (page, root) = own.root;
        match own.document {
            Some(document) => self.tells(page, document, Input::Retires),
            None => {
                let picker = own.number;
                self.tells(page, root, Input::PickerRefused { picker })
            }
        };
    }

    /// Where the keys go that this page would have: to the picker, which has them as long as it is open.
    pub(super) fn picker_with_keys(&self, by: Root) -> Option<Root> {
        let own = self.picker.as_ref().filter(|own| !own.is_loose)?;
        let document = own.document?;
        (self.tab_of(own.root) == self.tab_of(by)).then_some((own.root.0, document))
    }

    /// It is gone with the document that its field is in.
    pub(super) fn sweeps_picker(&mut self) {
        let is_there = |root: Root| {
            let page = self.pages.get(&root.0);
            page.is_some_and(|page| {
                let is_live = page
                    .visit
                    .as_ref()
                    .is_some_and(|of| of.state != State::Ends);
                is_live && page.roots.contains_key(&root.1)
            })
        };
        if self.picker.as_ref().is_some_and(|own| !is_there(own.root)) {
            self.picker = None;
        }
    }
}
