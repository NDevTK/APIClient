//! The error document a person's navigation commits when its load fails: HTML §7.4.5 attempt to populate the
//! history entry's document sets the entry's document to "the result of creating a document for inline content
//! that doesn't have a DOM" (§7.5.7), whose origin is a new opaque origin and which runs no script, so nothing a
//! page can observe depends on its bytes. They are the user agent's own, after Chrome 155.0.8059.84's net error
//! page for a refused connection (its heading, then the host): a script-free document whose every variable string
//! is escaped text. Chrome's Reload control is the toolbar's here.
//!
//! Named residual. Not covered: Chrome's net error names (ERR_CONNECTION_REFUSED and the rest) and its sentence
//! per error; the zone's own reason is shown instead. Next diff: the network process states the net error, which
//! picks Chrome's sentence and name. Absence shows as: the error page's second line reading differently from
//! Chrome's for the same failure.

/// `s` as HTML text, safe in an element's content and in a quoted attribute value.
fn escaped(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            c => out.push(c),
        }
    }
    out
}

/// The error document's bytes for a navigation of `address` that failed, `why` the zone's reason.
pub fn document(address: &str, why: &str) -> Vec<u8> {
    let host = url::Url::parse(address)
        .ok()
        .and_then(|u| u.host_str().map(str::to_owned))
        .unwrap_or_else(|| address.to_owned());
    format!(
        "<!doctype html><html><head><meta charset=\"utf-8\"><title>{host}</title><style>\
         body {{ margin: 0; font-family: sans-serif; color: #202124; background: #fff; }}\
         main {{ max-width: 600px; margin: 0 auto; padding: 120px 24px 0; }}\
         h1 {{ font-size: 24px; font-weight: 500; margin: 0 0 16px; }}\
         p {{ font-size: 15px; color: #5f6368; margin: 0 0 12px; }}\
         </style></head><body><main><h1>This site can\u{2019}t be reached</h1>\
         <p><b>{host}</b> could not be loaded.</p><p>{why}</p></main></body></html>",
        host = escaped(&host),
        why = escaped(why),
    )
    .into_bytes()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The zone's reason and the address are text, never markup.
    #[test]
    fn variable_strings_are_text() {
        let d = String::from_utf8(document(
            "http://a.example/<x>",
            "<script>alert(1)</script>",
        ))
        .unwrap();
        assert!(!d.contains("<script"));
        assert!(d.contains("&lt;script&gt;alert(1)&lt;/script&gt;"));
        assert!(d.contains("<title>a.example</title>"));
    }
}
