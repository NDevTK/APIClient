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
#include "core/url/url.h"
#include "solver/concolic.h"   /* a `src` or a `srcdoc` can hold an unknown */
#include "solver/engine.h"
#include "solver/flow.h"
#include "solver/world.h"
#include "core/idl_args.h"
#include "solver/reclaim.h"

/* The slot of the content navigable. Private, so no page code reads or writes it. */
static JSAtom g_atom_navigable = JS_ATOM_NULL;

/* By name, for the callers that have a node and no wrapper. */
bool iframe_element_is(const lxb_dom_node_t *n)
{
    size_t qn = 0;
    const lxb_char_t *q;

    if (!n || n->type != LXB_DOM_NODE_TYPE_ELEMENT) return false;
    q = lxb_dom_element_qualified_name(lxb_dom_interface_element((lxb_dom_node_t *)n), &qn);
    return q && qn == 6 && !strncasecmp((const char *)q, "iframe", 6);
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
    JSValue v = element_attr_get_value(ctx, wrap, "srcdoc");
    bool present = !JS_IsNull(v) && !JS_IsException(v);

    JS_FreeValue(ctx, v);
    return present;
}

/* The `srcdoc` attribute's value, which is the document itself (§7.4.5 "Populating a session history entry").
   Owned and never NULL: an empty attribute is an empty document. The caller has asked iframe_has_srcdoc.
   `algorithm` names its step. */
static char *iframe_srcdoc_resource(JSContext *ctx, JSValueConst wrap, const char *algorithm)
{
    JSValue v = element_attr_get_value(ctx, wrap, "srcdoc");
    const char *c;
    char *out;

    DCHECK(algorithm != NULL, "§4.8.5's `srcdoc` was read for a document resource by a caller that did not name "
                              "the algorithm reading it — step 1 is reached from the post-connection steps and "
                              "from both of §4.8.5's attribute-change triggers, and the assert below is the "
                              "only place that difference is visible");
    DCHECK(!JS_IsNull(v) && !JS_IsException(v),
           "§4.8.5's step 1 read the `srcdoc` attribute of an `<iframe>` that does not have one — every caller "
           "reaches this through iframe_has_srcdoc, which is the same presence test the standard's own \"if "
           "element's srcdoc attribute is specified\" is, so an absent value here means an arm was taken on an "
           "answer that has since changed");
#if APICLIENT_DEV
    if (concolic_is(v)) {
        const char *sh = concolic_shape_c(v);

        DCHECK(sh != NULL,
               "an unknown reached §4.8.5's `srcdoc` with no display shape — the shape is the only thing this "
               "site can say about a document it cannot know, and a value that has lost it names neither the "
               "frame whose markup came from outside nor the source it came from");
        DFAILF("%s read an `<iframe>`'s `srcdoc` and it holds UNKNOWN EXTERNAL INPUT `%s`. This value is not an "
               "address, it is the DOCUMENT: §7.4.5 \"Populating a session history entry\"'s create navigation "
               "params from a srcdoc resource makes a response body out of it and §7.5.2 \"Loading HTML "
               "documents\" parses it, so a page that writes `frame.srcdoc = <attacker input>` is naming a whole "
               "child Document whose MARKUP this engine cannot represent. DO NOT COERCE IT: ToString has no "
               "concolic semantics and the bytes it would produce are a document the run did not observe, which "
               "would report a sink inside that frame as concrete and de-taint the one source that reached it. "
               "BUILD: a child Document PARSED FROM A CONCOLIC RESOURCE, so the tree construction that consumes "
               "these bytes forks where the markup is unknown and a sink inside the frame carries the taint out "
               "— which is the mXSS surface §@S's re-serialization half is about, arriving through an element "
               "instead of through `innerHTML`. THE RECEIVING HALF IS THE PARSE and it is core/loader's, not "
               "this file's: navigable_load_enqueue already carries this value to the load job as a JSValue, so "
               "what is missing is a tokenizer that takes one", algorithm, sh);
    }
#endif
    c = JS_ToCString(ctx, v);
    /* Fatal: an unknown reaches this in a release build, where its ToString throws. It ends the instance, so
       the arm above owes a release answer. */
    CHECK(c != NULL,
          "§4.8.5's `srcdoc` would not convert to bytes: either the allocation failed, or this is a release "
          "build and the attribute holds unknown external input, whose ToString has no concolic semantics — a "
          "dev build names the capability to build at the arm above this line");
    out = reclaim_strdup(c);
    CHECK(out != NULL, "§4.8.5: OOM copying an `<iframe>`'s document resource");
    JS_FreeCString(ctx, c);
    JS_FreeValue(ctx, v);
    return out;
}

