//! The network role's AppContainer, a low-privilege one (LPAC), as Chromium's sandbox/win/src builds one: a
//! profile named for the program (app_container_base.cc's CreateProfile); the program created with its
//! package and capabilities (PROC_THREAD_ATTRIBUTE_SECURITY_CAPABILITIES) and opted out of every app
//! package's grants (startup_information_helper.cc's PROC_THREAD_ATTRIBUTE_ALL_APPLICATION_PACKAGES_POLICY),
//! so the kernel makes its primary token; and its main thread's initial token an AppContainer token with the
//! same package and capabilities, its DACL copied (BuildImpersonationToken). Its token reaches an object only
//! where the DACL grants its user or groups and also its package SID, a capability it holds or every restricted
//! app package (S-1-15-2-2), never every app package (S-1-15-2-1), so the files the zone grants the package
//! (`grant`) are the user files the role reads.
//!
//! The role holds this process's own token in the container, as utility_sandbox_delegate_win.cc's
//! NetworkInitializeConfig sets Chromium's network service ("LPAC sandbox is enabled, so do not use a
//! restricted token"): over a lockdown token the user-and-groups half of that check grants no object.

use std::os::windows::ffi::OsStrExt;
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::path::Path;

use crypto::digest::EvpMd;
use windows_sys::Win32::Foundation::{
    DuplicateHandle, HANDLE, LocalFree, WAIT_ABANDONED, WAIT_OBJECT_0,
};
use windows_sys::Win32::Security::Authorization::{
    EXPLICIT_ACCESS_W, GRANT_ACCESS, GetNamedSecurityInfoW, GetSecurityInfo, SE_FILE_OBJECT,
    SE_KERNEL_OBJECT, SetEntriesInAclW, SetNamedSecurityInfoW, SetSecurityInfo,
};
use windows_sys::Win32::Security::{
    ACL, CopySid, DACL_SECURITY_INFORMATION, DuplicateTokenEx, FreeSid, GetLengthSid,
    GetSidSubAuthority, InitializeSid, PSECURITY_DESCRIPTOR, PSID, SECURITY_APP_PACKAGE_AUTHORITY,
    SECURITY_CAPABILITIES, SID_AND_ATTRIBUTES, SUB_CONTAINERS_AND_OBJECTS_INHERIT,
    SecurityImpersonation, TOKEN_ALL_ACCESS, TokenImpersonation,
};
use windows_sys::Win32::System::SystemServices::{SE_GROUP_ENABLED, SECURITY_CAPABILITY_BASE_RID};
use windows_sys::Win32::System::Threading::{
    CreateMutexW, GetCurrentProcess, ReleaseMutex, WaitForSingleObject,
};

use super::token::trustee;
use super::{SystemModule, last_error, wide};
use crate::Role;

/// A package SID and the capability SIDs its tokens hold.
pub(super) struct AppContainer {
    package: Vec<u8>,
    capabilities: Vec<Vec<u8>>,
}

/// The AppContainer `role`'s program runs in: the network role's alone, holding registryRead alone. The zone
/// resolves and connects every socket the process speaks over and duplicates it in (socket.rs), so the process
/// makes no connection of its own for internetClient or privateNetworkClientServer to allow, and reads no
/// resolver configuration. registryRead, which sandbox_win.cc's SetupAppContainerProfile grants every Chromium
/// profile, is what WSAStartup reads the Winsock catalog with: without it WSAStartup answers WSASYSCALLFAILURE,
/// so no handed socket opens.
pub(super) fn of(role: Role, program: &Path) -> Option<AppContainer> {
    match role {
        Role::Network => Some(AppContainer {
            package: package_sid(program),
            capabilities: vec![named_capability("registryRead")],
        }),
        Role::Renderer | Role::Fonts | Role::Cookies | Role::Films => None,
    }
}

/// winnt.h's SECURITY_CAPABILITY_APP_RID, the first sub-authority after the base of a named capability's SID.
const CAPABILITY_APP_RID: u32 = 1024;

