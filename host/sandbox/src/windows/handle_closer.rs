//! Closing the handles system DLLs opened while the program started, as
//! sandbox/win/src/handle_closer_agent.cc at Chromium 159.0.8154.112 does: such a handle keeps the access the
//! initial token had, which the final token would be refused.

use windows_sys::Wdk::Foundation::{
    NtQueryObject, OBJECT_INFORMATION_CLASS, ObjectTypeInformation,
};
use windows_sys::Wdk::System::Threading::NtQueryInformationProcess;
use windows_sys::Win32::Foundation::{
    CloseHandle, DuplicateHandle, HANDLE, HANDLE_FLAG_PROTECT_FROM_CLOSE, SetHandleInformation,
    UNICODE_STRING,
};
use windows_sys::Win32::System::Threading::{
    CreateEventW, GetCurrentProcess, GetCurrentProcessorNumber, GetCurrentThread,
    GetProcessHandleCount, SetThreadAffinityMask,
};

use super::last_error;
use super::policy::KernelObject;

/// ntddk.h's ProcessHandleTable: the process's handle values, each a u32.
const PROCESS_HANDLE_TABLE: i32 = 58;
/// ntifs.h's ObjectNameInformation, which windows-sys does not declare.
const OBJECT_NAME: OBJECT_INFORMATION_CLASS = 1;

impl KernelObject {
    fn type_name(self) -> &'static str {
        match self {
            KernelObject::DeviceApi | KernelObject::KsecDd => "File",
            KernelObject::WindowsShellGlobalCounters => "Section",
        }
    }

    /// Whether `path` names the object: a device whole, the section in whichever session's namespace.
    fn named_by(self, path: &str) -> bool {
        match self {
            KernelObject::DeviceApi => path == r"\Device\DeviceApi",
            KernelObject::KsecDd => path == r"\Device\KsecDD",
            KernelObject::WindowsShellGlobalCounters => {
                path.ends_with(r"\windows_shell_global_counters")
            }
        }
    }
}

/// The name or the type name NtQueryObject answers for `h`: the UNICODE_STRING either class's struct starts with.
/// None where the object answers none.
fn object_string(h: HANDLE, class: OBJECT_INFORMATION_CLASS) -> Option<String> {
    // 64 KiB, a UNICODE_STRING's longest text, and the struct before it.
    let mut buf = vec![0u64; (1 << 13) + 32];
    let mut n = 0u32;
    // SAFETY: `buf` is writable for its byte length and 8-aligned.
    let status = unsafe {
        NtQueryObject(
            h,
            class,
            buf.as_mut_ptr().cast(),
            size_of_val(buf.as_slice()) as u32,
            &mut n,
        )
    };
    if status < 0 {
        return None;
    }
    // SAFETY: the call succeeded, so the struct is at the start of `buf` and its text inside it.
    let s = unsafe { &*(buf.as_ptr() as *const UNICODE_STRING) };
    if s.Buffer.is_null() {
        return None;
    }
    // SAFETY: as above; Length is in bytes.
    let text = unsafe { std::slice::from_raw_parts(s.Buffer, usize::from(s.Length) / 2) };
    Some(String::from_utf16_lossy(text))
}

/// This process's handles to `objects`, each with the object it names. Only a handle of an object's type has its
/// name asked for.
fn handles_to(objects: &[KernelObject]) -> Vec<(HANDLE, KernelObject)> {
    let mut count = 0u32;
    // SAFETY: the pseudo-handle of this process and a writable count.
    let r = unsafe { GetProcessHandleCount(GetCurrentProcess(), &mut count) };
    assert!(r != 0, "GetProcessHandleCount failed: {}", last_error());
    // CloseHandles' margin over the count, which another thread may have outgrown.
    let mut table = vec![0u32; count as usize + 1000];
    let mut n = 0u32;
    // SAFETY: `table` is writable for its byte length.
    let status = unsafe {
        NtQueryInformationProcess(
            GetCurrentProcess(),
            PROCESS_HANDLE_TABLE,
            table.as_mut_ptr().cast(),
            size_of_val(table.as_slice()) as u32,
            &mut n,
        )
    };
    assert!(
        status >= 0,
        "listing this process's handles failed: NTSTATUS {status:#x}"
    );
    table.truncate(n as usize / size_of::<u32>());
    table
        .into_iter()
        .filter_map(|value| {
            let h = value as usize as HANDLE;
            let kind = object_string(h, ObjectTypeInformation)?;
            if !objects.iter().any(|o| o.type_name() == kind) {
                return None;
            }
            let path = object_string(h, OBJECT_NAME)?;
            objects
                .iter()
                .find(|o| o.type_name() == kind && o.named_by(&path))
                .map(|&o| (h, o))
        })
        .collect()
}

