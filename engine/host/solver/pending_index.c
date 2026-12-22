/* The frontier's outstanding requests — see pending_index.h. */
#include "solver/pending_index.h"
#include "solver/pending.h"   /* the session's context; this file allocates no realm state of its own */
#include "check.h"

#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include "solver/reclaim.h"

/* A record some register names, or the zone still owes. Being named and being outstanding are two lifetimes: a
   record is named from its push until its last register lets it go, and outstanding (`live`) from its push until its
   answer or refusal, or its last naming where it was never keyed; the member stands while either holds.
   `namers` counts the registers, and the written stubs' bytes, that name it. `readers` is those of them whose flow
   can still read the fields that hold its heap: every one but an unwritten stub's register, whose rebuild reads
   the record's id, slot and due point alone.
   `rec` is a reference while `live`, since the zone's answer is written on it, and borrowed otherwise, since a
   namer holds one. `node` is NULL until the record carries both halves of its identity. */
typedef struct PendIndexMember {
    JSValue                 rec;
    int                     namers, readers;
    bool                    live;
    PendIndexNode          *node;
    struct PendIndexMember *hnext;  /* the by-record chain */
#if APICLIENT_DEV
    int                     counted, counted_readers;   /* pending_index_audit's recount */
#endif
} PendIndexMember;

/* A REQUEST — the (method, url) pair the reply seam is keyed on (engine.h), with the records still parked on it.
   IT OUTLIVES ITS MEMBERS. `answered` is a lifetime count of the pair's answers, read only into
   engine_provide's message. The count of distinct pairs a session issues
   is the endpoint surface, which this engine already keeps whole. */
struct PendIndexNode {
    char             *method;
    char             *mode;    /* Fetch §2.2.5's request mode: two requests that differ only in it are two */
    char             *referrer_policy;
    char             *referrer;
    char             *headers;   /* the header list's digest word, or "-" */
    char             *body;      /* the body's digest word, or "-" */
    char             *occurrence;   /* the occurrence word */
    char             *url;
    uint32_t          hash;
    PendIndexMember **mem;
    int               n_mem, cap_mem;
    long              answered;
    char            **lines;   /* the join's lines for it since it last had no member; owned */
    int               n_lines, cap_lines;
    int               awaited;   /* a member was in flight when an earlier session parked it; cleared with the lines */
    PendIndexNode    *hnext;   /* the by-pair chain */
    PendIndexNode    *anext;   /* every node, in creation order — the join's walk */
};

/* TWO LOOKUPS OVER ONE SET, because the two doors ask different questions of it: the reply door has a PAIR and
   wants the records, and every membership mutation has a RECORD and wants its member. Open chaining, doubled
   when the load reaches one, which is the shape quickjs's own tables have. */
static PendIndexMember **g_by_rec;
static uint32_t          g_rec_buckets;
static uint32_t          g_rec_n;
static PendIndexNode   **g_by_pair;
static uint32_t          g_pair_buckets;
static uint32_t          g_pair_n;
static PendIndexNode    *g_nodes;       /* the walk's head */
static PendIndexNode    *g_nodes_tail;  /* appended in creation order, so the join's line order is stable */

/* THE JOIN'S ORDER IS AN OBSERVABLE OF THE HOST, so the walk is in creation order rather than in whatever
   order a hash happens to bucket. A zone's firing decision reading a list whose order moved between two runs
   of one document is the same defect as a value read two ways on two runs. */

