/* See page_selection.h. The measured cases are Chrome 159.0.8154.112's on Linux. */
#include <strings.h>
#include <math.h>

#include "check.h"
#include "core/dom/attr_list.h"
#include "core/dom/abstract_range.h"
#include "core/dom/document.h"
#include "core/dom/flat_tree.h"
#include "core/dom/node.h"
#include "core/dom/range.h"
#include "core/dom/selection.h"
#include "core/editing/page_selection.h"
#include "core/events/event.h"
#include "core/html/global_attributes.h"
#include "core/html/html_form.h"
#include "core/html/hyperlink.h"
#include "core/input/mouse_pointer.h"
#include "solver/rest_unit.h"

/* The document's internal slot of the live range a drag goes on from. */
#define PS_UNIT "pageSelectionUnit"

/* MOUSE_POINTER_SELECT_UNIT for a press in the page's text, below selection_controller.c's own. */
enum { UNIT_ON_SELECTION = -4, UNIT_PARAGRAPH, UNIT_WORD, UNIT_CHARACTER, UNIT_NONE };

static lxb_dom_node_t *ps_document(JSContext *ctx) { return node_of(document_object(ctx)); }

static JSValue ps_range(JSContext *ctx, PagePlace start, PagePlace end)
{
    JSValue a = node_wrap(ctx, start.node), b = node_wrap(ctx, end.node), r;

    CHECK(!JS_IsException(a) && !JS_IsException(b), "page selection: OOM wrapping a range's nodes");
    r = range_new_bp(ctx, a, start.offset, b, end.offset);
    CHECK(!JS_IsException(r), "page selection: OOM building a range");
    JS_FreeValue(ctx, a);
    JS_FreeValue(ctx, b);
    return r;
}

static void ps_range_places(JSValueConst range, PagePlace *start, PagePlace *end)
{
    const RangeBounds *b = abstract_range_of(range);

    *start = (PagePlace){ node_of(b->start_node), b->start_off };
    *end = (PagePlace){ node_of(b->end_node), b->end_off };
}

static bool ps_connected(PagePlace p) { return node_is_connected(p.node); }

/* Whether `n` is an image a press picks up to drag (HTML §6.11.7 "The draggable attribute"). */
static bool ps_draggable_image(const lxb_dom_node_t *n)
{
    const lxb_dom_attr_t *a;

    if (n->type != LXB_DOM_NODE_TYPE_ELEMENT || n->ns != LXB_NS_HTML || n->local_name != LXB_TAG_IMG) return false;
    a = dom_attr_get_ns(lxb_dom_interface_element((lxb_dom_node_t *)n), NULL, "draggable");
    return a == NULL || a->value == NULL || a->value->length != 5 || strncasecmp((const char *)a->value->data, "false", 5) != 0;
}

/* Whether a press at `n` may begin a selection: not on a link, an image or a control, nor where `user-select` keeps it out, unless what
   is there is edited. */
static bool ps_may_start(JSContext *ctx, lxb_dom_node_t *n)
{
    lxb_dom_node_t *a;
    JSValue wrap;
    bool link;

    if (html_editing_host_of(n) != NULL) return true;
    if (!page_place_selectable(n) || ps_draggable_image(n)) return false;
    for (a = n; a != NULL && a->type == LXB_DOM_NODE_TYPE_ELEMENT; a = flat_tree_parent(a)) {
        wrap = node_wrap(ctx, a);
        link = hyperlink_has_activation(ctx, wrap);
        JS_FreeValue(ctx, wrap);
        if (link || html_form_is_button_element(a) || html_form_input_state(a) != INPUT_STATE_NONE ||
            (a->local_name == LXB_TAG_SELECT && a->ns == LXB_NS_HTML))
            return false;
    }
    return true;
}

/* `p` kept within the editing host `host`, NULL for the page's own text. */
static PagePlace ps_within(PagePlace p, lxb_dom_element_t *host)
{
    lxb_dom_node_t *h;

    if (host == NULL || html_editing_host_of(p.node) == host) return p;
    h = lxb_dom_interface_node(host);
    return page_place_compare(p, (PagePlace){ h, 0 }) < 0 ? (PagePlace){ h, 0 }
                                                          : (PagePlace){ h, h->last_child ? node_index(h->last_child) + 1 : 0 };
}

/* ---- what is selected ---------------------------------------------------------------------------------------- */

