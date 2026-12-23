//! An endpoint record the engine stated (solver/endpoint.h's record keys, one line of qjs_record_take) read into
//! the solver panel's API row. The row is input: a member of another shape refuses the whole row with the reason,
//! and nothing absent is defaulted. The one fact the zone adds is the URL-authority signal, computed by the
//! egress decision's own reader of an address.

use std::collections::BTreeMap;
use std::sync::Arc;

use apiclient_view::assumptions::{AssumptionLog, Assumptions, Fact, FactList};
use apiclient_view::body::{Composed, NodeValue};
use apiclient_view::endpoint::{Operation, RequestKind};
use apiclient_view::identity::{Identity, Kind};
use apiclient_view::surface::{
    AddressRoot, ApiRow, Assumed, Assumption, AttackerPart, AttackerRoots, Body, BodyContent,
    Bound, Delivery, Domain, Example, Header, InputClass, LooseEq, Needs, Over, Param, PartKind,
    Predicate, Proof, Provenance, RecordClass, Root, Segment, SentHere, SourceInput, UrlAuthority,
    Verification, Witness,
};
use serde_json::{Map, Value};

use crate::egress_policy::method_is_safe;

use crate::egress_url::EgressUrl;
use crate::row_json::{
    Read, array, bool_of, count, flag, member, object, str_of, text, text_if, texts, texts_if,
};
use crate::{body_row, operation, sent_body, shape};

/// The URL-authority signal of `address` of class `class`: egress_url's marker where the address is concrete
/// and parses, unknown otherwise, since a miss is not a fact in the deny direction.
pub fn url_authority(class: &str, address: &str) -> UrlAuthority {
    match (class, EgressUrl::read(address)) {
        ("concrete", Ok(u)) => u
            .authority
            .map_or(UrlAuthority::Unknown, |m| UrlAuthority::Found(m.to_owned())),
        _ => UrlAuthority::Unknown,
    }
}

fn address_root(v: &Value) -> Read<AddressRoot> {
    match v {
        Value::Null => Ok(AddressRoot::Concrete),
        Value::Bool(false) => Ok(AddressRoot::Unrooted),
        Value::String(s) => Ok(AddressRoot::Sources(s.clone())),
        _ => Err("`addressRoot` is not null, false or a string".to_owned()),
    }
}

fn attacker(v: &Value) -> Read<Option<AttackerRoots>> {
    if *v == Value::Bool(false) {
        return Ok(None);
    }
    let o = object(v, "attackerRooted")?;
    let headers = match o.get("headers") {
        None => Vec::new(),
        Some(h) => object(h, "attackerRooted.headers")?
            .iter()
            .map(|(k, r)| Ok((k.clone(), text(r, "attackerRooted.headers")?)))
            .collect::<Read<_>>()?,
    };
    let roots = AttackerRoots {
        address: o
            .get("address")
            .map(|a| text(a, "attackerRooted.address"))
            .transpose()?,
        headers,
        body: texts_if(o, "body")?,
        victim_act: bool_of(o, "victimAct")?,
    };
    if roots.address.is_none() && roots.headers.is_empty() && roots.body.is_empty() {
        return Err("`attackerRooted` marks no piece".to_owned());
    }
    Ok(Some(roots))
}

fn needs(v: &Value) -> Read<Option<Needs>> {
    if *v == Value::Bool(false) {
        return Ok(None);
    }
    let o = object(v, "attackerNeeds")?;
    Ok(Some(Needs {
        common: bool_of(o, "common")?,
        deliveries: deliveries(member(o, "deliveries")?, "attackerNeeds.deliveries")?,
    }))
}

fn deliveries(v: &Value, name: &str) -> Read<Vec<Delivery>> {
    array(v, name)?
        .iter()
        .map(|d| {
            let d = object(d, name)?;
            Ok(Delivery {
                victim_act: bool_of(d, "victimAct")?,
                sources: member(d, "sources")?.to_string(),
            })
        })
        .collect()
}

