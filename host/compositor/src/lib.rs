//! The zone's compositor: the window's pixels are composed from frames sandboxed processes painted (the page
//! from the observed world's engine instance, the chrome from the chrome process). A frame is a checked
//! run of non-premultiplied RGBA8, row-major (core/graphics/raster_surface.h's layout), so the zone never
//! decodes an image format; it only places frames in rectangles and blends them source-over. The target is
//! the presentation surface's `0x00RRGGBB` words.

/// A rectangle in window pixels.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rect {
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
}

impl Rect {
    /// Whether the window pixel (x, y) lies inside.
    pub fn contains(&self, x: f64, y: f64) -> bool {
        x >= f64::from(self.x)
            && y >= f64::from(self.y)
            && x < f64::from(self.x) + f64::from(self.width)
            && y < f64::from(self.y) + f64::from(self.height)
    }
}

/// Why a run of bytes is not a frame.
#[derive(Debug, PartialEq, Eq)]
pub struct NotAFrame(pub String);

/// A checked frame: `rgba` holds exactly `4 * width * height` bytes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Frame {
    width: u32,
    height: u32,
    rgba: Vec<u8>,
}

impl Frame {
    /// The frame `rgba` is, refused unless its length is its shape's.
    pub fn new(width: u32, height: u32, rgba: Vec<u8>) -> Result<Frame, NotAFrame> {
        let want = u64::from(width)
            .checked_mul(u64::from(height))
            .and_then(|a| a.checked_mul(4));
        if want != Some(rgba.len() as u64) {
            return Err(NotAFrame(format!(
                "{} bytes for a {width}x{height} frame",
                rgba.len()
            )));
        }
        Ok(Frame {
            width,
            height,
            rgba,
        })
    }

    /// The run, row-major non-premultiplied RGBA.
    pub fn into_rgba(self) -> Vec<u8> {
        self.rgba
    }

    pub fn width(&self) -> u32 {
        self.width
    }

    pub fn height(&self) -> u32 {
        self.height
    }

    /// The pixel at (x, y) as R, G, B, A.
    fn at(&self, x: u32, y: u32) -> [u8; 4] {
        let i = 4 * (y as usize * self.width as usize + x as usize);
        [
            self.rgba[i],
            self.rgba[i + 1],
            self.rgba[i + 2],
            self.rgba[i + 3],
        ]
    }
}

/// One frame placed at `at`: its pixel `from` lands on `at`'s corner, and nothing of it outside `at` shows. `ground` is
/// laid over all of `at` first, a word of the target's, so it shows where the frame does not reach or is not opaque.
pub struct Layer<'a> {
    pub frame: &'a Frame,
    pub from: (u32, u32),
    pub at: Rect,
    pub ground: Option<u32>,
}

