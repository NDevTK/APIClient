//! Starting a sandboxed process on Windows: the spawner's side. The program is created suspended under its
//! restricted, low-integrity token with the creation mitigation policies, holding exactly the handles its
//! spec names (the channel as standard input, and for the network role the spawner's stderr), placed in a new
//! job object, and resumed.

use std::cell::Cell;
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::time::Duration;

use windows_sys::Win32::Foundation::{
    HANDLE, HANDLE_FLAG_INHERIT, INVALID_HANDLE_VALUE, STILL_ACTIVE, SetHandleInformation,
    WAIT_OBJECT_0, WAIT_TIMEOUT,
};
use windows_sys::Win32::Globalization::{
    CSTR_EQUAL, CSTR_GREATER_THAN, CSTR_LESS_THAN, CompareStringOrdinal,
};
use windows_sys::Win32::Security::Authorization::{
    NO_MULTIPLE_TRUSTEE, TRUSTEE_IS_SID, TRUSTEE_IS_WELL_KNOWN_GROUP, TRUSTEE_W,
};
use windows_sys::Win32::Security::{
    CreateRestrictedToken, CreateWellKnownSid, DISABLE_MAX_PRIVILEGE, DuplicateTokenEx, EqualSid,
    GetSidSubAuthority, GetSidSubAuthorityCount, GetTokenInformation, LUID_AND_ATTRIBUTES, PSID,
    RevertToSelf, SECURITY_CAPABILITIES, SECURITY_MAX_SID_SIZE, SID_AND_ATTRIBUTES,
    SecurityImpersonation, SetTokenInformation, TOKEN_ADJUST_DEFAULT, TOKEN_ALL_ACCESS,
    TOKEN_ASSIGN_PRIMARY, TOKEN_DUPLICATE, TOKEN_GROUPS, TOKEN_MANDATORY_LABEL, TOKEN_PRIVILEGES,
    TOKEN_QUERY, TOKEN_USER, TokenGroups, TokenImpersonation, TokenImpersonationLevel,
    TokenIntegrityLevel, TokenPrivileges, TokenUser, WELL_KNOWN_SID_TYPE, WinBuiltinUsersSid,
    WinInteractiveSid, WinLowLabelSid, WinNullSid, WinRestrictedCodeSid, WinWorldSid,
};
use windows_sys::Win32::Storage::FileSystem::{FILE_GENERIC_EXECUTE, FILE_GENERIC_READ};
use windows_sys::Win32::System::Console::{GetStdHandle, STD_ERROR_HANDLE};
use windows_sys::Win32::System::JobObjects::{
    AssignProcessToJobObject, CreateJobObjectW, JOB_OBJECT_LIMIT_ACTIVE_PROCESS,
    JOB_OBJECT_LIMIT_DIE_ON_UNHANDLED_EXCEPTION, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
    JOBOBJECT_BASIC_UI_RESTRICTIONS, JOBOBJECT_EXTENDED_LIMIT_INFORMATION,
    JobObjectBasicUIRestrictions, JobObjectExtendedLimitInformation, SetInformationJobObject,
    TerminateJobObject,
};
use windows_sys::Win32::System::SystemServices::{
    JOB_OBJECT_UILIMIT_ALL, SE_GROUP_INTEGRITY, SE_GROUP_LOGON_ID,
};
use windows_sys::Win32::System::Threading::{
    CREATE_SUSPENDED, CREATE_UNICODE_ENVIRONMENT, CreateProcessAsUserW,
    DeleteProcThreadAttributeList, EXTENDED_STARTUPINFO_PRESENT, GetCurrentProcess,
    GetExitCodeProcess, INFINITE, InitializeProcThreadAttributeList, LPPROC_THREAD_ATTRIBUTE_LIST,
    OpenProcessToken, OpenThreadToken, PROC_THREAD_ATTRIBUTE_ALL_APPLICATION_PACKAGES_POLICY,
    PROC_THREAD_ATTRIBUTE_HANDLE_LIST, PROC_THREAD_ATTRIBUTE_MITIGATION_POLICY,
    PROC_THREAD_ATTRIBUTE_SECURITY_CAPABILITIES, PROCESS_INFORMATION, ResumeThread,
    STARTF_USESTDHANDLES, STARTUPINFOEXW, SetThreadToken, UpdateProcThreadAttribute,
    WaitForSingleObject,
};

use super::{KILLED, last_error, wide};
use crate::{Exit, Role};

/// winbase.h's creation mitigation flags, as Chromium's sandbox/win/src/process_mitigations.cc applies them:
/// heap corruption terminates, bottom-up and high-entropy ASLR, strict handle checks, no legacy extension
/// points, and no image loaded from a remote share or carrying the low mandatory label.
const MITIGATIONS: u64 =
    (1 << 12) | (1 << 16) | (1 << 20) | (1 << 24) | (1 << 32) | (1 << 52) | (1 << 56);

