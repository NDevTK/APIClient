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
   answers (concolic_gate_beside) and its base's head (concolic_url_head, or NULL). */
typedef struct { const char *src; const char *val; const char *head; } WitnessVerifyGate;
/* Queues one verification for this session: substitute `payload` for the source `src`, behind `head` (the URL
   component's head concolic_url_head composed from the queuing flow's facets, or NULL), set the `ngate` further
   sources `gates`, and watch for `key`'s request. One per key per session: a key already queued, seeded or
   rebuilt from the cold tier is not queued again. Every string is copied. */
void  witness_verify_queue(const char *key, const char *src, const char *payload, const char *head,
                           const WitnessVerifyGate *gates, int ngate);
/* A marked sighting's verification, queued with its delivery still to compose (each composition captured from the
   queuing flow's facets and owned from here): `whole`, the root member's whole value, else WITNESS_VERIFY_MARKER
   behind `head`'s; and each further source's value `gates[i].val` behind `gheads[i]`'s (any of them NULL for
   none). The verification flow composes them as its own first work (witness_verify_compose_step). One per key:
   a key already queued frees what it was handed. */
void  witness_verify_queue_composed(const char *key, const char *src, ConcolicCompose *whole, ConcolicCompose *head,
                                    const WitnessVerifyGate *gates, ConcolicCompose **gheads, int ngate);
/* A verification flow's delivery while it is composed, owned by the flow (Flow `vcompose`). */
typedef struct WitnessVerifyCompose WitnessVerifyCompose;
/* The switched-in verification flow `f` composes its delivery: its compositions' next units, each its own work
   with a rest offered after it. Once composed, the payload is `f`'s and the heads its queue entry's, `vcompose`
   is freed, and 1 is answered; 0 when the policy took the thread. */
int   witness_verify_compose_step(struct Flow *f);
/* `vc`'s state appended to `*buf` (`*len` bytes, grown), and read back from `n` bytes at `b`, whole; the read
   CHECKs they are bytes this wrote. */
void  witness_verify_compose_write(const WitnessVerifyCompose *vc, uint8_t **buf, size_t *len);
WitnessVerifyCompose *witness_verify_compose_read(const uint8_t *b, size_t n);
/* `vc`'s recipe, its state before its first unit, appended as witness_verify_compose_write appends: what crosses
   the cold tier, since a rebuild re-executes from it (Time-travel resume); and a composition from those bytes. */
void  witness_verify_compose_recipe(const WitnessVerifyCompose *vc, uint8_t **buf, size_t *len);
WitnessVerifyCompose *witness_verify_compose_from_recipe(const uint8_t *b, size_t n);
/* A member rebuilt from the baseline composes again from its recipe, its replay's work below its recorded
   coordinate uncharged as every re-execution's is. */
void  witness_verify_compose_restart(WitnessVerifyCompose *vc);
size_t witness_verify_compose_bytes(const WitnessVerifyCompose *vc);
/* A member leaving residency (its sale) keeps `vc` as those bytes only, its searches' memory given back; its next
   step reads them back and continues at the unit it stood at. */
void  witness_verify_compose_park(WitnessVerifyCompose *vc);
/* Compositions parked, read back, and restarted from their recipe, lifetime. */
void  witness_verify_compose_census(long *parks, long *unparks, long *restarts);
void  witness_verify_compose_free(WitnessVerifyCompose *vc);
/* The head `key`'s verification is delivered behind, or NULL for none; asserts the key is queued and its delivery
   composed. Borrowed. */
const char *witness_verify_head(const char *key);
/* `key`'s further sources as concolic_set_gates takes them (a head NULL for none); answers how many and asserts
   the key is queued and its delivery composed. Borrowed. */
int   witness_verify_gates(const char *key, char *const **srcs, char *const **vals, char *const **heads);
/* `key`'s further sources as one text witness_verify_resumed reads back (the cold tier's field), each head empty
   while the delivery is composed; owned. */
char *witness_verify_gates_text(const char *key);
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
/* Per-session teardown of the queue. */
void  witness_verify_free(void);

#endif
