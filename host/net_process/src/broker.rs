//! The network process's side of the socket broker: each new connection a connect job needs is asked of the zone, over
//! the channel, and the zone hands back a socket it connected to the peer it decided for the job's send (apiclient_net's
//! broker.rs). This process's sandbox refuses it socket creation, connect and name resolution, so those sockets
//! are the only peers it reaches.
//!
//! The pool asks without waiting (`ask`), any number of jobs beside each other, and takes what the zone says of each when the loop wakes
//! (`take`).

use std::io::Write;
use std::net::TcpStream;
use std::sync::{Arc, mpsc};

use apiclient_net::protocol::{ConnectCause, FromProcess, Handed, NoConnection};
use apiclient_sandbox::Channel;

/// What the zone says of a job's connection, as the channel's reader hands it over.
pub enum Step {
    Resolved,
    /// The connection, whose socket the receiver owns, or the zone's reason for none.
    Connected(Result<Handed<TcpStream>, NoConnection>),
}

pub struct Broker {
    chan: Arc<Channel>,
    /// Each with the number of its job.
    steps: mpsc::Receiver<(u64, Step)>,
}

impl Broker {
    pub fn new(chan: Arc<Channel>, steps: mpsc::Receiver<(u64, Step)>) -> Broker {
        Broker { chan, steps }
    }

    /// Asks the zone a connection for `job`, by a send that it is for, for `cause`.
    pub fn ask(&self, job: u64, send: u64, cause: ConnectCause) {
        (&*self.chan)
            .write_all(&FromProcess::Connect { job, send, cause }.encode())
            .and_then(|()| (&*self.chan).flush())
            .expect("the zone's channel is writable");
    }

    /// The next thing that the zone said.
    pub fn take(&self) -> Option<(u64, Step)> {
        self.steps.try_recv().ok()
    }
}
