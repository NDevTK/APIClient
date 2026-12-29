//! Where the texts of a page of the browser's own stand, for who shows them elsewhere: each is an element of the body with a number as its id.

use renderer_dom::{Kind, Node, QName, Tree, attributes, node};
use renderer_heap::Ref;
use renderer_js::store::Name;
use renderer_js::text;
use renderer_layout::lines::{Faces, There, Units};
use renderer_web::boxes::View;

pub struct Line {
    pub number: u32,
    /// Left, top, right and bottom on the page.
    pub at: [f32; 4],
    /// Of a `pre` that is one text its characters: that is one which is written in.
    pub letters: Vec<Letter>,
}

/// From where to where a character goes, from the left of its line on.
pub struct Letter {
    pub left: f32,
    pub right: f32,
    pub is_rtl: bool,
}

/// Those of a page, once the faces of what is written in are there.
pub fn all(view: &View<'_>, body: Ref<Node>, faces: &mut dyn Faces) -> Result<Vec<Line>, There> {
    let laid = view.laid();
    let (store, mem) = (laid.store, laid.mem);
    let mut missing = None;
    let mut advances = |style: &_, text: &[u16], units: Units| {
        let mut to = Vec::new();
        match faces.there(style, text) {
            There::Yes => _ = faces.advances(style, text, units, &mut to),
            there => {
                missing = Some(there);
                to.resize(units.range.len(), 0.0);
            }
        }
        to
    };
    let elements = node::children(mem, body).filter(|r| mem.get(*r).is_a(Kind::Element));
    let mut line = |r: Ref<Node>| {
        let id = attributes::get(mem, r, QName::plain(Name::ID))?;
        let id: Vec<u16> = text::whole(store, mem, id).units().collect();
        let number = String::from_utf16(&id).ok()?.parse().ok()?;
        let [left, top, width, height] = *view.rects(r).first()?;
        let mut kids = node::children(mem, r);
        let only = kids.next().filter(|_| kids.next().is_none());
        let is_written = mem.get(r).name() == QName::html(Name::PRE);
        let only = only.filter(|r| is_written && mem.get(*r).is_a(Kind::Text));
        let letters = only.map_or(Vec::new(), |of| {
            let units = text::units(store, mem, mem.get(of).data());
            let letters = laid.letters(of, &mut advances);
            // The second unit of a character is none by itself.
            let is_first = |unit: &u16| !(0xDC00..0xE000).contains(unit);
            let own = units.iter().zip(letters).filter(|(unit, _)| is_first(unit));
            own.map(|(_, (ends, is_rtl))| {
                let [left, right] = ends.map(|side| (side - left) as f32);
                Letter {
                    left,
                    right,
                    is_rtl,
                }
            })
            .collect()
        });
        Some(Line {
            number,
            at: [left, top, left + width, top + height].map(|side| side as f32),
            letters,
        })
    };
    let all = elements.filter_map(&mut line).collect();
    missing.map_or(Ok(all), Err)
}
