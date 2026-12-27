use super::*;

fn url(address: &str) -> Url {
    Url::parse(address, None).expect("an address")
}

fn policy(text: &str) -> Policy {
    Policy::parse(text).expect("a policy")
}

fn load<'a>(directive: &'static str, url: &'a Url) -> Load<'a> {
    Load {
        directive,
        url,
        redirects: 0,
        nonce: "",
        integrity: "",
        is_parsers: true,
    }
}

/// Whether an image at the address is loaded by a document of `https://own.test` with this list for images.
fn shows(list: &str, address: &str, redirects: u32) -> bool {
    let (own, url) = (url("https://own.test/a"), url(address));
    let load = load("img-src", &url);
    !policy(&format!("img-src {list}")).blocks_load(&Load { redirects, ..load }, Some(&own))
}

#[test]
fn a_policy_is_its_directives() {
    let of = policy(" Script-Src 'self'\ta.test ;; script-src *; img-src;b\u{e9} x");
    let names: Vec<&str> = of.directives.iter().map(|of| &of.name[..]).collect();
    assert_eq!(names, ["script-src", "img-src"]);
    assert_eq!(
        of.directive("script-src").expect("it is there").value,
        ["'self'", "a.test"]
    );
    assert_eq!(Policy::parse(" ; "), None);
    assert_eq!(Policy::of_meta("frame-ancestors *; report-uri /x"), None);
    let texts: Vec<&str> = split("img-src a.test, script-src *,").collect();
    assert_eq!(texts, ["img-src a.test", "script-src *", ""]);
    assert!(policy("sandbox").is_ahead() && !policy("img-src *; report-uri /x").is_ahead());
}

#[test]
fn a_directive_stands_for_others() {
    let of = policy("default-src 'none'; script-src a.test; child-src b.test");
    let governs = |name: &str| of.governs(name).map(|of| &of.name[..]);
    assert_eq!(governs("script-src-attr"), Some("script-src"));
    assert_eq!(governs("worker-src"), Some("child-src"));
    assert_eq!(governs("frame-src"), Some("child-src"));
    assert_eq!(governs("connect-src"), Some("default-src"));
    assert_eq!(policy("script-src *").governs("style-src-elem"), None);
}

#[test]
fn a_source_matches_an_address() {
    for (list, address) in [
        ("*", "http://a.test/"),
        ("'self'", "https://own.test/x"),
        ("data:", "data:,x"),
        ("https:", "https://a.test/"),
        ("http://a.test", "https://a.test/"),
        ("a.test", "https://a.test/x/y"),
        ("A.test:443", "https://a.test/"),
        ("a.test:*", "https://a.test:8443/"),
        ("*.a.test", "https://b.c.a.test/"),
        ("a.test/x/", "https://a.test/x/y/z"),
        ("a.test/%78", "https://a.test/x"),
        ("a.test/x?q", "https://a.test/x"),
        ("https://*:8443", "https://a.test:8443/"),
    ] {
        assert!(shows(list, address, 0), "{list} {address}");
    }
    for (list, address) in [
        ("", "https://own.test/"),
        ("'none'", "https://own.test/"),
        ("*", "data:,x"),
        ("*", "blob:https://own.test/1"),
        ("'self'", "blob:https://own.test/1"),
        ("'self'", "http://own.test/"),
        ("'self'", "https://a.own.test/"),
        ("https:", "http://a.test/"),
        ("a.test", "http://a.test/"),
        ("a.test", "https://a.test:8443/"),
        ("*.a.test", "https://a.test/"),
        ("a.test/x", "https://a.test/x/y"),
        ("a.test/x/", "https://a.test/x"),
        ("a..test", "https://a.test/"),
        ("a.test:x", "https://a.test/"),
    ] {
        assert!(!shows(list, address, 0), "{list} {address}");
    }
    assert!(shows("a.test/x", "https://a.test/y", 1));
    assert!(!shows("a.test/x", "https://b.test/x", 1));
}

#[test]
fn a_script_is_let_through_by_more_than_its_address() {
    let address = url("https://b.test/x.js");
    let of = policy("script-src 'nonce-abc' 'sha256-YWJj' https://c.test 'strict-dynamic' b.test");
    let script = load("script-src-elem", &address);
    let blocks = |load: Load<'_>| of.blocks_load(&load, None);
    assert!(blocks(script));
    assert!(!blocks(Load {
        nonce: "abc",
        ..script
    }));
    assert!(!blocks(Load {
        is_parsers: false,
        ..script
    }));
    assert!(!blocks(Load {
        integrity: "sha256-YWJj",
        ..script
    }));
    assert!(blocks(Load {
        integrity: "sha256-YWJj sha256-YWJk",
        ..script
    }));
}

fn blocks(list: &str, kind: Inline, nonce: Option<&str>, is_parsers: bool) -> bool {
    let name = match kind {
        Inline::Style | Inline::StyleAttribute => "style-src",
        _ => "script-src",
    };
    let mut digest = |of: Algorithm| {
        assert_eq!(of, Algorithm::Sha256);
        "a+/=".to_owned()
    };
    policy(&format!("{name} {list}")).blocks_inline(kind, nonce, is_parsers, &mut digest)
}

