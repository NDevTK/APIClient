/* The text of a control as the components of core/editing/ read it: its code units and where its selection stands, beside the
 * code points and the lines core/layout/line_box.h counts it in. See editing_text.c. */
#ifndef ENGINE_HOST_BROWSER_CORE_EDITING_EDITING_TEXT_H
#define ENGINE_HOST_BROWSER_CORE_EDITING_EDITING_TEXT_H

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

#include "quickjs.h"
#include "core/html/text_control_selection.h"
#include "core/layout/line_box.h"

typedef struct {
    JSValue          string;   /* owned */
    const uint16_t  *s;
    size_t           n;
    uint16_t        *masked;   /* a password's, whose words are those of what it shows; NULL for another control */
    TextControlCaret at;
} EditingText;

/* Whether `el` is a text control the person selects in: an `input` with a text entry cursor position or a `textarea` that is not
   disabled. */
bool editing_text_is(JSContext *ctx, JSValueConst el);
/* The text of `el`, one of them, held until the close. */
void editing_text_open(JSContext *ctx, JSValueConst el, EditingText *t);
void editing_text_close(JSContext *ctx, EditingText *t);
/* The end of the selection a command moves. */
size_t editing_text_focus(const EditingText *t);
/* Layout counts a control's text in code points (line_box.h's sequence), its selection in code units. */
size_t editing_text_code_points(const EditingText *t, size_t units);
size_t editing_text_code_units(const EditingText *t, size_t code_points);
/* The line of the `n` > 0 of `v` a caret before character `at` stands on. */
size_t editing_text_line_of(const LineBoxSequenceLine *v, size_t n, size_t at, bool upstream);

#endif
