//! quiche/http2/core/spdy_alt_svc_wire_format.cc at 0b2bc13f: parses and serializes the Alt-Svc field value
//! (RFC 7838 §3 The Alt-Svc HTTP Header Field), which the HTTP/1.1 header field and the HTTP/2 ALTSVC frame
//! (RFC 7838 §4 The ALTSVC HTTP/2 Frame) carry alike. Values are bytes: a protocol id is percent-decoded from
//! any octets, and a host is the quoted bytes between the escapes.

/// The versions an alternative service names: QUIC version tags for "hq", else the "v" parameter's integers.
pub type VersionVector = Vec<u32>;

/// The freshness an alternative service has without an "ma" parameter (RFC 7838 §3.1 Caching Alt-Svc Header
/// Field Values): 24 hours.
const DEFAULT_MAX_AGE_SECONDS: u32 = 86400;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AlternativeService {
    pub protocol_id: Vec<u8>,
    pub host: Vec<u8>,
    /// 0, the default, is not a valid port.
    pub port: u16,
    pub max_age_seconds: u32,
    /// Empty, the default, leaves the version unspecified.
    pub version: VersionVector,
}

impl Default for AlternativeService {
    fn default() -> Self {
        Self {
            protocol_id: Vec::new(),
            host: Vec::new(),
            port: 0,
            max_age_seconds: DEFAULT_MAX_AGE_SECONDS,
            version: VersionVector::new(),
        }
    }
}

impl AlternativeService {
    pub fn new(
        protocol_id: &[u8],
        host: &[u8],
        port: u16,
        max_age_seconds: u32,
        version: VersionVector,
    ) -> Self {
        Self {
            protocol_id: protocol_id.to_vec(),
            host: host.to_vec(),
            port,
            max_age_seconds,
            version,
        }
    }
}

/// An empty vector clears the origin's alternative services. Its wire form is "clear", since an empty value is
/// invalid.
pub type AlternativeServiceVector = Vec<AlternativeService>;

pub struct SpdyAltSvcWireFormat;

impl SpdyAltSvcWireFormat {
    /// The alternative services `value` lists, or None when it is not a valid Alt-Svc value. quiche reports a
    /// failure through its bool alone, and no caller reads the vector after one.
    pub fn parse_header_field_value(value: &[u8]) -> Option<AlternativeServiceVector> {
        // The grammar has no empty value.
        if value.is_empty() {
            return None;
        }
        let mut altsvc_vector = AlternativeServiceVector::new();
        if value == b"clear" {
            return Some(altsvc_vector);
        }
        let end = value.len();
        let mut c = 0;
        while c != end {
            // Parse protocol-id.
            let percent_encoded_protocol_id_end = find(value, c, end, b'=');
            if percent_encoded_protocol_id_end == c {
                return None;
            }
            let protocol_id = percent_decode(&value[c..percent_encoded_protocol_id_end])?;
            // The IETF format advertises QUIC versions as hex tags: hq=":443";quic=51303338;quic=51303334.
            let is_ietf_format_quic = protocol_id == b"hq";
            c = percent_encoded_protocol_id_end;
            if c == end {
                return None;
            }
            // Parse alt-authority.
            debug_assert_eq!(value[c], b'=');
            c += 1;
            if c == end || value[c] != b'"' {
                return None;
            }
            c += 1;
            let alt_authority_begin = c;
            while c != end && value[c] != b'"' {
                // A backslash escapes the byte after it.
                if value[c] == b'\\' {
                    c += 1;
                    if c == end {
                        return None;
                    }
                }
                c += 1;
            }
            if c == alt_authority_begin || c == end {
                return None;
            }
            debug_assert_eq!(value[c], b'"');
            let (host, port) = parse_alt_authority(&value[alt_authority_begin..c])?;
            c += 1;
            // Parse parameters.
            let mut max_age_seconds = DEFAULT_MAX_AGE_SECONDS;
            let mut version = VersionVector::new();
            let mut parameters_end = find(value, c, end, b',');
            while c != parameters_end {
                skip_white_space(value, &mut c, parameters_end);
                if c == parameters_end {
                    break;
                }
                if value[c] != b';' {
                    return None;
                }
                c += 1;
                skip_white_space(value, &mut c, parameters_end);
                if c == parameters_end {
                    break;
                }
                let mut parameter_name = Vec::new();
                while c != parameters_end && !matches!(value[c], b'=' | b' ' | b'\t') {
                    parameter_name.push(value[c].to_ascii_lowercase());
                    c += 1;
                }
                skip_white_space(value, &mut c, parameters_end);
                if c == parameters_end || value[c] != b'=' {
                    return None;
                }
                c += 1;
                skip_white_space(value, &mut c, parameters_end);
                let parameter_value_begin = c;
                while c != parameters_end && !matches!(value[c], b';' | b' ' | b'\t') {
                    c += 1;
                }
                if c == parameter_value_begin {
                    return None;
                }
                if parameter_name == b"ma" {
                    max_age_seconds = parse_positive_integer32(&value[parameter_value_begin..c])?;
                } else if !is_ietf_format_quic && parameter_name == b"v" {
                    // A quoted, comma-separated list of positive integers. Its commas do not separate
                    // alternatives, so the value runs to the closing quote and the parameters end after it.
                    if value[parameter_value_begin] != b'"' {
                        return None;
                    }
                    c = find(value, parameter_value_begin + 1, end, b'"');
                    if c == end {
                        return None;
                    }
                    c += 1;
                    parameters_end = find(value, c, end, b',');
                    let mut v_begin = parameter_value_begin + 1;
                    while v_begin < c {
                        let mut v_end = v_begin;
                        while v_end < c - 1 && value[v_end] != b',' {
                            v_end += 1;
                        }
                        let v = parse_positive_integer16(&value[v_begin..v_end])?;
                        version.push(u32::from(v));
                        v_begin = v_end + 1;
                        if v_begin == c - 1 {
                            // The list ends in a comma.
                            return None;
                        }
                    }
                } else if is_ietf_format_quic && parameter_name == b"quic" {
                    // The hex encoding of a QUIC version tag, with no "0x" and no leading zero: quic=51303338
                    // is stored as 0x51303338.
                    if value[parameter_value_begin] == b'0' {
                        return None;
                    }
                    let quic_version = hex_decode_to_uint32(&value[parameter_value_begin..c])?;
                    if quic_version == 0 {
                        return None;
                    }
                    version.push(quic_version);
                }
            }
            altsvc_vector.push(AlternativeService {
                protocol_id,
                host,
                port,
                max_age_seconds,
                version,
            });
            while c != end && matches!(value[c], b' ' | b'\t' | b',') {
                c += 1;
            }
        }
        Some(altsvc_vector)
    }