/* HOW MANY REQUESTS THIS DOCUMENT HAS EVER PUT TO THE REPLY DOOR, AND HOW MANY REPLIES SETTLED ONE — the reply
 * door's half of the pair engine.c states for the SYNCHRONOUS door, sitting at the two ends of the membership
 * this file owns and for exactly the reason that pair exists: "Starvation is a RATE", and until this line the
 * reply door had none. The census held `pend` (every register's LENGTH), `owed` (flows marked host-owed) and
 * `blocked` (flows parked on a SYNCHRONOUS request) — three LEVELS, and engine.c's own argument is that no
 * single reading of a level can tell a host that is paying promptly from one that has never paid at all.
 *
 * WHAT IT COST TO NOT HAVE IT, WHICH IS WHY IT IS HERE AND NOT A ROW SOMEBODY MIGHT LIKE. `hostAsked` and
 * `hostAnswered` are minted at engine.c's `mint_req`, whose callers push FLOW_PENDING_HOSTREQ — the four
 * cross-instance reads (a navigable's, a remote object's, a WindowProxy's, an iframe's) AND
 * `XMLHttpRequest`, which places its request through the same rendezvous because §3.5.6's synchronous arm
 * must BLOCK the flow and the asynchronous arm places the identical request from a task. So a document
 * that makes no cross-document read AND NO XHR reads `0/0` for ever; a document that XHRs does not.
 * THIS SENTENCE SAID "only two callers" AND "NOTHING ELSE", AND BOTH WERE WRONG — the second by exactly
 * the caller a reader of a census most needs to know about. It is repaired here rather than deleted
 * because a reader who re-derives the narrow reading will re-introduce it. Its sibling in solver/result.c
 * carried the identical claim and was repaired first; this one survived that repair for a while, which is
 * the recurrence CLAUDE.md names — a fix filed where it was found, while the wrong spelling stays at every
 * site that reached for the same idiom. The grep that ends it is the CLAIM, not the symbol. That pair was rendered under a caption asking whether "a waiting frontier
 * is waiting because of the RANKING or because nobody paid it", which is the GENERAL question, and a reader
 * took the general answer from it: `hostAsked: 0` was reported as "nothing is ever asked of the host" for a
 * fixture whose registers held hundreds of thousands of records. Nothing was wrong with the number. What was
 * wrong is that the door §Learning-from-replies calls "the POINT" had no number at all, and an absent one is
 * filled by whichever plausible neighbour is printed next to it — CLAUDE.md's defaulted-field defect performed
 * on a report rather than on a record.
 *
 * THE TWO SITES ARE THE TWO ENDS OF ONE MEMBERSHIP, which is what makes the pair balanced rather than two
 * counts that happen to be printed together. A record ENTERS the set the host is shown when its (method, url)
 * pair completes (`pending_index_key`, which DCHECKs it is keyed at most once) and LEAVES answered when a
 * reply writes its value (`pending_index_answered`, which untracks it so it can never re-enter). Each record
 * therefore contributes at most one to each, and answered implies keyed — so `answered <= asked` is a real
 * invariant and result.c asserts it, exactly as engine.c asserts the synchronous door's.
 * THERE IS A THIRD END AND IT PAYS NOTHING, WHICH IS WHY IT DOES NOT DISTURB THAT INVARIANT. A record may also
 * leave REFUSED (`pending_index_declined`), and a refusal is not a reply: it credits neither of the two terms
 * above, so it can only ever take a record OUT of the population that could later be answered. The pair
 * therefore still describes one population and the inequality holds a fortiori — what a session full of
 * refusals makes wide is the GAP between the two, and that gap is what a refused surface should look like
 * rather than a host failing to pay.
 * THIS PARAGRAPH USED TO END `Nothing here can tell those two apart; the record's own declined reason is what
 * can`, AND THAT SENTENCE IS THE REASON THE THREE COUNTS BELOW EXIST — it is rewritten rather than deleted
 * because a reader who re-derives the argument above will re-derive the missing entry with it. Every word of
 * it was TRUE and it is CLAUDE.md §A-CONTRACT-THAT-NAMES-A-HAZARD-AND-OFFERS-NO-EXIT exactly: the one thing a
 * caller could do with this file was take the gap, the sentence said the gap has two readings, and it named
 * as the discriminator a per-record field NO CENSUS CAN REACH — so the forbidden reading was the only reading
 * on offer, for the life of the interface. A warning a caller cannot act on is §Offensive-programming's
 * category (2), an unbuilt capability wearing prose, and the missing ENTRY is the fix.
 * MEASURED, WHICH IS WHY IT IS A DEFECT RECORD AND NOT A TIDY-UP: four fresh-browser drives of one real SPA at
 * artifact f5650152 read `replyAsked 9 / replyAnswered 7` in every one, and the gap was TWO REFUSALS of that
 * page's own boot `fetch()` and of the `.catch` arm's error report — nothing was outstanding and nothing was
 * stuck. It was relayed onward as two replies the host had failed to pay, with an address named that had in
 * fact come back 200, and a coordinator dispatched on it. A second page in the same browser read 31/31 with no
 * refusal at all, which is the same pair saying the opposite thing for the same reason.
 *
 * SO THE GAP IS PARTITIONED AND THE PARTS SUM, which is what makes the new rows checkable rather than a second
 * opinion (CLAUDE.md §a-bare-count-over-a-population-you-have-not-partitioned: raise three rows where you were
 * raising one, and ASSERT that they sum to the total). Every record this index has ever KEYED is now, at any
 * instant, in exactly one of four states, and each of the four is credited at the ONE line that puts it there:
 *   ANSWERED     `pending_index_answered` — a reply reached the register.
 *   DECLINED     `pending_index_declined` — the trusted zone refused to make the request.
 *   DROPPED      `pending_index_reset` — the session ended before the zone answered a request it was handed.
 *   OUTSTANDING  still keyed — `g_keyed_n`, the one GAUGE here, and the only one of the four that means the
 *                host still owes something.
 * That those are the only four is by inspection: `pend_unkey` is the only line a record leaves a
 * pair on, and its callers are the first three ends above (through `pend_untrack`) and the reset, so the gauge
 * is 0 across a reset and the three lifetime totals may be left standing there exactly as the first two are.
 * THE KINDS ARE STATED BECAUSE THEY DIFFER (CLAUDE.md §A-GAUGE-AND-A-LIFETIME-COUNTER): `asked`, `answered`,
 * `declined` and `dropped` are LIFETIME and may be differenced; `keyed` is a GAUGE, may FALL, and a reader who
 * differences it is reading a level as a rate. The identity is therefore an assertion about ONE INSTANT and is
 * asserted where all five are in one hand.
 * WHAT THE FOUR DO NOT SAY is which KIND of request each record was — a fetch, an injected `<script src>`, a
 * document script slot or a dynamic `import()`. That is a different partition of the same total and
 * test_forced.c holds its own named residual for it; this one is by END and the two do not substitute.
 *
 * THE UNIT IS THE RECORD AND NOT THE ISSUED REQUEST, and the difference is the sharing this file is built on:
 * N arms share ONE record (pending.h's PEND_SHARE), the join dedups over the pair, so one issued request may
 * settle several records and does so with one `engine_provide`. That is the same unit `engine_provide` returns
 * and the same unit the census's `pend` is a length of, which is what lets the three be read together.
 *
 * WHAT IT IS READ AGAINST, because a payment is not yet a thing learned. `replyAnswered` is the host's value
 * reaching the REGISTER; the flow still has to take it (flow_deliver_one_reply), which the census already
 * counts as a step-unit arm. `replyAnswered` climbing with that arm at zero is a document being paid and
 * consuming nothing — the exact shape CLAUDE.md records as having happened once already, where every flow a
 * page's fetch parked "stayed parked forever" and the learning "had never once happened".
 * AND THAT IS A PREDICATE ON THE ARM BEING ZERO AND NEVER A RATIO AGAINST IT — this pair is per RECORD and the
 * arm is per NAMING, one record being named by every register that forked while it was in flight. The census's
 * `pendReady` is the arm's own unit; pending_index.h carries the derivation.
 *
 * NOT RESET AT A SESSION BOUNDARY, with engine.c's five and for their reason: a rate whose numerator and
 * denominator are cleared at different moments is not a rate. `pending_index_reset` frees the table below and
 * leaves these two alone. They are read by NOTHING but the census (§NO BOUNDS): no pick, no weight, no exit. */
