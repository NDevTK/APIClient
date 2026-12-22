/* HTML §4.11.4 "The dialog element": the members of HTMLDialogElement, the element's state, and the algorithms the
   section names. Also §3.1.1's open dialogs list and §6.3.1's blocked by a modal dialog.

   A dialog's close watcher follows its `open` attribute and no member establishes one. The attribute change steps
   and the insertion steps run the dialog setup steps, which set it; the attribute change steps and the removing
   steps run the cleanup steps, which destroy it. So markup's `<dialog open>` has one without a call, and the
   algorithms that need one assert it.

   The state is per flow: each field is a slot on the element's or the Document's wrapper, written as a property. */

/* Named residual. Not covered: §4.11.5 "Dialog light dismiss". Next diff builds: light dismiss open dialogs
   over the open dialogs list, with the Document's dialog pointerdown target, called from
   core/input/mouse_event_manager.c's pointer events. Absence shows as: a click outside an open `<dialog
   closedby=any>` leaving it open. */

#include <string.h>

#include <lexbor/dom/dom.h>

#include "check.h"
#include "quickjs.h"
#include "quickjs-step.h"
#include "core/css/css_cascade_pass.h"   /* is modal is a cascade input through `:modal` */
#include "core/css/top_layer.h"
#include "core/dom/attr_list.h"
#include "core/dom/document.h"
#include "core/dom/element.h"
#include "core/dom/node.h"
#include "core/dom/shadow_root.h"
#include "core/events/event.h"
#include "core/events/event_target.h"
#include "core/html/close_watcher.h"
#include "core/html/enumerated_attribute.h"
#include "core/html/autofocus.h"
#include "core/html/focus.h"
#include "core/layout/layout_job.h"
#include "core/html/html_dialog.h"
#include "core/dom/flat_tree.h"
#include "core/html/html_element.h"
#include "core/html/popover.h"
#include "core/html/toggle_event.h"
#include "core/idl_args.h"
#include "core/realm.h"
#include "solver/dom_cow.h"

/* The two states the toggle events name. */
static const char DIALOG_STATE_OPEN[]   = "open";
static const char DIALOG_STATE_CLOSED[] = "closed";

/* The state, one slot each under a private symbol. An absent slot is the initial value the standard gives the
   field. */
enum {
    DS_RETURN_VALUE = 0,     /* "" at creation */
    DS_TRACKER,              /* the dialog toggle task tracker's old state */
    DS_TRACKER_TASK,         /* and its task, a JSTaskHandle in a BigInt; both or neither */
    DS_IS_MODAL,             /* initially false */
    DS_CLOSE_WATCHER,        /* initially null */
    DS_REQ_CLOSE_RETURN,     /* request close return value, initially null */
    DS_REQ_CLOSE_SOURCE,     /* request close source element, initially null */
    DS_ENABLE_CW_REQ_CLOSE,  /* enable close watcher for request close, initially false */
    /* Every HTML element has this one, and §6.12 "The popover attribute" writes it too. */
    DS_PREV_FOCUSED,
    /* A Document's open dialogs list (§3.1.1), an Array on its wrapper. */
    DS_DOC_OPEN_DIALOGS,
    DS_SLOT_N
};
static const char *const DS_SLOT_NAME[DS_SLOT_N] = {
    "dialogReturnValue", "dialogToggleTaskTracker", "dialogToggleTaskTrackerTask",
    "dialogIsModal", "dialogCloseWatcher", "dialogRequestCloseReturnValue",
    "dialogRequestCloseSourceElement", "dialogEnableCloseWatcherForRequestClose",
    "elementPreviouslyFocusedElement", "documentOpenDialogsList"
};
static JSValue g_slot_key[DS_SLOT_N];
static JSAtom  g_slot_atom[DS_SLOT_N];

static int     g_toggle_stepid = -1;
static int     g_id_return_value = -1;
static int     g_id_closed_by = -1;
static int     g_id_close = -1;
static int     g_id_request_close = -1;
static int     g_id_show = -1;
static int     g_id_show_modal = -1;

/* The slot's value, owned; JS_UNDEFINED for its initial value. */
static JSValue ds_get(JSContext *ctx, JSValueConst obj, int slot)
{
    JSValue v;

    DCHECK(slot >= 0 && slot < DS_SLOT_N, "a §4.11.4 state slot was read by an index this file has no name for");
    DCHECK(g_slot_atom[slot] != JS_ATOM_NULL,
           "a §4.11.4 state slot was read before html_dialog_declare minted its key");
    if (!JS_IsObject(obj)) return JS_UNDEFINED;
    if (JS_GetOwnSlot(ctx, &v, obj, g_slot_atom[slot]) > 0) return v;
    return JS_UNDEFINED;
}

/* Consumes `v`. Writable, since every slot is written again. */
static void ds_set(JSContext *ctx, JSValueConst obj, int slot, JSValue v)
{
    DCHECK(slot >= 0 && slot < DS_SLOT_N, "a §4.11.4 state slot was written by an index this file has no name for");
    JS_DefinePropertyValue(ctx, (JSValue)obj, g_slot_atom[slot], v,
                           JS_PROP_CONFIGURABLE | JS_PROP_WRITABLE);
}

/* Back to the initial value. */
static void ds_clear(JSContext *ctx, JSValueConst obj, int slot)
{
    JS_DeleteProperty(ctx, (JSValue)obj, g_slot_atom[slot], 0);
}

static bool ds_flag(JSContext *ctx, JSValueConst obj, int slot)
{
    JSValue v = ds_get(ctx, obj, slot);
    bool set = JS_ToBool(ctx, v) != 0;

    JS_FreeValue(ctx, v);
    return set;
}

/* Whether a slot whose initial value is null still has it. */
static bool ds_is_null(JSContext *ctx, JSValueConst obj, int slot)
{
    JSValue v = ds_get(ctx, obj, slot);
    bool null = JS_IsUndefined(v);

    JS_FreeValue(ctx, v);
    return null;
}

/* The slot's value, owned, with null as JS_NULL. */
static JSValue ds_get_or_null(JSContext *ctx, JSValueConst obj, int slot)
{
    JSValue v = ds_get(ctx, obj, slot);

    if (JS_IsUndefined(v)) return JS_NULL;
    return v;
}

bool html_dialog_is_dialog(const lxb_dom_node_t *n)
{
    size_t len = 0;
    const lxb_char_t *t;

    if (!n || n->type != LXB_DOM_NODE_TYPE_ELEMENT || n->ns != LXB_NS_HTML) return false;
    t = lxb_dom_element_local_name(lxb_dom_interface_element((lxb_dom_node_t *)n), &len);
    return t && len == 6 && memcmp(t, "dialog", 6) == 0;
}

static lxb_dom_element_t *dialog_elem_of(JSValueConst v)
{
    lxb_dom_node_t *n = node_of(v);

    return html_dialog_is_dialog(n) ? lxb_dom_interface_element(n) : NULL;
}

static bool dialog_has_open(lxb_dom_element_t *el)
{
    return el != NULL && dom_attr_get_ns(el, NULL, "open") != NULL;
}

/* ---- the returnValue IDL attribute --------------------------------------------------------------------------- */

static JSValue js_dialog_get_return_value(JSContext *ctx, JSValueConst this_val, int magic)
{
    JSValue v;

    (void)magic;
    /* The receiver is the page's, since an accessor can be called on anything. */
    if (!dialog_elem_of(this_val))
        return JS_ThrowTypeError(ctx, "HTMLDialogElement.returnValue read on something that is not a <dialog> "
                                      "element");
    v = ds_get(ctx, this_val, DS_RETURN_VALUE);
    if (JS_IsUndefined(v)) return JS_NewString(ctx, "");
    DCHECK(JS_IsString(v), "the dialog return-value slot held something that is not a string — every write to "
                           "it goes through the DOMString setter or §4.11.4 step 9, and both place a string");
    return v;
}

static void dialog_set_return_value(JSContext *ctx, JSValueConst dialog, JSValueConst v)
{
    DCHECK(JS_IsString(v), "the dialog return value was set to something that is not a string — the IDL types "
                           "it DOMString and §4.11.4 step 9 only reaches here with a non-null string result");
    ds_set(ctx, dialog, DS_RETURN_VALUE, JS_DupValue(ctx, v));
}

static JSValue js_dialog_set_return_value(JSContext *ctx, JSValueConst this_val, JSValueConst val, int magic)
{
    (void)magic;
    if (!dialog_elem_of(this_val))
        return JS_ThrowTypeError(ctx, "HTMLDialogElement.returnValue set on something that is not a <dialog> "
                                      "element");
    dialog_set_return_value(ctx, this_val, val);
    return JS_UNDEFINED;
}

/* ---- the `closedby` attribute and the computed closed-by state ---- */

/* The Auto state is the missing and the invalid value default, and has no keyword. */
enum {
    DIALOG_CLOSEDBY_AUTO = 0,
    DIALOG_CLOSEDBY_ANY,
    DIALOG_CLOSEDBY_CLOSE_REQUEST,
    DIALOG_CLOSEDBY_NONE
};
static const EnumeratedKeyword DIALOG_CLOSEDBY_KW[] = {
    { "any",          DIALOG_CLOSEDBY_ANY },
    { "closerequest", DIALOG_CLOSEDBY_CLOSE_REQUEST },
    { "none",         DIALOG_CLOSEDBY_NONE },
    { NULL, 0 }
};

/* Retrieve a dialog's computed closed-by state. Never Auto. */
static int dialog_computed_closed_by_state(JSContext *ctx, JSValueConst dialog)
{
    lxb_dom_element_t *el = dialog_elem_of(dialog);
    int state;

    DCHECK(el != NULL, "§4.11.4's computed closed-by state was asked of something that is not a <dialog> "
                       "element — both of its callers brand-check the receiver first, and every caller added "
                       "later owes the same");
    state = enumerated_attribute_state(el, "closedby", DIALOG_CLOSEDBY_KW,
                                       DIALOG_CLOSEDBY_AUTO,   /* missing value default */
                                       DIALOG_CLOSEDBY_AUTO,   /* none declared: §2.3.3 step 4 runs */
                                       DIALOG_CLOSEDBY_AUTO);  /* invalid value default */
    if (state == DIALOG_CLOSEDBY_AUTO) {                                                          /* step 1 */
        if (ds_flag(ctx, dialog, DS_IS_MODAL)) return DIALOG_CLOSEDBY_CLOSE_REQUEST;              /* step 1.1 */
        return DIALOG_CLOSEDBY_NONE;                                                              /* step 1.2 */
    }
    return state;                                                                                 /* step 2 */
}

