/* See clipboard_commands.h. The order and the values are Chrome 159.0.8154.112's. */
#include "check.h"
#include "core/clipboard/data_transfer.h"
#include "core/clipboard/system_clipboard.h"
#include "core/dom/document.h"
#include "core/dom/flat_tree.h"
#include "core/dom/node.h"
#include "core/dom/selection.h"
#include "core/editing/clipboard_commands.h"
#include "core/editing/editing_text.h"
#include "core/editing/editor.h"
#include "core/events/clipboard_event.h"
#include "core/html/global_attributes.h"
#include "core/html/html_form.h"

enum { CC_BEGIN = 0, CC_READ, CC_BEFORE, CC_EVENT, CC_PAGE };

void clipboard_commands_init(ClipboardCommandRun *r)
{
    int k;

    r->ev = r->data = r->text = r->page.acc = JS_UNDEFINED;
    STEP_CB_FOREACH(r->cb, k) r->cb[k] = JS_UNDEFINED;
}

void clipboard_commands_visit(JSContext *ctx, ClipboardCommandRun *r, JSStepVisit *v)
{
    int k;

    v->val(ctx, &r->ev);
    v->val(ctx, &r->data);
    v->val(ctx, &r->text);
    inner_text_run_visit(ctx, &r->page, v);
    STEP_CB_FOREACH(r->cb, k) v->val(ctx, &r->cb[k]);
}

bool clipboard_commands_is(EditorCommand c) { return c >= EDITOR_COPY && c <= EDITOR_PASTE_GLOBAL_SELECTION; }

bool clipboard_commands_ignores(JSValueConst el, EditorCommand c)
{
    return (c == EDITOR_COPY || c == EDITOR_CUT) && html_form_input_state(node_of(el)) == INPUT_STATE_PASSWORD;
}

JSValue clipboard_commands_target(JSContext *ctx, JSValueConst el)
{
    SelectionPoints p;
    JSValue at;

    if (editing_text_is(ctx, el) || !selection_points(ctx, node_of(document_object(ctx)), &p)) return JS_DupValue(ctx, el);
    /* A caret the focus is not at is hidden, and is no selection. */
    if (p.start_node == p.end_node && p.start == p.end && !node_is_inclusive_ancestor(node_of(el), p.start_node))
        return JS_DupValue(ctx, el);
    at = node_wrap(ctx, p.start_node->type == LXB_DOM_NODE_TYPE_ELEMENT ? p.start_node : flat_tree_parent(p.start_node));
    CHECK(!JS_IsException(at), "clipboard commands: OOM wrapping an event's target");
    return at;
}

/* Whether what is selected in the page can be edited there. */
static bool cc_page_edits(JSContext *ctx)
{
    SelectionPoints p;

    return selection_points(ctx, node_of(document_object(ctx)), &p) && html_editing_host_of(p.start_node) != NULL;
}

JSValue clipboard_commands_selected(JSContext *ctx, JSValueConst target)
{
    JSValue text = JS_UNDEFINED;
    EditingText t;

    if (!editing_text_is(ctx, target)) return text;
    editing_text_open(ctx, target, &t);
    if (t.at.start != t.at.end) text = JS_NewStringUTF16(ctx, t.s + t.at.start, t.at.end - t.at.start);
    editing_text_close(ctx, &t);
    CHECK(!JS_IsException(text), "clipboard commands: OOM reading a selection");
    return text;
}

/* Fires `type` over a store of `text` (data_transfer_new_for_clipboard's): a request while the listeners run, then 0 with
   its data store closed into `*held` and `*data` (owned). */
static int cc_fire(JSContext *ctx, ClipboardCommandRun *r, JSValueConst target, const char *type, JSValueConst text,
                   JSValue *in, bool *not_canceled, bool *held, JSValue *data, JSValue **out_cb, int *out_argc)
{
    JSValue v = *in;
    int rc;

    *in = JS_UNDEFINED;
    if (JS_IsUndefined(r->ev)) {
        r->data = data_transfer_new_for_clipboard(ctx, text);
        r->ev = clipboard_event_new_to_fire(ctx, type, r->data);
    }
    rc = event_target_fire_run(ctx, &r->fphase, STEP_CB(r->cb), target, r->ev, JS_UNDEFINED, v, not_canceled, out_cb,
                               out_argc);
    if (rc > 0) return rc;
    *held = data_transfer_close(ctx, r->data, data);
    JS_FreeValue(ctx, r->ev);
    JS_FreeValue(ctx, r->data);
    r->ev = r->data = JS_UNDEFINED;
    return 0;
}