#[test]
fn what_is_inline_needs_more() {
    use Inline::{Navigation, Script, ScriptAttribute, Style, StyleAttribute};
    for kind in [Script, ScriptAttribute, Navigation, Style, StyleAttribute] {
        assert!(blocks("*", kind, None, true));
        assert!(!blocks("'unsafe-inline'", kind, None, true));
        assert!(blocks("'unsafe-inline' 'nonce-a'", kind, None, true));
        let is_script = !matches!(kind, Style | StyleAttribute);
        let list = "'unsafe-inline' 'strict-dynamic'";
        assert_eq!(blocks(list, kind, None, true), is_script);
        let is_element = matches!(kind, Script | Style);
        assert_eq!(blocks("'nonce-a'", kind, Some("a"), true), !is_element);
        assert_eq!(blocks("'sha256-a-_='", kind, None, true), !is_element);
        assert!(!blocks("'unsafe-hashes' 'sha256-a+/='", kind, None, true));
        assert!(blocks("'unsafe-hashes' 'sha256-b'", kind, None, true));
    }
    assert!(!blocks("'strict-dynamic'", Script, None, false));
    assert!(blocks("'strict-dynamic'", Script, None, true));
}

#[test]
fn a_text_becomes_a_program_where_that_is_allowed() {
    let of = policy("default-src 'unsafe-eval'; script-src-elem 'none'");
    assert!(!of.blocks_eval(false) && !of.blocks_wasm());
    let of = policy("script-src 'wasm-unsafe-eval' 'trusted-types-eval'");
    assert!(of.blocks_eval(false) && !of.blocks_eval(true) && !of.blocks_wasm());
    assert!(!policy("img-src 'none'").blocks_eval(false));
}

#[test]
fn who_may_show_it_and_where_it_may_lead() {
    let own = url("https://own.test/");
    let of = policy("frame-ancestors 'self' https://a.test; base-uri 'none'; form-action 'self'");
    let blocks = |around: &[Option<Url>]| of.blocks_ancestors(around, Some(&own));
    assert!(!blocks(&[]) && !blocks(&[Some(url("https://a.test/")), Some(own.clone())]));
    assert!(
        blocks(&[None]) && blocks(&[Some(url("https://a.test/")), Some(url("https://b.test/"))])
    );
    assert!(of.blocks_address("base-uri", &own, Some(&own), 0));
    assert!(!of.blocks_address("form-action", &own, Some(&own), 0));
}

#[test]
fn trusted_types_are_named() {
    let of = policy("require-trusted-types-for 'script'; trusted-types a b 'allow-duplicates'");
    assert!(of.requires_types());
    let names = of.type_names().expect("it names some");
    assert!(names.names.contains(&"b") && names.duplicates && !names.any);
    assert!(!policy("img-src *").requires_types());
}

/// Behind a redirect the address alone judges, and only where neither a nonce nor 'strict-dynamic' let the script through.
#[test]
fn a_guard_judges_a_redirect() {
    let of = policy("script-src 'self' a.test/x 'nonce-abc'");
    let address = url("https://own.test/x.js");
    let script = load("script-src-elem", &address);
    let guard = of.guard(&script).expect("its address decides");
    let guard = Guard::new(&guard.value.join(" "), "https://own.test");
    assert_eq!(guard.count(), 3);
    assert!(
        guard.allows(&url("https://a.test/y"), 1) && guard.allows(&url("https://own.test/"), 1)
    );
    assert!(!guard.allows(&url("https://b.test/x"), 1));
    let with = Load {
        nonce: "abc",
        ..script
    };
    assert_eq!(of.guard(&with), None);
    assert_eq!(
        policy("script-src 'strict-dynamic' b.test").guard(&script),
        None
    );
    assert_eq!(policy("img-src a.test").guard(&script), None);
}

#[test]
fn a_response_says_who_may_frame_it() {
    let own = url("https://a.test/x");
    let around = |origins: &[&str]| -> Vec<Option<Url>> {
        let origins = origins.iter();
        origins.map(|of| Url::parse(of, None)).collect()
    };
    let refuses = |enforced: &str, options: &str, around: &[Option<Url>]| {
        let stated = Stated {
            enforced,
            reported: "",
            options,
        };
        stated.framed(Some(&own), around).refuses
    };
    let same = around(&["https://a.test"]);
    let mixed = around(&["https://a.test", "https://b.test", "https://a.test"]);
    for (enforced, options, by_same, by_mixed) in [
        ("", "", false, false),
        ("", "DENY", true, true),
        ("", "SameOrigin", false, true),
        ("", "sameorigin, SAMEORIGIN", false, true),
        ("", "allowall", false, false),
        ("", "deny, nonsense", true, true),
        ("", "nonsense, more", false, false),
        ("frame-ancestors 'none'", "", true, true),
        ("frame-ancestors 'self'", "", false, true),
        ("frame-ancestors https://b.test 'self'", "", false, false),
        ("frame-ancestors *", "DENY", false, false),
        ("script-src 'none'", "DENY", true, true),
        ("frame-ancestors *, frame-ancestors 'self'", "", false, true),
    ] {
        let found = [&same, &mixed].map(|around| refuses(enforced, options, around));
        assert_eq!(found, [by_same, by_mixed], "{enforced:?} {options:?}");
    }
    assert!(refuses("frame-ancestors *", "", &[None]));
    assert!(!refuses("", "", &[None]));
    let reported = Stated {
        enforced: "",
        reported: "frame-ancestors 'none'",
        options: "",
    };
    let framing = reported.framed(Some(&own), &same);
    let violated = &framing.violated[0];
    assert_eq!(
        (framing.refuses, violated.0, &violated.1[..]),
        (false, false, "frame-ancestors 'none'")
    );
}
