/* HTML §7.3.2.3's browsing context group, for the one group this instance is in, and §7.1.3.2's swap out of
   it. See browsing_context_group.h. */
#include <stdlib.h>
#include <stdio.h>
#include <string.h>

#include "check.h"
#include "core/frame/browsing_context_group.h"
#include "core/frame/navigable_notice.h"   /* the provisioning notices' field tables */
#include "core/frame/navigable_provision.h"   /* the rendezvous the swap's provision record is asked by */
#include "core/frame/window_proxy.h"
#include "solver/engine.h"
#include "solver/world.h"

static bool                              g_created;
static BrowsingContextGroupIsolationMode g_mode;

void browsing_context_group_create(OpenerPolicyValue navigation_coop)
{
    DCHECK(!g_created,
           "a second browsing context group was created in one WASM instance — SECURITY.md keys an instance on "
           "`(browsing context group, origin)`, so a second group here is a second agent cluster sharing one "
           "heap. What creates a second group is §7.1.3.2's browsing context group SWITCH, and a navigable that "
           "switches leaves this instance for one the host provisions");
    /* §7.3.2.3: "A browsing context group has a cross-origin isolation mode … It is initially `none`." */
    g_mode = BROWSING_CONTEXT_GROUP_ISOLATION_NONE;
    /* §7.1.3.2's obtain-a-browsing-context-to-use-for-a-navigation-response, on the swap arm: "If
       navigationCOOP's value is `same-origin-plus-COEP`, then set newBrowsingContext's group's cross-origin
       isolation mode to either `logical` or `concrete`. The choice of which is implementation-defined." This is
       the ONLY assignment of the mode in the whole standard, which is why it lives inside the create and there
       is no setter. `concrete` is the choice — see the header for why `logical` would be a browser this is
       not. */
    if (navigation_coop == OPENER_POLICY_SAME_ORIGIN_PLUS_COEP)
        g_mode = BROWSING_CONTEXT_GROUP_ISOLATION_CONCRETE;
    g_created = true;
}

BrowsingContextGroupIsolationMode browsing_context_group_isolation_mode(void)
{
    DCHECK(g_created,
           "this instance's browsing context group was asked for its cross-origin isolation mode before "
           "§7.3.2.3's create-a-new-browsing-context-group ran — every host reaches that through "
           "platform_agent_init, so a group without one is an instance that was built past the one list every "
           "host goes through");
    return g_mode;
}

void browsing_context_group_release(void)
{
    g_created = false;
    g_mode = BROWSING_CONTEXT_GROUP_ISOLATION_NONE;
}

