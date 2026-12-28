//! Rows measured from Chrome for Testing 155.0.8059.84 on Linux over testing/cookie_jar_site.mjs
//! (testing/wire_capture.mjs --site, lane host5, 2026-11-28): each row's Set-Cookie fields and document.cookie
//! writes, and the Cookie fields and document.cookie values Chrome then produced. One jar answers every row, as
//! Chrome's one profile did; each row has its own registrable domain, www.rN.test.

use super::*;

/// The clock the rows run at (2026-11-28); every Expires a row writes is decades before or after it.
const NOW: i64 = 1_795_900_000;

struct Row {
    what: &'static str,
    set: &'static [&'static str],
    dc: &'static [&'static str],
    xset: &'static [&'static str],
    read: Option<&'static str>,
    dc_view: &'static str,
    xread: Option<&'static str>,
    ximg: Option<&'static str>,
    xnav: Option<&'static str>,
    dc2: &'static str,
}

/// A row string with each `{c<count>}` run written out.
fn expand(s: &str) -> Vec<u8> {
    let mut out = Vec::new();
    let mut rest = s;
    while let Some(i) = rest.find('{') {
        out.extend_from_slice(&rest.as_bytes()[..i]);
        let end = rest[i..].find('}').expect("a run is closed") + i;
        let mut run = rest[i + 1..end].chars();
        let c = run.next().expect("a run names its character");
        let n: usize = run.as_str().parse().expect("a run names its length");
        out.extend(std::iter::repeat_n(c as u8, n));
        rest = &rest[end + 1..];
    }
    out.extend_from_slice(rest.as_bytes());
    out
}

