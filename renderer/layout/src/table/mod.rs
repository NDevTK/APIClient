//! css-tables-3 §3 Layout. Like that of `flex` it is one function of what is known of the cells: what it still needs of them it asks for at
//! once and begins again when that is there.
//!
//! Residual. Not covered: a table in a writing mode that is vertical, and rows that go to the next page. The next diff builds: the axes of
//! `flow` for both. Absence shows as: a table on its side that is laid out as if it stood.

mod columns;
pub mod model;
mod rows;

use crate::columns::page::Broken;
use crate::flow::{Frame, Layouter, Set, Space, State, bars, bordered, edges, left_of};
use crate::fragment::{Extent, Fragment, FragmentId, Loose, Point};
use crate::place::Area;
use crate::store::{BoxId, Contents};
use crate::style::{
    BOTTOM, BoxStyle, LEFT, Length, Part, RIGHT, Size, Standing, TOP, TableStyle, VerticalAlign,
};
use crate::tree::Content;
use crate::unit::LayoutUnit;
use columns::{Want, distributed, ends, fixed, shared, spread};
use model::{Cell, Range, Table};
use rows::{For, Row, grow};
use std::sync::Arc;

const ZERO: LayoutUnit = LayoutUnit::ZERO;

/// From where to where each of some tracks goes that stand one behind the other, and the end of the last. One that is gone is a place at the
/// end of what is before it.
fn lined_up(
    top: LayoutUnit,
    sizes: impl Iterator<Item = (LayoutUnit, bool)>,
    spacing: LayoutUnit,
) -> (Vec<[LayoutUnit; 2]>, LayoutUnit) {
    let mut end = None;
    let mut one = |(size, is_gone): (LayoutUnit, bool)| {
        if is_gone {
            return [end.unwrap_or(top); 2];
        }
        let from = end.map_or(top, |end| end + spacing);
        end = Some(from + size);
        [from, from + size]
    };
    let all = sizes.map(&mut one).collect();
    (all, end.unwrap_or(top))
}

/// Where the tracks of an axis stand, the spaces between them left out, from the first one on.
struct Tracks {
    /// From where to where each goes.
    all: Vec<[LayoutUnit; 2]>,
    /// The spaces before the first, between all and behind the last too.
    whole: LayoutUnit,
}

impl Tracks {
    fn new(sizes: impl Iterator<Item = (LayoutUnit, bool)>, spacing: LayoutUnit) -> Tracks {
        let (all, end) = lined_up(spacing, sizes, spacing);
        let whole = if all.is_empty() { ZERO } else { end + spacing };
        Tracks { all, whole }
    }

    /// From the first of some to the end of the last. Where they are none it is a place.
    fn area(&self, [from, to]: Range) -> [LayoutUnit; 2] {
        let to = (to as usize).min(self.all.len());
        let from = (from as usize).min(to);
        match self.all.get(from..to) {
            Some([first, .., last]) => [first[0], last[1].max(first[1])],
            Some([one]) => *one,
            _ => [self.whole; 2],
        }
    }
}

fn length(size: &Size) -> Option<LayoutUnit> {
    match size {
        Size::Of(Length::Of(length)) => Some(*length),
        _ => None,
    }
}

fn percent(size: &Size) -> Option<f32> {
    match size {
        Size::Of(Length::Percent(percent)) => Some(percent.get()),
        _ => None,
    }
}

/// The share that a width asks for, which a greatest width may lessen: §3.8.2 "percentage contributions".
fn share(style: &BoxStyle) -> Option<f32> {
    let own = percent(&style.size[0])?;
    Some(percent(&style.most[0]).map_or(own, |most| own.min(most)))
}

fn says(style: &BoxStyle) -> &TableStyle {
    style
        .table
        .as_deref()
        .expect("a table and its parts say so")
}

fn spacing(style: &BoxStyle) -> Point {
    let says = says(style);
    if says.is_collapsed {
        [ZERO; 2]
    } else {
        says.spacing
    }
}

fn is_fixed(style: &BoxStyle) -> bool {
    says(style).is_fixed && style.size[0] != Size::Auto
}

/// Where a cell has its content in its height: css-align-3 §5.1.1, where `normal` is what `vertical-align` says and any other word of
/// that is `baseline`.
fn stands(style: &BoxStyle) -> Standing {
    match (&style.standing, &style.align) {
        (Some((standing, _)), _) => *standing,
        (None, VerticalAlign::Top) => Standing::Top,
        (None, VerticalAlign::Middle) => Standing::Middle,
        (None, VerticalAlign::Bottom) => Standing::Bottom,
        _ => Standing::Baseline,
    }
}

/// How much is below the content of a cell.
fn below(style: &BoxStyle, fragment: &Fragment) -> LayoutUnit {
    style.border[BOTTOM] + fragment.padding[BOTTOM] + fragment.bars[1]
}

/// §3.10.2: the first baseline of a cell, or where its content ends. As in Chrome 159 one with nothing in it has none.
fn baseline(fragment: &Fragment) -> Option<LayoutUnit> {
    let end = (!fragment.parts.is_empty()).then_some(fragment.ends[1]);
    fragment.baselines[0].or(end)
}

