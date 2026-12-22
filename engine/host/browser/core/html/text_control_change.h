/* The change of a text control's value a person has not committed, for the `change` event of HTML §4.10.5.5 Common event
   behaviors and §6.6.4 Processing model's focus update steps: the value the control had before the person's first edit
   since the last commit, held in the element's internal slots and so per flow. See text_control_change.c. */
#ifndef ENGINE_HOST_BROWSER_CORE_HTML_TEXT_CONTROL_CHANGE_H
#define ENGINE_HOST_BROWSER_CORE_HTML_TEXT_CONTROL_CHANGE_H

#include <stdbool.h>

#include <lexbor/dom/dom.h>

#include "quickjs.h"

/* A person's edit of `wrap`, a text field or a textarea, is about to be made. */
void text_control_change_begins(JSContext *ctx, JSValueConst wrap);
/* It was made: where it brought back the value before the first one, nothing is left to commit. */
void text_control_change_made(JSContext *ctx, JSValueConst wrap);
/* The person commits what they edited: whether the value differs from the one before, which is then no longer held, the
   user validity being set. The caller fires `change`. False for an element that is no text control. */
bool text_control_change_commit(JSContext *ctx, JSValueConst wrap);
/* What the person edited is no change to commit any more: the control's type changed. */
void text_control_change_drop(JSContext *ctx, lxb_dom_element_t *el);

#endif