/* r->picked is from `start` to `end`, in the form their ends have where `edges`. */
static bool ps_pick(JSContext *ctx, PageSelectionRun *r, bool edges, PagePlace start, PagePlace end)
{
    if (edges && page_place_compare(start, end) != 0 &&
        (!page_place_edge_ask(start, false, &start) || !page_place_edge_ask(end, true, &end)))
        return false;
    /* Two forms of one place select nothing. */
    if (page_place_compare(start, end) > 0) start = end;
    r->picked = ps_range(ctx, start, end);
    return true;
}

/* `r->picked` is from the unit [`from`, `to`) to the one around `at`. */
static bool ps_pick_ask(JSContext *ctx, PageSelectionRun *r, PageUnit unit, PagePlace from, PagePlace to, PagePlace at)
{
    PagePlace start, end;

    at = ps_within(at, html_editing_host_of(from.node));
    if (!page_place_unit_ask(at, unit, &start, &end)) return false;
    r->backward = page_place_compare(start, from) < 0;
    if (!r->backward) start = from;
    if (r->backward || page_place_compare(end, to) < 0) end = r->backward || page_place_compare(end, to) < 0 ? to : end;
    return ps_pick(ctx, r, unit == PAGE_UNIT_CHARACTER, start, end);
}

/* Reads what the mouse's act selects: r->picked, JS_NULL for the selection's end, JS_UNDEFINED for nothing. */
static bool ps_act_ask(JSContext *ctx, PageSelectionRun *r)
{
    lxb_dom_node_t *hit = node_of(r->target);
    int unit = mouse_pointer_fact(ctx, MOUSE_POINTER_SELECT_UNIT);
    const lxb_dom_node_t *over;
    SelectionPoints now;
    PagePlace at, from, to;
    bool selection = selection_points(ctx, ps_document(ctx), &now), on;
    JSValue held;

    if (!page_place_from_point_ask(lxb_dom_interface_element(hit), r->act.client_x, r->act.client_y, &at, &over)) return false;
    if (at.node == NULL) return true;
    on = selection && (now.start_node != now.end_node || now.start != now.end) &&
         page_place_compare((PagePlace){ now.start_node, now.start }, at) <= 0 &&
         page_place_compare(at, (PagePlace){ now.end_node, now.end }) <= 0;
    switch (r->act.kind) {
    case ENGINE_POINTER_PRESS:
        if (!ps_may_start(ctx, hit)) return true;
        if (r->act.button != 0) {
            /* A caret alone; the menu a press of the second button opens is about the selection it is on. */
            if (on) {
                if (r->act.button == 1) mouse_pointer_set_fact(ctx, MOUSE_POINTER_SELECT_UNIT, UNIT_ON_SELECTION);
                return true;
            }
            r->backward = false;
            r->over = node_wrap(ctx, over != NULL ? (lxb_dom_node_t *)over : hit);
            r->picked = ps_range(ctx, at, at);
            return true;
        }
        unit = r->act.clicks <= 1 ? UNIT_CHARACTER : r->act.clicks == 2 ? UNIT_WORD : UNIT_PARAGRAPH;
        if (unit == UNIT_CHARACTER && selection && (r->act.modifiers & ENGINE_KEY_SHIFT)) {
            from = to = now.backward ? (PagePlace){ now.end_node, now.end } : (PagePlace){ now.start_node, now.start };
        } else {
            if (unit == UNIT_CHARACTER && on) {
                mouse_pointer_set_fact(ctx, MOUSE_POINTER_SELECT_UNIT, UNIT_ON_SELECTION);
                return true;
            }
            if (!page_place_unit_ask(at, (PageUnit)(unit == UNIT_CHARACTER ? PAGE_UNIT_CHARACTER : unit == UNIT_WORD
                                                                                ? PAGE_UNIT_WORD : PAGE_UNIT_PARAGRAPH),
                                     &from, &to))
                return false;
        }
        if (!ps_pick_ask(ctx, r, unit == UNIT_CHARACTER ? PAGE_UNIT_CHARACTER : unit == UNIT_WORD ? PAGE_UNIT_WORD
                                                                                                 : PAGE_UNIT_PARAGRAPH,
                         from, to, at))
            return false;
        held = ps_range(ctx, from, to);
        node_internal_slot_set(ctx, ps_document(ctx), PS_UNIT, held);
        JS_FreeValue(ctx, held);
        mouse_pointer_set_fact(ctx, MOUSE_POINTER_SELECT_UNIT, unit);
        r->over = node_wrap(ctx, over != NULL ? (lxb_dom_node_t *)over : hit);
        return true;
    case ENGINE_POINTER_MOVE:
        held = node_internal_slot(ps_document(ctx), PS_UNIT);
        if (JS_IsObject(held)) {
            ps_range_places(held, &from, &to);
            if (ps_connected(from) && ps_connected(to) &&
                !ps_pick_ask(ctx, r, unit == UNIT_CHARACTER ? PAGE_UNIT_CHARACTER : unit == UNIT_WORD ? PAGE_UNIT_WORD
                                                                                                     : PAGE_UNIT_PARAGRAPH,
                             from, to, at)) {
                JS_FreeValue(ctx, held);
                return false;
            }
        }
        JS_FreeValue(ctx, held);
        return true;
    default:
        /* A click on the selection takes it away, and leaves a caret in what is edited. */
        r->backward = false;
        r->picked = html_editing_host_of(at.node) != NULL ? ps_range(ctx, at, at) : JS_NULL;
        return true;
    }
}