/// A section as it is given its height.
struct High {
    rows: Range,
    height: LayoutUnit,
    percent: Option<f32>,
    /// A length says how high it is.
    is_fixed: bool,
    /// The head above all others, or the foot below them.
    is_end: bool,
}

/// The rows as they are being given their heights, and the sections that they stand in.
struct Down {
    rows: Vec<Row>,
    sections: Vec<High>,
    spacing: LayoutUnit,
}

impl Down {
    fn new(contents: &Contents, table: &Table, rows: Vec<Row>, spacing: LayoutUnit) -> Down {
        let mut down = Down {
            rows,
            sections: Vec::new(),
            spacing,
        };
        let count = table.sections.len();
        for (at, section) in table.sections.iter().enumerate() {
            let says: &BoxStyle = &contents.get(section.id).style;
            let own = down.of_rows(section.rows);
            let said = length(&says.size[1]);
            down.sections.push(High {
                rows: section.rows,
                height: own,
                percent: percent(&says.size[1]).filter(|percent| *percent > 0.0),
                is_fixed: said.is_some(),
                is_end: at == 0 && section.part == Part::Head
                    || at + 1 == count && section.part == Part::Foot,
            });
            if let Some(said) = said.filter(|said| *said > own) {
                down.grow(at, said);
            }
        }
        down
    }

    /// How high rows are together.
    fn of_rows(&self, [from, to]: Range) -> LayoutUnit {
        let rows = &self.rows[from as usize..to as usize];
        let own: LayoutUnit = rows.iter().map(|row| row.height).sum();
        own + self.spacing.of_many((to - from).saturating_sub(1))
    }

    /// Has a section be so high.
    fn grow(&mut self, at: usize, height: LayoutUnit) {
        let section = &mut self.sections[at];
        section.height = height;
        let [from, to] = section.rows.map(|row| row as usize);
        grow(&mut self.rows[from..to], height, self.spacing, For::Whole);
    }

    /// Has a table be so high within its borders. The sections that ask for a share have that first. Chrome 159 gives what is left to
    /// those between head and foot, if there are any, and among those to the ones that say no height, as high as they are.
    fn fill(&mut self, whole: LayoutUnit) {
        let sections = &self.sections;
        let whole = whole - self.spacing.of_many(sections.len() as u32 + 1);
        let mut rest = whole - sections.iter().map(|section| section.height).sum();
        if rest <= ZERO || sections.is_empty() {
            return;
        }
        let mut heights: Vec<LayoutUnit> = sections.iter().map(|own| own.height).collect();
        let lacks = |own: &High| {
            let share = own.percent.map_or(ZERO, |percent| whole.percent(percent));
            (share - own.height).or_zero()
        };
        let lacks: Vec<LayoutUnit> = sections.iter().map(lacks).collect();
        let part = rest.min(lacks.iter().copied().sum());
        if part > ZERO {
            for (height, more) in heights.iter_mut().zip(shared(part, &lacks)) {
                *height += more;
            }
            rest -= part;
        }
        let bodies = sections.iter().any(|section| !section.is_end);
        let kind = |section: &High| match (section.percent, section.is_fixed) {
            (Some(_), _) => 2,
            (None, is_fixed) => u8::from(is_fixed),
        };
        let open = (0..sections.len()).filter(|at| !bodies || !sections[*at].is_end);
        let first = open.clone().map(|at| kind(&sections[at])).min();
        let open: Vec<usize> = open
            .filter(|at| Some(kind(&sections[*at])) == first)
            .collect();
        let weights: Vec<LayoutUnit> = open.iter().map(|at| heights[*at]).collect();
        for (at, more) in open.into_iter().zip(shared(rest, &weights)) {
            heights[at] += more;
        }
        for (at, height) in heights.into_iter().enumerate() {
            if height > self.sections[at].height {
                self.grow(at, height);
            }
        }
    }

    /// From where to where each row goes and each section, and how much all take. Where there is no column there are no spaces.
    fn stand(&self, table: &Table, is_gone: impl Fn(&model::Row) -> bool) -> Places {
        let spacing = match table.columns.is_empty() {
            true => ZERO,
            false => self.spacing,
        };
        let mut stand = Places::default();
        let mut at = ZERO;
        for section in &self.sections {
            let [from, to] = section.rows.map(|row| row as usize);
            if from == to {
                stand.sections.push([at, at + section.height]);
                at += section.height;
                continue;
            }
            let top = at + spacing;
            let sizes = self.rows[from..to].iter().zip(&table.rows[from..to]);
            let sizes = sizes.map(|(row, model)| (row.height, is_gone(model)));
            let (rows, end) = lined_up(top, sizes, spacing);
            stand.rows.extend(rows);
            at = end;
            stand.sections.push([top, at]);
        }
        stand.whole = if table.rows.is_empty() {
            at
        } else {
            at + spacing
        };
        stand
    }
}

