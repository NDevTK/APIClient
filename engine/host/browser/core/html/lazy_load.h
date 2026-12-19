/* HTML §2.5.7 "Lazy loading attributes": the will lazy load element steps, an element's lazy load resumption steps
 * and its node document's lazy load intersection observer. See lazy_load.c. The attribute's keyword table is
 * lazy_loading_attribute.h. */
#ifndef ENGINE_HOST_BROWSER_CORE_HTML_LAZY_LOAD_H
#define ENGINE_HOST_BROWSER_CORE_HTML_LAZY_LOAD_H

#include <stdbool.h>

#include <lexbor/dom/dom.h>

#include "quickjs.h"

/* Which algorithm's rest a resumption steps record runs: element 0 of the record. */
typedef enum {
    LAZY_LOAD_RESUME_IMG = 1,   /* §4.8.4.3.5 update the image data, from "fetch the image" (html_image.h) */
} LazyLoadResume;

/* §2.5.7's will lazy load element steps for `el`. */
bool lazy_load_will_lazy_load(const lxb_dom_element_t *el);

/* Sets `el`'s lazy load resumption steps to `steps` (consumed): an Array whose element 0 is a LazyLoadResume and
   whose rest are the inputs that algorithm's rest takes, fixed when it deferred. Then §2.5.7's start
   intersection-observing a lazy loading element for `el`, a wrapper. */
void lazy_load_defer(JSContext *ctx, JSValueConst el, JSValue steps);

/* An attribute change step's "Let resumptionSteps be element's lazy load resumption steps. If resumptionSteps is
   null, then return. Set element's lazy load resumption steps to null. Invoke resumptionSteps." */
void lazy_load_resume(JSContext *ctx, JSValueConst el);

#endif
