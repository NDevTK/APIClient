/* FORMS — HTML §4.10.
 *
 * WHY THIS IS THE SURFACE THIS ENGINE EXISTS FOR. A form submission is a REQUEST: a method, an action URL and a
 * set of named values, every one of which the page's own code decides. This project's rules name it directly —
 * forms are learned by EXECUTION, through `.submit()`, not by reading attributes off the tree — because the
 * values a bundle puts into its fields before submitting ARE the example values an endpoint record wants, and
 * because a form built and submitted by code has no markup to read at all.
 *
 * IT IS NEVER FIRED. A submission mutates server state by construction, and this engine's rule for such a
 * request is that it is DERIVED from the forced-exec path and never sent. So submit() ends at endpoint_record.
 *
 * THE VALUE IS NOT THE ATTRIBUTE, which is the thing a naive implementation gets wrong. HTML keeps a control's
 * `value` MODE STATE apart from its `value` content attribute on purpose: the attribute is the DEFAULT (what
 * `defaultValue` reflects), and assigning changes only the state, which is why a form reset restores the
 * attribute. So the state lives in the element's internal-slot record (node_internal_slot) —
 * and two things follow for free. It TIME-TRAVELS, so `input.value = x` in one forked arm is invisible to its
 * sibling. And because that slot holds a JSValue rather than bytes, a CONCOLIC assigned to it survives into the
 * submission: `input.value = location.hash` then submit() is an endpoint carrying an attacker source, which is
 * the finding rather than a footnote. */
#include <string.h>
#include <stdlib.h>

#include <lexbor/dom/dom.h>

#include "check.h"
#include "quickjs.h"
#include "quickjs-step.h"
#include "core/idl_args.h"
#include "core/infra_strings.h"
#include "core/dom/attr_list.h"
#include "core/dom/collections.h"
#include "core/dom/document.h"
#include "core/frame/sandboxing.h"
#include "core/dom/node.h"
#include "core/dom/element.h"   /* the attribute WRITE the two `[ReflectSetter]` setters below make */
#include "core/dom/text_content.h"   /* §4.10.11's "its child text content", which is DOM §4.11's */
#include "core/encoding/encoding.h"
#include "core/events/event.h"
#include "core/events/event_target.h"
#include "core/frame/navigable.h"
#include "core/frame/window_features.h"
#include "core/frame/window_proxy.h"
#include "core/html/close_watcher.h"
#include "core/html/constraint_validation.h"
#include "core/html/custom_elements.h"
#include "core/html/form_data.h"
#include "core/html/form_data_event.h"
#include "core/html/form_entry_list.h"
#include "core/html/html_base_element.h"   /* §4.2.3's get an element's target, which step 18 runs */
#include "core/html/html_dialog.h"
#include "core/html/html_form.h"
#include "core/html/html_form_named.h"
#include "core/html/hyperlink.h"   /* §4.6.5's get an element's noopener, which step 21 runs */
#include "core/html/html_option.h"   /* §4.10.10's SELECTEDNESS, which §4.10.7's algorithm below is the writer of */
#include "core/html/input_picker.h"
#include "core/html/input_value.h"
#include "core/html/submit_event.h"
#include "core/html/text_control_selection.h"
#include "core/html/user_activation.h"
#include "core/url/url.h"
#include "solver/concolic.h"
#include "solver/dom_cow.h"
#include "solver/endpoint.h"
#include "solver/engine.h"     /* the ONE composition of what a request this running code builds is evidence of */
#include "solver/solve.h"
#include <lexbor/core/base.h>   /* lexbor_realloc: the allocator the engine gives its refusal edge */

static lxb_dom_element_t *form_elem_of(JSValueConst v)
{
    lxb_dom_node_t *n = node_of(v);
    return (n && n->type == LXB_DOM_NODE_TYPE_ELEMENT) ? lxb_dom_interface_element(n) : NULL;
}

/* IS THIS AN HTML <name> — and the NAMESPACE IS HALF OF THAT QUESTION, which is what this asks that it did
   not. HTML §2.1.3 "XML compatibility" says so in the words that define the term every §4.10 algorithm is
   written in: "The term element type is used to refer to the set of elements that have a given local name and
   namespace", and of the worked example, that "they have the local name "button" and (implicitly as defined
   above) the HTML namespace". The same section makes it the standing default rather than a per-element note:
   "Except where otherwise stated, all elements defined or mentioned in this specification are in the HTML
   namespace".
   THE LOCAL NAME ALONE IS NOT A NARROWER ANSWER, IT IS A DIFFERENT ELEMENT TYPE. An `option` in the SVG
   namespace joined §4.10.7's list of options, and a foreign `select` inside a form reached §4.10.22.4's entry
   list — so an element no page meant as a control contributed a NAME AND A VALUE to a submitted request, which
   is a wrong REQUEST rather than a cosmetic divergence, and this engine's whole output is requests.
   NOTHING DOWNSTREAM COULD REFUSE IT: §4.10.7's selectedness algorithm guards its operand with a DCHECK that
   asks through this same predicate, so the assert and its caller agreed by construction and the shortfall was
   silent at every site at once.
   ASKED HERE AND NOT AT THE ~30 CALL SITES, because a call site is exactly where the test goes missing — five
   below had hand-written the conjunct and the rest had not, and the five are now the passthroughs this leaves.
   THE ONE §4.10 ALGORITHM THAT NAMES A FOREIGN ELEMENT does not come through here; see the predicate directly
   below, and do not fold it back in.
   RETIREMENT: this record goes when this routes to lexbor's own `lxb_html_node_is` (local name + LXB_NS_HTML,
   over a tag id), which cannot be rewritten into a namespace-blind test the way this body could. */
static bool tag_is(lxb_dom_node_t *n, const char *name)
{
    size_t len = 0;
    const lxb_char_t *t;

    if (!n || n->type != LXB_DOM_NODE_TYPE_ELEMENT || n->ns != LXB_NS_HTML) return false;
    t = lxb_dom_element_local_name(lxb_dom_interface_element(n), &len);
    return t && len == strlen(name) && memcmp(t, name, len) == 0;
}

/* THE ONE ELEMENT TEST IN §4.10 THAT CROSSES A NAMESPACE, and it crosses exactly one. HTML §4.10.10 "The
   option element"'s collect option text: "If descendant is a script or SVG script element, then continue
   skipping all descendants of descendant." That names TWO element types, so tag_is cannot answer it — and
   neither can a local-name-only test, which additionally skips a MathML element named `script` that the step
   does not name.
   IT IS WRITTEN OUT BECAUSE IT IS THE EXCEPTION THAT MAKES tag_is's NAMESPACE TEST SAFE. Fold this back into
   tag_is and an SVG script stops being skipped, so its SOURCE TEXT becomes part of an option's value and is
   submitted as a form entry — the same wrong-request failure, arrived at from the other side.
   Measured against the standard rather than assumed: over the four pages §4.10 spans (forms, input,
   form-elements, form-control-infrastructure) the strings "SVG" and "MathML" occur exactly ONCE, here. */
static bool tag_is_script_or_svg_script(const lxb_dom_node_t *n)
{
    size_t len = 0;
    const lxb_char_t *t;

    if (!n || n->type != LXB_DOM_NODE_TYPE_ELEMENT) return false;
    if (n->ns != LXB_NS_HTML && n->ns != LXB_NS_SVG) return false;
    t = lxb_dom_element_local_name(lxb_dom_interface_element((lxb_dom_node_t *)n), &len);
    return t && len == 6 && memcmp(t, "script", 6) == 0;
}

static const char *attr_of(lxb_dom_element_t *el, const char *name, size_t *plen)
{
    return (const char *)lxb_dom_element_get_attribute(el, (const lxb_char_t *)name, strlen(name), plen);
}

/* IS THE ATTRIBUTE PRESENT — asked of §4.9's attribute LIST, which is where presence is stated: a parsed
   `<x disabled>` and `setAttribute('disabled','')` are the same attribute. */
static bool has_attr(lxb_dom_element_t *el, const char *name)
{
    return dom_attr_get_ns(el, NULL, name) != NULL;
}

/* An ASCII CASE-INSENSITIVE match against a lower-case literal — which is what an ENUMERATED attribute's
   keywords are compared with (§2.3.3 Keywords and enumerated attributes), and what §4.10.22.4 step 5.9 says
   of `_charset_`. Written here rather than reached for as `strncasecmp` because that one is the C LOCALE's,
   and a Turkish locale folds `I` to `ı`: an attribute keyword is ASCII by definition and must not depend on
   where the process is running. */
static bool ascii_ci_is(const char *a, size_t alen, const char *lower)
{
    size_t i, n = strlen(lower);

    if (!a || alen != n) return false;
    for (i = 0; i < n; i++) {
        char c = a[i];
        if (c >= 'A' && c <= 'Z') c = (char)(c - 'A' + 'a');
        if (c != lower[i]) return false;
    }
    return true;
}

/* ---- §4.10.2's CATEGORIES ------------------------------------------------------------------------------------
 *
 * The lists are the standard's, stated once. Every one of them includes FORM-ASSOCIATED CUSTOM ELEMENTS, which
 * is why each takes the WRAPPER: only a custom element's definition can say it is form-associated, and the tag
 * cannot. */

/* §4.10.5.1's STATES OF THE `type` ATTRIBUTE, resolved once against the keyword table §4.10.5.1 is a section
   per. The keywords are ASCII case-insensitive like every enumerated attribute's (§2.3.3 Keywords and
   enumerated attributes), and a missing or unrecognised one is the TEXT state — both defaults
   §4.10.5.1.2 declares. */
static const EnumeratedKeyword INPUT_TYPE_KEYWORDS[] = {
    { "hidden", INPUT_STATE_HIDDEN },   { "text", INPUT_STATE_TEXT },
    { "search", INPUT_STATE_SEARCH },   { "tel", INPUT_STATE_TEL },
    { "url", INPUT_STATE_URL },         { "email", INPUT_STATE_EMAIL },
    { "password", INPUT_STATE_PASSWORD }, { "date", INPUT_STATE_DATE },
    { "month", INPUT_STATE_MONTH },     { "week", INPUT_STATE_WEEK },
    { "time", INPUT_STATE_TIME },       { "datetime-local", INPUT_STATE_DATETIME_LOCAL },
    { "number", INPUT_STATE_NUMBER },   { "range", INPUT_STATE_RANGE },
    { "color", INPUT_STATE_COLOR },     { "checkbox", INPUT_STATE_CHECKBOX },
    { "radio", INPUT_STATE_RADIO },     { "file", INPUT_STATE_FILE },
    { "submit", INPUT_STATE_SUBMIT },   { "image", INPUT_STATE_IMAGE },
    { "reset", INPUT_STATE_RESET },     { "button", INPUT_STATE_BUTTON },
    { NULL, 0 }
};

/* §4.10.5 The input element states the defaults, not §4.10.5.1 States of the type attribute, which is the
   keyword table: "The attribute's missing value default and invalid value default are both the Text state."
   INPUT_STATE_NONE is not one of those states and no keyword names it — it is this engine's answer to a
   question the section never asks, whether the element is an `input` at all, which is why it is the reader's
   return below and not a member of this definition. */
const EnumeratedAttribute HTML_INPUT_TYPE_ATTRIBUTE = {
    INPUT_TYPE_KEYWORDS, INPUT_STATE_TEXT, INPUT_STATE_TEXT, INPUT_STATE_TEXT
};

/* §4.10.3's `autocomplete` on a `form`: "The attribute's missing value default and invalid value default are
   both the On state." Its states are ITS OWN and not §4.10.5.1's, so they are declared here rather than added
   to the enum above, which is a list of `type` states. */
enum { FORM_AUTOCOMPLETE_ON = 0, FORM_AUTOCOMPLETE_OFF };
static const EnumeratedKeyword FORM_AUTOCOMPLETE_KEYWORDS[] = {
    { "on",  FORM_AUTOCOMPLETE_ON },
    { "off", FORM_AUTOCOMPLETE_OFF },
    { NULL,  0 }
};
const EnumeratedAttribute HTML_FORM_AUTOCOMPLETE_ATTRIBUTE = {
    FORM_AUTOCOMPLETE_KEYWORDS, FORM_AUTOCOMPLETE_ON, FORM_AUTOCOMPLETE_ON, FORM_AUTOCOMPLETE_ON
};

HtmlInputState html_form_input_state(const lxb_dom_node_t *n)
{
    if (!tag_is((lxb_dom_node_t *)n, "input")) return INPUT_STATE_NONE;
    return (HtmlInputState)enumerated_attribute_state(lxb_dom_interface_element((lxb_dom_node_t *)n), "type",
                                                      HTML_INPUT_TYPE_ATTRIBUTE.keywords,
                                                      HTML_INPUT_TYPE_ATTRIBUTE.missing,
                                                      HTML_INPUT_TYPE_ATTRIBUTE.empty,
                                                      HTML_INPUT_TYPE_ATTRIBUTE.invalid);
}

bool html_form_is_submittable(JSContext *ctx, JSValueConst wrap)
{
    lxb_dom_node_t *n = node_of(wrap);

    if (!n || n->type != LXB_DOM_NODE_TYPE_ELEMENT) return false;
    return tag_is(n, "button") || tag_is(n, "input") || tag_is(n, "select") || tag_is(n, "textarea") ||
           custom_elements_is_form_associated(ctx, wrap);
}

/* §4.10.2's LISTED elements — `form.elements`' filter, and the wider list submittable is a subset of. */
static bool form_is_listed(JSContext *ctx, JSValueConst wrap)
{
    lxb_dom_node_t *n = node_of(wrap);

    if (!n || n->type != LXB_DOM_NODE_TYPE_ELEMENT) return false;
    return tag_is(n, "button") || tag_is(n, "fieldset") || tag_is(n, "input") || tag_is(n, "object") ||
           tag_is(n, "output") || tag_is(n, "select") || tag_is(n, "textarea") ||
           custom_elements_is_form_associated(ctx, wrap);
}

bool html_form_is_button(JSContext *ctx, JSValueConst wrap)
{
    lxb_dom_node_t *n = node_of(wrap);
    HtmlInputState st;

    (void)ctx;
    if (!n || n->type != LXB_DOM_NODE_TYPE_ELEMENT) return false;
    if (tag_is(n, "button")) return true;   /* §4.10.6: "The element is a button." */
    st = html_form_input_state(n);
    /* §4.10.5.1.18/.19/.20/.21 each end "The element is a button"; no other input state does. */
    return st == INPUT_STATE_SUBMIT || st == INPUT_STATE_IMAGE ||
           st == INPUT_STATE_RESET  || st == INPUT_STATE_BUTTON;
}

/* §4.10.6 The button element's `type` AS §2.3.3 DEFINES IT. The section says "It is an enumerated attribute
   with the following keywords and states" and then gives a TABLE, which is why the three rows below are set
   out rather than quoted — submit maps to Submit Button, reset to Reset Button, button to Button — and then
   states in its own words: "The attribute's missing value default and invalid value default are both the Auto
   state."
   THE AUTO STATE HAS NO KEYWORD, which is why it is an enum value the table below never names rather than
   core/html/enumerated_attribute.h's no-state sentinel: Auto IS one of the attribute's four states — the one
   two of the three special positions point at — and §2.6.1's "in a state ... with no associated keyword value"
   is a real branch of the getter rather than an error. `empty` is `invalid` because §4.10.6 declares no empty
   value default, which enumerated_attribute.h states is exactly what §2.3.3's step 3 reduces to.
   IT IS SHARED RATHER THAN RESTATED. The predicate below used to spell the keyword list a second time, as three
   `ascii_ci_is` comparisons — the bare-strcasecmp shape core/html/enumerated_attribute.c's own header names —
   and §4.10.6's `type` getter needs the CANONICAL KEYWORD of the state, which a comparison chain cannot hand
   back. Two readings of one keyword list is the copy that drifts; there is now one. */
enum { BUTTON_TYPE_SUBMIT = 0, BUTTON_TYPE_RESET, BUTTON_TYPE_BUTTON, BUTTON_TYPE_AUTO };
static const EnumeratedKeyword BUTTON_TYPE_KEYWORDS[] = {
    { "submit", BUTTON_TYPE_SUBMIT },
    { "reset",  BUTTON_TYPE_RESET },
    { "button", BUTTON_TYPE_BUTTON },
    { NULL,     0 }
};
const EnumeratedAttribute HTML_BUTTON_TYPE_ATTRIBUTE = {
    BUTTON_TYPE_KEYWORDS, BUTTON_TYPE_AUTO, BUTTON_TYPE_AUTO, BUTTON_TYPE_AUTO
};

static int button_type_state(lxb_dom_node_t *n)
{
    return enumerated_attribute_state(lxb_dom_interface_element(n), "type",
                                      HTML_BUTTON_TYPE_ATTRIBUTE.keywords, HTML_BUTTON_TYPE_ATTRIBUTE.missing,
                                      HTML_BUTTON_TYPE_ATTRIBUTE.empty, HTML_BUTTON_TYPE_ATTRIBUTE.invalid);
}

bool html_form_is_submit_button(JSContext *ctx, JSValueConst wrap)
{
    lxb_dom_node_t *n = node_of(wrap);

    (void)ctx;
    if (!n || n->type != LXB_DOM_NODE_TYPE_ELEMENT) return false;
    if (tag_is(n, "input")) {
        HtmlInputState st = html_form_input_state(n);
        /* §4.10.5.1.18 and §4.10.5.1.19: "specifically a submit button". */
        return st == INPUT_STATE_SUBMIT || st == INPUT_STATE_IMAGE;
    }
    if (!tag_is(n, "button")) return false;
    /* §4.10.6: "A button element is said to be a submit button if any of the following are true: the type
       attribute is in the Auto state, both the command and commandfor content attributes are not present, and
       the parent node is not a select element; or the type attribute is in the Submit Button state." */
    switch (button_type_state(n)) {
    case BUTTON_TYPE_SUBMIT:
        return true;
    case BUTTON_TYPE_AUTO:
        return !has_attr(lxb_dom_interface_element(n), "command") &&
               !has_attr(lxb_dom_interface_element(n), "commandfor") &&
               !tag_is(n->parent, "select");
    default:
        return false;
    }
}

/* §4.10.6's `type` GETTER STEPS, which are NOT a reflection and were a `REFLECT_STRING` row: "If this is a
 * submit button, then return "submit". Let state be this's type attribute. Assert: state is not in the Submit
 * Button state. If state is in the Auto state, then return "button". Return the keyword value corresponding to
 * state."
 *
 * THE MIRROR WAS WRONG FOR EVERY MARKUP A PAGE ACTUALLY WRITES. `<button>` read "" where a browser reads
 * "submit" — the default that decides whether clicking it submits the form — `<button type=BANANA>` read
 * "banana" where a browser reads "submit" (Auto, no command/commandfor, parent not a select), and
 * `<button type=RESET>` read "RESET" where §2.3.3's canonical keyword is "reset". A page branching on
 * `btn.type === "submit"` took the wrong arm in all three.
 *
 * STEP 2'S ASSERT IS THE SECTION'S OWN and is written as one: step 1 has already returned for every element
 * whose state is Submit Button, so reaching step 2 in that state means the two answers disagree — which can
 * only be the submit-button predicate above and this getter reading different keyword tables, the exact defect
 * sharing HTML_BUTTON_TYPE_ATTRIBUTE removed. */
static JSValue js_button_type(JSContext *ctx, JSValueConst this_val, int magic)
{
    lxb_dom_node_t *n = node_of(this_val);
    int state;

    (void)magic;
    if (!tag_is(n, "button"))   /* tag_is IS the element-type test, namespace included */
        return JS_ThrowTypeError(ctx, "HTMLButtonElement.type was reached on something that is not a button");
    if (html_form_is_submit_button(ctx, this_val)) return JS_NewString(ctx, "submit");
    state = button_type_state(n);
    DCHECK(state != BUTTON_TYPE_SUBMIT,
           "§4.10.6's `type` getter reached step 2 with the attribute in the Submit Button state — step 1 "
           "returns for every submit button, so this is html_form_is_submit_button and this getter disagreeing "
           "about one element, which they cannot do while both read HTML_BUTTON_TYPE_ATTRIBUTE");
    if (state == BUTTON_TYPE_AUTO) return JS_NewString(ctx, "button");
    return JS_NewString(ctx, enumerated_attribute_canonical_keyword(HTML_BUTTON_TYPE_ATTRIBUTE.keywords, state));
}

/* §2.6.2's `[ReflectSetter]` half of the same member: the setter reflects and writes the content attribute. */
static JSValue js_button_set_type(JSContext *ctx, JSValueConst this_val, JSValueConst val, int magic)
{
    lxb_dom_node_t *n = node_of(this_val);

    (void)magic;
    if (!tag_is(n, "button"))   /* tag_is IS the element-type test, namespace included */
        return JS_ThrowTypeError(ctx, "HTMLButtonElement.type was reached on something that is not a button");
    element_attr_set_value(ctx, this_val, "type", val);
    return JS_UNDEFINED;
}

bool html_form_is_form_element(JSValueConst v)
{
    lxb_dom_node_t *n = node_of(v);

    return tag_is(n, "form");   /* tag_is IS the element-type test, namespace included */
}

/* ---- a growable byte buffer, for the two algorithms here that build one ------------------------------------ */
typedef struct { char *s; size_t n, cap; } FormBuf;

static void fb_add(FormBuf *b, const char *s, size_t len)
{
    if (b->n + len + 1 > b->cap) {
        size_t c = b->cap ? b->cap * 2 : 128;
        while (c < b->n + len + 1) c *= 2;
        b->s = lexbor_realloc(b->s, c);
        CHECK(b->s != NULL, "form: OOM building a submission URL — a dropped field is a missing endpoint value");
        b->cap = c;
    }
    memcpy(b->s + b->n, s, len);
    b->n += len;
    b->s[b->n] = 0;
}

static void fb_str(FormBuf *b, const char *s) { fb_add(b, s, strlen(s)); }

/* The length of a JS Array this file built — the control lists every walk here is over. */
static uint32_t js_array_len(JSContext *ctx, JSValueConst arr)
{
    JSValue lv = JS_GetPropertyStr(ctx, arr, "length");
    uint32_t n = 0;

    JS_ToUint32(ctx, &n, lv);
    JS_FreeValue(ctx, lv);
    return n;
}

/* §4.10.10's "COLLECT OPTION TEXT given option and false": the option's descendant Text nodes in tree order,
   skipping `script` and SVG `script` subtrees, then Infra's "strip and collapse ASCII whitespace" (leading and
   trailing runs removed, every interior run replaced by a single U+0020). It is not the node's text content, so
   `<option>\n  Two words\n</option>` submits as "Two words". One node per step, since an option's subtree is
   page-grown. */
void html_option_text_begin(HtmlOptionText *t, lxb_dom_node_t *option)
{
    DCHECK(t != NULL && option != NULL, "an option's text was collected from no option, or into nothing");
    memset(t, 0, sizeof *t);
    t->root = option;
    t->at = option->first_child;
    if (t->at == NULL) html_option_text_step(t);
}

bool html_option_text_done(const HtmlOptionText *t)
{
    return t->root == NULL;
}

void html_option_text_step(HtmlOptionText *t)
{
    lxb_dom_node_t *n = t->at;
    size_t i, w = 0;
    bool pending_space = false, any = false;

    DCHECK(!html_option_text_done(t), "an option's text was stepped after its collection completed");
    if (n != NULL) {
        if (n->type == LXB_DOM_NODE_TYPE_TEXT) {
            const lxb_dom_character_data_t *cd = (const lxb_dom_character_data_t *)n;

            if (cd->data.data && cd->data.length) {
                if (t->n + cd->data.length > t->cap) {
                    size_t c = t->cap ? t->cap * 2 : 64;

                    while (c < t->n + cd->data.length) c *= 2;
                    t->s = lexbor_realloc(t->s, c);
                    CHECK(t->s != NULL, "form: OOM collecting an option's text");
                    t->cap = c;
                }
                memcpy(t->s + t->n, cd->data.data, cd->data.length);
                t->n += cd->data.length;
            }
        }
        if (!tag_is_script_or_svg_script(n) && n->first_child) {
            t->at = n->first_child;
            return;
        }
        while (n != t->root && !n->next) n = n->parent;
        t->at = n == t->root ? NULL : n->next;
        if (t->at != NULL) return;
    }
    for (i = 0; i < t->n; i++) {
        char c = t->s[i];

        if (c == '\t' || c == '\n' || c == '\f' || c == '\r' || c == ' ') { pending_space = any; continue; }
        if (pending_space) { t->s[w++] = ' '; pending_space = false; }
        t->s[w++] = c;
        any = true;
    }
    t->n = w;
    t->root = NULL;
}

const char *html_option_text_result(const HtmlOptionText *t, size_t *len)
{
    DCHECK(html_option_text_done(t) && len != NULL,
           "an option's text was read before its collection completed, or with nowhere to put its length");
    *len = t->n;
    return t->n ? t->s : "";
}

void html_option_text_release(HtmlOptionText *t)
{
    lexbor_free(t->s);
    memset(t, 0, sizeof *t);
}

static JSValue option_collect_text(JSContext *ctx, lxb_dom_node_t *root)
{
    HtmlOptionText t;
    const char *s;
    size_t n;
    JSValue r;

    html_option_text_begin(&t, root);
    while (!html_option_text_done(&t)) html_option_text_step(&t);
    s = html_option_text_result(&t, &n);
    r = JS_NewStringLen(ctx, s, n);
    html_option_text_release(&t);
    return r;
}

/* §4.10.10 The option element's `label` GETTER STEPS, which are NOT a reflection and were a `REFLECT_STRING`
 * row: "Let attribute be this's label attribute. If attribute is null, then return this's label. Return
 * attribute's value." — over the section's own definition of the noun: "The label of an option element is the
 * value of the label content attribute, if there is one and its value is not the empty string, or, otherwise,
 * the value of the element's text IDL attribute."
 *
 * SO AN ABSENT ATTRIBUTE ANSWERS THE OPTION'S TEXT, and the mirror answered "". `<option>Blue</option>.label`
 * read the empty string where every browser reads "Blue" — the string a `<select>`'s options are IDENTIFIED by,
 * so a page choosing an option by label matched nothing and a solver reading the choices back learned none of
 * them. The two branches compose to the attribute when it is present and the element's text otherwise: the
 * definition's non-empty test cannot be reached from the getter, because a present-and-empty attribute is
 * returned by step 3 before this's label is ever consulted, which is why `<option label="">` is "" and
 * `<option>` is not.
 *
 * IT IS NOT §4.10.9 The optgroup element's MEMBER OF THE SAME NAME. That one is `[CEReactions, Reflect]` over
 * the same attribute name and its row in core/html/html_element.c is correct — the same two-interfaces-one-name
 * shape as §4.10.12's `htmlFor` against §4.10.4's, and the same reason a reflection is declared per INTERFACE.
 *
 * `text` IS COLLECT OPTION TEXT. §4.10.10's `text` getter steps are "return the result of collect option text
 * given this and false", which is the function directly above and the same one the element's VALUE falls back
 * to — one implementation, asked twice, rather than a second walk that could strip whitespace differently. */
