/* See wheel_progress.h. */
#include "check.h"
#include "core/agent_state.h"
#include "core/input/wheel_progress.h"
#include "core/realm.h"

/* The record's elements. */
enum { WP_TURNED, WP_BLOCKED };

static JSClassID  g_slot = JS_INVALID_CLASS_ID;
static JSRuntime *g_rt;

static uint32_t wp_read(JSContext *docctx, uint32_t at)
{
    JSValue rec = realm_value_get(docctx, g_slot), v;
    uint32_t n = 0;

    DCHECK(JS_IsObject(rec), "a realm has no record of its wheels: wheel_progress_install did not run for it");
    v = JS_GetPropertyUint32(docctx, rec, at);
    CHECK(JS_ToUint32(docctx, &n, v) == 0, "a realm's record of its wheels holds no number");
    JS_FreeValue(docctx, v);
    JS_FreeValue(docctx, rec);
    return n;
}

static void wp_write(JSContext *docctx, uint32_t at, uint32_t n)
{
    JSValue rec = realm_value_get(docctx, g_slot);

    JS_SetPropertyUint32(docctx, rec, at, JS_NewUint32(docctx, n));
    JS_FreeValue(docctx, rec);
}

void wheel_progress_turned(JSContext *docctx) { wp_write(docctx, WP_TURNED, wp_read(docctx, WP_TURNED) + 1); }
uint32_t wheel_progress_count(JSContext *docctx) { return wp_read(docctx, WP_TURNED); }

void wheel_progress_block(JSContext *docctx)
{
    if (!wheel_progress_blocked(docctx)) wp_write(docctx, WP_BLOCKED, 1);
}

bool wheel_progress_blocked(JSContext *docctx) { return wp_read(docctx, WP_BLOCKED) != 0; }

void wheel_progress_init(JSContext *ctx)
{
    DCHECK(g_rt == NULL, "wheel_progress_init ran twice in one agent");
    g_rt = JS_GetRuntime(ctx);
    g_slot = realm_value_declare(ctx, "the person's wheels a document finished, and whether it may refuse one");
    agent_state_ptr("wheel_progress", &g_rt, "the runtime the wheels' realm slot was declared in");
    agent_state_realm_slot("wheel_progress", &g_slot, "the per-realm slot of the person's wheels");
    realm_declare_intrinsic(wheel_progress_install);
}

void wheel_progress_install(JSContext *ctx)
{
    JSValue rec = JS_NewObjectProto(ctx, JS_NULL);

    CHECK(!JS_IsException(rec), "a realm's record of its wheels could not be allocated");
    JS_SetPropertyUint32(ctx, rec, WP_TURNED, JS_NewUint32(ctx, 0));
    JS_SetPropertyUint32(ctx, rec, WP_BLOCKED, JS_NewUint32(ctx, 0));
    realm_value_set(ctx, g_slot, rec);
}

void wheel_progress_free(JSRuntime *rt)
{
    DCHECK(g_rt == rt, "the wheels' record was released against a runtime other than the one it was declared in");
    (void)rt;
    g_slot = JS_INVALID_CLASS_ID;
    g_rt = NULL;
}
