/* See rich_editor.h. The measured cases are Chrome 159.0.8154.112's. */
#include <math.h>
#include <stdlib.h>
#include <string.h>

#include <lexbor/html/html.h>

#include "check.h"
#include "core/clipboard/data_transfer.h"
#include "core/css/css_computed_value.h"
#include "core/css/css_style_declaration.h"
#include "core/dom/abstract_range.h"
#include "core/dom/document.h"
#include "core/dom/element.h"
#include "core/dom/node.h"
#include "core/dom/range.h"
#include "core/dom/selection.h"
#include "core/editing/dom_edit.h"
#include "core/editing/page_place.h"
#include "core/editing/rich_editor.h"
#include "core/editing/undo_stack.h"
#include "core/events/input_event.h"
#include "core/html/global_attributes.h"
#include "core/html/html_form.h"
#include "core/layout/replaced_element.h"
#include "core/layout/white_space.h"
#include "solver/dom_cow.h"
#include "solver/rest_unit.h"

enum { RE_RANGE = 0, RE_BEFOREINPUT, RE_HISTORY, RE_DELETE, RE_MERGE, RE_TIDY, RE_INSERT, RE_SPACES, RE_REVEAL, RE_INPUT };

static lxb_dom_node_t *re_document(JSContext *ctx) { return node_of(document_object(ctx)); }

static JSValue re_wrap(JSContext *ctx, lxb_dom_node_t *n)
{
    JSValue v = node_wrap(ctx, n);

    CHECK(!JS_IsException(v), "rich editor: OOM wrapping a node");
    return v;
}

static JSValue re_range(JSContext *ctx, PagePlace start, PagePlace end)
{
    JSValue a = re_wrap(ctx, start.node), b = re_wrap(ctx, end.node), r = range_new_bp(ctx, a, start.offset, b, end.offset);

    CHECK(!JS_IsException(r), "rich editor: OOM building a range");
    JS_FreeValue(ctx, a);
    JS_FreeValue(ctx, b);
    return r;
}

static PagePlace re_start(JSValueConst range)
{
    const RangeBounds *b = abstract_range_of(range);

    return (PagePlace){ node_of(b->start_node), b->start_off };
}

static PagePlace re_end(JSValueConst range)
{
    const RangeBounds *b = abstract_range_of(range);

    return (PagePlace){ node_of(b->end_node), b->end_off };
}

static void re_set(JSContext *ctx, JSValue *slot, JSValue v)
{
    JS_FreeValue(ctx, *slot);
    *slot = v;
}

/* The caret once the phase's changes are made. */
static void re_caret(JSContext *ctx, RichEditorRun *r, lxb_dom_node_t *n, uint32_t offset)
{
    re_set(ctx, &r->caret_node, re_wrap(ctx, n));
    r->caret_offset = offset;
}

/* A selection as the undo stack keeps it. Owned. */
static JSValue re_selection(JSContext *ctx, const SelectionPoints *p)
{
    JSValue list = JS_NewArray(ctx);

    CHECK(!JS_IsException(list), "rich editor: OOM recording a selection");
    JS_DefinePropertyValueUint32(ctx, list, 0, re_wrap(ctx, p->start_node), JS_PROP_C_W_E);
    JS_DefinePropertyValueUint32(ctx, list, 1, JS_NewUint32(ctx, p->start), JS_PROP_C_W_E);
    JS_DefinePropertyValueUint32(ctx, list, 2, re_wrap(ctx, p->end_node), JS_PROP_C_W_E);
    JS_DefinePropertyValueUint32(ctx, list, 3, JS_NewUint32(ctx, p->end), JS_PROP_C_W_E);
    JS_DefinePropertyValueUint32(ctx, list, 4, JS_NewUint32(ctx, p->backward), JS_PROP_C_W_E);
    return list;
}

static bool is_history(const RichEditorRun *r) { return r->command == EDITOR_UNDO || r->command == EDITOR_REDO; }

/* ---- the tree ------------------------------------------------------------------------------------------------ */

static bool is_text(const lxb_dom_node_t *n) { return n != NULL && n->type == LXB_DOM_NODE_TYPE_TEXT; }

static bool is_tag(const lxb_dom_node_t *n, lxb_tag_id_t tag)
{
    return n != NULL && n->type == LXB_DOM_NODE_TYPE_ELEMENT && n->ns == LXB_NS_HTML && n->local_name == tag;
}

static bool is_br(const lxb_dom_node_t *n) { return is_tag(n, LXB_TAG_BR); }
static bool is_list(const lxb_dom_node_t *n) { return is_tag(n, LXB_TAG_UL) || is_tag(n, LXB_TAG_OL); }

static bool is_block_ask(lxb_dom_node_t *n, bool *block)
{
    CssDisplay d;

    *block = false;
    if (n->type != LXB_DOM_NODE_TYPE_ELEMENT) return true;
    if (!cssom_style_ask(lxb_dom_interface_element(n))) return false;
    d = css_computed_display(lxb_dom_interface_element(n));
    *block = !css_display_spells(d, CSS_KEYWORD_INLINE) && !css_display_spells(d, CSS_KEYWORD_CONTENTS) &&
             !css_display_spells(d, CSS_KEYWORD_INLINE_BLOCK) && !css_display_spells(d, CSS_KEYWORD_NONE);
    return true;
}

/* The nearest block `n` is in, up to the host. */
static bool block_of_ask(lxb_dom_node_t *n, lxb_dom_node_t *host, lxb_dom_node_t **block)
{
    bool is = false;

    for (*block = n; *block != host; *block = (*block)->parent) {
        if (!is_block_ask(*block, &is)) return false;
        if (is) return true;
    }
    return true;
}

/* The white space of the text a place is in. */
static bool white_space_ask(PagePlace at, WhiteSpaceRules *w)
{
    lxb_dom_node_t *el = is_text(at.node) ? at.node->parent : at.node;

    *w = (WhiteSpaceRules){ TEXT_RUN_SPACE_COLLAPSIBLE, false, true };
    if (el->type != LXB_DOM_NODE_TYPE_ELEMENT) return true;
    if (!cssom_style_ask(lxb_dom_interface_element(el))) return false;
    *w = white_space_rules(lxb_dom_interface_element(el));
    return true;
}

static lxb_dom_node_t *child_at(lxb_dom_node_t *n, uint32_t offset)
{
    lxb_dom_node_t *c = n->first_child;

    while (c != NULL && offset-- > 0) c = c->next;
    return c;
}

/* The next node after `n` and all it holds, under `root`. */
static lxb_dom_node_t *after_all(lxb_dom_node_t *n, const lxb_dom_node_t *root)
{
    while (n != root && n->next == NULL) n = n->parent;
    return n == root ? NULL : n->next;
}

static lxb_dom_node_t *next_node(lxb_dom_node_t *n, const lxb_dom_node_t *root)
{
    return n->first_child != NULL ? n->first_child : after_all(n, root);
}

/* The first node after `at` that is not all before it, under `root`. */
static lxb_dom_node_t *node_after(PagePlace at, const lxb_dom_node_t *root)
{
    lxb_dom_node_t *c = is_text(at.node) ? NULL : child_at(at.node, at.offset);

    return c != NULL ? c : after_all(at.node, root);
}

/* Whether `n` by itself puts something on a line: a text that is not all white space, a break, or a box with content that is
   not the tree's. */