static JSValue js_option_label(JSContext *ctx, JSValueConst this_val, int magic)
{
    lxb_dom_node_t *n = node_of(this_val);
    JSValue attribute;

    (void)magic;
    if (!tag_is(n, "option"))   /* tag_is IS the element-type test, namespace included */
        return JS_ThrowTypeError(ctx, "HTMLOptionElement.label was reached on something that is not an option");
    /* Step 1 takes the attribute as a VALUE and not as bytes: an attacker string a flow stashed in `label`
       reaches this member with its provenance, and step 3 hands back that same value. */
    attribute = element_attr_get_value(ctx, this_val, "label");
    if (JS_IsException(attribute)) return attribute;
    if (!JS_IsNull(attribute)) return attribute;   /* step 3: "Return attribute's value." */
    /* Step 2: "If attribute is null, then return this's label" — and with no attribute at all, the definition's
       first arm cannot apply, so its "otherwise" is the whole of the answer. */
    JS_FreeValue(ctx, attribute);
    return option_collect_text(ctx, n);
}

/* §2.6.2's `[ReflectSetter]` half: the setter reflects and writes the content attribute. */
static JSValue js_option_set_label(JSContext *ctx, JSValueConst this_val, JSValueConst val, int magic)
{
    lxb_dom_node_t *n = node_of(this_val);

    (void)magic;
    if (!tag_is(n, "option"))   /* tag_is IS the element-type test, namespace included */
        return JS_ThrowTypeError(ctx, "HTMLOptionElement.label was reached on something that is not an option");
    element_attr_set_value(ctx, this_val, "label", val);
    return JS_UNDEFINED;
}

/* ---- a control's VALUE state -----------------------------------------------------------------------------
 *
 * §4.10.5's `input` is NOT one of these. Its value is §4.10.5.1's — a piece of state whose CONTENT is decided
 * by the `type` attribute's state through the value sanitization algorithm and whose relationship to the
 * `value` content attribute is decided by the dirty value flag — and it lives in input_value.c because it is a
 * different problem from "the element's assigned state, or its markup's default". What is left here is the two
 * controls whose section states exactly that (§4.10.11's textarea and §4.10.10's option) and the `button`,
 * whose value IS its `value` content attribute. */
/* magic names whose DEFAULT applies when the page has assigned no state. */
enum { CTRL_ATTRIBUTE = 0, CTRL_TEXTAREA, CTRL_OPTION };

bool html_form_is_textarea(const lxb_dom_node_t *n)
{
    return tag_is((lxb_dom_node_t *)n, "textarea");
}

/* §4.10.11 The textarea element's RAW VALUE. "The raw value of a textarea control must be initially the empty
   string", the children changed steps "must, if the element's dirty value flag is false, set the element's raw
   value to its child text content", and the reset algorithm says the same — so a false dirty value flag makes
   the raw value the child text content and nothing stores it.
   IT WAS THE DESCENDANT TEXT while the comment said CHILD, and the two differ exactly where an element child of
   a `<textarea>` is representable — which HTML §13.2.5.2 "RCDATA state" forbids in the HTML syntax and an XML
   document permits. DOM §4.12 "Interface CDATASection" is the other half: a `<textarea>` whose default value is
   written as a CDATA section read back as the empty string. */
static JSValue textarea_raw_value(JSContext *ctx, lxb_dom_element_t *el)
{
    JSValue r = node_internal_slot(lxb_dom_interface_node(el), "value");
    size_t len = 0;
    char *txt;

    if (!JS_IsUninitialized(r)) return r;   /* the dirty raw value the page assigned */
    txt = dom_child_text_content(lxb_dom_interface_node(el), &len);
    r = JS_NewStringLen(ctx, txt, len);
    free(txt);
    return r;
}

JSValue html_form_textarea_api_value(JSContext *ctx, JSValueConst wrap)
{
    lxb_dom_element_t *el = form_elem_of(wrap);
    const char *s;
    size_t len = 0, nn = 0;
    JSValue raw, api;
    char *norm;

    DCHECK(html_form_is_textarea(node_of(wrap)),
           "§4.10.11's API value was asked of an element that is not a `textarea` — the algorithm is that "
           "section's and the raw value it reads belongs to no other control");
    if (!el) return JS_NewStringLen(ctx, "", 0);
    raw = textarea_raw_value(ctx, el);
    /* AN UNKNOWN RAW VALUE IS ITS OWN API VALUE, for the reason input_value.c's `iv_sanitize` states about the
       value sanitization algorithm: the transform is a rewrite OF BYTES and an attacker source has none to
       rewrite, so its domain admits a string this algorithm leaves alone and that is the arm the engine keeps.
       Deriving a fresh value here instead would cost the two things that matter — `t.value === t.value` would
       answer false, because a concolic is an object and a derivation mints a new one per read; and the source
       identity `textarea.value = location.hash` carries to §4.10.22.4's entry list would be re-composed on
       every getter rather than being the one the write recorded. */
    if (concolic_is(raw)) return raw;
    s = JS_ToCStringLen(ctx, &len, raw);
    CHECK(s != NULL, "textarea: the raw value could not be read for §4.10.11's API value");
    /* "The algorithm for obtaining the element's API value is to return the element's raw value, with NEWLINES
       NORMALIZED" — Infra §4.7 Strings, which is why this is not a private pass. §4.10.20's own worked example
       is what the difference buys: `demo.value = "A\r\nB"; demo.setRangeText("replaced", 0, 2)` gives
       "replacedB", and over the RAW value it would have given "replaced\nB". */
    norm = infra_normalize_newlines(s, len, &nn);
    JS_FreeCString(ctx, s);
    JS_FreeValue(ctx, raw);
    api = JS_NewStringLen(ctx, norm, nn);
    free(norm);
    return api;
}

/* §4.10.11's `value` setter is NOT the wrapping transformation: "The element's value is defined to be the
   element's API value with the textarea wrapping transformation applied", and that transformation is
   §4.10.11's own `wrap=hard` rendering step, which needs the control's rendered WIDTH — the one thing in this
   section a headless agent has no answer for. It is honestly absent rather than approximated, and no member
   here reaches for it: the `value` IDL attribute returns the API value by the standard's own sentence, and
   §4.10.20's relevant value is the API value too. */

/* Web IDL §3.7.6 Attributes' BRAND CHECK for the two members HTMLTextAreaElement declares here, and it is
   this file's for
   the same reason `js_input_brand` below is: `HTMLTextAreaElement.prototype.value` reached on anything else is
   a TypeError, not the child text content a shared accessor would hand back for any element that has one. It
   is also what keeps §4.10.11's own algorithms — which assert their receiver, because the raw value belongs to
   no other control — unreachable from a receiver they were not written for. */
static JSValue js_textarea_brand(JSContext *ctx, JSValueConst this_val)
{
    if (html_form_is_textarea(node_of(this_val))) return JS_UNDEFINED;
    return JS_ThrowTypeError(ctx, "HTMLTextAreaElement's `value` was accessed on something that is not an "
                                  "HTMLTextAreaElement");
}

static JSValue js_ctrl_get_value(JSContext *ctx, JSValueConst this_val, int magic)
{
    lxb_dom_element_t *el = form_elem_of(this_val);
    size_t len = 0;
    const char *a;
    JSValue own;

    if (!el) return JS_NewStringLen(ctx, "", 0);
    /* §4.10.11's `value` IDL attribute "must, on getting, return the element's API value" — which is NOT the
       raw value the page assigned, so the textarea arm goes through the algorithm that states the difference
       rather than reading the slot the way the two default-valued controls below do. */
    if (magic == CTRL_TEXTAREA) {
        JSValue bad = js_textarea_brand(ctx, this_val);

        if (JS_IsException(bad)) return bad;
        return html_form_textarea_api_value(ctx, this_val);
    }
    own = node_internal_slot(lxb_dom_interface_node(el), "value");
    if (!JS_IsUninitialized(own)) return own;   /* the state the page assigned */

    /* §4.10.10: "The value of an option element is the value of the `value` content attribute, if there is one,
       or, if there is not, the result of COLLECT OPTION TEXT given this and false." */
    if (magic == CTRL_OPTION && !has_attr(el, "value"))
        return option_collect_text(ctx, lxb_dom_interface_node(el));
    a = attr_of(el, "value", &len);
    return a ? JS_NewStringLen(ctx, a, len) : JS_NewStringLen(ctx, "", 0);
}

void html_form_textarea_set_raw_value(JSContext *ctx, JSValueConst wrap, JSValueConst val)
{
    lxb_dom_element_t *el = form_elem_of(wrap);

    DCHECK(html_form_is_textarea(node_of(wrap)),
           "§4.10.11's raw value was assigned on an element that is not a `textarea`");
    if (!el) return;
    /* The per-flow chokepoint, so the assignment reverts with every other DOM write this flow made — and the
       slot keeps the VALUE, so a concolic stays a concolic all the way to the submission.
       STORING THE RAW VALUE IS SETTING §4.10.18.1's DIRTY VALUE FLAG, because they are one fact and not two:
       the flag is true exactly when the element holds a raw value of its own instead of reading its child text
       content, and stored twice they would be two facts that stop agreeing (input_value.c's `iv_dirty` states
       the same identity for §4.10.5.1's value). */
    node_internal_slot_set(ctx, lxb_dom_interface_node(el), "value", val);
}

/* §4.10.11 step 4's "IF THE NEW API VALUE IS DIFFERENT FROM oldAPIValue" — a comparison of two strings this
   engine produced, decided here rather than through the interpreter's equality because neither operand is the
   page's. AN UNKNOWN ON EITHER SIDE IS UNDECIDABLE AND COUNTS AS DIFFERENT: uncertainty keeps the arm, and the
   arm here is the cursor move the standard makes whenever the value really changed. */
static bool textarea_api_value_changed(JSContext *ctx, JSValueConst a, JSValueConst b)
{
    const char *x, *y;
    size_t xn = 0, yn = 0;
    bool differ;

    if (concolic_is(a) || concolic_is(b)) return true;
    x = JS_ToCStringLen(ctx, &xn, a);
    y = JS_ToCStringLen(ctx, &yn, b);
    CHECK(x != NULL && y != NULL, "textarea: an API value could not be read for §4.10.11's step 4");
    differ = xn != yn || memcmp(x, y, xn) != 0;
    JS_FreeCString(ctx, x);
    JS_FreeCString(ctx, y);
    return differ;
}

static JSValue js_ctrl_set_value(JSContext *ctx, JSValueConst this_val, JSValueConst val, int magic)
{
    lxb_dom_element_t *el = form_elem_of(this_val);

    if (!el) return JS_UNDEFINED;
    if (magic == CTRL_TEXTAREA) {
        JSValue bad = js_textarea_brand(ctx, this_val);

        if (JS_IsException(bad)) return bad;
        /* §4.10.11's `value` setter is FOUR steps and not the bare slot write §4.10.10's option takes:
           1. Let oldAPIValue be this element's API value.
           2. Set this element's raw value to the new value.
           3. Set this element's dirty value flag to true.
           4. If the new API value is different from oldAPIValue, then move the text entry cursor position to
              the end of the text control, unselecting any selected text and resetting the selection direction
              to "none". */
        JSValue old_api = html_form_textarea_api_value(ctx, this_val);
        JSValue new_api;

        html_form_textarea_set_raw_value(ctx, this_val, val);          /* steps 2 and 3 */
        new_api = html_form_textarea_api_value(ctx, this_val);
        /* §4.10.20's OWN clamp runs on every change of the relevant value and preserves a selection that still
           fits; step 4's stronger move runs only when the API value actually changed. Two operations, both
           owed, and the order is the standard's — the clamp is "whenever the relevant value changes" and step
           4 is what this setter does afterwards. */
        text_control_selection_value_changed(ctx, this_val);
        if (textarea_api_value_changed(ctx, old_api, new_api))
            text_control_selection_move_to_end(ctx, this_val);         /* step 4 */
        JS_FreeValue(ctx, old_api);
        JS_FreeValue(ctx, new_api);
        return JS_UNDEFINED;
    }
    /* §4.10.10's option, whose `value` IDL attribute is the state the page assigned over the `value` content
       attribute — no cursor, because an option is not a text control. */
    DCHECK(magic == CTRL_OPTION || magic == CTRL_ATTRIBUTE,
           "§4.10's shared value setter was installed for a control it names no algorithm for");
    node_internal_slot_set(ctx, lxb_dom_interface_node(el), "value", val);
    return JS_UNDEFINED;
}

/* §4.10.5.4's `value` on HTMLInputElement, which input_value.c owns in full — the four modes and §4.10.5.1's
   value sanitization algorithm. Here only Web IDL §3.7.6 Attributes' BRAND CHECK, because the member is
   HTMLInputElement's: `descriptor.get.call(textarea)` is a TypeError and not the empty string a shared accessor
   would answer, and the two controls that share this file's other accessor are not `input` elements. */
static JSValue js_input_brand(JSContext *ctx, JSValueConst this_val)
{
    if (html_form_input_state(node_of(this_val)) != INPUT_STATE_NONE) return JS_UNDEFINED;
    return JS_ThrowTypeError(ctx, "HTMLInputElement's `value` was accessed on something that is not an "
                                  "HTMLInputElement");
}

static JSValue js_input_get_value(JSContext *ctx, JSValueConst this_val, int magic)
{
    JSValue bad = js_input_brand(ctx, this_val);

    (void)magic;
    if (JS_IsException(bad)) return bad;
    return input_value_get(ctx, this_val);
}

static JSValue js_input_set_value(JSContext *ctx, JSValueConst this_val, JSValueConst val, int magic)
{
    JSValue bad = js_input_brand(ctx, this_val);

    (void)magic;
    if (JS_IsException(bad)) return bad;
    return input_value_set(ctx, this_val, val);
}

/* §4.10.5.1.15 checkedness, defaulting to the `checked` content attribute. */
bool html_form_input_checkedness(const lxb_dom_element_t *el)
{
    JSValue v;

    DCHECK(el != NULL, "§4.10.5.1.15's checkedness was asked of no element");
    v = node_internal_slot(lxb_dom_interface_node(el), "checked");
    if (JS_IsUninitialized(v)) return has_attr((lxb_dom_element_t *)el, "checked");
    DCHECK(JS_VALUE_GET_TAG(v) == JS_TAG_BOOL,
           "an input's checkedness slot holds something other than a boolean — js_ctrl_set_checked writes the "
           "ToBoolean of the page's value, so another writer of the slot stored an unconverted one");
    return JS_VALUE_GET_BOOL(v);
}

static JSValue js_ctrl_get_checked(JSContext *ctx, JSValueConst this_val, int magic)
{
    lxb_dom_element_t *el = form_elem_of(this_val);

    (void)magic;
    if (!el) return JS_FALSE;
    return JS_NewBool(ctx, html_form_input_checkedness(el));
}

static JSValue js_ctrl_set_checked(JSContext *ctx, JSValueConst this_val, JSValueConst val, int magic)
{
    lxb_dom_element_t *el = form_elem_of(this_val);
    JSValue b;

    (void)magic;
    if (!el) return JS_UNDEFINED;
    b = JS_NewBool(ctx, JS_ToBool(ctx, val));
    node_internal_slot_set(ctx, lxb_dom_interface_node(el), "checked", b);
    JS_FreeValue(ctx, b);
    return JS_UNDEFINED;
}

/* ---- the form's controls ---------------------------------------------------------------------------------
 *
 * §4.10.18.4 and §4.10.22.4 step 3 ask the SAME question of two different categories: which elements of the
 * form's ROOT — not of its subtree — have this form as their FORM OWNER. The subtree walk that stood here was
 * neither: it missed a `<input form=f>` sitting outside the form (which is what the `form` content attribute
 * exists for) and it missed FORM-ASSOCIATED CUSTOM ELEMENTS entirely, which is the same gap `new FormData(form)`
 * had from the other end. One walk, and the CATEGORY is the caller's predicate. */
typedef bool (*FormMemberPred)(JSContext *ctx, JSValueConst wrap);

/* COULD this element be form-associated at all — asked of the TAG, with no wrapper. It exists because the two
   real questions below need one (a form-associated custom element is only knowable through its definition, and
   the form owner is a per-flow slot on the wrapper), and minting a wrapper for every element of the document
   to ask them would materialise the whole tree on the first `form.elements` read. §4.10.2's categories are all
   built-in tags plus custom elements, and a custom element is exactly an element whose local name is a valid
   custom element name — so this filter drops nothing the categories contain. */
/* EXPORTED for the second caller with the same need: DOM §4.2.3's moving steps run once per shadow-including
   inclusive descendant of a moved subtree, and HTML §2.1.4's second moving step is about form owners — so the
   walk asks this before it mints a wrapper, exactly as the members below do. */
bool html_form_maybe_associated(lxb_dom_node_t *n)
{
    size_t len = 0;
    const lxb_char_t *tag;

    if (tag_is(n, "button") || tag_is(n, "fieldset") || tag_is(n, "input") || tag_is(n, "object") ||
        tag_is(n, "output") || tag_is(n, "select") || tag_is(n, "textarea"))
        return true;
    tag = lxb_dom_element_local_name(lxb_dom_interface_element(n), &len);
    return tag != NULL && len != 0 && custom_elements_name_is_valid((const char *)tag, len);
}

static JSValue form_members(JSContext *ctx, JSValueConst form_wrap, FormMemberPred want)
{
    lxb_dom_node_t *form = node_of(form_wrap), *root, *n;
    JSValue arr = JS_NewArray(ctx);
    uint32_t k = 0;

    CHECK(!JS_IsException(arr), "forms: OOM building a form's control list");
    if (!form) return arr;
    root = node_root(form);
    for (n = root; n; n = node_next_in(n, root)) {
        if (n->type == LXB_DOM_NODE_TYPE_ELEMENT && html_form_maybe_associated(n)) {
            JSValue wrap = node_wrap(ctx, n);
            if (want(ctx, wrap)) {
                JSValue owner = html_form_owner_of(ctx, wrap);
                bool mine = JS_VALUE_GET_PTR(owner) == JS_VALUE_GET_PTR(form_wrap);
                JS_FreeValue(ctx, owner);
                if (mine) { JS_SetPropertyUint32(ctx, arr, k++, JS_DupValue(ctx, wrap)); }
            }
            JS_FreeValue(ctx, wrap);
        }
    }
    return arr;
}

/* §4.10.18.4's `elements` filter: LISTED elements, "with the exception of input elements whose type attribute
   is in the Image Button state, which must, for historical reasons, be excluded from this particular
   collection". HTML §4.10.3's named properties take the same exception (html_form_is_named_listed). */
static bool form_elements_member(JSContext *ctx, JSValueConst wrap)
{
    lxb_dom_node_t *n = node_of(wrap);

    if (html_form_input_state(n) == INPUT_STATE_IMAGE) return false;
    return form_is_listed(ctx, wrap);
}

bool html_form_is_named_listed(JSContext *ctx, JSValueConst wrap)
{
    return form_elements_member(ctx, wrap);
}

JSValue html_form_submittable_controls(JSContext *ctx, JSValueConst form)
{
    return form_members(ctx, form, html_form_is_submittable);
}

/* A STATIC array — the same named gap childNodes and querySelectorAll carry; the live
   HTMLFormControlsCollection is its own component. */
JSValue html_form_elements(JSContext *ctx, JSValueConst form)
{
    if (!form_elem_of(form)) return JS_NewArray(ctx);
    return form_members(ctx, form, form_elements_member);
}

static JSValue js_form_elements(JSContext *ctx, JSValueConst this_val, int magic)
{
    (void)magic;
    return html_form_elements(ctx, this_val);
}

/* HTML §4.10.3 The form element: "The length IDL attribute must return the number of nodes represented by the
   elements collection." */
static JSValue js_form_length(JSContext *ctx, JSValueConst this_val, int magic)
{
    JSValue list = html_form_elements(ctx, this_val), lv;

    (void)magic;
    lv = JS_GetPropertyStr(ctx, list, "length");
    DCHECK(JS_VALUE_GET_TAG(lv) == JS_TAG_INT, "a form's elements Array, built by form_members, answered a "
                                               "length that is not an integer");
    JS_FreeValue(ctx, list);
    return lv;
}

/* ---- §4.10.22.3 "submit a form", and the two members that enter it ------------------------------------------
 *
 * ONE MACHINE, TWO ENTRY POINTS, AND THE DIFFERENCE BETWEEN THEM IS ONE BOOLEAN. §4.10.3's `submit()` steps are
 * "submit this from this, WITH SUBMITTED FROM SUBMIT() METHOD SET TO TRUE"; `requestSubmit(submitter)` runs its
 * own two checks and then submits with that boolean false. The boolean is exactly what step 5 tests, and step 5
 * is the whole of the difference — the user-validity walk, the interactive validation and the `submit` EVENT
 * all live under it, which is why `submit()` submits a form no handler can cancel. So the two members are two
 * DEFINITIONS over ONE step function differing in `arg`, never two algorithms.
 *
 * IT IS A MACHINE BECAUSE IT RUNS THE PAGE'S CODE, at two steps and in two different ways: step 5.6 fires a
 * `submit` event at the form, and step 7's entry-list construction fires `formdata`. Both are arbitrary page
 * code — a loop, an `await`, a DOM mutation — so each is a STAGE BOUNDARY: the flow parks there, siblings run,
 * and it resumes with the canceled flag it left behind. A C body hosting either would be the drive-to-completion
 * this engine aborts on, and the `submit` event's verdict is not a detail to skip: a handler that calls
 * preventDefault is doing its own fetch, and recording the form's request anyway is a finding the page never
 * makes.
 *
 * AN `http`/`https` ACTION PLANS A NAVIGATION, and the navigation's fetch is judged by the egress rule every
 * request is: the page's own submission on its unforced run is sent, one on a forced path is recorded and not
 * sent. Recording an endpoint for a `mailto:` or a `data:` submission would put a request the form never makes
 * onto the @H surface; a `javascript:` action is a code-execution SINK, since navigating to one executes it in
 * this document. */

/* ONE ENTRY's value as display text: a concolic contributes its SHAPE, exactly as a concolic URL does when it
   reaches endpoint_record — so `input.value = location.hash` submits as `q={location.hash}` and the finding
   says where the value came from rather than inventing one. THE SHAPE IS THE COMPONENT'S OWN TOKEN
   (core/frame/location.h's LOCATION_HASH_SHAPE) and this sentence used to print `{hash}`, a spelling no
   producer in this tree writes — which is the same invented name a probe row then asserted and read 0 on. */
static void fb_value(JSContext *ctx, FormBuf *b, JSValueConst v)
{
    if (concolic_is(v)) {
        const char *sh = concolic_shape_c(v);
        DCHECK(sh != NULL, "a form entry's concolic value reached §4.10.22.4 with no display shape — every "
                           "concolic is minted with one, so this entry would submit as the unnameable hole "
                           "and the finding would name no source for a value an attacker controls");
        fb_str(b, sh);
        return;
    }
    {
        const char *s = JS_ToCString(ctx, v);
        if (s) { fb_str(b, s); JS_FreeCString(ctx, s); }
    }
}

/* §4.10.22.5 "SELECTING A FORM SUBMISSION ENCODING", all three of its steps.
 *
 * STEP 1 IS "LET ENCODING BE THE DOCUMENT'S CHARACTER ENCODING", and this used to be the literal `"UTF-8"` on
 * the reasoning that every document this engine parses is decoded as UTF-8. That reasoning stopped being true
 * the moment HTML §13.2.3.2 "Determining the character encoding" landed (core/html/html_encoding_sniff.h): a
 * document served `windows-1252`, or declaring `<meta charset=shift_jis>`, submits its form in THAT encoding,
 * and a literal here would have gone on reporting UTF-8 with nothing to say so. It is the FORM'S NODE
 * DOCUMENT's encoding, asked of that document rather than of the realm — see document_encoding_of.
 *
 * STEP 2 is the `accept-charset` override: split on ASCII whitespace, GET AN ENCODING for each token in order,
 * take the first that is not a failure, and UTF-8 when the attribute names none that is.
 *
 * STEP 3 IS "RETURN THE RESULT OF GETTING AN OUTPUT ENCODING FROM ENCODING", and it was missing. Encoding §4.3
 * Output encodings: "if encoding is replacement or UTF-16BE/LE, then return UTF-8" — and its note names this
 * caller by name ("useful for URL parsing and HTML form submission, which both need exactly this"). Without it
 * `<form accept-charset="utf-16">` submitted as UTF-16LE, an encoding no form may be submitted in, which real
 * browsers answer `UTF-8` for.
 *
 * THE ANSWER IS §4.2 Names and labels' NAME COLUMN and not §7.1's ASCII-lowercased form, because the one place
 * it is observable — §4.10.22.4 step 5.9's `_charset_` entry, which §4.10.19.1 Naming form controls: the
 * name attribute says is "automatically given a value consisting of the submission character encoding" — is a
 * name: a `Shift_JIS` submission carries `Shift_JIS`, not `shift_jis`. */
static const char *form_pick_encoding(lxb_dom_element_t *form)
{
    size_t len = 0, i;
    const char *v = attr_of(form, "accept-charset", &len);
    int enc = document_encoding_of(form->node.owner_document);                                  /* step 1 */

    if (v) {
        /* STEP 2 REPLACES THE DOCUMENT'S ENCODING WHOLESALE, including when the attribute resolves to nothing:
           step 2.5 is "if candidate encodings is empty, return UTF-8", not "return the document's". So
           `<form accept-charset=nonsense>` in a windows-1252 document submits as UTF-8, and that is the whole
           reason this is written as an assignment before the loop rather than as a `break` out of it. */
        enc = encoding_utf8();                                                                /* step 2.5 */
        for (i = 0; i < len; ) {
            size_t j;
            int cand;
            while (i < len && (v[i] == '\t' || v[i] == '\n' || v[i] == '\f' || v[i] == '\r' || v[i] == ' ')) i++;
            for (j = i; j < len && !(v[j] == '\t' || v[j] == '\n' || v[j] == '\f' || v[j] == '\r' || v[j] == ' '); j++)
                ;
            if (j == i) break;
            /* Steps 2.4 and 2.6 in one pass: the list is only ever read for its FIRST member, so the first
               token that is not a failure IS the answer and the rest of the attribute is never resolved. */
            cand = encoding_lookup(v + i, j - i);
            if (cand >= 0) { enc = cand; break; }
            i = j;
        }
    }
    return encoding_name(encoding_output_encoding(enc));                                        /* step 3 */
}

