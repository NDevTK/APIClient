//! An animated file's frames, and the picture each of them leaves: what is drawn over what was there, and what is left of it for the
//! next one. The frames are taken in the file's order, and the picture before the first is transparent.
//!
//! The numbers are the file's. A player shows a frame of 10 ms or less for 100 ms, as Chrome does.

use crate::End;

/// What becomes of a frame's place before the next one is drawn.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Disposal {
    #[default]
    Keep,
    /// It is made transparent.
    Clear,
    /// It is as it was before the frame.
    Restore,
}

/// Where a frame is, inside its image.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Place {
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Frame {
    pub place: Place,
    pub duration_ms: u32,
    pub disposal: Disposal,
    /// Drawn over what is there, and else in its place.
    pub over: bool,
    /// How its decode ended. A frame that did not end Done is an animation's last.
    pub end: End,
    /// `place.width * place.height * 4` bytes, not premultiplied, in the file's colours. None where it has no room or no palette.
    pub rgba: Vec<u8>,
}

/// The picture of an image of `width` by `height`.
pub struct Canvas {
    width: u32,
    rgba: Vec<u8>,
    /// What the last frame leaves, with its place.
    last: Option<(Place, Disposal)>,
    /// What was at its place, where it is to be restored.
    under: Vec<u8>,
}

impl Canvas {
    /// None where it takes more than `room` bytes.
    pub fn new(width: u32, height: u32, room: u64) -> Option<Canvas> {
        let mut rgba = crate::bitmap(width, height, room)?;
        rgba.resize(width as usize * height as usize * 4, 0);
        Some(Canvas {
            width,
            rgba,
            last: None,
            under: Vec::new(),
        })
    }

    /// Each row of `place` in the picture.
    fn rows(&mut self, place: Place) -> impl Iterator<Item = &mut [u8]> {
        let stride = self.width as usize * 4;
        let (left, len) = (place.x as usize * 4, place.width as usize * 4);
        self.rgba
            .chunks_mut(stride)
            .skip(place.y as usize)
            .take(place.height as usize)
            .map(move |row| &mut row[left..left + len])
    }

    /// Draws the next frame and gives the picture it makes.
    pub fn draw(&mut self, frame: &Frame) -> &[u8] {
        match self.last.take() {
            Some((place, Disposal::Clear)) => self.rows(place).for_each(|row| row.fill(0)),
            Some((place, Disposal::Restore)) => {
                let under = std::mem::take(&mut self.under);
                for (row, was) in self.rows(place).zip(under.chunks(place.width as usize * 4)) {
                    row.copy_from_slice(was);
                }
            }
            Some((_, Disposal::Keep)) | None => (),
        }
        let place = frame.place;
        if frame.disposal == Disposal::Restore {
            self.under = self.rows(place).flat_map(|row| row.to_vec()).collect();
        }
        for (row, new) in self
            .rows(place)
            .zip(frame.rgba.chunks(place.width as usize * 4))
        {
            if frame.over {
                for (d, s) in row
                    .as_chunks_mut::<4>()
                    .0
                    .iter_mut()
                    .zip(new.as_chunks::<4>().0)
                {
                    *d = over(*s, *d);
                }
            } else {
                row.copy_from_slice(new);
            }
        }
        self.last = Some((place, frame.disposal));
        &self.rgba
    }
}

/// Compositing and Blending §5.1 Simple alpha compositing, of colours that are not premultiplied.
fn over(s: [u8; 4], d: [u8; 4]) -> [u8; 4] {
    match s[3] {
        255 => return s,
        0 => return d,
        _ => (),
    }
    let (sa, da) = (f32::from(s[3]) / 255.0, f32::from(d[3]) / 255.0);
    let alpha = sa + da * (1.0 - sa);
    let mix = |s: u8, d: u8| (f32::from(s) * sa + f32::from(d) * da * (1.0 - sa)) / alpha;
    let byte = |v: f32| (v + 0.5) as u8;
    [
        byte(mix(s[0], d[0])),
        byte(mix(s[1], d[1])),
        byte(mix(s[2], d[2])),
        byte(alpha * 255.0),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn frame(place: [u32; 4], disposal: Disposal, over: bool, pixel: [u8; 4]) -> Frame {
        let [x, y, width, height] = place;
        Frame {
            place: Place {
                x,
                y,
                width,
                height,
            },
            duration_ms: 0,
            disposal,
            over,
            end: End::Done,
            rgba: pixel.repeat((width * height) as usize),
        }
    }

    #[test]
    fn what_a_frame_leaves() {
        const RED: [u8; 4] = [255, 0, 0, 255];
        const BLUE: [u8; 4] = [0, 0, 255, 255];
        const HALF: [u8; 4] = [0, 0, 255, 128];
        let mut c = Canvas::new(2, 1, 8).expect("room for two pixels");
        let picture = |c: &mut Canvas, f: Frame| c.draw(&f).as_chunks::<4>().0.to_vec();
        let all = [0, 0, 2, 1];
        let right = [1, 0, 1, 1];
        assert_eq!(
            picture(&mut c, frame(all, Disposal::Keep, false, RED)),
            [RED, RED]
        );
        assert_eq!(
            picture(&mut c, frame(right, Disposal::Restore, true, BLUE)),
            [RED, BLUE]
        );
        assert_eq!(
            picture(&mut c, frame(right, Disposal::Clear, true, HALF)),
            [RED, [127, 0, 128, 255]]
        );
        // The place is transparent now, and a half drawn over nothing is itself.
        assert_eq!(
            picture(&mut c, frame(right, Disposal::Keep, true, HALF)),
            [RED, HALF]
        );
        assert_eq!(
            picture(&mut c, frame(right, Disposal::Keep, false, [0; 4])),
            [RED, [0; 4]]
        );
    }
}