const ROWS: &[Row] = &[
    Row {
        what: "basic",
        set: &["a=1"],
        dc: &["b=2"],
        xset: &[],
        read: Some("a=1; b=2"),
        dc_view: "a=1; b=2",
        xread: None,
        ximg: None,
        xnav: Some("a=1; b=2"),
        dc2: "a=1; b=2",
    },
    Row {
        what: "paths",
        set: &[
            "p=1; Path=/set",
            "q=1; Path=/",
            "r=1; Path=/rea",
            "s=1; Path=/read/",
        ],
        dc: &[],
        xset: &[],
        read: Some("q=1"),
        dc_view: "p=1; q=1",
        xread: None,
        ximg: None,
        xnav: Some("q=1"),
        dc2: "q=1",
    },
    Row {
        what: "domain attribute",
        set: &[
            "d=1; Domain=r3.test",
            "e=1; Domain=.r3.test",
            "f=1; Domain=other.test",
            "g=1; Domain=test",
            "du=1; Domain=WWW.R3.TEST",
        ],
        dc: &[],
        xset: &[],
        read: Some("d=1; e=1; du=1"),
        dc_view: "d=1; e=1; du=1",
        xread: None,
        ximg: None,
        xnav: Some("d=1; e=1; du=1"),
        dc2: "d=1; e=1; du=1",
    },
    Row {
        what: "httponly",
        set: &["h=1; HttpOnly", "h2=1"],
        dc: &["h=2", "h3=1; HttpOnly"],
        xset: &[],
        read: Some("h=1; h2=1"),
        dc_view: "h2=1",
        xread: None,
        ximg: None,
        xnav: Some("h=1; h2=1"),
        dc2: "h2=1",
    },
    Row {
        what: "__Secure- prefix",
        set: &[
            "__Secure-a=1",
            "__Secure-b=1; Secure",
            "__secure-c=1; Secure",
        ],
        dc: &[],
        xset: &[],
        read: Some("__Secure-b=1; __secure-c=1"),
        dc_view: "__Secure-b=1; __secure-c=1",
        xread: None,
        ximg: None,
        xnav: Some("__Secure-b=1; __secure-c=1"),
        dc2: "__Secure-b=1; __secure-c=1",
    },
    Row {
        what: "__Host- prefix",
        set: &[
            "__Host-a=1; Secure; Path=/",
            "__Host-b=1; Secure",
            "__HOST-d=1; Secure; Path=/",
            "__Host-c=1; Secure; Path=/; Domain=www.r6.test",
        ],
        dc: &[],
        xset: &[],
        read: Some("__Host-a=1; __HOST-d=1"),
        dc_view: "__Host-a=1; __HOST-d=1",
        xread: None,
        ximg: None,
        xnav: Some("__Host-a=1; __HOST-d=1"),
        dc2: "__Host-a=1; __HOST-d=1",
    },
    Row {
        what: "empty name",
        set: &["=v1", "v2", "=__Host-x", "__Secure-y"],
        dc: &[],
        xset: &[],
        read: Some("v2"),
        dc_view: "v2",
        xread: None,
        ximg: None,
        xnav: Some("v2"),
        dc2: "v2",
    },
    Row {
        what: "expiry",
        set: &[
            "x=1; Max-Age=0",
            "y=1; Expires=Thu, 01 Jan 1970 00:00:00 GMT",
            "z=1; Max-Age=3600",
            "w=1; Expires=Fri, 01 Jan 2100 00:00:00 GMT",
        ],
        dc: &[],
        xset: &[],
        read: Some("z=1; w=1"),
        dc_view: "z=1; w=1",
        xread: None,
        ximg: None,
        xnav: Some("z=1; w=1"),
        dc2: "z=1; w=1",
    },
    Row {
        what: "delete from document.cookie",
        set: &["k=1", "k2=1"],
        dc: &[
            "k=; Max-Age=0",
            "k2=; expires=Thu, 01 Jan 1970 00:00:00 GMT",
        ],
        xset: &[],
        read: None,
        dc_view: "",
        xread: None,
        ximg: None,
        xnav: None,
        dc2: "",
    },
    Row {
        what: "samesite",
        set: &[
            "s1=1; SameSite=Strict",
            "s2=1; SameSite=Lax",
            "s3=1; SameSite=None; Secure",
            "s4=1; SameSite=None",
            "s5=1",
            "s6=1; SameSite=bogus",
        ],
        dc: &[],
        xset: &[],
        read: Some("s1=1; s2=1; s3=1; s5=1; s6=1"),
        dc_view: "s1=1; s2=1; s3=1; s5=1; s6=1",
        xread: Some("s3=1"),
        ximg: Some("s3=1"),
        xnav: Some("s2=1; s3=1; s5=1; s6=1"),
        dc2: "s1=1; s2=1; s3=1; s5=1; s6=1",
    },
    Row {
        what: "cross-site set",
        set: &[],
        dc: &[],
        xset: &["t1=1; SameSite=None; Secure", "t2=1; SameSite=Lax", "t3=1"],
        read: None,
        dc_view: "",
        xread: None,
        ximg: Some("t1=1"),
        xnav: Some("t1=1"),
        dc2: "t1=1",
    },
    Row {
        what: "whitespace",
        set: &["  sp  =  v w  ; Path = / ", "tab\t=\tv\t"],
        dc: &[],
        xset: &[],
        read: Some("sp=v w; tab=v"),
        dc_view: "sp=v w; tab=v",
        xread: None,
        ximg: None,
        xnav: Some("sp=v w; tab=v"),
        dc2: "sp=v w; tab=v",
    },
    Row {
        what: "control characters",
        set: &[],
        dc: &["c1=a\x01b", "c2=ok", "c3=ab"],
        xset: &[],
        read: Some("c2=ok"),
        dc_view: "c2=ok",
        xread: None,
        ximg: None,
        xnav: Some("c2=ok"),
        dc2: "c2=ok",
    },
    Row {
        what: "quotes and equals",
        set: &["qq=\"a b\"", "eq=a=b=c"],
        dc: &[],
        xset: &[],
        read: Some("qq=\"a b\"; eq=a=b=c"),
        dc_view: "qq=\"a b\"; eq=a=b=c",
        xread: None,
        ximg: None,
        xnav: Some("qq=\"a b\"; eq=a=b=c"),
        dc2: "qq=\"a b\"; eq=a=b=c",
    },
    Row {
        what: "same name, two paths",
        set: &["m=root; Path=/", "m=deep; Path=/read"],
        dc: &[],
        xset: &[],
        read: Some("m=deep; m=root"),
        dc_view: "m=root",
        xread: None,
        ximg: None,
        xnav: Some("m=root"),
        dc2: "m=root",
    },
    Row {
        what: "dates",
        set: &[
            "da=1; Expires=Wed, 21 Oct 2099 07:28:00 GMT",
            "db=1; expires=21-Oct-99 07:28:00",
            "dd=1; Expires=garbage",
            "de=1; Expires=Jan 1 2099 00:00:00",
            "df=1; Expires=31 Feb 2099 00:00:00",
        ],
        dc: &[],
        xset: &[],
        read: Some("da=1; dd=1; de=1; df=1"),
        dc_view: "da=1; dd=1; de=1; df=1",
        xread: None,
        ximg: None,
        xnav: Some("da=1; dd=1; de=1; df=1"),
        dc2: "da=1; dd=1; de=1; df=1",
    },
    Row {
        what: "max-age forms",
        set: &[
            "ma=1; Max-Age=-1",
            "mb=1; Max-Age=abc",
            "mc=1; Max-Age=1x",
            "md=1; Max-Age=",
            "me=1; Max-Age=0; Expires=Fri, 01 Jan 2100 00:00:00 GMT",
        ],
        dc: &[],
        xset: &[],
        read: Some("mb=1; mc=1; md=1"),
        dc_view: "mb=1; mc=1; md=1",
        xread: None,
        ximg: None,
        xnav: Some("mb=1; mc=1; md=1"),
        dc2: "mb=1; mc=1; md=1",
    },
    Row {
        what: "size limits",
        set: &["L={x4095}", "M={x4096}"],
        dc: &[],
        xset: &[],
        read: Some("L={x4095}"),
        dc_view: "L={x4095}",
        xread: None,
        ximg: None,
        xnav: Some("L={x4095}"),
        dc2: "L={x4095}",
    },
    Row {
        what: "long attribute",
        set: &["pa=1; Path=/{x1100}", "pb=1; Domain={x1100}.r19.test"],
        dc: &[],
        xset: &[],
        read: Some("pa=1; pb=1"),
        dc_view: "pa=1; pb=1",
        xread: None,
        ximg: None,
        xnav: Some("pa=1; pb=1"),
        dc2: "pa=1; pb=1",
    },
    Row {
        what: "document.cookie attributes",
        set: &[],
        dc: &[
            "dd=1; path=/",
            "de=1; domain=r20.test",
            "df=1; Secure",
            "dg=1; path=/nope",
        ],
        xset: &[],
        read: Some("dd=1; de=1; df=1"),
        dc_view: "dd=1; de=1; df=1",
        xread: None,
        ximg: None,
        xnav: Some("dd=1; de=1; df=1"),
        dc2: "dd=1; de=1; df=1",
    },
    Row {
        what: "replacement with a new value",
        set: &["o1=1", "o2=1"],
        dc: &["o1=2"],
        xset: &[],
        read: Some("o2=1; o1=2"),
        dc_view: "o2=1; o1=2",
        xread: None,
        ximg: None,
        xnav: Some("o2=1; o1=2"),
        dc2: "o2=1; o1=2",
    },
    Row {
        what: "replacement with the same value",
        set: &["o3=1", "o4=1"],
        dc: &["o3=1"],
        xset: &[],
        read: Some("o3=1; o4=1"),
        dc_view: "o3=1; o4=1",
        xread: None,
        ximg: None,
        xnav: Some("o3=1; o4=1"),
        dc2: "o3=1; o4=1",
    },
    Row {
        what: "replacement within one reply",
        set: &["o5=1", "o6=1", "o5=2", "o7=1", "o8=1", "o7=1"],
        dc: &[],
        xset: &[],
        read: Some("o6=1; o5=2; o7=1; o8=1"),
        dc_view: "o6=1; o5=2; o7=1; o8=1",
        xread: None,
        ximg: None,
        xnav: Some("o6=1; o5=2; o7=1; o8=1"),
        dc2: "o6=1; o5=2; o7=1; o8=1",
    },
    Row {
        what: "replacement, same value, new attributes",
        set: &["o9=1", "oa=1"],
        dc: &["o9=1; Max-Age=3600"],
        xset: &[],
        read: Some("o9=1; oa=1"),
        dc_view: "o9=1; oa=1",
        xread: None,
        ximg: None,
        xnav: Some("o9=1; oa=1"),
        dc2: "o9=1; oa=1",
    },
    Row {
        what: "non-ASCII value",
        set: &[],
        dc: &["u=\u{e9}"],
        xset: &[],
        read: Some("u=\u{e9}"),
        dc_view: "u=\u{e9}",
        xread: None,
        ximg: None,
        xnav: Some("u=\u{e9}"),
        dc2: "u=\u{e9}",
    },
    Row {
        what: "empty value and empty pair",
        set: &["ev=", "="],
        dc: &[""],
        xset: &[],
        read: Some("ev="),
        dc_view: "ev=",
        xread: None,
        ximg: None,
        xnav: Some("ev="),
        dc2: "ev=",
    },
];

