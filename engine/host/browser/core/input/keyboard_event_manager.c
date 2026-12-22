/* A person's key, as Blink's KeyboardEventManager fires it and in UI Events §3.5.5 Keyboard Event Order: a press
 * dispatches keydown (§3.5.6.1), then, for a key whose press enters text, keypress (§8.3.1.1), then the default
 * action of the key: an edit of a text control between beforeinput and input (§3.4.3), or for Tab HTML §6.6.5
 * Sequential focus navigation. A release dispatches keyup (§3.5.6.2) at the element focused then, so Tab's keyup
 * lands on the newly focused control. A canceled keydown or keypress cancels the default action, a canceled
 * beforeinput the edit. Every event is trusted, bubbles, cancels (input excepted) and composes, as Chrome's are.
 * Where the target is no form control, the arrows, Page Up, Page Down, Home, End and Space scroll from it
 * (core/input/scroll_manager.h).
 * Enter and Space click what they activate (core/input/keyboard_activation.h), and Enter in a form's field commits its
 * change and submits the form implicitly.
 * Named residual. Not covered: the default actions of the keys that move the cursor or the selection in a text control
 * (arrows, Home, End, their Shift forms), a scroll from the node last clicked where nothing has the focus, of Escape (a
 * close request: core/html/close_request.h's residual), of editing hosts (contenteditable), word deletions, and a text
 * control's maxlength. Next diff builds the cursor and selection moves of a text control with selectionchange. Absence
 * shows as: text typed after an arrow key landing where the cursor was before it. */
#include <stdbool.h>
#include <stdint.h>
#include <stdlib.h>
#include <string.h>

#include "check.h"
#include "quickjs.h"
#include "quickjs-step.h"
#include "core/agent_state.h"
#include "core/idl_slots.h"
#include "core/dom/document.h"
#include "core/dom/node.h"
#include "core/events/event.h"
#include "core/events/event_target.h"
#include "core/events/input_event.h"
#include "core/events/keyboard_event.h"
#include "core/events/pointer_event.h"
#include "core/html/focus.h"
#include "core/html/html_form.h"
#include "core/html/input_value.h"
#include "core/html/text_control_change.h"
#include "core/html/text_control_selection.h"
#include "core/html/user_activation.h"
#include "core/input/keyboard_activation.h"
#include "core/input/keyboard_event_manager.h"
#include "core/input/scroll_manager.h"
#include "core/layout/layout_job.h"

#define KEY_STAGES(X) \
    X(KEY_DOWN,        "UI Events §3.5.6.1 keydown") \
    X(KEY_PRESS,       "UI Events §8.3.1.1 keypress") \
    X(KEY_BEFOREINPUT, "UI Events §3.4.3.1 beforeinput, then the text control's edit") \
    X(KEY_INPUT,       "UI Events §3.4.3.2 input") \
    X(KEY_CHANGE,      "HTML §4.10.5.5 Common event behaviors (fire change)") \
    X(KEY_CLICK,       "HTML §6.5.1 Click events, the click a key makes") \
    X(KEY_SUBMIT,      "HTML §4.10.22.2 Implicit submission") \
    X(KEY_TAB,         "HTML §6.6.5 Sequential focus navigation (run the focusing steps for candidate)") \
    X(KEY_SCROLL,      "UI Events §3.5.6.1 keydown and §8.3.1.1 keypress, the default action of a key that scrolls") \
    X(KEY_UP,          "UI Events §3.5.6.2 keyup")
enum { KEY_STAGES(JS_STEP_STAGE_ENUM) };
static const char *const KEY_STEPS[] = { KEY_STAGES(JS_STEP_STAGE_LABEL) NULL };

/* The text control edit a key's default action performs, by Input Events Level 2's inputType. */
typedef enum { EDIT_INSERT_TEXT, EDIT_LINE_BREAK, EDIT_DELETE_BACKWARD, EDIT_DELETE_FORWARD, EDIT_STEP } KeyEdit;
static const char *const EDIT_INPUT_TYPE[] = {
    "insertText", "insertLineBreak", "deleteContentBackward", "deleteContentForward", "insertText",
};

