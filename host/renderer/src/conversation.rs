//! What a renderer may say, by what it was told. It holds no process, so a fuzzer drives it alone.

use apiclient_messages::{Document, Reader, ToHost, ToRenderer, Wrong};
use std::collections::HashMap;

/// How a renderer broke the conversation.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Broken {
    /// Its bytes are no message.
    Bytes(Wrong),
    /// It named a document that it was not given.
    Unknown(Document),
    /// It spoke of a document that was at rest, or let one rest whose bytes it does not have.
    Order(Document),
    /// It ended its stream inside of a message.
    Cut,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum State {
    /// Its last bytes were not sent.
    Loading,
    Solving,
    Resting,
}

#[derive(Default)]
pub struct Conversation {
    reader: Reader<ToHost>,
    documents: HashMap<Document, State>,
}

impl Conversation {
    /// Records what the zone is about to say. The zone's own order is checked: it is this program's.
    pub fn say(&mut self, message: &ToRenderer) {
        let (document, from, to) = match message {
            ToRenderer::Commit { document, .. } => (document, None, State::Loading),
            ToRenderer::Body { document, last, .. } => {
                let to = if *last {
                    State::Solving
                } else {
                    State::Loading
                };
                (document, Some(State::Loading), to)
            }
            ToRenderer::Solve { document, .. } => (document, Some(State::Resting), State::Solving),
        };
        let was = self.documents.insert(*document, to);
        assert_eq!(was, from, "{message:?} is sent out of its order");
    }

    /// The messages that end in these bytes, up to the first that breaks the conversation. Nothing is to be read behind it.
    pub fn hear(&mut self, bytes: &[u8]) -> (Vec<ToHost>, Result<(), Broken>) {
        self.reader.push(bytes);
        let mut said = Vec::new();
        loop {
            match self.reader.take().map_err(Broken::Bytes) {
                Ok(None) => return (said, Ok(())),
                Ok(Some(message)) => {
                    if let Err(broken) = self.judge(&message) {
                        return (said, Err(broken));
                    }
                    said.push(message);
                }
                Err(broken) => return (said, Err(broken)),
            }
        }
    }

    /// The stream ended.
    pub fn closed(&self) -> Result<(), Broken> {
        self.reader.is_between().then_some(()).ok_or(Broken::Cut)
    }

    fn judge(&mut self, message: &ToHost) -> Result<(), Broken> {
        let document = match message {
            ToHost::Found { document, .. }
            | ToHost::Gap { document, .. }
            | ToHost::Threw { document, .. }
            | ToHost::Resting { document, .. } => *document,
            ToHost::Crashed { .. } => return Ok(()),
        };
        let state = self
            .documents
            .get_mut(&document)
            .ok_or(Broken::Unknown(document))?;
        match (*state, message) {
            (State::Resting, _) | (State::Loading, ToHost::Resting { .. }) => {
                Err(Broken::Order(document))
            }
            (State::Solving, ToHost::Resting { .. }) => {
                *state = State::Resting;
                Ok(())
            }
            _ => Ok(()),
        }
    }
}
