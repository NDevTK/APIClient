//! The transaction's arms over one store, each row a hop's plan and the response `complete` answers.

use super::*;

const S: i64 = 1_000_000;
const T: i64 = 1_795_900_000 * S;

fn f(list: &[(&str, &str)]) -> Vec<Field> {
    list.iter()
        .map(|(n, v)| (n.as_bytes().to_vec(), v.as_bytes().to_vec()))
        .collect()
}

fn key(path: &str) -> Key {
    Key::new(
        "https://a.test",
        "https://a.test",
        false,
        false,
        &format!("https://a.test{path}"),
    )
}

fn reply(status: u16, h: &[(&str, &str)], body: &str) -> Response {
    Response {
        status,
        status_text: Vec::new(),
        http_1_1_or_later: true,
        headers: f(h),
        body: body.as_bytes().to_vec(),
    }
}

/// One hop at `now`: the plan, then, for a send, the reply `net` answers. Returns the response and whether a
/// send happened, with the validators it carried.
fn hop(
    c: &mut HttpCache,
    k: &str,
    method: &str,
    req: &[Field],
    now: i64,
    net: Response,
) -> (Response, Option<Vec<Field>>) {
    match c.plan(Some(key(k)), method, req, now) {
        Plan::Stored(r) => (r, None),
        Plan::Send(tx) => {
            let v = tx.validators.clone();
            (c.complete(tx, method, req, now, now, net), Some(v))
        }
        Plan::Busy(k) => panic!("a hop with no other send out found {k:?} held"),
        Plan::Miss => panic!("a hop that may leave does"),
    }
}

/// A site that has everything kept has as much kept as there is room for, and of that what was asked for last.
#[test]
fn the_store_has_an_end() {
    let mut c = HttpCache::new(16 << 30);
    let body = "x".repeat(1 << 20);
    let mut hears = |path: &str| {
        let fresh = reply(200, &[("Cache-Control", "max-age=1000")], &body);
        hop(&mut c, path, "GET", &[], T, fresh).1.is_some()
    };
    for at in 0..60 {
        assert!(hears(&format!("/{at}")));
        assert!(!hears("/0") || at == 0, "the first is asked for each time");
    }
    assert!(!hears("/59") && hears("/1"));
}

/// "force-cache" and "only-if-cached" use a stale response, but not one that another request's fields chose.
#[test]
fn a_stale_response_is_used_where_it_is_asked_for() {
    let mut c = HttpCache::new(16 << 30);
    let stale = [("Cache-Control", "max-age=0"), ("Vary", "X")];
    let mut plan = |stale, req: &[Field]| c.plan_as(stale, Some(key("/a")), "GET", req, T);
    assert!(matches!(plan(Stale::Only, &[]), Plan::Miss));
    let Plan::Send(tx) = plan(Stale::Used, &[]) else {
        panic!("an empty store sends")
    };
    c.complete(tx, "GET", &[], T, T, reply(200, &stale, "a"));
    let mut plan = |stale, req: &[Field]| c.plan_as(stale, Some(key("/a")), "GET", req, T);
    for of in [Stale::Used, Stale::Only] {
        assert!(matches!(plan(of, &[]), Plan::Stored(r) if r.body == b"a"));
    }
    let other = f(&[("X", "1")]);
    assert!(matches!(plan(Stale::Only, &other), Plan::Miss));
    assert!(matches!(plan(Stale::Validated, &[]), Plan::Send(_)));
}

#[test]
fn one_writer_per_key() {
    let mut c = HttpCache::new(16 << 30);
    let fresh = [("Cache-Control", "max-age=600")];
    let Plan::Send(first) = c.plan(Some(key("/a")), "GET", &[], T) else {
        panic!("an empty store sends")
    };
    // A second hop of the key waits for the writer, and reads what it stored.
    assert!(matches!(
        c.plan(Some(key("/a")), "GET", &[], T),
        Plan::Busy(_)
    ));
    // Another key is not held.
    assert!(matches!(
        c.plan(Some(key("/b")), "GET", &[], T),
        Plan::Send(_)
    ));
    c.complete(first, "GET", &[], T, T, reply(200, &fresh, "a"));
    assert!(matches!(c.plan(Some(key("/a")), "GET", &[], T), Plan::Stored(r) if r.body == b"a"));
    // An abandoned writer releases its key and stores nothing.
    let Plan::Send(lost) = c.plan(Some(key("/c")), "GET", &[], T) else {
        panic!("an empty store sends")
    };
    c.abandon(lost);
    assert!(matches!(
        c.plan(Some(key("/c")), "GET", &[], T),
        Plan::Send(_)
    ));
}

