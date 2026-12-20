//! The network process's side of the socket broker: each new connection a send needs is asked of the zone, over
//! the channel, and the zone hands back a socket it connected to the peer it decided for that send (apiclient_net's
//! broker.rs). This process's sandbox refuses it socket creation, connect and name resolution, so those sockets
//! are the only peers it reaches.
//!
//! One Connect is out at a time, as the zone serves them. The pool asks without waiting (`ask`) and takes the
//! answer when the loop wakes (`take`).

use std::cell::Cell;
use std::io::Write;
use std::net::TcpStream;
use std::sync::{Arc, mpsc};

use apiclient_net::protocol::{ConnectCause, FromProcess, Handed, NoConnection};
use apiclient_sandbox::Channel;

/// A Connected answer as the channel's reader hands it over: the send it answers, and the connection, whose socket
/// the receiver owns, or the zone's reason for none.
pub type Connected = (u64, Result<Handed<TcpStream>, NoConnection>);

pub struct Broker {
    chan: Arc<Channel>,
    answers: mpsc::Receiver<Connected>,
    /// The send whose Connect the pool asked, until its answer is taken.
    asked: Cell<Option<u64>>,
}

impl Broker {
    pub fn new(chan: Arc<Channel>, answers: mpsc::Receiver<Connected>) -> Broker {
        Broker {
            chan,
            answers,
            asked: Cell::new(None),
        }
    }

    fn write_connect(&self, send: u64, cause: ConnectCause) {
        (&*self.chan)
            .write_all(&FromProcess::Connect { id: send, cause }.encode())
            .and_then(|()| (&*self.chan).flush())
            .expect("the zone's channel is writable");
    }

    /// Whether a Connect the pool asked is out.
    pub fn is_asked(&self) -> bool {
        self.asked.get().is_some()
    }

    /// Asks the zone a connection for send `send`, for `cause`, whose answer `take` hands over.
    pub fn ask(&self, send: u64, cause: ConnectCause) {
        assert!(
            self.asked.replace(Some(send)).is_none(),
            "one Connect is out at a time"
        );
        self.write_connect(send, cause);
    }

    /// The answer to the pool's Connect, once it arrived.
    pub fn take(&self) -> Option<Connected> {
        self.asked.get()?;
        let answer = self.answers.try_recv().ok()?;
        let send = self.asked.take().expect("a Connect is out");
        assert!(
            answer.0 == send,
            "the zone answered a connection for send {} where send {send} asked one",
            answer.0
        );
        Some(answer)
    }
}
