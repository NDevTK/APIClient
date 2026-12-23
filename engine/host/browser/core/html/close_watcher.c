/* HTML §6.10.2 "Close watcher infrastructure": the close watcher manager and the section's algorithms. See
   close_watcher.h.

   Two fields keep a page from holding the user back with watchers. The allowed number of groups rises only with
   a user activation, and a watcher established beyond it joins the last group, which one close request closes
   whole. The boolean next user interaction allows a new group keeps activations from adding up: two in a row,
   with no watcher established between them, raise the allowance once. Neither field follows from the other. */
#include <stdbool.h>
#include <stdint.h>

#include "check.h"
#include "quickjs.h"
#include "quickjs-step.h"
#include "core/agent_state.h"
#include "core/realm.h"
#include "core/dom/document.h"
#include "core/events/event.h"
#include "core/events/event_target.h"
#include "core/html/close_watcher.h"
#include "core/html/html_dialog.h"
#include "core/html/close_watcher_interface.h"
#include "core/html/popover.h"
#include "core/html/user_activation.h"

/* The manager's three items. */
#define CW_GROUPS   "groups"
#define CW_ALLOWED  "allowedNumberOfGroups"
#define CW_NEXT     "nextUserInteractionAllowsANewGroup"

/* A close watcher's items. The kind and the subject stand for its three algorithms; see the header. The boolean
   lets a page's `cancel` listener call requestClose() without recursing. */
#define CW_WINDOW   "window"
#define CW_KIND     "kind"
#define CW_SUBJECT  "subject"
#define CW_RUNNING  "isRunningCancelAction"

static JSClassID g_slot = JS_INVALID_CLASS_ID;

/* This realm's manager. Owned. */
static JSValue cw_manager(JSContext *ctx)
{
    JSValue m = realm_value_get(ctx, g_slot);

    DCHECK(JS_IsObject(m),
           "a realm answered for its Window's HTML §6.10.2 Close watcher infrastructure close watcher manager "
           "with no record — every realm gets one from close_watcher_install_realm, so this is a realm built "
           "before close_watcher_init declared the slot");
    return m;
}

/* The manager's groups, an Array of Arrays. Owned. */
static JSValue cw_groups(JSContext *ctx, JSValueConst mgr)
{
    JSValue g = JS_GetPropertyStr(ctx, mgr, CW_GROUPS);

    DCHECK(JS_IsArray(g),
           "a close watcher manager's groups is not an Array — the record is built once per realm with an "
           "Array here and the only writers are this file's own appends and removals");
    return g;
}

static uint32_t cw_len(JSContext *ctx, JSValueConst arr)
{
    JSValue lv;
    uint32_t n = 0;

    DCHECK(JS_IsArray(arr), "a §6.10.2 list whose size was asked is not an Array");
    lv = JS_GetPropertyStr(ctx, arr, "length");
    JS_ToUint32(ctx, &n, lv);
    JS_FreeValue(ctx, lv);
    return n;
}

/* Append to one of the two list levels. */
static void cw_append(JSContext *ctx, JSValueConst arr, JSValueConst v)
{
    JS_DefinePropertyValueUint32(ctx, (JSValue)arr, cw_len(ctx, arr), JS_DupValue(ctx, v), JS_PROP_C_W_E);
}

/* The position of an item in a list, or -1. By identity: two watchers with equal fields are two. */
static int64_t cw_index_of(JSContext *ctx, JSValueConst arr, JSValueConst v)
{
    uint32_t i, n = cw_len(ctx, arr);

    DCHECK(JS_IsObject(v), "a §6.10.2 list was searched for something that is not an object — a close watcher "
                           "and a group are both objects, and a pointer comparison against a non-object "
                           "compares a tag payload that is not an address");
    for (i = 0; i < n; i++) {
        JSValue e = JS_GetPropertyUint32(ctx, arr, i);
        bool same = JS_VALUE_GET_PTR(e) == JS_VALUE_GET_PTR(v);

        JS_FreeValue(ctx, e);
        if (same) return (int64_t)i;
    }
    return -1;
}

/* Remove one item by shifting the rest. Not through Array.prototype.splice, which a page can replace. */
static void cw_remove_at(JSContext *ctx, JSValueConst arr, uint32_t at)
{
    uint32_t i, n = cw_len(ctx, arr);

    DCHECK(at < n, "a §6.10.2 list removal was given an index past its end");
    for (i = at; i + 1 < n; i++)
        JS_DefinePropertyValueUint32(ctx, (JSValue)arr, i, JS_GetPropertyUint32(ctx, arr, i + 1), JS_PROP_C_W_E);
    JS_SetPropertyStr(ctx, (JSValue)arr, "length", JS_NewUint32(ctx, n - 1));
}

/* The manager's allowed number of groups. */
static int32_t cw_allowed(JSContext *ctx, JSValueConst mgr)
{
    JSValue v = JS_GetPropertyStr(ctx, mgr, CW_ALLOWED);
    int32_t n = 0;

    DCHECK(JS_IsNumber(v), "a close watcher manager's allowed number of groups is not a number");
    JS_ToInt32(ctx, &n, v);
    JS_FreeValue(ctx, v);
    /* Establish step 5.1 states the bound. */
    DCHECK(n >= 1, "a close watcher manager's allowed number of groups fell below 1 — HTML §6.10.2 Close "
                   "watcher infrastructure's establish step 5.1 asserts it is always at least 1, and its only "
                   "decrement is process close watchers' step 3, which is guarded by it being greater than 1");
    return n;
}

