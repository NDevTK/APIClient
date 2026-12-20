//! A TLS 1.2 server for tests, written from RFC 5246 §7.4's messages: it reads a client's ClientHello and
//! second flight, and computes the server's ECDHE (X25519) messages, Finished and record keys for them. The
//! client under test is net_stack's own (ssl/handshake_client.rs's rows, and the network process's pool over a
//! loopback socket), so every message it reads back is asserted rather than refused: a malformed client flight
//! is the test's failure.

use p256::ecdsa::SigningKey;

use crate::crypto::curve25519::curve25519::{x25519, x25519_public_from_private};
use crate::crypto::fipsmodule::digest::EvpMd;
use crate::ssl::cipher_suites::tls12_cipher;
use crate::ssl::handshake_client::{
    NAMED_CURVE_TYPE, SSL3_MT_CLIENT_KEY_EXCHANGE, SSL3_MT_SERVER_HELLO, SSL3_MT_SERVER_HELLO_DONE,
    SSL3_MT_SERVER_KEY_EXCHANGE,
};
use crate::ssl::ssl_aead_ctx::SslAeadContext;
use crate::ssl::ssl_config::TLS1_2_VERSION;
use crate::ssl::t1_enc::tls1_prf;
use crate::ssl::tls13_both::{
    SSL3_MT_CERTIFICATE, SSL3_MT_FINISHED, SSL3_MT_NEW_SESSION_TICKET, handshake_message,
};
use crate::test::rsa_private::RsaPrivateKey;

/// A DER TLV: `tag`, the definite length of `body`, and `body`.
pub fn der(tag: u8, body: &[u8]) -> Vec<u8> {
    let mut v = vec![tag];
    match body.len() {
        n @ 0..128 => v.push(n as u8),
        n @ 128..256 => v.extend([0x81, n as u8]),
        n => v.extend([0x82, (n >> 8) as u8, n as u8]),
    }
    v.extend(body);
    v
}

/// A Certificate whose TBSCertificate holds only what ssl_cert reads: version, serial, the four skipped
/// fields (empty), `spki`, and `extensions` if any.
pub fn certificate_der(spki: &[u8], extensions: Option<&[u8]>) -> Vec<u8> {
    let mut tbs = der(0xa0, &der(0x02, &[2]));
    tbs.extend(der(0x02, &[1]));
    for _ in 0..4 {
        tbs.extend(der(0x30, &[]));
    }
    tbs.extend(spki);
    if let Some(e) = extensions {
        tbs.extend(der(0xa3, &der(0x30, e)));
    }
    let mut cert = der(0x30, &tbs);
    cert.extend(der(0x30, &[]));
    cert.extend(der(0x03, &[0]));
    der(0x30, &cert)
}

/// A SubjectPublicKeyInfo of the EC `point` on the curve `curve_oid` (RFC 5480 §2).
pub fn ec_spki(curve_oid: &[u8], point: &[u8]) -> Vec<u8> {
    let algorithm = der(
        0x30,
        &[
            der(0x06, &[0x2a, 0x86, 0x48, 0xce, 0x3d, 0x02, 0x01]),
            der(0x06, curve_oid),
        ]
        .concat(),
    );
    der(
        0x30,
        &[algorithm, der(0x03, &[&[0][..], point].concat())].concat(),
    )
}

pub const PRIME256V1: &[u8] = &[0x2a, 0x86, 0x48, 0xce, 0x3d, 0x03, 0x01, 0x07];

/// A TLS 1.2 plaintext record of `content_type` (RFC 5246 §6.2.1).
pub fn record(content_type: u8, payload: &[u8]) -> Vec<u8> {
    let mut r = vec![content_type, 3, 3];
    r.extend((payload.len() as u16).to_be_bytes());
    r.extend(payload);
    r
}

/// The tests' P-256 server key, whose scalar is 7 repeated.
pub fn p256_key() -> SigningKey {
    SigningKey::from_slice(&[7u8; 32]).expect("a P-256 scalar")
}

