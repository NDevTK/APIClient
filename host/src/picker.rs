//! The picker of a field in the window: HTML §4.10.5.4 "show the picker, if applicable". Its renderer draws it as a document of its own, as
//! Blink's PagePopup is one, and here is where it stands: over the page and over the frames in it.
//!
//! A page draws in it what it likes, also over a frame of another origin, whose person may take the one for the other. So it is seen within these
//! bounds: one in a window; only of a page that the person pressed something in a moment ago, by the zone's own record; beside its field,
//! where the zone's record of the frames has that; within the page's area, and never over what the browser draws; and until the person
//! presses something else.

use apiclient_messages::visit::{Pointer, Size};
use raster::path::Area;

use crate::compose::side;
use crate::embeds::TabView;
use crate::page_view::{PageView, Picture, Place, Sees};
use crate::solving::{PageId, Root};

/// A picker that a page asks for.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Offer {
    /// The document of the tab, and that of the field's renderer that is it or a frame of it shows.
    pub top: Root,
    pub of: Root,
    /// By this that page knows it.
    pub number: u32,
    /// What is seen of the field, from the corner of that window.
    pub field: Area,
    pub size: [u32; 2],
    /// How much wider it is where it is lower than that.
    pub bar: u32,
    pub is_rtl: bool,
    /// The page has the keys all the while, and the pointer where that is elsewhere.
    pub is_loose: bool,
}

/// What the person does with it.
pub enum Picked {
    /// It has a place, of this size.
    Shown(PageId, u32, Size),
    /// It has none, or they left it.
    Left(PageId, u32),
    Pointer(PageId, u32, Pointer),
}

/// `adjustWindowRect` of Blink's picker_common.js for a list, with the page's area for the screen: below the field, or above it where that has more
/// room and the list needs that, and from the field's left side on, or to its right one. None where nothing of it would be seen.
pub fn placed(offer: &Offer, field: Area, room: Area) -> Option<Area> {
    let whole = |size: u32| side(size.into());
    let [below, above] = [room.bottom - field.bottom, field.top - room.top]
        .map(|space| space.clamp(0, room.height().max(0)));
    let wanted = whole(offer.size[1]);
    let is_above = wanted > below && below < above;
    let height = wanted.min(if is_above { above } else { below });
    let bar = if height < wanted { offer.bar } else { 0 };
    let width = whole(offer.size[0].saturating_add(bar)).min(room.width());
    if width <= 0 || height <= 0 {
        return None;
    }
    let left = field.left;
    let from_right = field.right - width;
    let is_right = from_right >= room.left && (left + width > room.right || offer.is_rtl);
    let left = if is_right { from_right } else { left };
    // Of a field that is half out of the page's area too.
    let left = left.clamp(room.left, room.right - width);
    let top = if is_above {
        field.top - height
    } else {
        field.bottom
    };
    let top = top.clamp(room.top, room.bottom - height);
    Some(Area {
        left,
        top,
        right: left + width,
        bottom: top + height,
    })
}

/// The one that is open in a window.
pub struct Open {
    pub offer: Offer,
    view: PageView,
    /// Where it is, which has the size that its page was told.
    place: Area,
}

impl Open {
    /// Gives it a place in this tab, if it has one there.
    pub fn new(offer: Offer, tab: &TabView) -> Option<Open> {
        let field = tab.area_of(offer.of, offer.field)?;
        let place = placed(&offer, field, tab.page.seen())?;
        let mut view = PageView::default();
        view.place(as_place(place));
        Some(Open { offer, view, place })
    }

    pub fn size(&self) -> Size {
        let Place { width, height, .. } = as_place(self.place);
        Size { width, height }
    }

    /// Its page scrolled below it: it goes with its field, and is as large as before.
    pub fn follows(&mut self, tab: &TabView) {
        let field = tab.area_of(self.offer.of, self.offer.field);
        let as_large = |place: &Area| {
            [place.width(), place.height()] == [self.place.width(), self.place.height()]
        };
        let place = field.and_then(|field| placed(&self.offer, field, tab.page.seen()));
        if let Some(place) = place.filter(as_large).filter(|place| *place != self.place) {
            self.place = place;
            self.view.place(as_place(place));
        }
    }

    pub fn show(&mut self, picture: Picture) {
        // One of the picker before may still come.
        if picture.of.0 == self.offer.of.0 {
            self.view.show(Some(picture));
        }
    }

    pub fn place(&self) -> Area {
        self.place
    }

    pub fn view(&mut self) -> &mut PageView {
        &mut self.view
    }

    pub fn sees(&mut self) -> Option<Sees> {
        self.view.sees()
    }

    pub fn holds(&self, at: (f64, f64)) -> bool {
        self.view.holds(at)
    }
}

/// An area of a window, which has none of its sides before that.
fn as_place(of: Area) -> Place {
    let whole = |side: i32| u32::try_from(side).unwrap_or(0);
    Place {
        left: whole(of.left),
        top: whole(of.top),
        width: whole(of.width()),
        height: whole(of.height()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use apiclient_messages::Document;

    fn offer(size: [u32; 2], is_rtl: bool) -> Offer {
        Offer {
            top: (PageId::for_test(1), Document(1)),
            of: (PageId::for_test(1), Document(1)),
            number: 1,
            field: area([0; 4]),
            size,
            bar: 15,
            is_rtl,
            is_loose: false,
        }
    }

    const fn area([left, top, right, bottom]: [i32; 4]) -> Area {
        Area {
            left,
            top,
            right,
            bottom,
        }
    }

    const ROOM: Area = area([0, 100, 800, 600]);

    #[test]
    fn a_list_stands_below_its_field_or_above_it() {
        let of = |size, is_rtl, field| {
            let found = placed(&offer(size, is_rtl), area(field), ROOM);
            found.map(|of| [of.left, of.top, of.right, of.bottom])
        };
        let field = [40, 160, 200, 180];
        assert_eq!(of([170, 90], false, field), Some([40, 180, 210, 270]));
        // From the right side on, where it does not fit or is written so.
        assert_eq!(
            of([170, 90], true, [340, 160, 500, 180]),
            Some([330, 180, 500, 270])
        );
        assert_eq!(
            of([170, 90], false, [640, 160, 799, 180]),
            Some([629, 180, 799, 270])
        );
        // Above, where that has more room and it needs it.
        assert_eq!(
            of([170, 90], false, [40, 540, 200, 560]),
            Some([40, 450, 210, 540])
        );
        // As high as there is room, with its bar.
        assert_eq!(of([170, 900], false, field), Some([40, 180, 225, 600]));
        assert_eq!(
            of([170, 900], false, [40, 540, 200, 560]),
            Some([40, 100, 225, 540])
        );
    }

    #[test]
    fn a_list_never_leaves_the_page() {
        let sizes = [[170, 90], [5000, 5000], [1, 1], [u32::MAX; 2]];
        let fields = [
            [0, 0, 10, 50],
            [-500, 90, -300, 110],
            [790, 590, 5000, 9000],
            [-100, -100, 9000, 9000],
            [300, 700, 200, 650],
        ];
        for size in sizes {
            for field in fields {
                for is_rtl in [false, true] {
                    let Some(place) = placed(&offer(size, is_rtl), area(field), ROOM) else {
                        continue;
                    };
                    assert_eq!(place.meet(ROOM), place, "{size:?} {field:?}");
                    assert!(!place.is_empty());
                }
            }
        }
    }
}
