//! What a record is. A record type is declared through `record!`, which derives its layout, its tracing and its byte form
//! from its fields; the fields may be only what `Field` covers, so a record holds no address and copying its bytes copies
//! it.

use crate::collect::Tracer;
use crate::value::Value;
use std::marker::PhantomData;

/// Bytes of a place, the unit of a handle and of a record's size.
pub const PLACE: usize = 8;

/// The first two bytes of a record: its kind, 0 for one that was reclaimed, and its size in places.
#[derive(Clone, Copy)]
#[repr(C)]
pub struct Head {
    pub(crate) kind: u8,
    pub(crate) places: u8,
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
pub unsafe trait Field: Copy + 'static {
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

    /// The places a reference to a record of the size `places` covers: its size, and at least its fields.
    #[inline(always)]
    fn span(places: usize) -> usize {
        let fields = Self::BASE.div_ceil(PLACE);
        if Self::Tail::EACH == 0 {
            fields
        } else if fields <= 1 {
            places
        } else {
            places.max(fields)
        }
    }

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
    /// Traces the record at the address, of as many places as said.
    pub(crate) trace: unsafe fn(*const u8, usize, &mut Tracer<'_>),
}

impl Kind {
    pub const fn of<T: Record + ?Sized>() -> Kind {
        /// # Safety
        /// `at` is a live record of type `T` of `places` places.
        unsafe fn trace<T: Record + ?Sized>(at: *const u8, places: usize, tracer: &mut Tracer<'_>) {
            // SAFETY: the caller's promise.
            unsafe { (*T::cast(at.cast_mut(), places)).trace(tracer) };
        }
        Kind {
            kind: T::KIND,
            name: T::NAME,
            trace: trace::<T>,
        }
    }
}

/// Declares a record type:
///
/// ```
/// renderer_heap::record! {
///     /// A pair.
///     pub struct Pair = 200 {
///         pub flags: u16,
///         pub count: u32,
///         pub left: renderer_heap::Value,
///         pub right: renderer_heap::Value,
///     }
/// }
/// renderer_heap::record! {
///     /// A row of values.
///     pub struct Row = 201 {
///         pub used: u16,
///         pub shape: u32,
///         pub cells: [renderer_heap::Value],
///     }
/// }
/// ```
///
/// The number is the type's kind, 1 to 252, one for each type of the renderer. The fields follow a head of two bytes and
/// leave no padding: the declaration does not compile otherwise, and says so. The last field may be a row, whose length is
/// given where the record is made. A field that is no `Field` does not compile:
///
/// ```compile_fail
/// renderer_heap::record! {
///     pub struct Leak = 202 { pub flags: u16, pub count: u32, pub text: Box<u64>, }
/// }
/// ```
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