int clipboard_commands_run(JSContext *ctx, JSStepHdr *hdr, ClipboardCommandRun *r, JSValueConst target, EditorCommand c, JSValue in,
                           bool *edits, JSValue *text, JSValue **out_cb, int *out_argc)
{
    bool paste = c != EDITOR_COPY && c != EDITOR_CUT, not_canceled = true, held = false;
    JSValue data = JS_UNDEFINED;
    size_t n = 0;
    const char *s;
    int rc;

    *edits = false;
    *text = JS_UNDEFINED;
    if (r->stage == CC_BEGIN) r->stage = paste ? CC_READ : CC_BEFORE;
    if (r->stage == CC_READ) {
        JS_FreeValue(ctx, in);
        in = JS_UNDEFINED;
        if ((rc = system_clipboard_read_text_run(ctx, c == EDITOR_PASTE_GLOBAL_SELECTION ? SYSTEM_CLIPBOARD_PRIMARY
                                                                                    : SYSTEM_CLIPBOARD_STANDARD, &r->req, &r->text))) return rc;
        s = JS_ToCStringLen(ctx, &n, r->text);
        CHECK(s != NULL, "clipboard commands: a pasted text could not be read");
        JS_FreeCString(ctx, s);
        if (n == 0) {
            JS_FreeValue(ctx, r->text);
            r->text = JS_NULL;
        }
        r->stage = CC_EVENT;
    }
    if (r->stage == CC_BEFORE) {
        /* beforecut is asked where there is something to edit, and neither event's answer changes what follows. */
        if (c == EDITOR_COPY || editing_text_is(ctx, target) || cc_page_edits(ctx)) {
            if ((rc = cc_fire(ctx, r, target, c == EDITOR_COPY ? "beforecopy" : "beforecut", JS_UNDEFINED, &in, NULL, &held,
                              &data, out_cb, out_argc)))
                return rc;
            JS_FreeValue(ctx, data);
        }
        r->stage = CC_EVENT;
    }
    if (r->stage == CC_PAGE) {
        SelectionPoints p;

        JS_FreeValue(ctx, in);
        if (selection_points(ctx, node_of(document_object(ctx)), &p)) {
            if ((rc = inner_text_selection_run(ctx, hdr, &r->page, &p, &data))) return rc;
            system_clipboard_write_text(ctx, SYSTEM_CLIPBOARD_STANDARD, data);
            JS_FreeValue(ctx, data);
            *edits = c == EDITOR_CUT;
        }
        r->stage = CC_BEGIN;
        return 0;
    }
    DCHECK(r->stage == CC_EVENT, "a clipboard command resumed at a stage it does not have");
    rc = cc_fire(ctx, r, target, c == EDITOR_COPY ? "copy" : c == EDITOR_CUT ? "cut" : "paste",
                 paste ? (JSValueConst)r->text : JS_UNDEFINED, &in, &not_canceled, &held, &data, out_cb, out_argc);
    if (rc) return rc;
    r->stage = CC_BEGIN;
    JS_FreeValue(ctx, in);
    if (paste) {
        *edits = not_canceled && JS_IsString(r->text);
        if (*edits) *text = JS_DupValue(ctx, r->text);
        JS_FreeValue(ctx, r->text);
        r->text = JS_UNDEFINED;
    } else {
        /* A canceled event's store is what is copied, where the page put something in it (§8.1 The copy action). */
        if (not_canceled) {
            JS_FreeValue(ctx, data);
            data = document_fully_active(ctx) ? clipboard_commands_selected(ctx, target) : JS_UNDEFINED;
            *edits = c == EDITOR_CUT && !JS_IsUndefined(data);
            if (document_fully_active(ctx) && !editing_text_is(ctx, target) && (c == EDITOR_COPY || cc_page_edits(ctx))) {
                SelectionPoints p;

                /* A copy of nothing leaves the clipboard as it is. */
                if (selection_points(ctx, node_of(document_object(ctx)), &p) &&
                    (p.start_node != p.end_node || p.start != p.end)) {
                    r->stage = CC_PAGE;
                    return JS_STEP_YIELD;
                }
            }
        }
        if (JS_IsString(data)) system_clipboard_write_text(ctx, SYSTEM_CLIPBOARD_STANDARD, data);
    }
    JS_FreeValue(ctx, data);
    return 0;
}
