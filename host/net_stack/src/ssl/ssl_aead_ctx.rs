//! BoringSSL's SSLAEADContext (ssl/ssl_aead_ctx.cc): one direction's record protection, its fixed IV and its
//! sequence number. TLS 1.3 XORs the IV with the sequence number and authenticates the record header (RFC 8446
//! §5.2 Record Payload Protection, §5.3 Per-Record Nonce). TLS 1.2 authenticates the sequence number, type,
//! version and plaintext length: AES-GCM prepends a 4-byte fixed IV to an explicit 8-byte nonce carried in the
//! record (RFC 5288 §3), ChaCha20-Poly1305 XORs as TLS 1.3 does (RFC 7905 §2), and the CBC suites MAC then
//! encrypt under a random explicit IV (tls_cbc.rs).

use aes_gcm::aead::{AeadInOut, KeyInit};
use aes_gcm::{Aes128Gcm, Aes256Gcm};
use chacha20poly1305::ChaCha20Poly1305;

use super::tls_cbc::TlsCbcSha1;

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
    CbcSha1(Box<TlsCbcSha1>),
}

/// How a record's nonce is formed (xor_fixed_nonce_, variable_nonce_included_in_record_).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Nonce {
    /// The 12-byte fixed IV XORed with the sequence number.
    XorFixed,
    /// TLS 1.2 AES-GCM: the 4-byte fixed IV, then 8 explicit bytes sent before the ciphertext (the sequence
    /// number when sealing).
    ExplicitGcm,
    /// TLS 1.2 CBC: a random 16-byte IV sent before the ciphertext.
    RandomIv,
}

/// The sequence number would wrap (RFC 8446 §5.3): the connection must end instead, with internal_error.
#[derive(Debug, PartialEq, Eq)]
pub struct SequenceExhausted;

pub struct SslAeadContext {
    aead: Aead,
    fixed_iv: Vec<u8>,
    nonce: Nonce,
    sequence: u64,
}

/// TLS 1.2 suites this client offers, by their AEADs (RFC 5288, RFC 5289, RFC 7905, RFC 5246 Appendix A.5).
pub fn tls12_is_gcm(suite: u16) -> bool {
    matches!(suite, 0xc02b | 0xc02f | 0xc02c | 0xc030 | 0x009c | 0x009d)
}

pub fn tls12_is_chacha20_poly1305(suite: u16) -> bool {
    matches!(suite, 0xcca8 | 0xcca9)
}