#[derive(Default)]
struct Places {
    rows: Vec<[LayoutUnit; 2]>,
    sections: Vec<[LayoutUnit; 2]>,
    whole: LayoutUnit,
}

impl Places {
    /// css-break-3 §4.1: moves each row to the next column that has no room in its own. By how much more all are high.
    ///
    /// Residual. Not covered: a row that is higher than a column, which is cut through its lines, and the head that each column would begin
    /// with. The next diffs build: the breaks of a cell, and a head for each fragment. Absence shows as: a long table in columns with one
    /// head.
    fn broken(&mut self, table: &Table, broken: &mut Broken, corner: LayoutUnit) -> LayoutUnit {
        let tall = self.rows.iter().map(|[top, end]| *end - *top).max();
        broken.broke.tall = broken.broke.tall.max(tall.unwrap_or(ZERO));
        let Some(page) = broken.page else {
            return ZERO;
        };
        let was = self.whole;
        let tail = self.rows.last().map(|[_, end]| was - *end);
        let mut by = ZERO;
        // Where what is above a row ends.
        let mut above = corner;
        for (row, [top, end]) in self.rows.iter_mut().enumerate() {
            let (y, height) = (corner + *top + by, *end - *top);
            let is_first = row == 0 && page.is_first;
            // As in Chrome 159 the spacing before a row that begins a column is cut off, as a margin is.
            let next = page.end(above);
            let is_out = if is_first {
                page.at + y >= page.high(ZERO)
            } else {
                y > next && next > above
            };
            let mut place = y;
            if is_out {
                place = if is_first { page.next(ZERO) } else { next };
            } else if !page.within(y).is_zero() && !page.holds(y, height) {
                place = page.next(y);
            }
            if place != y {
                let (at, over) = match (is_first, is_out) {
                    (true, _) => (ZERO, page.at + y + height - page.high(ZERO)),
                    (false, true) => (above, height),
                    (false, false) => (y, page.over(y, height)),
                };
                broken.broke.lacks(page, at, over);
                broken.broke.is_pushed |= row == 0 && !page.is_first;
                broken.broke.breaks(page, at, is_first);
                by += place - y;
            }
            (*top, *end) = (*top + by, *end + by);
            above = corner + *end;
        }
        let mut last = ZERO;
        for (section, own) in table.sections.iter().zip(&mut self.sections) {
            let rows = self
                .rows
                .get(section.rows[0] as usize..section.rows[1] as usize);
            *own = match rows {
                Some([first, .., last]) => [first[0], last[1].max(first[1])],
                Some([one]) => *one,
                _ => [last, last + own[1] - own[0]],
            };
            last = own[1];
        }
        self.whole += by;
        if tail.is_some_and(|tail| above + tail > page.end(above)) {
            // The spacing below the last row ends with its column.
            self.whole = page.end(above) - corner;
        }
        self.whole - was
    }

    /// From the first of some rows to the end of the last.
    fn area(&self, [from, to]: Range) -> [LayoutUnit; 2] {
        match self.rows.get(from as usize..to as usize) {
            Some([first, .., last]) => [first[0], last[1].max(first[1])],
            Some([one]) => *one,
            _ => [self.whole; 2],
        }
    }
}

impl Layouter {
    /// §3.8.2 Computing Cell Measures. None where its content is measured first.
    fn cell_wants(
        &self,
        waits: &mut Vec<Frame>,
        contents: &Contents,
        cell: &Cell,
        is_fixed: bool,
    ) -> Option<Want> {
        let node = contents.get(cell.id);
        let style: &BoxStyle = &node.style;
        let sides = edges(style, [ZERO; 2]);
        let around = sides[LEFT] + sides[RIGHT] + bars(style.overflow, &style.bars, [false; 2])[0];
        let own = length(&style.size[0]).map(|width| bordered(style, width, around));
        let [least, most] = [&style.least[0], &style.most[0]]
            .map(|size| length(size).map(|width| bordered(style, width, around)));
        let percent = share(style).filter(|own| is_fixed || *own > 0.0);
        let beside = match percent.is_some() && cell.wide == 1 && !style.by_border {
            true => sides[LEFT] + sides[RIGHT],
            false => ZERO,
        };
        if is_fixed {
            let own = own.map(|own| most.map_or(own, |most| own.min(most)));
            return Some(Want {
                least: own.unwrap_or(ZERO),
                most: own.unwrap_or(ZERO),
                percent,
                beside,
                is_fixed: own.is_some(),
            });
        }
        let content = self.wanted_widths(waits, cell.id)?;
        let content = content.map(|width| width + around);
        let mut smallest = content[0];
        if let Some(own) = own.filter(|_| cell.is_whole) {
            smallest = smallest.max(own);
        }
        let smallest = most.map_or(smallest, |most| smallest.min(most));
        let smallest = smallest.max(least.unwrap_or(ZERO));
        let largest = own.unwrap_or(content[1]);
        let largest = most.map_or(largest, |most| largest.min(most));
        Some(Want {
            least: smallest,
            most: largest.max(smallest),
            percent,
            beside,
            is_fixed: own.is_some(),
        })
    }