fn part(v: &Value, attacker: bool) -> Read<AttackerPart> {
    let o = object(v, "attackerPart")?;
    let row = AttackerPart {
        part: match str_of(o, "part")?.as_str() {
            "shaped" => PartKind::Shaped,
            "triggered" => PartKind::Triggered,
            "unproven" => PartKind::Unproven,
            "opened" => PartKind::Opened,
            "none" => PartKind::None,
            word => return Err(format!("`attackerPart.part` `{word}` is no part")),
        },
        victim_act: match member(o, "victimAct")? {
            Value::Null => None,
            Value::Bool(b) => Some(*b),
            _ => return Err("`attackerPart.victimAct` is not null, true or false".to_owned()),
        },
        triggers: deliveries(member(o, "triggers")?, "attackerPart.triggers")?,
    };
    if (row.part == PartKind::Shaped) != attacker {
        return Err("`attackerPart` and `attackerRooted` disagree".to_owned());
    }
    if matches!(row.part, PartKind::Triggered | PartKind::Unproven) && row.triggers.is_empty() {
        return Err("`attackerPart` states a trigger and none is named".to_owned());
    }
    Ok(row)
}

/// The kinds of a priced decision (solver/flow.h's flow_priced_token).
const CONDITIONS: [&str; 2] = ["absent-arm", "environment-arm"];

fn assumption(a: &Map<String, Value>) -> Read<Assumption> {
    let kind = str_of(a, "kind")?;
    if !CONDITIONS.contains(&kind.as_str()) {
        return Err(format!("`assumes.kind` `{kind}` is no condition"));
    }
    Ok(Assumption {
        kind,
        name: str_of(a, "name")?,
    })
}

/// A set of `log` named by its number, null for the empty one.
fn set(v: &Value, log: &AssumptionLog, list: FactList) -> Read<Assumptions> {
    let n = if v.is_null() { 0 } else { number(v, "set")? };
    log.set(n, list)
}

fn assumes(v: &Value, log: &AssumptionLog) -> Read<Option<Vec<Assumptions>>> {
    if v.is_null() {
        return Ok(None);
    }
    array(v, "assumes")?
        .iter()
        .map(|v| set(v, log, FactList::Priced))
        .collect::<Read<_>>()
        .map(Some)
}

/// A number a line states or names, from 1.
fn number(v: &Value, what: &str) -> Read<u64> {
    v.as_u64()
        .filter(|n| *n > 0)
        .ok_or_else(|| format!("`{what}` is not a number from 1"))
}

/// A `{fact, ...}` line (endpoint.h's endpoint_facts_json) into `log`.
pub fn fact_line(o: &Map<String, Value>, log: &AssumptionLog) -> Read<()> {
    let fact = if o.contains_key("name") {
        Fact::Priced(assumption(o)?)
    } else {
        Fact::Assumed(assumed(o)?)
    };
    log.state_fact(number(member(o, "fact")?, "fact")?, fact)
}

/// A `{set, from, fact}` line into `log`.
pub fn set_line(o: &Map<String, Value>, log: &AssumptionLog) -> Read<()> {
    let from = match member(o, "from")? {
        Value::Null => 0,
        v => number(v, "from")?,
    };
    log.state_set(
        number(member(o, "set")?, "set")?,
        from,
        number(member(o, "fact")?, "fact")?,
    )
}

/// What a `{witness, of, ...}` line says of its witness: what the sighting is, None for one no flow stood at, or that
/// another took its place.
#[derive(Clone)]
pub enum Stated {
    Is(Option<Arc<Witness>>),
    Superseded,
}

/// A `{witness, of, ...}` line: the witness's number in the record `of` names, and what is said of it.
pub fn witness_line(o: &Map<String, Value>, log: &AssumptionLog) -> Read<(Identity, u64, Stated)> {
    let at = member(o, "witness")?
        .as_u64()
        .ok_or("`witness` is not a number")?;
    let of = str_of(o, "of")?;
    let of = Identity::parse(&of).ok_or("`of` is no identity novelty.h spells")?;
    let w = match (o.get("asked"), o.get("superseded")) {
        (Some(Value::Bool(false)), None) if o.len() == 3 => Stated::Is(None),
        (None, Some(Value::Bool(true))) if o.len() == 3 => Stated::Superseded,
        (None, None) => Stated::Is(Some(Arc::new(witness(o, log)?))),
        _ => {
            return Err(
                "`asked` or `superseded` is stated beside a witness's members, or not as false and true"
                    .to_owned(),
            );
        }
    };
    Ok((of, at, w))
}

/// endpoint.h's `inputClass`: null where no flow composed a sighting.
fn input_class(v: &Value) -> Read<Option<Vec<SourceInput>>> {
    if v.is_null() {
        return Ok(None);
    }
    input_rows(v).map(Some)
}

