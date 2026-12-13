//! quiche/http2/hpack/hpack_encoder.cc at 0b2bc13f: encodes header lists as HPACK header blocks (RFC 7541), whole
//! or a bounded piece at a time. Pseudo-headers are emitted before regular headers (RFC 9113 §8.3 HTTP Control
//! Data), and a cookie is split into crumbs (RFC 9113 §8.2.3 Compressing the Cookie Header Field) unless that is
//! disabled.

use super::hpack_constants::{
    HEADER_TABLE_SIZE_UPDATE_OPCODE, INDEXED_OPCODE, LITERAL_INCREMENTAL_INDEX_OPCODE,
    LITERAL_NO_INDEX_OPCODE, PSEUDO_HEADER_PREFIX, STRING_LITERAL_HUFFMAN_ENCODED,
    STRING_LITERAL_IDENTITY_ENCODED,
};
use super::hpack_header_table::{HPACK_ENTRY_NOT_FOUND, HpackHeaderTable};
use super::hpack_output_stream::HpackOutputStream;
use super::huffman::hpack_huffman_encoder::{huffman_encode, huffman_size};
use crate::quiche::common::http::http_header_block::HttpHeaderBlock;

/// A header's name and value, as the encoder emits it.
pub type Representation<'a> = (&'a [u8], &'a [u8]);
pub type Representations<'a> = Vec<Representation<'a>>;

/// Told each name and value the encoder emits.
pub type HeaderListener = Box<dyn FnMut(&[u8], &[u8])>;

/// Answers whether a name and value found in neither table is inserted into the dynamic table.
pub type IndexingPolicy = Box<dyn FnMut(&[u8], &[u8]) -> bool>;

/// The default indexing policy. :authority is always present, rarely changes and is of moderate length, so it
/// is worth indexing; no other pseudo-header is.
fn default_policy(name: &[u8], _value: &[u8]) -> bool {
    match name.first() {
        None => false,
        Some(&PSEUDO_HEADER_PREFIX) => name == b":authority",
        Some(_) => true,
    }
}

fn is_pseudo_header(name: &[u8]) -> bool {
    name.first() == Some(&PSEUDO_HEADER_PREFIX)
}

/// The pseudo-headers, then the regular headers, each in order.
struct RepresentationIterator<'a> {
    pseudo_headers: std::vec::IntoIter<Representation<'a>>,
    regular_headers: std::vec::IntoIter<Representation<'a>>,
}

impl<'a> RepresentationIterator<'a> {
    fn new(pseudo_headers: Representations<'a>, regular_headers: Representations<'a>) -> Self {
        Self {
            pseudo_headers: pseudo_headers.into_iter(),
            regular_headers: regular_headers.into_iter(),
        }
    }

    fn has_next(&self) -> bool {
        self.pseudo_headers.len() != 0 || self.regular_headers.len() != 0
    }

    fn next(&mut self) -> Option<Representation<'a>> {
        self.pseudo_headers
            .next()
            .or_else(|| self.regular_headers.next())
    }
}

/// Encodes a header block a piece at a time.
pub trait ProgressiveEncoder {
    /// Whether more remains to encode.
    fn has_next(&self) -> bool;

    /// Encodes and returns up to `max_encoded_bytes` of the block. Called only while has_next.
    fn next(&mut self, max_encoded_bytes: usize) -> Vec<u8>;
}

pub struct HpackEncoder {
    header_table: HpackHeaderTable,
    output_stream: HpackOutputStream,
    table_size_upper_bound: usize,
    /// The smallest SETTINGS_HEADER_TABLE_SIZE applied since the last size update was emitted, below the bound
    /// then in force; usize::MAX when none.
    min_table_size_setting_received: usize,
    listener: HeaderListener,
    should_index: IndexingPolicy,
    enable_dynamic_table: bool,
    enable_huffman: bool,
    should_emit_table_size: bool,
    crumble_cookies: bool,
}

impl Default for HpackEncoder {
    fn default() -> Self {
        Self::new()
    }
}

impl HpackEncoder {
    pub fn new() -> Self {
        Self {
            header_table: HpackHeaderTable::new(),
            output_stream: HpackOutputStream::new(),
            table_size_upper_bound: usize::MAX,
            min_table_size_setting_received: usize::MAX,
            listener: Box::new(|_, _| {}),
            should_index: Box::new(default_policy),
            enable_dynamic_table: true,
            enable_huffman: true,
            should_emit_table_size: false,
            crumble_cookies: true,
        }
    }

    /// Encodes `header_set` as one header block.
    pub fn encode_header_block(&mut self, header_set: &HttpHeaderBlock) -> Vec<u8> {
        let mut iter = self.header_set_iterator(header_set);
        self.encode_representation_iterator(&mut iter)
    }

