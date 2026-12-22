//! A fire-verified finding the engine stated (solver/solve.h's solve_json_array keys, one line of
//! qjs_record_take) read into the solver panel's Findings row. A member of another shape refuses the row.

use apiclient_view::identity::{Identity, Kind};
use apiclient_view::surface::{FindingDelivery, FindingRow, LeftRequest, RecordClass};
use serde_json::{Map, Value};

use crate::api_row::{assumption_set, input_rows, url_authority};
use crate::egress_policy::destination_signal;
use crate::row_json::{Read, count, member, object, str_of, text_if, texts};

/// solve.c's SINKS name of the request class: a request an attacker source sends to an origin it chooses.
const REQUEST_SINK: &str = "request";

/// The source's declared delivery `o` states (solve.c's emit_delivery keys), which a finding and a parked search
/// write alike.
pub fn delivery(o: &Map<String, Value>) -> Read<FindingDelivery> {
    let json_if = |key: &str| o.get(key).map(Value::to_string);
    Ok(FindingDelivery {
        kind: text_if(o, "delivery")?,
        prefix: text_if(o, "deliveryPrefix")?,
        key: text_if(o, "deliveryKey")?,
        source_encodes: text_if(o, "sourceEncodes")?,
        source_delivers: text_if(o, "sourceDelivers")?,
        message_routes: o
            .get("messageRoutes")
            .map(|v| texts(v, "messageRoutes"))
            .transpose()?,
        attacker_policy: text_if(o, "attackerPolicy")?,
        precondition: text_if(o, "precondition")?,
        principal_demand: text_if(o, "principalDemand")?,
        principal_pins: json_if("principalPins"),
        origin_candidates: json_if("originCandidates"),
    })
}

/// solve.h's `requestLeft`, present exactly on a request finding, with the egress signals computed from it. A
/// member outside the words the engine spells for a request that left is refused by name.
fn request_left(class: RecordClass, o: &Map<String, Value>) -> Read<Option<LeftRequest>> {
    let v = match (class, o.get("requestLeft")) {
        (RecordClass::RequestFinding, Some(v)) => v,
        (RecordClass::RequestFinding, None) => {
            return Err("a request finding states no `requestLeft`".to_owned());
        }
        (_, None) => return Ok(None),
        (_, Some(_)) => return Err("a sink finding states a `requestLeft`".to_owned()),
    };
    let r = object(v, "requestLeft")?;
    let word = |key: &str, words: &[&str]| -> Read<String> {
        let w = str_of(r, key)?;
        if words.contains(&w.as_str()) {
            Ok(w)
        } else {
            Err(format!("`requestLeft.{key}` `{w}` is none of {words:?}"))
        }
    };
    let method = str_of(r, "method")?;
    if method.is_empty() {
        return Err("`requestLeft.method` is empty".to_owned());
    }
    let url = str_of(r, "url")?;
    let address_class = word("addressClass", &["concrete", "example"])?;
    let destination = str_of(r, "destination")?;
    Ok(Some(LeftRequest {
        url_authority: url_authority(&address_class, &url),
        destination_signal: destination_signal(&destination),
        credentials: word("credentials", &["omit", "same-origin", "include"])?,
        method,
        url,
        address_class,
        destination,
    }))
}

/// Whether an open step of `attack` states a `serverClaim`, whose one word is `same-document`.
fn server_claim(attack: &Value) -> Read<bool> {
    let Value::Array(steps) = attack else {
        return Err("`attack` is no array".to_owned());
    };
    let mut claims = false;
    for claim in steps.iter().filter_map(|s| s.get("serverClaim")) {
        if claim != "same-document" {
            return Err(format!("`attack` states the server claim {claim}"));
        }
        claims = true;
    }
    Ok(claims)
}

/// How many things the PoC `o` states rests on besides the payload's delivery: the state its path assumed, the
/// victim's acts, the source its delivery needs set beforehand, the sources it pins and each step that claims
/// what the server answers.
pub fn relies_on(o: &Map<String, Value>) -> usize {
    let listed = |key: &str| o.get(key).and_then(Value::as_array).map_or(0, Vec::len);
    listed("assumes")
        + listed("acts")
        + listed("pinnedSources")
        + usize::from(o.contains_key("precondition"))
        + o.get("attack").and_then(Value::as_array).map_or(0, |s| {
            s.iter().filter(|s| s.get("serverClaim").is_some()).count()
        })
}

/// The class a fire of a search into `sink` files.
pub fn class_of(sink: &str) -> RecordClass {
    if sink == REQUEST_SINK {
        RecordClass::RequestFinding
    } else {
        RecordClass::SinkFinding
    }
}

