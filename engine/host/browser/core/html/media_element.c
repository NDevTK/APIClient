/* HTML §4.8.11 "Media elements": HTMLMediaElement, MediaError and TimeRanges, over a modelled device. The
   element's state machine is the spec's; no media bytes are fetched.

   The device plays a resource not known to be bounded, so §4.8.11.6 gives a `duration` of positive Infinity.
   `seekable` and `buffered` are then the one range [0, duration), and `ended` stays false. No media timeline
   clock runs, so `played` is empty.

   Whether the resource can be used is a fact about bytes that nobody read, so §4.8.11.5's media data processing
   steps fork: outcome 0 is a usable resource, outcome 1 a failed load. `duration` is unknown input with the
   device's answer as its example, so a page's test on it forks too.

   The state is a record in an own slot of the element's wrapper, written with ordinary property writes, which
   the per-flow heap delta captures. The pending play promises are a JS array for the same reason. */

/* Named residual. Not covered: the request for the media. The resource fetch algorithm creates a request with
   destination "audio" or "video" and none is recorded. Next diff builds: that request through core/fetch at
   MS_FETCH, with the media data left unread. Absence shows as: a `<video src>` whose address is in no request
   record. */

/* Named residual. Not covered: a second load while one is running. The media element load algorithm first aborts
   the running resource selection algorithm, removes its queued media element tasks and settles their promises at
   once; here both runs finish. Next diff builds: a generation on the state record that MediaSelect and the
   queued tasks compare. Absence shows as: `v.src = u; v.load()` firing `loadstart` and `canplay` twice. */

/* Named residual. Not covered: `preload` and `loading`. The resource fetch algorithm may stop at NETWORK_IDLE
   for the None state, and does not start for a lazy element until it nears the viewport; here every load runs
   to HAVE_ENOUGH_DATA. Next diff builds: the "optionally run the following substeps" branch, and the lazy load
   resumption steps. Absence shows as: `loadedmetadata` for a `preload="none"` video that nobody played. */

/* Named residual. Not covered: playback. No position advances, so `timeupdate` during playback, `ended` and
   `loop` never happen. Next diff builds: a media timeline clock on the timer queue, and a fork over a bounded
   duration. Absence shows as: an `ended` handler that never runs. */

/* Named residual. Not covered: the tracks. `audioTracks`, `videoTracks`, `textTracks` and `addTextTrack` are
   not installed, and the steps that would drain those lists assert their absence through realm_awaits. Next
   diff builds: TextTrackList, TextTrack and TextTrackCue (§4.8.11.11), then the audio and video lists
   (§4.8.11.10). Absence shows as: a TypeError in a player that reads `video.textTracks.length`. */
#include <math.h>
#include <stdlib.h>
#include <string.h>

#include <lexbor/dom/dom.h>
#include <lexbor/html/html.h>

#include "check.h"
#include "quickjs.h"
#include "quickjs-step.h"
#include "core/agent_state.h"
#include "core/css/media_query.h"
#include "core/css/css_cascade_pass.h"
#include "core/dom/document.h"
#include "core/dom/element.h"
#include "core/dom/node.h"
#include "core/dom/shadow_root.h"
#include "core/events/event.h"
#include "core/frame/sandboxing.h"
#include "core/events/event_target.h"
#include "core/html/cors_settings_attribute.h"
#include "core/html/lazy_loading_attribute.h"
#include "core/html/media_element.h"
#include "core/html/parse_url.h"
#include "core/idl_args.h"
#include "core/idl_slots.h"
#include "core/mime/mime_type.h"
#include "core/realm.h"
#include "core/url/url.h"
#include "solver/compose.h"
#include "solver/concolic.h"
#include "core/idl_lang_types.h"
#include "solver/decide.h"

/* §4.8.11.4's network states and §4.8.11.7's ready states. */
enum { NETWORK_EMPTY = 0, NETWORK_IDLE = 1, NETWORK_LOADING = 2, NETWORK_NO_SOURCE = 3 };
enum { HAVE_NOTHING = 0, HAVE_METADATA = 1, HAVE_CURRENT_DATA = 2, HAVE_FUTURE_DATA = 3, HAVE_ENOUGH_DATA = 4 };
/* §4.8.11.1's error codes. */
enum { MEDIA_ERR_ABORTED = 1, MEDIA_ERR_NETWORK = 2, MEDIA_ERR_DECODE = 3, MEDIA_ERR_SRC_NOT_SUPPORTED = 4 };

/* §4.8.11.13's muted state, which has a third value, "default". */
enum { MUTED_DEFAULT = 0, MUTED_TRUE = 1, MUTED_FALSE = 2 };

/* Class ids that hold each realm's prototypes. No object has g_media_class: a media element's wrapper is
   html_element.c's. */
static JSClassID g_media_class, g_error_class, g_ranges_class;
/* The private Symbol the internal state of all three interfaces hangs off, and its atom. */
static JSValue g_state_key = JS_UNDEFINED;
static JSAtom  g_atom_state = JS_ATOM_NULL;
/* Declared once per agent; installed into every realm. */
static int g_refl_base = -1;
static int g_id_load = -1, g_id_can_play = -1, g_id_play = -1, g_id_pause = -1, g_id_fast_seek = -1,
           g_id_start_date = -1, g_id_range_start = -1, g_id_range_end = -1;
static int g_set_src_object = -1, g_set_current_time = -1, g_set_volume = -1, g_set_muted = -1,
           g_set_rate = -1, g_set_default_rate = -1, g_set_pitch = -1;
static int g_task_stepid = -1, g_select_stepid = -1;
static int g_ready;

/* Whether `n` is a media element: an `audio` or a `video` in the HTML namespace. An SVG `<video>` is none, and
   a page can call a media element's method on one. */
static bool media_is_node(const lxb_dom_node_t *n)
{
    return n != NULL && n->type == LXB_DOM_NODE_TYPE_ELEMENT &&
           (lxb_html_tree_node_is(n, LXB_TAG_AUDIO) || lxb_html_tree_node_is(n, LXB_TAG_VIDEO));
}

bool media_element_is(const lxb_dom_node_t *n)
{
    return media_is_node(n);
}

/* Whether `n` is a `source` element. */
static bool media_source_is(const lxb_dom_node_t *n)
{
    return n != NULL && n->type == LXB_DOM_NODE_TYPE_ELEMENT && lxb_html_tree_node_is(n, LXB_TAG_SOURCE);
}

/* §4.8.11.5 step 10's first `source` element child, or NULL. */
static lxb_dom_node_t *media_first_source(const lxb_dom_node_t *el)
{
    lxb_dom_node_t *c;

    DCHECK(el != NULL, "§4.8.11.5 step 10 was asked for the source children of nothing");
    for (c = el->first_child; c; c = c->next)
        if (media_source_is(c)) return c;
    return NULL;
}

/* media_is_node over a value: the brand check of every member. */
static bool media_is(JSContext *ctx, JSValueConst v)
{
    (void)ctx;
    return media_is_node(lxb_dom_interface_node(element_of_value(v)));
}

/* The element's state record (owned), made with §4.8.11's initial values where a flow first reaches the element. */
static JSValue media_state(JSContext *ctx, JSValueConst el)
{
    JSValue st;

    DCHECK(g_ready, "a media element's state was reached before §4.8.11 was declared");
    if (JS_GetOwnSlot(ctx, &st, el, g_atom_state) > 0) return st;

    st = idl_slots_new(ctx);
    CHECK(!JS_IsException(st), "§4.8.11: OOM building a media element's state");
    JS_SetPropertyStr(ctx, st, "networkState", JS_NewInt32(ctx, NETWORK_EMPTY));
    JS_SetPropertyStr(ctx, st, "readyState", JS_NewInt32(ctx, HAVE_NOTHING));
    JS_SetPropertyStr(ctx, st, "currentSrc", JS_NewString(ctx, ""));
    JS_SetPropertyStr(ctx, st, "error", JS_NULL);
    JS_SetPropertyStr(ctx, st, "srcObject", JS_NULL);
    JS_SetPropertyStr(ctx, st, "paused", JS_TRUE);
    JS_SetPropertyStr(ctx, st, "seeking", JS_FALSE);
    JS_SetPropertyStr(ctx, st, "showPoster", JS_TRUE);
    JS_SetPropertyStr(ctx, st, "canAutoplay", JS_TRUE);
    JS_SetPropertyStr(ctx, st, "current", JS_NewFloat64(ctx, 0));
    JS_SetPropertyStr(ctx, st, "official", JS_NewFloat64(ctx, 0));
    JS_SetPropertyStr(ctx, st, "defaultStart", JS_NewFloat64(ctx, 0));
    JS_SetPropertyStr(ctx, st, "duration", JS_NewFloat64(ctx, NAN));
    JS_SetPropertyStr(ctx, st, "timelineOffset", JS_NewFloat64(ctx, NAN));
    JS_SetPropertyStr(ctx, st, "rate", JS_NewFloat64(ctx, 1.0));
    JS_SetPropertyStr(ctx, st, "defaultRate", JS_NewFloat64(ctx, 1.0));
    JS_SetPropertyStr(ctx, st, "preservesPitch", JS_TRUE);
    JS_SetPropertyStr(ctx, st, "volume", JS_NewFloat64(ctx, 1.0));
    JS_SetPropertyStr(ctx, st, "muted", JS_NewInt32(ctx, MUTED_DEFAULT));
    JS_SetPropertyStr(ctx, st, "loadedData", JS_FALSE);   /* §4.8.11.7's first time since load() */
    /* Whether the element waits at step 22 of §4.8.11.5's children mode, for a `source` to be inserted.
       NETWORK_NO_SOURCE does not say so, since a failed load leaves it too. */
    JS_SetPropertyStr(ctx, st, "sourceWait", JS_FALSE);
    {
        JSValue promises = JS_NewArray(ctx);
        CHECK(!JS_IsException(promises), "§4.8.11.8: OOM building the list of pending play promises");
        JS_SetPropertyStr(ctx, st, "playPromises", promises);
    }
    JS_DefinePropertyValue(ctx, (JSValue)el, g_atom_state, JS_DupValue(ctx, st),
                           JS_PROP_CONFIGURABLE | JS_PROP_WRITABLE);
    return st;
}

/* The receiver's state (owned), or an exception. */
static JSValue media_state_of(JSContext *ctx, JSValueConst this_val, const char *member)
{
    if (!media_is(ctx, this_val))
        return JS_ThrowTypeError(ctx, "%s called on something that is not a media element", member);
    return media_state(ctx, this_val);
}

static int32_t st_int(JSContext *ctx, JSValueConst st, const char *name)
{
    JSValue v = JS_GetPropertyStr(ctx, st, name);
    int32_t n = 0;

    DCHECK(JS_IsNumber(v), "§4.8.11's state answered a numeric field with something that is not a number — "
                           "every field is written by this file and by nothing else");
    JS_ToInt32(ctx, &n, v);
    JS_FreeValue(ctx, v);
    return n;
}

static double st_num(JSContext *ctx, JSValueConst st, const char *name)
{
    JSValue v = JS_GetPropertyStr(ctx, st, name);
    double d = 0;

    DCHECK(JS_IsNumber(v), "§4.8.11's state answered a position with something that is not a number");
    JS_ToFloat64(ctx, &d, v);
    JS_FreeValue(ctx, v);
    return d;
}

static bool st_bool(JSContext *ctx, JSValueConst st, const char *name)
{
    JSValue v = JS_GetPropertyStr(ctx, st, name);
    bool b;

    DCHECK(JS_IsBool(v), "§4.8.11's state answered a flag with something that is not a boolean");
    b = JS_ToBool(ctx, v) != 0;
    JS_FreeValue(ctx, v);
    return b;
}

bool media_element_flag(JSContext *ctx, JSValueConst el, MediaFlag flag)
{
    JSValue st = media_state(ctx, el);
    int m = st_int(ctx, st, "muted");
    bool is = flag == MEDIA_FLAG_PAUSED ? st_bool(ctx, st, "paused")
            : flag == MEDIA_FLAG_SEEKING ? st_bool(ctx, st, "seeking")
            : m == MUTED_DEFAULT ? element_attr_present(ctx, el, "muted") : m == MUTED_TRUE;

    JS_FreeValue(ctx, st);
    return is;
}

/* `:playing`, `:paused`, `:seeking` and `:muted` match on three of the slots (core/html/control_pseudo_class.c). */
static void st_written(const char *name)
{
    if (!strcmp(name, "paused") || !strcmp(name, "seeking") || !strcmp(name, "muted")) css_cascade_input_written();
}

static void st_set_int(JSContext *ctx, JSValueConst st, const char *name, int32_t v)
{
    JS_SetPropertyStr(ctx, (JSValue)st, name, JS_NewInt32(ctx, v));
    st_written(name);
}

static void st_set_num(JSContext *ctx, JSValueConst st, const char *name, double v)
{
    JS_SetPropertyStr(ctx, (JSValue)st, name, JS_NewFloat64(ctx, v));
}

static void st_set_bool(JSContext *ctx, JSValueConst st, const char *name, bool v)
{
    JS_SetPropertyStr(ctx, (JSValue)st, name, JS_NewBool(ctx, v));
    st_written(name);
}

/* The container types the modelled device plays. */
static const char *const DEVICE_CONTAINERS[] = {
    "audio/mpeg", "audio/mp4", "audio/aac", "audio/ogg", "audio/wav", "audio/webm", "audio/flac",
    "video/mp4", "video/webm", "video/ogg", "video/mpeg", "video/quicktime",
    "application/vnd.apple.mpegurl",
};

