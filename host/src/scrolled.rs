//! The person's page as they have scrolled it, ahead of the page's own frame: Chromium's compositor-driven scroll over the
//! page past the window's edges (ahead.rs). A wheel moves what the window shows at once and still goes to the page, whose
//! next frame says which wheels it is after; the others are added to it. The page's own scroll is the one that counts, so
//! once it holds every wheel its frame is what the window shows.

use std::collections::VecDeque;
use std::time::{Duration, Instant};

use apiclient_compositor::{Frame, Piece, PieceInk, slide};
use apiclient_engine::ahead::{Ahead, AheadInk, FrameMark, Moving};
use apiclient_engine::protocol::{PaintLayer, Picture};

use crate::registry::InstanceId;

/// How long a page's content stands before what is past its edges is read, so a page still loading or moving is not read
/// at each of its frames; and the part of its time those reads may take of a page that never stands, one in this many.
const STANDS: Duration = Duration::from_millis(200);
const SHARE: u32 = 10;

#[derive(Default)]
pub struct Scrolled {
    /// Whose frame it is.
    page: Option<(InstanceId, String)>,
    mark: Option<FrameMark>,
    /// Since when the frame's content is what it is.
    since: Option<Instant>,
    ahead: Option<Ahead>,
    /// How much of the page past the edges was asked for, in device pixels, when, and how long the answer took.
    margin: i32,
    read: Option<(Instant, Duration)>,
    /// The content that cannot be scrolled before it is painted.
    refused: Option<u64>,
    /// The wheels over the page its frame is not after, oldest first; how many there were; and how many the page was handed.
    wheels: VecDeque<Wheel>,
    turned: u32,
    handed: u32,
    /// The window shows what is ahead of the page's frame. It goes on with what was read as the page's content changes under
    /// the scroll, and never begins with what is of another content.
    sliding: bool,
}

/// A wheel the page's frame is not after.
struct Wheel {
    number: u32,
    /// The device point of the window it was turned over, and how far, in device pixels.
    over: (f64, f64),
    turned: f64,
    /// How far it moves the window: 0 where something else takes it, None while nothing says what is under it.
    moves: Option<f64>,
}

impl Scrolled {
    /// `mark` is of the frame the window shows, the page's `document` in instance `at`.
    pub fn stands(&mut self, at: InstanceId, document: &str, mark: FrameMark, now: Instant) {
        self.of(at, document);
        if self.mark.is_none_or(|m| m.content != mark.content) {
            self.since = Some(now);
        }
        self.mark = Some(mark);
        self.wheels.retain(|w| w.number > mark.wheels);
        self.slide();
    }

    fn slide(&mut self) {
        let same = self
            .ahead
            .as_ref()
            .is_some_and(|a| self.mark.is_some_and(|m| m.content == a.content));
        self.sliding = (same || self.sliding) && self.target().is_some();
    }

    fn of(&mut self, at: InstanceId, document: &str) {
        if self
            .page
            .as_ref()
            .is_none_or(|(i, d)| (*i, d.as_str()) != (at, document))
        {
            *self = Scrolled {
                page: Some((at, document.to_owned())),
                ..Scrolled::default()
            };
        }
    }

    /// A wheel over the page at device point `over` of the window, which moves it by `delta` device pixels where nothing
    /// else takes it; `added` to the one before it, which the page was not handed yet.
    pub fn turn(&mut self, over: (f64, f64), delta: f64, added: bool) {
        let moves = self.moves(over, delta);
        if added && let Some(last) = self.wheels.back_mut() {
            last.turned += delta;
            last.moves = last.moves.zip(moves).map(|(a, b)| a + b);
        } else {
            self.turned += 1;
            self.wheels.push_back(Wheel {
                number: self.turned,
                over,
                turned: delta,
                moves,
            });
        }
        self.slide();
    }