/// The row `o` stated, in `partition`; its identity is a finding's.
pub fn read(partition: &str, identity: Identity, o: &Map<String, Value>) -> Read<FindingRow> {
    if identity.kind != Kind::Finding {
        return Err("a Findings row whose identity is not a finding's".to_owned());
    }
    let sink = str_of(o, "sink")?;
    let class = class_of(&sink);
    let json_if = |key: &str| o.get(key).map(Value::to_string);
    Ok(FindingRow {
        partition: partition.to_owned(),
        identity,
        class,
        sink,
        source: str_of(o, "source")?,
        poc: str_of(o, "poc")?,
        fires_on: str_of(o, "firesOn")?,
        request: request_left(class, o)?,
        searched: count(o, "searched")?,
        delivery_probed: o
            .contains_key("deliveryProbed")
            .then(|| count(o, "deliveryProbed"))
            .transpose()?,
        delivery: delivery(o)?,
        pinned_sources: json_if("pinnedSources"),
        acts: json_if("acts"),
        assumes: assumption_set(member(o, "assumes")?)?,
        input_class: input_rows(member(o, "inputClass")?)?,
        server_claim: server_claim(member(o, "attack")?)?,
        attack: member(o, "attack")?.to_string(),
        recipe_digest: str_of(o, "recipeDigest")?,
        recipe: str_of(o, "recipe")?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use apiclient_view::surface::{InputClass, UrlAuthority};

    fn row(sink: &str, left: Option<Value>) -> Map<String, Value> {
        let mut v = serde_json::json!({"sink": sink, "source": "location.hash", "poc": "x", "firesOn": "request",
                                       "searched": 1, "assumes": [], "attack": [], "recipeDigest": "ab",
                                       "recipe": "00",
                                       "inputClass": [{"source": "location.hash", "class": "domain"}]});
        if let Some(l) = left {
            v["requestLeft"] = l;
        }
        v.as_object().expect("an object").clone()
    }

    fn read_row(o: &Map<String, Value>) -> Read<FindingRow> {
        let identity = Identity {
            kind: Kind::Finding,
            digest: 1,
        };
        read("https://a.test", identity, o)
    }

    fn left(destination: &str, credentials: &str, url: &str, class: &str) -> Value {
        serde_json::json!({"method": "POST", "url": url, "addressClass": class, "destination": destination,
                           "credentials": credentials})
    }

    /// A request finding states the request that left, and the zone computes its destination and URL-authority
    /// signals as the egress decision does: a script-like destination is `program`, fetch()'s empty one `value`,
    /// and an authority marker counts only in a concrete address.
    #[test]
    fn a_request_finding_states_the_request_that_left() {
        let signed = "https://attacker.test/o?X-Amz-Signature=1";
        let f = read_row(&row(
            "request",
            Some(left("script", "omit", signed, "concrete")),
        ))
        .expect("a request finding with its request");
        let r = f.request.expect("the request that left");
        assert_eq!(
            (
                r.method.as_str(),
                r.destination_signal,
                r.credentials.as_str()
            ),
            ("POST", "program", "omit")
        );
        assert!(matches!(r.url_authority, UrlAuthority::Found(_)));
        let r = read_row(&row(
            "request",
            Some(left("", "include", signed, "example")),
        ))
        .unwrap()
        .request
        .unwrap();
        assert_eq!(r.destination_signal, "value");
        assert_eq!(r.url_authority, UrlAuthority::Unknown);
        assert_eq!(read_row(&row("html", None)).unwrap().request, None);
    }

    /// A finding states the one assumption set its fired path rested on, each kind one of flow.c's three words,
    /// and its input classes; a row with no `assumes`, a kind outside them, or no `inputClass` is refused.
    #[test]
    fn a_finding_states_its_assumed_state() {
        let mut o = row("html", None);
        o["assumes"] = serde_json::json!([{"kind": "absent-arm", "name": "window.__x"}]);
        let f = read_row(&o).expect("a finding with an assumption");
        assert_eq!(
            f.assumes
                .iter()
                .map(|a| (a.kind.as_str(), a.name.as_str()))
                .collect::<Vec<_>>(),
            [("absent-arm", "window.__x")]
        );
        assert_eq!(f.input_class[0].class, InputClass::Domain);
        o["assumes"] = serde_json::json!([{"kind": "guess", "name": "x"}]);
        assert!(read_row(&o).expect_err("refused").contains("assumes.kind"));
        o.remove("assumes");
        assert!(read_row(&o).expect_err("refused").contains("assumes"));
        let mut o = row("html", None);
        o.remove("inputClass");
        assert!(read_row(&o).expect_err("refused").contains("inputClass"));
    }

    /// `requestLeft` is refused by name on the wrong class, absent on a request finding, or with a word the engine
    /// never spells for a request that left.
    #[test]
    fn request_left_is_refused_by_name() {
        let ok = || left("", "include", "https://attacker.test/", "concrete");
        let refused = |o: Map<String, Value>| read_row(&o).expect_err("refused");
        assert!(refused(row("request", None)).contains("requestLeft"));
        assert!(refused(row("html", Some(ok()))).contains("requestLeft"));
        let mut l = ok();
        l["credentials"] = Value::from("unplaced");
        assert!(refused(row("request", Some(l))).contains("requestLeft.credentials"));
        let mut l = ok();
        l["addressClass"] = Value::from("unknown");
        assert!(refused(row("request", Some(l))).contains("requestLeft.addressClass"));
        let mut l = ok();
        l.as_object_mut().unwrap().remove("destination");
        assert!(refused(row("request", Some(l))).contains("destination"));
        let mut l = ok();
        l["method"] = Value::from("");
        assert!(refused(row("request", Some(l))).contains("requestLeft.method"));
    }
}
