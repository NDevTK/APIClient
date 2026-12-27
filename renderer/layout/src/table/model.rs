//! css-tables-3 §3.3 Dimensioning the row/column grid, by HTML §4.9.12.1 Forming a table, and §3.7 Border-collapsing: what a table is made
//! of, which its children say before anything has a size.

use crate::store::{BoxId, Contents, One};
use crate::style::{BoxStyle, LEFT, Part, RIGHT, Sides, Size, TOP};
use crate::tree::{BoxNode, Content};
use crate::unit::LayoutUnit;

const ZERO: LayoutUnit = LayoutUnit::ZERO;

/// HTML §4.9.11 `colspan` and `rowspan`, and `span` of a column.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Span {
    pub columns: u32,
    /// 0: down to the last row of its section.
    pub rows: u32,
    /// Quirks Mode §3.8 The table cell nowrap minimum width calculation quirk.
    pub is_whole: bool,
}

impl Default for Span {
    fn default() -> Span {
        Span {
            columns: 1,
            rows: 1,
            is_whole: false,
        }
    }
}

/// From one track to before another.
pub type Range = [u32; 2];

/// A cell, by the numbers of its section among the children of the table, of its row there, and of itself in that.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub struct Cell {
    pub way: [u32; 3],
    pub id: BoxId,
    pub columns: Range,
    /// Among the rows as they stand.
    pub rows: Range,
    pub is_whole: bool,
    /// Its `colspan`, with the columns that are none.
    pub wide: u32,
}

#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub struct Row {
    pub way: [u32; 2],
    pub id: BoxId,
    pub is_gone: bool,
}

#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub struct Section {
    pub at: u32,
    pub id: BoxId,
    pub part: Part,
    pub rows: Range,
}

/// A column with what `col` and `colgroup` say of it.
#[derive(Clone, PartialEq, Eq, Hash, Default, Debug)]
pub struct Column {
    pub own: Option<One<BoxStyle>>,
    pub group: Option<One<BoxStyle>>,
    /// The number of the child of the table that it is of, and of the one in that.
    pub way: Option<(u32, Option<u32>)>,
}

impl Column {
    /// The one of the two that says how wide it is. As in Chrome 159 a group says nothing to its columns in fixed mode.
    pub fn width(&self, is_fixed: bool) -> Option<&BoxStyle> {
        let group = self.group.as_ref();
        let group = group.filter(|_| self.own.is_none() || !is_fixed);
        let says = [self.own.as_ref(), group].into_iter().flatten();
        let mut says = says.filter(|style| style.size[0] != Size::Auto);
        says.next().map(|style| &**style)
    }

    pub fn is_gone(&self) -> bool {
        let is_gone = |style: &Option<One<BoxStyle>>| {
            let style = style.as_ref().and_then(|style| style.table.as_ref());
            style.is_some_and(|style| style.is_gone)
        };
        is_gone(&self.own) || is_gone(&self.group)
    }
}

/// Whose border is the one that is seen, by the way to its box, none for the table's own, and at which side of that.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Winner {
    pub way: [Option<u32>; 3],
    pub side: u8,
    pub width: LayoutUnit,
    pub rank: u8,
}

/// The borders between the slots of a table where they are collapsed, each a row of them after the other.
#[derive(Clone, PartialEq, Eq, Hash, Default, Debug)]
pub struct Lines {
    /// Above each slot, and below those of the last row.
    pub down: Vec<Option<Winner>>,
    /// Left of each slot, and right of the last one of each row.
    pub across: Vec<Option<Winner>>,
}

#[derive(PartialEq, Eq, Hash, Default, Debug)]
pub struct Table {
    /// The children: captions, columns and sections, in the order of the document.
    pub kids: Vec<BoxId>,
    pub cells: Vec<Cell>,
    /// Those of the head first and those of the foot last.
    pub rows: Vec<Row>,
    pub sections: Vec<Section>,
    pub columns: Vec<Column>,
    /// The `way` of each that is none, and the number of the column that comes next.
    pub nones: Vec<((u32, Option<u32>), u32)>,
    /// None where borders are not collapsed.
    pub lines: Option<Lines>,
    /// The half of the widest border at each side that the table's own is as wide as then.
    pub border: Sides<LayoutUnit>,
}