/* The manager's next user interaction allows a new group. */
static bool cw_next(JSContext *ctx, JSValueConst mgr)
{
    JSValue next = JS_GetPropertyStr(ctx, mgr, CW_NEXT);

    DCHECK(JS_IsBool(next), "a close watcher manager's next-user-interaction-allows-a-new-group is not a "
                            "boolean — it is born true and its only writers are notify's step 3 and "
                            "establish's step 6");
    return JS_VALUE_GET_BOOL(next);
}

/* Steps 2 and 3 of notify the close watcher manager about user activation. */
static void cw_notify(JSContext *ctx, JSValueConst mgr)
{
    /* Step 2, the only rise of the allowance. */
    if (cw_next(ctx, mgr)) {
        int32_t allowed = cw_allowed(ctx, mgr);

        DCHECK(allowed < INT32_MAX,
               "a close watcher manager's allowed number of groups reached INT32_MAX — it rises by one per "
               "user activation that a close watcher was established against");
        JS_SetPropertyStr(ctx, (JSValue)mgr, CW_ALLOWED, JS_NewInt32(ctx, allowed + 1));
    }
    /* Step 3, also when step 2 did nothing. */
    JS_SetPropertyStr(ctx, (JSValue)mgr, CW_NEXT, JS_FALSE);
}

/* Asserts that the watcher belongs to the realm it is acted on through: the section reaches the manager through
   the watcher's window, and this file through the realm. A macro, so that a failure names its caller. */
#if APICLIENT_DEV
#define CW_ASSERT_WINDOW(wctx, watcher)                                                                       \
    do {                                                                                                      \
        JSValue cw__g = JS_GetGlobalObject(wctx);                                                             \
        JSValue cw__w;                                                                                        \
        bool cw__same;                                                                                        \
        DCHECK(JS_IsObject(watcher), "a §6.10.2 close watcher algorithm was given something that is not a "    \
                                     "close watcher — every watcher is minted by close_watcher_establish");   \
        cw__w = JS_GetPropertyStr((wctx), (watcher), CW_WINDOW);                                              \
        cw__same = JS_VALUE_GET_PTR(cw__w) == JS_VALUE_GET_PTR(cw__g);                                        \
        JS_FreeValue((wctx), cw__w);                                                                          \
        JS_FreeValue((wctx), cw__g);                                                                          \
        DCHECK(cw__same,                                                                                      \
               "a HTML §6.10.2 Close watcher infrastructure algorithm was given a close watcher established "  \
               "for a DIFFERENT Window than the realm it was called with. §6.10.2 reaches the manager through "\
               "\"closeWatcher's window\", so the manager this call is about to edit is not the one holding "  \
               "this watcher — pass the establishing Window's realm (§6.12 passes the element's relevant "     \
               "global object, §6.10.3 passes this's). A CALLER HOLDING ONLY THE WINDOW OBJECT CANNOT DO "     \
               "THAT YET, and that is the shape this fires in: an IDL member runs in the realm that DEFINED "  \
               "it, so `otherFrame.CloseWatcher.prototype.close.call(w)` reaches its body with the OTHER "     \
               "realm's ctx and a watcher belonging to this one. What that needs is an agent-wide map from a " \
               "Window's global object to its realm, which every such member would then resolve `this`'s "     \
               "window through instead of substituting its own");                                             \
    } while (0)
#else
#define CW_ASSERT_WINDOW(wctx, watcher) ((void)0)
#endif

/* Notify the close watcher manager about user activation. */
void close_watcher_notify_user_activation(JSContext *wctx)
{
    JSValue mgr = cw_manager(wctx);                                                            /* step 1 */

    cw_notify(wctx, mgr);                                                                      /* steps 2-3 */
    JS_FreeValue(wctx, mgr);
}

