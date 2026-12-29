//! A key in memory of its own, which the system leaves out of the image of this process that it writes as that crashes, and which is overwritten before it
//! is given back.

use std::alloc::{Layout, alloc_zeroed, dealloc, handle_alloc_error};
use std::ptr::NonNull;

use crypto::mem::openssl_cleanse;

use crate::backend;
use crate::os_crypt::Key;

/// No system of ours has larger pages, and the calls are for whole ones.
const PAGE: Layout = match Layout::from_size_align(1 << 14, 1 << 14) {
    Ok(page) => page,
    Err(_) => panic!("a page is a power of two"),
};

pub struct Secret(NonNull<Key>);

// SAFETY: it owns its memory, and gives others a shared reference alone.
unsafe impl Send for Secret {}

impl Secret {
    /// That key, which is overwritten where it was.
    pub fn of(from: &mut Key) -> Secret {
        // SAFETY: the layout has a size.
        let page = NonNull::new(unsafe { alloc_zeroed(PAGE) });
        let page = page
            .unwrap_or_else(|| handle_alloc_error(PAGE))
            .cast::<Key>();
        backend::platform::leaves_out(page.as_ptr().cast(), PAGE.size(), true);
        // SAFETY: the page is larger than a key, and is this one's.
        unsafe { page.write(*from) };
        openssl_cleanse(from);
        Secret(page)
    }
}

impl std::ops::Deref for Secret {
    type Target = Key;

    fn deref(&self) -> &Key {
        // SAFETY: it was written as it was made, and stands as long as this.
        unsafe { self.0.as_ref() }
    }
}

impl Drop for Secret {
    fn drop(&mut self) {
        // SAFETY: nobody else has it, and the page was allocated so.
        unsafe {
            openssl_cleanse(self.0.as_mut());
            backend::platform::leaves_out(self.0.as_ptr().cast(), PAGE.size(), false);
            dealloc(self.0.as_ptr().cast(), PAGE);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_key_goes_from_where_it_was() {
        let mut key = [7; 32];
        let secret = Secret::of(&mut key);
        assert_eq!((*secret, key), ([7; 32], [0; 32]));
        #[cfg(target_os = "linux")]
        assert!(
            flags(secret.0.as_ptr() as usize).contains(" dd"),
            "it is in a dump"
        );
    }

    /// What the system says of the memory at this address: proc_pid_smaps(5), "VmFlags".
    #[cfg(target_os = "linux")]
    fn flags(at: usize) -> String {
        let all = std::fs::read_to_string("/proc/self/smaps").expect("it is there");
        let mut is_its = false;
        for line in all.lines() {
            let span = line.split(' ').next().and_then(|of| of.split_once('-'));
            let hex = |of| usize::from_str_radix(of, 16).ok();
            if let Some((from, to)) = span.and_then(|(a, b)| Some((hex(a)?, hex(b)?))) {
                is_its = (from..to).contains(&at);
            } else if is_its && line.starts_with("VmFlags") {
                return line.to_owned();
            }
        }
        panic!("no memory is there");
    }
}
