//! What a thread takes from the system, in the heap's arena and beside it.

use crate::pages;
use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;

/// The allocator of the renderer: small blocks from pages of its own (`pages.rs`), all others from the system's, and it counts. A program that
/// is to stop before the system refuses it memory has this as its global one.
pub struct Counting;

thread_local! {
    static TAKEN: Cell<isize> = const { Cell::new(0) };
}

/// The bytes that this thread took and did not give back: none where the program has another allocator.
#[must_use]
pub fn taken() -> usize {
    TAKEN.get().max(0) as usize
}

fn count(bytes: isize) {
    TAKEN.set(TAKEN.get() + bytes);
}

// SAFETY: a block is of a page or the system allocator's by its layout alone, so it goes back to where it is from. What this counts by, and
// what the pages know a thread by, are cells of the thread that need neither memory nor a destructor.
unsafe impl GlobalAlloc for Counting {
    #[inline]
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        count(layout.size() as isize);
        match pages::size_of_block(layout) {
            Some(of) => pages::take(of, layout.size()),
            // SAFETY: as the caller promises.
            None => unsafe { System.alloc(layout) },
        }
    }

    #[inline]
    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        count(layout.size() as isize);
        let Some(of) = pages::size_of_block(layout) else {
            // SAFETY: as the caller promises.
            return unsafe { System.alloc_zeroed(layout) };
        };
        let at = pages::take(of, layout.size());
        if !at.is_null() {
            // SAFETY: the block has so many bytes, and is the caller's.
            unsafe { at.write_bytes(0, layout.size()) };
        }
        at
    }

    #[inline]
    unsafe fn dealloc(&self, at: *mut u8, layout: Layout) {
        count(-(layout.size() as isize));
        match pages::size_of_block(layout) {
            // SAFETY: as the caller promises, it is from there.
            Some(of) => unsafe { pages::give(at, of, layout.size()) },
            // SAFETY: as the caller promises.
            None => unsafe { System.dealloc(at, layout) },
        }
    }

    #[inline]
    unsafe fn realloc(&self, at: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        // SAFETY: as the caller promises, a layout can have this size.
        let next = unsafe { Layout::from_size_align_unchecked(size, layout.align()) };
        let [was, now] = [layout, next].map(pages::size_of_block);
        // SAFETY: as the caller promises. Where the block is another, both have the bytes that are copied, and they are two.
        unsafe {
            if was == now {
                count(size as isize - layout.size() as isize);
                let Some(of) = was else {
                    return System.realloc(at, layout, size);
                };
                pages::resize(at, of, [layout.size(), size]);
                return at;
            }
            let new = self.alloc(next);
            if !new.is_null() {
                at.copy_to_nonoverlapping(new, layout.size().min(size));
                self.dealloc(at, layout);
            }
            new
        }
    }
}