    fn moves(&self, over: (f64, f64), delta: f64) -> Option<f64> {
        let mark = self.mark?;
        if mark.blocked || delta == 0.0 {
            return Some(0.0);
        }
        self.ahead
            .as_ref()
            .filter(|a| a.content == mark.content || self.sliding)?;
        Some(if self.holds(over) { 0.0 } else { delta })
    }

    /// The page was handed the oldest wheel it was not.
    pub fn hand(&mut self) {
        self.handed += 1;
        debug_assert!(
            self.handed <= self.turned,
            "a page was handed {} wheels of the {} turned over it",
            self.handed,
            self.turned
        );
    }

    /// The wheels the page was not handed go to no page.
    pub fn drop_waiting(&mut self) {
        self.turned = self.handed;
        let handed = self.handed;
        self.wheels.retain(|w| w.number <= handed);
        self.slide();
    }

    /// Where the window is scrolled to as the person sees it, None where that is where the page's frame has it.
    pub fn to(&self) -> Option<i32> {
        self.target().filter(|_| self.sliding)
    }

    fn target(&self) -> Option<i32> {
        let (mark, ahead) = (self.mark?, self.ahead.as_ref()?);
        let end = f64::from(ahead.end);
        let to = self.wheels.iter().fold(f64::from(mark.to), |y, w| {
            (y + w.moves.unwrap_or(0.0)).clamp(0.0, end)
        });
        // No further than there is a picture of.
        let to = (to.round() as i32).clamp(
            ahead.at.saturating_sub(self.margin),
            ahead.at.saturating_add(self.margin),
        );
        (to != mark.at).then_some(to)
    }

    /// Whether a wheel at device point (`x`, `y`) may scroll something other than the window, or what it does is not known.
    fn holds(&self, (x, y): (f64, f64)) -> bool {
        let (Some(mark), Some(ahead)) = (self.mark, &self.ahead) else {
            return true;
        };
        let to = self.to().unwrap_or(mark.at);
        ahead.held.iter().any(|h| {
            let r = moved_to(h, ahead.at, to);
            x >= r[0] && y >= r[1] && x < r[2] && y < r[3]
        })
    }

    /// When the page past the edges is to be read of the page in instance `at`: None where what is held is of the frame's
    /// content and reaches far enough. At once for a page of which nothing was read, and for a wheel waiting on what is under
    /// it; else once the content stands.
    pub fn due(&self, at: InstanceId) -> Option<Instant> {
        let (mark, since) = (self.mark?, self.since?);
        if self.page.as_ref()?.0 != at || mark.serial == 0 || self.refused == Some(mark.content) {
            return None;
        }
        let rests = |read: (Instant, Duration)| read.0 + read.1 * SHARE;
        match &self.ahead {
            Some(a) if a.content == mark.content => {
                let far = mark.at.abs_diff(a.at) > self.margin.unsigned_abs() / 2;
                let more = match mark.at > a.at {
                    true => a.at.saturating_add(self.margin) < a.end,
                    false => a.at > self.margin,
                };
                (far && more).then_some(since)
            }
            held => {
                let waits = self.wheels.iter().any(|w| w.moves.is_none());
                if held.is_none() || waits {
                    return Some(since);
                }
                let stands = since + STANDS;
                Some(self.read.map_or(stands, |r| rests(r).max(stands)))
            }
        }
    }

    /// Lets go of the page past the edges, for the memory it holds, and reads none of this content again: whether it held any.
    pub fn let_go(&mut self) -> bool {
        if self.ahead.take().is_none() {
            return false;
        }
        self.refused = self.mark.map(|m| m.content);
        self.slide();
        true
    }

    /// What the page past the edges is, asked for with `margin` device pixels at `asked`; None where it cannot be scrolled.
    pub fn reads(&mut self, ahead: Option<Ahead>, margin: i32, asked: Instant, took: Duration) {
        self.read = Some((asked + took, took));
        self.margin = margin;
        let content = self.mark.map(|m| m.content);
        // The answer for a page left meanwhile is none of this one's.
        if ahead.as_ref().is_some_and(|a| Some(a.content) != content) {
            return;
        }
        self.refused = match &ahead {
            None => content,
            Some(_) => None,
        };
        self.ahead = ahead;
        for i in 0..self.wheels.len() {
            let w = &self.wheels[i];
            if w.moves.is_none() {
                self.wheels[i].moves = self.moves(w.over, w.turned);
                self.slide();
            }
        }
        self.slide();
    }

