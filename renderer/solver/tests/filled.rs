//! What is asked of a server where a path has no value for a part of its request, and what the path does with the answer.

use renderer_solver::{Answer, Came, Explorer, Reply, Visit};

const ADDRESS: &str = "https://a.test/p/";

/// The addresses that a server is asked for, which says this to those that it knows and refuses who asks for another.
fn asked(script: &str, says: &[(&str, &str)]) -> Vec<String> {
    asked_behind(1, script, says)
}

/// The same of a server that answers once so many turns are over.
fn asked_behind(turns: usize, script: &str, says: &[(&str, &str)]) -> Vec<String> {
    let store = renderer_page::store();
    let markup = format!("<!doctype html><script>{script}</script>");
    let mut explorer = Explorer::new(&store, &markup, &Visit::of(&[("location.href", ADDRESS)]));
    let mut all = Vec::new();
    for _ in 0..600 / turns {
        for _ in 0..turns {
            explorer.turn(1000);
        }
        for ask in explorer.asks() {
            let url = ask.sent.address.clone();
            let to = url.replace(ADDRESS, "");
            let known = says.iter().find(|(of, _)| *of == to);
            let (status, body) = known.map_or((401, r#"{"error":"sign in"}"#), |of| (200, of.1));
            let reply = Reply {
                status,
                body: body.as_bytes().into(),
                url,
                headers: vec![("content-type".to_owned(), "application/json".to_owned())],
                ..Reply::default()
            };
            let (answer, took) = (Answer::Reply(reply), 5.0);
            explorer.came(ask.number, Came::Answer { answer, took });
            all.push(match &ask.sent.method[..] {
                "GET" => to,
                method => format!("{method} {to}"),
            });
        }
    }
    all.sort();
    all.dedup();
    all
}

/// The one that the page compares with goes, and the page has the server's own answer to that. One that nothing says a value of does not.
#[test]
fn a_part_without_a_value_goes_with_one_that_is_known() {
    let script = "const read = to => fetch(to).then(r => r.json());
        window.api = {
            tab: name => { if (name === 'settings') return; return read('tabs/' + name).then(o => read('item/' + o.first)); },
            near: id => read('near/' + id).then(o => o.kind === 'a' && read('kinds')),
        };";
    let says = [("tabs/settings", r#"{"first":"i 7"}"#)];
    assert_eq!(
        asked(script, &says),
        ["item/i%207", "kinds", "tabs/settings"]
    );
}

/// A method that nobody gave is none that stands under a name elsewhere, and neither is the name of a header: such a request does not go, and its path goes on.
#[test]
fn a_method_that_nobody_gave_goes_with_none() {
    let script = "const safe = of => /[&<>]/.test(of) ? of.replace(/&/g, '&amp;') : of;
        window.api = {
            does: (verb, id) => fetch('does?id=7', { method: safe(verb).toUpperCase() }).then(() => fetch('behind')),
            says: (name, id) => fetch('says?id=7', { headers: { [name]: 'a' } }).then(() => fetch('beside')),
            knows: () => fetch('knows?verb=PURGE&name=X-One'),
        };";
    assert_eq!(
        asked(script, &[]),
        ["behind", "beside", "knows?verb=PURGE&name=X-One"]
    );
}

/// An address that nobody gave stands there as it is, and not as a part of one.
#[test]
fn a_request_goes_to_an_address_that_nobody_gave() {
    let script = "const note = of => { window.noted = of; };
        window.api = { loads: to => { if (to === 'https://b.test/js') note(1); fetch(new URL(to, 'https://c.test/')); } };";
    let all = asked(script, &[]);
    assert!(all.contains(&"https://b.test/js".to_owned()), "{all:?}");
    assert!(all.iter().all(|to| to.starts_with("https://")), "{all:?}");
}

/// Fetch §5.1 "append" normalizes a value and refuses what is no header value, and so does what fills one. A page that has no token sends a scheme alone.
#[test]
fn a_header_is_filled_as_a_script_sets_it() {
    let script = "const token = localStorage.none ?? '';
        window.api = {
            all: () => fetch('folders'),
            one: id => fetch('folders/' + id, { headers: { authorization: `Bearer ${token}` } }),
            tagged: tag => fetch('folders/tagged', { headers: { tag } }) };";
    let ask = |tag: &str| {
        let folders = format!(r#"[{{"id":"f-1","tag":"{tag}"}}]"#);
        asked(script, &[("folders", &folders)])
    };
    let without = ["folders", "folders/f-1"];
    for tag in [r"a\nb", r"a\u0000b", r"\u0142"] {
        assert_eq!(ask(tag), without, "{tag}");
    }
    let with = ["folders", "folders/f-1", "folders/tagged"];
    for tag in [r" \ta1\r\n", r"caf\u00e9"] {
        assert_eq!(ask(tag), with, "{tag}");
    }
}

/// Its value may come with a later reply.
#[test]
fn a_part_goes_with_a_value_that_a_reply_brings() {
    let script = "window.api = {
        one: id => fetch('folders/' + id),
        all: () => fetch('folders'),
    };";
    let says = [("folders", r#"[{"id":"f-9","name":"a"}]"#)];
    assert_eq!(asked(script, &says), ["folders", "folders/f-9"]);
}

/// So it does where the reply comes as no path of the page has anything to do.
#[test]
fn a_part_goes_with_a_value_of_a_reply_that_comes_late() {
    let script = "window.api = { one: id => fetch('folders/' + id), all: () => fetch('folders') };";
    let says = [("folders", r#"[{"id":"f-1"}]"#)];
    assert_eq!(asked_behind(200, script, &says), ["folders", "folders/f-1"]);
}

/// What a page does with a reply is seen on a path that somebody forced, though the server refuses it.
#[test]
fn a_refusal_ends_no_path_that_was_forced() {
    let script = "window.me = () => fetch('me').then(r => r.ok ? r.json() : Promise.reject()).then(o => { if (o.admin) fetch('admin'); });";
    assert_eq!(asked(script, &[]), ["admin", "me"]);
}

/// A script that stands still for its reply takes it whole, and one that does not takes it in pieces: each has one that comes so, though both ask for the
/// same and are one record.
#[test]
fn a_script_that_stands_still_has_a_reply_of_its_own() {
    let script = "window.api = {
        one: (id, now) => fetch('folders').then(() => {
            const x = new XMLHttpRequest();
            x.open('GET', 'folders/' + id, !now);
            x.onload = () => fetch('beside');
            x.send();
            if (now && x.responseText === '7') fetch('behind');
        }),
    };";
    let says = [("folders", r#"[{"id":"f-1"}]"#), ("folders/f-1", "7")];
    assert_eq!(
        asked(script, &says),
        ["behind", "beside", "folders", "folders/f-1"]
    );
}
