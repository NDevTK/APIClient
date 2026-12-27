//! The zone's HttpServerProperties (net/http/http_server_properties.cc), which outlive the network process: which servers spoke HTTP/2 to a
//! partition, by which a send's connection waits for another's session (HttpStreamFactory's throttle).

use std::time::{SystemTime, UNIX_EPOCH};

use apiclient_net_stack::base::network_anonymization_key::NetworkAnonymizationKey;
use apiclient_net_stack::base::scheme_host_port::SchemeHostPort;
use apiclient_net_stack::base::single_thread_task_runner::SingleThreadTaskRunner;
use apiclient_net_stack::base::time::{Clock, Time, TimeTicks};
use apiclient_net_stack::http::http_server_properties::HttpServerProperties;
use url::Url;

struct WallClock;

impl Clock for WallClock {
    fn now(&mut self) -> Time {
        let since = SystemTime::now().duration_since(UNIX_EPOCH);
        let since = since.expect("the clock is after 1970").as_millis();
        let millis = i64::try_from(since).expect("milliseconds since 1970 fit an i64");
        Time::from_milliseconds_since_unix_epoch(millis)
    }

    fn now_ticks(&mut self) -> TimeTicks {
        unreachable!("no alternative service is broken here, whose expiry has ticks")
    }
}

pub struct ServerProperties(HttpServerProperties);

impl Default for ServerProperties {
    fn default() -> Self {
        // It runs the expiry of broken alternative services, of which the zone knows none.
        let tasks = SingleThreadTaskRunner::new(Time::UNIX_EPOCH, TimeTicks::default());
        Self(HttpServerProperties::new(Box::new(WallClock), &tasks))
    }
}

fn key(url: &str, partition: &str) -> (SchemeHostPort, NetworkAnonymizationKey) {
    let url = Url::parse(url, None).expect("the zone sends an address that it parsed");
    let partition = NetworkAnonymizationKey::create_same_site(partition);
    (SchemeHostPort::from_url(&url), partition)
}

impl ServerProperties {
    /// GetSupportsSpdy of the server of `url`, which HTTP/2 is spoken with over TLS alone.
    pub fn supports_spdy(&self, url: &str, partition: &str) -> bool {
        let (server, partition) = key(url, partition);
        server.scheme() == "https" && self.0.get_supports_spdy(&server, &partition)
    }

    /// SetSupportsSpdy: the server of `url` answered over HTTP/2.
    pub fn set_supports_spdy(&self, url: &str, partition: &str) {
        let (server, partition) = key(url, partition);
        self.0.set_supports_spdy(&server, &partition, true);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_server_is_known_to_the_partition_that_it_answered() {
        let servers = ServerProperties::default();
        servers.set_supports_spdy("https://a.test/x", "https://a.test");
        for (url, partition, expected) in [
            ("https://a.test/y", "https://a.test", true),
            ("https://a.test:444/y", "https://a.test", false),
            ("http://a.test/y", "https://a.test", false),
            ("https://a.test/y", "https://b.test", false),
        ] {
            assert_eq!(servers.supports_spdy(url, partition), expected, "{url}");
        }
    }
}