/// The named capability `name`'s SID, as base/win/sid.cc's FromNamedCapability derives one that is not
/// well-known: S-1-15-3-1024- and the eight 32-bit words of the SHA-256 of its upper-cased UTF-16LE name.
fn named_capability(name: &str) -> Vec<u8> {
    let upper: Vec<u8> = name
        .to_ascii_uppercase()
        .encode_utf16()
        .flat_map(u16::to_le_bytes)
        .collect();
    let digest = EvpMd::Sha256.digest(&upper);
    let mut sid = vec![0u8; 8 + 4 * 10];
    let p: PSID = sid.as_mut_ptr().cast();
    // SAFETY: the buffer holds a SID of ten sub-authorities (8 bytes of header, 4 each), which this writes.
    unsafe {
        assert!(
            InitializeSid(p, &SECURITY_APP_PACKAGE_AUTHORITY, 10) != 0,
            "InitializeSid failed: {}",
            last_error()
        );
        *GetSidSubAuthority(p, 0) = SECURITY_CAPABILITY_BASE_RID as u32;
        *GetSidSubAuthority(p, 1) = CAPABILITY_APP_RID;
        for (i, w) in digest.as_chunks::<4>().0.iter().enumerate() {
            *GetSidSubAuthority(p, 2 + i as u32) = u32::from_le_bytes(*w);
        }
    }
    sid
}

/// This process's turn at what no two of the person's do at once, by a name that they share: a mutex of the session, held until this is dropped.
struct Turn(OwnedHandle);

impl Turn {
    /// How long another may hold it: whoever does has a call of the system to make, and one that ended gives it up.
    const MOST: u32 = 10_000;

    fn take(name: &str) -> Turn {
        let name = wide(std::ffi::OsStr::new(&format!(
            "Local\\apiclient.net.{name}"
        )));
        // SAFETY: a NUL-terminated name and the default security.
        let mutex = unsafe { CreateMutexW(std::ptr::null(), 0, name.as_ptr()) };
        let mutex = owned(mutex, "CreateMutexW");
        // SAFETY: a mutex that this process owns the handle of.
        let got = unsafe { WaitForSingleObject(mutex.as_raw_handle(), Turn::MOST) };
        assert!(
            matches!(got, WAIT_OBJECT_0 | WAIT_ABANDONED),
            "another process makes the AppContainer profile since {} ms: {got:#x}",
            Turn::MOST
        );
        Turn(mutex)
    }
}

impl Drop for Turn {
    fn drop(&mut self) {
        // SAFETY: this thread holds it since `take`.
        let is_given = unsafe { ReleaseMutex(self.0.as_raw_handle()) };
        assert!(is_given != 0, "ReleaseMutex failed: {}", last_error());
    }
}

/// HRESULT_FROM_WIN32(ERROR_ALREADY_EXISTS), CreateAppContainerProfile's answer for a registered profile.
const PROFILE_EXISTS: i32 = 0x8007_00B7_u32 as i32;

