//! The access tokens a sandboxed program runs under: the spawner's side, which makes them as
//! sandbox/win/src/restricted_token.cc and restricted_token_utils.cc at Chromium 159.0.8154.112 do, and the
//! program's side, which gives up the one it started with (target_services.cc's LowerToken).

use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};

use windows_sys::Win32::Foundation::{
    ERROR_SUCCESS, GENERIC_ALL, HANDLE, INVALID_HANDLE_VALUE, LocalFree,
};
use windows_sys::Win32::Security::Authorization::{
    ACCESS_MODE, EXPLICIT_ACCESS_W, GRANT_ACCESS, NO_MULTIPLE_TRUSTEE, REVOKE_ACCESS,
    SetEntriesInAclW, TRUSTEE_IS_SID, TRUSTEE_IS_WELL_KNOWN_GROUP, TRUSTEE_W,
};
use windows_sys::Win32::Security::{
    ACL, CreateRestrictedToken, CreateWellKnownSid, GetSidSubAuthority, GetSidSubAuthorityCount,
    GetTokenInformation, LUID_AND_ATTRIBUTES, PSID, RevertToSelf, SECURITY_MAX_SID_SIZE,
    SID_AND_ATTRIBUTES, SetTokenInformation, TOKEN_ADJUST_DEFAULT, TOKEN_ASSIGN_PRIMARY,
    TOKEN_DEFAULT_DACL, TOKEN_DUPLICATE, TOKEN_GROUPS, TOKEN_MANDATORY_LABEL, TOKEN_PRIVILEGES,
    TOKEN_QUERY, TOKEN_USER, TokenDefaultDacl, TokenGroups, TokenImpersonationLevel,
    TokenIntegrityLevel, TokenPrivileges, TokenUser, WELL_KNOWN_SID_TYPE, WinLowLabelSid,
    WinNullSid, WinRestrictedCodeSid,
};
use windows_sys::Win32::Storage::FileSystem::{FILE_TYPE_PIPE, GetFileType};
use windows_sys::Win32::System::SystemServices::{SE_GROUP_INTEGRITY, SE_GROUP_LOGON_ID};
use windows_sys::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken, OpenThreadToken};

use super::policy::{Policy, TokenLevel};
use super::{Stream, last_error};

#[track_caller]
pub(super) fn check(ok: i32, what: &str) {
    assert!(ok != 0, "{what} failed: {}", last_error());
}

#[track_caller]
pub(super) fn owned(h: HANDLE, what: &str) -> OwnedHandle {
    assert!(
        !h.is_null() && h != INVALID_HANDLE_VALUE,
        "{what} failed: {}",
        last_error()
    );
    // SAFETY: a new handle the caller owns from here.
    unsafe { OwnedHandle::from_raw_handle(h) }
}

pub(super) fn raw(h: &OwnedHandle) -> HANDLE {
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
    trustee_of(sid.as_mut_ptr().cast())
}

