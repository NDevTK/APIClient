//! Chromium url/url_canon_host.cc at 155.0.8059.84: the host canonicalizer (URL Standard §3.5 Host parsing),
//! for special, file and non-special (opaque host) URLs, over 8-bit (UTF-8) and 16-bit (UTF-16) input.

use super::url_canon_internal::{
    CanonChar, append_escaped_char, append_invalid_narrow_string, append_utf8_escaped_char,
    convert_utf8_to_utf16, convert_utf16_to_utf8, decode_escaped,
    is_in_c0_control_percent_encode_set,
};
use super::url_canon_ip::{
    CanonHostInfo, Family, canonicalize_ip_address, canonicalize_ipv6_address,
};
use super::url_features::UrlFeatures;
use super::url_idna::idn_to_ascii;

/// CanonMode: which of the URL Standard's host parsers runs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CanonMode {
    SpecialUrl,
    NonSpecialUrl,
    FileUrl,
}

/// kEsc: a character valid in a host that is written percent-escaped.
const ESC: u8 = 0xff;

/// kHostCharLookup: the canonical form of each ASCII character in a special host, 0 for one that is invalid and
/// ESC for one written escaped. Space and `*` are escaped where the URL Standard refuses them (crbug.com/1416013).
#[rustfmt::skip]
const HOST_CHAR_LOOKUP: [u8; 0x80] = [
    0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
    0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
    ESC, b'!', b'"', 0, b'$', 0, b'&', b'\'', b'(', b')', ESC, b'+', b',', b'-', b'.', 0,
    b'0', b'1', b'2', b'3', b'4', b'5', b'6', b'7', b'8', b'9', b':', b';', 0, b'=', 0, 0,
    0, b'a', b'b', b'c', b'd', b'e', b'f', b'g', b'h', b'i', b'j', b'k', b'l', b'm', b'n', b'o',
    b'p', b'q', b'r', b's', b't', b'u', b'v', b'w', b'x', b'y', b'z', b'[', 0, b']', 0, b'_',
    b'`', b'a', b'b', b'c', b'd', b'e', b'f', b'g', b'h', b'i', b'j', b'k', b'l', b'm', b'n', b'o',
    b'p', b'q', b'r', b's', b't', b'u', b'v', b'w', b'x', b'y', b'z', b'{', 0, b'}', b'~', 0,
];

/// IsForbiddenHostCodePoint (URL Standard §3.1 Host representation, forbidden host code point). It takes a
/// uint8_t, so a 16-bit caller's unit is narrowed to its low byte, as the C++ call narrows it.
fn is_forbidden_host_code_point(ch: u8) -> bool {
    matches!(
        ch,
        0x00 | 0x09
            | 0x0A
            | 0x0D
            | b' '
            | b'#'
            | b'/'
            | b':'
            | b'<'
            | b'>'
            | b'?'
            | b'@'
            | b'['
            | b'\\'
            | b']'
            | b'^'
            | b'|'
    )
}

/// kMaxHostLength: RFC 1034's longest FQDN.
const MAX_HOST_LENGTH: usize = 253;

/// kMaxHostBufferLength: the longest escaped host, in UTF-16 units, handed to IDN; UTS 46 mapping can shrink a
/// longer one below MAX_HOST_LENGTH.
const MAX_HOST_BUFFER_LENGTH: usize = MAX_HOST_LENGTH * 5;

/// ScanHostname: whether `host` holds a non-ASCII unit, and whether it holds a `%`.
fn scan_hostname<C: CanonChar>(host: &[C]) -> (bool, bool) {
    let mut has_non_ascii = false;
    let mut has_escaped = false;
    for &ch in host {
        let ch = ch.into();
        if ch >= 0x80 {
            has_non_ascii = true;
        } else if ch == u32::from(b'%') {
            has_escaped = true;
        }
    }
    (has_non_ascii, has_escaped)
}