typedef struct {
    JSStepHdr   hdr;            /* first: the driver writes the def and the operand bounds through it */
    uint8_t     fphase;         /* the outstanding fire or focus request's phase */
    uint8_t     edit;           /* KeyEdit, from KEY_BEFOREINPUT on */
    bool        submits;        /* KEY_SUBMIT's form is submitted from itself, no button being clicked */
    bool        not_canceled;   /* the last dispatch's answer */
    bool        started;        /* the state's values are initialized (the block starts zeroed) */
    JSValue     ev;             /* the stage's event (owned), JS_UNDEFINED before it is built */
    JSValue     fired;          /* the last key event dispatched, whose modifiers a click it makes has (owned) */
    EventFireCb cb;             /* the request buffer, wide enough for a fire and for the focusing steps */
    JSValue     target;         /* the stage's event target (owned) */
    JSValue     focus;          /* KEY_TAB's candidate, KEY_SUBMIT's button or form (owned) */
    JSValue     text;           /* EDIT_STEP's new value; for EDIT_INSERT_TEXT, what of the key's text went in (owned) */
    ScrollManagerRun scroll;    /* KEY_SCROLL's */
} KeyState;

/* The key's members are the call's arguments: pressed, key, code, text, location, keyCode, modifiers, repeat. */
enum { ARG_PRESSED, ARG_KEY, ARG_CODE, ARG_TEXT, ARG_LOCATION, ARG_KEY_CODE, ARG_MODIFIERS, ARG_REPEAT, ARG_N };

static int g_person_key_stepid = -1;

static void key_visit(JSContext *ctx, void *st, JSStepVisit *v)
{
    KeyState *s = st;
    int k;

    v->val(ctx, &s->ev);
    v->val(ctx, &s->fired);
    v->val(ctx, &s->target);
    v->val(ctx, &s->focus);
    v->val(ctx, &s->text);
    STEP_CB_FOREACH(s->cb, k) v->val(ctx, &s->cb[k]);
    scroll_manager_visit(ctx, &s->scroll, v);
}

static uint32_t key_arg_u32(JSContext *ctx, KeyState *s, int i)
{
    uint32_t v = 0;

    CHECK(JS_ToUint32(ctx, &v, step_arg(&s->hdr, i)) == 0, "keyboard event manager: a key member is no number");
    return v;
}

/* The realm whose active document holds `el`: its events are minted there, with that document's Window. */
static JSContext *key_realm(JSValueConst el)
{
    lxb_dom_node_t *n = node_of(el);
    JSContext *realm;

    DCHECK(n != NULL && n->owner_document != NULL, "a key event's target is no node of a document");
    realm = document_active_realm_of(lxb_dom_interface_node(n->owner_document));
    DCHECK(realm != NULL, "a key event's target is in a document that is no realm's active document");
    return realm;
}

/* The KeyboardEventInit every key event of the act shares, with `type`'s legacy codes (UI Events §7.3.1 for
   keydown and keyup, §7.3.2's conflated model for keypress, as Chrome 155 reports both). */
static JSValue key_event(JSContext *ctx, KeyState *s, const char *type, uint32_t char_code)
{
    JSContext *realm = key_realm(s->target);
    JSValue init = idl_slots_new(realm), ev;
    uint32_t modifiers = key_arg_u32(ctx, s, ARG_MODIFIERS);
    uint32_t key_code = char_code ? char_code : key_arg_u32(ctx, s, ARG_KEY_CODE);

    CHECK(!JS_IsException(init), "keyboard event manager: OOM building a key event's dictionary");
    JS_SetPropertyStr(realm, init, "bubbles", JS_TRUE);
    JS_SetPropertyStr(realm, init, "cancelable", JS_TRUE);
    JS_SetPropertyStr(realm, init, "composed", JS_TRUE);
    JS_SetPropertyStr(realm, init, "view", JS_DupValue(realm, document_window_of(node_of(s->target))));
    JS_SetPropertyStr(realm, init, "detail", JS_NewInt32(realm, 0));
    JS_SetPropertyStr(realm, init, "keyCode", JS_NewUint32(realm, key_code));
    JS_SetPropertyStr(realm, init, "charCode", JS_NewUint32(realm, char_code));
    JS_SetPropertyStr(realm, init, "key", JS_DupValue(realm, step_arg(&s->hdr, ARG_KEY)));
    JS_SetPropertyStr(realm, init, "code", JS_DupValue(realm, step_arg(&s->hdr, ARG_CODE)));
    JS_SetPropertyStr(realm, init, "location", JS_NewUint32(realm, key_arg_u32(ctx, s, ARG_LOCATION)));
    JS_SetPropertyStr(realm, init, "repeat", JS_NewBool(realm, JS_ToBool(ctx, step_arg(&s->hdr, ARG_REPEAT))));
    JS_SetPropertyStr(realm, init, "shiftKey", JS_NewBool(realm, modifiers & ENGINE_KEY_SHIFT));
    JS_SetPropertyStr(realm, init, "ctrlKey", JS_NewBool(realm, modifiers & ENGINE_KEY_CONTROL));
    JS_SetPropertyStr(realm, init, "altKey", JS_NewBool(realm, modifiers & ENGINE_KEY_ALT));
    JS_SetPropertyStr(realm, init, "metaKey", JS_NewBool(realm, modifiers & ENGINE_KEY_META));
    ev = keyboard_event_new_trusted(realm, type, init);
    JS_FreeValue(realm, init);
    CHECK(!JS_IsException(ev), "keyboard event manager: OOM building a key event");
    return ev;
}

