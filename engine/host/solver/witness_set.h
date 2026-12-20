/* solver/witness_set.h — what one sighting's flow assumed, as a persistent set.
 *
 * A sighting's witness (solver/endpoint.h's `witness`) is every pin and assumed decision its flow's path
 * constraint holds, and every example a source's string domain proposed on it, stated as that source's pin. A path that files a witness at each sighting would copy what every earlier sighting already
 * copied, so storage would grow with the square of the path's depth. The set is a hash array mapped trie whose
 * versions are immutable and share every node a later version did not change, the way a flow's COW delta shares
 * its baseline: a version built on another costs the entries it adds. solver/concolic.c keeps one version per
 * frozen constraint segment, so a witness is the version under its flow's head plus the head's own entries.
 *
 * A pin is an element per source, so a nearer pin of one source replaces the one under it, as the constraint's
 * nearest copy shadows the copies below; an assumed decision is an element per spelling and arm, so two
 * decisions that state one assumption are one element. */
#ifndef ENGINE_HOST_SOLVER_WITNESS_SET_H
#define ENGINE_HOST_SOLVER_WITNESS_SET_H

#include <stdint.h>
#include "solver/concolic.h"
#include "solver/paged.h"

typedef enum { WIT_PIN = 0, WIT_BRANCH, WIT_OUTCOME } WitWhat;
/* One element: a pin (`subject` the source, `value` and `kind` its determination) or an assumed decision
   (`subject` the spelling, `taken` the arm or completion, `value` NULL, `over` its subject's ConcolicOver bits,
   0 for a pin). `assumed` is a pin's concolic.h fact that no example confirmed its arm; it is not part of the
   identity. Strings owned by the set. */
typedef struct { WitWhat what; char *subject; char *value; ConcolicLit kind; int taken; int assumed; unsigned over; }
    WitEntry;

/* An immutable version, reference counted. NULL is the empty set. */
typedef struct WitSet WitSet;

/* `s` with one element added, as a new reference (`s` stays the caller's): a pin of a source `s` holds replaces
   it; an element `s` holds already answers `s` itself with one more reference. Strings are copied. */
WitSet *wit_set_with(WitSet *s, WitWhat what, const char *subject, const char *value, ConcolicLit kind,
                     int taken, int assumed, unsigned over);
WitSet *wit_set_ref(WitSet *s);
void    wit_set_unref(WitSet *s);
int     wit_set_count(const WitSet *s);
int     wit_set_pins(const WitSet *s);   /* how many of the elements are pins */
/* Whether two versions hold the same elements, `assumed` aside: a version shared by both answers at once, and
   two built apart are compared by node, which the trie's shape makes canonical. */
int     wit_set_equal(const WitSet *a, const WitSet *b);
/* The elements in wit_entry_cmp's order, borrowed from `s` (which must outlive the array); the array is the
   caller's to free. `*n` is the count; NULL for the empty set, and with `*n` nonzero where the array's allocation
   was refused at the floor, which the caller answers (a composition between steps is then absent). */
const WitEntry **wit_set_sorted(const WitSet *s, int *n);
/* The same order held in pages (solver/paged.h), for a composition between steps, which asks the allocator for
   no block past a page: `*out` (empty on entry) holds the set's count of borrowed elements in `out->p.n`, sorted
   in place and sealed. 1, or
   0 where a page was refused at the floor (the composition is then absent); paged_free(&out->p) either way. */
PAGED_DEFINE(WitEntryPages, const WitEntry *)
int     wit_set_sorted_paged(const WitSet *s, WitEntryPages *out);
int     wit_entry_cmp(const WitEntry *a, const WitEntry *b);

#endif