/* The keyword of the computed state, which always has one. */
static JSValue js_dialog_get_closed_by(JSContext *ctx, JSValueConst this_val, int magic)
{
    lxb_dom_element_t *el;
    int state;

    (void)magic;
    if (!(el = dialog_elem_of(this_val)))
        return JS_ThrowTypeError(ctx, "HTMLDialogElement.closedBy read on something that is not a <dialog> "
                                      "element");
    state = dialog_computed_closed_by_state(ctx, this_val);
    DCHECK(state != DIALOG_CLOSEDBY_AUTO,
           "§4.11.4's computed closed-by state answered Auto — its step 1 exists precisely to replace Auto "
           "with Close Request or None, so an Auto here means that step stopped running");
    DCHECK(enumerated_attribute_state_has_keyword(DIALOG_CLOSEDBY_KW, state),
           "§4.11.4's computed closed-by state answered a state with no canonical keyword — the getter must "
           "return one, and §2.3.3 has no keyword to give for a state no row of the table names");
    return JS_NewString(ctx, enumerated_attribute_canonical_keyword(DIALOG_CLOSEDBY_KW, state));
}

/* `[ReflectSetter]`. The value goes over as a JSValue, which keeps the provenance of an unknown string. */
static JSValue js_dialog_set_closed_by(JSContext *ctx, JSValueConst this_val, JSValueConst val, int magic)
{
    (void)magic;
    if (!dialog_elem_of(this_val))
        return JS_ThrowTypeError(ctx, "HTMLDialogElement.closedBy set on something that is not a <dialog> "
                                      "element");
    element_attr_set_value(ctx, this_val, "closedby", val);
    return JS_UNDEFINED;
}

/* ---- the state, for the files that read it ---- */

/* The element's node document, as its wrapper. Owned. */
static JSValue dialog_document_of(JSContext *ctx, JSValueConst el)
{
    lxb_dom_node_t *n = node_of(el);

    if (!n || !n->owner_document) return JS_NULL;
    return node_wrap(ctx, lxb_dom_interface_node(n->owner_document));
}

/* The realm whose active document is the element's node document, or NULL. A Document with no such realm is not
   fully active. */
static JSContext *dialog_document_realm(JSValueConst el)
{
    lxb_dom_node_t *n = node_of(el);

    if (!n || !n->owner_document) return NULL;
    return document_active_realm_of(lxb_dom_interface_node(n->owner_document));
}

bool html_dialog_is_modal(JSContext *ctx, JSValueConst el)
{
    if (!dialog_elem_of(el)) return false;
    return ds_flag(ctx, el, DS_IS_MODAL);
}

JSValue html_dialog_previously_focused_element(JSContext *ctx, JSValueConst el)
{
    return ds_get_or_null(ctx, el, DS_PREV_FOCUSED);
}

void html_dialog_set_previously_focused_element(JSContext *ctx, JSValueConst el, JSValueConst v)
{
    DCHECK(JS_IsNull(v) || node_of(v) != NULL,
           "§4.11.4's PREVIOUSLY FOCUSED ELEMENT was set to something that is neither null nor a node — the "
           "standard types it \"null or an element\", and both of its writers bind it either to null or to the "
           "focused area's DOM anchor");
    if (JS_IsNull(v)) ds_clear(ctx, el, DS_PREV_FOCUSED);
    else              ds_set(ctx, el, DS_PREV_FOCUSED, JS_DupValue(ctx, v));
}

JSValue html_dialog_request_close_return_value(JSContext *ctx, JSValueConst dialog)
{
    return ds_get_or_null(ctx, dialog, DS_REQ_CLOSE_RETURN);
}

JSValue html_dialog_request_close_source_element(JSContext *ctx, JSValueConst dialog)
{
    return ds_get_or_null(ctx, dialog, DS_REQ_CLOSE_SOURCE);
}

bool html_dialog_close_watcher_enabled(JSContext *ctx, JSValueConst dialog)
{
    lxb_dom_element_t *el = dialog_elem_of(dialog);

    DCHECK(el != NULL,
           "§6.10.2's GET ENABLED STATE for the DIALOG kind was asked of something that is not a `dialog` "
           "element — the only establisher of that kind passes the dialog as the watcher's subject, and "
           "close_watcher.c reads that same subject back");
    /* requestClose() raises the first for the length of its request, so a dialog whose state is None still
       answers it. */
    if (ds_flag(ctx, dialog, DS_ENABLE_CW_REQ_CLOSE)) return true;
    return dialog_computed_closed_by_state(ctx, dialog) != DIALOG_CLOSEDBY_NONE;
}

/* ---- HTML §6.3.1 "Modal dialogs and inert subtrees" ---- */

/* A Document is blocked by the topmost dialog of its top layer. Derived from the layer at each question and
   stored nowhere.

   Named residual. Not covered: Chromium's narrower reading, where only a dialog that is modal and whose removal
   from the top layer is not pending blocks (Document::ActiveModalDialog, 159.0.8154.112). Next diff builds:
   both conditions in the predicate below. Absence shows as: close() not giving the focus back, and `focus()` on
   anything outside doing nothing until the next rendering update; and a `<dialog popover>` shown by
   showPopover() making the rest of the page inert. Chrome 159.0.8154.112 moves the focus in all three. */
static bool dialog_topmost_dialog_pred(JSContext *ctx, JSValueConst el, void *opaque)
{
    (void)ctx;
    (void)opaque;
    return html_dialog_is_dialog(node_of(el));
}

JSValue html_dialog_blocked_by_modal_dialog(JSContext *ctx, JSValueConst document)
{
    DCHECK(JS_IsObject(document), "§6.3.1's BLOCKED BY A MODAL DIALOG was asked of something that is not a "
                                  "Document — the predicate is stated over one, and its callers resolve a "
                                  "node's owner document before asking");
    return top_layer_topmost(ctx, document, dialog_topmost_dialog_pred, NULL);
}

bool html_dialog_node_is_blocked_by_modal_dialog(JSContext *ctx, const lxb_dom_node_t *n)
{
    JSValue doc, subject;
    lxb_dom_node_t *sn;
    bool blocked;

    if (!n || !n->owner_document) return false;
    doc = node_wrap(ctx, lxb_dom_interface_node(n->owner_document));
    subject = html_dialog_blocked_by_modal_dialog(ctx, doc);
    JS_FreeValue(ctx, doc);
    if (JS_IsNull(subject)) return false;
    sn = node_of(subject);
    JS_FreeValue(ctx, subject);
    DCHECK(sn != NULL, "§6.3.1's topmost `dialog` in a top layer has no element node — the set holds element "
                       "wrappers and nothing else puts a value in it");
    /* A node that is not connected is never blocked. */
    if (!node_is_connected((lxb_dom_node_t *)n)) return false;
    if (n == sn) return false;
    blocked = !flat_tree_is_descendant(n, sn);
    return blocked;
}

/* ---- the open dialogs list ---- */

/* The Document's list, owned. JS_UNDEFINED when it has none and `create` is false: the empty list. */
static JSValue dialog_open_dialogs_list(JSContext *ctx, JSValueConst doc, bool create)
{
    JSValue list = ds_get(ctx, doc, DS_DOC_OPEN_DIALOGS);

    if (!JS_IsUndefined(list)) {
        DCHECK(JS_IsArray(list), "a Document's OPEN DIALOGS LIST is not an array — the one site that mints it "
                                 "makes an Array and nothing else writes that slot");
        return list;
    }
    if (!create) return JS_UNDEFINED;
    list = JS_NewArray(ctx);
    CHECK(!JS_IsException(list), "a Document's HTML §3.1.1 open dialogs list could not be allocated");
    ds_set(ctx, doc, DS_DOC_OPEN_DIALOGS, JS_DupValue(ctx, list));
    return list;
}

static uint32_t dialog_list_len(JSContext *ctx, JSValueConst list)
{
    JSValue v;
    uint32_t n = 0;

    if (JS_IsUndefined(list)) return 0;
    v = JS_GetPropertyStr(ctx, list, "length");
    JS_ToUint32(ctx, &n, v);
    JS_FreeValue(ctx, v);
    return n;
}

/* By identity, since a node has one wrapper. -1 when absent. */
static int64_t dialog_list_index_of(JSContext *ctx, JSValueConst list, JSValueConst el)
{
    uint32_t n = dialog_list_len(ctx, list), i;

    for (i = 0; i < n; i++) {
        JSValue m = JS_GetPropertyUint32(ctx, list, i);
        bool same = JS_VALUE_GET_PTR(m) == JS_VALUE_GET_PTR(el);

        JS_FreeValue(ctx, m);
        if (same) return (int64_t)i;
    }
    return -1;
}

/* Not through Array.prototype.splice, which a page can replace. */
static void dialog_list_remove_at(JSContext *ctx, JSValueConst list, uint32_t at)
{
    uint32_t n = dialog_list_len(ctx, list), i;

    DCHECK(at < n, "an open dialogs list removal names an index past the list's end");
    for (i = at; i + 1 < n; i++)
        JS_DefinePropertyValueUint32(ctx, list, i, JS_GetPropertyUint32(ctx, list, i + 1), JS_PROP_C_W_E);
    CHECK(JS_SetPropertyStr(ctx, list, "length", JS_NewUint32(ctx, n - 1)) >= 0,
          "a Document's open dialogs list could not be shortened");
}

/* ---- the close watcher and the three hooks that keep it ---- */

