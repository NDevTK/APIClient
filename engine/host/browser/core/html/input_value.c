/* AN INPUT'S VALUE — HTML §4.10.5.1's VALUE SANITIZATION ALGORITHM, and §4.10.5.4's four VALUE MODES.
 *
 * WHEN THE ALGORITHM RUNS — the part that decides whether this is a component or a smear. The standard does NOT
 * sanitize at read time. It runs the algorithm at four named moments, over the ELEMENT'S VALUE:
 *
 *   1. when the element is first created (§4.10.5.1, "When an input element is first created ... the value
 *      sanitization algorithm, if one is defined for the type attribute's state, must be invoked");
 *   2. when the `value` CONTENT ATTRIBUTE is added, set or removed AND the dirty value flag is false — the
 *      element's value is set to that attribute's value (or the empty string) and the algorithm is then run;
 *   3. when the `type` attribute CHANGES STATE — after the three value-mode transfer branches, "invoke the
 *      value sanitization algorithm, if one is defined for the type attribute's new state"; and the Email
 *      state adds one of its own ("when the multiple attribute is set or removed, the user agent must run the
 *      value sanitization algorithm");
 *   4. §4.10.5.4's `value` IDL setter in mode VALUE — set the value, set the DIRTY VALUE FLAG, then sanitize;
 *      and §4.10.5.1's reset algorithm, which clears the flag first.
 *
 * MOMENT 4 IS THIS COMPONENT'S OWN MEMBER and is built here: the assignment is sanitized AT THE ASSIGNMENT and
 * the result is what the element STORES, so nothing downstream sanitizes a second time.
 *
 * MOMENTS 1-3 ALL HANG OFF ONE PLACE — §4.9's ATTRIBUTE CHANGE STEPS, whose chokepoint is `element_attr_changed`
 * in core/dom/element.c. This paragraph used to say "this component cannot register there", and that was a
 * claim about THIS TREE rather than about the algorithm: twelve components register on that hook and four of
 * them are this directory's, so the sentence was false when it was written and it was the load-bearing premise
 * for answering all three moments lazily. It is retired rather than deleted, because the conclusion it reached
 * is right for two of the three and a reader who re-derives the retired reason will re-introduce it:
 *
 *   - MOMENTS 1 and 2 (creation, and the `value` content attribute) are the SAME function, and they stay
 *     lazy ON THEIR MERITS. Moment 2 re-derives the element's value from that attribute at every change to it
 *     while the dirty value flag is false, so between those changes the element's value IS
 *     sanitize(state, attribute) — not approximately, identically. Computing it where the value is asked for is
 *     therefore the trigger's own result and not a lazy stand-in, and a hook would compute the same bytes
 *     earlier. The Email state's `multiple` trigger is lazy for that same reason: the getter reads `multiple`
 *     at the moment it sanitizes, so it is never answering under a stale one.
 *   - MOMENT 3 (the type change) is NOT expressible that way, and THAT is what needs the hook. Two algorithms
 *     compose, which a getter can still do — but §4.10.5's steps also MOVE the value BETWEEN THE ELEMENT AND
 *     ITS `value` CONTENT ATTRIBUTE, and that attribute is read through doors this component does not own:
 *     `getAttribute("value")` answers out of core/dom, so a transfer performed at the next `.value` read would
 *     leave an unrelated subsystem giving a plausible wrong answer in between. It is therefore performed
 *     EAGERLY, at the change, by input_value_attr_changed below, which core/dom/element.c registers.
 *
 * AND THE EAGER ANSWER DELETED THE LAZY ONE RATHER THAN JOINING IT. While moment 3 had no site, the getter
 * composed a type change's two algorithms at READ time and a third slot recorded the state each value had been
 * sanitized in so that it could; a narrower crash stood in front of the cross-mode case, which no read-time
 * answer can reach at all because the transfer is to an attribute another component owns. With the steps
 * running at the change, the value in the slot is ALREADY the composition, the recorded state has no reader,
 * and the crash guards a state the steps make impossible. All three are gone in the diff that registered the
 * hook: a superseded path kept beside a live one hides the live one's gaps, and here it would also have hidden
 * WHICH of the two answers a page was getting.
 *
 * THE DIRTY VALUE FLAG is what decides which of the two candidates the getter answers — the element's own value,
 * or the content attribute. Once a script assigns, the flag is true and the attribute is the DEFAULT, which is
 * why a form reset restores it and why `defaultValue` reflects it.
 *
 * AND THE FILENAME MODE IS A PROJECTION OF §4.10.5.1.17's LIST OF SELECTED FILES, which is why that list lives
 * here beside the value it is read through. `input.value` on a file control IS "C:\fakepath\" plus the first
 * selected file's name, `input.value = ""` EMPTIES that list, and `input.files` is the list itself — one piece
 * of state seen three ways, and split across two components it would be three answers that stop agreeing.
 * The list was hardcoded empty, with a comment here saying the engine "has no file picker" and so could take
 * no other branch. That was a claim about a DEVICE, not about the algorithm: the list, the FileList over it
 * (File API §5), the `accept`/`multiple` filter and §4.10.5.1.17's UPDATE THE FILE SELECTION are all defined
 * without one, and what a headless engine actually lacks is bytes to select — which core/file/file_device.c
 * models the way storage.c models a disk. So a file control now HAS a list, empty until something selects into
 * it through input_files_pick, and every reader of it reads the real thing. */
#include <math.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#include <lexbor/dom/dom.h>

#include "check.h"
#include "quickjs.h"
#include "quickjs-step.h"
#include "core/css/css_color.h"
#include "core/dom/attr_list.h"
#include "core/dom/node.h"
#include "core/events/event.h"
#include "core/events/event_target.h"
#include "core/file/blob.h"
#include "core/file/file_device.h"
#include "core/file/file_list.h"
#include "core/editing/undo_stack.h"
#include "core/html/date_time_microsyntax.h"
#include "core/html/enumerated_attribute.h"
#include "core/html/html_form.h"
#include "core/html/input_checkedness.h"
#include "core/html/input_number.h"
#include "core/html/number_text.h"
#include "core/html/input_value.h"
#include "core/html/number_microsyntax.h"
#include "core/html/text_control_change.h"
#include "core/html/text_control_selection.h"
#include "core/idl_args.h"
#include "core/dom/attr.h"   /* attr_value_concolic — the `value` attribute's concolic value */
#include "solver/concolic.h"
#include "core/idl_lang_types.h"
#include "core/rendering/visual_update.h"
#include "solver/dom_cow.h"
#include <lexbor/core/base.h>   /* lexbor_realloc: the allocator the engine gives its refusal edge */

/* The two per-element slots this component keeps, in the element's internal-slot record (node_internal_slot),
   whose writes the flow's delta captures — so both TIME-TRAVEL: a forked arm's assignment and the files it selected are that flow's, and its
   sibling sees the markup's.
   THERE WAS A THIRD, recording the `type` state the value was sanitized in. It existed to let the getter
   compose a type change's two algorithms LAZILY, at read time, because §4.10.5's type change steps had no site
   to run at; with those steps running eagerly on §4.9's attribute change steps nothing reads it, and a field
   written at four sites and read at none is the broken contract CLAUDE.md §A-FIELD-A-CONSUMER-DEFAULTS names. */
/* The claimant of the typed-text sources (input_value_user_edit), given back at input_value_free. */
#define IV_COMPONENT "input_value"
#define IV_TEXT   "text"             /* the text a number field shows where it is not its value; absent where it is */
#define IV_VALUE  "value"            /* §4.10.5.1's ELEMENT'S VALUE, already sanitized */
#define IV_FILES  "selectedFiles"    /* §4.10.5.1.17's LIST OF SELECTED FILES, as the FileList that IS one */

/* §4.10.5.4's `files` setter, declared once per AGENT — see input_value_declare. */
static int g_id_files_set = -1;

/* Every write of what an input shows. */
static void iv_slot_set(JSContext *ctx, lxb_dom_element_t *el, const char *slot, JSValueConst v)
{
    node_internal_slot_set(ctx, lxb_dom_interface_node(el), slot, v);
    visual_update_element_changed(el);
}

static void iv_slot_clear(JSContext *ctx, lxb_dom_element_t *el, const char *slot)
{
    node_internal_slot_clear(ctx, lxb_dom_interface_node(el), slot);
    visual_update_element_changed(el);
}

/* §4.10.5.1's DIRTY VALUE FLAG, which is not a second slot beside the value but the SAME FACT: the flag is set
   to true by exactly the operation that gives the element a value of its own (§4.10.5.4's value-mode setter,
   and a user edit this engine has none of), and set back to false by exactly the operations that give the value
   back to the `value` content attribute (the reset algorithm, and the type-change branch that re-reads the
   attribute) — both of which drop the element's own value in the same step. So "the element holds a value" and
   "the dirty value flag is true" are one predicate, and stored twice they would be two that stop agreeing.
   Answers that value, OWNED, or JS_UNINITIALIZED while the flag is false: one read, because the flag and the
   value it guards are one internal slot and a second read could only disagree with the first. */
static JSValue iv_dirty(lxb_dom_element_t *el)
{
    return node_internal_slot(lxb_dom_interface_node(el), IV_VALUE);
}

HtmlInputValueMode input_value_mode(HtmlInputState st)
{
    switch (st) {
    /* §4.10.5.1.1 and §4.10.5.1.18/.19/.20/.21 — Hidden and the four button states. */
    case INPUT_STATE_HIDDEN: case INPUT_STATE_SUBMIT: case INPUT_STATE_IMAGE:
    case INPUT_STATE_RESET:  case INPUT_STATE_BUTTON:
        return INPUT_VALUE_MODE_DEFAULT;
    /* §4.10.5.1.15 and §4.10.5.1.16 — Checkbox and Radio Button, whose default is a WORD and not the empty
       string, which is why §4.10.22.4 step 5.7 submits `on`. */
    case INPUT_STATE_CHECKBOX: case INPUT_STATE_RADIO:
        return INPUT_VALUE_MODE_DEFAULT_ON;
    case INPUT_STATE_FILE:                                   /* §4.10.5.1.17 */
        return INPUT_VALUE_MODE_FILENAME;
    default:
        /* Every remaining state — the text family, the date/time family, Number, Range and Color. */
        return INPUT_VALUE_MODE_VALUE;
    }
}

/* §4.10.5.4's default and default/on getters read the `value` CONTENT ATTRIBUTE, at §4.9's key (null namespace,
   `value`): its concolic value when it holds one, so a source stored through `setAttribute` is still a source
   when it is read back, else its bytes. `fallback` is what an absent attribute answers. OWNED. */
static JSValue iv_content_attr(JSContext *ctx, lxb_dom_element_t *el, const char *fallback)
{
    lxb_dom_attr_t *a = dom_attr_get_ns(el, NULL, "value");
    const lxb_char_t *v;
    JSValueConst c;
    size_t len = 0;

    if (!a) return JS_NewString(ctx, fallback);
    c = attr_value_concolic(a);
    if (!JS_IsUndefined(c)) return JS_DupValue(ctx, c);
    v = lxb_dom_attr_value(a, &len);
    return v ? JS_NewStringLen(ctx, (const char *)v, len) : JS_NewStringLen(ctx, "", 0);
}

static bool iv_has_attr(lxb_dom_element_t *el, const char *name)
{
    return dom_attr_get_ns(el, NULL, name) != NULL;
}

/* §4.10.5.1.14's `colorspace` ENUMERATED ATTRIBUTE, whose two keywords name the Limited sRGB and Display P3
   states and whose missing value default AND invalid value default are both Limited sRGB — so this answers the
   one question that has an answer other than the default. An enumerated attribute's keywords are compared ASCII
   case-insensitively, which is why `DISPLAY-P3` is the same state. */
static bool iv_colorspace_is_display_p3(lxb_dom_element_t *el)
{
    static const char P3[] = "display-p3";
    size_t len = 0, i;
    const char *v = (const char *)lxb_dom_element_get_attribute(el, (const lxb_char_t *)"colorspace", 10, &len);

    if (!v || len != sizeof P3 - 1) return false;
    for (i = 0; i < len; i++) {
        char c = v[i];

        if (c >= 'A' && c <= 'Z') c = (char)(c - 'A' + 'a');
        if (c != P3[i]) return false;
    }
    return true;
}

/* ---- a growable byte buffer, for the algorithms that build one ---------------------------------------------- */
typedef struct { char *s; size_t n, cap; } IvBuf;

