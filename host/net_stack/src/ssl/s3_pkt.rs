//! Application data, ChangeCipherSpec and alerts over the record layer, as BoringSSL's ssl/s3_pkt.cc reads and
//! writes them for a client.

use super::tls_record::{
    Open, Reason, RecordCipher, SSL_AD_CLOSE_NOTIFY, SSL_AD_ILLEGAL_PARAMETER,
    SSL_AD_UNEXPECTED_MESSAGE, SSL3_AL_FATAL, SSL3_AL_WARNING, SSL3_MT_CCS, SSL3_RT_ALERT,
    SSL3_RT_APPLICATION_DATA, SSL3_RT_CHANGE_CIPHER_SPEC, SSL3_RT_HANDSHAKE,
    SSL3_RT_MAX_PLAIN_LENGTH, Shutdown, Ssl3State, SslError,
};

impl Ssl3State {
    /// tls_open_app_data: the next application data, once the connection can read it. A handshake record
    /// joins the message buffer for the caller's post-handshake processing; an empty record returns nothing.
    pub fn open_app_data(&mut self, input: &[u8]) -> Open<Vec<u8>> {
        debug_assert!(
            !matches!(self.read_cipher, RecordCipher::Null),
            "application data is read under keys"
        );
        match self.open_record(input) {
            Open::Success(consumed, (SSL3_RT_HANDSHAKE, body)) => {
                self.hs_buf.extend_from_slice(&body);
                Open::Discard(consumed)
            }
            Open::Success(consumed, (SSL3_RT_APPLICATION_DATA, body)) if body.is_empty() => {
                Open::Discard(consumed)
            }
            Open::Success(consumed, (SSL3_RT_APPLICATION_DATA, body)) => {
                Open::Success(consumed, body)
            }
            Open::Success(..) => Open::Error(SslError::alert(
                Reason::UNEXPECTED_RECORD,
                SSL_AD_UNEXPECTED_MESSAGE,
            )),
            Open::Partial(n) => Open::Partial(n),
            Open::Discard(n) => Open::Discard(n),
            Open::CloseNotify(n) => Open::CloseNotify(n),
            Open::Error(e) => Open::Error(e),
        }
    }

    /// tls_open_change_cipher_spec: TLS 1.2's ChangeCipherSpec, whose only body is the one byte 1.
    pub fn open_change_cipher_spec(&mut self, input: &[u8]) -> Open<()> {
        match self.open_record(input) {
            Open::Success(consumed, (SSL3_RT_CHANGE_CIPHER_SPEC, body)) => {
                if body != [SSL3_MT_CCS] {
                    return Open::Error(SslError::alert(
                        Reason::BAD_CHANGE_CIPHER_SPEC,
                        SSL_AD_ILLEGAL_PARAMETER,
                    ));
                }
                Open::Success(consumed, ())
            }
            Open::Success(..) => Open::Error(SslError::alert(
                Reason::UNEXPECTED_RECORD,
                SSL_AD_UNEXPECTED_MESSAGE,
            )),
            Open::Partial(n) => Open::Partial(n),
            Open::Discard(n) => Open::Discard(n),
            Open::CloseNotify(n) => Open::CloseNotify(n),
            Open::Error(e) => Open::Error(e),
        }
    }

    /// tls_write_app_data: `data` as application data records of at most one fragment each, after any
    /// handshake data queued before it.
    pub fn write_app_data(&mut self, data: &[u8]) -> Result<(), SslError> {
        debug_assert!(
            !matches!(self.write_cipher, RecordCipher::Null),
            "application data is written under keys"
        );
        if self.write_shutdown != Shutdown::None {
            return Err(SslError {
                reason: Reason::PROTOCOL_IS_SHUTDOWN,
                alert: None,
            });
        }
        self.flush_pending_hs_data()?;
        for chunk in data.chunks(SSL3_RT_MAX_PLAIN_LENGTH) {
            self.seal_record(SSL3_RT_APPLICATION_DATA, chunk)?;
        }
        Ok(())
    }

