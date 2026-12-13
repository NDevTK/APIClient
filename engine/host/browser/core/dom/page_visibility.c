/* PAGE VISIBILITY — HTML §6.2 "Page visibility". See page_visibility.h for why this is ONE source and one
   derived comparison. */
#include <stdlib.h>
#include <string.h>

#include "check.h"
#include "quickjs.h"
#include "core/agent_state.h"
#include "core/idl_args.h"
#include "core/realm.h"
#include "core/dom/document.h"
#include "core/dom/page_visibility.h"
#include "core/events/event.h"
#include "core/events/event_target.h"
#include "solver/compose.h"
#include "solver/concolic.h"
#include "core/idl_lang_types.h"
#include "solver/decide.h"
#include "solver/world.h"

/* §6.2's states. This user agent PRESENTS every document it holds — it computes every step of
   update-the-rendering and omits only the paint, which is the one step with no headless equivalent — so the
   INITIAL answer is "visible". That is a UA decision the spec asks the UA to make (§6.2's "set the initial
   visibility state"), not a value invented for want of a display. */
#define VIS_VISIBLE "visible"
#define VIS_HIDDEN  "hidden"

/* §6.2's VISIBILITY STATE IS DOCUMENT STATE, and it was a constant. `visibilityState` is not a fact about the
 * user agent that never changes — §6.2 defines "update the visibility state", HTML §7.5.9 CALLS it (unloading a
 * document sets it to "hidden" between pagehide and unload), and a page that listens for `visibilitychange`
 * gets nothing from a getter that answers the same string for ever. A constant makes the read honest and the
 * WRITE impossible, and the write is half the feature.
 *
 * IT LIVES IN THIS REALM'S OWN BASELINE RECORD, the shape document.c's readiness and §8.12 Animation frames's animation-frame map
 * already use, for the two reasons stated there: the record is unreachable from the page, so nothing but this
 * component can write the state; and `state` is an ordinary property write, so the heap COW captures it and one
 * arm of a fork can background its document without touching its sibling's.
 *
 * THE CONCOLIC IS UNCHANGED BY THIS, and that is the point. The DOMAIN is still {hidden|visible} — a real user
 * can background the tab at any moment, so a page's `if (document.hidden)` must still fork both worlds — and
 * what the stored state supplies is the EXAMPLE. Collapsing the read to the stored concrete would delete the
 * arm and everything it reaches, which is what CLAUDE.md means by never collapsing a modelable value to
 * bare-concrete. */
static JSClassID g_vis_slot = JS_INVALID_CLASS_ID;

/* The record's integer field `name`. */
static int32_t vis_field(JSContext *ctx, const char *name)
{
    JSValue rec = realm_value_get(ctx, g_vis_slot), v;
    int32_t n = 0;

    DCHECK(JS_IsObject(rec), "a realm answered for its document's visibility state with no record");
    v = JS_GetPropertyStr(ctx, rec, name);
    DCHECKF(JS_IsNumber(v), "the visibility state record has no number `%s`", name);
    JS_ToInt32(ctx, &n, v);
    JS_FreeValue(ctx, v);
    JS_FreeValue(ctx, rec);
    return n;
}

static const char *vis_state_of(JSContext *ctx)
{
    return vis_field(ctx, "hidden") ? VIS_HIDDEN : VIS_VISIBLE;
}

/* THE SOURCE IDENTITY, malloc'd, spelled once for both members and the engine's own read, because it is the key
   the path constraint is built from. The state is a function of the document and of how many times §6.2's update
   moved it (the unload steps hide it, HTML §7.5.9), so both are in the key: one identity names one value on a
   path, and a page's read before the unload and its `visibilitychange` listener's read after are two questions. */
static char *vis_src(JSContext *ctx)
{
    char *src = composef("{visibilityState#%s@%d}", world_doc_name(document_doc(ctx)), (int)vis_field(ctx, "changes"));

    CHECK(src != NULL, "page visibility: OOM composing the visibility state's source identity");
    return src;
}

