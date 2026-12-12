/* DOM §2.9 Dispatching events' activation behaviour, for the HTML elements that define one this engine builds:
 * HTML §4.6.5's follow the hyperlink for `a` and `area` (core/html/hyperlink.c), and §4.10.6's button and
 * §4.10.5.1.18-20's input activation behaviours (core/html/html_form.c). The events layer takes one pair, so the
 * kinds meet here and each is the element's own component's.
 *
 * An element is one kind or the other, so the dispatch picks by kind; which kind runs is fixed at the behaviour's
 * first entry and kept in `phase`, since a submission parks on the page's `submit` listeners and a listener may
 * change the element while it does. */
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
