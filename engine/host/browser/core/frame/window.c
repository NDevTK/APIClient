/* HTML §7.2.2 "The Window object": the global's class, its prototype chain, indexed and named access, and the
   members about its navigable. A member of the platform that is not Window's own is installed by its own
   component.

   A member answers for the navigable its receiver names (window_proxy_this_navigable), and the realm's own only
   when there is no receiver: a same-origin WindowProxy's read finds the other document's getter and calls it
   with the proxy as `this` (§7.2.3.5 step 3). */
#include <stdlib.h>
#include <string.h>

#include "core/dom/document_name_index.h"
#include "check.h"
#include "quickjs.h"
#include "core/agent_state.h"
#include "core/frame/window.h"
#include "core/frame/agent_cluster.h"
#include "core/frame/secure_context.h"
#include "core/frame/document_lifecycle.h"
#include "core/frame/window_proxy.h"
#include "core/dom/document.h"
#include "core/url/url.h"
#include "core/frame/bar_prop.h"
#include "core/html/html_iframe.h"
#include "core/html/focus.h"
#include "core/dom/selection.h"
#include "core/events/event_target.h"
#include "core/events/report_exception.h"
#include "core/dom/collections.h"
#include "core/dom/named_walk.h"
#include "core/dom/node.h"
#include "core/dom/unknown_markup.h"
#include "core/idl_args.h"
#include "core/idl_name_chain.h"
#include "quickjs-step.h"
#include "solver/concolic.h"
#include "core/realm.h"
#include "solver/cow.h"
#include <lexbor/core/base.h>

/* §7.2.2.1's `closed`. The navigable's state, which `window.closed` and `iframe.contentWindow.closed` both read. */
static JSValue js_win_closed(JSContext *ctx, JSValueConst this_val, int magic)
{
    JSValueConst nav = window_proxy_this_navigable(ctx, this_val);

    (void)magic;
    if (JS_IsUninitialized(nav)) return JS_EXCEPTION;
    return JS_NewBool(ctx, window_proxy_closed(ctx, nav));
}

/* §8.2's `isSecureContext`: §8.1.3.5's answer for this realm's environment. Known and never unknown, since the
   document has a real address. A getter, since a navigation can replace the document under the same global. */
static JSValue js_win_is_secure_context(JSContext *ctx, JSValueConst this_val, int magic)
{
    JSValueConst nav = window_proxy_this_navigable(ctx, this_val);

    (void)magic;
    if (JS_IsUninitialized(nav)) return JS_EXCEPTION;
    /* secure_context_is answers for a realm, so a receiver naming another navigable needs its active document's
       realm. */
    DCHECK(JS_VALUE_GET_PTR(nav) == JS_VALUE_GET_PTR(document_window_proxy(ctx)),
           "HTML §8.2 The WindowOrWorkerGlobalScope mixin's isSecureContext was read with ANOTHER navigable "
           "as its receiver — §8.1.3.5 answers for THIS's relevant settings object and secure_context_is "
           "answers for a realm, so build the edge from a navigable to its active document's realm and ask "
           "that one");
    return JS_NewBool(ctx, secure_context_is(ctx));
}

/* §8.1.4.6's reportError(e), a step machine because the report fires an `error` event at the page's listeners.
   The algorithm is report_exception_run. `e` is page input and may be anything, so nothing is asserted about it.
   The conversion to `any` runs no code (Web IDL §3.2.1), so it needs no declaration in the argument machine. */
#define WRE_STAGES(X)                                                                                         \
    X(WRE_REPORT, "HTML §8.1.4.6 Runtime script errors' reportError method step 1 (report an exception e for "  \
                  "this), whose own cursor is the ReportExceptionWork record this machine holds and not this " \
                  "stage")
enum { WRE_STAGES(JS_STEP_STAGE_ENUM) };
static const char *const WRE_STEPS[] = { WRE_STAGES(JS_STEP_STAGE_LABEL) NULL };

typedef struct {
    JSStepHdr hdr;              /* first, since the driver writes through it */
    uint8_t   started;
    ReportExceptionWork rep;    /* the report being made */
} JSWinReportError;

static int g_report_error_stepid = -1;

static void js_win_report_error_visit(JSContext *ctx, void *st, JSStepVisit *v)
{
    report_exception_work_visit(ctx, &((JSWinReportError *)st)->rep, v);
}

static JSValue js_win_report_error_fini(JSContext *ctx, void *st, bool take_result)
{
    (void)ctx;
    (void)st;
    (void)take_result;
    /* The method returns undefined whether or not the event fired. */
    return JS_UNDEFINED;
}

static int js_win_report_error_step(JSContext *ctx, void *st, JSValue cb_result, JSValue **out_cb, int *out_argc)
{
    JSWinReportError *s = st;
    int r;

    DCHECK(s->hdr.stage == WRE_REPORT,
           "§8.1.4.6's reportError resumed into a stage it does not have — this machine is ONE step of the "
           "standard and delegates the whole of report an exception to the record it holds, which keeps its own");
    if (!s->started) {
        JSValueConst nav;

        JS_FreeValue(ctx, cb_result);   /* nothing was asked yet */
        cb_result = JS_UNDEFINED;
        /* Web IDL §3.7.7's receiver check, before the algorithm. */
        nav = window_proxy_this_navigable(ctx, s->hdr.this_val);
        if (JS_IsUninitialized(nav))
            return JS_STEP_ABRUPT;   /* the TypeError is pending */
        /* report_exception_run reports for its `ctx`, so a receiver naming another navigable would fire the
           wrong document's listeners. `frames[0].reportError(e)` is not one: it calls the frame's own function,
           in the frame's realm. */
        DCHECK(JS_VALUE_GET_PTR(nav) == JS_VALUE_GET_PTR(document_window_proxy(ctx)),
               "HTML §8.1.4.6 Runtime script errors' reportError was invoked with ANOTHER navigable as its "
               "receiver — its one step is \"report an exception e for this\", and core/events/"
               "report_exception.h's report_exception_run takes no global and reads the DEFINING realm's, so "
               "give report_exception_run the `global` parameter §8.1.4.6 already states and hand it this "
               "receiver's active document's global");
        /* Before anything can fail, since the teardown frees what the state holds. */
        report_exception_work_start(&s->rep);
        s->started = 1;
    }
    /* The driver owns the argument, and the record keeps its own reference to what it needs. */
    r = report_exception_run(ctx, &s->rep, step_arg(&s->hdr, 0), cb_result, out_cb, out_argc);
    if (r)
        return r;   /* parked in a listener or between steps */
    return JS_STEP_DONE;
}

static const JSTrampStepDef js_win_report_error_def = {
    sizeof(JSWinReportError), js_win_report_error_step, js_win_report_error_fini, 0,
    .visit = js_win_report_error_visit,
    .algorithm = "HTML §8.1.4.6 Runtime script errors' reportError",
    .steps = WRE_STEPS
};

/* §7.2.2.1's stop(). Step 2 is not built and stops the run here, so that it is not mistaken for a member that
   does nothing. It is §7.5.11's stop loading a navigable: set the ongoing navigation to null (window_proxy.h
   holds it), then abort the document and its descendants (core/frame/document_abort.h). §8.4.1 step 8 in
   core/html/document_open.c needs the same. */