    /// `page` scrolled to where the person has it, with `child` answering each child document's own picture: its layers are
    /// then what an act finds under the pointer. None where the page's frame has it.
    pub fn picture(
        &self,
        page: &Picture,
        child: impl Fn(&str) -> Option<Frame>,
    ) -> Option<Picture> {
        let (to, ahead) = (self.to()?, self.ahead.as_ref()?);
        let children: Vec<Option<Frame>> = ahead
            .layers
            .iter()
            .map(|l| match &l.ink {
                AheadInk::Surface(PaintLayer::Surface { document, .. }) => child(document),
                _ => None,
            })
            .collect();
        let mut layers = Vec::new();
        let mut pieces = Vec::new();
        for (l, child) in ahead.layers.iter().zip(&children) {
            let down = l.mover.moved(ahead.at, to);
            let mut within = [0, 0, i64::from(page.width), i64::from(page.height)];
            for c in &l.apart {
                let [x0, y0, x1, y1] = moved_to(c, ahead.at, to).map(|v| v as i64);
                within = [
                    within[0].max(x0),
                    within[1].max(y0),
                    within[2].min(x1),
                    within[3].min(y1),
                ];
            }
            match &l.ink {
                AheadInk::Picture {
                    x,
                    y,
                    width,
                    height,
                    rgba,
                } => {
                    let ink = PieceInk::Picture {
                        rgba,
                        x: *x,
                        y: y.saturating_add(down),
                        width: *width,
                        height: *height,
                    };
                    let piece = Piece { ink, within };
                    // What inks over a child keeps the pointer from it.
                    if !layers.is_empty() {
                        layers.push(PaintLayer::Picture(piece.pixels(page.width, page.height)));
                    }
                    pieces.push(piece);
                }
                AheadInk::Surface(surface) => {
                    let surface = shifted(surface, down, &within);
                    if let PaintLayer::Surface {
                        origin,
                        clip,
                        radii,
                        ..
                    } = &surface
                    {
                        let ink = PieceInk::Surface {
                            child: child.as_ref(),
                            origin: *origin,
                            clip: *clip,
                            radii: *radii,
                        };
                        pieces.push(Piece { ink, within });
                    }
                    layers.push(surface);
                }
            }
        }
        let frame = slide(page.width, page.height, page.canvas, &pieces);
        let mut out = page.clone();
        out.rgba = frame.into_rgba();
        out.layers = layers;
        Some(out)
    }
}

/// Where `r`, drawn where the window was scrolled to `at`, is where it is scrolled to `to`.
fn moved_to(r: &Moving, at: i32, to: i32) -> [f64; 4] {
    let down = f64::from(r.mover.moved(at, to));
    let [x0, y0, x1, y1] = r.rect;
    [x0, y0 + down, x1, y1 + down]
}

/// A child surface `down` device pixels further down, cut to `within`.
fn shifted(l: &PaintLayer, down: i32, within: &[i64; 4]) -> PaintLayer {
    let mut l = l.clone();
    if let PaintLayer::Surface { origin, clip, .. } = &mut l {
        origin.1 = origin.1.saturating_add(down);
        clip[1] += f64::from(down);
        clip[3] += f64::from(down);
        // A clip that leaves nothing is an empty rectangle.
        for k in 0..2 {
            clip[k] = clip[k].max(within[k] as f64);
            clip[k + 2] = clip[k + 2].min(within[k + 2] as f64).max(clip[k]);
        }
    }
    l
}

#[cfg(test)]
mod tests {
    use super::*;
    use apiclient_engine::ahead::{AheadLayer, Mover};
    use apiclient_engine::protocol::Grade;

