/* HTML §4.10.4 The label element's activation behavior. */
#ifndef ENGINE_HOST_BROWSER_CORE_HTML_HTML_LABEL_H
#define ENGINE_HOST_BROWSER_CORE_HTML_HTML_LABEL_H

#include <stdbool.h>
#include <stdint.h>

#include "quickjs.h"

/* Whether `el` is a label with a labeled control. */
bool html_label_activation_has(JSContext *ctx, JSValueConst el);
/* The behavior for the click `ev`, as a request the dispatch machine parks on: it focuses the labeled control and
   clicks it. `phase` and `call_phase` are the caller's, zero at the first entry; the rest is step_call_run's. Answers
   0 when done, or the step code to return. */
int html_label_activation_run(JSContext *ctx, JSValueConst el, JSValueConst ev, uint8_t *phase, uint8_t *call_phase,
                              JSValue *cb, int cb_cap, JSValue in, JSValue **out_cb, int *out_argc);

#endif
