//! net/http/http_auth_cache_unittest.cc at 159.0.8154.112, case for case. The ClearEntriesAddedBetween cases are
//! not ported, with the method (the cache's named residual).

use std::cell::Cell;
use std::rc::Rc;

use super::http_auth::{Scheme, Target};
use super::http_auth_cache::*;
use crate::base::auth::AuthCredentials;
use crate::base::network_anonymization_key::NetworkAnonymizationKey;
use crate::base::scheme_host_port::SchemeHostPort;
use crate::base::time::{Clock, Time, TimeDelta, TimeTicks};
use url::Url;

const K_REALM1: &str = "Realm1";
const K_REALM2: &str = "Realm2";
const K_REALM3: &str = "Realm3";
const K_REALM4: &str = "Realm4";
const K_REALM5: &str = "Realm5";

/// base::SimpleTestTickClock: ticks the test sets and advances. The cache reads no wall clock.
#[derive(Clone, Default)]
struct TestTickClock(Rc<Cell<TimeTicks>>);

impl TestTickClock {
    fn advance(&self, seconds: i64) {
        self.0.set(self.0.get() + TimeDelta::from_seconds(seconds));
    }
}

impl Clock for TestTickClock {
    fn now(&mut self) -> Time {
        unreachable!("the cache reads no wall clock")
    }
    fn now_ticks(&mut self) -> TimeTicks {
        self.0.get()
    }
}

fn new_cache(key_entries_by_network_anonymization_key: bool) -> HttpAuthCache {
    HttpAuthCache::new(
        key_entries_by_network_anonymization_key,
        Box::new(TestTickClock::default()),
    )
}

fn origin(url: &str) -> SchemeHostPort {
    SchemeHostPort::from_url(&Url::parse(url, None).expect("an address"))
}

fn creds(username: &str, password: &str) -> AuthCredentials {
    AuthCredentials::new(username, password)
}

fn nak() -> NetworkAnonymizationKey {
    NetworkAnonymizationKey::default()
}

/// An entry's address, which the cases compare as Chrome's compare Entry pointers.
fn ptr(entry: Option<&mut Entry>) -> Option<*const Entry> {
    entry.map(|e| e as *const Entry)
}