#[test]
fn invalidation_dooms_the_writer() {
    let mut c = HttpCache::new(16 << 30);
    let fresh = [("Cache-Control", "max-age=600")];
    let Plan::Send(get) = c.plan(Some(key("/d")), "GET", &[], T) else {
        panic!("an empty store sends")
    };
    // A POST to the key is not queued behind the writer, and its success dooms what the writer stores.
    let Plan::Send(post) = c.plan(Some(key("/d")), "POST", &[], T) else {
        panic!("a POST is sent")
    };
    c.complete(post, "POST", &[], T, T, reply(200, &[], "posted"));
    let r = c.complete(get, "GET", &[], T, T, reply(200, &fresh, "d"));
    assert_eq!(r.body, b"d");
    assert!(matches!(
        c.plan(Some(key("/d")), "GET", &[], T),
        Plan::Send(_)
    ));
}

#[test]
fn key_format() {
    let k = Key::new(
        "https://a.test",
        "https://b.test",
        true,
        false,
        "https://c.test/x?y",
    );
    assert_eq!(
        k.as_str(),
        "1/0/_dk_s_https://a.test https://b.test https://c.test/x?y"
    );
}

#[test]
fn no_store_is_sent_every_time() {
    let mut c = HttpCache::new(16 << 30);
    let ns = [("Cache-Control", "no-store, max-age=600")];
    let (a, sa) = hop(&mut c, "/n", "GET", &[], T, reply(200, &ns, "1"));
    let (b, sb) = hop(&mut c, "/n", "GET", &[], T + S, reply(200, &ns, "2"));
    assert!(sa.is_some() && sb.is_some());
    assert_eq!((a.body, b.body), (b"1".to_vec(), b"2".to_vec()));
}

#[test]
fn fresh_is_answered_and_stale_is_validated() {
    let mut c = HttpCache::new(16 << 30);
    let h = [
        ("Cache-Control", "max-age=60"),
        ("ETag", "\"v1\""),
        ("Set-Cookie", "a=b"),
    ];
    let (first, sent) = hop(&mut c, "/f", "GET", &[], T, reply(200, &h, "body"));
    assert!(
        sent.is_some() && first.headers.len() == 3,
        "the network's reply reaches the page whole"
    );
    let (again, sent) = hop(&mut c, "/f", "GET", &[], T + 30 * S, reply(500, &[], ""));
    assert!(sent.is_none());
    assert_eq!(again.body, b"body");
    assert!(
        !again.headers.iter().any(|(n, _)| n == b"Set-Cookie"),
        "a stored response keeps no cookie field"
    );
    let (head, sent) = hop(&mut c, "/f", "HEAD", &[], T + 31 * S, reply(500, &[], ""));
    assert!(sent.is_none() && head.body.is_empty() && head.status == 200);
    // Stale: sent with the entity tag, and a 304 freshens the stored response.
    let (v, sent) = hop(
        &mut c,
        "/f",
        "GET",
        &[],
        T + 61 * S,
        reply(304, &[("Cache-Control", "max-age=120")], ""),
    );
    assert_eq!(
        sent.expect("a stale response is validated"),
        f(&[("If-None-Match", "\"v1\"")])
    );
    assert_eq!((v.status, v.body.as_slice()), (200, b"body".as_slice()));
    assert_eq!(
        first_value(&v.headers, "cache-control"),
        Some(b"max-age=120".to_vec())
    );
    let (_, sent) = hop(&mut c, "/f", "GET", &[], T + 150 * S, reply(500, &[], ""));
    assert!(
        sent.is_none(),
        "the freshened lifetime counts from the 304's arrival"
    );
}

fn first_value(h: &[Field], n: &str) -> Option<Vec<u8>> {
    h.iter()
        .find(|(k, _)| k.eq_ignore_ascii_case(n.as_bytes()))
        .map(|(_, v)| v.clone())
}

