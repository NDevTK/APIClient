//! Rows measured from Chrome for Testing 155.0.8059.84 on Linux, one per request its load of
//! testing/fetch_metadata_site.mjs sent (testing/wire_capture.mjs --site, lane host4, 2026-11-28): the
//! request's facts as the page made it, and the Sec-Fetch-* and Origin values Chrome put on the wire. Hosts
//! are .test names, whose registrable domain is the name under "test" by the Public Suffix List's default rule.

use super::*;

const PORT: u16 = 48471;

fn at(host: &str) -> Origin {
    Origin::Tuple {
        scheme: "https".into(),
        host: host.into(),
        port: Some(PORT),
    }
}

fn site(host: &str) -> Option<String> {
    let labels: Vec<&str> = host.split('.').collect();
    (labels.len() >= 2).then(|| labels[labels.len() - 2..].join("."))
}

/// (what, initiator, URL list hosts, mode, destination, user activation, user-initiated,
///  Sec-Fetch-Site, Sec-Fetch-User, Origin as Chrome sent it or "" where it sent none)
type Row = (
    &'static str,
    &'static str,
    &'static [&'static str],
    Mode,
    Destination,
    bool,
    bool,
    &'static str,
    Option<&'static str>,
    &'static str,
);

const W: &str = "https://wire.test:48471";
const ROWS: &[Row] = &[
    (
        "typed navigation",
        "wire.test",
        &["wire.test"],
        Mode::Navigate,
        Destination::Document,
        true,
        true,
        "none",
        Some("?1"),
        "",
    ),
    (
        "stylesheet",
        "wire.test",
        &["wire.test"],
        Mode::NoCors,
        Destination::Style,
        false,
        false,
        "same-origin",
        None,
        "",
    ),
    (
        "script",
        "wire.test",
        &["wire.test"],
        Mode::NoCors,
        Destination::Script,
        false,
        false,
        "same-origin",
        None,
        "",
    ),
    (
        "image",
        "wire.test",
        &["wire.test"],
        Mode::NoCors,
        Destination::Image,
        false,
        false,
        "same-origin",
        None,
        "",
    ),
    (
        "fetch",
        "wire.test",
        &["wire.test"],
        Mode::Cors,
        Destination::None,
        false,
        false,
        "same-origin",
        None,
        "",
    ),
    (
        "fetch POST",
        "wire.test",
        &["wire.test"],
        Mode::Cors,
        Destination::None,
        false,
        false,
        "same-origin",
        None,
        W,
    ),
    (
        "beacon",
        "wire.test",
        &["wire.test"],
        Mode::NoCors,
        Destination::None,
        false,
        false,
        "same-origin",
        None,
        W,
    ),
    (
        "fetch same-origin mode",
        "wire.test",
        &["wire.test"],
        Mode::SameOrigin,
        Destination::None,
        false,
        false,
        "same-origin",
        None,
        "",
    ),
    (
        "worker",
        "wire.test",
        &["wire.test"],
        Mode::SameOrigin,
        Destination::Worker,
        false,
        false,
        "same-origin",
        None,
        "",
    ),
    (
        "script navigation",
        "wire.test",
        &["wire.test"],
        Mode::Navigate,
        Destination::Document,
        false,
        false,
        "same-origin",
        None,
        "",
    ),
    (
        "font preload",
        "wire.test",
        &["other.test"],
        Mode::Cors,
        Destination::Font,
        false,
        false,
        "cross-site",
        None,
        W,
    ),
    (
        "preflight",
        "wire.test",
        &["other.test"],
        Mode::Cors,
        Destination::None,
        false,
        false,
        "cross-site",
        None,
        W,
    ),
    (
        "fetch cross-site",
        "wire.test",
        &["other.test"],
        Mode::Cors,
        Destination::None,
        false,
        false,
        "cross-site",
        None,
        W,
    ),
    (
        "fetch no-cors cross-site",
        "wire.test",
        &["other.test"],
        Mode::NoCors,
        Destination::None,
        false,
        false,
        "cross-site",
        None,
        "",
    ),
    (
        "script cross-site",
        "wire.test",
        &["other.test"],
        Mode::NoCors,
        Destination::Script,
        false,
        false,
        "cross-site",
        None,
        "",
    ),
    (
        "image cross-site",
        "wire.test",
        &["other.test"],
        Mode::NoCors,
        Destination::Image,
        false,
        false,
        "cross-site",
        None,
        "",
    ),
    (
        "script same-site cors",
        "wire.test",
        &["sub.wire.test"],
        Mode::Cors,
        Destination::Script,
        false,
        false,
        "same-site",
        None,
        W,
    ),
    (
        "fetch same-site",
        "wire.test",
        &["sub.wire.test"],
        Mode::Cors,
        Destination::None,
        false,
        false,
        "same-site",
        None,
        W,
    ),
    (
        "iframe cross-site",
        "wire.test",
        &["other.test"],
        Mode::Navigate,
        Destination::IFrame,
        false,
        false,
        "cross-site",
        None,
        "",
    ),
    (
        "image in cross-site frame",
        "other.test",
        &["other.test"],
        Mode::NoCors,
        Destination::Image,
        false,
        false,
        "same-origin",
        None,
        "",
    ),
    (
        "iframe same-site",
        "wire.test",
        &["sub.wire.test"],
        Mode::Navigate,
        Destination::IFrame,
        false,
        false,
        "same-site",
        None,
        "",
    ),
    (
        "image in same-site frame",
        "sub.wire.test",
        &["sub.wire.test"],
        Mode::NoCors,
        Destination::Image,
        false,
        false,
        "same-origin",
        None,
        "",
    ),
    // Redirect chains, each hop as Chrome sent it.
    (
        "POST, hop 1 of wire > sub.wire > wire",
        "wire.test",
        &["wire.test"],
        Mode::Cors,
        Destination::None,
        false,
        false,
        "same-origin",
        None,
        W,
    ),
    (
        "POST, hop 2 of wire > sub.wire > wire",
        "wire.test",
        &["wire.test", "sub.wire.test"],
        Mode::Cors,
        Destination::None,
        false,
        false,
        "same-site",
        None,
        W,
    ),
    (
        "POST, hop 3 of wire > sub.wire > wire",
        "wire.test",
        &["wire.test", "sub.wire.test", "wire.test"],
        Mode::Cors,
        Destination::None,
        false,
        false,
        "same-site",
        None,
        "null",
    ),
    (
        "POST, hop 1 of wire > other > wire",
        "wire.test",
        &["wire.test"],
        Mode::Cors,
        Destination::None,
        false,
        false,
        "same-origin",
        None,
        W,
    ),
    (
        "POST, hop 2 of wire > other > wire",
        "wire.test",
        &["wire.test", "other.test"],
        Mode::Cors,
        Destination::None,
        false,
        false,
        "cross-site",
        None,
        W,
    ),
    (
        "POST, hop 3 of wire > other > wire",
        "wire.test",
        &["wire.test", "other.test", "wire.test"],
        Mode::Cors,
        Destination::None,
        false,
        false,
        "cross-site",
        None,
        "null",
    ),
    (
        "cors, hop 1 of wire > other > wire",
        "wire.test",
        &["wire.test"],
        Mode::Cors,
        Destination::None,
        false,
        false,
        "same-origin",
        None,
        "",
    ),
    (
        "cors, hop 2 of wire > other > wire",
        "wire.test",
        &["wire.test", "other.test"],
        Mode::Cors,
        Destination::None,
        false,
        false,
        "cross-site",
        None,
        W,
    ),
    (
        "cors, hop 3 of wire > other > wire",
        "wire.test",
        &["wire.test", "other.test", "wire.test"],
        Mode::Cors,
        Destination::None,
        false,
        false,
        "cross-site",
        None,
        "null",
    ),
    (
        "no-cors, hop 1 of wire > other > wire",
        "wire.test",
        &["wire.test"],
        Mode::NoCors,
        Destination::None,
        false,
        false,
        "same-origin",
        None,
        "",
    ),
    (
        "no-cors, hop 2 of wire > other > wire",
        "wire.test",
        &["wire.test", "other.test"],
        Mode::NoCors,
        Destination::None,
        false,
        false,
        "cross-site",
        None,
        "",
    ),
    (
        "no-cors, hop 3 of wire > other > wire",
        "wire.test",
        &["wire.test", "other.test", "wire.test"],
        Mode::NoCors,
        Destination::None,
        false,
        false,
        "cross-site",
        None,
        "",
    ),
];

