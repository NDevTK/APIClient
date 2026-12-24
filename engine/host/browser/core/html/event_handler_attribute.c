/* HTML §8.1.8.1 "Event handlers" — the ATTRIBUTE CHANGE STEPS. See event_handler_attribute.h for why this half
 * of §8.1.8.1 is a file of its own and the other half is in core/events/event_target.c. */
#include <stdbool.h>
#include <stddef.h>
#include <string.h>

#include <lexbor/dom/dom.h>
#include <lexbor/html/html.h>   /* §8.1.8.2's third table is body and frameset ELEMENTS — the tag test */

#include "check.h"
#include "quickjs.h"
#include "core/dom/attr_list.h"
#include "core/dom/document.h"
#include "core/dom/element.h"
#include "core/dom/node.h"
#include "core/dom/shadow_root.h"
#include "core/events/event_target.h"
#include "core/frame/csp_directive_list.h"
#include "core/frame/policy_container.h"
#include "core/html/event_handler_attribute.h"
#include "solver/dom_cow.h"

/* §8.1.8.2's THIRD table is "exposed on all body and frameset elements", so the membership question needs the
   element's TYPE. It is the same test core/html/html_element.c makes for §8.1.8.1's determine the target of an
   event handler step 1, and it is made twice on purpose rather than shared: this one decides whether the name
   is a CONTENT ATTRIBUTE at all (step 1 of the attribute change steps) and that one decides which OBJECT the
   handler acts upon (step 1 of the determination), and the day a standard adds a third element to either
   table only one of the two moves. */
static bool eha_is_body_or_frameset(const lxb_dom_node_t *n)
{
    return n != NULL && n->type == LXB_DOM_NODE_TYPE_ELEMENT &&
           (lxb_html_tree_node_is((lxb_dom_node_t *)n, LXB_TAG_BODY) ||
            lxb_html_tree_node_is((lxb_dom_node_t *)n, LXB_TAG_FRAMESET));
}

bool event_handler_attribute_is(const lxb_dom_element_t *el, const char *name, size_t n)
{
    int index = event_target_handler_attribute_index(name, n);

    return index >= 0 && event_target_handler_attribute_on_element(index, eha_is_body_or_frameset(&el->node));
}

/* §8.1.8.1's ATTRIBUTE CHANGE STEPS 2-5, once step 1 has resolved the name to a row. Both entry points below
   reach it, and that is the whole reason it is one function: the DOM chokepoint arrives with a NUL-terminated
   local name and the parsed walk arrives with a (pointer, length) out of lexbor's attribute list, so step 1 is
   spelled twice and everything after it exactly once. */
