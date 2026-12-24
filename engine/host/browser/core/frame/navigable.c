/* HTML §7.4 — see navigable.h. */
#include <stdio.h>
#include <stdlib.h>
#include <stdbool.h>
#include <string.h>

#include "check.h"
#include "quickjs.h"
#include "core/frame/navigation_url.h"
#include "core/frame/navigable.h"
#include "core/frame/navigable_notice.h"
#include "core/frame/navigable_provision.h"
#include "core/frame/javascript_url.h"
#include "core/frame/document_abort.h"
#include "core/frame/window_proxy.h"
#include "core/frame/policy_container.h"
#include "core/frame/sandboxing.h"
#include "core/scripting.h"
#include "core/frame/window_features.h"
#include "core/frame/opener_policy.h"
#include "core/frame/embedder_policy.h"
#include "core/frame/browsing_context_group.h"
#include "core/frame/remote_object.h"
#include "core/frame/secure_context.h"
#include "core/frame/session_history.h"
#include "core/fetch/data_url.h"
#include "core/fetch/headers.h"
#include "core/html/parse_url.h"
#include "core/dom/document.h"
#include "core/dom/unknown_markup.h"
#include "core/html/fragment_parser.h"   /* an unknown markup's bytes */
#include "solver/dom_cow.h"
#include "core/dom/node.h"
#include "core/dom/element.h"
#include "core/css/css_presentational_hints.h"   /* HTML §15.3.2's container frame element margins, which cross
                                                    to a peer */
#include "core/html/html_base_element.h"
#include "core/html/html_iframe.h"
#include "core/html/html_parse.h"
#include "core/html/html_script.h"
#include "core/html/user_activation.h"
#include "core/timing/navigation_timing.h"
#include "core/frame/ancestor_throttle.h"
#include "core/frame/navigation_request.h"
#include "core/frame/navigation_sandboxing.h"
#include "core/loader/document_load_decode.h"
#include "core/loader/http_refresh.h"
#include "core/loader/document_load_type.h"
#include "core/loader/document_load.h"
#include "core/loader/document_parse_task.h"
#include "core/loader/cookie_jar.h"
#include "core/storage/storage_shed.h"
#include "quickjs-step.h"
#include "core/url/url.h"
#include "core/encoding/encoding.h"
#include "core/fetch/fetch.h"
#include "core/idl_args.h"
#include "core/realm.h"
#include "solver/engine.h"
#include "solver/flow.h"
#include "solver/world.h"
#include "solver/paged.h"
#include "solver/endpoint.h"
#include "solver/route_seed.h"   /* a page the run navigated to is one of the application's */
#include "solver/solve.h"
#include "solver/concolic.h"
#include "core/dom/node_interface.h"
#include <lexbor/core/base.h>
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

/* The child realms this agent has live, each borrowed. A realm is held by its own function objects, which are
   reachable from the Window its navigable's WindowProxy holds, so it lives as long as the navigable is
   reachable and is then a cycle for the collector. The agent must not hold a reference, which would root the
   WindowProxy whose collection says that the navigable is gone. The list only counts realms and answers, at
   teardown, whether one is this component's.

   A realm's teardown arrives through JS_SetContextTeardownHook, because the collector usually drops the last
   reference. A host record that holds counted references of its realm must be marked through
   JS_SetContextMarkHook, as core/dom/document.c's is, or its realm is never collected.

   A removed frame's realm can nevertheless survive a collection. navigable.h, at navigable_realm_ref_sites,
   says what is known of its holder, and realm_reclaim_probe.html shows it. */
PAGED_DEFINE(RealmList, JSContext *)
/* A registry read only by the session and the collector (solver/realm_holders.c, solver/result.c's census, and
   test_forced.c's childRealmCount): no page-reachable member enumerates it, and each realm is its builder's
   (realm_building_world). */
STATIC_REGISTRY static RealmList g_realms = { PAGED_INIT(JSContext *, reclaim_calloc) };   /* [0, g_realms_n) */
STATIC_REGISTRY static int       g_realms_n;
/* How many child realms were ever recorded, and the most live at once. The live count alone cannot tell a run that
   built none from one that built many and reclaimed them all; `made` above `peak` says at least one was reclaimed.
   Not asserted, because a parked arm's delta may rightly hold a child's Window. Whether the release ran is counted
   where it is performed (window_proxy_destroy_releases). Published only, and no code branches on them. */
STATIC_INSTRUMENT static int g_realms_made, g_realms_peak;

void navigable_set_realm_builder(RealmBuilder b) { g_realm_builder = b; }

int navigable_realm_count(void) { return g_realms_n; }
JSContext *navigable_realm_at(int i) {
    DCHECKF(i >= 0 && i < g_realms_n, "child realm %d was asked of a list of %d", i, g_realms_n);
    return *RealmList_at(&g_realms, (size_t)i);
}
int navigable_realm_made(void)  { return g_realms_made; }
int navigable_realm_peak(void)  { return g_realms_peak; }

/* See navigable.h. */
void navigable_realm_refs(int *live, int *min, int *max, long *total)
{
    int i, lo = -1, hi = -1;
    long sum = 0;

    for (i = 0; i < g_realms_n; i++) {
        int n = JS_ContextRefCount(*RealmList_at(&g_realms, (size_t)i));
        /* The list holds no reference, and the teardown that removes a realm runs only when its count is zero,
           so a realm still listed cannot be at zero. */
        DCHECK(n > 0,
               "a live child realm reports no references at all — this list holds a raw pointer and takes no "
               "reference of its own, so a realm leaves it only through the teardown the collector runs once "
               "the count has reached zero. A zero here is a realm freed while this census still names it, "
               "and the read above has already happened");
        if (lo < 0 || n < lo) lo = n;
        if (n > hi) hi = n;
        sum += n;
    }
    /* -1 for a run with no child realm: a 0 would read as a realm nobody holds. */
    if (live)  *live  = g_realms_n;
    if (min)   *min   = lo;
    if (max)   *max   = hi;
    if (total) *total = sum;
    DCHECK(g_realms_n > 0 || (lo == -1 && hi == -1 && sum == 0),
           "an empty child-realm census reported a refcount anyway — the loop above cannot have run, so a "
           "min, max or total that is not the empty-set answer came from somewhere other than this walk");
}

/* How many of this realm's references one origin took; 0 for an origin it never reached. */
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

/* See navigable.h. */
int navigable_realm_ref_sites(NavigableRealmRefSite *out, int cap, long *released)
{
    int i, j, k, n = 0;
    long gross = 0, rel = 0, live_sum = 0;

    DCHECK(out != NULL && cap > 0,
           "the per-origin realm census was given nowhere to write — every row it produces is a fact about a "
           "live realm at this instant, so a call with no room is a reading nobody can receive");
    if (released) *released = 0;
    if (g_realms_n == 0) return 0;
    /* A build that does not count references says so with -1, because no rows would mean that nobody holds a realm. */
    if (JS_ContextRefSiteCount(*RealmList_at(&g_realms, 0)) < 0) {
        if (released) *released = -1;
        return -1;
    }

    /* Pass one: the union of the origins, and their gross takes. Matched by pointer, then by strcmp for a
       duplicated literal. */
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
                /* -1 until pass two, because pass one has not reached every realm. */
                out[n].min   = -1;
                out[n].max   = -1;
                n++;
            }
            out[k].total += taken;
        }
    }

    /* Pass two: each origin's spread over every live realm, a realm that never reached the origin answering 0. */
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

    /* The parts against the total: a realm's count is one plus its takes less its releases. */
    DCHECK(live_sum == (long)g_realms_n + gross - rel,
           "the per-origin realm breakdown does not add up to the reference total beside it — a live realm's "
           "count is one (its birth) plus every reference taken minus every one given back, so the sum over "
           "the live realms is their number plus the gross takes minus the releases. A disagreement here "
           "means a reference was taken or released through a spelling the engine's attribution never saw, "
           "and the rows this call is about to publish are parts of a different total");
    if (released) *released = rel;
    return n;
}

/* quickjs's realm-teardown hook, the one moment a Document can be released: document_free drops the realm's
   Document, Window, WindowProxy and trees. It is called for every realm, and one that is not listed is the
   root's or another component's. */
static void navigable_realm_teardown(JSRuntime *rt, JSContext *cctx)
{
    int i;

    (void)rt;
    /* The list first, because the asserts below read the record document_free releases. */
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
        /* Asserted at both sites that change the live count, this one and nav_create, so that each reports its
           own line. */
        DCHECK(g_realms_made > 0 && g_realms_peak >= g_realms_n,
               "a child realm reached its teardown while this component's own census disagreed that it had "
               "ever been recorded — `made` is monotone and `peak` is the high-water of the live count, so a "
               "member leaving a list with a zero `made`, or with a `peak` below the live count it is about "
               "to lower, means nav_create recorded a realm into the list without counting it. Every "
               "reader of these three numbers (this file's OOM CHECK, the result document's `_heap`, the "
               "fixture row that asks whether reclamation ever ran) is then reporting a register that is not "
               "being kept");
        /* The other half of window_proxy_set_destroyed's pairing (HTML §7.5.10 step 7): no WindowProxy may
           still name this realm having given back the Window that kept it alive, or the next read through that
           navigable uses freed memory. It is neither "the proxy no longer names this realm" nor
           window_proxy_destroyed (window_proxy.h). */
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


/* The child's address and origin, from one parse. The origin is HTML §7.3.2.1's determine the origin:
   about:blank takes the creator's origin record, so an opaque origin's child stays same origin with it, and any
   other URL takes URL §4.7's. A relative reference is resolved here, against the document that wrote it.
   Returns false when it does not parse. `*out_url` is owned and `*out_origin` borrowed.

   `sandbox_flags` is the flag set of the document being created, never the creator's. */

/* `*out_javascript` answers §7.4.2.2's scheme branch, and `*out_origin` is then NULL, since a `javascript:` URL
   never reaches determine the origin. Each caller serves that arm or asserts it away. Given an origin, the URL
   would be opaque and the create would provision a second instance for something that is no document. It is
   asked of the serialized parse, because the raw attribute may have leading spaces or another case. */
static bool child_address(JSContext *ctx, const char *url, SandboxFlags sandbox_flags, char **out_url,
                          const Origin **out_origin, bool *out_javascript)
{
    UrlRecord base, rec;
    const char *base_url;
    bool have_base, ok = false;

    *out_javascript = false;
    /* First, because about:blank needs no base and a host with no document has none. */
    if (!url || !*url || !strcmp(url, "about:blank")) {
        *out_url = strdup("about:blank");
        CHECK(*out_url != NULL, "navigable: OOM naming an about:blank child");
        /* Determine the origin step 4 with a source origin, or step 1's fresh opaque origin under the sandbox flag. */
        *out_origin = (sandbox_flags & SANDBOX_ORIGIN) ? origin_determine(NULL, true, NULL) : origin_agent();
        return true;
    }
    base_url = document_base_url(ctx);
    url_record_init(&base);
    have_base = base_url && url_parse(&base, base_url, strlen(base_url), NULL);
    url_record_init(&rec);
    if (url_parse_in_encoding(&rec, url, strlen(url), have_base ? &base : NULL, document_encoding(ctx))) {
        *out_url = url_serialize(&rec, false);
        ok = *out_url != NULL;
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
   the page's own unforked code's is `derived`. `about:` and `data:` destinations fetch nothing (js_nav_load_step
   asks the same scheme test) and are not addresses. The method is GET because no caller has a POST arm: a form's entity-body
   submission records its own request (core/html/html_form.c's submit_navigate_http) and never reaches §7.4.2.2.
   `computed` is the address as the unknown it was derived from, or undefined. */
static void navigable_record_destination(JSContext *ctx, const char *addr, JSValueConst computed,
                                         const PostResource *post, int prov, int driven)
{
    JSValue v;

    DCHECK(addr != NULL && strncmp(addr, "javascript:", sizeof "javascript:" - 1) != 0,
           "a navigation's destination reached the @H surface as a `javascript:` URL or as nothing — both "
           "callers serve §7.4.2.2's scheme arm (or assert it unreachable) before recording, and that arm "
           "fetches no address");
    if (strncmp(addr, "about:", 6) == 0 || strncmp(addr, "data:", 5) == 0) return;
    v = concolic_is(computed) ? JS_DupValue(ctx, computed) : JS_NewString(ctx, addr);
    CHECK(!JS_IsException(v), "navigable: OOM recording a navigation's destination on the @H surface");
    if (post) {
        /* §7.4.5 step 6's request: method `POST`, the resource's body, and its content-type in the header list. */
        EndpointHeader ct = { "Content-Type", post->content_type, NULL };
        EndpointBody body = endpoint_body(post->content_type, (const char *)post->body, post->body_len, EPB_SENT);

        endpoint_record(ctx, "POST", v, &ct, 1, &body, prov, driven, EPD_NAVIGATION, FETCH_CREDENTIALS_UNPLACED);
    } else {
        endpoint_record(ctx, "GET", v, NULL, 0, NULL, prov, driven, EPD_NAVIGATION, FETCH_CREDENTIALS_UNPLACED);
    }
    JS_FreeValue(ctx, v);
}

/* Whether the child lives in this instance: its origin is HTML §7.1.1's same origin with this agent's. Two
   opaque origins are two instances, and one opaque origin held by two Documents is one agent. */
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

/* The response a navigation's address names by itself, for a Document another agent hosts: a notice's STATED fields
   (navigable_notice.h). Both texts are owned base64, empty where there is none; `about_base` is borrowed. */
typedef struct {
    char       *type_b64;
    char       *body_b64;
    const char *about_base;
} NavStatedResponse;

static char *nav_base64_bytes(const void *bytes, size_t n)
{
    char *out = lexbor_malloc(JS_Base64EncodedSize(n) + 1);

    CHECK(out != NULL, "navigable: OOM encoding a stated response for the zone");
    out[JS_Base64Encode(out, JS_Base64EncodedSize(n) + 1, bytes, n)] = '\0';
    return out;
}

/* The one for `addr`: `srcdoc` (NULL for none) with its about base URL, or a `data:` URL's response. */
static void nav_stated_response(const char *addr, const char *srcdoc, const char *about_base, NavStatedResponse *out)
{
    static const char SRCDOC_TYPE[] = "text/html;charset=utf-8";
    bool srcdoc_doc = srcdoc != NULL;

    DCHECK(!srcdoc_doc || (about_base != NULL && *about_base && !strcmp(addr, "about:srcdoc")),
           "a srcdoc resource was stated to a peer without the about base URL its Document needs");
    out->about_base = srcdoc_doc ? about_base : "-";
    if (srcdoc_doc) {
        out->type_b64 = nav_base64_bytes(SRCDOC_TYPE, sizeof SRCDOC_TYPE - 1);
        out->body_b64 = nav_base64_bytes(srcdoc, strlen(srcdoc));
        return;
    }
    if (!strncmp(addr, "data:", 5)) {
        UrlRecord rec;
        DataUrlStruct ds;
        bool ok;

        url_record_init(&rec);
        ok = url_parse(&rec, addr, strlen(addr), NULL);
        DCHECK(ok, "a navigation's serialized data: destination does not parse");
        if (ok && data_url_process(&rec, &ds)) {
            char *type = mime_type_serialize(&ds.mime);

            CHECK(type != NULL, "navigable: OOM serializing a data: URL's MIME type");
            out->type_b64 = nav_base64_bytes(type, strlen(type));
            out->body_b64 = nav_base64_bytes(ds.body ? ds.body : "", ds.body_len);
            free(type);
            data_url_struct_free(&ds);
            url_record_free(&rec);
            return;
        }
        if (ok) data_url_struct_free(&ds);
        url_record_free(&rec);
    }
    out->type_b64 = nav_base64_bytes("", 0);
    out->body_b64 = nav_base64_bytes("", 0);
}

static void nav_stated_response_free(NavStatedResponse *r)
{
    free(r->type_b64);
    free(r->body_b64);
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
                                 const char *url, const Origin *origin, SandboxFlags final_sandbox_flags,
                                 const NavigableNesting *nest, const NavigableContainer *ic, const char *provenance,
                                 const char *driven, const char *pinned, const char *issuer, const char *held,
                                 const char *method, const char *content_type, const char *body,
                                 const NavStatedResponse *stated, const char *handling)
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
        /* The peer will hold a WindowProxy for an opener or a parent this agent hosts, and tells a parent of its
           `load`, so this document may not run its timelines out before the peer reads or posts to it (the create arm's
           rule for the same link). */
        JSValue container = window_proxy_container(ctx, proxy);
        if (JS_IsObject(container) || (window_proxy_is(opener) && !window_proxy_is_remote(opener)))
            engine_set_referenced(1);
        JS_FreeValue(ctx, container);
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
            [NAVIGABLE_PROVISION_TOP_LEVEL_URL] = nest->top_level_url,
            [NAVIGABLE_PROVISION_PARENT] = nest->parent,
            [NAVIGABLE_PROVISION_CONTAINER_POLICY] = nest->container_policy,
            [NAVIGABLE_PROVISION_ANCESTOR_ORIGINS] = nest->ancestor_origins,
            [NAVIGABLE_PROVISION_FRAME_OWNER] = nest->frame_owner,
            [NAVIGABLE_PROVISION_CSP_SELF_ORIGIN] = ic->self_origin,
            [NAVIGABLE_PROVISION_COEP] = ic->coep,
            [NAVIGABLE_PROVISION_COEP_ENDPOINT] = ic->coep_endpoint,
            [NAVIGABLE_PROVISION_COEP_REPORT_ONLY] = ic->coep_report_only,
            [NAVIGABLE_PROVISION_COEP_REPORT_ONLY_ENDPOINT] = ic->coep_report_only_endpoint,
            [NAVIGABLE_PROVISION_REFERRER_POLICY] = ic->referrer_policy,
            [NAVIGABLE_PROVISION_POLICY] = ic->policy,
            [NAVIGABLE_PROVISION_POLICY_REPORT_ONLY] = ic->policy_report_only,
            [NAVIGABLE_PROVISION_ABOUT_BASE_URL] = stated->about_base,
            [NAVIGABLE_PROVISION_STATED_TYPE] = stated->type_b64,
            [NAVIGABLE_PROVISION_STATED_BODY] = stated->body_b64,
        };

        op = engine_notice_build("navigable.navigate", fields, NAVIGABLE_PROVISION_N);
        free(sandbox);
        free(opener_id);
    }
    navigable_provision_ask(ctx, proxy, NAVIGABLE_COMMIT_TO_PEER, op, incoming, url, origin, navigation_id, handling);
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
 * `navigates` its historyHandling (the navigable takes the Document as its active one), and `navigable_realm`,
 * materializing §7.4's initial about:blank with no response and moving no binding, `navigates` NULL. Every argument is borrowed and read here:
 * nothing of it crosses a suspension, because the parse is the only part that does.
 * Returns the realm. `*out_load` is the load standing at its first item and `*out_entity` the decoded bytes it
 * reads (both owned by the caller), or both NULL for no response, whose about:blank is parsed and its parsed-tree
 * steps run before this returns. `time_origin` is the new environment's HR-TIME §4 time origin, or JS_UNDEFINED
 * for one created by this build (core/realm.h). */
static bool url_matches_about_blank(JSContext *ctx, const char *url);
static JSContext *nav_create(JSContext *ctx, uint32_t doc, const char *url, const char *top_level_url,
                             const Origin *origin, const Origin *top_level_origin,
                             OpenerPolicyValue opener_policy, const char *navigates,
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
       Document belongs to another instance, except the one a javascript: URL's String makes in place of a sandboxed
       Document of this agent, with that Document's own origin. */
    DCHECK(!(sandbox_flags & SANDBOX_ORIGIN) || origin_is_opaque(origin),
           "a realm of this agent was built for a Document whose active sandboxing flag set has the sandboxed "
           "origin browsing context flag and whose origin is no opaque one: §7.1.5 forces such a Document into an "
           "opaque origin, so the origin this call was handed came from a different flag set");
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
                                        document_load_type_of(computed_type) == DOC_LOAD_XML, document_encoding(ctx));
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
    navigation_timing_create(cctx, url, body ? response_headers : NULL, body_len);
    xfo = response_headers ? header_list_get_decode_split(response_headers, "x-frame-options", &n_xfo) : NULL;
    document_state_x_frame_options(cctx, xfo, n_xfo);
    http_refresh_response(cctx, response_headers);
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
        /* HTML §7.5.10 Destroying documents step 2 for the outgoing Document: it ran on until this response, so it may
           have begun fetches since §7.4.2.2 step 24.3's abort, and its name resolves to no realm after this. */
        JSContext *outgoing = window_proxy_is_top_level(nav_proxy) && window_proxy_materialized(nav_proxy)
                                  ? window_proxy_realm(ctx, nav_proxy) : NULL;

        if (window_proxy_doc(nav_proxy) != doc)
            flow_abort_document_load(flow_running(), window_proxy_doc(nav_proxy));
        window_proxy_navigate(ctx, nav_proxy, cctx, doc, url, top_level_url, top_level_origin, origin,
                              opener_policy);
        /* …whose step 7.5.3 initializes the Document's navigation API entries now that the navigable presents it: at
           the install it was not yet active, so its entries and events were disabled. */
        if (outgoing != NULL) session_history_follow_document(cctx, outgoing, navigates);
        session_history_new_document_activated(cctx);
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

/* The one-call form, for `proxy_realm` materializing §7.4's initial about:blank, whose markup is a constant of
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
    cctx = nav_create(ctx, doc, url, top_level_url, origin, NULL, OPENER_POLICY_UNSAFE_NONE, /*navigates*/ NULL,
                      NULL, 0, NULL, NULL, policy, serialized_response_permissions_policy(NULL, NULL),
                      about_base_url, sandbox_flags, /*is_iframe_srcdoc*/ false, nav_proxy, created,
                      &dom, &load, &entity);
    DCHECK(load == NULL && entity == NULL,
           "§7.4's initial about:blank was opened as a load with items left to fill — its markup is a constant of "
           "this build, parsed whole inside the creation");
    document_initial_about_blank_loaded(cctx);
    return cctx;
}

