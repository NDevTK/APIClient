/* How far the page's own run got through the page's scripts, and what the instance had found by then: one row a
 * script it ran to the end (HTML §8.1.4.4 "Calling scripts"), in the order they ended, stamped with the instance's
 * retired work. An observation: no weight reads it, and it is the instance's, so a flow's switch moves nothing in it. */
#ifndef ENGINE_HOST_SOLVER_OBSERVED_SCRIPTS_H
#define ENGINE_HOST_SOLVER_OBSERVED_SCRIPTS_H

#include "core/json_buf.h"
#include "quickjs.h"
#include "solver/novelty.h"

/* The running flow ran the script of `src` (its address, NULL for an inline one) to its end or to the report of what
   it threw. A no-op unless the flow is of the observed class (solver/flow.h's flow_observed). */
void observed_scripts_ended(JSContext *ctx, const char *src);
/* A novel identity of `kind` was paid to the running flow. */
void observed_scripts_found(NoveltyKind kind);
/* `_observedScripts`: {"rows":[{src, work, ownWork, sites, own, rest}], "now":{…}}, `now` being the same reading at
   composition. `ownWork` is what the page's own run's share received; `sites` counts the request call sites any path
   reached; `own` and `rest` count the novel identities paid so far, by kind, to the observed class and to every other
   member. */
int  observed_scripts_json(JsonBuf *b, JSContext *ctx);
void observed_scripts_free(void);

#endif
