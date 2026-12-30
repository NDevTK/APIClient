//! css-overflow-3 §3 Scrolling and Clipping Overflow, the scroll bar: what the person does with one of a box or of the window. The steps
//! and their times are those of Chrome 159 on Linux (cc's ScrollbarController): the track goes on by the most of what is seen and an arrow
//! by a line, at once and then, held for a moment, as fast as twenty of these a second, which the track does until the thumb is under the
//! pointer; a thumb goes with the pointer wherever that is.
//!
//! Residual. Not covered: a bar in a box that is turned or made larger, whose thumb goes faster than the pointer; the corner between two
//! bars, where Chrome finds what is in the box and here is the box; Chromium's way on Windows, where a thumb springs back whose pointer is
//! far away, which was measured nowhere; and a look under the pointer of one that the page has nothing for. The next
//! diffs build: the way of the pointer in the space of the box; and the state of a bar where it is painted. Absence shows as: a thumb that
//! leaves the pointer in a zoomed panel, and one that does not darken as it is held.

use crate::boxes::View;
use crate::member::web;
use crate::view::{asked, scroll};
use crate::{document, node, rendering, tasks, window};
use raster::scroll_bar::{self, Range};
use renderer_css::pseudo::state;
use renderer_dom::Tree as _;
use renderer_dom::node::Node;
use renderer_dom::pointed::{self, Holds, Slide};
use renderer_heap::{Mem, Ref, Value};
use renderer_js::machine::{Early, Next, Step};
use renderer_js::need;
use renderer_layout::bars::{Goes, Own as Styled, Part as Own, Stands};
use renderer_layout::hit::{At, On};
use renderer_layout::unit::LayoutUnit;

/// How long a press is held before it goes on, in milliseconds, the time of a frame, and how many steps are in a second then:
/// cc's kInitialAutoscrollTimerDelay and kAutoscrollMultiplier.
const FIRST: f64 = 250.0;
const FRAME: f64 = 1000.0 / 60.0;
const STEPS: f64 = 20.0;

/// ScrollableArea's PixelsPerLineStep and MinFractionToStepWhenPaging.
const LINE: f64 = 40.0;
const PAGE: f64 = 0.875;

/// A bar and what it says, in pixels of the screen: a bar is as wide at any zoom.
#[derive(Clone)]
struct Bar {
    axis: usize,
    /// From where to where it goes along its axis, and over that.
    along: [f64; 2],
    over: [f64; 2],
    range: Range,
    /// What the page has for it.
    own: Option<Styled>,
    /// So many pixels of the screen are one.
    scale: f64,
}

/// What of a bar is at a place along it.
#[derive(Clone, Copy, PartialEq)]
enum Part {
    Arrow(f64),
    Track(f64),
    Thumb,
    /// Beside the track that the page has for it.
    Nothing,
}

/// A place on a bar: of what box, or the document for the window's, and along what axis.
#[derive(Clone, Copy)]
pub struct Place {
    pub of: Ref<Node>,
    axis: usize,
    /// How far along the bar it is.
    at: f64,
    /// `bars::Part::number` of what is there, 0 where the page has nothing for the bar.
    pub part: u32,
}

impl Bar {
    /// Those of a port, with how wide the one at the side is and how high the one below.
    fn all([start, size]: [[f64; 2]; 2], bars: [f64; 2], is_left: bool, port: Seen) -> Vec<Bar> {
        let end = [start[0] + size[0], start[1] + size[1]];
        let mut all = Vec::new();
        for axis in [1, 0] {
            let wide = bars[1 - axis];
            if wide <= 0.0 {
                continue;
            }
            let from = match axis {
                1 if is_left => start[0] - wide,
                1 => end[0],
                _ => end[1],
            };
            all.push(Bar {
                axis,
                along: [start[axis], end[axis]],
                over: [from, from + wide],
                range: Range {
                    seen: size[axis] as f32,
                    whole: port.whole[axis] as f32,
                    at: port.at[axis] as f32,
                },
                own: port.own.clone(),
                scale: port.scale,
            });
        }
        all
    }

    fn holds(&self, point: [f64; 2]) -> bool {
        let [from, to] = self.along;
        let [first, last] = self.over;
        (from..to).contains(&point[self.axis]) && (first..last).contains(&point[1 - self.axis])
    }

    fn length(&self) -> f64 {
        self.along[1] - self.along[0]
    }

    /// How wide it is, and how long the part at each end is that has an arrow.
    fn width(&self) -> f32 {
        (self.over[1] - self.over[0]) as f32
    }