/* The `src` attribute's value. Answers owned bytes, or NULL when it is absent. An unknown with no example has
   no bytes: then the answer is NULL and `*unknown` holds the value (owned), for navigable_navigate_unknown.
   Otherwise `*unknown` is JS_UNDEFINED. `algorithm` names the caller's step. */
static char *iframe_src_destination(JSContext *ctx, JSValueConst wrap, const char *algorithm, JSValue *unknown)
{
    JSValue v = element_attr_get_value(ctx, wrap, "src");
    const char *c;
    char *out = NULL;

    DCHECK(algorithm != NULL, "§4.8.5's `src` was read for a destination by a caller that did not name the "
                              "algorithm reading it");
    *unknown = JS_UNDEFINED;
    if (concolic_is(v)) {
        JSValue ex = concolic_example(ctx, v);
        int has_example = !JS_IsUndefined(ex);

        JS_FreeValue(ctx, ex);
        DCHECK(concolic_shape_c(v) != NULL,
               "an unknown reached §4.8.5's `src` with no display shape, which is what names the request its "
               "navigation records");
        if (!has_example) {
            *unknown = v;
            return NULL;
        }
        DFAILF("%s read an `<iframe>`'s `src` and it holds UNKNOWN EXTERNAL INPUT `%s` that carries a concrete "
               "example. BUILD: a child navigable whose address carries the example and the domain, so the "
               "create's load and §4.8.5's navigate take the computed address while a later read of that frame's "
               "`location.pathname` still forks; writing the bare example into the bytes collapses that arm. "
               "core/dom/document.h's document_set_url and document_address_example are the document half; the "
               "route missing is the value through navigable_create and the load job, as "
               "navigable_navigate_unknown carries one with no example",
               algorithm, concolic_shape_c(v));
    }
    if (!JS_IsNull(v) && !JS_IsException(v)) {
        c = JS_ToCString(ctx, v);
        /* Fatal: an unknown with an example reaches this in a release build, past the DFAILF above, and its
           ToString throws. It ends the instance, so that arm owes a release answer. */
        CHECK(c != NULL,
              "§4.8.5's `src` would not convert to bytes: either the allocation failed, or this is a release "
              "build and the attribute holds unknown external input with an example, whose ToString has no "
              "concolic semantics — a dev build names the capability to build at the arm above this line");
        out = reclaim_strdup(c);
        CHECK(out != NULL, "§4.8.5: OOM copying an `<iframe>`'s destination");
        JS_FreeCString(ctx, c);
    }
    JS_FreeValue(ctx, v);
    return out;
}

/* Whether `src` parses, relative to this document, to a `javascript:` URL. */
static bool iframe_src_is_javascript(JSContext *ctx, const char *src)
{
    const char *base_url = document_base_url(ctx);
    UrlRecord base, rec;
    bool have_base, js;

    url_record_init(&base);
    url_record_init(&rec);
    have_base = base_url && *base_url && url_parse(&base, base_url, strlen(base_url), NULL);
    js = *src && url_parse(&rec, src, strlen(src), have_base ? &base : NULL) && rec.scheme &&
         !strcmp(rec.scheme, "javascript");
    url_record_free(&rec);
    url_record_free(&base);
    return js;
}

