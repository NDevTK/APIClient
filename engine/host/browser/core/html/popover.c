/* HTML §6.12 "The popover attribute": the three HTMLElement methods, the algorithms they run, and the
   per-element and per-Document state those keep.

        partial interface HTMLElement {
          undefined showPopover(optional ShowPopoverOptions options = {});
          undefined hidePopover();
          boolean togglePopover(optional (TogglePopoverOptions or boolean) options = {});
        };
        dictionary ShowPopoverOptions { HTMLElement source; };
        dictionary TogglePopoverOptions : ShowPopoverOptions { boolean force; };

   None of the three has [CEReactions]. The `popover` attribute itself is a reflection row of html_element.c.

   Both algorithms fire events at the page, so both are step machines. Show popover runs in the members' own
   machine. Hide a popover is a machine of its own, called through its function object, because it recurses: it
   runs hide popover stack until, which hides popovers.

   The state lives in own slots under private Symbols, so the heap delta captures it per flow. The order of the
   open popovers is the top layer's (core/css/top_layer.c); the two showing-popover lists are derived from it at
   each read. */

/* Named residual. Not covered: §6.12.1's popover target attributes and the popover commands of §4.10.6 "The
   button element". No click on `<button popovertarget>` or `<button commandfor command="show-popover">` runs
   show or hide. Next diff builds: popover target attribute activation behavior, called from the button's
   activation behavior, with a throwExceptions argument on show popover, and their IDL attributes. Absence shows
   as: a `popovertarget` button whose click fires no `beforetoggle`. */

/* Named residual. Not covered: §6.12.2 "Popover light dismiss". A pointer press outside an open popover hides
   nothing. Next diff builds: light dismiss open popovers and the document's popover pointerdown target, run
   from pointer event dispatch. Absence shows as: an Auto popover still matching `:popover-open` after a click
   elsewhere in the page. */

/* Named residual. Not covered: the two hides that §2.1.4 "DOM trees" runs. The HTML element
   removing steps hide a removed popover, and the attribute change steps hide a showing one whose `popover`
   attribute changes state. Next diff builds: both calls, from element_removing_steps and the attribute change
   steps, and check popover validity's change below, without which the first one is refused. Absence shows as: a
   removed popover still in the top layer, whose next `showPopover()` after it is inserted again does nothing. */
#include <string.h>

#include <lexbor/dom/dom.h>

#include "check.h"
#include "quickjs.h"
#include "quickjs-step.h"
#include "core/agent_state.h"
#include "core/css/css_cascade_pass.h"
#include "core/css/top_layer.h"
#include "core/dom/attr_list.h"
#include "core/dom/document.h"
#include "core/dom/node.h"
#include "core/dom/shadow_root.h"
#include "core/events/event_target.h"
#include "core/html/autofocus.h"
#include "core/html/close_watcher.h"
#include "core/html/enumerated_attribute.h"
#include "core/html/focus.h"
#include "core/html/html_dialog.h"
#include "core/html/html_element.h"
#include "core/html/popover.h"
#include "core/html/toggle_event.h"
#include "core/idl_args.h"
#include "core/realm.h"

/* §6.12's keywords, and its three defaults: a missing attribute is No Popover, an empty one Auto and an unknown
   one Manual. */
static const EnumeratedKeyword POPOVER_KW[] = {
    { "auto", POPOVER_STATE_AUTO }, { "manual", POPOVER_STATE_MANUAL }, { "hint", POPOVER_STATE_HINT },
    { NULL, 0 }
};
const EnumeratedAttribute POPOVER_ATTRIBUTE = {
    POPOVER_KW, POPOVER_STATE_NONE, POPOVER_STATE_AUTO, POPOVER_STATE_MANUAL
};

int popover_attribute_state(const lxb_dom_element_t *el)
{
    return enumerated_attribute_state(el, "popover", POPOVER_ATTRIBUTE.keywords, POPOVER_ATTRIBUTE.missing,
                                      POPOVER_ATTRIBUTE.empty, POPOVER_ATTRIBUTE.invalid);
}

/* §6.12's two state strings. */
static const char POPOVER_OPEN[]   = "open";
static const char POPOVER_CLOSED[] = "closed";

/* The state §6.12 gives an HTML element and a Document, one own slot each. An absent slot is the initial value.

   The previously focused element is not here. §4.11.4 "The dialog element" defines it, one field that dialogs
   and popovers share, and html_dialog.c holds it. */
enum {
    PS_VISIBILITY = 0,   /* present and true is showing */
    PS_TRIGGER,
    PS_HIDING,
    PS_TRACKER,          /* the popover toggle task tracker's old state */
    PS_TRACKER_TASK,     /* and its task, a JSTaskHandle in a BigInt */
    PS_OPENED_MODE,      /* a POPOVER_STATE_*, Auto or Hint */
    PS_CLOSE_WATCHER,
    PS_DOC_SHOWING,      /* the three of a Document */
    PS_DOC_NESTING,
    PS_DOC_HINT_PARENT,
    PS_SLOT_N
};
static const char *const PS_SLOT_NAME[PS_SLOT_N] = {
    "popoverVisibilityState", "popoverTrigger", "popoverHiding", "popoverToggleTaskTracker",
    "popoverToggleTaskTrackerTask", "openedInPopoverMode", "popoverCloseWatcher",
    "documentShowingPopover", "documentHidingPopoverNestingCount",
    "documentHintStackParent"
};
static JSValue g_slot_key[PS_SLOT_N];
static JSAtom  g_slot_atom[PS_SLOT_N];

static int g_id_show = -1, g_id_hide = -1, g_id_toggle = -1;
static int g_toggle_task_stepid = -1;
/* Hide a popover: its step-def id, the runtime's, and the per-realm slot of its function object. */
static int g_hide_stepid = -1;
static JSClassID g_hide_fn_slot = JS_INVALID_CLASS_ID;

/* The slot's value, or JS_UNDEFINED when it is absent. Owned. */
static JSValue ps_get(JSContext *ctx, JSValueConst obj, int slot)
{
    JSValue v;

    DCHECK(slot >= 0 && slot < PS_SLOT_N, "a §6.12 state slot was read by an index this file has no name for");
    DCHECK(g_slot_atom[slot] != JS_ATOM_NULL,
           "a §6.12 state slot was read before popover_declare minted its key");
    if (!JS_IsObject(obj)) return JS_UNDEFINED;
    if (JS_GetOwnSlot(ctx, &v, obj, g_slot_atom[slot]) > 0) return v;
    return JS_UNDEFINED;
}

/* Consumes `v`. Configurable and writable, because every slot is written and deleted again. */
static void ps_set(JSContext *ctx, JSValueConst obj, int slot, JSValue v)
{
    DCHECK(slot >= 0 && slot < PS_SLOT_N, "a §6.12 state slot was written by an index this file has no name for");
    JS_DefinePropertyValue(ctx, (JSValue)obj, g_slot_atom[slot], v,
                           JS_PROP_CONFIGURABLE | JS_PROP_WRITABLE);
}

static void ps_clear(JSContext *ctx, JSValueConst obj, int slot)
{
    JS_DeleteProperty(ctx, (JSValue)obj, g_slot_atom[slot], 0);
}

static bool ps_flag(JSContext *ctx, JSValueConst obj, int slot)
{
    JSValue v = ps_get(ctx, obj, slot);
    bool set = JS_ToBool(ctx, v) != 0;

    JS_FreeValue(ctx, v);
    return set;
}

/* Whether the slot is absent. A separate read, so that a DCHECK's condition holds no owned value. */
static bool ps_is_null(JSContext *ctx, JSValueConst obj, int slot)
{
    JSValue v = ps_get(ctx, obj, slot);
    bool null = JS_IsUndefined(v);

    JS_FreeValue(ctx, v);
    return null;
}

static bool popover_is_showing(JSContext *ctx, JSValueConst el)
{
    return ps_flag(ctx, el, PS_VISIBILITY);
}

static int32_t popover_nesting(JSContext *ctx, JSValueConst doc)
{
    JSValue v = ps_get(ctx, doc, PS_DOC_NESTING);
    int32_t n = 0;

    if (!JS_IsUndefined(v)) JS_ToInt32(ctx, &n, v);
    JS_FreeValue(ctx, v);
    return n;
}

/* The wrapper of the element's node document, which the Document slots hang off. Owned; JS_NULL when there is none. */
static JSValue popover_document_of(JSContext *ctx, JSValueConst el)
{
    lxb_dom_node_t *n = node_of(el);

    if (!n || !n->owner_document) return JS_NULL;
    return node_wrap(ctx, lxb_dom_interface_node(n->owner_document));
}

/* The realm whose active document is the element's node document, or NULL when that document is no realm's
   active one. */
static JSContext *popover_document_realm(JSValueConst el)
{
    lxb_dom_node_t *n = node_of(el);

    if (!n || !n->owner_document) return NULL;
    return document_active_realm_of(lxb_dom_interface_node(n->owner_document));
}

/* §6.12's check popover validity: 1 is true, 0 is false, and -1 is a DOMException live in the context, which
   the caller throws or drops as its throwExceptions says. Runs no page code. */

/* Named residual. Not covered: a showing popover that is disconnected, or whose document is not fully active.
   Step 3 refuses those two only when expectedToBeShowing is false; here they are refused always. Next diff
   builds: that condition, with the hide's realm bound at its step 3, since such a document may have no active
   realm. Absence shows as: `hidePopover()` throwing an InvalidStateError for a popover that is still showing
   after its removal. */
static int popover_check_validity(JSContext *ctx, JSValueConst el, bool expected_showing,
                                  JSValueConst expected_document)
{
    lxb_dom_node_t *n = node_of(el);
    JSContext *docctx;

    DCHECK(n != NULL && n->type == LXB_DOM_NODE_TYPE_ELEMENT,
           "§6.12 check popover validity was given something that is not an element — every caller reaches it "
           "having already brand-checked the receiver as an HTMLElement");
    if (popover_attribute_state(lxb_dom_interface_element(n)) == POPOVER_STATE_NONE) {
        JS_ThrowDOMException(ctx, "NotSupportedError",
                             "the element's popover attribute is in the No Popover state");
        return -1;
    }
    if (popover_is_showing(ctx, el) != expected_showing) return 0;
    /* Step 3. */
    docctx = popover_document_realm(el);
    if (!node_is_connected(n) || docctx == NULL || !document_fully_active(docctx)) {
        JS_ThrowDOMException(ctx, "InvalidStateError",
                             "the popover element is not connected, or its node document is not fully active");
        return -1;
    }
    if (!JS_IsNull(expected_document) && !JS_IsUndefined(expected_document)) {
        JSValue mine = popover_document_of(ctx, el);
        bool same = JS_VALUE_GET_PTR(mine) == JS_VALUE_GET_PTR(expected_document);

        JS_FreeValue(ctx, mine);
        if (!same) {
            JS_ThrowDOMException(ctx, "InvalidStateError",
                                 "the popover element's node document is not the document the algorithm "
                                 "started in — a beforetoggle handler moved it");
            return -1;
        }
    }
    if (html_dialog_is_modal(ctx, el)) {
        JS_ThrowDOMException(ctx, "InvalidStateError",
                             "the element is a `dialog` element whose is modal flag is set");
        return -1;
    }
    /* Step 3's last condition, the fullscreen flag. Only requestFullscreen() would set it. */
    realm_awaits(ctx, "Element.prototype.requestFullscreen",
                 "HTML §6.12 The popover attribute's check popover validity step 3 refuses an element whose "
                 "FULLSCREEN FLAG is set — Fullscreen's `requestFullscreen()` is what sets it, so with that "
                 "member in this build this disjunct must be written and must throw an \"InvalidStateError\"");
    return 1;                                                                                    /* step 4 */
}

/* The element's opened in popover mode, as POPOVER_STATE_AUTO or POPOVER_STATE_HINT, or POPOVER_STATE_NONE for
   null. */
static int popover_opened_mode(JSContext *ctx, JSValueConst el)
{
    JSValue v = ps_get(ctx, el, PS_OPENED_MODE);
    int32_t mode = POPOVER_STATE_NONE;

    if (!JS_IsUndefined(v)) JS_ToInt32(ctx, &mode, v);
    JS_FreeValue(ctx, v);
    DCHECK(mode == POPOVER_STATE_NONE || mode == POPOVER_STATE_AUTO || mode == POPOVER_STATE_HINT,
           "an element's §6.12 OPENED IN POPOVER MODE slot held a state that is neither Auto nor Hint — the "
           "standard's three values are \"auto\", \"hint\" and null, show popover step 15.9 is the only writer "
           "of the first two and hide a popover step 15 the only writer of the third (as the slot's absence)");
    return mode;
}

/* The filter of both showing-popover lists; `opaque` points at the mode. It runs no page code, as
   top_layer_collect requires. */