    const DOC: &str = "d";

    fn moving(mover: Mover, rect: [f64; 4]) -> Moving {
        Moving { mover, rect }
    }

    fn mark(content: u64, at: i32, wheels: u32) -> FrameMark {
        FrameMark {
            serial: content * 1000 + at as u64,
            loaded: true,
            content,
            at,
            to: at,
            wheels,
            blocked: false,
        }
    }

    /// A page of 1 x 40 pixels, each row its number, read where the window of 4 rows is at `at` with 8 past each edge, under a
    /// bar that stands still in the window's first row.
    fn ahead(content: u64, at: i32) -> Ahead {
        let (from, to) = ((at - 8).max(0), (at + 12).min(40));
        let picture = |mover, y, height, rgba| AheadLayer {
            mover,
            ink: AheadInk::Picture {
                x: 0,
                y,
                width: 1,
                height,
                rgba,
            },
            apart: Vec::new(),
        };
        let rows = (from..to).flat_map(|r| [r as u8, 0, 0, 255]).collect();
        let layers = vec![
            picture(Mover::Scrolls, from - at, (to - from) as u32, rows),
            picture(Mover::Still, 0, 1, vec![200, 0, 0, 255]),
        ];
        Ahead {
            content,
            at,
            end: 36,
            held: vec![moving(Mover::Scrolls, [0.0, 2.0, 1.0, 3.0])],
            layers,
        }
    }

    fn page() -> Picture {
        Picture {
            world: b"baseline".to_vec(),
            grade: Grade::Baseline,
            framed: true,
            complete: true,
            loaded: true,
            canvas: [255; 3],
            width: 1,
            height: 4,
            rgba: vec![0; 16],
            layers: Vec::new(),
        }
    }

    fn rows(s: &Scrolled) -> Option<Vec<u8>> {
        let p = s.picture(&page(), |_| None)?;
        Some(p.rgba.chunks_exact(4).map(|px| px[0]).collect())
    }

    fn seated(now: Instant) -> Scrolled {
        let mut s = Scrolled::default();
        s.stands(InstanceId(1), DOC, mark(1, 0, 0), now);
        s.reads(Some(ahead(1, 0)), 8, now, Duration::ZERO);
        s
    }

    #[test]
    fn what_is_let_go_shows_the_frame_and_is_read_again_of_other_content_alone() {
        let now = Instant::now();
        let mut s = seated(now);
        s.turn((0.0, 0.0), 3.0, false);
        assert!(s.let_go());
        assert_eq!(rows(&s), None);
        assert!(!s.let_go());
        assert_eq!(s.due(InstanceId(1)), None);
        s.stands(InstanceId(1), DOC, mark(2, 0, 0), now);
        assert!(s.due(InstanceId(1)).is_some());
    }

    #[test]
    fn a_wheel_moves_the_page_before_its_frame_and_the_frame_takes_over() {
        let now = Instant::now();
        let mut s = seated(now);
        assert_eq!(rows(&s), None);
        s.turn((0.0, 0.0), 3.0, false);
        assert_eq!(rows(&s), Some(vec![200, 4, 5, 6]));
        s.hand();
        // One the page was not handed yet, and another added to it.
        s.turn((0.0, 0.0), 1.0, false);
        s.turn((0.0, 0.0), 1.0, true);
        assert_eq!(s.to(), Some(5));
        // The frame after the first wheel: the other two are still ahead of it, over the page as it was read.
        s.stands(InstanceId(1), DOC, mark(1, 3, 1), now);
        assert_eq!(rows(&s), Some(vec![200, 6, 7, 8]));
        s.hand();
        s.stands(InstanceId(1), DOC, mark(1, 5, 2), now);
        assert_eq!(rows(&s), None);
        // A wheel the page refused leaves it where it is.
        s.turn((0.0, 0.0), 2.0, false);
        s.hand();
        assert_eq!(s.to(), Some(7));
        s.stands(InstanceId(1), DOC, mark(1, 5, 3), now);
        assert_eq!(s.to(), None);
    }