    /// §3.8.3 Computing Column Measures: what each column asks for, or none and what is to be measured first.
    fn column_wants(
        &self,
        waits: &mut Vec<Frame>,
        contents: &Contents,
        style: &BoxStyle,
        table: &Table,
    ) -> Vec<Want> {
        let is_fixed = is_fixed(style);
        let of_column = |column: &model::Column| {
            let Some(style) = column.width(is_fixed) else {
                return Want::default();
            };
            let least = length(&style.least[0]).unwrap_or(ZERO);
            let own = length(&style.size[0]).map(|own| own.max(least));
            Want {
                least: if is_fixed {
                    own.unwrap_or(least)
                } else {
                    least
                },
                most: own.unwrap_or(least),
                percent: share(style).filter(|own| *own > 0.0),
                beside: ZERO,
                is_fixed: own.is_some(),
            }
        };
        let mut wants: Vec<Want> = table.columns.iter().map(of_column).collect();
        let said: Vec<bool> = wants
            .iter()
            .map(|want| want.is_fixed || want.percent.is_some())
            .collect();
        let mut wide = Vec::new();
        for cell in &table.cells {
            if is_fixed && cell.rows[0] > 0 {
                continue;
            }
            let Some(want) = self.cell_wants(waits, contents, cell, is_fixed) else {
                continue;
            };
            let [from, to] = cell.columns.map(|column| column as usize);
            match cell.wide {
                // In fixed mode a column that says how wide it is goes before a cell.
                1 if is_fixed && said[from] => {}
                1 => wants[from].take(&want),
                _ => wide.push((cell.wide, from, to, want)),
            }
        }
        if !waits.is_empty() {
            return Vec::new();
        }
        wide.sort_by_key(|(wide, from, ..)| (*wide, *from));
        for (_, from, to, want) in wide {
            if is_fixed {
                let count = to - from;
                let between = spacing(style)[0].of_many(count as u32 - 1);
                let each = |own: LayoutUnit| shared((own - between).or_zero(), &vec![ZERO; count]);
                let (least, most) = (each(want.least), each(want.most));
                for ((column, least), most) in (from..to).zip(least).zip(most) {
                    if !said[column] {
                        wants[column].take(&Want {
                            least,
                            most,
                            percent: want.percent.map(|percent| percent / count as f32),
                            ..want
                        });
                    }
                }
                continue;
            }
            spread(&mut wants[from..to], &want, spacing(style)[0]);
        }
        if !is_fixed {
            // All shares are of one whole: §3.8.3 "intrinsic percentage width of a column".
            let mut left = 100.0f32;
            for percent in wants.iter_mut().filter_map(|want| want.percent.as_mut()) {
                *percent = percent.min(left);
                left -= *percent;
            }
        }
        wants
    }

    /// How wide a table is within its borders with each line cut where it may be and with none, or the frames that find what it needs first.
    pub(crate) fn table_widths(
        &self,
        contents: &Contents,
        id: BoxId,
        table: &Table,
    ) -> Result<Point, Vec<Frame>> {
        let style: &BoxStyle = &contents.get(id).style;
        let mut waits = Vec::new();
        let wants = self.column_wants(&mut waits, contents, style, table);
        let mut captions = ZERO;
        for kid in &table.kids {
            if contents.get(*kid).style.part() == Some(Part::Caption) {
                let own = self.contribution(&mut waits, contents, *kid);
                captions = captions.max(own.map_or(ZERO, |own| own[0]));
            }
        }
        if !waits.is_empty() {
            return Err(waits);
        }
        let count = table.columns.len() as u32;
        let spaces = match count {
            0 => ZERO,
            count => spacing(style)[0].of_many(count + 1),
        };
        let sides = edges(style, [ZERO; 2]);
        let around = sides[LEFT] + sides[RIGHT];
        let [least, most] = ends(&wants, true).map(|own| own + spaces);
        let least = least.max(captions - around);
        Ok([least, most.max(least)])
    }

