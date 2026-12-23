/* See core/html/inner_text.h. */
#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>
#include <stdlib.h>
#include <string.h>

#include <lexbor/dom/dom.h>
#include <lexbor/encoding/decode.h>
#include <lexbor/html/html.h>

#include "check.h"
#include "quickjs.h"
#include "quickjs-step.h"
#include "core/agent_state.h"
#include "core/animation/style_change_event.h"
#include "core/css/css_computed_value.h"
#include "core/css/css_style_declaration.h"
#include "core/display_lock/display_lock.h"
#include "core/dom/element.h"
#include "core/dom/element_view.h"
#include "core/dom/flat_tree.h"
#include "core/dom/node.h"
#include "core/dom/text_content.h"
#include "core/editing/page_place.h"
#include "core/html/html_element.h"
#include "core/html/html_option.h"
#include "core/html/html_script.h"
#include "core/html/inner_text.h"
#include "core/html/trusted_type.h"
#include "core/html/trusted_types.h"
#include "core/idl_args.h"
#include "core/layout/block_flow.h"
#include "core/layout/box_tree.h"
#include "core/layout/layout_job.h"
#include "core/layout/phrasing_break.h"
#include "core/layout/replaced_element.h"
#include "core/layout/table_box.h"
#include "core/layout/text_transform.h"
#include "core/layout/white_space.h"
#include "core/loader/data_block.h"
#include "core/svg/svg_geometry.h"
#include "core/timing/thread_work.h"
#include "solver/concolic.h"
#include "solver/dom_cow.h"
#include "solver/rest_unit.h"

static int g_id_get = -1, g_id_get_script = -1, g_id_set_inner = -1, g_id_set_outer = -1, g_id_set_script = -1;

/* ---- the get the text steps ------------------------------------------------------------------------------- */

typedef InnerTextItem ItText;
typedef InnerTextRun ItState;

static void it_visit(JSContext *ctx, void *st, JSStepVisit *v)
{
    ItState *s = st;

    v->cache(ctx, (void **)&s->walk, style_change_walk_destroy);
    v->tree(ctx, (void **)&s->job, NULL, 0, &layout_job_step_ops);
    v->buf(ctx, (void **)&s->out, s->out_cap);
    v->buf(ctx, (void **)&s->texts, s->texts_cap * sizeof *s->texts);
    v->buf(ctx, (void **)&s->tab, s->tab_cap * sizeof *s->tab);
    v->buf(ctx, (void **)&s->bytes, s->bytes_cap);
    v->val(ctx, &s->acc);
}

/* The state's buffers are the runtime's, since a fork copies them with js_malloc. */
static void it_append(JSContext *ctx, char **buf, size_t *n, size_t *cap, const char *data, size_t len)
{
    if (*n + len > *cap) {
        size_t want = *cap ? *cap * 2 : 256;
        char *p;

        while (want < *n + len) want *= 2;
        p = js_realloc(ctx, *buf, want);
        CHECK(p != NULL, "innerText could not grow its text");
        *buf = p;
        *cap = want;
    }
    memcpy(*buf + *n, data, len);
    *n += len;
}

static size_t it_slot(const ItState *s, const lxb_dom_node_t *n)
{
    size_t i = ((size_t)(uintptr_t)n >> 4) * (size_t)0x9E3779B1u & (s->tab_cap - 1);

    while (s->tab[i] != 0 && s->texts[s->tab[i] - 1].node != n) i = (i + 1) & (s->tab_cap - 1);
    return i;
}

static const ItText *it_find(const ItState *s, const lxb_dom_node_t *n)
{
    size_t i;

    if (s->tab_cap == 0) return NULL;
    i = it_slot(s, n);
    return s->tab[i] ? &s->texts[s->tab[i] - 1] : NULL;
}

static void it_open_text(JSContext *ctx, ItState *s, const lxb_dom_node_t *n)
{
    DCHECK(it_find(s, n) == NULL, "a Text node's inline formatting context was processed twice");
    if (s->texts_n == s->texts_cap) {
        size_t cap = s->texts_cap ? s->texts_cap * 2 : 32;

        s->texts = js_realloc(ctx, s->texts, cap * sizeof *s->texts);
        CHECK(s->texts != NULL, "innerText could not grow its text records");
        s->texts_cap = cap;
    }
    if ((s->texts_n + 1) * 2 > s->tab_cap) {
        size_t cap = s->tab_cap ? s->tab_cap * 2 : 64;

        js_free(ctx, s->tab);
        s->tab = js_mallocz(ctx, cap * sizeof *s->tab);
        CHECK(s->tab != NULL, "innerText could not grow its index");
        s->tab_cap = cap;
        for (size_t i = 0; i < s->texts_n; i++) s->tab[it_slot(s, s->texts[i].node)] = (uint32_t)i + 1;
    }
    s->texts[s->texts_n] = (ItText){ n, s->bytes_n, 0 };
    s->tab[it_slot(s, n)] = (uint32_t)++s->texts_n;
}

/* ---- one inline formatting context's text ----- */

/* Whether `el` renders its own content and never its children: a replaced element, or an `audio`, whose fallback
   content HTML §4.8.9 "The audio element" gives to user agents without audio alone. */
static bool it_renders_no_children(lxb_dom_element_t *el)
{
    return replaced_element_is(el) || lxb_html_tree_node_is(lxb_dom_interface_node(el), LXB_TAG_AUDIO);
}

/* An inline box, whose children are in its parent's inline formatting context: CSS 2.2 §9.2.2's "non-replaced
   element with a 'display' value of 'inline'". An SVG `text` opens a context of its own (SVG 2 §11.1). */
static bool it_is_inline_box(lxb_dom_element_t *el)
{
    CssDisplay d;

    if (lxb_dom_interface_node(el)->ns == LXB_NS_SVG && svg_geometry_name_is(el, "text")) return false;
    if (it_renders_no_children(el)) return false;
    d = css_computed_display(el);
    return d.kind == CSS_DISPLAY_PAIR && d.outer == CSS_KEYWORD_INLINE &&
           (d.inner == CSS_KEYWORD_FLOW || d.inner == CSS_KEYWORD_RUBY);
}

static bool it_is_out_of_flow(lxb_dom_element_t *el)
{
    return css_computed_keyword_is(el, "position", CSS_KEYWORD_ABSOLUTE) ||
           css_computed_keyword_is(el, "position", CSS_KEYWORD_FIXED) ||
           block_flow_is_floated(el);
}

/* A line ends: css-text-3 §4.1.2 removes the collapsible space at its end. */
static void it_line_end(ItState *s)
{
    s->last_cp = TEXT_TRANSFORM_NO_CHARACTER;
    if (s->pending) {
        if (s->pending_text != SIZE_MAX) {
            DCHECK(s->bytes_n > 0 && s->texts[s->pending_text].len > 0,
                   "the space at a line's end is in no text");
            s->bytes_n--;
            s->texts[s->pending_text].len--;
            /* The records after it are empty, and stay at the end of the bytes. */
            for (size_t i = s->pending_text + 1; i < s->texts_n; i++) s->texts[i].off = s->bytes_n;
        }
        s->pending = false;
    }
    s->line_start = true;
    s->in_run = false;
}

/* Content that is not white space arrives on the line. */
static void it_content(ItState *s)
{
    s->pending = false;
    s->line_start = false;
}

static void it_context_begin(ItState *s, lxb_dom_element_t *container)
{
    s->container = s->in = container;
    s->first = true;
    s->text = NULL;
    s->generated = NULL;
    s->pending = false;
    s->in_run = false;
    s->line_start = true;
    s->last_cp = TEXT_TRANSFORM_NO_CHARACTER;
}