    /// An encoder of `header_set` a piece at a time.
    pub fn encode_header_set<'a>(
        &'a mut self,
        header_set: &'a HttpHeaderBlock,
    ) -> Box<dyn ProgressiveEncoder + 'a> {
        let header_it = self.header_set_iterator(header_set);
        Box::new(Encoderator::new(header_it, self))
    }

    /// An encoder of `representations` a piece at a time. A cookie is crumbled, or split at NUL when crumbling
    /// is disabled; no other value is split at NUL, which is the caller's to do if it wants it.
    pub fn encode_representations<'a>(
        &'a mut self,
        representations: &[Representation<'a>],
    ) -> Box<dyn ProgressiveEncoder + 'a> {
        let mut pseudo_headers = Representations::new();
        let mut regular_headers = Representations::new();
        for &header in representations {
            if header.0 == b"cookie" {
                if self.crumble_cookies {
                    cookie_to_crumbs(header, &mut regular_headers);
                } else {
                    decompose_representation(header, &mut regular_headers);
                }
            } else if is_pseudo_header(header.0) {
                pseudo_headers.push(header);
            } else {
                regular_headers.push(header);
            }
        }
        let header_it = RepresentationIterator::new(pseudo_headers, regular_headers);
        Box::new(Encoderator::new(header_it, self))
    }

    /// Bounds the dynamic table's size; the size used is the smaller of this and the peer's
    /// SETTINGS_HEADER_TABLE_SIZE. A bound of 0 disables the dynamic table.
    pub fn set_header_table_size_bound(&mut self, max_size: usize) {
        self.table_size_upper_bound = max_size;
        self.enable_dynamic_table = self.table_size_upper_bound != 0;

        let new_dynamic_table_size = self
            .table_size_upper_bound
            .min(self.header_table.settings_size_bound());
        if self.header_table.max_size() != new_dynamic_table_size {
            self.header_table.set_max_size(new_dynamic_table_size);
            self.should_emit_table_size = true;
        }
    }

    /// Applies a SETTINGS_HEADER_TABLE_SIZE the peer sent and this endpoint acknowledged (RFC 9113 §6.5.3
    /// Settings Synchronization). The next block starts with the size updates RFC 7541 §4.2 Maximum Table Size
    /// asks for. The setting is a SETTINGS frame's 32-bit value (RFC 9113 §6.5.1 SETTINGS Format), as
    /// HpackDecoder's is; quiche takes a size_t.
    pub fn apply_header_table_size_setting(&mut self, size_setting: u32) {
        let size_setting = size_setting as usize;
        if size_setting == self.header_table.settings_size_bound()
            && size_setting <= self.table_size_upper_bound
        {
            return;
        }
        if size_setting < self.header_table.settings_size_bound() {
            self.min_table_size_setting_received =
                size_setting.min(self.min_table_size_setting_received);
        }
        self.header_table
            .set_settings_header_table_size(size_setting);
        if size_setting > self.table_size_upper_bound {
            self.header_table.set_max_size(self.table_size_upper_bound);
        }
        self.should_emit_table_size = true;
    }

    /// The dynamic table's capacity: the last applied SETTINGS_HEADER_TABLE_SIZE.
    pub fn current_header_table_size_setting(&self) -> usize {
        self.header_table.settings_size_bound()
    }

    pub fn set_indexing_policy(&mut self, policy: IndexingPolicy) {
        self.should_index = policy;
    }

    pub fn set_header_listener(&mut self, listener: HeaderListener) {
        self.listener = listener;
    }

    pub fn disable_compression(&mut self) {
        self.enable_dynamic_table = false;
        self.enable_huffman = false;
    }

    pub fn disable_huffman(&mut self) {
        self.enable_huffman = false;
    }

    /// Sends each cookie as one field, since some HTTP/2 endpoints mishandle crumbs.
    pub fn disable_cookie_crumbling(&mut self) {
        self.crumble_cookies = false;
    }

    /// The dynamic table's size, with RFC 7541 §4.1 Calculating Table Size's 32 bytes per entry.
    pub fn get_dynamic_table_size(&self) -> usize {
        self.header_table.size()
    }

    /// `header_set`'s fields, each value fragment its own field, and each cookie crumbled unless that is
    /// disabled.
    fn header_set_iterator<'a>(
        &self,
        header_set: &'a HttpHeaderBlock,
    ) -> RepresentationIterator<'a> {
        let mut pseudo_headers = Representations::new();
        let mut regular_headers = Representations::new();
        header_set.for_each(|name, value| {
            if name == b"cookie" {
                if self.crumble_cookies {
                    cookie_to_crumbs((name, value), &mut regular_headers);
                } else {
                    regular_headers.push((name, value));
                }
            } else if is_pseudo_header(name) {
                pseudo_headers.push((name, value));
            } else {
                regular_headers.push((name, value));
            }
        });
        RepresentationIterator::new(pseudo_headers, regular_headers)
    }

    /// Encodes what `iter` yields as one header block.
    fn encode_representation_iterator(&mut self, iter: &mut RepresentationIterator<'_>) -> Vec<u8> {
        self.maybe_emit_table_size();
        while let Some(header) = iter.next() {
            self.encode_representation(header);
        }
        self.output_stream.take_string()
    }

    /// Emits one field: indexed when an entry matches it whole, else a literal, added to the dynamic table when
    /// the indexing policy says so.
    fn encode_representation(&mut self, header: Representation<'_>) {
        (self.listener)(header.0, header.1);
        if self.enable_dynamic_table {
            let index = self.header_table.get_by_name_and_value(header.0, header.1);
            if index != HPACK_ENTRY_NOT_FOUND {
                self.emit_index(index);
            } else if (self.should_index)(header.0, header.1) {
                self.emit_indexed_literal(header);
            } else {
                self.emit_non_indexed_literal(header);
            }
        } else {
            self.emit_non_indexed_literal(header);
        }
    }

    /// Appends a table index, a table size or a string length as an integer (RFC 7541 §5.1 Integer
    /// Representation) through the stream's 32-bit append, as quiche does. Each is below 2^32: a table size is
    /// at most a 32-bit setting, so an index is at most 61 plus a 32nd of it; and a name or value reaches the
    /// network process, which runs this encoder, inside one frame of at most host/net's MAX_PAYLOAD (2^30)
    /// bytes, its reader refusing a longer one.
    fn append_size(&mut self, n: usize) {
        let n = u32::try_from(n).expect("an HPACK index, table size or length is below 2^32");
        self.output_stream.append_uint32(n);
    }

    /// RFC 7541 §6.1 Indexed Header Field Representation.
    fn emit_index(&mut self, index: usize) {
        self.output_stream.append_prefix(INDEXED_OPCODE);
        self.append_size(index);
    }

    /// RFC 7541 §6.2.1 Literal Header Field with Incremental Indexing.
    fn emit_indexed_literal(&mut self, representation: Representation<'_>) {
        self.output_stream
            .append_prefix(LITERAL_INCREMENTAL_INDEX_OPCODE);
        self.emit_literal(representation);
        self.header_table
            .try_add_entry(representation.0, representation.1);
    }

    /// RFC 7541 §6.2.2 Literal Header Field without Indexing. The name is indexed only while the dynamic table
    /// is enabled.
    fn emit_non_indexed_literal(&mut self, representation: Representation<'_>) {
        self.output_stream.append_prefix(LITERAL_NO_INDEX_OPCODE);
        let name_index = self.header_table.get_by_name(representation.0);
        if self.enable_dynamic_table && name_index != HPACK_ENTRY_NOT_FOUND {
            self.append_size(name_index);
        } else {
            self.append_size(0);
            self.emit_string(representation.0);
        }
        self.emit_string(representation.1);
    }

    /// A literal's name, indexed where an entry has it, and its value.
    fn emit_literal(&mut self, representation: Representation<'_>) {
        let name_index = self.header_table.get_by_name(representation.0);
        if name_index != HPACK_ENTRY_NOT_FOUND {
            self.append_size(name_index);
        } else {
            self.append_size(0);
            self.emit_string(representation.0);
        }
        self.emit_string(representation.1);
    }

    /// RFC 7541 §5.2 String Literal Representation: Huffman-coded only when that is shorter.
    fn emit_string(&mut self, str: &[u8]) {
        let encoded_size = if self.enable_huffman {
            huffman_size(str)
        } else {
            str.len()
        };
        if encoded_size < str.len() {
            self.output_stream
                .append_prefix(STRING_LITERAL_HUFFMAN_ENCODED);
            self.append_size(encoded_size);
            huffman_encode(str, encoded_size, self.output_stream.mutable_string());
        } else {
            self.output_stream
                .append_prefix(STRING_LITERAL_IDENTITY_ENCODED);
            self.append_size(str.len());
            self.output_stream.append_bytes(str);
        }
    }

    /// Emits the size updates a changed table size owes (RFC 7541 §6.3 Dynamic Table Size Update): the smallest
    /// setting received since the last update when it is below the new size, so the peer evicts down to it, and
    /// then the new size.
    fn maybe_emit_table_size(&mut self) {
        if !self.should_emit_table_size {
            return;
        }
        let target_size = self
            .current_header_table_size_setting()
            .min(self.table_size_upper_bound);
        if self.min_table_size_setting_received < target_size {
            self.output_stream
                .append_prefix(HEADER_TABLE_SIZE_UPDATE_OPCODE);
            self.append_size(self.min_table_size_setting_received);
        }
        self.output_stream
            .append_prefix(HEADER_TABLE_SIZE_UPDATE_OPCODE);
        self.append_size(target_size);
        self.min_table_size_setting_received = usize::MAX;
        self.should_emit_table_size = false;
    }
}