static JSValue js_win_stop(JSContext *ctx, JSValueConst this_val, int argc, JSValueConst *argv, int magic)
{
    JSValueConst nav = window_proxy_this_navigable(ctx, this_val);

    (void)argv; (void)magic;
    if (JS_IsUninitialized(nav)) return JS_EXCEPTION;   /* the TypeError is pending */
    DCHECK(argc == 0,
           "HTML §7.2.2.1 Opening and closing windows declares `undefined stop()` with no arguments and this "
           "body was reached with one — the declaration in window_init and the IDL have come apart");
    (void)argc;
    /* Step 1. */
    if (window_proxy_navigable_null(ctx, nav)) return JS_UNDEFINED;
    /* Step 2. */
    DFAIL("HTML §7.2.2.1 Opening and closing windows' `stop()` step 2 is STOP LOADING this's navigable, and "
          "this engine has no entry for it. BUILD HTML §7.4.2.5 Aborting navigation's `ongoing navigation` on "
          "the navigable (a navigation ID, \"traversal\", or null, initially null) and its `set the ongoing "
          "navigation` operation in core/frame/navigable.c, then §7.5.11 Aborting a document load's `stop "
          "loading a navigable` over it. That diff must land ALL THREE SITES TOGETHER, because the field's one "
          "writer and its other reader are already written as absences waiting for it: "
          "core/frame/session_history.c's §7.4.6.2 step 5.1 writes it, and core/html/document_open.c's §8.4.1 "
          "step 8 reads it. Step 3 is core/frame/document_abort.h's document_abort_and_descendants_run. Until then "
          "this member must CRASH rather than "
          "share §6.6.6's `blur` no-effect body, which is what made an unbuilt capability read as the "
          "standard's own do-nothing");
    return JS_UNDEFINED;   /* release: nothing is stopped */
}

/* §7.2.2.2's `length`: the document-tree child navigables, counted at each read. */
static JSValue js_win_length(JSContext *ctx, JSValueConst this_val, int magic)
{
    JSValueConst nav = window_proxy_this_navigable(ctx, this_val);

    (void)magic;
    if (JS_IsUninitialized(nav)) return JS_EXCEPTION;
    /* This counts the realm's document. The proxy's own `length` answers for any navigable and can suspend for
       one in another instance, which a plain getter cannot. */
    DCHECK(JS_VALUE_GET_PTR(nav) == JS_VALUE_GET_PTR(document_window_proxy(ctx)),
           "§7.2.2.2's `length` was read with ANOTHER navigable as its receiver, and this body counts THIS "
           "realm's child navigables. The proxy spelling answers it for any navigable and suspends where the "
           "document is a peer's — declare this member a step machine over that same body so both spellings "
           "are one answer, which is what §7.2.2.1's `closed` already is");
    return JS_NewInt32(ctx, iframe_child_navigable_count(ctx));
}

/* §7.2.2.4's `frameElement`. The last step asks for same origin-domain, which can fail within one instance: one
   of two same-origin documents may have set `document.domain`. */
static JSValue js_win_frame_element(JSContext *ctx, JSValueConst this_val, int magic)
{
    JSValueConst nav = window_proxy_this_navigable(ctx, this_val);
    JSValue container, parent;
    bool same_origin_domain;

    (void)magic;
    if (JS_IsUninitialized(nav)) return JS_EXCEPTION;
    /* Steps 1 and 2. It is null as soon as the navigable is detached, before its document is destroyed. */
    if (window_proxy_navigable_null(ctx, nav)) return JS_NULL;
    /* Steps 3 and 4. */
    container = window_proxy_container(ctx, nav);
    if (JS_IsNull(container)) return JS_NULL;
    /* Step 5. The container's node document is the parent navigable's active document (§7.3.1.3). This realm
       stands for the current settings object: another document reaches this getter only after §7.2.3.5's
       same-origin check on W. */
    parent = window_proxy_parent_navigable(ctx, nav);
    DCHECK(window_proxy_is(parent),
           "§7.2.2.4 found a navigable with a §7.3.1.3 CONTAINER and no parent navigable — every child "
           "navigable is nested in the one its container's node document belongs to, and the create writes "
           "both links in one step (core/frame/navigable.c)");
    same_origin_domain = window_proxy_same_origin_domain_of(ctx, parent);
    JS_FreeValue(ctx, parent);
    if (!same_origin_domain) {
        JS_FreeValue(ctx, container);
        return JS_NULL;
    }
    return container;   /* step 6 */
}

/* §7.2.2's `window`, `self` and `frames`: the realm's [[GlobalThisValue]], which is its navigable's WindowProxy. */
static JSValue js_win_global_this(JSContext *ctx, JSValueConst this_val, int magic)
{
    JSValueConst nav = window_proxy_this_navigable(ctx, this_val);

    (void)magic;
    if (JS_IsUninitialized(nav)) return JS_EXCEPTION;
    return JS_DupValue(ctx, nav);
}

static JSValue js_win_parent(JSContext *ctx, JSValueConst this_val, int magic)
{
    JSValueConst nav = window_proxy_this_navigable(ctx, this_val);

    (void)magic;
    if (JS_IsUninitialized(nav)) return JS_EXCEPTION;
    return window_proxy_parent(ctx, nav);
}

static JSValue js_win_top(JSContext *ctx, JSValueConst this_val, int magic)
{
    JSValueConst nav = window_proxy_this_navigable(ctx, this_val);

    (void)magic;
    if (JS_IsUninitialized(nav)) return JS_EXCEPTION;
    return window_proxy_top_of(ctx, nav);
}

static JSValue js_win_opener(JSContext *ctx, JSValueConst this_val, int magic)
{
    JSValueConst nav = window_proxy_this_navigable(ctx, this_val);

    (void)magic;
    if (JS_IsUninitialized(nav)) return JS_EXCEPTION;
    return window_proxy_opener(ctx, nav);
}

/* §7.2.2.4's `opener` setter. null cuts the navigable's link to its opener and defines nothing; any other value
   is defined as an own property of the receiver, which for a missing receiver is the global. */
static JSValue js_win_set_opener(JSContext *ctx, JSValueConst this_val, JSValueConst val, int magic)
{
    JSValueConst nav = window_proxy_this_navigable(ctx, this_val);
    JSValue js;
    int r;

    (void)magic;
    if (JS_IsUninitialized(nav)) return JS_EXCEPTION;
    if (JS_IsNull(val)) {
        window_proxy_disown_opener(ctx, nav);
        return JS_UNDEFINED;
    }
    js = window_proxy_this_object(ctx, this_val);
    r = idl_replace_with_value(ctx, js, "opener", val);
    JS_FreeValue(ctx, js);
    return r < 0 ? JS_EXCEPTION : JS_UNDEFINED;
}

/* §7.2.2.1's `name` getter, from the navigable's record (window_proxy_name_value). A name that nobody stated is
   an attacker source. The one stage yields before such a read, so that the solver can take a snapshot standing
   before it (concolic_source_cut_due). */
#define WIN_NAME_GET_STAGES(X) \
    X(WIN_NAME_GET_READ, "HTML §7.2.2.1 Opening and closing windows: the name getter steps")
enum { IDL_STEP_STAGE_BASE(WIN_NAME_GET_STAGES) WIN_NAME_GET_STAGES(JS_STEP_STAGE_ENUM) };
static const char *const WIN_NAME_GET_STEPS[] = { WIN_NAME_GET_STAGES(JS_STEP_STAGE_LABEL) NULL };

