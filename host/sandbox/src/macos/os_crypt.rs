//! crate::os_crypt by the login Keychain, through the calls of Keychain Services that Chromium's crypto/apple/keychain_seckeychain.cc makes.

use std::ffi::{c_char, c_void};
use std::path::Path;

use crate::os_crypt::{Key, Keys, LABEL, NoKey, beside_file, drawn};

type OsStatus = i32;
/// SecBase.h's errSecItemNotFound.
const NOT_FOUND: OsStatus = -25300;
const ACCOUNT: &str = "APIClient";

#[link(name = "Security", kind = "framework")]
unsafe extern "C" {
    fn SecKeychainSetUserInteractionAllowed(is_allowed: u8) -> OsStatus;
    fn SecKeychainFindGenericPassword(
        keychain: *const c_void,
        service_length: u32,
        service: *const c_char,
        account_length: u32,
        account: *const c_char,
        length: *mut u32,
        password: *mut *mut c_void,
        item: *mut *mut c_void,
    ) -> OsStatus;
    fn SecKeychainAddGenericPassword(
        keychain: *mut c_void,
        service_length: u32,
        service: *const c_char,
        account_length: u32,
        account: *const c_char,
        length: u32,
        password: *const c_void,
        item: *mut *mut c_void,
    ) -> OsStatus;
    fn SecKeychainItemDelete(item: *mut c_void) -> OsStatus;
    fn SecKeychainItemFreeContent(attributes: *mut c_void, password: *mut c_void) -> OsStatus;
}

#[link(name = "CoreFoundation", kind = "framework")]
unsafe extern "C" {
    fn CFRelease(of: *const c_void);
}

/// None where the Keychain has none of ours.
fn found() -> Result<Option<Key>, NoKey> {
    let (mut length, mut password) = (0, std::ptr::null_mut());
    // SAFETY: both names are readable for the lengths beside them, the two results are live locals, and the default keychain is asked.
    let status = unsafe {
        SecKeychainFindGenericPassword(
            std::ptr::null(),
            LABEL.len() as u32,
            LABEL.as_ptr().cast(),
            ACCOUNT.len() as u32,
            ACCOUNT.as_ptr().cast(),
            &mut length,
            &mut password,
            std::ptr::null_mut(),
        )
    };
    match status {
        0 => {}
        NOT_FOUND => return Ok(None),
        status => {
            return Err(NoKey::now(format!(
                "the Keychain does not give the key: {status}"
            )));
        }
    }
    // SAFETY: the call gave so many bytes at `password`, which are the caller's until they are freed.
    let bytes = unsafe { std::slice::from_raw_parts(password.cast::<u8>(), length as usize) };
    let key = Key::try_from(bytes);
    // SAFETY: what the call gave, freed once; it has no attributes.
    unsafe { SecKeychainItemFreeContent(std::ptr::null_mut(), password) };
    match key {
        Ok(key) => Ok(Some(key)),
        Err(_) => {
            let why = "what the Keychain has under this browser's name is no key";
            Err(NoKey::ever(why.to_owned()))
        }
    }
}

pub(crate) fn keys(file: &Path, asks: bool) -> Result<Keys, NoKey> {
    // SAFETY: a setting of this process.
    unsafe { SecKeychainSetUserInteractionAllowed(asks.into()) };
    match found()? {
        Some(key) => beside_file(Some((key, false)), file),
        None => added(file),
    }
}

/// The item that is there, if there is one, goes.
pub(crate) fn renewed(file: &Path) -> Result<Keys, NoKey> {
    let mut item = std::ptr::null_mut();
    // SAFETY: as in `found`, of which the item alone is asked, a live local. What the call gives of that is released once.
    unsafe {
        SecKeychainSetUserInteractionAllowed(0);
        let status = SecKeychainFindGenericPassword(
            std::ptr::null(),
            LABEL.len() as u32,
            LABEL.as_ptr().cast(),
            ACCOUNT.len() as u32,
            ACCOUNT.as_ptr().cast(),
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            &mut item,
        );
        if status == 0 {
            // Where it stays, `added` says that one is there.
            SecKeychainItemDelete(item);
            CFRelease(item);
        }
    }
    added(file)
}

fn added(file: &Path) -> Result<Keys, NoKey> {
    let key = drawn();
    // SAFETY: the names and the key are readable for the lengths beside them; the item is not asked for.
    let status = unsafe {
        SecKeychainAddGenericPassword(
            std::ptr::null_mut(),
            LABEL.len() as u32,
            LABEL.as_ptr().cast(),
            ACCOUNT.len() as u32,
            ACCOUNT.as_ptr().cast(),
            key.len() as u32,
            key.as_ptr().cast(),
            std::ptr::null_mut(),
        )
    };
    match status {
        0 => beside_file(Some((key, true)), file),
        status => Err(NoKey::now(format!(
            "the Keychain does not take a key: {status}"
        ))),
    }
}