/// An `inputClass` array (endpoint.h's grammar, which a finding shares), refused unless sorted by source bytewise
/// with no source twice.
pub fn input_rows(v: &Value) -> Read<Vec<SourceInput>> {
    let rows = array(v, "inputClass")?
        .iter()
        .map(|r| {
            let r = object(r, "inputClass")?;
            let class = str_of(r, "class")?;
            Ok(SourceInput {
                source: str_of(r, "source")?,
                class: InputClass::from_token(&class)
                    .ok_or_else(|| format!("`inputClass.class` `{class}` is none of the four"))?,
            })
        })
        .collect::<Read<Vec<_>>>()?;
    if rows.windows(2).any(|w| w[0].source >= w[1].source) {
        return Err("`inputClass` is not sorted by source or names one twice".to_owned());
    }
    Ok(rows)
}

/// One end of `bounds`: at most one of the inclusive and the exclusive keyword.
fn bound(o: &Map<String, Value>, inclusive: &str, exclusive: &str) -> Read<Option<Bound>> {
    let at = |key: &str, inclusive: bool| -> Read<Option<Bound>> {
        o.get(key)
            .map(|n| match n {
                Value::Number(n) => Ok(Bound {
                    value: n.to_string(),
                    inclusive,
                }),
                _ => Err(format!("`bounds.{key}` is not a number")),
            })
            .transpose()
    };
    match (at(inclusive, true)?, at(exclusive, false)?) {
        (Some(_), Some(_)) => Err(format!("`bounds` holds both {inclusive} and {exclusive}")),
        (a, b) => Ok(a.or(b)),
    }
}

/// The claims `o` states of a value (solver/body_node.h's `domain`, whose keys a param's own object holds).
pub fn domain(o: &Map<String, Value>) -> Read<Domain> {
    let list = |key: &str| -> Read<&[Value]> {
        o.get(key)
            .map_or(Ok(&[]), |v| Ok(array(v, key)?.as_slice()))
    };
    let (minimum, maximum) = match o.get("bounds") {
        None => (None, None),
        Some(b) => {
            let b = object(b, "bounds")?;
            (
                bound(b, "minimum", "exclusiveMinimum")?,
                bound(b, "maximum", "exclusiveMaximum")?,
            )
        }
    };
    let length = |key: &str| o.contains_key(key).then(|| count(o, key)).transpose();
    Ok(Domain {
        excludes: texts_if(o, "excludes")?,
        minimum,
        maximum,
        predicates: list("predicates")?
            .iter()
            .map(|p| {
                let p = object(p, "predicates")?;
                Ok(Predicate {
                    method: str_of(p, "method")?,
                    arguments: texts(member(p, "arguments")?, "predicates.arguments")?,
                    holds: bool_of(p, "holds")?,
                })
            })
            .collect::<Read<_>>()?,
        loosely_equals: list("looselyEquals")?
            .iter()
            .map(|l| {
                let l = object(l, "looselyEquals")?;
                Ok(LooseEq {
                    value: str_of(l, "value")?,
                    kind: str_of(l, "type")?,
                })
            })
            .collect::<Read<_>>()?,
        input_type: text_if(o, "inputType")?,
        pattern: text_if(o, "pattern")?,
        min_length: length("minLength")?,
        max_length: length("maxLength")?,
        required: o.contains_key("required") && bool_of(o, "required")?,
        options: list("options")?
            .iter()
            .map(|x| {
                let x = object(x, "options")?;
                Ok((str_of(x, "value")?, str_of(x, "label")?))
            })
            .collect::<Read<_>>()?,
    })
}

fn param(v: &Value, provenance: Provenance) -> Read<Param> {
    let o = object(v, "params")?;
    Ok(Param {
        name: str_of(o, "name")?,
        location: str_of(o, "location")?,
        value_class: str_of(o, "valueClass")?,
        examples: texts(member(o, "validValues")?, "validValues")?
            .into_iter()
            .map(|text| Example { text, provenance })
            .collect(),
        domain: domain(o)?,
    })
}

fn body(o: &Map<String, Value>) -> Read<Option<Body>> {
    let mime = text_if(o, "bodyMime")?;
    let content = match (o.get("body"), text_if(o, "bodyBase64")?) {
        (Some(b), None) => BodyContent::Composed(body_row::read(b)?),
        (None, Some(sent)) => BodyContent::Sent(sent),
        (Some(_), Some(_)) => return Err("a body states a structure and unread bytes".to_owned()),
        (None, None) if mime.is_some() => return Err("`bodyMime` with no body".to_owned()),
        (None, None) => return Ok(None),
    };
    Ok(Some(Body { mime, content }))
}