    /// `altsvc_vector` as an Alt-Svc value, each protocol id escaped as RFC 7838 §3 requires: an octet that is
    /// not a token character, and '%', percent-encoded with uppercase hex digits.
    pub fn serialize_header_field_value(altsvc_vector: &[AlternativeService]) -> Vec<u8> {
        if altsvc_vector.is_empty() {
            return b"clear".to_vec();
        }
        const NIBBLE_TO_HEX: &[u8; 16] = b"0123456789ABCDEF";
        let mut value = Vec::new();
        for altsvc in altsvc_vector {
            if !value.is_empty() {
                value.push(b',');
            }
            let is_ietf_format_quic = altsvc.protocol_id == b"hq";
            for &c in &altsvc.protocol_id {
                if c.is_ascii_alphanumeric() || b"!#$&'*+-.^_`|~".contains(&c) {
                    value.push(c);
                } else {
                    // An octet of 0x80 and above is escaped by its unsigned value; quiche's
                    // `value.push_back(kNibbleToHex[c >> 4])` (spdy_alt_svc_wire_format.cc:255) shifts a signed
                    // char there and reads before the table.
                    value.extend_from_slice(&[
                        b'%',
                        NIBBLE_TO_HEX[usize::from(c >> 4)],
                        NIBBLE_TO_HEX[usize::from(c & 0x0f)],
                    ]);
                }
            }
            value.extend_from_slice(b"=\"");
            for &c in &altsvc.host {
                if c == b'"' || c == b'\\' {
                    value.push(b'\\');
                }
                value.push(c);
            }
            value.extend_from_slice(format!(":{}\"", altsvc.port).as_bytes());
            if altsvc.max_age_seconds != DEFAULT_MAX_AGE_SECONDS {
                value.extend_from_slice(format!("; ma={}", altsvc.max_age_seconds).as_bytes());
            }
            if !altsvc.version.is_empty() {
                if is_ietf_format_quic {
                    for quic_version in &altsvc.version {
                        value.extend_from_slice(format!("; quic={quic_version:x}").as_bytes());
                    }
                } else {
                    let versions: Vec<String> = altsvc.version.iter().map(u32::to_string).collect();
                    value.extend_from_slice(format!("; v=\"{}\"", versions.join(",")).as_bytes());
                }
            }
        }
        value
    }
}

/// The index of the first `byte` in `value[c..end]`, or `end`.
fn find(value: &[u8], c: usize, end: usize, byte: u8) -> usize {
    value[c..end]
        .iter()
        .position(|&b| b == byte)
        .map_or(end, |at| c + at)
}

/// Moves `c` over spaces and tabs, stopping at `end`.
fn skip_white_space(value: &[u8], c: &mut usize, end: usize) {
    while *c != end && matches!(value[*c], b' ' | b'\t') {
        *c += 1;
    }
}

