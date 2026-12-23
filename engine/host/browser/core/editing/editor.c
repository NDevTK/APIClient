/* See editor.h. */
#include <math.h>
#include <stdlib.h>
#include <string.h>

#include "check.h"
#include "core/agent_state.h"
#include "core/css/css_computed_value.h"
#include "core/dom/document.h"
#include "core/dom/node.h"
#include "core/editing/dom_edit.h"
#include "core/editing/editing_text.h"
#include "core/editing/editor.h"
#include "core/editing/page_selection.h"
#include "core/editing/text_boundary.h"
#include "core/editing/undo_stack.h"
#include "core/events/event.h"
#include "core/events/input_event.h"
#include "core/html/focus.h"
#include "core/html/global_attributes.h"
#include "core/html/html_form.h"
#include "core/html/input_value.h"
#include "core/html/integer_microsyntax.h"
#include "core/html/text_control_selection.h"
#include "core/html/user_activation.h"
#include "core/layout/block_flow.h"
#include "core/layout/layout_job.h"
#include "core/layout/line_box.h"
#include "core/layout/used_value.h"
#include "core/json_buf.h"
#include "core/scripting.h"
#include "solver/engine.h"
#include "solver/rest_unit.h"

enum { ED_PAGE = 0, ED_CLIPBOARD, ED_MOVE, ED_BEFOREINPUT, ED_EDIT, ED_FOCUS, ED_REVEAL, ED_INPUT, ED_RICH, ED_PRIMARY, ED_SELECTSTART };

/* The inputType of an edit (Input Events Level 2 §5.1.2's table), NULL for a command that edits nothing. */
static const char *ed_input_type(EditorCommand c)
{
    switch (c) {
    case EDITOR_INSERT_TEXT:                 return "insertText";
    case EDITOR_INSERT_LINE_BREAK:           return "insertLineBreak";
    case EDITOR_INSERT_PARAGRAPH:            return "insertParagraph";
    case EDITOR_DELETE_BACKWARD:             return "deleteContentBackward";
    case EDITOR_DELETE_FORWARD:              return "deleteContentForward";
    case EDITOR_DELETE_WORD_BACKWARD:        return "deleteWordBackward";
    case EDITOR_DELETE_WORD_FORWARD:         return "deleteWordForward";
    case EDITOR_DELETE_TO_BEGINNING_OF_LINE: return "deleteSoftLineBackward";
    case EDITOR_UNDO:                        return "historyUndo";
    case EDITOR_REDO:                        return "historyRedo";
    case EDITOR_CUT:                         return "deleteByCut";
    case EDITOR_PASTE: case EDITOR_PASTE_AND_MATCH_STYLE: case EDITOR_PASTE_GLOBAL_SELECTION: return "insertFromPaste";
    default:                                 return NULL;
    }
}

/* Whether `c` puts in the text it was given. */
static bool ed_inserts(EditorCommand c)
{
    return c == EDITOR_INSERT_TEXT || (c >= EDITOR_PASTE && c <= EDITOR_PASTE_GLOBAL_SELECTION);
}

/* ---- moves --------------------------------------------------------------------------------------------------- */

typedef struct { size_t at; bool upstream; double goal; } EdPlace;

static bool ed_is_history(EditorCommand c) { return c == EDITOR_UNDO || c == EDITOR_REDO; }
static bool ed_is_move(EditorCommand c) { return c >= EDITOR_MOVE_LEFT && c < EDITOR_SELECT_ALL; }
static bool ed_extends(EditorCommand c) { return ((c - EDITOR_MOVE_LEFT) & 1) != 0; }
/* Whether `c` can leave something selected. */
static bool ed_selects(EditorCommand c) { return c == EDITOR_SELECT_ALL || (ed_is_move(c) && ed_extends(c)); }
static EditorCommand ed_move_of(EditorCommand c) { return ed_extends(c) ? c - 1 : c; }

/* Whether `c` at `el` reads the lines the text is laid out in. */
static bool ed_reads_lines(JSValueConst el, EditorCommand c)
{
    if (!html_form_is_textarea(node_of(el))) return false;
    if (c == EDITOR_DELETE_TO_BEGINNING_OF_LINE) return true;
    if (!ed_is_move(c)) return false;
    c = ed_move_of(c);
    return c >= EDITOR_MOVE_UP && c <= EDITOR_MOVE_TO_END_OF_LINE;
}