/// An assumed decision's `over`, refused when empty, out of concolic.h's order, repeated or unknown.
fn over(v: &Value) -> Read<Vec<Over>> {
    let over = array(v, "over")?
        .iter()
        .map(|w| {
            let w = text(w, "over")?;
            Over::from_token(&w).ok_or_else(|| format!("`over` `{w}` is neither of the two"))
        })
        .collect::<Read<Vec<_>>>()?;
    if over.is_empty() || over.windows(2).any(|w| w[0] >= w[1]) {
        return Err("`over` is empty, out of order or names one twice".to_owned());
    }
    Ok(over)
}

fn assumed(o: &Map<String, Value>) -> Read<Assumed> {
    if o.contains_key("source") {
        return Ok(Assumed::Pin {
            source: str_of(o, "source")?,
            value: str_of(o, "value")?,
            kind: str_of(o, "kind")?,
        });
    }
    let decision = str_of(o, "decision")?;
    let over = over(member(o, "over")?)?;
    match (o.get("taken"), o.get("completion")) {
        (Some(t), None) => Ok(Assumed::Branch {
            decision,
            taken: flag(t, "taken")?,
            over,
        }),
        (None, Some(c)) => Ok(Assumed::Outcome {
            decision,
            completion: c.as_i64().ok_or("`completion` is not an integer")?,
            over,
        }),
        _ => Err("an assumed decision states neither `taken` nor `completion`".to_owned()),
    }
}

fn witness(o: &Map<String, Value>, log: &AssumptionLog) -> Read<Witness> {
    let verification = match str_of(o, "verification")?.as_str() {
        "no-candidate" => Verification::NoCandidate,
        "candidate" => Verification::Candidate,
        "verified" => Verification::Verified,
        other => {
            return Err(format!(
                "`verification` {other:?} is not one of its three words"
            ));
        }
    };
    let proof = match (o.get("proofRefused"), o.get("attack")) {
        (Some(r), None) => Some(Proof::Refused(text(r, "proofRefused")?)),
        (None, Some(a)) => Some(Proof::Proven {
            attack: a.to_string(),
            recipe_digest: str_of(o, "recipeDigest")?,
            recipe: str_of(o, "recipe")?,
        }),
        (None, None) => None,
        (Some(_), Some(_)) => return Err("a witness states a proof and its refusal".to_owned()),
    };
    if proof.is_some() != (verification == Verification::Verified) {
        return Err("a proof on a witness that is not verified, or none on one that is".to_owned());
    }
    let acts = member(o, "acts")?;
    let assumed = set(member(o, "set")?, log, FactList::Assumed)?;
    Ok(Witness {
        relies: acts.as_array().map_or(0, Vec::len) + assumed.assumed().len(),
        verification,
        world: str_of(o, "world")?,
        work: member(o, "work")?
            .as_u64()
            .ok_or("`work` is not a coordinate")?,
        acts: match acts {
            Value::Null => None,
            Value::Array(_) => Some(acts.to_string()),
            _ => return Err("`acts` is not null or an array".to_owned()),
        },
        assumed,
        proof,
    })
}

/// endpoint.c's `addressSpans`, at the record's `provenance`, refused unless their texts spell `address`.
fn spans(v: &Value, address: &str, provenance: Provenance) -> Read<Vec<Segment>> {
    let spans = array(v, "addressSpans")?
        .iter()
        .map(|s| {
            let o = object(s, "addressSpans")?;
            let text = str_of(o, "text")?;
            let root = match o.get("root") {
                None if o.len() == 1 => Root::Literal,
                None => return Err("a literal address span carries other members".to_owned()),
                Some(Value::Bool(false)) if !bool_of(o, "attackerSource")? => Root::Unsourced,
                Some(Value::Bool(false)) => {
                    return Err("an unsourced address span names an attacker source".to_owned());
                }
                Some(r) if bool_of(o, "attackerSource")? => Root::Attacker(text_root(r)?),
                Some(r) => Root::Other(text_root(r)?),
            };
            Ok(Segment {
                text,
                provenance,
                root,
            })
        })
        .collect::<Read<Vec<_>>>()?;
    if spans.iter().map(|s| s.text.as_str()).collect::<String>() != address {
        return Err("`addressSpans` do not spell `url`".to_owned());
    }
    Ok(spans)
}

fn text_root(v: &Value) -> Read<String> {
    text(v, "addressSpans.root")
}

