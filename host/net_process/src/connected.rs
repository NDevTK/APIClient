//! What each connection reaches that a request is to go over, before a byte of it does: `ConnectedCallback`, as services/network/url_loader.cc's
//! OnConnected and websocket.cc's have it. Whether one may go where it was not let go to is the zone's to say.

use std::cell::{Cell, RefCell};
use std::net::IpAddr;
use std::rc::Rc;

use apiclient_net::address_space::{Space, Spaces};
use apiclient_net_stack::base::completion_once_callback::CompletionOnceCallback;
use apiclient_net_stack::base::ip_endpoint::IpEndPoint;
use apiclient_net_stack::base::net_errors::{ERR_IO_PENDING, OK};
use apiclient_net_stack::http::http_network_transaction::ConnectedCallback;

/// Of one send or WebSocket.
#[derive(Clone)]
pub struct Reach(Rc<State>);

struct State {
    spaces: Cell<Spaces>,
    /// That of the last connection.
    space: Cell<Space>,
    /// The zone is to be told of it.
    is_asked: Cell<bool>,
    waits: RefCell<Option<CompletionOnceCallback>>,
}

fn space_of(endpoint: &IpEndPoint) -> Space {
    let bytes = endpoint.address().bytes();
    let v4 = <[u8; 4]>::try_from(bytes).map(IpAddr::from);
    let of = v4.or_else(|_| <[u8; 16]>::try_from(bytes).map(IpAddr::from));
    Space::of(of.expect("a connection's address is of one of the two kinds"))
}

impl Reach {
    pub fn new(spaces: Spaces) -> Reach {
        Reach(Rc::new(State {
            spaces: Cell::new(spaces),
            space: Cell::default(),
            is_asked: Cell::new(false),
            waits: RefCell::default(),
        }))
    }

    pub fn callback(&self) -> ConnectedCallback {
        let of = self.0.clone();
        Box::new(move |endpoint, is_direct, goes_on| {
            let space = match is_direct {
                true => space_of(endpoint),
                false => Space::Public,
            };
            of.space.set(space);
            if of.spaces.get().has(space) {
                return OK;
            }
            of.is_asked.set(true);
            *of.waits.borrow_mut() = Some(goes_on);
            ERR_IO_PENDING
        })
    }

    pub fn space(&self) -> Space {
        self.0.space.get()
    }

    /// What the zone is to be asked of, once for each time that it waits.
    pub fn take_asked(&self) -> Option<Space> {
        self.0.is_asked.take().then(|| self.space())
    }

    /// The zone has it go on, there and wherever is as public.
    pub fn goes_on(&self) {
        let waits = self.0.waits.take();
        let goes_on = waits.expect("the zone answers one that waits");
        self.0.spaces.set(Spaces::from(self.space()));
        goes_on(OK);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use apiclient_net_stack::base::ip_address::IpAddress;

    #[test]
    fn a_request_waits_where_it_was_not_let_go_to() {
        let done = Rc::new(Cell::new(None));
        let reach = Reach::new(Spaces::from(Space::Public));
        let connected = |address: &[u8], is_direct| {
            let done = done.clone();
            let endpoint = IpEndPoint::new(IpAddress::from_bytes(address), 80);
            let goes_on = Box::new(move |result| done.set(Some(result)));
            reach.callback()(&endpoint, is_direct, goes_on)
        };
        assert_eq!(connected(&[8, 8, 8, 8], true), OK);
        assert_eq!((reach.space(), reach.take_asked()), (Space::Public, None));
        assert_eq!(connected(&[127, 0, 0, 1], false), OK);
        assert_eq!(connected(&[10, 0, 0, 1], true), ERR_IO_PENDING);
        assert_eq!(reach.take_asked(), Some(Space::Local));
        assert_eq!((reach.take_asked(), done.get()), (None, None));
        reach.goes_on();
        assert_eq!(done.get(), Some(OK));
        assert_eq!(connected(&[10, 0, 0, 2], true), OK);
        assert_eq!(connected(&[127, 0, 0, 1], true), ERR_IO_PENDING);
        assert_eq!(reach.take_asked(), Some(Space::Loopback));
    }
}
