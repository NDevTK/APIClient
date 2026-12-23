/* THE WORLD REGISTRY — how one flow's COW delta stays coherent across documents in different WASM instances.
 *
 * THE PROBLEM. One WASM instance is one ORIGIN-KEYED AGENT CLUSTER — `(browsing-context group, origin)` — so a
 * flow that scripts a CROSS-ORIGIN iframe or popup writes state in TWO instances, and those writes are one
 * world: rewinding that flow has to rewind both, and parking it has to park both. A per-instance delta that
 * only agrees locally is two timelines wearing one name — the same bug class as modelling async state globally.
 * (A SAME-ORIGIN child is a second REALM in this same heap and needs none of this; that is why the boundary is
 * tractable at all. This paragraph said "one instance is one document regardless of origin", which is the model
 * SECURITY.md rejects and would have made every same-origin frame read cross this transport.)
 *
 * WHY THE DELTA CANNOT TRAVEL. A CowEntry names its target by a LIVE HEAP POINTER. A pointer has no meaning
 * outside the linear memory it was taken from, which is exactly why CLAUDE.md forbids paging delta bytes to the
 * cold tier. The instance boundary is that same boundary, so the answer has to be the same: the delta stays
 * where its targets are, and something ELSE crosses.
 *
 * WHAT CROSSES IS THE NAME. A flow's world gets a globally unique id — (document id, serial) — minted by the
 * instance that created the flow, so no two instances can collide without ever coordinating. A cross-document
 * request carries that id, and the peer looks up (or builds) ITS OWN segment for that world. So a world is a
 * SET of per-instance segments, and this registry is one instance's half of it.
 *
 * HOW A PEER BUILDS A SEGMENT IT HAS NEVER SEEN — and this is the part that makes the scheme O(what actually
 * arrived) rather than O(the sender's frontier). Flows fork; a child inherits the parent's writes, including
 * the parent's writes in OTHER instances. So a request carries the world's ANCESTRY (the fork chain, nearest
 * first) and the peer forks the nearest ancestor it already holds. That is cow_delta_fork, which is already
 * O(1) through the refcounted shared base segment. If the peer holds NONE of the ancestry, the world has never
 * written anything here and starts from this instance's baseline — an empty segment, which is the truth rather
 * than a default.
 *
 * NEAREST, NOT ANY. If a peer holds both a grandparent and a parent, forking the grandparent silently drops
 * the parent's writes. The ancestry is therefore ordered nearest-first and the scan stops at the first hit —
 * asserted, because a wrong answer here is invisible: the flow just sees an older document than it wrote.
 *
 * AND EVERY ANCESTOR IS A DEAD WORLD, which is what makes forking one sound at all. A fork RETIRES the world it
 * branched at and mints a child for BOTH arms (world_mint_child), so a name that appears in an ancestry names
 * a timeline that ended at that branch. The alternative — the arm that keeps running keeps the fork point's
 * name — makes the peer's fork race the sender: cow_delta_fork freezes the ancestor's head at the instant it
 * runs, so whether the OTHER arm inherited the running arm's post-branch writes depended on which of them
 * reached that peer first. It also makes the two arms look like ancestor-and-descendant, which is the relation
 * that otherwise means "one is a continuation of the other" — so a peer could not tell a contradictory pair
 * from a sequential one. Both are asserted where the chain is walked.
 *
 * WHAT IS NOT HERE YET. The transport (which instance holds which document, and the suspend/resume edge a
 * cross-document read rides) is the host's, because only the trusted zone knows the routing — the same reason
 * authorization keys on sender.tab.url. This component is the half that has to be right BEFORE a transport can
 * carry anything, and it crashes rather than guessing at every question the transport has not answered yet. */
#ifndef ENGINE_HOST_SOLVER_WORLD_H
#define ENGINE_HOST_SOLVER_WORLD_H

#include <stdbool.h>
#include <stdint.h>

#include "quickjs.h"
#include "solver/cow.h"

/* A GLOBALLY UNIQUE WORLD NAME. `doc` is the minting instance's document id, `serial` is its own counter and
   `session` is its GENERATION (world_session below), so uniqueness needs no allocator, no lock and no round
   trip — which matters because a world is minted on the fork path, the hottest path in the engine. A zeroed
   WorldId is the NONE value: serial counts from 1, and a generation legitimately starts at 0. */
typedef struct { uint32_t doc; uint32_t serial; uint32_t session; } WorldId;

#define WORLD_NONE ((WorldId){ 0, 0, 0 })
static inline bool world_is_none(WorldId w) { return w.doc == 0 && w.serial == 0; }
static inline bool world_eq(WorldId a, WorldId b)
{
    return a.doc == b.doc && a.serial == b.serial && a.session == b.session;
}

/* THIS INSTANCE'S DOCUMENT, BY NAME. The root instance's name comes from the host, because only the host knows
   there is more than one document at all; every name below it is minted here — see world_mint_doc. */
