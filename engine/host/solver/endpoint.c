/* @H endpoint surface — see endpoint.h. Findings are C data; params + values merge in C; emit is C. */
#include "solver/endpoint.h"
#include "solver/assumption_log.h"
#include "core/json_buf.h"
#include "solver/compose.h"   /* the edge splices' leading comma */
#include "solver/metrics.h"   /* the edge rows, declared in solver/metrics/{fetch,xhr}_edge.def */
#include "core/mime/mime_type.h"
#include "solver/concolic.h"
#include "solver/engine.h"    /* the provenance's one wire spelling; this surface prints the same three words */
#include "solver/flow.h"
#include "solver/operation.h"
#include "solver/novelty.h"   /* what a mint or a header gain is worth: its identity against the product */
#include "solver/pending.h"   /* …and PROV_*, the vocabulary those words spell */
#include "solver/act_list.h"   /* the acts a sighting's flow performed */
#include "solver/body_text.h"  /* a body read back from its text */
#include "solver/body_wire.h"  /* …and from the wire format its type names */
#include "solver/attack.h"     /* a verification's attack, composed as a PoC's is */
#include "solver/attacker_window.h"
#include "solver/witness_verify.h"   /* the queue an eligible witness is verified through */
#include "solver/witness_set.h"      /* a witness's entries, shared with the witnesses under it */
#include "solver/solve.h"            /* the request class an attacker-chosen host is handed to */
#include "core/dom/document.h"       /* the base an address prefix is parsed against */
#include "core/url/url.h"
#include "core/html/html_base_element.h"   /* the base element that decides a relative address's host */
#include "core/url/origin.h"          /* the origin a destination is compared by */
#include "core/fetch/fetch.h"         /* Fetch's same-origin test over an unknown address */
#include "core/fetch/headers.h"       /* Fetch's comparison of header names */
#include "core/timing/thread_work.h"  /* the analysis span a sighting runs in */
#include "check.h"
#include <ctype.h>
#include <limits.h>
#include <stdlib.h>
#include <string.h>
#include <stdio.h>
#include "solver/reclaim.h"
#include "solver/hash_index.h"
#include "solver/paged.h"
#include "solver/bookkeeping.h"   /* what a record's witness walks, in dev builds */

/* Where the value landed in the request. A reviewer replays a path param by substituting it into the address, a
   query param by appending it and a body param by encoding it into the payload, so the location is half of what a
   param is: two params of one name in two places are two params. */
typedef enum { EP_QUERY = 0, EP_PATH, EP_BODY } EpLoc;
static const char *const ep_loc_name[] = { "query", "path", "body" };

/* A param states several facts that merge across sightings by different rules.
 *
 * `vals` is provenance and example: each entry is a value the code computed on some path, so the merge is a union;
 * another path computing another value adds knowledge and takes none away.
 *
 * `excl`, `bnd` and `pred` are domain. An exclusion is a token some flow's own equality gate proved this hole is
 * not, a bound an ordering gate's interval, and a predicate a method-call gate (`path.startsWith("/api")`, the
 * shape @H names), which determines neither a value nor an interval. The record's claim is about the endpoint, so
 * only a constraint every observed path obeyed is true of it: the sets intersect, and a bound widens to the
 * interval hull (two paths with `x >= 5` and `x >= 10` leave `x >= 5`; with `x >= 5` and `x <= 3`, no bound on
 * either side). A sighting that observed no bound or predicate erases it, since a path that reached the request
 * without obeying the claim disproves it. Within one flow gates conjoin instead (`if (x > 5 && x < 100)`);
 * concolic.c owns that half and this file the across-paths half.
 *
 * `has_hole` says whether this param's value named a hole at the read, that is whether `kv_add` could ask the flow
 * anything: a fact about the observation rather than a constraint on the value, so it unions as `vals` does.
 * Intersecting would answer `concrete` for a param one path did mint from a hole and make a coverage fraction read
 * higher than the truth; the union errs toward understating coverage. It cannot be re-derived downstream:
 * `kv_pairs` emits the aligned example where the shape held a hole, so a param minted from `{location.hash}`
 * renders `validValues:["abc"]`, the same bytes as a computed one. */
typedef struct { int has_lo, has_hi; double lo, hi; int lo_incl, hi_incl; char *lo_txt, *hi_txt; } ParamBound;
typedef struct { char *name; EpLoc loc; char **vals; int nvals, vcap;
                 char **excl; int nexcl; ParamBound bnd;
                 ConcolicPred *pred; int npred;
                 ConcolicLooseEq *leq; int nleq; int has_hole; } Param;
typedef struct { char *name; char *value; } EpHeader;   /* the transport half: what the request must carry */
/* What one sighting's flow assumed (endpoint.h's `witness`): pins, each a source and the value its equality
   determined, and assumed decisions that determined no value, each the condition and the arm taken or the
   operation and the completion. A record keeps the sightings that rely on the fewest things (endpoint_witness_file)
   and never merges two, since their union would state a combination no flow assumed. `asked` is 0 where no flow
   stood, so the question was not asked; an empty asked witness is the flow having assumed nothing. `set` is the
   entries, one reference on concolic_witness_set's version, which shares every entry a witness filed further up the
   path holds, and `stated` the number the rows state it under (solver/assumption_log.h). `nacts` and `nset` are what
   it relies on: its acts, WIT_ACTS_NONE where a called member has no act a person can perform, and the entries. */
/* `verify` is what firing it established, in the order a merge may only raise (endpoint.h's `verification`):
   no candidate could be minted for it, a verification run was minted and has not yet observed it, or such a
   run reached its request assuming nothing of its own, written when a record files it. `acts` is the act list the sighting's flow performed
   (solver/act_list.h): a JSON array, `[]` for none, or `null` where a called member has no act a person can
   perform; owned. `vpiece` is what its verification run must observe: the
   witnessed method and path (a pin's value reaching a gated request), or the address, the header `vheader` or
   the body rooted in `vroot` in the run's own provenance (both owned). `vcanon` (owned) is the key's third
   field: witness_canon's spelling for a pin's, and the piece and root for a marked piece's, so one run checks every witness of
   the record that marks the piece through that root. */
typedef enum { WIT_VERIFY_NO_CANDIDATE = 0, WIT_VERIFY_CANDIDATE, WIT_VERIFY_VERIFIED } WitVerify;
typedef enum { WIT_VPIECE_PATH = 0, WIT_VPIECE_ADDRESS, WIT_VPIECE_HEADER, WIT_VPIECE_BODY } WitPiece;
/* `world` and `work` are where the sighting stood: its flow's world (solver/world.h's world_name, owned) and its
   path coordinate there (engine_clock_coord), so a reader can step to the world and the work that emitted it. */
/* `example` hashes the request the sighting asked for, its param values, headers and body, and `shows` is whether it is
   the one that shows some of them: the first of the record's sightings to bring it, or a simpler one of that request. */
/* A witness another took the place of is `gone` and holds nothing: its index in the record is never another's, since
   the zone's store names it by that. `proof` is a verified one's entry in g_verified, one past its index. `told` is
   whether the zone took it, and `queued` whether it stands in the take's queue. */
typedef struct { int asked; WitSet *set; int stated; int nacts, nset; WitVerify verify; int proof; char *acts;
                 WitPiece vpiece; char *vheader; char *vroot; char *vcanon; char *world; int64_t work;
                 uint64_t example; int shows;
                 int queued, told, gone; } Witness;
enum { WIT_ACTS_NONE = INT_MAX };
/* `mechanisms` is each EndpointMechanism a sighting was, a navigation that sent a body being the page's code composing a
   request, and `reply_data` whether its reply was a script that handed data to a function the address names
   (endpoint_mark_data): what the record is follows from the two (endpoint_kind). */
/* `prov` is what this record is evidence of, part of its identity rather than a label (endpoint.h has why the
   pending line's most-observed fold is right there and wrong here): every value, exclusion, bound and predicate on
   a record was observed at one grade, because a sighting at another grade cannot reach it. */
/* `pre_program` is whether this instance had run a line of any program when this record was minted, the one fact
   about a sighting `prov` cannot carry (endpoint.h's census contract; solver/engine.h's
   `engine_any_program_started`). A property of the mint, not of the address: a later sighting of a recorded
   address teaches the surface no new endpoint, so the question is whether the sighting that created the record
   needed the page's code to run, and a flag re-armed on every merge would answer it about the last sighting. */
/* One span of an address's path: the page's own bytes (`hole` 0), or a hole this engine spelled with the delivery
   root of the unknowns there, NULL where none entered through a minted source. Both strings owned. */
typedef struct { char *text; char *root; int hole; } EpSpan;
typedef struct { EpSpan *s; int n, cap; } EpSpans;

/* `text` (of `n` bytes, borrowed) appended to `sp`: a page span joins the page span before it, a hole is its own.
   `root` is taken. */
static void spans_add(EpSpans *sp, const char *text, size_t n, int hole, char *root) {
    DCHECK(hole || !root, "a span of the page's own bytes was given a root");
    if (!hole && sp->n && !sp->s[sp->n - 1].hole) {
        EpSpan *last = &sp->s[sp->n - 1];
        size_t had = strlen(last->text);
        char *grown = realloc(last->text, had + n + 1);

        CHECK(grown, "endpoint: OOM growing an address span");
        memcpy(grown + had, text, n);
        grown[had + n] = 0;
        last->text = grown;
        return;
    }
    if (sp->n == sp->cap) {
        int cap = sp->cap ? 2 * sp->cap : 4;
        EpSpan *grown = realloc(sp->s, (size_t)cap * sizeof *grown);

        CHECK(grown, "endpoint: OOM growing an address's spans");
        sp->s = grown;
        sp->cap = cap;
    }
    sp->s[sp->n].text = reclaim_strndup(text, n);
    CHECK(sp->s[sp->n].text, "endpoint: OOM copying an address span");
    sp->s[sp->n].root = root;
    sp->s[sp->n].hole = hole;
    sp->n++;
}

static void spans_free(EpSpans *sp) {
    for (int i = 0; i < sp->n; i++) { free(sp->s[i].text); free(sp->s[i].root); }
    free(sp->s);
    *sp = (EpSpans){ 0 };
}

typedef struct { char *method; char *path; Param *params; int np, pcap;
                 EpHeader *hdrs; int nh, hcap; int reply_data; unsigned mechanisms;
                 int prov; int pre_program; int door;
                 /* `driven` is whose act the sighting was (solver/engine.h's PENDING_DRIVEN_*), part of the
                    identity beside `prov`: a drive's values are offered as examples marked driven, so they may
                    not merge into the page's own record. */
                 int driven;
                 /* `addr_class` is whether the run had determined the address when it recorded it (endpoint.h's
                    ENDPOINT_ADDRESS_CLASSES has each word's claim). No
                    producer states it: it is read off the `url` value's own concolic provenance at the door.
                    Merged by a max over the list's order, unlike `door` and `pre_program`, which are properties of
                    the mint: that some observed path composed the address from a value it had not determined
                    (and, at the top of the list, that some path's unknown was supplied from outside this engine)
                    is not taken back by a later sighting that proved less. */
                 int addr_class;
                 /* `witness_class` is whether this address may rest on a witness this engine chose (endpoint.h's
                    ENDPOINT_WITNESS_CLASSES). Merged like `addr_class`,
                    by a max over its list's order: a sighting that could ask outranks one that could not, and a
                    path that had chosen a witness is not taken back by a later one that had not. The two fields
                    differ in what each order means, not in the shape of the merge. */
                 int witness_class;
                 /* Which sources the address value's bytes entered through, as concolic.h's `concolic_root_c`
                    spells them: the delivery provenance of the address. A diagnostic, never an operand of the
                    class: `address_class_of` asks concolic.h's `concolic_root_whose_any` of the value, a fact the
                    mint stated and every derivation carried, and a classification keyed on this string's spelling
                    would be a match rather than a run. It is the root of the sighting whose class the record
                    carries, written at the mint and replaced on the line that raises the class, so class and root
                    are always one sighting's. NULL is two positive statements: a value that is not this engine's
                    concolic at all, or one whose bytes entered through nothing minted as a source. The first is
                    `addr_class == EPA_CONCRETE` and the second is not, so the class on the same row tells them
                    apart, which is why the emit spells NULL in two JSON types. */
                 char *addr_root;
                 /* The address `path` as spans in its order, whose texts concatenate to it: the page's bytes, and
                    each re-spelled hole with the root of the unknowns it spells (concolic_shape_root). Written
                    with `addr_root`, by the same sighting, so the two agree. Owned. */
                 EpSpans spans;
                 /* The URL the address's first span, page bytes, reads as (request_address), owned and written with
                    `spans`; NULL where the address begins with a hole or that is no URL. */
                 char *resolved;
                 /* What makes the record security-relevant, per piece: the delivery root of the first sighting
                    whose address or a header (by name) an attacker source roots on a path an attacker reaches,
                    and every distinct root the body's pieces (its shape unknown, its spans) carry; NULL, or no
                    entry, while there is none. Each is raised and never cleared, the max-merge `addr_class`
                    takes. `atk_victim_act` is whether every marking sighting's path needed a victim act: a
                    min-merge, since one sighting that needed none shows the request is sent without one. */
                 char *atk_addr_root;
                 char **atk_body_roots; int natk_body;
                 struct { char *name, *root; } *atk_hdrs; int natk_hdrs;
                 int atk_victim_act;
                 /* What the record's sightings state beside the mark (endpoint.h's `credentials`, `destinations`,
                    `attackerNeeds` and `assumes`), each the set its sightings stated, merged by
                    endpoint_sight_merge: `creds_seen` a bit per FetchCredentialsMode a sighting's producer stated
                    (FETCH_CREDENTIALS_UNPLACED's bit where one stated none); `dest_seen` a bit per EpDest; the
                    distinct marking sightings' deliveries (owned JSON), with `atk_common` whether some one's sources
                    are all address components; `asets` the minimal assumption sets, an antichain under inclusion,
                    of the sightings a flow stood at (`asm_asked`). */
                 unsigned creds_seen, dest_seen;
                 int atk_common, asm_asked;
                 char **atk_deliveries; int natk_deliveries;
                 struct EpAssumeSet *asets; int nasm;
                 /* What an attacker must bring about for the request (endpoint.h's `attackerPart`), of the sightings on a
                    path an attacker reaches: `opened` once one needed no value of an attacker's source and no message,
                    `opened_unacted` once one of those needed no act of the person's either; and of the others, each
                    distinct `{victimAct, sources}` it needed (owned JSON), in the order they came. */
                 int opened, opened_unacted;
                 char **triggers; int ntriggers;
                 /* The minimal input class (endpoint.h's `inputClass`): per attacker source some asked sighting
                    depended on, sorted by source, the weakest class any asked sighting's path needed of it (one
                    that did not depend on it needed `any`), over `inp_asked` asked sightings. */
                 struct EpInput *inp; int ninp, inp_asked;
                 /* The first sighting's body: its type, and the bytes the request sends where no structure was read
                    (`body_node` below), which are the page's own and never an unknown's spelling. */
                 char *body_mime, *body_b64;
                 /* The body's structure and encoding (solver/body_node.h), one reference, with every sighting's
                    texts merged into it; NULL while no sighting had one. */
                 BodyNode *body_node; BodyEncoding body_encoding;
                 /* The operations its request states (solver/operation.h), part of the identity. */
                 Operations ops;
                 /* The documents its sightings were asked by, each once: a worker's realm is its owner's. */
                 uint32_t *docs; int ndocs;
                 Witness *wit; int nwit, witcap;
                 /* The least acts and assumptions its sightings relied on: `acts` rising and `set` falling. */
                 struct { int acts, set; } *least; int nleast;
                 /* How many times a run asked for it. */
                 long sightings;
                 /* The record's identity against the product (solver/novelty.h), over exactly the fields
                    `same_identity` compares, written at the mint and asserted equal at every merge. */
                 NoveltyId id;
                 /* Whether the record's row stands in the take's queue (it changed since the zone last took it), and
                    whether the zone has taken it once. */
                 int queued, stated; } Endpoint;

/* See endpoint.h. The switch is generated from the list the enum is, so a door added to `ENDPOINT_DOORS` gains its
   arm in the same expansion, unlike `ep_loc_name`'s hand-kept table, which needs a `CHECK` at every subscript. The
   fallthrough is a CHECK, as in `engine_provenance_token`: this runs once per emitted row in every build, a zero
   arrives here only in release (where the mint's DCHECK is compiled out), and a plausible mechanism name published
   on an @H record is worse than a crash. */
const char *endpoint_door_token(int door) {
    switch (door) {
#define ENDPOINT_DOOR_ARM(id, token, mechanism) case id: return token;
    ENDPOINT_DOORS(ENDPOINT_DOOR_ARM)
#undef ENDPOINT_DOOR_ARM
    }
    CHECK_FAILF("endpoint: an @H record states the door %d, which is none of endpoint.h's ENDPOINT_DOORS — every "
                "producer states its door and the mint refuses an unstated one, so this record reached the surface "
                "without a producer naming the mechanism that composed it",
                door);
}

/* What a sighting at `door` was, `sends_body` whether its request carries one. */
static EndpointMechanism sighting_mechanism(int door, int sends_body) {
    switch (door) {
#define ENDPOINT_MECHANISM_ARM(id, token, mechanism) \
    case id: return (mechanism) == EPM_NAVIGATION && sends_body ? EPM_CODE : (mechanism);
    ENDPOINT_DOORS(ENDPOINT_MECHANISM_ARM)
#undef ENDPOINT_MECHANISM_ARM
    }
    CHECK_FAILF("endpoint: a sighting states the door %d, which is none of endpoint.h's ENDPOINT_DOORS", door);
}

/* Whether the address names nothing: it begins with a hole, no hole in it has an example, and the page's own bytes in
   it hold no letter or digit. */
static int address_names_nothing(const Endpoint *e) {
    if (!e->spans.n || !e->spans.s[0].hole) return 0;
    for (int i = 0; i < e->spans.n; i++) {
        if (e->spans.s[i].hole) continue;
        for (const char *c = e->spans.s[i].text; *c; c++)
            if ((unsigned char)*c >= 0x80 || isalnum((unsigned char)*c)) return 0;
    }
    for (int i = 0; i < e->np; i++)
        if (e->params[i].loc == EP_PATH && e->params[i].nvals) return 0;
    return 1;
}

static EndpointKind endpoint_kind(const Endpoint *e) {
    DCHECK(e->mechanisms, "a record holds no sighting's mechanism");
    if (e->reply_data || (e->mechanisms & EPM_CODE))
        return address_names_nothing(e) ? EPK_UNDETERMINED : EPK_CALL;
    return e->mechanisms & EPM_NAVIGATION ? EPK_PAGE : EPK_ASSET;
}

static const char *endpoint_kind_token(EndpointKind kind) {
    switch (kind) {
#define ENDPOINT_KIND_ARM(id, token) case id: return token;
    ENDPOINT_KINDS(ENDPOINT_KIND_ARM)
#undef ENDPOINT_KIND_ARM
    case EPK_COUNT: break;
    }
    CHECK_FAILF("endpoint: a record is of the kind %d, which is none of endpoint.h's ENDPOINT_KINDS", (int)kind);
}

/* See endpoint.h. `endpoint_door_token`'s construct and severity, one list over: this runs once per emitted row
   too, so a release fallthrough would write whatever the register held into a published key. There is no
   `EPA_UNSTATED` arm, because no producer can forget: the class is derived at the door from the address value
   (`address_class_of`). */
const char *endpoint_address_class_token(int cls) {
    switch (cls) {
#define ENDPOINT_ADDRESS_CLASS_ARM(id, token) case id: return token;
    ENDPOINT_ADDRESS_CLASSES(ENDPOINT_ADDRESS_CLASS_ARM)
#undef ENDPOINT_ADDRESS_CLASS_ARM
    }
    CHECK_FAILF("endpoint: an @H record states the address class %d, which is none of endpoint.h's "
                "ENDPOINT_ADDRESS_CLASSES — `address_class_of` returns a member of that list on every arm, so "
                "something other than the mint wrote this field",
                cls);
}

/* See endpoint.h. `endpoint_address_class_token`'s construct and severity, with that list's banner's extra reason:
   this word is the only published bound on how much of the surface rests on bytes this engine chose, and a release
   build publishing a word nothing decided would put a measurement under a figure nobody took. */
const char *endpoint_witness_class_token(int cls) {
    switch (cls) {
#define ENDPOINT_WITNESS_CLASS_ARM(id, token) case id: return token;
    ENDPOINT_WITNESS_CLASSES(ENDPOINT_WITNESS_CLASS_ARM)
#undef ENDPOINT_WITNESS_CLASS_ARM
    }
    CHECK_FAILF("endpoint: an @H record states the witness class %d, which is none of endpoint.h's "
                "ENDPOINT_WITNESS_CLASSES — `witness_class_now` returns one of exactly three members, so something "
                "other than the mint wrote this field",
                cls);
}

/* What the running path has chosen, asked only where there is a path to ask (endpoint.h has each member's claim).
   The gate is not defensive: `engine_pinned_of_running_path` DCHECKs that a flow stands, and a record minted before
   this instance started any program is an ordinary population (`pre_program` counts it), so asking unconditionally
   would abort on the commonest document shape. `unasked` makes the gate a statement: the question was not asked,
   a different fact from `no-witness`. */
static int witness_class_now(void) {
    if (flow_running() == NULL) return EPW_UNASKED;
    return engine_pinned_of_running_path() ? EPW_MAY_REST_ON : EPW_NO_WITNESS;
}

/* The running flow's witness, read at the act: its pins and its assumed decisions (concolic_witness_set), and how many
   acts it performed. witness_spell adds what a kept one states. */
static Witness witness_now(void) {
    Witness w = { 0 };
    long visited;
    BookSpan span;

    if (flow_running() == NULL) return w;
    BOOK_BEGIN(&span, BOOK_WITNESS);
    w.asked = 1;
    w.set = concolic_witness_set(&visited);
    w.nset = wit_set_count(w.set);
    w.nacts = act_list_drivable(flow_running()) ? act_list_n(flow_running()) : WIT_ACTS_NONE;
    BOOK_UNITS(&span, visited);
    BOOK_END(&span);
    return w;
}

/* The acts and the world of `w`, just read off the running flow, as a row states them. */
static void witness_spell(Witness *w) {
    int no_act, unsolved;
    char *refused, *dl, *acts = act_list_json(flow_running(), &no_act, &unsolved, &refused, &dl);

    DCHECK(w->asked && !w->acts && !w->world, "a witness's statement was spelled for no flow, or twice");
    DCHECK(no_act == (w->nacts == WIT_ACTS_NONE), "a sighting's acts were counted as a list it does not state");
    w->acts = no_act ? reclaim_strdup("null") : acts ? acts : reclaim_strdup("[]");
    CHECK(w->acts, "endpoint: OOM recording a sighting's acts");
    if (no_act) free(acts);
    free(refused);
    free(dl);
    w->world = world_name(flow_running()->world);
    w->work = engine_clock_coord();
}

static int witness_has_pin(const Witness *w) { return wit_set_pins(w->set) > 0; }

static void witness_free(Witness *w) {
    wit_set_unref(w->set);
    free(w->acts);
    free(w->vheader);
    free(w->vroot);
    free(w->vcanon);
    free(w->world);
    *w = (Witness){ 0 };
}

/* The verification keys a run of this session has observed (endpoint_verify_observe). A witness filed after its
   key was observed is verified at the filing. Beside each key is its proof, as a PoC states one: the attack the
   observing run's world delivered (attack_json) and its recipe (solve_record_recipe) with the recipe's length and
   SHA-256, all owned; or, where that run's acts are not a PoC's (a member no person calls, or a message whose
   data the run did not deliver), both NULL and `refused` (static) saying which. */
typedef struct { char *key; char *attack; char *recipe; size_t recipe_len; char digest[65]; const char *refused; }
    Verified;
static Verified *g_verified;
static int g_verified_n, g_verified_cap;
static HashIndex g_verified_index = HASH_INDEX_INIT;   /* by key */

static const Verified *verified_of(const char *key) {
    const uint64_t h = hash_mix_text(HASH_SEED, key);

    for (int i = hash_index_first(&g_verified_index, h); i; i = hash_index_next(&g_verified_index, i))
        if (!strcmp(g_verified[i - 1].key, key)) return &g_verified[i - 1];
    return NULL;
}
static int verified_key(const char *key) { return verified_of(key) != NULL; }

/* `w` was filed under `key`: verified where a run has observed the key, whose proof it is, and else a candidate. */
static void witness_verify_filed(Witness *w, const char *key) {
    const Verified *v = verified_of(key);

    w->verify = v ? WIT_VERIFY_VERIFIED : WIT_VERIFY_CANDIDATE;
    w->proof = v ? (int)(v - g_verified) + 1 : 0;
}

static const char *const wit_verify_token[] = { "no-candidate", "candidate", "verified" };

/* A verified witness's proof on its record: the `attack`, `recipeDigest` and `recipe` (hex, since its fields
   hold any octet) of the run that observed its key, as a fire-verified PoC states them. */
static void witness_proof_json(JsonBuf *b, const Witness *w) {
    const Verified *v;

    CHECK(w->proof > 0 && w->proof <= g_verified_n, "endpoint: a verified witness names no observed key");
    v = &g_verified[w->proof - 1];
    if (v->refused) { json_buf_raw(b, ","); json_buf_key(b, "proofRefused"); json_buf_str(b, v->refused); return; }
    json_buf_raw(b, ","); json_buf_key(b, "attack"); json_buf_raw(b, v->attack);
    json_buf_raw(b, ","); json_buf_key(b, "recipeDigest"); json_buf_str(b, v->digest);
    json_buf_raw(b, ","); json_buf_key(b, "recipe"); json_buf_raw(b, "\"");
    for (size_t k = 0; k < v->recipe_len; k++) json_buf_printf(b, "%02x", (unsigned char)v->recipe[k]);
    json_buf_raw(b, "\"");
}

/* A decision's `over` (endpoint.h's `witness`): the word of each of its ConcolicOver bits, in concolic.h's order. */
static void witness_over_json(JsonBuf *b, unsigned over) {
    int first = 1;

    CHECK(over != 0 && over < 1u << CONCOLIC_OVER_COUNT, "endpoint: an assumed decision is over no population");
    json_buf_raw(b, ","); json_buf_key(b, "over"); json_buf_raw(b, "[");
    for (int bit = 0; bit < CONCOLIC_OVER_COUNT; bit++) {
        if (!(over & 1u << bit)) continue;
        if (!first) json_buf_raw(b, ",");
        json_buf_str(b, concolic_over_word(bit));
        first = 0;
    }
    json_buf_raw(b, "]");
}

/* Stated fact `n` of the assumption log (endpoint.h's ENDPOINT_TAKE_SPELLING). */
static void fact_json(JsonBuf *b, int n) {
    const WitEntry *x = assumption_log_stated_fact(n);

    json_buf_raw(b, "{"); json_buf_key(b, "fact"); json_buf_printf(b, "%d,", n);
    switch (x->what) {
    case WIT_PIN:
        json_buf_key(b, "source"); json_buf_str(b, x->subject);
        json_buf_raw(b, ","); json_buf_key(b, "value"); json_buf_str(b, x->value);
        json_buf_raw(b, ","); json_buf_key(b, "kind"); json_buf_str(b, concolic_lit_report_name(x->kind));
        break;
    case WIT_BRANCH:
        json_buf_key(b, "decision"); json_buf_str(b, x->subject);
        json_buf_raw(b, ","); json_buf_key(b, "taken"); json_buf_raw(b, x->taken ? "true" : "false");
        witness_over_json(b, x->over);
        break;
    case WIT_OUTCOME:
        json_buf_key(b, "decision"); json_buf_str(b, x->subject);
        json_buf_raw(b, ","); json_buf_key(b, "completion"); json_buf_printf(b, "%d", x->taken);
        witness_over_json(b, x->over);
        break;
    case WIT_PRICED:
        json_buf_key(b, "kind"); json_buf_str(b, x->value);
        json_buf_raw(b, ","); json_buf_key(b, "name"); json_buf_str(b, x->subject);
        break;
    }
    json_buf_raw(b, "}");
}

/* A set's number, or null for the empty set. */
static void set_ref_json(JsonBuf *b, int set) {
    if (set) json_buf_printf(b, "%d", set);
    else     json_buf_raw(b, "null");
}

/* Stated set `n` of the assumption log. */
static void set_json(JsonBuf *b, int n) {
    const AssumptionSet s = assumption_log_stated_set(n);

    json_buf_raw(b, "{"); json_buf_key(b, "set"); json_buf_printf(b, "%d,", n);
    json_buf_key(b, "from"); set_ref_json(b, s.from);
    json_buf_raw(b, ","); json_buf_key(b, "fact"); json_buf_printf(b, "%d}", s.fact);
}

/* An asked witness's members, without the braces. */
static void witness_members_json(JsonBuf *b, const Witness *w) {
    DCHECK(w->acts != NULL, "an asked witness carries no act list — witness_now writes one");
    CHECK(w->verify >= WIT_VERIFY_NO_CANDIDATE && w->verify <= WIT_VERIFY_VERIFIED,
          "endpoint: a sighting witness states a verification outside its three states");
    DCHECK(w->world != NULL && w->work >= 0, "an asked witness names no world or coordinate — witness_now "
                                             "writes both from the flow it asked");
    json_buf_key(b, "verification"); json_buf_str(b, wit_verify_token[w->verify]);
    json_buf_raw(b, ","); json_buf_key(b, "world"); json_buf_str(b, w->world);
    json_buf_raw(b, ","); json_buf_key(b, "work"); json_buf_printf(b, "%lld", (long long)w->work);
    json_buf_raw(b, ","); json_buf_key(b, "acts"); json_buf_raw(b, w->acts);
    json_buf_raw(b, ","); json_buf_key(b, "set"); set_ref_json(b, w->stated);
    if (w->verify == WIT_VERIFY_VERIFIED) witness_proof_json(b, w);
}

/* One record's `witness` value in the surface document (endpoint.h): an array with one element per sighting it keeps,
   `null` for one no flow stood at. */
static void witness_json(JsonBuf *b, const Endpoint *e) {
    DCHECK(e->nwit >= 1, "an @H record carries no sighting witness — every mint and merge files one");
    json_buf_raw(b, "[");
    for (int i = 0, first = 1; i < e->nwit; i++) {
        const Witness *w = &e->wit[i];
        if (w->gone) continue;
        if (!first) json_buf_raw(b, ",");
        first = 0;
        if (!w->asked) {
            DCHECK(!w->set && !w->acts && !w->world, "a witness no flow stood at carries entries, acts or a world");
            json_buf_raw(b, "null");
            continue;
        }
        json_buf_raw(b, "{");
        witness_members_json(b, w);
        json_buf_raw(b, "}");
    }
    json_buf_raw(b, "]");
}

/* Witness `i` of `e` as a line of a take page. */
static void witness_row_json(JsonBuf *b, const Endpoint *e, int i) {
    const Witness *w = &e->wit[i];
    char id[NOVELTY_ID_TEXT];

    novelty_id_spell(id, sizeof id, NOVELTY_ENDPOINT, e->id);
    json_buf_raw(b, "{"); json_buf_key(b, "witness"); json_buf_printf(b, "%d,", i);
    json_buf_key(b, "of"); json_buf_str(b, id);
    json_buf_raw(b, ",");
    if (w->gone) { json_buf_key(b, "superseded"); json_buf_raw(b, "true"); }
    else if (w->asked) witness_members_json(b, w);
    else { json_buf_key(b, "asked"); json_buf_raw(b, "false"); }
    json_buf_raw(b, "}");
}

/* A pin witness's key as text: each entry's fields composed, then the entries and the acts, with
   concolic_ident_compose's length-prefixed encoding. */
static char *witness_canon(const Witness *w) {
    int n;
    const WitEntry **e = wit_set_sorted(w->set, &n);
    const char **ents = reclaim_malloc((size_t)(n + 1) * sizeof *ents);
    char *out;

    CHECK((e || !n) && ents, "endpoint: OOM spelling a witness");
    for (int i = 0; i < n; i++) {
        static const char *const tag[] = { "p", "b", "o" };
        char taken[16], over[16];
        const char *f[5];
        snprintf(taken, sizeof taken, "%d", e[i]->taken);
        f[0] = tag[e[i]->what]; f[1] = e[i]->subject; f[2] = e[i]->value ? e[i]->value : "";
        snprintf(over, sizeof over, "%u", e[i]->over);
        f[3] = e[i]->what == WIT_PIN ? concolic_lit_report_name(e[i]->kind) : over; f[4] = taken;
        ents[i] = concolic_ident_compose("e", f, 5);
        CHECK(ents[i], "endpoint: OOM spelling a witness entry");
    }
    DCHECK(w->acts != NULL, "a witness was keyed before its acts were spelled");
    ents[n] = reclaim_strdup(w->acts);
    CHECK(ents[n], "endpoint: OOM spelling a witness's acts");
    out = concolic_ident_compose("w", ents, n + 1);
    CHECK(out, "endpoint: OOM spelling a witness");
    for (int i = 0; i <= n; i++) free((char *)ents[i]);
    free(ents);
    free(e);
    return out;
}

/* WHETHER FIRING CAN CHECK THIS WITNESS, and with which value: every entry a String pin on one source, all to
   one value, the source a declared root delivered through the victim's own address, and the value one the
   address can carry (it begins with the component's prefix and holds something after it). The payload is the
   value past the prefix, which concolic_deliver puts back with the component's encoding.
   Named residual. Not covered (beyond a marked sighting's, which witness_queue delivers at its root): a
   witness holding a decision, a pin on a derived value (the beta row's
   `{location.hash}.slice(1)`), a non-String pin, more than one source, a source delivered by plant, referring
   address, user file or message, and a root no attacker delivers (a server reply field). Next diff: the @S
   solver composing a root value from the entries, and the delivery mechanisms beyond the address. How its
   absence shows: rows whose every witness reads `no-candidate` on a page whose gates test transformed or
   reply-borne values. */
static char *witness_payload(const Witness *w, const char **src) {
    const char *kind;
    char prefix = 0, *out = NULL;
    int n;
    const WitEntry **e;

    /* A pin is one element per source, so one source's pins to one value are one element. */
    if (!w->asked || wit_set_count(w->set) != 1) return NULL;
    e = wit_set_sorted(w->set, &n);
    CHECK(e, "endpoint: OOM listing a witness's payload pin");
    if (e[0]->what == WIT_PIN && e[0]->kind == CONCOLIC_LIT_STRING &&
        concolic_source_delivery(e[0]->subject, &kind, &prefix) && !strcmp(kind, "address") && prefix &&
        e[0]->value[0] == prefix && e[0]->value[1]) {
        *src = e[0]->subject;
        out = reclaim_strdup(e[0]->value + 1);
        CHECK(out, "endpoint: OOM copying a witness's payload");
    }
    free(e);
    return out;
}

/* A marked sighting's verification delivers at its attacker root WITNESS_VERIFY_MARKER behind the URL head the
   queuing flow's facets compose (concolic_compose_head, an @S candidate's head), so it is a member of the root's
   domain as far as its facets state it; where a program facet is filed on the root's read, it delivers instead
   the whole value the string domain proposes (concolic_compose_value), since a program may fix the value's end.
   Both are captured here and composed by the verification flow as its own work (witness_verify.h).
   Named residual. Not covered: an equality, a length bound or an exclusion over the root, which no head states
   (concolic_compose_head's own residual covers a facet on a derivation of the base). Next diff builds: those facets
   composed into the delivery beside the substring ones. Absence shows as: a marked record whose witness stays
   `candidate` on a page whose gate over the root is not a substring test. */

