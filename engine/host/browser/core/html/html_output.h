/* HTML §4.10.12 The output element: its default value override, and the members and the reset algorithm over it. */
#ifndef ENGINE_HOST_BROWSER_CORE_HTML_HTML_OUTPUT_H
#define ENGINE_HOST_BROWSER_CORE_HTML_HTML_OUTPUT_H

#include "quickjs.h"

/* Declared once per agent; the members are installed on each realm's HTMLOutputElement.prototype. */
void html_output_declare(JSContext *ctx);
void html_output_install(JSContext *ctx, JSValueConst proto);
void html_output_free(void);

/* The reset algorithm for output elements, as a function (owned) to call with the element as `this`: it replaces the
   element's children, which rests at each node. */
JSValue html_output_reset_function(JSContext *ctx);

#endif