static void iv_add(IvBuf *b, const char *s, size_t len)
{
    if (b->n + len + 1 > b->cap) {
        size_t c = b->cap ? b->cap * 2 : 64;

        while (c < b->n + len + 1) c *= 2;
        b->s = lexbor_realloc(b->s, c);
        CHECK(b->s != NULL, "input: OOM sanitizing a control's value");
        b->cap = c;
    }
    if (len) memcpy(b->s + b->n, s, len);
    b->n += len;
    b->s[b->n] = 0;
}

/* Infra's "STRIP NEWLINES": remove every U+000A LF and U+000D CR. The Text, Search, Telephone and Password
   states' whole sanitization algorithm, and the first half of the URL and Email states'. */
static void iv_strip_newlines(IvBuf *b, const char *s, size_t len)
{
    size_t i, start = 0;

    for (i = 0; i <= len; i++) {
        if (i != len && s[i] != '\n' && s[i] != '\r') continue;
        iv_add(b, s + start, i - start);
        start = i + 1;
    }
}

static bool iv_is_ws(char c) { return c == '\t' || c == '\n' || c == '\f' || c == '\r' || c == ' '; }

/* Infra's "STRIP LEADING AND TRAILING ASCII WHITESPACE", over a span. */
static void iv_trim(const char *s, size_t *pstart, size_t *pend)
{
    while (*pstart < *pend && iv_is_ws(s[*pstart])) (*pstart)++;
    while (*pend > *pstart && iv_is_ws(s[*pend - 1])) (*pend)--;
}

/* ---- §4.10.5.1's VALUE SANITIZATION ALGORITHM ---------------------------------------------------------------
 *
 * Keyed on the STATE, because that is how the standard states it: each of §4.10.5.1's twenty-one sections
 * defines its own algorithm or defines none, and several that look like neighbours are not (URL and Email strip
 * whitespace where Text and Telephone do not; Range substitutes a default where Number empties the value;
 * Hidden, the checkables and the buttons define nothing at all).
 *
 * `value` is CONSUMED; the result is OWNED. `pchanged` (may be NULL) says whether the algorithm DECIDED
 * anything — which is exactly the condition under which a later type change could compose two algorithms, and
 * therefore the condition under which the state is worth recording. */
static JSValue iv_sanitize(JSContext *ctx, lxb_dom_element_t *el, HtmlInputState st, JSValue value, bool *pchanged)
{
    const char *s;
    size_t len = 0;
    IvBuf b = { 0 };
    JSValue r;

    if (pchanged) *pchanged = false;
    /* AN OPAQUE VALUE IS RETURNED AS ITSELF. The algorithms are decisions ABOUT BYTES, and an attacker source
       has none to decide over: its domain admits a string every one of these algorithms leaves alone, so the
       arm this engine keeps is that one. Emptying it instead — which is what "not a valid date string" would
       say if it were asked of a value it cannot read — would delete the source on the way to the sink and
       report a control that carries none. */
    if (concolic_is(value)) return value;

    switch (st) {
    case INPUT_STATE_HIDDEN:
    case INPUT_STATE_CHECKBOX: case INPUT_STATE_RADIO: case INPUT_STATE_FILE:
    case INPUT_STATE_SUBMIT: case INPUT_STATE_IMAGE: case INPUT_STATE_RESET: case INPUT_STATE_BUTTON:
        /* §4.10.5.1.1 and §4.10.5.1.15 through §4.10.5.1.21 define NO value sanitization algorithm. Answered
           here rather than by an "otherwise" so that a state added to the enum has to say which it is. */
        return value;
    default:
        break;
    }

    s = JS_ToCStringLen(ctx, &len, value);
    CHECK(s != NULL, "input: a control's value could not be converted for §4.10.5.1's sanitization");

    switch (st) {
    /* §4.10.5.1.2, §4.10.5.1.3 and §4.10.5.1.6: "Strip newlines from the value." */
    case INPUT_STATE_TEXT: case INPUT_STATE_SEARCH: case INPUT_STATE_TEL: case INPUT_STATE_PASSWORD:
        iv_strip_newlines(&b, s, len);
        break;
    /* §4.10.5.1.4, and §4.10.5.1.5 without `multiple`: "Strip newlines from the value, then strip leading and
       trailing ASCII whitespace from the value." The order is the standard's and it matters — a trailing
       "\n  " leaves whitespace that only the second half removes. */
    case INPUT_STATE_URL:
        iv_strip_newlines(&b, s, len);
        {
            size_t a = 0, z = b.n;

            iv_trim(b.s ? b.s : "", &a, &z);
            if (a || z != b.n) { memmove(b.s, b.s + a, z - a); b.n = z - a; b.s[b.n] = 0; }
        }
        break;
    case INPUT_STATE_EMAIL:
        if (!iv_has_attr(el, "multiple")) {
            iv_strip_newlines(&b, s, len);
            {
                size_t a = 0, z = b.n;

                iv_trim(b.s ? b.s : "", &a, &z);
                if (a || z != b.n) { memmove(b.s, b.s + a, z - a); b.n = z - a; b.s[b.n] = 0; }
            }
        } else {
            /* §4.10.5.1.5's `multiple` form, which is a DIFFERENT algorithm and not the same one twice: split
               on commas, strip each token's leading and trailing ASCII whitespace, and concatenate the tokens
               back with a single U+002C between them — so `a@b , c@d` normalises to `a@b,c@d`, empty tokens and
               all. It does NOT strip newlines, and the whitespace it strips is per TOKEN. */
            size_t start = 0, i;

            for (i = 0; i <= len; i++) {
                size_t a, z;

                if (i != len && s[i] != ',') continue;
                a = start;
                z = i;
                iv_trim(s, &a, &z);
                if (start) iv_add(&b, ",", 1);
                iv_add(&b, s + a, z - a);
                start = i + 1;
            }
        }
        break;
    /* §4.10.5.1.12: "If the value of the element is not a valid floating-point number, then set it to the empty
       string instead." The value is NOT normalised when it is one — `1e2` stays `1e2`. */
    case INPUT_STATE_NUMBER: {
        double d;
        bool valid = false;

        if (len) html_parse_floating_point(s, len, &d, &valid);
        if (valid) iv_add(&b, s, len);
        break;
    }
    /* §4.10.5.1.13: "If the value of the element is not a valid floating-point number, then set it to the best
       representation, as a floating-point number, of the default value", then the section's three corrections of an
       underflow, an overflow and a step mismatch (input_range_clamp). Chrome 159.0.8154.112 writes the number back
       where nothing was corrected too (`05` reads `5`), and this follows it. */
    case INPUT_STATE_RANGE: {
        double d;
        bool valid = false;
        InputStepRange rg;

        if (len) html_parse_floating_point(s, len, &d, &valid);
        input_step_range_of(el, INPUT_STATE_RANGE, &rg);
        DCHECK(rg.has_min && rg.has_max,
               "the Range state answered with no minimum or no maximum — §4.10.5.1.13 states a default for "
               "both, so this state always has both and its default value is always a number");
        if (!valid) d = rg.max < rg.min ? rg.min : rg.min + (rg.max - rg.min) / 2;
        JS_FreeCString(ctx, s);
        JS_FreeValue(ctx, value);
        free(b.s);
        if (pchanged) *pchanged = true;
        return html_best_representation_of_number(ctx, input_range_clamp(d, &rg));
    }
    /* §4.10.5.1.7, §4.10.5.1.8, §4.10.5.1.9 and §4.10.5.1.10 are ONE SENTENCE FOUR TIMES: "If the value of the
       element is not a valid date / month / week / time string, then set it to the empty string instead." They
       differ only in which of §2.3.5's productions they name, and NONE of them rewrites the value it keeps — so
       an accepted value is the author's own bytes, `12:30:00.500` keeping its trailing zeros and `2015-06-06`
       its exact form. The empty string is not any of these productions, which is why an empty value falls out
       as itself with no case of its own. */
    case INPUT_STATE_DATE:
        if (html_is_valid_date_string(s, len)) iv_add(&b, s, len);
        break;
    case INPUT_STATE_MONTH:
        if (html_is_valid_month_string(s, len)) iv_add(&b, s, len);
        break;
    case INPUT_STATE_WEEK:
        if (html_is_valid_week_string(s, len)) iv_add(&b, s, len);
        break;
    case INPUT_STATE_TIME:
        if (html_is_valid_time_string(s, len, NULL)) iv_add(&b, s, len);
        break;
    /* §4.10.5.1.11 IS NOT THAT SENTENCE, and the difference is the point: "If the value of the element is a
       valid local date and time string, then set it to a valid NORMALIZED local date and time string
       representing the same date and time; otherwise, set it to the empty string instead." So this is the one
       date state that REWRITES what it keeps — §2.3.5.5 defines two productions and the one a value may be
       written in is not the one it is stored in. `2015-06-06 12:00:00.000` is accepted and stored back as
       `2015-06-06T12:00`: the U+0020 SPACE separator becomes the T, and the zero seconds are dropped because
       the normalized form's time is "expressed as the shortest possible string for the given time". */
    case INPUT_STATE_DATETIME_LOCAL: {
        HtmlDateTime dt;
        char norm[HTML_NORMALIZED_LOCAL_DATE_AND_TIME_CAP];

        /* ONE WALK ANSWERS BOTH HALVES of the sentence — whether the value is that production, and the date and
           time the normalized form is then built from. Asking the production and then parsing again would be
           two walks over the same bytes, and "the same date and time" would be whatever the second one said. */
        if (html_is_valid_local_date_and_time_string(s, len, &dt))
            iv_add(&b, norm, html_serialize_normalized_local_date_and_time(&dt, norm, sizeof norm));
        break;
    }
    case INPUT_STATE_COLOR: {
        /* §4.10.5.1.14: "Run UPDATE A COLOR WELL CONTROL COLOR for the element". That algorithm's step 2 picks
           the value out of the element the same way this component's callers already did — the `value` content
           attribute while the dirty value flag is false, the element's own value otherwise — so `value` IS its
           result, and steps 3 and 4 are the rest of it: PARSE the value as a CSS color, fall to OPAQUE BLACK
           when the parse returns failure, and set the value to `serialize a color well control color`. The
           failure branch is the one an EMPTY value takes, which is why `<input type=color>` reads back as
           `#000000` and never as the empty string. */
        CssColor c;
        char hex[8];
        char fn[CSS_COLOR_FUNCTION_MAX];
        bool alpha = iv_has_attr(el, "alpha");

        if (!css_color_parse(s, len, &c)) c = CSS_COLOR_OPAQUE_BLACK;   /* update step 3's opaque black */

        /* `serialize a color well control color` STEP 3: "If element's alpha attribute is not specified, then
           set color's alpha component to be fully opaque." The attribute is what decides whether the end user
           may move the alpha at all, so a control without it does not merely hide the alpha — it discards the
           one the value carried, and the value it reads back has none. Fully opaque also means MISSING is no
           longer the right answer for it: the alpha is now a real 1, not a `none` a serialization would echo. */
        if (!alpha) {
            c.a = 1.0;
            c.missing &= ~CSS_COLOR_MISSING_ALPHA;
        }

        if (!iv_colorspace_is_display_p3(el)) {
            /* STEP 4, the Limited sRGB state — the missing value default, so the state of nearly every colour
               well there is. Its two sub-branches are one algorithm with two serializations: the colour is
               converted to 'srgb' (4.1) and each component rounded into 0 to 255 (4.2) either way, and only
               then does the `alpha` attribute decide the FORM. Without it the value is §16.2.1's
               HTML-compatible `#rrggbb` (4.3), which the spec keeps "for compatibility with an earlier version
               of the color well control"; with it the same 8-bit colour is written through §16.5's `color()`
               function (4.4), which is the only one of the two forms that can carry an alpha at all. */
            css_color_convert(&c, CSS_COLOR_SPACE_SRGB);
            css_color_quantize_8bit(&c);
            if (!alpha) {
                css_color_serialize_html(&c, hex);
                iv_add(&b, hex, 7);
            }
            else {
                iv_add(&b, fn, css_color_serialize_function(&c, fn));
            }
        }
        else {
            /* STEP 5, the Display P3 state: "Set color to color converted to the 'display-p3' color space",
               and serialize that. There is NO rounding step here and no gamut clip — the 8-bit quantization
               belongs to the Limited sRGB state alone, and §10.1 retains an out-of-gamut component rather than
               mapping it, which is why the spec's own example of this state's value is
               `color(display-p3 1.84 -0.19 0.72 / 0.6)`: red above 1 and green below 0, both preserved. */
            css_color_convert(&c, CSS_COLOR_SPACE_DISPLAY_P3);
            iv_add(&b, fn, css_color_serialize_function(&c, fn));
        }
        break;
    }
    default:
        DFAIL("a state of the `type` attribute reached §4.10.5.1's value sanitization with no algorithm named "
              "for it — every one of §4.10.5.1's twenty-one sections either defines one or defines none, so "
              "name this state in one of the two groups above");
        break;
    }

    if (pchanged) *pchanged = b.n != len || (len && memcmp(b.s, s, len) != 0);
    r = JS_NewStringLen(ctx, b.s ? b.s : "", b.n);
    JS_FreeCString(ctx, s);
    JS_FreeValue(ctx, value);
    free(b.s);
    return r;
}

