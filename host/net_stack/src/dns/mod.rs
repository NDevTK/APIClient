//! Chromium //net/dns at 155.0.8059.84: the DNS client's messages, and what the stack's keys carry of a request's
//! DNS configuration.

pub mod dns_names_util;
pub mod dns_query;
pub mod opt_record_rdata;
pub mod public;
pub mod record_rdata;

#[cfg(test)]
mod dns_names_util_unittest;
#[cfg(test)]
mod dns_query_unittest;
#[cfg(test)]
mod opt_record_rdata_unittest;
