//! HTML §9.4.2 "Message channels" of which two renderers have an end each. The zone has them all and names a port on each channel, as it does
//! windows; what is posted to one that is not started, or that is on its way, waits in the zone.

use crate::field::{choice, record};
use crate::windows::Navigable;
use crate::{Field, Piece, Wrong};

/// A port by its number on one channel, below `Navigable::OTHERS` where the renderer gave it that.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct Port(pub u32);

impl Port {
    /// Whether the zone gave the number.
    pub fn is_zones(self) -> bool {
        self.0 >= Navigable::OTHERS
    }
}

impl Field for Port {
    const MOST: usize = u32::MOST;

    fn write(&self, to: &mut Vec<u8>) {
        self.0.write(to);
    }

    fn read(from: &mut Piece<'_>) -> Result<Port, Wrong> {
        u32::read(from).map(Port)
    }
}

/// How many ports one message takes along.
pub const MOST: usize = 1000;

record! {
    /// §9.4.4 "transfer steps" of a port that goes along with a message.
    pub struct Goes {
        pub port: Port,
        /// Whether `port` is not the one that goes, but the other end of it, which stays and was of the renderer alone. Its channel begins.
        pub is_new: bool,
        /// How many messages it had here since it came, which its next owner does not have again.
        pub heard: u32,
    }
}

choice! {
    /// What else a renderer does with a port that the zone knows.
    pub enum Does {
        /// §9.4.4 "start()": what waits for it comes.
        Starts { port: Port, } = 1,
        /// No more comes of it, and none is to come.
        Closes { port: Port, } = 2,
        /// So many messages it had since it came, so the zone need not keep them for another owner.
        Heard { port: Port, count: u32, } = 3,
    }
}