/* ---- commands ------------------------------------------------------------------------------------------------ */

/* The move `c` makes, -1 for a command that is none of them. */
static int ps_move_of(EditorCommand c, bool *extends)
{
    static const struct { EditorCommand command; int move; } MOVES[] = {
        { EDITOR_MOVE_LEFT, PAGE_MOVE_LEFT },           { EDITOR_MOVE_RIGHT, PAGE_MOVE_RIGHT },
        { EDITOR_MOVE_WORD_LEFT, PAGE_MOVE_WORD_LEFT }, { EDITOR_MOVE_WORD_RIGHT, PAGE_MOVE_WORD_RIGHT },
        { EDITOR_MOVE_UP, PAGE_MOVE_UP },               { EDITOR_MOVE_DOWN, PAGE_MOVE_DOWN },
        { EDITOR_MOVE_PARAGRAPH_BACKWARD, PAGE_MOVE_PARAGRAPH_UP }, { EDITOR_MOVE_PARAGRAPH_FORWARD, PAGE_MOVE_PARAGRAPH_DOWN },
        { EDITOR_MOVE_TO_BEGINNING_OF_LINE, PAGE_MOVE_LINE_START },
        { EDITOR_MOVE_TO_END_OF_LINE, PAGE_MOVE_LINE_END },
        { EDITOR_MOVE_TO_BEGINNING_OF_DOCUMENT, PAGE_MOVE_START },
        { EDITOR_MOVE_TO_END_OF_DOCUMENT, PAGE_MOVE_END },
    };

    for (size_t i = 0; i < sizeof MOVES / sizeof MOVES[0]; i++) {
        *extends = c == MOVES[i].command + 1;   /* editing_behavior.h: a move is followed by its extending one */
        if (*extends || c == MOVES[i].command) return MOVES[i].move;
    }
    return -1;
}

bool page_selection_takes(JSContext *ctx, JSValueConst target, EditorCommand c)
{
    SelectionPoints p;
    bool extends;

    (void)target;
    if (c == EDITOR_SELECT_ALL) return true;
    if (ps_move_of(c, &extends) < 0 || !selection_points(ctx, ps_document(ctx), &p)) return false;
    return extends || html_editing_host_of(p.backward ? p.start_node : p.end_node) != NULL;
}

/* The document's internal slot of the x a run of moves by a line keeps to, with the place the last one went to: [x, node,
   offset]. A selection that is elsewhere since ended the run. */
#define PS_GOAL "pageSelectionGoal"

static void ps_goal_of(JSContext *ctx, PageSelectionRun *r)
{
    JSValue v = node_internal_slot(ps_document(ctx), PS_GOAL), x, node, offset;
    uint32_t at = 0;
    SelectionPoints p;

    r->goal = NAN;
    if (JS_IsObject(v) && selection_points(ctx, ps_document(ctx), &p)) {
        x = JS_GetPropertyUint32(ctx, v, 0);
        node = JS_GetPropertyUint32(ctx, v, 1);
        offset = JS_GetPropertyUint32(ctx, v, 2);
        JS_ToUint32(ctx, &at, offset);
        if (node_of(node) == (p.backward ? p.start_node : p.end_node) && at == (p.backward ? p.start : p.end))
            JS_ToFloat64(ctx, &r->goal, x);
        JS_FreeValue(ctx, x);
        JS_FreeValue(ctx, node);
        JS_FreeValue(ctx, offset);
    }
    JS_FreeValue(ctx, v);
}