/* `readonly attribute DocumentVisibilityState visibilityState` — the SOURCE, whose example is the state. */
static JSValue js_vis_state(JSContext *ctx, JSValueConst this_val, int magic)
{
    char *src = vis_src(ctx);
    JSValue v;

    (void)this_val; (void)magic;
    v = concolic_source_wrap(ctx, "{" VIS_HIDDEN "|" VIS_VISIBLE "}", src,
                             idl_member_types("Document", "visibilityState"), JS_NewString(ctx, vis_state_of(ctx)));
    free(src);
    return v;
}

bool page_visibility_set(JSContext *ctx, bool hidden)
{
    JSValue rec;

    /* Step 1: a state that is already the new one changes nothing and fires nothing. */
    if ((strcmp(vis_state_of(ctx), VIS_HIDDEN) == 0) == hidden) return false;
    rec = realm_value_get(ctx, g_vis_slot);
    DCHECK(JS_IsObject(rec), "a realm was asked to update a visibility state it has no record for");
    JS_SetPropertyStr(ctx, rec, "hidden", JS_NewInt32(ctx, hidden ? 1 : 0));   /* step 2 */
    JS_SetPropertyStr(ctx, rec, "changes", JS_NewInt32(ctx, vis_field(ctx, "changes") + 1));
    JS_FreeValue(ctx, rec);
    return true;
}

/* `readonly attribute boolean hidden` — §6.2 defines it as `visibilityState === "hidden"`, so that is what it
   IS here: a comparison over the one source, which keys the same constraint entry a page's own
   `visibilityState === "hidden"` would. The example is the comparison's real answer over the example. */
static JSValue vis_hidden_value(JSContext *ctx)
{
    JSValue state = js_vis_state(ctx, JS_UNDEFINED, 0), r;
    char *src;

    if (!concolic_is(state)) {
        /* No source overlay (a conformance host): the state is the plain modelled string, so the comparison is
           the plain modelled boolean. The spec's answer, computed rather than asserted. */
        const char *s = JS_ToCString(ctx, state);
        bool hidden = s && !strcmp(s, VIS_HIDDEN);
        if (s) JS_FreeCString(ctx, s);
        JS_FreeValue(ctx, state);
        return JS_NewBool(ctx, hidden);
    }
    /* THE KIND IS STATED AND NOT ASSUMED — HTML §6.2 Page visibility defines this member as a comparison of
       the visibility state against the STRING "hidden", which is what makes the key this composes identical
       to the one a page's own `document.visibilityState === "hidden"` composes. */
    src = vis_src(ctx);
    r = concolic_new_cmp(ctx, src, OPCMP_EQ, CONCOLIC_LIT_STRING, VIS_HIDDEN);
    free(src);
    /* The comparison over the example. */
    concolic_set_example(ctx, r, JS_NewBool(ctx, !strcmp(vis_state_of(ctx), VIS_HIDDEN)));
    JS_FreeValue(ctx, state);
    return r;
}

static JSValue js_vis_hidden(JSContext *ctx, JSValueConst this_val, int magic)
{
    (void)this_val; (void)magic;
    return vis_hidden_value(ctx);
}

bool page_visibility_hidden(JSContext *ctx)
{
    JSValue v = vis_hidden_value(ctx);
    int arm;
    bool hidden;

    if (!concolic_is(v)) {                    /* a conformance host: the plain modelled boolean */
        hidden = JS_ToBool(ctx, v);
        JS_FreeValue(ctx, v);
        return hidden;
    }
    /* CONCRETIZE ON THE PIN. The page's `if (document.hidden)` forked and its taken arm decided this exact
       predicate for this flow; a C read cannot fork, so it takes that decision rather than answering with a
       default the forked arm contradicts. Asked BY VALUE so decide.c stays the only speller of the key. */
    arm = decide_value_arm(v);
    if (arm >= 0) {
        JS_FreeValue(ctx, v);
        return arm == 1;
    }
    /* The flow has committed to neither arm, so the example is the answer — this document's actual stored
       state, which is "visible" for a UA that presents every document it holds until something hides it. */
    {
        JSValue ex = concolic_example(ctx, v);
        hidden = JS_ToBool(ctx, ex);
        JS_FreeValue(ctx, ex);
    }
    JS_FreeValue(ctx, v);
    return hidden;
}

