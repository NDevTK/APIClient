/* A form control's shown text — see control_text.h. */
#include <math.h>
#include <stdlib.h>
#include <string.h>

#include <lexbor/core/base.h>
#include <lexbor/html/html.h>

#include "check.h"
#include "quickjs.h"
#include "core/css/css_computed_value.h"
#include "core/dom/document.h"
#include "core/dom/node.h"
#include "core/html/focus.h"
#include "core/html/html_form.h"
#include "core/html/html_option.h"
#include "core/html/html_select.h"
#include "core/html/text_control_selection.h"
#include "core/layout/control_text.h"
#include "core/layout/layout_job.h"
#include "core/layout/layout_text_control.h"
#include "core/layout/layout_theme.h"
#include "core/layout/layout_unit.h"
#include "solver/concolic.h"

struct ControlText {
    const lxb_dom_element_t *el;
    size_t                   len;
    bool                     placeholder;
    lxb_char_t               bytes[];
};

ControlTextKind control_text_kind(lxb_dom_element_t *el)
{
    lxb_dom_node_t *n = lxb_dom_interface_node(el);

    if (n->ns != LXB_NS_HTML) return CONTROL_TEXT_NONE;
    if (lxb_html_tree_node_is(n, LXB_TAG_TEXTAREA)) return CONTROL_TEXT_AREA;
    if (lxb_html_tree_node_is(n, LXB_TAG_SELECT))
        return layout_theme_select_uses_menu_list(el) ? CONTROL_TEXT_MENU_LIST : CONTROL_TEXT_NONE;
    if (!lxb_html_tree_node_is(n, LXB_TAG_INPUT)) return CONTROL_TEXT_NONE;
    switch (html_form_input_state(n)) {
    case INPUT_STATE_TEXT: case INPUT_STATE_SEARCH: case INPUT_STATE_TEL: case INPUT_STATE_URL:
    case INPUT_STATE_EMAIL: case INPUT_STATE_PASSWORD: case INPUT_STATE_NUMBER:
        return CONTROL_TEXT_FIELD;
    default:
        return CONTROL_TEXT_NONE;
    }
}

/* ---- the text ------------------------------------------------------------------------------------------------- */

typedef struct { lxb_char_t *s; size_t n, cap; } CtBytes;

static void ct_add(CtBytes *b, const void *s, size_t n)
{
    if (b->n + n > b->cap) {
        b->cap = (b->n + n) * 2;
        b->s = lexbor_realloc(b->s, b->cap);
        CHECK(b->s != NULL, "a control's text could not be allocated");
    }
    if (n) memcpy(b->s + b->n, s, n);
    b->n += n;
}

/* The control's value, or its example where it is unknown; nothing for an unknown with none. */
static void ct_value(JSContext *ctx, lxb_dom_element_t *el, CtBytes *out)
{
    JSValue v = html_form_shown_value(ctx, el), example;
    const char *s;
    size_t len = 0;

    if (concolic_is(v)) {
        example = concolic_example(ctx, v);
        JS_FreeValue(ctx, v);
        v = JS_IsString(example) ? example : JS_UNDEFINED;
        if (JS_IsUndefined(v)) JS_FreeValue(ctx, example);
    }
    if (JS_IsUndefined(v)) return;
    s = JS_ToCStringLen(ctx, &len, v);
    CHECK(s != NULL, "a control's value could not be read back");
    ct_add(out, s, len);
    JS_FreeCString(ctx, s);
    JS_FreeValue(ctx, v);
}

lxb_char_t *control_shown_value(lxb_dom_element_t *el, size_t *len)
{
    JSContext *ctx = document_active_realm_of(lxb_dom_interface_node(lxb_dom_interface_node(el)->owner_document));
    CtBytes b = { NULL, 0, 0 };

    if (ctx != NULL) ct_value(ctx, el, &b);
    ct_add(&b, "", 1);
    *len = b.n - 1;
    return b.s;
}

/* `-webkit-text-security: disc` over the password: a U+2022 for each code point. */
static void ct_obscure(CtBytes *b)
{
    CtBytes dots = { NULL, 0, 0 };
    size_t i;

    for (i = 0; i < b->n; i++)
        if ((b->s[i] & 0xc0) != 0x80) ct_add(&dots, "\xe2\x80\xa2", 3);
    lexbor_free(b->s);
    *b = dots;
}

