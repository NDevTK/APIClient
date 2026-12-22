//! Chromium url/url_canon_etc.cc at 159.0.8154.112: the canonicalizers too small for their own files, for the
//! scheme, the user info, the port and the ref, and the removal of tabs and newlines from inside a URL.

use super::third_party::mozilla::url_parse::{
    Component, PORT_INVALID, PORT_UNSPECIFIED, parse_port,
};
use super::url_canon_internal::{
    CanonChar, SharedCharTypes, append_escaped_char, append_invalid_narrow_string,
    append_string_of_type, append_utf8_escaped_char,
};

/// IsRemovableURLWhitespace: a tab or newline, which URL Standard §4.4 URL parsing step 3 removes.
fn is_removable_url_whitespace(ch: u32) -> bool {
    ch == u32::from(b'\r') || ch == u32::from(b'\n') || ch == u32::from(b'\t')
}

/// RemoveUrlWhitespace: `input` without its tabs and newlines, copied into `buffer` only when it holds some. A
/// data: URL keeps them (after any leading ones), since its body is not a URL's. `potentially_dangling_markup` is
/// set when whitespace was removed from a URL holding `<`.
pub fn remove_url_whitespace<'a, C: CanonChar>(
    input: &'a [C],
    buffer: &'a mut Vec<C>,
    potentially_dangling_markup: Option<&mut bool>,
) -> &'a [C] {
    if !input
        .iter()
        .any(|&ch| is_removable_url_whitespace(ch.into()))
    {
        return input;
    }
    // The scheme is matched ASCII case-insensitively after any leading removable whitespace.
    let scheme_start = input
        .iter()
        .take_while(|&&ch| is_removable_url_whitespace(ch.into()))
        .count();
    let trimmed = &input[scheme_start..];
    let lower = |ch: C| u8::try_from(ch.into()).map_or(0, |c| c.to_ascii_lowercase());
    if trimmed.len() > 5
        && lower(trimmed[0]) == b'd'
        && lower(trimmed[1]) == b'a'
        && lower(trimmed[2]) == b't'
        && lower(trimmed[3]) == b'a'
        && trimmed[4].into() == u32::from(b':')
    {
        return trimmed;
    }
    let mut saw_markup = false;
    for &ch in input {
        if !is_removable_url_whitespace(ch.into()) {
            if ch.into() == 0x3C {
                saw_markup = true;
            }
            buffer.push(ch);
        }
    }
    if saw_markup && let Some(potentially_dangling_markup) = potentially_dangling_markup {
        *potentially_dangling_markup = true;
    }
    buffer
}

/// kSchemeCanonical: the canonical (lower-case) form of each ASCII character in a scheme, 0 for one a scheme
/// may not hold.
#[rustfmt::skip]
const SCHEME_CANONICAL: [u8; 0x80] = [
    0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
    0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
    0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, b'+', 0, b'-', b'.', 0,
    b'0', b'1', b'2', b'3', b'4', b'5', b'6', b'7', b'8', b'9', 0, 0, 0, 0, 0, 0,
    0, b'a', b'b', b'c', b'd', b'e', b'f', b'g', b'h', b'i', b'j', b'k', b'l', b'm', b'n', b'o',
    b'p', b'q', b'r', b's', b't', b'u', b'v', b'w', b'x', b'y', b'z', 0, 0, 0, 0, 0,
    0, b'a', b'b', b'c', b'd', b'e', b'f', b'g', b'h', b'i', b'j', b'k', b'l', b'm', b'n', b'o',
    b'p', b'q', b'r', b's', b't', b'u', b'v', b'w', b'x', b'y', b'z', 0, 0, 0, 0, 0,
];

/// IsSchemeFirstChar: an ASCII letter (URL Standard §4.4 URL parsing, scheme start state).
fn is_scheme_first_char(c: u32) -> bool {
    u8::try_from(c).is_ok_and(|c| c.is_ascii_alphabetic())
}

/// DoScheme: the scheme lower-cased and followed by `:`. Every input unit is written, an invalid one escaped
/// and a `%` kept as it is, so a second canonicalization agrees with FindAndCompareScheme.
fn do_scheme<C: CanonChar>(
    input: Option<&[C]>,
    output: &mut Vec<u8>,
    out_scheme: &mut Component,
) -> bool {
    let input = match input {
        Some(input) if !input.is_empty() => input,
        _ => {
            *out_scheme = Component::create(output.len(), 0);
            output.push(b':');
            return false;
        }
    };
    let begin = output.len();
    let mut success = true;
    let mut i = 0;
    while i < input.len() {
        let ch: u32 = input[i].into();
        let mut replacement = 0;
        if ch < 0x80 && (i != 0 || is_scheme_first_char(ch)) {
            replacement = SCHEME_CANONICAL[ch as usize];
        }
        if replacement != 0 {
            output.push(replacement);
        } else if ch == u32::from(b'%') {
            success = false;
            output.push(b'%');
        } else {
            success = false;
            append_utf8_escaped_char(input, &mut i, output);
        }
        i += 1;
    }
    *out_scheme = Component::create(begin, output.len() - begin);
    output.push(b':');
    success
}