#[test]
fn basic() {
    let shp = origin("http://www.google.com");
    let shp2 = origin("http://www.foobar.com");
    let mut cache = new_cache(false);
    let server = Target::Server;
    let basic = Scheme::Basic;
    let digest = Scheme::Digest;

    // Add cache entries for 4 realms: "Realm1", "Realm2", "Realm3" and "Realm4".
    cache.add(
        &shp,
        server,
        K_REALM1,
        basic,
        &nak(),
        b"Basic realm=Realm1",
        &creds("realm1-user", "realm1-password"),
        "/foo/bar/index.html",
    );
    cache.add(
        &shp,
        server,
        K_REALM2,
        basic,
        &nak(),
        b"Basic realm=Realm2",
        &creds("realm2-user", "realm2-password"),
        "/foo2/index.html",
    );
    cache.add(
        &shp,
        server,
        K_REALM3,
        basic,
        &nak(),
        b"Basic realm=Realm3",
        &creds("realm3-basic-user", "realm3-basic-password"),
        "",
    );
    cache.add(
        &shp,
        server,
        K_REALM3,
        digest,
        &nak(),
        b"Digest realm=Realm3",
        &creds("realm3-digest-user", "realm3-digest-password"),
        "/baz/index.html",
    );
    cache.add(
        &shp,
        server,
        K_REALM4,
        basic,
        &nak(),
        b"Basic realm=Realm4",
        &creds("realm4-basic-user", "realm4-basic-password"),
        "/",
    );
    cache.add(
        &shp2,
        server,
        K_REALM5,
        basic,
        &nak(),
        b"Basic realm=Realm5",
        &creds("realm5-user", "realm5-password"),
        "/",
    );
    cache.add(
        &shp2,
        server,
        K_REALM3,
        basic,
        &nak(),
        b"Basic realm=Realm3",
        &creds("realm3-basic-user", "realm3-basic-password"),
        "",
    );

    // There is no Realm5 at the first origin.
    assert!(
        cache
            .lookup(&shp, server, K_REALM5, basic, &nak())
            .is_none()
    );
    // Another scheme of the same host is another origin.
    assert!(
        cache
            .lookup(
                &origin("https://www.google.com"),
                server,
                K_REALM3,
                basic,
                &nak()
            )
            .is_none()
    );
    // A scheme the realm has no entry for.
    assert!(
        cache
            .lookup(
                &origin("https://www.google.com"),
                server,
                K_REALM1,
                digest,
                &nak()
            )
            .is_none()
    );

    // The Basic entry of Realm3, with the default port written out.
    let entry = cache
        .lookup(
            &origin("http://www.google.com:80"),
            server,
            K_REALM3,
            basic,
            &nak(),
        )
        .unwrap();
    assert_eq!(entry.scheme(), basic);
    assert_eq!(entry.realm(), K_REALM3);
    assert_eq!(entry.auth_challenge(), b"Basic realm=Realm3");
    assert_eq!(entry.credentials().username(), "realm3-basic-user");
    assert_eq!(entry.credentials().password(), "realm3-basic-password");
    let entry = entry as *const Entry;

    // The same realm and scheme at another origin is another entry.
    let entry2 = ptr(cache.lookup(
        &origin("http://www.foobar.com:80"),
        server,
        K_REALM3,
        basic,
        &nak(),
    ))
    .unwrap();
    assert_ne!(entry, entry2);

    // Realm3's Digest entry.
    let entry = cache
        .lookup(
            &origin("http://www.google.com:80"),
            server,
            K_REALM3,
            digest,
            &nak(),
        )
        .unwrap();
    assert_eq!(entry.scheme(), digest);
    assert_eq!(entry.realm(), K_REALM3);
    assert_eq!(entry.auth_challenge(), b"Digest realm=Realm3");
    assert_eq!(entry.credentials().username(), "realm3-digest-user");
    assert_eq!(entry.credentials().password(), "realm3-digest-password");

    // Realm2.
    let entry = cache.lookup(&shp, server, K_REALM2, basic, &nak()).unwrap();
    assert_eq!(entry.scheme(), basic);
    assert_eq!(entry.realm(), K_REALM2);
    assert_eq!(entry.auth_challenge(), b"Basic realm=Realm2");
    assert_eq!(entry.credentials().username(), "realm2-user");
    assert_eq!(entry.credentials().password(), "realm2-password");

    // Lookups by path: Realm2 at its directory and below, Realm4 at "/" and elsewhere.
    let realm2_entry = cache
        .lookup(&shp, server, K_REALM2, basic, &nak())
        .unwrap()
        .clone();
    let realm4_entry = cache
        .lookup(&shp, server, K_REALM4, basic, &nak())
        .unwrap()
        .clone();
    for (path, expected, equal) in [
        ("/foo2/index.html", &realm2_entry, true),
        ("/foo2/foobar.html", &realm2_entry, true),
        ("/foo2/bar/index.html", &realm2_entry, true),
        ("/foo2/", &realm2_entry, true),
        ("/foo2", &realm4_entry, true),
        ("/", &realm4_entry, true),
        // Paths outside Realm2's space.
        ("/foo3/index.html", &realm2_entry, false),
        ("", &realm2_entry, false),
    ] {
        let entry = cache.lookup_by_path(&shp, server, &nak(), path).unwrap();
        assert_eq!(expected.is_equal_for_testing(entry), equal, "{path:?}");
    }

    // Realm3's Digest entry by path.
    let realm3_digest_entry = cache
        .lookup(&shp, server, K_REALM3, digest, &nak())
        .unwrap()
        .clone();
    for (path, equal) in [("/baz/index.html", true), ("/baz/", true), ("/baz", false)] {
        let entry = cache.lookup_by_path(&shp, server, &nak(), path).unwrap();
        assert_eq!(
            realm3_digest_entry.is_equal_for_testing(entry),
            equal,
            "{path:?}"
        );
    }

    // The empty path finds the entry added with it.
    let entry = cache.lookup_by_path(&shp, server, &nak(), "").unwrap();
    assert_eq!(entry.scheme(), basic);
    assert_eq!(entry.realm(), K_REALM3);
}

