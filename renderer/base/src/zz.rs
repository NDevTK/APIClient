use std::sync::atomic::{AtomicU8, AtomicUsize, Ordering};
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
