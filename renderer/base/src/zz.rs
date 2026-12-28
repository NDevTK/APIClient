use std::sync::atomic::{AtomicU8, AtomicUsize, Ordering};
#[used]
pub static ZZBUF: [AtomicU8; 64 << 20] = [const { AtomicU8::new(0) }; 64 << 20];
pub static ZZLEN: AtomicUsize = AtomicUsize::new(0);
pub fn say(text: &str) {
    let at = ZZLEN.fetch_add(text.len() + 1, Ordering::Relaxed);
    if at + text.len() + 1 < ZZBUF.len() {
        for (i, b) in text.bytes().enumerate() {
            ZZBUF[at + i].store(b, Ordering::Relaxed);
        }
        ZZBUF[at + text.len()].store(b'\n', Ordering::Relaxed);
    }
}
pub fn now() -> f64 {
    static BEGAN: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
    BEGAN
        .get_or_init(std::time::Instant::now)
        .elapsed()
        .as_secs_f64()
        * 1000.0
}

#[repr(C)]
struct Ts {
    s: i64,
    n: i64,
}
unsafe extern "C" {
    fn clock_gettime(clock: i32, to: *mut Ts) -> i32;
}
/// Processor time of this thread in ms.
pub fn cpu() -> f64 {
    let mut ts = Ts { s: 0, n: 0 };
    unsafe { clock_gettime(3, &mut ts) };
    ts.s as f64 * 1000.0 + ts.n as f64 / 1e6
}
pub static NOTES: std::sync::Mutex<[f64; 80]> = std::sync::Mutex::new([0.0; 80]);
pub fn add(at: usize, by: f64) {
    NOTES.lock().unwrap()[at] += by;
}
pub fn take(at: usize) -> f64 {
    std::mem::take(&mut NOTES.lock().unwrap()[at])
}