/* Whether the character at `unit` of the text held is outside the selection being collected, which cuts its node. */
static bool it_character_is_out(const ItState *s)
{
    return (s->text == s->range.start_node && s->unit < s->range.start) ||
           (s->text == s->range.end_node && s->unit >= s->range.end);
}

/* One rendered character of the text held, its bytes `put[0, n)`. */
static void it_character(JSContext *ctx, ItState *s, uint32_t cp, const char *put, size_t n)
{
    size_t own = s->text != NULL ? s->texts_n - 1 : SIZE_MAX;

    switch (white_space_step(&s->rules, cp, &s->in_run)) {
    case WHITE_SPACE_COLLAPSED:
        return;
    case WHITE_SPACE_FORCED_BREAK:
        it_line_end(s);
        break;
    case WHITE_SPACE_SPACE:
        if (s->rules.space != TEXT_RUN_SPACE_COLLAPSIBLE) {
            it_content(s);
            break;
        }
        if (s->line_start) return;   /* §4.1.2's removal at a line's beginning */
        s->pending = true;
        s->pending_text = own;
        put = " ";
        n = 1;
        break;
    case WHITE_SPACE_CHARACTER:
        it_content(s);
        break;
    }
    if (own == SIZE_MAX || (s->bounded && s->text != NULL && it_character_is_out(s))) return;
    it_append(ctx, &s->bytes, &s->bytes_n, &s->bytes_cap, put, n);
    s->texts[own].len += n;
}

/* `cp`, a scalar value or an unpaired surrogate, as the UTF-8 a DOM string holds it in. */
static size_t it_encode(uint32_t cp, char out[4])
{
    if (cp < 0x80) { out[0] = (char)cp; return 1; }
    if (cp < 0x800) { out[0] = (char)(0xC0 | cp >> 6); out[1] = (char)(0x80 | (cp & 0x3F)); return 2; }
    if (cp < 0x10000) {
        out[0] = (char)(0xE0 | cp >> 12);
        out[1] = (char)(0x80 | (cp >> 6 & 0x3F));
        out[2] = (char)(0x80 | (cp & 0x3F));
        return 3;
    }
    out[0] = (char)(0xF0 | cp >> 18);
    out[1] = (char)(0x80 | (cp >> 12 & 0x3F));
    out[2] = (char)(0x80 | (cp >> 6 & 0x3F));
    out[3] = (char)(0x80 | (cp & 0x3F));
    return 4;
}

/* The characters of the text held, up to one stint: as the DOM holds them, or as its style's `text-transform` makes
   them, a collapsed run as one space. */
static void it_characters(JSContext *ctx, ItState *s)
{
    const lxb_char_t *data;
    size_t len, stint = 0;

    if (s->text != NULL) {
        const lxb_dom_character_data_t *cd = (const lxb_dom_character_data_t *)s->text;

        data = cd->data.data;
        len = cd->data.length;
    } else {
        data = box_tree_text(s->generated, &len);
    }
    while (s->pos < len && stint < 1024) {
        if (s->transform.transform == CSS_KEYWORD_NONE) {
            const lxb_char_t *p = data + s->pos, *q = p;
            uint32_t cp = (uint32_t)lxb_encoding_decode_valid_utf_8_single(&q, data + len);

            it_character(ctx, s, cp, (const char *)p, (size_t)(q - p));
            s->unit += cp > 0xFFFF ? 2 : 1;
            s->pos += (size_t)(q - p);
            s->last_cp = cp;
            stint++;
        } else {
            CaseMapChar *c;
            size_t n, i;
            uint32_t units;

            s->pos = text_transform_piece(&s->transform, data, len, s->pos, s->last_cp, &c, &n, &units);
            for (i = 0; i < n; i++) {
                char b[4];

                it_character(ctx, s, c[i].cp, b, it_encode(c[i].cp, b));
            }
            if (n > 0) s->last_cp = c[n - 1].cp;
            free(c);
            s->unit += units;
            stint += units;
        }
    }
    layout_job_line_items_charge(stint ? stint : 1);
    if (s->pos == len) {
        s->text = NULL;
        s->generated = NULL;
    }
}

/* One step of the context's walk over its container's box-tree content: a member, an inline box's end, or a stint
   of characters. A block-level box in the content ends the line before it and starts one after it, and its own
   text is another context's (CSS 2.2 §9.2.1.1). False ("not yet") where a style it reads is unanswered. */
static bool it_context_step(JSContext *ctx, ItState *s)
{
    lxb_dom_element_t *el;
    CssDisplay d;

    if (s->text != NULL || s->generated != NULL) {
        it_characters(ctx, s);
        return true;
    }
    if (s->first) {
        if (!box_tree_first_child_ask(s->in)) return false;
        s->at = box_tree_first_child(s->in);
        s->first = false;
    }
    if (!box_tree_child_exists(s->at)) {
        BoxTreeChild self;
        lxb_dom_element_t *up;

        if (s->in == s->container) {
            it_line_end(s);
            s->container = NULL;
            return true;
        }
        self = box_tree_child_of_node(lxb_dom_interface_node(s->in));
        up = box_tree_parent(self);
        DCHECK(up != NULL, "an inline box the context's walk entered has no box parent");
        if (!box_tree_next_sibling_ask(up, self)) return false;
        s->at = box_tree_next_sibling(up, self);
        s->in = up;
        return true;
    }
    if (box_tree_child_is_marker(s->at)) {
        /* css-lists-3 §3.5: an outside marker is a box of its own; an inside one is in no DOM text. */
    } else if (box_tree_child_is_table(s->at)) {
        if (it_is_inline_box(s->in)) it_content(s);
        else it_line_end(s);
        s->in_run = false;
        s->last_cp = TEXT_TRANSFORM_NO_CHARACTER;
    } else if (box_tree_child_is_text(s->at)) {
        s->generated = lxb_dom_interface_element(s->at.node);
        s->rules = white_space_rules(s->generated);
        s->transform = text_transform_of(s->generated);
        s->pos = 0;
        s->unit = 0;
    } else if (dom_node_is_text(s->at.node)) {
        lxb_dom_node_t *p = flat_tree_parent(s->at.node);

        DCHECK(p != NULL && p->type == LXB_DOM_NODE_TYPE_ELEMENT, "a text in the box tree has no flat-tree parent");
        it_open_text(ctx, s, s->at.node);
        s->text = s->at.node;
        s->rules = white_space_rules(lxb_dom_interface_element(p));
        s->transform = text_transform_of(lxb_dom_interface_element(p));
        s->pos = 0;
        s->unit = 0;
    } else if (s->at.node->type == LXB_DOM_NODE_TYPE_ELEMENT) {
        el = lxb_dom_interface_element(s->at.node);
        if (!cssom_style_ask(el)) return false;
        d = css_computed_display(el);
        if (css_display_spells(d, CSS_KEYWORD_NONE) || it_is_out_of_flow(el)) {
            /* Out of flow, so the characters on its two sides are adjacent; a float parts their words, as
               text_run_measure_add_float has it. */
            if (!css_display_spells(d, CSS_KEYWORD_NONE) && block_flow_is_floated(el))
                s->last_cp = TEXT_TRANSFORM_NO_CHARACTER;
        } else if (phrasing_break_of(el) == PHRASING_BREAK_FORCED) {
            it_line_end(s);
        } else if (phrasing_break_of(el) == PHRASING_BREAK_OPPORTUNITY) {
            /* U+200B, across which Chrome's collapsing continues. */
        } else if (it_is_inline_box(el)) {
            s->in = el;
            s->first = true;
            return true;
        } else if (d.kind == CSS_DISPLAY_PAIR && d.outer == CSS_KEYWORD_INLINE) {
            it_content(s);             /* an atomic inline */
            s->in_run = false;
            s->last_cp = TEXT_TRANSFORM_NO_CHARACTER;
        } else {
            it_line_end(s);
        }
    }
    if (!box_tree_next_sibling_ask(s->in, s->at)) return false;
    s->at = box_tree_next_sibling(s->in, s->at);
    return true;
}

