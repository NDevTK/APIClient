/* solver/witness_verify.h — verifying an endpoint witness by firing it.
 *
 * An @H sighting's witness (solver/endpoint.h's `witness`) says what its flow assumed. A witness whose every
 * assumption is a pin on one attacker-deliverable source is a value an attacker can hand the page, as is a marked
 * sighting's delivery, so it is checked the way @S checks a PoC: an ordinary candidate flow on the one frontier
 * re-runs the document from the baseline with every value the delivery sets delivered through its source's real
 * transform (concolic_deliver for the first, concolic_set_gates for the others). If such a run
 * reaches the witnessed request assuming nothing of its own, the witness is verified. A run that never reaches
 * it proves nothing: the witness stays unverified as a parked search, never "infeasible".
 *
 * This file owns the session's verification queue and the minting of those flows. solver/endpoint.c decides
 * which witnesses are eligible, composes the key, and makes the observation. */
#ifndef ENGINE_HOST_SOLVER_WITNESS_VERIFY_H
#define ENGINE_HOST_SOLVER_WITNESS_VERIFY_H

#include "quickjs.h"
#include "solver/concolic.h"

struct Flow;

/* The value a marked sighting's verification delivers at its root where no whole value is composed: letters
   only, so every percent-encode set leaves it as it is. */
#define WITNESS_VERIFY_MARKER "apiclientverify"

/* The verification key: the witnessed request's method and path and the witness's canonical identity, composed
   with concolic_ident_compose's length-prefixed encoding. Owned by the caller. */
char *witness_verify_key(const char *method, const char *path, const char *witness_canon);
/* …split back into its three fields, each owned by the caller. Asserts the key is one this file composed. */
void  witness_verify_key_split(const char *key, char **method, char **path, char **witness_canon);

/* One further source a verification sets beside its substitution: the declared source, the value its read
   answers (concolic_gate_beside) and its base's head (concolic_compose_head's, or NULL). */
typedef struct { const char *src; const char *val; const char *head; } WitnessVerifyGate;
/* Queues one verification for this session: substitute `payload` for the source `src`, behind `head` (the URL
   component's head concolic_compose_head captured from the queuing flow's facets, or NULL), set the `ngate` further
   sources `gates`, and watch for `key`'s request. One per key per session: a key already queued, seeded or
   rebuilt from the cold tier is not queued again. Every string is copied. */
void  witness_verify_queue(const char *key, const char *src, const char *payload, const char *head,
                           const WitnessVerifyGate *gates, int ngate);
/* A marked sighting's verification, queued with its delivery still to compose (each composition captured from the
   queuing flow's facets and owned from here): `whole`, the root member's whole value, else WITNESS_VERIFY_MARKER
   behind `head`'s; and each further source's value `gates[i].val` behind `gheads[i]`'s (any of them NULL for
   none). `observe` names what the run observes beside the request (the marked piece), copied. The verification
   flow composes them as its own first work (solver/delivery_compose.h). One per key: a key already queued frees
   what it was handed. */
void  witness_verify_queue_composed(const char *key, const char *observe, const char *src, ConcolicCompose *whole,
                                    ConcolicCompose *head, const WitnessVerifyGate *gates, ConcolicCompose **gheads,
                                    int ngate);
/* What a verification of a request an attacker only triggers performs beside its values, all borrowed: the messages the
   path took as flow_deliveries_text spells them (NULL for none), and the `n` drives it called in order, as
   engine_orphan_wait_seat takes them. */
typedef struct { const char *dl; const uint64_t *hash; const uint32_t *doc; const unsigned char *again; int n; }
    WitnessVerifyActs;
/* Hands `key`'s verification `acts`, copied; nothing where its flow is minted already. Asserts the key is queued. */
void  witness_verify_perform(const char *key, const WitnessVerifyActs *acts);
/* The switched-in verification flow `f` has composed its delivery (Flow `compose`, delivery_compose_step): the
   payload becomes `f`'s and the heads its queue entry's, each taken from the composition, which the caller frees.
   An entry whose composed delivery and observed piece are an earlier composed entry's of the same request is that
   entry's run: `f` retires before any page code, and its witnesses are raised with that run's
   (endpoint_verify_alias). */
void  witness_verify_composed(struct Flow *f);
/* Each key whose run is `key`'s (witness_verify_composed), handed to `cb`; answers how many. */
int   witness_verify_aliases_each(const char *key, void (*cb)(void *ud, const char *alias), void *ud);
/* The head `key`'s verification is delivered behind, or NULL for none; asserts the key is queued and its delivery
   composed. Borrowed. */
const char *witness_verify_head(const char *key);
/* `key`'s further sources as concolic_set_gates takes them (a head NULL for none); answers how many and asserts
   the key is queued and its delivery composed. Borrowed. */
int   witness_verify_gates(const char *key, char *const **srcs, char *const **vals, char *const **heads);
/* `key`'s further sources as one text witness_verify_resumed reads back (the cold tier's field), each head empty
   while the delivery is composed; owned. */
char *witness_verify_gates_text(const char *key);
/* The derived rows (concolic_source_chain) `key`'s delivery at `src` and its further sources are composed through,
   or NULL for none; owned. */
char *witness_verify_chain(const char *key, const char *src);
/* Mints a flow for every queued verification not yet seeded. Called at the pick beside solve_seed_candidates,
   so a verification is a member of the one frontier. Returns how many flows it added. */
int   witness_verify_seed(JSContext *ctx);
/* Whether witness_verify_seed would mint a flow. */
int   witness_verify_seeds_owed(void);
/* A verification flow rebuilt from the cold tier, with the head (or NULL) and the further sources' text
   (witness_verify_gates_text) its record carried, `composing` where the flow's delivery is still composed (its
   heads then come from the flow's composition): records its key as seeded so this session does not mint a
   second run for the same witness, and answers the verification's index for fire_target_request. */
int   witness_verify_resumed(const char *key, const char *head, const char *gates_text, int composing);
/* The key of the session's verification at index `i`, borrowed until witness_verify_free. Asserts `i` names one. */
const char *witness_verify_key_at(int i);
/* `key`'s request was observed: the session's runs of it have nothing left to show. The running one is measured
   (Flow.cand_measured) and yields; each other retires at its next step, which asks witness_verify_over. */
void  witness_verify_observed(const char *key);
/* Whether `f` is a run whose verification was observed, by it or by another. A read, O(1). */
bool  witness_verify_over(const struct Flow *f);
/* Per-session teardown of the queue. */
void  witness_verify_free(void);

#endif
