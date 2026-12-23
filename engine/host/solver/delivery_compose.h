/* solver/delivery_compose.h — a flow's delivery composed as its own first work.
 *
 * The values a delivery sets come from the string domain's searches over the facets a flow filed (concolic.h's
 * ConcolicCompose): captured where those facets are, and composed by the flow that delivers them before it runs
 * any page code, each unit charged to the instance and to no clock of the path (engine.c's engine_compose_delivery)
 * and followed by a rest offer. A DeliveryCompose is that flow's ordered list of
 * compositions (Flow `compose`), one slot each, which its consumer reads by position and by the label it gave a
 * slot: a witness verification's (solver/witness_verify.c) and an @S candidate's (solver/solve.c). Its state is
 * bytes, so a sale parks it and a rebuild by re-execution composes again from its recipe, the state before its
 * first unit. */
#ifndef ENGINE_HOST_SOLVER_DELIVERY_COMPOSE_H
#define ENGINE_HOST_SOLVER_DELIVERY_COMPOSE_H

#include <stddef.h>
#include <stdint.h>
#include "solver/concolic.h"

typedef struct DeliveryCompose DeliveryCompose;

/* A delivery of `n` slots, each composing nothing until set. */
DeliveryCompose *delivery_compose_new(int n);
/* Slot `i` composes `c` (owned from here; NULL composes no value) and is read under `label` (copied; NULL for
   none). A `fallback` slot is composed only where the slots before it, back to the one that is no fallback,
   delivered nothing (no value, or the empty one). Asserts the delivery has not sealed. */
void  delivery_compose_set(DeliveryCompose *dc, int i, ConcolicCompose *c, const char *label, int fallback);
/* Takes the recipe once every slot is set; nothing steps an unsealed delivery. */
void  delivery_compose_seal(DeliveryCompose *dc);
/* A copy standing at its recipe: what a second flow composing the same delivery starts from. */
DeliveryCompose *delivery_compose_copy(const DeliveryCompose *dc);
/* A delivery standing at the slots of `dc` (NULL for none), sealed, that composes `c` (owned from here) in an unlabelled
   slot where `dc`'s own delivers nothing. */
DeliveryCompose *delivery_compose_beside(const DeliveryCompose *dc, ConcolicCompose *c);
/* The consumer's tag for whom the composition is (0 for none), kept in memory beside the state and never in its
   bytes, so a delivery read back from a record carries none. */
void  delivery_compose_set_owner(DeliveryCompose *dc, uint32_t owner);
uint32_t delivery_compose_owner(const DeliveryCompose *dc);
/* The switched-in flow composes `dc`: its slots' next units in order, each its own work with a rest offered
   after it. 1 once every slot is composed; 0 when the policy took the thread. */
int   delivery_compose_step(DeliveryCompose *dc);
int   delivery_compose_slots(const DeliveryCompose *dc);
/* Slot `i`'s label, borrowed; asserts `dc` is not parked. */
const char *delivery_compose_label(const DeliveryCompose *dc, int i);
int   delivery_compose_fallback(const DeliveryCompose *dc, int i);   /* whether it is one (delivery_compose_set) */
/* Slot `i`'s composed value, handed to the caller (owned): NULL where it composed none or was a fallback passed
   over; with `delivered`, the empty value is none too, as no head and no value. Asserts `dc` is composed. */
char *delivery_compose_take(DeliveryCompose *dc, int i, int delivered);
/* `dc`'s state appended to `*buf` (`*len` bytes, grown), and read back from `n` bytes at `b`; the read CHECKs
   they are bytes this wrote. */
void  delivery_compose_write(const DeliveryCompose *dc, uint8_t **buf, size_t *len);
DeliveryCompose *delivery_compose_read(const uint8_t *b, size_t n);
/* `dc`'s recipe appended as delivery_compose_write appends: what crosses the cold tier, since a rebuild
   re-executes from it; and a delivery standing at those bytes, its recipe. */
void  delivery_compose_recipe(const DeliveryCompose *dc, uint8_t **buf, size_t *len);
DeliveryCompose *delivery_compose_from_recipe(const uint8_t *b, size_t n);
/* A member rebuilt from the baseline composes again from its recipe, its replay's work below its recorded
   coordinate uncharged as every re-execution's is. */
void  delivery_compose_restart(DeliveryCompose *dc);
size_t delivery_compose_bytes(const DeliveryCompose *dc);
/* A member leaving residency (its sale) keeps `dc` as those bytes only, its searches' memory given back; its next
   step reads them back and continues at the unit it stood at. */
void  delivery_compose_park(DeliveryCompose *dc);
/* Compositions parked, read back, and restarted from their recipe, lifetime. */
void  delivery_compose_census(long *parks, long *unparks, long *restarts);
void  delivery_compose_free(DeliveryCompose *dc);

#endif