/* Where the move `c` over the laid out lines of `el`, a textarea, takes the caret: Blink's NextLinePosition,
   PreviousLinePosition, NextParagraphPosition, StartOfLine and EndOfLine. Under a layout job that answered the lines. */
static EdPlace ed_line_place(lxb_dom_element_t *el, const EditingText *t, EditorCommand c)
{
    BlockFlowRun whole = { 0 };
    LineBoxAvailableWidth avail = line_box_available_width_derived();
    LineBoxSequenceLine *v;
    size_t n = line_box_sequence_lines(el, whole, avail, &v), at = editing_text_code_points(t, editing_text_focus(t)), line, to, i;
    EdPlace p = { editing_text_focus(t), false, NAN };
    bool up = c == EDITOR_MOVE_UP || c == EDITOR_MOVE_PAGE_UP || c == EDITOR_MOVE_PARAGRAPH_BACKWARD;
    CssPx x, baseline;

    if (n == 0) {
        layout_job_scratch_free(v);
        return p;
    }
    line = editing_text_line_of(v, n, at, t->at.upstream);
    if (c == EDITOR_MOVE_TO_BEGINNING_OF_LINE || c == EDITOR_DELETE_TO_BEGINNING_OF_LINE) {
        p.at = editing_text_code_units(t, v[line].from);
    } else if (c == EDITOR_MOVE_TO_END_OF_LINE) {
        p.at = editing_text_code_units(t, v[line].to);
        p.upstream = !v[line].broken && line + 1 < n;
    } else {
        /* The whole pixel the caret stands in, which is the point Chrome 159 hit tests the line at. */
        p.goal = t->at.goal;
        if (isnan(p.goal) && line_box_sequence_caret(el, whole, avail, at, t->at.upstream, &x, &baseline)) p.goal = floor(x.px);
        if (isnan(p.goal)) p.goal = 0;
        to = line;
        if (c == EDITOR_MOVE_UP || c == EDITOR_MOVE_DOWN) {
            to = up ? line - 1 : line + 1;   /* one before the first wraps past `n` */
        } else if (c == EDITOR_MOVE_PAGE_UP || c == EDITOR_MOVE_PAGE_DOWN) {
            /* Blink's page: 0.875 of the scroller, as core/input/scroll_manager.h's. */
            double page = fmax(1.0, trunc(used_value_content_px(el, true).px * 0.875));

            while (to < n && fabs(v[to].top.px - v[line].top.px) < page) up ? to-- : to++;
        } else {
            /* To the first line that is in another paragraph. */
            for (bool other = false; to < n && !other;) {
                other = up ? to > 0 && v[to - 1].broken : v[to].broken;
                up ? to-- : to++;
            }
        }
        if (to >= n) {
            p.at = up ? 0 : t->n;
        } else {
            i = line_box_sequence_at_x(el, whole, avail, to, css_px(p.goal));
            p.at = editing_text_code_units(t, i);
            p.upstream = i == v[to].to && !v[to].broken && to + 1 < n;
        }
    }
    layout_job_scratch_free(v);
    return p;
}

/* Where the move `c` takes the caret of a text no line of which is read. */
static EdPlace ed_place(const EditingText *t, EditorCommand c)
{
    EdPlace p = { editing_text_focus(t), false, NAN };
    const uint16_t *words = t->masked != NULL ? t->masked : t->s;

    switch (c) {
    case EDITOR_MOVE_LEFT:  p.at = text_boundary_previous_character(t->s, t->n, p.at); break;
    case EDITOR_MOVE_RIGHT: p.at = text_boundary_next_character(t->s, t->n, p.at); break;
    case EDITOR_MOVE_WORD_LEFT:
        /* Chrome 159.0.8154.112's caret stays at the start of a line after a line break, where a deletion goes on. */
        if (p.at == 0 || t->s[p.at - 1] != '\n') p.at = text_boundary_previous_word(words, t->n, p.at);
        break;
    case EDITOR_MOVE_WORD_RIGHT: p.at = text_boundary_next_word(words, t->n, p.at); break;
    case EDITOR_MOVE_UP: case EDITOR_MOVE_PAGE_UP: case EDITOR_MOVE_PARAGRAPH_BACKWARD:
    case EDITOR_MOVE_TO_BEGINNING_OF_LINE: case EDITOR_MOVE_TO_BEGINNING_OF_DOCUMENT:
    case EDITOR_DELETE_TO_BEGINNING_OF_LINE:
        p.at = 0;
        break;
    case EDITOR_MOVE_DOWN: case EDITOR_MOVE_PAGE_DOWN: case EDITOR_MOVE_PARAGRAPH_FORWARD:
    case EDITOR_MOVE_TO_END_OF_LINE: case EDITOR_MOVE_TO_END_OF_DOCUMENT:
        p.at = t->n;
        break;
    default:
        DFAIL("the place of a command that moves no caret was asked");
    }
    return p;
}