/* A trusted, bubbling Event with no members of its own. */
static JSValue key_plain_event(JSContext *realm, const char *name, bool composed)
{
    JSValue type = JS_NewString(realm, name);
    JSValue ev = event_new_derived(realm, event_proto(realm), type, /*bubbles*/ true, /*cancelable*/ false, composed,
                                   /*trusted*/ true);

    JS_FreeValue(realm, type);
    return ev;
}

/* The stage's target, answered afresh: UI Events §3.5.5's focused element, body or root element. False when the
   document has none, which ends the act. */
static bool key_target(JSContext *ctx, KeyState *s)
{
    JS_FreeValue(ctx, s->target);
    s->target = focus_key_event_target(ctx);
    return !JS_IsNull(s->target);
}

/* Whether the target is a text control the person edits: a mutable textarea, or a mutable input whose text the keys edit
   (input_value_person_types). */
static bool key_target_edits(KeyState *s)
{
    lxb_dom_node_t *n = node_of(s->target);
    JSContext *realm;

    if (n == NULL || n->type != LXB_DOM_NODE_TYPE_ELEMENT) return false;
    realm = key_realm(s->target);
    if (html_form_is_textarea(n)) return html_form_textarea_is_mutable(realm, s->target);
    return html_form_input_state(n) != INPUT_STATE_NONE && input_value_person_types(realm, s->target);
}

/* Dispatches the stage's event at the target: a request while the listeners run, then 0 with s->not_canceled set
   and the event released. `*in` is the answer the entry carried, handed to the first request only. */
static int key_fire(JSContext *ctx, KeyState *s, JSValue *in, JSValue **out_cb, int *out_argc)
{
    JSValue v = *in;
    int r;

    *in = JS_UNDEFINED;
    r = event_target_fire_run(ctx, &s->fphase, STEP_CB(s->cb), s->target, s->ev, JS_UNDEFINED, v,
                              &s->not_canceled, out_cb, out_argc);
    if (r > 0) return r;
    if (keyboard_event_is(ctx, s->ev)) {
        JS_FreeValue(ctx, s->fired);
        s->fired = JS_DupValue(ctx, s->ev);
    }
    JS_FreeValue(ctx, s->ev);
    s->ev = JS_UNDEFINED;
    return 0;
}

/* The click the key event just dispatched makes at `el`, under key_fire's contract. */
static int key_click(JSContext *ctx, KeyState *s, JSValueConst el, JSValue *in, JSValue **out_cb, int *out_argc)
{
    JSValue v = *in;
    int r;

    *in = JS_UNDEFINED;
    if (s->fphase == 0) {
        s->ev = pointer_event_new_simulated_click(key_realm(el), document_window_of(node_of(el)), s->fired);
        CHECK(!JS_IsException(s->ev), "keyboard event manager: OOM building a click");
    }
    r = event_target_simulated_click_run(ctx, &s->fphase, STEP_CB(s->cb), el, s->ev, v, out_cb, out_argc);
    if (r > 0) return r;
    JS_FreeValue(ctx, s->ev);
    s->ev = JS_UNDEFINED;
    return 0;
}

/* Whether the key event just dispatched, at the element focused now, clicks it. */
static bool key_clicks(JSContext *ctx, KeyState *s, KeyboardActivationEvent at)
{
    const char *key;
    bool clicks;

    if (!key_target(ctx, s)) return false;
    key = JS_ToCString(ctx, step_arg(&s->hdr, ARG_KEY));
    CHECK(key != NULL, "keyboard event manager: the key value could not be read");
    clicks = keyboard_activation_clicks(key_realm(s->target), s->target, at, key);
    JS_FreeCString(ctx, key);
    return clicks;
}