void world_registry_init(const char *doc_name);
void world_registry_free(JSContext *ctx);

/* THIS SESSION'S GENERATION — the third coordinate of every name this instance mints, and what stops a resumed
 * session from answering for the one that ended.
 *
 * THE DEFECT IT CLOSES. `serial` counts from 1 in every session, while the document NAME is stable across a
 * park BY REQUIREMENT — routing keys on it (SECURITY.md: the engine NAMES its own child documents, the
 * offscreen ROUTES them). The host keeps the root's: it names the instance resuming a residue by its parked
 * instance's name (cold_resume CHECKs it), and every other name nests under the root. So without a third
 * coordinate a resumed instance would hand a surviving peer the very names it handed it before; world_segment
 * would find the entry those names already own, and the resumed flow would be answered inside the timeline of
 * a flow that no longer exists, with matching ancestry, so neither side could tell.
 *
 * WHY A GENERATION AND NOT A PARK-TIME NOTICE. A notice makes a peer FORGET a segment; it cannot make a NAME
 * unresolvable, and names outlive it — a vector already on the wire, a reference proxy the peer's page still
 * holds. It also has to be DELIVERED at the instant an instance leaves memory, which a browser restart does
 * not offer, while the residue crosses that boundary by construction. A generation is the same argument the
 * pair above already rests on: disjoint by construction, no allocator, no lock, no round trip. The notice is
 * still owed for a DIFFERENT reason — a peer holding a segment for a session that will never resume is a LEAK
 * — and that is world_session_gone below, announced INSIDE the park step because the flows themselves are
 * released by the teardown that follows, after the host has drained its last notices.
 *
 * Where it comes from. A park is the only thing that makes a document name outlive a session: the host names
 * a fresh load uniquely across sessions (its browser documentId, or a fresh token), so its generation-0 names
 * collide with nothing. So the generation rides the residue — cold.c writes this session's into the park
 * document and a resumed session mints one above it. */
uint32_t world_session(void);
void     world_session_resume(uint32_t prev);

/* THIS INSTANCE'S ROOT DOCUMENT — the one the host named. It is NOT "the document I am": an instance is an
   origin-keyed AGENT and holds one realm per same-origin document, so several documents are this instance's. */
uint32_t world_local_doc(void);

/* DOES THIS INSTANCE HOLD THE REALM OF `doc`? THE question behind "is this navigable remote?", and it is a
   question about WHERE the document lives, never about which document is asking. A same-origin child is a
   second realm in THIS heap and answers every read in this turn; a cross-origin one is another instance and
   every read through it suspends. Comparing against the root document instead answered "remote" for a
   same-origin child that is sitting in the same runtime. */
bool world_doc_hosted(uint32_t doc);
/* THIS AGENT HOLDS `doc` — said by §7.4 in each timeline that creates it, because deciding to host it is the fact
   that makes it true. It is NOT "its realm has been built": a hosted navigable's realm is materialized on the
   first read that reaches through to its active document (navigable.h), and a navigable nothing ever reads
   through is still this agent's. Minting a name, hosting, and building the realm are three separate statements in
   that order. */
void world_doc_adopt(uint32_t doc);

/* AND THE THIRD OF THOSE THREE STATEMENTS IS NOT THIS REGISTRY'S, AND THIS RECORD IS WHY. WHICH REALM `doc` IS
 * was answered here, by `world_doc_realm_set` / `world_doc_realm` over a `JSContext *` column on the document's
 * own row. Both entries are gone and solver/world.c carries the full argument at the line they stood on,
 * because the reasoning that put them there is reasoning a reader re-derives: a realm IS a document
 * (core/dom/document.c), so which realm `doc` is reads as a fact about the document; and the two edges that
 * would keep such a row honest are the document's own, `document_install` and `document_free`.
 *
 * WHAT THOSE EDGES CANNOT DO IS MAKE ONE VALUE RIGHT WHILE TWO REALMS ARE LIVE. A realm is PER-FLOW state —
 * `ProxyData`'s own `realm` is a POD field inside the bytes proxy_of captures (core/frame/window_proxy.c) — so a
 * navigable's initial about:blank Document is materialized once per TIMELINE that reads through it, and the row
 * was keyed by DOCUMENT where the binding is (document, WORLD). ANY TWO FLOWS suffice and no fork is needed: a
 * flow and the LOAD JOB it enqueued read that field as NULL independently. The row did not answer imprecisely,
 * it ABORTED on the second write, and holding the LATEST or the FIRST instead would have handed a
 * cross-instance read the wrong arm's realm.
 *
 * SO THE ANSWER LIVES WITH THE NAVIGABLE: core/frame/window_proxy.h's `window_proxy_realm_of_document` scans
 * this agent's live navigables and reads the match's own per-flow `realm`, with no `JSContext *` argument and no
 * materialization, so it may stand in a DCHECK condition. A column re-added here would be a SECOND COPY of a
 * field that already rides the delta, in the one place where no world can be named.
 *
 * WHY THE QUESTION EXISTS AT ALL, which is unchanged and is why it had a home here in the first place. An
 * instance is an ORIGIN-KEYED AGENT CLUSTER (SECURITY.md), so SEVERAL documents are this one's and a peer may
 * hold a reference into any of them — `event.source` names the document whose script posted, which is a child
 * navigable as often as it is the root. A cross-instance operation or delivery therefore arrives naming a
 * document by NAME, and running it in this instance's root realm instead would answer about the wrong document:
 * `length` would be the count of the ROOT's child navigables handed back as the child's. This is the direction
 * HTML §7.3 states as "the navigable whose active document is node's node document".
 *
 * RETIREMENT: this record goes when a build-time check refuses a SECOND declaration in this tree answering a
 * `JSContext *` from a bare `uint32_t doc` — MEASURED at `origin/main` with
 * `grep -rnE '^JSContext \*[a-z_]+\(uint32_t doc\);' engine/host --include=*.h`, which answers exactly ONE
 * (window_proxy.h's), and no `.mjs` gate under the `engine` directory names that axis. A check is what makes
 * a second answer a BUILD FAILURE instead of a paragraph somebody has to read; until then the two statements
 * this file DOES make about a document — its NAME and whether this agent HOSTS it — read as an invitation to
 * make the third here. */