/// Splits a cookie into its crumbs: whitespace is trimmed from both ends, the value is split at each ';', and one
/// space after a ';' is dropped.
fn cookie_to_crumbs<'a>(cookie: Representation<'a>, out: &mut Representations<'a>) {
    let is_space = |c: &u8| *c == b' ' || *c == b'\t';
    let value = cookie.1;
    let cookie_value = match value.iter().position(|c| !is_space(c)) {
        None => &value[..0],
        Some(first) => {
            let last = value
                .iter()
                .rposition(|c| !is_space(c))
                .expect("a value with a non-space byte has a last one");
            &value[first..=last]
        }
    };
    let mut pos = 0;
    loop {
        let Some(semicolon) = cookie_value[pos..].iter().position(|&c| c == b';') else {
            out.push((cookie.0, &cookie_value[pos..]));
            break;
        };
        let end = pos + semicolon;
        out.push((cookie.0, &cookie_value[pos..end]));
        pos = end + 1;
        if pos != cookie_value.len() && cookie_value[pos] == b' ' {
            pos += 1;
        }
    }
}

/// Splits a field's value at each NUL.
fn decompose_representation<'a>(header_field: Representation<'a>, out: &mut Representations<'a>) {
    out.extend(
        header_field
            .1
            .split(|&c| c == 0)
            .map(|piece| (header_field.0, piece)),
    );
}