/* The stage is the whole state. */
typedef struct { uint8_t unused; } WinNameGetState;

static void win_name_get_visit(JSContext *ctx, void *st, JSStepVisit *v) { (void)ctx; (void)st; (void)v; }

static int win_name_get_step(JSContext *ctx, JSStepHdr *hdr, void *st, int argc, JSValueConst *argv,
                             JSValue cb_result, JSValue *presult, JSValue **out_cb, int *out_argc)
{
    static const char *const SRCS[] = { WINDOW_NAME_SRC };
    JSValueConst nav;

    (void)st; (void)argc; (void)argv; (void)out_cb; (void)out_argc;
    JS_FreeValue(ctx, cb_result);
    DCHECK(hdr->stage == WIN_NAME_GET_READ, "the name getter resumed into a stage §7.2.2.1 does not have");
    nav = window_proxy_this_navigable(ctx, hdr->this_val);
    if (JS_IsUninitialized(nav)) return JS_STEP_ABRUPT;   /* the TypeError is pending */
    if (window_proxy_name_is_source(ctx, nav) && concolic_source_cut_due(SRCS, 1)) return JS_STEP_YIELD;
    *presult = window_proxy_name_value(ctx, nav);
    return JS_IsException(*presult) ? JS_STEP_ABRUPT : JS_STEP_DONE;
}

static const IdlStepDecl WIN_NAME_GET_DECL = { win_name_get_step, sizeof(WinNameGetState), win_name_get_visit,
                                               NULL, "HTML §7.2.2.1 the Window name getter", WIN_NAME_GET_STEPS };

/* §7.2.2.1's `name` setter, which renames the navigable. The declaration has converted the value. */
static JSValue js_win_set_name(JSContext *ctx, JSValueConst this_val, JSValueConst val, int magic)
{
    JSValueConst nav = window_proxy_this_navigable(ctx, this_val);

    (void)magic;
    if (JS_IsUninitialized(nav)) return JS_EXCEPTION;
    return window_proxy_name_assign(ctx, nav, val);
}

/* §7.2.2.5's `status`: the last string it was set to, "" for a new Window. It belongs to the Window and not to
   the navigable, so a navigation starts afresh. The record is an object the page cannot reach, so a write to it
   is in the running flow's delta. */
static JSClassID g_status_slot = JS_INVALID_CLASS_ID;

/* This realm's record (owned). */
static JSValue win_status_record(JSContext *ctx)
{
    JSValue rec = realm_value_get(ctx, g_status_slot);

    DCHECK(JS_IsObject(rec), "a realm answered for its Window's §7.2.2.5 status with no record — window_install "
                             "builds it with the realm so it is BASELINE, and a realm that reached a member "
                             "without running that install is one nothing put a Window in");
    return rec;
}

/* The getter answers for the realm it was made in. That is the receiver's own realm except for another realm's
   Window passed by hand, which is refused. */
static void win_status_assert_receiver(JSContext *ctx, JSValueConst this_val)
{
#if APICLIENT_DEV
    JSValue g = JS_GetGlobalObject(ctx);
    bool foreign = window_is(this_val) && JS_VALUE_GET_PTR(g) != JS_VALUE_GET_PTR(this_val);

    JS_FreeValue(ctx, g);
    DCHECK(!foreign, "§7.2.2.5's `status` was reached with ANOTHER realm's Window object as its receiver. The "
                     "value is the RECEIVER's Window's, and this member reads the realm the getter was minted "
                     "in — so the answer would be this document's status wearing that document's identity. "
                     "BUILD the Window -> realm edge that does not go through ctx (window_proxy_this_navigable "
                     "names the same missing edge) and read the record out of THAT realm");
#else
    (void)ctx; (void)this_val;
#endif
}

static JSValue js_win_get_status(JSContext *ctx, JSValueConst this_val, int magic)
{
    JSValue rec, v;

    (void)magic;
    win_status_assert_receiver(ctx, this_val);
    rec = win_status_record(ctx);
    v = JS_GetPropertyStr(ctx, rec, "status");
    JS_FreeValue(ctx, rec);
    DCHECK(JS_IsString(v), "§7.2.2.5's status record holds something that is not a string — it is born the "
                           "empty string and the only writer is a setter whose IDL_DOMSTRING conversion has "
                           "already run, so a non-string here is a second writer nobody declared");
    return v;
}

/* The declaration has converted the value. */
static JSValue js_win_set_status(JSContext *ctx, JSValueConst this_val, JSValueConst val, int magic)
{
    JSValue rec;

    (void)magic;
    win_status_assert_receiver(ctx, this_val);
    DCHECK(JS_IsString(val), "§7.2.2.5's status setter body was handed a value its IDL_DOMSTRING declaration "
                             "should already have converted");
    rec = win_status_record(ctx);
    JS_SetPropertyStr(ctx, rec, "status", JS_DupValue(ctx, val));
    JS_FreeValue(ctx, rec);
    return JS_UNDEFINED;
}

/* §7.2.2.2's indexed access: `window[i]` is the i-th document-tree child navigable's WindowProxy, computed from
   the tree at each read. The three methods differ: [[GetOwnProperty]] and [[Delete]] treat an unsupported index
   as an ordinary miss, and [[DefineOwnProperty]] refuses every array index. quickjs asks these only after its
   own lookup has missed. */
static JSClassID g_window_class;
/* The runtime window_init declared this component in; NULL before it and after window_free. */
static JSRuntime *g_window_rt;

/* Whether `v` is a Window: a global that window_install gave this class. */
bool window_is(JSValueConst v)
{
    DCHECK(g_window_rt != NULL,
           "§7.2.2's Window brand was asked before window_init registered the class or after window_free gave "
           "it back — with no class there is no answer, and the `g_window_class != 0 &&` that used to stand "
           "here returned `not a Window` for an undeclared browser and for a live global alike");
    return JS_GetClassID(v) == g_window_class;
}

/* The child navigable an index names (owned in `*out`), or false. */
static bool win_supported_index(JSContext *ctx, JSAtom prop, JSValue *out)
{
    uint32_t idx;
    JSValue nav;

    if (!JS_AtomIsIndex(ctx, &idx, prop) || idx > (uint32_t)INT32_MAX) return false;
    nav = iframe_child_navigable(ctx, (int)idx);
    if (JS_IsUndefined(nav)) return false;
    *out = nav;
    return true;
}

static int win_get_own(JSContext *ctx, JSPropertyDescriptor *desc, JSValueConst obj, JSAtom prop)
{
    JSValue v;
    (void)obj;
    if (!win_supported_index(ctx, prop, &v)) return 0;
    if (!desc) { JS_FreeValue(ctx, v); return 1; }
    /* §7.2.3.5's descriptor. */
    desc->flags = JS_PROP_ENUMERABLE | JS_PROP_CONFIGURABLE;
    desc->getter = JS_UNDEFINED;
    desc->setter = JS_UNDEFINED;
    desc->value = v;
    return 1;
}

