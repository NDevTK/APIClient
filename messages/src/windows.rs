//! HTML §7.3.1 "Navigables": the windows of a page that several renderers show, as each of them is told of the others', and §9.3 "Cross-document
//! messaging" between them. The zone has the tree and names each window on each channel, so a renderer knows no name of another one.

use crate::field::{choice, record};
use crate::ports::{self, Goes, Port};
use crate::service_workers::{Client, Id, Worker};
use crate::visit::{Bounds, LONGEST};
use crate::{Bytes, Field, List, Piece, Str, Wrong};

/// A window by its number on one channel: `OWN` for that of the renderer's first document, another below `OTHERS` for one whose container is in the
/// renderer, or that one of its documents opened, which gave it that number, and one from `OTHERS` on for any other, whose number the zone gave.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct Navigable(pub u32);

impl Navigable {
    pub const OWN: Navigable = Navigable(0);
    pub const OTHERS: u32 = 1 << 31;

    /// Whether the renderer gave it.
    pub fn is_given_here(self) -> bool {
        self != Navigable::OWN && self.0 < Navigable::OTHERS
    }
}

impl Field for Navigable {
    const MOST: usize = u32::MOST;

    fn write(&self, to: &mut Vec<u8>) {
        self.0.write(to);
    }

    fn read(from: &mut Piece<'_>) -> Result<Navigable, Wrong> {
        u32::read(from).map(Navigable)
    }
}

/// §7.3.1.7 "target name", of which no more is told.
pub type Name = Str<4096>;

choice! {
    /// How a window of a frame came to be there, as its renderer says it. The zone says `Script` of all.
    #[derive(Copy)]
    pub enum Entered {
        /// A script ran: the frame is no other's that was there before, also where its document is loaded again.
        Script = 1,
        /// The parser came to it, and a request for its document follows, or none does.
        Asks = 2,
        Rests = 3,
    }
}

choice! {
    /// What became of a window. A renderer says it of those whose containers it has, or that its documents opened, and of the names of those
    /// whose documents it has; and hears it of the others, with the origin of what each shows.
    pub enum Change {
        /// It is there, in the document that `around` shows, with so many windows before it.
        Enters { window: Navigable, around: Navigable, place: u32, name: Name, entered: Entered, } = 1,
        Named { window: Navigable, name: Name, } = 2,
        /// It is gone, with all that is in it. Of a tab's own a renderer asks for that: HTML §7.2.2.1 "close".
        Leaves { window: Navigable, } = 3,
        /// It shows a document of this origin, as a page sees it. The zone alone says it.
        Shows { window: Navigable, origin: Str<1024>, } = 4,
        /// It is that of a tab, which the document of `opener` opened: §7.3.2.2 "create a new auxiliary browsing context". A renderer that says it
        /// shows an `about:blank` in it, and gave it its number. `popup`: it is one, which is to stand so; the zone does not say that of another's.
        Opens { window: Navigable, opener: Option<Navigable>, name: Name, popup: Option<Bounds>, } = 5,
        /// Its "opener browsing context" is that of this window, which is told of one that the renderer has the document of, or is null from now on.
        Opener { window: Navigable, opener: Option<Navigable>, } = 6,
        /// It shows a document that no answer brought, an `about:blank` or that of a `srcdoc`, which speaks as the document that led there. A renderer
        /// alone says it, of a frame of its own whose document before that is gone.
        Local { window: Navigable, } = 7,
    }
}

choice! {
    /// Where a message goes.
    pub enum To {
        /// §9.3.3 "window post message steps", from the document of one window to that of another. `target`: the origin that alone is to have it, as
        /// its serialization, or `*`.
        Window { from: Navigable, to: Navigable, target: Str<1024>, } = 1,
        /// §9.4.4 "message port post message steps", to the other end of this port.
        Port { port: Port, } = 2,
        /// Service Workers §3.1.5 postMessage(), from the document of this window, or from the service worker that it is there for, to the worker of
        /// this number of its storage key.
        Worker { from: Navigable, worker: u32, } = 3,
        /// Service Workers §4.2.6 postMessage() of a Client, from a service worker.
        Client { client: Id, } = 4,
        /// HTML §9.5 Broadcasting to other browsing contexts: to each other renderer that has a document of the storage key of this window's.
        Channel { from: Navigable, name: Str<LONGEST>, } = 5,
    }
}

