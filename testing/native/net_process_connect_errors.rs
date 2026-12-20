//! A connect's net error through the sealed network process: the zone's connect to a port nothing listens on
//! fails ECONNREFUSED, which crosses the protocol typed and answers the send ERR_CONNECTION_REFUSED, as Chrome
//! 155's NetLog reports TCP_CONNECT for the same case; the same refusal of a proxy's port answers
//! ERR_PROXY_CONNECTION_FAILED (HttpProxyConnectJob's DoTransportConnectComplete).
//!
//!   cargo test -p apiclient-net-process --test net_process_connect_errors

use std::net::TcpListener;
use std::path::Path;

use apiclient_net::{
    CredentialState, NetProcess, PrivacyMode, Request, RequestPriority, SendError,
};
use apiclient_sandbox::pump::Pump;

fn get(url: &str) -> Request {
    Request {
        method: "GET".into(),
        url: url.into(),
        headers: vec![],
        body: None,
        priority: RequestPriority::Medium,
        priority_incremental: false,
    }
}

/// A loopback port nothing listens on: a listener's, closed.
fn refused_port() -> u16 {
    let l = TcpListener::bind("127.0.0.1:0").expect("a loopback listener");
    l.local_addr().expect("its address").port()
}

/// The error send `url` is answered with, through a fresh network process.
fn answer(url: &str) -> String {
    let pump = Pump::new();
    let bin = Path::new(env!("CARGO_BIN_EXE_apiclient-net-process"));
    let mut net = NetProcess::spawn(&pump, bin, &[]).expect("the network process starts sealed");
    let credentialed = CredentialState::Credentialed;
    let id = net
        .issue(
            "http://127.0.0.1",
            PrivacyMode::Disabled,
            &get(url),
            credentialed,
        )
        .expect("issued");
    let answers = net.next_answers();
    let why = match answers.as_slice() {
        [(got, Err(SendError::Network(why)))] if *got == id => why.clone(),
        a => panic!("the send failed, and was answered {a:?}"),
    };
    net.finish();
    why
}

fn set_env(name: &str, value: Option<&str>) {
    match value {
        // SAFETY: the test runs one thread while it changes the environment.
        Some(v) => unsafe { std::env::set_var(name, v) },
        // SAFETY: as above.
        None => unsafe { std::env::remove_var(name) },
    }
}

fn main() {
    apiclient_sandbox::enter_reaper_if_requested();
    apiclient_check::install();
    for name in [
        "all_proxy",
        "ALL_PROXY",
        "http_proxy",
        "HTTP_PROXY",
        "no_proxy",
        "NO_PROXY",
    ] {
        set_env(name, None);
    }
    let why = answer(&format!("http://127.0.0.1:{}/", refused_port()));
    assert!(why.starts_with("net::ERR_CONNECTION_REFUSED: "), "{why}");

    let proxy = format!("http://127.0.0.1:{}", refused_port());
    set_env("http_proxy", Some(&proxy));
    set_env("HTTP_PROXY", Some(&proxy));
    let why = answer("http://example.test/");
    assert!(
        why.starts_with("net::ERR_PROXY_CONNECTION_FAILED: "),
        "{why}"
    );
    println!("net_process_connect_errors: every row holds");
}
