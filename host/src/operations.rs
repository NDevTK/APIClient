//! Cross-agent operations (core/frame/remote_op.h's records): a `windowproxy.*` or `object.*` rendezvous one
//! instance asks of a document another instance holds, read as untrusted input, and the zone's table of the
//! operations it has handed to a performing instance, keyed by the rendezvous token it minted. The performing
//! instance answers each through its notices (`remoteop.answer`, `remoteop.exhausted`, `remoteop.retracted`),
//! which name a token; only a token this table holds, from the instance it was handed to, is relayed.

use std::collections::{BTreeMap, BTreeSet};

use apiclient_zone::egress_policy::Answerer;

use crate::pay::{PERSON_ROOT_NAME, ROOT_NAME};
use crate::registry::InstanceId;

/// HTML §7.2.1.3.1 CrossOriginProperties ( O )'s Window arm, the entries whose [[NeedsGetter]] is true: the
/// members a `windowproxy.get` may name, since the performing engine answers the getter branch alone
/// (remote_op.c). The methods (`close`, `focus`, `blur`, `postMessage`) and an array index are answered in the
/// asking agent and never cross as a get.
const CROSS_ORIGIN_GETTERS: [&str; 9] = [
    "window", "self", "location", "closed", "frames", "length", "top", "opener", "parent",
];

/// The verbs remote_op.c performs, with the fields each record carries at least (its `need`).
const VERBS: [(&str, usize); 14] = [
    ("windowproxy.get", 6),
    ("windowproxy.close", 5),
    ("windowproxy.beforeunload", 6),
    ("windowproxy.unload", 5),
    ("windowproxy.destroy", 5),
    ("windowproxy.beforeunloaded", 7),
    ("windowproxy.unloaded", 5),
    ("windowproxy.destroyed", 5),
    ("windowproxy.viewportintersection", 6),
    ("object.get", 7),
    ("object.set", 8),
    ("object.delete", 7),
    ("object.apply", 7),
    ("object.has", 7),
];

/// Whether a rendezvous op is a cross-agent operation, read off its verb.
pub fn is_operation(op: &str) -> bool {
    op.starts_with("windowproxy.") || op.starts_with("object.")
}

/// One operation record's transport fields, borrowed from the record.
#[derive(Debug)]
pub struct Operation<'a> {
    pub verb: &'a str,
    /// The document of the performing instance the operation is about.
    pub target: &'a str,
    /// The asking timeline's world vector (world.c's world_serialize).
    pub world: &'a str,
    /// The asking timeline's marks (solver/engine.h's engine_record_head).
    pub marks: &'a str,
}

/// The record `op` parsed, or the refusal naming what it breaks: a verb remote_op.c does not perform, a record
/// shorter than its verb's, or a `windowproxy.get` of a member CrossOriginProperties does not list, which the
/// performing engine would refuse with a crash rather than a completion.
pub fn parse(op: &str) -> Result<Operation<'_>, String> {
    let f: Vec<&str> = op.split('\t').collect();
    let Some(&(verb, need)) = VERBS.iter().find(|(v, _)| *v == f[0]) else {
        return Err(format!("blocked-operation:verb-unknown:{}", f[0]));
    };
    if f.len() < need || (verb.starts_with("windowproxy.") && f.len() != need) {
        return Err(format!("blocked-operation:fields:{verb}"));
    }
    if verb == "windowproxy.get" && !CROSS_ORIGIN_GETTERS.contains(&f[5]) {
        return Err("blocked-operation:not-cross-origin-accessible".to_owned());
    }
    // A check's unloadPromptShown, and its report's canceled, each `0` or `1` (remote_op.c's op_prompt_bits).
    if verb.starts_with("windowproxy.beforeunload") && f[5..].iter().any(|b| *b != "0" && *b != "1")
    {
        return Err(format!("blocked-operation:operand:{verb}"));
    }
    Ok(Operation {
        verb,
        target: f[1],
        world: f[2],
        marks: f[3],
    })
}

/// An operation's identity in the zone's answer record (answer_record.rs): its verb, the document it addresses
/// and its arguments, without the asking timeline's world vector, marks and addressee timeline. A WorldId is minted
/// from each instance's own counter (solver/world.h), so the person's instance and a solving one name a document's
/// timelines in unrelated forests and no addressee timeline of one is ever the other's. Document names are read in
/// the person's world's namespace (`observed_name`).
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct OperationAct {
    verb: String,
    document: String,
    arguments: Vec<String>,
}

impl OperationAct {
    /// The identity of `op`, a record `parse` read.
    pub fn of(op: &str) -> OperationAct {
        let f: Vec<&str> = op.split('\t').collect();
        assert!(
            f.len() >= 5,
            "an operation's identity was asked of a record parse did not read: {op:?}"
        );
        OperationAct {
            verb: f[0].to_owned(),
            document: observed_name(f[1]),
            arguments: f[5..].iter().map(|&a| observed_name(a)).collect(),
        }
    }
}

