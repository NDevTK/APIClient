//! net/dns/record_rdata.h at 155.0.8059.84: RecordRdata, a record's parsed RDATA. The record types and
//! HasValidSize land with DnsRecordParser, which reads them.

use std::any::Any;
use std::fmt::Debug;

/// RecordRdata: the RDATA of one record, without its name, type, class and TTL.
pub trait RecordRdata: Any + Debug {
    /// IsEqual: `other` is of this type with equal RDATA.
    fn is_equal(&self, other: &dyn RecordRdata) -> bool;
    /// Type: the record type this RDATA is read as.
    fn type_(&self) -> u16;
}