/// A server's and a proxy's entries for one origin and realm are kept apart.
#[test]
fn separate_by_target() {
    let (server_user, server_pass, proxy_user, proxy_pass) =
        ("server_user", "server_pass", "proxy_user", "proxy_pass");
    let server_path = "/foo/bar/index.html";
    let shp = origin("http://www.google.com");
    let mut cache = new_cache(false);
    let basic = Scheme::Basic;

    cache.add(
        &shp,
        Target::Server,
        K_REALM1,
        basic,
        &nak(),
        b"Basic realm=Realm1",
        &creds(server_user, server_pass),
        server_path,
    );
    let entry = cache
        .lookup(&shp, Target::Server, K_REALM1, basic, &nak())
        .unwrap();
    assert_eq!(entry.credentials(), &creds(server_user, server_pass));
    let entry = entry as *const Entry;
    assert_eq!(
        Some(entry),
        ptr(cache.lookup_by_path(&shp, Target::Server, &nak(), server_path))
    );
    assert!(
        cache
            .lookup(&shp, Target::Proxy, K_REALM1, basic, &nak())
            .is_none()
    );
    assert!(
        cache
            .lookup_by_path(&shp, Target::Proxy, &nak(), server_path)
            .is_none()
    );

    cache.add(
        &shp,
        Target::Proxy,
        K_REALM1,
        basic,
        &nak(),
        b"Basic realm=Realm1",
        &creds(proxy_user, proxy_pass),
        "/",
    );
    let entry = cache
        .lookup(&shp, Target::Server, K_REALM1, basic, &nak())
        .unwrap();
    assert_eq!(entry.credentials(), &creds(server_user, server_pass));
    let entry = entry as *const Entry;
    assert_eq!(
        Some(entry),
        ptr(cache.lookup_by_path(&shp, Target::Server, &nak(), server_path))
    );
    let entry = cache
        .lookup(&shp, Target::Proxy, K_REALM1, basic, &nak())
        .unwrap();
    assert_eq!(entry.credentials(), &creds(proxy_user, proxy_pass));
    let entry = entry as *const Entry;
    assert_eq!(
        Some(entry),
        ptr(cache.lookup_by_path(&shp, Target::Proxy, &nak(), "/"))
    );

    assert!(cache.remove(
        &shp,
        Target::Server,
        K_REALM1,
        basic,
        &nak(),
        &creds(server_user, server_pass)
    ));
    assert!(
        cache
            .lookup(&shp, Target::Server, K_REALM1, basic, &nak())
            .is_none()
    );
    assert!(
        cache
            .lookup_by_path(&shp, Target::Server, &nak(), server_path)
            .is_none()
    );
    let entry = cache
        .lookup(&shp, Target::Proxy, K_REALM1, basic, &nak())
        .unwrap();
    assert_eq!(entry.credentials(), &creds(proxy_user, proxy_pass));
    let entry = entry as *const Entry;
    assert_eq!(
        Some(entry),
        ptr(cache.lookup_by_path(&shp, Target::Proxy, &nak(), "/"))
    );

    assert!(cache.remove(
        &shp,
        Target::Proxy,
        K_REALM1,
        basic,
        &nak(),
        &creds(proxy_user, proxy_pass)
    ));
    assert!(
        cache
            .lookup(&shp, Target::Server, K_REALM1, basic, &nak())
            .is_none()
    );
    assert!(
        cache
            .lookup_by_path(&shp, Target::Server, &nak(), server_path)
            .is_none()
    );
    assert!(
        cache
            .lookup(&shp, Target::Proxy, K_REALM1, basic, &nak())
            .is_none()
    );
    assert!(
        cache
            .lookup_by_path(&shp, Target::Proxy, &nak(), "/")
            .is_none()
    );
}

