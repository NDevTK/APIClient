/* See undo_stack.h. What one step holds is measured in Chrome 159.0.8154.112. */
#include <math.h>
#include <stdlib.h>
#include <string.h>

#include "check.h"
#include "core/dom/node.h"
#include "core/dom/selection_change.h"
#include "core/editing/undo_stack.h"
#include "core/idl_slots.h"

#define UNDO_SLOT "undoStack"
#define REDO_SLOT "redoStack"

/* A step over an editing host is { control, changes, before, after, open } (undo_stack_dom_edit). One over a control is a record:
   `control`; `edits`, a list of { at, removed, inserted } in the order they were made; `before` and
   `after`, the selections around them as [start, end, backward]; and `open`, what the last command of a typing that still
   goes on was, 0 once it is over. */
enum { TYPING_OVER = 0, TYPING_INSERTS, TYPING_DELETES_BACKWARD, TYPING_DELETES_FORWARD };

/* ---- the records --------------------------------------------------------------------------------------------- */

static lxb_dom_node_t *us_document(lxb_dom_node_t *n)
{
    return n->type == LXB_DOM_NODE_TYPE_DOCUMENT ? n : lxb_dom_interface_node(n->owner_document);
}

static uint32_t us_len(JSContext *ctx, JSValueConst list)
{
    JSValue v = JS_GetPropertyStr(ctx, list, "length");
    uint32_t n = 0;

    JS_ToUint32(ctx, &n, v);
    JS_FreeValue(ctx, v);
    return n;
}

static JSValue us_new_list(JSContext *ctx)
{
    JSValue list = JS_NewArray(ctx);

    CHECK(!JS_IsException(list), "undo stack: OOM building a list");
    return list;
}

static void us_push(JSContext *ctx, JSValueConst list, JSValue v)
{
    CHECK(!JS_IsException(v), "undo stack: OOM building a step");
    JS_DefinePropertyValueUint32(ctx, list, us_len(ctx, list), v, JS_PROP_C_W_E);
}

static void us_set(JSContext *ctx, JSValueConst rec, const char *name, JSValue v)
{
    CHECK(!JS_IsException(v), "undo stack: OOM building a step's field");
    JS_SetPropertyStr(ctx, rec, name, v);
}

static uint32_t us_u32(JSContext *ctx, JSValueConst list, uint32_t i)
{
    JSValue v = JS_GetPropertyUint32(ctx, list, i);
    uint32_t n = 0;

    JS_ToUint32(ctx, &n, v);
    JS_FreeValue(ctx, v);
    return n;
}

static int us_typing(JSContext *ctx, JSValueConst step)
{
    JSValue v = JS_GetPropertyStr(ctx, step, "open");
    int32_t kind = TYPING_OVER;

    JS_ToInt32(ctx, &kind, v);
    JS_FreeValue(ctx, v);
    return kind;
}

/* The stack `slot` of the document of `n`, or JS_UNDEFINED where there is none. Owned. */
static JSValue us_stack(lxb_dom_node_t *n, const char *slot)
{
    JSValue v = node_internal_slot(us_document(n), slot);

    return JS_IsUninitialized(v) ? JS_UNDEFINED : v;
}

/* Its newest step, or JS_UNDEFINED. Owned. */
static JSValue us_top(JSContext *ctx, JSValueConst stack)
{
    uint32_t n = JS_IsUndefined(stack) ? 0 : us_len(ctx, stack);

    return n == 0 ? JS_UNDEFINED : JS_GetPropertyUint32(ctx, stack, n - 1);
}

/* The stack with `step` (consumed) on it. */
static void us_stack_push(JSContext *ctx, lxb_dom_node_t *n, const char *slot, JSValue step)
{
    JSValue stack = us_stack(n, slot);

    if (JS_IsUndefined(stack)) {
        stack = us_new_list(ctx);
        node_internal_slot_set(ctx, us_document(n), slot, stack);
    }
    us_push(ctx, stack, step);
    JS_FreeValue(ctx, stack);
}