static int win_define_own(JSContext *ctx, JSValueConst obj, JSAtom prop, JSValueConst val,
                          JSValueConst getter, JSValueConst setter, int flags)
{
    uint32_t idx;

    if (JS_AtomIsIndex(ctx, &idx, prop)) {
        /* [[DefineOwnProperty]] answers false. The caller decides whether that throws, and for a strict
           assignment only quickjs knows, so it makes the refusal. */
        return JS_RefuseOrThrowTypeError(ctx, flags,
                                         "cannot define an indexed property on the window object");
    }
    /* Everything else is ordinary, and the hook replaces the ordinary path, so this enters it with the hook off. */
    return JS_DefineProperty(ctx, obj, prop, val, getter, setter, flags | JS_PROP_NO_EXOTIC);
}

static int win_delete(JSContext *ctx, JSValueConst obj, JSAtom prop)
{
    JSValue v;
    (void)obj;
    /* Not an index, so there is nothing to delete. */
    if (!win_supported_index(ctx, prop, &v)) return 1;
    JS_FreeValue(ctx, v);
    return 0;
}

static int win_own_names(JSContext *ctx, JSPropertyEnum **ptab, uint32_t *plen, JSValueConst obj)
{
    int n = iframe_child_navigable_count(ctx), i;
    JSPropertyEnum *tab;

    (void)obj;
    /* §7.2.3.10 lists the supported indexes first; quickjs adds the ordinary keys. */
    tab = n ? js_malloc(ctx, sizeof(*tab) * (size_t)n) : NULL;
    if (n && !tab) return -1;
    for (i = 0; i < n; i++) {
        tab[i].is_enumerable = true;
        tab[i].atom = JS_NewAtomUInt32(ctx, (uint32_t)i);
    }
    *ptab = tab;
    *plen = (uint32_t)n;
    return 0;
}

/* No [[PreventExtensions]]: a Window is [Global], so it is no legacy platform object (Web IDL §2.12), and is
   extensible as any object is. The refusal a page sees at `Object.freeze(window)` is its WindowProxy's
   (§7.2.3.4, core/frame/window_proxy.c). */
/* Whether a supported index lies in the domain of the unknown string `key` (JSClassExoticMethods.key_domain). */
static int win_key_domain(JSContext *ctx, JSValueConst obj, JSValueConst key, JSValueConst *pstand)
{
    char ibuf[16];

    (void)obj; (void)pstand;
    for (int i = 0, n = iframe_child_navigable_count(ctx); i < n; i++)
        if (concolic_key_domain_holds(ctx, key, ibuf, (size_t)snprintf(ibuf, sizeof ibuf, "%d", i))) return 1;
    return 0;
}

static const JSClassExoticMethods WINDOW_EXOTIC = {
    .get_own_property = win_get_own,
    .key_domain = win_key_domain,
    .get_own_property_names = win_own_names,
    .delete_property = win_delete,
    .define_own_property = win_define_own,
    /* It reads the tree and the iframes' navigables, and runs none of the page's code. */
    .get_own_property_no_user_code = true,
};

static const JSClassDef WINDOW_CLASS = { "Window", NULL, NULL, NULL, &WINDOW_EXOTIC };

/* §7.2.2.3's named access lives on the WindowProperties object, so that a page's own `window.foo` shadows a
   named property. The chain is window, Window.prototype, WindowProperties, EventTarget.prototype.

   A name is answered by the first of these: a child navigable with that target name; the one element with that
   id or name; an HTMLCollection of them where there are more. collections.c decides which elements are named.

   Named residual. Not covered: the origin of a named child. The spec leaves out a child navigable whose
   document is of another origin; here its WindowProxy is answered. Chrome was not measured. Next diff builds:
   that reading of Chrome, then the check in win_named_navigable. Absence shows as: `window.spices` answering a
   frame at another origin. */

typedef struct { const char *name; JSValue hit; } NamedChild;

static bool win_named_child_visit(JSContext *ctx, JSValueConst nav, void *ud)
{
    NamedChild *c = ud;

    if (strcmp(window_proxy_name(nav), c->name)) return false;
    c->hit = JS_DupValue(ctx, nav);
    return true;
}

/* The first child navigable whose target name is `name` (owned), or JS_UNDEFINED. */
static JSValue win_named_navigable(JSContext *ctx, const char *name)
{
    NamedChild c = { name, JS_UNDEFINED };

    iframe_each_child_navigable(ctx, win_named_child_visit, &c);
    return c.hit;
}

/* The value for `count` named elements, counted to two, with `first` the first of them (owned). */
static JSValue win_named_value_of(JSContext *ctx, const char *name, lxb_dom_node_t *first, int count)
{
    JSValue v;

    DCHECK(count > 0 && first != NULL, "§7.2.2.3's value was asked of a name no element carries");
    if (count > 1) {
        JSValue doc = node_wrap(ctx, document_root_node(ctx));

        v = collections_named(ctx, doc, name);
        JS_FreeValue(ctx, doc);
        CHECK(!JS_IsException(v), "window: the named elements could not be collected");
        return v;
    }
    return node_wrap(ctx, first);
}

/* The node of this realm's Document, whose name index lists the candidates. */
static lxb_dom_node_t *win_document_node(JSContext *ctx)
{
    lxb_dom_document_t *doc = document_associated(ctx);

    DCHECK(doc != NULL, "§7.2.2.3's lookup ran in a realm with no associated Document");
    return lxb_dom_interface_node(doc);
}

/* Whether `prop` surely names nothing, without a walk: no child navigable has the name, the document's name
   index does not hold it, and no connected region of unknown markup could. */
static bool win_named_absent(JSContext *ctx, JSAtom prop)
{
    lxb_dom_document_t *doc = document_associated(ctx);
    size_t n;
    const char *name = JS_AtomToCStringLen(ctx, &n, prop);
    JSValue nav;
    bool absent;

    CHECK(name != NULL, "window: OOM reading a property name");
    nav = win_named_navigable(ctx, name);
    /* The index is of the whole Document, so it holds every name the step could find. */
    absent = JS_IsUndefined(nav) &&
             (doc == NULL || !document_name_index_holds(lxb_dom_interface_node(doc), name, n));
    JS_FreeValue(ctx, nav);
    JS_FreeCString(ctx, name);
    for (int r = 0; absent && r < unknown_markup_count(ctx); r++) {
        lxb_dom_node_t *rn;
        JSValue m = unknown_markup_at(ctx, r, &rn);

        JS_FreeValue(ctx, m);
        if (node_is_connected(rn)) absent = false;
    }
    return absent;
}

static JSContext *win_props_realm(JSContext *ctx, JSValueConst obj);

/* [[GetOwnProperty]] from C. The lookup rests per element, so a C caller asking for a name that may exist must
   use the keyed entry instead. */
static int win_named_get_own(JSContext *ctx, JSPropertyDescriptor *desc, JSValueConst obj, JSAtom prop)
{
    JSValue pv = JS_AtomToValue(ctx, prop);
    bool sym = JS_IsSymbol(pv);

    (void)desc;
    JS_FreeValue(ctx, pv);
    if (sym || win_named_absent(win_props_realm(ctx, obj), prop)) return 0;
    DFAIL("a C activation asked WindowProperties' named [[GetOwnProperty]]: §7.2.2.3's lookup rests per element "
          "as win_named_step, so route this caller's read or write through the keyed entry "
          "(get_own_property_step), never a C walk");
    return 0;
}

/* Named access as a step machine: every keyed request for a String key that may be a name comes here
   (get_own_property_step). It walks the tree with rests (core/dom/named_walk.h), and forks over each region of
   unknown markup (core/dom/unknown_markup.h), which may hold such an element or not. */