/// winbase.h's PROCESS_CREATION_MITIGATION_POLICY_WIN32K_SYSTEM_CALL_DISABLE_ALWAYS_ON: no win32k system call,
/// so no USER or GDI code runs, as Chromium locks down its renderers. Every role but the chrome, which draws.
const WIN32K_LOCKDOWN: u64 = 1 << 28;

/// The creation mitigation policies of `role`.
fn mitigations(role: Role) -> u64 {
    match role {
        Role::Engine | Role::Network => MITIGATIONS | WIN32K_LOCKDOWN,
        Role::Chrome => MITIGATIONS,
    }
}

/// winnt.h's SECURITY_MANDATORY_LOW_RID.
const LOW_RID: u32 = 0x1000;

#[track_caller]
fn check(ok: i32, what: &str) {
    assert!(ok != 0, "{what} failed: {}", last_error());
}

#[track_caller]
fn owned(h: HANDLE, what: &str) -> OwnedHandle {
    assert!(
        !h.is_null() && h != INVALID_HANDLE_VALUE,
        "{what} failed: {}",
        last_error()
    );
    // SAFETY: a new handle the caller owns from here.
    unsafe { OwnedHandle::from_raw_handle(h) }
}

fn raw(h: &OwnedHandle) -> HANDLE {
    h.as_raw_handle() as HANDLE
}

pub(super) fn well_known(kind: WELL_KNOWN_SID_TYPE) -> Vec<u8> {
    let mut sid = vec![0u8; SECURITY_MAX_SID_SIZE as usize];
    let mut n = sid.len() as u32;
    // SAFETY: `sid` is writable for `n` bytes.
    let r =
        unsafe { CreateWellKnownSid(kind, std::ptr::null_mut(), sid.as_mut_ptr().cast(), &mut n) };
    check(r, "CreateWellKnownSid");
    sid.truncate(n as usize);
    sid
}

/// An access-control entry's trustee naming `sid`, which must outlive it.
pub(super) fn trustee(sid: &mut [u8]) -> TRUSTEE_W {
    TRUSTEE_W {
        pMultipleTrustee: std::ptr::null_mut(),
        MultipleTrusteeOperation: NO_MULTIPLE_TRUSTEE,
        TrusteeForm: TRUSTEE_IS_SID,
        TrusteeType: TRUSTEE_IS_WELL_KNOWN_GROUP,
        ptstrName: sid.as_mut_ptr().cast(),
    }
}

/// GetTokenInformation's answer for `class`, in a buffer of the size it asks for.
#[track_caller]
fn token_info(token: HANDLE, class: i32) -> Vec<u64> {
    let mut n = 0u32;
    // SAFETY: a size query writes only `n`.
    unsafe { GetTokenInformation(token, class, std::ptr::null_mut(), 0, &mut n) };
    let mut buf = vec![0u64; (n as usize).div_ceil(8)];
    // SAFETY: `buf` is writable for at least `n` bytes and 8-aligned.
    let r = unsafe { GetTokenInformation(token, class, buf.as_mut_ptr().cast(), n, &mut n) };
    check(r, "GetTokenInformation");
    buf
}

/// Chromium's token levels (sandbox/win/src/restricted_token_utils.cc) this backend makes.
#[derive(Clone, Copy, PartialEq, Eq)]
enum TokenLevel {
    /// USER_UNPROTECTED: this process's token unchanged. The network role's, whose AppContainer bounds it.
    Unprotected,
    /// USER_RESTRICTED_SAME_ACCESS: nothing removed, and access checked a second time against the user and
    /// every group, so it grants what this process's token grants. The initial token of the engine and chrome.
    RestrictedSameAccess,
    /// USER_LIMITED: every privilege but traverse removed, every group but Users, Everyone and Interactive
    /// deny-only, and access checked a second time against Everyone, Users, RESTRICTED and the logon session.
    Limited,
    /// USER_LOCKDOWN: every privilege removed, the user and every group deny-only, and the second check
    /// against the NULL SID alone, which no object grants.
    Lockdown,
}

/// The token a role's program holds after its lockdown: the lockdown token for the engine, which touches no
/// object of its own; the limited one for the chrome, which reaches its desktop; and for the network role,
/// which reads the files the zone grants its AppContainer, this process's own (appcontainer.rs).
fn final_level(role: Role) -> TokenLevel {
    match role {
        Role::Engine => TokenLevel::Lockdown,
        Role::Network => TokenLevel::Unprotected,
        Role::Chrome => TokenLevel::Limited,
    }
}

