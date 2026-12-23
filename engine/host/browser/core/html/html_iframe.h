/* HTML §4.8.5 "The iframe element". See html_iframe.c. */
#ifndef ENGINE_HOST_BROWSER_CORE_HTML_HTML_IFRAME_H
#define ENGINE_HOST_BROWSER_CORE_HTML_HTML_IFRAME_H

#include <lexbor/dom/dom.h>
#include <stdbool.h>

#include "quickjs.h"
#include "quickjs-step.h"
#include "core/frame/navigable.h"   /* NavigableNavigateWork */

void iframe_init(JSContext *ctx);
/* Whether the node is an `<iframe>`. By its name, without case, since createElement('IFRAME') makes one too. */
bool iframe_element_is(const lxb_dom_node_t *n);
/* Whether the node is one of the elements that hold a child navigable here: an `<iframe>`, or a `<frame>` (HTML §16.3.3
   "Frames"), whose attributes are processed as an iframe's `src` is, with no `srcdoc`, `sandbox` or referrer policy. */
bool frame_owner_element_is(const lxb_dom_node_t *n);
/* §7.1.6 "iframe element referrer policy": the keyword of the element's `referrerpolicy` state, or "" for
   JS_NULL, JS_UNDEFINED and any other container. Borrowed and never NULL. Not the attribute's own bytes, which
   are matched without case and can be invalid. */
const char *iframe_element_referrer_policy(JSValueConst embedder);
/* Declare once per agent; install contentWindow and contentDocument on each realm's prototype. */
void iframe_declare(JSContext *ctx);
void iframe_install(JSContext *ctx, JSValueConst proto);
/* Whether the element has a content navigable in the running flow. */
bool iframe_has_navigable(JSContext *ctx, JSValueConst wrapper);
/* That navigable's WindowProxy, owned, or JS_UNDEFINED. An engine walk asks this and not `contentWindow`, which
   is an accessor. */
JSValue iframe_navigable(JSContext *ctx, JSValueConst wrapper);
/* The post-connection steps' create of a child navigable. Does not suspend. Does nothing for an element that
   has one in this flow. */
void iframe_create_navigable(JSContext *ctx, JSValueConst wrapper);
/* Process the iframe attributes with initialInsertion true, which follows the create. A frame whose URL matches
   about:blank gets its one `load` event here. The other case is IframeAttributeChangeWork. */
void iframe_process_attributes(JSContext *ctx, JSValueConst wrapper);
/* The attribute change steps, called for every attribute of every element. A change of `srcdoc`, or of `src`
   without a `srcdoc`, of an `<iframe>` with a content navigable records the element
   (element_attribute_change_record), and the member that made the write drives the work below before it returns. */
void iframe_attr_changed(JSContext *ctx, lxb_dom_element_t *el, const char *ns, const char *local);
/* Whether a hole of the unknown `src` of the `<iframe>` `n` has its domain's proposal pending
   (document_address_propose), so the driving machine yields and asks again. `*asked` is zero at the first ask for
   the node. False for any other node. */
bool iframe_destination_propose(JSContext *ctx, lxb_dom_node_t *n, unsigned *asked);
/* Process the iframe attributes with initialInsertion false. Its navigate fires the navigate event at a same
   origin-domain frame before the write returns, as Chrome 155 does. Started with iframe_attribute_change_start;
   the holder's visit names it. */
typedef struct {
    uint8_t begun;                 /* the navigate is begun and `nav` holds its event */
    unsigned proposed;             /* iframe_destination_propose's */
    NavigableNavigateWork nav;
} IframeAttributeChangeWork;
void iframe_attribute_change_start(IframeAttributeChangeWork *w);
void iframe_attribute_change_visit(JSContext *ctx, IframeAttributeChangeWork *w, JSStepVisit *v);
bool iframe_attribute_change_owed(const IframeAttributeChangeWork *w);
/* Drives the work for the `<iframe>` `n` in its node document's realm. `h` is the driving machine's header, and
   `in` its re-entry value (consumed). Answers a positive code for the caller to return, or 0 when done, with
   `w` back at its start. */
int iframe_attribute_change_run(JSContext *ctx, IframeAttributeChangeWork *w, lxb_dom_node_t *n, JSStepHdr *h,
                                JSValue in, JSValue **out_cb, int *out_argc);
/* The removing steps: destroys the content navigable, after which `contentWindow` is null. Does nothing for an
   element without one. */
void iframe_destroy_navigable(JSContext *ctx, JSValueConst wrapper);
/* The iframe load event steps, which fire `load` at the element: for a document a navigation produced, when it
   has completely loaded (core/dom/document.c), and for the initial about:blank from iframe_process_attributes.
   Never both. `ctx` is the realm of the element, not of the frame. */
void iframe_run_load_event_steps(JSContext *ctx, JSValueConst wrapper);
/* The post-connection steps for `n`, in its node document's realm. Does nothing for a node that is not an
   `<iframe>`. Called by both ways into DOM §4.2.3 insert step 12: core/dom/element.c's walk and
   node_parser_insertion_steps. In a document with no browsing context it makes no navigable: Chrome 159.0.8154.112
   answers a null `contentWindow` for one in a createHTMLDocument() document. */
void iframe_post_connection_steps(JSContext *ctx, lxb_dom_node_t *n);
/* The same steps for the light tree of a Document whose parse ran no insertion steps (core/dom/document.h's
   document_parsed_unstepped). */
void iframe_document_parsed(JSContext *ctx);

/* The document-tree child navigables, in the order they were created (html_iframe.c): what `window.length` counts and `window[i]` answers. The
   one at `index` is owned, or JS_UNDEFINED. Each question walks the document's list of frames, so a loop over the
   children takes one of the walks below and never an index at a time. */
int     iframe_child_navigable_count(JSContext *ctx);
JSValue iframe_child_navigable(JSContext *ctx, int index);
/* The same set in one walk, ended by the visit that answers true. `nav` is borrowed for the call. */
typedef bool (*IframeChildVisit)(JSContext *ctx, JSValueConst nav, void *ud);
void iframe_each_child_navigable(JSContext *ctx, IframeChildVisit visit, void *ud);
/* The children of the document of `realm` written to the array `list` (of `ctx`'s) from index `*n` on, which is moved
   past them: in that order, or the last first, as a stack popped from its end gives a pre-order walk. */
void iframe_child_navigables_append(JSContext *ctx, JSContext *realm, JSValueConst list, uint32_t *n, bool last_first);

void iframe_free(JSRuntime *rt);

#endif
