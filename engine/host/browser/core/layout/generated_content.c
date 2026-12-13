/* css-pseudo-4 §4.1's ::before and ::after boxes and css-content-3 §1's text in them. See generated_content.h. */
#include <stdbool.h>
#include <stddef.h>
#include <stdlib.h>
#include <string.h>

#include <lexbor/core/base.h>
#include <lexbor/css/property.h>
#include <lexbor/dom/dom.h>
#include <lexbor/html/html.h>

#include "check.h"
#include "core/css/css_cascade_pass.h"
#include "core/css/css_computed_value.h"
#include "core/css/counter_style.h"
#include "core/css/css_style_declaration.h"
#include "core/css/css_value_parse.h"
#include "core/dom/pseudo_element.h"
#include "core/html/html_form.h"
#include "core/layout/box_subject.h"
#include "core/layout/counters_attachment_context.h"
#include "core/layout/generated_content.h"
#include "core/layout/replaced_element.h"
#include "core/layout/table_box.h"

static bool gc_is_before_after(lxb_css_selector_pseudo_element_id_t id)
{
    return id == LXB_CSS_SELECTOR_PSEUDO_ELEMENT_BEFORE || id == LXB_CSS_SELECTOR_PSEUDO_ELEMENT_AFTER;
}

/* §4.1's "suppressed when ... the originating element, is replaced", over the elements Chrome 155.0.8059.84
   suppresses them on, measured as getComputedStyle(el, '::before').width under `content: "AB"; display:
   inline-block` (css15-chrome/gen1.html and gen2.html in the lane scratchpad): HTML §15.4's replaced elements
   and an `object`, a `select`, a `textarea`, a `br`, a table column, and an `input` in a text-field or button
   state. An `input` in a checkbox, radio, range, color, file or date-and-time state generates them, as Blink's
   LayoutObject::CanHaveGeneratedChildren allows there. */
static bool gc_originating_suppresses(lxb_dom_element_t *el)
{
    lxb_dom_node_t *n = lxb_dom_interface_node(el);
    TableBoxKind table;

    if (n->ns == LXB_NS_HTML && lxb_html_tree_node_is(n, LXB_TAG_INPUT)) {
        switch (html_form_input_state(n)) {
        case INPUT_STATE_DATE:
        case INPUT_STATE_MONTH:
        case INPUT_STATE_WEEK:
        case INPUT_STATE_TIME:
        case INPUT_STATE_DATETIME_LOCAL:
        case INPUT_STATE_RANGE:
        case INPUT_STATE_COLOR:
        case INPUT_STATE_CHECKBOX:
        case INPUT_STATE_RADIO:
        case INPUT_STATE_FILE:
            return false;
        default:
            return true;
        }
    }
    if (n->ns == LXB_NS_HTML &&
        (lxb_html_tree_node_is(n, LXB_TAG_OBJECT) || lxb_html_tree_node_is(n, LXB_TAG_SELECT) ||
         lxb_html_tree_node_is(n, LXB_TAG_TEXTAREA) || lxb_html_tree_node_is(n, LXB_TAG_BR)))
        return true;
    table = table_box_kind(css_computed_display(el));
    if (table == TABLE_BOX_COLUMN || table == TABLE_BOX_COLUMN_GROUP) return true;
    return replaced_element_is(el);
}

lxb_dom_element_t *generated_content_box(lxb_dom_element_t *el, lxb_css_selector_pseudo_element_id_t id)
{
    lxb_dom_element_t *pe;
    char *content;
    bool none;

    DCHECK(el != NULL && gc_is_before_after(id),
           "a generated content box was asked of no element, or for a pseudo-element other than ::before and "
           "::after, the two css-pseudo-4 §4.1 generates from `content`");
    /* css-pseudo-4 §1 nests a pseudo-element only as a sub-pseudo-element, and ::before::before is none. */
    if (pseudo_element_from(el) != NULL) return NULL;
    if (gc_originating_suppresses(el)) return NULL;
    /* No author rule names the pseudo-element on `el`, so its `content` is the initial `normal`, which computes
       to none; the user-agent origin declares no ::before or ::after (cssd_cascaded_style_build's residual). */
    if (!css_cascade_pass_pseudo_styled(el, id)) return NULL;
    pe = css_cascade_pass_pseudo_element(el, id);
    content = css_computed_value(pe, "content");
    DCHECK(content != NULL, "a ::before or ::after has no computed `content`; its `Initial:` line is `normal`");
    /* css-content-3 §1: `normal` "For ::before and ::after ... computes to none", and `none` "inhibits the
       creation of the pseudo-element as if it had display: none". */
    none = strcmp(content, "none") == 0;
    free(content);
    if (none || css_display_is_box(css_computed_display(pe), CSS_KEYWORD_NONE)) return NULL;
    return pe;
}

