//! What both sides of XDND, version 5, have between them on X11: the target's (x11_drops.rs) and the source's (x11_drags.rs).

use x11rb::connection::Connection;
use x11rb::protocol::xproto::{Atom, ClientMessageEvent, ConnectionExt, EventMask, Window};
use x11rb::rust_connection::RustConnection;

use crate::drag_over::effect;

x11rb::atom_manager! {
    pub Atoms: AtomsCookie {
        INCR, TARGETS,
        XdndActionCopy, XdndActionLink, XdndActionList, XdndActionMove, XdndAware, XdndDrop, XdndEnter, XdndFinished, XdndLeave,
        XdndPosition, XdndProxy, XdndSelection, XdndStatus, XdndTypeList,
        ANSWERED: b"_APICLIENT_DRAG_DOES",
        TRANSFER: b"_APICLIENT_DROP",
    }
}

pub type Failed = Box<dyn std::error::Error>;

pub const VERSION: u32 = 5;
/// The first version whose messages have a time and an action.
pub const OLDEST: u32 = 3;

impl Atoms {
    /// Of `effect`, or 0 for what is none of these.
    pub fn effect(&self, action: Atom) -> u32 {
        match action {
            of if of == self.XdndActionCopy => effect::COPY,
            of if of == self.XdndActionLink => effect::LINK,
            of if of == self.XdndActionMove => effect::MOVE,
            _ => 0,
        }
    }

    pub fn action(&self, effect: u32) -> Atom {
        match effect {
            effect::COPY => self.XdndActionCopy,
            effect::LINK => self.XdndActionLink,
            effect::MOVE => self.XdndActionMove,
            _ => x11rb::NONE,
        }
    }
}

/// Sends `to` the message of this kind about the window `of`, which is another one where `to` is its proxy.
pub fn says(
    c: &RustConnection,
    (to, of): (Window, Window),
    kind: Atom,
    data: [u32; 5],
) -> Result<(), Failed> {
    let message = ClientMessageEvent::new(32, of, kind, data);
    c.send_event(false, to, EventMask::NO_EVENT, message)?;
    c.flush()?;
    Ok(())
}
