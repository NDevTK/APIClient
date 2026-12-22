//! net/dns/record_rdata.cc at 159.0.8154.112: RecordRdata, a record's parsed RDATA, and the types read from a
//! response: A (RFC 1035 §3.4.1 A RDATA format), AAAA (RFC 3596 §2.2 AAAA data format), CNAME (RFC 1035 §3.3.1
//! CNAME RDATA format), PTR (§3.3.12 PTR RDATA format), TXT (§3.3.14 TXT RDATA format), SRV (RFC 2782) and
//! mDNS's NSEC (RFC 6762 §6.1 Negative Responses). A name in RDATA may point anywhere in the packet, so these
//! read names through the record's DnsRecordParser.

use std::any::Any;
use std::fmt::Debug;

use super::dns_response::DnsRecordParser;
use super::public::dns_protocol;
use crate::base::ip_address::IpAddress;

/// RecordRdata: the RDATA of one record, without its name, type, class and TTL.
pub trait RecordRdata: Any + Debug {
    /// IsEqual: `other` is of this type with equal RDATA.
    fn is_equal(&self, other: &dyn RecordRdata) -> bool;
    /// Type: the record type this RDATA is read as.
    fn type_(&self) -> u16;
}

/// `other` as `T` when it is one.
fn same_type<T: RecordRdata>(other: &dyn RecordRdata) -> Option<&T> {
    (other as &dyn Any).downcast_ref::<T>()
}

/// The fixed part of SRV RDATA: priority, weight and port.
const SRV_RECORD_MINIMUM_SIZE: usize = 6;

/// HTTPS RDATA's least: a priority and the root name.
const HTTPS_RDATA_MINIMUM_SIZE: usize = 3;

/// HasValidSize: whether `data` can be RDATA of `type_`; any size of an unrecognized type can.
pub fn has_valid_size(data: &[u8], type_: u16) -> bool {
    match type_ {
        dns_protocol::TYPE_SRV => data.len() >= SRV_RECORD_MINIMUM_SIZE,
        dns_protocol::TYPE_A => data.len() == IpAddress::IPV4_ADDRESS_SIZE,
        dns_protocol::TYPE_AAAA => data.len() == IpAddress::IPV6_ADDRESS_SIZE,
        dns_protocol::TYPE_HTTPS => data.len() >= HTTPS_RDATA_MINIMUM_SIZE,
        _ => true,
    }
}

/// SrvRecordRdata.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct SrvRecordRdata {
    priority: u16,
    weight: u16,
    port: u16,
    target: Vec<u8>,
}

impl SrvRecordRdata {
    pub const TYPE: u16 = dns_protocol::TYPE_SRV;

    /// Create: `data`, a slice of `parser`'s packet, read as SRV RDATA.
    pub fn create(data: &[u8], parser: &DnsRecordParser<'_>) -> Option<Self> {
        if !has_valid_size(data, Self::TYPE) {
            return None;
        }
        let field = |i: usize| u16::from_be_bytes([data[2 * i], data[2 * i + 1]]);
        let mut rdata = Self {
            priority: field(0),
            weight: field(1),
            port: field(2),
            target: Vec::new(),
        };
        if parser.read_name(&data[SRV_RECORD_MINIMUM_SIZE..], Some(&mut rdata.target)) == 0 {
            return None;
        }
        Some(rdata)
    }

    pub fn priority(&self) -> u16 {
        self.priority
    }

    pub fn weight(&self) -> u16 {
        self.weight
    }

    pub fn port(&self) -> u16 {
        self.port
    }

    pub fn target(&self) -> &[u8] {
        &self.target
    }
}

impl RecordRdata for SrvRecordRdata {
    fn is_equal(&self, other: &dyn RecordRdata) -> bool {
        same_type::<Self>(other).is_some_and(|other| other == self)
    }
    fn type_(&self) -> u16 {
        Self::TYPE
    }
}

/// ARecordRdata.
#[derive(Debug, PartialEq, Eq)]
pub struct ARecordRdata {
    address: IpAddress,
}

impl ARecordRdata {
    pub const TYPE: u16 = dns_protocol::TYPE_A;

    /// Create: four octets of address.
    pub fn create(data: &[u8], _parser: &DnsRecordParser<'_>) -> Option<Self> {
        if !has_valid_size(data, Self::TYPE) {
            return None;
        }
        Some(Self {
            address: IpAddress::from_bytes(data),
        })
    }

    pub fn address(&self) -> &IpAddress {
        &self.address
    }
}

impl RecordRdata for ARecordRdata {
    fn is_equal(&self, other: &dyn RecordRdata) -> bool {
        same_type::<Self>(other).is_some_and(|other| other == self)
    }
    fn type_(&self) -> u16 {
        Self::TYPE
    }
}

/// AAAARecordRdata.
#[derive(Debug, PartialEq, Eq)]
pub struct AaaaRecordRdata {
    address: IpAddress,
}

impl AaaaRecordRdata {
    pub const TYPE: u16 = dns_protocol::TYPE_AAAA;

    /// Create: sixteen octets of address.
    pub fn create(data: &[u8], _parser: &DnsRecordParser<'_>) -> Option<Self> {
        if !has_valid_size(data, Self::TYPE) {
            return None;
        }
        Some(Self {
            address: IpAddress::from_bytes(data),
        })
    }

    pub fn address(&self) -> &IpAddress {
        &self.address
    }
}

