/* HTML §7.4.2.1 Supporting concepts: the user navigation involvement, and its value for a `click` event. */
#ifndef ENGINE_HOST_BROWSER_CORE_FRAME_USER_NAVIGATION_INVOLVEMENT_H
#define ENGINE_HOST_BROWSER_CORE_FRAME_USER_NAVIGATION_INVOLVEMENT_H

#include "quickjs.h"

/* The standard's three values: "browser UI", "activation" and "none". A navigation's algorithms carry it from
   the act that began the navigation to the navigate event, whose userInitiated is "not none". */
typedef enum {
    USER_NAVIGATION_INVOLVEMENT_NONE = 0,
    USER_NAVIGATION_INVOLVEMENT_ACTIVATION,
    USER_NAVIGATION_INVOLVEMENT_BROWSER_UI,
} UserNavigationInvolvement;

/* The user navigation involvement for an Event `ev`, asked by an activation behavior: "activation" when the user
   agent dispatched it (isTrusted), else "none". Asserts the standard's two preconditions that this engine can
   check: `ev` is an Event and its type is "click". `ev` is borrowed. */
UserNavigationInvolvement user_navigation_involvement_of_event(JSContext *ctx, JSValueConst ev);

#endif