static void us_stack_drop(JSContext *ctx, lxb_dom_node_t *n, const char *slot)
{
    JSValue stack = us_stack(n, slot);

    if (!JS_IsUndefined(stack)) node_internal_slot_clear(ctx, us_document(n), slot);
    JS_FreeValue(ctx, stack);
}

static bool us_step_is_of(JSContext *ctx, JSValueConst step, const lxb_dom_node_t *control)
{
    JSValue of = JS_GetPropertyStr(ctx, step, "control");
    bool is = node_of(of) == control;

    JS_FreeValue(ctx, of);
    return is;
}

static JSValue us_selection(JSContext *ctx, uint32_t start, uint32_t end, bool backward)
{
    JSValue list = us_new_list(ctx);

    us_push(ctx, list, JS_NewUint32(ctx, start));
    us_push(ctx, list, JS_NewUint32(ctx, end));
    us_push(ctx, list, JS_NewUint32(ctx, backward));
    return list;
}

/* ---- recording ----------------------------------------------------------------------------------------------- */

/* What `c` does to a typing, TYPING_OVER for a command that is none. */
static int us_kind(EditorCommand c)
{
    switch (c) {
    case EDITOR_INSERT_TEXT: case EDITOR_INSERT_LINE_BREAK: case EDITOR_INSERT_PARAGRAPH: return TYPING_INSERTS;
    case EDITOR_DELETE_BACKWARD: case EDITOR_DELETE_WORD_BACKWARD: case EDITOR_DELETE_TO_BEGINNING_OF_LINE:
        return TYPING_DELETES_BACKWARD;
    case EDITOR_DELETE_FORWARD: case EDITOR_DELETE_WORD_FORWARD: return TYPING_DELETES_FORWARD;
    default: return TYPING_OVER;
    }
}

/* Whether `c` goes on with the open typing `was`: text always does and a Delete too, a Backspace after one alone, and a
   deletion of more than a character is a step of its own. */
static bool us_joins(EditorCommand c, int was)
{
    if (was == TYPING_OVER) return false;
    if (us_kind(c) == TYPING_INSERTS || c == EDITOR_DELETE_FORWARD) return true;
    return c == EDITOR_DELETE_BACKWARD && was == TYPING_DELETES_BACKWARD;
}

void undo_stack_edit(JSContext *ctx, JSValueConst control, const EditingText *t, EditorCommand command, size_t start,
                     size_t end, JSValueConst text)
{
    lxb_dom_node_t *n = node_of(control);
    JSValue stack = us_stack(n, UNDO_SLOT), step = us_top(ctx, stack), after, edits, edit;
    size_t added = 0;
    uint32_t caret;
    bool joins = false, after_break;
    int kind = us_kind(command);
    const uint16_t *s = JS_ToCStringLenUTF16(ctx, &added, text);

    CHECK(s != NULL, "undo stack: an inserted text could not be measured");
    JS_FreeCStringUTF16(ctx, s);
    JS_FreeValue(ctx, stack);
    us_stack_drop(ctx, n, REDO_SLOT);
    if (!JS_IsUndefined(step) && us_step_is_of(ctx, step, n) && us_joins(command, us_typing(ctx, step))) {
        /* The typing goes on from where it stood, not from a caret a script or the mouse moved. */
        after = JS_GetPropertyStr(ctx, step, "after");
        joins = us_u32(ctx, after, 0) == t->at.start && us_u32(ctx, after, 1) == t->at.end;
        JS_FreeValue(ctx, after);
    }
    if (!joins) {
        JS_FreeValue(ctx, step);
        step = idl_slots_new(ctx);
        CHECK(!JS_IsException(step), "undo stack: OOM building a step");
        us_set(ctx, step, "control", JS_DupValue(ctx, control));
        us_set(ctx, step, "edits", us_new_list(ctx));
        us_set(ctx, step, "before", us_selection(ctx, t->at.start, t->at.end, t->at.backward));
        us_stack_push(ctx, n, UNDO_SLOT, JS_DupValue(ctx, step));
    }
    edit = idl_slots_new(ctx);
    CHECK(!JS_IsException(edit), "undo stack: OOM building an edit");
    us_set(ctx, edit, "at", JS_NewUint32(ctx, (uint32_t)start));
    us_set(ctx, edit, "removed", JS_NewStringUTF16(ctx, t->s + start, end - start));
    us_set(ctx, edit, "inserted", JS_DupValue(ctx, text));
    edits = JS_GetPropertyStr(ctx, step, "edits");
    us_push(ctx, edits, edit);
    JS_FreeValue(ctx, edits);
    caret = (uint32_t)(start + added);
    us_set(ctx, step, "after", us_selection(ctx, caret, caret, false));
    /* The character typed on the empty last line a line break left is the last of its step. */
    after_break = command == EDITOR_INSERT_TEXT && start == t->n && start > 0 && t->s[start - 1] == '\n';
    us_set(ctx, step, "open", JS_NewInt32(ctx, after_break ? TYPING_OVER : kind));
    JS_FreeValue(ctx, step);
}

