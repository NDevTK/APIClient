//! The page past the window's edges as an engine instance paints it (main.c's `qjs_paint_ahead`), which the zone scrolls
//! before the page is painted again, as Chromium's compositor scrolls the tiles beyond a layer's visible rectangle. The
//! bytes are an instance's, so whatever they state is checked here.

use crate::protocol::{Malformed, PaintLayer};

/// `qjs_paint_serial`'s answer: which frame a paint would read, and what a scroll of it ahead of the page goes by.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct FrameMark {
    /// The frame's number among those the instance painted, 0 where the world holds none.
    pub serial: u64,
    /// Whether the document is completely loaded.
    pub loaded: bool,
    /// The same number for two frames only where they differ by the window's scroll alone.
    pub content: u64,
    /// How far down the window is scrolled in it, in device pixels.
    pub at: i32,
    /// Where the person's own act took it since, which no frame shows yet; `at` where none did.
    pub to: i32,
    /// How many of the person's wheels that is after.
    pub wheels: u32,
    /// Whether the page may refuse a wheel.
    pub blocked: bool,
}

impl FrameMark {
    /// The mark `line` states, and the JSON string after it, the document's title.
    pub fn parse(line: &[u8]) -> Option<(FrameMark, &str)> {
        let flag = |w: Option<&str>| match w? {
            "0" => Some(false),
            "1" => Some(true),
            _ => None,
        };
        let mut w = std::str::from_utf8(line).ok()?.splitn(8, ' ');
        let mark = FrameMark {
            serial: w.next()?.parse().ok()?,
            loaded: flag(w.next())?,
            content: w.next()?.parse().ok()?,
            at: w.next()?.parse().ok()?,
            to: w.next()?.parse().ok()?,
            wheels: w.next()?.parse().ok()?,
            blocked: flag(w.next())?,
        };
        Some((mark, w.next()?))
    }
}

/// How a layer moves as the window scrolls (core/paint/display_list_places.h's DisplayMover).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Mover {
    Still,
    Scrolls,
    /// A sticky box's rule, in device pixels (core/layout/sticky_position.h's StickyAxis).
    Sticks {
        start: f64,
        end: f64,
        back: f64,
        on: f64,
    },
    /// The thumb of the window's scroll bar (core/paint/scrollbar_theme.h's ScrollbarThumb).
    Thumb {
        start: f64,
        range: f64,
        travel: f64,
    },
}

impl Mover {
    fn parse(word: &str) -> Option<Mover> {
        match word {
            "still" => return Some(Mover::Still),
            "scroll" => return Some(Mover::Scrolls),
            _ => {}
        }
        let (kind, rule) = word.split_once(':')?;
        let mut v = rule.split(':');
        let mut next = || v.next()?.parse::<f64>().ok();
        if kind == "thumb" {
            let (start, range, travel) = (next()?, next()?, next()?);
            let sane = start.is_finite() && range.is_finite() && range > 0.0 && travel.is_finite();
            return (sane && v.next().is_none()).then_some(Mover::Thumb {
                start,
                range,
                travel,
            });
        }
        if kind != "stick" {
            return None;
        }
        let (start, end, back, on) = (next()?, next()?, next()?, next()?);
        // Only an inset the box does not have is infinitely far, each on its own side.
        let sane =
            start < f64::INFINITY && end > f64::NEG_INFINITY && back.is_finite() && on.is_finite();
        (sane && v.next().is_none()).then_some(Mover::Sticks {
            start,
            end,
            back,
            on,
        })
    }

    /// How far the box is pushed where the window is scrolled down by `scroll` (sticky_axis_shift).
    fn pushed(&self, scroll: f64) -> f64 {
        let Mover::Sticks {
            start,
            end,
            back,
            on,
        } = *self
        else {
            return 0.0;
        };
        let shift = (end + scroll).min(0.0).max(-back);
        shift + (start + scroll - shift).max(0.0).min((on - shift).max(0.0))
    }

    /// How far a thumb is along its track where the window is scrolled down by `scroll` (scrollbar_thumb_offset).
    fn along(&self, scroll: i32) -> i32 {
        let Mover::Thumb {
            start,
            range,
            travel,
        } = *self
        else {
            return 0;
        };
        let at = ((f64::from(scroll) - start).clamp(0.0, range) * travel / range) as f32;
        if at > 0.0 && at < 1.0 { 1 } else { at as i32 }
    }

    /// How far down a layer drawn where the window was scrolled by `at` stands where it is scrolled by `to`.
    pub fn moved(&self, at: i32, to: i32) -> i32 {
        match self {
            Mover::Still => 0,
            Mover::Scrolls => at - to,
            Mover::Thumb { .. } => self.along(to).saturating_sub(self.along(at)),
            Mover::Sticks { .. } => (f64::from(at) - f64::from(to) + self.pushed(f64::from(to))
                - self.pushed(f64::from(at)))
            .round() as i32,
        }
    }
}