/* ---- §4.10.19.6's ATTRIBUTES FOR FORM SUBMISSION ------------------------------------------------------------
 *
 * "Attributes for form submission can be specified both on form elements and on submit buttons ... When omitted,
 * they default to the values given on the corresponding attributes on the form element." So every one of the
 * five is ONE lookup: the SUBMITTER's `form*` attribute when the submitter is a submit button and has it, and
 * the form's own otherwise. Asked of the submit-button predicate rather than of "is the submitter the form",
 * because those are two different questions the moment a submitter is something else. */
/* `pfrom`/`pname` report WHICH element and WHICH attribute the answer came from, for the one caller that needs
   more than the bytes: the action is a URL the page's own code may have written, so the solver has to be able
   to ask that attribute for its TAINT — and asking the attribute means knowing which of the two this lookup
   chose. Re-deciding it at that caller would be a second copy of §4.10.19.6's order, and the two copies would
   stop agreeing the first time either moved. Both may be NULL.
   THE FALL-THROUGH IS DECIDED BY PRESENCE, not by whether the attribute has a value buffer. "When omitted, they
   default to the values given on the corresponding attributes on the form element" — and `<button formaction="">`
   is not omitted: a submitter that overrides with the empty string keeps it (`formmethod=""` is an INVALID
   value, whose default is GET, never the form's `method=post`). NULL here means the attribute is on neither
   element; the empty string means it is present and empty. */
static const char *submitter_attr_from(JSContext *ctx, JSValueConst submitter, lxb_dom_element_t *form,
                                       const char *own, const char *fallback, size_t *plen,
                                       lxb_dom_element_t **pfrom, const char **pname)
{
    lxb_dom_element_t *el = NULL;
    const char *v;

    *plen = 0;
    if (pfrom) *pfrom = form;
    if (pname) *pname = fallback;
    if (html_form_is_submit_button(ctx, submitter)) el = form_elem_of(submitter);
    if (el && has_attr(el, own)) {
        v = attr_of(el, own, plen);
        if (pfrom) *pfrom = el;
        if (pname) *pname = own;
        return v ? v : "";
    }
    *plen = 0;
    if (form && has_attr(form, fallback)) {
        v = attr_of(form, fallback, plen);
        return v ? v : "";
    }
    return NULL;
}

static const char *submitter_attr(JSContext *ctx, JSValueConst submitter, lxb_dom_element_t *form,
                                  const char *own, const char *fallback, size_t *plen)
{
    return submitter_attr_from(ctx, submitter, form, own, fallback, plen, NULL, NULL);
}

/* §4.10.19.6's `method`/`formmethod` enumerated attribute: `get`, `post` and `dialog`, with the GET state as
   both the missing value default and the invalid value default. `formmethod` has NO missing value default, which
   is what makes an absent one fall through to the form's attribute rather than straight to GET — the lookup
   above is that fall-through. */
enum { FORM_METHOD_GET = 0, FORM_METHOD_POST, FORM_METHOD_DIALOG };

/* §4.10.19.6's table, in the section's own order — ONE table for both spellings, which is what the section
   states ("The method and formmethod content attributes are enumerated attributes with the following keywords
   and states"). It is exported through html_form.h because §2.6.1's `form.method`, `input.formMethod` and
   `button.formMethod` are limited-to-only-known-values reflections and must answer with a CANONICAL KEYWORD;
   before there was a kind for that they mirrored the attribute's raw bytes, so `<form method="POST">.method`
   read "POST" where §2.6.1 answers "post" and `method="bogus"` read the word instead of "get". */
static const EnumeratedKeyword FORM_METHOD_KEYWORDS[] = {
    { "get",    FORM_METHOD_GET },
    { "post",   FORM_METHOD_POST },
    { "dialog", FORM_METHOD_DIALOG },
    { NULL,     0 }
};

const EnumeratedAttribute HTML_FORM_METHOD_ATTRIBUTE = {
    FORM_METHOD_KEYWORDS, FORM_METHOD_GET, FORM_METHOD_GET, FORM_METHOD_GET
};
/* "The formmethod attribute has no missing value default, and its invalid value default is the GET state." */
const EnumeratedAttribute HTML_FORM_FORMMETHOD_ATTRIBUTE = {
    FORM_METHOD_KEYWORDS, ENUMERATED_NO_STATE, FORM_METHOD_GET, FORM_METHOD_GET
};

/* §2.3.3's steps 2 to 5 over a value the caller has ALREADY resolved. The submitter lookup above is
   §4.10.19.6's own fall-through ("if the element is a submit button and has a formmethod attribute, then the
   element's method is that attribute's state; otherwise, it is the form owner's method attribute's state"), so
   by the time a value reaches here the choice between the two attributes has been made and only the keyword
   match is left — which is why this is the value-shaped half of §2.3.3 and not enumerated_attribute_state.
   AN ABSENT ATTRIBUTE AND A PRESENT EMPTY ONE ARRIVE THE SAME WAY here (lexbor stores both as a NULL value with
   a zero length), and for these two definitions that is not a distinction to preserve: `method` and `enctype`
   declare no empty value default, and their missing and invalid value defaults are the same state, so all
   three positions hold one answer. A definition whose three positions differ must not be resolved through this
   function, which is what the assert says. */
static int form_value_state(const EnumeratedAttribute *def, const char *v, size_t len)
{
    int i;

    DCHECK(def->missing == def->empty && def->empty == def->invalid,
           "§4.10.19.6's submitter fall-through resolved a value for an enumerated attribute whose three "
           "special states are not one state — this path cannot tell an absent attribute from a present empty "
           "one, so such a definition has to be decided from the ELEMENT (enumerated_attribute_state) rather "
           "than from the value the fall-through returned");
    for (i = 0; def->keywords[i].keyword; i++)
        if (enumerated_attribute_keyword_match(def->keywords[i].keyword, v, len)) return def->keywords[i].state;
    return def->invalid;
}

static int form_method_state(JSContext *ctx, JSValueConst submitter, lxb_dom_element_t *form)
{
    size_t len = 0;
    const char *v = submitter_attr(ctx, submitter, form, "formmethod", "method", &len);

    return form_value_state(&HTML_FORM_METHOD_ATTRIBUTE, v, len);
}

/* §4.10.19.6's `enctype`/`formenctype`, the same shape: three keywords, with the urlencoded state as both
   defaults. It is what step 26's "Submit as entity body" switches on, and the one thing about a POST an @H
   record can carry without a body: its CONTENT TYPE. */
enum { FORM_ENCTYPE_URLENCODED = 0, FORM_ENCTYPE_MULTIPART, FORM_ENCTYPE_TEXT };

/* §4.10.19.6's second table. The keywords ARE the MIME types, which is why the reflected `form.enctype` of a
   `<form enctype="MULTIPART/FORM-DATA">` is the lowercase spelling and not the author's — §2.3.3's match is
   ASCII case-insensitive and §2.6.1's getter hands back the canonical keyword. */
static const EnumeratedKeyword FORM_ENCTYPE_KEYWORDS[] = {
    { "application/x-www-form-urlencoded", FORM_ENCTYPE_URLENCODED },
    { "multipart/form-data",               FORM_ENCTYPE_MULTIPART },
    { "text/plain",                        FORM_ENCTYPE_TEXT },
    { NULL,                                0 }
};

const EnumeratedAttribute HTML_FORM_ENCTYPE_ATTRIBUTE = {
    FORM_ENCTYPE_KEYWORDS, FORM_ENCTYPE_URLENCODED, FORM_ENCTYPE_URLENCODED, FORM_ENCTYPE_URLENCODED
};
/* "The formenctype attribute has no missing value default, and its invalid value default is the
   application/x-www-form-urlencoded state." */
const EnumeratedAttribute HTML_FORM_FORMENCTYPE_ATTRIBUTE = {
    FORM_ENCTYPE_KEYWORDS, ENUMERATED_NO_STATE, FORM_ENCTYPE_URLENCODED, FORM_ENCTYPE_URLENCODED
};

static int form_enctype_state(JSContext *ctx, JSValueConst submitter, lxb_dom_element_t *form)
{
    size_t len = 0;
    const char *v = submitter_attr(ctx, submitter, form, "formenctype", "enctype", &len);

    return form_value_state(&HTML_FORM_ENCTYPE_ATTRIBUTE, v, len);
}

static const char *form_enctype_mime(int state)
{
    /* §4.10.22.3's "Submit as entity body" names the mimeType per enctype. The multipart one is stated as the
       concatenation of `multipart/form-data; boundary=` and the boundary §4.10.22.8's encoder GENERATES, and
       this surface records a request rather than encoding a body — so what is recorded is the type the form's
       own attribute names, which is the whole of what an @H record can say about it. */
    return state == FORM_ENCTYPE_MULTIPART ? "multipart/form-data"
         : state == FORM_ENCTYPE_TEXT      ? "text/plain"
                                           : "application/x-www-form-urlencoded";
}

/* §4.10.19.6: "The NO-VALIDATE STATE of an element is true if the element is a submit button and the element's
   `formnovalidate` attribute is present, or if the element's form owner's `novalidate` attribute is present,
   and false otherwise." It is a boolean-attribute PRESENCE question, so it is not the lookup above (which
   answers with a value and would read an empty `formnovalidate=""` as absent). */
static bool form_no_validate(JSContext *ctx, JSValueConst submitter, lxb_dom_element_t *form)
{
    lxb_dom_element_t *el = form_elem_of(submitter);

    if (el && html_form_is_submit_button(ctx, submitter) && has_attr(el, "formnovalidate")) return true;
    return has_attr(form, "novalidate");
}

/* §4.10.22.3 steps 18-20. THE ALGORITHM IS §4.2.3's AND IT IS CALLED, NOT RESTATED — what is left here is the
 * two steps that belong to a form: "Let formTarget be null. If the submitter element is a submit button and it
 * has a `formtarget` attribute, then set formTarget to the formtarget attribute value" (steps 18-19), and then
 * step 20 hands that, with the submitter's FORM OWNER, to get an element's target.
 *
 * THE THREE NUMBERS ABOVE WERE 16-18, 16-17 AND 18, AND ALL THREE WERE TWO LOW — steps 16 and 17 are "let
 * scheme be the scheme of parsed action" and "let enctype be the submitter element's enctype", which this
 * component does not touch. It is CLAUDE.md's cluster shape: the drift was uniform, so every member of it
 * looked consistent with every other and a reader spot-checking one found nothing wrong. Counted with list
 * depth tracked, §4.10.22.3 has 26 top-level steps and its LAST is the table, which is the fixed point the
 * whole cluster is anchored against.
 *
 * WHAT WAS HERE WAS A SECOND COPY, AND IT DISAGREED WITH THE FIRST IN BOTH DIRECTIONS. It walked for a
 * `<base target>` where core/html/hyperlink.c did not look for one at all, and neither ran §4.2.3 step 2's
 * dangling-markup reset — so `<form target>` and `<a target>` answered two different questions and both
 * honoured a name a browser refuses. The walk moved to core/html/html_base_element.c, which is where §4.2.3 is
 * and where the `<base>` half of this engine already lives.
 *
 * THE FALL-THROUGH IS NOT submitter_attr's. That helper answers own-attribute-then-form-attribute as ONE
 * lookup, which is right for `formmethod`/`method` and wrong here: §4.2.3 step 1 consults the FORM's `target`
 * only when formTarget is null, and then a `<base target>` only when the form has none — three levels, and the
 * middle one is inside the algorithm rather than in front of it. */
static const char *form_element_target(JSContext *ctx, JSValueConst submitter, lxb_dom_node_t *form_node,
                                       size_t *plen)
{
    lxb_dom_element_t *button = html_form_is_submit_button(ctx, submitter) ? form_elem_of(submitter) : NULL;
    const char *form_target = NULL;
    size_t ft_len = 0;

    /* Steps 18-19: PRESENCE on the submit button, so `formtarget=""` is an explicit empty target that stops the
       form's own attribute being consulted — the same reason submitter_attr_from asks §4.9's list. */
    if (button && has_attr(button, "formtarget")) {
        form_target = attr_of(button, "formtarget", &ft_len);
        if (!form_target) { form_target = ""; ft_len = 0; }
    }
    return html_base_element_get_target(form_node, form_target, ft_len, plen);   /* step 20 */
}

/* HTML §7.3.1.7 "Navigable target names"' RULES FOR CHOOSING A NAVIGABLE, for the only answer this engine can
   act in: `_self` and the empty string both choose the navigable the form is already in, which is this
   document. Every other target — a keyword or a name — chooses one this engine has not computed, because
   §4.10.22.3 steps 18-23 exist for a navigation and the recording rows never needed a navigable.
   (The section was cited as "§7.1", which is "Browsing the web"'s parent in no edition that numbers these
   rules; core/frame/navigable.h carries the same algorithm under the right number.)
   NAMED RESIDUAL. What is not covered: `_parent` and `_top`, which §7.3.1.7 steps 5 and 6 ALSO answer with the
   current navigable when it has no parent and is itself the top-level traversable — the ordinary case for a
   document that is not framed. What the next diff builds: a predicate over this navigable's parent, so the two
   keywords take the same arm as `_self` where they denote the same navigable. How its absence shows: a
   top-level document's `<form action="javascript:…" target="_top">` aborts at the crash below where a browser
   evaluates the URL in this very document. */
static bool form_target_is_self(const char *t, size_t len)
{
    return !t || len == 0 || ascii_ci_is(t, len, "_self");
}

/* §4.6.5 Following hyperlinks' CANNOT NAVIGATE, which steps 1, 5.9 and 9 each ask: "An element element cannot
   navigate if any of the following are true: element's node document is not fully active; or element is not an
   a element and is not connected." A form is not an `a`, so both clauses apply to it — and the reason the spec
   asks three times is that the page's code runs in between and can detach the form or its document, which is
   exactly what this machine's stages park across. */
static bool form_cannot_navigate(JSContext *ctx, JSValueConst form)
{
    return !document_fully_active(ctx) || !node_is_connected(node_of(form));
}

/* §4.10.22.3 step 4's condition, "form document's active sandboxing flag set has its SANDBOXED FORMS BROWSING
   CONTEXT FLAG set" — the flag `<iframe sandbox>` sets and `allow-forms` clears, and the step that makes a
   sandboxed form submission return with the form never submitted. */
static bool form_document_sandboxes_forms(JSContext *ctx)
{
    return (document_active_sandbox_flags(ctx) & SANDBOX_FORMS) != 0;
}

/* §4.10.21's CONSTRAINT VALIDATION belongs to constraint_validation.c — §4.10.21.1's ten validity states are a
   question about an ELEMENT and this file's only interest in them is step 5.4's verdict. What used to stand here
   was the shape of that verdict with no states behind it: a candidacy test, and a crash for every control that
   carried a constraint attribute. */

/* ---- §4.10.22.3's own state: the FIRING SUBMISSION EVENTS boolean --------------------------------------------
 *
 * "Each form element has a firing submission events boolean, initially false." It is what steps 5.1 and 5.2 make
 * step 5 non-reentrant with: a `submit` handler that calls `requestSubmit()` on the same form gets step 5.1's
 * return rather than a second event. Held as an own slot on the form's wrapper under a Symbol this file minted
 * and never published — so it is per-flow for free (a slot written as a property write is captured by the COW
 * delta), which the flag has to be: two forked arms each submitting the same form each have their own. */
static JSValue g_firing_key = JS_UNDEFINED;
static JSAtom  g_atom_firing = JS_ATOM_NULL;

static bool form_firing_events(JSContext *ctx, JSValueConst form)
{
    JSValue v;
    bool b;

    DCHECK(g_atom_firing != JS_ATOM_NULL,
           "§4.10.22.3 step 5.1 asked before html_form_declare minted the firing-submission-events key");
    if (!JS_IsObject(form)) return false;
    if (JS_GetOwnSlot(ctx, &v, form, g_atom_firing) <= 0) return false;
    b = JS_ToBool(ctx, v);
    JS_FreeValue(ctx, v);
    return b;
}

/* CONFIGURABLE AND WRITABLE for the reason the form-owner slot is: it is written twice per submission, and a
   slot defined with no flags makes the second write a silent no-op. */
static void form_firing_set(JSContext *ctx, JSValueConst form, bool on)
{
    if (!JS_IsObject(form)) return;
    JS_DefinePropertyValue(ctx, (JSValue)form, g_atom_firing, JS_NewBool(ctx, on),
                           JS_PROP_CONFIGURABLE | JS_PROP_WRITABLE);
}

/* §4.10.22.5's encoding, a name the registry knows, as its Encoding §4.2 id. */
static int submit_encoding(const char *encoding)
{
    int enc = encoding_lookup(encoding, strlen(encoding));

    DCHECK(enc >= 0 && encoding_output_encoding(enc) == enc,
           "a form submission's encoding is not an output encoding §4.10.22.5 selects");
    return enc;
}

/* §4.10.22.6 "converting an entry list to a list of name-value pairs" followed by URL §5.2's urlencoded
   serializer. An entry list holding an unknown is a record's display: each concolic value contributes its
   shape rather than being percent-encoded into an invention, the rule endpoint_record applies to a concolic URL. */
static void fb_pairs(JSContext *ctx, FormBuf *b, JSValueConst entries, const char *encoding)
{
    int i, n = form_data_entry_count(entries);

    if (!form_data_holds_unknown(entries)) {
        UrlEncodedList pairs = { 0 };
        size_t qn = 0;
        char *q;

        form_data_name_value_pairs(ctx, entries, &pairs);
        q = url_encoded_serialize(&pairs, submit_encoding(encoding), &qn);
        CHECK(q != NULL, "form: OOM serializing a submission's entries");
        fb_add(b, q, qn);
        free(q);
        url_encoded_list_free(&pairs);
        return;
    }

    for (i = 0; i < n; i++) {
        size_t nlen = 0;
        const char *name = form_data_entry_name(entries, i, &nlen);

        if (i) fb_str(b, "&");
        fb_add(b, name, nlen);
        fb_str(b, "=");
        fb_value(ctx, b, form_data_entry_value(entries, i));
    }
}

/* §4.10.22.9's TEXT/PLAIN ENCODING ALGORITHM, which "Mail as body" runs for a `text/plain` form: for each pair,
   the name, U+003D, the value, and a CRLF. It shares fb_value's rule for a concolic entry for the same reason
   §4.10.22.7's serializer does — a shape is what the value is known to be, and percent-encoding one would
   invent bytes. */
static void fb_text_plain(JSContext *ctx, FormBuf *b, JSValueConst entries)
{
    int i, n = form_data_entry_count(entries);

    for (i = 0; i < n; i++) {
        size_t nlen = 0;
        const char *name = form_data_entry_name(entries, i, &nlen);

        fb_add(b, name, nlen);
        fb_str(b, "=");
        fb_value(ctx, b, form_data_entry_value(entries, i));
        fb_str(b, "\r\n");
    }
}

/* The request an http(s) submission's planned navigation would make, put on the @H surface where this run cannot
   make it (submit_navigate_http names the cases). An entry list holding an unknown is in the URL's query: a
   concolic entry contributes its shape (fb_value), so the record states where the value came from, which bytes
   could not. `body` is a POST's computed entity body of `body_n` bytes, or NULL. */
static void submit_record_unnavigated(JSContext *ctx, UrlRecord *action, int method, int enctype, const char *body,
                                      size_t body_n)
{
    EndpointHeader ct;
    EndpointBody eb = { form_enctype_mime(enctype), body, body_n, EPB_SENT, NULL, 0, NULL };
    char *serialized;
    JSValue url;

    serialized = url_serialize(action, /*exclude_fragment*/ false);
    CHECK(serialized != NULL, "form: OOM serializing a submission's action URL");
    url = JS_NewString(ctx, serialized);
    CHECK(!JS_IsException(url), "form: OOM recording a submission's action URL");
    if (method == FORM_METHOD_POST) {
        ct.name = "Content-Type";
        ct.value = form_enctype_mime(enctype);
        ct.root = NULL;   /* the form's enctype, bytes this engine wrote */
        endpoint_record(ctx, "POST", url, &ct, 1, body ? &eb : NULL, engine_prov_of_running_path(),
                        engine_driven_of_running_path(), EPD_FORM_SUBMIT, FETCH_CREDENTIALS_UNPLACED);
    } else {
        endpoint_record(ctx, "GET", url, NULL, 0, NULL, engine_prov_of_running_path(), engine_driven_of_running_path(), EPD_FORM_SUBMIT, FETCH_CREDENTIALS_UNPLACED);
    }
    JS_FreeValue(ctx, url);
    free(serialized);
}

/* ---- §4.10.22.3's PLANNED NAVIGATION ---------------------------------------------------------------------------
 *
 * "Each form element has a planned navigation, which is either null or a task." Held as an own slot on the form's
 * wrapper under a Symbol this file minted, holding the queued task's handle; an undefined slot is null. A slot
 * written as a property write is captured by the COW delta, so each flow has its own, as its task queue is. */
static JSValue g_planned_key = JS_UNDEFINED;
static JSAtom  g_atom_planned = JS_ATOM_NULL;
static int     g_plan_stepid = -1;

static void form_planned_set(JSContext *ctx, JSValueConst form, JSValue v)
{
    DCHECK(g_atom_planned != JS_ATOM_NULL, "a planned navigation was written before html_form_declare minted its key");
    JS_DefinePropertyValue(ctx, (JSValue)form, g_atom_planned, v, JS_PROP_CONFIGURABLE | JS_PROP_WRITABLE);
}

/* The queued task's steps, plan to navigate step 4: "Set the form's planned navigation to null. Navigate
   targetNavigable to url using the form element's node document, with historyHandling …, userInvolvement …,
   sourceElement set to submitter, referrerPolicy set to referrerPolicy, documentResource set to postResource …".
   Arguments: the form, targetNavigable's WindowProxy, the serialized url, referrerPolicy, postResource as
   [ArrayBuffer body, content-type] or JS_NULL, the submitter, the entry list and the userInvolvement. The navigate runs §7.4.2.2's cross-document
   navigate event (navigable.h's navigate record), so the task rests across the page's `navigate` listeners.
   userInvolvement is "none" for `submit()` and `requestSubmit()`, which Chrome 155 reports as `userInitiated` false,
   and "activation" for a submit button's activation behaviour, which Chrome 155.0.8059.84 reports as true even for
   a script `click()` (measured headless: `<button>`, `<input type=submit>` and `<input type=image>` in a form).
   Named residual. Not covered: CSP §4.2.4's navigation check, which §7.4.5 runs for a navigation whose
   cspNavigationType is "form-submission". Next diff builds: that check at the load, with the navigation type the
   form states. Absence shows as: a CSP `form-action` not blocking a submission. */
#define PLAN_STAGES(X) \
    X(PLAN_NAVIGATE, "HTML §4.10.22.3 Form submission algorithm, plan to navigate step 4 (the queued element " \
                     "task: set the form's planned navigation to null and navigate targetNavigable to url)") \
    X(PLAN_EVENT,    "HTML §7.4.2.2 navigate's cross-document navigate event, then the load")
enum { PLAN_STAGES(JS_STEP_STAGE_ENUM) };
static const char *const plan_steps[] = { PLAN_STAGES(JS_STEP_STAGE_LABEL) NULL };

typedef struct {
    JSStepHdr hdr;   /* FIRST — the driver writes the def and the operand bounds through it */
    uint8_t started;
    NavigableNavigateWork nav;
} PlanTask;

static int plan_step(JSContext *ctx, void *stp, JSValue cb_result, JSValue **out_cb, int *out_argc)
{
    PlanTask *s = stp;
    JSValueConst form = step_arg(&s->hdr, 0), target = step_arg(&s->hdr, 1);
    const char *url, *refpol, *handling;
    JSValue r = JS_UNDEFINED;
    bool owed;
    int rc, involvement = 0;

    STEP_DISPATCH(PLAN_STAGES, s->hdr.stage, s->hdr.def->algorithm, JS_STEP_ABRUPT);

    STEP_ARM(PLAN_NAVIGATE);
    JS_FreeValue(ctx, cb_result);
    s->started = 1;
    navigable_navigate_start(&s->nav);
    DCHECK(window_proxy_is(target) && JS_IsString(step_arg(&s->hdr, 2)) && JS_IsString(step_arg(&s->hdr, 3)) &&
           (JS_IsNull(step_arg(&s->hdr, 4)) || JS_IsArray(step_arg(&s->hdr, 4))) && JS_IsObject(step_arg(&s->hdr, 5)) &&
           JS_IsNumber(step_arg(&s->hdr, 7)),
           "a form's planned navigation was queued without targetNavigable, its url, its referrer policy, its "
           "postResource, its submitter or its userInvolvement — submit_plan_navigation writes all eight arguments");
    if (JS_ToInt32(ctx, &involvement, step_arg(&s->hdr, 7)) != 0) return JS_STEP_ABRUPT;
    form_planned_set(ctx, form, JS_UNDEFINED);                                  /* step 4.1 */
    /* Steps 24-25's historyHandling: "replace" when the form document is targetNavigable's active document and
       has not yet completely loaded, else "auto". */
    handling = JS_VALUE_GET_PTR(target) == JS_VALUE_GET_PTR(document_window_proxy(ctx)) &&
               !document_completely_loaded(ctx) ? "replace" : "auto";
    url = JS_ToCString(ctx, step_arg(&s->hdr, 2));
    refpol = JS_ToCString(ctx, step_arg(&s->hdr, 3));
    CHECK(url != NULL && refpol != NULL, "form: OOM reading a planned navigation's url");
    if (JS_IsArray(step_arg(&s->hdr, 4))) {
        JSValue pb = JS_GetPropertyUint32(ctx, step_arg(&s->hdr, 4), 0);
        JSValue pt = JS_GetPropertyUint32(ctx, step_arg(&s->hdr, 4), 1);
        const char *ctype = JS_ToCString(ctx, pt);
        PostResource post = { NULL, 0, ctype };

        post.body = JS_GetArrayBuffer(ctx, &post.body_len, pb);
        DCHECK(JS_IsString(pt) && (post.body != NULL || post.body_len == 0),
               "a planned navigation's postResource is not the [ArrayBuffer, content-type] pair it was queued with");
        CHECK(ctype != NULL, "form: OOM reading a planned navigation's request content-type");
        owed = navigable_navigate_begin(ctx, &s->nav, target, url, /*documentResource*/ NULL, &post, refpol,
                                        handling,                                                /* step 4.2 */
                                        (UserNavigationInvolvement)involvement, step_arg(&s->hdr, 5),
                                        step_arg(&s->hdr, 6),
                                        /*exceptionsEnabled*/ false, &r);
        JS_FreeCString(ctx, ctype);
        JS_FreeValue(ctx, pt);
        JS_FreeValue(ctx, pb);
    } else {
        owed = navigable_navigate_begin(ctx, &s->nav, target, url, /*documentResource*/ NULL, /*post*/ NULL,
                                        refpol, handling,                                        /* step 4.2 */
                                        (UserNavigationInvolvement)involvement, step_arg(&s->hdr, 5),
                                        step_arg(&s->hdr, 6),
                                        /*exceptionsEnabled*/ false, &r);
    }
    JS_FreeCString(ctx, refpol);
    JS_FreeCString(ctx, url);
    if (owed) {
        STEP_GOTO(s->hdr.stage, PLAN_EVENT, NULL);
        return JS_STEP_YIELD;
    }
    /* The url is the serialization of a parse, so HTML §7.4 "Navigation and session history"'s SyntaxError arm
       cannot answer it. */
    DCHECK(window_proxy_is(r) || JS_IsNull(r),
           "a form's planned navigation to a serialized URL was answered as unparsable");
    JS_FreeValue(ctx, r);
    return JS_STEP_DONE;

    STEP_ARM(PLAN_EVENT);
    rc = navigable_navigate_run(ctx, &s->hdr, &s->nav, cb_result, out_cb, out_argc, &r);
    if (rc != 0) return rc;
    JS_FreeValue(ctx, r);
    return JS_STEP_DONE;
}