/* Establish a close watcher. Owned. */
JSValue close_watcher_establish(JSContext *wctx, CloseWatcherKind kind, JSValueConst subject)
{
    JSValue watcher, mgr, groups;
    uint32_t n;

    /* Step 1. Each establisher has refused such a Document already. */
    DCHECK(document_fully_active(wctx),
           "HTML §6.10.2 Close watcher infrastructure's establish a close watcher step 1 asserts that the "
           "Window's associated Document is fully active. A caller reaching here with one that is not has "
           "skipped its own guard — §6.10.3's constructor throws an InvalidStateError for this case and §6.12 "
           "show popover's check popover validity refuses it");
    DCHECK(kind >= 0 && kind < CLOSE_WATCHER_KIND_COUNT,
           "a close watcher was established with a kind outside close_watcher.h's registry — every kind names "
           "one establisher's three algorithms, and one added to the enum without them is a watcher the "
           "action dispatch cannot run");
    DCHECK(JS_IsObject(subject),
           "a close watcher was established with a subject that is not an object — the subject is what this "
           "kind's three algorithms act on (§6.12 passes the popover Element)");

    /* Step 2. The struct has no prototype, since no page reaches it. */
    watcher = JS_NewObjectProto(wctx, JS_NULL);
    CHECK(!JS_IsException(watcher), "close watcher: OOM building a §6.10.2 close watcher");
    JS_SetPropertyStr(wctx, watcher, CW_WINDOW, JS_GetGlobalObject(wctx));
    JS_SetPropertyStr(wctx, watcher, CW_KIND, JS_NewInt32(wctx, (int)kind));
    JS_SetPropertyStr(wctx, watcher, CW_SUBJECT, JS_DupValue(wctx, subject));
    JS_SetPropertyStr(wctx, watcher, CW_RUNNING, JS_FALSE);

    mgr = cw_manager(wctx);                                                                    /* step 3 */
    groups = cw_groups(wctx, mgr);
    n = cw_len(wctx, groups);
    /* Step 4: a new group with this watcher alone. The sizes are compared as int64_t, so that a release build,
       which does not check that the allowance is at least 1, does not wrap. */
    if ((int64_t)n < (int64_t)cw_allowed(wctx, mgr)) {
        JSValue group = JS_NewArray(wctx);

        CHECK(!JS_IsException(group), "close watcher: OOM building a §6.10.2 group");
        cw_append(wctx, group, watcher);
        cw_append(wctx, groups, group);
        JS_FreeValue(wctx, group);
    } else {                                                                                   /* step 5 */
        JSValue last;

        /* Step 5.1. */
        DCHECK(n >= 1,
               "HTML §6.10.2 Close watcher infrastructure's establish a close watcher step 5.1 asserts the "
               "manager's groups is non-empty on this branch, because the allowed number of groups is always "
               "at least 1 and this branch was taken on the size not being less than it");
        last = JS_GetPropertyUint32(wctx, groups, n - 1);
        DCHECK(JS_IsArray(last), "a close watcher manager's groups held something that is not a group");
        /* Step 5.2: it joins the last group. */
        cw_append(wctx, last, watcher);
        JS_FreeValue(wctx, last);
    }
    /* Step 6: this watcher has used the activation, so the next one raises the allowance again. */
    /* Named residual. Not covered: an unknown activation that came before this watcher. The activated arm tells
       the manager when the activation is first read (user_activation.c's ua_ask), which is after step 4. Next
       diff builds: a fork over the sticky activation at step 4, for which §4.11.4's set the dialog close
       watcher and §6.10.3's constructor become step machines. Absence shows as: two watchers in one group, in a
       world whose only activation is the unknown one. */
    JS_SetPropertyStr(wctx, mgr, CW_NEXT, JS_TRUE);                                            /* step 6 */
    JS_FreeValue(wctx, groups);
    JS_FreeValue(wctx, mgr);
    DCHECK(close_watcher_is_active(wctx, watcher),
           "a close watcher this call had just placed in a group did not read back as ACTIVE — §6.10.2 defines "
           "active as the manager containing any list which contains it, and both branches above append it to "
           "exactly one list of the manager's groups");
    return watcher;                                                                            /* step 7 */
}

/* Destroy a close watcher. */
void close_watcher_destroy(JSContext *wctx, JSValueConst watcher)
{
    JSValue mgr, groups;
    uint32_t i, n;

    CW_ASSERT_WINDOW(wctx, watcher);
    mgr = cw_manager(wctx);                                                                    /* step 1 */
    groups = cw_groups(wctx, mgr);
    n = cw_len(wctx, groups);
    /* Step 2. */
    for (i = 0; i < n; i++) {
        JSValue group = JS_GetPropertyUint32(wctx, groups, i);
        int64_t at;

        DCHECK(JS_IsArray(group), "a close watcher manager's groups held something that is not a group");
        while ((at = cw_index_of(wctx, group, watcher)) >= 0)
            cw_remove_at(wctx, group, (uint32_t)at);
        JS_FreeValue(wctx, group);
    }
    /* Step 3, backwards, since a removal moves the groups after it down. */
    for (i = n; i-- > 0; ) {
        JSValue group = JS_GetPropertyUint32(wctx, groups, i);
        bool empty = cw_len(wctx, group) == 0;

        JS_FreeValue(wctx, group);
        if (empty) cw_remove_at(wctx, groups, i);
    }
    JS_FreeValue(wctx, groups);
    JS_FreeValue(wctx, mgr);
    DCHECK(!close_watcher_is_active(wctx, watcher),
           "a close watcher still read as ACTIVE after destroy — step 2 removes it from every group of the "
           "manager, so a watcher the manager still contains is one this walk did not reach");
}

/* Whether the watcher is active: some group of the manager contains it. */
bool close_watcher_is_active(JSContext *wctx, JSValueConst watcher)
{
    JSValue mgr, groups;
    uint32_t i, n;
    bool found = false;

    CW_ASSERT_WINDOW(wctx, watcher);
    mgr = cw_manager(wctx);
    groups = cw_groups(wctx, mgr);
    n = cw_len(wctx, groups);
    for (i = 0; i < n && !found; i++) {
        JSValue group = JS_GetPropertyUint32(wctx, groups, i);

        DCHECK(JS_IsArray(group), "a close watcher manager's groups held something that is not a group");
        found = cw_index_of(wctx, group, watcher) >= 0;
        JS_FreeValue(wctx, group);
    }
    JS_FreeValue(wctx, groups);
    JS_FreeValue(wctx, mgr);
    return found;
}