static bool popover_showing_in_mode(JSContext *ctx, JSValueConst el, void *opaque)
{
    const int *want = opaque;

    DCHECK(want != NULL && (*want == POPOVER_STATE_AUTO || *want == POPOVER_STATE_HINT),
           "§6.12's showing-popover-list filter was asked for a mode that is neither Auto nor Hint — the "
           "standard defines exactly two such lists");
    if (!html_element_is(el)) return false;
    if (popover_opened_mode(ctx, el) != *want) return false;
    return popover_is_showing(ctx, el);
}

/* The document's showing auto or showing hint popover list, by `mode`: a fresh Array in top layer order. Owned. */
static JSValue popover_showing_list(JSContext *ctx, JSValueConst doc, int mode)
{
    return top_layer_collect(ctx, doc, popover_showing_in_mode, &mode);
}

/* The length of a list built here, whose `length` is a plain own property. */
static uint32_t popover_list_len(JSContext *ctx, JSValueConst list)
{
    JSValue lv;
    uint32_t n = 0;

    DCHECK(JS_IsArray(list), "a §6.12 popover list was measured before it was built");
    lv = JS_GetPropertyStr(ctx, list, "length");
    JS_ToUint32(ctx, &n, lv);
    JS_FreeValue(ctx, lv);
    return n;
}

/* The position of `item` in the list, or -1. A null item is in no list. The list is this flow's own copy, so a
   position in it stays valid across a suspension; one in the live top layer would not. */
static int64_t popover_list_index_of(JSContext *ctx, JSValueConst list, uint32_t n, JSValueConst item)
{
    uint32_t i;

    DCHECK(JS_IsArray(list), "a §6.12 popover list was searched before it was built");
    if (JS_IsNull(item) || JS_IsUndefined(item)) return -1;
    for (i = 0; i < n; i++) {
        JSValue m = JS_GetPropertyUint32(ctx, list, i);
        bool same = JS_VALUE_GET_PTR(m) == JS_VALUE_GET_PTR(item);

        JS_FreeValue(ctx, m);
        if (same) return (int64_t)i;
    }
    return -1;
}

/* §6.12's topmost auto or hint popover: the last showing hint popover, else the last showing auto one, else
   JS_NULL. Owned. */
static JSValue popover_topmost_auto_or_hint(JSContext *ctx, JSValueConst doc)
{
    JSValue hints = popover_showing_list(ctx, doc, POPOVER_STATE_HINT);
    JSValue autos, found = JS_NULL;
    uint32_t n = popover_list_len(ctx, hints);

    if (n > 0) found = JS_GetPropertyUint32(ctx, hints, n - 1);                                  /* step 1 */
    JS_FreeValue(ctx, hints);
    if (!JS_IsNull(found)) return found;
    autos = popover_showing_list(ctx, doc, POPOVER_STATE_AUTO);
    n = popover_list_len(ctx, autos);
    if (n > 0) found = JS_GetPropertyUint32(ctx, autos, n - 1);                                  /* step 2 */
    JS_FreeValue(ctx, autos);
    return found;                                                                                /* step 3 */
}

/* Whether `node` is a flat tree descendant of `ancestor` (css-shadow-1 §4.1 "Flattening the DOM into an Element
   Tree"), not inclusive. Under a shadow root or a shadow host the DOM's parent chain is not the flat tree's,
   and the walk crashes there. In release it goes on over the DOM's chain. */

/* Named residual. Not covered: a chain through a shadow tree, which core/dom/flat_tree.h answers. Next diff
   builds: this walk over flat_tree_parent, moved to flat_tree.c, with both callers on it and the two DFAILs
   gone. Absence shows as: a dev run that stops at `showPopover()` inside a web component while another popover
   is open, and at a focus inside a component while a modal dialog is. */
static bool popover_flat_tree_descendant(JSContext *ctx, const lxb_dom_node_t *node,
                                         const lxb_dom_node_t *ancestor)
{
    const lxb_dom_node_t *cur;

    DCHECK(node != NULL && ancestor != NULL,
           "§6.12's flat tree descendant test was given no node or no candidate ancestor — its one caller "
           "walks a list this file built out of live top layer members and holds the subject across no "
           "suspension");
    for (cur = node; cur != NULL && cur->parent != NULL; cur = cur->parent) {
        lxb_dom_node_t *p = cur->parent;

        if (shadow_root_is(p))
            DFAIL("CSS Scoping §4.1 Flattening the DOM into an Element Tree's DESCENDANT relation was asked of "
                  "a node whose parent IS A SHADOW ROOT. §4.1 puts a shadow root's children under the HOST, so "
                  "the node tree's parent chain leaves the tree here and the flat tree does not. Walking on "
                  "would answer an ancestry question with a chain the flat tree has no edge in — a WRONG "
                  "ancestor, not an absent one, and its two callers are both decided by that answer: §6.12 The "
                  "popover attribute's topmost popover ancestor, and HTML §6.3.1 Modal dialogs and inert "
                  "subtrees' exception for the modal dialog's own flat tree descendants. BUILD the flat-tree "
                  "parent (the host, for a shadow root's own children; DOM §4.2.2's assigned slot, for a "
                  "slottable) as one component and ask it here and at core/html/html_element_view.c's CSSOM "
                  "VIEW §7 walk, which is stopped by the same absence");
        if (p->type == LXB_DOM_NODE_TYPE_ELEMENT &&
            shadow_root_of_element(ctx, lxb_dom_interface_element(p)) != NULL)
            DFAIL("CSS Scoping §4.1 Flattening the DOM into an Element Tree's DESCENDANT relation was asked "
                  "over a chain on which an element HOSTS A SHADOW ROOT. §4.1 fills a shadow host with its "
                  "SHADOW tree's children instead of its light ones, so this node is a flat-tree child of the "
                  "`slot` it is assigned to (or of nothing at all) and not of the host. Answering from the "
                  "node tree would make a light child of a shadow host count as nested inside an ancestor the "
                  "flat tree never nests it in — which decides §6.12's topmost popover ancestor one way and "
                  "§6.3.1's inert-subtree exception the other. BUILD the flat-tree parent over DOM §4.2.2's "
                  "assigned slot and slottable and ask it here");
        if (p == ancestor) return true;
    }
    return false;
}

/* The same, exported for §6.3.1 "Modal dialogs and inert subtrees", which html_dialog.c answers. */
bool popover_flat_tree_descendant_of(JSContext *ctx, const lxb_dom_node_t *node, const lxb_dom_node_t *ancestor)
{
    return popover_flat_tree_descendant(ctx, node, ancestor);
}

/* The index of the last item of `list` that `node` is a flat tree descendant of, or -1. */
static int64_t popover_last_flat_ancestor_index(JSContext *ctx, JSValueConst list, uint32_t n,
                                                const lxb_dom_node_t *node)
{
    uint32_t i;

    if (node == NULL) return -1;
    for (i = n; i > 0; i--) {
        JSValue cand = JS_GetPropertyUint32(ctx, list, i - 1);
        bool hit = popover_flat_tree_descendant(ctx, node, node_of(cand));

        JS_FreeValue(ctx, cand);
        if (hit) return (int64_t)(i - 1);
    }
    return -1;
}

/* §6.12's topmost popover ancestor. `source` is an HTML element or JS_NULL; the answer is owned, JS_NULL for
   null.

   The order is combinedPopovers', every auto popover before every hint popover, and not the top layer's. */
static JSValue popover_topmost_ancestor(JSContext *ctx, JSValueConst subject, JSValueConst source,
                                        bool is_popover)
{
    JSValue doc, autos, hints, combined, found;
    uint32_t na, nh, n, i;
    int64_t popover_index, source_index, ancestor_index;

    if (is_popover) {
        /* Step 1. */
        lxb_dom_node_t *sn = node_of(subject);
        int state;

        DCHECK(html_element_is(subject),
               "HTML §6.12 The popover attribute's topmost popover ancestor step 1 asserts that "
               "newPopoverOrTopLayerElement is an HTML element when isPopover is true — show popover step 15.1 "
               "is the caller that passes true, and its receiver has already been brand-checked");
        DCHECK(sn != NULL && sn->type == LXB_DOM_NODE_TYPE_ELEMENT, "a §6.12 popover has no element node");
        state = popover_attribute_state(lxb_dom_interface_element(sn));
        DCHECK(state == POPOVER_STATE_AUTO || state == POPOVER_STATE_HINT,
               "HTML §6.12 The popover attribute's topmost popover ancestor step 1 asserts that "
               "newPopoverOrTopLayerElement's popover attribute is in neither the No Popover state nor the "
               "Manual state — show popover step 15 is the caller, and its own condition is that originalType "
               "is Auto or Hint");
        DCHECK(!popover_is_showing(ctx, subject),
               "HTML §6.12 The popover attribute's topmost popover ancestor step 1 asserts that "
               "newPopoverOrTopLayerElement's popover visibility state is not showing — show popover step 3's "
               "check popover validity has already certified it hidden, and step 20 is what makes it showing");
    } else {
        /* Step 2. The subject is a dialog about to be shown, which need not be a popover. */
        DCHECK(JS_IsNull(source) || JS_IsUndefined(source),
               "HTML §6.12 The popover attribute's topmost popover ancestor step 2 asserts that source is null "
               "when isPopover is false — a non-popover subject has no invoker, so a caller passing one has "
               "confused the two entries");
    }
    doc = popover_document_of(ctx, subject);                                                     /* step 3 */
    DCHECK(!JS_IsNull(doc), "§6.12's topmost popover ancestor was given a node with no node document");
    /* Step 4: the hint list follows the whole auto list. */
    autos = popover_showing_list(ctx, doc, POPOVER_STATE_AUTO);
    hints = popover_showing_list(ctx, doc, POPOVER_STATE_HINT);
    /* Released at its last read: the function has two exits below. */
    JS_FreeValue(ctx, doc);
    na = popover_list_len(ctx, autos);
    nh = popover_list_len(ctx, hints);
    combined = JS_NewArray(ctx);
    CHECK(!JS_IsException(combined), "§6.12's combinedPopovers list could not be allocated");
    for (i = 0; i < na; i++)
        JS_DefinePropertyValueUint32(ctx, combined, i, JS_GetPropertyUint32(ctx, autos, i), JS_PROP_C_W_E);
    for (i = 0; i < nh; i++)
        JS_DefinePropertyValueUint32(ctx, combined, na + i, JS_GetPropertyUint32(ctx, hints, i), JS_PROP_C_W_E);
    JS_FreeValue(ctx, hints);
    JS_FreeValue(ctx, autos);
    n = na + nh;

    popover_index = popover_last_flat_ancestor_index(ctx, combined, n, node_of(subject));        /* step 5 */
    source_index = -1;                                                                           /* step 6 */
    if (!JS_IsNull(source) && !JS_IsUndefined(source))                                            /* step 7 */
        source_index = popover_last_flat_ancestor_index(ctx, combined, n, node_of(source));
    ancestor_index = popover_index > source_index ? popover_index : source_index;                /* step 8 */
    found = ancestor_index < 0 ? JS_NULL                                                          /* step 9 */
                               : JS_GetPropertyUint32(ctx, combined, (uint32_t)ancestor_index);  /* step 10 */
    JS_FreeValue(ctx, combined);
    return found;
}

/* §6.12's queue a popover toggle event task: step 2's task, a call-root flow, since the event runs page code.
   Its arguments are the element, the old state, the new state and the source. */
typedef struct {
    JSStepHdr hdr;
    uint8_t   fphase;
    JSValue   ev;       /* the ToggleEvent, held across the suspension (owned) */
    EventFireCb cb;
} PopoverToggleTask;

#define POPOVER_TOGGLE_STAGES(X) \
    X(PT_ENTER, "HTML §6.12 The popover attribute's queue a popover toggle event task step 2 (the queued " \
                "element task begins: build the ToggleEvent with oldState, newState and source initialized)") \
    X(PT_FIRE,  "HTML §6.12 The popover attribute's queue a popover toggle event task step 2 (fire an event " \
                "named toggle at element using that ToggleEvent, then set the element's popover toggle task " \
                "tracker to null)")
enum { POPOVER_TOGGLE_STAGES(JS_STEP_STAGE_ENUM) };
static const char *const POPOVER_TOGGLE_STEPS[] = { POPOVER_TOGGLE_STAGES(JS_STEP_STAGE_LABEL) NULL };