/// `name` in the person's world's namespace: a document of the solving trunk re-executing the person's world, whose
/// root is ROOT_NAME, is named as the person's document it re-executes. Every name derives from its creator's
/// (registry.rs's name_parent), so the two trees differ in their root alone. Any other text is itself.
fn observed_name(name: &str) -> String {
    match name.strip_prefix(ROOT_NAME) {
        Some(rest) if rest.is_empty() || rest.starts_with('.') => {
            format!("{PERSON_ROOT_NAME}{rest}")
        }
        _ => name.to_owned(),
    }
}

/// The name of the document of the solving trunk re-executing the person's document `name`: observed_name's
/// inverse. None for a name not under PERSON_ROOT_NAME.
pub fn replayed_name(name: &str) -> Option<String> {
    match name.strip_prefix(PERSON_ROOT_NAME) {
        Some(rest) if rest.is_empty() || rest.starts_with('.') => {
            Some(format!("{ROOT_NAME}{rest}"))
        }
        _ => None,
    }
}

/// Whether `completion`, a performer's answer in remote_object.c's completion grammar, means the same value in
/// every instance: a primitive, a symbol or a navigable, which cross by value or by document name. An object's
/// name is an index into the performing instance's own export table, so it answers nothing in another instance.
pub fn completion_portable(completion: &str) -> bool {
    let mut c = completion.chars();
    matches!(c.next(), Some('.' | '!'))
        && matches!(
            c.next(),
            Some('u' | 'N' | 'b' | 'n' | 's' | 'w' | 'g' | 'W')
        )
}

/// An operation handed to a performing instance, which its notices answer under the token.
pub struct Handed {
    pub asker: InstanceId,
    /// The asking instance's rendezvous id, which its answers are written to.
    pub req: u32,
    /// The asking document's name, for a re-ask after a retraction.
    pub asker_doc: String,
    pub record: String,
    pub performer: InstanceId,
    /// Who answers it, the egress decision's answerer; the person's completion is kept in the answer record.
    pub answerer: Answerer,
    /// The performing timelines that have answered, by world: one timeline answers one question once.
    pub by: Vec<String>,
    /// The asking flow's reply clock (solver/engine.h's engine_notice_clock), which places a re-ask's due point.
    pub clock: u64,
}

#[derive(Default)]
pub struct Table {
    handed: BTreeMap<String, Handed>,
    /// Tokens the performer exhausted, or the zone answered from its record: no timeline answers them again, and
    /// an asker never re-mints a rendezvous id (the engine's counter only climbs), so one is never handed again.
    spent: BTreeSet<String>,
}

impl Table {
    /// The token the zone names (asker, req) by; the two engines read it as opaque text.
    pub fn token(asker: InstanceId, req: u32) -> String {
        format!("{}#{req}", asker.0)
    }

    pub fn hand(&mut self, token: String, h: Handed) {
        assert!(
            !self.spent.contains(&token),
            "an operation was handed under a token its performer exhausted — the session asks `spent` before it \
             hands one"
        );
        let had = self.handed.insert(token, h);
        assert!(
            had.is_none(),
            "an operation was handed under a token the table already holds — the session asks `holds` before \
             it hands one"
        );
    }

    /// Whether the zone has handed the operation `token` names and no answer has spent it.
    pub fn holds(&self, token: &str) -> bool {
        self.handed.contains_key(token)
    }

    /// The operation `token` names, if instance `from` is the one it was handed to.
    pub fn of(&mut self, token: &str, from: InstanceId) -> Option<&mut Handed> {
        self.handed.get_mut(token).filter(|h| h.performer == from)
    }

    pub fn take(&mut self, token: &str) -> Option<Handed> {
        self.handed.remove(token)
    }

    /// The operation `token` names, taken for good: its performer said no timeline will answer it again.
    pub fn spend(&mut self, token: &str) -> Option<Handed> {
        let h = self.handed.remove(token)?;
        self.spent.insert(token.to_owned());
        Some(h)
    }

    /// Whether the performer exhausted the operation `token` names, or the zone answered it from its record.
    pub fn spent(&self, token: &str) -> bool {
        self.spent.contains(token)
    }

    /// The operation `token` names, answered from the zone's record and never handed.
    pub fn serve(&mut self, token: String) {
        assert!(
            !self.handed.contains_key(&token),
            "an operation the zone handed was answered from its record — the session serves only one it has not \
             handed"
        );
        self.spent.insert(token);
    }

