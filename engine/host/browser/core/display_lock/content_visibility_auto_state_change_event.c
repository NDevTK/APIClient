/* See content_visibility_auto_state_change_event.h. */
#include "check.h"
#include "core/agent_state.h"
#include "core/display_lock/content_visibility_auto_state_change_event.h"
#include "core/events/event.h"
#include "core/idl_args.h"
#include "core/realm.h"

#define NAME "ContentVisibilityAutoStateChangeEvent"

static JSClassID g_class;
static JSValue g_key = JS_UNDEFINED;   /* the private Symbol `skipped` lives under */
static int g_id_ctor = -1;

static JSValue cv_event_proto(JSContext *ctx)
{
    JSValue p = JS_GetClassProto(ctx, g_class);

    DCHECK(!JS_IsNull(p), NAME ".prototype was asked for in a realm that never installed it");
    return p;
}

static JSValue cv_event_attach(JSContext *ctx, JSValue ev, bool skipped)
{
    JSAtom k;

    if (JS_IsException(ev)) return ev;
    k = JS_ValueToAtom(ctx, g_key);
    CHECK(k != JS_ATOM_NULL, "the " NAME " slot key could not be reached");
    JS_DefinePropertyValue(ctx, ev, k, JS_NewBool(ctx, skipped), 0);
    JS_FreeAtom(ctx, k);
    return ev;
}

JSValue content_visibility_auto_state_change_event_new(JSContext *ctx, bool skipped)
{
    JSValue type = JS_NewString(ctx, "contentvisibilityautostatechange");
    JSValue ev = event_new_derived(ctx, cv_event_proto(ctx), type, true, true, false, true);

    JS_FreeValue(ctx, type);
    CHECK(!JS_IsException(ev), "a " NAME " could not be allocated");
    return cv_event_attach(ctx, ev, skipped);
}

static JSValue js_cv_event_skipped(JSContext *ctx, JSValueConst this_val, int magic)
{
    JSAtom k = JS_ValueToAtom(ctx, g_key);
    JSValue v = JS_UNDEFINED;

    (void)magic;
    CHECK(k != JS_ATOM_NULL, "the " NAME " slot key could not be reached");
    if (!JS_IsObject(this_val) || JS_GetOwnSlot(ctx, &v, this_val, k) <= 0) v = JS_UNDEFINED;
    JS_FreeAtom(ctx, k);
    return JS_IsBool(v) ? v : JS_ThrowTypeError(ctx, "the receiver is not a " NAME);
}

static JSValue js_cv_event_ctor(JSContext *ctx, JSValueConst this_val, int argc, JSValueConst *argv, int magic)
{
    JSValueConst init = argc > 1 ? argv[1] : JS_UNDEFINED;

    (void)this_val; (void)magic;
    return cv_event_attach(ctx, event_new_derived(ctx, cv_event_proto(ctx), argv[0], idl_dict_bool(ctx, init, "bubbles"),
                                                  idl_dict_bool(ctx, init, "cancelable"), idl_dict_bool(ctx, init, "composed"), false),
                           idl_dict_bool(ctx, init, "skipped"));
}

static void cv_event_install_realm(JSContext *ctx)
{
    JSValue base = event_proto(ctx), proto = JS_NewObjectProto(ctx, base);

    JS_FreeValue(ctx, base);
    CHECK(!JS_IsException(proto), NAME ".prototype could not be allocated");
    idl_interface_tag(ctx, proto, NAME);
    idl_install_accessor(ctx, proto, "skipped", js_cv_event_skipped, 0, -1);
    JS_SetClassProto(ctx, g_class, proto);
}

void content_visibility_auto_state_change_event_install(JSContext *ctx, JSValueConst global)
{
    JSValue ctor = idl_step_constructor(ctx, NAME, g_id_ctor), proto = cv_event_proto(ctx);

    CHECK(!JS_IsException(ctor), "the " NAME " interface object could not be allocated");
    JS_SetConstructor(ctx, ctor, proto);
    JS_FreeValue(ctx, proto);
    idl_define_global_property_reference(ctx, global, NAME, ctor);
}

void content_visibility_auto_state_change_event_init(JSContext *ctx)
{
    static const IdlArgType CTOR_ARGS[2] = { IDL_DOMSTRING, IDL_DICT };
    static const IdlDictMember INIT[] = {
        { "bubbles", IDL_BOOLEAN }, { "cancelable", IDL_BOOLEAN }, { "composed", IDL_BOOLEAN }, { "skipped", IDL_BOOLEAN },
    };
    JSClassDef def = { NAME };

    DCHECK(g_id_ctor < 0, NAME " is declared once per agent");
    JS_NewClassID(JS_GetRuntime(ctx), &g_class);
    CHECK(JS_NewClass(JS_GetRuntime(ctx), g_class, &def) == 0, NAME "'s prototype slot could not be declared");
    g_key = JS_NewPrivateSymbol(ctx, "contentVisibilityAutoStateChangeEventSkipped");
    CHECK(!JS_IsException(g_key), "the " NAME " slot key could not be allocated");
    g_id_ctor = idl_method_id_dict(ctx, CTOR_ARGS, 2, INIT, (int)(sizeof INIT / sizeof INIT[0]), js_cv_event_ctor, 0);
    idl_optional_from(1);
    agent_state_class("display_lock", &g_class, NAME "'s prototype slot");
    agent_state_value("display_lock", &g_key, "the private key a " NAME "'s `skipped` lives under");
    agent_state_id("display_lock", &g_id_ctor, NAME "'s constructor declaration");
    realm_declare_intrinsic(cv_event_install_realm);
}

void content_visibility_auto_state_change_event_free(JSRuntime *rt)
{
    JS_FreeValueRT(rt, g_key);
    agent_state_reached("display_lock");
}