/* Set the dialog close watcher. */
static void dialog_set_close_watcher(JSContext *ctx, JSValueConst dialog)
{
    JSContext *wctx = dialog_document_realm(dialog);

    DCHECK(ds_is_null(ctx, dialog, DS_CLOSE_WATCHER),
           "§4.11.4's set the dialog close watcher step 1 asserts the dialog's close watcher is null, and this "
           "one already has one — its only caller is the dialog setup steps, which the attribute change steps "
           "reach only when the `open` attribute went from absent to present, and the cleanup steps clear the "
           "field on the mirror transition. A watcher here means one of those two edges was missed and the "
           "manager is holding a watcher nothing will ever destroy");
    /* Step 2. A Document with no realm is not fully active. */
    DCHECK(dialog_has_open(dialog_elem_of(dialog)),
           "§4.11.4's set the dialog close watcher step 2 asserts the dialog has an open attribute — the setup "
           "steps assert the same thing at their own step 1, so a failure here is a `beforetoggle` listener "
           "that cannot exist yet");
    DCHECK(wctx != NULL && document_fully_active(wctx),
           "§4.11.4's set the dialog close watcher step 2 asserts the dialog's node document is fully active — "
           "the attribute change steps' step 4 refuses a document that is not, so this is the two-sided half "
           "of that guard");
    /* Step 3. The kind stands for the three algorithms, which close_watcher.c runs over the subject. */
    ds_set(ctx, dialog, DS_CLOSE_WATCHER,
           close_watcher_establish(wctx, CLOSE_WATCHER_KIND_DIALOG, dialog));
}

/* The dialog setup steps. */
static void dialog_setup_steps(JSContext *ctx, JSValueConst subject)
{
    JSValue doc = dialog_document_of(ctx, subject);
    JSValue list;

    DCHECK(dialog_has_open(dialog_elem_of(subject)), "§4.11.4's dialog setup steps step 1");   /* step 1 */
    DCHECK(node_is_connected(node_of(subject)), "§4.11.4's dialog setup steps step 2");        /* step 2 */
    DCHECK(JS_IsObject(doc),
           "§4.11.4's dialog setup steps reached a connected `dialog` with no node document wrapper — a "
           "connected node has an owner document by construction");
    list = dialog_open_dialogs_list(ctx, doc, /*create*/ true);
    DCHECK(dialog_list_index_of(ctx, list, subject) < 0,                                       /* step 3 */
           "§4.11.4's dialog setup steps step 3 asserts the document's OPEN DIALOGS LIST does not contain the "
           "subject — these steps run only on the `open` attribute's absent-to-present edge and the cleanup "
           "steps remove the entry on the mirror edge, so an entry here means a dialog was set up twice and "
           "the cleanup that runs next will leave one of the two behind for ever");
    JS_DefinePropertyValueUint32(ctx, list, dialog_list_len(ctx, list), JS_DupValue(ctx, subject),
                                 JS_PROP_C_W_E);    /* step 4 */
    JS_FreeValue(ctx, list);
    JS_FreeValue(ctx, doc);
    dialog_set_close_watcher(ctx, subject);                                                    /* step 5 */
}

/* The dialog cleanup steps. */
static void dialog_cleanup_steps(JSContext *ctx, JSValueConst subject)
{
    JSValue doc = dialog_document_of(ctx, subject);
    JSValue watcher;

    /* Step 1. A dialog that was never set up, such as one opened while disconnected, is not in the list. */
    if (JS_IsObject(doc)) {
        JSValue list = dialog_open_dialogs_list(ctx, doc, /*create*/ false);

        if (!JS_IsUndefined(list)) {
            int64_t at = dialog_list_index_of(ctx, list, subject);

            if (at >= 0) dialog_list_remove_at(ctx, list, (uint32_t)at);
        }
        JS_FreeValue(ctx, list);
    }
    JS_FreeValue(ctx, doc);
    /* Step 2. */
    if (!ds_is_null(ctx, subject, DS_CLOSE_WATCHER)) {
        JSContext *wctx = dialog_document_realm(subject);

        /* A watcher is held by its realm's manager. A Document that is no longer active has neither, and only
           the field is cleared. */
        if (wctx != NULL) {
            watcher = ds_get(ctx, subject, DS_CLOSE_WATCHER);
            close_watcher_destroy(wctx, watcher);
            JS_FreeValue(ctx, watcher);
        }
        ds_clear(ctx, subject, DS_CLOSE_WATCHER);
    }
}

void html_dialog_attr_changed(JSContext *ctx, lxb_dom_element_t *el, const char *ns, const char *local,
                              const char *old_val, const char *val)
{
    JSContext *rctx;
    JSValue subject;

    if (!html_dialog_is_dialog(lxb_dom_interface_node(el))) return;
    if (ns != NULL) return;                                                                    /* HTML §2.1.4 */
    if (strcmp(local, "open") != 0) return;                                                    /* step 1 */
    subject = node_wrap(ctx, lxb_dom_interface_node(el));
    if (val == NULL && old_val != NULL) dialog_cleanup_steps(ctx, subject);                    /* step 2 */
    /* Step 3. Outside a connected element in a fully active document there is no Window to hold a watcher. */
    rctx = dialog_document_realm(subject);
    if (rctx == NULL || !document_fully_active(rctx)) { JS_FreeValue(ctx, subject); return; }
    if (!node_is_connected(lxb_dom_interface_node(el))) { JS_FreeValue(ctx, subject); return; }
    if (val != NULL && old_val == NULL) dialog_setup_steps(ctx, subject);
    JS_FreeValue(ctx, subject);
}

void html_dialog_insertion_steps(JSContext *ctx, JSValueConst el)
{
    lxb_dom_element_t *dialog = dialog_elem_of(el);
    JSContext *rctx;

    if (!dialog) return;
    /* Step 1. */
    rctx = dialog_document_realm(el);
    if (rctx == NULL || !document_fully_active(rctx)) return;
    /* Step 2. The parser sets `open` before it inserts the element, so the attribute change steps saw a
       disconnected one. */
    if (dialog_has_open(dialog) && node_is_connected(node_of(el))) dialog_setup_steps(ctx, el);
}

void html_dialog_parsed(JSContext *ctx, lxb_dom_node_t *root)
{
    lxb_dom_node_t *n;

    DCHECK(root != NULL, "§4.11.4's parsed-tree walk was given no tree to walk");
    DCHECK(g_slot_atom[DS_IS_MODAL] != JS_ATOM_NULL,
           "a parsed tree reached §4.11.4 with no state slot keys minted — html_dialog_declare mints them "
           "once per agent, and it must have run by the time any document is installed");
    for (n = root; n; n = shadow_root_next_in_shadow_including(ctx, n, root)) {
        if (!html_dialog_is_dialog(n)) continue;
        {
            JSValue w = node_wrap(ctx, n);

            html_dialog_insertion_steps(ctx, w);
            JS_FreeValue(ctx, w);
        }
    }
}

void html_dialog_removing_steps(JSContext *ctx, JSValueConst el)
{
    lxb_dom_element_t *dialog = dialog_elem_of(el);

    if (!dialog) return;
    /* Step 1. */
    if (dialog_has_open(dialog)) dialog_cleanup_steps(ctx, el);
    /* Step 2. Immediately, since no rendering update would process a request for a node that is gone.

       Named residual. Not covered: a dialog whose removal is already pending, which the top layer still
       contains and top_layer_is_in does not count. Next diff builds: this test over top_layer_set_contains.
       Absence shows as: `d.close(); d.remove()` in one task leaving the removed dialog as the one that blocks
       its document until the next rendering update. */
    if (top_layer_is_in(ctx, el)) top_layer_remove_immediately(ctx, el);
    css_cascade_element_state_written(node_of(el));   /* `:modal` */
    ds_clear(ctx, el, DS_IS_MODAL);                                                            /* step 3 */
}

/* ---- queue a dialog toggle event task ---- */

/* The task is a step machine, because it fires an event at the page's listeners. */
typedef struct {
    JSStepHdr hdr;
    uint8_t   fphase;   /* the fire's own phase */
    JSValue   ev;       /* the ToggleEvent, held across the fire (owned) */
    EventFireCb cb;     /* the fire's buffer */
} DialogToggleTask;

#define DIALOG_TOGGLE_STAGES(X) \
    X(DT_ENTER, "HTML §4.11.4 queue a dialog toggle event task step 2 (the queued element task begins: build " \
                "the ToggleEvent with oldState, newState and source initialized)") \
    X(DT_FIRE,  "HTML §4.11.4 queue a dialog toggle event task step 2 (fire an event named toggle at element " \
                "using that ToggleEvent, then set the element's dialog toggle task tracker to null)")
enum { DIALOG_TOGGLE_STAGES(JS_STEP_STAGE_ENUM) };
static const char *const DIALOG_TOGGLE_STEPS[] = { DIALOG_TOGGLE_STAGES(JS_STEP_STAGE_LABEL) NULL };

static void dialog_tracker_clear(JSContext *ctx, JSValueConst element)
{
    ds_clear(ctx, element, DS_TRACKER);
    ds_clear(ctx, element, DS_TRACKER_TASK);
}

static int js_dialog_toggle_step(JSContext *ctx, void *st, JSValue cb_result, JSValue **out_cb, int *out_argc)
{
    DialogToggleTask *s = st;
    JSValueConst element = step_arg(&s->hdr, 0);
    int r;

    if (s->hdr.stage == DT_ENTER) {
        const char *old_state, *new_state;
        int k;

        JS_FreeValue(ctx, cb_result);
        cb_result = JS_UNDEFINED;
        /* Before anything can fail, since the teardown frees what the visit names. */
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
        s->ev = toggle_event_new(ctx, "toggle", old_state, new_state, step_arg(&s->hdr, 3),
                                 /*bubbles*/ false, /*cancelable*/ false);
        JS_FreeCString(ctx, old_state);
        JS_FreeCString(ctx, new_state);
        if (JS_IsException(s->ev)) {
            s->ev = JS_UNDEFINED;
            return JS_STEP_ABRUPT;
        }
        STEP_GOTO(s->hdr.stage, DT_FIRE, &s->fphase, NULL);
    }
    DCHECK(s->hdr.stage == DT_FIRE, "the dialog toggle task resumed at a stage §4.11.4 does not have");
    r = event_target_fire_run(ctx, &s->fphase, STEP_CB(s->cb), element, s->ev, JS_UNDEFINED, cb_result,
                              NULL, out_cb, out_argc);
    if (r > 0) return r;
    if (r < 0) return JS_STEP_ABRUPT;
    dialog_tracker_clear(ctx, element);
    return JS_STEP_DONE;
}

static void js_dialog_toggle_visit(JSContext *ctx, void *st, JSStepVisit *v)
{
    DialogToggleTask *s = st;
    int k;

    v->val(ctx, &s->ev);
    STEP_CB_FOREACH(s->cb, k)
        v->val(ctx, &s->cb[k]);
}