static int js_popover_toggle_step(JSContext *ctx, void *st, JSValue cb_result, JSValue **out_cb, int *out_argc)
{
    PopoverToggleTask *s = st;
    JSValueConst element = step_arg(&s->hdr, 0);
    int r;

    if (s->hdr.stage == PT_ENTER) {
        const char *old_state, *new_state;
        int k;

        JS_FreeValue(ctx, cb_result);
        cb_result = JS_UNDEFINED;
        /* Every owned field before the first thing that can fail: the failure path runs the visit over them. */
        s->ev = JS_UNDEFINED;
        STEP_CB_FOREACH(s->cb, k) s->cb[k] = JS_UNDEFINED;
        s->fphase = 0;
        old_state = JS_ToCString(ctx, step_arg(&s->hdr, 1));
        new_state = JS_ToCString(ctx, step_arg(&s->hdr, 2));
        if (!old_state || !new_state) {
            JS_FreeCString(ctx, old_state);
            JS_FreeCString(ctx, new_state);
            return JS_STEP_ABRUPT;
        }
        /* The event neither bubbles nor can be canceled. */
        s->ev = toggle_event_new(ctx, "toggle", old_state, new_state, step_arg(&s->hdr, 3),
                                 /*bubbles*/ false, /*cancelable*/ false);
        JS_FreeCString(ctx, old_state);
        JS_FreeCString(ctx, new_state);
        if (JS_IsException(s->ev)) {
            s->ev = JS_UNDEFINED;
            return JS_STEP_ABRUPT;
        }
        STEP_GOTO(s->hdr.stage, PT_FIRE, &s->fphase, NULL);
    }
    DCHECK(s->hdr.stage == PT_FIRE, "the popover toggle task resumed at a stage §6.12 does not have");
    r = event_target_fire_run(ctx, &s->fphase, STEP_CB(s->cb), element, s->ev, JS_UNDEFINED, cb_result,
                              NULL, out_cb, out_argc);
    if (r > 0) return r;
    if (r < 0) return JS_STEP_ABRUPT;
    ps_clear(ctx, element, PS_TRACKER);   /* the end of step 2 */
    return JS_STEP_DONE;
}

static void js_popover_toggle_visit(JSContext *ctx, void *st, JSStepVisit *v)
{
    PopoverToggleTask *s = st;
    int k;

    v->val(ctx, &s->ev);
    STEP_CB_FOREACH(s->cb, k)
        v->val(ctx, &s->cb[k]);
}

static const JSTrampStepDef js_popover_toggle_def = {
    sizeof(PopoverToggleTask), js_popover_toggle_step, NULL, 0,
    .visit = js_popover_toggle_visit,
    .algorithm = "HTML §6.12 The popover attribute's popover toggle event task",
    .steps = POPOVER_TOGGLE_STEPS,
    .host_steps = 1   /* only ever a queued task's callee */
};

static void popover_queue_toggle_task(JSContext *ctx, JSValueConst element, const char *old_state,
                                      const char *new_state, JSValueConst source)
{
    JSValueConst argv[4];
    JSValue fn, ov, nv, pending;
    JSTaskHandle handle;

    /* Step 1. A pending task is taken off its queue and its old state kept, so a show and a hide in one turn
       fire one `toggle` with the state the turn began in. The removal finds nothing when that task is the one
       running now. */
    ov = JS_UNDEFINED;
    if (JS_GetOwnSlot(ctx, &pending, element, g_slot_atom[PS_TRACKER]) > 0) {
        JSValue task;

        DCHECK(JS_IsString(pending), "the popover toggle task tracker's OLD STATE slot held something that is "
                                     "not a string — the only writer is step 3 below, which places one of "
                                     "§6.12's two state strings");
        ov = pending;
        if (JS_GetOwnSlot(ctx, &task, element, g_slot_atom[PS_TRACKER_TASK]) > 0) {
            uint64_t h = 0;

            JS_ToBigUint64(ctx, &h, task);
            JS_FreeValue(ctx, task);
            JS_RemoveQueuedTask(JS_GetRuntime(ctx), (JSTaskHandle)h);
        } else {
            DFAIL("§6.12's popover toggle task tracker held an OLD STATE with no TASK — the two slots are one "
                  "struct and step 3 writes both, so one without the other means a write went missing and the "
                  "superseded `toggle` cannot be taken off its queue");
        }
        ps_clear(ctx, element, PS_TRACKER);
        ps_clear(ctx, element, PS_TRACKER_TASK);
    }
    if (JS_IsUndefined(ov)) {
        ov = JS_NewString(ctx, old_state);
        CHECK(!JS_IsException(ov), "the popover toggle task's old state could not be allocated");
    }
    DCHECK(g_toggle_task_stepid >= 0, "a popover toggle task was queued before popover_declare registered it");
    /* Step 2. A C function runs in the realm that made it, so the callee is made in this one. */
    fn = JS_NewCFunction2(ctx, NULL, "popoverToggle", 4, JS_CFUNC_step, g_toggle_task_stepid);
    CHECK(!JS_IsException(fn), "the popover toggle task's callee could not be allocated");
    nv = JS_NewString(ctx, new_state);
    CHECK(!JS_IsException(nv), "the popover toggle task's new state could not be allocated");
    argv[0] = element;
    argv[1] = ov;
    argv[2] = nv;
    argv[3] = source;
    handle = JS_EnqueueCallTask(ctx, fn, 4, argv, TASK_SOURCE_DOM_MANIPULATION);
    /* Step 3: the tracker's two fields. */
    ps_set(ctx, element, PS_TRACKER, JS_DupValue(ctx, ov));
    ps_set(ctx, element, PS_TRACKER_TASK, JS_NewBigUint64(ctx, (uint64_t)handle));
    JS_FreeValue(ctx, nv);
    JS_FreeValue(ctx, ov);
    JS_FreeValue(ctx, fn);
}

/* §6.12's hide popover stack until, as a cursor its holder embeds: hide a popover step 11, show popover step 15
   and hide popovers until. Each hide is a call, so a frame holds one cursor however deep the hides nest.

   It walks its own copies of the lists, so what the listeners do to the live set does not move the walk, and a
   member that is no longer showing is refused by the hide's own step 1. It yields after each member, since the
   page decides how many there are. */
enum { HPSU_START = 0, HPSU_HIDE, HPSU_CHECK, HPSU_DONE };

typedef struct {
    uint8_t  stage;
    uint8_t  hphase;     /* the hide call's own phase */
    uint32_t i;          /* the member of to_hide or to_check that is next */
    JSValue  to_hide;    /* toHide, already reversed (owned) */
    JSValue  to_remain;  /* toRemain (owned) */
    JSValue  to_check;   /* toCheck, already reversed (owned) */
    PopoverHideCb cb;
} PopoverStackUntilRun;

/* Reset the cursor for a run from step 1. The holder calls it before each run. */
static void popover_stack_until_init(PopoverStackUntilRun *r)
{
    int k;

    r->stage = HPSU_START;
    r->hphase = 0;
    r->i = 0;
    r->to_hide = r->to_remain = r->to_check = JS_UNDEFINED;
    STEP_CB_FOREACH(r->cb, k) r->cb[k] = JS_UNDEFINED;
}

static void popover_stack_until_visit(JSContext *ctx, PopoverStackUntilRun *r, JSStepVisit *v)
{
    int k;

    v->val(ctx, &r->to_hide);
    v->val(ctx, &r->to_remain);
    v->val(ctx, &r->to_check);
    STEP_CB_FOREACH(r->cb, k)
        v->val(ctx, &r->cb[k]);
}

/* The hide that steps 5 and 8 run, with throwExceptions false and a null source. Returns what step_call_run
   returns: above 0 for the caller to return, -1 with an exception live, 0 when the hide has finished. */
static int popover_stack_until_hide(JSContext *ctx, PopoverStackUntilRun *r, JSValueConst popover,
                                    bool focus_previous_element, bool fire_events, JSValue in,
                                    JSValue **out_cb, int *out_argc)
{
    JSValueConst argv[POPOVER_HIDE_ARGC];
    JSValue hide = popover_hide_algorithm(ctx);
    JSValue out = JS_UNDEFINED;
    int rc;

    argv[0] = popover;
    argv[1] = focus_previous_element ? JS_TRUE : JS_FALSE;
    argv[2] = fire_events ? JS_TRUE : JS_FALSE;
    argv[3] = JS_FALSE;   /* throwExceptions */
    argv[4] = JS_NULL;    /* source */
    rc = step_call_run(ctx, &r->hphase, STEP_CB(r->cb), hide, JS_UNDEFINED,
                       POPOVER_HIDE_ARGC, argv, in, &out, out_cb, out_argc);
    JS_FreeValue(ctx, hide);
    if (rc) return rc;
    if (JS_IsException(out)) return -1;
    DCHECK(JS_IsUndefined(out),
           "§6.12's hide a popover answered hide popover stack until with a value — it returns nothing, and "
           "throwExceptions is false at both of steps 5 and 8, so the only completions this call has are "
           "undefined and a throw the engine itself raised");
    JS_FreeValue(ctx, out);
    return 0;
}

/* `endpoint` is an HTML element or JS_NULL, `stack_type` POPOVER_STATE_AUTO or POPOVER_STATE_HINT. Returns
   JS_STEP_CALL or JS_STEP_YIELD for the caller to return, -1 with an exception live, or 0 when finished. `in`
   is consumed. */
static int popover_stack_until_run(JSContext *ctx, PopoverStackUntilRun *r, JSValueConst document,
                                   JSValueConst endpoint, int stack_type, bool focus_previous_element,
                                   bool fire_events, JSValue in, JSValue **out_cb, int *out_argc)
{
    int rc;

    DCHECK(stack_type == POPOVER_STATE_AUTO || stack_type == POPOVER_STATE_HINT,
           "§6.12's hide popover stack until was given a stackType that is neither of the two the standard "
           "declares — it takes \"an Auto or Hint stackType\", and every one of its five callers names one of "
           "those two words");
    DCHECK(JS_IsNull(endpoint) || html_element_is(endpoint),
           "§6.12's hide popover stack until was given an endpoint that is neither an HTML element nor null — "
           "it takes \"an HTML element or null endpoint\", and hide a popover step 11.2 is the caller that "
           "passes the null");

    if (r->stage == HPSU_START) {
        JSValue list;
        uint32_t n, last, i;
        int64_t at;

        JS_FreeValue(ctx, in);
        in = JS_UNDEFINED;
        list = popover_showing_list(ctx, document, stack_type);                                  /* step 1 */
        n = popover_list_len(ctx, list);
        at = popover_list_index_of(ctx, list, n, endpoint);                                      /* step 2 */
        last = at < 0 ? 0 : (uint32_t)at + 1;
        DCHECK(last <= n, "§6.12's hide popover stack until cut its popoverList past its own end");
        /* Step 3. */
        r->to_hide = JS_NewArray(ctx);
        CHECK(!JS_IsException(r->to_hide), "§6.12's hide popover stack until could not allocate toHide");
        for (i = 0; i < n - last; i++)
            JS_DefinePropertyValueUint32(ctx, r->to_hide, i, JS_GetPropertyUint32(ctx, list, n - 1 - i), JS_PROP_C_W_E);
        r->to_remain = JS_NewArray(ctx);                                                         /* step 4 */
        CHECK(!JS_IsException(r->to_remain), "§6.12's hide popover stack until could not allocate toRemain");
        for (i = 0; i < last; i++)
            JS_DefinePropertyValueUint32(ctx, r->to_remain, i, JS_GetPropertyUint32(ctx, list, i), JS_PROP_C_W_E);
        JS_FreeValue(ctx, list);
        r->i = 0;
        r->stage = HPSU_HIDE;
    }

    if (r->stage == HPSU_HIDE) {
        /* Step 5. */
        if (r->i < popover_list_len(ctx, r->to_hide)) {
            JSValue popover = JS_GetPropertyUint32(ctx, r->to_hide, r->i);

            rc = popover_stack_until_hide(ctx, r, popover, focus_previous_element, fire_events, in,
                                          out_cb, out_argc);
            JS_FreeValue(ctx, popover);
            if (rc) return rc;
            r->i++;
            return JS_STEP_YIELD;
        }
        JS_FreeValue(ctx, in);
        in = JS_UNDEFINED;
        JS_FreeValue(ctx, r->to_hide);
        r->to_hide = JS_UNDEFINED;
        {
            /* Steps 6 and 7 read the list again, since a listener may have shown a popover. */
            JSValue fresh = popover_showing_list(ctx, document, stack_type);                     /* step 6 */
            uint32_t n = popover_list_len(ctx, fresh), i;

            r->to_check = JS_NewArray(ctx);                                                      /* step 7 */
            CHECK(!JS_IsException(r->to_check), "§6.12's hide popover stack until could not allocate toCheck");
            for (i = 0; i < n; i++)
                JS_DefinePropertyValueUint32(ctx, r->to_check, i, JS_GetPropertyUint32(ctx, fresh, n - 1 - i),
                                             JS_PROP_C_W_E);
            JS_FreeValue(ctx, fresh);
        }
        r->i = 0;
        r->stage = HPSU_CHECK;
    }

    if (r->stage == HPSU_CHECK) {
        uint32_t n = popover_list_len(ctx, r->to_check);
        uint32_t nr = popover_list_len(ctx, r->to_remain);

        /* Step 8. A skipped member yields too, since each skip searches toRemain. */
        if (r->i < n) {
            JSValue popover = JS_GetPropertyUint32(ctx, r->to_check, r->i);

            /* Asked again on each re-entry, over two lists nothing changes, so it cannot leave a hide it has
               started. */
            if (popover_list_index_of(ctx, r->to_remain, nr, popover) >= 0) {
                JS_FreeValue(ctx, popover);
                JS_FreeValue(ctx, in);
                r->i++;
                return JS_STEP_YIELD;
            }
            /* This phase ignores fireEvents and passes false. */
            rc = popover_stack_until_hide(ctx, r, popover, focus_previous_element, /*fireEvents*/ false, in,
                                          out_cb, out_argc);
            JS_FreeValue(ctx, popover);
            if (rc) return rc;
            r->i++;
            return JS_STEP_YIELD;
        }
        JS_FreeValue(ctx, in);
        JS_FreeValue(ctx, r->to_check);
        JS_FreeValue(ctx, r->to_remain);
        r->to_check = r->to_remain = JS_UNDEFINED;
        r->stage = HPSU_DONE;
        return 0;
    }

    JS_FreeValue(ctx, in);
    DFAIL("§6.12's hide popover stack until was re-entered after it had finished — its cursor is reset by "
          "whoever starts a new run of it, which is what popover_stack_until_init is for, and §6.12 starts a "
          "new one at each of hide a popover steps 11.1, 11.2 and 11.3 and show popover steps 15.3 and 15.4");
    return 0;
}

