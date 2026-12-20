//! The network process's side of the socket broker: each new connection a send needs is asked of the zone, over
//! the channel, and the zone hands back a socket it connected to the peer it decided for that send (apiclient_net's
//! broker.rs). This process's sandbox refuses it socket creation, connect and name resolution, so those sockets
//! are the only peers it reaches.
//!
//! One Connect is out at a time, as the zone serves them. The process's own pool asks without waiting (`ask`)
//! and takes the answer when the loop wakes (`take`); curl's CURLOPT_OPENSOCKETFUNCTION asks and waits
//! (`connect`), first taking any answer the pool's Connect is owed and keeping it for the pool.

use std::cell::{Cell, RefCell};
use std::io::Write;
use std::net::TcpStream;
use std::sync::{Arc, mpsc};

use apiclient_net::protocol::{FromProcess, Tls};
use apiclient_sandbox::Channel;

/// A Connected answer as the channel's reader hands it over: the send it answers, and the socket, which the
/// receiver owns, with what its TLS carries, or the zone's reason for none.
pub type Connected = (u64, Result<(TcpStream, Tls), String>);

pub struct Broker {
    chan: Arc<Channel>,
    answers: mpsc::Receiver<Connected>,
    /// The send whose Connect the pool asked, until its answer is taken.
    asked: Cell<Option<u64>>,
    /// That answer, when curl's wait read it first.
    kept: RefCell<Option<Connected>>,
}

impl Broker {
    pub fn new(chan: Arc<Channel>, answers: mpsc::Receiver<Connected>) -> Broker {
        Broker {
            chan,
            answers,
            asked: Cell::new(None),
            kept: RefCell::new(None),
        }
    }

    fn write(&self, message: &FromProcess) {
        (&*self.chan)
            .write_all(&message.encode())
            .and_then(|()| (&*self.chan).flush())
            .expect("the zone's channel is writable");
    }

    fn write_connect(&self, send: u64) {
        self.write(&FromProcess::Connect { id: send });
    }

    /// The next answer; None once the zone ended the conversation.
    fn receive(&self) -> Option<Connected> {
        // The reader drops its end once the zone closed the channel, which ends this process's loop next.
        self.answers.recv().ok()
    }

    /// Whether a Connect the pool asked is out.
    pub fn is_asked(&self) -> bool {
        self.asked.get().is_some()
    }

    /// Asks the zone a connection for send `send`, whose answer `take` hands over.
    pub fn ask(&self, send: u64) {
        assert!(
            self.asked.replace(Some(send)).is_none(),
            "one Connect is out at a time"
        );
        self.write_connect(send);
    }

    /// The answer to the pool's Connect, once it arrived.
    pub fn take(&self) -> Option<Connected> {
        self.asked.get()?;
        let answer = match self.kept.borrow_mut().take() {
            Some(a) => a,
            None => self.answers.try_recv().ok()?,
        };
        self.check(&answer, self.asked.take().expect("a Connect is out"));
        Some(answer)
    }

    fn check(&self, answer: &Connected, send: u64) {
        assert!(
            answer.0 == send,
            "the zone answered a connection for send {} where send {send} asked one",
            answer.0
        );
    }

    /// A socket connected for send `send`, which the caller owns, or why the zone made none. Called on the
    /// stack's thread, inside curl's perform; the channel's reader thread delivers the answer meanwhile. curl
    /// keeps its own sessions, so a TLS connection's offer is declined: its connection is released at once.
    pub fn connect(&self, send: u64) -> Result<TcpStream, String> {
        if let Some(pool_send) = self.asked.get()
            && self.kept.borrow().is_none()
        {
            let Some(answer) = self.receive() else {
                return Err("the zone ended the conversation".to_owned());
            };
            self.check(&answer, pool_send);
            *self.kept.borrow_mut() = Some(answer);
        }
        self.write_connect(send);
        let Some(answer) = self.receive() else {
            return Err("the zone ended the conversation".to_owned());
        };
        self.check(&answer, send);
        let (stream, tls) = answer.1?;
        if let Tls::Offer { connection, .. } = tls {
            self.write(&FromProcess::Released { connection });
        }
        Ok(stream)
    }
}
