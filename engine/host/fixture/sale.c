#include "test_forced_rows.h"
#include "quickjs-step.h"
#include "solver/c_alloc.h"
#include "solver/decide.h"
#include "solver/world.h"
#include "core/layout/flex_item.h"
#include "solver/engine.h"
#include "solver/realm_holders.h"
#include "core/fetch/fetch.h"
#include "solver/result.h"
#include "fixture/sale.h"
#include "test_forced_host.h"

/* `salebody`'s delivery (fixture/sale.h): the owed reply is built as qjs_provide builds the trusted zone's
   (engine_reply_record over the record's text and its bytes) with the allocator placed at its floor, then the floor
   is lifted and the record delivered. `floor` is tf_floor_place's answer, `sold` the members given back while the
   record was built, `bytes` the record's body length. Each build's body ends in its own serial, so the instance's
   body store (solver/reply_bytes.h) holds no copy of it and the record's buffer is a fresh allocation at the floor. */
#define TF_BODY_FLOOR_URL "https://x.test/api/sl-body-owed"
#define TF_BODY_FLOOR_BYTES (64 * 1024)
typedef struct { int floor, sold; size_t bytes; unsigned builds; } TfBodyState;
static TfBodyState g_tf_body;
static JSValue tf_body_floor(JSContext *ctx) {
    static const char json[] = "{\"status\":200,\"statusText\":\"OK\",\"headers\":[[\"x-echo-method\",\"GET\"]],"
                               "\"urlList\":[\"" TF_BODY_FLOOR_URL "\"],\"computedType\":\"text/plain\","
                               "\"type\":\"basic\"}";
    uint8_t *body = malloc(TF_BODY_FLOOR_BYTES);
    int before = tf_sellable();
    JSValue v, b;

    CHECK(body != NULL, "the fixture could not hold the body it delivers at the floor");
    memset(body, 'b', TF_BODY_FLOOR_BYTES);
    snprintf((char *)body + TF_BODY_FLOOR_BYTES - 9, 9, "%08x", ++g_tf_body.builds);
    g_tf_body.floor = tf_floor_place();
    v = engine_reply_record(ctx, json, body, TF_BODY_FLOOR_BYTES);
    tf_floor_lift();
    g_tf_body.sold = before - tf_sellable();
    free(body);
    b = fetch_reply_body(ctx, v);
    (void)fetch_body_bytes(ctx, b, &g_tf_body.bytes);
    JS_FreeValue(ctx, b);
    return v;
}

/* `salekeep`'s holder outside the sold member (fixture/sale.h): at the act, one counted reference on the record
   the member owes /api/sl-keep-owed on, as a component outside the member's bytes holds one. `answered`: a
   reply reached the held record, which is what the restored member's own record receives only when its
   restore gave the held one back; `split`: the member stood resident again, the held record unanswered and
   its register not naming it, so its bytes rebuilt a copy beside the one held. */
typedef struct { JSValue rec; Flow *member; int held, answered, split; } TfKeepState;
static TfKeepState g_tf_keep = { .rec = JS_UNDEFINED };

/* The record a member's register holds for `url`, owned, or JS_UNDEFINED. */
static JSValue tf_keep_record(const Flow *f, const char *url) {
    for (int i = 0, n = pending_count(f->pending); i < n; i++) {
        JSValue e = pending_entry(f->pending, i), u = pending_get(e, PEND_URL);
        const char *us = JS_IsString(u) ? JS_ToCString(pending_ctx(), u) : NULL;
        int hit = us != NULL && strstr(us, url) != NULL;

        if (us) JS_FreeCString(pending_ctx(), us);
        JS_FreeValue(pending_ctx(), u);
        if (hit) return e;
        JS_FreeValue(pending_ctx(), e);
    }
    return JS_UNDEFINED;
}

/* The member the act sells whose record is held, and that record, owned, in `*rec`: one switched out that made the
   record since its last fork, so its bytes write it. NULL while there is none, and the act waits for one. */
static Flow *tf_keep_find(JSValue *rec) {
    for (int i = 0; flow_at(i); i++) {
        Flow *f = flow_at(i);

        if (flow_cold(f) || flow_held(f) || f == flow_running() || f->delta == NULL) continue;
        *rec = tf_keep_record(f, "/api/sl-keep-owed");
        if (JS_IsObject(*rec) && JS_ObjFlowGen(*rec) > cow_delta_fork_gen(f->delta)) return f;
        JS_FreeValue(pending_ctx(), *rec);
    }
    *rec = JS_UNDEFINED;
    return NULL;
}
static bool tf_keep_ready(void) {
    JSValue rec;
    const bool ready = tf_keep_find(&rec) != NULL;

    JS_FreeValue(pending_ctx(), rec);
    return ready;
}
static void tf_keep_take(void) {
    g_tf_keep.member = tf_keep_find(&g_tf_keep.rec);
    g_tf_keep.held = g_tf_keep.member != NULL;
}

/* At each payment after the act: the hold ends once the held record is answered, or once its member stands
   resident naming another record for the request, or has left the registry. */
static void tf_keep_watch(void) {
    int present = 0;

    if (!JS_IsObject(g_tf_keep.rec)) return;
    if (pending_get_int(g_tf_keep.rec, PEND_HAVE_VALUE)) {
        g_tf_keep.answered = 1;
    } else {
        for (int i = 0; flow_at(i); i++) present |= flow_at(i) == g_tf_keep.member;
        if (present && !flow_cold(g_tf_keep.member)) {
            JSValue now = tf_keep_record(g_tf_keep.member, "/api/sl-keep-owed");

            g_tf_keep.split = !JS_IsObject(now) || JS_VALUE_GET_PTR(now) != JS_VALUE_GET_PTR(g_tf_keep.rec);
            JS_FreeValue(pending_ctx(), now);
            if (!g_tf_keep.split) return;
        } else if (present) {
            return;
        }
    }
    JS_FreeValue(pending_ctx(), g_tf_keep.rec);
    g_tf_keep.rec = JS_UNDEFINED;
}

/* `salemany`'s act (fixture/sale.h): at every payment whose bill lists /api/sl-many-owed, sells every member but
   the one switched in, as tf_sale_act does once, then asks the edge while a written stub's bytes are here, each
   answer at the floor a move of one stub's bytes to the disk tier, then while a segment no pin reaches has its
   entries here, each answer a move of one to the disk tier, then, until one has answered, asks once more, which
   sheds the lowest written stub's snapshot; `payments` such bills, `gave` the members given back, `moved` and
   `chained` the answers after them, `shed` that last ask's. */
typedef struct { long payments, gave, moved, chained, shed; } TfManyState;
static TfManyState g_tf_many;
static const char *tf_sale_many_act(const char *urls) {
    if (g_tf_pressure_none || !strstr(urls, "/api/sl-many-owed")) return urls;
    g_tf_many.payments++;
    while (tf_sellable() > (flow_running() != NULL) && engine_reclaim_at_rest() > 0) g_tf_many.gave++;
    while (tf_bytes_resident() > 0 && engine_reclaim_at_rest() > 0) g_tf_many.moved++;
    while (cow_chain_loose() > 0 && engine_reclaim_at_rest() > 0) g_tf_many.chained++;
    if (g_tf_many.shed == 0) g_tf_many.shed += engine_reclaim_at_rest() > 0;
    return engine_pending_fetches();
}

/* `salebig`'s act (fixture/sale.h): at every payment whose bill lists /api/sl-big-owed, sells every member but the
   one switched in, as tf_sale_many_act does. `gave` the members given back; `grew` the most the C heap's live bytes
   rose across one payment's sales; `stub_max` the largest written stub's graph bytes standing after them. */
typedef struct { long payments, gave; long long grew; size_t stub_max; } TfBigState;
static TfBigState g_tf_big;
static const char *tf_sale_big_act(const char *urls) {
    long long live0;

    if (g_tf_pressure_none || !strstr(urls, "/api/sl-big-owed")) return urls;
    g_tf_big.payments++;
    live0 = (long long)c_alloc_live();
    while (tf_sellable() > (flow_running() != NULL) && engine_reclaim_at_rest() > 0) g_tf_big.gave++;
    if ((long long)c_alloc_live() - live0 > g_tf_big.grew) g_tf_big.grew = (long long)c_alloc_live() - live0;
    for (int i = 0; flow_at(i); i++) {
        const Flow *f = flow_at(i);
        const uint8_t *b;
        size_t n;

        if (!flow_cold(f) || f->sold == NULL || f->sold->spill_key) continue;
        n = JS_FlowGraphBytes(f->sold->g, &b);
        if (n > g_tf_big.stub_max) g_tf_big.stub_max = n;
    }
    return engine_pending_fetches();
}

/* `salerest`'s act (fixture/sale.h): at the first payment whose bill lists /api/sl-rest-owed, sells every member
   but the one switched in, places the allocator at its floor, composes the result document between steps as a
   first composition does, lifts the floor and composes it again with the span the first one measured. A first
   composition's record of its last fitted span is zero, so its first attempt is funded with nothing, and at a floor
   that leaves no free chunk (tf_floor_place) it is refused by construction; the funding the rows read follows from
   there. `floor` is tf_floor_place's answer, `composed` whether the composition at the floor answered a document,
   and `before`, `at_floor` and `lifted` the frontier census before it, after it and after the second. */
typedef struct { int done, floor, composed; long gave; EngineFrontierCensus before, at_floor, lifted; } TfRestState;
static TfRestState g_tf_rest;
typedef struct { JSContext *ctx; JsonBuf *doc; } TfRestCompose;
static int tf_rest_compose(void *arg) {
    TfRestCompose *r = arg;

    *r->doc = (JsonBuf)JSON_BUF_AT_REST;
    return result_json_census(r->doc, r->ctx, NULL, RESULT_WHOLE);
}
static void tf_sale_rest_act(JSContext *ctx, const char *urls) {
    JsonBuf js = { 0 };
    TfRestCompose r = { ctx, &js };
    size_t need = 0;

    if (g_tf_pressure_none || g_tf_rest.done || !strstr(urls, "/api/sl-rest-owed")) return;
    g_tf_rest.done = 1;
    while (tf_sellable() > (flow_running() != NULL) && engine_reclaim_at_rest() > 0) g_tf_rest.gave++;
    engine_frontier_census(&g_tf_rest.before);
    g_tf_rest.floor = tf_floor_place();
    g_tf_rest.composed = engine_compose_at_rest(tf_rest_compose, &r, &need);
    json_buf_free(&js);
    tf_floor_lift();
    engine_frontier_census(&g_tf_rest.at_floor);
    engine_compose_at_rest(tf_rest_compose, &r, &need);
    json_buf_free(&js);
    engine_frontier_census(&g_tf_rest.lifted);
}

/* `salehead`'s act (fixture/sale.h): at the first payment whose bill lists /api/sl-head-owed, reads the most entries
   any member's delta holds in its head or one segment of its chain (`entries`) and the largest block any of them
   holds (`block`), then sells every member but the one switched in and moves their bytes and the segments only they
   stand on to the disk tier, as tf_sale_many_act does; `gave` the members given back and `chained` the segment moves.
   `before` and `after` are the frontier census around the moves. */
typedef struct { int done; long entries, gave, chained; size_t block; EngineFrontierCensus before, after; } TfHeadState;
static TfHeadState g_tf_head;
static void tf_sale_head_act(void) {
    const char *urls = engine_pending_fetches();

    if (g_tf_pressure_none || g_tf_head.done || !strstr(urls, "/api/sl-head-owed")) return;
    g_tf_head.done = 1;
    for (int m = 0; m < flow_count(); m++) {
        const CowDelta *d = flow_at(m)->delta;
        long entries = 0;
        size_t block;

        if (!d) continue;
        cow_delta_head_stats(d, &entries, NULL);
        if (entries > g_tf_head.entries) g_tf_head.entries = entries;
        entries = cow_delta_seg_entries_max(d);
        if (entries > g_tf_head.entries) g_tf_head.entries = entries;
        block = cow_delta_block_max(d);
        if (block > g_tf_head.block) g_tf_head.block = block;
    }
    engine_frontier_census(&g_tf_head.before);
    while (tf_sellable() > (flow_running() != NULL) && engine_reclaim_at_rest() > 0) g_tf_head.gave++;
    while (tf_bytes_resident() > 0 && engine_reclaim_at_rest() > 0) { }
    while (cow_chain_loose() > 0 && engine_reclaim_at_rest() > 0) g_tf_head.chained++;
    engine_frontier_census(&g_tf_head.after);
}

/* `censusblock`'s act (fixture/sale.h): at each payment whose bill lists /api/cb-owed, takes the order's census and
   the realm-holder census each inside a block watch (solver/c_alloc.h). `members` is the largest frontier the order's
   census was taken over and `block` the largest single request it asked; `segs` the most frozen segments the
   realm-holder census walked, `realm_block` its largest request and `realm_taken` whether it answered over a live
   child realm (RealmHolders' `max` is -1 when none is live, and the census then walks nothing). */