/* The top-level creation URL (HTML §8.1.3.1) of a top-level traversable's environment at `url`, whose Document takes
   `origin` where `url` is an about: one. It decides §8.1.3.5 Secure contexts, where about:blank is always trustworthy;
   Chrome 159.0.8154.112 asks the origin instead, so `open("")` from an http page is no secure context and has no
   `cookieStore`, nor has a frame in it. So an about: environment states its origin. Borrowed. */
static const char *nav_top_level_creation_url(const char *url, const Origin *origin)
{
    return strncmp(url, "about:", 6) == 0 && !origin_is_opaque(origin) ? origin_serialized(origin) : url;
}

/* HTML §7.4 step 14's load as a job, which is a flow of its own, because none of its callers can wait: iframe
   insertion runs in tree construction, `window.open()` returns a WindowProxy, and an activation runs inside a
   dispatch. The job asks the host for the document (`document.fetch`) and ends, since §7.4.2.2 step 24.9
   fetches in parallel, and the response is a task of the same machine. A host that never answers leaves the
   navigable showing the document it had.

   The job carries its destination, because the navigable's own address is a different one when an existing
   navigable is navigated.

   A navigation gets a new document name, minted when the fetch is asked, so a flow parked in the superseded
   document can still say where it is. A destination that fetches nothing, into a navigable with no realm yet,
   keeps the name §7.4 minted at the create.

   The callee is minted in the enqueuing realm, since a C function runs in the realm that defined it and this
   one reads that realm's policy container. */
typedef struct {
    JSStepHdr hdr;
    /* The decoded response every arm's parse reads, and this arm's parse of the Document §7.5.1 created at the
       response (core/loader/document_parse_task.h), whose realm owns it. The parse's load is NULL before the
       response and after §13.2.7, and NULL throughout for a destination with no response. */
    NavEntity *entity;
    DocumentParseTask parse;
    DocumentAbortRun abort;   /* §7.4.2.2 step 24.3's abort, which fires `readystatechange` in place */
} NavLoadState;

/* The load rests in two places, the response and one stage per item of the parse, which is as long as the
   document. The wait for the host is no stage: the job task asks and ends, and the response task enters the
   first stage with the answer as its argument. */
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

/* What the job carries, one name per slot for navigable_load_enqueue and js_nav_load_step. The count is the
   last member, so the enqueue's array, its argc and the last slot read are one declaration. */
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
    NAV_LOAD_ARG_FORM_SUBMISSION,              /* CSP's navigation type "form-submission" */
    NAV_LOAD_ARG_HISTORY_HANDLING,             /* §7.4.2.2's historyHandling, "push" or "replace", or "reload" for
                                                  §7.4.3's: what the zone's session history does at the commit */
    NAV_LOAD_ARG_FIRST_URL,                    /* the address before any redirect, or JS_NULL where NAV_LOAD_ARG_URL is it */
    NAV_LOAD_ARG_REDIRECT,                     /* the zone's token of the redirect that led to it, or JS_NULL */
    NAV_LOAD_ARG_INCOMING_DOCUMENT,            /* the incoming Document's world name, minted when the fetch is
                                                  asked and stated on it; JS_NULL until then */
    NAV_LOAD_ARG_ATTACKERS,                    /* what of the new Document the attacker's open of it decides: 0 for a
                                                  navigation, else NAV_LOAD_OPENED and document_url_nav's bits */
    NAV_LOAD_ARG_SCRIPT_RESULT,                /* the String a javascript: URL's program completed with (or the unknown),
                                                  whose job carries this and the proxy alone; JS_NULL for a load */
    NAV_LOAD_ARG_COUNT
};

/* The load makes the document an attack opens again (document_attacker_opened): a reload of it, or the second open. */
#define NAV_LOAD_OPENED 8u
/* The load is the attacker's open of another page of this origin, which reads what this one stored
   (solver/state_chain.h): nothing of its address is an input, since one attack chooses one address's parts. */
#define NAV_LOAD_READER 16u

/* The job's operand `i`, borrowed. Both entries of the machine are closures over the same captures: the job
   task, called with nothing, and the response task, called with the trusted zone's answer. */
static JSValueConst nav_load_arg(const NavLoadState *s, int i)
{
    DCHECK(i >= 0 && i < NAV_LOAD_ARG_COUNT, "a document load's operand was read past the job's captures");
    return JS_StepClosureData(&s->hdr, i);
}

