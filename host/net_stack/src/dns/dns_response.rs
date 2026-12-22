//! net/dns/dns_response.cc at 159.0.8154.112: a response message (RFC 1035 §4.1 Format), DnsRecordParser over its
//! resource records (RFC 1035 §4.1.3 Resource record format) and their compressed names (RFC 1035 §4.1.4
//! Message compression), and the writer that builds a response from records.

use std::borrow::Cow;

use super::dns_names_util::{dotted_name_to_network, network_to_dotted_name};
use super::dns_query::{DnsQuery, PaddingStrategy};
use super::public::dns_protocol;
use super::record_rdata::has_valid_size;

/// The RCODE bits of the header's flags.
const RCODE_MASK: u16 = 0xf;

/// DnsResourceRecord: one resource record, its name dotted. `rdata` borrows the packet a parser read it from,
/// or owns bytes set by `set_owned_rdata`; only an owned record is written.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DnsResourceRecord<'a> {
    pub name: Vec<u8>,
    pub type_: u16,
    pub klass: u16,
    pub ttl: u32,
    pub rdata: Cow<'a, [u8]>,
}

impl Default for DnsResourceRecord<'_> {
    fn default() -> Self {
        Self {
            name: Vec::new(),
            type_: 0,
            klass: 0,
            ttl: 0,
            rdata: Cow::Owned(Vec::new()),
        }
    }
}

impl DnsResourceRecord<'_> {
    /// SetOwnedRdata: the record owns a copy of `value`, which is not empty.
    pub fn set_owned_rdata(&mut self, value: &[u8]) {
        debug_assert!(!value.is_empty(), "a record owns empty RDATA");
        self.rdata = Cow::Owned(value.to_vec());
    }

    /// Whether the RDATA is the record's own rather than a parsed packet's.
    pub fn owns_rdata(&self) -> bool {
        matches!(self.rdata, Cow::Owned(_))
    }

    /// CalculateRecordSize: the record's size on the wire. An OPT record's name is the root; any other name is
    /// written from its dotted form, one octet longer than the name with its final dot, two without.
    pub fn calculate_record_size(&self) -> usize {
        let name_size = if self.type_ == dns_protocol::TYPE_OPT {
            assert!(
                self.name.is_empty(),
                "an OPT record is named {:?}",
                self.name
            );
            1
        } else {
            let last = *self
                .name
                .last()
                .expect("a record other than OPT has a name");
            self.name.len() + if last == b'.' { 1 } else { 2 }
        };
        name_size
            + dns_protocol::RESOURCE_RECORD_SIZE_IN_BYTES_WITHOUT_NAME_AND_RDATA
            + self.rdata.len()
    }
}

/// DnsRecordParser: reads the records of a packet from an offset, at most `num_records` of them. The default
/// parser has no packet and is invalid.
#[derive(Clone, Copy, Debug, Default)]
pub struct DnsRecordParser<'a> {
    packet: &'a [u8],
    num_records: usize,
    num_records_parsed: usize,
    cur: usize,
}

impl<'a> DnsRecordParser<'a> {
    /// A parser over `packet` from `offset`, which is at most its size.
    pub fn new(packet: &'a [u8], offset: usize, num_records: usize) -> Self {
        assert!(
            offset <= packet.len(),
            "offset {offset} past a packet of {}",
            packet.len()
        );
        Self {
            packet,
            num_records,
            num_records_parsed: 0,
            cur: offset,
        }
    }

    pub fn is_valid(&self) -> bool {
        !self.packet.is_empty()
    }

    pub fn at_end(&self) -> bool {
        self.cur == self.packet.len()
    }

    pub fn get_offset(&self) -> usize {
        self.cur
    }

    /// The offset in the packet at which `pos` starts. `pos` is a subslice of the packet, possibly empty at its
    /// end.
    fn offset_of(&self, pos: &[u8]) -> usize {
        let start = self.packet.as_ptr() as usize;
        let at = pos.as_ptr() as usize;
        assert!(
            start <= at && at <= start + self.packet.len(),
            "a name read from outside the parser's packet"
        );
        let offset = at - start;
        assert!(offset + pos.len() <= self.packet.len());
        offset
    }