/// The token a role's main thread impersonates while it starts: USER_RESTRICTED_SAME_ACCESS, as sandbox_win.cc's
/// AddDefaultConfigForSandboxedProcess sets it, but for the network role, whose two levels are both
/// USER_UNPROTECTED as NetworkInitializeConfig sets them.
fn initial_level(role: Role) -> TokenLevel {
    match role {
        Role::Engine | Role::Chrome => TokenLevel::RestrictedSameAccess,
        Role::Network => TokenLevel::Unprotected,
    }
}

/// A primary token of `level` derived from this process's, at low integrity.
fn restricted_token(level: TokenLevel) -> OwnedHandle {
    let mut own: HANDLE = std::ptr::null_mut();
    // SAFETY: the pseudo-handle of this process and a writable handle slot.
    let r = unsafe {
        OpenProcessToken(
            GetCurrentProcess(),
            TOKEN_DUPLICATE | TOKEN_QUERY | TOKEN_ASSIGN_PRIMARY | TOKEN_ADJUST_DEFAULT,
            &mut own,
        )
    };
    check(r, "OpenProcessToken");
    let own = owned(own, "OpenProcessToken");
    let groups = token_info(raw(&own), TokenGroups);
    // SAFETY: GetTokenInformation(TokenGroups) wrote a TOKEN_GROUPS and its array at the buffer's start.
    let logon: PSID = unsafe {
        let g = &*(groups.as_ptr() as *const TOKEN_GROUPS);
        let all = std::slice::from_raw_parts(g.Groups.as_ptr(), g.GroupCount as usize);
        all.iter()
            .find(|s| (s.Attributes as i32 & SE_GROUP_LOGON_ID) == SE_GROUP_LOGON_ID)
            .map(|s| s.Sid)
            .expect("this process's token names its logon session")
    };
    let user = token_info(raw(&own), TokenUser);
    // SAFETY: GetTokenInformation(TokenUser) wrote a TOKEN_USER at the buffer's start.
    let user_sid = unsafe { (*(user.as_ptr() as *const TOKEN_USER)).User.Sid };
    let mut sids = match level {
        TokenLevel::Unprotected | TokenLevel::RestrictedSameAccess => Vec::new(),
        TokenLevel::Limited => vec![
            well_known(WinWorldSid),
            well_known(WinBuiltinUsersSid),
            well_known(WinRestrictedCodeSid),
        ],
        TokenLevel::Lockdown => vec![well_known(WinNullSid)],
    };
    let mut restrict: Vec<SID_AND_ATTRIBUTES> = sids
        .iter_mut()
        .map(|s| SID_AND_ATTRIBUTES {
            Sid: s.as_mut_ptr().cast(),
            Attributes: 0,
        })
        .collect();
    let privileges = token_info(raw(&own), TokenPrivileges);
    // restricted_token_utils.cc's deny_sids: every group but the integrity label and the logon session
    // deny-only (restricted_token.cc's BuildDenyOnlySids), but for USER_LIMITED's exceptions (Users,
    // Everyone, Interactive); USER_LOCKDOWN makes the user deny-only too, USER_RESTRICTED_SAME_ACCESS and
    // USER_UNPROTECTED none.
    let exceptions = match level {
        TokenLevel::Limited => vec![
            well_known(WinBuiltinUsersSid),
            well_known(WinWorldSid),
            well_known(WinInteractiveSid),
        ],
        TokenLevel::Unprotected | TokenLevel::RestrictedSameAccess | TokenLevel::Lockdown => {
            Vec::new()
        }
    };
    let mut disable: Vec<SID_AND_ATTRIBUTES> = Vec::new();
    // SAFETY: GetTokenInformation wrote a TOKEN_USER, a TOKEN_GROUPS and a TOKEN_PRIVILEGES at the starts of
    // their buffers, which outlive the CreateRestrictedToken call below.
    let all_privileges = unsafe {
        let g = &*(groups.as_ptr() as *const TOKEN_GROUPS);
        for sa in std::slice::from_raw_parts(g.Groups.as_ptr(), g.GroupCount as usize) {
            let integrity = (sa.Attributes & SE_GROUP_INTEGRITY as u32) != 0;
            let logon = (sa.Attributes as i32 & SE_GROUP_LOGON_ID) == SE_GROUP_LOGON_ID;
            if level == TokenLevel::Unprotected {
                continue;
            }
            if level == TokenLevel::RestrictedSameAccess {
                // restricted_token.cc's BuildRestrictedSids: every group but the integrity label.
                if !integrity {
                    restrict.push(SID_AND_ATTRIBUTES {
                        Sid: sa.Sid,
                        Attributes: 0,
                    });
                }
                continue;
            }
            let excepted = integrity
                || logon
                || exceptions
                    .iter()
                    .any(|e| EqualSid(sa.Sid, e.as_ptr().cast_mut().cast()) != 0);
            if !excepted {
                disable.push(SID_AND_ATTRIBUTES {
                    Sid: sa.Sid,
                    Attributes: 0,
                });
            }
        }
        match level {
            TokenLevel::Lockdown => disable.push(SID_AND_ATTRIBUTES {
                Sid: user_sid,
                Attributes: 0,
            }),
            TokenLevel::RestrictedSameAccess => restrict.push(SID_AND_ATTRIBUTES {
                Sid: user_sid,
                Attributes: 0,
            }),
            TokenLevel::Unprotected | TokenLevel::Limited => {}
        }
        let p = &*(privileges.as_ptr() as *const TOKEN_PRIVILEGES);
        std::slice::from_raw_parts(p.Privileges.as_ptr(), p.PrivilegeCount as usize).to_vec()
    };
    if level == TokenLevel::Limited {
        restrict.push(SID_AND_ATTRIBUTES {
            Sid: logon,
            Attributes: 0,
        });
    }
    // DeleteAllPrivileges: USER_LIMITED keeps the traverse privilege (SeChangeNotify, which
    // DISABLE_MAX_PRIVILEGE spares); USER_LOCKDOWN loses it too, so every privilege is named.
    let (flags, delete): (u32, &[LUID_AND_ATTRIBUTES]) = match level {
        TokenLevel::Unprotected | TokenLevel::RestrictedSameAccess => (0, &[]),
        TokenLevel::Limited => (DISABLE_MAX_PRIVILEGE, &[]),
        TokenLevel::Lockdown => (0, &all_privileges),
    };
    let mut token: HANDLE = std::ptr::null_mut();
    // SAFETY: every SID and privilege pointer names a live buffer (`sids`, `groups`, `user`, `privileges`,
    // `exceptions`) for the call.
    let r = unsafe {
        CreateRestrictedToken(
            raw(&own),
            flags,
            disable.len() as u32,
            disable.as_ptr(),
            delete.len() as u32,
            delete.as_ptr(),
            restrict.len() as u32,
            restrict.as_ptr(),
            &mut token,
        )
    };
    check(r, "CreateRestrictedToken");
    let token = owned(token, "CreateRestrictedToken");
    let mut low = well_known(WinLowLabelSid);
    let label = TOKEN_MANDATORY_LABEL {
        Label: SID_AND_ATTRIBUTES {
            Sid: low.as_mut_ptr().cast(),
            Attributes: SE_GROUP_INTEGRITY as u32,
        },
    };
    // SAFETY: `label` and the SID it names are live for the call.
    let r = unsafe {
        SetTokenInformation(
            raw(&token),
            TokenIntegrityLevel,
            (&label as *const TOKEN_MANDATORY_LABEL).cast(),
            (size_of::<TOKEN_MANDATORY_LABEL>() + low.len()) as u32,
        )
    };
    check(r, "setting the token's low integrity");
    token
}

