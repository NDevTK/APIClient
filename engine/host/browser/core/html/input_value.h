/* AN INPUT'S VALUE — HTML §4.10.5.1's VALUE SANITIZATION ALGORITHM and §4.10.5.4's four VALUE MODES.
 *
 * ONE PROBLEM: what `input.value` IS. It is not the `value` content attribute and it is not the slot a script
 * last wrote — it is the element's VALUE, a piece of state whose relationship to that attribute is decided by
 * the DIRTY VALUE FLAG and whose CONTENT is decided by the `type` attribute's state through an algorithm the
 * standard runs at four named moments. Every reader of a control's value — §4.10.21's constraint validation,
 * §4.10.22.4's entry list, and the IDL attribute itself — reads it through here, so they are right or wrong
 * TOGETHER: `<input type=url value=" http://x ">` reported a typeMismatch a browser does not, because a browser
 * stripped the leading and trailing whitespace before anything looked at the value. */
#ifndef ENGINE_HOST_BROWSER_CORE_HTML_INPUT_VALUE_H
#define ENGINE_HOST_BROWSER_CORE_HTML_INPUT_VALUE_H
#include <stdbool.h>

#include <lexbor/dom/dom.h>

#include "quickjs.h"
#include "core/html/html_form.h"

/* §4.10.5.4's MODES of the `value` IDL attribute. Each state of the `type` attribute names exactly one, and the
   getter AND the setter differ per mode — reading the mode wrong is a different bug from sanitizing wrong: a
   `type=hidden` assignment writes the CONTENT ATTRIBUTE (default mode) and a `type=text` one does not (value
   mode), and neither one is "store it in a slot". */
typedef enum {
    INPUT_VALUE_MODE_VALUE = 0,   /* the element's own value; the setter sets the dirty value flag and sanitizes */
    INPUT_VALUE_MODE_DEFAULT,     /* the `value` content attribute, or the empty string */
    INPUT_VALUE_MODE_DEFAULT_ON,  /* the `value` content attribute, or the string "on" */
    INPUT_VALUE_MODE_FILENAME,    /* "C:\fakepath\" + the first selected file, and a setter that mostly throws */
} HtmlInputValueMode;

/* WHICH MODE a state puts the `value` IDL attribute in — §4.10.5.1.1 through §4.10.5.1.21's own sentence, in
   one place. The three date-and-time states and Number/Range/Color are mode value like the text states;
   Checkbox and Radio Button are default/on; File Upload is filename; Hidden and the four button states are
   default. Nothing else asks this question twice. */
HtmlInputValueMode input_value_mode(HtmlInputState st);

/* §4.10.5.4's `value` IDL attribute, per mode. `wrap` is an `input` element's wrapper — every other control's
   value belongs to its own section (§4.10.11's textarea, §4.10.10's option) and does not come through here.
   The getter is OWNED; the setter answers JS_UNDEFINED, or JS_EXCEPTION for the filename mode's
   "InvalidStateError". A CONCOLIC survives both: the value slot and the attribute's concolic value hold the value
   itself, so `input.value = location.hash` reaches §4.10.22.4's entry list as the source it came from. */
JSValue input_value_get(JSContext *ctx, JSValueConst wrap);
/* An `input` in the value mode's current value, by element: its own where its dirty value flag is set, else its `value`
   attribute sanitized. Owned. */
JSValue input_value_current(JSContext *ctx, lxb_dom_element_t *el);
JSValue input_value_set(JSContext *ctx, JSValueConst wrap, JSValueConst val);

/* The text such an `input` shows: its value, except in a number field a person left a text in that is not its value (`5.`,
   `1e`). Owned. */
JSValue input_value_shown(JSContext *ctx, lxb_dom_element_t *el);
/* Whether the number field `el` shows a text that stands for no number (§4.10.21.1's suffering from bad input). */
bool input_value_is_bad_input(JSContext *ctx, lxb_dom_element_t *el);
/* A person's edit leaves `wrap` showing `text`: its value is what the text stands for, and its dirty value flag is set. */
void input_value_set_shown(JSContext *ctx, JSValueConst wrap, JSValueConst text);
/* What of `typed` (a string) goes into `wrap`'s one line of text in place of [`start`, `end`): all of it with its line breaks
   as spaces, and in a number field the characters of a number (core/html/number_text.h). Owned. */
JSValue input_value_admitted_text(JSContext *ctx, JSValueConst wrap, uint32_t start, uint32_t end, JSValueConst typed);
/* The value an arrow key steps the number field `wrap` to, Blink's InputType::StepUpFromLayoutObject: false for none.
   `*text` is owned; `*asks` is whether a beforeinput is asked first, which it is not for a value brought to its limit. */
bool input_value_spin(JSContext *ctx, JSValueConst wrap, bool up, JSValue *text, bool *asks);

/* SET THE ELEMENT'S VALUE, AND WITH IT THE DIRTY VALUE FLAG, AND NOTHING ELSE — §4.10.20's `setRangeText()`,
   whose own steps are "Set this element's dirty value flag to true" and then a splice of the relevant value.
   IT IS NOT THE `value` IDL SETTER and the difference is two of that setter's five steps: setRangeText does
   not invoke the VALUE SANITIZATION ALGORITHM (its steps never name it, and sanitizing a spliced value would
   move the offsets its own last step is about to set), and it does not run step 5's cursor move, which its
   last step contradicts by setting the selection range explicitly.
   The element must be in a state whose value mode is `value` — §4.10.20's offset members apply only to the
   five text states, so a caller that reaches here has already asked. */