    #[test]
    fn a_key_moves_the_page_once_the_page_scrolled_and_before_it_paints() {
        let now = Instant::now();
        let mut s = seated(now);
        let to = |content, to| FrameMark {
            to,
            ..mark(content, 0, 0)
        };
        s.stands(InstanceId(1), DOC, to(1, 4), now);
        assert_eq!(rows(&s), Some(vec![200, 5, 6, 7]));
        s.turn((0.0, 0.0), 2.0, false);
        assert_eq!(s.to(), Some(6));
        // The page changes under the scroll, which goes on over what was read of it.
        s.stands(InstanceId(1), DOC, to(2, 4), now);
        assert_eq!(s.to(), Some(6));
        s.stands(InstanceId(1), DOC, mark(2, 6, 1), now);
        assert_eq!(s.to(), None);
        s.stands(InstanceId(1), DOC, to(2, 4), now);
        assert_eq!(s.to(), None, "over what was read of another content");
    }

    #[test]
    fn a_layer_is_cut_by_what_moves_apart_from_it() {
        let now = Instant::now();
        let mut s = Scrolled::default();
        let mut a = ahead(1, 0);
        // The bar, now the whole window's, inside a box that scrolls away from under it.
        if let AheadInk::Picture { height, rgba, .. } = &mut a.layers[1].ink {
            *height = 4;
            *rgba = [200, 0, 0, 255].repeat(4);
        }
        a.layers[1].apart = vec![moving(
            Mover::Scrolls,
            [0.0, f64::NEG_INFINITY, f64::INFINITY, 4.0],
        )];
        s.stands(InstanceId(1), DOC, mark(1, 0, 0), now);
        s.reads(Some(a), 8, now, Duration::ZERO);
        s.turn((0.0, 0.0), 3.0, false);
        assert_eq!(rows(&s), Some(vec![200, 4, 5, 6]));
    }

    #[test]
    fn a_page_moves_no_further_than_it_goes_or_is_held() {
        let now = Instant::now();
        let mut s = seated(now);
        s.turn((0.0, 0.0), -5.0, false);
        assert_eq!(s.to(), None);
        s.turn((0.0, 0.0), 500.0, false);
        assert_eq!(s.to(), Some(8), "past what was read");
        let mut end = Scrolled::default();
        end.stands(InstanceId(1), DOC, mark(1, 30, 0), now);
        end.reads(Some(ahead(1, 30)), 8, now, Duration::ZERO);
        end.turn((0.0, 0.0), 500.0, false);
        assert_eq!(rows(&end), Some(vec![200, 37, 38, 39]));
    }

    #[test]
    fn a_wheel_only_the_page_knows_the_effect_of_moves_nothing() {
        let now = Instant::now();
        let mut s = seated(now);
        s.turn((0.0, 2.5), 3.0, false);
        assert_eq!(s.to(), None, "over a scroll container");
        s.turn((0.0, 0.0), 1.0, false);
        s.turn((0.0, 1.5), 3.0, false);
        assert_eq!(s.to(), Some(1), "over it where the page moved it to");
        let mut s = seated(now);
        let blocked = FrameMark {
            blocked: true,
            ..mark(1, 0, 0)
        };
        s.stands(InstanceId(1), DOC, blocked, now);
        s.turn((0.0, 0.0), 3.0, false);
        assert_eq!(s.to(), None);
        let mut unread = Scrolled::default();
        unread.stands(InstanceId(1), DOC, mark(1, 0, 0), now);
        unread.turn((0.0, 0.0), 3.0, false);
        assert_eq!(unread.to(), None);
        // Until the page is read, which says so.
        assert_eq!(unread.due(InstanceId(1)), Some(now));
        unread.turn((0.0, 0.0), -2.0, true);
        unread.turn((0.0, 1.5), 3.0, false);
        unread.reads(Some(ahead(1, 0)), 8, now, Duration::ZERO);
        assert_eq!(
            unread.to(),
            Some(1),
            "the second is over the container by then"
        );
    }

