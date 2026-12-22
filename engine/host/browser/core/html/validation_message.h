/* HTML §4.10.21.3 "The constraint validation API"'s validationMessage: the "suitably localized message that the user
 * agent would show the user" for a control that does not satisfy its constraints, as Chrome 159.0.8154.112 words it in
 * en-US (InputType::ValidationMessage and the forms' other ValidationMessage members, and blink_strings.grd).
 *
 * Named residual. Not covered: a value written in the element's own language (Blink's Locale formats the numbers and
 * dates of a message by `lang`), and an email address's `xn--` domain in Unicode. Next diff builds: the two formats over
 * core/intl/date_time_format.h and core/intl/number_format.h. Absence shows as: `<input type=date lang=de>`'s
 * range message naming 01/02/2020 where Chrome names 02.01.2020. */
#ifndef ENGINE_HOST_BROWSER_CORE_HTML_VALIDATION_MESSAGE_H
#define ENGINE_HOST_BROWSER_CORE_HTML_VALIDATION_MESSAGE_H

#include <stddef.h>
#include <stdint.h>

#include <lexbor/dom/dom.h>

#include "quickjs.h"

/* The message for `el`, a control suffering from `flags` (constraint_validation.h's bits, CV_CUSTOM_ERROR handled by the
   caller), its value the `len` UTF-8 bytes at `value`. Owned. The empty string where Chrome shows none. */
JSValue validation_message_of(JSContext *ctx, lxb_dom_element_t *el, uint32_t flags, const char *value, size_t len);

#endif
