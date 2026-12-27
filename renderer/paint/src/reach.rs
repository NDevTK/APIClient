//! PaintLayer::LocalBoundingBoxIncludingSelfPaintingDescendants: the box that the areas of an element's filter are shares of. It is around all
//! that is in the element, so it is known once all of that was met, and the steps are made again by it then.
//!
//! Residual. Not covered: what an outline, a text that is larger than its line or a filter in the element adds to that. The next diff builds:
//! each where it is painted. Absence shows as: the area of such a filter a few pixels too small.

use crate::filter;
use crate::paint::{Drawing, Page, pixels};
use crate::shadow;
use raster::list::{Paint, Shape};
use raster::path::Rect;
use renderer_css::style::Style;
use renderer_layout::order::{Found, Unit};
use renderer_svg::tree::Tree;

/// A box with such a filter, the group that has it, and what was met in it.
pub(crate) struct Reach {
    unit: Unit,
    group: u32,
    area: Option<Rect>,
    /// All that is in it was met.
    is_over: bool,
}

impl Drawing {
    /// The unit stands in a group with an element of a filter.
    pub(crate) fn begins_reach(&mut self, unit: Unit) {
        let group = unit.space.group.expect("a filter has a group");
        self.reaches.push(Reach {
            unit,
            group,
            area: None,
            is_over: false,
        });
        // It may show something where the box shows nothing.
        let (nothing, nowhere) = (Paint::Color([0; 4]), Shape::Rect(Rect::default()));
        self.put_with((unit.space, unit.clip), nowhere, nothing);
    }

    /// Whether what is met may be in one.
    pub(crate) fn is_reached(&self) -> bool {
        self.reaches.iter().any(|reach| !reach.is_over)
    }

    /// All that is in the unit was met.
    pub(crate) fn leaves(&mut self, unit: Unit) {
        for reach in &mut self.reaches {
            reach.is_over |= Some(reach.group) == unit.space.group;
        }
    }

    /// A box, or a part of one that lines have, was met. What a box between cuts does not count.
    pub(crate) fn reaches(&mut self, found: &Found, unit: Unit, area: Rect, style: Option<&Style>) {
        if !self.is_reached() || unit.clip.is_some() || area.is_empty() {
            return;
        }
        let own = style.map_or(area, |style| shadow::around(style, area));
        let groups = &self.painted.list.groups;
        let is_in = |group: u32| {
            let parent = |at: &u32| groups[*at as usize].parent;
            std::iter::successors(unit.space.group, parent).any(|at| at == group)
        };
        for reach in &mut self.reaches {
            if !is_in(reach.group) {
                continue;
            }
            let mut area = own;
            let mut at = unit.space.transform;
            while at != reach.unit.space.transform
                && let Some(own) = at
            {
                let own = &found.transforms[own as usize];
                (area, at) = (filter::mapped(&own.map, area), own.parent);
            }
            reach.area = Some(reach.area.map_or(area, |all| all.with(area)));
        }
    }

    pub(crate) fn meets(&mut self, page: Page<'_>, found: &Found, unit: Unit) {
        if !self.is_reached() {
            return;
        }
        let area = pixels(unit.at, unit.fragment(page.laid).size);
        let style = unit.shown(page.laid).style.as_deref();
        self.reaches(found, unit, area, style);
    }

    /// All was met.
    pub(crate) fn end_reaches(&mut self, page: Page<'_>) {
        for Reach {
            unit, group, area, ..
        } in std::mem::take(&mut self.reaches)
        {
            let shown = unit.own_shown(page.laid).style.as_deref();
            let style = shown.expect("a box with a filter has a style");
            let own = pixels(unit.at, unit.fragment(page.laid).size);
            let subject = &mut filter::Subject {
                tree: &Tree { laid: page.laid },
                element: unit.shown(page.laid).of,
                bounds: &mut || area.unwrap_or(own),
                corner: [own.left, own.top],
                port: [own.right - own.left, own.bottom - own.top],
                is_drawn: false,
            };
            let steps = filter::steps(style, "filter", subject);
            let filters = self.painted.list.groups[group as usize]
                .filters
                .as_deref_mut();
            if let (Ok(steps), Some(filters)) = (steps, filters) {
                filters.steps = steps.unwrap_or_default();
            }
        }
    }
}