static long g_asked_total;
static long g_answered_total;
/* THE THIRD AND FOURTH ENDS, AND THE GAUGE THAT CLOSES THE IDENTITY — see the banner above for why the three
   of them are one diff and for the inspection that says the four states are the only four. */
static long g_declined_total;
static long g_declined_by[PEND_DECLINE_RULE_N];
static long g_dropped_total;
/* KEYED RIGHT NOW. A GAUGE: it rises at the one line that keys a record and falls at the one line that unkeys
   one, so it is the count of requests the host may still be shown — never differenced, and 0 at a reset. */
static long g_keyed_n;

static uint32_t pend_hash_bytes(const char *s, uint32_t h)
{
    while (*s) { h ^= (unsigned char)*s++; h *= 16777619u; }
    return h;
}

static uint32_t pend_hash_pair(const PendRequestKey *k)
{
    uint32_t h = pend_hash_bytes(k->method, 2166136261u);
    h = pend_hash_bytes("\t", h);       /* the separator is part of the key: `GET` + `\tx` is not `GET\t` + `x` */
    h = pend_hash_bytes(k->mode, h);
    h = pend_hash_bytes("\t", h);
    h = pend_hash_bytes(k->referrer_policy, h);
    h = pend_hash_bytes("\t", h);
    h = pend_hash_bytes(k->referrer, h);
    h = pend_hash_bytes("\t", h);
    h = pend_hash_bytes(k->headers, h);
    h = pend_hash_bytes("\t", h);
    h = pend_hash_bytes(k->body, h);
    h = pend_hash_bytes("\t", h);
    h = pend_hash_bytes(k->occurrence, h);
    h = pend_hash_bytes("\t", h);
    return pend_hash_bytes(k->url, h);
}

static int pend_node_is(const PendIndexNode *n, uint32_t h, const PendRequestKey *k)
{
    return n->hash == h && !strcmp(n->method, k->method) && !strcmp(n->mode, k->mode) &&
           !strcmp(n->referrer_policy, k->referrer_policy) && !strcmp(n->referrer, k->referrer) &&
           !strcmp(n->headers, k->headers) && !strcmp(n->body, k->body) && !strcmp(n->occurrence, k->occurrence) &&
           !strcmp(n->url, k->url);
}

static int pend_key_whole(const PendRequestKey *k)
{
    return k && k->method && k->mode && k->referrer_policy && k->referrer && k->headers && k->body &&
           k->occurrence && pending_index_occurrence_word_is(k->occurrence) && k->url;
}

static uint32_t pend_hash_ptr(JSValueConst rec)
{
    uintptr_t p = (uintptr_t)JS_VALUE_GET_PTR(rec);
    uint64_t x = (uint64_t)p;
    /* A POINTER'S LOW BITS ARE ITS ALIGNMENT AND ITS HIGH BITS ARE THE ALLOCATOR'S — neither distinguishes two
       records on their own, so the two halves are mixed before the mask takes the low ones. */
    x ^= x >> 33; x *= 0xff51afd7ed558ccdULL; x ^= x >> 33;
    return (uint32_t)x;
}

