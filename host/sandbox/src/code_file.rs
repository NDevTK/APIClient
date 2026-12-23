//! The compiled code sandboxed programs run, as one file they all map: the bytes that were checked are the bytes that run, since
//! no process can write them from the moment `open` or `of` returns. The spawner hands a program the file already open
//! (`Spec::code`), so its sandbox grants no path.

use std::path::Path;

use crate::backend;

pub struct CodeFile(pub(crate) backend::CodeFile);

impl CodeFile {
    /// The bytes `path` holds now.
    pub fn open(path: &Path) -> std::io::Result<CodeFile> {
        backend::CodeFile::open(path).map(CodeFile)
    }

    /// `bytes`, for code this process made.
    pub fn of(bytes: &[u8]) -> std::io::Result<CodeFile> {
        backend::CodeFile::of(bytes).map(CodeFile)
    }

    /// Hands `sink` every byte in order.
    pub fn read(&self, sink: &mut dyn FnMut(&[u8])) -> std::io::Result<()> {
        let mut buf = vec![0u8; 1 << 20];
        let mut at = 0u64;
        loop {
            let n = self.0.read_at(&mut buf, at)?;
            if n == 0 {
                return Ok(());
            }
            sink(&buf[..n]);
            at += n as u64;
        }
    }

    /// What the spawner sends the program itself, empty where the program is handed the file.
    pub fn sent(&self) -> Vec<u8> {
        self.0.sent()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_bytes_are_those_the_path_held() {
        let path = std::env::temp_dir().join(format!("code-file-{}", std::process::id()));
        let was: Vec<u8> = (0..3_000_000u32).map(|i| i as u8).collect();
        std::fs::write(&path, &was).expect("a scratch file");
        let code = CodeFile::open(&path).expect("a file that is there");
        // Windows refuses the write while it is open, and elsewhere it reaches no copy.
        let written = std::fs::write(&path, b"other");
        assert_eq!(written.is_err(), cfg!(windows));
        let mut now = Vec::new();
        code.read(&mut |b| now.extend_from_slice(b))
            .expect("its bytes");
        assert!(now == was);
        drop(code);
        std::fs::remove_file(&path).expect("the scratch file goes");
    }
}