/* Whether the device knows the type `essence`. */
static bool device_recognises(const char *essence)
{
    int i;

    for (i = 0; i < (int)(sizeof(DEVICE_CONTAINERS) / sizeof(DEVICE_CONTAINERS[0])); i++)
        if (!strcmp(essence, DEVICE_CONTAINERS[i])) return true;
    return false;
}

static const char *device_can_play(const char *type)
{
    MimeType m;
    char *essence;
    const char *answer = "";

    mime_type_init(&m);
    if (!mime_type_parse(&m, type, strlen(type))) { mime_type_free(&m); return ""; }
    essence = mime_type_essence(&m);
    CHECK(essence != NULL, "§4.8.11.3: OOM taking a MIME type's essence");
    /* §4.8.11.3 names this type: it is not one the user agent knows it cannot render, and canPlayType still
       answers "". */
    if (!strcmp(essence, "application/octet-stream")) {
        free(essence);
        mime_type_free(&m);
        return "";
    }
    if (device_recognises(essence))
        answer = mime_type_parameter(&m, "codecs") ? "probably" : "maybe";
    free(essence);
    mime_type_free(&m);
    return answer;
}

bool media_device_renders(const MimeType *m)
{
    char *essence;
    bool yes;

    DCHECK(m != NULL && m->type != NULL && m->subtype != NULL,
           "the modelled media device was asked whether it renders something that is not a MIME type — the "
           "question is about a resource's TYPE and a half-built record is what §4.4 leaves behind on failure");
    essence = mime_type_essence(m);
    CHECK(essence != NULL, "§4.8.11.3: OOM taking a MIME type's essence");
    yes = device_recognises(essence);
    free(essence);
    return yes;
}

/* §4.8.11.6: the duration of a resource not known to be bounded. */
#define DEVICE_DURATION  INFINITY

/* The shape and the source identity of the resource at `currentSrc` (both the caller's to free): what the
   load's fork is keyed by and what `duration` derives from. The address is part of it, whole, so that two
   resources ask two questions. */
static void media_source_id(JSContext *ctx, JSValueConst st, char **shape, char **src)
{
    JSValue cur = JS_GetPropertyStr(ctx, st, "currentSrc");
    const char *url;

    /* An unknown address is named by its own identity. */
    if (concolic_is(cur)) {
        DCHECK(concolic_ident_c(cur) != NULL && concolic_shape_c(cur) != NULL,
               "media elements: an unknown currentSrc carries no identity to name its resource by");
        *shape = composef("{media:%s}", concolic_shape_c(cur));
        *src   = composef("{media}%s", concolic_ident_c(cur));
        CHECK(*shape != NULL && *src != NULL,
              "media elements: OOM composing the identity of a media element's resource");
        JS_FreeValue(ctx, cur);
        return;
    }
    url = JS_ToCString(ctx, cur);
    *shape = composef("{media:%s}", url ? url : "");
    *src   = composef("{media}%s", url ? url : "");
    /* Fatal in release too: without an identity, every fork over the value is dropped. */
    CHECK(*shape != NULL && *src != NULL,
          "media elements: OOM composing the identity of a media element's resource");
    if (url) JS_FreeCString(ctx, url);
    JS_FreeValue(ctx, cur);
}

/* The resource, as the value the load's fork is asked about (owned): unknown input with no example in an
   exploring host, and JS_UNDEFINED in a conformance host, which then takes the device's answer without a fork. */
static JSValue media_resource_value(JSContext *ctx, JSValueConst st)
{
    char *shape, *src;
    JSValue v;

    media_source_id(ctx, st, &shape, &src);
    /* no declaration types a resource's bytes */
    v = concolic_source_wrap(ctx, shape, src, CONCOLIC_TYF_ALL, JS_UNDEFINED);
    free(shape);
    free(src);
    return v;
}

/* §4.8.11.14 "TimeRanges objects": a new one over `n` pairs of a start and an end (owned). The list is a JS
   array of pairs in the state slot. */

static JSValue ranges_new(JSContext *ctx, const double *pairs, int n)
{
    JSValue proto = JS_GetClassProto(ctx, g_ranges_class), obj, list;
    int i;

    DCHECK(!JS_IsNull(proto), "a TimeRanges was minted in a realm that never ran §4.8.11's install");
    obj = JS_NewObjectProtoClass(ctx, proto, g_ranges_class);
    JS_FreeValue(ctx, proto);
    if (JS_IsException(obj)) return obj;
    list = JS_NewArray(ctx);
    CHECK(!JS_IsException(list), "§4.8.11.14: OOM building a TimeRanges' ranges");
    for (i = 0; i < n; i++) {
        JSValue pair = JS_NewArray(ctx);
        CHECK(!JS_IsException(pair), "§4.8.11.14: OOM building a time range");
        JS_DefinePropertyValueUint32(ctx, pair, 0, JS_NewFloat64(ctx, pairs[2 * i]), JS_PROP_C_W_E);
        JS_DefinePropertyValueUint32(ctx, pair, 1, JS_NewFloat64(ctx, pairs[2 * i + 1]), JS_PROP_C_W_E);
        JS_DefinePropertyValueUint32(ctx, list, (uint32_t)i, pair, JS_PROP_C_W_E);
    }
    JS_DefinePropertyValue(ctx, obj, g_atom_state, list, JS_PROP_CONFIGURABLE | JS_PROP_WRITABLE);
    return obj;
}

/* The ranges of `this_val` (owned), or an exception. */
static JSValue ranges_list(JSContext *ctx, JSValueConst this_val, const char *member)
{
    JSValue list;

    if (JS_GetOwnSlot(ctx, &list, this_val, g_atom_state) <= 0)
        return JS_ThrowTypeError(ctx, "%s called on something that is not a TimeRanges", member);
    /* The slot also carries the other two interfaces' state, so an array in it is what brands a TimeRanges. */
    if (!JS_IsArray(list)) {
        JS_FreeValue(ctx, list);
        return JS_ThrowTypeError(ctx, "%s called on something that is not a TimeRanges", member);
    }
    return list;
}

static uint32_t arr_len(JSContext *ctx, JSValueConst arr)
{
    JSValue len = JS_GetPropertyStr(ctx, arr, "length");
    uint32_t n = 0;

    JS_ToUint32(ctx, &n, len);
    JS_FreeValue(ctx, len);
    return n;
}

static JSValue js_ranges_length(JSContext *ctx, JSValueConst this_val, int magic)
{
    JSValue list = ranges_list(ctx, this_val, "length");
    uint32_t n;

    (void)magic;
    if (JS_IsException(list)) return list;
    n = arr_len(ctx, list);
    JS_FreeValue(ctx, list);
    return JS_NewUint32(ctx, n);
}

/* start(index) and end(index); `magic` is 1 for the end. */
static JSValue js_ranges_at(JSContext *ctx, JSValueConst this_val, int argc, JSValueConst *argv, int magic)
{
    JSValue list = ranges_list(ctx, this_val, magic ? "end" : "start"), pair, out;
    uint32_t i = 0;

    DCHECK(argc >= 1, "TimeRanges.start/end reached its body with no index — §3.6 step 5's TypeError for a "
                      "call short of a member's required arguments is the declaration's");
    if (JS_IsException(list)) return list;
    JS_ToUint32(ctx, &i, argv[0]);
    if (i >= arr_len(ctx, list)) {
        JS_FreeValue(ctx, list);
        return JS_ThrowDOMException(ctx, "IndexSizeError", "the index is not in the TimeRanges' ranges");
    }
    pair = JS_GetPropertyUint32(ctx, list, i);
    out = JS_GetPropertyUint32(ctx, pair, (uint32_t)(magic ? 1 : 0));
    JS_FreeValue(ctx, pair);
    JS_FreeValue(ctx, list);
    return out;
}

/* `played` is empty; `buffered` and `seekable` are the whole timeline once the metadata is known. */
static JSValue media_ranges_for(JSContext *ctx, JSValueConst st, bool played)
{
    double pair[2];

    if (played || st_int(ctx, st, "readyState") < HAVE_METADATA)
        return ranges_new(ctx, NULL, 0);
    pair[0] = 0;
    pair[1] = st_num(ctx, st, "duration");
    return ranges_new(ctx, pair, 1);
}

/* §4.8.11.1: a MediaError (owned). There is no decoder to report details, so its message is empty. */
static JSValue media_error_new(JSContext *ctx, int code)
{
    JSValue proto = JS_GetClassProto(ctx, g_error_class), obj, slots;

    DCHECK(!JS_IsNull(proto), "a MediaError was minted in a realm that never ran §4.8.11's install");
    obj = JS_NewObjectProtoClass(ctx, proto, g_error_class);
    JS_FreeValue(ctx, proto);
    if (JS_IsException(obj)) return obj;
    slots = idl_slots_new(ctx);
    CHECK(!JS_IsException(slots), "§4.8.11.1: OOM building a MediaError's slots");
    JS_SetPropertyStr(ctx, slots, "code", JS_NewInt32(ctx, code));
    JS_SetPropertyStr(ctx, slots, "message", JS_NewString(ctx, ""));
    JS_DefinePropertyValue(ctx, obj, g_atom_state, slots, JS_PROP_CONFIGURABLE | JS_PROP_WRITABLE);
    return obj;
}

static JSValue js_media_error_field(JSContext *ctx, JSValueConst this_val, int magic)
{
    JSValue slots, v;

    if (JS_GetOwnSlot(ctx, &slots, this_val, g_atom_state) <= 0)
        return JS_ThrowTypeError(ctx, "a MediaError member was read on something that is not a MediaError");
    v = JS_GetPropertyStr(ctx, slots, magic ? "message" : "code");
    JS_FreeValue(ctx, slots);
    return v;
}

/* §4.8.11's media element task: fires `events` in order at `element`, then settles the taken play promises as
   MTA_* says. MTA_FAILURE first runs the dedicated media source failure steps. */
enum { MTA_FIRE = 0, MTA_RESOLVE, MTA_REJECT_ABORT, MTA_FAILURE };

typedef struct {
    JSStepHdr hdr;
    /* The entry stage is also where the task rests between two events, so a flag says whether the state is
       initialized. */
    uint8_t   started;
    uint32_t  i;        /* the next event of the list, then the next promise */
    uint8_t   fphase;   /* the fire request's phase */
    uint8_t   cphase;   /* the settle call's phase */
    JSValue   ev;       /* the event being fired (owned) */
    JSValue   reason;   /* the exception the promises are rejected with (owned) */
    EventFireCb cb;     /* the fire request's buffer */
    JSValue   ccb[3];   /* the settle call's buffer: [this, func, value] */
} MediaTask;

#define MEDIA_TASK_STAGES(X) \
    X(MT_FIRE,   "HTML §4.8.11 the queued media element task (fire an event named e at the media element)") \
    X(MT_SETTLE, "HTML §4.8.11.8 resolve pending play promises / reject pending play promises (settle the " \
                 "promises this task took, one per entry)")
enum { MEDIA_TASK_STAGES(JS_STEP_STAGE_ENUM) };
static const char *const MEDIA_TASK_STEPS[] = { MEDIA_TASK_STAGES(JS_STEP_STAGE_LABEL) NULL };

static void media_task_visit(JSContext *ctx, void *stp, JSStepVisit *v)
{
    MediaTask *s = stp;
    int k;

    v->val(ctx, &s->ev);
    v->val(ctx, &s->reason);
    STEP_CB_FOREACH(s->cb, k) v->val(ctx, &s->cb[k]);
    STEP_CB_FOREACH(s->ccb, k) v->val(ctx, &s->ccb[k]);
}

