//! css-tables-3 §5 Rendering: what of a table is painted otherwise than other boxes.

use crate::border::{Borders, SIDES};
use crate::corners::Rounded;
use crate::paint::pixels;
use crate::style::Color;
use raster::list::Shape;
use renderer_css::style::Style;
use renderer_layout::fragment::{Fragment, Parts};
use renderer_layout::order::Unit;
use renderer_layout::place::Laid;
use renderer_layout::stacking::is;
use renderer_layout::style::{BoxStyle, Part};
use renderer_layout::table::model::Winner;
use renderer_layout::tree::Content;
use renderer_layout::unit::LayoutUnit;
use std::collections::BTreeSet;

const ZERO: LayoutUnit = LayoutUnit::ZERO;

/// Whether it is a row, a column or a group of them.
pub fn is_track(part: Part) -> bool {
    !matches!(part, Part::Caption | Part::Cell)
}

/// §5.2 Empty cell rendering: nothing of a cell is painted that has nothing in it.
pub fn is_hidden(style: &Style, own: &BoxStyle, fragment: &Fragment) -> bool {
    let is_empty = match &fragment.parts {
        Parts::Lines(lines) => lines.is_empty(),
        _ => fragment.numbered().next().is_none(),
    };
    own.part() == Some(Part::Cell) && is_empty && is(style.named("empty-cells"), "hide")
}

/// The style whose border is the one that is seen.
fn style_of<'a>(laid: Laid<'a>, unit: Unit, winner: &Winner) -> Option<&'a Style> {
    let mut shown = unit.shown(laid);
    for step in winner.way.iter().map_while(|step| *step) {
        shown = laid.boxes.shown(shown.kids[step as usize]?);
    }
    shown.style.as_deref()
}

/// §5.3.3.1: the collapsed borders, each along the slots that have the same one. Where two meet the wider one goes on, or both.
pub fn rules(laid: Laid<'_>, unit: Unit, gaps: &mut BTreeSet<&'static str>) -> Vec<(Shape, Color)> {
    let mut found = Vec::new();
    let fragment = unit.fragment(laid);
    let Content::Table(table) = &laid.contents.get(unit.of).content else {
        return found;
    };
    let (Some(lines), Some(slots)) = (&table.lines, &fragment.slots) else {
        return found;
    };
    let [columns, rows] = &**slots;
    let (across, down) = (columns.len(), rows.len());
    if across == 0 || down == 0 {
        return found;
    }
    let seen = |of: Option<Winner>| of.filter(|of| of.rank < 9 && of.width > ZERO);
    let flat = |row: usize, column: usize| seen(lines.down[row * across + column]);
    let upright = |row: usize, column: usize| seen(lines.across[row * (across + 1) + column]);
    let width = |of: Option<Winner>| of.map_or(ZERO, |of| of.width);
    // What a border goes before another by, and the four that meet at a corner of the slots, those across first.
    let key = |of: Option<Winner>| of.map_or((ZERO, 0), |of| (of.width, of.rank));
    let at_corner = |row: usize, column: usize| -> [Option<Winner>; 4] {
        [
            column.checked_sub(1).and_then(|column| flat(row, column)),
            (column < across).then(|| flat(row, column)).flatten(),
            row.checked_sub(1).and_then(|row| upright(row, column)),
            (row < down).then(|| upright(row, column)).flatten(),
        ]
    };
    let is_first = |own: Option<Winner>, row: usize, column: usize| {
        at_corner(row, column)
            .iter()
            .all(|other| key(own) >= key(*other))
    };
    // Where the lines between the slots are.
    let is_turned = columns[0][0] > columns[across - 1][0];
    let line_across = |column: usize| match (column == across, is_turned) {
        (true, false) => columns[across - 1][1],
        (true, true) => columns[across - 1][0],
        (false, false) => columns[column][0],
        (false, true) => columns[column][1],
    };
    let line_down = |row: usize| match row == down {
        true => rows[down - 1][1],
        false => rows[row][0],
    };
    let mut put = |winner: Winner, from: [LayoutUnit; 2], to: [LayoutUnit; 2], is_down: bool| {
        let Some(style) = style_of(laid, unit, &winner) else {
            return;
        };
        let at = [0, 1].map(|axis: usize| unit.at[axis] + from[axis].min(to[axis]));
        let size = [0, 1].map(|axis: usize| (to[axis] - from[axis]).max(from[axis] - to[axis]));
        let area = Rounded::square(pixels(at, size));
        let thick = match is_down {
            true => area.rect.right - area.rect.left,
            false => area.rect.bottom - area.rect.top,
        };
        let borders = Borders::alone(style, SIDES[usize::from(winner.side)], is_down, thick, gaps);
        found.extend(borders.shapes(area, gaps).shapes);
    };
    // How far a line goes on into a corner, or ends before it: by the half of the other one's width.
    let ends = |row: usize, column: usize, own: Winner, is_down: bool| {
        let [left, right, above, below] = at_corner(row, column);
        let [one, other] = if is_down {
            [left, right]
        } else {
            [above, below]
        };
        let half = width(one).max(width(other)).half();
        match is_first(Some(own), row, column) {
            true => half,
            false => -half,
        }
    };
    for row in 0..=down {
        let mut column = 0;
        while column < across {
            let from = column;
            let own = flat(row, from);
            column += 1;
            let Some(winner) = own else {
                continue;
            };
            while column < across && flat(row, column) == own && is_first(own, row, column) {
                column += 1;
            }
            let half = winner.width.half();
            let y = line_down(row);
            let mut sides = [line_across(from), line_across(column)];
            let more = [
                ends(row, from, winner, false),
                ends(row, column, winner, false),
            ];
            let sign = |of: LayoutUnit| if is_turned { -of } else { of };
            sides[0] -= sign(more[0]);
            sides[1] += sign(more[1]);
            let bottom = y - half + winner.width;
            put(winner, [sides[0], y - half], [sides[1], bottom], false);
        }
    }
    for column in 0..=across {
        let mut row = 0;
        while row < down {
            let from = row;
            let own = upright(from, column);
            row += 1;
            let Some(winner) = own else {
                continue;
            };
            while row < down && upright(row, column) == own && is_first(own, row, column) {
                row += 1;
            }
            let half = winner.width.half();
            let x = line_across(column);
            let top = line_down(from) - ends(from, column, winner, true);
            let bottom = line_down(row) + ends(row, column, winner, true);
            put(
                winner,
                [x - half, top],
                [x - half + winner.width, bottom],
                true,
            );
        }
    }
    found
}