static bool shows(lxb_dom_node_t *n)
{
    const lxb_dom_character_data_t *cd = (const lxb_dom_character_data_t *)n;
    size_t i;

    if (is_text(n)) {
        for (i = 0; i < cd->data.length; i++)
            if (strchr(" \t\n\r\f", cd->data.data[i]) == NULL) return true;
        return false;
    }
    return n->type == LXB_DOM_NODE_TYPE_ELEMENT &&
           (is_br(n) || is_tag(n, LXB_TAG_HR) || html_form_input_state(n) != INPUT_STATE_NONE || html_form_is_textarea(n) ||
            replaced_element_of(lxb_dom_interface_element(n)).replaced);
}

/* Whether anything from `n` on, up to `end` or to the end of `root`, shows, `skip` and what it holds left out. */
static bool shows_from(lxb_dom_node_t *n, const lxb_dom_node_t *end, const lxb_dom_node_t *root, const lxb_dom_node_t *skip)
{
    while (n != NULL && n != end) {
        if (n == skip) {
            n = after_all(n, root);
            continue;
        }
        if (shows(n)) return true;
        n = next_node(n, root);
    }
    return false;
}

/* The break that ends `root` with nothing on its line after `at`, which only holds the line's place; NULL for none. */
static lxb_dom_node_t *placeholder_after(PagePlace at, const lxb_dom_node_t *root, const lxb_dom_node_t *skip)
{
    lxb_dom_node_t *n;

    if (is_text(at.node) && at.offset < node_length(at.node)) return NULL;
    for (n = node_after(at, root); n != NULL && !shows(n); n = next_node(n, root)) {}
    return is_br(n) && !shows_from(after_all(n, root), NULL, root, skip) ? n : NULL;
}

/* What is on the line of `at`, a place in `block`: whether anything is before it there, and what comes after it first, NULL for
   nothing before the line's block, or a block in it, ends it. `skip` and what it holds are left out. */
typedef struct { bool before; lxb_dom_node_t *after; } Line;

static bool line_ask(PagePlace at, lxb_dom_node_t *block, const lxb_dom_node_t *skip, Line *line)
{
    lxb_dom_node_t *n, *stop = is_text(at.node) ? at.node : node_after(at, block);
    bool is = false;

    *line = (Line){ false, NULL };
    for (n = block->first_child; n != NULL && n != stop;) {
        if (n == skip) {
            n = after_all(n, block);
            continue;
        }
        if (!is_block_ask(n, &is)) return false;
        if (is || shows(n)) line->before = !is && !is_br(n);
        n = is ? after_all(n, block) : next_node(n, block);
    }
    if (is_text(at.node) && at.offset > 0) line->before = true;
    if (is_text(at.node) && at.offset < node_length(at.node)) {
        line->after = at.node;
        return true;
    }
    for (n = node_after(at, block); n != NULL; n = next_node(n, block)) {
        if (n == skip) {
            if ((n = after_all(n, block)) == NULL) break;
        }
        if (!is_block_ask(n, &is)) return false;
        if (is) break;
        if (!shows(n)) continue;
        line->after = n;
        break;
    }
    return true;
}

/* The Text node `n` ends, or begins, with, or `n` itself; NULL where that is no text. */
static lxb_dom_node_t *last_text(lxb_dom_node_t *n)
{
    while (n != NULL && !is_text(n)) n = n->last_child;
    return n;
}

static lxb_dom_node_t *first_text(lxb_dom_node_t *n)
{
    while (n != NULL && !is_text(n)) n = n->first_child;
    return n;
}

static lxb_dom_node_t *new_text(JSContext *ctx, const lxb_dom_node_t *host, JSValueConst text)
{
    size_t n = 0;
    const char *s = JS_ToCStringLen(ctx, &n, text);
    lxb_dom_text_t *t;

    CHECK(s != NULL, "rich editor: a text could not be read");
    t = lxb_dom_document_create_text_node(host->owner_document, (const lxb_char_t *)s, n);
    CHECK(t != NULL, "rich editor: OOM making a Text node");
    dom_cow_note_created(lxb_dom_interface_node(t));   /* the delta owns it */
    JS_FreeCString(ctx, s);
    return lxb_dom_interface_node(t);
}

static lxb_dom_node_t *new_element(const lxb_dom_node_t *host, const char *name)
{
    lxb_dom_element_t *e = document_create_element_html(host->owner_document, name, strlen(name));

    CHECK(e != NULL, "rich editor: OOM making an element");
    dom_cow_note_created(lxb_dom_interface_node(e));
    return lxb_dom_interface_node(e);
}

/* The code units [`from`, `to`) of `n`, as a string. Owned. */
static JSValue text_data(JSContext *ctx, const lxb_dom_node_t *n, uint32_t from, uint32_t to)
{
    const lxb_dom_character_data_t *cd = (const lxb_dom_character_data_t *)n;
    size_t a = node_cd_byte_of(n, from), b = node_cd_byte_of(n, to);
    JSValue v = JS_NewStringLen(ctx, (const char *)cd->data.data + a, b - a);

    CHECK(!JS_IsException(v), "rich editor: OOM reading a text");
    return v;
}

static bool is_space(uint32_t u) { return u == ' ' || u == 0xA0 || u == '\n' || u == '\t'; }

/* The code unit of `n` at `i`. */
static uint32_t unit_at(const lxb_dom_node_t *n, uint32_t i)
{
    const lxb_dom_character_data_t *cd = (const lxb_dom_character_data_t *)n;
    const lxb_char_t *p = cd->data.data + node_cd_byte_of(n, i);

    /* U+00A0 is the one character asked about that has two bytes. */
    return p[0] == 0xC2 && p[1] == 0xA0 ? 0xA0 : p[0];
}

/* ---- the changes --------------------------------------------------------------------------------------------- */

/* [`from`, `to`) of the text `n` replaced by `with`, UTF-8. */
static void put_text(JSContext *ctx, RichEditorRun *r, lxb_dom_node_t *n, uint32_t from, uint32_t to, const char *with)
{
    JSValue v;

    if (from == to && *with == '\0') return;
    v = JS_NewString(ctx, with);
    CHECK(!JS_IsException(v), "rich editor: OOM building a text");
    dom_edit_text(ctx, r->plan, n, from, to - from, v);
    JS_FreeValue(ctx, v);
}

/* An element like `of`, with its attributes and none of what it holds. */
static lxb_dom_node_t *new_like(JSContext *ctx, RichEditorRun *r, lxb_dom_node_t *of)
{
    size_t n = 0;
    const lxb_char_t *name = lxb_dom_element_local_name(lxb_dom_interface_element(of), &n);
    lxb_dom_element_t *e = document_create_element_html(of->owner_document, (const char *)name, n);

    CHECK(e != NULL, "rich editor: OOM making an element");
    dom_cow_note_created(lxb_dom_interface_node(e));
    dom_edit_attributes(ctx, r->plan, lxb_dom_interface_node(e), of);
    return lxb_dom_interface_node(e);
}

/* `n` and its siblings up to `end`, moved into `to` before `before`. */
static void move(JSContext *ctx, RichEditorRun *r, lxb_dom_node_t *n, const lxb_dom_node_t *end, lxb_dom_node_t *to,
                 lxb_dom_node_t *before)
{
    for (; n != NULL && n != end; n = n->next) {
        dom_edit_remove(ctx, r->plan, n);
        dom_edit_insert(ctx, r->plan, n, to, before);
    }
}