bool close_watcher_manager_initial(JSContext *wctx)
{
    JSValue mgr = cw_manager(wctx), groups = cw_groups(wctx, mgr);
    bool initial = cw_len(wctx, groups) == 0 && cw_allowed(wctx, mgr) == 1 && cw_next(wctx, mgr);

    JS_FreeValue(wctx, groups);
    JS_FreeValue(wctx, mgr);
    return initial;
}

static bool cw_get_enabled_state(JSContext *wctx, JSValueConst watcher);
bool close_watcher_manager_acts(JSContext *wctx)
{
    JSValue mgr = cw_manager(wctx), groups = cw_groups(wctx, mgr);
    const uint32_t n = cw_len(wctx, groups);
    bool acts = cw_allowed(wctx, mgr) > 1;                       /* step 3 */

    if (!acts && n > 0) {                                        /* step 2: the last group alone */
        JSValue last = JS_GetPropertyUint32(wctx, groups, n - 1);

        for (uint32_t i = 0; i < cw_len(wctx, last) && !acts; i++) {
            JSValue w = JS_GetPropertyUint32(wctx, last, i);

            acts = cw_get_enabled_state(wctx, w);
            JS_FreeValue(wctx, w);
        }
        JS_FreeValue(wctx, last);
    }
    JS_FreeValue(wctx, groups);
    JS_FreeValue(wctx, mgr);
    return acts;
}

/* The three actions, by the watcher's kind. Each arm cites the section that supplies its algorithms. The
   switches have no `default`, so -Wswitch names this file when a kind is added. */

/* The watcher's kind. */
static CloseWatcherKind cw_kind(JSContext *ctx, JSValueConst watcher)
{
    JSValue v = JS_GetPropertyStr(ctx, watcher, CW_KIND);
    int32_t k = -1;

    DCHECK(JS_IsNumber(v), "a close watcher's kind is not a number — establish writes one from "
                           "close_watcher.h's enum and nothing else writes this field");
    JS_ToInt32(ctx, &k, v);
    JS_FreeValue(ctx, v);
    DCHECK(k >= 0 && k < CLOSE_WATCHER_KIND_COUNT,
           "a close watcher carries a kind outside close_watcher.h's registry — the enum is fixed at its "
           "definition and only ever appended to, so a value past its end is a watcher established by a build "
           "whose registry this one does not have");
    return (CloseWatcherKind)k;
}

/* The object its algorithms act on: the popover, the dialog, or the CloseWatcher that the events are fired at.
   Owned. */
static JSValue cw_subject(JSContext *ctx, JSValueConst watcher)
{
    JSValue s = JS_GetPropertyStr(ctx, watcher, CW_SUBJECT);

    DCHECK(JS_IsObject(s), "a close watcher's subject is not an object — establish DCHECKs that at the one "
                           "site that writes it");
    return s;
}

/* The watcher's is running cancel action, which steps 7 and 9 of request to close write. */
static bool cw_running_cancel(JSContext *ctx, JSValueConst watcher)
{
    JSValue v = JS_GetPropertyStr(ctx, watcher, CW_RUNNING);
    bool b;

    DCHECK(JS_IsBool(v), "a close watcher's is-running-cancel-action is not a boolean — establish's step 2 "
                         "writes false and only request to close's steps 7 and 9 write it afterwards");
    b = JS_ToBool(ctx, v) > 0;
    JS_FreeValue(ctx, v);
    return b;
}

static void cw_set_running_cancel(JSContext *ctx, JSValueConst watcher, bool v)
{
    JS_SetPropertyStr(ctx, (JSValue)watcher, CW_RUNNING, v ? JS_TRUE : JS_FALSE);
}

/* The get enabled state. Runs no page code. */
static bool cw_get_enabled_state(JSContext *wctx, JSValueConst watcher)
{
    switch (cw_kind(wctx, watcher)) {
    case CLOSE_WATCHER_KIND_POPOVER:
        return true;    /* §6.12, show popover step 15.10 */
    case CLOSE_WATCHER_KIND_CLOSE_WATCHER:
        return true;    /* §6.10.3, constructor step 2.3 */
    case CLOSE_WATCHER_KIND_DIALOG: {
        /* §4.11.4, set the dialog close watcher step 3: the one kind whose answer varies. */
        JSValue subject = cw_subject(wctx, watcher);
        bool enabled = html_dialog_close_watcher_enabled(wctx, subject);

        JS_FreeValue(wctx, subject);
        return enabled;
    }
    case CLOSE_WATCHER_KIND_COUNT:
        break;
    }
    DFAIL("a close watcher's GET ENABLED STATE was asked for a kind this dispatch has no arm for — every "
          "entry in close_watcher.h's CloseWatcherKind names one establisher's three algorithms, and an entry "
          "added without them reaches here");
    return true;
}

/* The cancel action, whose answer is request to close's shouldContinue. A request, since two kinds fire
   `cancel` at the page. `in` is consumed. */
