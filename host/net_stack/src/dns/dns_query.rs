//! net/dns/dns_query.cc at 159.0.8154.112: a query message on the wire (RFC 1035 §4.1 Format), one question
//! with recursion desired, and an OPT record (RFC 6891 §6.1.2 Wire Format) when it carries options or padding.

use super::dns_names_util::network_to_dotted_name;
use super::opt_record_rdata::{EdeOpt, OPT_HEADER_SIZE, OptRecordRdata, PaddingOpt};
use super::public::dns_protocol;
use crate::base::features;

/// The size of the OPT record's fixed part: the root name, type, class, TTL and RDATA length.
const OPT_RR_FIXED_SIZE: usize = 11;

/// The requestor's UDP payload size the OPT record's class states (RFC 6891 §6.2.5 Payload Size Selection).
const MAX_UDP_PAYLOAD_SIZE: u16 = 4096;

/// PaddingStrategy.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PaddingStrategy {
    /// No padding, for a query sent in the clear.
    None,
    /// Padded to the next multiple of 128 octets (RFC 8467 §4.1 Recommended Strategy: Block-Length Padding), for
    /// an encrypted query.
    BlockLength128,
}

/// QuestionSize: QNAME, QTYPE and QCLASS.
fn question_size(qname_size: usize) -> usize {
    qname_size + 4
}

/// OptRecordSize: the OPT record carrying `rdata`, none without it.
fn opt_record_size(rdata: Option<&OptRecordRdata>) -> usize {
    rdata.map_or(0, |rdata| OPT_RR_FIXED_SIZE + rdata.buf().len())
}

/// DeterminePaddingSize: the Padding option, its header included, that brings `unpadded_size` to the strategy's
/// block. The OPT record's fixed part is in `unpadded_size` even when only the padding needs the record.
fn determine_padding_size(unpadded_size: usize, padding_strategy: PaddingStrategy) -> usize {
    match padding_strategy {
        PaddingStrategy::None => 0,
        PaddingStrategy::BlockLength128 => {
            let remainder = (OPT_HEADER_SIZE + unpadded_size) % 128;
            let padding_size = OPT_HEADER_SIZE + (128 - remainder) % 128;
            debug_assert_eq!((unpadded_size + padding_size) % 128, 0);
            padding_size
        }
    }
}

/// MergeOptRecordRdataAndAddPadding: a copy of `opt_rdata` with the EDE request kUseStructuredDnsErrors adds and
/// the strategy's padding, or None when the query needs no OPT record.
fn merge_opt_record_rdata_and_add_padding(
    opt_rdata: Option<&OptRecordRdata>,
    padding_strategy: PaddingStrategy,
    no_opt_buffer_size: usize,
) -> Option<OptRecordRdata> {
    let structured_errors_enabled = features::use_structured_dns_errors();
    if opt_rdata.is_none()
        && padding_strategy == PaddingStrategy::None
        && !structured_errors_enabled
    {
        return None;
    }
    let mut merged = match opt_rdata {
        Some(opt_rdata) => OptRecordRdata::create(opt_rdata.buf())
            .expect("an OPT RDATA this codebase built parses"),
        None => OptRecordRdata::new(),
    };
    if structured_errors_enabled && !merged.contains_opt_code(dns_protocol::EDNS_EXTENDED_DNS_ERROR)
    {
        merged.add_opt(Box::new(EdeOpt::create_structured_errors_request()));
    }
    let unpadded_size = no_opt_buffer_size + opt_record_size(Some(&merged));
    let padding_size = determine_padding_size(unpadded_size, padding_strategy);
    if padding_size > 0 {
        debug_assert!(
            !merged.contains_opt_code(dns_protocol::EDNS_PADDING),
            "the query pads an OPT RDATA that already holds padding"
        );
        debug_assert!(padding_size >= OPT_HEADER_SIZE);
        let padding_len = u16::try_from(padding_size - OPT_HEADER_SIZE)
            .expect("padding to a 128-octet block is under 128 octets");
        merged.add_opt(Box::new(PaddingOpt::with_len(padding_len)));
    }
    Some(merged)
}

/// DnsQuery: the query's wire form, and where its question ends.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DnsQuery {
    /// The size of QNAME in wire form.
    qname_size: usize,
    io_buffer: Vec<u8>,
}

