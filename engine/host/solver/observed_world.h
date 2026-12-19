/* solver/observed_world.h — what the person's world observed, stated on its result for the differential oracle
 * (testing/census/oracle.mjs, against the followed Chrome on the same page): the DOM §4.3.2 mutation records an
 * observer registered on the top-level document at its creation with childList, attributes, characterData and
 * subtree receives (what testing/census/chrome_observe.cjs installs), and the document's values read back at the
 * timeline's last moment. The person's world forks nothing (main.c's qjs_set_observed_world), so its one timeline is
 * the observed world; a solving instance states none. The log is the instance's, not page state: it mints no
 * wrapper and allocates nothing on the page's heap, so it moves nothing the timeline computes, its work clock
 * included.
 *
 * Named residual. Not covered: records for a node removed within the observer's notification (§4.2.3 remove step
 * 15's transient observer), and a document the top-level traversable navigates to within this instance. Next diff
 * builds both: a removed-subtree mark cleared where §4.3 step 6.3 drops transients, and the log restarting at the
 * new active document. Absence shows as kinds on detached nodes missing in the engine, and a navigating seed's log
 * naming its first document. */
#ifndef ENGINE_HOST_SOLVER_OBSERVED_WORLD_H
#define ENGINE_HOST_SOLVER_OBSERVED_WORLD_H

#include <stdbool.h>
#include <stddef.h>

#include <lexbor/dom/dom.h>

#include "core/json_buf.h"

/* How many of a record's added and removed nodes, and how many records in order, the log keeps by name: the oracle's
   Chrome capture keeps the same (chrome_observe.cjs's MUTATION_HEAD and its node slice), so the two heads compare
   record for record. Every record is counted by kind whatever its position. */
#define OBSERVED_WORLD_RECORD_NODES 8
#define OBSERVED_WORLD_HEAD_RECORDS 400

/* This instance runs the person's world and `top` is its top-level traversable's document: the log and the read-back
   are about `top`. Called once per instance, before the document's first node is inserted (main.c's qjs_init). */
void observed_world_begin(lxb_dom_document_t *top);
/* Releases the log and the read-back; the instance states nothing until observed_world_begin again. */
void observed_world_end(void);

/* Whether a record whose target is `target` reaches the top-level document's observer: `target` is an inclusive
   descendant of the document stated to observed_world_begin (DOM §4.3.2 step 2's inclusive ancestors, the
   observer's `subtree`). False in an instance that stated none. */
bool observed_world_logs(const lxb_dom_node_t *target);

/* DOM §4.3.2 for the top-level document's observer: a record of `type` (mutation_record.h's MR_TYPE_*) for
   `target`, with the attribute's local name `attr` (NULL unless `type` is attributes) and the record's addedNodes
   and removedNodes, BORROWED, of which the first OBSERVED_WORLD_RECORD_NODES are named. A no-op unless
   observed_world_logs(target). Called at each site that queues the record, at the point §4.3.2 is reached, before
   any early return for want of a page observer, and immediately before mutation_observer_queue_record where one
   follows (which asserts the note). */
void observed_world_mutation(int type, const lxb_dom_node_t *target, const char *attr,
                             const lxb_dom_node_t *const *added, size_t n_added,
                             const lxb_dom_node_t *const *removed, size_t n_removed);

/* The nodes strictly between `prev` and `next` among `parent`'s children (NULL meaning the list's start or end),
   the first OBSERVED_WORLD_RECORD_NODES of them into `out` and their whole count answered: a tree mutation record's
   addedNodes, read once they are linked, for a caller that holds the record's siblings and not the list. */
size_t observed_world_between(const lxb_dom_node_t *parent, const lxb_dom_node_t *prev, const lxb_dom_node_t *next,
                              const lxb_dom_node_t **out);

/* The consumer half of observed_world_mutation's contract, for mutation_observer_queue_record: a record for a target
   the log covers was noted by the site that queues it. `file`/`line` are the queueing site's. */
void observed_world_check_noted(int type, const lxb_dom_node_t *target, const char *file, int line);

/* Reads the document's values back as the oracle's Chrome half does once the page is quiet (its `document` reads:
   title, URL, readiness and the element census), from the running timeline's tree. Called where the person's
   timeline leaves the thread with its deltas applied (solver/engine.c's switch-out and finish), so the last call is
   the timeline's last moment; `at` names which. A no-op in an instance that stated no document.
   Named residual. Not covered: the values a realm's own state answers (document.cookie's names, localStorage's
   keys, document.referrer, navigator's members). Next diff builds them from the cookie jar, the storage shed and
   the navigator's draws, read without running page code. Absence shows as the oracle's `values-unexported` row on
   every seed. */
void observed_world_read_back(const char *at);

/* The `observedWorld` member of the result document: null in an instance that stated no document, else the log
   (`mutations`: total, counts by kind, head) and the last read-back (`values`, null before the first). */
int observed_world_json(JsonBuf *b);

#endif