#[test]
fn chrome_155_rows() {
    let mut differ = Vec::new();
    for &(
        what,
        initiator,
        hosts,
        mode,
        dest,
        activation,
        typed,
        want_site,
        want_user,
        want_origin,
    ) in ROWS
    {
        let urls: Vec<Origin> = hosts.iter().map(|h| at(h)).collect();
        let origin = at(initiator);
        let r = Request {
            url_list: &urls,
            origin: &origin,
            mode,
            destination: dest,
            user_activation: activation,
            user_initiated: typed,
        };
        let fields = metadata_fields(&r, &site).expect("every row is https");
        let get = |n: &str| {
            fields
                .iter()
                .find(|(k, _)| *k == n)
                .map(|(_, v)| v.as_str())
        };
        let want_dest = match dest {
            Destination::None => "empty",
            dest => dest.name(),
        };
        let got = (
            get("Sec-Fetch-Site"),
            get("Sec-Fetch-Mode"),
            get("Sec-Fetch-Dest"),
            get("Sec-Fetch-User"),
        );
        if got
            != (
                Some(want_site),
                Some(mode.token()),
                Some(want_dest),
                want_user,
            )
        {
            differ.push(format!("{what}: computed {got:?}"));
        }
        if !want_origin.is_empty() && serialize_request_origin(&r, &site) != want_origin {
            differ.push(format!(
                "{what}: Origin {} where Chrome sent {want_origin}",
                serialize_request_origin(&r, &site)
            ));
        }
    }
    assert!(
        differ.is_empty(),
        "{} of {} rows differ from Chrome 155:\n{}",
        differ.len(),
        ROWS.len(),
        differ.join("\n")
    );
}

/// The controls: a row whose answer is wrong by construction must differ, and plain http carries no fields.
#[test]
fn controls() {
    let urls = [at("other.test")];
    let r = Request {
        url_list: &urls,
        origin: &at("wire.test"),
        mode: Mode::Cors,
        destination: Destination::None,
        user_activation: false,
        user_initiated: false,
    };
    let f = metadata_fields(&r, &site).unwrap();
    assert!(
        !f.contains(&("Sec-Fetch-Site", "same-origin".to_string())),
        "an invented same-origin answer agreed"
    );
    let http = [Origin::Tuple {
        scheme: "http".into(),
        host: "wire.test".into(),
        port: None,
    }];
    let r = Request {
        url_list: &http,
        origin: &at("wire.test"),
        mode: Mode::Cors,
        destination: Destination::None,
        user_activation: false,
        user_initiated: false,
    };
    assert!(metadata_fields(&r, &site).is_none());
}