impl<'a> Layer<'a> {
    /// The frame's own corner on `at`'s.
    pub fn whole(frame: &'a Frame, at: Rect) -> Layer<'a> {
        Layer {
            frame,
            from: (0, 0),
            at,
            ground: None,
        }
    }
}

/// The window's split into the chrome's band across its top and the page's area below it.
pub fn split(width: u32, height: u32, chrome_height: u32) -> (Rect, Rect) {
    let band = chrome_height.min(height);
    (
        Rect {
            x: 0,
            y: 0,
            width,
            height: band,
        },
        Rect {
            x: 0,
            y: band,
            width,
            height: height - band,
        },
    )
}

/// `target` (`width` by `height` words) filled with `background` and then each layer in order, source-over.
pub fn compose(target: &mut [u32], width: u32, height: u32, background: u32, layers: &[Layer<'_>]) {
    assert!(
        target.len() as u64 == u64::from(width) * u64::from(height),
        "a {width}x{height} target of {} words",
        target.len()
    );
    target.fill(background);
    for l in layers {
        if let Some(ground) = l.ground {
            let columns =
                l.at.x.min(width) as usize..l.at.x.saturating_add(l.at.width).min(width) as usize;
            for row in target
                .chunks_exact_mut((width as usize).max(1))
                .take(l.at.y.saturating_add(l.at.height) as usize)
                .skip(l.at.y as usize)
            {
                row[columns.clone()].fill(ground);
            }
        }
        let x_end =
            l.at.x
                .saturating_add(l.at.width.min(l.frame.width.saturating_sub(l.from.0)))
                .min(width);
        let y_end =
            l.at.y
                .saturating_add(l.at.height.min(l.frame.height.saturating_sub(l.from.1)))
                .min(height);
        for y in l.at.y..y_end {
            let row = y as usize * width as usize;
            for x in l.at.x..x_end {
                let px = l.frame.at(x - l.at.x + l.from.0, y - l.at.y + l.from.1);
                let t = &mut target[row + x as usize];
                *t = over(px, *t);
            }
        }
    }
}

/// One layer of a picture as the zone composes it: a picture's own ink, a child's picture placed and clipped, or
/// an opacity group's bounds (the engine's protocol::PaintLayer, its child already composed).
pub enum Ink<'a> {
    Picture(&'a [u8]),
    /// `child` is None where the child has no picture yet, which composes nothing.
    Surface {
        child: Option<&'a Frame>,
        origin: (i32, i32),
        clip: [f64; 4],
        radii: [f64; 8],
    },
    GroupBegin(f64),
    GroupEnd,
}

/// Whether (x, y) lies inside the rectangle `c` (x0, y0, x1, y1) rounded by `r` (top-left first, each
/// horizontal then vertical).
fn in_rrect(x: f64, y: f64, c: &[f64; 4], r: &[f64; 8]) -> bool {
    if x < c[0] || x >= c[2] || y < c[1] || y >= c[3] {
        return false;
    }
    let corners = [
        (
            c[0] + r[0],
            c[1] + r[1],
            r[0],
            r[1],
            x < c[0] + r[0] && y < c[1] + r[1],
        ),
        (
            c[2] - r[2],
            c[1] + r[3],
            r[2],
            r[3],
            x > c[2] - r[2] && y < c[1] + r[3],
        ),
        (
            c[2] - r[4],
            c[3] - r[5],
            r[4],
            r[5],
            x > c[2] - r[4] && y > c[3] - r[5],
        ),
        (
            c[0] + r[6],
            c[3] - r[7],
            r[6],
            r[7],
            x < c[0] + r[6] && y > c[3] - r[7],
        ),
    ];
    corners.iter().all(|&(cx, cy, rx, ry, inside_box)| {
        !inside_box
            || rx <= 0.0
            || ry <= 0.0
            || ((x - cx) / rx).powi(2) + ((y - cy) / ry).powi(2) <= 1.0
    })
}

/// The fraction of device pixel (px, py) the rounded rectangle covers: whole inside its straight part, else
/// sampled on a 4x4 grid.
fn coverage(px: i64, py: i64, c: &[f64; 4], r: &[f64; 8]) -> f64 {
    let (x, y) = (px as f64, py as f64);
    let rx = r[0].max(r[2]).max(r[4]).max(r[6]);
    let ry = r[1].max(r[3]).max(r[5]).max(r[7]);
    if x >= c[0] && x + 1.0 <= c[2] && y >= c[1] && y + 1.0 <= c[3] {
        let straight =
            x >= c[0] + rx && x + 1.0 <= c[2] - rx || y >= c[1] + ry && y + 1.0 <= c[3] - ry;
        if straight {
            return 1.0;
        }
    }
    let mut n = 0;
    for j in 0..4 {
        for i in 0..4 {
            if in_rrect(
                x + (f64::from(i) + 0.5) / 4.0,
                y + (f64::from(j) + 0.5) / 4.0,
                c,
                r,
            ) {
                n += 1;
            }
        }
    }
    f64::from(n) / 16.0
}

/// Straight-alpha source-over of `s` (its alpha scaled by `k`) onto `d`, both in [0, 1].
fn blend(d: &mut [f64; 4], s: [f64; 4], k: f64) {
    let a = s[3] * k;
    if a <= 0.0 {
        return;
    }
    let keep = d[3] * (1.0 - a);
    let out = a + keep;
    for i in 0..3 {
        d[i] = (s[i] * a + d[i] * keep) / out;
    }
    d[3] = out;
}

fn sample(frame: &Frame, x: u32, y: u32) -> [f64; 4] {
    frame.at(x, y).map(|v| f64::from(v) / 255.0)
}

/// The picture `width` x `height` that `layers` compose to, as Chromium's SurfaceAggregator draws an embedder's
/// quads: pictures source-over in order, a group composed apart and blended at its opacity, a child's picture
/// with its pixel (0, 0) on its origin, clipped to its rounded rectangle. Each pixel is blended in floating point
/// and rounded once. A layer outside this shape (an unbalanced group, a picture of another size) is the caller's
/// to have refused (protocol::Picture::check), asserted.
pub fn flatten(width: u32, height: u32, layers: &[Ink<'_>]) -> Frame {
    let (w, h) = (width as usize, height as usize);
    let mut stack: Vec<(Vec<[f64; 4]>, f64)> = vec![(vec![[0.0; 4]; w * h], 1.0)];
    for l in layers {
        let top = &mut stack.last_mut().expect("the base image is never popped").0;
        match l {
            Ink::Picture(px) => {
                assert_eq!(px.len(), w * h * 4, "a picture layer of the wrong size");
                for (d, s) in top.iter_mut().zip(px.chunks_exact(4)) {
                    blend(
                        d,
                        [s[0], s[1], s[2], s[3]].map(|v| f64::from(v) / 255.0),
                        1.0,
                    );
                }
            }
            Ink::Surface {
                child,
                origin,
                clip,
                radii,
            } => {
                let Some(child) = child else { continue };
                let x0 = clip[0].floor().max(0.0) as i64;
                let y0 = clip[1].floor().max(0.0) as i64;
                let x1 = (clip[2].ceil() as i64).min(width as i64);
                let y1 = (clip[3].ceil() as i64).min(height as i64);
                for py in y0..y1 {
                    for px in x0..x1 {
                        let (cx, cy) = (px - i64::from(origin.0), py - i64::from(origin.1));
                        if cx < 0
                            || cy < 0
                            || cx >= i64::from(child.width)
                            || cy >= i64::from(child.height)
                        {
                            continue;
                        }
                        let k = coverage(px, py, clip, radii);
                        if k > 0.0 {
                            let s = sample(child, cx as u32, cy as u32);
                            blend(&mut top[py as usize * w + px as usize], s, k);
                        }
                    }
                }
            }
            // The opacity as an 8-bit alpha, truncated: Chrome 155 blends a cross-process frame's 0.5 group at
            // 127/255 (paint7-pages/frames-cross.html: #8080ff over white, #80d580 for #00aa00).
            Ink::GroupBegin(o) => stack.push((vec![[0.0; 4]; w * h], (*o * 255.0).floor() / 255.0)),
            Ink::GroupEnd => {
                assert!(stack.len() > 1, "a layer group closed that none opened");
                let (group, o) = stack.pop().expect("checked above");
                let below = &mut stack.last_mut().expect("checked above").0;
                for (d, s) in below.iter_mut().zip(group) {
                    blend(d, s, o);
                }
            }
        }
    }
    assert_eq!(stack.len(), 1, "a layer group left open");
    let quantize = |v: f64| (v * 255.0 + 0.5).floor().clamp(0.0, 255.0) as u8;
    let rgba = stack[0].0.iter().flat_map(|p| p.map(quantize)).collect();
    Frame::new(width, height, rgba).expect("the composed run is the frame's shape by construction")
}

/// The index of the layer of `layers` (a `width` x `height` picture's, in paint order) that takes input at
/// device point (x, y), as Chromium's viz HitTestQuery reads an embedder's regions: walked from the top, a
/// picture with ink at the point keeps it for the embedder, and the first child surface whose rounded rectangle
/// holds it takes it. None: the embedder's own.
/// Named residual. Not covered: hit-test regions apart from ink. A box over the frame that paints nothing at the
/// point (a transparent box) takes it in Blink and the frame takes it here, and a frame under `pointer-events:
/// none` leaves it to its embedder in Blink. Next diff builds: hit-test rectangles carried beside each layer's ink
/// (Blink's paint chunk hit-test data), a surface any of them overlaps asking the embedder's own hit test
/// (Chromium's kHitTestAsk). Absence shows as: a click on a transparent overlay of a frame reaching the frame.
pub fn surface_at(width: u32, height: u32, layers: &[Ink<'_>], x: f64, y: f64) -> Option<usize> {
    if !(x >= 0.0 && y >= 0.0 && x < f64::from(width) && y < f64::from(height)) {
        return None;
    }
    let at = (y as usize * width as usize + x as usize) * 4;
    for (k, l) in layers.iter().enumerate().rev() {
        match l {
            Ink::Picture(px) if px[at + 3] > 0 => return None,
            Ink::Surface { clip, radii, .. } if in_rrect(x, y, clip, radii) => return Some(k),
            _ => {}
        }
    }
    None
}

/// One layer of a page as `slide` lays it, in paint order: its place in the window it is shown in, and the window's pixels it
/// stays within, x0, y0, x1, y1.
pub struct Piece<'a> {
    pub ink: PieceInk<'a>,
    pub within: [i64; 4],
}

pub enum PieceInk<'a> {
    /// `width` x `height` pixels, the first on (`x`, `y`).
    Picture {
        rgba: &'a [u8],
        x: i32,
        y: i32,
        width: u32,
        height: u32,
    },
    /// Ink::Surface.
    Surface {
        child: Option<&'a Frame>,
        origin: (i32, i32),
        clip: [f64; 4],
        radii: [f64; 8],
    },
}

impl Piece<'_> {
    /// A picture's pixels alone in the `width` x `height` window, clear around them; a surface has none of its own.
    pub fn pixels(&self, width: u32, height: u32) -> Vec<u8> {
        let mut out = vec![0; width as usize * height as usize * 4];
        if let PieceInk::Picture { rgba, .. } = self.ink {
            self.rows(width, height, |to, from, n| {
                out[to..to + n].copy_from_slice(&rgba[from..from + n]);
            });
        }
        out
    }

    /// Each run of a picture's bytes inside the window: where it lands there, where it is in the picture, and its length.
    fn rows(&self, width: u32, height: u32, mut run: impl FnMut(usize, usize, usize)) {
        let PieceInk::Picture {
            rgba,
            x,
            y,
            width: own,
            height: tall,
        } = self.ink
        else {
            return;
        };
        assert_eq!(
            rgba.len(),
            own as usize * tall as usize * 4,
            "a piece of the wrong size"
        );
        let (x, y, own, w) = (i64::from(x), i64::from(y), i64::from(own), i64::from(width));
        let [cx0, cy0, cx1, cy1] = self.within;
        let (x0, x1) = (x.max(0).max(cx0), (x + own).min(w).min(cx1));
        if x0 >= x1 {
            return;
        }
        for row in y.max(0).max(cy0)..(y + i64::from(tall)).min(i64::from(height)).min(cy1) {
            let from = ((row - y) * own + x0 - x) as usize * 4;
            run((row * w + x0) as usize * 4, from, (x1 - x0) as usize * 4);
        }
    }
}

/// The `width` x `height` window over `ground` with `pieces` laid in it, source-over, each pixel in integers: `flatten`
/// for a page whose layers stand apart, quick enough for a frame of the display.
pub fn slide(width: u32, height: u32, ground: [u8; 3], pieces: &[Piece<'_>]) -> Frame {
    let (w, h) = (i64::from(width), i64::from(height));
    let mut out = [ground[0], ground[1], ground[2], 255].repeat(width as usize * height as usize);
    let lay = |d: &mut [u8], s: &[u8], k: f64| {
        let a = (f64::from(s[3]) * k).round() as u8;
        if a == 255 {
            d[..3].copy_from_slice(&s[..3]);
        } else if a > 0 {
            for i in 0..3 {
                d[i] = mix(s[i], d[i], a);
            }
        }
    };
    for p in pieces {
        let [cx0, cy0, cx1, cy1] = p.within;
        match p.ink {
            PieceInk::Picture { rgba, .. } => p.rows(width, height, |to, from, n| {
                let (d, s) = (&mut out[to..to + n], &rgba[from..from + n]);
                for (d, s) in d.chunks_exact_mut(4).zip(s.chunks_exact(4)) {
                    lay(d, s, 1.0);
                }
            }),
            PieceInk::Surface {
                child,
                origin,
                clip,
                radii,
            } => {
                let Some(child) = child else { continue };
                let (ox, oy) = (i64::from(origin.0), i64::from(origin.1));
                let (x0, y0) = (
                    (clip[0].floor() as i64).max(ox).max(0).max(cx0),
                    (clip[1].floor() as i64).max(oy).max(0).max(cy0),
                );
                let x1 = (clip[2].ceil() as i64)
                    .min(ox + i64::from(child.width))
                    .min(w)
                    .min(cx1);
                let y1 = (clip[3].ceil() as i64)
                    .min(oy + i64::from(child.height))
                    .min(h)
                    .min(cy1);
                for py in y0..y1 {
                    for px in x0..x1 {
                        let k = coverage(px, py, &clip, &radii);
                        if k > 0.0 {
                            let to = (py * w + px) as usize * 4;
                            let s = child.at((px - ox) as u32, (py - oy) as u32);
                            lay(&mut out[to..to + 4], &s, k);
                        }
                    }
                }
            }
        }
    }
    Frame {
        width,
        height,
        rgba: out,
    }
}

/// The channel `s` at alpha `a` over the opaque `d`.
fn mix(s: u8, d: u8, a: u8) -> u8 {
    let (s, d, a) = (u32::from(s), u32::from(d), u32::from(a));
    ((s * a + d * (255 - a) + 127) / 255) as u8
}

/// Non-premultiplied `src` over the opaque `dst` word.
fn over([r, g, b, a]: [u8; 4], dst: u32) -> u32 {
    let [_, dr, dg, db] = dst.to_be_bytes();
    u32::from_be_bytes([0, mix(r, dr, a), mix(g, dg, a), mix(b, db, a)])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn solid(width: u32, height: u32, px: [u8; 4]) -> Frame {
        Frame::new(width, height, px.repeat((width * height) as usize)).expect("a frame")
    }

    #[test]
    fn layers_flatten_with_groups_and_clipped_surfaces() {
        let white = [255u8, 255, 255, 255].repeat(20 * 20);
        let mut top = vec![0u8; 20 * 20 * 4];
        top[(15 * 20 + 15) * 4..(15 * 20 + 15) * 4 + 4].copy_from_slice(&[255, 0, 0, 255]);
        let green = solid(8, 8, [0, 170, 0, 255]);
        let f = flatten(
            20,
            20,
            &[
                Ink::Picture(&white),
                Ink::GroupBegin(0.5),
                Ink::Surface {
                    child: Some(&green),
                    origin: (10, 10),
                    clip: [10.0, 10.0, 18.0, 18.0],
                    radii: [4.0; 8],
                },
                Ink::GroupEnd,
                Ink::Surface {
                    child: None,
                    origin: (0, 0),
                    clip: [0.0, 0.0, 20.0, 20.0],
                    radii: [0.0; 8],
                },
                Ink::Picture(&top),
            ],
        );
        // A 0.5 group over white, as Chrome 155 composes a cross-process frame's.
        assert_eq!(f.at(13, 13), [128, 213, 128, 255]);
        // The rounded corner leaves the backdrop, outside the box nothing is drawn, and the last picture wins.
        assert_eq!(f.at(10, 10), [255, 255, 255, 255]);
        assert_eq!(f.at(5, 5), [255, 255, 255, 255]);
        assert_eq!(f.at(15, 15), [255, 0, 0, 255]);
    }

    #[test]
    fn a_page_slides_under_what_stands_still() {
        let ground = [9, 9, 9];
        // A page of three rows, the window's two and one past it, under a half-black bar in its first row.
        let page: Vec<u8> = [[10u8, 0, 0, 255], [20, 0, 0, 255], [30, 0, 0, 255]].concat();
        let bar = [0u8, 0, 0, 128];
        let shown = |y: i32| {
            let picture = |rgba, y, height| Piece {
                ink: PieceInk::Picture {
                    rgba,
                    x: 0,
                    y,
                    width: 1,
                    height,
                },
                within: [i64::MIN, i64::MIN, i64::MAX, i64::MAX],
            };
            let f = slide(1, 2, ground, &[picture(&page, y, 3), picture(&bar, 0, 1)]);
            [f.at(0, 0)[0], f.at(0, 1)[0]]
        };
        assert_eq!(shown(0), [5, 20]);
        assert_eq!(shown(-1), [10, 30]);
        assert_eq!(shown(-2), [15, 9]);
        assert_eq!(shown(-9), [4, 9]);
        let child = solid(4, 4, [0, 200, 0, 255]);
        let f = slide(
            4,
            4,
            ground,
            &[Piece {
                ink: PieceInk::Surface {
                    child: Some(&child),
                    origin: (1, -2),
                    clip: [1.0, 0.0, 3.0, 2.0],
                    radii: [0.0; 8],
                },
                within: [0, 1, 4, 4],
            }],
        );
        assert_eq!(f.at(1, 0), [9, 9, 9, 255]);
        assert_eq!(f.at(1, 1), [0, 200, 0, 255]);
        assert_eq!(f.at(3, 1), [9, 9, 9, 255]);
        assert_eq!(f.at(1, 2), [9, 9, 9, 255]);
    }

    #[test]
    fn input_reaches_the_topmost_surface_under_the_point_unless_ink_covers_it() {
        let blank = [0u8; 10 * 10 * 4];
        let mut over = [0u8; 10 * 10 * 4];
        over[(8 * 10 + 8) * 4 + 3] = 255;
        let surface = |x0: f64| Ink::Surface {
            child: None,
            origin: (x0 as i32, 0),
            clip: [x0, 0.0, x0 + 6.0, 6.0],
            radii: [2.0; 8],
        };
        let layers = [
            Ink::Picture(&blank),
            surface(0.0),
            Ink::GroupBegin(0.5),
            surface(4.0),
            Ink::GroupEnd,
            Ink::Picture(&over),
        ];
        // The later surface wins where both hold the point; a rounded corner, ink above, a point under no
        // surface or past the picture's edge is the embedder's.
        assert_eq!(surface_at(10, 10, &layers, 5.5, 3.0), Some(3));
        assert_eq!(surface_at(10, 10, &layers, 1.5, 3.0), Some(1));
        assert_eq!(surface_at(10, 10, &layers, 0.2, 0.2), None);
        assert_eq!(surface_at(10, 10, &layers, 8.5, 8.5), None);
        assert_eq!(surface_at(10, 10, &layers, 5.0, 7.0), None);
        assert_eq!(surface_at(10, 10, &layers, -1.0, 2.0), None);
    }

    #[test]
    fn a_run_of_the_wrong_length_is_no_frame() {
        assert!(Frame::new(2, 2, vec![0; 15]).is_err());
        assert!(Frame::new(2, 2, vec![0; 17]).is_err());
        assert!(Frame::new(u32::MAX, u32::MAX, vec![]).is_err());
        assert!(Frame::new(0, 5, vec![]).is_ok());
    }

    #[test]
    fn the_split_puts_the_chrome_above_the_page() {
        let (chrome, page) = split(800, 600, 72);
        assert_eq!(
            (chrome, page),
            (
                Rect {
                    x: 0,
                    y: 0,
                    width: 800,
                    height: 72
                },
                Rect {
                    x: 0,
                    y: 72,
                    width: 800,
                    height: 528
                }
            )
        );
        assert!(chrome.contains(799.5, 71.9) && !chrome.contains(10.0, 72.0));
        assert!(page.contains(0.0, 72.0) && !page.contains(0.0, 600.0));
        // A window shorter than the band is all chrome, and the page's area is empty.
        let (chrome, page) = split(10, 5, 72);
        assert_eq!((chrome.height, page.y, page.height), (5, 5, 0));
    }

    #[test]
    fn a_ground_shows_where_its_frame_does_not_reach() {
        let half_blue = solid(1, 1, [0, 0, 255, 128]);
        let at = Rect {
            x: 1,
            y: 1,
            width: 9,
            height: 1,
        };
        let layer = Layer {
            ground: Some(0x00ff_ffff),
            ..Layer::whole(&half_blue, at)
        };
        let mut t = vec![0; 3 * 3];
        compose(&mut t, 3, 3, 7, &[layer]);
        assert_eq!(t, [7, 7, 7, 7, 0x007f_7fff, 0x00ff_ffff, 7, 7, 7]);
        // A window of no width has no row to lay it on.
        let layer = Layer {
            ground: Some(1),
            ..Layer::whole(&half_blue, at)
        };
        compose(&mut [], 0, 3, 7, &[layer]);
    }

    #[test]
    fn layers_land_in_their_rectangles_and_are_clipped() {
        let red = solid(4, 4, [255, 0, 0, 255]);
        let half_blue = solid(2, 2, [0, 0, 255, 128]);
        let mut t = vec![0; 3 * 3];
        compose(
            &mut t,
            3,
            3,
            0x00ff_ffff,
            &[
                Layer {
                    from: (0, 0),
                    frame: &red,
                    at: Rect {
                        x: 1,
                        y: 1,
                        width: 9,
                        height: 1,
                    },
                    ground: None,
                },
                Layer {
                    from: (0, 0),
                    frame: &half_blue,
                    at: Rect {
                        x: 0,
                        y: 1,
                        width: 1,
                        height: 2,
                    },
                    ground: None,
                },
            ],
        );
        let w = 0x00ff_ffff;
        let blue_on_white = 0x007f_7fff;
        assert_eq!(
            t,
            vec![
                w,
                w,
                w,
                blue_on_white,
                0x00ff_0000,
                0x00ff_0000,
                blue_on_white,
                w,
                w
            ]
        );
    }
}
