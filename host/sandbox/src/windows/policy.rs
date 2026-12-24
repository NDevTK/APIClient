//! What each role's sandbox grants on Windows, in one table, as sandbox/policy/win/sandbox_win.cc's
//! GenerateConfigForSandboxedProcess at Chromium 159.0.8154.112 configures the process that does the same job: a
//! renderer for the engine and the chrome, the network service for the network role. The spawner applies the
//! tokens, the creation mitigations and the memory limit (spawn.rs); the program applies the rest to itself in
//! its lockdown and its seal (mod.rs).

use windows_sys::Win32::Security::{WELL_KNOWN_SID_TYPE, WinUntrustedLabelSid};

use crate::Role;

/// Chromium's token levels (sandbox/win/src/restricted_token_utils.cc) this backend makes.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum TokenLevel {
    /// USER_UNPROTECTED: this process's token unchanged. The network role's, whose AppContainer bounds it.
    Unprotected,
    /// USER_RESTRICTED_SAME_ACCESS: nothing removed, and access checked a second time against the user and
    /// every group, so it grants what this process's token grants.
    RestrictedSameAccess,
    /// USER_LOCKDOWN: every privilege removed, the user and every group deny-only, and the second check
    /// against the NULL SID alone, which no object grants.
    Lockdown,
}

/// The kernel objects of handle_closer.h, whose handles system DLLs open while a program starts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum KernelObject {
    /// `\Device\DeviceApi`, the configuration manager's device.
    DeviceApi,
    /// `\Device\KsecDD`, the kernel security support provider's device.
    KsecDd,
    /// The section `windows_shell_global_counters`, which the session's processes share.
    WindowsShellGlobalCounters,
}

pub(super) struct Policy {
    /// The token the main thread impersonates while the program starts.
    pub(super) initial_token: TokenLevel,
    /// The program's primary token, which every thread holds after the lockdown.
    pub(super) final_token: TokenLevel,
    /// The integrity label the lockdown gives the program's token (SetDelayedIntegrityLevel), which starts low; None
    /// leaves it there.
    pub(super) delayed_integrity: Option<WELL_KNOWN_SID_TYPE>,
    /// Whether the objects the program makes grant its logon session nothing (SetLockdownDefaultDacl).
    pub(super) lockdown_default_dacl: bool,
    /// The objects whose handles the lockdown closes (AddKernelObjectToClose).
    pub(super) close: &'static [KernelObject],
    /// The two words of PROC_THREAD_ATTRIBUTE_MITIGATION_POLICY the program is created under.
    pub(super) creation: [u64; 2],
    /// The bytes the program may commit, which its job holds it to (GetJobMemoryLimit).
    pub(super) process_memory: u64,
}

// winbase.h's PROCESS_CREATION_MITIGATION_POLICY_* flags of every role, named as process_mitigations.cc names
// them. DEP and SEHOP, the rest of sandbox_win.cc's list, have no 64-bit flag.
const HEAP_TERMINATE: u64 = 1 << 12;
const BOTTOM_UP_ASLR: u64 = 1 << 16;
const HIGH_ENTROPY_ASLR: u64 = 1 << 20;
const EXTENSION_POINT_DISABLE: u64 = 1 << 32;
const NONSYSTEM_FONT_DISABLE: u64 = 1 << 48;
const IMAGE_LOAD_NO_REMOTE: u64 = 1 << 52;
const IMAGE_LOAD_NO_LOW_LABEL: u64 = 1 << 56;
const CREATION: u64 = HEAP_TERMINATE
    | BOTTOM_UP_ASLR
    | HIGH_ENTROPY_ASLR
    | EXTENSION_POINT_DISABLE
    | NONSYSTEM_FONT_DISABLE
    | IMAGE_LOAD_NO_REMOTE
    | IMAGE_LOAD_NO_LOW_LABEL;

/// No win32k system call, so no USER or GDI code runs, as Chromium locks down its renderers. Every role: the
/// chrome rasterizes into pixels the zone presents, so it reaches no desktop.
pub(super) const WIN32K_DISABLE: u64 = 1 << 28;

