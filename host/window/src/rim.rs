//! What is around a window of Linux whose frame the shell draws: its shadow, in whose inner part the pointer takes hold of the window's edges, as
//! Chrome has both. wayland_rim.rs and x11_frame.rs put it there.

use winit::window::ResizeDirection;

/// How far the shadow goes at the left, above, at the right and below, in logical pixels, as `GetRestoredFrameBorderInsetsLinux` of Chrome 159
/// has it for the values below.
pub const ROOM: [i32; 4] = [16, 10, 16, 32];

/// How far from the window its edges are taken hold of, and how far from a corner two at once (`kResizeBorder` and `kResizeAreaCornerSize`).
pub const HOLD: i32 = 10;
const CORNER: f64 = 16.0;

/// The line around the window, and of each of the two shadows how far it is down, the standard deviation of its blur, and how dark it is:
/// `ShadowValue::MakeMdShadowValues` at an elevation of 16 for the window with the keys and of 2 for another, through `BlurRadiusToSigma`.
const LINE: f32 = 0.15;
const DARK: [f32; 2] = [0.24, 0.12];
const WITH_KEYS: [[f32; 2]; 2] = [[16.0, 9.74], [0.0, 5.12]];
const WITHOUT: [[f32; 2]; 2] = [[2.0, 1.65], [0.0, 1.08]];

/// How much room a rim takes at each side, in pixels.
pub fn room(scale: f64) -> [i32; 4] {
    ROOM.map(|side| (f64::from(side) * scale).round() as i32)
}

/// Which edges are held at a place beside a window so large, from its upper left corner, in logical pixels. None within it.
pub fn edge(at: [f64; 2], size: [f64; 2]) -> Option<ResizeDirection> {
    let [across, down] = [0, 1].map(|k| (at[k] < 0.0, at[k] >= size[k]));
    let near = |k: usize| [at[k] < CORNER, at[k] >= size[k] - CORNER];
    let ([is_left, is_right], [is_top, is_bottom]) = (near(0), near(1));
    if !(across.0 || across.1 || down.0 || down.1) {
        return None;
    }
    Some(match (is_top, is_bottom) {
        (true, _) if is_left => ResizeDirection::NorthWest,
        (true, _) if is_right => ResizeDirection::NorthEast,
        (_, true) if is_left => ResizeDirection::SouthWest,
        (_, true) if is_right => ResizeDirection::SouthEast,
        _ if across.0 => ResizeDirection::West,
        _ if across.1 => ResizeDirection::East,
        _ if down.0 => ResizeDirection::North,
        _ => ResizeDirection::South,
    })
}

/// A window so large, whose upper corners are round by so much, all of it in pixels.
#[derive(Clone, Copy)]
pub struct Shape {
    pub size: [i32; 2],
    pub radius: i32,
}

impl Shape {
    /// How much of a pixel at this place from the window's corner is within it, and within a line around it.
    pub fn covers(self, [x, y]: [i32; 2]) -> [f32; 2] {
        let ([width, height], radius) = (self.size, self.radius);
        let is_near = y < radius && (x < radius || x >= width - radius);
        if !is_near {
            let within = |more: i32| {
                let is = |at: i32, side: i32| (-more..side + more).contains(&at);
                f32::from(u8::from(is(x, width) && is(y, height)))
            };
            return [within(0), within(1)];
        }
        let middle = if x < radius { radius } else { width - radius };
        let away = |at: i32, middle: i32| at as f32 + 0.5 - middle as f32;
        let far = away(x, middle).hypot(away(y, radius));
        [0.0, 1.0].map(|more| (radius as f32 + more + 0.5 - far).clamp(0.0, 1.0))
    }