/* A DOCUMENT IS NAMED, AND A `uint32_t doc` IS THIS INSTANCE'S HANDLE FOR A NAME — an index into the local
   table, 1-based so zero stays the NONE value. Handles are local and mean nothing to a peer; the NAME is what
   crosses the seam, which is why every request that carries a document carries world_doc_name.
 *
 * WHY NAMES AND NOT NUMBERS THE HOST HANDS OUT. A document created by this one is named "<my name>.<k>":
 * unique by induction from the root name, with no allocator, no lock and no round trip — the identical argument
 * the WorldId above rests on, applied one level up. It has to be, because HTML §4.8.5 creates a child navigable
 * in the INSERTION STEPS: `frame.contentWindow` answers on the line after the append, and a round trip cannot
 * happen there. Asking the host to mint turned the one operation the spec defines as synchronous into a
 * suspend, and every host answered it with "not created" rather than host a second document — so an iframe's
 * contentWindow was null and the whole of html/browsers read members of null. Numbering by a host-assigned
 * block would have been the other way to avoid the round trip, and it is a cap on how many documents can
 * exist, which §scheduler bans. */
uint32_t    world_doc_intern(const char *name);
const char *world_doc_name(uint32_t doc);

/* MINT A DOCUMENT CREATED BY `parent`, by the running flow or, with none running, by the pre-boot baseline, and
   return its handle. Synchronous and unbounded.
   The name is "<parent>.<k>", k being "<ordinal>-<history>" (solver/decide.h's decide_history_name), so the
   parent prefix is recoverable from it and a replay of the creating history mints the same name: a document is
   identified by the history that created it, never by how many documents the instance minted before it. The
   baseline's history is one no flow's can begin with, and its ordinal counts its own creations in order. The
   parent is named rather than assumed to be the instance root, since a same-origin child is a realm of this
   instance and creates children of its own. `next` is whether the document replaces its parent in a navigable, and not one
   of a navigable its parent contains: a candidate's delivered bytes may create a frame where the recorded path, at the same
   history, navigates, and the zone's record of one is not the other's. */
uint32_t world_mint_doc(uint32_t parent, bool next);
/* `doc`'s name below the seed it descends from: the host names a seed with no '.', and every other name is minted
   from a parent, so the text after the seed's name is the creation history from the seed, "" for the seed itself.
   A recipe names a document by it, because a session loaded afresh is a seed its host names anew. Borrowed. */
const char *world_doc_seed_path(uint32_t doc);
/* The handle of the document at `path` (world_doc_seed_path's spelling) below this instance's seed, interned as
   world_doc_intern interns: a recipe's document, which a replay of its creating history mints under that name. */
uint32_t    world_doc_of_seed_path(const char *path);
/* Whether `w` is `a` or one of its descendants in this instance's minted table: the timeline `a` named
   continued. Worlds of another document or session answer false. O(log depth of `w`): a climb by the minted
   table's jump pointers to `a`'s depth, so a caller may ask it per entry of a walk. */
bool world_descends_from(WorldId w, WorldId a);

/* What world_descends_from has cost: questions asked of the minted table, the chain steps those questions took,
   the most one question took, and the deepest world minted (a root is depth 0). `asks` and `steps` are lifetime
   counts of this agent, reset by nothing, so two reads may be differenced; the other two are high-water marks. */
typedef struct {
    uint64_t asks;
    uint64_t steps;
    uint32_t steps_max;
    uint32_t depth_max;
} WorldAncestryCensus;
WorldAncestryCensus world_ancestry_census(void);