/* What follows a place in a block: `made`, a new node with what the cut inline boxes and text held after it, or NULL, and the
   block's children from `next` on. `text` is the Text node it begins with, NULL for none. */
typedef struct { lxb_dom_node_t *made, *next, *text; } Rest;

/* Cuts the text and the inline boxes `at` is in, up to `block`. */
static Rest cut_at(JSContext *ctx, RichEditorRun *r, PagePlace at, lxb_dom_node_t *block)
{
    lxb_dom_node_t *n = at.node, *like;
    Rest rest = { NULL, NULL, NULL };
    uint32_t len;
    JSValue data;

    if (is_text(n)) {
        len = node_length(n);
        if (at.offset == 0) {
            rest.next = n;
        } else {
            rest.next = n->next;
            if (at.offset < len) {
                data = text_data(ctx, n, at.offset, len);
                rest.made = rest.text = new_text(ctx, block, data);
                JS_FreeValue(ctx, data);
                put_text(ctx, r, n, at.offset, len, "");
            }
        }
        n = n->parent;
    } else {
        rest.next = child_at(n, at.offset);
    }
    for (;; n = n->parent) {
        if (rest.text == NULL && rest.made == NULL) rest.text = first_text(rest.next);
        if (n == block) return rest;
        if (rest.made == NULL && rest.next == NULL) {
            rest.next = n->next;
        } else if (rest.made == NULL && rest.next == n->first_child) {
            rest.next = n;
        } else {
            like = new_like(ctx, r, n);
            if (rest.made != NULL) dom_edit_insert(ctx, r->plan, rest.made, like, NULL);
            move(ctx, r, rest.next, NULL, like, NULL);
            rest.made = like;
            rest.next = n->next;
        }
    }
}

/* Copies into `block`, which is new, the inline boxes around `at` that end at `old`, and a break in the innermost, which is
   returned: a line that keeps their style. */
static lxb_dom_node_t *put_empty_line(JSContext *ctx, RichEditorRun *r, PagePlace at, const lxb_dom_node_t *old, lxb_dom_node_t *block)
{
    lxb_dom_node_t *n = is_text(at.node) ? at.node->parent : at.node, *line = NULL, *like, *top;

    top = new_element(block, "br");
    for (; n != old; n = n->parent) {
        if (is_tag(n, LXB_TAG_A)) continue;
        like = new_like(ctx, r, n);
        dom_edit_insert(ctx, r->plan, top, like, NULL);
        if (line == NULL) line = like;
        top = like;
    }
    dom_edit_insert(ctx, r->plan, top, block, NULL);
    return line != NULL ? line : block;
}

/* ---- the phases ---------------------------------------------------------------------------------------------- */

static bool deletes(EditorCommand c)
{
    return (c >= EDITOR_DELETE_BACKWARD && c <= EDITOR_DELETE_TO_BEGINNING_OF_LINE) || c == EDITOR_CUT;
}

/* A caret that stands between blocks, in the block after it or, at the end, the one before. */
static bool into_block_ask(PagePlace *at)
{
    lxb_dom_node_t *c;
    bool block = false;

    while (!is_text(at->node)) {
        for (c = child_at(at->node, at->offset); is_text(c) && !shows(c); c = c->next) {}
        if (c != NULL) {
            if (!is_block_ask(c, &block)) return false;
            if (!block || shows(c)) return true;
            *at = (PagePlace){ c, 0 };
            continue;
        }
        for (c = at->node->last_child; is_text(c) && !shows(c); c = c->prev) {}
        if (c == NULL) return true;
        if (!is_block_ask(c, &block)) return false;
        if (!block || shows(c)) return true;
        *at = (PagePlace){ c, node_length(c) };
    }
    return true;
}

static bool ends_in_feed(const lxb_dom_node_t *text)
{
    uint32_t len = node_length(text);

    return len > 0 && unit_at(text, len - 1) == '\n';
}

/* The caret `*at` in `block` as the end of the text before it, where there is one on its line, or the start of the one after:
   Blink's canonical position. */
static bool in_text_ask(PagePlace *at, lxb_dom_node_t *block)
{
    lxb_dom_node_t *top, *text, *n;
    bool is = false;

    if (!is_text(at->node)) {
        top = at->offset > 0 ? child_at(at->node, at->offset - 1) : NULL;
        n = child_at(at->node, at->offset);
        if (top != NULL && !is_block_ask(top, &is)) return false;
        if (!is && (text = last_text(top)) != NULL) *at = (PagePlace){ text, node_length(text) };
        else if ((text = first_text(n)) != NULL) *at = (PagePlace){ text, 0 };
        else return true;
    }
    if (at->offset != 0 || node_length(at->node) == 0) return true;
    for (top = at->node; top != block && top->prev == NULL; top = top->parent) {}
    if (top == block) return true;
    if (!is_block_ask(top->prev, &is)) return false;
    if (!is && (text = last_text(top->prev)) != NULL && !ends_in_feed(text)) *at = (PagePlace){ text, node_length(text) };
    return true;
}

/* The place a typed text goes for a caret at `at` in text: outside a link the caret stands at an end of. */
static PagePlace out_of_link(PagePlace at, const lxb_dom_node_t *block)
{
    lxb_dom_node_t *link, *n;
    bool starts = at.offset == 0, ends;

    if (!is_text(at.node)) return at;
    ends = at.offset == node_length(at.node);
    for (link = at.node; link != block && !is_tag(link, LXB_TAG_A); link = link->parent) {}
    if (link == block) return at;
    for (n = at.node; n != link; n = n->parent) {
        starts = starts && n->prev == NULL;
        ends = ends && n->next == NULL;
    }
    if (ends && is_text(link->next)) return (PagePlace){ link->next, 0 };
    return ends || starts ? (PagePlace){ link->parent, node_index(link) + ends } : at;
}

/* What the command replaces: the selection, or for a deletion at a caret what it reaches. */
static bool range_ask(JSContext *ctx, RichEditorRun *r)
{
    lxb_dom_node_t *host = node_of(r->host), *block;
    PagePlace start, end, to;
    SelectionPoints p;
    PageMove how;
    double goal = NAN;
    bool back;

    if (!selection_points(ctx, re_document(ctx), &p)) return true;
    start = (PagePlace){ p.start_node, p.start };
    end = (PagePlace){ p.end_node, p.end };
    if (is_history(r) && !node_is_inclusive_ancestor(host, start.node)) start = end = (PagePlace){ host, 0 };
    if (page_place_compare(start, end) == 0) {
        if (!into_block_ask(&start) || !block_of_ask(start.node, host, &block) || !in_text_ask(&start, block)) return false;
        end = start;
    }
    if (page_place_compare(start, end) == 0 && deletes((EditorCommand)r->command) && r->command != EDITOR_CUT) {
        back = r->command != EDITOR_DELETE_FORWARD && r->command != EDITOR_DELETE_WORD_FORWARD;
        how = r->command == EDITOR_DELETE_BACKWARD        ? PAGE_MOVE_BACKSPACE
              : r->command == EDITOR_DELETE_FORWARD       ? PAGE_MOVE_RIGHT
              : r->command == EDITOR_DELETE_WORD_BACKWARD ? PAGE_MOVE_WORD_LEFT
              : r->command == EDITOR_DELETE_WORD_FORWARD  ? PAGE_MOVE_WORD_RIGHT
                                                          : PAGE_MOVE_LINE_START;
        if (!page_place_move_ask(start, how, host, &goal, &to)) return false;
        if (page_place_compare(to, start) != 0) {
            if (back) start = to;
            else end = to;
            /* A paragraph's start is given by its block, as Blink's canonical position there. */
            if (!block_of_ask(end.node, host, &block)) return false;
            if (block != host && first_text(block) == end.node && end.offset == 0) end = (PagePlace){ block, 0 };
            /* What stands before a text's start is a line's break or an image: the place just after it. */
            if (is_text(end.node) && end.offset == 0 && end.node->prev != NULL && shows(end.node->prev) && !is_text(end.node->prev)) {
                end = (PagePlace){ end.node->parent, node_index(end.node) };
                if (back) start = (PagePlace){ end.node, end.offset - 1 };
            }
            if (page_place_compare(start, end) > 0) start = end;
        }
    }
    re_set(ctx, &r->range, re_range(ctx, start, end));
    return true;
}