static const JSTrampStepDef js_dialog_toggle_def = {
    sizeof(DialogToggleTask), js_dialog_toggle_step, NULL, 0,
    .visit = js_dialog_toggle_visit,
    .algorithm = "HTML §4.11.4 the dialog toggle event task",
    .steps = DIALOG_TOGGLE_STEPS,
    .host_steps = 1   /* minted only as a queued task's callee */
};

static void dialog_queue_toggle_task(JSContext *ctx, JSValueConst element, const char *old_state,
                                     const char *new_state, JSValueConst source)
{
    JSValueConst argv[4];
    JSValue fn, ov, nv, pending;
    JSTaskHandle handle;

    /* Step 1: a pending task is replaced by one that carries its old state, so two changes in one turn fire one
       `toggle`. The handle may name a task that has already run, and then the removal does nothing. */
    ov = JS_UNDEFINED;
    pending = ds_get(ctx, element, DS_TRACKER);
    if (!JS_IsUndefined(pending)) {
        JSValue task;

        DCHECK(JS_IsString(pending), "the dialog toggle task tracker's OLD STATE slot held something that is "
                                     "not a string — the only writer is step 3 below, which places one of "
                                     "§4.11.4's two state strings");
        ov = pending;                                                       /* step 1.1's carry of oldState */
        task = ds_get(ctx, element, DS_TRACKER_TASK);
        if (!JS_IsUndefined(task)) {
            uint64_t h = 0;

            JS_ToBigUint64(ctx, &h, task);
            JS_FreeValue(ctx, task);
            JS_RemoveQueuedTask(JS_GetRuntime(ctx), (JSTaskHandle)h);       /* step 1.2's removal */
        } else {
            DFAIL("§4.11.4's dialog toggle task tracker held an OLD STATE with no TASK — the two slots are one "
                  "struct and step 3 writes both, so one without the other means a write went missing and the "
                  "superseded `toggle` cannot be taken off its queue");
        }
        dialog_tracker_clear(ctx, element);                                 /* step 1.3 */
    }
    if (JS_IsUndefined(ov)) {
        ov = JS_NewString(ctx, old_state);
        CHECK(!JS_IsException(ov), "the dialog toggle task's old state could not be allocated");
    }
    DCHECK(g_toggle_stepid >= 0, "a dialog toggle task was queued before html_dialog_declare registered it");
    /* Minted here, so that the machine runs in the realm the algorithm ran in. */
    fn = JS_NewCFunction2(ctx, NULL, "dialogToggle", 4, JS_CFUNC_step, g_toggle_stepid);
    CHECK(!JS_IsException(fn), "the dialog toggle task's callee could not be allocated");
    nv = JS_NewString(ctx, new_state);
    CHECK(!JS_IsException(nv), "the dialog toggle task's new state could not be allocated");
    argv[0] = element;
    argv[1] = ov;
    argv[2] = nv;
    argv[3] = source;
    /* Step 2. */
    handle = JS_EnqueueCallTask(ctx, fn, 4, argv, TASK_SOURCE_DOM_MANIPULATION);
    /* Step 3. */
    ds_set(ctx, element, DS_TRACKER, JS_DupValue(ctx, ov));
    ds_set(ctx, element, DS_TRACKER_TASK, JS_NewBigUint64(ctx, (uint64_t)handle));
    JS_FreeValue(ctx, nv);
    JS_FreeValue(ctx, ov);
    JS_FreeValue(ctx, fn);
}

/* ---- close the dialog ---- */

#define DIALOG_CLOSE_PHASES(X) \
    X(DCR_BEFORETOGGLE, "HTML §4.11.4 close the dialog step 2 (fire an event named beforetoggle, using " \
                        "ToggleEvent, with oldState \"open\", newState \"closed\" and source, at subject)") \
    X(DCR_FINISH,       "HTML §4.11.4 close the dialog steps 3-12 (the second open-attribute check, the queued " \
                        "toggle task, removing the open attribute, the top-layer removal, the return value, " \
                        "the two request-close clears, and step 12's focus decision)") \
    X(DCR_FOCUS,        "HTML §4.11.4 close the dialog step 12.3 (run HTML §6.6.4 Processing model's focusing " \
                        "steps for the dialog's previously focused element) and step 13's queued `close`")
enum { DIALOG_CLOSE_PHASES(JS_STEP_STAGE_ENUM) };
static const char *const DIALOG_CLOSE_PHASE_STEPS[] = { DIALOG_CLOSE_PHASES(JS_STEP_STAGE_LABEL) NULL };

struct DialogCloseRun {
    uint8_t phase;      /* DCR_* */
    uint8_t fphase;     /* the fire's own phase */
    uint8_t focus_phase;/* the focusing steps' own phase */
    uint8_t was_modal;  /* step 7's wasModal, which step 12.3 reads after step 8 cleared the flag */
    JSValue subject;    /* owned */
    JSValue result;     /* null or a string (owned) */
    JSValue source;     /* an Element or null (owned) */
    JSValue ev;         /* the beforetoggle event (owned) */
    JSValue prev;       /* step 12.1's element, held across the focusing steps (owned) */
    /* Both requests use it, one after the other. The fire's is the wider. */
    EventFireCb cb;
};

static void dialog_close_elem_visit(JSContext *ctx, void *elem, JSStepVisit *v)
{
    DialogCloseRun *r = elem;
    int k;

    v->val(ctx, &r->subject);
    v->val(ctx, &r->result);
    v->val(ctx, &r->source);
    v->val(ctx, &r->ev);
    v->val(ctx, &r->prev);
    STEP_CB_FOREACH(r->cb, k)
        v->val(ctx, &r->cb[k]);
}

void html_dialog_close_visit(JSContext *ctx, DialogCloseRun **slot, JSStepVisit *v)
{
    /* One operation, because a fork copies the block before it takes references and a teardown releases them
       before it frees the block. */
    v->array(ctx, (void **)slot, sizeof(struct DialogCloseRun), 1, 1, dialog_close_elem_visit);
}

void html_dialog_close_release(JSContext *ctx, DialogCloseRun **slot)
{
    DialogCloseRun *r = *slot;
    int k;

    if (!r) return;
    JS_FreeValue(ctx, r->subject);
    JS_FreeValue(ctx, r->result);
    JS_FreeValue(ctx, r->source);
    JS_FreeValue(ctx, r->ev);
    JS_FreeValue(ctx, r->prev);
    STEP_CB_FOREACH(r->cb, k) JS_FreeValue(ctx, r->cb[k]);
    js_free(ctx, r);
    *slot = NULL;
}

/* Step 13. */
static int dialog_close_tail(JSContext *ctx, DialogCloseRun *r)
{
    event_target_fire(ctx, r->subject, event_new(ctx, "close", /*bubbles*/ false, /*cancelable*/ false),
                      JS_UNDEFINED, TASK_SOURCE_USER_INTERACTION);
    return 0;
}

