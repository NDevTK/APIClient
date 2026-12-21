/* See script_blocking_style_sheet.h. */
#include "core/html/script_blocking_style_sheet.h"

#include "check.h"
#include "core/agent_state.h"
#include "core/dom/document.h"
#include "core/dom/element_set.h"
#include "core/dom/node.h"
#include "core/realm.h"
#include "core/rendering/visual_update.h"
#include "solver/flow.h"

/* The realm's record. `set` is the script-blocking style sheet set; `emptied` the arrival stamp of its last
   emptying, 0 before one; `held` whether a sheet in the body holds the parser; `task` the arrival stamp of the
   task the parser asked to read on in, 0 for none. JS properties, so each flow holds its own. */
static JSClassID g_slot = JS_INVALID_CLASS_ID;

void script_blocking_init(JSContext *ctx)
{
    DCHECK(g_slot == JS_INVALID_CLASS_ID, "script_blocking_init ran twice — its realm slot is the agent's");
    g_slot = realm_value_declare(ctx, "HTML §4.2.7 script-blocking style sheet set");
    agent_state_realm_slot("document", &g_slot,
                           "the per-realm slot HTML §4.2.7's script-blocking style sheet set lives in");
}

void script_blocking_free(void)
{
    DCHECK(g_slot != JS_INVALID_CLASS_ID, "the script-blocking set was released in an agent that never declared it");
    agent_state_reached("document");   /* the slot is reset by document_agent_free's agent_state_undo */
}

void script_blocking_install(JSContext *ctx)
{
    JSValue rec = JS_NewObjectProto(ctx, JS_NULL);

    CHECK(!JS_IsException(rec), "OOM building a realm's script-blocking style sheet record");
    JS_SetPropertyStr(ctx, rec, "set", element_set_new(ctx));
    JS_SetPropertyStr(ctx, rec, "emptied", JS_NewInt64(ctx, 0));
    JS_SetPropertyStr(ctx, rec, "held", JS_FALSE);
    JS_SetPropertyStr(ctx, rec, "task", JS_NewInt64(ctx, 0));
    realm_value_set(ctx, g_slot, rec);
}

static JSValue sb_get(JSContext *realm, const char *field)
{
    JSValue rec = realm_value_get(realm, g_slot), v;

    DCHECK(JS_IsObject(rec), "a realm was asked for its script-blocking style sheet record and holds none");
    v = JS_GetPropertyStr(realm, rec, field);
    JS_FreeValue(realm, rec);
    return v;
}

static void sb_put(JSContext *realm, const char *field, JSValue v)
{
    JSValue rec = realm_value_get(realm, g_slot);

    CHECK(JS_SetPropertyStr(realm, rec, field, v) >= 0, "OOM writing a script-blocking style sheet record");
    JS_FreeValue(realm, rec);
}

static uint64_t sb_stamp(JSContext *realm, const char *field)
{
    JSValue v = sb_get(realm, field);
    int64_t n = 0;

    DCHECK(JS_IsNumber(v), "a script-blocking style sheet record's stamp is no number");
    JS_ToInt64(realm, &n, v);
    JS_FreeValue(realm, v);
    return (uint64_t)n;
}

static void sb_put_stamp(JSContext *realm, const char *field)
{
    sb_put(realm, field, JS_NewInt64(realm, (int64_t)flow_work_seq_next()));
}

void script_blocking_append(lxb_dom_element_t *el)
{
    lxb_dom_node_t *n = lxb_dom_interface_node(el);
    JSContext *realm = document_realm_of(n);
    JSValue set;

    DCHECK(realm != NULL && node_is_connected(n),
           "an element outside a document tree, or in a Document no realm holds, contributes no script-blocking "
           "style sheet");
    set = sb_get(realm, "set");
    element_set_append(realm, set, n);
    JS_FreeValue(realm, set);
}

void script_blocking_remove(lxb_dom_element_t *el)
{
    lxb_dom_node_t *n = lxb_dom_interface_node(el);
    JSContext *realm = document_realm_of(n);
    JSValue set;

    if (realm == NULL) return;
    set = sb_get(realm, "set");
    if (element_set_remove(realm, set, n) && element_set_len(realm, set) == 0) {
        sb_put_stamp(realm, "emptied");
        /* §6.6.7 flush autofocus candidates step 5.5 leaves the candidates to the next rendering opportunity. */
        visual_update_document_changed(n->owner_document);
    }
    JS_FreeValue(realm, set);
}

bool script_blocking_document_has(JSContext *realm)
{
    JSValue set = sb_get(realm, "set");
    bool has = element_set_len(realm, set) > 0;

    JS_FreeValue(realm, set);
    return has;
}

void script_blocking_hold_parser(JSContext *realm)
{
    DCHECK(script_blocking_document_has(realm), "a parser was held for a sheet that is not in its Document's set");
    sb_put(realm, "held", JS_TRUE);
}

bool script_blocking_parser_held(JSContext *realm)
{
    JSValue v = sb_get(realm, "held");
    bool held = JS_ToBool(realm, v) != 0;

    JS_FreeValue(realm, v);
    if (held && !script_blocking_document_has(realm)) {
        sb_put(realm, "held", JS_FALSE);
        held = false;
    }
    return held;
}

int script_blocking_spin(JSContext *ctx, JSContext *realm, JSStepHdr *hdr)
{
    DCHECK(script_blocking_document_has(realm), "a parser spun for style sheets with none blocking scripts");
    DCHECK(sb_stamp(realm, "task") == 0, "a parser spun for style sheets while it waits for a task of its own");
    return step_spin_run(ctx, hdr, SCRIPT_BLOCKING_SPIN_KEY(document_doc(realm)));
}

int script_blocking_spin_task(JSContext *ctx, JSContext *realm, JSStepHdr *hdr)
{
    DCHECK(sb_stamp(realm, "task") == 0, "a parser asked twice for one task to read on in");
    sb_put_stamp(realm, "task");
    return step_spin_run(ctx, hdr, SCRIPT_BLOCKING_SPIN_KEY(document_doc(realm)));
}

void script_blocking_parser_aborted(JSContext *realm)
{
    int64_t key = SCRIPT_BLOCKING_SPIN_KEY(document_doc(realm));

    if (!JS_ParkedFlowSpins(JS_GetRuntime(realm), key)) return;
    JS_EndParkedSpin(JS_GetRuntime(realm), key);
    script_blocking_spin_ended(realm);
}

uint64_t script_blocking_spin_due(JSContext *realm)
{
    uint64_t task = sb_stamp(realm, "task");

    if (task != 0) return task;
    return script_blocking_document_has(realm) ? 0 : sb_stamp(realm, "emptied");
}

void script_blocking_spin_ended(JSContext *realm)
{
    sb_put(realm, "task", JS_NewInt64(realm, 0));
}
