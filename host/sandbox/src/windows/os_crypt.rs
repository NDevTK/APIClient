//! crate::os_crypt by CryptProtectData, as Chromium's components/os_crypt/sync/os_crypt_win.cc has it: the file has the key sealed by the login of the
//! person on this machine.

use std::path::Path;

use windows_sys::Win32::Security::Cryptography::{CRYPT_INTEGER_BLOB, CRYPTPROTECT_UI_FORBIDDEN};

use super::SystemModule;
use crate::os_crypt::{Keeper, Key, Keys, NoKey, drawn};
use crate::platform::replaces;

/// The signature that CryptProtectData and CryptUnprotectData have in common (dpapi.h): only the second parameter differs, and nothing is given there.
type Turns = unsafe extern "system" fn(
    *const CRYPT_INTEGER_BLOB,
    *const core::ffi::c_void,
    *const CRYPT_INTEGER_BLOB,
    *const core::ffi::c_void,
    *const core::ffi::c_void,
    u32,
    *mut CRYPT_INTEGER_BLOB,
) -> i32;

/// What the call of that name makes of `bytes`.
fn turned(call: &[u8], bytes: &[u8]) -> Result<Vec<u8>, String> {
    let crypt = SystemModule::load("crypt32.dll");
    // SAFETY: the signature of both exports.
    let turn: Turns = unsafe { crypt.export(call) };
    let from = CRYPT_INTEGER_BLOB {
        cbData: u32::try_from(bytes.len()).map_err(|_| "it is too long".to_owned())?,
        pbData: bytes.as_ptr().cast_mut(),
    };
    let mut to = CRYPT_INTEGER_BLOB {
        cbData: 0,
        pbData: std::ptr::null_mut(),
    };
    let none = std::ptr::null();
    // SAFETY: `from` names readable bytes, which the call does not write, and `to` is a live local.
    let is_done = unsafe {
        turn(
            &from,
            none,
            std::ptr::null(),
            none,
            none,
            CRYPTPROTECT_UI_FORBIDDEN,
            &mut to,
        )
    };
    if is_done == 0 {
        return Err(std::io::Error::last_os_error().to_string());
    }
    // SAFETY: the call gave so many bytes there, which are freed once, by LocalFree as dpapi.h says.
    unsafe {
        let bytes = std::slice::from_raw_parts(to.pbData, to.cbData as usize).to_vec();
        windows_sys::Win32::Foundation::LocalFree(to.pbData.cast());
        Ok(bytes)
    }
}

pub(crate) fn keys(file: &Path, _: bool) -> Result<Keys, NoKey> {
    let wrong = |why: String| format!("the key of the profile, {}, {why}", file.display());
    let key = match std::fs::read(file) {
        Ok(kept) => {
            // Windows gives it to this login on this machine, and to no other one ever.
            let key = turned(b"CryptUnprotectData\0", &kept)
                .map_err(|why| NoKey::ever(wrong(format!("is not given by Windows: {why}"))))?;
            Key::try_from(key).map_err(|_| NoKey::ever(wrong("is no key".to_owned())))?
        }
        Err(why) if why.kind() == std::io::ErrorKind::NotFound => return renewed(file),
        Err(why) => return Err(NoKey::now(wrong(format!("cannot be read: {why}")))),
    };
    Ok(of_system(key, false))
}

/// No key is in the file.
pub(crate) fn renewed(file: &Path) -> Result<Keys, NoKey> {
    let key = drawn();
    let kept = turned(b"CryptProtectData\0", &key);
    let made = kept.and_then(|kept| replaces(file, &kept).map_err(|why| why.to_string()));
    made.map_err(|why| {
        NoKey::now(format!(
            "the key of the profile, {}, cannot be made: {why}",
            file.display()
        ))
    })?;
    Ok(of_system(key, true))
}

fn of_system(key: Key, is_new: bool) -> Keys {
    Keys {
        key,
        keeper: Keeper::System,
        before: None,
        is_new,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_key_stands_in_the_file_as_windows_seals_it() {
        let file = std::env::temp_dir().join(format!("os-crypt-{}", std::process::id()));
        let first = keys(&file, false).expect("a key");
        let kept = std::fs::read(&file).expect("it is there");
        assert!(kept.len() > 32 && !kept.windows(8).any(|of| of == &first.key[..8]));
        let same = keys(&file, false).expect("the same");
        assert_eq!(
            (same.key, same.is_new, first.is_new),
            (first.key, false, true)
        );
        std::fs::write(&file, b"no key").expect("it is ours");
        assert!(keys(&file, false).is_err_and(|no| no.is_lost));
        let other = crate::os_crypt::keys_anew(&file).expect("another").key;
        assert_ne!(other, first.key);
        assert_eq!(keys(&file, false).expect("the same").key, other);
        std::fs::remove_file(&file).expect("it is ours");
    }
}
