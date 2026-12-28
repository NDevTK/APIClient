//! "Patches": parts of kept frames that a frame has at places of its own.

use super::Fault;
use super::bits::Bits;
use super::blend::{self, Mode, Way};
use super::entropy::{Code, Symbols, signed};
use super::frame::Kept;
use super::header::Extra;
use super::plane::Plane;

const BROKEN: Fault = Fault::Broken("a patch");

/// Where in a kept frame it lies, and where it is put.
struct Patch {
    kept: usize,
    from: [usize; 2],
    size: [usize; 2],
    to: [usize; 2],
    ways: Vec<Way>,
}

pub struct Patches(Vec<Patch>);

impl Patches {
    /// `size`: the frame's, with all of its blocks.
    pub fn next(
        bits: &mut Bits,
        size: [usize; 2],
        extra: usize,
        kept: &[Option<Kept>; 4],
    ) -> Result<Patches, Fault> {
        let code = Code::next(bits, 10)?;
        let mut symbols = Symbols::new(&code, bits, 0)?;
        let mut next = |bits: &mut Bits, context| symbols.read(&code, bits, context);
        let area = size[0] * size[1];
        let most_kinds = 1024 + area / 4;
        let most = most_kinds * 4;
        let kinds = next(bits, 0) as usize;
        if kinds > most_kinds {
            return Err(BROKEN);
        }
        let mut all: Vec<Patch> = Vec::new();
        let mut covered = 0usize;
        for _ in 0..kinds {
            let which = next(bits, 1) as usize;
            let from = [next(bits, 3) as usize, next(bits, 3) as usize];
            let own = [next(bits, 2) as usize + 1, next(bits, 2) as usize + 1];
            let of = kept
                .get(which)
                .and_then(Option::as_ref)
                .filter(|of| of.is_early);
            let of = &of.ok_or(BROKEN)?.planes[0];
            if from[0] + own[0] > of.width || from[1] + own[1] > of.height {
                return Err(BROKEN);
            }
            let count = next(bits, 7) as usize + 1;
            covered = covered.saturating_add(count.saturating_mul(own[0] * own[1]));
            if all.len() + count > most || covered > (8 * area).max(1 << 20) {
                return Err(BROKEN);
            }
            for i in 0..count {
                let to = match all.last().filter(|_| i > 0) {
                    None => [next(bits, 4) as usize, next(bits, 4) as usize],
                    Some(last) => {
                        let last = last.to;
                        let mut moved =
                            |of: usize| of.checked_add_signed(signed(next(bits, 6)) as isize);
                        [moved(last[0]).ok_or(BROKEN)?, moved(last[1]).ok_or(BROKEN)?]
                    }
                };
                if to[0].saturating_add(own[0]) > size[0] || to[1].saturating_add(own[1]) > size[1]
                {
                    return Err(BROKEN);
                }
                let mut ways = Vec::new();
                for _ in 0..=extra {
                    let mode = Mode::of(next(bits, 5) & 255).ok_or(BROKEN)?;
                    let alpha = match mode.has_alpha() && extra > 1 {
                        true => next(bits, 8) as usize,
                        false => 0,
                    };
                    if alpha > 0 && alpha >= extra {
                        return Err(BROKEN);
                    }
                    let clamps = (mode.has_alpha() || mode == Mode::Multiply) && next(bits, 9) != 0;
                    ways.push(Way {
                        mode,
                        alpha,
                        clamps,
                    });
                }
                bits.check()?;
                all.push(Patch {
                    kept: which,
                    from,
                    size: own,
                    to,
                    ways,
                });
            }
        }
        symbols.check(bits)?;
        Ok(Patches(all))
    }

    /// Puts them into a frame, one after the other.
    pub fn draw(&self, planes: &mut [Plane], kept: &[Option<Kept>; 4], extra: &[Extra]) {
        for patch in &self.0 {
            let of = kept[patch.kept]
                .as_ref()
                .expect("a patch is of a frame that is kept");
            let [x, y] = patch.to;
            // What lies in the blocks behind the frame's own size is not drawn.
            let width = patch.size[0].min(planes[0].width.saturating_sub(x));
            let height = patch.size[1].min(planes[0].height.saturating_sub(y));
            if width == 0 {
                continue;
            }
            for row in 0..height {
                let from = patch.from[0]..patch.from[0] + width;
                let of: Vec<&[f32]> = of
                    .planes
                    .iter()
                    .map(|of| &of.row(patch.from[1] + row)[from.clone()])
                    .collect();
                let mut to: Vec<&mut [f32]> = planes
                    .iter_mut()
                    .map(|to| &mut to.row_mut(y + row)[x..x + width])
                    .collect();
                blend::row(&mut to, &of, &patch.ways, extra);
            }
        }
    }
}
