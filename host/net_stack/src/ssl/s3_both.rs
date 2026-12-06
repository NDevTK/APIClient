//! Handshake messages over the record layer, as BoringSSL's ssl/s3_both.cc reads and writes them: incoming
//! handshake records are joined in one buffer and split into messages (RFC 8446 §4 Handshake Protocol), and
//! outgoing messages are cut into records, packed together once the records are encrypted.

use super::tls_record::{
    Open, Reason, RecordCipher, SSL_AD_ILLEGAL_PARAMETER, SSL_AD_INTERNAL_ERROR,
    SSL_AD_UNEXPECTED_MESSAGE, SSL3_MT_CCS, SSL3_RT_CHANGE_CIPHER_SPEC, SSL3_RT_HANDSHAKE,
    SSL3_RT_MAX_PLAIN_LENGTH, Ssl3State, SslError,
};

/// The largest handshake message accepted outside a certificate-carrying handshake (kMaxMessageLen), and
/// the default peer certificate chain limit that raises it for a client (SSL_MAX_CERT_LIST_DEFAULT, which
/// Chrome does not change).
const K_MAX_MESSAGE_LEN: usize = 16384;
const SSL_MAX_CERT_LIST_DEFAULT: usize = 1024 * 100;

/// The fragment size records are cut at (max_send_fragment, which Chrome leaves at its default).
const MAX_SEND_FRAGMENT: usize = SSL3_RT_MAX_PLAIN_LENGTH;

/// One whole handshake message (SSLMessage): `raw` is its type, 24-bit length and body, as the transcript
/// hashes it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SslMessage {
    pub msg_type: u8,
    pub raw: Vec<u8>,
}

impl SslMessage {
    pub fn body(&self) -> &[u8] {
        &self.raw[4..]
    }
}

/// parse_message: the first message in `hs_buf`, or the total buffer length that would complete it.
fn parse_message(hs_buf: &[u8]) -> Result<(u8, usize), usize> {
    let &[msg_type, a, b, c, ..] = hs_buf else {
        return Err(4);
    };
    let len = 4 + usize::from(a) * 65536 + usize::from(b) * 256 + usize::from(c);
    if hs_buf.len() < len {
        return Err(len);
    }
    Ok((msg_type, len))
}

impl Ssl3State {
    /// ssl_max_handshake_message_len for a client: certificate-sized during the handshake; afterwards TLS 1.2
    /// accepts only an empty HelloRequest and TLS 1.3 a NewSessionTicket of the same size.
    fn max_handshake_message_len(&self) -> usize {
        if self.in_init || self.version() >= Some(super::ssl_config::TLS1_3_VERSION) {
            K_MAX_MESSAGE_LEN.max(SSL_MAX_CERT_LIST_DEFAULT)
        } else {
            0
        }
    }

    /// tls_can_accept_handshake_data: no whole message waits unconsumed, and the one being read is within the
    /// limit, so a peer cannot make the client buffer a 16 MiB message.
    pub(super) fn can_accept_handshake_data(&self) -> Result<(), SslError> {
        match parse_message(&self.hs_buf) {
            Ok(_) => {
                debug_assert!(
                    false,
                    "a whole handshake message is consumed before the next record is read"
                );
                Err(SslError::alert(
                    Reason::INTERNAL_ERROR,
                    SSL_AD_INTERNAL_ERROR,
                ))
            }
            Err(needed) if needed > 4 + self.max_handshake_message_len() => Err(SslError::alert(
                Reason::EXCESSIVE_MESSAGE_SIZE,
                SSL_AD_ILLEGAL_PARAMETER,
            )),
            Err(_) => Ok(()),
        }
    }

    /// tls_has_unprocessed_handshake_data: handshake bytes beyond the message the handshake holds.
    pub(super) fn has_unprocessed_handshake_data(&self) -> bool {
        let held = match (self.has_message, parse_message(&self.hs_buf)) {
            (true, Ok((_, len))) => len,
            _ => 0,
        };
        self.hs_buf.len() > held
    }