/* The text the key's press enters, as a JS string the caller does not own. */
static JSValueConst key_text(KeyState *s)
{
    return step_arg(&s->hdr, ARG_TEXT);
}

/* Whether the string `v` is empty. */
static bool key_str_empty(JSContext *ctx, JSValueConst v)
{
    size_t n = 0;
    const char *c = JS_ToCStringLen(ctx, &n, v);

    CHECK(c != NULL, "keyboard event manager: a key string could not be read");
    JS_FreeCString(ctx, c);
    return n == 0;
}

static bool key_is(JSContext *ctx, KeyState *s, const char *name)
{
    const char *k = JS_ToCString(ctx, step_arg(&s->hdr, ARG_KEY));
    bool is;

    CHECK(k != NULL, "keyboard event manager: the key value could not be read");
    is = strcmp(k, name) == 0;
    JS_FreeCString(ctx, k);
    return is;
}

/* Whether the press makes a focus a click began an indicated one (core/html/focus.h's focus_key_pressed). */
static bool key_indicates_focus(JSContext *ctx, KeyState *s)
{
    static const char *const MODIFIERS[] = { "Shift", "Control", "Alt", "AltGraph", "Meta" };

    for (size_t i = 0; i < sizeof MODIFIERS / sizeof MODIFIERS[0]; i++)
        if (key_is(ctx, s, MODIFIERS[i])) return false;
    return (key_arg_u32(ctx, s, ARG_MODIFIERS) & (ENGINE_KEY_CONTROL | ENGINE_KEY_ALT | ENGINE_KEY_META)) == 0;
}

/* The first code point of the text the press enters: keypress's charCode. */
static uint32_t key_text_code_point(JSContext *ctx, KeyState *s)
{
    size_t n = 0;
    const uint16_t *u = JS_ToCStringLenUTF16(ctx, &n, key_text(s));
    uint32_t cp;

    CHECK(u != NULL && n > 0, "keyboard event manager: a keypress was asked of a key that enters no text");
    cp = u[0];
    if (n > 1 && u[0] >= 0xD800 && u[0] <= 0xDBFF && u[1] >= 0xDC00 && u[1] <= 0xDFFF)
        cp = 0x10000 + (((uint32_t)u[0] - 0xD800) << 10) + ((uint32_t)u[1] - 0xDC00);
    JS_FreeCStringUTF16(ctx, u);
    return cp;
}

/* Begins the scroll the key makes where its target scrolls by keys, and answers whether it makes one. Space is asked
   at its keypress and the others at their keydown. Chrome 159.0.8154.112: an arrow scrolls 40 pixels, Page Up, Page
   Down and Space (Shift reversing it) a page, Home and End to an end. */
static bool key_scroll_begin(JSContext *ctx, KeyState *s)
{
    static const struct { const char *key; ScrollGranularity by; double dx, dy; } SCROLLS[] = {
        { "ArrowUp", SCROLL_BY_LINE, 0, -1 },   { "ArrowDown", SCROLL_BY_LINE, 0, 1 },
        { "ArrowLeft", SCROLL_BY_LINE, -1, 0 }, { "ArrowRight", SCROLL_BY_LINE, 1, 0 },
        { "PageUp", SCROLL_BY_PAGE, 0, -1 },    { "PageDown", SCROLL_BY_PAGE, 0, 1 },
        { "Home", SCROLL_BY_DOCUMENT, 0, -1 },  { "End", SCROLL_BY_DOCUMENT, 0, 1 },
        { " ", SCROLL_BY_PAGE, 0, 1 },
    };
    uint32_t modifiers = key_arg_u32(ctx, s, ARG_MODIFIERS);
    lxb_dom_node_t *n = node_of(s->target);
    size_t i;

    if (modifiers & (ENGINE_KEY_CONTROL | ENGINE_KEY_ALT | ENGINE_KEY_META)) return false;
    /* A form control takes these keys itself: a text control moves its cursor, a select its choice, and Space
       activates a button. */
    if (html_form_is_submittable(key_realm(s->target), s->target) ||
        keyboard_activation_takes_space(key_realm(s->target), s->target)) return false;
    for (i = 0; i < sizeof SCROLLS / sizeof SCROLLS[0]; i++) {
        bool space = SCROLLS[i].key[0] == ' ', shift = modifiers & ENGINE_KEY_SHIFT;

        if (!key_is(ctx, s, SCROLLS[i].key) || (shift && !space)) continue;
        scroll_manager_begin(&s->scroll, lxb_dom_interface_element(n), SCROLLS[i].by, SCROLLS[i].dx,
                             shift ? -SCROLLS[i].dy : SCROLLS[i].dy);
        return true;
    }
    return false;
}