/* What a marking sighting hands its witness's verification, all borrowed for the call: the marked piece the run
   observes (`vpiece`, `vheader` naming a header) through `vroot`, its root, and the roots of every piece that
   marks the sighting (`roots`, `nroots` of them), whose declared sources are its `attackerNeeds` delivery.
   `vroot` is NULL for a sighting no attacker source marked. */
#define SIGHT_MESSAGE "cross-document-message"   /* concolic_source_delivery's word for a message */
static int sight_posted(const Flow *f, int k);   /* with the sighting's needs, below */
static int request_opened(const Endpoint *e, int *unacted);

/* `triggered` is a sighting whose path an attacker reaches and that needs something of one (sight_needs). */
typedef struct { const char *vroot; WitPiece vpiece; const char *vheader; const char *const *roots; int nroots;
                 int triggered; } WitMarked;

/* A marked sighting's delivery as one verification sets it: `own`, the declared member of the observed piece's
   root the value is substituted at, and `g`, the delivery's every other source as a gate beside it, each value
   owned (its head is composed by the verification). `ok` falls to 0 at a source firing cannot set beside the
   others. `apart` holds the delimiters of the address components it leaves as the visit has them (witness_marked_delivery). */
typedef struct { char *own; WitnessVerifyGate *g; int n; int ok; const char *apart; } MarkedDelivery;

static void marked_delivery_visit(void *ud, const char *p, size_t n) {
    MarkedDelivery *d = ud;
    const char *kind;
    char prefix = 0, *m = malloc(n + 1), *val;

    CHECK(m, "endpoint: OOM reading a verification's source");
    memcpy(m, p, n); m[n] = 0;
    /* A precondition or principal member is no source the delivery sets (sight_source_visit's rule). */
    if (!d->ok || !concolic_source_delivery(m, &kind, &prefix) || (prefix && strchr(d->apart, prefix))) { free(m); return; }
    if (d->own && concolic_same_gate(d->own, m)) { free(m); return; }
    for (int i = 0; i < d->n; i++)
        if (concolic_same_gate(d->g[i].src, m)) { free(m); return; }
    if (strcmp(kind, "address")) { d->ok = 0; free(m); return; }
    if (!d->own) { d->own = m; return; }
    if (!(val = concolic_gate_beside(d->own, m, WITNESS_VERIFY_MARKER))) { d->ok = 0; free(m); return; }
    d->g = realloc(d->g, (size_t)(d->n + 1) * sizeof *d->g);
    CHECK(d->g, "endpoint: OOM collecting a verification's sources");
    d->g[d->n].src = m;
    d->g[d->n].val = val;
    d->g[d->n].head = NULL;
    d->n++;
}

static void marked_delivery_free(MarkedDelivery *d) {
    for (int i = 0; i < d->n; i++) { free((char *)d->g[i].src); free((char *)d->g[i].val); }
    free(d->g);
    free(d->own);
}

/* Can firing check a marked sighting's witness, and with which delivery: every declared source of the
   sighting's marking roots delivered through the victim's own address, the observed piece's own member first,
   each other composable beside it as a gate (concolic_gate_beside). Other mechanisms are witness_payload's
   residual. Fills `d` either way; the caller frees it.
   Named residual. Not covered: a delivery holding a whole address component and a tuple of it, which no gate
   composes beside the other. Next diff builds: the tuple composed into the whole component's delivered value.
   Absence shows as: a record whose attackerNeeds delivery lists a component and a tuple of it and whose
   witnesses stay `candidate`. */
static int witness_marked_delivery(const Endpoint *e, const WitMarked *m, MarkedDelivery *d) {
    /* The components set last, and only where the sighting is rooted in nothing else of the address: the path, since at
       another one the server answers another page, whose code no run here tells; and the fragment of an address navigated to,
       which no request carries.
       Named residual. Not covered: a navigation whose path a test of the fragment decides as well. Next diff builds: the
       fragment as a gate where the path constrained it. Absence shows as: such a record whose witnesses stay `candidate`. */
    static const char *const APART[] = { "/#", "/", "" };

    for (int k = e->door == EPD_NAVIGATION ? 0 : 1; k < 3; k++) {
        memset(d, 0, sizeof *d);
        d->ok = 1;
        d->apart = APART[k];
        concolic_root_declared_each(m->vroot, marked_delivery_visit, d);
        for (int r = 0; d->ok && r < m->nroots; r++) concolic_root_declared_each(m->roots[r], marked_delivery_visit, d);
        if (d->own || !d->ok) break;
    }
    return d->ok && d->own != NULL;
}

/* A triggered sighting's delivery: the address sources its path needs (concolic_needs_each), each at the value the path
   pinned it to, else a marker behind its facets' head; `d->own` is one no pin decides where there is one, since the
   head is composed at the substitution's own source. `pin` is `own`'s value where the path pinned it. */
typedef struct { MarkedDelivery d; char *pin; } TriggerDelivery;
typedef struct { const char *src; int tuple; } TriggerTuple;
static void trigger_tuple_visit(void *ud, const char *src) {
    TriggerTuple *t = ud;

    t->tuple |= concolic_source_delivery_key(src) && !strcmp(concolic_delivery_base(src), concolic_delivery_base(t->src));
}
static void trigger_source_visit(void *ud, const char *src) {
    TriggerDelivery *t = ud;
    TriggerTuple of = { src, 0 };
    const char *kind;
    char prefix = 0;

    if (concolic_source_delivery(src, &kind, &prefix) && !strcmp(kind, SIGHT_MESSAGE)) return;   /* its message act's */
    /* A component is asked for its tuples before a tuple's value is: the tuple delivered answers both. */
    if (!concolic_source_delivery_key(src)) concolic_needs_each(trigger_tuple_visit, &of);
    if (of.tuple) return;
    marked_delivery_visit(&t->d, src, strlen(src));
}
static void trigger_own_visit(void *ud, const char *src, const char *equals, int composable) {
    TriggerDelivery *t = ud;
    const char *kind;
    char prefix = 0;

    (void)composable;   /* of a gate beside another source; this is the substitution's own */
    if (!t->d.own || t->pin || !concolic_same_gate(t->d.own, src)) return;
    concolic_source_delivery(src, &kind, &prefix);
    t->pin = reclaim_strdup(prefix && equals[0] == prefix ? equals + 1 : equals);
    CHECK(t->pin, "endpoint: OOM reading a verification's pinned source");
}
static void trigger_gate_visit(void *ud, const char *src, const char *equals, int composable) {
    TriggerDelivery *t = ud;

    for (int i = 0; i < t->d.n; i++) {
        if (!concolic_same_gate(t->d.g[i].src, src)) continue;
        t->d.ok &= composable;
        free((char *)t->d.g[i].src);
        free((char *)t->d.g[i].val);
        t->d.g[i].src = reclaim_strdup(src);   /* the read the value is one of, a getter's holding its delimiter */
        t->d.g[i].val = reclaim_strdup(equals);
        CHECK(t->d.g[i].src && t->d.g[i].val, "endpoint: OOM reading a verification's pinned source");
    }
}

/* Queue the verification of `w`, a triggered sighting's witness: a run handed only what the attacker does, the values of the
   address sources the path needs and the messages it took, each composed from its domain, with the person's acts of
   its chain. That run reaching the request is the proof that an attacker brings it about; that none does without them
   is the record's own `opened`, which every sighting of the request raises.
   Named residual. Not covered: a needed window name or referrer, and an address source beside one the path pinned whose
   own facets state no value. Next diff builds: those sources as gates of the run (concolic_gate_beside) with their
   values composed as the substitution's is. Absence shows as: a `triggered` record whose trigger names a window name
   and whose witnesses stay `no-candidate`. */
static void trigger_queue(const Endpoint *e, Witness *w) {
    const Flow *f = flow_running();
    TriggerDelivery t = { .d = { .ok = 1, .apart = "" } };
    int no_act, unsolved, n = flow_drives_called(f);
    char *refused, *dl, *acts = act_list_json(f, &no_act, &unsolved, &refused, &dl);
    JsonBuf id = { 0 };
    char first[96], origin[96], *key;

    concolic_needs_each(trigger_source_visit, &t);
    concolic_path_gates(NULL, trigger_own_visit, &t);
    if (t.d.own) concolic_path_gates(t.d.own, trigger_gate_visit, &t);
    first[0] = 0;
    for (int k = 0; !first[0] && k < n; k++)
        if (sight_posted(f, k)) engine_orphan_message_sources(f, k, first, origin, sizeof first);
    if (!no_act && !refused && t.d.ok && (t.d.own || first[0])) {
        const char *own = t.d.own ? t.d.own : first;
        ConcolicCompose *head = t.d.own && !t.pin ? concolic_compose_head(own, NULL) : NULL;
        ConcolicCompose *whole = t.d.own && !t.pin ? concolic_compose_value(own) : NULL;
        char *hid = concolic_compose_ident(head), *wid = concolic_compose_ident(whole);
        const char *part[3];

        CHECK(hid && wid, "endpoint: OOM spelling a verification's key");
        json_buf_raw(&id, "[");
        json_buf_str(&id, own); json_buf_raw(&id, ","); json_buf_str(&id, t.pin ? t.pin : "");
        for (int i = 0; i < t.d.n; i++) {
            json_buf_raw(&id, ","); json_buf_str(&id, t.d.g[i].src); json_buf_raw(&id, ","); json_buf_str(&id, t.d.g[i].val);
        }
        for (int k = 0; k < n; k++) json_buf_printf(&id, ",\"%016llx\"", (unsigned long long)f->orphan_chain[k]);
        json_buf_raw(&id, ","); json_buf_str(&id, dl ? dl : ""); json_buf_raw(&id, "]");
        part[0] = json_buf_take(&id); part[1] = hid; part[2] = wid;
        CHECK(part[0], "endpoint: OOM spelling a verification's key");
        w->vpiece = WIT_VPIECE_PATH;
        w->vcanon = concolic_ident_compose("trigger", part, 3);
        CHECK(w->vcanon, "endpoint: OOM spelling a verification's key");
        key = witness_verify_key(e->method, e->path, w->vcanon);
        if (head || whole) {
            ConcolicCompose **none = reclaim_calloc((size_t)(t.d.n ? t.d.n : 1), sizeof *none);

            CHECK(none, "endpoint: OOM queueing a verification");
            witness_verify_queue_composed(key, "path", own, whole, head, t.d.g, none, t.d.n);
            free(none);
        } else witness_verify_queue(key, own, t.pin && *t.pin ? t.pin : WITNESS_VERIFY_MARKER, NULL, t.d.g, t.d.n);
        witness_verify_perform(key, &(WitnessVerifyActs){ dl, f->orphan_chain, f->orphan_chain_doc, f->orphan_again, n });
        witness_verify_filed(w, key);
        free(key); free((char *)part[0]); free(hid); free(wid);
    }
    free(acts); free(refused); free(dl); free(t.pin);
    marked_delivery_free(&t.d);
}

/* Queue `w`'s verification, a pin witness's (witness_payload) or else, where `m` names the piece an attacker
   source marked on this sighting, a delivery at every source the sighting's delivery sets, each value composed
   from this flow's facets for its base by the verification flow (witness_verify_queue_composed); leaves `w`
   unqueued when firing can check neither. Runs in the sighting's flow, whose facets the compositions capture. The
   key names what each composition was captured with, which decides what it composes. */
static void witness_queue(const Endpoint *e, Witness *w, const WitMarked *m) {
    static const char *const piece_tag[] = { "path", "address", "header", "body" };
    const char *src = NULL;
    char *payload = witness_payload(w, &src), *key;
    MarkedDelivery d = { 0 };

    DCHECK(w->asked && w->vcanon == NULL, "a witness no flow stood at was queued for verification, or one twice");
    if (payload) {
        w->vcanon = witness_canon(w);
        key = witness_verify_key(e->method, e->path, w->vcanon);
        witness_verify_queue(key, src, payload, NULL, NULL, 0);
        witness_verify_filed(w, key);
        free(key);
        free(payload);
    } else if (m->vroot && witness_marked_delivery(e, m, &d)) {
        const char **f = reclaim_calloc((size_t)(5 + 3 * d.n), sizeof *f);
        ConcolicCompose *whole = concolic_compose_value(d.own), *head = concolic_compose_head(d.own, NULL);
        ConcolicCompose **gc = reclaim_calloc((size_t)(d.n ? d.n : 1), sizeof *gc);
        char *wid = concolic_compose_ident(whole), *hid = concolic_compose_ident(head);
        char **gid = reclaim_calloc((size_t)(d.n ? d.n : 1), sizeof *gid);

        CHECK(f && gc && gid && wid && hid, "endpoint: OOM spelling a verification's key");
        DCHECK(m->vpiece != WIT_VPIECE_PATH && (m->vpiece == WIT_VPIECE_HEADER) == (m->vheader != NULL),
               "a marked piece was queued without saying which piece the run must observe rooted");
        w->vpiece = m->vpiece;
        w->vheader = m->vheader ? reclaim_strdup(m->vheader) : NULL;
        w->vroot = reclaim_strdup(d.own);
        CHECK((!m->vheader || w->vheader) && w->vroot, "endpoint: OOM naming a verification's piece");
        f[0] = piece_tag[m->vpiece]; f[1] = m->vheader ? m->vheader : ""; f[2] = d.own; f[3] = wid; f[4] = hid;
        for (int i = 0; i < d.n; i++) {
            gc[i] = concolic_compose_head(d.g[i].src, NULL);
            gid[i] = concolic_compose_ident(gc[i]);
            CHECK(gid[i], "endpoint: OOM spelling a verification's key");
            f[5 + 3 * i] = d.g[i].src; f[6 + 3 * i] = d.g[i].val; f[7 + 3 * i] = gid[i];
        }
        w->vcanon = concolic_ident_compose("marked", f, 5 + 3 * d.n);
        CHECK(w->vcanon, "endpoint: OOM spelling a verification's key");
        key = witness_verify_key(e->method, e->path, w->vcanon);
        {
            char *observe = concolic_ident_compose("observe", f, 2);

            CHECK(observe, "endpoint: OOM spelling a verification's piece");
            witness_verify_queue_composed(key, observe, d.own, whole, head, d.g, gc, d.n);
            free(observe);
        }
        witness_verify_filed(w, key);
        free(key);
        for (int i = 0; i < d.n; i++) free(gid[i]);
        free(gid); free(gc); free(wid); free(hid); free(f);
    }
    marked_delivery_free(&d);
}

static Endpoint *endpoint_at(int i);                   /* defined with the queue, below */
static void endpoint_witness_touch(int ep, int wit);

/* `a` relies on no more of either count than `b`, as a finding's PoCs are compared (docs/spec/tool-output.md). */
static int witness_within(const Witness *a, const Witness *b) { return a->nacts <= b->nacts && a->nset <= b->nset; }

/* Whether `h` stands beside a sighting `w` that relies on no more: firing it checks what firing `w` does not, or it
   shows something of the record that `w` does not. */
static int witness_stands_beside(const Witness *h, const Witness *w) {
    return (h->vcanon && (!w->vcanon || strcmp(h->vcanon, w->vcanon))) || (h->shows && h->example != w->example);
}

/* Whether a sighting of `e` relied on no more than `nacts` and `nset`; where none did, they join the least. */
static int endpoint_least(Endpoint *e, int nacts, int nset) {
    int at = 0, end;

    while (at < e->nleast && e->least[at].acts <= nacts) at++;
    if (at && e->least[at - 1].set <= nset) return 1;
    for (end = at; end < e->nleast && e->least[end].set >= nset; end++) {}
    if (at && e->least[at - 1].acts == nacts) at--;
    if (at == end) {
        e->least = realloc(e->least, (size_t)(e->nleast + 1) * sizeof *e->least);
        CHECK(e->least, "endpoint: OOM recording what a record's sightings relied on");
        end = at + 1;
        memmove(e->least + end, e->least + at, (size_t)(e->nleast - at) * sizeof *e->least);
        e->nleast++;
    }
    memmove(e->least + at + 1, e->least + end, (size_t)(e->nleast - end) * sizeof *e->least);
    e->nleast -= end - at - 1;
    e->least[at].acts = nacts;
    e->least[at].set = nset;
    return 0;
}

/* The sightings that show something, by record and request. */
typedef struct { int ep, wit; } Shown;
PAGED_DEFINE(ShownRows, Shown)
static ShownRows g_shown = { PAGED_INIT(Shown, reclaim_calloc) };
static HashIndex g_shown_index = HASH_INDEX_INIT;

/* The sighting of record `ep` that shows request `example`, or NULL. */
static const Witness *endpoint_shown(int ep, uint64_t example) {
    const Endpoint *e = endpoint_at(ep);

    for (int i = hash_index_first(&g_shown_index, hash_mix(example, &ep, sizeof ep)); i;
         i = hash_index_next(&g_shown_index, i)) {
        const Shown *x = ShownRows_at(&g_shown, (size_t)i - 1);

        if (x->ep == ep && !e->wit[x->wit].gone && e->wit[x->wit].example == example) return &e->wit[x->wit];
    }
    return NULL;
}

/* Whether `e` keeps the same path's sighting, spelled as `w` is, with its verification. */
static int witness_checked(const Endpoint *e, const Witness *w) {
    for (int i = 0; i < e->nwit; i++)
        if (e->wit[i].vcanon && wit_set_equal(e->wit[i].set, w->set) && !strcmp(e->wit[i].acts, w->acts)) return 1;
    return 0;
}


/* Gives witness `i` of record `ep`'s place to `w`, with what it shows, where `w` relies on no more and nothing keeps it
   standing beside. */
static void endpoint_witness_yield(int ep, int i, Witness *w) {
    Witness *h = &endpoint_at(ep)->wit[i];
    const int told = h->told, queued = h->queued;

    if (h->gone || !h->asked || !witness_within(w, h) || witness_stands_beside(h, w)) return;
    w->shows |= h->shows;
    witness_free(h);
    h->gone = 1; h->told = told; h->queued = queued;
    if (told) endpoint_witness_touch(ep, i);
}

/* Files a sighting's witness on record `ep`, taking ownership; `*w` is empty afterwards. The record keeps the sightings
   that rely on the fewest things, counted as a finding's PoC is chosen (docs/spec/tool-output.md): one stays while no
   other needs as few acts and as few assumptions, the first told among equals. One that shows something of the record,
   and one that firing can check (witness_queue), stays beside the ones that rely on less, until one of the same request
   or the same verification does. */
static void endpoint_witness_file(int ep, Witness *w, const WitMarked *m) {
    Endpoint *e = endpoint_at(ep);
    const Witness *shown = w->shows ? NULL : endpoint_shown(ep, w->example);
    const char *src;
    char *pinned;

    DCHECK(w->vcanon == NULL && w->verify == WIT_VERIFY_NO_CANDIDATE,
           "a sighting witness reached its record already keyed or verified — both are written here");
    if (!w->asked) {   /* no flow stood, so nothing is counted: one says it of all */
        for (int i = 0; i < e->nwit; i++) if (!e->wit[i].asked && !e->wit[i].gone) return;
    } else {
        const int least = !endpoint_least(e, w->nacts, w->nset);
        int stands = 0;

        w->shows |= shown && shown->asked && witness_within(w, shown) && !witness_within(shown, w);
        pinned = witness_payload(w, &src);
        if (pinned || m->vroot || (m->triggered && least && !request_opened(e, NULL))) {
            witness_spell(w);
            if (!witness_checked(e, w)) {
                witness_queue(e, w, m);
                if (!w->vcanon && !m->vroot) trigger_queue(e, w);
            }
        }
        free(pinned);
        if (!least && !w->shows && !w->vcanon) { witness_free(w); return; }
        for (int i = 0; !stands && !w->shows && w->vcanon && i < e->nwit; i++)
            stands = e->wit[i].vcanon && !strcmp(e->wit[i].vcanon, w->vcanon) && witness_within(&e->wit[i], w);
        if (stands) { witness_free(w); return; }
        /* Where another relies on less than `w`, that one has the place of all but the sighting of `w`'s request. */
        if (least || w->vcanon) for (int i = 0; i < e->nwit; i++) endpoint_witness_yield(ep, i, w);
        else if (shown) endpoint_witness_yield(ep, (int)(shown - e->wit), w);
    }
    if (w->asked && !w->acts) witness_spell(w);
    w->stated = assumption_log_state(wit_set_log(w->set));
    if (e->nwit >= e->witcap) {
        int nc = e->witcap ? e->witcap * 2 : 2;
        Witness *nw = realloc(e->wit, (size_t)nc * sizeof *nw);
        CHECK(nw, "endpoint: OOM filing a sighting's witness");
        e->wit = nw; e->witcap = nc;
    }
    if (w->shows) {
        const int n = hash_index_add(&g_shown_index, hash_mix(w->example, &ep, sizeof ep));

        CHECK(ShownRows_grow(&g_shown, (size_t)n), "endpoint: OOM indexing what a sighting shows");
        *ShownRows_at(&g_shown, (size_t)n - 1) = (Shown){ ep, e->nwit };
    }
    e->wit[e->nwit++] = *w;
    *w = (Witness){ 0 };
    endpoint_witness_touch(ep, e->nwit - 1);
}

/* A value carrying a `{hole}` is a shape, an unknown the code did not compute, and a hole-free one is the real
   thing; a concrete value supersedes a shape for the same header, as a param's example values do. */
static int header_is_shape(const char *v) { return strchr(v, '{') != NULL; }

/* Returns how many header names this endpoint did not have before; the caller credits the WFQ with it (see the
   merge site). `*refined` is raised where a concrete value superseded a shape. */
static int endpoint_merge_headers(Endpoint *e, const EndpointHeader *hdrs, int nhdrs, int *refined) {
    int gained = 0;
    for (int i = 0; i < nhdrs; i++) {
        const char *n = hdrs[i].name, *v = hdrs[i].value ? hdrs[i].value : "";
        int j, found = 0;
        if (!n || !n[0]) continue;
        for (j = 0; j < e->nh; j++) {
            if (!header_name_match(e->hdrs[j].name, n)) continue;
            found = 1;
            if (header_is_shape(e->hdrs[j].value) && !header_is_shape(v)) {
                free(e->hdrs[j].value);
                e->hdrs[j].value = reclaim_strdup(v);
                CHECK(e->hdrs[j].value, "endpoint: OOM refining a header value");
                *refined = 1;
            }
            break;
        }
        if (found) continue;
        if (e->nh >= e->hcap) {
            e->hcap = e->hcap ? e->hcap * 2 : 4;
            e->hdrs = realloc(e->hdrs, (size_t)e->hcap * sizeof(EpHeader));
            CHECK(e->hdrs, "endpoint: OOM growing an endpoint's headers");
        }
        e->hdrs[e->nh].name = reclaim_strdup(n);
        e->hdrs[e->nh].value = reclaim_strdup(v);
        CHECK(e->hdrs[e->nh].name && e->hdrs[e->nh].value, "endpoint: OOM copying a header");
        e->nh++;
        gained++;
    }
    return gained;
}

static Endpoint *g_eps = NULL;
static int g_eps_n = 0, g_eps_cap = 0;
/* The records by identity (`id`) and by method and path; and the spellings of their addresses, by method and text. */
static HashIndex g_eps_by_id = HASH_INDEX_INIT, g_eps_by_path = HASH_INDEX_INIT, g_spelt_index = HASH_INDEX_INIT;
static int g_suppress = 0;   /* a candidate/verify re-run's requests are @S artifacts, not real @H */

static Endpoint *endpoint_at(int i) {
    DCHECK(i >= 0 && i < g_eps_n, "a record outside the surface was read");
    return &g_eps[i];
}

static uint64_t two_text_hash(const char *a, const char *b) { return hash_mix_text(hash_mix_text(HASH_SEED, a), b); }

/* The next record of (`method`, `path`) after record `after`, or with -1 the first, in no order; -1 for no more. */
static int endpoint_of_path(const char *method, const char *path, int after) {
    int i = after < 0 ? hash_index_first(&g_eps_by_path, two_text_hash(method, path))
                      : hash_index_next(&g_eps_by_path, after + 1);

    while (i && (strcmp(g_eps[i - 1].method, method) || strcmp(g_eps[i - 1].path, path)))
        i = hash_index_next(&g_eps_by_path, i);
    return i - 1;
}

/* What changed since the zone's take last reached the end (endpoint_take), each once: a record's row (`wit` -1) or
   one of its witnesses. An index names each for the surface's life: a witness another took the place of keeps its own. */
typedef struct { int ep, wit; } EndpointChange;
PAGED_DEFINE(EndpointQueue, EndpointChange)
static EndpointQueue g_queue = { PAGED_INIT(EndpointChange, reclaim_calloc) };
static size_t g_queue_n, g_queue_taken;
static int g_facts_stated, g_sets_stated;   /* how much of the assumption log the zone has taken */
static char *g_take_page;   /* the take's last page, owned until the next take */

static void endpoint_queue(int ep, int wit) {
    CHECK(EndpointQueue_grow(&g_queue, g_queue_n + 1), "endpoint: OOM queueing a changed record for the zone's take");
    *EndpointQueue_at(&g_queue, g_queue_n++) = (EndpointChange){ ep, wit };
}

/* Record `i`'s row changed, its witnesses aside: queued for the zone's next take unless it already stands there. */
static void endpoint_touch(int i) {
    Endpoint *e = endpoint_at(i);

    if (e->queued) return;
    e->queued = 1;
    endpoint_queue(i, -1);
}

static void endpoint_witness_touch(int ep, int wit) {
    Endpoint *e = endpoint_at(ep);

    DCHECK(wit >= 0 && wit < e->nwit, "a witness its record does not hold was marked changed");
    if (e->wit[wit].queued) return;
    e->wit[wit].queued = 1;
    endpoint_queue(ep, wit);
}

/* The ask, which the outcome figures cannot carry: endpoint_surface_census walks the record array, so it counts
 * outcomes and cannot tell a component that never asked from one whose ask a gate refused. endpoint_record is the
 * one door every HTTP-shaped edge passes (endpoint.h's funnel note), so a count at its entry is how often this
 * engine offered an address to the surface; five Fetch §5.4 stages stand in front of it (endpoint.h's residual).
 * `emitted - preProgram` is a ceiling on what forced execution contributed, and its zero reads either "no arm
 * composed a request" or "arms composed requests already on the surface" (a repeat merges and moves nothing, since
 * `pre_program` is decided at the mint). `asks - preProgram` is nonzero only in the second, a ceiling on it;
 * `merged_pre_program` states it exactly.
 * Six rows over one event. By outcome `suppressed + merged + minted == asks`, asserted where all four are in hand;
 * by program state `preProgram <= asks`, a containment (a stored complement would be a second raise); the sixth is
 * a cut inside the merged arm, its containments asserted at the accessor. Lifetime counts that never decrease, so
 * a sample below its predecessor is this file and not the run. Scoped to the surface: reset in endpoint_init and
 * endpoint_free beside `g_eps_n`, since one process runs many sessions. A report; nothing branches on one. */
static long g_asks;             /* every call that reached the door, counted before the gate */
static long g_asks_pre_program; /* …of those, the ones asked before this instance had started any program */
static long g_ask_suppressed;   /* declined AT the gate: a candidate/verify re-fire is an @S artifact */
/* Asks whose scheme and host an attacker source decides, which name no endpoint of the app: handed to the
   request class, or dropped because a drive with no victim act stands on the path. */
static long g_ask_origin_finding, g_ask_origin_driven;
static long g_ask_merged;       /* reached a record this surface already held — the invisible arm */
static long g_ask_minted;       /* created a record — the arm, and the only one, that moves `epEmitted` */
/* The cut of the merged arm that `asks - preProgram` bounds from above and never states: the ask was made with a
 * program running and the record it reached was minted before any program
 * had run, running code composing an address the markup had already named. Nothing else in either census can be
 * that, since a merge moves no surface figure. A cut, not a fourth arm: it selects inside `merged` on a fact
 * about the record, so it is contained in `merged` and in `asks - preProgram`, both asserted in
 * endpoint_ask_census. Its zero is four states the other rows separate: no post-program ask (`asks ==
 * preProgram`); asks suppressed; asks minted (shown by `emitted - preProgram` unless the reply classified them as
 * files); or merges only into records post-program code minted. A nonzero is one statement. */
static long g_ask_merged_pre_program;
/* Whether the boundary the two program-state rows are graded against was already past when this surface's
 * counters were last reset: a latch, because the disagreement it catches is between two scopes, which neither
 * census can see from inside itself. `engine_any_program_started` reads `g_prog_starts`, which solver/engine.c's
 * session teardown keeps on its not-reset list (the instance's total, monotone for the process), while every
 * counter here is reset at endpoint_free. So a second session's @H counters restart at zero and the program bit
 * does not, and every ask of the second document, including every `<script src>` and `<link>` of a `<head>` that
 * had not run a line, grades post-program: `preProgram` reads 0 and `emitted - preProgram` the whole surface, the
 * markup door reported as forced execution's whole contribution, silently and with every census identity holding.
 * A latch rather than a census-time comparison, because `pre_program` is decided at each mint and the wrong
 * grading leaves internally consistent figures; the one instant the scopes are distinguishable is where this
 * file's restarts and the engine's has not. Compiled out of release with the assert that reads it. */
static int g_boundary_spent;

/* The host edges' own entries (endpoint.h states both contracts). They live here rather than in core/fetch/fetch.c
   and core/xhr/xml_http_request.c because their scope must be this file's: they are read against the ask rows
   above, and reset beside `g_asks` in endpoint_init and endpoint_free, the scope disagreement `g_boundary_spent`
   catches is unreachable. `offered <= asks`, which makes an edge's share of this surface's ask population
   readable, is checkable only with both terms in one hand. The labels are each machine's, handed over rather than
   copied: `steps` is core/fetch's `js_fetch_steps[]` or core/xhr's `SEND_STEPS`, static string-literal tables that
   outlive every document, and `stage_n` comes from the NULL terminator, so a stage added to either X-list adds a
   row here with no edit, where a second list spelled here would drift silently (a missing row reads as a stage
   nothing died at). */
/* One struct and two instances: the two host edges (core/fetch's request construction, core/xhr's `send()`) have
   identical arithmetic, a partition over one teardown and a containment against the preceding ask. The row names
   stay per edge, because `json_buf_key` takes a string literal (core/json_buf.h), which keeps every published
   field name readable off this source; so state and arithmetic are shared and keys are written out per edge.
   `reached` is what each edge names for itself: for core/fetch the offer (the construction reached §5.6 step 12 and
   handed this surface an address), for core/xhr the placement (§3.5.6 step 12/13 handed the request to the
   lifecycle machine, one machine away from the door). Both mean "the construction completed". Lifetime counts,
   never gauges; a report, never a bound. */
typedef struct {
    const char *const *steps;   /* the edge's own stage labels, borrowed from its X-list — never a copy */
    long *died;                 /* one per stage, sized at the declare from the table above */
    int   stage_n;              /* how many, from that table's NULL terminator */
    int   stage_first;          /* the stage number `steps[0]` is — the edge states it, this file never assumes */
    /* The free global identifier a program must spell to reach this edge (`fetch`, `XMLHttpRequest`), stated by
       the edge beside its stage table, for `stage_first`'s reason: which name a component installs itself under is
       its own fact, and a table here would drift silently (a name that stopped matching reads as a program that
       never spelled it). Borrowed: a literal with static storage at the declaring site. */
    const char *entry;
    /* The ask one frame further out, and the only pair here that is not a fact about a flow. Every other row is
     * raised from a live frame, about a site some flow reached, so the census could not say what a reader of a
     * zero most needs: an occurrence nobody reached has no frame, no operand and no moment, so no runtime edge can
     * report it and no assert stand on it (the only invariant, "this document asked for something", has an operand
     * derived from the page's own bytes, which may not be asserted on; a page need only ship no `fetch`). So the
     * artifact is a row with a denominator, and this is the denominator. It is raised where quickjs's
     * `resolve_scope_var` reports every free identifier it resolves against the global object, the last instant
     * this engine knows what a program names independently of what any flow ran: upstream of reach, compilation is
     * the only recording point.
     *
     * With `named` beside it, `called == 0` separates "the program names no such call" from "a flow never reached
     * one it makes" (`named > 0 && called == 0`: an address behind such a site is one this engine did not learn)
     * and "the hook is not wired". A floor over one spelling, with no containment against `called` in either
     * direction: `called >
     * named` is ordinary (`window.fetch(u)` is a property read, `(function (fetch) {…})(self.fetch)` a local
     * slot), and so is `named > called`, also because every flow that replays a program recompiles it, so this
     * counts compiler resolutions, never source sites: a bit, not a magnitude, named `Named` rather than `Sites`.
     *
     * `named_typeof` is named for the operator: the unary parser patches an ordinary read into the non-throwing
     * form only for `typeof` (ECMAScript §13.5.3 "The typeof Operator" step 2.a answers an unresolvable reference
     * without throwing), so a bundle that only probes for `fetch` raises this row and not the one above. It is not
     * every guard shape: `window.fetch` and `"fetch" in self` are property reads and reach neither row. */
    long  named;
    long  named_typeof;
    /* And the property spelling of the same entry, a second fact about one occurrence. `globalThis.fetch(u)`
       resolves no scope for `fetch`: the member is a field get and only the base is a free identifier, so the row
       above is blind to it. Its own row, never summed into `named`, because the `typeof` split cannot be
       reproduced for a property (ECMAScript §13.5.3 "The typeof Operator" step 2.a needs a non-throwing read only
       for an unresolvable reference, and an absent property is `undefined`), so `typeof globalThis.fetch` emits
       the same field get as a use. A thin population can be the only door an app's API goes through, as with
       connect-es's `await (e.fetch ?? globalThis.fetch)(r.url, …)`. */
    long  named_prop;
    /* `called` is raised at the hosting machine's stage 0, one frame before `began` (raised at the member's
       first stage, IDL_STEP_FIRST). Stages 0 and 1 are the argument-count check and the ES-to-IDL conversions,
       both rest points, so a call that threw or parked in a conversion raises `called` and never `began`;
       that separates "the conversion died" from "nothing was called" within one run's census.
       Stage 0 runs once per call (its exits are two throws, and a park leaves the stage at 1), so `called`
       needs no one-time flag. `called` counts calls and `began` counts worlds: a fork at stage 1 (fetch's
       §3.2.18 enum fork over a RequestInit member, its §3.2.17 presence fork over an unknown init, a branch in
       a page getter the conversion runs) leaves stage 0 behind and gives each sibling its own begin against
       one call. So `called >= began` holds only where conversions cannot fork, and the fetch edge asserts
       only that a begin implies some call. */
    long  called;               /* ask: calls that entered the hosting machine's prologue (stage 0) */
    long  began;                /* ask: constructions that began (the machine's one-time capture) */
    long  reached;              /* ask: …of those, the ones whose construction completed (see above) */
    long  freed;                /* outcome: states torn down after a construction began */
    long  freed_reached;        /* outcome: …of those, the ones that had completed */
} EndpointEdge;

static EndpointEdge g_fetch_edge;
static EndpointEdge g_xhr_edge;
/* And the one row that is not a fact about any send state: core/xhr records from its lifecycle machine, after which
   the send state may be gone, so the edge's offer to this surface cannot sit in the struct above beside a partition
   it does not belong to. It carries the `offered <= asks` containment for that edge; endpoint.h states why no
   relation between it and `reached` may be asserted. */
static long  g_xhr_offered;

