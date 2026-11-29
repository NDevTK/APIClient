//! The alternate window station and desktop every sandboxed process starts on, as Chromium's
//! sandbox/win/src/window.cc makes them: a window station the OS names, with the current one's DACL, and a
//! desktop in it whose DACL is the current desktop's with RESTRICTED denied the rights that create windows,
//! hooks or menus, switch desktops or change the object, labelled low integrity. One pair per zone process,
//! made at the first spawn.
//!
//! user32.dll is loaded here at run time, never imported: the engine and network roles are this same binary
//! under win32k lockdown, where an import of user32 fails the process before main.
//!
//! A sandboxed process connects to its station and desktop when user32 initializes, which a role that uses
//! user32 does under its initial token, as Chromium's targets do through their imports: the final token
//! holds RESTRICTED among the SIDs of its second check, which the desktop's deny entry names.

use std::sync::OnceLock;

use windows_sys::Win32::Foundation::{ERROR_ACCESS_DENIED, GENERIC_READ, HANDLE};
use windows_sys::Win32::Security::Authorization::{
    DENY_ACCESS, EXPLICIT_ACCESS_W, GRANT_ACCESS, GetSecurityInfo, NO_MULTIPLE_TRUSTEE,
    SE_WINDOW_OBJECT, SetEntriesInAclW, SetSecurityInfo, TRUSTEE_IS_SID,
    TRUSTEE_IS_WELL_KNOWN_GROUP, TRUSTEE_W,
};
use windows_sys::Win32::Security::{
    ACL, ACL_REVISION, AddMandatoryAce, DACL_SECURITY_INFORMATION, InitializeAcl,
    InitializeSecurityDescriptor, LABEL_SECURITY_INFORMATION, PSECURITY_DESCRIPTOR,
    SECURITY_ATTRIBUTES, SECURITY_DESCRIPTOR, SetSecurityDescriptorDacl, WinBuiltinAnyPackageSid,
    WinLowLabelSid, WinRestrictedCodeSid, WinWorldSid,
};
use windows_sys::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW};
use windows_sys::Win32::System::StationsAndDesktops::{
    DESKTOP_CREATEMENU, DESKTOP_CREATEWINDOW, DESKTOP_HOOKCONTROL, DESKTOP_JOURNALPLAYBACK,
    DESKTOP_JOURNALRECORD, DESKTOP_READOBJECTS, DESKTOP_SWITCHDESKTOP, HDESK, HWINSTA, UOI_NAME,
};
use windows_sys::Win32::System::Threading::GetCurrentThreadId;

use super::spawn::well_known;
use super::{last_error, wide};

/// winuser.h's window station rights CreateAltWindowStation asks for.
const WINSTA_READATTRIBUTES: u32 = 0x0002;
const WINSTA_CREATEDESKTOP: u32 = 0x0008;
/// winnt.h's standard rights.
const DELETE: u32 = 0x0001_0000;
const READ_CONTROL: u32 = 0x0002_0000;
const WRITE_DAC: u32 = 0x0004_0000;
const WRITE_OWNER: u32 = 0x0008_0000;
const GENERIC_ALL: u32 = 0x1000_0000;
/// winnt.h's SECURITY_DESCRIPTOR_REVISION.
const SD_REVISION: u32 = 1;

/// window.cc's kDesktopDenyMask, denied to RESTRICTED on the desktop.
const DESKTOP_DENY: u32 = WRITE_DAC
    | WRITE_OWNER
    | DELETE
    | DESKTOP_CREATEMENU
    | DESKTOP_CREATEWINDOW
    | DESKTOP_HOOKCONTROL
    | DESKTOP_JOURNALPLAYBACK
    | DESKTOP_JOURNALRECORD
    | DESKTOP_SWITCHDESKTOP;

