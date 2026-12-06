//! BoringSSL's SSLAEADContext (ssl/ssl_aead_ctx.cc) for TLS 1.3: one direction's record AEAD, its 12-byte fixed
//! IV and its sequence number. A record's nonce is the IV XORed with the 64-bit sequence number, and its
//! additional data is the record header (RFC 8446 §5.2 Record Payload Protection, §5.3 Per-Record Nonce).
//!
//! Named residual. Not covered: TLS 1.2's record protection (AES-GCM's explicit nonce, ChaCha20-Poly1305's XOR
//! nonce over a sequence-type-version-length AD, and the CBC-HMAC-SHA1 suites with a constant-time MAC check).
//! Next diff: the TLS 1.2 handshake builds them, CBC ported from crypto/cipher/tls_cbc.cc. Their absence shows as
//! a server that negotiates TLS 1.2 completing with Chrome and failing here.

use aes_gcm::aead::{AeadInOut, KeyInit};
use aes_gcm::{Aes128Gcm, Aes256Gcm};
use chacha20poly1305::ChaCha20Poly1305;

/// RFC 8446 §B.4 cipher suites, with their AEAD key lengths.
pub const TLS1_3_AES_128_GCM_SHA256: u16 = 0x1301;
pub const TLS1_3_AES_256_GCM_SHA384: u16 = 0x1302;
pub const TLS1_3_CHACHA20_POLY1305_SHA256: u16 = 0x1303;

/// The AEAD tag every TLS 1.3 suite appends (RFC 5116 §5.1, RFC 8439 §2.8).
pub const TAG_LEN: usize = 16;

enum Aead {
    Aes128Gcm(Box<Aes128Gcm>),
    Aes256Gcm(Box<Aes256Gcm>),
    ChaCha20Poly1305(Box<ChaCha20Poly1305>),
}

/// A record whose tag did not verify, or whose length cannot hold one: bad_record_mac.
#[derive(Debug, PartialEq, Eq)]
pub struct BadRecordMac;

/// The sequence number would wrap (RFC 8446 §5.3): the connection must end instead, with internal_error.
#[derive(Debug, PartialEq, Eq)]
pub struct SequenceExhausted;

pub struct SslAeadContext {
    aead: Aead,
    fixed_iv: [u8; 12],
    sequence: u64,
}

impl SslAeadContext {
    /// The AEAD key length `suite` takes (tls13_set_traffic_key's EVP_AEAD_key_length).
    pub fn key_len(suite: u16) -> usize {
        match suite {
            TLS1_3_AES_128_GCM_SHA256 => 16,
            TLS1_3_AES_256_GCM_SHA384 | TLS1_3_CHACHA20_POLY1305_SHA256 => 32,
            _ => panic!("{suite:#06x} is not a TLS 1.3 suite this client offers"),
        }
    }

    /// SSLAEADContext::Create for TLS 1.3 from a traffic key and IV (tls13_enc::traffic_key), sequence 0.
    pub fn tls13(suite: u16, key: &[u8], iv: &[u8]) -> Self {
        assert_eq!(
            key.len(),
            Self::key_len(suite),
            "the traffic key is the suite's key length"
        );
        let aead = match suite {
            TLS1_3_AES_128_GCM_SHA256 => Aead::Aes128Gcm(Box::new(
                Aes128Gcm::new_from_slice(key).expect("16-byte key"),
            )),
            TLS1_3_AES_256_GCM_SHA384 => Aead::Aes256Gcm(Box::new(
                Aes256Gcm::new_from_slice(key).expect("32-byte key"),
            )),
            _ => Aead::ChaCha20Poly1305(Box::new(
                ChaCha20Poly1305::new_from_slice(key).expect("32-byte key"),
            )),
        };
        Self {
            aead,
            fixed_iv: iv.try_into().expect("a TLS 1.3 IV is 12 bytes"),
            sequence: 0,
        }
    }

    pub fn sequence(&self) -> u64 {
        self.sequence
    }

    fn nonce(&self) -> [u8; 12] {
        let mut nonce = self.fixed_iv;
        for (n, s) in nonce[4..].iter_mut().zip(self.sequence.to_be_bytes()) {
            *n ^= s;
        }
        nonce
    }

    /// tls_seal_record's and tls_open_record's check before a record: the last sequence number is never used,
    /// so the count never wraps.
    fn check_sequence(&self) -> Result<(), SequenceExhausted> {
        if self.sequence == u64::MAX {
            Err(SequenceExhausted)
        } else {
            Ok(())
        }
    }

    /// Seals `inner` (TLSInnerPlaintext: content, type, padding) under `header`, the record header that carries
    /// it, whose length field the caller computed as `inner.len() + TAG_LEN`.
    pub fn seal(&mut self, header: &[u8; 5], inner: &[u8]) -> Result<Vec<u8>, SequenceExhausted> {
        debug_assert_eq!(
            usize::from(u16::from_be_bytes([header[3], header[4]])),
            inner.len() + TAG_LEN,
            "the header's length is the ciphertext's"
        );
        self.check_sequence()?;
        let nonce = self.nonce();
        let mut buf = inner.to_vec();
        let sealed = match &self.aead {
            Aead::Aes128Gcm(a) => a.encrypt_in_place(&nonce.into(), header, &mut buf),
            Aead::Aes256Gcm(a) => a.encrypt_in_place(&nonce.into(), header, &mut buf),
            Aead::ChaCha20Poly1305(a) => a.encrypt_in_place(&nonce.into(), header, &mut buf),
        };
        sealed.expect("a record no longer than 2^14 + 256 bytes seals");
        self.sequence += 1;
        Ok(buf)
    }

