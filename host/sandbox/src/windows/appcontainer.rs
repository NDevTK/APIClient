//! The network role's AppContainer, as Chromium's sandbox/win/src/app_container_base.cc builds one: a package
//! SID derived from a name (AppContainerBase::Open), the primary token made an AppContainer token over the
//! role's own (BuildPrimaryToken), and the initial token made one with the same package and capabilities, its
//! DACL copied (BuildImpersonationToken). An AppContainer token reaches an object only where its DACL grants
//! the package SID, a capability the token holds, or every app package, besides the token's user and groups,
//! so a file the zone grants the package (`grant`) is what the role reaches beyond the system's own files.
//!
//! Over a lockdown token the user-and-groups half of that check grants no object, so the network role holds
//! this process's own token in its AppContainer, as utility_sandbox_delegate_win.cc's NetworkInitializeConfig
//! sets Chromium's network service ("LPAC sandbox is enabled, so do not use a restricted token").
//!
//! The package is named per program: `apiclient.net.` and 16 bytes of the SHA-256 of the program's path, as
//! sandbox_win.cc's GetAppContainerProfileName names one by its program's hash, so a grant written to a file
//! holds for every later run of the same program.

use std::os::windows::ffi::OsStrExt;
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::path::Path;

use sha2::{Digest, Sha256};
use windows_sys::Win32::Foundation::{DuplicateHandle, HANDLE, LocalFree};
use windows_sys::Win32::Security::Authorization::{
    EXPLICIT_ACCESS_W, GRANT_ACCESS, GetNamedSecurityInfoW, GetSecurityInfo, SE_FILE_OBJECT,
    SE_KERNEL_OBJECT, SetEntriesInAclW, SetNamedSecurityInfoW, SetSecurityInfo,
};
use windows_sys::Win32::Security::{
    ACL, CopySid, DACL_SECURITY_INFORMATION, DuplicateTokenEx, FreeSid, GetLengthSid,
    GetSidSubAuthority, InitializeSid, PSECURITY_DESCRIPTOR, PSID, SECURITY_APP_PACKAGE_AUTHORITY,
    SECURITY_CAPABILITIES, SID_AND_ATTRIBUTES, SecurityImpersonation, TOKEN_ALL_ACCESS,
    TokenImpersonation,
};
use windows_sys::Win32::System::SystemServices::{
    SE_GROUP_ENABLED, SECURITY_CAPABILITY_BASE_RID, SECURITY_CAPABILITY_INTERNET_CLIENT,
    SECURITY_CAPABILITY_PRIVATE_NETWORK_CLIENT_SERVER,
};

use windows_sys::Win32::System::Threading::GetCurrentProcess;

use super::spawn::trustee;
use super::{SystemModule, last_error, wide};
use crate::Role;

/// A package SID and the capability SIDs its tokens hold.
pub struct AppContainer {
    package: Vec<u8>,
    capabilities: Vec<Vec<u8>>,
}

/// The AppContainer `role`'s program runs in: the network role's alone, holding the capabilities its TCP
/// connect needs. Chromium's SetupAppContainerProfile grants its network service these two among others; the
/// others reach Windows' own authentication and crypto services, which this network stack does not call.
pub(super) fn of(role: Role, program: &Path) -> Option<AppContainer> {
    match role {
        Role::Network => Some(AppContainer {
            package: package_sid(program),
            capabilities: vec![
                capability(SECURITY_CAPABILITY_INTERNET_CLIENT),
                capability(SECURITY_CAPABILITY_PRIVATE_NETWORK_CLIENT_SERVER),
            ],
        }),
        Role::Engine | Role::Chrome => None,
    }
}

/// The well-known capability `rid`'s SID, S-1-15-3-`rid` (base/win/sid.cc's FromKnownCapability).
fn capability(rid: i32) -> Vec<u8> {
    let mut sid = vec![0u8; 16];
    let p: PSID = sid.as_mut_ptr().cast();
    // SAFETY: 16 bytes hold a SID of two sub-authorities (8 of header, 4 each), which this writes.
    unsafe {
        assert!(
            InitializeSid(p, &SECURITY_APP_PACKAGE_AUTHORITY, 2) != 0,
            "InitializeSid failed: {}",
            last_error()
        );
        *GetSidSubAuthority(p, 0) = SECURITY_CAPABILITY_BASE_RID as u32;
        *GetSidSubAuthority(p, 1) = rid as u32;
    }
    sid
}