#[test]
fn separate_servers_by_network_anonymization_key() {
    let nak1 = NetworkAnonymizationKey::create_same_site("https://foo.test");
    let nak2 = NetworkAnonymizationKey::create_same_site("https://bar.test");
    let shp = origin("http://www.google.com");
    let path = "/";
    let basic = Scheme::Basic;
    let server = Target::Server;
    for key_entries in [false, true] {
        let mut cache = new_cache(key_entries);
        cache.add(
            &shp,
            server,
            K_REALM1,
            basic,
            &nak1,
            b"Basic realm=Realm1",
            &creds("user1", "pass1"),
            path,
        );
        let entry = cache.lookup(&shp, server, K_REALM1, basic, &nak1).unwrap();
        assert_eq!(entry.credentials(), &creds("user1", "pass1"));
        let entry = entry as *const Entry;
        assert_eq!(
            Some(entry),
            ptr(cache.lookup_by_path(&shp, server, &nak1, path))
        );
        if key_entries {
            assert!(cache.lookup(&shp, server, K_REALM1, basic, &nak2).is_none());
            assert!(cache.lookup_by_path(&shp, server, &nak2, path).is_none());
        } else {
            assert_eq!(
                Some(entry),
                ptr(cache.lookup(&shp, server, K_REALM1, basic, &nak2))
            );
            assert_eq!(
                Some(entry),
                ptr(cache.lookup_by_path(&shp, server, &nak2, path))
            );
        }

        // Add the entry under the second key, which overwrites the first entry when the cache is not keyed.
        cache.add(
            &shp,
            server,
            K_REALM1,
            basic,
            &nak2,
            b"Basic realm=Realm1",
            &creds("user2", "pass2"),
            path,
        );
        let entry = cache.lookup(&shp, server, K_REALM1, basic, &nak2).unwrap();
        assert_eq!(entry.credentials(), &creds("user2", "pass2"));
        let entry = entry as *const Entry;
        assert_eq!(
            Some(entry),
            ptr(cache.lookup_by_path(&shp, server, &nak2, path))
        );
        let entry = cache.lookup(&shp, server, K_REALM1, basic, &nak1).unwrap();
        let expected = if key_entries {
            creds("user1", "pass1")
        } else {
            creds("user2", "pass2")
        };
        assert_eq!(entry.credentials(), &expected);
        let entry = entry as *const Entry;
        assert_eq!(
            Some(entry),
            ptr(cache.lookup_by_path(&shp, server, &nak1, path))
        );

        // Remove the entry under the second key.
        assert!(cache.remove(
            &shp,
            server,
            K_REALM1,
            basic,
            &nak2,
            &creds("user2", "pass2")
        ));
        assert!(cache.lookup(&shp, server, K_REALM1, basic, &nak2).is_none());
        assert!(cache.lookup_by_path(&shp, server, &nak2, path).is_none());
        if key_entries {
            let entry = cache.lookup(&shp, server, K_REALM1, basic, &nak1).unwrap();
            assert_eq!(entry.credentials(), &creds("user1", "pass1"));
            let entry = entry as *const Entry;
            assert_eq!(
                Some(entry),
                ptr(cache.lookup_by_path(&shp, server, &nak1, path))
            );
        } else {
            assert!(cache.lookup(&shp, server, K_REALM1, basic, &nak1).is_none());
            assert!(cache.lookup_by_path(&shp, server, &nak1, path).is_none());
        }
    }
}

/// Proxy entries are shared across network anonymization keys, whether or not server entries are keyed.
#[test]
fn never_separate_proxies_by_network_anonymization_key() {
    let nak1 = NetworkAnonymizationKey::create_same_site("https://foo.test");
    let nak2 = NetworkAnonymizationKey::create_same_site("https://bar.test");
    let shp = origin("http://www.google.com");
    let path = "/";
    let basic = Scheme::Basic;
    let proxy = Target::Proxy;
    for key_entries in [false, true] {
        let mut cache = new_cache(key_entries);
        cache.add(
            &shp,
            proxy,
            K_REALM1,
            basic,
            &nak1,
            b"Basic realm=Realm1",
            &creds("user1", "pass1"),
            path,
        );
        let entry = cache.lookup(&shp, proxy, K_REALM1, basic, &nak1).unwrap();
        assert_eq!(entry.credentials(), &creds("user1", "pass1"));
        let entry = entry as *const Entry;
        assert_eq!(
            Some(entry),
            ptr(cache.lookup_by_path(&shp, proxy, &nak1, path))
        );
        assert_eq!(
            Some(entry),
            ptr(cache.lookup(&shp, proxy, K_REALM1, basic, &nak2))
        );
        assert_eq!(
            Some(entry),
            ptr(cache.lookup_by_path(&shp, proxy, &nak2, path))
        );

        // Adding under the second key overwrites the entry.
        cache.add(
            &shp,
            proxy,
            K_REALM1,
            basic,
            &nak2,
            b"Basic realm=Realm1",
            &creds("user2", "pass2"),
            path,
        );
        let entry = cache.lookup(&shp, proxy, K_REALM1, basic, &nak2).unwrap();
        assert_eq!(entry.credentials(), &creds("user2", "pass2"));
        let entry = entry as *const Entry;
        assert_eq!(
            Some(entry),
            ptr(cache.lookup_by_path(&shp, proxy, &nak2, path))
        );
        assert_eq!(
            Some(entry),
            ptr(cache.lookup(&shp, proxy, K_REALM1, basic, &nak1))
        );
        assert_eq!(
            Some(entry),
            ptr(cache.lookup_by_path(&shp, proxy, &nak1, path))
        );

        // Removing it under the empty key removes it for every key.
        assert!(cache.remove(
            &shp,
            proxy,
            K_REALM1,
            basic,
            &nak(),
            &creds("user2", "pass2")
        ));
        assert!(cache.lookup(&shp, proxy, K_REALM1, basic, &nak2).is_none());
        assert!(cache.lookup_by_path(&shp, proxy, &nak2, path).is_none());
        assert!(cache.lookup(&shp, proxy, K_REALM1, basic, &nak1).is_none());
        assert!(cache.lookup_by_path(&shp, proxy, &nak1, path).is_none());
    }
}