/* The selection after the move `c` found `p`: moved there, or for its extending form its moving end alone. */
static TextControlCaret ed_moved(const EditingText *t, EditorCommand c, EdPlace p)
{
    TextControlCaret to = { (uint32_t)p.at, (uint32_t)p.at, false, p.upstream, p.goal };
    size_t anchor = t->at.backward ? t->at.end : t->at.start;

    if (ed_extends(c)) {
        to.backward = p.at < anchor;
        to.start = (uint32_t)(to.backward ? p.at : anchor);
        to.end = (uint32_t)(to.backward ? anchor : p.at);
    } else if (t->at.start != t->at.end && (c == EDITOR_MOVE_LEFT || c == EDITOR_MOVE_RIGHT)) {
        /* A step from a selection goes to its end on that side. */
        to.start = to.end = c == EDITOR_MOVE_LEFT ? t->at.start : t->at.end;
        to.upstream = false;
    }
    return to;
}

/* ---- edits --------------------------------------------------------------------------------------------------- */

/* Whether the person can edit `el` now. */
static bool ed_mutable(JSContext *ctx, JSValueConst el)
{
    lxb_dom_node_t *n = node_of(el);

    if (html_form_is_textarea(n)) return html_form_textarea_is_mutable(ctx, el);
    return html_form_input_state(n) != INPUT_STATE_NONE && input_value_person_types(ctx, el);
}

/* `text` cut to what the control's `maxlength` leaves room for once [`start`, `end`) is replaced (HTML §4.10.18.4 Limiting
   user input length: the maxlength attribute, which a person's input cannot pass). Owned. */
static JSValue ed_limited(JSContext *ctx, JSValueConst el, const EditingText *t, size_t start, size_t end, JSValueConst text)
{
    size_t len = 0, n = 0, room;
    const lxb_char_t *a = lxb_dom_element_get_attribute(lxb_dom_interface_element(node_of(el)),
                                                        (const lxb_char_t *)"maxlength", 9, &len);
    HtmlInteger max;
    const uint16_t *u;
    JSValue cut;

    if (a == NULL || html_form_input_state(node_of(el)) == INPUT_STATE_NUMBER ||
        !html_parse_non_negative_integer((const char *)a, len, &max) || max.overflow)
        return JS_DupValue(ctx, text);
    room = t->n - (end - start) < (size_t)max.value ? (size_t)max.value - (t->n - (end - start)) : 0;
    u = JS_ToCStringLenUTF16(ctx, &n, text);
    CHECK(u != NULL, "editor: an inserted text could not be read in code units");
    if (n <= room) {
        cut = JS_DupValue(ctx, text);
    } else {
        if (room > 0 && u[room - 1] >= 0xD800 && u[room - 1] <= 0xDBFF) room--;
        cut = JS_NewStringUTF16(ctx, u, room);
        CHECK(!JS_IsException(cut), "editor: OOM cutting an inserted text");
    }
    JS_FreeCStringUTF16(ctx, u);
    return cut;
}

static bool ed_string_empty(JSContext *ctx, JSValueConst v)
{
    size_t n = 0;
    const char *s = JS_ToCStringLen(ctx, &n, v);

    CHECK(s != NULL, "editor: an inserted text could not be read");
    JS_FreeCString(ctx, s);
    return n == 0;
}

