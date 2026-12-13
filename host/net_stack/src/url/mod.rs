//! Chromium //url: the host canonicalizer the certificate name check runs on the host it is asked about.

pub mod url_canon_host;
pub mod url_canon_internal;
pub mod url_canon_ip;
pub mod url_features;
pub mod url_idna;

#[cfg(test)]
mod url_canon_host_unittest;
#[cfg(test)]
mod url_canon_ip_unittest;