/// The user32 entries this file calls, resolved from a run-time load.
struct User32 {
    get_process_window_station: unsafe extern "system" fn() -> HWINSTA,
    create_window_station:
        unsafe extern "system" fn(*const u16, u32, u32, *const SECURITY_ATTRIBUTES) -> HWINSTA,
    get_thread_desktop: unsafe extern "system" fn(u32) -> HDESK,
    set_process_window_station: unsafe extern "system" fn(HWINSTA) -> i32,
    create_desktop: unsafe extern "system" fn(
        *const u16,
        *const u16,
        *const core::ffi::c_void,
        u32,
        u32,
        *const SECURITY_ATTRIBUTES,
    ) -> HDESK,
    get_user_object_information:
        unsafe extern "system" fn(HANDLE, i32, *mut core::ffi::c_void, u32, *mut u32) -> i32,
}

/// The export `sym` (NUL-terminated) of the loaded module `m` as the function pointer type `T`.
///
/// # Safety
/// `T` is the export's own signature.
unsafe fn export<T: Copy>(m: windows_sys::Win32::Foundation::HMODULE, sym: &[u8]) -> T {
    // SAFETY: `sym` is NUL-terminated and `m` a loaded module.
    let p = unsafe { GetProcAddress(m, sym.as_ptr()) }.unwrap_or_else(|| {
        panic!(
            "user32.dll exports no {}",
            String::from_utf8_lossy(&sym[..sym.len() - 1])
        )
    });
    assert!(
        size_of::<T>() == size_of_val(&p),
        "a function pointer type the size of GetProcAddress's"
    );
    // SAFETY: the caller states `T` is the export's signature, a function pointer of the same size.
    unsafe { std::mem::transmute_copy::<unsafe extern "system" fn() -> isize, T>(&p) }
}

fn user32() -> User32 {
    let name = wide(std::ffi::OsStr::new("user32.dll"));
    // SAFETY: a NUL-terminated name; the module stays loaded for the process.
    let m = unsafe { LoadLibraryW(name.as_ptr()) };
    assert!(!m.is_null(), "user32.dll did not load: {}", last_error());
    // SAFETY: each field's type is the named export's signature (winuser.h).
    unsafe {
        User32 {
            get_process_window_station: export(m, b"GetProcessWindowStation\0"),
            create_window_station: export(m, b"CreateWindowStationW\0"),
            get_thread_desktop: export(m, b"GetThreadDesktop\0"),
            set_process_window_station: export(m, b"SetProcessWindowStation\0"),
            create_desktop: export(m, b"CreateDesktopW\0"),
            get_user_object_information: export(m, b"GetUserObjectInformationW\0"),
        }
    }
}

/// A user object's name (GetUserObjectInformationW's UOI_NAME), without its NUL.
fn object_name(u: &User32, h: HANDLE) -> Vec<u16> {
    let mut buf = vec![0u16; 256];
    let mut n = 0u32;
    // SAFETY: `buf` is writable for its byte length.
    let ok = unsafe {
        (u.get_user_object_information)(
            h,
            UOI_NAME,
            buf.as_mut_ptr().cast(),
            (buf.len() * 2) as u32,
            &mut n,
        )
    };
    assert!(
        ok != 0,
        "GetUserObjectInformationW failed: {}",
        last_error()
    );
    let len = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    buf.truncate(len);
    buf
}

/// `h`'s DACL (GetSecurityInfo), and the descriptor holding it, which the caller frees with LocalFree.
fn dacl_of(h: HANDLE) -> (*mut ACL, PSECURITY_DESCRIPTOR) {
    let mut dacl: *mut ACL = std::ptr::null_mut();
    let mut sd: PSECURITY_DESCRIPTOR = std::ptr::null_mut();
    // SAFETY: writable out-pointers; only the DACL is asked for.
    let r = unsafe {
        GetSecurityInfo(
            h,
            SE_WINDOW_OBJECT,
            DACL_SECURITY_INFORMATION,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            &mut dacl,
            std::ptr::null_mut(),
            &mut sd,
        )
    };
    assert!(r == 0, "GetSecurityInfo on a window object failed: {r}");
    (dacl, sd)
}

fn trustee(sid: &mut [u8]) -> TRUSTEE_W {
    TRUSTEE_W {
        pMultipleTrustee: std::ptr::null_mut(),
        MultipleTrusteeOperation: NO_MULTIPLE_TRUSTEE,
        TrusteeForm: TRUSTEE_IS_SID,
        TrusteeType: TRUSTEE_IS_WELL_KNOWN_GROUP,
        ptstrName: sid.as_mut_ptr().cast(),
    }
}

