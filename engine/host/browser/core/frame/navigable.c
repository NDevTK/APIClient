/* HTML §7.4 — see navigable.h. */
#include <stdio.h>
#include <stdlib.h>
#include <stdbool.h>
#include <string.h>

#include "check.h"
#include "quickjs.h"
#include "core/frame/navigable.h"
#include "core/frame/navigable_notice.h"   /* the provisioning notices' field tables */
#include "core/frame/navigable_provision.h"   /* and the rendezvous a provision record is asked by */
#include "core/frame/document_abort.h"   /* §7.4.2.2 step 24.3's abort of the outgoing document */
#include "core/frame/window_proxy.h"
#include "core/frame/policy_container.h"
#include "core/frame/sandboxing.h"
#include "core/scripting.h"   /* §7.4.2.3.2 evaluate a javascript: URL steps 5-6 */
#include "core/frame/window_features.h"
#include "core/frame/opener_policy.h"   /* §7.1.3's policy and §7.1.3.2's group-switch decision */
#include "core/frame/embedder_policy.h" /* §7.1.4's obtain, which §7.1.7 step 4 makes a container's own item */
#include "core/frame/browsing_context_group.h"   /* and §7.1.3.2's swap, which is what that decision reaches */
#include "core/frame/remote_object.h"   /* the ONE grammar a navigable's IDENTITY crosses an instance in */
#include "core/frame/secure_context.h"  /* §8.1.3.5, which §7.1.3 step 2 asks of the reserved environment */
#include "core/frame/session_history.h" /* §7.4.2.2 step 15's test — the arm THIS function must never serve */
#include "core/fetch/headers.h"         /* the response's header list, as the field lines it crosses the ABI in */
#include "core/dom/document.h"
#include "solver/dom_cow.h"         /* dom_cow_note_created_document — a flow-made child tree is its delta's */
#include "core/dom/node.h"           /* §7.3.1.3's container is an ELEMENT, and §7.1.4.2 wants its node document */
#include "core/dom/element.h"   /* §7.4.2.1's snapshot re-parses the container's `sandbox` */
#include "core/css/css_presentational_hints.h"   /* HTML §15.3.2's container frame element margins cross to a peer */
#include "core/html/html_base_element.h"  /* §4.2.3 step 2's shape, which the rules below assert an element's
                                             target has already been through — see navigable_open */
#include "core/html/html_iframe.h"   /* §7.2.2.2's document-tree child navigables — §7.1's walk descends them */
#include "core/html/html_parse.h"    /* the ONE place a Document is parsed — that header owns the token bytes */
#include "core/html/html_script.h"   /* "execute the script element", for the script a load's parse pauses at */
#include "core/html/user_activation.h"   /* §7.3.1.7 step 8's transient activation and its consumption */
#include "core/frame/navigation_sandboxing.h"   /* §7.4.2.2 step 6 */
#include "core/loader/document_load_decode.h"  /* §13.2.3.2: WHICH DECODER a navigated response's bytes need */
#include "core/loader/document_load_type.h"  /* §7.4.5: a response's COMPUTED TYPE, and which document it loads as */
#include "core/loader/document_load.h"       /* §7.4.5's load-a-document: the §7.5 subsection that arm runs */
#include "core/loader/document_parse_task.h"   /* and §7.5.2's fill of its parser, a rest unit per entry */
#include "core/loader/cookie_jar.h"          /* the agent's jar, which a navigation response's Set-Cookie writes */
#include "core/storage/storage_shed.h"   /* §7.3.1.2's legacy-clone of an opener's traversable's storage shed */
#include "quickjs-step.h"            /* §7.4 step 14's load is a step machine on the one frontier */
#include "core/url/url.h"
#include "core/encoding/encoding.h"   /* §6's UTF-8 decode, which §7.4.2.3.2 step 3 runs on a percent-decoding */
#include "core/fetch/fetch.h"          /* §2.2.5's body: a response's bytes, which is what a Document is parsed from */
#include "core/idl_args.h"
#include "core/realm.h"              /* §8.1.3.1's environment: the creator's top-level creation URL */
#include "solver/engine.h"
#include "solver/flow.h"             /* the realm teardown's assert: what the frontier still names by HANDLE */
#include "solver/world.h"
#include "solver/paged.h"            /* the live child realms, a list as long as the frontier makes them */
#include "solver/endpoint.h"         /* the @H surface, which records every destination a navigation names */
#include "solver/solve.h"           /* the @S URL class's ONE detector — §7.2.2.1 step 4 is an arrival at it */
#include "solver/concolic.h"         /* and the ONE predicate that asks whether a destination was computed */
#include "core/dom/node_interface.h"   /* the ONE place a Document is made — see that header */
#include <lexbor/core/base.h>   /* lexbor_realloc: the allocator the engine gives its refusal edge */
#include "solver/reclaim.h"
#include "solver/static_guard.h"   /* STATIC_INSTRUMENT */

/* Element `i` of a list this file owns, written by [[DefineOwnProperty]] (ECMAScript §7.3.6 CreateDataPropertyOrThrow)
   and never by [[Set]]: the list is an Array of the page's realm, so a [[Set]] past its end consults
   %Array.prototype%, where a page may have put a setter (test262's testIntl.js taintArray does). Takes `v`. */
static void nav_list_put(JSContext *ctx, JSValueConst list, uint32_t i, JSValue v)
{
    CHECK(JS_DefinePropertyValueUint32(ctx, list, i, v, JS_PROP_C_W_E) >= 0, "navigable: OOM growing a list");
}

static RealmBuilder g_realm_builder;

/* THE CHILD REALMS THIS AGENT HAS LIVE, and it BORROWS every one of them. A realm is kept alive by its own
   function objects — each holds a counted reference to the realm that defined it (js_call_c_function reads
   `p->u.cfunc.realm`) — and those are reachable from the Window that the navigable's WindowProxy holds. So a
   realm lives exactly as long as its NAVIGABLE is reachable, which is the spec's answer, and when the navigable
   goes the realm is a garbage CYCLE that the collector breaks.
   THAT LAST CLAUSE IS THE DESIGN AND IT IS NOT WHAT A RUN DOES — stated here because a reader takes it for a
   statement about this engine. A removed frame's realm stands through a collection that demonstrably RAN in
   the same run; the evidence, what it eliminates and what is left to find are beside navigable_realm_ref_sites
   in navigable.h, and the command that produces them is realm_reclaim_probe.html in this directory.
   THE AGENT MUST NOT OWN ONE, and that is the whole mechanism rather than a preference. An agent-held reference
   is an EXTERNAL ROOT: gc_decref answers "reachable" for the realm and therefore for everything the realm can
   reach — which includes, through the child Document's own `proxy` field, the very WindowProxy whose collection
   would have said the navigable was gone. A design that owns the realm and watches for its proxy to die is
   waiting for something it is itself preventing. Ownership is handed to the navigable in navigable_realm, and
   what is left here is a list of borrowed pointers whose only jobs are counting and answering "is this one
   mine" at teardown.
   THIS LIST IS NOT WHAT KEEPS A REALM ALIVE AND NOT WHAT TEARS ONE DOWN. A realm's teardown reaches the host
   through JS_SetContextTeardownHook, because the last reference to a realm is normally released by the
   COLLECTOR and no host call precedes it. The teardown is SPLIT BY PHASE in quickjs.c for that reason: the
   reference releases (this hook among them) run inside the collection, the table and memory frees run in the
   post-collection sweep. Measured before any of that existed: one src'd iframe in a forced-execution fixture
   asks for one child realm per flow, the list only grew, and at 4022 flows the next child Document could not
   allocate.
   IT WAS NEVER WHERE THIS ENGINE'S MEMORY GOES — measured, because the paragraph above reads like an
   explanation of the whole heap and was taken for one. The default smoke fixture builds ZERO child realms over
   14003 flows (`childRealms` on the @HEAP line) while the C allocator goes from 4.6 MB to 3.39 GB, of which
   quickjs's own allocator holds 1.27 GB in 7.4 MILLION live blocks that no JS object, property, shape, string
   or bytecode accounts for. So that growth is ~500 leaked allocations per CREATED flow in two places — inside
   the runtime and in the host's own malloc — and none of it is here. A reader who arrives with "why does this
   run take gigabytes" is told so here rather than after a day spent on realms.
   THE LAST INVISIBLE EDGE OF THAT CYCLE IS CLOSED, and this paragraph records what it was because the shape
   recurs: a realm's Document record is reached through JS_GetContextOpaque and holds `doc_obj`, `win_obj`,
   `proxy` and `impl` as COUNTED references, and a malloc'd record is not a GC object, so JS_MarkContext used to
   walk a realm without ever naming them. gc_decref therefore never subtracted the record's reference to its own
   WindowProxy, the proxy read as externally rooted, and the cycle record→proxy→Window→function objects→realm
   survived a collection that had nothing else holding it — while the ONLY thing that releases the record is the
   realm's teardown, so the record was preventing the event that frees the record. Every child navigable's realm
   in this engine was therefore immortal, which the gc_obj_list walk reported as a whole page leaked with no
   owner named. The mechanism is quickjs's JS_SetContextMarkHook, the mirror of the teardown hook declared
   below; core/dom/document.c declares its records through it and asserts at each record's BIRTH that the hook
   is there. Any host record holding counted references of its realm must do the same.
   §scheduler's cold tier is a further sentence again, and its own mechanism: a realm is not a snapshot, so
   paging one is not a rewording of paging a flow. */
PAGED_DEFINE(RealmList, JSContext *)
/* A registry read only by the session and the collector (solver/realm_holders.c, solver/result.c's census, and
   test_forced.c's childRealmCount): no page-reachable member enumerates it, and each realm is its builder's
   (realm_building_world). */
STATIC_REGISTRY static RealmList g_realms = { PAGED_INIT(JSContext *, reclaim_calloc) };   /* [0, g_realms_n) */
STATIC_REGISTRY static int       g_realms_n;
/* AND THE TWO NUMBERS A LIVE COUNT CANNOT STATE, WITHOUT WHICH THE ONE ABOVE ANSWERS TWO QUESTIONS WITH ONE
   BIT. `g_realms_n` is how many child realms are live RIGHT NOW, and a small one is the answer for "this run
   built none" and for "this run built a hundred thousand and reclaimed every one of them" alike — which are
   opposite facts about the ceiling, and the second is the whole of what the reclamation below is for. Both
   this file's OOM CHECK and the fixture that exercises the removal draw a conclusion from that number that a
   live count is not entitled to support: the CHECK tells its reader "if it is small, this OOM is a bystander",
   which is false of a run whose realms churned, and the fixture's own note asks a reader to compare the count
   against how many flows have run, which nothing emitted.
   MADE is monotone — every realm this component has ever recorded — and PEAK is the high-water live. Together
   they make reclamation a MEASUREMENT rather than an argument: `made` equal to `peak` says every realm this
   run ever built was live at one instant, so not one was ever reclaimed, and `made` above `peak` says at least
   one realm died while others were being made. It is a fact about a RUN rather than about a state, which is
   why it is read by a fixture row (test_forced.c's `realm-reclaim`) and not by a DCHECK: there is no instant
   at which "a realm has been reclaimed by now" is an invariant, so a should-never-happen here would fire on a
   run that had merely not got there yet.
   AND IT IS NOT "THE ASSERTION THE RECLAMATION OWES", WHICH IS WHAT THIS PARAGRAPH USED TO CALL IT. The
   comparison is a census of the OUTCOME of an operation whose gate may DECLINE FOR A GOOD REASON: a realm is
   given back only once nothing holds it, and on a forking run a parked arm's COW delta legitimately holds the
   child's Window (window_proxy.c's `PROXY_VALS`), an arm §NO BOUNDS never terminates. So `made == peak` is the
   EXPECTED steady state there until the frontier drains, and a row asserting the comparison fires on every
   correct refusal — which is what the fixture row did, on every forking run, until it was changed. What IS
   assertable is the ASK: whether HTML §7.5.10 "Destroying documents" step 7's release ran at all, counted at
   the site that performs it (window_proxy.h's window_proxy_destroy_releases) and published beside these two as
   `destroyStep9Releases`. That is the discriminator saying which of the comparison's two readings applies, and
   it is a fact about this codebase's own components, which is the only kind an assert may stand on.
   NEITHER IS A BOUND. Nothing reads them to decide whether a realm may be built, and no code path branches on
   either — they are counted and published, which is what §NO BOUNDS distinguishes from a cap. */
STATIC_INSTRUMENT static int g_realms_made, g_realms_peak;

void navigable_set_realm_builder(RealmBuilder b) { g_realm_builder = b; }

int navigable_realm_count(void) { return g_realms_n; }
JSContext *navigable_realm_at(int i) {
    DCHECKF(i >= 0 && i < g_realms_n, "child realm %d was asked of a list of %d", i, g_realms_n);
    return *RealmList_at(&g_realms, (size_t)i);
}
int navigable_realm_made(void)  { return g_realms_made; }
int navigable_realm_peak(void)  { return g_realms_peak; }

/* WHO IS HOLDING THE REALMS THE THREE COUNTERS ABOVE SAY ARE HELD — see navigable.h for what the reading is
   for and which two hypotheses it separates. It asks the collector's own number and decides nothing. */
void navigable_realm_refs(int *live, int *min, int *max, long *total)
{
    int i, lo = -1, hi = -1;
    long sum = 0;

    for (i = 0; i < g_realms_n; i++) {
        int n = JS_ContextRefCount(*RealmList_at(&g_realms, (size_t)i));
        /* A MEMBER OF THIS LIST CANNOT BE AT ZERO, and that is what makes -1 usable as the empty-set answer
           rather than a value the data could collide with: the list holds a RAW pointer and takes no reference
           of its own, so the only thing that removes a realm from it is navigable_realm_teardown, which the
           collector reaches only after the count has already fallen to zero. A zero here is therefore a realm
           that was freed with this list still naming it, which is a dangling pointer this loop just read. */
        DCHECK(n > 0,
               "a live child realm reports no references at all — this list holds a raw pointer and takes no "
               "reference of its own, so a realm leaves it only through the teardown the collector runs once "
               "the count has reached zero. A zero here is a realm freed while this census still names it, "
               "and the read above has already happened");
        if (lo < 0 || n < lo) lo = n;
        if (n > hi) hi = n;
        sum += n;
    }
    /* THE EMPTY SET IS STATED AND NOT DEFAULTED. `lo`/`hi` stay -1 for a run that built no child realm, which
       is 19 of the 66 measured runs — a min of 0 there would read as a realm held by nobody, which is the
       absence-and-zero-read-alike defect in the one field whose whole job is to say who holds one. */
    if (live)  *live  = g_realms_n;
    if (min)   *min   = lo;
    if (max)   *max   = hi;
    if (total) *total = sum;
    DCHECK(g_realms_n > 0 || (lo == -1 && hi == -1 && sum == 0),
           "an empty child-realm census reported a refcount anyway — the loop above cannot have run, so a "
           "min, max or total that is not the empty-set answer came from somewhere other than this walk");
}

/* HOW MANY OF THIS REALM'S REFERENCES ONE ORIGIN TOOK — 0 for an origin this realm never reached, which is a
   real answer and not a missing one: the origins are a union over every live realm, so a realm that took none
   from one of them holds zero of it. */
static int realm_taken_at(JSContext *c, const char *site)
{
    int j, n = JS_ContextRefSiteCount(c);

    for (j = 0; j < n; j++) {
        int t = 0;
        const char *s = JS_ContextRefSite(c, j, &t);
        if (s == site || !strcmp(s, site))
            return t;
    }
    return 0;
}

/* WHICH EDGES HOLD THE REALMS — see navigable.h for what the breakdown is for and what it may not be read as.
   It asks the engine for what it already counted and decides nothing, exactly like the census above. */
int navigable_realm_ref_sites(NavigableRealmRefSite *out, int cap, long *released)
{
    int i, j, k, n = 0;
    long gross = 0, rel = 0, live_sum = 0;

    DCHECK(out != NULL && cap > 0,
           "the per-origin realm census was given nowhere to write — every row it produces is a fact about a "
           "live realm at this instant, so a call with no room is a reading nobody can receive");
    if (released) *released = 0;
    if (g_realms_n == 0) return 0;
    /* A BUILD THAT DOES NOT WATCH REFERENCES SAYS SO, and says it with a value a population cannot take — see
       quickjs.h. The alternative is 0 rows, which is exactly what a run whose realms nobody holds would
       produce, and those are opposite facts. */
    if (JS_ContextRefSiteCount(*RealmList_at(&g_realms, 0)) < 0) {
        if (released) *released = -1;
        return -1;
    }

    /* PASS ONE — the UNION of origins and the gross takes. A row is found by pointer first and by `strcmp`
       behind it, for the reason the engine interns them that way: one image gives each function its own
       literal, so the pointer hits, and the compare is what stops a duplicated one opening a second row. */
    for (i = 0; i < g_realms_n; i++) {
        JSContext *c  = *RealmList_at(&g_realms, (size_t)i);
        int        sn = JS_ContextRefSiteCount(c);

        DCHECK(sn >= 0,
               "one live child realm carries the per-origin reference attribution and another does not — it "
               "is compiled in or out for the whole build, so a mixed answer here is a realm from a different "
               "image in this agent's list, and every row below it would be a union of two programs");
        rel      += JS_ContextRefReleased(c);
        live_sum += JS_ContextRefCount(c);
        for (j = 0; j < sn; j++) {
            int         taken = 0;
            const char *site  = JS_ContextRefSite(c, j, &taken);

            gross += taken;
            for (k = 0; k < n; k++)
                if (out[k].site == site || !strcmp(out[k].site, site)) break;
            if (k == n) {
                DCHECK(n < cap,
                       "the live child realms took references from more distinct origins than this census was "
                       "given room for — dropping a row would publish parts that do not add up to the total "
                       "printed beside them, which is a breakdown a reader cannot tell from a wrong one. "
                       "Raise NAVIGABLE_REALM_REF_SITES_MAX at every caller; nothing is derived from it");
                out[n].site  = site;
                out[n].total = 0;
                /* THE IMPOSSIBLE VALUE UNTIL PASS TWO WRITES IT — a spread is a fact about every live realm
                   and pass one has only reached some of them, so a row published from here would state a
                   plausible 0 for a question nothing had asked yet. */
                out[n].min   = -1;
                out[n].max   = -1;
                n++;
            }
            out[k].total += taken;
        }
    }

    /* PASS TWO — the SPREAD of each origin across the realms, which pass one cannot accumulate: a row opened
       at the third realm knows nothing about the two before it, and their answer for it is 0 rather than
       absent. Two passes over a handful of realms and a handful of origins, and the alternative is a
       back-fill whose correctness depends on the order the rows were opened in. */
    for (k = 0; k < n; k++) {
        int lo = -1, hi = 0;

        for (i = 0; i < g_realms_n; i++) {
            int t = realm_taken_at(*RealmList_at(&g_realms, (size_t)i), out[k].site);
            if (lo < 0 || t < lo) lo = t;
            if (t > hi) hi = t;
        }
        out[k].min = lo;
        out[k].max = hi;
    }

    /* THE PARTS AGAINST THE TOTAL, WITH BOTH IN ONE HAND. A realm's count is `1 + taken - released` and this
       file's census publishes the SUM of those counts, so the breakdown is reconciled and never merely
       plausible: an origin whose takes went uncounted, or a release nobody charged, breaks this and nothing
       else would. A reader of the published census can redo the same addition from the same three rows. */
    DCHECK(live_sum == (long)g_realms_n + gross - rel,
           "the per-origin realm breakdown does not add up to the reference total beside it — a live realm's "
           "count is one (its birth) plus every reference taken minus every one given back, so the sum over "
           "the live realms is their number plus the gross takes minus the releases. A disagreement here "
           "means a reference was taken or released through a spelling the engine's attribution never saw, "
           "and the rows this call is about to publish are parts of a different total");
    if (released) *released = rel;
    return n;
}

/* A REALM OF THIS AGENT IS BEING TORN DOWN — quickjs's realm-teardown hook, and the one moment a Document can
   be released. It is reached from the phase-safe half of the realm's own teardown, which is where a host's
   reference releases belong; document_free releases exactly that (the Document object, the Window, the
   WindowProxy, the Lexbor trees this realm created) and frees its own record.
   IT IS ASKED ABOUT EVERY REALM, this agent's first one included, because a Document dying with its realm is a
   fact about realms rather than about children — and document_free answers for a realm that never had one. The
   list below is consulted only to stop counting a child realm that is gone; a realm that is not in it is not an
   error, it is the root, or a realm some other part of the host built. */
static void navigable_realm_teardown(JSRuntime *rt, JSContext *cctx)
{
    int i;

    (void)rt;
    /* THE LIST IS WALKED FIRST NOW, AND document_free LAST, because the ASSERT below reads the record that
       call releases and is only answerable for a realm this component built. A realm that is not in the list
       is the root's, or one some other part of the host made, and neither has a navigable behind it. */
    for (i = 0; i < g_realms_n; i++) {
        if (*RealmList_at(&g_realms, (size_t)i) != cctx) continue;
        /* The collector proved this realm unreachable, so no flow is suspended inside it: frames, jobs, parked
           continuations and COW captures all hold it by counted reference. A program row names the realm it
           compiles in by serial (solver/flow.h's `dyn_realm`), which holds nothing; other timelines' realms for
           the same document handle are other realms, and their rows are theirs. So no unstarted row minted for
           this realm may survive it: HTML §7.5.10 "Destroying documents" step 5 removes a document's tasks
           "without running those tasks", and a started row is not a task but the flow's history, never compiled
           again. */
        DCHECK(flow_frontier_programs_unstarted_in_realm(JS_GetContextSerial(cctx)) == 0,
               "a realm was torn down while the frontier still held UNSTARTED PROGRAM ROWS minted for it — a "
               "row names its realm by serial and holds no reference, so compiling it afterwards asks for a "
               "realm this teardown has released. The timeline that left the document has to drop its rows "
               "(flow_programs_remove_for_document) where it leaves");
        /* AND THE THREE-NUMBER LAW, AT THE ONE SITE THAT LOWERS THE LIVE COUNT. It is asserted at both
           mutation sites rather than in a helper the two share, because a helper would report ITS line for
           whichever of them broke and these are the only two there are: a realm is recorded in
           nav_create and forgotten here. A member reaching this line means at least one was recorded,
           so `made` cannot be zero and `peak` cannot be below the count that is about to drop — if either is,
           the recording site ran without counting and every reading built on these numbers, the fixture's
           reclamation row included, is a reading of a register nothing maintains. */
        DCHECK(g_realms_made > 0 && g_realms_peak >= g_realms_n,
               "a child realm reached its teardown while this component's own census disagreed that it had "
               "ever been recorded — `made` is monotone and `peak` is the high-water of the live count, so a "
               "member leaving a list with a zero `made`, or with a `peak` below the live count it is about "
               "to lower, means nav_create recorded a realm into the list without counting it. Every "
               "reader of these three numbers (this file's OOM CHECK, the result document's `_heap`, the "
               "fixture row that asks whether reclamation ever ran) is then reporting a register that is not "
               "being kept");
        /* AND THE PROXY SIDE OF §7.5.10 STEP 7, WHICH IS THE OTHER HALF OF A BRACKET. The first half is inside
           window_proxy_set_destroyed: after the write it asserts that the record names NEITHER a realm nor a
           Window. This is the same pairing asked from the far end — at the one instant a realm actually dies,
           no record may still name it while having already given the Window back. The two fields are a pair
           because the Window is what KEEPS a child realm alive (its C function objects each hold the realm
           that defined them), so `realm` is a raw borrow valid only while `window` is set; the other
           combination is a live navigable holding a JSContext this hook is freeing, and the very next read
           through that navigable — proxy_realm returns the borrow without materialising anything when it is
           non-NULL — answers out of freed memory with nothing anywhere to say so.
           IT IS ASKED HERE, AT THE ORIGIN, and there is exactly ONE call site that can reach this abort, which
           is why the question is a predicate and the assert is not inside it: a DCHECK stamps the line it is
           WRITTEN at, and the line that has to be named is the teardown, not the reader.
           IT IS NOT "the proxy no longer names this realm" and it is not `window_proxy_destroyed` — see
           core/frame/window_proxy.h, which states which routes into this hook leave each of those false. */
        DCHECK(!window_proxy_realm_dangling(document_window_proxy(cctx), cctx),
               "a realm was torn down while its navigable's §7.2.3 WindowProxy still BORROWED it with the "
               "Window already given back — HTML §7.5.10 \"Destroying documents\" step 7 (\"Set document's "
               "node navigable's active session history entry's document state's document to null\") clears "
               "the two together for exactly this reason, so a record in the split state is a live navigable "
               "naming a JSContext this hook is about to free. Whatever released the Window has to release "
               "the realm borrow in the same write");
        g_realms_n--;
        *RealmList_at(&g_realms, (size_t)i) = *RealmList_at(&g_realms, (size_t)g_realms_n);   /* membership, not order */
        break;
    }
    document_free(cctx);
    node_wrap_realm_teardown(cctx);   /* the wrappers this realm created whose nodes outlived its documents */
#if APICLIENT_DEV
    realm_census_release(cctx);
#endif
}


/* THE CHILD'S ADDRESS AND ORIGIN, from ONE parse. HTML §7.3.2.1 "Creating browsing contexts"' DETERMINE THE
   ORIGIN decides the second: an `about:blank` navigable — which is what `open()` with no URL creates, and what
   an `<iframe>` with no `src` creates — gets the CREATOR'S ORIGIN RECORD, the same record and therefore the
   same identity, which is the whole reason a same-origin popup or frame can be scripted at all AND the reason
   a `data:` document's about:blank child is same origin with it (both hold one opaque origin, and §7.1.1 step 1
   compares identity). Any other URL contributes URL §4.7 "Origin"'s answer for itself.
   IT IS RESOLVED HERE, not by the host. `open("/admin")` and `<iframe src=a.html>` are how most real uses are
   written, and a relative reference has neither an origin nor a meaning outside the document that wrote it —
   handing the host the raw text would make it resolve against something, and the only base it could pick is a
   guess. Returns false when the reference does not parse; `*out_url` is owned and `*out_origin` is BORROWED
   (an origin lives for the agent).
   `sandbox_flags` IS THE FLAG SET OF THE DOCUMENT BEING CREATED, NOT OF THE CREATOR — §7.3.2.1's determine the
   origin takes `sandboxFlags`, and §7.3.2.1's create passes it the NEW browsing context's creation sandboxing
   flags, whose SANDBOXED ORIGIN BROWSING CONTEXT FLAG is what mints a fresh opaque origin. Handing it the
   creator's set instead would make `<iframe sandbox>` leave the child same-origin with its embedder (the
   creator is not itself sandboxed) and would make a `sandbox allow-same-origin` frame of a sandboxed page
   opaque (the creator is). It is an input of the operation, which is why it is a parameter here and not a read
   off anything.

   `out_javascript` IS THE SCHEME DISPATCH, ANSWERED BY THE COMPONENT THAT PARSES AND NEVER BY A CALLER'S `if`.
   HTML §7.4.2.2 "Beginning navigation" branches on the scheme — "if url's scheme is `javascript`: queue a
   global task on the navigation and traversal task source … to navigate to a javascript: URL" and RETURN — so
   §7.3.2.1's determine-the-origin never sees one, and `*out_origin` is NULL for that arm rather than an origin
   nobody may use. Each caller then either SERVES the arm (navigable_navigate does) or asserts it is
   unreachable (navigable_create does), which is the shape a dispatch over "what is this destination" has to
   have: an entry that skips the question does not report an absent capability, it reports an unrelated
   subsystem failing on input that subsystem should never have been shown.
   WHICH ANSWER IT WOULD OTHERWISE PRODUCE IS WHY THIS IS WORSE THAN A MISSING BRANCH. URL §4.7 "Origin"
   switches on the scheme and its last arm is "Otherwise: Return a new opaque origin", with the standard's own
   note: "This does indeed mean that these URLs cannot be same origin with themselves." So a `javascript:` URL
   run through the determine below is given an OPAQUE origin, child_in_this_agent compares it against this
   agent's and answers false, and §7.4's create provisions the popup as a CROSS-ORIGIN PEER INSTANCE — a second
   engine, for a URL that was never a document. Everything after that is a correct consequence of the one wrong
   answer, which is what makes it hard to read backwards: the page's own handle is a REMOTE WindowProxy, so
   §7.2.1's cross-origin member list rejects a property set on it where the spec has a same-realm write, and
   every read of it is a cross-instance suspend where the spec has a synchronous one. None of those symptoms
   names a scheme.
   IT IS ASKED OF THE PARSED SCHEME AND NEVER OF THE CALLER'S BYTES, which is why it is here and not one line
   above the parse where it used to be. `<a href="JavaScript:x()">` is a `javascript:` URL — URL §4.4's scheme
   state lowercases as it appends — and so is one written with leading C0 controls or spaces, which §4.4 step 1
   strips; core/html/hyperlink.c hands this the RAW attribute value, so a byte compare on the argument answered
   NO for both and sent them into the determine. The SERIALIZED url is the exact operand: URL §4.5's serializer
   opens with "Let output be url's scheme and U+003A (:) concatenated", so the prefix test below is the
   scheme comparison written once. */
static bool child_address(JSContext *ctx, const char *url, SandboxFlags sandbox_flags, char **out_url,
                          const Origin **out_origin, bool *out_javascript)
{
    UrlRecord base, rec;
    const char *base_url;
    bool have_base, ok = false;

    *out_javascript = false;
    /* THE about:blank CASE ANSWERS WITHOUT A BASE, and must be checked FIRST. Reading the document's address
       up here evaluated it even for `open()` with no argument — the one call that needs no address at all —
       and in a host with no document installed that is an assert, not a value. It aborted sixteen spec files
       whose only sin was calling open(). */
    if (!url || !*url || !strcmp(url, "about:blank")) {
        *out_url = strdup("about:blank");
        CHECK(*out_url != NULL, "navigable: OOM naming an about:blank child");
        /* §7.3.2.1's determine-the-origin STEP 4, WITHOUT A PARSE: this IS `about:blank` with a non-null source
           origin, so the answer is the source origin — this agent's — and no URL record is needed to say so.
           The sandbox flag is asked first because that algorithm's step 1 comes first and would mint instead of
           inherit. */
        *out_origin = (sandbox_flags & SANDBOX_ORIGIN) ? origin_determine(NULL, true, NULL) : origin_agent();
        return true;
    }
    base_url = document_base_url(ctx);
    url_record_init(&base);
    have_base = base_url && url_parse(&base, base_url, strlen(base_url), NULL);
    url_record_init(&rec);
    if (url_parse(&rec, url, strlen(url), have_base ? &base : NULL)) {
        *out_url = url_serialize(&rec, false);
        ok = *out_url != NULL;
        /* §7.4.2.2's SCHEME DISPATCH, over the parse this function already made. `*out_origin` stays NULL for
           it because §7.4.2.2 returns before §7.3.2.1's determine-the-origin is ever reached — the value does
           not exist, which is a different fact from an origin that could not be computed, and a caller that
           read one would be reading the opaque origin URL §4.7 mints for a URL that is not a document. */
        if (ok && strncmp(*out_url, "javascript:", sizeof "javascript:" - 1) == 0) {
            *out_javascript = true;
            *out_origin = NULL;
        } else if (ok) {
            *out_origin = origin_determine(&rec, (sandbox_flags & SANDBOX_ORIGIN) != 0, origin_agent());
        }
    }
    url_record_free(&rec);
    url_record_free(&base);
    return ok;
}

/* The @H row for a navigation's destination, which child_address has resolved and serialized. It is recorded
   before any policy decides whether the address loads: a page reached only past a forced gate is a hidden page,
   and its address is all the default policy lets this run learn of it. `prov` and `driven` are the running
   path's, read once by the caller for this row and for the load, so a forked arm's destination is `forced` and
   the page's own unforked code's is `derived`. `about:` destinations fetch nothing (js_nav_load_step asks the
   same scheme test) and are not addresses. The method is GET because no caller has a POST arm: a form's entity-body
   submission records its own request (core/html/html_form.c's submit_navigate_http) and never reaches §7.4.2.2. */
static void navigable_record_destination(JSContext *ctx, const char *addr, const PostResource *post, int prov,
                                         int driven)
{
    JSValue v;

    DCHECK(addr != NULL && strncmp(addr, "javascript:", sizeof "javascript:" - 1) != 0,
           "a navigation's destination reached the @H surface as a `javascript:` URL or as nothing — both "
           "callers serve §7.4.2.2's scheme arm (or assert it unreachable) before recording, and that arm "
           "fetches no address");
    if (strncmp(addr, "about:", 6) == 0) return;
    v = JS_NewString(ctx, addr);
    CHECK(!JS_IsException(v), "navigable: OOM recording a navigation's destination on the @H surface");
    if (post) {
        /* §7.4.5 step 6's request: method `POST`, the resource's body, and its content-type in the header list. */
        EndpointHeader ct = { "Content-Type", post->content_type, NULL };
        EndpointBody body = { post->content_type, (const char *)post->body, post->body_len, EPB_SENT, NULL, 0, NULL };

        endpoint_record(ctx, "POST", v, &ct, 1, &body, prov, driven, EPD_NAVIGATION, FETCH_CREDENTIALS_UNPLACED);
    } else {
        endpoint_record(ctx, "GET", v, NULL, 0, NULL, prov, driven, EPD_NAVIGATION, FETCH_CREDENTIALS_UNPLACED);
    }
    JS_FreeValue(ctx, v);
}

/* §7.4's CREATE A NEW NAVIGABLE, as ONE operation with ONE result — see navigable.h for why it is synchronous
   and why the host is told rather than asked. Both callers are here: `window.open` below, and §4.8.5's iframe
   insertion steps. They differed only in which fields they filled into the request, which is exactly the kind
   of duplication that lets two call sites drift into two protocols. */
/* WHERE THE CHILD LIVES, and it is decided by its ORIGIN because an instance is an ORIGIN-KEYED AGENT. It is
   §7.1.1's SAME ORIGIN and nothing else — so two DISTINCT opaque origins are two instances (a sandboxed
   document must not share a heap with the document that sandboxed it, the same rule SECURITY.md states for the
   credentialed-read principal) while ONE opaque origin held by two Documents is ONE agent, which is what
   §7.3.2.1's inheritance cases produce and what a serialized comparison could not express: it answered "another
   instance" for a `data:` document's own about:blank child, and no host provisions that peer. */
static bool child_in_this_agent(const Origin *child_origin)
{
    return origin_same(origin_agent(), child_origin);
}

/* `navigable.open` for an auxiliary navigable this agent created (HTML §7.3.1.7 step 8), with its creation
   sandboxing flag set and the creating path's provenance and marks (navigable_notice.h). The opener is what the
   create just linked, so it is null under `noopener`. */
static void navigable_announce_open(JSContext *ctx, uint32_t child, JSValueConst proxy, SandboxFlags flags,
                                    const char *provenance, const char *driven, const char *pinned)
{
    JSValue opener = window_proxy_opener_navigable(ctx, proxy);
    char *opener_id = remote_object_encode(ctx, window_proxy_is(opener) ? opener : JS_NULL);
    char *sandbox = sandbox_flags_serialize(flags);
    char *op;

    CHECK(opener_id != NULL && sandbox != NULL,
          "navigable: OOM naming an auxiliary navigable's §7.2.2.4 opener or §7.1.5 flag set for the zone");
    JS_FreeValue(ctx, opener);
    {
        const char *const fields[NAVIGABLE_OPEN_N] = {
            [NAVIGABLE_OPEN_CHILD] = world_doc_name(child),
            [NAVIGABLE_OPEN_CREATOR] = world_doc_name(document_doc(ctx)),
            [NAVIGABLE_OPEN_OPENER] = opener_id,
            [NAVIGABLE_OPEN_SANDBOX_FLAGS] = sandbox,
            [NAVIGABLE_OPEN_PROVENANCE] = provenance,
            [NAVIGABLE_OPEN_DRIVEN] = driven,
            [NAVIGABLE_OPEN_PINNED] = pinned,
        };

        op = engine_notice_build("navigable.open", fields, NAVIGABLE_OPEN_N);
    }
    engine_host_notify(ctx, op);
    free(op);
    free(sandbox);
    free(opener_id);
}

/* `navigable.child` for a child navigable this agent created and holds (HTML §7.3.1.3), whose container is
   `container` in this document and whose initial about:blank has `origin`, with its creation sandboxing flag set
   and the creating path's marks (navigable_notice.h). */
static void navigable_announce_child(JSContext *ctx, uint32_t child, JSValueConst container, const Origin *origin,
                                     SandboxFlags flags, const char *provenance, const char *driven,
                                     const char *pinned)
{
    PermissionsPolicy *policy = document_permissions_policy_for_container(container, origin);
    char *container_policy = permissions_policy_serialize(policy);
    char *sandbox = sandbox_flags_serialize(flags);
    char *op;

    permissions_policy_free(policy);
    CHECK(container_policy != NULL && sandbox != NULL,
          "navigable: OOM stating a child navigable's §9.5 policy or §7.1.5 flag set for the zone");
    {
        const char *const fields[NAVIGABLE_CHILD_N] = {
            [NAVIGABLE_CHILD_CHILD] = world_doc_name(child),
            [NAVIGABLE_CHILD_CREATOR] = world_doc_name(document_doc(ctx)),
            [NAVIGABLE_CHILD_CONTAINER_POLICY] = container_policy,
            [NAVIGABLE_CHILD_SANDBOX_FLAGS] = sandbox,
            [NAVIGABLE_CHILD_PROVENANCE] = provenance,
            [NAVIGABLE_CHILD_DRIVEN] = driven,
            [NAVIGABLE_CHILD_PINNED] = pinned,
        };

        op = engine_notice_build("navigable.child", fields, NAVIGABLE_CHILD_N);
    }
    engine_host_notify(ctx, op);
    free(op);
    free(sandbox);
    free(container_policy);
}

/* A TOP-LEVEL traversable's navigation `navigation_id` whose response origin is another agent's, with §7.1.3.2
   having kept the browsing context: the incoming Document is created in a peer instance of this browsing
   context group, and once the zone seats it the navigable here becomes a remote one presenting it
   (navigable_provision.h). The record is navigable_notice.h's provision table under `navigable.navigate` — the
   address, what the load is evidence of, whose act it is, whether its path chose a witness, which document
   issued it (§7.4.2.2's sourceDocument) and the zone's held-response token, never the bytes: the trusted zone
   provisions from the response it holds, or loads the address for `-`, and derives the principal from its own
   load (SECURITY.md). A top-level traversable has no parent, container or ancestor list, and its environments'
   top-level creation URL is its own address, so the zone derives those rather than being sent them. */
static void nav_navigate_to_peer(JSContext *ctx, JSValueConst proxy, uint32_t navigation_id, uint32_t incoming,
                                 const char *url, const Origin *origin, SandboxFlags final_sandbox_flags, const char *provenance,
                                 const char *driven, const char *pinned, const char *issuer, const char *held,
                                 const char *method, const char *content_type, const char *body)
{
    char *op;

    DCHECK(url != NULL && *url && origin != NULL && !child_in_this_agent(origin),
           "a navigation was sent to a peer with no address, no origin, or an origin this agent hosts");
    DCHECK(provenance != NULL && *provenance,
           "a navigation was sent to a peer with no provenance — the zone decides whether to load it from that");
    DCHECK(driven != NULL && (!strcmp(driven, PENDING_DRIVEN_YES) || !strcmp(driven, PENDING_DRIVEN_NO)),
           "a navigation was sent to a peer with no drive mark — the zone's `actor` row reads it");
    DCHECK(pinned != NULL && (!strcmp(pinned, PENDING_PINNED_YES) || !strcmp(pinned, PENDING_PINNED_NO)),
           "a navigation was sent to a peer with no witness mark — the zone's navigation default reads it");
    DCHECK(issuer != NULL && *issuer,
           "a navigation was sent to a peer with no sourceDocument — the zone judges it by that document's record");
    DCHECK(held != NULL && *held && !strchr(held, '\t'),
           "a navigation was sent to a peer with no held-response token — the zone's `peer` answer names one, "
           "and a load that asked the zone nothing states `-`");
    /* The incoming Document's name is never adopted here: this agent does not host it (solver/world.h). */
    {
        /* §7.2.2.4's opener survives the navigation (only §7.1.3.2's swap severs it). This is the engine's
           claim; the zone provisions the peer's opener from its own record of who created the navigable. */
        JSValue opener = window_proxy_opener_navigable(ctx, proxy);
        char *opener_id = remote_object_encode(ctx, window_proxy_is(opener) ? opener : JS_NULL);
        char *sandbox = sandbox_flags_serialize(final_sandbox_flags);
        char clock[ENGINE_CLOCK_TOKEN_CAP];

        CHECK(opener_id != NULL && sandbox != NULL,
              "navigable: OOM naming a navigated navigable's §7.2.2.4 opener or sandboxing flags for the zone");
        engine_notice_clock(clock);
        /* The peer will hold a WindowProxy for an opener this agent hosts, so this document may not run its
           timelines out before the peer reads or posts to it (the create arm's rule for the same link). */
        if (window_proxy_is(opener) && !window_proxy_is_remote(opener)) engine_set_referenced(1);
        JS_FreeValue(ctx, opener);
        const char *const fields[NAVIGABLE_PROVISION_N] = {
            [NAVIGABLE_PROVISION_DOCUMENT] = world_doc_name(incoming),
            [NAVIGABLE_PROVISION_ADDRESS] = url,
            [NAVIGABLE_PROVISION_ORIGIN] = origin_serialized(origin),
            [NAVIGABLE_PROVISION_PROVENANCE] = provenance,
            [NAVIGABLE_PROVISION_DRIVEN] = driven,
            [NAVIGABLE_PROVISION_PINNED] = pinned,
            [NAVIGABLE_PROVISION_ISSUER] = issuer,
            [NAVIGABLE_PROVISION_OPENER] = opener_id,
            [NAVIGABLE_PROVISION_HELD] = held,
            [NAVIGABLE_PROVISION_CLOCK] = clock,
            [NAVIGABLE_PROVISION_METHOD] = method,
            [NAVIGABLE_PROVISION_CONTENT_TYPE] = content_type,
            [NAVIGABLE_PROVISION_BODY] = body,
            /* §7.4.2.1's target snapshot params' set (with the response's CSP-derived flags when the engine
               read the response), which the zone unions with its own record of the navigable's set. */
            [NAVIGABLE_PROVISION_SANDBOX_FLAGS] = sandbox,
        };

        op = engine_notice_build("navigable.navigate", fields, NAVIGABLE_PROVISION_N);
        free(sandbox);
        free(opener_id);
    }
    navigable_provision_ask(ctx, proxy, NAVIGABLE_COMMIT_TO_PEER, op, incoming, url, origin, navigation_id);
    free(op);
}

/* The child's Document, opened: the §7.5 subsection §7.4.5's computed type routes the response to, standing at its
   first item, or §7.4's initial about:blank parsed when there was no response. A real lexbor parse either way,
   because tree construction always produces <html><head><body> and a child whose body is missing is not a
   document a page can append to.
   Which parse it is, is §7.4.5's to decide ("Let type be the computed type of navigationParams's response"), and
   core/loader/document_load.h routes it: an HTML response to the HTML parser, an XML one to the XML parser. A
   NULL `computed_type` means there was no response (§7.4's initial about:blank, or an address whose fetch
   failed), which is an HTML document by §7.4 with the `EMPTY` skeleton below as its tree; a response that
   carried no `Content-Type` is not that, because MIME Sniffing §7 computed a type out of its bytes.
   The response's parse is declared shared: the Document already has its realm and is its navigable's active
   document, so its scripts run at their end tags, the flow filling it can fork, and §13.2.6's writes are captured
   (solver/dom_cow.h). The about:blank parse runs no page code and ends in this call, so its tree is private to it.
   §13.2.4.5's scripting flag is the Document's own (scripting_parser_mode): `dom` is its realm's active document
   by now, so a sandboxed document's parser has scripting disabled and parses `<noscript>` content as markup. */
static DocumentLoad *child_document_open(lxb_html_document_t *dom, const char *body, size_t body_len,
                                         const MimeType *computed_type, int encoding)
{
    HtmlScriptingMode scripting = scripting_parser_mode(lxb_dom_interface_node(dom));

    /* HTML §7.3.2.1 "Creating browsing contexts": the initial about:blank Document's mode is "quirks" and its
       tree is what "populate with html/head/body" appends, with no doctype. Chrome 155.0.8059.84 (headless, fresh
       profile) agrees for a srcless iframe: doctype null, compatMode BackCompat, children html{head, body}. The
       parse reaches both: no DOCTYPE token sets quirks mode (§13.2.6.4.1 'The "initial" insertion mode'). */
    static const char EMPTY[] = "<html><head></head><body></body></html>";
    DocumentLoad *load;

    DCHECK(dom != NULL, "a child navigable's §7.5 load was opened with no Document");
    DCHECK((body != NULL) == (computed_type != NULL),
           "a child navigable's Document was built from a response with only one of its two halves — MIME "
           "Sniffing §7's computed type is a fact about the same bytes, so bytes with no type is a load that "
           "skipped the sniff and a type with no bytes is one computed for another response");
    if (!body) {
        CHECK(html_parse_document(dom, DOM_PARSE_ROOT_PRIVATE, scripting,
                                  (const lxb_char_t *)EMPTY, sizeof EMPTY - 1) == LXB_STATUS_OK,
              "a child navigable's initial about:blank did not parse");
        return NULL;
    }
    load = document_load_begin(dom, DOM_PARSE_ROOT_SHARED, scripting, computed_type, encoding,
                               (const lxb_char_t *)body, body_len);
    CHECK(load != NULL,
          "a child navigable's response took an HTML §7.4.5 arm this build has no §7.5 loader for — the router has "
          "already named the subsection in a dev build, and in release this is where the navigation stops rather "
          "than handing the response to a parser that does not serve it");
    return load;
}

/* The decoded entity a load reads, shared by a fork's arms (each holds a reference through JSStepVisit's `shared`):
   lexbor's chunked tokenizer keeps pointers into the bytes until the parse ends, and both arms' positions name
   them, so they are never copied and never written. */
typedef struct {
    int refs;
    char *bytes;
    size_t len;
} NavEntity;

static void nav_entity_destroy(JSContext *ctx, void *p)
{
    NavEntity *e = p;

    (void)ctx;
    DCHECK(e != NULL && e->refs == 0, "a load's decoded entity was destroyed while an arm still reads it");
    free(e->bytes);
    free(e);
}

/* HTML §7.5.1 "Shared document creation infrastructure"'s create and initialize a Document object, in its own
 * order: the Document and its realm, §7.4.6.2's update the document for a navigation, and only then the parser
 * §7.5.2 "Loading HTML documents" creates and associates with it. So the door at a `script` end tag
 * (core/html/html_script.c) prepares the markup's own scripts in their realm, and a `<script>` the parser pauses
 * at runs before the bytes after it are tokenized.
 * Two callers, the two documents a navigable has: the load job, with the response §7.4 step 14 fetched and
 * `navigates` true (the navigable takes the Document as its active one), and `navigable_realm`, materializing
 * §7.4's initial about:blank with no response and moving no binding. Every argument is borrowed and read here:
 * nothing of it crosses a suspension, because the parse is the only part that does.
 * Returns the realm. `*out_load` is the load standing at its first item and `*out_entity` the decoded bytes it
 * reads (both owned by the caller), or both NULL for no response, whose about:blank is parsed and its parsed-tree
 * steps run before this returns. `time_origin` is the new environment's HR-TIME §4 time origin, or JS_UNDEFINED
 * for one created by this build (core/realm.h). */
static JSContext *nav_create(JSContext *ctx, uint32_t doc, const char *url, const char *top_level_url,
                             const Origin *origin, const Origin *top_level_origin,
                             OpenerPolicyValue opener_policy, bool navigates,
                             const char *body, size_t body_len,
                             const HeaderList *response_headers, const MimeType *computed_type,
                             SerializedPolicyContainer policy,
                             SerializedResponsePermissionsPolicy permissions_policy,
                             const char *about_base_url, SandboxFlags sandbox_flags,
                             bool is_iframe_srcdoc, JSValueConst nav_proxy, JSValueConst time_origin,
                             lxb_html_document_t **out_dom, DocumentLoad **out_load, NavEntity **out_entity)
{
    int encoding = -1;
    char *decoded = NULL, **xfo;
    size_t decoded_len = 0, n_xfo = 0;
    lxb_html_document_t *dom;
    JSContext *cctx;

    /* A realm this agent builds is a document of this agent's principal (§7.1.1), which is what lets the builder
       below be handed only a serialization of it. */
    DCHECK(origin != NULL && origin_same(origin, origin_agent()),
           "a realm was built for a document whose origin is not this agent's — an instance is an ORIGIN-KEYED "
           "agent cluster, so a cross-origin document is a second INSTANCE the host provisions and never a "
           "second realm in this heap");
    DCHECK(top_level_url != NULL && *top_level_url,
           "a child navigable's realm was asked for with no TOP-LEVEL CREATION URL — §8.1.3.5 reads it to "
           "decide whether the environment is a secure context, so the realm's platform surface depends on it");
    DCHECK(url != NULL,
           "a child navigable's Document was asked for with no ADDRESS — §7.5.1's creationURL is what "
           "`document.URL`, `location.href` and every relative URL this Document resolves are read off");
    DCHECK(g_realm_builder != NULL,
           "a same-origin child navigable was reached in an agent whose host declared no realm builder — a "
           "same-origin document is a second REALM in this heap, and only the host knows which platform "
           "surface a document of this build has; declare it with navigable_set_realm_builder");
    /* §7.1.5's sandboxed origin flag forces an opaque origin, which is same origin with nothing, so such a
       Document belongs to another instance; reaching here with it means §7.3.2.1 determined the origin from a
       different flag set than the one the Document is created with. */
    DCHECK(!(sandbox_flags & SANDBOX_ORIGIN),
           "a realm of THIS agent was built for a Document whose active sandboxing flag set has the sandboxed "
           "origin browsing context flag — §7.1.5 forces such a Document into a fresh OPAQUE origin, so it is a "
           "second INSTANCE the host provisions; the origin this call was handed came from a different flag set");
    /* §7.1.7's container is the operation's (§7.1.7's determine step for a load, §7.3.2.1's clone of the
       creator's for a materialized about:blank), so the caller states it. */
    DCHECK(serialized_policy_container_exists(policy),
           "a realm was built with no §7.1.7 POLICY CONTAINER — every Document is created with one, and CSP "
           "§2.2 gives its list a self-origin, so a Document without one resolves `'self'` against nothing");
    DCHECK(policy.embedder.endpoint != NULL && policy.embedder.report_only_endpoint != NULL,
           "a §7.1.4 EMBEDDER POLICY reached §7.5.1's creation with a null endpoint — the section spells an "
           "absent endpoint as the EMPTY STRING, so a null is a second absence with no meaning");
    DCHECK(out_dom != NULL && out_load != NULL && out_entity != NULL, "§7.5.1's creation was given nowhere to "
                                                                      "hand the Document and its load");

    /* HTML §13.2.3.2 "Determining the character encoding", then §13.2.3.1's decode, by the one component every
       entry that builds a Document from a response calls (core/loader/document_load_decode.h). Step 6's container
       document is `ctx`'s, the realm performing this navigation, same-origin by the assert above. */
    if (body)
        encoding = document_load_decode(&decoded, &decoded_len, response_headers, body, body_len,
                                        document_encoding(ctx));
    dom = dom_document_create();
    /* What fills the heap when this fires is usually not documents: read the realm census beside it. */
    CHECK(dom != NULL,
          "OOM creating a child navigable's Document — CHECK the result document's `_heap.childRealms`, "
          "`childRealmsMade` and `childRealmsPeak` TOGETHER: `childRealms` is the live count, `childRealmsMade` is "
          "monotone and `childRealmsPeak` the high-water live. MADE 0: this component built nothing and the "
          "memory is elsewhere in the run. MADE HIGH AND PEAK LOW: realms are churn, so look at what the churn "
          "allocates outside the realm. PEAK EQUAL TO MADE: no realm was ever reclaimed, and the question is what "
          "still names them — HTML §7.5.10 \"Destroying documents\" step 7 (core/frame/window_proxy.c's "
          "window_proxy_set_destroyed) is what lets a navigable's Document go");
    /* The builder is handed this creation's facts (§7.5.1's table: the address, the container, the flags, §7.4's
       about base URL), which this component decides and the host only carries; §2.4.3's base URL must be on the
       record before §4.2.3's freeze and §4.8.5's iframe walk read it. DOM §4.5's type is §7.4.5's arm, or
       §7.3.2.1's constant for the initial about:blank. */
    cctx = g_realm_builder(JS_GetRuntime(ctx), dom, url, top_level_url, origin_serialized(origin),
                           computed_type ? document_load_kind(computed_type) : document_kind_initial_about_blank(),
                           policy, permissions_policy, sandbox_flags, doc, nav_proxy,
                           about_base_url && *about_base_url ? about_base_url : NULL, is_iframe_srcdoc,
                           time_origin);
    CHECK(cctx != NULL, "the host's realm builder produced no realm for a same-origin child navigable");
    /* One owner for the tree, decided as document_new decides it: the running flow's delta, or the realm. */
    if (!dom_cow_note_created_document(dom)) document_own_active_tree(cctx, dom);
    /* §13.2.3.2's answer and §7.7's X-Frame-Options input onto the Document they are about, which the builder
       has just created; -1 is no response, whose encoding is DOM §4.5's utf-8 default already on the record. */
    if (encoding >= 0) document_set_encoding(cctx, encoding);
    xfo = response_headers ? header_list_get_decode_split(response_headers, "x-frame-options", &n_xfo) : NULL;
    document_state_x_frame_options(cctx, xfo, n_xfo);
    header_values_free(xfo, n_xfo);
    CHECK(RealmList_grow(&g_realms, (size_t)g_realms_n + 1), "navigable: OOM recording a child realm");
    *RealmList_at(&g_realms, (size_t)g_realms_n++) = cctx;
    g_realms_made++;
    if (g_realms_n > g_realms_peak) g_realms_peak = g_realms_n;
    DCHECK(g_realms_n <= g_realms_peak && g_realms_peak <= g_realms_made,
           "a child realm was recorded and this component's census came out inconsistent — the live count can "
           "never exceed the high-water it just set, and that high-water can never exceed the monotone total, so "
           "the list gained a member through a path that is not this one");
    /* §7.4.6.2's update the document, with §7.5.1's opener policy row (§7.4.5's responseCOOP): the navigable
       presents the Document before its parse begins, which is what makes the document's name resolve to this
       realm (solver/engine.c's doc_realm) for every program the parse prepares. */
    if (navigates) {
        window_proxy_navigate(ctx, nav_proxy, cctx, doc, url, top_level_url, top_level_origin, origin,
                              opener_policy);
        /* …whose step 7.5.3 initializes a top-level Document's navigation API entries now that the navigable
           presents it: at the install it was not yet active, so its entries and events were disabled. */
        if (window_proxy_is_top_level(nav_proxy)) session_history_new_document_activated(cctx);
    }
    *out_dom = dom;
    *out_entity = NULL;
    *out_load = child_document_open(dom, body ? decoded : NULL, decoded_len, computed_type, encoding);
    if (*out_load) {
        NavEntity *e = lexbor_malloc(sizeof *e);

        CHECK(e != NULL, "navigable: OOM holding a load's decoded entity");
        e->refs = 1;
        e->bytes = decoded;
        e->len = decoded_len;
        *out_entity = e;
    } else {
        free(decoded);
        /* HTML §13.2.6's steps for the elements the about:blank parse inserted. */
        document_parsed_unstepped(cctx, dom);
    }
    /* The builder's reference is handed to the navigable: what holds the realm afterwards is its own graph (the
       WindowProxy holds the child's Window, whose C function objects each hold the realm). */
    DCHECK(JS_ContextRefCount(cctx) > 1,
           "a child realm was built holding nothing but the builder's own reference — its own function objects "
           "are what keep a realm alive, and a realm with none of them is not a realm this agent can hand to a "
           "navigable");
    JS_FreeContext(cctx);
    return cctx;
}

/* THE ONE-CALL FORM, for `proxy_realm` materializing §7.4's initial about:blank, whose markup is a constant of
   this build. A response is the load job's: its parse is O(document) and is stepped by the machine that parks. */
JSContext *navigable_realm(JSContext *ctx, uint32_t doc, const char *url, const char *top_level_url,
                           const Origin *origin, JSValueConst nav_proxy, const char *body, size_t body_len,
                           const char *content_type, const MimeType *computed_type,
                           SerializedPolicyContainer policy,
                           const char *about_base_url, SandboxFlags sandbox_flags, JSValueConst created)
{
    lxb_html_document_t *dom;
    DocumentLoad *load;
    NavEntity *entity;
    JSContext *cctx;

    (void)body; (void)body_len; (void)content_type; (void)computed_type;
    DCHECK(body == NULL && body_len == 0 && content_type == NULL && computed_type == NULL,
           "a Document was created from a RESPONSE through the one-call realm entry — §7.4.5's response arm is "
           "the load job's, which fills the parse one item at a time on the far side of however many "
           "suspensions the frontier asks for");
    /* No response, so no §9.1 header values (§9.1 step 3's empty map), and not an iframe srcdoc document, whose
       §4.8.5 arm navigates with a document resource. `created` is the navigable's creation moment, which is
       §7.3.2.1's navigation start time for its initial about:blank. */
    cctx = nav_create(ctx, doc, url, top_level_url, origin, NULL, OPENER_POLICY_UNSAFE_NONE, /*navigates*/false,
                      NULL, 0, NULL, NULL, policy, serialized_response_permissions_policy(NULL, NULL),
                      about_base_url, sandbox_flags, /*is_iframe_srcdoc*/ false, nav_proxy, created,
                      &dom, &load, &entity);
    DCHECK(load == NULL && entity == NULL,
           "§7.4's initial about:blank was opened as a load with items left to fill — its markup is a constant of "
           "this build, parsed whole inside the creation");
    return cctx;
}

/* §7.4 STEP 14's NAVIGATE IS A SCHEDULED WORK ITEM, and it has to be one because NOT ONE of its three callers
 * can wait. §4.8.5's iframe insertion runs inside the tree-construction steps, which are plain C with no flow
 * to suspend; `window.open()` hands back a WindowProxy at its own call site; §4.6.3's activation behaviour runs
 * inside a dispatch. The spec says the same thing from the other end — `open()` RETURNS before the destination
 * loads, and a page that reads `contentDocument` in the creating turn sees the initial about:blank rather than
 * where the frame is going.
 *
 * SO THE LOAD IS A JOB, which in this engine is a call-root FLOW: preemptible, forkable, parkable. That last
 * one is the point, and it is what the fetch needs. §7.4 step 14 FETCHES the destination, the network belongs
 * to the host, and §7.4.2.2 step 24.9 fetches in parallel — so the job asks `document.fetch<TAB><provenance><TAB><url>`
 * without blocking and ends, other tasks run meanwhile, and the response is a task of the same machine. That is
 * why none of the three callers could have done this themselves: each of them is a place where nothing can
 * suspend, and the job is a place where everything can.
 *
 * A host that does not answer leaves the flow owed, which is the honest state and a visible one — the
 * navigable exists, named and counted, showing the document it had. The alternative this replaced was a
 * SYNCHRONOUS fetcher the host installed, which only a host with a synchronous network could implement: the
 * product host's network is the trusted zone's and parks on every request, so it installed none and a DCHECK
 * fired the moment anything navigated. One shape now serves both, because it is the shape every other
 * host-owed answer in this engine already has.
 *
 * ONE OPERATION, AND THE JOB CARRIES ITS DESTINATION. The job is handed the ADDRESS and the ORIGIN it is
 * loading, never the ones already on the proxy: a navigation's destination is not the navigable's current
 * address, and a first version of this read the address off the proxy whenever the proxy had no realm yet.
 * That is right for §7.4's create — the navigable's address IS the destination there — and silently WRONG for
 * §7.1's choose-an-existing-navigable, where `window.open("post-to-top.html","iExist")` navigates a srcless
 * `<iframe name=iExist>` whose own address is about:blank and whose realm nothing has touched. The destination
 * was discarded and the navigable materialized empty; the test timed out waiting for a message from a document
 * that was never loaded. The address travels with the job.
 *
 * A navigation supersedes its navigable's document (§7.4.2.2), so the Document a fetch creates gets a new name,
 * minted when the fetch is asked so the zone records its response under it — the world registry names documents
 * rather than navigables, and a flow parked in the superseded one must still be able to say where it is. Only a
 * destination that fetches nothing into a navigable with no realm yet takes the name §7.4 minted and adopted
 * when it created the navigable. Either way the realm is built at the job's address and all five facts of the
 * binding move together.
 *
 * THE CALLEE IS MINTED IN THE ENQUEUING REALM. A C function runs in the realm that DEFINED it, and this one
 * reads §7.2.6's inherited policy off `ctx` — one held in a static would clone the wrong document's. */
typedef struct {
    JSStepHdr hdr;
    /* The decoded response every arm's parse reads, and this arm's parse of the Document §7.5.1 created at the
       response (core/loader/document_parse_task.h), whose realm owns it. The parse's load is NULL before the
       response and after §13.2.7, and NULL throughout for a destination with no response. */
    NavEntity *entity;
    DocumentParseTask parse;
    DocumentAbortRun abort;   /* §7.4.2.2 step 24.3's abort, which fires `readystatechange` in place */
} NavLoadState;

/* WHERE THIS MACHINE RESTS. It is §7.4 step 14's load as a JOB, and it rests in TWO places because the
   standard's own §7.4.5 hands off to a §7.5 subsection whose work is O(DOCUMENT). The wait for the host's
   answer is no rest of this machine: the job task asks and ends, and the response task enters the first stage
   with the answer as its argument.
   THE SECOND STAGE IS A STAGE PER ITEM AND NOT A SPAN, which is JSTrampStepDef.steps' own rule: "a span over
   anything of the PAGE'S SIZE (a list, a tree, a string, a collection, a PARSE) is not a range at all: it is a
   stage per step, and the stage that walks returns JS_STEP_YIELD at every turn, so the scheduler is ASKED at
   each one and answers from the frontier rather than from the algorithm". It used to be inside the first
   stage, which made that stage a declaration this machine could not keep: a response-sized parse with no rest
   point in it, inside a flow's slice, unpreemptible and unparkable. */
#define NAV_LOAD_ALGORITHM "HTML §7.4 step 14's load"
#define NAV_LOAD_STAGES(X) \
    X(NAV_LOAD_ABORT, "HTML §7.4.2.2 \"Beginning navigation\" step 24.3's global task (abort a document and its " \
                      "descendants given navigable's active document)") \
    X(NAV_LOAD_FETCH, "HTML §7.4 step 14 → §7.4.5 populate a session history entry (fetch the destination, " \
                      "then §7.1.7's policy container, §7.1.3's opener policy, and OPEN §7.5.1's create and " \
                      "initialize a Document object over the response)") \
    X(NAV_LOAD_CREATE, "HTML §7.5.2 \"Loading HTML documents\" / §7.5.3 \"Loading XML documents\" / §7.5.4 " \
                       "\"Loading text documents\" (fill the parser's input byte stream with the fetched " \
                       "bytes, one item per step), then §13.2.7 \"The end\"") \
    X(NAV_LOAD_RUN, "HTML §13.2.6.4.8 'The \"text\" insertion mode' (immediately execute the script element the " \
                    "parser paused after, with the insertion point just before the next input character)")
enum { NAV_LOAD_STAGES(JS_STEP_STAGE_ENUM) };
static const char *const NAV_LOAD_STEPS[] = { NAV_LOAD_STAGES(JS_STEP_STAGE_LABEL) NULL };

/* WHAT §7.4 STEP 14's JOB CARRIES, NAMED ONCE FOR BOTH OF ITS ENDS — the writer is navigable_load_enqueue and
   the reader is js_nav_load_step below, and until this list existed the two agreed by counting. THE COUNT IS
   THE LAST MEMBER, so the array the enqueue declares, the argc it passes and the highest slot the step reads
   are ONE declaration: an argument added here reaches all three, and an argument added to only one of them
   does not compile. That is the construction CLAUDE.md §Fix-the-ROOT asks for in place of the assertion this
   replaces — the state is impossible rather than checked.
   THE INCIDENT IT CLOSES, KEPT WITHOUT ITS COORDINATES: a slot was added to the writer and to the reader and
   NOT to the array's declared size, so the last assignment wrote one JSValue past the end of a stack array and
   the enqueue then read past it too. `-Warray-bounds` names exactly that and this build silences it (see
   build.mjs's quiet list), so nothing between the edit and the crash could see it. A hand-written extent and a
   hand-written enumeration are two copies of one number, and the one that drifts is the extent, because it is
   the copy no reader of the record ever looks at. */
enum {
    NAV_LOAD_ARG_PROXY,                        /* the WindowProxy being navigated */
    NAV_LOAD_ARG_URL,                          /* §7.4.5's ENTRY'S URL — the address this job was enqueued with */
    NAV_LOAD_ARG_INITIATOR_ORIGIN,             /* §7.4.2.2's initiatorOriginSnapshot, as a handle */
    NAV_LOAD_ARG_CSP,                          /* §7.1.7's clone of the initiator's container: its CSP text */
    NAV_LOAD_ARG_CSP_REPORT_ONLY,              /* …and that list's report policies, "" for none */
    NAV_LOAD_ARG_SELF_ORIGIN,                  /* …and CSP §2.2's self-origin that list is paired with */
    NAV_LOAD_ARG_ABOUT_BASE,                   /* §7.4.5's aboutBaseURL, or JS_NULL for a destination that fetches */
    NAV_LOAD_ARG_COEP,                         /* §7.1.4's four items of that same container, as §7.1.4's tokens */
    NAV_LOAD_ARG_COEP_ENDPOINT,
    NAV_LOAD_ARG_COEP_REPORT_ONLY,
    NAV_LOAD_ARG_COEP_REPORT_ONLY_ENDPOINT,
    NAV_LOAD_ARG_INTEGRITY,                    /* SRI §3.8's item of that container */
    NAV_LOAD_ARG_REFERRER_POLICY,              /* …its referrer policy item, or JS_NULL for none stated */
    NAV_LOAD_ARG_DOCUMENT_RESOURCE,            /* §7.4.2.2's documentResource: §4.8.5's srcdoc text, a POST
                                                  resource as [ArrayBuffer body, content-type], or JS_NULL */
    NAV_LOAD_ARG_REQUEST_REFERRER_POLICY,      /* §7.4.2.2's referrerPolicy: the document state's request one */
    NAV_LOAD_ARG_INITIATOR_DOCUMENT,           /* §7.4.2.2's sourceDocument, by its world document name */
    NAV_LOAD_ARG_SANDBOX_FLAGS,                /* §7.4.2.1's targetSnapshotParams' sandboxing flags (uint32) */
    NAV_LOAD_ARG_NAVIGATION_ID,                /* §7.4.2.2's navigationId, which the navigable's ongoing
                                                  navigation (§7.4.2.5) was set to when the load was enqueued */
    NAV_LOAD_ARG_INCOMING_DOCUMENT,            /* the incoming Document's world name, minted when the fetch is
                                                  asked and stated on it; JS_NULL until then */
    NAV_LOAD_ARG_COUNT
};

/* The job's operand `i`, borrowed. Both entries of the machine are closures over the same captures: the job
   task, called with nothing, and the response task, called with the trusted zone's answer. */
static JSValueConst nav_load_arg(const NavLoadState *s, int i)
{
    DCHECK(i >= 0 && i < NAV_LOAD_ARG_COUNT, "a document load's operand was read past the job's captures");
    return JS_StepClosureData(&s->hdr, i);
}

/* Whether this entry is the response task: the delivery calls the closure with the answer as its one argument. */
static bool nav_load_responded(const NavLoadState *s)
{
    DCHECK(s->hdr.argc <= 1, "a document load closure was called with more than the response it is delivered");
    return s->hdr.argc == 1;
}

/* The target snapshot params' sandboxing flags the operation that began this load took (§7.4.2.1), which §7.4.5's
   finalSandboxFlags unions with the response's CSP-derived set. */
static SandboxFlags nav_load_sandbox_flags(JSContext *ctx, const NavLoadState *s)
{
    uint32_t flags = 0;

    CHECK(JS_ToUint32(ctx, &flags, nav_load_arg(s, NAV_LOAD_ARG_SANDBOX_FLAGS)) == 0,
          "navigable: the document-load job's sandboxing flags could not be read");
    return (SandboxFlags)flags;
}

/* §7.4.2.2's navigationId the job was enqueued with. */
static uint32_t nav_load_navigation_id(JSContext *ctx, const NavLoadState *s)
{
    uint32_t id = 0;

    CHECK(JS_ToUint32(ctx, &id, nav_load_arg(s, NAV_LOAD_ARG_NAVIGATION_ID)) == 0,
          "navigable: a document load's navigation ID would not convert");
    DCHECK(id != 0, "a document load carries no navigation ID — navigable_load_enqueue states one");
    return id;
}

static int g_nav_load_stepid = -1;

/* The response task's callee: a fresh closure of this machine over the running job's captures, so the response
   re-enters at its fetch stage with every operand the job was enqueued with. */
static JSValue nav_load_response_closure(JSContext *ctx, const NavLoadState *s, uint32_t incoming)
{
    JSValueConst data[NAV_LOAD_ARG_COUNT];
    JSValue fn, name = JS_NewString(ctx, world_doc_name(incoming));

    CHECK(!JS_IsException(name), "navigable: OOM naming the incoming Document on the load's response task");
    DCHECK(JS_IsNull(nav_load_arg(s, NAV_LOAD_ARG_INCOMING_DOCUMENT)),
           "a document load asked its fetch twice — the job task mints the incoming Document's name once");
    for (int i = 0; i < NAV_LOAD_ARG_COUNT; i++) data[i] = nav_load_arg(s, i);
    data[NAV_LOAD_ARG_INCOMING_DOCUMENT] = name;
    fn = JS_NewStepClosure(ctx, g_nav_load_stepid, 1, NAV_LOAD_ARG_COUNT, data);
    JS_FreeValue(ctx, name);
    CHECK(!JS_IsException(fn), "the document load's response task could not be allocated");
    return fn;
}

/* The incoming Document the fetch named, on the response task. */
static uint32_t nav_load_incoming(JSContext *ctx, const NavLoadState *s)
{
    const char *name = JS_ToCString(ctx, nav_load_arg(s, NAV_LOAD_ARG_INCOMING_DOCUMENT));
    uint32_t doc;

    DCHECK(nav_load_responded(s) && JS_IsString(nav_load_arg(s, NAV_LOAD_ARG_INCOMING_DOCUMENT)),
           "a document load read its incoming Document outside the response task its fetch named one on");
    CHECK(name != NULL, "navigable: OOM reading the incoming Document's name off the load's response task");
    doc = world_doc_intern(name);
    JS_FreeCString(ctx, name);
    return doc;
}

/* HTML §7.4.5 "Populating a session history entry"'s create navigation params by fetching: the request's
 * destination is "document", set to "navigable's container's local name" when `container` (an element's wrapper,
 * or JS_NULL) is one. Owned. */
static char *nav_container_destination(JSValueConst container)
{
    char *dest;

    if (JS_IsNull(container)) {
        dest = reclaim_strdup("document");
    } else {
        lxb_dom_node_t *n = node_of(container);
        const lxb_char_t *name;
        size_t len = 0;

        DCHECK(n != NULL && n->type == LXB_DOM_NODE_TYPE_ELEMENT,
               "§7.3.1.3's container of a navigable is not an element — the create that records it is handed "
               "the element itself");
        name = lxb_dom_element_local_name(lxb_dom_interface_element(n), &len);
        dest = reclaim_strndup((const char *)name, len);
    }
    CHECK(dest != NULL, "navigable: OOM spelling §7.4.5's request destination");
    DCHECK(fetch_is_destination_type(dest),
           "§7.4.5 set a navigation request's destination to a container local name that Fetch §2.2.5 does not "
           "enumerate — a navigable container is an iframe, frame, object or embed element");
    return dest;
}

/* That destination for the navigable `proxy` is loading, read at the fetch because §7.3.1.3's container relation
   is per flow. Owned. */
static char *nav_request_destination(JSContext *ctx, JSValueConst proxy)
{
    JSValue container = window_proxy_container(ctx, proxy);
    char *dest = nav_container_destination(container);

    JS_FreeValue(ctx, container);
    return dest;
}

/* The same request's referrer policy as Fetch §4.1 "Main fetch" leaves it: `request`, the entry's document state's
 * request referrer policy (§7.4.2.2's referrerPolicy), replaced when it is "" by `item`, the request's policy
 * container's, which §7.4.5 makes sourceSnapshotParams's source policy container: the initiator's clone. `item` is
 * NULL for a container created from no response, which §7.1.7 gives the default referrer policy. The result may
 * be "", a container stating none. Owned. */
static char *nav_main_fetch_referrer_policy(const char *request, const char *item)
{
    char *out = reclaim_strdup(*request ? request : item ? item : "strict-origin-when-cross-origin");

    CHECK(out != NULL, "navigable: OOM spelling §7.4.5's request referrer policy");
    DCHECK(fetch_is_referrer_policy(out), "§7.4.5's request referrer policy is not a Referrer Policy §3 policy");
    return out;
}

/* nav_main_fetch_referrer_policy over the load job's two slots. Owned. */
static char *nav_request_referrer_policy(JSContext *ctx, const NavLoadState *s)
{
    JSValueConst req = nav_load_arg(s, NAV_LOAD_ARG_REQUEST_REFERRER_POLICY);
    JSValueConst item = nav_load_arg(s, NAV_LOAD_ARG_REFERRER_POLICY);
    const char *r, *c = NULL;
    char *out;

    DCHECK(JS_IsString(req), "a document load carried no request referrer policy — navigable_load_enqueue "
                             "puts §7.4.2.2's referrerPolicy on every job");
    r = JS_ToCString(ctx, req);
    CHECK(r != NULL, "navigable: OOM taking §7.4.2.2's referrer policy off the load job");
    if (JS_IsString(item)) {
        c = JS_ToCString(ctx, item);
        CHECK(c != NULL, "navigable: OOM taking the initiator's referrer policy off the load job");
    }
    out = nav_main_fetch_referrer_policy(r, c);
    if (c) JS_FreeCString(ctx, c);
    JS_FreeCString(ctx, r);
    return out;
}

/* HTML §7.1.4.2 "Embedder policy checks"' STEPS 1 AND 2 — the half of check-a-navigation-response's-adherence-
 * to-its-embedder-policy that is about the NAVIGABLE — and then the check itself, which is §7.1.4's
 * (core/frame/embedder_policy.h states why the algorithm is split exactly here).
 *
 * BOTH READS HAPPEN AT THE CHECK, OFF THE NAVIGABLE THE STANDARD HANDS THE ALGORITHM, and neither is taken
 * from the job. That is the one thing to get right here. The load job carries an INITIATOR's policy container
 * — §7.1.7's clone, whose owner the OPERATION decides — and reading its embedder policy as parentPolicy would
 * be right for every navigation a parent starts in its own frame and WRONG for `frames[0].location = …` or a
 * `target`ed form, where the initiator is a third document and the container document is whoever's element
 * presents this navigable. §7.1.4.2 dereferences the navigable, so the answer is the container document THIS
 * MOMENT: an arm of a fork that removed the `<iframe>` reaches no container at all, and its sibling still does,
 * out of the one per-flow relation window_proxy_container already answers.
 *
 * WHAT THE NAVIGABLE'S OWN STATE DECIDES IS EXACTLY THIS — which tree it hangs in — and nothing about the
 * response, which is why the response's policy arrives as an argument from the frame that fetched it. */
static void nav_check_embedder_policy_adherence(JSContext *ctx, JSValueConst proxy,
                                                SerializedEmbedderPolicy response_policy)
{
    JSValue parent_nav, container;
    const lxb_dom_node_t *n;
    const PolicyContainer *container_policy;
    bool adheres;

    /* Step 1: "If navigable is not a child navigable, then return true." §7.3.1.3 "Child navigables" defines
       the term over the PARENT — a navigable "is a child navigable", "which means that its parent is non-null"
       — not over the container, so this is asked of the parent link. The two agree for everything §7.3 creates
       (§7.3.1.3's create-a-new-child-navigable is the only algorithm handed an element, and §7.3.1.7 step 8's
       auxiliary navigable is a top-level traversable nested through nothing), and asking the one the definition
       names is what keeps them from having to. */
    parent_nav = window_proxy_parent_navigable(ctx, proxy);
    if (!window_proxy_is(parent_nav)) {
        JS_FreeValue(ctx, parent_nav);
        return;
    }
    JS_FreeValue(ctx, parent_nav);
    /* Step 2: "Let parentPolicy be navigable's CONTAINER DOCUMENT's policy container's embedder policy."
       §7.3.1.3's container document is "navigable's container's node document" — the active document of the
       navigable this one is nested in, reached through the element rather than through the parent navigable
       because that is what the definition says and because the element is what a per-flow detach clears. */
    container = window_proxy_container(ctx, proxy);
    DCHECK(!JS_IsNull(container),
           "§7.1.4.2 step 2 needs the CONTAINER DOCUMENT of a navigable whose parent is non-null, and "
           "§7.3.1.3's container reads back null — a child navigable IS the content navigable of its container, "
           "so the two halves of that sentence have come apart. Either §7.3.1.6's destroy-a-child-navigable "
           "severed the relation and this navigation is being populated into a destroyed navigable, or a child "
           "navigable was created somewhere that did not record its element (core/frame/navigable.c's create is "
           "the one writer)");
    n = node_of(container);
    /* The node belongs to the container document's tree and not to the wrapper, so it outlives the reference
       released here — an element that is a navigable's container is by definition still in that tree. */
    JS_FreeValue(ctx, container);
    DCHECK(n != NULL && n->type == LXB_DOM_NODE_TYPE_ELEMENT && n->owner_document != NULL,
           "§7.3.1.3's container of a navigable is a NAVIGABLE CONTAINER ELEMENT in a document, and what this "
           "navigable holds is not one — the create that records it is handed the element itself, so anything "
           "else is a slot written by something that is not that algorithm");
    container_policy = document_policy_of(n->owner_document);
    DCHECK(container_policy != NULL,
           "§7.1.4.2 step 2 read the policy container of a navigable's CONTAINER DOCUMENT and there is none — "
           "§7.1.7 gives every Document a policy container, initially a new one holding a new embedder policy, "
           "so an absent one is a Document created by a path that did not state it rather than a document "
           "without policies");
    adheres = embedder_policy_check_navigation_response(
                  serialized_embedder_policy_of(policy_container_embedder(container_policy)), response_policy);
    /* §7.1.4.2's own steps QUEUE before they answer, so the call is not side-effect-free and must not stand
       inside a DCHECK's condition — a release build compiles the condition away and the check would then never
       run at all. It is made here, unconditionally, and its answer is read below. */
    (void)adheres;
    /* §7.1.4.2 step 6's FALSE, which §7.4.5 turns into a blocked navigation: "set entry's document state's
       document to the result of creating a document for INLINE CONTENT THAT DOESN'T HAVE A DOM … make document
       unsalvageable given … \"navigation-failure\"". None of that exists here — §7.5.7 is named by
       core/loader/document_load_type.c's DOC_LOAD_EXTERNAL arm and built by nothing — so a false answer would
       otherwise fall through to child_document below and load the frame a browser refuses.
       IT SITS BEHIND THE CRASH INSIDE THE CHECK, and that is §7.1.4.2's own order rather than dead code: step 5
       queues the enforce report before step 6 returns, so whoever builds Reporting arrives here next. */
    DCHECK(adheres,
           "HTML §7.4.5 \"Populating a session history entry\" BLOCKS this navigation — §7.1.4.2's check a "
           "navigation response's adherence to its embedder policy returned false, because the container "
           "document enforces a `Cross-Origin-Embedder-Policy` compatible with cross-origin isolation and this "
           "response opted into none. The navigable must get §7.5.7 \"Loading a document for inline content "
           "that doesn't have a DOM\"'s Document instead of the response's, marked unsalvageable with "
           "\"navigation-failure\", with the reserved environment discarded — build that error Document as a "
           "value this load carries, the same shape §7.4.5's network-error arm above still needs");
}

/* The provenance, drive mark and witness mark of a record this job writes: a request, a navigation into a peer,
   §7.1.3.2's swap record. Each is an act of the running flow's path at that instant, as an XHR send is: §7.4.2.2
   step 24 makes the request in parallel only after step 24.1's check if unloading is canceled has run a task
   on the navigable's event loop, so a timeline forked between the navigate and this job makes the request on
   its own path, and the zone answers one identical to the unforced run's from that answer's record. The words
   are engine.h's static tokens. */
typedef struct {
    const char *provenance, *driven, *pinned;
} NavMarks;

static NavMarks nav_path_marks(void)
{
    DCHECK(flow_running() != NULL,
           "a document load wrote a record with no flow standing — the load job is a task, a task runs on a "
           "scheduler flow, and the record states that flow's path");
    return (NavMarks){ engine_provenance_of_running_path(), engine_driven_token(engine_driven_of_running_path()),
                       engine_path_pinned_token() };
}

/* HTML §7.4.5 step 6's POST resource of the load job `s`, as the records that carry it state it: `*ctype` its
   request content-type and `*b64` its request body as RFC 4648 §4 base64, or both NULL for a job with none. The
   caller frees `*ctype` with JS_FreeCString and `*b64` with free. */
static void nav_post_resource(JSContext *ctx, const NavLoadState *s, const char **ctype, char **b64)
{
    JSValueConst res = nav_load_arg(s, NAV_LOAD_ARG_DOCUMENT_RESOURCE);
    JSValue pb, pt;
    size_t blen = 0;
    uint8_t *bytes;

    *ctype = NULL;
    *b64 = NULL;
    if (!JS_IsArray(res)) return;
    pb = JS_GetPropertyUint32(ctx, res, 0);
    pt = JS_GetPropertyUint32(ctx, res, 1);
    bytes = JS_GetArrayBuffer(ctx, &blen, pb);
    DCHECK(bytes != NULL || blen == 0, "a POST resource's body is not the ArrayBuffer the enqueue wrote");
    DCHECK(JS_IsString(pt), "a POST resource's content-type is not the string the enqueue wrote");
    *ctype = JS_ToCString(ctx, pt);
    *b64 = lexbor_malloc(JS_Base64EncodedSize(blen) + 1);
    CHECK(*ctype != NULL && *b64 != NULL, "navigable: OOM taking §7.4.5's POST resource off the load job");
    (*b64)[JS_Base64Encode(*b64, JS_Base64EncodedSize(blen) + 1, bytes, blen)] = '\0';
    JS_FreeValue(ctx, pt);
    JS_FreeValue(ctx, pb);
}

/* Hands a top-level traversable's load whose response is another origin's (`origin`) to that origin's
   instance, with the running path's marks (nav_path_marks), the job's sourceDocument and the sandboxing `flags`
   known here. `held` is the zone's token for the response it already fetched for this load, or `-` when the
   zone is to load `addr` for the destination's instance; either way under the zone's own record. */
static void nav_load_to_peer(JSContext *ctx, NavLoadState *s, JSValueConst proxy, const char *addr,
                             const Origin *origin, SandboxFlags flags, const char *held)
{
    const NavMarks m = nav_path_marks();
    const char *iss = JS_ToCString(ctx, nav_load_arg(s, NAV_LOAD_ARG_INITIATOR_DOCUMENT));

    CHECK(iss != NULL, "navigable: OOM taking the sourceDocument off a load whose Document is another origin's");
    DCHECK(window_proxy_is_top_level(proxy),
           "a NESTED navigable's navigation went to another origin, and a nested navigable's Document moving to a "
           "peer is not built: the record naming the address with §7.1.7's container, §8.1.3.1's pair, §7.3.1.3's "
           "parent and §9.5's container answer, the nested form of window_proxy_navigate_to_peer, and its host "
           "route");
    /* The request the zone makes for `-`, §7.4.5 step 6's POST resource included; a held response's load is the
       zone's own record, so its record restates no request. */
    const char *ctype = NULL;
    char *b64 = NULL;

    /* The incoming Document's name, minted from the document it supersedes: the one the fetch stated, or a new
       one for a destination that fetched nothing. */
    const uint32_t incoming = JS_IsNull(nav_load_arg(s, NAV_LOAD_ARG_INCOMING_DOCUMENT))
                                  ? world_mint_doc(window_proxy_doc(proxy))
                                  : nav_load_incoming(ctx, s);

    if (!strcmp(held, "-")) nav_post_resource(ctx, s, &ctype, &b64);
    nav_navigate_to_peer(ctx, proxy, nav_load_navigation_id(ctx, s), incoming, addr, origin, flags, m.provenance,
                         m.driven, m.pinned, iss, held, strcmp(held, "-") ? "-" : ctype ? "POST" : "GET", ctype ? ctype : "",
                         strcmp(held, "-") || !b64 ? "-" : b64);
    free(b64);
    if (ctype) JS_FreeCString(ctx, ctype);
    JS_FreeCString(ctx, iss);
}

/* §7.4 step 14's request as the zone is asked for it, owned (free()): `document.fetch<TAB><document><TAB>
   <provenance><TAB><driven><TAB><pinned><TAB><destination><TAB><referrer policy><TAB><method><TAB><content-type><TAB>
   <body><TAB><url>`, the address last, as on the pending line, so the URL is the remainder. The document is
   `incoming`, the name of the Document this navigation creates if its response is this agent's, minted by the
   caller from the navigable's active document so the zone records the response's policies under it
   (host/src/requests.rs); a navigation supersedes its navigable's document, so the name is always new. The marks
   are the running path's (nav_path_marks); the destination and referrer policy are §7.4.5's request's. The method,
   content-type and body are §7.4.5 step 6's: `GET`, the empty string and `-` without a POST resource, else `POST`,
   its request content-type and its request body as RFC 4648 §4 base64. `addr` is the address, or an unknown's
   display shape. */
static char *nav_load_fetch_op(JSContext *ctx, const NavLoadState *s, JSValueConst proxy, const char *incoming,
                               const char *addr)
{
    const NavMarks m = nav_path_marks();
    char *dest = nav_request_destination(ctx, proxy);
    char *refpol = nav_request_referrer_policy(ctx, s);
    const char *ctype = NULL;
    char *b64 = NULL;
    char *op;

    nav_post_resource(ctx, s, &ctype, &b64);                                           /* §7.4.5 step 6 */
    op = lexbor_malloc(strlen(incoming) + strlen(addr) + strlen(m.provenance) + strlen(m.driven) + strlen(m.pinned) +
                       strlen(dest) + strlen(refpol) + (ctype ? strlen(ctype) : 0) + (b64 ? strlen(b64) : 1) + 40);
    CHECK(op != NULL, "navigable: OOM building §7.4 step 14's fetch request");
    sprintf(op, "document.fetch\t%s\t%s\t%s\t%s\t%s\t%s\t%s\t%s\t%s\t%s", incoming, m.provenance, m.driven, m.pinned,
            dest, refpol, ctype ? "POST" : "GET", ctype ? ctype : "", b64 ? b64 : "-", addr);
    free(b64);
    if (ctype) JS_FreeCString(ctx, ctype);
    free(refpol);
    free(dest);
    return op;
}

/* §7.4 step 14's fetch for a load whose address is unknown input with no example (navigable_navigate_unknown).
   The request names the unknown by its display shape and is asked with it as its address
   (engine_host_request_unaddressed_async), which this engine declines before any host is shown it, so the
   response task's only answer is Fetch §2.2.6's network error and §7.4.5's `return null` leaves the navigable's
   active document in place. */
static int nav_load_fetch_unaddressed(JSContext *ctx, NavLoadState *s, JSValueConst proxy)
{
    JSValueConst address = nav_load_arg(s, NAV_LOAD_ARG_URL);
    const char *shape = concolic_shape_c(address);
    JSValue deliver;
    uint32_t incoming;
    char *op;

    if (nav_load_responded(s)) {
        DCHECK(JS_IsNull(step_arg(&s->hdr, 0)),
               "a document load to an unknown address was answered with a response — its request is declined "
               "before any host sees it, so the only answer is the network error");
        return JS_STEP_DONE;
    }
    DCHECK(shape != NULL, "a document load's unknown address has no display shape to name its request by");
    DCHECK(JS_IsNull(nav_load_arg(s, NAV_LOAD_ARG_DOCUMENT_RESOURCE)),
           "a document load to an unknown address carries a document resource — navigable_navigate_unknown "
           "states none");
    incoming = world_mint_doc(window_proxy_doc(proxy));
    op = nav_load_fetch_op(ctx, s, proxy, world_doc_name(incoming), shape);
    deliver = nav_load_response_closure(ctx, s, incoming);
    engine_host_request_unaddressed_async(ctx, op, address, deliver);
    JS_FreeValue(ctx, deliver);
    free(op);
    return JS_STEP_DONE;
}

/* THE RESPONSE IS `{url, body, headers}` — one answer, because everything §7.5.1 creates a Document from is a
   property of THE RESPONSE and asking for any of it separately is asking a second time and may get a second
   answer. It was `{body, csp}`, one policy the trusted zone had pulled out of the list, and that is why a
   navigated Document could not have an opener policy, an embedder policy or an `Origin-Agent-Cluster` answer
   at all: the seam had thrown the rest away. `headers` is the HTTP field lines the response delivered, which
   is the same form qjs_init takes for the root document's response — one shape, one parse (core/fetch/
   headers.h), and Fetch's own `get` is then what decides what a REPEATED header means. A missing or null
   `body` is a fetch that did not load, which is a document the navigable still gets (an error page is a
   document).

   `url` IS Fetch §2.2.6 "Responses"' RESPONSE URL — "a pointer to the last URL in response's URL list" — AND
   IT IS NOT THE ADDRESS THIS JOB REQUESTED. Every algorithm below that this frame runs over the destination
   is written by the standard over the RESPONSE's URL and not over the request's: §7.4.5's determine-the-origin
   ("given response's URL, finalSandboxFlags, and entry's document state's initiator origin"), §7.1.7's
   determine-navigation-params-policy-container ("given a URL responseURL"), CSP §2.2.2's self-origin
   ("self-origin is response's URL's origin"), and §7.5.1's Document address. A redirect is what separates the
   two, and it separates them by ORIGIN: a request to this instance's own origin that 302s off it produced a
   Document this frame determined the origin of from the address it ASKED for, so the cross-agent question one
   algorithm down was answered `true` for a Document that belongs to a PEER, and the Document was created in
   this heap under a principal the response contradicts. That is the defect the origin's move from the enqueue
   to this job was made to fix, and it was only half fixed: the move corrected the TIME the question is asked
   and left it reading the wrong URL, which is silent in both hosts because a request that does not redirect
   makes the two strings equal.
   IT IS THE RESPONSE'S AND NOT THE LOCATION URL, which §7.4.5 states in its own note beside the step: "if
   response is a redirect, then response's URL will be the URL that led to the redirect to response's location
   URL; it will not be the location URL itself." A host that FOLLOWS redirects reports the URL of the response
   it finally received, which is that same URL for the response this frame is handed; a host that follows none
   reports the request's, which is a positive statement about its own network and not an absence. */
static int js_nav_load_step(JSContext *ctx, void *st, JSValue cb_result, JSValue **out_cb, int *out_argc)
{
    NavLoadState *s = st;
    JSValueConst proxy = nav_load_arg(s, NAV_LOAD_ARG_PROXY);
    JSValueConst answer = JS_UNDEFINED;
    const char *addr, *tlu;
    /* Fetch §2.2.6 "Responses"' RESPONSE URL, OWNED — the string the answer above carries, released with
       `addr` at the one exit this frame has past the fetch. NULL for a destination that made no request, which
       is the same fact `fetches` states one line down and is why the borrowed pointer below is separate. */
    char *resp_url = NULL;
    /* §7.4.2.2's `documentResource`, OWNED — the bytes §7.4.5's srcdoc constructor makes its response's body
       out of. It is released beside `about_base` at the one exit past the creation, because `body` points INTO
       it and §13.2.3.2's decode does not run until nav_create. NULL for every other destination. */
    const char *resource = NULL;
    /* AND THE URL EVERY ALGORITHM BELOW IS RUN OVER, BORROWED from one of the two above. §7.4.5 builds
       navigation params three ways and only create-navigation-params-BY-FETCHING has a response: its
       responseURL is the response's, while the srcdoc and non-fetch-scheme constructors are written over
       ENTRY'S URL, which is the address this job was enqueued with. So the `about:` arm taking `addr` is the
       standard's own other constructor and not this frame defaulting past an absent field. */
    const char *dest_url;
    const uint8_t *body = NULL;
    /* §7.4.5's `responseOrigin` and §7.4.2.2's `initiatorOriginSnapshot`, which are TWO values and were one.
       The second rides the job (navigable_load_enqueue); the first is DETERMINED below, at the response, out
       of the second and the final sandboxing flag set — which is the order §7.4.5 states and the only order in
       which both of §7.3.2.1's inputs exist. */
    const Origin *origin = NULL, *initiator, *tlo;
    /* §4.7's RECORD FOR THE DESTINATION, because §7.3.2.1's determine-the-origin reads the URL and not its
       serialization: its steps 3 and 4 are §2.4.1's two match relations over a parsed record, and step 5 is
       §4.7 over one. */
    UrlRecord dest;
    bool dest_parsed;
    /* CSP §2.2's SELF-ORIGIN FOR THE RESPONSE'S OWN LIST, which §2.2.2 defines as "response's URL's origin" —
       a URL's origin SERIALIZED, and never the origin §7.3.2.1's determine-the-origin answered. The two agree
       for every response that sends no `sandbox` directive, and that is exactly the coincidence this frame
       used to rest on. */
    char *response_self = NULL;
    JSValue bodyv = JS_UNDEFINED, cookiesv = JS_UNDEFINED;
    /* The zone's token for the response it holds for this load, or `-` (a host that holds none, or a load that
       fetched nothing): every exit that builds the Document elsewhere names it. The zone keeps the response for
       the instance's life, because every arm forked after the one send names the same token. */
    JSValue heldv = JS_UNDEFINED;
    const char *held = "-";
    /* §7.1.7's CLONE OF THE INITIATOR'S CONTAINER, carried on the job because whose clone it is belongs to the
       OPERATION — the CREATOR's when §7.4 creates a navigable, the INITIATOR's when §7.4.2.2 navigates one —
       and by the time this job runs the only document it could ask is the one being replaced. It is ALWAYS
       there: every operation that enqueues a load has a document, and every document has a container. */
    SerializedPolicyContainer inherited;
    /* AND §7.1.7's create-a-policy-container-from-a-fetch-response for THIS load's own response. Its CSP list
       is §2.2.2's pair — the response's policies and the destination's origin — which is also the right answer
       when the destination had no response at all, since §7.1.7 step 5's new container needs a self-origin too
       and this Document's own address's origin is what §2.2.2 would have given. */
    SerializedPolicyContainer response;
    /* §7.1.7's DETERMINE NAVIGATION PARAMS POLICY CONTAINER over those two — the container this Document is
       actually created with, and the one §7.4.5 reads the CSP-derived sandboxing flags off. */
    SerializedPolicyContainer policy;
    const char *inherited_csp = NULL;
    const char *inherited_csp_report_only = NULL;
    const char *inherited_integrity = NULL;
    const char *inherited_referrer_policy = NULL;
    const char *inherited_self = NULL;
    /* §7.1.4's EMBEDDER POLICY of the initiator's container, item by item, because the job carries the whole
       container and §7.1.7's clone moves every item at once. The two VALUES arrive as §7.1.4's own tokens
       rather than as integers — see embedder_policy.h — and the two endpoints as the strings they are. */
    const char *inherited_coep = NULL;
    const char *inherited_coep_endpoint = NULL;
    const char *inherited_coep_report_only = NULL;
    const char *inherited_coep_report_only_endpoint = NULL;
    SerializedEmbedderPolicy inherited_ep;
    /* §7.1.7's create-a-policy-container-from-a-fetch-response step 4's OWN item for THIS load's response —
       "the result of obtaining an embedder policy given response and environment". FILLED WHERE THE ANSWER IS
       DECIDABLE rather than here: §7.1.4's obtain needs the environment's secure-context answer, which is not
       known until `tlu` is, and the record OWNS two strings so an init above this frame's two yields would
       allocate a pair on every resume. */
    EmbedderPolicy response_ep;
    const char *about_base = NULL;
    /* THE RESPONSE'S WHOLE HEADER LIST, because several standards read different names out of ONE list and
       Fetch's own `get` is what decides what a repeated header means — the same sentence main.c's qjs_init
       makes about the root document's response, and the reason this seam carries the whole list rather than one
       extracted policy. It carried `{body, csp}`, one policy pulled out by the trusted zone, so §7.1.3's
       opener policy and §7.1.4's embedder policy could not be obtained for a navigated Document at all. */
    HeaderList response_headers;
    /* §7.4.5's "let responseCOOP be a NEW opener policy" — the value every arm keeps except a top-level
       traversable's fetch, which is the only place §7.4.5 obtains one. See below. */
    OpenerPolicy response_coop;
    char *resp_csp = NULL;   /* owned by header_list_get and freed with free(), NOT a JS_ToCString */
    char *resp_csp_report_only = NULL;   /* §2.2.2's second get, owned the same way */
    /* SUBRESOURCE INTEGRITY §3.8.1 "Parse Integrity-Policy headers"' enforcing header, read off THIS response
       beside its CSP for the same reason and with the same ownership. */
    char *resp_integrity = NULL;
    /* Referrer Policy §8.1's parse of this response's `Referrer-Policy`, owned. */
    char *resp_referrer_policy = NULL;
    /* PERMISSIONS POLICY §9.1 step 1 and Fetch's half of its step 2, for BOTH names — §7.5.1 runs §9.6 with the
       enforced value and §10.1 inserts a second call with the report-only one, so one response feeds two
       policies and this frame reads both. Same ownership as `resp_csp`, and freed with it. */
    char *resp_pp = NULL, *resp_pp_report_only = NULL;
    /* §7.4.5's COMPUTED TYPE for this response — a record this frame owns and frees on every path.
       `computed_defined` is "there was a response to compute it from" as a positive statement: a fetch that
       did not load has no resource, which is a DIFFERENT fact from a response that carried no `Content-Type`
       (that one HAS bytes and is exactly what MIME Sniffing §7 exists to answer for). */
    MimeType computed;
    bool computed_defined = false;
    /* §7.1.3.2's `swapGroup`, once its arm has RUN — so the whole of the load below it is skipped. It is not a
       second copy of the predicate's answer: a load that swapped has no Document to create in this heap and no
       binding to move, and one flag is what keeps those two facts from being asked twice. */
    bool swapped = false;
    /* whether §7.4.5's response origin is this agent's — false sends the Document to a peer (the peer arm) */
    bool in_agent;
    size_t body_len = 0;
    SandboxFlags final_flags, csp_flags;
    uint32_t doc, oid = 0;
    int orc;
    bool fetches;

    /* Only the paused script's run and step 24.3's abort ask for anything, so every other stage is entered with no
       completion. */
    if (s->hdr.stage != NAV_LOAD_RUN && s->hdr.stage != NAV_LOAD_ABORT) {
        DCHECK(!JS_IsException(cb_result), "§7.4 step 14's load was handed a throw in a stage that asked for nothing");
        JS_FreeValue(ctx, cb_result);
        cb_result = JS_UNDEFINED;
    }
    mime_type_init(&computed);
    memset(&response_headers, 0, sizeof response_headers);
    opener_policy_init(&response_coop);   /* §7.4.5: "Let responseCOOP be a new opener policy" */
    DCHECK(window_proxy_is(proxy), "the document-load job was given something that is not a WindowProxy");
    /* THE ENTRY-STAGE TRANSFER, GENERATED FROM THE STAGE LIST — there is no `else` and no un-named span, so a
       stage added to the declaration with no arm does not link and an arm naming no stage does not compile.
       Everything above it runs on EVERY entry, which is a statement about those lines rather than an accident
       of where a guard happened to land. */
    STEP_DISPATCH(NAV_LOAD_STAGES, s->hdr.stage, NAV_LOAD_ALGORITHM, JS_STEP_ABRUPT);

    STEP_ARM(NAV_LOAD_ABORT);
    /* The response task enters at the stage that reads its answer; the abort was the job task's. */
    if (nav_load_responded(s)) {
        STEP_GOTO(s->hdr.stage, NAV_LOAD_FETCH, &s->abort.fphase, NULL);
        STEP_JUMP(NAV_LOAD_FETCH);
    }
    /* §7.4.2.2 step 24.3, queued before step 24.9 populates the entry: the outgoing document's fetches, tasks and
       parser go before this navigation's own fetch is asked, so none of them is counted with it. A §7.4.3
       reload's outgoing document is aborted instead by §7.5.10 step 2 when §7.4.6.1 unloads it. Step 24.9's
       fetch runs in parallel, so the outgoing document's other tasks run until the response's task. */
    {
        int ar = document_abort_and_descendants_run(ctx, proxy, &s->abort, cb_result, out_cb, out_argc);

        if (ar > 0) return ar;
        if (ar < 0) return JS_STEP_ABRUPT;
        cb_result = JS_UNDEFINED;
    }
    STEP_GOTO(s->hdr.stage, NAV_LOAD_FETCH, &s->abort.fphase, NULL);
    STEP_JUMP(NAV_LOAD_FETCH);

    STEP_ARM(NAV_LOAD_FETCH);
    /* §7.4.2.2's in-parallel steps and §7.4.5's fetch abort a navigation whose navigable's "ongoing navigation is
       no longer navigationId": a later navigation of the navigable, begun since this one, replaces it. Asked at
       both entries, before the request is asked and when its response arrives, so a superseded load neither
       fetches nor commits. */
    if (window_proxy_ongoing_navigation(proxy) != nav_load_navigation_id(ctx, s)) return JS_STEP_DONE;
    if (concolic_is(nav_load_arg(s, NAV_LOAD_ARG_URL))) return nav_load_fetch_unaddressed(ctx, s, proxy);
    addr = JS_ToCString(ctx, nav_load_arg(s, NAV_LOAD_ARG_URL));
    if (!addr) return JS_STEP_ABRUPT;
    /* IS THERE ANYTHING TO FETCH — one spec fact about the SCHEME, asked where the fetch is. `about:blank` has
       no response and no content, so navigating to it produces a Document from nothing: asking the host for it
       would be a GET of the literal text `about:blank`, and every host would answer 404 or nothing at all.
       It reaches here because §7.4.2.2 navigates to `about:blank` for real (the corpus does it while an
       initial load is still pending); §7.4's create skips the job entirely for such an address, which is a
       different decision — deferring materialization — made for a different reason. */
    fetches = strncmp(addr, "about:", 6) != 0;
    /* AND `about:` IS NOT THE ONLY NON-FETCHING SCHEME, WHICH IS WHY THE QUESTION ABOVE IS ASSERTED AND NOT
       JUST ANSWERED. §7.4.2.2 "Beginning navigation" branches on the scheme BEFORE anything this job does —
       "if url's scheme is `javascript`: queue a global task on the navigation and traversal task source …
       to navigate to a javascript: URL … " and RETURN — and §7.4.2.3.2 "The javascript: URL special case"
       says of the only request it ever builds: "This is a synthetic request solely for plumbing into the next
       step. It will never hit the network."
       SO A `javascript:` URL ARRIVING HERE IS A NAVIGATION THAT SKIPPED THAT BRANCH, and what this job would
       do with it is put the PROGRAM ITSELF on the wire: a `javascript:` URL has an opaque path and no host, so
       the request target is the script source — spaces, quotes and all — and the authority falls back to a
       default. The reply cannot be a document, and the popup that was supposed to run the program instead
       reports a load that failed, which is a symptom with no `javascript:` anywhere in it.
       WHERE THE ROUTE IS: navigable_navigate serves §7.4.2.2 step 21's arm and every navigation converges
       there, so a `javascript:` URL reaching THIS job is one that got here without passing through it — which
       today means a navigable created at its destination (a child or a noopener traversable), which
       navigable_create crashes on with its own message rather than enqueuing a load. This assert is what keeps a THIRD route from being
       added without the branch. */
    DCHECK(strncmp(addr, "javascript:", sizeof "javascript:" - 1) != 0,
           "§7.4 step 14's document-load job reached its FETCH with a `javascript:` URL — §7.4.2.2 "
           "\"Beginning navigation\" step 21 routes that scheme to §7.4.2.3.2 \"The javascript: URL special "
           "case\" and returns, and that section's own request never hits the network. This job would send the "
           "script source as the request target. The branch is in navigable_navigate, which every navigation "
           "converges on, so whatever enqueued this load bypassed it");
    /* Every load that fetches asks the zone here, whatever the address's origin: the zone fetches it and judges
       by the response URL where its Document belongs (the `peer` answer below), as a browser process commits a
       navigation to the destination's renderer. So the navigable keeps its active document until the response
       arrives, and a request the zone refuses is §7.4.5's network error, which leaves it there. */
    if (fetches && !nav_load_responded(s)) {
        const uint32_t incoming = world_mint_doc(window_proxy_doc(proxy));
        char *op = nav_load_fetch_op(ctx, s, proxy, world_doc_name(incoming), addr);
        JSValue deliver = nav_load_response_closure(ctx, s, incoming);

        /* §7.4.2.2 step 24.9's populate fetches in parallel, so this task ends here and the agent runs on. The
           answer lands at its due point as a task of this flow, which is the closure's other entry. */
        engine_host_request_async(ctx, op, deliver);
        JS_FreeValue(ctx, deliver);
        free(op);
        JS_FreeCString(ctx, addr);
        return JS_STEP_DONE;
    }
    DCHECK(fetches || !nav_load_responded(s), "a document load's response task ran for a destination that fetches "
                                              "nothing, so no request of this job was handed to the zone");
    if (fetches) {
        answer = step_arg(&s->hdr, 0);
        DCHECK(JS_IsObject(answer) || JS_IsNull(answer),
               "a document load's response task was delivered something other than the zone's reply record or a "
               "network error's null");
    }
    /* §7.4.5's `return null` ARM, WHICH IS THE FIRST THING ASKED OF AN ANSWER BECAUSE EVERY FIELD READ
       BELOW IS A FIELD ONLY A RESPONSE HAS. "Create navigation params by fetching" ends its redirect loop
       with HTML §7.4.5 "Populating a session history entry": "If any of the following are true: response
       is a network error, locationURL is failure, or locationURL is a URL whose scheme is a fetch scheme,
       then return null" — and a null navigation params is a navigation that CREATES NO DOCUMENT, so the
       navigable keeps the one it has. For a child navigable that is the initial `about:blank`
       §7.3.1.3 "Child navigables" created it holding, which is exactly what the refusal this arm serves
       asked for.
       JS_NULL IS FETCH §2.2.6 "Responses"' NETWORK ERROR AND THAT SPELLING IS NOT THIS FILE'S CHOICE:
       (§2.2.6 is where the term is DEFINED, which is the number this cites. Several sites in this tree write
       `§5.6` beside the words `network error`, and that is NOT swept here: §5.6 is "Fetch methods", whose
       `fetch()` REJECTS on one, so a citation of the algorithm that makes it OBSERVABLE is a different and
       plausible claim. `node engine/citegen.mjs --since origin/main` is what caught this one, by its TITLE
       rather than its number.)
       core/fetch/fetch.h documents it as one, and solver/engine.c's `flow_decline_fork` writes exactly it
       onto the arm that carries a trusted-zone REFUSAL forward — with ENGINE_COMPLETION_NORMAL beside it,
       because a refusal is not a program that threw. So ONE arm answers both populations and neither is
       special-cased: whatever hands this job §5.6's network error gets §7.4.5's `return null`.
       WHAT IT REPLACES IS AN ABORT, MEASURED RATHER THAN ARGUED. The decline landed before this arm did, so a
       same-origin child navigable the default egress policy refuses reached the `url` DCHECK below with a
       JS_NULL answer and took the engine down: one drive of a two-iframe control fixture, `crashedRuns 1`,
       `@WHY ... "cond":"JS_IsString(urlv)"` at this function. The assert was RIGHT — a response with no URL
       is a producer that stopped writing one — and what was missing is that a NETWORK ERROR IS NOT A
       RESPONSE, so it must never reach a line written over one.
       HOW ITS ABSENCE WOULD SHOW: a dev run that aborts at this function's own `url` assert on a document the
       chokepoint refused, which is a crash naming a MISSING RESPONSE FIELD for a request that never got a
       response at all.
       RETIREMENT: this record goes when §7.4.5's OTHER two `return null` conditions are asked here too — a
       `locationURL` of failure and one whose scheme is a fetch scheme — because the arm is then keyed on the
       standard's whole condition rather than on the one disjunct this engine can currently produce. */
    if (fetches && JS_IsNull(answer)) {
        JS_FreeCString(ctx, addr);
        return JS_STEP_DONE;
    }
    /* A RESPONSE OF ANOTHER ORIGIN IS NEVER HANDED TO THIS INSTANCE. The trusted zone fetched it and judged its
       response URL against its own record of this instance's agent cluster; for another origin it answers here
       with that origin and the token of the response it holds (`peer`, `held`), and hands that response to the
       destination's instance, as a browser process commits a cross-site navigation to the destination's
       renderer. The decision is the response's, so a request of this origin redirected elsewhere lands here.
       Named residual: the response's opener policy is not seen here, so §7.1.3.2's swap is not covered for a
       cross-origin destination. The next diff has the zone run §7.1.3.2's enforce over its own load and state
       the swap in this answer. Its absence shows as a COOP page opened cross-origin keeping its opener. */
    if (fetches) {
        JSValue peerv = JS_GetPropertyStr(ctx, answer, "peer");

        if (!JS_IsUndefined(peerv)) {
            const char *peer = JS_ToCString(ctx, peerv);
            JSValue heldv = JS_GetPropertyStr(ctx, answer, "held");
            const char *held = JS_ToCString(ctx, heldv);

            DCHECK(JS_IsString(peerv) && peer != NULL && *peer,
                   "the zone answered a document load with a `peer` decision naming no origin — it names the "
                   "destination's origin on every such answer");
            DCHECK(JS_IsString(heldv) && held != NULL && *held,
                   "the zone answered a document load with a `peer` decision naming no held response — it states "
                   "the token of the response it holds for the destination on every such answer");
            nav_load_to_peer(ctx, s, proxy, addr, origin_parse(peer), nav_load_sandbox_flags(ctx, s), held);
            JS_FreeCString(ctx, held);
            JS_FreeValue(ctx, heldv);
            JS_FreeCString(ctx, peer);
            JS_FreeValue(ctx, peerv);
            JS_FreeCString(ctx, addr);
            return JS_STEP_DONE;
        }
    }
    /* §7.4.2.2's initiatorOriginSnapshot, CARRIED AS A HANDLE. It is an INPUT of the operation — the origin of
       the document whose script ran — and a handle is what preserves its identity across a JSValue: §7.3.2.1's
       determine-the-origin steps 3 and 4 return this record ITSELF for an `about:` destination, and a
       serialization would mint a second one and make the loaded document cross-origin to the document that
       navigated it. */
    orc = JS_ToUint32(ctx, &oid, nav_load_arg(s, NAV_LOAD_ARG_INITIATOR_ORIGIN));
    (void)orc;
    DCHECK(orc == 0 && oid != 0, "the document-load job carried no INITIATOR ORIGIN handle — §7.4.2.2 snapshots "
                                 "the source document's origin before anything is fetched, and §7.3.2.1's "
                                 "determine the origin inherits that record for a destination with no response");
    initiator = origin_by_id(oid);
    if (fetches) {
        /* The answer is Fetch §2.2.6's response record (core/fetch/fetch.h's fetch_reply_new shape), read through
           its accessors; a load that did not load is a record with no body. The response URL comes first: every
           algorithm below runs over it, and a redirect separates it from the address requested. */
        resp_url = fetch_reply_url(ctx, answer);
        bodyv = fetch_reply_body(ctx, answer);
        /* The whole header list, which §7.5.1 creates a Document out of. */
        fetch_reply_header_list(ctx, answer, &response_headers);
        /* The response's credentialed Set-Cookie fields, each beside the URL it answered (a redirect hop's
           included), which the trusted zone states on every answer — `[]` for a load that carried no cookies. */
        cookiesv = JS_GetPropertyStr(ctx, answer, "setCookies");
        DCHECK(JS_IsArray(cookiesv),
               "§7.4 step 14's response answer carries no `setCookies` list — the trusted zone states one on every "
               "answer, and a missing one would leave this flow's jar without the cookies its response set");
        heldv = JS_GetPropertyStr(ctx, answer, "held");
        DCHECK(JS_IsString(heldv),
               "§7.4 step 14's response answer carries no `held` token — every host states the token of the "
               "response it holds for this load, or `-`, and a swap or a peer would otherwise be loaded again");
        held = JS_ToCString(ctx, heldv);
        CHECK(held != NULL && *held, "navigable: OOM reading a document load's held-response token");
        /* Fetch §2.2.2's `get`, which JOINS repeated headers with ", " — CSP §2.2's own serialization of a
           policy LIST, which policy_container.c splits apart again. The zone that used to extract this read
           one map entry and could not express two `Content-Security-Policy` headers at all. */
        resp_csp = header_list_get(&response_headers, "content-security-policy");
        resp_csp_report_only = header_list_get(&response_headers, "content-security-policy-report-only");
        resp_integrity = header_list_get(&response_headers, "integrity-policy");
        resp_referrer_policy = fetch_referrer_policy_of_response(&response_headers);
        /* THE SAME `get`, FOR THE HEADER THAT DECIDES WHAT THIS DOCUMENT MAY USE. It is read HERE, at the child
           navigable's own response, because §9.6 takes navigationParams's RESPONSE and this frame is where a
           child's response is read — the framing document's copy of this question is answered at
           core/frame/navigation_params.c and says nothing about the framed document's own headers. */
        resp_pp = header_list_get(&response_headers, "permissions-policy");
        resp_pp_report_only = header_list_get(&response_headers, "permissions-policy-report-only");
        /* THE RESPONSE'S `Content-Type` IS READ TWICE, BY TWO STANDARDS, AND NEITHER READ IS THIS FRAME'S ANY
           MORE. Fetch §2.2.2 "Headers"' `get` JOINS every value with a comma and a space, which is what HTML
           §13.2.3.2 "Determining the character encoding" runs on; MIME Sniffing §5.1 "Interpreting the
           resource metadata" takes the LAST value UNJOINED, because §5's check-for-apache-bug flag is a
           byte-exact comparison a joined list can never satisfy. Each read now lives inside the component
           whose algorithm defines it — core/loader/document_load_decode.h and
           core/loader/document_load_type.h — and this frame carries the LIST, so no entry can hand one
           algorithm the other one's operand. It used to read the joined value here and pass it down, which is
           the shape that let two of the three entries that build a Document out of a response never ask this
           question at all. */
        /* THE RESPONSE'S BYTES, WHICH IS WHAT A DOCUMENT IS PARSED FROM. This was `JS_ToCStringLen` over a
           field the trusted zone had built with Fetch §5.3 "Body mixin"'s `text()` — a UTF-8 decode run before
           HTML could run its own (§5.2 stood on this sentence and is "BodyInit unions", which EXTRACTS a body
           rather than consuming one, so the number named the opposite direction while reading as checked)
           — so a document served in any other encoding reached lexbor already replaced with U+FFFD
           and the algorithm that decides its encoding had nothing left to decide. §2.2.5's body is a byte
           sequence and the host now hands one over (core/fetch/fetch.h), and HTML §13.2.3.2 "Determining the
           character encoding" runs on it in nav_create — the BOM sniff, then the transport layer's
           charset, then the prescan of the first 1024 bytes — with Encoding §6.1 Legacy hooks for standards'
           `decode` producing the UTF-8 lexbor's tokenizer takes. So the pair that travels from here is the
           BYTES AND THE HEADER VALUE, never a string somebody already decoded: reinstating a decode on this
           side would put the answer back out of §13.2.3.2's reach. */
        if (!JS_IsUndefined(bodyv) && !JS_IsNull(bodyv)) body = fetch_body_bytes(ctx, bodyv, &body_len);
        /* §7.4.5's "Let type be the COMPUTED TYPE of navigationParams's response" — MIME Sniffing §7's MIME
           type sniffing algorithm, which §8.1 "Sniffing in a browsing context" names as the one a navigation
           runs. It is computed HERE, where the response is, and travels to the realm builder as a value: it is
           a fact about this response and about nothing the navigable holds, which is the split CLAUDE.md's
           "an operation that becomes a work item takes its inputs with it" is about.
           ONLY WHEN THERE ARE BYTES. A fetch that did not load has no resource to sniff and gets §7.4's
           initial-about:blank treatment below; that is a different fact from a response that carried no
           `Content-Type`, which HAS bytes and is exactly what §7 exists to answer for. */
        if (body) {
            document_load_computed_type(&computed, &response_headers, body, body_len);
            computed_defined = true;
        }
    }
    /* HTML §7.4.5 "Populating a session history entry"'s CREATE NAVIGATION PARAMS FROM A SRCDOC RESOURCE — the
       standard's OTHER response, and the reason this frame needs no second entry to serve it. That constructor
       builds one out of the value the job carries: "Let documentResource be entry's document state's resource.
       Let response be a new response with URL about:srcdoc, header list « (`Content-Type`, `text/html`) », body
       the UTF-8 encoding of documentResource, as a body." So a srcdoc navigation is a load whose RESPONSE this
       instance states instead of a host, and every algorithm below it — §7.1.7's determine step, §7.3.2.1's
       determine the origin, §13.2.3.2's decode, §7.5.2's parse, §7.4.6.2's update the document — runs over it
       unchanged. THE PARSE IS WHY IT IS A LOAD AND NOT navigable_realm's ONE-CALL FORM: a srcdoc document is
       the page's own markup, so its tree construction is O(DOCUMENT) and belongs to the stage that can park
       between items, which is exactly what that entry's own assert refuses a response for.
       ITS HEADER LIST IS THE SECTION'S AND CARRIES ONE FIELD, so `Content-Type` is STATED rather than absent:
       §7.4.5 hands §7.5's document-type dispatch the COMPUTED TYPE of its response, and a resource with no
       type at all would reach core/loader/document_load_type.c as a response that sent none — which is a
       different fact about a different kind of load.
       AND THE CHARSET IS STATED, WHICH §7.4.5 DOES NOT STATE, because it is a fact about THESE BYTES rather
       than a guess about a server's: the section says the body is "the UTF-8 encoding of documentResource", and
       these bytes are what JS_ToCString produced, so the transport-layer charset §13.2.3.2 "Determining the
       character encoding" reads at its own step is something this frame KNOWS. Leaving it out would send that
       algorithm past the transport step to the prescan and then to the CONTAINER document's encoding, so a
       `<meta charset>` inside the srcdoc — or a parent this engine parsed as windows-1252 — would decode UTF-8
       bytes as something else and replace every non-ASCII character in a document this engine generated itself.
       NO REQUEST, NO RESPONSE URL, NO RESERVED ENVIRONMENT: `fetches` is false for `about:srcdoc`, and that one
       answer is already what makes `dest_url` the ADDRESS below (§7.4.5's srcdoc constructor is written over
       entry's URL), leaves §7.1.4.2's embedder check unasked (its condition is a reserved environment, which
       only create-navigation-params-by-fetching has) and takes the about-base-URL arm. */
    else if (JS_IsString(nav_load_arg(s, NAV_LOAD_ARG_DOCUMENT_RESOURCE))) {
        resource = JS_ToCString(ctx, nav_load_arg(s, NAV_LOAD_ARG_DOCUMENT_RESOURCE));
        CHECK(resource != NULL, "navigable: OOM taking §7.4.5's document resource off the load job");
        body = (const uint8_t *)resource;
        body_len = strlen(resource);
        header_list_parse_field_lines(&response_headers, "Content-Type: text/html;charset=utf-8");
        document_load_computed_type(&computed, &response_headers, body, body_len);
        computed_defined = true;
    }
    /* AND THE URL EVERYTHING BELOW IS RUN OVER, DECIDED ONCE, HERE. §7.4.5's three constructors differ in
       exactly this: create-navigation-params-by-fetching has a response and states its URL, while the srcdoc
       and non-fetch-scheme ones have none and are written over ENTRY'S URL. `fetches` is that same split
       already made — a destination with a response has one, an `about:` destination does not — so the arm is
       the standard's own and not this frame reading past an absent field. */
    dest_url = fetches ? resp_url : addr;
    /* §7.1.7's TWO CANDIDATE CONTAINERS, ASSEMBLED HERE AND CHOSEN BETWEEN BY §7.1.7'S OWN ALGORITHM BELOW.
       This site used to make the choice itself, with the predicate "did the response carry a policy" — which is
       precisely the approximation core/frame/policy_container.h names: it puts a cross-origin child whose
       response sent no CSP under its EMBEDDER's policy, which is the common shape on any CSP-bearing page that
       frames a third party. The standard's predicate is `responseURL is local`, and there is one function that
       applies it; a rule spelled at three entries is three rules.
       THE INHERITED HALF IS ALWAYS PRESENT. §7.1.7's `initiatorPolicyContainer is not null` is a question about
       a CONTAINER, not about policy text, and every operation that enqueues a load has a document to clone
       from — so the job carries one whether or not it holds any policies. */
    DCHECK(JS_IsString(nav_load_arg(s, NAV_LOAD_ARG_CSP)) && JS_IsString(nav_load_arg(s, NAV_LOAD_ARG_SELF_ORIGIN)),
           "a document load carried no §7.1.7 POLICY CONTAINER for its initiator — the operation that enqueued "
           "it had a document, every document has a container, and §7.1.7 step 3 asks whether that container "
           "is null rather than whether it holds any policies; a load without one gives an `about:blank` "
           "destination an empty container of its own instead of the clone its creator's CSP travels in");
    /* AND §7.1.4'S ITEM OF THAT SAME CONTAINER, ON THE SAME JOB AND FOR THE SAME SENTENCE. §7.1.7's clone
       moves EVERY item of the initiator's container, so an inherited container whose embedder policy was left
       behind at the enqueue is a clone that silently downgrades a `require-corp` creator's `about:blank` child
       to `unsafe-none` — the item is exactly as much a fact about the OPERATION as the CSP list is, and by the
       time this job runs the only document it could ask is the one being replaced. */
    DCHECK(JS_IsString(nav_load_arg(s, NAV_LOAD_ARG_INTEGRITY)),
           "a document load ran with no §7.1.7 INTEGRITY POLICY item on its job — the enqueue writes the "
           "creator's as a string and the EMPTY one for a creator that stated none, so a non-string here is "
           "an enqueue that stopped writing the slot rather than a container without the item. Read as an "
           "absence it would silently drop the item for exactly the documents whose container is INHERITED, "
           "which is the case this argument exists for");
    DCHECK(JS_IsString(nav_load_arg(s, NAV_LOAD_ARG_COEP)) &&
           JS_IsString(nav_load_arg(s, NAV_LOAD_ARG_COEP_ENDPOINT)) &&
           JS_IsString(nav_load_arg(s, NAV_LOAD_ARG_COEP_REPORT_ONLY)) &&
           JS_IsString(nav_load_arg(s, NAV_LOAD_ARG_COEP_REPORT_ONLY_ENDPOINT)),
           "a document load carried no §7.1.4 EMBEDDER POLICY for its initiator's §7.1.7 container — the "
           "container travels whole or it is not a container, and every operation that enqueues a load has a "
           "document whose container holds one (initially a new embedder policy, never absent)");
    inherited_csp  = JS_ToCString(ctx, nav_load_arg(s, NAV_LOAD_ARG_CSP));
    DCHECK(JS_IsString(nav_load_arg(s, NAV_LOAD_ARG_CSP_REPORT_ONLY)),
           "a document load ran with no report-only half of its initiator's CSP list on its job — the enqueue "
           "writes the creator's text or \"\" for none, so a non-string is an enqueue that stopped writing it");
    inherited_csp_report_only = JS_ToCString(ctx, nav_load_arg(s, NAV_LOAD_ARG_CSP_REPORT_ONLY));
    inherited_self = JS_ToCString(ctx, nav_load_arg(s, NAV_LOAD_ARG_SELF_ORIGIN));
    inherited_coep = JS_ToCString(ctx, nav_load_arg(s, NAV_LOAD_ARG_COEP));
    inherited_coep_endpoint = JS_ToCString(ctx, nav_load_arg(s, NAV_LOAD_ARG_COEP_ENDPOINT));
    inherited_coep_report_only = JS_ToCString(ctx, nav_load_arg(s, NAV_LOAD_ARG_COEP_REPORT_ONLY));
    inherited_coep_report_only_endpoint =
        JS_ToCString(ctx, nav_load_arg(s, NAV_LOAD_ARG_COEP_REPORT_ONLY_ENDPOINT));
    inherited_integrity = JS_ToCString(ctx, nav_load_arg(s, NAV_LOAD_ARG_INTEGRITY));
    DCHECK(JS_IsString(nav_load_arg(s, NAV_LOAD_ARG_REFERRER_POLICY)) ||
           JS_IsNull(nav_load_arg(s, NAV_LOAD_ARG_REFERRER_POLICY)),
           "a document load ran with neither a §7.1.7 referrer policy item nor the null for none on its job");
    if (JS_IsString(nav_load_arg(s, NAV_LOAD_ARG_REFERRER_POLICY)))
        inherited_referrer_policy = JS_ToCString(ctx, nav_load_arg(s, NAV_LOAD_ARG_REFERRER_POLICY));
    {
        EmbedderPolicyValue v = EMBEDDER_POLICY_UNSAFE_NONE, ro = EMBEDDER_POLICY_UNSAFE_NONE;
        /* §7.1.4's THREE STRINGS, READ BACK. A token this job carries was written by embedder_policy_value_token
           at the enqueue, so a token that names no value is not a fail-open of §7.1.4.1's kind (that one is
           about a HEADER a server sent) — it is this engine's own record disagreeing with itself, which is the
           two-readers-of-one-format defect and crashes rather than defaulting.
           THE PARSE IS A STATEMENT AND THE ASSERT ONLY READS IT: a DCHECK condition is compiled out in release,
           so a parse inside one is a parse the shipped build does not perform. */
        bool ok = embedder_policy_value_of_token(inherited_coep, &v);
        bool ok_ro = embedder_policy_value_of_token(inherited_coep_report_only, &ro);

        (void)ok; (void)ok_ro;
        DCHECK(ok && ok_ro,
               "a document load carried an §7.1.4 embedder policy VALUE that names none of the three strings "
               "the section defines — this token was written by this engine at the enqueue, so it is a record "
               "that disagrees with its own writer rather than a header that failed to parse");
        inherited_ep = serialized_embedder_policy(v, inherited_coep_endpoint, ro,
                                                  inherited_coep_report_only_endpoint);
    }
    /* §7.1.7's INTEGRITY POLICY ITEM, OFF THE JOB'S OWN ARGUMENT — the creator's, carried because §7.1.7's
       clone moves a container WHOLE and this is one of the two wires such a clone crosses on. THE EMPTY
       STRING AND AN ABSENT ITEM ARE ONE STATE HERE and deliberately so: SRI §3.8 answers a document that
       stated no header with "a new integrity policy", which is what policy_container_new parses an empty text
       into, so neither end has to tell them apart. This used to pass NULL, which dropped the item for exactly
       the documents whose container is INHERITED rather than obtained from a response — a `data:` or
       cross-origin child would load a script its creator's policy refuses while a SAME-INSTANCE sibling of
       the same document was refused it, and the two disagreeing was the only way to see it. */
    inherited = serialized_policy_container(inherited_csp, inherited_csp_report_only, inherited_self,
                                            inherited_ep, inherited_integrity, inherited_referrer_policy);
    /* §7.4.2.2 "Beginning navigation"'s ABOUT BASE URL for THIS navigation. For a url that matches
       `about:blank` or is `about:srcdoc`, its step is "Set documentState's about base URL to
       initiatorBaseURLSnapshot" — which is why the INITIATOR's base URL rides the job and is used only when
       the destination is an `about:` URL. `fetches` is exactly that test already made, from the other side: a
       destination with a response has one, and §2.4.3 gives its Document a null about base URL. */
    if (!fetches) {
        /* ASKED OF THE VALUE AND NOT OF THE STRING IT CONVERTS TO. `JS_ToCString(JS_NULL)` answers "null" —
           a five-character URL that parses — so a job that carried no base would have set one silently. The
           absent case is a JS_NULL slot, which is a question about the slot. */
        DCHECK(JS_IsString(nav_load_arg(s, NAV_LOAD_ARG_ABOUT_BASE)),
               "§7.4.2.2 navigated to an `about:` destination with no INITIATOR base URL on the job — §7.4.5 "
               "takes the about base URL from the initiator, and without it every relative URL in the loaded "
               "Document resolves against `about:blank`, whose opaque path makes the parse FAIL");
        about_base = JS_ToCString(ctx, nav_load_arg(s, NAV_LOAD_ARG_ABOUT_BASE));
    }
    /* WHERE THE NEW DOCUMENT'S ENVIRONMENT SITS, which HTML §8.1.3.1 answers by asking what this navigable IS
       rather than what it is loading. Navigating a TOP-LEVEL TRAVERSABLE moves the top-level environment to
       the address being loaded — it IS the top. Navigating a NESTED navigable does not: its environment's
       top-level creation URL is the one it was created with and belongs to its ancestor chain, which is why
       loading an `https` document into an `http` page's iframe leaves it a non-secure context (Secure Contexts
       §4.2 — otherwise an iframe plus postMessage is a shim around every gated API).
       This is the one thing about the operation the TARGET legitimately decides, exactly like the document's
       identity below: whether a navigable is nested is a fact about the navigable and not about the load.
       AND THE ADDRESS IT MOVES TO IS THE RESPONSE'S, not the one requested: §7.5.1 "Shared document creation
       infrastructure" sets a top-level environment's top-level creation URL to the SAME `creationURL` it gives
       the Document ("let topLevelCreationURL be creationURL"), so the two are one string by the standard's own
       step — and a top-level traversable whose request redirected would otherwise decide Secure Contexts §4.2
       for a document at an address it is not at. */
    tlu = window_proxy_is_top_level(proxy) ? dest_url : window_proxy_top_level_url(proxy);
    DCHECK(tlu != NULL && *tlu,
           "a nested navigable was navigated with no top-level creation URL on its proxy — §7.4 gives every "
           "navigable one when it creates it, so a proxy without one was minted somewhere that did not");
    /* THE FINAL SANDBOXING FLAG SET, which is what §7.5.1 hands the new Document as its ACTIVE SANDBOXING
       FLAG SET. §7.4.5 "Populating a session history entry" computes it: "Set finalSandboxFlags to the union
       of targetSnapshotParams's sandboxing flags and responsePolicyContainer's CSP list's CSP-derived
       sandboxing flags". The first half is this navigable's creation
       sandboxing flags (§7.4.2.1 snapshots them off the target), the second is the `sandbox` directive of the
       CONTAINER this Document is created with, which is §7.1.7's determine step's answer and not a third
       reading of "did the response carry a policy" — the flags follow the container, so they are read off the
       container rather than off whichever half of it this frame happened to hold. */
    /* §7.1.7's CREATE-A-POLICY-CONTAINER-FROM-A-FETCH-RESPONSE, ASSEMBLED HERE RATHER THAN AT THE HEADER READ
       ABOVE, because its step 4 needs an ENVIRONMENT and the environment's answer is not known until `tlu` is.
       §7.1.4's obtain step 2 returns the default policy for a NON-SECURE CONTEXT whatever the response sent,
       and §8.1.3.5 answers that over the environment's TOP-LEVEL CREATION URL — which for a nested navigable
       is its ancestor's and not this address, the same fact the opener-policy arm below reads the same way.
       Building the container where `resp_csp` was read would have had to answer it from `addr`, and an https
       document in an http page's iframe would then have obtained a `require-corp` a browser refuses it.
       ONLY WHERE THERE IS A RESPONSE. §7.1.7 runs this algorithm on one; a destination with no response gets
       step 5's new container, whose embedder policy item §7.1.4 makes "a new embedder policy" — the else arm.
       IT IS INITIALISED HERE AND NOT AT THE TOP OF THIS FRAME, unlike `response_coop` beside it, and that is a
       fact about the two records rather than a style: §7.1.4's endpoints are STRINGS whose initial value is the
       empty one, so an init ALLOCATES — and this step machine re-enters from the top on every resume, so an
       init above the two yields would allocate a pair per park and free one pair at the end. §7.1.3's endpoint
       is initially NULL, which is why the line above may stand where it does. */
    if (fetches)
        embedder_policy_obtain(&response_ep, &response_headers,
                               secure_context_url_potentially_trustworthy(tlu));
    else
        embedder_policy_init(&response_ep);
    /* §4.7's RECORD FOR THE DESTINATION, PARSED ONCE AND READ BY BOTH OF THE ALGORITHMS BELOW. `dest_url` is an
       ABSOLUTE serialization — the trusted zone's report of Fetch §2.2.6's response URL, or url_serialize's
       output at the enqueue for a destination that made no request — so it parses with no base, and a failure
       here is a serializer and a parser disagreeing about one string rather than anything a page can cause. */
    url_record_init(&dest);
    dest_parsed = url_parse(&dest, dest_url, strlen(dest_url), NULL);
    (void)dest_parsed;   /* the parse is the STATEMENT; a DCHECK condition is compiled out in release */
    DCHECK(dest_parsed,
           "a document load's destination would not re-parse — it is either §4.4's own serializer's output from "
           "the enqueue or the URL the trusted zone reported the response arrived from, so a URL record that "
           "cannot be recovered from it is a parser and a serializer disagreeing about one string, and "
           "§7.3.2.1's determine the origin has no URL to answer over");
    /* CSP §2.2.2's SELF-ORIGIN FOR THIS RESPONSE'S OWN LIST, WHICH IS THE RESPONSE URL'S ORIGIN AND NOT THE
       ORIGIN §7.3.2.1 DETERMINES. §2.2.2 "Parse response's Content Security Policies" states it from outside
       the bytes — "self-origin is response's URL's origin" — and the determined origin can differ from it by
       exactly one header: a `sandbox` directive without `allow-same-origin` mints a fresh OPAQUE origin for the
       Document while `'self'` still resolves against the URL it came from. This frame used to pass the
       determined origin and assert the difference away; the assert is gone because the difference is REAL and
       §2.2.2's own sentence is what stands in its place.
       AND "RESPONSE'S URL" IS NOW THE RESPONSE'S. `dest` is parsed from the reported response URL, so a policy
       delivered by a redirected response resolves `'self'` against the origin that delivered it rather than
       against the address the navigation asked for — which for a cross-origin redirect is a `'self'` naming a
       server that sent no policy at all. */
    response_self = origin_serialize_of_url(&dest);
    CHECK(response_self != NULL, "navigable: OOM stating CSP §2.2.2's self-origin for a navigation response");
    /* §2.2.2's pair for this load's own response: its policies and that self-origin, beside §7.1.4's item
       obtained just above. */
    response = serialized_policy_container(resp_csp, resp_csp_report_only, response_self,
                                           serialized_embedder_policy_of(&response_ep), resp_integrity,
                                           resp_referrer_policy ? resp_referrer_policy : "");
    /* §7.1.7's DETERMINE NAVIGATION PARAMS POLICY CONTAINER, WHOSE FIRST ARGUMENT THE SECTION NAMES
       `responseURL` — "to determine navigation params policy container given a URL responseURL and four policy
       container-or-nulls". Its two remaining predicates are `responseURL is about:srcdoc` and `responseURL is
       local`, and both change answer under a redirect: a request for a `data:`-or-`about:` local URL cannot
       redirect, but a request for an http URL that redirects TO one would have been judged non-local off the
       address requested and handed the response's container where §7.1.7 clones the INITIATOR's. */
    policy = policy_container_determine_navigation_params(dest_url, response, inherited);
    csp_flags = policy_csp_derived_sandboxing_flags(policy.csp, policy.csp ? strlen(policy.csp) : 0);
    final_flags = nav_load_sandbox_flags(ctx, s) | csp_flags;
    /* HTML §7.3.2.1 "Creating browsing contexts"' DETERMINE THE ORIGIN, RUN HERE BECAUSE HERE IS WHERE ITS
       INPUTS EXIST. §7.4.5 "Populating a session history entry", inside create-navigation-params-by-fetching:
       "Set responsePolicyContainer to the result of creating a policy container from a fetch response … Set
       finalSandboxFlags to the union of targetSnapshotParams's sandboxing flags and responsePolicyContainer's
       CSP list's CSP-derived sandboxing flags. Set responseOrigin to the result of determining the origin given
       RESPONSE'S URL, finalSandboxFlags, and entry's document state's initiator origin." All three lines are
       the three above, in that order, and the order is the whole point: the flag set is a fact about the
       RESPONSE, so the origin cannot be known before one exists.
       AND SO IS THE URL. The section names the argument RESPONSE'S URL, and this call ran over the address the
       job REQUESTED until `dest` was parsed from the reported response URL — two strings that a redirect makes
       different and that a same-origin request makes equal, which is why nothing said so. The move of this
       call from the enqueue to the job fixed the TIME the question is asked; this fixes the VALUE, and both
       halves were named by the same sentence of §7.4.5.
       IT USED TO BE ANSWERED AT THE ENQUEUE, and a `Content-Security-Policy: sandbox` was the header that made
       that observable — the Document ran under a principal the response had revoked. That is fixed by position
       rather than by a check, which is why the check that named it is deleted rather than moved.
       THE `about:` ARM IS THE SAME CALL AND NOT AN EXCEPTION: a destination that fetched nothing reaches
       step 4, which returns the INITIATOR's record itself, so the inheritance that used to be performed at the
       enqueue is performed here by the same algorithm with the same source. */
    origin = origin_determine(&dest, (final_flags & SANDBOX_ORIGIN) != 0, initiator);
    /* AND WHICH INSTANCE THE INCOMING DOCUMENT BELONGS TO IS ASKED OF THAT ANSWER — the first point in this
       navigation at which the question has one. An instance is an ORIGIN-KEYED AGENT CLUSTER, so a Document whose
       §7.3.2.1 origin is not this agent's is a PEER's and this side may not build its realm. The answer is the
       server's to choose (a redirect picks it), so it is a branch and not an assert: the peer arm is taken below,
       after §7.1.3.2's group-switch decision, because a switch moves the Document to a NEW group and that wins. */
    in_agent = child_in_this_agent(origin);
    /* AND §8.1.3.1's TOP-LEVEL ORIGIN, asked of the same fact about the navigable that `tlu` is: §7.11 gives a
       TOP-LEVEL traversable's new environment the origin of the document it is loading — this document IS the
       top-level environment, and §7.3.2.1's answer for the response is the one just computed — while a NESTED
       navigable keeps the pair its creation gave it, which is what makes a cross-origin frame's permission key
       its EMBEDDER's (Permissions §4 "Specifying a powerful feature": "Most powerful features grant
       permission to the top-level origin and delegate access to the requesting document via Permissions
       Policy").
       IT IS READ HERE AND NOT BESIDE `tlu` BECAUSE ITS INPUT IS NOW THE RESPONSE'S ORIGIN, which does not
       exist until the line above; the pair is still one decision and the two halves still answer the same
       question about the navigable. */
    tlo = window_proxy_is_top_level(proxy) ? origin : window_proxy_top_level_origin(proxy);
    /* HTML §7.4.5's OPENER-POLICY ARM, and its CONDITION is the whole shape of it: "If navigable is a TOP-LEVEL
       TRAVERSABLE: set responseCOOP to the result of obtaining an opener policy given response and request's
       reserved client. Set coopEnforcementResult to the result of ENFORCING the response's opener policy …".
       A child navigable never obtains one, which is why an `<iframe src>` that happens to be served a COOP
       header keeps §7.4.5's "new opener policy" — and it is the same fact §7.1.3.2's obtain-a-browsing-context-
       to-use-for-a-navigation-response states from the other end in its step 2 ("if browsingContext is not a
       top-level browsing context, then return browsingContext"). The `about:` arms of §7.4.5 keep it too, each
       under its own "let coop be a NEW opener policy".
       §8.1.3.5's SECURE-CONTEXT ANSWER IS OVER THE TOP-LEVEL CREATION URL, which for a top-level traversable
       is the address being loaded — §7.1.3 step 2 returns the default policy for a non-secure context, so a
       COOP header served over plain http decides nothing. */
    if (fetches && window_proxy_is_top_level(proxy)) {
        opener_policy_obtain(&response_coop, &response_headers,
                             secure_context_url_potentially_trustworthy(tlu));
        /* §7.4.5, in the same arm and immediately after the enforcement: "If finalSandboxFlags is not empty and
           responseCOOP's value is not `unsafe-none`, then set response to an APPROPRIATE NETWORK ERROR and
           break" — the standard's own note: "one cannot simultaneously provide a clean slate to a response
           using opener policy and sandbox the result of navigating to that response". This engine has no
           network-error response to substitute: a failed load reaches §7.5.1 as absent bytes, which is a
           DIFFERENT thing (a navigable showing an error page whose policy came from somewhere). */
        DCHECK(final_flags == 0 || response_coop.value == OPENER_POLICY_UNSAFE_NONE,
               "§7.4.5 turns this response into a NETWORK ERROR — its opener policy is not `unsafe-none` and "
               "the final sandboxing flag set is not empty, and the standard refuses to give a clean slate to "
               "a response it is also sandboxing. Build §7.4.5's network-error response as a value the load "
               "carries (it is not the same as a fetch that failed, which is a real response this engine "
               "already models as absent bytes)");
        /* §7.1.3.2's ENFORCE A RESPONSE'S OPENER POLICY, reduced to the one item its consumer reads — "needs a
           browsing context group switch" — over the enforcement result §7.4.5 starts this navigation with:
           "url … navigable's active document's URL; origin … navigable's ACTIVE DOCUMENT's origin; opener
           policy … navigable's ACTIVE DOCUMENT's opener policy". Both of those come off the navigable, which
           is what window_proxy.h's row is for and why a lazily-materialized initial about:blank can still
           answer. `isInitialAboutBlank` is §7.4.4 step 4's, read from the navigable's own side. */
        if (opener_policy_switch_required(!window_proxy_ever_navigated(proxy), origin,
                                          window_proxy_origin(proxy), response_coop.value,
                                          window_proxy_opener_policy(proxy))) {
            /* §7.1.3.2's SWAP ARM, performed by core/frame/browsing_context_group.c — a new top-level browsing
               context in a NEW group, announced to the host as a SECOND INSTANCE, and this navigable's browsing
               context discarded. THIS NAVIGATION THEN CREATES NO DOCUMENT HERE, which is what `swapped` gates
               below: nav_create would build the swapped Document's realm in this heap, which is the
               second agent cluster in one JSRuntime SECURITY.md's key forbids, and `window_proxy_navigate`
               would move this navigable's binding onto it — precisely the update §7.1.3.2 withholds, and the
               update whose ABSENCE is what makes the opener's handle answer `closed`. The document NAME is not
               minted either: §7.5.1's own note says the Window, Document and agent on the swapped-past side
               "will not end up being used". */
            swapped = true;
            /* It carries this load's held response, because §7.1.3.2's swap is not a second act: it is this
               load, arriving at a host that must build its Document in another instance from the response it
               holds (it may not take bytes from an untrusted engine). Its marks are the running path's, the
               timeline whose Document this is (nav_path_marks). */
            {
                const NavMarks m = nav_path_marks();
                /* …and §7.4.2.2's sourceDocument, the document whose act the navigation is. */
                const char *swap_iss = JS_ToCString(ctx, nav_load_arg(s, NAV_LOAD_ARG_INITIATOR_DOCUMENT));

                CHECK(swap_iss != NULL, "navigable: OOM taking §7.1.3.2's sourceDocument off the load job");
                browsing_context_group_swap(ctx, proxy, nav_load_navigation_id(ctx, s), dest_url, origin,
                                            final_flags, m.provenance, m.driven, m.pinned, swap_iss, held);
                JS_FreeCString(ctx, swap_iss);
            }
        }
    }
    /* THE PEER ARM: §7.1.3.2 kept the browsing context and §7.4.5's response origin is another agent's, so the
       incoming Document is built in a peer instance. The zone answered `peer` above for a response URL of
       another origin, so what reaches here is a response of this origin whose final sandboxing flags make its
       origin opaque. */
    if (!swapped && !in_agent)
        nav_load_to_peer(ctx, s, proxy, dest_url, origin, final_flags, held);
    /* THE RESPONSE'S HEADER LIST OUTLIVES THIS POINT NOW, and it has to: HTML §13.2.3.2 "Determining the
       character encoding" reads the `Content-Type` header in a form of its own (Fetch §2.2.2 "Headers"' get,
       joined) and that read belongs INSIDE the component that runs the algorithm, not to this frame. The list
       is therefore released beside the other bytes this frame owns, after the creation below has taken what
       it needs — see the free at the end of this function. */
    /* Fetch §4.7 "HTTP-network fetch" stores a credentialed response's Set-Cookie before anything reads the
       response. The trusted zone hands this answer only the pairs whose URL is this agent's origin and routes
       every other pair to its own origin's instance, so they are this jar's whichever agent the Document is
       created in (a hop on this origin of a navigation that ends in a peer included). The write lands in the
       asking flow's COW delta, so no sibling flow sees it. */
    if (fetches)
        cookie_jar_receive_http_pairs(ctx, cookiesv);
    if (!swapped && in_agent) {
        /* HTML §7.4.5 "Populating a session history entry", from the list of conditions that block a navigation
           before its Document is created: "navigationParams's RESERVED ENVIRONMENT is non-null and the result
           of checking a navigation response's adherence to its embedder policy given navigationParams's
           response, navigable, and navigationParams's POLICY CONTAINER's embedder policy is false".
           `fetches` IS THE RESERVED-ENVIRONMENT TEST. §7.4.5 builds navigation params three ways and only
           create-navigation-params-BY-FETCHING states one ("reserved environment … request's reserved client");
           its srcdoc and non-fetch-scheme constructors both state null. An `about:` destination here made no
           request and has no response, which is the same fact from the other side — and also why there would be
           nothing for the violation this check reports to name.
           THE POLICY IS THE CONTAINER'S, NEVER `response_ep`. §7.1.7's determine step above may have chosen the
           INITIATOR's container for a local URL, and §7.4.5 names the container the Document is created WITH;
           judging a Document against a policy it is not created under is the same substitution one item along
           that the self-origin travelling beside the CSP text exists to prevent.
           IT RUNS AFTER §7.1.3.2's SWAP, in the standard's order: the swap happens while navigationParams is
           being built and this list is asked of the finished params — and a swapped navigation creates no
           Document in this heap for the check to be about. */
        if (fetches) nav_check_embedder_policy_adherence(ctx, proxy, policy.embedder);
        if (fetches) {
            doc = nav_load_incoming(ctx, s);   /* the name the fetch stated */
            world_doc_adopt(doc);
        } else if (window_proxy_materialized(proxy)) {
            doc = world_mint_doc(window_proxy_doc(proxy));
            world_doc_adopt(doc);
        } else {
            doc = window_proxy_doc(proxy);   /* §7.4 minted and adopted it when it created the navigable */
        }
        /* AND THE DOCUMENT'S ADDRESS IS §7.5.1 "Shared document creation infrastructure"'s `creationURL`, which
           the section builds out of exactly the two URLs a redirect separates: "let creationURL be
           navigationParams's response's URL. If navigationParams's request is non-null, then set creationURL to
           navigationParams's request's CURRENT URL" — and Fetch §2.2.5 "Requests" makes a request's current URL
           "a pointer to the last URL in request's URL list", which the redirect loop appends the new address
           to. So both arms name the address the response came from, and the address the navigation ASKED for is
           the FIRST item of that list. It is what `document.URL`, `location.href` and every relative URL this
           Document resolves are read off. */
        /* §7.5.1's CREATION, WHOLE, HERE: everything §7.4.5 determined is read in this one call, and what
           crosses into the next stage is the parse alone. `navigates` is TRUE: this is a navigation, so the
           navigable takes the Document as its active one.
           Named residual. Not covered: §7.5.1 gives a navigated Document "navigation start time set to
           navigationParams's response's timing info's start time", and this load records no fetch timing, so the
           time origin is the moment the Document is created, later than the fetch began. Next diff builds: the
           load's fetch-start moment, read when the fetch is asked and carried on the job as a JS value. Absence
           shows as: a navigated document's performance.timeOrigin later than its own navigation's fetch. */
        lxb_html_document_t *created_dom = NULL;
        DocumentLoad *created_load = NULL;
        JSContext *cctx = nav_create(ctx, doc, dest_url, tlu, origin, tlo, response_coop.value,
                                     /*navigates*/true, (const char *)body, body_len, &response_headers,
                                     computed_defined ? &computed : NULL,
                                     policy,
                                     serialized_response_permissions_policy(resp_pp, resp_pp_report_only),
                                     about_base, final_flags,
                                     /* HTML §4.8.5 "The `iframe` element"'s CLASS, CONFERRED HERE BECAUSE
                                        THIS IS WHERE THE ARM THAT CONFERS IT WAS TAKEN. "Navigate an iframe
                                        or frame given element, about:srcdoc, the empty string, and the value
                                        of element's srcdoc attribute. The resulting Document must be
                                        considered an iframe srcdoc document" — and `resource` is non-NULL
                                        exactly when this load took §7.4.5's create-navigation-params-from-a-
                                        srcdoc-resource constructor above, which is that navigation and no
                                        other. It is the SAME operand navigable_load_enqueue already pairs
                                        with the address and with the about base URL, read here off the slot
                                        the job carried rather than off the address it produced. */
                                     /*is_iframe_srcdoc*/ resource != NULL, proxy, JS_UNDEFINED,
                                     &created_dom, &created_load, &s->entity);

        /* HTML §7.4.1.2 "Document state"'s resource onto the entry the realm builder has just minted, which
           §7.4.5 reads and §7.4.2.2 states before anything is populated; here the entry exists only once the
           realm does. It comes off this job's own slot, the bytes the parse is handed, so a reload re-parses
           them. Written before the parse, so no script of this document observes the entry without it. The
           slot is the question and never the string's length: `<iframe srcdoc="">` carries a real empty
           resource. */
        if (JS_IsString(nav_load_arg(s, NAV_LOAD_ARG_DOCUMENT_RESOURCE))) {
            const char *entry_resource = JS_ToCString(ctx, nav_load_arg(s, NAV_LOAD_ARG_DOCUMENT_RESOURCE));

            CHECK(entry_resource != NULL,
                  "navigable: OOM taking §7.4.1.2's document resource off the load job for its session history "
                  "entry");
            session_history_set_active_entry_resource(cctx, entry_resource);
            JS_FreeCString(ctx, entry_resource);
        } else if (JS_IsArray(nav_load_arg(s, NAV_LOAD_ARG_DOCUMENT_RESOURCE))) {
            /* §7.4.5 step 6's POST resource, which a reload of the entry re-sends. */
            JSValueConst res = nav_load_arg(s, NAV_LOAD_ARG_DOCUMENT_RESOURCE);
            JSValue pb = JS_GetPropertyUint32(ctx, res, 0), pt = JS_GetPropertyUint32(ctx, res, 1);
            size_t blen = 0;
            uint8_t *bytes = JS_GetArrayBuffer(ctx, &blen, pb);
            const char *ctype = JS_ToCString(ctx, pt);

            CHECK(ctype != NULL, "navigable: OOM taking §7.4.5's POST resource off the load job for its entry");
            session_history_set_active_entry_post(cctx, bytes, blen, ctype);
            JS_FreeCString(ctx, ctype);
            JS_FreeValue(ctx, pt);
            JS_FreeValue(ctx, pb);
        }
        /* …and §7.4.1.2's request referrer policy, the one this load fetched under, for a reload of the entry. */
        {
            const char *entry_policy = JS_ToCString(ctx, nav_load_arg(s, NAV_LOAD_ARG_REQUEST_REFERRER_POLICY));

            CHECK(entry_policy != NULL, "navigable: OOM taking §7.4.2.2's referrer policy off the load job for its "
                                        "session history entry");
            session_history_set_active_entry_request_referrer_policy(cctx, entry_policy);
            JS_FreeCString(ctx, entry_policy);
        }
        if (created_load) document_parse_task_open(ctx, &s->parse, created_dom, created_load);
    }
    opener_policy_free(&response_coop);
    embedder_policy_free(&response_ep);
    /* THE INHERITED CONTAINER'S BYTES, WHICH THIS FRAME OWNS AND THE REALM HAS ALREADY COPIED. They are freed
       unconditionally because the job always carries a container: the conversions above are the only
       producers of these pointers and none of them is conditional. */
    JS_FreeCString(ctx, inherited_csp);
    JS_FreeCString(ctx, inherited_csp_report_only);
    JS_FreeCString(ctx, inherited_integrity);
    if (inherited_referrer_policy) JS_FreeCString(ctx, inherited_referrer_policy);
    JS_FreeCString(ctx, inherited_self);
    JS_FreeCString(ctx, inherited_coep);
    JS_FreeCString(ctx, inherited_coep_endpoint);
    JS_FreeCString(ctx, inherited_coep_report_only);
    JS_FreeCString(ctx, inherited_coep_report_only_endpoint);
    JS_FreeCString(ctx, about_base);
    /* §7.4.5's document resource, here and not earlier: `body` points into these bytes and nav_create is where
       §13.2.3.2's decode copies them into the entity the load owns. */
    JS_FreeCString(ctx, resource);
    free(resp_csp);
    free(resp_csp_report_only);
    free(resp_integrity);
    free(resp_referrer_policy);
    free(resp_pp);
    free(resp_pp_report_only);
    /* AND THE LIST ITSELF, HERE RATHER THAN BEFORE THE CREATION ABOVE — see the note at the site it moved
       from. The creation reads it through core/loader/document_load_decode.h at its OPEN and never after, so
       the list owes nothing to the far side of a suspension. */
    header_list_free(&response_headers);
    /* CSP §2.2.2's self-origin bytes, which this frame owns and the realm has copied, freed after nav_create
       for `resp_csp`'s reason: the serialized container the creation was handed borrows them. */
    free(response_self);
    /* Initialised at the top of this frame and freed unconditionally — §4.4 leaves an empty record behind on
       failure, so a `free` of one that was never filled is the same operation as a free of one that was, and
       there is no path out of here that can skip it. The destination's record is the same statement: `dest` is
       url_record_init'd before the parse, so it is freeable whether or not the parse filled it. */
    url_record_free(&dest);
    mime_type_free(&computed);
    /* NO `JS_FreeCString(ctx, body)`: `body` points INTO `bodyv`'s own buffer and owns nothing, so its whole
       lifetime is that value's — which is why the release below must stay AFTER nav_create, which is where
       §13.2.3.2's decode copies the bytes into the entity the load owns. */
    JS_FreeValue(ctx, cookiesv);
    if (!JS_IsUndefined(heldv)) JS_FreeCString(ctx, held);
    JS_FreeValue(ctx, heldv);
    JS_FreeValue(ctx, bodyv);
    /* THE TWO ADDRESSES THIS FRAME OWNS — the one the navigation asked for and the one the response came from.
       `resp_url` is NULL for a destination that made no request, which is the same fact `fetches` states and
       the reason `dest_url` borrows rather than owns: one of these two is what it points at, and a free of the
       borrow would be a double free of whichever it was. */
    free(resp_url);
    JS_FreeCString(ctx, addr);
    /* AND THE STAGE ENDS WITH EVERYTHING THIS FRAME OWNED ALREADY RELEASED, which is what makes the rest point
       below a rest point at all: the creation record is the only thing left alive, and a flow parked here holds no
       borrowed string and no unanswered request. A load
       that SWAPPED browsing context groups creates no Document in this heap and has no creation to finish. */
    if (s->parse.load == NULL)
        return JS_STEP_DONE;
    /* The transfer is made in this same entry and is not itself a rest point; the rest point is inside the arm, at
       each item, so a response yields after its first item. A destination with no response (§7.4's `about:blank`)
       has been parsed whole by the creation and ended above. */
    STEP_GOTO(s->hdr.stage, NAV_LOAD_CREATE, NULL);
    STEP_JUMP(NAV_LOAD_CREATE);

    /* §7.5.2 / §7.5.3 / §7.5.4, one rest unit per entry, so the scheduler is asked between every one of them and
       a page-sized parse is preemptible and parkable; solver/rest_unit.h owns what a unit is. A unit stops early
       after a `script` end tag whose preparation owes an immediate execution, and that script runs in the next
       stage before the bytes after it are tokenized. */
    STEP_ARM(NAV_LOAD_CREATE);
    DCHECK(s->parse.load != NULL,
           "§7.4 step 14's load resumed at its fill with no load — the fetch stage transfers here only after "
           "nav_create has opened one");
    switch (document_parse_task_fill(ctx, &s->parse, &s->hdr)) {
    case DOCUMENT_PARSE_FILLED:
        return JS_STEP_YIELD;
    case DOCUMENT_PARSE_CHECKPOINT:
        return JS_STEP_CHECKPOINT;   /* re-entered at this stage once the microtask queue is empty */
    case DOCUMENT_PARSE_PAUSED:
        /* The paused script runs in this entry: the parse task holds its source text until the run's first leg
           compiles it (core/html/html_script.c), so no rest point may stand between the pause and the run. */
        STEP_GOTO(s->hdr.stage, NAV_LOAD_RUN, NULL);
        STEP_JUMP(NAV_LOAD_RUN);
    case DOCUMENT_PARSE_ENDED:
    case DOCUMENT_PARSE_ABORTED:
        break;
    }
    /* The deferred scripts the parse prepared are rows of this flow's sequence behind this job, so §13.2.7's
       "execute the deferred scripts" runs them in the order their preparation queued them. */
    if (--s->entity->refs == 0) nav_entity_destroy(ctx, s->entity);
    s->entity = NULL;
    return JS_STEP_DONE;

    STEP_ARM(NAV_LOAD_RUN);
    {
        int r = document_parse_task_run(&s->parse, &s->hdr, cb_result, out_cb, out_argc);

        if (r) return r;
        STEP_GOTO(s->hdr.stage, NAV_LOAD_CREATE, NULL);
        return JS_STEP_YIELD;
    }
}

/* What this machine owns while it fills: the load (one arm's position; a fork copies it and a teardown frees it
   without closing the stream a sibling may still fill), the decoded entity every arm reads (shared), this arm's
   parser record, and the script it is executing. Before the response and after §13.2.7 it owns nothing; its
   arguments are the header's. */
static void js_nav_load_visit(JSContext *ctx, void *st, JSStepVisit *v)
{
    NavLoadState *s = st;

    document_abort_visit(ctx, &s->abort, v);
    if (!s->parse.load) return;
    v->shared(ctx, (void **)&s->entity, &s->entity->refs, nav_entity_destroy);
    document_parse_task_visit(ctx, &s->parse, v);
}

/* The flow driving this load is gone, abandoned mid-parse, or unwound by a throw. What the visit declares is
   released by the teardown; the Document is its realm's, and an open stream left by every arm ends with it. There
   is no completion to state: this machine's result is a navigable holding a document, never a value. */
static JSValue js_nav_load_fini(JSContext *ctx, void *st, bool take_result)
{
    NavLoadState *s = st;

    (void)take_result;
    document_parse_task_fini(ctx, &s->parse);
    return JS_UNDEFINED;
}

static const JSTrampStepDef js_nav_load_def = { sizeof(NavLoadState), js_nav_load_step, js_nav_load_fini, 0,
                                                .catches_abrupt = 1,   /* the paused script's throw is reported */
                                                .visit = js_nav_load_visit,
                                                .algorithm = NAV_LOAD_ALGORITHM,
                                                .steps = NAV_LOAD_STEPS,
                                                .host_steps = 1 /* minted only as a queued task's callee */ };

/* Whether the load address `address` is bytes starting with `prefix`. A read for the enqueue's asserts. */
static bool nav_address_has_prefix(JSContext *ctx, JSValueConst address, const char *prefix)
{
    const char *a;
    bool has;

    if (!JS_IsString(address)) return false;
    a = JS_ToCString(ctx, address);
    CHECK(a != NULL, "navigable: OOM reading a document load's address");
    has = strncmp(a, prefix, strlen(prefix)) == 0;
    JS_FreeCString(ctx, a);
    return has;
}

/* `inherit_policy` is HTML §7.1.7's CLONE OF THE INITIATING DOCUMENT'S POLICY CONTAINER, and WHOSE it is
   depends on the OPERATION rather than on the navigable's state — the CREATOR's when §7.4 creates a navigable,
   the INITIATOR's when §7.4.2.2 navigates one. So the caller states it and it travels with the job, which is
   the same sentence as the address travelling: everything about where this load is going belongs to the
   operation that started it, and nothing about it can be read back off the navigable being loaded.
   IT IS ALWAYS STATED, EVEN WHEN THE CONTAINER HOLDS NO POLICIES. §7.1.7 step 3 asks whether the initiator's
   container IS NULL, not whether it holds anything, and this seam used to answer that question from the POLICY
   TEXT — so a creator with an empty CSP list crossed as "there is no container", and its `about:blank` child
   got a new container of its own instead of the clone. Nothing observable turned on it while the CSP list was
   the container's only item, which is exactly why it had to be fixed before there was a second one.
 *
 * IT IS A TASK ON THE NAVIGATION AND TRAVERSAL TASK SOURCE, WHICH IS WHAT §7.4.2.2 SAYS — "queue a global task
 * on the navigation and traversal task source" — and it was a MICROTASK, which is a different position in the
 * event loop and not a smaller one. A microtask runs inside the enqueuing flow's own checkpoint, so a load
 * jumped ahead of every task already queued (a timer that had expired, a delivered message, an event fire) and
 * ran before the script that called `open()` had reached its next task; §8.1.7's two queues exist so that
 * cannot happen, and quickjs.c states the same rule at the queues themselves.
 * IT IS ALSO WHAT MAKES A DOCUMENT'S OWN MARKUP WORK. §4.8.5's insertion steps run for every `<iframe>` in the
 * INITIAL MARKUP — at document install, before this agent's frontier is seeded — so this call happens with no
 * flow to own the callback. A TASK queued with no owner is BASELINE work that the session adopts when it opens
 * (quickjs.c's baseline_call_list); a MICROTASK queued with no owner is a should-never-happen, because a
 * microtask is queued by running script. Queueing this one as a microtask therefore did not merely mis-order
 * it: it put §7.4 step 14's load on quickjs's global list, which this engine never drains, so every page whose
 * own markup carried an `<iframe src>` aborted at the first line of the scheduler's session — which asserts
 * exactly that a job may not already be queued when a session begins. */
/* `about_base` is §7.4.5's INITIATOR BASE URL, carried for the same reason the inherited policy beside it is:
   a destination that matches `about:blank` has no response to take a base from, and by the time the JOB runs
   the only document it could ask is the one being replaced. §CLAUDE.md's "an operation that becomes a work
   item takes its inputs with it" is exactly this field. NULL for a destination that fetches. */
/* The job carries no provenance or marks: the request is made at the job, on the path of the flow running it
   (nav_path_marks), which descends from the enqueuing flow and so holds every mark it held. */
/* And §7.4.2.2's `documentResource` rides for the base URL's reason above. That algorithm's own first
   line takes "an optional POST resource, string, or null documentResource (default null)", and §4.8.5's
   *navigate an iframe or frame* fills it with "the value of element's srcdoc attribute" — a value read out of
   the RUNNING FLOW's DOM delta, which by the time this job runs may have been written by an arm that is not
   this one. So it is read at the enqueue exactly as the address and the base URL are, and for the identical
   reason: the operation takes its inputs with it. NULL for every destination that has a response of its own. */
/* `address` is the destination, a String or unknown input with no example (navigable_navigate_unknown); borrowed.
   navigable_load_enqueue below is the form for an address of bytes. */
static void nav_load_enqueue_address(JSContext *ctx, JSValueConst proxy, JSValueConst address, const Origin *origin,
                                     SerializedPolicyContainer inherit_policy, const char *about_base,
                                     const char *document_resource, const PostResource *post,
                                     const char *request_referrer_policy, SandboxFlags target_sandbox_flags)
{
    /* THE SIZE IS THE SLOT LIST'S LAST MEMBER AND EVERY ASSIGNMENT BELOW NAMES ITS SLOT — see the enum beside
       NAV_LOAD_STEPS for the incident that cost, and for why a hand-written extent standing beside a
       hand-written enumeration is two copies of one number with only one of them ever read. */
    JSValueConst argv[NAV_LOAD_ARG_COUNT];
    JSValue fn, url, org, csp, self, about, res;
    JSValue coep, coep_endpoint, coep_ro, coep_ro_endpoint, integ, refpol, reqpol, initdoc, cspro;

    DCHECK(g_nav_load_stepid >= 0, "a document load was enqueued before navigable_init registered its job");
    /* HTML §7.4.2.2 Beginning navigation: "Set the ongoing navigation for navigable to navigationId", which
       abandons any load of this navigable enqueued before it (js_nav_load_step). Every caller begins a
       navigation: a navigate, a reload, a create's first navigation and a fresh open. */
    const uint32_t navigation_id = window_proxy_set_ongoing_navigation(proxy);
    DCHECK(JS_IsString(address) ||
               (concolic_is(address) && document_resource == NULL && post == NULL && about_base == NULL),
           "a document load was enqueued with an address that is neither bytes nor an unknown, or with an unknown "
           "beside a resource or an about base URL, which only an `about:` destination of bytes carries");
    url = JS_DupValue(ctx, address);
    /* §7.4.2.2's initiatorOriginSnapshot — "set initiatorOriginSnapshot to sourceDocument's origin" — WHICH IS
       NOT THE DESTINATION'S. The job determines the destination's with §7.3.2.1 when the response arrives, out
       of this value and the response's own final sandboxing flag set (§7.4.5); what rides here is the INPUT
       that determination takes, and it is an input of the OPERATION in exactly §scheduler's sense — the
       initiator is the document whose script ran, and by the time the job runs the only document it could ask
       is the one being replaced.
       IT TRAVELS AS A HANDLE, NOT AS ITS SERIALIZATION, because §7.3.2.1's steps 3 and 4 return sourceOrigin
       ITSELF: a serialization would mint a second record for an inherited origin, and an `about:blank` child
       would come back cross-origin to the document that navigated it. */
    DCHECK(origin != NULL, "a document load was enqueued with no §7.4.2.2 INITIATOR ORIGIN — every operation "
                           "that enqueues a load has a source document, and §7.3.2.1 steps 3 and 4 return that "
                           "document's origin record for an `about:` destination");
    /* AND IT IS THIS AGENT'S, WHICH IS §7.4.2.2's OWN AGENT STEP READ FROM THE OTHER SIDE: the algorithm
       continues in the agent of the navigable's active document, and an instance is an ORIGIN-KEYED agent
       cluster (SECURITY.md), so every document that can reach this call has this agent's principal. Asserted
       rather than assumed because the value now DECIDES something — it is what §7.3.2.1 inherits for an `about:`
       destination — where before it was merely carried. */
    DCHECK(origin_same(origin, origin_agent()),
           "a document load was enqueued with an INITIATOR ORIGIN that is not this agent's — an instance is an "
           "origin-keyed agent cluster, so a document at another principal is another INSTANCE and its "
           "navigations are that instance's to begin (§7.4.2.2 queues them onto its event loop, not ours)");
    org = JS_NewUint32(ctx, origin_id(origin));
    CHECK(!JS_IsException(org), "the document-load job's origin could not be allocated");
    /* §7.1.7'S CONTAINER, ITEM BY ITEM, ONTO THE JOB. A container with no policies crosses as the EMPTY STRING
       and never as null: the reader reconstitutes a container from these slots, and a null slot would say
       "there was no container" — §7.1.7 step 3's question, answered from the wrong field.
       CSP §2.2's SELF-ORIGIN travels as its SERIALIZATION and not as a handle, unlike the destination's origin
       above. That origin travels as a handle because §7.3.2.1's answer for the destination is an IDENTITY a
       re-derivation would lose; this one is measured only against a URL's origin (§6.7.2.8's `'self'` arm is
       its sole reader), and both bullets of that arm read components an OPAQUE origin has none of — so the
       identity a serialization drops decides nothing here, and the bytes are what the realm boundary below
       takes anyway. */
    DCHECK(serialized_policy_container_exists(inherit_policy),
           "a document load was enqueued with NO §7.1.7 policy container for its initiator — the operation that "
           "enqueued it has a document and every document has a container, so an absence here is an operation "
           "that read one off the navigable being loaded instead of carrying its own");
    csp = JS_NewString(ctx, inherit_policy.csp ? inherit_policy.csp : "");
    CHECK(!JS_IsException(csp), "the document-load job's inherited policy could not be allocated");
    cspro = JS_NewString(ctx, inherit_policy.csp_report_only ? inherit_policy.csp_report_only : "");
    CHECK(!JS_IsException(cspro), "the document-load job's inherited report-only policy could not be allocated");
    self = JS_NewString(ctx, inherit_policy.self_origin);
    CHECK(!JS_IsException(self), "the document-load job's inherited self-origin could not be allocated");
    /* §7.1.4'S ITEM, ALL FOUR OF IT, BECAUSE §7.1.7'S CLONE MOVES A CONTAINER WHOLE. The two VALUES ride as the
       section's own TOKENS rather than as the enum's integers: a job is a record like the `navigable.create`
       notice is, and a record carrying `1` for `require-corp` is a contract whose two ends agree only by
       accident of declaration order (embedder_policy.h states the rule for both). */
    coep = JS_NewString(ctx, embedder_policy_value_token(inherit_policy.embedder.value));
    CHECK(!JS_IsException(coep), "the document-load job's inherited embedder policy could not be allocated");
    coep_endpoint = JS_NewString(ctx, inherit_policy.embedder.endpoint);
    CHECK(!JS_IsException(coep_endpoint),
          "the document-load job's inherited embedder reporting endpoint could not be allocated");
    coep_ro = JS_NewString(ctx, embedder_policy_value_token(inherit_policy.embedder.report_only_value));
    CHECK(!JS_IsException(coep_ro),
          "the document-load job's inherited report-only embedder policy could not be allocated");
    coep_ro_endpoint = JS_NewString(ctx, inherit_policy.embedder.report_only_endpoint);
    CHECK(!JS_IsException(coep_ro_endpoint),
          "the document-load job's inherited report-only embedder endpoint could not be allocated");
    /* …AND §7.1.7's INTEGRITY POLICY ITEM, ON THE SAME ARGUMENT VECTOR AND FOR THE SAME REASON THE EMBEDDER
       POLICY IS ALL FOUR OF IT: §7.1.7's clone moves a container WHOLE, so an item this job does not carry is
       an item the loaded Document does not inherit. It rides as the header TEXT, which is the form
       core/frame/policy_container.h says a container travels in, and the EMPTY STRING is a creator that
       stated no policy — the same spelling `csp` uses two screens up, so neither end has to tell an absent
       item from an empty one. */
    integ = JS_NewString(ctx, inherit_policy.integrity_policy ? inherit_policy.integrity_policy : "");
    CHECK(!JS_IsException(integ), "the document-load job's inherited integrity policy could not be allocated");
    /* …AND ITS REFERRER POLICY ITEM, where "" is a stated policy and JS_NULL is a creator that states none. */
    refpol = inherit_policy.referrer_policy ? JS_NewString(ctx, inherit_policy.referrer_policy) : JS_NULL;
    CHECK(!JS_IsException(refpol), "the document-load job's inherited referrer policy could not be allocated");
    /* THE INITIATOR'S BASE URL, RESOLVED NOW AND NOT IN THE JOB — the same sentence the address above is
       resolved by: by the time the job runs, the document it would ask is the one being replaced. */
    DCHECK(about_base == NULL || *about_base,
           "a document load was enqueued with an EMPTY about base URL — §7.4.5's null is the absence of the "
           "value, which is what a destination that fetches has, and an empty string is neither");
    about = about_base ? JS_NewString(ctx, about_base) : JS_NULL;
    CHECK(!JS_IsException(about), "the document-load job's about base URL could not be allocated");
    /* §7.4.2.2's `documentResource`, AND THE ONE ADDRESS IT MAY ARRIVE WITH. §7.4.5 reads a resource in exactly
       one constructor — create navigation params from a SRCDOC resource, whose response it gives the URL
       `about:srcdoc` — so a resource riding any other destination is a document body nothing would parse, and
       an `about:srcdoc` carrying none is the empty frame §4.8.5's arm used to produce. The pair is asserted
       HERE because this is the one place all three callers converge, and it is ASSERTED rather than described
       because the step reads the resource off one slot and the ADDRESS off another: a disagreement between the
       two makes a Document whose body came from one navigation and whose origin, base URL and policy container
       were determined for a different one. */
    DCHECK(document_resource == NULL || nav_address_has_prefix(ctx, address, "about:srcdoc"),
           "a document load was enqueued with §7.4.2.2's DOCUMENT RESOURCE on a destination that is not "
           "`about:srcdoc` — §7.4.5 \"Populating a session history entry\" reads a resource in exactly one "
           "constructor, create navigation params from a srcdoc resource, and that constructor states its own "
           "response's URL; a resource on any other address is a document body this load would hand to a frame "
           "whose origin, base URL and policy container were determined for somewhere else");
    /* …AND §7.4.5's OTHER OPERAND OF THAT SAME CONSTRUCTOR, WHICH IS THE HALF NOTHING ASSERTED. create
       navigation params from a srcdoc resource returns navigation params with TWO rows read off the entry and
       not one: its response body is "the UTF-8 encoding of documentResource" and its about base URL is
       "entry's document state's about base URL". §2.4.3 "Document base URLs"' fallback base URL makes the
       second REQUIRED for exactly this Document — its first step is "if document is an iframe srcdoc
       document", whose own steps are "Assert: document's about base URL is non-null" and "return document's
       about base URL" — and core/dom/document.c states that assert from the other side. So a load carrying
       the markup and no base URL does not show an EMPTY frame: it builds a Document that ABORTS the first time
       anything in it resolves a relative URL, in a file that composed neither slot, under a message naming
       whoever created the Document as at fault.
       THE PAIR HOLDS TODAY BY TWO EXPRESSIONS HAPPENING TO AGREE, WHICH IS WHY IT IS ASSERTED RATHER THAN
       DESCRIBED. All three callers spell the about base URL `strncmp(addr, "about:", 6) == 0 ?
       document_base_url(ctx) : NULL`, and the assert above forces a resource's address to be `about:srcdoc`,
       which starts with `about:` — so the consistency is a coincidence of two independent derivations, and a
       fourth caller is all it takes to end it. The fourth is ALREADY NAMED, at this function's cross-instance
       arm: that `DFAIL` says a peer handed §7.4.5's resource ALONE aborts in the peer's own §2.4.3, and a
       peer's host routes the load it provisions back through THIS call — so the refusal lands here, where both
       slots were composed, naming the field the notice would still not carry.
       A DCHECK AND NOT A CHECK, because the asserted value is this codebase's own and a page cannot reach it:
       `srcdoc` being specified forces the address, the address forces that ternary's live arm, and what the
       arm answers is this engine's computation. What reaches it is a CALLER that stopped stating one.
       RETIREMENT: this argument goes when the about base URL is read off ONE slot instead of re-derived per
       caller. §7.4.1.2 "Document state" declares it as a row of the entry — "an about base URL, which is a
       URL or null, initially null", "a snapshot of the initiator Document's document base URL" — and an entry
       that holds it makes the two derivations one and this coincidence a construction. */
    DCHECK(document_resource == NULL || about_base != NULL,
           "a document load was enqueued with §7.4.2.2's DOCUMENT RESOURCE and NO ABOUT BASE URL — §7.4.5 "
           "\"Populating a session history entry\"'s create navigation params from a srcdoc resource reads BOTH "
           "off the entry, the response body being the UTF-8 encoding of the resource and the about base URL "
           "being the entry's document state's, so a resource without one is half of one constructor's input. "
           "§2.4.3 \"Document base URLs\"' fallback base URL asserts a non-null about base URL for an iframe "
           "srcdoc document and core/dom/document.c holds that assert too, so this load would build a Document "
           "that aborts THERE for a field this call had and did not pass. Pass §7.4.2.2's "
           "initiatorBaseURLSnapshot: for a load this instance began it is the initiator's document base URL, "
           "and for a child whose document BODY crossed from another INSTANCE it is the field that has to "
           "cross beside the resource");
    /* JS_NULL AND NOT THE EMPTY STRING, because `<iframe srcdoc="">` is a real and DIFFERENT destination: the
       attribute is SPECIFIED, so §4.8.5's step 1 takes its arm and the frame shows an empty HTML document with
       this document's origin and base URL. An absent resource is the other constructor entirely. The step asks
       the SLOT (JS_IsString) and never the string, for the reason the about-base-URL slot beside it is asked
       that way — `JS_ToCString(JS_NULL)` answers "null", which is four bytes of document. */
    /* A POST resource rides as the pair [body, content-type], the body an ArrayBuffer copy of its bytes. */
    DCHECK(document_resource == NULL || post == NULL,
           "§7.4.2.2's documentResource is a string, a POST resource or null, and this load was given two arms");
    if (post) {
        JSValue pb = JS_NewArrayBufferCopy(ctx, post->body, post->body_len);
        JSValue pt = JS_NewString(ctx, post->content_type);

        res = JS_NewArray(ctx);
        CHECK(!JS_IsException(pb) && !JS_IsException(pt) && !JS_IsException(res),
              "the document-load job's POST resource could not be allocated");
        nav_list_put(ctx, res, 0, pb);
        nav_list_put(ctx, res, 1, pt);
    } else {
        res = document_resource ? JS_NewString(ctx, document_resource) : JS_NULL;
    }
    CHECK(!JS_IsException(res), "the document-load job's document resource could not be allocated");
    /* §7.4.2.2's referrerPolicy, which becomes the entry's document state's request referrer policy: read off
       the operation (the container's `referrerpolicy`, a hyperlink's, `noreferrer`) when it is enqueued. */
    DCHECK(request_referrer_policy != NULL && fetch_is_referrer_policy(request_referrer_policy),
           "a document load was enqueued with no §7.4.2.2 referrer policy, or with a token Referrer Policy §3 does "
           "not define — every caller states its operation's, the empty string included");
    reqpol = JS_NewString(ctx, request_referrer_policy);
    CHECK(!JS_IsException(reqpol), "the document-load job's request referrer policy could not be allocated");
    /* §7.4.2.2's sourceDocument: every caller enqueues from the initiator's own realm (the creator for a create,
       the navigating document for a navigate, the reloading one for a reload). */
    initdoc = JS_NewString(ctx, world_doc_name(document_doc(ctx)));
    CHECK(!JS_IsException(initdoc), "the document-load job's initiator document could not be allocated");
    argv[NAV_LOAD_ARG_PROXY] = proxy;
    argv[NAV_LOAD_ARG_URL] = url;
    argv[NAV_LOAD_ARG_INITIATOR_ORIGIN] = org;
    argv[NAV_LOAD_ARG_CSP] = csp;
    argv[NAV_LOAD_ARG_CSP_REPORT_ONLY] = cspro;
    argv[NAV_LOAD_ARG_SELF_ORIGIN] = self;
    argv[NAV_LOAD_ARG_ABOUT_BASE] = about;
    argv[NAV_LOAD_ARG_COEP] = coep;
    argv[NAV_LOAD_ARG_COEP_ENDPOINT] = coep_endpoint;
    argv[NAV_LOAD_ARG_COEP_REPORT_ONLY] = coep_ro;
    argv[NAV_LOAD_ARG_COEP_REPORT_ONLY_ENDPOINT] = coep_ro_endpoint;
    argv[NAV_LOAD_ARG_INTEGRITY] = integ;
    argv[NAV_LOAD_ARG_REFERRER_POLICY] = refpol;
    argv[NAV_LOAD_ARG_DOCUMENT_RESOURCE] = res;
    argv[NAV_LOAD_ARG_REQUEST_REFERRER_POLICY] = reqpol;
    argv[NAV_LOAD_ARG_INITIATOR_DOCUMENT] = initdoc;
    argv[NAV_LOAD_ARG_SANDBOX_FLAGS] = JS_NewUint32(ctx, target_sandbox_flags);
    argv[NAV_LOAD_ARG_NAVIGATION_ID] = JS_NewUint32(ctx, navigation_id);
    argv[NAV_LOAD_ARG_INCOMING_DOCUMENT] = JS_NULL;
    fn = JS_NewStepClosure(ctx, g_nav_load_stepid, 0, COUNTOF(argv), argv);
    CHECK(!JS_IsException(fn), "the document-load job's callee could not be allocated");
    JS_EnqueueCallTask(ctx, fn, 0, NULL, TASK_SOURCE_NAVIGATION_AND_TRAVERSAL);   /* §7.4.2.2 step 24.3's task */
    JS_FreeValue(ctx, reqpol);
    JS_FreeValue(ctx, initdoc);
    JS_FreeValue(ctx, res);
    JS_FreeValue(ctx, integ);
    JS_FreeValue(ctx, refpol);
    JS_FreeValue(ctx, cspro);
    JS_FreeValue(ctx, coep_ro_endpoint);
    JS_FreeValue(ctx, coep_ro);
    JS_FreeValue(ctx, coep_endpoint);
    JS_FreeValue(ctx, coep);
    JS_FreeValue(ctx, about);
    JS_FreeValue(ctx, self);
    JS_FreeValue(ctx, csp);
    JS_FreeValue(ctx, org);
    JS_FreeValue(ctx, url);
    JS_FreeValue(ctx, fn);
}

static void navigable_load_enqueue(JSContext *ctx, JSValueConst proxy, const char *addr, const Origin *origin,
                                   SerializedPolicyContainer inherit_policy, const char *about_base,
                                   const char *document_resource, const PostResource *post,
                                   const char *request_referrer_policy, SandboxFlags target_sandbox_flags)
{
    JSValue address = JS_NewString(ctx, addr);

    CHECK(!JS_IsException(address), "the document-load job's address could not be allocated");
    nav_load_enqueue_address(ctx, proxy, address, origin, inherit_policy, about_base, document_resource, post,
                             request_referrer_policy, target_sandbox_flags);
    JS_FreeValue(ctx, address);
}

/* §7.4.2.2's NAVIGATE, for a navigable this agent already holds. It RESOLVES the destination and ENQUEUES the
 * load; the document arrives later, which is what the spec says from both ends — `open()` hands back a
 * WindowProxy at its own call site, and the navigable it names is still showing what it was showing.
 *
 * THE ADDRESS IS RESOLVED AGAINST THE NAVIGATING DOCUMENT, not against the target's — §8.1.3.2 "Environment
 * settings objects"' API base URL (§4.4 stood here and is "Grouping content")
 * belongs to the document whose script ran, which for `open("/x", "_self")` happens to be the same document
 * and for `open("/x", "someFrame")` is not. Resolving it HERE and not in the job is that sentence: by the time
 * the job runs, the only document it could resolve against is the one being replaced.
 *
 * `documentResource` IS §7.4.2.2's OWN THIRD INPUT AND NOT AN ADDITION HERE — see navigable.h for what the
 * value is. It is CARRIED rather than read off the frame being navigated for the same sentence the address
 * above is resolved by: §4.8.5's *navigate an iframe or frame* passes "the value of element's srcdoc attribute"
 * off the ELEMENT in the initiating flow's DOM delta, and by the time the job runs the only document this
 * function could ask is the one being replaced. */
const char *navigable_history_handling(JSContext *ctx, const char *url, const char *requested)
{
    const char *resolved = requested;

    DCHECK(requested != NULL && (!strcmp(requested, "auto") || !strcmp(requested, "replace")),
           "§7.4.2.2's navigate was given a NavigationHistoryBehavior other than \"auto\" or \"replace\" — its "
           "\"push\" is a resolved value, never an argument");
    /* Step 14: "auto" is a replace where url equals the active document's URL, the whole URL, fragment
       included, which is what makes `location.href = location.href` a replace and `location.hash = "#b"` from
       `#a` a push. */
    if (!strcmp(requested, "auto")) resolved = strcmp(url, document_url(ctx)) == 0 ? "replace" : "push";
    /* Step 15, HTML §7.4.2.1 Supporting concepts' "the navigation must be a replace": url's scheme is
       `javascript` (a serialized URL opens with its scheme and ":") or the document is the initial about:blank. */
    if (!strncmp(url, "javascript:", sizeof "javascript:" - 1) || session_history_is_initial_about_blank(ctx))
        resolved = "replace";
    return resolved;
}

/* HTML §7.4.2.1 "Supporting concepts"' snapshot target snapshot params, its sandboxing flags: "the result of
   determining the creation sandboxing flags given targetNavigable's active browsing context and targetNavigable's
   container" (§7.1.5), taken when a navigation or reload begins. A child's `<iframe>` attribute is parsed as it
   stands now, since §4.8.5's flags "only take effect when the content navigable of the iframe element is
   navigated"; a navigable with no container answers its popup sandboxing flag set, fixed at §7.3.1.7's create and
   held as its creation flags.
   Named residual: a child whose container is in a peer instance answers the set its creation carried. Next diff
   builds: the container's instance stating the re-snapshot on the navigation's record. Absence shows as a frame
   whose cross-origin parent rewrote `sandbox` keeping its creation flags after a navigation. */
static SandboxFlags nav_snapshot_sandbox_flags(JSContext *ctx, JSValueConst proxy)
{
    JSValue container = window_proxy_container(ctx, proxy);
    SandboxEmbedder embedder;
    char *attr;
    JSContext *container_realm;

    if (!JS_IsObject(container)) return window_proxy_creation_sandbox_flags(proxy);
    attr = element_attr_get(ctx, container, "sandbox");
    embedder.iframe_flags = attr ? sandbox_parse_directive(attr, strlen(attr)) : 0;
    free(attr);
    container_realm = document_realm_of(node_of(container));
    DCHECK(container_realm != NULL, "a navigable's container element has a node document with no realm");
    embedder.document_flags = document_active_sandbox_flags(container_realm);
    JS_FreeValue(ctx, container);
    return sandbox_creation_flags(&embedder, 0);
}

static JSValue nav_navigate_load(JSContext *ctx, JSValueConst proxy, const char *url, const char *document_resource,
                                 const PostResource *post, const char *referrer_policy, bool initial_insertion)
{
    char *addr = NULL;
    const Origin *origin = NULL;
    /* §7.4.2.2 step 21's scheme test, answered by the one component that parses this destination — see
       child_address, and the branch below for why it is served HERE and asserted unreachable at the create. */
    bool is_javascript = false;
    int prov, driven;
    SandboxFlags target_flags;

    DCHECK(window_proxy_is(proxy), "something that is not a WindowProxy was navigated");
    /* AND IT IS ONE OF THIS AGENT'S, asked BEFORE anything is read off it. §7.1's rules for choosing a
       navigable can hand this a navigable whose active document a PEER instance holds, and every fact the
       navigation needs — its target snapshot params, its policy container, the Document it creates — belongs
       to that instance. The check that used to catch this stood after the destination was resolved and spoke
       about the DESTINATION's origin, which is a different question with a different answer. */
    DCHECK(!window_proxy_is_remote(proxy),
           "§7.4.2.2's navigate was asked to navigate a navigable whose ACTIVE DOCUMENT a PEER instance holds "
           "— the navigation's target snapshot params, its policy container and the Document it creates are "
           "all that instance's, so this is a host route like §7.4's create notice and not a load this agent "
           "can perform");
    /* §7.4.2.2 step 17's targetSnapshotParams, which the load job carries. */
    target_flags = nav_snapshot_sandbox_flags(ctx, proxy);
    if (!child_address(ctx, url, target_flags, &addr, &origin, &is_javascript)) {
        free(addr);
        return JS_UNDEFINED;   /* §7.4 step 4: the caller turns this into a SyntaxError */
    }
    /* §7.4.2.2 STEP 21 — "If url's scheme is `javascript`: QUEUE A GLOBAL TASK on the navigation and traversal
     * task source given navigable's active window to NAVIGATE TO A javascript: URL … and RETURN."
     *
     * THIS SCHEME TEST WAS WRITTEN AS STEP 16 EVERYWHERE IN THIS FILE, AND 16 NAMES A DIFFERENT STEP OF THE
     * SAME ALGORITHM: "If navigable's parent is non-null, then set navigable's is delaying load events to
     * true". That is not this reading's own count against the tree's — core/dom/document.c corrected its own
     * citation of this algorithm and named 16 the is-delaying-load-events step and 17 the target-snapshot one,
     * which is the same numbering the scheme test is 21 under. Counted over the TOP-LEVEL items of
     * `navigate`'s one step list, with the sub-lists under its earlier steps kept at their own depth.
     *
     * IT IS THE WHOLE OF WHAT THIS SCHEME GETS, and the return is the load-bearing half: nothing is fetched,
     * no session history entry is built for the URL (HTML §7.4.2.3.2's own note — "javascript: URLs are never
     * stored in session history, and so can never be traversed to"), and the document the navigable is
     * showing stays exactly where it is unless the program's completion value is a string.
     *
     * WHAT MADE THIS THE RIGHT SITE is that every navigation converges here — core/frame/location.c's twelve
     * algorithms, core/html/hyperlink.c's activation behaviour and core/html/html_iframe.c's process-the-
     * iframe-attributes all reach §7.4.2.2 through this one function — so the branch is written once. A copy at
     * whichever caller a failure happened to name would be one builtin answering differently depending on how
     * the page spelled the navigation, which is exactly the shape the load job below already crashes about.
     *
     * §7.4.2.3.2's STEPS 1-3 ARE NOT THIS BUILD'S: step 1's assert is over a historyHandling this function does
     * not carry (navigable_history_handling resolves `javascript:` to "replace"
     * before it gets here, which is §7.4.2.1's "the navigation must be a replace"'s first disjunct), and steps
     * 2-3 read and clear §7.4.2.5's ongoing navigation. Named residual. Not covered: a `javascript:` navigation
     * setting it before the scheme branch, as §7.4.2.2 does, and steps 2-3. Next diff sets it here and hands the
     * ID to the §7.4.2.3.2 task. Absence shows as a load begun before a `javascript:` navigation of the same
     * navigable committing after it.
     * STEP 4 IS BUILT AND IS A SECURITY RETURN, not a formality: "if initiatorOrigin is not same
     * ORIGIN-DOMAIN with targetNavigable's active document's origin, then return". The initiator is the
     * document whose script ran, which is `ctx`, and window_proxy_same_origin_domain_of is §7.1.1's other
     * algorithm asked of the TARGET from the asking realm — the same comparison `iframe.contentDocument` is
     * filtered by, and the reason `document.domain` participates.
     * STEPS 5-6 ARE A COMPUTED "Allowed" RATHER THAN AN OMISSION, and they are ONE test in two steps: step 5's
     * request exists only to be handed to step 6, which the standard says in its own note ("this is a synthetic
     * request solely for plumbing into the next step. It will never hit the network"). Step 6 is CSP §4.2.4
     * "Should navigation request of type be blocked by Content Security Policy?", which runs each directive's
     * PRE-NAVIGATION CHECK, and `form-action` (CSP §6.4.1.1 "form-action Pre-Navigation Check") is the only
     * directive that defines one — its first step past the assert is "if navigation type is `form-submission`",
     * and §7.4.2.2 step 1 makes cspNavigationType "other" for every navigation with no form data entry list. A
     * navigation reached through this function has none (core/html/html_form.c submits through its own path),
     * so no policy of any document can block it and the answer is "Allowed" for the reason the standard gives
     * rather than for want of the check.
     * STEP 7 IS THE EVALUATION, and steps 9-14's new Document is where the completion value goes — which is
     * the ONE place that value exists, so the string arm crashes by name in solver/engine.c rather than here.
     * Step 8 is the arm every program with a non-String completion value takes: "if initialInsertion is true,
     * container is non-null, and targetNavigable's active document's is initial about:blank is true", the
     * iframe load event steps (navigable_javascript_url_null). `initial_insertion` rides the queued program's
     * row to the completion, and its one true caller is §4.8.5's post-connection steps for an `<iframe>` whose
     * `src` is a `javascript:` URL at insertion.
     *
     * IT IS WRITTEN ABOVE STEP 15'S ASSERTION AND THE TWO ARMS ARE DISJOINT, which is why the order here does
     * not restate the standard's. Step 15's third conjunct is "url equals navigable's ACTIVE SESSION HISTORY
     * ENTRY's URL with exclude fragments set to true", and no entry's URL is ever a `javascript:` URL —
     * §7.4.2.3.2's own note again — so a destination cannot satisfy both tests and neither arm can hide the
     * other.
     *
     * IT RUNS IN THE TARGET NAVIGABLE'S REALM, which step 7's OWN algorithm states outright — "evaluate a
     * `javascript:` URL" is defined inside §7.4.2.3.2 and numbered from one of its own, and its step 4 is "let
     * settings be targetNavigable's active document's relevant settings object". The two step lists are not
     * interchangeable and reading them as one is how this block came to cite §7.4.2.3.2's step 5 (a synthetic
     * request) for a sentence about a settings object. It is not always `ctx`: an
     * `<a href="javascript:x=1" target="frame">` writes `x` into the FRAME's global, where a later script of
     * that document reads it. The proxy is asserted local above, so the realm is this heap's. */
    if (is_javascript) {
        JSContext *target;

        if (!window_proxy_same_origin_domain_of(ctx, proxy)) {
            free(addr);
            return JS_DupValue(ctx, proxy);              /* §7.4.2.3.2 step 4's return */
        }
        /* THE TARGET'S ACTIVE DOCUMENT IS MATERIALIZED BY THE ASK, WHICH IS WHY NOTHING HERE DEMANDS IT WAS
           ALREADY. "Evaluate a `javascript:` URL" step 4 wants the settings object of the target navigable's
           ACTIVE DOCUMENT, and a navigable nothing has read through yet HAS one — the initial about:blank
           §7.3.2.1 created it with. What it does not have is a REALM, because this engine builds that lazily on
           the first read that reaches through the navigable (navigable.h states which navigable is materialized
           WHEN), and window_proxy_realm IS such a read: window_proxy.c's proxy_realm builds this Document from
           no response, which is the same Document and the same absence of a fetch a property read through the
           same proxy would produce.
           A DCHECK STOOD HERE REQUIRING THE NAVIGABLE TO BE MATERIALIZED ALREADY, and it was wrong twice. It
           was a precondition on its own successor — the line below is what establishes it — and its message
           instructed the next reader to materialize "here (navigable_realm, with no response)", which is the
           call proxy_realm already makes and would have made this the SECOND caller of a function that has
           exactly one. `iframe.src = "javascript:…"` on a frame inserted without one is the ordinary spelling
           that took it: §4.8.5's attribute change steps reach §7.4.2.2 with the frame still holding the
           about:blank its insertion created, which is precisely the document the standard names. */
        target = window_proxy_realm(ctx, proxy);
        DCHECK(target != NULL,
               "materializing the target navigable's active document answered no realm — nav_create "
               "CHECKs that the host's realm builder produced one, so a null here is that guarantee having "
               "come apart between the build and this read");
        /* `addr` AND NOT `url`, because "evaluate a `javascript:` URL" step 1 is "let urlString be the result
           of running the URL SERIALIZER on url" and its step 2 removes a leading `javascript:` from THAT
           (§7.4.2.3.2's own steps 1-2 are the historyHandling assert and the ongoing-navigation test, and this
           block cited them for this sentence until the two lists were told apart) — core/html/hyperlink.c
           hands this function a raw `href` attribute value, so `<a href="JavaScript:x()">` reaches here with a
           prefix step 2 would not find and the whole URL would run as the program. */
        navigable_evaluate_javascript_url(target, addr, initial_insertion);
        free(addr);
        return JS_DupValue(ctx, proxy);
    }
    /* HTML §7.3.2.1 "Creating browsing contexts"' DETERMINE THE ORIGIN IS NOT ASKED HERE, AND THAT IS
       §7.4.5's ORDER RATHER THAN A DEFERRAL.
       §7.4.2.2 "Beginning navigation" never determines the destination's origin — it snapshots the INITIATOR's
       ("set initiatorOriginSnapshot to sourceDocument's origin") and puts it on the document state. The
       destination's origin is born one algorithm later, inside §7.4.5 "Populating a session history entry"'s
       create-navigation-params-by-fetching: "set responseOrigin to the result of determining the origin given
       RESPONSE'S URL, finalSandboxFlags, and entry's document state's initiator origin" — after the manual
       redirect loop, and out of a flag set that the response's own CSP contributes to.
       ASKING IT HERE ASKED A QUESTION WHOSE ANSWER DID NOT EXIST YET, and the answer it got was wrong in two
       ways that are not edge cases: a request to this origin that 302s off it is a cross-instance document
       this side would have called local, and a response carrying `Content-Security-Policy: sandbox` mints a
       fresh opaque origin that no reading of the REQUEST url can produce. The load job below is where both
       inputs exist, so §7.3.2.1 runs there, once, and the cross-agent question is asked of ITS answer.
       WHAT THE JOB CARRIES IS THEREFORE THE INITIATOR'S ORIGIN — §7.4.2.2's initiatorOriginSnapshot, which is
       an INPUT of this operation in the sense §scheduler means (this realm's document is the one whose script
       ran, and by the time the job runs the only document it could ask is the one being replaced), where the
       destination's origin is an OUTPUT of the fetch the job performs. */
    /* AND THE ONE ARM WHERE THE TWO RUNS OF §7.3.2.1 MUST AGREE IS ASSERTED, so `child_address`'s answer is read
       rather than discarded: an `about:` destination has no response, so the job's run sees the same null-URL/
       about:blank case with the same source origin and must reach the same RECORD — steps 3 and 4 return
       `sourceOrigin` itself, and that identity is what makes a `data:` document's about:blank child same origin
       with it. Step 1 mints a fresh opaque origin under the sandboxed origin flag, which the two runs read from the
       one snapshot, so only that case may answer two records. */
    DCHECK(strncmp(addr, "about:", 6) != 0 || (target_flags & SANDBOX_ORIGIN) || origin == origin_agent(),
           "§7.3.2.1's determine-the-origin answered something other than the INITIATOR's origin record for an "
           "`about:` destination — steps 3 and 4 return sourceOrigin ITSELF, and the load job re-runs the same "
           "algorithm over the same URL with the same source, so a second answer here means the two runs have "
           "come apart and the loaded Document would be cross-origin to the document that navigated it");
    /* §7.1.7's INITIATOR POLICY CONTAINER — this document's, because THIS realm is the one whose script ran.
       It is the whole container and never one of its items: §7.1.7's clone moves every item at once, and the
       operation is what says whose clone it is. */
    /* §7.4.2.2 "Beginning navigation" STEP 15 IS ASKED BY THE CALLER AND CLOSED HERE, which is the shape a
       dispatch over "what is this destination" has to have: one component answers it (core/frame/
       session_history.h's session_history_is_fragment_navigation, over the ACTIVE SESSION HISTORY ENTRY's URL)
       and every consumer that must not serve an arm asserts it is unreachable for that arm. The number read 11
       at every site that named this test, and step 11 is the lazy-load one — "if container is an iframe element
       and will lazy load element steps given container returns true, then stop intersection-observing a lazy
       loading element container and set container's lazy load resumption steps to null" — which has nothing to
       do with fragments, so 11 is written down here rather than merely replaced and cannot be "corrected" back.
       core/frame/location.c carries the depth-tracked count 15 came from and the two counts of this same
       algorithm it agrees with.
       WITHOUT THIS ASSERTION the fragment arm is silent rather than absent: a destination that differs from
       the current address only in its fragment would be FETCHED, and the response would install a SECOND
       Document over the one whose script is mid-flight —
       every `location.hash = "#/route"` router torn down by its own route change, with nothing to say so.
       IT IS NOT A SECOND OPINION. The predicate has one implementation and this is a reader of it, so a caller
       that routes correctly and a caller that does not are told apart HERE rather than each deciding for
       itself. `open(url, name)` at an address that differs only in its fragment is the route that reaches this:
       §7.4.2.2 owes it §7.4.2.3.3 too, and what it needs is the same conversion core/frame/location.c's members
       took — the member becomes a machine, because §7.4.2.3.3 runs the page's `navigate` and `popstate`
       listeners and this function cannot suspend.
       IT IS ASKED ONLY OF THIS REALM'S OWN NAVIGABLE, because §7.4.2.2 step 15 compares against the TARGET
       navigable's active session history entry and this engine's session history is a PER-REALM record: asking
       `ctx` about a navigable whose record is another realm's would answer a different navigable's question and
       assert on the answer. A cross-navigable navigate (`open(url, "someFrame")`) therefore reaches this
       unasked, which is a gap named at the one site that could close it rather than a silently different
       answer — core/frame/session_history.c's sh_entries is where the one-navigable-per-record assumption is
       already asserted, and giving the predicate a navigable is what lifts both. */
    /* Step 15's first conjunct is "documentResource is null", so a POST to this address with a fragment is a
       cross-document navigation. */
    DCHECK(JS_VALUE_GET_PTR(proxy) != JS_VALUE_GET_PTR(document_window_proxy(ctx)) || post != NULL ||
           !session_history_is_fragment_navigation(ctx, addr),
           "§7.4.2.2's navigate reached its cross-document arm with a destination its own step 15 says is a "
           "FRAGMENT NAVIGATION — the address equals this navigable's active session history entry's URL with "
           "exclude fragments set to true and has a non-null fragment, so the spec runs §7.4.2.3.3's NAVIGATE "
           "TO A FRAGMENT and RETURNS. That algorithm is built (core/frame/session_history.h's "
           "session_history_fragment_nav_*) and this call site cannot drive it, because it fires the page's "
           "`navigate` and `popstate` listeners and this is a plain C function with no flow to suspend. Route "
           "the CALLER: make it a step machine that asks session_history_is_fragment_navigation before it gets "
           "here and drives session_history_fragment_nav_run when the answer is yes, exactly as "
           "core/frame/location.c's setters and its assign/replace do");
    /* §7.4.2.2 "Beginning navigation", for a url that matches `about:blank` or is `about:srcdoc`: "Set
       documentState's about base URL to initiatorBaseURLSnapshot" — the INITIATOR is the document whose script
       ran, which is this realm, and its base URL is what a relative URL inside the loaded `about:blank`
       Document must resolve against. It is decided HERE for the reason the address above is decided here
       rather than in the job. */
    /* The surface row's provenance is this operation's: §7.4.2.2's navigate is reached by running the page's
       code (a `location` assignment, a form submission, a link activation, an `open()` at a named navigable).
       The load's request states the path of the flow that makes it (nav_path_marks). */
    prov = engine_prov_of_running_path();
    driven = engine_driven_of_running_path();
    navigable_record_destination(ctx, addr, post, prov, driven);
    navigable_load_enqueue(ctx, proxy, addr, origin_agent(),
                           serialized_policy_container_of(document_policy(ctx)),
                           strncmp(addr, "about:", 6) == 0 ? document_base_url(ctx) : NULL,
                           /* §7.4.2.2's `documentResource`, straight from the caller — §4.8.5's srcdoc arm is
                              the only one that states it and every other navigation states null. */
                           document_resource, post, referrer_policy, target_flags);
    free(addr);
    return JS_DupValue(ctx, proxy);
}

/* §7.4.2.2's condition for the cross-document navigate event, over the serialized destination `addr` of a
   navigation of `proxy` this realm's script began (sourceDocument is this realm's document; userInvolvement is
   never "browser UI" here). Answers the realm of the navigable's active document, where the event fires, or NULL
   where none is owed. A navigable another instance holds has a document of another origin, so it is never same
   origin-domain; one never materialized holds its initial about:blank Document (active_realm's reading). */
static JSContext *nav_event_owed(JSContext *ctx, JSValueConst proxy, const char *addr)
{
    static const char *const FETCH_SCHEMES[] = { "about:", "blob:", "data:", "file:", "http:", "https:" };
    bool fetch_scheme = false;
    JSContext *tctx;

    for (size_t i = 0; i < COUNTOF(FETCH_SCHEMES); i++)   /* Fetch §2.1's fetch scheme, of the serialization */
        fetch_scheme |= strncmp(addr, FETCH_SCHEMES[i], strlen(FETCH_SCHEMES[i])) == 0;
    if (!fetch_scheme || window_proxy_is_remote(proxy) || !window_proxy_materialized(proxy)) return NULL;
    if (!window_proxy_same_origin_domain_of(ctx, proxy)) return NULL;   /* §7.1.1, against sourceDocument */
    tctx = window_proxy_realm(ctx, proxy);
    return session_history_is_initial_about_blank(tctx) ? NULL : tctx;
}

/* The serialized destination of `url` for a navigation of `proxy`, or NULL where it does not parse or is a
   `javascript:` URL (§7.4.2.2 serves that scheme before the event). Owned. */
static char *nav_event_destination(JSContext *ctx, JSValueConst proxy, const char *url)
{
    char *addr = NULL;
    const Origin *origin = NULL;
    bool is_javascript = false;

    if (!child_address(ctx, url, nav_snapshot_sandbox_flags(ctx, proxy), &addr, &origin, &is_javascript) ||
        is_javascript) {
        free(addr);
        return NULL;
    }
    return addr;
}

/* See navigable.h. A caller that is not a machine cannot run the navigate event or ask §7.4.2.4's transient
   activation question, so it is asserted that §7.4.2.2 owes neither. */
JSValue navigable_navigate(JSContext *ctx, JSValueConst proxy, const char *url, const char *document_resource,
                           const PostResource *post, const char *referrer_policy, bool initial_insertion)
{
    if (window_proxy_is(proxy) && !window_proxy_is_remote(proxy)) {
        char *addr = nav_event_destination(ctx, proxy, url);
        bool owed = addr != NULL && nav_event_owed(ctx, proxy, addr) != NULL;

        free(addr);
        DCHECK(!owed, "§7.4.2.2 navigate owes this cross-document navigation a navigate event in the navigable's "
                      "realm, and its caller cannot suspend for the page's listeners. Route the caller through "
                      "navigable_navigate_begin/_run (a machine's own record) or navigable_navigate_call (a door)");
    }
    /* Step 6's check. This entry's callers navigate a navigable the source is an ancestor of (§4.8.5's iframe
       attributes, step 2) or one §7.3.1.7 just created for it (§7.2.2.1 step 15, step 4.1 or 4.3). */
    DCHECK(navigation_sandboxing_allowed(ctx, proxy) == NAVIGATION_SANDBOXING_ALLOWED,
           "§7.4.2.4 refused, or needs transient activation for, a navigation whose caller cannot suspend or "
           "observe a refusal. Route the caller through navigable_navigate_begin/_run, as window.open's step 16 "
           "does");
    return nav_navigate_load(ctx, proxy, url, document_resource, post, referrer_policy, initial_insertion);
}

/* See navigable.h. §7.4.2.2 step 6's sandboxing question is asked as navigable_navigate asks it, for the same
   caller. The load job's request is declined in nav_load_fetch_unaddressed.
   Named residual. Not covered: the arms an address decides before the fetch — §7.4.2.2 step 21's `javascript:`
   URL (a URL sink) and §4.8.5's shared attribute processing steps 3 and 4 (self-nesting, about:blank). Next diff
   builds: those questions forked over the unknown's string domain, with solve_url_sink announced on the
   `javascript:` arm. Absence shows as: an `<iframe>` whose `src` an attacker source roots producing no URL-sink
   finding. */
void navigable_navigate_unknown(JSContext *ctx, JSValueConst proxy, JSValueConst destination,
                                const char *referrer_policy)
{
    DCHECK(window_proxy_is(proxy) && !window_proxy_is_remote(proxy),
           "a navigation to an unknown destination was asked of something that is not a navigable this agent holds");
    DCHECK(concolic_is(destination) && !concolic_example_present(destination),
           "navigable_navigate_unknown was given a destination with bytes or with an example — those have an "
           "address and navigate through navigable_navigate");
    DCHECK(navigation_sandboxing_allowed(ctx, proxy) == NAVIGATION_SANDBOXING_ALLOWED,
           "§7.4.2.4 refused, or needs transient activation for, a navigation whose caller cannot suspend or "
           "observe a refusal");
    endpoint_record(ctx, "GET", destination, NULL, 0, NULL, engine_prov_of_running_path(),
                    engine_driven_of_running_path(), EPD_NAVIGATION, FETCH_CREDENTIALS_UNPLACED);
    nav_load_enqueue_address(ctx, proxy, destination, origin_agent(),
                             serialized_policy_container_of(document_policy(ctx)), /*about_base*/ NULL,
                             /*document_resource*/ NULL, /*post*/ NULL, referrer_policy,
                             nav_snapshot_sandbox_flags(ctx, proxy));
}

/* ---- §7.4.2.2's navigate with its cross-document navigate event --------------------------------------------- */
#define NAV_NAVIGATE_STAGES(X)                                                                                  \
    X(NAV_NAVIGATE_SANDBOX, "HTML §7.4.2.2 navigate step 6 (if sourceDocument's node navigable is not allowed by " \
                            "sandboxing to navigate navigable given sourceSnapshotParams, whose has transient " \
                            "activation §7.4.2.4 steps 3.2-3.3 read, throw or return)")                        \
    X(NAV_NAVIGATE_EVENT, "HTML §7.4.2.2 navigate (fire a push/replace/reload navigate event with isSameDocument " \
                          "false; if continue is false, return), then the load")
enum { NAV_NAVIGATE_STAGES(JS_STEP_STAGE_ENUM) };
#define NAV_NAVIGATE_ALGORITHM "HTML §7.4.2.2 navigate's cross-document navigate event"

void navigable_navigate_start(NavigableNavigateWork *w)
{
    w->stage = NAV_NAVIGATE_EVENT;
    w->proxy = w->url = w->referrer_policy = w->resource = w->source_element = w->form_data = JS_UNDEFINED;
    w->target_global = JS_UNDEFINED;
    w->handling_replace = w->user_involvement = w->exceptions_enabled = w->ua_phase = 0;
    navigate_event_fire_work_start(&w->fire);
}

/* Everything the record holds is a JSValue this visit names, so the teardown frees them through the one list. */
void navigable_navigate_visit(JSContext *ctx, NavigableNavigateWork *w, JSStepVisit *v)
{
    v->val(ctx, &w->proxy);
    v->val(ctx, &w->url);
    v->val(ctx, &w->referrer_policy);
    v->val(ctx, &w->resource);
    v->val(ctx, &w->source_element);
    v->val(ctx, &w->form_data);
    v->val(ctx, &w->target_global);
    navigate_event_fire_work_visit(ctx, &w->fire, v);
}

/* documentResource as the record holds it: its POST arm as [ArrayBuffer body, content-type], its string arm as a
   string, or JS_NULL. */
static JSValue nav_resource_hold(JSContext *ctx, const char *document_resource, const PostResource *post)
{
    JSValue pb, pt, pair;

    DCHECK(document_resource == NULL || post == NULL, "§7.4.2.2's documentResource was given two arms at once");
    if (document_resource != NULL) {
        pair = JS_NewString(ctx, document_resource);
        CHECK(!JS_IsException(pair), "navigation: OOM holding a srcdoc document resource across its navigate event");
        return pair;
    }
    if (post == NULL) return JS_NULL;
    pb = JS_NewArrayBufferCopy(ctx, post->body, post->body_len);
    pt = JS_NewString(ctx, post->content_type);
    pair = JS_NewArray(ctx);
    CHECK(!JS_IsException(pb) && !JS_IsException(pt) && !JS_IsException(pair),
          "navigation: OOM holding a navigation's POST resource across its navigate event");
    JS_SetPropertyUint32(ctx, pair, 0, pb);
    JS_SetPropertyUint32(ctx, pair, 1, pt);
    return pair;
}

/* The held POST pair read back, or NULL for the other arms. `out` borrows the pair's bytes until nav_post_release
   frees `parts`. */
static const PostResource *nav_post_view(JSContext *ctx, JSValueConst pair, PostResource *out, JSValue parts[2])
{
    parts[0] = parts[1] = JS_UNDEFINED;
    if (!JS_IsArray(pair)) return NULL;
    parts[0] = JS_GetPropertyUint32(ctx, pair, 0);
    parts[1] = JS_GetPropertyUint32(ctx, pair, 1);
    out->content_type = JS_ToCString(ctx, parts[1]);
    CHECK(out->content_type != NULL, "navigation: OOM reading a POST resource's content-type");
    out->body = JS_GetArrayBuffer(ctx, &out->body_len, parts[0]);
    return out;
}

/* The held string arm read back (owned, JS_FreeCString), or NULL for the other arms. */
static const char *nav_resource_string(JSContext *ctx, JSValueConst held)
{
    const char *r;

    if (!JS_IsString(held)) return NULL;
    r = JS_ToCString(ctx, held);
    CHECK(r != NULL, "navigation: OOM reading a srcdoc document resource");
    return r;
}

static void nav_post_release(JSContext *ctx, const PostResource *view, JSValue parts[2])
{
    if (view != NULL) JS_FreeCString(ctx, view->content_type);
    JS_FreeValue(ctx, parts[0]);
    JS_FreeValue(ctx, parts[1]);
}

/* §7.4.2.2 step 6.1-6.2: "If exceptionsEnabled is true, then throw a SecurityError DOMException. Return." The
   return answers null, so a caller can tell it from a navigation that happened or was canceled. */
static bool nav_sandboxing_refused(JSContext *ctx, bool exceptions_enabled, JSValue *presult)
{
    if (exceptions_enabled) {
        *presult = JS_ThrowDOMException(ctx, "SecurityError",
                                        "the source is not allowed by sandboxing to navigate the target navigable");
        return true;
    }
    *presult = JS_NULL;
    return false;
}

/* §7.4.2.2 past step 6: the navigate event when owed (true, held by `w`), else the load (false, its answer in
   `*presult`). */
static bool nav_navigate_begin_allowed(JSContext *ctx, NavigableNavigateWork *w, JSValueConst proxy, const char *url,
                                       const char *document_resource, const PostResource *post,
                                       const char *referrer_policy,
                                       const char *requested_handling, UserNavigationInvolvement user_involvement,
                                       JSValueConst source_element, JSValueConst form_data_entry_list,
                                       JSValue *presult)
{
    char *addr;
    StructuredData undef = { 0 };
    JSValue state;
    JSContext *tctx = NULL;

    addr = window_proxy_is_remote(proxy) ? NULL : nav_event_destination(ctx, proxy, url);
    if (addr != NULL) tctx = nav_event_owed(ctx, proxy, addr);
    if (tctx == NULL) {
        free(addr);
        *presult = nav_navigate_load(ctx, proxy, url, document_resource, post, referrer_policy,
                                     /*initialInsertion*/ false);
        return false;
    }
    w->proxy = JS_DupValue(ctx, proxy);
    w->target_global = JS_GetGlobalObject(tctx);
    w->url = JS_NewString(ctx, addr);
    w->referrer_policy = JS_NewString(ctx, referrer_policy);
    CHECK(!JS_IsException(w->url) && !JS_IsException(w->referrer_policy),
          "navigation: OOM holding a navigation's destination across its navigate event");
    w->resource = nav_resource_hold(ctx, document_resource, post);
    /* "Let navigationAPIStateForFiring be navigationAPIState if navigationAPIState is not null; otherwise,
       StructuredSerializeForStorage(undefined)": every caller here passes null. */
    CHECK(structured_serialize(ctx, JS_UNDEFINED, &undef) == 0, "navigation: undefined did not serialize");
    state = JS_NewArrayBufferCopy(ctx, undef.buf, undef.len);
    structured_data_free(ctx, &undef);
    CHECK(!JS_IsException(state), "navigation: OOM holding the serialization of undefined");
    navigate_event_fire_push_replace_reload_begin(tctx, &w->fire,
                                                  navigable_history_handling(tctx, addr, requested_handling),
                                                  w->url, /*is_same_document*/ false, /*classic_state*/ NULL, state,
                                                  user_involvement, source_element,
                                                  /* §7.4.2.2: "Let entryListForFiring be formDataEntryList if
                                                     documentResource is a POST resource; otherwise, null." */
                                                  post != NULL ? form_data_entry_list : JS_NULL);
    JS_FreeValue(ctx, state);
    free(addr);
    return true;
}

bool navigable_navigate_begin(JSContext *ctx, NavigableNavigateWork *w, JSValueConst proxy, const char *url,
                              const char *document_resource, const PostResource *post, const char *referrer_policy,
                              const char *requested_handling,
                              UserNavigationInvolvement user_involvement, JSValueConst source_element,
                              JSValueConst form_data_entry_list, bool exceptions_enabled, JSValue *presult)
{
    DCHECK(JS_IsUndefined(w->url), NAV_NAVIGATE_ALGORITHM " was begun twice over one work record");
    DCHECK(window_proxy_is(proxy), "something that is not a WindowProxy was navigated");
    DCHECK(!strcmp(requested_handling, "auto") || !strcmp(requested_handling, "replace"),
           "§7.4.2.2 was handed a NavigationHistoryBehavior its callers do not produce");
    /* Step 6, over the snapshot step 2 took: sourceDocument is this realm's document. */
    switch (navigation_sandboxing_allowed(ctx, proxy)) {
    case NAVIGATION_SANDBOXING_ALLOWED:
        return nav_navigate_begin_allowed(ctx, w, proxy, url, document_resource, post, referrer_policy,
                                          requested_handling, user_involvement, source_element,
                                          form_data_entry_list, presult);
    case NAVIGATION_SANDBOXING_DISALLOWED:
        nav_sandboxing_refused(ctx, exceptions_enabled, presult);
        return false;
    case NAVIGATION_SANDBOXING_ASK_ACTIVATION:
        break;
    }
    w->stage = NAV_NAVIGATE_SANDBOX;
    w->proxy = JS_DupValue(ctx, proxy);
    w->url = JS_NewString(ctx, url);
    w->referrer_policy = JS_NewString(ctx, referrer_policy);
    CHECK(!JS_IsException(w->url) && !JS_IsException(w->referrer_policy),
          "navigation: OOM holding a navigation's operands across §7.4.2.4's transient activation question");
    w->resource = nav_resource_hold(ctx, document_resource, post);
    w->source_element = JS_DupValue(ctx, source_element);
    w->form_data = JS_DupValue(ctx, form_data_entry_list);
    w->handling_replace = !strcmp(requested_handling, "replace");
    w->user_involvement = (uint8_t)user_involvement;
    w->exceptions_enabled = exceptions_enabled;
    return true;
}

int navigable_navigate_run(JSContext *ctx, JSStepHdr *h, NavigableNavigateWork *w, JSValue in, JSValue **out_cb,
                           int *out_argc, JSValue *presult)
{
    bool proceed = false;
    const char *url, *refpol, *srcdoc;
    PostResource post_view;
    const PostResource *post;
    JSValue parts[2];
    int r;

    STEP_DISPATCH(NAV_NAVIGATE_STAGES, w->stage, NAV_NAVIGATE_ALGORITHM, JS_STEP_ABRUPT);

    STEP_ARM(NAV_NAVIGATE_SANDBOX);
    {
        bool activated = false, owed;
        JSValue proxy, url_v, refpol_v, resource_v, source, form_data;

        DCHECK(JS_IsString(w->url), NAV_NAVIGATE_ALGORITHM " asked §7.4.2.4's question over a record nothing began");
        r = user_activation_transient_run(ctx, h, &w->ua_phase, &activated);
        if (r != 0) return r;
        if (!navigation_sandboxing_allowed_given_activation(ctx, activated))
            return nav_sandboxing_refused(ctx, w->exceptions_enabled, presult) ? JS_STEP_ABRUPT : 0;
        /* The operands move out of the record, which the event's begin refills. */
        proxy = w->proxy; url_v = w->url; refpol_v = w->referrer_policy; resource_v = w->resource;
        source = w->source_element; form_data = w->form_data;
        w->proxy = w->url = w->referrer_policy = w->resource = w->source_element = w->form_data = JS_UNDEFINED;
        url = JS_ToCString(ctx, url_v);
        refpol = JS_ToCString(ctx, refpol_v);
        CHECK(url != NULL && refpol != NULL, "navigation: OOM reading a navigation's operands");
        post = nav_post_view(ctx, resource_v, &post_view, parts);
        srcdoc = nav_resource_string(ctx, resource_v);
        owed = nav_navigate_begin_allowed(ctx, w, proxy, url, srcdoc, post, refpol,
                                          w->handling_replace ? "replace" : "auto",
                                          (UserNavigationInvolvement)w->user_involvement, source, form_data, presult);
        if (srcdoc != NULL) JS_FreeCString(ctx, srcdoc);
        nav_post_release(ctx, post, parts);
        JS_FreeCString(ctx, refpol);
        JS_FreeCString(ctx, url);
        JS_FreeValue(ctx, proxy); JS_FreeValue(ctx, url_v); JS_FreeValue(ctx, refpol_v);
        JS_FreeValue(ctx, resource_v); JS_FreeValue(ctx, source); JS_FreeValue(ctx, form_data);
        if (!owed) return 0;
        /* The event's first entry runs the page's listeners, so it starts from the driver. */
        STEP_GOTO(w->stage, NAV_NAVIGATE_EVENT, &w->ua_phase, NULL);
        return JS_STEP_YIELD;
    }

    STEP_ARM(NAV_NAVIGATE_EVENT);
    DCHECK(JS_IsString(w->url) && JS_IsObject(w->target_global),
           NAV_NAVIGATE_ALGORITHM " was driven over a record nothing began");
    r = navigate_event_fire_run(realm_of_global(ctx, w->target_global), &w->fire, in, out_cb, out_argc, &proceed);
    if (r != 0) return r;
    if (!proceed) {                                     /* "If continue is false, then return." */
        *presult = JS_DupValue(ctx, w->proxy);
        return 0;
    }
    url = JS_ToCString(ctx, w->url);
    refpol = JS_ToCString(ctx, w->referrer_policy);
    CHECK(url != NULL && refpol != NULL, "navigation: OOM reading a navigation's destination");
    post = nav_post_view(ctx, w->resource, &post_view, parts);
    srcdoc = nav_resource_string(ctx, w->resource);
    *presult = nav_navigate_load(ctx, w->proxy, url, srcdoc, post, refpol, /*initialInsertion*/ false);
    if (srcdoc != NULL) JS_FreeCString(ctx, srcdoc);
    nav_post_release(ctx, post, parts);
    JS_FreeCString(ctx, refpol);
    JS_FreeCString(ctx, url);
    return 0;
}

/* The door: `navigate(proxy, url, referrerPolicy, userInvolvement, sourceElement)`, its state the record. */
#define NAV_DOOR_STAGES(X)                                                                                      \
    X(NAV_DOOR_BEGIN, "HTML §7.4.2.2 navigate (resolve the destination and decide the navigate event)")         \
    X(NAV_DOOR_RUN,   "HTML §7.4.2.2 navigate's cross-document navigate event (its own steps are its record's)")
enum { IDL_STEP_STAGE_BASE(NAV_DOOR_STAGES) NAV_DOOR_STAGES(JS_STEP_STAGE_ENUM) };
static const char *const NAV_DOOR_STEPS[] = { NAV_DOOR_STAGES(JS_STEP_STAGE_LABEL) NULL };
static int g_navigate_door_id = -1;

static void nav_door_visit(JSContext *ctx, void *st, JSStepVisit *v)
{
    navigable_navigate_visit(ctx, st, v);
}

static int js_nav_door(JSContext *ctx, JSStepHdr *hdr, void *st, int argc, JSValueConst *argv,
                       JSValue cb_result, JSValue *presult, JSValue **out_cb, int *out_argc)
{
    NavigableNavigateWork *w = st;
    uint32_t involvement = 0;
    const char *url, *refpol;
    bool owed;

    STEP_DISPATCH(NAV_DOOR_STAGES, hdr->stage, hdr->def->algorithm, JS_STEP_ABRUPT);

    STEP_ARM(NAV_DOOR_BEGIN);
    JS_FreeValue(ctx, cb_result);
    *presult = JS_UNDEFINED;
    navigable_navigate_start(w);
    DCHECK(argc == 5 && window_proxy_is(argv[0]) && JS_IsString(argv[1]) && JS_IsString(argv[2]) &&
           JS_IsNumber(argv[3]) && (JS_IsNull(argv[4]) || JS_IsObject(argv[4])),
           "§7.4.2.2's navigate door was called without its navigable, url, referrer policy, user involvement and "
           "source element — navigable_navigate_call is its one caller and states all five");
    CHECK(JS_ToUint32(ctx, &involvement, argv[3]) == 0, "navigation: a navigate door's involvement is no Number");
    DCHECK(involvement < USER_NAVIGATION_INVOLVEMENT_BROWSER_UI,
           "§7.4.2.2's navigate door was given a user navigation involvement its callers do not produce");
    url = JS_ToCString(ctx, argv[1]);
    refpol = JS_ToCString(ctx, argv[2]);
    CHECK(url != NULL && refpol != NULL, "navigation: OOM reading a navigate door's operands");
    /* A link's activation behaviour (§4.6.5's follow the hyperlink) navigates with exceptionsEnabled false. */
    owed = navigable_navigate_begin(ctx, w, argv[0], url, /*documentResource*/ NULL, /*post*/ NULL, refpol,
                                    "auto", (UserNavigationInvolvement)involvement, argv[4],
                                    /*form_data_entry_list*/ JS_NULL, /*exceptionsEnabled*/ false, presult);
    JS_FreeCString(ctx, refpol);
    JS_FreeCString(ctx, url);
    if (!owed) return JS_STEP_DONE;
    STEP_GOTO(hdr->stage, NAV_DOOR_RUN, NULL);
    return JS_STEP_YIELD;

    STEP_ARM(NAV_DOOR_RUN);
    {
        int r = navigable_navigate_run(ctx, hdr, w, cb_result, out_cb, out_argc, presult);

        return r != 0 ? r : JS_STEP_DONE;
    }
}

static const IdlStepDecl NAV_DOOR_DECL = {
    js_nav_door, sizeof(NavigableNavigateWork), nav_door_visit, NULL,
    "HTML §7.4.2.2 navigate, over its cross-document navigate event", NAV_DOOR_STEPS
};

int navigable_navigate_call(JSContext *ctx, uint8_t *phase, JSValue *cb, int cb_cap, JSValueConst proxy,
                            const char *url, const char *referrer_policy, UserNavigationInvolvement user_involvement,
                            JSValueConst source_element, JSValue in, JSValue **out_cb, int *out_argc)
{
    JSValue out = JS_UNDEFINED;
    int r;

    DCHECK(cb_cap >= NAVIGABLE_NAVIGATE_CB_SLOTS,
           "§7.4.2.2's navigate door was handed a request buffer narrower than step_call_run's [this, func, proxy, "
           "url, referrerPolicy, userInvolvement, sourceElement] shape");
    if (*phase == 0) {
        JSValue fn, argv[5];

        DCHECK(g_navigate_door_id >= 0, "§7.4.2.2's navigate door was called before navigable_declare declared it");
        fn = idl_step_function(ctx, "navigate", g_navigate_door_id);
        CHECK(!JS_IsException(fn), "navigation: the navigate door could not be allocated");
        argv[0] = JS_DupValue(ctx, proxy);
        argv[1] = JS_NewString(ctx, url);
        argv[2] = JS_NewString(ctx, referrer_policy);
        argv[3] = JS_NewUint32(ctx, (uint32_t)user_involvement);
        argv[4] = JS_DupValue(ctx, source_element);
        CHECK(!JS_IsException(argv[1]) && !JS_IsException(argv[2]), "navigation: OOM naming a navigate door's url");
        r = step_call_run(ctx, phase, cb, cb_cap, fn, JS_UNDEFINED, 5, argv, in, &out, out_cb, out_argc);
        JS_FreeValue(ctx, fn);
        for (int i = 0; i < 5; i++) JS_FreeValue(ctx, argv[i]);
        if (r <= 0) JS_FreeValue(ctx, out);
        return r;
    }
    r = step_call_run(ctx, phase, cb, cb_cap, JS_UNDEFINED, JS_UNDEFINED, 5, NULL, in, &out, out_cb, out_argc);
    JS_FreeValue(ctx, out);
    return r;
}

/* ---- HTML §7.4.3 "Reloading and traversing"'s RELOAD ------------------------------------------------------
 *
 * See navigable.h for why it is its own algorithm and why it is a machine. What is here is the four steps and
 * the one place they collapse.
 *
 * ONE REST POINT: step 1.4's navigate event, whose own rest points belong to its work record. Steps 2-4 run
 * none of the page's code and are the tail of the entry the dispatch answers on. */
#define NAV_RELOAD_STAGES(X)                                                                                \
    X(NAV_RELOAD_EVENT, "HTML §7.4.3 step 1 (fire a push/replace/reload navigate event at the navigation "   \
                        "API with navigationType \"reload\", isSameDocument false, destinationURL the "      \
                        "navigable's active session history entry's URL, and navigationAPIState that "       \
                        "entry's navigation API state), then steps 2-4")
enum { NAV_RELOAD_STAGES(JS_STEP_STAGE_ENUM) };
/* NO STEPS ARRAY BESIDE THE ENUM, and that is the sub-machine shape rather than an omission: a label list is
   what a MEMBER's declaration carries into JSTrampStepDef so a parked flow can say where it is, and this
   record's stage is a byte inside the member that hosts it (core/frame/location.c's, whose own list names the
   stage this one rests under). core/frame/session_history.c's §7.4.2.3.3 record is declared the same way. */
#define NAV_RELOAD_ALGORITHM "HTML §7.4.3 reload a navigable"

void navigable_reload_start(NavigableReloadWork *w)
{
    /* A zeroed JSValue is the INTEGER 0 and not undefined (JS_TAG_INT is 0), so a slot read before it is
       written would hand the page a real value — the same rule and the same reason as every other work record
       in this neighbourhood. */
    w->stage = NAV_RELOAD_EVENT;
    w->url = JS_UNDEFINED;
    navigate_event_fire_work_start(&w->fire);
}

/* THE WHOLE OWNERSHIP DECLARATION, and there is no `release` beside it: everything this record holds is a
   JSValue this visit names, so the teardown frees them through the one list. */
void navigable_reload_visit(JSContext *ctx, NavigableReloadWork *w, JSStepVisit *v)
{
    v->val(ctx, &w->url);
    navigate_event_fire_work_visit(ctx, &w->fire, v);
}

void navigable_reload_begin(JSContext *ctx, NavigableReloadWork *w)
{
    JSValue state;

    DCHECK(JS_IsUndefined(w->url),
           NAV_RELOAD_ALGORITHM " was begun twice over one work record — a reload holds ONE destination and "
           "fires ONE navigate event, and the second begin would leave the first event ongoing at the "
           "Navigation with nothing left holding its destination");
    /* HTML §7.4.3 Reloading and traversing's STEP 1.2 AND STEP 1.3, WHICH ARE ONE READ OF THE ACTIVE ENTRY:
       "Let destinationNavigationAPIState be navigable's active session history entry's navigation API state.
       If navigationAPIState is not null, then set destinationNavigationAPIState to navigationAPIState."
       §7.2.4's `reload()` passes null, so the entry's state IS the answer — which is what a page's own
       `navigate` listener reads back out of `event.destination.getState()`.
       STEP 1.4's destinationURL is the same entry's URL, for the reason navigable.h gives: it and the
       Document's address are two fields with two writers. */
    w->url = session_history_active_entry_url(ctx);
    state = session_history_active_entry_navigation_state(ctx);
    /* STEP 1.4: "let continue be the result of FIRING A PUSH/REPLACE/RELOAD NAVIGATE EVENT at navigation with
       navigationType set to \"reload\", isSameDocument set to FALSE, userInvolvement set to userInvolvement,
       destinationURL set to navigable's active session history entry's URL, navigationAPIState set to
       destinationNavigationAPIState, and apiMethodTracker set to apiMethodTracker."
       ITS classicHistoryAPIState IS NULL, which is the wrapper's own default and the same asymmetry
       §7.4.2.3.3 has: §7.2.5's `pushState` is the one caller that serializes bytes to pass, and §7.4.1.1 says
       an entry's classic history API state "is never carried over". */
    navigate_event_fire_push_replace_reload_begin(ctx, &w->fire, "reload", w->url,
                                                  /*is_same_document*/ false, /*classic_state*/ NULL, state,
                                                  USER_NAVIGATION_INVOLVEMENT_NONE, /*source_element*/ JS_NULL,
                                                  /*form_data_entry_list*/ JS_NULL);
    JS_FreeValue(ctx, state);
}

/* §7.4.3 STEPS 2-4, IN THE ONE SHAPE THIS ENGINE POPULATES A DOCUMENT IN — and the assertion below is what
 * says where that shape and the standard's part company, at the site rather than in prose.
 *
 * WHAT THE STANDARD DOES: step 2 sets the active entry's document state's RELOAD PENDING, step 3 takes the
 * traversable, and step 4 appends the traversal steps that apply the reload history step — §7.4.6.1's entry
 * point, which re-enters apply-the-history-step at the CURRENT step with navigationType "reload". Inside it
 * `reload pending` does exactly one thing: it is the second conjunct of the update-only test ("if
 * displayedEntry IS targetEntry and targetEntry's document state's reload pending is FALSE"), which is what
 * stops a reload from taking the exit a `pushState` takes and makes it re-populate instead. Then §7.4.5's
 * populate the history entry's document fetches, and §7.4.6.1's second half deactivates the displayed Document
 * (pageswap, unload-a-document-and-its-descendants, pagehide) and activates the entry over the new one.
 *
 * WHAT THIS ENGINE DOES: the populate, the deactivate and the activate are ONE operation here — §7.4 step 14's
 * document-load job, which fetches, builds the Document and its realm, moves the navigable's binding
 * (window_proxy_navigate) and unloads the outgoing document. §7.4.2.2's own cross-document navigate takes
 * exactly the same collapse, so a reload built on it is not a second approximation; it is the same one.
 *
 * RELOAD PENDING IS THEREFORE NOT WRITTEN, and that is a decision rather than an omission. Its only reader in
 * the standard is a test inside apply-the-history-step, and this path does not go through apply-the-history-
 * step at all — a field with a writer and no reader is the mirror of the defect CLAUDE.md's §Architecture
 * names, and it would read as evidence that the traversal machinery had been wired up when it had not. It
 * lands with §7.4.6.1's cross-document arm (core/frame/session_history.c already crashes by name where that
 * arm belongs), which is also the diff that gives this function somewhere to append traversal steps TO.
 *
 * WHAT THE COLLAPSE COSTS IS THE ENTRY, and that is what the last assertion measures. §7.4.3 re-populates the
 * navigable's EXISTING entry and keeps its document state, so a reload preserves `history.length`,
 * `history.state` and every entry a page pushed; this build populates by installing a NEW Document in a NEW
 * realm, and session_history_install_document starts that realm's list fresh at step 0. The two agree exactly
 * while the active entry IS step 0 — which is every reload of a page that has not called `pushState` — and
 * disagree silently the moment it is not, so that is the condition, at the site, in a form the next reader can
 * re-run rather than take on trust. */
static void nav_reload_enqueue(JSContext *ctx, const char *addr)
{
    JSValueConst proxy = document_window_proxy(ctx);

    DCHECK(window_proxy_is(proxy),
           NAV_RELOAD_ALGORITHM " ran in a realm whose Document has no navigable — §7.2.4's `reload()` returns "
           "at its own step 2 when the relevant Document is null, so a realm with no WindowProxy at all "
           "reached this past a check that was supposed to have stopped it");
    /* §7.4.6.1 says a reload "is always treated as if it were done by the navigable ITSELF, even in cases like
       parent.location.reload()", so the target is this realm's own navigable and never a peer's — which is
       also what makes the initiator facts below this realm's to state. */
    DCHECK(!window_proxy_is_remote(proxy),
           NAV_RELOAD_ALGORITHM " was asked to reload a navigable whose ACTIVE DOCUMENT a PEER instance holds "
           "— §7.4.5's populate builds that Document, its policy container and its origin in the instance that "
           "holds the navigable, so this is a host route and not a load this agent can perform");
    /* §7.4.6.1's "let targetSnapshotParams be the result of snapshotting target snapshot params given
       navigable" is taken at the enqueue below (nav_snapshot_sandbox_flags), as navigable_navigate takes it. */
    DCHECK(session_history_active_entry_step(ctx) == 0,
           "§7.4.3's reload re-populates the navigable's EXISTING session history entry and keeps its document "
           "state — so `history.length`, `history.state` and every entry a page pushed survive it — and this "
           "build populates by installing a NEW Document in a NEW realm, whose "
           "session_history_install_document starts a fresh ONE-ENTRY list at step 0 and asserts one Document "
           "per realm. The active entry is past step 0, so those entries are about to be discarded and "
           "`history.length` will answer 1. BUILD THE CARRY: the entries are ordinary JS objects in one heap, "
           "so the load job can hand the incoming Document's install the list and the active entry it is "
           "re-populating instead of letting that install mint a first entry — which is the same diff that "
           "makes a cross-document NAVIGATION stop resetting the history, and the diff §7.4.6.1's "
           "cross-document apply-the-history-step needs under it");
    /* §7.4.5's INITIATOR BASE URL for an `about:` destination, and §7.1.7's initiator policy container: for a
       reload BOTH are this document's own, which is not the §scheduler shortcut it would be for a navigation.
       §7.4.6.1 states it — "we treat this situation as if navigable navigated itself" and
       "potentiallyTargetSpecificSourceSnapshotParams … the result of snapshotting source snapshot params given
       navigable's ACTIVE DOCUMENT" — so the operation's initiator IS the target here, and reading the target
       is reading the operation's own input. They are still read at the ENQUEUE and never inside the job, for
       the reason navigable_load_enqueue states: by the time the job runs the only document it could ask is the
       one being replaced.
       THE PROVENANCE IS THIS RELOAD'S OWN PATH. §7.4.3's reload is `location.reload()` and the traversal
       members beside it — the page's own code, every time — so the fact that decides it is the same one every
       other running-code act asks. A reload of a document that only exists because a gate was forced is still
       a request no client makes, which is why this is the running path's answer and not the address's. */
    /* §7.4.5 "Populating a session history entry"'s RESOURCE FOR A RELOAD IS THE ENTRY'S, AND THAT IS WHY IT IS
       READ HERE RATHER THAN CARRIED. §7.4.3 "Reloading and traversing" takes no `documentResource` argument at
       all — it re-populates the navigable's EXISTING session history entry — and §7.4.5's attempt-to-populate
       opens with "let documentResource be entry's document
       state's resource", handing a STRING to create navigation params from a SRCDOC resource and anything else
       to the fetching constructor. So the resource is one of the few facts a reload may legitimately read off
       the object it acts on, in exactly the sense §scheduler's "an operation that becomes a work item takes its
       inputs with it" draws the line: the initiator, the base URL and the policy container are facts about the
       OPERATION and are resolved above at this enqueue, and the resource is a fact about the ENTRY, which is
       the one thing here that outlives the navigation that first carried one.
       A CRASH USED TO STAND HERE and its argument is retired rather than deleted, because a reader who finds
       the resource riding only the load job will re-derive it: it said §7.4.5 reads the markup off the entry,
       that this build held no such field, and that reloading an `about:srcdoc` destination would therefore show
       an EMPTY document where a browser re-shows the frame's markup — a wrong answer rather than a narrower
       one. session_history.h's document-state resource is that field; the write is at the load's own creation
       stage, where the entry first exists.
       A POST-populated entry holds its POST resource, every other `JS_NULL`; the SLOT says so, not the length: an
       `about:blank` reload has no resource and takes §7.4.5's other arm, while `<iframe srcdoc="">` has a real
       empty one. The PAIRING of a resource with the one address that may carry it stays navigable_load_enqueue's
       own assert — the one place every load converges — and this call hands it the entry's URL and the entry's
       resource together, so the two cannot come from different navigations.
       NAMED RESIDUAL — §7.4.5's ABOUT BASE URL FOR A RELOAD IS ALSO THE ENTRY'S AND IS STILL READ OFF THE
       DOCUMENT. WHAT IS NOT COVERED: §7.4.2.2 sets the new document state's about base URL to its
       `initiatorBaseURLSnapshot`, and §7.4.5's srcdoc constructor takes its own about-base-URL row from that
       same field of the entry — while the line below answers `document_base_url(ctx)`, which for a Document
       that carries its own `<base href>` is §2.4.3 "Document base URLs"' document base URL step 2, "otherwise,
       return the frozen base URL of the first base element in document that has an href attribute, in tree
       order", rather than the initiator's snapshot the entry holds. The code is right for every `about:`
       document without one — the same answer an `about:blank` reload already takes — so this is narrower than
       the section rather than wrong about it. WHAT THE NEXT DIFF BUILDS: the about base URL as a second member of
       core/frame/session_history.c's document state, written at the same creation stage this resource is and
       read here beside it — which also ends the `about:` prefix test below, since the entry either holds one or
       does not. HOW ITS ABSENCE WOULD SHOW: a reloaded `about:` document whose markup carries `<base href>`
       resolves its relative URLs against a base that MOVES with each reload, because each one freezes that
       element against the previous freeze's answer instead of against the initiator's. */
    {
        JSValue entry_resource = session_history_active_entry_resource(ctx);
        const char *resource = JS_IsString(entry_resource) ? JS_ToCString(ctx, entry_resource) : NULL;
        /* HTML §7.4.5 "Populating a session history entry" step 6: an entry populated by a POST resource is
           re-populated by a POST of the same body and content-type. */
        JSValue post_body = JS_UNDEFINED, post_type = JS_UNDEFINED;
        PostResource post = { NULL, 0, NULL };

        if (JS_IsArray(entry_resource)) {
            post_body = JS_GetPropertyUint32(ctx, entry_resource, 0);
            post_type = JS_GetPropertyUint32(ctx, entry_resource, 1);
            post.body = JS_GetArrayBuffer(ctx, &post.body_len, post_body);
            post.content_type = JS_ToCString(ctx, post_type);
            CHECK(post.content_type != NULL, "navigable: OOM taking §7.4.1.2's POST resource off the entry");
        }
        /* §7.4.3's reload re-populates the entry under its document state's request referrer policy.
           Known interop divergence, kept to the spec: for `frames[0].location.reload()` of a
           `referrerpolicy="origin"` child, Chrome 148 sends the child's own full URL as Referer, where this
           sends the stored policy's, its origin. The spec's own text beside the field asks "or should this be the
           referrerPolicy that was passed to navigate?" (§7.4.2.3.2's javascript: URL navigation). */
        char *entry_policy = session_history_active_entry_request_referrer_policy(ctx);

        CHECK(!JS_IsString(entry_resource) || resource != NULL,
              "navigable: OOM taking §7.4.1.2's resource off the entry §7.4.3's reload is re-populating");
        navigable_load_enqueue(ctx, proxy, addr, origin_agent(),
                               serialized_policy_container_of(document_policy(ctx)),
                               strncmp(addr, "about:", 6) == 0 ? document_base_url(ctx) : NULL,
                               resource, post.content_type ? &post : NULL, entry_policy,
                               nav_snapshot_sandbox_flags(ctx, proxy));
        free(entry_policy);
        if (resource) JS_FreeCString(ctx, resource);
        if (post.content_type) JS_FreeCString(ctx, post.content_type);
        JS_FreeValue(ctx, post_type);
        JS_FreeValue(ctx, post_body);
        JS_FreeValue(ctx, entry_resource);
    }
}

/* The document-load job of a fresh open of this page (core/frame/open_again.h), on this realm's own navigable.
   Its request states the running path's marks (nav_path_marks): the open is the attacker's act the tool
   performs, so its request is the tool's at egress. Its referrer policy is the attacker page's, which the
   zone's referrer derivation reads.
   Named residual. Not covered: the initiator is stated as this agent, as for a reload, where the attacker page's
   origin opened it. Next diff builds: ATTACKER_PAGE's origin record as the initiator once the open is hosted in
   its own browsing context group's instance. Absence shows as: a second load's request carrying same-origin
   initiator facts a real cross-site open does not send. */
void navigable_open_again_load(JSContext *ctx, const char *addr)
{
    JSValueConst proxy = document_window_proxy(ctx);

    DCHECK(window_proxy_is(proxy) && !window_proxy_is_remote(proxy) && addr && strncmp(addr, "about:", 6) != 0,
           "a fresh open of the page was enqueued for a realm with no local navigable, or for no fetchable address");
    navigable_load_enqueue(ctx, proxy, addr, origin_agent(), serialized_policy_container_of(document_policy(ctx)),
                           NULL, NULL, /*post*/ NULL, REFERRER_ATTACKER_POLICY, nav_snapshot_sandbox_flags(ctx, proxy));
}

int navigable_reload_run(JSContext *ctx, NavigableReloadWork *w, JSValue in, JSValue **out_cb, int *out_argc)
{
    bool proceed = false;
    const char *addr;
    int r;

    STEP_DISPATCH(NAV_RELOAD_STAGES, w->stage, NAV_RELOAD_ALGORITHM, JS_STEP_ABRUPT);

    STEP_ARM(NAV_RELOAD_EVENT);
    DCHECK(JS_IsString(w->url) || concolic_is(w->url),
           NAV_RELOAD_ALGORITHM " was driven over a record nothing began — navigable_reload_begin is what takes "
           "the destination off the active session history entry, and an algorithm with no destination has "
           "nothing to ask the page about and nothing to populate");
    /* §7.4.3 STEP 1.4, DRIVEN. It owns every rest point past this line — the `navigate` dispatch, and
       §7.2.6.8's abort at either of the two steps that perform one — and re-enters itself at whichever of them
       its own record holds, so a resume here runs none of this algorithm's steps again. */
    r = navigate_event_fire_run(ctx, &w->fire, in, out_cb, out_argc, &proceed);
    if (r != 0) return r;
    /* STEP 1.5: "If continue is false, then RETURN." A cancelled reload is not an error and has no observable
       of its own — §7.2.4's `reload()` answers undefined either way — so this is the same 0 a completed
       reload returns. */
    if (!proceed) return 0;
    addr = document_address_example(ctx, w->url);
    nav_reload_enqueue(ctx, addr);
    JS_FreeCString(ctx, addr);
    return 0;
}

/* §7.4.2.3.2's evaluate a javascript: URL, steps 1-3: the script source of the serialized `url`. */
char *navigable_javascript_url_source(const char *url, size_t *out_n)
{
    static const char SCHEME[] = "javascript:";
    const char *encoded;
    char *source;
    size_t n = 0;

    DCHECK(url != NULL, "evaluate a javascript: URL was handed no URL — step 1 serializes one that exists");
    /* Steps 1-2: the URL serializer, then "remove the leading `javascript:` from urlString". The caller parsed
       the URL, so the scheme is already decided and this asserts rather than re-deciding it — two answers to
       "is this a javascript: URL" is exactly how a caller ends up running the wrong bytes. */
    DCHECK(strncmp(url, SCHEME, sizeof SCHEME - 1) == 0,
           "evaluate a javascript: URL was handed a URL of another scheme — step 2 removes a prefix that is "
           "not there, and what would run is the whole URL");
    encoded = url + (sizeof SCHEME - 1);
    /* Step 3: "Let scriptSource be the UTF-8 decoding of the percent-decoding of encodedScriptSource."
       TWO ALGORITHMS, AND THE SECOND IS NOT A FORMALITY. URL §1.3's percent-decode answers a BYTE SEQUENCE —
       "let output be an empty byte sequence … append byte to output" — and `%XX` reaches every one of the 256,
       so what comes back is not text and is not this engine's UTF-8. The decode is what makes it a string, and
       the standard's own note beside percent-decode says why it cannot be skipped: "using anything but UTF-8
       decode without BOM when input contains bytes that are not ASCII bytes might be insecure".
       IT IS ENCODING §6's UTF-8 DECODE, NOT THE WITHOUT-BOM HOOK the rest of this tree runs. HTML links this
       step at `#utf-8-decode`, whose first two steps are "let buffer be the result of peeking three bytes from
       ioQueue … if buffer is 0xEF 0xBB 0xBF, then read three bytes from ioQueue" — and §6 says which callers
       get which: "for decoding, UTF-8 decode is to be used by new formats. For identifiers or byte sequences
       within a format or protocol, use UTF-8 decode without BOM". A script source is a format's text; a host
       and a urlencoded name are identifiers within one, which is why url.c runs the other hook.
       WHAT THIS ENGINE DID BEFORE, and it is not a rounding error: the percent-decoded bytes went to the
       compiler as they came, so `javascript:%FF` handed the lexer a byte no UTF-8 sequence contains and the
       page got a SyntaxError from quickjs's `next_token` ("invalid UTF-8 sequence") where the "replacement"
       error mode puts one U+FFFD in the source and the program RUNS; and `javascript:x='%ED%A0%80'` went the
       other way, compiling a lone surrogate — which that decoder accepts and this one replaces — into a string
       no browser's decoder can produce. A `javascript:` URL is a sink whose breakout is constructed from the
       bytes that survive to it, so a decode that disagrees with the browser's mis-places every one of them. */
    {
        size_t rawn = 0;
        char *raw = url_percent_decode(encoded, strlen(encoded), &rawn);
        source = encoding_utf8_decode(raw, rawn, &n);
        free(raw);
    }
    /* AND THE RESULT IS A SCALAR VALUE STRING, which is what the error mode buys and is asserted rather than
       assumed: "replacement" answers U+FFFD for every malformed sequence, so nothing ill-formed can leave that
       hook. It is asserted HERE because of what this source reaches — a lexer that rejects an ill-formed byte
       outright (quickjs.c's `invalid_utf8`), so the day the two disagree the page loses its program and the
       only symptom is a SyntaxError the browser does not have. */
    DCHECK(encoding_is_scalar_value_string(source, n),
           "the UTF-8 decode of a javascript: URL's script source answered bytes that are not well-formed — "
           "Encoding §6's hook runs its decoder in \"replacement\" error mode, which makes every malformed "
           "sequence a U+FFFD, so this is the decoder contradicting its own error mode and what it reaches is "
           "a compiler that refuses the byte rather than the program");
    /* A U+0000 IN THIS SOURCE IS ORDINARY AND IS NO LONGER ASSERTED AGAINST. A `strlen(source) == n` DCHECK
       stood here and named what to build — "build the queue over a length" — and the queue is built over one:
       engine_queue_javascript_url takes `(source, n)` and the row carries both to the compiler. The assertion
       is DELETED rather than weakened, because the state it forbade is the state the spec produces: step 3's
       percent-decode is URL §1.3 "Percent-encoded bytes", whose output is a BYTE SEQUENCE that `%XX` reaches
       every value of, and ECMAScript §11.1 "Source Text" says every code point from U+0000 up may occur in
       source text. `javascript:x='%00'` is a program, not a malformed URL. */
    *out_n = n;
    return source;
}

/* §7.4.2.3.2's EVALUATE A JAVASCRIPT: URL — see navigable.h for why it is not a load and not a fetch. */
void navigable_evaluate_javascript_url(JSContext *ctx, const char *url, bool initial_insertion)
{
    size_t n = 0;
    char *source;

    /* Steps 5-6 when scripting is disabled for the settings object (HTML §8.1.3.4 "Enabling and disabling
       scripting"): creating a classic script empties the source and running it answers "do not run", so the
       completion holds no String and step 9 returns null, which leaves the navigable's document in place. */
    if (scripting_disabled_for_settings(ctx)) return;
    source = navigable_javascript_url_source(url, &n);

    /* Steps 4-7: the classic script is created with the target navigable's active document's settings and API
       base URL — this document's, which is what makes this the same-navigable case the header names — and RUN.
       Its completion value decides step 9, and the scheduler is the only place that value exists (engine.h). */
    /* IN THE TARGET NAVIGABLE'S ACTIVE DOCUMENT, which step 5 names as the settings object the script is
       created with. `ctx` is that document's realm — the activation behaviour that reached here ran in it — so
       the program is a program OF that document and is compiled there. */
    engine_queue_javascript_url(document_doc(ctx), source, n, initial_insertion);
    free(source);
}

/* §7.4.2.3.2 navigate to a javascript: URL's "if newDocument is null" arm, for a navigation with initialInsertion
   true: "Let container be targetNavigable's container. If initialInsertion is true, container is non-null, and
   targetNavigable's active document's is initial about:blank is true: if container is an iframe element, then run
   the iframe load event steps given container." `target` is targetNavigable's active document's realm. */
void navigable_javascript_url_null(JSContext *target)
{
    JSValue container = window_proxy_container(target, document_window_proxy(target));
    JSContext *cctx;

    if (JS_IsObject(container) && session_history_is_initial_about_blank(target) &&
        iframe_element_is(node_of(container))) {
        cctx = document_realm_of(node_of(container));
        DCHECK(cctx != NULL, "an iframe holding a navigable is in a document with no realm");
        iframe_run_load_event_steps(cctx, container);
    }
    JS_FreeValue(target, container);
}

/* §7.1's RULES FOR CHOOSING A NAVIGABLE, for the four KEYWORD targets — the ones whose leading underscore says
 * "reuse a navigable" rather than "name a new one". `_blank` is the odd one: it is the only keyword that means
 * CREATE, which is why it answers JS_UNDEFINED here and every other answer is a navigable to navigate.
 * A NON-KEYWORD name that matches an existing navigable is the fifth rule and is NOT built: it needs the
 * familiar-with walk over the navigable tree, and the tree's children are the iframe elements' — so it is the
 * next piece, and until it is here such a name creates a new navigable and is GIVEN that name, which is what
 * the same rule says for a name that matches nothing. */
/* §7.1'S FIFTH RULE — a target that is a NAME rather than a keyword names a navigable to REUSE when one with
 * that name is FAMILIAR WITH the source. What follows is that search, and both halves of it are the spec's.
 *
 * WHERE IT LOOKS. A navigable is reachable two ways and neither is a registry keyed by document: DOWN the
 * document tree (a navigable's children are its active document's iframes, walked from the tree on every ask so
 * the answer is this flow's), and ACROSS the browsing context group (the top-level traversables this agent has
 * opened, which no document holds a reference to — a page may drop `open()`'s return value and the window is
 * still there to be targeted, so the GROUP holds them, exactly as a browser does).
 *
 * THE GROUP LIST IS A JS ARRAY, and that is load-bearing rather than convenient. A navigable one forked arm
 * opened must be invisible to its sibling — otherwise `open(url, "x")` in arm A is found and navigated by arm
 * B, which is two timelines sharing a window. An array's mutations are property writes, so the COW delta
 * captures them per flow for free and the list parks and resumes with the flow like everything else; a
 * malloc'd list would have needed its own delta kind and would have leaked its entries past every unapply.
 *
 * FAMILIAR WITH reduces to "in this agent" here, and that is not a simplification: an instance IS an
 * origin-keyed agent cluster (SECURITY.md), so every navigable this walk can reach is same origin with the
 * source by construction, which is §7.1's first familiar-with clause. A cross-origin navigable is a peer's and
 * is not in this heap to be found.
 *
 * IT DOES NOT MATERIALIZE ANYTHING. An unmaterialized navigable holds the about:blank Document §7.4 created it
 * with, which has no iframes, so there is nothing below it to walk — see window_proxy.h. */
static JSValue g_group = JS_UNDEFINED;   /* the browsing context group's top-level traversables (baseline) */
/* The navigables this instance was rooted in whose §7.3.1.3 parent is a peer's: the roots of this agent's subtrees
   that no walk from a top-level traversable reaches, since the walk does not descend through a navigable whose
   document another instance holds. The root's is listed at the baseline and a joined document's in each timeline
   that took it (navigable_root_take). */
static JSValue g_peer_parented = JS_UNDEFINED;

/* THE ONE WALK OVER THE NAVIGABLE TREE, in HTML §7.3.1.5 "Related navigable collections" order, as an Array of
   WindowProxy (owned). Every navigable reachable from `root`, `root` first.
   PRE-ORDER, and that is the spec's own construction rather than a choice: inclusive descendant navigables of a
   Document is «that Document's node navigable» followed by its DESCENDANT navigables, and the descendants step
   walks the navigable containers in shadow-including tree order EXTENDING with each one's content navigable's
   active document's INCLUSIVE descendant navigables — one container's whole subtree before the next container,
   which is depth-first pre-order. §7.3.1.5 states the contract it wants callers to read: "The return values of
   these algorithms are ordered so that parents appears before their children. Callers rely on this ordering."
   Children are pushed in REVERSE so they pop in tree order; a stack walked forwards reports a container's
   frames back to front.
   THE WALK IS ITERATIVE, over an explicit worklist, and that is the rule rather than a preference: a tree walk
   written as a self-call is C-to-C recursion whose depth is the PAGE's iframe nesting, which is the page's to
   choose — the same reason every call in this engine trampolines onto the heap. The worklist IS the stack, in a
   place a walk can be measured and, when this becomes a step machine, suspended.
   IT FILTERS ONLY WHAT IS NOT A NAVIGABLE TO VISIT AT ALL — something that is not a WindowProxy, and a closed
   one, which §7.3.1.6 destroyed. Everything else is EMITTED and each caller applies its OWN filter; what they
   share is the ORDER, which is the spec's and not theirs.
   IT DOES NOT MATERIALIZE ANYTHING: an unmaterialized navigable still holds the initial about:blank Document
   it was created with, which has no navigable containers, so "not materialized" and "no children" are one
   answer (window_proxy.h). That test is also what keeps a PEER's navigable out of the descent — a proxy over a
   document this agent does not hold carries no realm, so window_proxy_realm, which crashes for one, is never
   reached with one. */
static JSValue nav_preorder(JSContext *ctx, JSValueConst root)
{
    JSValue out = JS_NewArray(ctx), stack = JS_NewArray(ctx);
    uint32_t nout = 0, ntop = 0;

    CHECK(!JS_IsException(out) && !JS_IsException(stack),
          "navigable: OOM walking the navigable tree");
    nav_list_put(ctx, stack, ntop++, JS_DupValue(ctx, root));
    while (ntop > 0) {
        JSValue proxy = JS_GetPropertyUint32(ctx, stack, --ntop);

        nav_list_put(ctx, stack, ntop, JS_UNDEFINED);
        if (!window_proxy_is(proxy) || window_proxy_closed(ctx, proxy)) { JS_FreeValue(ctx, proxy); continue; }
        if (window_proxy_materialized(proxy)) {
            JSContext *realm;
            int i, n;

            /* ASSERTED BEFORE THE REALM IS ASKED FOR, because window_proxy_realm CRASHES for a peer's and would
               then report the descent as a missing capability rather than as this walk's broken assumption. */
            DCHECK(!window_proxy_is_remote(proxy),
                   "a navigable this agent does not hold answered as materialized — the walk would descend "
                   "into a peer's document out of this heap");
            realm = window_proxy_realm(ctx, proxy);
            DCHECK(realm != NULL, "a materialized navigable answered with no realm — window_proxy_materialized "
                                  "is what says one is there to answer with");
            n = iframe_child_navigable_count(realm);
            for (i = n - 1; i >= 0; i--)
                nav_list_put(ctx, stack, ntop++, iframe_child_navigable(realm, i));
        }
        nav_list_put(ctx, out, nout++, proxy);   /* the list takes this reference */
    }
    JS_FreeValue(ctx, stack);
    return out;
}

/* HTML §7.3.1.7 "Navigable target names", find a navigable by target name: "For each navigable of the inclusive
   descendant navigables of documentToSearch … if navigable's target name is name, then return navigable." The
   FIRST match in §7.3.1.5's order wins, and that order is pre-order — for a root with children A and B where A
   has a child named `t` and B is itself named `t`, the answer is A's child. It was breadth-first here, which
   answered B, justified by a claim that the spec wants the navigable NEAREST the source; §7.3.1.7 and §7.3.1.5
   contain no such notion, so the comment that said so is gone with the loop it described.
   IT FILTERS NOTHING nav_preorder emits. An UNMATERIALIZED navigable is a candidate — §7.3.1.7 reads a target
   name off the navigable's active session history entry's document state, which the create stated, and no part
   of that needs a realm. It is exactly the window `open(url, "t")` made that nothing has read through yet, so
   skipping it would open a SECOND window under a name that is already taken. */
static JSValue nav_find_in_tree(JSContext *ctx, JSValueConst root, const char *name)
{
    JSValue all = nav_preorder(ctx, root), hit = JS_UNDEFINED, len;
    uint32_t i, n = 0;

    len = JS_GetPropertyStr(ctx, all, "length");
    JS_ToUint32(ctx, &n, len);
    JS_FreeValue(ctx, len);
    for (i = 0; i < n && JS_IsUndefined(hit); i++) {
        JSValue proxy = JS_GetPropertyUint32(ctx, all, i);
        /* §7.4 gave this navigable its name and §7.11 lets a document rename its own — one record, read here. */
        const char *nm = window_proxy_name(proxy);

        if (nm && !strcmp(nm, name)) hit = proxy;
        else JS_FreeValue(ctx, proxy);
    }
    JS_FreeValue(ctx, all);
    return hit;
}

/* See navigable.h. The ORDER is nav_preorder's; what is this walk's own is the FILTER — a navigable this
   instance has not materialized has no document to run a lifecycle for, and a peer's is not this agent's to
   answer for at all. */
/* One tree of `out`, filtered — see navigable_tree_order. `nout` is carried across the trees so the caller
   still receives ONE list in ONE order. */
static void nav_append_tree(JSContext *ctx, JSValueConst out, uint32_t *nout, JSValueConst root)
{
    JSValue all = nav_preorder(ctx, root), len;
    uint32_t i, n = 0;

    len = JS_GetPropertyStr(ctx, all, "length");
    JS_ToUint32(ctx, &n, len);
    JS_FreeValue(ctx, len);
    for (i = 0; i < n; i++) {
        JSValue proxy = JS_GetPropertyUint32(ctx, all, i);

        if (window_proxy_is_remote(proxy) || !window_proxy_materialized(proxy)) JS_FreeValue(ctx, proxy);
        else nav_list_put(ctx, (JSValue)out, (*nout)++, proxy);   /* the list takes this reference */
    }
    JS_FreeValue(ctx, all);
}

/* See navigable.h. The ORDER is nav_preorder's; what is this walk's own is the FILTER and the SET OF ROOTS.
 *
 * IT IS EVERY TOP-LEVEL TRAVERSABLE OF THE GROUP AND NOT ONLY THE ASKING DOCUMENT'S, and that is the whole
 * difference between "this document's frames" and "this agent's documents" — which is what all three of its
 * consumers are about. §8.1.1 gives a similar-origin window agent ONE event loop, so §8.1.7.3's document list,
 * §8.7's timer task source and §13.2.7's load lifecycle are agent facts; each of them asked this function and
 * each of them got one TREE. An AUXILIARY navigable is a top-level traversable of its own (§7.3.1.7 step 8),
 * reachable from the group and from nothing else, so a `window.open()`ed popup was in NONE of those three
 * lists: its document never left "loading", so it never fired DOMContentLoaded, never fired `load`, never
 * fired `pageshow`, and its timers and rendering opportunities did not exist either. A popup that posts back to
 * its opener from a `load` listener — which is how WPT's own /common/PrefixedPostMessage.js resource documents
 * are written — therefore posted nothing, ever, and the opener waited.
 * THE ASKING DOCUMENT'S TREE COMES FIRST and the group's other roots follow it, so the order within the tree
 * every existing caller was already seeing is unchanged; what is added is appended. The root traversable is
 * skipped when the group also holds it, exactly as navigable_choose_name's step 9 loop skips it, because a
 * duplicate here is a document whose lifecycle stage would be asked for twice in one pass.
 * THE FILTER IS UNCHANGED AND IS WHAT KEEPS THIS FREE: an unmaterialized navigable is still not in the list, so
 * widening the roots adds the popups a page actually opened and not one entry per navigable a forced-execution
 * frontier ever created. */
JSValue navigable_tree_order(JSContext *ctx)
{
    JSValue top = window_proxy_top_navigable(ctx, document_window_proxy(ctx));
    JSValue out = JS_NewArray(ctx), len;
    uint32_t i, n = 0, nout = 0;

    CHECK(!JS_IsException(out), "navigable: OOM walking this agent's navigables");
    nav_append_tree(ctx, out, &nout, top);
    DCHECK(JS_IsArray(g_group), "the browsing context group's list was read before navigable_init built it");
    len = JS_GetPropertyStr(ctx, g_group, "length");
    JS_ToUint32(ctx, &n, len);
    JS_FreeValue(ctx, len);
    for (i = 0; i < n; i++) {
        JSValue other = JS_GetPropertyUint32(ctx, g_group, i);

        if (!JS_IsSameValue(ctx, other, top)) nav_append_tree(ctx, out, &nout, other);
        JS_FreeValue(ctx, other);
    }
    /* HTML §8.1.7.3 Processing model: "Let docs be all fully active Document objects whose relevant agent's
       event loop is eventLoop". A document this instance holds under a navigable a peer holds (a cross-origin
       iframe's document, or a same-origin document nested through one) is such a Document, and no tree above
       reaches it, so its own subtree is appended. The ordering conditions that follow that sentence ("Any
       Document B whose container document is A must be listed after A in the list") hold: its container
       document is in the peer, and its own descendants follow it in pre-order. */
    DCHECK(JS_IsArray(g_peer_parented), "the peer-parented roots were read before navigable_init built the list");
    len = JS_GetPropertyStr(ctx, g_peer_parented, "length");
    n = 0;
    JS_ToUint32(ctx, &n, len);
    JS_FreeValue(ctx, len);
    for (i = 0; i < n; i++) {
        JSValue root = JS_GetPropertyUint32(ctx, g_peer_parented, i);
        uint32_t j;
        bool listed = false;

        /* The asking document may itself be one of these roots, whose tree is already the first one above. */
        for (j = 0; j < nout && !listed; j++) {
            JSValue seen = JS_GetPropertyUint32(ctx, out, j);

            listed = JS_IsSameValue(ctx, seen, root);
            JS_FreeValue(ctx, seen);
        }
        if (!listed) nav_append_tree(ctx, out, &nout, root);
        JS_FreeValue(ctx, root);
    }
    JS_FreeValue(ctx, top);
    return out;
}

/* HTML §7.3.1.7 "Navigable target names" spells its four reserved tokens as "an ASCII case-insensitive match",
 * and this component compared them with `strcmp` — so `window.open(u, "_SELF")` opened a window where the spec
 * navigates the current navigable, and `open(u, "_ToP")` did the same. The corpus tests this by name:
 * `choose-_self-002.html`, `choose-_parent-004.html` and `choose-_top-003.html` all carry "(case-sensitivity)"
 * in their titles, and `choose-_top-003-iframe-2.html` opens with the literal spelling `"_ToP"`.
 * NOT `strcasecmp`, WHICH IS THE LOCALE'S — the spec says ASCII, and a Turkish locale folds `I` to `ı`. The
 * keyword is always the lower-case literal, so only the left operand needs folding. */
static bool target_name_is(const char *name, const char *keyword)
{
    size_t i;

    for (i = 0; keyword[i]; i++) {
        char c = name[i];

        if (c >= 'A' && c <= 'Z') c = (char)(c - 'A' + 'a');
        if (c != keyword[i]) return false;
    }
    return name[i] == '\0';
}

/* §7.3.1.7 "Navigable target names", FIND A NAVIGABLE BY TARGET NAME, given `name` and this navigable.
 *
 * THE SUBTREES ARE SEARCHED IN REVERSE ORDER, AND THAT IS THE HALF THIS FUNCTION DID NOT HAVE. Step 3 offers an
 * IMPLEMENTATION-DEFINED choice of two subtree lists (the spec's own Issue #10848 tracks settling it), and this
 * engine takes the first, « currentNavigable's traversable navigable, currentNavigable » — which step 6 then
 * walks "in reverse order", so THIS navigable's own subtree is searched FIRST and the traversable's whole tree
 * second. This function started at the traversable and never looked at the requestor's subtree at all, so a
 * name held by BOTH a child of the requestor and a sibling of it answered the SIBLING — the requestor's own
 * frame lost to a stranger's. `duplicate-name-order.html` asserts exactly that, in exactly those words:
 * `subtree first`, then `then the rest of the tree`, then `then other pages`.
 * The first match wins in each tree rather than the best — §7.3.1.7 and §7.3.1.5 define no ranking. */
static JSValue navigable_choose_name(JSContext *ctx, const char *name)
{
    JSValueConst self = document_window_proxy(ctx);
    /* §7.3.1.7's steps 3 and 9 name "currentNavigable's TRAVERSABLE NAVIGABLE", which is the tree relation and
       NOT §7.2.2.4's `top` getter — window_proxy.h keeps the two spellings apart and this file already asks
       for the walk's one everywhere else it walks. The getter answers a Window for a top-level document (a
       navigable's own proxy is spelled as its global) and null for a destroyed one, and nav_preorder skips
       anything that is not a WindowProxy — so BOTH of this function's uses of the answer were dead: the
       second-subtree search walked an empty list, and step 9's "if currentTopLevelBrowsingContext is
       topLevelBrowsingContext, then continue" never matched, so the traversable's whole tree was searched a
       second time inside the group loop. */
    JSValue top = window_proxy_top_navigable(ctx, self);
    JSValue hit;
    uint32_t i, n = 0;
    JSValue len;

    /* THE KEYWORDS NEVER REACH THE SEARCH, and that is a rule of the algorithm rather than of its callers:
       steps 4-6 answer `_self`/`_parent`/`_top` before step 7 exists, and step 7 itself excludes `_blank`. If
       one arrives here the rules have been re-ordered, and the visible symptom would be a page naming a frame
       `_top` and then being HANDED it — a navigable answering to a token the spec reserves. */
    DCHECK(!target_name_is(name, "_self") && !target_name_is(name, "_parent") &&
           !target_name_is(name, "_top") && !target_name_is(name, "_blank"),
           "§7.3.1.7's find-a-navigable-by-target-name was asked for one of the four reserved keywords — the "
           "rules for choosing a navigable consume all four before the search, so a keyword here means a "
           "navigable can be given a name the spec never lets it answer to");
    /* §7.3.1.7 compares target names for EQUALITY. Only the four keywords above are matched ASCII
       case-insensitively, so nav_find_in_tree's strcmp is the spec's own comparison and not an oversight. */
    hit = nav_find_in_tree(ctx, self, name);
    /* THE TWO SUBTREES ARE ONE SUBTREE FOR A TOP-LEVEL DOCUMENT, which is most of them: `self` IS the
       traversable, so the second walk would re-ask the identical question of the identical tree. The spec's
       list is « traversable, currentNavigable » and a duplicate member costs a walk and can change no answer,
       since the first match in a pre-order over the same root is the same navigable. */
    if (JS_IsUndefined(hit) && !JS_IsSameValue(ctx, self, top)) hit = nav_find_in_tree(ctx, top, name);
    if (!JS_IsUndefined(hit)) { JS_FreeValue(ctx, top); return hit; }
    DCHECK(JS_IsArray(g_group), "the browsing context group's list was read before navigable_init built it");
    len = JS_GetPropertyStr(ctx, g_group, "length");
    JS_ToUint32(ctx, &n, len);
    JS_FreeValue(ctx, len);
    for (i = 0; i < n; i++) {
        JSValue other = JS_GetPropertyUint32(ctx, g_group, i);

        /* §7.3.1.7's step 9 loop over the group opens "If currentTopLevelBrowsingContext is
           topLevelBrowsingContext, then continue" — the two searches above already covered this tree, and
           walking it again is the same answer computed twice for every miss. */
        if (JS_IsSameValue(ctx, other, top)) { JS_FreeValue(ctx, other); continue; }
        hit = nav_find_in_tree(ctx, other, name);
        JS_FreeValue(ctx, other);
        if (!JS_IsUndefined(hit)) { JS_FreeValue(ctx, top); return hit; }
    }
    JS_FreeValue(ctx, top);
    return JS_UNDEFINED;
}

/* A TOP-LEVEL TRAVERSABLE JOINS THE GROUP. A child navigable does not: it is reachable down its parent's
   document tree, and putting it here as well would make the walk visit it twice. */
static void navigable_group_add(JSContext *ctx, JSValueConst proxy)
{
    uint32_t n = 0;
    JSValue len;

    DCHECK(JS_IsArray(g_group), "a navigable was created before navigable_init built the group's list");
    len = JS_GetPropertyStr(ctx, g_group, "length");
    JS_ToUint32(ctx, &n, len);
    JS_FreeValue(ctx, len);
    nav_list_put(ctx, g_group, n, JS_DupValue(ctx, proxy));
}

/* §7.3.1.7's STEPS 4-6 — the three keywords that answer with an existing navigable, ASCII case-insensitively
 * and in the spec's own order. `_blank` is NOT here: step 7 excludes it from the search and step 8 creates, so
 * it is the caller's fall-through rather than a fourth arm returning "nothing".
 * NOR IS ANY OTHER `_`-PREFIXED TOKEN. This function used to be reached by `target[0] == '_'`, which handed it
 * `_foo` and got JS_UNDEFINED back — so `open("", "_foo")` minted a window with NO NAME, and a second call
 * minted another. §7.3.1.7 reserves exactly four tokens; `_foo` is not one of them, so step 7 SEARCHES for it
 * and step 8 gives the created navigable that very name. (A leading `_` makes it not a "valid navigable target
 * name" — that is an authoring-conformance sentence in the same section, and the algorithm below it does not
 * consult it.) */
static JSValue navigable_choose_keyword(JSContext *ctx, const char *target)
{
    JSValueConst self = document_window_proxy(ctx);

    DCHECK(target != NULL, "the rules for choosing a navigable were given a null name — §7.3.1.7 is written "
                           "over a STRING, and navigable_open turns an absent target into the empty one so "
                           "that step 4's two spellings of \"no target\" arrive here as one");
    if (!*target || target_name_is(target, "_self")) return JS_DupValue(ctx, self);
    if (target_name_is(target, "_parent")) {
        /* §7.3.1.7 step 5: "currentNavigable's parent, if any, and currentNavigable otherwise" — a navigable
           with no parent is its own parent, so the keyword never reaches past the top. */
        /* THE TREE RELATION, NOT §7.2.2.4's GETTER — the same distinction navigable_choose_name draws above.
           §7.3.1.7 step 5 has no null arm, while the getter's own step 2 answers null for a navigable §7.5.10
           destroyed; reading the getter here would make `open(url, "_parent")` from a removed frame answer the
           frame itself where the section names its parent. window_proxy_parent_navigable is JS_UNDEFINED at the
           top of the tree, which is step 5's "and currentNavigable otherwise". */
        JSValue p = window_proxy_parent_navigable(ctx, self);
        if (window_proxy_is(p)) return p;
        JS_FreeValue(ctx, p);
        return JS_DupValue(ctx, self);
    }
    /* Step 6's "currentNavigable's traversable navigable" — the walk's spelling for the same reason, and here
       the getter's null would fall past `window_proxy_is(chosen)` in the caller and MINT A NEW WINDOW where
       the section names one that already exists. */
    if (target_name_is(target, "_top")) return window_proxy_top_navigable(ctx, self);
    return JS_UNDEFINED;
}

/* RFC 4648 §4's alphabet, padding included: what JS_Base64Encode writes. */
#define NAV_NOTICE_BASE64_ALPHABET "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/="

/* A navigable_notice.h BASE64 field: `text`'s bytes (NULL is the empty text) as RFC 4648 §4 base64, through
   the engine's codec. The caller frees the result. */
static char *nav_notice_base64(const char *text)
{
    size_t len = text ? strlen(text) : 0, cap = JS_Base64EncodedSize(len) + 1, n;
    char *out = lexbor_malloc(cap);

    CHECK(out != NULL, "navigable: OOM encoding a create notice field for a peer instance");
    n = JS_Base64Encode(out, cap, (const uint8_t *)(text ? text : ""), len);
    CHECK(n < cap && (n > 0 || len == 0), "navigable: a create notice field's base64 buffer was sized wrong");
    out[n] = 0;
    return out;
}

JSValue navigable_create(JSContext *ctx, const char *url, const char *name, bool is_child,
                         const WindowFeatures *feat, SandboxFlags iframe_sandbox_flags,
                         JSValueConst container, const char *document_resource, const PostResource *post,
                         const char *referrer_policy)
{
    DCHECK(post == NULL || (url != NULL && document_resource == NULL),
           "a navigable was created with a POST resource and no destination to navigate with it, or beside a "
           "srcdoc resource — §7.4.2.2's documentResource is one of the two arms or null");
    const PolicyContainer *creator_container = document_policy(ctx);
    /* §7.1.7's CLONE OF THE CREATOR'S CONTAINER, in the form it travels — the ONE value this whole function
       hands on, to the local navigable's WindowProxy, to §7.4 step 14's load, and across the notice that
       provisions a peer instance. It is serialized ONCE, here, so those three cannot disagree about what the
       creator's container held, and so that an item added to a container reaches all three or none.
       It is the CREATOR's and never the child's, which is the whole content of CSP §2.2's note about the
       self-origin: a document that INHERITED its policy resolves `'self'` against the origin the policy came
       FROM, and the initial about:blank is exactly such a document. */
    SerializedPolicyContainer creator_policy;
    /* The provenance word for the navigation this create folds in — §7.3.1.3
       "Child navigables"' step 14, whose load reaches the network exactly as §7.4.2.2's navigate does. Read
       once here for the cross-origin child's create notice, an auxiliary navigable's open notice and the
       destination's surface row. A same-origin child's load is a job, whose request states the path of the
       flow running it (nav_path_marks).
       Named residual. Not covered: a cross-origin child's request made at §7.4.2.2 step 24's instant; the create
       notice asks the zone to load it on the creating path. Next diff hands the child's first navigation to a
       job as the same-origin arm does. Its absence shows as a timeline forked between an `<iframe>`'s insertion
       and its load sharing the one child Document its creator's path loaded.
       A DOCUMENT-INSTALL CREATE HAS NO RUNNING FLOW, and that is answered rather than asserted against:
       §4.8.5's insertion steps run for every `<iframe>` in the initial markup before this agent's frontier is
       seeded (see navigable_load_enqueue's own note about the task that has no owner), so the path that would
       say whether a gate was forced does not exist and no gate was forced — which is what
       engine_provenance_of_running_path answers `derived` for, in the under-claiming direction. */
    const int prov = engine_prov_of_running_path();
    const int drives = engine_driven_of_running_path();
    const char *provenance = engine_provenance_token(prov);
    const char *driven = engine_driven_token(drives);
    const char *pinned = engine_path_pinned_token();
    char *addr = NULL;
    const Origin *origin = NULL;
    /* §7.4.2.2's scheme dispatch, as child_address answered it — see the assertion below for why a create is
       the arm that has no answer for it rather than the arm that serves it. */
    bool destination_is_javascript = false;
    /* §7.1.5's DETERMINE THE CREATION SANDBOXING FLAGS, and the two arms are §7.4's two shapes of navigable.
       A CHILD has an embedder element, so its set is the union of that element's IFRAME SANDBOXING FLAG SET
       and the embedder document's own ACTIVE SANDBOXING FLAG SET — which is how a sandbox is inherited down a
       frame tree with no keyword able to escape it. An AUXILIARY navigable has no embedder, so its set is the
       new top-level browsing context's POPUP SANDBOXING FLAG SET, which §7.1's rules for choosing a navigable
       fill from the OPENER's flags only when the propagate flag survived the parse — the one place
       `allow-popups-to-escape-sandbox` acts. */
    SandboxEmbedder embedder;
    SandboxFlags creation_flags;
    uint32_t child;
    JSValue proxy;
    char *op;
    /* §7.3.1.3's PARENT, in the form a navigable crosses an instance boundary in — filled only on the arm that
       emits the notice, because that is the only arm where a navigable's tree has to be described to someone
       who cannot see it. */
    char *parent_id = NULL, *opener_id = NULL;
    /* AND WHAT §7.3.1.3's CONTAINER ANSWERED, on the same arm and for the mirror reason: the peer holds the
       navigable and this instance holds the ELEMENT that presents it. Permissions Policy §9.5's result, as
       text; see the notice below. */
    char *container_policy = NULL;
    /* AND WHAT HTML §3.1.3 "Ancestor origins"' STEPS ANSWERED FOR THAT SAME NAVIGABLE, on the same arm and for
       the same reason twice over: every input those steps read — the parent Document's own list, its ORIGIN
       RECORD, the container element — is in THIS heap, and the one that could not be sent even if the others
       were is the origin record, which is what §7.1.1's same origin decides step 10 by. See the notice below. */
    char *ancestor_origins = NULL;
    /* And HTML §15.3.2's container frame element margins for that navigable, on the same arm: the attributes
       are on the element in this heap. */
    char *frame_owner = NULL;
    /* AND §7.1.5's CREATION SANDBOXING FLAG SET FOR THAT SAME NAVIGABLE, as text, on the same arm and for the
       same reason as the three above: both of that section's inputs — the `<iframe sandbox>` ELEMENT and this
       document's own active set — are in this heap, and an element crosses no instance boundary. See the
       notice below. */
    char *sandbox_flags = NULL;
    /* HTML §7.3.2.1's CREATE A NEW BROWSING CONTEXT AND DOCUMENT, verbatim: "Let topLevelCreationURL be
       about:blank if embedder is null; otherwise embedder's relevant settings object's top-level creation
       URL." The embedder is the element this navigable is nested THROUGH, so `is_child` IS that condition —
       an auxiliary navigable has none and is its own top, and the about:blank it is created with is the
       address of the top-level environment until step 14's navigation moves it (js_nav_load_step).
       READ FROM THE CREATOR'S REALM, which is what "embedder's relevant settings object" says: this document
       is the embedder, `ctx` is its realm, and the field is the one its own environment was built with. */
    JSValue creator_tlu = realm_top_level_creation_url(ctx);
    const char *creator_tlu_s = JS_ToCString(ctx, creator_tlu);
    const char *tlu;
    /* AND THE OTHER HALF OF §8.1.3.1's PAIR, from the SAME sentence of §7.3.2.1 and answered differently: "Let
       topLevelOrigin be origin if embedder is null; otherwise embedder's relevant settings object's top-level
       origin", where `origin` is step 11's — the origin of the INITIAL about:blank Document this create makes
       the navigable with, which is the one this same function hands window_proxy_new below. So a CHILD
       inherits the creator's environment's field (read off the creator's own NAVIGABLE, which is where an
       environment's copy of it lives until a realm is built) and an AUXILIARY one is its own top-level
       environment. It is NOT the origin of `tlu`: §4.7 over `about:blank` mints a fresh opaque origin, and a
       navigable keyed to one is same origin with nothing — which is exactly how a popup's permission key came
       to disagree with its opener's. */
    const Origin *creator_tlo = window_proxy_top_level_origin(document_window_proxy(ctx));
    const Origin *tlo;
    /* §7.3.2.1's inherited opener policy for the initial about:blank this create makes the navigable with —
       computed below, beside the two §8.1.3.1 fields it is decided the same way as. */
    OpenerPolicyValue inherited_coop;

    DCHECK(creator_container != NULL,
           "§7.3.2.1 \"Creating browsing contexts\" was asked to clone a policy container from a document that "
           "has none — document_install builds "
           "one for every Document, including the initial about:blank, which is why the clone is an ordinary "
           "rule rather than an inheritance rule written for CSP");
    creator_policy = serialized_policy_container_of(creator_container);
    CHECK(creator_tlu_s != NULL, "navigable: this realm's top-level creation URL would not convert");
    tlu = is_child ? creator_tlu_s : "about:blank";
    tlo = is_child ? creator_tlo : origin_agent();
    DCHECK(is_child || iframe_sandbox_flags == 0,
           "§7.4's AUXILIARY navigable was created with an IFRAME SANDBOXING FLAG SET — an auxiliary navigable "
           "has no embedder element for one to come from, and §7.1.5 answers its creation flags from the POPUP "
           "sandboxing flag set instead");
    /* §7.3.1.3: "To create a new child navigable, given an ELEMENT element". A child navigable IS the content
       navigable of a navigable container, so the two halves of `is_child` are one fact and they are asserted
       against each other here rather than trusted separately — a child created without its element would leave
       §7.2.2.4's `frameElement` with nothing to return and §7.1.5's own flag set above with an embedder that
       cannot be named, and an auxiliary one created WITH an element would be presented by a frame it is not in.
       This is the same reason the sandbox assert above it exists, one link along. */
    DCHECK(is_child == JS_IsObject(container),
           "§7.4's create was given a navigable container element for an AUXILIARY navigable, or none for a "
           "CHILD one — §7.3.1.3 takes the element by name for a child and §7.3.1.7 step 8 creates an auxiliary "
           "navigable out of a target name with no element anywhere in the algorithm");
    embedder.iframe_flags = iframe_sandbox_flags;
    embedder.document_flags = document_active_sandbox_flags(ctx);
    creation_flags = sandbox_creation_flags(is_child ? &embedder : NULL,
                                            is_child ? 0 : sandbox_popup_flags(embedder.document_flags));
    DCHECK(is_child || (feat && feat->noopener) || url == NULL,
           "§7.3.1.7 step 8 creates an auxiliary traversable with no url, and its opener's §7.2.2.1 step 15 or "
           "§4.6.5 step 11 navigates it; only a noopener one, in a new browsing context group, is created at "
           "its destination");
    if (!child_address(ctx, url, creation_flags, &addr, &origin, &destination_is_javascript)) {
        /* the reference does not parse; the caller decides what that means */
        JS_FreeCString(ctx, creator_tlu_s);
        JS_FreeValue(ctx, creator_tlu);
        free(addr);
        return JS_UNDEFINED;
    }
    /* §7.4.2.2's scheme arm is unreachable from a create. A navigable this create takes a url for is created at
       its destination: §4.8.5's child (named residual below) and a noopener traversable, whose new browsing
       context group no document of this agent can reach. §7.4.2.3.2's evaluate-a-`javascript:`-URL needs the
       target's active document's settings object (its step 4), and such a navigable has none yet.
       An `<iframe src="javascript:…">` is created holding its initial about:blank and navigated by §4.8.5's
       process the iframe attributes (core/html/html_iframe.c).
       Named residual: `open("javascript:…", "_blank", "noopener")` is not covered. The next diff creates that
       traversable holding its initial about:blank and navigates it, with the nested peer arm the load job names.
       Its absence shows as this DCHECK. */
    DCHECK(!destination_is_javascript,
           "a navigable created at its destination was given a `javascript:` URL — §7.4.2.3.2 evaluates one in "
           "the target's active document, which a navigable created this way does not have yet. Create it "
           "holding its initial about:blank and navigate it (navigable_navigate's scheme branch)");
    /* Before the agent split, so a same-origin and a cross-origin destination are one row kind. */
    navigable_record_destination(ctx, addr, post, prov, drives);
    /* MINTED FROM THE CREATOR, not from the instance root: this agent holds one realm per same-origin
       document, and naming every child "<root>.…" would collide the moment two realms both created one. */
    child = world_mint_doc(document_doc(ctx));
    /* WHO THE NAVIGABLE HANGS OFF, and the two shapes §7.4 distinguishes. A CHILD navigable (§4.8.5's iframe)
       is nested in this one: its `parent` is this Window and it has no opener. An AUXILIARY one (§7.4's popup)
       is a TOP-LEVEL traversable — it is its own parent and its own top — and what links it back here is
       `opener`. Getting this pair backwards is not a detail: `parent`/`top`/`opener` are how a frame and a
       popup tell each other apart, and how testharness.js finds the window it is running in. */
    /* A noopener traversable is created "given null" (§7.3.1.7 step 8.3.7), so it is in a new browsing context
       group, an agent cluster of its own whatever its origin, which changes what the new navigable may reach. */
    if (child_in_this_agent(origin) && (is_child || !(feat && feat->noopener))) {
        /* A SECOND REALM IN THIS HEAP — HTML's similar-origin window agent, and the reason it is not a second
           instance: the corpus moves LIVE NODES across this boundary (a subframe created here and appended to
           the child's body, whose `parentNode` is then a node of the child) and assigns LIVE CLOSURES into the
           child's event handlers. Neither is a value that can be named across a transport; they are one object
           graph, and a browser's own model says so. */
        world_doc_adopt(child);   /* this agent holds it */
        /* §7.2.2.4: `parent` and `opener` ARE WindowProxies. They held the creator's GLOBAL, which made the
           `top` walk leave the proxies at the top and read a scriptable property to continue — and a popup's
           opener a Window rather than the navigable it belongs to. The creator's own proxy is what both are. */
        /* §7.4: `noopener` means the new navigable HAS NO OPENER — not that the opener is hidden, that there
           is not one — so the link is never made rather than made and filtered. A CHILD navigable (§4.8.5's
           iframe) has no opener in the first place and no features to ask. */
        /* §7.4 CREATES THE NAVIGABLE WITH THE INITIAL about:blank, and step 14 navigates it afterwards — so
           the navigable's own address is about:blank and the DESTINATION belongs to the navigation, never to
           the creation. Recording the destination here instead was not a shortcut with the same answer: the
           realm is materialized lazily, so a read reaching through this navigable before the load job ran
           would have built the DESTINATION document early, and the job would then have found a materialized
           navigable and loaded the same address a second time into a second document — two fetches, two
           realms, one navigable, and nothing to say so. With about:blank here that early read materializes
           the document §7.4 actually created (no response, no fetch) and the job supersedes it, which is both
           what the spec describes and the only version with one load in it. */
        /* §7.3.2.1's DETERMINE THE ORIGIN FOR THE DOCUMENT THIS NAVIGABLE IS CREATED WITH, WHICH IS THE
           INITIAL about:blank AND NOT THE DESTINATION. Its address is `about:blank` two lines down for
           exactly that reason, and its origin is the matching answer: about:blank with a non-null source
           origin returns the SOURCE origin, which is this agent's. The destination's origin belongs to the
           LOAD and travels with the job (which is why
           the job carries a handle); recording it here would give the initial Document a principal it never
           had — the same "an operation takes its inputs with it" split the address already makes. */
        /* HTML §7.3.2.1's INHERITED OPENER POLICY, the last step of create-a-new-browsing-context-and-
           document's "if creator is non-null" block: "If creator's origin is same origin with creator's
           relevant settings object's TOP-LEVEL ORIGIN, then set document's opener policy to creator's browsing
           context's TOP-LEVEL browsing context's active document's opener policy."
           THE CONDITION NAMES §8.1.3.1's FIELD, not the top navigable's active document's origin — the
           creator's own environment answers it without walking anywhere, and `creator_tlo` above is that
           field. The creator is a document of THIS instance, so its origin is the agent's.
           AND THE CONDITION IS WHAT MAKES THE READ LOCAL: same origin with the top-level origin means the
           top-level Document is same-origin with this one, hence in the same `(browsing context group,
           origin)` agent cluster, hence in this instance. The one shape that is not — a same-origin document
           nested through a cross-origin one — reaches window_proxy_opener_policy's remote crash, which names
           the cross-instance read to build rather than inventing a value.
           `unsafe-none` OTHERWISE is §7.1.3's initial value and a real answer: a creator that is cross-origin
           with its own top inherits nothing, which is why a `same-origin-allow-popups` page's cross-origin
           iframe does not pass that value on to the popups IT opens.
           A CROSS-ORIGIN CHILD IS THE PEER'S TO DECIDE and this arm is not reached for one: the notice below
           carries the creator's policy container and its top-level creation URL, and it does NOT yet carry
           this row, so a peer instance's initial about:blank starts at §7.1.3's initial value. That is a field
           to add to the notice beside the policy, and it is named here rather than guessed at from the peer's
           own response. */
        inherited_coop = OPENER_POLICY_UNSAFE_NONE;
        if (origin_same(origin_agent(), creator_tlo)) {
            JSValue top = window_proxy_top_navigable(ctx, document_window_proxy(ctx));

            DCHECK(window_proxy_is(top),
                   "§7.3.2.1 walked to this document's TOP-LEVEL browsing context and found no navigable — "
                   "every navigable is its own top or has one, and the walk ends at a WindowProxy either way");
            inherited_coop = window_proxy_opener_policy(top);
            JS_FreeValue(ctx, top);
        }
        proxy = window_proxy_new(ctx, child, "about:blank", origin_agent(), name, feat && feat->is_popup,
                                 /* §7.1.5's creation sandboxing flags, decided above. §7.3.2.1 hands
                                    exactly this set to the initial about:blank Document as its ACTIVE
                                    SANDBOXING FLAG SET, and it is kept on the navigable for the same reason
                                    the policy is: that Document's realm is materialized later, possibly by
                                    another document. */
                                 creation_flags,
                                 /* §7.3.2.1's INHERITED OPENER POLICY, decided above. It rides here for the
                                    same reason the flags and the policy do: the initial about:blank Document
                                    this navigable is created with is materialized later, and by then the
                                    creator's top-level Document may have been replaced by a navigation. */
                                 inherited_coop,
                                 /* §7.1.7/§7.3.2.1: a navigable created with no address has no response to
                                    carry a container, so it gets the CLONE OF THE CREATOR'S — the SAME value
                                    this function sends to a PEER instance for a cross-origin child, which is
                                    where the gap was: the remote path carried the creator's container and the
                                    local one did not. Taken now rather than at materialization, because a
                                    srcless child's realm is built later and by whichever same-origin document
                                    reads through it first, which need not be its creator. */
                                 creator_policy,
                                 /* §7.3.2.1's `creatorBaseURL`: "Set creatorBaseURL to creator's document
                                    base URL" — this realm is the creator, and the initial
                                    about:blank Document this navigable is created with takes it as its ABOUT
                                    BASE URL. Taken now rather than at materialization, for the reason the
                                    policy container is: a srcless child's realm is built later and by
                                    whichever same-origin document reads through it first, whose base URL is
                                    not the creator's. It is the creator's BASE URL and not its ADDRESS, so a
                                    creator carrying `<base href>` passes the base on — which is what makes
                                    `open()` from such a page resolve its child's relative URLs the way a
                                    browser does. */
                                 document_base_url(ctx),
                                 /* HTML §8.1.3.1's TOP-LEVEL CREATION URL, and §7.4 states it from both ends.
                                    A CHILD navigable is NESTED, so its documents' environments inherit their
                                    creator's — this document's, read off its own realm — and an `about:blank`
                                    iframe of an `http` page is therefore not a secure context even though
                                    §3.2 hands a TOP-LEVEL `about:blank` a free pass. An AUXILIARY navigable
                                    IS a top-level traversable, so it is its own top and its environment's
                                    top-level creation URL is the address it was created at. Taken at creation
                                    like the policy container, and for the same reason: the realm is built
                                    later and by whichever same-origin document reads through it first. */
                                 tlu,
                                 /* AND §8.1.3.1's TOP-LEVEL ORIGIN, decided above from the same §7.3.2.1
                                    sentence. For an AUXILIARY navigable it is the origin of the initial
                                    about:blank Document this call is minting — the same `origin_agent()` this
                                    call passes as that Document's origin — which is what makes a popup's
                                    permission key its opener's rather than a fresh opaque one derived from
                                    the `about:blank` its top-level creation URL is. */
                                 tlo,
                                 is_child ? document_window_proxy(ctx) : JS_UNDEFINED,
                                 (is_child || (feat && feat->noopener)) ? JS_NULL
                                                                        : document_window_proxy(ctx));
        CHECK(!JS_IsException(proxy), "a navigable's WindowProxy could not be allocated");
        /* §7.4's DECISION IS A FACT ABOUT THE NAVIGABLE, so it is read back where it was written. A popup that
           does not know it is one answers `true` from all six of §7.2.2.5's BarProps, which is precisely how
           the corpus tells a popup from a tab — and a value written and then not there is worth catching at
           the write rather than 51 subtests downstream in another realm. */
        DCHECK(window_proxy_is_popup(proxy) == (feat != NULL && feat->is_popup),
               "a navigable did not keep §7.4's popup decision across its own creation");
        /* §7.1's search reaches a CHILD down its parent's document tree; a top-level traversable is reachable
           from nothing, so the group holds it — see navigable_choose_name. */
        if (!is_child) navigable_group_add(ctx, proxy);
        /* HTML §7.3.1.2 create-a-new-top-level-traversable: "If opener is non-null, then legacy-clone a
           traversable storage shed given opener's top-level traversable and traversable." This arm creates a
           top-level traversable only with this document as its opener. */
        if (!is_child) storage_shed_legacy_clone(ctx, document_window_proxy(ctx), proxy);
        /* An auxiliary navigable this agent holds is announced, so the zone records who created it and can
           bound the opener a later navigation of it into a peer claims (navigable_notice.h). */
        if (!is_child) navigable_announce_open(ctx, child, proxy, creation_flags, provenance, driven, pinned);
        else navigable_announce_child(ctx, child, container, origin, creation_flags, provenance, driven, pinned);
        /* §7.4 STEP 14: NAVIGATE THE NEW NAVIGABLE TO url — and navigating is what makes the document RUN. It
           is a JOB rather than a call, for the reason js_nav_load_step states, but it is ENQUEUED here and
           unconditionally: a navigable's own scripts are an observable that owes nothing to the creator, and a
           popup posts back to its opener without the opener ever touching the proxy. Not scheduling this at
           all was twelve files in html/browsers reporting nothing — not a saving, a popup that never ran.
           A navigable with NO address enqueues NOTHING, and that is the same sentence read the other way: it
           holds the initial about:blank Document §7.4 created it with, that Document has no scripts by
           construction, and the ONLY way to observe it is a read through this proxy — which builds it then.
           The deferral has no observable there, and it is load-bearing: a forced-execution frontier runs this
           `open()` once per flow, so materializing every never-touched about:blank exhausted the heap at ~2030
           flows with the initial parse failing to allocate. The line between the two is what a navigable DOES,
           not what it costs.
           THE TEST IS "IS THERE ANYTHING TO FETCH", which for §7.4 is the `about:` scheme: about:blank has no
           response and no content, so navigating to it produces the Document the navigable already has. It is
           the same test the RealmBuilder applies to decide whether to fetch, and it is stated in both places
           because it is one spec fact about the scheme rather than a protocol between them. */
        /* …AND "IS THERE ANYTHING TO FETCH" IS NOT THE SAME QUESTION AS "IS THE SCHEME `about:`", WHICH IS
           WHAT THE SECOND CLAUSE IS. §7.4.5 builds a response for exactly one `about:` destination — create
           navigation params from a SRCDOC resource, whose response's URL is `about:srcdoc` and whose body is
           the resource this call was handed — so a srcdoc frame is the one `about:` URL that HAS content, and
           the deferral above is about content rather than about a scheme. Reading the scheme alone left
           `<iframe srcdoc>` holding the initial about:blank for ever, with §NO-STUBS' forcing function unable
           to fire because no global was missing: an empty frame, running nothing, indistinguishable from a
           srcless one. The resource is what tells them apart, so the guard asks for it. */
        if (strncmp(addr, "about:", 6) != 0 || document_resource != NULL)
            /* §7.1.7: the CREATOR's container, for §7.4's create — every item of it, as one value. */
            /* AND §7.4.5's aboutBaseURL, WHICH A SRCDOC DESTINATION NEEDS AND A FETCHED ONE HAS NONE OF. This
               was an unconditional null under a note saying the `if` above admitted no `about:` URL, and that
               note retires with the clause that made it true: §2.4.3 "Document base URLs" step 1 ASSERTS an
               iframe srcdoc Document has a non-null about base URL (core/dom/document.c states the same
               assert from the other side), because every relative URL in the srcdoc — and the `<base href>` it
               may carry — resolves against the FRAME'S NODE DOCUMENT and never against `about:srcdoc`, whose
               opaque path makes the parse fail. The initiator is this document, which is §7.4.2.2's
               initiatorBaseURLSnapshot, and the spelling is the one both other callers of this function's
               enqueue use so the rule is stated one way. */
            navigable_load_enqueue(ctx, proxy, addr, origin, creator_policy,
                                   strncmp(addr, "about:", 6) == 0 ? document_base_url(ctx) : NULL,
                                   document_resource, post, referrer_policy, creation_flags);
    } else {
        /* AND A SRCDOC FRAME CAN REACH THIS ARM, WHICH IS A CAPABILITY AND NOT A CONTRADICTION. §7.3.2.1's
           determine the origin answers a srcdoc destination with the SOURCE origin — step 3, "if url is
           about:srcdoc … return sourceOrigin" — so a srcdoc child is same-origin with its creator and takes the
           arm above, UNLESS its element carries `sandbox`: §7.1.5's sandboxed origin browsing context flag
           "forces content into an opaque origin", step 1 runs before step 3, and an opaque origin is same origin
           with nothing.
           AND IT IS ANOTHER AGENT CLUSTER AND NOT MERELY ANOTHER ORIGIN, WHICH IS THE STEP A READER CHECKING
           THIS WILL GET WRONG: §8.1.2.2 "Integration with the JavaScript agent cluster formalism" keys a
           cluster on a SITE — "An agent cluster key is a site or tuple origin" — so that algorithm alone reads
           as a sandboxed child sharing its parent's, and this engine's origin-keyed instance as the stricter of
           the two. They AGREE here: §7.1.1.1 "Sites"' obtain a site returns an opaque origin UNCHANGED ("If
           origin is an opaque origin, then return origin") and its same site answers false for any two distinct
           opaque origins, so the group's agent cluster map holds no entry under this child's key.
           So `<iframe sandbox srcdoc="…">` is a second INSTANCE with a document body this
           instance is holding, and the notice below has no field for it — the peer would provision a navigable
           at `about:srcdoc` with nothing to parse.
           BUILD: TWO FIELDS AND NOT ONE, and the second decides whether the first is worth having. §7.4.5's
           DOCUMENT RESOURCE is the bytes; §7.4's ABOUT BASE URL is the other operand of the SAME algorithm —
           create navigation params from a srcdoc resource returns navigation params whose about base URL is
           "entry's document state's about base URL" — and §2.4.3 "Document base URLs"' fallback base URL step
           1 makes it required for precisely this document, "Assert: document's about base URL is non-null".
           core/dom/document.c HOLDS that assert. WHAT STOOD HERE SAID a peer handed the resource ALONE
           ABORTS THERE, under a message naming whoever created the Document as at fault — this defect
           relocated into a file that did not cause it rather than closed — and that is rewritten rather than
           dropped, because it is the reasoning a reader re-derives from §2.4.3 alone.
           AND THE CLAUSE THAT REPLACED IT IS REFUTED IN ITS TURN, BY THE ONE STRUCTURAL FACT IT RESTS ON — KEPT
           IN ITS OWN WORDS BECAUSE IT IS THE CONVENIENT READING AND THE NEXT READER WILL RE-DERIVE IT. It said:
           "The refusal is navigable_load_enqueue's now: a peer's host routes the load it provisions back
           through the one call every load converges on, and that call asserts that §7.4.2.2's resource arrives
           with §7.4.5's about base URL, so the relocation is closed BY CONSTRUCTION and what is still owed is
           the FIELD." navigable_load_enqueue IS STATIC IN THIS FILE and is declared in no header, so no host
           entry can reach it at all: `git grep -n navigable_load_enqueue -- '*.h'` answers nothing, and
           `git grep -nw navigable_load_enqueue -- engine` answers THREE call sites, all of them here (the
           navigate, the reload and the same-agent arm below). A peer's host does NOT route its root document
           through it — main.c's qjs_init parses with engine_parse_document and installs with
           engine_realm_install. THAT ARGUMENT USED TO READ `whose nine parameters hold no about base URL and
           whose path calls nothing that writes one: document_set_about_base_url answers ONE caller, this
           file's own realm builder`, and it is rewritten rather than deleted because its CONCLUSION is
           unchanged and its EVIDENCE now names a function that does not exist — a reader greping the old
           spelling gets zero and reads that as a fabricated citation rather than as a retired one. There is no
           setter any more: HTML §7.4's about base URL is an ARGUMENT of document_install, carried from this
           file's own builder call, and main.c's root install passes it explicitly as NULL because a root
           document is created FROM A RESPONSE.
           AND THE `STILL REACHES core/dom/document.c's §2.4.3 STEP 1 ASSERT` CLAUSE THAT STOOD HERE IS RETIRED
           BY THE DIFF THAT MADE THAT ASSERT EXACT, IN THE DIRECTION THAT MATTERS TO THIS REFUSAL. Step 1's
           condition is HTML §4.8.5's CLASS and is now carried as a creation fact rather than sniffed off the
           address, and a peer's root install states that fact FALSE — so a peer handed the resource alone
           would no longer abort at all: §2.4.3 would answer its step 3, the address `about:srcdoc`, and every
           relative URL in that frame would fail to parse SILENTLY. The refusal below is therefore not
           belt-and-braces over a downstream abort, it is the ONLY thing standing there, which is an argument
           for the DFAIL rather than against the exactness — a page-reachable abort keyed on an address was
           firing on ordinary DOMParser and clone documents that are not of the class at all.
           THE LEDGER IS UNCHANGED AT TWO FIELDS AND THE CLASS IS NOT A THIRD, which is the one thing a reader
           re-deriving this is likely to get wrong: `is_iframe_srcdoc` is settled at the load's own open as
           `resource != NULL`, so a peer handed the resource derives it from that resource EXACTLY as this
           file does, on its own side of the boundary. What has to cross is still the BYTES and the BASE URL.
           WHAT IS ALSO OWED IS AN ABI PARAMETER, WHICH IS WHY THE TWO HALVES OF THE `BUILD` ABOVE ARE NOT
           SYMMETRIC AND MUST NOT BE PRICED AS ONE. The RESOURCE has a whole path already: it is the bytes field
           the provisioning record carries, which reaches qjs_init as `(html, html_len)` and is parsed, so the
           notice field is genuinely all of it. The ABOUT BASE URL has NO path — qjs_init's parameters do not
           include it — so it needs a hop at every party between this notice and that entry, and one of
           those hops is the ABI's own signature. The clause "with the readers this host already has for the
           container" is true of the container and of the resource and false of the base URL.
           NEITHER FIELD IS DERIVABLE FROM
           WHAT THIS RECORD CARRIES: the top-level creation URL beside them is §8.1.3.1's, which for a nested
           frame is the TOP document's and never this one's, and the creator's ADDRESS is not its BASE URL the
           moment it carries `<base href>`, which is what the same-origin arm above passes document_base_url
           for. Both are entries of navigable_notice.h's create table; the resource is a DOCUMENT rather than a
           URL, so it is a BASE64 entry, as the creator's CSP texts are.
           HOW ITS ABSENCE SHOWS: `<iframe sandbox srcdoc="<script>…">` presents a frame whose document is
           EMPTY and whose scripts never ran, while the identical markup without `sandbox` runs — and nothing in
           the run names the sandbox attribute, because the two frames differ only in which arm of this
           function they took. */
        if (document_resource != NULL)
            DFAIL("§7.3.1.3's create reached its CROSS-INSTANCE arm for a child navigable that carries "
                  "§7.4.2.2's DOCUMENT RESOURCE — an `<iframe sandbox srcdoc=\"…\">`, whose §7.1.5 sandboxed "
                  "origin flag forces §7.3.2.1's determine-the-origin past its about:srcdoc step and into a "
                  "fresh OPAQUE origin, so the frame is a document of another agent cluster and another "
                  "INSTANCE. The notice below carries this navigable's address, origin, parent, container "
                  "policy, ancestor origins, sandboxing flags and its creator's whole policy container, and it "
                  "does NOT carry the document's own BYTES, nor §7.4's ABOUT BASE URL — TWO facts a srcdoc "
                  "peer cannot derive and not one. Add §7.4.5's resource AND that base URL to "
                  "navigable_notice.h's create table. THE TWO HALVES COST DIFFERENT AMOUNTS AND THE COMMENT "
                  "ABOVE HOLDS THE LEDGER: the RESOURCE reaches a peer's qjs_init as the provisioning record's "
                  "own bytes and needs nothing but this field, while the ABOUT BASE URL reaches nothing — "
                  "qjs_init takes no about base URL at all, and main.c's root install states NULL for the one "
                  "document_install now takes, because a root document is created FROM A RESPONSE and §2.4.3 "
                  "answers for one with its own address. The value reaches a Document only through THIS file's "
                  "realm-builder call, which is a CHILD realm of THIS agent and not a peer's root. So it is an "
                  "ABI SIGNATURE and every hop to it, not a field — and the last hop, document_install's own "
                  "parameter, is the one that already exists. A PREVIOUS CLAUSE HERE SAID THE REFUSAL WAS "
                  "navigable_load_enqueue's, `the load a peer's host provisions included`, and THAT IS FALSE: "
                  "that function is static in this file, is in no header, and has three call sites all here. "
                  "A LATER CLAUSE SAID SUCH A PEER STILL REACHES core/dom/document.c's §2.4.3 step 1 assert, "
                  "and that is retired too: step 1's condition is §4.8.5's CLASS, carried as a creation fact "
                  "and stated FALSE by every root install, so a peer handed the resource alone answers step 3 "
                  "— the address — and fails every relative URL SILENTLY. This refusal is the only thing "
                  "standing there. THE CLASS IS NOT A THIRD FIELD: it is derived from the resource at the "
                  "open, so a peer derives it from the resource too, and what must cross is still TWO. "
                  "Both are entries of navigable_notice.h's create table, which every reader indexes by name");
        /* THE NOTICE, and every field of it is load-bearing. The CHILD is the name the host provisions an
           instance under; the CREATOR names who made it, which is what the host routes replies through and what
           a browser would decide policy from; the URL is the child's initial address; the ORIGIN is the
           child's; the PARENT is §7.3.1.3's link, without which the peer's own navigable is a top-level
           traversable by that section's definition; the CONTAINER POLICY is what that section's OTHER link
           answered — Permissions Policy §9.5 run over the element this document presents the child with, whose
           result the peer cannot compute and must not guess; the SELF-ORIGIN and the POLICY are the two halves of
           HTML §7.3.2.1's CLONE OF THE CREATOR'S policy container ("Creating browsing contexts": "Set
           document's policy container to a clone of creator's policy container"), serialized — which the
           container can do precisely because it is a flat parse over one owned string plus the origin beside
           it, so the clone that crosses an instance and the clone that crosses a session are the same
           operation. */
        /* AND §8.1.3.1's TOP-LEVEL CREATION URL, which crosses for exactly the reason the policy container
           does: the child's ENVIRONMENT is decided by the operation that created it, the instance that will
           host the child cannot derive it, and a peer that answered from the child's own address would report
           an https document nested in an http page as a secure context. A URL cannot contain a tab —
           url_serialize percent-encodes one — so it is a TOKEN field. */
        /* THE ORIGIN CROSSES AS ITS SERIALIZATION, and that is not a lapse — a record crosses an instance no
           more than a JSValue does, and what the peer needs is its own principal, which its host will state
           back. A peer's opaque origin is same origin with nothing here, which is exactly right: two Documents
           sharing ONE opaque origin share an agent cluster, so they are never on two sides of this line. */
        /* THE CLONE CROSSES AS A WHOLE CSP LIST, WHICH IS TWO FIELDS AND NOT ONE. CSP §2.2 "Policies" makes a
           CSP list "a struct consisting of policies (a list of policies) and a self-origin (an origin which is
           used when matching the 'self' keyword)", and the bytes of a serialized policy contain only the first
           half — §2.2.2 "Parse response's Content Security Policies" states the second from OUTSIDE them
           ("self-origin is response's URL's origin"). So a peer handed the text alone had exactly one place
           left to get it: its own address. That is the wrong origin by construction for an INHERITED list, and
           CSP §2.2's own note says so — the self-origin exists "to facilitate the 'self' checks of local scheme
           documents/workers that have INHERITED their policy but have an opaque origin". §6.7.2.8 "Does url
           match expression in origin with redirect count?" is the sole reader, and it answers `'self'` by
           comparing the request's URL against THAT origin, so a creator's `script-src 'self'` read against the
           child's address permits the child's origin and refuses the creator's — a sink this engine would
           report as CSP-blocked when it fires, or as live when it does not.
           An origin's serialization cannot contain a tab (it is scheme, "://", host and an optional port, and
           the opaque one is the three bytes `null`), so it is a TOKEN field.
           IT IS ALWAYS PRESENT, EVEN WHEN THE POLICY IS EMPTY, AND THAT IS WHAT SAYS THERE IS A CONTAINER AT
           ALL. §2.2 gives every CSP list a self-origin whether or not it holds policies, so a creator that
           sends no CSP still states one here — and the receiving side reads the PRESENCE of this field, not of
           the policy, to decide whether §7.1.7's clone happened, because a Document merges CSP §3.3's `<meta>`
           policies into that same list under that same self-origin. An empty policy with a self-origin beside
           it and an empty pair are two different facts and the record can say both.
           HTML §7.1.7's OWN "clone a policy container" DOES NOT RESTATE IT — its steps are "let clone be a new
           policy container" and "for each policy in policyContainer's CSP list, append a copy of policy into
           clone's CSP list", which move the POLICIES and are silent about the list's other half. That is an
           editorial hole rather than a licence to re-derive one at the far end: CSP §2.2's note states the
           intent directly, and this notice carries what the note requires. */
        DCHECK(serialized_policy_container_exists(creator_policy),
               "§7.3.2.1's clone of the creator's policy container was about to cross to a peer instance with "
               "no CSP §2.2 SELF-ORIGIN — every container this engine builds has one (policy_container_new "
               "requires it), so an absent one is a creator whose container was built somewhere that did not "
               "state it, and the peer would resolve `'self'` against its own address instead");
        /* AND §7.1.5's CREATION SANDBOXING FLAG SET, WHICH IS NOT AN ITEM OF THE CONTAINER BESIDE IT — §7.1.7
           gives a policy container a CSP list, an embedder policy, a referrer policy and two integrity
           policies, and no sandboxing flag set is among them. It is a SEPARATE statement about the same
           navigable, in the same class as the parent, the container answer and the ancestor list: computed
           HERE because both of §7.1.5's inputs are here — "if embedder is an element, then the flags set on
           embedder's iframe sandboxing flag set" and "…on embedder's node document's active sandboxing flag
           set" — and neither the `<iframe sandbox>` element nor this document's own set can cross.
           IT IS THE PEER'S §7.4.2.1 TARGET SNAPSHOT PARAMS, NOT A CONVENIENCE. "To snapshot target snapshot
           params given a navigable targetNavigable, return a new target snapshot params with: sandboxing flags
           — the result of determining the creation sandboxing flags given targetNavigable's active browsing
           context and targetNavigable's container", and §7.4.2.2 makes finalSandboxFlags "the union of
           targetSnapshotParams's sandboxing flags and policyContainer's CSP list's CSP-derived sandboxing
           flags". The peer computes the SECOND half from the response it loads; the first is this value and it
           can come from nowhere else, so a peer without it takes the empty set and runs the scripts, the form
           submissions and the `document.domain` relaxation the `sandbox` attribute forbids.
           A SANDBOXED CHILD IS ALWAYS ON THIS SIDE OF THE LINE, which is why this field is reachable at all
           rather than a case that never happens: the SANDBOXED ORIGIN flag makes the child's origin OPAQUE
           (child_address runs §7.3.2.1's determine-the-origin with it), an opaque origin is same origin with
           nothing, so §7.1.1 puts every such child in another agent cluster and child_in_this_agent sent it
           here. `sandbox=allow-same-origin` keeps the origin and can still leave fifteen other flags set, so
           the two arms of that keyword are the two ways this field is non-empty rather than one.
           IT CROSSES AS §7.1.5's OWN FLAG NAMES, COMMA-SEPARATED, and the separator is the one thing here a
           reader should not take on trust: those names CONTAIN SPACES, so the SPACE that joins §3.1.3's
           ancestor origins and Permissions Policy §9.5's answer beside it cannot delimit this one — a
           space-joined set does not parse. sandboxing.h states the whole rule and asserts it per name. */
        sandbox_flags = sandbox_flags_serialize(creation_flags);
        CHECK(sandbox_flags != NULL,
              "navigable: OOM stating §7.1.5's creation sandboxing flag set for a peer instance");
        /* NO TAB ASSERT BESIDE THE OTHERS, AND THAT IS NOT AN OMISSION: sandbox_flags_serialize asserts the
           absence of a tab (and of its own separator) per FLAG NAME, at the one place that can see the
           vocabulary, so a check here would be that invariant restated one caller along. */
        /* §7.1.4'S ITEM CROSSES THE NOTICE TOO, as four TOKEN fields beside the self-origin.
           A `report-to` ENDPOINT IS SAFE IN A SPLIT FIELD and that is the standard's own guarantee rather than
           an assumption about what servers send: §7.1.4.1 makes the parameter a structured-field STRING, and
           RFC 8941 §3.3.3 "Strings" defines one as "zero or more printable ASCII characters (i.e., the range
           %x20 to %x7E)" and notes in as many words that "this excludes tabs, newlines, carriage returns".
           The VALUES cross as §7.1.4's three strings rather than as this enum's integers, so the peer that
           reads them is reading the standard's vocabulary and not this build's declaration order.
           IT IS THE CREATOR'S ITEM AND NOT THIS ENGINE'S RESPONSE'S: §7.1.7's clone moves the whole container
           and §7.3.2.1 clones the CREATOR's, so a peer that obtained one from the CHILD's response would be
           answering the wrong document's question — which is the same substitution the self-origin above
           exists to prevent, one item along. */
        DCHECK(!strchr(creator_policy.embedder.endpoint, '\t') &&
               !strchr(creator_policy.embedder.report_only_endpoint, '\t'),
               "§7.1.4's `report-to` reporting endpoint contains a TAB and this record is tab-delimited — RFC "
               "8941 §3.3.3 \"Strings\" excludes tabs from a structured-field string, so a byte that reached "
               "here is one the structured-field parser admitted and should not have; it would split this "
               "notice into more fields than it has and shift the creator's policy text onto the wrong one");
        /* §7.1.7's referrer policy item crosses beside the embedder policy: "Set clone's referrer policy to
           policyContainer's referrer policy". It is a Referrer Policy §3 token or "" (Referrer Policy §3.9
           "The empty string"), none of which holds a TAB. */
        DCHECK(creator_policy.referrer_policy != NULL && fetch_is_referrer_policy(creator_policy.referrer_policy),
               "§7.1.7's referrer policy item of the creator's container was about to cross to a peer instance "
               "as no Referrer Policy §3 value — serialized_policy_container_of reads it off a live container, "
               "which holds one from creation, so this is a container whose item was written outside "
               "policy_container_set_referrer_policy");
        /* HTML §7.3.1.3 "Child navigables" — THE ONE FACT THE PEER COULD NEVER DERIVE ABOUT ITS OWN NAVIGABLE,
           and the reason this field is the PARENT rather than a flag. The section defines the term over the
           link and not over a property of the navigable: "A navigable navigable is a child navigable of another
           navigable potentialParent when navigable's parent is potentialParent. We can also just say that a
           navigable 'is a child navigable', which means that its PARENT IS NON-NULL." A peer instance mints its
           root proxy for a navigable nothing there created, so its parent slot was JS_UNDEFINED — and a
           navigable whose parent is null IS a top-level traversable, everywhere, by that definition. That is
           not one wrong answer: §7.1.4.2 "Embedder policy checks" step 1 returns true for it, §7.2.2.4's
           `parent` and `top` answer the frame itself, §7.5.9/§7.5.10's subtree walks find nothing above it, and
           every one of those is a plausible answer about a top-level page rather than a crash.
           IT IS NOT THE CREATOR FIELD SAID TWICE, AND THE TWO MUST NOT BE COLLAPSED. The creator is a ROUTING
           fact — which instance made this, so a reply reaches it — and it is present for an AUXILIARY navigable,
           which has no parent at all; the parent is §7.3.1.3's TREE LINK and carries a whole identity (origin,
           name, parent, opener) rather than a name. They name one document for one shape of navigable, which is
           the same coincidence §7.1.4.2's parentPolicy rests on, and a reader who deleted either would be
           deleting the case where they differ.
           IT CROSSES AS THE NAVIGABLE'S IDENTITY, in the one grammar a navigable already crosses an instance
           boundary in (core/frame/remote_object.h's 'W' record), because a NAME is not enough to MINT one: the
           peer holds no proxy for this navigable, and remote_object.c states in as many words that minting
           needs the parent's own origin, name, parent and opener. The five base64 fields are '.'-terminated and
           the tag is one letter, so nothing in it can contain a tab.
           `u` — the grammar's own undefined — IS THE POSITIVE STATEMENT THAT THERE IS NO PARENT, and it is what
           an AUXILIARY navigable sends: §7.3.1.7 step 8 creates one out of a target name with no element
           anywhere in the algorithm, so it is its own top and what links it back here is `opener`. An empty
           field would be a hole a reader could default; a value in the encoding's own vocabulary is a fact.
           THE PARENT IS THIS DOCUMENT because §7.3.1.3's create-a-new-child-navigable runs in the embedder's
           realm — "let parentNavigable be element's node navigable" — which is the same proxy this call hands
           the child two lines below as its parent on the same-agent arm. */
        /* AND PERMISSIONS POLICY §9.5's ANSWER FOR THIS NAVIGABLE, WHICH IS THE OTHER FACT §7.3.1.3's CONTAINER
           HOLDS AND THE ONE THE PEER CANNOT GET AT ALL. §9.5 is "given null or an element (container) and an
           origin (origin)", and BOTH of its arguments are HERE: the element is `container`, in this document's
           tree, and the origin is the child's — the one this same create computed and puts on the record two
           fields along. The peer holds neither. So the algorithm runs ONCE, in the heap that has its
           arguments, and its RESULT crosses.
           IT IS THE RESULT AND NOT THE INPUTS, and the difference decides how much has to cross and how many
           places evaluate one algorithm. §9.7's steps 2 and 3 run §9.8 over the CONTAINER DOCUMENT's own
           permissions policy at two different origins, step 5 matches §9.4's container policy against the
           child's origin, and step 7 compares the two origins — so "the inputs" is that document's whole
           policy (inherited AND declared), its origin, and the `allow` attribute's bytes, and a peer given
           them would be a SECOND site running §9.7.
           WITHOUT IT THE PEER TOOK §9.7 STEP 1 — "if container is null, return `Enabled`" — for a navigable
           that HAS a container, which grants a cross-origin child every supported feature its embedder was
           never asked about, `cross-origin-isolated` included. It crashes there now instead, and this is what
           it crashes for the want of.
           A `null` CONTAINER IS SENT AS A WORD, not as an empty field: §7.3.1.7 step 8's AUXILIARY navigable
           has no element anywhere in its algorithm, which is a FACT about it, and the peer reads the two apart
           through permissions_policy_serialized_has_container. `is_child` is that condition — this function
           asserts the pairing with `container` at its head — and it is the same condition the parent field
           above splits on, which is not a duplication: they are two links of §7.3.1.3 that a child navigable
           has both of and an auxiliary one has neither of, and a peer that was told only one would have to
           infer the other. */
        /* AND HTML §3.1.3 "Ancestor origins"' INTERNAL ANCESTOR ORIGIN OBJECTS LIST FOR THIS CHILD, WHICH IS
           THE THIRD FACT §7.3.1.3's CREATE HOLDS AND THE PEER CANNOT REACH. §3.1.3's steps read the parent
           Document's own recorded list (step 5), that Document's ORIGIN RECORD (steps 9 and 10) and the
           CONTAINER ELEMENT (step 6). All three are in THIS heap and none of them crosses: a Document's
           ancestry is not carried by the navigable identity beside it, an element does not cross at all, and
           an origin RECORD is exactly what a serialization drops — §7.1.1 decides an opaque origin by
           identity and every opaque origin is the three bytes `null`.
           THAT LAST ONE IS WHY THE RESULT CROSSES AND NOT THE INPUTS, and it is not a corner: the commonest
           way to reach this arm at all is a `data:` iframe, whose child origin is a NEW OPAQUE ORIGIN and is
           therefore same origin with nothing — which is what routed it here. A peer re-running step 10 over
           serialized text would mask an ancestor that is not the parent's in precisely that case.
           §3.1.3's step 3 IS THE OTHER ARM AND IT IS A FACT, NOT AN ABSENCE: "let parentDoc be document's
           container document; if parentDoc is null, then return output". §7.3.1.7 step 8's AUXILIARY navigable
           has no element anywhere in its algorithm, so it has no container document and its list is EMPTY for
           ever. The record says so in that grammar's own word rather than by carrying nothing, and the peer
           reads the two apart through document_ancestor_origins_serialized_has_ancestors — the same split
           `is_child` makes for the container and the parent, because it is the same one link of §7.3.1.3. */
        if (is_child) {
            PermissionsPolicy *child_policy = document_permissions_policy_for_container(container, origin);

            container_policy = permissions_policy_serialize(child_policy);
            permissions_policy_free(child_policy);
            ancestor_origins = document_ancestor_origins_for_child(ctx, container, origin);
        } else {
            container_policy = reclaim_strdup(PERMISSIONS_POLICY_SERIALIZED_NO_CONTAINER);
            ancestor_origins = reclaim_strdup(DOCUMENT_ANCESTOR_ORIGINS_SERIALIZED_NONE);
        }
        /* HTML §15.3.2's container frame element margins, the fourth fact the container holds: the attributes
           are in this tree, so they are parsed here and the result crosses. */
        frame_owner = css_frame_owner_margins_serialize(is_child ? lxb_dom_interface_element(node_of(container))
                                                                 : NULL);
        CHECK(container_policy != NULL,
              "navigable: OOM stating §9.5's answer for this navigable's container to a peer instance");
        CHECK(ancestor_origins != NULL,
              "navigable: OOM stating §3.1.3's ancestor origins for this navigable to a peer instance");
        parent_id = remote_object_encode(ctx, is_child ? document_window_proxy(ctx) : JS_UNDEFINED);
        CHECK(parent_id != NULL, "navigable: OOM naming this navigable's §7.3.1.3 parent for a peer instance");
        /* §7.2.2.4's OPENER, in the same grammar: §7.3.1.7 creates an auxiliary navigable without `noopener`
           given this document's browsing context, and a child navigable has none. `N` is that grammar's
           null. */
        opener_id = remote_object_encode(ctx, (is_child || (feat && feat->noopener)) ? JS_NULL
                                                                                     : document_window_proxy(ctx));
        CHECK(opener_id != NULL, "navigable: OOM naming this navigable's §7.2.2.4 opener for a peer instance");
        /* The record's fields, in navigable_notice.h's order. No field contains a TAB, which
           engine_notice_build asserts, and each TOKEN's grammar guarantees it: an origin serialization (URL
           §3.2 "Host miscellaneous" forbids TAB in a host), HTML §7.1.4's tokens, RFC 8941 §3.3.3 strings,
           Referrer Policy §3's tokens, remote_object.c's identities, Permissions Policy §4.1's tokens, HTML
           §3.1.3's SPACE-joined list, §7.1.5's COMMA-joined flag names and solver/engine.h's lowercase marks.
           The creator's two CSP texts may hold one, so they are BASE64.
           The provenance is what the zone decides whether to spend the network on: a navigation's safety is
           its choice of address, so the zone needs to know whose path chose it. It is the same word the
           same-origin arm puts on its load job, taken from the same local. */
        /* HTML §7.3.1.7 "the rules for choosing a navigable": with `noopener` the new top-level traversable is
           created given a null opener, which §7.3.2.1 "Creating browsing contexts" builds in a new browsing
           context group; a child and an auxiliary navigable with an opener are in this document's group. The
           same fact decides whether the peer holds a WindowProxy for this document (below), and it crosses on
           the notice because the zone keys an instance on (group, origin). */
        const bool peer_in_creator_group = is_child || !(feat && feat->noopener);
        /* CSP §2.2's list, its enforce and its report policies as the creator's container holds them. */
        char *policy_b64 = nav_notice_base64(creator_policy.csp);
        char *policy_report_only_b64 = nav_notice_base64(creator_policy.csp_report_only);
        char clock[ENGINE_CLOCK_TOKEN_CAP];
        /* HTML §7.4.5 step 6's POST resource of the create's own navigate, for the zone's load of `addr`. */
        char *post_b64 = NULL;

        engine_notice_clock(clock);
        if (post) {
            post_b64 = lexbor_malloc(JS_Base64EncodedSize(post->body_len) + 1);
            CHECK(post_b64 != NULL, "navigable: OOM encoding a create's POST resource for the zone");
            post_b64[JS_Base64Encode(post_b64, JS_Base64EncodedSize(post->body_len) + 1, post->body,
                                     post->body_len)] = '\0';
        }
        /* Placed by navigable_notice.h's table, so no index here is written by hand; a field the table
           declares and this list omits is NULL, which engine_notice_build refuses. */
        const char *const fields[NAVIGABLE_CREATE_N] = {
            [NAVIGABLE_CREATE_CHILD] = world_doc_name(child),
            [NAVIGABLE_CREATE_CREATOR] = world_doc_name(document_doc(ctx)),
            [NAVIGABLE_CREATE_ADDRESS] = addr,
            [NAVIGABLE_CREATE_ORIGIN] = origin_serialized(origin),
            [NAVIGABLE_CREATE_TOP_LEVEL_URL] = tlu,
            [NAVIGABLE_CREATE_CSP_SELF_ORIGIN] = creator_policy.self_origin,
            [NAVIGABLE_CREATE_COEP] = embedder_policy_value_token(creator_policy.embedder.value),
            [NAVIGABLE_CREATE_COEP_ENDPOINT] = creator_policy.embedder.endpoint,
            [NAVIGABLE_CREATE_COEP_REPORT_ONLY] =
                embedder_policy_value_token(creator_policy.embedder.report_only_value),
            [NAVIGABLE_CREATE_COEP_REPORT_ONLY_ENDPOINT] = creator_policy.embedder.report_only_endpoint,
            [NAVIGABLE_CREATE_REFERRER_POLICY] = creator_policy.referrer_policy,
            [NAVIGABLE_CREATE_PARENT] = parent_id,
            [NAVIGABLE_CREATE_CONTAINER_POLICY] = container_policy,
            [NAVIGABLE_CREATE_ANCESTOR_ORIGINS] = ancestor_origins,
            [NAVIGABLE_CREATE_FRAME_OWNER] = frame_owner,
            [NAVIGABLE_CREATE_SANDBOX_FLAGS] = sandbox_flags,
            [NAVIGABLE_CREATE_PROVENANCE] = provenance,
            [NAVIGABLE_CREATE_GROUP] = peer_in_creator_group ? "creator" : "new",
            [NAVIGABLE_CREATE_DRIVEN] = driven,   /* read by the zone's `actor` row */
            [NAVIGABLE_CREATE_PINNED] = pinned,   /* read by the zone's `witness` row */
            [NAVIGABLE_CREATE_OPENER] = opener_id,
            [NAVIGABLE_CREATE_CLOCK] = clock,
            [NAVIGABLE_CREATE_METHOD] = post ? "POST" : "GET",
            [NAVIGABLE_CREATE_CONTENT_TYPE] = post ? post->content_type : "",
            [NAVIGABLE_CREATE_BODY] = post ? post_b64 : "-",
            [NAVIGABLE_CREATE_POLICY] = policy_b64,
            [NAVIGABLE_CREATE_POLICY_REPORT_ONLY] = policy_report_only_b64,
        };

        for (int i = 0; i < NAVIGABLE_CREATE_N; i++)
            DCHECK(navigable_create_encoding(i) == NAVIGABLE_NOTICE_TOKEN ||
                   (navigable_create_encoding(i) == NAVIGABLE_NOTICE_BASE64 &&
                    strspn(fields[i], NAV_NOTICE_BASE64_ALPHABET) == strlen(fields[i])),
                   "a create notice field the table declares BASE64 was composed as something other than RFC "
                   "4648 §4 base64 — the composer wrote the raw value where the table says readers decode it");
        op = engine_notice_build("navigable.create", fields, NAVIGABLE_CREATE_N);
        engine_host_notify(ctx, op);
        free(op);
        free(policy_b64);
        free(policy_report_only_b64);
        free(post_b64);
        free(parent_id);
        free(opener_id);
        free(container_policy);
        free(ancestor_origins);
        free(frame_owner);
        free(sandbox_flags);
        /* THROUGH THE ONE DOOR, so this navigable is the one a peer's answer resolves to. The child was just
           minted and nothing has named it yet, so this ask is the mint — but it is the ask that RECORDS it,
           and without the record `w.frames[0] === iframe.contentWindow` is false about the frame this line
           created the moment the peer answers an indexed read with the same navigable's identity. */
        proxy = window_proxy_for_document(ctx, child, origin, name,
                                          is_child ? document_window_proxy(ctx) : JS_UNDEFINED,
                                          (is_child || (feat && feat->noopener)) ? JS_NULL
                                                                                 : document_window_proxy(ctx));
        CHECK(!JS_IsException(proxy), "a navigable's WindowProxy could not be allocated");
        /* The peer that will host this navigable's document holds a WindowProxy for this one: its `parent`
           (§7.3.1.3) for a child, its `opener` (§7.2.2.1) for an auxiliary navigable without `noopener`. So this
           document may not run its timelines out before the peer reads it; the creator is the only party that
           knows this at the moment it becomes true, before any host round. The setter asserts the flag only
           rises. */
        if (peer_in_creator_group) engine_set_referenced(1);
    }
    /* §7.3.1.3's create-a-new-child-navigable: "Set element's content navigable to navigable." The ELEMENT's
       half of that link is the wrapper slot core/html/html_iframe.c writes when this returns; this is the
       NAVIGABLE's half, and it is written here — in the algorithm that was handed the element — for both arms,
       because a CROSS-ORIGIN child is presented by an element in THIS document exactly as a same-origin one is.
       Whose active document lives where is a fact about the child; which element presents it is a fact about
       this document, and the two are unrelated.
       AFTER THE MINT AND BEFORE ANYTHING CAN OBSERVE IT: the only code between the mint and this line is the
       group append and the load ENQUEUE, neither of which runs a program or reads through the navigable, so
       there is no moment at which a page sees a child navigable with no container. */
    if (is_child) window_proxy_set_container(ctx, proxy, container);
    JS_FreeCString(ctx, creator_tlu_s);
    JS_FreeValue(ctx, creator_tlu);
    free(addr);
    return proxy;
}

/* THE OTHER HALF OF §7.4's CREATE — the navigable an instance is ROOTED in, which the create above did not
 * make. See core/frame/navigable.h for why the parent is a parameter, why it crosses as an identity, and why
 * §7.1.4.2's step 2 is answerable here from the container the record carried. */
JSValue navigable_root(JSContext *ctx, uint32_t doc, const char *name, OpenerPolicyValue opener_policy,
                       const char *parent_navigable, SerializedPolicyContainer inherited,
                       const EmbedderPolicy *response_embedder, SandboxFlags creation_sandbox_flags)
{
    JSValue proxy;
    bool peer_parent;

    DCHECK(parent_navigable != NULL && *parent_navigable,
           "a navigable was rooted with no §7.3.1.3 PARENT field at all — a navigable either has a parent or is "
           "a top-level traversable, both are facts, and core/frame/remote_object.h spells the second `u`. An "
           "empty field is a host that stopped stating it, and the document would silently become a top-level "
           "page in the only instance that holds it");
    DCHECK(response_embedder != NULL,
           "a navigable was rooted with no §7.1.4 EMBEDDER POLICY for its own response — §7.1.7's create-a-"
           "policy-container-from-a-fetch-response obtains one for every response and §7.1.4's own initial value "
           "answers for a document that has none, so an absent one is a host that did not run the obtain rather "
           "than a response that carried nothing");
    /* The parent is stated, never resolved here: each timeline holds its own proxy for a peer's navigable, so each
       resolves it when it takes this navigable (navigable_root_take). */
    peer_parent = strcmp(parent_navigable, "u") != 0;
    if (peer_parent) {
        /* §7.1.4.2 steps 2-6. The container is asserted to EXIST rather than read through a "none", whose
           embedder policy answers `unsafe-none` — a value that makes step 4 return true, so a lost container
           would turn this check off with nothing to say so. */
        bool adheres;

        DCHECK(serialized_policy_container_exists(inherited),
               "a CHILD navigable was rooted with no §7.1.7 POLICY CONTAINER to inherit — §7.3.1.3's create "
               "clones its creator's onto the record that provisions this instance and asserts it is there, so "
               "a child that arrives without one lost the clone in transit. §7.1.4.2 step 2 would then read "
               "`unsafe-none` for a container document that may have opted into cross-origin isolation, and the "
               "check would pass for every response");
        adheres = embedder_policy_check_navigation_response(inherited.embedder,
                                                            serialized_embedder_policy_of(response_embedder));
        /* §7.1.4.2's steps QUEUE before they answer, so the call stands outside the assert and only its ANSWER
           is read below: a DCHECK's condition is compiled out in release, and a check performed inside one is a
           check the shipped build never runs. */
        DCHECK(adheres,
               "HTML §7.4.5 \"Populating a session history entry\" BLOCKS this document — §7.1.4.2's check a "
               "navigation response's adherence to its embedder policy returned false, because the CONTAINER "
               "DOCUMENT of this navigable (which lives in another instance) enforces a "
               "`Cross-Origin-Embedder-Policy` compatible with cross-origin isolation and this response opted "
               "into none. The navigable must get §7.5.7 \"Loading a document for inline content that doesn't "
               "have a DOM\"'s Document instead of the response's, marked unsalvageable with "
               "\"navigation-failure\" — the same error Document js_nav_load_step above still owes for a child "
               "navigable of this instance, and it is one value both sites take rather than two");
    }
    /* §7.1.5's determine the creation sandboxing flags reads an embedder element's sets for a nested navigable
       and the popup sandboxing flag set for a top-level one. A top-level root with flags is an auxiliary
       navigable whose creator, in another instance, ran §7.3.1.7's rules for choosing a navigable under the
       sandbox propagates to auxiliary browsing contexts flag; the host states that set from its record of the
       navigable (the trusted zone's lib/document-record.js), as it states a nested navigable's. */
    proxy = window_proxy_new_self(ctx, doc, name, opener_policy, JS_UNDEFINED, creation_sandbox_flags);
    if (peer_parent && !JS_IsException(proxy)) window_proxy_state_peer_parent(proxy, parent_navigable);
    return proxy;
}

void navigable_root_take(JSContext *ctx, JSValueConst proxy)
{
    const char *identity = window_proxy_peer_parent(proxy);
    uint32_t n = 0;
    JSValue len, parent;

    DCHECK(window_proxy_is(proxy) && JS_IsArray(g_peer_parented),
           "a navigable was taken that is no WindowProxy, or before navigable_init built the list");
    if (identity == NULL) return;
    /* The one door an arriving identity takes (core/frame/remote_object.h): this timeline's proxy for the peer's
       navigable when it holds one, minted in this timeline when it does not. */
    parent = remote_object_decode(ctx, identity);
    window_proxy_take_peer_parent(ctx, proxy, parent);
    JS_FreeValue(ctx, parent);
    len = JS_GetPropertyStr(ctx, g_peer_parented, "length");
    JS_ToUint32(ctx, &n, len);
    JS_FreeValue(ctx, len);
    nav_list_put(ctx, g_peer_parented, n, JS_DupValue(ctx, proxy));
}

/* THE OTHER LINK OF §7.3.1.3 FOR THAT SAME NAVIGABLE — its CONTAINER, which for the navigable an instance is
 * rooted in is an element in the CREATING instance's tree. See core/frame/navigable.h.
 *
 * THE TWO LINKS ARE ASSERTED AGAINST EACH OTHER HERE, and that is the whole reason this is a function of this
 * component rather than a straight write into the proxy. §7.3.1.3 defines a CHILD NAVIGABLE as one whose
 * parent is non-null, and §7.3.1.3's create is the only algorithm that makes one — it is handed an element and
 * links both. So "has a remote parent" and "has a container" are one fact said twice for a navigable rooted in
 * a peer, and a record where they disagree describes two different navigables. Neither direction is harmless:
 * a container with no parent is a top-level traversable presented by an element, and a remote parent with no
 * container is the §9.7 step 1 that grants a cross-origin child every feature its embedder holds. */
void navigable_root_container(JSContext *ctx, JSValueConst proxy, const char *container_policy)
{
    bool remote_parent = window_proxy_peer_parent(proxy) != NULL;

    (void)ctx;
    DCHECK(container_policy != NULL && *container_policy != '\0',
           "a navigable was rooted and then told NOTHING about its §7.3.1.3 CONTAINER — Permissions Policy "
           "§9.5's answer and \"there is no container\" are the two things this statement can make, and an "
           "empty field is a host that stopped making it rather than a navigable with no container");
    DCHECK(permissions_policy_serialized_has_container(container_policy) == remote_parent,
           "§7.3.1.3's two links contradict each other for the navigable this instance is rooted in — the "
           "section makes a CHILD NAVIGABLE one whose parent is non-null and its create links a container "
           "element in the same steps, so a navigable with a container in a peer instance has a parent there "
           "too and one without has neither. A container with no parent is a top-level traversable presented "
           "by an element; a remote parent with no container is §9.7 step 1 for a frame, which returns "
           "`Enabled` for every supported feature");
    /* "THERE IS NO CONTAINER" IS RECORDED BY RECORDING NOTHING, and that is not a hole a reader could fill:
       the navigable's own container slot is already JS_NULL, which is §7.3.1.3's answer and what §9.7 step 1
       reads. The branch is on what this statement SAYS rather than on which host made it, so there is no
       shape of caller it silently serves differently. */
    if (permissions_policy_serialized_has_container(container_policy))
        window_proxy_set_remote_container(proxy, container_policy);
}

/* AND HTML §3.1.3 "Ancestor origins"' INTERNAL ANCESTOR ORIGIN OBJECTS LIST FOR THAT SAME NAVIGABLE, composed
 * by the instance that holds its ancestors. See core/frame/navigable.h.
 *
 * THE PAIRING WITH §7.3.1.3's PARENT IS ASSERTED HERE FOR THE REASON THE CONTAINER'S IS, and it is the same
 * one link read through a different algorithm. §3.1.3's steps 2-3 return an EMPTY output exactly when there is
 * no container document, and §7.3.1.3 makes a navigable with a non-null parent a CHILD NAVIGABLE, which has
 * one. So "the parent is remote" and "the list is non-empty" are one fact said twice for a navigable rooted in
 * a peer, and a record where they disagree describes two navigables. Neither direction is harmless: ancestors
 * with no parent is a top-level traversable that reports a tree above it, and a remote parent with an empty
 * list is a cross-origin frame telling every `location.ancestorOrigins` read that it is the top of its own —
 * which is the answer an absent field would also give, and the whole reason this field exists.
 *
 * IT IS A SECOND STATEMENT RATHER THAN AN ARGUMENT TO THE ROOTING, on §7.3.1.3's own order: the section makes
 * the navigable and links it afterwards, and §7.3.2.1 runs §3.1.3's steps later still — when the DOCUMENT is
 * created, which is what they take. A host that skips it does not get an empty list; the install CRASHES,
 * naming this call. */
void navigable_root_ancestor_origins(JSContext *ctx, JSValueConst proxy, const char *ancestor_origins)
{
    bool remote_parent = window_proxy_peer_parent(proxy) != NULL;

    (void)ctx;
    DCHECK(ancestor_origins != NULL && *ancestor_origins != '\0',
           "a navigable was rooted and then told NOTHING about §3.1.3's ANCESTOR ORIGINS of its Document — the "
           "composed list and \"there are no ancestors\" are the two things this statement can make, and an "
           "empty field is a host that stopped making it rather than a document at the top of its tree");
    DCHECK(document_ancestor_origins_serialized_has_ancestors(ancestor_origins) == remote_parent,
           "§7.3.1.3's parent link and §3.1.3's ancestor list contradict each other for the navigable this "
           "instance is rooted in — the section makes a CHILD NAVIGABLE one whose parent is non-null, and "
           "§3.1.3's steps 2-3 return an empty list only for a Document with no container document, so a "
           "navigable whose parent is in a peer has ancestors there and one with no parent has none. "
           "Ancestors with no parent is a top-level traversable reporting a tree above it; a remote parent "
           "with no ancestors is a cross-origin frame reporting itself as that top");
    /* "THERE ARE NO ANCESTORS" IS RECORDED BY RECORDING NOTHING, and that is not a hole a reader could fill:
       core/dom/document.c reaches this slot only on the remote-parent arm, and a navigable with no parent
       takes §3.1.3's step 3 there without ever asking. The branch is on what this statement SAYS rather than
       on which host made it, so there is no shape of caller it silently serves differently. */
    if (document_ancestor_origins_serialized_has_ancestors(ancestor_origins))
        window_proxy_set_remote_ancestor_origins(proxy, ancestor_origins);
}

/* HTML §15.3.2's container frame element margins for the navigable this instance is rooted in. A navigable with
   no parent has no container, so it states no margins; one under a peer parent states what its container in
   that peer answered, an `object` or `embed` container included (no container frame element, both `-`). */
void navigable_root_frame_owner(JSContext *ctx, JSValueConst proxy, const char *frame_owner)
{
    bool remote_parent = window_proxy_peer_parent(proxy) != NULL;

    (void)ctx;
    DCHECK(frame_owner != NULL && css_frame_owner_margins_valid(frame_owner),
           "a navigable was rooted with container frame element margins outside "
           "css_frame_owner_margins_serialize's grammar — two comma-joined parts, each a digit run or `-`");
    DCHECK(remote_parent || strcmp(frame_owner, CSS_FRAME_OWNER_MARGINS_NONE) == 0,
           "a navigable with no peer parent was rooted with container frame element margins — §7.3.1.3 gives "
           "only a child navigable a container, and a container in this heap answers from its own element");
    if (remote_parent)
        window_proxy_set_remote_frame_owner(proxy, frame_owner);
}

/* See navigable.h.
   Named residual. Not covered: the opener is resolved here, once, so a document joined while timelines run shares the
   opener proxy the flowless lookup found. Next diff builds: the opener stated as an identity and resolved per
   timeline at navigable_root_take, as the parent is. Absence shows as: a joined auxiliary navigable whose `opener`
   is not the asking timeline's proxy for its opener. */
void navigable_root_opener(JSContext *ctx, JSValueConst proxy, const char *opener_navigable)
{
    JSValue opener;
    bool has_parent = window_proxy_peer_parent(proxy) != NULL;

    DCHECK(opener_navigable != NULL && *opener_navigable != '\0',
           "a navigable was rooted and told NOTHING about §7.2.2.4's OPENER — an identity and `N` are the two "
           "things this statement can make, and an empty field is a host that stopped making it");
    opener = remote_object_decode(ctx, opener_navigable);
    DCHECK(JS_IsNull(opener) || window_proxy_is(opener),
           "a navigable's OPENER decoded to something that is neither a navigable nor null — the creating "
           "instance writes remote_object_encode of its own WindowProxy or of null");
    DCHECK(!(has_parent && window_proxy_is(opener)),
           "a navigable was rooted with both a §7.3.1.3 PARENT and a §7.2.2.4 OPENER — a child navigable is "
           "created by §7.3.1.3's create, which gives it no opener, and an auxiliary one by §7.3.1.7 as a "
           "top-level traversable, so the two fields came off records describing different navigables");
    if (window_proxy_is(opener)) {
        window_proxy_set_opened_by_page(proxy);
        window_proxy_become_auxiliary(ctx, proxy, opener);
    }
    JS_FreeValue(ctx, opener);
}

/* HTML §7.3.1.7 "Navigable target names" — THE RULES FOR CHOOSING A NAVIGABLE, given `target`, this document's
 * node navigable and `noopener` — followed by the navigation the two callers both want. It is its own function
 * because it has TWO callers and they are not variants of each other: §7.2.2.1's window open steps reach it
 * after parsing a features string, and §4.6.3's FOLLOWING A HYPERLINK reaches it from an `<a>`'s activation
 * behaviour with `noopener` read off `rel` instead. The rules are ONE algorithm; a second copy in the hyperlink
 * path would be the second answer that is always subtly wrong.
 * `feat` carries what only §7.2.2.1 supplies (the popup decision) and what both supply (`noopener`).
 *
 * THE STEP ORDER IS THE ALGORITHM, AND IT WAS INVERTED HERE. This function opened by testing `noopener` and
 * skipping the whole choice when it was set — "a request that must not be able to script its opener cannot be
 * answered with a navigable the opener already holds, so it always CREATES", which sounds like a reason and is
 * not the spec's. `noopener` guards STEP 7 alone, the search by target name; steps 4-6 run before it and are
 * unconditional. So `open(url, "_self", "noopener")` must navigate THIS navigable — a page cannot be given a
 * handle it already has, so there is nothing for the flag to withhold — and it was opening a new window
 * instead, silently turning a same-window navigation into a popup. The same inversion swallowed `_parent` and
 * `_top`.
 *
 * AN EMPTY TARGET IS `_self` HERE, WHICH IS STEP 4 AND NOT A CALLER'S BUSINESS. §4.6.5 passed the literal
 * "_self" for a missing `target` attribute — a second copy of step 4 living in the caller — while this function
 * read an empty target as "create", which is neither caller's rule. §7.2.2.1's window open steps map "" to
 * "_blank" in their own step 5 BEFORE applying these rules, so `window.open(url, "")` still opens a window:
 * that mapping belongs to §7.2.2.1 and now lives there.
 *
 * AND WHAT FOLLOWED THE RULES HERE IS GONE, WHICH IS THE OTHER HALF OF THAT SAME SENTENCE. This function used
 * to END with `navigable_navigate(ctx, chosen, url ? url : "")` on the existing-navigable arm, under a comment
 * asserting the opposite of what the standard says — "an absent url is the empty string, which resolves
 * against the document's own address — so `open(\"\", \"_self\")` reloads". §7.2.2.1 step 16.1 navigates an
 * existing navigable ONLY "if urlRecord is not null", and its step 3 leaves urlRecord null exactly when url is
 * the empty string, so that call must NOT reload. §4.6.5 step 11 navigates unconditionally, so the same line
 * WAS right for the hyperlink caller — one tail serving two algorithms that disagree, which is why it could
 * not be right for both and why the fix is a split rather than a condition. See navigable.h's WindowType.
 *
 * §4.6.5 IS "FOLLOWING HYPERLINKS" AND THIS FILE CALLED IT §4.6.3 IN EVERY LINE OF THIS BLOCK. §4.6.3 is "API
 * for hyperlink elements" — a real section, about `href`/`protocol`/`host`, which is the citation failure
 * CLAUDE.md rates worse than none: it reads as authoritative and sends the reader to a clause that does not
 * say this. Only this block and the header's are corrected; a sweep of the file's other citations would be a
 * diff nobody can check. */
JSValue navigable_open_choose(JSContext *ctx, const char *target, const WindowFeatures *feat,
                              lxb_dom_node_t *source_element, WindowType *out_window_type)
{
    const char *name = target ? target : "";
    const bool noopener = feat && feat->noopener;
    JSValue chosen;

    DCHECK(out_window_type != NULL,
           "§7.3.1.7's rules for choosing a navigable were applied by a caller that does not read their SECOND "
           "return value. §7.2.2.1 step 12 takes both and branches its steps 15-17 on windowType; §4.6.5 step "
           "6 takes only the first and says so. A caller that reads neither is running one arm of a two-arm "
           "algorithm, which is what left `open(url, \"<existing name>\")` with no opener");
    /* §7.3.1.7 step 2: "Let windowType be `existing or none`." Written before anything can answer, so every
       path out of this function has stated it. */
    *out_window_type = WINDOW_TYPE_EXISTING_OR_NONE;

    /* THE ASSERT AT THE CONSUMER, and the question it closes is the one this algorithm structurally cannot ask:
       §7.3.1.7 takes ANY string, so a name carrying smuggled markup is legal here — for `window.open`, which is
       what §7.2.2.1 specifies and what the corpus asserts by name. It is NOT legal from an element: §4.2.3's
       get an element's target resets exactly this shape to "_blank" before the name ever reaches these rules,
       so an element-sourced name that still has it is a name that never went through the algorithm. That was
       the whole defect — `<a target>` read its attribute raw and this function had no way to tell, so a page
       could name a navigable after the tail of an HTML injection and every later `window.open("", "<name>")`
       from the injected document addressed it.
       IT IS ASSERTED HERE RATHER THAN AT EACH CALLER because a caller that would forget the algorithm is
       exactly a caller that would forget the check: this is where every navigation converges, so a route added
       later FIRES instead of silently widening the old wrong answer. The predicate is §4.2.3's own, exported by
       core/html/html_base_element.h, so the shape this crashes on and the shape that algorithm resets cannot
       drift apart. */
    DCHECK(source_element == NULL || !html_base_element_target_is_dangling(name, strlen(name)),
           "§7.3.1.7's rules for choosing a navigable were given an ELEMENT's target that still contains both "
           "an ASCII tab or newline and a U+003C (<) — §4.2.3's get an element's target resets that shape to "
           "\"_blank\", so this name reached here without it. Route the call site through "
           "html_base_element_get_target (core/html/html_base_element.h); honouring the name is a "
           "dangling-markup smuggling primitive that no browser reproduces");
    (void)source_element;

    /* Steps 4-6: the empty string and the three keywords that answer with a navigable that already exists. */
    chosen = navigable_choose_keyword(ctx, name);

    /* Step 7: "if name is not an ASCII case-insensitive match for `_blank` and noopener is false, then set
       chosen to the result of finding a navigable by target name". Both halves are conditions on the SEARCH. */
    if (JS_IsUndefined(chosen) && !target_name_is(name, "_blank") && !noopener)
        chosen = navigable_choose_name(ctx, name);
    /* STEPS 4-7 ANSWERED, so windowType stays step 2's `existing or none` and the navigable is handed back
       UNNAVIGATED — §7.2.2.1 step 16.1 and §4.6.5 step 11 are the callers' own steps and they disagree about
       the empty url, so neither may be performed here on the other's behalf. */
    if (window_proxy_is(chosen)) return chosen;
    JS_FreeValue(ctx, chosen);
    return JS_UNDEFINED;
}

/* Whether this user agent "has been configured to not show popups" (§7.3.1.7 step 8's first option). Chrome's
   default content setting blocks them, so the product does; a host may configure otherwise. */
static bool g_popup_blocker = true;

void navigable_set_popup_blocker(bool enabled)
{
    g_popup_blocker = enabled;
}

bool navigable_popup_blocker(void)
{
    return g_popup_blocker;
}

bool navigable_open_sandboxed(JSContext *ctx)
{
    return (document_active_sandbox_flags(ctx) & SANDBOX_AUXILIARY_NAVIGATION) != 0;
}

JSValue navigable_open_create(JSContext *ctx, const char *url, const char *target, const WindowFeatures *feat,
                              WindowType *out_window_type, bool *out_at_destination, const PostResource *post,
                              const char *referrer_policy)
{
    const char *name = target ? target : "";
    /* §7.3.1.7 step 8.3.4.1's `noopener`, which these rules set on their OWN copy of the features and never
       on the caller's — see the clause below for why the caller's variable must keep the page's value. */
    WindowFeatures coop_severed = { 0 };

    DCHECK(out_window_type != NULL && out_at_destination != NULL,
           "§7.3.1.7 step 8's create was asked by a caller that cannot read its windowType or learn whether the "
           "traversable it created still owes its navigate");
    /* Step 8's second option is the caller's to have asked: under the sandboxed auxiliary navigation browsing
       context flag no traversable is created and chosen stays null, and the third option's consumption of user
       activation must not run then. The zone refuses the same creation from its own record (navigable.open). */
    DCHECK(!navigable_open_sandboxed(ctx),
           "§7.3.1.7 step 8's third option was reached under the sandboxed auxiliary navigation browsing context "
           "flag, which its second option answers with null");
    *out_at_destination = false;
    /* Step 8: nothing answered, so a new top-level traversable is created. "Let targetName be the empty
       string. If name is not an ASCII case-insensitive match for `_blank`, then set targetName to name." —
       so every name that reached step 7 and found nothing NAMES the navigable it creates, `_foo` included,
       and only `_blank` creates an unnamed one. */
    /* §7.3.1.7 step 8.3.2: "Set windowType to `new and unrestricted`." */
    *out_window_type = WINDOW_TYPE_NEW_AND_UNRESTRICTED;
    /* HTML §7.3.1.7 "Navigable target names" STEP 8.3.4, verbatim: "If currentDocument's opener policy's value
       is `same-origin` or `same-origin-plus-COEP`, and currentDocument's origin is not same origin with
       currentDocument's relevant settings object's top-level origin:" — whose three sub-steps are 8.3.4.1 "Set
       noopener to true", 8.3.4.2 "Set name to `_blank`" and 8.3.4.3 "Set windowType to `new with no opener`".
       The section's own non-normative note says what they are FOR: "in the presence of an opener policy, nested
       documents that are cross-origin with their top-level browsing context's active document always set
       noopener to true."
       AN ABSENT `Cross-Origin-Opener-Policy` HEADER TAKES NEITHER ARM, which is §7.1.3's own default and not a
       shortcut here: an opener policy's value is `unsafe-none` initially, so a response that says nothing about
       COOP reaches the create below exactly as it did before this clause existed.
       THE HEADER'S BYTES ARE A SERVER'S AND NOTHING HERE ASSERTS ON THEM. `coop` is whatever §7.1.3.1's obtain
       parsed out of the response, so a token this engine does not recognise is `unsafe-none` and the clause does
       not fire — asserting on it would hand any site an abort switch. What IS asserted is the three assignments,
       which are this codebase's own. Neither origin is asserted either: §7.1.1's same origin already refuses a
       NULL operand at its own site (core/url/origin.c), and a second copy of that check here is a check whose
       two sides cannot disagree.
       EACH ASSIGNMENT GOES WHERE ITS OWN CONSUMER READS IT, and the three consumers are three different ones —
       which is why a diff that made one of them and not the others would be a partial step rather than a
       narrower one:
         8.3.4.3 is the rules' SECOND RETURN VALUE, which §7.2.2.1 "Opening and closing windows" step 17 ("if
           windowType is `new with no opener`, then return null") reads out of `out_window_type`. That step was
           built before this clause could produce the value, which is why it needs nothing here.
         8.3.4.2 is read by step 8.3.6 ("if name is not an ASCII case-insensitive match for `_blank`, then set
           targetName to name"), so assigning `_blank` is what leaves targetName at step 8.3.5's empty string —
           and the create below already maps `_blank` to a NULL name, which is an UNNAMED navigable.
         8.3.4.1 is read by step 8.3.7 ("if noopener is true, then set chosen to the result of creating a new
           top-level traversable given null, targetName, and currentNavigable") against step 8.3.8's otherwise
           arm, which passes currentNavigable's active browsing context instead. navigable_create spells that
           split as `feat->noopener`, so the flag travels in the features rather than as a second argument.
       AND 8.3.4.1 TRAVELS ON A LOCAL COPY, WHICH IS THE ONE THING THIS CLAUSE MUST NOT GET WRONG. §7.2.2.1 step
       12 passes `noopener` INTO these rules BY VALUE ("let targetNavigable and windowType be the result of
       applying the rules for choosing a navigable given target, sourceDocument's node navigable, and
       noopener"), and the rules hand back only `chosen` and `windowType` — so this assignment is local to THIS
       algorithm and the caller's own variable keeps what the page's features string gave it. §7.2.2.1's steps
       16.2 ("if noopener is false, then set targetNavigable's active browsing context's opener browsing
       context…") and 18 both read that caller variable, so writing through the caller's `feat` would re-link
       the opener this clause just severed AND change step 18's answer for a page that never asked for
       `noopener`. Copying is therefore the spec's own scoping rather than defensiveness about a const pointer.
       THIS BLOCK USED TO CRASH HERE, and it is worth saying what its crash got wrong rather than only that it
       is gone, because both halves of what it told the next reader to do were wrong and a reader who re-derives
       either will build them again.
       IT SAID ONLY THE POLICY HALF WAS TESTABLE FROM HERE, on the ground that
       `this agent is origin-keyed, so currentDocument's origin IS the agent's`, and guarded on the policy
       alone for that reason, over-reporting by exactly the same-origin-top case. The premise is true and the
       conclusion does not follow: an origin-keyed agent has ONE document origin, and §8.1.3.1
       "Environments"' top-level origin is a field of the ENVIRONMENT, which
       for a cross-origin child navigable is the TOP's origin and not this agent's. That is the whole population
       the clause is about, the two records genuinely differ there, and the second one was already being read in
       this file — navigable_create asks window_proxy_top_level_origin of this same proxy for §7.3.2.1's
       inheritance, which is the identical phrase ("embedder's relevant settings object's top-level origin").
       IT ALSO NAMED `realm_top_level_creation_url` AS THE TOP-LEVEL ORIGIN, and that accessor answers §8.1.3.1's
       other field — the top-level creation URL. A URL cannot answer whose origin a Document has, which
       window_proxy.c's own assert says in as many words, and building to the clause would have inverted this
       one in whichever direction the builder picked a source origin for: §7.3.2.1 gives an AUXILIARY navigable
       the top-level creation URL `about:blank`, so determine-the-origin over it with no source mints a fresh
       opaque origin that is same origin with nothing (the clause then fires for every popup opened from a
       popup), and with this agent as the source returns the agent's own origin (the clause then never fires at
       all). Neither is the field, and the field was one call away.
       RETIREMENT: the first record goes when a peer root's own mint asserts that the §8.1.3.1 top-level origin
       it was handed is NOT this agent's on its child arm — the one arm where the two records must differ, since
       a same-origin child shares this instance — because the distinction is then an exercised assertion instead
       of this paragraph. The second goes when a `DFAIL`'s next-diff clause has the mechanisms it names resolved
       against this tree by the audit that already reads these strings, so a clause naming an accessor that
       answers a different question is a finding rather than a sentence nothing compares. */
    {
        JSValueConst self_proxy = document_window_proxy(ctx);
        OpenerPolicyValue coop = window_proxy_opener_policy(self_proxy);

        if ((coop == OPENER_POLICY_SAME_ORIGIN || coop == OPENER_POLICY_SAME_ORIGIN_PLUS_COEP)
            && !origin_same(origin_agent(), window_proxy_top_level_origin(self_proxy))) {
            if (feat) coop_severed = *feat;   /* 8.3.4.1, on the rules' OWN copy — see above */
            coop_severed.noopener = true;
            feat = &coop_severed;
            name = "_blank";                              /* 8.3.4.2 */
            *out_window_type = WINDOW_TYPE_NEW_WITH_NO_OPENER;   /* 8.3.4.3 */
        }
    }
    /* THE THREE ASSIGNMENTS OF STEP 8.3.4 ARE ASSERTED TOGETHER, and the implication is ONE-DIRECTIONAL on
       purpose: a page may set `noopener` in its own features string and target `_blank` without this clause
       firing at all, so the converse is false and writing the biconditional would abort on
       `open(u, "_blank", "noopener")`. What cannot be true is the windowType without the other two — that is
       the partial step, and it is invisible at this site because the two halves leave through different
       arguments of the create below. */
    DCHECK(*out_window_type != WINDOW_TYPE_NEW_WITH_NO_OPENER
               || (feat != NULL && feat->noopener && target_name_is(name, "_blank")),
           "§7.3.1.7 step 8.3.4 set windowType to `new with no opener` and did not make its other two "
           "assignments: 8.3.4.1's noopener decides whether navigable_create gives the new traversable an "
           "OPENER at all (step 8.3.7 against 8.3.8) and 8.3.4.2's `_blank` is what leaves step 8.3.5's "
           "targetName empty, so a windowType alone hands §7.2.2.1 step 17 a null return over a popup that is "
           "still linked to this document and still carries its name");
    /* §7.1.5: an AUXILIARY navigable has NO EMBEDDER ELEMENT, so there is no iframe sandboxing flag set for
       it to inherit — its creation flags come from the popup sandboxing flag set, which navigable_create
       derives from this document's own active set through §7.3.1.7's propagate rule. */
    DCHECK(*name, "§7.3.1.7 step 4 answers the CURRENT navigable for an empty name, so nothing empty can reach "
                  "step 8 — an empty target arriving here would mint an unnamed window where the spec navigates "
                  "this one, which is how `<a target=\"\">` used to open a popup");
    /* §7.3.1.3's container is JS_NULL here and that is the whole difference between step 8's navigable and
       §4.8.5's. §7.3.1.7's rules for choosing a navigable are given a target NAME, never an element, so
       nothing presents the traversable they create and §7.2.2.4's `frameElement` is null in it for ever. */
    /* NO §7.4.2.2 `documentResource`: §7.2.2.1 "Opening and closing windows" step 15's navigate states none,
       and the string arm of that argument is §4.8.5's srcdoc alone — an auxiliary navigable has no element for
       one to come off. */
    /* Step 8's traversable is created holding its initial about:blank, and the caller's §7.2.2.1 step 15 or
       §4.6.5 step 11 navigates it. A noopener one is created in a new browsing context group (navigable_create
       states why), which is created at its destination and owes no navigate. */
    *out_at_destination = feat && feat->noopener;
    {
        JSValue chosen = navigable_create(ctx, *out_at_destination ? url : NULL,
                                          target_name_is(name, "_blank") ? NULL : name, false, feat, 0, JS_NULL,
                                          /*documentResource*/ NULL, *out_at_destination ? post : NULL,
                                          referrer_policy);

        /* Step 8's otherwise arm (an opener is linked): "If sandboxingFlagSet's sandboxed navigation browsing
           context flag is set, then set chosen's active browsing context's one permitted sandboxed navigator to
           currentNavigable's active browsing context." */
        if (!*out_at_destination && (document_active_sandbox_flags(ctx) & SANDBOX_NAVIGATION)) {
            DCHECK(window_proxy_is(chosen), "§7.3.1.7 step 8's opener arm creates its traversable with no url, so "
                                            "there is no address whose parse could fail");
            window_proxy_set_one_permitted_sandboxed_navigator(ctx, chosen, document_window_proxy(ctx));
        }
        return chosen;
    }
}

/* URL §4.1's "matches about:blank": scheme `about`, a path of the single string `blank`, empty username and
   password, null host; query and fragment are free. Over the serialization, where that is exactly `about:blank`
   followed by the end, a `?` or a `#`. `url` parses (window open step 4 asked first). */
static bool url_matches_about_blank(JSContext *ctx, const char *url)
{
    char *addr = NULL;
    const Origin *origin = NULL;
    bool js = false, ok = child_address(ctx, url, 0, &addr, &origin, &js);
    bool match;

    DCHECK(ok, "about:blank matching was asked of a URL §7.2.2.1 step 4 had not parsed");
    match = ok && strncmp(addr, "about:blank", 11) == 0 && (addr[11] == '\0' || addr[11] == '?' || addr[11] == '#');
    free(addr);
    return match;
}

/* HTML §7.2.2.1 "Opening and closing windows" — `window.open`'s WINDOW OPEN STEPS, AS A STEP MACHINE, and it is
 * one again for a reason that did not exist when the note here said the opposite. That note read "nothing to
 * ask and nothing to suspend for", which was true while the only thing `open()` did was mint a name: the step
 * that NAVIGATES fetches, and a fetch is a host-owed answer that suspends the asking flow. A plain C body
 * cannot suspend, so it can only reach a SYNCHRONOUS fetch — which is why navigable.h's DCHECK says the shipped
 * host, whose network is the trusted zone's, cannot navigate at all. The machine is what removes that sentence.
 * IT DOES NOT PARK YET. The fetch below is still the host's synchronous one; what changed is the substrate
 * under it, so making that fetch a host request is a change to child_document and to nothing here.
 * THE SECTION NUMBER WAS §7.4 IN EVERY LINE OF THIS BLOCK, AND §7.4 IS "Navigation and session history" — a
 * real section, about a different algorithm, which is the citation failure CLAUDE.md calls worse than none:
 * it reads as authoritative and sends the reader somewhere that does not say this. The steps below are
 * §7.2.2.1's; the choice they delegate is §7.3.1.7's. Only this block is corrected — the rest of this file's
 * §7.4 citations are a separate reading, and a sweep would be a diff nobody can check. */
/* Where this machine rests: §7.3.1.7 step 8, whose popup blocker asks §6.4.1's transient activation (a fork), and
   step 16.1's navigate event; the load is the load job's to suspend. Every entry re-derives the arguments, which the IDL layer has already converted. */
#define OPEN_STAGES(X) \
    X(OPEN_CHOOSE = IDL_STEP_FIRST, \
      "HTML §7.2.2.1 Opening and closing windows — the window open steps (the features, §7.3.1.7's rules for " \
      "choosing a navigable and their windowType, step 16's navigate-and-link-the-opener arm for an existing " \
      "navigable, and steps 17-19's three returns)") \
    X(OPEN_FIND_ACTIVATION, \
      "HTML §7.4.2.4 Preventing navigation's allowed by sandboxing to navigate, steps 3.2-3.3, for the navigable " \
      "§7.3.1.7 step 7 found by name — does the source snapshot params' has transient activation hold (§6.4.1)") \
    X(OPEN_ACTIVATION, \
      "HTML §7.3.1.7 Navigable target names step 8's first option — does currentNavigable's active window " \
      "have transient activation (§6.4.1), the popup blocker being enabled") \
    X(OPEN_NAVIGATE, \
      "HTML §7.2.2.1 step 16.1's navigate of the existing navigable, through §7.4.2.2's cross-document " \
      "navigate event")
enum { OPEN_STAGES(JS_STEP_STAGE_ENUM) };
static const char *const OPEN_STEPS[] = { OPEN_STAGES(JS_STEP_STAGE_LABEL) NULL };

typedef struct {
    JSValue result;   /* the chosen navigable's proxy (owned) */
    uint8_t noopener; /* §7.2.2.1 step 18 needs it after the navigable is made */
    uint8_t ua_phase; /* user_activation_transient_run's sub-sequence */
    NavigableNavigateWork nav;   /* step 16.1's navigate, held across the page's `navigate` listeners */
} OpenState;

static void open_visit(JSContext *ctx, void *st, JSStepVisit *v)
{
    v->val(ctx, &((OpenState *)st)->result);
    navigable_navigate_visit(ctx, &((OpenState *)st)->nav, v);
}

static int js_win_open_step(JSContext *ctx, JSStepHdr *hdr, void *st, int argc, JSValueConst *argv,
                            JSValue cb_result, JSValue *presult, JSValue **out_cb, int *out_argc)
{
    OpenState *s = st;
    const char *url, *target, *features;
    WindowFeatures feat;
    /* §7.3.1.7's SECOND return value, which steps 15, 16 and 17 all branch on — see navigable.h's WindowType
       for what reading only the first cost. */
    WindowType window_type;
    /* §7.2.2.1 step 3's urlRecord, as the only thing steps 15 and 16.1 ask about it. */
    bool url_is_null;
    /* Whether the traversable the rules created was created at its destination (a noopener one), so step 15's
       navigate is not owed. */
    bool at_destination = false;
    /* AND THE THIRD STATE OF THAT SAME RECORD, WHICH IS NOT EITHER OF ITS TWO — see the announcement below.
       `url_is_null` is step 3's fact and answers step 16.1's own condition; this one says the record was never
       COMPUTED. Two variables and not one, because steps 15.3 and 15.4 read them in OPPOSITE directions: "if
       urlRecord is null, then set urlRecord to a URL record representing about:blank" is TRUE of the empty
       string and FALSE of an address the run does not know, and a single flag would answer whichever of those
       two questions the next reader happened to ask. */
    bool url_is_unknown;
    /* §7.3.1.7 step 8's third option is taken: consume user activation and create a new top-level traversable. */
    bool create = false;

    /* Only step 16.1's navigate consumes a resumption's value: it is the answer of a `navigate` listener call. */
    if (hdr->stage != OPEN_NAVIGATE) {
        JS_FreeValue(ctx, cb_result);
        cb_result = JS_UNDEFINED;
    }
    DCHECK(hdr->stage == OPEN_CHOOSE || hdr->stage == OPEN_FIND_ACTIVATION || hdr->stage == OPEN_ACTIVATION ||
           hdr->stage == OPEN_NAVIGATE,
           "window.open resumed at a stage OPEN_STAGES does not name");
    if (hdr->stage == OPEN_CHOOSE) {
        s->result = JS_UNDEFINED;
        navigable_navigate_start(&s->nav);
    }
    /* §7.2.2.1 STEP 4's ENCODING-PARSE IS WHERE THE PAGE'S VALUE BECOMES A DESTINATION, so the question asked
       here is the one §7.2.4's `href` setter asks at its own step 2, and it is asked with the same two calls
       rather than with a second mechanism beside them. What it is NOT is a second detector: solver/solve.h
       states that the URL class has ONE context and therefore one written-down vector — "navigating executes
       the `javascript:` scheme and nothing else does" — so `window.open` is an ARRIVAL at that class and never
       a class of its own.
       IT IS A SINK FOR THE SAME REASON `location.href = x` IS, and the chain is three algorithms long with no
       branch in it that could decline: §7.2.2.1 steps 15.5 and 16.1 NAVIGATE to urlRecord; §7.4.2.2 "Beginning
       navigation" — "if url's scheme is `javascript`: QUEUE A GLOBAL TASK on the navigation and traversal task
       source given navigable's active window to NAVIGATE TO A javascript: URL … and return"; and §7.4.2.3.2
       "The javascript: URL special case" step 7 — "let newDocument be the result of EVALUATING A javascript:
       URL given targetNavigable, url, initiatorOrigin, and userInvolvement". So `window.open("javascript:W")`
       runs the program, and this member had no arrival at all.
       IT IS GATED ON STEP 4's OWN CONDITION AND ON NOTHING ELSE. "If url is not the empty string" is what makes
       the encoding-parse happen, so `window.open()` and `window.open("")` reach no destination and are not
       arrivals — counting them would raise solver/solve.h's `reached` for a step that does not run, which is
       the rung whose absence and whose zero read alike. An UNKNOWN url cannot answer that condition either way,
       and §Solver-half keeps the arm uncertainty leaves open, so it announces.
       THE ANNOUNCEMENT IS UNCONDITIONAL ON TAINT for the same reason §7.2.4's is: solver/solve.c's URL detector
       is BOTH the exploration-time recorder and the verification-time fire oracle, and a candidate run's value
       is a plain String by construction — declining to announce it would leave the oracle nothing to observe.
       Placed BEFORE the conversion below so the unknown is never asked for bytes it does not have. */
    url_is_unknown = argc > 0 && concolic_is(argv[0]) != 0;
    /* ASKING A CONCOLIC FOR A C STRING IS THE ToString THIS ENGINE HAS NO CONCOLIC SEMANTICS FOR — it hands
       back a plausible concrete address with the source identity and the domain taken off the triple, which is
       §Attacker-sources' "a source without its constraints yields PoCs that don't reproduce" performed on the
       destination itself. The unknown is carried as a FACT instead, and every step that reads it below states
       which of the two records it is asking about. */
    url    = (argc > 0 && !url_is_unknown) ? JS_ToCString(ctx, argv[0]) : NULL;
    /* §7.3.1.7's TARGET IS A NAVIGABLE NAME AND NOT A SINK, and it is exactly that difference that makes an
       unknown one a crash here rather than an announcement: there is no class for it to arrive at, and the
       rules for choosing a navigable compare the name for EQUALITY against every navigable in the group, which
       a stringified unknown answers with whatever bytes the ToString invented. */
    DCHECK(!(argc > 1 && concolic_is(argv[1])),
           "§7.2.2.1's window open steps were given unknown external input as the TARGET — step 13 hands it to "
           "§7.3.1.7's rules for choosing a navigable, whose steps 4-7 compare it for equality against the "
           "keywords and against every navigable's name, and converting it to bytes here decides all of those "
           "comparisons from a fabricated string. BUILD the name comparison over a concolic (solver/concolic.h "
           "carries the domain the equality would narrow) so `open(u, location.hash)` forks the arm that names "
           "an existing navigable and the arm that creates one, instead of picking one of them silently");
    /* §7.2.2.1 step 6 TOKENIZES the features, and step 15.1's check-if-a-popup-window-is-requested and step 9's
       noopener are both read out of the map that produces — so an unknown here decides whether the page gets a
       popup, and whether it gets an OPENER at all, from bytes nothing computed. */
    DCHECK(!(argc > 2 && concolic_is(argv[2])),
           "§7.2.2.1's window open steps were given unknown external input as the FEATURES string — step 6 "
           "tokenizes it and steps 9 and 15.1 read `noopener` and the popup decision straight out of that map, "
           "so stringifying it here answers both from a fabricated token list. BUILD the tokenization over a "
           "concolic (core/frame/window_features.h is where the map is made) so an unknown feature string "
           "forks the popup and the tab rather than choosing between them");
    target = argc > 1 ? JS_ToCString(ctx, argv[1]) : NULL;
    /* §3.6: an OPTIONAL argument given `undefined` is ABSENT. `open(url, name, undefined)` is how the
       corpus spells "no features", and stringifying it produced the literal "undefined" — one token,
       a non-empty map, and therefore a popup where the spec has a tab. */
    features = (argc > 2 && !JS_IsUndefined(argv[2])) ? JS_ToCString(ctx, argv[2]) : NULL;
    if (argc > 0 && !url_is_unknown && !url) return JS_STEP_ABRUPT;
    /* §7.2.2.1's THIRD ARGUMENT decides whether the new navigable is a POPUP — what §7.2.2.5's six BarProps
       answer from — and whether it gets an OPENER at all. */
    feat = window_features_parse(features);
    s->noopener = feat.noopener ? 1 : 0;
    /* §7.2.2.1's window open steps, STEP 5: "If target is the empty string, then set target to `_blank`." It
       belongs to THIS algorithm and not to §7.3.1.7's, whose own step 4 answers the CURRENT navigable for an
       empty name — which is what `<a target="">` gets and what `window.open(url, "")` must not. An omitted
       argument takes the same branch because the IDL's default for it IS "_blank"
       (open(optional USVString url = "", optional DOMString target = "_blank", …)), so the two spellings of
       "no target" reach one answer here rather than two further down. */
    /* NO SOURCE ELEMENT, and that is §7.2.2.1's own statement rather than a hole: the window open steps are
       reached from script, never from an element, so §4.2.3's get an element's target does not run and the
       target is NOT reset. `dangling-markup-window-name.html`'s first subtest is named for exactly that —
       "Dangling Markup in target is not reset when set by window.open". */
    /* §7.2.2.1 STEP 3: "Let urlRecord be null. If url is not the empty string: set urlRecord to the result of
       encoding-parsing a URL given url…". THE EMPTY STRING LEAVES IT NULL, and that is not bookkeeping — step
       16.1 navigates an existing navigable only "if urlRecord is not null", so `open("", "_self")` chooses this
       navigable and does NOTHING to it. The IDL default for an omitted `url` IS the empty string, so an absent
       argument takes the same branch. */
    url_is_null = !url_is_unknown && (url == NULL || *url == '\0');
    /* AND THE ARRIVAL ITSELF, at step 4's condition — see the block above the conversion. */
    if (argc > 0 && !url_is_null && hdr->stage == OPEN_CHOOSE) solve_url_sink(ctx, argv[0]);
    /* THE ONE THING THIS MEMBER MUST NOT HAND ON, asserted where it is handed on. §7.3.1.7's rules for choosing
       a navigable do not read the url at all, so an unknown destination changes nothing about WHICH navigable
       this call answers with — what it changes is that there is no address to navigate that navigable TO, and
       the create below must therefore be given none rather than bytes a ToString invented. */
    DCHECK(!url_is_unknown || url == NULL,
           "an unknown destination was converted to bytes on its way into §7.2.2.1 step 13's choose — the "
           "address the created navigable would then carry is a fabricated string with no source identity and "
           "no domain left on it");
    /* §7.2.2.1 step 4: "If urlRecord is failure, then throw a \"SyntaxError\" DOMException", asked before
       step 12 chooses or creates anything, so a bad URL opens no window. */
    if (!url_is_null && !url_is_unknown) {
        char *parsed = NULL;
        const Origin *parsed_origin = NULL;
        bool parsed_js = false;
        bool ok = child_address(ctx, url, 0, &parsed, &parsed_origin, &parsed_js);

        free(parsed);
        if (!ok) {
            if (features) JS_FreeCString(ctx, features);
            JS_FreeCString(ctx, url);
            if (target) JS_FreeCString(ctx, target);
            JS_ThrowDOMException(ctx, "SyntaxError", "the URL to open is not a URL");
            return JS_STEP_ABRUPT;
        }
    }
    /* §7.2.2.1: "Let referrerPolicy be the empty string. If noreferrer is true, then set noopener to true and
       set referrerPolicy to \"no-referrer\"." Both navigates of the window open steps take it. */
    /* §7.2.2.1 step 12, §7.3.1.7's rules: steps 2-7 at the first stage, and step 8's options at their own. */
    window_type = WINDOW_TYPE_EXISTING_OR_NONE;
    if (hdr->stage == OPEN_CHOOSE) {
        s->result = navigable_open_choose(ctx, (target && *target) ? target : "_blank", &feat, NULL, &window_type);
        /* §7.3.1.7 step 7 may "optionally continue" past a navigable it finds by name, and Chrome 155.0.8059.84
           does where §7.4.2.4 would refuse to navigate it: `open(u, "sib")` from `<iframe sandbox="allow-scripts
           allow-popups">` opens a new window named `sib` and leaves the sibling frame named `sib` alone. So a
           refused name falls to step 8, as a name nothing answers does. */
        if (window_proxy_is(s->result) && target && *target && !target_name_is(target, "_self") &&
            !target_name_is(target, "_parent") && !target_name_is(target, "_top") &&
            !target_name_is(target, "_blank")) {
            switch (navigation_sandboxing_allowed(ctx, s->result)) {
            case NAVIGATION_SANDBOXING_ALLOWED:
                break;
            case NAVIGATION_SANDBOXING_DISALLOWED:
                JS_FreeValue(ctx, s->result);
                s->result = JS_UNDEFINED;
                break;
            case NAVIGATION_SANDBOXING_ASK_ACTIVATION:
                STEP_GOTO(hdr->stage, OPEN_FIND_ACTIVATION, &s->ua_phase, NULL);
                break;
            }
        }
    }
    if (hdr->stage == OPEN_FIND_ACTIVATION) {
        bool activated = false;
        int rc = user_activation_transient_run(ctx, hdr, &s->ua_phase, &activated);

        if (rc) {
            if (features) JS_FreeCString(ctx, features);
            if (url) JS_FreeCString(ctx, url);
            if (target) JS_FreeCString(ctx, target);
            return rc;
        }
        if (!navigation_sandboxing_allowed_given_activation(ctx, activated)) {
            JS_FreeValue(ctx, s->result);
            s->result = JS_UNDEFINED;
        }
    }
    /* Step 8, entered where steps 4-7 answered nothing. Its third option creates. */
    if (hdr->stage == OPEN_CHOOSE || hdr->stage == OPEN_FIND_ACTIVATION) {
        if (JS_IsUndefined(s->result) && navigable_popup_blocker())
            STEP_GOTO(hdr->stage, OPEN_ACTIVATION, &s->ua_phase, NULL);
        else if (JS_IsUndefined(s->result) && navigable_open_sandboxed(ctx))
            s->result = JS_NULL;
        else if (JS_IsUndefined(s->result))
            create = true;
    }
    if (hdr->stage == OPEN_ACTIVATION) {
        bool activated = false;
        int rc = user_activation_transient_run(ctx, hdr, &s->ua_phase, &activated);

        if (rc) {
            if (features) JS_FreeCString(ctx, features);
            if (url) JS_FreeCString(ctx, url);
            if (target) JS_FreeCString(ctx, target);
            return rc;
        }
        /* Step 8's first option: no transient activation, and this user agent's popup blocker is enabled, as
           Chrome's is by default; its second: the sandboxed auxiliary navigation browsing context flag. Both
           leave chosen null, and neither consumes. */
        if ((!activated && navigable_popup_blocker()) || navigable_open_sandboxed(ctx)) s->result = JS_NULL;
        else create = true;
    }
    if (create) {
        user_activation_consume(ctx);   /* step 8's third option, before it creates */
        s->result = navigable_open_create(ctx, url, (target && *target) ? target : "_blank", &feat, &window_type,
                                          &at_destination, /*post*/ NULL, feat.noreferrer ? "no-referrer" : "");
    }
    if (features) JS_FreeCString(ctx, features);
    DCHECK(!JS_IsUndefined(s->result), "§7.3.1.7's rules answered no navigable and no null for a URL step 4 "
                                       "already parsed");
    /* "If targetNavigable is null, then return null" (step 13). */
    if (JS_IsNull(s->result)) {
        if (url) JS_FreeCString(ctx, url);
        if (target) JS_FreeCString(ctx, target);
        *presult = JS_NULL;
        s->result = JS_UNDEFINED;
        return JS_STEP_DONE;
    }
    /* §7.2.2.1 step 15's navigate, for a traversable created holding its initial about:blank. A null urlRecord
       becomes about:blank, and an about:blank one takes the URL and history update steps instead of a
       navigation, so neither navigates.
       Named residual: the URL and history update steps for `about:blank?query` are not covered. The next diff
       runs §7.4.4's steps on the created document's URL. Its absence shows as the popup's `location.href`
       reading `about:blank` after `open("about:blank?x")`. */
    if (window_type != WINDOW_TYPE_EXISTING_OR_NONE && !at_destination && !url_is_null && !url_is_unknown &&
        !url_matches_about_blank(ctx, url)) {
        JSValue r = navigable_navigate(ctx, s->result, url, /*documentResource*/ NULL, /*post*/ NULL,
                                       feat.noreferrer ? "no-referrer" : "", /*initialInsertion*/ false);
        JS_FreeValue(ctx, s->result);
        s->result = r;
    }
    /* §7.2.2.1 STEP 16 — the arm an EXISTING navigable takes, split from step 15's (above) by windowType. It has
       two steps step 15 has no counterpart for. */
    if (window_type == WINDOW_TYPE_EXISTING_OR_NONE) {
        /* STEP 16.1: "If urlRecord is not null, then navigate targetNavigable to urlRecord using
           sourceDocument…". The condition is step 3's, read off `url_is_null` above.
           AND THE SECOND CONDITION IS NOT STEP 16.1's — it is the difference between a step whose CONDITION is
           false and a step whose condition is TRUE and which this engine cannot perform, and writing them as
           one `if` is what would hide that. An unknown destination IS "not null", so the standard asks for a
           navigate here; what it cannot be given is an address, and navigating on a guess is worse than not
           navigating — it replaces the document this flow is exploring for a destination the run never
           computed, which is the same answer core/frame/location.c gives §7.2.4's three whole-URL algorithms.
           RESIDUAL — the code is right and NARROWER. NOT COVERED: the exploring flow never loads the document
           at an unknown address, so the chosen navigable keeps showing what it was showing and the same is
           true of the create arm above, which is handed no url and stays at §7.3.2.1's initial about:blank.
           THE NEXT DIFF BUILDS a navigation whose DESTINATION is concolic — the whole-URL half of the same
           capability core/frame/location.c's component-setter assert names by URL §4.4's url_parse_override —
           so §7.4 step 14's load job forks over the domain instead of being skipped. HOW ITS ABSENCE SHOWS:
           `var w = window.open(location.hash.slice(1))` leaves `w` at about:blank for ever, so a document
           reachable ONLY through `window.open(tainted)` contributes no @H endpoints from exploration and is
           seen only when an @S candidate run substitutes real bytes at the source. */
        /* Its navigate fires §7.4.2.2's navigate event when the navigable is this realm's own (`_self`, or
           `_top`/`_parent` naming it), so it is driven across the page's listeners: Chrome 155 fires it inside
           open(), with sourceElement null and userInitiated false, and open() returns the WindowProxy whether a
           listener canceled it or not. Step 15's navigate needs no event, since a created navigable holds its
           initial about:blank.
           Step 16.1 passes exceptionsEnabled true, so the standard throws §7.4.2.2 step 6's SecurityError where
           §7.4.2.4 refuses; Chrome 155.0.8059.84 throws nothing and open() answers null (`open(u, "_top")` and
           `open(u, "sib")` from `<iframe sandbox="allow-scripts allow-same-origin">`), so this navigates with
           exceptionsEnabled false and a refusal's null becomes open()'s answer. A name step 7 found is already
           one §7.4.2.4 allows (OPEN_FIND_ACTIVATION), so only a keyword's navigable is refused here. */
        if (!url_is_null && !url_is_unknown) {
            JSValue r = JS_UNDEFINED;

            if (hdr->stage != OPEN_NAVIGATE &&
                navigable_navigate_begin(ctx, &s->nav, s->result, url, /*documentResource*/ NULL, /*post*/ NULL,
                                         feat.noreferrer ? "no-referrer" : "", "auto",
                                         USER_NAVIGATION_INVOLVEMENT_NONE, /*source_element*/ JS_NULL,
                                         /*form_data_entry_list*/ JS_NULL, /*exceptionsEnabled*/ false, &r))
                STEP_GOTO(hdr->stage, OPEN_NAVIGATE, NULL);
            if (hdr->stage == OPEN_NAVIGATE) {
                int rc = navigable_navigate_run(ctx, hdr, &s->nav, cb_result, out_cb, out_argc, &r);

                if (rc != 0) {
                    if (url) JS_FreeCString(ctx, url);
                    if (target) JS_FreeCString(ctx, target);
                    return rc;
                }
            }
            JS_FreeValue(ctx, s->result);
            s->result = r;
        }
        /* STEP 16.2: "If noopener is false, then set targetNavigable's active browsing context's OPENER
           BROWSING CONTEXT to sourceDocument's browsing context." NOTHING PERFORMED THIS STEP, and nothing
           could: every opener this engine set was set at a create, so a navigable that already existed when
           `open()` named it was linked by no one. That is the whole of
           `embedded-opener-remove-frame.html :: opener of discarded nested browsing context` failing on its
           FIRST assert — `opener before removal expected object "[object Window]" but got null` — before the
           removal the file is named for ever happens.
           IT IS `sourceDocument`'s BROWSING CONTEXT, which is the navigable of the realm this member is running
           in, and that is document_window_proxy's answer rather than the chosen navigable's parent or top: a
           page can name a frame of any document it is familiar with, and what links back is always the one that
           CALLED open. */
        if (!s->noopener && !JS_IsNull(s->result) && !JS_IsUndefined(s->result))
            window_proxy_set_opener(ctx, s->result, document_window_proxy(ctx));
    }
    if (url) JS_FreeCString(ctx, url);
    /* §7.2.2.1 STEPS 17 AND 18 — TWO STEPS AND NOT ONE STEP'S TWO SENTENCES, which is what this block called
       them, and the second of them has a clause this member did not read. The window open steps run to
       NINETEEN: 17 and 18 are the two returns of null and 19 is "return targetNavigable's active WindowProxy",
       which is the fallthrough below.
       IT READS `target` AS THE PAGE WROTE IT, which is why the argument is still alive here: step 5's map of
       "" to "_blank" is applied at the CALL to the rules above and not to this variable, so an empty target is
       correctly not one of the three keywords.
       STEP 17: "If windowType is `new with no opener`, then return null." STEP 18: "If noopener is true and
       target is not an ASCII case-insensitive match for `_self`, `_parent`, or `_top`, then return null."
       THE EXCLUSION IS THE POINT. `open(url, "_self", "noopener")` navigates THIS navigable — navigable_open's
       own comment argues that at length — and a page cannot be denied a handle it already holds, so there is
       nothing for the flag to withhold and the step says so by listing the three keywords. This member nulled
       the result whenever `noopener` was set, so exactly those three calls answered null while doing the
       navigation, which is the same inversion the rules for choosing a navigable had already been repaired of
       one level down: the flag guards ONE thing, and it is not this one.
       `target` HERE IS THE ARGUMENT AS THE PAGE WROTE IT, before step 5's map of "" to "_blank" — an empty
       target is not one of the three keywords, so `open(url, "", "noopener")` returns null, and it is a new
       window rather than this one. */
    {
        const char *t = target ? target : "";

        if (window_type == WINDOW_TYPE_NEW_WITH_NO_OPENER ||
            (s->noopener && !target_name_is(t, "_self") && !target_name_is(t, "_parent")
                         && !target_name_is(t, "_top"))) {
            JS_FreeValue(ctx, s->result);
            s->result = JS_NULL;
        }
    }
    if (target) JS_FreeCString(ctx, target);
    *presult = s->result;
    s->result = JS_UNDEFINED;
    return JS_STEP_DONE;
}

static const IdlStepDecl OPEN_DECL = { js_win_open_step, sizeof(OpenState), open_visit, NULL,
                                      "HTML §7.2.2.1 open(url, target, features)", OPEN_STEPS };

static int g_id_open;

/* §7.2.2.1's IDL: open(optional USVString url = "", optional DOMString target = "_blank",
   optional [LegacyNullToEmptyString] DOMString features = "") -> WindowProxy?
   DECLARED ONCE PER AGENT — a member has one pool entry, and every realm's global installs that same one. */
void navigable_init(JSContext *ctx)
{
    static const IdlArgType OPEN_ARGS[3] = { IDL_USVSTRING, IDL_DOMSTRING, IDL_DOMSTRING };

    g_id_open = idl_method_id_step(ctx, OPEN_ARGS, 3, NULL, 0, &OPEN_DECL, 0);
    idl_optional_from(0);
    {
        static const IdlArgType FIVE_ANY[5] = { IDL_ANY, IDL_ANY, IDL_ANY, IDL_ANY, IDL_ANY };

        g_navigate_door_id = idl_method_id_step(ctx, FIVE_ANY, 5, NULL, 0, &NAV_DOOR_DECL, 0);
    }
    /* The document-load job, registered with the agent rather than at the first load a flow enqueues. */
    g_nav_load_stepid = JS_RegisterStepDef(JS_GetRuntime(ctx), &js_nav_load_def);
    CHECK(g_nav_load_stepid >= 0, "the document-load job could not be registered with this runtime");
    navigable_provision_declare(ctx);   /* the delivery a cross-agent load's commit waits on */
    document_abort_init_agent(ctx);   /* §7.5.11's descendant task, which step 24.3's abort queues */
    /* THE BROWSING CONTEXT GROUP'S LIST, built at INIT so it belongs to the pre-boot BASELINE: a flow that
       opens a window writes into it, and the COW delta captures that write for that flow alone. An array
       allocated lazily inside a flow would be that flow's own object and no sibling would ever see it. */
    if (JS_IsUndefined(g_group)) {
        g_group = JS_NewArray(ctx);
        CHECK(!JS_IsException(g_group), "the browsing context group's list could not be allocated");
    }
    if (JS_IsUndefined(g_peer_parented)) {
        g_peer_parented = JS_NewArray(ctx);
        CHECK(!JS_IsException(g_peer_parented), "the peer-parented roots' list could not be allocated");
    }
}

void navigable_install(JSContext *ctx, JSValueConst global, const char *origin)
{
    /* THE ORIGIN IS THE AGENT'S, NOT THE DOCUMENT'S — one record, held by core/url/origin.c, and this is where
       the host's per-document statement is CHECKED against it rather than kept as a second answer. An agent is
       origin-keyed, so every document installed into this instance has the same principal and a second install
       is a second DOCUMENT; a DIFFERENT origin arriving here would be two principals behind one instance, which
       SECURITY.md forbids and which would make an about:blank child inherit the wrong one.
       IT IS A SERIALIZATION COMPARISON, and that is sound in exactly this direction: a host that states a tuple
       origin states these bytes, and a host that states "null" is stating an opaque origin whose identity this
       agent MINTED at adopt — so the check that matters (two different TUPLE origins in one agent) is the one
       it can make, and the opaque case cannot arise because a second opaque document is a second instance. */
    DCHECK(origin != NULL && !strcmp(origin_serialized(origin_agent()), origin),
           "a second document was installed into this agent with a DIFFERENT origin — an agent is origin-keyed, "
           "so a cross-origin document is a second INSTANCE and never a second realm in this one");
    /* HOW A REALM'S DEATH REACHES THIS AGENT. Declared here because this is where a realm of this agent is
       first known, and declared for the RUNTIME because that is what a realm belongs to — the same declaration
       from a second document is the same function and quickjs says so. It outlives navigable_free on purpose:
       a realm still reachable when the agent's own state goes is torn down after it, and its Document must go
       with it or it is a leak the gc_obj_list walk reports with nothing to explain it. */
    JS_SetContextTeardownHook(JS_GetRuntime(ctx), navigable_realm_teardown);
    idl_install_method(ctx, global, "open", g_id_open);
}

void navigable_free(JSContext *ctx)
{
    /* THE GROUP'S LIST. It holds a reference to every top-level traversable's proxy, and a proxy keeps its
       Window — so releasing it here is releasing the last thing this component holds ON a navigable, which is
       what lets the realms behind those proxies become collectable. */
    JS_FreeValue(ctx, g_group);
    g_group = JS_UNDEFINED;
    JS_FreeValue(ctx, g_peer_parented);
    g_peer_parented = JS_UNDEFINED;
    /* THE LIST GOES, THE REALMS DO NOT. Every entry is BORROWED (navigable_realm hands ownership to the
       navigable), so there is nothing here to release and nothing here to free them with: a realm still
       reachable at this point outlives this agent's own state and is torn down by whoever holds it, releasing
       its Document through the teardown hook — which is deliberately left declared for exactly that. */
    RealmList_free(&g_realms);
    g_realms_n = 0;
    /* AND THE CENSUS GOES WITH THE LIST, because it is a census of ONE AGENT and not of the process: a second
       agent built in this runtime starts having made none, and totals carried over from the first would make
       every reading of them (the OOM CHECK's, the result document's, the fixture's) a sum over two agents that
       is presented as one agent's working set. A reader that needs these numbers must take them before this
       call — test_forced.c's probes run above it for exactly that reason. */
    g_realms_made = g_realms_peak = 0;
    g_realm_builder = NULL;
    g_nav_load_stepid = -1;   /* an index into this runtime's step table, which goes with it */
    navigable_provision_forget();
    document_abort_agent_free();
}