/* The empty item `li` ends its list, or this level of it: a line of its own after the items before it, with a list like this
   one for those after it. */
static void leave_list(JSContext *ctx, RichEditorRun *r, lxb_dom_node_t *li)
{
    lxb_dom_node_t *list = li->parent, *host = node_of(r->host), *outer = list->parent, *line, *to = outer, *before = list->next;
    lxb_dom_node_t *more;
    bool any = shows_from(list->first_child, li, list, NULL), inner = is_tag(outer, LXB_TAG_LI) && outer != host;
    bool follows = shows_from(after_all(li, list), NULL, list, NULL);

    line = new_element(host, inner || is_list(outer) ? "li" : "div");
    dom_edit_insert(ctx, r->plan, new_element(host, "br"), line, NULL);
    if (inner) {
        to = outer->parent;
        before = outer->next;
        dom_edit_remove(ctx, r->plan, list);
        if (any) dom_edit_insert(ctx, r->plan, list, to, before);
    }
    dom_edit_insert(ctx, r->plan, line, to, any || inner ? before : list);
    if (follows && (any || inner)) {
        more = new_like(ctx, r, list);
        move(ctx, r, li->next, NULL, more, NULL);
        dom_edit_insert(ctx, r->plan, more, to, before);
    }
    dom_edit_remove(ctx, r->plan, li);
    if (!any && !follows && !inner) dom_edit_remove(ctx, r->plan, list);
    re_caret(ctx, r, line, 0);
}

/* DOM §5.6's delete contents: the text the range cuts, and each node it holds. A Backspace that reaches nothing from an empty
   line of its own begins the host anew where that is all it holds. */
static bool delete_ask(JSContext *ctx, RichEditorRun *r)
{
    const PagePlace s = re_start(r->range), e = re_end(r->range);
    lxb_dom_node_t *host = node_of(r->host), *n, *root, *from, *to;

    re_caret(ctx, r, s.node, s.offset);
    re_set(ctx, &r->end_block, JS_NULL);
    r->cuts = page_place_compare(s, e) != 0;
    if (!block_of_ask(s.node, host, &from)) return false;
    if (!r->cuts) {
        n = placeholder_after((PagePlace){ from, 0 }, from, NULL);
        if (r->command != EDITOR_DELETE_BACKWARD || from == host || n == NULL) return true;
        if (is_tag(from, LXB_TAG_LI) && is_list(from->parent)) {
            leave_list(ctx, r, from);
        } else if (!shows_from(host->first_child, NULL, host, from)) {
            for (n = host->first_child; n != NULL; n = n->next) dom_edit_remove(ctx, r->plan, n);
            re_caret(ctx, r, host, 0);
        }
        return true;
    }
    if (!block_of_ask(e.node, host, &to)) return false;
    if (from != to) r->end_block = re_wrap(ctx, to);
    if (s.node == e.node && is_text(s.node)) {
        put_text(ctx, r, s.node, s.offset, e.offset, "");
        return true;
    }
    for (root = s.node; !node_is_inclusive_ancestor(root, e.node); root = root->parent) {}
    if (is_text(s.node)) put_text(ctx, r, s.node, s.offset, node_length(s.node), "");
    for (n = is_text(root) ? NULL : root->first_child; n != NULL;) {
        const PagePlace at = { n->parent, node_index(n) }, past = { n->parent, at.offset + 1 };

        if (page_place_compare(at, e) >= 0) break;
        if (page_place_compare(s, at) <= 0 && page_place_compare(past, e) <= 0) {
            dom_edit_remove(ctx, r->plan, n);
            n = after_all(n, root);
        } else {
            n = page_place_compare(past, s) > 0 ? next_node(n, root) : after_all(n, root);
        }
    }
    if (is_text(e.node)) put_text(ctx, r, e.node, 0, e.offset, "");
    return true;
}

static const lxb_dom_node_t *cell_of(const lxb_dom_node_t *n, const lxb_dom_node_t *host)
{
    while (n != host && !is_tag(n, LXB_TAG_TD) && !is_tag(n, LXB_TAG_TH) && !is_tag(n, LXB_TAG_CAPTION)) n = n->parent;
    return n;
}

/* The line a deletion ended on, brought to the end of the caret's own: up to its break or the next block, out of its block and
   the inline boxes that go on after it, which leave with it where nothing else is there. */
static bool merge_ask(JSContext *ctx, RichEditorRun *r)
{
    const PagePlace at = re_start(r->caret);
    lxb_dom_node_t *host = node_of(r->host), *b = JS_IsNull(r->end_block) ? NULL : node_of(r->end_block), *a, *c, *first, *n, *ref;
    lxb_dom_node_t *br = NULL, *hold;
    PagePlace end;
    Rest rest;
    JSValue text;
    bool block = false, any;

    re_caret(ctx, r, at.node, at.offset);
    if (b == NULL || !node_is_connected(b)) return true;
    if (!block_of_ask(at.node, host, &a)) return false;
    if (a == b || cell_of(a, host) != cell_of(b, host)) return true;
    first = b->first_child;
    if (node_is_inclusive_ancestor(b, a)) {
        for (c = a; c->parent != b; c = c->parent) {}
        first = c->next;
    }
    if (first == NULL) return true;
    /* Its line ends at a break, at a block, or with its own block. */
    end = (PagePlace){ b, node_length(b) };
    for (n = first; n != NULL; n = next_node(n, b)) {
        if (!is_block_ask(n, &block)) return false;
        if (!block && !is_br(n)) continue;
        br = block ? NULL : n;
        end = (PagePlace){ n->parent, node_index(n) + !block };
        break;
    }
    any = shows_from(first, br != NULL ? br : child_at(end.node, end.offset), b, NULL);
    /* Where the caret's own line goes on to: after the top of what holds the caret in its block. */
    if (at.node == a) {
        ref = child_at(a, at.offset);
    } else {
        for (c = at.node; c->parent != a; c = c->parent) {}
        ref = c->next;
    }
    hold = any ? placeholder_after(at, a, node_is_inclusive_ancestor(a, b) ? b : NULL) : NULL;
    if (hold != NULL) {
        if (hold == ref) ref = ref->next;
        dom_edit_remove(ctx, r->plan, hold);
    }
    rest = cut_at(ctx, r, end, b);
    if (br != NULL) dom_edit_remove(ctx, r->plan, br);
    if (any && is_text(at.node) && at.offset == node_length(at.node) && at.node->next == ref && is_text(first) &&
        first != rest.next) {
        /* The two texts that meet become one, as Blink's MergeParagraphs leaves them. */
        text = text_data(ctx, first, 0, node_length(first));
        dom_edit_text(ctx, r->plan, at.node, at.offset, 0, text);
        JS_FreeValue(ctx, text);
        dom_edit_remove(ctx, r->plan, first);
        first = first->next;
    }
    for (n = first; n != NULL && n != rest.next; n = n->next)
        if (n != br) {
            dom_edit_remove(ctx, r->plan, n);
            if (any) dom_edit_insert(ctx, r->plan, n, a, ref);
        }
    if (rest.made != NULL) dom_edit_insert(ctx, r->plan, rest.made, b, rest.next);
    if (rest.made == NULL && !node_is_inclusive_ancestor(b, a) && !shows_from(rest.next, NULL, b, NULL)) {
        while (b->parent != host && !node_is_inclusive_ancestor(b->parent, a) &&
               !shows_from(b->parent->first_child, NULL, b->parent, b))
            b = b->parent;
        dom_edit_remove(ctx, r->plan, b);
    }
    return true;
}