fn part(contents: &Contents, id: BoxId) -> Option<Part> {
    contents.get(id).style.part()
}

fn kids(contents: &Contents, id: BoxId) -> &[BoxId] {
    match &contents.get(id).content {
        Content::Part(kids) => kids,
        _ => &[],
    }
}

fn is_gone(contents: &Contents, id: BoxId) -> bool {
    let table = contents.get(id).style.table.as_ref();
    table.is_some_and(|table| table.is_gone)
}

/// The columns that the children say. A group says as many as are in it, or those of its own `span`.
fn columns(contents: &Contents, all: &[BoxId]) -> Vec<Column> {
    let mut found = Vec::new();
    for (at, id) in all.iter().enumerate() {
        let node = contents.get(*id);
        let count = node.span.unwrap_or_default().columns as usize;
        let at = at as u32;
        match node.style.part() {
            Some(Part::Column) => {
                let own = Column {
                    own: Some(node.style.clone()),
                    group: None,
                    way: Some((at, None)),
                };
                found.extend(std::iter::repeat_n(own, count));
            }
            Some(Part::Columns) if kids(contents, *id).is_empty() => {
                let own = Column {
                    own: None,
                    group: Some(node.style.clone()),
                    way: Some((at, None)),
                };
                found.extend(std::iter::repeat_n(own, count));
            }
            Some(Part::Columns) => {
                for (kid, own) in kids(contents, *id).iter().enumerate() {
                    let inner = contents.get(*own);
                    let own = Column {
                        own: Some(inner.style.clone()),
                        group: Some(node.style.clone()),
                        way: Some((at, Some(kid as u32))),
                    };
                    let count = inner.span.unwrap_or_default().columns as usize;
                    found.extend(std::iter::repeat_n(own, count));
                }
            }
            _ => {}
        }
    }
    found
}

/// The sections as they stand: the first head above all, and the first foot below.
fn sections(contents: &Contents, all: &[BoxId]) -> Vec<(u32, BoxId, Part)> {
    let sections = all.iter().enumerate().filter_map(|(at, id)| {
        let part = part(contents, *id)?;
        matches!(part, Part::Head | Part::Body | Part::Foot).then_some((at as u32, *id, part))
    });
    let mut sections: Vec<_> = sections.collect();
    let first = |part: Part| sections.iter().position(|section| section.2 == part);
    let (head, foot) = (first(Part::Head), first(Part::Foot));
    let foot = foot.map(|at| sections[at].0);
    if let Some(head) = head {
        sections[..=head].rotate_right(1);
    }
    if let Some(at) = foot.and_then(|foot| sections.iter().position(|own| own.0 == foot)) {
        sections[at..].rotate_left(1);
    }
    sections
}

/// HTML §4.9.12.1: puts the cells of a section into the slots of its rows.
struct Slots {
    /// For each column the first row that is free there again.
    free: Vec<u32>,
}

impl Slots {
    fn put(&mut self, row: u32, at: &mut u32, span: Span, end: u32) -> (Range, Range) {
        let is_free =
            |free: &[u32], column: u32| free.get(column as usize).is_none_or(|free| *free <= row);
        while !is_free(&self.free, *at) {
            *at += 1;
        }
        let columns = [*at, *at + span.columns];
        let rows = match span.rows {
            0 => [row, end],
            count => [row, row.saturating_add(count).min(end)],
        };
        *at = columns[1];
        if rows[1] > row + 1 {
            if self.free.len() < columns[1] as usize {
                self.free.resize(columns[1] as usize, 0);
            }
            for free in &mut self.free[columns[0] as usize..columns[1] as usize] {
                *free = (*free).max(rows[1]);
            }
        }
        (columns, rows)
    }
}

impl Table {
    /// The rows that a cell is as high as. As in Chrome 159 one that begins in a row that is gone is none high.
    pub fn rows_of(&self, cell: &Cell) -> Range {
        let [from, to] = cell.rows;
        match self.rows[from as usize].is_gone {
            true => [from, from + 1],
            false => [from, to],
        }
    }

