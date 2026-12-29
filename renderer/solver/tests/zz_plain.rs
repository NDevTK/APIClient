include!("zz_shared.inc");
struct Plain;
thread_local!(static N: std::cell::Cell<u64> = const { std::cell::Cell::new(0) });
// SAFETY: the system's own.
unsafe impl std::alloc::GlobalAlloc for Plain {
    unsafe fn alloc(&self, l: std::alloc::Layout) -> *mut u8 {
        N.set(N.get() + 1);
        unsafe { std::alloc::System.alloc(l) }
    }
    unsafe fn alloc_zeroed(&self, l: std::alloc::Layout) -> *mut u8 {
        N.set(N.get() + 1);
        unsafe { std::alloc::System.alloc_zeroed(l) }
    }
    unsafe fn dealloc(&self, p: *mut u8, l: std::alloc::Layout) {
        unsafe { std::alloc::System.dealloc(p, l) }
    }
    unsafe fn realloc(&self, p: *mut u8, l: std::alloc::Layout, n: usize) -> *mut u8 {
        N.set(N.get() + 1);
        unsafe { std::alloc::System.realloc(p, l, n) }
    }
}
#[global_allocator]
static MEMORY: Plain = Plain;
#[test]
fn system() {
    run("system")
}