/* Release what an unfinished run holds. For a holder in heap memory that is freed outside a visit. */
static void popover_stack_until_free(JSContext *ctx, PopoverStackUntilRun *r)
{
    int k;

    JS_FreeValue(ctx, r->to_hide);
    JS_FreeValue(ctx, r->to_remain);
    JS_FreeValue(ctx, r->to_check);
    r->to_hide = r->to_remain = r->to_check = JS_UNDEFINED;
    STEP_CB_FOREACH(r->cb, k) {
        JS_FreeValue(ctx, r->cb[k]);
        r->cb[k] = JS_UNDEFINED;
    }
}

/* §6.12's hide popovers until, over hide popover stack until for the Hint stack and then for the Auto stack.
   The state is on the heap, and its caller names it in its own visit. See popover.h for the contract. */

/* Named residual. Not covered: a hint stack parent that step 2 changes. autoEndpoint is read before step 2 and
   the standard reads it after. The two differ when a `beforetoggle` listener of step 2 hides `endpoint` itself:
   the parent is then null and every auto popover is hidden. Next diff builds: that read between the two stack
   runs. Absence shows as: an auto popover left open under a dialog opened from a hint popover that such a
   listener closed. */
struct PopoverHideUntilRun {
    uint8_t              stage;
    uint8_t              is_hint;       /* endpointIsHint */
    JSValue              document;      /* the Document's wrapper (owned) */
    JSValue              endpoint;      /* an HTML element or JS_NULL (owned) */
    JSValue              auto_endpoint; /* autoEndpoint (owned) */
    PopoverStackUntilRun su;            /* the stack run in progress, step 2's or step 5's */
};

enum { PHU_HINT_STACK = 0, PHU_AUTO_STACK, PHU_DONE };

static void popover_hide_until_elem_visit(JSContext *ctx, void *elem, JSStepVisit *v)
{
    PopoverHideUntilRun *r = elem;

    v->val(ctx, &r->document);
    v->val(ctx, &r->endpoint);
    v->val(ctx, &r->auto_endpoint);
    popover_stack_until_visit(ctx, &r->su, v);
}

void popover_hide_popovers_until_visit(JSContext *ctx, PopoverHideUntilRun **slot, JSStepVisit *v)
{
    /* One array visit: a clone copies the block before it takes the references, a teardown releases them before
       it frees it. */
    v->array(ctx, (void **)slot, sizeof(struct PopoverHideUntilRun), 1, 1, popover_hide_until_elem_visit);
}

void popover_hide_popovers_until_release(JSContext *ctx, PopoverHideUntilRun **slot)
{
    PopoverHideUntilRun *r = *slot;

    if (!r) return;
    JS_FreeValue(ctx, r->document);
    JS_FreeValue(ctx, r->endpoint);
    JS_FreeValue(ctx, r->auto_endpoint);
    popover_stack_until_free(ctx, &r->su);
    js_free(ctx, r);
    *slot = NULL;
}

int popover_hide_popovers_until_run(JSContext *ctx, PopoverHideUntilRun **slot, JSValueConst document,
                                    JSValueConst endpoint, bool focus_previous_element, bool fire_events,
                                    JSValue in, JSValue **out_cb, int *out_argc)
{
    PopoverHideUntilRun *r = *slot;
    int rc;

    if (!r) {
        r = js_mallocz(ctx, sizeof *r);
        CHECK(r != NULL, "popover: OOM allocating HTML §6.12 The popover attribute's hide-popovers-until state");
        *slot = r;
        /* Every owned field before the first thing that can fail: an abandoned run is released through the visit. */
        r->document = r->endpoint = r->auto_endpoint = JS_UNDEFINED;
        popover_stack_until_init(&r->su);
        r->stage = PHU_HINT_STACK;
        DCHECK(JS_IsObject(document),
               "§6.12's hide popovers until was given no Document — the standard types its first argument a "
               "Document, and every caller resolves \"element's node document\" before reaching here");
        DCHECK(JS_IsNull(endpoint) || html_element_is(endpoint),
               "§6.12's hide popovers until was given an endpoint that is neither an HTML element nor null — "
               "it takes \"an HTML element or null endpoint\", and every caller in this build binds it from "
               "TOPMOST POPOVER ANCESTOR, which answers with exactly those two");
        r->document = JS_DupValue(ctx, document);
        r->endpoint = JS_DupValue(ctx, endpoint);
        {
            /* Step 1, before step 2 hides anything. */
            JSValue hints = popover_showing_list(ctx, document, POPOVER_STATE_HINT);

            r->is_hint = popover_list_index_of(ctx, hints, popover_list_len(ctx, hints), endpoint) >= 0;
            JS_FreeValue(ctx, hints);
        }
        /* Steps 3 and 4. An absent slot is null, which hides the whole Auto stack. */
        r->auto_endpoint = JS_DupValue(ctx, endpoint);
        if (r->is_hint) {
            JSValue parent = ps_get(ctx, document, PS_DOC_HINT_PARENT);

            JS_FreeValue(ctx, r->auto_endpoint);
            r->auto_endpoint = JS_IsUndefined(parent) ? JS_NULL : parent;
        }
    }
    if (r->stage == PHU_HINT_STACK) {
        /* Step 2. */
        rc = popover_stack_until_run(ctx, &r->su, r->document, r->endpoint, POPOVER_STATE_HINT,
                                     focus_previous_element, fire_events, in, out_cb, out_argc);
        if (rc) return rc;
        in = JS_UNDEFINED;
        popover_stack_until_init(&r->su);
        r->stage = PHU_AUTO_STACK;
    }
    DCHECK(r->stage == PHU_AUTO_STACK,
           "§6.12's hide popovers until was re-entered after its step 5 had finished — its state is released "
           "by the caller that allocated it, and a caller that runs the algorithm twice allocates two");
    /* Step 5. */
    rc = popover_stack_until_run(ctx, &r->su, r->document, r->auto_endpoint, POPOVER_STATE_AUTO,
                                 focus_previous_element, fire_events, in, out_cb, out_argc);
    if (rc) return rc;
    r->stage = PHU_DONE;
    return 0;
}

JSValue popover_topmost_popover_ancestor(JSContext *ctx, JSValueConst subject, JSValueConst source,
                                         bool is_popover)
{
    return popover_topmost_ancestor(ctx, subject, source, is_popover);
}

bool popover_element_is_showing(JSContext *ctx, JSValueConst el)
{
    return popover_is_showing(ctx, el);
}

bool popover_open_matches(const lxb_dom_node_t *n)
{
    JSValueConst wrap;
    JSContext *realm;

    DCHECK(n != NULL, "HTML §4.16.3's :popover-open was asked of no node");
    if (n->type != LXB_DOM_NODE_TYPE_ELEMENT || n->ns != LXB_NS_HTML) return false;
    if (popover_attribute_state(lxb_dom_interface_element((lxb_dom_node_t *)n)) == POPOVER_STATE_NONE) return false;
    /* The state is a slot on the wrapper, so an element with no wrapper was never shown. */
    wrap = node_wrap_peek(n);
    realm = n->owner_document != NULL ? document_active_realm_of(lxb_dom_interface_node(n->owner_document)) : NULL;
    if (JS_IsUndefined(wrap) || realm == NULL) return false;
    return popover_is_showing(realm, wrap);
}

/* §6.12's hide a popover, as its own step machine. Its arguments are the standard's five in the standard's
   order: element, focusPreviousElement, fireEvents, throwExceptions, source. */

/* Named residual. Not covered: `document` as the expected document at steps 11.4 and 12.2, where null is
   passed. A `beforetoggle` listener that moves the popover into another document does not stop the hide, which
   then edits the new document's top layer. Next diff builds: s->doc at both calls. Absence shows as:
   `hidePopover()` returning normally where the standard throws an InvalidStateError. */

/* Named residual. Not covered: the close watcher of a hide that stops at step 11.5 or 12.3, which the standard
   leaves alone. It destroys the watcher at step 21, once the popover is hidden; here cleanupSteps does it on
   every arm. Next diff builds: that step before the last cleanup. Absence shows as: a popover still showing
   after a refused hide that a close request no longer closes. */

typedef struct {
    JSStepHdr hdr;
    uint8_t   fphase;
    uint8_t   focus_phase;    /* the focusing steps' own phase */
    uint8_t   fire_events;    /* the argument, which step 6 may lower */
    uint8_t   nested_hide;
    uint8_t   nesting_taken;  /* step 7's increment is made and not yet undone */
    uint8_t   auto_contains;
    uint8_t   hint_contains;
    /* which of steps 11.1, 11.2 and 11.3 is next; 3 when all are done */
    uint8_t   stack_call;
    JSValue   doc;            /* step 3's document (owned) */
    JSValue   ev;             /* the ToggleEvent, held across the dispatch (owned) */
    JSValue   prev_focused;   /* previouslyFocusedElement, held across the focusing steps (owned) */
    PopoverStackUntilRun su;
    EventFireCb cb;
} PopoverHideState;

#define POPOVER_HIDE_STAGES(X) \
    X(PH_ENTER, "HTML §6.12 The popover attribute's hide a popover steps 1-10 and step 11's condition — a " \
                "range because every step in it is ONE O(1) engine action: a check popover validity whose four " \
                "steps are an attribute-state lookup and a connectedness walk, a slot read, a slot write, an " \
                "integer increment, or a derived read of a showing-popover list") \
    X(PH_STACK, "HTML §6.12 The popover attribute's hide a popover step 11 (its three HIDE POPOVER STACK UNTIL " \
                "runs, over the hint list, the hint stack parent and the auto list, then step 11.4's third " \
                "check popover validity)") \
    X(PH_FIRE,  "HTML §6.12 The popover attribute's hide a popover step 12 (fire an event named beforetoggle, " \
                "using ToggleEvent, with oldState \"open\", newState \"closed\" and source, at element, then " \
                "its second check popover validity and its top-layer removal request)") \
    X(PH_END,   "HTML §6.12 The popover attribute's hide a popover steps 13-20.1 (the immediate top-layer " \
                "removal, the three state clears, the hint stack parent, the queued toggle task and the " \
                "previously focused element) — one O(1) engine action each") \
    X(PH_FOCUS, "HTML §6.12 The popover attribute's hide a popover step 20.2 (run the §6.6.4 focusing steps " \
                "for the previously focused element) and step 21's cleanupSteps")
enum { POPOVER_HIDE_STAGES(JS_STEP_STAGE_ENUM) };
static const char *const POPOVER_HIDE_STEPS[] = { POPOVER_HIDE_STAGES(JS_STEP_STAGE_LABEL) NULL };

/* Step 8's cleanupSteps, and step 21's destroy. `nesting_taken` makes the second call a no-op: the `fini` runs
   this for a flow that never reached the end.

   The count is lowered on step 3's document, since a listener may have moved the element to another one. */
