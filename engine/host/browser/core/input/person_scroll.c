/* See person_scroll.h. */
#include "check.h"
#include "core/agent_state.h"
#include "core/frame/viewport.h"
#include "core/input/person_scroll.h"
#include "core/realm.h"

/* The record's elements; PS_AT is a scroll position in CSS pixels, or null. */
enum { PS_WHEELS, PS_BLOCKED, PS_AT };

static JSClassID  g_slot = JS_INVALID_CLASS_ID;
static JSRuntime *g_rt;

static JSValue ps_read(JSContext *docctx, uint32_t at)
{
    JSValue rec = realm_value_get(docctx, g_slot), v;

    DCHECK(JS_IsObject(rec), "a realm has no record of the person's scrolls: person_scroll_install did not run for it");
    v = JS_GetPropertyUint32(docctx, rec, at);
    CHECK(JS_IsNumber(v) || JS_IsNull(v), "a realm's record of the person's scrolls holds no number");
    JS_FreeValue(docctx, rec);
    return v;
}

static void ps_write(JSContext *docctx, uint32_t at, JSValue v)
{
    JSValue rec = realm_value_get(docctx, g_slot);

    JS_SetPropertyUint32(docctx, rec, at, v);
    JS_FreeValue(docctx, rec);
}

uint32_t person_scroll_wheels(JSContext *docctx)
{
    uint32_t n = 0;

    JS_ToUint32(docctx, &n, ps_read(docctx, PS_WHEELS));
    return n;
}

void person_scroll_wheel_done(JSContext *docctx)
{
    ps_write(docctx, PS_WHEELS, JS_NewUint32(docctx, person_scroll_wheels(docctx) + 1));
}

void person_scroll_moved(JSContext *docctx)
{
    ps_write(docctx, PS_AT, JS_NewFloat64(docctx, viewport_window_scroll(docctx, true)));
}

void person_scroll_painted(JSContext *docctx)
{
    if (!JS_IsNull(ps_read(docctx, PS_AT))) ps_write(docctx, PS_AT, JS_NULL);
}

bool person_scroll_ahead(JSContext *docctx)
{
    JSValue v = ps_read(docctx, PS_AT);
    double at = 0.0;

    if (JS_IsNull(v)) return false;
    JS_ToFloat64(docctx, &at, v);
    return at == viewport_window_scroll(docctx, true);
}

void person_scroll_block(JSContext *docctx)
{
    if (!person_scroll_blocked(docctx)) ps_write(docctx, PS_BLOCKED, JS_NewInt32(docctx, 1));
}

bool person_scroll_blocked(JSContext *docctx)
{
    int32_t v = 0;

    JS_ToInt32(docctx, &v, ps_read(docctx, PS_BLOCKED));
    return v != 0;
}

void person_scroll_init(JSContext *ctx)
{
    DCHECK(g_rt == NULL, "person_scroll_init ran twice in one agent");
    g_rt = JS_GetRuntime(ctx);
    g_slot = realm_value_declare(ctx, "the person's wheels a document finished, where they took it, and whether it may refuse one");
    agent_state_ptr("person_scroll", &g_rt, "the runtime the realm slot of the person's scrolls was declared in");
    agent_state_realm_slot("person_scroll", &g_slot, "the per-realm slot of the person's scrolls");
    realm_declare_intrinsic(person_scroll_install);
}

void person_scroll_install(JSContext *ctx)
{
    JSValue rec = JS_NewObjectProto(ctx, JS_NULL);

    CHECK(!JS_IsException(rec), "a realm's record of the person's scrolls could not be allocated");
    JS_SetPropertyUint32(ctx, rec, PS_WHEELS, JS_NewUint32(ctx, 0));
    JS_SetPropertyUint32(ctx, rec, PS_BLOCKED, JS_NewInt32(ctx, 0));
    JS_SetPropertyUint32(ctx, rec, PS_AT, JS_NULL);
    realm_value_set(ctx, g_slot, rec);
}

void person_scroll_free(JSRuntime *rt)
{
    DCHECK(g_rt == rt, "the person's scrolls were released against a runtime other than the one they were declared in");
    (void)rt;
    g_slot = JS_INVALID_CLASS_ID;
    g_rt = NULL;
}