/* The serials of `w` and of every world it descends from, nearest first, into `*serials`, borrowed until the next
   call; returns how many. O(depth of `w`). `w` was minted by this instance in this session. */
uint32_t world_chain(WorldId w, const uint32_t **serials);
/* world_chain up to and including the nearest serial `held` answers for, or to the root where it answers for none:
   what a caller that records each world once walks, so its walks sum to the worlds it recorded. */
uint32_t world_chain_to(WorldId w, bool (*held)(uint32_t serial), const uint32_t **serials);

/* MINT a root world, for a flow created in this instance from the baseline. */
WorldId world_mint(void);

/* MINT a child of `parent` and RECORD the edge, branched at reply clock `at`, so this instance can later hand a peer
 * the ancestry it needs to materialize the child and the point each ancestor's history ends at for it.
 *
 * A FORK MINTS TWO OF THESE AND RETIRES THE FORK POINT — both arms get a child, and the world the flow branched
 * at names neither of them afterwards. Keeping the primary arm on the parent's name was the shape this had, and
 * it is wrong twice over:
 *   - IT MAKES THE ARMS UNCOMPARABLE. A peer's question about two arrivals is "do these two senders CONTRADICT,
 *     or is one a continuation of the other?" — sequential messages from one world are §9.4.4 tasks the page
 *     must see in order, and two arms of one branch are timelines that may not share one. With the primary on
 *     the parent's name the two arms are related as ancestor-and-descendant, which is exactly the relation that
 *     otherwise means "compatible". With both retired, divergence is decidable from the vectors alone: one
 *     world is a continuation of another exactly when it IS it or names it as an ancestor.
 *   - IT LETS ONE ARM'S LATER WRITES REACH THE OTHER. A peer materializes an arm's segment by FORKING the
 *     nearest ancestor it holds, and forking freezes that ancestor's head at the moment of the fork. While the
 *     primary kept writing into the fork point's segment, whether the sibling inherited those post-branch
 *     writes depended on the ORDER the two arms happened to reach that peer — the sibling arriving second forks
 *     a segment the primary has since written to. Retiring the fork point makes every ancestor a DEAD world, so
 *     what a peer forks can no longer change under it.
 * The cost is one extra minted row per fork and a world that changes at every branch a flow takes; the ancestry
 * a vector carries does not grow with it, because only worlds that have themselves crossed are named. */
WorldId world_mint_child(WorldId parent, int64_t at);

/* The branch coordinate of a world's edge: WORLD_AT_NONE where the edge is no branch. Otherwise `at`, the
 * branching flow's reply clock at the branch (engine_reply_clock), which climbs along a chain (asserted at the
 * mint). A history point is a world and a reply clock: a record its world emitted at point e is in a descendant's
 * history iff e is at or before the coordinate at which the descendant's chain left that world. */
#define WORLD_AT_NONE ((int64_t)-1)
/* The coordinate `w`, minted here in this session, was entered at (WORLD_AT_NONE for a root). */
int64_t world_branch_at(WorldId w);
/* MINT the world of a member a resume restores, below `parked` (world_mint_parked's row of the same member). It
 * continues the parked timeline rather than branching it, so it is entered where the parked world was. */
WorldId world_mint_resumed(WorldId parked);

/* The world the flow holding `w` held at its reply clock `p`: the deepest of `w` and its ancestors entered at or
 * before `p`, a row being entered at its edge's coordinate and a root before every clock. This is a flow's log of
 * (reply clock, world), and it is the minted chain itself rather than a list beside it: a flow's world changes only
 * where a branch mints its child (and where a resume continues a parked one), each row is shared by every flow below
 * it, so a flow pays one handle and the session one row per arm of each fork, where a per-flow copy would cost each
 * flow its whole depth. Coordinates climb along a chain (asserted at the mint), so the climb takes the skew-binary
 * jumps and answers in O(log depth), asserted. A sale keeps the flow's world, and a park writes each row's
 * coordinate in its 'W' record (solver/cold.c), so the log survives both. */
WorldId world_at(WorldId w, int64_t p);

/* MINT AGAIN a world of the session a park document came from, under `parent` (WORLD_NONE or an earlier parked
 * one), so a member the resume restores continues the timeline it parked in: its flow's world is minted below the
 * parked one (world_mint_resumed), and a closure the parked session built in a world named here is stamped with it.
 * Every world of a parked session's chains had been retired, at a branch or at the park, so the row is born
 * retired (it names no flow) and unborn: it is no live descendant of its parent until a flow is minted at or below
 * it, and a parked world no restored member stands below stays unborn and is reached by no timeline. Never sent:
 * only a held world crosses as a head. `at` is the coordinate its parked edge was entered at, WORLD_AT_NONE for a
 * root. */
WorldId world_mint_parked(WorldId parent, int64_t at);
/* Whether `w`, minted here in this session, was minted by world_mint_parked. */
bool world_is_parked(WorldId w);

