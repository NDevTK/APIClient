/* The production ABI entry: the `qjs_*` exports the native host drives (host/engine/src/abi.rs), and nothing else. It holds no
 * semantics: it is written against JS_SetTimeTravelHooks, JS_FlowNew/Resume and engine_sched_begin/step;
 * identity is browser/core/loader's Lexbor <script> scan, and the frontier is solver/engine.c's WFQ dispatch loop.
 *
 * The ABI is begin plus step rather than one run because of the cooperative-quantum yield: the host has a message
 * port to pump, other documents' engines to interleave and findings to stream, so the scheduler returns on a
 * bounded slice and resumes the byte-identical frontier.
 *
 * A web-platform edge this engine does not provide is absent rather than stubbed: a page reading it throws its own
 * TypeError, which names the edge to build, where a stub answering undefined would let a flow report a surface it
 * never reached. */
#include <limits.h>   /* UINT_MAX — the pixel run's extent is narrowed to this ABI's own length type */
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <lexbor/html/html.h>

#include "check.h"
#if defined(__EMSCRIPTEN__)
#include <emscripten.h>   /* EM_ASYNC_JS: the renderer's in-step host turn */
#endif
#include "solver/spill_js.h"   /* the renderer's disk tier, a Suspending import under qjs_step, qjs_park_next and qjs_teardown */
#include "quickjs.h"
#include "browser/core/fetch/fetch.h"
#include "browser/core/fetch/headers.h"
#include "browser/core/fetch/response.h"
#include "browser/core/fetch/request.h"
#include "browser/core/url/url.h"
#include "browser/core/url/origin.h"   /* §7.1.1's same origin: the one check that decides what may join this agent */
#include "browser/core/dom/node_heap.h"   /* node_heap_documents — the teardown asks that every document was destroyed */
#include "browser/core/frame/window_proxy.h"
#include "browser/core/frame/remote_location.h"
#include "browser/core/events/broadcast_channel.h"
#include "browser/core/frame/window_message.h"
#include "browser/core/frame/remote_object.h"
#include "browser/core/html/html_iframe.h"
#include "browser/core/loader/cookie_jar.h"         /* the agent's jar, which qjs_receive_cookies writes */
#include "browser/core/loader/document_load_type.h"  /* §7.4.5: which document a response loads as */
#include "browser/core/loader/document_load_decode.h"  /* §13.2.3.2: which decoder that response's bytes need */
#include "browser/core/loader/document_load.h"       /* §7.4.5's load-a-document: the §7.5 subsection it runs */
#include "browser/core/scripting.h"   /* §13.2.4.5: the root parser's scripting flag is its Document's */
#include "browser/core/mime/mime_type.h"             /* §7.4.5's computed type is a MIME type record */
#include "browser/core/frame/ancestor_throttle.h"   /* whether a response may be shown in its frame */
#include "browser/core/frame/navigable.h"
#include "browser/core/editing/editing_behavior.h"   /* the names qjs_person_command takes */
#include "browser/core/input/person_scroll.h"
#include "browser/core/input/mouse_event_manager.h"   /* the intent qjs_person_hit_intent reads off the hit */
#include "browser/core/dom/creation_name.h"   /* the element an act names */
#include "browser/core/dom/node.h"
#include "browser/core/frame/navigation_params.h"
#include "browser/core/frame/policy_container.h"   /* §7.1.7's determine-navigation-params-policy-container */
#include "browser/core/frame/embedder_policy.h"    /* §7.1.4's item, and §7.1.4.2's check over two of them */
#include "browser/core/frame/secure_context.h"
#include "browser/core/url/url_search_params.h"
#include "browser/core/html/form_data.h"
#include "browser/core/file/blob.h"
#include "browser/core/file/file_system.h"
#include "browser/core/file/file_system_access.h"
#include "browser/core/file/file_picker.h"
#include "browser/core/file/file_system_handle.h"
#include "browser/core/file/file_system_writable.h"
#include "browser/core/file/storage_manager.h"
#include "browser/core/streams/readable_stream.h"
#include "browser/core/streams/queuing_strategy.h"
#include "browser/core/streams/writable_stream.h"
#include "browser/core/streams/transform_stream.h"
#include "browser/core/encoding/encoding.h"
#include "browser/core/encoding/text_stream.h"
#include "browser/core/dom/abort.h"
#include "browser/core/dom/observable.h"
#include "browser/core/html/unhandled_rejection.h"
#include "browser/core/dom/document.h"
#include "browser/core/dom/element.h"
#include "browser/core/geometry/dom_rect.h"
#include "browser/core/geometry/dom_rect_list.h"
#include "browser/core/idl_args.h"
#include "browser/core/idl_async_iter.h"
#include "browser/core/events/message_port.h"
#include "browser/core/xhr/xml_http_request.h"
#include "browser/core/structured_clone.h"
#include "browser/core/events/event_target.h"
#include "browser/core/platform.h"
#include "browser/core/realm.h"
#include "browser/core/frame/history.h"
#include "browser/core/frame/session_history.h"
#include "browser/core/frame/location.h"
#include "browser/core/frame/navigator.h"
#include "browser/core/frame/screen.h"
#include "browser/core/frame/viewport.h"
#include "browser/core/frame/visual_viewport.h"
#include "browser/core/frame/window.h"
#include "browser/core/rendering/rendering.h"
#include "browser/core/paint/document_paint.h"   /* CSS 2.1 §E.2's ink on CSS 2.1 §2.3.1's region */
#include "browser/core/paint/painted_frame.h"    /* the frame update the rendering step 22 last painted */
#include "browser/core/timing/timer.h"
#include "browser/core/timing/navigation_timing.h"
#include "browser/core/loader/document_scripts.h"
#include "browser/core/html/html_preload_scanner.h"   /* §13.2.8: the root's bundle id before its parse */
#include "browser/core/loader/xml_bundle_scan.h"   /* an XML root's bundle id before its parse */
#include "browser/core/loader/document_parse_task.h"   /* §7.5.2: the root's parse, a task of every timeline */
#include "browser/core/dom/node_interface.h"   /* the one place a Document is made; see that header */
#include "solver/absent.h"
#include "solver/ram_limit.h"   /* the platform's room, which the renderer measures */
#include "solver/concolic.h"
#include "solver/cow.h"
#include "solver/endpoint.h"
#include "solver/entry_point.h"
#include "solver/state_chain.h"
#include "solver/env_record.h"   /* the environment qjs_adopt_environment states */
#include "solver/novelty.h"
#include "solver/reply_body.h"
#include "solver/engine.h"
#include "solver/flow.h"
#include "solver/quantum.h"
#include "browser/core/timing/thread_work.h"   /* the charge a document load's fills retire, which qjs_load meters */
#include "solver/world.h"
#include "solver/result.h"
#include "solver/observed_world.h"   /* the person's world's facts for the oracle */
#include "solver/cold.h"
#include "solver/attack.h"
#include "solver/solve.h"
/* The entries below are declared in qjs_abi.h and defined here, so the compiler checks the two against each
   other, `QJS_EXPORT` marker included. A C caller (`test_forced.c --abi`) uses the same declarations, since
   emscripten's wrapper zero-fills missing arguments, which reach a `const char *` parameter as NULL. */
#include "qjs_abi.h"

/* One WASM instance per origin-keyed agent cluster (SECURITY.md), and these are the root document's: the parse the
 * host handed over, its script inventory, and the one engine that runs the agent's whole frontier. Nothing here is
 * a registry: a same-origin child document is a second realm (engine_child_realm, whose realms the agent owns in
 * navigable.c), and a cross-origin one is a second instance. */
static lxb_html_document_t *g_dom;
static unsigned             g_bundle_id;
/* The root's decode, which every timeline's parse of it reads (core/loader/document_parse_task.h). */
static char                *g_root_decoded;
static JSRuntime           *g_rt;
static JSContext           *g_ctx;
static int                  g_begun;
/* Whether this instance runs the person's own world (qjs_set_observed_world): a browser-only realm and a session
   that does not fork. Stated before qjs_init, so every realm is built under one answer. */
static int                  g_observed_world;
static int                  g_done;

/* The document this instance last answered with, in pages (core/json_buf.h), and the next page qjs_result_next
 * hands out. The trusted zone's binding copies each page's C string and drops the address, so this file frees
 * them: like every other `const char *` entry here, a page is the answering side's and the host may read it until
 * it asks again. */
static JsonBuf              g_result;
static const JsonChunk     *g_result_next;

/* The image this instance last rendered, held for `g_result`'s reason. A paint is bytes, not a C string (every
 * byte value occurs in non-premultiplied RGBA; core/graphics/raster_surface.h), so the run and its length are two
 * entries. This file frees it: the previous image before a new render, the last at teardown; a host that kept the
 * address across a second `qjs_paint` would read whatever the next render allocated.
 * `g_painted` is not `g_paint.px != NULL`: a zero-area image (a world never painted, or a frame CSS 2.1 §2.3.1 "The
 * canvas" established no rendered region for) holds NULL pixels and zero bytes as a real answer, while an instance
 * never asked to paint holds the same values and has answered nothing. `g_paint_framed` separates the first two. */
static RasterSurface        g_paint;    /* borrowed from g_layers: its first picture, or a zero-area surface */
/* The image's layers (core/paint/document_paint.h's document_paint_raster_layers), which own every picture, and
   their description as `qjs_paint_layers` answers it. */
static DisplayLayers        g_layers;
static char                *g_layers_text;
static int                  g_painted;
static int                  g_paint_framed;

/* What that render did, held beside the image because the image cannot state it. As core/paint/document_paint.h's
 * DCHECK says, "a surface with no ink on it means the walk reached no box, or every box painted nothing, or the
 * walk was stopped — three things a caller must tell apart and a bitmap cannot"; `complete` false is a partial
 * picture, which a host must not publish as the page. The image's shape is read off `g_paint`; this is the
 * provenance of the ink. */
static DocumentPaintCount   g_paint_count;

/* Whose timeline that render was taken in. A document has as many worlds as it has flows (a forked boot flow under
 * `if(__FLAGS.admin)` holds a DOM and heap the primary never held), and `qjs_paint` renders whichever one the heap
 * is standing in, so the name tells two images of two worlds from two reads of one. It is captured at the render,
 * not read live: `qjs_step` switches flows, so a later read would name a timeline other than the one in the
 * bytes. It is this file's allocation, freed on the image's terms. It is composed by solver/world.h's
 * `world_name`, not `world_serialize`, because serializing a world marks it as having crossed to a peer. NULL
 * means no render has been asked for, which `g_painted` also says; it is never the baseline, which has a name. */
static char                *g_paint_world;

/* What that timeline's appearance is worth: whether the path that laid the ink took an arm its own concrete
 * example contradicts (solver/flow.h's `path_forced`; no value can answer that, since the same bytes are the same
 * whichever arm reached them). It is a string literal, so teardown clears it rather than freeing it. It is
 * captured at the render from the same read of the running-flow stamp as `g_paint_world`, so the two describe
 * one world by construction. */
static const char          *g_paint_forced;

/* The title of the document that image is of, as its frame captured it (core/paint/document_paint.h's
 * document_paint_title): a copy, since the frame is borrowed only until the next publish, owned here and freed on
 * the image's terms; a scalar value string of `g_paint_title_n` bytes, empty where no frame was painted. */
static char                *g_paint_title;
static size_t               g_paint_title_n;

/* Whether that document was completely loaded (HTML §7.5.8) in the world the image was read in, read at the render
 * from the same standing world. */
static int                  g_paint_loaded;

/* The canvas colour of the frame the image is of (core/paint/document_paint.h's document_paint_canvas_color), white
 * where no frame was painted. */
static uint32_t             g_paint_canvas_color;

/* The documents that joined this agent after it was rooted (`qjs_join`'s realms and trees), held because this
 * host gives them back: `qjs_teardown` frees exactly what `qjs_*` allocated. It answers no question about the
 * agent; the world registry names documents and navigable.c owns the §7.4 child realms. An unfreed joined realm is
 * a leak `JS_FreeRuntime`'s gc_obj_list walk reports, and an unfreed tree outlives its arenas. */
static JSContext          **g_joined_ctx;
static lxb_html_document_t **g_joined_dom;
static char               **g_joined_decoded;   /* an HTML one's decode, which its timelines' parses read; or NULL */
static int                  g_joined_n;
static int                  g_joined_cap;

/* The agent and the document, split. An agent is a JSRuntime (every class registration, the world registry, the
   flow frontier); a document is a JSContext in it, and a same-origin child navigable is a second document in this
   agent. core/platform.h is the one description of what an agent declares and a document installs, shared by all
   three hosts. What is left here is the host's edges (who answers the network, who evaluates a string handler),
   which each component asserts at its first use. */
static void engine_agent_init(JSContext *ctx, const char *origin, const char *top_level_url, bool requests_oac,
                              OpenerPolicyValue opener_policy)
{
    /* The host's network: SECURITY.md puts every byte behind the trusted chokepoint, so a request parks on the
       flow's pending register and the trusted zone fetches it. fetch.c aborts on a fetch with no provider. */
    { static const FetchProvider P = { engine_pending_fetch_url, engine_pending_fetch_cancel };
      fetch_set_provider(&P); }
    /* Who reads an uncaught page error: `qjs_result` publishes result_json for every page, so `pageErrors` reaches
       the zone whether or not the frontier drained (see solver/result.h). */
    result_page_errors_ride_the_document();

    /* The facts, passed rather than assigned: `requests_oac` (§7.5.1) and `opener_policy` (§7.1.3) are decided by
       the component that reads the response (§7.4.2.1 "Supporting concepts"'s navigation params, which §7.4.5
       "Populating a session history entry" creates by fetching, and which `qjs_init` and `qjs_join` run over the
       zone's header list). core/platform.h says why no host builds the fact struct itself. */
    platform_agent_init(ctx, origin, top_level_url, requests_oac, opener_policy);
}

/* One document: the per-realm half, run once per document including the first. `url` is the document's address
   and `origin` its principal: §8.1.3.2 "Environment settings objects"'s API base URL is the address, which
   `fetch("api/users")` resolves against, so the two are separate arguments. */
static void engine_realm_install(JSContext *ctx, lxb_html_document_t *dom, const char *url, const char *origin,
                                 DocumentKind kind,
                                 SerializedPolicyContainer policy,
                                 SerializedResponsePermissionsPolicy permissions_policy,
                                 SandboxFlags sandbox_flags,
                                 uint32_t doc_id, JSValueConst nav_proxy, const char *about_base_url,
                                 bool is_iframe_srcdoc)
{
    JSValue g = JS_GetGlobalObject(ctx);

    platform_document_install(ctx, g, dom, url, origin, kind, policy, permissions_policy, sandbox_flags,
                              doc_id, nav_proxy, about_base_url, is_iframe_srcdoc);
    JS_FreeValue(ctx, g);
}

/* A same-origin child navigable's realm: a second JSContext in the same JSRuntime, which is what HTML's
   similar-origin window agent is, given the identical per-document install. The address is a fact about the
   document, not a fetch: navigable.c fetches through the document fetcher, and this host declares none, because
   its network parks the flow on a host-owed answer and cannot answer synchronously. navigable.c asserts at the
   address until §7.4's navigate becomes a scheduled work item that parks on the response.
   engine_realm_new is the realm before its document, the one place the per-realm intrinsic list runs for a realm
   after the agent's first. It is separate from the builder below because its two callers differ in whose
   WindowProxy the document is installed with: a §7.3.1.3 "Child navigables" child already has one (its "create a
   new child navigable" minted it), while a joined document is its navigable's first, so window_proxy_new_self
   mints it on this realm. §3.7 gives a realm its own intrinsics, since members run in the realm that defined them.
   `top_level_url` is HTML §8.1.3.1's, decided by the operation: §7.4's creator's for a nested navigable, the
   navigable's own address for an auxiliary one, the zone's statement for a joined document. Passing `url` would
   make an about:blank iframe of an http page a secure context. */
static JSContext *engine_realm_new(JSRuntime *rt, const char *top_level_url, JSValueConst time_origin)
{
    JSContext *ctx = JS_NewContext(rt);

    /* Named, because the reader of a `@WHY` needs to know what ran out: a realm is materialized per document of
       this agent (each same-origin child navigable and each cross-document navigation of the tab). §7.5.10's
       destruction is a reference drop (core/frame/navigable.c), but this host's `g_joined_ctx`/`g_joined_dom`
       entry is released only at `qjs_teardown`, so the ceiling is ownership, not memory pressure. */
    CHECK(ctx != NULL,
          "a realm of this agent could not be created — an agent materializes ONE REALM PER DOCUMENT (a "
          "same-origin child navigable, and every cross-document navigation of the tab), and this host holds a "
          "reference to each joined one until qjs_teardown, so a long browsing session in one tab accumulates "
          "them whether or not their Documents have been destroyed. BUILD THE HANDOFF: the realm-teardown hook "
          "in core/frame/navigable.c is what releases a realm's Document, and the tree a joined document was "
          "parsed into has to travel with it rather than staying on this host's array");
    CHECK(JS_AddIntrinsicDOMException(ctx) == 0, "the DOMException intrinsic failed to install in a realm");
    /* §3.3.7 [Exposed] step 1's realm side: every realm this host builds is a navigable's, whose global is a
       Window. */
    realm_install_intrinsics(ctx, platform_window_agent(), top_level_url, "Window",
                             false,   /* §8.1.3.5 step 1.2.1: a Window has no owner set */
                             time_origin);   /* the builder's, or JS_UNDEFINED for a joined document */
    return ctx;
}

static JSContext *engine_child_realm(JSRuntime *rt, lxb_html_document_t *dom, const char *url,
                                     const char *top_level_url, const char *origin, DocumentKind kind,
                                     SerializedPolicyContainer policy,
                                     SerializedResponsePermissionsPolicy permissions_policy,
                                     SandboxFlags sandbox_flags,
                                     uint32_t doc_id, JSValueConst nav_proxy, const char *about_base_url,
                                     bool is_iframe_srcdoc, JSValueConst time_origin)
{
    JSContext *ctx = engine_realm_new(rt, top_level_url, time_origin);

    engine_realm_install(ctx, dom, url, origin, kind, policy, permissions_policy, sandbox_flags, doc_id,
                         nav_proxy, about_base_url, is_iframe_srcdoc);
    return ctx;
}

/* Parse a document this host was handed: the root's at qjs_init, a joined one at qjs_join. A document of this
   agent is a real Lexbor tree over the bytes the trusted zone captured, and tree construction always produces
   <html><head><body>. A second document parses into the same arenas: core/dom/node_heap.h puts node storage on
   the agent's heap, so DOM §4.5's adopt across two of this agent's documents is a pointer write, which is why
   HTML's similar-origin window agent is the instance boundary.
   The bytes arrive as `(html, html_n)` and a 0x00 is one of them: HTML §13.2.3.5 "Preprocessing the input stream"
   leaves U+0000 to later stages (§13.2.5.1 "Data state" emits it, §13.2.5.4 "Script data state" and §13.2.5.2
   "RCDATA state" emit U+FFFD, §13.2.6.4.7 The "in body" insertion mode ignores it, §13.2.6.5 "The rules for parsing
   tokens in foreign content" inserts U+FFFD), so the length is never taken with `strlen`.
   It asks which kind of document the response loads as (§7.4.5's load-a-document dispatches on the computed type,
   from the response's header list) and which encoding it is in (§13.2.3.2 "Determining the character encoding"),
   through core/loader's classification, decoder and §7.5 subsection, the same ones the child loader uses.
   The load is opened at the install, over the Document that has its realm, and every timeline parses it; what
   `qjs_load` fills a work quantum per call is the root's bundle scan. */

/* A document whose §7.5 load is begun and not yet installed, with everything its install reads.
   The ABI's strings are the caller's only for the call that carried them, so each is owned here; the document's
   bytes are retained by the wire (mojom.js's DOCUMENT), and the decode the load borrows is this record's. */
typedef struct {
    lxb_html_document_t *dom;
    HtmlPreloadScan     *scan;   /* an HTML root's §13.2.8 scan for its bundle id; NULL otherwise */
    XmlBundleScan       *xscan;  /* an XML root's scan for its bundle id; NULL otherwise */
    MimeType             computed;
    HeaderList           response_headers;   /* the response's, with its body's length, for its navigation timing */
    size_t               body_n;
    char                *decoded;
    size_t               decoded_n;
    int                  encoding;
    NavigationParams     np;
    SandboxFlags         creation_flags;
    uint32_t             doc;   /* the joined document's interned name */
    char *url, *origin, *top_level_url;
    char *inherited_csp, *inherited_csp_report_only, *inherited_csp_self_origin, *inherited_coep,
         *inherited_coep_endpoint, *inherited_coep_report_only, *inherited_coep_report_only_endpoint,
         *inherited_referrer_policy;
    char *parent_navigable, *opener_navigable, *container_policy, *ancestor_origins, *frame_owner, *arrival,
         *about_base_url, *referrer;
} QjsPendingDocument;

static QjsPendingDocument *g_pending;

static char *qjs_own(const char *s)
{
    char *c;

    if (s == NULL) return NULL;
    c = strdup(s);
    CHECK(c != NULL, "OOM keeping an ABI argument for a document whose load is still filling");
    return c;
}

/* A document is created and decoded here, and its load opened at the install for every timeline to parse
   (qjs_init_install, qjs_join_install); a root's scan for the bundle id qjs_load fills is begun here, HTML
   §13.2.8's for an HTML root and core/loader/xml_bundle_scan.h's for an XML one. */
static void engine_parse_begin(QjsPendingDocument *p, const char *html, size_t html_n,
                               const HeaderList *response_headers, bool is_root)
{
    /* No default for a missing document: an empty-page analysis reads exactly like a page with no endpoints and
       no sinks. Both entries CHECK the pointer, so this asserts. A zero length is legitimate: an empty response
       is still a Document, and tree construction still produces <html><head><body>. */
    DCHECK(html != NULL,
           "a document was parsed from no bytes at all — both entries CHECK the pointer before reaching here, "
           "so a null one is a third caller that does not");
    /* §7.4.5's first step, "Let type be the computed type of navigationParams's response", asked where the
       response is and carried to the parse with the bytes it describes. */
    DCHECK(response_headers != NULL,
           "a Document was built out of a response with no header list — MIME Sniffing §7's computed type is "
           "what HTML §7.4.5 dispatches on, and a caller with bytes and no headers is one that never asked "
           "which kind of document it fetched");
    document_load_computed_type(&p->computed, response_headers, html, html_n);
    /* §13.2.3.2 over the same response, and the decode its answer names. The type is computed from `html`, not
       the decode, because MIME Sniffing §5.2 "Reading the resource header" reads the resource's own bytes. No
       parent encoding: §13.2.3.2's container-document step is for a document whose navigable has a parent, and
       this is the instance's root; the child navigable's entry passes its container's. */
    p->encoding = document_load_decode(&p->decoded, &p->decoded_n, response_headers, html, html_n,
                                       document_load_type_of(&p->computed) == DOC_LOAD_XML, /*parent_encoding*/-1);
    p->dom = dom_document_create();
    CHECK(p->dom != NULL, "the document allocation failed");
    /* Shared: this is the active document, whose tree is the baseline every flow reads, so §13.2.6's writes are
       the ones a live parse captures, which makes §8.4.3 `document.write()` a lifecycle change (solver/dom_cow.h).
       Which parser runs is §7.4.5's arm, routed by core/loader/document_load.h, which asserts the HTML parser is
       unreachable for a type it does not serve; the CHECK_FAIL below is this host's release half of an unbuilt arm.
       §13.2.4.5's scripting flag is set: the boot flow drives this document's scripts, and the navigable and realm
       come after the load (core/html/html_parse.h says why the flag is a parameter). The parser is given the
       decode, never the response's bytes (§13.2.3.1 "Parsing with a known character encoding"), with the
       encoding beside it so the loader can refuse a caller that determined none. */
    {
        DocumentLoadType arm = document_load_type_of(&p->computed);

        if (!document_load_type_has_arms(arm)) {
            DFAIL(document_load_type_section(arm));
            CHECK_FAIL("the document's §7.4.5 arm has no loader — the DOM is the ground truth every flow reads");
        }
        if (is_root && arm == DOC_LOAD_HTML)
            p->scan = html_preload_scan_begin((const lxb_char_t *)p->decoded, p->decoded_n);
        if (is_root && arm == DOC_LOAD_XML) p->xscan = xml_bundle_scan_begin(p->decoded, p->decoded_n);
    }
}