    /// ReadName: the name at `pos`, a subslice of the packet, following compression pointers. Answers the octets
    /// the name takes at `pos` (up to and including its first pointer), or 0 when it is malformed: a truncated
    /// label or pointer, a pointer outside the packet, a loop, a reserved label type, or an encoded length over
    /// MAX_NAME_LENGTH. The dotted name, without its final dot, goes to `out`.
    pub fn read_name(&self, pos: &[u8], mut out: Option<&mut Vec<u8>>) -> usize {
        let initial_offset = self.offset_of(pos);
        if initial_offset == self.packet.len() {
            return 0;
        }
        let packet = self.packet;
        let mut offset = initial_offset;
        // The octets followed, to detect a loop.
        let mut seen = 0usize;
        // The octets taken at `pos`, set at the first pointer.
        let mut consumed = 0usize;
        // Labels and their lengths, which RFC 1034 §3.1 Name space specifications and terminology limits to
        // 255 whatever the compression.
        let mut encoded_name_len = 0usize;
        if let Some(out) = out.as_deref_mut() {
            out.clear();
            out.reserve(usize::from(dns_protocol::MAX_CHAR_NAME_LENGTH));
        }
        loop {
            match packet[offset] & dns_protocol::LABEL_MASK {
                dns_protocol::LABEL_POINTER => {
                    if packet.len() < 2 || offset > packet.len() - 2 {
                        return 0;
                    }
                    if consumed == 0 {
                        consumed = offset - initial_offset + 2;
                        if out.is_none() {
                            return consumed;
                        }
                    }
                    seen += 2;
                    if seen > packet.len() {
                        return 0;
                    }
                    let new_offset = u16::from_be_bytes([packet[offset], packet[offset + 1]]);
                    offset = usize::from(new_offset & dns_protocol::OFFSET_MASK);
                    if offset >= packet.len() {
                        return 0;
                    }
                }
                dns_protocol::LABEL_DIRECT => {
                    let label_len = usize::from(packet[offset]);
                    offset += 1;
                    // The root label ends the name and is not stored.
                    if label_len == 0 {
                        if consumed == 0 {
                            consumed = offset - initial_offset;
                        }
                        return consumed;
                    }
                    encoded_name_len += 1 + label_len;
                    if encoded_name_len > dns_protocol::MAX_NAME_LENGTH {
                        return 0;
                    }
                    // A label must leave room for the next length octet.
                    if label_len >= packet.len() - offset {
                        return 0;
                    }
                    if let Some(out) = out.as_deref_mut() {
                        if !out.is_empty() {
                            out.push(b'.');
                        }
                        out.extend_from_slice(&packet[offset..offset + label_len]);
                        assert!(out.len() <= usize::from(dns_protocol::MAX_CHAR_NAME_LENGTH));
                    }
                    offset += label_len;
                    seen += 1 + label_len;
                }
                // 01 and 10 are reserved label types.
                _ => return 0,
            }
        }
    }

    /// ReadRecord: the next record, unless `num_records` have been read or it is malformed. Its RDATA borrows
    /// the packet.
    pub fn read_record(&mut self, out: &mut DnsResourceRecord<'a>) -> bool {
        assert!(!self.packet.is_empty(), "ReadRecord on an invalid parser");
        if self.num_records_parsed >= self.num_records {
            return false;
        }
        let consumed = self.read_name(&self.packet[self.cur..], Some(&mut out.name));
        if consumed == 0 {
            return false;
        }
        let mut reader = &self.packet[self.cur + consumed..];
        let (Some(type_), Some(klass), Some(ttl), Some(rdlen)) = (
            read_u16(&mut reader),
            read_u16(&mut reader),
            read_u32(&mut reader),
            read_u16(&mut reader),
        ) else {
            return false;
        };
        out.type_ = type_;
        out.klass = klass;
        out.ttl = ttl;
        let Some(rdata) = reader.get(..usize::from(rdlen)) else {
            return false;
        };
        out.rdata = Cow::Borrowed(rdata);
        self.cur += consumed + 2 + 2 + 4 + 2 + usize::from(rdlen);
        self.num_records_parsed += 1;
        true
    }

    /// ReadQuestion: the next question's dotted name and type, its class skipped.
    pub fn read_question(&mut self, out_dotted_qname: &mut Vec<u8>, out_qtype: &mut u16) -> bool {
        let consumed = self.read_name(&self.packet[self.cur..], Some(out_dotted_qname));
        if consumed == 0 {
            return false;
        }
        if consumed + 4 > self.packet.len() - self.cur {
            return false;
        }
        let at = self.cur + consumed;
        *out_qtype = u16::from_be_bytes([self.packet[at], self.packet[at + 1]]);
        self.cur += consumed + 4;
        true
    }
}

fn read_u16(reader: &mut &[u8]) -> Option<u16> {
    let (value, rest) = reader.split_first_chunk::<2>()?;
    *reader = rest;
    Some(u16::from_be_bytes(*value))
}

