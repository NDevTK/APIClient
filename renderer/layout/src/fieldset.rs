//! HTML §15.3.12 The fieldset and legend elements, after Blink's FieldsetLayoutAlgorithm: the box of a fieldset has its borders and its size,
//! and in it the rendered legend, which stands in the upper border, and the anonymous fieldset content box with all else, which has
//! the paddings, the scroll bars and the way in which the fieldset lays out what is in it.
//!
//! Residual. Not covered: a fieldset in columns, which goes into the next one as a whole. The next diff builds: the content box in the
//! rest of the column. Absence shows as: a long form in columns that leaves the first one empty.

use crate::flow::{Frame, Layouter, Set, Space, State, margin, said_height, shifted};
use crate::store::{BoxId, Contents};
use crate::style::{BOTTOM, BoxStyle, Inner, LEFT, Outer, Overflow, RIGHT, TOP, TextAlign};
use crate::tree::BoxNode;
use crate::unit::LayoutUnit;

/// The box of the content among the children, behind the legend if there is one.
pub(crate) fn split(kids: &[BoxId]) -> (Option<BoxId>, BoxId) {
    match kids {
        [content] => (None, *content),
        [legend, content] => (Some(*legend), *content),
        _ => unreachable!("a fieldset has a legend and a content box"),
    }
}

impl BoxStyle {
    /// Gives the anonymous content box what the standard has it take, and leaves the rest to the fieldset, which begins a formatting
    /// context whatever `display` says.
    pub fn divide(&self) -> [BoxStyle; 2] {
        let content = BoxStyle {
            inner: match self.inner {
                Inner::Flex | Inner::Grid => self.inner,
                _ => Inner::FlowRoot,
            },
            flex: self.flex.clone(),
            grid: self.grid.clone(),
            columns: self.columns.clone(),
            padding: self.padding.clone(),
            overflow: self.overflow,
            bars: self.bars.clone(),
            holds: self.holds,
            skips: self.skips,
            justify_items: self.justify_items,
            standing: self.standing,
            ..BoxStyle::anonymous()
        };
        let own = BoxStyle {
            outer: match self.outer {
                Outer::Inline => Outer::Inline,
                _ => Outer::Block,
            },
            inner: Inner::FlowRoot,
            is_list_item: false,
            flex: None,
            grid: None,
            table: None,
            columns: None,
            overflow: [Overflow::Visible; 2],
            source: self.source.or(Some(1)),
            ..self.clone()
        };
        [own, content]
    }
}

/// How far behind its start margin a legend begins that is so wide and stands in the content width `whole`.
fn aligned(legend: &BoxNode, whole: LayoutUnit, width: LayoutUnit, is_rtl: bool) -> LayoutUnit {
    let rest = whole - width;
    let margins = [LEFT, RIGHT].map(|side| legend.style.margin[side].as_ref());
    let [start, end] = if is_rtl {
        [margins[1], margins[0]]
    } else {
        margins
    };
    let to_end = || rest - end.map_or(LayoutUnit::ZERO, |end| end.get(whole));
    match (start, end) {
        _ if rest <= LayoutUnit::ZERO => LayoutUnit::ZERO,
        (None, None) => rest.half(),
        (None, _) => to_end(),
        (_, None) => LayoutUnit::ZERO,
        _ => match legend.text.aligns[0] {
            _ if legend.text.divides => LayoutUnit::ZERO,
            TextAlign::Center => rest.half(),
            TextAlign::Left if is_rtl => to_end(),
            TextAlign::Right if !is_rtl => to_end(),
            _ => LayoutUnit::ZERO,
        },
    }
}