static void eha_apply(JSContext *ctx, lxb_dom_element_t *el, lxb_dom_node_t *n, int index,
                      const char *value, size_t value_len)
{
    JSValue exposed, target;

    /* STEP 2 — "let eventTarget be the result of determining the target of an event handler given element and
       localName". THE ELEMENT, not the running realm's anything: `<body onload=…>` acts upon that body's own
       Document's Window, which for an element reached across a same-origin frame boundary is not this one. */
    exposed = element_wrap(ctx, el);
    DCHECK(JS_IsObject(exposed),
           "§8.1.8.1's attribute change steps could not reach the element's own wrapper — step 2 determines "
           "the target OF AN OBJECT, and an element whose wrapper does not exist is one this realm has never "
           "handed the page, which is not a state DOM §4.9's chokepoint can be entered in");
    target = event_target_determine_handler_target(ctx, exposed, index);
    JS_FreeValue(ctx, exposed);

    /* STEP 3 — "if eventTarget is null, then return". Null is the determination's own third outcome, not an
       error: a body element in a `DOMParser` document or an XHR `responseXML` has no Window to act upon, and a
       browser drops the handler silently exactly here. */
    if (JS_IsNull(target))
        return;

    if (value == NULL) {
        /* STEP 4 — "if value is null, then deactivate an event handler given eventTarget and localName". This
           is a REMOVED attribute, which DOM §4.9's "remove an attribute" reaches with a null new value; it is
           not an EMPTY one. `<div onclick="">` is a handler whose body is the empty FunctionBody, which
           compiles and does nothing, and which a browser reports as a function from `div.onclick`. */
        event_target_deactivate_handler(ctx, target, index);
    } else {
        /* STEP 5.1 — "if the Should element's inline behavior be blocked by Content Security Policy? algorithm
           returns Blocked when executed upon element, `script attribute`, and value, then return". CSP §4.2.3
           with type "script attribute", which §6.8.2 maps to `script-src-attr` and §6.8.3 falls back through
           `script-src` to `default-src`, so `script-src 'self'` kills every inline handler on the page while
           leaving its `<script src>` alone — which is exactly the state §@S(a) requires a PoC to be judged
           against rather than assumed away.
           THE POLICY IS THE ELEMENT'S NODE DOCUMENT'S and not the running realm's, for step 2's reason: CSP
           states every one of these questions over a document's global object's csp list, and an attribute set
           on an element of another same-origin document is that document's question.
           RETURNING HERE LEAVES THE HANDLER AS IT WAS, which is what the step says and is not the same as
           deactivating: a blocked write does not remove a handler an earlier allowed write installed. */
        if (!policy_allows_inline(csp_reporter(ctx), document_policy_of(n->owner_document),
                                  CSP_INLINE_SCRIPT_ATTRIBUTE, el, /*nonce*/ "", value, value_len)) {
            JS_FreeValue(ctx, target);
            return;
        }
        /* Steps 5.2, 5.3, 5.5 and 5.6. Step 5.4's location, the script position that set the attribute, is not
           carried: only the report of a handler that does not parse reads it, which is the named residual in
           core/events/event_target.c's handler_current_run. */
        event_target_set_uncompiled_handler(ctx, target, index, value, value_len,
                                            dom_cow_attr_taint(el, event_target_handler_attribute_name(index)));
    }
    JS_FreeValue(ctx, target);
}

void event_handler_attribute_changed(JSContext *ctx, lxb_dom_element_t *el, const char *ns, const char *local,
                                     const char *value, size_t value_len)
{
    lxb_dom_node_t *n;
    int index;

    DCHECK(el != NULL, "§8.1.8.1's attribute change steps were run for no element — every one of DOM §4.9's "
                       "attribute change steps is given the element the attribute is on");
    DCHECK(local != NULL, "§8.1.8.1's attribute change steps were run with no attribute name — step 1 tests it "
                          "against the event handler content attribute set and there is no name in a null one");

    /* STEP 1, FIRST HALF — "if namespace is not null … then return". A content attribute is the null
       namespace's; a `foo:onclick` set through setAttributeNS is a different attribute entirely, and the same
       test core/html/html_link.c's attribute change steps make. */
    if (ns && *ns)
        return;
    n = lxb_dom_interface_node(el);
    /* STEP 1, SECOND HALF — "or localName is not the name of an event handler content attribute ON ELEMENT".
       BOTH halves of that clause, and the second is not the first: `onmessage` is the name of an event handler
       IDL attribute (§9.4.2's, on MessagePort) and is a content attribute on nothing, and `onunload` is a
       content attribute on a body and a frameset and on no other element — so `<div onunload="x">` is an
       ordinary attribute in every browser. A test that asked only whether the name is in the list would have
       registered a marker listener on the div for a type nothing dispatches at it.
       IT IS ASKED OF EVERY ELEMENT AND NOT ONLY OF HTML ONES, because SVG 2 §15.8 "Event attributes" gives SVG
       elements the same attributes — its own example is `<rect onclick="MyClickHandler(evt)" .../>` and its
       text is "the character data content of an event attribute becomes the definition of the ECMAScript
       function which gets invoked in response to the event". `<svg onload=…>` is also the auto-firing position
       solver/solve_html.c's constructed breakouts end in, so an element-namespace filter here would make the
       one markup class the solver derives for unreachable in the engine that has to run it.

       THE SPELLING AND THE NUMBER WERE BOTH WRONG HERE, FOR TWO UNRELATED REASONS. This site read `SVG2`
       as one token, and `citegen.mjs`'s `joinLevel` builds a levelled shortname only across a SPACE — the
       other 37 SVG citations in this tree all write `SVG 2`, which joins to `svg-2`, which `LEVELLED`
       accepts and `classifyAnchor` answers `other:` for, so they are foreign and unjudged. The no-space
       form joins nothing and matches no list, so it anchored to NOTHING and fell to this file's own vote,
       which is carried by a standard that never named it. §15.9 was then the 2018 Candidate
       Recommendation's number: the Editor's Draft of 14 September 2025 DELETES that chapter's
       `Magnification and panning`, so every section from §15.7 down shifts by one and `Event attributes`
       is §15.8. The citation is owed to the document the editors MAINTAIN, and the two are seven years
       apart. Chapter 9 and Appendix B — which carry every other SVG citation in this tree — are
       heading-for-heading IDENTICAL between the two editions, so no sibling here pins an edition and this
       is the first SVG citation in the tree that an edition can move.
       RETIREMENT: this record goes when an SVG index row exists, because the number is then CHECKED
       rather than argued, and the spelling is then reported rather than reasoned about. */
    index = event_target_handler_attribute_index(local, strlen(local));
    if (index < 0 || !event_target_handler_attribute_on_element(index, eha_is_body_or_frameset(n)))
        return;
    eha_apply(ctx, el, n, index, value, value_len);
}