pub fn tls12_is_cbc(suite: u16) -> bool {
    matches!(suite, 0xc013 | 0xc014 | 0x002f | 0x0035)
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
        assert_eq!(iv.len(), 12, "a TLS 1.3 IV is 12 bytes");
        Self {
            aead,
            fixed_iv: iv.to_vec(),
            nonce: Nonce::XorFixed,
            sequence: 0,
        }
    }

    /// ssl_cipher_get_evp_aead's key, MAC key and fixed IV lengths for a TLS 1.2 suite (the key block's parts,
    /// RFC 5246 §6.3): AES-GCM 16 or 32 with a 4-byte fixed IV, ChaCha20-Poly1305 32 with a 12-byte IV, and
    /// the CBC suites a 20-byte HMAC-SHA1 key and a 16- or 32-byte AES key with no fixed IV.
    pub fn tls12_key_lengths(suite: u16) -> (usize, usize, usize) {
        match suite {
            0xc02b | 0xc02f | 0x009c => (16, 0, 4),
            0xc02c | 0xc030 | 0x009d => (32, 0, 4),
            0xcca8 | 0xcca9 => (32, 0, 12),
            0xc013 | 0x002f => (16, 20, 0),
            0xc014 | 0x0035 => (32, 20, 0),
            _ => panic!("{suite:#06x} is not a TLS 1.2 suite this client offers"),
        }
    }

    /// SSLAEADContext::Create for TLS 1.2 from the key block's parts, sequence 0.
    pub fn tls12(suite: u16, key: &[u8], mac_key: &[u8], fixed_iv: &[u8]) -> Self {
        assert_eq!(
            (key.len(), mac_key.len(), fixed_iv.len()),
            Self::tls12_key_lengths(suite),
            "the key block's parts are the suite's lengths"
        );
        let (aead, nonce) = if tls12_is_cbc(suite) {
            (
                Aead::CbcSha1(Box::new(TlsCbcSha1::new(mac_key, key))),
                Nonce::RandomIv,
            )
        } else if tls12_is_chacha20_poly1305(suite) {
            (
                Aead::ChaCha20Poly1305(Box::new(
                    ChaCha20Poly1305::new_from_slice(key).expect("32-byte key"),
                )),
                Nonce::XorFixed,
            )
        } else if key.len() == 16 {
            (
                Aead::Aes128Gcm(Box::new(
                    Aes128Gcm::new_from_slice(key).expect("16-byte key"),
                )),
                Nonce::ExplicitGcm,
            )
        } else {
            (
                Aead::Aes256Gcm(Box::new(
                    Aes256Gcm::new_from_slice(key).expect("32-byte key"),
                )),
                Nonce::ExplicitGcm,
            )
        };
        Self {
            aead,
            fixed_iv: fixed_iv.to_vec(),
            nonce,
            sequence: 0,
        }
    }

    /// The bytes a TLS 1.2 record adds to `len` bytes of plaintext (SSLAEADContext::MaxOverhead and SuffixLen):
    /// the explicit nonce or IV, and the tag or the MAC with padding.
    pub fn tls12_sealed_len(&self, len: usize) -> usize {
        match self.nonce {
            Nonce::XorFixed => len + TAG_LEN,
            Nonce::ExplicitGcm => 8 + len + TAG_LEN,
            Nonce::RandomIv => TlsCbcSha1::sealed_len(len),
        }
    }

    /// GetAdditionalData for TLS 1.2 (RFC 5246 §6.2.3.3): the sequence number, type and version, and for an
    /// AEAD the plaintext length; the CBC suite adds the length itself once the padding is removed.
    fn tls12_ad(&self, content_type: u8, version: u16, len: Option<usize>) -> Vec<u8> {
        let mut ad = self.sequence.to_be_bytes().to_vec();
        ad.push(content_type);
        ad.extend_from_slice(&version.to_be_bytes());
        if let Some(len) = len {
            ad.extend_from_slice(&(len as u16).to_be_bytes());
        }
        ad
    }

    /// The 12-byte AEAD nonce for this record, from the fixed IV and, for explicit nonces, `explicit`.
    fn aead_nonce(&self, explicit: &[u8]) -> [u8; 12] {
        let mut nonce = [0u8; 12];
        match self.nonce {
            Nonce::XorFixed => {
                nonce.copy_from_slice(&self.fixed_iv);
                for (n, s) in nonce[4..].iter_mut().zip(self.sequence.to_be_bytes()) {
                    *n ^= s;
                }
            }
            Nonce::ExplicitGcm => {
                nonce[..4].copy_from_slice(&self.fixed_iv);
                nonce[4..].copy_from_slice(explicit);
            }
            Nonce::RandomIv => unreachable!("a CBC suite has no AEAD nonce"),
        }
        nonce
    }

    /// Seals one TLS 1.2 record's `plaintext` of `content_type` under `version`: the record body, its explicit
    /// nonce or IV first.
    pub fn seal_tls12(
        &mut self,
        content_type: u8,
        version: u16,
        plaintext: &[u8],
    ) -> Result<Vec<u8>, SequenceExhausted> {
        self.check_sequence()?;
        let out = if let Aead::CbcSha1(cbc) = &self.aead {
            let mut iv = [0u8; 16];
            rand_core::Rng::fill_bytes(&mut rand_core::UnwrapErr(getrandom::SysRng), &mut iv);
            let ad: [u8; 11] = self
                .tls12_ad(content_type, version, None)
                .try_into()
                .expect("11 bytes");
            cbc.seal(&iv, &ad, plaintext)
        } else {
            let explicit = self.sequence.to_be_bytes();
            let nonce = self.aead_nonce(&explicit);
            let ad = self.tls12_ad(content_type, version, Some(plaintext.len()));
            let mut buf = plaintext.to_vec();
            let sealed = match &self.aead {
                Aead::Aes128Gcm(a) => a.encrypt_in_place(&nonce.into(), &ad, &mut buf),
                Aead::Aes256Gcm(a) => a.encrypt_in_place(&nonce.into(), &ad, &mut buf),
                Aead::ChaCha20Poly1305(a) => a.encrypt_in_place(&nonce.into(), &ad, &mut buf),
                Aead::CbcSha1(_) => unreachable!("handled above"),
            };
            sealed.expect("a record no longer than 2^14 bytes seals");
            if self.nonce == Nonce::ExplicitGcm {
                [&explicit[..], &buf].concat()
            } else {
                buf
            }
        };
        self.sequence += 1;
        Ok(out)
    }

    /// Opens one TLS 1.2 record `body` of `content_type` under `version`, or bad_record_mac for a body too short
    /// for its nonce and tag or one that does not verify. The sequence number advances only on success.
    pub fn open_tls12(
        &mut self,
        content_type: u8,
        version: u16,
        body: &[u8],
    ) -> Result<Vec<u8>, OpenError> {
        self.check_sequence()
            .map_err(OpenError::SequenceExhausted)?;
        let opened = if let Aead::CbcSha1(cbc) = &self.aead {
            if body.len() < 16 {
                return Err(OpenError::BadPacketLength);
            }
            let (iv, ciphertext) = body.split_at(16);
            let ad: [u8; 11] = self
                .tls12_ad(content_type, version, None)
                .try_into()
                .expect("11 bytes");
            cbc.open(iv.try_into().expect("16 bytes"), &ad, ciphertext)
                .map_err(|_| OpenError::BadDecrypt)?
        } else {
            let explicit_len = if self.nonce == Nonce::ExplicitGcm {
                8
            } else {
                0
            };
            if body.len() < explicit_len + TAG_LEN {
                return Err(OpenError::BadPacketLength);
            }
            let (explicit, ciphertext) = body.split_at(explicit_len);
            let nonce = self.aead_nonce(explicit);
            let ad = self.tls12_ad(content_type, version, Some(ciphertext.len() - TAG_LEN));
            let mut buf = ciphertext.to_vec();
            let opened = match &self.aead {
                Aead::Aes128Gcm(a) => a.decrypt_in_place(&nonce.into(), &ad, &mut buf),
                Aead::Aes256Gcm(a) => a.decrypt_in_place(&nonce.into(), &ad, &mut buf),
                Aead::ChaCha20Poly1305(a) => a.decrypt_in_place(&nonce.into(), &ad, &mut buf),
                Aead::CbcSha1(_) => unreachable!("handled above"),
            };
            opened.map_err(|_| OpenError::BadDecrypt)?;
            buf
        };
        self.sequence += 1;
        Ok(opened)
    }

    pub fn sequence(&self) -> u64 {
        self.sequence
    }

    fn nonce(&self) -> [u8; 12] {
        debug_assert_eq!(self.nonce, Nonce::XorFixed, "a TLS 1.3 record's nonce");
        self.aead_nonce(&[])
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
            Aead::CbcSha1(_) => unreachable!("TLS 1.3 has no CBC suite"),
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
            return Err(OpenError::BadPacketLength);
        }
        let nonce = self.nonce();
        let mut buf = body.to_vec();
        let opened = match &self.aead {
            Aead::Aes128Gcm(a) => a.decrypt_in_place(&nonce.into(), header, &mut buf),
            Aead::Aes256Gcm(a) => a.decrypt_in_place(&nonce.into(), header, &mut buf),
            Aead::ChaCha20Poly1305(a) => a.decrypt_in_place(&nonce.into(), header, &mut buf),
            Aead::CbcSha1(_) => unreachable!("TLS 1.3 has no CBC suite"),
        };
        opened.map_err(|_| OpenError::BadDecrypt)?;
        self.sequence += 1;
        Ok(buf)
    }
}