/* The task's state owns nothing: its five operands are the call's arguments, held by the driver. */
static void plan_visit(JSContext *ctx, void *stp, JSStepVisit *v)
{
    PlanTask *s = stp;

    if (s->started) navigable_navigate_visit(ctx, &s->nav, v);
}

static const JSTrampStepDef plan_def = {
    sizeof(PlanTask), plan_step, NULL, 0, .visit = plan_visit,
    .algorithm = "HTML §4.10.22.3 Form submission algorithm — plan to navigate's queued element task",
    .steps = plan_steps,
    .host_steps = 1   /* minted only as a queued task's callee */
};

/* PLAN TO NAVIGATE, steps 1-5: the referrer policy, the replacement of a planned navigation still queued, and the
   element task on the DOM manipulation task source. `form` is the form's wrapper, `target` targetNavigable's
   WindowProxy (borrowed), `url` the serialized parsed action, and `body` of `body_n` bytes with `mime` the POST
   resource's request body and content-type, or NULL for none, and `entry_list` the FormData holding the
   submission's entry list, which step 4.2 passes as formDataEntryList (all borrowed). */
static void submit_plan_navigation(JSContext *ctx, JSValueConst form, JSValueConst target, const char *url,
                                   const char *body, size_t body_n, const char *mime, JSValueConst submitter,
                                   JSValueConst entry_list, UserNavigationInvolvement involvement)
{
    JSValueConst argv[8];
    JSValue fn, planned, urlv, refv, postv = JS_NULL;
    JSTaskHandle handle;
    uint64_t h;

    DCHECK(g_plan_stepid >= 0, "a planned navigation was queued before html_form_declare registered its task");
    /* Steps 1-2: the empty string, or "no-referrer" when the form's link types include `noreferrer`. */
    refv = JS_NewString(ctx, hyperlink_link_types_include(ctx, form, "noreferrer") ? "no-referrer" : "");
    /* Step 3: a planned navigation still standing is removed from its task queue. The removal answers 0 when
       that task has already run, which is the standard's own no-op. */
    if (JS_GetOwnSlot(ctx, &planned, form, g_atom_planned) > 0) {
        if (!JS_IsUndefined(planned)) {
            DCHECK(JS_IsBigInt(planned), "a form's planned navigation slot holds something that is not a task "
                                         "handle — form_planned_set writes a handle or undefined");
            JS_ToBigUint64(ctx, &h, planned);
            JS_RemoveQueuedTask(JS_GetRuntime(ctx), (JSTaskHandle)h);
        }
        JS_FreeValue(ctx, planned);
    }
    /* Step 4. The callee is minted in the form's realm, which is the element task's document. */
    fn = JS_NewCFunction2(ctx, NULL, "plannedNavigation", 8, JS_CFUNC_step, g_plan_stepid);
    urlv = JS_NewString(ctx, url);
    CHECK(!JS_IsException(fn) && !JS_IsException(urlv) && !JS_IsException(refv),
          "form: OOM queueing a planned navigation");
    DCHECK((body == NULL) == (mime == NULL), "a planned navigation's POST resource names a body without a "
                                             "content-type, or a content-type without a body");
    if (body) {
        JSValue pb = JS_NewArrayBufferCopy(ctx, (const uint8_t *)body, body_n), pt = JS_NewString(ctx, mime);

        postv = JS_NewArray(ctx);
        CHECK(!JS_IsException(pb) && !JS_IsException(pt) && !JS_IsException(postv),
              "form: OOM queueing a planned navigation's POST resource");
        JS_SetPropertyUint32(ctx, postv, 0, pb);
        JS_SetPropertyUint32(ctx, postv, 1, pt);
    }
    argv[0] = form;
    argv[1] = target;
    argv[2] = urlv;
    argv[3] = refv;
    argv[4] = postv;
    argv[5] = submitter;   /* step 4.2's sourceElement */
    argv[6] = entry_list;  /* step 4.2's formDataEntryList */
    argv[7] = JS_NewInt32(ctx, (int32_t)involvement);   /* step 4.2's userInvolvement */
    handle = JS_EnqueueCallTask(ctx, fn, 8, argv, TASK_SOURCE_DOM_MANIPULATION);
    form_planned_set(ctx, form, JS_NewBigUint64(ctx, (uint64_t)handle));        /* step 5 */
    JS_FreeValue(ctx, postv);
    JS_FreeValue(ctx, refv);
    JS_FreeValue(ctx, urlv);
    JS_FreeValue(ctx, fn);
}

/* §4.10.22.3's HAND-OFF TO EXTERNAL SOFTWARE — §7.4.2.3.4's navigate step for a URL "handled using a mechanism that
   does not affect targetNavigable ... because url's scheme is handled externally". The navigation ends there:
   the URL goes to whatever the platform registered for its scheme and the navigable keeps the document it had.
   IT HAS NO SCRIPTABLE RESULT, and that is the standard's answer rather than this engine's gap — "hand-off to
   external software" is user-agent-defined and defines nothing a page can observe, which is the same kind of
   answer `element.click()` gives for a UA with no user. What a page CAN observe is that its document did not
   change, and that is exactly what happens. It takes the URL because the operation does; an operation whose
   input is not passed to it is an operation nobody can later give a real handler to. */
static void form_hand_off_to_external(JSContext *ctx, const UrlRecord *action)
{
    (void)ctx;
    DCHECK(action != NULL && action->scheme != NULL,
           "a hand-off to external software was given a URL with no scheme — the SCHEME is the whole of what "
           "decided that this URL is handled externally, so a record without one cannot have reached here");
}

/* ---- §4.10.22.3 STEP 26'S TABLE ------------------------------------------------------------------------------
 *
 * "Select the appropriate row in the table below based on scheme as given by the first cell of each row. Then,
 * select the appropriate cell on that row based on method as given in the first cell of each column."
 *
 *                     GET                    POST
 *      http           Mutate action URL      Submit as entity body
 *      https          Mutate action URL      Submit as entity body
 *      ftp            Get action URL         Get action URL
 *      javascript     Get action URL         Get action URL
 *      data           Mutate action URL      Get action URL
 *      mailto         Mail with headers      Mail as body
 *
 * IT IS A TABLE HERE BECAUSE IT IS A TABLE THERE. Written as a chain of scheme comparisons, a missing row is
 * invisible — which is how five of them came to be crashes rather than behaviour — and the two columns of a row
 * end up in two different places. Written out, the shape of the standard's own answer is readable, which is
 * what decides the row it does not have (below).
 *
 * EVERY CELL ENDS IN "PLAN TO NAVIGATE". What differs between them is only what goes into the URL first: the
 * entry list as a query, the entry list as a body, nothing at all, or a mailto:'s headers or body. */
enum { CELL_MUTATE_ACTION_URL = 0, CELL_ENTITY_BODY, CELL_GET_ACTION_URL,
       CELL_MAIL_WITH_HEADERS, CELL_MAIL_AS_BODY };

static const struct { const char *scheme; uint8_t get, post; } SUBMIT_SCHEME_TABLE[] = {
    { "http",       CELL_MUTATE_ACTION_URL,   CELL_ENTITY_BODY },
    { "https",      CELL_MUTATE_ACTION_URL,   CELL_ENTITY_BODY },
    { "ftp",        CELL_GET_ACTION_URL,      CELL_GET_ACTION_URL },
    { "javascript", CELL_GET_ACTION_URL,      CELL_GET_ACTION_URL },
    { "data",       CELL_MUTATE_ACTION_URL,   CELL_GET_ACTION_URL },
    { "mailto",     CELL_MAIL_WITH_HEADERS,   CELL_MAIL_AS_BODY },
};
#define SUBMIT_SCHEME_TABLE_N ((int)(sizeof(SUBMIT_SCHEME_TABLE) / sizeof(SUBMIT_SCHEME_TABLE[0])))

/* THE ROW THE TABLE DOES NOT HAVE. "If scheme is not one of those listed in this table, then the behavior is
 * not defined by this specification. User agents should, in the absence of another specification defining this,
 * act in a manner analogous to that defined in this specification for similar schemes." That sentence is an
 * instruction to DECIDE, so this engine decides, and the decision is stated in the table rather than left as a
 * fallthrough that reads like an oversight.
 *
 * THE DECISION: `Get action URL`, in BOTH columns — the entry list is discarded and the parsed action is
 * navigated to unchanged.
 *
 * THE REASONING is the shape of the six rows above. A cell writes the entry list INTO the URL only where that
 * URL's query is defined to mean something to whatever consumes it: `http`/`https` in both columns (the query
 * IS the request's), `data:` in the GET column (a data: URL's query is part of the data), and `mailto:` through
 * two cells of its own (a mailto: query is a header list). The two schemes for which a query means nothing —
 * `ftp` and `javascript` — take `Get action URL` in BOTH columns, and an unlisted scheme is exactly that case:
 * nothing here knows what a query denotes for it. WHATWG URL makes this concrete rather than cautious — a
 * scheme outside the special set gets an OPAQUE PATH, so writing a query onto one does not merely fail to help,
 * it changes what the URL denotes. Discarding the entry list is the only cell that cannot corrupt the address,
 * and it is also the only one that does not depend on the method, which is the right property for a row chosen
 * without knowing what the scheme does. */
static int submit_cell_for(const char *scheme, int method)
{
    int i;

    DCHECK(scheme != NULL, "step 26 was asked for a row with no scheme — §4.4's parser cannot answer success "
                           "without one");
    DCHECK(method == FORM_METHOD_GET || method == FORM_METHOD_POST,
           "step 26's table has two columns and the dialog method reaches step 11's return long before it");
    for (i = 0; i < SUBMIT_SCHEME_TABLE_N; i++)
        if (strcmp(SUBMIT_SCHEME_TABLE[i].scheme, scheme) == 0)
            return method == FORM_METHOD_POST ? SUBMIT_SCHEME_TABLE[i].post : SUBMIT_SCHEME_TABLE[i].get;
    return CELL_GET_ACTION_URL;   /* the unlisted-scheme row, decided above */
}

/* WHERE THIS MACHINE RESTS — every stage at a step §4.10.22.3 names, and each boundary for a reason the step
   itself states. Two of them are the page's code (the `submit` event, and the `formdata` event inside the entry
   list) and two are walks of the PAGE's size (the user-validity walk and the constraint walk), which is the
   other thing a stage exists for: a walk as long as the document, run inside one opcode, is the
   drive-to-completion this engine has no other bound against. The entry-list sub-sequence carries its OWN
   cursor, so this machine spends one stage on the whole of §4.10.22.4. */
#define SUBMIT_STAGES(X, ENTRY_LABEL) \
    X(SUBMIT_ENTER,     ENTRY_LABEL) \
    X(SUBMIT_VALIDITY,  "HTML §4.10.22.3 step 5.3 (for each field in the list of submittable elements whose " \
                        "form owner is form, set field's user validity to true)") \
    X(SUBMIT_VALIDATE,  "HTML §4.10.22.3 step 5.4 (if the submitter element's no-validate state is false, " \
                        "interactively validate the constraints of form and examine the result)") \
    X(SUBMIT_FIRE,      "HTML §4.10.22.3 step 5.6 (fire an event named submit at form using SubmitEvent, with " \
                        "submitter initialized to submitterButton, bubbles true and cancelable true)") \
    X(SUBMIT_ENTRIES,   "HTML §4.10.22.3 step 7 (let entry list be the result of constructing the entry list " \
                        "with form, submitter and encoding)") \
    X(SUBMIT_REQUEST,   "HTML §4.10.22.3 step 26 (select the row for the action's scheme and the column for " \
                        "the method, and run that row's steps)") \
    X(SUBMIT_ACTIVATION, "HTML §4.10.22.3 step 22, §7.3.1.7 Navigable target names step 8's first option (does " \
                        "currentNavigable's active window have transient activation, the popup blocker being " \
                        "enabled)") \
    X(SUBMIT_DIALOG,    "HTML §4.10.22.3 step 11.6 (close the dialog subject with result and null) — §4.11.4's " \
                        "own algorithm, which fires `beforetoggle` at the dialog and so rests here")
enum { SUBMIT_STAGES(JS_STEP_STAGE_ENUM, "") };
/* ONE list, expanded once per ALGORITHM: the two members reach this machine at two different steps of their
   OWN, and a stage's label is the step it rests at — so the entry stage names the member that entered. */
static const char *const SUBMIT_STEPS_METHOD[] = {
    SUBMIT_STAGES(JS_STEP_STAGE_LABEL,
                  "HTML §4.10.3 submit() step 1 (submit this from this, with submitted from submit() method "
                  "set to true), through §4.10.22.3 steps 1-4")
    NULL
};
static const char *const SUBMIT_STEPS_REQUEST[] = {
    SUBMIT_STAGES(JS_STEP_STAGE_LABEL,
                  "HTML §4.10.3 requestSubmit(submitter) steps 1-3 (the submit-button and form-owner checks, "
                  "then submit this form element from submitter), through §4.10.22.3 steps 1-5.2")
    NULL
};

static const char *const SUBMIT_STEPS_ACTIVATION[] = {
    SUBMIT_STAGES(JS_STEP_STAGE_LABEL,
                  "HTML §4.10.6 The button element's activation behavior step 3 (submit element's form owner from "
                  "element with userInvolvement), through §4.10.22.3 steps 1-5.2")
    NULL
};

/* `arg`: WHICH entry ran, which IS the algorithm's own "submitted from submit() method" boolean, and for a submit
   button's activation behaviour its userInvolvement. */
enum { SUBMIT_FROM_METHOD = 0, SUBMIT_FROM_REQUEST, SUBMIT_FROM_ACTIVATION };

typedef struct JSSubmitState {
    JSStepHdr hdr;         /* FIRST — the driver writes the def and the operand bounds through it */
    uint8_t   fphase;      /* the submit-event fire request's own phase */
    uint8_t   ua_phase;    /* user_activation_transient_run's sub-sequence (step 22) */
    uint8_t   firing_set;  /* THIS run set the form's firing-submission-events, so THIS run must clear it */
    uint32_t  i;           /* the cursor of whichever per-control walk is running (steps 5.3 and 5.4) */
    JSValue   ev;          /* the SubmitEvent, minted once and held across the suspension (owned) */
    EventFireCb   cb;       /* the fire request buffer: [this, dispatch, target, event] */
    JSValue   submitter;   /* the algorithm's `submitter` — the form itself when none was given (owned) */
    /* THE FORM, held by this machine even though the header already carries it as the receiver — because the
       shared teardown RELEASES `this_val` before a definition's own fini runs, and an abandoned run has to
       clear step 5.2's flag off the form after that point. The same reason §4.10.22.4's run holds one. */
    JSValue   form;
    JSValue   controls;    /* the walk's list of submittable elements, held across its yields (owned) */
    JSValue   entry_list;  /* step 7's entry list, held from step 8 to step 26 (owned) */
    /* Step 6's PICKED ENCODING, latched at the moment step 6 runs rather than re-read on every resume: a
       `formdata` handler can write `accept-charset`, and a re-read would hand the second half of one entry
       list an encoding the first half never saw. A static string from §4.10.22.5's table, owned by nobody. */
    const char *encoding;
    FormEntryListRun entries;        /* §4.10.22.4's own cursor, held across its `formdata` dispatch */
    /* §4.10.21.2's own cursor, held across its `invalid` dispatches and its pattern matches. NULL until step
       5.4 starts one, which is also the state a `novalidate` form's run is left in. */
    ConstraintValidationRun *validation;
    /* STEP 11'S TWO ANSWERS, LATCHED WHERE THE STEPS COMPUTE THEM AND CARRIED INTO §4.11.4 — not re-derived on
       each resume. Step 11.2's `subject` is the form's nearest ancestor `dialog` AT STEP 11, and step 11.4/11.5's
       `result` is the submitter's selected coordinate or optional value AT STEP 11; the close fires
       `beforetoggle` at the dialog, so the page's code runs in the middle and can move the form out of the
       dialog or rewrite the submitter's `value`. An operation that becomes a work item takes its inputs with
       it, and reading either back afterwards would answer with a real value belonging to the wrong moment. */
    JSValue   dialog_subject;   /* step 11.2's nearest ancestor dialog element (owned) */
    JSValue   dialog_result;    /* steps 11.3-11.5's result: JS_NULL or a string (owned) */
    /* §4.11.4's own run, held across its `beforetoggle` dispatch. NULL until step 11.6 starts one. */
    DialogCloseRun *closing;
} JSSubmitState;

/* The submission's userInvolvement, which plan to navigate step 4 hands §7.4.2.2: "activation" for a submit
   button's activation behaviour, "none" for the two methods. */
static UserNavigationInvolvement submit_involvement(const JSSubmitState *s)
{
    return s->hdr.arg == SUBMIT_FROM_ACTIVATION ? USER_NAVIGATION_INVOLVEMENT_ACTIVATION
                                                : USER_NAVIGATION_INVOLVEMENT_NONE;
}

static void js_submit_visit(JSContext *ctx, void *st, JSStepVisit *v)
{
    JSSubmitState *s = st;
    int k;

    v->val(ctx, &s->ev);
    v->val(ctx, &s->submitter);
    v->val(ctx, &s->form);
    v->val(ctx, &s->controls);
    v->val(ctx, &s->entry_list);
    v->val(ctx, &s->dialog_subject);
    v->val(ctx, &s->dialog_result);
    STEP_CB_FOREACH(s->cb, k)
        v->val(ctx, &s->cb[k]);
    form_entry_list_visit(ctx, &s->entries, v);
    constraint_validation_visit(ctx, &s->validation, v);
    html_dialog_close_visit(ctx, &s->closing, v);
}

static JSValue js_submit_fini(JSContext *ctx, void *st, bool take_result)
{
    JSSubmitState *s = st;

    (void)take_result;
    /* THE TWO FLAGS, WHICH ARE ALL THIS OWNS BESIDE ITS DECLARATION. Step 5.7 clears the firing flag on every
       path THROUGH the algorithm; an ABANDONED run — a flow dropped inside the `submit` dispatch, or one whose
       handler threw — has to clear it too, or the form can never fire a submission event again. §4.10.22.4's
       constructing-entry-list flag is the same obligation, which is why the entry-list record is UNLOCKED here
       and its references left to js_submit_visit. Everything else the state holds — the form, the event, the
       submitter, both control lists, the dialog pair, the fire request, and the validation and dialog-close
       runs — is named by that declaration and released through it. */
    if (s->firing_set) {
        form_firing_set(ctx, s->form, false);
        s->firing_set = 0;
    }
    form_entry_list_unlock(ctx, &s->entries);
    return JS_UNDEFINED;   /* both members return undefined whatever the handlers did */
}

/* The list both of step 5's walks are over — §4.10.22.3 step 5.3's and §4.10.21.2 step 1's, which are the same
   sentence. Built at the walk's first entry and released at its last, so the two walks are two READS of the
   tree: the page's code runs between them the moment §4.10.21.2 step 5's `invalid` fire exists. */
static uint32_t submit_walk_list(JSContext *ctx, JSSubmitState *s)
{
    if (JS_IsUndefined(s->controls)) {
        s->controls = html_form_submittable_controls(ctx, s->hdr.this_val);
        s->i = 0;
    }
    return js_array_len(ctx, s->controls);
}

static void submit_walk_end(JSContext *ctx, JSSubmitState *s, int next_stage)
{
    JS_FreeValue(ctx, s->controls);
    s->controls = JS_UNDEFINED;
    s->i = 0;
    s->hdr.stage = (uint16_t)next_stage;
}

/* STEP 11'S RESULT, computed where step 11 computes it: "if submitter is an input element whose type attribute
   is in the Image Button state, let (x, y) be the selected coordinate and set result to x, ',' and y;
   otherwise, if submitter is a submit button, set result to submitter's OPTIONAL VALUE". §4.10.18.1's optional
   value "largely mirrors the value but doesn't normalize to an empty string": for both `button` and
   `input type=submit` it is the `value` content attribute's value if there is one, and NULL otherwise — which
   is why `<button>` with no `value` closes the dialog without touching its `returnValue`.
   The coordinate is (0, 0) for the reason §4.10.22.4 step 5.2 states once: §4.10.5.1.19 initialises it there and
   only a user activating the control while selecting a point ever moves it. Answers JS_NULL or a string. */
static JSValue submit_dialog_result(JSContext *ctx, JSValueConst submitter)
{
    lxb_dom_element_t *el = form_elem_of(submitter);
    lxb_dom_node_t *n = node_of(submitter);
    size_t vlen = 0;
    const char *v;

    if (!el) return JS_NULL;
    if (html_form_input_state(n) == INPUT_STATE_IMAGE)
        return JS_NewString(ctx, "0,0");                            /* step 11.4 */
    if (!html_form_is_submit_button(ctx, submitter)) return JS_NULL;
    /* Step 11.5, and PRESENCE decides it: the optional value is null only when there is no `value` attribute at
       all, so `<button value="">` closes the dialog with the empty string and clears its `returnValue`, which
       is a different outcome from `<button>` leaving the previous one standing. */
    if (!has_attr(el, "value")) return JS_NULL;
    v = attr_of(el, "value", &vlen);
    return JS_NewStringLen(ctx, v ? v : "", v ? vlen : 0);
}

/* STEP 26'S CELL, performed: what this row puts into the parsed action before it plans to navigate. */
static void submit_run_cell(JSContext *ctx, JSSubmitState *s, UrlRecord *parsed, int cell, int method,
                            int enctype)
{
    FormBuf b = { 0 };

    switch (cell) {
    case CELL_MUTATE_ACTION_URL:
        /* "Let pairs be … converting to a list of name-value pairs with entry list; let query be … the
           urlencoded serializer with pairs and encoding; SET parsed action's query component to query." A
           REPLACEMENT and not an append — a form whose action already carries one (`/search?v=2`) submits to
           `/search?<the entries>`, and an append produces a URL with two `?` in it. */
        fb_pairs(ctx, &b, s->entry_list, s->encoding);
        url_member_set(parsed, URL_SEARCH, b.s ? b.s : "", b.n);
        break;
    case CELL_ENTITY_BODY:
        DCHECK(method == FORM_METHOD_POST,
               "§4.10.22.3's Submit as entity body asserts the method is POST, and the table only reaches it "
               "from the POST column");
        /* The cell leaves the URL alone: the entries become the POST resource's body (submit_entity_body). An
           entry list holding an unknown has no body to send, and its record (submit_record_unnavigated) states
           the entries' shapes in the query, beside the method and the Content-Type that say where they travel. */
        if (form_data_holds_unknown(s->entry_list)) {
            fb_pairs(ctx, &b, s->entry_list, s->encoding);
            url_member_set(parsed, URL_SEARCH, b.s ? b.s : "", b.n);
        }
        break;
    case CELL_GET_ACTION_URL:
        break;   /* "Plan to navigate to parsed action. Entry list is discarded." */
    case CELL_MAIL_WITH_HEADERS: {
        /* "…let headers be the urlencoded serializer with pairs and encoding; REPLACE occurrences of U+002B
           PLUS SIGN in headers with the string `%20`; set parsed action's query to headers." The replacement is
           the whole point of the cell: a mailto: query is a HEADER LIST, and `+` in a header value is a plus
           sign rather than the space the urlencoded form makes it. */
        size_t i;

        fb_pairs(ctx, &b, s->entry_list, s->encoding);
        {
            FormBuf h = { 0 };

            for (i = 0; i < b.n; i++) {
                if (b.s[i] == '+') fb_str(&h, "%20");
                else fb_add(&h, b.s + i, 1);
            }
            url_member_set(parsed, URL_SEARCH, h.s ? h.s : "", h.n);
            free(h.s);
        }
        break;
    }
    case CELL_MAIL_AS_BODY: {
        /* "Switch on enctype: text/plain → body is the text/plain encoding algorithm over pairs, then UTF-8
           PERCENT-ENCODE using the default encode set; otherwise → body is the urlencoded serializer. If parsed
           action's query is null, set it to the empty string; if it is not the empty string, append `&`; append
           `body=`; append body." The default encode set is the URL Standard's PATH percent-encode set, which is
           the same anchor that definition carries. */
        FormBuf q = { 0 };
        char *existing = url_member_get(parsed, URL_SEARCH);
        char *encoded = NULL;
        const char *body;
        size_t body_n;

        if (enctype == FORM_ENCTYPE_TEXT) {
            fb_text_plain(ctx, &b, s->entry_list);
            encoded = url_percent_encode(b.s ? b.s : "", b.n, URL_SET_PATH);
            CHECK(encoded != NULL, "form: OOM percent-encoding a mailto: body");
            body = encoded;
            body_n = strlen(encoded);
        } else {
            fb_pairs(ctx, &b, s->entry_list, s->encoding);
            body = b.s ? b.s : "";
            body_n = b.n;
        }
        /* url_member_get answers `search` the way the member reads it — with its leading `?` when there is a
           query and the empty string when there is none — so the `?` is dropped here and the query the
           standard is appending to is what remains. */
        if (existing && existing[0] == '?') fb_str(&q, existing + 1);
        if (q.n) fb_str(&q, "&");
        fb_str(&q, "body=");
        fb_add(&q, body, body_n);
        url_member_set(parsed, URL_SEARCH, q.s ? q.s : "", q.n);
        free(existing);
        free(encoded);
        free(q.s);
        break;
    }
    default:
        DFAIL("step 26 selected a cell §4.10.22.3's table does not have — the five behaviours below the table "
              "are the whole of it, and a sixth means the table above grew a value with no arm here");
    }
    free(b.s);
}