/* The §7.5 load of `p`'s Document over its decode, once the Document is its realm's: §13.2.4.5's scripting flag is
   the Document's own (a CSP `sandbox` response without allow-scripts disables it). */
static DocumentLoad *engine_load_open(QjsPendingDocument *p)
{
    DocumentLoad *load = document_load_begin(p->dom, DOM_PARSE_ROOT_SHARED,
                                             scripting_parser_mode(lxb_dom_interface_node(p->dom)), &p->computed,
                                             p->encoding, (const lxb_char_t *)p->decoded, p->decoded_n);

    if (load == NULL)
        CHECK_FAIL("the document parse failed — the DOM is the ground truth every flow reads");
    return load;
}

static void qjs_pending_free(QjsPendingDocument *p)
{
    char **owned[] = { &p->url, &p->origin, &p->top_level_url, &p->inherited_csp, &p->inherited_csp_report_only,
                       &p->inherited_csp_self_origin, &p->inherited_coep, &p->inherited_coep_endpoint,
                       &p->inherited_coep_report_only, &p->inherited_coep_report_only_endpoint,
                       &p->inherited_referrer_policy, &p->parent_navigable, &p->opener_navigable,
                       &p->container_policy, &p->ancestor_origins, &p->frame_owner, &p->arrival,
                       &p->about_base_url, &p->referrer };
    size_t i;

    DCHECK(p->decoded == NULL && p->scan == NULL && p->xscan == NULL,
           "a pending document was freed with its decode or a bundle scan still open");
    for (i = 0; i < sizeof owned / sizeof owned[0]; i++) free(*owned[i]);
    header_list_free(&p->response_headers);
    navigation_params_free(&p->np);
    free(p);
}

/* What both entries keep for the install, copied out of the call that carried them. */
static QjsPendingDocument *qjs_pending_new(const char *url, const char *top_level_url,
                                           const char *inherited_csp, const char *inherited_csp_report_only,
                                           const char *inherited_csp_self_origin,
                                           const char *inherited_coep, const char *inherited_coep_endpoint,
                                           const char *inherited_coep_report_only,
                                           const char *inherited_coep_report_only_endpoint,
                                           const char *inherited_referrer_policy,
                                           const char *parent_navigable, const char *opener_navigable,
                                           const char *container_policy, const char *ancestor_origins,
                                           const char *frame_owner, const char *about_base_url,
                                           const char *referrer, SandboxFlags creation_flags, NavigationParams np)
{
    QjsPendingDocument *p = calloc(1, sizeof *p);

    CHECK(p != NULL, "OOM keeping a document whose load is still filling");
    p->url = qjs_own(url);
    p->top_level_url = qjs_own(top_level_url);
    p->inherited_csp = qjs_own(inherited_csp);
    p->inherited_csp_report_only = qjs_own(inherited_csp_report_only);
    p->inherited_csp_self_origin = qjs_own(inherited_csp_self_origin);
    p->inherited_coep = qjs_own(inherited_coep);
    p->inherited_coep_endpoint = qjs_own(inherited_coep_endpoint);
    p->inherited_coep_report_only = qjs_own(inherited_coep_report_only);
    p->inherited_coep_report_only_endpoint = qjs_own(inherited_coep_report_only_endpoint);
    p->inherited_referrer_policy = qjs_own(inherited_referrer_policy);
    p->parent_navigable = qjs_own(parent_navigable);
    p->opener_navigable = qjs_own(opener_navigable);
    p->container_policy = qjs_own(container_policy);
    p->ancestor_origins = qjs_own(ancestor_origins);
    p->frame_owner = qjs_own(frame_owner);
    p->about_base_url = qjs_own(about_base_url);
    CHECK(referrer != NULL, "the host stated no referrer of the document, not even that none is known");
    p->referrer = qjs_own(referrer);
    p->creation_flags = creation_flags;
    p->np = np;   /* moved: the pending record frees it */
    return p;
}

/* Phase 1: parse and identify. No script runs: this begins the root document's load, the host fills it with
 * qjs_load, then reads the frontier key back and looks up the prior session before any flow is seeded.
 * `doc_id` names this instance's document; the host names the root one because only it knows there is more than
 * one. A cross-origin iframe or popup is a peer instance that keys its segment of the flow's world by this name,
 * so two instances sharing a name would be one timeline wearing two names. Documents below this one are named by
 * their creator (world.h), so §4.8.5 can create a child navigable without asking.
 * There is no script-text argument: identity and the script inventory come from the DOM's own `<script>` scan,
 * since a concatenation cannot represent per-script scope.
 * `url` is the document's address, and the origin is derived from it here (§4.7's serialization in url.c), so
 * §8.1.3.2's API base URL, `location.pathname` and `document.baseURI` see the address.
 * `top_level_url` is HTML §8.1.3.1's top-level creation URL, which only the trusted zone can state: this
 * instance's document may be nested in another instance's, and §8.1.3.5 decides a secure context from the top of
 * that chain (Secure Contexts §4.2's ancestral rule). A top-level document passes its own address; a document a
 * peer created passes the field that peer put on its `navigable.create` notice. */
/* HTML §7.1.7's clone of the creator's container as it arrives over this ABI, read in one place for both entries
 * (`qjs_init` and `qjs_join` take the identical contract). The values arrive as §7.1.4's own tokens, relayed
 * verbatim by the zone from the emitting engine's `navigable.create` notice; a token naming none of the three
 * strings is a relay that stopped writing the field (not §7.1.4.1's fail-open, which is about a server header),
 * and it crashes at that boundary. */
static SerializedPolicyContainer qjs_inherited_container(const char *csp, const char *csp_report_only,
                                                         const char *self_origin,
                                                         const char *coep, const char *coep_endpoint,
                                                         const char *coep_report_only,
                                                         const char *coep_report_only_endpoint,
                                                         const char *referrer_policy)
{
    EmbedderPolicyValue v = EMBEDDER_POLICY_UNSAFE_NONE, ro = EMBEDDER_POLICY_UNSAFE_NONE;
    /* The parse runs, then the assert reads its answer: a DCHECK condition is compiled out in release, so a parse
       inside one would not happen in the shipped build. */
    bool ok = embedder_policy_value_of_token(coep, &v);
    bool ok_ro = embedder_policy_value_of_token(coep_report_only, &ro);

    (void)ok; (void)ok_ro;
    DCHECK(coep_endpoint != NULL && coep_report_only_endpoint != NULL,
           "a §7.1.7 policy container arrived over this ABI with no §7.1.4 REPORTING ENDPOINT — the section "
           "makes both of them strings whose absence is the EMPTY one, so a NULL is the relaying zone having "
           "stopped writing the field rather than a policy that names no endpoint");
    DCHECK(ok && ok_ro,
           "a §7.1.7 policy container arrived over this ABI with an §7.1.4 EMBEDDER POLICY VALUE that names "
           "none of the three strings the section defines — the emitting engine writes these tokens onto its "
           "`navigable.create` notice and the trusted zone relays them verbatim, so a token outside them is a "
           "relay that stopped writing the field, not a header that failed to parse. Read as `unsafe-none` it "
           "would put a cross-origin isolated creator's child under the wrong rule for every no-CORS fetch");
    /* §7.1.7's referrer policy item, a Referrer Policy §3 token or "" (Referrer Policy §3.9 "The empty
       string"), on the embedder policy's rule. */
    DCHECK(referrer_policy != NULL && fetch_is_referrer_policy(referrer_policy),
           "a §7.1.7 policy container arrived over this ABI with a REFERRER POLICY that is no Referrer Policy §3 "
           "value — the emitting engine writes its container's item onto the `navigable.create` notice and the "
           "zone relays it verbatim, so this is a relay that stopped writing the field. Read as the default it "
           "would send referrers from a child whose creator's policy strips them");
    DCHECK(csp != NULL && csp_report_only != NULL,
           "a §7.1.7 policy container arrived over this ABI with no CSP list text — the zone relays both halves "
           "of the creator's list, its enforce and its report policies, and \"\" is a half with no policies");
    return serialized_policy_container_or_none(csp, csp_report_only, self_origin,
                                               serialized_embedder_policy(v, coep_endpoint, ro,
                                                                          coep_report_only_endpoint),
                                               /* Named residual: §7.1.7's integrity policy item is not on this
                                                  ABI entry. The in-instance carriers (the navigate job's
                                                  arguments and the parked navigable record) carry it; this is a
                                                  container a peer instance stated, relayed by the zone.
                                                  Not covered: a document whose creator lives in another
                                                  instance inherits its CSP but not its integrity policy.
                                                  Next diff builds: the field on the `navigable.create` notice,
                                                  written where the emitting engine serializes its container
                                                  and read here. How its absence shows: such a child loads a
                                                  `<script src>` without `integrity` that its creator's policy
                                                  refuses, while a same-instance sibling is refused it. */
                                               NULL, referrer_policy);
}

/* Whether the response `np` came from, at `url`, may be shown in the frame it is created for, given its document's
 * ancestor origins (core/frame/ancestor_throttle.h; the word for none admits). It is judged where the response's headers
 * are: one that refuses shows nothing, so no markup of it is parsed and no script of it runs.
 * Named residual. Not covered: an ancestor its container's `referrerpolicy` hides, which is "null" in `ancestors`, and the
 * refused document's origin, which Chrome makes opaque. Next diff builds: the ancestors' own origins on the provision
 * beside the list the page reads. Absence shows as: a frame with `referrerpolicy=no-referrer` whose response admits its
 * embedder showing nothing. */
static bool qjs_framing_admitted(const NavigationParams *np, const char *url, const char *ancestors)
{
    UrlRecord rec;
    CspList list;
    const Origin *self;
    bool admitted;

    CHECK(ancestors != NULL, "a document was created with no statement of its ancestor origins, so its framing cannot be judged");
    CHECK(url_parse(&rec, url, strlen(url), NULL), "a document was created at an address that does not parse");
    self = origin_of_url(&rec);
    url_record_free(&rec);
    memset(&list, 0, sizeof list);
    csp_list_parse(&list, np->csp ? np->csp : "", np->csp ? strlen(np->csp) : 0, self, CSP_DISPOSITION_ENFORCE);
    admitted = ancestor_throttle_admits(self, &list, np->x_frame_options, np->n_x_frame_options, ancestors);
    csp_list_free(&list);
    return admitted;
}

/* `headers` is the navigation response's header list, as HTTP field lines (`name: value`, one per line), which
 * core/fetch/headers.c parses into Fetch's list. §7.1.7's embedder policy, §7.5.1's opener policy row and §7.5.1's
 * `Origin-Agent-Cluster` read (§8.1.2.2's agent cluster key) all read names out of one list, and Fetch's `get`
 * decides what a repeated header means (§7.1.4.1 turns on `require-corp, require-corp` failing to parse), so it
 * is a list of lines, not a map. An empty or NULL block is a response with no headers. The engine cannot forge
 * these: no ABI entry or page-reachable member writes a response header (a `<meta>` carries only a CSP, CSP §3.3,
 * merged by core/dom/document.c), and the list is read once, here, then freed.
 *
 * `html_len` is the document's length, an argument because a document may contain a 0x00 (§13.2.3.5 defines its
 * handling), placed by the host as a byte sequence. `unsigned` because every length crosses this ABI
 * at that width (`qjs_provide`'s `body_len`) and the wire declares an i32. the host writes a guard NUL after
 * the document (host/engine/src/abi.rs's `place`); it is asserted, not used as the length, so a placement or length disagreement crashes here rather
 * than inside lexbor. */
/* `inherited_csp`, `inherited_csp_report_only` and `inherited_csp_self_origin` are the creator's CSP list (its
 * enforce policies, its report policies and its self-origin), beside `headers` because
 * they are not part of it: a document this instance did not root (a cross-origin child navigable announced by a
 * `navigable.create` notice) is created with HTML §7.1.7 "Policy containers"' clone of its creator's container
 * (§7.3.2.1 "Creating browsing contexts": "Set document's policy container to a clone of creator's policy
 * container"). CSP §2.2 "Policies" makes a CSP list "a struct consisting of policies (a list of policies) and a
 * self-origin", and §2.2.2 sets a header policy's self-origin to "response's URL's origin", so an inherited list
 * relayed as a header would resolve `'self'` (§6.7.2.8) against the child's origin. The empty string in both means
 * no creator; a self-origin with an empty policy is a creator with no policies; a policy without a self-origin
 * cannot exist and is asserted. Which container the document is created with is §7.1.7's
 * determine-navigation-params-policy-container (core/frame/policy_container.h), called with both in hand.
 * The four `inherited_coep*` arguments are the same container's §7.1.4 item, since a clone copies every item;
 * without them a cross-origin-isolated creator's child would silently be `unsafe-none`. `inherited_referrer_policy`
 * is its referrer policy item ("Set clone's referrer policy to policyContainer's referrer policy"), a Referrer
 * Policy §3 token or "". All are read through qjs_inherited_container. */
/* `parent_navigable` is §7.3.1.3 "Child navigables"' parent of this document's navigable, stated by the zone that
 * routed the create, since a cross-origin `<iframe>` is the root of its own instance (navigable_root in
 * core/frame/navigable.h). `opener_navigable` is §7.2.2.4's opener of that navigable in the same grammar, `N`
 * for none (navigable_root_opener). `container_policy` is the creator's result of Permissions Policy §9.5 ("given null or
 * an element (container) and an origin (origin)"), whose arguments are both the creator's, in the text
 * core/permissions_policy/permissions_policy.h serializes; "there is no container" is that grammar's word for an
 * auxiliary navigable or a root with no embedder. Without it Permissions Policy §9.7 step 1 would grant every
 * feature, so core/dom/document.c crashes on its absence.
 * `ancestor_origins` is HTML §3.1.3 "Ancestor origins"' internal ancestor origin objects list, computed by the
 * creating instance, where its three inputs are: the parent document's recorded list (step 5), its origin record
 * (steps 9 and 10) and the container element (step 6). An element and an origin record cannot cross (every opaque
 * origin serializes to `null`, and step 10 compares by identity), so this is the result, in core/dom/document.h's
 * grammar; "there are no ancestors" is a top-level or auxiliary document's statement. core/dom/document.c crashes
 * on its absence, since an empty list would claim this document is at the top. */
/* `frame_owner` is HTML §15.3.2 "The page"'s container frame element margins for this document's navigable,
 * parsed by the creating instance from the container element's attributes in core/css/css_presentational_hints.h's
 * grammar, `-,-` for a navigable with no container frame element (navigable_root_frame_owner). */
/* `about_base_url` is HTML §7.4.5's about base URL of an iframe srcdoc document, whose bytes are then the document
 * resource its embedder holds; empty for every other document. */
/* `referrer` is HTML §7.5.1's referrer of the document, computed by the zone with the request that fetched it: a URL, or
 * empty for none, or `-` where no document navigated to it, which leaves it to whoever will (document_metadata.c). */
/* `creation_sandbox_flags` is HTML §7.1.5 "Sandboxing"'s creation sandboxing flag set for this document's
 * navigable, separate from the container (§7.3.2.1 sets them in different steps). §7.1.5 reads the embedder's
 * iframe sandboxing flag set and its node document's active sandboxing flag set, which live in the creating
 * instance, so this is the result, in §7.1.5's own flag names (core/frame/sandboxing.h), `none` for the empty set.
 * It is the sandboxing flags of every §7.4.2.1 target snapshot params this root's navigations take, and §7.4.2.2
 * unions it with the response's CSP-derived flags (navigation_params computes those). A cross-origin
 * `<iframe sandbox>` child is in another agent cluster because the sandboxed origin flag made its origin opaque,
 * so the sandboxed case is the ordinary one on this route. */
QJS_EXPORT int qjs_init(const char *html, unsigned html_len, const char *url, const char *doc_id,
                        const char *headers, const char *top_level_url,
                        const char *inherited_csp, const char *inherited_csp_report_only,
                        const char *inherited_csp_self_origin,
                        const char *inherited_coep, const char *inherited_coep_endpoint,
                        const char *inherited_coep_report_only,
                        const char *inherited_coep_report_only_endpoint,
                        const char *inherited_referrer_policy,
                        const char *parent_navigable, const char *opener_navigable,
                        const char *container_policy,
                        const char *ancestor_origins, const char *frame_owner,
                        const char *creation_sandbox_flags, const char *about_base_url,
                        const char *referrer)
{
    /* §7.1.5's set, parsed before anything is built from it; see the read below. */
    SandboxFlags creation_flags = 0;
    char *origin, *novelty_scope;
    HeaderList response_headers;
    NavigationParams np;

    /* This entry roots the agent at one document. An instance is an origin-keyed agent cluster with one realm per
       same-origin document (engine_child_realm), so what may not happen twice is the rooting: the runtime, class
       registrations, world registry and frontier exist once. A second document of the cluster joins through
       `qjs_join`; calling this twice would silently be a second agent. */
    CHECK(g_dom == NULL && g_pending == NULL,
          "qjs_init ran twice in one WASM instance — it ROOTS the agent, and a second document of this "
          "origin-keyed cluster joins through the join entry rather than re-rooting it");
    CHECK(html != NULL, "the host started this engine with no document at all — a Document is a tree over the "
                        "bytes the trusted zone captured, and there is no tree to build from nothing");
    /* The length and the guard are one fact both sides state: the host writes a NUL after the sequence, and
       this reads that byte and nothing else past `html_len`. */
    DCHECK(html[html_len] == '\0',
           "a document's bytes carry no guard byte at their stated length — the ABI placement writes one past "
           "the sequence, so a length that does not name that byte is this entry and the trusted zone holding "
           "two different documents under one call");
    CHECK(top_level_url != NULL && *top_level_url,
          "the host started this engine with no TOP-LEVEL CREATION URL — HTML §8.1.3.5 reads it to decide "
          "whether this document's realm is a secure context, and Web IDL §3.3.13's members exist or do not by "
          "that answer, so the platform surface this bundle runs against would be a guess. A top-level document "
          "passes its own address; a nested one passes its embedder's, which only the trusted zone knows");

    /* The response, read once before anything is built from it. §7.4.2.1 "Supporting concepts"'s navigation
       params, created by §7.4.5 "Populating a session history entry"'s "create navigation params by fetching", are
       what §7.5.1 "Shared document creation infrastructure" creates a Document from, decided at the response and
       carried, never read back off the Document. The secure-context answer is §8.1.3.5's over the top-level
       creation URL, asked before the realm exists because §7.1.3's and §7.1.4's obtains and §7.5.1's `requestsOAC`
       run against the reserved environment. The target snapshot params' sandboxing flags are the caller's
       statement for both navigables this entry roots: a top-level traversable states `none` (§7.1.5 answers it
       from an empty popup sandboxing flag set), and a peer-created navigable states its embedder's set;
       `parent_navigable` says which this is. The response's CSP-derived half is navigation_params'. Parsed, then
       asserted, as in qjs_inherited_container. */
    {
        bool ok = sandbox_flags_of_serialized(creation_sandbox_flags, &creation_flags);

        (void)ok;
        DCHECK(ok,
               "a document arrived over this ABI with no readable §7.1.5 CREATION SANDBOXING FLAG SET — the "
               "creating instance writes that section's own flag names comma-separated onto its "
               "`navigable.create` notice, and `none` for the empty set, so a field that is empty or carries a "
               "word outside those names is a relay that stopped writing it rather than a navigable with no "
               "flags. Read as the empty set it would create a cross-origin `<iframe sandbox>` child that runs "
               "the scripts, submits the forms and relaxes the `document.domain` its embedder's markup forbids");
    }
    /* HTML §7.3.2.1 "Creating browsing contexts"' determine the origin: "If sandboxFlags has its sandboxed origin
       browsing context flag set, then return a new opaque origin"; otherwise this entry's document is at a URL
       and takes "url's origin". The flag set is the trusted zone's record of the navigable (its
       lib/document-record.js), which also gives the instance an opaque principal of its own, so the engine and
       the zone's SOP answers come from one statement. */
    {
        UrlRecord rec;
        CHECK(url != NULL && *url && url_parse(&rec, url, strlen(url), NULL),
              "the host started this engine without a document ADDRESS — a document is loaded FROM somewhere, "
              "and every relative URL the page builds resolves against it");
        CHECK(about_base_url != NULL, "the host stated no about base URL fact, not even the empty one");
        DCHECK((*about_base_url != '\0') == !strcmp(url, "about:srcdoc") &&
                   (!*about_base_url || (creation_flags & SANDBOX_ORIGIN)),
               "a root document's address and its about base URL disagree on whether it is an iframe srcdoc document, "
               "or it is one whose origin is not opaque, which its embedder's own instance holds");
        origin = (creation_flags & SANDBOX_ORIGIN) ? strdup("null") : url_serialize_origin(&rec);
        CHECK(origin != NULL, "the document address has no serializable origin, or OOM");
        /* The novelty scope is the origin that this instance's relative addresses resolve against, whatever the
           sandbox makes the principal: the address's, or an iframe srcdoc document's about base URL's. */
        if (*about_base_url) {
            url_record_free(&rec);
            CHECK(url_parse(&rec, about_base_url, strlen(about_base_url), NULL),
                  "the host stated an about base URL that is not an absolute URL");
        }
        novelty_scope = url_serialize_origin(&rec);
        CHECK(novelty_scope != NULL, "the document address has no serializable origin, or OOM");
        url_record_free(&rec);
    }
    memset(&response_headers, 0, sizeof response_headers);
    header_list_parse_field_lines(&response_headers, headers);
    navigation_params_from_response(&np, &response_headers, creation_flags,
                                    secure_context_url_potentially_trustworthy(top_level_url));
    if (!qjs_framing_admitted(&np, url, ancestor_origins)) {
        html = "";
        html_len = 0;
    }
    /* The list is not freed here: §7.4.5 reads this response twice, for the navigation params above and for the
       computed type that decides which kind of Document its bytes load as, at the parse below. */

    concolic_install_required();
    g_rt = JS_NewRuntime();
    CHECK(g_rt != NULL, "the runtime allocation failed: a dropped engine loses the whole frontier");
    JS_SetMaxStackSize(g_rt, 4 * 1024 * 1024);   /* align quickjs's overflow check with the 8MB wasm stack */
    g_ctx = JS_NewContext(g_rt);
    CHECK(g_ctx != NULL, "the context allocation failed");
    /* DOMException is a Web IDL interface the DOM specs throw by name (NotFoundError, NamespaceError,
       InvalidCharacterError), and the fork implements the whole intrinsic. */
    CHECK(JS_AddIntrinsicDOMException(g_ctx) == 0, "the DOMException intrinsic failed to install");

    concolic_init(g_ctx);
    /* Not a default: an instance that does not know which document it is cannot be reached by a peer, and a
       guessed name would collide with every other instance that guessed the same. */
    DCHECK(doc_id != NULL && *doc_id, "the host started this engine without a document name — an agent is named by its root "
                     "peer instance names this document's flows by that id when it materializes their COW "
                     "segments, so an unnamed document cannot take part in cross-document time travel");
    flow_registry_init(doc_id);
    endpoint_init();
    novelty_set_scope(novelty_scope);
    free(novelty_scope);
    solve_init(g_ctx);

    /* The two hook sets the solver owns, each declared by its own component and shared with test_forced.c. */
    cow_install_time_travel_hooks(engine_gen_fork, engine_flow_timeline, engine_flow_timeline_handle,
                                  engine_flow_timeline_continues, engine_flow_timeline_chain);
    concolic_install_hooks();
    /* A solving instance makes attacker-controlled values symbolic sources; the person's own world reads the
       spec's values, as a browser does, so it runs one concrete path. */
    if (g_observed_world) concolic_declare_browser_only();
    else concolic_install_source_overlay();

    g_pending = qjs_pending_new(url, top_level_url, inherited_csp, inherited_csp_report_only,
                                inherited_csp_self_origin, inherited_coep, inherited_coep_endpoint,
                                inherited_coep_report_only, inherited_coep_report_only_endpoint,
                                inherited_referrer_policy, parent_navigable, opener_navigable, container_policy,
                                ancestor_origins, frame_owner, about_base_url, referrer,
                                creation_flags, np);
    g_pending->origin = origin;   /* taken */
    engine_parse_begin(g_pending, html, html_len, &response_headers, /*is_root*/ true);
    g_pending->response_headers = response_headers;   /* taken */
    g_pending->body_n = html_len;
    return 0;
}

