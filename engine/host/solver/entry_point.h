/* The JavaScript entry points a page registers, which the surface states beside its requests: each listener an
   act another party performs reaches (the attacker's postMessage to the Window, the victim's click, typing or
   drop; core/events/listener_act.h), with the attacker sources the act hands it and how it is reached. The table
   is the surface's, not a flow's: it is not COW-captured, and a sighting in any world is the record's. See
   entry_point.c. */
#ifndef ENGINE_HOST_SOLVER_ENTRY_POINT_H
#define ENGINE_HOST_SOLVER_ENTRY_POINT_H

#include <stdbool.h>
#include <stdint.h>

/* Who performs the act that reaches an entry point: the attacker's own document, or the victim, whose ordinary
   interaction the attacker induces. */
typedef enum { ENTRY_BY_ATTACKER, ENTRY_BY_VICTIM } EntryBy;

/* One attacker source the act hands the listener, by its declared name: a JS value whose type facet is `types`
   (CONCOLIC_TYF_* bits), or, with `bytes`, a byte sequence (a dropped file's). Borrowed. */
typedef struct {
    const char *name;
    bool bytes;
    int types;
} EntrySource;

struct Flow;

/* The entry point listener_act_of's `act` reaches in a document of serialized origin `origin`, whose listener is
   the body of cross-session name `listener` (quickjs's JS_OrphanHash), performed `by`, handing the listener the
   `n` sources `src`. A `dispatched` act (a click) is one event dispatched along its path, so its entry point is
   the act at its target, whichever listener the walk met first; any other act calls its one listener, which is
   part of what the entry point is. A new entry point is filed and its NOVELTY_ENTRY identity credited to the
   running flow; a known one is a known-unpaid ask. `reached` is whether an attacker reaches the path the act stands on
   (attack_reaches): an entry point no such path met is learned API. `path` and `f` are NULL at the act. At a finishing
   flow `f`, running, whose whole path an attacker reaches and that performed it as its chain's member `member`, `path` is the `n` classes (concolic.h's
   ConcolicInputClass) its path holds of each source, which the row keeps once per distinct vector with the acts
   `f` performs to reach that member (act_list_json_upto). Borrows every argument. */
void entry_point_note(const char *act, uint64_t listener, bool dispatched, const char *origin, EntryBy by,
                      const EntrySource *src, int n, bool reached, const int *path, const struct Flow *f, int member);

/* The entry point rows filed or changed since the zone's take last reached them, one page of the line
   ENTRY_TAKE_SPELLING and then one JSON row per line, `identity` first (solver/novelty.h's spelling), or "" once
   every row was taken. A row's `reached` is whether some path an attacker
   reaches met it, and `paths` an array of the distinct finished ones of those, each an object:
   `classes`, an array of `any`|`type`|`domain`|`exact` aligned with `sources`; `acts`, the acts its flow performed
   to reach the entry point as a PoC states them, each message's data and origin composed from its domain, or null
   where a member of the chain has no act a person performs; and `composeRefused`, where a message's data composed
   none, what refused it. The page is this file's until the next call. */
#define ENTRY_TAKE_SPELLING "entry-rows/4"
const char *entry_point_take(void);

/* Releases the table; the agent's release column calls it beside endpoint_free, before novelty_free. */
void entry_point_free(void);

#endif