/* §4.10.22.3's Submit as entity body, its switch on enctype over an entry list holding no unknown: the body
   (owned, `*out_n` bytes) and its mimeType (owned, `*out_mime`). */
static char *submit_entity_body(JSContext *ctx, JSSubmitState *s, int enctype, size_t *out_n, char **out_mime)
{
    UrlEncodedList pairs = { 0 };
    FormBuf b = { 0 };
    char boundary[FORM_DATA_BOUNDARY_MAX];
    char *body;

    if (enctype == FORM_ENCTYPE_MULTIPART) {
        /* §4.10.22.8 encodes each name, value and filename with the form's encoding. */
        body = form_data_serialize_multipart(ctx, s->entry_list, submit_encoding(s->encoding), boundary, out_n);
        CHECK(body != NULL, "form: OOM encoding a multipart/form-data body");
        *out_mime = lexbor_malloc(strlen(boundary) + sizeof "multipart/form-data; boundary=");
        CHECK(*out_mime != NULL, "form: OOM naming a multipart/form-data boundary");
        sprintf(*out_mime, "multipart/form-data; boundary=%s", boundary);
        return body;
    }
    form_data_name_value_pairs(ctx, s->entry_list, &pairs);
    if (enctype == FORM_ENCTYPE_TEXT) {
        int i;

        for (i = 0; i < pairs.n; i++) {                          /* §4.10.22.9 text/plain encoding algorithm */
            fb_add(&b, pairs.e[i].name, pairs.e[i].nlen);
            fb_str(&b, "=");
            fb_add(&b, pairs.e[i].value, pairs.e[i].vlen);
            fb_str(&b, "\r\n");
        }
        /* "Set body to the result of encoding body using encoding": Encoding §6.1's encode. */
        body = encoding_encode(submit_encoding(s->encoding), b.s ? b.s : "", b.n, ENCODE_HTML, out_n);
        free(b.s);
    } else {
        /* URL §5.2 application/x-www-form-urlencoded serializing with encoding */
        body = url_encoded_serialize(&pairs, submit_encoding(s->encoding), out_n);
    }
    CHECK(body != NULL, "form: OOM encoding an entity body");
    url_encoded_list_free(&pairs);
    *out_mime = lexbor_malloc(strlen(form_enctype_mime(enctype)) + 1);
    CHECK(*out_mime != NULL, "form: OOM naming an entity body's MIME type");
    strcpy(*out_mime, form_enctype_mime(enctype));
    return body;
}

/* Steps 18-23 and plan to navigate for an http(s) action, after step 26's cell has written the entries into
   `parsed`. Steps 18-20 are form_element_target, step 21 is §4.6.5's get an element's noopener over the form, and
   step 22 is §7.3.1.7's rules, which do not read the url: steps 2-7 at SUBMIT_REQUEST, and step 8's popup blocker
   (a question over §6.4.1's transient activation, which forks) at SUBMIT_ACTIVATION, and its create after
   §6.4.2's consumption; step 23 returns when they choose no navigable. Every entry re-derives the
   arguments, which no page code can change between the stages. A noopener traversable is created at its
   destination by step 22 (navigable.h) and owes no navigate. Answers a step code.
   Named residual. Not covered: a destination holding an unknown entry, which has no bytes for §7.4.2.2 to fetch,
   so the run records the request and navigates nothing. Next diff builds: a navigation whose destination is
   concolic, the same landing hyperlink.c's §4.6.5 step 11 residual names. Absence shows as: the document a
   submission of unknown input would load contributing no @H endpoint or sink of its own. */
static int submit_navigate_http(JSContext *ctx, JSSubmitState *s, UrlRecord *parsed, int method, int enctype)
{
    JSValueConst form = s->hdr.this_val;
    WindowFeatures feat = { false, false, false };
    WindowType window_type = WINDOW_TYPE_EXISTING_OR_NONE;
    bool at_destination = false, unknown = form_data_holds_unknown(s->entry_list);
    size_t tlen = 0;
    const char *tv = form_element_target(ctx, s->submitter, node_of(form), &tlen);   /* steps 18-20 */
    char *target, *url, *body = NULL, *mime = NULL;
    size_t body_n = 0;
    PostResource post;
    JSValue nav = JS_UNDEFINED;
    int rc = 0;
    /* §7.3.1.7 step 8's third option is taken: consume user activation and create a top-level traversable. */
    bool create = false;

    target = lexbor_malloc(tlen + 1);
    CHECK(target != NULL, "form: OOM copying a submission's target");
    memcpy(target, tv ? tv : "", tlen);
    target[tlen] = '\0';
    url = unknown ? NULL : url_serialize(parsed, /*exclude_fragment*/ false);
    CHECK(unknown || url != NULL, "form: OOM serializing a submission's action URL");
    feat.noopener = hyperlink_element_noopener(ctx, form, target, tlen);            /* step 21 */
    feat.noreferrer = hyperlink_link_types_include(ctx, form, "noreferrer");
    /* Step 26's Submit as entity body, encoded before step 22 chooses the navigable: a noopener one is created
       at its destination (navigable_open_create) and navigates there with this resource. The encoding runs no
       script, so its place is unobservable. */
    if (!unknown && method == FORM_METHOD_POST) {
        body = submit_entity_body(ctx, s, enctype, &body_n, &mime);
        post = (PostResource){ (const uint8_t *)body, body_n, mime };
    }
    if (s->hdr.stage == SUBMIT_REQUEST) {                                              /* step 22 */
        nav = navigable_open_choose(ctx, target, &feat, node_of(form), &window_type);
        if (JS_IsUndefined(nav) && navigable_popup_blocker())
            STEP_GOTO(s->hdr.stage, SUBMIT_ACTIVATION, &s->fphase, &s->ua_phase, NULL);
        else if (JS_IsUndefined(nav) && navigable_open_sandboxed(ctx))
            nav = JS_NULL;
        else if (JS_IsUndefined(nav))
            create = true;
    }
    if (s->hdr.stage == SUBMIT_ACTIVATION) {
        bool activated = false;

        rc = user_activation_transient_run(ctx, &s->hdr, &s->ua_phase, &activated);
        /* Step 8's first option (no transient activation, popups blocked) and its second (the sandboxed
           auxiliary navigation browsing context flag) both leave chosen null and consume nothing. */
        if (!rc && (!activated || navigable_open_sandboxed(ctx))) nav = JS_NULL;
        else if (!rc) create = true;
    }
    if (create) {
        user_activation_consume(ctx);   /* step 8's third option, before it creates */
        nav = navigable_open_create(ctx, url, target, &feat, &window_type, &at_destination,
                                        body ? &post : NULL, feat.noreferrer ? "no-referrer" : "");
    }
    free(target);
    if (rc || !window_proxy_is(nav)) {                                                 /* step 23 */
        JS_FreeValue(ctx, nav);
        free(url);
        free(body);
        free(mime);
        return rc ? rc : JS_STEP_DONE;
    }
    if (unknown) {
        submit_record_unnavigated(ctx, parsed, method, enctype, NULL, 0);
    } else if (method == FORM_METHOD_POST) {
        /* A noopener destination's create already navigated with the resource. */
        if (!at_destination)
            submit_plan_navigation(ctx, form, nav, url, body, body_n, mime, s->submitter, s->entry_list,
                                   submit_involvement(s));
        free(body);
        free(mime);
    } else if (!at_destination) {
        submit_plan_navigation(ctx, form, nav, url, NULL, 0, NULL, s->submitter, s->entry_list,
                               submit_involvement(s));
    }
    JS_FreeValue(ctx, nav);
    free(url);
    return JS_STEP_DONE;
}

/* §4.10.22.3's PLAN TO NAVIGATE, which every cell ends in, dispatched on the scheme that chose the row. Answers
   a step code: an http(s) row's step 22 rests at the stages of §7.3.1.7 step 8. */
static int submit_plan_to_navigate(JSContext *ctx, JSSubmitState *s, UrlRecord *parsed, int method,
                                   int enctype)
{
    const char *scheme = parsed->scheme;
    size_t tlen = 0;
    const char *target;
    char *serialized;

    if (strcmp(scheme, "http") == 0 || strcmp(scheme, "https") == 0)
        return submit_navigate_http(ctx, s, parsed, method, enctype);
    DCHECK(s->hdr.stage == SUBMIT_REQUEST, "a form submission rested at step 22's stages for a non-http(s) row");
    /* `mailto:` and `ftp:` are HANDLED EXTERNALLY, so §7.4.2.3.4's navigate hands the URL off and the navigable
       keeps the document it had. For `mailto:` that is what the two Mail cells exist to build a URL for — the
       platform's mail client is what consumes it. For `ftp:` it is a UA DECISION the standard leaves open
       ("handled using a mechanism that does not affect targetNavigable, e.g. because url's scheme is handled
       externally"), and this engine takes it: nothing here fetches FTP, the host's chokepoint is HTTP, and
       every shipping browser hands the scheme to the operating system. Neither is an endpoint, which is the
       whole reason the rows are written out — an @H record for either would be a request the form never makes.
       The target navigable does not enter into it: a hand-off affects no navigable, so there is nothing here
       that steps 18-21 would decide. */
    if (strcmp(scheme, "mailto") == 0 || strcmp(scheme, "ftp") == 0) {
        form_hand_off_to_external(ctx, parsed);
        return JS_STEP_DONE;
    }
    /* The rows below navigate this document's own navigable: `_self` and the empty string are the target the
       `javascript:` row can act in, and the rest is named as the work it is. */
    target = form_element_target(ctx, s->submitter, node_of(s->hdr.this_val), &tlen);   /* steps 18-20 */
    if (strcmp(scheme, "javascript") == 0) {
        if (!form_target_is_self(target, tlen))
            /* WHAT THIS ASKED FOR HAS PARTLY ARRIVED, AND A DFAIL THAT KEEPS ASKING IS THE STALE ONE
               CLAUDE.md NAMES. It used to instruct the next reader to "build steps 18-21 (get an element's
               target, get an element's noopener, the rules for choosing a navigable)", and ALL THREE are now
               in this tree: get-an-element's-target is §4.2.3's, in core/html/html_base_element.c, reached
               through form_element_target and already called on the line above; get-an-element's-noopener is
               §4.6.5's, in core/html/hyperlink.c, which is a COMPONENT over "an a, area, or form element"
               rather than the substring test inside the hyperlink caller it used to be; the rules for choosing
               a navigable are HTML §7.3.1.7 "Navigable target names"', implemented as navigable_open in
               core/frame/navigable.c and reached by both `window.open` and §4.6.3. So the instruction sent its
               reader to write a third copy of an algorithm whose whole point is that there is one, and the
               step numbers it cited were wrong besides: the noopener sentence is step 21 and not step 19, the
               rules are step 22 and not "18-21", and §4.10.22.3's plan-to-navigate sets sourceElement to the
               SUBMITTER rather than to the form. What is genuinely absent is named instead. */
            DFAIL("a form submits to a `javascript:` action while naming another navigable in `target` or "
                  "`formtarget` — §4.10.22.3 step 22 chooses that navigable and §7.4.2.3.2 \"The javascript: "
                  "URL special case\" evaluates the URL in ITS active document, under ITS settings object and "
                  "API base URL, while navigable_evaluate_javascript_url below runs it in THIS one and takes "
                  "no realm to run it in. What must exist afterward: an evaluation entry that names the "
                  "navigable it runs in, and a §4.10.22.3 steps 21-23 here that hands "
                  "hyperlink_element_noopener's answer and this target to §7.3.1.7's rules (navigable_open_choose, "
                  "then step 8's stages as submit_navigate_http asks them) with the SUBMITTER as "
                  "plan-to-navigate's sourceElement, returning when they answer null. Note that "
                  "navigable_open_create cannot yet be handed a `javascript:` address at all: it folds §7.4 step 14's "
                  "navigate, whose load job DCHECKs that scheme away because the request would put the program "
                  "text on the wire");
        serialized = url_serialize(parsed, /*exclude_fragment*/ false);
        CHECK(serialized != NULL, "form: OOM serializing a javascript: action URL");
        navigable_evaluate_javascript_url(document_doc(ctx), serialized, /*initialInsertion*/ false);
        free(serialized);
        return JS_STEP_DONE;
    }
    if (strcmp(scheme, "data") == 0)
        /* THIS CRASH'S REMEDY CLAUSE WAS HALF STALE AND THE HALF THAT WAS STALE IS THE HALF A READER ACTS ON.
           It said "build the data: URL processor and the navigate that takes a response the engine already
           has". The data: URL processor EXISTS — WHATWG Fetch §6, at core/fetch/data_url.c, and §4.3's scheme
           fetch already runs it for this very scheme (core/fetch/scheme_fetch.c) — so a reader obeying the
           clause would have written a second copy of a decoder this tree ships. Only the NAVIGATE half was
           ever missing, and that is what the message asks for now. */
        DFAIL("a form submits to a `data:` action — §4.10.22.3 step 26 plans to navigate to it (the GET cell "
              "having mutated its query first), and navigating to a data: URL builds a Document out of the "
              "URL's OWN bytes with no network involved. §7.4's document-load job can only load an address the "
              "HOST fetches (navigable.c's js_nav_load_step asks `document.fetch`, which for a "
              "data: URL is a GET of the literal text), and its `fetches` predicate names exactly one "
              "non-fetching scheme, `about:`, with its own comment saying that is not the only one. What must "
              "exist afterward: a navigation whose response can be produced IN THE ENGINE — data_url_process "
              "(core/fetch/data_url.h) already answers the body and the MIME type — so that this row and every "
              "other local-scheme navigation reaches §7.4.5's create-navigation-params-by-fetching with a "
              "response nobody asked the host for. DO NOT rebuild the processor: it is there");
    /* The unlisted-scheme row took `Get action URL` above, which is a decision about the TABLE; what the
       navigation then does is §7.4.2.3.4's business and depends on the scheme — `file:` and `blob:` load a
       document, a registered `web+foo:` hands off — and nothing here knows which. */
    DFAIL("a form submits to an action whose scheme §4.10.22.3's step 26 table does not list. The TABLE row is "
          "decided — `Get action URL` in both columns, so the entry list is discarded and the parsed action is "
          "navigated to unchanged (see submit_cell_for) — and what is missing is the navigation: §7.4.2.3.4 "
          "\"Non-fetch schemes and external software\" has to decide, per scheme, between loading a document "
          "and handing off, and this engine's navigate does neither for a scheme it has never seen. What must "
          "exist afterward: that per-scheme decision as a COMPONENT the document-load job asks, rather than the "
          "single `about:`-shaped predicate it asks today, so that `about:`, `blob:` and `file:` load and a "
          "registered `web+foo:` hands off — at which point this row calls it and the arm here disappears");
    return JS_STEP_DONE;
}

/* Steps 10-26 over an entry list that exists: the method, the dialog branch, the action URL, and the row of
   step 26's table the scheme and the method select. Answers a step code, because step 11 ends in §4.11.4's
   close the dialog and that fires an event at the page. */
static int submit_request(JSContext *ctx, JSSubmitState *s)
{
    lxb_dom_element_t *form = form_elem_of(s->hdr.this_val);
    lxb_dom_node_t *n = node_of(s->hdr.this_val), *a;
    const char *base = document_base_url(ctx);
    const char *action;
    size_t alen = 0;
    UrlRecord parsed, baserec;
    int method, enctype, cell, r;
    bool have_base, ok;

    method = form_method_state(ctx, s->submitter, form);            /* step 10 */
    if (method == FORM_METHOD_DIALOG) {                             /* step 11 */
        DCHECK(s->hdr.stage == SUBMIT_REQUEST, "a dialog-method submission rested at step 22's stages");
        for (a = n ? n->parent : NULL; a; a = a->parent)
            if (html_dialog_is_dialog(a)) break;
        if (!a) return JS_STEP_DONE;                                /* step 11.1 */
        /* Steps 11.2-11.5, computed HERE and carried on this state — see the fields' own note for why neither
           may be read back after §4.11.4 has run the page's `beforetoggle` handler. */
        DCHECK(JS_IsUndefined(s->dialog_subject),
               "step 11.2 ran twice in one submission — the subject is latched once and the stage that follows "
               "it never returns here");
        s->dialog_subject = node_wrap(ctx, a);                      /* step 11.2 */
        s->dialog_result = submit_dialog_result(ctx, s->submitter); /* steps 11.3-11.5 */
        s->hdr.stage = SUBMIT_DIALOG;                               /* step 11.6, and step 11.7's return */
        return JS_STEP_YIELD;
    }
    {
        lxb_dom_element_t *from = NULL;
        const char *aname = NULL;

        action = submitter_attr_from(ctx, s->submitter, form, "formaction", "action", &alen,
                                     &from, &aname);                                   /* step 12 */
        /* THE ACTION IS A URL SINK WHEN THE PAGE'S OWN CODE WROTE IT. Step 26 plans to NAVIGATE to whatever
           this attribute holds, and navigating to a `javascript:` URL executes it in this document — which is
           the same sink `location = x` is, and the solver's URL-context breakout is exactly the `javascript:`
           scheme. It is reported HERE and not inside the javascript: row below, because the row is chosen by
           the scheme of the value the page HAPPENED to write and the attacker's candidate is the value that
           would replace it: an action assigned from `location.hash` selects the `https` row today and the
           `javascript` row under the breakout. An attribute carrying no taint is not a sink, and the solver
           drops it — the taint is BORROWED, so nothing here frees it. */
        if (from && s->hdr.stage == SUBMIT_REQUEST) {   /* once, at the step's first entry */
            JSValue taint = dom_cow_attr_taint(from, aname);

            if (!JS_IsUndefined(taint)) solve_url_sink(ctx, taint);
        }
    }
    if (!action || !alen) {                                                            /* step 13 */
        action = base;
        alen = base ? strlen(base) : 0;
    }
    /* Step 14: ENCODING-PARSE the action relative to the submitter's node document, which is this realm's — one
       component owns what this document's URL is. Step 15: a failure returns, which is what an action nothing
       can resolve (a relative one in a document with no address) produces. */
    url_record_init(&baserec);
    have_base = base && *base && url_parse(&baserec, base, strlen(base), NULL);
    url_record_init(&parsed);
    ok = alen != 0 && url_parse(&parsed, action, alen, have_base ? &baserec : NULL);
    url_record_free(&baserec);
    if (!ok) {
        url_record_free(&parsed);
        return JS_STEP_DONE;                                        /* step 15 */
    }
    DCHECK(parsed.scheme != NULL, "the URL parser answered success with no scheme, which §4.4 cannot produce");
    enctype = form_enctype_state(ctx, s->submitter, form);          /* step 17 */
    cell = submit_cell_for(parsed.scheme, method);                  /* step 26's row and column */
    submit_run_cell(ctx, s, &parsed, cell, method, enctype);
    r = submit_plan_to_navigate(ctx, s, &parsed, method, enctype);
    url_record_free(&parsed);
    return r;
}

static int js_submit_step(JSContext *ctx, void *st, JSValue cb_result, JSValue **out_cb, int *out_argc)
{
    JSSubmitState *s = st;
    int r;

    if (s->hdr.stage == SUBMIT_ENTER) {
        JSValueConst given = step_arg(&s->hdr, 0);
        int k;

        JS_FreeValue(ctx, cb_result);
        cb_result = JS_UNDEFINED;
        /* EVERY owned field before the first thing that can throw: the failure path tears this state down
           through js_submit_fini, which frees exactly what the state holds and nothing else. */
        s->ev = s->submitter = s->form = s->controls = s->entry_list = JS_UNDEFINED;
        s->dialog_subject = s->dialog_result = JS_UNDEFINED;
        s->encoding = NULL;
        s->validation = NULL;
        s->closing = NULL;
        s->i = 0;
        s->firing_set = 0;
        STEP_CB_FOREACH(s->cb, k) s->cb[k] = JS_UNDEFINED;
        form_entry_list_init(&s->entries);
        /* Web IDL §3.7.7 Operations' brand check: both members are HTMLFormElement's, and one invoked on
           anything else
           is a TypeError. It was a silent `return`, which told a page that `submit.call({})` had submitted. */
        if (!html_form_is_form_element(s->hdr.this_val)) {
            JS_ThrowTypeError(ctx, "submit/requestSubmit was called on something that is not an "
                                   "HTMLFormElement");
            return JS_STEP_ABRUPT;
        }
        s->form = JS_DupValue(ctx, s->hdr.this_val);
        if (s->hdr.arg == SUBMIT_FROM_REQUEST) {
            /* §4.10.3's requestSubmit(submitter) step 1: "if submitter is not null". The IDL declares
               `optional HTMLElement? submitter = null`, so an absent argument and an explicit undefined are
               both the IDL null and both take step 2. */
            if (!JS_IsUndefined(given) && !JS_IsNull(given)) {
                if (!html_form_is_submit_button(ctx, given)) {
                    /* Step 1.1 — a TypeError, because being a submit button is a fact about the ARGUMENT. */
                    JS_ThrowTypeError(ctx, "requestSubmit was given a submitter that is not a submit button");
                    return JS_STEP_ABRUPT;
                }
                {
                    /* Step 1.2 — a "NotFoundError" DOMException, because a submit button that belongs to
                       ANOTHER form is a relationship this form does not have rather than a wrong type. */
                    JSValue owner = html_form_owner_of(ctx, given);
                    bool mine = JS_VALUE_GET_PTR(owner) == JS_VALUE_GET_PTR(s->hdr.this_val);

                    JS_FreeValue(ctx, owner);
                    if (!mine) {
                        JS_ThrowDOMException(ctx, "NotFoundError",
                                             "the submitter's form owner is not this form element");
                        return JS_STEP_ABRUPT;
                    }
                }
                s->submitter = JS_DupValue(ctx, given);
            } else {
                s->submitter = JS_DupValue(ctx, s->hdr.this_val);   /* step 2 */
            }
        } else if (s->hdr.arg == SUBMIT_FROM_ACTIVATION) {
            /* §4.10.6's "submit element's form owner from element": the submitter is the button, whose form
               owner this form is (html_form_activation_run asked it at the call). */
            DCHECK(html_form_is_submit_button(ctx, given),
                   "a submit button's activation behaviour entered the submission with no submit button");
            s->submitter = JS_DupValue(ctx, given);
        } else {
            /* §4.10.3's submit() steps: "submit this from THIS" — the submitter is the form, which is what
               makes §4.10.22.4 step 5.1's "field is a button but it is not submitter" drop every button. */
            s->submitter = JS_DupValue(ctx, s->hdr.this_val);
        }
        if (form_cannot_navigate(ctx, s->hdr.this_val)) return JS_STEP_DONE;              /* step 1 */
        /* Step 2: "if form's constructing entry list is true, then return" — a form re-entered from its own
           `formdata` handler submits NOTHING, and this is why that answer arrives before step 5.6 fires a
           second `submit` event at it. §4.10.22.4 step 1 would notice the same fact, but only after the event
           and only as the null step 8 asserts against. */
        if (form_entry_list_constructing(ctx, s->hdr.this_val)) return JS_STEP_DONE;      /* step 2 */
        if (form_document_sandboxes_forms(ctx)) return JS_STEP_DONE;                      /* steps 3-4 */
        /* Step 5's condition IS this machine's `arg`: `submit()` sets "submitted from submit() method", which
           skips the validity walk, the validation and the event entirely — so that entry point's next stage is
           the entry list. */
        if (s->hdr.arg == SUBMIT_FROM_METHOD) {
            STEP_GOTO(s->hdr.stage, SUBMIT_ENTRIES, &s->fphase, NULL);
        } else {
            if (form_firing_events(ctx, s->hdr.this_val)) return JS_STEP_DONE;            /* step 5.1 */
            form_firing_set(ctx, s->hdr.this_val, true);                                  /* step 5.2 */
            s->firing_set = 1;
            STEP_GOTO(s->hdr.stage, SUBMIT_VALIDITY, &s->fphase, NULL);
        }
    }
    if (s->hdr.stage == SUBMIT_VALIDITY) {
        /* Step 5.3: "for each element field in the list of submittable elements whose form owner is form, set
           field's USER VALIDITY to true" — §4.10.18.1's boolean, which is what makes a control that has been
           through a submission match :user-invalid afterwards. It is per-control state, so it lives in the
           element's per-flow property slot beside its value and its checkedness, and time-travels with them. */
        uint32_t n = submit_walk_list(ctx, s);

        if (s->i < n) {
            JSValue el = JS_GetPropertyUint32(ctx, s->controls, s->i++);
            lxb_dom_element_t *e = form_elem_of(el);

            if (e) node_internal_slot_set(ctx, lxb_dom_interface_node(e), "userValidity", JS_TRUE);
            JS_FreeValue(ctx, el);
            return JS_STEP_YIELD;   /* a walk of the PAGE's size offers a suspend point per element */
        }
        submit_walk_end(ctx, s, SUBMIT_VALIDATE);
    }
    if (s->hdr.stage == SUBMIT_VALIDATE) {
        /* Step 5.4: "if the submitter element's no-validate state is false, then INTERACTIVELY VALIDATE the
           constraints of form and EXAMINE THE RESULT: if the result was negative, then RETURN." A negative
           result ends the submission here — no `submit` event, no entry list, no request — which is the whole
           of what this step decides and why the validation is not advisory. §4.10.21.2 fires an `invalid` event
           at every unsatisfied control, so it is a sub-sequence that suspends, exactly like the entry list. */
        if (form_no_validate(ctx, s->submitter, form_elem_of(s->hdr.this_val))) {
            STEP_GOTO(s->hdr.stage, SUBMIT_FIRE, &s->fphase, NULL);
        } else {
            bool positive = false;

            r = constraint_validation_interactively_run(ctx, &s->hdr, &s->validation, s->hdr.this_val,
                                                        cb_result, &positive, out_cb, out_argc);
            cb_result = JS_UNDEFINED;
            if (r > 0) return r;
            if (r < 0) return JS_STEP_ABRUPT;
            constraint_validation_release(ctx, &s->validation);
            if (!positive) return JS_STEP_DONE;
            STEP_GOTO(s->hdr.stage, SUBMIT_FIRE, &s->fphase, NULL);
        }
    }
    if (s->hdr.stage == SUBMIT_FIRE) {
        bool not_canceled = true;

        if (JS_IsUndefined(s->ev)) {
            /* Step 5.5: "let submitterButton be NULL if submitter is form; otherwise let submitterButton be
               submitter" — which is the whole reason `e.submitter` is null for `form.requestSubmit()` and the
               button for `form.requestSubmit(btn)`. Step 5.6 mints the event with it. */
            JSValue button = JS_VALUE_GET_PTR(s->submitter) == JS_VALUE_GET_PTR(s->hdr.this_val)
                                 ? JS_NULL : s->submitter;   /* BORROWED: submit_event_new dups what it keeps */

            s->ev = submit_event_new(ctx, button);
            if (JS_IsException(s->ev)) {
                s->ev = JS_UNDEFINED;
                return JS_STEP_ABRUPT;
            }
        }
        /* Step 5.6's dispatch, as a REQUEST, so the handlers run as ordinary preemptible page code and this
           resumes after every one of them has returned. */
        r = event_target_fire_run(ctx, &s->fphase, STEP_CB(s->cb), s->hdr.this_val, s->ev, JS_UNDEFINED, cb_result,
                                  &not_canceled, out_cb, out_argc);
        if (r > 0) return r;
        if (r < 0) return JS_STEP_ABRUPT;
        cb_result = JS_UNDEFINED;
        form_firing_set(ctx, s->hdr.this_val, false);                                     /* step 5.7 */
        s->firing_set = 0;
        if (!not_canceled) return JS_STEP_DONE;                                           /* step 5.8 */
        /* Step 5.9: cannot navigate is asked AGAIN, because a handler had the document in its hands. */
        if (form_cannot_navigate(ctx, s->hdr.this_val)) return JS_STEP_DONE;
        STEP_GOTO(s->hdr.stage, SUBMIT_ENTRIES, &s->fphase, NULL);
    }
    if (s->hdr.stage == SUBMIT_ENTRIES) {
        JSValue list = JS_UNDEFINED;

        /* Step 6, once — see the field's own note for why this is a latch and not a read. */
        if (!s->encoding) s->encoding = form_pick_encoding(form_elem_of(s->hdr.this_val));
        r = form_entry_list_run(ctx, &s->entries, s->hdr.this_val, s->submitter, s->encoding, cb_result, &list,
                                out_cb, out_argc);                                        /* step 7 */
        cb_result = JS_UNDEFINED;   /* the run took it */
        if (r > 0) return r;
        if (r < 0) return JS_STEP_ABRUPT;
        /* Step 8 asserts the list is not null, and it holds here for the reason the spec says: step 2 already
           returned for a form whose constructing entry list is true, so nothing re-enters. */
        DCHECK(!JS_IsNull(list),
               "§4.10.22.3 step 8's assert failed — the entry list was null, which step 2 already excluded");
        s->entry_list = list;
        /* Step 9: cannot navigate a THIRD time, because the `formdata` handler had the document too. */
        if (form_cannot_navigate(ctx, s->hdr.this_val)) return JS_STEP_DONE;
        STEP_GOTO(s->hdr.stage, SUBMIT_REQUEST, &s->fphase, NULL);
    }
    if (s->hdr.stage == SUBMIT_REQUEST || s->hdr.stage == SUBMIT_ACTIVATION) {
        JS_FreeValue(ctx, cb_result);
        return submit_request(ctx, s);
    }
    DCHECK(s->hdr.stage == SUBMIT_DIALOG, "a form submission resumed into a stage §4.10.22.3 does not have");
    /* Step 11.6: "close the dialog subject with result and NULL" — the source is null because a form
       submission is not an element-sourced close the way `requestClose()` is. §4.11.4 fires `beforetoggle` at
       the dialog, so this is a sub-sequence that suspends, exactly like the entry list and the validation. */
    r = html_dialog_close_run(ctx, &s->closing, s->dialog_subject, s->dialog_result, JS_NULL, cb_result,
                              out_cb, out_argc);
    if (r > 0) return r;
    if (r < 0) return JS_STEP_ABRUPT;
    html_dialog_close_release(ctx, &s->closing);
    return JS_STEP_DONE;                                            /* step 11.7's return: no request is made */
}