/// What the server signs its ServerKeyExchange with: an RSA key (PKCS #1 v1.5) or a P-256 key (ECDSA).
pub enum ServerKey {
    Rsa(RsaPrivateKey),
    P256(SigningKey),
}

/// One handshake's server: the client's random and session ID, the server's randomness and X25519 share, and
/// the transcript.
pub struct Tls12Server {
    pub client_random: [u8; 32],
    pub client_session_id: Vec<u8>,
    pub server_random: [u8; 32],
    pub ecdhe: [u8; 32],
    pub transcript: Vec<u8>,
    /// After finish_flight: the opener of the client's records, and both sides' verify_data.
    pub client_opener: Option<SslAeadContext>,
    pub verify_data: (Vec<u8>, Vec<u8>),
}

impl Default for Tls12Server {
    fn default() -> Self {
        Self::new()
    }
}

impl Tls12Server {
    /// A server with a fixed random and X25519 key, before any ClientHello.
    pub fn new() -> Self {
        let mut server_random = [0x42u8; 32];
        server_random[0] = 1;
        Self {
            client_random: [0; 32],
            client_session_id: Vec::new(),
            server_random,
            ecdhe: [9u8; 32],
            transcript: Vec::new(),
            client_opener: None,
            verify_data: (Vec::new(), Vec::new()),
        }
    }

    /// The server's message: it enters the transcript and is returned as a plaintext record.
    pub fn send(&mut self, msg: Vec<u8>) -> Vec<u8> {
        self.transcript.extend(&msg);
        record(22, &msg)
    }

    pub fn server_hello(&mut self, suite: u16, extensions: &[(u16, &[u8])]) -> Vec<u8> {
        self.server_hello_with_id(&[0x33; 32], suite, extensions)
    }

    pub fn server_hello_with_id(
        &mut self,
        session_id: &[u8],
        suite: u16,
        extensions: &[(u16, &[u8])],
    ) -> Vec<u8> {
        let random = self.server_random;
        self.send(handshake_message(SSL3_MT_SERVER_HELLO, |c| {
            c.add_u16(TLS1_2_VERSION);
            c.add_bytes(&random);
            c.add_u8_length_prefixed(|c| c.add_bytes(session_id))
                .unwrap();
            c.add_u16(suite);
            c.add_u8(0);
            c.add_u16_length_prefixed(|c| {
                for (t, body) in extensions {
                    c.add_u16(*t);
                    c.add_u16_length_prefixed(|c| c.add_bytes(body)).unwrap();
                }
            })
            .unwrap();
        }))
    }

    pub fn certificate(&mut self, chain: &[&[u8]]) -> Vec<u8> {
        self.send(handshake_message(SSL3_MT_CERTIFICATE, |c| {
            c.add_u24_length_prefixed(|c| {
                for cert in chain {
                    c.add_u24_length_prefixed(|c| c.add_bytes(cert)).unwrap();
                }
            })
        }))
    }

    /// An X25519 ServerKeyExchange signed by `key` with `sigalg`; `tamper` flips a signature bit.
    pub fn server_key_exchange(
        &mut self,
        group: u16,
        key: &ServerKey,
        sigalg: u16,
        tamper: bool,
    ) -> Vec<u8> {
        let mut params = vec![NAMED_CURVE_TYPE];
        params.extend(group.to_be_bytes());
        let public = x25519_public_from_private(&self.ecdhe);
        params.push(public.len() as u8);
        params.extend(public);
        let signed = [&self.client_random[..], &self.server_random, &params].concat();
        let mut signature = match key {
            ServerKey::Rsa(rsa) => rsa.sign_pkcs1(EvpMd::Sha256, &EvpMd::Sha256.digest(&signed)),
            ServerKey::P256(p256) => {
                use ecdsa::signature::Signer;
                let sig: p256::ecdsa::Signature = p256.sign(&signed);
                sig.to_der().as_bytes().to_vec()
            }
        };
        if tamper {
            *signature.last_mut().unwrap() ^= 1;
        }
        self.send(handshake_message(SSL3_MT_SERVER_KEY_EXCHANGE, |c| {
            c.add_bytes(&params);
            c.add_u16(sigalg);
            c.add_u16_length_prefixed(|c| c.add_bytes(&signature))
                .unwrap();
        }))
    }

