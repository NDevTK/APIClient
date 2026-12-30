//! What a message is made of. Each type says the most bytes that a value of it takes, so that a message has a largest size when it
//! is compiled: a `String` or a `Vec` is no `Field`, and what holds one without a limit does not compile.

/// Why bytes are no message.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Wrong {
    /// The bytes ended inside of a value.
    Ends,
    /// So many bytes are left behind the message in its frame.
    Left(usize),
    /// A length or a count, and the most that its type holds.
    Long { is: u64, most: usize },
    /// A number that this type has no value for.
    Number { of: &'static str, is: u8 },
    /// A text that is not UTF-8.
    Text,
    /// A place that is nowhere.
    Infinite,
}

pub trait Field: Sized {
    /// The most bytes that a value takes.
    const MOST: usize;
    fn write(&self, to: &mut Vec<u8>);
    fn read(from: &mut Piece<'_>) -> Result<Self, Wrong>;
}

/// Bytes that are being read, from their first on.
pub struct Piece<'b>(&'b [u8]);

impl<'b> Piece<'b> {
    /// Reads one value, which is all that `bytes` hold.
    pub fn whole<T: Field>(bytes: &'b [u8]) -> Result<T, Wrong> {
        let mut piece = Piece(bytes);
        let value = T::read(&mut piece)?;
        match piece.0.len() {
            0 => Ok(value),
            left => Err(Wrong::Left(left)),
        }
    }

    fn take(&mut self, count: usize) -> Result<&'b [u8], Wrong> {
        let (taken, rest) = self.0.split_at_checked(count).ok_or(Wrong::Ends)?;
        self.0 = rest;
        Ok(taken)
    }

    pub(crate) fn byte(&mut self) -> Result<u8, Wrong> {
        Ok(self.take(1)?[0])
    }

    /// A length or a count, which is at most `most`.
    fn count(&mut self, most: usize) -> Result<usize, Wrong> {
        let is = u32::read(self)?;
        match usize::try_from(is) {
            Ok(count) if count <= most => Ok(count),
            _ => Err(Wrong::Long {
                is: is.into(),
                most,
            }),
        }
    }
}

fn write_count(count: usize, to: &mut Vec<u8>) {
    let count = u32::try_from(count).expect("a field's limit is far below 4 GiB");
    count.write(to);
}

impl Field for u32 {
    const MOST: usize = 4;

    fn write(&self, to: &mut Vec<u8>) {
        to.extend_from_slice(&self.to_le_bytes());
    }

    fn read(from: &mut Piece<'_>) -> Result<u32, Wrong> {
        let bytes = from.take(4)?.try_into().expect("four were taken");
        Ok(u32::from_le_bytes(bytes))
    }
}

impl Field for i32 {
    const MOST: usize = u32::MOST;

    fn write(&self, to: &mut Vec<u8>) {
        self.cast_unsigned().write(to);
    }

    fn read(from: &mut Piece<'_>) -> Result<i32, Wrong> {
        u32::read(from).map(u32::cast_signed)
    }
}

impl Field for i64 {
    const MOST: usize = u64::MOST;

    fn write(&self, to: &mut Vec<u8>) {
        self.cast_unsigned().write(to);
    }

    fn read(from: &mut Piece<'_>) -> Result<i64, Wrong> {
        u64::read(from).map(u64::cast_signed)
    }
}

impl Field for u64 {
    const MOST: usize = 2 * u32::MOST;

    fn write(&self, to: &mut Vec<u8>) {
        to.extend_from_slice(&self.to_le_bytes());
    }

    fn read(from: &mut Piece<'_>) -> Result<u64, Wrong> {
        let (low, high) = (u32::read(from)?, u32::read(from)?);
        Ok(u64::from(high) << 32 | u64::from(low))
    }
}

impl<F: Field + Copy + Default, const N: usize> Field for [F; N] {
    const MOST: usize = N * F::MOST;

