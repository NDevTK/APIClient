/* STRUCTURED SERIALIZATION — HTML §2.7. See structured_clone.c. */
#ifndef ENGINE_HOST_BROWSER_CORE_STRUCTURED_CLONE_H
#define ENGINE_HOST_BROWSER_CORE_STRUCTURED_CLONE_H
#include <stdint.h>

#include "quickjs.h"

/* §2.7.11's `structuredClone` global. The DECLARATION is the agent's — `structuredClone(any value, optional
   StructuredSerializeOptions options = {})` names a dictionary whose `transfer` member is a `sequence<object>`,
   and every part of reading one is the page's code, so it is converted by the one IDL machine and not by this
   file. This used to be a bare JS_NewCFunction with no declaration at all — the only component in PLATFORM
   whose declare column was NULL — and its body read `options.transfer` with JS_GetPropertyStr from C. */
void structured_clone_init(JSContext *ctx);
/* The install is not declared here and that is the point, not an omission. §2.7.11 declares the member on
   `partial interface mixin WindowOrWorkerGlobalScope`, so Web IDL §3.7.3 "Interface prototype object" decides
   which of TWO objects it lands on, and the answer differs per REALM — which means no caller outside this file
   can be handed the target. The install is therefore a per-realm intrinsic this file registers at
   structured_clone_init (core/realm.h), exactly as core/crypto/crypto.c, core/indexeddb/indexed_db.c and
   core/timing/performance.c register theirs, and core/platform.c's row keeps only its DECLARE and RELEASE
   halves. A re-exported `structured_clone_install(ctx, global)` would be an install whose caller has already
   decided the object, which is the question §3.7.3 exists to ask. */
/* Agent teardown — core/platform.h's release column. It gives back §2.7.11's pool entry and the registry of
   transferable interfaces below, which is the AGENT's: a count carried into a second agent is a platform that
   reports interfaces registered by a runtime that no longer exists. */
void structured_clone_free(JSRuntime *rt);

/* StructuredDeserialize(StructuredSerialize(v)) — a deep, cycle-preserving copy in this realm. Every caller in
   the platform that says "a serialized copy" performs this: a MessagePort delivering a message, a window post,
   §4.9.1's tee with cloneForBranch2. Answers a new owned value, or JS_EXCEPTION with the "DataCloneError"
   DOMException live for a value §2.7 refuses (a function, a Proxy, a Promise, a Symbol, a platform object).
   THE LAST ENTRY IS THE ONES WITH NO ROW, WHICH IS THE STANDARD'S ANSWER AND NOT THIS ENGINE'S: HTML §2.7.1
   "Serializable objects" says a platform object IS serializable "if their primary interface is decorated with
   the [Serializable] IDL extended attribute", and HTML §2.7.4 step 20 refuses only the ones that are not. A
   registered interface takes step 19 instead — see the §2.7.1 block below. THIS SENTENCE USED TO READ THAT
   EVERY platform object is refused because §2.7.1 had no arm in this engine at all, and it is rewritten rather
   than dropped because a reader who finds the seam and re-derives the old reason will re-add the refusal to
   the list of things this file owns. What the file owns is which values are refused; WHICH platform objects
   are serializable is the registry's, and the registry is the INTERFACES'. */
JSValue structured_clone(JSContext *ctx, JSValueConst v);

/* §2.7's TWO OPERATIONS, SEPARATELY — which is what the standard defines and what a MessagePort needs. A post
   SERIALIZES at the moment it is called, because that is where a "DataCloneError" is observable to the caller,
   and DESERIALIZES in the delivery task, because that is where the standard puts it and because the message
   must be a copy made for the receiver. Doing both at once would move the throw to the wrong turn of the event
   loop and hand the receiver a value built in the sender's turn. */
typedef struct { uint8_t *buf; size_t len; } StructuredData;
/* Returns 0 with `*out` owned by the caller, or -1 with the "DataCloneError" DOMException live. */
int  structured_serialize(JSContext *ctx, JSValueConst v, StructuredData *out);
/* The other half, into THIS realm. A value the writer produced and the reader refuses is a should-never-happen
   and crashes; no page input can cause it. */
JSValue structured_deserialize(JSContext *ctx, const StructuredData *in);
void structured_data_free(JSContext *ctx, StructuredData *d);

