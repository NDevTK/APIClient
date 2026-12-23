/* The address an element's activation behaviour navigates to, where the attacker writes its start: what makes a
   person's click there worth asking. See activation_address.c. */
#ifndef ENGINE_HOST_BROWSER_CORE_HTML_ACTIVATION_ADDRESS_H
#define ENGINE_HOST_BROWSER_CORE_HTML_ACTIVATION_ADDRESS_H

#include <stdbool.h>

#include <lexbor/dom/interfaces/element.h>

#include "quickjs.h"

/* Whether a click on `el` navigates to an address whose scheme an attacker source decides: a hyperlink's `href`, a
   submit button's `formaction`, or its form's `action`. In an @S candidate's world, one the payload begins. */
bool activation_address_is_attackers(JSContext *ctx, lxb_dom_element_t *el);

#endif