/* ---- §4.10.5.4's `value` IDL attribute ---------------------------------------------------------------------- */

static HtmlInputState iv_state_of(JSValueConst wrap, lxb_dom_element_t **pel)
{
    lxb_dom_node_t *n = node_of(wrap);
    HtmlInputState st = html_form_input_state(n);

    *pel = st == INPUT_STATE_NONE ? NULL : lxb_dom_interface_element(n);
    return st;
}

JSValue input_value_current(JSContext *ctx, lxb_dom_element_t *el)
{
    HtmlInputState st = html_form_input_state(lxb_dom_interface_node(el));
    JSValue own;

    DCHECK(input_value_mode(st) == INPUT_VALUE_MODE_VALUE, "a current value was asked of an input in another mode");
    /* The stored value stands as it is: every operation that gives the element one sanitizes it at the assignment
       (§4.10.5.4's setter step 4), and a type change sanitizes it again under the new state (§4.10.5, its step 6). */
    own = iv_dirty(el);
    if (!JS_IsUninitialized(own)) return own;
    return iv_sanitize(ctx, el, st, iv_content_attr(ctx, el, ""), NULL);
}

JSValue input_value_shown(JSContext *ctx, lxb_dom_element_t *el)
{
    JSValue text = node_internal_slot(lxb_dom_interface_node(el), IV_TEXT);

    DCHECK(JS_IsUninitialized(text) || html_form_input_state(lxb_dom_interface_node(el)) == INPUT_STATE_NUMBER,
           "an input that is no number field shows a text beside its value; the type change drops it");
    return JS_IsUninitialized(text) ? input_value_current(ctx, el) : text;
}

bool input_value_is_bad_input(JSContext *ctx, lxb_dom_element_t *el)
{
    JSValue text = node_internal_slot(lxb_dom_interface_node(el), IV_TEXT), value;
    size_t n = 0, vn = 0;
    const char *s;
    bool bad;

    if (JS_IsUninitialized(text)) return false;
    value = input_value_current(ctx, el);
    s = JS_ToCStringLen(ctx, &vn, value);
    CHECK(s != NULL, "input: a number field's value could not be read");
    JS_FreeCString(ctx, s);
    JS_FreeValue(ctx, value);
    s = JS_ToCStringLen(ctx, &n, text);
    CHECK(s != NULL, "input: a number field's text could not be read");
    JS_FreeCString(ctx, s);
    JS_FreeValue(ctx, text);
    bad = n != 0 && vn == 0;   /* the sanitization emptied what the text stands for */
    return bad;
}

JSValue input_value_get(JSContext *ctx, JSValueConst wrap)
{
    lxb_dom_element_t *el;
    HtmlInputState st = iv_state_of(wrap, &el);

    DCHECK(st != INPUT_STATE_NONE, "§4.10.5.4's `value` getter ran on something that is not an `input` — the "
                                   "member is HTMLInputElement's and its brand check is the caller's");
    if (!el) return JS_NewStringLen(ctx, "", 0);
    switch (input_value_mode(st)) {
    case INPUT_VALUE_MODE_VALUE:
        return input_value_current(ctx, el);
    case INPUT_VALUE_MODE_DEFAULT:
        return iv_content_attr(ctx, el, "");
    case INPUT_VALUE_MODE_DEFAULT_ON:
        return iv_content_attr(ctx, el, "on");
    case INPUT_VALUE_MODE_FILENAME: {
        /* "On getting, return the string `C:\fakepath\` followed by the name of the FIRST FILE in the list of
           selected files, if any, or the empty string if the list is empty." The prefix cannot be mistaken for
           a path component of the name, because path components are stripped where a file enters the device. */
        static const char FAKE[] = "C:\\fakepath\\";
        JSValue first = input_files_item(ctx, wrap, 0), r;
        const char *name;
        size_t nlen;
        char *buf;

        if (JS_IsUndefined(first)) return JS_NewStringLen(ctx, "", 0);
        name = blob_file_name_of(first);
        DCHECK(name != NULL, "the list of selected files held a value that is not a File — File API §5 is a "
                             "list of File objects and file_list_new asserts that at every build, so a plain "
                             "Blob cannot have got in");
        nlen = name ? strlen(name) : 0;
        buf = lexbor_malloc(sizeof FAKE - 1 + nlen);
        CHECK(buf != NULL, "input: OOM building a file control's value");
        memcpy(buf, FAKE, sizeof FAKE - 1);
        if (nlen) memcpy(buf + sizeof FAKE - 1, name, nlen);
        r = JS_NewStringLen(ctx, buf, sizeof FAKE - 1 + nlen);
        free(buf);
        JS_FreeValue(ctx, first);
        return r;
    }
    }
    DFAIL("§4.10.5.4 names four modes of the `value` IDL attribute and a fifth arrived");
    return JS_NewStringLen(ctx, "", 0);
}

/* Drops the text a number field shows beside its value, so that it shows the value. */
static void iv_text_drop(JSContext *ctx, lxb_dom_element_t *el)
{
    JSValue text = node_internal_slot(lxb_dom_interface_node(el), IV_TEXT);

    if (!JS_IsUninitialized(text)) iv_slot_clear(ctx, el, IV_TEXT);
    JS_FreeValue(ctx, text);
}

/* §4.10.5.4 step 5's "IS DIFFERENT FROM oldValue" — a comparison of two values this engine produced. AN
   UNKNOWN ON EITHER SIDE IS UNDECIDABLE AND COUNTS AS DIFFERENT, which is the sound direction: uncertainty
   keeps the arm, and the arm is the cursor move the standard makes on a real change. */
static bool iv_value_differs(JSContext *ctx, JSValueConst a, JSValueConst b)
{
    const char *x, *y;
    size_t xn = 0, yn = 0;
    bool differ;

    if (concolic_is(a) || concolic_is(b)) return true;
    x = JS_ToCStringLen(ctx, &xn, a);
    y = JS_ToCStringLen(ctx, &yn, b);
    CHECK(x != NULL && y != NULL, "input: a value could not be read for §4.10.5.4's step 5");
    differ = xn != yn || memcmp(x, y, xn) != 0;
    JS_FreeCString(ctx, x);
    JS_FreeCString(ctx, y);
    return differ;
}

void input_value_set_relevant(JSContext *ctx, JSValueConst wrap, JSValueConst val)
{
    lxb_dom_element_t *el;
    HtmlInputState st = iv_state_of(wrap, &el);

    DCHECK(input_value_mode(st) == INPUT_VALUE_MODE_VALUE,
           "§4.10.20's relevant value was written on an `input` whose value is not its own — the offset members "
           "apply to the five text states and every one of them is in value mode, so a caller that reached "
           "here asked its applicability question wrongly");
    if (!el) return;
    /* Storing the element's own value IS setting the dirty value flag — see iv_dirty — which is §4.10.20's
       step 2. The sanitization the `value` setter runs at its step 4 is deliberately NOT run here; see the
       header. */
    iv_slot_set(ctx, el, IV_VALUE, val);
}

void input_value_set_shown(JSContext *ctx, JSValueConst wrap, JSValueConst text)
{
    lxb_dom_element_t *el;
    HtmlInputState st = iv_state_of(wrap, &el);
    size_t n = 0;
    const char *s;
    char *stated;
    JSValue value;

    if (st != INPUT_STATE_NUMBER || concolic_is(text)) {
        input_value_set_relevant(ctx, wrap, text);
        return;
    }
    s = JS_ToCStringLen(ctx, &n, text);
    CHECK(s != NULL, "input: the text a person left in a number field could not be read");
    stated = lexbor_malloc(n + 1);
    CHECK(stated != NULL, "input: OOM reading a number field's text");
    value = JS_NewStringLen(ctx, stated, number_text_value(s, n, stated));
    CHECK(!JS_IsException(value), "input: OOM building a number field's value");
    lexbor_free(stated);
    JS_FreeCString(ctx, s);
    value = iv_sanitize(ctx, el, st, value, NULL);
    iv_slot_set(ctx, el, IV_VALUE, value);
    if (iv_value_differs(ctx, value, text)) iv_slot_set(ctx, el, IV_TEXT, text);
    else                                    iv_text_drop(ctx, el);
    JS_FreeValue(ctx, value);
}

/* `typed` as a field of one line takes it (Blink's TextFieldInputType::HandleBeforeTextInsertedEvent): the line breaks at
   its end left out and each other one a space. Owned. */
static JSValue iv_one_line(JSContext *ctx, JSValueConst typed)
{
    size_t n = 0, w = 0;
    const uint16_t *s = JS_ToCStringLenUTF16(ctx, &n, typed);
    uint16_t *line;
    JSValue out;

    CHECK(s != NULL, "input: a typed text could not be read in code units");
    while (n > 0 && (s[n - 1] == '\n' || s[n - 1] == '\r')) n--;
    line = lexbor_malloc((n + 1) * sizeof *line);
    CHECK(line != NULL, "input: OOM bringing a typed text to one line");
    for (size_t i = 0; i < n; i++) {
        if (s[i] == '\r' && i + 1 < n && s[i + 1] == '\n') i++;
        line[w++] = s[i] == '\n' || s[i] == '\r' ? ' ' : s[i];
    }
    out = JS_NewStringUTF16(ctx, line, w);
    CHECK(!JS_IsException(out), "input: OOM building a line of typed text");
    lexbor_free(line);
    JS_FreeCStringUTF16(ctx, s);
    return out;
}

JSValue input_value_admitted_text(JSContext *ctx, JSValueConst wrap, uint32_t start, uint32_t end, JSValueConst typed)
{
    lxb_dom_element_t *el;
    JSValue shown, example, out;
    const uint16_t *s = NULL, *t;
    size_t sn = 0, tn = 0;
    char *text;

    if (iv_state_of(wrap, &el) != INPUT_STATE_NUMBER) return iv_one_line(ctx, typed);
    shown = input_value_shown(ctx, el);
    example = concolic_is(shown) ? concolic_example(ctx, shown) : JS_DupValue(ctx, shown);
    JS_FreeValue(ctx, shown);
    if (JS_IsString(example)) {
        s = JS_ToCStringLenUTF16(ctx, &sn, example);
        CHECK(s != NULL, "input: a number field's text could not be read in code units");
    }
    t = JS_ToCStringLenUTF16(ctx, &tn, typed);
    CHECK(t != NULL, "input: a typed text could not be read in code units");
    text = lexbor_malloc(tn + 1);
    CHECK(text != NULL, "input: OOM filtering a typed text");
    out = JS_NewStringLen(ctx, text, number_text_filter(s, sn, start, end, t, tn, text));
    CHECK(!JS_IsException(out), "input: OOM building a filtered text");
    lexbor_free(text);
    JS_FreeCStringUTF16(ctx, t);
    if (s != NULL) JS_FreeCStringUTF16(ctx, s);
    JS_FreeValue(ctx, example);
    return out;
}

bool input_value_person_types(JSContext *ctx, JSValueConst wrap)
{
    lxb_dom_element_t *el;

    return iv_state_of(wrap, &el) == INPUT_STATE_NUMBER ? html_form_input_is_mutable(ctx, wrap)
                                                       : input_value_user_types(ctx, wrap);
}

bool input_value_user_types(JSContext *ctx, JSValueConst wrap)
{
    lxb_dom_element_t *el;

    switch (iv_state_of(wrap, &el)) {
    case INPUT_STATE_TEXT: case INPUT_STATE_SEARCH: case INPUT_STATE_TEL: case INPUT_STATE_URL:
    case INPUT_STATE_EMAIL: case INPUT_STATE_PASSWORD:
        return html_form_input_is_mutable(ctx, wrap);
    default:
        return false;
    }
}