void page_visibility_init(JSContext *ctx)
{
    /* DECLARED ONCE PER AGENT, like every other realm value. The initial state is §6.2's "set the initial
       visibility state", which for this user agent is "visible".
       NOT `if (g_vis_slot == JS_INVALID_CLASS_ID)`. There is one declaration site and document_init reaches
       it unconditionally, so that test could never be true — what it COULD do is hand a second agent the slot
       id a dead runtime issued,
       which is the shape core/agent_state.h found five inits in and 8987603c deleted. */
    DCHECK(g_vis_slot == JS_INVALID_CLASS_ID, "page_visibility_init ran twice — §6.2's realm slot is declared once per AGENT");
    g_vis_slot = realm_value_declare(ctx, "the document's §6.2 visibility state");
    /* WHAT THIS COMPONENT HOLDS FOR THE AGENT, DECLARED — core/agent_state.h. The row is `document` and
       NOT this file: §6.2 is declared from document_init, so document_agent_free is the release that
       reaches this one, and a sub-component names the row that releases it. The class id was minted
       inside core/platform.c's declare column and named to no declaration, which is the direction that
       file's conservation identity aborts on — a handle nothing gives back, read by the next agent's
       own init as a latch. */
    agent_state_realm_slot("document", &g_vis_slot,
                           "Page Visibility §6.2's per-realm visibility-state slot");
}

/* RELEASED BY ITS DECLARER — §6.2 is declared from document_init, so document_agent_free gives it back. The
   RECORDS are the realms', released with their contexts; the slot ID is the agent's, and a release that kept it
   would answer a second agent's first read out of an array a dead runtime sized. */
void page_visibility_free(void)
{
    DCHECK(g_vis_slot != JS_INVALID_CLASS_ID, "§6.2's visibility state was released in an agent that never declared it");
    /* THE SLOT IS NOT PUT BACK HERE ANY MORE. It is declared under `document`, whose release ends in
       agent_state_undo — one reset, computed from the registry that already holds this slot's address
       and its kind. A line here as well would be a SECOND resetter beside that one, which is the pair
       core/agent_state.h's undo exists to stop being kept by hand. */
    /* AND THE CASCADE REACHED THIS FILE — the claim that entitles document_agent_free's last line to put
       this file's slot back. See core/agent_state.h's agent_state_reached. */
    agent_state_reached("document");
}

void page_visibility_install(JSContext *ctx, JSValueConst proto)
{
    /* §6.2's SET THE INITIAL VISIBILITY STATE, run where a realm gets its Document members — one record per
       realm, because the state is one Document's. It is written HERE rather than lazily on the first read: a
       record built on first touch would be built inside whichever flow happened to read first, which is the
       defect CLAUDE.md names for per-realm intrinsics, and it would make one flow's document the baseline for
       every other. */
    JSValue rec = JS_NewObjectProto(ctx, JS_NULL);

    CHECK(!JS_IsException(rec), "page visibility: OOM building a realm's §6.2 visibility state record");
    JS_SetPropertyStr(ctx, rec, "hidden", JS_NewInt32(ctx, 0));
    JS_SetPropertyStr(ctx, rec, "changes", JS_NewInt32(ctx, 0));
    realm_value_set(ctx, g_vis_slot, rec);

    idl_install_accessor(ctx, proto, "visibilityState", js_vis_state, 0, -1);
    idl_install_accessor(ctx, proto, "hidden", js_vis_hidden, 0, -1);
}
