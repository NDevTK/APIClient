//! The vectors of the frames that are kept, and where they lead to in the next one (AV1 §7.9 "Motion field estimation process", §7.19 "Motion field motion vector storage process").

use super::blocks::{Blocks, Vector};
use super::header::{
    ALTERNATE, ALTERNATE2, BACKWARD, GOLDEN, Header, INTRA, KEPT, Known, LAST, LAST2,
};
use super::sequence::Sequence;

/// A frame's own vectors, one for each 8 by 8 samples: MfRefFrames, or 0, and MfMvs.
pub struct Vectors {
    pub across: usize,
    pub down: usize,
    all: Vec<(i8, Vector)>,
}

/// MAX_FRAME_DISTANCE and REFMVS_LIMIT.
pub const FAR: i32 = 31;
const LONG: u16 = (1 << 12) - 1;

impl Vectors {
    pub fn of(blocks: &Blocks, header: &Header, of: &Sequence) -> Vectors {
        let [across, down] = [blocks.across / 2, blocks.down / 2];
        let is_before: [bool; KEPT] = std::array::from_fn(|name| {
            name as i8 > INTRA
                && of.apart(header.known.order_hints[name], header.known.order_hint) < 0
        });
        let one = |row: usize, column: usize| {
            let of = blocks.at(2 * row + 1, 2 * column + 1);
            let mut found = (INTRA, [0; 2]);
            for (name, vector) in of.references.into_iter().zip(of.vectors) {
                let is_short = vector.iter().all(|of| of.unsigned_abs() <= LONG);
                if name > INTRA && is_before[name as usize] && is_short {
                    found = (name, vector);
                }
            }
            found
        };
        let all = (0..down).flat_map(|row| (0..across).map(move |column| (row, column)));
        Vectors {
            across,
            down,
            all: all.map(|(row, column)| one(row, column)).collect(),
        }
    }
}

/// Of each 8 by 8 samples a vector that leads through it, and over how many frames that goes, or 0 where there is none. MotionFieldMvs is the part of it that goes to
/// one frame.
pub struct Field {
    across: usize,
    all: Vec<(Vector, i8)>,
}

/// §7.9.3 "Get MV projection process".
fn projected(vector: Vector, by: i32, of: i32) -> Vector {
    #[rustfmt::skip]
    const SHARES: [i32; 32] = [
        0, 16384, 8192, 5461, 4096, 3276, 2730, 2340, 2048, 1820, 1638, 1489, 1365, 1260, 1170, 1092, 1024, 963, 910, 862, 819,
        780, 744, 712, 682, 655, 630, 606, 585, 564, 546, 528,
    ];
    let share = by.clamp(-FAR, FAR) * SHARES[of.min(FAR) as usize];
    vector.map(|one| {
        let all = i32::from(one) * share;
        let part = ((all.abs() + (1 << 13)) >> 14) * all.signum();
        part.clamp(1 - (1 << 14), (1 << 14) - 1) as i16
    })
}

impl Field {
    /// `kept`: what the frames were like that this one is made from, by their names, and their vectors.
    pub fn new(header: &Header, of: &Sequence, kept: &[Option<(&Known, &Vectors)>; KEPT]) -> Field {
        let [across, down] = header.units().map(|side| side / 2);
        let mut field = Field {
            across,
            all: vec![([0; 2], 0); across * down],
        };
        let own = header.known.order_hint;
        let hint = |name: i8| header.known.order_hints[name as usize];
        let last = kept[LAST as usize].map(|(of, _)| of.order_hints[ALTERNATE as usize]);
        if last.is_some_and(|last| last != hint(GOLDEN)) {
            field.projects(header, of, kept, LAST, -1);
        }
        // MFMV_STACK_SIZE - 2.
        let mut more = 1;
        for name in [BACKWARD, ALTERNATE2, ALTERNATE] {
            if of.apart(hint(name), own) > 0 && (name != ALTERNATE || more >= 0) {
                more -= i32::from(field.projects(header, of, kept, name, 1));
            }
        }
        if more >= 0 {
            field.projects(header, of, kept, LAST2, -1);
        }
        field
    }

    /// §7.9.2 "Projection process", and whether the frame has vectors that may be projected.
    fn projects(
        &mut self,
        header: &Header,
        of: &Sequence,
        kept: &[Option<(&Known, &Vectors)>; KEPT],
        name: i8,
        sign: i32,
    ) -> bool {
        let Some((known, vectors)) = kept[name as usize] else {
            return false;
        };
        let (across, down) = (self.across, self.all.len() / self.across);
        if known.is_intra || [vectors.across, vectors.down] != [across, down] {
            return false;
        }
        let hint = header.known.order_hints[name as usize];
        let to_here = of.apart(hint, header.known.order_hint);
        if to_here.abs() > FAR {
            return true;
        }
        let lengths = known.order_hints.map(|other| of.apart(hint, other));
        for (row, vectors) in vectors.all.chunks_exact(across).enumerate() {
            for (column, (from, vector)) in vectors.iter().enumerate() {
                let length = lengths[*from as usize];
                if *from <= INTRA || !(1..=FAR).contains(&length) {
                    continue;
                }
                let [below, beside] = projected(*vector, to_here * sign, length).map(|of| {
                    let whole = i32::from(of.unsigned_abs() >> 6);
                    whole * i32::from(of.signum()) * sign
                });
                // §7.9.4 "Get block position process": it stays in its row of 64 samples, and not far from its column of them.
                let to = [row as i32 + below, column as i32 + beside];
                let first = [row, column].map(|of| (of & !7) as i32);
                let is_near = (first[0]..first[0] + 8).contains(&to[0])
                    && (first[1] - 8..first[1] + 16).contains(&to[1]);
                if is_near
                    && (0..down as i32).contains(&to[0])
                    && (0..across as i32).contains(&to[1])
                {
                    let at = to[0] as usize * across + to[1] as usize;
                    self.all[at] = (*vector, length as i8);
                }
            }
        }
        true
    }

    /// The vector to a frame that is `apart` before this one, or behind it where that is less than 0, at a unit of four samples.
    pub fn at(&self, row: usize, column: usize, apart: i32) -> Option<Vector> {
        let (vector, length) = self.all[row / 2 * self.across + column / 2];
        (length > 0).then(|| projected(vector, apart, length.into()))
    }
}
