//! Where a caret is drawn: caret_rect.cc of Blink, and LayoutBlock::LocalCaretRect for a box that has nothing in it.
//!
//! Residual. Not covered: `caret-shape`. The next diff builds: the width of the next character for a block and an underscore. Absence shows as:
//! a caret that is a line in a terminal's page.

use super::{Flow, LINE_FEED, Of, Place, Run, Seen, Walk};
use crate::fragment::{Line, Piece, Shows};
use crate::lines::{Faces, There, line_height};
use crate::place::{Area, Lined};
use crate::style::{Outer, TextAlign, TextStyle};
use crate::tree::Item;
use crate::unit::LayoutUnit;
use renderer_dom::node::Node;
use renderer_dom::{Kind, Tree, shadow};
use renderer_heap::Ref;

const WIDTH: LayoutUnit = LayoutUnit::whole(1);

/// Which box the caret is drawn in, whose corner its place counts from.
#[derive(Clone, Copy)]
pub enum Within<'a> {
    Lines(Lined<'a>),
    Box(Ref<Node>),
}

#[derive(Clone, Copy)]
pub struct Shape<'a> {
    pub within: Within<'a>,
    pub area: Area,
    /// The element whose `caret-color` it has.
    pub of: Ref<Node>,
}

/// Whether a line begins at the right: ShouldAlignCaretRight.
fn is_right(align: TextAlign, is_rtl: bool) -> bool {
    match align {
        TextAlign::Right => true,
        TextAlign::Left | TextAlign::Center => false,
        TextAlign::Start | TextAlign::Justify => is_rtl,
        TextAlign::End => !is_rtl,
    }
}

/// In whole pixels between two others: ClampAndRound.
fn whole(at: LayoutUnit, least: LayoutUnit, most: LayoutUnit) -> LayoutUnit {
    let (least, most) = (least.ceil(), most.floor());
    if least >= most {
        return most;
    }
    at.max(least).min(most).round()
}