/* The block container whose inline formatting context `text` is in, or NULL for a text no box holds: replaced
   content (HTML §3.2.7's note: "descendant nodes of most replaced elements … are not rendered by CSS"), or SVG
   character data outside a `text`. */
static lxb_dom_element_t *it_container_of(lxb_dom_node_t *text)
{
    lxb_dom_element_t *a = box_tree_parent(box_tree_child_of_node(text));

    while (a != NULL && it_is_inline_box(a)) a = box_tree_parent(box_tree_child_of_node(lxb_dom_interface_node(a)));
    if (a == NULL || it_renders_no_children(a)) return NULL;
    return a;
}

/* ---- the results ----- */

static void it_flush_known(JSContext *ctx, ItState *s)
{
    JSValue str;

    if (s->out_n == 0) return;
    str = JS_NewStringLen(ctx, s->out, s->out_n);
    CHECK(!JS_IsException(str), "innerText could not allocate its text");
    s->acc = JS_IsUndefined(s->acc) ? str : concolic_string_concat(ctx, s->acc, str);
    s->out_n = 0;
}

/* A string item, after the line breaks the counts before it come to; a count at the start of the results is
   dropped. */
static void it_emit(JSContext *ctx, ItState *s, const char *data, size_t len)
{
    if (len == 0) return;
    if (s->any) it_append(ctx, &s->out, &s->out_n, &s->out_cap, "\n\n", s->required);
    s->required = 0;
    s->any = true;
    it_append(ctx, &s->out, &s->out_n, &s->out_cap, data, len);
}

static void it_emit_required(ItState *s, uint8_t count)
{
    if (s->any && s->required < count) s->required = count;
}

/* `*data[0, *len)` as `t` transforms it, js_malloc'd at `*data`. */
static void it_transform_example(JSContext *ctx, const TextTransform *t, const char *text, char **data, size_t *len)
{
    size_t n = *len, pos = 0, cap = 0, i, k;
    uint32_t last = TEXT_TRANSFORM_NO_CHARACTER, units;

    *data = NULL;
    *len = 0;
    while (pos < n) {
        CaseMapChar *c;

        pos = text_transform_piece(t, (const lxb_char_t *)text, n, pos, last, &c, &k, &units);
        for (i = 0; i < k; i++) {
            char b[4];

            it_append(ctx, data, len, &cap, b, it_encode(c[i].cp, b));
        }
        if (k > 0) last = c[k - 1].cp;
        free(c);
    }
}

/* `unknown` as the text its node renders as. The tree holds the unknown's shape, so where no transform applies and
   white space processing changed nothing the text is the unknown itself; otherwise it derives from it, its example
   processed alike. */
static JSValue it_unknown_text(JSContext *ctx, JSValueConst unknown, const lxb_dom_node_t *text, const char *data,
                               size_t len, const WhiteSpaceRules *rules, const TextTransform *transform)
{
    const lxb_dom_character_data_t *cd = (const lxb_dom_character_data_t *)text;
    JSValue ex, out = JS_UNDEFINED;
    JSValueConst op[1] = { unknown };

    if (transform->transform == CSS_KEYWORD_NONE && cd->data.length == len && memcmp(cd->data.data, data, len) == 0)
        return JS_DupValue(ctx, unknown);
    ex = concolic_example(ctx, unknown);
    if (JS_IsString(ex)) {
        size_t n = 0, o = 0;
        const char *e = JS_ToCStringLen(ctx, &n, ex);
        const lxb_char_t *p, *end;
        char *b, *changed = NULL;
        bool run = false;

        CHECK(e != NULL, "innerText could not read an unknown's example");
        p = (const lxb_char_t *)e;
        if (transform->transform != CSS_KEYWORD_NONE) {
            it_transform_example(ctx, transform, e, &changed, &n);
            p = (const lxb_char_t *)changed;
        }
        end = p + n;
        b = js_malloc(ctx, n + 1);
        CHECK(b != NULL, "innerText could not process an unknown's example");
        while (p < end) {
            const lxb_char_t *q = p;
            uint32_t cp = (uint32_t)lxb_encoding_decode_valid_utf_8_single(&q, end);
            WhiteSpaceStep w = white_space_step(rules, cp, &run);

            if (w == WHITE_SPACE_SPACE && rules->space == TEXT_RUN_SPACE_COLLAPSIBLE) {
                if (o > 0 && b[o - 1] != '\n') b[o++] = ' ';
            } else if (w != WHITE_SPACE_COLLAPSED) {
                memcpy(b + o, p, (size_t)(q - p));
                o += (size_t)(q - p);
            }
            p = q;
        }
        if (o > 0 && rules->space == TEXT_RUN_SPACE_COLLAPSIBLE && b[o - 1] == ' ') o--;
        out = JS_NewStringLen(ctx, b, o);
        js_free(ctx, b);
        js_free(ctx, changed);
        JS_FreeCString(ctx, e);
    }
    JS_FreeValue(ctx, ex);
    return concolic_new_derived(ctx, "innerText", op, 1, out);
}

/* An unknown's text among the known pieces, after the line breaks waiting (consumed). */
static void it_emit_unknown(JSContext *ctx, ItState *s, JSValue piece)
{
    if (s->any) it_append(ctx, &s->out, &s->out_n, &s->out_cap, "\n\n", s->required);
    s->required = 0;
    s->any = true;
    it_flush_known(ctx, s);
    s->acc = JS_IsUndefined(s->acc) ? piece : concolic_string_concat(ctx, s->acc, piece);
}

/* The string item of Text node `n`, whose rendered text is `data`. An unknown its parent was assigned as text
   (core/dom/node.h's "textContent" slot) crosses as itself. */
static void it_emit_text(JSContext *ctx, ItState *s, const lxb_dom_node_t *n, const char *data, size_t len)
{
    JSValue slot = n->parent != NULL && n->parent->type == LXB_DOM_NODE_TYPE_ELEMENT
                       ? node_internal_slot(n->parent, "textContent") : JS_UNINITIALIZED;

    if (len != 0 && concolic_is(slot)) {
        WhiteSpaceRules rules = { TEXT_RUN_SPACE_PRESERVED, true, false };
        TextTransform transform = { CSS_KEYWORD_NONE, "" };

        if (!s->raw) {
            lxb_dom_element_t *parent = lxb_dom_interface_element(flat_tree_parent(n));

            rules = white_space_rules(parent);
            transform = text_transform_of(parent);
        }
        it_emit_unknown(ctx, s, it_unknown_text(ctx, slot, n, data, len, &rules, &transform));
    } else {
        it_emit(ctx, s, data, len);
    }
    JS_FreeValue(ctx, slot);
}

/* HTML §4.10.10's `text`, as a block-level box of its own. */
static void it_emit_option(JSContext *ctx, ItState *s, lxb_dom_element_t *option)
{
    JSValue text = html_option_text(ctx, option);

    it_emit_required(s, 1);
    if (concolic_is(text)) {
        it_emit_unknown(ctx, s, JS_DupValue(ctx, text));
    } else {
        size_t n = 0;
        const char *t = JS_ToCStringLen(ctx, &n, text);

        CHECK(t != NULL, "innerText could not read an option's text");
        it_emit(ctx, s, t, n);
        JS_FreeCString(ctx, t);
    }
    it_emit_required(s, 1);
    JS_FreeValue(ctx, text);
}