    /// Whether an operation of the person's identical to `op` is handed and not yet exhausted.
    pub fn person_answering(&self, op: &OperationAct) -> bool {
        self.handed
            .values()
            .any(|h| h.answerer == Answerer::Person && OperationAct::of(&h.record) == *op)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn records_are_read_as_input() {
        let ok =
            parse("windowproxy.get\td2\td1:0:3\tderived,undriven,unpinned\t-\tlength").unwrap();
        assert_eq!((ok.verb, ok.target), ("windowproxy.get", "d2"));
        assert_eq!(ok.marks, "derived,undriven,unpinned");
        assert!(
            parse("windowproxy.get\td2\td1:0:3\tderived,undriven,unpinned\t-\tdocument")
                .unwrap_err()
                .contains("not-cross-origin")
        );
        assert!(parse("windowproxy.get\td2\td1:0:3\tm\t-").is_err());
        assert!(parse("windowproxy.read\td2\tw\tm\t-\tlength").is_err());
        assert!(parse("object.apply\td2\tw\tm\t-\t1:4\tundefined").is_ok());
        assert!(parse("windowproxy.destroy\td2\td1:0:3\tm\t-").is_ok());
        assert!(parse("windowproxy.unloaded\td2\td1:0:3\tm\t-\tx").is_err());
        assert!(parse("windowproxy.beforeunload\td2\td1:0:3\tm\t-\t1").is_ok());
        assert!(parse("windowproxy.beforeunload\td2\td1:0:3\tm\t-").is_err());
        assert!(parse("windowproxy.beforeunloaded\td2\td1:0:3\tm\t-\t1\t0").is_ok());
        assert!(
            parse("windowproxy.beforeunloaded\td2\td1:0:3\tm\t-\t1\ttrue")
                .unwrap_err()
                .contains("operand")
        );
        assert!(parse("windowproxy.viewportintersection\td2\td1:0:3\tm\t-\td3").is_ok());
        assert!(parse("windowproxy.viewportintersection\td2\td1:0:3\tm\t-").is_err());
        assert!(parse("windowproxy.load\td2\td1:0:3\tm\t-\td3").is_err());
        assert!(is_operation("object.has\td2") && !is_operation("xhr.send\t{}"));
    }

    /// An exhausted token is spent for good, while a taken one (a retraction) may be handed again.
    #[test]
    fn an_exhausted_token_is_spent() {
        let handed = || Handed {
            asker: InstanceId(1),
            req: 1,
            asker_doc: "d1".to_owned(),
            record: "windowproxy.get\td2\td1:0:3\tm\t-\tlength".to_owned(),
            performer: InstanceId(2),
            answerer: Answerer::Person,
            by: Vec::new(),
            clock: 0,
        };
        let mut t = Table::default();
        let token = Table::token(InstanceId(1), 1);
        t.hand(token.clone(), handed());
        assert!(t.take(&token).is_some() && !t.holds(&token) && !t.spent(&token));
        t.hand(token.clone(), handed());
        assert!(t.spend(&token).is_some() && !t.holds(&token) && t.spent(&token));
        assert!(t.spend(&token).is_none());
        let served = Table::token(InstanceId(1), 2);
        assert!(!t.person_answering(&OperationAct::of(&handed().record)));
        t.serve(served.clone());
        assert!(t.spent(&served) && !t.holds(&served));
    }

    /// An operation's identity is its verb, document and arguments, whatever timeline asked it; only a value that
    /// means the same in every instance is served from a record.
    #[test]
    fn an_operation_is_identified_without_its_timeline() {
        let person = "windowproxy.viewportintersection\tp1\tp1.1-0123456789abcdef:0:3\tm\t-\tp1.1-0123456789abcdef";
        let a = OperationAct::of(person);
        let b = OperationAct::of(
            "windowproxy.viewportintersection\td1\td1.1-0123456789abcdef:4:7\tn\td1:0:1\td1.1-0123456789abcdef",
        );
        let c = OperationAct::of(
            "windowproxy.viewportintersection\tp1\tp1.1-0123456789abcdef:0:3\tm\t-\tp1.2-0123456789abcdef",
        );
        let d = OperationAct::of(
            "windowproxy.viewportintersection\td10\tw\tm\t-\tr00-1.1-0123456789abcdef",
        );
        assert!(a == b && a != c);
        assert_eq!(
            (d.document.as_str(), d.arguments[0].as_str()),
            ("d10", "r00-1.1-0123456789abcdef")
        );
        assert_eq!(
            replayed_name("p1.1-0123456789abcdef").map(|d| observed_name(&d)),
            Some("p1.1-0123456789abcdef".to_owned())
        );
        assert_eq!(replayed_name("p1").as_deref(), Some("d1"));
        assert!(replayed_name("p10").is_none() && replayed_name("d1.1-0123456789abcdef").is_none());
        assert!(completion_portable(".sMCA1MCAxMDAgNzA=") && completion_portable(".b1"));
        assert!(!completion_portable(".od2:0:4") && !completion_portable("!od2:0:9"));
        assert!(!completion_portable("s") && !completion_portable(""));
    }
}