impl RecordRdata for AaaaRecordRdata {
    fn is_equal(&self, other: &dyn RecordRdata) -> bool {
        same_type::<Self>(other).is_some_and(|other| other == self)
    }
    fn type_(&self) -> u16 {
        Self::TYPE
    }
}

/// CnameRecordRdata.
#[derive(Debug, PartialEq, Eq)]
pub struct CnameRecordRdata {
    cname: Vec<u8>,
}

impl CnameRecordRdata {
    pub const TYPE: u16 = dns_protocol::TYPE_CNAME;

    /// Create: the name at `data`, a slice of `parser`'s packet.
    pub fn create(data: &[u8], parser: &DnsRecordParser<'_>) -> Option<Self> {
        let mut cname = Vec::new();
        if parser.read_name(data, Some(&mut cname)) == 0 {
            return None;
        }
        Some(Self { cname })
    }

    pub fn cname(&self) -> &[u8] {
        &self.cname
    }
}

impl RecordRdata for CnameRecordRdata {
    fn is_equal(&self, other: &dyn RecordRdata) -> bool {
        same_type::<Self>(other).is_some_and(|other| other == self)
    }
    fn type_(&self) -> u16 {
        Self::TYPE
    }
}

/// PtrRecordRdata.
#[derive(Debug, PartialEq, Eq)]
pub struct PtrRecordRdata {
    ptrdomain: Vec<u8>,
}

impl PtrRecordRdata {
    pub const TYPE: u16 = dns_protocol::TYPE_PTR;

    /// Create: the name at `data`, a slice of `parser`'s packet.
    pub fn create(data: &[u8], parser: &DnsRecordParser<'_>) -> Option<Self> {
        let mut ptrdomain = Vec::new();
        if parser.read_name(data, Some(&mut ptrdomain)) == 0 {
            return None;
        }
        Some(Self { ptrdomain })
    }

    pub fn ptrdomain(&self) -> &[u8] {
        &self.ptrdomain
    }
}

impl RecordRdata for PtrRecordRdata {
    fn is_equal(&self, other: &dyn RecordRdata) -> bool {
        same_type::<Self>(other).is_some_and(|other| other == self)
    }
    fn type_(&self) -> u16 {
        Self::TYPE
    }
}

/// TxtRecordRdata.
#[derive(Debug, PartialEq, Eq)]
pub struct TxtRecordRdata {
    texts: Vec<Vec<u8>>,
}

impl TxtRecordRdata {
    pub const TYPE: u16 = dns_protocol::TYPE_TXT;

    /// Create: the length-prefixed strings filling `data`, at least one (RFC 1035 §3.3.14 TXT RDATA format).
    pub fn create(data: &[u8], _parser: &DnsRecordParser<'_>) -> Option<Self> {
        if data.is_empty() {
            return None;
        }
        let mut texts = Vec::new();
        let mut reader = data;
        while let Some((&length, rest)) = reader.split_first() {
            let text = rest.get(..usize::from(length))?;
            texts.push(text.to_vec());
            reader = &rest[usize::from(length)..];
        }
        Some(Self { texts })
    }

    pub fn texts(&self) -> &[Vec<u8>] {
        &self.texts
    }
}

impl RecordRdata for TxtRecordRdata {
    fn is_equal(&self, other: &dyn RecordRdata) -> bool {
        same_type::<Self>(other).is_some_and(|other| other == self)
    }
    fn type_(&self) -> u16 {
        Self::TYPE
    }
}

/// NsecRecordRdata: mDNS's restricted NSEC, one window block 0 of 1 to 32 octets (RFC 6762 §6.1 Negative
/// Responses). The next
/// domain name is read past and not kept.
#[derive(Debug, PartialEq, Eq)]
pub struct NsecRecordRdata {
    bitmap: Vec<u8>,
}

impl NsecRecordRdata {
    pub const TYPE: u16 = dns_protocol::TYPE_NSEC;

    /// Create: `data`, a slice of `parser`'s packet, read as NSEC RDATA.
    pub fn create(data: &[u8], parser: &DnsRecordParser<'_>) -> Option<Self> {
        let next_domain_length = parser.read_name(data, None);
        if next_domain_length == 0 || data.len() < next_domain_length + 2 {
            return None;
        }
        let block_number = data[next_domain_length];
        let length = data[next_domain_length + 1];
        if block_number != 0 || length == 0 || length > 32 {
            return None;
        }
        let bitmap_data = &data[next_domain_length + 2..];
        // One block only, so the bitmap ends the RDATA.
        if bitmap_data.len() != usize::from(length) {
            return None;
        }
        Some(Self {
            bitmap: bitmap_data.to_vec(),
        })
    }

    /// The bitmap's length in bits.
    pub fn bitmap_length(&self) -> u16 {
        debug_assert!(self.bitmap.len() <= 32);
        u16::try_from(self.bitmap.len() * 8).expect("at most 256 bits")
    }

    /// GetBit: bit `i` of the bitmap, most significant first; false past its end.
    pub fn get_bit(&self, i: usize) -> bool {
        let byte_num = i / 8;
        if self.bitmap.len() < byte_num + 1 {
            return false;
        }
        let bit_num = 7 - i % 8;
        self.bitmap[byte_num] & (1 << bit_num) != 0
    }
}

impl RecordRdata for NsecRecordRdata {
    fn is_equal(&self, other: &dyn RecordRdata) -> bool {
        same_type::<Self>(other).is_some_and(|other| other == self)
    }
    fn type_(&self) -> u16 {
        Self::TYPE
    }
}
