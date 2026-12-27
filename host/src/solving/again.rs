//! Whether a page that loads itself again has the same document as before, which the solver at work on it goes on with.

/// The least length of what is taken for a nonce or a token of the server's.
const TOKEN: usize = 16;

fn is_of_token(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || b"+/=_-".contains(&byte)
}

/// The words that a token may be, and each byte between them.
fn words(mut text: &[u8]) -> impl Iterator<Item = &[u8]> {
    std::iter::from_fn(move || {
        let first = text.first()?;
        let length = match is_of_token(*first) {
            true => text.iter().take_while(|byte| is_of_token(**byte)).count(),
            false => 1,
        };
        let (word, rest) = text.split_at(length);
        text = rest;
        Some(word)
    })
}

/// Whether two documents of one address are one: they differ in nothing but what stands alone between two quotes and is as long as a nonce or a
/// token. Any other difference may be another bundle, or another state of the server or the person.
///
/// Of 18 public pages that were each asked for twice in a row (2026-12-27), 8 came the same byte for byte, two more with other tokens alone
/// (x.com, reddit.com), and the rest with more: times, addresses with a token in them, other content.
pub fn is_same(a: &[u8], b: &[u8]) -> bool {
    if a == b {
        return true;
    }
    let (mut a, mut b) = (words(a), words(b));
    let is_quote = |of: Option<&[u8]>| matches!(of, Some(b"\"" | b"'"));
    let (mut before, mut was_token) = (None, false);
    loop {
        let (one, other) = (a.next(), b.next());
        if was_token && !is_quote(one) {
            return false;
        }
        was_token = one != other;
        match (one, other) {
            (None, None) => return true,
            (one, other) if one == other => {}
            (Some(one), Some(other)) if is_quote(before) && one.len().min(other.len()) >= TOKEN => {
            }
            _ => return false,
        }
        before = one;
    }
}

#[cfg(test)]
mod tests {
    use super::is_same;

    #[test]
    fn a_document_is_the_same_but_for_its_tokens() {
        let page = |nonce: &str, script: &str, user: &str| {
            format!(
                "<script nonce=\"{nonce}\" src=/{script}.js></script><script nonce='{nonce}'>me={{\"id\":\"{user}\"}}</script>"
            )
        };
        let was = page("P9rnIdMwfAy5rTJym/rWag==", "main-8f3a2b1c9d8e7f60", "7");
        let same = |of: String| is_same(was.as_bytes(), of.as_bytes());
        assert!(same(page(
            "XmDV0ysGnWc8i2G6d1wPCg==",
            "main-8f3a2b1c9d8e7f60",
            "7"
        )));
        assert!(!same(page(
            "P9rnIdMwfAy5rTJym/rWag==",
            "main-1c9d8e7f608f3a2b",
            "7"
        )));
        assert!(!same(page(
            "P9rnIdMwfAy5rTJym/rWag==",
            "main-8f3a2b1c9d8e7f60",
            "9"
        )));
        assert!(!same(format!("{was} ")));
        assert!(!is_same(
            b"\"P9rnIdMwfAy5rTJym/rWag=='",
            b"\"XmDV0ysGnWc8i2G6d1wPCg==\""
        ));
    }
}
