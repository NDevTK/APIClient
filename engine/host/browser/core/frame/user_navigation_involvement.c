/* HTML §7.4.2.1 Supporting concepts: the user navigation involvement for an Event. */
#include <stdbool.h>

#include "check.h"
#include "quickjs.h"
#include "core/events/event.h"
#include "core/frame/user_navigation_involvement.h"

UserNavigationInvolvement user_navigation_involvement_of_event(JSContext *ctx, JSValueConst ev)
{
    /* Step 1, "assert: this algorithm is being called as part of an activation behavior definition", is the
       caller's: an activation behavior is the only place an EventActivationRun receives its event. */
    DCHECK(event_is(ctx, ev), "the user navigation involvement was asked of a value that is not an Event");
    /* Step 2: "assert: event's type is click". */
    DCHECK(event_type_is(ctx, ev, "click"),
           "the user navigation involvement was asked of an event whose type is not click — HTML §6.5 runs "
           "an activation behavior only for a click");
    /* Steps 3-4: "if event's isTrusted is initialized to true, then return activation. Return none." */
    return event_is_trusted(ctx, ev) ? USER_NAVIGATION_INVOLVEMENT_ACTIVATION : USER_NAVIGATION_INVOLVEMENT_NONE;
}
