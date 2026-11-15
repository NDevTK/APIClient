/* The requests a tagged member's lineage parks: the member and every arm assembled from it after the tag
 * (engine.c's engine_sibling_assemble copies Flow.lineage). A host tags members at one instant and reads, per
 * member, its identity there (the decision state it stood on, decide_blob_digest, with the deliveries and fire
 * target of its recipe) and the identities ("METHOD url") its lineage parked since, which is how two runs of one
 * document are compared member by member: a cold resume's restored members against the same members in a run
 * that never parked. It observes only: no call moves a rank, and nothing
 * allocates through the reclaim edge. */
#ifndef ENGINE_HOST_SOLVER_LINEAGE_H
#define ENGINE_HOST_SOLVER_LINEAGE_H
#include <stdint.h>
#include "solver/flow.h"

/* Tag `f`, a started member not yet tagged, with the next lineage; answers it. */
uint32_t lineage_tag(Flow *f);
/* A request of `method` to `url` was parked on `f` (engine.c's pending_park_request); recorded when `f` is tagged. */
void lineage_request(const Flow *f, const char *method, const char *url);
/* The lineages tagged so far. */
int lineage_count(void);
/* Lineage `i` (0-based): its member's identity at the tag, and its requests in byte order, borrowed until
   lineage_free. */
uint64_t lineage_identity(int i);
int lineage_requests(int i, const char *const **reqs);
void lineage_free(void);

#endif