/* The counters back to zero, the allocation left alone: endpoint_init asserts the array absent rather than zeroing
   it (see its comment), so this resets what a new session owns and nothing else. */
static void edge_reset(EndpointEdge *e) {
    e->named = e->named_typeof = e->named_prop = 0;
    e->called = e->began = e->reached = e->freed = e->freed_reached = 0;
}

/* And the array given back and the table let go, in that order and both, because the next session's edge declares
   itself again at its own init: keeping the array would let a session's allocation outlive the session, and keeping
   the pointer while freeing the array would leave the next declare taking its early return and every teardown
   indexing a freed block. */
static void edge_release(EndpointEdge *e) {
    edge_reset(e);
    free(e->died);
    e->died = NULL;
    e->steps = NULL;
    /* And the entry name with the table, which scopes the compile report to the session: nothing matches an edge
       that has not declared, so a program compiled before this session opened or after it closed raises no row
       into it. A compile is the one event this file receives that a host can perform outside a session, so this is
       `g_boundary_spent`'s scope question answered by construction. */
    e->entry = NULL;
    e->stage_n = 0;
    e->stage_first = 0;
}

void endpoint_init(void) {
    g_eps = NULL; g_eps_n = 0; g_eps_cap = 0; g_suppress = 0;
    g_asks = g_asks_pre_program = g_ask_suppressed = g_ask_merged = g_ask_minted = 0;
    g_ask_origin_finding = g_ask_origin_driven = 0;
    g_ask_merged_pre_program = 0;
    g_boundary_spent = 0;
    /* The edge's rows beside the ask rows they are read against. The partition array is asserted absent rather
       than zeroed: endpoint_free gives it back and lets the table go, so a session opening with one in hand has
       not had its predecessor torn down, and zeroing it would make that state produce a plausible census. */
    DCHECK(g_fetch_edge.died == NULL && g_fetch_edge.steps == NULL &&
           g_xhr_edge.died == NULL && g_xhr_edge.steps == NULL,
           "a session opened with the previous session's host edge table still in hand — endpoint_free is "
           "what gives the per-stage array back and lets the machine's label table go, so this is a host that "
           "opened a second session without tearing the first down, and every row this census is about to "
           "raise would be filed against an allocation the last session owned");
    edge_reset(&g_fetch_edge);
    edge_reset(&g_xhr_edge);
    g_xhr_offered = 0;
}
void endpoint_suppress(int on) { g_suppress = on ? 1 : 0; }

/* The address as the surface prints it, its hole mask into `*mask` (owned): a concolic's whole spelling, since
 * URL §4.4 reads every code point and the record lists every page query pair (concolic_shape_spell states its
 * cost), or a concrete URL's own bytes, all page. A missing spelling is asserted: a fallback `{}` would be the
 * unnameable hole path_scan mints nothing for, emitting a literal address with no param under it.
 *
 * This `if` decides whether any param on the record can carry a domain. A path param exists only where the
 * returned string holds a nameable brace, and a query param carries a hole only where its value does, so
 * `valueClass`, the four domain reads it gates and what the trusted zone builds on them are all downstream of it.
 * lib/learn.js's live-traffic path walk can mint a `{path_*}` where two observed addresses of one record differ
 * at one segment, but it needs a second sighting and writes no `_astInferred`, so its hole carries no domain; the
 * only hole a first sighting can have is decided here. Three kinds of address reach the concrete branch:
 *   - composed of literals: a bundler's chunk and module addresses, in which no engine change mints a hole;
 *   - composed of the document's own address: core/dom/document.c's DocAddress holds a plain string where a
 *     response was fetched from it and core/frame/location.c's loc_of_address returns early on a concrete one, so
 *     HTML §7.2.4 "The Location interface"'s `origin`, `protocol`, `host`, `pathname` and `href` are concrete for
 *     the document this engine loaded, and concolic only after a route the run computed out of an unknown;
 *   - pinned and re-read: concretize-on-pin re-mints a proved source as the real value (concolic_new's and
 *     concolic_exotic_get's pin arms return pin_of's result, and pin_mint answers a primitive), so the true arm of
 *     `if (s.tier === 'silver') fetch('/api/' + s.tier)` composes an ordinary string. That is correct: @H emits a
 *     value the run determined.
 * A pin erases a hole only on a re-read. concolic_example asks of a value already in hand and leaves the record
 * untouched, so `var role = q("role"); if (role === "admin") fetch("...?role=" + role)` still holds the concolic:
 * this returns the shape, the param is minted, and the pinned bytes arrive as its example (concolic.h's last
 * clause). testing/corpus/control/gated-hole.js puts its equality rung's fetch on the `else` for this reason.
 * Which of the two a bundle writes is the bundle's choice, not the gate's. */
static char *url_display(JSContext *ctx, JSValueConst url, unsigned char **mask) {
    if (concolic_is(url)) {
        char *s = concolic_shape_spell(url, mask);
        DCHECK(s != NULL && *mask != NULL,
               "a concolic URL reached the @H surface with no spelling — every concolic is minted with a shape, "
               "so this value lost its domain somewhere between its source and this record, and the endpoint "
               "would be emitted as a literal address with no hole in it and nothing to say a param went missing");
        return s;
    }
    const char *s = JS_ToCString(ctx, url);
    char *r = reclaim_strdup(s ? s : "?");
    if (s) JS_FreeCString(ctx, s);
    CHECK(r, "endpoint: OOM reading an address");
    *mask = reclaim_calloc(strlen(r) + 1, 1);
    CHECK(*mask, "endpoint: OOM marking an address's page bytes");
    return r;
}

/* An address's display spelling and where its holes stand in the value that owns them: `text` holds `ahead` bytes no
   value spells, then the spelling of `of` (borrowed from the address) past its first `skip` bytes. */
typedef struct { char *text; unsigned char *mask; JSValueConst of; size_t ahead, skip; } AddressSpelling;

/* url_display, with an address a URL parse computed read as the page's bytes decide it (url_address_spelling), so a
   link, a `location` and a frame name the endpoint a fetch of the same string names. */
static AddressSpelling address_spelling(JSContext *ctx, JSValueConst url) {
    AddressSpelling a = { NULL, NULL, url, 0, 0 };
    JSValueConst of = JS_UNDEFINED;
    char *ahead = concolic_is(url) ? url_address_spelling(ctx, url, document_base_url(ctx), &of, &a.skip) : NULL;
    unsigned char *mask;
    char *tail;
    size_t n;

    if (!ahead) {
        a.text = url_display(ctx, url, &a.mask);
        return a;
    }
    a.of = of;
    a.ahead = strlen(ahead);
    tail = url_display(ctx, of, &mask);
    n = strlen(tail);
    DCHECK(a.skip <= n, "an address's spelling passes more bytes of its input than the input spells");
    a.text = reclaim_malloc(a.ahead + (n - a.skip) + 1);
    a.mask = reclaim_calloc(a.ahead + (n - a.skip) + 1, 1);
    CHECK(a.text && a.mask, "endpoint: OOM spelling an address");
    memcpy(a.text, ahead, a.ahead);
    memcpy(a.text + a.ahead, tail + a.skip, n - a.skip + 1);
    memcpy(a.mask + a.ahead, mask + a.skip, n - a.skip);
    free(ahead); free(tail); free(mask);
    return a;
}

/* The root of the unknowns the bytes `[start, end)` of the spelling meet (concolic_shape_root). */
static char *address_spelling_root(const AddressSpelling *a, size_t start, size_t end) {
    if (end <= a->ahead) return NULL;
    return concolic_shape_root(a->of, start < a->ahead ? a->skip : start - a->ahead + a->skip,
                               end - a->ahead + a->skip);
}

/* The identity of the unknown whose hole is exactly those bytes (concolic_hole_ident). Borrowed. */
static const char *address_spelling_ident(const AddressSpelling *a, size_t start, size_t end) {
    if (start < a->ahead) return NULL;
    return concolic_hole_ident(a->of, start - a->ahead + a->skip, end - a->ahead + a->skip);
}

/* Whether the run had determined this address, read off the test `url_display` makes. A concolic `url` is an
 * address some segment of which entered the program at a source. Nothing about the address's text is consulted.
 * Both concolic members are url_display's concolic branch, so `cls != EPA_CONCRETE` is exactly `concolic_is(url)`
 * and exactly "this row printed a shape"; the refinement answers a different question (did this flow determine
 * the symbolic value it holds, and whose unknown does it rest on) and changes no branch of url_display.
 *
 * The pin is asked through `concolic_example_state`, concolic.h's single decision, which `concolic_example` also
 * reads to mint the pinned bytes, so the value and the fact come out of one lookup; it is side-effect-free and
 * allocation-free, and it needs no running flow (it reads `g_pins` and its inherited chain, so with no flow
 * standing it reads the baseline, the sound answer for a record minted before any program ran). Three narrowings
 * keep `EPA_SOURCE_DETERMINED` rare: a pinned source re-read is a bare primitive, so the first line answers
 * `EPA_CONCRETE`; `src_self` is written only at the two mints that read a pin and never by `concolic_derived`, so
 * every composed address answers not-determined however its operand was pinned; and the holding arm of §7.2.13
 * IsLooselyEqual ( x, y ) writes no pin value. What remains is a source held in a page variable
 * before its own strict gate and passed bare, endpoint.h's worked example.
 *
 * Whose unknown it is (concolic.h's `concolic_root_whose_any`, a disjunction over the root set the mint states and
 * `derived_root_whose` unions at every join) separates three populations from `EPA_UNKNOWN` with one predicate: a hole
 * `engine_orphan_call` minted so a drive could happen at all (`{orphan<hex>.argN}`, an unknown nobody supplied);
 * a value whose bytes stand in the served document and is minted unknown so a gate over it forks (HTML §4.12.1's
 * data block, an injected global an inline script wrote: CONCOLIC_WHOSE_SERVED, stated by core/loader/data_block.c
 * and solver/absent.c's present arm); and one no mint could speak for. Each reads `EPA_UNKNOWN_UNPROVEN`. The
 * discriminator is the source identity, not the composition: `fetch(cfg.url)` emits `{__CFG.url}` with no page
 * literal and is entirely the page's, while `origin + "/" + <an orphan argument>` is page text around an engine
 * mint. The cheaper routes are wrong: `concolic_src_c` answers the first unknown operand's source, demoting a row
 * that mixes an orphan argument with a page unknown; keying on whether the driving flow is an orphan drive is wrong
 * for the product's best case (a drive that reaches `fetch("/api/" + <a page unknown>)` learned what the tool exists
 * to learn); a registry of minted identities in solver/engine.c matches only whole roots and is engine state a
 * resumed flow finds empty; a `{orphan` prefix test is a spelling. The example does not answer it either:
 * concolic.h grades a reply field HELD and an absent injected global NONE.
 *
 * Nothing is asserted about this operand: the address is composed of bytes a page wrote, so a DCHECK over its
 * shape, root or class would hand any document an abort switch, and whether a page re-reads a source is the
 * page's choice. Provenance threading is asserted at `concolic_alloc`.
 *
 * The class is as good as what the mints stated, and one path loses the statement: a value somebody outside this
 * engine supplied whose whose-mask was lost reads `EPA_UNKNOWN_UNPROVEN`, an under-claim. The real path is §2.7.9
 * StructuredDeserialize's rebuild, which has the shape and source but mints CONCOLIC_WHOSE_UNSTATED; the gap is
 * owned by core/structured_clone.c's named residual at that mint, and this line reads the fix for free. Guessing
 * WORLD here instead would class a rebuilt orphan argument `unknown`.
 * Named residual. Not covered: the census publishes the address class and the witness class as two histograms, so
 * how many concolic rows were `unasked` is an inequality between marginals; the per-endpoint row carries both
 * adjacently, but no census joins them. Next diff builds: one keyed census row joining the two, as
 * testing/corpus/site.mjs keys `door|witnessClass`. Absence shows as: a census reader bounding the `unasked`
 * concolic population from two histograms instead of reading it. */
/* The serialization of the origin the concolic address `url` requests from, as this run determined it, or NULL:
   Fetch §4.1 Main fetch step 12 tests the request's current URL's origin, and that URL is the URL parser's record
   of the address against the document base (fetch_request_current_url_unknown, the one Fetch's same-origin test
   reads). URL §6.1 URL class's origin getter over it (url_member_unknown) is a string where the record's page bytes
   or a record it was derived from decide it, so a setter that keeps the host (`search`, `pathname`, ...) keeps the
   origin; otherwise it is an unknown, answered here by its example. Owned.
   Named residual. Not covered: an address whose host comes from an operand holding an example and whose later
   segment holds none (`cfg.apiHost + "/u/" + <an absent global's member>`) reads undetermined, because an
   example is held per value and a concatenation's pieces are recorded only where every operand holds one. Next
   diff builds: the example of the address's bytes through the end of its authority, from the operand pieces
   that cover it. Absence shows as: an `origin-undetermined` row whose shape begins with a reply field's hole. */
static char *address_origin(JSContext *ctx, JSValueConst url) {
    JSValue current = fetch_request_current_url_unknown(ctx, url, JS_UNDEFINED);
    JSValue origin = url_member_unknown(ctx, current, URL_ORIGIN);
    JSValue s = concolic_is(origin) ? concolic_example_string(ctx, origin) : JS_DupValue(ctx, origin);
    char *out = NULL;

    JS_FreeValue(ctx, origin);
    JS_FreeValue(ctx, current);
    if (JS_IsString(s)) {
        const char *c = JS_ToCString(ctx, s);

        CHECK(c != NULL, "endpoint: OOM reading an address's origin");
        out = strdup(c);
        CHECK(out != NULL, "endpoint: OOM reading an address's origin");
        JS_FreeCString(ctx, c);
    }
    JS_FreeValue(ctx, s);
    return out;
}

static int address_class_of(JSContext *ctx, JSValueConst url) {
    if (!concolic_is(url)) return EPA_CONCRETE;
    if (concolic_example_state(url) == CONCOLIC_EX_DETERMINED) return EPA_SOURCE_DETERMINED;
    /* And whose unknown it rests on: `_any`, never `_all`, since one root somebody outside this engine supplied is
       enough however many engine-minted holes stand beside it, and `_all` would refuse a mixed set the run did
       prove, an invisible under-claim. One read separates all three non-WORLD populations, so a second read beside
       it would be two answers to one question. Nothing is asserted about the answer: the pair
       `!!root == !!root_whose` is asserted at `concolic_alloc`. */
    if (!concolic_root_whose_any(url, CONCOLIC_WHOSE_WORLD)) return EPA_UNKNOWN_UNPROVEN;
    {
        char *o = address_origin(ctx, url);

        free(o);
        return o ? EPA_UNKNOWN : EPA_UNKNOWN_ORIGIN_OPEN;
    }
}

/* The params of one observed request, in the order a reviewer meets them (path, query, body), owned until merged
   into the surface. `excl`, `bnd`, `pred` and `leq` are owned copies of what the running flow's path constraint held
   when the param was read: the constraint is a growable head that a later narrowing reallocs, and
   concolic_excluded, concolic_bound_read, concolic_strpred_read and concolic_looseeq_read hand back borrowed rows
   from it, so copying keeps the lifetime safe across every future edit to the producers. `has_hole` is copied from
   nothing: it is whether the value names an unknown, known at the call and nowhere after. */
typedef struct { char *name; char *val; EpLoc loc; char **excl; int nexcl; ParamBound bnd;
                 ConcolicPred *pred; int npred;
                 ConcolicLooseEq *leq; int nleq; int has_hole; } KV;
typedef struct { KV *e; int n, cap; } KvBuf;

/* One copy and one disposer for a set of them. What a single row owns is concolic.c's to say (concolic_pred_copy /
   concolic_pred_release) and is never re-spelled here, so a field added to ConcolicPred has one place it is copied
   and one where it is released; this file owns the array around the rows. */
static ConcolicPred *param_pred_copy(const ConcolicPred *src, int n) {
    ConcolicPred *out;
    int i;

    if (n <= 0) return NULL;
    out = reclaim_malloc((size_t)n * sizeof(ConcolicPred));
    CHECK(out, "endpoint: OOM taking a param's observed call predicates off the flow");
    for (i = 0; i < n; i++) concolic_pred_copy(&out[i], &src[i]);
    return out;
}

static void param_pred_free(ConcolicPred *p, int n) {
    int i;
    for (i = 0; i < n; i++) concolic_pred_release(&p[i]);
    free(p);
}

/* The same pair over the loose-equality row, for the same reason: concolic.c owns a row (concolic_looseeq_copy /
   concolic_looseeq_release), this file the array. */
static ConcolicLooseEq *param_leq_copy(const ConcolicLooseEq *src, int n) {
    ConcolicLooseEq *out;
    int i;

    if (n <= 0) return NULL;
    out = reclaim_malloc((size_t)n * sizeof(ConcolicLooseEq));
    CHECK(out, "endpoint: OOM taking a param's observed loose equalities off the flow");
    for (i = 0; i < n; i++) concolic_looseeq_copy(&out[i], &src[i]);
    return out;
}

static void param_leq_free(ConcolicLooseEq *p, int n) {
    int i;
    for (i = 0; i < n; i++) concolic_looseeq_release(&p[i]);
    free(p);
}

/* Which two loose equalities are one is asked at both ends (concolic.c dedups within a flow, this file intersects
   across sightings), so it is asked of one speller, concolic_looseeq_same, for param_pred_same's reason. */
static int param_leq_same(const ConcolicLooseEq *a, const ConcolicLooseEq *b) {
    return concolic_looseeq_same(a, (ConcolicLit)b->kind, b->tok);
}

/* Which two predicates are one is asked at both ends (concolic.c dedups within a flow, this file intersects across
   sightings), so it is asked of one speller, concolic_pred_same. Two spellings could disagree, and an intersection
   that thought two identical predicates different would drop a claim every observed path obeyed. */
static int param_pred_same(const ConcolicPred *a, const ConcolicPred *b) {
    return concolic_pred_same(a, b->method, b->test, (const char *const *)b->args, b->nargs, b->holds);
}

/* `holed` is whether the value names an unknown; `ident` is the identity of the one unknown the value is
   (concolic_hole_ident over the address's own hole references), which the flow's domain rows about it are filed
   under, or NULL where the value is no single unknown or the producer holds no reference to it. */
static void kv_add(KvBuf *b, const char *name, size_t nlen, const char *val, size_t vlen, EpLoc loc,
                   int holed, const char *ident) {
    DCHECK(nlen > 0, "an endpoint param was minted with no name — a nameless param cannot be substituted back into a "
                     "request, so every producer must refuse the unnamed case at its own site");
    /* Where it landed is asserted at the mint: a param whose location is not one of the three is a producer that
       built a param without saying what it is, and a consumer defaulting it (`p.location || "query"`) would hide
       that. Every site that adds a param passes through here. */
    DCHECK(loc == EP_QUERY || loc == EP_PATH || loc == EP_BODY,
           "an endpoint param was minted with no location — a param that cannot be placed cannot be replayed, and "
           "every producer states query, path or body");
    /* A path param always names an unknown: `path_scan` mints one only for a segment holding a hole, so this makes
       a `location:"path"` row a denominator a consumer can trust. The query and body producers have no such
       invariant, which is what `has_hole` is for; an identity is a value's own, so it implies a hole. */
    DCHECK(loc != EP_PATH || holed,
           "a path param was minted over a segment that names no unknown — path_scan mints one only for a holed "
           "segment");
    DCHECK(!ident || holed, "a param carries an unknown's identity while its value names no unknown");
    if (b->n >= b->cap) { b->cap = b->cap ? b->cap * 2 : 8; b->e = realloc(b->e, (size_t)b->cap * sizeof(KV)); CHECK(b->e, "endpoint: OOM params"); }
    b->e[b->n].name = reclaim_malloc(nlen + 1); CHECK(b->e[b->n].name, "endpoint: OOM param name");
    memcpy(b->e[b->n].name, name, nlen); b->e[b->n].name[nlen] = 0;
    b->e[b->n].val = reclaim_malloc(vlen + 1); CHECK(b->e[b->n].val, "endpoint: OOM param value");
    if (vlen) memcpy(b->e[b->n].val, val, vlen);
    b->e[b->n].val[vlen] = 0;
    b->e[b->n].loc = loc;
    /* And whether the value names an unknown, written before the four reads. Each is gated on `ident`, so a NULL
       one makes all four answer nothing, which the emission spells as "no gate of that kind held on every observed
       path": true of an unknown never narrowed, and false of a literal. The flag lets a consumer tell them apart. */
    b->e[b->n].has_hole = holed ? 1 : 0;
    /* The domain is read here because the flow still exists here: the path constraint is per flow, and the
       serializer runs at the end of the run with no flow under it. */
    b->e[b->n].excl = NULL;
    b->e[b->n].nexcl = 0;
    if (ident) {
        int nex = 0, k;
        const char *const *ex = concolic_excluded(ident, &nex);
        if (nex > 0) {
            b->e[b->n].excl = reclaim_malloc((size_t)nex * sizeof(char *));
            CHECK(b->e[b->n].excl, "endpoint: OOM taking a param's observed domain off the flow");
            for (k = 0; k < nex; k++) {
                b->e[b->n].excl[k] = reclaim_strdup(ex[k]);
                CHECK(b->e[b->n].excl[k], "endpoint: OOM copying a value a flow proved a param is not");
            }
            b->e[b->n].nexcl = nex;
        }
    }
    /* And the interval, off the same flow at the same instant: without it a param gated `x > 5` and one nothing
       ordered render the same bytes, read as "anything goes", a wrong report rather than a partial one, for the
       second-largest gate class in a real minified bundle. */
    memset(&b->e[b->n].bnd, 0, sizeof b->e[b->n].bnd);
    if (ident) {
        ConcolicBound cb;
        if (concolic_bound_read(ident, &cb)) {
            b->e[b->n].bnd.has_lo = cb.has_lo; b->e[b->n].bnd.has_hi = cb.has_hi;
            b->e[b->n].bnd.lo = cb.lo;         b->e[b->n].bnd.hi = cb.hi;
            b->e[b->n].bnd.lo_incl = cb.lo_incl; b->e[b->n].bnd.hi_incl = cb.hi_incl;
            if (cb.has_lo) {
                b->e[b->n].bnd.lo_txt = reclaim_strdup(cb.lo_txt);
                CHECK(b->e[b->n].bnd.lo_txt, "endpoint: OOM copying the bound a flow proved a param obeys");
            }
            if (cb.has_hi) {
                b->e[b->n].bnd.hi_txt = reclaim_strdup(cb.hi_txt);
                CHECK(b->e[b->n].bnd.hi_txt, "endpoint: OOM copying the bound a flow proved a param obeys");
            }
        }
    }
    /* And the call predicates, likewise: a param whose only gate was `path.startsWith("/api")` (@H's headline
       example, the gate class an equality's pin and an ordering's interval both miss) would otherwise render as one
       nothing tested. */
    b->e[b->n].pred = NULL;
    b->e[b->n].npred = 0;
    if (ident) {
        int npr = 0;
        const ConcolicPred *pr = concolic_strpred_read(ident, &npr);
        if (npr > 0) {
            b->e[b->n].pred = param_pred_copy(pr, npr);
            b->e[b->n].npred = npr;
        }
    }
    /* And the loose equalities that held, likewise: the arm §7.2.13 IsLooselyEqual ( x, y ) leaves undetermined,
       which concolic_pin refuses to pin, so a param whose only gate was `x == 0` would render as untested while its
       sibling flow carries an exclusion. */
    b->e[b->n].leq = NULL;
    b->e[b->n].nleq = 0;
    if (ident) {
        int nlq = 0;
        const ConcolicLooseEq *lq = concolic_looseeq_read(ident, &nlq);
        if (nlq > 0) {
            b->e[b->n].leq = param_leq_copy(lq, nlq);
            b->e[b->n].nleq = nlq;
        }
    }
    b->n++;
}

/* One disposer for one interval, because two places hold one (a request's KV row and the endpoint's merged Param),
   and a side added to ParamBound must be freed at both. */
static void param_bound_free(ParamBound *b) {
    free(b->lo_txt); free(b->hi_txt);
    memset(b, 0, sizeof *b);
}

static void kv_free(KvBuf *b) {
    for (int i = 0; i < b->n; i++) {
        free(b->e[i].name); free(b->e[i].val);
        for (int k = 0; k < b->e[i].nexcl; k++) free(b->e[i].excl[k]);
        free(b->e[i].excl);
        param_bound_free(&b->e[i].bnd);
        param_pred_free(b->e[i].pred, b->e[i].npred);
        param_leq_free(b->e[i].leq, b->e[i].nleq);
    }
    free(b->e); b->e = NULL; b->n = b->cap = 0;
}

/* One `name=value` pair of a `&`-separated list, read in place: `p` is a position in the list, and the return is the
   next pair's position, or NULL at the end. Name and value are borrowed spans; a pair with no `=` has a zero-length
   value (what `?flag` sends), and an empty name is left for the caller to refuse (kv_add asserts it). In place,
   because the two spellings of one address are walked together and `strtok` keeps its state in the string it
   destroys. `hm` is the list's hole mask aligned with `base` (solver/concolic.h's concolic_shape_spell): a `&` or
   an `=` this engine spelled inside an unknown is no syntax of the page's. NULL for a list of the page's bytes only,
   such as the example. */
static int kv_is_page(const char *base, const unsigned char *hm, const char *p) {
    return !hm || !hm[p - base];
}

/* Whether `[p, p + n)` of a list holds a hole: a byte the mask marks, or, with no mask, a brace — the one marker a
   recorded address string still carries. Every hole this engine spells names one in braces (concolic_new asserts it
   of a source, and a derivation spells its operands), which is asserted per run. */
static int kv_has_hole(const char *base, const unsigned char *hm, const char *p, size_t n) {
    size_t i = 0, s;
    int any = 0;

    if (!hm) return memchr(p, '{', n) != NULL;
    while (i < n) {
        if (!hm[p - base + i]) { i++; continue; }
        for (s = i; i < n && hm[p - base + i]; i++) {}
        DCHECK(memchr(p + s, '{', i - s) != NULL,
               "a run of an address's bytes this engine spelled for an unknown names no `{`-delimited hole — "
               "every shape derives from a source's braced name, so the hole mask and the shape it marks "
               "have come apart");
        any = 1;
    }
    return any;
}

static const char *kv_pair_next(const char *base, const unsigned char *hm, const char *p, const char **nm,
                                size_t *nn, const char **vl, size_t *vn) {
    const char *amp, *eq;
    size_t plen;

    while (*p == '&' && kv_is_page(base, hm, p)) p++;   /* `&&`, and a trailing `&`: no pair */
    if (!*p) return NULL;
    for (amp = p; *amp && !(*amp == '&' && kv_is_page(base, hm, amp)); amp++) {}
    plen = (size_t)(amp - p);
    for (eq = p; eq < p + plen && !(*eq == '=' && kv_is_page(base, hm, eq)); eq++) {}
    if (eq == p + plen) eq = NULL;
    *nm = p;
    *nn = eq ? (size_t)(eq - p) : plen;
    *vl = eq ? eq + 1 : p + plen;
    *vn = eq ? plen - (size_t)(eq - p) - 1 : 0;
    return p + plen;
}

/* One `&`-separated pair of one address half, borrowed out of the string it was split from. `nm`/`vl` are the spans
   `kv_pair_next` reads; `end` is the byte after the pair's last, so a run of pairs is the bytes from the first pair's
   value start to the last pair's `end`, exactly as the code computed them. */
typedef struct { const char *end, *nm, *vl; size_t nn, vn; } Pair;

/* The pairs of one address half, malloc'd, from one walk, so the aligner below and the emission that consumes its
   answer index the same split. An empty list is zero pairs and a run of `&` is no pair, the arithmetic
   `kv_pair_next` performs. */
static Pair *kv_split(const char *s, const unsigned char *hm, int *n_out) {
    int n = 0, i = 0;
    const char *p = s, *next;
    const char *nm, *vl;
    size_t nn, vn;
    Pair *v;

    while ((p = kv_pair_next(s, hm, p, &nm, &nn, &vl, &vn)) != NULL) n++;
    v = reclaim_malloc((size_t)(n ? n : 1) * sizeof *v);
    CHECK(v, "endpoint: OOM splitting an address half into query pairs");
    p = s;
    while ((next = kv_pair_next(s, hm, p, &nm, &nn, &vl, &vn)) != NULL) {
        DCHECK(i < n,
               "a query list split into more pairs than its own counting walk found — the count and the fill "
               "are two readings of one string and the array is sized by the first, so a further pair here "
               "is this walk writing past its end");
        v[i].end = next; v[i].nm = nm; v[i].nn = nn; v[i].vl = vl; v[i].vn = vn;
        i++;
        p = next;
    }
    DCHECK(i == n,
           "a query list filled a different number of pairs than its own separator walk counted — a "
           "disagreement means this walk left a row nobody filled and the aligner would read it");
    *n_out = n;
    return v;
}

/* The end of a run of `npair` whole pairs starting at `b`, with the first pair's name and value spans written out.
   It walks the splitter the alignment was built from, so a pair boundary is read one way; a span asked for was
   proved against this string, so a disagreement is a DCHECK. */
static const char *kv_run_end(const char *b, int npair,
                              const char **nm, size_t *nn, const char **vl, size_t *vn) {
    const char *p = b;
    int k;

    DCHECK(npair >= 1,
           "a query pair run was asked for no pairs at all — every span `query_align` records covers at least one "
           "pair");
    for (k = 0; k < npair; k++) {
        const char *xn = NULL, *xv = NULL, *next;
        size_t xnn = 0, xvn = 0;

        next = kv_pair_next(b, NULL, p, &xn, &xnn, &xv, &xvn);
        DCHECK(next != NULL,
               "a query pair run ran off the end of its example — `query_align` proved this span against the same "
               "string, so this walk and that proof are reading two different addresses");
        if (!next) break;
        if (k == 0) { *nm = xn; *nn = xnn; *vl = xv; *vn = xvn; }
        p = next;
    }
    return p;
}

/* Does the example's query line up with the shape's, in exactly one way? `path_align`'s question asked of the other
 * half of the address and answered by the same table, because the two strings are one concatenation rendered twice
 * and a hole's value may be read across only where everything around it agrees. Every hole-free shape pair must
 * stand over an example pair with the same name and value, and every pair whose value holds a hole covers one or
 * more whole example pairs: at least one, because a value that computed to the empty string still occupies its
 * pair, and more than one wherever that value holds a `&`. The run's first pair carries the param's own name, the
 * anchor the path half lacks: `b={x}` over `b=p&q=r` reads the hole as `p&q=r` and nothing else. The multi-pair
 * hole is the product's own case: `fetch("/s?" + new URLSearchParams(f))` displays as `/s?q={f}` and computes
 * `/s?q=a&page=2`. Ambiguity is a refusal, never a guess (an invented value is a wrong report); the count of
 * readings is saturated at two. Where the pair counts are equal every hole is forced to one pair, so the only
 * reading is the 1:1 walk (name equality, and value equality where the shape's value holds no brace), which the
 * recovery asserts.
 * Named residual. Not covered: a shape pair whose name holds a brace (`{k}=1`, what `"?" + key + "=1"` displays
 * as) takes the literal arm, matches no example pair, and the query aligns nowhere. Next diff builds, as one
 * landing: an aligner arm for a name-hole pair, whose run's last pair is anchored by the shape's next literal pair,
 * and a consumer that substitutes a parameter name (lib/popup-form.js's collectFormValues sends a name verbatim,
 * and applyPathParams substitutes only the path); the arm alone would emit a param named `{k}` and fabricate a
 * request, and the consumer alone would be a reader with no writer. Absence shows as: an address whose query
 * params are all emitted with no example while its path params carry theirs, on a record whose shape spells a
 * param name inside braces.
 * Returns a malloc'd span per shape pair and writes the shape's pair count, or NULL when there is no reading or
 * more than one. A shape with no pairs has the one empty reading and returns a non-NULL array. */
static int *query_align(const char *shape, const unsigned char *shm, const char *ex, int *nshape) {
    int n = 0, m = 0, i, j, k;
    Pair *S = kv_split(shape, shm, &n);
    Pair *E = kv_split(ex, NULL, &m);
    /* ways[i][j]: how many readings match the shape's pairs from `i` onward against the example's from `j`
       onward, saturated at two. Filled backwards so each row reads only the row below it. */
    unsigned char *w = reclaim_calloc((size_t)(n + 1) * (size_t)(m + 1), 1);
    int *span = NULL;

    CHECK(w, "endpoint: OOM aligning a request's query against the concrete URL a flow computed");
    w[(size_t)n * (size_t)(m + 1) + (size_t)m] = 1;   /* both exhausted together: one reading, the empty one */
    for (i = n - 1; i >= 0; i--) {
        unsigned char *cur = w + (size_t)i * (size_t)(m + 1);
        const unsigned char *nxt = cur + (m + 1);
        if (kv_has_hole(shape, shm, S[i].vl, S[i].vn)) {
            unsigned suf = 0;                        /* the saturated sum of nxt[j + 1 .. m] */
            for (j = m; j >= 0; j--) {
                int anchored = j < m && S[i].nn == E[j].nn && !memcmp(S[i].nm, E[j].nm, S[i].nn);
                cur[j] = anchored ? (unsigned char)(suf > 2 ? 2 : suf) : 0;
                suf += nxt[j];
                if (suf > 2) suf = 2;
            }
        } else {
            for (j = 0; j <= m; j++)
                cur[j] = (j < m && S[i].nn == E[j].nn && !memcmp(S[i].nm, E[j].nm, S[i].nn)
                          && S[i].vn == E[j].vn && !memcmp(S[i].vl, E[j].vl, S[i].vn)) ? nxt[j + 1] : 0;
        }
    }
    if (w[0] == 1) {
        span = reclaim_malloc((size_t)(n ? n : 1) * sizeof *span);
        CHECK(span, "endpoint: OOM recording how many example pairs each hole of a query stands over");
        j = 0;
        for (i = 0; i < n; i++) {
            const unsigned char *cur = w + (size_t)i * (size_t)(m + 1);
            const unsigned char *nxt = cur + (m + 1);
            /* Uniqueness is what makes this walk a read rather than a choice, so it is asserted at every step, as
               in `path_align`. */
            DCHECK(cur[j] == 1,
                   "a query alignment with exactly one reading reached a state holding a different number of "
                   "them — this walk is then choosing between readings instead of following the one the "
                   "count proved, and a hole would carry bytes another reading gives to its neighbour");
            if (!kv_has_hole(shape, shm, S[i].vl, S[i].vn)) {
                span[i] = 1;
            } else {
                for (k = j + 1; k <= m; k++) if (nxt[k]) break;
                DCHECK(k <= m,
                       "a hole on the one reading of a query alignment stands over no example pair at all — "
                       "the table said this state had a reading and the row below it holds none, so the "
                       "count and the recovery are two walks over one table that disagree");
                span[i] = k - j;
            }
            DCHECK(n != m || span[i] == 1,
                   "a query whose shape and example hold the same number of pairs aligned with a hole over more than "
                   "one pair — a literal covers one pair and a hole at least one, so equal counts admit only the 1:1 "
                   "alignment");
            j += span[i];
        }
        /* The parts sum to the total, the identity a reader of this array can check without re-deriving the
           table, which makes a span a fact about the example. */
        DCHECK(j == m,
               "a query alignment's spans do not cover the example's pairs exactly — their sum is what says "
               "each hole's value is the bytes that stood under it, so a short or long total means some param "
               "carries a slice of its neighbour's value");
    }
    free(w); free(S); free(E);
    *nshape = n;
    return span;
}