/* ---- §2.7.2's TRANSFERABLE OBJECTS ---------------------------------------------------------------------------
 *
 * A transferable is not cloned, it is MOVED: §2.7.2 gives its interface two algorithms — TRANSFER STEPS that
 * empty the object into a data holder and detach the original, and TRANSFER-RECEIVING STEPS that build a new
 * object in the target realm out of that holder. The interface that owns them registers them here, because the
 * serializer must not know what a MessagePort is any more than it knows what a Response is.
 *
 * `type` IS §2.7.8's `interfaceName`, and it is the dataHolder's [[Type]] — the field §2.7.9 chooses the
 * receiving steps BY. It is not decoration: with it absent there could only ever be ONE transferable in the
 * whole engine, because a holder arriving at the other end named nothing and the deserializer had to guess.
 *
 * The HOLDER is a JS value of the registering component's own choosing — it is never seen by a page, and making
 * it a JS value rather than a C record is what lets it ride the frontier and be parked like everything else. */
/* The record's one numbering of transfer holders and symbols, handed to a holder's two steps: a holder that
   serializes values (an ArrayBuffer's spans) writes its unknowns through it, so they ride the record's
   `symbols` as data, and reads them back through it. Opaque; a holder that serializes nothing ignores it. */
typedef struct StructuredRecordSymbols StructuredRecordSymbols;
typedef struct {
    const char *type;                                      /* §2.7.8's interfaceName = dataHolder.[[Type]] */
    bool    (*is)(JSValueConst v);
    /* the holder, or JS_EXCEPTION with a throw live */
    JSValue (*out)(JSContext *ctx, JSValueConst v, StructuredRecordSymbols *symbols);
    /* the new object in this realm */
    JSValue (*in)(JSContext *ctx, JSValueConst holder, StructuredRecordSymbols *symbols);
} StructuredTransferable;
void structured_register_transferable(const StructuredTransferable *t);

/* ---- HTML §2.7.1's SERIALIZABLE OBJECTS ---------------------------------------------------------------------
 *
 * The transferables above MOVE and detach; a serializable is COPIED. HTML §2.7.1 "Serializable objects" makes
 * the property one of an INTERFACE — "Platform objects can be serializable objects if their primary interface
 * is decorated with the [Serializable] IDL extended attribute" — and requires that interface to "define the
 * following algorithms": serialization steps and deserialization steps. So the row is the INTERFACE'S, exactly
 * as a transferable's two algorithms are, and this file knows what a CryptoKey is no more than it knows what a
 * MessagePort is.
 *
 * `name` IS HTML §2.7.4 step 19's "the identifier of the primary interface of value", and it is the key at
 * BOTH ends: step 19 writes it as serialized.[[Type]] and HTML §2.7.7 step 22 reads it back as "Let
 * interfaceName be serialized.[[Type]]" and chooses by it. IT IS NEVER A ROW INDEX, and that is not a style
 * preference — these bytes outlive the turn (a history entry, a broadcast, a routed message, the IDB cold
 * tier), so an ordinal would name a different interface the moment a registrant is added, which is one park
 * away rather than one release away.
 *
 * `out` IS THE SERIALIZATION STEPS AND `create`/`fill` ARE THE DESERIALIZATION ONES, SPLIT IN TWO BECAUSE
 * §2.7.7 SPLITS THEM. Step 22 creates the instance, step 23 is "Set memory[serialized] to value", and only
 * step 24 performs the deserialization steps — so the instance is in the reference map BEFORE any sub-value is
 * read, and HTML §2.7.1 says the steps receive a value that "will be a newly-created instance of the platform
 * object type in question, with none of its internal data set up; setting that up is the job of these steps".
 * A row is therefore TWO operations and not one.
 *
 * THE HOLDER IS ONE JS VALUE OF THE ROW'S OWN CHOOSING, WHICH IS THIS ENGINE'S CHOICE AND NOT A SPEC COUNT.
 * §2.7.4 step 26's third arm lets an interface's steps write as many fields of `serialized` as it likes and
 * perform a sub-serialization for each; a row here answers with ONE value, and a row with several fields puts
 * them in a record the same walk reaches. That is what keeps it a SUB-serialization: the holder rides the
 * writer's own work stack under the ONE `memory`, so a cycle through a platform object terminates and a graph
 * reaching one twice comes back as one object. A nested JS_WriteObject would open a second object list and do
 * neither.
 *
 * WHAT A ROW MAY ASSERT, AND WHAT IT MAY NOT. `out` reads state THIS engine wrote, so a malformed slot is this
 * codebase's own logic being wrong and is a DCHECK. `fill` reads a holder that came back through bytes, and in
 * the SAME-TURN clone those bytes are this agent's own — see the residual below for the path where they are
 * not. The value a page hands `structuredClone` is never any of this: a shape §2.7 refuses gets the
 * "DataCloneError" the standard names, which is a refusal and not an assert, because an assert on page input
 * is a page-held abort switch. */