/// GetCurrentProcessToken() (processthreadsapi.h's inline, the pseudo-handle -4): this process's token with
/// TOKEN_QUERY and no access check. OpenProcessToken on its own token is refused to the restricted token.
const CURRENT_PROCESS_TOKEN: HANDLE = -4isize as HANDLE;

/// The impersonation level of the token `thread` holds, read as this process (OpenThreadToken's OpenAsSelf).
fn impersonation_level(thread: HANDLE) -> i32 {
    let mut token: HANDLE = std::ptr::null_mut();
    // SAFETY: a thread handle this process owns and a writable handle slot.
    check(
        unsafe { OpenThreadToken(thread, TOKEN_QUERY, 1, &mut token) },
        "OpenThreadToken of the initial token",
    );
    let token = owned(token, "OpenThreadToken");
    let level = token_info(raw(&token), TokenImpersonationLevel);
    // SAFETY: GetTokenInformation(TokenImpersonationLevel) wrote a SECURITY_IMPERSONATION_LEVEL.
    unsafe { *(level.as_ptr() as *const i32) }
}

/// The program's side of the initial token: its main thread stops impersonating and holds the role's final
/// level, before the program reads a byte it did not make.
pub(super) fn drop_initial_token() {
    // SAFETY: ends this thread's impersonation, if any.
    check(unsafe { RevertToSelf() }, "RevertToSelf");
}

