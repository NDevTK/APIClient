//! Chromium net/dns/public at 155.0.8059.84.

pub mod dns_protocol;
pub mod res_state;
pub mod resolv_reader;
pub mod secure_dns_mode;
pub mod secure_dns_policy;

#[cfg(test)]
mod res_state_unittest;