static void pend_rec_grow(void)
{
    uint32_t nb = g_rec_buckets ? g_rec_buckets * 2 : 64, i;
    PendIndexMember **tab = reclaim_calloc(nb, sizeof *tab);
    CHECK(tab != NULL, "engine: OOM growing the frontier's outstanding-request index");
    for (i = 0; i < g_rec_buckets; i++) {
        PendIndexMember *m = g_by_rec[i];
        while (m) {
            PendIndexMember *next = m->hnext;
            uint32_t b = pend_hash_ptr(m->rec) & (nb - 1);
            m->hnext = tab[b];
            tab[b] = m;
            m = next;
        }
    }
    free(g_by_rec);
    g_by_rec = tab;
    g_rec_buckets = nb;
}

static void pend_pair_grow(void)
{
    uint32_t nb = g_pair_buckets ? g_pair_buckets * 2 : 64, i;
    PendIndexNode **tab = reclaim_calloc(nb, sizeof *tab);
    CHECK(tab != NULL, "engine: OOM growing the frontier's outstanding-request index");
    for (i = 0; i < g_pair_buckets; i++) {
        PendIndexNode *n = g_by_pair[i];
        while (n) {
            PendIndexNode *next = n->hnext;
            uint32_t b = n->hash & (nb - 1);
            n->hnext = tab[b];
            tab[b] = n;
            n = next;
        }
    }
    free(g_by_pair);
    g_by_pair = tab;
    g_pair_buckets = nb;
}

static PendIndexMember *pend_member(JSValueConst rec)
{
    PendIndexMember *m;
    if (!g_rec_buckets) return NULL;
    for (m = g_by_rec[pend_hash_ptr(rec) & (g_rec_buckets - 1)]; m; m = m->hnext)
        if (JS_VALUE_GET_PTR(m->rec) == JS_VALUE_GET_PTR(rec)) return m;
    return NULL;
}

/* TAKE THE RECORD OUT OF ITS PAIR — the members array is a SET, so the hole is filled by the last one, exactly
   as pending_remove's swap-remove is and for the same reason. */
static void pend_node_lines_clear(PendIndexNode *n)
{
    for (int i = 0; i < n->n_lines; i++) free(n->lines[i]);
    n->n_lines = 0;
}

static void pend_unkey(PendIndexMember *m)
{
    PendIndexNode *n = m->node;
    int i;
    DCHECK(n != NULL, "a record was unkeyed from a pair it was never keyed under");
    for (i = 0; i < n->n_mem; i++)
        if (n->mem[i] == m) {
            n->mem[i] = n->mem[n->n_mem - 1];
            n->n_mem--;
            m->node = NULL;
            /* With no member left nothing is owed an answer, so no line listed for it can be answered. */
            if (n->n_mem == 0) {
                pend_node_lines_clear(n);
                n->awaited = 0;
            }
            /* THE GAUGE FALLS HERE AND NOWHERE ELSE, which is what makes it the count of records the host may
               still be shown rather than a fourth thing that has to be kept in step by hand: this is the one
               line a record's membership of a pair ever ends on, and every end above it — answered, declined,
               the last naming given back — reaches it through pend_untrack. */
            DCHECK(g_keyed_n > 0,
                   "a record was unkeyed while the index holds no keyed record — the gauge rises at "
                   "pending_index_key and falls only here, so this is a second unkey of one membership and "
                   "the partition `asked == answered + declined + dropped + keyed` is about to go negative");
            g_keyed_n--;
            return;
        }
    DFAIL("a record names a pair whose member list does not hold it — the two halves of one membership have "
          "come apart, and the record would then be listed to the host by a walk that can never remove it");
}

/* The member leaves the table: nothing names its record and the zone owes it nothing. */
static void pend_member_free(PendIndexMember *m)
{
    PendIndexMember **pp = &g_by_rec[pend_hash_ptr(m->rec) & (g_rec_buckets - 1)];

    DCHECK(m->namers == 0 && m->readers == 0 && !m->live && m->node == NULL,
           "a record left the index while a register names it or the zone still owes it");
    while (*pp && *pp != m) pp = &(*pp)->hnext;
    DCHECK(*pp == m, "an indexed record is not in the bucket its own pointer hashes to");
    *pp = m->hnext;
    g_rec_n--;
    free(m);
}

/* The record stops being outstanding: its pair, and the index's reference on it, are given back. */
static void pend_untrack(PendIndexMember *m)
{
    DCHECK(m->live, "a record stopped being outstanding twice");
    if (m->node) pend_unkey(m);
    m->live = false;
    if (m->namers == 0) {
        JSValue rec = m->rec;

        pend_member_free(m);
        JS_FreeValue(pending_ctx(), rec);
        return;
    }
    JS_FreeValue(pending_ctx(), m->rec);
}

