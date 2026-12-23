/* An attribute is being written that styles read through selectors and through a `style` attribute alone: what of the flow's kept
 * layout and styles the write can reach, decided from the sheets the flow resolved against and the values before and after. Blink's
 * StyleEngine::ClassChangedForElement and its fellows. The write of any other attribute may be a presentational hint, a state a
 * pseudo-class matches on, or read by a component, and drops both.
 *
 * Named residual. Not covered: `id`, which a reference names too, and the attributes HTML §15 "Rendering" and an element's own
 * component read. Next diff: a table of what each reads, `id` first. Its absence shows as `_layoutJobsKept` standing for a write
 * of one between two reads of layout. */
#ifndef ENGINE_HOST_BROWSER_CORE_CSS_ATTRIBUTE_CHANGE_H
#define ENGINE_HOST_BROWSER_CORE_CSS_ATTRIBUTE_CHANGE_H

#include <stdbool.h>
#include <stddef.h>

#include <lexbor/dom/dom.h>

/* Whether the attribute is one of those: `class`, `style`, `data-*` and `aria-*`, in no namespace. Its write raises the document's
   visual update here, and no other write's does. */
bool attribute_change_is_weighed(const char *ns, const char *local);

/* `el`'s attribute is moving from `was` to `now`, either NULL for none; `stated` is whether the two bytes are its values, which
   those of a value a source decides are not. Called before the write, outside any layout activation; raises the cascade input the
   write is. */
void attribute_change_written(lxb_dom_element_t *el, const char *ns, const char *local, const lxb_char_t *was, size_t was_len,
                              const lxb_char_t *now, size_t now_len, bool stated);

#endif