void input_value_user_edit(JSContext *ctx, JSValueConst wrap, const char *src, const char *event)
{
    lxb_dom_element_t *el;
    HtmlInputState st = iv_state_of(wrap, &el);
    char shape[96];
    JSValue typed, now;
    int n;

    DCHECK(input_value_user_types(ctx, wrap),
           "a person typed into a control that takes no typed text — the typing act is stated only for a mutable "
           "`input` in a free-text state, so the act and its target were answered from different elements");
    DCHECK(src != NULL && *src && event != NULL && *event, "typed text was minted with no source or event identity");
    if (!concolic_source_declared_by(IV_COMPONENT, src)) {
        concolic_declare_source(IV_COMPONENT, src, "", 0, SRC_DELIVER_USER_INPUT);
        concolic_declare_source_event(IV_COMPONENT, src, event);
    }
    n = snprintf(shape, sizeof shape, "{%s}", src);
    CHECK(n > 0 && (size_t)n < sizeof shape, "input: a typed source's name does not fit its shape");
    typed = concolic_new(ctx, shape, src, CONCOLIC_WHOSE_WORLD, idl_member_types("HTMLInputElement", "value"),
                         JS_UNDEFINED);
    now = iv_sanitize(ctx, el, st, typed, NULL);
    iv_slot_set(ctx, el, IV_VALUE, now);
    JS_FreeValue(ctx, now);
    /* §4.10.20's clamp runs whenever the relevant value changes; the cursor stands after the last character
       typed. Every free-text state has a text entry cursor. */
    text_control_selection_value_changed(ctx, wrap);
    text_control_selection_move_to_end(ctx, wrap);
}

JSValue input_value_set(JSContext *ctx, JSValueConst wrap, JSValueConst val)
{
    lxb_dom_element_t *el;
    HtmlInputState st = iv_state_of(wrap, &el);

    DCHECK(st != INPUT_STATE_NONE, "§4.10.5.4's `value` setter ran on something that is not an `input`");
    if (!el) return JS_UNDEFINED;
    switch (input_value_mode(st)) {
    case INPUT_VALUE_MODE_VALUE: {
        JSValue now;

        JSValue old = JS_UNINITIALIZED;
        bool has_cursor = text_control_selection_has_cursor(lxb_dom_interface_node(el));

        /* Steps 1-4: let oldValue be the element's value, set the element's value to the new value, set the
           DIRTY VALUE FLAG, and invoke the value sanitization algorithm. Storing the element's own value IS
           setting the flag — see iv_dirty.
           THE SLOT KEEPS THE VALUE and not its bytes, so a concolic stays a concolic all the way to §4.10.22.4's
           entry list: `input.value = location.hash` then `submit()` is an endpoint carrying an attacker
           source. */
        if (has_cursor) old = input_value_get(ctx, wrap);              /* step 1 */
        iv_text_drop(ctx, el);   /* Chrome 159 shows the value afterwards, one equal to the old value too */
        now = iv_sanitize(ctx, el, st, JS_DupValue(ctx, val), NULL);
        iv_slot_set(ctx, el, IV_VALUE, now);
        JS_FreeValue(ctx, now);
        if (has_cursor) {
            /* §4.10.20's clamp, which runs "whenever the relevant value changes" and preserves a selection
               that still fits — then step 5: "If the element's value (after applying the value sanitization
               algorithm) is different from oldValue, AND THE ELEMENT HAS A TEXT ENTRY CURSOR POSITION, move the
               text entry cursor position to the end of the text control, unselecting any selected text and
               resetting the selection direction to \"none\"." The second conjunct is what `has_cursor` is, so a
               `type=number` assignment runs neither of these. */
            JSValue after = input_value_get(ctx, wrap);

            text_control_selection_value_changed(ctx, wrap);
            if (iv_value_differs(ctx, old, after)) text_control_selection_move_to_end(ctx, wrap);
            JS_FreeValue(ctx, after);
            JS_FreeValue(ctx, old);
        }
        return JS_UNDEFINED;
    }
    case INPUT_VALUE_MODE_DEFAULT:
    case INPUT_VALUE_MODE_DEFAULT_ON: {
        /* "On setting, set the value of the element's `value` CONTENT ATTRIBUTE to the new value" — which is
           why `checkbox.value = 'x'` is visible to `getAttribute` and a `type=text` assignment is not. */
        const char *s;
        size_t len = 0;

        if (concolic_is(val)) {
            const char *shape = concolic_shape_c(val);

            dom_cow_set_attribute(el, "value", shape ? shape : "", shape ? strlen(shape) : 0, val);
            return JS_UNDEFINED;
        }
        s = JS_ToCStringLen(ctx, &len, val);
        CHECK(s != NULL, "input: a `value` assignment could not be converted for the content attribute");
        dom_cow_set_attribute(el, "value", s, len, JS_UNDEFINED);
        JS_FreeCString(ctx, s);
        return JS_UNDEFINED;
    }
    case INPUT_VALUE_MODE_FILENAME: {
        /* "On setting, if the new value is the empty string, EMPTY the list of selected files; otherwise, throw
           an `InvalidStateError` DOMException." Both branches are real: the first is how a page clears a
           control it has driven a selection into, and the throw is not optional — a page distinguishes it from
           an assignment that silently did nothing. */
        size_t len = 0;
        const char *s = JS_ToCStringLen(ctx, &len, val);
        bool empty;

        CHECK(s != NULL, "input: a `value` assignment could not be converted for the File Upload state");
        /* A CONCOLIC is never the empty string here: its own text is a shape, and the branch this state's
           setter takes on an unknown is the one the standard takes on everything that is not "". */
        empty = len == 0 && !concolic_is(val);
        JS_FreeCString(ctx, s);
        if (empty) {
            input_files_clear(ctx, wrap);
            return JS_UNDEFINED;
        }
        return JS_ThrowDOMException(ctx, "InvalidStateError",
                                    "an `input` in the File Upload state was assigned a value other than the "
                                    "empty string");
    }
    }
    DFAIL("§4.10.5.4 names four modes of the `value` IDL attribute and a fifth arrived");
    return JS_UNDEFINED;
}

/* ---- §4.10.5's TYPE CHANGE STEPS ----------------------------------------------------------------------------
 *
 * "When an input element's type attribute changes state, the user agent must run the following steps" — nine of
 * them, in §4.10.5 The input element rather than in §4.10.5.1 States of the type attribute, which is where an
 * earlier crash in this file sent its readers.
 *
 * WHY EAGERLY AND NOT AT THE NEXT READ. Steps 2 and 3 change the ELEMENT'S value, which this file owns and
 * could therefore compose at the getter exactly as the within-mode case is composed. Step 1 does not: it writes
 * the `value` CONTENT ATTRIBUTE, and that attribute is read by `getAttribute`, by the attribute list, by
 * `defaultValue` and by a serializer — none of which come through this component. A transfer deferred to the
 * next `.value` read would therefore leave those doors answering a stale attribute in the meantime, which is
 * not a narrower engine but a wrong one: an unrelated subsystem giving a plausible answer to a question this
 * component was asked. So the steps run where the standard runs them, at the change. */

/* §2.3.3 Keywords and enumerated attributes' DETERMINE THE STATE, over the value the element NO LONGER HAS.
 * The hook fires after the write, so the previous state cannot be read off the element and has to come from the
 * old attribute string.
 * THE THREE SPECIAL STATES ARE ASSERTED EQUAL rather than branched on, and that assert is what makes the one
 * ambiguity in the input harmless. §4.10.5's `type` gives Text as its missing value default and as its invalid
 * value default and declares no empty value default, so §2.3.3's steps 1, 3 and 4 all answer Text — which
 * matters because the chokepoint's old value is `lxb_dom_attr_value`'s and answers NULL both for an attribute
 * that was ABSENT and for one present carrying no value string at all (core/html/html_option.c reasons about
 * the same NULL). Those are §2.3.3's step 1 and its step 3, and while the table below maps both to Text there
 * is nothing to tell apart. The DCHECK stands on THIS ENGINE'S OWN TABLE, so it is an invariant and not a
 * question about the page: the day that table stops agreeing with itself, the shortcut here has to become
 * §2.3.3's four steps and a way to distinguish absent from empty at the chokepoint. */
static HtmlInputState iv_type_state_of(const char *val, size_t len)
{
    const EnumeratedKeyword *k;

    DCHECK(HTML_INPUT_TYPE_ATTRIBUTE.missing == INPUT_STATE_TEXT &&
           HTML_INPUT_TYPE_ATTRIBUTE.empty   == INPUT_STATE_TEXT &&
           HTML_INPUT_TYPE_ATTRIBUTE.invalid == INPUT_STATE_TEXT,
           "§4.10.5's `type` no longer answers the Text state for all three of §2.3.3's missing, empty and "
           "invalid value defaults, so an absent attribute and an unmatched one are no longer the same answer "
           "— this function reads a NULL old value as both and must now tell them apart");
    if (val)
        for (k = HTML_INPUT_TYPE_ATTRIBUTE.keywords; k->keyword; k++)
            if (enumerated_attribute_keyword_match(k->keyword, val, len)) return (HtmlInputState)k->state;
    return INPUT_STATE_TEXT;
}

/* Step 1's "the element's value", read under the state the element is LEAVING — which is why it is computed
 * here and not by input_value_get, whose whole job is to answer under the state the element is IN. The two
 * candidates are §4.10.5.1's, chosen by the dirty value flag, exactly as the getter chooses them. OWNED. */
static JSValue iv_value_under(JSContext *ctx, lxb_dom_element_t *el, HtmlInputState was)
{
    JSValue own = iv_dirty(el);

    if (!JS_IsUninitialized(own)) return own;
    return iv_sanitize(ctx, el, was, iv_content_attr(ctx, el, ""), NULL);
}

void input_value_attr_changed(JSContext *ctx, lxb_dom_element_t *el, const char *ns, const char *local,
                              const char *old_val, size_t old_len)
{
    HtmlInputState was, now;
    HtmlInputValueMode mwas, mnow;
    JSValue own;

    if (ns != NULL || !local || strcmp(local, "type") != 0) return;
    now = html_form_input_state(lxb_dom_interface_node(el));
    if (now == INPUT_STATE_NONE) return;   /* a `type` attribute on something that is not an `input` */
    was = iv_type_state_of(old_val, old_len);
    /* "changes STATE" and not "changes value": `type="TEXT"` overwritten with `type="text"` is one state
       throughout, and §2.3.3's match is ASCII case-insensitive, so the keyword comparison above is what
       decides this rather than a byte comparison of the two attribute values. */
    if (was == now) return;

    mwas = input_value_mode(was);
    mnow = input_value_mode(now);

    if (mwas == INPUT_VALUE_MODE_VALUE &&
        (mnow == INPUT_VALUE_MODE_DEFAULT || mnow == INPUT_VALUE_MODE_DEFAULT_ON)) {
        /* STEP 1: "If the previous state of the element's type attribute put the value IDL attribute in the
           value mode, and the element's value is not the empty string, and the new state of the element's type
           attribute puts the value IDL attribute in either the default mode or the default/on mode, then set
           the element's value content attribute to the element's value."
           A CONCOLIC IS NOT THE EMPTY STRING, which is this file's standing reading of an unknown at a
           §4.10.5 emptiness test — see the File Upload setter, which takes the same arm for the same reason.
           It is also the arm that keeps the source reachable: the transfer carries the taint onto the content
           attribute, so `i.value = location.hash; i.type = "hidden"` still reaches §4.10.22.4's entry list as
           the source it came from, where dropping it would delete an attacker source at a type change. */
        JSValue v = iv_value_under(ctx, el, was);

        if (concolic_is(v)) {
            const char *shape = concolic_shape_c(v);

            dom_cow_set_attribute(el, "value", shape ? shape : "", shape ? strlen(shape) : 0, v);
        } else {
            size_t len = 0;
            const char *s = JS_ToCStringLen(ctx, &len, v);

            CHECK(s != NULL, "input: a control's value could not be converted for §4.10.5's step 1 transfer");
            if (len) dom_cow_set_attribute(el, "value", s, len, JS_UNDEFINED);
            JS_FreeCString(ctx, s);
        }
        JS_FreeValue(ctx, v);
    } else if (mwas != INPUT_VALUE_MODE_VALUE && mnow == INPUT_VALUE_MODE_VALUE) {
        /* STEP 2: "Otherwise, if the previous state of the element's type attribute put the value IDL attribute
           in any mode other than the value mode, and the new state of the element's type attribute puts the
           value IDL attribute in the value mode, then set the value of the element to the value of the value
           content attribute, if there is one, or the empty string otherwise, and then set the control's dirty
           value flag to false."
           BOTH HALVES ARE THE ONE WRITE, because this file holds the flag and the value as one entry — see
           iv_dirty. Dropping the element's own value IS clearing the flag, and with the flag false the getter
           answers sanitize(state, `value` content attribute or ""), which is what the first half of this step
           just stored. Storing it as well would be the second copy that stops agreeing: it would also stop the
           value tracking later writes to that attribute, which a false dirty value flag is exactly what makes
           it do. Clearing the internal slot is that write, captured for the flow's delta like every other. */
        iv_slot_clear(ctx, el, IV_VALUE);
    } else if (mwas != INPUT_VALUE_MODE_FILENAME && mnow == INPUT_VALUE_MODE_FILENAME) {
        /* STEP 3: "Otherwise, if the previous state of the element's type attribute put the value IDL attribute
           in any mode other than the filename mode, and the new state of the element's type attribute puts the
           value IDL attribute in the filename mode, then set the value of the element to the empty string."
           THE VALUE, NOT THE LIST OF SELECTED FILES: the step names the element's value, and in filename mode
           the value is a projection of that list, so emptying the list here would be a second reading of a step
           that does not mention it. */
        JSValue empty = JS_NewStringLen(ctx, "", 0);

        CHECK(!JS_IsException(empty), "input: the empty string could not be allocated for §4.10.5's step 3");
        iv_slot_set(ctx, el, IV_VALUE, empty);
        JS_FreeValue(ctx, empty);
    }

    /* STEP 6: "Invoke the value sanitization algorithm, if one is defined for the type attribute's new state."
       Over whatever the element's value is NOW, which is why the dirty flag is re-read rather than reused: step
       2 has just cleared it, and with it false there is no stored value to sanitize — the element's value is
       the content attribute, and the getter runs the new state's algorithm over it at every read, which is that
       same composition arriving at the moment the standard's own step 2 says it should. iv_sanitize answers a
       value unchanged for every state that defines no algorithm, so "if one is defined" is its own switch and
       not a condition restated here. */
    iv_text_drop(ctx, el);
    text_control_change_drop(ctx, el);
    undo_stack_forget(ctx, lxb_dom_interface_node(el));
    own = iv_dirty(el);
    if (!JS_IsUninitialized(own)) {
        bool changed = false;
        JSValue now_v = iv_sanitize(ctx, el, now, own, &changed);

        if (changed) iv_slot_set(ctx, el, IV_VALUE, now_v);
        JS_FreeValue(ctx, now_v);
    }
    /* STEPS 7-9 — the text entry cursor, which belongs to §4.10.20 and is that component's to answer: whether
       `setRangeText()` applied in a state is its per-state bookkeeping, so the two `let`s and the move are one
       call rather than a predicate exported for this file to guard. The OLD state goes with it for the reason
       it is a parameter here: step 7 is a question about the state the element has already left.
       LAST, and after step 6, because step 9 is a statement about the value the earlier steps settled: a cursor
       is an offset into the relevant value, and moving it before the value it indexes is final would be an
       offset into a string the next step replaces. */
    text_control_selection_type_changed(ctx, el, was);
}

