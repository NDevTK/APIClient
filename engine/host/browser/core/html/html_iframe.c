/* HTML §4.8.5 "The iframe element": the element's content navigable, the steps that create, navigate and
   destroy it, its members, and the Window's child navigables. See html_iframe.h.

   The navigable is made inside the insert, by the post-connection steps, so `contentWindow` answers on the next
   line. Nothing in that suspends: this instance names the child's document itself and only notifies the host.
   The navigable is kept in a slot on the element's wrapper, so it is per flow, and a flow that never inserted
   the frame has none. */

/* Named residual. Not covered: the iframe load in progress and mute iframe load flags. Next diff builds: both on
   the Document, set around iframe_run_load_event_steps's fire and by step 14 of core/html/document_open.c.
   Absence shows as: `document.open()` in a frame's own `load` listener firing a second `load`. */
#include <stdlib.h>
#include <string.h>
#include <stdio.h>

#include "check.h"
#include "quickjs.h"
#include "core/agent_state.h"
#include "core/html/html_iframe.h"
#include "core/frame/navigation_url.h"
#include "core/html/parse_url.h"
#include "core/html/referrer_policy_attribute.h"
#include "core/dom/element.h"
#include "core/dom/node.h"
#include "core/dom/document.h"
#include "core/events/event.h"
#include "core/events/event_target.h"
#include "core/frame/document_lifecycle.h"
#include "core/frame/navigable.h"
#include "core/frame/navigation_abort.h"
#include "core/frame/sandboxing.h"
#include "core/frame/window_proxy.h"
#include "core/html/fragment_parser.h"   /* an unknown markup's bytes */
#include "core/url/url.h"
#include "solver/concolic.h"   /* a `src` or a `srcdoc` can hold an unknown */
#include "solver/solve.h"      /* both are sinks */
#include "solver/engine.h"
#include "solver/flow.h"
#include "solver/world.h"
#include "core/idl_args.h"
#include "solver/reclaim.h"

/* The slot of the content navigable. Private, so no page code reads or writes it. */
static JSAtom g_atom_navigable = JS_ATOM_NULL;
/* The document-tree child frames of a Document as a list, each where its navigable was created: the wrappers hold
   their neighbours and the head (document_child_frames) the two ends, NULL past an end. A wrapper on no list has
   neither slot. Per flow, as the content navigable's slot is. */
static JSAtom g_atom_next = JS_ATOM_NULL, g_atom_prev = JS_ATOM_NULL;

/* By name, for the callers that have a node and no wrapper. */
bool iframe_element_is(const lxb_dom_node_t *n)
{
    size_t qn = 0;
    const lxb_char_t *q;

    if (!n || n->type != LXB_DOM_NODE_TYPE_ELEMENT) return false;
    q = lxb_dom_element_qualified_name(lxb_dom_interface_element((lxb_dom_node_t *)n), &qn);
    return q && qn == 6 && !strncasecmp((const char *)q, "iframe", 6);
}

bool frame_owner_element_is(const lxb_dom_node_t *n)
{
    return iframe_element_is(n) || (n && lxb_html_tree_node_is((lxb_dom_node_t *)n, LXB_TAG_FRAME));
}

/* §7.1.6 "iframe element referrer policy"; see html_iframe.h. */
const char *iframe_element_referrer_policy(JSValueConst embedder)
{
    lxb_dom_node_t *n;

    if (!JS_IsObject(embedder)) return "";
    n = node_of(embedder);
    if (!iframe_element_is(n)) return "";                                       /* step 2 */
    return referrer_policy_attribute_keyword(lxb_dom_interface_element(n));     /* step 1 */
}

/* The element's content navigable in this flow, owned, or JS_UNDEFINED. */
JSValue iframe_navigable(JSContext *ctx, JSValueConst wrap)
{
    JSValue v;
    if (JS_GetOwnSlot(ctx, &v, wrap, g_atom_navigable) <= 0) return JS_UNDEFINED;
    return v;
}

static JSValue frame_neighbour(JSContext *ctx, JSValueConst at, JSAtom which)
{
    JSValue v;

    return JS_GetOwnSlot(ctx, &v, at, which) <= 0 ? JS_UNDEFINED : v;
}

static void frame_neighbour_set(JSContext *ctx, JSValueConst at, JSAtom which, JSValueConst to)
{
    CHECK(JS_DefinePropertyValue(ctx, (JSValue)at, which, JS_DupValue(ctx, to), JS_PROP_C_W_E) >= 0,
          "§7.3.1.5: OOM linking a document's frames");
}

static bool frame_in_document_tree(const lxb_dom_node_t *n)
{
    while (n->parent) n = n->parent;
    return n->type == LXB_DOM_NODE_TYPE_DOCUMENT;
}

/* The frame `wrap` joins its Document's list at the end, as its navigable has just been created. */
static void frame_list_append(JSContext *ctx, JSValueConst wrap)
{
    lxb_dom_node_t *n = node_of(wrap);
    JSValue head, last;

    if (!frame_in_document_tree(n)) return;
    head = document_child_frames(document_realm_of(n));
    last = frame_neighbour(ctx, head, g_atom_prev);
    DCHECK(JS_IsUndefined(frame_neighbour(ctx, wrap, g_atom_prev)), "a frame was put on its Document's list twice");
    frame_neighbour_set(ctx, wrap, g_atom_prev, JS_IsObject(last) ? last : JS_NULL);
    frame_neighbour_set(ctx, wrap, g_atom_next, JS_NULL);
    frame_neighbour_set(ctx, JS_IsObject(last) ? last : head, g_atom_next, wrap);
    frame_neighbour_set(ctx, head, g_atom_prev, wrap);
    JS_FreeValue(ctx, last);
    JS_FreeValue(ctx, head);
}

