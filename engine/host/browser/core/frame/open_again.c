/* core/frame/open_again.c — the attacker opening this page's address again (see open_again.h). */
#include <stdlib.h>
#include <string.h>

#include "check.h"
#include "core/agent_state.h"   /* agent_state_id: the step ids the agent's release gives back */
#include "quickjs.h"
#include "quickjs-step.h"
#include "core/dom/document.h"
#include "core/frame/navigable.h"
#include "core/frame/open_again.h"
#include "core/frame/window_proxy.h"
#include "core/storage/storage_shed.h"

#define OAG_STAGES(X)                                                                                        \
    X(OAG_OPEN, "HTML §7.2.2.1 window open steps, performed by an attacker page with this page's address as " \
                "url: the new top-level traversable's state, then its document's load")
enum { OAG_STAGES(JS_STEP_STAGE_ENUM) };
static const char *const OAG_STEPS[] = { OAG_STAGES(JS_STEP_STAGE_LABEL) NULL };

typedef struct {
    JSStepHdr hdr;   /* first — the driver writes the def and the operand bounds through it */
} OpenAgainFlow;
/* What the machine's closure holds: a reader's address, or null for this page's own, and whether its window is this one. */
enum { OAG_ADDRESS, OAG_SAME_WINDOW, OAG_DATA };

/* The address the attacker opened this realm's traversable at, borrowed, or NULL for a navigable it did not open. */
static const char *opened_address(JSContext *ctx)
{
    JSValueConst proxy = document_window_proxy(ctx);
    const char *a;

    if (!window_proxy_is(proxy) || window_proxy_is_remote(proxy)) return NULL;
    a = window_proxy_opened_address(proxy);
    return a && (!strncmp(a, "https:", 6) || !strncmp(a, "http:", 5)) ? a : NULL;
}

bool open_again_available(JSContext *ctx) { return opened_address(ctx) != NULL; }

static int open_again_step(JSContext *ctx, void *st, JSValue cb_result, JSValue **out_cb, int *out_argc)
{
    OpenAgainFlow *s = st;
    const char *addr;
    bool reader;

    (void)out_cb; (void)out_argc;
    JS_FreeValue(ctx, cb_result);
    STEP_DISPATCH(OAG_STAGES, s->hdr.stage, s->hdr.def->algorithm, JS_STEP_ABRUPT);

    STEP_ARM(OAG_OPEN);
    reader = JS_IsString(JS_StepClosureData(&s->hdr, OAG_ADDRESS));
    addr = reader ? JS_ToCString(ctx, JS_StepClosureData(&s->hdr, OAG_ADDRESS)) : opened_address(ctx);
    DCHECK(addr != NULL, "the page was opened again in a realm open_again_available refuses");
    if (!addr) return JS_STEP_DONE;
    /* The new traversable's own state before its document exists: an empty session shed and a name the
       opener's target gives it. */
    if (!JS_VALUE_GET_BOOL(JS_StepClosureData(&s->hdr, OAG_SAME_WINDOW))) {
        storage_shed_session_forget(ctx);
        window_proxy_name_forget(ctx, document_window_proxy(ctx));
    }
    navigable_open_again_load(ctx, addr, reader);
    if (reader) JS_FreeCString(ctx, addr);
    return JS_STEP_DONE;
}

static void open_again_visit(JSContext *ctx, void *st, JSStepVisit *v)
{
    (void)ctx; (void)st; (void)v;   /* the machine holds nothing past its header; the address is re-read */
}

static const JSTrampStepDef open_again_def = {
    sizeof(OpenAgainFlow), open_again_step, NULL, 0,
    .visit = open_again_visit,
    .algorithm = "the attacker opening this page's address again, as HTML §7.2.2.1's window open steps",
    .steps = OAG_STEPS
};

/* Registered with the agent (core/platform.c's `open_again` row), so no flow writes it. */
static int g_open_again_stepid = -1;

void open_again_init(JSContext *ctx)
{
    DCHECK(g_open_again_stepid < 0, "open_again_init ran twice in one agent");
    g_open_again_stepid = JS_RegisterStepDef(JS_GetRuntime(ctx), &open_again_def);
    CHECK(g_open_again_stepid >= 0, "the open-again machine could not be registered with this runtime");
    agent_state_id("open_again", &g_open_again_stepid, "the attacker's second open's step machine");
}

void open_again_free(void) { agent_state_undo("open_again"); }   /* an index into the runtime's step table */

static JSValue *open_flow(JSContext *ctx, JSValue address, bool same_window)
{
    JSValueConst data[OAG_DATA] = { [OAG_ADDRESS] = address, [OAG_SAME_WINDOW] = JS_NewBool(ctx, same_window) };
    JSValue fn;
    JSValue *base;

    DCHECK(g_open_again_stepid >= 0, "the page was opened again before open_again_init registered its machine");
    CHECK(!JS_IsException(address), "open again: OOM keeping a reader's address");
    fn = JS_NewStepClosure(ctx, g_open_again_stepid, 0, OAG_DATA, data);
    CHECK(!JS_IsException(fn), "the open-again task callee could not be allocated");
    JS_FreeValue(ctx, address);
    base = JS_FlowNewCall(ctx, fn, JS_UNDEFINED, 0, NULL, false);
    JS_FreeValue(ctx, fn);
    CHECK(base != NULL, "the open-again task frame could not be allocated");
    return base;
}

JSValue *open_again_flow(JSContext *ctx) { return open_flow(ctx, JS_NULL, false); }

JSValue *open_reader_flow(JSContext *ctx, const char *address, bool same_window)
{
    DCHECK(address != NULL && *address, "a reader's page was opened with no address");
    return open_flow(ctx, JS_NewString(ctx, address), same_window);
}
