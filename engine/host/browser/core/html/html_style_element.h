/* HTML §4.2.6 — THE `style` ELEMENT: its associated CSS style sheet, and the two members that read one.
 *
 * WHAT THIS OWNS is the ASSOCIATION — "update a style block", the algorithm that decides whether a `<style>`
 * element has a CSS style sheet at all and rebuilds it whenever the answer could have changed. The sheet OBJECT
 * is core/css/css_style_sheet.h's; this is the standard that creates one, and it is a different standard from
 * the one that defines it because a `<link>`, an `@import` and `new CSSStyleSheet()` each create one their own
 * way. */
#ifndef ENGINE_HOST_BROWSER_CORE_HTML_HTML_STYLE_ELEMENT_H
#define ENGINE_HOST_BROWSER_CORE_HTML_HTML_STYLE_ELEMENT_H

#include <stdbool.h>

#include <lexbor/dom/dom.h>

#include "quickjs.h"
#include "quickjs-step.h"
#include "core/css/css_sheet_build.h"

/* Declares the members and REGISTERS §4.2.6's children-changed steps — the trigger that makes a rewritten
   `<style>` body produce a new style sheet. */
void html_style_element_init(JSContext *ctx);
/* `sheet` (CSSOM §6.3.2's LinkStyle mixin, which HTMLStyleElement includes) and `disabled` (§4.2.6's own, which
   is a forwarding to the sheet's disabled flag and NOT a content-attribute reflection). */
void html_style_element_install(JSContext *ctx, JSValueConst proto);
void html_style_element_free(JSRuntime *rt);

/* §4.2.6's "UPDATE A STYLE BLOCK" for `el`, run whenever one of the three conditions the standard lists occurs.
   Not every element is a `<style>`: the test is this function's, so a caller at a tree seam names the seam and
   not the tag.
   IT TAKES NO CONTEXT ON PURPOSE. §4.2.3's steps belong to the node's DOCUMENT and not to whoever performed the
   write — two same-origin documents are one agent, so the flow appending a `<style>` is routinely not in the
   realm the sheet must be built in — and one of the two seams that reach this (§4.2.3's children changed steps)
   has only the mutating realm to offer. Resolving it from the element is the one answer that is right at both. */
void html_style_element_update(lxb_dom_element_t *el);
/* A changed attribute of a connected `style`: `media` is its sheet's media's (CSSOM §6.1), and a changed `type` updates
   the style block, which §4.2.6 does not list and Chrome 159.0.8154.112 does. */
void html_style_element_attr_changed(lxb_dom_element_t *el, const char *ns, const char *local);
/* The same algorithm for a driver that rests inside it: begin runs steps 1-5 and step 6's sheet creation,
   answering false when the algorithm returned before step 6 (nothing is then owed); step builds one rest unit
   of the sheet's CSS rules, true while more remain; finish associates the sheet with the element (steps 6-8).
   Between two calls no script runs in the update's world. html_style_element_update runs the whole algorithm in
   one call, resting at no unit.
   Named residual. Not covered: an update reached from §4.2.3's insertion or children changed steps, or from
   a parse whose driver cannot rest (§8.4.3's write, a complete parse), builds its rules in one call. Next diff
   builds: the tree-steps drain and §8.4.3's member stepping this state. How its absence shows: one flow's
   slice overrunning its quantum inside a script's insertion of a `<style>` with a large text. */
typedef struct {
    bool          owed;
    JSValue       wrap;    /* the element's wrapper (owned) */
    JSValue       sheet;   /* step 6's sheet (owned) */
    CssSheetBuild build;
} StyleBlockUpdate;
#define STYLE_BLOCK_UPDATE_NONE \
    { .owed = false, .wrap = JS_UNDEFINED, .sheet = JS_UNDEFINED, .build = { .chain = JS_UNDEFINED } }
bool html_style_element_update_begin(lxb_dom_element_t *el, StyleBlockUpdate *u);
bool html_style_element_update_step(StyleBlockUpdate *u);
void html_style_element_update_finish(StyleBlockUpdate *u);
/* What an owed update holds, for the driving machine's visit (which is also its teardown). */
void html_style_element_update_visit(JSContext *ctx, StyleBlockUpdate *u, JSStepVisit *v);

/* §4.2.6's first trigger, "the element is popped off the stack of open elements of an HTML parser or XML parser",
   for the HTML parser's pops (core/html/html_parse.c); a node that is not a `style` is not this trigger's. It runs
   update a style block for a connected element of a Document that has its realm, so a later script reads the
   sheet; one in a declarative shadow root is connected at its pop. A parse with no realm is
   html_style_element_parsed's.
   Named residual. Not covered: the XML parser's pop; an XML document's sheets come from the walk after its parse.
   Next diff builds: core/loader/xml_document.c's step calling this at each closed element, with its discard of an
   ill-formed tree running §4.2.6's removal for each `style` it frees. Absence shows as: an XHTML document's
   script reading a `<style>` above it answers a null `sheet`.
   The other two triggers need no entry point: §4.2.3's insertion/removing steps (the tree-steps drain calls
   html_style_element_update) and §4.2.3's children changed steps, which this component registers for. */
void html_style_element_parser_popped(lxb_dom_node_t *n);
/* Whether a pop of `n` is that trigger's: a connected HTML `style` of a Document with its realm. */
bool html_style_element_parser_pop_updates(lxb_dom_node_t *n);
/* The same trigger for a tree the parser built: every `style` of the tree, or, when `popped` (the parse had its
   realm, so html_style_element_parser_popped may have run), every one that has no sheet yet. */
void html_style_element_parsed(JSContext *ctx, lxb_dom_node_t *root, bool popped);

#endif