/// DoUserInfo: "username:password@", each escaped for the userinfo percent-encode set, with an empty password
/// and its `:` dropped, and nothing at all when both are empty.
fn do_user_info<C: CanonChar>(
    username: Option<&[C]>,
    password: Option<&[C]>,
    output: &mut Vec<u8>,
    out_username: &mut Component,
    out_password: &mut Component,
) -> bool {
    let username = username.filter(|u| !u.is_empty());
    let password = password.filter(|p| !p.is_empty());
    if username.is_none() && password.is_none() {
        *out_username = Component::default();
        *out_password = Component::default();
        return true;
    }
    let begin = output.len();
    if let Some(username) = username {
        append_string_of_type(username, SharedCharTypes::Userinfo, output);
    }
    *out_username = Component::create(begin, output.len() - begin);
    if let Some(password) = password {
        output.push(b':');
        let begin = output.len();
        append_string_of_type(password, SharedCharTypes::Userinfo, output);
        *out_password = Component::create(begin, output.len() - begin);
    } else {
        *out_password = Component::default();
    }
    output.push(b'@');
    true
}

/// DoPort: ":port" in decimal, nothing when the port is empty or the scheme's default, and the input escaped
/// as an error when it is not a port.
fn do_port<C: CanonChar>(
    port_view: Option<&[C]>,
    default_port_for_scheme: i32,
    output: &mut Vec<u8>,
    out_port: &mut Component,
) -> bool {
    let Some(port_view) = port_view else {
        *out_port = Component::default();
        return true;
    };
    let port_num = parse_port(port_view, Component::whole(port_view));
    if port_num == PORT_UNSPECIFIED || port_num == default_port_for_scheme {
        *out_port = Component::default();
        return true;
    }
    output.push(b':');
    let begin = output.len();
    if port_num == PORT_INVALID {
        append_invalid_narrow_string(port_view, output);
        *out_port = Component::create(begin, output.len() - begin);
        return false;
    }
    output.extend_from_slice(port_num.to_string().as_bytes());
    *out_port = Component::create(begin, output.len() - begin);
    true
}

/// kShouldEscapeCharInFragment: URL Standard §1.3 Percent-encoded bytes, the fragment percent-encode set.
#[rustfmt::skip]
const SHOULD_ESCAPE_CHAR_IN_FRAGMENT: [bool; 0x80] = [
    true, true, true, true, true, true, true, true, true, true, true, true, true, true, true, true,
    true, true, true, true, true, true, true, true, true, true, true, true, true, true, true, true,
    // ' ' ! " # $ % & ' ( ) * + , - . /
    true, false, true, false, false, false, false, false, false, false, false, false, false, false, false, false,
    // 0 1 2 3 4 5 6 7 8 9 : ; < = > ?
    false, false, false, false, false, false, false, false, false, false, false, false, true, false, true, false,
    // @ A-O
    false, false, false, false, false, false, false, false, false, false, false, false, false, false, false, false,
    // P-Z [ \ ] ^ _
    false, false, false, false, false, false, false, false, false, false, false, false, false, false, false, false,
    // ` a-o
    true, false, false, false, false, false, false, false, false, false, false, false, false, false, false, false,
    // p-z { | } ~ DEL
    false, false, false, false, false, false, false, false, false, false, false, false, false, false, false, true,
];

/// DoCanonicalizeRef: "#" and the ref with the fragment percent-encode set escaped and non-ASCII as escaped
/// UTF-8; a ref that is there but empty keeps its `#`.
fn do_canonicalize_ref<C: CanonChar>(
    input: Option<&[C]>,
    output: &mut Vec<u8>,
    out_ref: &mut Component,
) {
    let Some(input) = input else {
        *out_ref = Component::default();
        return;
    };
    output.push(b'#');
    let begin = output.len();
    let mut i = 0;
    while i < input.len() {
        let current_char: u32 = input[i].into();
        if current_char < 0x80 {
            if SHOULD_ESCAPE_CHAR_IN_FRAGMENT[current_char as usize] {
                append_escaped_char(current_char, output);
            } else {
                output.push(current_char as u8);
            }
        } else {
            append_utf8_escaped_char(input, &mut i, output);
        }
        i += 1;
    }
    *out_ref = Component::create(begin, output.len() - begin);
}

/// CanonicalSchemeChar: the canonical form of a scheme character, 0 for one a scheme may not hold.
pub fn canonical_scheme_char(ch: u32) -> u8 {
    if ch >= 0x80 {
        return 0;
    }
    SCHEME_CANONICAL[ch as usize]
}

/// CanonicalizeScheme.
pub fn canonicalize_scheme<C: CanonChar>(
    input: Option<&[C]>,
    output: &mut Vec<u8>,
    out_scheme: &mut Component,
) -> bool {
    do_scheme(input, output, out_scheme)
}

/// CanonicalizeUserInfo.
pub fn canonicalize_user_info<C: CanonChar>(
    username: Option<&[C]>,
    password: Option<&[C]>,
    output: &mut Vec<u8>,
    out_username: &mut Component,
    out_password: &mut Component,
) -> bool {
    do_user_info(username, password, output, out_username, out_password)
}

/// CanonicalizePort.
pub fn canonicalize_port<C: CanonChar>(
    port_view: Option<&[C]>,
    default_port_for_scheme: i32,
    output: &mut Vec<u8>,
    out_port: &mut Component,
) -> bool {
    do_port(port_view, default_port_for_scheme, output, out_port)
}

/// CanonicalizeRef.
pub fn canonicalize_ref<C: CanonChar>(
    input: Option<&[C]>,
    output: &mut Vec<u8>,
    out_ref: &mut Component,
) {
    do_canonicalize_ref(input, output, out_ref);
}
