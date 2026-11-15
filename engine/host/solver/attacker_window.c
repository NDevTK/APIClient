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