/* `a=1&b=2`: the query string's grammar and `application/x-www-form-urlencoded`'s, which are one grammar. Nothing
   is percent-decoded: the codecs are the engine's builtins, and a value the page encoded is the value it sends.
   `ex` is the same list rendered from the concrete example, or NULL where the value carried none. A param's hole
   key (what the domain, exclusions and bounds are looked up by) is read off the shape, and the value emitted where
   the shape holds a hole is the example the interpreter computed: the real operation on real operands, which has
   no example where any operand has none (concolic.h), so a gate-contradicted arm arrives exampleless and falls
   back to the shape. path_scan performs the same read for a path segment. */
static void kv_pairs(KvBuf *b, const char *text, const unsigned char *thm, const char *ex, EpLoc loc,
                     const AddressSpelling *owner, size_t owner_off) {
    int npair = 0, i = 0;
    /* NULL for both ways there is nothing to align against (no example, or no unique reading), one answer to this
       walk: it has no bytes to attribute to a hole. `query_align`'s banner tells them apart. */
    int *span = ex ? query_align(text, thm, ex, &npair) : NULL;
    const char *a = text, *e = ex;

    for (;;) {
        const char *nm, *vl, *en = NULL, *ev = NULL, *na, *ne = NULL;
        size_t nn, vn, enn = 0, evn = 0;
        const char *ident;
        size_t at;
        int holed;

        na = kv_pair_next(text, thm, a, &nm, &nn, &vl, &vn);
        if (!na) break;
        a = na;
        /* The two walks are one rule, held to it here: `query_align` established the pairing with the same
           splitter, and asserting it again stops the alignment test and the emission drifting into two readings
           of one list, the only way a value could be attributed to the wrong param. */
        if (span) {
            DCHECK(i < npair,
                   "the shape walk ran past the pair count its alignment was built from — `kv_split` and this loop "
                   "split one string and the span array is sized by the first, so this reads past the end of that "
                   "array");
            ne = kv_run_end(e, span[i], &en, &enn, &ev, &evn);
            DCHECK(enn == nn && !memcmp(en, nm, nn),
                   "an aligned example query's pair names a different param than the shape's at the same "
                   "position — the example value would be attributed to a param the code never computed it "
                   "for, which is a fabricated @H value and not a thin one");
            /* The run's bytes, not its first pair's value: a hole over more than one example pair computed a value
               holding the separator, so its value is every byte from its own value's start to the run's end, which
               is `evn` when the span is one. */
            evn = (size_t)(ne - ev);
            e = ne;
            i++;
        }
        if (!nn) continue;   /* `&&` / a leading `=`: no name, so no param — see kv_add's assert */
        holed = kv_has_hole(text, thm, vl, vn);
        /* The domain is a fact about the value the run computed here, found by the reference the owning address
           keeps to the unknown it spelled over these bytes. */
        at = owner_off + (size_t)(vl - text);
        ident = holed && owner ? address_spelling_ident(owner, at, at + vn) : NULL;
        /* The example where it holds bytes. An empty one (`location.hash` on an address with no fragment) is a
           value param_add_val records as no value at all, so the param would carry neither bytes nor the hole
           they came through; the shape is that provenance, and it is what the param then carries. */
        if (span && holed && evn > 0)
            kv_add(b, nm, nn, ev, evn, loc, holed, ident);
        else
            kv_add(b, nm, nn, vl, vn, loc, holed, ident);
    }
    DCHECK(!span || i == npair,
           "the shape walk visited a different number of pairs than the alignment was built over — the span array is "
           "sized by `kv_split` and indexed by this loop, so the two must visit the same pairs");
    free(span);
}

/* The path half of a display URL (everything before `?`), malloc'd. */
static char *url_path_of(const char *disp) {
    const char *q = strchr(disp, '?');
    size_t plen = q ? (size_t)(q - disp) : strlen(disp);
    char *path = reclaim_malloc(plen + 1); CHECK(path, "endpoint: OOM path"); memcpy(path, disp, plen); path[plen] = 0;
    return path;
}

/* The concrete URL the code computed, beside the shape that names its holes (the third member of the triple):
   without it every templated path would be a row of holes with no value. NULL means there is none to align
   against: a concrete URL is its own address with no holes, and a concolic one with no computed example is
   example-free. */
static char *url_example(JSContext *ctx, JSValueConst url) {
    JSValue ex;
    const char *s;
    char *r;

    if (!concolic_is(url)) return NULL;
    ex = concolic_example(ctx, url);
    if (JS_IsUndefined(ex)) { JS_FreeValue(ctx, ex); return NULL; }
    /* The example is the address the interpreter computed, so it is a primitive that converts: an object is the
       `+` propagation having handed on a wrapper, and a symbol would throw inside the conversion with nobody to
       hand the exception to. Both are this engine's logic being wrong, so it is asserted, and the conversion can
       fail only on OOM. */
    DCHECK(!JS_IsObject(ex) && !JS_IsSymbol(ex),
           "a URL's concolic example is not a primitive — the example is the value the interpreter computed, so a "
           "wrapper or a symbol here means the propagation lost the address");
    s = JS_ToCString(ctx, ex);
    CHECK(s, "endpoint: OOM rendering the concrete URL a flow computed");
    r = reclaim_strdup(s);
    CHECK(r, "endpoint: OOM copying the concrete URL a flow computed");
    JS_FreeCString(ctx, s);
    JS_FreeValue(ctx, ex);
    return r;
}

/* One `/`-separated segment of an address, borrowed out of the string it was split from. */
typedef struct { const char *p; size_t n; } Seg;

/* The next segment separator of an address half at or after `p`, or NULL: URL §4.4 "URL parsing" path state ends a
   segment at U+002F (/), and only a `/` the page wrote is one. `hm` is the half's hole mask aligned with `base`, NULL
   for the example, whose every byte is the page's. */
static const char *seg_next_sep(const char *base, const unsigned char *hm, const char *p) {
    for (; *p; p++) if (*p == '/' && kv_is_page(base, hm, p)) return p;
    return NULL;
}

/* The segments of one address half, malloc'd, from one walk, so the aligner and the scan that consumes its answer
   index the same split. An address with no separator is one segment and an empty one is one empty segment, as
   seg_next_sep computes. */
static Seg *seg_split(const char *s, const unsigned char *hm, int *n_out) {
    int n = 1, i = 0;
    const char *p = s, *e;
    Seg *v;

    for (e = seg_next_sep(s, hm, s); e; e = seg_next_sep(s, hm, e + 1)) n++;
    v = reclaim_malloc((size_t)n * sizeof *v);
    CHECK(v, "endpoint: OOM splitting an address into segments");
    for (;;) {
        e = seg_next_sep(s, hm, p);
        v[i].p = p;
        v[i].n = e ? (size_t)(e - p) : strlen(p);
        i++;
        if (!e) break;
        p = e + 1;
    }
    DCHECK(i == n,
           "an address split into a different number of segments than its own separator count — the count "
           "and the walk are two readings of one string and the array is sized by the first, so a "
           "disagreement means this walk wrote past its end or left a row nobody filled");
    *n_out = n;
    return v;
}

/* The end of a run of `nseg` whole segments starting at `b`: the separator that terminates it, or NULL when the run
   reaches the end of the string. It counts separators rather than chasing `strchr` results so that no build can
   dereference a NULL; a span asked for was proved against this string, so a disagreement is a DCHECK. */
static const char *seg_run_end(const char *b, int nseg) {
    const char *e;

    DCHECK(nseg >= 1,
           "a segment run was asked for no segments at all — every span `path_align` records covers at least one "
           "segment");
    for (e = b; *e; e++) {
        if (*e != '/') continue;
        if (--nseg == 0) return e;
    }
    DCHECK(nseg == 1,
           "a segment run ran off the end of its example — `path_align` proved this span against the same string, so "
           "this walk and that proof are reading two different addresses");
    return NULL;
}

/* Does the example's path line up with the shape's, in exactly one way? The alignment is what makes a hole's value
 * a measurement rather than a guess, so it is checked: every hole-free shape segment must be byte-equal to the
 * example segment under it, and every hole covers one or more whole example segments, at least one because a value
 * that computed to the empty string still occupies its segment, and more than one wherever that value holds a `/`.
 * The multi-segment hole is the product's own case: `fetch(cfg.apiBase + "/v1/users/" + id)` displays as
 * `{cfg.apiBase}/v1/users/{id}` and computes `https://api.acme.com/v1/users/42`, so its first hole stands over three
 * example segments; an equal-count matcher would leave every param on the address example-free, while
 * `https://{cfg.host}/v1/users/{id}`, which differs only in where the hole starts, would align.
 * Ambiguity is a refusal, never a guess: `{a}/{b}` over `x/y/z` has two readings and nothing at this layer can know
 * which the code computed, and an invented value is a wrong report, so the alignment is taken only where the
 * reading is unique. The count of readings is saturated at two. Where the segment counts are equal every hole is
 * forced to one segment, so the only reading is the 1:1 walk; the recovery asserts that, so a later change to the
 * table cannot move an answer that was never in question.
 * Returns a malloc'd span per shape segment and writes the shape's segment count, or NULL when there is no reading
 * or more than one. */
static int *path_align(const char *shape, const unsigned char *shm, const char *ex, int *nshape) {
    int n = 0, m = 0, i, j, k;
    Seg *S = seg_split(shape, shm, &n);
    Seg *E = seg_split(ex, NULL, &m);
    /* ways[i][j]: how many readings match the shape's segments from `i` onward against the example's from `j`
       onward, saturated at two. Filled backwards so each row reads only the row below it. */
    unsigned char *w = reclaim_calloc((size_t)(n + 1) * (size_t)(m + 1), 1);
    int *span = NULL;

    CHECK(w, "endpoint: OOM aligning a request's shape against the concrete URL a flow computed");
    w[(size_t)n * (size_t)(m + 1) + (size_t)m] = 1;   /* both exhausted together: one reading, the empty one */
    for (i = n - 1; i >= 0; i--) {
        unsigned char *cur = w + (size_t)i * (size_t)(m + 1);
        const unsigned char *nxt = cur + (m + 1);
        if (kv_has_hole(shape, shm, S[i].p, S[i].n)) {
            unsigned suf = 0;                        /* the saturated sum of nxt[j + 1 .. m] */
            for (j = m; j >= 0; j--) {
                cur[j] = (unsigned char)(suf > 2 ? 2 : suf);
                suf += nxt[j];
                if (suf > 2) suf = 2;
            }
        } else {
            for (j = 0; j <= m; j++)
                cur[j] = (j < m && S[i].n == E[j].n && !memcmp(S[i].p, E[j].p, S[i].n)) ? nxt[j + 1] : 0;
        }
    }
    if (w[0] == 1) {
        span = reclaim_malloc((size_t)n * sizeof *span);
        CHECK(span, "endpoint: OOM recording how many example segments each hole of an address stands over");
        j = 0;
        for (i = 0; i < n; i++) {
            const unsigned char *cur = w + (size_t)i * (size_t)(m + 1);
            const unsigned char *nxt = cur + (m + 1);
            /* Uniqueness is what makes this walk a read rather than a choice, so it is asserted at every step:
               `w[0] == 1` says the whole match has one reading, so every state on it has one too (a hole's `cur[j]`
               is the saturated sum over the states it can hand on to, so a 1 is exactly one live successor). */
            DCHECK(cur[j] == 1,
                   "an address alignment with exactly one reading reached a state holding a different number "
                   "of them — this walk is then choosing between readings instead of following the one the "
                   "count proved, and a hole would carry bytes another reading gives to its neighbour");
            if (!kv_has_hole(shape, shm, S[i].p, S[i].n)) {
                span[i] = 1;
            } else {
                for (k = j + 1; k <= m; k++) if (nxt[k]) break;
                DCHECK(k <= m,
                       "a hole on the one reading of an address alignment stands over no example segment at "
                       "all — the table said this state had a reading and the row below it holds none, so "
                       "the count and the recovery are two walks over one table that disagree");
                span[i] = k - j;
            }
            /* And the equal-count case is the 1:1 walk, asserted, since that is why this matcher answers
               byte-identically to an equal-count one for every address such a matcher aligns. */
            DCHECK(n != m || span[i] == 1,
                   "an address whose shape and example hold the same number of segments aligned with a hole over "
                   "more than one segment — a literal covers one segment and a hole at least one, so equal counts "
                   "admit only the 1:1 alignment");
            j += span[i];
        }
        /* The parts sum to the total, the identity a reader of this array can check without re-deriving the table:
           a walk that lost or double-counted a segment would hand `path_scan` a value starting or ending mid-run. */
        DCHECK(j == m,
               "an address alignment's spans do not cover the example's segments exactly — their sum is what "
               "says each hole's value is the bytes that stood under it, so a short or long total means some "
               "param carries a slice of its neighbour's value");
    }
    free(w); free(S); free(E);
    *nshape = n;
    return span;
}

/* A holed path segment's param name, the grammar the consumer substitutes by: the segment with every brace
   stripped, malloc'd, or NULL for the unnameable `{}`. A display spelling only; no domain is looked up by it. */
static char *path_param_name(const char *seg) {
    size_t i, n = 0;
    char *r = reclaim_malloc(strlen(seg) + 1);

    CHECK(r, "endpoint: OOM naming a path param");
    for (i = 0; seg[i]; i++) if (seg[i] != '{' && seg[i] != '}') r[n++] = seg[i];
    r[n] = 0;
    if (!n) { free(r); return NULL; }
    return r;
}

/* An unknown path segment is one path parameter, atomic in the template. The segments are the page's: `shm` marks the
   bytes this engine spelled for an unknown, and a `/` among them (a division spells `{a}/2`) is no separator, so
   `/v1/users/{state}.id/posts` has one hole and `/p/{a}/2` has one too. Its value is the run of example bytes
   `path_align` proved it stands over: one segment (`42`), several wherever the value holds a `/`, and, for a last
   hole the example's query follows, the `?` and the query too (address_scan states when). The template is built from
   the shape alone, so nothing the example does moves a hole's boundaries. The braces do not delimit the unknown
   (`state.id` displays as `{state}.id`), so a holed segment is re-spelled as one hole with every brace stripped,
   `{state.id}`, the grammar the consumer substitutes by (lib/popup-form.js's applyPathParams, `/\{([^{}]+)\}/`); a
   literal prefix (`u{state}.id`) is folded in, since where it ends is invisible here. A brace the page wrote is
   path percent-encode set data (URL §1.3 "Percent-encoded bytes") and is spelled `%7B`/`%7D`, so a brace in the
   template is always a hole. An unnameable hole (`{}`) mints nothing and keeps its shape, as lib/learn.js's
   reconcile refuses the same segment. `owner` is the address spelling `shape` begins, and a param's domain is
   read under the identity of the unknown it holds the reference to over those bytes. Returns the re-spelled path,
   malloc'd, and, where `spans` is non-NULL, the same path as spans into it, each hole with its root. */
static char *path_scan(KvBuf *out, const char *shape, const unsigned char *shm, const char *ex,
                       const AddressSpelling *owner, EpSpans *spans) {
    int nseg = 0, i = 0;
    /* NULL for both ways there is nothing to align against (no example, or no unique reading), one answer to this
       walk: it has no bytes to attribute to a hole. `path_align`'s banner tells them apart. */
    int *span = ex ? path_align(shape, shm, ex, &nseg) : NULL;
    const char *a = shape, *b = ex;
    /* core/json_buf.h's growing byte buffer, appended raw (a private one here would be the copy that header
       deleted); nothing here is JSON, and the emit quotes this string later. */
    JsonBuf p = { 0 };

    for (;;) {
        const char *ae = seg_next_sep(shape, shm, a);
        const char *be = NULL;
        size_t an = ae ? (size_t)(ae - a) : strlen(a);
        size_t bn = 0, nlen = 0, k;
        int holed = kv_has_hole(shape, shm, a, an);
        char *seg, *name = NULL;

        if (span) {
            DCHECK(i < nseg,
                   "the shape walk ran past the segment count its alignment was built from — `seg_split` and this "
                   "loop split one string and the span array is sized by the first, so this reads past the end of "
                   "that array");
            be = seg_run_end(b, span[i]);
            bn = be ? (size_t)(be - b) : strlen(b);
            /* The example runs out exactly when the shape does, asserted where the two walks are in one hand, as
               `kv_pairs` does for the query half: `path_align` proved the spans cover every example segment, so the
               last shape segment's run reaches the example's end and no earlier one does, and a run ending early
               would hand this hole its neighbour's bytes. */
            DCHECK(!ae == !be,
                   "an aligned example path ran out of segments before its shape did, or held segments the "
                   "shape's last one did not cover — `path_align` proved the spans sum to the example's own "
                   "segment count, so these two walks disagreeing is that proof and this walk having parted");
        }
        seg = reclaim_malloc(an + 1); CHECK(seg, "endpoint: OOM copying a path segment");
        memcpy(seg, a, an); seg[an] = 0;
        /* The name is the segment with every brace stripped; NULL for the unnameable `{}`, whose strip is empty. */
        if (holed) name = path_param_name(seg);
        if (!name) {
            /* A literal segment, whose braces are the page's data, or a `{}` this surface cannot name, which keeps
               its shape. */
            char *lit = reclaim_malloc(3 * an + 1);
            size_t ln = 0;

            CHECK(lit, "endpoint: OOM spelling a literal path segment");
            for (k = 0; k < an; k++) {
                const char *put = holed || (seg[k] != '{' && seg[k] != '}') ? NULL : seg[k] == '{' ? "%7B" : "%7D";

                if (put) { memcpy(lit + ln, put, 3); ln += 3; }
                else lit[ln++] = seg[k];
            }
            lit[ln] = 0;
            json_buf_raw(&p, lit);
            if (spans)
                spans_add(spans, lit, ln, holed,
                          holed && an ? address_spelling_root(owner, (size_t)(a - shape), (size_t)(a - shape) + an)
                                      : NULL);
            free(lit);
        } else {
            nlen = strlen(name);
            /* The grammar the consumer substitutes by, asserted at the mint: the speller strips every brace, and
               the next producer of a name has to keep that true. A `/` is the hole's own spelling and is legal. */
            DCHECK(!strpbrk(name, "{}"),
                   "a path param's name still holds a brace — the popup substitutes a hole by matching "
                   "/\\{([^{}]+)\\}/ against the path, so a name outside that grammar names a hole no substitution "
                   "can find");
            json_buf_raw(&p, "{"); json_buf_raw(&p, name); json_buf_raw(&p, "}");
            if (spans) {
                char *hole = composef("{%s}", name);

                CHECK(hole, "endpoint: OOM spelling a path hole's span");
                spans_add(spans, hole, strlen(hole), 1,
                          address_spelling_root(owner, (size_t)(a - shape), (size_t)(a - shape) + an));
                free(hole);
            }
            /* The value is the concrete example aligned out of the URL; it may carry a `/`, because a hole stands
               over the run of example segments its value occupied. */
            kv_add(out, name, nlen, span ? b : "", span ? bn : 0, EP_PATH, 1,
                   address_spelling_ident(owner, (size_t)(a - shape), (size_t)(a - shape) + an));
        }
        free(seg); free(name);
        i++;
        if (!ae) break;
        json_buf_raw(&p, "/");
        if (spans) spans_add(spans, "/", 1, 0, NULL);
        a = ae + 1;
        if (span) b = be + 1;
    }
    DCHECK(!span || i == nseg,
           "the shape walk visited a different number of segments than the alignment was built over — the span array "
           "is sized by `seg_split` and indexed by this loop, so the two must visit the same segments");
    free(span);
    return json_buf_take(&p);
}

/* A body composed in a buffer as its bytes, each range an unknown was written into its own span. */
static BodyNode *body_bytes_node(const EndpointBody *body) {
    BodyNode *leaf = body_node_bytes();
    const uint8_t *bytes = (const uint8_t *)body->bytes;
    size_t at = 0;

    for (int i = 0; i < body->nspan; i++) {
        const EndpointBodySpan *s = &body->span[i];

        DCHECKF(at <= s->off && s->off + s->len <= body->len,
                "a request body's unknown range %zu+%zu overlaps the one before it, which ends at %zu, or passes the "
                "body's end %zu", s->off, s->len, at, body->len);
        body_node_run_add(leaf, bytes + at, s->off - at, NULL);
        body_node_run_add(leaf, s->known ? bytes + s->off : NULL, s->len,
                          &(BodyUnknown){ s->shape, s->root, s->ident, s->member });
        at = s->off + s->len;
    }
    body_node_run_add(leaf, bytes + at, body->len - at, NULL);
    return leaf;
}

/* The structure `text` has under the content type `mime`, never one a pattern in its characters suggests. A
   `text/plain` body is one whose type the page may not have chosen (Fetch §5.2 "BodyInit unions" gives a string that
   type, so `fetch(u, {method: "POST", body: JSON.stringify(x)})` carries it), so it is JSON where it is an object or an
   array written in it. NULL where the type has no reader here or the text is not one of its. */
static BodyNode *body_text_node(JSContext *ctx, const char *mime, JSValueConst text, BodyEncoding *encoding) {
    BodyNode *node = NULL;
    MimeType mt;

    mime_type_init(&mt);
    if (mime && mime_type_parse(&mt, mime, strlen(mime)) && mt.type && mt.subtype) {
        const bool plain = !strcmp(mt.type, "text") && !strcmp(mt.subtype, "plain");

        /* A Protocol Buffers message as a JSON array, each member at its field's number: Google's own clients' type, which
           ends in no `+json`. */
        const bool jspb = !strcmp(mt.type, "application") && !strcmp(mt.subtype, "json+protobuf");

        if (mime_type_is_json(&mt) || plain || jspb) {
            node = body_text_json(ctx, text);
            *encoding = BODY_ENCODING_JSON;
        } else if (!strcmp(mt.type, "application") && !strcmp(mt.subtype, "x-www-form-urlencoded")) {
            node = body_text_form(ctx, text);
            *encoding = BODY_ENCODING_FORM;
        }
        if (node && plain && !body_node_container(node)) {
            body_node_free(node);
            node = NULL;
        }
    }
    mime_type_free(&mt);
    return node;
}

/* The wire format the body's type names. */
static WireFormat body_wire_format(const EndpointBody *body) {
    WireFormat format = WIRE_NONE;
    MimeType mt;

    mime_type_init(&mt);
    if (body->mime && mime_type_parse(&mt, body->mime, strlen(body->mime))) format = wire_format_of(&mt);
    mime_type_free(&mt);
    return format;
}

/* The structure a body's bytes have in the wire format its type names, NULL where it names none or they are not in it. */
static BodyNode *body_wire_node(const EndpointBody *body, BodyEncoding *encoding) {
    const WireFormat format = body_wire_format(body);

    return format == WIRE_NONE ? NULL : body_wire_read(body, format, encoding);
}

/* The body as a structure, a reference the caller frees: the producer's own, or the one its bytes or text show. NULL,
   with no encoding, for no body and for bytes the request sends whose type has no reader here. */
static BodyNode *body_structure(JSContext *ctx, const EndpointBody *body, BodyEncoding *encoding) {
    BodyNode *node;
    JSValue text;

    *encoding = BODY_ENCODING_UNSTATED;
    if (!body || (!body->node && body->len == 0 && body->kind != EPB_SHAPE)) return NULL;
    if (body->node) {
        *encoding = body->encoding;
        return body_node_ref(body->node);
    }
    if ((node = body_wire_node(body, encoding)) != NULL) return node;
    if (body->nspan > 0) {
        *encoding = BODY_ENCODING_BYTES;
        return body_bytes_node(body);
    }
    text = body->kind == EPB_SHAPE ? JS_DupValue(ctx, body->text) : JS_NewStringLen(ctx, body->bytes, body->len);
    CHECK(!JS_IsException(text), "endpoint: OOM reading a request body's text");
    node = body_text_node(ctx, body->mime, text, encoding);
    if (!node) *encoding = BODY_ENCODING_UNSTATED;
    if (!node && body->kind == EPB_SHAPE) {
        node = body_node_text(ctx, text);
        *encoding = BODY_ENCODING_TEXT;
    }
    JS_FreeValue(ctx, text);
    return node;
}

/* The names a body adds to its record's identity: an object's members, a form's entries, a message's field numbers, and the
   ranges of a buffer that unknowns were written into, where its type names no format whose fields those would be. Two bodies of one address that differ only below a member are one record. */
static void body_names(KvBuf *out, const EndpointBody *body, const BodyNode *node) {
    const char *name;
    const BodyNode *message;

    if (!node) return;
    if ((message = body_node_message_of(node)) != NULL) {
        uint32_t field, before = 0;

        /* A repeated field is one name. */
        for (int i = 0; (field = body_node_number(message, i)) != 0; before = field, i++) {
            char number[16];
            const int n = snprintf(number, sizeof number, "%u", field);

            if (field != before) kv_add(out, number, (size_t)n, "", 0, EP_BODY, 0, NULL);
        }
        return;
    }
    for (int i = 0; i < body->nspan && body_wire_format(body) == WIRE_NONE; i++) {
        char range[64];
        const int n = snprintf(range, sizeof range, "body[%zu:%zu]", body->span[i].off,
                               body->span[i].off + body->span[i].len);

        kv_add(out, range, (size_t)n, "", 0, EP_BODY, 0, NULL);
    }
    for (int i = 0; (name = body_node_name(node, i)) != NULL; i++)
        if (name[0]) kv_add(out, name, strlen(name), "", 0, EP_BODY, 0, NULL);
}

#define ENDPOINT_BODY_MADE 0x626f6479u

EndpointBody endpoint_body(const char *mime, const char *bytes, size_t len, EndpointBodyKind kind) {
    return (EndpointBody){ .mime = mime, .bytes = bytes, .len = len, .kind = kind, .text = JS_UNDEFINED,
                           .made = ENDPOINT_BODY_MADE };
}

static char *body_b64_encode(const char *bytes, size_t len) {
    const size_t cap = JS_Base64EncodedSize(len) + 1;
    char *b64 = reclaim_malloc(cap);

    CHECK(b64 != NULL, "endpoint: OOM base64-encoding a request body this engine has no reader for");
    b64[JS_Base64Encode(b64, cap, (const uint8_t *)bytes, len)] = 0;
    return b64;
}

/* The sighting's body onto the record: the first one is the record's, and a later one of the same structure adds what its
   leaves sent. Answers whether the record changed. */
static int body_store(Endpoint *e, const EndpointBody *body, BodyNode *node, BodyEncoding encoding) {
    if (e->body_node) return node && e->body_encoding == encoding && body_node_merge(e->body_node, node);
    if (e->body_b64 || !body || (!node && body->len == 0)) return 0;
    DCHECK(node || body->kind == EPB_SENT, "a body the request does not send as it stands was read as no structure, so "
                                           "its record would claim bytes nobody sends");
    if (node) {
        e->body_node = body_node_ref(node);
        e->body_encoding = encoding;
    } else {
        e->body_b64 = body_b64_encode(body->bytes, body->len);
    }
    if (body->mime) {
        e->body_mime = reclaim_strdup(body->mime);
        CHECK(e->body_mime, "endpoint: OOM recording a request body's content type");
    }
    return 1;
}

/* The domain's first observation: this endpoint's record takes the set the recording flow proved. */
static void param_set_excl(Param *p, char *const *ex, int n) {
    int i;
    DCHECK(p->nexcl == 0 && p->excl == NULL,
           "an endpoint param's exclusion set was seeded twice — the first sighting takes the set and every later "
           "one intersects it, so a second seed would discard a narrowing another path made");
    if (n <= 0) return;
    p->excl = reclaim_malloc((size_t)n * sizeof(char *));
    CHECK(p->excl, "endpoint: OOM recording what a flow proved a param is not");
    for (i = 0; i < n; i++) {
        p->excl[i] = reclaim_strdup(ex[i]);
        CHECK(p->excl[i], "endpoint: OOM copying a value a flow proved a param is not");
    }
    p->nexcl = n;
}

/* And every later one narrows it: a constraint the record still carries is one every observed path obeyed, and a
   token this flow did not exclude is one some path allowed. The set only shrinks, so a merge earns the WFQ nothing;
   the endpoint's first sighting already earned its point. */
/* Answers whether the set shrank. */
static int param_intersect_excl(Param *p, char *const *ex, int n) {
    int i, j, k = 0;
    for (i = 0; i < p->nexcl; i++) {
        int keep = 0;
        for (j = 0; j < n; j++) if (!strcmp(p->excl[i], ex[j])) { keep = 1; break; }
        if (keep) p->excl[k++] = p->excl[i];
        else free(p->excl[i]);
    }
    i = k != p->nexcl;
    p->nexcl = k;
    return i;
}

/* The interval's first observation. The strings are re-copied rather than moved because kv_free frees the KV row
   whether it was merged or seeded, and one owner per string survives a new caller. */
static void param_set_bound(ParamBound *d, const ParamBound *s) {
    DCHECK(!d->has_lo && !d->has_hi && !d->lo_txt && !d->hi_txt,
           "an endpoint param's interval was seeded twice — the first sighting takes it and every later one widens "
           "it, so a second seed would discard a bound another path had already widened");
    *d = *s;
    d->lo_txt = d->hi_txt = NULL;
    if (s->has_lo) {
        d->lo_txt = reclaim_strdup(s->lo_txt);
        CHECK(d->lo_txt, "endpoint: OOM recording a param's lower bound");
    }
    if (s->has_hi) {
        d->hi_txt = reclaim_strdup(s->hi_txt);
        CHECK(d->hi_txt, "endpoint: OOM recording a param's upper bound");
    }
}

/* And every later one widens it to the interval hull: a bound the record still carries is one every observed path
   obeyed, so the surviving lower bound is the looser of the two (none if this path had none), and likewise above.
   It is `param_intersect_excl`'s claim over an ordered domain: intersecting exclusion sets is the complement of the
   union of the two domains, and the hull is the strongest interval containing that union. On a tie the inclusive
   side wins, the mirror of concolic.c's within-a-flow rule (conjoined there, the tighter survives; hulled here, the
   looser). */
/* Answers whether the interval widened. */
static int param_widen_bound(ParamBound *d, const ParamBound *s) {
    int moved = 0;
    if (!s->has_lo) { moved |= d->has_lo; free(d->lo_txt); d->lo_txt = NULL; d->has_lo = 0; }
    else if (d->has_lo && (s->lo < d->lo || (s->lo == d->lo && s->lo_incl && !d->lo_incl))) {
        free(d->lo_txt);
        d->lo = s->lo; d->lo_incl = s->lo_incl;
        d->lo_txt = reclaim_strdup(s->lo_txt); CHECK(d->lo_txt, "endpoint: OOM widening a param's lower bound");
        moved = 1;
    }
    if (!s->has_hi) { moved |= d->has_hi; free(d->hi_txt); d->hi_txt = NULL; d->has_hi = 0; }
    else if (d->has_hi && (s->hi > d->hi || (s->hi == d->hi && s->hi_incl && !d->hi_incl))) {
        free(d->hi_txt);
        d->hi = s->hi; d->hi_incl = s->hi_incl;
        d->hi_txt = reclaim_strdup(s->hi_txt); CHECK(d->hi_txt, "endpoint: OOM widening a param's upper bound");
        moved = 1;
    }
    return moved;
}

/* The call predicates' first observation: this endpoint's record takes the set the recording flow proved. */
static void param_set_pred(Param *p, const ConcolicPred *src, int n) {
    DCHECK(p->npred == 0 && p->pred == NULL,
           "an endpoint param's call-predicate set was seeded twice — the first sighting takes the set and every "
           "later one intersects it, so a second seed would discard a narrowing another path made");
    if (n <= 0) return;
    p->pred = param_pred_copy(src, n);
    p->npred = n;
}

/* And every later one narrows it, `param_intersect_excl`'s rule over predicates: a predicate the record still
   carries is one every observed path obeyed. No hull, since there is no order: `startsWith("/api")` and
   `startsWith("/admin")` do not weaken to a common predicate, and inventing one would mean deciding what the method
   means, a recognizer inside a merge rule. */
/* Answers whether the set shrank. */
static int param_intersect_pred(Param *p, const ConcolicPred *src, int n) {
    int i, j, k = 0;
    for (i = 0; i < p->npred; i++) {
        int keep = 0;
        for (j = 0; j < n; j++) if (param_pred_same(&p->pred[i], &src[j])) { keep = 1; break; }
        if (keep) p->pred[k++] = p->pred[i];
        else concolic_pred_release(&p->pred[i]);   /* the row's strings; the array is this param's */
    }
    i = k != p->npred;
    p->npred = k;
    return i;
}

/* The loose equalities' first observation: this endpoint's record takes the set the recording flow proved. */
static void param_set_leq(Param *p, const ConcolicLooseEq *src, int n) {
    DCHECK(p->nleq == 0 && p->leq == NULL,
           "an endpoint param's loose-equality set was seeded twice — the first sighting takes the set and every "
           "later one intersects it, so a second seed would discard a narrowing another path made");
    if (n <= 0) return;
    p->leq = param_leq_copy(src, n);
    p->nleq = n;
}

/* And every later one narrows it, `param_intersect_excl`'s rule over loose equalities: a gate this flow did not
   hold is one some path reached the request without. No hull: `== 0` and `== ""` do not weaken to a common claim,
   and covering both would mean computing the union of two of §7.2.13 IsLooselyEqual ( x, y )'s holding sets,
   deciding what `==` means over an Object arm that runs the page's own ToPrimitive. */
/* Answers whether the set shrank. */
static int param_intersect_leq(Param *p, const ConcolicLooseEq *src, int n) {
    int i, j, k = 0;
    for (i = 0; i < p->nleq; i++) {
        int keep = 0;
        for (j = 0; j < n; j++) if (param_leq_same(&p->leq[i], &src[j])) { keep = 1; break; }
        if (keep) p->leq[k++] = p->leq[i];
        else concolic_looseeq_release(&p->leq[i]);   /* the row's string; the array is this param's */
    }
    i = k != p->nleq;
    p->nleq = k;
    return i;
}

static int param_add_val(Param *p, const char *v) {   /* merge a validValue (dedup, skip empty); 1 when added */
    if (!v || !v[0]) return 0;
    for (int i = 0; i < p->nvals; i++) if (!strcmp(p->vals[i], v)) return 0;
    if (p->nvals >= p->vcap) { p->vcap = p->vcap ? p->vcap * 2 : 4; p->vals = realloc(p->vals, (size_t)p->vcap * sizeof(char *)); CHECK(p->vals, "endpoint: OOM vals"); }
    p->vals[p->nvals++] = reclaim_strdup(v);
    return 1;
}

/* An endpoint's identity is (method, path, provenance, param set, operations); the same identity merges param values. A param's
   location is part of it: an `id` in the path and an `id` in the body are two different things to send. The
   provenance is part of it, which makes "forced replies are never merged into observed data" a property of this
   structure: a forced sighting cannot reach a record built from derived ones, so no value learned only because a
   gate was forced is published as one the app computes (endpoint.h has why the pending line folds and this does
   not). */
static int same_identity(Endpoint *e, const char *method, const char *path, int prov, int driven,
                         const KvBuf *kv, const Operations *ops) {
    if (e->prov != prov || e->driven != driven || strcmp(e->method, method) || strcmp(e->path, path) ||
        e->np != kv->n) return 0;
    for (int i = 0; i < kv->n; i++)
        if (e->params[i].loc != kv->e[i].loc || strcmp(e->params[i].name, kv->e[i].name)) return 0;
    if (e->ops.n != ops->n) return 0;
    for (int i = 0; i < ops->n; i++)
        if (strcmp(e->ops.op[i].member, ops->op[i].member) || strcmp(e->ops.op[i].value, ops->op[i].value)) return 0;
    return 1;
}