/* ---- the rendered text collection steps ----- */

/* What a node's box adds around its children's items, by the section's steps over its computed display. */
typedef enum {
    IT_ADDS_NOTHING = 0,
    IT_ADDS_NEWLINE,     /* a `br`: U+000A after them */
    IT_ADDS_CELL,        /* a table-cell: U+0009 unless it is its row's last */
    IT_ADDS_ROW,         /* a table-row: U+000A unless it is its table's last */
    IT_ADDS_LINE_BREAK,  /* block-level: a required line break count of 1 on both sides */
    IT_ADDS_PARAGRAPH    /* a `p`: 2 on both sides */
} ItAdds;

static ItAdds it_adds(lxb_dom_element_t *el)
{
    lxb_dom_node_t *n = lxb_dom_interface_node(el);
    CssDisplay d = css_computed_display(el);

    if (css_display_spells(d, CSS_KEYWORD_CONTENTS)) return IT_ADDS_NOTHING;
    if (!css_computed_keyword_is(el, "visibility", CSS_KEYWORD_VISIBLE)) return IT_ADDS_NOTHING;
    if (lxb_html_tree_node_is(n, LXB_TAG_BR)) return IT_ADDS_NEWLINE;
    switch (table_box_kind(d)) {
    case TABLE_BOX_CELL: return IT_ADDS_CELL;
    case TABLE_BOX_ROW:  return IT_ADDS_ROW;
    default: break;
    }
    if (lxb_html_tree_node_is(n, LXB_TAG_P)) return IT_ADDS_PARAGRAPH;
    if (n->ns == LXB_NS_SVG && svg_geometry_name_is(el, "text")) return IT_ADDS_LINE_BREAK;
    if (d.kind == CSS_DISPLAY_PAIR) return d.outer == CSS_KEYWORD_BLOCK ? IT_ADDS_LINE_BREAK : IT_ADDS_NOTHING;
    switch (table_box_kind(d)) {
    case TABLE_BOX_CAPTION: case TABLE_BOX_COLUMN: case TABLE_BOX_COLUMN_GROUP: return IT_ADDS_LINE_BREAK;
    default: return IT_ADDS_NOTHING;
    }
}

/* Whether member `c` of a table part's sequence generates a box there: white space between table parts does not
   (CSS 2.1 §17.2.1). */
static bool it_part_has_box(BoxTreeChild c)
{
    if (box_tree_child_is_generated(c)) return true;
    if (c.node->type == LXB_DOM_NODE_TYPE_ELEMENT)
        return !css_display_spells(css_computed_display(lxb_dom_interface_element(c.node)), CSS_KEYWORD_NONE);
    return dom_node_is_text(c.node) && !block_flow_text_is_all_document_white_space(c.node);
}

/* A cell's or row's next sibling box in `*parent`'s sequence. Zero where a style it reads is unanswered. */
static int it_next_part(lxb_dom_element_t *el, lxb_dom_element_t **parent, BoxTreeChild *out)
{
    BoxTreeChild c = box_tree_child_of_node(lxb_dom_interface_node(el));

    *parent = box_tree_parent(c);
    *out = box_tree_child_of_node(NULL);
    if (*parent == NULL) return 1;
    do {
        if (!box_tree_next_sibling_ask(*parent, c)) return 0;
        c = box_tree_next_sibling(*parent, c);
        if (box_tree_child_exists(c) && !box_tree_child_is_generated(c) &&
            c.node->type == LXB_DOM_NODE_TYPE_ELEMENT && !cssom_style_ask(lxb_dom_interface_element(c.node)))
            return 0;
    } while (box_tree_child_exists(c) && !it_part_has_box(c));
    *out = c;
    return 1;
}

static TableBoxKind it_kind_of(BoxTreeChild c)
{
    if (!box_tree_child_exists(c) || box_tree_child_is_generated(c) || c.node->type != LXB_DOM_NODE_TYPE_ELEMENT)
        return TABLE_BOX_NOT_A_TABLE_BOX;
    return table_box_kind(css_computed_display(lxb_dom_interface_element(c.node)));
}

/* Whether a table-row box follows row `el` in its table: a later sibling row, or a row of a later row group. Zero
   where a style is unanswered, else 1 with `*more`. */
static int it_row_follows(lxb_dom_element_t *el, bool *more)
{
    lxb_dom_element_t *parent, *group;
    BoxTreeChild c, r;

    *more = false;
    for (c = box_tree_child_of_node(lxb_dom_interface_node(el));;) {
        if (!it_next_part(lxb_dom_interface_element(c.node), &parent, &c)) return 0;
        if (parent == NULL) return 1;
        if (!box_tree_child_exists(c)) {
            /* Past the row group's last: the group's own later siblings. */
            if (!table_box_kind_is_row_group(table_box_kind(css_computed_display(parent)))) return 1;
            c = box_tree_child_of_node(lxb_dom_interface_node(parent));
            continue;
        }
        if (it_kind_of(c) == TABLE_BOX_ROW) { *more = true; return 1; }
        if (table_box_kind_is_row_group(it_kind_of(c))) {
            group = lxb_dom_interface_element(c.node);
            if (!box_tree_first_child_ask(group)) return 0;
            for (r = box_tree_first_child(group); box_tree_child_exists(r); r = box_tree_next_sibling(group, r)) {
                if (it_kind_of(r) == TABLE_BOX_ROW) { *more = true; return 1; }
                if (!box_tree_next_sibling_ask(group, r)) return 0;
            }
            continue;
        }
        if (box_tree_child_is_generated(c) || c.node->type != LXB_DOM_NODE_TYPE_ELEMENT) return 1;
    }
}

/* Whether the walk goes into `el`'s DOM children: not where no box can hold them. A closed `details` shows its
   first summary child alone (HTML §15.5.5 "The details and summary elements"). */
static bool it_descends(lxb_dom_element_t *el)
{
    lxb_dom_node_t *n = lxb_dom_interface_node(el);

    if (n->first_child == NULL) return false;
    if (n->ns == LXB_NS_SVG) return true;
    if (lxb_html_tree_node_is(n, LXB_TAG_TEXTAREA) || lxb_html_tree_node_is(n, LXB_TAG_PROGRESS) ||
        lxb_html_tree_node_is(n, LXB_TAG_METER))
        return false;
    return !it_renders_no_children(el);
}

/* Whether a DOM child `n` of flat-tree parent `p` can have a box there at all, whatever its display: not beneath
   replaced content, nor an element of another namespace that SVG 2 §3.2.1 does not render in SVG. */
static bool it_holds(lxb_dom_element_t *p, const lxb_dom_node_t *n)
{
    lxb_dom_node_t *pn = lxb_dom_interface_node(p);

    if (!it_descends(p)) return false;
    if (pn->ns != LXB_NS_SVG) return true;
    if (n->type == LXB_DOM_NODE_TYPE_ELEMENT && n->ns != LXB_NS_SVG) return svg_geometry_name_is(p, "foreignObject");
    return true;
}