/* The edit itself, after a beforeinput nobody canceled: answers whether the relevant value changed. Enter in an
   input changes nothing (its line break has no place in a single line). */
static bool key_apply_edit(JSContext *ctx, KeyState *s)
{
    JSContext *realm = key_realm(s->target);
    TcsEdit kind = s->edit == EDIT_DELETE_BACKWARD ? TCS_EDIT_DELETE_BACKWARD
                 : s->edit == EDIT_DELETE_FORWARD  ? TCS_EDIT_DELETE_FORWARD : TCS_EDIT_INSERT;
    uint32_t start, end;
    JSValue text;
    bool textarea = html_form_is_textarea(node_of(s->target));

    (void)ctx;
    if (s->edit == EDIT_LINE_BREAK && !textarea) return false;
    if (s->edit == EDIT_STEP) {
        JS_FreeValue(realm, input_value_set(realm, s->target, s->text));
        return true;
    }
    text_control_selection_edit_range(realm, s->target, kind, &start, &end);
    text = s->edit == EDIT_INSERT_TEXT && !textarea ? input_value_admitted_text(realm, s->target, start, end, key_text(s))
         : s->edit == EDIT_INSERT_TEXT ? JS_DupValue(realm, key_text(s))
         : JS_NewString(realm, s->edit == EDIT_LINE_BREAK ? "\n" : "");
    CHECK(!JS_IsException(text), "keyboard event manager: OOM building an edit's text");
    if (start == end && key_str_empty(realm, text)) {
        JS_FreeValue(realm, text);
        return false;
    }
    text_control_selection_user_replace(realm, s->target, start, end, text);
    JS_FreeValue(realm, s->text);
    s->text = text;
    return true;
}

/* Steps the number field an arrow key is pressed in, whatever modifiers are held: answers the stage the act goes on at, or
   -1 where the value stays. Chrome 159.0.8154.112 asks a beforeinput with the new value first, then fires `input` as a
   plain Event and `change`; a value brought to its limit is asked nothing. */
static int key_step_number(JSContext *ctx, KeyState *s)
{
    JSContext *realm = key_realm(s->target);
    bool asks;

    (void)ctx;
    JS_FreeValue(realm, s->text);
    s->text = JS_UNDEFINED;
    if (!input_value_spin(realm, s->target, key_is(ctx, s, "ArrowUp"), &s->text, &asks)) return -1;
    s->edit = EDIT_STEP;
    if (asks) return KEY_BEFOREINPUT;
    return key_apply_edit(ctx, s) ? KEY_INPUT : -1;
}

/* The stage an Enter that broke no line goes on at in an `input`: a person's uncommitted change is committed first. */
static int key_enter_done(JSContext *ctx, KeyState *s)
{
    (void)ctx;
    return text_control_change_commit(key_realm(s->target), s->target) ? KEY_CHANGE : KEY_SUBMIT;
}

/* What keydown's default action is when the press entered no text: an edit, Tab's navigation, a scroll, or nothing. */
static int key_down_default(JSContext *ctx, KeyState *s)
{
    uint32_t modifiers = key_arg_u32(ctx, s, ARG_MODIFIERS);
    bool plain = !(modifiers & (ENGINE_KEY_CONTROL | ENGINE_KEY_ALT | ENGINE_KEY_META));

    if (plain && key_is(ctx, s, "Backspace")) { s->edit = EDIT_DELETE_BACKWARD; return KEY_BEFOREINPUT; }
    if (plain && key_is(ctx, s, "Delete")) { s->edit = EDIT_DELETE_FORWARD; return KEY_BEFOREINPUT; }
    if (plain && key_is(ctx, s, "Tab")) return KEY_TAB;
    if ((key_is(ctx, s, "ArrowUp") || key_is(ctx, s, "ArrowDown")) && key_target_edits(s) &&
        html_form_input_state(node_of(s->target)) == INPUT_STATE_NUMBER)
        return key_step_number(ctx, s);
    if (key_scroll_begin(ctx, s)) return KEY_SCROLL;
    return -1;
}

