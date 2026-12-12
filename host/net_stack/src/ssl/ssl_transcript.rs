//! The handshake transcript (RFC 8446 §4.4.1 The Transcript Hash), as BoringSSL's ssl/ssl_transcript.cc keeps
//! it: every handshake message is buffered until the server's choice of cipher suite names the hash, then
//! hashed as it arrives. A HelloRetryRequest replaces ClientHello1 with a synthetic message_hash message.

use sha2::{Digest as _, Sha256, Sha384};

use super::tls13_enc::Digest;

/// RFC 8446 §4 HandshakeType message_hash.
const SSL3_MT_MESSAGE_HASH: u8 = 254;

#[derive(Clone)]
enum Hasher {
    Sha256(Sha256),
    Sha384(Sha384),
}

impl Hasher {
    fn new(digest: Digest) -> Self {
        match digest {
            Digest::Sha256 => Hasher::Sha256(Sha256::new()),
            Digest::Sha384 => Hasher::Sha384(Sha384::new()),
        }
    }

    fn update(&mut self, data: &[u8]) {
        match self {
            Hasher::Sha256(h) => h.update(data),
            Hasher::Sha384(h) => h.update(data),
        }
    }

    fn digest(&self) -> Digest {
        match self {
            Hasher::Sha256(_) => Digest::Sha256,
            Hasher::Sha384(_) => Digest::Sha384,
        }
    }

    /// The hash of everything so far, leaving the running state as it was (EVP_MD_CTX_copy_ex, then Final).
    fn finish_copy(&self) -> Vec<u8> {
        match self.clone() {
            Hasher::Sha256(h) => h.finalize().to_vec(),
            Hasher::Sha384(h) => h.finalize().to_vec(),
        }
    }
}

/// SSLTranscript. The buffer holds the raw messages until it is freed; the hash runs once its digest is known.
#[derive(Clone, Default)]
pub struct SslTranscript {
    buffer: Option<Vec<u8>>,
    hash: Option<Hasher>,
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
    pub fn init_hash(&mut self, digest: Digest) {
        if self.hash.as_ref().is_some_and(|h| h.digest() == digest) {
            return;
        }
        let buffer = self
            .buffer
            .as_ref()
            .expect("the hash starts while the transcript is still buffered");
        let mut hash = Hasher::new(digest);
        hash.update(buffer);
        self.hash = Some(hash);
    }

    /// SSLTranscript::FreeBuffer.
    pub fn free_buffer(&mut self) {
        self.buffer = None;
    }

    /// SSLTranscript::Digest: the hash in use, once init_hash chose it.
    pub fn digest(&self) -> Option<Digest> {
        self.hash.as_ref().map(Hasher::digest)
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
        self.hash = Some(Hasher::new(digest));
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
    pub fn hash_with(&self, digest: Digest, parts: &[&[u8]]) -> Vec<u8> {
        let mut hash = match &self.hash {
            Some(h) if h.digest() == digest => h.clone(),
            _ => {
                let buffer = self.buffer.as_ref().unwrap_or_else(|| {
                    panic!("the transcript is neither buffered nor hashed under {digest:?}")
                });
                let mut h = Hasher::new(digest);
                h.update(buffer);
                h
            }
        };
        for p in parts {
            hash.update(p);
        }
        hash.finish_copy()
    }

    /// SSLTranscript::GetHash: the hash of the messages so far.
    pub fn get_hash(&self) -> Vec<u8> {
        self.hash
            .as_ref()
            .expect("a transcript hash is read after init_hash")
            .finish_copy()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn buffered_until_init_hash() {
        let mut t = SslTranscript::new();
        t.update(b"client hello");
        t.init_hash(Digest::Sha384);
        t.update(b"server hello");
        assert_eq!(
            t.get_hash(),
            Digest::Sha384.hash(b"client helloserver hello")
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
            Digest::Sha384.hash(b"client helloserver hello!")
        );
    }

    /// RFC 8446 §4.4.1: Transcript-Hash(ClientHello1, HelloRetryRequest, ...) =
    /// Hash(message_hash || 00 00 Hash.length || Hash(ClientHello1) || HelloRetryRequest || ...).
    #[test]
    fn hello_retry_request() {
        let mut t = SslTranscript::new();
        t.update(b"ch1");
        t.init_hash(Digest::Sha256);
        t.update_for_hello_retry_request();
        t.update(b"hrr");
        let mut expected = vec![254, 0, 0, 32];
        expected.extend(Digest::Sha256.hash(b"ch1"));
        expected.extend(b"hrr");
        assert_eq!(t.get_hash(), Digest::Sha256.hash(&expected));
    }
}