/* `text` with each of its line breaks a line feed, as a textarea holds them. Owned. */
static JSValue ed_line_feeds(JSContext *ctx, JSValueConst text)
{
    size_t n = 0, w = 0;
    const uint16_t *s = JS_ToCStringLenUTF16(ctx, &n, text);
    uint16_t *out;
    JSValue v;

    CHECK(s != NULL, "editor: an inserted text could not be read in code units");
    out = malloc((n + 1) * sizeof *out);
    CHECK(out != NULL, "editor: OOM normalizing an inserted text");
    for (size_t i = 0; i < n; i++) {
        if (s[i] == '\r' && i + 1 < n && s[i + 1] == '\n') continue;
        out[w++] = s[i] == '\r' ? '\n' : s[i];
    }
    v = JS_NewStringUTF16(ctx, out, w);
    CHECK(!JS_IsException(v), "editor: OOM building an inserted text");
    free(out);
    JS_FreeCStringUTF16(ctx, s);
    return v;
}

/* The edit itself: the selection, or without one what the command reaches from the caret, replaced by the command's text.
   `r->text` becomes what went in. Whether anything changed. */
static bool ed_edit(JSContext *ctx, EditorRun *r, EditingText *t, size_t line_start)
{
    size_t start = t->at.start, end = t->at.end;
    const uint16_t *words = t->masked != NULL ? t->masked : t->s;
    JSValue text = JS_UNDEFINED, cut;

    switch (r->command) {
    case EDITOR_INSERT_TEXT: case EDITOR_PASTE: case EDITOR_PASTE_AND_MATCH_STYLE: case EDITOR_PASTE_GLOBAL_SELECTION:
        text = JS_DupValue(ctx, r->text); break;
    case EDITOR_INSERT_LINE_BREAK:
        /* A single line has no place for it. */
        if (!html_form_is_textarea(node_of(r->target))) return false;
        text = JS_NewString(ctx, "\n");
        break;
    default:
        text = JS_NewString(ctx, "");
        if (start != end) break;
        switch (r->command) {
        case EDITOR_DELETE_BACKWARD:      start = text_boundary_backspace(t->s, t->n, start); break;
        case EDITOR_DELETE_FORWARD:       end = text_boundary_next_character(t->s, t->n, end); break;
        case EDITOR_DELETE_WORD_BACKWARD: start = text_boundary_previous_word(words, t->n, start); break;
        case EDITOR_DELETE_WORD_FORWARD:  end = text_boundary_next_word(words, t->n, end); break;
        case EDITOR_DELETE_TO_BEGINNING_OF_LINE: start = line_start; break;
        case EDITOR_CUT: break;   /* a listener left nothing selected */
        default: DFAIL("a command that edits nothing reached its edit");
        }
    }
    CHECK(!JS_IsException(text), "editor: OOM building an edit's text");
    if (html_form_is_textarea(node_of(r->target))) {
        cut = ed_line_feeds(ctx, text);
        JS_FreeValue(ctx, text);
        text = cut;
    } else {
        cut = input_value_admitted_text(ctx, r->target, (uint32_t)start, (uint32_t)end, text);
        JS_FreeValue(ctx, text);
        text = cut;
    }
    cut = ed_limited(ctx, r->target, t, start, end, text);
    JS_FreeValue(ctx, text);
    JS_FreeValue(ctx, r->text);
    r->text = cut;
    if (start == end && ed_string_empty(ctx, r->text)) return false;
    undo_stack_edit(ctx, r->target, t, r->command, start, end, r->text);
    text_control_selection_user_replace(ctx, r->target, (uint32_t)start, (uint32_t)end, r->text);
    return true;
}

/* Tells the zone the value the person gave an `input` of its own chrome, a presented document that runs no script and so
   cannot tell it itself: `field.value {"id":…,"value":…}`. */
static void ed_state_value(JSContext *ctx, JSValueConst el)
{
    lxb_dom_element_t *e = lxb_dom_interface_element(node_of(el));
    size_t n = 0, id_n = 0;
    const lxb_char_t *id;
    const char *s, *fields[1];
    JsonBuf b = { 0 };
    char *record, *op;
    JSValue value;

    if (!engine_presented() || !scripting_disabled_for_settings(ctx) || html_form_is_textarea(node_of(el))) return;
    id = lxb_dom_element_get_attribute(e, (const lxb_char_t *)"id", 2, &id_n);
    if (id == NULL || id_n == 0) return;
    value = text_control_selection_text(ctx, el);
    s = JS_ToCStringLen(ctx, &n, value);
    CHECK(s != NULL, "editor: a control's text could not be read");
    json_buf_raw(&b, "{");
    json_buf_key(&b, "id");
    json_buf_str_n(&b, (const char *)id, id_n);
    json_buf_raw(&b, ",");
    json_buf_key(&b, "value");
    json_buf_str_n(&b, s, n);
    json_buf_raw(&b, "}");
    JS_FreeCString(ctx, s);
    JS_FreeValue(ctx, value);
    fields[0] = record = json_buf_take(&b);
    op = engine_notice_build("field.value", fields, 1);
    engine_host_notify(ctx, op);
    free(op);
    free(record);
}