static int key_step(JSContext *ctx, void *st, JSValue cb_result, JSValue **out_cb, int *out_argc)
{
    KeyState *s = st;
    JSValue in = cb_result;
    int r, k, next;

    if (!s->started) {
        s->started = true;
        s->ev = s->fired = s->target = s->focus = s->text = JS_UNDEFINED;
        STEP_CB_FOREACH(s->cb, k) s->cb[k] = JS_UNDEFINED;
        s->hdr.stage = JS_ToBool(ctx, step_arg(&s->hdr, ARG_PRESSED)) ? KEY_DOWN : KEY_UP;
    }
    /* Input reaches a navigable's active document only: a listener that navigated the document away ends the
       act there. */
    if (s->fphase == 0 && JS_IsUndefined(s->ev) && !document_fully_active(ctx)) {
        JS_FreeValue(ctx, in);
        return JS_STEP_DONE;
    }
    if (s->hdr.stage == KEY_DOWN) {
        if (JS_IsUndefined(s->ev)) {
            if (!key_target(ctx, s)) { JS_FreeValue(ctx, in); return JS_STEP_DONE; }
            /* HTML §6.4.2 Processing model: keydown is an activation triggering input event unless it is Escape. */
            if (!key_is(ctx, s, "Escape")) user_activation_notify(ctx);
            if (key_indicates_focus(ctx, s)) focus_key_pressed(key_realm(s->target));
            s->ev = key_event(ctx, s, "keydown", 0);
        }
        if ((r = key_fire(ctx, s, &in, out_cb, out_argc))) return r;
        if (!s->not_canceled) { JS_FreeValue(ctx, in); return JS_STEP_DONE; }
        if (document_fully_active(ctx) && key_is(ctx, s, " ") && key_target(ctx, s) &&
            keyboard_activation_takes_space(key_realm(s->target), s->target))
            keyboard_activation_hold(key_realm(s->target), s->target);
        next = document_fully_active(ctx) && key_clicks(ctx, s, KEYBOARD_ACTIVATION_DOWN) ? KEY_CLICK
             : !key_str_empty(ctx, key_text(s)) ? KEY_PRESS : key_down_default(ctx, s);
        if (next < 0) { JS_FreeValue(ctx, in); return JS_STEP_DONE; }
        STEP_GOTO(s->hdr.stage, next, &s->fphase, NULL);
        if (!document_fully_active(ctx)) { JS_FreeValue(ctx, in); return JS_STEP_DONE; }
    }
    if (s->hdr.stage == KEY_PRESS) {
        if (JS_IsUndefined(s->ev)) {
            if (!key_target(ctx, s)) { JS_FreeValue(ctx, in); return JS_STEP_DONE; }
            s->ev = key_event(ctx, s, "keypress", key_text_code_point(ctx, s));
        }
        if ((r = key_fire(ctx, s, &in, out_cb, out_argc))) return r;
        if (!s->not_canceled) { JS_FreeValue(ctx, in); return JS_STEP_DONE; }
        s->edit = key_is(ctx, s, "Enter") ? EDIT_LINE_BREAK : EDIT_INSERT_TEXT;
        if (!document_fully_active(ctx) || !key_target(ctx, s)) { JS_FreeValue(ctx, in); return JS_STEP_DONE; }
        next = key_clicks(ctx, s, KEYBOARD_ACTIVATION_PRESS)             ? KEY_CLICK
             : key_is(ctx, s, " ") && key_scroll_begin(ctx, s)           ? KEY_SCROLL
             : s->edit == EDIT_LINE_BREAK && !key_target_edits(s)        ? key_enter_done(ctx, s) : KEY_BEFOREINPUT;
        STEP_GOTO(s->hdr.stage, next, &s->fphase, NULL);
    }
    if (s->hdr.stage == KEY_BEFOREINPUT) {
        if (JS_IsUndefined(s->ev)) {
            if (!key_target(ctx, s) || !key_target_edits(s)) { JS_FreeValue(ctx, in); return JS_STEP_DONE; }
            JSContext *realm = key_realm(s->target);
            s->ev = input_event_new_to_fire(realm, "beforeinput", EDIT_INPUT_TYPE[s->edit],
                                            s->edit == EDIT_INSERT_TEXT ? key_text(s)
                                            : s->edit == EDIT_STEP      ? (JSValueConst)s->text : JS_NULL,
                                            document_window_of(node_of(s->target)));
            CHECK(!JS_IsException(s->ev), "keyboard event manager: OOM building a beforeinput event");
        }
        if ((r = key_fire(ctx, s, &in, out_cb, out_argc))) return r;
        /* A listener may have moved the focus or made the control immutable; the edit is of the control that is
           still the target and still edits. */
        if (!s->not_canceled || !document_fully_active(ctx) || !key_target_edits(s)) {
            JS_FreeValue(ctx, in);
            return JS_STEP_DONE;
        }
        next = key_apply_edit(ctx, s) ? KEY_INPUT : s->edit == EDIT_LINE_BREAK ? key_enter_done(ctx, s) : -1;
        if (next < 0) { JS_FreeValue(ctx, in); return JS_STEP_DONE; }
        STEP_GOTO(s->hdr.stage, next, &s->fphase, NULL);
    }
    if (s->hdr.stage == KEY_INPUT) {
        if (JS_IsUndefined(s->ev)) {
            JSContext *realm = key_realm(s->target);
            s->ev = s->edit == EDIT_STEP
                        ? key_plain_event(realm, "input", true)
                        : input_event_new_to_fire(realm, "input", EDIT_INPUT_TYPE[s->edit],
                                                  s->edit == EDIT_INSERT_TEXT ? (JSValueConst)s->text : JS_NULL,
                                                  document_window_of(node_of(s->target)));
            CHECK(!JS_IsException(s->ev), "keyboard event manager: OOM building an input event");
        }
        if ((r = key_fire(ctx, s, &in, out_cb, out_argc))) return r;
        if (s->edit != EDIT_STEP) { JS_FreeValue(ctx, in); return JS_STEP_DONE; }
        STEP_GOTO(s->hdr.stage, KEY_CHANGE, &s->fphase, NULL);
    }
    if (s->hdr.stage == KEY_CHANGE) {
        if (JS_IsUndefined(s->ev)) {
            s->ev = key_plain_event(key_realm(s->target), "change", false);
            CHECK(!JS_IsException(s->ev), "keyboard event manager: OOM building a change event");
        }
        if ((r = key_fire(ctx, s, &in, out_cb, out_argc))) return r;
        if (s->edit != EDIT_LINE_BREAK) { JS_FreeValue(ctx, in); return JS_STEP_DONE; }
        STEP_GOTO(s->hdr.stage, KEY_SUBMIT, &s->fphase, NULL);
    }
    if (s->hdr.stage == KEY_SUBMIT) {
        if (s->fphase == 0) {
            JSContext *realm = key_realm(s->target);

            if (s->edit != EDIT_LINE_BREAK || !keyboard_activation_submits(realm, s->target)) {
                JS_FreeValue(ctx, in);
                return JS_STEP_DONE;
            }
            /* Chrome 159.0.8154.112 tells a search field of an Enter with an event of its own. */
            if (html_form_input_state(node_of(s->target)) == INPUT_STATE_SEARCH)
                event_target_fire(realm, s->target, key_plain_event(realm, "search", false), JS_UNDEFINED,
                                  TASK_SOURCE_USER_INTERACTION);
            JS_FreeValue(ctx, s->focus);
            s->focus = keyboard_activation_implicit_submission(realm, s->target, &s->submits);
            if (JS_IsNull(s->focus)) { JS_FreeValue(ctx, in); return JS_STEP_DONE; }
        }
        if (!s->submits) {
            if ((r = key_click(ctx, s, s->focus, &in, out_cb, out_argc))) return r;
            JS_FreeValue(ctx, in);
            return JS_STEP_DONE;
        }
        r = html_form_submit_implicitly_run(key_realm(s->focus), s->focus, &s->fphase, STEP_CB(s->cb), in, out_cb, out_argc);
        return r > 0 ? r : JS_STEP_DONE;
    }
    if (s->hdr.stage == KEY_CLICK) {
        if ((r = key_click(ctx, s, s->target, &in, out_cb, out_argc))) return r;
        keyboard_activation_release(key_realm(s->target), s->target);
        JS_FreeValue(ctx, in);
        return JS_STEP_DONE;
    }
    if (s->hdr.stage == KEY_SCROLL) {
        JS_FreeValue(ctx, in);
        r = scroll_manager_run(ctx, &s->hdr, &s->scroll);
        return r ? r : JS_STEP_DONE;
    }
    if (s->hdr.stage == KEY_TAB) {
        if (s->fphase == 0) {
            /* Reading being rendered; the walk has no resting drive (focus_focusable_area_exists's residual). */
            LayoutJob *job = layout_job_new();
            JSContext *realm;

            layout_job_enter(job);
            JS_FreeValue(ctx, s->focus);
            s->focus = focus_sequential_navigation(ctx, !(key_arg_u32(ctx, s, ARG_MODIFIERS) & ENGINE_KEY_SHIFT),
                                                   &realm);
            layout_job_leave(job);
            layout_job_free(job);
            if (JS_IsNull(s->focus)) { JS_FreeValue(ctx, in); return JS_STEP_DONE; }
            DCHECK(realm == key_realm(s->focus), "HTML §6.6.5's candidate is not in the realm the search named");
        }
        {
            JSValue v = in;

            in = JS_UNDEFINED;
            r = focus_element_run(key_realm(s->focus), s->focus, &s->fphase, STEP_CB(s->cb), v, out_cb, out_argc);
            if (r > 0) return r;
            DCHECK(r == 0, "HTML §6.6.4's focusing steps answered a Tab with neither a park nor a completion");
        }
        return JS_STEP_DONE;
    }
    DCHECK(s->hdr.stage == KEY_UP, "a person's key resumed at a stage KEY_STAGES does not name");
    if (JS_IsUndefined(s->ev)) {
        if (!key_target(ctx, s)) { JS_FreeValue(ctx, in); return JS_STEP_DONE; }
        s->ev = key_event(ctx, s, "keyup", 0);
    }
    if ((r = key_fire(ctx, s, &in, out_cb, out_argc))) return r;
    if (s->not_canceled && document_fully_active(ctx) && key_clicks(ctx, s, KEYBOARD_ACTIVATION_UP)) {
        STEP_GOTO(s->hdr.stage, KEY_CLICK, &s->fphase, NULL);
        r = key_click(ctx, s, s->target, &in, out_cb, out_argc);
        if (r > 0) return r;
    }
    JS_FreeValue(ctx, in);
    return JS_STEP_DONE;
}

