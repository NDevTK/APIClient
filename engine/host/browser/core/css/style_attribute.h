/* The `style` attribute as Content Security Policy §4.2.3 judges it: which text declares the element's inline style. Where
   a policy refuses a write the attribute still reads as written, and the declarations stay what they were. See
   style_attribute.c. */
#ifndef ENGINE_HOST_BROWSER_CORE_CSS_STYLE_ATTRIBUTE_H
#define ENGINE_HOST_BROWSER_CORE_CSS_STYLE_ATTRIBUTE_H
#include <stddef.h>

#include <lexbor/dom/dom.h>

#include "quickjs.h"

/* An attribute change of `el`, before and after (NULL where absent). Any attribute is a valid argument. */
void style_attribute_changed(JSContext *ctx, lxb_dom_element_t *el, const char *ns, const char *local,
                             const char *old_val, size_t old_len, const char *val, size_t len);
/* `el` entered a document: judges the attribute that markup gave it, once. */
void style_attribute_inserted(JSContext *ctx, lxb_dom_element_t *el);
/* CSSOM §6.6's update style attribute: writes the serialization `text`, which no policy is asked about. */
void style_attribute_write(JSContext *ctx, lxb_dom_element_t *el, const char *text, size_t len);
/* `el` is a clone, whose copied attribute no policy is asked about. */
void style_attribute_cloned(JSContext *ctx, lxb_dom_element_t *el);
/* The text of `el`'s inline declarations in the running flow, or NULL for none. Borrowed until the next write of the
   element, but where `*held` is set to a string: then free that with the agent's runtime after the text's last use. */
const char *style_attribute_text(lxb_dom_element_t *el, size_t *len, const char **held);

#endif