/* The NOVELTY_ENDPOINT identity of a sighting: `same_identity`'s fields in its order, each param as its location
   and its name. Two sightings `same_identity` merges have one identity, and endpoint_record asserts both
   directions of that, so a field added to one and not the other fires at the first sighting it separates.
   Named residual. Not covered: a path-relative address is spelled as the page wrote it, so two documents of one
   origin whose bases differ name two resources with one identity. Next diff builds: the record keyed by the
   address resolved against its realm's base URL, here and in `same_identity` at once. Absence shows as: one
   record, paid once, where documents at two paths of one origin each request a different resource. */
static NoveltyId endpoint_identity(const char *method, const char *path, int prov, int driven, const KvBuf *kv,
                                   const Operations *ops) {
    const char **f = reclaim_malloc((size_t)(4 + 2 * kv->n + 2 * ops->n) * sizeof *f);
    NoveltyId id;
    int n = 0;
    CHECK(f, "endpoint: OOM spelling an endpoint's identity");
    f[n++] = method; f[n++] = path; f[n++] = engine_provenance_token(prov); f[n++] = driven ? "driven" : "undriven";
    for (int i = 0; i < kv->n; i++) {
        CHECK(kv->e[i].loc == EP_QUERY || kv->e[i].loc == EP_PATH || kv->e[i].loc == EP_BODY,
              "endpoint: a param carries a location ep_loc_name has no row for");
        f[n++] = ep_loc_name[kv->e[i].loc];
        f[n++] = kv->e[i].name;
    }
    for (int i = 0; i < ops->n; i++) { f[n++] = ops->op[i].member; f[n++] = ops->op[i].value; }
    id = novelty_id(NOVELTY_ENDPOINT, f, n);
    free(f);
    return id;
}

/* Files the NOVELTY_HEADER identity of each header `e` gained from index `from` on, a header name on the
   record's own identity, and answers whether any of them is novel. */
static int endpoint_note_headers(const Endpoint *e, int from) {
    char eid[33];
    int novel = 0;
    snprintf(eid, sizeof eid, "%016llx%016llx", (unsigned long long)e->id.hi, (unsigned long long)e->id.lo);
    for (int j = from; j < e->nh; j++) {
        const char *f[2] = { eid, e->hdrs[j].name };
        novel |= novelty_note(NOVELTY_HEADER, novelty_id(NOVELTY_HEADER, f, 2));
    }
    return novel;
}

/* The address's path, re-spelled by path_scan, and its path and query params into `kvb`: the one speller of a
   request's address for the record and for a verification's observation. Returns the path, owned, the display
   spelling into `*disp_out` (owned) when it is non-NULL, and the path's spans into `spans` when it is. */
static char *address_scan(JSContext *ctx, JSValueConst url, KvBuf *kvb, char **disp_out, EpSpans *spans) {
    /* The spelling's own `/`, `?` and `&` are the page's bytes only: a hole this engine spelled (an operator, a
       joint's separator, a member path) is one unknown and no syntax, so the split reads the hole mask. Every byte
       of a concrete address is the page's, so its mask is all page. */
    const AddressSpelling at = address_spelling(ctx, url);
    unsigned char *dhm = at.mask;
    char *disp = at.text;
    char *ex = url_example(ctx, url);
    const char *dq = disp;
    while (*dq && !(*dq == '?' && kv_is_page(disp, dhm, dq))) dq++;
    char *shape_path = reclaim_strndup(disp, (size_t)(dq - disp));
    /* URL §4.4 "URL parsing" path state ends the path at the first U+003F (?). Where the shape has a page `?`, the
       example's path is cut at its own first one. Where it has none, every `?` of the example is a byte some hole
       computed, so the example is aligned whole and the hole standing over that `?` carries the query after it.
       Named residual. Not covered: a hole ahead of a page `?` whose value holds a `?` is read as ending at it.
       Next diff: the example's cut taken from the aligned run of that hole rather than from its first `?`. How
       its absence shows: a path param whose example stops at a `?` its computed value carries on past. */
    char *expath = !ex ? NULL : *dq ? url_path_of(ex) : reclaim_strdup(ex);
    CHECK(dhm && shape_path && (!ex || expath), "endpoint: OOM copying an address's path half");
    char *path = path_scan(kvb, shape_path, dhm, expath, &at, spans);
    { const char *eq = ex ? strchr(ex, '?') : NULL;
      if (*dq && dq[1])
          kv_pairs(kvb, dq + 1, dhm ? dhm + (dq + 1 - disp) : NULL, (eq && eq[1]) ? eq + 1 : NULL, EP_QUERY, &at,
                   (size_t)(dq + 1 - disp)); }
    if (disp_out) *disp_out = disp;
    else free(disp);
    free(dhm); free(ex); free(expath); free(shape_path);
    return path;
}

/* Whether an address requests the document's own origin (address_destination). */
typedef enum { EPDST_NONE = 0, EPDST_SAME_ORIGIN, EPDST_CROSS_ORIGIN, EPDST_UNKNOWN } EpDest;
static const char *const ep_dest_token[] = { NULL, "same-origin", "cross-origin", "unknown" };

/* One spelling of record `ep`'s address, `text`: what it was recorded under or, of a concrete one, the URL its request is
   sent to. It is the string the host is handed and hands back with the reply (endpoint_mark_asset), which no scan can
   map to the record's `path`, because the scan reads the shape's hole mask and the string has none. For a concrete
   address asked with no body, `base` is the document base it was read against, and `dest` its EpDest and `example` request_example's of it: an ask of the
   same bytes against the same base, at the record's grades, is the record's again (endpoint_asked_again). Both strings
   owned; `base` NULL for every other spelling. */
typedef struct { int ep; char *text, *base; int dest; uint64_t example; } Spelt;
PAGED_DEFINE(SpeltRows, Spelt)
static SpeltRows g_spelt = { PAGED_INIT(Spelt, reclaim_calloc) };

static Spelt *spelt_at(int i) { return SpeltRows_at(&g_spelt, (size_t)i - 1); }

static void endpoint_spelt_add(int ep, const char *text, const char *base, int dest, uint64_t example) {
    const uint64_t h = two_text_hash(g_eps[ep].method, text);
    Spelt *x;
    int n;

    for (int i = hash_index_first(&g_spelt_index, h); i; i = hash_index_next(&g_spelt_index, i)) {
        x = spelt_at(i);
        if (x->ep == ep && !strcmp(x->text, text) && (!base || (x->base && !strcmp(x->base, base)))) return;
    }
    n = hash_index_add(&g_spelt_index, h);
    CHECK(SpeltRows_grow(&g_spelt, (size_t)n), "endpoint: OOM filing an address's spelling");
    x = spelt_at(n);
    *x = (Spelt){ ep, reclaim_strdup(text), base ? reclaim_strdup(base) : NULL, dest, example };
    CHECK(x->text && (!base || x->base), "endpoint: OOM filing an address's spelling");
}

/* The record an ask of the concrete address `text` with no body was recorded on before, at the same grades and against
   the same document base, which every fact read off the address follows from; NULL for none. */
static const Spelt *endpoint_asked_again(const char *method, const char *text, const char *base, int prov, int driven) {
    const uint64_t h = two_text_hash(method, text);

    for (int i = hash_index_first(&g_spelt_index, h); i; i = hash_index_next(&g_spelt_index, i)) {
        const Spelt *x = spelt_at(i);
        const Endpoint *e = &g_eps[x->ep];

        if (x->base && e->prov == prov && e->driven == driven && !strcmp(x->text, text) && !strcmp(x->base, base) &&
            !strcmp(e->method, method))
            return x;
    }
    return NULL;
}

/* The URL a concrete address `disp` requests, parsed against the document base and serialized with no fragment (URL §4.4
   URL parsing, §4.5 URL serializing), owned; NULL where it is no URL. `*dest` is its destination (address_destination),
   where `dest` is not NULL. */
static char *request_address(JSContext *ctx, const char *disp, int *dest) {
    const char *b = document_base_url(ctx);
    UrlRecord base, u;
    char *out = NULL;

    url_record_init(&base);
    url_record_init(&u);
    CHECKF(b && url_parse(&base, b, strlen(b), NULL),
           "endpoint: the API base URL `%s` does not parse — HTML §2.4.1 makes it a URL record", b ? b : "");
    if (dest) *dest = EPDST_UNKNOWN;
    if (url_parse(&u, disp, strlen(disp), &base)) {
        out = url_serialize(&u, /*exclude_fragment*/ true);
        CHECK(out, "endpoint: OOM serializing a request's address");
        if (dest) *dest = origin_same_as_url(origin_agent(), &u) ? EPDST_SAME_ORIGIN : EPDST_CROSS_ORIGIN;
    }
    url_record_free(&u);
    url_record_free(&base);
    return out;
}

/* Files the document of the realm a sighting was asked in on `e`; whether it is a further one. */
static int endpoint_document_add(JSContext *ctx, Endpoint *e) {
    const uint32_t doc = document_environment_doc(ctx);

    for (int i = 0; i < e->ndocs; i++) if (e->docs[i] == doc) return 0;
    e->docs = reclaim_realloc(e->docs, (size_t)(e->ndocs + 1) * sizeof *e->docs);
    CHECK(e->docs, "endpoint: OOM filing the document a request was asked by");
    e->docs[e->ndocs++] = doc;
    return 1;
}

typedef struct { const char *want; int hit; } RootHas;

static void root_has_visit(void *ud, const char *p, size_t n) {
    RootHas *h = ud;

    h->hit |= strlen(h->want) == n && !strncmp(h->want, p, n);
}

/* Does `root` (a piece's delivery root, NULL for bytes) name `want` among its declared members? */
static int root_names(const char *root, const char *want) {
    RootHas h = { want, 0 };

    if (!root) return 0;
    concolic_root_declared_each(root, root_has_visit, &h);
    return h.hit;
}

/* Is the piece `w` names (the address, a header, the body or one of its spans) rooted, in the verification run's
   own provenance, in the root the value was delivered at? The run delivers the source as itself with the value
   as its example (concolic.c's cand_verifying), so whatever transform the page applies on the way is re-run on
   that example and the piece keeps the source's root, which is the request observed carrying the attacker-rooted
   part. */
static int verify_piece_rooted(const Witness *w, const char *addr_root, const EndpointHeader *hdrs, int nhdrs,
                               const EndpointBody *body) {
    DCHECK(w->vroot != NULL, "a piece verification names no root");
    switch (w->vpiece) {
    case WIT_VPIECE_ADDRESS:
        return root_names(addr_root, w->vroot);
    case WIT_VPIECE_HEADER:
        DCHECK(w->vheader != NULL, "a header verification names no header");
        for (int i = 0; i < nhdrs; i++)
            if (!strcmp(hdrs[i].name, w->vheader) && root_names(hdrs[i].root, w->vroot)) return 1;
        return 0;
    case WIT_VPIECE_BODY:
        if (!body) return 0;
        if (root_names(concolic_is(body->text) ? concolic_root_c(body->text) : NULL, w->vroot)) return 1;
        for (int k = 0; k < body->nspan; k++)
            if (root_names(body->span[k].root, w->vroot)) return 1;
        return 0;
    case WIT_VPIECE_PATH:
        break;
    }
    DFAIL("a piece verification was asked of a witness whose piece is the path, or of no piece");
    return 0;
}

/* The verification `key` (an alias) whose run is `of`'s, which verified it: every witness filed under `key` is
   raised, and `key` records `of`'s proof. `key`'s witnesses observe the piece `of`'s do (it is part of the identity
   the alias was taken on), so the one run's observation answers both. Nothing where `of` is not verified or `key`
   already is. */
void endpoint_verify_alias(const char *key, const char *of) {
    const Verified *o = verified_of(of);
    char *vm, *vp, *vc;
    int at;
    Verified *v;

    if (!o || verified_key(key)) return;
    at = (int)(o - g_verified);
    witness_verify_key_split(key, &vm, &vp, &vc);
    for (int i = endpoint_of_path(vm, vp, -1); i >= 0; i = endpoint_of_path(vm, vp, i)) {
        for (int j = 0; j < g_eps[i].nwit; j++)
            if (g_eps[i].wit[j].vcanon && !strcmp(g_eps[i].wit[j].vcanon, vc) &&
                g_eps[i].wit[j].verify != WIT_VERIFY_VERIFIED) {
                g_eps[i].wit[j].verify = WIT_VERIFY_VERIFIED;
                g_eps[i].wit[j].proof = g_verified_n + 1;   /* `key`'s, recorded below */
                endpoint_witness_touch(i, j);
                endpoint_touch(i);   /* whose part of an attacker rests on it (endpoint_part_proven) */
            }
    }
    if (g_verified_n >= g_verified_cap) {
        int nc = g_verified_cap ? g_verified_cap * 2 : 8;
        Verified *nv = realloc(g_verified, (size_t)nc * sizeof *nv);

        CHECK(nv, "endpoint: OOM recording a verified witness");
        g_verified = nv; g_verified_cap = nc;
    }
    o = &g_verified[at];
    v = &g_verified[g_verified_n++];
    hash_index_add(&g_verified_index, hash_mix_text(HASH_SEED, key));
    *v = (Verified){ .key = reclaim_strdup(key), .recipe_len = o->recipe_len, .refused = o->refused };
    memcpy(v->digest, o->digest, sizeof v->digest);
    if (o->attack) v->attack = reclaim_strdup(o->attack);
    if (o->recipe) {
        v->recipe = reclaim_malloc(o->recipe_len + 1);
        if (v->recipe) { memcpy(v->recipe, o->recipe, o->recipe_len); v->recipe[o->recipe_len] = 0; }
    }
    CHECK(v->key && (!o->attack || v->attack) && (!o->recipe || v->recipe),
          "endpoint: OOM recording an aliased verification");
    free(vm); free(vp); free(vc);
}

static void verify_alias_visit(void *ud, const char *alias) { endpoint_verify_alias(alias, ud); }

/* A witness verification's own observation, made at its request (endpoint_record's suppressed arm). The run
   assumed nothing of its own: no assumed decision, and no pin on an arm no example confirmed (an arm the
   observed state holds is no assumption; the delivery itself marks the path pinned, so the path bit is not the
   question). A request made before the candidate was delivered is the page's own, whatever its address. A witness
   the run then reaches is raised to verified when the run reached its method and path, and, for a marked piece,
   when that piece of this request is rooted in the delivered root: another request of the run rooted in the same
   delivery is not the witnessed one. The key is kept for one filed later. */
static void endpoint_verify_observe(JSContext *ctx, const char *key, const char *method, JSValueConst url,
                                    const EndpointHeader *hdrs, int nhdrs, const EndpointBody *body) {
    char *vm, *vp, *vc, *path;
    KvBuf kvb = { 0 };
    Witness own;
    int clean, raised = 0, proof;

    if (!concolic_candidate_delivered()) return;
    witness_verify_key_split(key, &vm, &vp, &vc);
    if (strcmp(vm, method)) { free(vm); free(vp); free(vc); return; }
    path = address_scan(ctx, url, &kvb, NULL, NULL);
    kv_free(&kvb);
    own = witness_now();
    DCHECK(own.asked, "a witness verification observed a request with no flow standing");
    clean = 1;
    {
        int n;
        const WitEntry **x = wit_set_sorted(own.set, &n);

        CHECK(x || !n, "endpoint: OOM listing a verification's witness");
        for (int i = 0; i < n; i++) clean &= x[i]->what == WIT_PIN && !x[i]->assumed;
        free(x);
    }
    {
        const Verified *held = verified_of(key);

        proof = held ? (int)(held - g_verified) + 1 : g_verified_n + 1;   /* recorded below where it is not held */
    }
    for (int i = clean ? endpoint_of_path(vm, vp, -1) : -1; i >= 0; i = endpoint_of_path(vm, vp, i)) {
        for (int j = 0; j < g_eps[i].nwit; j++) {
            Witness *w = &g_eps[i].wit[j];

            if (!w->vcanon || strcmp(w->vcanon, vc)) continue;
            if (strcmp(path, vp) ||
                (w->vpiece != WIT_VPIECE_PATH && !verify_piece_rooted(w, concolic_root_c(url), hdrs, nhdrs, body)))
                continue;
            if (w->verify != WIT_VERIFY_VERIFIED) { endpoint_witness_touch(i, j); endpoint_touch(i); }
            w->verify = WIT_VERIFY_VERIFIED;
            w->proof = proof;
            raised = 1;
        }
    }
    if (raised && !verified_key(key)) {
        Verified *v;
        char *const *gsrc, *const *gval, *const *ghead;
        int ngate = witness_verify_gates(key, &gsrc, &gval, &ghead), no_act, unsolved;
        char *refused, *dl, *acts = act_list_json(flow_running(), &no_act, &unsolved, &refused, &dl);

        free(acts); free(refused); free(dl);

        if (g_verified_n >= g_verified_cap) {
            int nc = g_verified_cap ? g_verified_cap * 2 : 8;
            Verified *nv = realloc(g_verified, (size_t)nc * sizeof *nv);
            CHECK(nv, "endpoint: OOM recording a verified witness");
            g_verified = nv; g_verified_cap = nc;
        }
        v = &g_verified[g_verified_n++];
        hash_index_add(&g_verified_index, hash_mix_text(HASH_SEED, key));
        *v = (Verified){ .key = reclaim_strdup(key) };
        v->refused = no_act ? "the run that verified it called a member no person's act calls"
                   : unsolved ? "the run that verified it handed a message data it did not deliver" : NULL;
        if (!v->refused) {
            int n = 0;
            AttackMissing *missing = attack_missing(ctx, flow_running(), flow_running()->cand_src, &n);

            if (n) v->refused = "the run that verified it rests on something no attacker does";
            attack_missing_free(missing, n);
        }
        if (!v->refused) {
            v->attack = attack_json(ctx, flow_running(), NULL);
            v->recipe = solve_record_recipe(ctx, witness_verify_head(key), gsrc, gval, ngate, &v->recipe_len,
                                            v->digest);
        }
        CHECK(v->key && (v->refused || (v->attack && v->recipe)), "endpoint: OOM recording a verified witness");
    }
    if (verified_key(key)) {
        witness_verify_aliases_each(key, verify_alias_visit, (void *)key);
        witness_verify_observed(key);
    }
    witness_free(&own);
    free(path); free(vm); free(vp); free(vc);
}

/* Does this door's request leave from code the running flow ran, through engine.c's park, so that the flow
   standing here is the one that sent it? An import()'s load parks in the call's own job, at the call's path
   (JS_RunningCallPathHash). Navigations (a form submission included) leave through the navigate algorithm, a
   batch part never leaves on its own, a history state asks for nothing, and the remaining doors record off a park or a
   reply. */
static int door_sends_request(int door) {
    switch ((EndpointDoor)door) {
    case EPD_SCRIPT_ELEMENT: case EPD_LINK_ELEMENT: case EPD_IMAGE_ELEMENT: case EPD_IMAGE_INPUT:
    case EPD_FETCH: case EPD_XHR: case EPD_BEACON: case EPD_PING: case EPD_WEBSOCKET: case EPD_EVENT_SOURCE:
    case EPD_MODULE_IMPORT:
        return 1;
    case EPD_DOCUMENT_SCRIPT: case EPD_INJECTED_SCRIPT: case EPD_FORM_SUBMIT:
    case EPD_NAVIGATION: case EPD_HISTORY_STATE: case EPD_DOWNLOAD: case EPD_BATCH_PART: case EPD_REPLY_CHUNK:
        return 0;
    case EPD_UNSTATED: case EPD_COUNT:
        break;
    }
    DFAIL("a door outside ENDPOINT_DOORS was asked whether its request leaves through the park");
    return 0;
}

/* Can the attacker's bytes in `url` (a concolic address) pick its host? Two facts, both computed: URL §4.4 URL
   parsing of the page's own bytes leaves the host open (url_unknown_host_open, against the document base), and
   Fetch's same-origin test over the request's current URL parsed from it (fetch_main_same_origin_unknown, the
   test the reply is decided by) is not true on this path: a page-side origin check over the same URL record is that predicate,
   and this flow's decision of it is read back. */
static int address_host_open(JSContext *ctx, JSValueConst url) {
    const char *b = document_base_url(ctx);
    UrlRecord base;
    int r;

    url_record_init(&base);
    CHECKF(b && url_parse(&base, b, strlen(b), NULL),
           "endpoint: the document base URL `%s` does not parse — HTML §2.4.1 makes it a URL record", b ? b : "");
    url_record_free(&base);
    r = url_unknown_host_open(ctx, url, b);
    if (r) {
        JSValue current = fetch_request_current_url_unknown(ctx, url, JS_UNDEFINED);
        JSValue same = fetch_main_same_origin_unknown(ctx, current);
        int t;

        JS_FreeValue(ctx, current);

        if (JS_IsBool(same)) {
            t = JS_ToBool(ctx, same);
        } else {
            t = concolic_value_truth(concolic_branch_ident_c(same));
            if (t >= 0 && concolic_branch_neg(same)) t = !t;
        }
        r = t != 1;
        JS_FreeValue(ctx, same);
    }
    return r;
}

static int endpoint_marked(const Endpoint *e) {
    return e->atk_addr_root != NULL || e->natk_body > 0 || e->natk_hdrs > 0;
}

/* A marking piece's root, copied, unless the record already holds one for it. */
static void endpoint_mark_piece(char **slot, const char *root) {
    if (!root || *slot) return;
    *slot = reclaim_strdup(root);
    CHECK(*slot, "endpoint: OOM copying the root that marks a record security-relevant");
}

/* Mark `e` security-relevant with a marking sighting's roots (`addr` NULL for an address no attacker source roots,
   `body` its `nbody` distinct body roots), and whether its path needed a victim act (see the struct). The address
   and each header keep their first sighting's root, the body gains every root it lacks, and every sighting
   lowers `atk_victim_act`. Roots are copied: the caller's address root may move to `addr_root` on the same
   call. Answers whether the mark changed. */
static int endpoint_mark_attacker_rooted(Endpoint *e, const char *addr, const EndpointHeader *hdrs, int nhdrs,
                                         const unsigned char *hdr_atk, const char *const *body, int nbody,
                                         int victim_act) {
    int was = endpoint_marked(e), i, j;
    const int had_addr = e->atk_addr_root != NULL, had_body = e->natk_body, had_hdrs = e->natk_hdrs;
    const int had_act = e->atk_victim_act;

    DCHECK(victim_act == 0 || victim_act == 1, "a marking sighting's victim-act fact is not a bit");
    endpoint_mark_piece(&e->atk_addr_root, addr);
    for (i = 0; i < nbody; i++) {
        DCHECK(body[i] != NULL, "a body piece was marked attacker-rooted with no root");
        for (j = 0; j < e->natk_body && strcmp(e->atk_body_roots[j], body[i]); j++) {}
        if (j < e->natk_body) continue;
        e->atk_body_roots = realloc(e->atk_body_roots, (size_t)(e->natk_body + 1) * sizeof *e->atk_body_roots);
        CHECK(e->atk_body_roots, "endpoint: OOM growing a record's attacker-rooted body pieces");
        e->atk_body_roots[e->natk_body] = reclaim_strdup(body[i]);
        CHECK(e->atk_body_roots[e->natk_body], "endpoint: OOM copying an attacker-rooted body piece");
        e->natk_body++;
    }
    for (i = 0; i < nhdrs; i++) {
        if (!hdr_atk[i]) continue;
        DCHECK(hdrs[i].root != NULL, "a header was marked attacker-rooted with no root");
        for (j = 0; j < e->natk_hdrs && !header_name_match(e->atk_hdrs[j].name, hdrs[i].name); j++) {}
        if (j < e->natk_hdrs) continue;
        e->atk_hdrs = realloc(e->atk_hdrs, (size_t)(e->natk_hdrs + 1) * sizeof *e->atk_hdrs);
        CHECK(e->atk_hdrs, "endpoint: OOM growing a record's attacker-rooted headers");
        e->atk_hdrs[e->natk_hdrs].name = reclaim_strdup(hdrs[i].name);
        e->atk_hdrs[e->natk_hdrs].root = reclaim_strdup(hdrs[i].root);
        CHECK(e->atk_hdrs[e->natk_hdrs].name && e->atk_hdrs[e->natk_hdrs].root,
              "endpoint: OOM copying an attacker-rooted header");
        e->natk_hdrs++;
    }
    DCHECK(endpoint_marked(e), "a sighting marked a record and no piece of it carried a root");
    e->atk_victim_act = was ? (e->atk_victim_act & victim_act) : victim_act;
    return !was || had_addr != (e->atk_addr_root != NULL) || had_body != e->natk_body || had_hdrs != e->natk_hdrs ||
           had_act != e->atk_victim_act;
}

/* A sighting's facts beside the mark (see the struct). */
/* One sighting's assumption set: its facts' numbers in the assumption log, sorted and distinct, and the number the rows
   state it under. */
typedef struct EpAssumeSet { int *e; int n, stated; } EpAssumeSet;
/* One attacker source's minimal input class (concolic.h's ConcolicInputClass); `src` owned. */
typedef struct EpInput { char *src; int cls; } EpInput;
/* `delivery` is a marking sighting's `{victimAct, sources}` as owned JSON, NULL for one that marks nothing. `in`
   is an asked sighting's input classes, sorted by source: every source rooting a marking piece and every
   attacker source its path constrained. `priced` is its path's assumption set in the log (flow_priced_log). */
/* `reached` is whether an attacker reaches the sighting's path (the mark's rule) and `acted` whether a person's act stands on
   it. */
typedef struct { int creds, dest, common, asked, reached, acted; char *delivery; int priced; EpInput *in; int nin; } EpSight;

static void assume_set_free(EpAssumeSet *a) {
    free(a->e);
    *a = (EpAssumeSet){ 0 };
}

static int fact_number_cmp(const void *x, const void *y) {
    return (*(const int *)x > *(const int *)y) - (*(const int *)x < *(const int *)y);
}

/* The facts of set `log` of the assumption log, whose chain holds one more than once where a path assumed it twice. */
static EpAssumeSet assume_set_of(int log) {
    EpAssumeSet a = { NULL, 0, 0 };
    int n = 0, w = 0;

    for (int at = log; at; at = assumption_log_set(at).from) n++;
    if (!n) return a;
    a.e = reclaim_malloc((size_t)n * sizeof *a.e);
    CHECK(a.e, "endpoint: OOM reading a sighting's assumptions");
    for (int at = log, i = 0; at; at = assumption_log_set(at).from) a.e[i++] = assumption_log_set(at).fact;
    qsort(a.e, (size_t)n, sizeof *a.e, fact_number_cmp);
    for (int i = 0; i < n; i++)
        if (!w || a.e[w - 1] != a.e[i]) a.e[w++] = a.e[i];
    a.n = w;
    return a;
}

/* Is sorted `a` a subset of sorted `b`? */
static int assume_set_within(const EpAssumeSet *a, const EpAssumeSet *b) {
    int i = 0, j = 0;

    while (i < a->n && j < b->n) {
        if (a->e[i] == b->e[j]) i++;
        else if (a->e[i] < b->e[j]) return 0;
        j++;
    }
    return i == a->n;
}

/* The assumption sets each record has weighed, by record and set: a set that extends one adds nothing to the record. */
typedef struct { int ep, set; } Weighed;
PAGED_DEFINE(WeighedRows, Weighed)
static WeighedRows g_weighed = { PAGED_INIT(Weighed, reclaim_calloc) };
static HashIndex g_weighed_index = HASH_INDEX_INIT;

static uint64_t weighed_hash(Weighed w) { return hash_mix(HASH_SEED, &w, sizeof w); }
static int assume_weighed(Weighed w) {
    for (int i = hash_index_first(&g_weighed_index, weighed_hash(w)); i; i = hash_index_next(&g_weighed_index, i)) {
        const Weighed *x = WeighedRows_at(&g_weighed, (size_t)i - 1);

        if (x->ep == w.ep && x->set == w.set) return 1;
    }
    return 0;
}

/* Merges the assumption set `log` of an asked sighting into record `ep`'s minimal sets (see the struct); answers whether
   they changed. The chain is walked down to the first set the record weighed, so a path pays for what it assumed since
   its last sighting here. */
static int endpoint_assumes_merge(int ep, int log) {
    Endpoint *e = &g_eps[ep];
    EpAssumeSet as;
    int k, w, n;

    if (e->nasm == 1 && e->asets[0].n == 0) return 0;   /* a path that assumed nothing got here */
    for (int at = log; ; at = assumption_log_set(at).from) {
        if (assume_weighed((Weighed){ ep, at })) return 0;
        if (!at) break;
    }
    n = hash_index_add(&g_weighed_index, weighed_hash((Weighed){ ep, log }));
    CHECK(WeighedRows_grow(&g_weighed, (size_t)n), "endpoint: OOM weighing a sighting's assumptions");
    *WeighedRows_at(&g_weighed, (size_t)n - 1) = (Weighed){ ep, log };
    as = assume_set_of(log);
    for (k = 0; k < e->nasm; k++)
        if (assume_set_within(&e->asets[k], &as)) { assume_set_free(&as); return 0; }
    for (k = 0, w = 0; k < e->nasm; k++) {
        if (assume_set_within(&as, &e->asets[k])) { assume_set_free(&e->asets[k]); continue; }
        e->asets[w++] = e->asets[k];
    }
    as.stated = assumption_log_state(log);
    e->asets = realloc(e->asets, (size_t)(w + 1) * sizeof *e->asets);
    CHECK(e->asets, "endpoint: OOM merging a sighting's assumptions");
    e->asets[w] = as;
    e->nasm = w + 1;
    return 1;
}

/* The origin `url` requests from, against the request's origin (Fetch §4.1 Main fetch's same-origin test is over
   the request's current URL and its origin, the client's: HTML §8.1.3.2 Environment settings objects' origin,
   which for a document is the document's and for a worker its global's, both this agent's one origin,
   origin_agent). This is a concolic address's, whose origin is as the run determined it (address_origin) and whose
   serialization is compared as fetch_main_same_origin_unknown compares it; request_address states a concrete one's.
   An opaque origin is same origin with nothing.
   Named residual. Not covered: same site, which needs the registrable domain of both hosts, so a sibling
   subdomain of the app reads `cross-origin`. Next diff builds: a `same-site` member read through
   core/url/registrable_domain.h. Absence shows as: an app's own API subdomain sorting with third parties. */
static int address_destination(JSContext *ctx, JSValueConst url) {
    const Origin *self = origin_agent();
    char *o = address_origin(ctx, url);
    int dest = EPDST_UNKNOWN;

    if (o) dest = !origin_is_opaque(self) && !strcmp(o, origin_serialized(self)) ? EPDST_SAME_ORIGIN
                                                                                   : EPDST_CROSS_ORIGIN;
    free(o);
    return dest;
}

/* One declared source of a marking sighting: its delivery as concolic_source_delivery declares it (the engine's
   own source vocabulary) and, for a message, the routes this document's policies leave the attacker page
   (document_message_routes, the answer solve.c's `messageRoutes` states). */
typedef struct { JSContext *ctx; int all_address; JsonBuf out; int nout; char **seen; int nseen; } SightSources;
static void sight_source_put(SightSources *st, const char *src, const char *kind, char prefix) {
    for (int i = 0; i < st->nseen; i++)   /* one source rooting two pieces is one source */
        if (!strcmp(st->seen[i], src)) return;
    {
        char **g = realloc(st->seen, (size_t)(st->nseen + 1) * sizeof *g);
        CHECK(g, "endpoint: OOM reading a sighting's source");
        st->seen = g;
        st->seen[st->nseen] = reclaim_strdup(src);
        CHECK(st->seen[st->nseen], "endpoint: OOM reading a sighting's source");
        st->nseen++;
    }
    DCHECK(kind != NULL, "a declared delivery answered no mechanism token");
    if (strcmp(kind, "address")) st->all_address = 0;
    if (st->nout++) json_buf_raw(&st->out, ",");
    json_buf_raw(&st->out, "{"); json_buf_key(&st->out, "source"); json_buf_str(&st->out, src);
    json_buf_raw(&st->out, ","); json_buf_key(&st->out, "delivery"); json_buf_str(&st->out, kind);
    json_buf_raw(&st->out, ","); json_buf_key(&st->out, "deliveryPrefix");
    if (prefix) { char pfx[2] = { prefix, 0 }; json_buf_str(&st->out, pfx); }
    else json_buf_raw(&st->out, "null");
    if (!strcmp(kind, SIGHT_MESSAGE)) {
        bool frame, opener;
        attacker_window_routes(st->ctx, &frame, &opener);
        json_buf_raw(&st->out, ","); json_buf_key(&st->out, "messageRoutes"); json_buf_raw(&st->out, "[");
        if (frame) json_buf_str(&st->out, "frame");
        if (opener) { if (frame) json_buf_raw(&st->out, ","); json_buf_str(&st->out, "opener"); }
        json_buf_raw(&st->out, "]");
    }
    json_buf_raw(&st->out, "}");
}

static void sight_source_visit(void *ud, const char *p, size_t n) {
    const char *kind = NULL;
    char prefix = 0, *m = malloc(n + 1);

    CHECK(m, "endpoint: OOM reading a sighting's source");
    memcpy(m, p, n); m[n] = 0;
    if (concolic_source_delivery(m, &kind, &prefix)) sight_source_put(ud, m, kind, prefix);   /* else a precondition or principal */
    free(m);
}

/* Whether an act of the person's stands on `f`'s path: one modelled for the victim, or one the person performed. */
static int sight_acted(const Flow *f) { return flow_path_victim_act(f) || person_gestures_acted(&f->gestures); }

static void sight_sources_begin(SightSources *st, int victim_act) {
    json_buf_raw(&st->out, "{"); json_buf_key(&st->out, "victimAct"); json_buf_raw(&st->out, victim_act ? "true" : "false");
    json_buf_raw(&st->out, ","); json_buf_key(&st->out, "sources"); json_buf_raw(&st->out, "[");
}

static void sight_need_visit(void *ud, const char *src) { sight_source_visit(ud, src, strlen(src)); }

/* Whether member `k` of `f`'s chain, one it has called, is a message the attacker's page posts. */
static int sight_posted(const Flow *f, int k) {
    return f->orphan_acts[k] && strstr(f->orphan_acts[k], "\"kind\":\"message\"") != NULL;
}

/* Whether `f`'s path needs anything of an attacker but that the page is open as this run opened it: a message among its acts,
   or a value of a source, for an arm the run's own value did not take (concolic_needs_each). */
static int sight_needs(const Flow *f) {
    for (int k = 0, n = flow_drives_called(f); k < n; k++)
        if (sight_posted(f, k)) return 1;
    return concolic_needs_each(NULL, NULL) > 0;
}

/* What it needs, as one of the record's `triggers`. Owned. */
static char *endpoint_sight_trigger(JSContext *ctx, const Flow *f, int acted) {
    SightSources st = { ctx, 1, { 0 }, 0, NULL, 0 };
    char *out;

    sight_sources_begin(&st, acted);
    for (int k = 0, n = flow_drives_called(f); k < n; k++) {
        char data[96], origin[96];

        if (!sight_posted(f, k)) continue;
        engine_orphan_message_sources(f, k, data, origin, sizeof data);
        sight_source_put(&st, data, SIGHT_MESSAGE, 0);
    }
    concolic_needs_each(sight_need_visit, &st);
    json_buf_raw(&st.out, "]}");
    out = json_buf_take(&st.out);
    CHECK(out, "endpoint: OOM spelling what a sighting needs of an attacker");
    for (int i = 0; i < st.nseen; i++) free(st.seen[i]);
    free(st.seen);
    DCHECK(st.nout > 0, "a path that needs something of an attacker names no source of it");
    return out;
}