/// The package SID of `program`'s AppContainer, from userenv's DeriveAppContainerSidFromAppContainerName.
fn package_sid(program: &Path) -> Vec<u8> {
    let path: Vec<u8> = program
        .as_os_str()
        .encode_wide()
        .flat_map(u16::to_le_bytes)
        .collect();
    let digest = Sha256::digest(&path);
    let hex: String = digest[..16].iter().map(|b| format!("{b:02x}")).collect();
    let name = wide(std::ffi::OsStr::new(&format!("apiclient.net.{hex}")));
    let userenv = SystemModule::load("userenv.dll");
    // SAFETY: userenv.h's signature of the export.
    let derive: unsafe extern "system" fn(*const u16, *mut PSID) -> i32 =
        unsafe { userenv.export(b"DeriveAppContainerSidFromAppContainerName\0") };
    let mut sid: PSID = std::ptr::null_mut();
    // SAFETY: a NUL-terminated name and a writable SID slot.
    let hr = unsafe { derive(name.as_ptr(), &mut sid) };
    assert!(
        hr >= 0 && !sid.is_null(),
        "DeriveAppContainerSidFromAppContainerName failed: {hr:#x}"
    );
    // SAFETY: a valid SID the call allocated, copied out and then freed once.
    unsafe {
        let n = GetLengthSid(sid);
        let mut out = vec![0u8; n as usize];
        assert!(
            CopySid(n, out.as_mut_ptr().cast(), sid) != 0,
            "CopySid failed: {}",
            last_error()
        );
        FreeSid(sid);
        out
    }
}

fn owned(h: HANDLE, what: &str) -> OwnedHandle {
    assert!(!h.is_null(), "{what} failed: {}", last_error());
    // SAFETY: a new handle the caller owns from here.
    unsafe { OwnedHandle::from_raw_handle(h) }
}

impl AppContainer {
    /// kernelbase's CreateAppContainerToken over `token` (base/win/access_token.cc's CreateAppContainer):
    /// the token's type, with this container's package SID and capabilities, each enabled.
    fn create_token(&self, token: &OwnedHandle) -> OwnedHandle {
        let kernelbase = SystemModule::load("kernelbase.dll");
        type Create =
            unsafe extern "system" fn(HANDLE, *mut SECURITY_CAPABILITIES, *mut HANDLE) -> i32;
        // SAFETY: access_token.cc's CreateAppContainerTokenFunction is the export's signature.
        let create: Create = unsafe { kernelbase.export(b"CreateAppContainerToken\0") };
        let mut package = self.package.clone();
        let mut caps = self.capabilities.clone();
        let mut attrs: Vec<SID_AND_ATTRIBUTES> = caps
            .iter_mut()
            .map(|c| SID_AND_ATTRIBUTES {
                Sid: c.as_mut_ptr().cast(),
                Attributes: SE_GROUP_ENABLED as u32,
            })
            .collect();
        let mut sc = SECURITY_CAPABILITIES {
            AppContainerSid: package.as_mut_ptr().cast(),
            Capabilities: attrs.as_mut_ptr(),
            CapabilityCount: attrs.len() as u32,
            Reserved: 0,
        };
        let mut out: HANDLE = std::ptr::null_mut();
        // SAFETY: `sc` and every SID it names are live for the call; `out` is writable.
        let r = unsafe { create(token.as_raw_handle() as HANDLE, &mut sc, &mut out) };
        assert!(r != 0, "CreateAppContainerToken failed: {}", last_error());
        let out = owned(out, "CreateAppContainerToken");
        // AccessToken::FromToken, as CreateAppContainer answers: a handle to the new token with all access.
        let mut all: HANDLE = std::ptr::null_mut();
        // SAFETY: this process's own handle duplicated into this process.
        let r = unsafe {
            DuplicateHandle(
                GetCurrentProcess(),
                out.as_raw_handle() as HANDLE,
                GetCurrentProcess(),
                &mut all,
                TOKEN_ALL_ACCESS,
                0,
                0,
            )
        };
        assert!(
            r != 0,
            "DuplicateHandle of the AppContainer token failed: {}",
            last_error()
        );
        owned(all, "DuplicateHandle")
    }

    /// BuildPrimaryToken: the program's primary token, an AppContainer token over `token`.
    pub(super) fn primary_token(&self, token: &OwnedHandle) -> OwnedHandle {
        self.create_token(token)
    }

