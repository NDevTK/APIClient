/* DECLARATIVE SHADOW ROOTS — HTML §4.12.3's `<template>` shadow-root content attributes and §13.2.6.4.4's
   template start-tag steps in the "in head" insertion mode. See declarative_shadow.c. */
#ifndef ENGINE_HOST_BROWSER_CORE_HTML_DECLARATIVE_SHADOW_H
#define ENGINE_HOST_BROWSER_CORE_HTML_DECLARATIVE_SHADOW_H
#include <lexbor/dom/dom.h>
#include <stdbool.h>
#include "quickjs.h"

void declarative_shadow_init(JSContext *ctx);
void declarative_shadow_free(void);   /* the agent's: this component holds no per-realm value of its own */
/* §4.12.3's two ENUMERATED reflections, on HTMLTemplateElement and nowhere else. The three BOOLEAN ones are
   plain `[Reflect] boolean` and are rows of html_element.c's own table, where every other reflection is. */
void declarative_shadow_install_template_members(JSContext *ctx, JSValueConst template_proto);

/* HTML §13.2.6.4.4 The "in head" insertion mode's template start tag, from "If template's shadowrootmode
   attribute is not in the None state", for a parser whose allow declarative shadow roots is true and a `host`
   (the current node) that is not the topmost element of the stack of open elements. `t` has been pushed and is
   in no tree. Answers the shadow root attached to `host`, which becomes t's template contents, or NULL when t is
   to be inserted; the shadow root is borrowed (its host's association owns it). */
lxb_dom_node_t *declarative_shadow_start_tag(lxb_dom_node_t *host, lxb_dom_element_t *t);

/* The same steps over the tree a fragment parse built, `frag` being the fragment it hands on: each template
   that the start tag steps would have converted is replaced by the shadow root attached to its parent, its
   contents moved there. `allow` is the parse's allow declarative shadow roots. The parse ran no page code, so
   nothing observed the templates in between. */
void declarative_shadow_parsed(JSContext *ctx, lxb_dom_node_t *frag, bool allow);

#endif