static const JSTrampStepDef js_submit_def = {
    sizeof(JSSubmitState), js_submit_step, js_submit_fini, SUBMIT_FROM_METHOD, .visit = js_submit_visit,
    .algorithm = "HTML §4.10.22.3 submit a form (from HTMLFormElement.submit())",
    .steps = SUBMIT_STEPS_METHOD
};

static const JSTrampStepDef js_reqsubmit_def = {
    sizeof(JSSubmitState), js_submit_step, js_submit_fini, SUBMIT_FROM_REQUEST, .visit = js_submit_visit,
    .algorithm = "HTML §4.10.22.3 submit a form (from HTMLFormElement.requestSubmit())",
    .steps = SUBMIT_STEPS_REQUEST
};

static const JSTrampStepDef js_actsubmit_def = {
    sizeof(JSSubmitState), js_submit_step, js_submit_fini, SUBMIT_FROM_ACTIVATION, .visit = js_submit_visit,
    .algorithm = "HTML §4.10.22.3 submit a form (from a submit button's activation behavior)",
    .steps = SUBMIT_STEPS_ACTIVATION
};

/* ---- §4.10.6 and §4.10.5.1.18-20: a form control's activation behaviour ------------------------------------ */

static int g_id_actsubmit = -1;

/* Which activation behaviour a form control has, by Chrome's reading: HTML gives every `button` one (§4.10.6
   steps 1-4), and Chrome 155.0.8059.84 runs a link's around a `type=button` button and around a button with no
   form owner (measured headless, the button inside `<a href>`: the link navigates), so only a submit or reset
   button with a form owner claims the click. */
enum { FORM_ACTIVATION_NONE = 0, FORM_ACTIVATION_SUBMIT, FORM_ACTIVATION_RESET };

static int form_activation_kind(JSContext *ctx, JSValueConst el)
{
    lxb_dom_node_t *n = node_of(el);
    JSValue owner;
    int kind;

    if (!n || n->type != LXB_DOM_NODE_TYPE_ELEMENT) return FORM_ACTIVATION_NONE;
    if (html_form_is_submit_button(ctx, el)) kind = FORM_ACTIVATION_SUBMIT;
    else if (tag_is(n, "input")) kind = html_form_input_state(n) == INPUT_STATE_RESET ? FORM_ACTIVATION_RESET : 0;
    else if (tag_is(n, "button")) kind = button_type_state(n) == BUTTON_TYPE_RESET ? FORM_ACTIVATION_RESET : 0;
    else kind = FORM_ACTIVATION_NONE;
    if (kind == FORM_ACTIVATION_NONE) return kind;
    owner = html_form_owner_of(ctx, el);
    if (JS_IsNull(owner) || JS_IsUndefined(owner)) kind = FORM_ACTIVATION_NONE;
    JS_FreeValue(ctx, owner);
    return kind;
}

bool html_form_activation_has(JSContext *ctx, JSValueConst el)
{
    return form_activation_kind(ctx, el) != FORM_ACTIVATION_NONE;
}

int html_form_activation_run(JSContext *ctx, JSValueConst el, uint8_t *call_phase, JSValue *cb, int cb_cap,
                             JSValue in, JSValue **out_cb, int *out_argc)
{
    JSValue fn, owner, out = JS_UNDEFINED;
    JSValueConst argv[1];
    lxb_dom_node_t *n = node_of(el);
    int r;

    DCHECK(cb_cap >= HTML_FORM_ACTIVATION_CB_SLOTS,
           "a submit button's activation behaviour was handed a request buffer narrower than step_call_run's "
           "[this, func, submitter] shape");
    if (*call_phase != 0) {                       /* the submission, parked on the page's `submit` listeners */
        r = step_call_run(ctx, call_phase, cb, cb_cap, JS_UNDEFINED, JS_UNDEFINED, 1, NULL, in, &out, out_cb,
                          out_argc);
        JS_FreeValue(ctx, out);
        return r;
    }
    JS_FreeValue(ctx, in);
    /* §4.10.6 steps 1-2, which §4.10.5.1.18-20's input states share: a disabled control and one whose node
       document is not fully active do nothing. */
    if (html_form_control_is_disabled(ctx, el)) return 0;
    if (n->owner_document != document_associated(ctx) || !document_fully_active(ctx)) return 0;
    switch (form_activation_kind(ctx, el)) {
    case FORM_ACTIVATION_SUBMIT:
        break;
    case FORM_ACTIVATION_RESET:
        DFAIL("HTML §4.10.22.6 Resetting a form is not built: a reset button's activation behaviour resets its form "
              "owner, firing a cancelable `reset` event and running each resettable element's reset algorithm. "
              "Build it beside HTMLFormElement.reset(), which runs the same algorithm");
        return 0;
    default:
        return 0;                                 /* the form owner changed while the click's listeners ran */
    }
    /* Step 3: "submit element's form owner from element with userInvolvement set to event's user navigation
       involvement" — "activation", as Chrome reports it for a script click() too (submit_involvement). */
    owner = html_form_owner_of(ctx, el);
    fn = JS_NewCFunction2(ctx, NULL, "submit", 1, JS_CFUNC_step, g_id_actsubmit);
    CHECK(!JS_IsException(fn), "form: OOM making a submit button's submission");
    argv[0] = el;
    r = step_call_run(ctx, call_phase, cb, cb_cap, fn, owner, 1, argv, JS_UNDEFINED, &out, out_cb, out_argc);
    JS_FreeValue(ctx, fn);
    JS_FreeValue(ctx, owner);
    if (r <= 0) JS_FreeValue(ctx, out);
    return r;
}

/* ---- §4.10.18.3 the form owner ------------------------------------------------------------------------------
 *
 * STORED, NOT DERIVED. The spec initialises a form-associated element's form owner to null and RESETS it at
 * named moments, and the difference is observable: a `<my-control form="nothing">` inside a `<form>` has a NULL
 * owner, because step 4's branch was taken and its ID lookup found no form — a "nearest ancestor form" derived
 * at read time would answer the enclosing form instead.
 *
 * THE STORE IS AN OWN SLOT ON THE ELEMENT'S WRAPPER, under a symbol this file minted and never published. That
 * makes it per-flow for free: two forked arms that move the same element into two different forms each see
 * their own owner, and a parked flow resumes with the one it had.
 *
 * A RESET IS TRIGGERED for a form-associated CUSTOM element at its insertion, its removal, its own `form`
 * write and §4.13.5 step 10. NOTHING triggers one for a BUILT-IN control, and that is not an oversight this
 * file can fix by adding a call: HTML's tree builder associates a parsed control through the "form element
 * pointer" as it builds, and NO document load in this engine reaches DOM §4.2.3's insertion steps — HTML
 * §7.5.2 "Loading HTML documents"' Lexbor parse never reaches core/dom/node.h's `insert` at all, and §7.5.3
 * "Loading XML documents"' parse reaches it and is refused at the record by core/dom/element.c's
 * tree_steps_can_run, because those steps run in the NODE'S document's realm and this engine installs that
 * realm after the parse — so for a parsed document there is no moment at which a reset could have run. An
 * ABSENT slot therefore
 * means "no reset has run", which is a different fact from "the owner is null", and form_derive_owner answers
 * it by running steps 3-5 as they stand. The derivation is the SAME code the reset uses, so there is one
 * §4.10.18.3 here and not two, and a STORED owner always wins — which is what keeps
 * `<my-control form=nothing>`'s null answer null.
 * NAMED ABSENT: the tree builder's form element pointer, which is the only thing that can associate a
 * `<form><table><input>` the parser MOVED with the form it was written inside. */
static JSValue g_owner_key = JS_UNDEFINED;
static JSAtom  g_atom_owner = JS_ATOM_NULL;

static JSValue form_derive_owner(JSContext *ctx, JSValueConst wrap, const char *form_attr, size_t form_attr_len);

/* §4.10.18.3: "when a form-associated element is created, its form owner must be initialized to null" — so
   nothing writes a slot at creation, and the reset is what puts one there. OWNED. */
JSValue html_form_owner_of(JSContext *ctx, JSValueConst wrap)
{
    lxb_dom_node_t *n = node_of(wrap);
    size_t len = 0;
    const char *v;
    JSValue slot;

    DCHECK(g_atom_owner != JS_ATOM_NULL,
           "a form owner was asked for before html_form_declare minted its slot key");
    if (!JS_IsObject(wrap)) return JS_NULL;
    if (JS_GetOwnSlot(ctx, &slot, wrap, g_atom_owner) > 0) {
        if (JS_IsObject(slot)) return slot;
        JS_FreeValue(ctx, slot);
        return JS_NULL;
    }
    if (!n || n->type != LXB_DOM_NODE_TYPE_ELEMENT) return JS_NULL;
    v = attr_of(lxb_dom_interface_element(n), "form", &len);
    return form_derive_owner(ctx, wrap, v, len);
}

/* CONFIGURABLE AND WRITABLE for the reason the custom-element state slot is: the owner is written again at
   every reset, and a slot defined with no flags makes the second write a silent no-op. */
static void form_set_owner(JSContext *ctx, JSValueConst wrap, JSValueConst owner)
{
    JS_DefinePropertyValue(ctx, (JSValue)wrap, g_atom_owner, JS_DupValue(ctx, owner),
                           JS_PROP_CONFIGURABLE | JS_PROP_WRITABLE);
}

/* The nearest ANCESTOR form element, or NULL — step 2's third condition and step 5's target. */
static lxb_dom_node_t *form_nearest_ancestor(lxb_dom_node_t *n)
{
    for (n = n ? n->parent : NULL; n; n = n->parent)
        if (tag_is(n, "form")) return n;
    return NULL;
}

/* Step 4.1: "the first element in element's TREE, in tree order, to have an ID identical to element's form
   content attribute's value". The element's TREE and not the document — a detached subtree has its own root,
   and step 4's "and is connected" is what keeps this to documents in practice. */
static lxb_dom_node_t *form_first_by_id(lxb_dom_node_t *root, const char *id, size_t idlen)
{
    lxb_dom_node_t *n;

    for (n = root; n; n = node_next_in(n, root)) {
        if (n->type == LXB_DOM_NODE_TYPE_ELEMENT) {
            size_t len = 0;
            const char *v = attr_of(lxb_dom_interface_element(n), "id", &len);
            if (v && len == idlen && memcmp(v, id, idlen) == 0) return n;
        }
    }
    return NULL;
}

/* Steps 4-5 alone: WHICH form this element would be associated with, run over the tree as it stands. It is a
   function of its own because the RESET performs it and so does a first read of an element no reset has run
   for — one algorithm, two callers, never two spellings of it. OWNED. */
static JSValue form_derive_owner(JSContext *ctx, JSValueConst wrap, const char *form_attr, size_t form_attr_len)
{
    lxb_dom_node_t *n = node_of(wrap);

    if (form_attr && node_is_connected(n) && form_is_listed(ctx, wrap)) {
        /* Step 4 — "If element is listed, has a form content attribute, and is connected". Its ID lookup
           answering something that is not a form leaves the owner NULL, which is what makes step 5 an
           "otherwise" on step 4's condition rather than on its result. An `img`, which is form-associated and
           not listed, takes step 5 whatever its attributes. */
        lxb_dom_node_t *hit = form_first_by_id(node_root(n), form_attr, form_attr_len);
        return hit && tag_is(hit, "form") ? node_wrap(ctx, hit) : JS_NULL;
    }
    {
        lxb_dom_node_t *anc = form_nearest_ancestor(n);   /* step 5 */
        return anc ? node_wrap(ctx, anc) : JS_NULL;
    }
}

JSValue html_form_reset_owner_with_attr(JSContext *ctx, JSValueConst wrap, const char *form_attr,
                                        size_t form_attr_len, bool *pchanged)
{
    lxb_dom_node_t *n = node_of(wrap);
    JSValue was, now;

    if (pchanged) *pchanged = false;
    if (!n || n->type != LXB_DOM_NODE_TYPE_ELEMENT) return JS_NULL;
    was = html_form_owner_of(ctx, wrap);
    /* Step 1 is "unset element's parser inserted flag", and this engine has no parser-inserted association to
       unset: HTML's tree builder sets that flag only where it associates a control with a form that is not its
       ancestor, through the "form element pointer" this engine's parser does not keep. It becomes a real field
       in the same diff that pointer does — and until then there is nothing to unset rather than a step being
       skipped.
       Step 2's early return: the owner is unchanged when the element already has one, has no `form` content
       attribute, and that owner is its nearest ancestor form. */
    if (JS_IsObject(was) && !form_attr) {
        lxb_dom_node_t *anc = form_nearest_ancestor(n);
        JSValue anc_w = anc ? node_wrap(ctx, anc) : JS_NULL;
        bool same = JS_VALUE_GET_PTR(anc_w) == JS_VALUE_GET_PTR(was);

        JS_FreeValue(ctx, anc_w);
        if (same) return was;
    }
    /* Step 3: the owner is null until step 4 or step 5 puts one back. */
    now = form_derive_owner(ctx, wrap, form_attr, form_attr_len);
    form_set_owner(ctx, wrap, now);
    if (pchanged) *pchanged = JS_VALUE_GET_PTR(now) != JS_VALUE_GET_PTR(was);
    JS_FreeValue(ctx, was);
    return now;
}

JSValue html_form_reset_owner(JSContext *ctx, JSValueConst wrap, bool *pchanged)
{
    lxb_dom_node_t *n = node_of(wrap);
    size_t len = 0;
    const char *v;

    if (pchanged) *pchanged = false;
    if (!n || n->type != LXB_DOM_NODE_TYPE_ELEMENT) return JS_NULL;
    v = attr_of(lxb_dom_interface_element(n), "form", &len);
    return html_form_reset_owner_with_attr(ctx, wrap, v, len, pchanged);
}

/* ---- §4.10.4 The label element: label association -----------------------------------------------------------
 * A label's LABELED CONTROL is the element its `for` attribute names, when that element is labelable, and
 * otherwise its first labelable descendant. `labels` is the other direction over the same relation — §4.10.4
 * again ("all input elements have a live NodeList object associated with them that represents the list of label
 * elements, in tree order, whose labeled control is the element in question") — which is why both go through one
 * predicate: written apart, the two stop agreeing.
 *
 * THE SECTION NUMBER WAS §4.10.19 HERE AND IN html_form.h, AND IT RESOLVED — to "Attributes common to form
 * controls", which defines `name`, `dirname`, `maxlength`, `disabled` and the submission attributes and says
 * nothing whatever about labels. That is the citation failure that is worse than none: it reads as authoritative
 * and sends the reader to a section that does not contain the rule. */

/* §4.10.2 Categories' LABELABLE ELEMENTS, exactly as that section lists them: "button, input (if the type
   attribute is not in the Hidden state), meter, output, progress, select, textarea, form-associated custom
   elements".
   THREE OF THOSE EIGHT WERE MISSING and the Hidden exclusion was not made, which is not a shortfall in what the
   walk below FINDS — it is a wrong answer for the elements it does find. `<label><progress></progress><input>`
   has the progress as its labeled control, so the input must report NO label; with `progress` off the list the
   walk stepped over it and handed the label to the input. */
static bool form_is_labelable(JSContext *ctx, lxb_dom_node_t *n)
{
    if (!n || n->type != LXB_DOM_NODE_TYPE_ELEMENT) return false;
    if (tag_is(n, "input")) return html_form_input_state(n) != INPUT_STATE_HIDDEN;
    if (tag_is(n, "button") || tag_is(n, "meter") || tag_is(n, "output") ||
        tag_is(n, "progress") || tag_is(n, "select") || tag_is(n, "textarea"))
        return true;
    /* §4.13's "element is a form-associated custom element" — asked of the DEFINITION the element carries, so
       it needs the wrapper. The walk below used to name the four built-in tags and never ask this at all, so a
       form-associated custom element that was not the element in question did not stop the search. */
    {
        JSValue w = node_wrap(ctx, n);
        bool face = custom_elements_is_form_associated(ctx, w);

        JS_FreeValue(ctx, w);
        return face;
    }
}

/* HTML §4.10.2 "Categories"' FORM-ASSOCIATED ELEMENTS, exactly as that section lists them:
   "button, fieldset, input, object, output, select, textarea, img, form-associated custom elements".
   NEITHER form_is_labelable NOR html_form_maybe_associated ANSWERS THIS, and the set is written out rather
   than routed to one of them because that section states three different subsets over one element list and
   says so in its own words: "Some elements, not all of them form-associated, are categorized as labelable
   elements". `meter` and `progress` are exactly that difference — labelable, not form-associated —
   which is the whole population §4.10.4's `form` step 2 exists to refuse. html_form_maybe_associated is the
   other direction's approximation: it drops `img` (which is form-associated and not LISTED, so its tree-walk
   caller never wants it) and admits ANY valid custom element name without asking the definition, because it
   answers with no wrapper. Both of its divergences are unreachable from a labeled control, which is precisely
   why sharing it would be a predicate that answers two questions and agrees only by a fact stated elsewhere.
   NAMESPACE USED TO BE LEFT UNASKED HERE, deliberately and for a stated reason: form_is_labelable did not ask
   it either, and one of the pair asking while the other did not would have been a disagreement about which
   elements §4.10.2 names. THAT REASONING WAS CORRECT AND IT WAS AN ARGUMENT FOR MOVING BOTH AT ONCE, never for
   leaving either — which is what asking it inside tag_is does: both predicates reach the one test, so they
   cannot drift apart and no later editor can move one without the other. The pair still shares a single
   answer; it is now §2.1.3's. */
static bool form_is_form_associated(JSContext *ctx, lxb_dom_node_t *n)
{
    if (!n || n->type != LXB_DOM_NODE_TYPE_ELEMENT) return false;
    if (tag_is(n, "button") || tag_is(n, "fieldset") || tag_is(n, "img") || tag_is(n, "input") ||
        tag_is(n, "object") || tag_is(n, "output") || tag_is(n, "select") || tag_is(n, "textarea"))
        return true;
    {
        JSValue w = node_wrap(ctx, n);
        bool face = custom_elements_is_form_associated(ctx, w);

        JS_FreeValue(ctx, w);
        return face;
    }
}

/* THE LABEL'S LABELED CONTROL, or NULL — HTML §4.10.4's forward direction, stated once: "If the attribute is
   specified and there is an element in the tree whose ID is equal to the value of the for attribute, and the
   first such element in tree order is a labelable element, then that element is the label element's labeled
   control. If the for attribute is not specified, but the label element has a labelable element descendant,
   then the first such descendant in tree order is the label element's labeled control."
   NOTE WHAT A SPECIFIED-BUT-UNRESOLVED `for` DOES: nothing. The second sentence's condition is "not
   specified", so a `for` naming no labelable element leaves the label with NO control and does not fall back
   to the descendant walk — which is why the `for` arm below returns rather than breaking out of it. */
static lxb_dom_node_t *form_label_control(JSContext *ctx, lxb_dom_node_t *lab)
{
    size_t len = 0;
    const char *f;

    if (!lab || lab->type != LXB_DOM_NODE_TYPE_ELEMENT) return NULL;
    f = attr_of(lxb_dom_interface_element(lab), "for", &len);
    if (f) {
        lxb_dom_node_t *e = form_first_by_id(node_root(lab), f, len);

        return (e && form_is_labelable(ctx, e)) ? e : NULL;
    }
    {
        lxb_dom_node_t *c = lab;

        for (;;) {
            if (c->first_child) { c = c->first_child; }
            else {
                while (c != lab && !c->next) c = c->parent;
                if (c == lab) return NULL;
                c = c->next;
            }
            if (!c || c->type != LXB_DOM_NODE_TYPE_ELEMENT) continue;
            if (form_is_labelable(ctx, c)) return c;
        }
    }
}

/* Is `n` the labeled control of the label `lab`? ONE FACT — which element a label controls — AND TWO QUESTIONS
   ASKED OF IT, so this is an equality against the forward direction and never a second walk. Written apart the
   two stop agreeing, and they already did: this predicate used to answer its descendant arm by returning true
   the moment the walk reached `n`, BEFORE asking whether `n` was labelable, so it called a non-labelable node
   the labeled control of `<label><span id=s></span><input></label>`. No caller could reach that — `labels` is
   declared only on labelable interfaces — so it was a wrong answer waiting for its first reader, and §4.10.4's
   `control` below is that reader. */
static bool form_label_controls(JSContext *ctx, lxb_dom_node_t *lab, lxb_dom_node_t *n)
{
    return n != NULL && form_label_control(ctx, lab) == n;
}

JSValue html_form_labels_of(JSContext *ctx, JSValueConst wrap)
{
    lxb_dom_node_t *n = node_of(wrap), *root, *c;
    JSValue arr = JS_NewArray(ctx);
    uint32_t k = 0;

    CHECK(!JS_IsException(arr), "forms: OOM building a labels NodeList");
    if (!n || n->type != LXB_DOM_NODE_TYPE_ELEMENT) return collections_static(ctx, arr);
    root = node_root(n);
    for (c = root; c; c = node_next_in(c, root)) {
        if (c->type == LXB_DOM_NODE_TYPE_ELEMENT && tag_is(c, "label") && form_label_controls(ctx, c, n))
            JS_SetPropertyUint32(ctx, arr, k++, node_wrap(ctx, c));
    }
    return collections_static(ctx, arr);
}

