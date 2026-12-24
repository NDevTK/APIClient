//! What the compiler refuses (docs/renderer-design.md §2), each as a test that fails if it ever compiles.

/// A record holds no address.
/// ```compile_fail
/// renderer_heap::record! { struct Leak = 9 { flags: u16, count: u32, text: Box<u64>, } }
/// ```
struct ABoxInARecord;

/// ```compile_fail
/// renderer_heap::record! { struct Leak = 9 { flags: u16, count: u32, text: &'static u64, } }
/// ```
struct AReferenceInARecord;

/// Bytes nobody wrote would be parked with the record.
/// ```compile_fail
/// renderer_heap::record! { struct Gap = 9 { count: u32, value: renderer_heap::Value, } }
/// ```
struct Padding;

/// ```compile_fail
/// renderer_heap::record! { struct Pair = 9 { flags: u16, count: u32, } }
/// fn f(mem: &renderer_heap::Mem, r: renderer_heap::Ref<Pair>) { mem.get(r).count = 1; }
/// ```
struct AWriteWithoutEdit;

/// ```compile_fail
/// renderer_heap::record! { struct Pair = 9 { flags: u16, count: u32, } }
/// fn f(mem: &mut renderer_heap::Mem, r: renderer_heap::Ref<Pair>) -> u32 {
///     let kept = mem.get(r);
///     mem.edit(r).count = 1;
///     kept.count
/// }
/// ```
struct APointerKeptPastAWrite;

/// ```compile_fail
/// fn step(mem: &mut renderer_heap::Mem, stack: &mut renderer_heap::Stack) { mem.collect(); }
/// ```
struct ATraceInsideAStep;

/// What the refused lines above are made of does compile.
/// ```
/// renderer_heap::record! { struct Pair = 9 { flags: u16, count: u32, value: renderer_heap::Value, } }
/// fn f(mem: &mut renderer_heap::Mem, r: renderer_heap::Ref<Pair>) -> u32 {
///     mem.edit(r).count = 1;
///     mem.get(r).count
/// }
/// ```
struct Control;