    /// Puts the parts of a table into its `state`: how far down its last part goes, or the frames that are to run before this is asked
    /// again.
    pub(crate) fn table(
        &mut self,
        contents: &Contents,
        state: &mut State,
        space: Space,
        table: &Table,
        is_rtl: bool,
    ) -> Result<LayoutUnit, Vec<Frame>> {
        let style = state.style.clone();
        let gaps = spacing(&style);
        let mut waits = Vec::new();
        let wants = self.column_wants(&mut waits, contents, &style, table);
        if !waits.is_empty() {
            return Err(waits);
        }
        let count = wants.len() as u32;
        let spaces = if count == 0 {
            ZERO
        } else {
            gaps[0].of_many(count + 1)
        };
        let room = (state.inner.width - spaces).or_zero();
        let widths = match is_fixed(&style) {
            true => fixed(&wants, room),
            false => distributed(&wants, room),
        };
        // Residual. Not covered: a cell that is cut where a column is gone. The next diff builds: a clip of its own for such a cell.
        // Absence shows as: the text of a hidden column over the next one.
        let gone = table.columns.iter().map(model::Column::is_gone);
        let across = Tracks::new(widths.iter().copied().zip(gone), gaps[0]);
        let there = Tracks::new(widths.iter().map(|width| (*width, false)), gaps[0]);
        let own_width = state.width - (there.whole - across.whole);

        // §3.11: the captions, as wide as the table.
        let within = |width: LayoutUnit, sets: [Set; 2], above: LayoutUnit| Space {
            width,
            height: None,
            is_item: sets != [Set::Own; 2],
            sets,
            above,
            ..state.inner
        };
        // As in Chrome 159 a percentage of a cell's padding is one of the sections' width, but for the height of its row one of the
        // table's within its paddings.
        let in_cell = |sets: [Set; 2], above: LayoutUnit| Space {
            more: match sets[1] {
                Set::Content => [ZERO, gaps[0] + gaps[0]],
                _ => [ZERO; 2],
            },
            ..within(state.inner.width - gaps[0] - gaps[0], sets, above)
        };
        let captions = table.kids.iter().enumerate().filter_map(|(at, id)| {
            let style = &contents.get(*id).style;
            (style.part() == Some(Part::Caption)).then_some((at, *id, says(style).is_below))
        });
        let captions: Vec<(usize, BoxId, bool)> = captions.collect();
        let plain = within(own_width, [Set::Own; 2], ZERO);
        let captioned: Vec<Option<FragmentId>> = captions
            .iter()
            .map(|(_, id, _)| self.wanted(&mut waits, *id, plain))
            .collect();

        // §3.10.2 Row layout (first pass).
        let wide = |cell: &Cell| {
            let [from, to] = across.area(cell.columns);
            to - from
        };
        let first: Vec<Option<FragmentId>> = table
            .cells
            .iter()
            .map(|cell| {
                let space = in_cell([Set::To(wide(cell)), Set::Content], ZERO);
                self.wanted(&mut waits, cell.id, space)
            })
            .collect();
        if !waits.is_empty() {
            return Err(waits);
        }
        let first: Vec<FragmentId> = first.into_iter().flatten().collect();
        let rows = self.first_rows(contents, table, &first, gaps[1]);
        let mut down = Down::new(contents, table, rows, gaps[1]);
        let around = state.edges[TOP] + state.edges[BOTTOM];
        let content = down.stand(table, |_| false).whole;
        let whole = state
            .outer_height(space, content + around)
            .max(content + around);
        // What sets its height sets that with the captions.
        let whole = match space.sets[1] {
            Set::To(_) | Set::Loose(_) => {
                let outer = captioned.iter().flatten().map(|id| {
                    let own = self.get(*id);
                    own.before.sum() + own.size[1] + own.behind.sum()
                });
                (whole - outer.sum()).max(content + around)
            }
            _ => whole,
        };
        let is_tall = style.size[1] != Size::Auto;
        if whole > content + around {
            down.fill(whole - around);
        }
        // §5.4.2: what is gone is taken from what a table with all of it is given.
        let mut tracks = down.stand(table, |row| row.is_gone);
        let whole = whole - (down.stand(table, |_| false).whole - tracks.whole);
        // Captions stand above it.
        let mut top = state.edges[TOP];
        for ((_, _, is_below), id) in captions.iter().zip(captioned.iter().flatten()) {
            let own = self.get(*id);
            if !is_below {
                top += own.before.sum() + own.size[1] + own.behind.sum();
            }
        }
        let whole = whole + tracks.broken(table, &mut state.broken, top);

        // §3.10.6 Table-cell content layout (second pass), and then once more where its content does not stand at the top.
        let mut found = Vec::with_capacity(first.len());
        for (cell, first) in table.cells.iter().zip(&first) {
            let node = contents.get(cell.id);
            let [from, to] = tracks.area(table.rows_of(cell));
            let is_known = is_tall || length(&node.style.size[1]).is_some();
            let set = match is_known {
                true => Set::To(to - from),
                false => Set::Loose(to - from),
            };
            let sets = [Set::To(wide(cell)), set];
            let Some(id) = self.wanted(&mut waits, cell.id, in_cell(sets, ZERO)) else {
                continue;
            };
            let fragment = self.get(id);
            let height = fragment.ends[1] + below(&node.style, fragment);
            let rest = (to - from - height).or_zero();
            let above = match stands(&node.style) {
                Standing::Top => ZERO,
                Standing::Middle => rest.half(),
                Standing::Bottom => rest,
                Standing::Baseline => match baseline(self.get(*first)) {
                    Some(own) => (down.rows[cell.rows[0] as usize].baseline - own).or_zero(),
                    None => ZERO,
                },
            };
            found.extend(match above.is_zero() {
                true => Some(id),
                false => self.wanted(&mut waits, cell.id, in_cell(sets, above)),
            });
        }
        if !waits.is_empty() {
            return Err(waits);
        }

        let mut kids: Vec<(Point, Option<FragmentId>)> = vec![([ZERO; 2], None); table.kids.len()];
        let mut top = ZERO;
        let mut put = |of_below: bool, top: &mut LayoutUnit| {
            for ((at, id, is_below), fragment) in captions.iter().zip(&captioned) {
                if *is_below == of_below {
                    let style = &contents.get(*id).style;
                    let fragment = fragment.expect("it is laid out");
                    let own = self.get(fragment);
                    let place = [
                        left_of(style, own.size[0], own_width, (None, is_rtl)),
                        *top + own.before.sum(),
                    ];
                    *top = place[1] + own.size[1] + own.behind.sum();
                    kids[*at] = (place, Some(fragment));
                }
            }
        };
        put(false, &mut top);
        let frame: Area = [[ZERO, top], [own_width, whole]];
        top += whole;
        put(true, &mut top);
        let corner = [state.edges[LEFT], frame[0][1] + state.edges[TOP]];
        let inside = own_width - state.edges[LEFT] - state.edges[RIGHT];
        // In a table that goes to the left the first column stands at the right.
        let column = |columns: Range| {
            let [from, to] = match columns {
                [0, 0] => [ZERO, inside],
                columns => across.area(columns),
            };
            match is_rtl {
                true => [inside - to, inside - from],
                false => [from, to],
            }
        };
        self.place_parts(contents, table, &found, &column, &tracks, &mut kids);
        for (at, _) in kids.iter_mut().zip(&table.kids).filter_map(|(kid, id)| {
            let part = contents.get(*id).style.part();
            (part != Some(Part::Caption)).then_some(kid)
        }) {
            *at = [at[0] + corner[0], at[1] + corner[1]];
        }
        for (at, id) in &kids {
            let fragment = self.get(id.expect("each part has a fragment"));
            state.reaches(*at, fragment.extent());
        }
        self.leave_parts(contents, state, table, &kids, is_rtl);
        state.kids = kids;
        let row = |at: Option<usize>| {
            let row = down.rows.get(at?)?;
            Some(corner[1] + tracks.rows[at?][0] + row.baseline)
        };
        state.baselines = [row(Some(0)), row(table.rows.len().checked_sub(1))];
        state.slots = table.lines.is_some().then(|| {
            let each = |count: usize| (0..count as u32).map(|at| [at, at + 1]);
            let moved = |of: [LayoutUnit; 2], by: LayoutUnit| of.map(|side| side + by);
            let columns = each(table.columns.len()).map(|at| moved(column(at), corner[0]));
            let rows = each(table.rows.len()).map(|at| moved(tracks.area(at), corner[1]));
            Arc::new([columns.collect(), rows.collect()])
        });
        state.frame = Some(frame);
        state.settled = Some(top);
        state.width = own_width;
        Ok(top - state.edges[BOTTOM])
    }