/* An input's placeholder has its newlines stripped (HTML §4.10.5.3.10); a textarea's keeps them. */
static void ct_placeholder(lxb_dom_element_t *el, ControlTextKind kind, CtBytes *out)
{
    size_t len = 0, i;
    const lxb_char_t *v = lxb_dom_element_get_attribute(el, (const lxb_char_t *)"placeholder", 11, &len);

    for (i = 0; v != NULL && i < len; i++) {
        if (v[i] == '\r' && (kind == CONTROL_TEXT_FIELD || (i + 1 < len && v[i + 1] == '\n'))) continue;
        if (v[i] == '\n' && kind == CONTROL_TEXT_FIELD) continue;
        ct_add(out, v[i] == '\r' ? (const lxb_char_t *)"\n" : &v[i], 1);
    }
}

/* The label of the option a drop-down box shows, the last whose selectedness is true, or where the selectedness setting
   algorithm (HTML §4.10.7) has not been asked yet, the first enabled option it would select. */
static void ct_selected_label(lxb_dom_element_t *el, CtBytes *out)
{
    lxb_dom_node_t *select = lxb_dom_interface_node(el), *n = NULL, *enabled = NULL, *o = NULL;
    size_t len = 0;
    const lxb_char_t *label;
    HtmlOptionText t;

    while ((o = html_form_option_list_walk_next(select, o)) != NULL) {
        if (!html_option_is(o)) continue;
        if (html_option_selectedness(lxb_dom_interface_element(o))) n = o;
        if (enabled == NULL && !html_option_is_disabled(o)) enabled = o;
    }
    if (n == NULL && !html_select_shows_none(select)) n = enabled;
    if (n == NULL) return;
    label = lxb_dom_element_get_attribute(lxb_dom_interface_element(n), (const lxb_char_t *)"label", 5, &len);
    if (label != NULL && len != 0) {
        ct_add(out, label, len);
        return;
    }
    html_option_text_begin(&t, n);
    while (!html_option_text_done(&t)) html_option_text_step(&t);
    label = (const lxb_char_t *)html_option_text_result(&t, &len);
    ct_add(out, label, len);
    html_option_text_release(&t);
}

static struct ControlText *ct_read(lxb_dom_element_t *el)
{
    ControlTextKind kind = control_text_kind(el);
    JSContext *ctx = document_active_realm_of(lxb_dom_interface_node(lxb_dom_interface_node(el)->owner_document));
    CtBytes b = { NULL, 0, 0 };
    struct ControlText *t;
    bool placeholder = false;

    DCHECK(kind != CONTROL_TEXT_NONE, "a control's text was asked of an element that shows none");
    if (kind == CONTROL_TEXT_MENU_LIST) {
        ct_selected_label(el, &b);
    } else {
        if (ctx != NULL) ct_value(ctx, el, &b);
        if (b.n == 0) {
            ct_placeholder(el, kind, &b);
            placeholder = b.n != 0;
        } else if (kind == CONTROL_TEXT_FIELD &&
                   html_form_input_state(lxb_dom_interface_node(el)) == INPUT_STATE_PASSWORD) {
            ct_obscure(&b);
        }
    }
    t = lexbor_malloc(sizeof *t + b.n + 1);
    CHECK(t != NULL, "a control's text could not be allocated");
    t->el = el;
    t->len = b.n;
    t->placeholder = placeholder;
    if (b.n) memcpy(t->bytes, b.s, b.n);
    t->bytes[b.n] = '\0';
    lexbor_free(b.s);
    return t;
}

/* ---- the job's record --------------------------------------------------------------------------------------- */

void control_text_record_release(ControlTextRecord *r)
{
    size_t i;

    for (i = 0; i < r->cap; i++) lexbor_free(r->slot[i]);
    lexbor_free(r->slot);
    memset(r, 0, sizeof *r);
}

static struct ControlText **ct_slot(const ControlTextRecord *r, const lxb_dom_element_t *el)
{
    size_t i = ((uintptr_t)el >> 4) * 0x9E3779B1u & (r->cap - 1);

    while (r->slot[i] != NULL && r->slot[i]->el != el) i = (i + 1) & (r->cap - 1);
    return &r->slot[i];
}

static const struct ControlText *ct_of(lxb_dom_element_t *el)
{
    ControlTextRecord *r = layout_job_control_texts();
    struct ControlText **at;
    LayoutJobCommit commit;
    ControlTextRecord grown;
    size_t i;

    DCHECK(r != NULL, "a control's text was asked with no layout job held to keep it");
    if (r->cap != 0 && *(at = ct_slot(r, el)) != NULL) return *at;
    layout_job_commit_begin(&commit, NULL, NULL);
    if ((r->n + 1) * 2 > r->cap) {
        grown = (ControlTextRecord){ NULL, r->cap ? r->cap * 2 : 8, r->n };
        grown.slot = lexbor_calloc(grown.cap, sizeof *grown.slot);
        CHECK(grown.slot != NULL, "a layout job's control texts could not be allocated");
        for (i = 0; i < r->cap; i++)
            if (r->slot[i] != NULL) *ct_slot(&grown, r->slot[i]->el) = r->slot[i];
        lexbor_free(r->slot);
        *r = grown;
    }
    at = ct_slot(r, el);
    *at = ct_read(el);
    r->n++;
    layout_job_commit_end(&commit);
    return *at;
}