static void frame_list_remove(JSContext *ctx, JSValueConst wrap)
{
    JSValue before = frame_neighbour(ctx, wrap, g_atom_prev), after = frame_neighbour(ctx, wrap, g_atom_next), head;

    if (JS_IsUndefined(before)) return;   /* a shadow tree's */
    head = document_child_frames(document_realm_of(node_of(wrap)));
    frame_neighbour_set(ctx, JS_IsObject(before) ? before : head, g_atom_next, after);
    frame_neighbour_set(ctx, JS_IsObject(after) ? after : head, g_atom_prev, before);
    frame_neighbour_set(ctx, wrap, g_atom_prev, JS_UNDEFINED);
    frame_neighbour_set(ctx, wrap, g_atom_next, JS_UNDEFINED);
    JS_FreeValue(ctx, head);
    JS_FreeValue(ctx, after);
    JS_FreeValue(ctx, before);
}

bool iframe_has_navigable(JSContext *ctx, JSValueConst wrap)
{
    JSValue v = iframe_navigable(ctx, wrap);
    bool had = !JS_IsUndefined(v);
    JS_FreeValue(ctx, v);
    return had;
}

/* Whether the element has a `srcdoc` attribute, which decides what a frame shows before `src` is read. Asked of
   the value and not of its bytes, since it can be unknown. */
static bool iframe_has_srcdoc(JSContext *ctx, JSValueConst wrap)
{
    JSValue v = iframe_element_is(node_of(wrap)) ? element_attr_get_value(ctx, wrap, "srcdoc") : JS_NULL;
    bool present = !JS_IsNull(v) && !JS_IsException(v);

    JS_FreeValue(ctx, v);
    return present;
}

/* What process the iframe attributes navigates to. `url` is its bytes, NULL for no `src`, and `resource` the document
   of a `srcdoc`. `computed` holds the values those bytes are the examples of where the attribute is an unknown.
   An `unaddressed` `src` is an unknown with no example: it has no bytes, so the navigable keeps its about:blank and
   navigable_navigate_unknown records the navigation. `measured` is a candidate whose run ends at the sink, which
   navigates nowhere. Every member is owned. */
typedef struct {
    char              *url;
    char              *resource;
    NavigationComputed computed;
    bool               unaddressed;
    bool               measured;
} IframeDestination;

static void iframe_destination_release(JSContext *ctx, IframeDestination *d)
{
    free(d->url);
    free(d->resource);
    JS_FreeValue(ctx, (JSValue)d->computed.url);
    JS_FreeValue(ctx, (JSValue)d->computed.resource);
}

/* Process the iframe attributes' choice of destination: `srcdoc`, else `src`. Both are sinks: a `srcdoc` is the
   markup of a Document of this origin, and a `src` can be a `javascript:` URL, which runs in the frame's active
   document. They are announced whatever the value is, because a candidate's is a string; `announce` is false for the
   second read of one processing. An unknown is navigated to by its example, as Location's members do
   (document_address_example), and its markup is the example's, as innerHTML's is (fragment_markup_cstr). */
static IframeDestination iframe_destination(JSContext *ctx, JSValueConst wrap, bool announce)
{
    IframeDestination d = { NULL, NULL, NAVIGATION_COMPUTED_NONE, false, false };
    JSValue v;
    const char *c;

    if (iframe_has_srcdoc(ctx, wrap)) {
        v = element_attr_get_value(ctx, wrap, "srcdoc");
        if (announce) solve_html_sink(ctx, v);
        c = fragment_markup_cstr(ctx, v);
        CHECK(c != NULL, "§4.8.5: OOM reading an `<iframe>`'s document resource");
        d.resource = reclaim_strdup(c);
        d.url = reclaim_strdup("about:srcdoc");
        CHECK(d.resource != NULL && d.url != NULL, "§4.8.5: OOM copying an `<iframe>`'s document resource");
        JS_FreeCString(ctx, c);
        if (concolic_is(v)) d.computed.resource = v;
        else                JS_FreeValue(ctx, v);
        return d;
    }
    v = element_attr_get_value(ctx, wrap, "src");
    CHECK(!JS_IsException(v), "§4.8.5: OOM reading an `<iframe>`'s `src`");
    if (JS_IsNull(v)) return d;
    if (announce) d.measured = navigation_url_handed(ctx, v, solve_write_site_here(ctx), NULL);
    if (concolic_is(v)) {
        JSValue r = concolic_rederive(ctx, v);   /* over its holes' proposals (iframe_destination_propose) */

        JS_FreeValue(ctx, v);
        v = r;
        d.unaddressed = !concolic_example_present(v);
        d.computed.url = d.unaddressed ? v : html_encoding_parse_unknown_url(ctx, v);
        if (d.unaddressed) return d;
        c = document_address_example(ctx, v);
        JS_FreeValue(ctx, v);
    } else {
        c = JS_ToCString(ctx, v);
        JS_FreeValue(ctx, v);
    }
    CHECK(c != NULL, "§4.8.5: OOM reading an `<iframe>`'s destination");
    d.url = reclaim_strdup(c);
    CHECK(d.url != NULL, "§4.8.5: OOM copying an `<iframe>`'s destination");
    JS_FreeCString(ctx, c);
    return d;
}