static bool it_in_closed_details(const lxb_dom_node_t *n)
{
    const lxb_dom_node_t *p = n->parent, *c;

    if (p == NULL || !lxb_html_tree_node_is((lxb_dom_node_t *)p, LXB_TAG_DETAILS) ||
        lxb_dom_element_has_attribute(lxb_dom_interface_element((lxb_dom_node_t *)p), (const lxb_char_t *)"open", 4))
        return false;
    for (c = p->first_child; c != NULL && !lxb_html_tree_node_is((lxb_dom_node_t *)c, LXB_TAG_SUMMARY); c = c->next) {}
    return c != n;
}

/* The options of a `select` or an `optgroup` element, in tree order, each optgroup's between line breaks. */
static void it_emit_options(JSContext *ctx, ItState *s, lxb_dom_node_t *root)
{
    lxb_dom_node_t *n = root->first_child;

    while (n != NULL) {
        bool into = false;

        thread_work_charge(THREAD_WORK_DOM_WALK, 1);
        if (lxb_html_tree_node_is(n, LXB_TAG_OPTION)) {
            it_emit_option(ctx, s, lxb_dom_interface_element(n));
        } else if (lxb_html_tree_node_is(n, LXB_TAG_OPTGROUP)) {
            /* A nested optgroup shows nothing. */
            if (!lxb_html_tree_node_is(root, LXB_TAG_OPTGROUP)) {
                lxb_dom_node_t *a = n->parent;

                while (a != root && !lxb_html_tree_node_is(a, LXB_TAG_OPTGROUP)) a = a->parent;
                if (a == root) { it_emit_required(s, 1); into = n->first_child != NULL; if (!into) it_emit_required(s, 1); }
            }
        } else {
            into = n->first_child != NULL;
        }
        if (into) { n = n->first_child; continue; }
        while (n->next == NULL && n->parent != root) {
            n = n->parent;
            if (lxb_html_tree_node_is(n, LXB_TAG_OPTGROUP)) it_emit_required(s, 1);
        }
        n = n->next;
    }
}

typedef enum { IT_NOT_YET = 0, IT_MORE, IT_DONE } ItStep;

/* The walk leaves `cur`, or skips it: its next sibling, or its parent to be left. */
static void it_advance(ItState *s)
{
    if (s->cur->next != NULL) {
        s->cur = s->cur->next;
        s->leaving = false;
        return;
    }
    s->cur = s->cur->parent;
    s->leaving = true;
}

/* Whether `n`, about to be entered, is outside the selection being collected, with all it holds. */
static bool it_is_out(const ItState *s, const lxb_dom_node_t *n)
{
    const PagePlace before = { n->parent, node_index(n) }, after = { n->parent, before.offset + 1 };

    return s->bounded && (page_place_compare(after, (PagePlace){ s->range.start_node, s->range.start }) <= 0 ||
                          page_place_compare(before, (PagePlace){ s->range.end_node, s->range.end }) >= 0);
}

/* The line breaks a block or a paragraph `n` asks for as it is entered or left. A selection's copy has one before a paragraph
   and two after it, and none for a block it ends in (Chrome 159.0.8154.112's TextIterator). */
static void it_block_break(ItState *s, const lxb_dom_node_t *n, uint8_t count)
{
    if (s->bounded && s->leaving &&
        page_place_compare((PagePlace){ n->parent, node_index(n) + 1 }, (PagePlace){ s->range.end_node, s->range.end }) > 0)
        return;
    if (s->bounded && !s->leaving) count = 1;
    if (s->bounded && !s->any && s->leaving) s->required = 1;
    it_emit_required(s, count);
}

/* One node of the walk over the element's DOM descendants, entered or left, or one step of the context a Text node
   met is in. */
static ItStep it_step(JSContext *ctx, ItState *s)
{
    lxb_dom_node_t *n = s->cur, *p;
    lxb_dom_element_t *el;

    thread_work_charge(THREAD_WORK_DOM_WALK, 1);
    if (s->container != NULL) return it_context_step(ctx, s) ? IT_MORE : IT_NOT_YET;
    if (n == s->root) return IT_DONE;
    if (!s->leaving && it_is_out(s, n)) {
        it_advance(s);
        return IT_MORE;
    }
    if (s->raw) {
        if (!s->leaving) {
            if (dom_node_is_text(n)) {
                const lxb_dom_character_data_t *cd = lxb_dom_interface_character_data(n);

                it_emit_text(ctx, s, n, (const char *)cd->data.data, cd->data.length);
            } else if (n->first_child != NULL) {
                s->cur = n->first_child;
                return IT_MORE;
            }
        }
        it_advance(s);
        return IT_MORE;
    }
    if (dom_node_is_text(n)) {
        const ItText *t = it_find(s, n);

        if (t == NULL) {
            p = flat_tree_parent(n);
            if (p != NULL && p != n->parent) {   /* a slotted text: the walk came to it past its slot */
                if (!element_view_box_tests_ask(p)) return IT_NOT_YET;
                if (!element_view_subtree_has_boxes(p)) p = NULL;
            }
            el = p != NULL ? it_container_of(n) : NULL;
            if (el != NULL) {
                it_context_begin(s, el);
                return IT_MORE;
            }
        } else {
            p = flat_tree_parent(n);
            if (css_computed_keyword_is(lxb_dom_interface_element(p), "visibility", CSS_KEYWORD_VISIBLE) &&
                (!s->bounded || page_place_selectable(n)))
                it_emit_text(ctx, s, n, s->bytes + t->off, t->len);
        }
        it_advance(s);
        return IT_MORE;
    }
    if (n->type != LXB_DOM_NODE_TYPE_ELEMENT) {
        it_advance(s);
        return IT_MORE;
    }
    el = lxb_dom_interface_element(n);
    if (!s->leaving) {
        bool rendered = true;

        p = flat_tree_parent(n);
        if (p == NULL || it_in_closed_details(n)) {
            rendered = false;
        } else if (p != n->parent) {
            if (!element_view_box_tests_ask(n)) return IT_NOT_YET;
            rendered = element_view_subtree_has_boxes(n);
        } else if (!cssom_style_ask(el)) {
            return IT_NOT_YET;
        } else if (css_computed_display_is(el, CSS_KEYWORD_NONE)) {
            rendered = false;
        }
        if (rendered && (!it_holds(lxb_dom_interface_element(p), n) ||
                         (n->ns == LXB_NS_SVG && !svg_geometry_renderable(el))))
            rendered = false;
        /* css-contain-2 §4.5, 8: skipped contents "do not contribute"; in Chrome 159.0.8154.112 the element gives no line break
           either. */
        if (rendered && display_lock_skips(el)) rendered = false;
        if (!rendered) {
            it_advance(s);
            return IT_MORE;
        }
        if (css_computed_keyword_is(el, "visibility", CSS_KEYWORD_VISIBLE) &&
            !css_computed_display_is(el, CSS_KEYWORD_CONTENTS)) {
            if (lxb_html_tree_node_is(n, LXB_TAG_SELECT) || lxb_html_tree_node_is(n, LXB_TAG_OPTION)) {
                if (lxb_html_tree_node_is(n, LXB_TAG_SELECT)) it_emit_options(ctx, s, n);
                else it_emit_option(ctx, s, el);
                it_advance(s);
                return IT_MORE;
            }
        }
    }
    switch (it_adds(el)) {
    case IT_ADDS_NOTHING:
        break;
    case IT_ADDS_NEWLINE:
        if (s->leaving || !it_descends(el)) it_emit(ctx, s, "\n", 1);
        break;
    case IT_ADDS_CELL:
        if (s->leaving || !it_descends(el)) {
            BoxTreeChild next;
            lxb_dom_element_t *row;

            if (!it_next_part(el, &row, &next)) return IT_NOT_YET;
            if (box_tree_child_exists(next)) it_emit(ctx, s, "\t", 1);
        }
        break;
    case IT_ADDS_ROW:
        if (s->leaving || !it_descends(el)) {
            bool more;

            if (!it_row_follows(el, &more)) return IT_NOT_YET;
            if (more) it_emit(ctx, s, "\n", 1);
        }
        break;
    case IT_ADDS_LINE_BREAK:
        it_block_break(s, n, 1);
        break;
    case IT_ADDS_PARAGRAPH:
        it_block_break(s, n, 2);
        break;
    }
    if (!s->leaving && it_descends(el)) {
        s->cur = n->first_child;
        return IT_MORE;
    }
    it_advance(s);
    return IT_MORE;
}