void undo_stack_close_typing(JSContext *ctx, lxb_dom_node_t *n)
{
    JSValue stack = us_stack(n, UNDO_SLOT), step = us_top(ctx, stack);

    if (!JS_IsUndefined(step) && us_typing(ctx, step) != TYPING_OVER)
        us_set(ctx, step, "open", JS_NewInt32(ctx, TYPING_OVER));
    JS_FreeValue(ctx, step);
    JS_FreeValue(ctx, stack);
}

void undo_stack_forget(JSContext *ctx, lxb_dom_node_t *control)
{
    static const char *const SLOTS[] = { UNDO_SLOT, REDO_SLOT };

    for (size_t k = 0; k < sizeof SLOTS / sizeof SLOTS[0]; k++) {
        JSValue stack = us_stack(control, SLOTS[k]), kept;
        uint32_t n = JS_IsUndefined(stack) ? 0 : us_len(ctx, stack);

        if (n > 0) {
            kept = us_new_list(ctx);
            for (uint32_t i = 0; i < n; i++) {
                JSValue step = JS_GetPropertyUint32(ctx, stack, i);

                if (us_step_is_of(ctx, step, control)) JS_FreeValue(ctx, step);
                else us_push(ctx, kept, step);
            }
            node_internal_slot_set(ctx, us_document(control), SLOTS[k], kept);
            JS_FreeValue(ctx, kept);
        }
        JS_FreeValue(ctx, stack);
    }
}

/* ---- taking back and bringing again -------------------------------------------------------------------------- */

JSValue undo_stack_target(JSContext *ctx, lxb_dom_node_t *n, bool redo)
{
    JSValue stack = us_stack(n, redo ? REDO_SLOT : UNDO_SLOT), step = us_top(ctx, stack), control = JS_NULL;

    /* The steps of a control that left the document go with it. */
    while (!JS_IsUndefined(step)) {
        control = JS_GetPropertyStr(ctx, step, "control");
        JS_FreeValue(ctx, step);
        if (node_is_connected(node_of(control)) && us_document(node_of(control)) == us_document(n)) break;
        JS_SetPropertyStr(ctx, stack, "length", JS_NewUint32(ctx, us_len(ctx, stack) - 1));
        JS_FreeValue(ctx, control);
        control = JS_NULL;
        step = us_top(ctx, stack);
    }
    JS_FreeValue(ctx, stack);
    return control;
}

/* Whether the code units of `control`'s text at `at` are those of `text`; `*len` is their number. */
static bool us_holds(JSContext *ctx, JSValueConst control, uint32_t at, JSValueConst text, uint32_t *len)
{
    EditingText t;
    size_t n = 0;
    const uint16_t *s = JS_ToCStringLenUTF16(ctx, &n, text);
    bool holds;

    CHECK(s != NULL, "undo stack: a step's text could not be read");
    editing_text_open(ctx, control, &t);
    holds = at <= t.n && n <= t.n - at && (n == 0 || memcmp(t.s + at, s, n * sizeof *s) == 0);
    editing_text_close(ctx, &t);
    JS_FreeCStringUTF16(ctx, s);
    *len = (uint32_t)n;
    return holds;
}

