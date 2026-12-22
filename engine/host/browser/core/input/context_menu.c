/* See context_menu.h. */
#include <stdlib.h>

#include "check.h"
#include "core/dom/document.h"
#include "core/dom/flat_tree.h"
#include "core/dom/node.h"
#include "core/dom/selection.h"
#include "core/editing/clipboard_commands.h"
#include "core/editing/editor.h"
#include "core/html/focus.h"
#include "core/html/hyperlink.h"
#include "core/html/parse_url.h"
#include "core/input/context_menu.h"
#include "core/json_buf.h"
#include "solver/engine.h"

/* The address of the hyperlink `target` is in, malloc'd, NULL for none. */
static char *link_of(JSContext *ctx, JSValueConst target)
{
    lxb_dom_node_t *n;
    size_t len = 0;
    const lxb_char_t *href;

    for (n = node_of(target); n != NULL; n = flat_tree_parent(n)) {
        JSValue el;
        bool link;

        if (n->type != LXB_DOM_NODE_TYPE_ELEMENT) continue;
        el = node_wrap(ctx, n);
        CHECK(!JS_IsException(el), "context menu: OOM wrapping an element");
        link = hyperlink_has_activation(ctx, el);
        JS_FreeValue(ctx, el);
        if (!link) continue;
        href = lxb_dom_element_get_attribute(lxb_dom_interface_element(n), (const lxb_char_t *)"href", 4, &len);
        return html_encoding_parse_and_serialize_url_of(n->owner_document, href != NULL ? (const char *)href : "", len);
    }
    return NULL;
}

/* Whether something the person could copy is selected, in `at`, where the keys go, or in the page. */
static bool something_selected(JSContext *ctx, JSValueConst at)
{
    JSValue text = JS_IsNull(at) || clipboard_commands_ignores(at, EDITOR_COPY) ? JS_UNDEFINED : clipboard_commands_selected(ctx, at);
    bool some = JS_IsString(text);
    SelectionPoints p;

    JS_FreeValue(ctx, text);
    return some || (selection_points(ctx, node_of(document_object(ctx)), &p) &&
                    (p.start_node != p.end_node || p.start != p.end));
}

static void field_bool(JsonBuf *b, const char *quoted_name_colon, bool v)
{
    json_buf_raw(b, ",");
    json_buf_key_(b, quoted_name_colon);
    json_buf_raw(b, v ? "true" : "false");
}

void context_menu_open(JSContext *ctx, JSValueConst target, double x, double y)
{
    JSValue at;
    JsonBuf b = { 0 };
    char *link, *record, *op;
    bool editable, selected;

    if (engine_session_forks() || !engine_presented() || !document_fully_active(ctx)) return;
    at = focus_key_event_target(ctx);
    editable = !JS_IsNull(at) && editor_edits(ctx, at);
    selected = something_selected(ctx, at);
    link = link_of(ctx, target);
    json_buf_raw(&b, "{");
    json_buf_printf(&b, "\"x\":%.17g,\"y\":%.17g,", x, y);
    json_buf_key(&b, "link");
    if (link != NULL) json_buf_str(&b, link);
    else json_buf_raw(&b, "null");
    field_bool(&b, "\"editable\":", editable);
    field_bool(&b, "\"canCut\":", editable && selected);
    field_bool(&b, "\"canCopy\":", selected);
    field_bool(&b, "\"canPaste\":", editable);
    field_bool(&b, "\"canUndo\":", !JS_IsNull(at) && editor_takes(ctx, at, EDITOR_UNDO));
    field_bool(&b, "\"canRedo\":", !JS_IsNull(at) && editor_takes(ctx, at, EDITOR_REDO));
    field_bool(&b, "\"canSelectAll\":", !JS_IsNull(at) && editor_takes(ctx, at, EDITOR_SELECT_ALL));
    json_buf_raw(&b, "}");
    record = json_buf_take(&b);
    {
        const char *const fields[] = { record };

        op = engine_notice_build("contextmenu", fields, 1);
    }
    engine_host_notify(ctx, op);
    free(op);
    free(record);
    free(link);
    JS_FreeValue(ctx, at);
}