    /// tls_open_handshake: reads one record, which must be a handshake record, into the message buffer.
    pub fn open_handshake(&mut self, input: &[u8]) -> Open<()> {
        match self.open_record(input) {
            Open::Success(consumed, (SSL3_RT_HANDSHAKE, body)) => {
                self.hs_buf.extend_from_slice(&body);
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

    /// tls_get_message: the first whole message read, which stays held until next_message.
    pub fn get_message(&mut self) -> Option<SslMessage> {
        let (msg_type, len) = parse_message(&self.hs_buf).ok()?;
        self.has_message = true;
        Some(SslMessage {
            msg_type,
            raw: self.hs_buf[..len].to_vec(),
        })
    }

    /// tls_next_message: drops the held message.
    pub fn next_message(&mut self) {
        debug_assert!(self.has_message, "next_message follows get_message");
        let (_, len) = parse_message(&self.hs_buf).expect("the held message is whole");
        self.hs_buf.drain(..len);
        self.has_message = false;
        // Post-handshake messages are rare, so the buffer is released after each.
        if !self.in_init && self.hs_buf.is_empty() {
            self.hs_buf = Vec::new();
        }
    }

    /// tls_add_message: queues one handshake message `msg` (type, length, body), which the caller has added
    /// to its transcript. Under the null cipher each message gets its own records; encrypted messages are
    /// packed into as few records as fit.
    pub fn add_message(&mut self, msg: &[u8]) -> Result<(), SslError> {
        debug_assert!(
            parse_message(msg).is_ok_and(|(_, len)| len == msg.len()),
            "a queued handshake message is one whole message"
        );
        if matches!(self.write_cipher, RecordCipher::Null) {
            for chunk in msg.chunks(MAX_SEND_FRAGMENT) {
                self.seal_record(SSL3_RT_HANDSHAKE, chunk)?;
            }
            return Ok(());
        }
        let mut rest = msg;
        while !rest.is_empty() {
            if self.pending_hs_data.len() >= MAX_SEND_FRAGMENT {
                self.flush_pending_hs_data()?;
            }
            let take = (MAX_SEND_FRAGMENT - self.pending_hs_data.len()).min(rest.len());
            self.pending_hs_data.extend_from_slice(&rest[..take]);
            rest = &rest[take..];
        }
        Ok(())
    }

    /// tls_flush_pending_hs_data: seals the packed handshake bytes as one record.
    pub(super) fn flush_pending_hs_data(&mut self) -> Result<(), SslError> {
        if self.pending_hs_data.is_empty() {
            return Ok(());
        }
        let data = std::mem::take(&mut self.pending_hs_data);
        self.seal_record(SSL3_RT_HANDSHAKE, &data)
    }

    /// tls_add_change_cipher_spec: a ChangeCipherSpec record after what is queued.
    pub fn add_change_cipher_spec(&mut self) -> Result<(), SslError> {
        self.flush_pending_hs_data()?;
        self.seal_record(SSL3_RT_CHANGE_CIPHER_SPEC, &[SSL3_MT_CCS])
    }

    /// tls_flush: seals everything queued so take_output returns the whole flight.
    pub fn flush(&mut self) -> Result<(), SslError> {
        self.flush_pending_hs_data()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ssl::ssl_aead_ctx::{SslAeadContext, TAG_LEN, TLS1_3_AES_128_GCM_SHA256};
    use crate::ssl::ssl_config::{TLS1_2_VERSION, TLS1_3_VERSION};

    fn aead() -> RecordCipher {
        RecordCipher::Tls13(SslAeadContext::tls13(
            TLS1_3_AES_128_GCM_SHA256,
            &[1; 16],
            &[2; 12],
        ))
    }

    fn message(msg_type: u8, body_len: usize) -> Vec<u8> {
        let mut m = vec![
            msg_type,
            (body_len >> 16) as u8,
            (body_len >> 8) as u8,
            body_len as u8,
        ];
        m.resize(4 + body_len, 0xab);
        m
    }

    /// Reads every record of `wire` into `s`, returning the messages in order.
    fn read_all(s: &mut Ssl3State, mut wire: &[u8]) -> Vec<SslMessage> {
        let mut out = vec![];
        while !wire.is_empty() {
            match s.open_handshake(wire) {
                Open::Success(n, ()) | Open::Discard(n) => wire = &wire[n..],
                other => panic!("{other:?}"),
            }
            while let Some(m) = s.get_message() {
                out.push(m);
                s.next_message();
            }
        }
        out
    }

    #[test]
    fn null_cipher_records_per_message() {
        let mut w = Ssl3State::new();
        let big = message(1, SSL3_RT_MAX_PLAIN_LENGTH);
        w.add_message(&big).unwrap();
        w.add_message(&message(2, 3)).unwrap();
        let wire = w.take_output();
        assert_eq!(wire[..5], [22, 3, 1, 0x40, 0]);
        assert_eq!(wire[5 + MAX_SEND_FRAGMENT..][..5], [22, 3, 1, 0, 4]);
        assert_eq!(wire[5 + MAX_SEND_FRAGMENT + 9..][..5], [22, 3, 1, 0, 7]);
        let msgs = read_all(&mut Ssl3State::new(), &wire);
        assert_eq!(msgs.len(), 2);
        assert_eq!(msgs[0].raw, big);
        assert_eq!(msgs[1].body(), [0xab; 3]);
    }

    #[test]
    fn encrypted_messages_are_packed() {
        let (mut w, mut r) = (Ssl3State::new(), Ssl3State::new());
        for s in [&mut w, &mut r] {
            s.set_version(TLS1_3_VERSION);
        }
        w.set_write_state(aead()).unwrap();
        r.set_read_state(aead()).unwrap();
        for n in [10, 20, 30] {
            w.add_message(&message(8, n)).unwrap();
        }
        w.flush().unwrap();
        let wire = w.take_output();
        assert_eq!(
            wire.len(),
            5 + 3 * 4 + 60 + 1 + TAG_LEN,
            "three messages, one record"
        );
        let msgs = read_all(&mut r, &wire);
        assert_eq!(
            msgs.iter().map(|m| m.body().len()).collect::<Vec<_>>(),
            [10, 20, 30]
        );
    }

    #[test]
    fn interleaving_and_limits() {
        let mut r = Ssl3State::new();
        r.set_version(TLS1_3_VERSION);
        // Half a message, then application data: handshake data may not interleave.
        assert_eq!(
            r.open_handshake(&[22, 3, 3, 0, 2, 2, 0]),
            Open::Success(7, ())
        );
        assert_eq!(r.get_message(), None);
        assert_eq!(
            r.open_record(&[23, 3, 3, 0, 1, b'x']),
            Open::Error(SslError::alert(
                Reason::UNEXPECTED_RECORD,
                SSL_AD_UNEXPECTED_MESSAGE
            ))
        );
        assert_eq!(
            r.open_handshake(&[21, 3, 3, 0, 2, 1, 90]),
            Open::Discard(7),
            "alerts are read before the interleaving check"
        );
        assert_eq!(
            r.set_read_state(aead()),
            Err(SslError::alert(
                Reason::EXCESS_HANDSHAKE_DATA,
                SSL_AD_UNEXPECTED_MESSAGE
            )),
            "keys never change mid-message"
        );
        // A declared length beyond the certificate limit is refused before it is buffered.
        let n = SSL_MAX_CERT_LIST_DEFAULT + 1;
        let mut r = Ssl3State::new();
        let rec = [22, 3, 3, 0, 4, 11, (n >> 16) as u8, (n >> 8) as u8, n as u8];
        assert_eq!(r.open_handshake(&rec), Open::Success(9, ()));
        assert_eq!(
            r.open_handshake(&[22, 3, 3, 0, 1, 0]),
            Open::Error(SslError::alert(
                Reason::EXCESSIVE_MESSAGE_SIZE,
                SSL_AD_ILLEGAL_PARAMETER
            ))
        );
        // Records of another type are refused where a handshake message is read.
        let mut r = Ssl3State::new();
        assert_eq!(
            r.open_handshake(&[23, 3, 3, 0, 1, 0]),
            Open::Error(SslError::alert(
                Reason::UNEXPECTED_RECORD,
                SSL_AD_UNEXPECTED_MESSAGE
            ))
        );
    }

    #[test]
    fn tls12_post_handshake_takes_only_hello_request() {
        let mut r = Ssl3State::new();
        r.set_version(TLS1_2_VERSION);
        r.on_handshake_complete();
        assert_eq!(
            r.open_handshake(&[22, 3, 3, 0, 4, 0, 0, 0, 0]),
            Open::Success(9, ())
        );
        assert_eq!(r.get_message().map(|m| m.msg_type), Some(0));
        r.next_message();
        assert_eq!(
            r.open_handshake(&[22, 3, 3, 0, 4, 4, 0, 0, 1]),
            Open::Success(9, ())
        );
        assert_eq!(
            r.open_handshake(&[22, 3, 3, 0, 1, 0]),
            Open::Error(SslError::alert(
                Reason::EXCESSIVE_MESSAGE_SIZE,
                SSL_AD_ILLEGAL_PARAMETER
            ))
        );
    }
}