    /// The shadow and the line of a part, which is so far from the window's corner, as black by its alpha. A window with the keys has another shadow
    /// than one without. It goes on below the window.
    pub fn shadow(
        self,
        [left, top, width, height]: [i32; 4],
        scale: f32,
        has_keys: bool,
    ) -> Vec<u32> {
        // How much of a blurred side lies over each place along it.
        let covers = |from: i32, count: i32, side: i32, [down, blur]: [f32; 2]| -> Vec<f32> {
            let place = |k: i32| ((from + k) as f32 + 0.5) / scale - down;
            let side = side as f32 / scale;
            let cover = |k| blurred(place(k) / blur) - blurred((place(k) - side) / blur);
            (0..count).map(cover).collect()
        };
        let kinds = if has_keys { WITH_KEYS } else { WITHOUT };
        let kinds = kinds.map(|[down, blur]| {
            (
                covers(left, width, self.size[0], [0.0, blur]),
                covers(top, height, self.size[1], [down, blur]),
            )
        });
        let mut pixels = Vec::with_capacity((width * height) as usize);
        for y in 0..height {
            for x in 0..width {
                let [inner, outer] = self.covers([left + x, top + y]);
                let mut lets = 1.0 - LINE * (outer - inner);
                for ((across, down), dark) in kinds.iter().zip(DARK) {
                    lets *= 1.0 - dark * across[x as usize] * down[y as usize];
                }
                pixels.push((((1.0 - lets) * 255.0).round() as u32) << 24);
            }
        }
        pixels
    }
}

/// How much of an edge at 0 that is blurred by a standard deviation of 1 is before this place. Three box blurs stand for the Gaussian, as in Skia:
/// a box twice as wide as the deviation each.
fn blurred(at: f32) -> f32 {
    let from = at / 2.0 + 1.5;
    let cube = |of: f32| of * of * of;
    match from {
        ..0.0 => 0.0,
        ..1.0 => cube(from) / 6.0,
        ..2.0 => {
            let more = from - 1.0;
            1.0 / 6.0 + more / 2.0 + more * more / 2.0 - cube(more) / 3.0
        }
        ..3.0 => 1.0 - cube(3.0 - from) / 6.0,
        _ => 1.0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_edge_is_held_beside_the_window_and_two_near_a_corner() {
        let edge = |at| edge(at, [300.0, 200.0]);
        assert_eq!(edge([-8.0, 100.0]), Some(ResizeDirection::West));
        assert_eq!(edge([-8.0, 15.0]), Some(ResizeDirection::NorthWest));
        assert_eq!(edge([-8.0, 184.0]), Some(ResizeDirection::SouthWest));
        assert_eq!(edge([15.0, -5.0]), Some(ResizeDirection::NorthWest));
        assert_eq!(edge([16.0, -5.0]), Some(ResizeDirection::North));
        assert_eq!(edge([284.0, 205.0]), Some(ResizeDirection::SouthEast));
        assert_eq!(edge([305.0, 199.0]), Some(ResizeDirection::SouthEast));
        assert_eq!(edge([5.0, 5.0]), None);
    }

    #[test]
    fn a_shadow_has_a_line_and_ends() {
        let shape = Shape {
            size: [300, 200],
            radius: 0,
        };
        let of = |part| shape.shadow(part, 1.0, true);
        let left = of([-16, 0, 16, 200]);
        assert_eq!(left.len(), 16 * 200);
        let row: Vec<u32> = left[100 * 16..][..16].iter().map(|of| of >> 24).collect();
        assert!(row.is_sorted(), "{row:?}");
        assert!(row[15] > row[14] + 20, "the line: {row:?}");
        // Below it is darker than above.
        let (above, below) = (of([-16, -10, 332, 10]), of([-16, 200, 332, 32]));
        assert!(above[9 * 332 + 166] < below[166]);
        // Round, the line goes within the corner.
        let round = Shape { radius: 8, ..shape };
        assert_eq!(round.covers([0, 0]), [0.0, 0.0]);
        assert_eq!(round.covers([0, 9]), [1.0, 1.0]);
        assert_eq!(round.covers([-1, 9]), [0.0, 1.0]);
        assert_eq!(round.covers([299, 199]), [1.0, 1.0]);
        let left = round.shadow([-16, 0, 16, 200], 1.0, true);
        assert!(left[15] < row[15] << 24, "no line beside the corner");
        assert_eq!(blurred(0.0), 0.5);
        assert_eq!([blurred(-3.0), blurred(3.0)], [0.0, 1.0]);
    }
}