bool generated_content_box_ask(lxb_dom_element_t *el, lxb_css_selector_pseudo_element_id_t id)
{
    DCHECK(el != NULL && gc_is_before_after(id), "a generated content box's styles were asked of no element");
    if (!cssom_style_ask(el)) return false;
    if (pseudo_element_from(el) != NULL || gc_originating_suppresses(el) || !css_cascade_pass_pseudo_styled(el, id))
        return true;
    return cssom_style_ask(css_cascade_pass_pseudo_element(el, id));
}

/* Appends `n` bytes to the record's text. */
static void gc_append(PseudoElement *pe, size_t *cap, const lxb_char_t *d, size_t n)
{
    if (pe->text_len + n + 1 > *cap) {
        size_t want = (pe->text_len + n + 1) * 2;
        lxb_char_t *t = lexbor_realloc(pe->text, want);

        CHECK(t != NULL, "generated content: OOM building a ::before or ::after text sequence");
        pe->text = t;
        *cap = want;
    }
    memcpy(pe->text + pe->text_len, d, n);
    pe->text_len += n;
    pe->text[pe->text_len] = '\0';
}

/* css-lists-3 §4.7 "Outputting Counters: the counter() and counters() functions": counter() "represents the value
   of the innermost counter ... named <counter-name> using the counter style named <counter-style>", counters()
   "the values of all the counters ... sorted in outermost-first to innermost-last order and joined by the
   specified <string>", the style `decimal` where omitted. A style of `none` represents each value as the empty
   string, as Chrome 155 does (Blink's LayoutCounter keeps CSS 2.1's `none`). */
static void gc_append_counter(PseudoElement *pe, size_t *cap, const lxb_css_property_content_item_t *it)
{
    lxb_dom_element_t *el = lxb_dom_interface_element(lxb_dom_interface_node(pe));
    bool counters = it->type == LXB_CSS_VALUE_COUNTERS;
    lxb_css_value_counter_style_t decimal = { LXB_CSS_VALUE_DECIMAL, { NULL, 0 }, LXB_CSS_VALUE__UNDEF, NULL, 0 };
    const lxb_css_value_counter_style_t *style = it->style.type == LXB_CSS_VALUE__UNDEF ? &decimal : &it->style;
    size_t n, i;
    int *v = counters_attachment_values(el, (const char *)it->str.data, it->str.length, !counters, &n);

    for (i = 0; i < n; i++) {
        if (i > 0) gc_append(pe, cap, it->separator.data, it->separator.length);
        if (style->type != LXB_CSS_VALUE_NONE) {
            char *rep = counter_style_representation(lxb_dom_interface_node(el), style, v[i]);

            gc_append(pe, cap, (const lxb_char_t *)rep, strlen(rep));
            free(rep);
        }
    }
    free(v);
}

/* Whether the computed `content` of `pe` holds counter() or counters(), whose text the counters walk builds. */
static bool gc_reads_counters(lxb_dom_element_t *pe)
{
    const lxb_css_rule_declaration_t *d;
    char *v = css_computed_value(pe, "content");
    CssValueParse vp;
    bool yes = false;
    size_t i;

    css_value_parse_begin(&vp);
    d = css_value_parse(&vp, LXB_CSS_PROPERTY_CONTENT, v, strlen(v));
    if (d != NULL && d->u.content->type == LXB_CSS_VALUE__LIST)
        for (i = 0; i < d->u.content->length; i++)
            if (d->u.content->items[i].type == LXB_CSS_VALUE_COUNTER ||
                d->u.content->items[i].type == LXB_CSS_VALUE_COUNTERS)
                yes = true;
    css_value_parse_end(&vp);
    free(v);
    return yes;
}