bool iframe_destination_propose(JSContext *ctx, lxb_dom_node_t *n, unsigned *asked)
{
    JSValue wrap, v;
    bool pending;

    if (!frame_owner_element_is(n)) return false;
    wrap = node_wrap(ctx, n);
    if (iframe_has_srcdoc(ctx, wrap)) {
        JS_FreeValue(ctx, wrap);
        return false;
    }
    v = element_attr_get_value(ctx, wrap, "src");
    pending = document_address_propose(v, asked);
    JS_FreeValue(ctx, v);
    JS_FreeValue(ctx, wrap);
    return pending;
}

/* Whether `src` parses, relative to this document, to a `javascript:` URL. */
static bool iframe_src_is_javascript(JSContext *ctx, const char *src)
{
    UrlRecord rec;
    bool js = html_encoding_parse_url(ctx, src, strlen(src), &rec) && *src && rec.scheme &&
              !strcmp(rec.scheme, "javascript");

    url_record_free(&rec);
    return js;
}

void iframe_create_navigable(JSContext *ctx, JSValueConst wrap)
{
    char *name, *sandbox;
    IframeDestination d;
    bool folded;
    SandboxFlags iframe_flags;
    JSValue proxy;

    DCHECK(g_atom_navigable != JS_ATOM_NULL, "an iframe's navigable was created before iframe_init ran");
    DCHECK(JS_IsObject(wrap), "something that is not an element wrapper was given a child navigable");
    if (iframe_has_navigable(ctx, wrap)) return;   /* this flow has made it */

    /* The create takes the destination with it, so a frame is made and navigated in one step. Two destinations are
       left out, and the frame is made at its initial about:blank for iframe_process_attributes to navigate: an
       unknown, and a `javascript:` URL, whose program runs in the frame's active document. */
    d = iframe_destination(ctx, wrap, /*announce*/ true);
    folded = d.url != NULL && !d.measured && !concolic_is(d.computed.url) && !concolic_is(d.computed.resource) &&
             !iframe_src_is_javascript(ctx, d.url);
    name = element_attr_get(ctx, wrap, "name");
    /* §7.1.5's iframe sandboxing flag set. An absent attribute is the empty set, and an empty one sets nearly
       every flag. */
    sandbox = iframe_element_is(node_of(wrap)) ? element_attr_get(ctx, wrap, "sandbox") : NULL;
    iframe_flags = sandbox ? sandbox_parse_directive(sandbox, strlen(sandbox)) : 0;
    proxy = navigable_create(ctx, folded ? d.url : NULL, name, true, NULL, iframe_flags, wrap,
                             folded ? d.resource : NULL, /*post*/ NULL, iframe_element_referrer_policy(wrap),
                             /*formSubmission*/ false);
    /* The destination did not parse. The frame keeps an initial about:blank, which takes no document resource. */
    if (JS_IsUndefined(proxy))
        proxy = navigable_create(ctx, NULL, name, true, NULL, iframe_flags, wrap, /*documentResource*/ NULL,
                                 /*post*/ NULL, iframe_element_referrer_policy(wrap), /*formSubmission*/ false);
    iframe_destination_release(ctx, &d);
    free(name);
    free(sandbox);
    DCHECK(!JS_IsUndefined(proxy), "an about:blank child navigable could not be created, which has no failing "
                                   "branch — its address needs no parse and its origin is this document's");
    /* Writable, since the removing steps clear the slot. */
    JS_DefinePropertyValue(ctx, (JSValue)wrap, g_atom_navigable, proxy, JS_PROP_WRITABLE);
    frame_list_append(ctx, wrap);
}

/* The shared attribute processing steps for iframe and frame elements. `*out_url` is the serialized URL (owned) and
   `*out_blank` whether it matches about:blank. `src` is the attribute's bytes, or NULL when it is absent. `ctx` is
   the realm of the element's node document. Step 3's null, for a URL an inclusive ancestor already has, is not
   answered here: Chrome loads one such level and refuses the next, whichever way the frame is navigated
   (navigable.c's nav_load_self_referential).

   Named residual. Not covered: the URL and history update steps for a URL like `about:blank?foo`. Next diff
   builds: them, in the last step here. Absence shows as: such a frame's `document.URL` answering `about:blank`,
   where Chrome 159.0.8154.112 answers `about:blank?foo`. */
static void iframe_shared_attribute_steps(JSContext *ctx, const char *src, char **out_url, bool *out_blank)
{
    UrlRecord rec;
    bool parsed = false;

    url_record_init(&rec);
    if (src && *src) parsed = html_encoding_parse_url(ctx, src, strlen(src), &rec);           /* step 2 */
    if (!parsed) {                                                                            /* step 1 */
        url_record_free(&rec);
        *out_url = strdup("about:blank");
        CHECK(*out_url != NULL, "§4.8.5's shared attribute processing steps: OOM naming about:blank");
        *out_blank = true;
        return;
    }
    *out_blank = url_matches_about(&rec, "blank", /*query_must_be_null*/ false);
    *out_url = url_serialize(&rec, /*exclude_fragment*/ false);
    url_record_free(&rec);
    CHECK(*out_url != NULL, "§4.8.5's shared attribute processing steps: a parsed url would not serialize");
}

