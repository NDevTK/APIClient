/* HTML §4.6.6 "Downloading resources": download the hyperlink. See hyperlink_download.c. */
#ifndef ENGINE_HOST_BROWSER_CORE_HTML_HYPERLINK_DOWNLOAD_H
#define ENGINE_HOST_BROWSER_CORE_HTML_HYPERLINK_DOWNLOAD_H

#include <stdbool.h>
#include <stdint.h>

#include "quickjs.h"
#include "core/frame/user_navigation_involvement.h"

/* Declared once per agent with the hyperlink members. */
void hyperlink_download_declare(JSContext *ctx);
void hyperlink_download_free(void);
/* Whether a click on the `a` or `area` element `el` downloads `url` (its href, parsed and serialized) and does not
   follow it. */
bool hyperlink_download_wanted(JSContext *ctx, JSValueConst el, const char *url);
/* Downloads the hyperlink of `el` to `url`, an address value (core/dom/document.h's document_url_value), as a call the
   activation behavior parks on, since the page's `navigate` listeners run: step_call_run's contract over `phase` and
   `cb`, which needs HYPERLINK_DOWNLOAD_CB_SLOTS. `el` and `url` are read on the first entry only. */
#define HYPERLINK_DOWNLOAD_CB_SLOTS 5
int hyperlink_download_call(JSContext *ctx, uint8_t *phase, JSValue *cb, int cb_cap, JSValueConst el, JSValueConst url,
                            UserNavigationInvolvement involvement, JSValue in, JSValue **out_cb, int *out_argc);

#endif