static int cw_cancel_action_run(JSContext *wctx, CloseWatcherRun *r, JSValueConst watcher,
                                bool can_prevent_close, JSValue in, bool *pcontinue,
                                JSValue **out_cb, int *out_argc)
{
    CloseWatcherKind kind = cw_kind(wctx, watcher);
    bool not_canceled = false;
    JSValue subject;
    int rc;

    switch (kind) {
    case CLOSE_WATCHER_KIND_POPOVER:
        /* §6.12: returns true. */
        JS_FreeValue(wctx, in);
        *pcontinue = true;
        return 0;
    case CLOSE_WATCHER_KIND_CLOSE_WATCHER:
    case CLOSE_WATCHER_KIND_DIALOG:
        /* §6.10.3's constructor step 2.1 and §4.11.4's set the dialog close watcher step 3 both fire `cancel`,
           at their own subject. */
        break;
    case CLOSE_WATCHER_KIND_COUNT:
        JS_FreeValue(wctx, in);
        DFAIL("a close watcher's CANCEL ACTION was asked for a kind this dispatch has no arm for");
        *pcontinue = true;
        return 0;
    }
    /* It does not bubble, and it can be canceled only when canPreventClose is true. */
    if (JS_IsUndefined(r->ev)) {
        r->ev = event_new(wctx, "cancel", /*bubbles*/ false, /*cancelable*/ can_prevent_close);
        if (JS_IsException(r->ev)) { r->ev = JS_UNDEFINED; JS_FreeValue(wctx, in); return -1; }
    }
    subject = cw_subject(wctx, watcher);
    rc = event_target_fire_run(wctx, &r->fphase, STEP_CB(r->cb), subject, r->ev, JS_UNDEFINED, in,
                               &not_canceled, out_cb, out_argc);
    JS_FreeValue(wctx, subject);
    if (rc) return rc;
    DCHECK(r->fphase == 0, "the `cancel` fire answered with its own request still in flight");
    JS_FreeValue(wctx, r->ev);
    r->ev = JS_UNDEFINED;
    /* False when the event was canceled. An event that cannot be canceled always continues. */
    *pcontinue = not_canceled;
    return 0;
}

/* The close action. `in` is consumed. */
static int cw_close_action_run(JSContext *wctx, CloseWatcherRun *r, JSValueConst watcher, JSValue in,
                               JSValue **out_cb, int *out_argc)
{
    CloseWatcherKind kind = cw_kind(wctx, watcher);
    JSValue subject;
    int rc;

    switch (kind) {
    case CLOSE_WATCHER_KIND_POPOVER: {
        /* §6.12: hide a popover given the element, true, true, false and null. Through popover.h's function
           object, so a page that replaces `hidePopover` does not change it. */
        JSValueConst hide_argv[POPOVER_HIDE_ARGC];
        JSValue hide = popover_hide_algorithm(wctx);
        JSValue ignored = JS_UNDEFINED;

        subject = cw_subject(wctx, watcher);
        hide_argv[0] = subject;
        hide_argv[1] = JS_TRUE;
        hide_argv[2] = JS_TRUE;
        hide_argv[3] = JS_FALSE;   /* throwExceptions */
        hide_argv[4] = JS_NULL;
        rc = step_call_run(wctx, &r->hphase, STEP_CB(r->hide_cb), hide, JS_UNDEFINED,
                           POPOVER_HIDE_ARGC, hide_argv, in, &ignored, out_cb, out_argc);
        JS_FreeValue(wctx, subject);
        JS_FreeValue(wctx, hide);
        if (rc) return rc;
        DCHECK(JS_IsUndefined(ignored),
               "HTML §6.12's hide a popover answered a close action with a value — it returns nothing, and "
               "with throwExceptions false it has no abrupt completion to hand back either");
        JS_FreeValue(wctx, ignored);
        return 0;
    }
    case CLOSE_WATCHER_KIND_DIALOG: {
        /* §4.11.4, set the dialog close watcher step 3: close the dialog. The return value and the source are
           read now, since requestClose() writes them after the watcher was established. The run parks on
           listeners of its own, so its cursor is here. */
        JSValue result, src;

        subject = cw_subject(wctx, watcher);
        result = html_dialog_request_close_return_value(wctx, subject);
        src = html_dialog_request_close_source_element(wctx, subject);
        rc = html_dialog_close_run(wctx, &r->dlg, subject, result, src, in, out_cb, out_argc);
        JS_FreeValue(wctx, src);
        JS_FreeValue(wctx, result);
        JS_FreeValue(wctx, subject);
        if (rc > 0) return rc;
        if (rc < 0) return -1;
        html_dialog_close_release(wctx, &r->dlg);
        return 0;
    }
    case CLOSE_WATCHER_KIND_CLOSE_WATCHER:
        break;
    case CLOSE_WATCHER_KIND_COUNT:
        JS_FreeValue(wctx, in);
        DFAIL("a close watcher's CLOSE ACTION was asked for a kind this dispatch has no arm for");
        return 0;
    }
    /* §6.10.3, constructor step 2.2. */
    if (JS_IsUndefined(r->ev)) {
        r->ev = event_new(wctx, "close", /*bubbles*/ false, /*cancelable*/ false);
        if (JS_IsException(r->ev)) { r->ev = JS_UNDEFINED; JS_FreeValue(wctx, in); return -1; }
    }
    subject = cw_subject(wctx, watcher);
    rc = event_target_fire_run(wctx, &r->fphase, STEP_CB(r->cb), subject, r->ev, JS_UNDEFINED, in,
                               NULL, out_cb, out_argc);
    JS_FreeValue(wctx, subject);
    if (rc) return rc;
    DCHECK(r->fphase == 0, "the `close` fire answered with its own request still in flight");
    JS_FreeValue(wctx, r->ev);
    r->ev = JS_UNDEFINED;
    return 0;
}