#[test]
fn chrome_155_rows() {
    let mut jar = Jar::new();
    let http = |same_site, top_level_navigation| Source::Http {
        same_site,
        top_level_navigation,
    };
    let page = Source::NonHttp { same_site: true };
    let view = Retrieval::NonHttp { same_site: true };
    let fetch = |same_site| Retrieval::Http {
        same_site,
        safe_method: true,
        top_level_navigation: false,
    };
    let navigate = Retrieval::Http {
        same_site: false,
        safe_method: true,
        top_level_navigation: true,
    };
    let mut failed = Vec::new();
    for (i, r) in ROWS.iter().enumerate() {
        let host = format!("www.r{}.test", i + 1);
        let partition = Partition::default();
        let at = |path| {
            let uri = Uri {
                host: Host::Domain(&host),
                path,
                secure: true,
            };
            (uri, &partition)
        };
        let field = |c: Vec<u8>| (!c.is_empty()).then_some(c);
        let want = |s: Option<&str>| s.map(expand);
        // The row's document arrives by a top-level navigation (from the previous row's cross-site page).
        for s in r.set {
            let _ = jar.receive(at("/set"), &expand(s), http(false, true), NOW);
        }
        for s in r.dc {
            let _ = jar.receive(at("/set"), &expand(s), page, NOW);
        }
        let read = field(jar.cookie_string(at("/read"), fetch(true), NOW));
        let dc_view = jar.cookie_string(at("/set"), view, NOW);
        let xread = field(jar.cookie_string(at("/xread"), fetch(false), NOW));
        for s in r.xset {
            let _ = jar.receive(at("/xread"), &expand(s), http(false, false), NOW);
        }
        let ximg = field(jar.cookie_string(at("/ximg"), fetch(false), NOW));
        let xnav = field(jar.cookie_string(at("/xnav"), navigate, NOW));
        let dc2 = jar.cookie_string(at("/xnav"), view, NOW);
        let got = (read, dc_view, xread, ximg, xnav, dc2);
        let expected = (
            want(r.read),
            expand(r.dc_view),
            want(r.xread),
            want(r.ximg),
            want(r.xnav),
            expand(r.dc2),
        );
        if got != expected {
            failed.push(format!(
                "row {} {}: got {:?}, Chrome {:?}",
                i + 1,
                r.what,
                got,
                expected
            ));
        }
    }
    assert!(
        failed.is_empty(),
        "{} of {} rows differ:\n{}",
        failed.len(),
        ROWS.len(),
        failed.join("\n")
    );
}
