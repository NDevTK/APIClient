//! The scroll bars of a page's window that the page says something of by `::-webkit-scrollbar`: its renderer drew their parts, and the window lays
//! them there (docs/renderer-design.md §12). A thumb goes with the page as the person scrolls it, whether the renderer heard of that or not.

use apiclient_messages::picture::Bar;
use raster::path::Area;

/// How large the page is, how much of it is seen, and how far it is scrolled.
pub struct Page {
    pub whole: [u32; 2],
    pub seen: [u32; 2],
    pub scrolled: [u32; 2],
}

/// How far a part is from where it is as nothing is scrolled: ScrollbarTheme::ThumbPosition.
fn moved(bar: &Bar, page: &Page) -> u32 {
    let axis = usize::from(bar.is_down);
    let most = page.whole[axis].saturating_sub(page.seen[axis]);
    if most == 0 {
        return 0;
    }
    let by = page.scrolled[axis] as f32 * bar.goes as f32 / most as f32;
    let by = if by > 0.0 && by < 1.0 { 1 } else { by as u32 };
    by.min(bar.goes)
}

/// A pixel whose colours are multiplied by its alpha over one of the window.
fn over(below: u32, [red, green, blue, alpha]: [u8; 4]) -> u32 {
    let [_, r, g, b] = below.to_be_bytes();
    let rest = 255 - u32::from(alpha);
    let mix = |own: u8, below: u8| {
        let sum = u32::from(own) + (u32::from(below) * rest + 127) / 255;
        sum.min(255) as u8
    };
    u32::from_be_bytes([0, mix(red, r), mix(green, g), mix(blue, b)])
}

/// Lays those that are in some parts of the window there, which are inside of it. `read`: gives what there is of the bars' place from so many
/// fours of bytes on, in which each has all its lines: `Conversation` lets no other in. `corner`: that of the page's place in the window.
pub fn draw(
    bars: &[Bar],
    read: &dyn Fn(usize, &mut [[u8; 4]]),
    page: &Page,
    parts: &[Area],
    corner: [i32; 2],
    (target, width): (&mut [u32], usize),
) {
    let lines = bars.iter().filter(|bar| bar.wide > 0).map(|bar| {
        let mut lines = vec![[0; 4]; bar.count() as usize];
        read(bar.first as usize, &mut lines);
        (bar, lines)
    });
    let lines: Vec<_> = lines.collect();
    for part in parts {
        for (bar, lines) in &lines {
            lay(
                (bar, lines),
                moved(bar, page),
                part,
                corner,
                (target, width),
            );
        }
    }
}

fn lay(
    (bar, lines): (&Bar, &[[u8; 4]]),
    moved: u32,
    part: &Area,
    corner: [i32; 2],
    (target, width): (&mut [u32], usize),
) {
    let own = |side: u32, corner: i32| i64::from(side) + i64::from(corner);
    let at = [own(bar.left, corner[0]), own(bar.top, corner[1])];
    let sides = [[part.left, part.right], [part.top, part.bottom]];
    // Along the bar and over it.
    let axis = usize::from(bar.is_down);
    let ([goes, crosses], mut along) = ([sides[axis], sides[1 - axis]], at[axis]);
    let beside = at[1 - axis];
    along += i64::from(moved);
    for line in lines.chunks_exact(bar.wide as usize + 1) {
        let (long, line) = line.split_first().expect("each begins with it");
        let end = along + i64::from(u32::from_le_bytes(*long));
        let first = beside.max(crosses[0].into());
        let last = (beside + i64::from(bar.wide)).min(crosses[1].into());
        for at in along.max(goes[0].into())..end.min(goes[1].into()) {
            for over_it in first..last {
                let pixel = line[(over_it - beside) as usize];
                let [x, y] = if bar.is_down {
                    [over_it, at]
                } else {
                    [at, over_it]
                };
                // The parts are in the window.
                let place = &mut target[y as usize * width + x as usize];
                *place = over(*place, pixel);
            }
        }
        along = end;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bar(is_down: bool, goes: u32, lines: u32) -> Bar {
        Bar {
            is_down,
            left: 2,
            top: 1,
            wide: 2,
            goes,
            first: 1,
            lines,
        }
    }

    fn drawn(bar: Bar, pixels: &[[u8; 4]], scrolled: [u32; 2], part: Area) -> Vec<String> {
        let mut target = vec![0x0000_0000; 6 * 6];
        let page = Page {
            whole: [100, 100],
            seen: [50, 50],
            scrolled,
        };
        let read = |from: usize, to: &mut [[u8; 4]]| {
            assert_eq!(from, 1);
            to.copy_from_slice(pixels);
        };
        let target_of = (&mut target[..], 6);
        draw(&[bar], &read, &page, &[part], [0, 0], target_of);
        let name = |pixel: &u32| match pixel {
            0 => '.',
            0xFF_0000 => 'r',
            0x80_0000 => 'h',
            0xFF => 'b',
            _ => '?',
        };
        let rows = target.chunks_exact(6);
        rows.map(|row| row.iter().map(name).collect()).collect()
    }

    const ALL: Area = Area {
        left: 0,
        top: 0,
        right: 6,
        bottom: 6,
    };
    const RED: [u8; 4] = [255, 0, 0, 255];
    const HALF: [u8; 4] = [128, 0, 0, 128];
    const BLUE: [u8; 4] = [0, 0, 255, 255];

    #[test]
    fn a_thumb_goes_with_the_page() {
        let long = 1_u32.to_le_bytes();
        let pixels = [long, RED, HALF, long, BLUE, BLUE];
        let at = |by| drawn(bar(true, 3, 2), &pixels, [0, by], ALL);
        assert_eq!(
            at(0),
            ["......", "..rh..", "..bb..", "......", "......", "......"]
        );
        // The first pixel is there as soon as anything is scrolled.
        assert_eq!(
            at(1),
            ["......", "......", "..rh..", "..bb..", "......", "......"]
        );
        assert_eq!(
            at(50),
            ["......", "......", "......", "......", "..rh..", "..bb.."]
        );
        assert_eq!(at(5000), at(50));
    }

    #[test]
    fn one_that_goes_across_has_its_lines_down() {
        // The last goes on beyond the window.
        let [two, more] = [2, u32::MAX].map(u32::to_le_bytes);
        let pixels = [two, RED, HALF, more, BLUE, BLUE];
        let part = Area { right: 5, ..ALL };
        let rows = drawn(bar(false, 0, 2), &pixels, [9, 9], part);
        assert_eq!(
            rows,
            ["......", "..rrb.", "..hhb.", "......", "......", "......"]
        );
    }
}