#define WIN_NAMED_PREDICATE "HTML §7.2.2.3 Named access on the Window object (this markup's parse names"
#define WIN_NAMED_ALGORITHM "HTML §7.2.2.3 Named access on the Window object over a region of unknown markup"
#define WN_STAGES(X) X(WN_LOOKUP, WIN_NAMED_ALGORITHM)
enum { IDL_STEP_STAGE_BASE(WN_STAGES) WN_STAGES(JS_STEP_STAGE_ENUM) };
static const char *const WN_STEPS[] = { WN_STAGES(JS_STEP_STAGE_LABEL) NULL };
static int g_id_named_step = -1;

/* The phases: the tree outside every region, each region walked and then asked about, and the walk for the value. */
enum { WN_START, WN_OUTSIDE, WN_REGION, WN_ASK, WN_VALUE };

/* `next` is the region being asked about and `real` what its walk found, so a resumed or forked machine asks
   the same again. */
typedef struct {
    IdlNameChainSuppliedKey key;
    NamedWalk walk;
    int next, real;
    uint8_t phase;
} WinNamedState;

static void win_named_visit(JSContext *ctx, void *st, JSStepVisit *v)
{
    idl_name_chain_supplied_visit(ctx, &((WinNamedState *)st)->key, v);
}

static bool win_node_within(const lxb_dom_node_t *n, const lxb_dom_node_t *region)
{
    for (; n; n = n->parent)
        if (n == region) return true;
    return false;
}

static bool win_named_is(JSContext *ctx, lxb_dom_element_t *el, const char *name, size_t n, const void *ud)
{
    (void)ctx; (void)ud;
    return collections_window_named_is(el, name, n);
}

/* A named element outside every connected region of unknown markup. */
static bool win_named_outside_is(JSContext *ctx, lxb_dom_element_t *el, const char *name, size_t n,
                                 const void *ud)
{
    int nreg = unknown_markup_count(ctx);

    (void)ud;
    if (!collections_window_named_is(el, name, n)) return false;
    for (int r = 0; r < nreg; r++) {
        lxb_dom_node_t *rn;
        JSValue m = unknown_markup_at(ctx, r, &rn);
        bool within;

        JS_FreeValue(ctx, m);
        within = node_is_connected(rn) && win_node_within(lxb_dom_interface_node(el), rn);
        if (within) return false;
    }
    return true;
}

/* f(obj, key, receiver, op). `op` is 0 for [[Get]] and 2 for [[GetOwnProperty]], which answer the value, and 1
   for [[HasProperty]]. Each region of unknown markup is asked whether it names `key`. On yes the answer is the
   example's element where its parse has one, else an unknown derived from the markup and the key. */
static int win_named_step(JSContext *ctx, JSStepHdr *hdr, void *st, int argc, JSValueConst *argv,
                          JSValue cb_result, JSValue *presult, JSValue **out_cb, int *out_argc)
{
    WinNamedState *s = st;
    lxb_dom_node_t *root;
    const char *name;
    size_t n;
    int op, rc;
    JSValue v = JS_UNDEFINED;

    (void)out_cb; (void)out_argc;
    JS_FreeValue(ctx, cb_result);
    *presult = JS_UNDEFINED;
    DCHECK(hdr->stage == WN_LOOKUP && argc == 4 && JS_IsString(argv[1]) && JS_VALUE_GET_TAG(argv[3]) == JS_TAG_INT,
           "the named-access step was called with a shape the keyed entry does not issue (obj, key, receiver, op)");
    op = JS_VALUE_GET_INT(argv[3]);
    DCHECK(op == 0 || op == 1 || op == 2,
           "the named-access step was asked neither [[Get]], [[HasProperty]] nor [[GetOwnProperty]]");
    name = JS_ToCStringLen(ctx, &n, argv[1]);
    if (!name) return JS_STEP_ABRUPT;
    root = document_root_node(ctx);
    if (!*name) goto miss;
    if (s->phase == WN_START) {
        if (!JS_IsUndefined(v = win_named_navigable(ctx, name))) goto answer;
        s->phase = root ? WN_OUTSIDE : WN_REGION;
    }
    if (s->phase == WN_OUTSIDE) {
        if (named_walk_next_indexed(ctx, &s->walk, win_document_node(ctx), root, win_named_outside_is, name, n,
                                    NULL))
            goto rest;
        if (s->walk.count) {
            s->phase = WN_VALUE;
            if (unknown_markup_count(ctx) == 0) goto value;
            memset(&s->walk, 0, sizeof s->walk);
        } else {
            s->phase = WN_REGION;
            memset(&s->walk, 0, sizeof s->walk);
        }
    }
    while (s->phase == WN_REGION || s->phase == WN_ASK) {
        lxb_dom_node_t *region;
        JSValue markup;
        bool yes = false;

        if (s->next >= unknown_markup_count(ctx)) goto miss;
        markup = unknown_markup_at(ctx, s->next, &region);
        if (!node_is_connected(region)) { JS_FreeValue(ctx, markup); s->next++; continue; }
        if (s->phase == WN_REGION) {
            if (!concolic_example_present(markup)) {
                s->real = JS_OUTCOME_REAL_UNSTATED;
            } else if (named_walk_next_indexed(ctx, &s->walk, win_document_node(ctx), region, win_named_is, name,
                                               n, NULL)) {
                JS_FreeValue(ctx, markup);
                goto rest;
            } else {
                s->real = s->walk.count > 0 ? 1 : 0;
                memset(&s->walk, 0, sizeof s->walk);
            }
            s->phase = WN_ASK;
        }
        rc = idl_name_chain_ask_supplied(ctx, hdr, &s->key, markup, WIN_NAMED_PREDICATE, name,
                                         strlen(name), s->real, WIN_NAMED_ALGORITHM, &yes);
        if (rc) { JS_FreeValue(ctx, markup); JS_FreeCString(ctx, name); return rc; }
        if (!yes) { JS_FreeValue(ctx, markup); s->next++; s->phase = WN_REGION; continue; }
        if (s->real == 1) {
            JS_FreeValue(ctx, markup);
            s->phase = WN_VALUE;
            break;
        }
        v = concolic_new_named_access(ctx, markup, argv[1], name);
        JS_FreeValue(ctx, markup);
        goto answer;
    }
    DCHECK(s->phase == WN_VALUE && root != NULL, "§7.2.2.3's lookup left its phases with no name found");
    if (named_walk_next_indexed(ctx, &s->walk, win_document_node(ctx), root, win_named_is, name, n, NULL)) goto rest;
value:
    v = win_named_value_of(ctx, name, s->walk.first, s->walk.count);
    goto answer;

rest:
    JS_FreeCString(ctx, name);
    return JS_STEP_YIELD;

miss:
    JS_FreeCString(ctx, name);
    *presult = op == 1 ? JS_FALSE : JS_UNDEFINED;
    return JS_STEP_DONE;

answer:
    JS_FreeCString(ctx, name);
    DCHECK(!JS_IsUndefined(v), "§7.2.2.3's named access found the name and answered no value");
    if (op == 1) { JS_FreeValue(ctx, v); v = JS_TRUE; }
    *presult = v;
    return JS_STEP_DONE;
}