    fn end(&self) -> f64 {
        scroll_bar::end(self.width()).into()
    }

    fn stands(&self) -> Option<Stands> {
        let Range { seen, whole, at } = self.range;
        let goes = Goes { seen, whole, at };
        let own = self.own.as_ref()?;
        Some(own.stands(self.axis, self.length() as i32, goes))
    }

    fn thumb(&self) -> Option<[f64; 2]> {
        if let Some(stands) = self.stands() {
            let [from, to] = stands.of(Own::Thumb).map(f64::from);
            return (from < to).then_some([from, to]);
        }
        let thumb = scroll_bar::thumb([self.length() as f32, self.width()], self.range);
        thumb.map(|of| of.map(f64::from))
    }

    /// What is there of what the page has for the bar: ScrollbarTheme::HitTest.
    fn own_part(&self, at: f64) -> Option<Own> {
        let stands = self.stands()?;
        let all = [
            Own::Thumb,
            Own::Before,
            Own::Behind,
            Own::BackAtStart,
            Own::BackAtEnd,
            Own::ForwardAtStart,
            Own::ForwardAtEnd,
            Own::Track,
            Own::Bar,
        ];
        let holds = |of: &Own| {
            let [from, to] = stands.of(*of).map(f64::from);
            (from..to).contains(&at)
        };
        all.into_iter().find(holds)
    }

    fn part(&self, at: f64) -> Part {
        if self.own.is_some() {
            return match self.own_part(at) {
                Some(Own::Thumb) => Part::Thumb,
                Some(Own::Before) => Part::Track(-1.0),
                Some(Own::Behind) => Part::Track(1.0),
                Some(Own::BackAtStart | Own::BackAtEnd) => Part::Arrow(-1.0),
                Some(Own::ForwardAtStart | Own::ForwardAtEnd) => Part::Arrow(1.0),
                Some(Own::Bar | Own::Track) | None => Part::Nothing,
            };
        }
        let end = self.end().min(self.length() / 2.0);
        match self.thumb() {
            _ if at < end => Part::Arrow(-1.0),
            _ if at >= self.length() - end => Part::Arrow(1.0),
            Some([from, _]) if at < from => Part::Track(-1.0),
            Some([_, to]) if at >= to => Part::Track(1.0),
            _ => Part::Thumb,
        }
    }

    /// How far what it scrolls goes with the thumb for each pixel.
    fn rate(&self) -> f64 {
        let Some([from, to]) = self.thumb() else {
            return 0.0;
        };
        let room = match self.stands() {
            Some(Stands { room, .. }) => f64::from(room[1] - room[0]),
            None => self.length() - 2.0 * self.end(),
        };
        let room = room - (to - from);
        let goes = f64::from(self.range.whole - self.range.seen);
        if room > 0.0 { goes / room } else { 0.0 }
    }

    /// How far a step of one of its parts goes.
    fn step(&self, part: Part) -> f64 {
        match part {
            Part::Arrow(way) => way * LINE * self.scale,
            Part::Track(way) => {
                let page = f64::from(self.range.seen) * PAGE;
                // As in Chrome 159: the bars that the page has something for scroll by whole pixels in another way than the others.
                let page = match self.own {
                    Some(_) => page.round(),
                    None => page.floor(),
                };
                way * page.max(1.0)
            }
            Part::Thumb | Part::Nothing => 0.0,
        }
    }
}

/// How large all is that a port shows, and how far it is from its beginning.
struct Seen {
    whole: [f64; 2],
    at: [f64; 2],
    own: Option<Styled>,
    scale: f64,
}

/// The bars of a box, or of the window for the document, in the space of its own corner or in that of the window.
fn bars(view: &View<'_>, of: Ref<Node>) -> Vec<Bar> {
    let laid = view.laid();
    let pixels = |of: [LayoutUnit; 2]| of.map(LayoutUnit::pixels);
    let (port, bars, is_left, own) = if of == laid.document() {
        let run = laid.run;
        let own = laid.boxes.bars.as_ref();
        (view.window(), run.shown_bars(), run.is_bar_left(), own)
    } else {
        let Some((port, (own, _))) = view.scroller(of).zip(laid.inside_of(of)) else {
            return Vec::new();
        };
        (
            port,
            own.fragment.shown_bars(),
            own.fragment.is_bar_left,
            Some(&own.style.bars),
        )
    };
    let [first, _] = port.ends();
    let seen = Seen {
        whole: pixels(port.whole()),
        at: [0, 1].map(|axis: usize| (port.at[axis] - first[axis]).pixels()),
        own: own.and_then(|of| of.own.clone()),
        scale: view.scale(),
    };
    Bar::all(
        [port.start, port.size].map(pixels),
        pixels(bars),
        is_left,
        seen,
    )
}