/// DoSimpleHost: `host` unescaped, lower-cased and checked against HOST_CHAR_LOOKUP into `output`, non-ASCII
/// units passed through and reported in `has_non_ascii`. False when the host cannot be valid; an invalid
/// character or escape is written escaped so the output still reads reasonably.
fn do_simple_host<I: CanonChar, O: CanonChar>(
    host: &[I],
    output: &mut Vec<O>,
    has_non_ascii: &mut bool,
    canon_mode: CanonMode,
    features: UrlFeatures,
) -> bool {
    *has_non_ascii = false;
    let mut success = true;
    let mut i = 0;
    while i < host.len() {
        let mut source: u32 = host[i].into();
        if source == u32::from(b'%') {
            match decode_escaped(host, &mut i) {
                Some(unescaped) => source = u32::from(unescaped),
                None => {
                    append_escaped_char(u32::from(b'%'), output);
                    success = false;
                    i += 1;
                    continue;
                }
            }
        }
        if source < 0x80 {
            let replacement = HOST_CHAR_LOOKUP[source as usize];
            if replacement == 0 {
                append_escaped_char(source, output);
                success = false;
            } else if replacement == ESC {
                append_escaped_char(source, output);
                if source == u32::from(b' ')
                    && features.disallow_space_character_in_url_host_parsing
                    && canon_mode != CanonMode::FileUrl
                {
                    success = false;
                }
            } else {
                output.push(O::from_u32_truncating(u32::from(replacement)));
            }
        } else {
            // A wide unit written to narrow output keeps its low byte; DoIdnHost discards such output.
            output.push(O::from_u32_truncating(source));
            *has_non_ascii = true;
        }
        i += 1;
    }
    success
}

/// DoIdnHost: `host` escaped, converted by IDNToASCII, and checked again as a simple host into `output`.
fn do_idn_host(
    host: &[u16],
    output: &mut Vec<u8>,
    canon_mode: CanonMode,
    features: UrlFeatures,
) -> bool {
    let original_output_len = output.len();
    // Escaping comes first: Punycode cannot be escaped once it is made.
    let mut url_escaped_host: Vec<u16> = Vec::new();
    let mut has_non_ascii = false;
    do_simple_host(
        host,
        &mut url_escaped_host,
        &mut has_non_ascii,
        canon_mode,
        features,
    );
    if url_escaped_host.len() > MAX_HOST_BUFFER_LENGTH {
        append_invalid_narrow_string(host, output);
        return false;
    }
    let mut wide_output: Vec<u16> = Vec::new();
    if !idn_to_ascii(&url_escaped_host, &mut wide_output) {
        append_invalid_narrow_string(host, output);
        return false;
    }
    // A second pass unescapes what mapping produced: a fullwidth `%` maps to an ASCII one.
    let success = do_simple_host(
        &wide_output,
        output,
        &mut has_non_ascii,
        canon_mode,
        features,
    );
    if has_non_ascii {
        output.truncate(original_output_len);
        append_invalid_narrow_string(&wide_output, output);
        return false;
    }
    success
}

/// DoComplexHost over UTF-8: `host` unescaped (when `has_escaped`), then, if non-ASCII remains, converted to
/// UTF-16 for DoIdnHost. The unescaped form is written to `output` first and replaced if IDN runs.
fn do_complex_host_utf8(
    host: &[u8],
    mut has_non_ascii: bool,
    has_escaped: bool,
    output: &mut Vec<u8>,
    canon_mode: CanonMode,
    features: UrlFeatures,
) -> bool {
    let begin_length = output.len();
    let mut are_all_escaped_valid = true;
    let utf8_source: Vec<u8> = if has_escaped {
        if !do_simple_host(host, output, &mut has_non_ascii, canon_mode, features) {
            are_all_escaped_valid = false;
        }
        if !has_non_ascii {
            return are_all_escaped_valid;
        }
        output[begin_length..].to_vec()
    } else {
        host.to_vec()
    };
    let mut utf16: Vec<u16> = Vec::new();
    if !convert_utf8_to_utf16(&utf8_source, &mut utf16) {
        output.truncate(begin_length);
        append_invalid_narrow_string(&utf8_source, output);
        return false;
    }
    output.truncate(begin_length);
    do_idn_host(&utf16, output, canon_mode, features) && are_all_escaped_valid
}