typedef struct {
    long members, segs;
    size_t block, realm_block, doc_bytes, doc_block;
    int realm_taken;
} TfCblockState;
static TfCblockState g_tf_cblock;
static void tf_census_block_act(JSContext *ctx, const char *urls) {
    static WfqCensus w;
    RealmHolders hold;
    JsonBuf doc = { 0 };
    long segs = 0, entries = 0;
    CAllocBlockWatch outer;
    size_t got;
    int taken;

    if (!strstr(urls, "/api/cb-owed")) return;
    /* The result document composed between steps as the host's partial emission composes it, and the largest
       block that composition asked for. */
    outer = c_alloc_block_watch_open(C_ALLOC_NO_CEILING, "the test's measurement");
    taken = result_json_at_rest(&doc, ctx, NULL, RESULT_WHOLE);
    got = c_alloc_block_watch_take(outer);
    if (taken && doc.n > g_tf_cblock.doc_bytes) { g_tf_cblock.doc_bytes = doc.n; g_tf_cblock.doc_block = got; }
    json_buf_free(&doc);
    outer = c_alloc_block_watch_open(C_ALLOC_NO_CEILING, "the test's measurement");
    flow_wfq_census(&w);
    got = c_alloc_block_watch_take(outer);
    if (w.members > g_tf_cblock.members) { g_tf_cblock.members = w.members; g_tf_cblock.block = got; }
    cow_chain_stats(&segs, &entries);
    outer = c_alloc_block_watch_open(C_ALLOC_NO_CEILING, "the test's measurement");
    taken = realm_holders_census(&hold) && hold.max >= 0;
    got = c_alloc_block_watch_take(outer);
    if (segs > g_tf_cblock.segs) {
        g_tf_cblock.segs = segs;
        g_tf_cblock.realm_block = got;
        g_tf_cblock.realm_taken = taken;
    }
}

/* The act sells the page's own run too, so it waits for a payment at which that one is switched out (TF_SALE_OTHER). */
#define TF_SALE_OWN 8u
/* The documents' owed requests, each with how its sale is taken. */
static const struct { const char *url; unsigned how; } OWED[] = {
    { "/api/sl-forced-owed", TF_SALE_OWN },
    { "/api/sl-own-owed", 0 },
    { "/api/sl-floor-owed", TF_SALE_FLOOR },
    { "/api/sl-async-owed", 0 },
    { "/api/sl-keep-owed", 0 },
    { "/api/sl-ctor-owed", TF_SALE_OWN },
    { "/api/sl-catch-owed", 0 },
    { "/api/sl-pexec-owed", TF_SALE_OWN },
    { "/api/sl-asyncfn-owed", TF_SALE_OWN },
    { "/api/sl-root-owed", TF_SALE_OWN },
    { "/api/sl-apply-owed", TF_SALE_OWN },
    { "/api/sl-asyncres-owed", TF_SALE_OWN },
    { "/api/sl-find-owed", TF_SALE_OWN },
    { "/api/sl-cell-owed", TF_SALE_OWN },
    { "/api/sl-swap-owed", TF_SALE_OWN },
    { "/api/sl-dispatch-owed", TF_SALE_OWN },
    { "/api/sl-usp-owed", 0 },
    { "/api/sl-spread-owed", TF_SALE_OWN },
    { "/api/sl-cdp-owed", 0 },
    { "/api/sl-rf-owed", TF_SALE_OWN },
    { "/api/sl-store-owed", 0 },
    { "/api/sl-take-owed", 0 },
    { "/api/sl-await-owed", 0 },
    { "/api/sl-indexof-owed", 0 },
    { "/api/sl-pairs-owed", 0 },
    { "/api/sl-pairsof-owed", 0 },
    { "/api/sl-wide-owed", TF_SALE_FLOOR | TF_SALE_WIDE },
    { "/api/sl-dom-owed", 0 },
    { "/api/sl-tokens-owed", 0 },
    { "/api/sl-mark-owed", 0 },
    { "/api/sl-awaitrej-owed", 0 },
    { "/api/sl-drive-owed", 0 },
    { "/api/sl-wproxy-owed", 0 },
    { "/api/sl-unfunded-owed", TF_SALE_FLOOR | TF_SALE_UNFUNDED },
};
static TfSaleState g_tf_sale;

/* Whether the page's own run stands resident and switched out, with work done. */
static bool tf_sale_own_ready(void) {
    for (int i = 0; flow_at(i); i++) {
        const Flow *f = flow_at(i);

        if (flow_observed(f) && f != flow_running() && !flow_cold(f) && !flow_held(f) && f->picks > 0) return true;
    }
    return false;
}

/* Whether the act of row `i` waits for a later payment, its request owed until then. */
static bool tf_sale_waits(size_t i) {
    return OWED[i].how & TF_SALE_OWN ? !tf_sale_own_ready()
                                     : !strcmp(OWED[i].url, "/api/sl-keep-owed") && !tf_keep_ready();
}

/* The sale documents' act: the sale (tf_sale_at) at the first payment whose bill lists one of their owed requests and
   which its document's sale does not wait past, after `salemany`'s and `salebig`'s. `salekeep`'s holder is taken once
   the sale's floor is placed. */
static const char *tf_sale_act(const char *urls) {
    urls = tf_sale_big_act(tf_sale_many_act(urls));
    if (g_tf_pressure_none) return urls;
    for (size_t i = 0; !g_tf_sale.listed && i < COUNTOF(OWED); i++)
        if (strstr(urls, OWED[i].url) && !tf_sale_waits(i))
            urls = tf_sale_at(&g_tf_sale, OWED[i].url, OWED[i].how & ~TF_SALE_OWN,
                              !strcmp(OWED[i].url, "/api/sl-keep-owed") ? tf_keep_take : NULL);
    return urls;
}

static void sale_act(JSContext *ctx) {
    tf_sale_rest_act(ctx, engine_pending_fetches());
    tf_census_block_act(ctx, engine_pending_fetches());
    tf_sale_head_act();
    (void)tf_sale_act(engine_pending_fetches());
    tf_keep_watch();
}

/* The host owes the reply of a document whose act waits until the act has sold: served at the payment that first lists
   the request, it would leave the act nothing owed to sell. `line` is the request's address or its line of the bill. */
static int sale_holds(const char *line) {
    if (g_tf_pressure_none || g_tf_sale.listed) return 0;
    for (size_t i = 0; i < COUNTOF(OWED); i++)
        if (strstr(line, OWED[i].url)) return OWED[i].how & TF_SALE_OWN || !strcmp(OWED[i].url, "/api/sl-keep-owed");
    return 0;
}
static int sale_hold(const TfAsk *a) { return sale_holds(a->abs); }

static JSValue sale_reply(JSContext *ctx, const TfAsk *a) {
    return !strcmp(a->abs, TF_BODY_FLOOR_URL) ? tf_body_floor(ctx) : JS_UNINITIALIZED;
}

/* Whether [from, to) holds `needle`. */
static int tf_span_has(const char *from, const char *to, const char *needle) {
    size_t n = strlen(needle);
    for (const char *p = from; p + n <= to; p++) if (!memcmp(p, needle, n)) return 1;
    return 0;
}

/* The sum of a census histogram `key` (its name, colon and bracket) from bucket `from` on; -1 when absent. */
static long tf_hist_above(const char *js, const char *key, int from) {
    const char *at = strstr(js, key);
    long sum = 0;
    char *end;

    if (!at) return -1;
    at += strlen(key);
    for (int i = 0; *at && *at != ']'; i++) {
        long v = strtol(at, &end, 10);
        if (end == at) return -1;
        if (i >= from) sum += v;
        at = *end == ',' ? end + 1 : end;
    }
    return sum;
}

/* The rows of the sale documents (fixture/sale.h). sale-forced-returns, sale-own-returns: the member owing the
   request was sold at the act, written (`soldRestores`), restored (`restored`), and its report is in the result.
   sale-forced-stays-listed, sale-own-stays-listed: the bill after the sale still lists what the sold member
   owes. sale-control-reaches: the shape with no act reports with nothing sold. sale-floor-sells: with every
   allocation refused at the act, the members were sold, a sale's census ran on storage it funded, and the bill
   after still lists the owed request. sale-async-returns: as sale-forced-returns, for a member whose delta holds
   a pre-fork promise's settlement, its report reading the restored value. sale-keep-same-record: a record a
   holder outside the member names (g_tf_keep) comes back as itself (`soldNamed`), answered.
   sale-ctor-busy-returns, sale-catch-busy-returns, sale-pexec-*, sale-asyncfn-*, sale-apply-returns,
   sale-find-*: a member sold in a constructor's body, inside a `try`, in a promise executor two
   Reflect.construct calls reached, in an async body before its first await, in a frame apply pushed
   with no arguments, or in a find predicate a some callback called, waits on no gap of the kinds each row
   names, returns and reports. sale-root-surveyed: a member resting in a machine a reaction called was sold, and
   the census's survey of its parked ring named the machine. sale-anchor-written: in `sale`, no sale waited on a
   keyed read's anchor. */
/* sale-chain-spill-returns: in salefloor, asked on after the sales, the floor moved a frozen segment to the disk
   tier, then shed the written stubs' snapshots before it answered, and the owing member reported. sale-cell-*: as sale-forced-returns, for a member
   whose head holds a closure cell made before its fork, its report reading the cell back. sale-asyncres-written:
   the census's survey of a sold member's parked reaction met no await continuation's resume frame or resolving
   function without a writer. sale-asyncres-returns: as sale-forced-returns, for the member sold in that parked
   reaction, its report reading the count the resumed body computed. sale-swap-*: as sale-forced-returns, for a
   member whose head holds an await continuation's activation swap, its report reading the resumed body's write.
   sale-dispatch-*: as sale-find-*, for a member sold in an event listener the dispatch machine called. sale-usp-*:
   as sale-find-*, for a member sold resting at the fork URLSearchParams.get asked of a list parsed from the query,
   its report reading the arm that holds the tuple. sale-spread-*: as sale-find-*, for a member sold in a Proxy's
   getOwnPropertyDescriptor trap an object spread called. */
/* sale-cdp-*: as sale-find-*, for a member sold in a keyed read an object spread's machine requested, the machine's
   read in flight. sale-rf-*: as sale-find-*, for a member sold in the `then` getter a promise resolving function's
   machine reads.
   sale-store-*: as sale-forced-returns, for a member holding a Storage object born in its own flow.
   sale-take-world: a member sold resting in Iterator.prototype.take's limit coercion closed nothing in any world of
   the member owing the reply, which reported after a throw of its own. sale-await-*: as sale-find-*, for a member
   sold holding an activation suspended at its await that only the await continuation's closures name.
   sale-indexof-*, sale-pairs-*: as sale-find-*, for a member sold in a getter Array.prototype.indexOf read, or at a
   Web IDL pair iterator's next. sale-pairsof-*: as sale-pairs-*, for that next called by a for-of loop. */
/* sale-dom-*: as sale-store-*, for a member whose DOM head holds a created element's link and an attribute it set
   on a baseline element. sale-tokens-*: the same for a member holding the DOMTokenList its own read built and the
   class attribute the list wrote. sale-mark-*: the same for a member holding a PerformanceMark it minted.
   sale-awaitrej-*: as sale-await-*, for a member holding the queued job of a rejection its activation awaits. */
/* sale-body-floor-funded: in salebody, the owed reply's record was built with the allocator at its floor, a member
   was sold to fund it, and it holds the whole body. sale-body-floor-reports: the owing member reported the body's
   length. sale-wide-floor-refused: in salewide, a sale at the floor whose storage outgrew the block it gave back
   was refused (`saleRefused`) and withdrawn with the member resident (`pagedWithdrawn`) rather than stopping the
   run. sale-wide-floor-sized: that refusal's need sized the next block above the first (`saleNeedMaxKiB`).
   sale-unfunded-releases: in saleunfunded, a sale ran without its block (`saleUnfunded`) at the floor.
   sale-unfunded-returns: a member holding the created elements reported them after those sales.
   sale-unfunded-compile: a release in that act, at the floor, dropped a module compile parked part-way through
   pass 2, whose abandon must free what the pass holds without asking the allocator. sale-unfunded-compile-returns:
   the member holding the module ran it to its report after that act.
   sale-step-sells: in salestep, the `#sell` arm's own code asked the refusal edge from inside its step and it sold
   a member. sale-step-head-kept: that arm's heap and DOM heads held as many entries after the sales as before, and
   its generation stamp was its own again. sale-step-returns: both arms reported, the sold one after its pick. */
/* The salemany rows. sale-many-index: a pick the dev oracle compared stood over a thousand written stubs, and the
   index answered every compared ask as a walk of the order did. sale-many-spill-index: the pager's pick of the
   stub whose bytes go to the disk tier stood over a thousand written stubs and read at most four per family it
   read off an index. sale-many-chain-index: the chain spill's pick stood over a thousand written stubs, set stubs
   aside and had cow.c wake some. sale-many-chain-oracle: the dev oracle compared the chain spill's answers with a
   walk of the written list. The two oracle rows are unaskable in a release build, which compiles neither oracle
   (solver/flow.c's flow_pick_oracle and flow_sx_oracle) and states their census rows as 0.
   sale-many-pin-spill: a frozen path-constraint segment only written stubs stood on moved to the disk tier with a
   stub's bytes (`pinSegSpilled`), and a restore read one back (`pinSegFilled`). sale-many-shed: past the moves,
   the floor's next ask shed a written stub's snapshot (`snapsShed`). */
/* The salehead rows. sale-head-pages: the act read a delta holding at least half the arm's entries in its head or one
   segment, and no block a member's delta held was over a page. sale-head-returns: a member was sold, a segment moved
   to the disk tier and a restore read one back, and a member reported every property its arm wrote. */
/* The salerest rows. sale-rest-refusal-read: the result document composed between steps at the floor met a refused
   attempt, counted with the sizes it was refused at, and its twin with the floor lifted met none. sale-rest-funded:
   the composition at the floor answered a document, or was refused only once the refusal edge had moved every
   written member's bytes and met its floor.
   sale-rest-one-round: its refused attempts numbered at most two past the bit length of its last refused ask. */
/* sale-drive-restored: in saledrive, no sale waited for the reason "drive" and a pick restored a written stub
   (`restored`). sale-drive-returns: the drive owing the request reported within the session. */

