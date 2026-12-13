/* An act a person or the tool performs, recorded on a path for its recipe's `A` entries (solver/recipe.h). */
#ifndef ENGINE_HOST_SOLVER_ACT_RECORD_H
#define ENGINE_HOST_SOLVER_ACT_RECORD_H

#include <lexbor/dom/interfaces/element.h>

#include "quickjs.h"

struct Flow;

/* Records on `f` an act `by` (`person`, `tool` or `attacker`) of `kind` performed on the document of `ctx`'s realm, in
   the running timeline: at element `el`, named by its creation, or with `el` NULL at `word` (`document` or `window`);
   `detail` is the kind's JSON object. The document's readiness is read now, so the caller records the act before it
   runs any of it. In the person's world (a session that forks nothing) a person's act is also stated to the zone, as a
   `person.act` notice carrying its `A` fields, for the instance re-executing that world. */
void act_record(struct Flow *f, JSContext *ctx, const char *by, const char *kind, const lxb_dom_element_t *el,
                const char *word, const char *detail);

#endif