    #[test]
    fn a_page_left_takes_its_wheels_with_it() {
        let now = Instant::now();
        let mut s = seated(now);
        s.turn((0.0, 0.0), 1.0, false);
        s.hand();
        s.turn((0.0, 0.0), 1.0, false);
        s.drop_waiting();
        assert_eq!(s.to(), Some(1));
        s.stands(InstanceId(2), DOC, mark(9, 0, 0), now);
        assert_eq!(s.to(), None);
        assert_eq!(s.due(InstanceId(1)), None);
        s.reads(Some(ahead(1, 0)), 8, now, Duration::ZERO);
        s.turn((0.0, 0.0), 1.0, false);
        assert_eq!(s.to(), None, "over the page left, which answered late");
    }

    #[test]
    fn a_page_is_read_once_it_stands_and_again_where_it_was_scrolled_to() {
        let now = Instant::now();
        let id = InstanceId(1);
        let mut s = Scrolled::default();
        assert_eq!(s.due(id), None);
        s.stands(id, DOC, mark(1, 0, 0), now);
        assert_eq!(s.due(id), Some(now), "nothing was read of it");
        let took = Duration::from_millis(50);
        s.reads(Some(ahead(1, 0)), 8, now, took);
        assert_eq!(s.due(id), None);
        s.stands(id, DOC, mark(1, 4, 0), now);
        assert_eq!(s.due(id), None, "half of what was read is still ahead");
        s.stands(id, DOC, mark(1, 5, 0), now);
        assert!(s.due(id).is_some_and(|t| t <= now));
        // Another content waits until it stands, and as long as the last read's share asks.
        s.stands(id, DOC, mark(2, 5, 0), now + took);
        assert_eq!(s.due(id), Some(now + took + took * SHARE));
        s.turn((0.0, 0.0), 1.0, false);
        assert_eq!(s.due(id), Some(now + took), "a wheel waits on it");
        s.stands(id, DOC, mark(2, 5, 1), now + took);
        s.reads(None, 8, now, Duration::ZERO);
        assert_eq!(s.due(id), None, "it cannot be scrolled so");
        s.stands(id, DOC, mark(3, 5, 0), now);
        assert!(s.due(id).is_some());
    }

    #[test]
    fn a_child_is_found_where_it_was_scrolled_to_under_what_inks_over_it() {
        let now = Instant::now();
        let mut s = Scrolled::default();
        let mut a = ahead(1, 0);
        let surface = PaintLayer::Surface {
            document: "c".to_owned(),
            origin: (0, 2),
            clip: [0.0, 2.0, 1.0, 4.0],
            radii: [0.0; 8],
        };
        a.layers.insert(
            1,
            AheadLayer {
                mover: Mover::Scrolls,
                ink: AheadInk::Surface(surface),
                apart: Vec::new(),
            },
        );
        s.stands(InstanceId(1), DOC, mark(1, 0, 0), now);
        s.reads(Some(a), 8, now, Duration::ZERO);
        s.turn((0.0, 0.0), 2.0, false);
        let child = Frame::new(1, 2, [0, 90, 0, 255].repeat(2)).expect("a frame");
        let p = s
            .picture(&page(), |d| (d == "c").then(|| child.clone()))
            .expect("scrolled");
        assert_eq!(p.rgba[..8], [200, 0, 0, 255, 0, 90, 0, 255]);
        let [
            PaintLayer::Surface { origin, clip, .. },
            PaintLayer::Picture(bar),
        ] = &p.layers[..]
        else {
            panic!("the child and the bar over it: {:?}", p.layers);
        };
        assert_eq!((*origin, *clip), ((0, 0), [0.0, 0.0, 1.0, 2.0]));
        assert_eq!((bar[3], bar[7]), (255, 0));
    }
}
