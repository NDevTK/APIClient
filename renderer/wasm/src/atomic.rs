//! The threads proposal (webassembly.github.io/threads/core, "Atomic Memory Instructions"): the instructions behind the byte 0xFE.

use crate::types::Type;

/// What one of them does with the memory.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Does {
    Load,
    Store,
    Add,
    Sub,
    And,
    Or,
    Xor,
    Exchange,
    CompareExchange,
}

/// One that loads, stores or changes what lies there: so many bytes of a number of this type.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Access {
    pub does: Does,
    pub of: Type,
    pub size: u32,
}

/// The kinds of number that each of them is there for, in the order of the numbers of the instructions.
const KINDS: [(Type, u32); 7] = [
    (Type::I32, 4),
    (Type::I64, 8),
    (Type::I32, 1),
    (Type::I32, 2),
    (Type::I64, 1),
    (Type::I64, 2),
    (Type::I64, 4),
];

impl Access {
    /// By the number of the instruction.
    pub fn of(number: u32) -> Option<Access> {
        use Does::{Add, And, CompareExchange, Exchange, Load, Or, Store, Sub, Xor};
        const ALL: [Does; 9] = [
            Load,
            Store,
            Add,
            Sub,
            And,
            Or,
            Xor,
            Exchange,
            CompareExchange,
        ];
        let at = number.checked_sub(0x10)? as usize;
        let does = *ALL.get(at / KINDS.len())?;
        let (of, size) = KINDS[at % KINDS.len()];
        Some(Access { does, of, size })
    }

    /// How many operands it takes behind the address.
    pub fn takes(self) -> usize {
        match self.does {
            Does::Load => 0,
            Does::CompareExchange => 2,
            _ => 1,
        }
    }

    /// What lies there behind it, where that is another than `old`: by what it was given.
    pub fn written(self, old: u64, [one, two]: [u64; 2]) -> Option<u64> {
        let mask = u64::MAX >> (64 - 8 * self.size);
        let new = match self.does {
            Does::Load => return None,
            Does::Store | Does::Exchange => one,
            Does::Add => old.wrapping_add(one),
            Does::Sub => old.wrapping_sub(one),
            Does::And => old & one,
            Does::Or => old | one,
            Does::Xor => old ^ one,
            // Of the number that is compared no more counts than has room there.
            Does::CompareExchange if old != one & mask => return None,
            Does::CompareExchange => two,
        };
        Some(new & mask)
    }
}

#[cfg(test)]
mod tests {
    use super::{Access, Does};
    use crate::types::Type;

    #[test]
    fn an_instruction_is_known_by_its_number() {
        let of = |number| Access::of(number).map(|of| (of.does, of.of, of.size));
        assert_eq!(of(0x0F), None);
        assert_eq!(of(0x10), Some((Does::Load, Type::I32, 4)));
        assert_eq!(of(0x1D), Some((Does::Store, Type::I64, 4)));
        assert_eq!(of(0x1E), Some((Does::Add, Type::I32, 4)));
        assert_eq!(of(0x4A), Some((Does::CompareExchange, Type::I32, 1)));
        assert_eq!(of(0x4E), Some((Does::CompareExchange, Type::I64, 4)));
        assert_eq!(of(0x4F), None);
        let byte = Access::of(0x4A).expect("one");
        assert_eq!(byte.written(1, [2, 7]), None);
        assert_eq!(byte.written(1, [0x101, 0x107]), Some(7));
        assert_eq!(Access::of(0x20).expect("one").written(255, [3, 0]), Some(2));
    }
}