/* The cursors of request to close, close and process close watchers. Phases and not stages: the calling
   member's one stage hosts all three. */
enum { CWR_START = 0, CWR_ACTIVATION, CWR_CANCEL, CWR_CLOSING, CWR_DONE };
enum { CWC_START = 0, CWC_ACTION, CWC_DONE };
enum { CWP_START = 0, CWP_WALK, CWP_END, CWP_DONE };

void close_watcher_run_init(CloseWatcherRun *r)
{
    int k;

    r->rphase = r->cphase = r->pphase = r->fphase = r->ua_phase = r->hphase = 0;
    r->can_prevent = r->processed = 0;
    r->i = 0;
    r->group = r->cur = r->ev = r->running = JS_UNDEFINED;
    r->dlg = NULL;
    STEP_CB_FOREACH(r->cb, k) r->cb[k] = JS_UNDEFINED;
    STEP_CB_FOREACH(r->hide_cb, k) r->hide_cb[k] = JS_UNDEFINED;
}

void close_watcher_run_visit(JSContext *ctx, CloseWatcherRun *r, JSStepVisit *v)
{
    int k;

    v->val(ctx, &r->group);
    v->val(ctx, &r->cur);
    v->val(ctx, &r->ev);
    v->val(ctx, &r->running);
    STEP_CB_FOREACH(r->cb, k)
        v->val(ctx, &r->cb[k]);
    STEP_CB_FOREACH(r->hide_cb, k)
        v->val(ctx, &r->hide_cb[k]);
    /* html_dialog.c owns what a half finished close holds. */
    html_dialog_close_visit(ctx, &r->dlg, v);
}

/* Request to close step 9. */
static void cw_run_unlock(JSContext *ctx, CloseWatcherRun *r)
{
    if (JS_IsUndefined(r->running)) return;
    cw_set_running_cancel(ctx, r->running, false);
    JS_FreeValue(ctx, r->running);
    r->running = JS_UNDEFINED;
}

/* A copy of a group's members, for the walk of process close watchers. */
static JSValue cw_list_copy(JSContext *ctx, JSValueConst list)
{
    JSValue out = JS_NewArray(ctx);
    uint32_t i, n = cw_len(ctx, list);

    CHECK(!JS_IsException(out), "close watcher: OOM copying a §6.10.2 group");
    for (i = 0; i < n; i++)
        JS_DefinePropertyValueUint32(ctx, out, i, JS_GetPropertyUint32(ctx, list, i), JS_PROP_C_W_E);
    return out;
}

