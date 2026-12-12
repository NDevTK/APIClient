/* A platform object's name as an operand: the identity the solver composes for a DOM node or a per-realm singleton
 * the page compares or passes, beside the names quickjs.c gives the engine's own values (JS_IntrinsicName,
 * JS_CreationName). */
#ifndef ENGINE_HOST_BROWSER_CORE_PLATFORM_OBJECT_NAME_H
#define ENGINE_HOST_BROWSER_CORE_PLATFORM_OBJECT_NAME_H

#include "quickjs.h"

/* `%navigator%` for this realm's associated Navigator, `%document%` for its associated Document, and an element's
   creation name (core/dom/creation_name.h): `el@<site>#<ord>`, unique along a flow's path, or `parse#<ord>` for an
   element of this realm's associated Document's parse, which counts only that parse. malloc'd; NULL where `v` has
   none of these names, which no page input can make an engine fault. `v` is borrowed. */
char *platform_object_name(JSContext *ctx, JSValueConst v);

#endif
