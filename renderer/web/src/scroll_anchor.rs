//! css-scroll-anchoring-1: what is seen stays where it is as something above it becomes larger or smaller. Which node a box that is scrolled keeps
//! in its place is Blink's ScrollAnchor's choice, and it is adjusted as there: whenever a script asks for the layout, and in each frame.
//!
//! Residual. Not covered: the match of a search as the first candidate; a box of a pseudo-element; and an inline box on the way whose margins
//! change. The next diffs build: the place of the match that is found now as a
//! candidate, and what `Shown` has for `::before`. Absence shows as: a page that jumps as a picture above comes in which nothing but such a box is
//! seen.

use crate::boxes::{self, Port, Rect, View, around};
use crate::member::thread;
use crate::rendering;
use crate::sheets::{self, Styled};
use crate::state::States;
use crate::view::edges;
use crate::{document, node, window};
use renderer_base::hash::Seeded;
use renderer_dom::node::{self as dom, Changes, Node, is_connected};
use renderer_dom::{Kind, Tree as _, focus, shadow};
use renderer_heap::{List, Mem, Ref, Value, record};
use renderer_js::interpret::Interpreter;
use renderer_js::machine::{Early, Next, Step};
use renderer_js::object::{ObjectValue, Row};
use renderer_layout::fragment::Away;
use renderer_layout::lines::Units;
use renderer_layout::place::Advances;
use renderer_layout::style::{Overflow, Position, TextStyle, word};
use renderer_layout::tree::ShownId;
use renderer_layout::unit::LayoutUnit;
use std::hash::{BuildHasher, Hash, Hasher};

record! {
    /// What of a document is scrolled down.
    pub struct Anchors = 192 {
        /// Nothing: the next is at a multiple of its size.
        gap: u16,
        /// How many changes the document had when it was looked at last whether something moved.
        adjusted: u32,
        rows: List<Value>,
    }
}

/// How many nodes are known that would keep their place where the ones before them are taken out of the document.
///
/// Residual. Not covered: more of them. The next diff builds: the one that is next as it is asked for, by the layout before the change. Absence
/// shows as: a page that jumps where a script puts another list in the place of that which is seen.
const NEXT: usize = 8;

/// A node that keeps its place, in pixels of the screen.
#[derive(Clone, Copy)]
struct Anchor {
    node: Ref<Node>,
    below: f64,
    /// See `Look::print`.
    print: f64,
}

/// What is scrolled, an element or the document, and the node that keeps its place in it with those behind that. None are known where nothing in it is
/// to, or the boxes did not stand.
type Scrolled = (Ref<Node>, Vec<Anchor>);

fn of(interpreter: &Interpreter<'_>, mem: &Mem) -> Option<Ref<Anchors>> {
    mem.get(rendering::of(interpreter, mem)).anchors.some()
}

pub fn has_any(interpreter: &Interpreter<'_>, mem: &Mem) -> bool {
    of(interpreter, mem).is_some_and(|of| !mem.get(of).rows.is_empty())
}

fn set_rows(interpreter: &Interpreter<'_>, mem: &mut Mem, all: Vec<Scrolled>) {
    let mut rows = List::default();
    for (of, anchors) in all {
        let cells = anchors
            .into_iter()
            .flat_map(|Anchor { node, below, print }| {
                [
                    Value::object(node),
                    Value::number(below),
                    Value::number(print),
                ]
            });
        let row = List::default().extend(mem, std::iter::once(Value::object(of)).chain(cells));
        let row = Row::value(Row::of(mem, row));
        rows = rows.push(mem, row);
    }
    let own = of(interpreter, mem).unwrap_or_else(|| {
        let own = mem.make::<Anchors>(0).0;
        let frames = rendering::of(interpreter, mem);
        mem.edit(frames).anchors = own;
        own
    });
    mem.edit(own).rows = rows;
}