void pending_index_name(JSValueConst rec, bool reads)
{
    PendIndexMember *m = pend_member(rec);

    DCHECK(JS_IsObject(rec), "a register named something that is not a record");
    if (!m) {
        uint32_t b;

        if (g_rec_n >= g_rec_buckets) pend_rec_grow();
        m = reclaim_calloc(1, sizeof *m);
        CHECK(m != NULL, "engine: OOM indexing a pending record");
        m->rec = rec;
        b = pend_hash_ptr(rec) & (g_rec_buckets - 1);
        m->hnext = g_by_rec[b];
        g_by_rec[b] = m;
        g_rec_n++;
    }
    m->namers++;
    m->readers += reads;
}

void pending_index_track(JSValueConst rec)
{
    PendIndexMember *m = pend_member(rec);

    DCHECK(m != NULL && m->namers > 0 && !m->live,
           "a record became outstanding with no register naming it, or while it already was");
    m->live = true;
    m->rec = JS_DupValue(pending_ctx(), rec);
}

static PendIndexMember *pend_live(JSValueConst rec)
{
    PendIndexMember *m = pend_member(rec);
    return m != NULL && m->live ? m : NULL;
}

int pending_index_tracked(JSValueConst rec) { return pend_live(rec) != NULL; }
int pending_index_named(JSValueConst rec) { return pend_member(rec) != NULL; }

int pending_index_keyed(JSValueConst rec)
{
    PendIndexMember *m = pend_member(rec);
    return m != NULL && m->node != NULL;
}

bool pending_index_rest(JSValueConst rec)
{
    PendIndexMember *m = pend_member(rec);

    DCHECK(m != NULL && m->readers > 0, "a register that does not read a record stopped reading it");
    return --m->readers == 0;
}

bool pending_index_unname(JSValueConst rec, bool reads)
{
    PendIndexMember *m = pend_member(rec);

    DCHECK(m != NULL && m->namers > 0 && m->readers >= reads && m->namers - m->readers >= !reads,
           "a register gave back a naming of a record it does not hold — each register slot, and each written stub's "
           "bytes, holds one naming of one kind, so this is a second release of one");
    m->namers--;
    m->readers -= reads;
    if (m->namers > 0) return reads && m->readers == 0;
    /* A keyed record is a request handed to the zone at its park (Fetch §4.1 Main fetch runs in parallel from the
       call), and no register letting go of it takes it back: it stays until the zone answers or refuses it, the
       answer reaching no flow. An unkeyed one was never a request. */
    if (m->live) {
        if (m->node == NULL) pend_untrack(m);
    } else {
        pend_member_free(m);
    }
    return false;
}

#if APICLIENT_DEV
void pending_index_audit_count(JSValueConst rec, bool reads)
{
    PendIndexMember *m = pend_member(rec);

    DCHECK(m != NULL, "a standing register names a record the index holds no member for");
    m->counted++;
    m->counted_readers += reads;
}

void pending_index_audit_end(void)
{
    for (uint32_t i = 0; i < g_rec_buckets; i++)
        for (PendIndexMember *m = g_by_rec[i]; m; m = m->hnext) {
            DCHECKF(m->counted == m->namers && m->counted_readers == m->readers,
                    "a pending record is counted as named by %d holder(s), %d of them reading it, where a walk of "
                    "every register and every written stub's bytes finds %d and %d — a register operation moved a "
                    "naming without its count", m->namers, m->readers, m->counted, m->counted_readers);
            m->counted = m->counted_readers = 0;
        }
}
#endif

