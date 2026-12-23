/* HTML §4.16.3 "Pseudo-classes" over the state of a form control, a form, an editable element or a media element, each as Chrome
 * 159.0.8154.112 matches it where the section differs: `:optional` matches every control that cannot be required, and a
 * disabled button is still its form's default button.
 *
 * Named residual. Not covered: a control's `pattern`, whose match is a regexp that rests, and a value that is unknown, which
 * asks no fork here; neither makes a control invalid. Next diff builds: the pseudo-class answered "not yet" to a match that
 * rests, and constraint_validation.h's run held by it. Absence shows as: `:invalid` not matching `<input pattern=a value=b>`,
 * whose checkValidity() is false. */
#ifndef ENGINE_HOST_BROWSER_CORE_HTML_CONTROL_PSEUDO_CLASS_H
#define ENGINE_HOST_BROWSER_CORE_HTML_CONTROL_PSEUDO_CLASS_H
#include <stdbool.h>

#include <lexbor/css/selectors/pseudo_const.h>
#include <lexbor/dom/dom.h>

#include "quickjs.h"

/* Whether `node` matches the pseudo-class `id`, false for an `id` that is none of these. `realm` is its document's, or NULL,
   where it matches none. */
bool control_pseudo_class_matches(JSContext *realm, lxb_dom_node_t *node, lxb_css_selector_pseudo_class_id_t id);

#endif
