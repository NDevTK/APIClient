/* HTML §8.1.3.4 "Enabling and disabling scripting": whether scripting is enabled for an environment settings
 * object and for a platform object. Every algorithm the standard gates on it asks one of the predicates here,
 * so a sandboxed document's scripts, event handler content attributes, javascript: URLs and timers are refused
 * by one answer.
 *
 * Of the definition's four conditions, two are constant in this engine: it supports scripting, and the person
 * has no setting that disables it. WebDriver BiDi's "scripting is enabled" is not built and answers true. What
 * remains is the sandboxed scripts browsing context flag (core/frame/sandboxing.h) in the associated Document's
 * active sandboxing flag set, which is immutable for that Document, so no answer here needs a capture. */
#ifndef ENGINE_HOST_BROWSER_CORE_SCRIPTING_H
#define ENGINE_HOST_BROWSER_CORE_SCRIPTING_H
#include <stdbool.h>

#include <lexbor/dom/dom.h>

#include "quickjs.h"
#include "core/html/html_parse.h"   /* HtmlScriptingMode */

/* "Scripting is disabled for an environment settings object": `realm`'s global is a Window whose associated
   Document's active sandboxing flag set has the sandboxed scripts browsing context flag. A worker or worklet
   realm answers false. */
bool scripting_disabled_for_settings(JSContext *realm);

/* "Scripting is disabled for a platform object", for an object that implements Node: its node document's
   browsing context is null, or scripting is disabled for its relevant settings object. A node's relevant settings
   object is answered by its node document's realm, as everywhere in this engine; for a document with a browsing
   context that is the document's own Window. `n` is any node, a Document included. */
bool scripting_disabled_for_node(const lxb_dom_node_t *n);

/* HTML §13.2.4.5 "Other parsing state flags"' parser scripting disabled, "initially true if scripting is disabled
   for the Document with which the parser is associated": the mode a parser for `document` is created with. Lexbor
   keeps it on the Document, where §13.4's fragment parser and §13.3's serializer read it too. */
HtmlScriptingMode scripting_parser_mode(const lxb_dom_node_t *document);

#endif
