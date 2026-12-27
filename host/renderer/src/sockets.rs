//! What a renderer and the zone may say to each other of one socket.

use apiclient_messages::Document;
use apiclient_messages::sockets::{CAPACITY, Hears, Says};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum State {
    Connecting,
    Open,
    /// The page closed it, and only reads now.
    Closing,
    /// Neither side says more. What the renderer said before it heard that is let go of.
    Over,
}

/// A socket that a renderer asked for.
pub(crate) struct Socket {
    document: Document,
    state: State,
    /// How many bytes of the page's messages the zone has not said that it read, and of the server's the renderer.
    unread: usize,
    untaken: usize,
}

impl Socket {
    pub fn new(document: Document) -> Socket {
        Socket {
            document,
            state: State::Connecting,
            unread: 0,
            untaken: 0,
        }
    }

    pub fn document(&self) -> Document {
        self.document
    }

    /// Records what the zone is about to say.
    pub fn say(&mut self, hears: &Hears) {
        assert_ne!(
            self.state,
            State::Over,
            "{hears:?} of a socket that is no more"
        );
        let is_first = matches!(hears, Hears::Opened { .. });
        assert_eq!(self.state == State::Connecting, is_first, "{hears:?}");
        match hears {
            Hears::Opened { .. } => self.state = State::Open,
            Hears::Piece { bytes, .. } => self.untaken += bytes.len(),
            Hears::Read { bytes } => {
                let left = self.unread.checked_sub(*bytes as usize);
                self.unread = left.expect("the zone reads what came");
            }
            Hears::Closing => {}
            Hears::Closed { .. } | Hears::Failed => self.state = State::Over,
        }
    }

    /// The request that opens it was answered: there is no connection.
    pub fn ends(&mut self) {
        self.state = State::Over;
    }

    /// Whether what the renderer says is to be done, or none where it says what it must not.
    pub fn hear(&mut self, says: &Says) -> Option<bool> {
        match (self.state, says) {
            (State::Over, _) => return Some(false),
            (_, Says::Drops) => self.state = State::Over,
            (State::Open, Says::Piece { bytes, .. }) => {
                self.unread += bytes.len();
                if self.unread > CAPACITY {
                    return None;
                }
            }
            (State::Open | State::Closing, Says::Read { bytes }) => {
                self.untaken = self.untaken.checked_sub(*bytes as usize)?;
            }
            (State::Open, Says::Closes { .. }) => self.state = State::Closing,
            _ => return None,
        }
        Some(true)
    }
}
