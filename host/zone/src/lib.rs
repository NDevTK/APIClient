//! The trusted zone's decisions over one request: whether it may leave (`egress_policy`, over the facts
//! `egress_url` reads off its address) and the Origin and Referer it speaks with (`request_referrer`).

pub mod egress_policy;
pub mod egress_url;
pub mod request_referrer;
