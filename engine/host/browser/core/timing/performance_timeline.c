/* Performance Timeline §2.1 Extensions to the Performance interface. See performance_timeline.h. */
#include "check.h"
#include "quickjs.h"
#include "core/agent_state.h"
#include "core/idl_args.h"
#include "core/realm.h"
#include "core/timing/performance.h"
#include "core/timing/performance_observer.h"
#include "core/timing/performance_timeline.h"

static int g_id_get = -1, g_id_by_type = -1, g_id_by_name = -1;

/* The three members, which are §5.4 with some of its inputs null. */
typedef enum { PT_ALL = 0, PT_BY_TYPE, PT_BY_NAME } PtMember;

static JSValue js_pt_get(JSContext *ctx, JSValueConst this_val, int argc, JSValueConst *argv, int magic)
{
    JSValueConst name = JS_NULL, type = JS_NULL;

    switch ((PtMember)magic) {
    case PT_ALL:
        break;
    case PT_BY_TYPE:
        type = argv[0];
        break;
    case PT_BY_NAME:
        name = argv[0];
        /* Asked of the call: an omitted `type` is null. */
        if (idl_arg_given(argc, argv, 1)) type = argv[1];
        break;
    }
    return performance_observer_entries(ctx, performance_environment(this_val), name, type);
}

static void performance_timeline_install(JSContext *ctx)
{
    JSValue proto = performance_proto(ctx);

    idl_install_method(ctx, proto, "getEntries", g_id_get);
    idl_install_method(ctx, proto, "getEntriesByName", g_id_by_name);
    idl_install_method(ctx, proto, "getEntriesByType", g_id_by_type);
    JS_FreeValue(ctx, proto);
}

void performance_timeline_init(JSContext *ctx)
{
    static const IdlArgType BY_TYPE_ARGS[1] = { IDL_DOMSTRING };
    static const IdlArgType BY_NAME_ARGS[2] = { IDL_DOMSTRING, IDL_DOMSTRING };

    DCHECK(g_id_get < 0, "performance_timeline_init ran twice: the members are declared once per agent");
    g_id_get = idl_method_id(ctx, NULL, 0, js_pt_get, PT_ALL);
    idl_this_iface(performance_is, "Performance");
    g_id_by_type = idl_method_id(ctx, BY_TYPE_ARGS, 1, js_pt_get, PT_BY_TYPE);
    idl_this_iface(performance_is, "Performance");
    g_id_by_name = idl_method_id(ctx, BY_NAME_ARGS, 2, js_pt_get, PT_BY_NAME);
    idl_optional_from(1);
    idl_this_iface(performance_is, "Performance");
    agent_state_id("performance_timeline", &g_id_get, "Performance Timeline §2.1.1 getEntries()'s declaration");
    agent_state_id("performance_timeline", &g_id_by_type,
                   "Performance Timeline §2.1.2 getEntriesByType()'s declaration");
    agent_state_id("performance_timeline", &g_id_by_name,
                   "Performance Timeline §2.1.3 getEntriesByName()'s declaration");
    realm_declare_intrinsic(performance_timeline_install);
}

void performance_timeline_free(void)
{
    g_id_get = g_id_by_type = g_id_by_name = -1;
}
