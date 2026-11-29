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

/// One frame placed at `at`: its pixel (0, 0) lands on `at`'s corner, and nothing of it outside `at` shows.
pub struct Layer<'a> {
    pub frame: &'a Frame,
    pub at: Rect,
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
        let x_end = l
            .at
            .x
            .saturating_add(l.at.width.min(l.frame.width))
            .min(width);
        let y_end = l
            .at
            .y
            .saturating_add(l.at.height.min(l.frame.height))
            .min(height);
        for y in l.at.y..y_end {
            let row = y as usize * width as usize;
            for x in l.at.x..x_end {
                let px = l.frame.at(x - l.at.x, y - l.at.y);
                let t = &mut target[row + x as usize];
                *t = over(px, *t);
            }
        }
    }
}

/// Non-premultiplied `src` over the opaque `dst` word.
fn over([r, g, b, a]: [u8; 4], dst: u32) -> u32 {
    let mix = |s: u8, d: u32| {
        let (s, d, a) = (u32::from(s), d & 0xff, u32::from(a));
        (s * a + d * (255 - a) + 127) / 255
    };
    (mix(r, dst >> 16) << 16) | (mix(g, dst >> 8) << 8) | mix(b, dst)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn solid(width: u32, height: u32, px: [u8; 4]) -> Frame {
        Frame::new(width, height, px.repeat((width * height) as usize)).expect("a frame")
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
                    frame: &red,
                    at: Rect {
                        x: 1,
                        y: 1,
                        width: 9,
                        height: 1,
                    },
                },
                Layer {
                    frame: &half_blue,
                    at: Rect {
                        x: 0,
                        y: 1,
                        width: 1,
                        height: 2,
                    },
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