/// The package SID of `program`'s profile, `apiclient.net.` and 16 bytes of the SHA-256 of its path, as
/// sandbox_win.cc's GetAppContainerProfileName names one by its program's hash so that a grant on a file holds
/// for later runs. CreateProfile registers it once (userenv's
/// CreateAppContainerProfile) and later runs derive from its name (DeriveAppContainerSidFromAppContainerName). It stands for good, as
/// Chromium's does. One that another process is making meanwhile is neither made nor there (ERROR_BAD_ENVIRONMENT, and a program that is not
/// found), so two browsers that begin at once take turns.
fn package_sid(program: &Path) -> Vec<u8> {
    let path: Vec<u8> = program
        .as_os_str()
        .encode_wide()
        .flat_map(u16::to_le_bytes)
        .collect();
    let digest = EvpMd::Sha256.digest(&path);
    let hex: String = digest[..16].iter().map(|b| format!("{b:02x}")).collect();
    let name = wide(std::ffi::OsStr::new(&format!("apiclient.net.{hex}")));
    let display = wide(std::ffi::OsStr::new("APIClient network process"));
    let userenv = SystemModule::load("userenv.dll");
    type Create = unsafe extern "system" fn(
        *const u16,
        *const u16,
        *const u16,
        *const SID_AND_ATTRIBUTES,
        u32,
        *mut PSID,
    ) -> i32;
    // SAFETY: userenv.h's signatures of the two exports.
    let (create, derive): (
        Create,
        unsafe extern "system" fn(*const u16, *mut PSID) -> i32,
    ) = unsafe {
        (
            userenv.export(b"CreateAppContainerProfile\0"),
            userenv.export(b"DeriveAppContainerSidFromAppContainerName\0"),
        )
    };
    let _turn = Turn::take(&hex);
    let mut sid: PSID = std::ptr::null_mut();
    // SAFETY: NUL-terminated names, no capabilities, and a writable SID slot.
    let mut hr = unsafe {
        create(
            name.as_ptr(),
            display.as_ptr(),
            display.as_ptr(),
            std::ptr::null(),
            0,
            &mut sid,
        )
    };
    if hr == PROFILE_EXISTS {
        // SAFETY: a NUL-terminated name and a writable SID slot.
        hr = unsafe { derive(name.as_ptr(), &mut sid) };
    }
    assert!(
        hr >= 0 && !sid.is_null(),
        "the network role's AppContainer profile: {hr:#x}"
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

/// winbase.h's PROCESS_CREATION_ALL_APPLICATION_PACKAGES_OPT_OUT.
const ALL_APPLICATION_PACKAGES_OPT_OUT: u32 = 1;

/// The two process creation attributes that put a program in its container: its SECURITY_CAPABILITIES and the
/// opt-out of every app package's grants. The SIDs they point at live here, behind the box's stable address.
pub(super) struct CreationAttributes {
    pub(super) capabilities: SECURITY_CAPABILITIES,
    pub(super) all_application_packages: u32,
    _package: Vec<u8>,
    _sids: Vec<Vec<u8>>,
    _attrs: Vec<SID_AND_ATTRIBUTES>,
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

    /// SecurityCapabilities, as StartupInformationHelper sets it for a profile with low privilege enabled.
    pub(super) fn creation_attributes(&self) -> Box<CreationAttributes> {
        let mut package = self.package.clone();
        let mut sids = self.capabilities.clone();
        let mut attrs: Vec<SID_AND_ATTRIBUTES> = sids
            .iter_mut()
            .map(|c| SID_AND_ATTRIBUTES {
                Sid: c.as_mut_ptr().cast(),
                Attributes: SE_GROUP_ENABLED as u32,
            })
            .collect();
        let capabilities = SECURITY_CAPABILITIES {
            AppContainerSid: package.as_mut_ptr().cast(),
            Capabilities: attrs.as_mut_ptr(),
            CapabilityCount: attrs.len() as u32,
            Reserved: 0,
        };
        // The vectors' heap buffers do not move with the vectors.
        Box::new(CreationAttributes {
            capabilities,
            all_application_packages: ALL_APPLICATION_PACKAGES_OPT_OUT,
            _package: package,
            _sids: sids,
            _attrs: attrs,
        })
    }

    /// BuildImpersonationToken: the initial token for the program's main thread, an AppContainer token over
    /// `token` duplicated for impersonation, with the DACL the kernel gave the AppContainer token, which a
    /// duplicate made here would otherwise take from this process's default DACL. It is an ordinary
    /// AppContainer token, as Chromium's is, since no call marks a token low-privilege: until lockdown the
    /// program also reads what every app package may.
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

    /// Grants this container's package `access` to the file `path`, or to the directory `path` and everything
    /// beneath it (network_sandbox.cc's MaybeGrantAccessToDataPath, inheriting to objects and containers),
    /// beside its DACL's other entries. The grant stays on the object, as an installer's ACL does.
    pub(super) fn grant(&self, path: &Path, access: u32) {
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
            grfInheritance: if path.is_dir() {
                SUB_CONTAINERS_AND_OBJECTS_INHERIT
            } else {
                0
            },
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
