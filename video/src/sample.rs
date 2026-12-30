//! What a picture's samples are kept as: bytes, or words where they have more than eight bits.

use std::fmt::Debug;

/// Samples of one kind.
#[derive(Debug)]
pub enum Samples {
    Bytes(Box<[u8]>),
    Words(Box<[u16]>),
}

pub trait Sample: Copy + Default + PartialEq + Debug + Send + Sync + 'static {
    /// A number that is one: what is above its bits is lost.
    fn of(value: i32) -> Self;
    fn get(self) -> i32;
    fn keep(of: &[Self]) -> Samples;
    /// Those of a picture whose samples are of this kind.
    fn rows(of: &Samples) -> &[Self];
}

impl Sample for u8 {
    #[inline(always)]
    fn of(value: i32) -> u8 {
        value as u8
    }

    #[inline(always)]
    fn get(self) -> i32 {
        i32::from(self)
    }

    fn keep(of: &[u8]) -> Samples {
        Samples::Bytes(of.into())
    }

    #[inline(always)]
    fn rows(of: &Samples) -> &[u8] {
        match of {
            Samples::Bytes(of) => of,
            Samples::Words(_) => unreachable!("a picture of eight bits"),
        }
    }
}

impl Sample for u16 {
    #[inline(always)]
    fn of(value: i32) -> u16 {
        value as u16
    }

    #[inline(always)]
    fn get(self) -> i32 {
        i32::from(self)
    }

    fn keep(of: &[u16]) -> Samples {
        Samples::Words(of.into())
    }

    #[inline(always)]
    fn rows(of: &Samples) -> &[u16] {
        match of {
            Samples::Words(of) => of,
            Samples::Bytes(_) => unreachable!("a picture of more than eight bits"),
        }
    }
}