/* An attribute's value for markup composed here, with `&` and `"` as character references (owned). */
static char *win_attr_escape(const char *s, size_t n)
{
    size_t o = 0, i;
    char *out = lexbor_malloc(n * 6 + 1);

    CHECK(out != NULL, "window: OOM escaping an attribute value");
    for (i = 0; i < n; i++) {
        if (s[i] == '&') { memcpy(out + o, "&amp;", 5); o += 5; }
        else if (s[i] == '"') { memcpy(out + o, "&quot;", 6); o += 6; }
        else out[o++] = s[i];
    }
    out[o] = 0;
    return out;
}

/* The markup that makes the access path `path` reach a value whose string is `href` (owned), or NULL: the
   inverse of the steps the path took (concolic_set_markup_composer).

   - the name N: one element with that id answers as itself, and two as an HTMLCollection
   - a member M of that collection: the element whose name is M
   - the string of the element: an `a`, whose stringifier is its `href`

   Named residual. Not covered: a member read off the element the collection answered, or one of the
   collection's own (length, item, namedItem). Next diff builds: each further step's getter inverse. Absence
   shows as: a parked search whose root is a named-access row with such a path. */
static char *win_named_markup(const char *path, const char *href)
{
    const char *dot = strchr(path, '.');
    size_t nn = dot ? (size_t)(dot - path) : strlen(path);
    char *n, *h, *m = NULL, *out;
    size_t need;

    if (nn == 0 || (dot && (!dot[1] || strchr(dot + 1, '.')))) return NULL;
    if (dot && (!strcmp(dot + 1, "length") || !strcmp(dot + 1, "item") || !strcmp(dot + 1, "namedItem")))
        return NULL;
    n = win_attr_escape(path, nn);
    h = win_attr_escape(href, strlen(href));
    if (dot) m = win_attr_escape(dot + 1, strlen(dot + 1));
    need = 2 * strlen(n) + strlen(h) + (m ? strlen(m) : 0) + 64;
    out = lexbor_malloc(need);
    CHECK(out != NULL, "window: OOM composing named-access markup");
    if (m) snprintf(out, need, "<a id=\"%s\"></a><a id=\"%s\" name=\"%s\" href=\"%s\"></a>", n, n, m, h);
    else   snprintf(out, need, "<a id=\"%s\" href=\"%s\"></a>", n, h);
    free(n); free(h); free(m);
    return out;
}

static const IdlStepDecl WN_DECL = {
    win_named_step, sizeof(WinNamedState), win_named_visit, NULL, WIN_NAMED_ALGORITHM, WN_STEPS
};

/* Whether a supported name lies in an unknown key's domain, as a step machine. A connected region of unknown
   markup may name anything, so it answers true. */
#define WND_ALGORITHM "HTML §7.2.2.3 Named access on the Window object: supported property names in an unknown key's domain"
#define WND_STAGES(X) X(WND_WALK, WND_ALGORITHM)
enum { IDL_STEP_STAGE_BASE(WND_STAGES) WND_STAGES(JS_STEP_STAGE_ENUM) };
static const char *const WND_STEPS[] = { WND_STAGES(JS_STEP_STAGE_LABEL) NULL };
static int g_id_named_domain_step = -1;

/* `asked` says that the navigables and regions were asked. */
typedef struct {
    NamedWalk walk;
    uint8_t asked;
} WinDomainState;

static void win_domain_visit(JSContext *ctx, void *st, JSStepVisit *v)
{
    (void)ctx; (void)st; (void)v;
}

typedef struct { JSValueConst key; bool in; } KeyDomainChild;

/* Whether the child's target name lies in the key's domain. */
static bool win_key_domain_visit(JSContext *ctx, JSValueConst nav, void *ud)
{
    KeyDomainChild *c = ud;
    const char *nm = window_proxy_name(nav);

    return c->in = concolic_key_domain_holds(ctx, c->key, nm, strlen(nm));
}

/* f(obj, key, undefined, 3), for JSClassExoticMethods.key_domain_step. */
static int win_named_domain_step(JSContext *ctx, JSStepHdr *hdr, void *st, int argc, JSValueConst *argv,
                                 JSValue cb_result, JSValue *presult, JSValue **out_cb, int *out_argc)
{
    WinDomainState *s = st;
    lxb_dom_node_t *root;

    (void)out_cb; (void)out_argc;
    JS_FreeValue(ctx, cb_result);
    *presult = JS_UNDEFINED;
    DCHECK(hdr->stage == WND_WALK && argc == 4 && concolic_key_domain_stated(ctx, argv[1]) &&
               JS_VALUE_GET_TAG(argv[3]) == JS_TAG_INT && JS_VALUE_GET_INT(argv[3]) == 3,
           "the named-name domain step was called with a shape the keyed entry does not issue");
    if (!s->asked) {
        s->asked = 1;
        KeyDomainChild c = { argv[1], false };

        iframe_each_child_navigable(ctx, win_key_domain_visit, &c);
        if (c.in) { *presult = JS_TRUE; return JS_STEP_DONE; }
        for (int r = 0, nreg = unknown_markup_count(ctx); r < nreg; r++) {
            lxb_dom_node_t *rn;
            JSValue m = unknown_markup_at(ctx, r, &rn);
            bool connected = node_is_connected(rn);

            JS_FreeValue(ctx, m);
            if (connected) { *presult = JS_TRUE; return JS_STEP_DONE; }
        }
    }
    root = document_root_node(ctx);
    if (root && named_walk_next_domain_indexed(ctx, &s->walk, win_document_node(ctx), root, win_named_is, NULL,
                                               argv[1]))
        return JS_STEP_YIELD;
    *presult = JS_NewBool(ctx, s->walk.count > 0);
    return JS_STEP_DONE;
}

static const IdlStepDecl WND_DECL = {
    win_named_domain_step, sizeof(WinDomainState), win_domain_visit, NULL, WND_ALGORITHM, WND_STEPS
};

/* JSClassExoticMethods.key_domain_step (owned). */
static JSValue win_named_key_domain_step(JSContext *ctx, JSValueConst obj)
{
    DCHECK(g_id_named_domain_step >= 0, "named access's domain step was asked before window_init declared it");
    return idl_step_function(win_props_realm(ctx, obj), "WindowProperties supported names in a key domain",
                             g_id_named_domain_step);
}

/* JSClassExoticMethods.get_own_property_step: the step function, or JS_UNDEFINED for a Symbol and for a key
   that surely names nothing (owned). */
static JSValue win_named_get_own_step(JSContext *ctx, JSValueConst obj, JSAtom prop)
{
    JSContext *wctx = win_props_realm(ctx, obj);
    JSValue pv;
    bool name;

    pv = JS_AtomToValue(ctx, prop);
    name = JS_IsString(pv);
    JS_FreeValue(ctx, pv);
    if (!name || win_named_absent(wctx, prop)) return JS_UNDEFINED;
    DCHECK(g_id_named_step >= 0, "named access asked for its step before window_init declared it");
    return idl_step_function(wctx, "WindowProperties named access", g_id_named_step);
}

/* Web IDL §3.7.4.5: a named properties object answers false.

   Named residual. Not covered: three of the five methods Web IDL §3.7.4 overrides on this object:
   [[DefineOwnProperty]] and [[Delete]], which answer false, and [[SetPrototypeOf]]. Next diff builds: the first
   two as hooks here, and the immutable prototype that core/workers/worker_global_scope.c names. Absence shows
   as: a property that a page defined on `Object.getPrototypeOf(Window.prototype)`. */