static void popover_hide_cleanup(JSContext *ctx, PopoverHideState *s)
{
    JSValueConst element;
    JSValue watcher;

    if (!s->nesting_taken) return;
    s->nesting_taken = 0;
    element = step_arg(&s->hdr, 0);
    if (!s->nested_hide) ps_clear(ctx, element, PS_HIDING);                                    /* step 8.1 */
    /* Step 21. */
    watcher = ps_get(ctx, element, PS_CLOSE_WATCHER);
    if (!JS_IsUndefined(watcher)) {
        JSContext *wctx = popover_document_realm(element);

        DCHECK(wctx != NULL,
               "HTML §6.12 The popover attribute's hide a popover step 8.2 must DESTROY the element's popover "
               "close watcher, and the element's node document is no realm's active document — HTML §6.10.2 "
               "Close watcher infrastructure's destroy reaches the manager of the WINDOW the watcher was "
               "established in, which show popover step 15.10 states is \"element's relevant global object\". "
               "Reaching here means a document stopped being active between the establish and this hide, so "
               "the watcher's own window must be carried on the watcher rather than re-derived here");
        close_watcher_destroy(wctx, watcher);
        ps_clear(ctx, element, PS_CLOSE_WATCHER);
    }
    JS_FreeValue(ctx, watcher);
    ps_set(ctx, s->doc, PS_DOC_NESTING, JS_NewInt32(ctx, popover_nesting(ctx, s->doc) - 1));    /* step 8.2 */
}

/* The end of steps 2, 11.5 and 12.3. `validity` is check popover validity's 0 or -1. Both of its exceptions are
   DOMExceptions, so throwExceptions alone decides; without it the exception is dropped. */
static int popover_hide_return(JSContext *ctx, int validity, bool throw_exceptions)
{
    DCHECK(validity == 0 || validity == -1,
           "§6.12's hide a popover reached one of its three not-true arms with a validityResult that IS true — "
           "each of steps 2, 11.5 and 12.3 is guarded by its own \"If validityResult is not true\"");
    if (validity == -1 && throw_exceptions) return JS_STEP_ABRUPT;
    if (validity == -1) JS_FreeValue(ctx, JS_GetException(ctx));
    return JS_STEP_DONE;
}

/* Step 12's condition, where both arms of step 11 arrive. Returns the next stage, or -1 when the event could
   not be made. */
static int popover_hide_stage_after_11(JSContext *ctx, PopoverHideState *s, JSValueConst source)
{
    if (!s->fire_events) return PH_END;
    /* Not cancelable: a page cannot prevent a hide. */
    s->ev = toggle_event_new(ctx, "beforetoggle", POPOVER_OPEN, POPOVER_CLOSED, source,
                             /*bubbles*/ false, /*cancelable*/ false);
    if (JS_IsException(s->ev)) {
        s->ev = JS_UNDEFINED;
        return -1;   /* the `fini` runs cleanupSteps */
    }
    return PH_FIRE;
}

static int js_popover_hide_step(JSContext *ctx, void *st, JSValue cb_result, JSValue **out_cb, int *out_argc)
{
    PopoverHideState *s = st;
    JSValueConst element = step_arg(&s->hdr, 0);
    JSValueConst source  = step_arg(&s->hdr, 4);
    bool focus_previous_element = JS_ToBool(ctx, step_arg(&s->hdr, 1)) != 0;
    bool throw_exceptions       = JS_ToBool(ctx, step_arg(&s->hdr, 3)) != 0;
    int validity, r;

    if (s->hdr.stage == PH_ENTER) {
        int k;

        JS_FreeValue(ctx, cb_result);
        cb_result = JS_UNDEFINED;
        /* Every owned field before the first thing that can fail: the failure path runs the visit over them. */
        s->doc = s->ev = s->prev_focused = JS_UNDEFINED;
        STEP_CB_FOREACH(s->cb, k) s->cb[k] = JS_UNDEFINED;
        popover_stack_until_init(&s->su);
        s->fphase = s->focus_phase = 0;
        s->nested_hide = s->nesting_taken = 0;
        s->auto_contains = s->hint_contains = 0;
        s->stack_call = 0;
        /* Before any argument is read: step_arg answers undefined past the end, which would pass for false. */
        DCHECK(s->hdr.argc == POPOVER_HIDE_ARGC,
               "§6.12's hide a popover was called with an argument count that is not its five — it takes "
               "\"an HTML element element, a boolean focusPreviousElement, a boolean fireEvents, a boolean "
               "throwExceptions\" and a source, and a short call reads the missing ones as false and null");
        DCHECK(html_element_is(element),
               "§6.12's hide a popover was called with something that is not an HTML element — it takes "
               "\"an HTML element element\", and its callers each hand it one they have brand-checked");
        DCHECK(JS_IsNull(source) || html_element_is(source),
               "§6.12's hide a popover was called with a `source` that is neither an HTML element nor null — "
               "every caller in the standard passes null, and show popover step 6's `source` is the only other "
               "value that vocabulary has");
        s->fire_events = JS_ToBool(ctx, step_arg(&s->hdr, 2)) ? 1 : 0;   /* the argument */
        validity = popover_check_validity(ctx, element, /*expectedToBeShowing*/ true, JS_NULL);  /* step 1 */
        if (validity != 1) return popover_hide_return(ctx, validity, throw_exceptions);          /* step 2 */
        s->doc = popover_document_of(ctx, element);                                              /* step 3 */
        DCHECK(!JS_IsNull(s->doc), "§6.12's hide a popover reached step 3 with an element that has no node "
                                   "document — step 1's check popover validity has already refused an element "
                                   "that is not connected");
        s->nested_hide = ps_flag(ctx, element, PS_HIDING) ? 1 : 0;                               /* step 4 */
        ps_set(ctx, element, PS_HIDING, JS_TRUE);                                                /* step 5 */
        if (s->nested_hide) s->fire_events = 0;                                                  /* step 6 */
        ps_set(ctx, s->doc, PS_DOC_NESTING, JS_NewInt32(ctx, popover_nesting(ctx, s->doc) + 1)); /* step 7 */
        s->nesting_taken = 1;                                                                    /* step 8 */
        /* Steps 9 and 10, before step 11 hides anything. */
        {
            JSValue autos = popover_showing_list(ctx, s->doc, POPOVER_STATE_AUTO);
            JSValue hints = popover_showing_list(ctx, s->doc, POPOVER_STATE_HINT);

            s->auto_contains =
                popover_list_index_of(ctx, autos, popover_list_len(ctx, autos), element) >= 0;    /* step 9 */
            s->hint_contains =
                popover_list_index_of(ctx, hints, popover_list_len(ctx, hints), element) >= 0;   /* step 10 */
            JS_FreeValue(ctx, hints);
            JS_FreeValue(ctx, autos);
        }
        /* Step 11's condition, which is false for a Manual popover. */
        if (!ps_is_null(ctx, element, PS_OPENED_MODE)) {
            s->stack_call = 0;
            STEP_GOTO(s->hdr.stage, PH_STACK, &s->fphase, &s->focus_phase, &s->su.hphase, NULL);
        } else {
            int next = popover_hide_stage_after_11(ctx, s, source);

            if (next < 0) return JS_STEP_ABRUPT;
            STEP_GOTO(s->hdr.stage, next, &s->fphase, &s->focus_phase, &s->su.hphase, NULL);
        }
    }

    if (s->hdr.stage == PH_STACK) {
        /* Steps 11.1 to 11.3. The condition of the one in progress is read again on each re-entry. */
        while (s->stack_call < 3) {
            JSValueConst endpoint = JS_NULL;
            bool run = false;
            int type = POPOVER_STATE_HINT;
            int rc;

            if (s->stack_call == 0) {
                /* Step 11.1. */
                run = s->hint_contains != 0;
                endpoint = element;
            } else if (s->stack_call == 1) {
                /* Step 11.2: hiding the hint stack parent hides every hint popover. */
                JSValue parent = ps_get(ctx, s->doc, PS_DOC_HINT_PARENT);

                run = !JS_IsUndefined(parent) && JS_VALUE_GET_PTR(parent) == JS_VALUE_GET_PTR(element);
                JS_FreeValue(ctx, parent);
                endpoint = JS_NULL;
            } else {
                /* Step 11.3. */
                run = s->auto_contains != 0;
                endpoint = element;
                type = POPOVER_STATE_AUTO;
            }
            if (!run) {
                s->stack_call++;
                continue;
            }
            rc = popover_stack_until_run(ctx, &s->su, s->doc, endpoint, type, focus_previous_element,
                                         s->fire_events != 0, cb_result, out_cb, out_argc);
            if (rc > 0) return rc;
            if (rc < 0) return JS_STEP_ABRUPT;
            cb_result = JS_UNDEFINED;
            popover_stack_until_init(&s->su);
            s->stack_call++;
        }
        JS_FreeValue(ctx, cb_result);
        /* Step 11.4. */
        validity = popover_check_validity(ctx, element, /*expectedToBeShowing*/ true, JS_NULL);
        if (validity != 1) {                                                                  /* step 11.5 */
            popover_hide_cleanup(ctx, s);
            return popover_hide_return(ctx, validity, throw_exceptions);
        }
        {
            int next = popover_hide_stage_after_11(ctx, s, source);

            if (next < 0) return JS_STEP_ABRUPT;
            STEP_GOTO(s->hdr.stage, next, &s->fphase, &s->focus_phase, &s->su.hphase, NULL);
        }
    }

    if (s->hdr.stage == PH_FIRE) {
        r = event_target_fire_run(ctx, &s->fphase, STEP_CB(s->cb), element, s->ev, JS_UNDEFINED, cb_result,
                                  NULL, out_cb, out_argc);                                     /* step 12.1 */
        if (r > 0) return r;
        if (r < 0) return JS_STEP_ABRUPT;
        cb_result = JS_UNDEFINED;
        JS_FreeValue(ctx, s->ev);
        s->ev = JS_UNDEFINED;
        /* Step 12.2. */
        validity = popover_check_validity(ctx, element, /*expectedToBeShowing*/ true, JS_NULL);
        if (validity != 1) {                                                                   /* step 12.3 */
            popover_hide_cleanup(ctx, s);
            return popover_hide_return(ctx, validity, throw_exceptions);
        }
        /* Step 12.4. The element stays in the layer until a rendering update processes top layer removals. Step
           12.5 clears the implicit anchor element, the residual at show popover step 22. */
        top_layer_request_removal(ctx, element);
        STEP_GOTO(s->hdr.stage, PH_END, &s->fphase, &s->focus_phase, &s->su.hphase, NULL);
    }

    if (s->hdr.stage == PH_END) {
        bool restore = false;   /* step 20.2's two conditions */

        JS_FreeValue(ctx, cb_result);
        cb_result = JS_UNDEFINED;
        /* Step 13. */
        if (!s->fire_events) top_layer_remove_immediately(ctx, element);
        ps_clear(ctx, element, PS_TRIGGER);                                                      /* step 14 */
        ps_clear(ctx, element, PS_OPENED_MODE);                                                  /* step 15 */
        css_cascade_element_state_written(node_of(element));   /* `:popover-open` */
        ps_clear(ctx, element, PS_VISIBILITY);                                                   /* step 16 */
        /* Step 17. The list is read after step 15, so the last showing hint popover is no longer in it. */
        {
            JSValue parent = ps_get(ctx, s->doc, PS_DOC_HINT_PARENT);
            bool is_parent =
                !JS_IsUndefined(parent) && JS_VALUE_GET_PTR(parent) == JS_VALUE_GET_PTR(element);
            JSValue hints;

            JS_FreeValue(ctx, parent);
            hints = popover_showing_list(ctx, s->doc, POPOVER_STATE_HINT);
            if (is_parent || popover_list_len(ctx, hints) == 0)
                ps_clear(ctx, s->doc, PS_DOC_HINT_PARENT);
            JS_FreeValue(ctx, hints);
        }
        if (s->fire_events)                                                                      /* step 18 */
            popover_queue_toggle_task(ctx, element, POPOVER_OPEN, POPOVER_CLOSED, source);
        s->prev_focused = html_dialog_previously_focused_element(ctx, element);                  /* step 19 */
        if (JS_IsNull(s->prev_focused)) { JS_FreeValue(ctx, s->prev_focused); s->prev_focused = JS_UNDEFINED; }
        /* Step 20. The transition is the stage's last statement, because STEP_GOTO falls through to what
           follows it. */
        if (!JS_IsUndefined(s->prev_focused)) {                                                  /* step 20 */
            JSContext *docctx = popover_document_realm(element);
            JSValue anchor;
            bool inside;

            html_dialog_set_previously_focused_element(ctx, element, JS_NULL);               /* step 20.1 */
            DCHECK(docctx != NULL,
                   "HTML §6.12 The popover attribute's hide a popover step 20.2 reads the document's FOCUSED "
                   "AREA OF THE DOCUMENT, and this element's node document is no realm's active document — "
                   "step 1's check popover validity refuses a document that is not fully active and step 12.2 "
                   "re-runs it after the `beforetoggle` listeners, so reaching here means a third way exists "
                   "for a document to stop being active mid-hide and the realm must be bound at step 3 beside "
                   "`document`");
            /* The anchor is the Document when the viewport is focused, and then no focus is restored. */
            anchor = focus_focused_area_dom_anchor(docctx);
            inside = shadow_root_is_shadow_including_inclusive_ancestor(node_of(element), node_of(anchor));
            JS_FreeValue(ctx, anchor);
            restore = focus_previous_element && inside;
            if (restore) {
                if (!html_element_is(s->prev_focused))
                    DFAIL("HTML §6.12 The popover attribute's hide a popover step 20.2 runs HTML §6.6.4 "
                          "Processing model's FOCUSING STEPS for the element's PREVIOUSLY FOCUSED ELEMENT, and "
                          "this one is not an element. Show popover step 17 binds that value to \"document's "
                          "focused area of the document's DOM anchor\", and §6.6.2 Data model makes the "
                          "viewport's anchor the DOCUMENT — while §6.6.4 declares the focusing steps over \"an "
                          "object new focus target that is either a focusable area, or an element that is not "
                          "a focusable area, or a navigable\", which a Document is none of. BUILD §6.6.4 step "
                          "1's \"if new focus target is not a focusable area, then set new focus target to the "
                          "result of getting the focusable area for new focus target\" as a door on "
                          "core/html/focus.c beside focus_element_run, and route this call through it");
            }
        }
        if (!restore) {
            JS_FreeValue(ctx, s->prev_focused);
            s->prev_focused = JS_UNDEFINED;
            popover_hide_cleanup(ctx, s);                                                        /* steps 21 and 22 */
            return JS_STEP_DONE;
        }
        STEP_GOTO(s->hdr.stage, PH_FOCUS, &s->fphase, &s->focus_phase, &s->su.hphase, NULL);
    }

    DCHECK(s->hdr.stage == PH_FOCUS, "§6.12's hide a popover resumed at a stage this algorithm does not have");
    {
        JSContext *docctx = popover_document_realm(element);

        DCHECK(docctx != NULL, "§6.12's hide a popover resumed into step 20.2 for an element whose node "
                               "document stopped being any realm's active document across the request");
        r = focus_element_run(docctx, s->prev_focused, &s->focus_phase, STEP_CB(s->cb), cb_result,
                              out_cb, out_argc);                                              /* step 20.2 */
        if (r) return r;
    }
    JS_FreeValue(ctx, s->prev_focused);
    s->prev_focused = JS_UNDEFINED;
    popover_hide_cleanup(ctx, s);                                                                /* steps 21 and 22 */
    return JS_STEP_DONE;
}

