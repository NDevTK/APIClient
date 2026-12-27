//! css-multicol-1 §4 Column gaps and rules: the lines between the columns of a container.
//!
//! Residual. Not covered: css-gaps-1, by which there are rules in a grid and a flex container, and several in turn. The next diff builds:
//! the lists of `column-rule-*`. Absence shows as: a grid with rules that has none.

use crate::border::{Borders, wide};
use crate::corners::Rounded;
use crate::paint::pixels;
use crate::style::Color;
use raster::list::Shape;
use renderer_css::style::Style;
use renderer_layout::fragment::Parts;
use renderer_layout::order::Unit;
use renderer_layout::place::Laid;
use renderer_layout::unit::LayoutUnit;
use std::collections::BTreeSet;

const RULE: [&str; 3] = [
    "column-rule-width",
    "column-rule-style",
    "column-rule-color",
];

/// One in the middle between any two columns that are there, as high as they are.
pub fn rules(
    laid: Laid<'_>,
    unit: Unit,
    style: &Style,
    gaps: &mut BTreeSet<&'static str>,
) -> Vec<(Shape, Color)> {
    let mut found = Vec::new();
    let Some(thick) = wide(style, RULE) else {
        return found;
    };
    let half = LayoutUnit::of(thick / 2.0);
    for (_, at, row) in unit.fragment(laid).numbered() {
        let Some(row) = row.map(|row| laid.layouter.get(row)) else {
            continue;
        };
        let Parts::Columns(columns) = &row.parts else {
            continue;
        };
        for pair in columns.windows(2) {
            let ends = [&pair[0], &pair[1]].map(|(by, id)| {
                let width = laid.layouter.get(*id).size[0];
                [by[0], by[0] + width]
            });
            // The columns go to the left where the text does.
            let [one, other] = if ends[0][0] < ends[1][0] {
                ends
            } else {
                [ends[1], ends[0]]
            };
            let middle = (one[1] + other[0]).half();
            let corner = [unit.at[0] + at[0] + middle - half, unit.at[1] + at[1]];
            let area = pixels(corner, [half + half, row.size[1]]);
            let width = area.right - area.left;
            let borders = Borders::alone(style, RULE, true, width, gaps);
            found.extend(borders.shapes(Rounded::square(area), gaps).shapes);
        }
    }
    found
}
