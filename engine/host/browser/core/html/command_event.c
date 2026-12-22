/* HTML §6.5.2 "The CommandEvent interface". Its two attributes hang off a private symbol, so a page cannot forge them
   and each flow has its own. The interface object is a per-realm intrinsic. */
#include "check.h"
#include "core/html/command_event.h"

#include "core/agent_state.h"
#include "core/dom/element.h"
#include "core/dom/node.h"
#include "core/events/event.h"
#include "core/events/event_target.h"
#include "core/idl_args.h"
#include "core/idl_slots.h"
#include "core/realm.h"

static JSValue   g_key = JS_UNDEFINED;
static JSClassID g_class;          /* the class of the per-realm prototype slot; nothing wears it */
static int       g_ctor_stepid = -1;

enum { CE_SOURCE = 0, CE_COMMAND };
static const char *const CE_SLOT[] = { "source", "command" };

static JSValue js_ce_get(JSContext *ctx, JSValueConst this_val, int magic)
{
    JSAtom k = JS_ValueToAtom(ctx, g_key);
    JSValue slots = JS_UNDEFINED, v, cur, out;

    if (k == JS_ATOM_NULL) return JS_EXCEPTION;
    if (!JS_IsObject(this_val) || JS_GetOwnSlot(ctx, &slots, this_val, k) <= 0) slots = JS_UNDEFINED;
    JS_FreeAtom(ctx, k);
    if (!JS_IsObject(slots)) {
        JS_FreeValue(ctx, slots);
        return JS_ThrowTypeError(ctx, "a CommandEvent attribute was read on something that is not one");
    }
    v = JS_GetPropertyStr(ctx, slots, CE_SLOT[magic]);
    JS_FreeValue(ctx, slots);
    if (magic != CE_SOURCE) return v;
    /* "Return the result of retargeting source against this's currentTarget." */
    cur = event_current_target(ctx, this_val);
    out = event_target_retarget(ctx, v, cur);
    JS_FreeValue(ctx, cur);
    JS_FreeValue(ctx, v);
    return out;
}

/* A CommandEvent of type `type` whose attributes are `source` and `command`; all borrowed. Owned. */
static JSValue ce_make(JSContext *ctx, JSValueConst type, bool bubbles, bool cancelable, bool composed, bool trusted,
                       JSValueConst source, JSValueConst command)
{
    JSValue proto = JS_GetClassProto(ctx, g_class), ev, slots;
    JSAtom k;

    DCHECK(!JS_IsNull(proto), "a CommandEvent was made in a realm that never ran its install");
    ev = event_new_derived(ctx, proto, type, bubbles, cancelable, composed, trusted);   /* consumes proto */
    if (JS_IsException(ev)) return ev;
    slots = idl_slots_new(ctx);
    k = JS_ValueToAtom(ctx, g_key);
    CHECK(!JS_IsException(slots) && k != JS_ATOM_NULL, "a CommandEvent's attributes could not be allocated");
    JS_SetPropertyStr(ctx, slots, CE_SLOT[CE_SOURCE], JS_DupValue(ctx, source));
    JS_SetPropertyStr(ctx, slots, CE_SLOT[CE_COMMAND], JS_DupValue(ctx, command));
    JS_SetProperty(ctx, ev, k, slots);
    JS_FreeAtom(ctx, k);
    return ev;
}

JSValue command_event_new(JSContext *ctx, const char *command, JSValueConst source)
{
    JSValue type = JS_NewString(ctx, "command"), cmd = JS_NewString(ctx, command), ev;

    DCHECK(element_is(source), "a command event was fired with a source that is no Element");
    CHECK(!JS_IsException(type) && !JS_IsException(cmd), "a command event's strings could not be allocated");
    ev = ce_make(ctx, type, /*bubbles*/ false, /*cancelable*/ true, /*composed*/ false, /*trusted*/ true, source, cmd);
    JS_FreeValue(ctx, type);
    JS_FreeValue(ctx, cmd);
    CHECK(!JS_IsException(ev), "a command event could not be allocated");
    return ev;
}