    /// Opens a record's `body` under its `header`: TLSInnerPlaintext, or bad_record_mac. The sequence number
    /// advances only on success.
    pub fn open(&mut self, header: &[u8; 5], body: &[u8]) -> Result<Vec<u8>, OpenError> {
        self.check_sequence()
            .map_err(OpenError::SequenceExhausted)?;
        if body.len() < TAG_LEN {
            return Err(OpenError::BadRecordMac(BadRecordMac));
        }
        let nonce = self.nonce();
        let mut buf = body.to_vec();
        let opened = match &self.aead {
            Aead::Aes128Gcm(a) => a.decrypt_in_place(&nonce.into(), header, &mut buf),
            Aead::Aes256Gcm(a) => a.decrypt_in_place(&nonce.into(), header, &mut buf),
            Aead::ChaCha20Poly1305(a) => a.decrypt_in_place(&nonce.into(), header, &mut buf),
        };
        opened.map_err(|_| OpenError::BadRecordMac(BadRecordMac))?;
        self.sequence += 1;
        Ok(buf)
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum OpenError {
    BadRecordMac(BadRecordMac),
    SequenceExhausted(SequenceExhausted),
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ssl::tls13_enc::{Digest, traffic_key};

    fn hex(s: &str) -> Vec<u8> {
        (0..s.len())
            .step_by(2)
            .map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap())
            .collect()
    }

    fn vector(name: &str) -> Vec<u8> {
        let data = include_str!("testdata/rfc8448_simple_1rtt_records.txt");
        let line = data
            .lines()
            .find(|l| l.split(' ').next() == Some(name))
            .expect("the vector is in the file");
        hex(line.split(' ').nth(1).unwrap())
    }

    /// RFC 8448 §3: each protected record it prints, sealed from its payload and inner content type and opened
    /// back, under the traffic secrets §3 derives (TLS_AES_128_GCM_SHA256); under the server's application
    /// secret its NewSessionTicket, application data and alert are sequence numbers 0, 1 and 2.
    #[test]
    fn rfc8448_records() {
        let server_hs = hex("b67b7d690cc16c4e75e54213cb2d37b4e9c912bcded9105d42befd59d391ad38");
        let client_hs = hex("b3eddb126e067f35a780b3abf45e2d8f3b1a950738f52e9600746a0e27a55a21");
        let server_ap = hex("a11af9f05531f856ad47116b45a950328204b4f44bfb6b3a4b4f1f3fcb631643");
        let ctx = |secret: &[u8]| {
            let (k, iv) = traffic_key(Digest::Sha256, secret, 16);
            SslAeadContext::tls13(TLS1_3_AES_128_GCM_SHA256, &k, &iv)
        };
        // (traffic secret, [(record name, inner content type)] in sequence order)
        type Direction<'a> = (&'a [u8], &'a [(&'a str, u8)]);
        let cases: [Direction; 3] = [
            (&server_hs, &[("server_handshake", 22)]),
            (&client_hs, &[("client_finished", 22)]),
            (
                &server_ap,
                &[
                    ("server_ticket", 22),
                    ("server_application", 23),
                    ("server_alert", 21),
                ],
            ),
        ];
        for (secret, names) in cases {
            let (mut sealer, mut opener) = (ctx(secret), ctx(secret));
            for &(name, ty) in names {
                let record = vector(&format!("{name}_record"));
                let mut inner = vector(&format!("{name}_payload"));
                inner.push(ty);
                let header: [u8; 5] = record[..5].try_into().unwrap();
                assert_eq!(
                    sealer.seal(&header, &inner).unwrap(),
                    record[5..],
                    "{name} seals to the RFC's record"
                );
                assert_eq!(
                    opener.open(&header, &record[5..]).unwrap(),
                    inner,
                    "{name} opens to its payload"
                );
            }
        }
    }

    /// A flipped bit anywhere fails the tag, and the sequence number stays.
    #[test]
    fn tampering_is_bad_record_mac() {
        let record = vector("client_finished_record");
        let header: [u8; 5] = record[..5].try_into().unwrap();
        let (k, iv) = traffic_key(
            Digest::Sha256,
            &hex("b3eddb126e067f35a780b3abf45e2d8f3b1a950738f52e9600746a0e27a55a21"),
            16,
        );
        let mut ctx = SslAeadContext::tls13(TLS1_3_AES_128_GCM_SHA256, &k, &iv);
        let mut body = record[5..].to_vec();
        body[3] ^= 1;
        assert_eq!(
            ctx.open(&header, &body),
            Err(OpenError::BadRecordMac(BadRecordMac))
        );
        assert_eq!(
            ctx.open(&header, &body[..15]),
            Err(OpenError::BadRecordMac(BadRecordMac))
        );
        assert_eq!(ctx.sequence(), 0);
        assert!(ctx.open(&header, &record[5..]).is_ok());
        ctx.sequence = u64::MAX;
        assert_eq!(
            ctx.open(&header, &record[5..]),
            Err(OpenError::SequenceExhausted(SequenceExhausted))
        );
    }

    #[test]
    fn chacha_and_aes256_round_trip() {
        for suite in [TLS1_3_AES_256_GCM_SHA384, TLS1_3_CHACHA20_POLY1305_SHA256] {
            let key = vec![9u8; SslAeadContext::key_len(suite)];
            let (mut a, mut b) = (
                SslAeadContext::tls13(suite, &key, &[3u8; 12]),
                SslAeadContext::tls13(suite, &key, &[3u8; 12]),
            );
            let header = [23, 3, 3, 0, 21];
            let sealed = a.seal(&header, b"hello").unwrap();
            assert_eq!(b.open(&header, &sealed).unwrap(), b"hello");
        }
    }
}