/// No image Microsoft did not sign, from the first DLL the loader maps: PreSpawnChild
/// (chrome/browser/chrome_content_browser_client.cc) sets it for a renderer. The host's binaries link the static C
/// runtime (host/.cargo/config.toml) and import system DLLs alone, so none of ours is refused by it.
const FORCE_MS_SIGNED_BINS: u64 = 1 << 44;

// winbase.h's PROCESS_CREATION_MITIGATION_POLICY2_* flags of every role.
/// Named residual. Not covered: hardware shadow stacks (CET). An executable has them where its header says
/// CETCOMPAT, which rustc does not ask of the linker, so no host process does; the engine's cannot, since wasmtime
/// resumes a trap by setting the stack pointer (wasmtime-internal-unwinder's resume_to_exception_handler), which
/// leaves the shadow stack behind. Next diff builds: /CETCOMPAT on both binaries, with
/// POLICY2_CET_USER_SHADOW_STACKS_ALWAYS_OFF for the engine and the chrome, as a jitting renderer's
/// MITIGATION_CET_DISABLED. Absence shows as: ProcessUserShadowStackPolicy reading 0 in the network process on a
/// processor that has shadow stacks.
const RESTRICT_INDIRECT_BRANCH_PREDICTION: u64 = 1 << 16;
const FSCTL_DISABLED: u64 = 1 << 56;
const CREATION2: u64 = RESTRICT_INDIRECT_BRANCH_PREDICTION | FSCTL_DISABLED;

/// The loader maps a clean main image where the import table was tampered with; PreSpawnChild sets it beside
/// FORCE_MS_SIGNED_BINS, so that an injected unsigned import does not end the process at its start.
const MODULE_TAMPERING_PROTECTION: u64 = 1 << 12;

const GIB: u64 = 1 << 30;

/// Named residual. Not covered: kWinSboxZeroAppShim (sandbox/policy/features.cc), on by default for a renderer,
/// whose spawner clears the application compatibility data in the suspended program's PEB
/// (ApplyZeroAppShimToSuspendedProcess), so apphelp.dll applies no shim. Next diff builds: that write for the engine
/// and the chrome. Absence shows as: apphelp.dll among an engine process's modules on a machine whose compatibility
/// database names the host's binary.
pub(super) fn of(role: Role) -> Policy {
    match role {
        // AddDefaultConfigForSandboxedProcess and the kRenderer arms; the chrome is an engine instance over the
        // host's own document. CSRSS's port stays open, as in Chrome: kEnableCsrssLockdown is
        // FEATURE_DISABLED_BY_DEFAULT (sandbox/policy/features.cc).
        Role::Engine | Role::Chrome | Role::Renderer => Policy {
            initial_token: TokenLevel::RestrictedSameAccess,
            final_token: TokenLevel::Lockdown,
            delayed_integrity: Some(WinUntrustedLabelSid),
            lockdown_default_dacl: true,
            close: &[
                KernelObject::DeviceApi,
                KernelObject::KsecDd,
                KernelObject::WindowsShellGlobalCounters,
            ],
            creation: [
                CREATION | WIN32K_DISABLE | FORCE_MS_SIGNED_BINS,
                CREATION2 | MODULE_TAMPERING_PROTECTION,
            ],
            process_memory: 1024 * GIB,
        },
        // DisableDefaultPolicy (content/browser/service_host/utility_sandbox_delegate_win.cc): an AppContainer role
        // takes none of the default configuration, since an object must name its package SID to be opened at all,
        // whatever its label (NetworkInitializeConfig, appcontainer.rs). The limit is sandbox/constants.h's
        // kDataSizeLimit.
        Role::Network => Policy {
            initial_token: TokenLevel::Unprotected,
            final_token: TokenLevel::Unprotected,
            delayed_integrity: None,
            lockdown_default_dacl: false,
            close: &[],
            creation: [CREATION | WIN32K_DISABLE, CREATION2],
            process_memory: 4 * GIB,
        },
    }
}