/// Changing whether server entries are keyed drops the server entries and keeps the proxy's.
#[test]
fn set_key_server_entries_by_network_anonymization_key() {
    let shp = origin("http://www.google.com");
    let path = "/";
    let basic = Scheme::Basic;
    for initially in [false, true] {
        for to in [false, true] {
            let mut cache = new_cache(initially);
            assert_eq!(
                cache.key_server_entries_by_network_anonymization_key(),
                initially
            );
            cache.add(
                &shp,
                Target::Proxy,
                K_REALM1,
                basic,
                &nak(),
                b"Basic realm=Realm1",
                &creds("user1", "pass1"),
                path,
            );
            cache.add(
                &shp,
                Target::Server,
                K_REALM1,
                basic,
                &nak(),
                b"Basic realm=Realm1",
                &creds("user2", "pass2"),
                path,
            );
            assert!(
                cache
                    .lookup(&shp, Target::Proxy, K_REALM1, basic, &nak())
                    .is_some()
            );
            assert!(
                cache
                    .lookup(&shp, Target::Server, K_REALM1, basic, &nak())
                    .is_some()
            );

            cache.set_key_server_entries_by_network_anonymization_key(to);
            assert_eq!(cache.key_server_entries_by_network_anonymization_key(), to);

            let entry = cache
                .lookup_by_path(&shp, Target::Proxy, &nak(), path)
                .unwrap();
            assert_eq!(entry.credentials(), &creds("user1", "pass1"));
            let entry = cache.lookup_by_path(&shp, Target::Server, &nak(), path);
            assert_eq!(initially == to, entry.is_some());
            if let Some(entry) = entry {
                assert_eq!(entry.credentials(), &creds("user2", "pass2"));
            }
        }
    }
}

#[test]
fn add_path() {
    let mut entry = Entry::default();
    // Adding a directory's files keeps the one directory.
    entry.add_path("/1/2/3/4/5/x.txt");
    entry.add_path("/1/2/3/4/5/y.txt");
    entry.add_path("/1/2/3/4/5/z.txt");
    assert_eq!(entry.paths().len(), 1);
    assert_eq!(entry.paths().front().unwrap(), "/1/2/3/4/5/");

    // A directory that does not enclose the first is added in front.
    entry.add_path("/1/XXX/q");
    assert_eq!(entry.paths().len(), 2);
    assert_eq!(entry.paths().front().unwrap(), "/1/XXX/");
    assert_eq!(entry.paths().back().unwrap(), "/1/2/3/4/5/");

    // An enclosing directory replaces the one it encloses.
    entry.add_path("/1/2/3/4/x.txt");
    assert_eq!(entry.paths().len(), 2);
    assert_eq!(entry.paths().front().unwrap(), "/1/2/3/4/");
    assert_eq!(entry.paths().back().unwrap(), "/1/XXX/");
    entry.add_path("/1/2/3/x");
    assert_eq!(entry.paths().len(), 2);
    assert_eq!(entry.paths().front().unwrap(), "/1/2/3/");
    assert_eq!(entry.paths().back().unwrap(), "/1/XXX/");

    // The root replaces every directory.
    entry.add_path("/index.html");
    assert_eq!(entry.paths().len(), 1);
    assert_eq!(entry.paths().front().unwrap(), "/");
}

/// Adding to a realm that has an entry updates its credentials and paths.
#[test]
fn add_to_existing_entry() {
    let mut cache = new_cache(false);
    let shp = origin("http://www.foobar.com:70");
    let challenge = b"Basic realm=MyRealm";
    let realm = "MyRealm";
    let basic = Scheme::Basic;
    let orig_entry = cache.add(
        &shp,
        Target::Server,
        realm,
        basic,
        &nak(),
        challenge,
        &creds("user1", "password1"),
        "/x/y/z/",
    ) as *const Entry;
    cache.add(
        &shp,
        Target::Server,
        realm,
        basic,
        &nak(),
        challenge,
        &creds("user2", "password2"),
        "/z/y/x/",
    );
    cache.add(
        &shp,
        Target::Server,
        realm,
        basic,
        &nak(),
        challenge,
        &creds("user3", "password3"),
        "/z/y",
    );
    let entry = cache
        .lookup(&shp, Target::Server, realm, basic, &nak())
        .unwrap();
    assert!(std::ptr::eq(entry, orig_entry));
    assert_eq!(entry.credentials(), &creds("user3", "password3"));
    assert_eq!(entry.paths().len(), 2);
    assert_eq!(entry.paths().front().unwrap(), "/z/");
    assert_eq!(entry.paths().back().unwrap(), "/x/y/z/");
}

