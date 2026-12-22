/* HTML §7.4.2.4 Preventing navigation's "allowed by sandboxing to navigate": whether a navigable source may
 * navigate a navigable target, given source snapshot params, which §7.4.2.2 navigate asks of sourceDocument's
 * node navigable and §7.2.2.1 close() of the incumbent's.
 *
 * Source is this realm's navigable and the snapshot's sandboxing flags are this document's active sandboxing
 * flag set (§7.4.2.1 snapshot source snapshot params). The snapshot's has transient activation is §6.4.1's
 * transient activation of this realm's Window, a suspending read (core/html/user_activation.h), so the answer
 * comes in two halves: navigation_sandboxing_allowed answers from everything but that read, and names the case
 * where steps 3.2-3.3 need it; the caller's machine asks it and finishes with
 * navigation_sandboxing_allowed_given_activation. */
#ifndef ENGINE_HOST_BROWSER_CORE_FRAME_NAVIGATION_SANDBOXING_H
#define ENGINE_HOST_BROWSER_CORE_FRAME_NAVIGATION_SANDBOXING_H
#include <stdbool.h>

#include "quickjs.h"
#include "core/frame/sandboxing.h"

typedef enum {
    NAVIGATION_SANDBOXING_ALLOWED,
    NAVIGATION_SANDBOXING_DISALLOWED,
    /* Steps 3.2-3.3 decide, and they disagree about the two activation states: exactly one of the sandboxed
       top-level navigation flags is set. */
    NAVIGATION_SANDBOXING_ASK_ACTIVATION,
} NavigationSandboxing;

/* Steps 1-6 for target `target` (a WindowProxy of this instance, borrowed). */
NavigationSandboxing navigation_sandboxing_allowed(JSContext *ctx, JSValueConst target);
/* Steps 3.2-3.4 once the snapshot's has transient activation is known; only after an ASK_ACTIVATION answer. */
bool navigation_sandboxing_allowed_given_activation(JSContext *ctx, bool has_transient_activation);

/* The same two over a snapshot a queued algorithm carries: the source navigable's WindowProxy (borrowed) and its
   document's sandboxing flags when the snapshot was taken. */
NavigationSandboxing navigation_sandboxing_allowed_from(JSContext *ctx, JSValueConst source, SandboxFlags flags,
                                                        JSValueConst target);
bool navigation_sandboxing_flags_allow(SandboxFlags flags, bool has_transient_activation);

#endif