record! {
    pub struct Post {
        pub to: To,
        /// Those that it takes along.
        pub ports: List<Goes, { ports::MOST }>,
        /// What a renderer reads and writes: the zone does not look at it.
        pub value: Bytes<LONGEST>,
        /// The last message that had come to the renderer by then, by `Posted::number`, or 0.
        pub came: u32,
    }
}

record! {
    /// A message of a line of what two windows say to each other, as the solvers of their documents have it: `renderer/web/src/talk.rs`. The zone looks at none of it.
    #[derive(Copy)]
    pub struct Event { pub place: u32, pub digest: Option<u32>, }
}

record! {
    /// A message that a path of a solver posted which the visit does not take. It goes to the solver of the document that is to have it, and to no visit.
    pub struct Proposed {
        /// The window of the renderer that says or hears it, and the other one.
        pub own: Navigable,
        pub other: Navigable,
        /// The origin that alone is to have it, or `*`. Where it comes, the origin of who posted it, by the zone's record.
        pub origin: Str<1024>,
        /// As `Post::value`.
        pub value: Bytes<LONGEST>,
        pub is: Event,
        /// The one before it on its line, and the last that had come back by then.
        pub before: Event,
        pub heard: Event,
        /// Whether no visit comes to where it is said.
        pub is_forced: bool,
        /// The origins of the documents whose messages the path rests on. Checked: the renderer was brought one of each.
        pub with: List<Str<1024>, 64>,
    }
}

impl Proposed {
    /// The bytes that the parts of the message carry.
    pub fn bytes(&self) -> Vec<u8> {
        let mut bytes = Vec::new();
        self.write(&mut bytes);
        bytes
    }

    pub fn of(bytes: &[u8]) -> Result<Proposed, Wrong> {
        Piece::whole(bytes)
    }
}

choice! {
    /// The same where the message comes.
    pub enum From {
        Window { from: Navigable, to: Navigable, } = 1,
        /// To this port, from its other end.
        Port { port: Port, } = 2,
        /// To the service worker that the renderer is there for, as the event of this number: from a document, and from another worker.
        Client { number: u32, client: Client, } = 3,
        Fellow { number: u32, worker: Worker, } = 4,
        /// To the ServiceWorkerContainer of this window's document, from a service worker.
        Worker { to: Navigable, worker: Worker, } = 5,
        /// To the channels of this name in the storage partition of this window's document.
        Channel { to: Navigable, name: Str<LONGEST>, } = 6,
    }
}

record! {
    /// A `Post` as it comes to who has it.
    pub struct Posted {
        pub from: From,
        /// The ports that came with it, whose numbers are new.
        pub ports: List<Port, { ports::MOST }>,
        pub value: Bytes<LONGEST>,
        /// The origin of who sent it, by the zone's record. A page hears it of a message to a window alone.
        pub origin: Str<1024>,
        /// 1 for the first that this renderer is brought, and one more for each behind that.
        pub number: u32,
        /// How many messages this renderer had posted, wherever those went, up to the last that had come to the sender by then: this may answer
        /// them, and is owed to no path that did not post these.
        pub read: u32,
        /// Of one from window to window how many the sender's page had posted from that one to this with it, else 0.
        pub place: u32,
        /// Whether the person had done something in the sender's page: it may say what they typed.
        pub is_acted: bool,
    }
}

impl Posted {
    /// The bytes that the parts of the message carry.
    pub fn bytes(&self) -> Vec<u8> {
        let mut bytes = Vec::new();
        self.write(&mut bytes);
        bytes
    }

    pub fn of(bytes: &[u8]) -> Result<Posted, Wrong> {
        Piece::whole(bytes)
    }
}

impl Post {
    /// What this one counts for.
    pub fn weighs(&self) -> u32 {
        let name = match &self.to {
            To::Channel { name, .. } => name.len(),
            _ => 0,
        };
        Post::weight(name + self.value.len(), self.ports.len())
    }

    /// What a message of so many bytes and ports counts for, which an empty one does too: the zone has a record of it and of each port.
    pub fn weight(bytes: usize, ports: usize) -> u32 {
        (bytes + ports * 512 + 256) as u32
    }
}

/// How much of messages a renderer may have said that was not `Input::PostsTaken`, by `Post::weight`, beside a first one of any length. The zone
/// ends one that says more: it keeps them for others, who may not read.
pub const ROOM: u32 = 1 << 20;
