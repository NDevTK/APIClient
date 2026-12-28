//! What a record is. A record type is declared through `record!`, which derives its layout, its tracing and its byte form
//! from its fields; the fields may be only what `Field` covers, so a record holds no address and copying its bytes copies
//! it.

use crate::collect::Tracer;
use crate::value::Value;
use std::marker::PhantomData;
use std::sync::atomic::AtomicU64;

/// Bytes of a place, the unit of a handle and of a record's size.
pub const PLACE: usize = 8;

/// The first two bytes of a record: its kind, 0 for one that was reclaimed, and its size in places.
#[derive(Clone, Copy)]
#[repr(C)]
pub struct Head {
    pub(crate) kind: u8,
    pub(crate) places: u8,
}

impl Head {
    #[inline(always)]
    pub(crate) fn of(word: u64) -> Head {
        let [kind, places, ..] = word.to_ne_bytes();
        Head { kind, places }
    }

    /// That of `places` places nobody uses.
    pub(crate) fn dead(places: usize) -> Head {
        Head {
            kind: 0,
            places: places as u8,
        }
    }

    /// The first word of a record that has nothing but the head in it.
    pub(crate) fn word(self) -> u64 {
        u64::from_ne_bytes([self.kind, self.places, 0, 0, 0, 0, 0, 0])
    }
}

/// A handle: the place of a record of type `T` in its world. It means nothing in another world or build. The default
/// names nothing.
#[repr(transparent)]
pub struct Ref<T: ?Sized> {
    place: u64,
    of: PhantomData<fn() -> *const T>,
}

impl<T: ?Sized> Ref<T> {
    pub const NONE: Ref<T> = Ref::at(0);

    #[inline(always)]
    pub(crate) const fn at(place: u64) -> Ref<T> {
        Ref {
            place,
            of: PhantomData,
        }
    }

    #[inline(always)]
    pub(crate) const fn place(self) -> u64 {
        self.place
    }

    #[inline(always)]
    pub const fn is_none(self) -> bool {
        self.place == 0
    }

    /// Whether this record was made before the other, on one path.
    #[inline(always)]
    pub const fn is_older(self, other: Ref<T>) -> bool {
        self.place < other.place
    }

    /// The same place as that of a record of another type, for a handle that may name one of several: `Mem::kind_of` says
    /// which, and a use as the wrong one is caught like any other.
    #[inline(always)]
    pub const fn cast<U: ?Sized>(self) -> Ref<U> {
        Ref::at(self.place)
    }

    /// The handle as a number, for a record that names another without keeping it: `Mem::stands` says of the handle that `of_number` gives
    /// back whether it still names one.
    pub const fn number(self) -> u64 {
        self.place
    }

    pub const fn of_number(number: u64) -> Ref<T> {
        Ref::at(number)
    }

    #[inline(always)]
    pub fn some(self) -> Option<Ref<T>> {
        (!self.is_none()).then_some(self)
    }
}

impl<T: ?Sized> Clone for Ref<T> {
    #[inline(always)]
    fn clone(&self) -> Self {
        *self
    }
}
impl<T: ?Sized> Copy for Ref<T> {}
impl<T: ?Sized> Default for Ref<T> {
    fn default() -> Self {
        Ref::NONE
    }
}
impl<T: ?Sized> PartialEq for Ref<T> {
    #[inline(always)]
    fn eq(&self, other: &Self) -> bool {
        self.place == other.place
    }
}
impl<T: ?Sized> Eq for Ref<T> {}
impl<T: ?Sized> std::hash::Hash for Ref<T> {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        self.place.hash(state);
    }
}
impl<T: ?Sized> std::fmt::Debug for Ref<T> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "record {}", self.place)
    }
}

/// A type a record's field may have.
///
/// # Safety
/// Every pattern of its bytes is a value of it, it has no padding, and copying the bytes copies the value: no address, no
/// `Drop`. Every handle in it is reported by `trace`.
pub unsafe trait Field: 'static {
    fn trace(&self, _tracer: &mut Tracer<'_>) {}
}

macro_rules! numbers {
    ($($t:ty)*) => { $(
        // SAFETY: a number has no padding and no pattern that is not a value.
        unsafe impl Field for $t {}
    )* };
}
numbers!(u8 u16 u32 u64 i8 i16 i32 i64 f64);

