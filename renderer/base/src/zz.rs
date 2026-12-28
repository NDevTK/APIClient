//! Counts for one measurement, never to land.
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
#[used]
pub static ZZCOUNTS: [AtomicU64; 32768] = [const { AtomicU64::new(0) }; 32768];
#[inline(always)]
pub fn n(at: usize) {
    ZZCOUNTS[at].fetch_add(1, Relaxed);
}
thread_local! {
    static SITES: std::cell::RefCell<std::collections::HashMap<usize, Vec<u32>>> = std::cell::RefCell::default();
}
/// How many shapes the site has met with this one, up to 9, and how many ago it met this: 0 for a new one.
pub fn shapes(site: usize, shape: u32) -> (usize, usize) {
    SITES.with(|of| {
        let mut of = of.borrow_mut();
        let all = of.entry(site).or_default();
        let at = all.iter().position(|s| *s == shape);
        if let Some(at) = at {
            all.remove(at);
        }
        all.insert(0, shape);
        all.truncate(9);
        (all.len(), at.map_or(0, |at| at + 1))
    })
}
#[used]
pub static ZZNAMES: [std::sync::atomic::AtomicU8; 1 << 17] = [const { std::sync::atomic::AtomicU8::new(0) }; 1 << 17];
pub fn names(all: &str) {
    for (at, b) in all.bytes().take(ZZNAMES.len() - 1).enumerate() {
        ZZNAMES[at].store(b, Relaxed);
    }
}
#[used]
pub static ZZCODES: [std::sync::atomic::AtomicU32; 1 << 18] = [const { std::sync::atomic::AtomicU32::new(0) }; 1 << 18];
#[used]
pub static ZZWHERE: [std::sync::atomic::AtomicU32; 4 << 18] = [const { std::sync::atomic::AtomicU32::new(0) }; 4 << 18];
/// A call of the code of this number, whose text is in the source of the number from here to there.
#[inline(always)]
pub fn code(id: u32, at: impl FnOnce() -> (u32, u32, u32)) {
    let id = id as usize & ((1 << 18) - 1);
    if ZZCODES[id].fetch_add(1, Relaxed) == 0 {
        let (source, from, to) = at();
        ZZWHERE[id * 4].store(source + 1, Relaxed);
        ZZWHERE[id * 4 + 1].store(from, Relaxed);
        ZZWHERE[id * 4 + 2].store(to, Relaxed);
    }
}