/// A ProgressiveEncoder over one header list. Constructing it emits any size update owed.
struct Encoderator<'a> {
    encoder: &'a mut HpackEncoder,
    header_it: RepresentationIterator<'a>,
    has_next: bool,
}

impl<'a> Encoderator<'a> {
    fn new(header_it: RepresentationIterator<'a>, encoder: &'a mut HpackEncoder) -> Self {
        encoder.maybe_emit_table_size();
        Self {
            encoder,
            header_it,
            has_next: true,
        }
    }
}

impl ProgressiveEncoder for Encoderator<'_> {
    fn has_next(&self) -> bool {
        self.has_next
    }

    /// Encodes fields while the encoded bytes are at most `max_encoded_bytes`, so the last field may overrun; the
    /// overrun stays in the stream for the next call.
    fn next(&mut self, max_encoded_bytes: usize) -> Vec<u8> {
        debug_assert!(
            self.has_next,
            "Encoderator::next called with nothing left to encode"
        );
        while self.header_it.has_next() && self.encoder.output_stream.size() <= max_encoded_bytes {
            let header = self
                .header_it
                .next()
                .expect("has_next promised a representation");
            self.encoder.encode_representation(header);
        }
        self.has_next = self.encoder.output_stream.size() > max_encoded_bytes;
        self.encoder
            .output_stream
            .bounded_take_string(max_encoded_bytes)
    }
}

/// HpackEncoderPeer's reads and calls.
#[cfg(test)]
impl HpackEncoder {
    pub(crate) fn peer_dynamic_table_enabled(&self) -> bool {
        self.enable_dynamic_table
    }

    pub(crate) fn peer_huffman_enabled(&self) -> bool {
        self.enable_huffman
    }

    pub(crate) fn peer_table(&mut self) -> &mut HpackHeaderTable {
        &mut self.header_table
    }

    pub(crate) fn peer_emit_string(&mut self, str: &[u8]) {
        self.emit_string(str)
    }

    pub(crate) fn peer_take_string(&mut self) -> Vec<u8> {
        self.output_stream.take_string()
    }

    /// The crumbs of `cookie`.
    pub(crate) fn peer_cookie_to_crumbs(cookie: &[u8]) -> Vec<&[u8]> {
        let mut tmp = Representations::new();
        cookie_to_crumbs((b"", cookie), &mut tmp);
        tmp.into_iter().map(|(_, value)| value).collect()
    }

    /// The pieces of `value` between NULs.
    pub(crate) fn peer_decompose_representation(value: &[u8]) -> Vec<&[u8]> {
        let mut tmp = Representations::new();
        decompose_representation((b"foobar", value), &mut tmp);
        tmp.into_iter().map(|(_, value)| value).collect()
    }
}