/* An empty text a deletion left goes, with the inline boxes it was all of, and a line left without content gets the break
   that holds its place. A text to be typed takes the place of what was there instead. */
static bool tidy_ask(JSContext *ctx, RichEditorRun *r)
{
    PagePlace at = re_start(r->caret);
    lxb_dom_node_t *host = node_of(r->host), *block, *top = at.node, *t, *gone = NULL, *next;
    Line line;

    re_caret(ctx, r, at.node, at.offset);
    if (!r->cuts || (is_text(top) && (node_length(top) > 0 || JS_IsString(r->text)))) return true;
    if (!block_of_ask(at.node, host, &block)) return false;
    if (top != block && top->first_child == NULL) {
        while (top->parent != block && top->prev == NULL && top->next == NULL) top = top->parent;
        gone = top;
        at = (PagePlace){ top->parent, node_index(top) };
    }
    if (!line_ask(at, block, gone, &line)) return false;
    next = gone != NULL ? gone->next : child_at(at.node, at.offset);
    if (gone != NULL) dom_edit_remove(ctx, r->plan, gone);
    re_caret(ctx, r, at.node, at.offset);
    if (line.before || line.after != NULL) {
        t = line.before && at.offset > 0 ? last_text(child_at(at.node, at.offset - 1)) : NULL;
        if (t != NULL) re_caret(ctx, r, t, node_length(t));
        else if (is_text(line.after) && (t = first_text(next)) != NULL) re_caret(ctx, r, t, 0);
    } else if (!JS_IsString(r->text)) {
        dom_edit_insert(ctx, r->plan, new_element(host, "br"), at.node, next);
    }
    return true;
}

/* `text` at the caret. */
static bool insert_text_ask(JSContext *ctx, RichEditorRun *r, JSValueConst text)
{
    PagePlace at = re_start(r->caret);
    lxb_dom_node_t *host = node_of(r->host), *block, *t, *hold;
    size_t added = 0;
    const uint16_t *s = JS_ToCStringLenUTF16(ctx, &added, text);
    WhiteSpaceRules w;
    uint32_t len;

    CHECK(s != NULL, "rich editor: an inserted text could not be measured");
    JS_FreeCStringUTF16(ctx, s);
    if (!block_of_ask(at.node, host, &block) || !white_space_ask(at, &w)) return false;
    if (!in_text_ask(&at, block)) return false;
    at = out_of_link(at, block);
    hold = placeholder_after(at, block, NULL);
    /* The break stands after this line's text already, or holds the line this text is the first of. */
    if (hold != NULL && !is_text(at.node) && hold == child_at(at.node, at.offset)) dom_edit_remove(ctx, r->plan, hold);
    if (!is_text(at.node)) {
        t = new_text(ctx, host, text);
        dom_edit_insert(ctx, r->plan, t, at.node, hold != NULL && hold == child_at(at.node, at.offset)
                                                      ? hold->next : child_at(at.node, at.offset));
        re_caret(ctx, r, t, (uint32_t)added);
    } else {
        len = node_length(at.node);
        /* So does the line feed a preserved line break puts after itself at a block's end. */
        if (w.preserve_breaks && at.offset + 1 == len && unit_at(at.node, at.offset) == '\n' &&
            (at.offset == 0 || unit_at(at.node, at.offset - 1) == '\n') && !shows_from(after_all(at.node, block), NULL, block, NULL))
            put_text(ctx, r, at.node, at.offset, len, "");
        dom_edit_text(ctx, r->plan, at.node, at.offset, 0, text);
        re_caret(ctx, r, at.node, at.offset + (uint32_t)added);
    }
    r->added = (uint32_t)added;
    return true;
}

static lxb_dom_node_t *new_break(JSContext *ctx, const lxb_dom_node_t *host, WhiteSpaceRules w)
{
    JSValue feed;
    lxb_dom_node_t *n;

    if (!w.preserve_breaks) return new_element(host, "br");
    feed = JS_NewString(ctx, "\n");
    CHECK(!JS_IsException(feed), "rich editor: OOM building a line feed");
    n = new_text(ctx, host, feed);
    JS_FreeValue(ctx, feed);
    return n;
}

/* A line's break at the caret, a line feed where the white space keeps one, with one more where nothing would follow it on its
   line. */
static bool insert_line_break_ask(JSContext *ctx, RichEditorRun *r)
{
    const PagePlace at = re_start(r->caret);
    lxb_dom_node_t *host = node_of(r->host), *block, *parent = at.node, *before, *n, *second, *rest = NULL;
    WhiteSpaceRules w;
    JSValue data;
    uint32_t len;
    bool last;

    if (!block_of_ask(at.node, host, &block) || !white_space_ask(at, &w)) return false;
    if (is_tag(block, LXB_TAG_PRE)) w.preserve_breaks = false;   /* there too Chrome 159.0.8154.112 puts an element */
    len = is_text(at.node) ? node_length(at.node) : 0;
    last = at.offset >= len && !shows_from(node_after(at, block), NULL, block, NULL);
    /* There a line feed that ends the block holds the line already. */
    for (n = last && w.preserve_breaks ? node_after(at, block) : NULL; n != NULL && last; n = next_node(n, block))
        last = !is_text(n) || node_length(n) == 0;
    if (is_text(at.node)) {
        parent = at.node->parent;
        before = at.offset == 0 && len > 0 ? at.node : at.node->next;
        if (at.offset > 0 && at.offset < len) {
            data = text_data(ctx, at.node, at.offset, len);
            rest = new_text(ctx, host, data);
            JS_FreeValue(ctx, data);
            put_text(ctx, r, at.node, at.offset, len, "");
            dom_edit_insert(ctx, r->plan, rest, parent, before);
            before = rest;
        } else if (at.offset == 0 && len > 0) {
            rest = at.node;
        }
    } else {
        before = child_at(parent, at.offset);
    }
    dom_edit_insert(ctx, r->plan, new_break(ctx, host, w), parent, before);
    if (rest == NULL) rest = first_text(before);
    if (rest != NULL) re_caret(ctx, r, rest, 0);
    else re_caret(ctx, r, parent, before != NULL ? node_index(before) + 1 : node_length(parent) + 1);
    if (!last) return true;
    second = new_break(ctx, host, w);
    dom_edit_insert(ctx, r->plan, second, parent, before);
    if (w.preserve_breaks) re_caret(ctx, r, second, 0);
    return true;
}