static int win_named_prevent_extensions(JSContext *ctx, JSValueConst obj)
{
    (void)ctx; (void)obj;
    return 0;
}

/* JSClassExoticMethods.get_own_property_step_flags: Web IDL §3.7.4 [[GetOwnProperty]], with
   [LegacyUnenumerableNamedProperties]. */
static int win_named_step_flags(JSContext *ctx, JSValueConst obj, JSAtom prop)
{
    (void)ctx; (void)obj; (void)prop;
    return JS_PROP_WRITABLE | JS_PROP_CONFIGURABLE;
}

static const JSClassExoticMethods WINDOW_PROPS_EXOTIC = {
    .get_own_property = win_named_get_own,
    .get_own_property_step = win_named_get_own_step,
    .get_own_property_step_flags = win_named_step_flags,
    .key_domain_step = win_named_key_domain_step,
    .prevent_extensions = win_named_prevent_extensions,
    /* It walks the tree and reads attributes, and runs none of the page's code. */
    .get_own_property_no_user_code = true,
};
static const JSClassDef WINDOW_PROPS_CLASS = { "WindowProperties", NULL, NULL, NULL, &WINDOW_PROPS_EXOTIC };
static JSClassID g_window_props_class;

/* The realm whose WindowProperties object `obj` is. A hook runs with the asking realm's context, which is not
   the object's when a parent reads a frame's Window. */
static JSContext *win_props_realm(JSContext *ctx, JSValueConst obj)
{
    JSContext *r = NULL;

    for (;;) {
        JSContext *at = r ? r : ctx;
        JSValue p = JS_GetClassProto(at, g_window_props_class);
        bool same = JS_VALUE_GET_PTR(p) == JS_VALUE_GET_PTR(obj);

        JS_FreeValue(at, p);
        if (same) return at;
        r = JS_NextRealm(JS_GetRuntime(ctx), r);
        CHECK(r != NULL, "a WindowProperties object is the prototype slot of no realm of this runtime — the class "
                         "has one instance per realm, made by window_install");
    }
}

/* Touch Events Level 2: the mixin is not implemented where legacy touch event APIs are not exposed.
   html_element.c has the same list, since idl_members_excluded resolves its names per file. */
static const char *const TOUCH_EXCLUDED[] = { "ontouchstart", "ontouchend", "ontouchmove", "ontouchcancel" };

/* Declared once per agent. -1, since 0 is a valid entry of the member pool. */
static int g_id_close = -1, g_id_stop = -1;
static int g_id_opener_set = -1;
static int g_id_name_set = -1;
static int g_id_name_get = -1;
static int g_id_status_set = -1;

void window_init(JSContext *ctx)
{
    DCHECK(g_window_class == 0, "window_init ran twice — a class is registered once per agent, and a second "
                                "registration would give one interface two ids that compare unequal");
    g_window_rt = JS_GetRuntime(ctx);
    JS_NewClassID(JS_GetRuntime(ctx), &g_window_class);
    CHECK(JS_NewClass(JS_GetRuntime(ctx), g_window_class, &WINDOW_CLASS) == 0,
          "the Window class could not be registered");
    JS_NewClassID(JS_GetRuntime(ctx), &g_window_props_class);
    CHECK(JS_NewClass(JS_GetRuntime(ctx), g_window_props_class, &WINDOW_PROPS_CLASS) == 0,
          "the WindowProperties class could not be registered");
    /* Declared here and installed per realm: a declaration makes a pool entry, and a member has one. */
    bar_prop_init(ctx);   /* §7.2.2.5's BarProp class */
    DCHECK(g_status_slot == JS_INVALID_CLASS_ID, "window_init ran twice — §7.2.2.5's status slot is declared once per agent, and "
                              "a second declaration would leave every realm built under the first one reading "
                              "a slot nothing sets");
    g_status_slot = realm_value_declare(ctx, "HTML §7.2.2.5 the Window's status");
    g_id_opener_set = idl_setter_id(ctx, IDL_ANY, false, js_win_set_opener, 0);
    g_id_name_set = idl_setter_id(ctx, IDL_DOMSTRING, false, js_win_set_name, 0);
    g_id_name_get = idl_getter_id_step(ctx, &WIN_NAME_GET_DECL, 0);
    g_id_status_set = idl_setter_id(ctx, IDL_DOMSTRING, false, js_win_set_status, 0);
    {
        static const IdlArgType NAMED_ARGS[4] = { IDL_ANY, IDL_ANY, IDL_ANY, IDL_ANY };
        g_id_named_step = idl_method_id_step(ctx, NAMED_ARGS, 4, NULL, 0, &WN_DECL, 0);
        g_id_named_domain_step = idl_method_id_step(ctx, NAMED_ARGS, 4, NULL, 0, &WND_DECL, 0);
    }
    concolic_set_markup_composer("window", win_named_markup);
    /* One machine for the Window's and the WindowProxy's `close` (core/frame/document_lifecycle.h). */
    g_id_close = idl_method_id_step(ctx, NULL, 0, NULL, 0, &DOCUMENT_LIFECYCLE_CLOSE_DECL, 0);
    g_id_stop  = idl_method_id(ctx, NULL, 0, js_win_stop, 0);
    /* reportError is a step machine of its own and no pool member; it too is registered once per agent. */
    DCHECK(g_report_error_stepid < 0,
           "window_init ran twice — §8.1.4.6's reportError machine is registered once per AGENT, and a second "
           "registration would leave every realm built under the first one naming an index into a table entry "
           "this agent did not write");
    g_report_error_stepid = JS_RegisterStepDef(JS_GetRuntime(ctx), &js_win_report_error_def);
    CHECK(g_report_error_stepid >= 0,
          "HTML §8.1.4.6 Runtime script errors' reportError machine could not be registered with this runtime");
    /* The slots window_free gives back (core/agent_state.h). BarProp declares under this name too, since
       window_free reaches it. */
    agent_state_ptr("window", &g_window_rt,
                    "the runtime §7.2.2's two classes and five member declarations were registered in");
    agent_state_class("window", &g_window_class,
                      "HTML §7.2.2 The Window object's per-realm prototype slot and the brand the global "
                      "carries");
    agent_state_class("window", &g_window_props_class,
                      "HTML §7.2.2.3 Named access on the Window object's WindowProperties per-realm prototype "
                      "slot and brand");
    agent_state_realm_slot("window", &g_status_slot,
                           "the per-realm slot HTML §7.2.2.5 Historical browser interface element APIs' `status` "
                           "record lives in");
    agent_state_id("window", &g_id_opener_set,
                   "HTML §7.2.2.4 Accessing related windows' `opener` setter declaration");
    agent_state_id("window", &g_id_name_set,
                   "HTML §7.2.2.1 Opening and closing windows' `name` setter declaration");
    agent_state_id("window", &g_id_name_get,
                   "HTML §7.2.2.1 Opening and closing windows' `name` getter declaration");
    agent_state_id("window", &g_id_named_step,
                   "HTML §7.2.2.3 Named access on the Window object's step over regions of unknown markup");
    agent_state_id("window", &g_id_named_domain_step,
                   "HTML §7.2.2.3 Named access on the Window object's supported-names-in-a-key-domain step");
    agent_state_id("window", &g_id_status_set,
                   "HTML §7.2.2.5 Historical browser interface element APIs' `status` setter declaration");
    agent_state_id("window", &g_id_close,
                   "HTML §7.2.2.1 Opening and closing windows' `close` declaration");
    agent_state_id("window", &g_id_stop,
                   "HTML §7.2.2.1 Opening and closing windows' `stop` declaration");
    agent_state_id("window", &g_report_error_stepid,
                   "HTML §8.1.4.6 Runtime script errors' `reportError` machine, as a step definition "
                   "registered with this runtime");
}