/* The text of the computed `content` list's items, in order (css-content-3 §1: each item "contributes an
   inline-level box ... in the order specified"). Adjacent anonymous inline runs under one style are one text
   sequence to css-text-3, which collapses white space "even across multiple strings" (§2's Note). */
void generated_content_build_text(lxb_dom_element_t *el)
{
    PseudoElement *pe = pseudo_element_from(el);
    const lxb_css_property_content_t *c;
    const lxb_css_rule_declaration_t *d;
    char *v, bbuf[200];
    CssValueParse vp;
    size_t i, cap = 0;

    DCHECK(pe != NULL && gc_is_before_after(pe->id) && !pe->text_built,
           "a generated box's text was built for something other than an unbuilt ::before or ::after record");
    v = css_computed_value(el, "content");
    DCHECK(v != NULL, "a generated box has no computed `content`");
    css_value_parse_begin(&vp);
    d = css_value_parse(&vp, LXB_CSS_PROPERTY_CONTENT, v, strlen(v));
    c = d != NULL ? d->u.content : NULL;
    DCHECKF(c != NULL && c->type == LXB_CSS_VALUE__LIST,
            "`content: %s` on a generated box is not a <content-list>, which is the one value that is neither "
            "`normal` nor `none` that css_computed_value.c's computed_content answers", v);
    for (i = 0; c != NULL && c->type == LXB_CSS_VALUE__LIST && i < c->length; i++) {
        const lxb_css_property_content_item_t *it = &c->items[i];

        switch (it->type) {
        case LXB_CSS_VALUE__STRING:
            gc_append(pe, &cap, it->str.data, it->str.length);
            break;
        case LXB_CSS_VALUE_COUNTER:
        case LXB_CSS_VALUE_COUNTERS:
            gc_append_counter(pe, &cap, it);
            break;
        case LXB_CSS_VALUE_OPEN_QUOTE:
        case LXB_CSS_VALUE_CLOSE_QUOTE:
        case LXB_CSS_VALUE_NO_OPEN_QUOTE:
        case LXB_CSS_VALUE_NO_CLOSE_QUOTE:
            DFAILF("%s has `content: %s`: css-content-3 §4.2 \"Inserting Quotes with the content Property\" makes "
                   "each quote value a string from `quotes` and the nesting level, which the quote items before "
                   "it in the document move. Build the nesting level and this item's string",
                   box_subject(el, bbuf, sizeof bbuf), v);
            break;
        case LXB_CSS_VALUE__URL:
            DFAILF("%s has `content: %s`: css-content-3 §2 makes an <image> item \"an anonymous inline replaced "
                   "element filled with the specified <image>\", and a lone one a <content-replacement>. Build "
                   "the image's fetch and that replaced box", box_subject(el, bbuf, sizeof bbuf), v);
            break;
        default:
            DFAILF("%s has `content: %s`: an item lexbor's content row does not type", box_subject(el, bbuf,
                   sizeof bbuf), v);
            break;
        }
    }
    css_value_parse_end(&vp);
    free(v);
    pe->text_built = true;
}

bool generated_content_text_ask(lxb_dom_element_t *box)
{
    PseudoElement *pe = pseudo_element_from(box);

    DCHECK(pe != NULL && gc_is_before_after(pe->id),
           "a generated content text was asked of something other than a ::before or ::after record");
    if (pe->text_built || !gc_reads_counters(box)) return true;
    return counters_attachment_walk_to(box, true);
}

const lxb_char_t *generated_content_text(lxb_dom_element_t *box, size_t *len)
{
    PseudoElement *pe = pseudo_element_from(box);

    DCHECK(pe != NULL && gc_is_before_after(pe->id),
           "a generated content text was asked of something other than a ::before or ::after record");
    if (!pe->text_built) {
        if (gc_reads_counters(box)) counters_attachment_walk_to(box, false);
        else generated_content_build_text(box);
    }
    *len = pe->text_len;
    return pe->text != NULL ? pe->text : (const lxb_char_t *)"";
}