/// `s` with each %XX replaced by its octet, or None when a '%' is not followed by two hex digits.
fn percent_decode(s: &[u8]) -> Option<Vec<u8>> {
    let mut output = Vec::with_capacity(s.len());
    let mut c = 0;
    while c != s.len() {
        if s[c] != b'%' {
            output.push(s[c]);
            c += 1;
            continue;
        }
        c += 1;
        if c == s.len() || !s[c].is_ascii_hexdigit() {
            return None;
        }
        let mut decoded = hex_digit_to_int(s[c]) << 4;
        c += 1;
        if c == s.len() || !s[c].is_ascii_hexdigit() {
            return None;
        }
        decoded += hex_digit_to_int(s[c]);
        output.push(decoded);
        c += 1;
    }
    Some(output)
}

/// The host and port of an alt-authority, `[ uri-host ] ":" port`, given without its quotes and with its
/// escapes in place. A bracketed host (an IP literal) is kept with its brackets and its bytes as they are.
fn parse_alt_authority(s: &[u8]) -> Option<(Vec<u8>, u16)> {
    let end = s.len();
    if end == 0 {
        return None;
    }
    let mut host = Vec::new();
    let mut c = 0;
    if s[c] == b'[' {
        while c != end && s[c] != b']' {
            // A quote ends the authority before its mandatory port.
            if s[c] == b'"' {
                return None;
            }
            host.push(s[c]);
            c += 1;
        }
        if c == end {
            return None;
        }
        debug_assert_eq!(s[c], b']');
        host.push(s[c]);
        c += 1;
    } else {
        while c != end && s[c] != b':' {
            if s[c] == b'"' {
                return None;
            }
            if s[c] == b'\\' {
                c += 1;
                if c == end {
                    return None;
                }
            }
            host.push(s[c]);
            c += 1;
        }
    }
    if c == end || s[c] != b':' {
        return None;
    }
    c += 1;
    let port = parse_positive_integer16(&s[c..])?;
    Some((host, port))
}

/// The positive decimal integer `s` spells, or None when `s` holds anything but digits, is zero or exceeds
/// `max`.
fn parse_positive_integer(s: &[u8], max: u32) -> Option<u32> {
    let mut value: u32 = 0;
    for &c in s {
        if !c.is_ascii_digit() {
            return None;
        }
        value = value.checked_mul(10)?.checked_add(u32::from(c - b'0'))?;
        if value > max {
            return None;
        }
    }
    (value > 0).then_some(value)
}

fn parse_positive_integer16(s: &[u8]) -> Option<u16> {
    parse_positive_integer(s, u32::from(u16::MAX)).map(|value| value as u16)
}

fn parse_positive_integer32(s: &[u8]) -> Option<u32> {
    parse_positive_integer(s, u32::MAX)
}

/// The value of the hex digit `c`, either case.
fn hex_digit_to_int(c: u8) -> u8 {
    debug_assert!(c.is_ascii_hexdigit(), "{c:#04x} is not a hex digit");
    match c {
        b'0'..=b'9' => c - b'0',
        b'A'..=b'F' => c - b'A' + 10,
        b'a'..=b'f' => c - b'a' + 10,
        _ => 0,
    }
}

/// The number the hex digits `data` spell, with no "0x" prefix, or None when `data` is empty, longer than 8
/// digits or holds a byte that is not a hex digit.
fn hex_decode_to_uint32(data: &[u8]) -> Option<u32> {
    if data.is_empty() || data.len() > 8 {
        return None;
    }
    let mut value: u32 = 0;
    for &c in data {
        if !c.is_ascii_hexdigit() {
            return None;
        }
        value = (value << 4) + u32::from(hex_digit_to_int(c));
    }
    Some(value)
}

/// SpdyAltSvcWireFormatPeer's calls into the private helpers, over the byte offsets the iterators stand for.
#[cfg(test)]
impl SpdyAltSvcWireFormat {
    pub(crate) fn peer_skip_white_space(value: &[u8], c: &mut usize, end: usize) {
        skip_white_space(value, c, end)
    }

    pub(crate) fn peer_percent_decode(s: &[u8]) -> Option<Vec<u8>> {
        percent_decode(s)
    }

    pub(crate) fn peer_parse_alt_authority(s: &[u8]) -> Option<(Vec<u8>, u16)> {
        parse_alt_authority(s)
    }

    pub(crate) fn peer_parse_positive_integer16(s: &[u8]) -> Option<u16> {
        parse_positive_integer16(s)
    }

    pub(crate) fn peer_parse_positive_integer32(s: &[u8]) -> Option<u32> {
        parse_positive_integer32(s)
    }

    pub(crate) fn peer_hex_digit_to_int(c: u8) -> u8 {
        hex_digit_to_int(c)
    }

    pub(crate) fn peer_hex_decode_to_uint32(data: &[u8]) -> Option<u32> {
        hex_decode_to_uint32(data)
    }
}