/* ---- §4.10.5.1.17's LIST OF SELECTED FILES, and §4.10.5.4's `files` ------------------------------------------
 *
 * "The input element represents a list of selected files, each file consisting of a filename, a file type, and
 * a file body." The list is per-element state and lives in the same internal-slot record as the value, so a
 * flow that drives a selection has one and its sibling has the markup's empty one.
 *
 * IT IS HELD AS THE FileList ITSELF, not as a list this file would wrap on each read, because §4.10.5.4 makes
 * the OBJECT observable: "return a FileList object that represents the current selected files. THE SAME OBJECT
 * must be returned until the list of selected files changes." A fresh wrapper per read would make
 * `input.files === input.files` false. */

/* The element's list, OWNED, or JS_UNDEFINED when nothing has ever given this element one — which is the empty
   list, and is why every reader below asks file_list_* rather than branching on it. */
static JSValue iv_files_slot(lxb_dom_element_t *el)
{
    JSValue v = node_internal_slot(lxb_dom_interface_node(el), IV_FILES);

    return JS_IsUninitialized(v) ? JS_UNDEFINED : v;
}

/* REPLACE the element's list. The per-flow chokepoint, so the selection reverts with every other write this
   flow made — and the slot DUPS what it is given, so the caller keeps its own reference. */
static void iv_files_store(JSContext *ctx, lxb_dom_element_t *el, JSValueConst files)
{
    DCHECK(file_list_is(ctx, files),
           "an input's list of selected files was set to something that is not a FileList — §4.10.5.4's setter "
           "and §4.10.5.1.17's update the file selection are the only two writers and both brand what they are "
           "given");
    iv_slot_set(ctx, el, IV_FILES, files);
}

/* THE ELEMENT, asserted to be in the state whose algorithms these are. NULL for anything else, which is the
   same guard every member above uses for an `input` that has no element behind it. */
static lxb_dom_element_t *iv_file_control(JSValueConst wrap)
{
    lxb_dom_element_t *el;
    HtmlInputState st = iv_state_of(wrap, &el);

    DCHECK(st == INPUT_STATE_FILE,
           "an algorithm of §4.10.5.1.17's File Upload state ran on a control that is not in it — the list of "
           "selected files belongs to that state and to no other, and every caller has the state in hand");
    return st == INPUT_STATE_FILE ? el : NULL;
}

uint32_t input_files_count(JSContext *ctx, JSValueConst wrap)
{
    lxb_dom_element_t *el = iv_file_control(wrap);
    JSValue held;
    uint32_t n;

    if (!el) return 0;
    held = iv_files_slot(el);
    n = file_list_length(ctx, held);
    JS_FreeValue(ctx, held);
    return n;
}

JSValue input_files_item(JSContext *ctx, JSValueConst wrap, uint32_t i)
{
    lxb_dom_element_t *el = iv_file_control(wrap);
    JSValue held, item;

    if (!el) return JS_UNDEFINED;
    held = iv_files_slot(el);
    item = file_list_item(ctx, held, i);
    JS_FreeValue(ctx, held);
    return item;
}

JSValue input_files_get(JSContext *ctx, JSValueConst wrap)
{
    lxb_dom_element_t *el;
    HtmlInputState st = iv_state_of(wrap, &el);
    JSValue held, fresh;

    DCHECK(st != INPUT_STATE_NONE, "§4.10.5.4's `files` getter ran on something that is not an `input` — the "
                                   "member is HTMLInputElement's and its brand check is at the member");
    /* "If the IDL attribute does not apply, then it must instead return null." It applies to the File Upload
       state and to no other, and a page tells that null from an empty list. */
    if (st != INPUT_STATE_FILE || !el) return JS_NULL;
    held = iv_files_slot(el);
    if (!JS_IsUndefined(held)) return held;
    /* THE EMPTY LIST IS AN OBJECT TOO, and it is minted once and STORED — "the same object must be returned
       until the list of selected files changes", so a control nothing has selected into still answers the same
       FileList on every read. Storing it on a READ is the [SameObject] cache every live collection in this
       engine keeps, and it goes in the flow's delta like any other write. */
    fresh = file_list_new_empty(ctx);
    iv_files_store(ctx, el, fresh);
    return fresh;
}

void input_files_clear(JSContext *ctx, JSValueConst wrap)
{
    lxb_dom_element_t *el = iv_file_control(wrap);
    JSValue held, fresh;
    uint32_t n;

    if (!el) return;
    /* EMPTYING AN EMPTY LIST CHANGES NOTHING, and §4.10.5.4 makes that observable: storing a fresh empty list
       here would change the object `input.files` answers with across an assignment that selected and
       deselected nothing. */
    held = iv_files_slot(el);
    n = file_list_length(ctx, held);
    JS_FreeValue(ctx, held);
    if (n == 0) return;
    fresh = file_list_new_empty(ctx);
    iv_files_store(ctx, el, fresh);
    JS_FreeValue(ctx, fresh);
}

void input_value_reset(JSContext *ctx, JSValueConst wrap)
{
    lxb_dom_element_t *el;
    HtmlInputState st = iv_state_of(wrap, &el);

    DCHECK(st != INPUT_STATE_NONE, "§4.10.5's reset algorithm ran on an element that is not an `input`");
    iv_slot_clear(ctx, el, IV_VALUE);
    iv_text_drop(ctx, el);
    input_checkedness_reset(ctx, el);
    if (st == INPUT_STATE_FILE) input_files_clear(ctx, wrap);
    text_control_selection_value_changed(ctx, wrap);
}

void input_value_cloned(JSContext *ctx, lxb_dom_node_t *src, lxb_dom_node_t *copy)
{
    JSValue v;

    if (html_form_input_state(src) == INPUT_STATE_NONE) return;
    v = node_internal_slot(src, IV_VALUE);
    if (!JS_IsUninitialized(v)) node_internal_slot_set(ctx, copy, IV_VALUE, v);
    JS_FreeValue(ctx, v);
}

/* §4.10.5.1.17's UPDATE THE FILE SELECTION for `wrap`, given the files the user's selection produced:
 *
 *   "Queue an element task on the user interaction task source given element and the following steps:
 *      1. Update element's selected files so that it represents the user's selection.
 *      2. Fire an event named input at the input element, with the bubbles and composed attributes
 *         initialized to true.
 *      3. Fire an event named change at the input element, with the bubbles attribute initialized to true."
 *
 * THERE IS ONE TASK AND ITS THREE STEPS ARE INSIDE IT, which is why this is a machine and not three calls. The
 * store, the `input` fire and the `change` fire are ONE turn of the event loop: nothing the page queued behind
 * this may run between them, and `input` is the very last thing to run before `change`. Written as a store plus
 * two queued fires — which is what this was — they were three separate items, and anything already standing on
 * the queue ran in the gaps. The two fires are therefore event_target_fire_run, the synchronous request reach
 * into §2.9, and the machine is what makes that possible: a listener's body suspends and resumes like any other
 * program, and this task suspends with it. */

#define INPUT_FILES_STAGES(X) \
    X(IFU_SELECT, "HTML §4.10.5.1.17 update the file selection step 1 (update element's selected files so " \
                  "that it represents the user's selection)") \
    X(IFU_INPUT,  "HTML §4.10.5.1.17 update the file selection step 2 (fire an event named input at the " \
                  "input element, with bubbles and composed initialized to true)") \
    X(IFU_CHANGE, "HTML §4.10.5.1.17 update the file selection step 3 (fire an event named change at the " \
                  "input element, with bubbles initialized to true)")
enum { INPUT_FILES_STAGES(JS_STEP_STAGE_ENUM) };
static const char *const INPUT_FILES_STEPS[] = { INPUT_FILES_STAGES(JS_STEP_STAGE_LABEL) NULL };

typedef struct {
    JSStepHdr   hdr;
    uint8_t     fphase;   /* the fire request's own phase — one at a time, reset between the two */
    JSValue     ev;       /* the event of the stage in flight, held across the suspension (owned) */
    EventFireCb cb;       /* the fire request's buffer — the type carries §2.9's argument count */
} InputFilesTask;

static int g_files_task_stepid = -1;