static int media_task_step(JSContext *ctx, void *stp, JSValue cb_result, JSValue **out_cb, int *out_argc)
{
    MediaTask *s = stp;
    JSValueConst element = step_arg(&s->hdr, 0);
    JSValueConst events = step_arg(&s->hdr, 1);
    JSValueConst promises = step_arg(&s->hdr, 2);
    int action = 0, r;

    {
        int32_t a = 0;
        JS_ToInt32(ctx, &a, step_arg(&s->hdr, 3));
        action = a;
    }

    STEP_DISPATCH(MEDIA_TASK_STAGES, s->hdr.stage, s->hdr.def->algorithm, JS_STEP_ABRUPT);

    STEP_ARM(MT_FIRE);
        if (!s->started) {
            int k;

            s->started = 1;
            s->i = 0;
            s->fphase = s->cphase = 0;
            s->ev = s->reason = JS_UNDEFINED;
            STEP_CB_FOREACH(s->cb, k) s->cb[k] = JS_UNDEFINED;
            STEP_CB_FOREACH(s->ccb, k) s->ccb[k] = JS_UNDEFINED;
            /* The dedicated media source failure steps 1 to 4. They run in this task, so a page that reads
               `error` before it sees null. */
            if (action == MTA_FAILURE) {
                JSValue fst = media_state(ctx, element);
                JSValue err = media_error_new(ctx, MEDIA_ERR_SRC_NOT_SUPPORTED);

                CHECK(!JS_IsException(err), "§4.8.11.1: OOM creating a MediaError");
                JS_SetPropertyStr(ctx, fst, "error", err);              /* step 1 */
                realm_awaits(ctx, "HTMLMediaElement.prototype.textTracks",
                             "HTML §4.8.11.5's dedicated media source failure steps step 2 must FORGET the "
                             "media element's media-resource-specific tracks — remove them from the list of "
                             "text tracks and empty the AudioTrackList and VideoTrackList — write that step "
                             "here");
                st_set_int(ctx, fst, "networkState", NETWORK_NO_SOURCE); /* step 3 */
                st_set_bool(ctx, fst, "showPoster", true);               /* step 4 */
                JS_FreeValue(ctx, fst);
            }
        }
        for (;;) {
            if (JS_IsUndefined(s->ev)) {
                JSValue name;
                const char *type;

                if (s->i >= arr_len(ctx, events)) break;
                name = JS_GetPropertyUint32(ctx, events, s->i);
                type = JS_ToCString(ctx, name);
                JS_FreeValue(ctx, name);
                CHECK(type != NULL, "§4.8.11: OOM reading a queued task's event name");
                /* §4.8.11's events neither bubble nor can be canceled: the spec fires them with no attribute
                   set (DOM §2.10). */
                s->ev = event_new(ctx, type, /*bubbles*/ false, /*cancelable*/ false);
                JS_FreeCString(ctx, type);
                if (JS_IsException(s->ev)) { s->ev = JS_UNDEFINED; return JS_STEP_ABRUPT; }
            }
            r = event_target_fire_run(ctx, &s->fphase, STEP_CB(s->cb), element, s->ev, JS_UNDEFINED, cb_result,
                                      NULL, out_cb, out_argc);
            if (r > 0) return r;
            cb_result = JS_UNDEFINED;
            JS_FreeValue(ctx, s->ev);
            s->ev = JS_UNDEFINED;
            if (r < 0) return JS_STEP_ABRUPT;
            s->i++;
            /* Rest between two events. */
            if (s->i < arr_len(ctx, events)) return JS_STEP_YIELD;
        }
        if (action == MTA_FIRE) return JS_STEP_DONE;
        s->i = 0;
        STEP_GOTO(s->hdr.stage, MT_SETTLE, &s->fphase, &s->cphase, NULL);
        return JS_STEP_YIELD;

    STEP_ARM(MT_SETTLE);
        DCHECK(JS_IsArray(promises), "a settling media element task was queued with no promise list — the "
                                     "take-pending-play-promises step hands one over even when it is empty");
        if (action != MTA_RESOLVE && JS_IsUndefined(s->reason)) {
            /* "AbortError" for a load or a pause that ended the play, "NotSupportedError" for a failed load. */
            JS_ThrowDOMException(ctx, action == MTA_REJECT_ABORT ? "AbortError" : "NotSupportedError",
                                 action == MTA_REJECT_ABORT
                                     ? "the media element's play() was interrupted"
                                     : "the media resource is not suitable");
            s->reason = JS_GetException(ctx);
        }
        while (s->i < arr_len(ctx, promises)) {
            JSValue pair = JS_GetPropertyUint32(ctx, promises, s->i);
            JSValue fn = JS_GetPropertyUint32(ctx, pair, action == MTA_RESOLVE ? 0 : 1);
            JSValueConst arg = action == MTA_RESOLVE ? JS_UNDEFINED : (JSValueConst)s->reason;
            JSValue settled = JS_UNDEFINED;

            JS_FreeValue(ctx, pair);
            r = step_call_run(ctx, &s->cphase, STEP_CB(s->ccb), fn, JS_UNDEFINED, 1, &arg, cb_result, &settled,
                              out_cb, out_argc);
            JS_FreeValue(ctx, fn);
            if (r > 0) return r;
            cb_result = JS_UNDEFINED;
            JS_FreeValue(ctx, settled);
            if (r < 0) return JS_STEP_ABRUPT;
            s->i++;
        }
        return JS_STEP_DONE;
}

static const JSTrampStepDef media_task_def = {
    sizeof(MediaTask), media_task_step, NULL, 0,
    .visit = media_task_visit,
    .algorithm = "HTML §4.8.11 the media element event task source",
    .steps = MEDIA_TASK_STEPS,
    .host_steps = 1   /* only a queued task calls it */
};

/* Queue a media element task. It is a task and not a microtask, so script that is running, and its microtasks,
   finish before the first event. `events` and `promises` are consumed. */
static void media_queue_task(JSContext *ctx, JSValueConst el, JSValue events, JSValue promises, int action)
{
    JSValueConst argv[4];
    JSValue fn, act;

    DCHECK(g_task_stepid >= 0, "a media element task was queued before §4.8.11 registered its machine");
    /* Made in the running realm, which is the realm the task then runs in. */
    fn = JS_NewCFunction2(ctx, NULL, "mediaElementTask", 4, JS_CFUNC_step, g_task_stepid);
    CHECK(!JS_IsException(fn), "§4.8.11: the media element task's callee could not be allocated");
    act = JS_NewInt32(ctx, action);
    argv[0] = el;
    argv[1] = events;
    argv[2] = promises;
    argv[3] = act;
    JS_EnqueueCallTask(ctx, fn, 4, argv, TASK_SOURCE_MEDIA_ELEMENT_EVENT);
    JS_FreeValue(ctx, fn);
    JS_FreeValue(ctx, events);
    JS_FreeValue(ctx, promises);
    JS_FreeValue(ctx, act);
}

static JSValue media_event_list(JSContext *ctx, const char *const *names, int n)
{
    JSValue arr = JS_NewArray(ctx);
    int i;

    CHECK(!JS_IsException(arr), "§4.8.11: OOM building a queued task's event list");
    for (i = 0; i < n; i++)
        JS_DefinePropertyValueUint32(ctx, arr, (uint32_t)i, JS_NewString(ctx, names[i]), JS_PROP_C_W_E);
    return arr;
}

/* Queue a media element task that fires `name` at `el`. */
static void media_queue_fire(JSContext *ctx, JSValueConst el, const char *name)
{
    media_queue_task(ctx, el, media_event_list(ctx, &name, 1), JS_UNDEFINED, MTA_FIRE);
}

/* Take pending play promises: the list (owned), which is replaced by a new empty one. */
static JSValue media_take_play_promises(JSContext *ctx, JSValueConst st)
{
    JSValue taken = JS_GetPropertyStr(ctx, st, "playPromises");
    JSValue fresh = JS_NewArray(ctx);

    CHECK(!JS_IsException(fresh), "§4.8.11.8: OOM clearing the list of pending play promises");
    JS_SetPropertyStr(ctx, (JSValue)st, "playPromises", fresh);
    return taken;
}

/* §4.8.11.8's notify about playing. */
static void media_notify_playing(JSContext *ctx, JSValueConst el, JSValueConst st)
{
    static const char *const PLAYING[] = { "playing" };

    media_queue_task(ctx, el, media_event_list(ctx, PLAYING, 1), media_take_play_promises(ctx, st),
                     MTA_RESOLVE);
}

static bool media_eligible_for_autoplay(JSContext *ctx, JSValueConst el, JSValueConst st)
{
    /* §4.8.11.7's eligible for autoplay. The sandboxing flag is the element's node document's, which is not
       always the running realm's; a document that no navigation created has an empty flag set (§7.1.5).

       Named residual. Not covered: the "autoplay" permissions policy feature. Next diff builds: the "allowed to
       use" question of core/permissions_policy here. Absence shows as: a video that plays in a cross-origin
       frame with no `allow`. */
    lxb_dom_node_t *node = node_of(el);
    JSContext *dctx = node && node->owner_document
                    ? document_active_realm_of(lxb_dom_interface_node(node->owner_document)) : NULL;

    if (!st_bool(ctx, st, "canAutoplay") || !st_bool(ctx, st, "paused")) return false;
    if (dctx && (document_active_sandbox_flags(dctx) & SANDBOX_AUTOMATIC_FEATURES)) return false;
    return element_attr_present(ctx, el, "autoplay");
}

static void media_set_ready_state(JSContext *ctx, JSValueConst el, JSValueConst st, int to)
{
    int from = st_int(ctx, st, "readyState");

    DCHECK(st_int(ctx, st, "networkState") != NETWORK_EMPTY,
           "§4.8.11.7's ready state transition ran on an element whose networkState is NETWORK_EMPTY — such an "
           "element is always in HAVE_NOTHING and has no transition to report");
    if (to == from) return;
    st_set_int(ctx, st, "readyState", to);

    if (from == HAVE_NOTHING && to == HAVE_METADATA) {
        media_queue_fire(ctx, el, "loadedmetadata");
        return;
    }
    if (from == HAVE_METADATA && to >= HAVE_CURRENT_DATA) {
        /* the first time since load() */
        if (!st_bool(ctx, st, "loadedData")) {
            st_set_bool(ctx, st, "loadedData", true);
            media_queue_fire(ctx, el, "loadeddata");
        }
    }
    if (from >= HAVE_FUTURE_DATA && to <= HAVE_CURRENT_DATA) {
        /* It was potentially playing. */
        if (!st_bool(ctx, st, "paused")) {
            media_queue_fire(ctx, el, "timeupdate");
            media_queue_fire(ctx, el, "waiting");
        }
        return;
    }
    if (from <= HAVE_CURRENT_DATA && to >= HAVE_FUTURE_DATA) {
        media_queue_fire(ctx, el, "canplay");
        if (!st_bool(ctx, st, "paused")) media_notify_playing(ctx, el, st);
    }
    if (to == HAVE_ENOUGH_DATA) {
        media_queue_fire(ctx, el, "canplaythrough");
        if (media_eligible_for_autoplay(ctx, el, st)) {
            /* The user agent may autoplay here, and does, so that the page's `play` handler runs. */
            st_set_bool(ctx, st, "paused", false);
            st_set_bool(ctx, st, "showPoster", false);
            media_queue_fire(ctx, el, "play");
            media_notify_playing(ctx, el, st);
        }
    }
}

/* §4.8.11.5's resource selection algorithm, from step 4: media_invoke_selection runs steps 1 and 2 and queues this
   as the microtask of step 3.

   Step 14 has one list of steps per mode, so a citation names the mode. A failed load ends at the mode's own
   label: object and attribute mode run the dedicated media source failure steps at the media element, and children
   mode fires `error` at the `source` and looks for the next candidate, leaving the element's `error` null. */

/* Named residual. Not covered: the delaying-the-load-event flag, set in step 4 and children mode step 24 and
   cleared by steps 11 and 20 and by the failure steps. Next diff builds: a document_load_event_delay_raise
   token on the state record. Absence shows as: a document that reaches `load` while a media element is
   selecting its resource. */
enum { MEDIA_MODE_NONE = 0, MEDIA_MODE_OBJECT, MEDIA_MODE_ATTRIBUTE, MEDIA_MODE_CHILDREN };

typedef struct {
    JSStepHdr hdr;
    JSValue   over;   /* the resource the fork is asked about (owned) */
    /* §4.8.11.5's candidate, and the node before its pointer. Both are raw nodes: the tree a parked flow names
       is its own through the DOM delta. The pointer is held as this one end because an insertion at it, and the
       removal of the node after it, leave this end alone; the other end is read when it is asked for
       (media_pointer_after). NULL is the start of the list. The two differ once the search has passed a child
       that is no `source`. */
    lxb_dom_node_t *candidate;
    lxb_dom_node_t *before;
    /* The `src` of the element or the candidate as the attribute answers it: JS_NULL, a string or an unknown.
       JS_UNDEFINED outside the steps that read it (owned). */
    JSValue   src;
    /* The predicate being asked, held because the ask can fork and both sides ask again; else JS_UNDEFINED (owned). */
    JSValue   pred;
    uint8_t   ask;    /* a MEDIA_ASK_* */
    uint8_t   mode;
} MediaSelect;

/* The questions the resource steps ask of an attribute, in children mode's order; attribute mode asks the first
   and the third. Each is a boolean through step_tobool_run, so an unknown value forks. */
enum { MEDIA_ASK_SRC = 0, MEDIA_ASK_MEDIA, MEDIA_ASK_URL, MEDIA_ASK_TYPE, MEDIA_ASK_N };
static const char *const MEDIA_ASK_OP[MEDIA_ASK_N] = {
    "HTML §4.8.11.5 Loading the media resource — the src attribute is present and its value is not the empty "
    "string",
    "HTML §4.8.11.5 Loading the media resource — the candidate's media attribute matches the environment",
    "HTML §4.8.11.5 Loading the media resource — urlRecord is not failure",
    "HTML §4.8.11.5 Loading the media resource — the candidate's type is not one the user agent knows it cannot "
    "render",
};

/* A stage may end only where the spec ends a synchronous section or awaits: the page's `loadstart` listener
   runs in between two rests, and must not between step 9 and the read of the same attribute. MS_ATTRIBUTE and
   MS_CANDIDATE are reached by STEP_JUMP inside a section and never rested at. They are stages so that a fork at
   one of their asks re-enters after the `loadstart` was queued. */
#define MEDIA_SELECT_STAGES(X) \
    X(MS_ENTRY,      "HTML §4.8.11.5 the resource selection algorithm's ENTRY — ONE O(1) dispatch onto step 4 " \
                     "for an invocation and onto step 14's children mode step 24 for a resumption of the " \
                     "waiting step; it performs no step of the algorithm itself") \
    X(MS_SELECT,     "HTML §4.8.11.5 steps 4-13 and step 14's object mode step 1 (the mode, the candidate, " \
                     "step 11's otherwise, NETWORK_LOADING, the queued loadstart, and object mode's currentSrc)") \
    X(MS_ATTRIBUTE,  "HTML §4.8.11.5 step 14's attribute mode steps 1-3, to its \"end the synchronous section\" " \
                     "(whether the src attribute's value is the empty string, whether urlRecord is failure, and " \
                     "currentSrc)") \
    X(MS_CANDIDATE,  "HTML §4.8.11.5 step 14's children mode steps 2-7, \"Process candidate\" (the candidate's " \
                     "src, media and type attributes, whether urlRecord is failure, and currentSrc)") \
    X(MS_FETCH,      "HTML §4.8.11.5 step 14's resource fetch algorithm and media data processing steps " \
                     "(whether the resource is usable)") \
    X(MS_FAILED_SRC, "HTML §4.8.11.5 step 14's failed with media provider / failed with attribute step") \
    X(MS_FAILED_EL,  "HTML §4.8.11.5 step 14's failed with elements step") \
    X(MS_RESELECT,   "HTML §4.8.11.5 step 14's children mode steps 12-20, its SECOND synchronous section " \
                     "(forget the media-resource-specific tracks, find next candidate, the search loop, and " \
                     "the waiting step)") \
    X(MS_WAKE,       "HTML §4.8.11.5 step 14's children mode steps 24-26, its THIRD synchronous section — the " \
                     "one step 23 awaits a stable state for once step 22's \"wait until the node after " \
                     "pointer is a node other than the end of the list\" has ended (the delaying-the-load-" \
                     "event flag back to true, the networkState back to NETWORK_LOADING) and the jump back to " \
                     "the find next candidate step")