/// CHECKs that this process runs at low integrity or below: the program's side of `restricted_token`.
pub(super) fn assert_low_integrity() {
    let label = token_info(CURRENT_PROCESS_TOKEN, TokenIntegrityLevel);
    // SAFETY: the buffer holds a TOKEN_MANDATORY_LABEL whose SID it also holds.
    let rid = unsafe {
        let l = &*(label.as_ptr() as *const TOKEN_MANDATORY_LABEL);
        let n = *GetSidSubAuthorityCount(l.Label.Sid);
        *GetSidSubAuthority(l.Label.Sid, u32::from(n) - 1)
    };
    assert!(
        rid <= LOW_RID,
        "a sandboxed program runs at integrity {rid:#x}, above low"
    );
}

/// The job: killed when the zone's handle closes, one process and no breakaway, an unhandled exception ending
/// it, and every USER restriction.
fn job() -> OwnedHandle {
    // SAFETY: an unnamed job with default security.
    let job = owned(
        unsafe { CreateJobObjectW(std::ptr::null(), std::ptr::null()) },
        "CreateJobObjectW",
    );
    let mut limits = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
    limits.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE
        | JOB_OBJECT_LIMIT_ACTIVE_PROCESS
        | JOB_OBJECT_LIMIT_DIE_ON_UNHANDLED_EXCEPTION;
    limits.BasicLimitInformation.ActiveProcessLimit = 1;
    // SAFETY: a live struct of the size passed.
    check(
        unsafe {
            SetInformationJobObject(
                raw(&job),
                JobObjectExtendedLimitInformation,
                (&limits as *const JOBOBJECT_EXTENDED_LIMIT_INFORMATION).cast(),
                size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>() as u32,
            )
        },
        "the job's limits",
    );
    let ui = JOBOBJECT_BASIC_UI_RESTRICTIONS {
        UIRestrictionsClass: JOB_OBJECT_UILIMIT_ALL,
    };
    // SAFETY: as above.
    check(
        unsafe {
            SetInformationJobObject(
                raw(&job),
                JobObjectBasicUIRestrictions,
                (&ui as *const JOBOBJECT_BASIC_UI_RESTRICTIONS).cast(),
                size_of::<JOBOBJECT_BASIC_UI_RESTRICTIONS>() as u32,
            )
        },
        "the job's UI restrictions",
    );
    job
}

/// `args` as one command line by the C runtime's parsing rules (CommandLineToArgvW's inverse): an argument
/// holding a space, a tab or a quote is quoted, and a backslash run is doubled where a quote follows it.
fn command_line(args: &[&std::ffi::OsStr]) -> Vec<u16> {
    use std::os::windows::ffi::OsStrExt;
    let mut out: Vec<u16> = Vec::new();
    for (i, a) in args.iter().enumerate() {
        if i > 0 {
            out.push(u16::from(b' '));
        }
        let a: Vec<u16> = a.encode_wide().collect();
        let plain = !a.is_empty()
            && !a
                .iter()
                .any(|&c| c == u16::from(b' ') || c == u16::from(b'\t') || c == u16::from(b'"'));
        if plain {
            out.extend(a);
            continue;
        }
        out.push(u16::from(b'"'));
        let mut slashes = 0;
        for c in a {
            if c == u16::from(b'\\') {
                slashes += 1;
                continue;
            }
            let n = if c == u16::from(b'"') {
                2 * slashes + 1
            } else {
                slashes
            };
            out.extend(std::iter::repeat_n(u16::from(b'\\'), n));
            out.push(c);
            slashes = 0;
        }
        out.extend(std::iter::repeat_n(u16::from(b'\\'), 2 * slashes));
        out.push(u16::from(b'"'));
    }
    out.push(0);
    out
}

/// The variables every program takes from the spawner's own environment: broker_services.cc's
/// CreateFilteredEnvironment keeps "Path", "SystemDrive", "SystemRoot", "TEMP", "TMP" ("Needed for normal
/// operation and tests") and "LOCALAPPDATA" ("Needed for App Container processes"). Its crash pipe's variable
/// has no counterpart here.
const INHERITED: [&str; 6] = [
    "Path",
    "SystemDrive",
    "SystemRoot",
    "TEMP",
    "TMP",
    "LOCALAPPDATA",
];

/// Windows' order of environment names: case-insensitive, by code unit, without regard to locale.
fn name_order(a: &[u16], b: &[u16]) -> std::cmp::Ordering {
    // SAFETY: both slices are live for their lengths, which CompareStringOrdinal reads.
    let r =
        unsafe { CompareStringOrdinal(a.as_ptr(), a.len() as i32, b.as_ptr(), b.len() as i32, 1) };
    match r {
        CSTR_LESS_THAN => std::cmp::Ordering::Less,
        CSTR_EQUAL => std::cmp::Ordering::Equal,
        CSTR_GREATER_THAN => std::cmp::Ordering::Greater,
        _ => panic!("CompareStringOrdinal failed: {}", last_error()),
    }
}

