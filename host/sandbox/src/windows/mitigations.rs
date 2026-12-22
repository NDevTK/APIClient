//! Process mitigation policies, as sandbox/win/src/process_mitigations.cc at Chromium 159.0.8154.112 applies them:
//! the ones a program is created under (policy.rs), kept to those this system knows, and the ones the program puts
//! on itself once it holds its final token.

use windows_sys::Win32::System::LibraryLoader::{
    LOAD_LIBRARY_SEARCH_SYSTEM32, LOAD_LIBRARY_SEARCH_USER_DIRS, SetDefaultDllDirectories,
};
use windows_sys::Win32::System::Threading::{
    GetCurrentProcess, GetProcessMitigationPolicy, PROCESS_MITIGATION_POLICY,
    ProcessDynamicCodePolicy, ProcessMitigationOptionsMask, ProcessSignaturePolicy,
    ProcessStrictHandleCheckPolicy, SetProcessMitigationPolicy,
};

use super::last_error;

/// GetSupportedMitigations: `flags` without those this system does not know, which process creation refuses.
pub(super) fn supported(flags: [u64; 2]) -> [u64; 2] {
    let mut mask = [0u64; 2];
    // SAFETY: a writable buffer of the size passed; Windows 10 1703 and later answer two words.
    let r = unsafe {
        GetProcessMitigationPolicy(
            GetCurrentProcess(),
            ProcessMitigationOptionsMask,
            mask.as_mut_ptr().cast(),
            size_of_val(&mask),
        )
    };
    assert!(
        r != 0,
        "ProcessMitigationOptionsMask is unreadable: {}",
        last_error()
    );
    [flags[0] & mask[0], flags[1] & mask[1]]
}

/// SetProcessMitigationPolicy of a policy whose struct is one flags word (winnt.h's PROCESS_MITIGATION_*_POLICY).
fn set(policy: PROCESS_MITIGATION_POLICY, flags: u32, what: &str) {
    // SAFETY: a live flags word of the size passed.
    let r =
        unsafe { SetProcessMitigationPolicy(policy, (&raw const flags).cast(), size_of::<u32>()) };
    assert!(r != 0, "{what} failed: {}", last_error());
}

/// sandbox_win.cc's post-startup mitigations of every role: a DLL is found in System32 alone (and in directories
/// the program adds, of which it adds none), a use of an invalid handle raises an exception, and no image
/// Microsoft did not sign is mapped. The lockdown's last step, as in TargetServicesBase::LowerToken: the handle
/// closer closes handles it did not open.
pub(super) fn lock_down() {
    // SAFETY: a flags word.
    let r = unsafe {
        SetDefaultDllDirectories(LOAD_LIBRARY_SEARCH_SYSTEM32 | LOAD_LIBRARY_SEARCH_USER_DIRS)
    };
    assert!(r != 0, "SetDefaultDllDirectories failed: {}", last_error());
    // RaiseExceptionOnInvalidHandleReference and HandleExceptionsPermanentlyEnabled.
    set(
        ProcessStrictHandleCheckPolicy,
        0b11,
        "checking handles strictly",
    );
    // MicrosoftSignedOnly.
    set(
        ProcessSignaturePolicy,
        0b1,
        "refusing images Microsoft did not sign",
    );
}

/// MITIGATION_DYNAMIC_CODE_DISABLE (Arbitrary Code Guard): no executable memory is mapped or made from here on, so
/// it follows the engine's own module.
pub(super) fn prohibit_dynamic_code() {
    set(ProcessDynamicCodePolicy, 0b1, "prohibiting dynamic code");
}
