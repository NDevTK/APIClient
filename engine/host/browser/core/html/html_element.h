/* HTML §3.2.2 "Elements in the DOM": HTMLElement and the interface of each HTML element. See html_element.c. */
#ifndef ENGINE_HOST_BROWSER_CORE_HTML_HTML_ELEMENT_H
#define ENGINE_HOST_BROWSER_CORE_HTML_HTML_ELEMENT_H
#include <lexbor/dom/dom.h>
#include <stdbool.h>
#include "quickjs.h"

/* Once per agent, from element_init. */
void html_element_init(JSContext *ctx);
/* One realm's interface prototype objects, from core/realm.h's list. */
void html_element_install_protos(JSContext *ctx);
void html_element_free(JSRuntime *rt);
/* The realm's HTMLElement.prototype, owned. */
JSValue html_element_proto(JSContext *ctx);
/* Whether the value is an element in the HTML namespace. Every node wrapper has one class, so the class cannot say. */
bool html_element_is(JSValueConst v);
/* Whether the element is one that has HTMLOrSVGOrMathMLElement's members: an HTML or an SVG element. A MathML
   element answers false, since MathMLElement is not built. */
bool html_or_svg_or_mathml_element_node_is(const lxb_dom_node_t *n);
bool html_or_svg_or_mathml_element_is(JSValueConst v);
/* Install those members (`autofocus`, `dataset`, `nonce`, `focus()`, `blur()` and `tabIndex`) on the prototype
   of an interface that includes the mixin. */
void html_or_svg_or_mathml_element_install(JSContext *ctx, JSValueConst proto);
/* The realm's HTMLUnknownElement.prototype, owned. DOM §4.9 "Interface Element" names it for a custom element
   whose constructor threw. */
JSValue html_unknown_element_proto(JSContext *ctx);
/* The element interface for a name in the HTML namespace, as the realm's interface prototype object, owned. It
   takes a name because §3.2.3 and §4.13.4 ask about names that no element has. An interface has one such object
   in a realm, so comparing two answers compares two interfaces. */
JSValue html_element_interface_proto(JSContext *ctx, const char *name, size_t n);
/* The interface objects, on the global. */
void html_element_install(JSContext *ctx, JSValueConst global);

#endif