void iframe_create_navigable(JSContext *ctx, JSValueConst wrap)
{
    char *src, *name, *sandbox;
    /* the value of `srcdoc`, or NULL */
    char *resource = NULL;
    SandboxFlags iframe_flags;
    JSValue proxy;
    bool srcdoc_wins;

    DCHECK(g_atom_navigable != JS_ATOM_NULL, "an iframe's navigable was created before iframe_init ran");
    DCHECK(JS_IsObject(wrap), "something that is not an element wrapper was given a child navigable");
    if (iframe_has_navigable(ctx, wrap)) return;   /* this flow has made it */

    /* The create takes the destination with it, so a frame is made and navigated in one step. `src` is not read
       when there is a `srcdoc`: the two are never both loaded. Each attribute is read through the DOM, in this
       flow's delta. */
    srcdoc_wins = iframe_has_srcdoc(ctx, wrap);
    if (srcdoc_wins) {
        resource = iframe_srcdoc_resource(ctx, wrap,
                                          "HTML §4.8.5 \"The `iframe` element\"'s iframe HTML element "
                                          "post-connection steps step 4, \"process the iframe attributes for "
                                          "insertedNode, with initialInsertion set to true\", into which this "
                                          "engine folds step 3's create");
        src = reclaim_strdup("about:srcdoc");
        CHECK(src != NULL, "§4.8.5: OOM naming step 1's destination");
    } else {
        JSValue unknown;

        src = iframe_src_destination(ctx, wrap,
                                     "HTML §4.8.5 \"The `iframe` element\"'s iframe HTML element "
                                     "post-connection steps step 3, \"create a new child navigable for "
                                     "insertedNode\" (HTML §7.3.1.3 \"Child navigables\"), into which this "
                                     "engine folds step 4's navigate", &unknown);
        /* Two destinations are not folded into the create, which then makes the initial about:blank for
           iframe_process_attributes to navigate: an unknown, and a `javascript:` URL, whose program runs in the
           frame's active document. */
        JS_FreeValue(ctx, unknown);
        if (src && iframe_src_is_javascript(ctx, src)) {
            free(src);
            src = NULL;
        }
    }
    name = element_attr_get(ctx, wrap, "name");
    /* §7.1.5's iframe sandboxing flag set. An absent attribute is the empty set, and an empty one sets nearly
       every flag. */
    sandbox = element_attr_get(ctx, wrap, "sandbox");
    iframe_flags = sandbox ? sandbox_parse_directive(sandbox, strlen(sandbox)) : 0;
    proxy = navigable_create(ctx, src, name, true, NULL, iframe_flags, wrap, resource, /*post*/ NULL,
                             iframe_element_referrer_policy(wrap));
    /* The destination did not parse. The frame keeps an initial about:blank, which takes no document resource. */
    if (JS_IsUndefined(proxy))
        proxy = navigable_create(ctx, NULL, name, true, NULL, iframe_flags, wrap, /*documentResource*/ NULL,
                                 /*post*/ NULL,
                                 iframe_element_referrer_policy(wrap));
    free(resource);
    free(src);
    free(name);
    free(sandbox);
    DCHECK(!JS_IsUndefined(proxy), "an about:blank child navigable could not be created, which has no failing "
                                   "branch — its address needs no parse and its origin is this document's");
    /* Writable, since the removing steps clear the slot. */
    JS_DefinePropertyValue(ctx, (JSValue)wrap, g_atom_navigable, proxy, JS_PROP_WRITABLE);
}

/* The shared attribute processing steps for iframe and frame elements. False is their null: the frame is nested
   in itself. Otherwise `*out_url` is the serialized URL (owned) and `*out_blank` whether it matches
   about:blank. For an unknown `src` with no example the URL is NULL and `*out_unknown` holds the value (owned),
   which is JS_UNDEFINED otherwise. `ctx` is the realm of the element's node document.

   Named residual. Not covered: the URL and history update steps for a URL like `about:blank?foo`. Next diff
   builds: them, in the last step here. Absence shows as: such a frame's `document.URL` answering `about:blank`,
   where Chrome 159.0.8154.112 answers `about:blank?foo`. */