static void sight_input_add(EpSight *sg, const char *src, int cls) {
    EpInput *g;

    for (int i = 0; i < sg->nin; i++)
        if (!strcmp(sg->in[i].src, src)) return;
    g = realloc(sg->in, (size_t)(sg->nin + 1) * sizeof *g);
    CHECK(g, "endpoint: OOM recording a sighting's input classes");
    sg->in = g;
    sg->in[sg->nin].src = reclaim_strdup(src);
    CHECK(sg->in[sg->nin].src, "endpoint: OOM recording a sighting's input classes");
    sg->in[sg->nin++].cls = cls;
}
static void sight_input_visit(void *ud, const char *src, ConcolicInputClass cls) { sight_input_add(ud, src, cls); }
static int sight_input_cmp(const void *x, const void *y) {
    return strcmp(((const EpInput *)x)->src, ((const EpInput *)y)->src);
}

/* Reads one sighting's facts at the act: the producer's credentials mode, the address's destination `dest`, where the sighting
   marks the record (the `n` roots `roots` of the pieces that mark it) its delivery (their declared sources and
   whether a victim act stands on its path, flow_path_victim_act), and the priced decisions of the flow that
   composed it where one did (`asked`: a flow stands and the door is not off a park, the mark's own condition). */
static void endpoint_sight_now(JSContext *ctx, EpSight *sg, int dest, const char *const *roots, int n,
                               int creds, int asked) {
    memset(sg, 0, sizeof *sg);
    sg->creds = creds;
    sg->dest = dest;
    if (n > 0) {
        SightSources st = { ctx, 1, { 0 }, 0, NULL, 0 };
        sight_sources_begin(&st, asked && sight_acted(flow_running()));
        for (int r = 0; r < n; r++) concolic_root_declared_each(roots[r], sight_source_visit, &st);
        json_buf_raw(&st.out, "]}");
        DCHECK(st.nout > 0, "a marking sighting's roots have no declared delivery — the mark asks "
                            "concolic_root_attackers_any of each piece's root");
        for (int i = 0; i < st.nseen; i++) {
            if (asked) sight_input_add(sg, st.seen[i], (int)concolic_input_class(st.seen[i]));
            free(st.seen[i]);
        }
        free(st.seen);
        sg->common = st.all_address;
        sg->delivery = json_buf_take(&st.out);
        CHECK(sg->delivery, "endpoint: OOM spelling a marking sighting's delivery");
    }
    sg->asked = asked;
    if (asked) {
        concolic_input_constrained_each(sight_input_visit, sg);
        if (sg->nin > 1) qsort(sg->in, (size_t)sg->nin, sizeof *sg->in, sight_input_cmp);
    }
    if (asked) sg->priced = flow_priced_log(flow_running());
}

/* Merges an asked sighting's input classes into the record (see the struct); takes them. Answers whether the
   record's classes changed. */
static int endpoint_input_merge(Endpoint *e, EpSight *sg) {
    int changed = 0, i = 0, j = 0, n = 0;
    EpInput *out = (e->ninp + sg->nin) ? malloc((size_t)(e->ninp + sg->nin) * sizeof *out) : NULL;

    CHECK(!(e->ninp + sg->nin) || out, "endpoint: OOM merging a sighting's input classes");
    while (i < e->ninp || j < sg->nin) {
        int c = i == e->ninp ? 1 : j == sg->nin ? -1 : strcmp(e->inp[i].src, sg->in[j].src);

        if (c < 0) {   /* a source this sighting did not depend on: it needed nothing of it */
            changed |= e->inp[i].cls != CONCOLIC_INPUT_ANY;
            out[n] = e->inp[i++];
            out[n++].cls = CONCOLIC_INPUT_ANY;
        } else if (c > 0) {   /* …and one the earlier sightings did not */
            changed = 1;
            out[n] = sg->in[j++];
            if (e->inp_asked) out[n].cls = CONCOLIC_INPUT_ANY;
            n++;
        } else {
            int m = sg->in[j].cls < e->inp[i].cls ? sg->in[j].cls : e->inp[i].cls;

            changed |= m != e->inp[i].cls;
            out[n] = e->inp[i++];
            out[n++].cls = m;
            free(sg->in[j++].src);
        }
    }
    free(e->inp);
    free(sg->in);
    sg->in = NULL; sg->nin = 0;
    e->inp = out; e->ninp = n;
    changed |= e->inp_asked == 0;
    e->inp_asked++;
    return changed;
}

/* Whether `a` and `b` are one request at two grades: `same_identity`'s fields without the provenance and the drive. */
static int same_request(const Endpoint *a, const Endpoint *b) {
    if (strcmp(a->method, b->method) || strcmp(a->path, b->path) || a->np != b->np || a->ops.n != b->ops.n) return 0;
    for (int i = 0; i < a->np; i++)
        if (a->params[i].loc != b->params[i].loc || strcmp(a->params[i].name, b->params[i].name)) return 0;
    for (int i = 0; i < a->ops.n; i++)
        if (strcmp(a->ops.op[i].member, b->ops.op[i].member) || strcmp(a->ops.op[i].value, b->ops.op[i].value)) return 0;
    return 1;
}

/* Whether some record of `e`'s request has a sighting that needed nothing of an attacker but the open page, and into
   `*unacted`, where it is not NULL, whether one of those needed no act of the person's. */
static int request_opened(const Endpoint *e, int *unacted) {
    int opened = 0;

    if (unacted) *unacted = 0;
    for (int i = endpoint_of_path(e->method, e->path, -1); i >= 0; i = endpoint_of_path(e->method, e->path, i)) {
        if (!g_eps[i].opened || !same_request(e, &g_eps[i])) continue;
        opened = 1;
        if (unacted) *unacted |= g_eps[i].opened_unacted;
    }
    return opened;
}

/* Merges into record `ep` a sighting that needed nothing of an attacker but the open page, where one reaches it (see the
   struct). Every record of the request states what it changes. */
static void endpoint_part_opened(int ep, const EpSight *sg) {
    Endpoint *e = &g_eps[ep];

    if (!sg->reached || (e->opened && (e->opened_unacted || sg->acted))) return;
    e->opened = 1;
    e->opened_unacted = !sg->acted;
    for (int i = endpoint_of_path(e->method, e->path, -1); i >= 0; i = endpoint_of_path(e->method, e->path, i))
        if (same_request(e, &g_eps[i])) endpoint_touch(i);
}

/* And one that needed `trigger` of one (endpoint_sight_trigger's, taken). */
static void endpoint_part_triggered(Endpoint *e, char *trigger) {
    for (int k = 0; k < e->ntriggers; k++)
        if (!strcmp(e->triggers[k], trigger)) { free(trigger); return; }
    e->triggers = realloc(e->triggers, (size_t)(e->ntriggers + 1) * sizeof *e->triggers);
    CHECK(e->triggers, "endpoint: OOM merging what a sighting needs of an attacker");
    e->triggers[e->ntriggers++] = trigger;
    endpoint_touch((int)(e - g_eps));
}

/* Whether a run handed only what an attacker does sent `e`'s request. */
static int endpoint_part_proven(const Endpoint *e) {
    for (int i = 0; i < e->nwit; i++) if (!e->wit[i].gone && e->wit[i].verify == WIT_VERIFY_VERIFIED) return 1;
    return 0;
}

/* The part of an attacker in `e`'s request (endpoint.h's `attackerPart`). */
static void endpoint_part_json(JsonBuf *b, const Endpoint *e) {
    int unacted;
    const int opened = request_opened(e, &unacted), shaped = endpoint_marked(e);

    json_buf_raw(b, "{"); json_buf_key(b, "part");
    json_buf_str(b, shaped ? "shaped" : opened ? "opened" : !e->ntriggers ? "none"
                    : endpoint_part_proven(e) ? "triggered" : "unproven");
    json_buf_raw(b, ","); json_buf_key(b, "victimAct"); json_buf_raw(b, opened ? unacted ? "false" : "true" : "null");
    json_buf_raw(b, ","); json_buf_key(b, "triggers"); json_buf_raw(b, "[");
    for (int k = 0; !shaped && !opened && k < e->ntriggers; k++) {
        if (k) json_buf_raw(b, ",");
        json_buf_raw(b, e->triggers[k]);
    }
    json_buf_raw(b, "]}");
}

/* Merges a sighting into record `ep` (see the struct for each rule); takes the sighting's owned fields. Answers whether
   the record's sighting facts changed. */
static int endpoint_sight_merge(int ep, EpSight *sg) {
    Endpoint *e = &g_eps[ep];
    const unsigned creds = e->creds_seen, dest = e->dest_seen;
    const int common = e->atk_common, ndel = e->natk_deliveries;
    int k, moved;

    DCHECK(sg->dest > EPDST_NONE && sg->dest <= EPDST_UNKNOWN, "a sighting determined no destination word");
    DCHECK(sg->creds >= 0 && sg->creds < 8 * (int)sizeof e->creds_seen, "a credentials mode outside the set's bits");
    e->creds_seen |= 1u << sg->creds;
    e->dest_seen |= 1u << sg->dest;
    if (sg->delivery) {
        e->atk_common |= sg->common;
        for (k = 0; k < e->natk_deliveries && strcmp(e->atk_deliveries[k], sg->delivery); k++) {}
        if (k == e->natk_deliveries) {
            char **g = realloc(e->atk_deliveries, (size_t)(k + 1) * sizeof *g);
            CHECK(g, "endpoint: OOM merging a sighting's delivery");
            e->atk_deliveries = g;
            e->atk_deliveries[e->natk_deliveries++] = sg->delivery;
        } else {
            free(sg->delivery);
        }
        sg->delivery = NULL;
    }
    moved = creds != e->creds_seen || dest != e->dest_seen || common != e->atk_common || ndel != e->natk_deliveries;
    if (!sg->asked) return moved;
    moved |= endpoint_input_merge(e, sg);
    e->asm_asked = 1;
    return moved | endpoint_assumes_merge(ep, sg->priced);
}

void endpoint_candidate_request(JSContext *ctx, JSValueConst url, int door, SolveWriteSite at) {
    const Flow *f = flow_running();

    if (g_suppress && f && f->fire.kind == FIRE_SINK && door_sends_request(door))
        solve_request_sink(ctx, url, document_base_url(ctx), at);
}

/* Whether the host of the request for `url` is an attacker source's to decide through the document's base element: the
   request class's then, by the rule the mint states for an address of its own, and no endpoint of the app. */
static int sent_where_base_says(JSContext *ctx, JSValueConst url, SolveWriteSite at) {
    JSValue by_base = html_base_element_decides(ctx, url);
    const char *root = concolic_root_c(by_base);
    const int theirs = root && concolic_root_delivered_all(root) &&
                       url_unknown_host_open(ctx, by_base, document_fallback_base_url_of(document_associated(ctx)));

    JS_FreeValue(ctx, by_base);
    if (!theirs) return 0;
    if (flow_running() && attack_reaches(flow_running())) {
        g_ask_origin_finding++;
        solve_request_sink(ctx, url, document_base_url(ctx), at);
    } else {
        g_ask_origin_driven++;
    }
    return 1;
}

void endpoint_record(JSContext *ctx, const char *method, JSValueConst url,
                     const EndpointHeader *hdrs, int nhdrs, const EndpointBody *body, int prov, int driven,
                     int door, int creds) {
    endpoint_record_at(ctx, method, url, hdrs, nhdrs, body, prov, driven, door, creds, solve_write_site_here(ctx));
}

/* The record of identity `id`, or -1. */
static int endpoint_of_identity(NoveltyId id) {
    for (int i = hash_index_first(&g_eps_by_id, id.lo); i; i = hash_index_next(&g_eps_by_id, i))
        if (g_eps[i - 1].id.hi == id.hi && g_eps[i - 1].id.lo == id.lo) return i - 1;
    return -1;
}

/* A new record of the identity `id`, spelled by the fields beside it, holding nothing a sighting adds; its index. */
static int endpoint_mint(const char *method, const char *path, int prov, int driven, int door, int acls, NoveltyId id) {
    Endpoint *e;
    int n;

    if (g_eps_n >= g_eps_cap) {
        g_eps_cap = g_eps_cap ? g_eps_cap * 2 : 16;
        g_eps = realloc(g_eps, (size_t)g_eps_cap * sizeof *g_eps);
        CHECK(g_eps, "endpoint: OOM surface");
    }
    n = g_eps_n++;
    e = &g_eps[n];
    memset(e, 0, sizeof *e);
    e->method = reclaim_strdup(method);
    e->path = reclaim_strdup(path);
    CHECK(e->method && e->path, "endpoint: OOM minting a record");
    e->prov = prov;
    e->driven = driven;
    e->addr_class = acls;
    e->id = id;
    /* Whether any program had started when this record was born, read at the mint, the instant the fact is about;
       a read at the census would answer for the end of the run. */
    e->pre_program = !engine_any_program_started();
    /* And which mechanism composed it, decided here and never re-armed, for `pre_program`'s reason: a re-armed door
       would say a `<head>`'s own `<link>` was composed by a `fetch()` that merely asked for it again. */
    e->door = door;
    (void)hash_index_add(&g_eps_by_id, id.lo);
    (void)hash_index_add(&g_eps_by_path, two_text_hash(method, path));
    DCHECK(g_eps_by_id.n == g_eps_n && g_eps_by_path.n == g_eps_n, "a record's indexes number it apart from its array");
    return n;
}

/* The first sighting's params on the record `e` it made. */
static void endpoint_params_mint(Endpoint *e, const KvBuf *kvb) {
    if (kvb->n) { e->params = reclaim_calloc((size_t)kvb->n, sizeof(Param)); CHECK(e->params, "endpoint: OOM params"); }
    for (int j = 0; j < kvb->n; j++) {
        Param *p = &e->params[e->np++];

        p->name = reclaim_strdup(kvb->e[j].name);
        CHECK(p->name, "endpoint: OOM params");
        p->loc = kvb->e[j].loc;
        param_add_val(p, kvb->e[j].val);
        param_set_excl(p, kvb->e[j].excl, kvb->e[j].nexcl);
        param_set_bound(&p->bnd, &kvb->e[j].bnd);
        param_set_pred(p, kvb->e[j].pred, kvb->e[j].npred);
        param_set_leq(p, kvb->e[j].leq, kvb->e[j].nleq);
        p->has_hole = kvb->e[j].has_hole;
    }
}

/* What the request of an ask carries, whose address the record's identity fixes but for its values: they and the body. */
static uint64_t request_example(const KvBuf *kvb, const EndpointBody *body) {
    uint64_t h = HASH_SEED;

    for (int j = 0; j < kvb->n; j++) h = hash_mix_text(h, kvb->e[j].val ? kvb->e[j].val : "");
    return body && body->len ? hash_mix(h, body->bytes, body->len) : h;
}

/* A later sighting's params merged into the record `e` of its identity; whether its domains changed, and into `*shows`
   whether it brought a value. */
static int endpoint_params_merge(Endpoint *e, const KvBuf *kvb, int *shows) {
    int changed = 0;

    for (int j = 0; j < kvb->n; j++) {
        Param *p = &e->params[j];

        *shows |= param_add_val(p, kvb->e[j].val);
        changed |= param_intersect_excl(p, kvb->e[j].excl, kvb->e[j].nexcl);
        changed |= param_widen_bound(&p->bnd, &kvb->e[j].bnd);
        changed |= param_intersect_pred(p, kvb->e[j].pred, kvb->e[j].npred);
        changed |= param_intersect_leq(p, kvb->e[j].leq, kvb->e[j].nleq);
        changed |= kvb->e[j].has_hole && !p->has_hole;
        /* The one union among the four intersections, for the struct's reason: those are claims about the value that a
           path disproves, while this is whether the observation could ask anything, which a later concrete sighting
           cannot take back. `same_identity` reads names and locations only, so the two sightings may disagree about
           it. */
        p->has_hole |= kvb->e[j].has_hole;
    }
    return changed;
}

static void endpoint_record_mint(JSContext *ctx, const char *method, JSValueConst url,
                                 const EndpointHeader *hdrs, int nhdrs, const EndpointBody *body, int prov,
                                 int driven, int door, int creds, SolveWriteSite at) {
    /* A CHECK, since the record follows the body's pointers in every build. */
    CHECK(!body || body->made == ENDPOINT_BODY_MADE,
          "a request body reached the endpoint surface that endpoint_body did not make, so a field its producer did "
          "not write holds whatever the stack did — start it from endpoint_body");
    DCHECK(!body || (body->node != NULL) == (body->encoding != BODY_ENCODING_UNSTATED),
           "a request body states a structure without its encoding, or an encoding without a structure");
    /* What this sighting is evidence of, asserted at the mint for `kv_add`'s reason: every site that records an
       endpoint passes through here. A value outside the vocabulary is the dangerous one: `0` is `observed`, so an
       uninitialised grade reads as the strongest claim this surface makes. */
    DCHECKF(prov == PROV_OBSERVED || prov == PROV_DERIVED || prov == PROV_FORCED,
            "an endpoint was recorded with the provenance %d, which is none of the three solver/pending.h "
            "defines; the grade is part of the record's identity and is emitted on it. method=%s", prov, method);
    /* And whose act it was, asserted at the producer with the grade beside it, because the two are independent
       facts about one path: the drive mark is flow_path_driven (an orphan drive or a candidate session) and the
       grade is `forced` exactly when the path stood on a forced arm, so a drive that forced no arm is `derived` and driven, and its values are
       offered as the drive computed them. A door stated off a record is exempt: a reply chunk takes the request's
       facts, and an element's program load takes its park's, composed at pending_push off the parking flow, which need not
       be the running one (a joined document's rows are laid onto every flow while none is switched in). */
    DCHECKF(driven == 0 || driven == 1, "an endpoint was recorded with the drive mark %d. method=%s", driven,
            method);
    {
        const Flow *rf = flow_running();
        int off_record = door == EPD_REPLY_CHUNK || door == EPD_DOCUMENT_SCRIPT || door == EPD_INJECTED_SCRIPT;
        DCHECKF(off_record || rf == NULL || driven == flow_path_driven(rf),
                "an endpoint minted by running code states the drive mark %d while the running flow's is %d — "
                "the producer composed it without asking engine_driven_of_running_path, so the trusted zone and "
                "the example pools would read this sighting as the wrong party's act. method=%s", driven,
                rf ? flow_path_driven(rf) : -1, method);
        DCHECKF(off_record || rf == NULL || (prov == PROV_FORCED) == flow_path_forced(rf),
                "an endpoint minted by running code states the grade %d while the running flow's forced bit is "
                "%d — the grade must be composed off `path_forced` alone, never off the drive mark, or a drive "
                "that forced nothing would lose its examples. method=%s", prov,
                rf ? flow_path_forced(rf) : -1, method);
    }
    /* And which mechanism composed the address, asserted at the same mint for the same reason. A membership test
       despite its spelling: `ENDPOINT_DOORS` gives its members no explicit values, so the enum is dense from
       `EPD_UNSTATED` to `EPD_COUNT`. `EPD_UNSTATED` is 0 so that a producer that forgets is refused here rather than
       read as whichever mechanism the numbering put first; endpoint_door_token's CHECK catches the same record in
       release. */
    DCHECKF(creds >= FETCH_CREDENTIALS_UNPLACED && creds <= FETCH_CREDENTIALS_INCLUDE,
            "an endpoint was recorded with the credentials mode %d, none of core/fetch/fetch.h's. method=%s",
            creds, method);
    DCHECKF(door > EPD_UNSTATED && door < EPD_COUNT,
            "an endpoint was recorded with the door %d, which is none of endpoint.h's ENDPOINT_DOORS — the door is "
            "the one fact about a sighting no consumer can re-derive; state the door of the mechanism this call site "
            "is. method=%s", door, method);
    /* And whose bytes the body is: what the request sends, the engine's display spelling of an unknown, or an
       example of the payload, which only the producer knows (it asked core/fetch/body.h to obtain them). The zero
       is UNSTATED, so a producer that forgets is refused rather than read as the replayable arm. The message names
       mime and method because three callers pass a body and all would report this line. */
    DCHECKF(!body || body->kind == EPB_SENT || body->kind == EPB_SHAPE || body->kind == EPB_EXAMPLE,
            "a request body reached the @H surface without its producer stating whether the bytes are sent, the "
            "display spelling of an unknown, or an example of the payload — the three are graded apart; state the "
            "kind from the arm core/fetch/body.h reports. method=%s "
            "mime=%s", method, body->mime ? body->mime : "(none)");
    /* And the one pairing between the two facts above, which the example key rests on: §10.4.5.18
       TypedArraySetElement ( obj, index, value ) records a span even where no byte was written, so a body carrying
       spans has bytes the request cannot be said to send. Asserted at the mint, so body_store can dispatch on
       `nspan` and body_example_b64 assert its precondition. One-way: a body with no span may still be an example. */
    DCHECKF(!body || body->nspan == 0 || body->kind == EPB_EXAMPLE,
            "a request body carrying unknown byte ranges was graded as something other than an example — some of its "
            "bytes are an unknown's example, so no record of it may claim the request sends exactly them. method=%s "
            "kind=%d",
            method, (int)body->kind);
    /* And that its span record is one fact: `EndpointBody` is filled field by field at each producer, and a count
       with no array reads as unknown ranges nobody can name while an array with no count reads as none, neither
       distinguishable by a consumer from a body with no spans. */
    DCHECKF(!body || (body->span == NULL) == (body->nspan == 0),
            "a request body reached the @H surface with half a span record — its producer set the array or "
            "the count and not the other, so this body either claims unknown byte ranges it holds no "
            "provenance for or holds provenance nothing will read. method=%s", method);
    DCHECKF(!body || body->nspan >= 0,
            "a request body reached the @H surface claiming a negative number of unknown byte ranges, which "
            "is a producer that declared this record and never filled it. method=%s", method);
    /* The ask, counted here, before the gate on the next line: a count taken past a gate re-implements its
       refusals as absences, and this gate declines every request a candidate re-fire makes. The program bit is read
       once for the whole call (an operation takes its inputs with it); the mint below re-reads it and asserts the
       two agree, which a later diff cannot quietly falsify. */
    int ask_pre_program = !engine_any_program_started();
    /* And that the boundary this bit is read against belongs to this surface's session (see g_boundary_spent).
       Asserted at the first ask, not at the reset, which is legitimate on its own (a process may end there); an ask
       arriving afterwards is graded against a boundary another document crossed. The fix is endpoint.h's
       endpoint_surface_census residual: the any-program-started bit carried on the document the record's realm belongs to,
       raised where that document's first program starts, which also answers the child-navigable case. */
    DCHECK(!g_boundary_spent,
           "an @H ask arrived on a surface whose counters were reset after a program had started on this instance — "
           "the program-state boundary `g_prog_starts` is not reset per session while these counters are, so "
           "`pre_program` would grade this whole document's markup as post-program");
    g_asks++;
    if (ask_pre_program) g_asks_pre_program++;
    if (g_suppress) {                       /* candidate/verify run: not a real @H endpoint */
        const Flow *f = flow_running();
        g_ask_suppressed++;
        if (f && f->fire.kind == FIRE_REQUEST)
            endpoint_verify_observe(ctx, fire_target_key(&f->fire), method, url, hdrs, nhdrs, body);
        endpoint_candidate_request(ctx, url, door, at);
        return;
    }
    if (door_sends_request(door) && sent_where_base_says(ctx, url, at)) return;
    /* Whether this sighting's address was one the run had determined, read once here from the value the display
       spelling is taken from: the merge arm and the mint both need it, the value is borrowed for this call, and
       nothing below holds the JSValue. */
    int acls = address_class_of(ctx, url);
    /* And what the path that composed it had chosen, read on the same line and for the same reason: a fact about
       the running flow, which nothing below may re-ask. */
    int wcls = witness_class_now();
    /* …and what that flow assumed, read at the same instant from the same flow. A path that chose a witness on
       an arm no example confirmed (`may-rest-on`) holds the pin it chose. */
    Witness wit = witness_now();
    DCHECK((wcls == EPW_UNASKED) == !wit.asked,
           "the witness class and the witness disagree about whether a flow stood at this sighting — both ask "
           "flow_running at one instant");
    /* A peer's pin is held in the sending instance's store, so a path marked by a delivery alone has none here.
       Named residual. Not covered: the witness names no pin for such a sighting. Next diff builds: the sender's
       pin carried with the record's marks and filed into the witness. Absence shows as: a `may-rest-on`
       sighting whose witness lists no pinned source. */
    DCHECK(wcls != EPW_MAY_REST_ON || witness_has_pin(&wit) || flow_path_peer_pinned(flow_running()),
           "a sighting's path chose a value no example confirmed (`may-rest-on`) and its witness names none — "
           "each writer of the path bit (decide.c's pin, concolic.c's proposal) files what it chose in the "
           "constraint store, and both ride the fork");
    /* And which sources the address's bytes entered through, copied here: `concolic_root_c` points into the value's
       own record, borrowed for this call, and the record below outlives it. NULL for a non-concolic value and for
       one whose bytes entered through nothing minted as a source; `addr_class` tells them apart (see the struct). */
    char *aroot = NULL;
    { const char *r = concolic_root_c(url);
      if (r) { aroot = reclaim_strdup(r);
               CHECK(aroot, "endpoint: OOM copying an address's delivery root — the record would carry a "
                            "class derived from a provenance it cannot name, and this surface's own reader "
                            "would report the address as one this engine attributed to nothing"); } }
    /* Whether this sighting makes the record security-relevant: an attacker source roots its address and an
       attacker reaches its path (attack_reaches), the rule an @S fire is a finding under. A path on an assumed arm
       or in a drive of code the page never runs is API learning; a victim act is listed in the witness's `acts`
       and stated as `victimAct`. A value the page stored from an attacker source carries that
       source's root into the later read, so a later load's request is marked with the attacker's open in its
       acts. Path-wise is exact: forced execution also reaches a request that does not depend on an act on a
       sibling path without it, where `victimAct` reads false. The attacker-host rule below reads `reached` too. */
    Flow *gf = flow_running();
    int off_park = door == EPD_REPLY_CHUNK || door == EPD_DOCUMENT_SCRIPT || door == EPD_INJECTED_SCRIPT;
    DCHECK(!gf || off_park || !flow_attacker_acts_only(gf) || (!flow_path_victim_driven(gf) && driven),
           "a path whose only acts are the attacker's own reads as gated, or not as the tool's — the two halves of "
           "the drive fact have collapsed back into one");
    DCHECK(!gf || !gf->cand_src, "a candidate run's request reached the @H surface — endpoint_suppress is keyed "
                                 "on the same field and returns above");
    /* Named residual. Not covered: a door recorded off a park, which has no running producer and states only
       `driven` and its grade, so a program load an attacker reaches through a victim act, a reopened load or an arm
       over an attacker's own source is left plain. Next diff builds: the producer's reachability (attack_reaches)
       carried on the park beside its drive mark. Absence shows as: an attacker-rooted script address read plain
       whose park's witness lists only drivable acts. */
    int reached = gf && !off_park ? attack_reaches(gf) : !driven && prov != PROV_FORCED;
    int victim_act = gf && !off_park ? flow_path_victim_act(gf) : 0;
    /* The same rule over each piece the request carries: the address, each header and the body.
       An XMLHttpRequest body's byte spans are that component's own residual at its record site (its body slot
       holds a String, so no span reaches here). */
    DCHECK(!body || !concolic_is(body->text) == (body->kind != EPB_SHAPE),
           "a request body states an unknown and bytes that are not its spelling, or the spelling of one it does not hold");
    unsigned char *hdr_atk = reclaim_calloc((size_t)(nhdrs > 0 ? nhdrs : 1), 1);
    int atk_addr = aroot != NULL && reached && concolic_root_attackers_any(aroot);
    /* A body's pieces are its unknown (a shape body) and its spans; each distinct root an attacker source roots
       among them is one piece of the mark and one delivery the sighting needs. */
    const char **body_roots = reclaim_calloc((size_t)(body ? body->nspan : 0) + 1, sizeof *body_roots);
    int nbody = 0;

    CHECK(body_roots != NULL, "endpoint: OOM collecting a body's attacker-rooted pieces");
    for (int k = -1; body && k < body->nspan; k++) {
        const char *r = k >= 0 ? body->span[k].root : concolic_is(body->text) ? concolic_root_c(body->text) : NULL;
        int seen = 0;

        if (!r || !concolic_root_attackers_any(r)) continue;
        for (int m = 0; m < nbody; m++) seen |= !strcmp(body_roots[m], r);
        if (!seen) body_roots[nbody++] = r;
    }
    int atk_body = reached && nbody > 0;
    int atk = atk_addr || atk_body;

    CHECK(hdr_atk != NULL, "endpoint: OOM recording which headers an attacker source roots");
    for (int i = 0; i < nhdrs; i++) {
        hdr_atk[i] = hdrs[i].root && reached && concolic_root_attackers_any(hdrs[i].root);
        atk |= hdr_atk[i];
    }
    /* The marked piece this sighting's witness is verified through, as a PoC is: the address, else the first
       marked header, else the body. Borrowed for the call (`aroot` may move to the record, which outlives it). */
    const char *vroot = atk_addr ? aroot : NULL, *vheader = NULL;
    WitPiece vpiece = atk_addr ? WIT_VPIECE_ADDRESS : WIT_VPIECE_PATH;

    for (int i = 0; !vroot && i < nhdrs; i++)
        if (hdr_atk[i]) { vroot = hdrs[i].root; vheader = hdrs[i].name; vpiece = WIT_VPIECE_HEADER; }
    if (!vroot && atk_body) { vroot = body_roots[0]; vpiece = WIT_VPIECE_BODY; }
    /* The roots of every piece that marks the sighting: its delivery (endpoint_sight_now) and what a verification
       sets (witness_queue). */
    const char **mroots = reclaim_calloc((size_t)nhdrs + (size_t)nbody + 1, sizeof *mroots);
    int nm = 0;

    CHECK(mroots, "endpoint: OOM collecting a sighting's marking roots");
    if (atk_addr) mroots[nm++] = aroot;
    for (int i = 0; i < nhdrs; i++) if (hdr_atk[i]) mroots[nm++] = hdrs[i].root;
    for (int k = 0; atk_body && k < nbody; k++) mroots[nm++] = body_roots[k];
    DCHECK((nm > 0) == !!atk, "a sighting's marking pieces and its mark disagree");
    const WitMarked marked = { vroot, vpiece, vheader, mroots, nm, gf && !off_park && !atk && reached && sight_needs(gf) };
    DCHECK(!atk_addr || acls != EPA_CONCRETE,
           "an address whose root names a declared attacker source was classed concrete — the root is read off "
           "the same concolic value address_class_of classes, so one of the two misread it");
    /* A request whose scheme and host an attacker source decides names no endpoint of the app: whatever it
       reaches is the attacker's pick. It is the request class's finding where an attacker reaches its path
       (`reached`, the mark's rule and fire_observed's), victim acts and messages on it included, since no
       control asks to send to the attacker's host: the acts are listed in its proof as a PoC's are. Under a drive
       of code the page never runs it is nothing at all. Every root member must be an attacker source.
       Named residual. Not covered: an address joining app state and an attacker source, whose roots are not
       held per hole. Next diff builds: the root of the hole the host's bytes come from. Absence shows as: a
       marked API record whose address begins with an app-state hole the attacker's bytes follow. */
    if (aroot && door_sends_request(door) && concolic_root_delivered_all(aroot) &&
        address_host_open(ctx, url)) {
        DCHECK(flow_running() != NULL, "a request whose host an attacker source decides was composed with no flow "
                                       "running — an attacker source is read inside a flow");
        if (reached) {
            g_ask_origin_finding++;
            solve_request_sink(ctx, url, document_base_url(ctx), at);
        } else {
            g_ask_origin_driven++;
        }
        free(aroot);
        free(hdr_atk);
        free(body_roots);
        free(mroots);
        witness_free(&wit);
        return;
    }
    /* What the address reads as, which no fact of the path but its grades changes: a concrete address asked again with no
       body is the record it was, and everything below but the sighting itself was read of it then. */
    const char *text = concolic_is(url) ? NULL : JS_ToCString(ctx, url), *base = document_base_url(ctx);
    const Spelt *known = text && !body ? endpoint_asked_again(method, text, base, prov, driven) : NULL;
    if (known) wit.example = known->example;
    int at_ep = known ? known->ep : -1, dest = known ? known->dest : EPDST_NONE, minted = 0, changed = 0, novel = 0;
    KvBuf kvb = { 0 };
    char *disp = NULL, *path = NULL, *sent = NULL;
    EpSpans spans = { 0 };
    BodyEncoding body_encoding = BODY_ENCODING_UNSTATED;
    BodyNode *body_node = NULL;
    Operations ops = { 0 };

    if (!known) {
        NoveltyId nid;

        /* Path, then query, then body: the order a request is written in and the identity compares in. The path is
           re-spelled by the scan (see path_scan), and the re-spelled one becomes the endpoint's `url`, because the
           params are named in its grammar. The example is aligned against both halves of the address, so a hole in a
           query value (`fetch('/api/user?region=' + c.region)`) carries the bytes the code computed, as one in the
           path does; the halves are split here because `?` is the address's own boundary and neither grammar contains
           it. */
        path = address_scan(ctx, url, &kvb, &disp, &spans);
        if (acls == EPA_CONCRETE) sent = request_address(ctx, disp, &dest);
        else dest = address_destination(ctx, url);
        body_node = body_structure(ctx, body, &body_encoding);
        body_names(&kvb, body, body_node);
        ops = operations_of_body(body_node);
        for (int i = 0; i < kvb.n; i++)
            if (kvb.e[i].loc == EP_QUERY && !kvb.e[i].has_hole)
                operations_of_query(&ops, kvb.e[i].name, kvb.e[i].val);
        nid = endpoint_identity(method, path, prov, driven, &kvb, &ops);
        at_ep = endpoint_of_identity(nid);
        if (at_ep < 0) {
            at_ep = endpoint_mint(method, path, prov, driven, door, acls, nid);
            minted = 1;
            /* And the ask and the mint are one instant. The bit is monotone and raised `++`-only at engine.c's single
               program-start line, so the two differ only if something on the path above (a display spelling, a path
               scan, a JSON body parse) runs page code. None does; the assert keeps a later diff from splitting the ask
               census's partition from the record's flag. */
            DCHECK(g_eps[at_ep].pre_program == ask_pre_program,
                   "a program started between an endpoint ask reaching the @H surface and that ask minting its record — "
                   "the ask census and the record's `pre_program` flag must grade one sighting on the same side of the "
                   "boundary");
            endpoint_params_mint(&g_eps[at_ep], &kvb);
            wit.shows = kvb.n > 0;
            g_eps[at_ep].ops = ops;
            ops = (Operations){ 0 };
        } else {
            DCHECK(same_identity(&g_eps[at_ep], method, path, prov, driven, &kvb, &ops),
                   "a sighting has the novelty identity of a record it differs from — endpoint_identity spells fewer "
                   "fields than same_identity compares");
            changed |= endpoint_params_merge(&g_eps[at_ep], &kvb, &wit.shows);
        }
        wit.shows |= body_store(&g_eps[at_ep], body, body_node, body_encoding);
        changed |= wit.shows;
        wit.example = request_example(&kvb, body);
        endpoint_spelt_add(at_ep, disp, acls == EPA_CONCRETE && !body ? base : NULL, dest, wit.example);
        if (sent) endpoint_spelt_add(at_ep, sent, NULL, dest, wit.example);
    }
    /* The arm the surface has no row for: a merge teaches the record structure and moves no census figure (not `minted`,
       not `emitted`, not `preProgram`, whose flag belongs to the mint), so running code composing every address the
       markup had named would be byte-identical on all four rows to running code composing nothing. This is where the
       two part. And which population the merge was, read here, the only place both facts exist: the ask's program state
       is the local read at the door's entry, the record's is the flag its mint decided, and a later census holds only
       the second. */
    if (minted) g_ask_minted++;
    else {
        g_ask_merged++;
        if (!ask_pre_program && g_eps[at_ep].pre_program) g_ask_merged_pre_program++;
    }
    /* From here the sighting, on the record it made or joined, and what it states beside the mark, read past the arm that
       records no API record. */
    Endpoint *e = &g_eps[at_ep];
    EpSight sight;

    endpoint_sight_now(ctx, &sight, dest, mroots, nm, creds, gf && !off_park);
    {
        const unsigned seen = e->mechanisms | sighting_mechanism(door, body != NULL);

        changed |= seen != e->mechanisms;
        e->mechanisms = seen;
    }
    changed |= endpoint_document_add(ctx, e);
    if (atk) changed |= endpoint_mark_attacker_rooted(e, atk_addr ? aroot : NULL, hdrs, nhdrs, hdr_atk, body_roots,
                                                      atk_body ? nbody : 0, victim_act);
    changed |= endpoint_sight_merge(at_ep, &sight);
    /* A path no flow stands on states no arm but by its grade. */
    sight.reached = reached && (sight.asked || prov != PROV_FORCED);
    sight.acted = victim_act || (gf && !off_park && person_gestures_acted(&gf->gestures));
    if (!sight.asked || !sight_needs(gf)) endpoint_part_opened(at_ep, &sight);
    else if (sight.reached && !request_opened(e, NULL))
        endpoint_part_triggered(e, endpoint_sight_trigger(ctx, gf, victim_act));
    /* The record-level merge of the address class, the only field on the record with one (`door` and `pre_program` are
       properties of the mint; see the struct). A max over the ordered list, the union's sentence for a list longer than
       two, so the whose fact needed no field or merge rule of its own: a sighting that proved more is not taken back by
       one that proved less, and at the top step that is concolic.h's `_any` one grain out (an address composed from an
       unknown supplied outside this engine is not taken back by one composed from an engine-minted hole).
       `same_identity` compares the display spelling, which for a concolic address is its shape and for a determined one
       its bytes, so sightings here may disagree about the class. The delivery root and the spans move with the class on
       this line and nowhere else, so they are always one sighting's. */
    if (minted || acls > e->addr_class) {
        DCHECK(!known, "an address asked again raised its record's class, which is read off the address alone");
        changed = 1;
        e->addr_class = acls;
        free(e->addr_root);
        e->addr_root = aroot;
        aroot = NULL;
        spans_free(&e->spans);
        e->spans = spans;
        spans = (EpSpans){ 0 };
        free(e->resolved);
        e->resolved = e->spans.n && !e->spans.s[0].hole ? request_address(ctx, e->spans.s[0].text, NULL) : NULL;
    }
    /* The same max over the witness, ordered by how much is claimed: a sighting that could ask outranks one that could
       not, and a path that had chosen a witness is not taken back by one that had not. `if (wcls == EPW_MAY_REST_ON)`
       would leave an `unasked` record `unasked` for ever once a later sighting read `no-witness`. */
    if (minted || wcls > e->witness_class) { e->witness_class = wcls; changed = 1; }
    /* The row restates the count each time it has doubled, so a record many worlds ask for costs the take no line an
       ask. */
    e->sightings++;
    changed |= (e->sightings & (e->sightings - 1)) == 0;
    /* A required header this endpoint did not have is emitted output, credited to the WFQ: the identity is method + path
       + param names and locations, so a flow building a differently shaped request earns its point at the mint, and what
       gains one here is a flow that called a known endpoint and revealed it also wants `Authorization`, a content type
       or an API key, which this engine exists to learn. Structure, not data: a header name is bounded by the code, while
       a param value (`param_add_val`, which earns nothing) is unbounded in the input, and a loop over opaque data could
       mint credit without limit. One point per merge that gained structure: an endpoint is one discovery however many
       headers arrive. Paid only where a gained header's identity is absent from the product (solver/novelty.h).
       Every header of a brand-new record is new, and the discovery credited is the endpoint, so a request's header count
       does not enter the ranking. A record new here whose identity the product already holds is paid nothing for itself,
       and its headers are then asked about as a merge's are: a second document's sighting of a known endpoint can still
       be the first to carry `Authorization`. */
    {
        const int had = e->nh;
        int refined = 0, gained = endpoint_merge_headers(e, hdrs, nhdrs, &refined);

        changed |= gained | refined;
        wit.shows |= gained | refined;
        for (int i = 0; i < nhdrs; i++) {
            if (hdrs[i].name) wit.example = hash_mix_text(wit.example, hdrs[i].name);
            if (hdrs[i].value) wit.example = hash_mix_text(wit.example, hdrs[i].value);
        }
        endpoint_witness_file(at_ep, &wit, &marked);
        if (minted) {
            endpoint_touch(at_ep);
            novel = novelty_note(NOVELTY_ENDPOINT, e->id);
            gained = endpoint_note_headers(e, 0);
            novelty_credit(NOVELTY_ENDPOINT, novel);
            if (!novel && e->nh) novelty_credit(NOVELTY_HEADER, gained);
        } else if (gained) {
            novelty_credit(NOVELTY_HEADER, endpoint_note_headers(e, had));
        }
    }
    if (changed) endpoint_touch(at_ep);
    if (text) JS_FreeCString(ctx, text);
    free(path);
    free(disp);
    free(sent);
    operations_free(&ops);
    free(aroot);   /* the root this call copied and no record took: a merge that did not raise the class */
    spans_free(&spans);
    free(hdr_atk);
    free(body_roots);
    body_node_free(body_node);
    free(mroots);
    DCHECK(!wit.set && !wit.acts && !sight.delivery, "a sighting's facts reached the end of its act unmerged");
    kv_free(&kvb);
}