/// What bar of the window a point of it is on.
pub fn of_window(view: &View<'_>, point: [f64; 2]) -> Option<Place> {
    let point = point.map(|side| side * view.zoom());
    place(view, view.laid().document(), point)
}

/// What bar of a box the point is on that found it.
pub fn of_box(view: &View<'_>, found: &At) -> Option<Place> {
    let On::Box(unit, point) = found.on else {
        return None;
    };
    let own = [0, 1].map(|axis: usize| point[axis] - unit.at[axis].pixels());
    place(view, found.element, own)
}

fn place(view: &View<'_>, of: Ref<Node>, point: [f64; 2]) -> Option<Place> {
    let bar = bars(view, of).into_iter().find(|bar| bar.holds(point))?;
    let at = point[bar.axis] - bar.along[0];
    let part = bar.own_part(at);
    let is_window = of == view.laid().document();
    Some(Place {
        of,
        axis: bar.axis,
        at,
        part: part.map_or(0, |part| part.number(bar.axis, is_window)),
    })
}

/// In which of `pseudo::state` a part of a bar of an element is, or of the window's for the root and its body.
pub fn states(mem: &Mem, element: Ref<Node>, (axis, part): (usize, Own)) -> u16 {
    let document = mem.get(element).owner();
    let root = node::document_element(mem, document);
    let is_window = element == root || document::body(mem, document) == element;
    let is_its = |of: &(Own, usize, bool)| of.1 == axis && part.is_with(of.0);
    let over = |on: Ref<Node>, of_window: bool| {
        let [over, _] = pointed::parts(mem, on);
        let over = over.and_then(Own::numbered).filter(is_its);
        over.is_some_and(|(.., own)| own == of_window)
    };
    let is_over = over(element, false) || is_window && over(root, true);
    let held = pointed::held(mem, document);
    let held = held.filter(|of| of.of == element || is_window && of.of == document);
    let is_held = held.is_some_and(|of| {
        let is = |own: Own| is_its(&(own, of.axis as usize, false));
        let is_back = of.way < 0.0;
        match of.what {
            what if what == Holds::Thumb as u16 => is(Own::Thumb),
            what if what == Holds::Track as u16 => {
                is(if is_back { Own::Before } else { Own::Behind })
            }
            _ if is_back => is(Own::BackAtStart) || is(Own::BackAtEnd),
            _ => is(Own::ForwardAtStart) || is(Own::ForwardAtEnd),
        }
    });
    let all = [(is_over, state::HOVER), (is_held, state::ACTIVE)];
    all.iter().filter(|(is, _)| *is).map(|(_, bit)| bit).sum()
}

/// What the styles of its parts go by is another, by whether one is pressed.
fn is_pressed(s: &mut Step<'_, '_>, bar: &Bar, of: Ref<Node>) {
    if bar.own.is_some() {
        let document = window::document(s.interpreter, s.mem);
        let root = node::document_element(s.mem, document);
        pointed::note(s.mem, if of == document { root } else { of });
    }
}

/// The bar along an axis, as it is now.
fn bar(s: &mut Step<'_, '_>, of: Ref<Node>, axis: usize) -> Early<Option<Bar>> {
    let found = asked(s, of, |view| {
        bars(view, of).into_iter().find(|bar| bar.axis == axis)
    })?;
    Ok(found.flatten())
}

/// The person pressed the first button there, with the pointer at `at` of the window: a thumb is held from now on, and the others go on.
pub fn presses(s: &mut Step<'_, '_>, on: Place, at: [f64; 2]) -> Early<()> {
    let Some(bar) = bar(s, on.of, on.axis)? else {
        return Ok(());
    };
    let part = bar.part(on.at);
    if part == Part::Nothing {
        return Ok(());
    }
    if part != Part::Thumb {
        goes(s, on.of, on.axis, bar.step(part), "smooth")?;
    }
    let at = at[on.axis] * window::sizes(s.interpreter, s.mem).zoom;
    let document = window::document(s.interpreter, s.mem);
    let timer = match part {
        Part::Thumb => Value::HOLE,
        _ => later(s, FIRST),
    };
    pointed::hold(
        s.mem,
        document,
        Slide {
            of: on.of,
            axis: on.axis as u32,
            what: match part {
                Part::Thumb => Holds::Thumb,
                Part::Arrow(_) => Holds::Arrow,
                Part::Track(_) | Part::Nothing => Holds::Track,
            } as u16,
            way: match part {
                Part::Arrow(way) | Part::Track(way) => way,
                Part::Thumb | Part::Nothing => bar.rate(),
            },
            // Where the bar begins in the window, by which later places of the pointer are places along it.
            begins: at - on.at,
            grabbed: on.at,
            from: f64::from(bar.range.at),
            at: on.at,
            timer,
        },
    );
    is_pressed(s, &bar, on.of);
    Ok(())
}