    fn write(&self, to: &mut Vec<u8>) {
        self.iter().for_each(|part| part.write(to));
    }

    fn read(from: &mut Piece<'_>) -> Result<[F; N], Wrong> {
        let mut all = [F::default(); N];
        for part in &mut all {
            *part = F::read(from)?;
        }
        Ok(all)
    }
}

impl Field for bool {
    const MOST: usize = 1;

    fn write(&self, to: &mut Vec<u8>) {
        to.push((*self).into());
    }

    fn read(from: &mut Piece<'_>) -> Result<bool, Wrong> {
        match from.byte()? {
            0 => Ok(false),
            1 => Ok(true),
            is => Err(Wrong::Number { of: "bool", is }),
        }
    }
}

impl<T: Field> Field for Option<T> {
    const MOST: usize = T::MOST.saturating_add(1);

    fn write(&self, to: &mut Vec<u8>) {
        self.is_some().write(to);
        if let Some(value) = self {
            value.write(to);
        }
    }

    fn read(from: &mut Piece<'_>) -> Result<Option<T>, Wrong> {
        bool::read(from)?.then(|| T::read(from)).transpose()
    }
}

impl<T: Field> Field for Box<T> {
    const MOST: usize = T::MOST;

    fn write(&self, to: &mut Vec<u8>) {
        T::write(self, to);
    }

    fn read(from: &mut Piece<'_>) -> Result<Box<T>, Wrong> {
        T::read(from).map(Box::new)
    }
}

/// A text of at most `N` bytes of UTF-8.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct Str<const N: usize>(String);

impl<const N: usize> Str<N> {
    /// `None` where the text is longer.
    pub fn new(text: impl Into<String>) -> Option<Str<N>> {
        let text = text.into();
        (text.len() <= N).then_some(Str(text))
    }

    /// As much of the text's beginning as fits, for one that a person reads.
    pub fn cut(text: &str) -> Str<N> {
        Str(text[..text.floor_char_boundary(N)].to_owned())
    }
}

impl<const N: usize> std::ops::Deref for Str<N> {
    type Target = str;

    fn deref(&self) -> &str {
        &self.0
    }
}

impl<const N: usize> Field for Str<N> {
    const MOST: usize = 4 + N;

    fn write(&self, to: &mut Vec<u8>) {
        write_count(self.0.len(), to);
        to.extend_from_slice(self.0.as_bytes());
    }

    fn read(from: &mut Piece<'_>) -> Result<Str<N>, Wrong> {
        let count = from.count(N)?;
        let text = str::from_utf8(from.take(count)?).map_err(|_| Wrong::Text)?;
        Ok(Str(text.to_owned()))
    }
}

/// At most `N` bytes.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub struct Bytes<const N: usize>(Vec<u8>);

impl<const N: usize> Bytes<N> {
    /// `None` where there are more.
    pub fn new(bytes: impl Into<Vec<u8>>) -> Option<Bytes<N>> {
        let bytes = bytes.into();
        (bytes.len() <= N).then_some(Bytes(bytes))
    }
}

impl<const N: usize> std::ops::Deref for Bytes<N> {
    type Target = [u8];

    fn deref(&self) -> &[u8] {
        &self.0
    }
}

impl<const N: usize> Field for Bytes<N> {
    const MOST: usize = 4 + N;

    fn write(&self, to: &mut Vec<u8>) {
        write_count(self.0.len(), to);
        to.extend_from_slice(&self.0);
    }

    fn read(from: &mut Piece<'_>) -> Result<Bytes<N>, Wrong> {
        let count = from.count(N)?;
        Ok(Bytes(from.take(count)?.to_vec()))
    }
}

/// At most `N` values.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct List<T, const N: usize>(Vec<T>);

impl<T, const N: usize> List<T, N> {
    /// `None` where there are more.
    pub fn new(values: Vec<T>) -> Option<List<T, N>> {
        (values.len() <= N).then_some(List(values))
    }
}