int html_dialog_close_run(JSContext *ctx, DialogCloseRun **slot, JSValueConst subject, JSValueConst result,
                          JSValueConst source, JSValue in, JSValue **out_cb, int *out_argc)
{
    DialogCloseRun *r = *slot;
    lxb_dom_element_t *el;
    int rc;

    if (!r) {
        int k;

        r = js_mallocz(ctx, sizeof *r);
        CHECK(r != NULL, "dialog: OOM allocating §4.11.4's close-the-dialog state");
        *slot = r;
        /* Before anything can fail, since the teardown frees what the visit names. */
        r->subject = r->result = r->source = r->ev = r->prev = JS_UNDEFINED;
        STEP_CB_FOREACH(r->cb, k) r->cb[k] = JS_UNDEFINED;
        r->phase = DCR_BEFORETOGGLE;
        r->focus_phase = 0;
        r->was_modal = 0;
        DCHECK(dialog_elem_of(subject) != NULL,
               "close the dialog was performed on something that is not a <dialog> element — every caller "
               "reaches it from a walk that already answered html_dialog_is_dialog");
        DCHECK(JS_IsNull(result) || JS_IsString(result),
               "close the dialog was given a result that is neither null nor a string, which is the type §4.11.4 "
               "declares for it");
        DCHECK(JS_IsNull(source) || node_of(source) != NULL,
               "close the dialog was given a source that is neither null nor an element");
        r->subject = JS_DupValue(ctx, subject);
        r->result = JS_DupValue(ctx, result);
        r->source = JS_DupValue(ctx, source);
    }
    DCHECK(DIALOG_CLOSE_PHASE_STEPS[DCR_FOCUS] != NULL, "the phase list lost the step its last phase rests at");
    el = dialog_elem_of(r->subject);
    /* `in` is consumed: the fire or the focusing steps take it, and every other path frees it. */
    if (r->phase == DCR_BEFORETOGGLE) {
        if (!dialog_has_open(el)) { JS_FreeValue(ctx, in); return 0; }        /* step 1 */
        if (JS_IsUndefined(r->ev)) {
            /* Step 2. Not cancelable, so step 3 reads the attribute again rather than a canceled flag. */
            r->ev = toggle_event_new(ctx, "beforetoggle", DIALOG_STATE_OPEN, DIALOG_STATE_CLOSED, r->source,
                                     /*bubbles*/ false, /*cancelable*/ false);
            if (JS_IsException(r->ev)) {
                r->ev = JS_UNDEFINED;
                JS_FreeValue(ctx, in);
                return -1;
            }
        }
        rc = event_target_fire_run(ctx, &r->fphase, STEP_CB(r->cb), r->subject, r->ev, JS_UNDEFINED, in,
                                   NULL, out_cb, out_argc);
        if (rc > 0) return rc;
        if (rc < 0) return -1;
        in = JS_UNDEFINED;   /* the fire took it */
        JS_FreeValue(ctx, r->ev);
        r->ev = JS_UNDEFINED;
        r->phase = DCR_FINISH;
    }
    if (r->phase == DCR_FINISH) {
        /* Steps 3 to 12.2 make no request. */
        JS_FreeValue(ctx, in);
        in = JS_UNDEFINED;
        /* Step 3. A listener may have removed the attribute. */
        if (!dialog_has_open(el)) return 0;
        dialog_queue_toggle_task(ctx, r->subject, DIALOG_STATE_OPEN, DIALOG_STATE_CLOSED, r->source); /* 4 */
        /* Step 5. The attribute change steps run here and destroy the close watcher. A close request has
           destroyed it already, and a second time does nothing. */
        dom_cow_remove_attribute(el, "open");
        /* Step 6. A request, which the next rendering update carries out. */
        if (ds_flag(ctx, r->subject, DS_IS_MODAL)) top_layer_request_removal(ctx, r->subject);
        r->was_modal = ds_flag(ctx, r->subject, DS_IS_MODAL) ? 1 : 0;                             /* step 7 */
        css_cascade_element_state_written(node_of(r->subject));   /* `:modal` */
        ds_clear(ctx, r->subject, DS_IS_MODAL);                                                   /* step 8 */
        if (!JS_IsNull(r->result))                                                                /* step 9 */
            dialog_set_return_value(ctx, r->subject, r->result);
        ds_clear(ctx, r->subject, DS_REQ_CLOSE_RETURN);                                          /* step 10 */
        ds_clear(ctx, r->subject, DS_REQ_CLOSE_SOURCE);                                          /* step 11 */
        /* Step 12. */
        DCHECK(JS_IsUndefined(r->prev), "a close-the-dialog run reached step 12 already holding a previously "
                                        "focused element — step 12.1 is the only writer of that field and the "
                                        "phase it stands in runs once");
        r->prev = html_dialog_previously_focused_element(ctx, r->subject);                       /* step 12.1 */
        if (JS_IsNull(r->prev)) {
            JS_FreeValue(ctx, r->prev);
            r->prev = JS_UNDEFINED;
            return dialog_close_tail(ctx, r);
        }
        html_dialog_set_previously_focused_element(ctx, r->subject, JS_NULL);                    /* step 12.2 */
        {
            /* Step 12.3. The anchor is the Document when the viewport is focused, and that is inside no dialog.
               A listener may have moved the dialog to a document with no realm, which has no focused area. */
            JSContext *docctx = dialog_document_realm(r->subject);
            bool inside = false;

            if (docctx != NULL) {
                JSValue anchor = focus_focused_area_dom_anchor(docctx);

                inside = shadow_root_is_shadow_including_inclusive_ancestor(node_of(r->subject),
                                                                           node_of(anchor));
                JS_FreeValue(ctx, anchor);
            }
            /* With no realm there is nothing for the focusing steps to run over. */
            if (docctx == NULL || !(inside || r->was_modal)) {
                JS_FreeValue(ctx, r->prev);
                r->prev = JS_UNDEFINED;
                return dialog_close_tail(ctx, r);
            }
            if (!html_element_is(r->prev))
                DFAIL("HTML §4.11.4 The dialog element's close the dialog step 12.3 runs HTML §6.6.4 "
                      "Processing model's FOCUSING STEPS for the dialog's PREVIOUSLY FOCUSED ELEMENT, and this "
                      "one is not an element. That field is bound to \"the focused element\" by §4.11.4's own "
                      "show()/showModal() and to \"document's focused area of the document's DOM anchor\" by "
                      "§6.12 The popover attribute's show popover step 17, and §6.6.2 Data model makes the "
                      "viewport's anchor the DOCUMENT — while §6.6.4 declares the focusing steps over \"an "
                      "object new focus target that is either a focusable area, or an element that is not a "
                      "focusable area, or a navigable\", which a Document is none of. BUILD §6.6.4 step 1's "
                      "\"if new focus target is not a focusable area, then set new focus target to the result "
                      "of getting the focusable area for new focus target\" as a door on core/html/focus.c "
                      "beside focus_element_run, and route this call and §6.12's hide a popover step 20.2 — "
                      "which carries the same crash for the same missing door — through it");
        }
        r->phase = DCR_FOCUS;
    }
    DCHECK(r->phase == DCR_FOCUS, "a close-the-dialog run resumed into a phase §4.11.4 does not have");
    {
        JSContext *docctx = dialog_document_realm(r->subject);

        DCHECK(docctx != NULL,
               "§4.11.4's close the dialog resumed into step 12.3 for a dialog whose node document stopped "
               "being any realm's active document across the focusing request — the disjunct that admitted "
               "this path was evaluated with that realm in hand");
        rc = focus_element_run(docctx, r->prev, &r->focus_phase, STEP_CB(r->cb), in, out_cb, out_argc);
        if (rc > 0) return rc;
        if (rc < 0) return -1;
    }
    JS_FreeValue(ctx, r->prev);
    r->prev = JS_UNDEFINED;
    return dialog_close_tail(ctx, r);
}

/* M_SHOW_MODAL_FROM is show a modal dialog given a source, its second argument (html_dialog_command_function). */
enum { M_SHOW = 0, M_SHOW_MODAL, M_SHOW_MODAL_FROM };

/* Where the last five steps of both algorithms stand. */
enum { DSH_TAIL_ENTER = 0, DSH_TAIL_HIDE, DSH_TAIL_FOCUS };

#define DIALOG_SHOW_STAGES(X) \
    X(DSH_ENTER, "HTML §4.11.4 The dialog element's `show()` steps 1-2 or its show a modal dialog steps 1-5: " \
                 "the two early returns and the three or four \"InvalidStateError\" throws, every one of them " \
                 "an attribute read, a slot read, a connectedness walk or a §6.12 popover-visibility slot read") \
    X(DSH_FIRE,  "HTML §4.11.4 The dialog element's `show()` step 3 or its show a modal dialog step 6 (fire an " \
                 "event named beforetoggle, using ToggleEvent, cancelable, with oldState \"closed\" and " \
                 "newState \"open\" — and, for the modal algorithm, source — at the subject)") \
    X(DSH_AFTER, "HTML §4.11.4 The dialog element's `show()` steps 4-6 or its show a modal dialog steps 7-15: " \
                 "the second look at the attribute (and, for the modal algorithm, at connectedness and the " \
                 "popover showing state), the queued dialog toggle event task, the `open` attribute, and the " \
                 "modal algorithm's is modal, its blocked-by-a-modal-dialog assert and its top-layer add") \
    X(DSH_TAIL,  "HTML §4.11.4 The dialog element's `show()` steps 7-11 or its show a modal dialog steps " \
                 "16-20, which are the same five sentences: the previously focused element, the node " \
                 "document, TOPMOST POPOVER ANCESTOR, HIDE POPOVERS UNTIL, and the DIALOG FOCUSING STEPS")
enum { IDL_STEP_STAGE_BASE(DIALOG_SHOW_STAGES) DIALOG_SHOW_STAGES(JS_STEP_STAGE_ENUM) };
static const char *const DIALOG_SHOW_STEPS[] = { DIALOG_SHOW_STAGES(JS_STEP_STAGE_LABEL) NULL };

typedef struct {
    uint8_t  tail;                  /* DSH_TAIL_* */
    uint8_t  fphase;                /* the fire's own phase */
    JSValue  subject;               /* the dialog (owned) */
    JSValue  source;                /* show a modal dialog's source; null from both members (owned) */
    JSValue  ev;                    /* the beforetoggle event, held across the fire (owned) */
    JSValue  doc;                   /* step 8 / 17's document (owned) */
    JSValue  hide_until_endpoint;   /* step 9 / 18's hideUntil (owned) */
    PopoverHideUntilRun *hiding;    /* step 10 / 19's run (owned) */
    DialogFocusingRun   *focusing;  /* step 11 / 20's run (owned) */
    /* The fire's buffer. The two runs hold their own. */
    EventFireCb cb;
} DialogShowState;

static void dialog_show_visit(JSContext *ctx, void *st, JSStepVisit *v)
{
    DialogShowState *s = st;
    int k;

    v->val(ctx, &s->subject);
    v->val(ctx, &s->source);
    v->val(ctx, &s->ev);
    v->val(ctx, &s->doc);
    v->val(ctx, &s->hide_until_endpoint);
    popover_hide_popovers_until_visit(ctx, &s->hiding, v);
    html_dialog_focusing_visit(ctx, &s->focusing, v);
    STEP_CB_FOREACH(s->cb, k)
        v->val(ctx, &s->cb[k]);
}

/* ---- show() and showModal() ---- */

/* One machine for show() and show a modal dialog, since the last five steps of the two are the same. A comment
   that names two steps names show()'s first.

   show() never asks whether the document is fully active, the element connected or the popover showing. Show a
   modal dialog asks all three before `beforetoggle`, where it throws, and the last two again after it, where it
   returns. */

/* The dialog focusing steps. A run its holder drives, because step 1 forks and step 6 fires the focus events at
   the page's listeners. */
struct DialogFocusingRun {
    uint8_t ua_phase;      /* step 1's own phase */
    uint8_t focus_phase;   /* step 6's own phase */
    JSValue subject;       /* owned */
    JSValue control;       /* steps 2 to 5's control, JS_UNDEFINED until decided (owned) */
    JSValue cb[FOCUS_ELEMENT_CB_SLOTS];   /* step 6's buffer */
};

static void dialog_focusing_elem_visit(JSContext *ctx, void *elem, JSStepVisit *v)
{
    DialogFocusingRun *r = elem;
    int k;

    v->val(ctx, &r->subject);
    v->val(ctx, &r->control);
    STEP_CB_FOREACH(r->cb, k)
        v->val(ctx, &r->cb[k]);
}

void html_dialog_focusing_visit(JSContext *ctx, DialogFocusingRun **slot, JSStepVisit *v)
{
    /* As html_dialog_close_visit. */
    v->array(ctx, (void **)slot, sizeof(struct DialogFocusingRun), 1, 1, dialog_focusing_elem_visit);
}

void html_dialog_focusing_release(JSContext *ctx, DialogFocusingRun **slot)
{
    DialogFocusingRun *r = *slot;
    int k;

    if (!r) return;
    JS_FreeValue(ctx, r->subject);
    JS_FreeValue(ctx, r->control);
    STEP_CB_FOREACH(r->cb, k) JS_FreeValue(ctx, r->cb[k]);
    js_free(ctx, r);
    *slot = NULL;
}