static void ps_goal_keep(JSContext *ctx, const PageSelectionRun *r, PagePlace focus)
{
    bool extends;
    int move = r->modifies ? r->move : ps_move_of(r->command, &extends);
    bool line = move == PAGE_MOVE_UP || move == PAGE_MOVE_DOWN || move == PAGE_MOVE_PARAGRAPH_UP || move == PAGE_MOVE_PARAGRAPH_DOWN;
    JSValue v, node;

    if (!line || isnan(r->goal)) return;
    v = JS_NewArray(ctx);
    node = node_wrap(ctx, focus.node);
    CHECK(!JS_IsException(v) && !JS_IsException(node), "page selection: OOM keeping a line's x");
    JS_DefinePropertyValueUint32(ctx, v, 0, JS_NewFloat64(ctx, r->goal), JS_PROP_C_W_E);
    JS_DefinePropertyValueUint32(ctx, v, 1, node, JS_PROP_C_W_E);
    JS_DefinePropertyValueUint32(ctx, v, 2, JS_NewUint32(ctx, focus.offset), JS_PROP_C_W_E);
    node_internal_slot_set(ctx, ps_document(ctx), PS_GOAL, v);
    JS_FreeValue(ctx, v);
}

static bool ps_command_ask(JSContext *ctx, PageSelectionRun *r)
{
    lxb_dom_node_t *root = document_root_node(ctx);
    PagePlace start, end, to;
    SelectionPoints p;
    lxb_dom_element_t *host;
    bool extends;
    int move;

    ps_goal_of(ctx, r);
    if (r->command == EDITOR_SELECT_ALL) {
        host = html_editing_host_of(node_of(r->target));
        if (host != NULL) root = lxb_dom_interface_node(host);
        if (root == NULL || !page_place_ends_ask(root, &start, &end)) return root == NULL;
        if (start.node == NULL) return true;
        r->backward = false;
        r->picked = ps_range(ctx, start, end);
        r->over = JS_DupValue(ctx, r->target);
        return true;
    }
    move = r->modifies ? r->move : ps_move_of(r->command, &extends);
    if (r->modifies) extends = r->extends;
    if (!selection_points(ctx, ps_document(ctx), &p)) return true;
    start = (PagePlace){ p.start_node, p.start };
    end = (PagePlace){ p.end_node, p.end };
    if (!extends && page_place_compare(start, end) != 0 && (move == PAGE_MOVE_LEFT || move == PAGE_MOVE_RIGHT)) {
        /* A step from a selection goes to its end on that side. */
        to = move == PAGE_MOVE_LEFT ? start : end;
        r->picked = ps_range(ctx, to, to);
        r->backward = false;
        return true;
    }
    host = html_editing_host_of(p.backward ? p.start_node : p.end_node);
    if (host != NULL) root = lxb_dom_interface_node(host);
    if (root == NULL || !page_place_move_ask(p.backward ? start : end, (PageMove)move, root, &r->goal, &to)) return root == NULL;
    /* A caret at a paragraph's start is in its text. */
    if (!extends && !page_place_edge_ask(to, false, &to)) return false;
    if (!extends) start = end = to;
    else if (p.backward) start = to;
    else end = to;
    r->backward = page_place_compare(end, start) < 0 || (extends && p.backward && page_place_compare(start, end) != 0);
    if (page_place_compare(end, start) < 0) {
        to = start;
        start = end;
        end = to;
        r->backward = !p.backward;
    }
    return ps_pick(ctx, r, true, start, end);
}

/* ---- the run ------------------------------------------------------------------------------------------------- */

void page_selection_init(PageSelectionRun *r)
{
    int k;

    r->target = r->over = r->ev = r->picked = JS_UNDEFINED;
    STEP_CB_FOREACH(r->cb, k) r->cb[k] = JS_UNDEFINED;
}

void page_selection_visit(JSContext *ctx, PageSelectionRun *r, JSStepVisit *v)
{
    int k;

    v->tree(ctx, (void **)&r->job, NULL, 0, &layout_job_step_ops);
    selection_reveal_visit(ctx, &r->reveal, v);
    v->val(ctx, &r->target);
    v->val(ctx, &r->over);
    v->val(ctx, &r->ev);
    v->val(ctx, &r->picked);
    STEP_CB_FOREACH(r->cb, k) v->val(ctx, &r->cb[k]);
}

static void ps_begin(JSContext *ctx, PageSelectionRun *r, JSValueConst target)
{
    DCHECK(r->job == NULL && !r->fires, "a page's selection began inside another");
    JS_FreeValue(ctx, r->target);
    JS_FreeValue(ctx, r->picked);
    JS_FreeValue(ctx, r->over);
    r->target = JS_DupValue(ctx, target);
    r->picked = r->over = JS_UNDEFINED;
    r->backward = r->modifies = false;
}

