//! The network process's side of the socket broker: curl's CURLOPT_OPENSOCKETFUNCTION asks the zone, over the
//! channel and synchronously, for each new connection a send needs, and the zone hands back a socket it
//! connected to the peer it decided for that send (apiclient_net's broker.rs). This process's sandbox refuses it
//! socket creation, connect and name resolution, so those sockets are the only peers it reaches.

use std::io::Write;
use std::sync::{Arc, mpsc};

use apiclient_net::protocol::FromProcess;
use apiclient_sandbox::Channel;
use apiclient_sandbox::socket::RawSocket;

/// A Connected answer as the channel's reader hands it over: the send it answers, and the socket, which the
/// receiver owns, or the zone's reason for none.
pub type Connected = (u64, Result<RawSocket, String>);

pub struct Broker {
    chan: Arc<Channel>,
    answers: mpsc::Receiver<Connected>,
}

impl Broker {
    pub fn new(chan: Arc<Channel>, answers: mpsc::Receiver<Connected>) -> Broker {
        Broker { chan, answers }
    }

    /// A socket connected for send `send`, which the caller owns, or why the zone made none. Called on the
    /// stack's thread, inside curl's perform; the channel's reader thread delivers the answer meanwhile.
    pub fn connect(&self, send: u64) -> Result<RawSocket, String> {
        (&*self.chan)
            .write_all(&FromProcess::Connect { id: send }.encode())
            .and_then(|()| (&*self.chan).flush())
            .expect("the zone's channel is writable");
        // The reader drops its end once the zone closed the channel, which ends this process's loop next.
        let Ok((id, socket)) = self.answers.recv() else {
            return Err("the zone ended the conversation".to_owned());
        };
        assert!(
            id == send,
            "the zone answered a connection for send {id} where send {send} asked one"
        );
        socket
    }
}