static void qjs_join_install(QjsPendingDocument *p);

/* One work quantum of the root's bundle scan (ENGINE_QUANTUM_WORK of the charge its steps retire): true while
   bytes remain. A step that charges no work ends the quantum after itself, since its cost is unmeasured. */
static bool qjs_load_fill(QjsPendingDocument *p)
{
    ThreadWorkCensus c;
    uint64_t start, before;

    DCHECK(!quantum_slice_open() && cow_current() == NULL && JS_FlowGen() == 0,
           "a document's bundle scan was filled while a flow's slice, capture route or stamp was up — the scan is "
           "the host's own time, between two qjs_step returns");
    DCHECK(p->scan == NULL || p->xscan == NULL, "a pending document holds both an HTML and an XML bundle scan");
    thread_work_census(&c);
    start = c.charged_units;
    while (p->scan && !html_preload_scan_ended(p->scan)) {
        html_preload_scan_step(p->scan);
        thread_work_census(&c);
        if (c.charged_units - start >= (uint64_t)ENGINE_QUANTUM_WORK) return true;
    }
    while (p->xscan && !xml_bundle_scan_ended(p->xscan)) {
        before = c.charged_units;
        xml_bundle_scan_step(p->xscan);
        thread_work_census(&c);
        if (xml_bundle_scan_ended(p->xscan)) return false;
        if (c.charged_units == before || c.charged_units - start >= (uint64_t)ENGINE_QUANTUM_WORK) return true;
    }
    return false;
}

/* The root document's install, once its load has filled (`qjs_load`). */
static void qjs_init_install(QjsPendingDocument *p)
{
    const char *url = p->url, *origin = p->origin, *top_level_url = p->top_level_url;
    NavigationParams *np = &p->np;
    DocumentKind root_kind;
    int root_encoding;

    /* Identity from the document's own executable scripts: a concatenation of them cannot represent
       per-<script> scope and would shift with an inline script the page did not ship. An HTML root's comes from
       HTML §13.2.8's scan of its bytes and an XML root's from core/loader/xml_bundle_scan.h's, and a text root
       has none (HTML §7.5.4's tokenizer is in PLAINTEXT state); every tree is built by its timelines. */
    g_dom = p->dom;
    root_kind = document_load_kind(&p->computed);
    root_encoding = p->encoding;
    if (p->scan) {
        g_bundle_id = html_preload_scan_bundle_id(p->scan);
        html_preload_scan_free(p->scan);
        p->scan = NULL;
    } else if (p->xscan) {
        g_bundle_id = xml_bundle_scan_bundle_id(p->xscan);
        xml_bundle_scan_free(p->xscan);
        p->xscan = NULL;
    } else {
        BundleId none;

        bundle_id_begin(&none);
        g_bundle_id = bundle_id_value(&none);
    }

    /* The web-platform surface, installed on the baseline before any flow runs, so these globals are pre-flow
       state and never land in a delta. What is not built is absent, and the page's own throw names it. */
    engine_agent_init(g_ctx, origin, top_level_url, np->requests_oac, np->opener.value);
    /* §7.4 calls back here for a same-origin child: a same-origin document is a second realm in this heap (HTML's
       similar-origin window agent), and what a document's platform surface is in this build is this file's
       answer. */
    navigable_set_realm_builder(engine_child_realm);
    /* The root navigable is this host's, so its §7.2.3 proxy is minted here, by whoever owns the navigable. */
    {
        /* NULL: this host does not know the navigable's name. A cross-origin opener may have set `name` before
           navigating, which is how window.name is an attacker source, so the read is concolic until stated. */
        /* Which CSP list this document is created with, and CSP §2.2's self-origin of it: one answer from
           §7.1.7's determine-navigation-params-policy-container (core/frame/policy_container.h), shared with the
           other program entry. `origin` is §2.2.2's answer ("response's URL's origin"); the inherited pair is the
           clone of the creator's container relayed off the `navigable.create` notice. The self-origin is its own
           argument because a principal and the origin `'self'` resolves against are different facts, which an
           inherited container makes disagree. It is computed before the mint because §7.1.4.2's step 2 reads its
           embedder policy, and a check after the Document exists could not block it. */
        SerializedPolicyContainer inherited =
            qjs_inherited_container(p->inherited_csp, p->inherited_csp_report_only, p->inherited_csp_self_origin,
                                    p->inherited_coep, p->inherited_coep_endpoint, p->inherited_coep_report_only,
                                    p->inherited_coep_report_only_endpoint, p->inherited_referrer_policy);
        /* §7.5.1's opener policy row for the root Document: §7.1.3's policy obtained from this instance's
           response, the navigable's because §7.1.3.2 and §7.3.2.1 read it off a browsing context's active
           document (core/frame/window_proxy.h). §7.3.1.3's parent, stated by the zone that routed the create,
           decides whether this root is a top-level traversable; navigable_root runs §7.1.4.2 over it. */
        JSValue root_proxy = navigable_root(g_ctx, world_local_doc(), NULL, np->opener.value,
                                            p->parent_navigable, inherited, &np->embedder, p->creation_flags);
        CHECK(!JS_IsException(root_proxy), "the root navigable's WindowProxy could not be allocated");
        navigable_root_take(g_ctx, root_proxy);
        /* §7.3.1.3's other link, before the document below is installed: Permissions Policy §9.5 runs once per
           Document a navigable is given, and for a navigable rooted in a peer's frame tree only the creating
           instance can answer it. §7.3.1.3 creates a navigable and links it afterwards. */
        navigable_root_container(g_ctx, root_proxy, p->container_policy);
        /* §7.2.2.4's opener for that navigable, which an auxiliary one has in the creating instance. */
        navigable_root_opener(g_ctx, root_proxy, p->opener_navigable);
        /* §3.1.3's ancestor origins for that navigable's document, before the install, since §7.3.2.1 reads it
           there (see core/frame/navigable.h). */
        navigable_root_ancestor_origins(g_ctx, root_proxy, p->ancestor_origins);
        /* §15.3.2's container frame element margins, which that navigable's body reads as its third source. */
        navigable_root_frame_owner(g_ctx, root_proxy, p->frame_owner);
        /* §7.5.1's Document, from the navigation params decided above: §7.4.5's final sandboxing flag set, §7.1.7
           step 3's CSP list and §7.1.7's create-a-policy-container-from-a-fetch-response step 4 embedder item are
           `np`'s (core/frame/navigation_params.c); this file says which navigable and which realm. */
        SerializedPolicyContainer response =
            serialized_policy_container(np->csp, np->csp_report_only, origin,
                                        serialized_embedder_policy_of(&np->embedder), np->integrity_policy,
                                        np->referrer_policy);
        SerializedPolicyContainer policy =
            policy_container_determine_navigation_params(url, response, inherited);

        engine_realm_install(g_ctx, g_dom, url, origin, root_kind, policy,
                             serialized_response_permissions_policy(np->permissions_policy,
                                                                    np->permissions_policy_report_only),
                             np->sandbox_flags,
                             /* A document created from a fetched response has no about base URL, and §2.4.3
                                "Document base URLs" then answers its own address. */
                             world_local_doc(), root_proxy, *p->about_base_url ? p->about_base_url : NULL,
                             /*is_iframe_srcdoc*/ *p->about_base_url != '\0');
        /* HTML §13.2.3.2 "Determining the character encoding"'s answer onto the Document, as
           core/frame/navigable.c does: the Document record is the realm builder's product, so this is the first
           moment there is anything to write it on. Without it DOM §4.5 "Interface Document"'s UTF-8 default
           stands for every response. */
        document_set_encoding(g_ctx, root_encoding);
        navigation_timing_create(g_ctx, url, &p->response_headers, p->body_n);
        /* …and HTML §7.7's input from the same response. */
        document_state_x_frame_options(g_ctx, np->x_frame_options, np->n_x_frame_options);
        document_state_referrer(g_ctx, strcmp(p->referrer, "-") ? p->referrer : NULL);
        /* The person's world states its top-level traversable's document, which the oracle's Chrome half observes,
           before any timeline builds its tree (solver/observed_world.h). */
        if (g_observed_world) rendering_shows_frames();
        if (g_observed_world && window_proxy_is_top_level(root_proxy)) observed_world_begin(lxb_dom_interface_document(g_dom));
        {
            /* HTML §7.5's parser, created over the Document that now has its realm, encoding and navigable: its
               scripts run at their end tags and its inserts run their insertion steps. The open is the baseline's;
               the parse is the networking task every timeline takes. The decode lives as long as the agent, since
               a timeline minted later parses it again. */
            JSValue parse = document_parse_task_new(g_ctx, g_dom, engine_load_open(p));

            engine_set_root_parse_task(g_ctx, parse);
            JS_FreeValue(g_ctx, parse);
            g_root_decoded = p->decoded;
            p->decoded = NULL;
            mime_type_free(&p->computed);
        }
        /* §7.4.1.2's request referrer policy of the root's entry: the trusted zone's load of this document
           states none, which is §7.4.2.2's default, the empty string. */
        session_history_set_active_entry_request_referrer_policy(g_ctx, "");
        JS_FreeValue(g_ctx, root_proxy);
    }
    /* The surface is installed, so every member the platform has is declared; a declaration from here on is a
       per-wrapper or per-flow mint, which the pool asserts against. */
    idl_args_seal();

    /* The response is no longer reachable: its decisions are on the Document and the agent's cluster, and nothing
       the bundle runs can ask for a header again. */
    qjs_pending_free(p);
}

/* An entry that hands the frontier a record: refused from the park's first step on, because the member it is for may
   already be written, and its residue would come back without it. */
#define DCHECK_TAKES_ARRIVALS() \
    DCHECK(!engine_parking(), "a record was handed to a frontier being written down — after a step that answered " \
                              "ENGINE_STEP_PARKING the host hands this instance nothing until DONE")

/* A second document of this agent cluster, joined to the instance already running it. `qjs_init` roots the agent
 * (runtime, class registrations, origin, world registry, frontier) once; every other document of this
 * `(browsing-context group, origin)` cluster that this agent did not create arrives here: a same-origin frame the
 * engine never modelled, a second cross-origin child of a peer's page at this origin, a navigation replacing the
 * group's top. HTML puts a similar-origin window agent in one heap and relies on it (§4.5's adopt moves a live
 * node across; `frame.contentWindow.onunload = fn` hands a live closure across).
 * The parameters are the operation's, each meaning what `qjs_init`'s same-named argument means, read once into the
 * decisions §7.5.1 creates a Document from; re-deriving one from the target would join the root document a second
 * time. The target decides its principal, heap, frontier and identity: `qjs_bundle_id` is the agent's frontier
 * key, untouched here, while `doc_id` names the document a peer routes on.
 * One instance per (browsing-context group, origin) is a CHECK: SECURITY.md makes the instance the principal, so a
 * foreign-origin document would be two principals behind one `pageOrigin`. It fails closed on an opaque origin on
 * either side (§7.1.1). The document is opened at the baseline, as the root's is, and parsed by every flow on the
 * one frontier (engine_join_document_parse). A same-origin document nested through a cross-origin one is a child navigable
 * whose parent, container and ancestors live in a peer, which is why those arguments are carried here too. */
QJS_EXPORT int qjs_join(const char *html, unsigned html_len, const char *url, const char *doc_id,
                        const char *headers, const char *top_level_url,
                        const char *inherited_csp, const char *inherited_csp_report_only,
                        const char *inherited_csp_self_origin,
                        const char *inherited_coep, const char *inherited_coep_endpoint,
                        const char *inherited_coep_report_only,
                        const char *inherited_coep_report_only_endpoint,
                        const char *inherited_referrer_policy,
                        const char *parent_navigable, const char *opener_navigable,
                        const char *container_policy,
                        const char *ancestor_origins, const char *frame_owner,
                        const char *creation_sandbox_flags, const char *about_base_url,
                        const char *referrer, const char *arrival)
{
    /* §7.1.5's set for this document's navigable, stated as in qjs_init. */
    SandboxFlags creation_flags = 0;
    HeaderList response_headers;
    NavigationParams np;
    QjsPendingDocument *p;
    uint32_t doc;

    /* A join needs an agent to join (qjs_init) and a frontier for this document's scripts (qjs_begin). A host may
       hold the instance between the two (it reads the bundle id there); a document joined then would never run a
       line and would read as one with no scripts. */
    DCHECK_TAKES_ARRIVALS();
    DCHECK(g_pending == NULL,
           "qjs_join ran while the root document's load was still filling — qjs_load is called until it answers "
           "0 before anything else of this instance");
    DCHECK(g_dom != NULL,
           "qjs_join ran on an instance qjs_init never rooted — a join ADDS a document to a LIVE agent, so "
           "there is no runtime to build its realm in, no origin to check it against and no heap for its tree");
    DCHECK(g_begun,
           "qjs_join ran before qjs_begin seeded the frontier — a joined document's scripts are members of the "
           "ONE frontier, and there is no session for them to be members of yet");
    CHECK(html != NULL, "a document joined this agent with no bytes at all — a join ADDS a Document, and there "
                        "is no tree to build from nothing");
    DCHECK(about_base_url != NULL && !*about_base_url,
           "an iframe srcdoc document was joined to this agent — its origin is opaque where another instance creates "
           "it, and an opaque origin is an agent cluster of its own");
    /* The same two-sided read `qjs_init` makes. */
    DCHECK(html[html_len] == '\0',
           "a joined document's bytes carry no guard byte at their stated length — the ABI placement writes "
           "one past the sequence so that a length and a C read cannot disagree silently");

    /* At the baseline, as the root document is built: the realm's time origin, its tree and its script rows are
       the agent's, not the held flow's whose delta a yield leaves applied. */
    engine_host_baseline();
    /* The principal, before anything is built from the bytes: §7.1.1's same origin of the agent's record against
       this document's address, asked first because the parse into the agent's arenas, the realm and the flow
       cannot be undone once done. */
    {
        UrlRecord rec;

        CHECK(url != NULL && *url && url_parse(&rec, url, strlen(url), NULL),
              "a document was joined to this agent without an ADDRESS — a document is loaded FROM somewhere, "
              "and every relative URL it builds resolves against it");
        CHECK(origin_same_as_url(origin_agent(), &rec),
              "a document whose origin is NOT this agent's principal was joined to it — an instance is an "
              "ORIGIN-KEYED AGENT CLUSTER and SECURITY.md makes the instance the principal, so this would put "
              "TWO origins behind one credentialed-read principal and behind one `pageOrigin`. A cross-origin "
              "document is a SECOND INSTANCE the trusted zone provisions, never a second realm in this heap");
        url_record_free(&rec);
    }
    CHECK(top_level_url != NULL && *top_level_url,
          "a document was joined with no TOP-LEVEL CREATION URL — HTML §8.1.3.5 reads it to decide whether "
          "this document's realm is a secure context, and Web IDL §3.3.13's members exist or do not by that "
          "answer, so the platform surface this document's bundle runs against would be a guess. Only the "
          "trusted zone knows what embeds a document of this instance");
    DCHECK(doc_id != NULL && *doc_id,
           "a document was joined with no NAME — a peer routes a delivery and a cross-agent operation on that "
           "name, and every flow of this document mints its worlds under it, so an unnamed document can take "
           "no part in cross-document time travel");

    /* §7.4.2.1 "Supporting concepts"'s target snapshot params' sandboxing flags for the joined navigable, which the
       zone states. §7.1.5's sandboxed origin flag cannot be present (it forces an opaque origin, which the
       principal CHECK above refuses), and that is asserted; the rest of the set can be:
       `<iframe sandbox="allow-same-origin allow-scripts" src="https://cdn/…">` in a page at another origin leaves
       fourteen flags set and puts the child in the cdn's cluster. Parsed, then asserted, as in
       qjs_inherited_container. */
    {
        bool ok = sandbox_flags_of_serialized(creation_sandbox_flags, &creation_flags);

        (void)ok;
        DCHECK(ok,
               "a document joined this agent with no readable §7.1.5 CREATION SANDBOXING FLAG SET — the "
               "creating instance writes that section's own flag names comma-separated onto its "
               "`navigable.create` notice, and `none` for the empty set, so a field that is empty or carries a "
               "word outside those names is a relay that stopped writing it rather than a navigable with no "
               "flags. Read as the empty set it would join a sandboxed frame's document with its sandbox "
               "deleted — the forms, the modals and the downloads its embedder's markup forbids");
        DCHECK(!(creation_flags & SANDBOX_ORIGIN),
               "a document carrying §7.1.5's SANDBOXED ORIGIN flag was JOINED to this agent — that flag makes "
               "§7.3.2.1's determine the origin mint a fresh OPAQUE origin, which is same origin with nothing, "
               "so such a document shares an agent cluster with NO other document and can never be a second "
               "realm in this heap. The principal CHECK above should have refused it first, so reaching this "
               "line means the trusted zone routed a join for a cluster key it derived without the flag set it "
               "had just been told");
    }
    memset(&response_headers, 0, sizeof response_headers);
    header_list_parse_field_lines(&response_headers, headers);
    navigation_params_from_response(&np, &response_headers, creation_flags,
                                    secure_context_url_potentially_trustworthy(top_level_url));
    if (!qjs_framing_admitted(&np, url, ancestor_origins)) {
        html = "";
        html_len = 0;
    }
    /* Held past the parse, for qjs_init's reason: §7.4.5 reads this response for its navigation params and for
       the computed type the parse dispatches on. */

    /* This agent holds it, said before the realm is built: §7.2.3's mint below asserts it, and it makes every
       same-origin read through this document answer in this turn rather than suspend on a nonexistent peer. */
    doc = world_doc_intern(doc_id);
    DCHECK(!world_doc_hosted(doc),
           "the document this join names is one this agent ALREADY holds — a document is joined once, and "
           "building a second realm for a name that already answers with one would leave every peer's route "
           "to it resolving to whichever of the two the registry wrote last");
    world_doc_adopt(doc);
    p = qjs_pending_new(url, top_level_url, inherited_csp, inherited_csp_report_only, inherited_csp_self_origin,
                        inherited_coep, inherited_coep_endpoint, inherited_coep_report_only,
                        inherited_coep_report_only_endpoint, inherited_referrer_policy, parent_navigable,
                        opener_navigable, container_policy, ancestor_origins, frame_owner, about_base_url, referrer,
                                creation_flags, np);
    p->doc = doc;
    p->arrival = qjs_own(arrival);
    engine_parse_begin(p, html, html_len, &response_headers, /*is_root*/ false);
    p->response_headers = response_headers;   /* taken */
    p->body_n = html_len;
    qjs_join_install(p);
    return 0;
}

/* A joined document's install, once its load has filled (`qjs_load`). */
static void qjs_join_install(QjsPendingDocument *p)
{
    const char *url = p->url, *top_level_url = p->top_level_url;
    NavigationParams *np = &p->np;
    uint32_t doc = p->doc;
    DocumentKind joined_kind;
    int joined_encoding;
    lxb_html_document_t *dom;
    JSContext *cctx;
    /* The document's tree is built by its timelines' parse, as the root's is. */
    JSValue parse = JS_UNDEFINED;
    char *decoded = NULL;

    dom = p->dom;
    joined_kind = document_load_kind(&p->computed);
    joined_encoding = p->encoding;
    cctx = engine_realm_new(g_rt, top_level_url, JS_UNDEFINED);   /* created by this build */
    {
        /* NULL: this host does not know the navigable's name. Whoever embeds this document (a peer or the browser)
           created the navigable, and a peer's `navigable.create` notice carries no name, so `window.name` reads
           concolic until stated; `window_proxy_new_self` spells that with a NULL, which §7.4's mint cannot.
           The principal is the agent's own record, which the CHECK above made the right answer. CSP §2.2's
           self-origin is resolved with the list it belongs to, since a document reaching this entry is one another
           instance announced, so an inherited container is the ordinary case. It is computed before the mint, for
           qjs_init's reason (§7.1.4.2 step 2 reads its embedder policy). */
        SerializedPolicyContainer inherited =
            qjs_inherited_container(p->inherited_csp, p->inherited_csp_report_only, p->inherited_csp_self_origin,
                                    p->inherited_coep, p->inherited_coep_endpoint, p->inherited_coep_report_only,
                                    p->inherited_coep_report_only_endpoint, p->inherited_referrer_policy);
        /* §7.5.1's opener policy row for the joined Document, from its own response's header list, and §7.3.1.3's
           parent: a same-origin document nested through a cross-origin one belongs to this cluster and to another
           instance's frame tree at once. */
        JSValue proxy = navigable_root(cctx, doc, NULL, np->opener.value, p->parent_navigable, inherited,
                                       &np->embedder, p->creation_flags);

        CHECK(!JS_IsException(proxy), "the joined navigable's WindowProxy could not be allocated");
        /* §7.3.1.3's container, for qjs_init's reason: a document nested through a cross-origin one has both of
           its §7.3.1.3 links in a peer instance. */
        navigable_root_container(cctx, proxy, p->container_policy);
        /* §7.2.2.4's opener, stated as in qjs_init. */
        navigable_root_opener(cctx, proxy, p->opener_navigable);
        /* §3.1.3's ancestor origins for that navigable's document, composed in the peer that holds them. */
        navigable_root_ancestor_origins(cctx, proxy, p->ancestor_origins);
        /* §15.3.2's container frame element margins, stated as in qjs_init. */
        navigable_root_frame_owner(cctx, proxy, p->frame_owner);
        SerializedPolicyContainer response =
            serialized_policy_container(np->csp, np->csp_report_only, origin_serialized(origin_agent()),
                                        serialized_embedder_policy_of(&np->embedder), np->integrity_policy,
                                        np->referrer_policy);
        SerializedPolicyContainer policy =
            policy_container_determine_navigation_params(url, response, inherited);

        engine_realm_install(cctx, dom, url, origin_serialized(origin_agent()), joined_kind, policy,
                             serialized_response_permissions_policy(np->permissions_policy,
                                                                    np->permissions_policy_report_only),
                             np->sandbox_flags, doc, proxy,
                             /* a joined document is a second response of this cluster; see the root's install
                                for why §7.4's about base URL is null */
                             /*about_base_url*/ NULL, /*is_iframe_srcdoc*/ false);
        /* §13.2.3.2's answer onto this document, decoded with its own encoding, for qjs_init's reason. */
        document_set_encoding(cctx, joined_encoding);
        navigation_timing_create(cctx, url, &p->response_headers, p->body_n);
        document_state_x_frame_options(cctx, np->x_frame_options, np->n_x_frame_options);
        document_state_referrer(cctx, strcmp(p->referrer, "-") ? p->referrer : NULL);
        /* HTML §7.5's parser over the Document that now has its realm, encoding and navigable, opened on the
           baseline for every timeline, as the root's is (qjs_init_install). The decode lives as long as the agent,
           since a timeline minted later parses it again. */
        parse = document_parse_task_new(cctx, dom, engine_load_open(p));
        decoded = p->decoded;
        p->decoded = NULL;
        mime_type_free(&p->computed);
        /* …and its entry's request referrer policy, for the root's reason. */
        session_history_set_active_entry_request_referrer_policy(cctx, "");
        JS_FreeValue(cctx, proxy);
    }

    if (g_joined_n == g_joined_cap) {
        int cap = g_joined_cap ? g_joined_cap * 2 : 4;
        JSContext **c = realloc(g_joined_ctx, (size_t)cap * sizeof *c);
        lxb_html_document_t **d = realloc(g_joined_dom, (size_t)cap * sizeof *d);
        char **b = realloc(g_joined_decoded, (size_t)cap * sizeof *b);

        CHECK(c != NULL && d != NULL && b != NULL,
              "the host ran out of memory recording a joined document — an unrecorded one is a realm and a tree "
              "nothing gives back at teardown");
        g_joined_ctx = c;
        g_joined_dom = d;
        g_joined_decoded = b;
        g_joined_cap = cap;
    }
    g_joined_ctx[g_joined_n] = cctx;
    g_joined_dom[g_joined_n] = dom;
    g_joined_decoded[g_joined_n] = decoded;
    g_joined_n++;

    /* The document runs its own scripts as its timelines' parse reaches them: a Document given a realm, a tree and
       a WindowProxy but never seeded contributes no endpoints. */
    engine_join_document_parse(cctx, doc, parse, engine_arrival_of_token(p->arrival));
    JS_FreeValue(cctx, parse);
    qjs_pending_free(p);
}

