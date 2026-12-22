/* See primary_selection.h. */
#include "check.h"
#include "core/clipboard/system_clipboard.h"
#include "core/dom/document.h"
#include "core/dom/node.h"
#include "core/dom/selection.h"
#include "core/editing/clipboard_commands.h"
#include "core/editing/primary_selection.h"
#include "solver/engine.h"

void primary_selection_init(PrimarySelectionRun *r) { r->page.acc = JS_UNDEFINED; }

void primary_selection_visit(JSContext *ctx, PrimarySelectionRun *r, JSStepVisit *v) { inner_text_run_visit(ctx, &r->page, v); }

int primary_selection_run(JSContext *ctx, JSStepHdr *hdr, PrimarySelectionRun *r, JSValueConst control)
{
    SelectionPoints p;
    JSValue text;
    int rc;

    if (engine_session_forks() || !document_fully_active(ctx)) return 0;
    if (JS_IsNull(control)) {
        if (!selection_points(ctx, node_of(document_object(ctx)), &p) || (p.start_node == p.end_node && p.start == p.end)) return 0;
        if ((rc = inner_text_selection_run(ctx, hdr, &r->page, &p, &text))) return rc;
    } else {
        text = clipboard_commands_selected(ctx, control);
        if (JS_IsUndefined(text)) return 0;
    }
    system_clipboard_write_text(ctx, SYSTEM_CLIPBOARD_PRIMARY, text);
    JS_FreeValue(ctx, text);
    return 0;
}