void page_selection_begin_modify(JSContext *ctx, PageSelectionRun *r, PageMove move, bool extends)
{
    ps_begin(ctx, r, JS_NULL);
    r->command = EDITOR_NONE;
    r->modifies = true;
    r->move = (uint8_t)move;
    r->extends = extends;
}

bool page_selection_begin(JSContext *ctx, PageSelectionRun *r, JSValueConst target, const EnginePointer *act)
{
    int unit = mouse_pointer_fact(ctx, MOUSE_POINTER_SELECT_UNIT);

    if (JS_IsNull(target)) return false;
    ps_begin(ctx, r, target);
    r->act = *act;
    r->command = EDITOR_NONE;
    switch (act->kind) {
    case ENGINE_POINTER_PRESS:
        mouse_pointer_set_fact(ctx, MOUSE_POINTER_SELECT_UNIT, UNIT_NONE);
        return true;
    case ENGINE_POINTER_MOVE:
        return unit < UNIT_NONE && unit != UNIT_ON_SELECTION && (act->buttons & 1) != 0;
    case ENGINE_POINTER_RELEASE:
        if (unit >= UNIT_NONE || (act->buttons & 1) != 0) return false;
        mouse_pointer_set_fact(ctx, MOUSE_POINTER_SELECT_UNIT, UNIT_NONE);
        return unit == UNIT_ON_SELECTION;
    default:
        return false;
    }
}

void page_selection_begin_command(JSContext *ctx, PageSelectionRun *r, JSValueConst target, EditorCommand c)
{
    ps_begin(ctx, r, target);
    r->command = (uint8_t)c;
}

int page_selection_run(JSContext *ctx, JSStepHdr *hdr, PageSelectionRun *r, JSValue in, JSValue **out_cb, int *out_argc)
{
    bool not_canceled = true, ready;
    PagePlace start, end;
    LayoutJobDrive d;
    int rc;

    if (r->reveals) {
        JS_FreeValue(ctx, in);
        if ((rc = selection_reveal_run(ctx, hdr, &r->reveal))) return rc;
        r->reveals = false;
        return 0;
    }
    if (!r->fires) {
        JS_FreeValue(ctx, in);
        in = JS_UNDEFINED;
        if (r->job == NULL) r->job = layout_job_take();
        if ((rc = layout_job_fork(ctx, hdr, r->job))) return rc;
        /* What a declined activation read is read again. */
        JS_FreeValue(ctx, r->picked);
        JS_FreeValue(ctx, r->over);
        r->picked = r->over = JS_UNDEFINED;
        rest_unit_begin(REST_UNIT_LAYOUT_WORK);
        layout_job_enter(r->job);
        ready = layout_job_drive_begin_resting(&d) &&
                (r->command != EDITOR_NONE || r->modifies ? ps_command_ask(ctx, r) : ps_act_ask(ctx, r));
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
        if (JS_IsUndefined(r->picked)) return 0;
        r->fires = JS_IsObject(r->over);
    }
    if (r->fires) {
        /* Selection API §6.1 selectstart event. */
        JSValue v = in;

        in = JS_UNDEFINED;
        if (JS_IsUndefined(r->ev)) {
            r->ev = event_new(ctx, "selectstart", /*bubbles*/ true, /*cancelable*/ true);
            CHECK(!JS_IsException(r->ev), "page selection: OOM building selectstart");
        }
        rc = event_target_fire_run(ctx, &r->fphase, STEP_CB(r->cb), r->over, r->ev, JS_UNDEFINED, v, &not_canceled, out_cb,
                                   out_argc);
        if (rc > 0) return rc;
        JS_FreeValue(ctx, r->ev);
        r->ev = JS_UNDEFINED;
        r->fires = false;
        if (!not_canceled || !document_fully_active(ctx)) {
            mouse_pointer_set_fact(ctx, MOUSE_POINTER_SELECT_UNIT, UNIT_NONE);
            return 0;
        }
    }
    if (JS_IsNull(r->picked)) {
        selection_person_set(ctx, ps_document(ctx), NULL);
        return 0;
    }
    ps_range_places(r->picked, &start, &end);
    if (ps_connected(start) && ps_connected(end)) {
        const SelectionPoints p = { start.node, end.node, start.offset, end.offset, r->backward };

        selection_person_set(ctx, ps_document(ctx), &p);
    }
    ps_goal_keep(ctx, r, r->backward ? start : end);
    if (r->command == EDITOR_NONE || r->command == EDITOR_SELECT_ALL) return 0;
    r->reveals = true;
    return JS_STEP_YIELD;
}