/* Whether what shows last before `at` in `block` is a break. */
static bool after_break(PagePlace at, lxb_dom_node_t *block)
{
    lxb_dom_node_t *n, *stop = is_text(at.node) ? at.node : node_after(at, block), *last = NULL;

    for (n = block->first_child; n != NULL && n != stop; n = next_node(n, block))
        if (shows(n)) last = n;
    return is_br(last);
}

static bool is_heading(const lxb_dom_node_t *n)
{
    return is_tag(n, LXB_TAG_H1) || is_tag(n, LXB_TAG_H2) || is_tag(n, LXB_TAG_H3) || is_tag(n, LXB_TAG_H4) ||
           is_tag(n, LXB_TAG_H5) || is_tag(n, LXB_TAG_H6);
}

/* Whether a paragraph of `block` cannot end, so that a break stands for it. */
static bool keeps_one_paragraph(const lxb_dom_node_t *block)
{
    return is_tag(block, LXB_TAG_TD) || is_tag(block, LXB_TAG_TH) || is_tag(block, LXB_TAG_CAPTION) ||
           is_tag(block, LXB_TAG_PRE) || is_tag(block, LXB_TAG_FORM);
}

/* A paragraph's end at the caret: what follows it goes to a block after this one, like it, or to a `div` of the host's. */
static bool insert_paragraph_ask(JSContext *ctx, RichEditorRun *r)
{
    const PagePlace at = re_start(r->caret);
    lxb_dom_node_t *host = node_of(r->host), *block, *to, *next, *top, *begin, *hold;
    WhiteSpaceRules w;
    bool any_before, any_after;
    Line line;
    Rest rest;

    if (!block_of_ask(at.node, host, &block) || !white_space_ask(at, &w) || !line_ask(at, block, NULL, &line)) return false;
    if (block != host && keeps_one_paragraph(block)) return insert_line_break_ask(ctx, r);
    to = block == host ? host : block->parent;
    hold = placeholder_after(at, block, NULL);
    begin = is_text(at.node) ? at.node : node_after(at, block);
    any_before = (is_text(at.node) && at.offset > 0) || shows_from(block->first_child, begin, block, NULL);
    any_after = is_text(line.after) || (hold == NULL && shows_from(node_after(at, block), NULL, block, NULL));
    if (!any_before && !any_after && is_tag(block, LXB_TAG_LI) && block != host && is_list(block->parent)) {
        leave_list(ctx, r, block);
        return true;
    }
    for (top = begin; top != NULL && top->parent != block; top = top->parent) {}
    if (any_after && !line.before && line.after != NULL && (!any_before || (block == host && !after_break(at, block)))) {
        /* A line of its own before this one, where the caret stays. */
        next = block == host ? new_element(host, "div") : new_like(ctx, r, block);
        (void)put_empty_line(ctx, r, at, block, next);
        dom_edit_insert(ctx, r->plan, next, to, block == host ? top : block);
        re_caret(ctx, r, at.node, at.offset + (at.node == host));
        return true;
    }
    /* On an empty line between others, Chrome 159.0.8154.112 breaks the line alone. */
    if (any_after && !line.before && is_br(line.after)) return insert_line_break_ask(ctx, r);
    if (block == host && !any_before && !any_after) {
        /* An empty host's own line is a paragraph too, from here on. */
        next = new_element(host, "div");
        if (hold == NULL) dom_edit_insert(ctx, r->plan, new_element(host, "br"), next, NULL);
        move(ctx, r, host->first_child, NULL, next, NULL);
        dom_edit_insert(ctx, r->plan, next, host, NULL);
    }
    next = block == host || (is_heading(block) && !any_after) ? new_element(host, "div") : new_like(ctx, r, block);
    if (!any_after) {
        re_caret(ctx, r, put_empty_line(ctx, r, at, block, next), 0);
        dom_edit_insert(ctx, r->plan, next, to, block == host ? NULL : block->next);
        return true;
    }
    rest = cut_at(ctx, r, at, block);
    /* A space the cut line now ends with is kept, and an empty one gets a break. */
    if (is_text(at.node) && at.offset > 0 && w.space == TEXT_RUN_SPACE_COLLAPSIBLE && unit_at(at.node, at.offset - 1) == ' ')
        put_text(ctx, r, at.node, at.offset - 1, at.offset, "\xC2\xA0");
    if (!line.before) dom_edit_insert(ctx, r->plan, new_element(host, "br"), block, rest.next);
    if (line.after == NULL) dom_edit_insert(ctx, r->plan, new_element(host, "br"), next, NULL);
    if (rest.made != NULL) dom_edit_insert(ctx, r->plan, rest.made, next, NULL);
    move(ctx, r, rest.next, NULL, next, NULL);
    if (rest.text != NULL && line.after != NULL && !is_br(line.after)) re_caret(ctx, r, rest.text, 0);
    else re_caret(ctx, r, next, 0);
    dom_edit_insert(ctx, r->plan, next, to, block == host ? NULL : block->next);
    return true;
}

/* One line of the text the command puts in, or the break before the next: a paragraph's in a block of its own, a line's in the
   host's. */
static bool insert_piece_ask(JSContext *ctx, RichEditorRun *r)
{
    const PagePlace at = re_start(r->caret);
    WhiteSpaceRules w;
    lxb_dom_node_t *block;
    const uint16_t *s;
    size_t n = 0, to;
    JSValue piece;
    bool ok, breaks;

    r->added = 0;
    re_caret(ctx, r, at.node, at.offset);
    if (r->command == EDITOR_INSERT_PARAGRAPH) return insert_paragraph_ask(ctx, r);
    if (r->command == EDITOR_INSERT_LINE_BREAK) return insert_line_break_ask(ctx, r);
    if (!JS_IsString(r->text)) return true;
    if (!white_space_ask(at, &w) || !block_of_ask(at.node, node_of(r->host), &block)) return false;
    s = JS_ToCStringLenUTF16(ctx, &n, r->text);
    CHECK(s != NULL, "rich editor: an inserted text could not be read");
    breaks = !w.preserve_breaks && r->done < n && s[r->done] == '\n';
    for (to = r->done; !breaks && to < n && (w.preserve_breaks || s[to] != '\n'); to++) {}
    piece = JS_NewStringUTF16(ctx, s + r->done, to - r->done);
    CHECK(!JS_IsException(piece), "rich editor: OOM reading a line of a text");
    JS_FreeCStringUTF16(ctx, s);
    r->upto = (uint32_t)(breaks ? r->done + 1 : to);
    r->more = r->upto < n;
    ok = !breaks ? r->done == n || insert_text_ask(ctx, r, piece)
         : block == node_of(r->host) ? insert_line_break_ask(ctx, r) : insert_paragraph_ask(ctx, r);
    JS_FreeValue(ctx, piece);
    return ok;
}

/* The white space around the caret and in what was put in before it, as Chrome 159.0.8154.112 keeps it from collapsing: in each
   run every other one a no-break space, from the first, and one that ends the text; a single one between words a space. */