/* Where a caret at `p` is once [`at`, `at` + `len`) was replaced, as DOM §4.10's replace data moves a live range's point. */
static uint32_t us_moved(uint32_t p, uint32_t at, uint32_t len, uint32_t added)
{
    return p <= at ? p : p <= at + len ? at : p - len + added;
}

bool undo_stack_apply(JSContext *ctx, lxb_dom_node_t *n, bool redo, bool mutable, bool *focuses)
{
    JSValue stack = us_stack(n, redo ? REDO_SLOT : UNDO_SLOT), step = us_top(ctx, stack), control, edits, sel;
    TextControlCaret c = { 0, 0, false, false, NAN }, was;
    uint32_t count, i, len, added = 0;
    bool changed = false, holds = mutable;

    DCHECK(!JS_IsUndefined(step), "a step was applied from an empty stack; undo_stack_target answers whether there is one");
    control = JS_GetPropertyStr(ctx, step, "control");
    edits = JS_GetPropertyStr(ctx, step, "edits");
    count = us_len(ctx, edits);
    text_control_selection_caret(ctx, control, &was);
    for (i = 0; i < count && holds; i++) {
        JSValue edit = JS_GetPropertyUint32(ctx, edits, redo ? i : count - 1 - i);
        JSValue there = JS_GetPropertyStr(ctx, edit, redo ? "removed" : "inserted");
        JSValue then = JS_GetPropertyStr(ctx, edit, redo ? "inserted" : "removed"), v = JS_GetPropertyStr(ctx, edit, "at");
        uint32_t at = 0;

        JS_ToUint32(ctx, &at, v);
        holds = us_holds(ctx, control, at, there, &len);
        if (holds) {
            text_control_selection_user_replace(ctx, control, at, at + len, then);
            changed = true;
            (void)us_holds(ctx, control, at, then, &added);
            was.start = us_moved(was.start, at, len, added);
            was.end = us_moved(was.end, at, len, added);
        }
        JS_FreeValue(ctx, v);
        JS_FreeValue(ctx, then);
        JS_FreeValue(ctx, there);
        JS_FreeValue(ctx, edit);
    }
    if (holds) {
        sel = JS_GetPropertyStr(ctx, step, redo ? "after" : "before");
        c.start = us_u32(ctx, sel, 0);
        c.end = us_u32(ctx, sel, 1);
        c.backward = us_u32(ctx, sel, 2) != 0;
        JS_FreeValue(ctx, sel);
    }
    *focuses = !selection_change_in_control(node_of(control)) || was.start != c.start || was.end != c.end;
    (void)text_control_selection_person_select(ctx, control, &c);
    us_set(ctx, step, "open", JS_NewInt32(ctx, TYPING_OVER));
    JS_SetPropertyStr(ctx, stack, "length", JS_NewUint32(ctx, us_len(ctx, stack) - 1));
    us_stack_push(ctx, n, redo ? UNDO_SLOT : REDO_SLOT, step);
    JS_FreeValue(ctx, edits);
    JS_FreeValue(ctx, control);
    JS_FreeValue(ctx, stack);
    return changed;
}

/* ---- a step over an editing host ------------------------------------------------------------------------------- */

static bool us_same_selection(JSContext *ctx, JSValueConst a, JSValueConst b)
{
    bool same = true;

    for (uint32_t i = 0; i < 4 && same; i += 2) {
        JSValue x = JS_GetPropertyUint32(ctx, a, i), y = JS_GetPropertyUint32(ctx, b, i);

        same = node_of(x) == node_of(y) && us_u32(ctx, a, i + 1) == us_u32(ctx, b, i + 1);
        JS_FreeValue(ctx, x);
        JS_FreeValue(ctx, y);
    }
    return same;
}

