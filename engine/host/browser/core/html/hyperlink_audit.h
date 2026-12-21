/* HTML §4.6.7 "Hyperlink auditing": the `ping` requests of a followed hyperlink. See hyperlink_audit.c. */
#ifndef ENGINE_HOST_BROWSER_CORE_HTML_HYPERLINK_AUDIT_H
#define ENGINE_HOST_BROWSER_CORE_HTML_HYPERLINK_AUDIT_H

#include "quickjs.h"

/* Records and fetches a request to each URL of the `ping` attribute of the `a` or `area` element `el` of this realm's
   document, for a click that follows it to `target_url` (its href, parsed and serialized). Runs no page code. */
void hyperlink_audit_send(JSContext *ctx, JSValueConst el, const char *target_url);

#endif
