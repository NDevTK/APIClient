/* The person's own scrolls of a document as whoever scrolls its picture before the document is painted goes by them: how many of
 * the wheels handed to it the document has finished, so the rest are the ones to add; where a wheel, a key or a scroll bar took
 * the window since it was painted last; and whether its page may refuse a wheel (Blink's EventHandlerRegistry, which tells the
 * compositor where a blocking wheel listener is). Held per realm in a record the realm is built with, so each world's own.
 * Named residual. Not covered: which elements such a listener is on, and its removal, so one on a map's box has every wheel over
 * the page wait. Next diff builds: the listeners' targets, whose boxes a frame states as it does its scroll containers'. Absence
 * shows as: a page with a map scrolling only as fast as it is painted. */
#ifndef ENGINE_HOST_BROWSER_CORE_INPUT_PERSON_SCROLL_H
#define ENGINE_HOST_BROWSER_CORE_INPUT_PERSON_SCROLL_H

#include <stdbool.h>
#include <stdint.h>

#include "quickjs.h"

void person_scroll_init(JSContext *ctx);
void person_scroll_install(JSContext *ctx);
void person_scroll_free(JSRuntime *rt);

/* A wheel handed to the document of realm `docctx` has done all it does: refused, or scrolled what it scrolls. */
void person_scroll_wheel_done(JSContext *docctx);
uint32_t person_scroll_wheels(JSContext *docctx);

/* The person's act scrolled the window of `docctx`; the document was painted. */
void person_scroll_moved(JSContext *docctx);
void person_scroll_painted(JSContext *docctx);
/* Whether the window stands where such an act put it, and the document was not painted since. */
bool person_scroll_ahead(JSContext *docctx);

/* A listener was added in `docctx` that may refuse a wheel. */
void person_scroll_block(JSContext *docctx);
bool person_scroll_blocked(JSContext *docctx);

#endif
