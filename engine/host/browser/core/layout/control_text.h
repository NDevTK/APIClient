/* The text a form control shows in place of its children: Blink's TextControlInnerEditorElement and its placeholder in a
 * text field or a textarea (HTML §15.5.16 "The input element as a text entry widget", §15.5.18 "The textarea element"), and
 * MenuListInnerElement in a select that is a drop-down box. Like an input button's label (core/layout/button_label.h) it is
 * a text sequence of the control's own box, so every walk measures and paints it with the control as its style.
 *
 * The control's default size replaces what the text would contribute (core/layout/layout_text_control.h).
 * Named residual. Not covered: a caret that blinks, and `::placeholder`'s own styles. Next diff builds: the placeholder's
 * pseudo-element record. Absence shows as: a placeholder in another colour than the page gave it. */
#ifndef ENGINE_HOST_BROWSER_CORE_LAYOUT_CONTROL_TEXT_H
#define ENGINE_HOST_BROWSER_CORE_LAYOUT_CONTROL_TEXT_H

#include <stdbool.h>
#include <stddef.h>

#include <lexbor/dom/dom.h>

#include "core/css/css_length.h"

typedef enum {
    CONTROL_TEXT_NONE = 0,   /* no such control */
    CONTROL_TEXT_FIELD,      /* an `input` in a text field's state: one line, `white-space: pre` */
    CONTROL_TEXT_AREA,
    CONTROL_TEXT_MENU_LIST
} ControlTextKind;
ControlTextKind control_text_kind(lxb_dom_element_t *el);

/* The texts a layout job has read, one per control asked, owned by the job. */
struct ControlText;
typedef struct { struct ControlText **slot; size_t cap, n; } ControlTextRecord;
void control_text_record_release(ControlTextRecord *r);

/* The `*len` UTF-8 bytes `el`, a control of some kind, shows: its value (a password's as one U+2022 a character), the
   `placeholder` where the value is empty, or the label of the select's selected option. Borrowed for the life of the
   current layout job, which sees no DOM write. An unknown value shows its example. */
const lxb_char_t *control_text(lxb_dom_element_t *el, size_t *len);
/* `input` `el`'s current value as its `*len` UTF-8 bytes, an unknown one's example, owned (lexbor_free). */
lxb_char_t *control_shown_value(lxb_dom_element_t *el, size_t *len);
/* Whether that text is the placeholder, which Chrome's sheet paints #757575. */
bool control_text_is_placeholder(lxb_dom_element_t *el);

/* The code point of the shown text the caret of `el` stands before, where `el` has the focus and its selection is
   collapsed and it can be edited; false for every other control. Where a line wraps there it stands at the end of the
   line before for `*upstream`. */
bool control_text_caret(JSContext *ctx, lxb_dom_element_t *el, size_t *at, bool *upstream);

/* Whether `el` has the focus: such a field shows its text uncut (Blink's TextControlElement::ValueForTextOverflow). A
   drop-down box's text is cut either way. */
bool control_text_has_focus(lxb_dom_element_t *el);

/* The characters `[*from, *to)` of the shown text the selection of `el` holds, where `el` has the focus and the selection is
   not empty. */
bool control_text_selected(JSContext *ctx, lxb_dom_element_t *el, size_t *from, size_t *to);

/* How far from `el`'s content edge its text starts on the physical axis `vertical` names: the inner editor is centred in a
   field and scrolled to its caret, and a drop-down box's inner element has its theme's padding. Zero for any other element. False ("not yet") when a
   size it reads was deferred. */
bool control_text_offset_ask(lxb_dom_element_t *el, bool vertical, CssPx *out);

#endif