impl<'a> Walk<'a> {
    /// The caret at a place. None where none is drawn.
    pub fn shape(
        &mut self,
        place: Place,
        faces: &mut dyn Faces,
    ) -> Result<Option<Shape<'a>>, There> {
        if let Place::Tree((r, _)) = place
            && self.laid.mem.get(r).is_a(Kind::Element)
            && self.is_hollow(r)
        {
            return self.in_hollow(r, faces);
        }
        let Some((flow, stop)) = self.around(place) else {
            return Ok(None);
        };
        let own = flow.stops[stop];
        let Some((run, is_behind)) = self.run_of(&flow, own.at, own.place) else {
            return Ok(None);
        };
        match run.of {
            Of::Text(..) | Of::Field(_) => Ok(self.in_text(&flow, run, own.at, faces)),
            Of::Edge((around, at)) => {
                let at = at - u32::from(is_behind);
                let table = renderer_dom::node::children(self.laid.mem, around).nth(at as usize);
                match table {
                    Some(table) => self.beside_box(table, is_behind, faces),
                    None => Ok(None),
                }
            }
            Of::Box(r) if self.is(r, &["br"]) => Ok(self.in_text(&flow, run, own.at, faces)),
            Of::Box(r) if self.is(r, &["hr"]) => self.in_hollow(r, faces),
            Of::Box(r) if run.lines.is_none() => self.beside_box(r, is_behind, faces),
            Of::Box(r) => Ok(self.beside_item(r, is_behind)),
        }
    }

    /// The run that gave a place its node, and whether the place is behind it.
    fn run_of<'b>(&self, flow: &'b Flow<'a>, at: u32, place: Place) -> Option<(&'b Run<'a>, bool)> {
        let of = |run: &'b Run<'a>, takes_ends: bool| {
            let end = run.start + run.count;
            if let Of::Edge((r, index)) = run.of {
                let is_it = at == run.start && place == Place::Tree((r, index));
                // It is behind the table where that stands before it.
                let before = index.checked_sub(1);
                let table = before
                    .and_then(|at| renderer_dom::node::children(self.laid.mem, r).nth(at as usize));
                let is_behind =
                    table.is_some_and(|table| self.seen.get(&table) == Some(&Seen::Table));
                return is_it.then_some((run, is_behind));
            }
            let is = |is_behind| run.place(self.laid, at - run.start, is_behind) == place;
            if (run.start..end).contains(&at) && is(false) {
                return Some((run, false));
            }
            (takes_ends && (run.start + 1..=end).contains(&at) && is(true)).then_some((run, true))
        };
        // Behind what ends a line it is before the next.
        let is_broken = at > 0 && flow.units.get(at as usize - 1) == Some(&LINE_FEED);
        let mut runs = flow.runs.iter();
        let first = runs.find_map(|run| of(run, !is_broken));
        first.or_else(|| flow.runs.iter().find_map(|run| of(run, true)))
    }

    /// Whether a caret stands in a box that nothing is in: LayoutBlockFlow::HasNoRenderedChildren of what has a height.
    fn is_hollow(&mut self, r: Ref<Node>) -> bool {
        let Seen::Inside(true) = self.seen(r) else {
            return false;
        };
        let Some(own) = self.laid.own(r) else {
            return false;
        };
        let size = own.fragment.size;
        let is_seen =
            !size[1].is_zero() && (own.style.outer != Outer::Inline || !size[0].is_zero());
        is_seen && Walk::within(self.laid, r, self.is_one).end(false).is_none()
    }

    /// LocalCaretRectForEmptyElement.
    fn in_hollow(
        &mut self,
        r: Ref<Node>,
        faces: &mut dyn Faces,
    ) -> Result<Option<Shape<'a>>, There> {
        let Some(own) = self.laid.own(r) else {
            return Ok(None);
        };
        let style: &TextStyle = &self.laid.contents.get(own.id).text;
        asked(faces, style)?;
        let metrics = faces.metrics(style);
        let [corner, size] = crate::place::inner(own.style, own.fragment);
        let (least, most) = (corner[0], corner[0] + size[0]);
        let indent = style.indent.get(size[0]);
        let is_rtl = style.is_rtl;
        let x = match style.aligns[0] {
            TextAlign::Center if is_rtl => (least + most).half() - indent.half(),
            TextAlign::Center => (least + most).half() + indent.half(),
            align if is_right(align, is_rtl) => {
                most - WIDTH - if is_rtl { indent } else { LayoutUnit::ZERO }
            }
            _ => least + if is_rtl { LayoutUnit::ZERO } else { indent },
        };
        let x = x.min((most - WIDTH).max(LayoutUnit::ZERO));
        let height = metrics.ascent + metrics.descent;
        let above = (line_height(metrics, style) - height).half();
        Ok(Some(Shape {
            within: Within::Box(r),
            area: [[x, corner[1] + above], [WIDTH, height]],
            of: r,
        }))
    }

    /// LayoutBox::LocalCaretRect, beside a box that is no part of a line.
    fn beside_box(
        &mut self,
        r: Ref<Node>,
        is_behind: bool,
        faces: &mut dyn Faces,
    ) -> Result<Option<Shape<'a>>, There> {
        let Some(own) = self.laid.own(r) else {
            return Ok(None);
        };
        let style: &TextStyle = &self.laid.contents.get(own.id).text;
        asked(faces, style)?;
        let metrics = faces.metrics(style);
        let is_right = is_behind != style.is_rtl;
        let x = if is_right {
            own.fragment.size[0] - WIDTH
        } else {
            LayoutUnit::ZERO
        };
        Ok(Some(Shape {
            within: Within::Box(r),
            area: [
                [x, LayoutUnit::ZERO],
                [WIDTH, metrics.ascent + metrics.descent],
            ],
            of: r,
        }))
    }

    /// The last line that begins at a unit or before it.
    fn line_at(&mut self, r: Ref<Node>, unit: u32) -> Option<(Lined<'a>, &'a Line)> {
        self.lined(r).iter().rev().find_map(|lined| {
            let line = lined.lines.partition_point(|line| line.unit <= unit);
            Some((*lined, &lined.lines[line.checked_sub(1)?]))
        })
    }

    /// ComputeLocalCaretRectAtTextOffset.
    fn in_text(
        &mut self,
        flow: &Flow<'a>,
        run: &Run<'a>,
        at: u32,
        faces: &mut dyn Faces,
    ) -> Option<Shape<'a>> {
        let (inline, _) = run.lines?;
        let unit = run.in_lines(at)?;
        // At its end, and before what ends a line, it is behind the last.
        let is_at_break = |at: u32| flow.units.get(at as usize) == Some(&LINE_FEED);
        let is_end = at > run.start
            && !is_at_break(at - 1)
            && (at == run.start + run.count || is_at_break(at));
        let shown = unit - u32::from(is_end);
        let (lined, line) = self.line_at(run.node(), shown)?;
        let texts = line.pieces.iter().filter_map(|piece| match piece.shows {
            Shows::Text(from, to) => Some((piece, from, to)),
            _ => None,
        });
        // What the end of the line took is in no piece.
        let piece = |unit: u32| {
            let has = |of: &&(&'a Piece, u32, u32)| (of.1..of.2).contains(&unit);
            let mut own = texts.clone().filter(|(piece, from, to)| {
                from != to && !matches!(inline.items[piece.item as usize], Item::Mark(..))
            });
            let found = own.clone().find(|of| has(&of));
            found
                .or_else(|| own.rfind(|of| of.2 <= unit))
                .or_else(|| own.next())
        };
        let (piece, ..) = piece(shown)?;
        let is_break = !is_end && is_at_break(at);
        let mut advances = |style: &TextStyle, text: &[u16], units| {
            let mut to = Vec::new();
            faces.advances(style, text, units, &mut to);
            to
        };
        let ends = match piece.shows {
            Shows::Text(from, to) => [from, to],
            _ => unreachable!("it is a text"),
        };
        // Between texts that go both ways it may stand beside another.
        let edge = (!is_break && ends.contains(&unit)).then(|| {
            let is_left = (unit == ends[0]) != piece.is_rtl();
            crate::caret::edge(inline, line, piece, is_left)
        });
        let piece = edge.map_or(piece, |(piece, _)| piece);
        let x = match edge {
            Some((piece, true)) => piece.at[0].pixels(),
            Some((piece, false)) => (piece.at[0] + piece.size[0]).pixels(),
            None => self.across_line(lined, line, unit, &mut advances),
        };
        let x = LayoutUnit::nearest(x)
            - if is_break {
                LayoutUnit::ZERO
            } else {
                WIDTH.half()
            };
        let [left, right] = line.shown.unwrap_or(line.span);
        let is_last = lined
            .lines
            .last()
            .is_some_and(|last| std::ptr::eq(last, line))
            || is_broken(lined, line);
        let align = self.laid.contents.get(lined.within.0).text.aligns[usize::from(is_last)];
        let x = match is_right(align, line.is_rtl) {
            true => whole(x, left.min(LayoutUnit::ZERO), right - WIDTH),
            false => whole(x, left, lined.within.1.max(right) - WIDTH),
        };
        let of = match run.of {
            Of::Text(r, _) => shadow::flat_parent(self.laid.store, self.laid.mem, r)?,
            _ => run.node(),
        };
        Some(Shape {
            within: Within::Lines(lined),
            area: [[x, piece.at[1]], [WIDTH, piece.size[1]]],
            of,
        })
    }

    /// ComputeLocalCaretRectByBoxSide: as high as the line, and within what it is beside.
    fn beside_item(&mut self, r: Ref<Node>, is_behind: bool) -> Option<Shape<'a>> {
        let items = self.laid.boxes.items(r)?;
        let all: Vec<Lined<'a>> = self.lined(r).to_vec();
        let lines = all
            .into_iter()
            .flat_map(|lined| lined.lines.iter().map(move |line| (lined, line)));
        let mut lines = lines.filter_map(|(lined, line)| {
            let own = line
                .pieces
                .iter()
                .filter(|piece| items.contains(&piece.item));
            let own = own.filter(|piece| !matches!(piece.shows, Shows::Away));
            let ends = own.map(|piece| [piece.at[0], piece.at[0] + piece.size[0]]);
            let ends = ends.reduce(|all, one| [all[0].min(one[0]), all[1].max(one[1])])?;
            Some((lined, line, ends))
        });
        let (lined, line, [left, right]) = if is_behind {
            lines.next_back()?
        } else {
            lines.next()?
        };
        let x = if is_behind != line.is_rtl {
            right - WIDTH
        } else {
            left
        };
        Some(Shape {
            within: Within::Lines(lined),
            area: [[x, line.top], [WIDTH, line.height]],
            of: r,
        })
    }
}

/// Whether a line ends by what the text says.
fn is_broken(lined: Lined<'_>, line: &Line) -> bool {
    let at = lined.lines.iter().position(|of| std::ptr::eq(of, line));
    let next = at.and_then(|at| lined.lines.get(at + 1));
    next.is_some_and(|next| {
        let last = next
            .unit
            .checked_sub(1)
            .map(|at| lined.inline.units[at as usize]);
        last == Some(LINE_FEED)
    })
}

fn asked(faces: &mut dyn Faces, style: &TextStyle) -> Result<(), There> {
    match faces.there(style, &[]) {
        There::Yes => Ok(()),
        there => Err(there),
    }
}