/// DoComplexHost over UTF-16: escapes are UTF-8, so escaped input goes through the UTF-8 path; otherwise the
/// input goes to IDN as it is.
fn do_complex_host_utf16(
    host: &[u16],
    has_non_ascii: bool,
    has_escaped: bool,
    output: &mut Vec<u8>,
    canon_mode: CanonMode,
    features: UrlFeatures,
) -> bool {
    if has_escaped {
        let mut utf8: Vec<u8> = Vec::new();
        if !convert_utf16_to_utf8(host, &mut utf8) {
            append_invalid_narrow_string(host, output);
            return false;
        }
        return do_complex_host_utf8(
            &utf8,
            has_non_ascii,
            has_escaped,
            output,
            canon_mode,
            features,
        );
    }
    do_idn_host(host, output, canon_mode, features)
}

/// The input widths the host canonicalizer takes, each with its DoComplexHost overload.
pub trait HostChar: CanonChar {
    fn do_complex_host(
        host: &[Self],
        has_non_ascii: bool,
        has_escaped: bool,
        output: &mut Vec<u8>,
        canon_mode: CanonMode,
        features: UrlFeatures,
    ) -> bool;
}

impl HostChar for u8 {
    fn do_complex_host(
        host: &[Self],
        has_non_ascii: bool,
        has_escaped: bool,
        output: &mut Vec<u8>,
        canon_mode: CanonMode,
        features: UrlFeatures,
    ) -> bool {
        do_complex_host_utf8(
            host,
            has_non_ascii,
            has_escaped,
            output,
            canon_mode,
            features,
        )
    }
}

impl HostChar for u16 {
    fn do_complex_host(
        host: &[Self],
        has_non_ascii: bool,
        has_escaped: bool,
        output: &mut Vec<u8>,
        canon_mode: CanonMode,
        features: UrlFeatures,
    ) -> bool {
        do_complex_host_utf16(
            host,
            has_non_ascii,
            has_escaped,
            output,
            canon_mode,
            features,
        )
    }
}

/// DoHostSubstring: `host` canonicalized as a special host name into `output`, with no IP address recognition.
fn do_host_substring<C: HostChar>(
    host: &[C],
    output: &mut Vec<u8>,
    canon_mode: CanonMode,
    features: UrlFeatures,
) -> bool {
    let (has_non_ascii, has_escaped) = scan_hostname(host);
    if has_non_ascii || has_escaped {
        return C::do_complex_host(
            host,
            has_non_ascii,
            has_escaped,
            output,
            canon_mode,
            features,
        );
    }
    let mut has_non_ascii = false;
    let success = do_simple_host(host, output, &mut has_non_ascii, canon_mode, features);
    debug_assert!(
        !has_non_ascii,
        "ScanHostname found only ASCII, so DoSimpleHost wrote only ASCII"
    );
    success
}

/// DoOpaqueHost: URL Standard §3.5 Host parsing's opaque-host parser. A forbidden host code point other than
/// `[`, `:` and `]` (which IPv6 recognition judges) fails; the C0 control percent-encode set is escaped as
/// UTF-8. An invalid escape is not a failure (step 3 is only a validation error).
fn do_opaque_host<C: CanonChar>(host: &[C], output: &mut Vec<u8>) -> bool {
    let mut i = 0;
    while i < host.len() {
        let ch: u32 = host[i].into();
        if ch != u32::from(b'[')
            && ch != u32::from(b']')
            && ch != u32::from(b':')
            && is_forbidden_host_code_point(ch as u8)
        {
            return false;
        }
        if is_in_c0_control_percent_encode_set(host[i]) {
            append_utf8_escaped_char(host, &mut i, output);
        } else {
            output.push(ch as u8);
        }
        i += 1;
    }
    true
}