// SAFETY: a `Value` is any 64 bits; what they name is checked where it is read.
unsafe impl Field for Value {
    #[inline]
    fn trace(&self, tracer: &mut Tracer<'_>) {
        if let Some(place) = self.place() {
            tracer.reach(place);
        }
    }
}

// SAFETY: a handle is any 64 bits, checked where it is used.
unsafe impl<T: ?Sized + 'static> Field for Ref<T> {
    #[inline]
    fn trace(&self, tracer: &mut Tracer<'_>) {
        if !self.is_none() {
            tracer.reach(self.place);
        }
    }
}

// SAFETY: an array has the layout of its elements in a row.
unsafe impl<F: Field, const N: usize> Field for [F; N] {
    fn trace(&self, tracer: &mut Tracer<'_>) {
        for field in self {
            field.trace(tracer);
        }
    }
}

/// How the end of a record is found from its size: `()` for a record of one size, `[F]` for one whose last field is a row
/// of `F` as long as it was made.
///
/// # Safety
/// Implemented here only.
pub unsafe trait Tail {
    const EACH: usize;
}
// SAFETY: no tail, so nothing lies past the fields.
unsafe impl Tail for () {
    const EACH: usize = 0;
}
// SAFETY: `EACH` is the size of an element.
unsafe impl<F: Field> Tail for [F] {
    const EACH: usize = size_of::<F>();
}

/// A record type.
///
/// # Safety
/// Implemented by `record!` only, which makes the type `repr(C)` with a `Head` first and only `Field`s after it, without
/// padding.
pub unsafe trait Record: 'static {
    const KIND: u8;
    const NAME: &'static str;
    /// Bytes before the tail.
    const BASE: usize;
    type Tail: Tail + ?Sized;

    /// The record of `places` places at `at`.
    fn cast(at: *mut u8, places: usize) -> *mut Self;

    fn trace(&self, tracer: &mut Tracer<'_>);

    /// Places the fields before the row take, the least any record of the type has.
    const FIELDS: usize = Self::BASE.div_ceil(PLACE);

    /// Places a record with `tail` elements in its tail takes.
    #[inline(always)]
    fn places(tail: usize) -> usize {
        debug_assert!(
            Self::Tail::EACH != 0 || tail == 0,
            "a tail is asked of a record that has none"
        );
        (Self::BASE + tail * Self::Tail::EACH).div_ceil(PLACE)
    }
}

/// What the heap knows of a record type without its type.
#[derive(Clone, Copy)]
pub struct Kind {
    pub(crate) kind: u8,
    pub(crate) name: &'static str,
    /// Traces the record that these words, all of them, are.
    pub(crate) trace: fn(&[AtomicU64], &mut Tracer<'_>),
}

impl Kind {
    pub const fn of<T: Record + ?Sized>() -> Kind {
        assert!(!std::mem::needs_drop::<T>(), "nobody drops a record");
        Kind {
            kind: T::KIND,
            name: T::NAME,
            trace: |words, tracer| words_as::<T>(words).trace(tracer),
        }
    }