/// The program's environment entries, each `name=value` as UTF-16: the `INHERITED` variables the spawner holds,
/// then the spec's entries, which name none of them and no name twice. Sorted by name, as Changing Environment
/// Variables requires of a block ("All strings in the environment block must be sorted alphabetically by name").
fn environment(env: &[&std::ffi::OsStr]) -> Vec<Vec<u16>> {
    use std::os::windows::ffi::OsStrExt;
    let mut entries: Vec<Vec<u16>> = INHERITED
        .iter()
        .filter_map(|n| {
            std::env::var_os(n).map(|v| {
                let mut e = std::ffi::OsString::from(n);
                e.push("=");
                e.push(v);
                e.encode_wide().collect()
            })
        })
        .collect();
    entries.extend(env.iter().map(|e| e.encode_wide().collect::<Vec<u16>>()));
    entries.sort_by(|a, b| name_order(entry_name(a), entry_name(b)));
    for w in entries.windows(2) {
        assert!(
            name_order(entry_name(&w[0]), entry_name(&w[1])) != std::cmp::Ordering::Equal,
            "the spec's environment names {:?} twice, or names a variable the spawner passes on",
            String::from_utf16_lossy(entry_name(&w[0]))
        );
    }
    entries
}

/// An environment entry's name: the text before its `=`, which follows at least one character.
#[track_caller]
fn entry_name(e: &[u16]) -> &[u16] {
    let at = e.iter().position(|&c| c == u16::from(b'='));
    match at {
        Some(i) if i > 0 => &e[..i],
        _ => panic!(
            "environment entry {:?} is not name=value",
            String::from_utf16_lossy(e)
        ),
    }
}

/// The environment block of `entries`: each NUL-terminated, then a final NUL.
fn environment_block(entries: &[Vec<u16>]) -> Vec<u16> {
    let mut out: Vec<u16> = Vec::new();
    for e in entries {
        out.extend_from_slice(e);
        out.push(0);
    }
    if entries.is_empty() {
        out.push(0);
    }
    out.push(0);
    out
}

pub(crate) struct Process {
    process: OwnedHandle,
    job: OwnedHandle,
    killed: Cell<bool>,
    reaped: bool,
}