#[test]
fn remove() {
    let shp = origin("http://foobar2.com");
    let mut cache = new_cache(false);
    let (basic, digest, server) = (Scheme::Basic, Scheme::Digest, Target::Server);
    cache.add(
        &shp,
        server,
        K_REALM1,
        basic,
        &nak(),
        b"basic realm=Realm1",
        &creds("alice", "123"),
        "/",
    );
    cache.add(
        &shp,
        server,
        K_REALM2,
        basic,
        &nak(),
        b"basic realm=Realm2",
        &creds("bob", "princess"),
        "/",
    );
    cache.add(
        &shp,
        server,
        K_REALM3,
        basic,
        &nak(),
        b"basic realm=Realm3",
        &creds("admin", "password"),
        "/",
    );
    cache.add(
        &shp,
        server,
        K_REALM3,
        digest,
        &nak(),
        b"digest realm=Realm3",
        &creds("root", "wilecoyote"),
        "/",
    );

    // An unknown realm, another port, and wrong credentials or scheme remove nothing.
    assert!(!cache.remove(
        &shp,
        server,
        K_REALM5,
        basic,
        &nak(),
        &creds("alice", "123")
    ));
    assert!(!cache.remove(
        &origin("http://foobar2.com:100"),
        server,
        K_REALM1,
        basic,
        &nak(),
        &creds("alice", "123")
    ));
    assert!(!cache.remove(
        &shp,
        server,
        K_REALM1,
        basic,
        &nak(),
        &creds("alice2", "123")
    ));
    assert!(!cache.remove(
        &shp,
        server,
        K_REALM1,
        basic,
        &nak(),
        &creds("alice", "1234")
    ));
    assert!(!cache.remove(
        &shp,
        server,
        K_REALM1,
        digest,
        &nak(),
        &creds("alice", "123")
    ));

    // The right ones remove it once.
    assert!(cache.remove(
        &shp,
        server,
        K_REALM1,
        basic,
        &nak(),
        &creds("alice", "123")
    ));
    assert!(!cache.remove(
        &shp,
        server,
        K_REALM1,
        basic,
        &nak(),
        &creds("alice", "123")
    ));

    // Removing Realm3's Digest entry keeps its Basic one, and the reverse.
    assert!(cache.remove(
        &shp,
        server,
        K_REALM3,
        digest,
        &nak(),
        &creds("root", "wilecoyote")
    ));
    cache.add(
        &shp,
        server,
        K_REALM3,
        digest,
        &nak(),
        b"digest realm=Realm3",
        &creds("root", "wilecoyote"),
        "/",
    );
    assert!(cache.remove(
        &shp,
        server,
        K_REALM3,
        basic,
        &nak(),
        &creds("admin", "password")
    ));
    assert!(
        cache
            .lookup(&shp, server, K_REALM3, digest, &nak())
            .is_some()
    );
}

#[test]
fn clear_all_entries_nothing_to_clear() {
    let mut cache = new_cache(false);
    assert!(!cache.clear_all_entries());
}

#[test]
fn clear_all_entries() {
    let shp = origin("http://foobar.com");
    let clock = TestTickClock::default();
    let mut cache = HttpAuthCache::new(false, Box::new(clock.clone()));
    let (basic, server) = (Scheme::Basic, Target::Server);
    cache.add(
        &shp,
        server,
        K_REALM1,
        basic,
        &nak(),
        b"basic realm=Realm1",
        &creds("alice", "123"),
        "/",
    );
    cache.add(
        &shp,
        server,
        K_REALM2,
        basic,
        &nak(),
        b"basic realm=Realm2",
        &creds("root", "wilecoyote"),
        "/",
    );
    clock.advance(10);
    cache.add(
        &shp,
        server,
        K_REALM3,
        basic,
        &nak(),
        b"basic realm=Realm3",
        &creds("alice2", "1234"),
        "/",
    );
    cache.add(
        &shp,
        server,
        K_REALM4,
        basic,
        &nak(),
        b"basic realm=Realm4",
        &creds("username", "password"),
        "/",
    );
    // Adds a path to Realm2's entry.
    cache.add(
        &shp,
        server,
        K_REALM2,
        basic,
        &nak(),
        b"basic realm=Realm2",
        &creds("admin", "password"),
        "/baz/",
    );
    clock.advance(55);
    assert!(cache.clear_all_entries());

    for realm in [K_REALM1, K_REALM2, K_REALM3, K_REALM4] {
        assert!(cache.lookup(&shp, server, realm, basic, &nak()).is_none());
    }
    assert!(
        cache
            .lookup_by_path(&shp, server, &nak(), "/baz/")
            .is_none()
    );

    // Nothing is left to clear.
    assert!(!cache.clear_all_entries());
}