static bool spaces_ask(JSContext *ctx, RichEditorRun *r)
{
    const PagePlace at = re_start(r->caret);
    lxb_dom_node_t *n = at.node;
    WhiteSpaceRules w;
    size_t len = 0, from, to, i, k;
    const uint16_t *s;
    uint16_t *out;
    JSValue data, v;

    re_caret(ctx, r, at.node, at.offset);
    if (!is_text(n)) return true;
    if (!white_space_ask(at, &w)) return false;
    if (w.space != TEXT_RUN_SPACE_COLLAPSIBLE) return true;
    data = text_data(ctx, n, 0, node_length(n));
    s = JS_ToCStringLenUTF16(ctx, &len, data);
    CHECK(s != NULL, "rich editor: a text could not be read");
    DCHECK(at.offset <= len && r->added <= at.offset, "an inserted text is not all before the caret in its node");
    for (from = at.offset - r->added; from > 0 && is_space(s[from - 1]); from--) {}
    for (to = at.offset; to < len && is_space(s[to]); to++) {}
    out = malloc((to - from + 1) * sizeof *out);
    CHECK(out != NULL, "rich editor: OOM reading white space");
    for (i = from; i < to; i = k) {
        out[i - from] = s[i];
        k = i + 1;
        if (!is_space(s[i])) continue;
        while (k < to && is_space(s[k])) k++;
        for (size_t j = i; j < k; j++)
            out[j - from] = (k - i > 1 || i == 0 || k == len) && ((j - i) % 2 == 0 || j + 1 == len) ? 0xA0 : ' ';
    }
    if (to > from && memcmp(out, s + from, (to - from) * sizeof *out) != 0) {
        v = JS_NewStringUTF16(ctx, out, to - from);
        CHECK(!JS_IsException(v), "rich editor: OOM building white space");
        dom_edit_text(ctx, r->plan, n, (uint32_t)from, (uint32_t)(to - from), v);
        JS_FreeValue(ctx, v);
    }
    free(out);
    JS_FreeCStringUTF16(ctx, s);
    JS_FreeValue(ctx, data);
    return true;
}

static bool phase_ask(JSContext *ctx, RichEditorRun *r)
{
    switch (r->phase) {
    case RE_RANGE:  return range_ask(ctx, r);
    case RE_DELETE: return delete_ask(ctx, r);
    case RE_MERGE:  return merge_ask(ctx, r);
    case RE_TIDY:   return tidy_ask(ctx, r);
    case RE_SPACES: return spaces_ask(ctx, r);
    default:
        DCHECK(r->phase == RE_INSERT, "a rich editing command reads the tree in a phase that plans nothing");
        return insert_piece_ask(ctx, r);
    }
}

/* ---- the run ------------------------------------------------------------------------------------------------- */

#define RE_VALUES(X, r) \
    X(&(r)->host) X(&(r)->target) X(&(r)->text) X(&(r)->ranges) X(&(r)->range) X(&(r)->end_block) X(&(r)->caret) \
    X(&(r)->before) X(&(r)->plan) X(&(r)->made) X(&(r)->ev) X(&(r)->data) \
    X(&(r)->caret_node)

void rich_editor_init(RichEditorRun *r)
{
    int k;

#define X(v) *(v) = JS_UNDEFINED;
    RE_VALUES(X, r)
#undef X
    STEP_CB_FOREACH(r->cb, k) r->cb[k] = JS_UNDEFINED;
}

void rich_editor_visit(JSContext *ctx, RichEditorRun *r, JSStepVisit *v)
{
    int k;

    v->tree(ctx, (void **)&r->job, NULL, 0, &layout_job_step_ops);
    selection_reveal_visit(ctx, &r->reveal, v);
#define X(p) v->val(ctx, p);
    RE_VALUES(X, r)
#undef X
    STEP_CB_FOREACH(r->cb, k) v->val(ctx, &r->cb[k]);
}

static lxb_dom_element_t *selection_host(JSContext *ctx)
{
    SelectionPoints p;

    return selection_points(ctx, re_document(ctx), &p) ? html_editing_host_of(p.start_node) : NULL;
}

bool rich_editor_takes(JSContext *ctx, JSValueConst el, EditorCommand c)
{
    lxb_dom_element_t *host = selection_host(ctx);

    return host != NULL && html_editing_host_of(node_of(el)) == host &&
           (c == EDITOR_INSERT_TEXT || c == EDITOR_INSERT_LINE_BREAK || c == EDITOR_INSERT_PARAGRAPH ||
            (c >= EDITOR_PASTE && c <= EDITOR_PASTE_GLOBAL_SELECTION) || deletes(c));
}

void rich_editor_begin(JSContext *ctx, RichEditorRun *r, EditorCommand c, JSValueConst host, JSValueConst target,
                       JSValueConst text)
{
    SelectionPoints p;

    DCHECK(r->job == NULL && !r->applying, "a rich editing command began inside another");
    DCHECK(html_editing_host_of(node_of(host)) != NULL, "a rich editing command began in no editing host");
#define X(v) re_set(ctx, v, JS_UNDEFINED);
    RE_VALUES(X, r)
#undef X
    if (!selection_points(ctx, re_document(ctx), &p)) p = (SelectionPoints){ node_of(host), node_of(host), 0, 0, false };
    r->host = re_wrap(ctx, lxb_dom_interface_node(html_editing_host_of(node_of(host))));
    r->target = JS_IsNull(target) ? JS_DupValue(ctx, r->host) : JS_DupValue(ctx, target);
    r->text = JS_IsString(text) ? JS_DupValue(ctx, text) : JS_NULL;
    r->data = c == EDITOR_PASTE || c == EDITOR_PASTE_GLOBAL_SELECTION ? data_transfer_new_for_clipboard(ctx, r->text) : JS_NULL;
    CHECK(!JS_IsException(r->data), "rich editor: OOM building a paste's data");
    r->made = dom_edit_list(ctx);
    r->before = re_selection(ctx, &p);
    r->command = (uint8_t)c;
    r->phase = RE_RANGE;
    r->done = r->upto = 0;
    r->more = false;
}

/* The phase's plan, read under a layout job: a step code while it rests or forks, or 0. */
static int re_plan_run(JSContext *ctx, JSStepHdr *hdr, RichEditorRun *r)
{
    LayoutJobDrive d;
    bool ready;
    int rc;

    if (r->job == NULL) r->job = layout_job_take();
    if ((rc = layout_job_fork(ctx, hdr, r->job))) return rc;
    re_set(ctx, &r->plan, dom_edit_list(ctx));
    rest_unit_begin(REST_UNIT_LAYOUT_WORK);
    layout_job_enter(r->job);
    ready = layout_job_drive_begin_resting(&d) && phase_ask(ctx, r);
    layout_job_drive_end(&d);
    layout_job_leave(r->job);
    rest_unit_end();
    if (layout_job_declined(r->job)) {
        rc = layout_job_fork(ctx, hdr, r->job);
        return rc ? rc : JS_STEP_YIELD;
    }
    if (!ready) {
        layout_job_rested(r->job);
        return JS_STEP_YIELD;
    }
    layout_job_release(r->job);
    r->job = NULL;
    return 0;
}