/* Request to close a close watcher. */
int close_watcher_request_to_close_run(JSContext *wctx, JSStepHdr *hdr, CloseWatcherRun *r,
                                       JSValueConst watcher, bool require_history_action_activation,
                                       JSValue in, bool *pproceed, JSValue **out_cb, int *out_argc)
{
    int rc;

    CW_ASSERT_WINDOW(wctx, watcher);
    if (r->rphase == CWR_START) {
        JS_FreeValue(wctx, in);
        in = JS_UNDEFINED;
        /* Steps 1 to 5: true, having run nothing. Step 4's window is `wctx`. */
        if (!close_watcher_is_active(wctx, watcher) ||                              /* step 1 */
            !cw_get_enabled_state(wctx, watcher) ||                                 /* step 2 */
            cw_running_cancel(wctx, watcher) ||                                     /* step 3 */
            !document_fully_active(wctx)) {                                         /* steps 4-5 */
            *pproceed = true;
            r->rphase = CWR_DONE;
            return 0;
        }
        /* Step 6. The history-action activation is asked last, and only when it decides: it is unknown external
           state, so asking it forks the flow. */
        if (!require_history_action_activation) {
            r->can_prevent = 1;
            r->rphase = CWR_CANCEL;
        } else {
            JSValue mgr = cw_manager(wctx), groups = cw_groups(wctx, mgr);
            int64_t size;
            bool eligible;

            /* int64_t, as in establish. */
            size = (int64_t)cw_len(wctx, groups);
            eligible = size < (int64_t)cw_allowed(wctx, mgr);
            /* Where only an unsettled activation would allow it, the activated arm raises the allowance when it
               is read, and CWR_ACTIVATION compares again after that. */
            if (!eligible && cw_next(wctx, mgr) && user_activation_unsettled(wctx))
                eligible = size < (int64_t)cw_allowed(wctx, mgr) + 1;
            JS_FreeValue(wctx, groups);
            JS_FreeValue(wctx, mgr);
            if (!eligible) {
                r->can_prevent = 0;
                r->rphase = CWR_CANCEL;
            } else {
                r->rphase = CWR_ACTIVATION;
            }
        }
    }
    if (r->rphase == CWR_ACTIVATION) {
        bool has = false;

        /* A fork takes no completion, so `in` is spent here. */
        JS_FreeValue(wctx, in);
        in = JS_UNDEFINED;
        rc = user_activation_history_action_run(wctx, hdr, &r->ua_phase, &has);
        if (rc) return rc;
        if (has) {
            JSValue mgr = cw_manager(wctx), groups;

            groups = cw_groups(wctx, mgr);
            has = (int64_t)cw_len(wctx, groups) < (int64_t)cw_allowed(wctx, mgr);
            JS_FreeValue(wctx, groups);
            JS_FreeValue(wctx, mgr);
        }
        r->can_prevent = has ? 1 : 0;
        r->rphase = CWR_CANCEL;
    }
    if (r->rphase == CWR_CANCEL) {
        bool should_continue = true;

        /* Steps 7 to 9. `running` says that step 7 was done, also across a resume. */
        if (JS_IsUndefined(r->running)) {
            cw_set_running_cancel(wctx, watcher, true);                             /* step 7 */
            r->running = JS_DupValue(wctx, watcher);
        }
        rc = cw_cancel_action_run(wctx, r, watcher, r->can_prevent != 0, in,         /* step 8 */
                                  &should_continue, out_cb, out_argc);
        if (rc) return rc;
        in = JS_UNDEFINED;
        cw_run_unlock(wctx, r);                                                     /* step 9 */
        if (!should_continue) {                                                     /* step 10 */
            /* Step 10.1. It would catch a kind whose cancel action answers false to a false argument, which the
               section rules out. */
            DCHECK(r->can_prevent,
                   "HTML §6.10.2 Close watcher infrastructure's request to close a close watcher step 10.1 "
                   "asserts canPreventClose is true on the arm the cancel action refused — a cancel action "
                   "that answered false for a FALSE canPreventClose has taken it. Both of this build's arms "
                   "answer true there (§6.12's is \"to return true\" and §6.10.3's fires a NON-cancelable "
                   "event, which DOM §2.9's fire answers true for), so this is a third kind's arm to fix");
            user_activation_consume_history_action(wctx);                           /* step 10.2 */
            *pproceed = false;                                                      /* step 10.3 */
            r->rphase = CWR_DONE;
            return 0;
        }
        r->cphase = CWC_START;
        r->rphase = CWR_CLOSING;
    }
    if (r->rphase == CWR_CLOSING) {
        rc = close_watcher_close_run(wctx, r, watcher, in, out_cb, out_argc);        /* step 11 */
        if (rc) return rc;
        *pproceed = true;                                                           /* step 12 */
        r->rphase = CWR_DONE;
        return 0;
    }
    JS_FreeValue(wctx, in);
    DFAIL("HTML §6.10.2 Close watcher infrastructure's request to close a close watcher was re-entered after "
          "it had already answered — its cursor is reset by whoever starts a new run of it, and a caller that "
          "did not reset it is asking a finished algorithm for a second answer");
    *pproceed = true;
    return 0;
}

/* Close a close watcher. */
int close_watcher_close_run(JSContext *wctx, CloseWatcherRun *r, JSValueConst watcher, JSValue in,
                            JSValue **out_cb, int *out_argc)
{
    int rc;

    CW_ASSERT_WINDOW(wctx, watcher);
    if (r->cphase == CWC_START) {
        JS_FreeValue(wctx, in);
        in = JS_UNDEFINED;
        /* Steps 1 to 3 return, and the caller is not told. */
        if (!close_watcher_is_active(wctx, watcher) ||                               /* step 1 */
            !cw_get_enabled_state(wctx, watcher) ||                                  /* step 2 */
            !document_fully_active(wctx)) {                                          /* step 3 */
            r->cphase = CWC_DONE;
            return 0;
        }
        /* Step 4 comes first, so a `close` listener that calls close() finds the watcher inactive. */
        close_watcher_destroy(wctx, watcher);                                        /* step 4 */
        r->cphase = CWC_ACTION;
    }
    if (r->cphase == CWC_ACTION) {
        rc = cw_close_action_run(wctx, r, watcher, in, out_cb, out_argc);             /* step 5 */
        if (rc) return rc;
        r->cphase = CWC_DONE;
        return 0;
    }
    JS_FreeValue(wctx, in);
    DFAIL("HTML §6.10.2 Close watcher infrastructure's close a close watcher was re-entered after it had "
          "finished — its cursor is reset by whoever starts a new run of it");
    return 0;
}

