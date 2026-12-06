//! The record layer (ssl/tls_record.rs, s3_both.rs, s3_pkt.rs) reading server bytes. The first input byte picks
//! the reader's state; the rest is the server's byte stream. In the sealed states the stream is a list of
//! records `type, version, length, inner plaintext` that the harness seals under the reader's keys first, so
//! the checks after decryption (padding, inner type, limits, alerts) are reached. Sealed TLS 1.2 uses the suite
//! the input's high bits pick, CBC (tls_cbc.rs) among them.
//!
//! Each call checks the layer's own contract: a partial read asks for more bytes than it was given, a read that
//! makes progress takes bytes it was given, and a refusal's alert is one the client may send.

#![no_main]

use apiclient_net_stack::ssl::ssl_aead_ctx::{SslAeadContext, TAG_LEN, TLS1_3_AES_128_GCM_SHA256};
use apiclient_net_stack::ssl::ssl_config::{TLS1_2_VERSION, TLS1_3_VERSION};
use apiclient_net_stack::ssl::tls_record::{Open, RecordCipher, SSL3_AL_FATAL, Ssl3State};
use libfuzzer_sys::fuzz_target;

const KEY: [u8; 16] = [0x42; 16];
const IV: [u8; 12] = [0x24; 12];

fn aead() -> SslAeadContext {
    SslAeadContext::tls13(TLS1_3_AES_128_GCM_SHA256, &KEY, &IV)
}

/// The stream `frames` describes, each record's inner plaintext sealed in order under the reader's keys.
fn seal_frames(mut frames: &[u8]) -> Vec<u8> {
    let mut sealer = aead();
    let mut out = Vec::new();
    while let [outer, v0, v1, l0, l1, rest @ ..] = frames {
        let len = usize::from(u16::from_be_bytes([*l0, *l1])).min(rest.len());
        let Ok(ciphertext_len) = u16::try_from(len + TAG_LEN) else {
            break;
        };
        let header = [
            *outer,
            *v0,
            *v1,
            (ciphertext_len >> 8) as u8,
            ciphertext_len as u8,
        ];
        out.extend_from_slice(&header);
        out.extend(
            sealer
                .seal(&header, &rest[..len])
                .expect("the sequence is far from exhausted"),
        );
        frames = &rest[len..];
    }
    out
}

/// TLS 1.2's suites, in Chrome's order.
const TLS12_SUITES: [u16; 12] = [
    0xc02b, 0xc02f, 0xc02c, 0xc030, 0xcca9, 0xcca8, 0xc013, 0xc014, 0x009c, 0x009d, 0x002f, 0x0035,
];

fn tls12_aead(suite: u16) -> SslAeadContext {
    let (k, m, f) = SslAeadContext::tls12_key_lengths(suite);
    SslAeadContext::tls12(suite, &vec![0x42; k], &vec![0x43; m], &vec![0x24; f])
}

/// As seal_frames, under a TLS 1.2 suite: the header's length is the sealed body's.
fn seal_frames_tls12(mut frames: &[u8], suite: u16) -> Vec<u8> {
    let mut sealer = tls12_aead(suite);
    let mut out = Vec::new();
    while let [outer, v0, v1, l0, l1, rest @ ..] = frames {
        let len = usize::from(u16::from_be_bytes([*l0, *l1])).min(rest.len());
        let body = sealer
            .seal_tls12(*outer, u16::from_be_bytes([*v0, *v1]), &rest[..len])
            .expect("the sequence is far from exhausted");
        let Ok(body_len) = u16::try_from(body.len()) else {
            break;
        };
        out.extend_from_slice(&[*outer, *v0, *v1]);
        out.extend_from_slice(&body_len.to_be_bytes());
        out.extend(body);
        frames = &rest[len..];
    }
    out
}

fn check<T>(open: &Open<T>, available: usize) {
    match *open {
        Open::Partial(n) => assert!(
            n > available,
            "a partial read asks for more than {available} bytes: {n}"
        ),
        Open::Discard(n) | Open::Success(n, _) => {
            assert!(n > 0 && n <= available, "took {n} of {available}")
        }
        Open::CloseNotify(n) => assert!(n <= available),
        Open::Error(e) => assert!(e.alert != Some(0), "close_notify is never a fatal alert"),
    }
}

fuzz_target!(|data: &[u8]| {
    let Some((&mode, stream)) = data.split_first() else {
        return;
    };
    let mut s = Ssl3State::new();
    let sealed = mode & 4 != 0;
    // 0: before ServerHello; 1: TLS 1.2 before keys; 2: TLS 1.3 handshake keys; 3: TLS 1.3 after the handshake.
    let phase = mode & 3;
    if phase >= 1 {
        s.set_version(if phase == 1 {
            TLS1_2_VERSION
        } else {
            TLS1_3_VERSION
        });
    }
    if phase >= 2 {
        s.set_read_state(RecordCipher::Tls13(aead()))
            .expect("no handshake data is buffered");
        s.set_write_state(RecordCipher::Tls13(aead()))
            .expect("nothing is queued");
    }
    let suite = TLS12_SUITES[usize::from(mode >> 4) % TLS12_SUITES.len()];
    if phase == 1 && sealed {
        s.set_read_state(RecordCipher::Tls12(tls12_aead(suite)))
            .expect("no handshake data is buffered");
    }
    if phase == 3 {
        s.on_handshake_complete();
    }
    let owned;
    let mut input = if sealed && phase >= 2 {
        owned = seal_frames(stream);
        &owned[..]
    } else if sealed && phase == 1 {
        owned = seal_frames_tls12(stream, suite);
        &owned[..]
    } else {
        stream
    };
    loop {
        let consumed = if phase == 3 || (phase == 1 && sealed && mode & 8 != 0) {
            let r = s.open_app_data(input);
            check(&r, input.len());
            match r {
                Open::Success(n, body) => {
                    assert!(!body.is_empty(), "empty application data is discarded");
                    n
                }
                Open::Discard(n) => n,
                Open::Error(e) => {
                    if let Some(alert) = e.alert {
                        s.send_alert(SSL3_AL_FATAL, alert);
                    }
                    break;
                }
                Open::Partial(_) | Open::CloseNotify(_) => break,
            }
        } else if phase == 1 && !sealed && mode & 8 != 0 {
            let r = s.open_change_cipher_spec(input);
            check(&r, input.len());
            match r {
                Open::Success(n, ()) | Open::Discard(n) => n,
                _ => break,
            }
        } else {
            let r = s.open_handshake(input);
            check(&r, input.len());
            match r {
                Open::Success(n, ()) | Open::Discard(n) => n,
                Open::Error(e) => {
                    if let Some(alert) = e.alert {
                        s.send_alert(SSL3_AL_FATAL, alert);
                    }
                    break;
                }
                Open::Partial(_) | Open::CloseNotify(_) => break,
            }
        };
        input = &input[consumed..];
        while let Some(m) = s.get_message() {
            assert_eq!(m.raw.len(), 4 + m.body().len());
            s.next_message();
        }
    }
    let _ = s.take_output();
});