typedef struct {
    const char *name;                                  /* §2.7.4 step 19's identifier of the primary interface */
    bool    (*is)(JSContext *ctx, JSValueConst v);     /* step 19's "a platform object that is a serializable
                                                          object", for THIS interface */
    JSValue (*out)(JSContext *ctx, JSValueConst v);    /* the serialization steps, as one holder; or
                                                          JS_EXCEPTION with a throw live */
    JSValue (*create)(JSContext *ctx);                 /* §2.7.7 step 22's new instance, no data set up */
    int     (*fill)(JSContext *ctx, JSValueConst v, JSValueConst holder);  /* the deserialization steps */
} StructuredSerializable;
void structured_register_serializable(const StructuredSerializable *s);

/* NAMED RESIDUAL — narrower than §2.7.7 and CORRECT for what it does, so there is nothing here to crash on.
 * WHAT IS NOT COVERED: a record whose bytes this agent did not write. Every refusal the READER can make —
 * this seam's unknown interface name, a Symbol tag, a transfer reference with no map — is turned into an abort
 * by structured_deserialize's DFAIL, on the argument that a graph the writer produced and the reader refused
 * is the two halves disagreeing. That argument holds for every caller this file has today and stops holding
 * the day a ROUTED message carries a body: those bytes were written by another instance, which SECURITY.md
 * grades as attacker-controlled, and §2.7.7 step 22's own answer for an interface the realm does not expose is
 * a "DataCloneError" rather than a crash.
 * WHAT THE NEXT DIFF BUILDS: a reader refusal this file can tell apart from a format disagreement — one
 * channel out of JS_ReadObject4 that says WHICH of the two it was — after which structured_deserialize
 * re-reports the first as the DOMException §2.7.7 names and keeps the DFAIL for the second.
 * HOW ITS ABSENCE WOULD SHOW: an abort in a delivery task, naming the writer/reader disagreement, on a
 * message a peer instance composed — observable as the engine dying on a document it did not itself
 * serialize. It is not shown by any row of a run that only ever clones in one agent. */

/* THE TRANSFER LIST IS A DECLARED IDL TYPE AND NOT A WALK THIS FILE PERFORMS. It used to be one — a
 * function reading `list.length` and one index per entry — and that is the ARRAY-LIKE algorithm rather than
 * §3.2.21's, so a page's iterable that is not an Array converted to nothing, and every
 * one of those reads could be an accessor or a Proxy trap run from an activation with no flow base under it.
 * IDL_SEQUENCE_OBJECT (core/idl_args.h) performs §3.2.21 on the tramp, so it rests on the element it is on;
 * IDL_SEQUENCE_OBJECT_OR_DICT performs §3.6's split for the member that has two overloads to choose between.
 *
 * SO EVERY `transfer` PARAMETER BELOW IS AN ENGINE-BUILT ARRAY, and that is what the DCHECKs assert. It has to
 * be materialized once for a reason that is not tidiness: §9.4.4's post message steps read the list three
 * times (does it contain the source port, does it contain the target port) before §2.7.8's two loops read it
 * twice more, and against a page-supplied object each of those five reads is a trap that can answer
 * DIFFERENTLY — a list read per question is a list that can be five different lists. */

/* §2.7.8's StructuredSerializeWithTransfer and §2.7.9's StructuredDeserializeWithTransfer.
 *
 * `memory` IS SEEDED WITH THE TRANSFER LIST, which is what makes these two more than "serialize, then move the
 * named objects separately". A transferable REACHED FROM INSIDE the message body is neither cloned nor refused:
 * HTML §2.7.4's step 2 finds it in `memory` and writes its dataHolder, and HTML §2.7.7's step 2 finds that
 * holder in §2.7.9's `memory` and answers with the object the transfer-receiving steps built — THE SAME object as the
 * matching entry of [[TransferredValues]], never a copy. So `port.postMessage({p: other}, [other])` delivers a
 * message whose `p` is the moved port, and `event.ports[0] === event.data.p`.
 * The seam is a PAIR OF HOOKS passed as parameters of the one serialization — JSTransferWriteHook answering an
 * index into the transfer list on the way out, JSTransferReadHook resolving that index against
 * [[TransferredValues]] on the way in — carried by JS_WriteObject3/JS_ReadObject3. A page cannot forge one: the
 * reference tag is refused outright by a read that was given no hook.
 * A transferable NOT in the transfer list is still refused, and that is the same rule rather than an exception:
 * `memory` does not hold it, so it reaches the writer as what it is — a platform object, which §2.7 does not
 * serialize. */