int html_dialog_focusing_run(JSContext *ctx, JSStepHdr *hdr, DialogFocusingRun **slot, JSValueConst subject,
                             JSValue in, JSValue **out_cb, int *out_argc)
{
    DialogFocusingRun *r = *slot;
    JSContext *docctx;
    lxb_dom_element_t *el;
    bool allow = false;
    int rc;

    if (!r) {
        int k;

        r = js_mallocz(ctx, sizeof *r);
        CHECK(r != NULL, "dialog: OOM allocating §4.11.4's dialog-focusing-steps state");
        *slot = r;
        /* Before anything can fail, since the teardown frees what the visit names. */
        r->subject = r->control = JS_UNDEFINED;
        STEP_CB_FOREACH(r->cb, k) r->cb[k] = JS_UNDEFINED;
        r->ua_phase = r->focus_phase = 0;
        DCHECK(dialog_elem_of(subject) != NULL,
               "§4.11.4's DIALOG FOCUSING STEPS were given something that is not a `dialog` element — the "
               "standard states them over a dialog element subject, and both of their callers reach them with "
               "one in hand: §4.11.4's own two show algorithms from a brand-checked receiver, and §6.12's "
               "popover focusing steps step 2 from its own local-name test");
        r->subject = JS_DupValue(ctx, subject);
    }
    docctx = dialog_document_realm(r->subject);
    el = dialog_elem_of(r->subject);
    /* show() reaches this for a dialog of a document with no realm, as createHTMLDocument() makes. */
    if (docctx == NULL)
        DFAIL("HTML §4.11.4 The dialog element's DIALOG FOCUSING STEPS step 1 runs HTML §6.6.6 Focus management "
              "APIs' ALLOW FOCUS STEPS given the subject's NODE DOCUMENT, and this document is no realm's "
              "active document — which `show()` permits, because none of its eleven steps asks whether the node "
              "document is fully active. §6.6.6 states both clauses over the Document: the first asks whether "
              "target is allowed to use the `focus-without-user-activation` feature and the second whether "
              "target's relevant global object has transient activation. core/html/focus.h's door takes a REALM "
              "because every caller so far had one. BUILD the Document-keyed entry beside "
              "focus_allow_focus_steps_run — the permissions policy is on the Document and the relevant global "
              "object is reachable from it — and route this call through it. ANSWERING false HERE WOULD BE A "
              "GUESS: it is probably the right answer for a document nobody displays, and probably is not the "
              "standard this file implements");
    if (JS_IsUndefined(r->control)) {
        /* Steps 1 to 5 take no completion; step 6 takes `in`. */
        JS_FreeValue(ctx, in);
        in = JS_UNDEFINED;
        /* Step 1. */
        rc = focus_allow_focus_steps_run(docctx, hdr, &r->ua_phase, &allow);
        if (rc) return rc;
        if (!allow) return 0;
        /* Step 3. */
        if (dom_attr_get_ns(el, NULL, "autofocus") != NULL) {
            r->control = JS_DupValue(ctx, r->subject);
        } else {
            /* Step 4, on a layout job of its own, which the box test of each candidate reads its cascade record
               from. */
            LayoutJob *job = layout_job_new();

            layout_job_enter(job);
            r->control = focus_delegate(ctx, r->subject);
            layout_job_leave(job);
            layout_job_free(job);
            if (JS_IsNull(r->control)) {
                /* Step 5.

                   Named residual. Not covered: a dialog as a focusable area of its own. HTML §6.6.2 "Data
                   model" names it as an example of one, and Chrome 159.0.8154.112 focuses a modal dialog that
                   holds nothing focusable. Next diff builds: `dialog` in focus.c's el_is_ua_focusable, and its
                   exclusion from el_is_sequentially_focusable where it has no `tabindex`. Absence shows as:
                   `document.activeElement` answering the body after showModal() on a dialog of plain text. */
                JS_FreeValue(ctx, r->control);
                r->control = JS_DupValue(ctx, r->subject);
            }
        }
    }
    DCHECK(!JS_IsUndefined(r->control),
           "§4.11.4's dialog focusing steps reached step 6 with no control — steps 3, 4 and 5 between them "
           "leave one bound on every arm, step 5 being the one that binds the subject itself");
    /* Step 6. */
    rc = focus_element_run(docctx, r->control, &r->focus_phase, STEP_CB(r->cb), in, out_cb, out_argc);
    if (rc) return rc;
    /* Steps 7 to 10, over the control, which can be in another document than the subject. */
    autofocus_focusing_steps_tail(dialog_document_realm(r->control));
    return 0;
}

/* show()'s steps 7 to 11 and show a modal dialog's 16 to 20. Answers a positive code to return, -1 with a throw
   live, or 0 when finished. `in` is consumed. */
static int dialog_show_tail(JSContext *ctx, JSStepHdr *hdr, DialogShowState *s, JSValue in,
                            JSValue **out_cb, int *out_argc)
{
    int rc;

    if (s->tail == DSH_TAIL_ENTER) {
        JSValue focused;

        JS_FreeValue(ctx, in);
        in = JS_UNDEFINED;
        /* Step 7 / 16. Null when the viewport is focused. */
        focused = focus_focused_element(ctx);
        html_dialog_set_previously_focused_element(ctx, s->subject, focused);
        JS_FreeValue(ctx, focused);
        /* Step 8 / 17. */
        DCHECK(JS_IsUndefined(s->doc), "a §4.11.4 show run bound its `document` twice — the tail runs once and "
                                       "this is its only writer");
        s->doc = dialog_document_of(ctx, s->subject);
        DCHECK(JS_IsObject(s->doc),
               "§4.11.4's show tail reached a `dialog` with no node document wrapper — every path into it has "
               "already run this element's attribute change steps, which resolve the same document");
        /* Step 9 / 18. A dialog need not be a popover, so isPopover is false. */
        DCHECK(JS_IsUndefined(s->hide_until_endpoint), "a §4.11.4 show run bound `hideUntil` twice");
        s->hide_until_endpoint = popover_topmost_popover_ancestor(ctx, s->subject, JS_NULL, /*isPopover*/ false);
        s->tail = DSH_TAIL_HIDE;
    }
    if (s->tail == DSH_TAIL_HIDE) {
        /* Step 10 / 19. The focus is not given back to what opened a popover, since the next step places it. */
        rc = popover_hide_popovers_until_run(ctx, &s->hiding, s->doc, s->hide_until_endpoint,
                                            /*focusPreviousElement*/ false, /*fireEvents*/ true,
                                            in, out_cb, out_argc);
        if (rc) return rc;
        in = JS_UNDEFINED;   /* the run took it */
        popover_hide_popovers_until_release(ctx, &s->hiding);
        s->tail = DSH_TAIL_FOCUS;
    }
    DCHECK(s->tail == DSH_TAIL_FOCUS, "a §4.11.4 show run resumed into a tail phase this machine does not have");
    /* Step 11 / 20. */
    rc = html_dialog_focusing_run(ctx, hdr, &s->focusing, s->subject, in, out_cb, out_argc);
    if (rc) return rc;
    html_dialog_focusing_release(ctx, &s->focusing);
    return 0;
}

/* show()'s steps 1 and 2 and show a modal dialog's 1 to 5. Answers 1 when the algorithm returns there, 0 to go
   on, and -1 with a throw live. */
static int dialog_show_prologue(JSContext *ctx, DialogShowState *s, int magic)
{
    lxb_dom_element_t *el = dialog_elem_of(s->subject);
    JSContext *docctx;

    if (magic == M_SHOW) {
        /* Step 1. An open modal dialog goes on to the throw of step 2. */
        if (dialog_has_open(el) && !ds_flag(ctx, s->subject, DS_IS_MODAL)) return 1;
        /* Step 2. */
        if (dialog_has_open(el)) {
            JS_ThrowDOMException(ctx, "InvalidStateError",
                                 "show() was called on a dialog that is already showing as a modal dialog");
            return -1;
        }
        return 0;
    }
    DCHECK(magic != M_SHOW, "a §4.11.4 show machine ran with a magic this file has no algorithm for");
    /* Step 1. */
    if (dialog_has_open(el) && ds_flag(ctx, s->subject, DS_IS_MODAL)) return 1;
    if (dialog_has_open(el)) {                                                                   /* step 2 */
        JS_ThrowDOMException(ctx, "InvalidStateError",
                             "showModal() was called on a dialog that is already showing non-modally");
        return -1;
    }
    /* Step 3. A Document with no realm is not fully active. */
    docctx = dialog_document_realm(s->subject);
    if (docctx == NULL || !document_fully_active(docctx)) {
        JS_ThrowDOMException(ctx, "InvalidStateError",
                             "showModal() was called on a dialog whose node document is not fully active");
        return -1;
    }
    if (!node_is_connected(node_of(s->subject))) {                                               /* step 4 */
        JS_ThrowDOMException(ctx, "InvalidStateError",
                             "showModal() was called on a dialog that is not connected");
        return -1;
    }
    /* Step 5. */
    if (popover_element_is_showing(ctx, s->subject)) {
        JS_ThrowDOMException(ctx, "InvalidStateError",
                             "showModal() was called on a dialog that is already showing as a popover");
        return -1;
    }
    return 0;
}

/* Show a modal dialog's steps 12 to 15. */
static void dialog_show_modal_steps_12_to_15(JSContext *ctx, DialogShowState *s)
{
    /* Step 12. Step 11's attribute ran the setup steps. */
    DCHECK(!ds_is_null(ctx, s->subject, DS_CLOSE_WATCHER),
           "§4.11.4's show a modal dialog step 12 asserts the dialog's close watcher is not null, and this one "
           "has none. Step 11 added the `open` attribute one step ago, which reaches §4.11.4's attribute change "
           "steps through core/dom/element.c's mutation chokepoint and runs the dialog setup steps, whose step "
           "5 is \"Set the dialog close watcher with subject\". A null here means the write did not reach that "
           "hook — the attribute was placed past the chokepoint — so a close request would not close this "
           "modal dialog and Esc would do nothing");
    css_cascade_element_state_written(node_of(s->subject));   /* `:modal` */
    ds_set(ctx, s->subject, DS_IS_MODAL, JS_TRUE);                                              /* step 13 */
    /* Step 14 is what step 15 makes true (html_dialog_blocked_by_modal_dialog). */
    /* Step 15. "Contain" counts a dialog whose removal is pending, as in `d.close(); d.showModal();`.

       Named residual. Not covered: that case, where the add is skipped, the removal stays pending, and the next
       rendering update takes the open modal dialog out of the layer. Next diff builds: Chromium's reading,
       which adds the subject again at the end and drops the pending removal (Document::AddToTopLayer,
       159.0.8154.112), as top_layer_add does. Absence shows as: a dialog closed and reopened in one task that
       is drawn without its backdrop. */
    if (!top_layer_set_contains(ctx, s->subject)) top_layer_add(ctx, s->subject);
    /* The dialog that blocks can be another one: when the add was skipped, a later dialog is still above this one. */
    {
        JSValue doc = dialog_document_of(ctx, s->subject);
        JSValue blocking = html_dialog_blocked_by_modal_dialog(ctx, doc);
        bool blocked = !JS_IsNull(blocking);

        JS_FreeValue(ctx, blocking);
        JS_FreeValue(ctx, doc);
        DCHECK(blocked,
               "§4.11.4's show a modal dialog step 14 says the subject's node document is now BLOCKED BY A "
               "MODAL DIALOG, and §6.3.1 derives that from the top layer — \"A Document document is blocked by "
               "a modal dialog subject if subject is the topmost dialog element in document's top layer\" — so "
               "step 15's add is what performs it. The derivation answers NULL, which means the layer holds no "
               "`dialog` at all one step after this one put the subject in it: either step 15's add did not "
               "append, or the topmost walk is reading a different document than the one the add wrote");
    }
}