/// Why SSLAEADContext::Open refused a record. The first two are bad_record_mac, told apart by the reason
/// BoringSSL queues: a body shorter than the explicit nonce and tag (SSL_R_BAD_PACKET_LENGTH) or one that does
/// not verify (CIPHER_R_BAD_DECRYPT).
#[derive(Debug, PartialEq, Eq)]
pub enum OpenError {
    BadPacketLength,
    BadDecrypt,
    SequenceExhausted(SequenceExhausted),
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::crypto::fipsmodule::digest::EvpMd;
    use crate::ssl::tls13_enc::traffic_key;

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
            let (k, iv) = traffic_key(EvpMd::Sha256, secret, 16);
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
            EvpMd::Sha256,
            &hex("b3eddb126e067f35a780b3abf45e2d8f3b1a950738f52e9600746a0e27a55a21"),
            16,
        );
        let mut ctx = SslAeadContext::tls13(TLS1_3_AES_128_GCM_SHA256, &k, &iv);
        let mut body = record[5..].to_vec();
        body[3] ^= 1;
        assert_eq!(ctx.open(&header, &body), Err(OpenError::BadDecrypt));
        assert_eq!(
            ctx.open(&header, &body[..15]),
            Err(OpenError::BadPacketLength)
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

    /// RFC 5288 §3 and RFC 5246 §6.2.3.3: a TLS 1.2 AES-GCM record is the 8-byte explicit nonce (the sequence
    /// number) then the ciphertext and tag, under the fixed IV and the explicit nonce, authenticating the
    /// sequence number, type, version and plaintext length. ChaCha20-Poly1305 (RFC 7905 §2) sends no explicit
    /// nonce and XORs the sequence number into its 12-byte IV.
    #[test]
    fn tls12_aead_layout() {
        let key = [5u8; 16];
        let mut ctx = SslAeadContext::tls12(0xc02f, &key, &[], &[1, 2, 3, 4]);
        ctx.sequence = 7;
        let body = ctx.seal_tls12(23, 0x0303, b"hello").unwrap();
        assert_eq!(body[..8], 7u64.to_be_bytes());
        let mut buf = body[8..].to_vec();
        let nonce = [1, 2, 3, 4, 0, 0, 0, 0, 0, 0, 0, 7];
        let ad = [0, 0, 0, 0, 0, 0, 0, 7, 23, 3, 3, 0, 5];
        Aes128Gcm::new_from_slice(&key)
            .unwrap()
            .decrypt_in_place(&nonce.into(), &ad, &mut buf)
            .unwrap();
        assert_eq!(buf, b"hello");
        let mut opener = SslAeadContext::tls12(0xc02f, &key, &[], &[1, 2, 3, 4]);
        opener.sequence = 7;
        assert_eq!(opener.open_tls12(23, 0x0303, &body).unwrap(), b"hello");
        assert_eq!(
            opener.open_tls12(23, 0x0303, &body),
            Err(OpenError::BadDecrypt),
            "the sequence number is authenticated"
        );

        let key = [6u8; 32];
        let iv = [9u8; 12];
        let mut ctx = SslAeadContext::tls12(0xcca8, &key, &[], &iv);
        ctx.sequence = 1;
        let body = ctx.seal_tls12(22, 0x0303, b"abc").unwrap();
        assert_eq!(body.len(), 3 + TAG_LEN);
        let mut nonce = iv;
        nonce[11] ^= 1;
        let mut buf = body.clone();
        ChaCha20Poly1305::new_from_slice(&key)
            .unwrap()
            .decrypt_in_place(
                &nonce.into(),
                &[0, 0, 0, 0, 0, 0, 0, 1, 22, 3, 3, 0, 3],
                &mut buf,
            )
            .unwrap();
        assert_eq!(buf, b"abc");
    }

    /// Every TLS 1.2 suite seals and opens at its lengths; a flipped bit, a truncated body or a wrong type fails.
    #[test]
    fn tls12_suites_round_trip() {
        for suite in [
            0xc02b, 0xc02f, 0xc02c, 0xc030, 0xcca9, 0xcca8, 0xc013, 0xc014, 0x009c, 0x009d, 0x002f,
            0x0035,
        ] {
            let (k, m, f) = SslAeadContext::tls12_key_lengths(suite);
            let make = || SslAeadContext::tls12(suite, &vec![1; k], &vec![2; m], &vec![3; f]);
            let (mut sealer, mut opener) = (make(), make());
            for len in [0, 1, 15, 16, 300] {
                let data = vec![0x42; len];
                let body = sealer.seal_tls12(23, 0x0303, &data).unwrap();
                assert_eq!(
                    body.len(),
                    sealer.tls12_sealed_len(len),
                    "{suite:#06x} {len}"
                );
                let mut bad = body.clone();
                *bad.last_mut().unwrap() ^= 1;
                assert!(make().open_tls12(23, 0x0303, &bad).is_err());
                assert_eq!(
                    opener.open_tls12(23, 0x0303, &body).unwrap(),
                    data,
                    "{suite:#06x} {len}"
                );
            }
            let body = sealer.seal_tls12(23, 0x0303, b"x").unwrap();
            assert!(
                opener.open_tls12(22, 0x0303, &body).is_err(),
                "the type is authenticated"
            );
            assert!(
                make()
                    .open_tls12(23, 0x0303, &body[..body.len() - 1])
                    .is_err()
            );
            assert!(make().open_tls12(23, 0x0303, &[]).is_err());
        }
    }
}