    /// ssl_send_alert: queues the alert `description` at `level` (fatal, or a warning close_notify) and shuts
    /// the write side. After the write side is shut, or if sealing fails, nothing is sent: the alert answers an
    /// error already reported.
    pub fn send_alert(&mut self, level: u8, description: u8) {
        debug_assert!(
            (level == SSL3_AL_WARNING) == (description == SSL_AD_CLOSE_NOTIFY),
            "close_notify is the only warning sent, and never fatal"
        );
        debug_assert!(level == SSL3_AL_WARNING || level == SSL3_AL_FATAL);
        if self.write_shutdown != Shutdown::None {
            return;
        }
        self.write_shutdown = if level == SSL3_AL_WARNING {
            Shutdown::CloseNotify
        } else {
            Shutdown::Error
        };
        let sealed = self
            .flush_pending_hs_data()
            .and_then(|()| self.seal_record(SSL3_RT_ALERT, &[level, description]));
        match sealed {
            Ok(()) => {}
            // The write sequence is exhausted, so no record can be sealed; the error the alert answers stands.
            Err(e) => debug_assert_eq!(e.reason, Reason::OVERFLOW),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ssl::ssl_aead_ctx::{SslAeadContext, TLS1_3_AES_128_GCM_SHA256};
    use crate::ssl::ssl_config::{TLS1_2_VERSION, TLS1_3_VERSION};
    use crate::ssl::tls_record::{SSL_AD_DECODE_ERROR, SSL_AD_RECORD_OVERFLOW};

    fn aead() -> RecordCipher {
        RecordCipher::Tls13(SslAeadContext::tls13(
            TLS1_3_AES_128_GCM_SHA256,
            &[5; 16],
            &[6; 12],
        ))
    }

    /// A finished TLS 1.3 connection's two ends.
    fn connected() -> (Ssl3State, Ssl3State) {
        let (mut a, mut b) = (Ssl3State::new(), Ssl3State::new());
        for s in [&mut a, &mut b] {
            s.set_version(TLS1_3_VERSION);
            s.set_read_state(aead()).unwrap();
            s.set_write_state(aead()).unwrap();
            s.on_handshake_complete();
        }
        (a, b)
    }

    #[test]
    fn app_data_round_trip() {
        let (mut a, mut b) = connected();
        let data = vec![b'z'; SSL3_RT_MAX_PLAIN_LENGTH + 10];
        a.write_app_data(&data).unwrap();
        a.write_app_data(&[]).unwrap();
        let wire = a.take_output();
        let Open::Success(n, first) = b.open_app_data(&wire) else {
            panic!()
        };
        assert_eq!(first.len(), SSL3_RT_MAX_PLAIN_LENGTH);
        assert_eq!(
            b.open_app_data(&wire[n..]),
            Open::Success(wire.len() - n, vec![b'z'; 10])
        );
    }

    #[test]
    fn post_handshake_messages_join_the_buffer() {
        let (mut a, mut b) = connected();
        a.add_message(&[4, 0, 0, 2, 9, 9]).unwrap();
        a.write_app_data(b"x").unwrap();
        let wire = a.take_output();
        let Open::Discard(n) = b.open_app_data(&wire) else {
            panic!()
        };
        assert_eq!(b.get_message().unwrap().body(), [9, 9]);
        b.next_message();
        assert_eq!(
            b.open_app_data(&wire[n..]),
            Open::Success(wire.len() - n, b"x".to_vec())
        );
    }

    #[test]
    fn alerts_shut_the_write_side() {
        let (mut a, mut b) = connected();
        a.send_alert(SSL3_AL_WARNING, SSL_AD_CLOSE_NOTIFY);
        a.send_alert(SSL3_AL_FATAL, SSL_AD_DECODE_ERROR);
        assert_eq!(
            a.write_app_data(b"late"),
            Err(SslError {
                reason: Reason::PROTOCOL_IS_SHUTDOWN,
                alert: None
            })
        );
        let wire = a.take_output();
        assert_eq!(
            b.open_app_data(&wire),
            Open::CloseNotify(wire.len()),
            "only the first alert is sent"
        );

        let mut c = Ssl3State::new();
        c.send_alert(SSL3_AL_FATAL, SSL_AD_RECORD_OVERFLOW);
        assert_eq!(c.take_output(), [21, 3, 1, 0, 2, 2, 22]);
    }

    #[test]
    fn tls12_change_cipher_spec() {
        let mut r = Ssl3State::new();
        r.set_version(TLS1_2_VERSION);
        assert_eq!(
            r.open_change_cipher_spec(&[20, 3, 3, 0, 1, 1]),
            Open::Success(6, ())
        );
        assert_eq!(
            r.open_change_cipher_spec(&[20, 3, 3, 0, 2, 1, 1]),
            Open::Error(SslError::alert(
                Reason::BAD_CHANGE_CIPHER_SPEC,
                SSL_AD_ILLEGAL_PARAMETER
            ))
        );
        assert_eq!(
            r.open_change_cipher_spec(&[22, 3, 3, 0, 1, 1]),
            Open::Error(SslError::alert(
                Reason::UNEXPECTED_RECORD,
                SSL_AD_UNEXPECTED_MESSAGE
            ))
        );
    }
}