/* ---- HTML §4.10.2 "Categories"' TWO CATEGORIES, AND THE TWO MEMBERS THEY DECLARE --------------------------
 *
 * A CONTROL'S TWO RELATIONSHIPS: to the form it will be submitted with, and to the labels that name it. Both
 * algorithms are already above — the form owner and `html_form_labels_of` — and NEITHER had an IDL reader on a
 * single form control, so `input.form` was `undefined` on every page this engine has ever run. That is not a
 * conformance footnote for a tool whose reason to exist is DRIVING A FORM: a bundle reaches its form through
 * the control the user touched, and a real one measured in this tree (testing/fixtures/assets/index-CmqSbLij.js,
 * React's radio-group restore) compares `i.form === e.form` across every radio in the document — which with
 * both sides `undefined` is TRUE for radios of unrelated groups, a wrong answer rather than a missing one.
 *
 * ONE TABLE BECAUSE §4.10.2 IS ONE ELEMENT LIST WITH CATEGORIES OVER IT. The section defines LISTED elements
 * ("Denotes elements that are listed in the form.elements and fieldset.elements APIs") and, separately, "Some
 * elements, not all of them form-associated, are categorized as labelable elements" — two overlapping subsets
 * of one set, which is why the membership is a BIT per row and not two tables that can disagree about `output`.
 *
 * WHY THE TAG TRAVELS WITH THE INTERFACE. The IDL declares each member on an INTERFACE; Web IDL §3.7.6
 * "Attributes"' brand check is asked of a RECEIVER, and what this engine can ask a receiver is its local
 * name, because every node wrapper shares one class id and there is no per-interface brand to ask. The pair
 * is a second copy of what HTML §3.2.2 "Elements in the DOM" already relates, so it is ASSERTED against that
 * table rather than trusted — once per agent, in core/html/html_element.c's declare path beside the same join
 * made for the reflection sets, and in BOTH directions, because a row whose tag wears a different interface
 * installs on a prototype the element cannot have, and a SECOND tag wearing the same interface is an element
 * whose own prototype carries a member this brand check would refuse it.
 *
 * NOT IN THIS TABLE, AND EACH FOR A REASON THE SECTION STATES:
 *   `meter` and `progress` are labelable and install their own `labels` from their own components, beside the
 *   rest of their members and their own receiver test. One ALGORITHM with three call sites, not three answers.
 *   `img` is a form-associated element and has no `form` IDL attribute at all — §4.10.18.3's sentence is about
 *   LISTED elements, and `img` is form-associated without being listed.
 *   Form-associated CUSTOM elements are listed and labelable and are excluded by name by both sentences below;
 *   their two members are on ElementInternals, which core/html/element_internals.c installs. */
const HtmlFormControlIface HTML_FORM_CONTROL_IFACES[FC_COUNT] = {
    [FC_BUTTON]   = { "HTMLButtonElement",   "button",   HTML_FORM_CAT_LISTED | HTML_FORM_CAT_LABELABLE },
    [FC_FIELDSET] = { "HTMLFieldSetElement", "fieldset", HTML_FORM_CAT_LISTED },
    [FC_INPUT]    = { "HTMLInputElement",    "input",    HTML_FORM_CAT_LISTED | HTML_FORM_CAT_LABELABLE },
    [FC_OBJECT]   = { "HTMLObjectElement",   "object",   HTML_FORM_CAT_LISTED },
    [FC_OUTPUT]   = { "HTMLOutputElement",   "output",   HTML_FORM_CAT_LISTED | HTML_FORM_CAT_LABELABLE },
    [FC_SELECT]   = { "HTMLSelectElement",   "select",   HTML_FORM_CAT_LISTED | HTML_FORM_CAT_LABELABLE },
    [FC_TEXTAREA] = { "HTMLTextAreaElement", "textarea", HTML_FORM_CAT_LISTED | HTML_FORM_CAT_LABELABLE },
};

/* Web IDL §3.7.6 "Attributes"' BRAND CHECK — the attribute getter's own steps, "If jsValue does not implement
   target, then:" … "Otherwise, throw a TypeError". A TypeError and never a DCHECK: the receiver is whatever the
   page handed `HTMLInputElement.prototype.form.call(x)`, so asserting on it would put an engine abort behind a
   value a page states. THE NAMESPACE IS PART OF THE QUESTION — an `input` in another namespace is a different
   element with a different interface, the same test core/html/html_meter.c makes for `<meter>`.
   ONE CHECK FOR EVERY MEMBER THIS FILE INSTALLS ON A NAMED INTERFACE, and the three bindings below are names
   for its two constants rather than three answers to one question. It is written out because this file now
   asks it for §4.10.2's seven controls, §4.10.4's `label` and §4.10.16's `legend`, and a hand-written third
   copy is where the NAMESPACE test goes missing — which is silent, since a foreign-namespace element with the
   right local name passes everything else and gets an HTML interface's member answered for it. */
static bool form_node_is(lxb_dom_node_t *n, const char *tag)
{
    return tag_is(n, tag);   /* the type and NAMESPACE tests this used to restate now live in tag_is itself */
}

static bool form_receiver_is(JSContext *ctx, JSValueConst this_val, const char *iface, const char *tag,
                             const char *member)
{
    if (form_node_is(node_of(this_val), tag)) return true;
    JS_ThrowTypeError(ctx, "%s.%s was reached on something that is not a <%s> element", iface, member, tag);
    return false;
}

/* The §4.10.2 row list's binding — the only one that carries a magic, and therefore the only one with a magic
   to assert. */
static bool form_control_receiver(JSContext *ctx, JSValueConst this_val, int i, const char *member)
{
    DCHECK(i >= 0 && i < FC_COUNT,
           "a §4.10.2 control member was installed with a magic that names no interface row");
    return form_receiver_is(ctx, this_val, HTML_FORM_CONTROL_IFACES[i].iface,
                            HTML_FORM_CONTROL_IFACES[i].tag, member);
}

/* HTML §4.10.18.3 "Association of controls and forms": "Listed form-associated elements except for
   form-associated custom elements have a form IDL attribute, which, on getting, must return the element's form
   owner, or null if there isn't one." ONE sentence for all seven, which is why there is one getter: the member
   is declared seven times and its steps are stated once.
   THE RESIDUAL THAT STOOD HERE IS DISCHARGED AND THE COUNT IT WAS ABOUT IS CLOSED: `form` is declared on
   ELEVEN interfaces, this sentence covers seven, ElementInternals carries its own, and the remaining three —
   §4.10.4's `label`, §4.10.10's `option` and §4.10.16's `legend` — each DELEGATE by a different algorithm and
   are each built at the section that states them: form_label_control below, core/html/html_option.c's ancestor
   walk, and js_legend_form below. None of the three is a listed form-associated element and none has a form
   owner, which is why none of them could ever have been an eighth row of the table above.
   ITS OPTION CLAUSE'S STATED REASON WAS WRONG, and it is recorded rather than deleted because the next reader
   will re-derive it the same way: it said §4.10.10's walk is not html_form_select_of_option because the two
   `disagree for exactly the options that sit under one of those` bail-out ancestors, and they agree for EVERY
   tree — §4.10.7's descent skips the DESCENDANTS of exactly those elements, so `reached by the descent` and
   `no bail-out ancestor between` are one condition. The remedy was right and the reason was not; the reasons
   that do hold are at the walk, where whoever doubts it will be standing. */
static JSValue js_form_control_form(JSContext *ctx, JSValueConst this_val, int magic)
{
    if (!form_control_receiver(ctx, this_val, magic, "form")) return JS_EXCEPTION;
    DCHECK((HTML_FORM_CONTROL_IFACES[magic].cat & HTML_FORM_CAT_LISTED) != 0,
           "§4.10.18.3's `form` answered on an interface §4.10.2 does not list — the sentence is about LISTED "
           "form-associated elements and a row without that bit has no form owner to return");
    return html_form_owner_of(ctx, this_val);
}

/* HTML §4.10.4 "The label element" states this member for every labelable element, in one sentence and with
   one exception: "The labels IDL attribute of labelable elements that are not form-associated custom elements,
   and the labels IDL attribute of input elements, on getting, must return that NodeList object, and that same
   value must always be returned, unless this element is an input element whose type attribute is in the Hidden
   state, in which case it must instead return null."
   THE HIDDEN CASE IS WHY HTMLInputElement's IDL SAYS `NodeList?` AND THE OTHER FOUR SAY `NodeList`, and it is
   asked HERE rather than inside html_form_labels_of because that algorithm has a caller for whom the rule does
   not hold: §4.13.7's ElementInternals reaches it for a form-associated custom element, which is never an
   `input`. html_form_input_state answers INPUT_STATE_NONE for anything that is not an `input`, so the four
   non-input rows cannot take this arm.
   THE LIVE AND [SameObject] HALVES OF THAT SENTENCE ARE NOT BUILT: html_form_labels_of composes a STATIC
   NodeList and a fresh one per call, which is the gap collections_static is named for and which meter and
   progress already carry — one narrowing, stated at the collection, not re-argued per member. */
static JSValue js_form_control_labels(JSContext *ctx, JSValueConst this_val, int magic)
{
    if (!form_control_receiver(ctx, this_val, magic, "labels")) return JS_EXCEPTION;
    DCHECK((HTML_FORM_CONTROL_IFACES[magic].cat & HTML_FORM_CAT_LABELABLE) != 0,
           "§4.10.4's `labels` answered on an interface §4.10.2 does not call labelable");
    if (html_form_input_state(node_of(this_val)) == INPUT_STATE_HIDDEN) return JS_NULL;
    return html_form_labels_of(ctx, this_val);
}

/* §4.10.18.3's `form` and §4.10.4's `labels`, each at its own unconditional install on a NAMED prototype —
   see this function's declaration for why a loop over the row list is the wrong shape here and what the audit
   reports when it is used. The `cat` bits above and this list are two statements of §4.10.2's categories and
   each getter ASSERTS its own bit, so a member installed through a row that does not carry it aborts at the
   first read rather than answering out of an algorithm §4.10.2 never pointed at it. */
void html_form_install_control_members(JSContext *ctx, JSValueConst button_proto, JSValueConst fieldset_proto,
                                       JSValueConst input_proto, JSValueConst object_proto,
                                       JSValueConst output_proto, JSValueConst select_proto,
                                       JSValueConst textarea_proto)
{
    DCHECK(g_atom_owner != JS_ATOM_NULL,
           "§4.10.2's control members were installed before html_form_declare minted the form-owner slot key");
    DCHECK(JS_IsObject(button_proto) && JS_IsObject(fieldset_proto) && JS_IsObject(input_proto) &&
           JS_IsObject(object_proto) && JS_IsObject(output_proto) && JS_IsObject(select_proto) &&
           JS_IsObject(textarea_proto),
           "a §4.10.2 control member was installed with no prototype for one of the seven listed interfaces");
    /* THE SEVEN LISTED form-associated elements. */
    idl_install_accessor(ctx, button_proto,   "form", js_form_control_form, FC_BUTTON,   -1);
    idl_install_accessor(ctx, fieldset_proto, "form", js_form_control_form, FC_FIELDSET, -1);
    idl_install_accessor(ctx, input_proto,    "form", js_form_control_form, FC_INPUT,    -1);
    idl_install_accessor(ctx, object_proto,   "form", js_form_control_form, FC_OBJECT,   -1);
    idl_install_accessor(ctx, output_proto,   "form", js_form_control_form, FC_OUTPUT,   -1);
    idl_install_accessor(ctx, select_proto,   "form", js_form_control_form, FC_SELECT,   -1);
    idl_install_accessor(ctx, textarea_proto, "form", js_form_control_form, FC_TEXTAREA, -1);
    /* THE FIVE OF THOSE SEVEN THAT ARE ALSO LABELABLE — `fieldset` and `object` are not labelable elements and
       declare no `labels`; `meter` and `progress` are labelable and are not listed, so their `labels` is
       installed from their own components beside the rest of their members. */
    idl_install_accessor(ctx, button_proto,   "labels", js_form_control_labels, FC_BUTTON,   -1);
    idl_install_accessor(ctx, input_proto,    "labels", js_form_control_labels, FC_INPUT,    -1);
    idl_install_accessor(ctx, output_proto,   "labels", js_form_control_labels, FC_OUTPUT,   -1);
    idl_install_accessor(ctx, select_proto,   "labels", js_form_control_labels, FC_SELECT,   -1);
    idl_install_accessor(ctx, textarea_proto, "labels", js_form_control_labels, FC_TEXTAREA, -1);
}

/* ---- HTML §4.10.4 "The label element"'s OWN TWO MEMBERS ----------------------------------------------------
 *
 * `form` is declared on eleven interfaces and §4.10.18.3's one sentence covers seven of them. A `label` is not
 * one: it is not a form-associated element and has no form owner of its own, so its `form` DELEGATES — and the
 * standard says outright that the two are not the same member, "The form IDL attribute on the label element is
 * different from the form IDL attribute on listed form-associated elements, and the label element does not
 * have a form content attribute." Answering it out of html_form_owner_of, or out of a walk to the nearest
 * ancestor `form`, is a wrong value rather than a missing one.
 *
 * BOTH MEMBERS ARE ONE ALGORITHM. HTML §4.10.4: "The control IDL attribute must return the label element's
 * labeled control, if any, or null if there isn't one" — the forward direction, bare. `form` is that same relation
 * with two steps after it, which is why they share form_label_control and why building one without the other
 * would have written the second member's entire body and then not installed it. */

/* Web IDL §3.7.6 "Attributes"' brand check for HTMLLabelElement — form_receiver_is states the steps and the
   reason a TypeError is not a DCHECK; this names the interface and the tag it asks them about. */
static bool form_label_receiver(JSContext *ctx, JSValueConst this_val, const char *member)
{
    return form_receiver_is(ctx, this_val, "HTMLLabelElement", "label", member);
}

/* HTML §4.10.4: "The control IDL attribute must return the label element's labeled control, if any, or null
   if there isn't one." */
static JSValue js_label_control(JSContext *ctx, JSValueConst this_val, int magic)
{
    lxb_dom_node_t *c;

    (void)magic;
    if (!form_label_receiver(ctx, this_val, "control")) return JS_EXCEPTION;
    c = form_label_control(ctx, node_of(this_val));
    return c ? node_wrap(ctx, c) : JS_NULL;
}

/* HTML §4.10.4: "The form IDL attribute must run the following steps: If the label element has no labeled
   control, then return null. If the label element's labeled control is not a form-associated element, then
   return null.
   Return the label element's labeled control's form owner (which can still be null)."
   STEP 2 IS NOT A RESTATEMENT OF STEP 1. A labeled control is a LABELABLE element and §4.10.2's labelable set
   is not a subset of its form-associated set: `<label><meter></meter></label>` and the same with `progress`
   have a labeled control that has no form owner to return, and those two are the entire difference. Dropping
   the step would answer them out of html_form_owner_of, whose own contract is about elements §4.10.2 names. */
static JSValue js_label_form(JSContext *ctx, JSValueConst this_val, int magic)
{
    lxb_dom_node_t *c;
    JSValue cw, owner;

    (void)magic;
    if (!form_label_receiver(ctx, this_val, "form")) return JS_EXCEPTION;
    c = form_label_control(ctx, node_of(this_val));
    if (c == NULL) return JS_NULL;
    if (!form_is_form_associated(ctx, c)) return JS_NULL;
    cw = node_wrap(ctx, c);
    owner = html_form_owner_of(ctx, cw);
    JS_FreeValue(ctx, cw);
    return owner;
}

/* Its own install and not a parameter on html_form_install_control_members, because a `label` is not a control
   and neither of these members comes from §4.10.2's categories: the row list there carries a `cat` bit each of
   those getters asserts, and a label has no bit to carry. Same split as §4.11.4's dialog — this file owns the
   algorithm, core/html/html_element.c owns the prototype. */
void html_form_install_label_members(JSContext *ctx, JSValueConst label_proto)
{
    DCHECK(g_atom_owner != JS_ATOM_NULL,
           "§4.10.4's label members were installed before html_form_declare minted the form-owner slot key");
    DCHECK(JS_IsObject(label_proto), "§4.10.4's label members were installed with no HTMLLabelElement prototype");
    idl_install_accessor(ctx, label_proto, "control", js_label_control, 0, -1);
    idl_install_accessor(ctx, label_proto, "form", js_label_form, 0, -1);
}

/* ---- HTML §4.10.16 "The legend element"'s `form` --------------------------------------------------------
 *
 * §4.10.16: "The form IDL attribute's behavior depends on whether the legend element is in a fieldset element
 * or not. If the legend has a fieldset element as its parent, then the form IDL attribute must return the same
 * value as the form IDL attribute on that fieldset element. Otherwise, it must return null."
 *
 * THE PARENT, NOT AN ANCESTOR, and the difference is observable: `<fieldset><div><legend>` answers null while
 * `<fieldset><legend>` answers the fieldset's form. A walk to the nearest ancestor `fieldset` would be the
 * §4.10.4 mistake one section over — a wrong value rather than a missing one — and this member has no
 * fallback arm to reach for either, because a `legend` is not a form-associated element, has no form owner and
 * has no `form` content attribute for §4.10.18.3 step 4 to look up.
 *
 * "THE SAME VALUE AS THE form IDL ATTRIBUTE ON THAT fieldset ELEMENT" IS THAT MEMBER AND NOT ITS ALGORITHM, so
 * this calls js_form_control_form rather than html_form_owner_of. The two answer alike today and are not the
 * same claim: §4.10.18.3's getter is the member, and a step added to it — which is where a fieldset-specific
 * rule would land — is a step this section's own words say a legend takes with it. One implementation, two
 * callers, and nothing to drift.
 *
 * THE PARENT TEST IS THE CALLEE'S BRAND CHECK ASKED EARLY, which is what makes that call unable to throw: both
 * are form_node_is against the `fieldset` tag, so the null arm this section states is taken for exactly the
 * receivers Web IDL §3.7.6 "Attributes" would have refused, and a `legend` whose parent is a FOREIGN-namespace
 * element with the local name `fieldset` answers null rather than raising a TypeError a page never asked for. */
static bool form_legend_receiver(JSContext *ctx, JSValueConst this_val, const char *member)
{
    return form_receiver_is(ctx, this_val, "HTMLLegendElement", "legend", member);
}

static JSValue js_legend_form(JSContext *ctx, JSValueConst this_val, int magic)
{
    lxb_dom_node_t *parent;
    JSValue parent_wrap, owner;

    (void)magic;
    if (!form_legend_receiver(ctx, this_val, "form")) return JS_EXCEPTION;
    parent = node_of(this_val)->parent;
    if (!form_node_is(parent, "fieldset")) return JS_NULL;          /* "Otherwise, it must return null." */
    parent_wrap = node_wrap(ctx, parent);
    owner = js_form_control_form(ctx, parent_wrap, FC_FIELDSET);
    JS_FreeValue(ctx, parent_wrap);
    DCHECK(!JS_IsException(owner),
           "§4.10.16's `form` was refused by Web IDL §3.7.6 \"Attributes\"' brand check, on a receiver this file "
           "had just tested with the same predicate that check uses — form_node_is against the `fieldset` tag — "
           "so the two have been allowed to disagree about what an HTMLFieldSetElement is");
    return owner;
}

/* Its own install for the reason §4.10.4's is: a `legend` carries no §4.10.2 category row, so this member comes
   from no `cat` bit and cannot ride the control list's loop. */
void html_form_install_legend_members(JSContext *ctx, JSValueConst legend_proto)
{
    DCHECK(g_atom_owner != JS_ATOM_NULL,
           "§4.10.16's `form` was installed before html_form_declare minted the form-owner slot key");
    DCHECK(JS_IsObject(legend_proto), "§4.10.16's `form` was installed with no HTMLLegendElement prototype");
    idl_install_accessor(ctx, legend_proto, "form", js_legend_form, 0, -1);
}

/* HTML §4.10.19.5 Enabling and disabling form controls' "a form control is disabled", over the element node. */
static bool form_node_is_disabled(lxb_dom_node_t *n)
{
    lxb_dom_node_t *a;

    if (!n || n->type != LXB_DOM_NODE_TYPE_ELEMENT) return false;
    if (has_attr(lxb_dom_interface_element(n), "disabled")) return true;
    /* "a descendant of a fieldset whose disabled attribute is specified, and not a descendant of that
       fieldset's FIRST legend element child" — the legend carve-out is what keeps a disabled fieldset's own
       caption interactive, and leaving it out disables exactly the controls a page put there. */
    for (a = n->parent; a; a = a->parent) {
        lxb_dom_node_t *leg;

        if (!tag_is(a, "fieldset") || !has_attr(lxb_dom_interface_element(a), "disabled")) continue;
        for (leg = a->first_child; leg; leg = leg->next)
            if (tag_is(leg, "legend")) break;
        if (leg) {
            lxb_dom_node_t *u;
            bool inside = false;
            for (u = n; u && u != a; u = u->parent)
                if (u == leg) { inside = true; break; }
            if (inside) continue;
        }
        return true;
    }
    return false;
}

bool html_form_control_is_disabled(JSContext *ctx, JSValueConst wrap)
{
    (void)ctx;
    return form_node_is_disabled(node_of(wrap));
}

static bool option_is_disabled(lxb_dom_node_t *opt);   /* §4.10.10's, defined with the list of options below */

bool html_element_actually_disabled(JSContext *realm, lxb_dom_node_t *n, bool *kind)
{
    lxb_dom_node_t *sel;
    JSValue wrap;

    DCHECK(kind != NULL, "HTML §4.15's actually disabled was asked with nowhere to state the element's kind");
    *kind = false;
    if (!n || n->type != LXB_DOM_NODE_TYPE_ELEMENT) return false;
    if (tag_is(n, "button") || tag_is(n, "input") || tag_is(n, "select") || tag_is(n, "textarea") ||
        tag_is(n, "fieldset")) {
        /* A fieldset's "disabled fieldset" (§4.10.15) is the same two conditions as §4.10.19.5's. */
        *kind = true;
        return form_node_is_disabled(n);
    }
    if (tag_is(n, "optgroup") || tag_is(n, "option")) {
        *kind = true;
        if (tag_is(n, "optgroup") ? has_attr(lxb_dom_interface_element(n), "disabled") : option_is_disabled(n))
            return true;
        sel = html_option_nearest_ancestor_select(n);
        return sel != NULL && form_node_is_disabled(sel);
    }
    /* A form-associated custom element is one with a wrapper whose definition says so; a node no realm has
       wrapped is none. */
    wrap = node_wrap_peek(n);
    if (realm == NULL || JS_IsUndefined(wrap) || !custom_elements_is_form_associated(realm, wrap)) return false;
    *kind = true;
    return form_node_is_disabled(n);
}

/* THE STATES §4.10.5.3.6's `readonly` ATTRIBUTE APPLIES TO — the twelve text-entry states, which is the
   standard's own list and not a summary of it: the attribute is declared in the bookkeeping of Text, Search,
   Telephone, URL, Email, Password, Date, Month, Week, Time, Local Date and Time and Number, and in no other.
   Hidden, Range, Color, Checkbox, Radio Button, File Upload and the four button states do not have it, so a
   `readonly` written on one of those is an attribute with no meaning rather than one that immobilises it. */
static bool input_readonly_applies(HtmlInputState st)
{
    switch (st) {
    case INPUT_STATE_TEXT: case INPUT_STATE_SEARCH: case INPUT_STATE_TEL: case INPUT_STATE_URL:
    case INPUT_STATE_EMAIL: case INPUT_STATE_PASSWORD: case INPUT_STATE_DATE: case INPUT_STATE_MONTH:
    case INPUT_STATE_WEEK: case INPUT_STATE_TIME: case INPUT_STATE_DATETIME_LOCAL: case INPUT_STATE_NUMBER:
        return true;
    default:
        return false;
    }
}

bool html_form_input_is_mutable(JSContext *ctx, JSValueConst wrap)
{
    lxb_dom_node_t *n = node_of(wrap);
    HtmlInputState st = html_form_input_state(n);

    DCHECK(st != INPUT_STATE_NONE,
           "§4.10.5.1's mutability was asked of something that is not an `input` element — every other form "
           "control's editability is its own section's question (a `textarea` has its own readonly, a `select` "
           "has none at all), and answering it from this one would be that section's algorithm in the wrong "
           "file");
    if (html_form_control_is_disabled(ctx, wrap)) return false;
    return !(input_readonly_applies(st) && has_attr(lxb_dom_interface_element(n), "readonly"));
}

bool html_form_textarea_is_mutable(JSContext *ctx, JSValueConst wrap)
{
    lxb_dom_node_t *n = node_of(wrap);

    DCHECK(html_form_is_textarea(n), "§4.10.11's mutability was asked of something that is not a `textarea`");
    return !html_form_control_is_disabled(ctx, wrap) && !has_attr(lxb_dom_interface_element(n), "readonly");
}

/* ---- what the entry list reads off a control ---------------------------------------------------------------
 * §4.10.22.4 walks controls it never received as a receiver, so the two pieces of state a control's entry is
 * made of are reachable by ELEMENT rather than only through the IDL accessor installed on its prototype. The
 * accessor's `magic` picks the DEFAULT that applies with no assigned state, and the tag is what decides it. */
JSValue html_form_control_value(JSContext *ctx, JSValueConst wrap)
{
    lxb_dom_node_t *n = node_of(wrap);

    /* An `input`'s value is §4.10.5.1's, sanitized and mode-dependent — so the entry list and the constraint
       validation read the SAME value the IDL attribute answers, which is the whole point of one accessor:
       `<input type=url value=" http://x ">` reported a typeMismatch a browser does not, because a browser
       stripped that whitespace before anything looked at the value. */
    if (html_form_input_state(n) != INPUT_STATE_NONE) return input_value_get(ctx, wrap);
    return js_ctrl_get_value(ctx, wrap,
                             tag_is(n, "textarea") ? CTRL_TEXTAREA : tag_is(n, "option") ? CTRL_OPTION
                                                                                         : CTRL_ATTRIBUTE);
}

bool html_form_control_checked(JSContext *ctx, JSValueConst wrap)
{
    JSValue v = js_ctrl_get_checked(ctx, wrap, 0);
    bool b = JS_ToBool(ctx, v);

    JS_FreeValue(ctx, v);
    return b;
}

const char *html_form_control_name(JSValueConst wrap, size_t *plen)
{
    lxb_dom_element_t *el = form_elem_of(wrap);

    *plen = 0;
    return el ? attr_of(el, "name", plen) : NULL;
}

/* Step 5.7's value IS §4.10.5.4's DEFAULT/ON MODE — "if the field element has a `value` attribute specified,
   then let value be the value of that attribute; otherwise, let value be the string `on`" is that mode's getter
   word for word, which is why the default is a word and not the empty string. So it is one algorithm and this
   is where the entry list asks for it, never a second copy that reads the slot the value mode writes: a
   `box.value = location.hash` is an assignment in DEFAULT/ON mode and lands on the CONTENT ATTRIBUTE, where the
   attribute's concolic value keeps it a source. */
