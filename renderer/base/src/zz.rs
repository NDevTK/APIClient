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

pub static TOTALS: std::sync::Mutex<[f64; 24]> = std::sync::Mutex::new([0.0; 24]);
thread_local! {
    static STACK: std::cell::RefCell<(Vec<usize>, f64)> = const { std::cell::RefCell::new((Vec::new(), 0.0)) };
}
/// The time from now on until it is dropped is of this kind, but for that of those within.
pub struct Scope;
fn turn(change: impl FnOnce(&mut Vec<usize>)) {
    STACK.with(|of| {
        let (stack, last) = &mut *of.borrow_mut();
        let c = cpu();
        TOTALS.lock().unwrap()[stack.last().copied().unwrap_or(15)] += c - *last;
        *last = c;
        let t = tsc();
        SCRIPT.with(|of| {
            let (sum, since) = of.get();
            of.set((
                if stack.last() == Some(&0) {
                    sum + (t - since)
                } else {
                    sum
                },
                t,
            ));
        });
        change(stack);
    });
}
pub fn scope(kind: usize) -> Scope {
    turn(|stack| stack.push(kind));
    Scope
}
impl Drop for Scope {
    fn drop(&mut self) {
        turn(|stack| {
            stack.pop();
        });
    }
}
pub fn totals() {
    turn(|_| {});
    let t: Vec<String> = TOTALS
        .lock()
        .unwrap()
        .iter()
        .map(|t| format!("{t:.2}"))
        .collect();
    say(&format!("S at {:.0} totals {}", now(), t.join(" ")));
    let n: Vec<String> = (60..80).map(|at| format!("{:.1}", take(at))).collect();
    say(&format!("N at {:.0} {}", now(), n.join(" ")));
}

fn tsc() -> u64 {
    unsafe { core::arch::x86_64::_rdtsc() }
}
thread_local! {
    static SCRIPT: std::cell::Cell<(u64, u64)> = const { std::cell::Cell::new((0, 0)) };
    static IS_IN: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}
/// Ticks of the script alone so far, without those of scopes in it.
pub fn script() -> u64 {
    let is = STACK.with(|of| of.borrow().0.last() == Some(&0));
    let (sum, since) = SCRIPT.with(|of| of.get());
    if is { sum + (tsc() - since) } else { sum }
}
pub static TIMES: [std::sync::atomic::AtomicU64; 1 << 16] =
    [const { std::sync::atomic::AtomicU64::new(0) }; 1 << 16];
pub static TOLD: [std::sync::atomic::AtomicU64; 1 << 16] =
    [const { std::sync::atomic::AtomicU64::new(0) }; 1 << 16];
pub struct Member(usize, u64, bool);
pub fn member(number: usize) -> Member {
    let was = IS_IN.with(|of| of.replace(true));
    Member(number, script(), was)
}
impl Drop for Member {
    fn drop(&mut self) {
        IS_IN.with(|of| of.set(self.2));
        if !self.2 {
            TIMES[self.0].fetch_add(script() - self.1, Ordering::Relaxed);
        }
        TOLD[self.0].fetch_add(1, Ordering::Relaxed);
    }
}
/// The dearest since `is_new` was said last: the number of each, its count and its million ticks.
pub fn dearest(is_new: bool) -> Vec<(usize, u64, f64)> {
    let mut all: Vec<_> = (0..TIMES.len())
        .map(|at| {
            let take = |of: &std::sync::atomic::AtomicU64| match is_new {
                true => of.swap(0, Ordering::Relaxed),
                false => of.load(Ordering::Relaxed),
            };
            (at, take(&TOLD[at]), take(&TIMES[at]) as f64 / 1e6)
        })
        .filter(|of| of.1 > 0)
        .collect();
    all.sort_by(|a, b| b.2.total_cmp(&a.2));
    all
}

pub static OPS: [[std::sync::atomic::AtomicU64; 2]; 256] =
    [const { [const { std::sync::atomic::AtomicU64::new(0) }; 2] }; 256];
pub static OP_NAMES: [std::sync::OnceLock<String>; 256] =
    [const { std::sync::OnceLock::new() }; 256];
thread_local! { static LAST: std::cell::Cell<(usize, u64)> = const { std::cell::Cell::new((255, 0)) }; }
/// The instruction before is over, and this one begins; `None`: none does.
#[inline]
pub fn op<T: Copy + std::fmt::Debug>(op: Option<T>) {
    let t = tsc();
    let tag = op.map_or(255, |op| {
        let tag = unsafe { *(&raw const op).cast::<u8>() } as usize;
        OP_NAMES[tag].get_or_init(|| {
            let name = format!("{op:?}");
            name.split([' ', '(', '{']).next().unwrap_or("").to_owned()
        });
        tag
    });
    LAST.with(|of| {
        let (last, since) = of.replace((tag, t));
        OPS[last][0].fetch_add(1, Ordering::Relaxed);
        OPS[last][1].fetch_add(t - since, Ordering::Relaxed);
    });
}
pub fn ops() {
    let mut all: Vec<_> = (0..255)
        .map(|at| {
            (
                at,
                OPS[at][0].load(Ordering::Relaxed),
                OPS[at][1].load(Ordering::Relaxed),
            )
        })
        .filter(|of| of.1 > 0)
        .collect();
    all.sort_by_key(|of| std::cmp::Reverse(of.2));
    let text: Vec<String> = all
        .iter()
        .map(|(at, n, t)| {
            format!(
                "{}:{n}:{:.1}",
                OP_NAMES[*at].get().map_or("?", |n| n),
                *t as f64 / 1e6
            )
        })
        .collect();
    say(&format!("O at {:.0} {}", now(), text.join(" ")));
}

/// None of what lies before is an instruction's.
pub fn begins() {
    LAST.with(|of| of.set((255, tsc())));
}