static int js_input_files_step(JSContext *ctx, void *st, JSValue cb_result, JSValue **out_cb, int *out_argc)
{
    InputFilesTask *s = st;
    JSValueConst wrap = step_arg(&s->hdr, 0);
    int r;

    STEP_DISPATCH(INPUT_FILES_STAGES, s->hdr.stage, s->hdr.def->algorithm, JS_STEP_ABRUPT);

    STEP_ARM(IFU_SELECT);
    {
        lxb_dom_element_t *el = iv_file_control(wrap);
        JSValue tv;
        int k;

        JS_FreeValue(ctx, cb_result);
        /* EVERY OWNED FIELD BEFORE THE FIRST THING THAT CAN FAIL — the failure path tears this machine down
           through js_input_files_visit, which frees exactly what the state holds. */
        s->ev = JS_UNDEFINED;
        STEP_CB_FOREACH(s->cb, k) s->cb[k] = JS_UNDEFINED;
        s->fphase = 0;
        DCHECK(el != NULL, "§4.10.5.1.17's queued element task ran on a control that is not in the File Upload "
                           "state — the element is this task's own argument, taken where the task was queued");
        iv_files_store(ctx, el, step_arg(&s->hdr, 1));   /* step 1 */
        /* Step 2's event. `composed` is not one of event_new's arguments because most engine fires do not set
           it; the derived form takes it, and Event.prototype is the interface §4.10.5.1.17 names ("fire an
           event named input" with no interface given is a plain Event). */
        tv = JS_NewString(ctx, "input");
        CHECK(!JS_IsException(tv), "input: the `input` event type could not be allocated");
        s->ev = event_new_derived(ctx, event_proto(ctx), tv, /*bubbles*/ true, /*cancelable*/ false,
                                  /*composed*/ true, /*trusted*/ true);
        JS_FreeValue(ctx, tv);
        if (JS_IsException(s->ev)) { s->ev = JS_UNDEFINED; return JS_STEP_ABRUPT; }
        STEP_GOTO(s->hdr.stage, IFU_INPUT, &s->fphase, NULL);
        return JS_STEP_YIELD;
    }

    STEP_ARM(IFU_INPUT);
    DCHECK(JS_IsObject(s->ev), "§4.10.5.1.17's task resumed at its `input` fire with no event to dispatch");
    r = event_target_fire_run(ctx, &s->fphase, STEP_CB(s->cb), wrap, s->ev, JS_UNDEFINED, cb_result,
                              NULL, out_cb, out_argc);
    if (r > 0) return r;
    if (r < 0) return JS_STEP_ABRUPT;
    JS_FreeValue(ctx, s->ev);
    /* Step 3's event. `change` does not compose — it stops at the shadow boundary, which is what the standard
       says by initialising only `bubbles`. */
    s->ev = event_new(ctx, "change", /*bubbles*/ true, /*cancelable*/ false);
    if (JS_IsException(s->ev)) { s->ev = JS_UNDEFINED; return JS_STEP_ABRUPT; }
    s->fphase = 0;   /* the request is spent; the next stage's fire asks with its own cursor at rest */
    STEP_GOTO(s->hdr.stage, IFU_CHANGE, &s->fphase, NULL);
    return JS_STEP_YIELD;

    STEP_ARM(IFU_CHANGE);
    DCHECK(JS_IsObject(s->ev), "§4.10.5.1.17's task resumed at its `change` fire with no event to dispatch");
    r = event_target_fire_run(ctx, &s->fphase, STEP_CB(s->cb), wrap, s->ev, JS_UNDEFINED, cb_result,
                              NULL, out_cb, out_argc);
    if (r > 0) return r;
    if (r < 0) return JS_STEP_ABRUPT;
    JS_FreeValue(ctx, s->ev);
    s->ev = JS_UNDEFINED;
    return JS_STEP_DONE;
}

static void js_input_files_visit(JSContext *ctx, void *st, JSStepVisit *v)
{
    InputFilesTask *s = st;
    int k;

    v->val(ctx, &s->ev);
    STEP_CB_FOREACH(s->cb, k) v->val(ctx, &s->cb[k]);
}

static const JSTrampStepDef js_input_files_def = {
    sizeof(InputFilesTask), js_input_files_step, NULL, 0,
    .visit = js_input_files_visit,
    .algorithm = "HTML §4.10.5.1.17 update the file selection",
    .steps = INPUT_FILES_STEPS,
    .host_steps = 1   /* minted only as a queued task's callee */
};

void input_files_update(JSContext *ctx, JSValueConst wrap, JSValueConst files)
{
    JSValueConst argv[2];
    JSValue fn;

    DCHECK(file_list_is(ctx, files),
           "§4.10.5.1.17's update the file selection was given something that is not a FileList — the user's "
           "selection is a list of File objects and file_device_select is what produces one");
    if (!iv_file_control(wrap)) return;
    DCHECK(g_files_task_stepid >= 0,
           "§4.10.5.1.17's task was queued before input_value_declare declared its machine");
    /* THE CALLEE IS MINTED IN THE ENQUEUING REALM: a C function runs in the realm that DEFINED it, and this
       one fires two events at an element of THIS document. */
    fn = JS_NewCFunction2(ctx, NULL, "updateFileSelection", 2, JS_CFUNC_step, g_files_task_stepid);
    CHECK(!JS_IsException(fn), "§4.10.5.1.17's element task callee could not be allocated");
    argv[0] = wrap;
    argv[1] = files;
    JS_EnqueueCallTask(ctx, fn, 2, argv, TASK_SOURCE_USER_INTERACTION);   /* §4.10.5.1.17 */
    JS_FreeValue(ctx, fn);
}

uint32_t input_files_pick(JSContext *ctx, JSValueConst wrap)
{
    lxb_dom_element_t *el = iv_file_control(wrap);
    const char *accept;
    size_t alen = 0;
    JSValue files;
    uint32_t n;

    if (!el) return 0;
    /* §4.10.5.1.17: "If the element is not mutable, the user agent must not allow the user to change the
       element's selection." Asked as §4.10.5.1's own predicate rather than as `disabled` alone: the two answer
       identically for this state (`readonly` does not apply to File Upload, which §4.10.5.3.6 says by listing
       the states it does apply to), and that identity is exactly why the second speller had to go — it is one
       sentence of the standard, and §4.10.5.4's showPicker reads the same one. */
    if (!html_form_input_is_mutable(ctx, wrap)) return 0;
    accept = (const char *)lxb_dom_element_get_attribute(el, (const lxb_char_t *)"accept", 6, &alen);
    files = file_device_select(ctx, accept, alen, iv_has_attr(el, "multiple"));
    n = file_list_length(ctx, files);
    /* THE DEVICE OFFERED NOTHING THIS CONTROL ACCEPTS — the same as a user who was shown a prompt and chose
       nothing. §4.10.5.1.17's update is what happens "when the user does so", so an empty answer leaves the
       list, and the `input`/`change` events, alone. */
    if (n) input_files_update(ctx, wrap, files);
    JS_FreeValue(ctx, files);
    return n;
}

/* ---- §4.10.5.4's `files` member ----------------------------------------------------------------------------- */

/* Web IDL §3.7.6 Attributes' BRAND CHECK, which is this member's own because this file installs it:
   `descriptor.get.call(textarea)` is a TypeError and not the null a non-file input answers with. */
static bool iv_is_input(JSValueConst this_val)
{
    return html_form_input_state(node_of(this_val)) != INPUT_STATE_NONE;
}

static JSValue js_input_get_files(JSContext *ctx, JSValueConst this_val, int magic)
{
    (void)magic;
    if (!iv_is_input(this_val))
        return JS_ThrowTypeError(ctx, "HTMLInputElement's `files` was accessed on something that is not an "
                                      "HTMLInputElement");
    return input_files_get(ctx, this_val);
}

static JSValue js_input_set_files(JSContext *ctx, JSValueConst this_val, JSValueConst val, int magic)
{
    lxb_dom_element_t *el;
    HtmlInputState st;

    (void)magic;
    if (!iv_is_input(this_val))
        return JS_ThrowTypeError(ctx, "HTMLInputElement's `files` was assigned on something that is not an "
                                      "HTMLInputElement");
    st = iv_state_of(this_val, &el);
    /* THE TYPE'S OWN REFUSAL, MADE HERE. `attribute FileList? files` is a NULLABLE INTERFACE type and the
       declaration surface has none — IDL_INTERFACE throws a TypeError for the null that §4.10.5.4's step 1
       requires to silently return, and there is no nullable form of it (the same edge form_data.c's
       constructor states for its `HTMLElement? submitter`). So the conversion is this body's first step,
       written as the two things the type says: null and undefined are the IDL null, and anything that is not a
       FileList is a TypeError before the algorithm's step 1. */
    if (JS_IsNull(val) || JS_IsUndefined(val)) return JS_UNDEFINED;
    if (!file_list_is(ctx, val))
        return JS_ThrowTypeError(ctx, "HTMLInputElement's `files` was assigned something that is not a "
                                      "FileList");
    /* Step 1's other half: "If the IDL attribute does not apply ... then return." */
    if (st != INPUT_STATE_FILE || !el) return JS_UNDEFINED;
    /* Step 2: "Replace the element's selected files with the given value." The GIVEN OBJECT becomes the
       element's list, which is what makes `input.files = fl; input.files === fl` hold — the assignment is
       itself the change that ends the previous object's identity. */
    iv_files_store(ctx, el, val);
    return JS_UNDEFINED;
}

/* ---- §4.10.5.4's `valueAsNumber`, `valueAsDate`, `stepUp()` and `stepDown()` ---------------------------------
 *
 * THE SAME VALUE, INTERPRETED. Each of these four is stated over the element's value and one of §4.10.5.1's
 * per-state conversions — which is why they are here, beside the value they read and write, and why the
 * arithmetic they read it through is core/html/input_number.c and not written a second time in each member.
 *
 * WHAT "SET THE VALUE OF THE ELEMENT" MEANS is §4.10.5.4's value-mode setter above: the element's value, the
 * dirty value flag, and the value sanitization algorithm. So a string these produce that the state's syntax
 * does not accept is emptied by that algorithm on the way in, which is exactly what the standard's own
 * composition does and is why none of them needs a case for a conversion that had no result.
 *
 * AN UNKNOWN VALUE STAYS UNKNOWN THROUGH THEM. `input.value = location.hash` makes the number these convert to
 * unknown external input as well, and the answer is the one document.createElement gives an unknown tag: RUN
 * the real conversion on the source's own EXAMPLE where it carries one, and hand back a value that records
 * which operation produced it. A concrete NaN would decide the page's next branch, and an invented number is a
 * fabricated observation. */

/* A NUMBER OUT OF A VALUE THAT MAY BE UNKNOWN — the EXAMPLE an unknown carries, converted the way the IDL
   boundary would have converted the value itself: ToNumber on a primitive (which runs none of the page's code)
   and then §3.2's integer rule for the `long` the method declares. `dflt` is what a value with no example
   answers, which is the IDL's own default for an absent argument. */
static double iv_number_operand(JSContext *ctx, JSValueConst v, IdlArgType t, double dflt)
{
    JSValue ex = concolic_is(v) ? concolic_example(ctx, v) : JS_DupValue(ctx, v);
    double d = dflt;

    if (JS_IsNumber(ex) || JS_IsString(ex)) {
        JS_ToFloat64(ctx, &d, ex);
        if (t != IDL_UNRESTRICTED_DOUBLE) d = (double)idl_integer_of(t, d);
    }
    JS_FreeValue(ctx, ex);
    return d;
}

/* The conversion, RUN ON THE EXAMPLE the unknown value carries — never predicted from it. `as_date` picks which
   of the two per-state conversions is run, which is also what the result's recorded operation is named for.
   OWNED. */
static JSValue iv_number_of_unknown(JSContext *ctx, HtmlInputState st, JSValueConst value, bool as_date)
{
    JSValue ex = concolic_example(ctx, value), real = JS_UNDEFINED;
    double n;

    if (JS_IsString(ex)) {
        size_t len = 0;
        const char *s = JS_ToCStringLen(ctx, &len, ex);

        CHECK(s != NULL, "input: an unknown value's example could not be read for §4.10.5.4's conversion");
        if (as_date) {
            if (input_number_date_from_string(st, s, len, &n)) real = JS_NewDate(ctx, n);
        } else if (input_number_from_string(st, s, len, &n)) {
            real = JS_NewFloat64(ctx, n);
        }
        JS_FreeCString(ctx, s);
    }
    JS_FreeValue(ctx, ex);
    return concolic_builtin_hook(ctx, value, as_date ? "valueAsDate" : "valueAsNumber", real);
}

static JSValue js_input_get_value_as_number(JSContext *ctx, JSValueConst this_val, int magic)
{
    lxb_dom_element_t *el;
    HtmlInputState st;
    JSValue value;
    double n;
    bool ok;
    size_t len = 0;
    const char *s;

    (void)magic;
    if (!iv_is_input(this_val))
        return JS_ThrowTypeError(ctx, "HTMLInputElement's `valueAsNumber` was accessed on something that is "
                                      "not an HTMLInputElement");
    st = iv_state_of(this_val, &el);
    /* "On getting, if the valueAsNumber attribute DOES NOT APPLY, as defined for the input element's type
       attribute's current state, then return a Not-a-Number (NaN) value." */
    if (!el || !input_number_applies(st)) return JS_NewFloat64(ctx, NAN);
    value = input_value_get(ctx, this_val);
    if (concolic_is(value)) {
        JSValue r = iv_number_of_unknown(ctx, st, value, false);

        JS_FreeValue(ctx, value);
        return r;
    }
    /* "Otherwise, run the algorithm to convert a string to a number defined for that state to the element's
       value; if the algorithm returned a number, then return it, otherwise, return a NaN value." */
    s = JS_ToCStringLen(ctx, &len, value);
    CHECK(s != NULL, "input: a control's value could not be converted for §4.10.5.4's valueAsNumber");
    ok = input_number_from_string(st, s, len, &n);
    JS_FreeCString(ctx, s);
    JS_FreeValue(ctx, value);
    return JS_NewFloat64(ctx, ok ? n : NAN);
}