    /// BuildImpersonationToken: the initial token for the program's main thread, an AppContainer token over
    /// `token` duplicated for impersonation, with the DACL the kernel gave the AppContainer token, which a
    /// duplicate made here would otherwise take from this process's default DACL.
    pub(super) fn impersonation_token(&self, token: &OwnedHandle) -> OwnedHandle {
        let lowbox = self.create_token(token);
        let mut dacl: *mut ACL = std::ptr::null_mut();
        let mut sd: PSECURITY_DESCRIPTOR = std::ptr::null_mut();
        // SAFETY: a token this function owns and writable out-pointers; only the DACL is asked for.
        let r = unsafe {
            GetSecurityInfo(
                lowbox.as_raw_handle() as HANDLE,
                SE_KERNEL_OBJECT,
                DACL_SECURITY_INFORMATION,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                &mut dacl,
                std::ptr::null_mut(),
                &mut sd,
            )
        };
        assert!(
            r == 0,
            "GetSecurityInfo on the AppContainer token failed: {r}"
        );
        let mut imp: HANDLE = std::ptr::null_mut();
        // SAFETY: a token this function owns and a writable handle slot.
        let r = unsafe {
            DuplicateTokenEx(
                lowbox.as_raw_handle() as HANDLE,
                TOKEN_ALL_ACCESS,
                std::ptr::null(),
                SecurityImpersonation,
                TokenImpersonation,
                &mut imp,
            )
        };
        assert!(r != 0, "DuplicateTokenEx failed: {}", last_error());
        let imp = owned(imp, "DuplicateTokenEx");
        // SAFETY: `dacl` lies in `sd`, live until the LocalFree below.
        let r = unsafe {
            SetSecurityInfo(
                imp.as_raw_handle() as HANDLE,
                SE_KERNEL_OBJECT,
                DACL_SECURITY_INFORMATION,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                dacl,
                std::ptr::null(),
            )
        };
        assert!(r == 0, "setting the initial token's DACL failed: {r}");
        // SAFETY: GetSecurityInfo's descriptor, freed once; `dacl` is not read after.
        unsafe { LocalFree(sd) };
        imp
    }

    /// Grants this container's package `access` to the file or directory `path`, beside its DACL's other
    /// entries, without inheritance. The grant stays on the object, as an installer's ACL does.
    pub fn grant(&self, path: &Path, access: u32) {
        let name = wide(path.as_os_str());
        let mut old: *mut ACL = std::ptr::null_mut();
        let mut sd: PSECURITY_DESCRIPTOR = std::ptr::null_mut();
        // SAFETY: a NUL-terminated name and writable out-pointers; only the DACL is asked for.
        let r = unsafe {
            GetNamedSecurityInfoW(
                name.as_ptr(),
                SE_FILE_OBJECT,
                DACL_SECURITY_INFORMATION,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                &mut old,
                std::ptr::null_mut(),
                &mut sd,
            )
        };
        assert!(
            r == 0,
            "GetNamedSecurityInfoW of {} failed: {r}",
            path.display()
        );
        let mut package = self.package.clone();
        let entry = EXPLICIT_ACCESS_W {
            grfAccessPermissions: access,
            grfAccessMode: GRANT_ACCESS,
            grfInheritance: 0,
            Trustee: trustee(&mut package),
        };
        let mut new: *mut ACL = std::ptr::null_mut();
        // SAFETY: the entry and its SID are live; `old` lies in `sd`; the new ACL is LocalAlloc'd.
        let r = unsafe { SetEntriesInAclW(1, &entry, old, &mut new) };
        assert!(r == 0, "SetEntriesInAclW failed: {r}");
        // SAFETY: as above; the file's DACL becomes `new`.
        let r = unsafe {
            SetNamedSecurityInfoW(
                name.as_ptr(),
                SE_FILE_OBJECT,
                DACL_SECURITY_INFORMATION,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                new,
                std::ptr::null(),
            )
        };
        assert!(
            r == 0,
            "granting the package {} failed: {r}",
            path.display()
        );
        // SAFETY: the two allocations above, each freed once and not read after.
        unsafe {
            LocalFree(new.cast());
            LocalFree(sd);
        }
    }
}

/// The AppContainer of the network role's `program`, for a caller that grants it an object (the probe's
/// armed row).
pub fn network(program: &Path) -> AppContainer {
    of(Role::Network, program).expect("the network role runs in an AppContainer")
}