fn read(interpreter: &Interpreter<'_>, mem: &Mem) -> Vec<Scrolled> {
    let Some(own) = of(interpreter, mem) else {
        return Vec::new();
    };
    let row = |row: Value| {
        let cells: Vec<Value> = mem.get(Row::at(row)).cells.iter(mem).collect();
        let number = |of: Value| of.as_number().expect("a number");
        let anchors = cells[1..].as_chunks::<3>().0.iter();
        let anchors = anchors.map(|[node, below, print]| Anchor {
            node: dom::of_value(*node),
            below: number(*below),
            print: number(*print),
        });
        (dom::of_value(cells[0]), anchors.collect())
    };
    mem.get(own).rows.iter(mem).map(row).collect()
}

/// Has `ask` have the boxes with how wide the letters of a text are.
fn with_boxes<R>(
    s: &mut Step<'_, '_>,
    styled: &Styled,
    ask: impl FnOnce(&View<'_>, Advances<'_>) -> R,
) -> Option<R> {
    let mut faces = thread(s.interpreter).faces.take();
    let mut advances = |style: &TextStyle, text: &[u16], units: Units| {
        let mut to = Vec::new();
        if let Some(faces) = &mut faces {
            faces.advances(style, text, units, &mut to);
        }
        to
    };
    let found = boxes::view(s.interpreter, s.mem, styled, |view| {
        view.map(|view| ask(&view, &mut advances))
    });
    thread(s.interpreter).faces = faces;
    found
}

/// What `of` shows was scrolled by the page or the person: it has another node to keep, and so has each box around it. That is sought at once where
/// the boxes stand, since the page may change something behind the scroll.
pub fn is_scrolled(s: &mut Step<'_, '_>, of: Ref<Node>) {
    let document = window::document(s.interpreter, s.mem);
    let mut all = read(s.interpreter, s.mem);
    let (store, mem) = (s.interpreter.store, &*s.mem);
    let above: Vec<Ref<Node>> =
        std::iter::successors(Some(of), |r| shadow::around(store, mem, *r)).collect();
    let is_kept = |own: Ref<Node>| own == document || is_connected(mem, own);
    all.retain(|(own, _)| *own != of && is_kept(*own));
    all.push((of, Vec::new()));
    let styled = sheets::styled(s.interpreter, s.mem);
    let is_other = |own: Ref<Node>| own == document || above.contains(&own);
    if styled.boxes.is_done() {
        let found = with_boxes(s, &styled, |view, faces| {
            let (mut next, mut looked) = (Vec::new(), 0);
            for (own, was) in all {
                if !is_other(own) {
                    next.push((own, was));
                } else if let Some(mut look) = Look::of(view, own, &mut *faces) {
                    if look.is_scrolled() {
                        next.push((own, look.finds()));
                    }
                    looked += look.looked;
                }
            }
            (next, looked)
        });
        let (next, looked) = found.unwrap_or_default();
        s.work.charge(looked);
        all = next;
    } else {
        for (own, anchors) in &mut all {
            if is_other(*own) {
                anchors.clear();
            }
        }
    }
    set_rows(s.interpreter, s.mem, all);
}

/// Whether something that is scrolled may have moved since it was looked at last.
pub fn is_due(interpreter: &Interpreter<'_>, mem: &Mem) -> bool {
    let count = Changes::count(mem, window::document(interpreter, mem));
    let own = of(interpreter, mem).map(|of| mem.get(of));
    own.is_some_and(|own| !own.rows.is_empty() && own.adjusted != count)
}