/* "Set the value of the element to X" — §4.10.5.4's value-mode setter, which is the only writer of a control's
   value in this engine. `s` is CONSUMED, and JS_UNDEFINED is the conversion that had no result: the element's
   value is then the empty string, because a string that is not this state's syntax is what its value
   sanitization algorithm empties. */
static JSValue iv_set_converted(JSContext *ctx, JSValueConst wrap, JSValue s)
{
    JSValue empty, r;

    if (!JS_IsUndefined(s)) {
        r = input_value_set(ctx, wrap, s);
        JS_FreeValue(ctx, s);
        return r;
    }
    empty = JS_NewStringLen(ctx, "", 0);
    CHECK(!JS_IsException(empty), "input: the empty string could not be allocated for a value assignment");
    r = input_value_set(ctx, wrap, empty);
    JS_FreeValue(ctx, empty);
    return r;
}

static JSValue js_input_set_value_as_number(JSContext *ctx, JSValueConst this_val, JSValueConst val, int magic)
{
    lxb_dom_element_t *el;
    HtmlInputState st;
    double d = 0;

    (void)magic;
    if (!iv_is_input(this_val))
        return JS_ThrowTypeError(ctx, "HTMLInputElement's `valueAsNumber` was assigned on something that is "
                                      "not an HTMLInputElement");
    st = iv_state_of(this_val, &el);
    if (!concolic_is(val)) {
        DCHECK(JS_IsNumber(val), "§4.10.5.4's valueAsNumber setter was handed something that is not a number — "
                                 "its IDL type is `unrestricted double` and the declaration converts it, which "
                                 "is also what makes the NaN branch below reachable rather than a type error");
        JS_ToFloat64(ctx, &d, val);
        /* "On setting, if the new value is INFINITE, then throw a TypeError exception." Before the
           does-not-apply check, which is the order the standard's two sentences are in: `text.valueAsNumber =
           Infinity` is a TypeError and not an InvalidStateError. */
        if (isinf(d))
            return JS_ThrowTypeError(ctx, "HTMLInputElement's `valueAsNumber` was assigned an infinite value");
    }
    /* "Otherwise, if the valueAsNumber attribute does not apply ... then throw an InvalidStateError." */
    if (!el || !input_number_applies(st))
        return JS_ThrowDOMException(ctx, "InvalidStateError",
                                    "`valueAsNumber` does not apply to an `input` in this state — the member "
                                    "is defined only for the states that define a conversion between their "
                                    "value and a number");
    if (concolic_is(val)) {
        /* The number is unknown external input, so the string it converts to is too — and it reaches the
           element's value as such, which is what carries the source through to §4.10.22.4's entry list. */
        double e = iv_number_operand(ctx, val, IDL_UNRESTRICTED_DOUBLE, NAN);
        JSValue real = isfinite(e) ? input_number_to_string(ctx, st, e) : JS_UNDEFINED;

        return iv_set_converted(ctx, this_val, concolic_builtin_hook(ctx, val, "valueAsNumber=", real));
    }
    /* "Otherwise, if the new value is a Not-a-Number (NaN) value, then set the value of the element to the
       empty string." */
    if (isnan(d)) return iv_set_converted(ctx, this_val, JS_UNDEFINED);
    /* "Otherwise, run the algorithm to convert a number to a string, as defined for that state, on the new
       value, and set the value of the element to the resulting string." */
    return iv_set_converted(ctx, this_val, input_number_to_string(ctx, st, d));
}

static JSValue js_input_get_value_as_date(JSContext *ctx, JSValueConst this_val, int magic)
{
    lxb_dom_element_t *el;
    HtmlInputState st;
    JSValue value;
    double t;
    bool ok;
    size_t len = 0;
    const char *s;

    (void)magic;
    if (!iv_is_input(this_val))
        return JS_ThrowTypeError(ctx, "HTMLInputElement's `valueAsDate` was accessed on something that is not "
                                      "an HTMLInputElement");
    st = iv_state_of(this_val, &el);
    /* "On getting, if the valueAsDate attribute does not apply ... then return null." */
    if (!el || !input_number_date_applies(st)) return JS_NULL;
    value = input_value_get(ctx, this_val);
    if (concolic_is(value)) {
        JSValue r = iv_number_of_unknown(ctx, st, value, true);

        JS_FreeValue(ctx, value);
        return r;
    }
    s = JS_ToCStringLen(ctx, &len, value);
    CHECK(s != NULL, "input: a control's value could not be converted for §4.10.5.4's valueAsDate");
    ok = input_number_date_from_string(st, s, len, &t);
    JS_FreeCString(ctx, s);
    JS_FreeValue(ctx, value);
    /* "Otherwise, run the algorithm to convert a string to a Date object defined for that state to the
       element's value; if the algorithm returned a Date object, then return it, otherwise, return null."
       THE Date IS THE REALM'S OWN — JS_NewDate builds it from this context's %Date.prototype% and sets its
       [[DateValue]], which is what "return a new Date object representing midnight UTC" is. It is not
       `new Date(t)`: that would run the Date CONSTRUCTOR, which this engine makes a step machine precisely so
       that no C entry constructs one, and the spec's own words name the object and not the constructor. */
    return ok ? JS_NewDate(ctx, t) : JS_NULL;
}

static JSValue js_input_set_value_as_date(JSContext *ctx, JSValueConst this_val, JSValueConst val, int magic)
{
    lxb_dom_element_t *el;
    HtmlInputState st;
    bool null_value = JS_IsNull(val) || JS_IsUndefined(val);

    (void)magic;
    if (!iv_is_input(this_val))
        return JS_ThrowTypeError(ctx, "HTMLInputElement's `valueAsDate` was assigned on something that is not "
                                      "an HTMLInputElement");
    st = iv_state_of(this_val, &el);
    /* THE TYPE'S OWN REFUSAL, MADE HERE, exactly as `files` states it: `attribute object? valueAsDate` is a
       NULLABLE OBJECT type and the declaration surface has none, so the conversion is this body's first step —
       null and undefined are the IDL null, and a PRIMITIVE is a TypeError from the TYPE, thrown before the
       algorithm's step 1. The order is observable: `text.valueAsDate = "x"` is that TypeError and not the
       InvalidStateError the same assignment of a Date would answer. */
    if (!null_value && !JS_IsObject(val))
        return JS_ThrowTypeError(ctx, "HTMLInputElement's `valueAsDate` was assigned a value that is not an "
                                      "object");
    /* Step 1: "if the valueAsDate attribute does not apply ... then throw an InvalidStateError." */
    if (!el || !input_number_date_applies(st))
        return JS_ThrowDOMException(ctx, "InvalidStateError",
                                    "`valueAsDate` does not apply to an `input` in this state — the member is "
                                    "defined only for the states that convert their value to a Date");
    /* "otherwise, if the new value is not null and not a Date object throw a TypeError exception." UNKNOWN
       EXTERNAL INPUT LANDS HERE and is refused like any other non-Date: a concolic is an object carrying a
       string source, never a platform Date, and a TypeError for it is the same answer a browser gives that
       object — it de-taints nothing, because the assignment did not happen in either world. */
    if (!null_value && (JS_IsConcolic(val) || !JS_IsDate(val)))
        return JS_ThrowTypeError(ctx, "HTMLInputElement's `valueAsDate` was assigned an object that is not a "
                                      "Date");
    /* "otherwise, if the new value is null or a Date object representing the NAN TIME VALUE, then set the
       value of the element to the empty string" — the object's own [[DateValue]], never its `getTime`, which
       is the page's to replace. */
    if (null_value || isnan(JS_GetDateValue(val))) return iv_set_converted(ctx, this_val, JS_UNDEFINED);
    /* "otherwise, run the algorithm to convert a Date object to a string, as defined for that state, on the
       new value, and set the value of the element to the resulting string." */
    return iv_set_converted(ctx, this_val, input_number_date_to_string(ctx, st, JS_GetDateValue(val)));
}

/* The double nearest the decimal number `v` stands for, where `v` was computed from the decimal numbers `a` and `b`: a sum of
   tenths is a tenth, as Blink's Decimal has it (0.2 and a step of 0.1 are 0.3 and not 0.30000000000000004). */
static double iv_decimal_sum(double v, double a, double b)
{
    char text[64];
    int places;

    for (places = 0; places <= 17; places++) {
        double pa, pb;

        snprintf(text, sizeof text, "%.*f", places, a);
        pa = strtod(text, NULL);
        snprintf(text, sizeof text, "%.*f", places, b);
        pb = strtod(text, NULL);
        if (pa == a && pb == b) break;
    }
    if (places > 17 || fabs(v) >= 1e15) return v;
    snprintf(text, sizeof text, "%.*f", places, v);
    return strtod(text, NULL);
}

/* §4.10.5.4's stepUp(n) and stepDown(n) STEPS 5 THROUGH 11 — the half of the algorithm that is arithmetic over
 * a starting value, split out so the unknown-value path can run the very same steps over the example rather
 * than a second implementation of them.
 *
 * `up` is which method was invoked; `have_value` is whether step 5's conversion produced a number. Answers the
 * string step 11 sets the element's value to, or JS_UNDEFINED where the algorithm RETURNS without changing
 * anything — which steps 3, 4 and 10 all do and which is why this is not a bool plus an out-parameter. */
static JSValue iv_step_apply(JSContext *ctx, HtmlInputState st, const InputStepRange *r,
                             double value, bool have_value, double n, bool up)
{
    double before;

    DCHECK(r->has_step, "§4.10.5.4's step algorithm ran with no allowed value step — step 2 throws an "
                        "InvalidStateError for that and this is reached only past it");
    /* Step 5: "If applying the algorithm to convert a string to a number to the string given by the element's
       value does not result in an error, then let value be the result of that algorithm. Otherwise, let value
       be ZERO." — which is why stepUp() on an empty number control lands on the step and not on nothing. */
    if (!have_value) value = 0;
    before = value;                                                            /* step 6 */
    if (input_step_mismatch(value, r)) {
        /* Step 7's FIRST branch: "set value to the NEAREST value that, when subtracted from the step base, is
           an integral multiple of the allowed value step, and that is LESS THAN value if the method invoked
           was the stepDown() method, and MORE THAN value otherwise." The ARGUMENT IS NOT USED HERE — an
           unaligned value snaps by one step's worth however large n is, which is the standard's own wording
           and the half of this algorithm a summary loses. */
        value = up ? input_step_align_up(value, r) : input_step_align_down(value, r);
        DCHECK(up ? value > before : value < before,
               "§4.10.5.4's step 7 snapped an unaligned value to the wrong side of it — the value is a step "
               "mismatch, so the aligned value on each side is strictly beyond it");
    } else {
        /* Step 7's SECOND branch: delta is the allowed value step multiplied by n, negated for stepDown. */
        double delta = r->step * n;

        value += up ? delta : -delta;
    }
    /* Step 8: "If the element has a minimum, and value is less than that minimum, then set value to the
       SMALLEST value that ... is an integral multiple of the allowed value step, and that is more than or
       equal to that minimum." */
    if (r->has_min && value < r->min) value = input_step_align_up(r->min, r);
    /* Step 9: the same for the maximum, with the LARGEST aligned value not greater than it. */
    if (r->has_max && value > r->max) value = input_step_align_down(r->max, r);
    /* Step 10: "If either the method invoked was the stepDown() method and value is GREATER THAN
       valueBeforeStepping, or the method invoked was the stepUp() method and value is LESS THAN
       valueBeforeStepping, then return."
       THIS IS THE STEP THE SPEC WROTE ITS OWN COUNTEREXAMPLE FOR: `<input type=number value=1 max=0>`. Step 7
       carries 1 to 2, step 9 clamps it back to 0 — below where it started — and without this step stepUp()
       would have moved the value DOWN. */
    if (up ? value < before : value > before) return JS_UNDEFINED;
    DCHECK(!input_step_mismatch(value, r),
           "§4.10.5.4's step algorithm produced a value that is a step mismatch — every branch above lands on "
           "an integral multiple of the allowed value step above the step base");
    DCHECK(!r->has_min || value >= r->min - r->step / 16777216.0,
           "§4.10.5.4's step algorithm produced a value below the element's minimum — step 8 puts it at or "
           "above one, and the only thing that moves it afterwards is step 9's clamp to the maximum, which "
           "step 4 has already established there is an aligned value below");
    DCHECK(!r->has_max || value <= r->max + r->step / 16777216.0,
           "§4.10.5.4's step algorithm produced a value above the element's maximum — step 9 is the last thing "
           "that touches it and it clamps to the largest aligned value not greater than that maximum");
    /* Step 11: "Let value as string be the result of running the algorithm to convert a number to a string, as
       defined for the input element's type attribute's current state, on value." */
    return input_number_to_string(ctx, st, iv_decimal_sum(value, r->step, before));
}