void pending_index_key(JSValueConst rec, const PendRequestKey *k)
{
    PendIndexMember *m = pend_live(rec);
    PendIndexNode *n;
    uint32_t h, b;

    DCHECK(pend_key_whole(k),
           "a request was keyed into the outstanding set with part of its identity — the reply seam is keyed "
           "on (method, mode, referrer policy, referrer, url) and a partial key would collect another "
           "request's body");
    DCHECK(m != NULL, "an untracked record was keyed — tracking begins at the push and a record that reaches "
                      "this line without it is one the last register already dropped");
    DCHECK(m->node == NULL, "a record was keyed twice — a request's identity is written once, at the park, so "
                            "a second key is either a rewritten address or a member the first key lost");
    h = pend_hash_pair(k);
    if (!g_pair_buckets) pend_pair_grow();
    for (n = g_by_pair[h & (g_pair_buckets - 1)]; n; n = n->hnext)
        if (pend_node_is(n, h, k)) break;
    if (!n) {
        if (g_pair_n >= g_pair_buckets) pend_pair_grow();
        n = reclaim_calloc(1, sizeof *n);
        CHECK(n != NULL, "engine: OOM recording an outstanding request");
        n->method = reclaim_strdup(k->method);
        n->mode = reclaim_strdup(k->mode);
        n->referrer_policy = reclaim_strdup(k->referrer_policy);
        n->referrer = reclaim_strdup(k->referrer);
        n->headers = reclaim_strdup(k->headers);
        n->body = reclaim_strdup(k->body);
        n->occurrence = reclaim_strdup(k->occurrence);
        n->url = reclaim_strdup(k->url);
        CHECK(n->method && n->mode && n->referrer_policy && n->referrer && n->headers && n->body &&
              n->occurrence && n->url,
              "engine: OOM recording an outstanding request's identity");
        n->hash = h;
        b = h & (g_pair_buckets - 1);
        n->hnext = g_by_pair[b];
        g_by_pair[b] = n;
        g_pair_n++;
        if (g_nodes_tail) g_nodes_tail->anext = n; else g_nodes = n;
        g_nodes_tail = n;
    }
    if (n->n_mem == n->cap_mem) {
        int nc = n->cap_mem ? n->cap_mem * 2 : 4;
        PendIndexMember **mm = realloc(n->mem, (size_t)nc * sizeof *mm);
        CHECK(mm != NULL, "engine: OOM parking a record on an outstanding request");
        n->mem = mm;
        n->cap_mem = nc;
    }
    n->mem[n->n_mem++] = m;
    m->node = n;
    /* THE ASK, COUNTED WHERE THE RECORD BECOMES ASKABLE and not where it was pushed. A record is born with
       neither half of its identity and the park writes them one at a time, so a push is not yet a request the
       host can be shown; this line is the moment it is one, and it is guarded by the once-only DCHECK above. */
    g_asked_total++;
    /* …AND IT IS OUTSTANDING FROM THIS INSTANT, which is the gauge's other end. The two rise together because
       they are the same event read as a rate and as a level, and the once-only DCHECK above is what stops the
       level being raised twice for one record. */
    g_keyed_n++;
}

int pending_index_in_flight(JSValueConst rec)
{
    PendIndexMember *m = pend_member(rec);
    return m != NULL && m->node != NULL && (m->node->n_lines > 0 || m->node->awaited);
}

void pending_index_await(JSValueConst rec)
{
    PendIndexMember *m = pend_member(rec);

    DCHECK(m != NULL && m->node != NULL, "a record was awaited from an earlier send before it was keyed");
    m->node->awaited = 1;
}

void pending_index_answered(JSValueConst rec)
{
    PendIndexMember *m = pend_live(rec);

    DCHECK(m != NULL, "a reply landed on a record this index is not tracking — a fetch record is tracked from "
                      "its push until it is answered, so this is a second answer to one request or a write "
                      "onto a record every register has already dropped");
    /* THE PAYMENT, AND ONLY FOR A RECORD THAT WAS ON THE SET — the same condition the per-node count above is
       under, and it is what makes `answered <= asked` an invariant rather than a hope. An unkeyed record was
       never a request the host could be shown, so a value arriving on one is not a reply being paid; it is
       counted by neither term and the two stay describing one population. */
    if (m->node) { m->node->answered++; g_answered_total++; }
    /* An answered record never re-enters the outstanding set, since nothing clears `haveValue`; its namings stay
       until its registers let it go. */
    pend_untrack(m);
}

int pending_index_decline_rule(const char *reason)
{
    static const struct { int is_signal; const char *token; } RULE[PEND_DECLINE_RULE_N] = {
#define PEND_DECLINE_ROW_(id, is_signal, token, metric) { is_signal, token },
        PEND_DECLINE_RULES(PEND_DECLINE_ROW_)
#undef PEND_DECLINE_ROW_
    };
    static const char SIGNAL[] = "blocked-signal", HOP[] = "-redirect";
    const char *word = NULL;
    int i;

    DCHECK(reason != NULL, "a refusal's rule was asked of no reason");
    /* The signal's name, where the reason is the egress table's: past `blocked-signal`, an optional hop mark
       and the colon, up to `=`. */
    if (!strncmp(reason, SIGNAL, sizeof SIGNAL - 1)) {
        word = reason + sizeof SIGNAL - 1;
        if (!strncmp(word, HOP, sizeof HOP - 1)) word += sizeof HOP - 1;
        if (*word++ != ':') return -1;
    }
    for (i = 0; i < PEND_DECLINE_RULE_N; i++) {
        size_t n = strlen(RULE[i].token);
        const char *rest;

        if (RULE[i].is_signal) {
            if (word && !strncmp(word, RULE[i].token, n) && word[n] == '=') return i;
            continue;
        }
        if (word || strncmp(reason, RULE[i].token, n)) continue;
        rest = reason + n;
        if (!strncmp(rest, HOP, sizeof HOP - 1)) rest += sizeof HOP - 1;
        if (*rest == ':' || *rest == '\0') return i;
    }
    return -1;
}