static int dialog_show_body(JSContext *ctx, JSStepHdr *hdr, void *state, int argc, JSValueConst *argv,
                            JSValue cb_result, JSValue *presult, JSValue **out_cb, int *out_argc)
{
    DialogShowState *s = state;
    int magic = idl_step_magic(hdr);
    lxb_dom_element_t *el;
    bool not_canceled = true;
    int rc;

    (void)argc;
    (void)argv;
    if (hdr->stage == DSH_ENTER) {
        int k;

        JS_FreeValue(ctx, cb_result);
        cb_result = JS_UNDEFINED;
        /* Before anything can fail, since the teardown frees what the visit names. */
        s->subject = s->source = s->ev = s->doc = s->hide_until_endpoint = JS_UNDEFINED;
        s->hiding = NULL;
        s->focusing = NULL;
        STEP_CB_FOREACH(s->cb, k) s->cb[k] = JS_UNDEFINED;
        s->tail = DSH_TAIL_ENTER;
        s->fphase = 0;
        if (!dialog_elem_of(hdr->this_val)) {
            JS_ThrowTypeError(ctx, "show()/showModal() was called on something that is not a <dialog> element");
            return JS_STEP_ABRUPT;
        }
        s->subject = JS_DupValue(ctx, hdr->this_val);
        /* Both members pass null; a button's show-modal command passes the button. */
        s->source = magic == M_SHOW_MODAL_FROM ? JS_DupValue(ctx, argv[1]) : JS_NULL;
        rc = dialog_show_prologue(ctx, s, magic);
        if (rc < 0) return JS_STEP_ABRUPT;
        if (rc > 0) { *presult = JS_UNDEFINED; return JS_STEP_DONE; }
        STEP_GOTO(hdr->stage, DSH_FIRE, &s->fphase, NULL);
    }
    el = dialog_elem_of(s->subject);
    if (hdr->stage == DSH_FIRE) {
        if (JS_IsUndefined(s->ev)) {
            /* Step 3 / 6. Where show() names no source, the event's default is null too. */
            s->ev = toggle_event_new(ctx, "beforetoggle", DIALOG_STATE_CLOSED, DIALOG_STATE_OPEN, s->source,
                                     /*bubbles*/ false, /*cancelable*/ true);
            if (JS_IsException(s->ev)) {
                s->ev = JS_UNDEFINED;
                return JS_STEP_ABRUPT;
            }
        }
        rc = event_target_fire_run(ctx, &s->fphase, STEP_CB(s->cb), s->subject, s->ev, JS_UNDEFINED, cb_result,
                                   &not_canceled, out_cb, out_argc);
        if (rc > 0) return rc;
        if (rc < 0) return JS_STEP_ABRUPT;
        cb_result = JS_UNDEFINED;   /* the fire took it */
        JS_FreeValue(ctx, s->ev);
        s->ev = JS_UNDEFINED;
        if (!not_canceled) { *presult = JS_UNDEFINED; return JS_STEP_DONE; }
        STEP_GOTO(hdr->stage, DSH_AFTER, &s->fphase, NULL);
    }
    if (hdr->stage == DSH_AFTER) {
        /* This stage makes no request. */
        JS_FreeValue(ctx, cb_result);
        cb_result = JS_UNDEFINED;
        /* Step 4 / 7. A listener may have opened it. */
        if (dialog_has_open(el)) { *presult = JS_UNDEFINED; return JS_STEP_DONE; }
        if (magic != M_SHOW) {
            /* Steps 8 and 9. */
            if (!node_is_connected(node_of(s->subject))) { *presult = JS_UNDEFINED; return JS_STEP_DONE; }
            if (popover_element_is_showing(ctx, s->subject)) { *presult = JS_UNDEFINED; return JS_STEP_DONE; }
        }
        /* Step 5 / 10. */
        dialog_queue_toggle_task(ctx, s->subject, DIALOG_STATE_CLOSED, DIALOG_STATE_OPEN, s->source);
        /* Step 6 / 11. The attribute change steps run here and set the close watcher. */
        dom_cow_set_attribute(el, "open", "", 0, JS_UNDEFINED);
        if (magic != M_SHOW) dialog_show_modal_steps_12_to_15(ctx, s);
        STEP_GOTO(hdr->stage, DSH_TAIL, &s->fphase, NULL);
    }
    DCHECK(hdr->stage == DSH_TAIL, "a §4.11.4 show machine resumed at a stage it does not have");
    rc = dialog_show_tail(ctx, hdr, s, cb_result, out_cb, out_argc);
    if (rc > 0) return rc;
    if (rc < 0) return JS_STEP_ABRUPT;
    *presult = JS_UNDEFINED;
    return JS_STEP_DONE;
}

/* Nothing beyond what the visit names. */
static void dialog_show_release(JSContext *ctx, void *st)
{
    (void)ctx;
    (void)st;
}

static const IdlStepDecl DIALOG_SHOW_DECL = {
    dialog_show_body, sizeof(DialogShowState), dialog_show_visit, dialog_show_release,
    "HTML §4.11.4 The dialog element's show() and showModal()", DIALOG_SHOW_STEPS,
    .catches_abrupt = 0, .unforkable = NULL
};

/* ---- close() and requestClose() ---- */

/* The FROM pair take the source after the result, both given (html_dialog_command_function). */
enum { M_CLOSE = 0, M_REQUEST_CLOSE, M_CLOSE_FROM, M_REQUEST_CLOSE_FROM };

#define DIALOG_MEMBER_STAGES(X) \
    X(DM_ENTER, "HTML §4.11.4 The dialog element's close()/requestClose() prologue: Web IDL §3.7.7 " \
                "Operations' brand check on the receiver and step 1's \"if returnValue is not given, then set " \
                "it to null\" — one local-name comparison and one §3.6 given-ness question, neither of which " \
                "runs the page's code") \
    X(DM_RUN,   "HTML §4.11.4 The dialog element's close() step 2 (\"close the dialog this with returnValue " \
                "and null\") or requestClose() step 2 (\"request to close the dialog this with returnValue " \
                "and null\") — one stage for either, because each delegate parks at its own rest points and " \
                "resumes at this one call site with this stage unmoved")
enum { IDL_STEP_STAGE_BASE(DIALOG_MEMBER_STAGES) DIALOG_MEMBER_STAGES(JS_STEP_STAGE_ENUM) };
static const char *const DIALOG_MEMBER_STEPS[] = { DIALOG_MEMBER_STAGES(JS_STEP_STAGE_LABEL) NULL };

typedef struct {
    JSValue         subject;    /* the dialog (owned) */
    JSValue         retval;     /* step 1's returnValue, JS_NULL when not given (owned) */
    JSValue         source;     /* the element that asked, or null (owned) */
    JSValue         watcher;    /* request to close the dialog's close watcher (owned) */
    DialogCloseRun *closing;    /* close()'s run (owned) */
    CloseWatcherRun run;        /* requestClose()'s run */
    uint8_t         rphase;     /* whether step 7's request has begun */
} DialogMemberState;

static void dialog_member_visit(JSContext *ctx, void *st, JSStepVisit *v)
{
    DialogMemberState *s = st;

    v->val(ctx, &s->subject);
    v->val(ctx, &s->retval);
    v->val(ctx, &s->source);
    v->val(ctx, &s->watcher);
    html_dialog_close_visit(ctx, &s->closing, v);
    close_watcher_run_visit(ctx, &s->run, v);
}

/* Request to close the dialog, with a null source, which is what its member passes. */
static int dialog_request_to_close_run(JSContext *ctx, JSStepHdr *hdr, DialogMemberState *s, JSValue in,
                                       JSValue **out_cb, int *out_argc)
{
    lxb_dom_element_t *el = dialog_elem_of(s->subject);
    JSContext *wctx;
    bool proceed = true;
    int rc;

    if (!s->rphase) {
        JS_FreeValue(ctx, in);
        in = JS_UNDEFINED;
        if (!dialog_has_open(el)) return 0;                                                   /* step 1 */
        wctx = dialog_document_realm(s->subject);                                             /* step 2 */
        if (!node_is_connected(node_of(s->subject)) || wctx == NULL || !document_fully_active(wctx))
            return 0;
        s->watcher = ds_get(ctx, s->subject, DS_CLOSE_WATCHER);
        DCHECK(JS_IsObject(s->watcher),                                                       /* step 3 */
               "§4.11.4's request to close the dialog step 3 asserts the dialog's close watcher is not null, "
               "and this open, connected dialog in a fully active document has none. THREE ENTRIES ESTABLISH "
               "one and between them they are meant to cover every edge that makes a dialog open AND "
               "connected: the `open` attribute's change steps (script adds the attribute to a connected "
               "element), the dialog HTML element insertion steps (an already-open element is inserted), and "
               "html_dialog_parsed's walk (a load's parse, which reaches neither hook because HTML §13.2.6 "
               "Tree construction writes past DOM §4.2.3's mutation algorithms). A null here names a FOURTH "
               "way for markup to become connected that runs none of the three — build the walk for that load "
               "path beside html_dialog_parsed rather than testing here, because §4.11.4 asserts at this step "
               "and a test would hide the missing hook from every other caller of the setup steps");
        ds_set(ctx, s->subject, DS_ENABLE_CW_REQ_CLOSE, JS_TRUE);                             /* step 4 */
        /* Steps 5 and 6. The close action reads both when it runs. */
        if (JS_IsNull(s->retval)) ds_clear(ctx, s->subject, DS_REQ_CLOSE_RETURN);             /* step 5 */
        else                      ds_set(ctx, s->subject, DS_REQ_CLOSE_RETURN,
                                         JS_DupValue(ctx, s->retval));
        if (JS_IsNull(s->source)) ds_clear(ctx, s->subject, DS_REQ_CLOSE_SOURCE);             /* step 6 */
        else                      ds_set(ctx, s->subject, DS_REQ_CLOSE_SOURCE, JS_DupValue(ctx, s->source));
        s->rphase = 1;
    }
    DCHECK(JS_IsObject(s->watcher), "§4.11.4's request to close the dialog resumed into step 7 with no close "
                                    "watcher — step 3 asserts one and step 7 is the only thing past it");
    wctx = dialog_document_realm(s->subject);
    DCHECK(wctx != NULL,
           "§4.11.4's request to close the dialog resumed into step 7 for a dialog whose node document stopped "
           "being any realm's active document across the request — §6.10.2's algorithms are stated over the "
           "watcher's Window and step 2 has already certified that document fully active");
    /* Step 7. The answer is dropped, since the member returns undefined. */
    rc = close_watcher_request_to_close_run(wctx, hdr, &s->run, s->watcher, /*requireHistory*/ false,
                                            in, &proceed, out_cb, out_argc);
    if (rc) return rc;
    /* Step 8, also after a request that was canceled. */
    ds_clear(ctx, s->subject, DS_ENABLE_CW_REQ_CLOSE);
    return 0;
}

