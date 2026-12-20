//! Chromium //url: GURL and the URL Standard parser and canonicalizers beneath it, as Chrome 155 runs them.

pub mod gurl;
pub mod scheme_host_port;
pub mod third_party;
pub mod url_canon;
pub mod url_canon_etc;
pub mod url_canon_filesystemurl;
pub mod url_canon_fileurl;
pub mod url_canon_host;
pub mod url_canon_internal;
pub mod url_canon_ip;
pub mod url_canon_mailtourl;
pub mod url_canon_non_special_url;
pub mod url_canon_path;
pub mod url_canon_pathurl;
pub mod url_canon_query;
pub mod url_canon_relative;
pub mod url_canon_stdurl;
pub mod url_constants;
pub mod url_features;
pub mod url_file;
pub mod url_idna;
pub mod url_parse_file;
pub mod url_parse_internal;
pub mod url_util;
pub mod url_util_internal;

#[cfg(test)]
mod url_test_utils;

#[cfg(test)]
mod gurl_unittest;
#[cfg(test)]
mod scheme_host_port_unittest;
#[cfg(test)]
mod url_canon_host_unittest;
#[cfg(test)]
mod url_canon_ip_unittest;
#[cfg(test)]
mod url_canon_unittest;
#[cfg(test)]
mod url_util_unittest;