impl DnsQuery {
    /// The query `id` for `qname`, which is a name in wire form, and `qtype`, in class IN. An OPT record is
    /// added when `opt_rdata` is given, the strategy pads, or kUseStructuredDnsErrors asks for EDE.
    pub fn new(
        id: u16,
        qname: &[u8],
        qtype: u16,
        opt_rdata: Option<&OptRecordRdata>,
        padding_strategy: PaddingStrategy,
    ) -> Self {
        debug_assert!(
            network_to_dotted_name(qname, false).is_some_and(|name| !name.is_empty()),
            "a query's name is not a non-empty name in wire form: {qname:x?}"
        );
        let mut buffer_size = dns_protocol::HEADER_SIZE + question_size(qname.len());
        let merged_opt_rdata =
            merge_opt_record_rdata_and_add_padding(opt_rdata, padding_strategy, buffer_size);
        buffer_size += opt_record_size(merged_opt_rdata.as_ref());

        let mut io_buffer = Vec::with_capacity(buffer_size);
        let header = dns_protocol::Header {
            id,
            flags: dns_protocol::FLAG_RD,
            qdcount: 1,
            arcount: u16::from(merged_opt_rdata.is_some()),
            ..Default::default()
        };
        for field in [
            header.id,
            header.flags,
            header.qdcount,
            header.ancount,
            header.nscount,
            header.arcount,
        ] {
            io_buffer.extend_from_slice(&field.to_be_bytes());
        }
        io_buffer.extend_from_slice(qname);
        io_buffer.extend_from_slice(&qtype.to_be_bytes());
        io_buffer.extend_from_slice(&dns_protocol::CLASS_IN.to_be_bytes());

        if let Some(merged) = merged_opt_rdata {
            debug_assert_ne!(merged.opt_count(), 0);
            // The root name, then TYPE, CLASS as the UDP payload size, and a TTL of extended RCODE 0, version 0
            // and no flags (no DNSSEC OK: RFC 3225 §3 Protocol Changes).
            io_buffer.push(0);
            io_buffer.extend_from_slice(&OptRecordRdata::TYPE.to_be_bytes());
            io_buffer.extend_from_slice(&MAX_UDP_PAYLOAD_SIZE.to_be_bytes());
            io_buffer.extend_from_slice(&[0, 0, 0, 0]);
            let rdlength = u16::try_from(merged.buf().len()).expect("an OPT RDATA under 64 KiB");
            io_buffer.extend_from_slice(&rdlength.to_be_bytes());
            io_buffer.extend_from_slice(merged.buf());
        }
        debug_assert_eq!(io_buffer.len(), buffer_size);
        Self {
            qname_size: qname.len(),
            io_buffer,
        }
    }

    /// The query a raw packet holds, unread until `parse`.
    pub fn from_buffer(buffer: Vec<u8>) -> Self {
        Self {
            qname_size: 0,
            io_buffer: buffer,
        }
    }

    /// CloneWithNewId: this query with its header's ID set to `id`.
    pub fn clone_with_new_id(&self, id: u16) -> Self {
        let mut query = self.clone();
        query.io_buffer[..2].copy_from_slice(&id.to_be_bytes());
        query
    }

    /// Parse: whether the first `valid_bytes` of the buffer are a query with exactly one question, in class
    /// IN; on success the accessors read it. Names may not be compressed.
    pub fn parse(&mut self, valid_bytes: usize) -> bool {
        if self.io_buffer.is_empty() {
            return false;
        }
        assert!(
            valid_bytes <= self.io_buffer.len(),
            "{valid_bytes} valid bytes in a buffer of {}",
            self.io_buffer.len()
        );
        let mut reader = &self.io_buffer[..valid_bytes];
        let Some(header) = read_header(&mut reader) else {
            return false;
        };
        if header.flags & dns_protocol::FLAG_RESPONSE != 0 {
            return false;
        }
        if header.qdcount != 1 {
            return false;
        }
        let Some(qname) = read_name(&mut reader) else {
            return false;
        };
        let (Some(_qtype), Some(qclass)) = (read_u16(&mut reader), read_u16(&mut reader)) else {
            return false;
        };
        if qclass != dns_protocol::CLASS_IN {
            return false;
        }
        self.qname_size = qname.len();
        true
    }

    pub fn id(&self) -> u16 {
        u16::from_be_bytes([self.io_buffer[0], self.io_buffer[1]])
    }

    /// The question's name in wire form.
    pub fn qname(&self) -> &[u8] {
        &self.io_buffer[dns_protocol::HEADER_SIZE..dns_protocol::HEADER_SIZE + self.qname_size]
    }

    pub fn qtype(&self) -> u16 {
        let at = dns_protocol::HEADER_SIZE + self.qname_size;
        u16::from_be_bytes([self.io_buffer[at], self.io_buffer[at + 1]])
    }

    /// The question section, which a response's question must repeat.
    pub fn question(&self) -> &[u8] {
        let start = dns_protocol::HEADER_SIZE;
        &self.io_buffer[start..start + question_size(self.qname_size)]
    }

    pub fn question_size(&self) -> usize {
        question_size(self.qname_size)
    }

    /// The query's bytes as they are written to the wire.
    pub fn io_buffer(&self) -> &[u8] {
        &self.io_buffer
    }
}

fn read_u16(reader: &mut &[u8]) -> Option<u16> {
    let (value, rest) = reader.split_first_chunk::<2>()?;
    *reader = rest;
    Some(u16::from_be_bytes(*value))
}

/// ReadHeader: the header's six fields.
fn read_header(reader: &mut &[u8]) -> Option<dns_protocol::Header> {
    Some(dns_protocol::Header {
        id: read_u16(reader)?,
        flags: read_u16(reader)?,
        qdcount: read_u16(reader)?,
        ancount: read_u16(reader)?,
        nscount: read_u16(reader)?,
        arcount: read_u16(reader)?,
    })
}

/// ReadName: the uncompressed name at the reader's front in wire form, its root label included; None when it
/// overruns the input or exceeds MAX_NAME_LENGTH before its root label. A compression pointer's first byte is
/// read as a label length.
fn read_name(reader: &mut &[u8]) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(dns_protocol::MAX_NAME_LENGTH + 1);
    let (&first, rest) = reader.split_first()?;
    *reader = rest;
    let mut label_length = first;
    while label_length != 0 {
        if out.len() + 1 + usize::from(label_length) > dns_protocol::MAX_NAME_LENGTH {
            return None;
        }
        out.push(label_length);
        let label = reader.get(..usize::from(label_length))?;
        out.extend_from_slice(label);
        *reader = &reader[usize::from(label_length)..];
        let (&next, rest) = reader.split_first()?;
        *reader = rest;
        label_length = next;
    }
    debug_assert!(out.len() <= dns_protocol::MAX_NAME_LENGTH);
    out.push(0);
    Some(out)
}