    pub fn server_hello_done(&mut self) -> Vec<u8> {
        self.send(handshake_message(SSL3_MT_SERVER_HELLO_DONE, |_| {}))
    }

    /// The ClientHello record a client wrote: its random, session ID and message start the transcript the
    /// server's messages are computed over.
    pub fn adopt_hello(&mut self, hello: &[u8]) {
        assert_eq!(hello[0], 22, "one handshake record");
        let msg = &hello[5..];
        assert_eq!((msg[0], hello.len()), (1, 5 + msg.len()), "one ClientHello");
        self.client_random = msg[6..38].try_into().unwrap();
        self.client_session_id = msg[39..39 + usize::from(msg[38])].to_vec();
        self.transcript = msg.to_vec();
    }

    /// Reads the client's second flight `out` (ClientKeyExchange, ChangeCipherSpec, the sealed Finished), checks
    /// its Finished, and returns the server's last flight: `ticket` as a NewSessionTicket if any, its
    /// ChangeCipherSpec and Finished (corrupted when `tamper`); and a sealer of the server's later records.
    pub fn finish_flight(
        &mut self,
        out: &[u8],
        ems: bool,
        suite: u16,
        tamper: bool,
        ticket: Option<&[u8]>,
    ) -> (Vec<u8>, SslAeadContext) {
        let (cke_len, rest) = (usize::from(u16::from_be_bytes([out[3], out[4]])), &out[5..]);
        let cke = rest[..cke_len].to_vec();
        assert_eq!(cke[0], SSL3_MT_CLIENT_KEY_EXCHANGE);
        assert_eq!(&rest[cke_len..cke_len + 6], &[20, 3, 3, 0, 1, 1]);
        let sealed = &rest[cke_len + 6..];
        let client_public: [u8; 32] = cke[5..].try_into().unwrap();
        let premaster = x25519(&self.ecdhe, &client_public).expect("a contributory share");
        self.transcript.extend(&cke);
        let digest = tls12_cipher(suite).unwrap().prf;
        let master = if ems {
            tls1_prf(
                digest,
                48,
                &premaster,
                b"extended master secret",
                &digest.digest(&self.transcript),
                &[],
            )
        } else {
            tls1_prf(
                digest,
                48,
                &premaster,
                b"master secret",
                &self.client_random,
                &self.server_random,
            )
        };
        let (key_len, mac_len, iv_len) = SslAeadContext::tls12_key_lengths(suite);
        let block = tls1_prf(
            digest,
            2 * (key_len + mac_len + iv_len),
            &master,
            b"key expansion",
            &self.server_random,
            &self.client_random,
        );
        let (ck, sk) = (&block[..key_len], &block[key_len..2 * key_len]);
        let (civ, siv) = (
            &block[2 * key_len..2 * key_len + iv_len],
            &block[2 * key_len + iv_len..],
        );
        let mut client = SslAeadContext::tls12(suite, ck, &[], civ);
        let finished = client
            .open_tls12(22, TLS1_2_VERSION, &sealed[5..])
            .expect("the client's Finished opens under the client write key");
        let client_verify = tls1_prf(
            digest,
            12,
            &master,
            b"client finished",
            &digest.digest(&self.transcript),
            &[],
        );
        assert_eq!(finished[4..], client_verify[..], "the client's Finished");
        self.transcript.extend(&finished);
        let mut flight = Vec::new();
        if let Some(ticket) = ticket {
            flight = self.send(handshake_message(SSL3_MT_NEW_SESSION_TICKET, |c| {
                c.add_u32(300);
                c.add_u16_length_prefixed(|c| c.add_bytes(ticket)).unwrap();
            }));
        }
        let mut server_verify = tls1_prf(
            digest,
            12,
            &master,
            b"server finished",
            &digest.digest(&self.transcript),
            &[],
        );
        if tamper {
            server_verify[11] ^= 1;
        }
        self.client_opener = Some(client);
        self.verify_data = (client_verify, server_verify.clone());
        let mut server = SslAeadContext::tls12(suite, sk, &[], siv);
        let fin = handshake_message(SSL3_MT_FINISHED, |c| c.add_bytes(&server_verify));
        flight.extend([20, 3, 3, 0, 1, 1]);
        flight.extend(record(
            22,
            &server.seal_tls12(22, TLS1_2_VERSION, &fin).unwrap(),
        ));
        (flight, server)
    }