enum { MEDIA_SELECT_STAGES(JS_STEP_STAGE_ENUM) };
static const char *const MEDIA_SELECT_STEPS[] = { MEDIA_SELECT_STAGES(JS_STEP_STAGE_LABEL) NULL };

/* This string names the decision in the solver's records. */
#define MEDIA_FETCH_OP "HTML §4.8.11.5 Loading the media resource — the media data processing steps list "\
                       "(is the resource usable)"

static void media_select_visit(JSContext *ctx, void *stp, JSStepVisit *v)
{
    MediaSelect *s = stp;

    v->val(ctx, &s->over);
    v->val(ctx, &s->src);
    v->val(ctx, &s->pred);
}

/* Take the pending play promises and queue the dedicated media source failure steps with them. */
static void media_failure(JSContext *ctx, JSValueConst el, JSValueConst st)
{
    static const char *const ERROR_EV[] = { "error" };

    media_queue_task(ctx, el, media_event_list(ctx, ERROR_EV, 1), media_take_play_promises(ctx, st),
                     MTA_FAILURE);
}

/* Steps 6 to 11: the mode, and children mode's first candidate. MEDIA_MODE_NONE is step 11's "otherwise". */
static int media_select_mode(JSContext *ctx, JSValueConst el, JSValueConst st, lxb_dom_node_t **candidate)
{
    JSValue obj = JS_GetPropertyStr(ctx, st, "srcObject");
    bool has_object = !JS_IsNull(obj) && !JS_IsUndefined(obj);

    JS_FreeValue(ctx, obj);
    *candidate = NULL;                                                          /* step 7 */
    if (has_object) return MEDIA_MODE_OBJECT;                                   /* step 8 */
    /* Step 9 asks whether `src` is present; an empty one fails later, after `loadstart`. */
    if (element_attr_present(ctx, el, "src")) return MEDIA_MODE_ATTRIBUTE;
    /* Step 10. A `source` that names nothing usable is still the candidate, and fails at its own step. */
    *candidate = media_first_source(lxb_dom_interface_node(element_of_value(el)));
    if (*candidate) return MEDIA_MODE_CHILDREN;
    return MEDIA_MODE_NONE;                                                     /* step 11 */
}

/* The node after children mode's pointer, or NULL for the end of the list. */
static lxb_dom_node_t *media_pointer_after(const MediaSelect *s, const lxb_dom_node_t *parent)
{
    DCHECK(parent != NULL, "§4.8.11.5's pointer was asked for its node-after with no media element to be a "
                           "position inside");
    return s->before ? s->before->next : parent->first_child;
}

/* The update rule of children mode step 1 that this engine does not perform: when the node before the pointer
   is removed, the pointer keeps its place, which only the DOM mutation code could tell. In release the pointer
   moves to the end of the list, which leads to the waiting step. A macro, so that the abort names the stage. */
#define MEDIA_POINTER_RESOLVE(s_, parent_) do {                                                          \
        MediaSelect *mpr_s_ = (s_);                                                                      \
        lxb_dom_node_t *mpr_p_ = (parent_);                                                              \
                                                                                                         \
        if (mpr_s_->before != NULL && mpr_s_->before->parent != mpr_p_) {                                 \
            DFAIL("§4.8.11.5 step 14's children mode step 1's pointer had the node BEFORE it removed from " \
                  "the media element while this algorithm was at a rest point, and step 1's third update "  \
                  "rule — \"if the node before pointer is removed, let pointer be the point between the "   \
                  "node after pointer and the node before the node after pointer\" — needs the node that "  \
                  "was AFTER pointer at the instant of the removal, which is a fact only the DOM mutation "  \
                  "chokepoint holds. Build the pointer as a position that chokepoint maintains, the way "    \
                  "core/dom/element.c's tree-steps cursor is maintained, and delete this");                 \
            mpr_s_->before = mpr_p_->last_child;                                                          \
        }                                                                                                \
    } while (0)

/* HTML §2.3.10 "Media queries": whether the value of a `media` attribute matches the environment. An empty
   value is an empty query list, which matches. */
static bool media_matches_environment(JSContext *ctx, const char *text)
{
    MediaQuerySet *set = media_query_parse(text);
    bool yes;

    DCHECK(set != NULL,
           "media_query_parse answered NULL for a `source` element's `media` attribute. MQ4 §3.1's "
           "forward-compatible rule replaces a query that does not match the grammar with `not all`, so a list "
           "parse has no failure to report and media_query.h states it is never null for non-null input");
    yes = media_query_matches_now(ctx, set);
    media_query_free(set);
    return yes;
}

/* Whether the device might render `type` (§4.8.11.3). */
static bool media_type_renderable(JSContext *ctx, const char *type)
{
    (void)ctx;
    return device_can_play(type)[0] != 0;
}

/* The predicate `test` over the attribute value `v` (borrowed). For an unknown it is the value derived by `op`,
   whose example is the test of its example (owned). */
static JSValue media_value_pred(JSContext *ctx, JSValueConst v, const char *op,
                                bool (*test)(JSContext *ctx, const char *bytes))
{
    JSValue bytes = concolic_is(v) ? concolic_example_string(ctx, v) : JS_DupValue(ctx, v);
    JSValue answer = JS_UNDEFINED;

    DCHECK(concolic_is(v) || JS_IsString(v),
           "§4.8.11.5 asked a predicate of an attribute value that is neither a string nor unknown input — the "
           "attribute chokepoint answers one of those for a present attribute, and absence is the caller's arm");
    if (JS_IsString(bytes)) {
        const char *c = JS_ToCString(ctx, bytes);

        CHECK(c != NULL, "§4.8.11.5: OOM reading an attribute value's bytes");
        answer = JS_NewBool(ctx, test(ctx, c));
        JS_FreeCString(ctx, c);
    }
    JS_FreeValue(ctx, bytes);
    if (!concolic_is(v)) return answer;
    return concolic_builtin_hook(ctx, v, op, answer);   /* takes `answer` */
}

/* HTML §2.4.2 "Parsing URLs": encoding-parse the attribute value `v` (borrowed) relative to `node`'s document.
   Answers whether it is no failure, or with `serialize` its serialization, which is asked only of a parse that
   succeeded. An unknown `v` gives the values that `URL.canParse(v, base)` and `new URL(v, base).href` give, so
   a page's own check asks the same question (owned).

   Named residual. Not covered: the document the element was in when its `src` was last written. Next diff builds:
   that document recorded by the attribute change steps. Absence shows as: an element moved to a document with
   another base URL before its resource selection runs loading from the new base. */
static JSValue media_url_parse(JSContext *ctx, const lxb_dom_node_t *node, JSValueConst v, bool serialize)
{
    const char *base = document_base_url_of(node->owner_document);
    UrlRecord u;
    const char *c;
    size_t len = 0;
    bool parsed;
    JSValue r;

    if (concolic_is(v)) {
        JSValueConst argv[2] = { v, JS_UNDEFINED };
        JSValue bv = JS_UNDEFINED;
        int argc = 1;

        if (base && *base) {
            bv = JS_NewString(ctx, base);
            CHECK(!JS_IsException(bv), "§4.8.11.5: OOM spelling the document base URL");
            argv[1] = bv;
            argc = 2;
        }
        if (serialize) {
            JSValue rec = url_construct_unknown(ctx, argc, argv);

            CHECK(!JS_IsException(rec), "§4.8.11.5: OOM composing an unknown src's URL record");
            r = url_serialize_unknown(ctx, rec, false);
            JS_FreeValue(ctx, rec);
        } else {
            r = url_can_parse_unknown(ctx, argc, argv);
        }
        JS_FreeValue(ctx, bv);
        CHECK(!JS_IsException(r), "§4.8.11.5: OOM deriving an unknown src's URL parse");
        return r;
    }
    DCHECK(JS_IsString(v), "§4.8.11.5 encoding-parses a src attribute that is not present — absence is "
                           "decided before the parse, by attribute mode's mode choice and process candidate");
    c = JS_ToCStringLen(ctx, &len, v);
    CHECK(c != NULL, "§4.8.11.5: OOM reading a src attribute's bytes");
    parsed = html_encoding_parse_url_of(node->owner_document, c, len, &u);
    JS_FreeCString(ctx, c);
    if (serialize) {
        char *ser;

        DCHECK(parsed, "§4.8.11.5 serialized a urlRecord that is failure — the serialization is asked only "
                       "after the ask that urlRecord is not failure held, and nothing between can change it");
        ser = parsed ? url_serialize(&u, false) : NULL;
        CHECK(!parsed || ser != NULL, "§4.8.11.5: OOM serializing urlRecord");
        r = JS_NewString(ctx, ser ? ser : "");
        free(ser);
    } else {
        r = JS_NewBool(ctx, parsed);
    }
    url_record_free(&u);   /* a failed parse leaves a partial record */
    return r;
}

/* Ask `s->pred` as MEDIA_ASK_OP[s->ask]. Returns 0 with the answer in `*holds` and the predicate freed, or the
   fork's code for the caller to return, with the predicate held. */
static int media_ask(JSContext *ctx, MediaSelect *s, int *holds)
{
    int rc;

    DCHECK(s->ask < MEDIA_ASK_N && !JS_IsUndefined(s->pred),
           "§4.8.11.5 asked a resource step with no predicate minted, or at an ask it does not have");
    rc = step_tobool_run(ctx, &s->hdr, s->pred, MEDIA_ASK_OP[s->ask], holds);
    if (rc) return rc;
    JS_FreeValue(ctx, s->pred);
    s->pred = JS_UNDEFINED;
    return 0;
}

static void media_forget_src(JSContext *ctx, MediaSelect *s)
{
    JS_FreeValue(ctx, s->src);
    s->src = JS_UNDEFINED;
}

/* Children mode steps 13 to 17, find next candidate and its search loop. True with s->candidate set, or false
   at the waiting step. It does not rest, since the spec runs it in one synchronous section. */
static bool media_find_next_candidate(MediaSelect *s, JSValueConst el)
{
    lxb_dom_node_t *parent = lxb_dom_interface_node(element_of_value(el));
    lxb_dom_node_t *cand;

    DCHECK(s->mode == MEDIA_MODE_CHILDREN,
           "§4.8.11.5 step 14's find next candidate step ran in another mode — the search loop and its pointer "
           "are children mode's and are declared by that mode's step 1");
    cand = NULL;                          /* step 13 */
    for (;;) {
        lxb_dom_node_t *after = media_pointer_after(s, parent);

        /* Step 14. */
        if (after == NULL) return false;
        /* Step 15. */
        if (media_source_is(after)) cand = after;
        /* Step 16. */
        s->before = after;
        /* Step 17. */
        if (cand != NULL) {
            s->candidate = cand;
            return true;
        }
    }
}

/* Children mode steps 18 to 22, waiting. The flow ends here, since only another insertion can end the wait.
   `sourceWait` is all it needs to record: the pointer is at the end of the child list, and the rules of step 1
   keep it there until a node is inserted there. */
static void media_waiting_step(JSContext *ctx, JSValueConst st)
{
    st_set_int(ctx, st, "networkState", NETWORK_NO_SOURCE);   /* step 18 */
    st_set_bool(ctx, st, "showPoster", true);                 /* step 19 */
    st_set_bool(ctx, st, "sourceWait", true);
}