    /// §3.10.2: how high the rows are by a layout of each cell with a height that is its content's.
    fn first_rows(
        &self,
        contents: &Contents,
        table: &Table,
        first: &[FragmentId],
        spacing: LayoutUnit,
    ) -> Vec<Row> {
        // Above and below the baseline that cells share, and the least that is below the content of any.
        let mut lines = vec![(None::<LayoutUnit>, None, None::<LayoutUnit>); table.rows.len()];
        let mut rows = vec![Row::default(); table.rows.len()];
        let mut high = Vec::new();
        for (cell, id) in table.cells.iter().zip(first) {
            let node = contents.get(cell.id);
            let (style, fragment): (&BoxStyle, &Fragment) = (&node.style, self.get(*id));
            let [from, to] = cell.rows.map(|row| row as usize);
            let is_one = to <= from + 1;
            let (above, under, least) = &mut lines[from];
            let height = fragment.size[1];
            match baseline(fragment) {
                Some(own) if stands(style) == Standing::Baseline => {
                    *above = Some(above.map_or(own, |above| above.max(own)));
                    // A box that is no higher than its first line has nothing there, and less than that.
                    let own = if is_one { height - own } else { ZERO };
                    *under = Some(under.map_or(own, |under: LayoutUnit| under.max(own)));
                }
                _ => {}
            }
            let own = below(style, fragment);
            *least = Some(least.map_or(own, |least| least.min(own)));
            let around = [TOP, BOTTOM].map(|side| style.border[side] + fragment.padding[side]);
            let said = length(&style.size[1]);
            let said = said.map(|own| bordered(style, own, around[0] + around[1]));
            let height = height.max(said.unwrap_or(ZERO));
            if !is_one {
                rows[from].begins_span = true;
                high.push((from, to, height));
                continue;
            }
            let row = &mut rows[from];
            row.height = row.height.max(height);
            row.is_fixed |= said.is_some();
            if let Some(percent) = percent(&style.size[1]).filter(|percent| *percent > 0.0) {
                row.percent = Some(row.percent.map_or(percent, |own| own.max(percent)));
            }
        }
        for ((row, model), (above, under, least)) in rows.iter_mut().zip(&table.rows).zip(lines) {
            let style: &BoxStyle = &contents.get(model.id).style;
            if let (Some(above), Some(under)) = (above, under) {
                row.height = row.height.max(above + under);
            }
            if let Some(own) = length(&style.size[1]) {
                row.height = row.height.max(own);
                row.is_fixed = true;
            }
            if let Some(percent) = percent(&style.size[1]).filter(|percent| *percent > 0.0) {
                row.percent = Some(row.percent.map_or(percent, |own| own.max(percent)));
            }
            row.baseline = above.unwrap_or(match least {
                Some(least) => (row.height - least).or_zero(),
                None => row.height,
            });
        }
        high.sort_by_key(|(from, to, _)| (to - from, *from));
        for (from, to, height) in high {
            grow(&mut rows[from..to], height, spacing, For::Cell);
        }
        rows
    }