fn trustee_of(sid: PSID) -> TRUSTEE_W {
    TRUSTEE_W {
        pMultipleTrustee: std::ptr::null_mut(),
        MultipleTrusteeOperation: NO_MULTIPLE_TRUSTEE,
        TrusteeForm: TRUSTEE_IS_SID,
        TrusteeType: TRUSTEE_IS_WELL_KNOWN_GROUP,
        ptstrName: sid.cast(),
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

/// A primary token of `level` derived from this process's, at low integrity, its default DACL written as
/// `default_dacl` states.
pub(super) fn restricted_token(level: TokenLevel, lockdown_default_dacl: bool) -> OwnedHandle {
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
    let user = token_info(raw(&own), TokenUser);
    // SAFETY: GetTokenInformation(TokenUser) wrote a TOKEN_USER at the buffer's start.
    let user_sid = unsafe { (*(user.as_ptr() as *const TOKEN_USER)).User.Sid };
    let mut sids = match level {
        TokenLevel::Unprotected | TokenLevel::RestrictedSameAccess => Vec::new(),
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
    // deny-only (restricted_token.cc's BuildDenyOnlySids); USER_LOCKDOWN makes the user deny-only too,
    // USER_RESTRICTED_SAME_ACCESS and USER_UNPROTECTED none.
    let mut disable: Vec<SID_AND_ATTRIBUTES> = Vec::new();
    // SAFETY: GetTokenInformation wrote a TOKEN_USER, a TOKEN_GROUPS and a TOKEN_PRIVILEGES at the starts of
    // their buffers, which outlive the CreateRestrictedToken call below.
    let all_privileges = unsafe {
        let g = &*(groups.as_ptr() as *const TOKEN_GROUPS);
        for sa in std::slice::from_raw_parts(g.Groups.as_ptr(), g.GroupCount as usize) {
            let integrity = (sa.Attributes & SE_GROUP_INTEGRITY as u32) != 0;
            let logon = is_logon(sa);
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
            if !(integrity || logon) {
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
            TokenLevel::Unprotected => {}
        }
        let p = &*(privileges.as_ptr() as *const TOKEN_PRIVILEGES);
        std::slice::from_raw_parts(p.Privileges.as_ptr(), p.PrivilegeCount as usize).to_vec()
    };
    // DeleteAllPrivileges: USER_LOCKDOWN loses every privilege, traverse included, so every one is named.
    let (flags, delete): (u32, &[LUID_AND_ATTRIBUTES]) = match level {
        TokenLevel::Unprotected | TokenLevel::RestrictedSameAccess => (0, &[]),
        TokenLevel::Lockdown => (0, &all_privileges),
    };
    let mut token: HANDLE = std::ptr::null_mut();
    // SAFETY: every SID and privilege pointer names a live buffer (`sids`, `groups`, `user`, `privileges`) for
    // the call.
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
    default_dacl(&token, lockdown_default_dacl);
    set_integrity(&token, WinLowLabelSid);
    token
}

/// The DACL the token's objects get where their maker names none (restricted_token.cc's CreateRestricted): the
/// user's own access added; and, with `lockdown`, the logon session's entries removed, so no other process of the
/// session opens what the program makes, where a token without it grants RESTRICTED everything.
fn default_dacl(token: &OwnedHandle, lockdown: bool) {
    let groups = token_info(raw(token), TokenGroups);
    let user = token_info(raw(token), TokenUser);
    let current = token_info(raw(token), TokenDefaultDacl);
    let mut restricted = well_known(WinRestrictedCodeSid);
    let entry = |mode: ACCESS_MODE, access: u32, trustee: TRUSTEE_W| EXPLICIT_ACCESS_W {
        grfAccessPermissions: access,
        grfAccessMode: mode,
        grfInheritance: 0,
        Trustee: trustee,
    };
    let mut entries: Vec<EXPLICIT_ACCESS_W> = Vec::new();
    // SAFETY: GetTokenInformation wrote a TOKEN_GROUPS, a TOKEN_USER and a TOKEN_DEFAULT_DACL at the starts of
    // their buffers, whose SIDs and ACL the calls below read while they live.
    unsafe {
        if lockdown {
            let g = &*(groups.as_ptr() as *const TOKEN_GROUPS);
            for sa in std::slice::from_raw_parts(g.Groups.as_ptr(), g.GroupCount as usize) {
                if is_logon(sa) {
                    entries.push(entry(REVOKE_ACCESS, 0, trustee_of(sa.Sid)));
                }
            }
        } else {
            entries.push(entry(GRANT_ACCESS, GENERIC_ALL, trustee(&mut restricted)));
        }
        let u = &*(user.as_ptr() as *const TOKEN_USER);
        entries.push(entry(GRANT_ACCESS, GENERIC_ALL, trustee_of(u.User.Sid)));
        let old = (*(current.as_ptr() as *const TOKEN_DEFAULT_DACL)).DefaultDacl;
        assert!(!old.is_null(), "a process token has a default DACL");
        let mut acl: *mut ACL = std::ptr::null_mut();
        let r = SetEntriesInAclW(entries.len() as u32, entries.as_ptr(), old, &mut acl);
        assert!(r == ERROR_SUCCESS, "SetEntriesInAclW failed: {r}");
        let new = TOKEN_DEFAULT_DACL { DefaultDacl: acl };
        let r = SetTokenInformation(
            raw(token),
            TokenDefaultDacl,
            (&raw const new).cast(),
            size_of::<TOKEN_DEFAULT_DACL>() as u32,
        );
        check(r, "setting the token's default DACL");
        LocalFree(acl.cast());
    }
}

/// Whether a token's group is its logon session.
fn is_logon(group: &SID_AND_ATTRIBUTES) -> bool {
    (group.Attributes as i32 & SE_GROUP_LOGON_ID) == SE_GROUP_LOGON_ID
}

/// Labels `token`, which this process may adjust, with the integrity level `kind` names.
fn set_integrity(token: &OwnedHandle, kind: WELL_KNOWN_SID_TYPE) {
    let mut sid = well_known(kind);
    let label = TOKEN_MANDATORY_LABEL {
        Label: SID_AND_ATTRIBUTES {
            Sid: sid.as_mut_ptr().cast(),
            Attributes: SE_GROUP_INTEGRITY as u32,
        },
    };
    // SAFETY: `label` and the SID it names are live for the call.
    let r = unsafe {
        SetTokenInformation(
            raw(token),
            TokenIntegrityLevel,
            (&raw const label).cast(),
            (size_of::<TOKEN_MANDATORY_LABEL>() + sid.len()) as u32,
        )
    };
    check(r, "setting the token's integrity");
}

/// GetCurrentProcessToken() (processthreadsapi.h's inline, the pseudo-handle -4): this process's token with
/// TOKEN_QUERY and no access check. OpenProcessToken on its own token is refused to the restricted token.
const CURRENT_PROCESS_TOKEN: HANDLE = -4isize as HANDLE;

/// The impersonation level of the token `thread` holds, read as this process (OpenThreadToken's OpenAsSelf).
pub(super) fn impersonation_level(thread: HANDLE) -> i32 {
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

/// The integrity level this process runs at, as its label's relative identifier (winnt.h's
/// SECURITY_MANDATORY_*_RID).
fn integrity() -> u32 {
    let label = token_info(CURRENT_PROCESS_TOKEN, TokenIntegrityLevel);
    // SAFETY: the buffer holds a TOKEN_MANDATORY_LABEL whose SID it also holds.
    unsafe {
        last_authority(
            (*(label.as_ptr() as *const TOKEN_MANDATORY_LABEL))
                .Label
                .Sid,
        )
    }
}

/// The last sub-authority of `sid`.
///
/// # Safety
/// `sid` names a live SID with a sub-authority, as every label SID has.
unsafe fn last_authority(sid: PSID) -> u32 {
    // SAFETY: the caller's.
    unsafe { *GetSidSubAuthority(sid, u32::from(*GetSidSubAuthorityCount(sid)) - 1) }
}

/// Whether this process runs at the level `kind` names.
fn runs_at(kind: WELL_KNOWN_SID_TYPE) -> bool {
    let mut sid = well_known(kind);
    // SAFETY: a well-known label SID, live for the call.
    integrity() == unsafe { last_authority(sid.as_mut_ptr().cast()) }
}

/// The program's side: its token takes its role's integrity and its main thread stops impersonating the initial
/// token, in LowerToken's order, before the program reads a byte it did not make. `channel`, the one object the
/// spawner hands every role, is open by then: an access check it passed at its creation is not made again, and the
/// lowered token would fail it.
pub(super) fn lower(policy: &Policy, channel: &Stream) {
    assert!(
        runs_at(WinLowLabelSid),
        "a sandboxed program starts at low integrity, and this one runs at {:#x}",
        integrity()
    );
    // SAFETY: a handle query.
    let kind = unsafe { GetFileType(channel.handle()) };
    assert!(
        kind == FILE_TYPE_PIPE,
        "the channel is open before the token is lowered, and its handle's type is {kind}"
    );
    if let Some(level) = policy.delayed_integrity {
        let mut own: HANDLE = std::ptr::null_mut();
        // SAFETY: the pseudo-handle of this process and a writable handle slot.
        let r = unsafe { OpenProcessToken(GetCurrentProcess(), TOKEN_ADJUST_DEFAULT, &mut own) };
        check(r, "OpenProcessToken to lower its integrity");
        set_integrity(&owned(own, "OpenProcessToken"), level);
    }
    // SAFETY: ends this thread's impersonation, if any.
    check(unsafe { RevertToSelf() }, "RevertToSelf");
    assert!(
        runs_at(policy.delayed_integrity.unwrap_or(WinLowLabelSid)),
        "the lockdown lowers the program to its role's integrity, and it runs at {:#x}",
        integrity()
    );
}
