/* HTML §4.10.22.6 Resetting a form, reached by HTMLFormElement.reset() and a reset button's activation behavior. */
#ifndef ENGINE_HOST_BROWSER_CORE_HTML_FORM_RESET_H
#define ENGINE_HOST_BROWSER_CORE_HTML_FORM_RESET_H

#include "quickjs.h"

/* Declared once per agent; `reset` is installed on each realm's HTMLFormElement.prototype. */
void form_reset_declare(JSContext *ctx);
void form_reset_install(JSContext *ctx, JSValueConst form_proto);
void form_reset_free(void);

/* §4.10.3's reset() method steps as a function (owned) to call with the form as `this`, for a reset button: Chrome
   159.0.8154.112 ignores a reset button clicked by the form's own `reset` listener, as reset() is.

   Named residual. Not covered: a reset button's activation behavior is no [CEReactions] member, so the
   formResetCallback reactions it enqueues belong to the backup element queue, whose microtask runs them; here they
   run as the call ends. Next diff builds: an entry that leaves the element queue alone. Absence shows as: a
   formResetCallback running before `button.click()` returns. */
JSValue form_reset_function(JSContext *ctx);

#endif