static const IdlArgType CTOR_ARGS[2] = { IDL_DOMSTRING, IDL_DICT };
static const IdlDictMember INIT[] = {
    { "bubbles", IDL_BOOLEAN }, { "cancelable", IDL_BOOLEAN }, { "composed", IDL_BOOLEAN },
    { "command", IDL_DOMSTRING,          false, NULL, 1, NULL, IDL_DEFAULT_STRING, "" },
    { "source",  IDL_INTERFACE_NULLABLE, false, NULL, 1, NULL, IDL_DEFAULT_NULL,   NULL },
};

static JSValue js_ce_ctor(JSContext *ctx, JSValueConst this_val, int argc, JSValueConst *argv, int magic)
{
    JSValueConst init = argc > 1 ? argv[1] : JS_UNDEFINED;
    JSValue source, command, ev;

    (void)this_val; (void)magic;
    if (argc < 1) return JS_ThrowTypeError(ctx, "CommandEvent constructor requires a type");
    source = idl_dict_get(ctx, init, "source");
    command = idl_dict_get(ctx, init, "command");
    ev = ce_make(ctx, argv[0], idl_dict_bool(ctx, init, "bubbles"), idl_dict_bool(ctx, init, "cancelable"),
                 idl_dict_bool(ctx, init, "composed"), /*trusted*/ false, source, command);
    JS_FreeValue(ctx, source);
    JS_FreeValue(ctx, command);
    return ev;
}

static void command_event_install_realm(JSContext *ctx)
{
    JSValue base = event_proto(ctx), proto = JS_NewObjectProto(ctx, base), ctor, global;

    JS_FreeValue(ctx, base);
    CHECK(!JS_IsException(proto), "CommandEvent.prototype could not be allocated");
    idl_interface_tag(ctx, proto, "CommandEvent");
    idl_install_accessor(ctx, proto, "source", js_ce_get, CE_SOURCE, -1);
    idl_install_accessor(ctx, proto, "command", js_ce_get, CE_COMMAND, -1);
    ctor = idl_step_constructor(ctx, "CommandEvent", g_ctor_stepid);
    CHECK(!JS_IsException(ctor), "the CommandEvent interface object could not be allocated");
    JS_SetConstructor(ctx, ctor, proto);
    global = JS_GetGlobalObject(ctx);
    idl_define_global_property_reference(ctx, global, "CommandEvent", ctor);
    JS_FreeValue(ctx, global);
    JS_SetClassProto(ctx, g_class, proto);   /* the realm owns it from here */
}

void command_event_init(JSContext *ctx)
{
    JSClassDef d = { "CommandEvent" };

    DCHECK(g_ctor_stepid < 0, "command_event_init ran twice in one agent");
    g_key = JS_NewPrivateSymbol(ctx, "commandEventSlots");
    CHECK(!JS_IsException(g_key), "the CommandEvent slot key could not be allocated");
    JS_NewClassID(JS_GetRuntime(ctx), &g_class);
    CHECK(JS_NewClass(JS_GetRuntime(ctx), g_class, &d) == 0, "the CommandEvent class could not be registered");
    agent_state_class("element", &g_class, "HTML §6.5.2's CommandEvent class");
    g_ctor_stepid = idl_method_id_dict(ctx, CTOR_ARGS, 2, INIT, (int)(sizeof INIT / sizeof INIT[0]), js_ce_ctor, 0);
    idl_iface_brand(node_class_id());
    idl_iface_narrow(element_is);
    idl_optional_from(1);
    realm_declare_intrinsic(command_event_install_realm);
}

void command_event_free(JSRuntime *rt)
{
    JS_FreeValueRT(rt, g_key);
    g_key = JS_UNDEFINED;
    g_ctor_stepid = -1;
    agent_state_reached("element");
}