    /// Makes the fragments of the columns, the sections and their rows, from the corner of the first slot's space on.
    fn place_parts(
        &mut self,
        contents: &Contents,
        table: &Table,
        found: &[FragmentId],
        across: &dyn Fn(Range) -> [LayoutUnit; 2],
        down: &Places,
        kids: &mut [(Point, Option<FragmentId>)],
    ) {
        let all_columns = [0, table.columns.len() as u32];
        let area = |columns: Range, rows: Range| -> Area {
            let ([left, right], [top, bottom]) = (across(columns), down.area(rows));
            [[left, top], [right - left, bottom - top]]
        };
        let from = |[at, size]: Area, corner: Point| -> Area {
            [[at[0] - corner[0], at[1] - corner[1]], size]
        };
        // The places of the cells that begin in each part are what its background is seen in.
        let areas: Vec<Area> = table
            .cells
            .iter()
            .map(|cell| area(cell.columns, table.rows_of(cell)))
            .collect();
        let mut cells = table.cells.iter().zip(found.iter().zip(&areas)).peekable();
        for (section, [top, bottom]) in table.sections.iter().zip(&down.sections) {
            let [at, [width, _]] = area(all_columns, [0, 0]);
            let own = [[at[0], *top], [width, *bottom - *top]];
            let (mut rows, mut seen) = (Vec::new(), Vec::new());
            for number in section.rows[0]..section.rows[1] {
                let row = area(all_columns, [number, number + 1]);
                let (mut inside, mut shown) = (Vec::new(), Vec::new());
                let mut further = Extent::default();
                while let Some((_, (id, area))) =
                    cells.next_if(|(cell, _)| cell.way[..2] == table.rows[number as usize].way)
                {
                    let fragment = self.get(*id);
                    let place = from(*area, row[0]);
                    if !area[1].contains(&ZERO) {
                        further = further.with(place[0], fragment.extent());
                    }
                    inside.push((place[0], Some(*id)));
                    shown.push(place);
                    seen.push(from(*area, own[0]));
                }
                let mut fragment = Fragment::of_kids(row[1], inside);
                (fragment.reach, fragment.seen) = (further, shown);
                rows.push((from(row, own[0])[0], Some(self.keep(fragment))));
            }
            let mut fragment = Fragment::of_kids(own[1], rows);
            fragment.seen = seen;
            fragment.reach = self.reach_of(&fragment);
            kids[section.at as usize] = (own[0], Some(self.keep(fragment)));
        }
        self.place_columns(
            contents,
            table,
            &areas,
            [across, &|rows| down.area(rows)],
            kids,
        );
    }