/* Process the iframe attributes with initialInsertion true. The create has already navigated the frame, but for
   the two destinations it left out.

   Named residual. Not covered: the will lazy load element steps, so every frame loads at once. Next diff
   builds: them through core/html/lazy_load.h, which `<img>` uses, with the navigate taken back out of
   navigable_create so that it can wait. Absence shows as: an `<iframe loading=lazy>` far below the viewport
   being fetched on the unforced run. */
void iframe_process_attributes(JSContext *ctx, JSValueConst wrap)
{
    IframeDestination d;
    JSValue nav;
    char *url = NULL;
    bool blank = false;

    DCHECK(iframe_has_navigable(ctx, wrap),
           "§4.8.5's process the iframe attributes ran for an `<iframe>` with no content navigable in this flow — "
           "the post-connection steps create it in the step directly before this one");
    d = iframe_destination(ctx, wrap, /*announce*/ false);
    nav = iframe_navigable(ctx, wrap);
    if (d.unaddressed) {
        navigable_navigate_unknown(ctx, nav, d.computed.url, iframe_element_referrer_policy(wrap));
    } else if (d.resource != NULL) {   /* step 1, which the create took unless it is unknown */
        if (concolic_is(d.computed.resource))
            JS_FreeValue(ctx, navigable_navigate_computed(ctx, nav, d.url, d.resource, &d.computed,
                                                          iframe_element_referrer_policy(wrap),
                                                          /*initialInsertion*/ true));
    } else {
        iframe_shared_attribute_steps(ctx, d.url, &url, &blank);
        /* A URL that matches about:blank gets the load event steps and no navigation. */
        if (blank) {
            iframe_run_load_event_steps(ctx, wrap);
        /* The destinations the create left out.

           Named residual. Not covered: Chrome's timing of a `javascript:` URL. Chrome 155.0.8059.84 runs the program
           and fires the frame's `load` before the insertion returns, where §7.4.2.2 queues a task, as this does.
           Next diff builds: the evaluation as a request of this walk, as a script's post-connection steps run
           theirs. Absence shows as: a script right after such a frame not seeing what the program wrote. */
        } else if (concolic_is(d.computed.url) || !strncmp(url, "javascript:", 11)) {
            JS_FreeValue(ctx, navigable_navigate_computed(ctx, nav, url, /*documentResource*/ NULL, &d.computed,
                                                          iframe_element_referrer_policy(wrap),
                                                          /*initialInsertion*/ true));
        }
        free(url);
    }
    JS_FreeValue(ctx, nav);
    iframe_destination_release(ctx, &d);
}

/* Steps 1 and 2 of navigate an iframe or frame. Another instance's navigable answers "auto", which nothing here
   reads: only the navigate event does, and it fires at a document this instance holds. One with no realm yet
   holds an initial about:blank that has completely loaded.

   Named residual. Not covered: the history handling of the load, since navigable_navigate_begin's record
   carries it no further than the event. Next diff builds: it on that record, handed to window_proxy_navigate's
   session history push. Absence shows as: a session history entry too many for a frame navigated before its
   first document finished loading. */
static const char *iframe_history_handling(JSContext *ctx, JSValueConst nav)
{
    if (!window_proxy_materialized(nav) || window_proxy_is_remote(nav) || window_proxy_destroyed(nav)) return "auto";
    return document_completely_loaded(window_proxy_realm(ctx, nav)) ? "auto" : "replace";
}

/* Process the iframe attributes with initialInsertion false, up to the navigate, which is begun on `w`. True
   when navigable_navigate_run has work to drive; false when nothing is owed or the navigation needed no
   suspension. `ctx` is the realm of the element's node document, which is the navigation's source document. */
static bool iframe_attribute_change_begin(JSContext *ctx, JSValueConst wrap, NavigableNavigateWork *w)
{
    IframeDestination d;
    char *url = NULL;
    bool blank = false, owed = false;
    JSValue nav, result = JS_UNDEFINED;

    DCHECK(iframe_has_navigable(ctx, wrap),
           "§4.8.5's attribute change steps owed process the iframe attributes to an `<iframe>` that has no "
           "content navigable at its drain — the trigger tested for one at the write, and nothing runs between "
           "the write and the drain of the member that made it");
    d = iframe_destination(ctx, wrap, /*announce*/ true);
    nav = iframe_navigable(ctx, wrap);
    if (d.measured) {
        /* nothing: the candidate's run ends at this sink */
    } else if (d.unaddressed) {
        navigable_navigate_unknown(ctx, nav, d.computed.url, iframe_element_referrer_policy(wrap));
    } else {
        if (d.resource == NULL) iframe_shared_attribute_steps(ctx, d.url, &url, &blank);
        /* Step 4 of navigate an iframe or frame. Only the initial insertion treats about:blank apart, so this
           navigates to it. */
        owed = navigable_navigate_computed_begin(ctx, w, nav, url ? url : d.url, &d.computed, d.resource,
                                                 /*post*/ NULL, iframe_element_referrer_policy(wrap),
                                                 iframe_history_handling(ctx, nav), USER_NAVIGATION_INVOLVEMENT_NONE,
                                                 /*source_element*/ JS_NULL, /*form_data_entry_list*/ JS_NULL,
                                                 /*exceptionsEnabled*/ false, &result);
        JS_FreeValue(ctx, result);
        free(url);
    }
    JS_FreeValue(ctx, nav);
    iframe_destination_release(ctx, &d);
    return owed;
}