pub(crate) fn spawn(spec: crate::Spec<'_>) -> Result<Process, crate::Refused> {
    let chan = spec.channel.0;
    // broker_services.cc's CreateSandboxProcess: the program's primary token is its final level, and while it
    // starts (the loader, its DLLs' initialization, user32's connection to its desktop) its main thread
    // impersonates the initial token, which lockdown reverts. For a role in an AppContainer the kernel makes the
    // primary token from the creation attributes, and the initial token is made one (MakeTokens).
    let container = super::appcontainer::of(spec.role, spec.program);
    let token = restricted_token(final_level(spec.role));
    let initial = restricted_token(initial_level(spec.role));
    let (token, initial) = match &container {
        Some(c) => {
            // The loader maps the program's image under the AppContainer token, so its package reads and
            // executes it, as sandbox_win.cc's AddAppContainerProfileToConfig checks Chromium's can.
            c.grant(spec.program, FILE_GENERIC_READ | FILE_GENERIC_EXECUTE);
            // The files the program names to its lockdown, which checks each is readable.
            for path in spec.read {
                c.grant(path, FILE_GENERIC_READ);
            }
            (token, c.impersonation_token(&initial))
        }
        None => {
            assert!(
                spec.read.is_empty(),
                "the {:?} role is granted no file on Windows: only the network role's AppContainer package \
                 takes a grant, and the other roles' restricted tokens read no user file",
                spec.role
            );
            let mut imp: HANDLE = std::ptr::null_mut();
            // SAFETY: a token this function owns and a writable handle slot.
            let r = unsafe {
                DuplicateTokenEx(
                    raw(&initial),
                    TOKEN_ALL_ACCESS,
                    std::ptr::null(),
                    SecurityImpersonation,
                    TokenImpersonation,
                    &mut imp,
                )
            };
            check(r, "DuplicateTokenEx");
            (token, owned(imp, "DuplicateTokenEx"))
        }
    };
    let job = job();
    // The network role keeps the spawner's stderr, which the zone does not relay; a duplicate is inherited.
    let stderr = if spec.role == Role::Network {
        // SAFETY: reading a standard handle slot.
        let h = unsafe { GetStdHandle(STD_ERROR_HANDLE) };
        (!h.is_null() && h != INVALID_HANDLE_VALUE).then(|| {
            let mut dup: HANDLE = std::ptr::null_mut();
            // SAFETY: duplicating this process's own handle into this process.
            let r = unsafe {
                windows_sys::Win32::Foundation::DuplicateHandle(
                    GetCurrentProcess(),
                    h,
                    GetCurrentProcess(),
                    &mut dup,
                    0,
                    1,
                    windows_sys::Win32::Foundation::DUPLICATE_SAME_ACCESS,
                )
            };
            check(r, "duplicating stderr");
            owned(dup, "duplicating stderr")
        })
    } else {
        None
    };
    // SAFETY: the channel's child end is this function's to mark inheritable.
    check(
        unsafe { SetHandleInformation(chan.handle(), HANDLE_FLAG_INHERIT, HANDLE_FLAG_INHERIT) },
        "marking the channel inheritable",
    );
    let mut handles = vec![chan.handle()];
    if let Some(e) = &stderr {
        handles.push(raw(e));
    }
    let contained = container.as_ref().map(|c| c.creation_attributes());
    let attributes: &[&str] = if contained.is_some() {
        &[
            "handle list",
            "mitigation policy",
            "security capabilities",
            "all application packages policy",
        ]
    } else {
        &["handle list", "mitigation policy"]
    };
    let count = attributes.len() as u32;
    let mut size = 0usize;
    // SAFETY: a size query.
    unsafe { InitializeProcThreadAttributeList(std::ptr::null_mut(), count, 0, &mut size) };
    let mut attrs = vec![0u64; size.div_ceil(8)];
    let list: LPPROC_THREAD_ATTRIBUTE_LIST = attrs.as_mut_ptr().cast();
    // SAFETY: `attrs` is writable for `size` bytes and outlives the list's use.
    check(
        unsafe { InitializeProcThreadAttributeList(list, count, 0, &mut size) },
        "InitializeProcThreadAttributeList",
    );
    let mitigations = mitigations(spec.role);
    // SAFETY: `handles`, `mitigations` and `contained` outlive CreateProcessAsUserW, which reads them.
    unsafe {
        check(
            UpdateProcThreadAttribute(
                list,
                0,
                PROC_THREAD_ATTRIBUTE_HANDLE_LIST as usize,
                handles.as_ptr().cast(),
                handles.len() * size_of::<HANDLE>(),
                std::ptr::null_mut(),
                std::ptr::null(),
            ),
            "the inherited handle list",
        );
        check(
            UpdateProcThreadAttribute(
                list,
                0,
                PROC_THREAD_ATTRIBUTE_MITIGATION_POLICY as usize,
                (&mitigations as *const u64).cast(),
                size_of::<u64>(),
                std::ptr::null_mut(),
                std::ptr::null(),
            ),
            "the mitigation policies",
        );
        if let Some(a) = &contained {
            check(
                UpdateProcThreadAttribute(
                    list,
                    0,
                    PROC_THREAD_ATTRIBUTE_SECURITY_CAPABILITIES as usize,
                    (&a.capabilities as *const SECURITY_CAPABILITIES).cast(),
                    size_of::<SECURITY_CAPABILITIES>(),
                    std::ptr::null_mut(),
                    std::ptr::null(),
                ),
                "the AppContainer's security capabilities",
            );
            check(
                UpdateProcThreadAttribute(
                    list,
                    0,
                    PROC_THREAD_ATTRIBUTE_ALL_APPLICATION_PACKAGES_POLICY as usize,
                    (&a.all_application_packages as *const u32).cast(),
                    size_of::<u32>(),
                    std::ptr::null_mut(),
                    std::ptr::null(),
                ),
                "the AppContainer's low-privilege policy",
            );
        }
    }
    let mut si = STARTUPINFOEXW::default();
    si.StartupInfo.cb = size_of::<STARTUPINFOEXW>() as u32;
    si.StartupInfo.dwFlags = STARTF_USESTDHANDLES;
    si.StartupInfo.hStdInput = chan.handle();
    si.StartupInfo.hStdError = stderr.as_ref().map_or(std::ptr::null_mut(), raw);
    si.lpAttributeList = list;
    si.StartupInfo.lpDesktop = super::desktop::alternate_desktop().as_ptr().cast_mut();
    let app = wide(spec.program.as_os_str());
    let mut cmd = command_line(spec.args);
    let env = environment(spec.env);
    let block = environment_block(&env);
    let flags = CREATE_SUSPENDED | EXTENDED_STARTUPINFO_PRESENT | CREATE_UNICODE_ENVIRONMENT;
    let mut pi = PROCESS_INFORMATION::default();
    // SAFETY: every pointer names a live buffer; the process starts suspended, in no job yet.
    let r = unsafe {
        CreateProcessAsUserW(
            raw(&token),
            app.as_ptr(),
            cmd.as_mut_ptr(),
            std::ptr::null(),
            std::ptr::null(),
            1,
            flags,
            block.as_ptr().cast(),
            std::ptr::null(),
            &si.StartupInfo,
            &mut pi,
        )
    };
    let failed = (r == 0).then(last_error);
    // SAFETY: the list was initialized above.
    unsafe { DeleteProcThreadAttributeList(list) };
    if let Some(e) = failed {
        // The call's own inputs, names only: a value may carry a proxy's credentials.
        let names: Vec<String> = env
            .iter()
            .map(|entry| String::from_utf16_lossy(entry_name(entry)))
            .collect();
        panic!(
            "CreateProcessAsUserW failed: {e}; the {:?} role, flags {flags:#x}, {count} creation attributes \
             {attributes:?}, an environment block naming {names:?}",
            spec.role
        );
    }
    let process = owned(pi.hProcess, "CreateProcessAsUserW's process");
    let thread = owned(pi.hThread, "CreateProcessAsUserW's thread");
    // SAFETY: a suspended process this function created.
    check(
        unsafe { AssignProcessToJobObject(raw(&job), raw(&process)) },
        "AssignProcessToJobObject",
    );
    let t = raw(&thread);
    // SAFETY: the suspended main thread's handle, which carries THREAD_SET_THREAD_TOKEN, and a token.
    check(
        unsafe { SetThreadToken(&t, raw(&initial)) },
        "SetThreadToken of the initial token",
    );
    let started = Process {
        process,
        job,
        killed: Cell::new(false),
        reaped: false,
    };
    // broker_services.cc's CheckImpersonationToken: the kernel lowers an impersonation it does not allow to
    // identification, under which the loader opens no file, so the program would die in its loader.
    let level = impersonation_level(t);
    if level != SecurityImpersonation {
        // Dropping the suspended process ends its job.
        drop(started);
        return Err(crate::Refused(format!(
            "the sandboxed program's main thread holds its initial token at impersonation level {level}, not \
             SecurityImpersonation: this system lowered the impersonation broker_services.cc's \
             CheckImpersonationToken requires"
        )));
    }
    // SAFETY: the suspended main thread; u32::MAX is the failure answer.
    let resumed = unsafe { ResumeThread(t) };
    assert!(resumed != u32::MAX, "ResumeThread failed: {}", last_error());
    Ok(started)
}