void input_value_set_relevant(JSContext *ctx, JSValueConst wrap, JSValueConst val);

/* Whether a person can type free text into `wrap`: an `input` in one of the states of §4.10.5.1.2 through
   §4.10.5.1.6 (Text, Search, Telephone, URL, Email, Password), which is mutable (§4.10.5 "If the element is
   mutable, its value should be editable by the user"). */
bool input_value_user_types(JSContext *ctx, JSValueConst wrap);
/* Whether the person's keys edit `wrap`'s text: the states above, and Number. */
bool input_value_person_types(JSContext *ctx, JSValueConst wrap);

/* The person types text into `wrap`, which input_value_user_types answers true for. The typed text is the attacker
   source `src` (delivery `user-input`), declared by this component on first sight as one event of the typing
   sequence `event` names (concolic_declare_source_event). It becomes the element's
   value under the dirty value flag (§4.10.5: the flag "must be set to true whenever the user interacts with the
   control in a way that changes the value"), sanitized under the element's state, and the text entry cursor
   ends after it. */
void input_value_user_edit(JSContext *ctx, JSValueConst wrap, const char *src, const char *event);

/* §4.10.5's TYPE CHANGE STEPS — "When an input element's type attribute changes state, the user agent must run
   the following steps". A no-op for every element and attribute but an `input`'s `type`, like every other
   member of §4.9's attribute change steps.
   IT TAKES THE OLD VALUE because the hook fires AFTER the write, so the PREVIOUS state — which each of the
   three transfer branches and step 7 is a condition on — cannot be read off the element any more.
   ITS ONE CALL SITE is core/dom/element.c's element_attr_changed, beside media_element_attr_changed and
   html_option_attr_changed.

   Step 5 ("Signal a type change for the element. (The Radio Button state uses this, in particular.)") is
   core/html/input_checkedness.h's input_checkedness_attr_changed, called beside this. */
void input_value_attr_changed(JSContext *ctx, lxb_dom_element_t *el, const char *ns, const char *local,
                              const char *old_val, size_t old_len);

/* §4.10.5's reset algorithm: the dirty value flag and dirty checkedness flag false, the value and checkedness the
   content attributes', the list of selected files empty. */
void input_value_reset(JSContext *ctx, JSValueConst wrap);
/* §4.10.5's cloning steps for the value and its dirty value flag, for any two nodes; the checkedness is
   input_checkedness_cloned's. */
void input_value_cloned(JSContext *ctx, lxb_dom_node_t *src, lxb_dom_node_t *copy);

/* §4.10.5.4's `files`, declared once per AGENT and installed on HTMLInputElement.prototype — the same three
   calls §4.10.21's constraint validation makes, from the same places, because the member goes on a prototype
   §4.10 owns and the algorithm behind it is this file's. */
void input_value_declare(JSContext *ctx);
void input_value_install(JSContext *ctx, JSValueConst input_proto);
void input_value_free(void);

/* ---- §4.10.5.1.17's LIST OF SELECTED FILES ------------------------------------------------------------------
 *
 * "The input element represents a list of selected files, each file consisting of a filename, a file type, and
 * a file body." It is per-element, per-flow state held as the File API §5 FileList that IS it — see
 * input_value.c. Every one of these asserts that the control is in the File Upload state, because the list
 * belongs to that state and to no other; a caller that is not sure asks html_form_input_state first. */

/* §4.10.5.4's `files` getter as its algorithm: the element's FileList, or JS_NULL when the member does not
   apply. OWNED. It MINTS the empty list on first ask and stores it, because "the same object must be returned
   until the list of selected files changes". */
JSValue input_files_get(JSContext *ctx, JSValueConst wrap);
/* THE TWO READS THAT MINT NOTHING — for §4.10.21.1's "the list of selected files is empty" and §4.10.22.4 step
   5.8/5.9's walk, neither of which may create state by asking. `item` is OWNED, JS_UNDEFINED past the end. */
uint32_t input_files_count(JSContext *ctx, JSValueConst wrap);
JSValue  input_files_item(JSContext *ctx, JSValueConst wrap, uint32_t i);
/* "EMPTY the list of selected files" — §4.10.5.4's filename-mode setter, and §4.10.5.1's reset algorithm. A
   no-op when the list is already empty, which keeps the FileList's identity stable across it. */
void input_files_clear(JSContext *ctx, JSValueConst wrap);
/* §4.10.5.1.17's UPDATE THE FILE SELECTION: replace the list with `files` (a FileList), then queue the element
   task that fires `input` and then `change`. This is what a user's selection DOES, and the only way the list
   grows. */
void input_files_update(JSContext *ctx, JSValueConst wrap, JSValueConst files);
/* THE ENGINE-SIDE SELECTION — the entry that stands in for the user at this control's picker: ask
   core/file/file_device.c what this control's `accept` admits (at most one file unless `multiple`), and update
   the file selection with the answer. Answers how many files were selected; 0 leaves the control untouched,
   which is the prompt nobody chose in. A control that is not mutable selects nothing. */
uint32_t input_files_pick(JSContext *ctx, JSValueConst wrap);

#endif