void iframe_attribute_change_start(IframeAttributeChangeWork *w)
{
    w->begun = 0;
    w->proposed = 0;
    navigable_navigate_start(&w->nav);
}

void iframe_attribute_change_visit(JSContext *ctx, IframeAttributeChangeWork *w, JSStepVisit *v)
{
    navigable_navigate_visit(ctx, &w->nav, v);
}

bool iframe_attribute_change_owed(const IframeAttributeChangeWork *w)
{
    return w->begun != 0;
}

int iframe_attribute_change_run(JSContext *ctx, IframeAttributeChangeWork *w, lxb_dom_node_t *n, JSStepHdr *h,
                                JSValue in, JSValue **out_cb, int *out_argc)
{
    JSValue result = JS_UNDEFINED;
    int r;

    DCHECK(document_realm_of(n) == ctx,
           "§4.8.5's attribute change steps were driven outside the element's node document's realm, which is "
           "the navigation's sourceDocument");
    if (!w->begun) {
        JSValue wrap = node_wrap(ctx, n);
        bool owed;

        DCHECK(JS_IsUndefined(in), "§4.8.5's attribute change steps were handed a completion before they asked");
        JS_FreeValue(ctx, in);
        if (iframe_destination_propose(ctx, n, &w->proposed)) {
            JS_FreeValue(ctx, wrap);
            return JS_STEP_YIELD;
        }
        owed = iframe_attribute_change_begin(ctx, wrap, &w->nav);
        JS_FreeValue(ctx, wrap);
        if (!owed) return 0;
        /* The navigate event runs the page's listeners, so it is fired from the driver. */
        w->begun = 1;
        return JS_STEP_YIELD;
    }
    r = navigable_navigate_run(ctx, h, &w->nav, in, out_cb, out_argc, &result);
    DCHECK(r != JS_STEP_ABRUPT,
           "§4.8.5's navigate threw, and it navigates with exceptionsEnabled false, so §7.4.2.2 step 6 answers a "
           "refusal with null rather than a SecurityError");
    if (r) return r;
    JS_FreeValue(ctx, result);
    navigable_navigate_visit(ctx, &w->nav, JS_StepFreeVisitor());
    iframe_attribute_change_start(w);
    return 0;
}

/* The attribute change steps; see html_iframe.h. A change of `srcdoc` always processes the attributes, and one
   of `src` only where there is no `srcdoc`. Removing `srcdoc` navigates to `src`, or to about:blank. `sandbox`
   is not here: core/frame/navigable.c reads the attribute when a navigation begins. */
void iframe_attr_changed(JSContext *ctx, lxb_dom_element_t *el, const char *ns, const char *local)
{
    lxb_dom_node_t *n = lxb_dom_interface_node(el);
    JSValue wrap;
    bool is_srcdoc;

    if (ns && *ns) return;
    DCHECK(local != NULL, "§4.8.5 was asked about an attribute change with no attribute name");
    if (!frame_owner_element_is(n)) return;
    is_srcdoc = strcmp(local, "srcdoc") == 0;
    if (is_srcdoc ? !iframe_element_is(n) : strcmp(local, "src") != 0) return;
    wrap = node_wrap(ctx, n);
    if (!iframe_has_navigable(ctx, wrap)) { JS_FreeValue(ctx, wrap); return; }
    if (!is_srcdoc && iframe_has_srcdoc(ctx, wrap)) { JS_FreeValue(ctx, wrap); return; }
    JS_FreeValue(ctx, wrap);
    /* The navigate runs the page's listeners inside this write, which cannot suspend. So the member that made
       the write drives the steps before it returns. */
    element_attribute_change_record(n);
}

/* Destroy a child navigable (§7.3.1.6 "Navigable destruction"). The element loses it here; its document is
   destroyed in a job.

   Named residual. Not covered: steps 6 to 8, the parent's nested history, which nothing here builds. Next diff
   builds: the nested histories with §7.3.1.3's create, in core/frame/session_history.c. Absence shows as: that
   file's crash at the read of a nested history. */
void iframe_destroy_navigable(JSContext *ctx, JSValueConst wrap)
{
    JSValue proxy = iframe_navigable(ctx, wrap);   /* step 1 */

    if (JS_IsUndefined(proxy)) return;   /* step 2 */
    /* Step 3. Cleared rather than deleted: an empty slot is a null content navigable. Per flow, so a flow that
       kept the frame still has it. */
    JS_DefinePropertyValue(ctx, (JSValue)wrap, g_atom_navigable, JS_UNDEFINED, JS_PROP_WRITABLE);
    frame_list_remove(ctx, wrap);
    /* Step 4, in the child's realm. A navigable with no realm has run no script, so it has nothing to abort,
       and another instance's is that instance's to inform. */
    if (window_proxy_materialized(proxy))
        navigation_abort_child_destroyed(window_proxy_realm(ctx, proxy));
    /* Step 5. */
    document_lifecycle_destroy_child(ctx, proxy);
    JS_FreeValue(ctx, proxy);
}