impl Process {
    /// The program's process id: the job holds it alone.
    pub(crate) fn pids(&self) -> Vec<u32> {
        // SAFETY: a process handle this process owns.
        vec![unsafe { windows_sys::Win32::System::Threading::GetProcessId(self.process()) }]
    }

    pub(crate) fn process(&self) -> HANDLE {
        raw(&self.process)
    }

    pub(crate) fn job(&self) -> HANDLE {
        raw(&self.job)
    }

    /// Ends the job and every process in it.
    pub(crate) fn kill(&self) {
        self.killed.set(true);
        // SAFETY: the job handle this process owns.
        check(
            unsafe { TerminateJobObject(self.job(), KILLED) },
            "TerminateJobObject",
        );
    }

    /// How the program ended, once it has; None while it runs. Never blocks.
    pub(crate) fn try_reap(&mut self) -> Option<Exit> {
        assert!(!self.reaped, "a sandbox is reaped once");
        // SAFETY: a process handle this process owns.
        match unsafe { WaitForSingleObject(self.process(), 0) } {
            WAIT_TIMEOUT => return None,
            WAIT_OBJECT_0 => {}
            w => panic!(
                "waiting on a sandboxed process answered {w}: {}",
                last_error()
            ),
        }
        let mut code = 0u32;
        // SAFETY: a writable exit code.
        check(
            unsafe { GetExitCodeProcess(self.process(), &mut code) },
            "GetExitCodeProcess",
        );
        assert!(
            code != STILL_ACTIVE as u32,
            "a signaled process reports itself active"
        );
        self.reaped = true;
        Some(if self.killed.get() && code == KILLED {
            Exit::Killed
        } else if code >= 0xC000_0000 {
            Exit::Terminated(code as i32)
        } else {
            Exit::Code(code as i32)
        })
    }

    pub(crate) fn end(mut self, grace: Duration) -> Exit {
        let ms = u32::try_from(grace.as_millis()).unwrap_or(INFINITE - 1);
        // SAFETY: a process handle this process owns.
        if unsafe { WaitForSingleObject(self.process(), ms) } != WAIT_OBJECT_0 {
            self.kill();
            // SAFETY: as above; a terminated job's process ends.
            unsafe { WaitForSingleObject(self.process(), INFINITE) };
        }
        self.try_reap()
            .expect("a process whose handle is signaled has ended")
    }
}

impl Drop for Process {
    fn drop(&mut self) {
        if !self.reaped {
            self.kill();
            // SAFETY: a process handle this process owns.
            unsafe { WaitForSingleObject(self.process(), INFINITE) };
        }
    }
}