/* Step 1 of the get the text steps, and the arms Chrome takes for a `select` or an `option` itself. False ("not
   yet") where a style is unanswered. */
static bool it_begin(JSContext *ctx, ItState *s, lxb_dom_element_t *el)
{
    if (!element_view_box_tests_ask(lxb_dom_interface_node(el))) return false;
    s->root = s->cur = lxb_dom_interface_node(el);
    s->begun = true;
    s->raw = !element_view_subtree_has_boxes(s->root);
    for (lxb_dom_node_t *n = s->root, *p; !s->raw && (p = flat_tree_parent(n)) != NULL &&
                                          p->type == LXB_DOM_NODE_TYPE_ELEMENT; n = p) {
        lxb_dom_element_t *pe = lxb_dom_interface_element(p);

        s->raw = !it_holds(pe, n) || (p->ns == LXB_NS_SVG && !svg_geometry_renderable(pe));
    }
    if (!s->raw && (display_lock_skips(el) || display_lock_over(s->root, false) != NULL)) return true;
    if (!s->raw && lxb_html_tree_node_is(s->root, LXB_TAG_SELECT)) {
        it_emit_options(ctx, s, s->root);
        return true;
    }
    if (!s->raw && lxb_html_tree_node_is(s->root, LXB_TAG_OPTION)) {
        it_emit_option(ctx, s, el);
        return true;
    }
    if (s->root->first_child != NULL && (s->raw || it_descends(el))) s->cur = s->root->first_child;
    return true;
}

#define IT_STAGES(X) \
    X(IT_COLLECT, "HTML §3.2.7 get the text steps 1-3 (the rendered text collection steps, one node or one stint " \
                  "of an inline formatting context's characters per step, under a resting drive)")
enum { IDL_STEP_STAGE_BASE(IT_STAGES) IT_STAGES(JS_STEP_STAGE_ENUM) };
static const char *const IT_STEPS[] = { IT_STAGES(JS_STEP_STAGE_LABEL) NULL };

static int js_inner_text_get(JSContext *ctx, JSStepHdr *hdr, void *st, int argc, JSValueConst *argv,
                             JSValue cb_result, JSValue *presult, JSValue **out_cb, int *out_argc)
{
    ItState *s = st;
    lxb_dom_element_t *el = element_of_value(hdr->this_val);
    LayoutJobDrive d;
    ItStep r = IT_MORE;
    int rc;

    (void)argc; (void)argv; (void)out_cb; (void)out_argc;
    JS_FreeValue(ctx, cb_result);
    STEP_DISPATCH(IT_STAGES, hdr->stage, hdr->def->algorithm, JS_STEP_ABRUPT);

    STEP_ARM(IT_COLLECT);
    DCHECK(el != NULL, "innerText reached its body on a receiver that is not an element");
    if (s->job == NULL) {
        rc = style_change_event_run_for(ctx, hdr, &s->walk, lxb_dom_interface_node(el));
        if (rc) return rc;
        s->job = layout_job_take();
        s->acc = JS_UNDEFINED;
    }
    rc = layout_job_fork(ctx, hdr, s->job);
    if (rc) return rc;
    rest_unit_begin(REST_UNIT_LAYOUT_WORK);
    layout_job_enter(s->job);
    if (layout_job_drive_begin_resting(&d) && (s->begun || it_begin(ctx, s, el)))
        while (!layout_job_allowance_spent() && (r = it_step(ctx, s)) == IT_MORE) {}
    layout_job_drive_end(&d);
    layout_job_leave(s->job);
    rest_unit_end();
    if (layout_job_declined(s->job)) {
        rc = layout_job_fork(ctx, hdr, s->job);
        return rc ? rc : JS_STEP_YIELD;
    }
    if (r != IT_DONE) {
        layout_job_rested(s->job);
        return JS_STEP_YIELD;
    }
    if (JS_IsUndefined(s->acc)) {
        JSValue text = JS_NewStringLen(ctx, s->out_n ? s->out : "", s->out_n);

        CHECK(!JS_IsException(text), "innerText could not allocate its text");
        *presult = data_block_wrap_text(ctx, el, text);
        return JS_STEP_DONE;
    }
    it_flush_known(ctx, s);
    *presult = s->acc;
    s->acc = JS_UNDEFINED;
    return JS_STEP_DONE;
}

void inner_text_run_visit(JSContext *ctx, InnerTextRun *s, JSStepVisit *v) { it_visit(ctx, s, v); }

int inner_text_selection_run(JSContext *ctx, JSStepHdr *hdr, InnerTextRun *s, const SelectionPoints *range, JSValue *text)
{
    lxb_dom_node_t *root = range->start_node;
    LayoutJobDrive d;
    ItStep r = IT_MORE;
    int rc;

    while (root->type != LXB_DOM_NODE_TYPE_ELEMENT ||
           (root != range->end_node && !node_is_inclusive_ancestor(root, range->end_node))) {
        root = root->parent;
        CHECK(root != NULL, "a selection's points share no element");
    }
    if (s->job == NULL) {
        s->acc = JS_UNDEFINED;
        rc = style_change_event_run_for(ctx, hdr, &s->walk, root);
        if (rc) return rc;
        s->bounded = true;
        s->range = *range;
        s->job = layout_job_take();
    }
    rc = layout_job_fork(ctx, hdr, s->job);
    if (rc) return rc;
    rest_unit_begin(REST_UNIT_LAYOUT_WORK);
    layout_job_enter(s->job);
    if (layout_job_drive_begin_resting(&d) && (s->begun || it_begin(ctx, s, lxb_dom_interface_element(root))))
        while (!layout_job_allowance_spent() && (r = it_step(ctx, s)) == IT_MORE) {}
    layout_job_drive_end(&d);
    layout_job_leave(s->job);
    rest_unit_end();
    if (layout_job_declined(s->job)) {
        rc = layout_job_fork(ctx, hdr, s->job);
        return rc ? rc : JS_STEP_YIELD;
    }
    if (r != IT_DONE) {
        layout_job_rested(s->job);
        return JS_STEP_YIELD;
    }
    /* The breaks of the blocks the selection goes past the end of. */
    if (s->required > 0) it_append(ctx, &s->out, &s->out_n, &s->out_cap, "\n\n", s->required);
    *text = JS_NewStringLen(ctx, s->out_n ? s->out : "", s->out_n);
    CHECK(!JS_IsException(*text), "a selection's text could not be allocated");
    if (!JS_IsUndefined(s->acc)) {
        *text = concolic_string_concat(ctx, s->acc, *text);
        s->acc = JS_UNDEFINED;
    }
    layout_job_release(s->job);
    if (s->walk != NULL) style_change_walk_destroy(ctx, s->walk);
    js_free(ctx, s->out);
    js_free(ctx, s->texts);
    js_free(ctx, s->tab);
    js_free(ctx, s->bytes);
    *s = (InnerTextRun){ .acc = JS_UNDEFINED };
    return 0;
}

