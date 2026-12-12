/* DOM §2.9's activation behaviour of an HTML element, the one pair core/events/event_target.c asks. See
   activation_behavior.c. */
#ifndef ENGINE_HOST_BROWSER_CORE_HTML_ACTIVATION_BEHAVIOR_H
#define ENGINE_HOST_BROWSER_CORE_HTML_ACTIVATION_BEHAVIOR_H

#include <stdbool.h>
#include <stdint.h>

#include "quickjs.h"
#include "quickjs-step.h"

/* Whether `el` has an activation behaviour: a hyperlink (§4.6.5) or a form control that claims the click
   (core/html/html_form.h's html_form_activation_has). */
bool activation_behavior_has(JSContext *ctx, JSValueConst el);
/* Runs it, with core/events/event_target.h's EventActivationRun contract. */
int activation_behavior_run(JSContext *ctx, JSStepHdr *h, JSValueConst el, JSValueConst ev, uint8_t *phase,
                            uint8_t *ua_phase, uint8_t *call_phase, JSValue *cb, int cb_cap, JSValue in,
                            uint32_t *req, JSValue **out_cb, int *out_argc);

#endif