long pending_index_declined_by(int rule)
{
    CHECK(rule >= 0 && rule < PEND_DECLINE_RULE_N, "a refusal count was asked for a rule that is not one");
    return g_declined_by[rule];
}

void pending_index_declined(JSValueConst rec, int rule)
{
    PendIndexMember *m = pend_live(rec);

    CHECK(rule >= 0 && rule < PEND_DECLINE_RULE_N, "a refusal was filed under a rule that is not one");

    DCHECK(m != NULL, "a refusal landed on a record this index is not tracking — a fetch record is tracked from "
                      "its push until it is answered or refused, so this is a second refusal of one request or "
                      "a write onto a record every register has already dropped");
    /* AND NEITHER TOTAL MOVES, WHICH IS THE WHOLE OF WHAT MAKES THIS A SEPARATE ENTRY POINT — see the
       derivation at pending_index.h. The record entered `asked` when its pair completed and it leaves WITHOUT
       ever having been answered, which is what a refused request IS; crediting either term here would put a
       payment nobody made into a rate, and the surplus is spent by the next reply the host genuinely
       mispaired. The per-pair `answered` is left alone for the same reason one level down: a refusal is not
       an answer.
       WHAT DOES MOVE IS THE THIRD END'S OWN COUNT, and the two statements are not in tension: crediting
       `answered` here would put a payment nobody made into a rate, and crediting NOTHING left that rate's own
       GAP unattributable, which is the defect the banner records. A refusal is its own end and gets its own
       row, so `replyAnswered/replyAsked` stays exactly the rate it was and `asked - answered` stops being a
       number with two readings. Guarded on `m->node` for `answered`'s reason exactly: an UNKEYED record was
       never a request the host could be shown, so it entered neither `asked` nor this. */
    if (m->node) { g_declined_total++; g_declined_by[rule]++; }
    pend_untrack(m);
}

PendIndexNode *pending_index_first(void) { return g_nodes; }
PendIndexNode *pending_index_next(PendIndexNode *n)
{
    DCHECK(n != NULL, "the outstanding-request walk was advanced past its end");
    return n->anext;
}
const char *pending_index_node_method(const PendIndexNode *n)
{
    DCHECK(n != NULL, "an outstanding request's method was read off no node");
    return n->method;
}
const char *pending_index_node_mode(const PendIndexNode *n)
{
    DCHECK(n != NULL, "an outstanding request's mode was read off no node");
    return n->mode;
}
const char *pending_index_node_referrer_policy(const PendIndexNode *n)
{
    DCHECK(n != NULL, "an outstanding request's referrer policy was read off no node");
    return n->referrer_policy;
}
const char *pending_index_node_referrer(const PendIndexNode *n)
{
    DCHECK(n != NULL, "an outstanding request's referrer was read off no node");
    return n->referrer;
}
void pending_index_node_key(const PendIndexNode *n, PendRequestKey *k)
{
    DCHECK(n != NULL && k != NULL, "an outstanding request's identity was read off no node, or into no key");
    k->method = n->method;
    k->mode = n->mode;
    k->referrer_policy = n->referrer_policy;
    k->referrer = n->referrer;
    k->headers = n->headers;
    k->body = n->body;
    k->occurrence = n->occurrence;
    k->url = n->url;
}
const char *pending_index_node_url(const PendIndexNode *n)
{
    DCHECK(n != NULL, "an outstanding request's address was read off no node");
    return n->url;
}
int pending_index_node_count(const PendIndexNode *n)
{
    DCHECK(n != NULL, "an outstanding request's member count was read off no node");
    return n->n_mem;
}
JSValue pending_index_node_member(const PendIndexNode *n, int i)
{
    DCHECK(n != NULL && i >= 0 && i < n->n_mem,
           "an outstanding request's member was asked for past the end of its list");
    return JS_DupValue(pending_ctx(), n->mem[i]->rec);
}
void pending_index_node_note_line(PendIndexNode *n, const char *line, size_t len)
{
    DCHECK(n != NULL && n->n_mem > 0, "a line was noted for a request with no outstanding park");
    for (int i = 0; i < n->n_lines; i++)
        if (strlen(n->lines[i]) == len && !memcmp(n->lines[i], line, len)) return;
    if (n->n_lines == n->cap_lines) {
        int nc = n->cap_lines ? n->cap_lines * 2 : 2;
        char **ll = realloc(n->lines, (size_t)nc * sizeof *ll);
        CHECK(ll != NULL, "engine: OOM noting a listed line");
        n->lines = ll;
        n->cap_lines = nc;
    }
    n->lines[n->n_lines] = strndup(line, len);
    CHECK(n->lines[n->n_lines] != NULL, "engine: OOM noting a listed line");
    n->n_lines++;
}
int pending_index_node_listed(const PendIndexNode *n, const char *line)
{
    DCHECK(n != NULL, "a listed line was asked of no node");
    for (int i = 0; i < n->n_lines; i++)
        if (!strcmp(n->lines[i], line)) return 1;
    return 0;
}
int pending_index_node_awaited(const PendIndexNode *n)
{
    DCHECK(n != NULL, "whether a request is awaited was asked of no node");
    return n->awaited;
}
long pending_index_node_answered(const PendIndexNode *n)
{
    DCHECK(n != NULL, "a request's answered count was read off no node");
    return n->answered;
}