/// An absolute descriptor over `dacl`, which must outlive it.
fn descriptor(dacl: *const ACL) -> Box<SECURITY_DESCRIPTOR> {
    // SAFETY: an all-zero descriptor, initialized next.
    let mut sd: Box<SECURITY_DESCRIPTOR> = Box::new(unsafe { std::mem::zeroed() });
    let p: PSECURITY_DESCRIPTOR = (&mut *sd as *mut SECURITY_DESCRIPTOR).cast();
    // SAFETY: `p` names the boxed descriptor; `dacl` outlives its use.
    unsafe {
        assert!(
            InitializeSecurityDescriptor(p, SD_REVISION) != 0,
            "InitializeSecurityDescriptor failed: {}",
            last_error()
        );
        assert!(
            SetSecurityDescriptorDacl(p, 1, dacl, 0) != 0,
            "SetSecurityDescriptorDacl failed: {}",
            last_error()
        );
    }
    sd
}

/// alternate_desktop.cc's UpdateDesktopIntegrity, as acl.cc's SetObjectIntegrityLabel writes it: the
/// desktop's mandatory label lowered to low integrity, the sandboxed processes' own, with no inheritance and
/// no policy flags, so a low-integrity process's connection is not a write up. The handle holds WRITE_OWNER,
/// which setting a label needs.
fn label_low(desktop: HDESK) {
    let mut low = well_known(WinLowLabelSid);
    let mut acl = [0u64; 16];
    let len = size_of_val(&acl) as u32;
    let p: *mut ACL = acl.as_mut_ptr().cast();
    // SAFETY: `acl` is writable for `len` bytes, room for the header and one label ACE with its SID; `low`
    // is a SID buffer live for the calls.
    unsafe {
        assert!(
            InitializeAcl(p, len, ACL_REVISION) != 0,
            "InitializeAcl failed: {}",
            last_error()
        );
        assert!(
            AddMandatoryAce(p, ACL_REVISION, 0, 0, low.as_mut_ptr().cast()) != 0,
            "AddMandatoryAce failed: {}",
            last_error()
        );
        let r = SetSecurityInfo(
            desktop as HANDLE,
            SE_WINDOW_OBJECT,
            LABEL_SECURITY_INFORMATION,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            std::ptr::null(),
            p,
        );
        assert!(r == 0, "labelling the alternate desktop low failed: {r}");
    }
}

