//! Fetch §6 "data: URL processor", for the document of a frame.

use apiclient_net_stack::base::base64::{Base64DecodePolicy, base64_decode};
use mime_sniff::MimeType;
use url::percent;

/// The type and the bytes that the address has, or none where it has none.
pub fn read(address: &str) -> Option<(String, Vec<u8>)> {
    let bare = address.split('#').next().expect("a first part");
    let (kind, body) = bare.strip_prefix("data:")?.split_once(',')?;
    let mut kind = kind.trim_matches(' ');
    let mut body = percent::decode(body.as_bytes(), false);
    let word = kind.len().checked_sub("base64".len());
    if let Some(at) = word.filter(|at| kind.is_char_boundary(*at))
        && kind[at..].eq_ignore_ascii_case("base64")
        && let Some(before) = kind[..at].trim_end_matches(' ').strip_suffix(';')
    {
        body = base64_decode(&body, Base64DecodePolicy::Forgiving)?;
        kind = before;
    }
    let whole = match kind.starts_with(';') {
        true => format!("text/plain{kind}"),
        false => kind.to_owned(),
    };
    let is_type = MimeType::parse(&whole).is_some();
    let kind = whole.as_str();
    let kind = if is_type {
        kind
    } else {
        "text/plain;charset=US-ASCII"
    };
    Some((kind.to_owned(), body))
}

#[cfg(test)]
mod tests {
    use super::read;

    #[test]
    fn a_data_address_has_a_type_and_bytes() {
        let of = |address| read(address).map(|(kind, body)| (kind, String::from_utf8(body)));
        let is = |kind: &str, body: &str| Some((kind.to_owned(), Ok(body.to_owned())));
        assert_eq!(of("data:text/html,<p>%41#b"), is("text/html", "<p>A"));
        assert_eq!(of("data:text/html ; base64,PHA+"), is("text/html ", "<p>"));
        assert_eq!(of("data:,a"), is("text/plain;charset=US-ASCII", "a"));
        assert_eq!(of("data:;charset=x,a"), is("text/plain;charset=x", "a"));
        assert_eq!(of("data:text/html;base64,!"), None);
        assert_eq!(of("data:text/html"), None);
    }
}
