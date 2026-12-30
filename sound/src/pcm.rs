//! Samples that are not coded, as a WAVE file has them: by the format chunk of that, whole numbers of 8 to 32 bits, floats, and those of ITU-T G.711.

use crate::{Sound, Wrong};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Kind {
    Whole,
    Float,
    /// G.711's two laws.
    A,
    Mu,
}

pub struct Pcm {
    kind: Kind,
    rate: u32,
    channels: usize,
    /// How many bytes a sample has.
    size: usize,
}

fn low(bytes: &[u8]) -> u64 {
    bytes
        .iter()
        .rev()
        .fold(0, |all, of| all << 8 | u64::from(*of))
}

/// G.711 table 1a and 2a: eight steps, each twice as wide as the one before, of sixteen values each.
fn law_a(of: u8) -> i32 {
    let of = of ^ 0x55;
    let (step, value) = (i32::from(of >> 4 & 7), i32::from(of & 15) << 4);
    let size = match step {
        0 => value + 8,
        step => (value + 0x108) << (step - 1),
    };
    if of & 0x80 == 0 { -size } else { size }
}

fn law_mu(of: u8) -> i32 {
    let of = !of;
    let size = ((i32::from(of & 15) << 3) + 0x84) << (of >> 4 & 7);
    if of & 0x80 == 0 {
        size - 0x84
    } else {
        0x84 - size
    }
}

impl Pcm {
    pub fn new(format: &[u8]) -> Result<Pcm, Wrong> {
        /// WAVE_FORMAT_EXTENSIBLE, behind which the kind stands in the first bytes of an identifier.
        const EXTENSIBLE: u64 = 0xFFFE;
        let at = |at: usize, count: usize| {
            let field = format.get(at..at + count).ok_or(Wrong::Broken)?;
            Ok(low(field))
        };
        let tag = match at(0, 2)? {
            EXTENSIBLE => at(24, 2)?,
            tag => tag,
        };
        let (kind, sizes) = match tag {
            1 => (Kind::Whole, 1..=4),
            3 => (Kind::Float, 4..=8),
            6 => (Kind::A, 1..=1),
            7 => (Kind::Mu, 1..=1),
            _ => return Err(Wrong::Unknown("a format of WAVE")),
        };
        let own = Pcm {
            kind,
            rate: at(4, 4)? as u32,
            channels: at(2, 2)? as usize,
            size: (at(14, 2)? as usize).div_ceil(8),
        };
        let is_right = sizes.contains(&own.size) && (own.kind != Kind::Float || own.size % 4 == 0);
        match is_right && (1..=32).contains(&own.channels) && own.rate > 0 {
            true => Ok(own),
            false => Err(Wrong::Broken),
        }
    }

    fn sample(&self, bytes: &[u8]) -> f32 {
        match self.kind {
            // Those of 8 bits have their middle at 128.
            Kind::Whole if self.size == 1 => (f32::from(bytes[0]) - 128.0) / 128.0,
            Kind::Whole => {
                let whole = low(bytes) << (64 - 8 * self.size);
                (whole.cast_signed() as f64 / 2f64.powi(63)) as f32
            }
            Kind::Float if self.size == 4 => f32::from_bits(low(bytes) as u32),
            Kind::Float => f64::from_bits(low(bytes)) as f32,
            Kind::A => law_a(bytes[0]) as f32 / 32768.0,
            Kind::Mu => law_mu(bytes[0]) as f32 / 32768.0,
        }
    }

    pub fn decode(&self, bytes: &[u8]) -> Sound {
        let mut channels = vec![Vec::new(); self.channels];
        for frame in bytes.chunks_exact(self.channels * self.size) {
            for (channel, sample) in channels.iter_mut().zip(frame.chunks_exact(self.size)) {
                channel.push(self.sample(sample));
            }
        }
        Sound {
            rate: self.rate,
            channels,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn one(tag: u8, bits: u8, bytes: &[u8]) -> f32 {
        let format = [tag, 0, 1, 0, 0x44, 0xAC, 0, 0, 0, 0, 0, 0, 1, 0, bits, 0];
        let sound = Pcm::new(&format).expect("a format").decode(bytes);
        assert_eq!((sound.rate, sound.channels.len()), (44100, 1));
        sound.channels[0][0]
    }

    #[test]
    fn a_sample_is_what_its_format_says() {
        assert_eq!([one(1, 8, &[128]), one(1, 8, &[0])], [0.0, -1.0]);
        assert_eq!([one(1, 16, &[0, 64]), one(1, 16, &[0, 128])], [0.5, -1.0]);
        assert_eq!(
            [one(1, 24, &[0, 0, 192]), one(1, 32, &[0, 0, 0, 32])],
            [-0.5, 0.25]
        );
        assert_eq!(one(3, 32, &0.3f32.to_le_bytes()), 0.3);
        assert_eq!(one(3, 64, &0.25f64.to_le_bytes()), 0.25);
        // ITU-T G.191's alaw_expand and ulaw_expand have these.
        assert_eq!([law_a(0xD5), law_a(0x55), law_a(0xAA)], [8, -8, 32256]);
        assert_eq!([law_mu(0xFF), law_mu(0x7F), law_mu(0x80)], [0, 0, 32124]);
    }
}