JSValue html_form_checkbox_value(JSContext *ctx, JSValueConst wrap)
{
    HtmlInputState st = html_form_input_state(node_of(wrap));

    DCHECK(st == INPUT_STATE_CHECKBOX || st == INPUT_STATE_RADIO,
           "§4.10.22.4 step 5.7's value was asked of a control that is not an `input` in the Checkbox or Radio "
           "Button state — those are the two states html_form_field_kind answers FORM_FIELD_CHECKBOX for");
    return input_value_get(ctx, wrap);
}

FormFieldKind html_form_field_kind(JSContext *ctx, JSValueConst wrap)
{
    lxb_dom_node_t *n = node_of(wrap);
    size_t nlen = 0;
    HtmlInputState st;

    if (!n || n->type != LXB_DOM_NODE_TYPE_ELEMENT) return FORM_FIELD_OTHER;
    if (tag_is(n, "select")) return FORM_FIELD_SELECT;
    if (!tag_is(n, "input")) {
        /* A `textarea` and a `button` both take step 5.11's "otherwise". A FACE is asked LAST here and FIRST in
           the chain, which costs nothing: nothing else can answer true for it. */
        return custom_elements_is_form_associated(ctx, wrap) ? FORM_FIELD_FACE : FORM_FIELD_OTHER;
    }
    st = html_form_input_state(n);
    if (st == INPUT_STATE_IMAGE) return FORM_FIELD_IMAGE_BUTTON;
    if (st == INPUT_STATE_CHECKBOX || st == INPUT_STATE_RADIO) return FORM_FIELD_CHECKBOX;
    if (st == INPUT_STATE_FILE) return FORM_FIELD_FILE;
    if (st == INPUT_STATE_HIDDEN) {
        const char *name = attr_of(lxb_dom_interface_element(n), "name", &nlen);
        if (ascii_ci_is(name, nlen, "_charset_")) return FORM_FIELD_CHARSET;
    }
    return FORM_FIELD_OTHER;
}

bool html_form_has_datalist_ancestor(JSValueConst wrap)
{
    lxb_dom_node_t *n = node_of(wrap), *a;

    if (!n) return false;
    for (a = n->parent; a; a = a->parent)
        if (tag_is(a, "datalist")) return true;
    return false;
}

/* §3.2.6's AUTO-DIRECTIONALITY FORM-ASSOCIATED ELEMENTS, as a predicate over a NODE — the list two callers
   need and neither of them owns. §3.2.6's auto directionality reads such an element's VALUE instead of its
   text, and §4.10.22.4 step 5.11 submits such an element's directionality as a second entry; those are two
   uses of one list, and a second copy of it is the second answer that is always subtly wrong. */
bool html_form_is_auto_directionality_face(const lxb_dom_node_t *n)
{
    HtmlInputState st;

    if (!n || n->type != LXB_DOM_NODE_TYPE_ELEMENT) return false;
    if (tag_is((lxb_dom_node_t *)n, "textarea")) return true;
    st = html_form_input_state(n);
    /* The TEXT state is the missing-value AND invalid-value default, so an absent or unrecognised `type` is in
       it — which is why an unknown keyword answers true here rather than false. */
    switch (st) {
    case INPUT_STATE_HIDDEN: case INPUT_STATE_TEXT: case INPUT_STATE_SEARCH: case INPUT_STATE_TEL:
    case INPUT_STATE_URL: case INPUT_STATE_EMAIL: case INPUT_STATE_PASSWORD: case INPUT_STATE_SUBMIT:
    case INPUT_STATE_RESET: case INPUT_STATE_BUTTON:
        return true;
    default:
        return false;
    }
}

/* §3.2.6's ONE type-specific Undefined case: an `input` in the TELEPHONE state is 'ltr' whatever surrounds it,
   because a phone number is read left to right in every script. */
bool html_form_is_telephone_input(const lxb_dom_node_t *n)
{
    return html_form_input_state(n) == INPUT_STATE_TEL;
}

bool html_form_needs_dirname_entry(JSValueConst wrap)
{
    lxb_dom_node_t *n = node_of(wrap);
    size_t dlen = 0;

    if (!n || n->type != LXB_DOM_NODE_TYPE_ELEMENT) return false;
    if (!attr_of(lxb_dom_interface_element(n), "dirname", &dlen) || !dlen) return false;
    return html_form_is_auto_directionality_face(n);
}

/* ---- §4.10.7's LIST OF OPTIONS, and §4.10.7's SELECTEDNESS SETTING ALGORITHM ---------------------------------
 *
 * SELECTEDNESS IS §4.10.10's OWN STATE and lives in core/html/html_option.c, which owns the two booleans and the
 * `selected` member that writes them. What is HERE is the half that is a fact about a SELECT and not about an
 * option: the list of options, and the algorithm §4.10.7 states over it.
 *
 * THE ALGORITHM IS A WRITE, AND IT USED TO BE A READ-TIME NORMALIZATION INSIDE html_form_selected_options. That
 * was correct for every reader that went through this file and silently wrong for one that did not: a sibling
 * `option.selected` read answered the state before the collapse, so a single-select could report TWO options
 * selected through §4.10.10's member while reporting one through §4.10.22.4's entry list. The algorithm sets
 * SELECTEDNESS, so it is written as the thing that sets it, once, and every reader reads the state afterwards. */

/* An option's DISABLEDNESS, §4.10.10's own steps — its `disabled` attribute, or the first ancestor optgroup's,
   stopping at a select/hr/datalist/option. NOT the form-control rule: an option is not a form control. */
static bool option_is_disabled(lxb_dom_node_t *opt)
{
    lxb_dom_node_t *a;

    if (has_attr(lxb_dom_interface_element(opt), "disabled")) return true;
    for (a = opt->parent; a; a = a->parent) {
        if (tag_is(a, "select") || tag_is(a, "hr") || tag_is(a, "datalist") || tag_is(a, "option")) return false;
        if (tag_is(a, "optgroup")) return has_attr(lxb_dom_interface_element(a), "disabled");
    }
    return false;
}

/* "node is an optgroup element and node has an ancestor optgroup in between itself and select". */
static bool optgroup_is_nested(lxb_dom_node_t *node, lxb_dom_node_t *select)
{
    lxb_dom_node_t *a;

    if (!tag_is(node, "optgroup")) return false;
    for (a = node->parent; a && a != select; a = a->parent)
        if (tag_is(a, "optgroup")) return true;
    return false;
}

/* §4.10.7 "to get the list of options given a select element select", verbatim — see html_form.h for why it
   is EXPORTED rather than static: the list is what every member §4.10.7 declares over the options collection
   is defined in terms of, and those members do not all live in this file. */
lxb_dom_node_t *html_form_option_list_walk_next(lxb_dom_node_t *select, lxb_dom_node_t *node)
{
    DCHECK(select != NULL, "a list of options was walked over no select");
    if (node == NULL) return select->first_child;
    if (!(tag_is(node, "select") || tag_is(node, "hr") || tag_is(node, "option") || tag_is(node, "datalist") ||
          optgroup_is_nested(node, select)) &&
        node->first_child)
        return node->first_child;
    while (node != select && !node->next) node = node->parent;
    return node == select ? NULL : node->next;
}

JSValue html_form_select_option_list(JSContext *ctx, lxb_dom_node_t *select)
{
    JSValue arr = JS_NewArray(ctx);
    lxb_dom_node_t *node = select ? html_form_option_list_walk_next(select, NULL) : NULL;
    uint32_t k = 0;

    CHECK(!JS_IsException(arr), "forms: OOM building a select's list of options");
    for (; node; node = html_form_option_list_walk_next(select, node))
        if (tag_is(node, "option")) JS_SetPropertyUint32(ctx, arr, k++, node_wrap(ctx, node));
    return arr;
}

/* §4.10.7's DISPLAY SIZE: the `size` attribute parsed as a non-negative integer, or 4 when `multiple` is
   present and 1 otherwise. */
static long select_display_size(lxb_dom_element_t *sel)
{
    size_t len = 0, i;
    const char *v = attr_of(sel, "size", &len);
    long r = 0;

    if (!v || !len) return has_attr(sel, "multiple") ? 4 : 1;
    for (i = 0; i < len; i++) {
        if (v[i] < '0' || v[i] > '9') return has_attr(sel, "multiple") ? 4 : 1;
        r = r * 10 + (v[i] - '0');
        if (r > 1000000) return r;   /* the value only ever decides "is it 1", so magnitude past this is moot */
    }
    return r;
}

JSValue html_form_placeholder_label_option(JSContext *ctx, JSValueConst select)
{
    lxb_dom_node_t *n = node_of(select);
    lxb_dom_element_t *sel = n ? lxb_dom_interface_element(n) : NULL;
    JSValue list, first, value, r = JS_NULL;
    size_t vlen = 0;
    const char *v;

    /* §4.10.7's three conditions, in the order it states them: `required` is specified, the display size is 1,
       and the FIRST option in the list of options has the empty string as its value and the select — not an
       optgroup — as its parent. */
    if (!sel || !has_attr(sel, "required") || select_display_size(sel) != 1) return JS_NULL;
    list = html_form_select_option_list(ctx, n);
    if (js_array_len(ctx, list) == 0) { JS_FreeValue(ctx, list); return JS_NULL; }
    first = JS_GetPropertyUint32(ctx, list, 0);
    JS_FreeValue(ctx, list);
    if (node_of(first) && node_of(first)->parent == n) {
        value = html_form_control_value(ctx, first);
        v = JS_ToCStringLen(ctx, &vlen, value);
        if (v && !vlen) r = JS_DupValue(ctx, first);
        if (v) JS_FreeCString(ctx, v);
        JS_FreeValue(ctx, value);
    }
    JS_FreeValue(ctx, first);
    return r;
}

/* §4.10.7's SELECTEDNESS SETTING ALGORITHM, both of its steps, as the WRITE the standard states:
 *   1. "If element's multiple attribute is absent, and element's display size is 1, and no option elements in
 *      the element's list of options have their selectedness set to true, then set the selectedness of the
 *      first option element in the list of options in tree order that is not disabled, if any, to true, and
 *      return."
 *   2. "If element's multiple attribute is absent, and two or more option elements in element's list of options
 *      have their selectedness set to true, then set the selectedness of all but the last option element with
 *      its selectedness set to true in the list of options in tree order to false."
 * Step 1 is why `<select name=x><option>a<option>b</select>` submits `x=a` with no `selected` attribute
 * anywhere. Every write goes through html_option_set_selectedness, which records nothing when the answer would
 * not change — so this being IDEMPOTENT is a property of the delta and not only of the arithmetic, which is
 * what lets §4.10.10's readers run it rather than each carrying a copy of its outcome. */
void html_form_selectedness_setting_algorithm(JSContext *ctx, lxb_dom_node_t *select)
{
    lxb_dom_element_t *sel;
    JSValue list;
    uint32_t len, i;
    bool multiple;
    int selected_n = 0, last_selected = -1, first_enabled = -1;

    DCHECK(select != NULL && tag_is(select, "select"),
           "§4.10.7's selectedness setting algorithm was run on something that is not a select element — it is "
           "stated over a select's LIST OF OPTIONS, so a caller that reached here with anything else has "
           "resolved an option's select wrongly");
    sel = lxb_dom_interface_element(select);
    multiple = has_attr(sel, "multiple");
    if (multiple) return;   /* both steps are conditioned on the attribute being ABSENT */
    list = html_form_select_option_list(ctx, select);
    len = js_array_len(ctx, list);
    for (i = 0; i < len; i++) {
        JSValue opt = JS_GetPropertyUint32(ctx, list, i);
        lxb_dom_node_t *on = node_of(opt);

        if (on && html_option_selectedness(lxb_dom_interface_element(on))) {
            selected_n++;
            last_selected = (int)i;
        }
        if (first_enabled < 0 && on && !option_is_disabled(on)) first_enabled = (int)i;
        JS_FreeValue(ctx, opt);
    }
    if (select_display_size(sel) == 1 && selected_n == 0) {                     /* step 1 */
        if (first_enabled >= 0) {
            JSValue opt = JS_GetPropertyUint32(ctx, list, (uint32_t)first_enabled);

            html_option_set_selectedness(ctx, element_of_value(opt), true);
            JS_FreeValue(ctx, opt);
        }
        JS_FreeValue(ctx, list);
        return;   /* "and return" — the step's own last clause, and step 2 has nothing to clear anyway */
    }
    if (selected_n >= 2) {                                                      /* step 2 */
        for (i = 0; i < len; i++) {
            JSValue opt;

            if ((int)i == last_selected) continue;   /* "all but the LAST" */
            opt = JS_GetPropertyUint32(ctx, list, i);
            if (node_of(opt)) html_option_set_selectedness(ctx, element_of_value(opt), false);
            JS_FreeValue(ctx, opt);
        }
    }
    JS_FreeValue(ctx, list);
}

/* THE SELECT WHOSE LIST OF OPTIONS HOLDS THIS OPTION, or NULL — what §4.10.10's "cause the element to ask for a
   reset" needs, since §4.10.7 states the reset over "an option element in the list of options". MEMBERSHIP IS
   NOT AN ANCESTOR TEST and is not re-derived here: the nearest `select` ancestor is only a CANDIDATE, because
   §4.10.7's walk stops descending at a nested `optgroup`, a `datalist`, an `hr` and an `option`, so an option
   inside one of those has a select ancestor and is in no list of options. The candidate's own list is what
   decides, which keeps ONE statement of what that list is. */
lxb_dom_node_t *html_form_select_of_option(JSContext *ctx, lxb_dom_node_t *opt)
{
    lxb_dom_node_t *a, *select = NULL;
    JSValue list;
    uint32_t len, i;
    bool found = false;

    if (!opt) return NULL;
    for (a = opt->parent; a; a = a->parent)
        if (tag_is(a, "select")) { select = a; break; }
    if (!select) return NULL;
    list = html_form_select_option_list(ctx, select);
    len = js_array_len(ctx, list);
    for (i = 0; i < len && !found; i++) {
        JSValue o = JS_GetPropertyUint32(ctx, list, i);

        found = node_of(o) == opt;
        JS_FreeValue(ctx, o);
    }
    JS_FreeValue(ctx, list);
    return found ? select : NULL;
}

JSValue html_form_selected_options(JSContext *ctx, JSValueConst select)
{
    lxb_dom_node_t *n = node_of(select);
    JSValue list, out = JS_NewArray(ctx);
    uint32_t len, i, k = 0;

    CHECK(!JS_IsException(out), "forms: OOM building a select's selected options");
    if (!n || !tag_is(n, "select")) return out;
    /* THE ALGORITHM RUNS, AND THEN THE STATE IS READ. It used to be inlined below as a normalization this
       function applied to its own answer and stored nowhere, which made `select.selectedOptions` right and left
       every other reader of selectedness — §4.10.10's `selected` member above all — looking at the state before
       the collapse. See core/html/html_option.h for why running it at the read is this engine's spelling of
       §4.10.7's own invocation points rather than a narrowing of them. */
    html_form_selectedness_setting_algorithm(ctx, n);
    list = html_form_select_option_list(ctx, n);
    len = js_array_len(ctx, list);
    for (i = 0; i < len; i++) {
        JSValue opt = JS_GetPropertyUint32(ctx, list, i);
        lxb_dom_node_t *on = node_of(opt);

        /* §4.10.22.4 step 5.6's own condition: selectedness true AND not disabled. */
        if (on && html_option_selectedness(lxb_dom_interface_element(on)) && !option_is_disabled(on))
            JS_SetPropertyUint32(ctx, out, k++, JS_DupValue(ctx, opt));
        JS_FreeValue(ctx, opt);
    }
    JS_FreeValue(ctx, list);
    return out;
}

/* §3.1.1 document.forms — every form in the document, in tree order. */

/* Declared once per AGENT, installed per realm — see hyperlink.c for why the split exists at all. */
static int g_id_submit = -1, g_id_reqsubmit = -1, g_id_val_input = -1, g_id_val_textarea = -1,
           g_id_val_option = -1, g_id_checked = -1, g_id_button_type = -1, g_id_option_label = -1;

void html_form_declare(JSContext *ctx)
{
    /* §4.10.18.3's form-owner slot key — a Symbol, so the owner is not a string property of this engine's
       invention sitting on every form-associated element where a page can see it. Minted once per AGENT,
       beside the member declarations, because the key identifies the same slot in every realm. */
    DCHECK(JS_IsUndefined(g_owner_key), "html_form_declare ran twice — one instance is one agent");
    g_owner_key = JS_NewPrivateSymbol(ctx, "formOwner");
    CHECK(!JS_IsException(g_owner_key), "the form-owner slot key allocation failed");
    g_atom_owner = JS_ValueToAtom(ctx, g_owner_key);
    CHECK(g_atom_owner != JS_ATOM_NULL, "the form-owner slot key could not be interned");
    html_form_named_declare(ctx);   /* §4.10.3's named properties: the class every form element is wrapped with */
    /* §4.10.22.3's own per-form boolean, under a Symbol of its own for the same reason: step 5's
       non-reentrancy is state ON THE FORM, and a page must not be able to see or write it. */
    g_firing_key = JS_NewPrivateSymbol(ctx, "firingSubmissionEvents");
    CHECK(!JS_IsException(g_firing_key), "the firing-submission-events slot key allocation failed");
    g_atom_firing = JS_ValueToAtom(ctx, g_firing_key);
    CHECK(g_atom_firing != JS_ATOM_NULL, "the firing-submission-events slot key could not be interned");
    g_planned_key = JS_NewPrivateSymbol(ctx, "plannedNavigation");
    CHECK(!JS_IsException(g_planned_key), "the planned-navigation slot key allocation failed");
    g_atom_planned = JS_ValueToAtom(ctx, g_planned_key);
    CHECK(g_atom_planned != JS_ATOM_NULL, "the planned-navigation slot key could not be interned");
    /* §4.10.22.10's SubmitEvent, which step 5.6 fires; §4.10.22.11's FormDataEvent, which §4.10.22.4 step 7
       fires; and §4.10.22.4's own per-form flag key — declared from here because all three are §4.10's and
       this file is §4.10's declaration point. */
    submit_event_init(ctx);
    form_data_event_init(ctx);
    form_entry_list_declare(ctx);
    /* §4.10.21's constraint validation, declared from here for the same reason: its members go on the control
       interfaces §4.10 owns the prototypes of, and step 5.4 above is its caller. */
    constraint_validation_declare(ctx);
    /* §4.10.5.4's `files` and §4.10.5.1.17's list of selected files behind it, declared here for exactly the
       same reason: the member goes on HTMLInputElement.prototype, which §4.10 owns, and the algorithm belongs
       to the file that owns the value. Without this line the whole of input_value.c's file half was code no
       realm installed — an interface member reporting itself built and not existing. */
    input_value_declare(ctx);
    /* §4.10.5.4's showPicker(), declared here for the same reason `files` is — its member goes on
       HTMLInputElement.prototype and §4.10 owns that prototype — and it must come AFTER the line above,
       because the algorithm it ends in is input_value.c's update the file selection. */
    input_picker_declare(ctx);
    /* §4.10.20's text control selection APIs, declared here for the same reason `files` and `showPicker()`
       are: their members go on HTMLInputElement.prototype and HTMLTextAreaElement.prototype, which §4.10 owns,
       and the relevant value they operate on is this file's and input_value.c's. It comes AFTER input_value's
       line because the algorithms behind it read that component's value. */
    text_control_selection_declare(ctx);
    /* §6.4's USER ACTIVATION STATE — declared here because §6.4.1's per-Window record has to exist BEFORE the
       first realm is built (a realm that missed it answers §7.4.2.4's sticky-activation conjunct out of a
       record that is not there), and this is the declaration point core/html reaches the agent through. It is
       not §4.10's section; when core/html grows a declaration point that is not a form's, this line is one of
       the ones that belongs to it. */
    user_activation_init(ctx);
    /* §6.10's CLOSE WATCHERS — §6.10.2's manager and its algorithms, and §6.10.3's `CloseWatcher` interface,
       which that file declares from the same call — here for exactly the reason the line above is and subject to
       the same caveat about whose section this is: its per-Window record has to exist BEFORE the first realm
       is built, because §6.4.2 step 5.2 notifies one on every activation and a realm that missed the install
       has none. It comes AFTER user_activation's line because that is the caller — core/html/user_activation.c
       performs step 5.2 — and reading the two in this order is how the dependency reads in §6.4.2 itself. */
    close_watcher_init(ctx);
    /* BOTH submission members register their own step definition rather than declaring arguments to the args
       machine, so both install through the installer for that kind — see idl_install_step_method. `submit()`
       is one because §4.10.22.4's `formdata` event is the page's code and it runs on that path too. */
    g_id_submit = JS_RegisterStepDef(JS_GetRuntime(ctx), &js_submit_def);
    g_id_reqsubmit = JS_RegisterStepDef(JS_GetRuntime(ctx), &js_reqsubmit_def);
    g_id_actsubmit = JS_RegisterStepDef(JS_GetRuntime(ctx), &js_actsubmit_def);
    g_plan_stepid = JS_RegisterStepDef(JS_GetRuntime(ctx), &plan_def);
    /* §4.10.5.4's `value` takes a DOMString like the others, and input_value.c decides what its four modes do
       with it — including the File Upload state's throw, which reaches the page because a setter's exception
       propagates out of the args machine like any other. */
    g_id_val_input = idl_setter_id(ctx, IDL_DOMSTRING, false, js_input_set_value, 0);
    g_id_val_textarea = idl_setter_id(ctx, IDL_DOMSTRING, false, js_ctrl_set_value, CTRL_TEXTAREA);
    g_id_val_option = idl_setter_id(ctx, IDL_DOMSTRING, false, js_ctrl_set_value, CTRL_OPTION);
    /* §4.10.5's `boolean checked`, declared as what the IDL declares. IDL_ANY was here on the ground that
       "ToBoolean is total", which is true of the conversion and silent about the value: §7.1.2's last step
       ("Return true") made `input.checked = cfg.on` the checked world for every unknown, and the body's own
       `JS_NewBool(JS_ToBool(val))` destroyed the taint one line later, so the crossing bought nothing it was
       kept for. IDL_BOOLEAN is IDL_CONCOLIC_FORKS and both worlds are submitted. */
    g_id_checked = idl_setter_id(ctx, IDL_BOOLEAN, false, js_ctrl_set_checked, 0);
    /* §4.10.6's `type` and §4.10.10's `label` — both `[CEReactions, ReflectSetter] DOMString`, so each
       setter is §2.6.1's one step and each getter is its own section's algorithm. Declared here because
       §4.10 is declared here, and installed below on the prototypes core/html/html_element.c hands over. */
    g_id_button_type = idl_setter_id(ctx, IDL_DOMSTRING, false, js_button_set_type, 0);
    g_id_option_label = idl_setter_id(ctx, IDL_DOMSTRING, false, js_option_set_label, 0);
}

void html_form_install(JSContext *ctx, JSValueConst form_proto, JSValueConst input_proto,
                       JSValueConst textarea_proto, JSValueConst option_proto,
                       JSValueConst button_proto)
{
    DCHECK(g_id_submit >= 0, "§4.10's members were installed before they were declared");
    DCHECK(JS_IsObject(form_proto), "the form members were installed with no HTMLFormElement.prototype");
    idl_install_accessor(ctx, form_proto, "elements", js_form_elements, 0, -1);
    idl_install_accessor(ctx, form_proto, "length", js_form_length, 0, -1);
    idl_install_step_method(ctx, form_proto, "submit", 0, g_id_submit);
    idl_install_step_method(ctx, form_proto, "requestSubmit", 0, g_id_reqsubmit);
    idl_install_accessor(ctx, input_proto, "value", js_input_get_value, 0, g_id_val_input);
    idl_install_accessor(ctx, textarea_proto, "value", js_ctrl_get_value, CTRL_TEXTAREA, g_id_val_textarea);
    idl_install_accessor(ctx, option_proto, "value", js_ctrl_get_value, CTRL_OPTION, g_id_val_option);
    idl_install_accessor(ctx, input_proto, "checked", js_ctrl_get_checked, 0, g_id_checked);
    /* §4.10.6's `type` and §4.10.10's `label`, each on the interface whose IDL declares it. Neither is a
       reflection row: both getters read state the attribute alone does not decide — the submit-button
       predicate's `command`/`commandfor`/parent for one, the option's collected text for the other. */
    idl_install_accessor(ctx, button_proto, "type", js_button_type, 0, g_id_button_type);
    idl_install_accessor(ctx, option_proto, "label", js_option_label, 0, g_id_option_label);
    constraint_validation_install(ctx, input_proto, textarea_proto);
    input_value_install(ctx, input_proto);   /* §4.10.5.4's `files`, on the prototype §4.10 owns */
    input_picker_install(ctx, input_proto);  /* §4.10.5.4's `showPicker()`, on the same prototype */
    /* §4.10.20's six members, on BOTH text-control prototypes — the section shares its algorithms across the
       two interfaces and each of them declares the members separately, which is why the install names both. */
    text_control_selection_install(ctx, input_proto, textarea_proto);
}

void html_form_free(JSRuntime *rt)
{
    html_form_named_free(rt);
    submit_event_free(rt);
    form_data_event_free(rt);
    form_entry_list_free(rt);
    constraint_validation_free(rt);
    input_value_free();
    input_picker_free();
    text_control_selection_free(rt);
    user_activation_free();
    close_watcher_free(rt);
    /* The slot keys are the AGENT's, so they are released with the agent — a Symbol nobody frees is a live GC
       object the runtime's own walk counts as a leak. */
    JS_FreeAtomRT(rt, g_atom_owner);
    g_atom_owner = JS_ATOM_NULL;
    JS_FreeValueRT(rt, g_owner_key);
    g_owner_key = JS_UNDEFINED;
    JS_FreeAtomRT(rt, g_atom_firing);
    g_atom_firing = JS_ATOM_NULL;
    JS_FreeValueRT(rt, g_firing_key);
    g_firing_key = JS_UNDEFINED;
    JS_FreeAtomRT(rt, g_atom_planned);
    g_atom_planned = JS_ATOM_NULL;
    JS_FreeValueRT(rt, g_planned_key);
    g_planned_key = JS_UNDEFINED;
    g_plan_stepid = -1;
    g_id_actsubmit = -1;
}