static void js_popover_hide_visit(JSContext *ctx, void *st, JSStepVisit *v)
{
    PopoverHideState *s = st;
    int k;

    v->val(ctx, &s->doc);
    v->val(ctx, &s->ev);
    v->val(ctx, &s->prev_focused);
    popover_stack_until_visit(ctx, &s->su, v);
    STEP_CB_FOREACH(s->cb, k)
        v->val(ctx, &s->cb[k]);
}

/* cleanupSteps for a flow abandoned inside a listener. A nesting count left raised would refuse every later
   show in the document. */
static JSValue js_popover_hide_fini(JSContext *ctx, void *st, bool take_result)
{
    PopoverHideState *s = st;

    (void)take_result;
    popover_hide_cleanup(ctx, s);
    return JS_UNDEFINED;
}

static const JSTrampStepDef js_popover_hide_def = {
    sizeof(PopoverHideState), js_popover_hide_step, js_popover_hide_fini, 0,
    .visit = js_popover_hide_visit,
    .algorithm = "HTML §6.12 The popover attribute's hide a popover",
    .steps = POPOVER_HIDE_STEPS
};

JSValue popover_hide_algorithm(JSContext *ctx)
{
    DCHECK(g_hide_fn_slot != JS_INVALID_CLASS_ID,
           "§6.12's hide a popover was asked for before popover_declare declared its per-realm slot");
    return realm_value_get(ctx, g_hide_fn_slot);   /* Owned. */
}

enum { M_SHOW = 0, M_HIDE, M_TOGGLE };

/* The algorithm this call runs. */
enum { PA_NONE = 0, PA_SHOW, PA_HIDE };

/* What the member returns once its algorithm has returned, whichever way: togglePopover's step 8, and undefined
   for the other two. */
static JSValue popover_member_result(JSContext *ctx, int magic, JSValueConst el)
{
    return magic == M_TOGGLE ? JS_NewBool(ctx, popover_is_showing(ctx, el)) : JS_UNDEFINED;
}

#define POPOVER_STAGES(X) \
    X(PO_ENTER,      "HTML §6.12 The popover attribute: the invoked member's own steps (showPopover step 1, " \
                     "togglePopover steps 1-4 and their pick of an algorithm) and then, for show popover, its " \
                     "steps 1-8 — a range because every step in it is ONE O(1) engine action: a slot read, a " \
                     "slot write, or a check popover validity whose four steps are an attribute-state lookup " \
                     "and a connectedness walk") \
    X(PO_SHOW_FIRE,  "HTML §6.12 The popover attribute's show popover step 9 (fire an event named " \
                     "beforetoggle, using ToggleEvent, cancelable, with oldState \"closed\", newState " \
                     "\"open\" and source, at element)") \
    X(PO_SHOW_FOCUS, "HTML §6.12 The popover attribute's show popover step 23 (run the popover focusing " \
                     "steps given element)") \
    X(PO_SHOW_STACK, "HTML §6.12 The popover attribute's show popover steps 15.3 and 15.4 (run HIDE POPOVER " \
                     "STACK UNTIL for the Hint stack and, when effectiveType is Auto, for the Auto stack) and " \
                     "then steps 15.5 through 15.10") \
    X(PO_HIDE_CALL,  "HTML §6.12 The popover attribute's hidePopover() step 1 and togglePopover() step 5 (run " \
                     "the hide popover algorithm given this, true, true, true, and null)")
enum { IDL_STEP_STAGE_BASE(POPOVER_STAGES) POPOVER_STAGES(JS_STEP_STAGE_ENUM) };
static const char *const POPOVER_STEPS[] = { POPOVER_STAGES(JS_STEP_STAGE_LABEL) NULL };

typedef struct {
    uint8_t which;
    uint8_t fphase;           /* the fire's own phase, and the hide call's */
    uint8_t ua_phase;         /* the allow focus steps' fork phase */
    uint8_t focus_phase;      /* the focusing steps' own phase */
    uint8_t showing_taken;    /* showing popover is raised and not yet lowered */
    uint8_t original_type;
    uint8_t effective_type;   /* effectiveType, which step 15.2 may lower to Hint */
    uint8_t should_restore;
    /* which of steps 15.3 and 15.4 is next; 2 when both are done */
    uint8_t stack_call;
    JSValue el;               /* the receiver (owned) */
    JSValue doc;              /* its node document at entry (owned) */
    JSValue source;           /* the option, or null (owned) */
    JSValue ev;               /* the `beforetoggle` event (owned) */
    JSValue control;          /* the popover focusing steps' control (owned) */
    JSValue ancestor;         /* step 15.1's ancestor, read again at step 19 (owned) */
    JSValue originally_focused;  /* step 17's originallyFocusedElement, read again at step 24 (owned) */
    PopoverStackUntilRun su;
    /* The dialog focusing steps, while the popover focusing steps' step 2 is inside them, else NULL. Nothing
       else records that. */
    DialogFocusingRun *dfocus;
    /* Sized for the widest of this machine's three requests, the hide call. */
    PopoverHideCb cb;
} PopoverState;

static void popover_visit(JSContext *ctx, void *st, JSStepVisit *v)
{
    PopoverState *s = st;
    int k;

    v->val(ctx, &s->el);
    v->val(ctx, &s->doc);
    v->val(ctx, &s->source);
    v->val(ctx, &s->ev);
    v->val(ctx, &s->control);
    v->val(ctx, &s->ancestor);
    v->val(ctx, &s->originally_focused);
    popover_stack_until_visit(ctx, &s->su, v);
    html_dialog_focusing_visit(ctx, &s->dfocus, v);
    STEP_CB_FOREACH(s->cb, k)
        v->val(ctx, &s->cb[k]);
}

/* Step 8's cleanupShowingSteps. A second call is a no-op. */
static void popover_cleanup_showing(JSContext *ctx, PopoverState *s)
{
    if (!s->showing_taken) return;
    s->showing_taken = 0;
    ps_clear(ctx, s->doc, PS_DOC_SHOWING);
}

/* Show popover steps 16 to 22, where both arms of step 15 arrive. No page code runs. */
static void popover_show_tail(JSContext *ctx, PopoverState *s)
{
    JSContext *docctx = popover_document_realm(s->el);

    html_dialog_set_previously_focused_element(ctx, s->el, JS_NULL);                              /* step 16 */
    /* Read here, before step 23 moves the focus. The anchor is the Document when the viewport is focused. */
    DCHECK(docctx != NULL,
           "HTML §6.12 The popover attribute's show popover step 17 reads the document's FOCUSED AREA OF THE "
           "DOCUMENT and this element's node document is no realm's active document — step 3's check popover "
           "validity refuses a document that is not fully active and step 10 re-runs it after the "
           "`beforetoggle` listeners, so reaching here means a third way exists for a document to stop being "
           "active mid-show and the realm must be bound at step 1 beside `document`");
    s->originally_focused = focus_focused_area_dom_anchor(docctx);                                /* step 17 */
    top_layer_add(ctx, s->el);                                                                    /* step 18 */
    /* Step 19. `ancestor` is bound only inside step 15. */
    if (s->effective_type == POPOVER_STATE_HINT && !JS_IsNull(s->ancestor) &&
        !JS_IsUndefined(s->ancestor) && popover_opened_mode(ctx, s->ancestor) == POPOVER_STATE_AUTO)
        ps_set(ctx, s->doc, PS_DOC_HINT_PARENT, JS_DupValue(ctx, s->ancestor));
    css_cascade_element_state_written(node_of(s->el));   /* `:popover-open` */
    ps_set(ctx, s->el, PS_VISIBILITY, JS_TRUE);                                                   /* step 20 */
    if (!JS_IsNull(s->source)) ps_set(ctx, s->el, PS_TRIGGER, JS_DupValue(ctx, s->source));
    else                       ps_clear(ctx, s->el, PS_TRIGGER);                                  /* step 21 */
    /* Step 22 sets the implicit anchor element. */

    /* Named residual. Not covered: css-anchor-position-1's implicit anchor element, which nothing here reads.
       Next diff builds: that element's state with the anchor() functions, in the component that owns them, and
       this write with it. Absence shows as: a popover placed by `anchor()` or `position-area` that does not sit
       at the button that opened it. */
}

/* §6.12's popover focusing steps. Returns JS_STEP_FORK or JS_STEP_CALL for the caller to return, or 0 when
   finished. Step 1 forks, since transient activation is unknown, and steps 2 and 6 run the page's focus
   listeners. */
static int popover_focusing_steps(JSContext *ctx, PopoverState *s, JSStepHdr *hdr, JSValue in,
                                  JSValue **out_cb, int *out_argc)
{
    JSContext *docctx = popover_document_realm(s->el);
    lxb_dom_node_t *n = node_of(s->el);
    bool allow = false;
    int r;

    DCHECK(docctx != NULL, "§6.12's popover focusing steps were reached for an element whose node document has "
                           "no active realm — show popover step 3's check popover validity has already refused "
                           "a document that is not fully active");
    /* Already inside step 2, whose request `in` answers. Asked first, because the block below releases `in`. */
    if (s->dfocus != NULL) {
        r = html_dialog_focusing_run(ctx, hdr, &s->dfocus, s->el, in, out_cb, out_argc);
        if (r) return r;
        html_dialog_focusing_release(ctx, &s->dfocus);
        return 0;
    }
    if (JS_IsUndefined(s->control)) {
        /* Steps 1 to 5 take no completion. */
        JS_FreeValue(ctx, in);
        in = JS_UNDEFINED;
        /* Step 1. */
        r = focus_allow_focus_steps_run(docctx, hdr, &s->ua_phase, &allow);
        if (r) return r;
        if (!allow) return 0;
        /* Step 2: a `<dialog popover>`. */
        if (html_dialog_is_dialog(n)) {
            r = html_dialog_focusing_run(ctx, hdr, &s->dfocus, s->el, JS_UNDEFINED, out_cb, out_argc);
            if (r) return r;
            html_dialog_focusing_release(ctx, &s->dfocus);
            return 0;
        }
        /* Step 3. */
        if (dom_attr_get_ns(lxb_dom_interface_element(n), NULL, "autofocus") != NULL) {
            s->control = JS_DupValue(ctx, s->el);
        } else {
            /* Step 4, the autofocus delegate: null when no descendant has the `autofocus` attribute. The rest
               of the search is not built. */
            lxb_dom_node_t *d = node_next_in(n, n);

            while (d) {
                if (d->type == LXB_DOM_NODE_TYPE_ELEMENT &&
                    dom_attr_get_ns(lxb_dom_interface_element(d), NULL, "autofocus") != NULL)
                    DFAIL("HTML §6.12 The popover attribute's popover focusing steps step 4 asks for the "
                          "AUTOFOCUS DELEGATE (HTML §6.6.4 Processing model) of a popover that has a "
                          "descendant carrying the `autofocus` content attribute, and core/html/focus.c "
                          "exports no such door: its delegate_search runs §6.6.4's autofocus pass and its "
                          "plain descendant pass together at each level, while the autofocus delegate is the "
                          "autofocus pass of the OUTERMOST level alone. Export it from focus.c — the level's "
                          "two passes are already separate there — and call it here");
                d = node_next_in(d, n);
            }
            return 0;                                                                          /* step 5 */
        }
    }
    DCHECK(!JS_IsUndefined(s->control), "§6.12's popover focusing steps reached step 6 with no control — "
                                        "step 5 returns for a null one, and both of step 3 and step 4's arms "
                                        "either set one or return through it");
    /* Step 6. */
    r = focus_element_run(docctx, s->control, &s->focus_phase, STEP_CB(s->cb), in, out_cb, out_argc);
    if (r) return r;
    /* Steps 7 to 10, in the control's document and not the subject's. */
    autofocus_focusing_steps_tail(popover_document_realm(s->control));
    return 0;
}