/* Whether the document resource is a POST's, an array; an unknown one is a srcdoc's markup. */
static bool nav_load_posts(const NavLoadState *s)
{
    JSValueConst resource = nav_load_arg(s, NAV_LOAD_ARG_DOCUMENT_RESOURCE);

    return !concolic_is(resource) && JS_IsArray(resource);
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

/* A redirect that a load goes on past: its target and the zone's token, Strings, borrowed, and whether Fetch §4.5
   HTTP-redirect fetch makes the request a GET, for which HTML §7.4.5 clears the entry's document resource. */
typedef struct {
    JSValueConst target, token;
    bool to_get;
} NavRedirect;

/* The response task's callee: a fresh closure of this machine over the running job's captures, so the response
   re-enters at its fetch stage with every operand the job was enqueued with. */
static JSValue nav_load_response_closure(JSContext *ctx, const NavLoadState *s, uint32_t incoming,
                                         const NavRedirect *redirect)
{
    JSValueConst data[NAV_LOAD_ARG_COUNT];
    JSValue fn, name = JS_NewString(ctx, world_doc_name(incoming));

    CHECK(!JS_IsException(name), "navigable: OOM naming the incoming Document on the load's response task");
    DCHECK(JS_IsNull(nav_load_arg(s, NAV_LOAD_ARG_INCOMING_DOCUMENT)) || nav_load_incoming(ctx, s) == incoming,
           "a document load named its incoming Document twice — the job task mints the name once, and each redirect "
           "keeps it");
    for (int i = 0; i < NAV_LOAD_ARG_COUNT; i++) data[i] = nav_load_arg(s, i);
    data[NAV_LOAD_ARG_INCOMING_DOCUMENT] = name;
    if (redirect) {
        data[NAV_LOAD_ARG_URL] = redirect->target;
        if (JS_IsNull(data[NAV_LOAD_ARG_FIRST_URL])) data[NAV_LOAD_ARG_FIRST_URL] = nav_load_arg(s, NAV_LOAD_ARG_URL);
        data[NAV_LOAD_ARG_REDIRECT] = redirect->token;
        if (redirect->to_get) data[NAV_LOAD_ARG_DOCUMENT_RESOURCE] = JS_NULL;
    }
    fn = JS_NewStepClosure(ctx, g_nav_load_stepid, 1, NAV_LOAD_ARG_COUNT, data);
    JS_FreeValue(ctx, name);
    CHECK(!JS_IsException(fn), "the document load's response task could not be allocated");
    return fn;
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

/* HTML §7.1.4.2 "Embedder policy checks" steps 1 and 2, the half of check a navigation response's adherence to
   its embedder policy that is about the navigable; the rest is core/frame/embedder_policy.h's. The parent
   policy is read here, off the navigable's container document, and never off the job, whose policy container is
   the initiator's: a third document may have started this navigation. The container relation is per flow, so an
   arm that removed the `<iframe>` finds none. */
static void nav_check_embedder_policy_adherence(JSContext *ctx, JSValueConst proxy,
                                                SerializedEmbedderPolicy response_policy)
{
    JSValue parent_nav, container;
    const lxb_dom_node_t *n;
    const PolicyContainer *container_policy;
    bool adheres;

    /* Step 1. §7.3.1.3 "Child navigables" defines a child navigable by its parent being non-null, so the parent
       is asked. */
    parent_nav = window_proxy_parent_navigable(ctx, proxy);
    if (!window_proxy_is(parent_nav)) {
        JS_FreeValue(ctx, parent_nav);
        return;
    }
    JS_FreeValue(ctx, parent_nav);
    /* Step 2: the policy container of the container's node document (§7.3.1.3). */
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
    /* HTML §7.4.5 blocks the navigation when this is false and shows a document for inline content that doesn't
       have a DOM (HTML §7.5.7), which core/loader/document_load_type.c names and nothing builds. The report of
       HTML §7.1.4.2 step 5 comes first and crashes inside the check. */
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

/* The held string arm read back (owned, JS_FreeCString), or NULL for the other arms. */
static const char *nav_resource_string(JSContext *ctx, JSValueConst held)
{
    const char *r;

    if (!JS_IsString(held) && !concolic_is(held)) return NULL;
    r = fragment_markup_cstr(ctx, held);
    CHECK(r != NULL, "navigation: OOM reading a srcdoc document resource");
    return r;
}

/* The bytes of a String the parse is handed, as fragment_markup_cstr reads an unknown one, with their length. Owned
   (JS_FreeCString). */
static const char *nav_resource_bytes(JSContext *ctx, JSValueConst markup, size_t *out_n)
{
    const char *r;

    if (concolic_is(markup)) {
        r = fragment_markup_cstr(ctx, markup);
        CHECK(r != NULL, "navigation: OOM reading a document resource");
        *out_n = strlen(r);
        return r;
    }
    r = JS_ToCStringLen(ctx, out_n, markup);
    CHECK(r != NULL, "navigation: OOM reading a document resource");
    return r;
}

/* Whether the load job `s` carries §4.8.5's srcdoc text, or the unknown it was computed from. */
static bool nav_load_has_srcdoc(const NavLoadState *s)
{
    JSValueConst res = nav_load_arg(s, NAV_LOAD_ARG_DOCUMENT_RESOURCE);

    return JS_IsString(res) || concolic_is(res);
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

static char *nav_notice_base64(const char *text);

/* The load job `s`'s HTML §7.1.7 clone of the initiator's policy container (its NAV_LOAD_ARG_CSP through
   NAV_LOAD_ARG_REFERRER_POLICY slots) as a provision record's container fields; a job that states no referrer
   policy item states Referrer Policy §3.9's empty string. */
static void nav_job_container(JSContext *ctx, const NavLoadState *s, NavigableContainer *out)
{
    static const int TEXT[] = { NAV_LOAD_ARG_SELF_ORIGIN, NAV_LOAD_ARG_COEP, NAV_LOAD_ARG_COEP_ENDPOINT,
                                NAV_LOAD_ARG_COEP_REPORT_ONLY, NAV_LOAD_ARG_COEP_REPORT_ONLY_ENDPOINT,
                                NAV_LOAD_ARG_REFERRER_POLICY, NAV_LOAD_ARG_CSP, NAV_LOAD_ARG_CSP_REPORT_ONLY };
    char **const into[] = { &out->self_origin, &out->coep, &out->coep_endpoint, &out->coep_report_only,
                            &out->coep_report_only_endpoint, &out->referrer_policy, &out->policy,
                            &out->policy_report_only };

    for (size_t i = 0; i < sizeof TEXT / sizeof TEXT[0]; i++) {
        JSValueConst v = nav_load_arg(s, TEXT[i]);
        const char *t;

        DCHECK(JS_IsString(v) || (TEXT[i] == NAV_LOAD_ARG_REFERRER_POLICY && JS_IsNull(v)),
               "a load job's policy container slot is neither its string nor the referrer policy's null for none");
        t = JS_IsString(v) ? JS_ToCString(ctx, v) : NULL;
        CHECK(t != NULL || !JS_IsString(v), "navigable: OOM reading a load job's policy container");
        *into[i] = TEXT[i] == NAV_LOAD_ARG_CSP || TEXT[i] == NAV_LOAD_ARG_CSP_REPORT_ONLY ? nav_notice_base64(t)
                                                                                         : strdup(t ? t : "");
        CHECK(*into[i] != NULL, "navigable: OOM stating a load job's policy container for the zone");
        if (t) JS_FreeCString(ctx, t);
    }
}

/* Hands a navigable's load whose response is another origin's (`origin`) to that origin's instance, with the
   running path's marks (nav_path_marks), the job's sourceDocument, the sandboxing `flags` known here and, for a
   nested navigable, the facts its container holds (navigable_nesting_of). `held` is the zone's token for the
   response it already fetched for this load, or `-` when the zone is to load `addr` for the destination's
   instance; either way under the zone's own record. `srcdoc` is the job's document resource, NULL for none. An
   unknown one crosses as its example's bytes.

   Named residual. Not covered: the source of an unknown srcdoc, or of an unknown `data:` address, in the peer. Next
   diff builds: the value's identity beside the bytes, as a routed message's data crosses. Absence shows as: a
   sandboxed frame's script branching one way on markup the attacker chose. */
static void nav_load_to_peer(JSContext *ctx, NavLoadState *s, JSValueConst proxy, const char *addr,
                             const Origin *origin, SandboxFlags flags, const char *held, const char *srcdoc,
                             const char *about_base)
{
    NavStatedResponse stated;
    const NavMarks m = nav_path_marks();
    const char *iss = JS_ToCString(ctx, nav_load_arg(s, NAV_LOAD_ARG_INITIATOR_DOCUMENT));

    const char *handling = JS_ToCString(ctx, nav_load_arg(s, NAV_LOAD_ARG_HISTORY_HANDLING));

    CHECK(iss != NULL && handling != NULL,
          "navigable: OOM taking the sourceDocument off a load whose Document is another origin's");
    /* The request the zone makes for `-`, §7.4.5 step 6's POST resource included; a held response's load is the
       zone's own record, so its record restates no request. */
    const char *ctype = NULL;
    char *b64 = NULL;

    /* The incoming Document's name, minted from the document it supersedes: the one the fetch stated, or a new
       one for a destination that fetched nothing. */
    const uint32_t incoming = JS_IsNull(nav_load_arg(s, NAV_LOAD_ARG_INCOMING_DOCUMENT))
                                  ? world_mint_doc(window_proxy_doc(proxy), /*next*/ true)
                                  : nav_load_incoming(ctx, s);

    NavigableNesting nest;
    NavigableContainer ic;

    if (!strcmp(held, "-") && strncmp(addr, "data:", 5) != 0) nav_post_resource(ctx, s, &ctype, &b64);
    navigable_nesting_of(ctx, proxy, origin, &nest);
    nav_job_container(ctx, s, &ic);
    nav_stated_response(addr, srcdoc, about_base, &stated);
    nav_navigate_to_peer(ctx, proxy, nav_load_navigation_id(ctx, s), incoming, addr, origin, flags, &nest, &ic,
                         m.provenance, m.driven, m.pinned, iss, held,
                         strcmp(held, "-") ? "-" : ctype ? "POST" : "GET", ctype ? ctype : "",
                         strcmp(held, "-") || !b64 ? "-" : b64, &stated, handling);
    nav_stated_response_free(&stated);
    navigable_container_free(&ic);
    navigable_nesting_free(&nest);
    free(b64);
    if (ctype) JS_FreeCString(ctx, ctype);
    JS_FreeCString(ctx, handling);
    JS_FreeCString(ctx, iss);
}

/* The referrer of an iframe srcdoc document, owned (free()): HTML §7.5.1 leaves it empty for want of a request, and in
   Chrome 159.0.8154.112 it is what a request from the container's document to another origin would carry under the policy
   (Referrer Policy §8.3 step 7), so its origin alone under the default one. */
static char *nav_srcdoc_referrer(JSContext *ctx, const NavLoadState *s)
{
    char *policy = nav_request_referrer_policy(ctx, s), *out;
    UrlRecord u;
    bool whole = !strcmp(policy, "unsafe-url") || !strcmp(policy, "no-referrer-when-downgrade"), http;

    CHECK(url_parse(&u, document_url(ctx), strlen(document_url(ctx)), NULL), "a document's own address does not parse");
    http = url_scheme_is_http_s(u.scheme);
    if (!http || !strcmp(policy, "no-referrer") || !strcmp(policy, "same-origin")) {
        out = reclaim_strdup("");
    } else if (whole) {
        (void)url_member_set(&u, URL_USERNAME, "", 0);
        (void)url_member_set(&u, URL_PASSWORD, "", 0);
        out = url_serialize(&u, /*exclude_fragment*/ true);
    } else {
        char *origin = url_serialize_origin(&u);

        CHECK(origin != NULL, "navigable: OOM serializing a container's origin");
        out = malloc(strlen(origin) + 2);
        if (out) sprintf(out, "%s/", origin);
        free(origin);
    }
    CHECK(out != NULL, "navigable: OOM naming a srcdoc document's referrer");
    url_record_free(&u);
    free(policy);
    return out;
}

/* §7.4 step 14's request as the zone is asked for it, owned (free()): `document.fetch<TAB><document><TAB>
   <provenance><TAB><driven><TAB><pinned><TAB><destination><TAB><referrer policy><TAB><referrer><TAB><method><TAB>
   <content-type><TAB><body><TAB><redirect token><TAB><url>`, the address last, as on the pending line, so the URL is the remainder. The document is
   `incoming`, the name of the Document this navigation creates if its response is this agent's, minted by the
   caller from the navigable's active document so the zone records the response's policies under it
   (host/src/requests.rs); a navigation supersedes its navigable's document, so the name is always new. The marks
   are the running path's (nav_path_marks); the destination and referrer policy are §7.4.5's request's. The referrer is
   Referrer Policy §8.3's source for the initiator's document, `ctx`'s, or `no-referrer`. The method,
   content-type and body are §7.4.5 step 6's: `GET`, the empty string and `-` without a POST resource, else `POST`,
   its request content-type and its request body as RFC 4648 §4 base64. `addr` is the address, or an unknown's
   display shape. */
static char *nav_load_fetch_op(JSContext *ctx, const NavLoadState *s, JSValueConst proxy, const char *incoming,
                               const char *addr, const NavRedirect *redirect)
{
    const NavMarks m = nav_path_marks();
    char *dest = nav_request_destination(ctx, proxy);
    char *refpol = nav_request_referrer_policy(ctx, s);
    char *source = document_referrer_source(ctx);
    const char *ref = source ? source : "no-referrer";
    const char *ctype = NULL;
    const char *token = redirect ? JS_ToCString(ctx, redirect->token) : NULL;
    char *b64 = NULL;
    char *op;

    CHECK(redirect == NULL || token != NULL, "navigable: OOM reading a redirect's token");
    if (redirect == NULL || !redirect->to_get) nav_post_resource(ctx, s, &ctype, &b64);   /* §7.4.5 step 6 */
    op = lexbor_malloc((token ? strlen(token) : 1) + strlen(incoming) + strlen(addr) + strlen(m.provenance) + strlen(m.driven) + strlen(m.pinned) +
                       strlen(dest) + strlen(refpol) + strlen(ref) + (ctype ? strlen(ctype) : 0) + (b64 ? strlen(b64) : 1) + 42);
    CHECK(op != NULL, "navigable: OOM building §7.4 step 14's fetch request");
    sprintf(op, "document.fetch\t%s\t%s\t%s\t%s\t%s\t%s\t%s\t%s\t%s\t%s\t%s\t%s", incoming, m.provenance, m.driven, m.pinned,
            dest, refpol, ref, ctype ? "POST" : "GET", ctype ? ctype : "", b64 ? b64 : "-", token ? token : "-", addr);
    if (token) JS_FreeCString(ctx, token);
    free(b64);
    if (ctype) JS_FreeCString(ctx, ctype);
    free(source);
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
        window_proxy_navigation_ended(proxy, nav_load_navigation_id(ctx, s));
        return JS_STEP_DONE;
    }
    DCHECK(shape != NULL, "a document load's unknown address has no display shape to name its request by");
    DCHECK(JS_IsNull(nav_load_arg(s, NAV_LOAD_ARG_DOCUMENT_RESOURCE)),
           "a document load to an unknown address carries a document resource — navigable_navigate_unknown "
           "states none");
    incoming = world_mint_doc(window_proxy_doc(proxy), /*next*/ true);
    op = nav_load_fetch_op(ctx, s, proxy, world_doc_name(incoming), shape, NULL);
    deliver = nav_load_response_closure(ctx, s, incoming, NULL);
    engine_host_request_unaddressed_async(ctx, op, address, deliver);
    JS_FreeValue(ctx, deliver);
    free(op);
    return JS_STEP_DONE;
}

/* Whether the load of `url` (absolute) into `proxy` is one level too many of a page inside itself: two of its
   ancestors' documents already have that address, fragments aside. HTML §4.8.5 "The iframe element"'s shared
   attribute processing steps refuse the first such level, for the `src` attribute alone; Chrome 159.0.8154.112 loads
   one and refuses the next for `src`, `srcdoc`'s script, and each Location member and at a redirect's target, a POST
   and an `about:` URL aside. The refused frame keeps its document, gets no `load` event and delays nothing.
   Named residual. Not covered: an ancestor whose document another instance holds. Next diff builds: the test in the
   zone, over its record of each document, at each hop. Absence shows as: a page that frames another origin which frames
   the page nesting without end. */
static bool nav_load_self_referential(JSContext *ctx, JSValueConst proxy, const char *url)
{
    UrlRecord u, a;
    JSValue up = window_proxy_parent_navigable(ctx, proxy);
    char *want = NULL;
    int found = 0;

    url_record_init(&u);
    if (strncmp(url, "about:", 6) != 0 && url_parse(&u, url, strlen(url), NULL)) {
        want = url_serialize(&u, /*exclude_fragment*/ true);
        CHECK(want != NULL, "navigation: OOM serializing a load's address without its fragment");
    }
    url_record_free(&u);
    while (window_proxy_is(up)) {
        JSValue next;

        if (want && !window_proxy_is_remote(up) && !window_proxy_destroyed(up) && window_proxy_materialized(up)) {
            const char *at = document_url(window_proxy_realm(ctx, up));

            url_record_init(&a);
            if (url_parse(&a, at, strlen(at), NULL)) {
                char *have = url_serialize(&a, /*exclude_fragment*/ true);

                CHECK(have != NULL, "navigation: OOM serializing an ancestor's address without its fragment");
                found += !strcmp(have, want);
                free(have);
            }
            url_record_free(&a);
        }
        next = window_proxy_parent_navigable(ctx, up);
        JS_FreeValue(ctx, up);
        up = next;
    }
    JS_FreeValue(ctx, up);
    free(want);
    return found > 1;
}

/* That test for the load job `s`, whose document resource is an array for a POST. */
static bool nav_load_refused(JSContext *ctx, const NavLoadState *s, JSValueConst proxy, JSValueConst address)
{
    const char *url;
    bool r;

    if (nav_load_posts(s) || !JS_IsString(address)) return false;
    url = JS_ToCString(ctx, address);
    CHECK(url != NULL, "navigation: OOM reading a load's address");
    r = nav_load_self_referential(ctx, proxy, url);
    JS_FreeCString(ctx, url);
    return r;
}

/* Whether the load `s` is the attacker's open of a reader's page, which sends no referrer. */
static bool nav_load_of_reader(JSContext *ctx, const NavLoadState *s)
{
    uint32_t attackers = 0;

    CHECK(JS_ToUint32(ctx, &attackers, nav_load_arg(s, NAV_LOAD_ARG_ATTACKERS)) == 0,
          "navigable: a document load does not say what of it is the attacker's");
    return attackers & NAV_LOAD_READER;
}

/* The address of the Document of `cctx` that the load `s` of `addr` made at `dest_url`: the value the page computed it from
   and what of it is the attacker's, while it is still that address, since a redirect gives it the responding server's. A
   page the run navigated the attack's traversable to is one an attack can open too, by an address of its own, so it is
   declared as a page of the application (route_seed.h) and is searched from there with its own address as the source.
   Named residual. Not covered: a page a POST answered, which a load of its address alone does not make. Next diff builds:
   an attack whose open step submits a form. Absence shows as: a page only a form's POST reaches, whose use of its own
   address gives no finding. */
static void nav_load_state_address(JSContext *cctx, const NavLoadState *s, JSValueConst proxy, const char *dest_url,
                                   const char *addr)
{
    JSValueConst url = nav_load_arg(s, NAV_LOAD_ARG_URL);
    const bool same = !strcmp(dest_url, addr), computed = same && concolic_is(url);
    const char *opened = window_proxy_opened_address(proxy);
    uint32_t attackers = 0, bits;

    CHECK(JS_ToUint32(cctx, &attackers, nav_load_arg(s, NAV_LOAD_ARG_ATTACKERS)) == 0,
          "navigable: a document load does not say what of it is the attacker's");
    bits = same ? attackers & DOCUMENT_URL_NAV_ALL : 0;
    if (attackers & NAV_LOAD_OPENED) document_state_attacker_opened(cctx);
    if (computed || bits) {
        document_set_url(cctx, computed ? JS_DupValue(cctx, url) : document_url_value(cctx), bits);
        session_history_set_active_entry_address(cctx);
    }
    if (!attackers && opened && !nav_load_posts(s) &&
        (!strncmp(dest_url, "https:", 6) || !strncmp(dest_url, "http:", 5)))
        route_seed_declare(cctx, opened, dest_url);
}

/* The load `s` of `addr` stopped at the redirect that the zone's `answer` states, to `targetv`: it goes on to the target,
   ends with the navigable keeping its document, or gives a frame the error document.
   Named residual. Not covered: a load the zone makes for a peer's Document (a cross-origin child's create, a provision
   record with no held response), whose redirects it follows unasked; and Upgrade Insecure Requests' rewrite of a target.
   Next diff builds: such a load begun by the creating instance's job, and the rewritten target stated on the follow.
   Absence shows as: a cross-origin frame whose address redirects to one its parent's `frame-src` refuses loads it. */
static void nav_load_redirected(JSContext *ctx, NavLoadState *s, JSValueConst proxy, const char *addr, JSValueConst answer,
                                JSValueConst targetv)
{
    JSValue container = window_proxy_container(ctx, proxy), tokenv = JS_GetPropertyStr(ctx, answer, "token");
    JSValue countv = JS_GetPropertyStr(ctx, answer, "count");
    JSValueConst firstv = nav_load_arg(s, NAV_LOAD_ARG_FIRST_URL);
    const char *target = JS_ToCString(ctx, targetv);
    const char *first = JS_IsNull(firstv) ? NULL : document_address_example(ctx, firstv);
    const bool nested = JS_IsObject(container);
    /* Fetch §4.5 HTTP-redirect fetch's change of method, for the methods a navigation has. */
    const int status = fetch_reply_status(ctx, answer);
    const bool to_get = status >= 301 && status <= 303;
    NavigationRequestVerdict verdict;
    int count = 0;

    CHECK(target != NULL, "navigation: OOM reading a redirect");
    DCHECK(JS_IsString(targetv) && JS_IsString(tokenv) && JS_IsNumber(countv),
           "the zone stated a redirect without its target, token or count");
    JS_ToInt32(ctx, &count, countv);
    DCHECK(count > 0, "the zone stated a redirect as the load's first request");
    verdict = navigation_request_check_redirect(ctx, container, target, first ? first : addr, count,
                                                JS_ToBool(ctx, nav_load_arg(s, NAV_LOAD_ARG_FORM_SUBMISSION)) > 0);
    /* Asked after the policies and before the request, as Chromium's NavigationRequest orders them. A POST that the
       redirect does not make a GET is not asked. */
    if (verdict == NAVIGATION_REQUEST_PROCEEDS && (to_get || !nav_load_posts(s)) &&
        nav_load_self_referential(ctx, proxy, target))
        verdict = NAVIGATION_REQUEST_CANCELED;
    if (verdict == NAVIGATION_REQUEST_PROCEEDS) {
        const uint32_t incoming = nav_load_incoming(ctx, s);
        const NavRedirect redirect = { targetv, tokenv, to_get };
        JSValue deliver = nav_load_response_closure(ctx, s, incoming, &redirect);
        char *op = nav_load_fetch_op(ctx, s, proxy, world_doc_name(incoming), target, &redirect);

        engine_host_request_async(ctx, op, deliver);
        free(op);
        JS_FreeValue(ctx, deliver);
    } else if (verdict == NAVIGATION_REQUEST_FAILED && nested) {
        nav_load_to_peer(ctx, s, proxy, NAVIGATION_REQUEST_ERROR_URL, origin_determine(NULL, true, NULL),
                         nav_load_sandbox_flags(ctx, s), "-", /*srcdoc*/ NULL, /*about_base*/ NULL);
    } else {
        window_proxy_navigation_ended(proxy, nav_load_navigation_id(ctx, s));
    }
    if (first) JS_FreeCString(ctx, first);
    JS_FreeCString(ctx, target);
    JS_FreeValue(ctx, tokenv);
    JS_FreeValue(ctx, countv);
    JS_FreeValue(ctx, container);
}

/* The response is `{url, body, headers}`: every fact §7.5.1 creates a Document from comes from one answer.
   `headers` is the field lines as received, in the form qjs_init takes for the root document, and Fetch's own
   `get` decides what a repeated one means. A missing or null `body` is a fetch that did not load, and the
   navigable still gets a document.

   `url` is Fetch §2.2.6 "Responses"' response URL, not the address requested. The origin (§7.4.5), the policy
   container (§7.1.7), CSP §2.2.2's self-origin and the Document's address (§7.5.1) are all defined over it, and
   a redirect can change its origin. */
/* HTML §7.4.2.3.2's evaluate a javascript: URL steps 11-17 for the job `s`, in the realm of the target's document: the
   String is a text/html;charset=utf-8 response at that document's URL, whose Document takes the old one's origin, policy
   container, sandboxing flags and opener policy. As in Chrome 159.0.8154.112, a load already under way goes on, and the
   String of a program that itself navigated the navigable, or whose document has been replaced since, makes none.

   Named residual. Not covered: the entry it replaces, whose navigation API key, classic history state and neighbours
   Chrome keeps (nav_reload_enqueue has the same). Next diff builds: the outgoing entries handed to
   session_history_install_document. Absence shows as: `history.state` null in a document a `javascript:` URL made.

   Named residual. Not covered: a load the replaced document itself began earlier, whose fetch ends with it
   (flow_abort_document_load). Next diff builds: a navigation's fetch owned by its navigable. Absence shows as:
   `location = "/a"`, then a `javascript:` URL's String, showing the String for good. */
static void nav_load_script_result(JSContext *ctx, NavLoadState *s, JSValueConst proxy)
{
    JSValueConst result = nav_load_arg(s, NAV_LOAD_ARG_SCRIPT_RESULT);
    SerializedPolicyContainer policy;
    HeaderList headers;
    MimeType computed;
    lxb_html_document_t *dom = NULL;
    DocumentLoad *load = NULL;
    JSContext *cctx;
    const char *body;
    size_t body_len = 0;
    uint32_t doc;

    if (window_proxy_doc(proxy) != document_doc(ctx)) return;
    solve_html_sink(ctx, result);
    body = nav_resource_bytes(ctx, result, &body_len);
    memset(&headers, 0, sizeof headers);
    header_list_parse_field_lines(&headers, "Content-Type: text/html;charset=utf-8");
    mime_type_init(&computed);
    document_load_computed_type(&computed, &headers, (const uint8_t *)body, body_len);
    policy = serialized_policy_container_of(document_policy(ctx));
    doc = world_mint_doc(window_proxy_doc(proxy), /*next*/ true);
    world_doc_adopt(doc);
    cctx = nav_create(ctx, doc, document_url(ctx), window_proxy_top_level_url(proxy), window_proxy_origin(proxy),
                      window_proxy_top_level_origin(proxy), window_proxy_opener_policy(proxy), "replace",
                      body, body_len, &headers, &computed, policy, serialized_response_permissions_policy(NULL, NULL),
                      document_about_base_url(ctx), document_active_sandbox_flags(ctx),
                      document_is_iframe_srcdoc(ctx), proxy, JS_UNDEFINED, &dom, &load, &s->entity);
    /* The tree the parse builds is one world of an unknown String (core/dom/unknown_markup.h). */
    if (concolic_is(result)) unknown_markup_note(cctx, lxb_dom_interface_node(document_associated(cctx)), result);
    /* It has the address of the Document it replaces, whose value and provenance stay. */
    document_set_url(cctx, document_url_value(ctx), document_url_nav(ctx));
    session_history_set_active_entry_address(cctx);
    if (document_attacker_opened(document_associated(ctx))) document_state_attacker_opened(cctx);
    session_history_document_navigated(cctx, "replace");   /* §7.4.2.3.2 step 1's historyHandling */
    if (load) document_parse_task_open(ctx, &s->parse, dom, load);
    JS_FreeCString(ctx, body);
    header_list_free(&headers);
    mime_type_free(&computed);
}

void navigable_script_result(JSContext *target, JSValueConst result)
{
    JSValueConst argv[NAV_LOAD_ARG_COUNT];
    JSValue fn;

    DCHECK(JS_IsString(result) || concolic_is(result),
           "a javascript: URL's Document was asked for with a completion that is no String");
    if (window_proxy_navigated_by_script_program(document_window_proxy(target))) return;
    for (int i = 0; i < NAV_LOAD_ARG_COUNT; i++) argv[i] = JS_NULL;
    argv[NAV_LOAD_ARG_PROXY] = document_window_proxy(target);
    argv[NAV_LOAD_ARG_SCRIPT_RESULT] = result;
    fn = JS_NewStepClosure(target, g_nav_load_stepid, 0, COUNTOF(argv), argv);
    CHECK(!JS_IsException(fn), "a javascript: URL's Document's job could not be allocated");
    JS_EnqueueCallTask(target, fn, 0, NULL, TASK_SOURCE_NAVIGATION_AND_TRAVERSAL);
    JS_FreeValue(target, fn);
}

/* Whether the response at `url`, of this agent's origin, may be shown in the frame `proxy` (ancestor_throttle.h). `csp` is its
   enforced policies' text. A response of another origin is asked by the instance that makes its Document (main.c). */
static bool nav_load_framing_admitted(JSContext *ctx, JSValueConst proxy, const UrlRecord *url, const char *csp,
                                      const HeaderList *headers)
{
    const Origin *self = origin_same_as_url(origin_agent(), url) ? origin_agent() : origin_of_url(url);
    JSValue container = window_proxy_container(ctx, proxy);
    JSContext *embedder;
    char **xfo, *ancestors;
    size_t n_xfo = 0;
    CspList list;
    bool admitted;

    if (!JS_IsObject(container)) {   /* a frame removed since, whose load shows nothing */
        JS_FreeValue(ctx, container);
        return true;
    }
    embedder = document_realm_of(node_of(container));
    JS_FreeValue(ctx, container);
    DCHECK(embedder != NULL, "a frame's response was judged for an embedder whose document has no realm");
    memset(&list, 0, sizeof list);
    csp_list_parse(&list, csp ? csp : "", csp ? strlen(csp) : 0, self, CSP_DISPOSITION_ENFORCE);
    xfo = header_list_get_decode_split(headers, "x-frame-options", &n_xfo);
    ancestors = document_framing_ancestors(embedder);
    admitted = ancestor_throttle_admits(self, &list, xfo, n_xfo, ancestors);
    free(ancestors);
    header_values_free(xfo, n_xfo);
    csp_list_free(&list);
    return admitted;
}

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
    /* The URL every algorithm below runs over, borrowed: the response's when there was one, else the entry's
       URL, which is what §7.4.5's srcdoc and non-fetch-scheme constructors use. */
    const char *dest_url;
    const uint8_t *body = NULL;
    /* §7.4.5's responseOrigin, determined below from the response, and §7.4.2.2's initiatorOriginSnapshot,
       which the job carries. */
    const Origin *origin = NULL, *initiator, *tlo;
    /* The destination's URL record, which §7.3.2.1's determine the origin reads. */
    UrlRecord dest;
    bool dest_parsed;
    /* CSP §2.2.2's self-origin for the response's own list: the origin of the response's URL, which a `sandbox`
       directive does not change as it does the Document's. */
    char *response_self = NULL;
    JSValue bodyv = JS_UNDEFINED, cookiesv = JS_UNDEFINED;
    /* The zone's token for the response it holds for this load, or `-` (a host that holds none, or a load that
       fetched nothing): every exit that builds the Document elsewhere names it. The zone keeps the response for
       the instance's life, because every arm forked after the one send names the same token. */
    JSValue heldv = JS_UNDEFINED;
    const char *held = "-";
    /* §7.1.7's clone of the initiator's container, from the job, since the only document left to ask here is
       the one being replaced. Always present. */
    SerializedPolicyContainer inherited;
    /* §7.1.7's container for this load's own response. */
    SerializedPolicyContainer response;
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
    /* Its embedder policy item. Filled only once `tlu` is known, because §7.1.4's obtain needs the
       environment's secure-context answer and the record owns two strings. */
    EmbedderPolicy response_ep;
    const char *about_base = NULL;
    char *referrer = NULL;   /* §7.5.1's referrer of the Document, owned; NULL for none */
    /* The response's whole header list, since several standards each read their own names from it. */
    HeaderList response_headers;
    /* §7.4.5's "let responseCOOP be a NEW opener policy" — the value every arm keeps except a top-level
       traversable's fetch, which is the only place §7.4.5 obtains one. See below. */
    OpenerPolicy response_coop;
    char *resp_csp = NULL;   /* owned by header_list_get, so free() and not JS_FreeCString */
    char *resp_csp_report_only = NULL;   /* as above */
    /* SRI §3.8.1's enforcing header, owned as the CSP is. */
    char *resp_integrity = NULL;
    /* Referrer Policy §8.1's parse of this response's `Referrer-Policy`, owned. */
    char *resp_referrer_policy = NULL;
    /* Permissions Policy §9.1 step 1's value for both names, since §9.6 is run with each (§10.1). Owned as the
       CSP is. */
    char *resp_pp = NULL, *resp_pp_report_only = NULL;
    /* §7.4.5's computed type of the response. `computed_defined` is false for a fetch that did not load, which
       has no bytes to type; a response with no `Content-Type` has bytes and gets one. */
    MimeType computed;
    bool computed_defined = false;
    /* §7.1.3.2's `swapGroup`, once its arm has RUN — so the whole of the load below it is skipped. It is not a
       second copy of the predicate's answer: a load that swapped has no Document to create in this heap and no
       binding to move, and one flag is what keeps those two facts from being asked twice. */
    bool swapped = false;
    /* whether §7.4.5's response origin is this agent's — false sends the Document to a peer (the peer arm) */
    bool in_agent, framed_out;
    size_t body_len = 0;
    SandboxFlags final_flags, csp_flags;
    uint32_t doc, oid = 0;
    int orc;
    bool fetches, about;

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
    STEP_DISPATCH(NAV_LOAD_STAGES, s->hdr.stage, NAV_LOAD_ALGORITHM, JS_STEP_ABRUPT);

    STEP_ARM(NAV_LOAD_ABORT);
    if (!JS_IsNull(nav_load_arg(s, NAV_LOAD_ARG_SCRIPT_RESULT))) {
        nav_load_script_result(ctx, s, proxy);
        if (s->parse.load == NULL) return JS_STEP_DONE;
        STEP_GOTO(s->hdr.stage, NAV_LOAD_CREATE, &s->abort.fphase, NULL);
        STEP_JUMP(NAV_LOAD_CREATE);
    }
    /* The response task enters at the stage that reads its answer; the abort was the job task's. */
    if (nav_load_responded(s)) {
        STEP_GOTO(s->hdr.stage, NAV_LOAD_FETCH, &s->abort.fphase, NULL);
        STEP_JUMP(NAV_LOAD_FETCH);
    }
    /* Before the abort, since the navigable keeps its document. */
    if (!s->abort.queued) {
        JSValue to = concolic_is(nav_load_arg(s, NAV_LOAD_ARG_URL))
                         ? concolic_example_string(ctx, nav_load_arg(s, NAV_LOAD_ARG_URL))
                         : JS_DupValue(ctx, nav_load_arg(s, NAV_LOAD_ARG_URL));
        const bool refused = nav_load_refused(ctx, s, proxy, to);

        JS_FreeValue(ctx, to);
        if (refused) {
            window_proxy_navigation_ended(proxy, nav_load_navigation_id(ctx, s));
            return JS_STEP_DONE;
        }
    }
    /* §7.4.2.2 step 24.3, queued before step 24.9 populates the entry: the outgoing document's fetches, tasks and
       parser go before this navigation's own fetch is asked, so none of them is counted with it. A §7.4.3
       reload's outgoing document is aborted instead by §7.5.10 step 2 when §7.4.6.1 unloads it. Step 24.9's
       fetch runs in parallel, so the outgoing document's other tasks run until the response's task. */
    {
        int ar = document_abort_and_descendants_run(ctx, proxy, &s->abort, /*stopping*/ false, cb_result, out_cb, out_argc);

        if (ar > 0) return ar;
        if (ar < 0) return JS_STEP_ABRUPT;
        cb_result = JS_UNDEFINED;
    }
    STEP_GOTO(s->hdr.stage, NAV_LOAD_FETCH, &s->abort.fphase, NULL);
    STEP_JUMP(NAV_LOAD_FETCH);

    STEP_ARM(NAV_LOAD_FETCH);
    /* A later navigation of this navigable replaces this one (§7.4.2.2, §7.4.5: the ongoing navigation "is no
       longer navigationId"). Asked at both entries, so a superseded load neither fetches nor commits. */
    if (window_proxy_ongoing_navigation(proxy) != nav_load_navigation_id(ctx, s)) return JS_STEP_DONE;
    if (concolic_is(nav_load_arg(s, NAV_LOAD_ARG_URL)) && !concolic_example_present(nav_load_arg(s, NAV_LOAD_ARG_URL)))
        return nav_load_fetch_unaddressed(ctx, s, proxy);
    addr = document_address_example(ctx, nav_load_arg(s, NAV_LOAD_ARG_URL));
    /* Whether there is anything to fetch: an `about:` destination has no response, and a `data:` one is its own,
       which its peer is given (nav_stated_response). */
    about = strncmp(addr, "about:", 6) == 0;
    fetches = !about && strncmp(addr, "data:", 5) != 0;
    /* A `javascript:` URL would be sent as a request whose target is the program. navigable_navigate serves
       §7.4.2.2 step 21's arm, where every navigation converges, and navigable_create refuses one, so none may
       reach this job. */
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

    /* What CSP, Mixed Content and Port blocking say of this request was asked when the navigation began
       (navigation_request.h), and is asked of each redirect's target below. */
    if (fetches && !nav_load_responded(s)) {
        const uint32_t incoming = world_mint_doc(window_proxy_doc(proxy), /*next*/ true);
        char *op = nav_load_fetch_op(ctx, s, proxy, world_doc_name(incoming), addr, NULL);
        JSValue deliver = nav_load_response_closure(ctx, s, incoming, NULL);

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
    /* §7.4.5's create navigation params by fetching returns null for a network error (Fetch §2.2.6 "Responses"),
       so no Document is created and the navigable keeps the one it has. JS_NULL is that network error, and the
       trusted zone's refusal is delivered as one. Asked before any field of the response is read. */
    if (fetches && JS_IsNull(answer)) {
        window_proxy_navigation_ended(proxy, nav_load_navigation_id(ctx, s));
        JS_FreeCString(ctx, addr);
        return JS_STEP_DONE;
    }
    /* The zone stops at each redirect and states its target, which is requested only when the checks admit it. */
    if (fetches) {
        JSValue targetv = JS_GetPropertyStr(ctx, answer, "redirect");
        const bool redirected = !JS_IsUndefined(targetv);

        if (redirected) nav_load_redirected(ctx, s, proxy, addr, answer, targetv);
        JS_FreeValue(ctx, targetv);
        if (redirected) {
            JS_FreeCString(ctx, addr);
            return JS_STEP_DONE;
        }
    }
    /* A response of another origin never reaches this instance. The zone judges the response URL's origin, and
       for another one answers with that origin and the token of the response it holds (`peer`, `held`), which
       it gives the destination's own instance. The response decides, so a redirect away from this origin
       arrives here.

       Named residual. Not covered: that response's opener policy, so §7.1.3.2's swap for a cross-origin
       destination. Next diff builds: the zone enforcing §7.1.3.2 over its own load and stating the swap in this
       answer. Absence shows as: a COOP page opened cross-origin keeps its opener. */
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
            nav_load_to_peer(ctx, s, proxy, addr, origin_parse(peer), nav_load_sandbox_flags(ctx, s), held,
                             /*srcdoc*/ NULL, /*about_base*/ NULL);
            JS_FreeCString(ctx, held);
            JS_FreeValue(ctx, heldv);
            JS_FreeCString(ctx, peer);
            JS_FreeValue(ctx, peerv);
            JS_FreeCString(ctx, addr);
            return JS_STEP_DONE;
        }
    }
    /* §7.4.2.2's initiatorOriginSnapshot, as a handle, because §7.3.2.1 steps 3 and 4 return this record itself
       for an `about:` destination and a serialization would make a different origin. */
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
        {
            JSValue refv = JS_GetPropertyStr(ctx, answer, "referrer");
            const char *text = JS_ToCString(ctx, refv);

            DCHECK(JS_IsString(refv), "the zone answered a document load without the referrer its request had, or \"\"");
            CHECK(text != NULL, "navigable: OOM reading a document load's referrer");
            referrer = reclaim_strdup(text);
            CHECK(referrer != NULL, "navigable: OOM keeping a document load's referrer");
            JS_FreeCString(ctx, text);
            JS_FreeValue(ctx, refv);
        }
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
        /* Fetch §2.2.2's get joins repeated headers with ", ", which is how CSP §2.2 serializes a policy list. */
        resp_csp = header_list_get(&response_headers, "content-security-policy");
        resp_csp_report_only = header_list_get(&response_headers, "content-security-policy-report-only");
        resp_integrity = header_list_get(&response_headers, "integrity-policy");
        resp_referrer_policy = fetch_referrer_policy_of_response(&response_headers);
        /* The child's own response decides what its document may use (Permissions Policy §9.6). */
        resp_pp = header_list_get(&response_headers, "permissions-policy");
        resp_pp_report_only = header_list_get(&response_headers, "permissions-policy-report-only");
        /* The body as bytes, never decoded here: HTML §13.2.3.2 "Determining the character encoding" runs on
           them in nav_create. */
        if (!JS_IsUndefined(bodyv) && !JS_IsNull(bodyv)) body = fetch_body_bytes(ctx, bodyv, &body_len);
        /* §7.4.5's computed type (MIME Sniffing §7), computed here because it is a fact of this response, and
           only when there are bytes. */
        if (body) {
            document_load_computed_type(&computed, &response_headers, body, body_len);
            computed_defined = true;
        }
    }
    /* §7.4.5's create navigation params from a srcdoc resource: the response is the resource the job carries,
       with URL about:srcdoc and one `Content-Type` header. It is a load, and not navigable_realm's one-call
       form, because its parse is as long as the page's markup and must rest.

       The charset is stated, although §7.4.5 does not state it, because these bytes are JS_ToCString's UTF-8.
       Without it §13.2.3.2 would go on to the markup's own `<meta charset>` or the container document's
       encoding. `fetches` is false for this address, which leaves the embedder check unasked and takes the
       about base URL arm. */
    else if (nav_load_has_srcdoc(s)) {
        resource = nav_resource_string(ctx, nav_load_arg(s, NAV_LOAD_ARG_DOCUMENT_RESOURCE));
        CHECK(resource != NULL, "navigable: OOM taking §7.4.5's document resource off the load job");
        referrer = nav_srcdoc_referrer(ctx, s);
        body = (const uint8_t *)resource;
        body_len = strlen(resource);
        header_list_parse_field_lines(&response_headers, "Content-Type: text/html;charset=utf-8");
        document_load_computed_type(&computed, &response_headers, body, body_len);
        computed_defined = true;
    }
    /* The response's URL for a fetched destination, else the entry's. */
    dest_url = fetches ? resp_url : addr;
    /* §7.1.7's two candidates, which policy_container_determine_navigation_params chooses between. The
       inherited one is always present: §7.1.7 asks whether the initiator's container is null, never whether it
       holds policies. */
    DCHECK(JS_IsString(nav_load_arg(s, NAV_LOAD_ARG_CSP)) && JS_IsString(nav_load_arg(s, NAV_LOAD_ARG_SELF_ORIGIN)),
           "a document load carried no §7.1.7 POLICY CONTAINER for its initiator — the operation that enqueued "
           "it had a document, every document has a container, and §7.1.7 step 3 asks whether that container "
           "is null rather than whether it holds any policies; a load without one gives an `about:blank` "
           "destination an empty container of its own instead of the clone its creator's CSP travels in");
    /* The same container's embedder policy (§7.1.4): a clone moves every item. */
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
        /* §7.1.4's tokens, which this engine wrote at the enqueue, so one that names no value is a crash.
           Parsed outside the DCHECK, which release compiles out. */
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
    /* §7.1.7's integrity policy item. An empty text and no header are the same policy (SRI §3.8). */
    inherited = serialized_policy_container(inherited_csp, inherited_csp_report_only, inherited_self,
                                            inherited_ep, inherited_integrity, inherited_referrer_policy);
    /* §7.4.2.2's about base URL, the initiator's base URL, for an `about:` destination only (§2.4.3). */
    if (about) {
        /* The slot is tested and not its string, since JS_ToCString(JS_NULL) is "null", which parses as a URL. */
        DCHECK(JS_IsString(nav_load_arg(s, NAV_LOAD_ARG_ABOUT_BASE)),
               "§7.4.2.2 navigated to an `about:` destination with no INITIATOR base URL on the job — §7.4.5 "
               "takes the about base URL from the initiator, and without it every relative URL in the loaded "
               "Document resolves against `about:blank`, whose opaque path makes the parse FAIL");
        about_base = JS_ToCString(ctx, nav_load_arg(s, NAV_LOAD_ARG_ABOUT_BASE));
    }
    /* The new Document's top-level creation URL (HTML §8.1.3.1). Navigating a top-level traversable makes it
       the loaded document's address, by HTML §7.5.1 the response's. A nested navigable keeps the one it was
       created with, so an https document in an http page's frame is not a secure context. */
    tlu = window_proxy_is_top_level(proxy) ? nav_top_level_creation_url(dest_url, initiator)
                                           : window_proxy_top_level_url(proxy);
    DCHECK(tlu != NULL && *tlu,
           "a nested navigable was navigated with no top-level creation URL on its proxy — §7.4 gives every "
           "navigable one when it creates it, so a proxy without one was minted somewhere that did not");
    /* The final sandboxing flag set, the new Document's active one: §7.4.5's union of this navigable's snapshot
       flags (§7.4.2.1) with the CSP-derived flags of the container §7.1.7 chose. */
    /* §7.1.7's create a policy container from a fetch response. Here and not where the CSP is read, because step
       4's embedder policy depends on `tlu` (§7.1.4's obtain step 2 ignores the header in a non-secure context).
       Not initialized at the top of this frame, because its endpoints allocate and a resume re-enters there. */
    if (fetches)
        embedder_policy_obtain(&response_ep, &response_headers,
                               secure_context_url_potentially_trustworthy(tlu));
    else
        embedder_policy_init(&response_ep);
    /* The destination's URL record, for both algorithms below. `dest_url` is an absolute serialization, so it
       has no base, and a failure is this engine's serializer and parser disagreeing. */
    url_record_init(&dest);
    dest_parsed = url_parse(&dest, dest_url, strlen(dest_url), NULL);
    (void)dest_parsed;   /* parsed outside the DCHECK, which release compiles out */
    DCHECK(dest_parsed,
           "a document load's destination would not re-parse — it is either §4.4's own serializer's output from "
           "the enqueue or the URL the trusted zone reported the response arrived from, so a URL record that "
           "cannot be recovered from it is a parser and a serializer disagreeing about one string, and "
           "§7.3.2.1's determine the origin has no URL to answer over");
    /* CSP §2.2.2's self-origin is the origin of the response's URL, which differs from the origin determined
       below when a `sandbox` directive makes that one opaque. */
    response_self = origin_serialize_of_url(&dest);
    CHECK(response_self != NULL, "navigable: OOM stating CSP §2.2.2's self-origin for a navigation response");
    /* §2.2.2's pair for this load's own response: its policies and that self-origin, beside §7.1.4's item
       obtained just above. */
    response = serialized_policy_container(resp_csp, resp_csp_report_only, response_self,
                                           serialized_embedder_policy_of(&response_ep), resp_integrity,
                                           resp_referrer_policy ? resp_referrer_policy : "");
    /* §7.1.7's determine navigation params policy container, given the response's URL: whether that is local
       decides if the initiator's container is cloned. */
    policy = policy_container_determine_navigation_params(dest_url, response, inherited);
    csp_flags = policy_csp_derived_sandboxing_flags(policy.csp, policy.csp ? strlen(policy.csp) : 0);
    final_flags = nav_load_sandbox_flags(ctx, s) | csp_flags;
    /* §7.4.5's responseOrigin, by §7.3.2.1's determine the origin over the response's URL and the final flags,
       so it cannot be known before the response is. For an `about:` destination step 4 returns the initiator's
       record. */
    origin = origin_determine(&dest, (final_flags & SANDBOX_ORIGIN) != 0, initiator);
    /* Which instance the incoming Document belongs to. The server chooses it, by a redirect or a sandbox
       directive, so it is a branch. The peer arm is taken after §7.1.3.2's group switch, which takes precedence. */
    in_agent = child_in_this_agent(origin);
    /* A response that refuses to be framed leaves the frame an opaque document, as Chrome 159.0.8154.112 shows it, and its
       `load` fires. */
    framed_out = fetches && !window_proxy_is_top_level(proxy) &&
                 !nav_load_framing_admitted(ctx, proxy, &dest, resp_csp, &response_headers);
    if (framed_out) in_agent = false;
    /* §8.1.3.1's top-level origin, as `tlu` is chosen: this Document's for a top-level traversable, else the
       one the navigable was created with, which is what a cross-origin frame's permissions are keyed by. */
    tlo = window_proxy_is_top_level(proxy) ? origin : window_proxy_top_level_origin(proxy);
    /* §7.4.5 obtains and enforces an opener policy for a top-level traversable only. §7.1.3 step 2 returns the
       default for a non-secure context, judged by the top-level creation URL. */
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
            /* §7.1.3.2's swap: core/frame/browsing_context_group.c creates a top-level browsing context in a
               new group, which the host provisions as a second instance, and discards this one. This navigation
               then creates no Document here, and the navigable's binding does not move, which is what makes the
               opener's handle answer `closed`. */
            swapped = true;
            /* It carries this load's held response, because §7.1.3.2's swap is not a second act: it is this
               load, arriving at a host that must build its Document in another instance from the response it
               holds (it may not take bytes from an untrusted engine). Its marks are the running path's, the
               timeline whose Document this is (nav_path_marks). */
            {
                const NavMarks m = nav_path_marks();
                /* …and §7.4.2.2's sourceDocument, the document whose act the navigation is. */
                const char *swap_iss = JS_ToCString(ctx, nav_load_arg(s, NAV_LOAD_ARG_INITIATOR_DOCUMENT));

                const char *handling = JS_ToCString(ctx, nav_load_arg(s, NAV_LOAD_ARG_HISTORY_HANDLING));
                NavigableContainer ic;

                CHECK(swap_iss != NULL && handling != NULL, "navigable: OOM taking §7.1.3.2's sourceDocument off the load job");
                nav_job_container(ctx, s, &ic);
                browsing_context_group_swap(ctx, proxy, nav_load_navigation_id(ctx, s), dest_url, origin,
                                            final_flags, &ic, m.provenance, m.driven, m.pinned, swap_iss, held, handling);
                JS_FreeCString(ctx, handling);
                navigable_container_free(&ic);
                JS_FreeCString(ctx, swap_iss);
            }
        }
    }
    /* The peer arm: §7.1.3.2 kept the browsing context and §7.4.5's response origin is another agent's, so the
       incoming Document is built in a peer instance. The zone answered `peer` above for a response URL of
       another origin, so what reaches here is a response of this origin whose final sandboxing flags make its
       origin opaque. */
    if (framed_out)
        nav_load_to_peer(ctx, s, proxy, NAVIGATION_REQUEST_ERROR_URL, origin_determine(NULL, true, NULL),
                         nav_load_sandbox_flags(ctx, s), "-", /*srcdoc*/ NULL, /*about_base*/ NULL);
    else if (!swapped && !in_agent)
        nav_load_to_peer(ctx, s, proxy, dest_url, origin, final_flags, held, resource, about_base);
    /* Fetch §4.7 "HTTP-network fetch" stores a credentialed response's Set-Cookie before anything reads the
       response. The trusted zone hands this answer only the pairs whose URL is this agent's origin and routes
       every other pair to its own origin's instance, so they are this jar's whichever agent the Document is
       created in (a hop on this origin of a navigation that ends in a peer included). The write lands in the
       asking flow's COW delta, so no sibling flow sees it. */
    if (fetches)
        cookie_jar_receive_http_pairs(ctx, cookiesv);
    if (!swapped && in_agent) {
        /* §7.4.5 blocks the navigation when its response fails §7.1.4.2's embedder policy check. `fetches` is
           the test for a non-null reserved environment, which only the fetching constructor sets. The policy is
           the container's that the Document is created with, not the response's. After the swap, because a
           swapped navigation creates no Document here. */
        if (fetches) nav_check_embedder_policy_adherence(ctx, proxy, policy.embedder);
        if (fetches) {
            doc = nav_load_incoming(ctx, s);   /* the name the fetch stated */
            world_doc_adopt(doc);
        } else if (window_proxy_materialized(proxy)) {
            doc = world_mint_doc(window_proxy_doc(proxy), /*next*/ true);
            world_doc_adopt(doc);
        } else {
            doc = window_proxy_doc(proxy);   /* §7.4 minted and adopted it when it created the navigable */
        }
        /* The Document's address is §7.5.1's creationURL, the request's current URL, so after a redirect it is
           the last one. */
        /* §7.5.1's creation, whole: everything §7.4.5 determined is read in this one call, and what
           crosses into the next stage is the parse alone. This is a navigation, so the navigable takes the Document
           as its active one.
           Named residual. Not covered: §7.5.1 gives a navigated Document "navigation start time set to
           navigationParams's response's timing info's start time", and this load records no fetch timing, so the
           time origin is the moment the Document is created, later than the fetch began. Next diff builds: the
           load's fetch-start moment, read when the fetch is asked and carried on the job as a JS value. Absence
           shows as: a navigated document's performance.timeOrigin later than its own navigation's fetch. */
        lxb_html_document_t *created_dom = NULL;
        DocumentLoad *created_load = NULL;
        const char *handling = JS_ToCString(ctx, nav_load_arg(s, NAV_LOAD_ARG_HISTORY_HANDLING));

        CHECK(handling != NULL, "navigable: OOM reading a document load's history handling");
        JSContext *cctx = nav_create(ctx, doc, dest_url, tlu, origin, tlo, response_coop.value, handling, (const char *)body, body_len, &response_headers,
                                     computed_defined ? &computed : NULL,
                                     policy,
                                     serialized_response_permissions_policy(resp_pp, resp_pp_report_only),
                                     about_base, final_flags,
                                     /* A load that has a document resource creates an iframe srcdoc document
                                        (HTML §4.8.5 "The iframe element"). */
                                     /*is_iframe_srcdoc*/ resource != NULL, proxy, JS_UNDEFINED,
                                     &created_dom, &created_load, &s->entity);

        nav_load_state_address(cctx, s, proxy, dest_url, addr);
        /* A reload keeps the referrer, and the attack that opens its page again opens it from where it did before; a page
           it goes on to states none. */
        document_state_referrer(cctx, nav_load_of_reader(cctx, s) ? ""
                                      : document_attacker_opened(document_associated(cctx))
                                          ? document_referrer(document_associated(ctx)) : referrer ? referrer : "");
        session_history_document_navigated(cctx, handling);
        JS_FreeCString(ctx, handling);
        /* HTML §7.4.1.2 "Document state"'s resource onto the entry the realm builder has just minted, which
           §7.4.5 reads and §7.4.2.2 states before anything is populated; here the entry exists only once the
           realm does. It comes off this job's own slot, the bytes the parse is handed, so a reload re-parses
           them. Written before the parse, so no script of this document observes the entry without it. The
           slot is the question and never the string's length: `<iframe srcdoc="">` carries a real empty
           resource. */
        if (nav_load_has_srcdoc(s)) {
            JSValueConst markup = nav_load_arg(s, NAV_LOAD_ARG_DOCUMENT_RESOURCE);
            const char *entry_resource = nav_resource_string(ctx, markup);

            CHECK(entry_resource != NULL,
                  "navigable: OOM taking §7.4.1.2's document resource off the load job for its session history "
                  "entry");
            session_history_set_active_entry_resource(cctx, entry_resource);
            JS_FreeCString(ctx, entry_resource);
            /* The tree the parse builds is one world of an unknown srcdoc (core/dom/unknown_markup.h). */
            if (concolic_is(markup)) unknown_markup_note(cctx, lxb_dom_interface_node(document_associated(cctx)), markup);
        } else if (nav_load_posts(s)) {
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
    free(referrer);
    free(resp_referrer_policy);
    free(resp_pp);
    free(resp_pp_report_only);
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
    /* `body` points into `bodyv`, so `bodyv` is freed only after nav_create has copied the bytes. */
    JS_FreeValue(ctx, cookiesv);
    if (!JS_IsUndefined(heldv)) JS_FreeCString(ctx, held);
    JS_FreeValue(ctx, heldv);
    JS_FreeValue(ctx, bodyv);
    /* `dest_url` borrows one of these two. */
    free(resp_url);
    JS_FreeCString(ctx, addr);
    /* The document made above delays the `load` itself while it is parsed. A peer's is not made yet, and its
       provision's delivery ends the navigation. */
    if (in_agent) window_proxy_navigation_ended(proxy, nav_load_navigation_id(ctx, s));
    /* A flow parked at the next stage holds only the creation record: everything this frame owned is released.
       A load that swapped groups has no creation to finish. */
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
    case DOCUMENT_PARSE_SPIN:
        return JS_STEP_SPIN;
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

/* Enqueues §7.4 step 14's load as a task on the navigation and traversal task source (§7.4.2.2). A task may be
   queued with no owning flow, as it is for an `<iframe>` in the initial markup, and waits for the session to
   adopt it; a microtask may not, and would also run ahead of tasks already queued.

   `inherit_policy` is §7.1.7's clone of the initiating document's container: the creator's when §7.4 creates a
   navigable, the initiator's when §7.4.2.2 navigates one. It is always stated, even with no policies, because
   §7.1.7 asks only whether the container is null. */
/* `about_base` is §7.4.5's initiator base URL, or NULL for a destination that fetches. It is carried because
   the only document the job could ask is the one being replaced. */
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
                                     const char *document_resource, JSValueConst computed_resource,
                                     const PostResource *post, const char *request_referrer_policy,
                                     SandboxFlags target_sandbox_flags, bool form_submission,
                                     const char *history_handling, unsigned attackers)
{
    /* Sized by the slot list's last member, and every slot is assigned by name (NAV_LOAD_ARG_COUNT). */
    JSValueConst argv[NAV_LOAD_ARG_COUNT];
    JSValue fn, url, org, csp, self, about, res;
    JSValue coep, coep_endpoint, coep_ro, coep_ro_endpoint, integ, refpol, reqpol, initdoc, cspro, handling;

    DCHECK(g_nav_load_stepid >= 0, "a document load was enqueued before navigable_init registered its job");
    /* HTML §7.4.2.2 Beginning navigation: "Set the ongoing navigation for navigable to navigationId", which
       abandons any load of this navigable enqueued before it (js_nav_load_step). Every caller begins a
       navigation: a navigate, a reload, a create's first navigation and a fresh open. */
    const uint32_t navigation_id = window_proxy_set_ongoing_navigation(proxy);
    DCHECK(JS_IsString(address) || (concolic_is(address) && document_resource == NULL && about_base == NULL),
           "a document load was enqueued with an address that is neither bytes nor an unknown, or with an unknown "
           "beside a string resource or an about base URL, which only an `about:` destination of bytes carries");
    url = JS_DupValue(ctx, address);
    /* §7.4.2.2's initiatorOriginSnapshot, not the destination's origin, which the job determines from the
       response. A handle, because §7.3.2.1 steps 3 and 4 return this record itself. */
    DCHECK(origin != NULL, "a document load was enqueued with no §7.4.2.2 INITIATOR ORIGIN — every operation "
                           "that enqueues a load has a source document, and §7.3.2.1 steps 3 and 4 return that "
                           "document's origin record for an `about:` destination");
    /* Every document here has this agent's origin. Asserted because §7.3.2.1 inherits this one for an `about:`
       destination. */
    DCHECK(origin_same(origin, origin_agent()),
           "a document load was enqueued with an INITIATOR ORIGIN that is not this agent's — an instance is an "
           "origin-keyed agent cluster, so a document at another principal is another INSTANCE and its "
           "navigations are that instance's to begin (§7.4.2.2 queues them onto its event loop, not ours)");
    org = JS_NewUint32(ctx, origin_id(origin));
    CHECK(!JS_IsException(org), "the document-load job's origin could not be allocated");
    /* §7.1.7's container, item by item. A list with no policies is the empty string, since a null would say
       that there is no container. The self-origin goes as its serialization: only CSP §6.7.2.8's `'self'`
       comparison reads it, and an opaque origin matches nothing there. */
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
    /* §7.1.4's item, its values as the standard's tokens and not this enum's integers. */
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
    /* §7.1.7's integrity policy item, as header text; empty for a creator that states none. */
    integ = JS_NewString(ctx, inherit_policy.integrity_policy ? inherit_policy.integrity_policy : "");
    CHECK(!JS_IsException(integ), "the document-load job's inherited integrity policy could not be allocated");
    /* Its referrer policy, where "" is a stated policy and JS_NULL is none. */
    refpol = inherit_policy.referrer_policy ? JS_NewString(ctx, inherit_policy.referrer_policy) : JS_NULL;
    CHECK(!JS_IsException(refpol), "the document-load job's inherited referrer policy could not be allocated");
    DCHECK(about_base == NULL || *about_base,
           "a document load was enqueued with an EMPTY about base URL — §7.4.5's null is the absence of the "
           "value, which is what a destination that fetches has, and an empty string is neither");
    about = about_base ? JS_NewString(ctx, about_base) : JS_NULL;
    CHECK(!JS_IsException(about), "the document-load job's about base URL could not be allocated");
    /* §7.4.5 reads a document resource only for `about:srcdoc`, so the two must arrive together: the job takes
       the body from one slot and the address from another. Asserted here, where every caller converges. */
    DCHECK(document_resource == NULL || nav_address_has_prefix(ctx, address, "about:srcdoc"),
           "a document load was enqueued with §7.4.2.2's DOCUMENT RESOURCE on a destination that is not "
           "`about:srcdoc` — §7.4.5 \"Populating a session history entry\" reads a resource in exactly one "
           "constructor, create navigation params from a srcdoc resource, and that constructor states its own "
           "response's URL; a resource on any other address is a document body this load would hand to a frame "
           "whose origin, base URL and policy container were determined for somewhere else");
    /* The srcdoc constructor also takes the entry's about base URL, which §2.4.3 "Document base URLs" requires
       of an iframe srcdoc document. Every caller derives the base from the address, so the two agree today only
       by coincidence, and a missing one would abort later in core/dom/document.c. */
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
    /* JS_NULL for no resource, because `<iframe srcdoc="">` has a real, empty one. The slot is tested and never
       the string. */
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
        DCHECK(!concolic_is(computed_resource) || document_resource != NULL,
               "a document load carries the unknown its resource was computed from and no resource");
        res = concolic_is(computed_resource) ? JS_DupValue(ctx, computed_resource)
            : document_resource ? JS_NewString(ctx, document_resource) : JS_NULL;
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
    argv[NAV_LOAD_ARG_FORM_SUBMISSION] = JS_NewBool(ctx, form_submission);
    DCHECKF(!strcmp(history_handling, "push") || !strcmp(history_handling, "replace") ||
                !strcmp(history_handling, "reload"), "a document load handles the history by `%s`", history_handling);
    handling = JS_NewString(ctx, history_handling);
    CHECK(!JS_IsException(handling), "the document-load job's history handling could not be allocated");
    argv[NAV_LOAD_ARG_HISTORY_HANDLING] = handling;
    argv[NAV_LOAD_ARG_FIRST_URL] = JS_NULL;
    argv[NAV_LOAD_ARG_REDIRECT] = JS_NULL;
    argv[NAV_LOAD_ARG_INCOMING_DOCUMENT] = JS_NULL;
    argv[NAV_LOAD_ARG_ATTACKERS] = JS_NewUint32(ctx, attackers);
    argv[NAV_LOAD_ARG_SCRIPT_RESULT] = JS_NULL;
    fn = JS_NewStepClosure(ctx, g_nav_load_stepid, 0, COUNTOF(argv), argv);
    CHECK(!JS_IsException(fn), "the document-load job's callee could not be allocated");
    JS_EnqueueCallTask(ctx, fn, 0, NULL, TASK_SOURCE_NAVIGATION_AND_TRAVERSAL);   /* §7.4.2.2 step 24.3's task */
    JS_FreeValue(ctx, handling);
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

static void navigable_load_enqueue_computed(JSContext *ctx, JSValueConst proxy, const char *addr,
                                            const NavigationComputed *computed, const Origin *origin,
                                            SerializedPolicyContainer inherit_policy, const char *about_base,
                                            const char *document_resource, const PostResource *post,
                                            const char *request_referrer_policy, SandboxFlags target_sandbox_flags,
                                            bool form_submission, const char *history_handling, unsigned attackers)
{
    JSValue address = concolic_is(computed->url) ? JS_DupValue(ctx, computed->url) : JS_NewString(ctx, addr);
    uint64_t planned = window_proxy_planned_form_navigation(proxy);

    CHECK(!JS_IsException(address), "the document-load job's address could not be allocated");
    /* A cross-document navigation this navigable begins cancels the form submission scheduled into it, as Chrome
       155.0.8059.84 does (measured headless: after `form.submit()` into a frame, its `src`, a link, a `location`
       assignment or `reload()` loads alone, while a fragment navigation, or one whose navigate event is canceled,
       leaves the submission to navigate). The standard has no such step: the form's queued navigate would abort
       this one instead. */
    if (planned != 0) {
        JS_RemoveQueuedTask(JS_GetRuntime(ctx), (JSTaskHandle)planned);
        window_proxy_set_planned_form_navigation(proxy, 0);
    }
    nav_load_enqueue_address(ctx, proxy, address, origin, inherit_policy, about_base, document_resource,
                             computed->resource, post, request_referrer_policy, target_sandbox_flags, form_submission,
                             history_handling, attackers);
    JS_FreeValue(ctx, address);
}

static void navigable_load_enqueue(JSContext *ctx, JSValueConst proxy, const char *addr, const Origin *origin,
                                   SerializedPolicyContainer inherit_policy, const char *about_base,
                                   const char *document_resource, const PostResource *post,
                                   const char *request_referrer_policy, SandboxFlags target_sandbox_flags,
                                   const char *history_handling, unsigned attackers)
{
    static const NavigationComputed NONE = NAVIGATION_COMPUTED_NONE;

    navigable_load_enqueue_computed(ctx, proxy, addr, &NONE, origin, inherit_policy, about_base, document_resource,
                                    post, request_referrer_policy, target_sandbox_flags, /*form_submission*/ false,
                                    history_handling, attackers);
}

/* The serialized destination `addr` as the value the page computed it from: `computed` where its example is that
   serialization already, and otherwise §7.4.2.2's parse of it, a derivation. Undefined for a destination of bytes
   and for an `about:` one, which names no resource of the page's. Owned. */
static JSValue nav_computed_address(JSContext *ctx, JSValueConst computed, const char *addr)
{
    JSValue ex, at;
    const char *b;
    bool same;

    if (!concolic_is(computed) || !strncmp(addr, "about:", 6)) return JS_UNDEFINED;
    ex = concolic_example_string(ctx, computed);
    b = JS_ToCString(ctx, ex);
    CHECK(b != NULL, "navigation: OOM reading a computed destination's example");
    same = strcmp(b, addr) == 0;
    JS_FreeCString(ctx, b);
    JS_FreeValue(ctx, ex);
    if (same) return JS_DupValue(ctx, computed);
    at = JS_NewString(ctx, addr);
    CHECK(!JS_IsException(at), "navigation: OOM spelling a computed destination");
    return concolic_builtin_hook(ctx, computed, "encoding-parse", at);
}

/* §7.4.2.2's navigate for a navigable this agent holds: it resolves the destination and enqueues the load. The
   address is resolved here, against the navigating document (§8.1.3.2's API base URL) and not the target's,
   since when the job runs the only document left to ask is the one being replaced. `document_resource` is
   carried for the same reason. */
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

/* The address and origin that child_address answered, after Upgrade Insecure Requests' rewrite. */
static void nav_upgrade_address(JSContext *ctx, JSValueConst container, SandboxFlags flags, bool form_submission,
                                char **addr, const Origin **origin)
{
    char *up = navigation_request_upgrade(ctx, container, *addr, form_submission);
    bool parsed, is_javascript;

    if (up == NULL) return;
    free(*addr);
    *addr = NULL;
    parsed = child_address(ctx, up, flags, addr, origin, &is_javascript);
    CHECK(parsed && !is_javascript, "navigable: an upgraded address does not parse");
    free(up);
}

/* `handling` is §7.4.2.2's historyHandling: "auto" or "replace" as asked, or "push" once resolved for the navigate
   event. */
static JSValue nav_navigate_load(JSContext *ctx, JSValueConst proxy, const char *url, const char *document_resource,
                                 const NavigationComputed *computed, const PostResource *post,
                                 const char *referrer_policy, bool initial_insertion, bool form_submission,
                                 const char *handling)
{
    char *addr = NULL;
    const Origin *origin = NULL;
    /* §7.4.2.2 step 21's scheme test, from child_address. */
    bool is_javascript = false;
    int prov, driven;
    SandboxFlags target_flags;

    DCHECK(window_proxy_is(proxy), "something that is not a WindowProxy was navigated");
    /* Asked before anything is read off the navigable: a remote one's snapshot params, container and Document
       are its own instance's. */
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
    /* §7.4.2.2 step 21: a `javascript:` URL is queued as a global task that navigates to it (§7.4.2.3.2), and
       nothing is fetched. Every navigation comes through this function, so the branch is written once.
       §7.4.2.3.2's step 1, historyHandling "replace", is navigable_history_handling's. */
    if (is_javascript) {
        /* `addr` and not `url`, which core/html/hyperlink.c hands as a raw `href` such as `JavaScript:x()`. */
        javascript_url_navigate(ctx, proxy, addr, initial_insertion);
        free(addr);
        return JS_DupValue(ctx, proxy);
    }
    /* A navigable never materialized holds its initial about:blank, whose navigation is a replace. */
    if (!window_proxy_materialized(proxy)) handling = "replace";
    else if (strcmp(handling, "push") != 0)
        handling = navigable_history_handling(window_proxy_realm(ctx, proxy), addr, handling);
    /* Named residual. Not covered: an unknown address, which keeps its scheme. Next diff builds: the upgrade as a
       step of the unknown's derivation. Absence shows as: a frame navigated to `"http://" + x` under
       `upgrade-insecure-requests` recorded and loaded over http. */
    if (!concolic_is(computed->url)) {
        JSValue container = window_proxy_container(ctx, proxy);

        nav_upgrade_address(ctx, container, target_flags, form_submission, &addr, &origin);
        JS_FreeValue(ctx, container);
    }
    /* The destination's origin is not determined here. §7.4.2.2 only snapshots the initiator's, which the job
       carries, and §7.4.5 determines the destination's from the response's URL and flags, since a redirect or a
       sandbox directive changes it. */
    /* For an `about:` destination this parse and the job's must give the same record, the initiator's own,
       except under the sandboxed origin flag, which mints a new one each time. */
    DCHECK(strncmp(addr, "about:", 6) != 0 || (target_flags & SANDBOX_ORIGIN) || origin == origin_agent(),
           "§7.3.2.1's determine-the-origin answered something other than the INITIATOR's origin record for an "
           "`about:` destination — steps 3 and 4 return sourceOrigin ITSELF, and the load job re-runs the same "
           "algorithm over the same URL with the same source, so a second answer here means the two runs have "
           "come apart and the loaded Document would be cross-origin to the document that navigated it");
    /* §7.4.2.2 step 15's fragment navigation is the caller's to take (session_history_is_fragment_navigation),
       and asserted unreachable here: fetching a destination that differs only in its fragment would replace the
       Document whose script is running. `open(url, name)` at such an address does reach this, and needs its
       member to run §7.4.2.3.3 as a machine.

       Asked only of this realm's own navigable, because session history is per realm: for another navigable's
       it would answer about this one. */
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
    /* §7.4.2.2's about base URL, the initiator's, taken now for the reason the address is. */
    /* The provenance of the surface row is the running path's. */
    prov = engine_prov_of_running_path();
    driven = engine_driven_of_running_path();
    {
        JSValue address = nav_computed_address(ctx, computed->url, addr);
        NavigationComputed at = { address, computed->resource };

        navigable_record_destination(ctx, addr, address, post, prov, driven);
        /* §7.4.5's request, whose refusal is the end of the navigation or a network error. */
        {
            JSValue container = window_proxy_container(ctx, proxy);
            const bool nested = JS_IsObject(container);
            const NavigationRequestVerdict verdict = navigation_request_check(ctx, container, addr, form_submission);

            JS_FreeValue(ctx, container);
            if (verdict == NAVIGATION_REQUEST_CANCELED || (verdict == NAVIGATION_REQUEST_FAILED && !nested)) {
                JS_FreeValue(ctx, address);
                free(addr);
                return JS_DupValue(ctx, proxy);
            }
            if (verdict == NAVIGATION_REQUEST_FAILED) {
                free(addr);
                addr = reclaim_strdup(NAVIGATION_REQUEST_ERROR_URL);
                CHECK(addr != NULL, "navigable: OOM naming a refused navigation's error document");
                at = (NavigationComputed)NAVIGATION_COMPUTED_NONE;
                post = NULL;
                DCHECK(document_resource == NULL, "a srcdoc navigation, which makes no request, was refused");
            }
        }
        navigable_load_enqueue_computed(ctx, proxy, addr, &at, origin_agent(),
                                        serialized_policy_container_of(document_policy(ctx)),
                                        strncmp(addr, "about:", 6) == 0 ? document_base_url(ctx) : NULL,
                                        /* §7.4.2.2's `documentResource`, straight from the caller — §4.8.5's
                                           srcdoc arm is the only one that states it and every other navigation
                                           states null. */
                                        document_resource, post, referrer_policy, target_flags, form_submission,
                                        handling, /*attackers*/ 0);
        JS_FreeValue(ctx, address);
    }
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

/* Chrome refuses a document's navigation of a top-level traversable to a `data:` URL, where §7.4.2.2 loads it: in
   Chrome 159.0.8154.112 `location.href = "data:text/html,x"` leaves the page, and `open("data:text/html,x")` opens a
   window that keeps its about:blank. */
static bool nav_data_url_refused(JSValueConst proxy, const char *url)
{
    UrlRecord rec;
    bool data;

    if (url == NULL || !window_proxy_is_top_level(proxy)) return false;
    url_record_init(&rec);
    data = url_parse(&rec, url, strlen(url), NULL) && rec.scheme && !strcmp(rec.scheme, "data");
    url_record_free(&rec);
    return data;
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
static JSValue nav_navigate_unsuspended(JSContext *ctx, JSValueConst proxy, const char *url,
                                        const char *document_resource, const NavigationComputed *computed,
                                        const PostResource *post, const char *referrer_policy,
                                        bool initial_insertion)
{
    if (window_proxy_is(proxy) && nav_data_url_refused(proxy, url)) return JS_DupValue(ctx, proxy);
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
    return nav_navigate_load(ctx, proxy, url, document_resource, computed, post, referrer_policy, initial_insertion,
                             /*formSubmission*/ false, "auto");
}

JSValue navigable_navigate(JSContext *ctx, JSValueConst proxy, const char *url, const char *document_resource,
                           const PostResource *post, const char *referrer_policy, bool initial_insertion)
{
    static const NavigationComputed NONE = NAVIGATION_COMPUTED_NONE;

    return nav_navigate_unsuspended(ctx, proxy, url, document_resource, &NONE, post, referrer_policy,
                                    initial_insertion);
}

JSValue navigable_navigate_computed(JSContext *ctx, JSValueConst proxy, const char *url, const char *document_resource,
                                    const NavigationComputed *computed, const char *referrer_policy,
                                    bool initial_insertion)
{
    return nav_navigate_unsuspended(ctx, proxy, url, document_resource, computed, /*post*/ NULL, referrer_policy,
                                    initial_insertion);
}

/* See navigable.h. The load job's request is declined in nav_load_fetch_unaddressed. A navigable another instance
   holds is only recorded: that instance's load would be of no address either.
   Named residual. Not covered: what an address decides before the fetch — a parse failure (window.open's and
   Location's SyntaxError), a fragment navigation, about:blank, and an `<iframe>` nested in itself. Next diff builds:
   those questions forked over the unknown's string domain. Absence shows as: a page's catch around
   `location.assign(x)` never running for an unknown `x`. */
void navigable_navigate_unknown(JSContext *ctx, JSValueConst proxy, JSValueConst destination,
                                const char *referrer_policy)
{
    DCHECK(window_proxy_is(proxy), "a navigation to an unknown destination was asked of something that is no navigable");
    DCHECK(concolic_is(destination) && !concolic_example_present(destination),
           "navigable_navigate_unknown was given a destination with bytes or with an example — those have an "
           "address and navigate through navigable_navigate");
    DCHECK(navigation_sandboxing_allowed(ctx, proxy) != NAVIGATION_SANDBOXING_DISALLOWED,
           "§7.4.2.4 refuses a navigation whose caller has not asked it");
    endpoint_record(ctx, "GET", destination, NULL, 0, NULL, engine_prov_of_running_path(),
                    engine_driven_of_running_path(), EPD_NAVIGATION, FETCH_CREDENTIALS_UNPLACED);
    if (window_proxy_is_remote(proxy)) return;
    nav_load_enqueue_address(ctx, proxy, destination, origin_agent(),
                             serialized_policy_container_of(document_policy(ctx)), /*about_base*/ NULL,
                             /*document_resource*/ NULL, JS_UNDEFINED, /*post*/ NULL, referrer_policy,
                             nav_snapshot_sandbox_flags(ctx, proxy), /*form_submission*/ false,
                             /* An address with no example is no document's own. */ "push", /*attackers*/ 0);
}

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
    w->handling_replace = w->user_involvement = w->exceptions_enabled = w->ua_phase = w->form_submission = 0;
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
   string or the unknown it was computed from, or JS_NULL. */
static JSValue nav_resource_hold(JSContext *ctx, const char *document_resource, JSValueConst computed,
                                 const PostResource *post)
{
    JSValue pb, pt, pair;

    DCHECK(document_resource == NULL || post == NULL, "§7.4.2.2's documentResource was given two arms at once");
    if (document_resource != NULL) {
        if (concolic_is(computed)) return JS_DupValue(ctx, computed);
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
    JS_DefinePropertyValueUint32(ctx, pair, 0, pb, JS_PROP_C_W_E);
    JS_DefinePropertyValueUint32(ctx, pair, 1, pt, JS_PROP_C_W_E);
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

/* Whether a held destination is unknown and holds no example (NavigationComputed's `url` with no bytes). */
static bool nav_computed_unaddressed(JSValueConst url)
{
    return concolic_is(url) && !concolic_example_present(url);
}

/* §7.4.2.2 past step 6: the navigate event when owed (true, held by `w`), else the load (false, its answer in
   `*presult`). */
static bool nav_navigate_begin_allowed(JSContext *ctx, NavigableNavigateWork *w, JSValueConst proxy, const char *url,
                                       const NavigationComputed *computed,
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
    /* CSP's navigation type: only a form submission's navigate carries an entry list. */
    const bool form_submission = JS_IsObject(form_data_entry_list);

    if (url == NULL) {
        DCHECK(document_resource == NULL && post == NULL, "a navigation to an unknown address carries a resource");
        navigable_navigate_unknown(ctx, proxy, computed->url, referrer_policy);
        *presult = JS_DupValue(ctx, proxy);
        return false;
    }
    addr = window_proxy_is_remote(proxy) ? NULL : nav_event_destination(ctx, proxy, url);
    if (addr != NULL) tctx = nav_event_owed(ctx, proxy, addr);
    if (tctx == NULL) {
        free(addr);
        *presult = nav_navigate_load(ctx, proxy, url, document_resource, computed, post, referrer_policy,
                                     /*initialInsertion*/ false, form_submission, requested_handling);
        return false;
    }
    w->proxy = JS_DupValue(ctx, proxy);
    w->form_submission = form_submission;
    w->target_global = JS_GetGlobalObject(tctx);
    w->url = nav_computed_address(ctx, computed->url, addr);
    if (JS_IsUndefined(w->url)) w->url = JS_NewString(ctx, addr);
    w->referrer_policy = JS_NewString(ctx, referrer_policy);
    CHECK(!JS_IsException(w->url) && !JS_IsException(w->referrer_policy),
          "navigation: OOM holding a navigation's destination across its navigate event");
    w->resource = nav_resource_hold(ctx, document_resource, computed->resource, post);
    /* "Let navigationAPIStateForFiring be navigationAPIState if navigationAPIState is not null; otherwise,
       StructuredSerializeForStorage(undefined)": every caller here passes null. */
    CHECK(structured_serialize(ctx, JS_UNDEFINED, &undef) == 0, "navigation: undefined did not serialize");
    state = JS_NewArrayBufferCopy(ctx, undef.buf, undef.len);
    structured_data_free(ctx, &undef);
    CHECK(!JS_IsException(state), "navigation: OOM holding the serialization of undefined");
    {
        const char *handling = navigable_history_handling(tctx, addr, requested_handling);

        w->handling_replace = !strcmp(handling, "replace");
        navigate_event_fire_push_replace_reload_begin(tctx, &w->fire, handling,
                                                  w->url, /*is_same_document*/ false, /*classic_state*/ NULL, state,
                                                  user_involvement, source_element,
                                                  /* §7.4.2.2: "Let entryListForFiring be formDataEntryList if
                                                     documentResource is a POST resource; otherwise, null." */
                                                  post != NULL ? form_data_entry_list : JS_NULL);
    }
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
    static const NavigationComputed NONE = NAVIGATION_COMPUTED_NONE;

    return navigable_navigate_computed_begin(ctx, w, proxy, url, &NONE, document_resource, post, referrer_policy,
                                             requested_handling, user_involvement, source_element,
                                             form_data_entry_list, exceptions_enabled, presult);
}

bool navigable_navigate_computed_begin(JSContext *ctx, NavigableNavigateWork *w, JSValueConst proxy, const char *url,
                                       const NavigationComputed *computed,
                                       const char *document_resource, const PostResource *post,
                                       const char *referrer_policy, const char *requested_handling,
                                       UserNavigationInvolvement user_involvement, JSValueConst source_element,
                                       JSValueConst form_data_entry_list, bool exceptions_enabled, JSValue *presult)
{
    DCHECK(JS_IsUndefined(w->url), NAV_NAVIGATE_ALGORITHM " was begun twice over one work record");
    DCHECK(window_proxy_is(proxy), "something that is not a WindowProxy was navigated");
    DCHECK(!strcmp(requested_handling, "auto") || !strcmp(requested_handling, "replace"),
           "§7.4.2.2 was handed a NavigationHistoryBehavior its callers do not produce");
    DCHECK((url == NULL) == nav_computed_unaddressed(computed->url),
           "a navigation's destination has bytes exactly where the value it was computed from does");
    if (nav_data_url_refused(proxy, url)) {
        *presult = JS_DupValue(ctx, proxy);
        return false;
    }
    /* Step 6, over the snapshot step 2 took: sourceDocument is this realm's document. */
    switch (navigation_sandboxing_allowed(ctx, proxy)) {
    case NAVIGATION_SANDBOXING_ALLOWED:
        return nav_navigate_begin_allowed(ctx, w, proxy, url, computed, document_resource, post, referrer_policy,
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
    w->url = concolic_is(computed->url) ? JS_DupValue(ctx, computed->url) : JS_NewString(ctx, url);
    w->referrer_policy = JS_NewString(ctx, referrer_policy);
    CHECK(!JS_IsException(w->url) && !JS_IsException(w->referrer_policy),
          "navigation: OOM holding a navigation's operands across §7.4.2.4's transient activation question");
    w->resource = nav_resource_hold(ctx, document_resource, computed->resource, post);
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

        DCHECK(JS_IsString(w->url) || concolic_is(w->url),
               NAV_NAVIGATE_ALGORITHM " asked §7.4.2.4's question over a record nothing began");
        r = user_activation_transient_run(ctx, h, &w->ua_phase, &activated);
        if (r != 0) return r;
        if (!navigation_sandboxing_allowed_given_activation(ctx, activated))
            return nav_sandboxing_refused(ctx, w->exceptions_enabled, presult) ? JS_STEP_ABRUPT : 0;
        /* The operands move out of the record, which the event's begin refills. */
        proxy = w->proxy; url_v = w->url; refpol_v = w->referrer_policy; resource_v = w->resource;
        source = w->source_element; form_data = w->form_data;
        w->proxy = w->url = w->referrer_policy = w->resource = w->source_element = w->form_data = JS_UNDEFINED;
        url = nav_computed_unaddressed(url_v) ? NULL : document_address_example(ctx, url_v);
        refpol = JS_ToCString(ctx, refpol_v);
        CHECK(refpol != NULL, "navigation: OOM reading a navigation's operands");
        post = nav_post_view(ctx, resource_v, &post_view, parts);
        srcdoc = nav_resource_string(ctx, resource_v);
        {
            const NavigationComputed computed = { url_v, resource_v };

            owed = nav_navigate_begin_allowed(ctx, w, proxy, url, &computed, srcdoc, post, refpol,
                                              w->handling_replace ? "replace" : "auto",
                                              (UserNavigationInvolvement)w->user_involvement, source, form_data,
                                              presult);
        }
        if (srcdoc != NULL) JS_FreeCString(ctx, srcdoc);
        nav_post_release(ctx, post, parts);
        JS_FreeCString(ctx, refpol);
        if (url != NULL) JS_FreeCString(ctx, url);
        JS_FreeValue(ctx, proxy); JS_FreeValue(ctx, url_v); JS_FreeValue(ctx, refpol_v);
        JS_FreeValue(ctx, resource_v); JS_FreeValue(ctx, source); JS_FreeValue(ctx, form_data);
        if (!owed) return 0;
        /* The event's first entry runs the page's listeners, so it starts from the driver. */
        STEP_GOTO(w->stage, NAV_NAVIGATE_EVENT, &w->ua_phase, NULL);
        return JS_STEP_YIELD;
    }

    STEP_ARM(NAV_NAVIGATE_EVENT);
    DCHECK((JS_IsString(w->url) || concolic_is(w->url)) && JS_IsObject(w->target_global),
           NAV_NAVIGATE_ALGORITHM " was driven over a record nothing began");
    r = navigate_event_fire_run(realm_of_global(ctx, w->target_global), &w->fire, in, out_cb, out_argc, &proceed);
    if (r != 0) return r;
    if (!proceed) {                                     /* "If continue is false, then return." */
        *presult = JS_DupValue(ctx, w->proxy);
        return 0;
    }
    url = document_address_example(ctx, w->url);
    refpol = JS_ToCString(ctx, w->referrer_policy);
    CHECK(url != NULL && refpol != NULL, "navigation: OOM reading a navigation's destination");
    post = nav_post_view(ctx, w->resource, &post_view, parts);
    srcdoc = nav_resource_string(ctx, w->resource);
    {
        const NavigationComputed computed = { w->url, w->resource };

        *presult = nav_navigate_load(ctx, w->proxy, url, srcdoc, &computed, post, refpol, /*initialInsertion*/ false,
                                     w->form_submission, w->handling_replace ? "replace" : "push");
    }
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
    NavigationComputed computed = NAVIGATION_COMPUTED_NONE;
    const char *url, *refpol;
    bool owed;

    STEP_DISPATCH(NAV_DOOR_STAGES, hdr->stage, hdr->def->algorithm, JS_STEP_ABRUPT);

    STEP_ARM(NAV_DOOR_BEGIN);
    JS_FreeValue(ctx, cb_result);
    *presult = JS_UNDEFINED;
    navigable_navigate_start(w);
    DCHECK(argc == 5 && window_proxy_is(argv[0]) && (JS_IsString(argv[1]) || concolic_is(argv[1])) && JS_IsString(argv[2]) &&
           JS_IsNumber(argv[3]) && (JS_IsNull(argv[4]) || JS_IsObject(argv[4])),
           "§7.4.2.2's navigate door was called without its navigable, url, referrer policy, user involvement and "
           "source element — navigable_navigate_call is its one caller and states all five");
    CHECK(JS_ToUint32(ctx, &involvement, argv[3]) == 0, "navigation: a navigate door's involvement is no Number");
    DCHECK(involvement < USER_NAVIGATION_INVOLVEMENT_BROWSER_UI,
           "§7.4.2.2's navigate door was given a user navigation involvement its callers do not produce");
    if (concolic_is(argv[1])) computed.url = argv[1];
    url = nav_computed_unaddressed(argv[1]) ? NULL : document_address_example(ctx, argv[1]);
    refpol = JS_ToCString(ctx, argv[2]);
    CHECK(refpol != NULL, "navigation: OOM reading a navigate door's operands");
    /* A link's activation behaviour (§4.6.5's follow the hyperlink) navigates with exceptionsEnabled false. */
    owed = navigable_navigate_computed_begin(ctx, w, argv[0], url, &computed, /*documentResource*/ NULL,
                                             /*post*/ NULL, refpol, "auto", (UserNavigationInvolvement)involvement,
                                             argv[4], /*form_data_entry_list*/ JS_NULL, /*exceptionsEnabled*/ false,
                                             presult);
    JS_FreeCString(ctx, refpol);
    if (url) JS_FreeCString(ctx, url);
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
                            JSValueConst url, const char *referrer_policy, UserNavigationInvolvement user_involvement,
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
        argv[1] = JS_DupValue(ctx, url);
        argv[2] = JS_NewString(ctx, referrer_policy);
        argv[3] = JS_NewUint32(ctx, (uint32_t)user_involvement);
        argv[4] = JS_DupValue(ctx, source_element);
        CHECK(!JS_IsException(argv[2]), "navigation: OOM naming a navigate door's referrer policy");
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

/* HTML §7.4.3 "Reloading and traversing", reload a navigable (see navigable.h). It rests only at step 1.4's
   navigate event; steps 2-4 run no page code. */
#define NAV_RELOAD_STAGES(X)                                                                                \
    X(NAV_RELOAD_EVENT, "HTML §7.4.3 step 1 (fire a push/replace/reload navigate event at the navigation "   \
                        "API with navigationType \"reload\", isSameDocument false, destinationURL the "      \
                        "navigable's active session history entry's URL, and navigationAPIState that "       \
                        "entry's navigation API state), then steps 2-4")
enum { NAV_RELOAD_STAGES(JS_STEP_STAGE_ENUM) };
/* No step labels: this record's stage is a byte in the member that hosts it (core/frame/location.c), whose own
   list names the stage it rests under. */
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

/* Every owned value is named here, so there is no `release`. */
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
    /* HTML §7.4.3 steps 1.2 and 1.3: the active entry's navigation API state, since `reload()` passes null.
       Step 1.4's destinationURL is the same entry's URL, which is not always the Document's address. */
    w->url = session_history_active_entry_url(ctx);
    state = session_history_active_entry_navigation_state(ctx);
    /* Step 1.4, with a null classicHistoryAPIState. */
    navigate_event_fire_push_replace_reload_begin(ctx, &w->fire, "reload", w->url,
                                                  /*is_same_document*/ false, /*classic_state*/ NULL, state,
                                                  USER_NAVIGATION_INVOLVEMENT_NONE, /*source_element*/ JS_NULL,
                                                  /*form_data_entry_list*/ JS_NULL);
    JS_FreeValue(ctx, state);
}

/* §7.4.3 steps 2-4. The standard marks the entry's document state reload pending and applies the reload history
   step (§7.4.6.1), which repopulates the entry, deactivates the displayed Document and activates the new one.
   Here all of that is the document-load job, as it is for a cross-document navigate. Reload pending is not
   written, because only apply-the-history-step reads it. */

/* Named residual. Not covered: the entry a reload repopulates. The new Document's realm starts its session
   history with one entry, which is right only while the outgoing one has no other, as asserted below. Next diff builds:
   §7.4.6.1's cross-document arm in core/frame/session_history.c, with the reload appended to it. Absence shows
   as: a page that called `pushState` and then reloads loses its entries. */
static void nav_reload_enqueue(JSContext *ctx, const char *addr)
{
    JSValueConst proxy = document_window_proxy(ctx);

    DCHECK(window_proxy_is(proxy),
           NAV_RELOAD_ALGORITHM " ran in a realm whose Document has no navigable — §7.2.4's `reload()` returns "
           "at its own step 2 when the relevant Document is null, so a realm with no WindowProxy at all "
           "reached this past a check that was supposed to have stopped it");
    /* §7.4.6.1 treats a reload as done by the navigable itself, so the target is this realm's own and the
       initiator facts below are this document's. */
    DCHECK(!window_proxy_is_remote(proxy),
           NAV_RELOAD_ALGORITHM " was asked to reload a navigable whose ACTIVE DOCUMENT a PEER instance holds "
           "— §7.4.5's populate builds that Document, its policy container and its origin in the instance that "
           "holds the navigable, so this is a host route and not a load this agent can perform");
    /* §7.4.6.1's "let targetSnapshotParams be the result of snapshotting target snapshot params given
       navigable" is taken at the enqueue below (nav_snapshot_sandbox_flags), as navigable_navigate takes it. */
    DCHECK(session_history_entry_count(ctx) == 1,
           "§7.4.3's reload keeps the navigable's entries, and the Document this one loads starts a list of one, so the "
           "entries a page pushed are about to be discarded. Build the carry: the outgoing entries and the active one "
           "handed to session_history_install_document, as a cross-document navigation needs too");
    /* §7.4.5's initiator base URL and §7.1.7's initiator container are this document's own, because §7.4.6.1
       treats the navigable as navigating itself. Read at the enqueue, before the document is replaced. The
       provenance is the running path's, since a reload is the page's own act. */
    /* §7.4.5 takes the document resource from the entry, so a reload reads it there. The slot says whether there
       is one: `<iframe srcdoc="">` has an empty resource and an `about:blank` has none.

       Named residual. Not covered: the about base URL, which §7.4.5 also takes from the entry's document state and
       this reads off the document. The two differ only for an `about:` document with its own `<base href>`. Next
       diff builds: the about base URL in core/frame/session_history.c's document state, written where the resource
       is. Absence shows as: such a document's relative URLs resolve against a base that moves with each reload. */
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

        JSValue container = window_proxy_container(ctx, proxy);
        const NavigationRequestVerdict verdict =
            navigation_request_check(ctx, container, addr, /*formSubmission*/ false);
        const bool refused = verdict == NAVIGATION_REQUEST_FAILED && JS_IsObject(container);

        JS_FreeValue(ctx, container);
        CHECK(!JS_IsString(entry_resource) || resource != NULL,
              "navigable: OOM taking §7.4.1.2's resource off the entry §7.4.3's reload is re-populating");
        DCHECK(!refused || resource == NULL, "a srcdoc document's reload, which makes no request, was refused");
        if (refused || verdict == NAVIGATION_REQUEST_PROCEEDS)
            navigable_load_enqueue(ctx, proxy, refused ? NAVIGATION_REQUEST_ERROR_URL : addr, origin_agent(),
                                   serialized_policy_container_of(document_policy(ctx)),
                                   strncmp(addr, "about:", 6) == 0 ? document_base_url(ctx) : NULL,
                                   resource, post.content_type && !refused ? &post : NULL, entry_policy,
                                   nav_snapshot_sandbox_flags(ctx, proxy), "reload",
                                   document_attacker_opened(document_associated(ctx))
                                       ? NAV_LOAD_OPENED | document_url_nav(ctx) : 0);
        free(entry_policy);
        if (resource) JS_FreeCString(ctx, resource);
        if (post.content_type) JS_FreeCString(ctx, post.content_type);
        JS_FreeValue(ctx, post_type);
        JS_FreeValue(ctx, post_body);
        JS_FreeValue(ctx, entry_resource);
    }
}

/* The document-load job of a fresh open of this page, or of a page that reads its state where `reader`
   (core/frame/open_again.h), on this realm's own navigable.
   Its request states the running path's marks (nav_path_marks): the open is the attacker's act the tool
   performs, so its request is the tool's at egress. Its referrer policy is the attacker page's, which the
   zone's referrer derivation reads.
   Named residual. Not covered: the initiator is stated as this agent, as for a reload, where the attacker page's
   origin opened it. Next diff builds: ATTACKER_PAGE's origin record as the initiator once the open is hosted in
   its own browsing context group's instance. Absence shows as: a second load's request carrying same-origin
   initiator facts a real cross-site open does not send. */
void navigable_open_again_load(JSContext *ctx, const char *addr, bool reader)
{
    JSValueConst proxy = document_window_proxy(ctx);

    DCHECK(window_proxy_is(proxy) && !window_proxy_is_remote(proxy) && addr && strncmp(addr, "about:", 6) != 0,
           "a fresh open of the page was enqueued for a realm with no local navigable, or for no fetchable address");
    navigable_load_enqueue(ctx, proxy, addr, origin_agent(), serialized_policy_container_of(document_policy(ctx)),
                           NULL, NULL, /*post*/ NULL, REFERRER_ATTACKER_POLICY, nav_snapshot_sandbox_flags(ctx, proxy),
                           "replace", reader ? NAV_LOAD_READER : NAV_LOAD_OPENED | DOCUMENT_URL_NAV_ALL);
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
    /* Step 1.4, driven. A resume continues inside its own record and repeats none of this algorithm. */
    r = navigate_event_fire_run(ctx, &w->fire, in, out_cb, out_argc, &proceed);
    if (r != 0) return r;
    /* Step 1.5: a canceled reload returns as a completed one does. */
    if (!proceed) return 0;
    addr = document_address_example(ctx, w->url);
    nav_reload_enqueue(ctx, addr);
    JS_FreeCString(ctx, addr);
    return 0;
}

/* HTML §7.3.1.7 "Navigable target names", the keyword targets. `_blank` creates a navigable, so it answers
   JS_UNDEFINED; the others answer an existing one. */
/* §7.3.1.7's search for a navigable by name. It looks down the document tree, read from the tree at each ask so
   that the answer is this flow's, and across the browsing context group, whose list holds the top-level
   traversables this agent opened, since a page may drop the handle `open()` returned.

   The group's list is a JS Array so that the delta captures its writes: a navigable one arm opened is invisible
   to its sibling. "Familiar with" holds for everything found, because every navigable in this instance is same
   origin. Nothing is materialized: a navigable with no realm holds about:blank, which has no iframes. */
static JSValue g_group = JS_UNDEFINED;   /* the browsing context group's top-level traversables (baseline) */
/* The navigables this instance was rooted in whose §7.3.1.3 parent is a peer's: the roots of this agent's subtrees
   that no walk from a top-level traversable reaches, since the walk does not descend through a navigable whose
   document another instance holds. The root's is listed at the baseline and a joined document's in each timeline
   that took it (navigable_root_take). */
static JSValue g_peer_parented = JS_UNDEFINED;

/* Every navigable reachable from `root`, root first, as an Array of WindowProxy (owned), in HTML §7.3.1.5
   "Related navigable collections" order. That is depth-first pre-order, a container's whole subtree before the
   next container, and callers rely on parents coming before children. Children are pushed in reverse so they
   pop in tree order.

   Iterative, because the page chooses the depth. Only a value that is no WindowProxy and a closed navigable are
   left out; each caller filters the rest. Nothing is materialized: a navigable with no realm has no children,
   and a peer's has none here, so window_proxy_realm is never asked about one. */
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

            /* Before the realm is asked for, which crashes for a peer's. */
            DCHECK(!window_proxy_is_remote(proxy),
                   "a navigable this agent does not hold answered as materialized — the walk would descend "
                   "into a peer's document out of this heap");
            realm = window_proxy_realm(ctx, proxy);
            DCHECK(realm != NULL, "a materialized navigable answered with no realm — window_proxy_materialized "
                                  "is what says one is there to answer with");
            iframe_child_navigables_append(ctx, realm, stack, &ntop, /*last_first*/ true);
        }
        nav_list_put(ctx, out, nout++, proxy);   /* the list takes this reference */
    }
    JS_FreeValue(ctx, stack);
    return out;
}

/* §7.3.1.7's find a navigable by target name: the first match in nav_preorder's order. A navigable with no realm is
   a candidate, because its name is on the navigable; skipping it would open a second window under a taken name. */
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
   still receives one list in one order. */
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

/* See navigable.h. The order is nav_preorder's; the filter and the roots are this function's.

   The roots are every top-level traversable of the group, the asking document's first and never twice, because
   the callers ask about the agent: its one event loop's document list, timers and load lifecycles include a
   popup's. A navigable with no realm is left out. */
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

/* §7.3.1.7 matches its four keywords ASCII case-insensitively. Not strcasecmp, which uses the locale. `keyword`
   is already lower case. */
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

/* §7.3.1.7's find a navigable by target name, for this navigable. Of the two lists step 3 allows, this engine
   takes « traversable, currentNavigable », and step 6 walks it in reverse: this navigable's own subtree, then
   the traversable's tree, then the group's other pages. The first match wins. */
static JSValue navigable_choose_name(JSContext *ctx, const char *name)
{
    JSValueConst self = document_window_proxy(ctx);
    /* The traversable by the tree relation, never §7.2.2.4's `top` getter, which answers a Window for a
       top-level document and null for a destroyed navigable. */
    JSValue top = window_proxy_top_navigable(ctx, self);
    JSValue hit;
    uint32_t i, n = 0;
    JSValue len;

    /* Steps 4-6 answer three of the keywords and step 7 excludes `_blank`, so none reaches the search. */
    DCHECK(!target_name_is(name, "_self") && !target_name_is(name, "_parent") &&
           !target_name_is(name, "_top") && !target_name_is(name, "_blank"),
           "§7.3.1.7's find-a-navigable-by-target-name was asked for one of the four reserved keywords — the "
           "rules for choosing a navigable consume all four before the search, so a keyword here means a "
           "navigable can be given a name the spec never lets it answer to");
    /* §7.3.1.7 compares target names for EQUALITY. Only the four keywords above are matched ASCII
       case-insensitively, so nav_find_in_tree's strcmp is the spec's own comparison and not an oversight. */
    hit = nav_find_in_tree(ctx, self, name);
    /* For a top-level document the two trees are one. */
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

/* A top-level traversable joins the group. A child does not, since its parent's tree already reaches it. */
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

/* §7.3.1.7 steps 4-6, the three keywords that answer an existing navigable. `_blank` is step 8's to create. Any
   other name with a leading underscore is an ordinary one, searched for and given to the navigable created. */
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
        /* The tree relation, not the `parent` getter, which answers null for a destroyed navigable.
           JS_UNDEFINED at the top of the tree is step 5's "currentNavigable otherwise". */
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
                         const char *referrer_policy, bool form_submission)
{
    DCHECK(post == NULL || (url != NULL && document_resource == NULL),
           "a navigable was created with a POST resource and no destination to navigate with it, or beside a "
           "srcdoc resource — §7.4.2.2's documentResource is one of the two arms or null");
    const PolicyContainer *creator_container = document_policy(ctx);
    /* §7.1.7's clone of the creator's container, serialized once for the local navigable's WindowProxy, §7.4
       step 14's load and the notice to a peer, so that all three agree. It is the creator's, whose self-origin
       an inherited policy resolves `'self'` against. */
    SerializedPolicyContainer creator_policy;
    /* The provenance of this create's load, read once for a cross-origin child's notice, an auxiliary
       navigable's notice and the surface row. A same-origin child's load is a job and states its own path's
       (nav_path_marks). An `<iframe>` in the initial markup is created with no running flow, for which the
       answer is `derived`.

       Named residual. Not covered: a cross-origin child's request made at §7.4.2.2 step 24's moment, since the
       notice asks the zone to load it on the creating path. Next diff builds: the child's first navigation as a
       job, as the same-origin arm does. Absence shows as: timelines forked between an `<iframe>`'s insertion
       and its load share one child Document. */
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
    /* §7.1.5's creation sandboxing flags. A child's are its element's iframe flags with this document's active
       set. An auxiliary navigable has no embedder, so its are the popup flags, taken from the opener only when
       the propagate flag is set, which `allow-popups-to-escape-sandbox` clears. */
    SandboxEmbedder embedder;
    SandboxFlags creation_flags;
    uint32_t child;
    JSValue proxy;
    char *op;
    /* §7.3.1.3's PARENT, in the form a navigable crosses an instance boundary in — filled only on the arm that
       emits the notice, because that is the only arm where a navigable's tree has to be described to someone
       who cannot see it. */
    char *parent_id = NULL, *opener_id = NULL;
    /* Permissions Policy §9.5's answer for this container, as text for a peer, which has no element to ask. */
    char *container_policy = NULL;
    /* HTML §3.1.3 "Ancestor origins"' list for this navigable, for a peer, which has neither the parent
       Document nor its origin record. */
    char *ancestor_origins = NULL;
    /* And HTML §15.3.2's container frame element margins for that navigable, on the same arm: the attributes
       are on the element in this heap. */
    char *frame_owner = NULL;
    /* §7.1.5's creation flags as text for a peer, which has neither the element nor this document's set. */
    char *sandbox_flags = NULL;
    /* §7.3.2.1: the embedder's top-level creation URL for a child, about:blank for an auxiliary navigable. Read
       from this realm, which is the embedder's. */
    JSValue creator_tlu = realm_top_level_creation_url(ctx);
    const char *creator_tlu_s = JS_ToCString(ctx, creator_tlu);
    const char *tlu;
    /* §7.3.2.1's top-level origin: the embedder's for a child, and for an auxiliary navigable the origin of its
       initial about:blank. It is not the origin of `tlu`, since about:blank's own would be a new opaque one and
       a popup's permission key would differ from its opener's. */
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
    /* §7.3.1.3 creates a child navigable from an element and §7.3.1.7 step 8 an auxiliary one from none, so the
       two arguments are one fact. */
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
    /* A navigable created at its destination, §4.8.5's child or a noopener traversable, has no active document
       yet for §7.4.2.3.2 to evaluate a `javascript:` URL in. An `<iframe src="javascript:…">` is created with
       its about:blank and then navigated (core/html/html_iframe.c).

       Named residual. Not covered: `open("javascript:…", "_blank", "noopener")`. Next diff builds: that
       traversable created with its about:blank and then navigated, with the nested peer arm the load job names.
       Absence shows as: this DCHECK. */
    DCHECK(!destination_is_javascript,
           "a navigable created at its destination was given a `javascript:` URL — §7.4.2.3.2 evaluates one in "
           "the target's active document, which a navigable created this way does not have yet. Create it "
           "holding its initial about:blank and navigate it (navigable_navigate's scheme branch)");
    nav_upgrade_address(ctx, container, creation_flags, form_submission, &addr, &origin);
    /* Before the agent split, so a same-origin and a cross-origin destination are one row kind. */
    navigable_record_destination(ctx, addr, JS_UNDEFINED, post, prov, drives);
    /* §7.4.5's request for the navigation the create folds in. One that does not happen leaves the navigable at its
       initial about:blank, and a refused frame is created at its error document. */
    {
        const NavigationRequestVerdict verdict = navigation_request_check(ctx, container, addr, form_submission);

        if (verdict != NAVIGATION_REQUEST_PROCEEDS) {
            bool parsed;

            DCHECK(document_resource == NULL, "a srcdoc navigation, which makes no request, was refused");
            free(addr);
            addr = NULL;
            post = NULL;
            parsed = child_address(ctx, is_child && verdict == NAVIGATION_REQUEST_FAILED ? NAVIGATION_REQUEST_ERROR_URL
                                                                                         : NULL,
                                   creation_flags, &addr, &origin, &destination_is_javascript);
            CHECK(parsed && addr != NULL, "navigable: OOM naming a refused navigation's document");
        }
    }
    /* Named from the creating document, not the instance root, since one agent holds many documents that create
       children. */
    child = world_mint_doc(document_doc(ctx), /*next*/ false);
    /* A child navigable's `parent` is this Window and it has no opener. An auxiliary one is its own top, linked
       back only by `opener`. */
    /* A noopener traversable is created "given null" (§7.3.1.7 step 8.3.7), so it is in a new browsing context
       group, an agent cluster of its own whatever its origin, which changes what the new navigable may reach. */
    if (child_in_this_agent(origin) && (is_child || !(feat && feat->noopener))) {
        /* A same-origin document is a second realm in this heap and not a second instance, because live nodes
           and closures cross between the two. */
        world_doc_adopt(child);   /* this agent holds it */
        /* §7.2.2.4's `parent` and `opener` are WindowProxies, so both are the creator's own proxy and never its
           global. */
        /* With `noopener` the link is never made (§7.4). */
        /* Created with the initial about:blank, which step 14 then navigates away from. The destination is
           never recorded as this navigable's address: a read before the load job ran would build the
           destination early, and the job would load it again. */
        /* The origin is the initial about:blank's, which is the creator's. The destination's goes with the load. */
        /* §7.3.2.1's inherited opener policy: when the creator is same origin with its own top-level origin,
           its top-level document's policy, which is then a document of this instance unless the nesting passes
           through another origin (a crash in window_proxy_opener_policy). Otherwise `unsafe-none`.

           Named residual. Not covered: a cross-origin child's initial about:blank, whose peer starts at
           `unsafe-none`. Next diff builds: this policy as a field of the notice. Absence shows as: a popup that
           a cross-origin frame opens before it navigates does not inherit its creator's policy. */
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
                                 /* The clone of the creator's container, as a peer gets it. Taken now, because
                                    a child with no address gets its realm later, from whichever same-origin
                                    document first reads through it. */
                                 creator_policy,
                                 /* §7.3.2.1's creatorBaseURL, the initial about:blank's about base URL, taken
                                    now for the same reason. It is the base URL and not the address, which a
                                    `<base href>` makes different. */
                                 document_base_url(ctx),
                                 /* §8.1.3.1's top-level creation URL, taken now for the same reason. */
                                 is_child ? tlu : nav_top_level_creation_url(tlu, origin_agent()),
                                 /* Its top-level origin. */
                                 tlo,
                                 is_child ? document_window_proxy(ctx) : JS_UNDEFINED,
                                 (is_child || (feat && feat->noopener)) ? JS_NULL
                                                                        : document_window_proxy(ctx));
        CHECK(!JS_IsException(proxy), "a navigable's WindowProxy could not be allocated");
        /* Chrome 159.0.8154.112: created for `about:blank` with a fragment, the document has no referrer, where every other
           initial about:blank has its creator's URL (fixture/docreferrer.h). */
        if (addr != NULL && strchr(addr, '#') != NULL && url_matches_about_blank(ctx, addr)) window_proxy_no_creator_url(proxy);
        /* Read back where it was written: §7.2.2.5's six BarProps answer from it. */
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
        /* §7.4 step 14, as a job (js_nav_load_step). A navigable whose destination is not `about:` always
           enqueues it, whether or not anything reads the navigable, because its scripts must run.

           A navigable with no address enqueues nothing. It holds its about:blank, which has no scripts and is
           built when something first reads through the proxy; building every one at its create would fill the
           heap, since a frontier runs one `open()` per flow. */
        /* `about:srcdoc` has content, its resource, so it is loaded. */
        if (strncmp(addr, "about:", 6) != 0 || document_resource != NULL)
            /* the creator's container */
            /* A srcdoc document's about base URL is this document's base URL, which §2.4.3 requires, since
               `about:srcdoc` cannot be a base. */
            navigable_load_enqueue(ctx, proxy, addr, origin, creator_policy,
                                   strncmp(addr, "about:", 6) == 0 ? document_base_url(ctx) : NULL,
                                   document_resource, post, referrer_policy, creation_flags, "replace", /*attackers*/ 0);
    } else {
        /* A srcdoc frame reaches this arm only when `sandbox` makes its origin opaque: §7.3.2.1 step 1 comes
           before the step that gives about:srcdoc its creator's origin, and an opaque origin is its own agent
           cluster (§8.1.2.2). Its peer can derive neither the document resource nor the about base URL (§7.4.5,
           §2.4.3), so both cross, and the base URL's presence is what says that the document is an iframe srcdoc
           document. */
        DCHECK((document_resource != NULL) == !strcmp(addr, "about:srcdoc"),
               "a navigable created in a peer instance has a document resource and an address that disagree on "
               "whether it holds an iframe srcdoc document");
        DCHECK(document_resource == NULL || is_child,
               "an auxiliary navigable was created with a document resource, which only an iframe's srcdoc gives");
        /* The notice. A child navigable's peer is told: its document's name and the creator's, for routing; its
           address and origin; its parent (§7.3.1.3); Permissions Policy §9.5's answer for its container; and
           the clone of the creator's policy container (§7.3.2.1), as text and self-origin. */
        /* §8.1.3.1's top-level creation URL, which the peer cannot derive: from its own address it would call
           an https document in an http page a secure context. */
        /* The origin as its serialization. Documents that share one opaque origin share an instance, so an
           opaque origin on the other side is same origin with nothing here. */
        /* A CSP list is its policies and a self-origin (CSP §2.2 "Policies"), so both cross. An inherited
           `'self'` matches the creator's origin and never the child's address. The self-origin is always
           present, even with no policies, and its presence is what tells the peer that there is a container. */
        DCHECK(serialized_policy_container_exists(creator_policy),
               "§7.3.2.1's clone of the creator's policy container was about to cross to a peer instance with "
               "no CSP §2.2 SELF-ORIGIN — every container this engine builds has one (policy_container_new "
               "requires it), so an absent one is a creator whose container was built somewhere that did not "
               "state it, and the peer would resolve `'self'` against its own address instead");
        /* §7.1.5's creation flags, which are not an item of the container. The peer needs them as §7.4.2.1's
           target snapshot params: it can compute the CSP-derived half of its final flags from its response, and
           this half from nowhere else. They cross as the standard's flag names joined by commas, since the
           names contain spaces (sandboxing.h). */
        sandbox_flags = sandbox_flags_serialize(creation_flags);
        CHECK(sandbox_flags != NULL,
              "navigable: OOM stating §7.1.5's creation sandboxing flag set for a peer instance");
        /* sandbox_flags_serialize asserts, per flag name, that there is no tab. */
        /* §7.1.4's item of the creator's container, its values as the standard's tokens. A `report-to` endpoint
           cannot hold a tab: RFC 8941 §3.3.3 "Strings" allows only printable ASCII. */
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
        /* The parent (§7.3.1.3 "Child navigables"), without which the peer's navigable would be a top-level
           traversable by definition. It is not the creator, which is the routing fact and which an auxiliary
           navigable has too. It crosses as a navigable identity (core/frame/remote_object.h's 'W' record),
           because the peer must mint a proxy for it, and `u` states that there is none. It is this document,
           since §7.3.1.3 runs in the embedder's realm. */
        /* Permissions Policy §9.5's result for this navigable. Both of its arguments, the element and the
           child's origin, are here, so the algorithm runs here once and its answer crosses. An auxiliary
           navigable has no container and is sent a word that says so, since for a null container §9.7 step 1
           enables every feature. */
        /* HTML §3.1.3 "Ancestor origins"' list for this child. Its inputs, the parent Document's list and
           origin record and the container element, are here, and an origin record does not survive
           serialization, so the result crosses. An auxiliary navigable has no container document and its list
           is empty, which the record states in a word of its own. */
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
        /* The record's fields, in navigable_notice.h's order. No token's grammar allows a tab, which
           engine_notice_build asserts, and the creator's two CSP texts are base64. The provenance tells the
           zone whose path chose the address. */
        /* HTML §7.3.1.7 "the rules for choosing a navigable": with `noopener` the new top-level traversable is
           created given a null opener, which §7.3.2.1 "Creating browsing contexts" builds in a new browsing
           context group; a child and an auxiliary navigable with an opener are in this document's group. The
           same fact decides whether the peer holds a WindowProxy for this document (below), and it crosses on
           the notice because the zone keys an instance on (group, origin). */
        const bool peer_in_creator_group = is_child || !(feat && feat->noopener);
        /* CSP §2.2's list, its enforce and its report policies as the creator's container holds them. */
        char *policy_b64 = nav_notice_base64(creator_policy.csp);
        char *policy_report_only_b64 = nav_notice_base64(creator_policy.csp_report_only);
        NavStatedResponse stated;
        char clock[ENGINE_CLOCK_TOKEN_CAP];
        /* HTML §7.4.5 step 6's POST resource of the create's own navigate, for the zone's load of `addr`. */
        char *post_b64 = NULL;

        nav_stated_response(addr, document_resource, document_resource ? document_base_url(ctx) : NULL, &stated);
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
            [NAVIGABLE_CREATE_ABOUT_BASE_URL] = stated.about_base,
            [NAVIGABLE_CREATE_STATED_TYPE] = stated.type_b64,
            [NAVIGABLE_CREATE_STATED_BODY] = stated.body_b64,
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
        nav_stated_response_free(&stated);
        free(post_b64);
        free(parent_id);
        free(opener_id);
        free(container_policy);
        free(ancestor_origins);
        free(frame_owner);
        free(sandbox_flags);
        /* Through window_proxy_for_document, which records the proxy, so that a peer naming this navigable
           later resolves to the same one. */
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
    /* §7.3.1.3's "Set element's content navigable to navigable", the navigable's half; the element's is
       core/html/html_iframe.c's. For both arms, because an element here presents a cross-origin child too. No
       program runs between the mint and this. */
    if (is_child) window_proxy_set_container(ctx, proxy, container);
    JS_FreeCString(ctx, creator_tlu_s);
    JS_FreeValue(ctx, creator_tlu);
    free(addr);
    return proxy;
}

/* The navigable an instance is rooted in, which its creator made elsewhere. See navigable.h. */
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

/* That navigable's container, an element in the creating instance. See navigable.h. A remote parent and a
   container are one fact (§7.3.1.3), so each is asserted against the other: a remote parent with no container
   would take Permissions Policy §9.7 step 1, which enables every feature. */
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
    /* No container is recorded by writing nothing, since the slot is already JS_NULL. */
    if (permissions_policy_serialized_has_container(container_policy))
        window_proxy_set_remote_container(proxy, container_policy);
}

/* That navigable's ancestor origins (HTML §3.1.3), composed by the instance that holds its ancestors. See
   navigable.h. Empty exactly when there is no remote parent, which is asserted. A separate call, because the
   list is the document's and is read when that is created; an install without it crashes. */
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
    /* No ancestors is recorded by writing nothing: core/dom/document.c reads the slot only when the parent is
       remote. */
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

/* HTML §7.3.1.7's rules for choosing a navigable, for `window.open` (§7.2.2.1) and for following a hyperlink
   (§4.6.5), which take `noopener` from a features string and from `rel`. `feat` carries the popup decision and
   `noopener`.

   Steps 4-6 come first, whatever `noopener` is: it guards only step 7's search. So `open(url, "_self",
   "noopener")` navigates this navigable. An empty target is `_self` here (step 4), and §7.2.2.1 maps "" to
   `_blank` before applying these rules. Navigating the chosen navigable is the caller's, because the two
   differ: §7.2.2.1 step 16.1 does it only for a non-null URL and §4.6.5 always (navigable.h's WindowType). */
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

    /* §4.2.3's get an element's target turns a name that holds both a tab or newline and a `<` into `_blank`,
       so such a name from an element never went through it. `window.open` may pass one, which is why the source
       element is asked. Asserted here, where every route converges. */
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
                              const char *referrer_policy, bool form_submission)
{
    const char *name = target ? target : "";
    /* Step 8.3.4.1's `noopener`, on this algorithm's own copy of the features. */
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
    /* §7.3.1.7 step 8.3.4: when this document's opener policy is `same-origin` or `same-origin-plus-COEP` and
       its origin is not its top-level origin, set noopener (8.3.4.1), name `_blank` (8.3.4.2) and windowType
       `new with no opener` (8.3.4.3). With no header the policy is `unsafe-none` and nothing changes.

       Each goes where its reader is: windowType to §7.2.2.1 step 17, the name to step 8.3.6, noopener to the
       create. `noopener` is set on a copy, because §7.2.2.1 passes it to these rules by value and reads its own
       variable again in steps 16.2 and 18. The top-level origin is the environment's own field (§8.1.3.1,
       window_proxy_top_level_origin), which for a cross-origin child is its top's and cannot be derived from
       the top-level creation URL. */
    {
        JSValueConst self_proxy = document_window_proxy(ctx);
        OpenerPolicyValue coop = window_proxy_opener_policy(self_proxy);

        if ((coop == OPENER_POLICY_SAME_ORIGIN || coop == OPENER_POLICY_SAME_ORIGIN_PLUS_COEP)
            && !origin_same(origin_agent(), window_proxy_top_level_origin(self_proxy))) {
            if (feat) coop_severed = *feat;   /* 8.3.4.1, on the copy */
            coop_severed.noopener = true;
            feat = &coop_severed;
            name = "_blank";                              /* 8.3.4.2 */
            *out_window_type = WINDOW_TYPE_NEW_WITH_NO_OPENER;   /* 8.3.4.3 */
        }
    }
    /* The three are asserted together, in one direction only: a page may ask for `noopener` and `_blank` itself. */
    DCHECK(*out_window_type != WINDOW_TYPE_NEW_WITH_NO_OPENER
               || (feat != NULL && feat->noopener && target_name_is(name, "_blank")),
           "§7.3.1.7 step 8.3.4 set windowType to `new with no opener` and did not make its other two "
           "assignments: 8.3.4.1's noopener decides whether navigable_create gives the new traversable an "
           "OPENER at all (step 8.3.7 against 8.3.8) and 8.3.4.2's `_blank` is what leaves step 8.3.5's "
           "targetName empty, so a windowType alone hands §7.2.2.1 step 17 a null return over a popup that is "
           "still linked to this document and still carries its name");
    /* §7.1.5: an auxiliary navigable has no embedder, so its flags come from the popup sandboxing flag set, in
       navigable_create. */
    DCHECK(*name, "§7.3.1.7 step 4 answers the CURRENT navigable for an empty name, so nothing empty can reach "
                  "step 8 — an empty target arriving here would mint an unnamed window where the spec navigates "
                  "this one, which is how `<a target=\"\">` used to open a popup");
    /* §7.3.1.3's container is JS_NULL here and that is the whole difference between step 8's navigable and
       §4.8.5's. §7.3.1.7's rules for choosing a navigable are given a target NAME, never an element, so
       nothing presents the traversable they create and §7.2.2.4's `frameElement` is null in it for ever. */
    /* No document resource, which only §4.8.5's srcdoc has. */
    /* Step 8's traversable is created holding its initial about:blank, and the caller's §7.2.2.1 step 15 or
       §4.6.5 step 11 navigates it. A noopener one is created in a new browsing context group (navigable_create
       states why), which is created at its destination and owes no navigate. */
    *out_at_destination = feat && feat->noopener;
    /* Chrome opens a window that keeps its about:blank (nav_data_url_refused), which nothing can reach. */
    if (*out_at_destination && url != NULL && !strncasecmp(url, "data:", 5)) return JS_NULL;
    {
        JSValue chosen = navigable_create(ctx, *out_at_destination ? url : NULL,
                                          target_name_is(name, "_blank") ? NULL : name, false, feat, 0, JS_NULL,
                                          /*documentResource*/ NULL, *out_at_destination ? post : NULL,
                                          referrer_policy, form_submission);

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

/* HTML §7.2.2.1 "Opening and closing windows", `window.open`'s window open steps. The choice of a navigable is
   §7.3.1.7's. */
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
    unsigned proposed; /* step 3's url's holes asked for their proposals (document_address_propose) */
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
    /* Step 3's url is an unknown with no example, so it has no bytes (navigable_navigate_unknown). `computed` is the
       url as the value the page computed it from. */
    bool unaddressed = false;
    NavigationComputed computed = NAVIGATION_COMPUTED_NONE;
    JSValue url_v = JS_UNDEFINED, parsed_v = JS_UNDEFINED;
    /* Whether the traversable the rules created was created at its destination (a noopener one), so step 15's
       navigate is not owed. */
    bool at_destination = false;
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
    /* Step 3's url, holding no example, has its holes' string domains propose before any step runs, as §7.2.4's
       members' value does: the flow composes each as its next work and this stage re-enters reading them. */
    if (hdr->stage == OPEN_CHOOSE && argc > 0 && document_address_propose(argv[0], &s->proposed))
        return JS_STEP_YIELD;
    /* §7.2.2.1 step 4 parses the page's value as a destination, so this is an arrival at the @S URL class, as
       §7.2.4's `href` setter is: steps 15.5 and 16.1 navigate to it, and a `javascript:` URL runs (§7.4.2.3.2).
       Only for a non-empty URL, step 4's own condition, and whatever the taint, because a candidate's concrete
       value must be observed too. */
    /* Unknown input's bytes are its example or the proposal above, a concatenation holding none derived again over
       its holes' proposals (concolic_rederive). */
    url = NULL;
    if (argc > 0) {
        url_v = concolic_rederive(ctx, argv[0]);
        if (concolic_is(url_v)) computed.url = url_v;
        unaddressed = nav_computed_unaddressed(url_v);
        if (!unaddressed) {
            /* Step 3's encoding-parse is relative to the entry settings object, the document whose script or
               callback runs, which need not be this Window's; what follows is given the URL and not the string. */
            JSContext *entry = JS_GetEntryScriptRealm(ctx);
            char *abs;

            url = document_address_example(ctx, url_v);
            abs = *url ? html_encoding_parse_and_serialize_url(entry ? entry : ctx, url, strlen(url)) : NULL;
            if (abs != NULL) {
                JSValue parsed = JS_NewString(ctx, abs);

                JS_FreeCString(ctx, url);
                url = JS_ToCString(ctx, parsed);
                CHECK(url != NULL, "window.open: OOM spelling its parsed URL");
                JS_FreeValue(ctx, parsed);
                free(abs);
            }
        }
    }
    /* The target is a navigable's name and not a sink. §7.3.1.7 compares it for equality with every name in the
       group, which no string made from an unknown can answer. */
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
    /* §7.2.2.1's THIRD ARGUMENT decides whether the new navigable is a POPUP — what §7.2.2.5's six BarProps
       answer from — and whether it gets an OPENER at all. */
    feat = window_features_parse(features);
    s->noopener = feat.noopener ? 1 : 0;
    /* §7.2.2.1 step 5: an empty target is `_blank`, as the IDL default is. It is this algorithm's step, since
       §7.3.1.7 answers the current navigable for an empty name. */
    /* No source element: `window.open` is called from script, so §4.2.3's reset of the target does not run. */
    /* §7.2.2.1 step 3: an empty or omitted URL leaves urlRecord null, and step 16.1 then does not navigate, so
       `open("", "_self")` changes nothing. */
    url_is_null = !unaddressed && (url == NULL || *url == '\0');
    /* The arrival (see above). An unknown whose example is empty is not empty in every world. */
    if (argc > 0 && (!url_is_null || concolic_is(argv[0])) && hdr->stage == OPEN_CHOOSE &&
        navigation_url_handed(ctx, argv[0], solve_write_site_here(ctx), NULL)) {
        JS_FreeValue(ctx, url_v);
        if (url) JS_FreeCString(ctx, url);
        if (target) JS_FreeCString(ctx, target);
        if (features) JS_FreeCString(ctx, features);
        return JS_STEP_YIELD;
    }
    /* §7.2.2.1 step 4: "If urlRecord is failure, then throw a \"SyntaxError\" DOMException", asked before
       step 12 chooses or creates anything, so a bad URL opens no window. */
    if (url != NULL && !url_is_null) {
        char *parsed = NULL;
        const Origin *parsed_origin = NULL;
        bool parsed_js = false;
        bool ok = child_address(ctx, url, 0, &parsed, &parsed_origin, &parsed_js);

        free(parsed);
        if (!ok) {
            JS_FreeValue(ctx, url_v);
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
            JS_FreeValue(ctx, url_v);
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
            JS_FreeValue(ctx, url_v);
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
                                          &at_destination, /*post*/ NULL, feat.noreferrer ? "no-referrer" : "",
                                          /*formSubmission*/ false);
    }
    if (features) JS_FreeCString(ctx, features);
    DCHECK(!JS_IsUndefined(s->result), "§7.3.1.7's rules answered no navigable and no null for a URL step 4 "
                                       "already parsed");
    /* "If targetNavigable is null, then return null" (step 13). */
    if (JS_IsNull(s->result)) {
        JS_FreeValue(ctx, url_v);
        if (url) JS_FreeCString(ctx, url);
        if (target) JS_FreeCString(ctx, target);
        *presult = JS_NULL;
        s->result = JS_UNDEFINED;
        return JS_STEP_DONE;
    }
    if (concolic_is(url_v) && !unaddressed && !url_is_null && hdr->stage != OPEN_NAVIGATE) {
        JSContext *entry = JS_GetEntryScriptRealm(ctx);

        computed.url = parsed_v = html_encoding_parse_unknown_url(entry ? entry : ctx, url_v);
    }
    /* §7.2.2.1 step 15's navigate, for a traversable created holding its initial about:blank. A null urlRecord
       becomes about:blank, and an about:blank one takes the URL and history update steps instead of a
       navigation, so neither navigates.
       Named residual: the URL and history update steps for `about:blank?query` are not covered. The next diff
       runs §7.4.4's steps on the created document's URL. Its absence shows as the popup's `location.href`
       reading `about:blank` after `open("about:blank?x")`.
       Named residual. Not covered: a noopener traversable's destination as the value it was computed from, since one
       is created at its destination, in another agent cluster, from bytes. Next diff builds: the value on the
       create's notice to the zone. Absence shows as: a noopener popup's `location.search` being concrete where the
       page computed it, and one opened at an unknown with no example staying at about:blank unrecorded. */
    if (window_type != WINDOW_TYPE_EXISTING_OR_NONE && !at_destination && unaddressed) {
        navigable_navigate_unknown(ctx, s->result, url_v, feat.noreferrer ? "no-referrer" : "");
    } else if (window_type != WINDOW_TYPE_EXISTING_OR_NONE && !at_destination && !url_is_null &&
               !url_matches_about_blank(ctx, url)) {
        JSValue r = navigable_navigate_computed(ctx, s->result, url, /*documentResource*/ NULL, &computed,
                                                feat.noreferrer ? "no-referrer" : "", /*initialInsertion*/ false);
        JS_FreeValue(ctx, s->result);
        s->result = r;
    }
    /* Step 16, for an existing navigable. */
    if (window_type == WINDOW_TYPE_EXISTING_OR_NONE) {
        /* Step 16.1. */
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
        if (!url_is_null) {
            JSValue r = JS_UNDEFINED;

            if (hdr->stage != OPEN_NAVIGATE &&
                navigable_navigate_computed_begin(ctx, &s->nav, s->result, url, &computed, /*documentResource*/ NULL,
                                                  /*post*/ NULL, feat.noreferrer ? "no-referrer" : "", "auto",
                                                  USER_NAVIGATION_INVOLVEMENT_NONE, /*source_element*/ JS_NULL,
                                                  /*form_data_entry_list*/ JS_NULL, /*exceptionsEnabled*/ false, &r))
                STEP_GOTO(hdr->stage, OPEN_NAVIGATE, NULL);
            if (hdr->stage == OPEN_NAVIGATE) {
                int rc = navigable_navigate_run(ctx, hdr, &s->nav, cb_result, out_cb, out_argc, &r);

                if (rc != 0) {
                    JS_FreeValue(ctx, parsed_v);
                    JS_FreeValue(ctx, url_v);
                    if (url) JS_FreeCString(ctx, url);
                    if (target) JS_FreeCString(ctx, target);
                    return rc;
                }
            }
            JS_FreeValue(ctx, s->result);
            s->result = r;
        }
        /* Step 16.2: the opener is the navigable of the document that called `open`. */
        if (!s->noopener && !JS_IsNull(s->result) && !JS_IsUndefined(s->result))
            window_proxy_set_opener(ctx, s->result, document_window_proxy(ctx));
    }
    JS_FreeValue(ctx, parsed_v);
    JS_FreeValue(ctx, url_v);
    if (url) JS_FreeCString(ctx, url);
    /* Steps 17 and 18. Step 18 returns null under `noopener` unless the target is `_self`, `_parent` or `_top`,
       whose navigable the page already holds. `target` here is as the page wrote it, before step 5's mapping,
       so an empty one is no keyword. */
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

/* §7.2.2.1's `open(optional USVString url = "", optional DOMString target = "_blank", optional
   [LegacyNullToEmptyString] DOMString features = "")`, declared once per agent. */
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
    /* The browsing context group's list, built here so that it belongs to the baseline and each flow's writes
       to it are captured by that flow's delta. */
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
    /* An agent has one origin, so every document installed into it must state the same one. Comparing
       serializations is enough: two opaque documents are two instances. */
    DCHECK(origin != NULL && !strcmp(origin_serialized(origin_agent()), origin),
           "a second document was installed into this agent with a DIFFERENT origin — an agent is origin-keyed, "
           "so a cross-origin document is a second INSTANCE and never a second realm in this one");
    /* Declared for the runtime. It stays declared after navigable_free, because a realm still reachable then is
       torn down later and its Document with it. */
    JS_SetContextTeardownHook(JS_GetRuntime(ctx), navigable_realm_teardown);
    idl_install_method(ctx, global, "open", g_id_open);
}

void navigable_free(JSContext *ctx)
{
    /* The list holds a reference to every top-level traversable's proxy, and so to its Window. */
    JS_FreeValue(ctx, g_group);
    g_group = JS_UNDEFINED;
    JS_FreeValue(ctx, g_peer_parented);
    g_peer_parented = JS_UNDEFINED;
    /* The entries are borrowed, so nothing here releases a realm: one still reachable releases its Document
       through the teardown hook. */
    RealmList_free(&g_realms);
    g_realms_n = 0;
    /* The census is this agent's, so it is reset with the list; a reader takes it before this. */
    g_realms_made = g_realms_peak = 0;
    g_realm_builder = NULL;
    g_nav_load_stepid = -1;   /* an index into this runtime's step table, which goes with it */
    navigable_provision_forget();
    document_abort_agent_free();
}
