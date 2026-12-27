//! "Developing OpenType Fonts for Hebrew Script", and the letters with points that Unicode has as characters of their own, for fonts that
//! have no places for points.

use super::buffer::Buffer;

pub fn composed(first: u32, mark: u32) -> Option<u32> {
    /// From alef to tav, with a dagesh.
    const DAGESH: [u16; 27] = [
        0xFB30, 0xFB31, 0xFB32, 0xFB33, 0xFB34, 0xFB35, 0xFB36, 0, 0xFB38, 0xFB39, 0xFB3A, 0xFB3B,
        0xFB3C, 0, 0xFB3E, 0, 0xFB40, 0xFB41, 0, 0xFB43, 0xFB44, 0, 0xFB46, 0xFB47, 0xFB48, 0xFB49,
        0xFB4A,
    ];
    let one = match (mark, first) {
        (0x5B4, 0x5D9) => 0xFB1D,
        (0x5B7, 0x5F2) => 0xFB1F,
        (0x5B7, 0x5D0) => 0xFB2E,
        (0x5B8, 0x5D0) => 0xFB2F,
        (0x5B9, 0x5D5) => 0xFB4B,
        (0x5BC, 0x5D0..=0x5EA) => u32::from(DAGESH[(first - 0x5D0) as usize]),
        (0x5BC, 0xFB2A) | (0x5C1, 0xFB49) => 0xFB2C,
        (0x5BC, 0xFB2B) | (0x5C2, 0xFB49) => 0xFB2D,
        (0x5BF, 0x5D1) => 0xFB4C,
        (0x5BF, 0x5DB) => 0xFB4D,
        (0x5BF, 0x5E4) => 0xFB4E,
        (0x5C1, 0x5E9) => 0xFB2A,
        (0x5C2, 0x5E9) => 0xFB2B,
        _ => 0,
    };
    (one != 0).then_some(one)
}

/// Behind a patah or a qamats, a meteg stands before a sheva or a hiriq. The classes are those of `buffer`.
pub fn reorder(buffer: &mut Buffer, start: usize, end: usize) {
    for i in start + 2..end {
        let classes = [i - 2, i - 1, i].map(|at| buffer.info[at].class);
        if let [20 | 21, 22 | 23, 25 | 220] = classes {
            buffer.merge(i - 1, i + 1);
            buffer.info.swap(i - 1, i);
            break;
        }
    }
}
