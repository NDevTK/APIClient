/* solver/attacker_window.c — the attacker page's window in an attack world. See attacker_window.h. */
#include <stdlib.h>
#include <string.h>

#include "check.h"
#include "core/dom/document.h"
#include "core/frame/window_proxy.h"
#include "core/url/origin.h"
#include "core/url/url.h"
#include "solver/attacker_window.h"
#include "solver/concolic.h"
#include "solver/flow.h"
#include "solver/reclaim.h"
#include "solver/world.h"

/* The attacker page's document name in the world registry. A name the engine mints is `<creator>.<k>` and a
   host's carries no space, so this one is no other document's. */
#define ATTACKER_WINDOW_DOC "attacker page"

bool attacker_window_names(const char *doc_name)
{
    return !strcmp(doc_name, ATTACKER_WINDOW_DOC);
}

char *attacker_window_origin(void)
{
    UrlRecord u;
    char *o;

    url_record_init(&u);
    CHECK(url_parse(&u, concolic_attacker_page(), strlen(concolic_attacker_page()), NULL),
          "attacker window: the attacker page's own address did not parse");
    o = url_serialize_origin(&u);
    url_record_free(&u);
    CHECK(o != NULL, "attacker window: OOM serializing the attacker page's origin");
    return o;
}

JSValue attacker_window_proxy(JSContext *ctx)
{
    char *o = attacker_window_origin();
    const Origin *origin = origin_parse(o);
    JSValue w;

    free(o);
    w = window_proxy_for_document(ctx, world_doc_intern(ATTACKER_WINDOW_DOC), origin, NULL, JS_UNDEFINED, JS_NULL);
    CHECK(window_proxy_is(w), "attacker window: the attacker page's WindowProxy could not be allocated");
    return w;
}

bool attacker_window_is(JSValueConst proxy)
{
    return attacker_window_names(world_doc_name(window_proxy_doc(proxy)));
}

/* The traversable of this agent no page opened, whose document this agent holds, or JS_UNDEFINED. Borrowed until the
   next navigable is minted or released. */
static JSValueConst attacker_window_first(void)
{
    int n = window_proxy_hosted_top_levels(NULL, 0);
    JSValueConst *held = reclaim_malloc((size_t)(n ? n : 1) * sizeof *held), out = JS_UNDEFINED;

    CHECK(held, "attacker window: OOM reading the hosted top-level traversables");
    CHECK(window_proxy_hosted_top_levels(held, n) == n, "attacker window: the hosted top-level traversables changed "
                                                        "between two reads of them");
    for (int i = 0; i < n; i++)
        if (!window_proxy_opened_by_page(held[i])) { out = held[i]; break; }
    free(held);
    return out;
}

JSContext *attacker_window_opened(JSContext *ctx)
{
    JSValueConst own = document_window_proxy(ctx), first;
    JSValue cur = JS_DupValue(ctx, own), parent;
    JSContext *out = ctx;

    while (window_proxy_is(parent = window_proxy_parent_navigable(ctx, cur)) && !window_proxy_is_remote(parent)) {
        JS_FreeValue(ctx, cur);
        cur = parent;
    }
    JS_FreeValue(ctx, parent);
    if (window_proxy_destroyed(cur) || window_proxy_opened_by_page(cur)) {
        first = attacker_window_first();
        if (window_proxy_is(first)) {
            JS_FreeValue(ctx, cur);
            cur = JS_DupValue(ctx, first);
        }
    }
    if (JS_VALUE_GET_PTR(cur) != JS_VALUE_GET_PTR(own) && !window_proxy_destroyed(cur))
        out = window_proxy_realm(ctx, cur);
    JS_FreeValue(ctx, cur);
    return out;
}

void attacker_window_routes(JSContext *ctx, bool *frame, bool *opener)
{
    document_message_routes(attacker_window_opened(ctx), frame, opener);
}

/* Named residual. Not covered: a victim whose Cross-Origin-Opener-Policy severs the opener while its framing
   policy lets the attacker page embed it. Next diff builds: the attacker page as that victim's parent, from an
   attack step that embeds rather than opens. Absence shows as: a search on such a document that escapes and
   never fires, its witness posted to the victim itself.
   Named residual. Not covered: a candidate seeded at a cut (solve.c's seed_on_path) is forked from a world that
   ran the page's prefix with no opener, so a read of `window.opener` before the source read answered null.
   Next diff builds: the cut's refusal asking whether its prefix read the opener. Absence shows as: a cut-seeded
   PoC on a page that branches on `window.opener` during boot. */
void attacker_window_open(JSContext *ctx)
{
    JSValueConst victim = document_window_proxy(ctx);
    JSValue had, w;
    bool frame, opener, open;

    DCHECK(flow_running() != NULL && flow_running()->cand_src != NULL,
           "the attacker page opened a world that is not a candidate's — only an attack world is opened by it");
    if (!window_proxy_is_top_level(victim) || window_proxy_is_auxiliary(victim)) return;
    had = window_proxy_opener_navigable(ctx, victim);
    open = JS_IsNull(had);
    JS_FreeValue(ctx, had);
    if (!open) return;
    document_message_routes(ctx, &frame, &opener);
    (void)frame;
    if (!opener) return;
    w = attacker_window_proxy(ctx);
    window_proxy_become_auxiliary(ctx, victim, w);
    JS_FreeValue(ctx, w);
}