/* A SECOND ARRAY AND NOT A SECOND KIND OF HOLDER, AND THE REASON IS A WRONG DIAGNOSIS RATHER THAN TIDINESS.
 * `holders` answers what the page transferred: §2.7.8's step 2 validates the page's list against
 * `transferable_of`, and the routing edge refuses a non-empty one with a message naming a MessagePort handle
 * and an ArrayBuffer's bytes as what to build. A CONCOLIC is neither -- §Solver makes it a primitive that
 * STANDS FOR unknown external input -- so riding `holders` would have made a page posting `location.hash`
 * abort under a sentence about transferables, which is the plausible-diagnosis failure this engine rates
 * worse than silence. It would also have made a concolic answer `transferable_of` and so let a page name one
 * in its own `transfer` list. `symbols` is therefore its own field, and the ONE numbering the reader resolves
 * is assembled at read: the `holders` first, the `symbols` after them. */
typedef struct { StructuredData data; JSValue holders; JSValue symbols; } StructuredWithTransfer;
/* `transfer` is the MATERIALIZED list — IDL_SEQUENCE_OBJECT's Array. Returns 0, or -1 with a throw live.
   JS_UNDEFINED is §2.7.5 StructuredSerialize ( value ), and it is the same algorithm rather than a shortcut
   THROUGH THIS ONE. §2.7.8's own steps over an absent list are: step 1's `memory` stays empty, its two loops
   iterate nothing, and step 3 is `? StructuredSerializeInternal(value, false, memory)` — which with an empty
   memory is §2.7.5's whole body, since §2.7.5 is `return StructuredSerializeInternal(value, false)` and
   §2.7.4's first step is `if memory was not supplied, let memory be an empty map`. So the two coincide
   EXACTLY for a caller with no transfer list, and `holders` is then left JS_UNDEFINED, which is the spelling
   structured_transfer_len already declares for a record carrying no transfer.
   IT IS NOT AN EMPTY ARRAY, and the difference is a positive statement rather than tidiness: §9.5's
   `postMessage(any message)` has no `transfer` member AT ALL, where §9.4.4's and §2.7.11's have one that
   defaults to `[]`. An empty Array says the page named nothing; JS_UNDEFINED says the algorithm has nowhere
   for it to be named.
   WHY A CALLER WITH NO TRANSFER LIST WOULD COME HERE RATHER THAN TO structured_serialize: THE RECORD. The
   plain entry answers a bare StructuredData, which carries BYTES and nothing beside them, so a CONCOLIC
   reached from inside the message has no field to ride and the write hook refuses it by name. This entry
   answers `symbols`, so the triple rides as data and is rebuilt at the read. A caller whose bytes outlive the
   turn and which can hold a second JS value therefore takes this one. */
int  structured_serialize_transfer(JSContext *ctx, JSValueConst v, JSValueConst transfer,
                                   StructuredWithTransfer *out);
/* HOW LONG ONE OF THIS FILE'S OWN ARRAYS IS — a materialized transfer list, or a record's `holders`. Both are
   engine-built, so a malformed one crashes rather than reporting; no page input can reach it. JS_UNDEFINED is
   an empty one, which is what a record carrying no transfer holds. */
uint32_t structured_transfer_len(JSContext *ctx, JSValueConst arr);
/* A record's holder i as §2.7.8 step 5 built it: its data holder (owned) when its [[Type]] is `type`, else
   JS_UNDEFINED. For a record whose holders cross an instance as the interface's own wire form. */
JSValue structured_holder_of(JSContext *ctx, JSValueConst holders, uint32_t i, const char *type);
/* Appends a holder of [[Type]] `type` with data holder `data` (taken) to `holders` (taken, JS_UNDEFINED for a
   record with none yet) and answers the list (owned): the receiving half of the above, in holder order. */