static bool iframe_shared_attribute_steps(JSContext *ctx, JSValueConst wrap, char **out_url, bool *out_blank,
                                          JSValue *out_unknown)
{
    char *src = iframe_src_destination(ctx, wrap,
                                       "HTML §4.8.5 \"The `iframe` element\"'s shared attribute processing "
                                       "steps for `iframe` and `frame` elements, step 2's encoding-parse",
                                       out_unknown);
    UrlRecord base, rec;
    const char *base_url;
    bool have_base, parsed = false;
    JSValue nav, up;

    /* There are no bytes to parse. */
    if (!JS_IsUndefined(*out_unknown)) {
        DCHECK(src == NULL, "§4.8.5's `src` answered both bytes and an unknown");
        *out_url = NULL;
        *out_blank = false;
        return true;
    }
    url_record_init(&rec);
    if (src && *src) {                                                                        /* step 2 */
        base_url = document_base_url(ctx);
        url_record_init(&base);
        have_base = base_url && *base_url && url_parse(&base, base_url, strlen(base_url), NULL);
        parsed = url_parse(&rec, src, strlen(src), have_base ? &base : NULL);
        url_record_free(&base);
    }
    free(src);
    if (!parsed) {                                                                            /* step 1 */
        url_record_free(&rec);
        *out_url = strdup("about:blank");
        CHECK(*out_url != NULL, "§4.8.5's shared attribute processing steps: OOM naming about:blank");
        *out_blank = true;
        return true;
    }
    *out_blank = url_matches_about(&rec, "blank", /*query_must_be_null*/ false);
    *out_url = url_serialize(&rec, /*exclude_fragment*/ false);
    url_record_free(&rec);
    CHECK(*out_url != NULL, "§4.8.5's shared attribute processing steps: a parsed url would not serialize");
    /* Step 3, over the inclusive ancestor navigables: this realm's is the one the element is in. */
    if (*out_blank) return true;   /* no document's address */
    {
        UrlRecord u;
        char *want;
        bool nested = false;

        url_record_init(&u);
        if (!url_parse(&u, *out_url, strlen(*out_url), NULL)) { url_record_free(&u); return true; }
        want = url_serialize(&u, /*exclude_fragment*/ true);
        url_record_free(&u);
        CHECK(want != NULL, "§4.8.5 step 3: a url that parsed would not serialize without its fragment");
        nav = JS_DupValue(ctx, document_window_proxy(ctx));
        while (!nested && window_proxy_is(nav)) {
            /* A navigable with no realm here holds the initial about:blank or another instance's document.
               window_proxy_realm would build the first and cannot answer the second. */
            if (window_proxy_materialized(nav) && !window_proxy_is_remote(nav) &&
                !window_proxy_destroyed(nav)) {
                const char *addr = document_url(window_proxy_realm(ctx, nav));
                UrlRecord a;

                url_record_init(&a);
                if (addr && *addr && url_parse(&a, addr, strlen(addr), NULL)) {
                    char *have = url_serialize(&a, /*exclude_fragment*/ true);
                    nested = have && !strcmp(have, want);
                    free(have);
                }
                url_record_free(&a);
            }
            up = window_proxy_parent_navigable(ctx, nav);
            JS_FreeValue(ctx, nav);
            nav = up;
        }
        JS_FreeValue(ctx, nav);
        free(want);
        if (nested) { free(*out_url); *out_url = NULL; return false; }
    }
    return true;
}

/* Process the iframe attributes with initialInsertion true. The create has already navigated the frame, but for
   the two destinations it left out.

   Named residual. Not covered: the will lazy load element steps, so every frame loads at once. Next diff
   builds: them through core/html/lazy_load.h, which `<img>` uses, with the navigate taken back out of
   navigable_create so that it can wait. Absence shows as: an `<iframe loading=lazy>` far below the viewport
   being fetched on the unforced run. */