/* The root document's bundle scan, which qjs_init began, filled for one work quantum (qjs_load_fill) and then
   handed back to the host: 1 while bytes remain, 0 once the scan has ended and the root's realm, navigable and
   parse task are installed. The host calls this until it answers 0 and calls nothing else of this instance in
   between; the bundle id is the scan's. */
QJS_EXPORT int qjs_load(void)
{
    QjsPendingDocument *p = g_pending;

    DCHECK(p != NULL, "qjs_load ran with no document load begun — qjs_init begins one");
    if (qjs_load_fill(p)) return 1;
    g_pending = NULL;
    qjs_init_install(p);
    return 0;
}

/* CSP §4.1.2 "Should request be blocked by Content Security Policy?" for a request to `url` with Fetch §2.2.5
   destination `destination`, made by document `doc_id`, asked for its answer alone: the Send panel shows the
   frame's verdict on a request the person composed, and the trusted zone holds no CSP matcher. Nothing is
   reported and no event is queued (asserted), and no flow runs. The request is a fresh one whose creating
   algorithm states no CSP metadata (Fetch §5.4 "Request class") and has a redirect count of 0. Answers
   `allowed`, or `blocked<TAB>` and the §6.8.4 directive that refused it. The string is this entry's and stays
   valid until its next call.

   Named residual. Not covered: a report-only policy, which §4.1.2 skips. Next diff builds: CSP §4.1.1's
   question asked for its answer alone, and `report-only<TAB>directive` where only a report-only policy is
   violated. Absence shows as: `allowed` for a request that a report-only policy refuses. */
QJS_EXPORT const char *qjs_check_request_policy(const char *doc_id, const char *url, const char *destination)
{
    static char *answer;
    const CspDirective *governing;
    CspRequestVerdict verdict;
    unsigned long reports_before;
    UrlRecord rec;
    uint32_t doc;

    DCHECK(g_begun, "a request policy was asked of an engine whose frontier was never seeded");
    DCHECK(doc_id != NULL && *doc_id && url != NULL && destination != NULL,
           "a request policy was asked with no document, no URL or no destination");
    DCHECK(*destination == '\0' || fetch_is_destination_type(destination),
           "a request policy was asked for a destination outside Fetch §2.2.5's enumeration");
    doc = world_doc_intern(doc_id);
    url_record_init(&rec);
    /* The zone sends a URL its own parser serialized, and a serialized URL parses against no base. */
    if (!url_parse(&rec, url, strlen(url), NULL)) {
        DFAIL("a request policy was asked for a URL the URL parser refuses — the zone sends `new URL(x).href`, "
              "which parses against no base");
        url_record_free(&rec);
        return "unknown";
    }
    reports_before = csp_violation_reports();
    verdict = policy_request_verdict(engine_document_policy(doc), &rec, destination,
                                     csp_request_metadata_unstated(), /*redirect count*/ 0, &governing);
    url_record_free(&rec);
    DCHECK(csp_violation_reports() == reports_before,
           "asking CSP §4.1.2 for its answer alone reached §5.5 \"Report a violation\" — the question changed "
           "the document it asked about");
    free(answer);
    if (verdict == CSP_REQUEST_ALLOWED) {
        answer = strdup("allowed");
    } else {
        answer = malloc(sizeof "blocked\t" + governing->name.n);
        CHECK(answer != NULL, "OOM composing a request policy answer");
        memcpy(answer, "blocked\t", sizeof "blocked\t" - 1);
        memcpy(answer + sizeof "blocked\t" - 1, governing->name.p, governing->name.n);
        answer[sizeof "blocked\t" - 1 + governing->name.n] = '\0';
    }
    CHECK(answer != NULL, "OOM composing a request policy answer");
    return answer;
}

/* HTML §7.1.7 Policy containers' referrer policy item of document `doc_id`'s container, as this instance built it:
 * §7.1.7's "create a policy container from a fetch response" sets it from Referrer Policy §8.1 over the response,
 * and the install runs HTML §4.2.5.1's `referrer` steps for each `<meta>` the parse inserted
 * (core/dom/document.c). The trusted zone asks right after `Begin` or `Join` returns, before any step, so the
 * answer is the parse's and no script's. "" is a container stating no policy. The string is the container's and
 * stays valid until the item is next set. */
QJS_EXPORT const char *qjs_referrer_policy(const char *doc_id)
{
    DCHECK(g_begun, "a document's referrer policy was asked of an engine whose frontier was never seeded");
    DCHECK(doc_id != NULL && *doc_id, "a document's referrer policy was asked with no document name");
    return policy_container_referrer_policy(engine_document_policy(world_doc_intern(doc_id)));
}

/* The frontier key's document half, a pure scan of the root document qjs_load installed. */
QJS_EXPORT unsigned qjs_bundle_id(void)
{
    DCHECK(g_dom != NULL && g_pending == NULL,
           "qjs_bundle_id was asked before the root document's load ended — qjs_load answers 0 when it has");
    return g_bundle_id;
}

/* The stall question is the engine's, over the engine's registers (engine.h's engine_host_owes); no host restates
   it, so every driver asks both the pending-fetch and host-request registers. */

/* A peer holds a reference into this instance's document, so its timelines may not run out (solver/engine.h's
 * engine_set_referenced). Only the party that provisioned the instance knows another agent created its navigable,
 * so the trusted zone states it; without it a cross-origin child's frontier drains and its creator's first
 * `otherW.length` arrives at a document with no timeline (engine_perform's count assert and engine_route's
 * drained-instance assert name that from the far side). It is stated before the frontier is seeded, since it
 * decides whether the last timeline finishes. It is not a
 * session fact: a parked instance resumes into the same provisioning (the routing name is stable across a park,
 * solver/world.h), so it survives qjs_teardown. */
QJS_EXPORT void qjs_set_referenced(int referenced)
{
    DCHECK(g_ctx != NULL, "qjs_set_referenced ran before qjs_init built the context — the statement is about "
                          "THIS instance's document, and there is no document yet for a peer to hold a "
                          "reference into");
    DCHECK(!g_begun, "a peer's reference into this document was declared after the frontier was seeded — the "
                     "flag decides whether the LAST timeline may finish, so a session that has already begun "
                     "may already have taken that decision and closed over the flows this was meant to keep");
    DCHECK(referenced == 0 || referenced == 1,
           "a peer reference was declared with something that is neither of the two answers — the host either "
           "provisioned this instance for a navigable another agent created or it did not, and a third value "
           "would be read by whichever arm the scheduler's test happens to be written as");
    /* A 0 says the provisioning gave no reference. It leaves standing one the parse inside qjs_init already
       raised: markup that creates a cross-origin `<iframe>` makes this document the child's `parent`. */
    if (referenced) engine_set_referenced(1);
}

/* How this instance's document was reached (solver/engine.h's engine_set_arrival), as the arrival word the
 * provisioning host composed: the trusted zone's reach grade and the navigation's drive and witness marks, or
 * `observed,undriven,unpinned` for one a person named. Like the peer reference it is a provisioning fact, stated
 * after qjs_init and before qjs_begin, and it survives qjs_teardown. */
QJS_EXPORT void qjs_set_arrival(const char *arrival)
{
    DCHECK(g_ctx != NULL, "qjs_set_arrival ran before qjs_init built the context — the statement is about this "
                          "instance's document, and there is no document yet");
    DCHECK(!g_begun, "this document's arrival was stated after the frontier was seeded — the boot flow's grade "
                     "is taken from it before its seed parks a request");
    engine_set_arrival(engine_arrival_of_token(arrival));
}

/* The attacker's site the person configured in the trusted zone (solver/concolic.h's
   concolic_set_attacker_site), stated after qjs_init and before qjs_begin like the arrival: every origin a
   cross-document-message search composes, and every attacker page a delivery names, is under it. The zone
   states it only for a host it has parsed as letter-digit-hyphen labels; the C entry CHECKs the same. */
QJS_EXPORT void qjs_set_attacker_site(const char *site)
{
    DCHECK(g_ctx != NULL, "qjs_set_attacker_site ran before qjs_init built the context");
    DCHECK(!g_begun, "the attacker's site was stated after the frontier was seeded — a search may already "
                     "have composed its origins under the previous site");
    concolic_set_attacker_site(site);
}

/* A verify session's re-fire (solver/solve.h's solve_recipe_member): `recipe_hex` is the lower-case hex of a
   finding's recipe octets as the zone carried it from the instance that fired it, and `marker` the session's own,
   which the zone minted. Stated after qjs_init and before qjs_begin, so engine_sched_begin seeds only the recipe.
   The hex is input another instance wrote, so a malformed one is refused; the marker is the zone's, so its class
   is CHECKed. Answers "" when queued, else the refusal (static). */
QJS_EXPORT const char *qjs_refire(const char *recipe_hex, const char *marker)
{
    size_t n, i;
    char *text;
    const char *why = NULL;
    int ok;

    DCHECK(g_ctx != NULL, "qjs_refire ran before qjs_init built the context");
    DCHECK(!g_begun, "a re-fire was stated after the frontier was seeded — engine_sched_begin seeds a handed "
                     "recipe in place of a boot flow, so a later one would be a member of a session it never begins");
    n = strlen(recipe_hex);
    if (n == 0 || n % 2 || strspn(recipe_hex, "0123456789abcdef") != n)
        return "the recipe is not lower-case hex of whole octets";
    text = malloc(n / 2);
    CHECK(text != NULL, "qjs_refire: OOM decoding a recipe");
    for (i = 0; i < n / 2; i++) {
        const char h = recipe_hex[2 * i], l = recipe_hex[2 * i + 1];

        text[i] = (char)(((h <= '9' ? h - '0' : h - 'a' + 10) << 4) | (l <= '9' ? l - '0' : l - 'a' + 10));
    }
    ok = solve_recipe_member(text, n / 2, marker, &why);
    free(text);
    DCHECKF(ok == (why == NULL), "solve_recipe_member answered %d beside the refusal %s — it names a reason "
            "exactly when it queues nothing", ok, why ? why : "(none)");
    return ok ? "" : why;
}

/* The profile's popups content setting allows popups, so the popup blocker HTML §7.3.1.7 step 8 consults
   (navigable.c) is off for this instance. */
QJS_EXPORT void qjs_set_popups_allowed(void)
{
    DCHECK(g_ctx == NULL && navigable_popup_blocker(),
           "qjs_set_popups_allowed was stated after qjs_init, or twice");
    navigable_set_popup_blocker(false);
}

/* This instance runs the person's own world: the document the person browses, as a browser runs it. Its realm
   reads the spec's values (concolic_declare_browser_only) and its session does not fork (engine_sched_begin's
   `forking` 0), so it executes exactly the observed world and nothing a solving schedule ranks. Stated once,
   before qjs_init, because the source overlay is installed there and every realm is built under the answer. */
QJS_EXPORT void qjs_set_observed_world(void)
{
    DCHECK(g_ctx == NULL && !g_observed_world,
           "qjs_set_observed_world was stated after qjs_init built the realm, or twice — the realm's sources were "
           "already decided");
    g_observed_world = 1;
}

/* This instance's page reaches the network, so its timers and frames keep real time (solver/engine.h's
   engine_pace_clock). Stated after qjs_set_observed_world and before qjs_begin. */
QJS_EXPORT void qjs_pace_clock(void)
{
    DCHECK(g_observed_world && !g_begun, "an instance's clock was paced though it does not run the person's world, or "
                                         "after its frontier was seeded");
    engine_pace_clock();
}

/* The moment a stalled step's timeline waits for real time to reach, in milliseconds of its clock as `%.17g`; "0" when
   none does. Valid until the next ask. */
QJS_EXPORT const char *qjs_paced_wait(void)
{
    static char ms[32];

    snprintf(ms, sizeof ms, "%.17g", engine_paced_wait());
    return ms;
}

/* Real time has reached that moment. Between steps. */
QJS_EXPORT void qjs_paced_reached(double ms)
{
    DCHECK_TAKES_ARRIVALS();
    engine_paced_reached(ms);
}

/* A window presents the person's world to the person (solver/engine.h's engine_set_presented): its timeline lives
   while the window is open, waiting on the host for the person's next act when its task sources drain, and the
   window closing is the host's stop. Stated after qjs_set_observed_world and before qjs_begin, since it decides
   whether the last timeline finishes. */
QJS_EXPORT void qjs_set_presented(void)
{
    DCHECK(g_observed_world, "a window was said to present an instance that does not run the person's world — "
                             "only the person's own world is shown to them");
    DCHECK(!g_begun, "a window's presentation was stated after the frontier was seeded");
    DCHECK(g_ctx == NULL, "a window's presentation was stated after qjs_init, whose root navigable was minted "
                          "showing no display reading of the window's");
    for (int a = ENV_VIEWPORT_SIZE; a <= ENV_SCREEN_DEPTH; a++)
        DCHECKF(env_record_stated((EnvApi)a), "a window presents an instance whose display entry %d the host did not state "
                "before qjs_init, so the page ran under the modelled display rather than the window's", (int)a);
    engine_set_presented();
}

/* The person's pointer acted over document `doc` of this instance (solver/world.h's document name), solver/engine.h's
   EnginePointer members: queued for that document's next task boundary (engine_person_pointer). The zone's hit test over
   the composed surfaces chose the document, the top-level one or a child it embeds, and translated the point through the
   embedding; from a press until every button is up it is the press's. Host time, between steps, after qjs_begin. */
QJS_EXPORT void qjs_person_pointer(const char *doc, int kind, double client_x, double client_y, double screen_x,
                                   double screen_y, double movement_x, double movement_y, int button, int buttons,
                                   int modifiers, int clicks, unsigned act)
{
    EnginePointer a = { .kind = (EnginePointerKind)kind, .client_x = client_x, .client_y = client_y, .screen_x = screen_x,
                        .screen_y = screen_y, .movement_x = movement_x, .movement_y = movement_y, .button = button,
                        .buttons = (uint32_t)buttons, .modifiers = (uint32_t)modifiers, .clicks = clicks, .act = act };
    bool pressing = kind == ENGINE_POINTER_PRESS;

    DCHECK_TAKES_ARRIVALS();
    DCHECK(g_begun && g_observed_world, "the person's pointer act was handed to an instance that does not run the "
                                        "person's world, or before its frontier was seeded");
    CHECK(doc != NULL && doc[0] != '\0', "the person's pointer act was handed with no document name");
    DCHECKF(kind >= ENGINE_POINTER_MOVE && kind <= ENGINE_POINTER_LEAVE && isfinite(client_x) && isfinite(client_y) &&
                button >= 0 && button <= 2 && buttons >= 0 && buttons <= 7 && modifiers >= 0 &&
                modifiers <= (int)ENGINE_KEY_ALL && act != 0 && (pressing ? clicks >= 1 && buttons != 0 : clicks >= 0),
            "the zone's pointer act is none: kind %d at (%g, %g), button %d of %d, modifiers %d, clicks %d, act %u", kind,
            client_x, client_y, button, buttons, modifiers, clicks, act);
    engine_person_pointer(world_doc_intern(doc), &a);
}

/* Whether a move the zone handed still waits for its timeline (engine_person_move_waiting). Host time, between steps. */
QJS_EXPORT int qjs_person_move_waiting(void)
{
    return engine_person_move_waiting();
}

/* The person turned a mouse wheel by (`delta_x`, `delta_y`) CSS pixels over document `doc`, at qjs_person_pointer's point
   and routed as it is, with the ENGINE_KEY_* `modifiers` held: queued for that document's next task boundary
   (engine_person_wheel). Host time, between steps, after qjs_begin. */
QJS_EXPORT void qjs_person_wheel(const char *doc, double client_x, double client_y, double screen_x,
                                 double screen_y, double delta_x, double delta_y, int modifiers)
{
    EngineWheel w = { client_x, client_y, screen_x, screen_y, delta_x, delta_y, (uint32_t)modifiers };

    DCHECK_TAKES_ARRIVALS();
    DCHECK(g_begun && g_observed_world, "the person's wheel was handed to an instance that does not run the "
                                        "person's world, or before its frontier was seeded");
    CHECK(doc != NULL && doc[0] != '\0', "the person's wheel was handed with no document name");
    DCHECKF(isfinite(delta_x) && isfinite(delta_y) && (delta_x != 0.0 || delta_y != 0.0) && modifiers >= 0 &&
                modifiers <= (int)ENGINE_KEY_ALL,
            "the zone's wheel turns by (%g, %g) with modifiers %d", delta_x, delta_y, modifiers);
    engine_person_wheel(world_doc_intern(doc), &w);
}

/* The person's back or forward button, a traversal of the presented traversable by `delta` (never 0) to an entry
   of its active document, as the zone's session history found it: queued for its next task boundary
   (engine_person_traverse). Host time, between steps, after qjs_begin. */
QJS_EXPORT void qjs_person_traverse(int delta)
{
    DCHECK_TAKES_ARRIVALS();
    DCHECK(g_begun && g_observed_world, "the person's history traversal was handed to an instance that does not run "
                                        "the person's world, or before its frontier was seeded");
    engine_person_traverse((int32_t)delta);
}

/* The person entered an address that differs from the presented document's in its fragment alone, `url` serialized:
   queued for its next task boundary (engine_person_fragment). Host time, between steps, after qjs_begin. */
QJS_EXPORT void qjs_person_fragment(const char *url)
{
    DCHECK_TAKES_ARRIVALS();
    DCHECK(g_begun && g_observed_world, "the person's fragment navigation was handed to an instance that does not run "
                                        "the person's world, or before its frontier was seeded");
    CHECK(url != NULL && strchr(url, '#') != NULL, "the zone handed a fragment navigation to an address with none");
    engine_person_fragment(url);
}

/* The person chose the editing command of that name in the window's own menu, or its stop button, "Stop": queued for the presented document's next
   task boundary (engine_person_command). Host time, between steps, after qjs_begin. */
QJS_EXPORT void qjs_person_command(const char *command)
{
    DCHECK_TAKES_ARRIVALS();
    DCHECK(g_begun && g_observed_world, "the person's command was handed to an instance that does not run the person's "
                                        "world, or before its frontier was seeded");
    CHECK(command != NULL && (!strcmp(command, "Stop") || editing_behavior_command_named(command) != EDITOR_NONE),
          "the zone handed a command the window does not have");
    engine_person_command(command);
}

/* The session history entry the zone seats the root Document at (core/frame/session_history.h's session_history_seat_entry).
   After qjs_init and before the Document's first script; a Document that replaces another one's page waits for that one's
   unload, so its entry is stated once the zone knows it. */
QJS_EXPORT void qjs_seat_history_entry(const char *record)
{
    DCHECK(g_ctx != NULL && flow_running() == NULL, "a history entry was seated in no Document, or while a timeline runs");
    CHECK(record != NULL, "the zone seated no history entry");
    session_history_seat_entry(g_ctx, record);
}

/* The person opened a finding's proof, the address this instance's document is loaded from: its witness's marker is
   watched for (solver/solve.h's solve_watch_proof). Stated after qjs_init and before qjs_begin. */
QJS_EXPORT void qjs_watch_proof(const char *marker)
{
    DCHECK(g_ctx != NULL && !g_begun && g_observed_world,
           "a proof was watched for outside the person's world, or after its frontier was seeded");
    CHECK(marker != NULL, "the zone handed a proof to watch for with no marker");
    solve_watch_proof(marker);
}

/* This instance's root document was not loaded by an attack's own open of its address, and `seen` is how its server was seen to
   tell the two apart (solver/attack.h's attack_set_seen). Stated after qjs_init and before qjs_begin. */
QJS_EXPORT void qjs_set_seen(const char *seen)
{
    DCHECK(g_ctx != NULL && !g_begun && !g_observed_world,
           "how a root was asked for was stated of the person's world, or after its frontier was seeded");
    CHECK(seen != NULL, "the zone stated nothing of how a root was asked for");
    attack_set_seen(seen);
}

/* The pages that use what this instance's page stores (solver/state_chain.h's state_chain_set_readers). Stated after qjs_init
   and before qjs_begin. */
QJS_EXPORT void qjs_set_readers(const char *lines)
{
    DCHECK(g_ctx != NULL && !g_begun && !g_observed_world,
           "a page's readers were stated of the person's world, or after its frontier was seeded");
    CHECK(lines != NULL && *lines, "the zone stated no reader of a page's state");
    state_chain_set_readers(lines);
}

/* The person pressed (`pressed` 1) or released (0) a key in the window presenting this instance, solver/engine.h's
   EngineKey members: queued for the top-level document's next task boundary (engine_person_key). Host time,
   between steps, after qjs_begin. The zone composed the key, so its shape is asserted. */
QJS_EXPORT void qjs_person_key(int pressed, const char *key, const char *code, const char *text, int location,
                               int key_code, int modifiers, int repeat)
{
    EngineKey k = { .pressed = pressed != 0, .repeat = repeat != 0, .key = key, .code = code, .text = text,
                    .location = (uint32_t)location, .key_code = (uint32_t)key_code, .modifiers = (uint32_t)modifiers };

    DCHECK_TAKES_ARRIVALS();
    DCHECK(g_begun && g_observed_world, "the person's key was handed to an instance that does not run the "
                                        "person's world, or before its frontier was seeded");
    CHECK(key != NULL && code != NULL && text != NULL, "qjs_person_key was handed no key, code or text");
    DCHECKF((pressed == 0 || pressed == 1) && (repeat == 0 || repeat == 1) && location >= 0 && location <= 3 &&
                key_code >= 0 && modifiers >= 0 && modifiers <= (int)ENGINE_KEY_ALL && *key != '\0' &&
                (pressed || *text == '\0'),
            "the zone's key is not one UI Events states: pressed %d repeat %d location %d keyCode %d modifiers %d "
            "key \"%s\" text \"%s\"", pressed, repeat, location, key_code, modifiers, key, text);
    engine_person_key(&k);
}

/* This solving instance re-executes the person's presented world: the zone relays each act that world performs
   (qjs_person_act) until it ends (qjs_person_ended), and a timeline at rest that has performed every act relayed
   waits for the next (solver/act_replay.h). Stated before qjs_begin, since it decides whether the last timeline
   finishes. */
QJS_EXPORT void qjs_set_replays_person(void)
{
    DCHECK(!g_observed_world && !g_begun, "qjs_set_replays_person was stated of the person's own world, or after the "
                                          "frontier was seeded");
    engine_replays_person();
}

/* The person's next act, as the person's world stated it in its `person.act` notice after the operation name
   (solver/act_replay.h's record), relayed by the zone. Answers "" or why the record is refused, taking nothing; a
   zone that relayed a refused record fails the instance that stated it. Host time, between steps, after
   qjs_begin. */
QJS_EXPORT const char *qjs_person_act(const char *record)
{
    const char *why;

    DCHECK_TAKES_ARRIVALS();
    DCHECK(g_begun && !g_observed_world, "the person's act was relayed to the person's own world, or before the "
                                         "frontier was seeded");
    CHECK(record != NULL, "qjs_person_act was handed no record");
    why = engine_person_act_relayed(record);
    return why ? why : "";
}

/* The person's world this instance re-executes ended: no act is relayed after those already relayed. Host time,
   between steps, after qjs_begin. */
QJS_EXPORT void qjs_person_ended(void)
{
    DCHECK_TAKES_ARRIVALS();
    DCHECK(g_begun && !g_observed_world, "the person's world's end was stated to the person's own world, or before "
                                         "the frontier was seeded");
    engine_person_world_ended();
}

/* The display's next reading the person's window stated with a resize, one `viewport-size k` and one `window-rect
   k` line (solver/env_record.h), adopted into this instance's record before the person's world's resize act is
   relayed (qjs_person_act), so the re-execution's resize shows reading k as the person's did. Answers "" or why the
   lines are not the next reading, adopting nothing; a zone that sent refused lines fails the instance. Host time,
   between steps, after qjs_begin. */
