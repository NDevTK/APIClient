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
pub static NOTES: std::sync::Mutex<[f64; 32]> = std::sync::Mutex::new([0.0; 32]);
pub fn add(at: usize, by: f64) {
    NOTES.lock().unwrap()[at] += by;
}
pub fn take(at: usize) -> f64 {
    std::mem::take(&mut NOTES.lock().unwrap()[at])
}

pub fn tsc() -> u64 {
    #[cfg(target_arch = "x86_64")]
    return unsafe { core::arch::x86_64::_rdtsc() };
    #[cfg(not(target_arch = "x86_64"))]
    0
}
static OPS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
static IN: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
static RUNS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
static SAID: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
pub struct Runs(pub u64);
impl Drop for Runs {
    fn drop(&mut self) {
        IN.fetch_add(tsc() - self.0, Ordering::Relaxed);
        RUNS.fetch_add(1, Ordering::Relaxed);
    }
}
pub fn ops(by: u64) {
    let all = OPS.fetch_add(by, Ordering::Relaxed) + by;
    if all - SAID.load(Ordering::Relaxed) > 1 << 18 {
        SAID.store(all, Ordering::Relaxed);
        say(&format!(
            "O at {:.0} ops {all} ticks {} runs {} cpu {:.0}",
            now(),
            IN.load(Ordering::Relaxed),
            RUNS.load(Ordering::Relaxed),
            cpu()
        ));
    }
}