static const JSTrampStepDef person_key_def = {
    sizeof(KeyState), key_step, NULL, 0, .visit = key_visit,   /* its completion is undefined */
    .algorithm = "the person's key: UI Events §3.5.5 Keyboard Event Order with the key's default action",
    .steps = KEY_STEPS,
    .host_steps = 1   /* minted only by keyboard_event_manager_person_key_flow, never reachable from page code */
};

void keyboard_event_manager_init(JSContext *ctx)
{
    DCHECK(g_person_key_stepid < 0, "keyboard_event_manager_init ran twice in one agent");
    g_person_key_stepid = JS_RegisterStepDef(JS_GetRuntime(ctx), &person_key_def);
    CHECK(g_person_key_stepid >= 0, "no step id for the person's key");
    agent_state_id("event", &g_person_key_stepid, "the person's key machine (core/input/keyboard_event_manager.c)");
}

void keyboard_event_manager_free(void)
{
    DCHECK(g_person_key_stepid >= 0, "the person's key was released in an agent that never declared it");
    g_person_key_stepid = -1;
}

JSValue *keyboard_event_manager_person_key_flow(JSContext *ctx, const EngineKey *k)
{
    JSValue fn, argv[ARG_N];
    JSValue *base;
    int i;

    DCHECK(g_person_key_stepid >= 0, "the person pressed a key before keyboard_event_manager_init declared the machine");
    fn = JS_NewCFunction2(ctx, NULL, "personKey", ARG_N, JS_CFUNC_step, g_person_key_stepid);
    CHECK(!JS_IsException(fn), "the person's key function could not be allocated");
    argv[ARG_PRESSED] = JS_NewBool(ctx, k->pressed);
    argv[ARG_KEY] = JS_NewString(ctx, k->key);
    argv[ARG_CODE] = JS_NewString(ctx, k->code);
    argv[ARG_TEXT] = JS_NewString(ctx, k->text);
    argv[ARG_LOCATION] = JS_NewUint32(ctx, k->location);
    argv[ARG_KEY_CODE] = JS_NewUint32(ctx, k->key_code);
    argv[ARG_MODIFIERS] = JS_NewUint32(ctx, k->modifiers);
    argv[ARG_REPEAT] = JS_NewBool(ctx, k->repeat);
    for (i = 0; i < ARG_N; i++)
        CHECK(!JS_IsException(argv[i]), "the person's key's members could not be allocated");
    base = JS_FlowNewCall(ctx, fn, JS_UNDEFINED, ARG_N, (JSValueConst *)argv, false);
    JS_FreeValue(ctx, fn);
    for (i = 0; i < ARG_N; i++) JS_FreeValue(ctx, argv[i]);
    CHECK(base != NULL, "the person's key frame could not be allocated");
    return base;
}
