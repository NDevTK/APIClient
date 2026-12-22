/* See editing_text.h. */
#include <stdlib.h>

#include "check.h"
#include "core/dom/node.h"
#include "core/editing/editing_text.h"
#include "core/html/html_form.h"

bool editing_text_is(JSContext *ctx, JSValueConst el)
{
    lxb_dom_node_t *n = node_of(el);

    return n != NULL && n->type == LXB_DOM_NODE_TYPE_ELEMENT &&
           (html_form_is_textarea(n) || text_control_selection_has_cursor(n)) && !html_form_control_is_disabled(ctx, el);
}

void editing_text_open(JSContext *ctx, JSValueConst el, EditingText *t)
{
    t->string = text_control_selection_text(ctx, el);
    t->s = JS_ToCStringLenUTF16(ctx, &t->n, t->string);
    CHECK(t->s != NULL, "editor: a control's text could not be read in code units");
    t->masked = NULL;
    if (html_form_input_state(node_of(el)) == INPUT_STATE_PASSWORD) {
        t->masked = malloc((t->n + 1) * sizeof *t->masked);
        CHECK(t->masked != NULL, "editor: OOM masking a password");
        for (size_t i = 0; i < t->n; i++) t->masked[i] = 0x2022;
    }
    text_control_selection_caret(ctx, el, &t->at);
    DCHECKF(t->at.start <= t->at.end && t->at.end <= t->n, "a control's selection ends at %u of %zu code units", t->at.end,
            t->n);
}

void editing_text_close(JSContext *ctx, EditingText *t)
{
    free(t->masked);
    JS_FreeCStringUTF16(ctx, t->s);
    JS_FreeValue(ctx, t->string);
}

size_t editing_text_focus(const EditingText *t) { return t->at.backward ? t->at.start : t->at.end; }

size_t editing_text_code_points(const EditingText *t, size_t units)
{
    size_t n = 0;

    for (size_t i = 0; i < units; i++)
        if (i == 0 || t->s[i] < 0xDC00 || t->s[i] > 0xDFFF || t->s[i - 1] < 0xD800 || t->s[i - 1] > 0xDBFF) n++;
    return n;
}

size_t editing_text_code_units(const EditingText *t, size_t code_points)
{
    size_t i = 0;

    for (; code_points > 0 && i < t->n; code_points--)
        i += t->s[i] >= 0xD800 && t->s[i] <= 0xDBFF && i + 1 < t->n && t->s[i + 1] >= 0xDC00 && t->s[i + 1] <= 0xDFFF ? 2 : 1;
    return i;
}

size_t editing_text_line_of(const LineBoxSequenceLine *v, size_t n, size_t at, bool upstream)
{
    size_t i;

    for (i = 0; i + 1 < n; i++)
        if (at < v[i].to || (at == v[i].to && (v[i].broken || upstream))) break;
    return i;
}