impl<T, const N: usize> Default for List<T, N> {
    fn default() -> List<T, N> {
        List(Vec::new())
    }
}

impl<T, const N: usize> std::ops::Deref for List<T, N> {
    type Target = [T];

    fn deref(&self) -> &[T] {
        &self.0
    }
}

impl<T: Field, const N: usize> Field for List<T, N> {
    // One of a list in a list may be more than a number says: what is that long has a limit of its own.
    const MOST: usize = 4usize.saturating_add(N.saturating_mul(T::MOST));

    fn write(&self, to: &mut Vec<u8>) {
        write_count(self.0.len(), to);
        for value in &self.0 {
            value.write(to);
        }
    }

    fn read(from: &mut Piece<'_>) -> Result<List<T, N>, Wrong> {
        let count = from.count(N)?;
        let values: Result<Vec<T>, Wrong> = (0..count).map(|_| T::read(from)).collect();
        Ok(List(values?))
    }
}

/// A struct whose fields are written one behind the other.
macro_rules! record {
    ($(#[$about:meta])* pub struct $name:ident { $($(#[$of:meta])* pub $field:ident: $type:ty,)* }) => {
        $(#[$about])*
        #[derive(Clone, PartialEq, Eq, Debug)]
        pub struct $name { $($(#[$of])* pub $field: $type,)* }

        impl $crate::Field for $name {
            const MOST: usize = 0usize $(.saturating_add(<$type as $crate::Field>::MOST))*;

            fn write(&self, to: &mut Vec<u8>) {
                $(self.$field.write(to);)*
            }

            fn read(from: &mut $crate::Piece<'_>) -> Result<Self, $crate::Wrong> {
                Ok(Self { $($field: $crate::Field::read(from)?,)* })
            }
        }
    };
}
pub(crate) use record;

/// An enum: one byte for its number, and then the fields of that one. Two of one number do not compile.
macro_rules! choice {
    ($(#[$about:meta])* pub enum $name:ident {
        $($(#[$of:meta])* $kind:ident $({ $($(#[$part:meta])* $field:ident: $type:ty,)* })? = $number:literal,)*
    }) => {
        $(#[$about])*
        #[derive(Clone, PartialEq, Eq, Debug)]
        pub enum $name { $($(#[$of])* $kind $({ $($(#[$part])* $field: $type,)* })?,)* }

        impl $crate::Field for $name {
            const MOST: usize = {
                let mut most = 0;
                $(
                    let size = 0usize $($(.saturating_add(<$type as $crate::Field>::MOST))*)?;
                    if size > most {
                        most = size;
                    }
                )*
                most.saturating_add(1)
            };

            fn write(&self, to: &mut Vec<u8>) {
                match self {
                    $($name::$kind $({ $($field,)* })? => {
                        to.push($number);
                        $($($field.write(to);)*)?
                    })*
                }
            }

            #[deny(unreachable_patterns)]
            fn read(from: &mut $crate::Piece<'_>) -> Result<Self, $crate::Wrong> {
                match from.byte()? {
                    $($number => Ok($name::$kind $({ $($field: $crate::Field::read(from)?,)* })?),)*
                    is => Err($crate::Wrong::Number { of: stringify!($name), is }),
                }
            }
        }
    };
}
pub(crate) use choice;

/// Those that are the whole of a body, of a request (`own::Own`) or of an answer: the bytes of one, and what bytes say.
macro_rules! whole {
    ($($kind:ident)*) => {
        $(impl $kind {
            pub fn bytes(&self) -> Vec<u8> {
                let mut bytes = Vec::new();
                $crate::Field::write(self, &mut bytes);
                bytes
            }

            pub fn of(bytes: &[u8]) -> Result<$kind, $crate::Wrong> {
                $crate::Piece::whole(bytes)
            }
        })*
    };
}
pub(crate) use whole;