/// The alternate desktop's full name, `<window station>\<desktop>`, for STARTUPINFO's lpDesktop, NUL-ended.
pub(super) fn alternate_desktop() -> &'static [u16] {
    static NAME: OnceLock<Vec<u16>> = OnceLock::new();
    NAME.get_or_init(|| {
        let u = user32();
        // CreateAltWindowStation: the current station's DACL, and a name the OS chooses.
        // SAFETY: user32 calls over handles this process holds.
        let current = unsafe { (u.get_process_window_station)() };
        assert!(
            !current.is_null(),
            "GetProcessWindowStation failed: {}",
            last_error()
        );
        let (dacl, sd_mem) = dacl_of(current);
        let sd = descriptor(dacl);
        let sa = SECURITY_ATTRIBUTES {
            nLength: size_of::<SECURITY_ATTRIBUTES>() as u32,
            lpSecurityDescriptor: (&*sd as *const SECURITY_DESCRIPTOR).cast_mut().cast(),
            bInheritHandle: 0,
        };
        // SAFETY: `sa` and its descriptor are live for the call.
        let mut winsta = unsafe {
            (u.create_window_station)(
                std::ptr::null(),
                0,
                GENERIC_READ | WINSTA_CREATEDESKTOP,
                &sa,
            )
        };
        if winsta.is_null() && last_error().raw_os_error() == Some(ERROR_ACCESS_DENIED as i32) {
            // SAFETY: as above.
            winsta = unsafe {
                (u.create_window_station)(
                    std::ptr::null(),
                    0,
                    WINSTA_READATTRIBUTES | WINSTA_CREATEDESKTOP,
                    &sa,
                )
            };
        }
        assert!(
            !winsta.is_null(),
            "CreateWindowStationW failed: {}",
            last_error()
        );
        // SAFETY: GetSecurityInfo's descriptor, freed once.
        unsafe { windows_sys::Win32::Foundation::LocalFree(sd_mem) };
        // CreateAltDesktop: the current desktop's DACL with RESTRICTED denied DESKTOP_DENY; a NULL DACL first
        // becomes one granting everyone and every app package, so the deny is not its only entry.
        // SAFETY: the calling thread's desktop.
        let desk = unsafe { (u.get_thread_desktop)(GetCurrentThreadId()) };
        assert!(!desk.is_null(), "GetThreadDesktop failed: {}", last_error());
        let (old, desk_sd_mem) = dacl_of(desk);
        let mut world = well_known(WinWorldSid);
        let mut packages = well_known(WinBuiltinAnyPackageSid);
        let mut restricted = well_known(WinRestrictedCodeSid);
        let mut entries: Vec<EXPLICIT_ACCESS_W> = Vec::new();
        if old.is_null() {
            for sid in [&mut packages, &mut world] {
                entries.push(EXPLICIT_ACCESS_W {
                    grfAccessPermissions: GENERIC_ALL,
                    grfAccessMode: GRANT_ACCESS,
                    grfInheritance: 0,
                    Trustee: trustee(sid),
                });
            }
        }
        entries.push(EXPLICIT_ACCESS_W {
            grfAccessPermissions: DESKTOP_DENY,
            grfAccessMode: DENY_ACCESS,
            grfInheritance: 0,
            Trustee: trustee(&mut restricted),
        });
        let mut acl: *mut ACL = std::ptr::null_mut();
        // SAFETY: the entries and their SIDs are live; the new ACL is LocalAlloc'd and kept for the process.
        let r = unsafe { SetEntriesInAclW(entries.len() as u32, entries.as_ptr(), old, &mut acl) };
        assert!(r == 0, "SetEntriesInAclW failed: {r}");
        // SAFETY: GetSecurityInfo's descriptor, freed once; `old` is not read after.
        unsafe { windows_sys::Win32::Foundation::LocalFree(desk_sd_mem) };
        let dsd = descriptor(acl);
        let dsa = SECURITY_ATTRIBUTES {
            nLength: size_of::<SECURITY_ATTRIBUTES>() as u32,
            lpSecurityDescriptor: (&*dsd as *const SECURITY_DESCRIPTOR).cast_mut().cast(),
            bInheritHandle: 0,
        };
        let name = wide(std::ffi::OsStr::new(&format!(
            "sbox_alternate_desktop_0x{:X}",
            std::process::id()
        )));
        // The desktop is created in the process's current window station, so the new one is current for it.
        // SAFETY: station handles this process holds.
        let switched = unsafe { (u.set_process_window_station)(winsta) };
        assert!(
            switched != 0,
            "SetProcessWindowStation to the alternate station failed: {}",
            last_error()
        );
        // SAFETY: `dsa` and its descriptor are live for the call.
        let desktop = unsafe {
            (u.create_desktop)(
                name.as_ptr(),
                std::ptr::null(),
                std::ptr::null(),
                0,
                DESKTOP_CREATEWINDOW | DESKTOP_READOBJECTS | READ_CONTROL | WRITE_DAC | WRITE_OWNER,
                &dsa,
            )
        };
        let created = last_error();
        // SAFETY: as above.
        let back = unsafe { (u.set_process_window_station)(current) };
        assert!(
            back != 0,
            "SetProcessWindowStation back failed: {}",
            last_error()
        );
        assert!(!desktop.is_null(), "CreateDesktopW failed: {created}");
        label_low(desktop);
        let mut full = object_name(&u, winsta);
        full.push(u16::from(b'\\'));
        full.extend(object_name(&u, desktop));
        full.push(0);
        // The station, the desktop and the desktop's ACL stay for the process: every later spawn names them.
        std::mem::forget(dsd);
        full
    })
}