/* The `_cold` census's owner object `obj` (`floorOwnersKiB` or `liveOwnersKiB`): answers its row count (0 when
   absent) and sets the rows' sum and the `unnamed`, `js` and `flows` rows (-1 where absent). */
static int tf_floor_owners(const char *js, const char *obj, long *sum, long *unnamed, long *rt, long *flows) {
    const char *h = strstr(js, "\"_cold\":{"), *p;
    char k0[48];
    int rows = 0;

    *sum = 0; *unnamed = *rt = *flows = -1;
    snprintf(k0, sizeof k0, "\"%s\":{", obj);
    p = h ? strstr(h, k0) : NULL;
    if (!p) return 0;
    p += strlen(k0);
    while (*p == '"') {
        const char *k = p + 1, *q = strchr(k, '"');
        long v;

        if (!q || q[1] != ':') return 0;
        v = strtol(q + 2, (char **)&p, 10);
        if (!strncmp(k, "unnamed\"", 8)) *unnamed = v;
        if (!strncmp(k, "js\"", 3)) *rt = v;
        if (!strncmp(k, "flows\"", 6)) *flows = v;
        *sum += v;
        rows++;
        if (*p == ',') p++;
    }
    return *p == '}' ? rows : 0;
}

/* The `_cold` census's member object `obj` (`memberSnapBits`, `memberBorn`, `memberReworkBits`), each row
   `"k":[members,snapshotKiB,recipeKiB]`:
   answers its row count (0 when absent or malformed), sets the members' sum and the members of row `key`
   (-1 where absent). */
static int tf_member_rows(const char *js, const char *obj, const char *key, long *members, long *at_key) {
    const char *h = strstr(js, "\"_cold\":{"), *p;
    char k0[48];
    size_t kl = strlen(key);
    int rows = 0;

    *members = 0; *at_key = -1;
    snprintf(k0, sizeof k0, "\"%s\":{", obj);
    p = h ? strstr(h, k0) : NULL;
    if (!p) return 0;
    p += strlen(k0);
    while (*p == '"') {
        const char *k = p + 1, *q = strchr(k, '"');
        long m;

        if (!q || q[1] != ':' || q[2] != '[') return 0;
        m = strtol(q + 3, (char **)&p, 10);
        for (int f = 0; f < 2; f++) {
            if (*p != ',') return 0;
            strtol(p + 1, (char **)&p, 10);
        }
        if (*p++ != ']') return 0;
        if ((size_t)(q - k) == kl && !strncmp(k, key, kl)) *at_key = m;
        *members += m;
        rows++;
        if (*p == ',') p++;
    }
    return *p == '}' ? rows : 0;
}