/* A sighting runs inside an analysis span (core/timing/thread_work.h): whether it mints, merges or is suppressed
   for a candidate, and what parsing its destination costs, read the surface and the search table other flows
   wrote, so none of it is the running flow's work and a candidate's path is charged as the world it replays. */
void endpoint_record_at(JSContext *ctx, const char *method, JSValueConst url,
                        const EndpointHeader *hdrs, int nhdrs, const EndpointBody *body, int prov, int driven,
                        int door, int creds, SolveWriteSite at) {
    ThreadWorkAnalysis a;

    thread_work_analysis_begin(&a);
    endpoint_record_mint(ctx, method, url, hdrs, nhdrs, body, prov, driven, door, creds, at);
    thread_work_analysis_end(&a);
}

/* See endpoint.h. The key is the display spelling `endpoint_record` filed on each record: a concolic request carries its
   shape to the host (core/fetch/fetch.c), so the string coming back with the reply is that display form, and a scan of it
   could not be the record's, since its hole mask stayed behind. Every same-(method, path) record is marked, since what
   the script did is a fact about the address. */
void endpoint_mark_data(const char *method, const char *url) {
    DCHECK(method && *method && url && *url,
           "a verdict on a reply arrived naming no request — the reply register is keyed on the (method, url) pair the "
           "request was owed under, so a verdict missing either half names no record");
    for (int i = hash_index_first(&g_spelt_index, two_text_hash(method, url)); i; i = hash_index_next(&g_spelt_index, i)) {
        const Endpoint *e = &g_eps[spelt_at(i)->ep];

        if (strcmp(spelt_at(i)->text, url) || strcmp(e->method, method)) continue;
        for (int j = endpoint_of_path(method, e->path, -1); j >= 0; j = endpoint_of_path(method, e->path, j))
            if (!g_eps[j].reply_data) {
                g_eps[j].reply_data = 1;
                endpoint_touch(j);
            }
    }
}

/* What the emitted array holds, in one walk (endpoint.h). */
void endpoint_surface_census(long *assets, long *emitted, long *pre_program) {
    long a = 0, pre = 0;
    DCHECK(assets && emitted && pre_program,
           "the @H surface census was asked for with somewhere to put fewer than three of its numbers");
    for (int i = 0; i < g_eps_n; i++) {
        if (endpoint_kind(&g_eps[i]) == EPK_ASSET) a++;
        if (g_eps[i].pre_program) pre++;
    }
    /* And the two relations that span the two instruments, asserted here, the only place the record array and the
       ask counts are in one hand (endpoint_ask_census asserts its own partitions and cut). `pre <=
       g_asks_pre_program`: every pre-program record was minted by an ask whose own bit was true (the mint asserts
       the pairing per record), so if the two drift, `emitted - preProgram` and
       `asks - preProgram` are complements of two different boundaries; they are raised at different events on
       different structures, so the sides can disagree. `g_ask_minted == g_eps_n` fires on a record reaching `g_eps`
       by a path that did not pass endpoint_record's door: endpoint.h's funnel note, stated by something that cannot
       go stale. */
    DCHECK(pre <= g_asks_pre_program,
           "the @H surface emits more pre-program records than the door counted pre-program asks — every such record "
           "was minted by such an ask, so the ask census and this walk are using two different program-state "
           "boundaries");
    DCHECK(g_ask_minted == (long)g_eps_n,
           "the @H surface holds a different number of records than the number of asks that minted one — the "
           "mint is counted on the one path that grows this array, so a disagreement is a record built "
           "somewhere else, and every figure on this line is then a fraction of a population the ask census "
           "cannot see while reading as a partition of the same surface");
    *assets = a; *emitted = (long)g_eps_n; *pre_program = pre;
}

/* The ask side of the same surface (endpoint.h has what it separates that the surface census cannot; the statics at
   the head of this file, each row). A second call rather than more out-parameters on the walk above: these are
   monotone scalars raised on the three paths out of one door, not on the mutable array, so reading them at another
   instant costs nothing a reader can observe. The two partitions and the cut are asserted here, where all six are
   in hand; the cross identity against the record array is in endpoint_surface_census. */
void endpoint_ask_census(long *asks, long *pre_program, long *suppressed, long *merged, long *minted,
                         long *merged_pre_program, long *origin_finding, long *origin_driven) {
    DCHECK(asks && pre_program && suppressed && merged && minted && merged_pre_program && origin_finding &&
           origin_driven,
           "the @H ask census was asked for with somewhere to put fewer than six of its numbers — the two partitions "
           "and the cut are returned whole");
    DCHECK(g_asks == g_ask_suppressed + g_ask_merged + g_ask_minted + g_ask_origin_finding + g_ask_origin_driven,
           "the @H surface's asks do not sum over suppressed, merged, minted and the two attacker-host exits — "
           "they are the exits of one door, so a total that moves without an arm is an exit added above them");
    DCHECK(g_asks_pre_program <= g_asks,
           "the @H surface counted more pre-program asks than asks — the pre-program count is raised only inside the "
           "entry that raises the total, so a larger value is a second raise");
    /* And the two containments of the cut, asserted here, where every term of either is in hand; the cut selects on
       two independent facts, and each containment fires on a different way of getting it wrong. The first is
       against the arm it sits inside: it is raised only on the line after `g_ask_merged`, so a larger value is a
       raise outside that arm. */
    DCHECKF(g_ask_merged_pre_program <= g_ask_merged,
            "the @H surface counted more asks merging into a pre-program record (%ld) than asks that merged at all "
            "(%ld) — the cut is raised only inside the merge arm, so a larger cut is a raise outside "
            "it", g_ask_merged_pre_program, g_ask_merged);
    /* And the second is against the other fact the cut selects on: every member was asked with a program running,
       so it is contained in `asks - preProgram`, endpoint.h's separation between the two readings of a zero
       `emitted - preProgram`.
       The sides are raised at different events (the door's entry, the merge), so they part exactly when the door's
       program bit and the record's stop meaning one instant, the state the mint's DCHECK guards from the other
       side. */
    DCHECKF(g_ask_merged_pre_program <= g_asks - g_asks_pre_program,
            "the @H surface counted more asks merging into markup-minted records (%ld) than asks made after a "
            "program had started at all (%ld of %ld) — both facts are read at the same door, the ask's from "
            "the entry and the record's from its mint, so this fires when those two stop describing one "
            "instant and the cut is then a fraction of a population the ask census does not hold",
            g_ask_merged_pre_program, g_asks - g_asks_pre_program, g_asks);
    *asks = g_asks; *pre_program = g_asks_pre_program;
    *suppressed = g_ask_suppressed; *merged = g_ask_merged; *minted = g_ask_minted;
    *merged_pre_program = g_ask_merged_pre_program;
    *origin_finding = g_ask_origin_finding; *origin_driven = g_ask_origin_driven;
}

/* The edge hands over its own stage table once per session at its declaration: `js_fetch_steps[]` itself, a table of
   string literals with static storage that outlives every document, so the array sized from it is all that is given
   back. `first_stage` is the edge's to state: IDL_STEP_FIRST is idl_args.h's and a member's stages are numbered
   from it, so a row is keyed `steps[stage - first]` with the base the machine supplied; a constant here would break
   the day a member's prologue grows a stage. */
static void edge_declare(EndpointEdge *e, const char *who, const char *entry,
                         const char *const *steps, int first_stage) {
    int n = 0;

    DCHECKF(entry != NULL && entry[0] != '\0',
            "the %s edge declared no global entry identifier — the compile report keyed on it matches nothing, "
            "so this edge's `named` rows would read zero for every document and a reader would take that for a "
            "corpus of programs none of which spells the name, which is the one reading those rows exist to "
            "make impossible", who);
    DCHECKF(steps != NULL && steps[0] != NULL,
            "the %s edge declared no stage table at all — the census keyed on it would have a row for every "
            "state it counts and no name to put on one, and a histogram whose buckets cannot be named is a "
            "bare count wearing a partition's shape", who);
    while (steps[n]) n++;
    /* Re-declared with the same table is ordinary and costs nothing (a host that opens two sessions runs this
       twice). A different table is a second machine reaching this edge's rows, which are keyed by one machine's
       stages, so two machines summed into one histogram would be an averaged population. Per edge, which is why
       there are two structs: core/fetch and core/xhr each declare their own. */
    if (e->steps) {
        DCHECKF(e->steps == steps && e->stage_first == first_stage && e->stage_n == n && e->entry == entry,
                "a second machine declared itself to the %s edge census, or the same machine declared a different "
                "table or entry identifier — the rows are keyed by one machine's stages, so a second declaration "
                "would merge two populations", who);
        return;
    }
    e->died = (long *)reclaim_calloc((size_t)n, sizeof *e->died);
    /* Allocation, so a CHECK: OOM is fatal in release too, and the alternative is a partition arm every teardown
       writes through as NULL. */
    CHECKF(e->died != NULL, "the %s edge census could not allocate its per-stage partition", who);
    e->steps = steps;
    e->stage_n = n;
    e->stage_first = first_stage;
    e->entry = entry;
}

/* The compile report, matched against one edge. `name` is bytes valid for this call only (quickjs converts the atom
   into its own frame's buffer, keeping this seam free of a runtime-lifetime atom reference the leak report at
   JS_FreeRuntime would name), so a match is a compare, never a keep. An edge that has not declared has a NULL
   `entry` and matches nothing. It also answers whether this edge claims the name as a use, since `JS_OrphanWalkStep`
   orders its candidates by it and the entry name's owner is here. A `typeof` read answers no and still raises its
   own row: `typeof fetch === "function"` is a feature detect, and driving the body that spells it reaches the
   guard, never the call, so claiming it would order capability probes ahead of request builders. The census keeps
   both; only the order reads one. */
static int edge_named(EndpointEdge *e, const char *name, int typeof_only) {
    if (!e->entry || strcmp(e->entry, name) != 0) return 0;
    if (typeof_only) { e->named_typeof++; return 0; }
    e->named++;
    return 1;
}

/* And the state is gone. `stage` is where it stood, `reached` whether its construction had completed (the fetch
   edge's offer, the XHR edge's placement; endpoint.h states which and why). The two arms are the partition, two arms
   of one teardown, so a third way out cannot be added without landing in neither, which the accessor's identity
   fires on. */
static void edge_freed(EndpointEdge *e, const char *who, int stage, int reached) {
    int i = stage - e->stage_first;

    DCHECKF(e->steps != NULL,
            "a %s state was torn down before its machine declared its stages — the census cannot name the arm this "
            "teardown belongs to",
            who);
    /* A CHECK, for absent.c's vocabulary bound's reason: the line below indexes the array with this value in every
       build, and a state standing at a stage its own machine does not name is a fact about the driver, not a row to
       file. */
    CHECKF(i >= 0 && i < e->stage_n,
           "a %s state was torn down at stage %d, which its machine's table does not name (it declares %d stages "
           "based at %d) — the step driver asserts every stage against the declaration, so this census is reading a "
           "stage the driver never wrote",
           who, stage, e->stage_n, e->stage_first);
    e->freed++;
    if (reached) e->freed_reached++;
    else e->died[i]++;
}

void endpoint_fetch_edge_declare(const char *entry, const char *const *steps, int first_stage) {
    edge_declare(&g_fetch_edge, "fetch", entry, steps, first_stage);
}

/* The same declaration for the other edge, with `SEND_STEPS` rather than the lifecycle machine's table (endpoint.h
   has the argument): `send()` is where an XMLHttpRequest request is constructed and can throw or park before a door,
   and the lifecycle machine's twenty stages are downstream of the record. `first_stage` is the edge's to state for
   core/fetch's reason: SEND_STAGES is based at IDL_STEP_FIRST, core/idl_args.h's constant. */
void endpoint_xhr_edge_declare(const char *entry, const char *const *steps, int first_stage) {
    edge_declare(&g_xhr_edge, "xhr send", entry, steps, first_stage);
}

/* The property spelling of an entry, `JSConcolicHooks.global_member_named`, reached through solver/concolic.c's
   dispatch rather than installed on that table directly, because this is its second consumer and the receiver test
   is not this file's: whether `base` denotes the global object is a fact about which names a realm binds to
   itself, stated once in the dispatch, so `base` never arrives here. Keyed on the edge's own `entry`, as its
   sibling is, so the order and the census cannot disagree about which names are doors; both edges are offered the
   member. It raises its own row and answers the order; there is no `typeof` parameter (see the field), so a body
   spelling `globalThis.fetch` may be probing, and ordering a probe early costs a position, never an answer. */
int endpoint_compile_global_member(const char *member) {
    int hit = 0;

    if (!member) return 0;
    if (g_fetch_edge.entry && strcmp(g_fetch_edge.entry, member) == 0) { g_fetch_edge.named_prop++; hit = 1; }
    if (g_xhr_edge.entry   && strcmp(g_xhr_edge.entry,   member) == 0) { g_xhr_edge.named_prop++;   hit = 1; }
    return hit;
}

/* The compiler resolved a free identifier against the global object, keyed on the name the edge declared and nothing
   else. quickjs calls this once per occurrence for every free identifier in every program this session compiles: it
   cannot know which are network entry points and must not be told, since a list of door names spelled in the
   compiler would read, for a name removed from it, as a program that never spelled it. Both edges are offered the
   name and both are asked whatever the first answers, so a name belonging to two would raise both rows rather than
   whichever `if` ran first; the return is the order's and the rows the census's, OR'd. The two entries are disjoint
   by construction (a member name and an interface name of two standards). It costs two length-guarded compares per
   free identifier, once per compile, on the compiler's own time and inside no flow's slice; it allocates nothing
   and raises no ask. */
int endpoint_compile_global_named(const char *name, int typeof_only) {
    int a, b;

    if (!name) return 0;
    a = edge_named(&g_fetch_edge, name, typeof_only);
    b = edge_named(&g_xhr_edge, name, typeof_only);
    return a || b;
}

/* A declared member's call entered the hosting machine's prologue, keyed on the stage table the caller hands over and
   nothing else. core/idl_args.c calls this once per call for every declared member; it cannot know which are
   network edges and must not be told, because a list of network members spelled there would drift silently (a
   member removed from it reads as a door nobody called). The key is the pointer, not a name: both edges declared
   themselves with their own X-list (core/fetch's `js_fetch_steps[]`, core/xhr's `SEND_STEPS`), static tables
   core/idl_args.c holds on the member's own `IdlStepDecl`, so the sides agree by identity. An edge that never
   declared has a NULL `steps` and matches nothing; a member that declares no steps passes NULL and is dropped
   here. */
void endpoint_edge_member_asked(const char *const *steps) {
    if (!steps) return;
    if (steps == g_fetch_edge.steps)    g_fetch_edge.called++;
    else if (steps == g_xhr_edge.steps) g_xhr_edge.called++;
}

/* The construction began, raised at the machine's one-time capture, the first line of its first stage. A deep-fork
   copy inherits that flag and does not come through here, which is why endpoint.h forbids pairing this row with
   either teardown row by a containment. */
void endpoint_fetch_edge_began(void) { g_fetch_edge.began++; }

/* And it reached the door, raised on the line before the edge's own endpoint_record call: this counts offers, never
   records, since the gate may still suppress one. */
void endpoint_fetch_edge_offered(void) { g_fetch_edge.reached++; }

void endpoint_fetch_edge_freed(int stage, int offered) { edge_freed(&g_fetch_edge, "fetch", stage, offered); }

/* The other edge's three, and the second is a placement, not an offer: `send()` hands the constructed request to the
   lifecycle machine at §3.5.6 step 12 or 13 and is then done with it, so its teardown can say whether the
   construction completed and not whether an address was offered; hence the partition over the placement and the
   offer as a row of its own. */
void endpoint_xhr_edge_began(void) { g_xhr_edge.began++; }
void endpoint_xhr_edge_placed(void) { g_xhr_edge.reached++; }
void endpoint_xhr_edge_freed(int stage, int placed) { edge_freed(&g_xhr_edge, "xhr send", stage, placed); }

/* And the address this edge offered the surface, raised on the line before `xhr_record_endpoint`'s endpoint_record
   call, inside the lifecycle machine: a fact about this edge and no send state (endpoint.h has why no inequality
   between it and the placement row may be asserted). */
void endpoint_xhr_edge_offered(void) { g_xhr_offered++; }

/* The census, as rows of `_cold` rather than a census of its own (endpoint.h has every row and the identities over
   them; the stage arms are a partition, not a ladder, so a zero in one stage says nothing about its neighbours). */
/* One number, in JSON's own spelling. core/json_buf.h writes a value a caller already formatted, as solver/solve.c
   does; a fixed buffer is fine because the width of a `%ld` is a property of the type. The return is checked: a
   truncation would publish a number missing its leading digits. */
static void edge_num(JsonBuf *b, long v) {
    char t[32];
    int n = snprintf(t, sizeof t, "%ld", v);

    DCHECK(n > 0 && (size_t)n < sizeof t,
           "a census number did not fit its conversion buffer — the buffer is sized for a long's decimal form, so "
           "this host's long is wider than the buffer was written for");
    json_buf_raw(b, t);
}

/* The emitted surface partitioned by the mechanism that composed each address (endpoint.h has what a door is and why
   neither `prov` nor the program-state flag can stand in for one): these rows say which mechanism each emitted
   address came through, which `epEmitted - epPreProgram` only bounds from above. Every door is emitted including
   zeroes: a table of only its nonzero rows needs its shape known before a reader can tell a mechanism that never ran
   from one that does not exist, and the result document's contract refuses an empty histogram on this census by name. The keys
   are computed (door tokens off `ENDPOINT_DOORS`, through the value entry), not field names, which `json_buf_key`'s
   literal rule keeps for fields. The comma is a latch, not the loop index, because the loop starts one past
   `EPD_UNSTATED`. The identity is this loop's sum against endpoint_surface_census's
   count; engine/build.mjs re-checks it against the emitted document. */
char *endpoint_door_hist_json(void) {
    JsonBuf b = JSON_BUF_AT_REST;
    long n[EPD_COUNT];
    long assets, emitted, pre_program, sum = 0;
    int wrote_one = 0, d, i;

    memset(n, 0, sizeof n);
    for (i = 0; i < g_eps_n; i++) {
        /* The range is re-asserted at the read, because the subscript is on the next line and the mint's check is
           compiled out of release: an out-of-range door would write outside this array. In release
           `endpoint_door_token` still refuses the record at the emit, so nothing publishes a fabricated door; this
           keeps the frame intact on the way. */
        DCHECKF(g_eps[i].door > EPD_UNSTATED && g_eps[i].door < EPD_COUNT,
                "an @H record reached the door census carrying the door %d, which is none of endpoint.h's "
                "ENDPOINT_DOORS — the mint refuses an unstated door, so this record bypassed the mint's "
                "check", g_eps[i].door);
        n[g_eps[i].door]++;
    }
    endpoint_surface_census(&assets, &emitted, &pre_program);

    json_buf_raw(&b, "{");
    for (d = EPD_UNSTATED + 1; d < EPD_COUNT; d++) {
        if (wrote_one) json_buf_raw(&b, ",");
        wrote_one = 1;
        json_buf_str(&b, endpoint_door_token(d));
        json_buf_raw(&b, ":");
        edge_num(&b, n[d]);
        sum += n[d];
    }
    json_buf_raw(&b, "}");
    DCHECKF(sum == emitted,
            "the @H surface's per-door counts sum to %ld against the %ld rows it emits — the doors partition the "
            "emitted surface", sum, emitted);
    return json_buf_take(&b);
}

/* The same surface partitioned by whether the run had determined the address and whose unknown it rests on
   (endpoint.h has each class's claim and why there is no unstated member). `unknown` is the addresses reached
   holding a value the run had not determined and resting on an unknown supplied outside this engine;
   `unknown-unproven` and `origin-undetermined` are undetermined otherwise; `concrete` and `source-determined` are
   the determined rest. A second observation, not a coarsening of the door row: it is keyed on a property of the
   address value no door implies either way (`link-element` is reached by determined and tainted addresses alike).
   A separate walk, so one walk drifting is a loud identity failure. The subscript is re-asserted, though the token
   speller is a CHECK, because this line indexes the array before any speller runs; both sides are this codebase's
   own. Three facts about the list's order are asserted, since the record's merge is a max over it and a later diff
   can break the order without going out of range: `EPA_CONCRETE` is the low end (the identity element the `memset`
   leaves); `EPA_UNKNOWN` the high end (a member above it would let a max carry a record out of the class Q2
   reads); and the determined members are a prefix (below). */
char *endpoint_address_hist_json(void) {
    JsonBuf b = JSON_BUF_AT_REST;
    long n[EPA_COUNT];
    long assets, emitted, pre_program, sum = 0;
    int c, i;

    DCHECK(EPA_CONCRETE == 0,
           "endpoint.h's ENDPOINT_ADDRESS_CLASSES does not begin with the member that proves nothing — the record's "
           "merge is a maximum over this order and `memset` leaves a fresh record at 0, so 0 must make no claim");
    DCHECK(EPA_UNKNOWN == EPA_COUNT - 1,
           "endpoint.h's ENDPOINT_ADDRESS_CLASSES does not end with EPA_UNKNOWN — Q2 is `cls == EPA_UNKNOWN` and "
           "the merge is a maximum over this order, so a member above it would let a later sighting carry a record "
           "out of the class Q2 reads");
    /* The third fact, which the two ends cannot see: the list's two predicates are asked of one stored member, and
       with more than one undetermined member Q1 is spelled as a threshold (`cls <= EPA_SOURCE_DETERMINED`), which
       is correct only while the determined members are a prefix. A determined member added above an undetermined
       one would satisfy both end asserts, keep every count summing, and make Q1 answer determined for a row no
       path determined. */
    DCHECK(EPA_SOURCE_DETERMINED < EPA_UNKNOWN_UNPROVEN,
           "endpoint.h's ENDPOINT_ADDRESS_CLASSES does not hold its determined members as a prefix — consumers read "
           "determination as the threshold `cls <= EPA_SOURCE_DETERMINED`");
    memset(n, 0, sizeof n);
    for (i = 0; i < g_eps_n; i++) {
        DCHECKF(g_eps[i].addr_class >= 0 && g_eps[i].addr_class < EPA_COUNT,
                "an @H record reached the address-class census carrying the class %d, which is none of endpoint.h's "
                "ENDPOINT_ADDRESS_CLASSES — the mint writes this field from `address_class_of`, which returns a "
                "member on every arm, so something else wrote it", g_eps[i].addr_class);
        n[g_eps[i].addr_class]++;
    }
    endpoint_surface_census(&assets, &emitted, &pre_program);

    /* Every class is emitted including zeroes: an absent `unknown` is an instrument that stopped writing the class,
       while an `unknown` of 0 is the run answering. */
    json_buf_raw(&b, "{");
    for (c = 0; c < EPA_COUNT; c++) {
        if (c) json_buf_raw(&b, ",");
        json_buf_str(&b, endpoint_address_class_token(c));
        json_buf_raw(&b, ":");
        edge_num(&b, n[c]);
        sum += n[c];
    }
    json_buf_raw(&b, "}");
    DCHECKF(sum == emitted,
            "the @H surface's per-address-class counts sum to %ld against the %ld rows it emits — the classes "
            "partition the emitted surface", sum, emitted);
    return json_buf_take(&b);
}

/* The same surface partitioned by witness class (endpoint.h has each member's claim), a separate walk for
   `endpoint_address_hist_json`'s reason. This list is ordered and the record's merge is a max over it, so a later
   diff can break the order
   without going out of range; `EPW_UNASKED` is the identity element the `memset` leaves, so it must be the lowest
   member or a merge could lower a record that had already read something. */
char *endpoint_witness_hist_json(void) {
    JsonBuf b = JSON_BUF_AT_REST;
    long n[EPW_COUNT];
    long assets, emitted, pre_program, sum = 0;
    int c, i;

    DCHECK(EPW_UNASKED == 0,
           "endpoint.h's ENDPOINT_WITNESS_CLASSES does not begin with the member that proves nothing — the record's "
           "merge is a maximum over this order and `memset` leaves a fresh record at 0, so 0 must make no claim");
    memset(n, 0, sizeof n);
    for (i = 0; i < g_eps_n; i++) {
        DCHECKF(g_eps[i].witness_class >= 0 && g_eps[i].witness_class < EPW_COUNT,
                "an @H record reached the witness census carrying the class %d, which is none of endpoint.h's "
                "ENDPOINT_WITNESS_CLASSES — the mint writes this field from `witness_class_now`, which returns one "
                "of three members, so something else wrote it", g_eps[i].witness_class);
        n[g_eps[i].witness_class]++;
    }
    endpoint_surface_census(&assets, &emitted, &pre_program);

    /* Every class is emitted including zeroes, and here the two states take opposite work: an absent `may-rest-on`
       is an instrument that stopped writing the field, while a zero is a run on which no address was composed by a
       path that had pinned anything, which sends the next diff to the solver rather than to the pin. */
    json_buf_raw(&b, "{");
    for (c = 0; c < EPW_COUNT; c++) {
        if (c) json_buf_raw(&b, ",");
        json_buf_str(&b, endpoint_witness_class_token(c));
        json_buf_raw(&b, ":");
        edge_num(&b, n[c]);
        sum += n[c];
    }
    json_buf_raw(&b, "}");
    DCHECKF(sum == emitted,
            "the @H surface's per-witness-class counts sum to %ld against the %ld rows it emits — the three classes "
            "partition the emitted surface", sum, emitted);
    return json_buf_take(&b);
}

/* The stage arms the partition is made of, summed once for the identity and written once for the document. */
static long edge_stage_sum(const EndpointEdge *e) {
    long sum = 0;
    int i;

    for (i = 0; i < e->stage_n; i++) sum += e->died[i];
    return sum;
}

/* The one identity about every edge's own teardown, asserted where both terms are in hand; the other relations
   differ between the two machines, and each emitter states its own with its reason. The two sides are raised in the
   two arms of one teardown, so they part exactly when a third way out is added without classifying the state it
   lets go. It survives the deep-fork copy that defeats every other relation here, because a copy gets its own
   teardown, which raises one arm like any other. */
static void edge_partition(const EndpointEdge *e, const char *who, long sum) {
    DCHECKF(sum + e->freed_reached == e->freed,
            "the %s edge's torn-down states do not sum over their two arms (%ld by stage plus %ld whose construction "
            "completed, against %ld freed) — a total that moves without an arm is a third arm added above them",
            who, sum, e->freed_reached, e->freed);
}

/* One arm per stage, every one emitted including zeroes, absent.c's rule for its histograms: a stage of 0 is then
   the positive statement that no construction died there, and the result document's contract refuses an empty histogram on
   this census by name. The key is a stage label, another component's declaration, so it goes through the value
   entry rather than `json_buf_key`, and that entry escapes, which these labels need: they quote the standards'
   `"no-cors"`, `init["body"]` and `"fetching req"`, and a raw write would end the JSON string early. */
static void edge_stage_hist(JsonBuf *b, const EndpointEdge *e) {
    int i;

    json_buf_raw(b, "{");
    for (i = 0; i < e->stage_n; i++) {
        if (i) json_buf_raw(b, ",");
        json_buf_str(b, e->steps[i]);
        json_buf_raw(b, ":");
        edge_num(b, e->died[i]);
    }
    json_buf_raw(b, "}");
}

/* The fetch edge's rows, declared in solver/metrics/fetch_edge.def, as a splice for `_cold`. */
char *endpoint_fetch_edge_rows(void) {
    JsonBuf hist = JSON_BUF_AT_REST;
    char *died, *rows, *out;
    long sum = 0;

    if (!g_fetch_edge.steps) {
        /* No rows at all, a different document from zeroes and the honest one: a host that installs no fetch runs
           no fetch machine, so there is no population, and an absent count is a different fact from a zero. The
           empty string rather than `{}`, because these are rows spliced into the census above, so the absent form
           is the absence of the rows and of the comma before them. */
        METRIC_ABSENT(fetch_named);
        METRIC_ABSENT(fetch_named_typeof);
        METRIC_ABSENT(fetch_named_prop);
        METRIC_ABSENT(fetch_called);
        METRIC_ABSENT(fetch_began);
        METRIC_ABSENT(fetch_offered);
        METRIC_ABSENT(fetch_freed);
        METRIC_ABSENT(fetch_freed_offered);
        METRIC_ABSENT(fetch_died_at);
        return metrics_family_members_text(METRIC_FAMILY_FETCH_EDGE);
    }
    sum = edge_stage_sum(&g_fetch_edge);
    edge_partition(&g_fetch_edge, "fetch", sum);
    /* The containment that ties this census to the rows it sits beside, assertable only here: every offer is
       followed by an endpoint_record call that raises `g_asks` before any gate, so the fetch edge's offers are
       contained in this surface's asks and the slack is every other door (core/xhr's, the markup inventory's,
       the reply decoder's) — the fetch edge's share of the ask population. The two are raised in two files at
       two events, so they part company when an offer is raised without the record call under it. */
    DCHECKF(g_fetch_edge.reached <= g_asks,
            "the fetch edge offered this surface more addresses (%ld) than the surface counted asks (%ld) — the "
            "offer is raised just before endpoint_record, which raises the ask total before its gate, so this is an "
            "offer with no record call under it",
            g_fetch_edge.reached, g_asks);
    /* The one relation `began` has to the call row, and it is a presence relation. Every world that began
       descends from a world that entered core/idl_args.c's stage 0, but a fork in the conversions gives each
       sibling its own begin against that one call (see the struct), so `began <= called` is not an identity
       and `called - began` is not the count of calls that died in the conversions. */
    DCHECKF(g_fetch_edge.began == 0 || g_fetch_edge.called > 0,
            "the fetch edge counted constructions that began (%ld) with no call ever entering the hosting "
            "machine's prologue (%ld) — every begin descends from a stage-0 entry, so this is the member body "
            "reached by something other than core/idl_args.c's machine",
            g_fetch_edge.began, g_fetch_edge.called);
    edge_stage_hist(&hist, &g_fetch_edge);
    died = json_buf_take(&hist);
    METRIC_SET(fetch_named, g_fetch_edge.named);
    METRIC_SET(fetch_named_typeof, g_fetch_edge.named_typeof);
    METRIC_SET(fetch_named_prop, g_fetch_edge.named_prop);
    METRIC_SET(fetch_called, g_fetch_edge.called);
    METRIC_SET(fetch_began, g_fetch_edge.began);
    METRIC_SET(fetch_offered, g_fetch_edge.reached);
    METRIC_SET(fetch_freed, g_fetch_edge.freed);
    METRIC_SET(fetch_freed_offered, g_fetch_edge.freed_reached);
    /* A refused histogram or row text makes the splice absent, the family's decisions forgotten all the same. */
    if (died) METRIC_SET_OBJECT(fetch_died_at, died);
    else METRIC_ABSENT(fetch_died_at);
    rows = metrics_family_members_text(METRIC_FAMILY_FETCH_EDGE);
    out = died && rows ? composef(",%s", rows) : NULL;
    free(died);
    free(rows);
    return out;
}

