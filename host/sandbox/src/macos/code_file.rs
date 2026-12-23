//! `crate::CodeFile` on macOS: the bytes in the spawner's memory, which it sends each program.
//!
//! Named residual. Not covered: one copy of the code for all programs. A page of a file runs there only under a code signature that
//! covers it. Next diff builds: the compiled engine signed with the app and handed over open, as linux/code_file.rs does. Its
//! absence shows as each engine process holding the compiled engine's size in private memory.

use std::path::Path;

pub(crate) struct CodeFile(Vec<u8>);

impl CodeFile {
    pub(crate) fn open(path: &Path) -> std::io::Result<CodeFile> {
        std::fs::read(path).map(CodeFile)
    }

    pub(crate) fn of(bytes: &[u8]) -> std::io::Result<CodeFile> {
        Ok(CodeFile(bytes.to_vec()))
    }

    pub(crate) fn read_at(&self, buf: &mut [u8], at: u64) -> std::io::Result<usize> {
        let from = usize::try_from(at).map_or(self.0.len(), |at| at.min(self.0.len()));
        let n = buf.len().min(self.0.len() - from);
        buf[..n].copy_from_slice(&self.0[from..from + n]);
        Ok(n)
    }

    pub(crate) fn sent(&self) -> Vec<u8> {
        self.0.clone()
    }
}