/// A stale challenge restarts the nonce count.
#[test]
fn update_stale_challenge() {
    let mut cache = new_cache(false);
    let shp = origin("http://foobar2.com");
    let digest = Scheme::Digest;
    let entry_pre = cache.add(
        &shp,
        Target::Server,
        K_REALM1,
        digest,
        &nak(),
        b"Digest realm=Realm1,nonce=\"s3MzvFhaBAA=4c520af5acd9d8d7ae26947529d18c8eae1e98f4\"",
        &creds("realm-digest-user", "realm-digest-password"),
        "/baz/index.html",
    );
    assert_eq!(entry_pre.increment_nonce_count(), 2);
    assert_eq!(entry_pre.increment_nonce_count(), 3);
    assert_eq!(entry_pre.increment_nonce_count(), 4);

    assert!(cache.update_stale_challenge(
        &shp,
        Target::Server,
        K_REALM1,
        digest,
        &nak(),
        b"Digest realm=Realm1,nonce=\"claGgoRXBAA=7583377687842fdb7b56ba0555d175baa0b800e3\",stale=\"true\"",
    ));
    let entry_post = cache
        .lookup(&shp, Target::Server, K_REALM1, digest, &nak())
        .unwrap();
    assert_eq!(entry_post.increment_nonce_count(), 2);

    // A realm with no entry.
    assert!(!cache.update_stale_challenge(
        &shp,
        Target::Server,
        K_REALM2,
        digest,
        &nak(),
        b"Digest realm=Realm2,nonce=\"claGgoRXBAA=7583377687842fdb7b56ba0555d175baa0b800e3\",stale=\"true\"",
    ));
}

/// The proxy entries are copied with their paths and nonce counts; the server entries are not.
#[test]
fn copy_proxy_entries_from() {
    let shp = origin("http://example.com");
    let path = "/some/path";
    let another_path = "/another/path";
    let (basic, digest, proxy) = (Scheme::Basic, Scheme::Digest, Target::Proxy);

    let mut first_cache = new_cache(false);
    first_cache.add(
        &shp,
        proxy,
        K_REALM1,
        basic,
        &nak(),
        b"basic realm=Realm1",
        &creds("alice", "123"),
        path,
    );
    first_cache.add(
        &shp,
        proxy,
        K_REALM2,
        basic,
        &nak(),
        b"basic realm=Realm2",
        &creds("alice2", "1234"),
        path,
    );
    first_cache.add(
        &shp,
        proxy,
        K_REALM3,
        digest,
        &nak(),
        b"digest realm=Realm3",
        &creds("root", "wilecoyote"),
        path,
    );
    let entry = first_cache.add(
        &shp,
        proxy,
        K_REALM3,
        digest,
        &nak(),
        b"digest realm=Realm3",
        &creds("root", "wilecoyote"),
        another_path,
    );
    assert_eq!(entry.increment_nonce_count(), 2);
    // A server entry, which is not copied.
    first_cache.add(
        &shp,
        Target::Server,
        K_REALM1,
        basic,
        &nak(),
        b"basic realm=Realm1",
        &creds("alice", "123"),
        path,
    );

    let mut second_cache = new_cache(false);
    // An entry the copy overwrites.
    second_cache.add(
        &shp,
        proxy,
        K_REALM3,
        digest,
        &nak(),
        b"digest realm=Realm3",
        &creds("alice2", "1234"),
        path,
    );
    // An entry the copy keeps.
    second_cache.add(
        &shp,
        proxy,
        K_REALM4,
        basic,
        &nak(),
        b"basic realm=Realm4",
        &creds("admin", "root"),
        path,
    );

    second_cache.copy_proxy_entries_from(&first_cache);

    let entry = second_cache
        .lookup(&shp, proxy, K_REALM1, basic, &nak())
        .unwrap();
    assert_eq!(entry.credentials(), &creds("alice", "123"));
    let entry = second_cache
        .lookup(&shp, proxy, K_REALM2, basic, &nak())
        .unwrap();
    assert_eq!(entry.credentials(), &creds("alice2", "1234"));
    let entry = second_cache
        .lookup(&shp, proxy, K_REALM3, digest, &nak())
        .unwrap();
    assert_eq!(entry.credentials(), &creds("root", "wilecoyote"));
    assert_eq!(entry.increment_nonce_count(), 3);
    let entry = second_cache
        .lookup_by_path(&shp, proxy, &nak(), another_path)
        .unwrap();
    assert_eq!(entry.credentials(), &creds("root", "wilecoyote"));
    let entry = second_cache
        .lookup(&shp, proxy, K_REALM4, basic, &nak())
        .unwrap();
    assert_eq!(entry.credentials(), &creds("admin", "root"));

    assert!(
        first_cache
            .lookup(&shp, Target::Server, K_REALM1, basic, &nak())
            .is_some()
    );
    assert!(
        second_cache
            .lookup(&shp, Target::Server, K_REALM1, basic, &nak())
            .is_none()
    );
}