static const IdlStepDecl IT_GET_STEP = {
    js_inner_text_get, sizeof(ItState), it_visit, NULL,
    "HTML §3.2.7 innerText and outerText getters (get the text steps)", IT_STEPS
};

/* ---- the setters ------------------------------------------------------------------------------------------- */

/* The rendered text fragment for `value`, one line a step, and its placement. */
typedef struct {
    char *value;              /* the assigned string's bytes; the runtime's */
    size_t len, pos;
    lxb_dom_node_t *fragment;
    lxb_dom_node_t *prev, *next;   /* outerText steps 2-3 */
    union { NodeReplaceAllState all; NodeReplaceState one; NodeRemoveState rm; } u;
    uint8_t in;               /* which of `u` is live: 0 none, 1 all, 2 one, 3 rm */
    TrustedTypesCompliantRun tt;   /* the script's innerText: Trusted Types §3.5's request, at ITS_START */
} ItSetState;

#define IT_SET_STAGES(X) \
    X(ITS_START, "HTML §3.2.7 innerText setter, or outerText setter steps 1-3 (the string; next and previous)") \
    X(ITS_LINES, "HTML §3.2.7 rendered text fragment steps 1-4 (a run of lines per step)") \
    X(ITS_PLACE, "HTML §3.2.7 set the inner text steps step 2, or outerText setter steps 5-6 (begin the placement)") \
    NODE_REPLACE_ALL_ALGO_STAGES(X, ITS_RA, "HTML §3.2.7 set the inner text steps step 2") \
    NODE_REPLACE_ALGO_STAGES(X, ITS_RP, "HTML §3.2.7 outerText setter step 6") \
    X(ITS_MERGE_NEXT, "HTML §3.2.7 outerText setter step 7 (merge with the next text node: the data, and begin " \
                      "removing next)") \
    NODE_REMOVE_ALGO_STAGES(X, ITS_RM1, "HTML §3.2.7 outerText setter step 7") \
    X(ITS_MERGE_PREV, "HTML §3.2.7 outerText setter step 8 (merge with the next text node: the data, and begin " \
                      "removing next)") \
    NODE_REMOVE_ALGO_STAGES(X, ITS_RM2, "HTML §3.2.7 outerText setter step 8") \
    X(ITS_DONE,  "HTML §3.2.7 innerText or outerText setter (done)")
enum { IDL_STEP_STAGE_BASE(IT_SET_STAGES) IT_SET_STAGES(JS_STEP_STAGE_ENUM) };
static const char *const IT_SET_STEPS[] = { IT_SET_STAGES(JS_STEP_STAGE_LABEL) NULL };

enum { ITS_INNER = 0, ITS_OUTER, ITS_SCRIPT };

static void it_set_visit(JSContext *ctx, void *st, JSStepVisit *v)
{
    ItSetState *s = st;

    trusted_types_compliant_run_visit(ctx, &s->tt, v);
    v->buf(ctx, (void **)&s->value, s->len + 1);
    if (s->in == 1) node_replace_all_visit(ctx, &s->u.all, v);
    if (s->in == 2) node_replace_visit(ctx, &s->u.one, v);
}

static const char *it_set_script_forbidden(int stage, const void *st)
{
    const char *why = node_replace_all_script_forbidden(stage, ITS_RA_RM_RANGES);

    (void)st;
    return why ? why : node_replace_script_forbidden(stage, ITS_RP_RM_RANGES);
}

static void its_append(ItSetState *s, lxb_dom_node_t *n)
{
    dom_cow_note_created(n);
    dom_cow_insert_link(s->fragment, n, NULL);
}

static lxb_dom_node_t *its_text(ItSetState *s, const char *data, size_t len)
{
    lxb_dom_text_t *t = lxb_dom_document_create_text_node(s->fragment->owner_document, (const lxb_char_t *)data, len);

    CHECK(t != NULL, "the rendered text fragment could not create a Text node");
    return lxb_dom_interface_node(t);
}

/* Merge with the next text node given `n`: its data onto `n`'s, and `next` begun to be removed. False where n's
   next sibling is no Text node. */
static bool its_merge(JSContext *ctx, JSStepHdr *hdr, ItSetState *s, lxb_dom_node_t *n, int base, int after)
{
    lxb_dom_node_t *next = n->next;
    const lxb_dom_character_data_t *cd;
    JSValue r;

    if (next == NULL || !dom_node_is_text(next)) return false;
    cd = lxb_dom_interface_character_data(next);
    r = node_cd_replace_data(ctx, n, node_length(n), 0, (const char *)cd->data.data, cd->data.length);
    CHECK(!JS_IsException(r), "outerText's merge appended at a Text node's own length and it was refused");
    JS_FreeValue(ctx, r);
    memset(&s->u, 0, sizeof s->u);
    s->in = 3;
    node_remove_start(hdr, &s->u.rm, next, /*suppress_observers*/ false, base, after);
    return true;
}