const lxb_char_t *control_text(lxb_dom_element_t *el, size_t *len)
{
    const struct ControlText *t = ct_of(el);

    DCHECK(len != NULL, "a control's text was asked with nowhere for its length");
    *len = t->len;
    return t->bytes;
}

bool control_text_is_placeholder(lxb_dom_element_t *el)
{
    ControlTextKind kind = control_text_kind(el);

    return kind != CONTROL_TEXT_NONE && kind != CONTROL_TEXT_MENU_LIST && ct_of(el)->placeholder;
}

/* ---- the caret and the geometry ------------------------------------------------------------------------------- */

/* The code points of the shown text before the offset `at` of the value, in code units. */
static size_t ct_code_points(const struct ControlText *t, uint32_t at)
{
    uint32_t units = 0;
    size_t n = 0, i;

    for (i = 0; i < t->len && units < at; i++) {
        /* One of four bytes is two code units; a password's dots are one a code point of its value, whose units past the
           BMP its caret counts as one here. */
        if ((t->bytes[i] & 0xc0) == 0x80) continue;
        units += t->bytes[i] >= 0xf0 ? 2 : 1;
        n++;
    }
    return n;
}

/* Whether `el` is a text control that has the focus. */
static bool ct_focused(JSContext *ctx, lxb_dom_element_t *el)
{
    lxb_dom_node_t *n = lxb_dom_interface_node(el);
    ControlTextKind kind = control_text_kind(el);
    bool unused = false;

    return (kind == CONTROL_TEXT_FIELD || kind == CONTROL_TEXT_AREA) && focus_element_has_the_focus(ctx, n) &&
           !html_element_actually_disabled(ctx, n, &unused);
}

bool control_text_has_focus(lxb_dom_element_t *el)
{
    lxb_dom_node_t *n = lxb_dom_interface_node(el);

    return ct_focused(document_realm_of(lxb_dom_interface_node(n->owner_document)), el);
}

bool control_text_caret(JSContext *ctx, lxb_dom_element_t *el, size_t *at, bool *upstream)
{
    const struct ControlText *t;
    uint32_t start, end;

    if (!ct_focused(ctx, el) || lxb_dom_element_has_attribute(el, (const lxb_char_t *)"readonly", 8)) return false;
    text_control_selection_offsets(ctx, el, &start, &end);
    if (start != end) return false;
    *upstream = text_control_selection_upstream(ctx, el);
    t = ct_of(el);
    *at = t->placeholder ? 0 : ct_code_points(t, end);
    return true;
}

bool control_text_selected(JSContext *ctx, lxb_dom_element_t *el, size_t *from, size_t *to)
{
    const struct ControlText *t;
    uint32_t start, end;

    if (!ct_focused(ctx, el)) return false;
    text_control_selection_offsets(ctx, el, &start, &end);
    t = ct_of(el);
    if (start == end || t->placeholder) return false;
    *from = ct_code_points(t, start);
    *to = ct_code_points(t, end);
    return true;
}

bool control_text_offset_ask(lxb_dom_element_t *el, bool vertical, CssPx *out)
{
    ControlTextKind kind = control_text_kind(el);
    CssPx baseline, a, d, lead, half;

    *out = css_px(0.0);
    if (kind == CONTROL_TEXT_NONE || kind == CONTROL_TEXT_AREA) return true;
    if (!vertical) {
        /* LayoutThemeDefault::PopupInternalPaddingStart. */
        if (kind == CONTROL_TEXT_MENU_LIST && layout_theme_effective_appearance(el) != LAYOUT_THEME_APPEARANCE_NONE)
            *out = css_px(4.0);
        if (kind == CONTROL_TEXT_FIELD)
            *out = css_px(-text_control_selection_inner_scroll(document_realm_of(lxb_dom_interface_node(el)), el));
        return true;
    }
    /* From the baseline the control states to the one its text's line has in a line box of the control's own line height,
       whose half-leading is floored (core/layout/line_box.c). */
    if (!layout_text_control_baseline_ask(el)) return false;
    if (!layout_text_control_baseline(el, &baseline)) return true;
    a = css_font_ascent_px(el);
    d = css_font_descent_px(el);
    lead = css_px_sub(css_used_line_height_px(el), css_px_add(a, d));
    half = css_px_atom("Blink CalculateLeadingSpace: floor(leading / 2)", &lead, 1, floor(lead.px / 2.0));
    *out = css_px_sub(baseline, css_px_add(a, half));
    return true;
}