/* The wire form of a world: `doc:session:serial,anc:session:serial@at,...`, nearest ancestor first. Every field
   carries the generation, since it is part of the name. Each ancestor carries the coordinate at which the chain left
   it (WORLD_AT_NONE's comment). The head carries none, so a reader of the head alone (the host's notice.rs
   world_document) reads one grammar. Every record that crosses to another instance carries this, and one function
   writes it so that no two peers materialize different segments for one flow. Writes at most `cap` bytes including
   the NUL and returns the length; a truncation is a corrupted vector, so it crashes rather than sending a prefix.
   The ancestry walk is not exported, so there is no second spelling (core/html/html_iframe.c once had one, which
   underflowed and truncated). Only ancestors that have themselves crossed as a head are named: a peer keys a
   segment on a head it received, and since a fork retires its point, the unfiltered chain would grow with the
   branches taken rather than with the flow's cross-instance history. */
int world_serialize(WorldId w, char *dst, size_t cap);
/* The vector a path named `w` by before it left it at a branch: what a replay standing below that branch composes the
   record its first run sent from, and sends nothing. The text is that run's, since a world's named ancestors all
   crossed before it was minted. */
int world_serialize_left(WorldId w, char *dst, size_t cap);

/* JUST THE HEAD OF THAT NAME — `doc:session:serial`, ONE field, no ancestry — for a reader that has to say
   WHICH TIMELINE something is of and is not asking a peer to materialize anything. Heap; the caller frees.
 *
 * IT IS NOT `world_serialize` WITH A SHORTER ANSWER, AND THE DIFFERENCE IS A SIDE EFFECT RATHER THAN A LENGTH.
 * Serializing a world MARKS IT AS HAVING CROSSED (`sent`), which is the filter the paragraph above describes:
 * "ONLY ANCESTORS THAT HAVE THEMSELVES CROSSED ARE NAMED". A caller that merely NAMES a world — a picture's
 * header, a census row, a log line — has sent nothing to anybody, and marking it sent puts it in the ancestry
 * of every vector minted below it from then on. That is the unfiltered chain the paragraph above says grows
 * with the number of BRANCHES rather than with the fork depth, and its failure is `world_vector_write`'s own
 * `CHECK` on any page whose boot flow forks freely. So the entries are split by WHAT THEY ARE FOR: one names
 * a world to a PEER and records that it did, the other names it to a READER and records nothing.
 *
 * IT IS THE SAME GRAMMAR AND NOT A SECOND ONE, which is the property that makes this an entry rather than a
 * `snprintf` at each caller. `world_serialize`'s own comment is that "two spellings of it would be two peers
 * materializing different segments for the same flow", and the head is one FIELD of that spelling — so this
 * and the vector writer share the one function that writes a field, exactly as `world_vector_alloc` and
 * `world_serialize` already share the one that writes a vector. A caller composing `"%s:%u:%u"` out of
 * `world_doc_name` is the second grammar, and it is the mistake `core/html/html_iframe.c` made one level up.
 *
 * ALLOCATED RATHER THAN WRITTEN INTO A CALLER'S ARRAY, for `world_vec_fork_point`'s reason and in its words: a
 * document NAME nests one component per navigable depth, so any constant a caller could pass is a cap on the
 * frame tree, and the field writer CRASHES on a truncation rather than returning a shorter name.
 *
 * `w` MUST NAME A WORLD. WORLD_NONE is refused at `world_doc_name`'s own assert — a zero handle names no
 * document — so a caller whose world may be absent answers that state in its own words before it gets here,
 * rather than asking this for a name of nothing. */
char *world_name(WorldId w);

/* READ that wire form back: the world into `*out` and its ancestry (nearest first) into `*ancestry`, returning
   how many ancestors were read. The inverse of world_serialize and deliberately its neighbour — a grammar
   with two readers is two grammars, and the writers of the second one are the hosts, where nothing can check it
   against this. Interning the document NAMES is part of reading, because a handle means nothing to a peer.
   THE ANCESTRY IS BORROWED FROM THE REGISTRY and is valid until the next world_parse — a caller-sized array is
   a bound on how many times a sending flow may have branched, which is a page-shaped number and not a design
   one, and the version of this that took one CRASHED on a vector that outran it. Every caller reads it into
   world_segment on the line after the parse, which is what makes the borrow window a statement rather than a
   hope. `*at`, when `at` is not NULL, gets each ancestor's coordinate, borrowed the same way. */
int world_parse(const char *s, WorldId *out, const WorldId **ancestry, const int64_t **at);
/* Whether `s` is a vector in world_serialize's grammar: one document and session in every field, a nonzero serial,
   and on each ancestor a coordinate, falling from near to far. The test a peer's vector passes at the edge it
   arrives at, which refuses the record otherwise; every other reader takes text this instance accepted or wrote,
   so world_parse asserts what this checks. It interns nothing. */
