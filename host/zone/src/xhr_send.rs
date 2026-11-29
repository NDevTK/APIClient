//! What the engine asks the zone to fetch for an XMLHttpRequest: the JSON record after `xhr.send<TAB>` on a
//! `qjs_host_requests` line (xml_http_request.c's xhr_request_op), which is XHR §3.5.6 The send() method's
//! step 6 request. The engine is untrusted, so every member is checked against its vocabulary and a record
//! outside the grammar is refused, never believed.

use crate::egress_policy::{Body, Bytes, Driven, Pinned, Reach};
use crate::pending::{Content, REFERRER_POLICIES, is_token};

/// XHR §3.5.6 step 6's request as the engine states it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct XhrSend {
    pub method: String,
    pub url: String,
    /// `include` when the object's cross-origin credentials is true, else `same-origin`.
    pub credentials: &'static str,
    /// Set when the object's upload listener is true (step 5).
    pub use_cors_preflight: bool,
    /// `no-referrer` or a URL: Fetch §2.2.5's `client`, spelled as the asking document's referrer source.
    pub referrer: String,
    /// Referrer Policy §3's policy, the empty string included.
    pub referrer_policy: String,
    pub provenance: Reach,
    pub pinned: Pinned,
    pub driven: Driven,
    pub address: Bytes,
    pub content: Content,
}

impl XhrSend {
    /// The record's JSON, or the clause that refuses it.
    pub fn parse(json: &str) -> Result<XhrSend, String> {
        let v: serde_json::Value = serde_json::from_str(json)
            .map_err(|e| format!("an xhr.send record is not JSON: {e}"))?;
        let word = |k: &str| -> Result<&str, String> {
            v.get(k)
                .and_then(serde_json::Value::as_str)
                .ok_or_else(|| format!("an xhr.send record states no `{k}`"))
        };
        let bad = |k: &str, w: &str| Err(format!("an xhr.send record's `{k}` is `{w}`"));
        let method = word("method")?;
        if !is_token(method) {
            return bad("method", method);
        }
        let url = word("url")?;
        if url.is_empty() {
            return bad("url", url);
        }
        // Step 6: "credentials mode: If this's cross-origin credentials is true, then `include`; otherwise
        // `same-origin`."
        let credentials = match word("credentials")? {
            "include" => "include",
            "same-origin" => "same-origin",
            w => return bad("credentials", w),
        };
        // Step 6: "mode: `cors`."
        let mode = word("mode")?;
        if mode != "cors" {
            return bad("mode", mode);
        }
        let Some(use_cors_preflight) = v.get("useCorsPreflight").and_then(|b| b.as_bool()) else {
            return Err("an xhr.send record states no use-CORS-preflight flag".to_owned());
        };
        let referrer = word("referrer")?;
        if referrer.is_empty() {
            return bad("referrer", referrer);
        }
        let referrer_policy = word("referrerPolicy")?;
        if !REFERRER_POLICIES.contains(&referrer_policy) {
            return bad("referrerPolicy", referrer_policy);
        }
        // No parser inserts an XMLHttpRequest, so its request is never `observed` (solver/engine.h's
        // engine_provenance_of_running_path).
        let provenance = match word("provenance")? {
            "derived" => Reach::Derived,
            "forced" => Reach::Forced,
            w => return bad("provenance", w),
        };
        let pinned = match word("pinned")? {
            "pinned" => Pinned::Pinned,
            "unpinned" => Pinned::Unpinned,
            w => return bad("pinned", w),
        };
        let driven = match word("driven")? {
            "driven" => Driven::Driven,
            "undriven" => Driven::Undriven,
            w => return bad("driven", w),
        };
        let address = match word("address")? {
            "concrete" => Bytes::Concrete,
            "example" => Bytes::Example,
            "unknown" => Bytes::Unknown,
            w => return bad("address", w),
        };
        let content = Content::of_record(&v)?;
        // Step 3: a `GET` or `HEAD` request's body is null.
        if matches!(method, "GET" | "HEAD") && content.body_class != Body::None {
            return Err(format!("an xhr.send record's {method} carries a body"));
        }
        Ok(XhrSend {
            method: method.to_owned(),
            url: url.to_owned(),
            credentials,
            use_cors_preflight,
            referrer: referrer.to_owned(),
            referrer_policy: referrer_policy.to_owned(),
            provenance,
            pinned,
            driven,
            address,
            content,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const REC: &str = r#"{"method":"POST","url":"https://a.test/x","credentials":"include","mode":"cors","useCorsPreflight":true,"referrer":"https://a.test/","referrerPolicy":"","provenance":"derived","pinned":"unpinned","driven":"undriven","address":"concrete","headers":[["X-A","1","concrete"]],"body":"YQ==","bodyClass":"concrete"}"#;

    #[test]
    fn grammar() {
        let x = XhrSend::parse(REC).unwrap();
        assert_eq!(x.credentials, "include");
        assert!(x.use_cors_preflight);
        assert_eq!(x.content.body.as_deref(), Some(&b"a"[..]));
        assert_eq!(x.content.headers.len(), 1);
        assert!(XhrSend::parse(&REC.replace("\"cors\"", "\"no-cors\"")).is_err());
        assert!(XhrSend::parse(&REC.replace("\"include\"", "\"omit\"")).is_err());
        assert!(XhrSend::parse(&REC.replace("\"derived\"", "\"observed\"")).is_err());
        assert!(XhrSend::parse(&REC.replace("\"useCorsPreflight\":true,", "")).is_err());
        assert!(XhrSend::parse(&REC.replace("POST", "GET")).is_err());
        assert!(XhrSend::parse(&REC.replace("\"YQ==\"", "null")).is_err());
        let g = REC
            .replace("POST", "GET")
            .replace("\"YQ==\"", "null")
            .replace("\"bodyClass\":\"concrete\"", "\"bodyClass\":\"none\"");
        assert!(XhrSend::parse(&g).unwrap().content.body.is_none());
    }
}