/* The iframe load event steps; see html_iframe.h.

   Named residual. Not covered: the initial insertion's fire, which is synchronous in the standard and a task
   here, as only the fire at the end of a load should be (§7.5.8). Chrome 159.0.8154.112 runs the `load` listener
   of a frame with no `src` before `append()` returns, and one added on the next line never runs. Next diff
   builds: the fire as a request of the machine that drives the insert. Absence shows as: `append(frame)`
   followed by `frame.onload = f` running `f`. */
void iframe_run_load_event_steps(JSContext *ctx, JSValueConst wrap)
{
    /* Step 1. */
    DCHECK(iframe_has_navigable(ctx, wrap),
           "§4.8.5's iframe load event steps step 1 asserts the element's content navigable is not null, and "
           "this one has none in the running flow — §7.5.8 named this element as its document's navigable's "
           "container, so the container link and the content-navigable slot are naming each other in only one "
           "direction");
    /* Step 6. In the standard it is no task, so it names no task source. */
    event_target_fire(ctx, wrap, event_new(ctx, "load", /*bubbles*/ false, /*cancelable*/ false),
                      JS_UNDEFINED, TASK_SOURCE_NOT_A_TASK);
}

void iframe_post_connection_steps(JSContext *ctx, lxb_dom_node_t *n)
{
    JSValue w;

    DCHECK(ctx != NULL && n != NULL && document_realm_of(n) == ctx,
           "§4.8.5's post-connection steps ran outside the inserted node's document's realm — DOM §4.2.3's steps "
           "belong to the node document, whichever realm performed the insert");
    if (!frame_owner_element_is(n)) return;
    /* Step 1: a document no navigable presents (createHTMLDocument's, a DOMParser's) has no browsing context. */
    if (document_active_realm_of(lxb_dom_interface_node(n->owner_document)) == NULL) return;
    w = node_wrap(ctx, n);
    iframe_create_navigable(ctx, w);                                  /* steps 2 and 3 */
    /* Step 4. A frame with no `src` gets its one `load` from here (§7.5.8 "Finishing the loading process"). */
    iframe_process_attributes(ctx, w);
    JS_FreeValue(ctx, w);
}

/* The light tree only: the conversion of a declarative shadow root connects the frames in it, which runs their
   steps. */
void iframe_document_parsed(JSContext *ctx)
{
    lxb_dom_node_t *root = document_root_node(ctx), *n;

    for (n = root; n; n = node_next_in(n, root)) {
#if APICLIENT_DEV
        if (frame_owner_element_is(n)) {
            JSValue w = node_wrap(ctx, n);

            DCHECK(!iframe_has_navigable(ctx, w),
                   "a light-tree iframe of a Document whose parse ran no insertion steps already has a child "
                   "navigable — its parse ran §4.8.5's post-connection steps, so this walk would process its "
                   "attributes a second time");
            JS_FreeValue(ctx, w);
        }
#endif
        iframe_post_connection_steps(ctx, n);
    }
}

/* §7.3.1.5 "Related navigable collections"' document-tree child navigables. The light tree, as its name
   says: a frame in a shadow tree has a navigable and is on no list. The standard lists them in tree order and Chrome
   159.0.8154.112 in the order their navigables were created, which `window[i]` shows for a frame inserted before
   another, and which a move of the frame does not change; this is Chrome's.

   A `want` below 0 counts them all, hands each to `visit` when that is not NULL until it answers true, and answers
   JS_UNDEFINED. Otherwise answers the one at `want`, owned, or JS_UNDEFINED. */
static JSValue child_navigables(JSContext *ctx, int want, int *out_n, IframeChildVisit visit, void *ud)
{
    JSValue head = document_child_frames(ctx), w = frame_neighbour(ctx, head, g_atom_next), hit = JS_UNDEFINED;
    int seen = 0;
    bool done = false;

    JS_FreeValue(ctx, head);
    while (JS_IsObject(w) && !done) {
        JSValue nav = iframe_navigable(ctx, w), next = frame_neighbour(ctx, w, g_atom_next);

        DCHECK(!JS_IsUndefined(nav), "a Document's list of frames holds an element with no content navigable: its "
                                     "navigable was destroyed and the frame was left on the list");
        /* DOM §4.2.3 remove takes a subtree out of the tree and then runs its frames' removing steps one by one, so
           while the first one's run the others are listed and no longer in the tree. */
        if (!frame_in_document_tree(node_of(w))) {
            JS_FreeValue(ctx, nav);
        } else if (want == seen++) {
            hit = nav;
            done = true;
        } else {
            if (visit) done = visit(ctx, nav, ud);
            JS_FreeValue(ctx, nav);
        }
        JS_FreeValue(ctx, w);
        w = next;
    }
    JS_FreeValue(ctx, w);
    if (out_n) *out_n = seen;
    return hit;
}

void iframe_each_child_navigable(JSContext *ctx, IframeChildVisit visit, void *ud)
{
    DCHECK(visit != NULL, "the document-tree child navigables were walked with nothing to visit them");
    JS_FreeValue(ctx, child_navigables(ctx, -1, NULL, visit, ud));
}

int iframe_child_navigable_count(JSContext *ctx)
{
    int n = 0;
    JSValue v = child_navigables(ctx, -1, &n, NULL, NULL);
    JS_FreeValue(ctx, v);
    return n;
}