static void probes_sale(const char *js, Probe *tab, int *n) {
    const char *fwhy = NULL, *owhy = NULL, *cwhy = NULL, *lwhy = NULL, *xwhy = NULL;
    const char *cat = strstr(js, "\"saleCensus\":{\"n\":");
    long censused = cat ? strtol(cat + strlen("\"saleCensus\":{\"n\":"), NULL, 10) : -1;
    int xt = 1;
    long sold = tf_result_long(js, "sold");
    long wrote = tf_result_long(js, "soldRestores");
    long restored = tf_result_long(js, "restored");
    long named = tf_result_long(js, "soldNamed");
    /* A session whose stated RAM share stands below its live bytes at every ask has every written stub's snapshot
       shed, so a sold member comes back by its recipe and `restored` stays 0. */
    const bool all_shed = tf_result_long(js, "ramShare") < ENGINE_RAM_SHARE_DEFAULT && wrote > 0 &&
                          tf_result_long(js, "snapsShed") == wrote && tf_result_long(js, "rebuilt") > 0;
    int ft = 1, ot = 1, ct = 1, lt = 1, yt = 1, kt = 1, rt = 1, ht = 1, pr = 1, pm = 1, pl = 1, pt = 1;
    const char *awhy = NULL, *kwhy = NULL, *rwhy = NULL, *hwhy = NULL, *gk = strstr(js, "\"waitsGapKinds\":{");
    const char *prwhy = NULL, *pmwhy = NULL, *plwhy = NULL, *ptwhy = NULL, *awwhy = NULL, *arwhy = NULL;
    int aw = 1, ar = 1, rs = 1, an = 1, ap = 1, rw = 1, rr = 1, fw = 1, fr = 1, cw = 1, cr = 1, sw = 1, sr = 1;
    int dw = 1, dr = 1, mi = 1, ms = 1, mc = 1, uw = 1, ur = 1, pw = 1, pq = 1;
    const char *uwwhy = NULL, *urwhy = NULL, *pwwhy = NULL, *pqwhy = NULL;
    const char *cdwwhy = NULL, *cdrwhy = NULL;
    int cdw = 1, cdr = 1;
    int rfw = 1, rfr = 1;
    const char *rfwwhy = NULL, *rfrwhy = NULL;
    const char *stwwhy = NULL, *strwhy = NULL;
    int stw = 1, str = 1;
    int tkw = 1;
    const char *tkwwhy = NULL;
    int aww = 1, awr = 1;
    const char *awwwhy = NULL, *awrwhy = NULL;
    int ixw = 1, ixr = 1, prw = 1, prr = 1;
    const char *ixwwhy = NULL, *ixrwhy = NULL, *prwwhy = NULL, *prrwhy = NULL;
    int pfw = 1, pfr = 1;
    const char *pfwwhy = NULL, *pfrwhy = NULL;
    const char *bfwhy = NULL, *brwhy = NULL;
    int bf = 1, br = 1;
    const char *wfwhy = NULL, *wswhy = NULL;
    int wf = 1, ws = 1;
    int dmw = 1, dmr = 1, tlw = 1, tlr = 1, pmw = 1, pmr = 1, ajw = 1, ajr = 1;
    const char *dmwwhy = NULL, *dmrwhy = NULL, *tlwwhy = NULL, *tlrwhy = NULL, *pmwwhy = NULL, *pmrwhy = NULL;
    const char *ajwwhy = NULL, *ajrwhy = NULL;
    int wpw = 1, wpr = 1;
    const char *wpwwhy = NULL, *wprwhy = NULL;
    const char *rswhy = NULL, *anwhy = NULL, *apwhy = NULL, *rwwhy = NULL, *rrwhy = NULL, *fwwhy = NULL;
    const char *frwhy = NULL, *cwwhy = NULL, *crwhy = NULL, *swwhy = NULL, *srwhy = NULL, *dwwhy = NULL, *drwhy = NULL;
    const char *miwhy = NULL, *mswhy = NULL, *mcwhy = NULL, *mpwhy = NULL, *mowhy = NULL, *mshwhy = NULL;
    int mp = 1, mo = 1, msh = 1;
    const char *gk_end = gk ? strchr(gk, '}') : NULL;

    fold_row(&lt, &lwhy, g_tf_sale.listed && g_tf_sale.gave > 0 && sold > 0,
             "the act sold nothing: no bill listed the owed request with a member to sell beside the one switched "
             "in, so the row's premise did not arise");
    fold_row(&lt, &lwhy, g_tf_sale.relisted,
             "the bill taken after the sale no longer lists the owed request, so the sale withdrew a request its "
             "sold member still owes");

    fold_row(&ft, &fwhy, g_tf_sale.listed && g_tf_sale.gave > 0 && sold > 0,
             "the act sold nothing: no bill listed /api/sl-forced-owed with a member to sell beside the one "
             "switched in, so the row's premise did not arise");
    fold_row(&ft, &fwhy, (wrote > 0 && restored > 0) || all_shed,
             "NOT REACHED: no sold member was restored from its written bytes (`soldRestores`, `restored`): the sale wrote "
             "nothing a pick could rehydrate, or no pick reached a written stub");
    fold_row(&ft, &fwhy, param_value_is(js, "/api/sl-forced-done", "b", "22"),
             "NOT REACHED: no /api/sl-forced-done?b=22 record, so the member sold while it owed "
             "/api/sl-forced-owed did not return within the session");
    fold_row(&ot, &owhy, g_tf_sale.listed && g_tf_sale.gave > 0 && sold > 0,
             "the act sold nothing: no bill listed /api/sl-own-owed with a member to sell beside the one "
             "switched in, so the row's premise did not arise");
    fold_row(&ot, &owhy, wrote > 0 && restored > 0,
             "NOT REACHED: no sold member was restored from its written bytes (`soldRestores`, `restored`): the sale wrote "
             "nothing a pick could rehydrate, or no pick reached a written stub");
    fold_row(&yt, &awhy, g_tf_sale.listed && g_tf_sale.gave > 0 && sold > 0,
             "the act sold nothing: no bill listed /api/sl-async-owed with a member to sell beside the one "
             "switched in, so the row's premise did not arise");
    fold_row(&yt, &awhy, wrote > 0 && restored > 0,
             "NOT REACHED: no sold member was restored from its written bytes (`soldRestores`, `restored`)");
    fold_row(&yt, &awhy, param_value_is(js, "/api/sl-async-done", "b", "22"),
             "NOT REACHED: no /api/sl-async-done?b=22 record, so the member sold while it owed /api/sl-async-owed "
             "did not return within the session");
    fold_row(&yt, &awhy, param_value_is(js, "/api/sl-async-done", "v", "7"),
             "the returned member read its pre-fork promise as other than fulfilled with 7: its delta's settlement "
             "did not come back with it");
    fold_row(&kt, &kwhy, g_tf_keep.held && g_tf_sale.gave > 0 && sold > 0,
             "NOT ARMED: the act held no record of /api/sl-keep-owed or sold nothing, so no member was sold while "
             "a holder outside it named its record");
    fold_row(&kt, &kwhy, wrote > 0 && restored > 0,
             "NOT REACHED: no sold member was restored from its written bytes (`soldRestores`, `restored`)");
    fold_row(&kt, &kwhy, named > 0,
             "no sale read anything back as itself (`soldNamed`): the held record was written by content although "
             "a holder outside the sold member still named it");
    fold_row(&kt, &kwhy, !g_tf_keep.split,
             "the restored member's register names another record for /api/sl-keep-owed than the one held: its "
             "bytes rebuilt a copy of an object a holder outside them still named");
    fold_row(&kt, &kwhy, g_tf_keep.answered,
             "the held record of /api/sl-keep-owed was never answered: the reply went to a record other than the "
             "one its holder names");
    fold_row(&kt, &kwhy, param_value_is(js, "/api/sl-keep-done", "b", "22"),
             "NOT REACHED: no /api/sl-keep-done?b=22 record, so the member sold while it owed /api/sl-keep-owed did "
             "not return within the session");
    fold_row(&rt, &rwhy, g_tf_sale.listed && g_tf_sale.gave > 0 && sold > 0,
             "NOT ARMED: the act sold nothing, so no member parked in a constructor's body was sold");
    fold_row(&rt, &rwhy, tf_hist_above(js, "\"hFrameHeap\":[", 1) > 0,
             "NOT ARMED: no sale's member held a heap frame (`hFrameHeap`), so none was sold in the constructor's "
             "body");
    fold_row(&rt, &rwhy, gk != NULL && gk_end != NULL,
             "the result carries no sale census `waitsGapKinds`, so what the sales waited on is unread");
    fold_row(&rt, &rwhy, gk_end && !tf_span_has(gk, gk_end, "\"frame call\"") &&
                         !tf_span_has(gk, gk_end, "\"cont CONSTRUCT\""),
             "a sale waited on `frame call` or `cont CONSTRUCT`: a member parked in a constructor's body was not "
             "written");
    fold_row(&rt, &rwhy, wrote > 0 && restored > 0,
             "NOT REACHED: no sold member was restored from its written bytes (`soldRestores`, `restored`)");
    fold_row(&rt, &rwhy, param_value_is(js, "/api/sl-ctor-busy", "n", "100000"),
             "NOT REACHED: no /api/sl-ctor-busy?n=100000 record, so the member sold in the constructor's body did "
             "not return within the session with the count its body computed");
    fold_row(&ht, &hwhy, g_tf_sale.listed && g_tf_sale.gave > 0 && sold > 0,
             "NOT ARMED: the act sold nothing, so no member holding a catch offset was sold");
    fold_row(&ht, &hwhy, gk_end && !tf_span_has(gk, gk_end, "\"tag 5\""),
             "a sale waited on `tag 5`: a member holding a catch offset among its frame's values was not written, "
             "or the result carries no `waitsGapKinds`");
    fold_row(&ht, &hwhy, wrote > 0 && restored > 0,
             "NOT REACHED: no sold member was restored from its written bytes (`soldRestores`, `restored`)");
    fold_row(&ht, &hwhy, param_value_is(js, "/api/sl-catch-busy", "n", "100000"),
             "NOT REACHED: no /api/sl-catch-busy?n=100000 record, so the member sold inside the `try` did not return "
             "within the session with its count");
    {
        const int armed = g_tf_sale.listed && g_tf_sale.gave > 0 && sold > 0 &&
                          tf_hist_above(js, "\"hFrameHeap\":[", 1) > 0;
        const char *unarmed = "NOT ARMED: the act sold nothing, or no sold member held a heap frame (`hFrameHeap`), so "
                              "none was sold in the executor";

        fold_row(&pr, &prwhy, armed, unarmed);
        fold_row(&pr, &prwhy, gk_end && !tf_span_has(gk, gk_end, "\"cont PROMISE_EXEC\""),
                 "a sale waited on `cont PROMISE_EXEC`, or the result carries no `waitsGapKinds`: the executor's "
                 "record was not written");
        fold_row(&pm, &pmwhy, armed, unarmed);
        fold_row(&pm, &pmwhy, gk_end && !tf_span_has(gk, gk_end, "\"step 28.1.2 Reflect.construct\"") &&
                              !tf_span_has(gk, gk_end, "\"stepField array\""),
                 "a sale waited on the Reflect.construct machine or its `array` field, or the result carries no "
                 "`waitsGapKinds`: the machine that requested a construct was not written");
        fold_row(&pl, &plwhy, armed, unarmed);
        fold_row(&pl, &plwhy, gk_end && !tf_span_has(gk, gk_end, "\"cont CONSTRUCT\""),
                 "a sale waited on `cont CONSTRUCT`, or the result carries no `waitsGapKinds`: a constructor body a "
                 "machine requested was not written with its requester link");
        fold_row(&pt, &ptwhy, armed, unarmed);
        fold_row(&pt, &ptwhy, wrote > 0 && restored > 0,
                 "NOT REACHED: no sold member was restored from its written bytes (`soldRestores`, `restored`)");
        fold_row(&pt, &ptwhy, param_value_is(js, "/api/sl-pexec-busy", "n", "100000"),
                 "NOT REACHED: no /api/sl-pexec-busy?n=100000 record, so the member sold in the executor did not "
                 "return within the session with its count");
    }
    {
        const int armed = g_tf_sale.listed && g_tf_sale.gave > 0 && sold > 0 &&
                          tf_hist_above(js, "\"hFrameHeap\":[", 1) > 0;
        const char *unarmed = "NOT ARMED: the act sold nothing, or no sold member held a heap frame (`hFrameHeap`), so "
                              "none was sold in the async body";

        fold_row(&aw, &awwhy, armed, unarmed);
        fold_row(&aw, &awwhy, gk_end && !tf_span_has(gk, gk_end, "\"frame async\"")
                                  && !tf_span_has(gk, gk_end, "\"frame asyncHeld\""),
                 "a sale waited on `frame async` or `frame asyncHeld`, or the result carries no `waitsGapKinds`: an "
                 "async function's heap frame was not written");
        fold_row(&ar, &arwhy, armed, unarmed);
        fold_row(&ar, &arwhy, wrote > 0 && restored > 0,
                 "NOT REACHED: no sold member was restored from its written bytes (`soldRestores`, `restored`)");
        fold_row(&ar, &arwhy, param_value_is(js, "/api/sl-asyncfn-busy", "n", "100000"),
                 "NOT REACHED: no /api/sl-asyncfn-busy?n=100000 record, so the member sold in the async body did "
                 "not return within the session with its count");
    }
    {
        const int armed = g_tf_sale.listed && g_tf_sale.gave > 0 && sold > 0;

        const char *gs = strstr(js, "\"graphGapSales\":{"), *gs_end = gs ? strchr(gs, '}') : NULL;

        fold_row(&rs, &rswhy, armed, "NOT ARMED: the act sold nothing");
        fold_row(&rs, &rswhy, gs_end && tf_span_has(gs, gs_end, "JSON.parse"),
                 "no sale's census named JSON.parse's machine in `graphGapSales`, so no member was sold resting in "
                 "the machine the reaction called, or its parked ring was not surveyed");
    }
    fold_row(&ap, &apwhy, g_tf_sale.listed && g_tf_sale.gave > 0 && sold > 0 &&
                              tf_hist_above(js, "\"hFrameHeap\":[", 1) > 0,
             "NOT ARMED: the act sold nothing, or no sold member held a heap frame (`hFrameHeap`)");
    fold_row(&ap, &apwhy, wrote > 0 && restored > 0,
             "NOT REACHED: no sold member was restored from its written bytes (`soldRestores`, `restored`)");
    fold_row(&ap, &apwhy, param_value_is(js, "/api/sl-apply-busy", "n", "100000"),
             "NOT REACHED: no /api/sl-apply-busy?n=100000 record, so the member sold in the frame the apply "
             "pushed did not return within the session with its count");
    {
        const char *gg = strstr(js, "\"graphGapSales\":{"), *gg_end = gg ? strchr(gg, '}') : NULL;
        const char *pk = cat ? strstr(cat, "\"parks\":") : NULL;
        const int armed = g_tf_sale.listed && g_tf_sale.gave > 0 && sold > 0 && gg_end && pk &&
                          strtol(pk + strlen("\"parks\":"), NULL, 10) > 0;
        const char *unarmed = "NOT ARMED: the act sold nothing, or no sale's census reached a parked base (`parks` "
                              "in `saleCensus`), so no member was sold in a parked reaction";

        fold_row(&rw, &rwwhy, armed, unarmed);
        fold_row(&rw, &rwwhy, gk_end && !tf_span_has(gk, gk_end, "\"frame asyncResume\"")
                                  && !tf_span_has(gk, gk_end, "\"class AsyncFunctionRe")
                                  && !tf_span_has(gg, gg_end, "\"frame asyncResume\"")
                                  && !tf_span_has(gg, gg_end, "\"class AsyncFunctionRe"),
                 "a sale or its census's survey of its parked ring met `frame asyncResume` or an await "
                 "continuation's resolving function's class: the frame an await continuation pushed was not written");
        fold_row(&rr, &rrwhy, armed, unarmed);
        fold_row(&rr, &rrwhy, wrote > 0 && restored > 0,
                 "NOT REACHED: no sold member was restored from its written bytes (`soldRestores`, `restored`)");
        fold_row(&rr, &rrwhy, param_value_is(js, "/api/sl-asyncres-busy", "n", "100000"),
                 "NOT REACHED: no /api/sl-asyncres-busy?n=100000 record, so the member sold in the parked reaction "
                 "did not return within the session with its count");
    }
    {
        const int armed = g_tf_sale.listed && g_tf_sale.gave > 0 && sold > 0 &&
                          tf_hist_above(js, "\"hFrameHeap\":[", 1) > 0;
        const char *unarmed = "NOT ARMED: the act sold nothing, or no sold member held a heap frame (`hFrameHeap`), so "
                              "none was sold in the find predicate";

        fold_row(&fw, &fwwhy, armed, unarmed);
        fold_row(&fw, &fwwhy, gk_end && !tf_span_has(gk, gk_end, "Array.prototype.find\"")
                                  && !tf_span_has(gk, gk_end, "Array.prototype.some\""),
                 "a sale waited on the find or the some machine, or the result carries no `waitsGapKinds`: a "
                 "machine the predicate's frame waits on was not written");
        fold_row(&fr, &frwhy, armed, unarmed);
        fold_row(&fr, &frwhy, wrote > 0 && restored > 0,
                 "NOT REACHED: no sold member was restored from its written bytes (`soldRestores`, `restored`)");
        fold_row(&fr, &frwhy, param_value_is(js, "/api/sl-find-busy", "n", "100000"),
                 "NOT REACHED: no /api/sl-find-busy?n=100000 record, so the member sold in the find predicate did not "
                 "return within the session with its count");
    }
    {
        const int armed = g_tf_sale.listed && g_tf_sale.gave > 0 && sold > 0 &&
                          tf_hist_above(js, "\"hFrameHeap\":[", 1) > 0;
        const char *unarmed = "NOT ARMED: the act sold nothing, or no sold member held a heap frame (`hFrameHeap`), so "
                              "none was sold in the listener";

        fold_row(&dw, &dwwhy, armed, unarmed);
        fold_row(&dw, &dwwhy, gk_end && !tf_span_has(gk, gk_end, "DOM §2.9 dispatch\"")
                                  && !tf_span_has(gk, gk_end, "\"stepField cache\""),
                 "a sale waited on the dispatch machine or a `cache` field, or the result carries no `waitsGapKinds`: "
                 "the machine the listener's frame waits on was not written");
        fold_row(&dr, &drwhy, armed, unarmed);
        fold_row(&dr, &drwhy, wrote > 0 && restored > 0,
                 "NOT REACHED: no sold member was restored from its written bytes (`soldRestores`, `restored`)");
        fold_row(&dr, &drwhy, param_value_is(js, "/api/sl-dispatch-busy", "n", "100000"),
                 "NOT REACHED: no /api/sl-dispatch-busy?n=100000 record, so the member sold in the listener did not "
                 "return within the session with its count");
    }
    {
        const int armed = g_tf_sale.listed && g_tf_sale.gave > 0 && sold > 0 &&
                          tf_hist_above(js, "\"hFrameHeap\":[", 1) > 0;
        const char *unarmed = "NOT ARMED: the act sold nothing, or no sold member held a heap frame (`hFrameHeap`), so "
                              "none was sold resting in the get/has machine's anchor";

        fold_row(&uw, &uwwhy, armed, unarmed);
        fold_row(&uw, &uwwhy, gk_end && !tf_span_has(gk, gk_end, "URLSearchParams class the get(name)")
                                  && !tf_span_has(gk, gk_end, "\"stepField buf\"")
                                  && !tf_span_has(gk, gk_end, "\"stepField views\""),
                 "a sale waited on the get/has machine, a `buf` field or an unaudited state (`views`), or the "
                 "result carries no `waitsGapKinds`: the IDL member's machine resting at its ask was not written");
        fold_row(&ur, &urwhy, armed, unarmed);
        fold_row(&ur, &urwhy, wrote > 0 && restored > 0,
                 "NOT REACHED: no sold member was restored from its written bytes (`soldRestores`, `restored`)");
        fold_row(&ur, &urwhy, param_value_is(js, "/api/sl-usp-busy", "n", "100000")
                                  && param_value_is(js, "/api/sl-usp-busy", "g", "1"),
                 "NOT REACHED: no /api/sl-usp-busy record with n=100000 and g=1, so the member sold at the ask "
                 "did not return within the session on the arm whose query holds the tuple");
    }
    {
        const int armed = g_tf_sale.listed && g_tf_sale.gave > 0 && sold > 0 &&
                          tf_hist_above(js, "\"hFrameHeap\":[", 1) > 0;
        const char *unarmed = "NOT ARMED: the act sold nothing, or no sold member held a heap frame (`hFrameHeap`), so "
                              "none was sold in the trap";

        fold_row(&pw, &pwwhy, armed, unarmed);
        fold_row(&pw, &pwwhy, gk_end && !tf_span_has(gk, gk_end, "CopyDataProperties, the object spread\"")
                                  && !tf_span_has(gk, gk_end, "\"stepField props\"")
                                  && !tf_span_has(gk, gk_end, "\"stepField array\"")
                                  && !tf_span_has(gk, gk_end, "\"stepField views\""),
                 "a sale waited on the spread's machine, a `props` or `array` field or an unaudited state (`views`), "
                 "or the result carries no `waitsGapKinds`: the machine the trap's frame waits on was not written");
        fold_row(&pq, &pqwhy, armed, unarmed);
        fold_row(&pq, &pqwhy, wrote > 0 && restored > 0,
                 "NOT REACHED: no sold member was restored from its written bytes (`soldRestores`, `restored`)");
        fold_row(&pq, &pqwhy, param_value_is(js, "/api/sl-spread-busy", "n", "100000")
                                  && param_value_is(js, "/api/sl-spread-busy", "a", "5"),
                 "NOT REACHED: no /api/sl-spread-busy?n=100000&a=5 record, so the member sold in the trap did not "
                 "return within the session with its count and the copied property");
    }
    {
        const int armed = g_tf_sale.listed && g_tf_sale.gave > 0 && sold > 0 &&
                          tf_hist_above(js, "\"hFrameHeap\":[", 1) > 0;
        const char *unarmed = "NOT ARMED: the act sold nothing, or no sold member held a heap frame (`hFrameHeap`), so "
                              "none was sold resting in the spread's machine";

        fold_row(&cdw, &cdwwhy, armed, unarmed);
        fold_row(&cdw, &cdwwhy, gk_end && !tf_span_has(gk, gk_end, "CopyDataProperties, the object spread\"")
                                    && !tf_span_has(gk, gk_end, "\"frame anchor\"")
                                    && !tf_span_has(gk, gk_end, "\"stepField subSequence\""),
                 "a sale waited on the spread's machine, on an anchor or on a sub-sequence of its header in flight "
                 "(`subSequence`), or the result carries no `waitsGapKinds`: the machine waiting on its keyed read "
                 "was not written");
        fold_row(&cdr, &cdrwhy, armed, unarmed);
        fold_row(&cdr, &cdrwhy, wrote > 0 && restored > 0,
                 "NOT REACHED: no sold member was restored from its written bytes (`soldRestores`, `restored`)");
        fold_row(&cdr, &cdrwhy, param_value_is(js, "/api/sl-cdp-busy", "a", "1")
                                    && param_value_is(js, "/api/sl-cdp-busy", "b", "0"),
                 "NOT REACHED: no /api/sl-cdp-busy?a=1&b=0 record, so the member sold in the spread's machine did "
                 "not return within the session with the copied properties");
    }
    {
        const int armed = g_tf_sale.listed && g_tf_sale.gave > 0 && sold > 0 &&
                          tf_hist_above(js, "\"hFrameHeap\":[", 1) > 0;
        const char *unarmed = "NOT ARMED: the act sold nothing, or no sold member held a heap frame (`hFrameHeap`), so "
                              "none was sold resting in a resolving function's machine";

        fold_row(&rfw, &rfwwhy, armed, unarmed);
        fold_row(&rfw, &rfwwhy, gk_end && !tf_span_has(gk, gk_end, "27.5.1.3 CreateResolvingFunctions")
                                    && !tf_span_has(gk, gk_end, "\"frame anchor\"")
                                    && !tf_span_has(gk, gk_end, "\"stepField views\""),
                 "a sale waited on a resolving function's machine, on an anchor or on an unaudited state (`views`), "
                 "or the result carries no `waitsGapKinds`: the machine resting at its `then` read was not written");
        fold_row(&rfr, &rfrwhy, armed, unarmed);
        fold_row(&rfr, &rfrwhy, wrote > 0 && restored > 0,
                 "NOT REACHED: no sold member was restored from its written bytes (`soldRestores`, `restored`)");
        fold_row(&rfr, &rfrwhy, param_value_is(js, "/api/sl-rf-busy", "v", "true")
                                    && param_value_is(js, "/api/sl-rf-busy", "n", "100000"),
                 "NOT REACHED: no /api/sl-rf-busy?v=true&n=100000 record, so the member sold in the resolving "
                 "function's `then` read did not return within the session and fulfil the promise with its object");
    }
    {
        const int armed = g_tf_sale.listed && g_tf_sale.gave > 0 && sold > 0;
        const char *unarmed = "NOT ARMED: the act sold nothing";

        fold_row(&stw, &stwwhy, armed, unarmed);
        fold_row(&stw, &stwwhy, gk_end && !tf_span_has(gk, gk_end, "\"class Storage #"),
                 "a sale waited on a Storage object (`class Storage`), or the result carries no `waitsGapKinds`: the "
                 "member's own Storage was not written");
        fold_row(&str, &strwhy, armed, unarmed);
        fold_row(&str, &strwhy, wrote > 0 && restored > 0,
                 "NOT REACHED: no sold member was restored from its written bytes (`soldRestores`, `restored`)");
        fold_row(&str, &strwhy, param_value_is(js, "/api/sl-store-busy", "n", "100000")
                                    && param_value_is(js, "/api/sl-store-busy", "v", "slv")
                                    && param_value_is(js, "/api/sl-store-busy", "c", "1"),
                 "NOT REACHED: no /api/sl-store-busy?n=100000&v=slv&c=1 record, so the member holding its own Storage "
                 "did not return within the session reading the item it stored");
    }
    fold_row(&wf, &wfwhy, g_tf_sale.wide && g_tf_sale.floor == 1,
             "NOT ARMED: no bill listed /api/sl-wide-owed, or an allocation still succeeded with the floor placed");
    fold_row(&wf, &wfwhy, tf_census_row(js, "_cold", "saleRefused") > 0,
             "no sale at the floor was refused (`saleRefused`): the wide member's storage fit the block it gave back, "
             "so the row did not ask a sale for more than it was funded");
    fold_row(&wf, &wfwhy, tf_census_row(js, "_cold", "pagedWithdrawn") > 0,
             "no refused sale was withdrawn before its hand-backs (`pagedWithdrawn`), so the member did not stay "
             "resident through the refusal");
    ws = wf;
    wswhy = wfwhy;
    fold_row(&ws, &wswhy, tf_census_row(js, "_cold", "saleNeedMaxKiB") > 4096,
             "the refused sale's need did not size the block above the first one (`saleNeedMaxKiB` at most 4096)");
    /* In saleunfunded a sale ran without its block over a member holding created elements and attributes; the dev
       build's watch in engine_sale_release asserts its release asked the allocator for nothing. */
    const char *unwhy = NULL, *urnwhy = NULL;
    int un = 1, urn = 1;

    fold_row(&un, &unwhy, g_tf_sale.unfunded && g_tf_sale.floor == 1,
             "NOT ARMED: no bill listed /api/sl-unfunded-owed, or an allocation still succeeded with the floor placed");
    fold_row(&un, &unwhy, tf_census_row(js, "_cold", "saleUnfunded") > 0,
             "no sale ran unfunded (`saleUnfunded`): the block was held again after the freed memory was taken");
    urn = un;
    urnwhy = unwhy;
    fold_row(&urn, &urnwhy, param_value_is(js, "/api/sl-unfunded-built", "n", "3000"),
             "NOT REACHED: no /api/sl-unfunded-built?n=3000 record, so no member holding the created elements "
             "reported them within the session after the unfunded sales");
    const char *ucwhy = unwhy, *ucrwhy;
    int uc = un, ucr;

    fold_row(&uc, &ucwhy, g_tf_sale.unfunded_vars > 0,
             "NOT ARMED: no release at the floor dropped a compile with pass 2 parked part-way, so the module arm's "
             "compile was in another pass (or done) when the act released it");
    ucr = uc;
    ucrwhy = ucwhy;
    fold_row(&ucr, &ucrwhy, param_value_is(js, "/api/sl-unfunded-mod", "q", SALE_UNF_STMTS),
             "NOT REACHED: no /api/sl-unfunded-mod?q=" SALE_UNF_STMTS " record, so the member whose compile the "
             "act dropped did not run its module to the report afterwards");
    const char *sstwhy = NULL, *sshwhy, *ssrwhy;
    int sst = 1, ssh, ssr;

    fold_row(&sst, &sstwhy, g_tf_step.calls > 0 && g_tf_step.sold > 0,
             "NOT ARMED: sellInStep was not called, or the refusal edge it asked sold no member");
    ssh = sst;
    sshwhy = sstwhy;
    fold_row(&ssh, &sshwhy, g_tf_step.head1 == g_tf_step.head0 && g_tf_step.dom1 == g_tf_step.dom0,
             "the in-step sales changed the selling arm's own heap or DOM head, so another member's sale was "
             "recorded as that arm's write");
    fold_row(&ssh, &sshwhy, g_tf_step.gen0 != 0 && g_tf_step.gen1 == g_tf_step.gen0,
             "the selling arm's generation stamp was not its own after the sales");
    ssr = sst;
    ssrwhy = sstwhy;
    fold_row(&ssr, &ssrwhy, param_value_is(js, "/api/sl-step-sold", "s", "1") &&
                                param_value_is(js, "/api/sl-step-other", "n", "100000"),
             "NOT REACHED: no /api/sl-step-sold?s=1 or /api/sl-step-other?n=100000 record, so an arm did not report "
             "after the in-step sales");
    fold_row(&bf, &bfwhy, g_tf_body.floor == 1,
             "NOT ARMED: an allocation still succeeded with the floor placed, or no bill listed /api/sl-body-owed, so "
             "the reply's record was not built at the floor");
    fold_row(&bf, &bfwhy, g_tf_body.sold > 0,
             "no member was sold while the reply's record was built at the floor: its allocations were refused "
             "without the pager being asked, or nothing beside the running member was resident");
    fold_row(&bf, &bfwhy, g_tf_body.bytes == TF_BODY_FLOOR_BYTES,
             "the record built at the floor does not hold the whole body the zone delivered");
    {
        char want[32];

        snprintf(want, sizeof want, "%d", TF_BODY_FLOOR_BYTES);
        fold_row(&br, &brwhy, param_value_is(js, "/api/sl-body-done", "b", want),
                 "NOT REACHED: no /api/sl-body-done?b=65536 record, so the member owing the reply built at the "
                 "floor did not report its length within the session");
    }
    {
        const int armed = g_tf_sale.listed && g_tf_sale.gave > 0 && sold > 0;
        const char *unarmed = "NOT ARMED: the act sold nothing";

        fold_row(&ixw, &ixwwhy, armed, unarmed);
        fold_row(&ixw, &ixwwhy, gk_end && !tf_span_has(gk, gk_end, "23.1.3.17 Array.prototype.indexOf")
                                    && !tf_span_has(gk, gk_end, "\"stepField views\""),
                 "a sale waited on Array.prototype.indexOf's machine or an unaudited state (`views`), or the result "
                 "carries no `waitsGapKinds`: the search waiting on its element's getter was not written");
        fold_row(&ixr, &ixrwhy, armed, unarmed);
        fold_row(&ixr, &ixrwhy, wrote > 0 && restored > 0,
                 "NOT REACHED: no sold member was restored from its written bytes (`soldRestores`, `restored`)");
        fold_row(&ixr, &ixrwhy, param_value_is(js, "/api/sl-indexof-busy", "r", "1")
                                    && param_value_is(js, "/api/sl-indexof-busy", "n", "100000"),
                 "NOT REACHED: no /api/sl-indexof-busy?r=1&n=100000 record, so the member sold in the getter did not "
                 "return within the session and finish the search");
        fold_row(&prw, &prwwhy, armed, unarmed);
        fold_row(&prw, &prwwhy, gk_end && !tf_span_has(gk, gk_end, "Iterator prototype object nextSteps")
                                    && !tf_span_has(gk, gk_end, "\"stepField views\""),
                 "a sale waited on the pair iterator's nextSteps or an unaudited state (`views`), or the result "
                 "carries no `waitsGapKinds`: the IDL member's machine resting at its ask was not written");
        fold_row(&prr, &prrwhy, armed, unarmed);
        fold_row(&prr, &prrwhy, wrote > 0 && restored > 0,
                 "NOT REACHED: no sold member was restored from its written bytes (`soldRestores`, `restored`)");
        fold_row(&prr, &prrwhy, param_value_is(js, "/api/sl-pairs-busy", "n", "100000")
                                    && param_value_is(js, "/api/sl-pairs-busy", "g", "1"),
                 "NOT REACHED: no /api/sl-pairs-busy record with n=100000 and g=1, so the member sold at the ask did "
                 "not return within the session on the arm whose query holds a pair");
        fold_row(&pfw, &pfwwhy, armed, unarmed);
        fold_row(&pfw, &pfwwhy, gk_end && !tf_span_has(gk, gk_end, "Iterator prototype object nextSteps")
                                    && !tf_span_has(gk, gk_end, "\"stepField views\""),
                 "a sale waited on the pair iterator's nextSteps or an unaudited state (`views`), or the result "
                 "carries no `waitsGapKinds`: the IDL member's machine resting at its ask was not written");
        fold_row(&pfr, &pfrwhy, armed, unarmed);
        fold_row(&pfr, &pfrwhy, wrote > 0 && restored > 0,
                 "NOT REACHED: no sold member was restored from its written bytes (`soldRestores`, `restored`)");
        fold_row(&pfr, &pfrwhy, param_value_is(js, "/api/sl-pairsof-busy", "n", "100000")
                                    && param_value_is(js, "/api/sl-pairsof-busy", "g", "1"),
                 "NOT REACHED: no /api/sl-pairsof-busy record with n=100000 and g=1, so the member sold at the ask "
                 "did not return within the session through the loop's [value, done] delivery");
        fold_row(&aww, &awwwhy, armed, unarmed);
        fold_row(&aww, &awwwhy, gk_end && !tf_span_has(gk, gk_end, "\"class AsyncFunctionRe"),
                 "a sale waited on an await continuation's closure (`class AsyncFunctionResolve` or `Reject`), or "
                 "the result carries no `waitsGapKinds`: the activation suspended at its await was not written");
        fold_row(&awr, &awrwhy, armed, unarmed);
        fold_row(&awr, &awrwhy, wrote > 0 && restored > 0,
                 "NOT REACHED: no sold member was restored from its written bytes (`soldRestores`, `restored`)");
        fold_row(&awr, &awrwhy, param_value_is(js, "/api/sl-await-busy", "v", "7")
                                    && param_value_is(js, "/api/sl-await-busy", "n", "100000"),
                 "NOT REACHED: no /api/sl-await-busy?v=7&n=100000 record, so the member holding the suspended "
                 "activation did not return within the session and resume it with the promise's value");
    }
    {
        const int armed = g_tf_sale.listed && g_tf_sale.gave > 0 && sold > 0;
        const char *unarmed = "NOT ARMED: the act sold nothing";

        fold_row(&dmw, &dmwwhy, armed, unarmed);
        fold_row(&dmw, &dmwwhy, gk_end && !tf_span_has(gk, gk_end, "\"dom head\""),
                 "a sale waited on a DOM head (`dom head`), or the result carries no `waitsGapKinds`: the member's "
                 "document writes were not kept for its restore");
        fold_row(&dmr, &dmrwhy, armed, unarmed);
        fold_row(&dmr, &dmrwhy, wrote > 0 && restored > 0,
                 "NOT REACHED: no sold member was restored from its written bytes (`soldRestores`, `restored`)");
        fold_row(&dmr, &dmrwhy, param_value_is(js, "/api/sl-dom-busy", "n", "100000")
                                    && param_value_is(js, "/api/sl-dom-busy", "a", "dv")
                                    && param_value_is(js, "/api/sl-dom-busy", "c", "1"),
                 "NOT REACHED: no /api/sl-dom-busy?n=100000&a=dv&c=1 record, so the member sold holding document "
                 "writes did not return within the session reading its attribute and its appended element");
        fold_row(&tlw, &tlwwhy, armed, unarmed);
        fold_row(&tlw, &tlwwhy, gk_end && !tf_span_has(gk, gk_end, "\"class IndexedProperties #")
                                    && !tf_span_has(gk, gk_end, "\"dom head\""),
                 "a sale waited on an indexed-property object (`class IndexedProperties`) or a DOM head, or the "
                 "result carries no `waitsGapKinds`: the member's own DOMTokenList was not written");
        fold_row(&tlr, &tlrwhy, armed, unarmed);
        fold_row(&tlr, &tlrwhy, wrote > 0 && restored > 0,
                 "NOT REACHED: no sold member was restored from its written bytes (`soldRestores`, `restored`)");
        fold_row(&tlr, &tlrwhy, param_value_is(js, "/api/sl-tokens-busy", "n", "100000")
                                    && param_value_is(js, "/api/sl-tokens-busy", "l", "1")
                                    && param_value_is(js, "/api/sl-tokens-busy", "v", "slt")
                                    && param_value_is(js, "/api/sl-tokens-busy", "s", "1"),
                 "NOT REACHED: no /api/sl-tokens-busy?n=100000&l=1&v=slt&s=1 record, so the member holding its "
                 "own DOMTokenList did not return within the session reading the token it added");
        fold_row(&pmw, &pmwwhy, armed, unarmed);
        fold_row(&pmw, &pmwwhy, gk_end && !tf_span_has(gk, gk_end, "\"class PerformanceEntry #"),
                 "a sale waited on a performance entry (`class PerformanceEntry`), or the result carries no "
                 "`waitsGapKinds`: the member's own PerformanceMark was not written");
        fold_row(&pmr, &pmrwhy, armed, unarmed);
        fold_row(&pmr, &pmrwhy, wrote > 0 && restored > 0,
                 "NOT REACHED: no sold member was restored from its written bytes (`soldRestores`, `restored`)");
        fold_row(&pmr, &pmrwhy, param_value_is(js, "/api/sl-mark-busy", "n", "100000")
                                    && param_value_is(js, "/api/sl-mark-busy", "m", "slpm")
                                    && param_value_is(js, "/api/sl-mark-busy", "d", "3")
                                    && param_value_is(js, "/api/sl-mark-busy", "k", "1")
                                    && param_value_is(js, "/api/sl-mark-busy", "i", "1")
                                    && param_value_is(js, "/api/sl-mark-busy", "j",
                                                      "name.entryType.startTime.duration.navigationId")
                                    && param_value_is(js, "/api/sl-mark-busy", "q", "1"),
                 "NOT REACHED: no /api/sl-mark-busy?n=100000&m=slpm&d=3&k=1&i=1"
                 "&j=name.entryType.startTime.duration.navigationId&q=1 record, so the member holding its own "
                 "PerformanceMark did not return within the session reading its name, detail, brand, navigation "
                 "id, toJSON keys and the mark on its restored performance entry buffer");
        fold_row(&pmr, &pmrwhy, param_value_is(js, "/api/sl-mark-done", "h", "SyntaxError"),
                 "NOT REACHED: no /api/sl-mark-done?h=SyntaxError record, so the owing world, forked before the "
                 "mark, either never answered or found `slpm` in a performance entry buffer that is the other "
                 "world's");
        fold_row(&wpw, &wpwwhy, armed, unarmed);
        fold_row(&wpw, &wpwwhy, gk_end && !tf_span_has(gk, gk_end, "\"class WindowProxy #"),
                 "a sale waited on a navigable's proxy (`class WindowProxy`), or the result carries no "
                 "`waitsGapKinds`: the member's own popup was not written");
        fold_row(&wpr, &wprwhy, armed, unarmed);
        fold_row(&wpr, &wprwhy, wrote > 0 && restored > 0,
                 "NOT REACHED: no sold member was restored from its written bytes (`soldRestores`, `restored`)");
        fold_row(&wpr, &wprwhy, param_value_is(js, "/api/sl-wproxy-busy", "n", "100000")
                                    && param_value_is(js, "/api/sl-wproxy-busy", "c", "0")
                                    && param_value_is(js, "/api/sl-wproxy-busy", "m", "slwp")
                                    && param_value_is(js, "/api/sl-wproxy-busy", "o", "1")
                                    && param_value_is(js, "/api/sl-wproxy-busy", "s", "1"),
                 "NOT REACHED: no /api/sl-wproxy-busy?n=100000&c=0&m=slwp&o=1&s=1 record, so the member holding its "
                 "own popup did not return within the session reading the popup's state and choosing it by name");
        fold_row(&ajw, &ajwwhy, armed, unarmed);
        fold_row(&ajw, &ajwwhy, gk_end && !tf_span_has(gk, gk_end, "\"class AsyncFunctionRe"),
                 "a sale waited on an await continuation's closure (`class AsyncFunctionReject`), or the result "
                 "carries no `waitsGapKinds`: the rejection's queued job over the suspended activation was not "
                 "written");
        fold_row(&ajr, &ajrwhy, armed, unarmed);
        fold_row(&ajr, &ajrwhy, wrote > 0 && restored > 0,
                 "NOT REACHED: no sold member was restored from its written bytes (`soldRestores`, `restored`)");
        fold_row(&ajr, &ajrwhy, param_value_is(js, "/api/sl-awaitrej-busy", "v", "7")
                                    && param_value_is(js, "/api/sl-awaitrej-busy", "n", "100000"),
                 "NOT REACHED: no /api/sl-awaitrej-busy?v=7&n=100000 record, so the member holding the rejection's "
                 "job did not return within the session and resume the activation with the reason");
    }
    {
        const int armed = g_tf_sale.listed && g_tf_sale.gave > 0 && sold > 0 &&
                          param_value_is(js, "/api/sl-take-done", "b", "22");
        const char *unarmed = "NOT ARMED: the act sold nothing, or the member owing /api/sl-take-owed did not report "
                              "with its reply (/api/sl-take-done?b=22)";

        fold_row(&tkw, &tkwwhy, armed, unarmed);
        fold_value_only(&tkw, &tkwwhy, js, "/api/sl-take-done", "c", "0",
                        "a world of the member owing the reply counted a close of the iterator made before the fork: a "
                 "member sold inside take's limit coercion ran the IteratorClose its abrupt completion owes, and "
                        "the close ran in another member's world");
    }
    {
        const char *scc = cat ? strstr(cat, "\"cells\":") : NULL;

        fold_row(&cw, &cwwhy, g_tf_sale.listed && g_tf_sale.gave > 0 && sold > 0 && scc &&
                                  strtol(scc + strlen("\"cells\":"), NULL, 10) > 0,
                 "NOT ARMED: the act sold nothing, or no sold member's delta held a closure cell's entry "
                 "(`saleCensus.cells`)");
    }
    fold_row(&cw, &cwwhy, gk_end && !tf_span_has(gk, gk_end, "\"delta cell\""),
             "a sale waited on `delta cell`, or the result carries no `waitsGapKinds`: a closure cell's entry in "
             "a sold member's head was not written");
    fold_row(&cr, &crwhy, g_tf_sale.listed && g_tf_sale.gave > 0 && sold > 0, "NOT ARMED: the act sold nothing");
    fold_row(&cr, &crwhy, wrote > 0 && restored > 0,
             "NOT REACHED: no sold member was restored from its written bytes (`soldRestores`, `restored`)");
    fold_row(&cr, &crwhy, param_value_is(js, "/api/sl-cell-busy", "n", "100000") &&
                              param_value_is(js, "/api/sl-cell-busy", "c", "2"),
             "NOT REACHED: no /api/sl-cell-busy?n=100000&c=2 record, so the member sold holding the cell did not "
             "return within the session, or read the cell back as other than its own second write");
    {
        const char *scs = cat ? strstr(cat, "\"coro\":") : NULL;

        fold_row(&sw, &swwhy, g_tf_sale.listed && g_tf_sale.gave > 0 && sold > 0 && scs &&
                                  strtol(scs + strlen("\"coro\":"), NULL, 10) > 0,
                 "NOT ARMED: the act sold nothing, or no sold member's delta held a coroutine swap "
                 "(`saleCensus.coro`)");
    }
    fold_row(&sw, &swwhy, gk_end && !tf_span_has(gk, gk_end, "\"delta coroutine\"")
                              && !tf_span_has(gk, gk_end, "\"activation unframed\""),
             "a sale waited on `delta coroutine` or `activation unframed`, or the result carries no `waitsGapKinds`: "
             "an await continuation's activation swap in a sold member's head was not written");
    fold_row(&sr, &srwhy, g_tf_sale.listed && g_tf_sale.gave > 0 && sold > 0, "NOT ARMED: the act sold nothing");
    fold_row(&sr, &srwhy, wrote > 0 && restored > 0,
             "NOT REACHED: no sold member was restored from its written bytes (`soldRestores`, `restored`)");
    fold_row(&sr, &srwhy, param_value_is(js, "/api/sl-swap-busy", "n", "100000") &&
                              param_value_is(js, "/api/sl-swap-busy", "s", "1"),
             "NOT REACHED: no /api/sl-swap-busy?n=100000&s=1 record, so the member sold holding the swap did not "
             "return within the session, or read the resumed body's write as other than its own");
    {
        const long asks = tf_census_row(js, "_wfq", "pickOracleAsks");
        const long stubs = tf_census_row(js, "_wfq", "pickOracleStubsMax");

        fold_row(&mi, &miwhy, g_tf_many.gave > 0 && stubs >= 1000 && asks > 0,
                 "NOT ARMED: the act sold nothing, or no pick the dev oracle compared stood over a thousand written "
                 "stubs (`pickOracleStubsMax`, `pickOracleAsks`)");
        fold_row(&mi, &miwhy, tf_census_row(js, "_wfq", "pickOracleIndexDigest") ==
                                  tf_census_row(js, "_wfq", "pickOracleWalkDigest"),
                 "the index's answers to the compared asks digest differently from a walk of the order's members, "
                 "written stubs included: the index and the linear pick disagree on some ask");
    }
    {
        const long asks = tf_census_row(js, "_cold", "soldPickAsks");
        const long reads = tf_census_row(js, "_cold", "soldPickReads");
        const long fams = tf_census_row(js, "_cold", "soldPickFamilies");

        fold_row(&ms, &mswhy, g_tf_many.moved > 0 && asks > 0 &&
                                  tf_census_row(js, "_cold", "soldPickStandingMax") >= 1000,
                 "NOT ARMED: the act moved no written stub's bytes, or no pick of one stood over a thousand written "
                 "stubs (`soldPickAsks`, `soldPickStandingMax`)");
        fold_row(&ms, &mswhy, reads <= 4 * fams,
                 "the pager's pick of the stub whose bytes go to the disk tier read more than four written stubs "
                 "per family it read off an index (`soldPickReads`, `soldPickFamilies`): it walks the written list");
    }
    fold_row(&mc, &mcwhy, g_tf_many.chained > 0 && tf_census_row(js, "_cold", "chainPickReads") > 0 &&
                              tf_census_row(js, "_cold", "soldPickStandingMax") >= 1000 &&
                              tf_census_row(js, "_cold", "chainPickSlept") > 0 &&
                              tf_census_row(js, "_cold", "chainPickWoken") > 0,
             "NOT ARMED: the act moved no frozen segment, or the chain spill's pick set no stub aside or cow.c woke "
             "none, over a thousand written stubs (`chainPickReads`, `soldPickStandingMax`, `chainPickSlept`, "
             "`chainPickWoken`)");
    fold_row(&mo, &mowhy, mc && tf_census_row(js, "_cold", "chainPickOracleAsks") > 0,
             "NOT ARMED: sale-many-chain-index did not arm, or no chain spill pick the dev oracle compared "
             "(`chainPickOracleAsks`)");
    fold_row(&mp, &mpwhy, g_tf_many.moved > 0 && tf_census_row(js, "_cold", "pinSegSpilled") > 0,
             "the act moved written stubs' bytes to the disk tier and no frozen path-constraint segment went with "
             "them (`pinSegSpilled`): the constraint chain only stubs stand on stays resident at the floor");
    fold_row(&mp, &mpwhy, tf_census_row(js, "_cold", "pinSegFilled") > 0,
             "no restore read a moved path-constraint segment back (`pinSegFilled`)");
    fold_row(&msh, &mshwhy, g_tf_many.chained > 0 && g_tf_many.shed > 0,
             "NOT ARMED: the act moved no frozen segment, or its ask past the moves sold or moved nothing");
    fold_row(&msh, &mshwhy, tf_census_row(js, "_cold", "snapsShed") > 0,
             "the floor's ask past the moves shed no written stub's snapshot (`snapsShed`)");

    /* salebig: a string every member shares is no member's to give back, so a sale neither copies it into the
       stub it writes nor grows the heap by it, and the members still read it back whole. */
    const char *bgwwhy = NULL, *bgrwhy = NULL;
    int bgw = 1, bgr = 1;
    const size_t big_bytes = (size_t)TF_SALE_BIG_UNITS * 2;

    fold_row(&bgw, &bgwwhy, g_tf_big.gave > 0 && wrote > 0,
             "NOT ARMED: the act sold nothing, or no member it sold was written (`soldRestores`)");
    fold_row(&bgw, &bgwwhy, g_tf_big.stub_max < big_bytes,
             "a written stub's graph holds a copy of the string every member shares: the write took a shared "
             "string's units rather than naming the string");
    fold_row(&bgw, &bgwwhy, g_tf_big.grew < (long long)big_bytes,
             "one payment's sales grew the C heap's live bytes by a copy of the shared string or more: a sale "
             "gave back less than it took");
    fold_row(&bgw, &bgwwhy, tf_census_row(js, "saleCensus", "graphSales") > 0 &&
                                tf_census_row(js, "saleCensus", "graphBytes") < (long)big_bytes,
             "the sale census's surveys together measured a copy of the shared string or more (`graphBytes`): a "
             "survey of a member read the units of a string every other member holds");
    fold_row(&bgr, &bgrwhy, g_tf_big.gave > 0 && restored > 0,
             "NOT ARMED: the act sold nothing, or no sold member was restored from its written bytes (`restored`)");
    fold_row(&bgr, &bgrwhy, param_value_is(js, "/api/sl-big-done", "n", TF_SALE_BIG_DIGITS(TF_SALE_BIG_UNITS)),
             "NOT REACHED: no /api/sl-big-done?n=" TF_SALE_BIG_DIGITS(TF_SALE_BIG_UNITS) " record, so no member "
             "sold holding the shared string returned within the session reading it back whole");
    /* salerest: a composition between steps at the allocator's floor is refused, read against the sizes the
       platform states, and funded at rest by the members the act wrote; with the floor lifted none is refused. */
    const char *rrwhy2 = NULL, *rcwhy = NULL;
    int rrd = 1, rcm = 1;
    const EngineFrontierCensus *rb = &g_tf_rest.before, *ra = &g_tf_rest.at_floor, *rl = &g_tf_rest.lifted;

    fold_row(&rrd, &rrwhy2, g_tf_rest.done && g_tf_rest.gave > 0 && g_tf_rest.floor == 1,
             "NOT ARMED: the act sold nothing, or the floor was not placed (tf_floor_place)");
    fold_row(&rrd, &rrwhy2, ra->rest_refusals > rb->rest_refusals,
             "the composition at the floor met no refused attempt (`restRefusals`): the floor refused nothing it "
             "asked, or the refusal was not counted");
    fold_row(&rrd, &rrwhy2, ra->rest_refused_mapped_kib > 0 && ra->rest_refused_ceiling_kib > 0,
             "a refused attempt was counted without the address space mapped and the ceiling it was refused at");
    fold_row(&rrd, &rrwhy2, rl->rest_refusals == ra->rest_refusals,
             "the composition with the floor lifted counted a refused attempt: the count is not of refusals");
    fold_row(&rcm, &rcwhy, g_tf_rest.done && g_tf_rest.floor == 1, "NOT ARMED: the floor was not placed");
    fold_row(&rcm, &rcwhy, g_tf_rest.composed ||
                               (ra->paged_floor > rb->paged_floor && ra->sold_spilled == ra->sold_restores),
             "the composition at the floor answered no document while written members' bytes were still here for "
             "the refusal edge to move, or before the edge met its floor (`pagedFloor`)");
    /* A funding round per refused attempt, its target doubling, so the refused attempts are bounded by the bit
       length of the last refused ask whatever the number of units the rounds moved. */
    const char *rowhy = NULL;
    int row1 = 1, ask_bits = 0;
    const long refused_at_floor = ra->rest_refusals - rb->rest_refusals;

    while (ask_bits < 63 && ((unsigned long long)ra->rest_refused_ask_kib * 1024ull >> ask_bits) != 0) ask_bits++;
    fold_row(&row1, &rowhy, g_tf_rest.done && g_tf_rest.floor == 1 && refused_at_floor > 0,
             "NOT ARMED: the floor was not placed, or the composition at it met no refused attempt");
    fold_row(&row1, &rowhy, refused_at_floor <= 2 + ask_bits,
             "the composition at the floor was refused more times than the bit length of its ask allows: a refused "
             "attempt was retried after moving one unit rather than after funding a doubled target");
    /* salehead: a delta whose head and segment hold more entries than a page holds keeps them in pages, and a
       member sold standing on that segment, with the segment moved to the disk tier, reads every entry back. */
    const char *hpwhy = NULL, *hrwhy = NULL;
    int hpg = 1, hrt = 1;

    fold_row(&hpg, &hpwhy, g_tf_head.done && g_tf_head.entries >= TF_SALE_HEAD_SLOTS / 2,
             "NOT ARMED: no act read a member's delta holding half the entries the arm writes in its head or in one "
             "segment of its chain");
    fold_row(&hpg, &hpwhy, g_tf_head.block <= BUCKET_PAGE_BYTES,
             "a member's delta held one block over a page: its entries or their index are one array sized by what "
             "the flow wrote, which at the RAM floor only new address space can answer");
    fold_row(&hrt, &hrwhy, g_tf_head.done && g_tf_head.gave > 0 && g_tf_head.chained > 0 &&
                               tf_census_row(js, "_cold", "chainFilled") > 0,
             "NOT ARMED: the act sold nothing, moved no segment to the disk tier, or no restore read one back "
             "(`chainFilled`)");
    fold_row(&hrt, &hrwhy, param_value_is(js, "/api/sl-head-done", "n", TF_SALE_BIG_DIGITS(TF_SALE_HEAD_SLOTS)),
             "NOT REACHED: no /api/sl-head-done?n=" TF_SALE_BIG_DIGITS(TF_SALE_HEAD_SLOTS) " record, so no member "
             "standing on the moved segment read back every property its arm wrote");
    /* censusblock: the order's census over a frontier past a page of member pointers asks no block over a page,
       so the free chunks a sale gives back can answer everything it asks. */
    const char *cbwhy = NULL;
    int cbk = 1;

    fold_row(&cbk, &cbwhy, c_alloc_span_measured() && g_tf_cblock.members * (long)sizeof(void *) > 4096,
             "NOT ARMED: no census was taken over a frontier holding more member pointers than fit a page, or this "
             "build does not watch the allocator");
    fold_row(&cbk, &cbwhy, g_tf_cblock.block <= 4096,
             "the census asked the allocator for one block over a page: an array, table or buffer sized by the "
             "frontier, which at the RAM floor only new address space can answer");
    /* And the heap census's realm-holder walk over a live child realm and more frozen segments than fit a page of
       segment pointers. */
    const char *cbrwhy = NULL;
    int cbr = 1;

    fold_row(&cbr, &cbrwhy, c_alloc_span_measured() && g_tf_cblock.segs > 4096 / 32 && g_tf_cblock.realm_taken,
             "NOT ARMED: the realm-holder census never answered over a live child realm and more than 128 frozen "
             "segments, or this build does not watch the allocator");
    fold_row(&cbr, &cbrwhy, g_tf_cblock.realm_block <= 4096,
             "the realm-holder census asked the allocator for one block over a page: a per-realm array or its "
             "per-segment memo is sized by the frontier, which at the RAM floor only new address space can answer");
    /* And the result document over the same frontier, longer than a page: composed in pages, it asks no block
       over one. */
    const char *cbdwhy = NULL;
    int cbd = 1;

    fold_row(&cbd, &cbdwhy, c_alloc_span_measured() && g_tf_cblock.doc_bytes > 4096,
             "NOT ARMED: no result document longer than a page was composed at rest, or this build does not watch "
             "the allocator");
    fold_row(&cbd, &cbdwhy, g_tf_cblock.doc_block <= 4096,
             "composing the result document at rest asked the allocator for one block over a page: a member or the "
             "document itself was flattened, which at the RAM floor only new address space can answer");
    fold_row(&an, &anwhy, g_tf_sale.listed && g_tf_sale.gave > 0 && sold > 0, "NOT ARMED: the act sold nothing");
    fold_row(&an, &anwhy, gk_end && !tf_span_has(gk, gk_end, "\"frame anchor\"")
                              && !tf_span_has(gk, gk_end, "\"cont GETPROP_YIELD\""),
             "a sale waited on `frame anchor` or `cont GETPROP_YIELD`, or the result carries no `waitsGapKinds`: "
             "the keyed read's anchor at the top of the sold member's chain was not written");
    const char *dvwhy = NULL, *drwhy2 = NULL, *wor = strstr(js, "\"waitsOtherReasons\":{");
    int dv = 1, dr2 = 1;
    fold_row(&dv, &dvwhy, g_tf_sale.listed && g_tf_sale.gave > 0 && sold > 0,
             "NOT ARMED: the act sold nothing: no bill listed /api/sl-drive-owed with a member to sell beside the "
             "one switched in");
    fold_row(&dv, &dvwhy, wor && strchr(wor, '}') && !tf_span_has(wor, strchr(wor, '}'), "\"drive\""),
             "a sale waited for the reason \"drive\" (`waitsOtherReasons`), or the result carries none: a drive "
             "was sold unwritten");
    fold_row(&dv, &dvwhy, tf_census_row(js, "_cold", "restored") > 0,
             "no pick restored a written stub (`restored`): the sold drive did not return within the session");
    fold_row(&dr2, &drwhy2, dv, "NOT ARMED: sale-drive-restored did not hold");
    fold_row(&dr2, &drwhy2, param_value_is(js, "/api/sl-drive-done", "b", "22"),
             "NOT REACHED: no /api/sl-drive-done?b=22 record, so the drive sold unwritten while it owed "
             "/api/sl-drive-owed did not report after its rebuild");
    fold_row(&ot, &owhy, param_value_is(js, "/api/sl-own-done", "b", "22"),
             "NOT REACHED: no /api/sl-own-done?b=22 record, so the page's own run, sold while it owed "
             "/api/sl-own-owed, did not return within the session");
    fold_row(&ct, &cwhy, !g_tf_sale.listed && sold == 0,
             "the control document sold a member: it has no act, so a sale here is pressure from outside the row");
    fold_row(&ct, &cwhy, param_value_is(js, "/api/sl-ctl-done", "b", "22"),
             "NOT REACHED: no /api/sl-ctl-done?b=22 record with no member sold, so the shape itself does not "
             "report and the armed rows say nothing about a sale");
    fold_row(&xt, &xwhy, g_tf_sale.floor != 0,
             "NOT ARMED: an allocation still succeeded with the floor placed, or the act did not place it, so the "
             "sale was not asked to fund its own storage");
    fold_row(&xt, &xwhy, g_tf_sale.listed && g_tf_sale.gave > 0 && sold > 0,
             "the act sold nothing with the allocator at its floor");
    fold_row(&xt, &xwhy, censused > 0,
             "no sale took its census: every sale at the floor ran unfunded, so the sale's storage was not held "
             "before the pressure that refused it");
    fold_row(&xt, &xwhy, g_tf_sale.relisted,
             "the bill taken after the sale at the floor no longer lists the owed request, so the sale withdrew a "
             "request its sold member still owes");
    /* A written stub standing below the resident tail has its bytes moved to the disk tier before that member is
       sold, and they come back at its pick within the session. */
    const char *stwhy = NULL;
    int st = 1;
    fold_row(&st, &stwhy, tf_census_row(js, "_cold", "soldSpilled") >= 1,
             "NOT ARMED: no reclaim moved a written stub's bytes to the disk tier (`soldSpilled`)");
    fold_row(&st, &stwhy, tf_census_row(js, "_cold", "restoredSpilled") >= 1 || all_shed,
             "the spilled stub was not read back from the disk tier within the session (`restoredSpilled`)");
    fold_row(&st, &stwhy, param_value_is(js, "/api/sl-forced-done", "b", "22"),
             "NOT REACHED: the owing member did not report within the session after a written stub's bytes went "
             "to the disk tier");
    /* At the floor a frozen segment only written stubs stand on moves to the disk tier and comes back at the
       restore of a stub standing on it. */
    const char *cswhy = NULL;
    int cs = 1;
    fold_row(&cs, &cswhy, g_tf_sale.floor == 1 && g_tf_sale.moved > 0 && tf_census_row(js, "_cold", "chainSpilled") > 0,
             "NOT ARMED: with the floor placed, no ask after the sales moved a frozen segment to the disk tier "
             "(`chainSpilled`)");
    fold_row(&cs, &cswhy, g_tf_sale.shed > 0 && tf_census_row(js, "_cold", "snapsShed") > 0,
             "past the moves, the floor shed no written stub's snapshot (`snapsShed`) before it answered");
    fold_row(&cs, &cswhy, param_value_is(js, "/api/sl-floor-done", "b", "22"),
             "NOT REACHED: the member owing /api/sl-floor-owed did not report within the session after frozen "
             "segments of its chain went to the disk tier");
    /* At the floor two sales in sequence are both funded: the block the first gave back is taken again after it. */
    const char *fnwhy = NULL;
    int fn = 1;
    fold_row(&fn, &fnwhy, g_tf_sale.floor == 1 && g_tf_sale.gave >= 2,
             "NOT ARMED: with the floor placed, fewer than two members were sold, so no sale followed another there");
    fold_row(&fn, &fnwhy, censused >= 2,
             "fewer than two sales took their census: the block the first sale at the floor gave back was not "
             "taken again for the next (`saleUnfunded`)");
    /* At the floor's answer, and at the census itself, the census names the live bytes by owner, its rows summing
       to the live total. */
    const char *owwhy = NULL;
    int ow = 1;
    long ow_sum, ow_unnamed, ow_js, ow_flows, ow_live = tf_census_row(js, "_cold", "floorLiveKiB");
    long nw_sum, nw_unnamed, nw_js, nw_flows, nw_live = tf_census_row(js, "_cold", "liveKiB");
    int ow_rows = tf_floor_owners(js, "floorOwnersKiB", &ow_sum, &ow_unnamed, &ow_js, &ow_flows);
    int nw_rows = tf_floor_owners(js, "liveOwnersKiB", &nw_sum, &nw_unnamed, &nw_js, &nw_flows);
    fold_row(&ow, &owwhy, g_tf_sale.floor == 1 && ow_live > 0,
             "NOT ARMED: with the floor placed, the floor's census never answered (`floorLiveKiB`)");
    fold_row(&ow, &owwhy, ow_rows > 0,
             "the `_cold` census carries no `floorOwnersKiB` object: no owner partition names the floor's live bytes");
    fold_row(&ow, &owwhy, ow_rows > 0 && ow_sum == ow_live && ow_unnamed >= 0,
             "the floor's owner rows do not sum to `floorLiveKiB`, or leave a negative remainder");
    fold_row(&ow, &owwhy, ow_js > 0 && ow_flows > 0,
             "the runtime's backing or the members' own blocks were named 0 at a floor that holds both");
    fold_row(&ow, &owwhy, nw_rows > 0 && nw_live > 0 && nw_sum == nw_live && nw_unnamed >= 0 && nw_js > 0,
             "the census's own `liveOwnersKiB` is absent, does not sum to `liveKiB`, or names no runtime backing");
    /* The census buckets the members by snapshot bytes, by birth and by re-execution work, each partitioning
       `membersCounted`, at every result; where members stand, the arms the script forked were born with programs
       still to run; and the values' records, which the page's read of location.hash minted, lie within
       `jsRecords`. The final result has no member left, so it reads the partitions at zero. */
    const char *mhwhy = NULL;
    int mh = 1;
    long mh_n = tf_census_row(js, "_cold", "membersCounted"), mh_bits, mh_b0, mh_born, mh_in, mh_rw, mh_rw0;
    int mh_bits_rows = tf_member_rows(js, "memberSnapBits", "0", &mh_bits, &mh_b0);
    int mh_born_rows = tf_member_rows(js, "memberBorn", "inPrograms", &mh_born, &mh_in);
    int mh_rw_rows = tf_member_rows(js, "memberReworkBits", "0", &mh_rw, &mh_rw0);
    long cr_n = tf_census_row(js, "_cold", "concolicRecords"), cr_shape = tf_census_row(js, "concolicKiB", "shape");
    fold_row(&mh, &mhwhy, nw_rows > 0 && mh_n >= 0,
             "NOT ARMED: the census's own owner partition is absent, or it carries no `membersCounted`");
    fold_row(&mh, &mhwhy, mh_bits_rows > 0 && mh_bits == mh_n && mh_born_rows == 3 && mh_born == mh_n &&
                              mh_rw_rows > 0 && mh_rw == mh_n,
             "`memberSnapBits`, `memberBorn` or `memberReworkBits` is absent or does not partition `membersCounted`");
    /* …and the arms the script forked, which wrote no program row since, name their parent's table. */
    const char *rtwhy = NULL;
    int rt1 = 1;
    long rt_n = tf_census_row(js, "_cold", "rowTables"), rt_h = tf_census_row(js, "_cold", "rowTableHolders");
    fold_row(&rt1, &rtwhy, rt_h >= 0 && rt_n >= 0, "the census carries no `rowTables` or `rowTableHolders`");
    fold_row(&rt1, &rtwhy, rt_h < 2 || (rt_n >= 1 && rt_n < rt_h),
             "every member holding a program row holds a table of its own (`rowTables` against `rowTableHolders`): "
             "a fork copied its parent's rows though neither arm wrote one since");
    /* …and the paid parses of the script's compile, which no arm has paid for again, are one list its arms name. */
    const char *pdwhy = NULL;
    int pd = 1;
    long pd_n = tf_census_row(js, "_cold", "paidLists"), pd_h = tf_census_row(js, "_cold", "paidListHolders");
    fold_row(&pd, &pdwhy, pd_h >= 0 && pd_n >= 0, "the census carries no `paidLists` or `paidListHolders`");
    fold_row(&pd, &pdwhy, pd_h < 2 || (pd_n >= 1 && pd_n < pd_h),
             "every member holding a paid parse holds a list of its own (`paidLists` against `paidListHolders`): a "
             "fork copied its parent's paid parses though neither arm paid for one since");
    /* …and the member a sale wrote and a restore read back is credited with what it reports after its return. */
    const char *rcwhy3 = NULL;
    int rc3 = 1;
    fold_row(&rc3, &rcwhy3, (restored > 0 || all_shed) && param_value_is(js, "/api/sl-forced-done", "b", "22"),
             "NOT ARMED: no sold member was restored, or the restored member did not report");
    fold_row(&rc3, &rcwhy3, tf_census_row(js, "_cold", all_shed ? "rebuiltCredits" : "restoredCredits") > 0,
             "the sold member's report was credited to no member the census counts as come back (`restoredCredits`, or "
             "`rebuiltCredits` where every snapshot was shed)");
    fold_row(&mh, &mhwhy, mh_n == 0 || mh_in > 0,
             "no member was born while its parent still had programs to run (`memberBorn.inPrograms`), though the "
             "page's one script forks on location.hash");
    fold_row(&mh, &mhwhy, cr_n > 0 && cr_shape >= 0,
             "the census counted no value's record (`concolicRecords`), or `concolicKiB` names no `shape` row, "
             "though the page read location.hash");
    const Probe rows[] = {
        { "census-member-heads", mh, "slFloor", SESS_EXPLORE, mhwhy },
        { "rows-shared", rt1, "slFloor", SESS_EXPLORE, rtwhy },
        { "paid-shared", pd, "slFloor", SESS_EXPLORE, pdwhy },
        { "sale-restored-credited", rc3, "slForced", SESS_EXPLORE, rcwhy3 },
        { "sale-floor-owners", ow, "slFloor", SESS_EXPLORE, owwhy },
        { "sale-floor-sells", xt, "slFloor", SESS_EXPLORE, xwhy },
        { "sale-floor-funds-next", fn, "slFloor", SESS_EXPLORE, fnwhy },
        { "sale-chain-spill-returns", cs, "slFloor", SESS_EXPLORE, cswhy },
        { "sale-spill-returns", st, "slForced", SESS_EXPLORE, stwhy },
        { "sale-forced-returns", ft, "slForced", SESS_EXPLORE, fwhy },
        { "sale-own-returns", ot, "slOwn", SESS_EXPLORE, owhy },
        { "sale-drive-restored", dv, "slDrive", SESS_EXPLORE, dvwhy },
        { "sale-drive-returns", dr2, "slDrive", SESS_EXPLORE, drwhy2 },
        { "sale-async-returns", yt, "slAsync", SESS_EXPLORE, awhy },
        { "sale-keep-same-record", kt, "slKeep", SESS_EXPLORE, kwhy },
        { "sale-ctor-busy-returns", rt, "slCtorOwe", SESS_EXPLORE, rwhy },
        { "sale-catch-busy-returns", ht, "slCatchOwe", SESS_EXPLORE, hwhy },
        { "sale-pexec-record", pr, "slPexecOwe", SESS_EXPLORE, prwhy },
        { "sale-pexec-machine", pm, "slPexecOwe", SESS_EXPLORE, pmwhy },
        { "sale-pexec-link", pl, "slPexecOwe", SESS_EXPLORE, plwhy },
        { "sale-pexec-returns", pt, "slPexecOwe", SESS_EXPLORE, ptwhy },
        { "sale-asyncfn-written", aw, "slAfOwe", SESS_EXPLORE, awwhy },
        { "sale-asyncfn-returns", ar, "slAfOwe", SESS_EXPLORE, arwhy },
        { "sale-root-surveyed", rs, "slRtOwe", SESS_EXPLORE, rswhy },
        { "sale-anchor-written", an, "slForced", SESS_EXPLORE, anwhy },
        { "sale-apply-returns", ap, "slApOwe", SESS_EXPLORE, apwhy },
        { "sale-asyncres-written", rw, "slArOwe", SESS_EXPLORE, rwwhy },
        { "sale-asyncres-returns", rr, "slArOwe", SESS_EXPLORE, rrwhy },
        { "sale-find-written", fw, "slFdOwe", SESS_EXPLORE, fwwhy },
        { "sale-find-returns", fr, "slFdOwe", SESS_EXPLORE, frwhy },
        { "sale-many-index", mi, "slManyB", SESS_EXPLORE, miwhy, .unaskable = !APICLIENT_DEV },
        { "sale-many-spill-index", ms, "slManyB", SESS_EXPLORE, mswhy },
        { "sale-many-chain-index", mc, "slManyB", SESS_EXPLORE, mcwhy },
        { "sale-many-chain-oracle", mo, "slManyB", SESS_EXPLORE, mowhy, .unaskable = !APICLIENT_DEV },
        { "sale-many-pin-spill", mp, "slManyB", SESS_EXPLORE, mpwhy },
        { "sale-many-shed", msh, "slManyB", SESS_EXPLORE, mshwhy },
        { "sale-big-shared", bgw, "slBgB", SESS_EXPLORE, bgwwhy },
        { "sale-big-returns", bgr, "slBgB", SESS_EXPLORE, bgrwhy },
        { "sale-rest-refusal-read", rrd, "slRestB", SESS_EXPLORE, rrwhy2 },
        { "sale-rest-funded", rcm, "slRestB", SESS_EXPLORE, rcwhy },
        { "sale-rest-one-round", row1, "slRestB", SESS_EXPLORE, rowhy },
        { "sale-head-pages", hpg, "slHdO", SESS_EXPLORE, hpwhy },
        { "sale-head-returns", hrt, "slHdO", SESS_EXPLORE, hrwhy },
        { "census-block-page", cbk, "cbB", SESS_EXPLORE, cbwhy },
        { "census-block-realms", cbr, "cbB", SESS_EXPLORE, cbrwhy },
        { "census-block-document", cbd, "cbB", SESS_EXPLORE, cbdwhy },
        { "sale-cell-written", cw, "slClOwe", SESS_EXPLORE, cwwhy },
        { "sale-cell-returns", cr, "slClOwe", SESS_EXPLORE, crwhy },
        { "sale-swap-written", sw, "slSwOwe", SESS_EXPLORE, swwhy },
        { "sale-swap-returns", sr, "slSwOwe", SESS_EXPLORE, srwhy },
        { "sale-dispatch-written", dw, "slDpOwe", SESS_EXPLORE, dwwhy },
        { "sale-dispatch-returns", dr, "slDpOwe", SESS_EXPLORE, drwhy },
        { "sale-usp-written", uw, "slUsOwe", SESS_EXPLORE, uwwhy },
        { "sale-usp-returns", ur, "slUsOwe", SESS_EXPLORE, urwhy },
        { "sale-spread-written", pw, "slSpOwe", SESS_EXPLORE, pwwhy },
        { "sale-spread-returns", pq, "slSpOwe", SESS_EXPLORE, pqwhy },
        { "sale-cdp-written", cdw, "slCdOwe", SESS_EXPLORE, cdwwhy },
        { "sale-cdp-returns", cdr, "slCdOwe", SESS_EXPLORE, cdrwhy },
        { "sale-rf-written", rfw, "slRfOwe", SESS_EXPLORE, rfwwhy },
        { "sale-rf-returns", rfr, "slRfOwe", SESS_EXPLORE, rfrwhy },
        { "sale-store-written", stw, "slStOwe", SESS_EXPLORE, stwwhy },
        { "sale-store-returns", str, "slStOwe", SESS_EXPLORE, strwhy },
        { "sale-take-world", tkw, "slTkOwe", SESS_EXPLORE, tkwwhy },
        { "sale-await-written", aww, "slAwOwe", SESS_EXPLORE, awwwhy },
        { "sale-await-returns", awr, "slAwOwe", SESS_EXPLORE, awrwhy },
        { "sale-indexof-written", ixw, "slIxOwe", SESS_EXPLORE, ixwwhy },
        { "sale-indexof-returns", ixr, "slIxOwe", SESS_EXPLORE, ixrwhy },
        { "sale-pairs-written", prw, "slPrOwe", SESS_EXPLORE, prwwhy },
        { "sale-pairs-returns", prr, "slPrOwe", SESS_EXPLORE, prrwhy },
        { "sale-pairsof-written", pfw, "slPoOwe", SESS_EXPLORE, pfwwhy },
        { "sale-pairsof-returns", pfr, "slPoOwe", SESS_EXPLORE, pfrwhy },
        { "sale-body-floor-funded", bf, "slBdOwe", SESS_EXPLORE, bfwhy },
        { "sale-body-floor-reports", br, "slBdOwe", SESS_EXPLORE, brwhy },
        { "sale-wide-floor-refused", wf, "slWdOwe", SESS_EXPLORE, wfwhy },
        { "sale-wide-floor-sized", ws, "slWdOwe", SESS_EXPLORE, wswhy },
        { "sale-unfunded-releases", un, "slUnfBox", SESS_EXPLORE, unwhy },
        { "sale-unfunded-returns", urn, "slUnfBox", SESS_EXPLORE, urnwhy },
        { "sale-unfunded-compile", uc, "slUnfM", SESS_EXPLORE, ucwhy },
        { "sale-unfunded-compile-returns", ucr, "slUnfM", SESS_EXPLORE, ucrwhy },
        { "sale-step-sells", sst, "slStp", SESS_EXPLORE, sstwhy },
        { "sale-step-head-kept", ssh, "slStp", SESS_EXPLORE, sshwhy },
        { "sale-step-returns", ssr, "slStp", SESS_EXPLORE, ssrwhy },
        { "sale-dom-written", dmw, "slDmOwe", SESS_EXPLORE, dmwwhy },
        { "sale-dom-returns", dmr, "slDmOwe", SESS_EXPLORE, dmrwhy },
        { "sale-tokens-written", tlw, "slTlOwe", SESS_EXPLORE, tlwwhy },
        { "sale-tokens-returns", tlr, "slTlOwe", SESS_EXPLORE, tlrwhy },
        { "sale-mark-written", pmw, "slPmOwe", SESS_EXPLORE, pmwwhy },
        { "sale-mark-returns", pmr, "slPmOwe", SESS_EXPLORE, pmrwhy },
        { "sale-wproxy-written", wpw, "slWpOwe", SESS_EXPLORE, wpwwhy },
        { "sale-wproxy-returns", wpr, "slWpOwe", SESS_EXPLORE, wprwhy },
        { "sale-awaitrej-written", ajw, "slAjOwe", SESS_EXPLORE, ajwwhy },
        { "sale-awaitrej-returns", ajr, "slAjOwe", SESS_EXPLORE, ajrwhy },
        { "sale-control-reaches", ct, "slCtl", SESS_EXPLORE, cwhy },
        { "sale-forced-stays-listed", lt, "slForced", SESS_EXPLORE, lwhy },
        { "sale-own-stays-listed", lt, "slOwn", SESS_EXPLORE, lwhy },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_sale);
TF_HOST(sale, .docs = TF_HOST_DOCS(
    "sale", "salefloor", "saleown", "saleasync", "salekeep", "salector", "salecatch", "salepexec",
    "saleasyncfn", "saleroot", "saleapply", "saleasyncres", "salefind", "salecell", "saleswap", "saledispatch",
    "salemany", "salebig", "salerest", "salehead", "censusblock", "saleusp", "salespread", "salecdp", "salerf",
    "salestore", "saletake", "saleawait", "saleindexof", "salepairs", "salepairsof", "salebody", "salewide",
    "saleunfunded", "saledom", "saletokens", "salemark", "salewproxy", "saleawaitrej", "salectl", "saledrive",
    "salestep"),
        .act = sale_act, .hold = sale_hold, .holds = sale_holds, .reply = sale_reply);
