//! Chromium //net/dns at 159.0.8154.112: the DNS client's messages, and what the stack's keys carry of a request's
//! DNS configuration.

pub mod dns_attempt;
pub mod dns_config;
pub mod dns_config_service;
pub mod dns_config_service_linux;
pub mod dns_hosts;
pub mod dns_names_util;
pub mod dns_query;
pub mod dns_response;
pub mod dns_server_iterator;
pub mod dns_session;
pub mod dns_tcp_attempt;
pub mod dns_transaction;
pub mod dns_udp_attempt;
pub mod dns_udp_tracker;
pub mod https_record_rdata;
pub mod nsswitch_reader;
pub mod opt_record_rdata;
pub mod public;
pub mod record_parsed;
pub mod record_rdata;
pub mod resolve_context;
pub mod serial_worker;

#[cfg(test)]
mod dns_config_service_linux_unittest;
#[cfg(test)]
mod dns_config_service_unittest;
#[cfg(test)]
mod dns_hosts_unittest;
#[cfg(test)]
mod dns_names_util_unittest;
#[cfg(test)]
mod dns_query_unittest;
#[cfg(test)]
mod dns_response_unittest;
#[cfg(test)]
mod dns_test_util;
#[cfg(test)]
mod dns_transaction_unittest;
#[cfg(test)]
mod dns_udp_tracker_unittest;
#[cfg(test)]
mod https_record_rdata_unittest;
#[cfg(test)]
mod nsswitch_reader_unittest;
#[cfg(test)]
mod opt_record_rdata_unittest;
#[cfg(test)]
mod record_parsed_unittest;
#[cfg(test)]
mod record_rdata_unittest;
#[cfg(test)]
mod resolve_context_unittest;
#[cfg(test)]
mod serial_worker_unittest;
#[cfg(test)]
mod test_dns_config_service;