QJS_EXPORT const char *qjs_person_display(const char *lines)
{
    uint32_t call;
    const char *why;

    DCHECK_TAKES_ARRIVALS();
    DCHECK(g_begun && !g_observed_world, "the person's display reading was relayed to the person's own world, or "
                                         "before the frontier was seeded");
    CHECK(lines != NULL, "qjs_person_display was handed no text");
    why = env_record_adopt_display_reading(lines, &call);
    return why ? why : "";
}

/* The person left the window's top-level traversable: navigated it to a document another instance holds
   (`closed` 0), handed to the presented instance, or closed the window (`closed` 1), handed to every instance of the
   person's world. The presented document is unloaded, or every top-level traversable this instance holds the active
   document of closed, at its next task boundary (engine_person_leave); a navigation's unload states `unload.done`
   when it ends. Host time, between steps, after qjs_begin; the last act the zone hands it. */
QJS_EXPORT void qjs_person_leave(int closed)
{
    DCHECK_TAKES_ARRIVALS();
    DCHECK(g_begun && g_observed_world, "the person left an instance that does not run the person's world, or "
                                        "before its frontier was seeded");
    CHECKF(closed == 0 || closed == 1, "the zone handed a leave whose closed flag is %d", closed);
    engine_person_leave(closed != 0);
}

/* The person asked to close the browser, handed to an instance of the person's world: the check if unloading is
   canceled of each top-level traversable it holds runs at its next task boundary and states `quit.checked` when done
   (engine_person_quit). Host time, between steps, after qjs_begin. */
QJS_EXPORT void qjs_person_quit(void)
{
    DCHECK_TAKES_ARRIVALS();
    DCHECK(g_begun && g_observed_world, "the person asked to close the browser of an instance that does not run the "
                                        "person's world, or before its frontier was seeded");
    engine_person_quit();
}

/* The person began a navigation of the window's top-level traversable from the browser UI, handed to the presented
   instance: its check if unloading is canceled runs at its next task boundary and states `unload.checked` when done
   (engine_person_navigate). Host time, between steps, after qjs_begin. */
QJS_EXPORT void qjs_person_navigate(void)
{
    DCHECK_TAKES_ARRIVALS();
    DCHECK(g_begun && g_observed_world, "the person navigated an instance that does not run the person's world, or "
                                        "before its frontier was seeded");
    engine_person_navigate();
}

/* The person resized the window presenting this instance: `lines` are the display's next reading, one
   `viewport-size k` and one `window-rect k` line (solver/env_record.h), adopted into the record and queued as the
   act moving the top-level traversable to reading k at its next task boundary (engine_person_resize). Answers ""
   or why the lines are not the next reading, adopting nothing; a zone that sent refused lines fails the instance.
   Host time, between steps, after qjs_begin. */
QJS_EXPORT const char *qjs_person_resize(const char *lines)
{
    uint32_t call;
    const char *why;

    DCHECK_TAKES_ARRIVALS();
    DCHECK(g_begun && g_observed_world, "the person's resize was handed to an instance that does not run the "
                                        "person's world, or before its frontier was seeded");
    CHECK(lines != NULL, "qjs_person_resize was handed no text");
    if ((why = env_record_adopt_display_reading(lines, &call))) return why;
    engine_person_resize(call);
    return "";
}

/* The intent qjs_person_hit_intent last answered, owned; host-time state, written between steps only. */
static char *g_hit_intent;

/* The `data-intent` of the element the person's newest act hit, or of its nearest ancestor element that has one (core/
   input/mouse_event_manager.h), "" for none or where its document is no longer active: how the zone learns which of
   the chrome's elements the person acted on. The act is the running flow's newest, whose record names the
   element the hit test found; the zone asks after the rest that stated it (`person.act`). Host time, between steps;
   the string is borrowed until the next ask. */
QJS_EXPORT const char *qjs_person_hit_intent(void)
{
    const Flow *f = flow_running();
    const FlowAct *a;
    JSContext *docctx;
    lxb_dom_element_t *el;
    const lxb_char_t *v = NULL;
    size_t len = 0;

    DCHECK(g_begun && g_observed_world, "the person's hit was asked of an instance that does not run the person's "
                                        "world, or before its frontier was seeded");
    DCHECK(f != NULL && flow_is_member(f) && f->recipe_acts_n > 0,
           "the person's hit was asked with no running timeline, or one that recorded no act");
    a = &f->recipe_acts[f->recipe_acts_n - 1];
    DCHECKF(!strcmp(a->by, "person") && (!strcmp(a->kind, "press") || !strcmp(a->kind, "release")) &&
                element_creation_name_well_formed(a->target),
            "the person's hit was asked when the running timeline's newest act is %s's %s at %s, not the person's "
            "press or release at an element: the zone asks after the rest in which the instance stated it",
            a->by, a->kind, a->target);
    docctx = a->doc == document_doc(g_ctx)                              ? g_ctx
             : window_proxy_document_state(a->doc) == WP_DOC_ACTIVE ? window_proxy_realm_of_document(a->doc)
                                                                      : NULL;
    if (docctx != NULL && (el = element_by_creation_name(docctx, node_of(document_object(docctx)), a->target)))
        v = mouse_event_manager_intent(el, &len);
    free(g_hit_intent);
    g_hit_intent = malloc(len + 1);
    CHECK(g_hit_intent != NULL, "qjs_person_hit_intent: OOM copying the hit's intent");
    if (len) memcpy(g_hit_intent, v, len);
    g_hit_intent[len] = '\0';
    return g_hit_intent;
}

/* The zone's view state for the document a window presents (core/frame/view_state.h's records, NUL-terminated):
   queued for its next task boundary (engine_view_state). Host time, between steps, after qjs_begin; the zone
   hands it to the chrome's instance, whose document it composed. */
QJS_EXPORT void qjs_apply_view_state(const char *records)
{
    DCHECK_TAKES_ARRIVALS();
    DCHECK(g_begun && g_observed_world, "the zone's view state was handed to an instance that does not run one "
                                        "presented world, or before its frontier was seeded");
    CHECK(records != NULL, "qjs_apply_view_state was handed no records");
    engine_view_state(records, strlen(records));
}

/* Set-Cookie fields of responses the trusted zone fetched for documents of this agent's origin, as a JSON array
   of [URL, field] pairs, received into the agent's jar (cookie_jar_receive_http_pairs) on the host's time, so
   every timeline reads them: the root document's, after qjs_init and before qjs_begin. Once a timeline runs, a field
   is an input of its path.
   Named residual. Not covered: a joined document's fields. Next diff builds: them stated with qjs_join and received
   where a path takes the join. Absence shows as: `document.cookie` of an agent's second document without what its
   own response set. */
QJS_EXPORT void qjs_receive_cookies(const char *pairs_json)
{
    JSValue list;

    DCHECK_TAKES_ARRIVALS();
    DCHECK(g_ctx != NULL, "qjs_receive_cookies ran before qjs_init built the agent whose jar it writes");
    DCHECK(!g_begun, "Set-Cookie fields reached the shared jar after the first step — a path rebuilt later would read "
                     "them from its start, where its recording did not");
    DCHECK(JS_FlowGen() == 0 && cow_current() == NULL,
           "qjs_receive_cookies ran with a flow's stamp or capture route up — the fields would land in that "
           "flow's delta rather than in the jar every timeline of the agent shares");
    CHECK(pairs_json != NULL, "qjs_receive_cookies was handed no list");
    list = JS_ParseJSON(g_ctx, pairs_json, strlen(pairs_json), "<set-cookie pairs>");
    CHECK(!JS_IsException(list), "the trusted zone's Set-Cookie list is not JSON");
    cookie_jar_receive_http_pairs(g_ctx, list);
    JS_FreeValue(g_ctx, list);
}

/* The environment this instance runs under (solver/env_record.h), one `api call value` line per entry: the
   person's display and every other value a host states, or a resumed residue's stored `environment`. Adopted
   before qjs_init, because the first realm reads the display when it mints the Screen members, and a value
   asked before its statement is drawn. The lines are input the zone carried: "" when adopted, else the
   record's refusal. */
QJS_EXPORT const char *qjs_adopt_environment(const char *lines)
{
    const char *why;

    DCHECK(g_ctx == NULL, "qjs_adopt_environment ran after qjs_init, whose realm may already have read the "
                          "environment it states");
    CHECK(lines != NULL, "qjs_adopt_environment was handed no text");
    why = env_record_adopt_lines(lines);
    env_record_host_states();
    return why ? why : "";
}

/* Whether a peer holds a reference into this instance's document, read off solver/engine.c's one flag. It is
   raised by qjs_set_referenced and by the engine itself when this document creates a navigable another agent
   hosts (core/frame/navigable.c). A native host's stall arm asks this. */
QJS_EXPORT int qjs_referenced(void)
{
    DCHECK(g_ctx != NULL, "qjs_referenced was asked before qjs_init built the context");
    return engine_referenced();
}

/* A module digest the trusted zone states (renderer-host.js's programOnce: SHA-256 of the WASM bytes it hands
   every renderer, lower-case hex) as the engine's 64-bit build digest, its leading eight bytes. The zone is the
   only party that knows which bytes it instantiated, so a malformed digest is that boundary failing. */
static uint64_t qjs_module_digest(const char *hex)
{
    uint64_t d = 0;

    CHECK(hex != NULL && strlen(hex) == 64, "a module digest crossed that is not 64 hex digits");
    for (int i = 0; i < 64; i++) {
        char c = hex[i];
        CHECK((c >= '0' && c <= '9') || (c >= 'a' && c <= 'f'), "a module digest crossed that is not lower-case hex");
        if (i < 16) d = (d << 4) | (uint64_t)(c <= '9' ? c - '0' : c - 'a' + 10);
    }
    return d;
}

/* The engine binary this instance runs (solver/cold.h's cold_set_binary_digest), stated by the trusted zone
   after qjs_init and before qjs_begin, as the digest of the module it instantiated: the binary half of the
   same-build decision is the host's statement, never the residue's. A process runs one module, so a second
   statement repeats the first. */
QJS_EXPORT void qjs_set_binary_digest(const char *digest)
{
    DCHECK(g_ctx != NULL, "qjs_set_binary_digest ran before qjs_init built the context");
    DCHECK(!g_begun, "the engine binary's digest was stated after the frontier was seeded — a resume decided "
                     "its build without it");
    cold_set_binary_digest(qjs_module_digest(digest));
}

/* Phase 2: seed the frontier. `writer` is the trusted zone's record of the module that parked `recipes` (its
   frontier entry's `program`), "" when the zone recorded none or hands no residue. */
QJS_EXPORT void qjs_begin(const char *recipes, const char *writer)
{
    DCHECK(g_ctx != NULL, "qjs_begin ran before qjs_init built the context");
    DCHECK(g_pending == NULL && g_dom != NULL,
           "qjs_begin ran before the root document's load ended — qjs_load installs it and its script inventory");
    DCHECK(!g_begun, "qjs_begin ran twice — the frontier is seeded once and stepped thereafter");
    CHECK(recipes != NULL && writer != NULL, "qjs_begin was handed no residue or no writer record");
    DCHECK(*recipes != '\0' || *writer == '\0',
           "qjs_begin was handed a writer record with no residue — the record names who parked the residue");
    DCHECK(!g_observed_world || *recipes == '\0',
           "the person's own world was handed a residue — it runs the page once, and a residue is a solving "
           "instance's frontier");
    if (*writer) cold_set_residue_writer(qjs_module_digest(writer));
    /* The parked residue seeds the frontier instead of the boot flow (solver/cold.h). Each stored recipe names the
       path one suspended flow had taken, as arms over shared frozen segments, and resumes by replaying that path
       while re-running this document from its first script; the delta, DOM writes, frames, constraint, chunks
       and owed replies are regenerated by the replay, while example values track today's server. */
    /* No program rows: the root's scripts run as its timelines' parse reaches them. */
    engine_sched_begin(g_ctx, NULL, NULL, NULL, 0, /*forking*/!g_observed_world, recipes);
    g_begun = 1;
}

/* One cooperative quantum of the one dispatch loop, answering the scheduler's four codes, which are four
 * different things to do next. ENGINE_STEP_YIELD leaves every flow where it was and the frontier runnable: the
 * thread is asked for, so a host with nothing else to do steps straight back in. ENGINE_STEP_DONE means the frontier
 * is empty, or written down, and the session's hooks are uninstalled. ENGINE_STEP_PARKING means it is being written
 * down: the host steps again and hands the instance nothing until DONE (DCHECK_TAKES_ARRIVALS). ENGINE_STEP_STALLED
 * means every member is parked on something
 * only this host can supply: a yield asks to be outranked and a stall asks to be paid, and stepping again before
 * paying converts nothing into work (a driver that treats a stall as a yield spins). The host's own turn is taken
 * inside the step (qjs_set_host_turn), so this is a promising export the host awaits. */
QJS_EXPORT int qjs_step(void)
{
    int r;

    DCHECK(g_begun, "qjs_step ran before the frontier was seeded");
    DCHECK(g_pending == NULL, "qjs_step ran while a document's load was still filling (qjs_load)");
    if (g_done)
        return ENGINE_STEP_DONE;   /* the session is over; stepping it again is not a question to ask twice */
#if defined(__EMSCRIPTEN__)
    spill_js_suspend_enter();
#endif
    r = engine_sched_step();
#if defined(__EMSCRIPTEN__)
    spill_js_suspend_leave();
#endif
    /* The other half of the slice invariant: preempt_hook asserts the engine executes only inside a slice, and
       this asserts the slice is closed before the thread returns to the host, so every entry below (provide,
       route, perform, answer, result, teardown) is host time by construction. engine_sched_step brackets exactly
       one slice around one call, so a hit means something opened a slice outside it. */
    DCHECK(!quantum_slice_open(),
           "qjs_step is returning to the host with the cooperative quantum's slice still OPEN — the host now "
           "pumps its port, streams findings and delivers replies on time the scheduler believes a flow is "
           "holding, and the CPU edge is still armed over it");
    /* The flow stamp is down. Every entry below runs on the host's time and creates objects (qjs_provide parses a
       reply and dups it onto parked flows' pending registers; qjs_host_answer parses an answer; qjs_route and
       qjs_perform build a delivery). With the stamp up they would carry the yielded flow's generation, and
       `JS_ObjFlowGen(obj) > d->fork_gen` would skip them in every delta, so a later write by a sharing flow would
       be captured nowhere. Nothing inside the engine can see that, so it is asserted at the boundary. */
    DCHECK(JS_FlowGen() == 0,
           "qjs_step is returning to the host with the flow stamp still up — every object the host now creates "
           "would be stamped as belonging to the flow that just yielded, and a write to one of them by any "
           "OTHER flow that shares it is skipped by that flow's delta and survives its rewind");
    /* The capture route is down too, the other half of the same fact: a baseline object is the shared arm of the
       capture test, so with the route still on the yielded flow, every property an entry below writes on a record
       it built is recorded as a creation in that flow's head, and its next context switch deletes them (a reply
       would reach its flow as `{}`). The two asserts are opposite failures of one boundary. */
    DCHECK(cow_current() == NULL,
           "qjs_step is returning to the host with the last flow's CAPTURE ROUTE still up — every field the "
           "host writes on a record it builds is recorded as a creation in that flow's COW head, and its next "
           "context switch deletes them, so the reply arrives at its delivery stripped to an empty object");
    /* Four values, and this entry is where that holds: the membership check stops a fifth from reaching a host
       whose branches are written against these. */
    DCHECK(r == ENGINE_STEP_DONE || r == ENGINE_STEP_YIELD || r == ENGINE_STEP_STALLED || r == ENGINE_STEP_PARKING,
           "the scheduler answered a step with a code this ABI does not carry — the host branches on DONE, YIELD, "
           "STALLED and PARKING, so a fifth value reaches it as whichever branch happens to be the fallback");
    /* A stall is a bill, so it names what is owed: the two registers this ABI's host can read. There are two stall
       causes. engine_sched_step stalls for engine_host_owes (both registers' union; its dev walk asserts every
       outstanding entry is tellable through one) and for a document held open, whose last timeline waits for a
       question arriving through qjs_perform or qjs_route, or for the person's act in a presented window, and owes
       no register entry. The third disjunct is that (engine_held_open: the reference flag, raised by
       qjs_set_referenced or by the engine when this document created a navigable another agent hosts, or the
       presentation, raised by qjs_set_presented). The fourth is a streamed body still open: the zone that
       streamed its head owes every later record (solver/reply_body.h), so a flow parked on its next piece is
       owed without a line. The fifth is the moment a paced clock waits for (qjs_paced_wait). An instance stalling
       with all of them empty is the failure named. */
    DCHECK(r != ENGINE_STEP_STALLED || engine_held_open() || reply_body_open_count() > 0 || engine_paced_wait() > 0.0 ||
           *engine_pending_fetches() != '\0' || *engine_host_requests() != '\0',
           "the scheduler asked this host to PAY and named nothing owed — a stall reaches the host as a bill "
           "over qjs_pending and qjs_host_requests, and with both empty there is no record to answer, so every "
           "flow parked here waits for the rest of the session on a payment nothing identifies. No peer "
           "references this instance and no window presents it, so nothing is waiting to be asked a question "
           "or acted in here, and nothing is owed a reply");
    g_done = (r == ENGINE_STEP_DONE);
    return r;
}

/* The one result document of rows `rows`, serialized directly from the C findings; the host does one JSON.parse of
   it. This owns the composition: the previous answer is released before a new one is asked for, and the last at
   teardown. It answers the document's first page and qjs_result_next each later one, so no block of the document's
   length is asked of the allocator; the pages concatenated are the document. */
static const char *result_first_page(ResultRows rows)
{
    int composed;

    DCHECK(g_begun, "a result document was asked of an engine that never ran");
    json_buf_free(&g_result);   /* the previous answer: the host has read it or not, and either way it asked again */
    g_result = (JsonBuf){ 0 };
    composed = result_json_at_rest(&g_result, g_ctx, NULL, rows);
    /* At the origin, where the composition failed: an absent document would cross this ABI as the empty string,
       which would read as an engine that ran and found nothing. */
    CHECK(composed,
          "the result document could not be composed — every endpoint and every verified sink this page produced "
          "is discarded with it");
    DCHECK(g_result.head != NULL && g_result.head->n > 0, "a composed result document holds no page");
    g_result_next = g_result.head->next;
    g_result.head->b[g_result.head->n] = 0;
    return g_result.head->b;
}

/* Every row of the document. */
QJS_EXPORT const char *qjs_result(void) { return result_first_page(RESULT_WHOLE); }

/* The surface rows alone (solver/result.h's RESULT_SURFACE): what the trusted zone reads on its own cadence, folds
   into its record store and prints as the run's partial. */
QJS_EXPORT const char *qjs_surface(void) { return result_first_page(RESULT_SURFACE); }

/* The page after the last one qjs_result or this entry answered, or "" after the last: a page is never empty. */
QJS_EXPORT const char *qjs_result_next(void)
{
    JsonChunk *c = (JsonChunk *)g_result_next;

    DCHECK(g_result.head != NULL, "qjs_result_next was asked before qjs_result composed a document");
    if (!c) return "";
    DCHECK(c->n > 0, "a result document page holds no bytes");
    g_result_next = c->next;
    c->b[c->n] = 0;
    return c->b;
}

/* The park document (solver/cold.h), the ';'-joined records qjs_begin takes, a page at a time in order: the page
   after the last one this entry answered, or "" after the last, after which the next ask begins at the first page
   again. A page is read back from the disk tier, so this is a promising export, and it is the document's until the
   next ask. The host reads it before qjs_teardown, which drops the document. */
static long g_park_page;
QJS_EXPORT const char *qjs_park_next(void)
{
    const char *page;
    size_t len;

    DCHECK(g_begun, "qjs_park_next was asked of an engine that never ran");
#if defined(__EMSCRIPTEN__)
    spill_js_suspend_enter();
#endif
    page = cold_park_page(g_park_page, &len);
#if defined(__EMSCRIPTEN__)
    spill_js_suspend_leave();
#endif
    if (!page) {
        g_park_page = 0;
        return "";
    }
    g_park_page++;
    return page;
}

/* The park document's blob `i` (solver/cold.h's cold_park_blob), its length in qjs_park_blob_bytes: read back from
   the disk tier, so this is a promising export, and the bytes are the blob's until the next ask. The host reads
   each blob the document's 'B' records name before qjs_teardown, which drops them. */
static unsigned g_park_blob_len;
QJS_EXPORT const uint8_t *qjs_park_blob(unsigned i)
{
    const uint8_t *bytes;
    size_t len;

    DCHECK(g_begun, "qjs_park_blob was asked of an engine that never ran");
#if defined(__EMSCRIPTEN__)
    spill_js_suspend_enter();
#endif
    bytes = cold_park_blob(i, &len);
#if defined(__EMSCRIPTEN__)
    spill_js_suspend_leave();
#endif
    CHECKF(len <= UINT32_MAX, "a park document's blob is %zu bytes, longer than qjs_park_blob_bytes names", len);
    g_park_blob_len = (unsigned)len;
    return bytes;
}
QJS_EXPORT unsigned qjs_park_blob_bytes(void) { return g_park_blob_len; }

/* A blob of the residue the next qjs_begin takes, stated before it (solver/cold.h's cold_park_blob_put). */
QJS_EXPORT void qjs_park_blob_put(const char *bytes, unsigned len)
{
    DCHECK(!g_begun, "a park document's blob was put after qjs_begin");
    cold_park_blob_put((const uint8_t *)bytes, len);
}

/* Whose world the heap is standing in now, composed at the instant the render is taken. `flow_running()` names the
 * timeline whose last painted frame the next `qjs_paint` reads: solver/engine.c's three writers of that stamp pair it
 * with the delta operation (`flow_switch_in` after `cow_apply`, `flow_switch_out` after `cow_unapply`,
 * `flow_finish`), and core/paint/painted_frame.h's record is read through that delta.
 * It is the one mark `qjs_step` leaves up across this ABI (core/loader/document_load.c: a yielded flow's delta is
 * still applied), so it cannot be cross-checked against `cow_current()`, which is taken down between slices.
 * NULL is the baseline, which is a world: a drained session switches its last flow out, so the run stands on the
 * document as no flow wrote it. It is stated as the word `baseline`, which has no colon, so `world_parse` refuses
 * it by name (solver/world.h's grammar is `doc:session:serial`). It does not say why (drained or not yet run);
 * the host holds the step code. Allocated on both arms; freed at `qjs_paint` and at teardown. The stamp is read
 * once in `qjs_paint` and handed in, because two registers are written off it. */
static char *paint_world_name(Flow *f)
{
    char *s;

    if (f == NULL) {
        s = strdup("baseline");
        CHECK(s != NULL, "the world an image was rendered in could not be named — a picture that cannot say "
                         "which timeline it is of is one nothing downstream can attribute, and under this "
                         "engine one document has as many appearances as it has flows");
        return s;
    }
    return world_name(f->world);
}

/* What that world's appearance is worth, a second question asked of the same stamp: solver/flow.h's
 * `path_forced`, whether the path took an arm its own concrete example contradicts, in which case the picture is
 * of a page no session reaches. It does not route to `engine_prov_of_running_path`, which answers PROV_DERIVED for
 * a flow-less act because a provenance may only under-claim (solver/engine.h); a baseline image is a document in
 * which no page code has run, so for a picture the flow-less arm answers `baseline`. The answer is a word, so a
 * caller cannot read it as "is this the browser's picture", and a fourth state fits without a type change.
 * Named residual. Not covered: `unforced` does not separate a path whose examples agreed from one that branched over
 * an example-free value (external input, absent server state), where decide_real_arm answers REAL_ARM_UNOBSERVED
 * and both siblings answer `unforced`. Next diff builds: an arm separating "the example contradicts this" from
 * "there is no example", recorded beside `path_forced` and answered here as a fourth word; `flow_path_pinned`
 * covers only an unobserved arm that pinned a value. How its absence would show: two images of one document
 * both graded `unforced`, so a reference comparison cannot tell "this engine is wrong" from "this question has
 * no answer here".
 * No allocation: every arm answers one of this file's constants, so the `#` comment line needs no newline check. */
static const char *paint_forced_word(Flow *f)
{
    if (f == NULL) return "baseline";
    return flow_path_forced(f) ? "forced" : "unforced";
}