void undo_stack_dom_edit(JSContext *ctx, JSValueConst host, EditorCommand command, JSValueConst changes, JSValueConst before,
                         JSValueConst after)
{
    lxb_dom_node_t *n = node_of(host);
    JSValue stack = us_stack(n, UNDO_SLOT), step = us_top(ctx, stack), was, list;
    bool joins = false;

    JS_FreeValue(ctx, stack);
    us_stack_drop(ctx, n, REDO_SLOT);
    if (!JS_IsUndefined(step) && us_step_is_of(ctx, step, n) && us_joins(command, us_typing(ctx, step))) {
        was = JS_GetPropertyStr(ctx, step, "after");
        joins = JS_IsObject(was) && us_same_selection(ctx, was, before);
        JS_FreeValue(ctx, was);
    }
    if (!joins) {
        JS_FreeValue(ctx, step);
        step = idl_slots_new(ctx);
        CHECK(!JS_IsException(step), "undo stack: OOM building a step");
        us_set(ctx, step, "control", JS_DupValue(ctx, host));
        us_set(ctx, step, "changes", dom_edit_list(ctx));
        us_set(ctx, step, "before", JS_DupValue(ctx, before));
        us_stack_push(ctx, n, UNDO_SLOT, JS_DupValue(ctx, step));
    }
    list = JS_GetPropertyStr(ctx, step, "changes");
    dom_edit_append(ctx, list, changes);
    JS_FreeValue(ctx, list);
    us_set(ctx, step, "after", JS_DupValue(ctx, after));
    us_set(ctx, step, "open", JS_NewInt32(ctx, us_kind(command)));
    JS_FreeValue(ctx, step);
}

JSValue undo_stack_dom_changes(JSContext *ctx, lxb_dom_node_t *n, bool redo)
{
    JSValue stack = us_stack(n, redo ? REDO_SLOT : UNDO_SLOT), step = us_top(ctx, stack), list;

    DCHECK(!JS_IsUndefined(step), "the changes of a step were asked of an empty stack; undo_stack_target answers whether there is one");
    list = JS_GetPropertyStr(ctx, step, "changes");
    DCHECK(JS_IsObject(list), "a text control's step was asked for changes to a tree");
    JS_FreeValue(ctx, step);
    JS_FreeValue(ctx, stack);
    return list;
}

/* The place `list`, a selection, has at `i`, false for one that left the document. */
static bool us_place(JSContext *ctx, JSValueConst list, uint32_t i, lxb_dom_node_t **node, uint32_t *offset)
{
    JSValue v = JS_GetPropertyUint32(ctx, list, i);

    *node = node_of(v);
    *offset = us_u32(ctx, list, i + 1);
    JS_FreeValue(ctx, v);
    return node_is_connected(*node) && *offset <= node_length(*node);
}

bool undo_stack_dom_applied(JSContext *ctx, lxb_dom_node_t *n, JSValueConst changes, bool redo, SelectionPoints *p)
{
    JSValue stack = us_stack(n, redo ? REDO_SLOT : UNDO_SLOT), step = us_top(ctx, stack), list, sel;
    bool stands;

    /* A script that ran as the changes were made may have changed the stack. */
    if (JS_IsUndefined(step)) {
        JS_FreeValue(ctx, stack);
        return false;
    }
    list = JS_GetPropertyStr(ctx, step, "changes");
    stands = JS_IsObject(list) && JS_VALUE_GET_PTR(list) == JS_VALUE_GET_PTR(changes);
    JS_FreeValue(ctx, list);
    if (!stands) {
        JS_FreeValue(ctx, step);
        JS_FreeValue(ctx, stack);
        return false;
    }
    sel = JS_GetPropertyStr(ctx, step, redo ? "after" : "before");
    stands = JS_IsObject(sel) && us_place(ctx, sel, 0, &p->start_node, &p->start) && us_place(ctx, sel, 2, &p->end_node, &p->end);
    p->backward = stands && us_u32(ctx, sel, 4) != 0;
    JS_FreeValue(ctx, sel);
    us_set(ctx, step, "open", JS_NewInt32(ctx, TYPING_OVER));
    JS_SetPropertyStr(ctx, stack, "length", JS_NewUint32(ctx, us_len(ctx, stack) - 1));
    us_stack_push(ctx, n, redo ? UNDO_SLOT : REDO_SLOT, step);
    JS_FreeValue(ctx, stack);
    return stands;
}