/// The names of the documents the record `o` states asked for it.
pub fn documents(o: &Map<String, Value>) -> Read<Vec<String>> {
    texts(member(o, "documents")?, "documents")
}

/// The operations the example of a body states: of a structure its leaves' examples, and of one text the structure the
/// text is.
fn by_example(body: Option<&Body>) -> Vec<Operation> {
    let Some(BodyContent::Composed(c)) = body.map(|b| &b.content) else {
        return Vec::new();
    };
    let of = |c: &Composed| -> Vec<Operation> {
        let stated = operation::of(Some(c), &[]).into_iter();
        stated.map(|s| s.operation).collect()
    };
    let NodeValue::Leaf(leaf) = &c.nodes[0].value else {
        return of(c);
    };
    let text: Option<String> = leaf.spans.iter().map(|s| s.text.as_deref()).collect();
    match text.map(|t| sent_body::read(None, t.as_bytes()).content) {
        Some(BodyContent::Composed(c)) => of(&c),
        _ => Vec::new(),
    }
}

/// The record `o` stated, in `partition`; its identity is an endpoint's.
pub fn read(
    partition: &str,
    identity: Identity,
    o: &Map<String, Value>,
    log: &AssumptionLog,
) -> Read<ApiRow> {
    if identity.kind != Kind::Endpoint {
        return Err("an API row whose identity is not an endpoint's".to_owned());
    }
    let provenance = Provenance::of_token(&str_of(o, "provenance")?)
        .ok_or("`provenance` is not one of its three words")?;
    let attacker = attacker(member(o, "attackerRooted")?)?;
    let address = str_of(o, "url")?;
    let address_class = str_of(o, "addressClass")?;
    let headers = match o.get("headers") {
        None => Vec::new(),
        Some(h) => object(h, "headers")?
            .iter()
            .map(|(k, v)| {
                let value = shape::spans(&text(v, "headers")?);
                Ok(Header {
                    name: k.clone(),
                    value,
                })
            })
            .collect::<Read<_>>()?,
    };
    let credentials = array(member(o, "credentials")?, "credentials")?
        .iter()
        .map(|c| match c {
            Value::Null => Ok(None),
            Value::String(s) => Ok(Some(s.clone())),
            _ => Err("a `credentials` member is not a string or null".to_owned()),
        })
        .collect::<Read<_>>()?;
    let body = body(o)?;
    let stated = array(member(o, "operations")?, "operations")?
        .iter()
        .map(|v| {
            let v = object(v, "operations")?;
            Ok(Operation {
                member: str_of(v, "member")?,
                value: str_of(v, "value")?,
            })
        })
        .collect::<Read<Vec<_>>>()?;
    let operations = if stated.is_empty() {
        by_example(body.as_ref())
    } else {
        stated.clone()
    };
    let part = part(member(o, "attackerPart")?, attacker.is_some())?;
    let safe_method = method_is_safe(&str_of(o, "method")?);
    Ok(ApiRow {
        partition: partition.to_owned(),
        identity,
        class: if attacker.is_some() || (part.part == PartKind::Triggered && !safe_method) {
            RecordClass::SecurityApi
        } else {
            RecordClass::PlainApi
        },
        kind: RequestKind::of_token(&str_of(o, "kind")?)
            .ok_or("`kind` is none of endpoint.h's ENDPOINT_KINDS")?,
        method: str_of(o, "method")?,
        url_authority: url_authority(&address_class, &address),
        address_spans: spans(member(o, "addressSpans")?, &address, provenance)?,
        address,
        resolved: match member(o, "resolved")? {
            Value::Null => None,
            v => Some(text(v, "resolved")?),
        },
        operations_by_example: stated.is_empty() && !operations.is_empty(),
        operations,
        provenance,
        driven: bool_of(o, "driven")?,
        door: str_of(o, "door")?,
        address_class,
        witness_class: str_of(o, "witnessClass")?,
        address_root: address_root(member(o, "addressRoot")?)?,
        attacker,
        credentials,
        destinations: texts(member(o, "destinations")?, "destinations")?,
        needs: needs(member(o, "attackerNeeds")?)?,
        part,
        safe_method,
        assumes: assumes(member(o, "assumes")?, log)?,
        input_class: input_class(member(o, "inputClass")?)?,
        params: array(member(o, "params")?, "params")?
            .iter()
            .map(|p| param(p, provenance))
            .collect::<Read<_>>()?,
        headers,
        body,
        sent_here: SentHere::default(),
        sightings: count(o, "sightings")?,
        witnesses: BTreeMap::new(),
    })
}