/// A rectangle that moves: device x0, y0, x1, y1 where the window was scrolled to as it was drawn, infinite where it ends
/// nowhere.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Moving {
    pub mover: Mover,
    pub rect: [f64; 4],
}

/// One layer of the page, in paint order.
#[derive(Clone, Debug, PartialEq)]
pub struct AheadLayer {
    pub mover: Mover,
    pub ink: AheadInk,
    /// The clips over it that move apart from it.
    pub apart: Vec<Moving>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum AheadInk {
    /// Its corner `x`, `y` in the window, its size and its pixels.
    Picture {
        x: i32,
        y: i32,
        width: u32,
        height: u32,
        rgba: Vec<u8>,
    },
    /// A child document another instance paints: always a PaintLayer::Surface.
    Surface(PaintLayer),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Ahead {
    /// The frame's content, where the window was scrolled to in it, and how far the person's input scrolls it.
    pub content: u64,
    pub at: i32,
    pub end: i32,
    /// Where a wheel may scroll something other than the window.
    pub held: Vec<Moving>,
    pub layers: Vec<AheadLayer>,
}

fn malformed(why: String) -> Malformed {
    Malformed(format!("a page past the window's edges: {why}"))
}

impl Ahead {
    /// The page `bytes` states, or why it cannot be scrolled so.
    pub fn parse(bytes: &[u8]) -> Result<Result<Ahead, String>, Malformed> {
        let head = bytes
            .windows(2)
            .position(|w| w == b"\n\n")
            .ok_or_else(|| malformed("no end of its lines".to_owned()))?;
        let text = std::str::from_utf8(&bytes[..head])
            .map_err(|e| malformed(format!("lines that are not text: {e}")))?;
        let mut pixels = &bytes[head + 2..];
        let mut lines = text.split('\n');
        let first = lines.next().expect("a split yields one line");
        if let Some(why) = first.strip_prefix("not ") {
            return Ok(Err(why.to_owned()));
        }
        let mut ahead =
            Self::opens(first).ok_or_else(|| malformed(format!("the first line {first:?}")))?;
        for line in lines {
            ahead
                .line(line, &mut pixels)
                .ok_or_else(|| malformed(format!("the line {line:?}")))?;
        }
        if !pixels.is_empty() {
            return Err(malformed(format!("{} bytes no picture has", pixels.len())));
        }
        Ok(Ok(ahead))
    }

    fn opens(line: &str) -> Option<Ahead> {
        let mut w = line.strip_prefix("ahead ")?.split(' ');
        let ahead = Ahead {
            content: w.next()?.parse().ok()?,
            at: w.next()?.parse().ok()?,
            end: w.next()?.parse().ok()?,
            held: Vec::new(),
            layers: Vec::new(),
        };
        (w.next().is_none() && 0 <= ahead.at && ahead.at <= ahead.end).then_some(ahead)
    }

    fn line(&mut self, line: &str, pixels: &mut &[u8]) -> Option<()> {
        let mut w = line.split(' ');
        let kind = w.next()?;
        let mover = Mover::parse(w.next()?)?;
        match kind {
            "held" | "clip" => {
                let mut rect = [0.0; 4];
                for x in &mut rect {
                    *x = w.next()?.parse::<f64>().ok().filter(|v| !v.is_nan())?;
                }
                let into = match kind {
                    "held" => &mut self.held,
                    _ => &mut self.layers.last_mut()?.apart,
                };
                into.push(Moving { mover, rect });
            }
            "picture" => {
                let (x, y) = (w.next()?.parse().ok()?, w.next()?.parse().ok()?);
                let (width, height): (u32, u32) =
                    (w.next()?.parse().ok()?, w.next()?.parse().ok()?);
                let n = u64::from(width)
                    .checked_mul(u64::from(height))
                    .and_then(|a| a.checked_mul(4))
                    .and_then(|n| usize::try_from(n).ok())?;
                let (own, rest) = pixels.split_at_checked(n)?;
                *pixels = rest;
                let ink = AheadInk::Picture {
                    x,
                    y,
                    width,
                    height,
                    rgba: own.to_vec(),
                };
                self.layers.push(AheadLayer {
                    mover,
                    ink,
                    apart: Vec::new(),
                });
            }
            "surface" => {
                let document = w.next().filter(|d| !d.is_empty())?.to_owned();
                let origin = (w.next()?.parse().ok()?, w.next()?.parse().ok()?);
                let mut v = [0.0; 12];
                for x in &mut v {
                    *x = w.next()?.parse::<f64>().ok().filter(|v| v.is_finite())?;
                }
                let clip = [v[0], v[1], v[2], v[3]];
                let radii = [v[4], v[5], v[6], v[7], v[8], v[9], v[10], v[11]];
                if clip[2] < clip[0] || clip[3] < clip[1] || radii.iter().any(|r| *r < 0.0) {
                    return None;
                }
                let ink = AheadInk::Surface(PaintLayer::Surface {
                    document,
                    origin,
                    clip,
                    radii,
                });
                self.layers.push(AheadLayer {
                    mover,
                    ink,
                    apart: Vec::new(),
                });
            }
            _ => return None,
        }
        w.next().is_none().then_some(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_page_past_the_window_reads_back_and_whatever_it_misstates_is_refused() {
        let text = "ahead 7 100 900\nheld scroll 0 10 20 30\npicture still 0 0 1 1\n\
                    picture stick:-50:inf:0:300 2 -3 1 2\nclip scroll 0 -inf 5 9\n\
                    surface scroll d 4 5 4 5 8 9 0 0 0 0 0 0 0 0\n\n";
        let mut bytes = text.as_bytes().to_vec();
        bytes.extend([9u8; 12]);
        let a = Ahead::parse(&bytes).expect("well formed").expect("a page");
        assert_eq!((a.content, a.at, a.end), (7, 100, 900));
        let moving = |rect| Moving {
            mover: Mover::Scrolls,
            rect,
        };
        assert_eq!(a.held, vec![moving([0.0, 10.0, 20.0, 30.0])]);
        assert_eq!(
            a.layers[1].apart,
            vec![moving([0.0, f64::NEG_INFINITY, 5.0, 9.0])]
        );
        assert_eq!(a.layers.len(), 3);
        assert_eq!(
            Ahead::parse(b"not a page\n\n"),
            Ok(Err("a page".to_owned()))
        );
        assert!(Ahead::parse(b"").is_err());
        let whole = String::from_utf8(bytes.clone()).expect("text");
        for (from, to) in [
            ("ahead 7 100 900", "ahead 7 901 900"),
            ("ahead 7 100 900", "ahead 7 -1 900"),
            ("still", "slides"),
            ("inf", "NaN"),
            ("0 0 1 1\n", "0 0 4294967295 4294967295\n"),
            ("4 5 8 9", "4 5 3 9"),
            ("held scroll", "group scroll"),
            ("held scroll", "clip scroll"),
        ] {
            let bad = whole.replacen(from, to, 1);
            assert!(Ahead::parse(bad.as_bytes()).is_err(), "{to:?} was taken");
        }
        bytes.push(9);
        assert!(
            Ahead::parse(&bytes).is_err(),
            "a byte of no picture was taken"
        );
    }

    #[test]
    fn a_layer_moves_as_its_box_does() {
        assert_eq!(Mover::Still.moved(100, 400), 0);
        assert_eq!(Mover::Scrolls.moved(100, 400), -300);
        // `top: 0` on a box 250 pixels down its page, in a containing block that lets it go 500 on.
        let header = Mover::Sticks {
            start: -250.0,
            end: f64::INFINITY,
            back: 0.0,
            on: 500.0,
        };
        assert_eq!(header.moved(0, 100), -100);
        assert_eq!(header.moved(0, 400), -250);
        assert_eq!(header.moved(400, 0), 250);
        assert_eq!(header.moved(300, 600), 0);
        assert_eq!(header.moved(300, 1000), -250);
        let thumb = Mover::parse("thumb:0:900:300").expect("a thumb");
        assert_eq!(thumb.moved(0, 1), 1);
        assert_eq!(thumb.moved(0, 450), 150);
        assert_eq!(thumb.moved(450, 2000), 150);
        for bad in [
            "thumb:0:0:300",
            "thumb:0:900",
            "thumb:0:900:inf",
            "thumb:0:900:3:4",
        ] {
            assert_eq!(Mover::parse(bad), None, "{bad}");
        }
    }

    #[test]
    fn a_frame_mark_is_its_fields() {
        let (mark, title) =
            FrameMark::parse(br#"5 1 99 -0 40 3 0 "a \"b\" \u0000""#).expect("a mark");
        assert_eq!(
            (mark.serial, mark.loaded, mark.content, mark.to, mark.wheels),
            (5, true, 99, 40, 3)
        );
        assert_eq!(title, r#""a \"b\" \u0000""#);
        for bad in [
            "",
            "5 1",
            "5 1 99 0 0 3 0",
            "5 2 99 0 0 3 0 \"\"",
            "x 1 99 0 0 3 0 \"\"",
        ] {
            assert_eq!(FrameMark::parse(bad.as_bytes()), None, "{bad:?}");
        }
    }
}
