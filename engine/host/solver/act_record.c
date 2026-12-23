/* An act a person or the tool performs, recorded for a recipe. See act_record.h. */
#include <stdlib.h>
#include <string.h>

#include "check.h"
#include "core/dom/creation_name.h"
#include "core/dom/document.h"
#include "core/dom/node.h"
#include "core/events/listener_act.h"
#include "solver/act_record.h"
#include "solver/act_replay.h"
#include "solver/engine.h"
#include "solver/flow.h"
#include "solver/solve.h"
#include "solver/world.h"

void act_record(struct Flow *f, JSContext *ctx, const char *by, const char *kind, const lxb_dom_element_t *el,
                const char *word, const char *detail)
{
    const lxb_dom_node_t *document = node_of(document_object(ctx));
    char *name = NULL;

    DCHECK(f != NULL && (el == NULL) != (word == NULL) &&
               (!word || !strcmp(word, "document") || !strcmp(word, "window")),
           "an act was recorded with no flow, or with both or neither of an element and a word for its target");
    DCHECK(document != NULL && document->type == LXB_DOM_NODE_TYPE_DOCUMENT &&
               (!el || el->node.owner_document == lxb_dom_interface_document(document)),
           "an act was recorded in a realm whose document is not its target's");
    if (el && (name = element_creation_name(el)) == NULL) {
        DFAIL("an act targets an element made at host time, which no creation names: name the host's elements "
              "a page can reach by the spec step that makes them");
        return;
    }
    flow_recipe_act_push(f, by, kind, document_doc(ctx), name ? name : word, detail, document_readiness_of(document));
    if (!strcmp(by, "person") && engine_session_forks()) {
        char *loc = el ? listener_act_target_locator(ctx, lxb_dom_interface_node((lxb_dom_element_t *)el)) : NULL;

        person_gestures_add(ctx, &f->gestures, kind, name ? name : word, loc ? loc : word ? word : "document", detail,
                            flow_drives_called(f), f->user_acts_n);
        free(loc);
    }
    free(name);
    if (!strcmp(by, "person")) act_replay_took(f);
    /* The person's world states each of the person's acts to the zone as it is performed, with its due point, so
       the solving instance re-executing that world performs it as a recorded input (solver/act_replay.h):
       `person.act <kind> <document> <target> <detail> <after> <readiness>`, `none` for no due input. */
    if (!engine_session_forks() && !strcmp(by, "person")) {
        const FlowAct *a = &f->recipe_acts[f->recipe_acts_n - 1];
        char *after = solve_act_after(ctx, f, f->recipe_acts_n - 1), *op;
        const char *const fields[] = { a->kind, world_doc_seed_path(a->doc), a->target, a->detail,
                                       *after ? after : "none", a->readiness };

        op = engine_notice_build("person.act", fields, sizeof fields / sizeof fields[0]);
        engine_host_notify(ctx, op);
        free(op);
        free(after);
    }
}