/// §2.2 Scroll Adjustment: scrolls the first of them whose node was moved by as much, by these boxes. Who asked begins again then.
pub fn adjusts(s: &mut Step<'_, '_>, styled: &Styled) -> Early<()> {
    let document = window::document(s.interpreter, s.mem);
    let mut all = read(s.interpreter, s.mem);
    let (mut next, mut goes, mut looked) = (Vec::new(), None, 0);
    with_boxes(s, styled, |view, faces| {
        // Those in others first: what is seen in one that moves may be what one around it goes by.
        all.sort_by_cached_key(|(of, _)| usize::MAX - view.around(*of).count());
        for (of, anchors) in all {
            if goes.is_some() {
                next.push((of, anchors));
                continue;
            }
            if of != document && !is_connected(view.mem(), of) {
                continue;
            }
            let Some(mut look) = Look::of(view, of, &mut *faces) else {
                continue;
            };
            let Port { at, was, .. } = look.port;
            let mut to = at;
            if look.is_scrolled() {
                let mut kept = None;
                for old in anchors {
                    // The first that is there still.
                    let Some(now) = look.again(old.node) else {
                        continue;
                    };
                    let by = now.below - old.below;
                    // §2.2.2 Suppression Triggers.
                    if !look.is_off && (by == 0.0 || now.print == old.print) {
                        to = look.port.within([at[0].pixels(), at[1].pixels() + by]);
                        kept = Some(Anchor {
                            below: old.below,
                            ..now
                        });
                    }
                    break;
                }
                // The others go with it.
                let by = (to[1] - at[1]).pixels();
                let others = look.finds().into_iter().map(|of| Anchor {
                    below: of.below - by,
                    ..of
                });
                let is_other = |of: &Anchor| kept.is_none_or(|kept| kept.node != of.node);
                let others = others.filter(is_other);
                next.push((of, kept.into_iter().chain(others).take(NEXT).collect()));
            }
            looked += look.looked;
            // What is in it may have become smaller as well.
            goes = (to != was).then_some((of, to));
        }
    });
    s.work.charge(looked);
    set_rows(s.interpreter, s.mem, next);
    let Some((of, to)) = goes else {
        let count = Changes::count(s.mem, document);
        if let Some(own) = self::of(s.interpreter, s.mem) {
            s.mem.edit(own).adjusted = count;
        }
        return Ok(());
    };
    boxes::keep(s.interpreter, s.mem, of, to);
    rendering::scrolled(s.interpreter, s.mem, of, to, Value::UNDEFINED);
    Err(Next::More)
}

fn document_of(mem: &Mem, of: Ref<Node>) -> Ref<Node> {
    match mem.get(of).is_a(Kind::Document) {
        true => of,
        false => mem.get(of).owner(),
    }
}

/// A box that is scrolled, or the window, and what is looked at in it.
struct Look<'a, 'v, 'f> {
    view: &'a View<'v>,
    faces: Advances<'f>,
    of: Ref<Node>,
    port: Port,
    /// What is seen of it without its `scroll-padding`: from the upper left to the lower right corner, from that of the window.
    seen: Rect,
    top: f64,
    is_of_window: bool,
    /// Its `overflow-anchor` is `none`.
    is_off: bool,
    looked: u64,
}

enum Found {
    /// Neither it nor anything in it.
    Nothing,
    /// It is none itself.
    In,
    Partly,
    Wholly,
}