/* The realm of the document the session page's traversable shows in the standing world, whichever navigation made it
   active; NULL where a peer holds it, or none does. */
static JSContext *paint_page_realm(void)
{
    JSValueConst page = document_window_proxy(g_ctx);

    return window_proxy_is_remote(page) || window_proxy_destroyed(page) ? NULL : window_proxy_realm(g_ctx, page);
}

/* An image of the document this instance's page shows: the frame HTML §8.1.7.3 update the rendering step 22 last
   painted in the world the heap is standing in (core/paint/painted_frame.h), rasterized onto a surface the size CSS 2.1 §2.3.1
   "The canvas" established at that paint, returned as the address of core/graphics/raster_surface.h's
   non-premultiplied RGBA8 run (four bytes per pixel, R G B A, row-major). It paints nothing: what a world looks
   like is what its own event loop last painted, so asking twice rasterizes one frame twice. It is an output
   register, not per flow, and cannot be asked for a world by name. `qjs_request_paint_every_world` (below) marks
   timelines, and the scheduler yields the thread with each marked member standing, so a host reads each by calling
   this; the scheduler performs no switch for a picture (`flow_switch_in` records what a member was ranked on). The
   register holds one image: an image per member would be the per-flow materialization the rules forbid. At the end
   of a run the stamp is NULL and both words read `baseline`, a world no flow painted in.
   The pair is ordered: `qjs_paint_bytes` aborts if asked before a render. The address is valid until the next
   `qjs_paint` or `qjs_teardown`, and the host never frees it. NULL is an answer with two readings that
   `qjs_paint_framed` separates: the world has no painted frame, or its frame holds no rendered region. */
static const uint8_t *paint_document(JSContext *docctx);

QJS_EXPORT const uint8_t *qjs_paint(void)
{
    DCHECK(g_ctx != NULL && g_dom != NULL,
           "an image was asked of an instance that was never initialised — there is no document to render and "
           "no realm holding the viewport whose region would size it");
    return paint_document(paint_page_realm());
}

/* The realm of the document of this instance named `doc` in the standing world, or NULL where this world holds no
   active document of that name. */
static JSContext *paint_realm(const char *doc)
{
    uint32_t id = world_doc_intern(doc);

    if (id == document_doc(g_ctx)) return g_ctx;
    return window_proxy_document_state(id) == WP_DOC_ACTIVE ? window_proxy_realm_of_document(id) : NULL;
}

/* `qjs_paint` for the document of this instance the zone names `doc` (solver/world.h's document name), which the
   zone composes into its embedder's picture: its realm in the standing world, or no frame where this world holds
   no active document of that name (it was never materialized, was replaced or destroyed). */
QJS_EXPORT const uint8_t *qjs_paint_document(const char *doc)
{
    DCHECK(g_ctx != NULL && doc != NULL, "a document's image was asked of an uninitialised instance, or of no name");
    return paint_document(paint_realm(doc));
}

/* What `qjs_paint_document(doc)` would read ("" for `qjs_paint`'s document), as `<serial> <loaded> <content> <at> <to>
   <wheels> <blocked>`: the frame's serial (core/paint/painted_frame.h), 0 where the world holds none, and whether the document is
   completely loaded; then what a scroll of the frame ahead of the page goes by: document_paint_content, the device pixels the
   window is scrolled down by in it and by now, where the person's own act took it since, how many of their wheels that is
   after and whether the page may refuse one. It
   rasterizes nothing, so the zone asks it after each step and the picture only for a serial it has not taken. Valid until
   the next ask. */
QJS_EXPORT const char *qjs_paint_serial(const char *doc)
{
    static char line[128];
    JSContext *docctx;
    PaintedFrame shown;
    bool framed;

    DCHECK(g_ctx != NULL && doc != NULL, "a frame's serial was asked of an uninitialised instance, or of no name");
    docctx = *doc ? paint_realm(doc) : paint_page_realm();
    framed = docctx != NULL && painted_frame_shown(docctx, &shown);
    snprintf(line, sizeof line, "%llu %d %llu %d %d %u %d", framed ? (unsigned long long)shown.serial : 0ull,
             docctx != NULL && document_completely_loaded(docctx),
             framed ? (unsigned long long)document_paint_content(shown.frame, shown.scroll) : 0ull,
             framed ? document_paint_window_device_at(shown.frame, shown.scroll) : 0,
             framed ? (int)lround(shown.window_at * document_paint_ratio(shown.frame)) : 0, framed ? shown.wheels : 0u,
             framed && person_scroll_blocked(docctx));
    return line;
}

/* The fields of a surface layer's line and its end. */
static void paint_surface_fields(JsonBuf *b, const DisplayLayer *l)
{
    const char *name = world_doc_name(l->doc);
    char line[512];
    int n;

    DCHECKF(name != NULL && name[0] != '\0' && strpbrk(name, " \t\n") == NULL,
            "child document %u has no name a layer line can carry", l->doc);
    json_buf_raw_n(b, " ", 1);
    json_buf_raw(b, name);
    n = snprintf(line, sizeof line, " %d %d %.17g %.17g %.17g %.17g", l->ox, l->oy, l->clip[0], l->clip[1], l->clip[2],
                 l->clip[3]);
    CHECK(n > 0 && (size_t)n < sizeof line, "a surface layer's line overflowed its buffer");
    json_buf_raw_n(b, line, (size_t)n);
    for (int c = 0; c < 8; c++) {
        n = snprintf(line, sizeof line, " %.17g", l->radii[c / 2][c % 2]);
        json_buf_raw_n(b, line, (size_t)n);
    }
    json_buf_raw_n(b, "\n", 1);
}

/* The page's document as the zone scrolls it before the page is painted again (document_paint_raster_ahead), with `margin`
   device pixels of it past the window's edges: `qjs_paint_ahead_bytes` bytes, a header of lines ended by an empty one and then
   each picture's RGBA8 run in order. The lines are `ahead <content> <at> <end>` (qjs_paint_serial's two and how far down the
   person's input scrolls it), `held <mover> <x0> <y0> <x1> <y1>`, `picture <mover> <x> <y> <width> <height>` and `surface <mover>`
   with qjs_paint_layers' fields, each followed by a `clip <mover> <x0> <y0> <x1> <y1>` for every clip over it that moves apart
   from it; a mover is `still`, `scroll`, `stick:<start>:<end>:<back>:<on>`, its rule in device pixels
   (core/layout/sticky_position.h), or `thumb:<start>:<range>:<travel>` (core/paint/scrollbar_theme.h). Of a page that cannot be scrolled so, the one line `not <why>`. Valid until the next ask
   or qjs_teardown. */
static char  *g_ahead;
static size_t g_ahead_n;

/* The mover's word, with the space before it. */
static void paint_ahead_mover(JsonBuf *b, const DisplayMover *m, double dpr)
{
    char word[160];
    int n = 0;

    switch (m->kind) {
    case DISPLAY_MOVER_STILL: n = snprintf(word, sizeof word, " still"); break;
    case DISPLAY_MOVER_SCROLLS: n = snprintf(word, sizeof word, " scroll"); break;
    case DISPLAY_MOVER_STICKS:
        n = snprintf(word, sizeof word, " stick:%.17g:%.17g:%.17g:%.17g", m->rule.start * dpr, m->rule.end * dpr,
                     m->rule.back * dpr, m->rule.on * dpr);
        break;
    case DISPLAY_MOVER_THUMB:
        n = snprintf(word, sizeof word, " thumb:%.17g:%.17g:%.17g", m->thumb.start, m->thumb.range, m->thumb.travel);
        break;
    case DISPLAY_MOVER_REPAINTS: DFAIL("a layer whose ink is another at another scroll position was handed to be scrolled"); return;
    }
    CHECK(n > 0 && (size_t)n < sizeof word, "a mover's word overflowed its buffer");
    json_buf_raw_n(b, word, (size_t)n);
}

/* The line of a rectangle that moves. */
static void paint_ahead_rect(JsonBuf *b, const char *word, const DisplayMover *m, double dpr, const double r[4])
{
    char line[128];
    int n;

    json_buf_raw(b, word);
    paint_ahead_mover(b, m, dpr);
    n = snprintf(line, sizeof line, " %.17g %.17g %.17g %.17g\n", r[0], r[1], r[2], r[3]);
    CHECK(n > 0 && (size_t)n < sizeof line, "a rectangle's line overflowed its buffer");
    json_buf_raw(b, line);
}

QJS_EXPORT const uint8_t *qjs_paint_ahead(unsigned margin)
{
    JSContext *docctx = paint_page_realm();
    PaintedFrame shown;
    DisplayAhead ahead = { 0 };
    DocumentPaintScroll window;
    JsonBuf b = { 0 };
    char line[256], *text;
    size_t head, at;
    double dpr;

    free(g_ahead);
    g_ahead = NULL;
    g_ahead_n = 0;
    CHECK(margin <= INT_MAX, "the zone asked for more of a page past its window than a device coordinate counts");
    if (docctx == NULL || !painted_frame_shown(docctx, &shown)) ahead.why = "no frame";
    else (void)document_paint_raster_ahead(shown.frame, shown.scroll, (int)margin, &ahead, &window);
    if (ahead.why != NULL) {
        g_ahead_n = (size_t)snprintf(line, sizeof line, "not %s\n\n", ahead.why);
        g_ahead = strdup(line);
        CHECK(g_ahead != NULL, "out of memory for a picture ahead of the window");
        return (const uint8_t *)g_ahead;
    }
    dpr = document_paint_ratio(shown.frame);
    snprintf(line, sizeof line, "ahead %llu %d %d\n", (unsigned long long)document_paint_content(shown.frame, shown.scroll),
             window.at, window.end);
    json_buf_raw(&b, line);
    for (size_t i = 0; i < ahead.held_n; i++) paint_ahead_rect(&b, "held", &ahead.held[i].mover, dpr, ahead.held[i].rect);
    for (size_t i = 0; i < ahead.layers.n; i++) {
        const DisplayLayer *l = &ahead.layers.v[i];

        if (l->kind == DISPLAY_LAYER_PICTURE) {
            json_buf_raw_n(&b, "picture", 7);
            paint_ahead_mover(&b, &l->mover, dpr);
            snprintf(line, sizeof line, " %d %d %d %d\n", l->picture.x, l->picture.y, l->picture.width, l->picture.height);
            json_buf_raw(&b, line);
        } else {
            DCHECK(l->kind == DISPLAY_LAYER_SURFACE, "a picture ahead of the window holds a layer group");
            json_buf_raw_n(&b, "surface", 7);
            paint_ahead_mover(&b, &l->mover, dpr);
            paint_surface_fields(&b, l);
        }
        for (size_t c = 0; c < l->apart_n; c++) paint_ahead_rect(&b, "clip", &l->apart[c].mover, dpr, l->apart[c].rect);
    }
    json_buf_raw_n(&b, "\n", 1);
    text = json_buf_take(&b);
    CHECK(text != NULL, "out of memory describing a picture ahead of the window");
    head = strlen(text);
    for (size_t i = 0; i < ahead.layers.n; i++)
        if (ahead.layers.v[i].kind == DISPLAY_LAYER_PICTURE) g_ahead_n += raster_surface_bytes(&ahead.layers.v[i].picture);
    g_ahead_n += head;
    CHECKF(g_ahead_n <= UINT_MAX, "a picture ahead of the window is %zu bytes, which this ABI's lengths do not count", g_ahead_n);
    g_ahead = malloc(g_ahead_n);
    CHECK(g_ahead != NULL, "out of memory for a picture ahead of the window");
    memcpy(g_ahead, text, head);
    free(text);
    at = head;
    for (size_t i = 0; i < ahead.layers.n; i++) {
        const DisplayLayer *l = &ahead.layers.v[i];

        if (l->kind != DISPLAY_LAYER_PICTURE) continue;
        memcpy(g_ahead + at, l->picture.px, raster_surface_bytes(&l->picture));
        at += raster_surface_bytes(&l->picture);
    }
    display_ahead_free(&ahead);
    return (const uint8_t *)g_ahead;
}

QJS_EXPORT unsigned qjs_paint_ahead_bytes(void) { return (unsigned)g_ahead_n; }

/* The layers of the image `qjs_paint` last answered, one line each in paint order: `picture` (the next of the
   pictures `qjs_paint_picture` answers, every one the image's shape), `surface <document> <ox> <oy> <x0> <y0>
   <x1> <y1>` then eight corner radii (a child document another instance paints, its picture's origin on device
   pixel (ox, oy), clipped to the rounded device rectangle), `group <opacity>` and `end`. Valid until the next
   paint. */
QJS_EXPORT const char *qjs_paint_layers(void)
{
    DCHECK(g_painted, "an image's layers were asked before one was rendered");
    return g_layers_text;
}

/* The `k`th picture layer's pixels, `qjs_paint_bytes` long; `k` is the zone's to keep in range, asserted. */
QJS_EXPORT const uint8_t *qjs_paint_picture(unsigned k)
{
    DCHECK(g_painted, "an image's picture was asked before one was rendered");
    for (size_t i = 0; i < g_layers.n; i++)
        if (g_layers.v[i].kind == DISPLAY_LAYER_PICTURE && k-- == 0) return g_layers.v[i].picture.px;
    CHECK_FAIL("qjs_paint_picture: the zone asked for a picture past the ones qjs_paint_layers states");
}

/* The layers' description (`qjs_paint_layers`), owned. */
static char *paint_layers_text(const DisplayLayers *l)
{
    JsonBuf b = { 0 };
    char *text;

    for (size_t i = 0; i < l->n; i++) {
        const DisplayLayer *y = &l->v[i];
        char line[512];
        int n = 0;

        switch (y->kind) {
        case DISPLAY_LAYER_PICTURE: n = snprintf(line, sizeof line, "picture\n"); break;
        case DISPLAY_LAYER_GROUP_BEGIN: n = snprintf(line, sizeof line, "group %.17g\n", y->opacity); break;
        case DISPLAY_LAYER_GROUP_END: n = snprintf(line, sizeof line, "end\n"); break;
        case DISPLAY_LAYER_SURFACE:
            json_buf_raw_n(&b, "surface", 7);
            paint_surface_fields(&b, y);
            continue;
        }
        CHECK(n > 0 && (size_t)n < sizeof line, "a layer's line overflowed its buffer");
        json_buf_raw_n(&b, line, (size_t)n);
    }
    text = json_buf_take(&b);
    CHECK(text != NULL, "out of memory describing an image's layers");
    return text;
}

/* The image of `docctx`'s document (NULL: a document this world holds no frame for). */
static const uint8_t *paint_document(JSContext *docctx)
{
    const DocumentPaintFrame *frame;
    PaintedFrame shown;
    bool region;
    Flow *f;

    /* The previous image, released before a new one, as in `qjs_result`. */
    display_layers_free(&g_layers);
    raster_surface_init(&g_paint, 0, 0);
    free(g_layers_text);
    g_layers_text = NULL;
    /* The previous image's world and title with it: the three are one artifact. */
    free(g_paint_world);
    free(g_paint_title);
    /* The running-flow stamp, read once, because two facts about this render are written off it and must be about
       one world (`paint_world_name` says why this register). The membership claim is stated with the read: a flow
       that has left the frontier had its world's death announced (solver/world.h's world_flow_gone), and
       flow_release runs after flow_finish's `flow_set_running(NULL)`, so this fires only if one of the stamp's
       three writers came apart. */
    DCHECK(rendering_frames_shown(), "a picture was asked of an instance that paints none: it was begun neither as the "
                                     "person's world nor under qjs_request_paint_every_world");
    f = flow_running();
    DCHECK(f == NULL || flow_is_member(f),
           "the running-flow stamp names a flow the frontier no longer holds — the image about to be rendered "
           "would be attributed to a timeline whose death has already been announced to every peer");
    g_paint_world = paint_world_name(f);
    /* What that timeline's appearance is worth, on the adjacent line from the same read, since the two are one
       artifact. */
    g_paint_forced = paint_forced_word(f);
    frame = docctx != NULL && painted_frame_shown(docctx, &shown) ? shown.frame : NULL;
    g_paint_framed = frame != NULL;
    g_paint_loaded = docctx != NULL && document_completely_loaded(docctx);
    g_paint_canvas_color = frame != NULL ? document_paint_canvas_color(frame) : 0xffffffu;
    {
        size_t n = 0;
        const char *t = frame != NULL ? document_paint_title(frame, &n) : "";

        g_paint_title = malloc(n + 1);
        CHECK(g_paint_title != NULL, "OOM copying a picture's title");
        memcpy(g_paint_title, t, n);
        g_paint_title[n] = '\0';
        g_paint_title_n = n;
        DCHECKF(encoding_is_scalar_value_string(g_paint_title, n),
                "the title of %zu bytes a frame captured is not a scalar value string, which "
                "core/paint/document_paint.c's capture converts it to", n);
    }
    if (frame != NULL) {
        region = document_paint_raster_layers(frame, shown.scroll, &g_layers, &g_paint_count);
        DCHECK(!region || (g_layers.n > 0 && g_layers.v[0].kind == DISPLAY_LAYER_PICTURE),
               "a frame's layers do not open with a picture: a cut ends the picture before it, so the first is one");
        if (region) g_paint = g_layers.v[0].picture;
    } else {
        memset(&g_paint_count, 0, sizeof g_paint_count);
        region = false;
    }
    g_layers_text = paint_layers_text(&g_layers);
    g_painted = 1;
    DCHECKF(region || (g_paint_count.census.offers == 0u && g_paint_count.marks == 0u &&
                       !g_paint_count.complete),
            "core/paint/document_paint.h answered that CSS 2.1 §2.3.1 \"The canvas\" establishes no rendered "
            "region for this document and then reported a walk over it — %u offer(s), %zu mark(s), complete=%d. "
            "The false arm is stated to return before the walk, so a count with anything in it is that entry "
            "having painted a document it had already said has nowhere to be painted",
            g_paint_count.census.offers, g_paint_count.marks, g_paint_count.complete ? 1 : 0);
    return g_paint.px;
}

/* The length of the run `qjs_paint` last answered. As core/graphics/raster_surface.h says, "Non-premultiplied
   RGBA8 contains 0x00 by construction — every fully transparent pixel is four of them, and every black channel is
   one — so a byte run of pixels has no spelling as a C string and its extent can be carried only as a number beside
   it." It asserts that a paint happened, because zero is already the answer for a document with no image. */
QJS_EXPORT unsigned qjs_paint_bytes(void)
{
    size_t n;

    DCHECK(g_painted,
           "the extent of an image was asked before one was rendered. The pair is ordered — `qjs_paint` "
           "produces and this states how much it produced — and a host that asks this first is reading a "
           "register no render has written, whose zero is indistinguishable from a document with no picture");
    n = raster_surface_bytes(&g_paint);
    /* The one narrowing, a CHECK because truncation would make the host copy a prefix or read past the buffer.
       Every length crosses this ABI as `unsigned` (`html_len`, `body_len`). It cannot fail where `size_t` is 32
       bits (the wasm host, where `raster_surface_init`'s overflow refusal binds); it is for native drivers. */
    CHECKF(n <= (size_t)UINT_MAX,
           "a rendered image is %zu bytes, which this ABI states lengths too narrow to carry — a host would "
           "copy a prefix of the picture and believe it had the whole of it", n);
    return (unsigned)n;
}

/* Whether the world `qjs_paint` last read had a painted frame: 0 is a world no rendering opportunity painted (the
   image is NULL), 1 a frame, whose region may still be empty. Two facts a NULL image cannot separate. Its reader
   is test_forced.c's `abi_paint`, which says which of the two an empty image is; testing/render_raster.mjs does
   not ask it. */
QJS_EXPORT int qjs_paint_framed(void)
{
    DCHECK(g_painted, "whether a frame was painted was asked before qjs_paint read one — the pair is ordered as "
                      "`qjs_paint_bytes` states");
    return g_paint_framed;
}

/* The shape of that run, which the extent does not determine: `4 * width * height` has many factorisations (3686400
   bytes is 1280 x 720, 720 x 1280 or 960 x 960), and every image container states its dimensions in its header
   (`engine/host/test_forced.c`'s `--paint-dir` writes one). Two entries, not one packed answer, so a transposed
   read is a different call, as qjs_abi.h argues for the pointer and the count. They are the surface's own, the
   one core/paint/document_paint.h initialised through core/paint/display_list_raster.h's device-pixel rounding,
   not re-derived from a viewport. Zero is an answer: a document CSS 2.1 §2.3.1 "The canvas" establishes no region
   for has a zero-area surface, which `qjs_paint_bytes` and a NULL from `qjs_paint` describe too. */
QJS_EXPORT unsigned qjs_paint_width(void)
{
    DCHECK(g_painted,
           "the width of an image was asked before one was rendered — `qjs_paint` produces and this states "
           "part of the shape of what it produced, so a host that asks this first is reading a register no "
           "render has written, whose zero is indistinguishable from a document with no picture");
    DCHECKF(g_paint.width >= 0,
            "the rendered surface reports a width of %d. core/graphics/raster_surface.h's extent is "
            "two-sided against its own allocation, so a negative dimension is that allocation having been "
            "made from a number no region produced", g_paint.width);
    return (unsigned)g_paint.width;
}

QJS_EXPORT unsigned qjs_paint_height(void)
{
    DCHECK(g_painted,
           "the height of an image was asked before one was rendered — the pair is ordered exactly as "
           "`qjs_paint_bytes` states, and a register no render has written answers zero for a picture that "
           "was never attempted");
    DCHECKF(g_paint.height >= 0,
            "the rendered surface reports a height of %d — see the width's own assert for why a negative "
            "dimension is this engine's allocation and never a region any medium established", g_paint.height);
    return (unsigned)g_paint.height;
}

/* Why the ink is there, which a bitmap cannot be asked: core/paint/document_paint.h's `DocumentPaintCount` made
   readable (no ink means the walk reached no box, reached boxes that painted nothing, or was stopped).
     · `offers` is core/paint/box_paint.h's count of steps CSS 2.1 §E.2 "Painting order"'s walk offered; zero is a
       walk that never happened, since paint_order.c offers step 1 for every root it walks.
     · `marks` is what was laid: zero offers with zero marks is an empty document; offers with zero marks is a
       walk every box of which painted nothing.
     · `complete` false is a painter that met an operand it could not compute and stopped, leaving a partial
       picture that a host must not publish as the page.
   core/paint/display_list_raster.h's `spans` and `pixels` are rasterizer work counters, not exposed: `pixels`
   counts overlap once per mark, so it would be misread as an area. The fixture reads both directly. */
QJS_EXPORT unsigned qjs_paint_offers(void)
{
    DCHECK(g_painted,
           "what CSS 2.1 §E.2 \"Painting order\"'s walk offered was asked before any walk ran — the register "
           "is written by `qjs_paint` and its zero is that section's answer for a root that generates no box, "
           "so an unwritten one reports a document as empty that was never looked at");
    return g_paint_count.census.offers;
}

QJS_EXPORT unsigned qjs_paint_marks(void)
{
    DCHECK(g_painted,
           "how much ink the last render laid was asked before one was rendered — zero is a real answer for a "
           "document every box of which painted nothing, so a register no render has written reports that "
           "finding for a page nobody painted");
    /* A DCHECK, unlike the extent's CHECK: `UINT_MAX` marks would be tens of gigabytes of `DisplayMark`s, whose
       allocation CHECK fails first, so this guards a count gone wrong; the extent's failure is a host reading past
       a buffer. */
    DCHECKF(g_paint_count.marks <= (size_t)UINT_MAX,
            "the last render laid %zu marks, which this ABI states counts too narrow to carry — the list "
            "holding that many would have failed its own allocation first, so this is a count that lost its "
            "derivation rather than a document that drew this much", g_paint_count.marks);
    return (unsigned)g_paint_count.marks;
}

QJS_EXPORT int qjs_paint_complete(void)
{
    DCHECK(g_painted,
           "whether the last render finished was asked before one was rendered — FALSE is the answer for a "
           "painter that STOPPED, so an unwritten register reports a partial picture for a document that has "
           "no picture at all");
    return g_paint_count.complete ? 1 : 0;
}