/// HttpAuthCacheEvictionTest.
struct EvictionTest {
    scheme_host_port: SchemeHostPort,
    cache: HttpAuthCache,
}

impl EvictionTest {
    fn new(clock: TestTickClock) -> Self {
        Self {
            scheme_host_port: origin("http://www.google.com"),
            cache: HttpAuthCache::new(false, Box::new(clock)),
        }
    }

    fn realm(realm_i: usize) -> String {
        format!("Realm {realm_i}")
    }

    fn path(realm_i: usize, path_i: usize) -> String {
        format!("/{realm_i}/{path_i}/x/y")
    }

    fn add_realm(&mut self, realm_i: usize) {
        self.add_path_to_realm(realm_i, 0);
    }

    fn add_path_to_realm(&mut self, realm_i: usize, path_i: usize) {
        self.cache.add(
            &self.scheme_host_port,
            Target::Server,
            &Self::realm(realm_i),
            Scheme::Basic,
            &nak(),
            b"",
            &creds("username", "password"),
            &Self::path(realm_i, path_i),
        );
    }

    fn check_realm_existence(&mut self, realm_i: usize, exists: bool) {
        let entry = self.cache.lookup(
            &self.scheme_host_port,
            Target::Server,
            &Self::realm(realm_i),
            Scheme::Basic,
            &nak(),
        );
        assert_eq!(entry.is_some(), exists, "realm {realm_i}");
        if let Some(entry) = entry {
            assert_eq!(entry.realm(), Self::realm(realm_i));
        }
    }

    fn check_path_existence(&mut self, realm_i: usize, path_i: usize, exists: bool) {
        let entry = self.cache.lookup_by_path(
            &self.scheme_host_port,
            Target::Server,
            &nak(),
            &Self::path(realm_i, path_i),
        );
        assert_eq!(entry.is_some(), exists, "realm {realm_i} path {path_i}");
        if let Some(entry) = entry {
            assert_eq!(entry.realm(), Self::realm(realm_i));
        }
    }
}

/// Past kMaxNumRealmEntries, the least recently used realms are evicted.
#[test]
fn realm_entry_eviction() {
    let clock = TestTickClock::default();
    let mut t = EvictionTest::new(clock.clone());
    for i in 0..K_MAX_NUM_REALM_ENTRIES {
        t.add_realm(i);
        clock.advance(1);
    }
    for i in 0..K_MAX_NUM_REALM_ENTRIES {
        t.check_realm_existence(i, true);
        clock.advance(1);
    }
    for i in 0..3 {
        t.add_realm(i + K_MAX_NUM_REALM_ENTRIES);
        clock.advance(1);
    }
    for i in 0..3 {
        t.check_realm_existence(i, false);
        clock.advance(1);
    }
    for i in 0..K_MAX_NUM_REALM_ENTRIES {
        t.check_realm_existence(i + 3, true);
        clock.advance(1);
    }
}

/// Past kMaxNumPathsPerRealmEntry, the least recently used paths are evicted and the realm stays.
#[test]
fn realm_path_eviction() {
    let mut t = EvictionTest::new(TestTickClock::default());
    for i in 0..K_MAX_NUM_PATHS_PER_REALM_ENTRY {
        t.add_path_to_realm(0, i);
    }
    for i in 1..K_MAX_NUM_REALM_ENTRIES {
        t.add_realm(i);
    }
    for i in 0..3 {
        t.add_path_to_realm(0, i + K_MAX_NUM_PATHS_PER_REALM_ENTRY);
    }
    for i in 0..3 {
        t.check_path_existence(0, i, false);
    }
    for i in 0..K_MAX_NUM_PATHS_PER_REALM_ENTRY {
        t.check_path_existence(0, i + 3, true);
    }
    for i in 0..K_MAX_NUM_REALM_ENTRIES {
        t.check_realm_existence(i, true);
    }
}