bool world_vec_well_formed(const char *s);
/* Whether `s` is well formed (world_vec_well_formed) and names a history point a record emitted at reply clock `at`
   can be at: `at` is at or after every coordinate in it, since a world emits only after the branch that minted it
   (solver/engine.c's flow_world_vector). The test a peer record's world and its stated clock pass together. */
bool world_vec_point_ok(const char *s, int64_t at);
/* A history point on the wire, `<at>@<vector>`: a world and the clock a record of it was emitted at, as a peer names
   a timeline of ours it heard from (engine.c's engine_flow_addressee). Heap; the caller frees. `at` and `vec` are a
   pair world_vec_point_ok accepts. */
char *world_point_write(const char *vec, int64_t at);
/* Whether `s` is a history point in that grammar whose pair world_vec_point_ok accepts: the test a peer's point
   passes at the edge. On true, `*at` is the point and `*vec` the vector, borrowed from `s`. Interns nothing. */
bool world_point_parse(const char *s, int64_t *at, const char **vec);

/* HOW TWO SENDING TIMELINES ARE RELATED, decided from the two wire vectors alone — the question a RECEIVER of
 * cross-instance work has to answer about every pair that reaches one of its timelines, and the reason it
 * lives here rather than at the receiving site: the answer is a fact about the world FOREST, and the forest is
 * this file's.
 *
 * IT IS FIVE ANSWERS AND NOT TWO, and the two that a boolean merges are the ones that must never be merged.
 * A fork RETIRES the fork point and mints a child for BOTH arms (world_mint_child), so within ONE minting
 * instance's forest "one is a continuation of the other" is exactly "it IS it, or names it as an ancestor",
 * and everything else in that forest is two arms of one branch — CONTRADICT, a pair no single receiving
 * timeline may hold. But two worlds from DIFFERENT documents (which here means different minting INSTANCES —
 * `mint` stamps `g_doc` on every world an instance makes) are in two forests that were never one, so they are
 * merely INDEPENDENT: two peers posting to one page, which every page with two cross-origin frames in it has.
 * A predicate that answered "do these agree?" with a bare yes/no had no way to say that, and answered NO —
 * so an ordinary two-sender page read as a contradiction, and the receiver would have been split into two
 * timelines each missing one sender's messages. Different SESSIONS of one document are INDEPENDENT for the
 * same reason and one more: a resumed session's flows are re-derivations of the parked ones rather than the
 * other arm of any branch, and §Solver-half's rule for an undecided relation is that uncertainty KEEPS the
 * arm.
 *
 * IT READS ONLY WHAT THE VECTORS SAY. An ancestry is FILTERED to worlds that have themselves crossed as a
 * head (world_ancestry), so a fork point that never sent anything is named in neither vector and two arms
 * below it read as CONTRADICT with no fork point between them — which is the sound answer (they do
 * contradict) and is why the fork point below is a separate question with its own "there is none" answer. */
typedef enum {
    WORLD_REL_SAME,          /* one world: the same sending timeline, posting again */
    WORLD_REL_ANCESTOR,      /* `a` is an ancestor of `b`: `b` is `a` continued past a branch */
    WORLD_REL_DESCENDANT,    /* `b` is an ancestor of `a` */
    WORLD_REL_INDEPENDENT,   /* two forests: different documents, or different sessions of one */
    WORLD_REL_CONTRADICT     /* one forest, neither above the other: two arms of one branch */
} WorldRel;
/* The relation between two history points, `a` emitted at `a_at` and `b` at `b_at` (world_point_write's pair). An
   ancestor's point after the coordinate at which the other's chain left it names that world's other child, so
   ANCESTOR and DESCENDANT read CONTRADICT there; SAME is SAME at any points. */
WorldRel world_vec_relate(const char *a, int64_t a_at, const char *b, int64_t b_at);

/* …AND THE SAME QUESTION ASKED OF A WORLD THIS INSTANCE STILL HOLDS, against a timeline some peer NAMED back
 * at it. The relation is the one above and the answers are the same five; what differs is that only ONE side
 * arrives as text.
 *
 * IT IS NOT `world_vec_relate` WITH A SERIALIZED SECOND OPERAND, AND THE DIFFERENCE IS A SIDE EFFECT RATHER
 * THAN A CONVENIENCE — the identical split `world_name` is held apart from `world_serialize` for. Producing a
 * vector for a live flow marks its world `sent`, and `sent` is the filter world_serialize's own paragraph
 * describes: a world called sent is named in the ancestry of every vector minted below it from then on. A
 * caller that merely wants to COMPARE has sent nothing to anybody, and the one caller this exists for asks it
 * of EVERY LIVE FLOW on every arriving operation — so serializing to compare would call this instance's whole
 * frontier sent, and the chain would then grow with the number of BRANCHES rather than with the fork depth,
 * which is `world_vector_write`'s own CHECK on any page whose boot flow forks freely.
 *
 * THE ANCESTRY IS WALKED LOCALLY AND UNFILTERED, WHICH IS STRICTLY MORE EXACT THAN THE WIRE FORM. `w` was
 * minted here, so this registry holds its fork edges; a vector's transmitted chain names only the ancestors
 * that have themselves crossed, and a fork point that never sent anything is absent from it. Comparing a
 * filtered chain against a filtered chain is the sound answer for two FOREIGN vectors (world_vec_relate's own
 * paragraph says so) and is a FALSE `CONTRADICT` here, where the unfiltered edges are in hand: an addressee
 * that really is an ancestor of a live flow would read as the other arm of a branch and that flow would be
 * refused work it is entitled to. So `vec`'s own ancestry field is not read at all — only its HEAD is — and
 * both directions are decided by walking this table.
 *
 * `vec` IS ATTACKER TEXT. It arrives on a record another WASM instance wrote (SECURITY.md makes every one of
 * them untrusted), so a head that claims THIS document and THIS generation and names a serial past the minted
 * table is a forgery, and the release build would index past the table rather than answer a different
 * question — which is why that one is a CHECK. A head naming another document or another generation needs no
 * such test: it is answered INDEPENDENT before any table is touched, exactly as two foreign vectors are. */