void browsing_context_group_swap(JSContext *ctx, JSValueConst proxy, uint32_t navigation_id, const char *url,
                                 const Origin *origin, SandboxFlags final_sandbox_flags,
                                 const NavigableContainer *initiator, const char *provenance,
                                 const char *driven, const char *pinned, const char *issuer, const char *held, const char *handling)
{
    uint32_t swapped;
    char *op, *sandbox;

    DCHECK(url != NULL && *url && origin != NULL,
           "§7.1.3.2's browsing context group swap was asked to create a top-level browsing context with no "
           "destination — the address and the principal are the navigation's, and the new instance is created "
           "from exactly the two of them");
    /* AND THE THIRD FACT THE NAVIGATION CARRIES, asserted here because the zone's decision to LOAD this
       address at all is made from it alone — see the header. An empty one is not "no opinion": it is a caller
       that stopped stating a field whose absence §Attacker-sources makes a crash at the decision. */
    DCHECK(provenance != NULL && *provenance,
           "§7.1.3.2's group swap was asked to announce an instance with NO PROVENANCE for the navigation that "
           "caused it — the load job states its running path's word (core/frame/navigable.c) and the trusted "
           "zone judges the new Document by it, so without it that zone is deciding, on a navigation nothing has "
           "told it who named, whose session the Document belongs to");
    DCHECK(held != NULL && *held && !strchr(held, '\t'),
           "§7.1.3.2's group swap was asked to announce an instance with no held-response token — the load job "
           "states the zone's token, or `-`, and the zone builds the swapped-to Document from that response");
    DCHECK(driven != NULL && (!strcmp(driven, PENDING_DRIVEN_YES) || !strcmp(driven, PENDING_DRIVEN_NO)),
           "§7.1.3.2's group swap was asked to announce an instance with no drive mark for the navigation that "
           "caused it — the load job states it beside the provenance, and the zone's `actor` row reads it");
    /* §7.1.3.2 STEP 2 — "if browsingContext is not a top-level browsing context, then return browsingContext".
       Reaching the swap for a child navigable means the predicate was asked where the standard never asks it;
       §7.4.5 obtains an opener policy only for a top-level traversable, which is the same fact from the other
       end and is where core/frame/navigable.c gates the call. */
    DCHECK(window_proxy_is_top_level(proxy),
           "§7.1.3.2's group swap was reached for a navigable that is not a TOP-LEVEL browsing context — its "
           "step 2 returns before the predicate is even evaluated for a child, and §7.4.5 obtains no opener "
           "policy for one, so a child that got here was decided by a policy it never had");
    /* §7.1.3.2 steps 13-14 — "let sandboxFlags be a clone of navigationParams's final sandboxing flag set. If
       sandboxFlags is not empty: … Set newBrowsingContext's popup sandboxing flag set to sandboxFlags." The set
       crosses on the record; the zone unions it with its own record of the navigable's set and seats the new
       browsing context with that. (Step 14's assertion that navigationCOOP is `unsafe-none` is §7.4.5's
       network-error arm one call up, which core/frame/navigable.c asserts before this is reached.) */
    sandbox = sandbox_flags_serialize(final_sandbox_flags);
    CHECK(sandbox != NULL, "browsing context group: OOM stating §7.1.3.2 step 14's sandboxing flags for the zone");
    /* §7.1.3.2 STEP 10 — "let newBrowsingContext be the first return value of creating a new top-level browsing
       context and document". The NAME is minted here because a name is all this instance may mint (SECURITY.md)
       and because minting is synchronous and unbounded (solver/world.h); it is deliberately NOT adopted — this
       agent does not host the document, the host provisions an instance that does, and world_doc_adopt is the
       statement that would make every read through it resolve into this heap instead of suspending. Minted from
       the navigable's CURRENT document, which is the one the swap supersedes, so the name is unique by the same
       induction every other document name here rests on. */
    swapped = world_mint_doc(window_proxy_doc(proxy), /*next*/ true);
    char clock[ENGINE_CLOCK_TOKEN_CAP];
    NavigableNesting nest;

    engine_notice_clock(clock);
    navigable_nesting_of(ctx, proxy, origin, &nest);
    /* The provision record (navigable_notice.h). It has no creator and no policy field, because §7.3.2.3 creates
       this browsing context "with null, null, and group": there is no creator to clone a policy container from
       and none to inherit an opener policy from. Its nesting fields are a top-level traversable's words for none:
       HTML §8.1.3.1's top-level creation URL is its own address, which the zone derives.
       The provenance and the two marks are statements about the path the engine ran, which nothing outside the
       engine can see; each is ASCII lowercase (solver/engine.h), so none holds a TAB. */
    const char *const fields[NAVIGABLE_PROVISION_N] = {
        [NAVIGABLE_PROVISION_DOCUMENT] = world_doc_name(swapped),
        [NAVIGABLE_PROVISION_ADDRESS] = url,
        [NAVIGABLE_PROVISION_ORIGIN] = origin_serialized(origin),
        [NAVIGABLE_PROVISION_PROVENANCE] = provenance,
        [NAVIGABLE_PROVISION_DRIVEN] = driven,
        [NAVIGABLE_PROVISION_PINNED] = pinned,
        [NAVIGABLE_PROVISION_ISSUER] = issuer,
        /* §7.3.2.3 creates the new browsing context with a null opener: a swap severs it. */
        [NAVIGABLE_PROVISION_OPENER] = "N",
        /* The response the zone holds for this load, which it builds the swapped-to Document from. */
        [NAVIGABLE_PROVISION_HELD] = held,
        [NAVIGABLE_PROVISION_CLOCK] = clock,
        /* The held response's load is the zone's own record, so no request is restated. */
        [NAVIGABLE_PROVISION_METHOD] = "-",
        [NAVIGABLE_PROVISION_CONTENT_TYPE] = "",
        [NAVIGABLE_PROVISION_BODY] = "-",
        [NAVIGABLE_PROVISION_SANDBOX_FLAGS] = sandbox,
        [NAVIGABLE_PROVISION_TOP_LEVEL_URL] = nest.top_level_url,
        [NAVIGABLE_PROVISION_PARENT] = nest.parent,
        [NAVIGABLE_PROVISION_CONTAINER_POLICY] = nest.container_policy,
        [NAVIGABLE_PROVISION_ANCESTOR_ORIGINS] = nest.ancestor_origins,
        [NAVIGABLE_PROVISION_FRAME_OWNER] = nest.frame_owner,
        [NAVIGABLE_PROVISION_CSP_SELF_ORIGIN] = initiator->self_origin,
        [NAVIGABLE_PROVISION_COEP] = initiator->coep,
        [NAVIGABLE_PROVISION_COEP_ENDPOINT] = initiator->coep_endpoint,
        [NAVIGABLE_PROVISION_COEP_REPORT_ONLY] = initiator->coep_report_only,
        [NAVIGABLE_PROVISION_COEP_REPORT_ONLY_ENDPOINT] = initiator->coep_report_only_endpoint,
        [NAVIGABLE_PROVISION_REFERRER_POLICY] = initiator->referrer_policy,
        [NAVIGABLE_PROVISION_POLICY] = initiator->policy,
        [NAVIGABLE_PROVISION_POLICY_REPORT_ONLY] = initiator->policy_report_only,
        /* A top-level traversable's, whose load is the zone's own. */
        [NAVIGABLE_PROVISION_ABOUT_BASE_URL] = "-",
        [NAVIGABLE_PROVISION_STATED_TYPE] = "",
        [NAVIGABLE_PROVISION_STATED_BODY] = "",
    };

    DCHECK(issuer != NULL && *issuer, "§7.1.3.2's swap was reached with no sourceDocument — the load job carries "
                                      "§7.4.2.2's initiator document on every path, and the zone judges the "
                                      "navigation by that document's record");
    op = engine_notice_build("navigable.swap", fields, NAVIGABLE_PROVISION_N);
    navigable_nesting_free(&nest);
    /* The old browsing context is discarded once the zone seats the swapped-to Document: step 10's note,
       "browsingContext will not be used by the new Document that we are about to create", which §7.2.2.1's
       `closed` getter reads as "this's browsing context is null". Per flow, through the WindowProxy record's
       capture, so a sibling arm whose response carried no such policy still holds the window open. It is not
       §7.5.10's destroy, which hands the Window back: step 10's note says only that a user agent "might destroy"
       it, and a superseded Document stays alive because a flow parked in it resumes there, so a read through the
       handle answers about that document. */
    navigable_provision_ask(ctx, proxy, NAVIGABLE_COMMIT_SWAP, op, swapped, url, origin, navigation_id, handling);
    free(op);
    free(sandbox);
}