/// Closes this process's handles to `objects`.
pub(super) fn close(objects: &[KernelObject]) {
    if objects.is_empty() {
        return;
    }
    for (h, object) in handles_to(objects) {
        // SAFETY: a handle of this process's table whose value only the system DLL that opened it keeps.
        let closed = unsafe {
            SetHandleInformation(h, HANDLE_FLAG_PROTECT_FROM_CLOSE, 0) != 0 && CloseHandle(h) != 0
        };
        assert!(
            closed,
            "closing a handle to {object:?} failed: {}",
            last_error()
        );
        if object.type_name() == "File" {
            stuff(h);
        }
    }
    let left: Vec<KernelObject> = handles_to(objects).into_iter().map(|(_, o)| o).collect();
    assert!(
        left.is_empty(),
        "the lockdown closes every handle to {objects:?}, and {left:?} stay open"
    );
}

/// AttemptToStuffHandleSlot: an event that grants nothing takes the closed handle's value, so the DLL that keeps the
/// value reaches no object opened later. The kernel reuses a freed value from the free list of the processor that
/// freed it, so each processor's is asked. It is an attempt: another thread may take the value first.
fn stuff(closed: HANDLE) {
    // SAFETY: an unnamed auto-reset event, closed below.
    let dummy = unsafe { CreateEventW(std::ptr::null(), 0, 0, std::ptr::null()) };
    assert!(!dummy.is_null(), "CreateEventW failed: {}", last_error());
    // SAFETY: no arguments.
    let first = unsafe { GetCurrentProcessorNumber() } % usize::BITS;
    // SAFETY: this thread's pseudo-handle and the processor it runs on.
    let mask = unsafe { SetThreadAffinityMask(GetCurrentThread(), 1 << first) };
    assert!(mask != 0, "SetThreadAffinityMask failed: {}", last_error());
    let mut spare: Vec<HANDLE> = vec![dummy];
    'processors: for i in 0..usize::BITS {
        let processor = 1usize << ((first + i) % usize::BITS);
        if mask & processor == 0 {
            continue;
        }
        // SAFETY: as above, a processor this thread may run on.
        unsafe { SetThreadAffinityMask(GetCurrentThread(), processor) };
        for _ in 0..16 {
            let mut dup: HANDLE = std::ptr::null_mut();
            // SAFETY: this process's own event, duplicated in it with no access.
            let r = unsafe {
                DuplicateHandle(
                    GetCurrentProcess(),
                    dummy,
                    GetCurrentProcess(),
                    &mut dup,
                    0,
                    0,
                    0,
                )
            };
            assert!(r != 0, "duplicating an event failed: {}", last_error());
            if dup == closed {
                break 'processors;
            }
            spare.push(dup);
            if dup as usize > closed as usize {
                break;
            }
        }
    }
    // SAFETY: the affinity this thread had.
    unsafe { SetThreadAffinityMask(GetCurrentThread(), mask) };
    for h in spare {
        // SAFETY: a handle this function made.
        unsafe { CloseHandle(h) };
    }
}

/// How many of this process's handles name each object a role closes, in policy.rs's order: the sandbox probe's
/// reading.
#[cfg(feature = "probe")]
pub(crate) fn open_objects() -> [usize; 3] {
    let all = [
        KernelObject::DeviceApi,
        KernelObject::KsecDd,
        KernelObject::WindowsShellGlobalCounters,
    ];
    let open = handles_to(&all);
    all.map(|o| open.iter().filter(|&&(_, p)| p == o).count())
}
