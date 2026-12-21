/* The activation behavior of DOM §2.9 "Dispatching events", for the HTML elements that define one this engine
   builds: following the hyperlink of an `a` or `area` (HTML §4.6.5, core/html/hyperlink.c), and the submit and
   reset buttons of §4.10.5.1.18 to §4.10.5.1.20 and §4.10.6 (core/html/html_form.c).

   An element is one kind or the other. The kind is fixed at the behavior's first entry and kept in `phase`,
   because a submission parks on the page's `submit` listeners, which may change the element.

   Named residual. Not covered: checkbox and radio inputs (HTML §4.10.5.1.15 and §4.10.5.1.16), `label` (§4.10.4)
   and `summary` (§4.11.2). Next diff builds: the inputs' behavior, which fires `input` and `change`, with the
   legacy-pre-activation behavior that toggles the checkedness; then the label's click on its labeled control and
   the summary's toggle of its details. Absence shows as: `checkbox.click()` leaving `checked` unchanged. */
#include "check.h"
#include "core/html/activation_behavior.h"
#include "core/html/html_form.h"
#include "core/html/hyperlink.h"

/* `phase` while a form control's behaviour runs; hyperlink.c's own phases are below it. */
#define ACTIVATION_FORM_CONTROL 0x80

bool activation_behavior_has(JSContext *ctx, JSValueConst el)
{
    return hyperlink_has_activation(ctx, el) || html_form_activation_has(ctx, el);
}

int activation_behavior_run(JSContext *ctx, JSStepHdr *h, JSValueConst el, JSValueConst ev, uint8_t *phase,
                            uint8_t *ua_phase, uint8_t *call_phase, JSValue *cb, int cb_cap, JSValue in,
                            uint32_t *req, JSValue **out_cb, int *out_argc)
{
    int r;

    if (*phase == 0 && *call_phase == 0 && html_form_activation_has(ctx, el)) *phase = ACTIVATION_FORM_CONTROL;
    if (*phase != ACTIVATION_FORM_CONTROL)
        return hyperlink_run_activation(ctx, h, el, ev, phase, ua_phase, call_phase, cb, cb_cap, in, req, out_cb,
                                        out_argc);
    r = html_form_activation_run(ctx, el, call_phase, cb, cb_cap, in, out_cb, out_argc);
    if (r > 0) return r;
    *phase = 0;
    return r < 0 ? JS_STEP_ABRUPT : JS_STEP_DONE;
}