/* Steps 1-5 for each attribute an element was created with. The element's own attribute list, not §8.1.8.2's
   names: an element carries a handful of attributes and the tables carry over a hundred names. */
static void eha_created(JSContext *ctx, lxb_dom_element_t *el)
{
    lxb_dom_node_t *n = lxb_dom_interface_node(el);
    bool body_or_frameset = eha_is_body_or_frameset(n);
    lxb_dom_attr_t *a;

    for (a = lxb_dom_element_first_attribute(el); a; a = lxb_dom_element_next_attribute(a)) {
        size_t llen = 0, nlen = 0, vlen = 0;
        const lxb_char_t *l, *v;
        int index;

        /* Step 1's namespace half: `dom_attr_ns` answers NULL for the null namespace. */
        if (dom_attr_ns(a, &nlen) != NULL)
            continue;
        l = lxb_dom_attr_local_name(a, &llen);
        if (l == NULL)
            continue;
        index = event_target_handler_attribute_index((const char *)l, llen);
        if (index < 0 || !event_target_handler_attribute_on_element(index, body_or_frameset))
            continue;
        /* An attribute on the element has a string value, so step 4 (a removal) is unreachable from here:
           `<div onclick>` is the empty string, which is a handler. */
        v = lxb_dom_attr_value(a, &vlen);
        eha_apply(ctx, el, n, index, (const char *)v, vlen);
    }
}

void event_handler_attribute_parser_created(lxb_dom_element_t *el)
{
    JSContext *ctx;

    DCHECK(el != NULL, "§13.2.6.1 reported the attributes of no element");
    /* A Document a host parses before its realm exists runs these over the finished tree instead
       (document_parsed_unstepped). */
    ctx = document_realm_of(lxb_dom_interface_node(el));
    if (ctx == NULL) return;
    eha_created(ctx, el);
}

void event_handler_attribute_parsed(JSContext *ctx, lxb_dom_node_t *root)
{
    lxb_dom_node_t *n;

    DCHECK(root != NULL, "§8.1.8.1's parsed walk was given no tree to walk");
    for (n = root; n; n = shadow_root_next_in_shadow_including(ctx, n, root))
        if (n->type == LXB_DOM_NODE_TYPE_ELEMENT) eha_created(ctx, lxb_dom_interface_element(n));
}

void event_handler_attribute_cloned(JSContext *ctx, lxb_dom_node_t *copy)
{
    if (copy->type == LXB_DOM_NODE_TYPE_ELEMENT) eha_created(ctx, lxb_dom_interface_element(copy));
}
