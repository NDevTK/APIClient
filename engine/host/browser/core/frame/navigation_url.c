/* The door of a navigation's URL. See navigation_url.h. */
#include "core/dom/document.h"
#include "core/frame/navigation_url.h"

bool navigation_url_handed(JSContext *ctx, JSValueConst url, SolveWriteSite at, uint32_t *proposed)
{
    return (proposed && document_address_propose(url, proposed)) || solve_url_sink_of(ctx, url, at);
}