void iframe_process_attributes(JSContext *ctx, JSValueConst wrap)
{
    char *url = NULL;
    bool blank = false;
    JSValue unknown;

    DCHECK(iframe_has_navigable(ctx, wrap),
           "§4.8.5's process the iframe attributes ran for an `<iframe>` with no content navigable in this flow — "
           "the post-connection steps create it in the step directly before this one");
    /* Step 1. The create navigated to it. */
    if (iframe_has_srcdoc(ctx, wrap)) return;
    if (!iframe_shared_attribute_steps(ctx, wrap, &url, &blank, &unknown))
        return;                     /* step 3's null */
    if (!JS_IsUndefined(unknown)) {
        JSValue nav = iframe_navigable(ctx, wrap);

        navigable_navigate_unknown(ctx, nav, unknown, iframe_element_referrer_policy(wrap));
        JS_FreeValue(ctx, nav);
        JS_FreeValue(ctx, unknown);
        return;
    }
    /* A URL that matches about:blank gets the load event steps and no navigation. */
    if (blank) iframe_run_load_event_steps(ctx, wrap);
    /* The other destination the create left out.

       Named residual. Not covered: Chrome's timing. Chrome 155.0.8059.84 runs the program and fires the frame's
       `load` before the insertion returns, where §7.4.2.2 queues a task, as this does. Next diff builds: the
       evaluation as a request of this walk, as a script's post-connection steps run theirs. Absence shows as: a
       script right after such a frame not seeing what the program wrote. */
    else if (!strncmp(url, "javascript:", 11)) {
        JSValue nav = iframe_navigable(ctx, wrap);

        JS_FreeValue(ctx, navigable_navigate(ctx, nav, url, /*documentResource*/ NULL, /*post*/ NULL,
                                             iframe_element_referrer_policy(wrap), /*initialInsertion*/ true));
        JS_FreeValue(ctx, nav);
    }
    free(url);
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
    char *url = NULL, *resource = NULL;
    bool blank = false, owed;
    JSValue unknown, nav, result = JS_UNDEFINED;

    DCHECK(iframe_has_navigable(ctx, wrap),
           "§4.8.5's attribute change steps owed process the iframe attributes to an `<iframe>` that has no "
           "content navigable at its drain — the trigger tested for one at the write, and nothing runs between "
           "the write and the drain of the member that made it");
    if (iframe_has_srcdoc(ctx, wrap)) {                                                  /* step 1 */
        resource = iframe_srcdoc_resource(ctx, wrap,
                                         "HTML §4.8.5 \"The `iframe` element\"'s process the iframe attributes "
                                         "step 1, \"navigate to the srcdoc resource\"");
        url = strdup("about:srcdoc");
        CHECK(url != NULL, "§4.8.5: OOM naming about:srcdoc");
    } else {
        if (!iframe_shared_attribute_steps(ctx, wrap, &url, &blank, &unknown))
            return false;           /* step 3's null */
        if (!JS_IsUndefined(unknown)) {
            nav = iframe_navigable(ctx, wrap);
            navigable_navigate_unknown(ctx, nav, unknown, iframe_element_referrer_policy(wrap));
            JS_FreeValue(ctx, nav);
            JS_FreeValue(ctx, unknown);
            return false;
        }
        /* Only the initial insertion treats about:blank apart, so this navigates to it. */
        (void)blank;
    }
    nav = iframe_navigable(ctx, wrap);
    /* Step 4 of navigate an iframe or frame. */
    owed = navigable_navigate_begin(ctx, w, nav, url, resource, /*post*/ NULL, iframe_element_referrer_policy(wrap),
                                    iframe_history_handling(ctx, nav), USER_NAVIGATION_INVOLVEMENT_NONE,
                                    /*source_element*/ JS_NULL, /*form_data_entry_list*/ JS_NULL,
                                    /*exceptionsEnabled*/ false, &result);
    JS_FreeValue(ctx, result);
    JS_FreeValue(ctx, nav);
    free(resource);
    free(url);
    return owed;
}

void iframe_attribute_change_start(IframeAttributeChangeWork *w)
{
    w->begun = 0;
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
    if (!iframe_element_is(n)) return;
    is_srcdoc = strcmp(local, "srcdoc") == 0;
    if (!is_srcdoc && strcmp(local, "src")) return;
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
    if (!iframe_element_is(n)) return;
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
        if (iframe_element_is(n)) {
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

/* §7.3.1.5 "Related navigable collections"' document-tree child navigables, in tree order. The light tree, as
   its name says: a frame in a shadow tree has a navigable and is not counted. Derived at each question from
   this flow's tree and this flow's navigables, since an insert, a removal or a move changes the set.

   A `want` below 0 counts them all, hands each to `visit` when that is not NULL, and answers JS_UNDEFINED.
   Otherwise answers the one at `want`, owned, or JS_UNDEFINED. */
static JSValue child_navigables(JSContext *ctx, int want, int *out_n, IframeChildVisit visit, void *ud)
{
    lxb_dom_node_t *root = document_root_node(ctx);
    lxb_dom_node_t *n;
    int seen = 0;

    if (out_n) *out_n = 0;
    for (n = root; n; n = node_next_in(n, root)) {
        if (iframe_element_is(n)) {
            JSValue w = node_wrap(ctx, n);
            JSValue nav = iframe_navigable(ctx, w);
            JS_FreeValue(ctx, w);
            if (!JS_IsUndefined(nav)) {
                if (want == seen) { if (out_n) *out_n = seen + 1; return nav; }
                if (visit) visit(ctx, nav, ud);
                seen++;
            }
            JS_FreeValue(ctx, nav);
        }
    }
    if (out_n) *out_n = seen;
    return JS_UNDEFINED;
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
    g_atom_navigable = JS_ATOM_NULL;
}