/* The other edge's rows, declared in solver/metrics/xhr_edge.def; endpoint.h states what each is, which
   identities close over them, that the stage arms are a partition and not a ladder, and why there is no
   relation between the placement row and the offer row. */
char *endpoint_xhr_edge_rows(void) {
    JsonBuf hist = JSON_BUF_AT_REST;
    char *died, *rows, *out;
    long sum = 0;

    /* The cross-check before the absent arm, because the absent arm returns: an offer at this edge's door with its
       send machine never declared is core/xhr recording an endpoint in a session whose own xhr_init did not run,
       which would publish this edge's share of `epAsks` with no census under it, as an absence. */
    DCHECKF(g_xhr_offered == 0 || g_xhr_edge.steps != NULL,
            "the XHR edge offered this surface %ld addresses with no send machine declared to it — xhr_init declares "
            "the machine before any send runs, so these records came from a component this census was not told about",
            g_xhr_offered);
    if (!g_xhr_edge.steps) {
        /* No rows at all, for the fetch edge's absent arm's reason: a host that installs no XMLHttpRequest runs no
           send machine. The empty string, not `{}`, for the splice. */
        METRIC_ABSENT(xhr_named);
        METRIC_ABSENT(xhr_named_typeof);
        METRIC_ABSENT(xhr_named_prop);
        METRIC_ABSENT(xhr_called);
        METRIC_ABSENT(xhr_began);
        METRIC_ABSENT(xhr_placed);
        METRIC_ABSENT(xhr_offered);
        METRIC_ABSENT(xhr_freed);
        METRIC_ABSENT(xhr_freed_placed);
        METRIC_ABSENT(xhr_died_at);
        return metrics_family_members_text(METRIC_FAMILY_XHR_EDGE);
    }
    sum = edge_stage_sum(&g_xhr_edge);
    edge_partition(&g_xhr_edge, "xhr send", sum);
    /* There is no `freed_placed <= placed` here, a fact about this machine: a step state is byte-copied at a deep
       fork and the copy inherits `placed`, so two copies file against one placement, and unlike core/fetch
       `XHR_SEND_DECL` declares no `unforkable`. It is ordinary: §3.5.6's synchronous arm sets `placed` and then
       parks inside its call to the lifecycle machine, which fires `readystatechange` and `progress` at the page's
       own listeners, page code at a depth where the send frame is live and forkable. So the two rows are read as
       two facts rather than subtracted. */
    /* The containment this edge does have is over the offer row, not the placement, which is one machine short of
       the door (endpoint.h): every offer is raised on the line before an endpoint_record call that raises `g_asks`
       before its gate, so this edge's offers are contained in the surface's asks, the slack being every other
       door. */
    DCHECKF(g_xhr_offered <= g_asks,
            "the XHR edge offered this surface more addresses (%ld) than the surface counted asks (%ld) — the offer "
            "is raised just before endpoint_record, which raises the ask total before its gate, so this is an offer "
            "with no record call under it",
            g_xhr_offered, g_asks);
    edge_stage_hist(&hist, &g_xhr_edge);
    died = json_buf_take(&hist);
    METRIC_SET(xhr_named, g_xhr_edge.named);
    METRIC_SET(xhr_named_typeof, g_xhr_edge.named_typeof);
    METRIC_SET(xhr_named_prop, g_xhr_edge.named_prop);
    METRIC_SET(xhr_called, g_xhr_edge.called);
    METRIC_SET(xhr_began, g_xhr_edge.began);
    METRIC_SET(xhr_placed, g_xhr_edge.reached);
    METRIC_SET(xhr_offered, g_xhr_offered);
    METRIC_SET(xhr_freed, g_xhr_edge.freed);
    METRIC_SET(xhr_freed_placed, g_xhr_edge.freed_reached);
    /* A refused histogram or row text makes the splice absent, the family's decisions forgotten all the same. */
    if (died) METRIC_SET_OBJECT(xhr_died_at, died);
    else METRIC_ABSENT(xhr_died_at);
    rows = metrics_family_members_text(METRIC_FAMILY_XHR_EDGE);
    out = died && rows ? composef(",%s", rows) : NULL;
    free(died);
    free(rows);
    return out;
}

/* Serialize the @H surface directly to a JSON string in C (caller frees), with core/json_buf.h's writer. */
/* One record's row (endpoint.h's record keys), `identity` first: solver/novelty.h's spelling of the record's
   identity, which keys the row in the trusted zone's store. */
/* A record's row, with its witnesses for the surface document (`whole`) and without them for a take page. */
static void endpoint_row_json(JsonBuf *b, const Endpoint *e, int whole) {
    char id[NOVELTY_ID_TEXT];

    novelty_id_spell(id, sizeof id, NOVELTY_ENDPOINT, e->id);
    json_buf_raw(b, "{"); json_buf_key(b, "identity"); json_buf_str(b, id);
    json_buf_raw(b, ","); json_buf_key(b, "method"); json_buf_str(b, e->method);
    json_buf_raw(b, ","); json_buf_key(b, "url"); json_buf_str(b, e->path);
    /* And the same path as its spans, a hole's carrying the root of the unknowns it spells (a string, or `false`
       where none entered through a minted source) and whether an attacker source is among them. */
    json_buf_raw(b, ","); json_buf_key(b, "addressSpans"); json_buf_raw(b, "[");
    {
        size_t at = 0;

        for (int j = 0; j < e->spans.n; j++) {
            const EpSpan *sp = &e->spans.s[j];
            size_t n = strlen(sp->text);

            DCHECK(!strncmp(e->path + at, sp->text, n),
                   "an address's spans do not spell its path — path_scan writes both from one walk");
            at += n;
            json_buf_raw(b, j ? ",{" : "{"); json_buf_key(b, "text"); json_buf_str(b, sp->text);
            if (sp->hole) {
                json_buf_raw(b, ","); json_buf_key(b, "root");
                if (sp->root) json_buf_str(b, sp->root); else json_buf_raw(b, "false");
                json_buf_raw(b, ","); json_buf_key(b, "attackerSource");
                json_buf_raw(b, concolic_root_attackers_any(sp->root) ? "true" : "false");
            }
            json_buf_raw(b, "}");
        }
        DCHECK(e->path[at] == 0, "an address's spans stop short of its path — path_scan writes both from one walk");
    }
    json_buf_raw(b, "]");
    DCHECK(!e->body_node || !e->body_b64, "one request body was recorded as a structure and as bytes no reader took");
    if (e->body_mime) { json_buf_raw(b, ","); json_buf_key(b, "bodyMime"); json_buf_str(b, e->body_mime); }
    if (e->body_b64) { json_buf_raw(b, ","); json_buf_key(b, "bodyBase64"); json_buf_str(b, e->body_b64); }
    if (e->body_node) {
        json_buf_raw(b, ","); json_buf_key(b, "body");
        body_node_json(b, e->body_encoding, e->body_node);
    }
    json_buf_raw(b, ","); json_buf_key(b, "kind"); json_buf_str(b, endpoint_kind_token(endpoint_kind(e)));
    json_buf_raw(b, ","); json_buf_key(b, "operations"); json_buf_raw(b, "[");
    for (int j = 0; j < e->ops.n; j++) {
        json_buf_raw(b, j ? ",{" : "{"); json_buf_key(b, "member"); json_buf_str(b, e->ops.op[j].member);
        json_buf_raw(b, ","); json_buf_key(b, "value"); json_buf_str(b, e->ops.op[j].value);
        json_buf_raw(b, "}");
    }
    json_buf_raw(b, "]");
    json_buf_raw(b, ","); json_buf_key(b, "sightings"); json_buf_printf(b, "%ld", e->sightings);
    json_buf_raw(b, ","); json_buf_key(b, "documents"); json_buf_raw(b, "[");
    for (int j = 0; j < e->ndocs; j++) {
        if (j) json_buf_raw(b, ",");
        json_buf_str(b, world_doc_name(e->docs[j]));
    }
    json_buf_raw(b, "]");
    json_buf_raw(b, ","); json_buf_key(b, "resolved");
    if (e->resolved) json_buf_str(b, e->resolved); else json_buf_raw(b, "null");
    /* And what this record is evidence of, always, in the three words the pending line spells, through
       solver/engine.h's `engine_provenance_token`, so a zone reading both about one app meets one vocabulary.
       No absence-is-the-statement here, unlike `excludes` and `bounds`: the three words cover every way this
       engine comes to know an address, so a silent grade would be read as `observed`, the strongest. */
    json_buf_raw(b, ","); json_buf_key(b, "provenance");
    json_buf_str(b, engine_provenance_token(e->prov));
    /* …and whose act the sighting was, always: a boolean the zone folds per method (endpoint.h). */
    json_buf_raw(b, ","); json_buf_key(b, "driven");
    json_buf_raw(b, e->driven ? "true" : "false");
    /* And which mechanism composed the address (`door`, exhaustive over the ways an address reaches this
       surface: endpoint.h derives the list from this file's call sites) and whether the page's code had run
       when it did (`mintedAt`), on every row: `epEmitted - epPreProgram` bounds how many addresses forced
       execution contributed and names none, while per row the surface partitions directly. `mintedAt` is a
       proxy for the markup door in the flattering direction: a `<head>` whose first `<script src>` runs before
       the parser reaches a `<link>` below it mints that link post-program. Each histogram is one population at
       one moment, the array whose length is the `endpoints` figure, and sums to it. */
    json_buf_raw(b, ","); json_buf_key(b, "door");
    json_buf_str(b, endpoint_door_token(e->door));
    json_buf_raw(b, ","); json_buf_key(b, "mintedAt");
    json_buf_str(b, e->pre_program ? "pre-program" : "post-program");
    /* And the third fact about the sighting, which neither of those implies: whether the run had determined the
       address and whose unknown it rests on (a literal chunk URL through `module-import` and
       `/api/{location.hash}` through `fetch` share no class). The whose fact is in this one word rather than a
       column of its own. Written on every row in every build, so a consumer's `(unstated)` bucket stays a fact
       about the build (endpoint.h). */
    json_buf_raw(b, ","); json_buf_key(b, "addressClass");
    json_buf_str(b, endpoint_address_class_token(e->addr_class));
    /* And whether the address may rest on bytes this engine chose (endpoint.h's ENDPOINT_WITNESS_CLASSES), a
       may beside the class, adjacent so the pair is legible per row. Written on every row in every build. */
    json_buf_raw(b, ","); json_buf_key(b, "witnessClass");
    json_buf_str(b, endpoint_witness_class_token(e->witness_class));
    if (whole) { json_buf_raw(b, ","); json_buf_key(b, "witness"); witness_json(b, e); }
    /* And the root the address class was derived from (`concolic_root_c`), the per-row observation a reader
       checks the class's whose narrowing against; it reads the root, not the display shape, since whose unknown
       it is is a fact about the root. Three JSON types, each a positive statement: `null` where the class says
       no sighting held a concolic address, `false` where one did and its bytes entered through nothing this
       engine minted as a source, else a string naming the sources. The types discriminate, not a token, since a
       root may be composed from a name the page chose. No verdict reads this string: the class reads whose
       through `concolic_root_whose_any`.
       Named residual. Not covered: the root, and each span's, is that of the sighting whose class the record
       carries, so a second sighting's different root at the same class is recorded nowhere. Next diff builds: the union of roots,
       spelled in solver/concolic.c beside `derived_root_join`. Absence shows as: this column moving between two
       runs of one artifact over one document. */
    json_buf_raw(b, ","); json_buf_key(b, "addressRoot");
    if (e->addr_class == EPA_CONCRETE)   json_buf_raw(b, "null");
    else if (!e->addr_root)              json_buf_raw(b, "false");
    else                                 json_buf_str(b, e->addr_root);
    json_buf_raw(b, ","); json_buf_key(b, "attackerPart"); endpoint_part_json(b, e);
    json_buf_raw(b, ","); json_buf_key(b, "attackerRooted");
    if (!endpoint_marked(e)) json_buf_raw(b, "false");
    else {
        json_buf_raw(b, "{");
        if (e->atk_addr_root) {
            json_buf_key(b, "address"); json_buf_str(b, e->atk_addr_root); json_buf_raw(b, ",");
        }
        if (e->natk_hdrs) {
            json_buf_key(b, "headers"); json_buf_raw(b, "{");
            for (int j = 0; j < e->natk_hdrs; j++) {
                if (j) json_buf_raw(b, ",");
                json_buf_str(b, e->atk_hdrs[j].name);   /* a header name is data, as in `headers` below */
                json_buf_raw(b, ":");
                json_buf_str(b, e->atk_hdrs[j].root);
            }
            json_buf_raw(b, "},");
        }
        if (e->natk_body) {
            json_buf_key(b, "body"); json_buf_raw(b, "[");
            for (int j = 0; j < e->natk_body; j++) {
                if (j) json_buf_raw(b, ",");
                json_buf_str(b, e->atk_body_roots[j]);
            }
            json_buf_raw(b, "],");
        }
        json_buf_key(b, "victimAct"); json_buf_raw(b, e->atk_victim_act ? "true" : "false");
        json_buf_raw(b, "}");
    }
    DCHECK(endpoint_marked(e) == (e->natk_deliveries > 0),
           "a record's mark and its deliveries disagree about whether a sighting marked it");
    DCHECK(e->creds_seen && e->dest_seen, "a record states no sighting's credentials mode or destination");
    json_buf_raw(b, ","); json_buf_key(b, "credentials"); json_buf_raw(b, "[");
    for (int c = FETCH_CREDENTIALS_UNPLACED, first = 1; c <= FETCH_CREDENTIALS_INCLUDE; c++) {
        if (!(e->creds_seen & (1u << c))) continue;
        if (!first) json_buf_raw(b, ",");
        first = 0;
        if (c == FETCH_CREDENTIALS_UNPLACED) json_buf_raw(b, "null");
        else json_buf_str(b, fetch_credentials_token((FetchCredentialsMode)c));
    }
    json_buf_raw(b, "]");
    json_buf_raw(b, ","); json_buf_key(b, "destinations"); json_buf_raw(b, "[");
    for (int d = EPDST_SAME_ORIGIN, first = 1; d <= EPDST_UNKNOWN; d++) {
        if (!(e->dest_seen & (1u << d))) continue;
        if (!first) json_buf_raw(b, ",");
        first = 0;
        json_buf_str(b, ep_dest_token[d]);
    }
    json_buf_raw(b, "]");
    json_buf_raw(b, ","); json_buf_key(b, "attackerNeeds");
    if (!e->natk_deliveries) json_buf_raw(b, "false");
    else {
        json_buf_raw(b, "{"); json_buf_key(b, "common"); json_buf_raw(b, e->atk_common ? "true" : "false");
        json_buf_raw(b, ","); json_buf_key(b, "deliveries"); json_buf_raw(b, "[");
        for (int k = 0; k < e->natk_deliveries; k++) {
            if (k) json_buf_raw(b, ",");
            json_buf_raw(b, e->atk_deliveries[k]);
        }
        json_buf_raw(b, "]}");
    }
    json_buf_raw(b, ","); json_buf_key(b, "inputClass");
    if (!e->inp_asked) json_buf_raw(b, "null");
    else {
        json_buf_raw(b, "[");
        for (int k = 0; k < e->ninp; k++) {
            CHECK(e->inp[k].cls >= CONCOLIC_INPUT_ANY && e->inp[k].cls <= CONCOLIC_INPUT_EXACT,
                  "endpoint: a record states an input class outside concolic.h's four");
            DCHECK(k == 0 || strcmp(e->inp[k - 1].src, e->inp[k].src) < 0,
                   "a record's input classes are not sorted by source, or name one source twice");
            if (k) json_buf_raw(b, ",");
            json_buf_raw(b, "{"); json_buf_key(b, "source"); json_buf_str(b, e->inp[k].src);
            json_buf_raw(b, ","); json_buf_key(b, "class"); json_buf_str(b, concolic_input_token((ConcolicInputClass)e->inp[k].cls));
            json_buf_raw(b, "}");
        }
        json_buf_raw(b, "]");
    }
    json_buf_raw(b, ","); json_buf_key(b, "assumes");
    if (!e->asm_asked) json_buf_raw(b, "null");
    else {
        json_buf_raw(b, "[");
        for (int k = 0; k < e->nasm; k++) {
            if (k) json_buf_raw(b, ",");
            set_ref_json(b, e->asets[k].stated);
        }
        json_buf_raw(b, "]");
    }
    json_buf_raw(b, ","); json_buf_key(b, "params"); json_buf_raw(b, "[");
    for (int j = 0, first = 1; j < e->np; j++) {
        if (e->params[j].loc == EP_BODY) continue;   /* a name of the record's identity, whose value `body` states */
        if (!first) json_buf_raw(b, ",");
        first = 0;
        json_buf_raw(b, "{"); json_buf_key(b, "name"); json_buf_str(b, e->params[j].name);
        /* A CHECK, not a DCHECK, because the subscript is on the next line in every build: `ep_loc_name` is a
           three-element table, and an out-of-range read would hand `json_buf_str` a pointer assembled from
           whatever the link placed after it (check.h: the wasm build does not fault on that), emitting a
           plausible location token in the @H record. */
        CHECK(e->params[j].loc == EP_QUERY || e->params[j].loc == EP_PATH || e->params[j].loc == EP_BODY,
              "engine: an endpoint param carries a location this surface has no name for — the enum and "
              "its name table are read together at exactly this line, so one grown without the other "
              "would index outside a three-entry table and emit whatever that address holds as the "
              "param's location");
        json_buf_raw(b, ","); json_buf_key(b, "location"); json_buf_str(b, ep_loc_name[e->params[j].loc]);
        /* And whether this param's value ever named a hole, always, for `provenance`'s reason: the two words are
           exhaustive over the ways a value reaches this surface. It makes the silences below readable:
           `excludes` absent says no equality gate over this hole took its false arm on every path, which
           presupposes a hole; with no hole, all four domain reads were skipped at the mint and the same absence
           means the param is a literal. Two words, not a boolean, for `mintedAt`'s reason: a consumer will meet
           params from a build older than this key, and lib/learn.js reads the absence as `unstated`
           (host/zone/src/egress_policy.rs's word for an act that comes off no line). `concrete` is a value that names
           no unknown, which has no domain to look up, and `unknown` is the other. */
        json_buf_raw(b, ","); json_buf_key(b, "valueClass");
        json_buf_str(b, e->params[j].has_hole ? "unknown" : "concrete");
        json_buf_raw(b, ","); json_buf_key(b, "validValues"); json_buf_raw(b, "[");
        for (int k = 0; k < e->params[j].nvals; k++) { if (k) json_buf_raw(b, ","); json_buf_str(b, e->params[j].vals[k]); }
        json_buf_raw(b, "]");
        /* The domain, and only where one was observed: an empty array would be a third state a consumer could
           not tell from an unconstrained param, so the absence is the statement that no equality gate over this
           hole took its false arm on every path that built this request. Without it a param proved to be
           neither "admin" nor "prod" would render as one nothing tested. */
        if (e->params[j].nexcl) {
            json_buf_raw(b, ","); json_buf_key(b, "excludes"); json_buf_raw(b, "[");
            for (int k = 0; k < e->params[j].nexcl; k++) { if (k) json_buf_raw(b, ","); json_buf_str(b, e->params[j].excl[k]); }
            json_buf_raw(b, "]");
        }
        /* And the interval, in the standard's own vocabulary, only where a bound survived every observed path.
           JSON Schema Validation 2020-12 §6.2 Validation Keywords for Numeric Instances (number and integer)
           names all four: §6.2.2 "maximum" ("an inclusive upper limit"), §6.2.3 "exclusiveMaximum" ("strictly
           less than (not equal to)"), §6.2.4 "minimum" ("an inclusive lower limit") and §6.2.5
           "exclusiveMinimum" ("strictly greater than (not equal to)"). In 2020-12 each is a number; the draft-04
           boolean form (`exclusiveMinimum:true` modifying `minimum`) would read as a bound of 1. The number is
           the page's own spelling, carried from the literal the predicate compared against, so a report never
           states a number the bundle does not contain; written unquoted, since these keywords take a number,
           and every spelling here came from §6.1.6.1.20 Number::toString of a finite Number (concolic_rel_hook
           refuses the rest), a JSON number by construction. It stays a shape: nothing picks a member of the
           interval. */
        if (e->params[j].bnd.has_lo || e->params[j].bnd.has_hi) {
            int wrote = 0;
            json_buf_raw(b, ","); json_buf_key(b, "bounds"); json_buf_raw(b, "{");
            if (e->params[j].bnd.has_lo) {
                if (e->params[j].bnd.lo_incl) json_buf_key(b, "minimum"); else json_buf_key(b, "exclusiveMinimum");
                json_buf_raw(b, e->params[j].bnd.lo_txt);
                wrote = 1;
            }
            if (e->params[j].bnd.has_hi) {
                if (wrote) json_buf_raw(b, ",");
                if (e->params[j].bnd.hi_incl) json_buf_key(b, "maximum"); else json_buf_key(b, "exclusiveMaximum");
                json_buf_raw(b, e->params[j].bnd.hi_txt);
            }
            json_buf_raw(b, "}");
        }
        /* And the call predicates, in the engine's own vocabulary and deliberately not JSON Schema's. JSON
           Schema Validation 2020-12 §6.3 Validation Keywords for Strings has one keyword that could carry a
           prefix test, §6.3.3 "pattern" ("The value of this keyword MUST be a string. This string SHOULD be a
           valid regular expression, according to the ECMA-262 regular expression dialect. A string instance is
           considered valid if the regular expression matches the instance successfully. Recall: regular
           expressions are not implicitly anchored."), and it is the wrong shape: it cannot state the false arm,
           which forced multi-path produces as often as the true one; writing `^/api` for `startsWith("/api")`
           means deciding what the method means; and the translation owes an escaping rule nobody checks, since
           the page's literal may hold regex metacharacters. So what is emitted is what was observed: the method
           the page named, its arguments, and the answer the run got; `holds` is the arm, and `false` is a fact
           this flow proved. The absence is the statement, as for `excludes` and `bounds`. It stays a shape:
           nothing picks a string that satisfies the predicate. */
        if (e->params[j].npred) {
            json_buf_raw(b, ","); json_buf_key(b, "predicates"); json_buf_raw(b, "[");
            for (int k = 0; k < e->params[j].npred; k++) {
                const ConcolicPred *pr = &e->params[j].pred[k];
                if (k) json_buf_raw(b, ",");
                json_buf_raw(b, "{"); json_buf_key(b, "method"); json_buf_str(b, pr->method);
                json_buf_raw(b, ","); json_buf_key(b, "arguments"); json_buf_raw(b, "[");
                for (int a = 0; a < pr->nargs; a++) {
                    if (a) json_buf_raw(b, ",");
                    json_buf_str(b, pr->args[a]);
                }
                json_buf_raw(b, "]");
                DCHECK(pr->holds == 0 || pr->holds == 1,
                       "a call predicate reached the emission for an arm that is neither taken nor not-taken — "
                       "the arm is the fact this record carries");
                json_buf_raw(b, ","); json_buf_key(b, "holds");
                json_buf_raw(b, pr->holds ? "true" : "false");
                json_buf_raw(b, "}");
            }
            json_buf_raw(b, "]");
        }
        /* And the loose equalities that held, the fourth way a gate narrows a domain. Step 1 of §7.2.14
           IsStrictlyEqual ( x, y ) is "If SameType(x, y) is false, return false", so a `===` that held
           determined the value and it appears in `validValues`; §7.2.13 IsLooselyEqual ( x, y ) coerces, so its
           holding arm determines nothing and `concolic_pin` refuses it, and without this key the param would
           render as untested while its sibling flow's `excludes` carries the gate's other arm. Each entry is
           `{"value":<string>,"type":<string>}`: the value is the operand's §7.1.19 ToString ( arg ), which
           flattens `undefined`, `null`, `0` and `false` onto text a String operand could also be, so `type`
           separates `== undefined` (by §7.2.13 steps 2 and 3 a demand for null or undefined, for a query
           parameter a demand that it be absent) from `== "undefined"`; the word is concolic.c's report name for
           the kind. It states the predicate, not the set (the holding set depends on the token's kind, and its
           Object arm runs the page's own ToPrimitive), and invents nothing. The absence is the statement. */
        if (e->params[j].nleq) {
            json_buf_raw(b, ","); json_buf_key(b, "looselyEquals"); json_buf_raw(b, "[");
            for (int k = 0; k < e->params[j].nleq; k++) {
                const ConcolicLooseEq *lq = &e->params[j].leq[k];
                if (k) json_buf_raw(b, ",");
                json_buf_raw(b, "{"); json_buf_key(b, "value"); json_buf_str(b, lq->tok);
                json_buf_raw(b, ","); json_buf_key(b, "type");
                json_buf_str(b, concolic_lit_report_name((ConcolicLit)lq->kind));
                json_buf_raw(b, "}");
            }
            json_buf_raw(b, "]");
        }
        json_buf_raw(b, "}");
    }
    json_buf_raw(b, "]");
    /* The transport half, only when there is one: an empty requirement would read as "needs nothing" rather than
       "nothing observed". Keyed by header name, the shape the popup's Required Headers section reads. */
    if (e->nh) {
        json_buf_raw(b, ","); json_buf_key(b, "headers"); json_buf_raw(b, "{");
        for (int j = 0; j < e->nh; j++) {
            /* The one computed key in this seam, and it is not a field name: a header name is data no producer
               could declare, so it goes through the value entry, and a reader grepping json_buf_key gets the
               field contract. */
            if (j) json_buf_raw(b, ",");
            json_buf_str(b, e->hdrs[j].name);
            json_buf_raw(b, ":");
            json_buf_str(b, e->hdrs[j].value);
        }
        json_buf_raw(b, "}");
    }
    json_buf_raw(b, "}");
}

int endpoint_json_array(JsonBuf *b) {
    json_buf_raw(b, "[");
    for (int i = 0; i < g_eps_n; i++) {
        if (i) json_buf_raw(b, ",");
        endpoint_row_json(b, &g_eps[i], 1);
    }
    json_buf_raw(b, "]");
    return !b->lost;
}

/* A take page's target size: lines are added until the page holds this many bytes, and a page holds at least one
   line, whatever its size. */
enum { ENDPOINT_TAKE_PAGE = 64 * 1024 };

void endpoint_facts_json(JsonBuf *b) {
    json_buf_raw(b, "[");
    for (int i = 1; i <= assumption_log_facts_stated(); i++) {
        if (i > 1) json_buf_raw(b, ",");
        fact_json(b, i);
    }
    json_buf_raw(b, "]");
}
void endpoint_sets_json(JsonBuf *b) {
    json_buf_raw(b, "[");
    for (int i = 1; i <= assumption_log_sets_stated(); i++) {
        if (i > 1) json_buf_raw(b, ",");
        set_json(b, i);
    }
    json_buf_raw(b, "]");
}

static void take_row(JsonBuf *page, Endpoint *e) {
    e->queued = 0;
    e->stated = 1;
    endpoint_row_json(page, e, 0);
    json_buf_raw(page, "\n");
}

const char *endpoint_take(void) {
    const int facts = assumption_log_facts_stated(), sets = assumption_log_sets_stated();
    JsonBuf page = { 0 };

    free(g_take_page);
    g_take_page = NULL;
    if (g_queue_taken == g_queue_n) {
        g_queue_n = g_queue_taken = 0;
        return "";
    }
    json_buf_raw(&page, ENDPOINT_TAKE_SPELLING "\n");
    /* The log first, whole, so every number a row states is one an earlier line stated. */
    while (g_facts_stated < facts && page.n < ENDPOINT_TAKE_PAGE) {
        fact_json(&page, ++g_facts_stated);
        json_buf_raw(&page, "\n");
    }
    while (g_facts_stated == facts && g_sets_stated < sets && page.n < ENDPOINT_TAKE_PAGE) {
        set_json(&page, ++g_sets_stated);
        json_buf_raw(&page, "\n");
    }
    while (g_facts_stated == facts && g_sets_stated == sets && g_queue_taken < g_queue_n &&
           page.n < ENDPOINT_TAKE_PAGE) {
        const EndpointChange c = *EndpointQueue_at(&g_queue, g_queue_taken++);
        Endpoint *e = endpoint_at(c.ep);

        /* A record's row precedes its first witness, which its mint queues ahead of it; the row's own entry then
           finds nothing left to state. */
        if (e->queued && (c.wit < 0 || !e->stated)) take_row(&page, e);
        if (c.wit < 0) continue;
        DCHECK(e->wit[c.wit].queued, "a queued witness lost its queue flag before the take reached it");
        e->wit[c.wit].queued = 0;
        if (e->wit[c.wit].gone && !e->wit[c.wit].told) continue;   /* the zone never heard of it */
        e->wit[c.wit].told = 1;
        witness_row_json(&page, e, c.wit);
        json_buf_raw(&page, "\n");
    }
    g_take_page = json_buf_take(&page);
    CHECK(g_take_page, "endpoint: OOM composing the zone's take page");
    return g_take_page;
}

void endpoint_free(void) {
    for (int i = 0; i < g_eps_n; i++) {
        free(g_eps[i].method); free(g_eps[i].path);
        /* The body fields freed where every other owned field is: a struct copied or freed field by field creates
           an obligation at every such site, which a field added to one and not the other silently breaks. */
        body_node_free(g_eps[i].body_node);
        free(g_eps[i].body_mime); free(g_eps[i].body_b64);
        operations_free(&g_eps[i].ops);
        free(g_eps[i].addr_root);
        spans_free(&g_eps[i].spans);
        free(g_eps[i].resolved);
        free(g_eps[i].docs);
        free(g_eps[i].atk_addr_root);
        for (int j = 0; j < g_eps[i].natk_body; j++) free(g_eps[i].atk_body_roots[j]);
        free(g_eps[i].atk_body_roots);
        for (int j = 0; j < g_eps[i].natk_hdrs; j++) {
            free(g_eps[i].atk_hdrs[j].name);
            free(g_eps[i].atk_hdrs[j].root);
        }
        free(g_eps[i].atk_hdrs);
        for (int k = 0; k < g_eps[i].natk_deliveries; k++) free(g_eps[i].atk_deliveries[k]);
        for (int k = 0; k < g_eps[i].ntriggers; k++) free(g_eps[i].triggers[k]);
        free(g_eps[i].triggers);
        free(g_eps[i].atk_deliveries);
        for (int k = 0; k < g_eps[i].nasm; k++) assume_set_free(&g_eps[i].asets[k]);
        free(g_eps[i].asets);
        for (int k = 0; k < g_eps[i].ninp; k++) free(g_eps[i].inp[k].src);
        free(g_eps[i].inp);
        for (int j = 0; j < g_eps[i].np; j++) {
            free(g_eps[i].params[j].name);
            for (int k = 0; k < g_eps[i].params[j].nvals; k++) free(g_eps[i].params[j].vals[k]);
            free(g_eps[i].params[j].vals);
            for (int k = 0; k < g_eps[i].params[j].nexcl; k++) free(g_eps[i].params[j].excl[k]);
            free(g_eps[i].params[j].excl);
            param_bound_free(&g_eps[i].params[j].bnd);
            param_pred_free(g_eps[i].params[j].pred, g_eps[i].params[j].npred);
            param_leq_free(g_eps[i].params[j].leq, g_eps[i].params[j].nleq);
        }
        free(g_eps[i].params);
        for (int j = 0; j < g_eps[i].nh; j++) { free(g_eps[i].hdrs[j].name); free(g_eps[i].hdrs[j].value); }
        free(g_eps[i].hdrs);
        for (int j = 0; j < g_eps[i].nwit; j++) witness_free(&g_eps[i].wit[j]);
        free(g_eps[i].wit);
        free(g_eps[i].least);
    }
    free(g_eps); g_eps = NULL; g_eps_n = g_eps_cap = 0;
    hash_index_free(&g_eps_by_id);
    hash_index_free(&g_eps_by_path);
    for (int i = 1; i <= g_spelt_index.n; i++) { free(spelt_at(i)->text); free(spelt_at(i)->base); }
    SpeltRows_free(&g_spelt);
    hash_index_free(&g_spelt_index);
    ShownRows_free(&g_shown);
    hash_index_free(&g_shown_index);
    WeighedRows_free(&g_weighed);
    hash_index_free(&g_weighed_index);
    EndpointQueue_free(&g_queue); g_queue_n = g_queue_taken = 0;
    g_facts_stated = g_sets_stated = 0;
    free(g_take_page); g_take_page = NULL;
    for (int i = 0; i < g_verified_n; i++) {
        free(g_verified[i].key); free(g_verified[i].attack); free(g_verified[i].recipe);
    }
    free(g_verified); g_verified = NULL; g_verified_n = g_verified_cap = 0;
    hash_index_free(&g_verified_index);
    /* And the ask counters beside the array they are a fact about. One process runs many sessions and this is the
       per-session teardown (solver/engine.c resets its own per-session rows on the line that calls this), so a
       standing count would report a previous document's asks under this one's name, in the flattering direction
       (`asks > preProgram` says running code composed a request). The mint arm is reset with `g_eps_n` because the
       identity between them is asserted on every read of the surface. */
    g_asks = g_asks_pre_program = g_ask_suppressed = g_ask_merged = g_ask_minted = 0;
    g_ask_origin_finding = g_ask_origin_driven = 0;
    g_ask_merged_pre_program = 0;
    /* And what the next session would be grading against, taken here, where the scopes part: this resets this
       file's program-state boundary and the engine's stays, the latch is the difference, and the door asserts on
       it at the first ask. */
    g_boundary_spent = engine_any_program_started();
    /* And the host edges' rows, for the same reason: they are read against the ask rows above, so they must share
       their scope; edge_release gives each array back and lets each table go (see it). */
    edge_release(&g_fetch_edge);
    edge_release(&g_xhr_edge);
    g_xhr_offered = 0;
}