fn later(s: &mut Step<'_, '_>, delay: f64) -> Value {
    let machine = web(s.interpreter.store).slides;
    tasks::queue_later(s.interpreter, s.mem, machine, [], delay)
}

/// Scrolls by so much along an axis.
fn goes(s: &mut Step<'_, '_>, of: Ref<Node>, axis: usize, by: f64, how: &str) -> Early<()> {
    let goal = |port: &crate::boxes::Port| {
        [0, 1].map(|own: usize| (own == axis).then(|| port.at[axis].pixels() + by))
    };
    scroll(s, of, goal, how).map(|_| ())
}

/// The pointer moved to `at` of the window while a bar is held.
pub fn moves(s: &mut Step<'_, '_>, held: Slide, at: [f64; 2]) -> Early<()> {
    let axis = held.axis as usize;
    let along = at[axis] * window::sizes(s.interpreter, s.mem).zoom - held.begins;
    if held.what == Holds::Thumb as u16 {
        let to = held.from + (along - held.grabbed) * held.way;
        let goal = |port: &crate::boxes::Port| {
            let [first, _] = port.ends();
            [0, 1].map(|own: usize| (own == axis).then(|| first[axis].pixels() + to))
        };
        scroll(s, held.of, goal, "instant")?;
    }
    let document = window::document(s.interpreter, s.mem);
    let rests = held.what != Holds::Thumb as u16 && held.timer == Value::HOLE;
    let timer = if rests { later(s, FRAME) } else { held.timer };
    let held = Slide {
        at: along,
        timer,
        ..held
    };
    pointed::hold(s.mem, document, held);
    Ok(())
}

/// All buttons are up. That the scroll ended is told where it went somewhere since the press.
pub fn lets_go(s: &mut Step<'_, '_>) -> Early<()> {
    let document = window::document(s.interpreter, s.mem);
    let Some(held) = pointed::held(s.mem, document) else {
        return Ok(());
    };
    let now = bar(s, held.of, held.axis as usize)?;
    let timer = pointed::lets_go(s.mem, document);
    tasks::cancel(s.mem, timer, 0);
    if let Some(now) = &now {
        is_pressed(s, now, held.of);
    }
    if now.is_some_and(|now| f64::from(now.range.at) != held.from) {
        rendering::scroll_rests(s.interpreter, s.mem, held.of);
    }
    Ok(())
}

/// The task of a bar that is held and goes on: a frame's part of its steps.
pub fn slides(s: &mut Step<'_, '_>) -> Next {
    let document = window::document(s.interpreter, s.mem);
    let Some(held) = pointed::held(s.mem, document) else {
        return Next::Return(Value::UNDEFINED);
    };
    let axis = held.axis as usize;
    let Some(bar) = need!(bar(s, held.of, axis)) else {
        return Next::Return(Value::UNDEFINED);
    };
    let is_track = held.what == Holds::Track as u16;
    let part = if is_track {
        Part::Track(held.way)
    } else {
        Part::Arrow(held.way)
    };
    // While the pointer is on something else, as the thumb that came there, it waits for the next move of that.
    let goes_on = bar.part(held.at) == part;
    if goes_on {
        let most = bar.step(part) * STEPS * FRAME / 1000.0;
        // The thumb goes no further than under the pointer.
        let left = bar.thumb().filter(|_| is_track).map(|[from, to]| {
            let way = if held.way > 0.0 {
                held.at + 1.0 - to
            } else {
                held.at - from
            };
            way.abs() * bar.rate()
        });
        let by = left.map_or(most, |left| held.way * most.abs().min(left.ceil()));
        need!(goes(s, held.of, axis, by, "instant"));
    }
    let timer = if goes_on {
        later(s, FRAME)
    } else {
        Value::HOLE
    };
    pointed::hold(s.mem, document, Slide { timer, ..held });
    Next::Return(Value::UNDEFINED)
}