static int js_inner_text_set(JSContext *ctx, JSStepHdr *hdr, void *st, int argc, JSValueConst *argv,
                             JSValue cb_result, JSValue *presult, JSValue **out_cb, int *out_argc)
{
    ItSetState *s = st;
    int magic = idl_step_magic(hdr);
    lxb_dom_node_t *self = node_of(hdr->this_val);

    *presult = JS_UNDEFINED;
    if (hdr->stage != ITS_START || magic != ITS_SCRIPT) {   /* the one request */
        JS_FreeValue(ctx, cb_result);
        cb_result = JS_UNDEFINED;
    }
    STEP_DISPATCH(IT_SET_STAGES, hdr->stage, hdr->def->algorithm, JS_STEP_ABRUPT);

    STEP_ARM(ITS_START);
    {
        JSValue val;
        const char *str;
        lxb_dom_document_fragment_t *f;
        int r;

        DCHECK(argc == 1 && self != NULL && self->type == LXB_DOM_NODE_TYPE_ELEMENT,
               "innerText= reached its body without its converted value or its brand check");
        if (magic == ITS_OUTER) {
            if (self->parent == NULL) {                                                        /* step 1 */
                JS_ThrowDOMException(ctx, "NoModificationAllowedError", "outerText was set on an element with no "
                                                                        "parent");
                return JS_STEP_ABRUPT;
            }
            s->next = self->next;                                                              /* steps 2-3 */
            s->prev = self->prev;
        }
        if (magic == ITS_SCRIPT) {
            r = trusted_types_compliant_string_run(ctx, hdr, &s->tt, TRUSTED_TYPE_SCRIPT, argv[0],
                                                   "HTMLScriptElement innerText", cb_result, &val, out_cb, out_argc);
            if (r) return r < 0 ? JS_STEP_ABRUPT : r;
            html_script_update_trustedness(ctx, self, val);
        } else {
            val = JS_DupValue(ctx, argv[0]);
        }
        if (concolic_is(val) && magic != ITS_OUTER) {
            /* An unknown is one Text node of its shape and stays the element's text (core/dom/node.h).
               Named residual. Not covered: an unknown holding a line break, whose fragment has a `br` for each.
               Next diff builds: a fork on U+000A and U+000D in the unknown's string domain. Absence shows as: an
               innerText assignment of an unknown whose element never has a `br` child in any flow. */
            memset(&s->u, 0, sizeof s->u);
            s->in = 1;
            r = node_string_replace_all_start(ctx, hdr, &s->u.all, val, self, ITS_RA_RM_RANGES, ITS_DONE);
            JS_FreeValue(ctx, val);
            return r < 0 ? JS_STEP_ABRUPT : JS_STEP_YIELD;
        }
        if (concolic_is(val)) {
            str = concolic_shape_c(val);
            s->len = str ? strlen(str) : 0;
        } else {
            str = JS_ToCStringLen(ctx, &s->len, val);
            if (str == NULL) { JS_FreeValue(ctx, val); return JS_STEP_ABRUPT; }
        }
        s->value = js_malloc(ctx, s->len + 1);
        CHECK(s->value != NULL, "innerText= could not copy the string it was given");
        memcpy(s->value, str ? str : "", s->len);
        s->value[s->len] = '\0';
        if (!concolic_is(val)) JS_FreeCString(ctx, str);
        if (magic == ITS_OUTER && concolic_is(val) && s->len) {
            /* Named residual. Not covered: outerText's provenance, since its Text node has no element of its own to
               hold the unknown. Next diff builds: the slot on the Text node, read by every text getter. Absence
               shows as: a page reading back text it set through outerText as a known string. */
        }
        JS_FreeValue(ctx, val);
        f = lxb_dom_document_fragment_interface_create(self->owner_document);
        CHECK(f != NULL, "the rendered text fragment could not be created");
        s->fragment = lxb_dom_interface_node(f);
        dom_cow_note_created(s->fragment);
        hdr->stage = ITS_LINES;
        return JS_STEP_YIELD;
    }

    STEP_ARM(ITS_LINES);
    for (int stint = 0; stint < 64 && s->pos < s->len; stint++) {
        size_t from = s->pos;

        while (s->pos < s->len && s->value[s->pos] != '\n' && s->value[s->pos] != '\r') s->pos++;
        if (s->pos > from) its_append(s, its_text(s, s->value + from, s->pos - from));
        while (s->pos < s->len && (s->value[s->pos] == '\n' || s->value[s->pos] == '\r')) {
            static const char HTML[] = "http://www.w3.org/1999/xhtml";

            if (s->value[s->pos] == '\r' && s->pos + 1 < s->len && s->value[s->pos + 1] == '\n') s->pos++;
            s->pos++;
            thread_work_charge(THREAD_WORK_DOM_WALK, 1);
            its_append(s, lxb_dom_interface_node(element_create_ns(self->owner_document, HTML, sizeof HTML - 1, "br",
                                                                   2, NULL, 0)));
        }
        thread_work_charge(THREAD_WORK_DOM_WALK, 1);
    }
    if (s->pos < s->len) return JS_STEP_YIELD;
    hdr->stage = ITS_PLACE;
    return JS_STEP_YIELD;

    STEP_ARM(ITS_PLACE);
    memset(&s->u, 0, sizeof s->u);
    if (magic != ITS_OUTER) {
        node_internal_slot_clear(ctx, self, "textContent");   /* the children are known text now */
        s->in = 1;
        node_replace_all_start(hdr, &s->u.all, s->fragment->first_child ? s->fragment : NULL, self, ITS_RA_RM_RANGES,
                               ITS_DONE);
        return JS_STEP_YIELD;
    }
    if (s->fragment->first_child == NULL) its_append(s, its_text(s, "", 0));                   /* step 5 */
    DCHECK(self->parent != NULL, "outerText's element left its parent while its fragment was built");
    s->in = 2;
    node_replace_start(hdr, &s->u.one, s->fragment, self, self->parent, ITS_RP_RM_RANGES, ITS_MERGE_NEXT);  /* step 6 */
    return JS_STEP_YIELD;

    NODE_REPLACE_ALL_ALGO_STAGES(JS_STEP_STAGE_ARM, ITS_RA, "")
    return node_replace_all_run(ctx, hdr, &s->u.all, ITS_RA_RM_RANGES);

    NODE_REPLACE_ALGO_STAGES(JS_STEP_STAGE_ARM, ITS_RP, "")
    return node_replace_run(ctx, hdr, &s->u.one, ITS_RP_RM_RANGES);

    STEP_ARM(ITS_MERGE_NEXT);
    if (s->next == NULL || s->next->prev == NULL || !dom_node_is_text(s->next->prev) ||
        !its_merge(ctx, hdr, s, s->next->prev, ITS_RM1_RANGES, ITS_MERGE_PREV))
        hdr->stage = ITS_MERGE_PREV;
    return JS_STEP_YIELD;

    NODE_REMOVE_ALGO_STAGES(JS_STEP_STAGE_ARM, ITS_RM1, "")
    return node_remove_run(ctx, hdr, &s->u.rm, ITS_RM1_RANGES);

    STEP_ARM(ITS_MERGE_PREV);
    if (s->prev == NULL || !dom_node_is_text(s->prev) ||
        !its_merge(ctx, hdr, s, s->prev, ITS_RM2_RANGES, ITS_DONE))
        hdr->stage = ITS_DONE;
    return JS_STEP_YIELD;

    NODE_REMOVE_ALGO_STAGES(JS_STEP_STAGE_ARM, ITS_RM2, "")
    return node_remove_run(ctx, hdr, &s->u.rm, ITS_RM2_RANGES);

    STEP_ARM(ITS_DONE);
    return JS_STEP_DONE;
}

static const IdlStepDecl IT_SET_STEP = {
    js_inner_text_set, sizeof(ItSetState), it_set_visit, NULL,
    "HTML §3.2.7 innerText and outerText setters (over the rendered text fragment)", IT_SET_STEPS,
    .script_forbidden = it_set_script_forbidden
};

/* ---- the declaration and the installs ---------------------------------------------------------------------- */

void inner_text_declare(JSContext *ctx)
{
    DCHECK(g_id_get < 0, "inner_text_declare ran twice — §3.2.7's members are declared once per agent");
    g_id_get = idl_getter_id_step(ctx, &IT_GET_STEP, 0);
    idl_this_iface(html_element_is, "HTMLElement");
    /* `[CEReactions] attribute [LegacyNullToEmptyString] DOMString innerText` and `outerText`. */
    g_id_set_inner = idl_setter_id_step(ctx, IDL_DOMSTRING, true, &IT_SET_STEP, ITS_INNER);
    idl_this_iface(html_element_is, "HTMLElement");
    g_id_set_outer = idl_setter_id_step(ctx, IDL_DOMSTRING, true, &IT_SET_STEP, ITS_OUTER);
    idl_this_iface(html_element_is, "HTMLElement");
    g_id_get_script = idl_getter_id_step(ctx, &IT_GET_STEP, 0);
    idl_this_iface(html_script_value_is, "HTMLScriptElement");
    g_id_set_script = idl_setter_id_step(ctx, IDL_STRING_UNLESS_IFACE, true, &IT_SET_STEP, ITS_SCRIPT);
    idl_iface_brand(trusted_type_class(TRUSTED_TYPE_SCRIPT));
    idl_this_iface(html_script_value_is, "HTMLScriptElement");
}

void inner_text_install(JSContext *ctx, JSValueConst proto)
{
    DCHECK(g_id_get >= 0, "innerText was installed before it was declared");
    idl_install_accessor_step(ctx, proto, "innerText", g_id_get, g_id_set_inner);
    idl_install_accessor_step(ctx, proto, "outerText", g_id_get, g_id_set_outer);
}

void inner_text_install_script(JSContext *ctx, JSValueConst proto)
{
    DCHECK(g_id_set_script >= 0, "innerText was installed before it was declared");
    idl_install_accessor_step(ctx, proto, "innerText", g_id_get_script, g_id_set_script);
}

void inner_text_free(void)
{
    g_id_get = g_id_get_script = g_id_set_inner = g_id_set_outer = g_id_set_script = -1;
}