/* Fires an input event at `target`: a request while the listeners run, then 0 with `*not_canceled`. */
static int re_fire(JSContext *ctx, RichEditorRun *r, JSValueConst target, const char *type, const char *input_type, JSValue *in,
                   bool *not_canceled, JSValue **out_cb, int *out_argc)
{
    JSValue v = *in;
    int rc;

    *in = JS_UNDEFINED;
    if (JS_IsUndefined(r->ev)) {
        r->ev = input_event_new_to_fire(ctx, type, input_type, r->command == EDITOR_INSERT_TEXT ? (JSValueConst)r->text : JS_NULL,
                                        r->ranges, r->data, document_window_of(node_of(r->host)));
        CHECK(!JS_IsException(r->ev), "rich editor: OOM building an input event");
    }
    rc = event_target_fire_run(ctx, &r->fphase, STEP_CB(r->cb), target, r->ev, JS_UNDEFINED, v, not_canceled, out_cb,
                               out_argc);
    if (rc > 0) return rc;
    re_set(ctx, &r->ev, JS_UNDEFINED);
    return 0;
}

static JSValue re_static_ranges(JSContext *ctx, JSValueConst range)
{
    const PagePlace s = re_start(range), e = re_end(range);
    JSValue a = re_wrap(ctx, s.node), b = re_wrap(ctx, e.node), list = JS_NewArray(ctx);

    CHECK(!JS_IsException(list), "rich editor: OOM building target ranges");
    JS_DefinePropertyValueUint32(ctx, list, 0, static_range_new(ctx, a, s.offset, b, e.offset), JS_PROP_C_W_E);
    JS_FreeValue(ctx, a);
    JS_FreeValue(ctx, b);
    return list;
}

/* Makes the changes of `list`, or takes them back: a step code while they are made, or 0. */
static int re_make(JSContext *ctx, RichEditorRun *r, JSValueConst list, bool back, JSValue *in, JSValue **out_cb, int *out_argc)
{
    JSValueConst argv[2] = { list, back ? JS_TRUE : JS_FALSE };
    JSValue fn = dom_edit_function(ctx), v = *in, ret = JS_UNDEFINED;
    int rc;

    *in = JS_UNDEFINED;
    rc = step_call_run(ctx, &r->fphase, STEP_CB(r->cb), fn, JS_UNDEFINED, 2, argv, v, &ret, out_cb, out_argc);
    JS_FreeValue(ctx, fn);
    if (rc > 0) return rc;
    JS_FreeValue(ctx, ret);
    return 0;
}

/* The phase after one whose changes are made, with the caret they left. A script that runs as they are made can take its place
   out of the host, which ends the command there. */
static uint8_t re_next_phase(JSContext *ctx, RichEditorRun *r)
{
    lxb_dom_node_t *n = node_of(r->caret_node);
    PagePlace at;

    dom_edit_append(ctx, r->made, r->plan);
    if (!node_is_connected(n) || !node_is_inclusive_ancestor(node_of(r->host), n)) {
        re_set(ctx, &r->caret, JS_UNDEFINED);
        return RE_INPUT;
    }
    at = (PagePlace){ n, r->caret_offset < node_length(n) ? r->caret_offset : node_length(n) };
    re_set(ctx, &r->caret, re_range(ctx, at, at));
    if (r->phase == RE_INSERT) r->done = r->upto;
    return r->phase == RE_SPACES && r->more ? RE_INSERT : r->phase + 1;
}

/* Whether the command can go on once `beforeinput` was heard. */
static bool re_stands(JSContext *ctx, const RichEditorRun *r)
{
    lxb_dom_node_t *n = node_of(r->host);
    JSValue step;
    bool stands;

    if (!document_fully_active(ctx) || !node_is_connected(n) || html_editing_host_of(n) != lxb_dom_interface_element(n)) return false;
    if (!is_history(r))
        return node_is_inclusive_ancestor(n, re_start(r->range).node) && node_is_inclusive_ancestor(n, re_end(r->range).node);
    step = undo_stack_target(ctx, n, r->command == EDITOR_REDO);
    stands = !JS_IsNull(step) && node_of(step) == n;
    JS_FreeValue(ctx, step);
    return stands;
}

int rich_editor_run(JSContext *ctx, JSStepHdr *hdr, RichEditorRun *r, const char *input_type, JSValue in, JSValue **out_cb,
                    int *out_argc)
{
    lxb_dom_node_t *host = node_of(r->host);
    bool not_canceled = true;
    SelectionPoints p;
    JSValue list;
    int rc;

    if (r->phase == RE_RANGE) {
        JS_FreeValue(ctx, in);
        in = JS_UNDEFINED;
        if ((rc = re_plan_run(ctx, hdr, r))) return rc;
        if (JS_IsUndefined(r->range)) return 0;
        /* Chrome 159.0.8154.112 states no range in a plaintext-only host. */
        re_set(ctx, &r->ranges, html_editing_host_is_plain(lxb_dom_interface_element(host)) ? JS_NewArray(ctx)
                                                                                           : re_static_ranges(ctx, r->range));
        r->phase = RE_BEFOREINPUT;
    }
    if (r->phase == RE_BEFOREINPUT) {
        if ((rc = re_fire(ctx, r, r->target, "beforeinput", input_type, &in, &not_canceled, out_cb, out_argc))) return rc;
        if (!not_canceled || !re_stands(ctx, r)) {
            JS_FreeValue(ctx, in);
            return 0;
        }
        re_set(ctx, &r->ranges, JS_UNDEFINED);   /* `input` states none */
        r->phase = is_history(r) ? RE_HISTORY : RE_DELETE;
    }
    if (r->phase == RE_HISTORY) {
        if (!r->applying) re_set(ctx, &r->plan, undo_stack_dom_changes(ctx, host, r->command == EDITOR_REDO));
        r->applying = true;
        if ((rc = re_make(ctx, r, r->plan, r->command == EDITOR_UNDO, &in, out_cb, out_argc))) return rc;
        r->applying = false;
        if (undo_stack_dom_applied(ctx, host, r->plan, r->command == EDITOR_REDO, &p)) selection_person_set(ctx, re_document(ctx), &p);
        r->phase = RE_REVEAL;
    }
    while (r->phase >= RE_DELETE && r->phase < RE_REVEAL) {
        if (!r->applying) {
            JS_FreeValue(ctx, in);
            in = JS_UNDEFINED;
            if ((rc = re_plan_run(ctx, hdr, r))) return rc;
            r->applying = true;
        }
        if ((rc = re_make(ctx, r, r->plan, false, &in, out_cb, out_argc))) return rc;
        r->applying = false;
        r->phase = re_next_phase(ctx, r);
        if (r->phase < RE_REVEAL) continue;
        if (dom_edit_count(ctx, r->made) == 0) {   /* nothing there to delete */
            JS_FreeValue(ctx, in);
            return 0;
        }
        list = JS_UNDEFINED;
        if (!JS_IsUndefined(r->caret)) {
            const PagePlace at = re_start(r->caret);

            p = (SelectionPoints){ at.node, at.node, at.offset, at.offset, false };
            selection_person_set(ctx, re_document(ctx), &p);
            list = re_selection(ctx, &p);
        }
        undo_stack_dom_edit(ctx, r->host, (EditorCommand)r->command, r->made, r->before, list);
        JS_FreeValue(ctx, list);
    }
    if (r->phase == RE_REVEAL) {
        JS_FreeValue(ctx, in);
        in = JS_UNDEFINED;
        if ((rc = selection_reveal_run(ctx, hdr, &r->reveal))) return rc;
        r->phase = RE_INPUT;
    }
    DCHECK(r->phase == RE_INPUT, "a rich editing command resumed in a phase it does not have");
    if ((rc = re_fire(ctx, r, r->host, "input", input_type, &in, NULL, out_cb, out_argc))) return rc;
    JS_FreeValue(ctx, in);
    return 0;
}
