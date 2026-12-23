/* css-contain-2 §4.4 "Detecting content-visibility: auto state changes: the contentvisibilityautostatechange event"'s
 * ContentVisibilityAutoStateChangeEvent. Declared, installed and released as part of core/display_lock/display_lock.c's row.
 * Named residual. Not covered: the `oncontentvisibilityautostatechange` attribute Chrome 159.0.8154.112 has on every global event
 * handler's object, which no specification declares. Next diff builds: core/events/event_target.c's row for it, with a row of the
 * generated IDL tables. Absence shows as: `"oncontentvisibilityautostatechange" in el` is false. */
#ifndef ENGINE_HOST_BROWSER_CORE_DISPLAY_LOCK_CONTENT_VISIBILITY_AUTO_STATE_CHANGE_EVENT_H
#define ENGINE_HOST_BROWSER_CORE_DISPLAY_LOCK_CONTENT_VISIBILITY_AUTO_STATE_CHANGE_EVENT_H

#include <stdbool.h>

#include "quickjs.h"

void content_visibility_auto_state_change_event_init(JSContext *ctx);
void content_visibility_auto_state_change_event_install(JSContext *ctx, JSValueConst global);
void content_visibility_auto_state_change_event_free(JSRuntime *rt);

/* A trusted `contentvisibilityautostatechange` with its `skipped`, bubbling and cancelable as in Chrome 159.0.8154.112. OWNED. */
JSValue content_visibility_auto_state_change_event_new(JSContext *ctx, bool skipped);

#endif
