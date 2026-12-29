//! The trusted zone's decisions over one request, and what it keeps of the session. A request: whether it may leave
//! (`egress_policy`, over the facts `egress_url` reads off its address), the Origin and Referer it speaks with
//! (`request_referrer`), the header list the followed Chromium sends (`chrome_request`), and the CORS protocol over it
//! and its reply (`cors`, with the CORS-preflight fetch's judgement and cache in `cors_preflight`). The session: what is
//! known of its pages (`record_store`, whose records `groups` groups by endpoint), what the person's page sent, by
//! endpoint (`observed`, over the bodies `sent_body` reads, the path templates `template` makes, the operations
//! `operation` reads and the splits `splits` keeps), and what the person typed into the address bar (`omnibox`).

pub mod chrome_request;
pub mod clear_site_data;
pub mod cors;
pub mod cors_preflight;
pub mod egress_policy;
pub mod egress_url;
pub mod followed_chromium;
mod forms;
pub mod groups;
pub mod json_fields;
pub mod observed;
pub mod omnibox;
pub mod operation;
pub mod orb;
pub mod record_store;
pub mod request_referrer;
pub mod sent_body;
pub mod splits;
pub mod strict_transport;
pub mod subresource_integrity;
pub mod template;