impl Layouter {
    /// Puts the legend and the content box into the `state` of a fieldset: how far down what is between its paddings goes, or the frames that
    /// are to run first.
    pub(crate) fn fieldset(
        &self,
        contents: &Contents,
        state: &mut State,
        space: Space,
        kids: &[BoxId],
        is_rtl: bool,
    ) -> Result<LayoutUnit, Vec<Frame>> {
        let style = state.style.clone();
        let border = style.border;
        let padding = [TOP, RIGHT, BOTTOM, LEFT].map(|side| state.edges[side] - border[side]);
        let around = padding[TOP] + padding[BOTTOM];
        let (legend, content) = split(kids);
        let mut waits = Vec::new();
        let mut placed = Vec::new();
        state.gap = Some(Default::default());
        // Where the content box begins.
        let mut top = border[TOP];
        if let Some(id) = legend {
            let own = contents.get(id);
            let whole = state.inner.width;
            let within = Space {
                fits: true,
                is_first: true,
                ..state.inner
            };
            let Some(found) = self.wanted(&mut waits, id, within) else {
                return Err(waits);
            };
            let fragment = self.get(found);
            let [width, height] = fragment.size;
            let down = (border[TOP] - height).or_zero().half();
            top = top.max(down + height + margin(&own.style, BOTTOM, whole));
            let rest = aligned(own, whole, width, is_rtl);
            let left = state.edges[LEFT]
                + match is_rtl {
                    true => whole - width - margin(&own.style, RIGHT, whole) - rest,
                    false => margin(&own.style, LEFT, whole) + rest,
                };
            let more = (height - border[TOP]).or_zero().half();
            state.frame = Some([[LayoutUnit::ZERO, more], [state.width, LayoutUnit::ZERO]]);
            state.gap = Some([[left, LayoutUnit::ZERO], [width, height.max(border[TOP])]]);
            placed.push((shifted(&own.style, [left, down], state.inner), found));
        }
        let extra = top - border[TOP];
        let within = |height: LayoutUnit| (height - extra).max(around);
        let across = state.width - border[LEFT] - border[RIGHT];
        let known = state.inner.height.map(|height| within(height + around));
        let of = |height: Option<LayoutUnit>, down: Set| Space {
            width: across,
            height,
            sets: [Set::To(across), down],
            // Percentages of the paddings are those of the fieldset.
            more: [0, 1].map(|axis: usize| space.whole()[axis] - across),
            ..state.inner
        };
        let is_loose = matches!(space.sets[1], Set::Loose(_));
        let first = match known {
            Some(height) => of(Some(height), Set::To(height)),
            None => match space.sets[1] {
                Set::Loose(height) => {
                    let height = height - border[TOP] - border[BOTTOM];
                    of(None, Set::Loose(within(height)))
                }
                _ => of(None, Set::Own),
            },
        };
        let Some(mut found) = self.wanted(&mut waits, content, first) else {
            return Err(waits);
        };
        if known.is_none() && !is_loose {
            // With the greatest height it may have a scroll bar.
            let most = said_height(&style, &style.most[1], space, &state.edges);
            let most = most.map(|most| match most > around {
                true => (most - top - border[BOTTOM]).max(around),
                false => most,
            });
            if let Some(most) = most.filter(|most| self.get(found).size[1] >= *most) {
                let cut = of(Some(most), Set::To(most));
                let Some(own) = self.wanted(&mut waits, content, cut) else {
                    return Err(waits);
                };
                found = own;
            }
        }
        placed.push(([border[LEFT], top], found));
        for (at, id) in placed {
            let (kid, step) = (self.get(id), state.kids.len() as u32);
            state.reaches(at, kid.extent());
            let loose = kid.loose.iter();
            state
                .loose
                .extend(loose.map(|loose| loose.within(step, at)));
            state.kids.push((at, Some(id)));
        }
        let fragment = self.get(found);
        let of_first = |of: LayoutUnit| top + of;
        state.baselines = fragment.baselines.map(|of| of.map(of_first));
        let end = top + fragment.size[1];
        let height = state.outer_height(space, end + border[BOTTOM]);
        let height = match style.contained[1] {
            Some(own) => state.outer_height(space, own + state.edges[TOP] + state.edges[BOTTOM]),
            // The legend is not to take what is there of the paddings.
            None => height.max(top + around + border[BOTTOM]),
        };
        state.settled = Some(height);
        if let Some([[_, more], size]) = &mut state.frame {
            size[1] = height - *more;
        }
        Ok(end - padding[BOTTOM])
    }

    /// css-sizing-3 §5.1: a fieldset is as wide as the wider one of its legend and its content box.
    pub(crate) fn fieldset_widths(
        &self,
        contents: &Contents,
        kids: &[BoxId],
    ) -> Result<[LayoutUnit; 2], Vec<Frame>> {
        let (legend, content) = split(kids);
        let mut waits = Vec::new();
        let legend = legend.map(|id| self.contribution(&mut waits, contents, id));
        let own = self.contribution(&mut waits, contents, content);
        let (Some(own), false) = (own, legend == Some(None)) else {
            return Err(waits);
        };
        // The paddings are those that the fieldset has around both.
        let padding = &contents.get(content).style.padding;
        let sides = [LEFT, RIGHT].map(|side| padding[side].get(LayoutUnit::ZERO).or_zero());
        let own = own.map(|width| width - sides[0] - sides[1]);
        let legend = legend.flatten().unwrap_or_default();
        Ok([0, 1].map(|end: usize| own[end].max(legend[end])))
    }
}