/* The three above broken apart: core/paint/box_paint.h's two populations and the document's size. The partition
   (outcomes, which sum to the offers) and the tally (reasons, which sum to nothing) are two entries, so reading a
   reason as a share of the offers is a call mistake rather than an index mistake (qjs_abi.h). The index is
   asserted, not clamped: both enums are closed lists this engine writes and every host includes, and a clamp would
   answer another bucket under the caller's name. The release arm reads an in-range bucket. */
QJS_EXPORT unsigned qjs_paint_offer_outcome(unsigned outcome)
{
    DCHECK(g_painted,
           "what became of the last render's offers was asked before one was rendered — every bucket of an "
           "unwritten census answers zero, and a partition that is zero everywhere reads as a walk that made "
           "no offers rather than as a walk nobody asked for");
    DCHECKF(outcome < (unsigned)BOX_PAINT_OUTCOMES,
            "outcome %u was asked of CSS 2.1 §E.2 \"Painting order\"'s census, which holds %u. "
            "core/paint/box_paint.h's `BoxPaintOutcome` is a CLOSED list this engine writes and every host of "
            "this ABI includes that header, so an index outside it is this engine's own memory rather than a "
            "host asking about a bucket that might exist", outcome, (unsigned)BOX_PAINT_OUTCOMES);
    return g_paint_count.census.outcome[outcome < (unsigned)BOX_PAINT_OUTCOMES ? outcome : 0u];
}

QJS_EXPORT unsigned qjs_paint_decline(unsigned reason)
{
    DCHECK(g_painted,
           "why the last render's offers laid no ink was asked before one was rendered — zero is a real "
           "answer for every reason at once (a document each of whose boxes painted), so an unwritten census "
           "reports that finding for a page nobody painted");
    DCHECKF(reason < (unsigned)BOX_PAINT_DECLINES,
            "reason %u was asked of CSS 2.1 §E.2 \"Painting order\"'s census, which holds %u — see the "
            "outcome entry above for why an index outside a closed enum this engine writes is not a question "
            "a host can legitimately ask", reason, (unsigned)BOX_PAINT_DECLINES);
    return g_paint_count.census.decline[reason < (unsigned)BOX_PAINT_DECLINES ? reason : 0u];
}

QJS_EXPORT unsigned qjs_paint_elements(void)
{
    DCHECK(g_painted,
           "the size of the tree the last render walked was asked before one was rendered — this is the "
           "DENOMINATOR the offer count is read against, so an unwritten register answers zero and makes "
           "every walk look like a walk over an empty document");
    /* At least one whenever the walk ran: the count is over the root's shadow-including inclusive descendants, so
       zero elements beside non-zero offers is two readings taken of two trees. Zero with zero offers is the arm
       where CSS 2.1 §2.3.1 establishes no region. */
    DCHECKF(g_paint_count.elements >= 1u || g_paint_count.census.offers == 0u,
            "CSS 2.1 §E.2 \"Painting order\"'s walk made %u offer(s) over a tree this host counts %u "
            "element(s) in. Both are readings of the SAME subtree at the SAME instant — the walk's own and "
            "core/paint/document_paint.c's — so offers over no elements is the pair having been taken of two "
            "different documents", g_paint_count.census.offers, g_paint_count.elements);
    return g_paint_count.elements;
}

/* The title of the document that picture is of, as its frame captured it, and its length: two entries, as the run
   and its extent are, since a title may hold U+0000. A scalar value string, asserted at the render; the host checks
   it again as input. Valid until the next `qjs_paint` or `qjs_teardown`. */
QJS_EXPORT const char *qjs_paint_title(void)
{
    DCHECK(g_painted && g_paint_title != NULL,
           "a picture's title was asked before one was rendered — `qjs_paint` writes it beside the image");
    return g_paint_title;
}

/* Whether the document that picture is of was completely loaded when it was read (HTML §7.5.8 Finishing the loading
   process): the host's tab stops loading on it. */
QJS_EXPORT int qjs_paint_loaded(void)
{
    DCHECK(g_painted, "whether a picture's document was loaded was asked before one was rendered");
    return g_paint_loaded;
}

/* The canvas colour of the frame that picture is of, 0xRRGGBB, which the window shows where it has no pixel. */
QJS_EXPORT unsigned qjs_paint_canvas_color(void)
{
    DCHECK(g_painted, "a picture's canvas colour was asked before one was rendered");
    return g_paint_canvas_color;
}

QJS_EXPORT unsigned qjs_paint_title_bytes(void)
{
    DCHECK(g_painted && g_paint_title != NULL,
           "a picture's title's length was asked before one was rendered — `qjs_paint` writes it beside the image");
    CHECKF(g_paint_title_n <= (size_t)UINT_MAX, "a title of %zu bytes is past this ABI's lengths", g_paint_title_n);
    return (unsigned)g_paint_title_n;
}

/* Which world that picture is of: solver/world.h's `doc:session:serial`, or `baseline` for the document as no flow
   wrote it (see `paint_world_name`). It asserts a render happened, as its neighbours do, and because a NULL would
   read like the baseline arm to a consumer testing for absence. It answers for the render `qjs_paint` last
   performed, never for this instance now, since a step may switch in another flow. */
QJS_EXPORT const char *qjs_paint_world(void)
{
    DCHECK(g_painted,
           "the world an image was rendered in was asked before one was rendered — the pair is ordered exactly "
           "as `qjs_paint_bytes` states, and an unwritten register answers NULL, which a consumer reads as the "
           "field being absent rather than as this engine never having been asked to paint");
    DCHECK(g_paint_world != NULL,
           "a render has happened and left no world beside it — `qjs_paint` writes both registers on adjacent "
           "lines, so a picture with no timeline on it is that pair having come apart and an image nothing "
           "downstream can attribute");
    return g_paint_world;
}

/* Whether the path that laid that picture's ink took an arm its own concrete example contradicts: `forced`,
   `unforced`, or `baseline` (see `paint_forced_word`, including its named residual). It asserts a render happened
   for `qjs_paint_world`'s reasons, and comes from the same read of the running-flow stamp that named the world. The
   pointer is a constant of this file, and the host never frees it. */
QJS_EXPORT const char *qjs_paint_forced(void)
{
    DCHECK(g_painted,
           "what the path that laid an image's ink stands on was asked before an image was rendered — the "
           "pair is ordered exactly as `qjs_paint_bytes` states, and an unwritten register answers NULL, "
           "which a consumer reads as the field being absent rather than as this engine never having been "
           "asked to paint");
    DCHECK(g_paint_forced != NULL,
           "a render has happened and left no statement of what its path stands on — `qjs_paint` writes this "
           "register and the world's name beside it on adjacent lines and off ONE read of the running-flow "
           "stamp, so a picture carrying a timeline and no grade is that pair having come apart");
    return g_paint_forced;
}

/* A promising export on the WASM host: releasing a stub whose segments moved to the disk tier reads them back. */
QJS_EXPORT void qjs_teardown(void)
{
    DCHECK(g_dom != NULL, "qjs_teardown ran on an instance that was never initialised");
#if defined(__EMSCRIPTEN__)
    spill_js_suspend_enter();
#endif
    /* A flow waiting on a reply holds a snapshot, a COW delta and a parked continuation. flow_finish asserts a flow
       may not finish with a continuation parked, and teardown would evade that, so the rule is stated here:
       the host owes what qjs_pending told it, unless the frontier was paged out, since a parked recipe replays the
       code that issued the request and re-makes it in the resuming session. A DONE that closes over live members
       writes them down first (engine_sched_slice's close), so stepping to DONE is one of the two exits that park.
       It asks the flows (engine_host_owes), which covers a blocking rendezvous too, since a request or send the
       zone was handed stays listed after every flow let go of it, and its answer is owed to nobody.
       Named residual. Not covered: a teardown by a
       host that neither parked nor stepped to DONE, when every live member is parked on a refusal, since
       engine_host_owes skips refused entries and the assert passes. Next diff builds: the pair asked over
       the frontier (a flow still holding a snapshot), which solver/engine.h can answer. How its absence would
       show: a `_park` document naming fewer flows than the census reported live at the last step, with the
       assert silent. */
    DCHECK(engine_frontier_paged() || !engine_host_owes(),
           "qjs_teardown with replies still owed — every flow parked on one is dropped with its continuation. "
           "Provide them, step to DONE, or park the frontier, before ending the session");
    /* This is where the ABI host stops stepping, so the session ends here (solver/engine.h's engine_sched_end):
       an exit other than DONE, such as a referenced instance resting on a stall, leaves one flow switched in,
       and the release below would free its live state as if it were parked. Before the scripts, which the
       session borrows. After DONE it does nothing. */
    engine_sched_end();
    /* The order and membership of this list match test_forced.c's main(), whose gate walks gc_obj_list. */
    /* The frontier first: a suspended flow's heap-frame chain holds the step machines of browser algorithms it is
       stopped inside, and tearing one down runs that component's `fini`, which reads agent state the platform's
       release gives back (solver/engine.h). */
    solver_frontier_free(g_ctx);
    /* The platform's own release column, in reverse declaration order (core/platform.h), which covers every
       component's agent-lifetime state; see core/platform.c for the order of each group. */
    platform_agent_free();
    document_free(g_ctx);   /* the Document and the window it fires `load` at, both held across the lifecycle */
    /* This host's reference to every joined realm, given back here. A joined document's per-realm record is
       released by quickjs's realm-teardown hook, which core/frame/navigable.c installs for every realm of this
       agent, when the realm's graph is collected (the JS_RunGC below, or JS_FreeRuntime); releasing the record
       first would leave a live realm whose Document is gone. `g_ctx` is the realm this host stands in and frees
       by hand at the end, so its record is released by the line above. */
    {
        int i;
        for (i = 0; i < g_joined_n; i++) JS_FreeContext(g_joined_ctx[i]);
    }
    /* `document_free` above releases a realm's record rather than the agent's (it reads `doc_of(ctx)` and clears
       this context's opaque), which the platform column cannot express; `document_agent_free` on the column gives
       back §4.5's class, declarations, ten sub-components and §13.2.7 lifecycle claim. The two are not ordered
       against each other, since a child navigable's document_free runs from quickjs's realm-teardown hook; the
       per-realm half reads no static of core/dom/document.c, which asserts it at its release. */
    realm_intrinsics_free();   /* the declarations are the agent's; each realm's prototypes went with it */
    navigable_free(g_ctx);
    document_parse_task_free_all(g_ctx);
    /* The solver's own release list, one call in solver/engine.h, as the platform's is. */
    solver_agent_free(g_ctx);
    /* After the frontier, because a flow parked inside an IDL member reads this pool at its teardown;
       idl_args_free asserts the ordering. */
    idl_args_free(g_ctx);   /* the dictionary member atoms the declaration pool interned */
    /* The world registry is released by flow_registry_free inside solver_agent_free, so it is not named here. */
    /* The collection is part of the teardown: a run leaves unreachable flow-local garbage, and gc_obj_list counts
       it as it counts a real leak. */
    if (g_rt) JS_RunGC(g_rt);
    if (g_ctx) { JS_FreeContext(g_ctx); g_ctx = NULL; }
    if (g_rt)  { JS_FreeRuntime(g_rt);  g_rt  = NULL; }
    /* After JS_FreeRuntime, because the order is part of the meaning: JS_RegisterStepDef borrows a step definition
       that must outlive the runtime (its [stepleak] report reads `def->steps` to name each unfinished machine), and
       each IDL pool block holds a definition the runtime borrowed. */
    idl_args_pool_free();
    idl_async_iter_free();
    /* Every document of this agent, the joined ones first, for the arenas' sake: core/dom/node_heap.h puts node
       storage on the agent's heap, destroyed with the last document that gives up its claim, so a joined tree left
       undestroyed would hold the agent's whole node heap. */
    {
        int i;
        for (i = 0; i < g_joined_n; i++) {
            dom_document_destroy(g_joined_dom[i]);
            free(g_joined_decoded[i]);   /* after its Document, whose open stream borrows it */
        }
    }
    free(g_joined_ctx); g_joined_ctx = NULL;
    free(g_joined_dom); g_joined_dom = NULL;
    free(g_joined_decoded); g_joined_decoded = NULL;
    g_joined_n = g_joined_cap = 0;
    dom_document_destroy(g_dom);
    g_dom = NULL;
    DCHECKF(node_heap_documents() == 0,
            "%zu document(s) outlived the agent's teardown — the realms, the flows, the joined documents and the "
            "root are gone, so each is a document whose owner (a child navigable's realm record, a realm's "
            "baseline chain, a flow's delta) never ran its destroy", node_heap_documents());
    free(g_root_decoded);   /* after its Document, whose open stream borrows it */
    g_root_decoded = NULL;
    /* The last answer, this file's allocation, freed after the arrays above because it is the one host allocation
       that outlives the context it was composed from; the host reads qjs_result before teardown. */
    json_buf_free(&g_result);
    g_result = (JsonBuf){ 0 };
    g_result_next = NULL;
    /* The last image, this file's for the same reason: outside the runtime's heap, so only this line releases it,
       after the realm because the surface outlives the objects the paint read. `g_painted` goes with it, so a
       resumed session that painted nothing does not answer a length from the previous one's register. */
    free(g_ahead);
    g_ahead = NULL;
    g_ahead_n = 0;
    display_layers_free(&g_layers);
    raster_surface_init(&g_paint, 0, 0);
    free(g_layers_text);
    g_layers_text = NULL;
    /* The name of the world it was taken in and its document's title, released with the pixels they describe. */
    free(g_paint_world);
    g_paint_world = NULL;
    free(g_paint_title);
    g_paint_title = NULL;
    g_paint_title_n = 0;
    /* The grade of that image's path is a constant, so it is cleared rather than freed; the entry reading it
       asserts non-NULL, so a surviving register would answer about the previous session's render. */
    g_paint_forced = NULL;
    g_painted = 0;
    g_paint_framed = 0;
    free(g_hit_intent);
    g_hit_intent = NULL;
    g_begun = 0;
    g_done = 0;
    g_observed_world = 0;
    observed_world_end();
    navigable_set_popup_blocker(true);
#if defined(__EMSCRIPTEN__)
    spill_js_suspend_leave();
#endif
}

/* ---- The capabilities this entry cannot reach yet -----------------------------------------------------
 * Each aborts at its own entry naming what to build. Answering "" or 0 would have the host believe an engine that
 * reports no pending fetches while a flow is parked on one that never arrives. */

/* What the trusted zone still owes the frontier, as `METHOD<TAB>DESTINATION<TAB>INITIATOR<TAB>PROVENANCE<TAB>
   PINNED<TAB>DRIVEN<TAB>CREDENTIALS<TAB>MODE<TAB>REFERRER_POLICY<TAB>REFERRER<TAB>HEADERS<TAB>BODY<TAB>OCCURRENCE<TAB>
   ADDRESS<TAB>KEEPALIVE<TAB>ASKED<TAB>ASKERS<TAB>URL` lines; engine_pending_split is the authority on the grammar. The method, the mode, the
   referrer pair, the header list's and body's digest words and the occurrence are part of the request's identity
   (solver/engine.h), so a GET and a POST to one address are two requests, and so are two outstanding fetches of
   one path; the zone issues each line as it names it and hands (method, mode, referrer policy, referrer, headers,
   body, occurrence, url) back to qjs_provide. The destination is Fetch §2.2.5
   Requests' and travels on this line, so the chokepoint classifies a document's own `<script src>` as well as a
   dynamic `import()`. */
QJS_EXPORT const char *qjs_pending(void)
{
    DCHECK(g_begun, "qjs_pending was asked of an engine that never ran");
    return engine_pending_fetches();
}

/* The requests a resumed frontier awaits from a send the zone took before the park (solver/engine.h's
   engine_pending_awaits), in qjs_pending's grammar and never on it: the zone answers each with qjs_provide from
   that send's record or refuses it with qjs_decline, and never sends it. */
QJS_EXPORT const char *qjs_pending_awaits(void)
{
    DCHECK(g_begun, "qjs_pending_awaits was asked of an engine that never ran");
    return engine_pending_awaits();
}

/* The reply's metadata crosses as JSON text, as qjs_host_answer's does: `{status, statusText, headers: [[name,
   value], …], urlList: [url, …]}`, the same record fetch_reply_new builds for hosts that fetch in C, so
   `response.url` and `response.redirected` reflect the fetch's redirects. JSON `null` is a network error, which the
   delivery machine rejects with the TypeError §5.6 names. The body crosses beside it as bytes, because §2.2.4
   Bodies makes a body's source a byte sequence and JSON cannot carry one without running an algorithm over it: a
   script served `charset=windows-1252` must reach HTML §8.1.4.2's classic decode undecoded. The trusted zone owns
   SOP/CORS/PNA/CORB and no decodes; the bytes are copied into this instance's linear memory and read without a
   transform. A network error carries none (`body == NULL`, `body_len == 0`), distinct from a 204's empty body.
   One delivery for every parked request: a fetch's reply, the document's external script and a lazy chunk's source
   all settle a park registered before suspending, and one engine_provide fills every entry naming that request. */
/* See qjs_abi.h. The content is read off the park the line is judged as (engine_pending_request). */
QJS_EXPORT const char *qjs_request(const char *method, const char *mode, const char *referrer_policy,
                                   const char *referrer, const char *headers, const char *body,
                                   const char *occurrence, const char *url)
{
    static char *text;
    PendRequestKey key = { method, mode, referrer_policy, referrer, headers, body, occurrence, url };

    DCHECK(g_begun, "a request's content was asked of an engine that never ran");
    CHECK(method != NULL && mode != NULL && referrer_policy != NULL && referrer != NULL && headers != NULL &&
          body != NULL && occurrence != NULL && url != NULL, "qjs_request was handed part of a request identity");
    free(text);
    text = engine_pending_request(g_ctx, &key);
    return text ? text : "null";
}

QJS_EXPORT void qjs_provide(const char *method, const char *mode, const char *referrer_policy,
                            const char *referrer, const char *headers, const char *request_body,
                            const char *occurrence, const char *url, const char *how, const char *grants,
                            const char *reach, const char *reply, const char *body, unsigned body_len)
{
    PendRequestKey key = { method, mode, referrer_policy, referrer, headers, request_body, occurrence, url };

    DCHECK_TAKES_ARRIVALS();
    DCHECK(g_begun, "a reply was provided to an engine that never ran");
    /* The request this answers is its identity, in the order the join emitted it; a zone calling with fewer
       fields lands its URL in another field, which engine_provide's mappings refuse. */
    DCHECK(method != NULL && mode != NULL && referrer_policy != NULL && referrer != NULL && headers != NULL &&
           request_body != NULL && occurrence != NULL,
           "a reply was provided with part of the identity qjs_pending's line states (method, mode, referrer "
           "policy, referrer, headers, body, occurrence, url); a host sending less is answering a request it "
           "cannot name");
    DCHECK(reply != NULL, "a reply was provided with no text at all — a network error is the JSON `null`, "
                          "which is a value the engine's delivery distinguishes from a reply it never got");
    {
        JSValue v = engine_reply_record(g_ctx, reply, (const uint8_t *)body, (size_t)body_len);
        /* A reply for a pair with no outstanding park is asserted by engine_provide: the zone answers only what
           it was handed, and a handed request stays outstanding until its answer or refusal. */
        (void)engine_provide(g_ctx, &key, how, grants, reach, v);
        JS_FreeValue(g_ctx, v);
    }
}

/* A streamed reply's later record (solver/reply_body.h): after `qjs_provide` delivered a head carrying the
   `stream` token, each further read of the body is one record `(token, state, bytes)`. `state` is `more`, or
   the body's last record: `end` (with `meta` its `computedType`), `network` (Fetch §4.7's abnormal end, `meta`
   the reason) or `decline` (the zone stopped waiting, `meta` the reason). `bytes` may be empty but is never
   NULL; `meta` is never NULL and is empty for `more`. A token naming no open body is a zone answering a send it
   never streamed. */
QJS_EXPORT void qjs_provide_body(const char *token, const char *state, const char *body, unsigned body_len,
                                 const char *meta)
{
    DCHECK_TAKES_ARRIVALS();
    DCHECK(g_begun, "a body record was provided to an engine that never ran");
    DCHECK(token != NULL && state != NULL && body != NULL && meta != NULL,
           "a body record was provided with no token, state or bytes — an empty piece passes an address and a "
           "zero");
    if (!reply_body_append(g_ctx, token, state, (const uint8_t *)body, (size_t)body_len, meta))
        DFAILF("a body record was provided for the token `%s`, which names no open body — the zone writes a "
               "body record only after the head that opened it, and never after its last", token);
}

/* The zone refusing to ask, which is an answer, not a reply (solver/engine.h's engine_decline; the zone's egress
   policy grades the axis). The pairing assert is engine_decline's, as qjs_provide's is engine_provide's. */
QJS_EXPORT void qjs_decline(const char *line, const char *reason)
{
    DCHECK_TAKES_ARRIVALS();
    DCHECK(g_begun, "a request was refused to an engine that never ran");
    DCHECK(line != NULL && *line != '\0' && !strchr(line, '\n'),
           "a refusal arrived naming no line, or more than one — it answers the one qjs_pending line the zone "
           "judged, whose identity is the request's and whose folded fields say which parks it covers");
    DCHECK(reason != NULL && *reason != '\0',
           "a refusal arrived with no REASON — the flow it refuses will not drain this session, so the reason "
           "is the only account a reader ever gets of it, and it is what says whether a per-origin widening "
           "would make this request fire");
    engine_decline(g_ctx, line, reason);
}

/* What only the trusted zone can answer, as `id<TAB>asker<TAB>clock<TAB>op` lines (engine_host_requests): a
   cross-document operation (creating a navigable, reading through a WindowProxy) is answered by the instance holding that document, which only the offscreen
   knows. The asking flow is suspended until qjs_host_answer lands, so this is pulled every step beside
   qjs_pending, and an unanswered request parks that flow while its siblings run. */
QJS_EXPORT const char *qjs_host_requests(void)
{
    DCHECK(g_begun, "qjs_host_requests was asked of an engine that never ran");
    return engine_host_requests();
}

/* What the engine tells the trusted zone, one-way, as `op` lines, drained by the read. A document created here
   (§4.8.5 "The iframe element"'s child navigable, §7.2.2.1 "Opening and closing windows"'s popup) is announced
   rather than negotiated: its name is minted in this instance, and the host provisions an instance under it and
   routes to it. Pulled every step beside qjs_host_requests; a dropped notice is a document nothing runs, and every
   read through it parks its flow. */
QJS_EXPORT const char *qjs_host_notices(void)
{
    DCHECK(g_begun, "qjs_host_notices was asked of an engine that never ran");
    return engine_host_notices();
}

/* The answer crosses as JSON text so it carries its type (`null` is not "null", `0` is not "0") and can have
   structure: §7.4 step 14's load is answered with `{body, csp}`, since a policy is a property of the response, and
   a cross-origin `otherW.length` is a number, as SECURITY.md states for the cross-instance encoder. An answer is a
   completion, not a value: `completion` is 0 for normal and 1 for a throw whose value is the JSON, because a peer
   answers by running a program (an IDL accessor, a page's setter or function) and a page's `try`/`catch` around
   the operation must see its throw. It is a parameter, so a zone must say which completion it answers with.
   `body`/`body_len` are qjs_provide's byte side-channel: XHR §3.5.6's fetch and §7.4 step 14's `{body, csp}` carry
   fetched bodies. An answer that is a number or a document name passes (NULL, 0). */