static int media_select_step(JSContext *ctx, void *stp, JSValue cb_result, JSValue **out_cb, int *out_argc)
{
    MediaSelect *s = stp;
    JSValueConst el = step_arg(&s->hdr, 0);
    JSValue st = media_state(ctx, el);
    int arm = 0, rc;

    JS_FreeValue(ctx, cb_result);
    (void)out_cb; (void)out_argc;

    STEP_DISPATCH(MEDIA_SELECT_STAGES, s->hdr.stage, s->hdr.def->algorithm, JS_STEP_ABRUPT);

    /* The entry only tells an invocation, which begins at step 4, from the end of a wait, which begins at
       children mode step 24. The caller says which by an argument, since the element's state has moved on when
       this microtask runs. */
    STEP_ARM(MS_ENTRY); {
        JSValueConst resume = step_arg(&s->hdr, 1);

        /* First, since the teardown frees what the state holds. */
        s->over = JS_UNDEFINED;
        s->src = JS_UNDEFINED;
        s->pred = JS_UNDEFINED;
        s->ask = MEDIA_ASK_SRC;
        s->candidate = NULL;
        s->before = NULL;
        s->mode = MEDIA_MODE_NONE;
        if (JS_IsUndefined(resume)) {
            STEP_GOTO(s->hdr.stage, MS_SELECT, NULL);
            STEP_JUMP(MS_SELECT);
        }
        /* The mode is carried over the wait: a `src` attribute that the page added meanwhile does not change it. */
        s->mode = MEDIA_MODE_CHILDREN;
        s->before = node_of(resume);
        DCHECK(JS_IsNull(resume) || s->before != NULL,
               "§4.8.11.5's resumption was handed a `pointer` that is not a node wrapper. "
               "media_resume_selection is the only site that mints one, and it passes either JS_NULL for the "
               "standard's start-of-the-list node or the wrapper of the node BEFORE pointer");
        STEP_GOTO(s->hdr.stage, MS_WAKE, NULL);
        STEP_JUMP(MS_WAKE);
    }

    STEP_ARM(MS_SELECT); {
        /* Step 5. */
        realm_awaits(ctx, "HTMLMediaElement.prototype.textTracks",
                     "HTML §4.8.11.5 step 5 must POPULATE THE LIST OF PENDING TEXT TRACKS when the media "
                     "element's blocked-on-parser flag is false — write that step here");
        s->mode = (uint8_t)media_select_mode(ctx, el, st, &s->candidate);
        if (s->mode == MEDIA_MODE_NONE) {
            /* Step 11: no `loadstart`. */
            st_set_int(ctx, st, "networkState", NETWORK_EMPTY);
            JS_FreeValue(ctx, st);
            return JS_STEP_DONE;
        }
        /* Steps 12 and 13. */
        st_set_int(ctx, st, "networkState", NETWORK_LOADING);
        media_queue_fire(ctx, el, "loadstart");
        if (s->mode == MEDIA_MODE_CHILDREN) {
            /* Children mode step 1. */
            s->before = s->candidate;
            s->ask = MEDIA_ASK_SRC;
            STEP_GOTO(s->hdr.stage, MS_CANDIDATE, NULL);
            STEP_JUMP(MS_CANDIDATE);
        }
        if (s->mode == MEDIA_MODE_ATTRIBUTE) {
            s->src = element_attr_get_value(ctx, el, "src");
            DCHECK(!JS_IsNull(s->src) && !JS_IsException(s->src),
                   "§4.8.11.5 is in attribute mode on an element with no `src` attribute — step 9 chooses "
                   "that mode from the attribute's presence, and no step between the two ends the "
                   "synchronous section, so nothing can have removed it");
            s->ask = MEDIA_ASK_SRC;
            STEP_GOTO(s->hdr.stage, MS_ATTRIBUTE, NULL);
            STEP_JUMP(MS_ATTRIBUTE);
        }
        /* Object mode step 1. */
        JS_SetPropertyStr(ctx, st, "currentSrc", JS_NewString(ctx, ""));
        s->over = media_resource_value(ctx, st);
        STEP_GOTO(s->hdr.stage, MS_FETCH, NULL);
        JS_FreeValue(ctx, st);
        return JS_STEP_YIELD;   /* the end of the synchronous section */
    }

    STEP_ARM(MS_ATTRIBUTE); {
        int holds;

        DCHECK(s->mode == MEDIA_MODE_ATTRIBUTE && !JS_IsNull(s->src) && !JS_IsUndefined(s->src),
               "§4.8.11.5's attribute mode steps ran without attribute mode's `src` value in hand");
        if (s->ask == MEDIA_ASK_SRC) {
            /* Attribute mode step 1. Only the empty string is false, so the value is its own predicate. */
            if (JS_IsUndefined(s->pred)) s->pred = JS_DupValue(ctx, s->src);
            if ((rc = media_ask(ctx, s, &holds))) { JS_FreeValue(ctx, st); return rc; }
            if (!holds) {
                media_forget_src(ctx, s);
                STEP_GOTO(s->hdr.stage, MS_FAILED_SRC, NULL);
                JS_FreeValue(ctx, st);
                return JS_STEP_YIELD;
            }
            s->ask = MEDIA_ASK_URL;
        }
        DCHECK(s->ask == MEDIA_ASK_URL, "§4.8.11.5's attribute mode stands at an ask it does not make");
        /* Step 2. */
        if (JS_IsUndefined(s->pred))
            s->pred = media_url_parse(ctx, lxb_dom_interface_node(element_of_value(el)), s->src, false);
        if ((rc = media_ask(ctx, s, &holds))) { JS_FreeValue(ctx, st); return rc; }
        if (holds) {
            /* Step 3. */
            JS_SetPropertyStr(ctx, st, "currentSrc",
                              media_url_parse(ctx, lxb_dom_interface_node(element_of_value(el)), s->src, true));
            s->over = media_resource_value(ctx, st);
        }
        media_forget_src(ctx, s);
        /* Steps 5 and 6. */
        STEP_GOTO(s->hdr.stage, holds ? MS_FETCH : MS_FAILED_SRC, NULL);
        JS_FreeValue(ctx, st);
        return JS_STEP_YIELD;   /* step 4, the end of the synchronous section */
    }

    /* Children mode steps 2 to 8, process candidate. */
    STEP_ARM(MS_CANDIDATE); {
        JSValue cand, attr;
        int holds;

        DCHECK(s->mode == MEDIA_MODE_CHILDREN, "§4.8.11.5's process candidate step ran in another mode");
        DCHECK(media_source_is(s->candidate),
               "§4.8.11.5's process candidate step was entered with something that is not a `source` element — "
               "step 10 and the find next candidate step are the only two writers of the candidate");
        cand = element_wrap(ctx, lxb_dom_interface_element(s->candidate));
        for (;;) {
            if (JS_IsUndefined(s->pred)) {
                switch (s->ask) {
                case MEDIA_ASK_SRC:
                    /* Step 2. An absent `src` reads as JS_NULL, which is false as the empty string is. */
                    DCHECK(JS_IsUndefined(s->src), "§4.8.11.5's process candidate began holding the previous "
                                                   "candidate's src — every exit from it releases the value");
                    s->src = element_attr_get_value(ctx, cand, "src");
                    CHECK(!JS_IsException(s->src), "§4.8.11.5: OOM reading a candidate's src attribute");
                    s->pred = JS_DupValue(ctx, s->src);
                    break;
                case MEDIA_ASK_MEDIA:
                    /* Step 3. */
                    attr = element_attr_get_value(ctx, cand, "media");
                    s->pred = JS_IsNull(attr) ? JS_TRUE
                            : media_value_pred(ctx, attr, "HTML §2.3.10 Media queries matches the environment",
                                               media_matches_environment);
                    JS_FreeValue(ctx, attr);
                    break;
                case MEDIA_ASK_URL:
                    /* Steps 4 and 5. */
                    s->pred = media_url_parse(ctx, s->candidate, s->src, false);
                    break;
                default:
                    /* Step 6. */
                    DCHECK(s->ask == MEDIA_ASK_TYPE, "§4.8.11.5's process candidate stands at an ask it does "
                                                     "not make");
                    attr = element_attr_get_value(ctx, cand, "type");
                    s->pred = JS_IsNull(attr) ? JS_TRUE
                            : media_value_pred(ctx, attr, "HTML §4.8.11.3 Location of the media resource "
                                               "a type the user agent can render", media_type_renderable);
                    JS_FreeValue(ctx, attr);
                    break;
                }
            }
            if ((rc = media_ask(ctx, s, &holds))) {
                JS_FreeValue(ctx, cand);
                JS_FreeValue(ctx, st);
                return rc;
            }
            if (!holds) {
                JS_FreeValue(ctx, cand);
                media_forget_src(ctx, s);
                STEP_GOTO(s->hdr.stage, MS_FAILED_EL, NULL);
                JS_FreeValue(ctx, st);
                return JS_STEP_YIELD;
            }
            if (s->ask == MEDIA_ASK_TYPE) break;
            s->ask++;
        }
        JS_FreeValue(ctx, cand);
        /* Step 7. */
        JS_SetPropertyStr(ctx, st, "currentSrc", media_url_parse(ctx, s->candidate, s->src, true));
        media_forget_src(ctx, s);
        s->over = media_resource_value(ctx, st);
        STEP_GOTO(s->hdr.stage, MS_FETCH, NULL);
        JS_FreeValue(ctx, st);
        return JS_STEP_YIELD;   /* step 8, the end of the synchronous section */
    }

    STEP_ARM(MS_FETCH);
        /* Whether the bytes at this address can be played. */
        if (concolic_is(s->over)) {
            rc = step_fork_run(ctx, &s->hdr, s->over, MEDIA_FETCH_OP, 2, JS_OUTCOME_REAL_UNSTATED, &arm);
            if (rc) { JS_FreeValue(ctx, st); return rc; }
        }
        JS_FreeValue(ctx, s->over);
        s->over = JS_UNDEFINED;
        if (arm != 0) {
            STEP_GOTO(s->hdr.stage, s->mode == MEDIA_MODE_CHILDREN ? MS_FAILED_EL : MS_FAILED_SRC, NULL);
            JS_FreeValue(ctx, st);
            return JS_STEP_YIELD;
        }
        /* The media data processing steps, for a device that holds the whole resource: the duration is known
           and the ready state goes up to HAVE_ENOUGH_DATA.

           Named residual. Not covered: the default playback start position. Once the metadata is known the spec
           seeks to it and sets it back to zero; here it stays. Next diff builds: that seek. Absence shows as:
           `currentTime` still answering a value set before the load after a later one was set. */
        realm_awaits(ctx, "HTMLMediaElement.prototype.audioTracks",
                     "HTML §4.8.11.5's media data processing steps must create an AudioTrack and a VideoTrack "
                     "for the tracks the resource is found to have, update the element's AudioTrackList and "
                     "VideoTrackList, and fire `addtrack` at each — write those steps here");
        st_set_num(ctx, st, "current", 0);
        st_set_num(ctx, st, "official", 0);
        st_set_num(ctx, st, "duration", DEVICE_DURATION);
        st_set_int(ctx, st, "networkState", NETWORK_IDLE);
        media_queue_fire(ctx, el, "durationchange");
        media_set_ready_state(ctx, el, st, HAVE_METADATA);
        media_set_ready_state(ctx, el, st, HAVE_ENOUGH_DATA);
        media_queue_fire(ctx, el, "suspend");
        JS_FreeValue(ctx, st);
        return JS_STEP_DONE;

    STEP_ARM(MS_FAILED_SRC);
        DCHECK(s->mode == MEDIA_MODE_OBJECT || s->mode == MEDIA_MODE_ATTRIBUTE,
               "§4.8.11.5's failed with attribute step was reached in children mode — children mode fails at "
               "its own label, which fires at the `source` element and never touches `error`");
        /* Failed with media provider, failed with attribute. The algorithm has nothing left to do after the
           task, so it does not wait for it. */
        media_failure(ctx, el, st);
        JS_FreeValue(ctx, st);
        return JS_STEP_DONE;

    STEP_ARM(MS_FAILED_EL); {
        JSValue cand;

        DCHECK(media_source_is(s->candidate),
               "§4.8.11.5's failed with elements step has no `source` element to fire at");
        /* Failed with elements: `error` at the candidate alone. */
        cand = element_wrap(ctx, lxb_dom_interface_element(s->candidate));
        media_queue_fire(ctx, cand, "error");
        JS_FreeValue(ctx, cand);
        STEP_GOTO(s->hdr.stage, MS_RESELECT, NULL);
        JS_FreeValue(ctx, st);
        return JS_STEP_YIELD;   /* step 11, await a stable state */
    }

    STEP_ARM(MS_RESELECT); {
        /* Step 12. */
        realm_awaits(ctx, "HTMLMediaElement.prototype.textTracks",
                     "HTML §4.8.11.5 step 14's children mode step 12 must FORGET the media element's "
                     "media-resource-specific tracks before it looks for the next candidate — write that "
                     "step here");
        /* The `error` listener may have changed the children. */
        MEDIA_POINTER_RESOLVE(s, lxb_dom_interface_node(element_of_value(el)));
        if (!media_find_next_candidate(s, el)) {
            media_waiting_step(ctx, st);
            JS_FreeValue(ctx, st);
            return JS_STEP_DONE;
        }
        s->ask = MEDIA_ASK_SRC;
        STEP_GOTO(s->hdr.stage, MS_CANDIDATE, NULL);
        STEP_JUMP(MS_CANDIDATE);
    }

    /* Children mode steps 24 to 26, once the wait has ended. The mode and the pointer were carried here as
       arguments, since the page may have changed the element meanwhile. */
    STEP_ARM(MS_WAKE); {
        /* Step 25. */
        st_set_int(ctx, st, "networkState", NETWORK_LOADING);
        MEDIA_POINTER_RESOLVE(s, lxb_dom_interface_node(element_of_value(el)));
        /* Step 26, back to step 13. */
        if (!media_find_next_candidate(s, el)) {
            /* The inserted node was no usable `source`: wait again. */
            media_waiting_step(ctx, st);
            JS_FreeValue(ctx, st);
            return JS_STEP_DONE;
        }
        s->ask = MEDIA_ASK_SRC;
        STEP_GOTO(s->hdr.stage, MS_CANDIDATE, NULL);
        STEP_JUMP(MS_CANDIDATE);
    }
}

static const JSTrampStepDef media_select_def = {
    sizeof(MediaSelect), media_select_step, NULL, 0,
    .visit = media_select_visit,
    .algorithm = "HTML §4.8.11.5 the resource selection algorithm",
    .steps = MEDIA_SELECT_STEPS
};

/* Invoke the resource selection algorithm. Steps 1 and 2 run at once, so of two `source` children inserted
   together only the first finds NETWORK_EMPTY and starts it. The rest is a microtask: step 3 awaits a stable
   state, which §8.1.7.3 defines as one. */
