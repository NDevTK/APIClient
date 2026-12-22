/* CSSOM View §5 "Extensions to the Document Interface": `elementFromPoint(x, y)` and `elementsFromPoint(x, y)`, over
   core/layout/hit_test.h, and `scrollingElement`.
   See document_view.c. */
#ifndef ENGINE_HOST_BROWSER_CORE_DOM_DOCUMENT_VIEW_H
#define ENGINE_HOST_BROWSER_CORE_DOM_DOCUMENT_VIEW_H

#include "quickjs.h"

/* Declared once per agent, from core/dom/document.c's declaration; installed on Document.prototype by its
   per-realm member install. */
void document_view_init(JSContext *ctx);
void document_view_install(JSContext *ctx, JSValueConst proto);
/* The same two on ShadowRoot.prototype, where Chrome has them and the draft does not. */
void document_view_install_shadow_root_members(JSContext *ctx, JSValueConst proto);
void document_view_free(void);

#endif
