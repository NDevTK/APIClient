/* An address the application declared is a page of itself — see solver/route_seed.h. */
#include <stdlib.h>
#include <string.h>
#include <stdio.h>

#include "check.h"
#include "quickjs.h"
#include "solver/route_seed.h"
#include "solver/engine.h"   /* the one-way notice, the provenance vocabulary both ends of it read, and the
                                ONE composition of that vocabulary from the running path */
#include "solver/flow.h"     /* …and that there IS a path here at all, which is this file's own invariant */
#include "solver/world.h"    /* the declaring document's world name */
#include "core/dom/document.h"   /* …and which document of this realm that is */
#include "solver/reclaim.h"

/* The notice for `address`, stated on the running path for the document of `ctx`; `finding` as route_seed.h's. */
static void seed_notice(JSContext *ctx, const char *address, const char *finding)
{
    /* The path's own marks: neither kind of seed is a load the page made, so none is `observed`. */
    const char *prov = engine_provenance_of_running_path();
    const char *drv = engine_driven_token(engine_driven_of_running_path());
    const char *pin = engine_path_pinned_token();
    const char *issuer = world_doc_name(document_doc(ctx));
    char *op;
    size_t n;

    DCHECK(strchr(address, '\t') == NULL, "a seed's address holds a TAB, which a URL serialization percent-encodes: "
                                          "the notice splits on it");
    n = strlen(ROUTE_SEED_NOTICE) + strlen(address) + strlen(prov) + strlen(drv) + strlen(pin) + strlen(issuer) +
        strlen(finding) + 7;
    op = reclaim_malloc(n);
    CHECK(op != NULL, "route seed: OOM building the notice that names a page to load");
    snprintf(op, n, "%s\t%s\t%s\t%s\t%s\t%s\t%s", ROUTE_SEED_NOTICE, address, prov, drv, pin, issuer, finding);
    engine_host_notify(ctx, op);
    free(op);
}

void route_seed_claimed(JSContext *ctx, const char *address, const char *finding)
{
    DCHECK(flow_running() != NULL && address != NULL && *address && finding != NULL && *finding,
           "a finding's claimed address was seeded with no flow running, no address or no finding");
    seed_notice(ctx, address, finding);
}

void route_seed_declare(JSContext *ctx, const char *previous, const char *address)
{
    Flow *f;

    DCHECK(address != NULL && *address,
           "an application declared a page of itself with no ADDRESS — HTML §7.4.4 \"Non-fragment synchronous "
           "\\\"navigations\\\"\" step 2 defaults its newURL to the Document's own address, so every caller "
           "holds a serialized absolute URL by the time it declares one and an empty string is a caller that "
           "stopped stating it rather than an algorithm that moved a Document to nowhere");
    DCHECK(previous != NULL && *previous,
           "a route declaration was made with no PREVIOUS address to compare against — every Document has one "
           "(document_install gives the initial about:blank its own and document_url asserts it), so an empty "
           "one is a caller that read the field somewhere other than off the Document, and the comparison "
           "below would then declare EVERY §7.4.4 update a new page including the ones that moved nothing");
    /* THE OBSERVATION ITSELF, AND NOT A DEDUP — see the header. An algorithm that left the address where it
       was declared no page; `history.pushState(state, "")` and `pushState(state, "", location.href)` are both
       that, and both are ordinary things a router does. */
    if (!strcmp(previous, address)) return;

    /* WHOSE PATH THIS WAS. §7.4.4 is reached by RUNNING the page's code, so there is always a flow standing
       here, and without one there is no path for the declaration to be a fact about — the seed would go out
       claiming a provenance belonging to nobody, and the zone's firing decision is made on exactly that field.
       The same assert core/html/html_link.c makes for the same reason, on the other side of the boundary. */
    f = flow_running();
    (void)f;   /* the assert below is this value's only reader, and a DCHECK is compiled out in release */
    DCHECK(f != NULL,
           "an application declared a page of itself with no flow running — HTML §7.2.5 \"The History "
           "interface\" and every other caller of §7.4.4's URL and history update steps are the page's own "
           "code, so a declaration made outside a flow has no path to say whether a gate was forced to reach "
           "it, and the trusted zone decides whether to LOAD this address on precisely that answer");
    seed_notice(ctx, address, "");
}