static void media_invoke_selection(JSContext *ctx, JSValueConst el)
{
    JSValueConst argv[2];
    JSValue fn, st = media_state(ctx, el);

    DCHECK(g_select_stepid >= 0, "§4.8.11.5 was invoked before its machine was registered");
    st_set_int(ctx, st, "networkState", NETWORK_NO_SOURCE);   /* step 1 */
    st_set_bool(ctx, st, "showPoster", true);                 /* step 2 */
    /* A new run is not the one that was waiting. */
    st_set_bool(ctx, st, "sourceWait", false);
    JS_FreeValue(ctx, st);
    fn = JS_NewCFunction2(ctx, NULL, "mediaResourceSelection", 2, JS_CFUNC_step, g_select_stepid);
    CHECK(!JS_IsException(fn), "§4.8.11.5: the resource selection task's callee could not be allocated");
    /* JS_UNDEFINED in the second argument marks an invocation. */
    argv[0] = el;
    argv[1] = JS_UNDEFINED;
    JS_EnqueueCallJob(ctx, fn, 2, argv);
    JS_FreeValue(ctx, fn);
}

/* Children mode step 23: the wait has ended, and the same algorithm goes on in a microtask. `before` is the
   node before the pointer when the insertion landed, NULL for the start of the list; the microtask would find
   another last child. */
static void media_resume_selection(JSContext *ctx, JSValueConst el, lxb_dom_node_t *before)
{
    JSValueConst argv[2];
    JSValue fn, ptr;

    DCHECK(g_select_stepid >= 0, "§4.8.11.5 was resumed before its machine was registered");
    ptr = node_wrap(ctx, before);   /* JS_NULL for the start of the list */
    CHECK(!JS_IsException(ptr), "§4.8.11.5: OOM wrapping the node before children mode's pointer");
    fn = JS_NewCFunction2(ctx, NULL, "mediaResourceSelection", 2, JS_CFUNC_step, g_select_stepid);
    CHECK(!JS_IsException(fn), "§4.8.11.5: the resource selection resumption's callee could not be allocated");
    argv[0] = el;
    argv[1] = ptr;
    JS_EnqueueCallJob(ctx, fn, 2, argv);
    JS_FreeValue(ctx, fn);
    JS_FreeValue(ctx, ptr);
}

/* §4.8.11.5's media element load algorithm. */
static void media_load_algorithm(JSContext *ctx, JSValueConst el, JSValueConst st)
{
    int network = st_int(ctx, st, "networkState");

    /* An element that was fetching. */
    if (network == NETWORK_LOADING || network == NETWORK_IDLE)
        media_queue_fire(ctx, el, "abort");
    if (network != NETWORK_EMPTY) {
        media_queue_fire(ctx, el, "emptied");
        realm_awaits(ctx, "HTMLMediaElement.prototype.textTracks",
                     "HTML §4.8.11.5 step 6.4 must FORGET the media element's media-resource-specific tracks — "
                     "remove them from the list of text tracks and empty the AudioTrackList and "
                     "VideoTrackList — write that step here");
        if (st_int(ctx, st, "readyState") != HAVE_NOTHING)
            st_set_int(ctx, st, "readyState", HAVE_NOTHING);
        if (!st_bool(ctx, st, "paused")) {
            static const char *const NONE[] = { "" };

            st_set_bool(ctx, st, "paused", true);
            /* Reject the pending play promises, with no event. */
            media_queue_task(ctx, el, media_event_list(ctx, NONE, 0), media_take_play_promises(ctx, st),
                             MTA_REJECT_ABORT);
        }
        if (st_bool(ctx, st, "seeking")) st_set_bool(ctx, st, "seeking", false);
        if (st_num(ctx, st, "current") != 0 || st_num(ctx, st, "official") != 0) {
            st_set_num(ctx, st, "current", 0);
            st_set_num(ctx, st, "official", 0);
            media_queue_fire(ctx, el, "timeupdate");
        }
        st_set_num(ctx, st, "timelineOffset", NAN);
        /* No `durationchange` for this one, as the spec says. */
        st_set_num(ctx, st, "duration", NAN);
    }
    st_set_num(ctx, st, "rate", st_num(ctx, st, "defaultRate"));
    JS_SetPropertyStr(ctx, (JSValue)st, "error", JS_NULL);
    st_set_bool(ctx, st, "canAutoplay", true);
    st_set_bool(ctx, st, "loadedData", false);
    media_invoke_selection(ctx, el);
}

/* §4.8.11.2: setting or changing `src` runs the media element load algorithm, and removing it does not. Called
   from element.c's attribute change steps, so every way to write the attribute reaches it. `val` is the new
   value, NULL for a removal. */
void media_element_attr_changed(JSContext *ctx, lxb_dom_element_t *el, const char *ns, const char *local,
                                const char *val)
{
    JSValue wrap, st;

    if (!media_is_node(lxb_dom_interface_node(el))) return;
    if (ns != NULL || !local || strcmp(local, "src")) return;
    if (!val) return;                    /* removed */
    DCHECK(g_ready, "a media element's `src` changed before §4.8.11 was declared — the load algorithm it must "
                    "invoke lives on a state record this agent has no key for");
    wrap = node_wrap(ctx, lxb_dom_interface_node(el));
    st = media_state(ctx, wrap);
    media_load_algorithm(ctx, wrap, st);
    JS_FreeValue(ctx, st);
    JS_FreeValue(ctx, wrap);
}

/* §4.8.11.2 for the elements a parse created: one with a `src` attribute, even an empty one, starts the
   resource selection algorithm, and so does one with a `source` child (§4.8.2's insertion steps, which the
   parser does not reach). The spec says created and not inserted. The parser has no hook per token, so this
   walks the tree at the end of the parse, shadow trees included. It makes a wrapper only for such an element,
   and each start is a microtask. */
void media_element_parsed(JSContext *ctx, lxb_dom_node_t *root)
{
    lxb_dom_node_t *n;

    DCHECK(root != NULL, "§4.8.11.2's created-with-a-src walk was given no tree to walk");
    DCHECK(g_ready, "a parsed tree reached §4.8.11.2 before media_element_declare ran");
    for (n = root; n; n = shadow_root_next_in_shadow_including(ctx, n, root)) {
        JSValue wrap;

        if (!media_is_node(n)) continue;
        if (!lxb_dom_element_has_attribute(lxb_dom_interface_element(n), (const lxb_char_t *)"src", 3) &&
            !media_first_source(n))
            continue;
        wrap = node_wrap(ctx, n);
        media_invoke_selection(ctx, wrap);
        JS_FreeValue(ctx, wrap);
    }
}

/* §4.8.2 "The source element"'s insertion steps for a media element parent; the `picture` parent is
   html_image.c's. Called from element.c's insertion steps, in the inserted node's realm. */
void media_element_source_inserted(JSContext *ctx, lxb_dom_element_t *el)
{
    lxb_dom_node_t *parent;
    JSValue wrap, st;
    bool has_src;

    if (!media_source_is(lxb_dom_interface_node(el))) return;
    parent = lxb_dom_interface_node(el)->parent;                       /* step 1 */
    if (!media_is_node(parent)) return;
    DCHECK(g_ready, "a `source` was inserted into a media element before §4.8.11 was declared");
    wrap = node_wrap(ctx, parent);
    st = media_state(ctx, wrap);
    has_src = element_attr_present(ctx, wrap, "src");
    /* Step 2. */
    if (!has_src && st_int(ctx, st, "networkState") == NETWORK_EMPTY) {
        media_invoke_selection(ctx, wrap);
    } else if (st_bool(ctx, st, "sourceWait")) {
        /* A media element that waits at children mode step 22. Its pointer is at the end of the child list, so
           only a node inserted as the last child ends the wait. The flag is cleared here and not in the
           microtask, or a second `source` in the same task would resume the algorithm twice.

           Named residual. Not covered: any node ends the wait, and this runs for a `source` alone. Next diff
           builds: this call from element.c's insertion steps for every child of a media element. Absence shows
           as: `networkState` staying at NETWORK_NO_SOURCE after a `<div>` is appended. */
        lxb_dom_node_t *ins = lxb_dom_interface_node(el);

        if (ins->next == NULL) {
            st_set_bool(ctx, st, "sourceWait", false);
            media_resume_selection(ctx, wrap, ins->prev);
        }
    }
    JS_FreeValue(ctx, st);
    JS_FreeValue(ctx, wrap);
}

/* Which field js_media_get answers. */
enum {
    MG_NETWORK_STATE = 0, MG_READY_STATE, MG_CURRENT_SRC, MG_ERROR, MG_SRC_OBJECT, MG_PAUSED, MG_SEEKING,
    MG_DEFAULT_RATE, MG_RATE, MG_PRESERVES_PITCH, MG_VOLUME, MG_MUTED, MG_ENDED,
};

static JSValue js_media_get(JSContext *ctx, JSValueConst this_val, int magic)
{
    JSValue st = media_state_of(ctx, this_val, "a media element member"), out;

    if (JS_IsException(st)) return st;
    switch (magic) {
    case MG_NETWORK_STATE: out = JS_NewInt32(ctx, st_int(ctx, st, "networkState")); break;
    case MG_READY_STATE:   out = JS_NewInt32(ctx, st_int(ctx, st, "readyState")); break;
    case MG_CURRENT_SRC:   out = JS_GetPropertyStr(ctx, st, "currentSrc"); break;
    case MG_ERROR:         out = JS_GetPropertyStr(ctx, st, "error"); break;
    case MG_SRC_OBJECT:    out = JS_GetPropertyStr(ctx, st, "srcObject"); break;
    case MG_PAUSED:        out = JS_NewBool(ctx, st_bool(ctx, st, "paused")); break;
    case MG_SEEKING:       out = JS_NewBool(ctx, st_bool(ctx, st, "seeking")); break;
    case MG_DEFAULT_RATE:  out = JS_NewFloat64(ctx, st_num(ctx, st, "defaultRate")); break;
    case MG_RATE:          out = JS_NewFloat64(ctx, st_num(ctx, st, "rate")); break;
    case MG_PRESERVES_PITCH: out = JS_NewBool(ctx, st_bool(ctx, st, "preservesPitch")); break;
    case MG_VOLUME:        out = JS_NewFloat64(ctx, st_num(ctx, st, "volume")); break;
    /* §4.8.11.13: the "default" state answers for the content attribute. */
    case MG_MUTED:         out = JS_NewBool(ctx, media_element_flag(ctx, this_val, MEDIA_FLAG_MUTED)); break;
    /* §4.8.11.8's ended playback, false for an unbounded resource. */
    case MG_ENDED:
        out = JS_NewBool(ctx, st_int(ctx, st, "readyState") >= HAVE_METADATA &&
                              st_num(ctx, st, "current") >= st_num(ctx, st, "duration"));
        break;
    default:
        DFAIL("a media element getter was declared with a magic §4.8.11 does not have");
        out = JS_UNDEFINED;
    }
    JS_FreeValue(ctx, st);
    return out;
}

/* §4.8.11.6's `duration`: the device's answer, as the example of an unknown keyed by the resource. A
   conformance host gets the number itself. */
static JSValue js_media_duration(JSContext *ctx, JSValueConst this_val, int magic)
{
    JSValue st = media_state_of(ctx, this_val, "duration"), out;

    (void)magic;
    if (JS_IsException(st)) return st;
    out = JS_NewFloat64(ctx, st_num(ctx, st, "duration"));
    if (st_int(ctx, st, "readyState") >= HAVE_METADATA) {
        char *shape, *src;

        media_source_id(ctx, st, &shape, &src);
        out = concolic_source_wrap(ctx, shape, src, idl_member_types("HTMLMediaElement", "duration"), out);
        free(shape);
        free(src);
    }
    JS_FreeValue(ctx, st);
    return out;
}

/* §4.8.11.6: the default playback start position, unless it is zero. */
static JSValue js_media_current_time(JSContext *ctx, JSValueConst this_val, int magic)
{
    JSValue st = media_state_of(ctx, this_val, "currentTime");
    double start;

    (void)magic;
    if (JS_IsException(st)) return st;
    start = st_num(ctx, st, "defaultStart");
    {
        double out = start != 0 ? start : st_num(ctx, st, "official");
        JS_FreeValue(ctx, st);
        return JS_NewFloat64(ctx, out);
    }
}

/* §4.8.11.9's seek. Every position from zero on is seekable once the metadata is known, and the device has its
   data at once, so nothing is waited for. */
static void media_seek(JSContext *ctx, JSValueConst el, JSValueConst st, double to)
{
    st_set_bool(ctx, st, "showPoster", false);
    if (st_int(ctx, st, "readyState") == HAVE_NOTHING) return;
    st_set_bool(ctx, st, "seeking", true);
    if (to > st_num(ctx, st, "duration")) to = st_num(ctx, st, "duration");
    if (to < 0) to = 0;
    media_queue_fire(ctx, el, "seeking");
    st_set_num(ctx, st, "current", to);
    st_set_num(ctx, st, "official", to);
    st_set_bool(ctx, st, "seeking", false);
    media_queue_fire(ctx, el, "timeupdate");
    media_queue_fire(ctx, el, "seeked");
}

static JSValue js_media_set_current_time(JSContext *ctx, JSValueConst this_val, JSValueConst val, int magic)
{
    JSValue st = media_state_of(ctx, this_val, "currentTime");
    double to = 0;

    (void)magic;
    if (JS_IsException(st)) return st;
    DCHECK(JS_IsNumber(val), "the currentTime setter's value reached the body unconverted — §4.8.11.6 declares "
                             "it a double and the args machine converts it before the body runs");
    JS_ToFloat64(ctx, &to, val);
    if (st_int(ctx, st, "readyState") == HAVE_NOTHING)
        st_set_num(ctx, st, "defaultStart", to);
    else
        media_seek(ctx, this_val, st, to);
    JS_FreeValue(ctx, st);
    return JS_UNDEFINED;
}

