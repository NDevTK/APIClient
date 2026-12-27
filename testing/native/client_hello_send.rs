//! Writes the stack's first ClientHello (apiclient-net-stack's ssl::client_hello) for testing/wire_hello.mjs to
//! compare with Chrome's: `count` connections to the capture endpoint on loopback `port`, each carrying one
//! freshly built hello for `host` in its plaintext records, closed once the endpoint answers or closes.
//!
//!   client_hello_send <port> <host> <count> <ech 0|1>
//!
//! `ech 0` mirrors a Chrome whose EncryptedClientHelloEnabled policy is false.

use apiclient_net_stack::base::rand_util::OsRng;
use std::io::{Read, Write};
use std::net::TcpStream;
use std::time::Duration;

use apiclient_net_stack::ssl::cipher_suites::has_aes_hardware;
use apiclient_net_stack::ssl::client_hello::{Platform, client_hello};
use apiclient_net_stack::ssl::ssl_config::{SslConfig, SslContextConfig};
use apiclient_net_stack::ssl::tls_record::Ssl3State;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    assert!(
        args.len() == 4,
        "usage: client_hello_send <port> <host> <count> <ech 0|1>"
    );
    let port: u16 = args[0].parse().expect("a port");
    let count: usize = args[2].parse().expect("a count");
    let context = SslContextConfig::chrome();
    let mut config = SslConfig::https();
    config.ech_enabled = args[3] == "1";
    let platform = Platform {
        aes_hardware: has_aes_hardware(),
    };
    let mut rng = OsRng;
    for _ in 0..count {
        let hello = client_hello(&args[1], &context, &config, platform, &mut rng, &mut || {
            unreachable!("no session is offered, so no clock is read")
        })
        .expect("the host's hello fits its prefixes");
        let mut s = TcpStream::connect(("127.0.0.1", port)).expect("the capture endpoint accepts");
        let mut records = Ssl3State::new();
        records
            .add_message(&hello.message)
            .expect("a plaintext flight seals");
        s.write_all(&records.take_output())
            .expect("the hello is written");
        s.set_read_timeout(Some(Duration::from_secs(5)))
            .expect("a read timeout");
        // The endpoint's ServerHello flight, or its close, says the hello was read whole.
        let _ = s.read(&mut [0u8; 1]);
    }
    println!("sent\t{count}\taes_hardware {}", platform.aes_hardware);
}
