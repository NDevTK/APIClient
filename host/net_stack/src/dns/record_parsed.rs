//! net/dns/record_parsed.cc at 159.0.8154.112: one record read from a response with its RDATA parsed by type. A
//! record of a type Chrome does not read keeps no RDATA; a known type whose RDATA is malformed fails the record.

use std::any::Any;
use std::borrow::Cow;

use super::dns_response::{DnsRecordParser, DnsResourceRecord};
use super::https_record_rdata::HttpsRecordRdata;
use super::opt_record_rdata::OptRecordRdata;
use super::public::dns_protocol;
use super::record_rdata::{
    ARecordRdata, AaaaRecordRdata, CnameRecordRdata, NsecRecordRdata, PtrRecordRdata, RecordRdata,
    SrvRecordRdata, TxtRecordRdata,
};
use crate::base::time::Time;

/// RecordParsed: a record, its name dotted.
#[derive(Debug)]
pub struct RecordParsed {
    name: Vec<u8>,
    type_: u16,
    klass: u16,
    ttl: u32,
    rdata: Option<Box<dyn RecordRdata>>,
    time_created: Time,
}

/// The RDATA as `T`, boxed.
fn boxed<T: RecordRdata>(rdata: Option<T>) -> Option<Box<dyn RecordRdata>> {
    rdata.map(|rdata| Box::new(rdata) as Box<dyn RecordRdata>)
}

impl RecordParsed {
    /// CreateFrom: the parser's next record, or None when there is none or its RDATA is malformed for its type.
    pub fn create_from(parser: &mut DnsRecordParser<'_>, time_created: Time) -> Option<Self> {
        let mut record = DnsResourceRecord::default();
        if !parser.read_record(&mut record) {
            return None;
        }
        let data = match record.rdata {
            Cow::Borrowed(data) => data,
            Cow::Owned(_) => panic!("a parsed record's RDATA borrows the packet"),
        };
        let parser = &*parser;
        let mut unrecognized_type = false;
        let rdata = match record.type_ {
            ARecordRdata::TYPE => boxed(ARecordRdata::create(data, parser)),
            AaaaRecordRdata::TYPE => boxed(AaaaRecordRdata::create(data, parser)),
            CnameRecordRdata::TYPE => boxed(CnameRecordRdata::create(data, parser)),
            PtrRecordRdata::TYPE => boxed(PtrRecordRdata::create(data, parser)),
            SrvRecordRdata::TYPE => boxed(SrvRecordRdata::create(data, parser)),
            TxtRecordRdata::TYPE => boxed(TxtRecordRdata::create(data, parser)),
            NsecRecordRdata::TYPE => boxed(NsecRecordRdata::create(data, parser)),
            OptRecordRdata::TYPE => boxed(OptRecordRdata::create(data)),
            HttpsRecordRdata::TYPE => boxed(HttpsRecordRdata::parse(data)),
            _ => {
                unrecognized_type = true;
                None
            }
        };
        if rdata.is_none() && !unrecognized_type {
            return None;
        }
        Some(Self {
            name: record.name,
            type_: record.type_,
            klass: record.klass,
            ttl: record.ttl,
            rdata,
            time_created,
        })
    }

    pub fn name(&self) -> &[u8] {
        &self.name
    }

    pub fn type_(&self) -> u16 {
        self.type_
    }

    pub fn klass(&self) -> u16 {
        self.klass
    }

    pub fn ttl(&self) -> u32 {
        self.ttl
    }

    pub fn time_created(&self) -> Time {
        self.time_created
    }

    /// rdata<T>: the RDATA when it is a `T`, which a record of `T`'s type always has.
    pub fn rdata<T: RecordRdata>(&self) -> Option<&T> {
        self.rdata
            .as_deref()
            .and_then(|rdata| (rdata as &dyn Any).downcast_ref::<T>())
    }

    pub fn rdata_for_testing(&self) -> Option<&dyn RecordRdata> {
        self.rdata.as_deref()
    }

    /// IsEqual: the same name, class, type and RDATA, or both without RDATA. With `is_mdns` the class's
    /// cache-flush bit is ignored (RFC 6762 §10.2 Announcements to Flush Outdated Cache Entries).
    pub fn is_equal(&self, other: &RecordParsed, is_mdns: bool) -> bool {
        let (mut klass, mut other_klass) = (self.klass, other.klass);
        if is_mdns {
            klass &= dns_protocol::MDNS_CLASS_MASK;
            other_klass &= dns_protocol::MDNS_CLASS_MASK;
        }
        self.name == other.name
            && klass == other_klass
            && self.type_ == other.type_
            && match (&self.rdata, &other.rdata) {
                (None, None) => true,
                (Some(rdata), Some(other_rdata)) => rdata.is_equal(&**other_rdata),
                _ => false,
            }
    }
}