#[test]
fn request_fields_steer_the_cache() {
    let mut c = HttpCache::new(16 << 30);
    let h = [
        ("Cache-Control", "max-age=600"),
        ("Last-Modified", "Sun, 06 Nov 1994 08:49:37 GMT"),
    ];
    hop(&mut c, "/r", "GET", &[], T, reply(200, &h, "1"));
    let (r, sent) = hop(
        &mut c,
        "/r",
        "GET",
        &f(&[("Cache-Control", "no-cache")]),
        T,
        reply(200, &h, "2"),
    );
    assert!(
        sent == Some(vec![]) && r.body == b"2",
        "no-cache bypasses the read and writes the reply"
    );
    let (r, sent) = hop(&mut c, "/r", "GET", &[], T, reply(200, &h, "3"));
    assert!(sent.is_none() && r.body == b"2");
    let (_, sent) = hop(
        &mut c,
        "/r",
        "GET",
        &f(&[("Cache-Control", "max-age=0")]),
        T,
        reply(304, &[], ""),
    );
    assert_eq!(
        sent,
        Some(f(&[("If-Modified-Since", "Sun, 06 Nov 1994 08:49:37 GMT")]))
    );
    let (r, sent) = hop(
        &mut c,
        "/r",
        "GET",
        &f(&[("If-Match", "\"x\"")]),
        T,
        reply(412, &[], ""),
    );
    assert!(sent == Some(vec![]) && r.status == 412);
    let (r, _) = hop(&mut c, "/r", "GET", &[], T, reply(500, &[], ""));
    assert_eq!(
        r.body, b"2",
        "a pass-through send leaves the store as it was"
    );
}

#[test]
fn vary_and_invalidation() {
    let mut c = HttpCache::new(16 << 30);
    let h = [
        ("Cache-Control", "max-age=600"),
        ("Vary", "X-A"),
        ("ETag", "\"e\""),
    ];
    hop(
        &mut c,
        "/v",
        "GET",
        &f(&[("X-A", "1")]),
        T,
        reply(200, &h, "1"),
    );
    let (_, sent) = hop(
        &mut c,
        "/v",
        "GET",
        &f(&[("x-a", "1")]),
        T,
        reply(500, &[], ""),
    );
    assert!(sent.is_none());
    let (r, sent) = hop(
        &mut c,
        "/v",
        "GET",
        &f(&[("X-A", "2")]),
        T,
        reply(200, &h, "2"),
    );
    assert_eq!(
        sent,
        Some(f(&[("If-None-Match", "\"e\"")])),
        "a Vary mismatch validates with the entity tag only"
    );
    assert_eq!(r.body, b"2");
    let (_, sent) = hop(
        &mut c,
        "/v",
        "POST",
        &f(&[("X-A", "2")]),
        T,
        reply(204, &[], ""),
    );
    assert!(sent.is_some());
    let (r, sent) = hop(
        &mut c,
        "/v",
        "GET",
        &f(&[("X-A", "2")]),
        T,
        reply(200, &h, "3"),
    );
    assert!(
        sent == Some(vec![]) && r.body == b"3",
        "a POST's success invalidated the stored response"
    );
}

/// A page that has validators of its own is given the 304, which freshens the stored response where they are its.
#[test]
fn the_pages_own_validators() {
    let mut c = HttpCache::new(16 << 30);
    let get =
        |c: &mut HttpCache, request: &[Field], answer| hop(c, "/o", "GET", request, T, answer);
    let first = [("ETag", "\"1\""), ("X-N", "1")];
    get(&mut c, &[], reply(200, &first, "body"));
    let own = f(&[("If-None-Match", "\"1\"")]);
    let (r, sent) = get(&mut c, &own, reply(304, &[("X-N", "2")], ""));
    assert_eq!(
        (r.status, sent),
        (304, Some(vec![])),
        "nothing is added to it"
    );
    let other = f(&[("If-None-Match", "\"2\"")]);
    let (r, _) = get(&mut c, &other, reply(304, &[("X-N", "3")], ""));
    assert_eq!(r.status, 304);
    let (r, sent) = get(&mut c, &[], reply(304, &[], ""));
    assert_eq!(
        (r.status, &r.body[..], sent),
        (200, &b"body"[..], Some(own))
    );
    assert_eq!(first_value(&r.headers, "x-n"), Some(b"2".to_vec()));
}

#[test]
fn what_a_site_had_is_forgotten() {
    let key = |top, frame, url| Key::new(top, frame, frame != top, top != frame, url);
    let all = [
        key("https://a.test", "https://a.test", "https://cdn.test/x y"),
        key("https://b.test", "https://a.test", "https://cdn.test/x"),
        key("https://b.test", "https://b.test", "https://a.test/x"),
        key(
            "https://b.test",
            "https://b.test",
            "https://cdn.test/a.test",
        ),
    ];
    let is_its = |of: &str| of.strip_prefix("https://a.test").is_some();
    let its = all.iter().map(|key| key.parts().into_iter().any(is_its));
    assert_eq!(its.collect::<Vec<_>>(), [true, true, true, false]);
}