JSValue iframe_child_navigable(JSContext *ctx, int index)
{
    return index < 0 ? JS_UNDEFINED : child_navigables(ctx, index, NULL, NULL, NULL);
}

typedef struct { JSContext *ctx; JSValueConst list; uint32_t at; bool last_first; } ChildAppend;

static bool child_append(JSContext *realm, JSValueConst nav, void *ud)
{
    ChildAppend *a = ud;

    (void)realm;
    CHECK(JS_DefinePropertyValueUint32(a->ctx, a->list, a->at, JS_DupValue(a->ctx, nav), JS_PROP_C_W_E) >= 0,
          "§7.3.1.5: OOM listing a document's child navigables");
    a->at += a->last_first ? UINT32_MAX : 1;
    return false;
}

void iframe_child_navigables_append(JSContext *ctx, JSContext *realm, JSValueConst list, uint32_t *n, bool last_first)
{
    const uint32_t count = (uint32_t)iframe_child_navigable_count(realm);
    ChildAppend a = { ctx, list, last_first ? *n + count - 1 : *n, last_first };

    if (count > 0) iframe_each_child_navigable(realm, child_append, &a);
    *n += count;
}

/* ---- contentDocument and contentWindow ---- */

/* contentDocument is §7.3.1.3 "Child navigables"' content document. It rests only when another instance holds
   the document; one held here is answered in the same turn, as a page expects. */
#define CONTENT_DOC_STAGES(X) \
    X(CONTENTDOC_RESOLVE, "HTML §4.8.5 contentDocument → §7.3.1.3 content document steps 1-3 (the content " \
                          "navigable's active document, filtered by §7.2.1's same origin-domain check)") \
    X(CONTENTDOC_ANSWER,  "HTML §7.3.1.3 content document step 4 (the answer, from the instance that holds " \
                          "the document)")
enum { IDL_STEP_STAGE_BASE(CONTENT_DOC_STAGES) CONTENT_DOC_STAGES(JS_STEP_STAGE_ENUM) };
static const char *const CONTENT_DOC_STEPS[] = { CONTENT_DOC_STAGES(JS_STEP_STAGE_LABEL) NULL };

typedef struct { uint32_t req; } ContentDocState;

static void iframe_cd_visit(JSContext *ctx, void *st, JSStepVisit *v) { (void)ctx; (void)st; (void)v; }

static int iframe_content_document_step(JSContext *ctx, JSStepHdr *hdr, void *st, int argc, JSValueConst *argv,
                                        JSValue cb_result, JSValue *presult, JSValue **out_cb, int *out_argc)
{
    ContentDocState *s = st;
    JSValueConst answer;

    (void)argc; (void)argv; (void)out_cb; (void)out_argc;
    JS_FreeValue(ctx, cb_result);

    if (hdr->stage == CONTENTDOC_RESOLVE) {
        JSValue nav = iframe_navigable(ctx, hdr->this_val);
        Flow *f = flow_running();
        char op[1024];
        int n;

        /* Step 1. */
        if (JS_IsUndefined(nav)) { *presult = JS_NULL; return JS_STEP_DONE; }
        /* Step 2. A frame inside a removed subtree keeps its navigable, whose document is gone. */
        if (window_proxy_destroyed(nav)) {
            JS_FreeValue(ctx, nav);
            *presult = JS_NULL;
            return JS_STEP_DONE;
        }
        /* Step 3, same origin-domain and not same origin. */
        if (!window_proxy_same_origin_domain_of(ctx, nav)) {
            JS_FreeValue(ctx, nav);
            *presult = JS_NULL;
            return JS_STEP_DONE;
        }
        /* Step 4, for a document this instance holds. */
        if (!window_proxy_is_remote(nav)) {
            JSContext *cctx = window_proxy_realm(ctx, nav);
            *presult = JS_DupValue(ctx, document_object(cctx));
            JS_FreeValue(ctx, nav);
            return JS_STEP_DONE;
        }
        /* Two documents that differ only in port are in different instances, and are same origin-domain once
           both have set `document.domain`. The record sent below asks for a member that no instance answers, so
           in release the peer aborts on it. */
        DFAIL("HTML §4.8.5 \"The iframe element\"' `contentDocument` reached §7.3.1.3 \"Child navigables\"' "
              "step 4 for a child navigable in ANOTHER INSTANCE. Step 3's filter is same origin-DOMAIN, which "
              "§7.1.1 \"Origins\" makes TRUE for two documents differing only in PORT once both have set "
              "`document.domain` (step 2.1 compares scheme and domain and never the port), while origin_same "
              "makes those same two documents different agents — so this arm is reachable and this is it. "
              "Step 4 returns a DOCUMENT and this seam carries no verb that asks for one: the record below "
              "spells the ask as `windowproxy.get … document`, §7.2.1.3.1 CrossOriginProperties ( O ) does "
              "not list `document`, and the PEER therefore CHECK-aborts in remote_op_parse — in another "
              "process, on a line every cross-agent operation shares, unable to name this read. BUILD THE "
              "VERB: a row of its own in remote_op.c's OPS table whose program runs §7.3.1.3 steps 2-4 in the "
              "instance holding the document and answers through remote_completion_encode over "
              "core/frame/remote_object.c's object name — that name already exists (remote_object_export), so "
              "what is missing is the QUESTION and not the ANSWER");
        DCHECK(f != NULL, "a cross-document read was issued outside a flow — there would be nothing to suspend");
        {
            char *head = engine_record_head("windowproxy.get", world_doc_name(window_proxy_doc(nav)), f);

            n = snprintf(op, sizeof op, "%s", head);
            free(head);
        }
        CHECK(n > 0 && (size_t)n < sizeof op,
              "a cross-document read's head did not fit its record — a truncated record reaches no instance, and "
              "the asking flow parks on a question nothing will ever be asked");
        /* No answer of the peer's puts this flow in a timeline of it, so the record names no addressee. */
        n += snprintf(op + n, sizeof op - (size_t)n, "\t%s\tdocument", ENGINE_ADDRESSEE_NONE);
        CHECK((size_t)n < sizeof op,
              "a cross-document read's addressee and member did not fit its record — the peer would run a "
              "program for a TRUNCATED member, answering a different question as if it were this one");
        JS_FreeValue(ctx, nav);
        s->req = engine_host_request(ctx, op);
        hdr->stage = CONTENTDOC_ANSWER;
        return JS_STEP_YIELD;
    }
    DCHECK(hdr->stage == CONTENTDOC_ANSWER, "contentDocument resumed into a stage §7.3.1.3's content "
                                            "document does not have");
    DCHECK(s->req != 0, "contentDocument is parked on step 4 with no request outstanding — the stage says a "
                        "peer was asked and nothing was");
    if (!engine_host_answered(s->req, &answer))
        return JS_STEP_YIELD;
    /* Declined: nobody asked the peer.

       Named residual. Not covered: an unknown Document, so the answer is null, the one value of the member's
       type that can be built without the peer. Next diff builds: a lent-object unknown
       (core/frame/remote_object.h) for the peer's Document. Absence shows as: a declined read exploring only a
       page's null branch. */
    if (engine_host_declined(s->req)) {
        int completion;

        JS_FreeValue(ctx, engine_host_take(ctx, s->req, &completion));
        s->req = 0;
        *presult = JS_NULL;
        return JS_STEP_DONE;
    }
    /* The peer's completion, whose throw is raised here. */
    {
        int r = engine_host_take_completion(ctx, s->req, presult);
        s->req = 0;
        return r;
    }
}