/* `at` is the point the peer heard `vec` at: an ancestor of `w` addressed at a point after the coordinate at which
   `w`'s chain left it is CONTRADICT, as world_vec_relate reads it. */
WorldRel world_vec_relate_held(const char *vec, int64_t at, WorldId w);

/* THE NEAREST FORK POINT A VECTOR NAMES — its first ancestor, as a vector of its own (a head with no ancestry,
   which is all the relation above needs of it). Heap; the caller frees. NULL when the vector names no ancestor.
   NULL IS A REAL ANSWER AND NOT AN ERROR: a ROOT world is a flow its instance created from the baseline, so
   there is no branch at which some other timeline of the sending document could have been taken instead — and
   a receiver that must fork "the arm that did not receive this" has nowhere to fork it. The caller says what
   that means for it; nothing here may invent a branch that was never taken.
   ALLOCATED RATHER THAN WRITTEN INTO A CALLER'S ARRAY, for the reason neither buffer above takes a capacity: a
   document NAME nests one component per navigable depth, so any constant a caller could pass is a cap on the
   frame tree, and world_name_write CRASHES on a truncation rather than returning a shorter name. The size is
   taken from the vector itself, which is always enough — the ancestor's name is one FIELD of it, written by
   the same world_name_write that spells the head. */
char *world_vec_fork_point(const char *vec);

/* THIS INSTANCE'S SEGMENT for a world minted ELSEWHERE, materialized on first use by forking the nearest
   ancestor present in `ancestry` (nearest first, as world_ancestry writes it), or empty if none is. `at` holds
   each ancestor's coordinate, kept in the vector the segment is parked under. Borrowed: the registry owns it until
   world_release. */
CowDelta *world_segment(JSContext *ctx, WorldId w, const WorldId *ancestry, const int64_t *at, int n_anc);
/* Each foreign segment's chain marked as one a switch-in may apply (cow.h's cow_chain_mark_resident): the dev
   oracle of the pin each segment holds while the table holds it, since a delivery switches a segment in. */
#if APICLIENT_DEV
void world_segments_mark_resident(void);
#endif

/* Has this instance already materialized a segment for `w`? The sender asks the equivalent question about a
   peer before mirroring a fork; here it is what makes "materialized lazily" observable to a fixture. */
bool world_has_segment(WorldId w);

/* WHAT THIS SEAM HAS ACTUALLY DONE IN THIS INSTANCE: how many foreign worlds hold a segment here, and how many
   of those were materialized by FORKING an ancestor rather than starting from this instance's baseline. It
   belongs in the result document for the reason the context-switch count does — whether the nearest-ancestor
   fork ever runs cannot be inferred from the messages that arrived, and a mechanism nobody can see run is
   indistinguishable from one that has never run. Cumulative, and `forked` counts materializations rather than
   segments so a released-and-rebuilt world counts twice: it is a record of what the seam DID. */
void world_segment_stats(int *materialized, int *forked);

/* …AND HOW MANY IT HOLDS RIGHT NOW, WHICH IS A DIFFERENT QUESTION — and the one above answered it wrongly for
 * as long as the cold tier has existed. `materialized` is a HISTORY: it counts materializations, world_release
 * never decrements it, and the paragraph above says so in as many words ("a record of what the seam DID").
 * cold_park read it to decide a PRESENT-TENSE fact — "the frontier was parked while this instance HOLDS a
 * segment of a FOREIGN world" — and test_forced.c's world_registry_selftest materializes four peer worlds at
 * startup and RELEASES all four, so that instance holds none while the counter reads 4 for the rest of the
 * process. The first park that fixture ever succeeded in taking therefore aborted on a peer it does not have,
 * naming the cross-instance park (a large piece of work with the offscreen route in it) as the thing to build
 * next. A count that only ever rises cannot answer a question whose answer can fall, so they are two names and
 * neither is a parameter of the other. The two coincided in every host there had ever been, because the
 * operation that makes them differ had no caller; it has one now, so `held` far below `made` is the ordinary
 * reading of a seam whose senders have finished, and `held == made` is a peer every one of whose senders is
 * still running. */