    /// Does not compile where two record types of these lists have one kind. Each crate chooses the numbers of its own, so whoever puts the
    /// lists of several into one heap asks this in a constant.
    pub const fn are_apart(lists: &[&[Kind]]) {
        let mut is_taken = [false; 256];
        let mut list = 0;
        while list < lists.len() {
            let mut at = 0;
            while at < lists[list].len() {
                let kind = lists[list][at].kind as usize;
                assert!(
                    !is_taken[kind],
                    "two record types have one kind: look for its number, `struct Name = number`"
                );
                is_taken[kind] = true;
                at += 1;
            }
            list += 1;
        }
    }
}

/// The record of type `T` that `words`, all of them, are: called while a world's tables are borrowed, so that nobody
/// writes them.
pub(crate) fn words_as<T: Record + ?Sized>(words: &[AtomicU64]) -> &T {
    assert!(
        words.len() >= T::FIELDS,
        "a {} shorter than its fields",
        T::NAME
    );
    // SAFETY: as many places as the record is said to have, at least its fields, and any bits are a `T`.
    unsafe { &*T::cast(words.as_ptr().cast_mut().cast(), words.len()) }
}

/// Declares a record type: `record! { struct Pair = 7 { flags: u16, count: u32, left: Value, right: Value, } }`.
///
/// The number is the type's kind, 1 to 251, one for each type of the renderer. The fields follow a head of two bytes and
/// leave no padding: the declaration does not compile otherwise, and says so. The last field may be a row such as
/// `cells: [Value]`, whose length is given where the record is made. `refused.rs` holds what does not compile.
#[macro_export]
macro_rules! record {
    ($(#[$doc:meta])* $vis:vis struct $name:ident = $kind:literal { $($body:tt)* }) => {
        $crate::record!(@split [$(#[$doc])*] [$vis] $name $kind [] $($body)*);
    };

    (@split $doc:tt $vis:tt $name:ident $kind:literal [$($done:tt)*]
        $(#[$fdoc:meta])* $fvis:vis $field:ident : [$t:ty],) => {
        $crate::record!(@rowed $doc $vis $name $kind [$($done)*] ([$(#[$fdoc])*] $fvis $field $t));
    };
    (@split $doc:tt $vis:tt $name:ident $kind:literal [$($done:tt)*]
        $(#[$fdoc:meta])* $fvis:vis $field:ident : $t:ty, $($rest:tt)*) => {
        $crate::record!(@split $doc $vis $name $kind [$($done)* ([$(#[$fdoc])*] $fvis $field $t)] $($rest)*);
    };
    (@split [$($doc:tt)*] [$vis:vis] $name:ident $kind:literal [$(([$($fdoc:tt)*] $fvis:vis $field:ident $t:ty))*]) => {
        $($doc)*
        #[repr(C, align(8))]
        $vis struct $name { head: $crate::Head, $($($fdoc)* $fvis $field: $t,)* }
        const _: () = assert!(
            size_of::<$name>() == 2 $(+ size_of::<$t>())*,
            "the fields leave padding: order them by size after the head's two bytes, or fill the gap with a number",
        );
        const _: () = assert!(size_of::<$name>() <= 256, "a record has at most 256 bytes: put the rest in a run");
        // SAFETY: `repr(C)`, the head first, every other field a `Field` by the bound in `trace`, no padding as asserted.
        unsafe impl $crate::Record for $name {
            const KIND: u8 = $kind;
            const NAME: &'static str = stringify!($name);
            const BASE: usize = size_of::<$name>();
            type Tail = ();
            #[inline(always)]
            fn cast(at: *mut u8, _places: usize) -> *mut Self { at.cast() }
            #[inline]
            fn trace(&self, tracer: &mut $crate::Tracer<'_>) {
                $($crate::Field::trace(&self.$field, tracer);)*
                let _ = tracer;
            }
        }
    };
    (@rowed [$($doc:tt)*] [$vis:vis] $name:ident $kind:literal [$(([$($fdoc:tt)*] $fvis:vis $field:ident $t:ty))*]
        ([$($rdoc:tt)*] $rvis:vis $row:ident $e:ty)) => {
        $($doc)*
        #[repr(C, align(8))]
        $vis struct $name { head: $crate::Head, $($($fdoc)* $fvis $field: $t,)* $($rdoc)* $rvis $row: [$e] }
        const _: () = assert!(
            {
                // `repr(C)` lays a row of no elements where it lays one of any length, and a sized type has an offset.
                #[repr(C, align(8))]
                struct Fields { head: $crate::Head, $($field: $t,)* row: [$e; 0] }
                std::mem::offset_of!(Fields, row)
            } == 2 $(+ size_of::<$t>())*,
            "the fields leave padding: order them by size after the head's two bytes, or fill the gap with a number",
        );
        // SAFETY: as above, and the row is the last field.
        unsafe impl $crate::Record for $name {
            const KIND: u8 = $kind;
            const NAME: &'static str = stringify!($name);
            const BASE: usize = 2 $(+ size_of::<$t>())*;
            type Tail = [$e];
            #[inline(always)]
            fn cast(at: *mut u8, places: usize) -> *mut Self {
                let row = (places * 8).saturating_sub(<Self as $crate::Record>::BASE);
                std::ptr::slice_from_raw_parts_mut(at, row / size_of::<$e>()) as *mut Self
            }
            #[inline]
            fn trace(&self, tracer: &mut $crate::Tracer<'_>) {
                $($crate::Field::trace(&self.$field, tracer);)*
                for each in &self.$row { $crate::Field::trace(each, tracer); }
            }
        }
    };
}