    /// The record keys of `master` for these randoms: the client's and the server's sealers.
    pub fn keys(&self, master: &[u8], suite: u16) -> (SslAeadContext, SslAeadContext) {
        let digest = tls12_cipher(suite).unwrap().prf;
        let (key_len, mac_len, iv_len) = SslAeadContext::tls12_key_lengths(suite);
        assert_eq!(mac_len, 0, "the rows here use AEAD suites");
        let block = tls1_prf(
            digest,
            2 * (key_len + iv_len),
            master,
            b"key expansion",
            &self.server_random,
            &self.client_random,
        );
        let (ck, sk) = (&block[..key_len], &block[key_len..2 * key_len]);
        let (civ, siv) = (
            &block[2 * key_len..2 * key_len + iv_len],
            &block[2 * key_len + iv_len..],
        );
        (
            SslAeadContext::tls12(suite, ck, &[], civ),
            SslAeadContext::tls12(suite, sk, &[], siv),
        )
    }

    /// A resumption's server flight after its ServerHello: a NewSessionTicket if `ticket`, the
    /// ChangeCipherSpec and the Finished under `master`; the client's Finished it then expects; and a sealer of
    /// the server's later records.
    pub fn resumed_flight(
        &mut self,
        master: &[u8],
        suite: u16,
        ticket: Option<&[u8]>,
    ) -> (Vec<u8>, Vec<u8>, SslAeadContext) {
        let digest = tls12_cipher(suite).unwrap().prf;
        let mut flight = Vec::new();
        if let Some(ticket) = ticket {
            flight = self.send(handshake_message(SSL3_MT_NEW_SESSION_TICKET, |c| {
                c.add_u32(600);
                c.add_u16_length_prefixed(|c| c.add_bytes(ticket)).unwrap();
            }));
        }
        let (_, mut server) = self.keys(master, suite);
        let verify = tls1_prf(
            digest,
            12,
            master,
            b"server finished",
            &digest.digest(&self.transcript),
            &[],
        );
        let fin = handshake_message(SSL3_MT_FINISHED, |c| c.add_bytes(&verify));
        self.transcript.extend(&fin);
        flight.extend([20, 3, 3, 0, 1, 1]);
        flight.extend(record(
            22,
            &server.seal_tls12(22, TLS1_2_VERSION, &fin).unwrap(),
        ));
        let client = tls1_prf(
            digest,
            12,
            master,
            b"client finished",
            &digest.digest(&self.transcript),
            &[],
        );
        (flight, client, server)
    }
}

/// `records` (plaintext) sealed under the server's keys, record by record.
pub fn sealed(server: &mut SslAeadContext, mut records: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    while !records.is_empty() {
        let len = usize::from(u16::from_be_bytes([records[3], records[4]]));
        let (content_type, payload) = (records[0], &records[5..5 + len]);
        out.extend(record(
            content_type,
            &server
                .seal_tls12(content_type, TLS1_2_VERSION, payload)
                .unwrap(),
        ));
        records = &records[5 + len..];
    }
    out
}