void window_install(JSContext *ctx, JSValueConst global, const char *origin)
{
    JSValue g = (JSValue)global, gp, props, etp;

    DCHECK(JS_IsObject(global), "window_install was given something that is not the global object");
    DCHECK(g_window_class != 0, "window_install ran before window_init registered the Window class");

    /* The context made the global before any class of ours existed. The class has no finalizer or mark, so it
       can be given to an object that exists. */
    CHECK(JS_SetGlobalClass(ctx, g_window_class) == 0,
          "the global object would not take the Window class — §7.2.2.2's indexed access has nowhere to live");

    /* The prototype chain, for this realm. */
    etp = event_target_proto(ctx);   /* this realm's */
    props = JS_NewObjectProtoClass(ctx, etp, g_window_props_class);
    JS_FreeValue(ctx, etp);
    CHECK(!JS_IsException(props), "the WindowProperties object could not be allocated");
    idl_interface_tag(ctx, props, "WindowProperties");
    gp = JS_NewObjectProto(ctx, props);
    CHECK(!JS_IsException(gp), "Window.prototype could not be allocated");
    idl_interface_tag(ctx, gp, "Window");
    JS_SetClassProto(ctx, g_window_props_class, props);   /* the realm owns them from here */
    JS_SetClassProto(ctx, g_window_class, JS_DupValue(ctx, gp));
    JS_SetPrototype(ctx, g, gp);
    /* ECMAScript's own "global" tag would hide the one on Window.prototype: a window's string is "[object Window]". */
    JS_DeleteProperty(ctx, g, JS_WellKnownSymbolAtom(JS_WKS_TO_STRING_TAG), 0);
    /* EventTarget's operations stay on its prototype: EventTarget is not [Global], so they are no members of
       the global itself (Web IDL §3.7.7). */
    idl_define_global_property_reference(ctx, g, "Window", idl_interface_object(ctx, "Window", gp));

    /* Window is [Global], so its members are own properties of the global and not of its prototype (Web IDL
       §3.7.3). */
    idl_install_accessor_unforgeable(ctx, g, "window", js_win_global_this, 0, -1);
    idl_install_replaceable(ctx, g, "self", js_win_global_this, 0);
    /* Installed as the others are, so that the getter gets the receiver check and §3.5's security check from
       idl_args.c. */
    idl_install_accessor_unforgeable(ctx, g, "top", js_win_top, 0, -1);
    idl_install_replaceable(ctx, g, "frames", js_win_global_this, 0);
    idl_install_replaceable(ctx, g, "parent", js_win_parent, 0);   /* [Replaceable] readonly */
    /* Not [Replaceable]: it has setter steps of its own. */
    idl_install_accessor(ctx, g, "opener", js_win_opener, 0, g_id_opener_set);
    bar_prop_install(ctx, g);
    /* Made with the realm, so that it is in the baseline every flow starts from. */
    {
        JSValue rec = JS_NewObjectProto(ctx, JS_NULL);
        CHECK(!JS_IsException(rec), "this realm's §7.2.2.5 status record could not be allocated");
        JS_SetPropertyStr(ctx, rec, "status", JS_NewString(ctx, ""));
        realm_value_set(ctx, g_status_slot, rec);
    }
    idl_install_accessor(ctx, g, "status", js_win_get_status, 0, g_id_status_set);

    idl_install_accessor(ctx, g, "frameElement", js_win_frame_element, 0, -1);

    idl_install_accessor(ctx, g, "closed", js_win_closed, 0, -1);
    idl_install_replaceable(ctx, g, "length", js_win_length, 0);
    idl_install_method(ctx, g, "close", g_id_close);
    /* Installed by the component that owns §6.6.4's steps, which puts both on the WindowProxy too. */
    focus_install_window_members(ctx, g);
    selection_install_window_members(ctx, g);
    idl_install_method(ctx, g, "stop", g_id_stop);

    /* §8.2's `origin`: what the realm was installed with, "null" for a sandboxed document. Its address may have
       another. */
    DCHECK(origin != NULL && *origin, "window_install was given no origin for the realm it installs");
    idl_install_replaceable_value(ctx, g, "origin", JS_NewString(ctx, origin));

    idl_install_accessor(ctx, g, "isSecureContext", js_win_is_secure_context, 0, -1);
    /* idl_global_member_target gives the object the member belongs on in this kind of realm. The length is 1:
       reportError has one required argument. */
    {
        JSValue rx_target = idl_global_member_target(ctx, global, "reportError");

        idl_install_step_method(ctx, rx_target, "reportError", 1, g_report_error_stepid);
        JS_FreeValue(ctx, rx_target);
    }
    /* `originAgentCluster` and `crossOriginIsolated`. */
    agent_cluster_install(ctx, g);

    idl_install_accessor_step(ctx, g, "name", g_id_name_get, g_id_name_set);
    /* The event handlers of GlobalEventHandlers and WindowEventHandlers, which Window includes. */
    event_target_install_handlers(ctx, g, EH_GLOBAL | EH_WINDOW);
    idl_members_excluded(ctx, g, "Window", TOUCH_EXCLUDED,
                         (int)(sizeof(TOUCH_EXCLUDED) / sizeof(TOUCH_EXCLUDED[0])),
                         "Touch Events Level 2, `Extensions to the GlobalEventHandlers mixin`: \"For user "
                         "agents where expose legacy touch event APIs is false, this mixin must not be "
                         "implemented.\" This agent's `expose legacy touch event APIs` is false — TouchEvent, "
                         "Touch and TouchList are absent, so a touch handler would have nothing to be handed");
    JS_FreeValue(ctx, gp);   /* the realm's slot and the chain hold it now */
}

/* Gives back what window_init declared: the class ids, the slot and the pool entries are registrations in `rt`. */
void window_free(JSRuntime *rt)
{
    /* An assert and no test: core/platform.c's release column runs only where the declare column ran. */
    DCHECK(g_window_rt != NULL,
           "§7.2.2's Window was released in an agent that never declared it — window_init is a row on "
           "core/platform.c's declare column, so reaching here without it is a teardown of a browser that was "
           "never brought up");
    DCHECK(g_window_rt == rt,
           "§7.2.2's Window was released against a RUNTIME other than the one it was declared in — its two "
           "classes, its realm-value slot and its pool entries are registrations in that runtime, and "
           "zeroing them against another leaves every one of them standing in the runtime that issued them");
    g_window_class = 0;
    g_window_props_class = 0;
    g_status_slot = JS_INVALID_CLASS_ID;
    g_id_opener_set = g_id_name_set = g_id_name_get = g_id_status_set = g_id_named_step = g_id_named_domain_step = -1;
    concolic_undeclare_sources("window");   /* the rows the composer declared */
    concolic_set_markup_composer(NULL, NULL);
    g_id_close = g_id_stop = -1;
    g_report_error_stepid = -1;
    /* BarProp has no row of its own. */
    bar_prop_free(rt);
    g_window_rt = NULL;
}