static const IdlStepDecl CONTENT_DOC_DECL = { iframe_content_document_step, sizeof(ContentDocState),
                                              iframe_cd_visit, NULL,
                                              "HTML §4.8.5 HTMLIFrameElement.contentDocument "
                                              "(over §7.3.1.3's content document)", CONTENT_DOC_STEPS };

/* contentWindow. The proxy is this instance's even when the document is not, so nothing suspends.

   Named residual. Not covered: Web IDL §3.7.6 "Attributes"' brand check, here and in contentDocument. Next diff
   builds: the TypeError for a receiver that is not an `iframe`. Absence shows as:
   `HTMLIFrameElement.prototype.contentWindow` answering null. */
static JSValue js_iframe_content_window(JSContext *ctx, JSValueConst this_val, int magic)
{
    JSValue v = iframe_navigable(ctx, this_val);
    (void)magic;
    if (JS_IsUndefined(v)) return JS_NULL;
    return v;
}

void iframe_init(JSContext *ctx)
{
    DCHECK(g_atom_navigable == JS_ATOM_NULL, "iframe_init ran twice — one instance is one document");
    g_atom_navigable = JS_NewPrivateAtom(ctx, "iframeNavigable");
    CHECK(g_atom_navigable != JS_ATOM_NULL, "the iframe navigable slot could not be interned");
    agent_state_atom("html_iframe", &g_atom_navigable,
                     "§4.8.5's navigable slot name on an iframe's wrapper, and the declaration latch");
    g_atom_next = JS_NewPrivateAtom(ctx, "nextFrame");
    g_atom_prev = JS_NewPrivateAtom(ctx, "previousFrame");
    CHECK(g_atom_next != JS_ATOM_NULL && g_atom_prev != JS_ATOM_NULL, "the frame list's slots could not be interned");
    agent_state_atom("html_iframe", &g_atom_next, "the frame list's slot name for the next frame");
    agent_state_atom("html_iframe", &g_atom_prev, "the frame list's slot name for the previous frame");
}

/* Taken once per agent, for each realm's install. */
static int g_content_doc_id = -1;

void iframe_declare(JSContext *ctx)
{
    g_content_doc_id = idl_getter_id_step(ctx, &CONTENT_DOC_DECL, 0);
}

void iframe_install(JSContext *ctx, JSValueConst proto)
{
    DCHECK(g_content_doc_id >= 0, "§4.8.5's members were installed before they were declared");
    idl_install_accessor(ctx, proto, "contentWindow", js_iframe_content_window, 0, -1);
    idl_install_accessor_step(ctx, proto, "contentDocument", g_content_doc_id, -1);
}

void iframe_free(JSRuntime *rt)
{
    JS_FreeAtomRT(rt, g_atom_navigable);
    JS_FreeAtomRT(rt, g_atom_next);
    JS_FreeAtomRT(rt, g_atom_prev);
    g_atom_navigable = g_atom_next = g_atom_prev = JS_ATOM_NULL;
}
