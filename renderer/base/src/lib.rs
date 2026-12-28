//! What every part of the renderer uses and no part owns.
#![forbid(unsafe_code)]

pub mod check;
#[allow(missing_docs)]
pub mod zz;
pub mod decode;
pub mod hash;
pub mod json;
pub mod number;
pub mod shelf;
pub mod text;
pub mod work;

pub use hash::{NumberHasher, Numbered};
pub use shelf::Shelf;
pub use text::Text;
pub use work::Work;

/// An enum that a record holds as the number of its variant.
#[macro_export]
macro_rules! numbered {
    ($(#[$doc:meta])* $vis:vis enum $name:ident { $($(#[$d:meta])* $variant:ident,)* }) => {
        $(#[$doc])*
        #[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
        #[repr(u8)]
        $vis enum $name { #[default] $($(#[$d])* $variant,)* }
        impl $name {
            pub fn of(number: u8) -> $name {
                const ALL: &[$name] = &[$($name::$variant,)*];
                ALL[number as usize]
            }
        }
    };
}
