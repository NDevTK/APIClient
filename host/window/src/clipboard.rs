//! The system clipboard, which a person's Copy puts a text on.
//!
//! X11 (ICCCM §2 Peer-to-Peer Communication by Means of Selections): the owner of the CLIPBOARD selection holds the text
//! and answers each client that asks for it, so one thread with its own connection and window owns the selection for as
//! long as the process runs. x11rb is the connection winit already links.
//!
//! Named residual. Not covered: Windows, macOS, and a Wayland session with no X server. Next diff builds: SetClipboardData,
//! NSPasteboard and wl_data_device's selection here. Absence shows as: a detail with no Copy buttons, or one saying why
//! the text was not copied.

/// Whether this build can put a text on the clipboard.
pub const AVAILABLE: bool = cfg!(target_os = "linux");

#[cfg(not(target_os = "linux"))]
pub fn write_text(_: &str) -> Result<(), String> {
    Err("this system's clipboard is not built".to_owned())
}

#[cfg(target_os = "linux")]
pub use x11::write_text;

#[cfg(target_os = "linux")]
mod x11 {
    use std::error::Error;
    use std::sync::{Arc, Mutex, PoisonError};

    use x11rb::connection::{Connection, RequestConnection};
    use x11rb::protocol::Event;
    use x11rb::protocol::xproto::{
        Atom, AtomEnum, ConnectionExt, CreateWindowAux, EventMask, PropMode,
        SELECTION_NOTIFY_EVENT, SelectionNotifyEvent, SelectionRequestEvent, Window, WindowClass,
    };
    use x11rb::rust_connection::RustConnection;
    use x11rb::wrapper::ConnectionExt as _;

    x11rb::atom_manager! {
        Atoms: AtomsCookie { CLIPBOARD, TARGETS, UTF8_STRING, MIME: b"text/plain;charset=utf-8", }
    }

    struct Owner {
        connection: Arc<RustConnection>,
        window: Window,
        atoms: Atoms,
        text: Arc<Mutex<String>>,
    }

    static OWNER: Mutex<Option<Owner>> = Mutex::new(None);

    /// The room a request's own fields take beside a property's bytes.
    const REQUEST_HEAD: usize = 64;

    fn open() -> Result<Owner, Box<dyn Error>> {
        let (connection, screen) = x11rb::connect(None)?;
        let atoms = Atoms::new(&connection)?.reply()?;
        let window = connection.generate_id()?;
        let root = connection.setup().roots[screen].root;
        connection.create_window(
            0,
            window,
            root,
            0,
            0,
            1,
            1,
            0,
            WindowClass::INPUT_ONLY,
            0,
            &CreateWindowAux::new(),
        )?;
        let owner = Owner {
            connection: Arc::new(connection),
            window,
            atoms,
            text: Arc::new(Mutex::new(String::new())),
        };
        let (connection, text) = (Arc::clone(&owner.connection), Arc::clone(&owner.text));
        std::thread::Builder::new()
            .name("clipboard".to_owned())
            .spawn(move || {
                // The connection's end is the X server's, which has no client left to answer.
                while let Ok(event) = connection.wait_for_event() {
                    if let Event::SelectionRequest(ask) = event {
                        let text = text.lock().unwrap_or_else(PoisonError::into_inner).clone();
                        // An asker that went away meanwhile is an error of its own window alone.
                        let _ = answer(&connection, atoms, &ask, &text);
                    }
                }
            })?;
        Ok(owner)
    }

    /// ICCCM §2.2 Responsibilities of the Selection Owner: the conversion stored in the property the asker names, then
    /// a SelectionNotify that says so, or that none was made.
    fn answer(
        c: &RustConnection,
        atoms: Atoms,
        ask: &SelectionRequestEvent,
        text: &str,
    ) -> Result<(), Box<dyn Error>> {
        let text_targets = [atoms.UTF8_STRING, atoms.MIME];
        // An obsolete asker names no property and reads the target's.
        let property: Atom = if ask.property == x11rb::NONE {
            ask.target
        } else {
            ask.property
        };
        let made = if ask.target == atoms.TARGETS {
            let targets = [atoms.TARGETS, atoms.UTF8_STRING, atoms.MIME];
            c.change_property32(
                PropMode::REPLACE,
                ask.requestor,
                property,
                AtomEnum::ATOM,
                &targets,
            )?;
            property
        } else if text_targets.contains(&ask.target) {
            c.change_property8(
                PropMode::REPLACE,
                ask.requestor,
                property,
                ask.target,
                text.as_bytes(),
            )?;
            property
        } else {
            x11rb::NONE
        };
        let notify = SelectionNotifyEvent {
            response_type: SELECTION_NOTIFY_EVENT,
            sequence: 0,
            time: ask.time,
            requestor: ask.requestor,
            selection: ask.selection,
            target: ask.target,
            property: made,
        };
        c.send_event(false, ask.requestor, EventMask::NO_EVENT, notify)?;
        c.flush()?;
        Ok(())
    }

    fn own(owner: &Owner, text: &str) -> Result<(), Box<dyn Error>> {
        if text.len() + REQUEST_HEAD > owner.connection.maximum_request_bytes() {
            return Err("the text is longer than one request to the X server holds".into());
        }
        text.clone_into(&mut owner.text.lock().unwrap_or_else(PoisonError::into_inner));
        let c = &owner.connection;
        let selection = owner.atoms.CLIPBOARD;
        c.set_selection_owner(owner.window, selection, x11rb::CURRENT_TIME)?;
        if c.get_selection_owner(selection)?.reply()?.owner != owner.window {
            return Err("another program holds the clipboard".into());
        }
        Ok(())
    }

    /// Puts `text` on the clipboard, or says why it could not.
    pub fn write_text(text: &str) -> Result<(), String> {
        let mut held = OWNER.lock().unwrap_or_else(PoisonError::into_inner);
        let owner = match held.take() {
            Some(o) => o,
            None => open().map_err(|e| e.to_string())?,
        };
        // A connection that failed is not kept, so the next copy opens another.
        own(&owner, text).map_err(|e| e.to_string())?;
        *held = Some(owner);
        Ok(())
    }
}