fn read_u32(reader: &mut &[u8]) -> Option<u32> {
    let (value, rest) = reader.split_first_chunk::<4>()?;
    *reader = rest;
    Some(u32::from_be_bytes(*value))
}

/// A parser's position in the response's own buffer: what DnsRecordParser holds but the packet.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct ParserState {
    len: usize,
    num_records: usize,
    num_records_parsed: usize,
    cur: usize,
}

/// DnsResponse: a response's bytes and, once parsed, its questions and the parser over its records.
#[derive(Debug)]
pub struct DnsResponse {
    io_buffer: Vec<u8>,
    parser: Option<ParserState>,
    id_available: bool,
    dotted_qnames: Vec<Vec<u8>>,
    qtypes: Vec<u16>,
}

impl Default for DnsResponse {
    /// A buffer one octet over MAX_UDP_SIZE, so a read that fills it shows a response too large for UDP.
    fn default() -> Self {
        Self::with_length(dns_protocol::MAX_UDP_SIZE + 1)
    }
}

impl DnsResponse {
    /// The response answering `query` (when given) with `id`, the records in their sections and `rcode`. With
    /// `validate_records`, each record's RDATA has a valid size for its type and each answer is of the query's
    /// type or a CNAME; names are written as DottedNameToNetwork reads them, as Internet hostnames when
    /// `validate_names_as_internet_hostnames`. A record that fails leaves the response invalid.
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        id: u16,
        is_authoritative: bool,
        answers: &[DnsResourceRecord<'_>],
        authority_records: &[DnsResourceRecord<'_>],
        additional_records: &[DnsResourceRecord<'_>],
        query: Option<&DnsQuery>,
        rcode: u8,
        validate_records: bool,
        validate_names_as_internet_hostnames: bool,
    ) -> Self {
        let mut header = dns_protocol::Header {
            id,
            ..Default::default()
        };
        let mut success = true;
        if let Some(query) = query {
            success &= id == query.id();
            debug_assert!(success, "response ID {id} for query ID {}", query.id());
            // DnsQuery holds one question.
            header.qdcount = 1;
        }
        header.flags |= dns_protocol::FLAG_RESPONSE;
        if is_authoritative {
            header.flags |= dns_protocol::FLAG_AA;
        }
        debug_assert_eq!(u16::from(rcode) & !RCODE_MASK, 0, "rcode {rcode}");
        header.flags |= u16::from(rcode);
        let count = |records: &[DnsResourceRecord<'_>]| {
            u16::try_from(records.len()).expect("a section's count fits its 16-bit field")
        };
        header.ancount = count(answers);
        header.nscount = count(authority_records);
        header.arcount = count(additional_records);

        let mut response_size =
            dns_protocol::HEADER_SIZE + query.map_or(0, DnsQuery::question_size);
        response_size += answers
            .iter()
            .chain(authority_records)
            .chain(additional_records)
            .map(DnsResourceRecord::calculate_record_size)
            .sum::<usize>();

        let mut writer = Vec::with_capacity(response_size);
        write_header(&mut writer, &header);
        if let Some(query) = query {
            writer.extend_from_slice(query.question());
        }
        for answer in answers {
            success &= write_answer(
                &mut writer,
                answer,
                query,
                validate_records,
                validate_names_as_internet_hostnames,
            );
            debug_assert!(success, "an answer was not written: {answer:?}");
        }
        for record in authority_records.iter().chain(additional_records) {
            success &= write_record(
                &mut writer,
                record,
                validate_records,
                validate_names_as_internet_hostnames,
            );
            debug_assert!(success, "a record was not written: {record:?}");
        }
        let mut response = Self {
            io_buffer: Vec::new(),
            parser: None,
            id_available: false,
            dotted_qnames: Vec::new(),
            qtypes: Vec::new(),
        };
        if !success {
            return response;
        }
        debug_assert_eq!(writer.len(), response_size);
        response.io_buffer = writer;
        match query {
            Some(query) => response.init_parse(response_size, query),
            None => response.init_parse_without_query(response_size),
        };
        response
    }

    /// A zeroed buffer of `length` octets for a read to fill.
    pub fn with_length(length: usize) -> Self {
        Self::from_buffer(vec![0; length])
    }

    /// The response `buffer` holds, unparsed.
    pub fn from_buffer(buffer: Vec<u8>) -> Self {
        Self {
            io_buffer: buffer,
            parser: None,
            id_available: false,
            dotted_qnames: Vec::new(),
            qtypes: Vec::new(),
        }
    }

    /// A copy of `data` with a parser over every record from `answer_offset`, for a record section read alone.
    pub fn from_data(data: &[u8], answer_offset: usize) -> Self {
        assert!(answer_offset <= data.len());
        Self {
            io_buffer: data.to_vec(),
            parser: Some(ParserState {
                len: data.len(),
                num_records: usize::MAX,
                num_records_parsed: 0,
                cur: answer_offset,
            }),
            id_available: false,
            dotted_qnames: Vec::new(),
            qtypes: Vec::new(),
        }
    }

    /// CreateEmptyNoDataResponse: the authoritative or not, answerless response to the query for `qname` (wire
    /// form) and `qtype`.
    pub fn create_empty_no_data_response(
        id: u16,
        is_authoritative: bool,
        qname: &[u8],
        qtype: u16,
    ) -> Self {
        let query = DnsQuery::new(id, qname, qtype, None, PaddingStrategy::None);
        Self::new(
            id,
            is_authoritative,
            &[],
            &[],
            &[],
            Some(&query),
            dns_protocol::RCODE_NOERROR,
            true,
            true,
        )
    }

    /// The buffer a read fills; its length is io_buffer_size.
    pub fn io_buffer(&self) -> &[u8] {
        &self.io_buffer
    }

    pub fn io_buffer_mut(&mut self) -> &mut [u8] {
        &mut self.io_buffer
    }

    pub fn io_buffer_size(&self) -> usize {
        self.io_buffer.len()
    }

    fn header_field(&self, index: usize) -> u16 {
        u16::from_be_bytes([self.io_buffer[2 * index], self.io_buffer[2 * index + 1]])
    }

    fn num_records(&self) -> usize {
        usize::from(self.header_field(3))
            + usize::from(self.header_field(4))
            + usize::from(self.header_field(5))
    }

    /// InitParse: whether the first `nbytes` are a response to `query`: its ID, the response flag, one question
    /// equal to the query's. On success the parser reads the records after the question, as many as the header
    /// counts; bytes after them are ignored.
    pub fn init_parse(&mut self, nbytes: usize, query: &DnsQuery) -> bool {
        let question = query.question();
        if nbytes < dns_protocol::HEADER_SIZE + question.len() || nbytes > self.io_buffer_size() {
            return false;
        }
        self.id_available = true;
        if self.id() != Some(query.id()) {
            return false;
        }
        if self.header_field(1) & dns_protocol::FLAG_RESPONSE == 0 {
            return false;
        }
        if self.header_field(2) != 1 {
            return false;
        }
        let start = dns_protocol::HEADER_SIZE;
        if self.io_buffer[start..start + question.len()] != *question {
            return false;
        }
        let Some(dotted_qname) = network_to_dotted_name(query.qname(), false) else {
            return false;
        };
        self.dotted_qnames.push(dotted_qname);
        self.qtypes.push(query.qtype());
        self.parser = Some(ParserState {
            len: nbytes,
            num_records: self.num_records(),
            num_records_parsed: 0,
            cur: start + question.len(),
        });
        true
    }

    /// InitParseWithoutQuery: whether the first `nbytes` are a response whose questions all parse. On success
    /// the parser reads the records after them, as many as the header counts.
    pub fn init_parse_without_query(&mut self, nbytes: usize) -> bool {
        if nbytes < dns_protocol::HEADER_SIZE || nbytes > self.io_buffer_size() {
            return false;
        }
        self.id_available = true;
        if self.header_field(1) & dns_protocol::FLAG_RESPONSE == 0 {
            return false;
        }
        let mut parser = DnsRecordParser::new(
            &self.io_buffer[..nbytes],
            dns_protocol::HEADER_SIZE,
            self.num_records(),
        );
        let qdcount = usize::from(self.header_field(2));
        let mut parsed_qnames = Vec::with_capacity(qdcount);
        let mut parsed_qtypes = Vec::with_capacity(qdcount);
        for _ in 0..qdcount {
            let mut dotted_qname = Vec::new();
            let mut qtype = 0;
            if !parser.read_question(&mut dotted_qname, &mut qtype) {
                self.parser = None;
                return false;
            }
            parsed_qnames.push(dotted_qname);
            parsed_qtypes.push(qtype);
        }
        let state = ParserState {
            len: nbytes,
            num_records: parser.num_records,
            num_records_parsed: parser.num_records_parsed,
            cur: parser.cur,
        };
        self.parser = Some(state);
        self.dotted_qnames = parsed_qnames;
        self.qtypes = parsed_qtypes;
        true
    }

    /// The header's ID once a parse has found the header.
    pub fn id(&self) -> Option<u16> {
        self.id_available.then(|| self.header_field(0))
    }

    pub fn is_valid(&self) -> bool {
        self.parser.is_some()
    }

    fn assert_valid(&self) {
        debug_assert!(
            self.is_valid(),
            "a header field read from an unparsed response"
        );
    }

    /// The header's flags without the RCODE.
    pub fn flags(&self) -> u16 {
        self.assert_valid();
        self.header_field(1) & !RCODE_MASK
    }

    pub fn rcode(&self) -> u8 {
        self.assert_valid();
        u8::try_from(self.header_field(1) & RCODE_MASK).expect("four bits")
    }

    pub fn question_count(&self) -> usize {
        self.assert_valid();
        usize::from(self.header_field(2))
    }

    pub fn answer_count(&self) -> usize {
        self.assert_valid();
        usize::from(self.header_field(3))
    }

    pub fn authority_count(&self) -> usize {
        self.assert_valid();
        usize::from(self.header_field(4))
    }

    pub fn additional_answer_count(&self) -> usize {
        self.assert_valid();
        usize::from(self.header_field(5))
    }

    pub fn qtypes(&self) -> &[u16] {
        self.assert_valid();
        debug_assert_eq!(self.question_count(), self.qtypes.len());
        &self.qtypes
    }

    pub fn dotted_qnames(&self) -> &[Vec<u8>] {
        self.assert_valid();
        debug_assert_eq!(self.question_count(), self.dotted_qnames.len());
        &self.dotted_qnames
    }

    pub fn get_single_qtype(&self) -> u16 {
        debug_assert_eq!(self.qtypes().len(), 1);
        self.qtypes()[0]
    }

    pub fn get_single_dotted_name(&self) -> &[u8] {
        debug_assert_eq!(self.dotted_qnames().len(), 1);
        &self.dotted_qnames()[0]
    }

    /// Parser: a copy of the parser at its position after the questions.
    pub fn parser(&self) -> DnsRecordParser<'_> {
        let state = self.parser.expect("Parser on an unparsed response");
        DnsRecordParser {
            packet: &self.io_buffer[..state.len],
            num_records: state.num_records,
            num_records_parsed: state.num_records_parsed,
            cur: state.cur,
        }
    }
}

fn write_header(writer: &mut Vec<u8>, header: &dns_protocol::Header) {
    for field in [
        header.id,
        header.flags,
        header.qdcount,
        header.ancount,
        header.nscount,
        header.arcount,
    ] {
        writer.extend_from_slice(&field.to_be_bytes());
    }
}

/// WriteRecord: `record`, whose RDATA it owns. An OPT record's name is the root (RFC 6891 §6.1.2 Wire Format).
fn write_record(
    writer: &mut Vec<u8>,
    record: &DnsResourceRecord<'_>,
    validate_record: bool,
    validate_name_as_internet_hostname: bool,
) -> bool {
    assert!(
        record.owns_rdata(),
        "a parsed record's RDATA written as a response's"
    );
    if validate_record && !has_valid_size(&record.rdata, record.type_) {
        return false;
    }
    let domain_name = if record.type_ == dns_protocol::TYPE_OPT {
        assert!(
            record.name.is_empty(),
            "an OPT record is named {:?}",
            record.name
        );
        Some(vec![0])
    } else {
        dotted_name_to_network(&record.name, validate_name_as_internet_hostname)
    };
    let Some(domain_name) = domain_name else {
        return false;
    };
    let rdlength = u16::try_from(record.rdata.len()).expect("RDATA under 64 KiB");
    writer.extend_from_slice(&domain_name);
    writer.extend_from_slice(&record.type_.to_be_bytes());
    writer.extend_from_slice(&record.klass.to_be_bytes());
    writer.extend_from_slice(&record.ttl.to_be_bytes());
    writer.extend_from_slice(&rdlength.to_be_bytes());
    writer.extend_from_slice(&record.rdata);
    true
}

/// WriteAnswer: `answer`, which with `validate_record` must be of the query's type or a CNAME.
fn write_answer(
    writer: &mut Vec<u8>,
    answer: &DnsResourceRecord<'_>,
    query: Option<&DnsQuery>,
    validate_record: bool,
    validate_name_as_internet_hostname: bool,
) -> bool {
    if validate_record
        && query.is_some_and(|query| answer.type_ != query.qtype())
        && answer.type_ != dns_protocol::TYPE_CNAME
    {
        return false;
    }
    write_record(
        writer,
        answer,
        validate_record,
        validate_name_as_internet_hostname,
    )
}
