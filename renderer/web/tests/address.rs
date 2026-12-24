//! The parts of an address that a Location's getters give.

use renderer_web::address::parts;

/// As `new URL(address)` and a document at the address have them in Chrome 159.
#[test]
fn an_address_has_its_parts() {
    for (address, wanted) in [
        (
            "http://a.test:81/p/q?q=1#a?b#c",
            [
                "http:",
                "a.test:81",
                "a.test",
                "81",
                "/p/q",
                "?q=1",
                "#a?b#c",
                "http://a.test:81",
            ],
        ),
        (
            "https://[::1]/?#",
            ["https:", "[::1]", "[::1]", "", "/", "", "", "https://[::1]"],
        ),
        (
            "https://[::1]:8/",
            [
                "https:",
                "[::1]:8",
                "[::1]",
                "8",
                "/",
                "",
                "",
                "https://[::1]:8",
            ],
        ),
        (
            "about:blank",
            ["about:", "", "", "", "blank", "", "", "null"],
        ),
        (
            "data:text/html,a?b",
            ["data:", "", "", "", "text/html,a", "?b", "", "null"],
        ),
        ("file:///a/b", ["file:", "", "", "", "/a/b", "", "", "null"]),
    ] {
        let found = parts(address).map(|part| part.1);
        assert_eq!(found[0], address);
        assert_eq!(found[1..], wanted, "{address}");
    }
}