    /// What these children make. The cells of one with collapsed borders are made again with the halves of the borders that are theirs.
    pub fn new(contents: &mut Contents, own: &BoxStyle, kids: Vec<BoxId>) -> Table {
        let mut table = Table {
            columns: columns(contents, &kids),
            ..Table::default()
        };
        for (at, id, part) in sections(contents, &kids) {
            let rows = self::kids(contents, id);
            let first = table.rows.len() as u32;
            let end = first + rows.len() as u32;
            let mut slots = Slots { free: Vec::new() };
            for (number, row) in rows.iter().enumerate() {
                let way = [at, number as u32];
                table.rows.push(Row {
                    way,
                    id: *row,
                    is_gone: is_gone(contents, *row) || is_gone(contents, id),
                });
                let mut column = 0;
                for (cell, id) in self::kids(contents, *row).iter().enumerate() {
                    let span = contents.get(*id).span.unwrap_or_default();
                    let (columns, rows) = slots.put(first + number as u32, &mut column, span, end);
                    table.cells.push(Cell {
                        way: [way[0], way[1], cell as u32],
                        id: *id,
                        columns,
                        rows,
                        is_whole: span.is_whole,
                        wide: span.columns,
                    });
                }
            }
            table.sections.push(Section {
                at,
                id,
                part,
                rows: [first, end],
            });
        }
        table.kids = kids;
        let says = own.table.as_ref();
        let is_fixed = says.is_some_and(|table| table.is_fixed) && own.size[0] != Size::Auto;
        table.merge(is_fixed);
        if says.is_some_and(|table| table.is_collapsed) {
            table.collapse(contents, own);
        }
        table
    }

    /// §3.3.2 Track merging: a column that no cell begins in is none, but, as in Chrome 159, where an element says how wide it is.
    fn merge(&mut self, is_fixed: bool) {
        let last = self.cells.iter().map(|cell| cell.columns[1]).max();
        let count = (last.unwrap_or(0) as usize).max(self.columns.len());
        self.columns.resize(count, Column::default());
        if is_fixed {
            return;
        }
        let mut is_one: Vec<bool> = self
            .columns
            .iter()
            .map(|own| own.width(is_fixed).is_some())
            .collect();
        for cell in &self.cells {
            is_one[cell.columns[0] as usize] = true;
        }
        // The number of each among those that stay.
        let mut numbers = Vec::with_capacity(count + 1);
        let mut number = 0;
        for is_one in &is_one {
            numbers.push(number);
            number += u32::from(*is_one);
        }
        numbers.push(number);
        for cell in &mut self.cells {
            cell.columns = cell.columns.map(|column| numbers[column as usize]);
        }
        let mut each = is_one.into_iter().zip(numbers);
        let nones = &mut self.nones;
        self.columns.retain(|column| {
            let (is_one, number) = each.next().expect("each column has a number");
            if let Some(way) = column.way.filter(|_| !is_one) {
                nones.push((way, number));
            }
            is_one
        });
    }