/// DoHost: the host `spec[host]` canonicalized into `output`, with `host_info` stating its family and where
/// its canonical form is. `host` is None for an invalid component; an empty one at offset 0 is also treated as
/// invalid, and an empty one elsewhere is the valid empty host of a non-special URL.
pub fn do_host<C: HostChar>(
    spec: &[C],
    host: Option<(usize, usize)>,
    output: &mut Vec<u8>,
    host_info: &mut CanonHostInfo,
    canon_mode: CanonMode,
    features: UrlFeatures,
) {
    let output_begin = output.len();
    let (begin, len) = match host {
        Some((begin, len)) if len > 0 => (begin, len),
        _ => {
            host_info.family = Family::Neutral;
            host_info.out_host = match host {
                Some((begin, 0)) if begin != 0 => Some((output_begin, 0)),
                _ => None,
            };
            return;
        }
    };
    let host_view = &spec[begin..begin + len];
    let success = match canon_mode {
        CanonMode::SpecialUrl | CanonMode::FileUrl => {
            do_host_substring(host_view, output, canon_mode, features)
        }
        CanonMode::NonSpecialUrl => do_opaque_host(host_view, output),
    };
    if success {
        let mut canon_ip: Vec<u8> = Vec::new();
        let output_view = &output[output_begin..];
        match canon_mode {
            CanonMode::SpecialUrl | CanonMode::FileUrl => {
                canonicalize_ip_address(output_view, &mut canon_ip, host_info);
            }
            // Non-special URLs recognize only IPv6.
            CanonMode::NonSpecialUrl => {
                canonicalize_ipv6_address(output_view, &mut canon_ip, host_info);
            }
        }
        if host_info.is_ip_address() {
            output.truncate(output_begin);
            output.extend_from_slice(&canon_ip);
        }
    } else {
        host_info.family = Family::Broken;
    }
    host_info.out_host = Some((output_begin, output.len() - output_begin));
}

/// CanonicalizeSpecialHostVerbose (also CanonicalizeHostVerbose).
pub fn canonicalize_special_host_verbose<C: HostChar>(
    spec: &[C],
    host: Option<(usize, usize)>,
    output: &mut Vec<u8>,
    host_info: &mut CanonHostInfo,
) {
    do_host(
        spec,
        host,
        output,
        host_info,
        CanonMode::SpecialUrl,
        UrlFeatures::default(),
    );
}

/// CanonicalizeFileHostVerbose.
pub fn canonicalize_file_host_verbose<C: HostChar>(
    spec: &[C],
    host: Option<(usize, usize)>,
    output: &mut Vec<u8>,
    host_info: &mut CanonHostInfo,
) {
    do_host(
        spec,
        host,
        output,
        host_info,
        CanonMode::FileUrl,
        UrlFeatures::default(),
    );
}

/// CanonicalizeNonSpecialHostVerbose.
pub fn canonicalize_non_special_host_verbose<C: HostChar>(
    spec: &[C],
    host: Option<(usize, usize)>,
    output: &mut Vec<u8>,
    host_info: &mut CanonHostInfo,
) {
    do_host(
        spec,
        host,
        output,
        host_info,
        CanonMode::NonSpecialUrl,
        UrlFeatures::default(),
    );
}

/// CanonicalizeSpecialHost (also CanonicalizeHost): the canonical host's range in `out_host`, and false when the
/// host is broken.
pub fn canonicalize_special_host<C: HostChar>(
    spec: &[C],
    host: Option<(usize, usize)>,
    output: &mut Vec<u8>,
    out_host: &mut Option<(usize, usize)>,
) -> bool {
    let mut host_info = CanonHostInfo::default();
    canonicalize_special_host_verbose(spec, host, output, &mut host_info);
    *out_host = host_info.out_host;
    host_info.family != Family::Broken
}

/// CanonicalizeFileHost.
pub fn canonicalize_file_host<C: HostChar>(
    spec: &[C],
    host: Option<(usize, usize)>,
    output: &mut Vec<u8>,
    out_host: &mut Option<(usize, usize)>,
) -> bool {
    let mut host_info = CanonHostInfo::default();
    canonicalize_file_host_verbose(spec, host, output, &mut host_info);
    *out_host = host_info.out_host;
    host_info.family != Family::Broken
}

/// CanonicalizeNonSpecialHost.
pub fn canonicalize_non_special_host<C: HostChar>(
    spec: &[C],
    host: Option<(usize, usize)>,
    output: &mut Vec<u8>,
    out_host: &mut Option<(usize, usize)>,
) -> bool {
    let mut host_info = CanonHostInfo::default();
    canonicalize_non_special_host_verbose(spec, host, output, &mut host_info);
    *out_host = host_info.out_host;
    host_info.family != Family::Broken
}

/// CanonicalizeHostSubstring: `host_view` as a special host name, with no IP address recognition.
pub fn canonicalize_host_substring<C: HostChar>(host_view: &[C], output: &mut Vec<u8>) -> bool {
    do_host_substring(
        host_view,
        output,
        CanonMode::SpecialUrl,
        UrlFeatures::default(),
    )
}
