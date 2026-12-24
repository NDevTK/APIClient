//! core/image/image_host.h's functions for an engine that is native code: a fixture binary, whose engine is no guest of a host. The
//! shipped engine asks the same edge through its imports.

use std::sync::{Mutex, MutexGuard};

use apiclient_images::edge::{Answer, Edge};

static EDGE: Mutex<Edge> = Mutex::new(Edge::new());

fn edge() -> MutexGuard<'static, Edge> {
    EDGE.lock().expect("a panic ends the process")
}

/// # Safety
/// `at` is the start of `n` bytes that nothing writes during the call, or `n` is 0.
unsafe fn read<'a>(at: *const u8, n: usize) -> &'a [u8] {
    if n == 0 {
        return &[];
    }
    // SAFETY: the caller's.
    unsafe { std::slice::from_raw_parts(at, n) }
}

/// # Safety
/// `at` is the start of `n` bytes that nothing else reads or writes during the call, or `n` is 0.
unsafe fn write<'a>(at: *mut u8, n: usize) -> &'a mut [u8] {
    if n == 0 {
        return &mut [];
    }
    // SAFETY: the caller's.
    unsafe { std::slice::from_raw_parts_mut(at, n) }
}

/// # Safety
/// As image_host.h states of its arguments.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn image_host_start(bytes: *const u8, n: usize, first_frame: u32) -> u32 {
    // SAFETY: the engine's, which waits for the call.
    let bytes = unsafe { read(bytes, n) };
    edge().start(bytes, first_frame != 0)
}

/// # Safety
/// As image_host.h states of its arguments.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn image_host_step(
    decode: u32,
    work: u32,
    rgba: *mut u8,
    len: usize,
    out: *mut Answer,
) {
    // SAFETY: the engine's, which waits for the call.
    let rgba = unsafe { write(rgba, len) };
    let answer = edge().step(decode, work, rgba);
    // SAFETY: an ImageHostStep of the engine's, five words.
    unsafe { out.write(answer) };
}

/// # Safety
/// As image_host.h states of its arguments.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn image_host_profile(icc: *const u8, n: usize, samples: u32) -> u32 {
    // SAFETY: the engine's, which waits for the call.
    let icc = unsafe { read(icc, n) };
    edge().profile(icc, samples)
}

/// # Safety
/// As image_host.h states of its arguments.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn image_host_convert(profile: u32, rgba: *mut u8, len: usize) {
    // SAFETY: the engine's, which waits for the call.
    let rgba = unsafe { write(rgba, len) };
    edge().convert(profile, rgba);
}

#[unsafe(no_mangle)]
pub extern "C" fn image_host_end(number: u32) {
    edge().end(number);
}