    /// §3.7.1 Conflict Resolution for Collapsed Borders. As in Chrome 159 a border goes to the wider one, then to the style that comes
    /// first, then to a cell before its row, that before the section, the column, its group and the table, and then to the one at the left
    /// or above.
    fn collapse(&mut self, contents: &mut Contents, own: &BoxStyle) {
        let [rows, columns] = [self.rows.len(), self.columns.len()];
        let mut lines = Lines {
            down: vec![None; (rows + 1) * columns],
            across: vec![None; rows * (columns + 1)],
        };
        let mut put =
            |style: &BoxStyle, way: [Option<u32>; 3], columns_of: Range, rows_of: Range| {
                let Some(table) = &style.table else {
                    return;
                };
                let [from, to] = columns_of.map(|column| (column as usize).min(columns));
                let [top, bottom] = rows_of.map(|row| row as usize);
                if from >= to || top >= bottom {
                    return;
                }
                let beats = |was: &mut Option<Winner>, side: usize| {
                    let new = Winner {
                        way,
                        side: side as u8,
                        width: table.widths[side],
                        rank: table.lines[side],
                    };
                    let key = |of: &Winner| (of.rank == 9, of.width, of.rank);
                    if new.rank > 0 && was.is_none_or(|was| key(&new) > key(&was)) {
                        *was = Some(new);
                    }
                };
                for column in from..to {
                    beats(&mut lines.down[top * columns + column], TOP);
                    beats(
                        &mut lines.down[bottom * columns + column],
                        crate::style::BOTTOM,
                    );
                }
                for row in top..bottom {
                    beats(&mut lines.across[row * (columns + 1) + from], LEFT);
                    beats(&mut lines.across[row * (columns + 1) + to], RIGHT);
                }
            };
        let (all_rows, all_columns) = ([0, rows as u32], [0, columns as u32]);
        for cell in &self.cells {
            let way = cell.way.map(Some);
            put(&contents.get(cell.id).style, way, cell.columns, cell.rows);
        }
        for (at, row) in self.rows.iter().enumerate() {
            let way = [Some(row.way[0]), Some(row.way[1]), None];
            let at = at as u32;
            put(&contents.get(row.id).style, way, all_columns, [at, at + 1]);
        }
        for section in &self.sections {
            let way = [Some(section.at), None, None];
            put(
                &contents.get(section.id).style,
                way,
                all_columns,
                section.rows,
            );
        }
        for (at, column) in self.columns.iter().enumerate() {
            let at = at as u32;
            if let (Some(style), Some((group, kid))) = (&column.own, column.way) {
                put(style, [Some(group), kid, None], [at, at + 1], all_rows);
            }
        }
        let mut from = 0;
        while from < columns {
            let of = |at: usize| self.columns[at].way.map(|way| way.0);
            let to = (from..columns)
                .find(|at| of(*at) != of(from))
                .unwrap_or(columns);
            if let (Some(style), Some(group)) = (&self.columns[from].group, of(from)) {
                let range = [from as u32, to as u32];
                put(style, [Some(group), None, None], range, all_rows);
            }
            from = to;
        }
        put(own, [None; 3], all_columns, all_rows);
        let width = |of: &Option<Winner>| match of {
            Some(of) if of.rank < 9 => of.width,
            _ => ZERO,
        };
        // The widest at each side of a range of slots.
        let widest = |columns_of: Range, rows_of: Range| {
            let [from, to] = columns_of.map(|column| (column as usize).min(columns));
            let [top, bottom] = rows_of.map(|row| row as usize);
            let down = |row: usize| {
                let own = &lines.down[row * columns..][from..to];
                own.iter().map(width).max().unwrap_or(ZERO)
            };
            let across = |column: usize| {
                let own =
                    (top..bottom).map(|row| width(&lines.across[row * (columns + 1) + column]));
                own.max().unwrap_or(ZERO)
            };
            [down(top), across(to), down(bottom), across(from)]
        };
        if rows > 0 && columns > 0 {
            self.border = widest(all_columns, all_rows).map(LayoutUnit::half);
        } else {
            let table = own.table.as_ref().expect("a table says so");
            self.border = table.widths.map(LayoutUnit::half);
        }
        for cell in &mut self.cells {
            let halves = widest(cell.columns, cell.rows).map(LayoutUnit::half);
            cell.id = with_border(contents, cell.id, halves);
        }
        self.remake(contents);
        self.lines = Some(lines);
    }

    /// Makes the rows and the sections of the cells as they are now.
    fn remake(&mut self, contents: &mut Contents) {
        let mut cells = self.cells.iter().peekable();
        let mut rows = Vec::with_capacity(self.rows.len());
        for row in &mut self.rows {
            let own = std::iter::from_fn(|| cells.next_if(|cell| cell.way[..2] == row.way));
            row.id = with_kids(contents, row.id, own.map(|cell| cell.id).collect());
            rows.push(row.id);
        }
        for section in &mut self.sections {
            let [from, to] = section.rows.map(|row| row as usize);
            section.id = with_kids(contents, section.id, rows[from..to].to_vec());
            self.kids[section.at as usize] = section.id;
        }
    }
}

fn with_border(contents: &mut Contents, id: BoxId, border: Sides<LayoutUnit>) -> BoxId {
    let node = contents.get(id).clone();
    let style = contents.styles.own(BoxStyle {
        border,
        ..BoxStyle::clone(&node.style)
    });
    contents.put(BoxNode {
        style,
        text: node.text.clone(),
        content: node.content.clone(),
        field: None,
        span: node.span,
    })
}

fn with_kids(contents: &mut Contents, id: BoxId, kids: Vec<BoxId>) -> BoxId {
    let node = contents.get(id).clone();
    contents.put(BoxNode {
        style: node.style.clone(),
        text: node.text.clone(),
        content: Content::Part(kids),
        field: None,
        span: node.span,
    })
}