/* ---- the run ------------------------------------------------------------------------------------------------- */

void editor_run_init(EditorRun *r)
{
    int k;

    r->target = r->text = r->ev = JS_UNDEFINED;
    clipboard_commands_init(&r->clipboard);
    page_selection_init(&r->page);
    rich_editor_init(&r->rich);
    primary_selection_init(&r->primary);
    STEP_CB_FOREACH(r->cb, k) r->cb[k] = JS_UNDEFINED;
}

void editor_run_visit(JSContext *ctx, EditorRun *r, JSStepVisit *v)
{
    int k;

    v->tree(ctx, (void **)&r->job, NULL, 0, &layout_job_step_ops);
    caret_reveal_visit(ctx, &r->reveal, v);
    clipboard_commands_visit(ctx, &r->clipboard, v);
    page_selection_visit(ctx, &r->page, v);
    rich_editor_visit(ctx, &r->rich, v);
    primary_selection_visit(ctx, &r->primary, v);
    v->val(ctx, &r->target);
    v->val(ctx, &r->text);
    v->val(ctx, &r->ev);
    STEP_CB_FOREACH(r->cb, k) v->val(ctx, &r->cb[k]);
}

bool editor_takes(JSContext *ctx, JSValueConst el, EditorCommand c)
{
    lxb_dom_node_t *n = node_of(el);

    if (c == EDITOR_NONE || n == NULL || n->type != LXB_DOM_NODE_TYPE_ELEMENT) return false;
    if (clipboard_commands_is(c)) return !clipboard_commands_ignores(el, c);
    if (ed_is_history(c)) {
        JSValue step = undo_stack_target(ctx, n, c == EDITOR_REDO);
        bool has = !JS_IsNull(step);

        JS_FreeValue(ctx, step);
        return has;
    }
    return editing_text_is(ctx, el) || (!html_form_is_textarea(n) && !text_control_selection_has_cursor(n) &&
                                        (page_selection_takes(ctx, el, c) || rich_editor_takes(ctx, el, c)));
}

bool editor_edits(JSContext *ctx, JSValueConst el)
{
    return editing_text_is(ctx, el) ? ed_mutable(ctx, el) : rich_editor_takes(ctx, el, EDITOR_INSERT_TEXT);
}

void editor_begin(JSContext *ctx, EditorRun *r, JSValueConst el, EditorCommand c, JSValueConst text)
{
    DCHECK(r->job == NULL && r->fphase == 0, "an editing command began inside another");
    DCHECK(editor_takes(ctx, el, c), "an editing command began at an element that does not take it");
    JS_FreeValue(ctx, r->target);
    JS_FreeValue(ctx, r->text);
    r->target = ed_is_history(c)           ? undo_stack_target(ctx, node_of(el), c == EDITOR_REDO)
                : clipboard_commands_is(c) ? clipboard_commands_target(ctx, el)
                                           : JS_DupValue(ctx, el);
    r->text = JS_DupValue(ctx, text);
    r->command = (uint8_t)c;
    r->stage = clipboard_commands_is(c)            ? ED_CLIPBOARD
               : editing_text_is(ctx, r->target)   ? (ed_input_type(c) != NULL ? ED_BEFOREINPUT
                                                      : c == EDITOR_SELECT_ALL ? ED_SELECTSTART : ED_MOVE)
               : ed_input_type(c) == NULL          ? ED_PAGE
               : html_editing_host_of(node_of(r->target)) != NULL ? ED_RICH
                                                                  : ED_BEFOREINPUT;   /* a step's control, or host, no more */
    r->refused = false;
    if (r->stage == ED_PAGE) page_selection_begin_command(ctx, &r->page, el, c);
    if (r->stage == ED_RICH) rich_editor_begin(ctx, &r->rich, c, r->target, JS_NULL, text);
}

