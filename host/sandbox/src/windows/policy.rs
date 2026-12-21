//! What each role's sandbox grants on Windows, in one table, as sandbox/policy/win/sandbox_win.cc's
//! GenerateConfigForSandboxedProcess at Chromium 155.0.8059.84 configures the process that does the same job: a
//! renderer for the engine and the chrome, the network service for the network role. The spawner makes the tokens
//! (spawn.rs); the program gives up the first and lowers the second in its lockdown (token.rs).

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
}

pub(super) fn of(role: Role) -> Policy {
    match role {
        // AddDefaultConfigForSandboxedProcess and the kRenderer arms; the chrome is an engine instance over the
        // host's own document.
        Role::Engine | Role::Chrome => Policy {
            initial_token: TokenLevel::RestrictedSameAccess,
            final_token: TokenLevel::Lockdown,
            delayed_integrity: Some(WinUntrustedLabelSid),
            lockdown_default_dacl: true,
        },
        // DisableDefaultPolicy (content/browser/service_host/utility_sandbox_delegate_win.cc): an AppContainer role
        // takes none of the default configuration, since an object must name its package SID to be opened at all,
        // whatever its label (NetworkInitializeConfig, appcontainer.rs).
        Role::Network => Policy {
            initial_token: TokenLevel::Unprotected,
            final_token: TokenLevel::Unprotected,
            delayed_integrity: None,
            lockdown_default_dacl: false,
        },
    }
}
