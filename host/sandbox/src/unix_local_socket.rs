//! local_socket.rs on Linux and macOS: an AF_UNIX stream socket in a new directory of the temporary one, since a
//! profile may lie on a file system that holds no socket and its path may pass sun_path's length, as Chromium's
//! process_singleton_posix.cc places its own.

use std::os::unix::fs::{DirBuilderExt, MetadataExt};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};

pub(crate) struct Listener {
    socket: UnixListener,
    dir: PathBuf,
    address: String,
}

impl Listener {
    pub(crate) fn bind() -> std::io::Result<Listener> {
        let mut nonce = [0u8; 8];
        crate::platform::fill_random(&mut nonce);
        let dir =
            std::env::temp_dir().join(format!("apiclient-{:016x}", u64::from_le_bytes(nonce)));
        std::fs::DirBuilder::new().mode(0o700).create(&dir)?;
        let at = dir.join("SingletonSocket");
        let bound = UnixListener::bind(&at).and_then(|socket| {
            let address = at.to_str().filter(|a| !a.contains('\n')).ok_or_else(|| {
                std::io::Error::other("the temporary directory's path is not one line of text")
            })?;
            Ok((socket, address.to_owned()))
        });
        match bound {
            Ok((socket, address)) => Ok(Listener {
                socket,
                dir,
                address,
            }),
            Err(e) => {
                let _ = std::fs::remove_dir_all(&dir);
                Err(e)
            }
        }
    }

    pub(crate) fn address(&self) -> &str {
        &self.address
    }

    pub(crate) fn accept(&self) -> std::io::Result<UnixStream> {
        self.socket.accept().map(|(s, _)| s)
    }
}

impl Drop for Listener {
    fn drop(&mut self) {
        // The temporary directory's own cleaning may have removed it.
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

pub(crate) fn connect(address: &str) -> std::io::Result<UnixStream> {
    let dir = Path::new(address)
        .parent()
        .ok_or(std::io::ErrorKind::InvalidInput)?;
    // SAFETY: reads this process's own effective user.
    let me = unsafe { libc::geteuid() };
    if std::fs::symlink_metadata(dir)?.uid() != me {
        return Err(std::io::ErrorKind::PermissionDenied.into());
    }
    UnixStream::connect(address)
}