bool input_value_spin(JSContext *ctx, JSValueConst wrap, bool up, JSValue *text, bool *asks)
{
    lxb_dom_element_t *el;
    HtmlInputState st = iv_state_of(wrap, &el);
    InputStepRange r;
    JSValue value, example, s;
    double x = 0, next;
    bool have = false;

    DCHECK(st == INPUT_STATE_NUMBER, "an arrow key steps a number field only");
    input_step_range_of(el, st, &r);
    value = input_value_current(ctx, el);
    example = concolic_is(value) ? concolic_example(ctx, value) : JS_DupValue(ctx, value);
    if (JS_IsString(example)) {
        size_t len = 0;
        const char *cs = JS_ToCStringLen(ctx, &len, example);

        CHECK(cs != NULL, "input: a number field's value could not be read for a step");
        have = input_number_from_string(st, cs, len, &x);
        JS_FreeCString(ctx, cs);
    }
    JS_FreeValue(ctx, example);
    next = r.has_step ? r.step : 1;   /* `step=any` steps by the default step */
    if (!up) next = -next;
    if (!have) {
        x = 0;
        if (r.has_min && x < r.min - next) x = r.min - next;
        if (r.has_max && x > r.max - next) x = r.max - next;
    }
    *asks = true;
    s = JS_UNDEFINED;
    if (up ? r.has_min && x < r.min : r.has_max && x > r.max) {
        *asks = false;
        s = input_number_to_string(ctx, st, up ? r.min : r.max);
    } else if (!(up ? r.has_max && x >= r.max : r.has_min && x <= r.min)) {
        if (!r.has_step) {
            double to = x + next;

            if (r.has_max && to > r.max) to = r.max;
            if (r.has_min && to < r.min) to = r.min;
            s = input_number_to_string(ctx, st, iv_decimal_sum(to, 1, x));
        } else if (!(r.has_min && r.has_max && input_step_align_up(r.min, &r) > r.max)) {
            s = iv_step_apply(ctx, st, &r, x, true, 1, up);
        }
    }
    if (!JS_IsUndefined(s) && concolic_is(value)) {
        JSValue derived = concolic_new_derived(ctx, up ? "a number field's step up" : "a number field's step down",
                                               (JSValueConst[]){ value }, 1, s);

        s = derived;
    }
    JS_FreeValue(ctx, value);
    *text = s;
    return !JS_IsUndefined(s);
}

enum { IV_STEP_DOWN = 0, IV_STEP_UP = 1 };

static JSValue js_input_step(JSContext *ctx, JSValueConst this_val, int argc, JSValueConst *argv, int magic)
{
    lxb_dom_element_t *el;
    HtmlInputState st;
    InputStepRange r;
    JSValue value, s;
    bool up = magic == IV_STEP_UP, have_value = false;
    double x = 0, n = 1;

    DCHECK(magic == IV_STEP_UP || magic == IV_STEP_DOWN,
           "§4.10.5.4's step methods were installed with a magic that is neither of the two they have");
    if (!iv_is_input(this_val))
        return JS_ThrowTypeError(ctx, "HTMLInputElement's `stepUp`/`stepDown` was called on something that is "
                                      "not an HTMLInputElement");
    st = iv_state_of(this_val, &el);
    /* Step 1: "If the stepDown() and stepUp() methods do not apply, as defined for the input element's type
       attribute's current state, then throw an InvalidStateError." They apply exactly where the state defines
       a conversion between its value and a number, which is what makes that one predicate. */
    if (!el || !input_number_applies(st))
        return JS_ThrowDOMException(ctx, "InvalidStateError",
                                    "`stepUp()`/`stepDown()` do not apply to an `input` in this state");
    input_step_range_of(el, st, &r);
    /* Step 2: "If the element has NO ALLOWED VALUE STEP, then throw an InvalidStateError." Which is what
       `step=any` means, and the reason it is a throw rather than a no-op: there is no granularity to step by. */
    if (!r.has_step)
        return JS_ThrowDOMException(ctx, "InvalidStateError",
                                    "`stepUp()`/`stepDown()` were called on an `input` whose `step` attribute "
                                    "is `any`, which gives the element no allowed value step");
    /* Step 3: "If the element has a minimum and a maximum and the minimum is GREATER THAN the maximum, then
       return." Stated over the minimum and the maximum themselves, so a REVERSED RANGE — a time control whose
       range spans midnight — returns here too: there is no direction to step in when the allowed values are
       the two ends of a period rather than an interval. */
    if (r.has_min && r.has_max && r.min > r.max) return JS_UNDEFINED;
    /* Step 4: "If the element has a minimum and a maximum and there is no value greater than or equal to the
       element's minimum and less than or equal to the element's maximum that, when subtracted from the step
       base, is an integral multiple of the allowed value step, then return." The smallest aligned value not
       below the minimum is the only candidate, so this is one comparison. */
    if (r.has_min && r.has_max && input_step_align_up(r.min, &r) > r.max) return JS_UNDEFINED;
    /* THE ARGUMENT: `optional long n = 1`, so an absent one and an explicit `undefined` are both the IDL's
       DEFAULT and not a conversion of undefined. Unknown external input carries its own example through the
       same §3.2 integer rule the declaration would have applied to it; with no example the algorithm runs on
       the default and the result below records that it is unknown rather than reporting the number it got. */
    if (argc >= 1 && !JS_IsUndefined(argv[0])) {
        DCHECK(JS_IsNumber(argv[0]) || concolic_is(argv[0]),
               "§4.10.5.4's step methods were handed an argument that is neither a number nor unknown external "
               "input — their IDL type is `long` and the declaration converts everything else");
        n = iv_number_operand(ctx, argv[0], IDL_LONG, 1);
    }
    value = input_value_get(ctx, this_val);
    {
        /* Step 5's conversion, over the element's value — or over the EXAMPLE an unknown value carries, so the
           arithmetic below is the real algorithm on a real number in both worlds. A value with no example
           leaves step 5's "otherwise, let value be zero" standing, which is what it already answers for a
           control whose value is not this state's syntax. */
        JSValue text = concolic_is(value) ? concolic_example(ctx, value) : JS_DupValue(ctx, value);

        if (JS_IsString(text)) {
            size_t len = 0;
            const char *cs = JS_ToCStringLen(ctx, &len, text);

            CHECK(cs != NULL, "input: a control's value could not be read for §4.10.5.4's stepUp/stepDown");
            have_value = input_number_from_string(st, cs, len, &x);
            JS_FreeCString(ctx, cs);
        }
        JS_FreeValue(ctx, text);
    }
    s = iv_step_apply(ctx, st, &r, x, have_value, n, up);
    if (concolic_is(value) || (argc >= 1 && concolic_is(argv[0]))) {
        /* ONE OF THE INPUTS WAS UNKNOWN, so where the value lands is unknown — including whether it moved at
           all, since steps 3, 4 and 10 all decide on the value. The element's value becomes that unknown,
           carrying whatever the real algorithm produced from the example as its own example, which is what
           keeps the source reaching §4.10.22.4's entry list through a stepped control. */
        /* The result reads the state's conversions, its range and step, the value and `n`, so each is an
           operand, the concrete ones by value: two controls stepping one unknown are two values. */
        char dom[160];
        JSValueConst ops[3];
        JSValue unknown;

        snprintf(dom, sizeof dom, "%s min %s%.17g max %s%.17g step %s%.17g base %.17g",
                 enumerated_attribute_canonical_keyword(HTML_INPUT_TYPE_ATTRIBUTE.keywords, (int)st),
                 r.has_min ? "" : "none ", r.min, r.has_max ? "" : "none ", r.max, r.has_step ? "" : "none ",
                 r.step, r.base);
        ops[0] = JS_NewString(ctx, dom);
        CHECK(!JS_IsException(ops[0]), "input: OOM spelling a control's step domain as a derivation operand");
        ops[1] = value;
        ops[2] = argc >= 1 && concolic_is(argv[0]) ? argv[0] : JS_NewFloat64(ctx, n);
        unknown = concolic_new_derived(ctx, up ? "HTML §4.10.5.4 stepUp(n)" : "HTML §4.10.5.4 stepDown(n)", ops, 3,
                                       s);
        JS_FreeValue(ctx, (JSValue)ops[0]);

        JS_FreeValue(ctx, value);
        return iv_set_converted(ctx, this_val, unknown);
    }
    JS_FreeValue(ctx, value);
    /* Steps 3, 4 and 10's "return" — and step 11 having no string to write. A value the algorithm declined to
       move is LEFT ALONE, which is what returning from the middle of it means. */
    if (JS_IsUndefined(s)) return JS_UNDEFINED;
    return iv_set_converted(ctx, this_val, s);
}

/* §4.10.5.4's four members, declared once per AGENT beside `files` — see input_value_declare. */
static int g_id_value_as_number = -1;
static int g_id_value_as_date = -1;
static int g_id_step_up = -1;
static int g_id_step_down = -1;

void input_value_declare(JSContext *ctx)
{
    static const IdlArgType ONE_LONG[1] = { IDL_LONG };

    DCHECK(g_id_files_set < 0, "input_value_declare ran twice — its member is declared once per AGENT, and a "
                               "second declaration would mint the setter per realm");
    g_id_files_set = idl_setter_id(ctx, IDL_ANY, false, js_input_set_files, 0);
    /* `attribute unrestricted double valueAsNumber` — UNRESTRICTED, which is what makes the setter's NaN
       branch reachable at all: a plain `double` rejects NaN and the infinities at the boundary, and the
       algorithm's own "if the new value is infinite, then throw a TypeError" and "if the new value is a NaN
       value, then set the value of the element to the empty string" would both be dead. */
    g_id_value_as_number = idl_setter_id(ctx, IDL_UNRESTRICTED_DOUBLE, false, js_input_set_value_as_number, 0);
    /* `attribute object? valueAsDate` — passed through unconverted, because the declaration surface has no
       nullable-object type and the algorithm states the whole conversion itself (see the setter). */
    g_id_value_as_date = idl_setter_id(ctx, IDL_ANY, false, js_input_set_value_as_date, 0);
    /* `undefined stepUp(optional long n = 1)` and its twin. The argument is OPTIONAL FROM POSITION 0, so an
       absent one and an explicit `undefined` both leave the body to apply the IDL's default of 1. */
    g_id_step_up = idl_method_id(ctx, ONE_LONG, 1, js_input_step, IV_STEP_UP);
    idl_optional_from(0);
    g_id_step_down = idl_method_id(ctx, ONE_LONG, 1, js_input_step, IV_STEP_DOWN);
    idl_optional_from(0);
    /* §4.10.5.1.17's ELEMENT TASK, declared where every other declaration of this component is. A step def is
       registered against the RUNTIME — there is one machine and every realm's task carries the same id. */
    g_files_task_stepid = JS_RegisterStepDef(JS_GetRuntime(ctx), &js_input_files_def);
    DCHECK(g_files_task_stepid >= 0,
           "§4.10.5.1.17's element task machine could not be declared against this runtime");
}

void input_value_install(JSContext *ctx, JSValueConst input_proto)
{
    DCHECK(g_id_files_set >= 0, "§4.10.5.4's `files` was installed before input_value_declare declared it");
    DCHECK(g_id_value_as_number >= 0 && g_id_value_as_date >= 0 && g_id_step_up >= 0 && g_id_step_down >= 0,
           "§4.10.5.4's value-as members were installed before input_value_declare declared them");
    DCHECK(JS_IsObject(input_proto), "`files` was installed with no HTMLInputElement.prototype");
    idl_install_accessor(ctx, input_proto, "files", js_input_get_files, 0, g_id_files_set);
    idl_install_accessor(ctx, input_proto, "valueAsNumber", js_input_get_value_as_number, 0,
                         g_id_value_as_number);
    idl_install_accessor(ctx, input_proto, "valueAsDate", js_input_get_value_as_date, 0, g_id_value_as_date);
    idl_install_method(ctx, input_proto, "stepUp", g_id_step_up);
    idl_install_method(ctx, input_proto, "stepDown", g_id_step_down);
}

void input_value_free(void)
{
    g_files_task_stepid = -1;
    g_id_files_set = -1;
    g_id_value_as_number = -1;
    g_id_value_as_date = -1;
    g_id_step_up = -1;
    g_id_step_down = -1;
    concolic_undeclare_sources(IV_COMPONENT);
}
