/* See clipboard_commands.h. The order and the values are Chrome 159.0.8154.112's. */
#include "check.h"
#include "core/clipboard/data_transfer.h"
#include "core/clipboard/system_clipboard.h"
#include "core/dom/document.h"
#include "core/dom/node.h"
#include "core/editing/clipboard_commands.h"
#include "core/editing/editing_text.h"
#include "core/editing/editor.h"
#include "core/events/clipboard_event.h"
#include "core/html/html_form.h"

enum { CC_BEGIN = 0, CC_READ, CC_BEFORE, CC_EVENT };

void clipboard_commands_init(ClipboardCommandRun *r)
{
    int k;

    r->ev = r->data = r->text = JS_UNDEFINED;
    STEP_CB_FOREACH(r->cb, k) r->cb[k] = JS_UNDEFINED;
}

void clipboard_commands_visit(JSContext *ctx, ClipboardCommandRun *r, JSStepVisit *v)
{
    int k;

    v->val(ctx, &r->ev);
    v->val(ctx, &r->data);
    v->val(ctx, &r->text);
    STEP_CB_FOREACH(r->cb, k) v->val(ctx, &r->cb[k]);
}

bool clipboard_commands_is(EditorCommand c) { return c >= EDITOR_COPY && c <= EDITOR_PASTE_AND_MATCH_STYLE; }

bool clipboard_commands_ignores(JSValueConst el, EditorCommand c)
{
    return (c == EDITOR_COPY || c == EDITOR_CUT) && html_form_input_state(node_of(el)) == INPUT_STATE_PASSWORD;
}

/* The selected text of `target`, a string, JS_UNDEFINED where nothing is selected. Owned. */
static JSValue cc_selected(JSContext *ctx, JSValueConst target)
{
    JSValue text = JS_UNDEFINED;
    EditingText t;

    if (!editor_takes(ctx, target, EDITOR_SELECT_ALL)) return text;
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

int clipboard_commands_run(JSContext *ctx, ClipboardCommandRun *r, JSValueConst target, EditorCommand c, JSValue in,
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
        if ((rc = system_clipboard_read_text_run(ctx, &r->req, &r->text))) return rc;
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
        if (c == EDITOR_COPY || editor_takes(ctx, target, EDITOR_SELECT_ALL)) {
            if ((rc = cc_fire(ctx, r, target, c == EDITOR_COPY ? "beforecopy" : "beforecut", JS_UNDEFINED, &in, NULL, &held,
                              &data, out_cb, out_argc)))
                return rc;
            JS_FreeValue(ctx, data);
        }
        r->stage = CC_EVENT;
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
            data = document_fully_active(ctx) ? cc_selected(ctx, target) : JS_UNDEFINED;
            *edits = c == EDITOR_CUT && !JS_IsUndefined(data);
        }
        if (JS_IsString(data)) system_clipboard_write_text(ctx, data);
    }
    JS_FreeValue(ctx, data);
    return 0;
}