/* Process close watchers. */
int close_watcher_process_run(JSContext *wctx, JSStepHdr *hdr, CloseWatcherRun *r,
                              JSValue in, bool *pprocessed, JSValue **out_cb, int *out_argc)
{
    int rc;

    if (r->pphase == CWP_START) {
        JSValue mgr, groups;
        uint32_t n;

        JS_FreeValue(wctx, in);
        in = JS_UNDEFINED;
        r->processed = 0;                                                            /* step 1 */
        mgr = cw_manager(wctx);
        groups = cw_groups(wctx, mgr);
        n = cw_len(wctx, groups);
        if (n > 0) {                                                                 /* step 2 */
            JSValue last = JS_GetPropertyUint32(wctx, groups, n - 1);                /* step 2.1 */

            DCHECK(JS_IsArray(last), "a close watcher manager's groups held something that is not a group");
            /* The walk is over a copy. Each close removes a watcher from the group, and a listener may remove
               others; one that is gone by its turn is inactive, which request to close step 1 answers. */
            r->group = cw_list_copy(wctx, last);
            r->i = cw_len(wctx, r->group);
            JS_FreeValue(wctx, last);
        }
        JS_FreeValue(wctx, groups);
        JS_FreeValue(wctx, mgr);
        r->pphase = CWP_WALK;
    }
    if (r->pphase == CWP_WALK) {
        if (r->i == 0) {
            JS_FreeValue(wctx, in);
            in = JS_UNDEFINED;
            r->pphase = CWP_END;
        } else {
            bool proceed = true;

            if (JS_IsUndefined(r->cur)) {
                r->cur = JS_GetPropertyUint32(wctx, r->group, r->i - 1);             /* step 2.2 */
                DCHECK(JS_IsObject(r->cur), "a §6.10.2 group held something that is not a close watcher");
                if (cw_get_enabled_state(wctx, r->cur))                              /* step 2.2.1 */
                    r->processed = 1;
            }
            rc = close_watcher_request_to_close_run(wctx, hdr, r, r->cur, /*requireHistory*/ true,
                                                    in, &proceed, out_cb, out_argc); /* step 2.2.2 */
            if (rc) return rc;
            in = JS_UNDEFINED;
            r->rphase = CWR_START;   /* the next one runs from step 1 */
            JS_FreeValue(wctx, r->cur);
            r->cur = JS_UNDEFINED;
            r->i--;
            if (!proceed) {                                                          /* step 2.2.3 */
                r->pphase = CWP_END;
            } else {
                /* One watcher per turn: the page decides how many a group holds. */
                return JS_STEP_YIELD;
            }
        }
    }
    if (r->pphase == CWP_END) {
        JSValue mgr = cw_manager(wctx);
        int32_t allowed = cw_allowed(wctx, mgr);

        /* False over a group is right when none of its watchers is enabled, as a dialog's with a closed-by
           state of None is not. The group stays. */
        JS_FreeValue(wctx, in);
        /* Step 3, the only fall of the allowance. Its guard keeps it at 1 or more. */
        if (allowed > 1)
            JS_SetPropertyStr(wctx, mgr, CW_ALLOWED, JS_NewInt32(wctx, allowed - 1));
        JS_FreeValue(wctx, mgr);
        JS_FreeValue(wctx, r->group);
        r->group = JS_UNDEFINED;
        *pprocessed = r->processed != 0;                                             /* step 4 */
        r->pphase = CWP_DONE;
        return 0;
    }
    JS_FreeValue(wctx, in);
    DFAIL("HTML §6.10.2 Close watcher infrastructure's process close watchers was re-entered after it had "
          "answered — its cursor is reset by whoever starts a new run of it");
    *pprocessed = false;
    return 0;
}

/* The manager of a Window, at its initial values. Built with the realm, so that it is baseline. */
static void close_watcher_install_realm(JSContext *ctx)
{
    JSValue mgr = JS_NewObjectProto(ctx, JS_NULL);
    JSValue groups;

    CHECK(!JS_IsException(mgr), "close watcher: OOM building a realm's §6.10.2 close watcher manager");
    groups = JS_NewArray(ctx);
    CHECK(!JS_IsException(groups), "close watcher: OOM building a realm's §6.10.2 groups");
    JS_SetPropertyStr(ctx, mgr, CW_GROUPS, groups);
    JS_SetPropertyStr(ctx, mgr, CW_ALLOWED, JS_NewInt32(ctx, 1));
    JS_SetPropertyStr(ctx, mgr, CW_NEXT, JS_TRUE);
    realm_value_set(ctx, g_slot, mgr);
}

void close_watcher_init(JSContext *ctx)
{
    DCHECK(g_slot == JS_INVALID_CLASS_ID, "close_watcher_init ran twice — the manager's slot is declared once per AGENT, and a "
                       "second declaration would give every realm built after it a different slot from the "
                       "one every algorithm in this file reads");
    g_slot = realm_value_declare(ctx, "HTML §6.10.2 the Window's close watcher manager");
    /* The slot belongs to the `element` row of core/agent_state.h: element_free is the release that reaches
       this file. */
    agent_state_realm_slot("element", &g_slot,
                           "HTML §6.10.2's per-realm close watcher manager slot");
    realm_declare_intrinsic(close_watcher_install_realm);
    /* §6.10.3's CloseWatcher, after the manager, which its constructor needs in every realm. */
    close_watcher_interface_declare(ctx);
}

void close_watcher_free(JSRuntime *rt)
{
    close_watcher_interface_free(rt);
    /* g_slot is reset by element_free, through agent_state_undo. */
    agent_state_reached("element");
}