/* Fires the input event `type` of the command: a request while the listeners run, then 0 with `*not_canceled`. */
static int ed_fire(JSContext *ctx, EditorRun *r, const char *type, JSValue *in, bool *not_canceled, JSValue **out_cb,
                   int *out_argc)
{
    JSValue v = *in;
    int rc;

    *in = JS_UNDEFINED;
    if (JS_IsUndefined(r->ev)) {
        r->ev = input_event_new_to_fire(ctx, type, ed_input_type(r->command),
                                        ed_inserts(r->command) ? (JSValueConst)r->text : JS_NULL, JS_UNDEFINED, JS_NULL,
                                        document_window_of(node_of(r->target)));
        CHECK(!JS_IsException(r->ev), "editor: OOM building an input event");
    }
    rc = event_target_fire_run(ctx, &r->fphase, STEP_CB(r->cb), r->target, r->ev, JS_UNDEFINED, v, not_canceled, out_cb,
                               out_argc);
    if (rc > 0) return rc;
    JS_FreeValue(ctx, r->ev);
    r->ev = JS_UNDEFINED;
    return 0;
}

/* The place `r`'s command reads off the lines of its textarea: a step code while the layout rests or forks, 0 with `*p`. */
static int ed_line_place_run(JSContext *ctx, JSStepHdr *hdr, EditorRun *r, const EditingText *t, EdPlace *p)
{
    lxb_dom_element_t *el = lxb_dom_interface_element(node_of(r->target));
    BlockFlowRun whole = { 0 };
    LayoutJobDrive d;
    CssPx height;
    bool context = false, ready;
    int rc;

    if (r->job == NULL) r->job = layout_job_take();
    if ((rc = layout_job_fork(ctx, hdr, r->job))) return rc;
    rest_unit_begin(REST_UNIT_LAYOUT_WORK);
    layout_job_enter(r->job);
    ready = layout_job_drive_begin_resting(&d) && block_flow_establishes_inline_context_ask(el, &context) &&
            (!context || (line_box_glyphs_ask(el, whole, line_box_available_width_derived()) &&
                          used_value_content_ask(el, true, &height)));
    if (ready && context) *p = ed_line_place(el, t, ed_is_move(r->command) ? ed_move_of(r->command) : r->command);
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

/* Whether the step a history command is about is still its target's, which a beforeinput listener could change. */
static bool ed_history_stands(JSContext *ctx, const EditorRun *r)
{
    JSValue now = undo_stack_target(ctx, node_of(r->target), r->command == EDITOR_REDO);
    bool stands = !JS_IsNull(now) && node_of(now) == node_of(r->target);

    JS_FreeValue(ctx, now);
    return stands;
}

int editor_run(JSContext *ctx, JSStepHdr *hdr, EditorRun *r, JSValue in, JSValue **out_cb, int *out_argc)
{
    bool not_canceled = true, changed = false, focuses = false;
    EditingText t;
    int rc;

    if (r->stage == ED_PAGE) {
        if ((rc = page_selection_run(ctx, hdr, &r->page, in, out_cb, out_argc))) return rc;
        if (!ed_selects(r->command)) return 0;
        in = JS_UNDEFINED;
        r->stage = ED_PRIMARY;
    }
    if (r->stage == ED_CLIPBOARD) {
        JSValue text;

        if ((rc = clipboard_commands_run(ctx, hdr, &r->clipboard, r->target, r->command, in, &changed, &text, out_cb, out_argc)))
            return rc;
        in = JS_UNDEFINED;
        JS_FreeValue(ctx, r->text);
        r->text = text;
        if (!changed || !document_fully_active(ctx)) return 0;
        changed = false;
        if (editing_text_is(ctx, r->target)) {
            r->stage = ED_BEFOREINPUT;
        } else {
            if (!rich_editor_takes(ctx, r->target, r->command)) return 0;
            if (JS_IsString(r->text)) {
                text = ed_line_feeds(ctx, r->text);
                JS_FreeValue(ctx, r->text);
                r->text = text;
            }
            rich_editor_begin(ctx, &r->rich, r->command, r->target, r->target, r->text);
            r->stage = ED_RICH;
        }
    }
    if (r->stage == ED_RICH) return rich_editor_run(ctx, hdr, &r->rich, ed_input_type(r->command), in, out_cb, out_argc);
    if (r->stage == ED_BEFOREINPUT) {
        if (r->fphase == 0 && JS_IsUndefined(r->ev) && !ed_is_history(r->command) && !ed_mutable(ctx, r->target)) {
            JS_FreeValue(ctx, in);
            return 0;
        }
        if ((rc = ed_fire(ctx, r, "beforeinput", &in, &not_canceled, out_cb, out_argc))) return rc;
        if (!not_canceled || !document_fully_active(ctx) || !editing_text_is(ctx, r->target) ||
            !(ed_is_history(r->command) ? ed_history_stands(ctx, r) : ed_mutable(ctx, r->target))) {
            r->refused = true;
            JS_FreeValue(ctx, in);
            return 0;
        }
        r->stage = ED_EDIT;
        if (ed_is_history(r->command)) {
            JS_FreeValue(ctx, in);
            in = JS_UNDEFINED;
            if (undo_stack_apply(ctx, node_of(r->target), r->command == EDITOR_REDO, ed_mutable(ctx, r->target), &focuses))
                ed_state_value(ctx, r->target);
            r->edited = true;
            r->stage = focuses ? ED_FOCUS : ED_REVEAL;
        }
    }
    if (r->stage == ED_FOCUS) {
        /* What was edited gets the focus where the person has gone on to something else. */
        if (r->fphase != 0 || !focus_element_has_the_focus(ctx, node_of(r->target))) {
            JSValue v = in;

            in = JS_UNDEFINED;
            rc = focus_element_run(ctx, r->target, &r->fphase, STEP_CB(r->cb), v, out_cb, out_argc);
            if (rc > 0) return rc;
        }
        if (!document_fully_active(ctx) || !editing_text_is(ctx, r->target)) {
            JS_FreeValue(ctx, in);
            return 0;
        }
        r->edited = true;
        r->stage = ED_REVEAL;
    }
    if (r->stage == ED_SELECTSTART) {
        /* Selection API §6.1 selectstart event, which Chrome 159.0.8154.112 fires in a control for this command alone. */
        JSValue v = in;

        in = JS_UNDEFINED;
        if (JS_IsUndefined(r->ev)) {
            r->ev = event_new(ctx, "selectstart", /*bubbles*/ true, /*cancelable*/ true);
            CHECK(!JS_IsException(r->ev), "editor: OOM building selectstart");
        }
        rc = event_target_fire_run(ctx, &r->fphase, STEP_CB(r->cb), r->target, r->ev, JS_UNDEFINED, v, &not_canceled, out_cb,
                                   out_argc);
        if (rc > 0) return rc;
        JS_FreeValue(ctx, r->ev);
        r->ev = JS_UNDEFINED;
        if (!not_canceled || !document_fully_active(ctx) || !editing_text_is(ctx, r->target)) return 0;
        r->stage = ED_MOVE;
    }
    if (r->stage == ED_MOVE || r->stage == ED_EDIT) {
        EditorCommand c = ed_is_move(r->command) ? ed_move_of(r->command) : r->command;
        EdPlace p;

        JS_FreeValue(ctx, in);
        in = JS_UNDEFINED;
        editing_text_open(ctx, r->target, &t);
        p = (EdPlace){ editing_text_focus(&t), false, NAN };
        if (ed_reads_lines(r->target, r->command)) {
            if ((rc = ed_line_place_run(ctx, hdr, r, &t, &p))) {
                editing_text_close(ctx, &t);
                return rc;
            }
        } else if (ed_is_move(r->command) || c == EDITOR_DELETE_TO_BEGINNING_OF_LINE) {
            p = ed_place(&t, c);
        }
        if (r->stage == ED_MOVE) undo_stack_close_typing(ctx, node_of(r->target));
        if (r->command == EDITOR_SELECT_ALL) {
            const TextControlCaret all = { 0, (uint32_t)t.n, false, false, NAN };

            if (text_control_selection_person_select(ctx, r->target, &all))
                text_control_selection_person_selected(ctx, r->target);
        } else if (r->stage == ED_MOVE) {
            const TextControlCaret to = ed_moved(&t, r->command, p);

            if (text_control_selection_person_select(ctx, r->target, &to))
                text_control_selection_person_selected(ctx, r->target);
        } else {
            changed = ed_edit(ctx, r, &t, p.at);
            if (changed) ed_state_value(ctx, r->target);
        }
        editing_text_close(ctx, &t);
        if (r->stage == ED_EDIT && !changed) return 0;
        r->edited = changed;
        r->stage = ED_REVEAL;
    }
    if (r->stage == ED_REVEAL) {
        JS_FreeValue(ctx, in);
        in = JS_UNDEFINED;
        if ((rc = caret_reveal_run(ctx, hdr, &r->reveal, r->target))) return rc;
        if (!r->edited && !ed_selects(r->command)) return 0;
        r->stage = r->edited ? ED_INPUT : ED_PRIMARY;
    }
    if (r->stage == ED_PRIMARY) {
        JS_FreeValue(ctx, in);
        return primary_selection_run(ctx, hdr, &r->primary, editing_text_is(ctx, r->target) ? (JSValueConst)r->target : JS_NULL);
    }
    DCHECK(r->stage == ED_INPUT, "an editing command resumed at a stage it does not have");
    if ((rc = ed_fire(ctx, r, "input", &in, NULL, out_cb, out_argc))) return rc;
    JS_FreeValue(ctx, in);
    return 0;
}

/* ---- a command of the window's own menu ------------------------------------------------------------------------ */

typedef struct {
    JSStepHdr hdr;       /* first: the driver writes the def and the operand bounds through it */
    bool      begun;
    EditorRun run;
} PersonCommandState;

static int g_command_stepid = -1;

static void command_visit(JSContext *ctx, void *st, JSStepVisit *v) { editor_run_visit(ctx, &((PersonCommandState *)st)->run, v); }

static int command_step(JSContext *ctx, void *st, JSValue cb_result, JSValue **out_cb, int *out_argc)
{
    PersonCommandState *s = st;
    JSValue target;
    int32_t c = 0;

    if (!s->begun) {
        s->begun = true;
        editor_run_init(&s->run);
        JS_ToInt32(ctx, &c, step_arg(&s->hdr, 0));
        target = document_fully_active(ctx) ? focus_key_event_target(ctx) : JS_NULL;
        if (JS_IsNull(target) || !editor_takes(ctx, target, (EditorCommand)c)) {
            JS_FreeValue(ctx, target);
            JS_FreeValue(ctx, cb_result);
            return JS_STEP_DONE;
        }
        /* A menu's command is the person's act as a key press is (HTML §6.4.2 Processing model). */
        user_activation_notify(ctx);
        editor_begin(ctx, &s->run, target, (EditorCommand)c, JS_UNDEFINED);
        JS_FreeValue(ctx, target);
    }
    return editor_run(document_realm_of(node_of(s->run.target)), &s->hdr, &s->run, cb_result, out_cb, out_argc);
}

#define COMMAND_STAGES(X) X(COMMAND_RUN, "the editing command a person chose in the window's menu")
enum { COMMAND_STAGES(JS_STEP_STAGE_ENUM) };
static const char *const COMMAND_STEPS[] = { COMMAND_STAGES(JS_STEP_STAGE_LABEL) NULL };

static const JSTrampStepDef command_def = {
    sizeof(PersonCommandState), command_step, NULL, 0,
    .visit = command_visit,
    .algorithm = "a person's editing command",
    .steps = COMMAND_STEPS,
    .host_steps = 1   /* minted only as a flow's frame */
};

void editor_init(JSContext *ctx)
{
    DCHECK(g_command_stepid < 0, "editor_init ran twice in one agent");
    g_command_stepid = JS_RegisterStepDef(JS_GetRuntime(ctx), &command_def);
    CHECK(g_command_stepid >= 0, "no step id for the person's command");
    agent_state_id("event", &g_command_stepid, "the person's command machine (core/editing/editor.c)");
    dom_edit_init(ctx);
}

void editor_free(void)
{
    DCHECK(g_command_stepid >= 0, "the person's command was released in an agent that never declared it");
    g_command_stepid = -1;
    dom_edit_free();
}

JSValue *editor_person_command_flow(JSContext *ctx, const char *command)
{
    EditorCommand c = editing_behavior_command_named(command);
    JSValue fn, arg = JS_NewInt32(ctx, c), *base;

    if (c == EDITOR_NONE) return NULL;
    fn = JS_NewCFunction2(ctx, NULL, "personCommand", 1, JS_CFUNC_step, g_command_stepid);
    CHECK(!JS_IsException(fn), "the person's command function could not be allocated");
    base = JS_FlowNewCall(ctx, fn, JS_UNDEFINED, 1, (JSValueConst *)&arg, false);
    JS_FreeValue(ctx, fn);
    CHECK(base != NULL, "the person's command frame could not be allocated");
    return base;
}
