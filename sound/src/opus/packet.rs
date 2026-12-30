//! RFC 6716 §3 Internal Framing: the frames of a packet, and what they are.

/// How the frames of a packet are coded.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Mode {
    /// By §4.2 alone, by both, or by §4.3 alone.
    Silk,
    Hybrid,
    Celt,
}

/// §3.1 The TOC Byte
#[derive(Clone, Copy, Debug)]
pub struct Kind {
    pub mode: Mode,
    /// Up to which frequency there is sound: 4000 Hz, 6000, 8000, 12000 or 20000, from 0 on.
    pub wide: usize,
    /// How many samples a frame has, at 48000 a second.
    pub long: usize,
    pub channels: usize,
}

impl Kind {
    fn of(byte: u8) -> Kind {
        let config = usize::from(byte >> 3);
        let (mode, wide, long) = match config {
            0..12 => (Mode::Silk, config / 4, [480, 960, 1920, 2880][config % 4]),
            12..16 => (Mode::Hybrid, 3 + (config - 12) / 2, [480, 960][config % 2]),
            _ => (
                Mode::Celt,
                [0, 2, 3, 4][(config - 16) / 4],
                120 << (config % 4),
            ),
        };
        let channels = 1 + usize::from(byte >> 2 & 1);
        Kind {
            mode,
            wide,
            long,
            channels,
        }
    }
}

/// 120 ms, the most that a packet has.
const MOST: usize = 5760;

/// §3.2.1 Frame Length Coding: how many bytes a frame has, and what is behind that.
fn length(bytes: &[u8]) -> Option<(usize, &[u8])> {
    let (first, rest) = bytes.split_first()?;
    match first {
        252.. => {
            let (second, rest) = rest.split_first()?;
            Some((usize::from(*second) * 4 + usize::from(*first), rest))
        }
        _ => Some((usize::from(*first), rest)),
    }
}

/// What the frames of a packet are, their bytes, and what is behind them.
pub type Frames<'a> = (Kind, Vec<&'a [u8]>, &'a [u8]);

/// §3.2 Frame Packing: what the frames of a packet are, and their bytes. `is_alone`: nothing is behind it. If something is, it has the length of its last frame too
/// (Appendix B, Self-Delimiting Framing), and what is behind it is given back.
pub fn frames(packet: &[u8], is_alone: bool) -> Option<Frames<'_>> {
    let (first, mut rest) = packet.split_first()?;
    let kind = Kind::of(*first);
    // How many bytes at the end mean nothing.
    let mut padding = 0;
    let (count, is_same) = match first & 3 {
        0 => (1, true),
        1 => (2, true),
        2 => (2, false),
        _ => {
            let (second, more) = rest.split_first()?;
            rest = more;
            if second & 0x40 != 0 {
                loop {
                    let (own, more) = rest.split_first()?;
                    rest = more;
                    padding += usize::from(*own).min(254);
                    if *own < 255 {
                        break;
                    }
                }
            }
            (usize::from(second & 0x3F), second & 0x80 == 0)
        }
    };
    if count == 0 || count * kind.long > MOST {
        return None;
    }
    let mut sizes = Vec::with_capacity(count);
    if !is_same {
        for _ in 1..count {
            let (size, more) = length(rest)?;
            (rest, _) = (more, sizes.push(size));
        }
    }
    if !is_alone {
        let (size, more) = length(rest)?;
        rest = more;
        sizes.resize(if is_same { count } else { sizes.len() + 1 }, size);
    } else {
        let left = rest.len().checked_sub(padding)?;
        if is_same {
            if left % count != 0 {
                return None;
            }
            sizes.resize(count, left / count);
        } else {
            sizes.push(left.checked_sub(sizes.iter().sum())?);
        }
    }
    let mut all = Vec::with_capacity(count);
    for size in sizes {
        // "the length of any individual frame MUST NOT exceed 1275 bytes"
        let (own, more) = rest.split_at_checked(size).filter(|_| size <= 1275)?;
        all.push(own);
        rest = more;
    }
    Some((kind, all, rest.get(padding..)?))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Of a frame of 2.5 ms, whose bytes are 1, 2 and so on.
    fn read(packet: &[u8], is_alone: bool) -> Option<(Vec<usize>, usize)> {
        let (_, all, rest) = frames(packet, is_alone)?;
        Some((all.iter().map(|of| of.len()).collect(), rest.len()))
    }

    #[test]
    fn a_packet_has_the_frames_that_it_says() {
        const ONE: u8 = 16 << 3;
        assert_eq!(read(&[ONE, 1, 2, 3], true), Some((vec![3], 0)));
        assert_eq!(read(&[ONE], true), Some((vec![0], 0)));
        assert_eq!(read(&[ONE | 1, 1, 2, 3, 4], true), Some((vec![2, 2], 0)));
        assert_eq!(read(&[ONE | 1, 1, 2, 3], true), None, "R3");
        assert_eq!(read(&[ONE | 2, 1, 1, 2, 3], true), Some((vec![1, 2], 0)));
        assert_eq!(read(&[ONE | 2, 4, 1, 2, 3], true), None, "R4");
        assert_eq!(read(&[ONE | 2, 252], true), None);
        assert_eq!(read(&[ONE | 3, 3, 1, 2, 3], true), Some((vec![1; 3], 0)));
        assert_eq!(read(&[ONE | 3, 0], true), None, "R5");
        assert_eq!(
            read(&[ONE | 3, 0x43, 1, 1, 2, 3, 0], true),
            Some((vec![1; 3], 0))
        );
        assert_eq!(
            read(&[ONE | 3, 0x83, 1, 0, 1, 2, 3], true),
            Some((vec![1, 0, 2], 0))
        );
        assert_eq!(read(&[ONE | 3, 0x41, 255], true), None, "R6");
        assert_eq!(read(&[ONE, 2, 1, 2, 9], false), Some((vec![2], 1)));
        assert_eq!(read(&[ONE | 1, 1, 1, 2, 9], false), Some((vec![1, 1], 1)));
        assert_eq!(
            read(&[ONE | 2, 1, 2, 1, 2, 3, 9], false),
            Some((vec![1, 2], 1))
        );
    }
}