QJS_EXPORT void qjs_host_answer(unsigned req, const char *json, unsigned completion,
                                const char *body, unsigned body_len)
{
    DCHECK_TAKES_ARRIVALS();
    DCHECK(g_begun, "an answer was provided to an engine that never ran");
    DCHECK(completion == ENGINE_COMPLETION_NORMAL || completion == ENGINE_COMPLETION_THROW,
           "the trusted zone answered a request with a completion type ECMA-262 6.2.4 does not have — an "
           "operation performed in another instance returns or throws, and nothing else crosses a call site");
    DCHECK(body != NULL || body_len == 0,
           "an answer's body arrived as a null pointer with a length — the pointer and the length describe ONE "
           "byte sequence, so an answer with no body at all passes both as nothing");
    {
        JSValue v;

        /* The answer's allocations, its body's copy among them, sell at rest when refused (engine_rest_arm). */
        engine_rest_arm();
        v = json ? JS_ParseJSON(g_ctx, json, strlen(json), "<host-answer>") : JS_UNDEFINED;
        /* A malformed answer is the host's bug; delivering the exception would surface as the document throwing. */
        DCHECK(!JS_IsException(v), "the host answered a synchronous request with text that is not JSON — the "
                                   "answer crosses as JSON so that it carries its type, and a bare string is "
                                   "not one (it is the JSON text `\"...\"`)");
        /* The body, if this answer has one. `body == NULL` says the answer carries no bytes (a number, a name, a
           completion), so the write happens where the host said there were bytes, and `fetch_reply_set_body`
           asserts the JSON did not also carry a decoded one. */
        if (body && JS_IsObject(v))
            fetch_reply_set_body(g_ctx, v, (const uint8_t *)body, (size_t)body_len);
        else
            DCHECK(body == NULL,
                   "the host answered with BYTES beside something that is not a record — an answer's body is a "
                   "field of the answer, so bytes arriving next to a number, a string or a `null` name a "
                   "record the host did not build");
        engine_rest_disarm();
        /* Routed to one call site by id, never broadcast as a fetched body is, because the answer was computed
           under the asking flow's world; a zero return means that flow is gone and nobody waits. No timeline is
           named: this zone computed the value itself, so there is one of it. */
        engine_host_answer(g_ctx, (uint32_t)req, NULL, NULL, WORLD_AT_NONE, v, (int)completion, ENGINE_ANSWER_HOST);
        JS_FreeValue(g_ctx, v);
    }
}

/* The answer to a rendezvous that is a network send (XHR §3.5.6's fetch): the reply record as JSON with its bytes
   beside it, as qjs_host_answer's, and `how`, `grants` and `reach`, the statements qjs_provide's reply carries,
   which the engine records the reply under (solver/engine.h's engine_host_reply). */
QJS_EXPORT void qjs_host_reply(unsigned req, const char *how, const char *grants, const char *reach, const char *json,
                               const char *body, unsigned body_len)
{
    JSValue v;

    DCHECK_TAKES_ARRIVALS();
    DCHECK(g_begun, "a send's answer was provided to an engine that never ran");
    DCHECK(how != NULL && grants != NULL && reach != NULL && json != NULL && (body != NULL || body_len == 0),
           "a send's answer arrived without its `how`, its `grants`, its `reach` or its record, or with a length "
           "and no bytes");
    engine_rest_arm();
    v = JS_ParseJSON(g_ctx, json, strlen(json), "<host-reply>");
    DCHECK(JS_IsObject(v), "a send's answer is not a reply record — the zone answers XHR §3.5.6's fetch with one, "
                           "whose body is absent for the network error");
    if (body && JS_IsObject(v)) fetch_reply_set_body(g_ctx, v, (const uint8_t *)body, (size_t)body_len);
    engine_rest_disarm();
    engine_host_reply(g_ctx, (uint32_t)req, how, grants, reach, v);
    JS_FreeValue(g_ctx, v);
}

/* The trusted zone refusing to perform a synchronous request: `qjs_decline` refuses an address, this a rendezvous,
 * keyed by the id the engine put on its `qjs_host_requests` line. It is not a `completion` on qjs_host_answer:
 * ECMA-262 6.2.4's return and throw are completions of a call, and a refusal is the call not happening, so widening
 * that enum would hand `engine_host_take` a value the asking machine consumes. `reason` is the zone's own words, in
 * the vocabulary of a blocked scheme or private-network load, since only the rule's applier knows whether a
 * per-origin widening would let the request fire. A zero return is the asking flow having gone, as for
 * `qjs_host_answer`. */
QJS_EXPORT int qjs_host_decline(unsigned req, const char *reason)
{
    DCHECK_TAKES_ARRIVALS();
    DCHECK(g_begun, "a request was refused to an engine that never ran");
    DCHECK(reason != NULL && *reason != '\0',
           "the trusted zone refused a synchronous request with no REASON — the flow parked on it will not "
           "drain this session, and a reader looking at a frontier that stops has nothing else to read");
    return engine_host_decline(g_ctx, (uint32_t)req, reason);
}

/* A peer's clock as the zone states it beside a record: the decimal it read off the record's notice, which the
   zone writes for every record, so anything else is the zone's defect. `what` names the operand. */
static int64_t zone_clock(const char *s, const char *what)
{
    char *end = NULL;
    long long v;

    CHECKF(s != NULL && *s >= '0' && *s <= '9', "the zone stated %s that is not a decimal", what);
    v = strtoll(s, &end, 10);
    CHECKF(*end == '\0' && v >= 0, "the zone stated %s that is not a decimal: %s", what, s);
    return (int64_t)v;
}

/* The return path for a notice. `record` is the notice verbatim as the emitting instance wrote it
   (`qjs_host_notices`), routed here because this instance holds the document it names; `sender_origin` is that
   instance's serialized origin, which only the trusted zone may state (SECURITY.md), since an engine-supplied
   origin would defeat every `event.origin` check. The delivery becomes a flow on the one frontier, ordered,
   preemptible and parkable; nothing runs inside this call. Its allocations, one queue entry per timeline, sell at
   rest when refused (engine_rest_arm): memory decides where a timeline lives, never whether the message lands.
   `due` is the zone's decimal due point on this instance's reply clocks and `sent` the sender's decimal clock at
   the notice (engine_route). */
QJS_EXPORT void qjs_route(const char *record, const char *sender_origin, const char *due, const char *sent)
{
    char *end = NULL;
    long long at;

    DCHECK_TAKES_ARRIVALS();
    DCHECK(g_begun, "a record was routed to an engine whose frontier was never seeded — there is no scheduler to "
                    "run the delivery, so it would be dropped");
    CHECK(due != NULL && *due, "a record was routed with no due point — the zone states one for every route");
    at = strtoll(due, &end, 10);
    CHECK(*end == '\0', "a record was routed with a due point that is not a decimal — the zone writes one");
    engine_rest_arm();
    engine_route(g_ctx, record, sender_origin, (int64_t)at, zone_clock(sent, "a routed record's sender clock"));
    engine_rest_disarm();
}

/* The third record on that line, which seeds nothing: a peer saying one of its worlds is gone, so the COW segment
 * this instance materialized for it can go. It carries no target document (the sender does not track which peers a
 * flow reached, and releasing a world with no segment is a no-op, so the zone broadcasts it to every instance but
 * the sender) and no sender origin (no page code runs). `world` is world_serialize's grammar, verbatim. */
QJS_EXPORT void qjs_world_gone(const char *world)
{
    DCHECK_TAKES_ARRIVALS();
    DCHECK(g_begun, "a world's death was announced to an engine whose frontier was never seeded — a foreign "
                    "segment is materialized by a delivery or an operation, and neither can have arrived");
    engine_world_gone(g_ctx, world);
}

/* The cross-instance seam's other direction: a peer asking this instance to perform an operation. `qjs_route` is a
 * one-way delivery and `qjs_host_answer` an answer the zone computed itself. `record` is the operation verbatim as
 * the asking instance wrote it (the text after the id on its `qjs_host_requests` line); `token` is the zone's
 * rendezvous, opaque to both engines, since two peers may hold the same request id.
 * Nothing runs inside this call: a peer answers by running a program, so the operation becomes a program of every
 * live timeline of the named document on the one frontier. Each completion leaves through `qjs_host_notices` as
 * `remoteop.answer<TAB><token><TAB><world><TAB><marks><TAB><clock><TAB><completion>`, one per timeline, since that
 * document's state is its flows; `<world>` distinguishes N true answers from one answer relayed N times. */
QJS_EXPORT void qjs_perform(const char *token, const char *record, const char *due, const char *sent)
{
    char *end = NULL;
    long long at;

    DCHECK_TAKES_ARRIVALS();
    DCHECK(g_begun, "a cross-agent operation was asked of an engine whose frontier was never seeded — there is "
                    "no timeline to perform it in and no scheduler to run the program that answers it");
    CHECK(due != NULL && *due, "an operation was handed with no due point — the zone states one for every operation");
    at = strtoll(due, &end, 10);
    CHECK(*end == '\0', "an operation was handed with a due point that is not a decimal — the zone writes one");
    engine_perform(g_ctx, token, record, (int64_t)at, zone_clock(sent, "an operation's asking clock"));
}

/* The peer's completion coming back, in remote_object.c's grammar rather than JSON, so it is a second entry beside
 * qjs_host_answer: a zone's answer is a data record (`{body, csp}`), and a peer's may be an object, which crosses
 * as a name into the peer's namespace. The decode happens here, inside the asking instance; the zone routes the
 * text unread. `req` is this instance's request id, recovered by the zone from its token. `world` is which of the
 * answering document's timelines produced this completion, relayed off the `remoteop.answer` notice, so this entry
 * can tell a second timeline (a fork the asking flow owes) from one timeline's answer delivered twice, or
 * ENGINE_ADDRESSEE_NONE for the zone's answer from its record. Returns 1
 * when a flow took the answer and 0 when none did (engine_host_answer). */
QJS_EXPORT int qjs_host_answer_remote(unsigned req, const char *world, const char *marks, const char *sent,
                                     const char *completion)
{
    int type = ENGINE_COMPLETION_NORMAL, taken;
    JSValue v;

    DCHECK_TAKES_ARRIVALS();
    DCHECK(g_begun, "a peer's completion was delivered to an engine that never ran");
    DCHECK(completion != NULL && *completion,
           "a peer's completion arrived with no text — a completion record carries its TYPE in front of its "
           "value, so an empty one is not `undefined`, it is a relay that lost the answer");
    DCHECK(world != NULL && *world,
           "a peer's completion arrived naming no TIMELINE — the answering instance writes the world of the "
           "flow that ran the program on every answer it emits, so an empty one is a relay that dropped the "
           "field, and this instance can then no longer tell the peer's other timelines from a duplicate");
    DCHECK(marks != NULL && *marks,
           "a peer's completion arrived without its timeline's marks — the answering instance writes them beside "
           "the world on every answer, so an empty one is a relay that dropped the field");
    v = remote_completion_decode(g_ctx, completion, &type);
    /* Routed to one call site by id, as qjs_host_answer's is: the operation ran under the asking flow's world. A
       zero return means that flow is gone. A world of ENGINE_ADDRESSEE_NONE is the zone's answer from its record
       of the person's identical operation (host/src/answer_record.rs): no peer timeline computed it, so it is the
       zone's one answer and commits the asker to no timeline it could later address. */
    if (!strcmp(world, ENGINE_ADDRESSEE_NONE)) {
        DCHECK(!strcmp(marks, ENGINE_ADDRESSEE_NONE) && sent != NULL && !strcmp(sent, ENGINE_ADDRESSEE_NONE),
               "a recorded completion carries a timeline's marks or clock — the zone's answer rests on no peer "
               "timeline");
        taken = engine_host_answer(g_ctx, (uint32_t)req, NULL, NULL, WORLD_AT_NONE, v, type, ENGINE_ANSWER_HOST);
    } else {
        taken = engine_host_answer(g_ctx, (uint32_t)req, world, marks, zone_clock(sent, "a peer answer's clock"), v,
                                   type, ENGINE_ANSWER_PEER);
    }
    JS_FreeValue(g_ctx, v);
    return taken;
}

/* The peer's word that no timeline holding the asking flow's rendezvous will answer again, relayed off the
 * `remoteop.exhausted` notice by the zone, which recovers `req` from its token. It retires the asking family's
 * waiting standby (engine_host_exhausted). */
QJS_EXPORT void qjs_host_answers_exhausted(unsigned req)
{
    DCHECK_TAKES_ARRIVALS();
    DCHECK(g_begun, "a peer's exhaustion was delivered to an engine that never ran");
    engine_host_exhausted(g_ctx, (uint32_t)req);
}

/* This instance's Level-1 account, the three facts the trusted zone ranks documents by:
   `{"runnable":0|1,"paid":<novel value>,"pulls":<quanta served>}`. `paid` is novelty_landed_value and
   `pulls` engine_service_work over ENGINE_PULL_WORK, both lifetime counters of this instance; a pull is a fixed
   amount of work (engine.h), so the zone ranks in pulls and reads no work unit. No flow weight crosses: Level 1 compares
   documents by novel value per pull, never one frontier's order against another's. The buffer is this entry's and is overwritten by the
   next call; the host copies the string out of linear memory before it asks again. */
QJS_EXPORT const char *qjs_level1_account(void)
{
    static char buf[128];
    double paid;
    int64_t work;
    int n;

    DCHECK(g_begun, "qjs_level1_account was asked of an engine whose frontier was never seeded");
    paid = novelty_landed_value();
    work = engine_service_work();
    /* The novel credits are a subset of the flow ledger's paid credits (the @S ladder's rungs are paid too). */
    DCHECKF(paid <= flow_credit_paid_value(),
            "the Level-1 novel value %g exceeds the flow ledger's paid value %g — every landed novel credit is one "
            "flow_credit_emit paid", paid, flow_credit_paid_value());
    DCHECKF(paid >= 0.0 && paid == paid && work >= 0,
            "the Level-1 account is negative or NaN (paid %g, serviceWork %lld) — both are sums of non-negative "
            "charges that only climb", paid, (long long)work);
    n = snprintf(buf, sizeof buf, "{\"runnable\":%d,\"paid\":%.17g,\"pulls\":%.17g}", engine_runnable(),
                 paid, (double)work / (double)ENGINE_PULL_WORK);
    CHECK(n > 0 && (size_t)n < sizeof buf, "the Level-1 account did not fit its buffer — the zone would parse a "
                                           "truncated record");
    return buf;
}

#if defined(__EMSCRIPTEN__)
/* The renderer's turn inside a step: an EM_ASYNC_JS import, which the JSPI link wraps in WebAssembly.Suspending,
   so qjs_step's stack (a promising export) waits where the turn was offered while the renderer's event loop runs
   one turn (its Module.hostTurn, a promise), and the step goes on from the same statement. The renderer's ABI
   queue holds every other entry until the step settles. */
EM_ASYNC_JS(void, qjs_host_turn_wait, (void), { await Module.hostTurn(); });
EM_JS(int, qjs_host_turn_stated, (void), { return typeof Module.hostTurn === "function"; });
static void qjs_host_turn_take(void) { qjs_host_turn_wait(); }
#endif

/* The disk tier the RAM floor moves written stubs' bytes and frozen segments to (solver/spill_js.h): the renderer's
   Module.spillStore, over the trusted zone's IndexedDB. The renderer frame installs it once at boot, before Init. A
   host that installs none keeps engine.c's floor DFAIL, which names this entry. */
QJS_EXPORT void qjs_set_spill_store(void)
{
    DCHECK(g_ctx == NULL, "the disk tier was installed after an instance's first session began");
#if defined(__EMSCRIPTEN__)
    engine_set_spill_store(spill_js_store());
#else
    DFAIL("a native host installed the WASM renderer's disk tier — the native driver installs its own "
          "(test_forced.c's TF_SPILL)");
#endif
}

/* The platform's room beside this process's holdings, which the renderer frame measures (its Module.platformRoom)
   and states once at boot, before Init; RAM pressure's limit is then the heap size the platform would grant
   (solver/ram_limit.h's ram_limit_platform_room_state). */
QJS_EXPORT void qjs_set_platform_room(void)
{
    DCHECK(g_ctx == NULL, "the platform's room was stated after an instance's first session began");
    ram_limit_platform_room_state();
}

/* The host's turn: wall milliseconds a slice may hold this thread before the host takes a turn inside the step
   (solver/quantum.h's quantum_step_turn_point), 0 for never. The renderer frame states it once at boot, with the
   module's `hostTurn` supplied at instantiation; the trusted zone never sees the code. Only a WASM host takes
   its turn through this entry: the native driver states its own (test_forced.c's --host-turn-us). */
QJS_EXPORT void qjs_set_host_turn(unsigned ms)
{
    quantum_set_host_turn_us((int64_t)ms * 1000);
#if defined(__EMSCRIPTEN__)
    DCHECK(ms == 0 || qjs_host_turn_stated(),
           "a host turn was stated by a host that supplied no Module.hostTurn to take it through");
    if (ms > 0) quantum_set_step_turn(qjs_host_turn_take);
#else
    DFAIL("a native host stated its turn through the WASM renderer's entry — the native driver states its own "
          "in-step entry (quantum_set_step_turn)");
#endif
}

/* RAM pressure, from the one zone that can see it: the host holds every live engine and the summed working set,
   so the decision is the host's and the timing the engine's. The park is taken at the next step boundary with no
   flow switched in, when every flow's state is a snapshot: that step and the ones after it answer PARKING until the
   last answers DONE, and the residue leaves in the result document's `_park`, for the host to store in IndexedDB and
   hand to a later qjs_begin. Asking is not
   parking: the engine runs until that boundary. */
QJS_EXPORT void qjs_request_park(void)
{
    DCHECK(g_begun, "a park was requested of an engine whose frontier was never seeded — there is nothing to "
                    "write out, and the host would store an empty residue over whatever it had");
    engine_request_park();
}

/* How many bytes of this instance's park, its records and its blobs, the host's store can keep; every byte until it says.
   A park that would pass it writes the members of most value and says how many it left (solver/cold.h's
   cold_park_set_room). Stated again before each park, since another instance's park takes of the same store. */
QJS_EXPORT void qjs_park_room(uint64_t bytes) { cold_park_set_room(bytes); }

/* A host instrument's program, asked of every live timeline: how a driver obtains a JS value computed in the
   analysed document's realm with this engine's unknowns on their concrete examples (solver/engine.h's
   engine_request_dump states the contract). Asking is not running: this is called between steps, with the slice
   closed, and preempt_hook aborts if the scheduler's policy is consulted outside a slice, so the scheduler
   evaluates the ask, which also makes each answer a fact about a timeline. `program` is a NUL-terminated string,
   unlike byte-carrying entries, because it is the zone's own text and a length would restate the terminator. A
   production host does not call this: the program runs in the analysed realm and can write there, so a zone
   reporting findings would be reporting on a document it changed. */
QJS_EXPORT void qjs_request_dump(const char *program)
{
    DCHECK_TAKES_ARRIVALS();
    DCHECK(g_begun, "a dump was asked of an engine whose frontier was never seeded — there is no timeline to "
                    "run the program in, and the register the driver then reads reports a document that "
                    "produced nothing rather than a question nobody was there to answer");
    DCHECK(program != NULL && *program,
           "a dump was asked with no program — the ABI's string parameters cross as addresses and address "
           "zero converts to the EMPTY STRING, so a caller that composed nothing arrives here looking exactly "
           "like one that asked for an empty program, and every live flow would be handed a row to compile");
    engine_request_dump(program);
}


/* Paint every world this run mints (solver/engine.h states the population). It renders nothing, answers nothing,
   chooses no flow and switches nothing in. A host asks only between steps, so the arms this engine forks, runs and
   finishes inside one step are unreachable to any number of asks at the boundary; this standing mode returns the
   thread once per timeline that ends, and the host renders on each. The mode is one-way (flow.h's
   `flow_paint_every_world` says why: a set of world-named images must be a document's complete set of worlds). A
   run that asks for no picture reaches none of this. */
QJS_EXPORT void qjs_request_paint_every_world(void)
{
    DCHECK(g_begun, "an image of every world this run mints was asked of an engine whose frontier was never "
                    "seeded — the mode would stand and the walk that covers the members already standing has "
                    "none to walk, so the boot flow itself, which is the only member holding a document, would "
                    "be the one world such a run never photographed");
    rendering_shows_frames();
    engine_request_paint_every_world();
}

/* The answers, drained: one `<world><TAB><json>` record per timeline that ran the program, newline separated, ""
   when there are none. This file owns the pointer, as for qjs_result. It is not part of `qjs_result`: the result
   document is the product's findings, and an instrument's artifact folded into it would be a measurement posing as
   a finding (testing/render_diff.js refuses the same). */
QJS_EXPORT const char *qjs_dumps(void)
{
    DCHECK(g_begun, "the dump register was read from an engine that never ran");
    return engine_take_dumps();
}

/* Stream what is known so far: the same result document qjs_result returns, on the @RESULT line the smoke entry
   uses, so a long analysis reports as it goes. It touches no flow and drains nothing. The document is not a pure
   function of the frontier: composing it weighs the frontier (flow_wfq_census walks every member with flow_weight,
   then flow_best walks them again), and solver/flow.h's FLOW_SCANS counts that work, so two documents composed at
   one boundary differ in exactly four lifetime counts of `_wfq`: scanCensusRuns +1, scanCensusWeights +members,
   scanOtherRuns +1, scanOtherWeights +members (flow_wfq_census asserts the flow_best delta equals `g_flows_n`).
   Raising them is the cost of reporting, which `scanCensusWeights` against `scanNextWeights` prices; reading the
   counters before the walk would only make the figure one sample stale. `scanOther*` is shared with flow_best's
   other callers and the pager, so a streaming host inflates it by one frontier per call and nothing subtracts that.
   Every other `_wfq` row and every other field is composed from state this entry does not touch, so a checker of
   this contract exempts these four rows by name and holds the rest to equality. `rows` RESULT_SURFACE states
   `_wfq`, `_cold` and `_heap` as null and walks neither the frontier nor the heap, so it moves none of the four. */
static void emit_partial(const ResultCensus *c, ResultRows rows)
{
    JsonBuf js = { 0 };
    int composed;

    DCHECK(g_begun, "qjs_emit_partial was asked of an engine that never ran");
    /* The document is this line's to free: it is composed per call on the host's cadence and grows with the
       finding set, and a leaked copy would count in HEAPU8.length, which every reply reports as
       `workingSetBytes`, so the pool would page out the most productive instance first. */
    composed = result_json_at_rest(&js, g_ctx, c, rows);
    CHECK(composed,
          "a partial result document could not be composed — the findings this engine has accumulated so far are "
          "dropped, and the merge that would have surfaced them is skipped");
    /* One line, written a page at a time. */
    printf("@RESULT ");
    json_buf_write(&js, 0, stdout);
    printf("\n");
    json_buf_free(&js);
    fflush(stdout);
}

/* `whole` is 1 for every row and 0 for the surface (solver/result.h's ResultRows): the trusted zone merges
   findings from the surface on its cadence and asks for the whole document when a reader wants the census. */
QJS_EXPORT void qjs_emit_partial(int whole)
{
    DCHECKF(whole == 0 || whole == 1, "qjs_emit_partial was asked for the row set %d — it is 0 or 1", whole);
    emit_partial(NULL, whole ? RESULT_WHOLE : RESULT_SURFACE);
}

void qjs_emit_partial_census(const ResultCensus *c)
{
    DCHECK(c != NULL && c->swap.n && c->cold.n && c->heap.n && c->wfq.n && c->fork_at.n,
           "a partial document was asked over a census holding no objects — engine_census_emit fills all five "
           "when its lines go out, and the host calls this only then");
    emit_partial(c, RESULT_WHOLE);
}

/* The trusted zone's known identities for this instance's cluster, in solver/novelty.h's set text: what the
   product already holds, so a credit site pays nothing for it. Additive, and valid before qjs_init so that the
   markup the root's parse records is judged against the set too; the zone calls it at boot and again whenever
   another instance's result grows the product. Borrowed: every line is parsed and copied inside the call. */
QJS_EXPORT void qjs_novelty_learn(const char *text)
{
    CHECK(text != NULL, "qjs_novelty_learn was handed no text — the zone states an empty set as the spelling "
                        "line alone");
    novelty_learn(text);
}

/* The identities this instance filed since the zone's take last reached the end, a page of set text at a time,
   "" after the last (solver/novelty.h's novelty_take). Asked after each step, so what the product learns from
   this instance reaches every peer at the next step boundary. */
QJS_EXPORT const char *qjs_novelty_take(void) { return novelty_take(); }

/* The surface rows that changed since the zone's take last reached the end, a page at a time, "" after the last:
   solver/endpoint.h's endpoint_take until it answers "", then solver/solve.h's solve_take, then
   solver/entry_point.h's entry_point_take, then solver/state_chain.h's state_chain_take. Asked after each step, beside qjs_novelty_take, so the record store's
   rows follow the surface at the cost of what changed. */
QJS_EXPORT const char *qjs_record_take(void)
{
    const char *page = endpoint_take();

    if (!*page) page = solve_take(g_ctx);
    if (!*page) page = entry_point_take();
    return *page ? page : state_chain_take();
}
