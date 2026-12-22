//! Chromium net/base/upload_progress.h at 159.0.8154.112: how much of a request body has been read for sending.

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct UploadProgress {
    position: u64,
    size: u64,
}

impl UploadProgress {
    pub fn new(position: u64, size: u64) -> Self {
        Self { position, size }
    }

    pub fn size(&self) -> u64 {
        self.size
    }

    pub fn position(&self) -> u64 {
        self.position
    }
}
