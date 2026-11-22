/* HTML §7.5.11 "Aborting a document load" — see document_abort.h. */
#include "core/frame/document_abort.h"

#include "check.h"
#include "quickjs.h"
#include "core/dom/document.h"   /* step 4's load parser and the Document's flag */
#include "core/frame/window_proxy.h"
#include "core/html/document_open.h"   /* step 4's script-created parser */
#include "core/html/html_iframe.h"   /* a Document's document-tree child navigables */
#include "core/timing/task_source.h"
#include "solver/flow.h"
#include "solver/quantum.h"

void document_abort(JSContext *realm, uint32_t doc)
{
    Flow *f = flow_running();

    /* Step 1: "Assert: this is running as part of a task queued on document's relevant agent's event loop." */
    DCHECK(f != NULL && quantum_slice_open() && doc != 0,
           "§7.5.11 abort a Document ran outside a flow's task, or for the NONE document");
    /* Step 2. Step 2's "make document unsalvageable" and step 4.3's need no write: core/frame/document_lifecycle.c
       holds no salvageable field, since every reader of it is on a path where it is already false. */
    flow_abort_document_load(f, doc);
    /* Step 3 is WebDriver BiDi's, which this engine does not implement: no navigation ID is ever recorded. */
    /* Step 4. A Document whose navigable is unmaterialized has no parser, and an active parser is either the
       load's (its task performs abort a parser's steps 3 and 8 at its next fill) or §8.4.1's script-created
       one, aborted here. Both cannot stand at once: §8.4.1 step 5 refuses an open from a script the load's
       parser is running, and the load holds the agent between its fills. */
    if (realm == NULL) return;
    if (document_load_parser_standing(realm)) {
        DCHECK(!document_open_stream_standing(realm, document_object(realm)),
               "§7.5.11 step 4 found a Document with both a load parser and a script-created parser standing");
        document_active_parser_abort(realm);
    } else if (document_open_stream_standing(realm, document_object(realm))) {
        document_open_stream_abort(realm, document_object(realm), document_associated(realm));
        document_active_parser_abort(realm);
    }
}

/* The descendant navigables of `realm`'s Document whose active document this agent holds and has materialized,
   in tree order, as an Array (owned). An unmaterialized navigable's initial about:blank has run no code and has
   no child navigables, so it has nothing to abort. */
static JSValue descendants_held(JSContext *ctx, JSContext *realm)
{
    JSValue out = JS_NewArray(ctx), stack = JS_NewArray(ctx);
    uint32_t nout = 0, ntop = 0;
    int n, i;

    CHECK(!JS_IsException(out) && !JS_IsException(stack), "§7.5.11: OOM listing a document's descendant navigables");
    n = iframe_child_navigable_count(realm);
    for (i = n - 1; i >= 0; i--) JS_SetPropertyUint32(ctx, stack, ntop++, iframe_child_navigable(realm, i));
    while (ntop > 0) {
        JSValue kid = JS_GetPropertyUint32(ctx, stack, --ntop);
        JSContext *kr;

        JS_SetPropertyUint32(ctx, stack, ntop, JS_UNDEFINED);
        if (!window_proxy_is(kid) || window_proxy_destroyed(kid) || !window_proxy_materialized(kid) ||
            window_proxy_is_remote(kid)) {
            JS_FreeValue(ctx, kid);
            continue;
        }
        kr = window_proxy_realm(ctx, kid);
        n = iframe_child_navigable_count(kr);
        for (i = n - 1; i >= 0; i--) JS_SetPropertyUint32(ctx, stack, ntop++, iframe_child_navigable(kr, i));
        JS_SetPropertyUint32(ctx, out, nout++, kid);   /* the list takes this reference */
    }
    JS_FreeValue(ctx, stack);
    return out;
}

/* The global task abort a document and its descendants step 3 queues for one descendant navigable: "Abort
   descendantNavigable's active document", read when the task runs. Step 3.2's salvageable propagation has no
   field to write, as above. The task is queued in the descendant's active window, so §7.5.10 step 5 drops it if
   that document is destroyed first. */
static JSValue js_abort_descendant_task(JSContext *ctx, JSValueConst this_val, int argc, JSValueConst *argv)
{
    JSValueConst kid;

    (void)this_val;
    DCHECK(argc == 1 && window_proxy_is(argv[0]),
           "§7.5.11's descendant abort task was queued without the navigable it is for");
    kid = argv[0];
    if (window_proxy_destroyed(kid)) return JS_UNDEFINED;
    DCHECK(window_proxy_materialized(kid) && !window_proxy_is_remote(kid),
           "§7.5.11's descendant abort task ran for a navigable whose active document this agent no longer holds "
           "materialized, while the task queued in that document's window was not dropped with it");
    document_abort(window_proxy_realm(ctx, kid), window_proxy_doc(kid));
    return JS_UNDEFINED;
}

void document_abort_and_descendants(JSContext *ctx, JSValueConst proxy)
{
    JSContext *realm;
    JSValue kids, fn, len;
    uint32_t n = 0, i;

    DCHECK(window_proxy_is(proxy) && !window_proxy_destroyed(proxy),
           "§7.5.11 abort a document and its descendants was given no navigable with an active document");
    /* Step 1 is document_abort's. A peer instance's active document is that instance's to abort.
       Named residual. Not covered: a navigable whose active document a peer instance holds. Next diff builds:
       the abort posted to that instance with the navigation. Absence shows as: a peer's outgoing document
       starting a program or receiving a reply after its navigable began a navigation here. */
    if (window_proxy_is_remote(proxy)) return;
    if (!window_proxy_materialized(proxy)) {
        document_abort(NULL, window_proxy_doc(proxy));
        return;
    }
    realm = window_proxy_realm(ctx, proxy);
    /* Steps 2 and 3, in tree order (the standard asks "in what order?"). */
    kids = descendants_held(ctx, realm);
    len = JS_GetPropertyStr(ctx, kids, "length");
    JS_ToUint32(ctx, &n, len);
    JS_FreeValue(ctx, len);
    for (i = 0; i < n; i++) {
        JSValue kid = JS_GetPropertyUint32(ctx, kids, i);
        JSContext *kr = window_proxy_realm(ctx, kid);

        fn = JS_NewCFunction2(kr, js_abort_descendant_task, "abortDescendant", 1, JS_CFUNC_generic, 0);
        CHECK(!JS_IsException(fn), "§7.5.11: OOM queueing a descendant navigable's abort task");
        JS_EnqueueCallTask(kr, fn, 1, (JSValueConst *)&kid, TASK_SOURCE_NAVIGATION_AND_TRAVERSAL);
        JS_FreeValue(kr, fn);
        JS_FreeValue(ctx, kid);
    }
    JS_FreeValue(ctx, kids);
    document_abort(realm, window_proxy_doc(proxy));   /* step 4 */
}
