//! The handshake transcript (RFC 8446 §4.4.1 The Transcript Hash), as BoringSSL's ssl/ssl_transcript.cc keeps
//! it: every handshake message is buffered until the server's choice of cipher suite names the hash, then
//! hashed as it arrives. A HelloRetryRequest replaces ClientHello1 with a synthetic message_hash message.

use crate::crypto::fipsmodule::digest::{EvpMd, EvpMdCtx};

/// RFC 8446 §4 HandshakeType message_hash.
const SSL3_MT_MESSAGE_HASH: u8 = 254;

/// SSLTranscript. The buffer holds the raw messages until it is freed; the hash runs once its digest is known.
#[derive(Clone, Default)]
pub struct SslTranscript {
    buffer: Option<Vec<u8>>,
    hash: Option<EvpMdCtx>,
}

impl SslTranscript {
    /// SSLTranscript::Init: an empty buffer and no hash.
    pub fn new() -> Self {
        Self {
            buffer: Some(Vec::new()),
            hash: None,
        }
    }

    /// SSLTranscript::InitHash: starts the hash the negotiated suite names over what was buffered. The buffer
    /// stays, for TLS 1.2's client CertificateVerify, until free_buffer.
    pub fn init_hash(&mut self, digest: EvpMd) {
        if self.hash.as_ref().is_some_and(|h| h.md() == digest) {
            return;
        }
        let buffer = self
            .buffer
            .as_ref()
            .expect("the hash starts while the transcript is still buffered");
        let mut hash = EvpMdCtx::new(digest);
        hash.update(buffer);
        self.hash = Some(hash);
    }

    /// SSLTranscript::FreeBuffer.
    pub fn free_buffer(&mut self) {
        self.buffer = None;
    }

    /// SSLTranscript::Digest: the hash in use, once init_hash chose it.
    pub fn digest(&self) -> Option<EvpMd> {
        self.hash.as_ref().map(EvpMdCtx::md)
    }

    /// SSLTranscript::Update: one whole handshake message (type, length, body).
    pub fn update(&mut self, message: &[u8]) {
        if let Some(buffer) = &mut self.buffer {
            buffer.extend_from_slice(message);
        }
        if let Some(hash) = &mut self.hash {
            hash.update(message);
        }
    }

    /// SSLTranscript::UpdateForHelloRetryRequest (RFC 8446 §4.4.1): the transcript so far, ClientHello1, becomes
    /// message_hash(Hash(ClientHello1)), and the buffer is emptied.
    pub fn update_for_hello_retry_request(&mut self) {
        let old_hash = self.get_hash();
        if let Some(buffer) = &mut self.buffer {
            buffer.clear();
        }
        let digest = self
            .digest()
            .expect("a HelloRetryRequest follows init_hash");
        self.hash = Some(EvpMdCtx::new(digest));
        let header = [
            SSL3_MT_MESSAGE_HASH,
            0,
            0,
            u8::try_from(old_hash.len()).expect("a hash is at most 64 bytes"),
        ];
        self.update(&header);
        self.update(&old_hash);
    }

    /// SSLTranscript::CopyToHashContext, then `parts` hashed after it: the running hash when it is `digest`'s,
    /// else the buffer hashed under `digest`.
    pub fn hash_with(&self, digest: EvpMd, parts: &[&[u8]]) -> Vec<u8> {
        let mut hash = match &self.hash {
            Some(h) if h.md() == digest => h.clone(),
            _ => {
                let buffer = self.buffer.as_ref().unwrap_or_else(|| {
                    panic!("the transcript is neither buffered nor hashed under {digest:?}")
                });
                let mut h = EvpMdCtx::new(digest);
                h.update(buffer);
                h
            }
        };
        for p in parts {
            hash.update(p);
        }
        hash.finish()
    }

    /// SSLTranscript::GetHash: the hash of the messages so far.
    pub fn get_hash(&self) -> Vec<u8> {
        self.hash
            .as_ref()
            .expect("a transcript hash is read after init_hash")
            .clone()
            .finish()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn buffered_until_init_hash() {
        let mut t = SslTranscript::new();
        t.update(b"client hello");
        t.init_hash(EvpMd::Sha384);
        t.update(b"server hello");
        assert_eq!(
            t.get_hash(),
            EvpMd::Sha384.digest(b"client helloserver hello")
        );
        assert_eq!(
            t.get_hash(),
            t.get_hash(),
            "reading the hash leaves it running"
        );
        t.free_buffer();
        t.update(b"!");
        assert_eq!(
            t.get_hash(),
            EvpMd::Sha384.digest(b"client helloserver hello!")
        );
    }

    /// RFC 8446 §4.4.1: Transcript-Hash(ClientHello1, HelloRetryRequest, ...) =
    /// Hash(message_hash || 00 00 Hash.length || Hash(ClientHello1) || HelloRetryRequest || ...).
    #[test]
    fn hello_retry_request() {
        let mut t = SslTranscript::new();
        t.update(b"ch1");
        t.init_hash(EvpMd::Sha256);
        t.update_for_hello_retry_request();
        t.update(b"hrr");
        let mut expected = vec![254, 0, 0, 32];
        expected.extend(EvpMd::Sha256.digest(b"ch1"));
        expected.extend(b"hrr");
        assert_eq!(t.get_hash(), EvpMd::Sha256.digest(&expected));
    }
}