static int popover_body(JSContext *ctx, JSStepHdr *hdr, void *state, int argc, JSValueConst *argv,
                        JSValue cb_result, JSValue *presult, JSValue **out_cb, int *out_argc)
{
    PopoverState *s = state;
    int magic = idl_step_magic(hdr);
    int r, validity;

    if (hdr->stage == PO_ENTER) {
        JSValueConst opts = argc > 0 ? argv[0] : JS_UNDEFINED;
        bool force_given = false, force = false;
        int k;

        JS_FreeValue(ctx, cb_result);
        cb_result = JS_UNDEFINED;
        /* Every owned field before the first thing that can fail: the failure path runs the visit over them. */
        s->el = s->doc = s->source = s->ev = s->control = JS_UNDEFINED;
        s->ancestor = s->originally_focused = JS_UNDEFINED;
        STEP_CB_FOREACH(s->cb, k) s->cb[k] = JS_UNDEFINED;
        popover_stack_until_init(&s->su);
        s->dfocus = NULL;
        s->which = PA_NONE;
        s->fphase = s->ua_phase = s->focus_phase = 0;
        s->showing_taken = 0;
        s->original_type = s->effective_type = POPOVER_STATE_NONE;
        s->should_restore = 0;
        s->stack_call = 0;
        /* Web IDL §3.7.7 "Operations": the receiver's brand. */
        if (!html_element_is(hdr->this_val)) {
            JS_ThrowTypeError(ctx, "showPopover/hidePopover/togglePopover was called on something that is not "
                                   "an HTMLElement");
            return JS_STEP_ABRUPT;
        }
        s->el = JS_DupValue(ctx, hdr->this_val);
        s->doc = popover_document_of(ctx, s->el);
        DCHECK(!JS_IsNull(s->doc), "a §6.12 member ran on an element with no node document — every element "
                                   "lexbor builds is created in one");
        /* The members' own steps. hidePopover takes no options. */
        if (magic != M_HIDE) {
            /* IDL_BOOL_OR_DICT hands over a boolean or the built dictionary. */
            if (magic == M_TOGGLE && JS_IsBool(opts)) {
                force_given = true;                                                  /* toggle step 2 */
                force = JS_ToBool(ctx, opts) != 0;
                opts = JS_UNDEFINED;
            } else if (magic == M_TOGGLE) {
                JSValue f = idl_dict_get(ctx, opts, "force");                        /* toggle step 3 */

                /* Step 3 asks whether the member exists, so an absent `force` leaves `force` null and a hidden
                   popover is shown. */
                if (!JS_IsUndefined(f)) {
                    DCHECK(JS_IsBool(f), "TogglePopoverOptions.force arrived as something that is not a "
                                         "boolean — the member is declared IDL_BOOLEAN_NO_DEFAULT, whose "
                                         "conversion for a PRESENT member is Web IDL §3.2.3 boolean exactly "
                                         "as IDL_BOOLEAN's is, and an ABSENT one it leaves undefined for the "
                                         "`exists` test above");
                    force_given = true;
                    force = JS_ToBool(ctx, f) != 0;
                }
                JS_FreeValue(ctx, f);
            }
            s->source = idl_dict_get(ctx, opts, "source");         /* show step 1 / toggle step 4 */
            if (JS_IsUndefined(s->source)) s->source = JS_NULL;
            DCHECK(JS_IsNull(s->source) || html_element_is(s->source),
                   "ShowPopoverOptions.source arrived as something that is not an HTMLElement — the member is "
                   "declared IDL_INTERFACE with this file's own class and narrowing, and §3.2.15's brand check "
                   "is what refuses anything else");
        } else {
            s->source = JS_NULL;
        }
        /* Which algorithm the member runs. */
        if (magic == M_SHOW) {
            s->which = PA_SHOW;
        } else if (magic == M_HIDE) {
            s->which = PA_HIDE;
        } else if (popover_is_showing(ctx, s->el) && (!force_given || !force)) {
            s->which = PA_HIDE;                                                      /* toggle step 5 */
        } else if (!force_given || force) {
            s->which = PA_SHOW;                                                      /* toggle step 6 */
        } else {
            /* Toggle step 7, which is run for what it throws. */
            validity = popover_check_validity(ctx, s->el, popover_is_showing(ctx, s->el), JS_NULL);
            if (validity < 0) return JS_STEP_ABRUPT;
            *presult = popover_member_result(ctx, magic, s->el);                     /* toggle step 8 */
            return JS_STEP_DONE;
        }

        if (s->which == PA_SHOW) {
            /* Show popover, with throwExceptions true, as both members pass it. */
            if (ps_flag(ctx, s->doc, PS_DOC_SHOWING) || popover_nesting(ctx, s->doc) != 0) {   /* step 2 */
                JS_ThrowDOMException(ctx, "InvalidStateError",
                                     "showPopover() was called during the show or hide of another popover");
                return JS_STEP_ABRUPT;
            }
            validity = popover_check_validity(ctx, s->el, /*expectedToBeShowing*/ false, JS_NULL);  /* step 3 */
            if (validity < 0) return JS_STEP_ABRUPT;                                            /* step 4 */
            if (validity == 0) { *presult = popover_member_result(ctx, magic, s->el); return JS_STEP_DONE; }
            DCHECK(ps_is_null(ctx, s->el, PS_TRIGGER),
                   "HTML §6.12 The popover attribute's show popover step 5 asserts that the element's POPOVER "
                   "TRIGGER is null — hide a popover step 14 is the only thing that clears it and show popover "
                   "step 21 the only thing that sets it, so a non-null trigger on an element step 3 has just "
                   "certified hidden means those two writes have gone out of step");              /* step 5 */
            /* In the top layer, in css-position-4 §3.3's sense, leaves out an element whose removal is pending.
               A hide and a show in one task arrive here with such an element. */
            DCHECK(!top_layer_is_in(ctx, s->el),
                   "HTML §6.12 The popover attribute's show popover step 6 asserts that the element is not in "
                   "the document's TOP LAYER — CSS Positioned Layout Level 4 §3.3 Top Layer Manipulation's "
                   "term, which is CONTAINED AND NOT PENDING REMOVAL. Step 3's check popover validity has "
                   "just certified this element hidden, so a live membership means show popover step 18 added "
                   "it to the layer for a show that no hide ever undid — not a pending removal, which this "
                   "term admits and which an immediate re-show inside one task legitimately leaves behind");
                                                                                                  /* step 6 */
            ps_set(ctx, s->doc, PS_DOC_SHOWING, JS_TRUE);                                        /* step 7 */
            s->showing_taken = 1;                                                                /* step 8 */
            s->ev = toggle_event_new(ctx, "beforetoggle", POPOVER_CLOSED, POPOVER_OPEN, s->source,
                                     /*bubbles*/ false, /*cancelable*/ true);
            if (JS_IsException(s->ev)) {
                s->ev = JS_UNDEFINED;
                popover_cleanup_showing(ctx, s);
                return JS_STEP_ABRUPT;
            }
            STEP_GOTO(hdr->stage, PO_SHOW_FIRE, &s->fphase, &s->ua_phase, &s->focus_phase,
                      &s->su.hphase, NULL);
        } else {
            /* Hide a popover, at PO_HIDE_CALL. Its source is null, also for togglePopover with a `source` option. */
            STEP_GOTO(hdr->stage, PO_HIDE_CALL, &s->fphase, &s->ua_phase, &s->focus_phase,
                      &s->su.hphase, NULL);
        }
    }

    if (hdr->stage == PO_HIDE_CALL) {
        JSValueConst hide_argv[POPOVER_HIDE_ARGC];
        JSValue hide = popover_hide_algorithm(ctx);
        JSValue ignored = JS_UNDEFINED;

        hide_argv[0] = s->el;
        hide_argv[1] = JS_TRUE;
        hide_argv[2] = JS_TRUE;
        hide_argv[3] = JS_TRUE;    /* throwExceptions */
        hide_argv[4] = JS_NULL;
        r = step_call_run(ctx, &s->fphase, STEP_CB(s->cb), hide, JS_UNDEFINED,
                          POPOVER_HIDE_ARGC, hide_argv, cb_result, &ignored, out_cb, out_argc);
        JS_FreeValue(ctx, hide);
        if (r) return r;
        /* An exception does not arrive here: an abrupt call result ends this machine and throws from the member. */
        DCHECK(JS_IsUndefined(ignored),
               "§6.12's hide a popover answered with a value — it returns nothing, and this call site is the "
               "only thing that reads its completion");
        JS_FreeValue(ctx, ignored);
        *presult = popover_member_result(ctx, magic, s->el);
        return JS_STEP_DONE;                                                      /* togglePopover step 8 */
    }

    if (hdr->stage == PO_SHOW_FIRE) {
        bool not_canceled = true;

        /* Step 9. A listener that cancels the event stops the show. */
        r = event_target_fire_run(ctx, &s->fphase, STEP_CB(s->cb), s->el, s->ev, JS_UNDEFINED, cb_result,
                                  &not_canceled, out_cb, out_argc);
        if (r > 0) return r;
        if (r < 0) return JS_STEP_ABRUPT;
        cb_result = JS_UNDEFINED;
        JS_FreeValue(ctx, s->ev);
        s->ev = JS_UNDEFINED;
        if (!not_canceled) {
            popover_cleanup_showing(ctx, s);
            *presult = popover_member_result(ctx, magic, s->el);
            return JS_STEP_DONE;
        }
        /* Step 10, now with the document, which catches a listener that moved the element to another one. */
        validity = popover_check_validity(ctx, s->el, /*expectedToBeShowing*/ false, s->doc);
        if (validity != 1) {                                                                     /* step 11 */
            popover_cleanup_showing(ctx, s);
            if (validity < 0) return JS_STEP_ABRUPT;
            *presult = popover_member_result(ctx, magic, s->el);
            return JS_STEP_DONE;
        }
        s->should_restore = 0;                                                                    /* step 12 */
        s->original_type =
            (uint8_t)popover_attribute_state(lxb_dom_interface_element(node_of(s->el)));          /* step 13 */
        s->effective_type = s->original_type;                                                     /* step 14 */
        /* Step 15, which a Manual popover skips. */
        if (s->original_type == POPOVER_STATE_AUTO || s->original_type == POPOVER_STATE_HINT) {
            s->ancestor = popover_topmost_ancestor(ctx, s->el, s->source, true);               /* step 15.1 */
            /* Step 15.2: an Auto popover inside a Hint one is shown as a Hint. */
            if (!JS_IsNull(s->ancestor) && popover_opened_mode(ctx, s->ancestor) == POPOVER_STATE_HINT &&
                s->effective_type == POPOVER_STATE_AUTO)
                s->effective_type = POPOVER_STATE_HINT;
            s->stack_call = 0;
            STEP_GOTO(hdr->stage, PO_SHOW_STACK, &s->fphase, &s->ua_phase, &s->focus_phase,
                      &s->su.hphase, NULL);
        } else {
            DCHECK(s->original_type == POPOVER_STATE_MANUAL,
                   "HTML §6.12 The popover attribute's show popover reached step 16 with a `popover` attribute "
                   "that is in neither the Auto, the Hint nor the Manual state — step 3's check popover "
                   "validity has already refused the No Popover state, and §6.12's table names no fourth");
            popover_show_tail(ctx, s);                                                       /* steps 16-22 */
            STEP_GOTO(hdr->stage, PO_SHOW_FOCUS, &s->fphase, &s->ua_phase, &s->focus_phase,
                      &s->su.hphase, NULL);
        }
    }

    if (hdr->stage == PO_SHOW_STACK) {
        /* Steps 15.3 and 15.4. shouldRestoreFocus is still false, so these hides restore no focus. The
           condition of the one in progress is read again on each re-entry. */
        while (s->stack_call < 2) {
            int type = s->stack_call == 0 ? POPOVER_STATE_HINT : POPOVER_STATE_AUTO;
            int rc;

            if (s->stack_call == 1 && s->effective_type != POPOVER_STATE_AUTO) {          /* step 15.4's if */
                s->stack_call++;
                continue;
            }
            rc = popover_stack_until_run(ctx, &s->su, s->doc, s->ancestor, type,
                                         /*focusPreviousElement*/ s->should_restore != 0,
                                         /*fireEvents*/ true, cb_result, out_cb, out_argc);
            if (rc > 0) return rc;
            if (rc < 0) return JS_STEP_ABRUPT;
            cb_result = JS_UNDEFINED;
            popover_stack_until_init(&s->su);
            s->stack_call++;
        }
        JS_FreeValue(ctx, cb_result);
        /* Step 15.5. */
        if (popover_attribute_state(lxb_dom_interface_element(node_of(s->el))) != s->original_type) {
            popover_cleanup_showing(ctx, s);                                               /* step 15.5.1 */
            /* Step 15.5.2. */
            JS_ThrowDOMException(ctx, "InvalidStateError",
                                 "a beforetoggle handler changed the element's popover attribute while "
                                 "showPopover() was hiding the popover stack");
            return JS_STEP_ABRUPT;
        }
        /* Step 15.6. */
        validity = popover_check_validity(ctx, s->el, /*expectedToBeShowing*/ false, s->doc);
        if (validity != 1) {                                                                 /* step 15.7 */
            popover_cleanup_showing(ctx, s);                                               /* step 15.7.1 */
            if (validity < 0) return JS_STEP_ABRUPT;                                       /* step 15.7.2 */
            *presult = popover_member_result(ctx, magic, s->el);
            return JS_STEP_DONE;                                                           /* step 15.7.3 */
        }
        /* Step 15.8: only the first popover of a stack gives the focus back. */
        {
            JSValue topmost = popover_topmost_auto_or_hint(ctx, s->doc);

            if (JS_IsNull(topmost)) s->should_restore = 1;
            JS_FreeValue(ctx, topmost);
        }
        /* Step 15.9. This write is what puts the element in a showing-popover list. */
        if (s->effective_type == POPOVER_STATE_AUTO) {
            JSValue autos = popover_showing_list(ctx, s->doc, POPOVER_STATE_AUTO);

            DCHECK(popover_list_index_of(ctx, autos, popover_list_len(ctx, autos), s->el) < 0,
                   "HTML §6.12 The popover attribute's show popover step 15.9's Auto list asserts that the "
                   "document's SHOWING AUTO POPOVER LIST does not contain the element — that list filters on "
                   "an OPENED IN POPOVER MODE this very step is the only writer of, so an element already in "
                   "it means a show completed without its matching hide clearing the mode at hide a popover "
                   "step 15");
            JS_FreeValue(ctx, autos);
            ps_set(ctx, s->el, PS_OPENED_MODE, JS_NewInt32(ctx, POPOVER_STATE_AUTO));
        } else {
            JSValue hints;

            DCHECK(s->effective_type == POPOVER_STATE_HINT,
                   "HTML §6.12 The popover attribute's show popover step 15.9's otherwise-list asserts that "
                   "effectiveType is Hint — step 14 binds it to originalType, which step 15's own condition "
                   "has already narrowed to Auto or Hint, and step 15.2 only ever moves it toward Hint");
            hints = popover_showing_list(ctx, s->doc, POPOVER_STATE_HINT);
            DCHECK(popover_list_index_of(ctx, hints, popover_list_len(ctx, hints), s->el) < 0,
                   "HTML §6.12 The popover attribute's show popover step 15.9's otherwise-list asserts that "
                   "the document's SHOWING HINT POPOVER LIST does not contain the element — see the Auto "
                   "list's twin above for why that can only mean a mode outlived its hide");
            JS_FreeValue(ctx, hints);
            ps_set(ctx, s->el, PS_OPENED_MODE, JS_NewInt32(ctx, POPOVER_STATE_HINT));
        }
        /* Step 15.10. close_watcher.c states the kind's three actions. */
        {
            JSContext *wctx = popover_document_realm(s->el);

            DCHECK(wctx != NULL,
                   "HTML §6.12 The popover attribute's show popover step 15.10 establishes a close watcher "
                   "given \"element's relevant global object\", and this element's node document is no realm's "
                   "active document — step 15.6's check popover validity has just certified it fully active");
            ps_set(ctx, s->el, PS_CLOSE_WATCHER,
                   close_watcher_establish(wctx, CLOSE_WATCHER_KIND_POPOVER, s->el));
        }
        popover_show_tail(ctx, s);                                                           /* steps 16-22 */
        STEP_GOTO(hdr->stage, PO_SHOW_FOCUS, &s->fphase, &s->ua_phase, &s->focus_phase, &s->su.hphase, NULL);
    }

    DCHECK(hdr->stage == PO_SHOW_FOCUS, "a §6.12 member resumed into a stage this algorithm does not have — "
                                        "its four are the entry, the hide a popover call, and show popover's "
                                        "two requests");
    r = popover_focusing_steps(ctx, s, hdr, cb_result, out_cb, out_argc);                         /* step 23 */
    if (r) return r;
    /* Step 24. The attribute is read again, since the focus listeners may have changed it. */
    if (s->should_restore &&
        popover_attribute_state(lxb_dom_interface_element(node_of(s->el))) != POPOVER_STATE_NONE) {
        DCHECK(!JS_IsUndefined(s->originally_focused),
               "HTML §6.12 The popover attribute's show popover step 24 stores originallyFocusedElement, and "
               "step 17 never bound one — shouldRestoreFocus is raised only at step 15.8, which every path "
               "reaches before step 17's read, so an unbound value here means the two steps came apart");
        html_dialog_set_previously_focused_element(ctx, s->el, s->originally_focused);
    }
    popover_cleanup_showing(ctx, s);                                                              /* step 25 */
    popover_queue_toggle_task(ctx, s->el, POPOVER_CLOSED, POPOVER_OPEN, s->source);               /* step 26 */
    *presult = popover_member_result(ctx, magic, s->el);
    return JS_STEP_DONE;
}