impl<'a, 'v, 'f> Look<'a, 'v, 'f> {
    /// None for one that is no box that scrolls now.
    fn of(view: &'a View<'v>, of: Ref<Node>, faces: Advances<'f>) -> Option<Look<'a, 'v, 'f>> {
        let mem = view.mem();
        let is_of_window = mem.get(of).is_a(Kind::Document);
        let root = node::document_element(mem, document_of(mem, of));
        let port = match is_of_window {
            true => view.window(),
            false => view.scroller(of)?,
        };
        // css-overflow-3 §3.3: what the root says, or its body where that says nothing.
        let said_by = match is_of_window {
            true => {
                let body = document::body(mem, of).some();
                let is_open = word(&view.style(root.some()?), "overflow-y") == "visible";
                body.filter(|_| is_open).unwrap_or(root)
            }
            false => of,
        };
        let is_off = word(&view.style(said_by), "overflow-anchor") == "none";
        let corner = match is_of_window {
            true => [0.0; 2],
            false => {
                let rects = view.laid().rects(of, view.window().at);
                let [left, top, ..] = around(&rects);
                [left, top]
            }
        };
        let corner = [0, 1].map(|axis: usize| corner[axis] + port.start[axis].pixels());
        let padded = if is_of_window { root } else { of };
        let padding = edges(view, padded, "scroll-padding", port.size).map(|of| of * view.zoom());
        let end = |axis: usize| corner[axis] + port.size[axis].pixels();
        Some(Look {
            view,
            faces,
            of,
            port,
            seen: [
                corner[0] + padding[0],
                corner[1] + padding[1],
                end(0) - padding[2],
                end(1) - padding[3],
            ],
            top: corner[1],
            is_of_window,
            is_off,
            looked: 0,
        })
    }

    fn is_scrolled(&self) -> bool {
        self.port.at[1] != LayoutUnit::ZERO
    }

    /// Where a node is, from its upper left corner to its lower right one, with what is in it below. None for one without a box.
    fn area(&mut self, r: Ref<Node>) -> Option<Rect> {
        self.looked += 1;
        let (view, laid) = (self.view, self.view.laid());
        let corner = view.window().at;
        if matches!(view.mem().get(r).kind(), Kind::Text | Kind::CDataSection) {
            let all = laid.text_rects(r, [0, u32::MAX], corner, self.faces);
            let [left, top, wide, high] = around(&all);
            return (!all.is_empty()).then_some([left, top, left + wide, top + high]);
        }
        let own = view.own(r)?;
        let [left, top, wide, high] = around(&laid.rects(r, corner));
        let is_open = own.style.overflow == [Overflow::Visible; 2];
        let more = match is_open {
            true => own.fragment.area(own.style).to[1] - own.fragment.size[1],
            false => LayoutUnit::ZERO,
        };
        let more = more.or_zero().pixels();
        Some([left, top, left + wide, top + high + more])
    }

    /// ScrollAnchor::Examine.
    fn examines(&mut self, r: Ref<Node>) -> Found {
        let mem = self.view.mem();
        let node = mem.get(r);
        let is_text = matches!(node.kind(), Kind::Text | Kind::CDataSection);
        if !is_text {
            if !node.is_a(Kind::Element) {
                return Found::Nothing;
            }
            let style = self.view.style(r);
            if style.hides() || word(&style, "overflow-anchor") == "none" {
                return Found::Nothing;
            }
            let Some(own) = self.view.own(r) else {
                return Found::In;
            };
            let is_held = own.style.inset.iter().any(Option::is_some);
            let goes_with = match own.style.position {
                Position::Fixed => false,
                Position::Sticky => !is_held,
                Position::Absolute => self.is_of_window || self.is_in(self.view.container(r)),
                _ => true,
            };
            if !goes_with {
                return Found::Nothing;
            }
        }
        let Some([left, top, right, bottom]) = self.area(r) else {
            return Found::Nothing;
        };
        let seen = self.seen;
        let is_seen = left < right
            && top < bottom
            && left < seen[2]
            && seen[0] < right
            && top < seen[3]
            && seen[1] < bottom;
        let is_all = seen[0] <= left && seen[1] <= top && right <= seen[2] && bottom <= seen[3];
        match (is_seen, is_all) {
            (false, _) => Found::Nothing,
            (true, true) => Found::Wholly,
            (true, false) => Found::Partly,
        }
    }

    /// Whether an element is the one that scrolls or in it.
    fn is_in(&self, r: Option<Ref<Node>>) -> bool {
        let is_own = |r: Ref<Node>| r == self.of || self.view.around(r).any(|r| r == self.of);
        r.is_some_and(is_own)
    }

    fn children(&self, r: Ref<Node>) -> Vec<Ref<Node>> {
        let laid = self.view.laid();
        shadow::flat_children(laid.store, laid.mem, r).collect()
    }

    /// Those out of the flow that a box holds and that stand in another box of it: ScrollAnchor::FindAnchorInOOFs.
    fn away(&self, r: Ref<Node>) -> Vec<Ref<Node>> {
        let Some(own) = self.view.own(r) else {
            return Vec::new();
        };
        let boxes = self.view.laid().boxes;
        let of = |away: &Away| {
            let first = ShownId { of: r, part: 0 };
            let last = away.way.steps().try_fold(first, |at, step| {
                let kids = &boxes.find(at)?.kids;
                *kids.get(step as usize)?
            })?;
            let element = boxes.find(last)?.of;
            let is_other = self.view.around(element).next() != Some(r);
            (element != r && is_other).then_some(element)
        };
        let all = own.fragment.away.iter();
        all.filter_map(of).collect()
    }

    /// §2.1 Anchor Node Selection: the one, and those that would be it if those before them were not there.
    fn finds(&mut self) -> Vec<Anchor> {
        if self.is_off {
            return Vec::new();
        }
        let mut found = Vec::new();
        if let Some(first) = self.field() {
            self.walks(vec![first], &mut found);
        }
        self.walks(self.children(self.of), &mut found);
        found.into_iter().filter_map(|r| self.again(r)).collect()
    }

    /// "The DOM anchor of the focused area of the document, if such an anchor is text editable."
    fn field(&mut self) -> Option<Ref<Node>> {
        let laid = self.view.laid();
        let states = States {
            store: laid.store,
            mem: laid.mem,
        };
        let focused = focus::focused(laid.mem, document_of(laid.mem, self.of))?;
        let is_one = states.is_edited(focused) || states.is_one(focused, &["textarea", "input"]);
        let view = self.view;
        let way = || std::iter::once(focused).chain(view.around(focused));
        let boxed = way().find(|r| view.own(*r).is_some());
        let of = self.of;
        let boxed = boxed.filter(|r| is_one && self.is_in(self.view.around(*r).next()))?;
        // Neither it nor one around is left out.
        let mut up = way().skip_while(|r| *r != boxed).take_while(|r| *r != of);
        up.all(|r| !matches!(self.examines(r), Found::Nothing))
            .then_some(boxed)
    }

    /// The candidate examination algorithm for these, one behind the other, and on from each that it finds.
    fn walks(&mut self, first: Vec<Ref<Node>>, found: &mut Vec<Ref<Node>>) {
        struct Open {
            of: Option<Ref<Node>>,
            /// It is seen in part, so it is taken where nothing in it is.
            is_one: bool,
            next: std::vec::IntoIter<Ref<Node>>,
            has_away: bool,
        }
        let mut open = vec![Open {
            of: None,
            is_one: false,
            next: first.into_iter(),
            has_away: false,
        }];
        while let Some(last) = open.last_mut().filter(|_| found.len() < NEXT) {
            let Some(r) = last.next.next() else {
                if std::mem::take(&mut last.has_away) {
                    let of = last.of.expect("one that has a box");
                    last.next = self.away(of).into_iter();
                    continue;
                }
                found.extend(last.of.filter(|_| last.is_one));
                open.pop();
                continue;
            };
            let seen = self.examines(r);
            let is_one = matches!(seen, Found::Partly);
            match seen {
                Found::Nothing => {}
                Found::Wholly => found.push(r),
                Found::In | Found::Partly => open.push(Open {
                    of: Some(r),
                    is_one,
                    next: self.children(r).into_iter(),
                    has_away: is_one,
                }),
            }
        }
    }

    /// Where the node is now. None for one that is not there any more.
    fn again(&mut self, node: Ref<Node>) -> Option<Anchor> {
        if !is_connected(self.view.mem(), node) {
            return None;
        }
        let [_, top, ..] = self.area(node)?;
        Some(Anchor {
            node,
            // As both are painted, in whole pixels.
            below: (top - self.top + 0.5).floor(),
            print: self.print(node),
        })
    }

    /// §2.2.2: a sum of the properties whose change on the way from the node to what scrolls has it stay where it is.
    fn print(&self, node: Ref<Node>) -> f64 {
        let mut sum = Seeded::ALIKE.build_hasher();
        let is_element = self.view.mem().get(node).is_a(Kind::Element);
        let way = is_element.then_some(node).into_iter();
        for r in way.chain(self.view.around(node)) {
            if let Some(own) = self.view.own(r) {
                let of = own.style;
                (&of.inset, &of.margin, &of.padding, &of.position).hash(&mut sum);
                (&of.size, &of.least, &of.most, &of.moves).hash(&mut sum);
            }
            if r == self.of {
                break;
            }
        }
        // As many bits as a number has.
        (sum.finish() >> 11) as f64
    }
}