int world_segments_held(void);

/* …AND THE CROSS-TIER FORM OF EVERY ONE OF THEM, which is what lets an instance that has ANSWERED anything
 * park at all. Returns how many, each written in world_serialize's own grammar and borrowed until the next
 * call; `world_registry_free` frees the array.
 *
 * WHAT A FOREIGN SEGMENT IS IN COLD-TIER TERMS. It is a CowDelta — the one structure solver/cold.h says cannot
 * be written down, because a CowEntry names its target by a LIVE HEAP POINTER — and it is worse than a local
 * flow's delta in the one way that matters: no flow of THIS frontier produced it, so no recipe of ours replays
 * it. It was materialized by an arrival from a PEER's flow, keyed on that flow's world, and cold_park refused
 * the whole park while one was held rather than drop it.
 *
 * SO WHAT CROSSES IS THE VECTOR IT WAS MATERIALIZED FROM — the world's NAME and the ancestry the sender wrote
 * — and that is a RECIPE and not a serialization in disguise, by exactly the argument cold.h makes about the
 * decision chain: world_segment is a pure function of (vector, what this instance already holds), so replaying
 * the vector in the resumed session rebuilds the same segment the same way the first arrival built it. The
 * bytes of the delta are not written; the OPERATION that produced it is. It is also the only form that could
 * cross: a `uint32_t doc` is this instance's handle into its own table and means a different document in a
 * peer's, which is why the wire form names documents and the vector is kept rather than the WorldId.
 *
 * AND THE VECTOR IS THE WHOLE RECIPE EXACTLY WHILE THE SEGMENT IS EMPTY, which is asserted here rather than
 * assumed — the same statement engine.c makes at all four arrival sites, from the other end. A segment gains
 * CONTENT only when this instance runs page code under a foreign world, which is the JOIN engine_route names
 * and which does not exist yet; the day it does, those writes were produced by the peer's records and the
 * recipe is the ordered LOG of them, not these bytes. The refusal moves to that line rather than disappearing.
 *
 * IN MATERIALIZATION ORDER, which is what makes the replay reach the same answer rather than nearly it. A
 * segment forks the nearest ancestor PRESENT when it is materialized, so an ancestor always has a lower
 * position than anything forked from it, and emitting in that order means the rebuild's forward pass finds
 * every ancestor already there. world_release preserves the order for this reason and not for tidiness. */
int world_segments_park(const char *const **vectors);

/* WHOSE LIFETIME A FOREIGN SEGMENT HAS, AND THE TWO DEATHS THAT END IT.
 *
 * A segment is materialized by the RECEIVING instance, keyed on the SENDING flow's world, and it must survive
 * every later arrival that could name that world: the world itself (a flow posts twice), or any DESCENDANT of
 * it, since world_segment materializes a child by FORKING the nearest ancestor present. So the segment for `w`
 * is reachable exactly while some live flow of the minting instance has `w` on its world chain — `w` itself, or
 * `w` as a retired fork point above it. Only the MINTING instance can know that, which is why the release is a
 * notice and not a decision the holder takes.
 *
 * A LIVE FLOW'S WORLD IS NEVER RETIRED (world_mint_child retires the fork point and mints a child for BOTH
 * arms), so the chain is decidable from two facts per minted row and no walk: whether a live flow HOLDS it, and
 * how many of its children are still live. `w` dies when the flow holding it leaves the frontier, and every
 * ancestor whose LAST live descendant it was dies with it — one collapse up the chain, no refcount on the
 * segment, no ceiling on anything.
 *
 * BOTH RETURN THE NAMES A PEER MAY BE HOLDING A SEGMENT FOR — the ones that actually CROSSED — written in
 * world_serialize's own field grammar and borrowed until the next call. A world whose death has been announced
 * is no longer `sent`, so no death is announced twice and the two entry points cannot double-count. The caller
 * announces them (engine_notify_worlds_gone), because a notice is the host's line and not the registry's. */
int world_flow_gone(WorldId w, const char *const **names);

/* …AND THE SESSION'S OWN DEATH, which is not the sum of the flow deaths above. A park writes the frontier out
   as RECIPES and the resumed session mints in a disjoint generation (world_session), so every name this session
   ever put on the wire is unusable from that instant — while the peer that never left memory still holds a
   segment for each of them. Announced at the PARK and not at the teardown that follows it, because by the
   teardown the host has drained its last notices. */
int world_session_gone(const char *const **names);

/* The world is gone: release this instance's segment. Releasing a world with no segment is not an error — a
   world that never wrote here never had one, and the sender deliberately does not track which peers a flow
   reached, so a death is BROADCAST and this no-op is what makes that free. */
void world_release(JSContext *ctx, WorldId w);

#endif
