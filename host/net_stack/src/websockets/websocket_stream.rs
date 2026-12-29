//! Chromium net/websockets/websocket_stream.cc: the opening handshake as a request, from its start to a stream of
//! frames or the reason there is none.

use std::cell::RefCell;
use std::rc::{Rc, Weak};

use super::websocket_handshake_stream_base::{
    Failure, Upgraded, WebSocketHandshakeStreamCreateHelper,
};
use crate::base::net_errors::*;
use crate::base::proxy_chain::ProxyChain;
use crate::base::request_priority::DEFAULT_PRIORITY;
use crate::base::single_thread_task_runner::SingleThreadTaskRunner;
use crate::base::time::TimeDelta;
use crate::base::timer::OneShotTimer;
use crate::from_here;
use crate::http::http_network_transaction::{ConnectedCallback, HttpNetworkTransaction};
use crate::http::http_request_info::HttpRequestInfo;
use crate::http::http_status_code::{
    HTTP_OK, HTTP_PROXY_AUTHENTICATION_REQUIRED, HTTP_SWITCHING_PROTOCOLS, HTTP_UNAUTHORIZED,
};
use crate::socket::transport_client_socket_pool::{GroupId, Pool, SendStreamFactory};

/// kHandshakeTimeoutIntervalInSeconds.
const HANDSHAKE_TIMEOUT: TimeDelta = TimeDelta::from_seconds(240);

/// What a handshake ended with: its net result, once it did.
type Done = Rc<RefCell<Option<NetError>>>;

/// WebSocketStreamRequestImpl.
pub struct WebSocketStreamRequest {
    transaction: Rc<HttpNetworkTransaction>,
    helper: Rc<WebSocketHandshakeStreamCreateHelper>,
    done: Done,
    timer: OneShotTimer,
}

impl WebSocketStreamRequest {
    /// CreateAndConnectStream: `info`, a GET whose helper names the subprotocols asked for, as request `id` of
    /// `partition` through `proxy_chain`.
    pub fn start(
        pool: &Rc<Pool>,
        task_runner: &Rc<SingleThreadTaskRunner>,
        id: u64,
        partition: &str,
        info: HttpRequestInfo,
        proxy_chain: ProxyChain,
        connected: ConnectedCallback,
    ) -> Self {
        let helper = info
            .websocket
            .clone()
            .expect("a WebSocket's request carries its helper");
        // ChangeWebSocketSchemeToHttpScheme: the connection is one for https or http.
        let scheme = match info.url.scheme() {
            "wss" => "https",
            "ws" => "http",
            other => panic!("the zone opened a WebSocket to a URL of the scheme {other}"),
        };
        let group = GroupId {
            destination: (
                scheme.to_owned(),
                info.url
                    .host()
                    .expect("a ws or wss URL has a host")
                    .to_string(),
                info.url
                    .port_or_default()
                    .expect("a ws or wss URL has a port"),
            ),
            privacy_mode: info.privacy_mode,
            partition: partition.to_owned(),
            proxy_chain,
            is_websocket: true,
        };
        let factory = Rc::new(SendStreamFactory {
            pool: pool.clone(),
            send: id,
            group,
            // The lock on the host has them one behind the other as it is.
            supports_spdy: false,
        });
        let transaction = HttpNetworkTransaction::new(DEFAULT_PRIORITY, factory);
        transaction.set_connected_callback(connected);
        let done = Done::default();
        let ended = Rc::downgrade(&done);
        let rv = transaction.start(Rc::new(info), Box::new(move |rv| end(&ended, rv)));
        assert_eq!(rv, ERR_IO_PENDING, "Start always waits for its stream");
        let timer = OneShotTimer::new(task_runner);
        let ended = Rc::downgrade(&done);
        timer.start(
            from_here!(),
            HANDSHAKE_TIMEOUT,
            Box::new(move || end(&ended, ERR_TIMED_OUT)),
        );
        Self {
            transaction,
            helper,
            done,
            timer,
        }
    }

    /// OnResponseStarted: the stream, or why there is none, once the handshake is over; the request is then done.
    pub fn take_result(&self) -> Option<Result<Upgraded, Failure>> {
        let rv = self.done.borrow_mut().take()?;
        self.timer.stop();
        let result = self.result(rv);
        self.transaction.destroy();
        Some(result)
    }

    /// Whether the whole request was handed to the connection.
    pub fn request_sent(&self) -> bool {
        self.transaction.request_sent()
    }

    /// The reader is gone: no result follows.
    pub fn cancel(self) {
        self.transaction.destroy();
    }

    fn result(&self, rv: NetError) -> Result<Upgraded, Failure> {
        let failure = |message: &str, net_error, response_code| {
            Err(Failure {
                message: message.to_owned(),
                net_error,
                response_code,
            })
        };
        if rv != OK {
            // ReportFailure: what the handshake's stream said, else the net error.
            if let Some(failure) = self.helper.failure.take() {
                return Err(failure);
            }
            return failure(
                &match rv {
                    ERR_TIMED_OUT => "WebSocket opening handshake timed out".to_owned(),
                    ERR_TUNNEL_CONNECTION_FAILED => {
                        "Establishing a tunnel via proxy server failed.".to_owned()
                    }
                    _ => format!("Error in connection establishment: {}", error_to_string(rv)),
                },
                rv,
                None,
            );
        }
        let response = self.transaction.get_response_info();
        let code = response
            .borrow()
            .headers
            .as_ref()
            .expect("a transaction that ended OK read its head")
            .response_code();
        match code {
            // The server's upgrade, or its answer to an HTTP/2 session's CONNECT.
            HTTP_SWITCHING_PROTOCOLS | HTTP_OK => {
                let stream = self.helper.stream.borrow().as_ref().and_then(Weak::upgrade);
                match stream.and_then(|stream| stream.upgrade()) {
                    Some(upgraded) => Ok(upgraded),
                    None => failure(
                        "Handshake stream is not readable.",
                        ERR_CONNECTION_CLOSED,
                        None,
                    ),
                }
            }
            HTTP_UNAUTHORIZED => failure(
                "HTTP Authentication failed; no valid credentials available",
                OK,
                Some(code),
            ),
            HTTP_PROXY_AUTHENTICATION_REQUIRED => {
                failure("Proxy authentication failed", OK, Some(code))
            }
            _ => unreachable!("the handshake's stream passes no answer of status {code}"),
        }
    }
}

/// The first of the transaction's end and the timeout is the handshake's.
fn end(done: &Weak<RefCell<Option<NetError>>>, rv: NetError) {
    if let Some(done) = done.upgrade() {
        done.borrow_mut().get_or_insert(rv);
    }
}
