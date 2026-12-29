//! What a call of the system's allocator costs beside lists by size.
use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;
use std::ptr::null_mut;
use std::time::Instant;

const SIZES: &[(usize, u64)] = &[
    (16, 5956152),
    (32, 2603871),
    (48, 836028),
    (64, 1811251),
    (80, 526669),
    (96, 896614),
    (112, 411730),
    (128, 742662),
    (144, 73252),
    (160, 263448),
    (176, 105514),
    (192, 195470),
    (208, 16742),
    (224, 74721),
    (240, 8472),
    (256, 23434),
    (272, 27532),
    (288, 96082),
    (304, 6405),
    (320, 49924),
    (336, 4432),
    (352, 111936),
    (368, 8468),
    (384, 18532),
    (400, 1474),
    (416, 37195),
    (432, 30342),
    (448, 7576),
    (464, 5410),
    (480, 11625),
    (496, 3356),
    (512, 19514),
    (1024, 432302),
    (2048, 232840),
    (4096, 21831),
    (8192, 5935),
    (16384, 2737),
    (32768, 10802),
    (65536, 1707),
    (131072, 697),
    (262144, 213),
];

fn next(x: &mut u64) -> u64 {
    *x ^= *x << 13;
    *x ^= *x >> 7;
    *x ^= *x << 17;
    *x
}

struct Own;
const CLASSES: usize = 32 + 24;
thread_local!(static LISTS: [Cell<*mut u8>; CLASSES] = const { [const { Cell::new(null_mut()) }; CLASSES] });

/// The class of a size and how large its blocks are.
#[inline]
fn class(size: usize) -> Option<(usize, usize)> {
    match size {
        0..=512 => {
            let at = size.saturating_sub(1) / 16;
            Some((at, (at + 1) * 16))
        }
        513..=32768 => {
            let power = (usize::BITS - 1 - (size - 1).leading_zeros()) as usize;
            let step = ((size - 1) >> (power - 2)) & 3;
            Some((32 + (power - 9) * 4 + step, (5 + step) << (power - 2)))
        }
        _ => None,
    }
}

#[cold]
#[inline(never)]
unsafe fn refill(list: &Cell<*mut u8>, size: usize) -> *mut u8 {
    let chunk = (size * 8).max(65536);
    let all = unsafe { System.alloc(Layout::from_size_align(chunk, 16).unwrap()) };
    let count = chunk / size;
    for i in 1..count {
        let at = unsafe { all.add(i * size) };
        let next = if i + 1 < count {
            unsafe { at.add(size) }
        } else {
            null_mut()
        };
        unsafe { at.cast::<*mut u8>().write(next) };
    }
    list.set(unsafe { all.add(size) });
    all
}

unsafe impl GlobalAlloc for Own {
    #[inline]
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let Some((class, size)) = class(layout.size()).filter(|_| layout.align() <= 16) else {
            return unsafe { System.alloc(layout) };
        };
        LISTS.with(|lists| {
            let list = &lists[class];
            let at = list.get();
            if at.is_null() {
                return unsafe { refill(list, size) };
            }
            list.set(unsafe { at.cast::<*mut u8>().read() });
            at
        })
    }

    #[inline]
    unsafe fn dealloc(&self, at: *mut u8, layout: Layout) {
        let Some((class, _)) = class(layout.size()).filter(|_| layout.align() <= 16) else {
            return unsafe { System.dealloc(at, layout) };
        };
        LISTS.with(|lists| {
            unsafe { at.cast::<*mut u8>().write(lists[class].get()) };
            lists[class].set(at);
        });
    }

    #[inline]
    unsafe fn realloc(&self, at: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        let (was, now) = (class(layout.size()), class(size));
        if layout.align() <= 16 && was.is_none() && now.is_none() {
            return unsafe { System.realloc(at, layout, size) };
        }
        if layout.align() <= 16 && was == now {
            return at;
        }
        let new = unsafe { self.alloc(Layout::from_size_align(size, layout.align()).unwrap()) };
        unsafe { std::ptr::copy_nonoverlapping(at, new, layout.size().min(size)) };
        unsafe { self.dealloc(at, layout) };
        new
    }
}

fn layout(size: usize) -> Layout {
    Layout::from_size_align(size, 8).unwrap()
}

/// Nanoseconds for each block taken and given back: `long` of 100 stand till another takes their place among 150,000, the others go soon.
fn pairs(of: &impl GlobalAlloc, long: u64) -> f64 {
    let total: u64 = SIZES.iter().map(|size| size.1).sum();
    let mut x = 88172645463325252;
    let sizes: Vec<usize> = (0..1 << 16)
        .map(|_| {
            let mut at = next(&mut x) % total;
            let found = SIZES.iter().find(|(_, count)| {
                let is_it = at < *count;
                at = at.saturating_sub(*count);
                is_it
            });
            found.unwrap().0
        })
        .collect();
    let mut held = vec![(null_mut::<u8>(), 0usize); 150_000];
    let mut soon = [(null_mut::<u8>(), 0usize); 8];
    let give = |of: &_, (at, size): (*mut u8, usize)| {
        if !at.is_null() {
            unsafe { GlobalAlloc::dealloc(of, at, layout(size)) };
        }
    };
    let mut run = |count: usize| {
        for i in 0..count {
            let size = sizes[i & 0xFFFF];
            let at = unsafe { of.alloc(layout(size)) };
            unsafe { at.write(1) };
            let r = next(&mut x);
            let slot = match r % 100 < long {
                true => &mut held[(r >> 8) as usize % 150_000],
                false => &mut soon[(r >> 8) as usize % 8],
            };
            give(of, std::mem::replace(slot, (at, size)));
        }
    };
    run(2_000_000);
    let begun = Instant::now();
    run(4_000_000);
    let took = begun.elapsed().as_nanos() as f64 / 4e6;
    held.iter().chain(&soon).for_each(|own| give(of, *own));
    took
}

/// Nanoseconds for each growth of a list from 16 bytes to 1024.
fn growths(of: &impl GlobalAlloc) -> f64 {
    let begun = Instant::now();
    for _ in 0..500_000 {
        let mut size = 16;
        let mut at = std::hint::black_box(unsafe { of.alloc(layout(size)) });
        while size < 1024 {
            at = std::hint::black_box(unsafe { of.realloc(at, layout(size), size * 2) });
            size *= 2;
        }
        unsafe { of.dealloc(at, layout(size)) };
    }
    begun.elapsed().as_nanos() as f64 / 3e6
}

#[test]
fn what_an_allocator_costs() {
    let begun = Instant::now();
    let mut x = 1;
    let sum = (0..200_000_000).fold(0u64, |sum, _| sum ^ next(&mut x));
    let base = begun.elapsed().as_nanos() as f64 / 2e8;
    let mut says = format!("a step of the generator {base:.3} ns ({sum:x})\n");
    for turn in 0..3 {
        for long in [2, 15, 50] {
            let [system, own] = [pairs(&System, long), pairs(&Own, long)];
            says += &format!(
                "turn {turn}, {long} of 100 long: system {system:.1} ns a pair, own {own:.1}\n"
            );
        }
        says += &format!(
            "a growth: system {:.1} ns, own {:.1}\n",
            growths(&System),
            growths(&Own)
        );
    }
    panic!("{says}");
}