/* cleanupShowingSteps for a flow abandoned inside a listener. The document would refuse every later show if
   showing popover stayed raised. */
static void popover_release(JSContext *ctx, void *state)
{
    PopoverState *s = state;

    if (JS_IsUndefined(s->doc) || JS_IsNull(s->doc)) return;
    popover_cleanup_showing(ctx, s);
}

static const IdlStepDecl POPOVER_DECL = {
    popover_body, sizeof(PopoverState), popover_visit, popover_release,
    "HTML §6.12 The popover attribute's showPopover(), hidePopover() and togglePopover()", POPOVER_STEPS
};

/* The two dictionaries. Web IDL §3.2.17 "Dictionary types" reads an inherited dictionary's members before the
   derived one's, so `source` comes before `force` and `force` is at level 1. Neither has a default, and `force`
   is IDL_BOOLEAN_NO_DEFAULT so that an absent one stays absent. */
static bool popover_source_is_html_element(JSValueConst v) { return html_element_is(v); }

/* Not const: the class id exists only from declare time. The narrowing says HTMLElement, where the class says Node. */
static IdlDictMember SHOW_POPOVER_OPTIONS[] = {
    { "source", IDL_INTERFACE, false, NULL, 0, NULL, IDL_DEFAULT_NONE, NULL, .iface = 0,
      .iface_narrow = popover_source_is_html_element }
};
static IdlDictMember TOGGLE_POPOVER_OPTIONS[] = {
    { "source", IDL_INTERFACE, false, NULL, 0, NULL, IDL_DEFAULT_NONE, NULL, .iface = 0,
      .iface_narrow = popover_source_is_html_element },
    { "force", IDL_BOOLEAN_NO_DEFAULT, false, NULL, 1, NULL, IDL_DEFAULT_NONE, NULL, .iface = 0,
      .iface_narrow = NULL }
};

void popover_declare(JSContext *ctx)
{
    static const IdlArgType SHOW_ARGS[]   = { IDL_DICT };
    static const IdlArgType TOGGLE_ARGS[] = { IDL_BOOL_OR_DICT };
    int i;

    DCHECK(g_id_show < 0, "popover_declare ran twice — the slot keys and the three members' pool ids are the "
                          "AGENT's");
    for (i = 0; i < PS_SLOT_N; i++) {
        g_slot_key[i] = JS_NewPrivateSymbol(ctx, PS_SLOT_NAME[i]);
        CHECK(!JS_IsException(g_slot_key[i]), "a §6.12 popover state slot key allocation failed");
        g_slot_atom[i] = JS_ValueToAtom(ctx, g_slot_key[i]);
        CHECK(g_slot_atom[i] != JS_ATOM_NULL, "a §6.12 popover state slot key could not be interned");
    }
    /* css-position-4 §3's top layer, declared here for its dialog users too. */
    top_layer_declare(ctx);
    /* The two machines, registered here and not at first use, which would be inside a flow. */
    g_hide_stepid = JS_RegisterStepDef(JS_GetRuntime(ctx), &js_popover_hide_def);
    g_toggle_task_stepid = JS_RegisterStepDef(JS_GetRuntime(ctx), &js_popover_toggle_def);
    CHECK(g_hide_stepid >= 0 && g_toggle_task_stepid >= 0,
          "§6.12's hide and toggle task machines could not be registered with this runtime");
    g_hide_fn_slot = realm_value_declare(ctx, "HTML §6.12 hide a popover (spec prose)");
    /* The slot belongs to the `element` row of core/agent_state.h: element_free is the release that reaches
       this file. */
    agent_state_realm_slot("element", &g_hide_fn_slot,
                           "HTML §6.12's per-realm hide-a-popover function slot");
    SHOW_POPOVER_OPTIONS[0].iface = node_class_id();
    TOGGLE_POPOVER_OPTIONS[0].iface = node_class_id();

    g_id_show = idl_method_id_step(ctx, SHOW_ARGS, 1, SHOW_POPOVER_OPTIONS, 1, &POPOVER_DECL, M_SHOW);
    idl_optional_from(0);
    g_id_hide = idl_method_id_step(ctx, NULL, 0, NULL, 0, &POPOVER_DECL, M_HIDE);
    g_id_toggle = idl_method_id_step(ctx, TOGGLE_ARGS, 1, TOGGLE_POPOVER_OPTIONS, 2, &POPOVER_DECL, M_TOGGLE);
    idl_optional_from(0);
}

void popover_install(JSContext *ctx, JSValueConst html_proto)
{
    DCHECK(g_id_show >= 0, "§6.12's members were installed on a realm's prototype before popover_declare "
                           "declared them");
    DCHECK(JS_IsObject(html_proto), "§6.12's members were installed with no HTMLElement.prototype");
    /* idl_install_method, because each member has a declaration: its `length` is derived from that. */
    idl_install_method(ctx, html_proto, "showPopover", g_id_show);
    idl_install_method(ctx, html_proto, "hidePopover", g_id_hide);
    idl_install_method(ctx, html_proto, "togglePopover", g_id_toggle);
    /* Hide a popover's function object. It is on no prototype, so a page that replaces `hidePopover` does not
       change what the algorithms call. Each realm has its own, since a C function runs in the realm that made it. */
    {
        JSValue fn = JS_NewCFunction2(ctx, NULL, "popoverHide", POPOVER_HIDE_ARGC, JS_CFUNC_step, g_hide_stepid);

        CHECK(JS_IsFunction(ctx, fn), "§6.12's hide a popover could not be minted for this realm");
        realm_value_set(ctx, g_hide_fn_slot, fn);
    }
}

void popover_free(JSRuntime *rt)
{
    int i;

    top_layer_free(rt);
    /* The keys are the agent's. */
    for (i = 0; i < PS_SLOT_N; i++) {
        JS_FreeAtomRT(rt, g_slot_atom[i]);
        g_slot_atom[i] = JS_ATOM_NULL;
        JS_FreeValueRT(rt, g_slot_key[i]);
        g_slot_key[i] = JS_UNDEFINED;
    }
    g_id_show = g_id_hide = g_id_toggle = -1;
    g_toggle_task_stepid = -1;
    g_hide_stepid = -1;
    /* g_hide_fn_slot is reset by element_free, through agent_state_undo. */
    agent_state_reached("element");
}
