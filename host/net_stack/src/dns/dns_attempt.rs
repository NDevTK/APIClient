//! net/dns/dns_attempt.{h,cc} at 159.0.8154.112: one exchange of a query and its response with one server. The NetLog
//! and DoH's resolution details are not ported.

use std::cell::Ref;

use super::dns_query::DnsQuery;
use super::dns_response::DnsResponse;
use super::public::dns_protocol;
use crate::base::completion_once_callback::CompletionOnceCallback;
use crate::base::net_errors::*;

/// DnsAttempt. Its owner drops it to cancel it.
pub trait DnsAttempt {
    /// Start: answers the result, or ERR_IO_PENDING and runs `callback` with it later.
    fn start(&self, callback: CompletionOnceCallback) -> NetError;
    fn get_query(&self) -> &DnsQuery;
    /// GetResponse: the response, once one that parses against the query arrived, whatever its RCODE.
    fn get_response(&self) -> Option<Ref<'_, DnsResponse>>;
    /// server_index: the server's index in DnsConfig::nameservers.
    fn server_index(&self) -> usize;
    /// IsPending: the attempt started and has no result.
    fn is_pending(&self) -> bool;
}

/// FailureRcodeToNetError: the error of a response whose `rcode` is not NOERROR.
pub fn failure_rcode_to_net_error(rcode: u8) -> NetError {
    debug_assert_ne!(rcode, dns_protocol::RCODE_NOERROR);
    match rcode {
        dns_protocol::RCODE_FORMERR => ERR_DNS_FORMAT_ERROR,
        dns_protocol::RCODE_SERVFAIL => ERR_DNS_SERVER_FAILURE,
        dns_protocol::RCODE_NXDOMAIN => ERR_NAME_NOT_RESOLVED,
        dns_protocol::RCODE_NOTIMP => ERR_DNS_NOT_IMPLEMENTED,
        dns_protocol::RCODE_REFUSED => ERR_DNS_REFUSED,
        _ => ERR_DNS_OTHER_FAILURE,
    }
}