static int dialog_member_body(JSContext *ctx, JSStepHdr *hdr, void *state, int argc, JSValueConst *argv,
                              JSValue cb_result, JSValue *presult, JSValue **out_cb, int *out_argc)
{
    DialogMemberState *s = state;
    int magic = idl_step_magic(hdr);
    int rc;

    if (hdr->stage == DM_ENTER) {
        JS_FreeValue(ctx, cb_result);
        cb_result = JS_UNDEFINED;
        /* Before anything can fail, since the teardown frees what the visit names. */
        s->subject = s->retval = s->source = s->watcher = JS_UNDEFINED;
        s->closing = NULL;
        close_watcher_run_init(&s->run);
        s->rphase = 0;
        if (!dialog_elem_of(hdr->this_val)) {
            JS_ThrowTypeError(ctx, "close()/requestClose() was called on something that is not a <dialog> "
                                   "element");
            return JS_STEP_ABRUPT;
        }
        s->subject = JS_DupValue(ctx, hdr->this_val);
        /* Step 1. An explicit undefined is not given either. */
        s->retval = idl_arg_given(argc, argv, 0) ? JS_DupValue(ctx, argv[0]) : JS_NULL;
        s->source = magic >= M_CLOSE_FROM ? JS_DupValue(ctx, argv[1]) : JS_NULL;
        DCHECK(JS_IsNull(s->retval) || JS_IsString(s->retval),
               "§4.11.4's close()/requestClose() reached step 2 with a returnValue that is neither null nor a "
               "string — the declaration types position 0 `optional DOMString`, so the conversion has already "
               "run the page's own toString and placed a string");
        STEP_GOTO(hdr->stage, DM_RUN, NULL);
    }
    DCHECK(hdr->stage == DM_RUN, "a §4.11.4 member resumed at a stage this machine does not have");
    if (magic == M_CLOSE || magic == M_CLOSE_FROM) {
        /* Step 2, or the close command, which passes the button. */
        rc = html_dialog_close_run(ctx, &s->closing, s->subject, s->retval, s->source, cb_result,
                                   out_cb, out_argc);
        if (rc > 0) return rc;
        if (rc < 0) return JS_STEP_ABRUPT;
        html_dialog_close_release(ctx, &s->closing);
    } else {
        rc = dialog_request_to_close_run(ctx, hdr, s, cb_result, out_cb, out_argc);
        if (rc > 0) return rc;
        if (rc < 0) return JS_STEP_ABRUPT;
    }
    *presult = JS_UNDEFINED;
    return JS_STEP_DONE;
}

static const IdlStepDecl DIALOG_MEMBER_DECL = {
    dialog_member_body, sizeof(DialogMemberState), dialog_member_visit, NULL,
    "HTML §4.11.4 The dialog element's close() and requestClose()", DIALOG_MEMBER_STEPS,
    .catches_abrupt = 0, .unforkable = NULL
};

/* ---- declare / install ---------------------------------------------------------------------------------------- */

static int g_id_command[DIALOG_COMMAND_N] = { -1, -1, -1 };

JSValue html_dialog_command_function(JSContext *ctx, DialogCommand command)
{
    static const char *const NAME[DIALOG_COMMAND_N] = { "close", "requestClose", "showModal" };
    JSValue fn;

    DCHECK(g_id_command[command] >= 0, "a dialog command was asked for before html_dialog_declare declared it");
    fn = idl_step_function(ctx, NAME[command], g_id_command[command]);
    CHECK(!JS_IsException(fn), "a dialog command could not be made for this realm");
    return fn;
}

void html_dialog_declare(JSContext *ctx)
{
    static const IdlArgType CLOSE_ARGS[1] = { IDL_DOMSTRING }, TWO_ANY[2] = { IDL_ANY, IDL_ANY };
    int i;

    DCHECK(g_id_return_value < 0, "html_dialog_declare ran twice — one instance is one agent");
    g_toggle_stepid = JS_RegisterStepDef(JS_GetRuntime(ctx), &js_dialog_toggle_def);
    CHECK(g_toggle_stepid >= 0, "§4.11.4's toggle task machine could not be registered with this runtime");
    for (i = 0; i < DS_SLOT_N; i++) {
        g_slot_key[i] = JS_NewPrivateSymbol(ctx, DS_SLOT_NAME[i]);
        CHECK(!JS_IsException(g_slot_key[i]), "a §4.11.4 dialog state slot key allocation failed");
        g_slot_atom[i] = JS_ValueToAtom(ctx, g_slot_key[i]);
        CHECK(g_slot_atom[i] != JS_ATOM_NULL, "a §4.11.4 dialog state slot key could not be interned");
    }
    /* The ToggleEvent interface, which popovers fire too. */
    toggle_event_init(ctx);
    g_id_return_value = idl_setter_id(ctx, IDL_DOMSTRING, false, js_dialog_set_return_value, 0);
    g_id_closed_by = idl_setter_id(ctx, IDL_DOMSTRING, false, js_dialog_set_closed_by, 0);
    /* The argument is optional: `d.close()` is legal. */
    g_id_close = idl_method_id_step(ctx, CLOSE_ARGS, 1, NULL, 0, &DIALOG_MEMBER_DECL, M_CLOSE);
    idl_optional_from(0);
    g_id_request_close = idl_method_id_step(ctx, CLOSE_ARGS, 1, NULL, 0, &DIALOG_MEMBER_DECL,
                                            M_REQUEST_CLOSE);
    idl_optional_from(0);
    g_id_show = idl_method_id_step(ctx, NULL, 0, NULL, 0, &DIALOG_SHOW_DECL, M_SHOW);
    g_id_show_modal = idl_method_id_step(ctx, NULL, 0, NULL, 0, &DIALOG_SHOW_DECL, M_SHOW_MODAL);
    g_id_command[DIALOG_COMMAND_CLOSE] = idl_method_id_step(ctx, TWO_ANY, 2, NULL, 0, &DIALOG_MEMBER_DECL,
                                                            M_CLOSE_FROM);
    g_id_command[DIALOG_COMMAND_REQUEST_CLOSE] = idl_method_id_step(ctx, TWO_ANY, 2, NULL, 0, &DIALOG_MEMBER_DECL,
                                                                    M_REQUEST_CLOSE_FROM);
    g_id_command[DIALOG_COMMAND_SHOW_MODAL] = idl_method_id_step(ctx, TWO_ANY, 2, NULL, 0, &DIALOG_SHOW_DECL,
                                                                 M_SHOW_MODAL_FROM);
}

void html_dialog_install(JSContext *ctx, JSValueConst dialog_proto)
{
    DCHECK(g_id_return_value >= 0, "§4.11.4's members were installed before they were declared");
    DCHECK(g_id_closed_by >= 0, "§4.11.4's `closedBy` was installed before html_dialog_declare minted its "
                                "setter id");
    DCHECK(JS_IsObject(dialog_proto), "the dialog members were installed with no HTMLDialogElement.prototype");
    DCHECK(g_id_close >= 0 && g_id_request_close >= 0,
           "§4.11.4's close()/requestClose() were installed before html_dialog_declare took their pool ids");
    DCHECK(g_id_show >= 0 && g_id_show_modal >= 0,
           "§4.11.4's show()/showModal() were installed before html_dialog_declare took their pool ids");
    idl_install_accessor(ctx, dialog_proto, "returnValue", js_dialog_get_return_value, 0, g_id_return_value);
    idl_install_accessor(ctx, dialog_proto, "closedBy", js_dialog_get_closed_by, 0, g_id_closed_by);
    idl_install_method(ctx, dialog_proto, "show", g_id_show);
    idl_install_method(ctx, dialog_proto, "showModal", g_id_show_modal);
    idl_install_method(ctx, dialog_proto, "close", g_id_close);
    idl_install_method(ctx, dialog_proto, "requestClose", g_id_request_close);
}

void html_dialog_free(JSRuntime *rt)
{
    toggle_event_free(rt);
    int i;

    for (i = 0; i < DS_SLOT_N; i++) {
        JS_FreeAtomRT(rt, g_slot_atom[i]);
        g_slot_atom[i] = JS_ATOM_NULL;
        JS_FreeValueRT(rt, g_slot_key[i]);
        g_slot_key[i] = JS_UNDEFINED;
    }
    g_toggle_stepid = -1;
    g_id_return_value = -1;
    g_id_closed_by = -1;
    g_id_close = -1;
    g_id_request_close = -1;
    g_id_show = -1;
    g_id_show_modal = -1;
    for (int c = 0; c < DIALOG_COMMAND_N; c++) g_id_command[c] = -1;
}