    /// Makes those of the columns and their groups. One that is no column is a place of no size behind the one before it, or at the corner
    /// where none comes behind it.
    fn place_columns(
        &mut self,
        contents: &Contents,
        table: &Table,
        areas: &[Area],
        [across, down]: [&dyn Fn(Range) -> [LayoutUnit; 2]; 2],
        kids: &mut [(Point, Option<FragmentId>)],
    ) {
        let first = table.rows.iter().position(|row| !row.is_gone);
        let last = table.rows.iter().rposition(|row| !row.is_gone);
        let [top, bottom] = match first.zip(last) {
            Some((first, last)) => down([first as u32, last as u32 + 1]),
            None => [ZERO; 2],
        };
        let count = table.columns.len() as u32;
        let is_turned = across([0, 1])[0] > across([count, count])[0];
        let mut columns = (0..count).peekable();
        let mut nones = table.nones.iter().peekable();
        let mut begins: Vec<Vec<Area>> = vec![Vec::new(); count as usize];
        for (cell, area) in table.cells.iter().zip(areas) {
            begins[cell.columns[0] as usize].push(*area);
        }
        let seen = |range: Range, corner: Point| -> Vec<Area> {
            let cells = begins[range[0] as usize..range[1] as usize]
                .iter()
                .flatten();
            let from = |[at, size]: Area| [[at[0] - corner[0], at[1] - corner[1]], size];
            cells.map(|area| from(*area)).collect()
        };
        for (at, kid) in kids.iter_mut().enumerate() {
            let node = contents.get(table.kids[at]);
            if !matches!(node.style.part(), Some(Part::Column | Part::Columns)) {
                continue;
            }
            let way = |column: u32| table.columns[column as usize].way;
            let is_own = |column: &u32| way(*column).is_some_and(|way| way.0 == at as u32);
            let own: Vec<u32> = std::iter::from_fn(|| columns.next_if(is_own)).collect();
            let none = std::iter::from_fn(|| nones.next_if(|(way, _)| way.0 == at as u32));
            let none = none.filter(|(_, next)| *next < count);
            let edge = |next: u32| match next.checked_sub(1) {
                Some(before) => across([before, next])[usize::from(!is_turned)],
                None => across([0, 1])[usize::from(is_turned)],
            };
            let none: Vec<(Option<u32>, LayoutUnit)> =
                none.map(|((_, kid), next)| (*kid, edge(*next))).collect();
            // From where to where each of its own is, and all together.
            let mut whole: Option<[LayoutUnit; 2]> = None;
            let mut parts: Vec<(u32, Range)> = Vec::new();
            for column in &own {
                let [left, right] = across([*column, *column + 1]);
                let was = whole.unwrap_or([left, right]);
                whole = Some([was[0].min(left), was[1].max(right)]);
                let Some((_, Some(kid))) = way(*column) else {
                    continue;
                };
                match parts.last_mut() {
                    Some((last, range)) if *last == kid => range[1] = *column + 1,
                    _ => parts.push((kid, [*column, *column + 1])),
                }
            }
            for (_, x) in &none {
                let was = whole.unwrap_or([*x; 2]);
                whole = Some([was[0].min(*x), was[1].max(*x)]);
            }
            let inside = node.content.kids().map_or(0, <[BoxId]>::len);
            let nothing = self.keep(Fragment::of_kids([ZERO; 2], Vec::new()));
            let mut inside = vec![([ZERO; 2], Some(nothing)); inside];
            let [left, right] = whole.unwrap_or_default();
            for (kid, x) in none {
                if let Some(kid) = kid {
                    inside[kid as usize].0[0] = x - left;
                }
            }
            for (kid, range) in parts {
                let [from, to] = across(range);
                // One of no width is no higher than that.
                let height = if from == to { ZERO } else { bottom - top };
                let mut fragment = Fragment::of_kids([to - from, height], Vec::new());
                fragment.seen = seen(range, [from, top]);
                inside[kid as usize] = ([from - left, ZERO], Some(self.keep(fragment)));
            }
            let height = if own.is_empty() { ZERO } else { bottom - top };
            let mut fragment = Fragment::of_kids([right - left, height], inside);
            if let [first, .., last] | [first @ last] = own[..] {
                fragment.seen = seen([first, last + 1], [left, top]);
            }
            *kid = (
                [left, if own.is_empty() { ZERO } else { top }],
                Some(self.keep(fragment)),
            );
        }
    }

    fn reach_of(&self, fragment: &Fragment) -> Extent {
        let kids = fragment.kids().iter();
        kids.fold(Extent::default(), |was, (at, id)| {
            let kid = self.get(id.expect("a part of a table is in the flow"));
            was.with(*at, kid.extent())
        })
    }

    /// Hands on what is out of the flow in the cells and the captions: to a row or a section that holds it, or to the table.
    fn leave_parts(
        &self,
        contents: &Contents,
        state: &mut State,
        table: &Table,
        kids: &[(Point, Option<FragmentId>)],
        is_rtl: bool,
    ) {
        let get = |id: Option<FragmentId>| self.get(id.expect("each part has a fragment"));
        for (number, (at, id)) in kids.iter().enumerate() {
            let part = get(*id);
            let node = contents.get(table.kids[number]);
            let step = number as u32;
            let own = part.loose.iter().map(|loose| loose.within(step, *at));
            state.loose.extend(own);
            if !matches!(
                node.style.part(),
                Some(Part::Head | Part::Body | Part::Foot)
            ) {
                continue;
            }
            let Content::Part(rows) = &node.content else {
                unreachable!("a section has rows");
            };
            for (row_number, (row_at, row)) in part.kids().iter().enumerate() {
                let (row, row_style) = (get(*row), &contents.get(rows[row_number]).style);
                let row_at = [at[0] + row_at[0], at[1] + row_at[1]];
                for (cell, (cell_at, id)) in row.kids().iter().enumerate() {
                    let cell_at = [row_at[0] + cell_at[0], row_at[1] + cell_at[1]];
                    for loose in &get(*id).loose {
                        let loose: Loose = loose.within(cell as u32, cell_at);
                        let way = loose.way.behind(row_number as u32).behind(step);
                        let loose = Loose { way, ..loose };
                        let around = if row_style.holds.takes(&loose) {
                            [row_at, row.size]
                        } else if node.style.holds.takes(&loose) {
                            [*at, part.size]
                        } else {
                            state.loose.push(loose);
                            continue;
                        };
                        state.hold(loose, around, is_rtl);
                    }
                }
            }
        }
    }
}