/* §4.8.11.9's fastSeek. The device has no key frames to snap to, so it seeks to the position asked for. */
static JSValue js_media_fast_seek(JSContext *ctx, JSValueConst this_val, int argc, JSValueConst *argv,
                                  int magic)
{
    JSValue st = media_state_of(ctx, this_val, "fastSeek");
    double to = 0;

    (void)magic;
    DCHECK(argc >= 1, "fastSeek reached its body with no time — §3.6 step 5's TypeError is the declaration's");
    if (JS_IsException(st)) return st;
    JS_ToFloat64(ctx, &to, argv[0]);
    media_seek(ctx, this_val, st, to);
    JS_FreeValue(ctx, st);
    return JS_UNDEFINED;
}

/* §4.8.11.6's getStartDate. The timeline offset is NaN, so the Date is invalid, as for a file that states no start. */
static JSValue js_media_start_date(JSContext *ctx, JSValueConst this_val, int argc, JSValueConst *argv,
                                   int magic)
{
    JSValue st = media_state_of(ctx, this_val, "getStartDate"), out;

    (void)argc; (void)argv; (void)magic;
    if (JS_IsException(st)) return st;
    out = JS_NewDate(ctx, st_num(ctx, st, "timelineOffset"));
    JS_FreeValue(ctx, st);
    return out;
}

/* Which TimeRanges a getter answers. Each read gives a new object, as §4.8.11.8 says. */
enum { MR_BUFFERED = 0, MR_SEEKABLE, MR_PLAYED };

static JSValue js_media_ranges(JSContext *ctx, JSValueConst this_val, int magic)
{
    JSValue st = media_state_of(ctx, this_val, "a TimeRanges attribute"), out;

    if (JS_IsException(st)) return st;
    out = media_ranges_for(ctx, st, magic == MR_PLAYED);
    JS_FreeValue(ctx, st);
    return out;
}

/* §4.8.11.2's `srcObject` setter. The type is (MediaStream or MediaSource or Blob)?.

   Named residual. Not covered: the type check. MediaStream and MediaSource are not built and the setter takes
   any value. Next diff builds: those two interfaces, and the union as the setter's type. Absence shows as:
   `v.srcObject = 5` not throwing. */
static JSValue js_media_set_src_object(JSContext *ctx, JSValueConst this_val, JSValueConst val, int magic)
{
    JSValue st = media_state_of(ctx, this_val, "srcObject");

    (void)magic;
    if (JS_IsException(st)) return st;
    JS_SetPropertyStr(ctx, st, "srcObject",
                      JS_IsUndefined(val) ? JS_NULL : JS_DupValue(ctx, val));
    media_load_algorithm(ctx, this_val, st);
    JS_FreeValue(ctx, st);
    return JS_UNDEFINED;
}

/* §4.8.11.13's `volume` setter. */
static JSValue js_media_set_volume(JSContext *ctx, JSValueConst this_val, JSValueConst val, int magic)
{
    JSValue st = media_state_of(ctx, this_val, "volume");
    double v = 0;

    (void)magic;
    if (JS_IsException(st)) return st;
    JS_ToFloat64(ctx, &v, val);
    if (!(v >= 0.0 && v <= 1.0)) {
        JS_FreeValue(ctx, st);
        return JS_ThrowDOMException(ctx, "IndexSizeError", "the volume is not in the range 0.0 to 1.0");
    }
    if (v != st_num(ctx, st, "volume")) {
        st_set_num(ctx, st, "volume", v);
        media_queue_fire(ctx, this_val, "volumechange");
    }
    JS_FreeValue(ctx, st);
    return JS_UNDEFINED;
}

/* §4.8.11.13's `muted` setter. */
static JSValue js_media_set_muted(JSContext *ctx, JSValueConst this_val, JSValueConst val, int magic)
{
    JSValue st = media_state_of(ctx, this_val, "muted");
    int to = JS_ToBool(ctx, val) ? MUTED_TRUE : MUTED_FALSE;

    (void)magic;
    if (JS_IsException(st)) return st;
    if (to != st_int(ctx, st, "muted")) {
        st_set_int(ctx, st, "muted", to);
        media_queue_fire(ctx, this_val, "volumechange");
    }
    JS_FreeValue(ctx, st);
    return JS_UNDEFINED;
}

/* §4.8.11.8's two playback rates. The device supports every finite rate, so `playbackRate` never throws. */
enum { MS_DEFAULT_RATE = 0, MS_RATE };

static JSValue js_media_set_rate(JSContext *ctx, JSValueConst this_val, JSValueConst val, int magic)
{
    JSValue st = media_state_of(ctx, this_val, magic == MS_RATE ? "playbackRate" : "defaultPlaybackRate");
    const char *field = magic == MS_RATE ? "rate" : "defaultRate";
    double v = 0;

    if (JS_IsException(st)) return st;
    JS_ToFloat64(ctx, &v, val);
    if (v != st_num(ctx, st, field)) {
        st_set_num(ctx, st, field, v);
        media_queue_fire(ctx, this_val, "ratechange");
    }
    JS_FreeValue(ctx, st);
    return JS_UNDEFINED;
}

/* §4.8.11.8's `preservesPitch`. There is no audio, so only the value is kept. */
static JSValue js_media_set_pitch(JSContext *ctx, JSValueConst this_val, JSValueConst val, int magic)
{
    JSValue st = media_state_of(ctx, this_val, "preservesPitch");

    (void)magic;
    if (JS_IsException(st)) return st;
    st_set_bool(ctx, st, "preservesPitch", JS_ToBool(ctx, val) != 0);
    JS_FreeValue(ctx, st);
    return JS_UNDEFINED;
}

/* §4.8.11.3's canPlayType.

   Named residual. Not covered: an unknown type. It is judged by its shape's text, which no device knows, so the
   answer is a known "" and the page's other branches never run. Next diff builds: media_value_pred's derivation
   here, with a fork over the three answers. Absence shows as: a player that never picks a source whose type
   came from a reply. */
static JSValue js_media_can_play_type(JSContext *ctx, JSValueConst this_val, int argc, JSValueConst *argv,
                                      int magic)
{
    const char *type;
    JSValue out;

    (void)magic;
    DCHECK(argc >= 1, "canPlayType reached its body with no type — §3.6 step 5's TypeError is the "
                      "declaration's");
    if (!media_is(ctx, this_val))
        return JS_ThrowTypeError(ctx, "canPlayType called on something that is not a media element");
    type = concolic_name_cstr(ctx, argv[0]);
    if (!type) return JS_EXCEPTION;
    out = JS_NewString(ctx, device_can_play(type));
    JS_FreeCString(ctx, type);
    return out;
}

/* §4.8.11.5's load(). */
static JSValue js_media_load(JSContext *ctx, JSValueConst this_val, int argc, JSValueConst *argv, int magic)
{
    JSValue st = media_state_of(ctx, this_val, "load");

    (void)argc; (void)argv; (void)magic;
    if (JS_IsException(st)) return st;
    media_load_algorithm(ctx, this_val, st);
    JS_FreeValue(ctx, st);
    return JS_UNDEFINED;
}

/* §4.8.11.8's play() and the internal play steps. A queued task settles the promise.

   Named residual. Not covered: step 1's rejection with a "NotAllowedError" of an element that is not allowed to
   play, which a browser's autoplay policy decides. Next diff builds: a fork over that rejection. Absence shows
   as: a page's `play().catch()` that asks for a click never runs. */
static JSValue js_media_play(JSContext *ctx, JSValueConst this_val, int argc, JSValueConst *argv, int magic)
{
    JSValue st = media_state_of(ctx, this_val, "play"), promise, error, pair, list;
    JSValue funcs[2];
    int ready;

    (void)argc; (void)argv; (void)magic;
    if (JS_IsException(st)) return st;

    /* Step 2. */
    error = JS_GetPropertyStr(ctx, st, "error");
    if (!JS_IsNull(error) && !JS_IsUndefined(error)) {
        JSValue code = JS_UNDEFINED, slots;
        int32_t c = 0;

        if (JS_GetOwnSlot(ctx, &slots, error, g_atom_state) > 0) {
            code = JS_GetPropertyStr(ctx, slots, "code");
            JS_FreeValue(ctx, slots);
            JS_ToInt32(ctx, &c, code);
            JS_FreeValue(ctx, code);
        }
        if (c == MEDIA_ERR_SRC_NOT_SUPPORTED) {
            JSValue rejected;

            JS_FreeValue(ctx, error);
            JS_FreeValue(ctx, st);
            JS_ThrowDOMException(ctx, "NotSupportedError", "the media resource is not suitable");
            rejected = JS_GetException(ctx);
            promise = JS_NewPromiseCapability(ctx, funcs);
            if (JS_IsException(promise)) { JS_FreeValue(ctx, rejected); return promise; }
            /* Called as a call-root flow, since a JS_Call here would run to completion. */
            if (JS_CallAsFlow(ctx, funcs[1], rejected) < 0) JS_FreeValue(ctx, JS_GetException(ctx));
            JS_FreeValue(ctx, funcs[0]);
            JS_FreeValue(ctx, funcs[1]);
            JS_FreeValue(ctx, rejected);
            return promise;
        }
    }
    JS_FreeValue(ctx, error);

    /* Step 5. */
    promise = JS_NewPromiseCapability(ctx, funcs);
    if (JS_IsException(promise)) { JS_FreeValue(ctx, st); return promise; }
    pair = JS_NewArray(ctx);
    CHECK(!JS_IsException(pair), "§4.8.11.8: OOM appending a pending play promise");
    JS_DefinePropertyValueUint32(ctx, pair, 0, funcs[0], JS_PROP_C_W_E);
    JS_DefinePropertyValueUint32(ctx, pair, 1, funcs[1], JS_PROP_C_W_E);
    list = JS_GetPropertyStr(ctx, st, "playPromises");
    JS_DefinePropertyValueUint32(ctx, list, arr_len(ctx, list), pair, JS_PROP_C_W_E);
    JS_FreeValue(ctx, list);

    /* The internal play steps. */
    if (st_int(ctx, st, "networkState") == NETWORK_EMPTY)
        media_invoke_selection(ctx, this_val);
    ready = st_int(ctx, st, "readyState");
    if (st_bool(ctx, st, "paused")) {
        st_set_bool(ctx, st, "paused", false);
        st_set_bool(ctx, st, "showPoster", false);
        media_queue_fire(ctx, this_val, "play");
        if (ready <= HAVE_CURRENT_DATA)
            media_queue_fire(ctx, this_val, "waiting");
        else
            media_notify_playing(ctx, this_val, st);
    } else if (ready >= HAVE_FUTURE_DATA) {
        /* Already playing: resolve the promises, with no event. */
        static const char *const NONE[] = { "" };

        media_queue_task(ctx, this_val, media_event_list(ctx, NONE, 0), media_take_play_promises(ctx, st),
                         MTA_RESOLVE);
    }
    st_set_bool(ctx, st, "canAutoplay", false);
    JS_FreeValue(ctx, st);
    return promise;
}

/* §4.8.11.8's pause() and the internal pause steps.

   Named residual. Not covered: a media element removed from its document, which §4.8.11.8 pauses at the next
   stable state. Next diff builds: that microtask from element.c's removing steps. Absence shows as: `paused`
   still false on a removed video. */
static JSValue js_media_pause(JSContext *ctx, JSValueConst this_val, int argc, JSValueConst *argv, int magic)
{
    JSValue st = media_state_of(ctx, this_val, "pause");

    (void)argc; (void)argv; (void)magic;
    if (JS_IsException(st)) return st;
    if (st_int(ctx, st, "networkState") == NETWORK_EMPTY)
        media_invoke_selection(ctx, this_val);
    st_set_bool(ctx, st, "canAutoplay", false);
    if (!st_bool(ctx, st, "paused")) {
        static const char *const PAUSE_EV[] = { "timeupdate", "pause" };

        st_set_bool(ctx, st, "paused", true);
        media_queue_task(ctx, this_val, media_event_list(ctx, PAUSE_EV, 2), media_take_play_promises(ctx, st),
                         MTA_REJECT_ABORT);
        st_set_num(ctx, st, "official", st_num(ctx, st, "current"));
    }
    JS_FreeValue(ctx, st);
    return JS_UNDEFINED;
}

/* The attributes HTMLMediaElement reflects. The load that a `src` write starts belongs to
   media_element_attr_changed. */
/* §4.8.11.5's `preload`. The spec leaves its missing and invalid value defaults to the implementation and
   suggests the Metadata state. */
enum { PRELOAD_NONE = 0, PRELOAD_METADATA, PRELOAD_AUTOMATIC };
static const EnumeratedKeyword PRELOAD_KW[] = {
    { "none", PRELOAD_NONE }, { "metadata", PRELOAD_METADATA }, { "auto", PRELOAD_AUTOMATIC }, { NULL, 0 }
};
static const EnumeratedAttribute PRELOAD_ATTR = {
    PRELOAD_KW, PRELOAD_METADATA, PRELOAD_AUTOMATIC, PRELOAD_METADATA
};

static const ElReflect R_MEDIA[] = {
    { "src",         "src",         REFLECT_URL },
    { "crossOrigin", "crossorigin", REFLECT_ENUM_NULLABLE, .en = &CORS_SETTINGS_ATTRIBUTE },
    { "preload",     "preload",     REFLECT_ENUM, .en = &PRELOAD_ATTR },
    { "loading",     "loading",     REFLECT_ENUM, .en = &LAZY_LOADING_ATTRIBUTE },
    { "autoplay",    "autoplay",    REFLECT_BOOL },
    { "loop",        "loop",        REFLECT_BOOL },
    { "controls",    "controls",    REFLECT_BOOL },
    { "defaultMuted", "muted",      REFLECT_BOOL },
};

