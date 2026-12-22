#include <stdbool.h>

#include "check.h"
#include "quickjs.h"
#include "core/dom/document.h"
#include "core/frame/navigation_sandboxing.h"
#include "core/frame/sandboxing.h"
#include "core/frame/window_proxy.h"

/* Whether `maybe_ancestor` is an ancestor navigable of `node`: strict, so a navigable is not its own ancestor,
   which keeps step 1 apart from step 2. The walk climbs the engine's `parent` (JS_UNDEFINED at the top), never
   §7.2.2.4's scriptable one, which answers the navigable itself at the top. */
static bool is_ancestor_of(JSContext *ctx, JSValueConst maybe_ancestor, JSValueConst node)
{
    JSValue cur = window_proxy_parent_navigable(ctx, node);
    bool hit = false;

    while (window_proxy_is(cur)) {
        JSValue up;

        if (JS_VALUE_GET_PTR(cur) == JS_VALUE_GET_PTR(maybe_ancestor)) { hit = true; break; }
        up = window_proxy_parent_navigable(ctx, cur);
        JS_FreeValue(ctx, cur);
        cur = up;
    }
    JS_FreeValue(ctx, cur);
    return hit;
}

NavigationSandboxing navigation_sandboxing_allowed(JSContext *ctx, JSValueConst target)
{
    return navigation_sandboxing_allowed_from(ctx, document_window_proxy(ctx), document_active_sandbox_flags(ctx),
                                              target);
}

NavigationSandboxing navigation_sandboxing_allowed_from(JSContext *ctx, JSValueConst source, SandboxFlags flags,
                                                        JSValueConst target)
{
    bool with_activation, without_activation;

    DCHECK(window_proxy_is(source) && window_proxy_is(target),
           "§7.4.2.4 was asked about a source or a target that is not a navigable's WindowProxy");
    if (JS_VALUE_GET_PTR(source) == JS_VALUE_GET_PTR(target)) return NAVIGATION_SANDBOXING_ALLOWED;   /* step 1 */
    if (is_ancestor_of(ctx, source, target)) return NAVIGATION_SANDBOXING_ALLOWED;                   /* step 2 */
    if (is_ancestor_of(ctx, target, source)) {                                                       /* step 3 */
        if (!window_proxy_is_top_level(target)) return NAVIGATION_SANDBOXING_ALLOWED;                /* step 3.1 */
        /* Steps 3.2 and 3.3 each refuse one activation state, so with both flags set neither state passes and
           with neither set both do; only one flag set makes the answer the activation's. */
        with_activation = (flags & SANDBOX_TOP_LEVEL_NAVIGATION_WITH_USER_ACTIVATION) != 0;
        without_activation = (flags & SANDBOX_TOP_LEVEL_NAVIGATION_WITHOUT_USER_ACTIVATION) != 0;
        if (with_activation && without_activation) return NAVIGATION_SANDBOXING_DISALLOWED;
        if (with_activation || without_activation) return NAVIGATION_SANDBOXING_ASK_ACTIVATION;
        return NAVIGATION_SANDBOXING_ALLOWED;                                                        /* step 3.4 */
    }
    if (window_proxy_is_top_level(target)) {                                                         /* step 4 */
        if (window_proxy_is_one_permitted_sandboxed_navigator(target, source))                      /* step 4.1 */
            return NAVIGATION_SANDBOXING_ALLOWED;
        return (flags & SANDBOX_NAVIGATION) ? NAVIGATION_SANDBOXING_DISALLOWED                       /* step 4.2 */
                                            : NAVIGATION_SANDBOXING_ALLOWED;                         /* step 4.3 */
    }
    return (flags & SANDBOX_NAVIGATION) ? NAVIGATION_SANDBOXING_DISALLOWED                           /* step 5 */
                                        : NAVIGATION_SANDBOXING_ALLOWED;                             /* step 6 */
}

bool navigation_sandboxing_allowed_given_activation(JSContext *ctx, bool has_transient_activation)
{
    return navigation_sandboxing_flags_allow(document_active_sandbox_flags(ctx), has_transient_activation);
}

bool navigation_sandboxing_flags_allow(SandboxFlags flags, bool has_transient_activation)
{
    bool with_activation = (flags & SANDBOX_TOP_LEVEL_NAVIGATION_WITH_USER_ACTIVATION) != 0;
    bool without_activation = (flags & SANDBOX_TOP_LEVEL_NAVIGATION_WITHOUT_USER_ACTIVATION) != 0;

    DCHECK(with_activation != without_activation,
           "§7.4.2.4 steps 3.2-3.3 were asked with transient activation where it decides nothing: exactly one of "
           "the sandboxed top-level navigation flags is set when navigation_sandboxing_allowed asks for it");
    if (has_transient_activation && with_activation) return false;                                  /* step 3.2 */
    if (!has_transient_activation && without_activation) return false;                              /* step 3.3 */
    return true;                                                                                     /* step 3.4 */
}
