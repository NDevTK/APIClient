/* The provision rendezvous: a navigation whose Document another agent builds, asked of the trusted zone, and the
 * navigable's move made only on the zone's answer.
 *
 * A browser process commits a cross-site navigation to the destination's renderer and tells the old one; the old
 * renderer's frame becomes a proxy only then. Here the zone is that process: the record (navigable_notice.h's
 * provision table, `navigable.navigate` or `navigable.swap`) is an async rendezvous (solver/engine.h's
 * engine_host_request_async), and its delivery performs the move, so a document the zone refuses never
 * leaves the navigable presenting a peer nothing seated. */
#ifndef ENGINE_HOST_BROWSER_CORE_FRAME_NAVIGABLE_PROVISION_H
#define ENGINE_HOST_BROWSER_CORE_FRAME_NAVIGABLE_PROVISION_H

#include <stdint.h>

#include "quickjs.h"
#include "core/url/origin.h"

/* What the navigable does when the zone seats the document. */
typedef enum {
    /* §7.1.3.2 kept the browsing context: the navigable becomes a remote one presenting the peer's Document
       (window_proxy_navigate_to_peer), after §7.5.10 step 2's abort of the outgoing Document. */
    NAVIGABLE_COMMIT_TO_PEER,
    /* §7.1.3.2's browsing context group swap: step 10's note's discard of the old browsing context
       (window_proxy_discard_browsing_context). */
    NAVIGABLE_COMMIT_SWAP,
} NavigableCommit;

/* Registers the delivery's step machine with the agent's runtime (navigable_init), and forgets it with the
   runtime (navigable_free). */
void navigable_provision_declare(JSContext *ctx);
void navigable_provision_forget(void);

/* Asks the zone the provision record `op` for `proxy`'s navigation `navigation_id` (§7.4.2.2's navigationId) to
   `incoming`, a document name minted here and never adopted, at `url` of `origin`; `commit` is what the
   navigable does on the answer. Borrowed throughout; the record crosses as text. The zone answers
   `{"seated": <incoming's name>}`; its refusal reaches the delivery as the failure arm's null
   (solver/engine.c's flow_decline_fork), and the navigable keeps its document. `handling` is the navigation's
   historyHandling as the load job carries it.
   The traversable a window presents does not move here: its commit is stated (session_history_document_left), and the
   zone presents the peer and has this instance unload the outgoing Document, as after the person's own navigation. */
void navigable_provision_ask(JSContext *ctx, JSValueConst proxy, NavigableCommit commit, const char *op,
                             uint32_t incoming, const char *url, const Origin *origin, uint32_t navigation_id,
                             const char *handling);

/* The provision record's nesting fields (navigable_notice.h) for `proxy`'s navigation to a document of `origin`.
   A nested navigable's are what its container holds, computed in the container's realm as §7.3.1.3's create
   computes them for a cross-origin child: its parent, Permissions Policy §9.5's result for the container and
   `origin`, HTML §3.1.3's ancestor origins for that origin and HTML §15.3.2's container frame element margins;
   HTML §8.1.3.1's top-level creation URL is the one its creation gave it. A top-level traversable's are each
   grammar's word for none. Owned (malloc'd); navigable_nesting_free releases them. */
typedef struct {
    char *top_level_url, *parent, *container_policy, *ancestor_origins, *frame_owner;
} NavigableNesting;
void navigable_nesting_of(JSContext *ctx, JSValueConst proxy, const Origin *origin, NavigableNesting *out);
void navigable_nesting_free(NavigableNesting *n);

/* The provision record's container fields (navigable_notice.h): HTML §7.1.7's clone of the initiator's policy
   container a load job carries (core/frame/navigable.c composes them), in the create notice's grammars, the two
   CSP texts as base64. Owned (malloc'd); navigable_container_free releases them. */
typedef struct {
    char *self_origin, *coep, *coep_endpoint, *coep_report_only, *coep_report_only_endpoint, *referrer_policy;
    char *policy, *policy_report_only;
} NavigableContainer;
void navigable_container_free(NavigableContainer *c);

#endif
