//! Chromium net/base/upload_bytes_element_reader.cc at 155.0.8059.84, as UploadOwnedBytesElementReader: one
//! element of a request body, bytes held in memory.

pub struct UploadBytesElementReader {
    bytes: Vec<u8>,
    offset: usize,
}

impl UploadBytesElementReader {
    pub fn new(bytes: Vec<u8>) -> Self {
        Self { bytes, offset: 0 }
    }

    /// Init: rewinds. In-memory bytes are ready at once.
    pub fn init(&mut self) {
        self.offset = 0;
    }

    pub fn get_content_length(&self) -> u64 {
        self.bytes.len() as u64
    }

    pub fn bytes_remaining(&self) -> u64 {
        (self.bytes.len() - self.offset) as u64
    }

    /// Read: as many of the remaining bytes as fit `buf`; how many were copied.
    pub fn read(&mut self, buf: &mut [u8]) -> usize {
        let n = buf.len().min(self.bytes.len() - self.offset);
        buf[..n].copy_from_slice(&self.bytes[self.offset..self.offset + n]);
        self.offset += n;
        n
    }
}
