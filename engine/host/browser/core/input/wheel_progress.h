/* The person's wheels as whoever scrolls a document's picture before the document does goes by them: how many of those handed
 * to it the document has finished, so the rest are the ones to add, and whether its page may refuse one (Blink's
 * EventHandlerRegistry, which tells the compositor where a blocking wheel listener is). Held per realm in a record the realm
 * is built with, so each world's own.
 * Named residual. Not covered: which elements such a listener is on, and its removal, so one on a map's box has every wheel over
 * the page wait. Next diff builds: the listeners' targets, whose boxes a frame states as it does its scroll containers'. Absence
 * shows as: a page with a map scrolling only as fast as it is painted. */
#ifndef ENGINE_HOST_BROWSER_CORE_INPUT_WHEEL_PROGRESS_H
#define ENGINE_HOST_BROWSER_CORE_INPUT_WHEEL_PROGRESS_H

#include <stdbool.h>
#include <stdint.h>

#include "quickjs.h"

void wheel_progress_init(JSContext *ctx);
void wheel_progress_install(JSContext *ctx);
void wheel_progress_free(JSRuntime *rt);

/* A wheel handed to the document of realm `docctx` has done all it does: refused, or scrolled what it scrolls. */
void wheel_progress_turned(JSContext *docctx);
uint32_t wheel_progress_count(JSContext *docctx);

/* A listener was added in `docctx` that may refuse a wheel. */
void wheel_progress_block(JSContext *docctx);
bool wheel_progress_blocked(JSContext *docctx);

#endif