/* Web IDL §3.7.5 puts a constant on the interface object and on the prototype. */
static const JSCFunctionListEntry MEDIA_CONSTS[] = {
    JS_PROP_INT32_DEF("NETWORK_EMPTY", NETWORK_EMPTY, IDL_CONSTANT_PROP_FLAGS),
    JS_PROP_INT32_DEF("NETWORK_IDLE", NETWORK_IDLE, IDL_CONSTANT_PROP_FLAGS),
    JS_PROP_INT32_DEF("NETWORK_LOADING", NETWORK_LOADING, IDL_CONSTANT_PROP_FLAGS),
    JS_PROP_INT32_DEF("NETWORK_NO_SOURCE", NETWORK_NO_SOURCE, IDL_CONSTANT_PROP_FLAGS),
    JS_PROP_INT32_DEF("HAVE_NOTHING", HAVE_NOTHING, IDL_CONSTANT_PROP_FLAGS),
    JS_PROP_INT32_DEF("HAVE_METADATA", HAVE_METADATA, IDL_CONSTANT_PROP_FLAGS),
    JS_PROP_INT32_DEF("HAVE_CURRENT_DATA", HAVE_CURRENT_DATA, IDL_CONSTANT_PROP_FLAGS),
    JS_PROP_INT32_DEF("HAVE_FUTURE_DATA", HAVE_FUTURE_DATA, IDL_CONSTANT_PROP_FLAGS),
    JS_PROP_INT32_DEF("HAVE_ENOUGH_DATA", HAVE_ENOUGH_DATA, IDL_CONSTANT_PROP_FLAGS),
};

static const JSCFunctionListEntry ERROR_CONSTS[] = {
    JS_PROP_INT32_DEF("MEDIA_ERR_ABORTED", MEDIA_ERR_ABORTED, IDL_CONSTANT_PROP_FLAGS),
    JS_PROP_INT32_DEF("MEDIA_ERR_NETWORK", MEDIA_ERR_NETWORK, IDL_CONSTANT_PROP_FLAGS),
    JS_PROP_INT32_DEF("MEDIA_ERR_DECODE", MEDIA_ERR_DECODE, IDL_CONSTANT_PROP_FLAGS),
    JS_PROP_INT32_DEF("MEDIA_ERR_SRC_NOT_SUPPORTED", MEDIA_ERR_SRC_NOT_SUPPORTED, IDL_CONSTANT_PROP_FLAGS),
};

/* The members with no interface behind them, asserted absent per realm. */
static const char *const MEDIA_ABSENT[] = { "audioTracks", "videoTracks", "textTracks", "addTextTrack" };

void media_element_declare(JSContext *ctx)
{
    static const IdlArgType STR1[1] = { IDL_DOMSTRING };
    static const IdlArgType DBL1[1] = { IDL_DOUBLE };
    static const IdlArgType IDX1[1] = { IDL_UNSIGNED_LONG };
    JSRuntime *rt = JS_GetRuntime(ctx);

    DCHECK(!g_ready, "media_element_declare ran twice — §4.8.11's interfaces are declared once per AGENT");
    {
        JSClassDef m = { "HTMLMediaElement" }, e = { "MediaError" }, r = { "TimeRanges" };
        JS_NewClassID(rt, &g_media_class);
        JS_NewClass(rt, g_media_class, &m);
        JS_NewClassID(rt, &g_error_class);
        JS_NewClass(rt, g_error_class, &e);
        JS_NewClassID(rt, &g_ranges_class);
        JS_NewClass(rt, g_ranges_class, &r);
    }
    /* Released by element_free, which core/platform.c's `element` row calls. */
    agent_state_class("element", &g_media_class, "§4.8.11's HTMLMediaElement class");
    agent_state_class("element", &g_error_class, "§4.8.11.1's MediaError class");
    agent_state_class("element", &g_ranges_class, "§4.8.11.14's TimeRanges class");
    g_state_key = JS_NewPrivateSymbol(ctx, "mediaElementState");
    CHECK(!JS_IsException(g_state_key), "§4.8.11: the media element state slot key allocation failed");
    g_atom_state = JS_ValueToAtom(ctx, g_state_key);
    CHECK(g_atom_state != JS_ATOM_NULL, "§4.8.11: the media element state slot key could not be interned");

    g_refl_base = element_declare_reflections(ctx, "HTMLMediaElement", R_MEDIA,
                                              (int)(sizeof(R_MEDIA) / sizeof(R_MEDIA[0])));
    g_id_load = idl_method_id(ctx, NULL, 0, js_media_load, 0);
    g_id_play = idl_method_id(ctx, NULL, 0, js_media_play, 0);
    /* `Promise<undefined> play()`: a call on a wrong receiver rejects too (Web IDL §3.7.7). */
    idl_returns_promise();
    g_id_pause = idl_method_id(ctx, NULL, 0, js_media_pause, 0);
    g_id_start_date = idl_method_id(ctx, NULL, 0, js_media_start_date, 0);
    g_id_can_play = idl_method_id(ctx, STR1, 1, js_media_can_play_type, 0);
    g_id_fast_seek = idl_method_id(ctx, DBL1, 1, js_media_fast_seek, 0);
    g_id_range_start = idl_method_id(ctx, IDX1, 1, js_ranges_at, 0);
    g_id_range_end = idl_method_id(ctx, IDX1, 1, js_ranges_at, 1);

    g_set_src_object = idl_setter_id(ctx, IDL_ANY, false, js_media_set_src_object, 0);
    g_set_current_time = idl_setter_id(ctx, IDL_DOUBLE, false, js_media_set_current_time, 0);
    g_set_volume = idl_setter_id(ctx, IDL_DOUBLE, false, js_media_set_volume, 0);
    g_set_muted = idl_setter_id(ctx, IDL_BOOLEAN, false, js_media_set_muted, 0);
    g_set_rate = idl_setter_id(ctx, IDL_DOUBLE, false, js_media_set_rate, MS_RATE);
    g_set_default_rate = idl_setter_id(ctx, IDL_DOUBLE, false, js_media_set_rate, MS_DEFAULT_RATE);
    g_set_pitch = idl_setter_id(ctx, IDL_BOOLEAN, false, js_media_set_pitch, 0);

    g_task_stepid = JS_RegisterStepDef(rt, &media_task_def);
    g_select_stepid = JS_RegisterStepDef(rt, &media_select_def);
    g_ready = 1;
}

JSValue media_element_proto(JSContext *ctx)
{
    JSValue p = JS_GetClassProto(ctx, g_media_class);

    DCHECK(!JS_IsNull(p), "HTMLMediaElement.prototype was asked for in a realm that never ran §4.8.11's "
                          "install — the two interfaces that inherit it are built ON this object");
    return p;
}

void media_element_install_proto(JSContext *ctx, JSValueConst html_proto)
{
    JSValue proto, prev;

    DCHECK(g_ready, "a realm asked for §4.8.11's prototypes before the interfaces were declared");
    prev = JS_GetClassProto(ctx, g_media_class);
    DCHECK(JS_IsNull(prev), "media_element_install_proto ran twice in one realm");
    JS_FreeValue(ctx, prev);

    proto = JS_NewObject(ctx);
    CHECK(!JS_IsException(proto), "MediaError.prototype could not be allocated");
    idl_interface_tag(ctx, proto, "MediaError");
    idl_install_members(ctx, proto, ERROR_CONSTS);
    idl_install_accessor(ctx, proto, "code", js_media_error_field, 0, -1);
    idl_install_accessor(ctx, proto, "message", js_media_error_field, 1, -1);
    JS_SetClassProto(ctx, g_error_class, proto);

    proto = JS_NewObject(ctx);
    CHECK(!JS_IsException(proto), "TimeRanges.prototype could not be allocated");
    idl_interface_tag(ctx, proto, "TimeRanges");
    idl_install_accessor(ctx, proto, "length", js_ranges_length, 0, -1);
    idl_install_method(ctx, proto, "start", g_id_range_start);
    idl_install_method(ctx, proto, "end", g_id_range_end);
    JS_SetClassProto(ctx, g_ranges_class, proto);

    proto = JS_NewObjectProto(ctx, html_proto);
    CHECK(!JS_IsException(proto), "HTMLMediaElement.prototype could not be allocated");
    idl_interface_tag(ctx, proto, "HTMLMediaElement");
    idl_install_members(ctx, proto, MEDIA_CONSTS);
    element_install_reflections(ctx, proto, g_refl_base, (int)(sizeof(R_MEDIA) / sizeof(R_MEDIA[0])));

    idl_install_accessor(ctx, proto, "error", js_media_get, MG_ERROR, -1);
    idl_install_accessor(ctx, proto, "srcObject", js_media_get, MG_SRC_OBJECT, g_set_src_object);
    idl_install_accessor(ctx, proto, "currentSrc", js_media_get, MG_CURRENT_SRC, -1);
    idl_install_accessor(ctx, proto, "networkState", js_media_get, MG_NETWORK_STATE, -1);
    idl_install_accessor(ctx, proto, "buffered", js_media_ranges, MR_BUFFERED, -1);
    idl_install_accessor(ctx, proto, "readyState", js_media_get, MG_READY_STATE, -1);
    idl_install_accessor(ctx, proto, "seeking", js_media_get, MG_SEEKING, -1);
    idl_install_accessor(ctx, proto, "currentTime", js_media_current_time, 0, g_set_current_time);
    idl_install_accessor(ctx, proto, "duration", js_media_duration, 0, -1);
    idl_install_accessor(ctx, proto, "paused", js_media_get, MG_PAUSED, -1);
    idl_install_accessor(ctx, proto, "defaultPlaybackRate", js_media_get, MG_DEFAULT_RATE, g_set_default_rate);
    idl_install_accessor(ctx, proto, "playbackRate", js_media_get, MG_RATE, g_set_rate);
    idl_install_accessor(ctx, proto, "preservesPitch", js_media_get, MG_PRESERVES_PITCH, g_set_pitch);
    idl_install_accessor(ctx, proto, "played", js_media_ranges, MR_PLAYED, -1);
    idl_install_accessor(ctx, proto, "seekable", js_media_ranges, MR_SEEKABLE, -1);
    idl_install_accessor(ctx, proto, "ended", js_media_get, MG_ENDED, -1);
    idl_install_accessor(ctx, proto, "volume", js_media_get, MG_VOLUME, g_set_volume);
    idl_install_accessor(ctx, proto, "muted", js_media_get, MG_MUTED, g_set_muted);
    idl_install_method(ctx, proto, "load", g_id_load);
    idl_install_method(ctx, proto, "canPlayType", g_id_can_play);
    idl_install_method(ctx, proto, "fastSeek", g_id_fast_seek);
    idl_install_method(ctx, proto, "getStartDate", g_id_start_date);
    idl_install_method(ctx, proto, "play", g_id_play);
    idl_install_method(ctx, proto, "pause", g_id_pause);
    idl_members_excluded(ctx, proto, "HTMLMediaElement", MEDIA_ABSENT,
                         (int)(sizeof(MEDIA_ABSENT) / sizeof(MEDIA_ABSENT[0])),
                         "§4.8.11.10's AudioTrackList and VideoTrackList and §4.8.11.11's TextTrackList are "
                         "not built, so the four members that answer with one are ABSENT rather than shape-"
                         "only — a page's own TypeError is the forcing function, and §4.8.11.5's two steps "
                         "that drain those lists assert the producer through realm_awaits");
    JS_SetClassProto(ctx, g_media_class, proto);
}

void media_element_install(JSContext *ctx, JSValueConst global)
{
    JSValue proto, ctor;

    DCHECK(g_ready, "§4.8.11's interface objects were installed before the interfaces were declared");
    /* Through the installer every element interface uses, with the constants placed first. */
    proto = media_element_proto(ctx);
    ctor = idl_interface_object(ctx, "HTMLMediaElement", proto);
    CHECK(!JS_IsException(ctor), "the HTMLMediaElement interface object could not be allocated");
    idl_install_members(ctx, ctor, MEDIA_CONSTS);
    node_install_interface_ctor(ctx, global, "HTMLMediaElement", proto, ctor);
    JS_FreeValue(ctx, proto);

    proto = JS_GetClassProto(ctx, g_error_class);
    DCHECK(!JS_IsNull(proto), "MediaError was installed in a realm with no prototype for it");
    ctor = idl_interface_object(ctx, "MediaError", proto);
    CHECK(!JS_IsException(ctor), "the MediaError interface object could not be allocated");
    idl_install_members(ctx, ctor, ERROR_CONSTS);
    JS_FreeValue(ctx, proto);
    idl_define_global_property_reference(ctx, global, "MediaError", ctor);

    proto = JS_GetClassProto(ctx, g_ranges_class);
    DCHECK(!JS_IsNull(proto), "TimeRanges was installed in a realm with no prototype for it");
    ctor = idl_interface_object(ctx, "TimeRanges", proto);
    CHECK(!JS_IsException(ctor), "the TimeRanges interface object could not be allocated");
    JS_FreeValue(ctx, proto);
    idl_define_global_property_reference(ctx, global, "TimeRanges", ctor);
}

void media_element_free(JSRuntime *rt)
{
    if (!g_ready) return;
    g_ready = 0;
    /* The prototypes belong to the realms. */
    JS_FreeAtomRT(rt, g_atom_state);
    g_atom_state = JS_ATOM_NULL;
    JS_FreeValueRT(rt, g_state_key);
    g_state_key = JS_UNDEFINED;
    g_refl_base = g_id_load = g_id_can_play = g_id_play = g_id_pause = g_id_fast_seek = -1;
    g_id_start_date = g_id_range_start = g_id_range_end = -1;
    g_set_src_object = g_set_current_time = g_set_volume = g_set_muted = -1;
    g_set_rate = g_set_default_rate = g_set_pitch = -1;
    /* element_free resets the class ids from the registry, and only after this call says that the release
       reached this file. */
    agent_state_reached("element");
}
