//! The trusted zone's decisions over one request: whether it may leave (`egress_policy`, over the facts
//! `egress_url` reads off its address), the Origin and Referer it speaks with (`request_referrer`), the header
//! list the followed Chromium sends (`chrome_request`), the CORS protocol over it and its reply (`cors`, with the
//! CORS-preflight fetch's judgement and cache in `cors_preflight`), and the
//! engine's statement of what it is owed (`pending`, and `xhr_send` for an XMLHttpRequest's fetch); the
//! merged surface of every document and session (`record_store`, whose API and Findings rows `api_row` and `finding_row` read over `row_json`, and whose records `groups` groups by
//! endpoint); and what the person typed into the address
//! bar (`omnibox`); and what the person's page sent, by endpoint (`observed`, over the bodies `sent_body` reads and
//! the path templates `template` makes, the operations `operation` reads and the
//! splits `splits` keeps).

pub mod api_row;
pub mod body_row;
pub mod chrome_request;
pub mod cors;
pub mod cors_preflight;
pub mod document_name;
pub mod egress_policy;
pub mod egress_url;
pub mod entry_row;
pub mod finding_row;
pub mod followed_chromium;
pub mod groups;
pub mod observed;
pub mod omnibox;
pub mod operation;
pub mod parked_row;
pub mod pending;
pub mod record_store;
pub mod request_referrer;
pub mod row_json;
pub mod sent_body;
pub mod shape;
pub mod splits;
pub mod state_chain;
pub mod subresource_integrity;
pub mod template;
pub mod xhr_send;