JSValue structured_holders_append(JSContext *ctx, JSValue holders, const char *type, JSValue data);
/* Answers the deserialized message; `*pvalues` receives the RESOLUTION ARRAY (owned).
   IT IS NOT THE [[TransferredValues]] LIST, WHICH IS WHAT THIS SENTENCE USED TO SAY, AND THE RETIRED WORDING
   is kept because a reader who re-derives it from §2.7.9's own name for the list will write it again. It
   read: "`*pvalues` receives the [[TransferredValues]] as an Array (owned), which is what a MessageEvent's
   `ports` is built from". The array holds the holders' receiving-steps results at 0..n-1 AND THE REBUILT
   CONCOLIC TRIPLES at n..n+ns-1, under ONE numbering, because the WRITER used one: core/structured_clone.c's
   `sc_memory_index` returns `i` for a holder and `m->n + i` for a concolic, so a reference the body carries
   resolves without the reader having to know which kind it was. The deserializer then hands that same array
   to its own read hook as the `memory` every reference resolves against, which is why it is one array and
   must stay one.
   THE RETIRED SENTENCE WAS A CLAIM A CALLER COULD BUILD AN ASSERT ON, AND TWO DID. Read as the transfer list,
   "this algorithm names no transfer list" entails "this array is empty" — which is FALSE for any message
   carrying unknown external input, so a page doing `history.pushState({t: location.hash}, '', '/p')` — the
   commonest thing a client-side router does — aborted a dev build at an assert whose own text was right
   about holders and silent about symbols. That is §A-PREDICATE-THAT-ANSWERS-TWO-QUESTIONS: ONE array is the
   FACT and each caller's question is a PREDICATE over it, never a second array that could disagree with the
   numbering the resolver needs.
   SO A CALLER ASKING `WAS ANYTHING MOVED` ASKS structured_moved_len AND NEVER structured_transfer_len OF THIS
   ARRAY. A caller that wants the MessagePorts among them filters by brand instead —
   core/events/message_event.c's `message_event_ports_of`, which is keyed on the class and not on the
   numbering, and is why the two `ports` callers were never wrong about a rebuilt triple. */
JSValue structured_deserialize_transfer(JSContext *ctx, const StructuredWithTransfer *in, JSValue *pvalues);
/* How many of a resolution array's entries were moved by §2.7.9 step 2's transfer-receiving steps — the
   OTHER question that array answers, and the one a caller means when it asks whether anything was
   transferred. `in` is the SAME record the array was deserialized from, so both operands of the
   subtraction are named at the call rather than one of them recalled: §AN-ASSERT-NAMES-BOTH-OPERANDS.
   IT IS DERIVED FROM THE WRITER'S OWN NUMBERING AND ASSERTS IT, rather than from a count this file could
   keep beside the array: a holder is index i and a symbol is index n + k, so the moved count is the whole
   length less the symbols the record carried, and the day that numbering changes this predicate changes with
   it instead of drifting from it. A second stored count would be the second copy §AN-AUDITOR-DERIVES-THE-RULE
   forbids, and it is the copy a resolver never reads. */
uint32_t structured_moved_len(JSContext *ctx, const StructuredWithTransfer *in, JSValueConst values);
/* The record's bytes with every symbol reference written as its triple's example: the bytes a browser with no
   solver would have serialized. For bytes leaving this instance, where no symbol identity may follow
   (core/frame/window_message.c says why). A holder reference is written back at the index it was read from, so
   the bytes travel beside the same holders. Returns 0 with `*out` owned, or -1 with the "DataCloneError" live. */
int  structured_examples_serialize(JSContext *ctx, const StructuredWithTransfer *in, StructuredData *out);
/* Calls `visit(opaque, k, path)` for every member path at which the record's body holds its symbol k: "" for
   the body itself, ".a.0" for its `a[0]`, in the grammar a member read composes a shape in. Own enumerable
   string-keyed members of ordinary objects and arrays are walked; a Map's or a Set's entries are not.
   Named residual. Not covered: a symbol held only inside a Map or Set entry is visited at no path. Next diff
   builds: the entry walk, with a path grammar for keyed and positional entries. Absence shows as: a routed
   post's index record listing fewer paths than its message holds unknowns. */
void structured_symbol_paths(JSContext *ctx, const StructuredWithTransfer *in,
                             void (*visit)(void *opaque, uint32_t k, const char *path), void *opaque);
void structured_with_transfer_free(JSContext *ctx, StructuredWithTransfer *d);

#endif