int pending_index_occurrence_word_is(const char *w)
{
    size_t n = w ? strlen(w) : 0;
    long long v = 0;

    if (n == 0 || n > PEND_OCCURRENCE_WORD - 2 || (w[0] == '0' && n > 1)) return 0;
    for (size_t i = 0; i < n; i++) {
        if (w[i] < '0' || w[i] > '9') return 0;
        v = v * 10 + (w[i] - '0');
    }
    return v <= 0x7fffffffLL;
}

void pending_index_occurrence_word(int occurrence, char out[PEND_OCCURRENCE_WORD])
{
    DCHECKF(occurrence >= 0, "an occurrence word was asked of %d — an occurrence counts from 0", occurrence);
    snprintf(out, PEND_OCCURRENCE_WORD, "%d", occurrence);
}

int pending_index_in_node(JSValueConst rec, const PendIndexNode *n)
{
    PendIndexMember *m = pend_member(rec);

    DCHECK(n != NULL, "a record's membership was asked of no node");
    return m != NULL && m->node == n;
}

PendIndexNode *pending_index_find(const PendRequestKey *k)
{
    uint32_t h;
    PendIndexNode *n;
    DCHECK(pend_key_whole(k), "the outstanding set was searched with part of a request identity");
    if (!g_pair_buckets) return NULL;
    h = pend_hash_pair(k);
    for (n = g_by_pair[h & (g_pair_buckets - 1)]; n; n = n->hnext)
        if (pend_node_is(n, h, k))
            return n;
    return NULL;
}

long pending_index_asked_total(void)    { return g_asked_total; }
long pending_index_answered_total(void) { return g_answered_total; }
/* SEPARATE ENTRIES AND NOT OUT-PARAMETERS ON ONE CALL, for CLAUDE.md §A-CONTRACT-THAT-NAMES-A-HAZARD's own
   reason: two answers of different KIND taken from one call are free to be read into a variable named for the
   other, and three of these are LIFETIME counts while the last is a LEVEL. Separate entries make that mistake
   a different CALL instead. */
long pending_index_declined_total(void) { return g_declined_total; }
long pending_index_dropped_total(void)  { return g_dropped_total; }
long pending_index_keyed_now(void)      { return g_keyed_n; }

void pending_index_records_each(void (*fn)(JSValueConst rec, void *opaque), void *opaque)
{
    for (uint32_t i = 0; i < g_rec_buckets; i++)
        for (const PendIndexMember *m = g_by_rec[i]; m; m = m->hnext) fn(m->rec, opaque);
}

void pending_index_reset(JSContext *ctx)
{
    PendIndexNode *n;
    uint32_t i;

    /* THE TWO TOTALS ARE NOT ON THIS FUNCTION'S LIST, and their absence is the statement. Everything below is
       the SET — a derived lookup rebuilt by the same pushes that rebuild the registers — and the two counts
       above are a RATE over the whole life of this instance, which is what makes them able to say a host has
       never paid at all. Clearing them here would clear the numerator and the denominator at a moment that
       means nothing to either, and would reset them to a state a resumed frontier is not in. */

    /* Every register is gone by here (flow_registry_free releases each before this line), so every naming is
       too, and what remains is the requests the zone was handed and has not answered: they end unanswered
       with the session, the dropped end. A member still named is a register freed without giving its
       namings back, which would have kept a flow's request out of every end. */
    for (i = 0; i < g_rec_buckets; i++)
        while (g_by_rec[i]) {
            PendIndexMember *m = g_by_rec[i];
            DCHECK(m->namers == 0 && m->live && m->node != NULL,
                   "the frontier's outstanding-request index still has a naming after every register was released "
                   "— a naming was taken at a fork or a push and never given back");
            g_by_rec[i] = m->hnext;
            if (m->node) { g_dropped_total++; pend_unkey(m); }
            JS_FreeValue(ctx, m->rec);
            free(m);
        }
    free(g_by_rec); g_by_rec = NULL; g_rec_buckets = 0; g_rec_n = 0;
    n = g_nodes;
    while (n) {
        PendIndexNode *next = n->anext;
        free(n->method);
        free(n->mode);
        free(n->referrer_policy);
        free(n->referrer);
        free(n->headers);
        free(n->body);
        free(n->occurrence);
        free(n->url);
        free(n->mem);
        pend_node_lines_clear(n);
        free(n->lines);
        free(n);
        n = next;
    }
    free(g_by_pair); g_by_pair = NULL; g_pair_buckets = 0; g_pair_n = 0;
    g_nodes = NULL; g_nodes_tail = NULL;
}
