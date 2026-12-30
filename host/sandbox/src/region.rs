//! Memory that the zone makes and shares with a sandboxed process, of one size from beginning to end: a renderer draws its pictures
//! into it and the zone composes them (docs/renderer-design.md §12 "Shared memory and its writer"). Either side may write at any time, so
//! neither ever has a reference to what is in it: both copy, by words that no write tears.
//!
//! One that is lent has a writer and a reader among the sandboxed processes. Either is handed it over the channel as a socket is (socket.rs), in the order of the frames
//! that name it, and the reader has no way to write: its view is for reading, and so is what it was handed. On Windows and macOS nobody makes more of that. On Linux
//! a descriptor is opened anew by its path, for which the reader has no call: its sandbox lets it open nothing (linux/policy.rs).

use std::ffi::c_void;
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};

use crate::backend;
use crate::socket::{HandOff, Inbox};

/// This process's view of a region, which stands as long as it does.
pub struct Region {
    pub(crate) memory: backend::Shared,
    /// The bytes of it, a whole number of words.
    len: usize,
}

// SAFETY: the memory stays mapped until the drop, and is only reached by atomic operations.
unsafe impl Send for Region {}
// SAFETY: as above.
unsafe impl Sync for Region {}

const WORD: usize = size_of::<AtomicU32>();

impl Region {
    /// A new one of so many bytes, all zero, whose memory the machine gives where something is written first.
    pub fn new(len: usize) -> Region {
        assert!(
            len > 0 && len.is_multiple_of(WORD),
            "a region has a whole number of words, and not {len} bytes"
        );
        Region::of(backend::Shared::new(len), len)
    }

    pub(crate) fn of(memory: backend::Shared, len: usize) -> Region {
        Region { memory, len }
    }

    pub fn len(&self) -> usize {
        self.len
    }

    pub fn is_empty(&self) -> bool {
        false
    }

    /// Copies what is there now.
    pub fn read(&self, at: usize, to: &mut [[u8; WORD]]) {
        // SAFETY: the mapping of so many bytes stands as long as `self`.
        read(
            unsafe { words(self.memory.start(), self.len, at, to.len()) },
            to,
        );
    }

    pub fn write(&self, at: usize, from: &[[u8; WORD]]) {
        // SAFETY: as above.
        let words = unsafe { words(self.memory.start(), self.len, at, from.len()) };
        for (from, to) in from.iter().zip(words) {
            to.store(u32::from_ne_bytes(*from), Ordering::Relaxed);
        }
    }
}

/// So many words of a mapping of `len` bytes.
///
/// # Safety
/// The mapping, which is aligned to a page, stands as long as what is given. Whoever else has the memory writes it by atomic operations alone, or spoils what is its own
/// to spoil.
unsafe fn words<'a>(start: *const c_void, len: usize, at: usize, count: usize) -> &'a [AtomicU32] {
    let end = count
        .checked_mul(WORD)
        .and_then(|size| size.checked_add(at));
    assert!(
        at.is_multiple_of(WORD) && end.is_some_and(|end| end <= len),
        "{count} words from {at} on lie outside of a region of {len} bytes"
    );
    // SAFETY: they lie in the mapping, by the check above and the caller's word.
    unsafe { std::slice::from_raw_parts(start.cast::<u8>().add(at).cast::<AtomicU32>(), count) }
}

/// Copies them, two at once where they stand so.
fn read(from: &[AtomicU32], to: &mut [[u8; WORD]]) {
    // SAFETY: two words that stand on eight bytes are one of the larger type, of which any bits are a value.
    let (first, pairs, _) = unsafe { from.align_to::<AtomicU64>() };
    let (begin, rest) = to.split_at_mut(first.len());
    let (own, end) = rest.split_at_mut(2 * pairs.len());
    for (to, from) in own.as_chunks_mut::<2>().0.iter_mut().zip(pairs) {
        let both = from.load(Ordering::Relaxed).to_ne_bytes();
        to.as_flattened_mut().copy_from_slice(&both);
    }
    let last = &from[from.len() - end.len()..];
    for (to, from) in begin.iter_mut().chain(end).zip(first.iter().chain(last)) {
        *to = from.load(Ordering::Relaxed).to_ne_bytes();
    }
}

/// A region that one process writes and another reads: what the zone hands to each.
pub struct Lent {
    writes: Region,
    reads: backend::ReadOnly,
}

impl Lent {
    /// A new one, as [`Region::new`].
    pub fn new(len: usize) -> Lent {
        let (memory, reads) = backend::Shared::lent(len);
        let writes = Region::of(memory, len);
        Lent { writes, reads }
    }

    /// The zone's own view.
    pub fn region(&self) -> &Region {
        &self.writes
    }
}

/// The view of a process that was handed a region to read. What is there may be another thing at each look.
pub struct View {
    start: *const c_void,
    len: usize,
}

// SAFETY: the memory stays mapped until the drop, and is only read by atomic operations.
unsafe impl Send for View {}
// SAFETY: as above.
unsafe impl Sync for View {}

impl View {
    /// Copies what is there now.
    pub fn read(&self, at: usize, to: &mut [[u8; WORD]]) {
        // SAFETY: the mapping of so many bytes stands as long as `self`.
        read(unsafe { words(self.start, self.len, at, to.len()) }, to);
    }
}

impl Drop for View {
    fn drop(&mut self) {
        // SAFETY: the mapping that `Inbox::take_view` made, to which no reference is left.
        unsafe { backend::unmap_read_only(self.start, self.len) };
    }
}

impl HandOff {
    /// Prepares the region for the process whose pid is `target`, which is to write it. Err where the OS could not give it that (it has ended).
    pub fn writer(of: &Lent, target: u32) -> std::io::Result<HandOff> {
        let (bytes, os) = of.writes.memory.hand_off(target)?;
        Ok(HandOff { bytes, os })
    }

    /// The same for the one that reads it.
    pub fn reader(of: &Lent, target: u32) -> std::io::Result<HandOff> {
        let (bytes, os) = of.reads.hand_off(target)?;
        Ok(HandOff { bytes, os })
    }
}

impl Inbox {
    /// The region of so many bytes that a frame carrying `bytes` for it was handed, to be written. The sender, the zone, is trusted to say how many there are.
    pub fn take_region(&mut self, bytes: &[u8], len: usize) -> Region {
        let region = backend::handed_region(&mut self.0, bytes, len);
        assert!(
            region.len >= len,
            "a region of {} bytes and not {len}",
            region.len
        );
        region
    }

    /// The same, to be read.
    pub fn take_view(&mut self, bytes: &[u8], len: usize) -> View {
        let start = backend::map_read_only(&mut self.0, bytes, len);
        View { start, len }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_holds_what_was_written() {
        let region = Region::new(1 << 16);
        let mut read = [[1; 4]; 2];
        region.read((1 << 16) - 8, &mut read);
        assert_eq!(read, [[0; 4]; 2]);
        region.write(4, &[[1, 2, 3, 4], [5, 6, 7, 8]]);
        region.read(0, &mut read);
        assert_eq!(read, [[0; 4], [1, 2, 3, 4]]);
        // From a word that is the second of two, up to one that is the first.
        let all: Vec<[u8; 4]> = (0..9_u32).map(u32::to_ne_bytes).collect();
        region.write(20, &all);
        let mut read = [[0; 4]; 8];
        region.read(20, &mut read);
        assert_eq!(read[..], all[..8]);
    }

    #[test]
    #[should_panic(expected = "lie outside")]
    fn nothing_beyond_it_is_read() {
        Region::new(4096).read(4096 - 4, &mut [[0; 4]; 2]);
    }
}
