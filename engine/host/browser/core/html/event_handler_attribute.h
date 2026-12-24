/* HTML §8.1.8.1 "Event handlers" — THE ATTRIBUTE CHANGE STEPS, the half of that section that turns markup into
 * a handler. See event_handler_attribute.c.
 *
 * WHY THIS IS A FILE AND NOT A BRANCH IN core/events/event_target.c. §8.1.8.1 is written as one section and
 * implemented as two, and the seam is not arbitrary: everything the IDL attribute half needs is a handler map
 * and a name, and everything THIS half needs is an ELEMENT — step 1's "the name of an event handler content
 * attribute ON ELEMENT" is a question about which element, and step 5.1's "Should element's inline behavior be
 * blocked by Content Security Policy?" is a question about that element's document's policy container.
 * core/events/event_target.c may name neither: it deliberately depends on no DOM at all, because a `#include`
 * of the tree there made every host that installs events link lexbor with it, which is why §2.9's propagation
 * path is registered rather than called. So the five steps live here, where the element is, with all five
 * numbers visible in one function, and the three algorithms §8.1.8.1 names in their own right — determine the
 * target of an event handler, deactivate an event handler, and the map write that activate follows — are
 * called across the seam.
 *
 * WHAT IT IS FOR, WHICH IS NOT CONFORMANCE. `<button onclick="doAdminThing()">` is a population of code a
 * forced-execution run cannot enter while the attribute is inert, and every sink behind an inline handler is
 * unreachable — the two halves of one section, one built and one not, was the largest reachability gap in the
 * engine. It is also how ordinary pages start: `<body onload="init()">`.
 */
#ifndef ENGINE_HOST_BROWSER_CORE_HTML_EVENT_HANDLER_ATTRIBUTE_H
#define ENGINE_HOST_BROWSER_CORE_HTML_EVENT_HANDLER_ATTRIBUTE_H
#include <stdbool.h>
#include <stddef.h>

#include <lexbor/dom/dom.h>

#include "quickjs.h"

/* Whether an attribute named `name` in no namespace is an event handler content attribute on `el`. */
bool event_handler_attribute_is(const lxb_dom_element_t *el, const char *name, size_t n);

/* HTML §8.1.8.1's five ATTRIBUTE CHANGE STEPS, as one of DOM §4.9's — registered on core/dom/element.c's
 * element_attr_changed beside html_link_attr_changed and custom_elements_attribute_changed, and there rather
 * than in an IDL setter for the reason every one of its neighbours is: a content attribute has more than one
 * spelling (`el.setAttribute("onclick", s)`, `el.attributes.onclick.value = s`, a parser's write, an
 * `innerHTML` reparse) and an IDL setter answers for exactly one of them — and for this attribute family the
 * IDL setter is a DIFFERENT ALGORITHM, storing a callback object where these steps store an uncompiled body.
 *
 * `value` is NULL for a REMOVED attribute, which is step 4's own condition, and is otherwise BORROWED and NOT
 * NUL-terminated: it is the (pointer, length) DOM §4.9 carries across the write, and an event handler body may
 * legitimately contain a U+0000 (ECMAScript §11.1 "Source Text" permits every code point from U+0000). Reading
 * it to the first NUL would compile a different program from the one the page wrote. */
void event_handler_attribute_changed(JSContext *ctx, lxb_dom_element_t *el, const char *ns, const char *local,
                                     const char *value, size_t value_len);

/* The same five steps for each attribute of an element a parse created. A parser writes its attributes through
 * `lxb_dom_attr_set_value_wo_copy` and reaches none of DOM §4.9's mutation chokepoint, so HTML §13.2.6.1's
 * create an element for a token step "For each attribute of attributes, append attribute to element" is
 * completed here, as each element is created: a parsing-blocking script that fails fires its `error` while
 * the parse is still running, at the handler its own markup declared. Solver/dom_cow.c's tree-construction
 * writer calls it for a shared parse, and core/xml/xml_tree.c for an XML one. Nothing for an element of a
 * Document with no realm, whose host runs the walk below once the parse is over. */
void event_handler_attribute_parser_created(lxb_dom_element_t *el);

/* The same steps over a tree whose parse ran none of them: a private tree (DOMParser, a fragment parse) or a
 * Document parsed before its realm existed (document_parsed_unstepped). Shadow-including, for
 * media_element_parsed's reason: a converted `<template shadowrootmode>`'s `<svg onload=…>` is in a shadow
 * tree by the time this runs. */
void event_handler_attribute_parsed(JSContext *ctx, lxb_dom_node_t *root);

/* The same steps for the copy that DOM §4.4 "Interface Node"'s clone a single node appended attributes to. */
void event_handler_attribute_cloned(JSContext *ctx, lxb_dom_node_t *copy);

#endif
