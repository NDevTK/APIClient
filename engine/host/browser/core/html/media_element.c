/* THE MEDIA ELEMENT — HTML §4.8.11, as a real state machine with a MOCK MEDIA DEVICE under it.
 *
 * WHAT WAS HERE BEFORE, AND WHY IT WAS THE BIGGEST GAP LEFT. `<audio>` and `<video>` had SIX reflected content
 * attributes on two prototypes that inherited from HTMLElement directly, and nothing else: no `play`, no
 * `paused`, no `readyState`, no `currentTime`, no `duration`, no `error`, no `canPlayType`, and no
 * HTMLMediaElement interface at all. Every one of those is a page-visible value the spec COMPUTES, so a bundle
 * asking `if (v.canPlayType('video/mp4;codecs="avc1.42E01E"'))` or `v.play().catch(fallback)` threw a
 * TypeError on the first line and everything behind it — the fallback player, the telemetry endpoint, the
 * "your browser can't play this" route — was never reached. §Headless names this file's job exactly: the only
 * missing piece is a physical IO device, and the spec still defines the whole state machine without one.
 *
 * THE DEVICE IS MODELLED AS AN UNBOUNDED STREAM, AND EVERY NUMBER IT ANSWERS IS THE SPEC'S OWN. This is the
 * one decision the rest follows from, and it invents nothing (§Attacker-sources: COMPUTE OR SHAPE, NEVER
 * INVENT). No bytes are fetched, so the length of the resource is not known — and §4.8.11.6 already says what
 * `duration` is for a resource "not known to be bounded": positive Infinity. From that one spec-derived fact
 * everything else follows without a single invented constant:
 *   - `seekable` and `buffered` are ONE range, [0, duration) — §4.8.11.9's "if the user agent can seek to
 *     anywhere in the media resource … one range whose start is the earliest possible position and whose end
 *     is the same plus the duration";
 *   - `played` is EMPTY until the position advances, because §4.8.11.8 defines it as the ranges reached
 *     "through the usual monotonic increase of the current playback position during normal playback" and no
 *     media timeline clock has advanced;
 *   - `ended` is false forever, because §4.8.11.8's ended playback requires the position to reach the end of
 *     the resource and an unbounded stream has none. A page waiting for `ended` on a live stream waits in a
 *     real browser too.
 * A shorter modelled duration would be a number nobody computed, which is what §H forbids — and it would make
 * `ended` a lie the moment a page seeked past it.
 *
 * WHAT IS UNKNOWABLE IS THE ONE THING THAT FORKS: WHETHER THE RESOURCE IS USABLE. Whether the bytes at
 * `currentSrc` decode is a fact about a server this engine has not read, so §4.8.11.5's media data processing
 * steps are an OUTCOME FORK (solver/decide.h's seam, the same one JSON.parse over unknown text uses). Outcome
 * 0 — the arm a run with no forking policy takes, which is step_fork_run's rule — is the resource being
 * USABLE, because that is the ordinary completion and the one an @S candidate re-fire must follow to a sink.
 * Outcome 1 is the load having failed, and WHICH of §4.8.11.5's three failure labels that reaches belongs to
 * the MODE: object and attribute mode run the dedicated media source failure steps (a
 * MEDIA_ERR_SRC_NOT_SUPPORTED MediaError, `error` at the media element, the play promises rejected), while
 * children mode fires `error` at the `source` ELEMENT and goes looking for the next candidate — it never sets
 * `error` at all. Both arms are real code in real pages and they run DIFFERENT endpoints: one
 * flow reaches `oncanplay`/`onloadedmetadata`, its sibling reaches `onerror` and whatever fallback it fetches.
 * That fork is the whole value of this file to the solver, and it is why the load path had to be a state
 * machine rather than a getter that shrugs.
 *
 * AND `duration` IS CONCOLIC WITH THAT MODELLED ANSWER AS ITS EXAMPLE — matchMedia's rule for `.matches`
 * (core/css/media_query_list.c), for matchMedia's reason. The modelled device answers +Infinity so a
 * conformance host reads a real number, and an exploring host reads a concolic carrying it, so
 * `if (v.duration > 60)` still forks into the world where the resource is long. Collapsing it to bare
 * concrete would delete that world; shrugging to opaque would delete the value.
 *
 * THE STATE IS OWN SLOTS ON THE ELEMENT'S WRAPPER, WHICH IS WHAT MAKES IT TIME-TRAVEL. §State-isolation's rule
 * is that platform data a flow queues is a JS VALUE and never malloc'd C: a record hung off a private Symbol
 * is written with ordinary property writes, which the per-flow heap COW delta already captures — so two forked
 * arms that both call `play()` each hold their own `paused`, their own pending play promises and their own
 * `error`, and a flow parked at an `await` between two of them resumes with exactly what it wrote. The list of
 * pending play promises is a JS Array for the same reason: a malloc'd list captured by pointer reverts the
 * POINTER on a context switch and leaves the nodes reachable from nothing.
 *
 * WHAT IS HONESTLY ABSENT. The TRACK surface — `audioTracks`, `videoTracks`, `textTracks` and `addTextTrack` —
 * is four members over five interfaces (AudioTrackList, VideoTrackList, TextTrackList, TextTrack,
 * TextTrackCue) that this file does not build, so it does not install them: a page reading `v.textTracks`
 * gets `undefined` and its own TypeError, which is this engine's forcing function, and engine/idlgen.mjs's
 * audit reports the four by name against this component. The two steps of §4.8.11.5 that would DRAIN those
 * lists — "forget the media element's media-resource-specific tracks" and the media data processing steps'
 * addtrack — assert their producer's absence through realm_awaits, so the day someone lands TextTrackList the
 * DCHECK fires AT the step that must then be written rather than the step silently doing nothing forever. */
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
#include "core/dom/document.h"
#include "core/dom/element.h"
#include "core/dom/node.h"
#include "core/dom/shadow_root.h"
#include "core/events/event.h"
#include "core/frame/sandboxing.h"
#include "core/events/event_target.h"
#include "core/html/cors_settings_attribute.h"   /* §2.5.4's `crossorigin` table */
#include "core/html/lazy_loading_attribute.h"    /* §2.5.7's `loading` table, shared with <img>/<iframe> */
#include "core/html/media_element.h"
#include "core/idl_args.h"
#include "core/idl_slots.h"
#include "core/mime/mime_type.h"
#include "core/realm.h"
#include "core/url/url.h"
#include "solver/compose.h"
#include "solver/concolic.h"
#include "core/idl_lang_types.h"
#include "solver/decide.h"

/* §4.8.11.4's network states and §4.8.11.7's ready states, as the IDL's own constants. */
enum { NETWORK_EMPTY = 0, NETWORK_IDLE = 1, NETWORK_LOADING = 2, NETWORK_NO_SOURCE = 3 };
enum { HAVE_NOTHING = 0, HAVE_METADATA = 1, HAVE_CURRENT_DATA = 2, HAVE_FUTURE_DATA = 3, HAVE_ENOUGH_DATA = 4 };
/* §4.8.11.1's error codes. */
enum { MEDIA_ERR_ABORTED = 1, MEDIA_ERR_NETWORK = 2, MEDIA_ERR_DECODE = 3, MEDIA_ERR_SRC_NOT_SUPPORTED = 4 };

/* §4.8.11.8's muted STATE, which is three-valued ("either true, false, or `default`") and not a boolean. */
enum { MUTED_DEFAULT = 0, MUTED_TRUE = 1, MUTED_FALSE = 2 };

/* PER REALM — §3.7, and here it decides ANSWERS: a C member runs in the realm that DEFINED it, so a prototype
   held in a module static would answer every document's question with the defining realm's. These are
   quickjs's own per-context class-proto slots. HTMLMediaElement has no instances of its own class (an instance
   is an `<audio>` or `<video>` element wrapper, whose class is html_element.c's); the class id is how this
   realm's prototype is held, exactly as HTMLElement.prototype is held by html_element.c's. */
static JSClassID g_media_class, g_error_class, g_ranges_class;
/* The private Symbol §4.8.11's per-element state hangs off, and the atom for the own-slot read. */
static JSValue g_state_key = JS_UNDEFINED;
static JSAtom  g_atom_state = JS_ATOM_NULL;
/* Declared once per AGENT; installed into every realm. */
static int g_refl_base = -1;
static int g_id_load = -1, g_id_can_play = -1, g_id_play = -1, g_id_pause = -1, g_id_fast_seek = -1,
           g_id_start_date = -1, g_id_range_start = -1, g_id_range_end = -1;
static int g_set_src_object = -1, g_set_current_time = -1, g_set_volume = -1, g_set_muted = -1,
           g_set_rate = -1, g_set_default_rate = -1, g_set_pitch = -1;
static int g_task_stepid = -1, g_select_stepid = -1;
static int g_ready;

/* ---- the element, and its state record --------------------------------------------------------------------- */

/* WHICH NODES ARE MEDIA ELEMENTS — §4.8.11's first sentence, over the INTERNED TAG ID and the namespace, which
   is what core/html/html_script.c's script_is asks and for both of its reasons.
   IT IS THE CORRECT FORM, not merely the cheap one. The name-only test it replaces answered TRUE for an SVG
   `<video>`, which is not a media element and whose wrapper wears none of §4.8.11's members — and
   `HTMLMediaElement.prototype.play.call(svgVideo)` is a call any page can write, so the brand is what stands
   between that call and a state record on an element the interface does not describe.
   AND IT IS THE CHEAP ONE, which is what §4.8.11.2's walk below needs: three integer compares, no allocation
   and no wrapper, asked of every node of a parsed document. */
static bool media_is_node(const lxb_dom_node_t *n)
{
    return n != NULL && n->type == LXB_DOM_NODE_TYPE_ELEMENT &&
           (lxb_html_tree_node_is(n, LXB_TAG_AUDIO) || lxb_html_tree_node_is(n, LXB_TAG_VIDEO));
}

/* THE SAME QUESTION ASKED FROM OUTSIDE THIS FILE — see media_element.h for why it is exported rather than
   re-derived at the one caller that needs it. */
bool media_element_is(const lxb_dom_node_t *n)
{
    return media_is_node(n);
}

/* WHICH NODES ARE `source` ELEMENTS — §4.8.11.5 step 10's "source element child" and §4.8.2's insertion
   steps, over the interned tag id and the namespace for media_is_node's two reasons: an SVG `<source>` is not
   one, and the question is asked of every child of every media element and of every inserted node. */
static bool media_source_is(const lxb_dom_node_t *n)
{
    return n != NULL && n->type == LXB_DOM_NODE_TYPE_ELEMENT && lxb_html_tree_node_is(n, LXB_TAG_SOURCE);
}

/* §4.8.11.5 step 10's "the first source element child in tree order", or NULL — ONE walker, so the mode
   selection and the parse boundary's §4.8.2 sweep cannot disagree about what a candidate is. */
static lxb_dom_node_t *media_first_source(const lxb_dom_node_t *el)
{
    lxb_dom_node_t *c;

    DCHECK(el != NULL, "§4.8.11.5 step 10 was asked for the source children of nothing");
    for (c = el->first_child; c; c = c->next)
        if (media_source_is(c)) return c;
    return NULL;
}

/* The same question asked of a VALUE — the brand every member of this file performs. It is asked of the NODE
   rather than of a wrapper class, because that is what the spec says a media element is. */
static bool media_is(JSContext *ctx, JSValueConst v)
{
    (void)ctx;
    return media_is_node(lxb_dom_interface_node(element_of_value(v)));
}

/* THE STATE RECORD, created where a flow first REACHES the element — core/css/media_query_list.c's rule for a
   record a flow may write, and here it is also the record's only creation site, so there is no write site left
   to miss. Every field is an ordinary property, so every write is captured by the running flow's COW delta.
   The initial values are §4.8.11's own: paused true, muted state "default", volume 1.0, both playback rates
   1.0, preservesPitch true, the three positions zero, the timeline offset NaN, `can autoplay` true. */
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
    JS_SetPropertyStr(ctx, st, "loadedData", JS_FALSE);   /* §4.8.11.7's "first time … since load()" latch */
    /* §4.8.11.5 step 14's CHILDREN MODE parked this element at its WAITING step, whose only wake is a `source`
       inserted into it — so the flag is read by §4.8.2's source element insertion steps and by nothing else.
       It is a POSITIVE statement and not a hole: false is "this element is not waiting at a pointer", which is
       a different fact from NETWORK_NO_SOURCE, since step 1 and the dedicated media source failure steps both
       leave that same network state behind without any wait. */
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

/* The receiver's state, or NULL with a TypeError pending — one brand check, spelled once. */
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

static void st_set_int(JSContext *ctx, JSValueConst st, const char *name, int32_t v)
{
    JS_SetPropertyStr(ctx, (JSValue)st, name, JS_NewInt32(ctx, v));
}

static void st_set_num(JSContext *ctx, JSValueConst st, const char *name, double v)
{
    JS_SetPropertyStr(ctx, (JSValue)st, name, JS_NewFloat64(ctx, v));
}

static void st_set_bool(JSContext *ctx, JSValueConst st, const char *name, bool v)
{
    JS_SetPropertyStr(ctx, (JSValue)st, name, JS_NewBool(ctx, v));
}

/* ---- the MOCK MEDIA DEVICE ---------------------------------------------------------------------------------
 *
 * Two questions a real device answers from hardware and this one answers from the spec: which types it renders
 * (§4.8.11.3's canPlayType), and what the timeline of a resource it has selected looks like (§4.8.11.6). */

/* §4.8.11.3: "a type that the user agent knows it cannot render is one that describes a resource that the user
   agent definitely does not support, for example because it doesn't recognize the container type". These are
   the container types the modelled device recognises — a UA capability, stated as data the way the modelled
   viewport is, and NOT a MIME group (Sniffing §4.6's audio-or-video group answers a different question: what a
   byte stream IS, not what this device can play). */
static const char *const DEVICE_CONTAINERS[] = {
    "audio/mpeg", "audio/mp4", "audio/aac", "audio/ogg", "audio/wav", "audio/webm", "audio/flac",
    "video/mp4", "video/webm", "video/ogg", "video/mpeg", "video/quicktime",
    "application/vnd.apple.mpegurl",
};

/* §4.8.11.3's three answers, computed. "" when the type is one the device knows it cannot render or is
   `application/octet-stream` with no parameters; "probably" when the container is recognised AND a codecs
   parameter names what is in it (the spec: "a user agent should never return probably for a type that allows
   the codecs parameter if that parameter is not present"); "maybe" otherwise. */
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
    /* The one special case the standard names: `application/octet-stream` with NO parameters is never a type
       the user agent knows it cannot render, and canPlayType must answer the empty string for it anyway. */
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

/* THE SAME UA CAPABILITY, ASKED BY A SECOND STANDARD — see media_element.h. */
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

/* §4.8.11.6's ESTABLISH THE MEDIA TIMELINE for the modelled device: the resource is not known to be bounded,
   so its duration is positive Infinity and its earliest possible position is zero. */
#define DEVICE_DURATION  INFINITY

/* THE SOURCE IDENTITY of "the bytes at this address" — what the outcome fork is keyed by and what `duration`
   is tagged with. The ADDRESS is part of it because two `<video>` elements pointing at two URLs are two
   different questions, and one key would let a fork taken for one decide the other. */
/* THE KEY IS SIZED FROM ITS PARTS AND NOT FROM A NUMBER — the same defect core/css/media_query.c's
   `mq_source` carries the argument for, reached through the other page-supplied operand. `currentSrc` is a
   URL the page wrote (`<video src>`, a `data:` URL, a blob URL with a query), so it has no length this or any
   other number bounds, and a fixed 256-byte `src` gave two resources agreeing on a long enough prefix ONE
   identity. `src` is what decide.c keys the flow's constraint by, so the second element's `duration > 60`
   was answered by the FIRST element's recorded arm and did not fork — an arm deleted over a predicate
   nothing contradicted. The length is page-supplied, so a DCHECK on it would be a page-held abort switch
   (§Offensive-programming); the state is made impossible instead. OWNED: both strings are the caller's to free,
   and the mint COPIES them. */
static void media_source_id(JSContext *ctx, JSValueConst st, char **shape, char **src)
{
    JSValue cur = JS_GetPropertyStr(ctx, st, "currentSrc");
    const char *url;

    /* An address the page did not determine is named by its own identity, so two elements reading one unknown
       address ask one question and two unknown addresses ask two. */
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
    /* ALWAYS FATAL: a mint whose `src` is absent is a value with no identity, so every branch over it is
       observed and dropped and the frontier loses the arms it would have carried. */
    CHECK(*shape != NULL && *src != NULL,
          "media elements: OOM composing the identity of a media element's resource");
    if (url) JS_FreeCString(ctx, url);
    JS_FreeValue(ctx, cur);
}

/* THE MEDIA RESOURCE, AS A VALUE THE OUTCOME SEAM CAN BE ASKED ABOUT. In an exploring host this is a concolic
   with no example — the bytes are external input nobody has read, which is the most general concolic value —
   and in a conformance host it is JS_UNDEFINED, which is not concolic, so the fork is never asked and the
   modelled device's own answer (the resource is usable) stands. */
static JSValue media_resource_value(JSContext *ctx, JSValueConst st)
{
    char *shape, *src;
    JSValue v;

    media_source_id(ctx, st, &shape, &src);
    /* The resource's bytes, which no declaration types: every type, with no example. */
    v = concolic_source_wrap(ctx, shape, src, CONCOLIC_TYF_ALL, JS_UNDEFINED);
    free(shape);
    free(src);
    return v;
}

/* ---- §4.8.11.14's TimeRanges --------------------------------------------------------------------------------
 *
 * A TimeRanges object is "ranges, a list of zero or more time ranges", each a start and an end. The list is an
 * own slot holding a JS Array of [start, end] pairs, for the reason the element's state is one: it is built
 * inside a flow (every getter that returns one mints a NEW object, which the spec enshrines) and every write
 * to it is a property write the delta captures. */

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
        JS_SetPropertyUint32(ctx, pair, 0, JS_NewFloat64(ctx, pairs[2 * i]));
        JS_SetPropertyUint32(ctx, pair, 1, JS_NewFloat64(ctx, pairs[2 * i + 1]));
        JS_SetPropertyUint32(ctx, list, (uint32_t)i, pair);
    }
    JS_DefinePropertyValue(ctx, obj, g_atom_state, list, JS_PROP_CONFIGURABLE | JS_PROP_WRITABLE);
    return obj;
}

/* The ranges list, or NULL with a TypeError pending. */
static JSValue ranges_list(JSContext *ctx, JSValueConst this_val, const char *member)
{
    JSValue list;

    if (JS_GetOwnSlot(ctx, &list, this_val, g_atom_state) <= 0)
        return JS_ThrowTypeError(ctx, "%s called on something that is not a TimeRanges", member);
    /* One private Symbol carries the internal state of all three of this file's object kinds, so the brand is
       WHAT IS UNDER IT: only a TimeRanges keeps a ranges list there, and `TimeRanges.prototype.start.call(x)`
       on a MediaError must be the TypeError §3.7.7 Operations gives it rather than an IndexSizeError. */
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

/* §4.8.11.14's start(index) and end(index): "if index is greater than or equal to this's ranges's size, then
   throw an IndexSizeError", otherwise the range's start or end. `magic` is which of the two ends. */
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

/* §4.8.11.9's seekable and §4.8.11.5's buffered, for the modelled device: ONE range over the whole timeline
   once the metadata is known, and nothing before that. `played` is empty until the position advances. */
static JSValue media_ranges_for(JSContext *ctx, JSValueConst st, bool played)
{
    double pair[2];

    if (played || st_int(ctx, st, "readyState") < HAVE_METADATA)
        return ranges_new(ctx, NULL, 0);
    pair[0] = 0;
    pair[1] = st_num(ctx, st, "duration");
    return ranges_new(ctx, pair, 1);
}

/* ---- §4.8.11.1's MediaError ---------------------------------------------------------------------------------
 *
 * "To create a MediaError, given an error code … return a new MediaError object whose code is the given error
 * code and whose message is a string containing any details the user agent is able to supply … or the empty
 * string if the user agent is unable to supply such details." This user agent has no decoder to report from,
 * so the message is the empty string, which is what that sentence asks for. */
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

/* ---- §4.8.11's MEDIA ELEMENT EVENT TASK SOURCE ---------------------------------------------------------------
 *
 * "To queue a media element task with a media element element and a series of steps steps, queue an element
 * task on the media element's media element event task source given element and steps." The task is a JOB,
 * which in this engine is a call-root FLOW: preemptible, forkable and parkable — it has to be, because it
 * FIRES events and every listener body is the page's code.
 *
 * ONE MACHINE, because the tasks §4.8.11 queues differ in exactly two ways: which events they fire, in order,
 * and what they do to the list of pending play promises when the fires are done. Both are ARGUMENTS. A machine
 * per event name would be the same algorithm written out once per string. */
enum { MTA_FIRE = 0, MTA_RESOLVE, MTA_REJECT_ABORT, MTA_FAILURE };

typedef struct {
    JSStepHdr hdr;
    /* HAVE I STARTED — a machine can never answer that from its stage, because the first stage IS the entry
       stage (quickjs-step.h), and this machine's owned fields must be JS_UNDEFINED before the first thing that
       can fail: a zeroed block is not a block of JS_UNDEFINEDs. */
    uint8_t   started;
    uint32_t  i;        /* which event of the list is next */
    uint8_t   fphase;   /* the fire request's own phase */
    uint8_t   cphase;   /* the settle call's own phase */
    JSValue   ev;       /* the event being fired, held across the suspension (owned) */
    JSValue   reason;   /* the DOMException a rejecting task rejects with (owned) */
    EventFireCb cb;     /* the fire request buffer */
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
            /* §4.8.11.5's DEDICATED MEDIA SOURCE FAILURE STEPS 1-4, WHICH RUN IN THIS TASK RATHER THAN AT THE
               ENQUEUE. The standard queues a media element task "to run the dedicated media source failure
               steps", so between the algorithm's failure and this task `error` is still null and networkState
               is still NETWORK_LOADING — which is what a page reading `v.error` from a microtask observes.
               Running them at the enqueue reported the finished state for that whole window. Steps 5 and 6 are
               this machine's own two arms: the `error` fire and the "NotSupportedError" rejection. */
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
                /* None of §4.8.11's own events bubbles and none is cancelable, and that is DOM §2.10 Firing
                   events speaking rather than a default picked here. §4.8.11.5 and §4.8.11.6 spell every one of
                   these as "fire an event named <name> at the media element" and stop; §2.10's own note says
                   what a further phrase would have looked like — "If the event needs its bubbles or cancelable
                   attribute initialized, one could write 'fire an event named submit at target with its
                   cancelable attribute initialized to true'". There is no such phrase, so §2.10 step 1's
                   default eventConstructor of Event is what is created and both attributes keep their false. */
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
            /* One event per turn: a listener list is of the PAGE'S size, so the scheduler is asked between
               two fires rather than after all of them. */
            if (s->i < arr_len(ctx, events)) return JS_STEP_YIELD;
        }
        if (action == MTA_FIRE) return JS_STEP_DONE;
        s->i = 0;
        STEP_GOTO(s->hdr.stage, MT_SETTLE, &s->fphase, &s->cphase, NULL);
        /* The driver re-enters at the stage this arm just set: an arm ENDS in a return, and one that runs on
           into the next has claimed a rest point the driver never saw. */
        return JS_STEP_YIELD;

    STEP_ARM(MT_SETTLE);
        DCHECK(JS_IsArray(promises), "a settling media element task was queued with no promise list — the "
                                     "take-pending-play-promises step hands one over even when it is empty");
        if (action != MTA_RESOLVE && JS_IsUndefined(s->reason)) {
            /* §4.8.11.8's two rejections name their exception: an "AbortError" for a load or a pause that
               interrupted the play, a "NotSupportedError" for the dedicated media source failure steps. */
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
    .host_steps = 1   /* minted only as a queued task's callee */
};

/* QUEUE ONE. `events` and `promises` are CONSUMED.
 *
 * IT IS A TASK, WHICH IS WHAT §4.8.11 SAYS IT IS: "to QUEUE A MEDIA ELEMENT TASK with a media element element
 * and a series of steps steps, QUEUE AN ELEMENT TASK on the media element's media element event task source
 * given element and steps". Every one of the twenty-odd sites in §4.8.11.5 through §4.8.11.16 that fires
 * `loadstart`, `progress`, `suspend`, `canplay`, `playing`, `pause`, `error` — and every one that settles a
 * pending play promise — reaches this function through that sentence, so the whole of this element's
 * observable event stream sat on the MICROTASK queue. That is a different position in HTML §8.1.7's event
 * loop and not a smaller one: a microtask runs inside the enqueuing flow's own checkpoint, so a `pause()` in a
 * script fired `pause` at the element BEFORE a `setTimeout(f,0)` that had already expired and before a message
 * already delivered — and, worse for the pair of them, before the `play()` promise settlement that §4.8.11.8
 * queues as a task of its own. §8.1.7's two queues exist so that cannot happen, and core/frame/navigable.c
 * states the same rule at §7.4.2.2's load. */
static void media_queue_task(JSContext *ctx, JSValueConst el, JSValue events, JSValue promises, int action)
{
    JSValueConst argv[4];
    JSValue fn, act;

    DCHECK(g_task_stepid >= 0, "a media element task was queued before §4.8.11 registered its machine");
    /* THE CALLEE IS MINTED IN THE ENQUEUING REALM: a C function runs in the realm that DEFINED it, and this
       one fires events at an element of THIS document. */
    fn = JS_NewCFunction2(ctx, NULL, "mediaElementTask", 4, JS_CFUNC_step, g_task_stepid);
    CHECK(!JS_IsException(fn), "§4.8.11: the media element task's callee could not be allocated");
    act = JS_NewInt32(ctx, action);
    argv[0] = el;
    argv[1] = events;
    argv[2] = promises;
    argv[3] = act;
    JS_EnqueueCallTask(ctx, fn, 4, argv, TASK_SOURCE_MEDIA_ELEMENT_EVENT);   /* §4.8.11 */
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
        JS_SetPropertyUint32(ctx, arr, (uint32_t)i, JS_NewString(ctx, names[i]));
    return arr;
}

/* "Queue a media element task given the media element to fire an event named e at the media element" — the
   shape §4.8.11 states twenty times. */
static void media_queue_fire(JSContext *ctx, JSValueConst el, const char *name)
{
    media_queue_task(ctx, el, media_event_list(ctx, &name, 1), JS_UNDEFINED, MTA_FIRE);
}

/* §4.8.11.8's TAKE PENDING PLAY PROMISES: "copy the media element's list of pending play promises to promises,
   clear the list, and return promises". The copy is the ARRAY the state holds; clearing it means giving the
   state a fresh one, which is one property write the delta captures. */
static JSValue media_take_play_promises(JSContext *ctx, JSValueConst st)
{
    JSValue taken = JS_GetPropertyStr(ctx, st, "playPromises");
    JSValue fresh = JS_NewArray(ctx);

    CHECK(!JS_IsException(fresh), "§4.8.11.8: OOM clearing the list of pending play promises");
    JS_SetPropertyStr(ctx, (JSValue)st, "playPromises", fresh);
    return taken;
}

/* §4.8.11.8's NOTIFY ABOUT PLAYING: take the pending play promises, then queue a task that fires `playing` and
   resolves them. */
static void media_notify_playing(JSContext *ctx, JSValueConst el, JSValueConst st)
{
    static const char *const PLAYING[] = { "playing" };

    media_queue_task(ctx, el, media_event_list(ctx, PLAYING, 1), media_take_play_promises(ctx, st),
                     MTA_RESOLVE);
}

/* ---- §4.8.11.7's READY STATE TRANSITIONS ---------------------------------------------------------------------
 *
 * "When the ready state of a media element whose networkState is not NETWORK_EMPTY changes, the user agent
 * must follow the steps given below" — the event cascade a page's `onloadedmetadata`/`oncanplay` handlers hang
 * off, and the reason this is one function rather than a line at each caller. */
static bool media_eligible_for_autoplay(JSContext *ctx, JSValueConst el, JSValueConst st)
{
    /* §4.8.11.7's list: the can autoplay flag, `paused`, an `autoplay` content attribute, and "the element's
       node document's ACTIVE SANDBOXING FLAG SET does not have the SANDBOXED AUTOMATIC FEATURES BROWSING
       CONTEXT FLAG set" — the same flag §6.6.7's autofocus reads, and a fact this build now carries
       (core/frame/sandboxing.h). The "autoplay" permission-policy feature is the one conjunct still absent,
       and it can only ever make an element LESS eligible than these four do.
       IT IS THE ELEMENT'S NODE DOCUMENT, not the running realm: the step names the element's document, and an
       element adopted into another document is governed by the document it is IN. A node document that is the
       active document of no navigable answers NULL, and §7.1.5's answer for such a Document is a POSITIVE one
       rather than a gap — "when the Document is created, its active sandboxing flag set must be empty", and
       only the navigation algorithm ever populates it, so a Document no navigation reached has an empty set. */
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
        /* "If this is the first time this occurs for this media element since the load() algorithm was last
           invoked" — the latch the load algorithm resets. */
        if (!st_bool(ctx, st, "loadedData")) {
            st_set_bool(ctx, st, "loadedData", true);
            media_queue_fire(ctx, el, "loadeddata");
        }
    }
    if (from >= HAVE_FUTURE_DATA && to <= HAVE_CURRENT_DATA) {
        /* The element was potentially playing and no longer can be: §4.8.11.7's timeupdate-then-waiting. */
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
            /* §4.8.11.7's autoplay substeps, which this user agent runs: it has no user preference to honour
               and no viewport intersection to observe, and the alternative — never autoplaying — would delete
               every endpoint a page reaches from its `play` handler. */
            st_set_bool(ctx, st, "paused", false);
            st_set_bool(ctx, st, "showPoster", false);
            media_queue_fire(ctx, el, "play");
            media_notify_playing(ctx, el, st);
        }
    }
}

/* ---- §4.8.11.5's RESOURCE SELECTION ALGORITHM -----------------------------------------------------------------
 *
 * "This algorithm is always invoked as part of a task, but one of the first steps in the algorithm is to
 * return and continue running the remaining steps in parallel" — the step that returns is step 3, so steps 1-2
 * run in the INVOKING task (media_invoke_selection below) and this machine is what step 3 awaits. It is a step
 * machine because it holds the OUTCOME FORK that decides whether the resource is usable, and because the
 * standard's own "end the synchronous section" is a REST POINT at six separate steps of it.
 *
 * THE MODE AND THE OUTCOME ARE TWO ANSWERS AND THE PRODUCER USED TO GIVE ONE. media_select_resource returned a
 * `char *`, and NULL stood for BOTH "step 11's otherwise — there is no candidate at all" AND "attribute mode
 * whose src attribute is the empty string". The caller read every NULL as step 11 and went silently to
 * NETWORK_EMPTY, so `<video src="">` fired NOTHING — while §4.8.11.5's attribute mode step 1 says "if the src
 * attribute's value is the empty string, then end the synchronous section, and jump down to the failed with
 * attribute step below", and that step is BELOW step 12's NETWORK_LOADING and step 13's queued `loadstart`. A
 * page whose framework renders `<video src="">` on its first pass and listens for `error` heard neither event,
 * and the element it was watching claimed never to have started.
 *
 * THE SAME CONFLATION ATE THE CHILDREN MODE, TWICE. Step 10 chooses that mode from the PRESENCE of a `source`
 * element child, so `<video><source></video>` is in children mode and owes a `loadstart`, an `error` AT THE
 * SOURCE ELEMENT, and NETWORK_NO_SOURCE — and the old scan, which returned the first `source` child carrying a
 * non-empty `src` and NULL otherwise, produced step 11's silent NETWORK_EMPTY for all of it. It also skipped
 * over an unusable candidate rather than FAILING at it, so the `error` the standard fires at each rejected
 * `source` (the event the fallback idiom in §4.8.2's own example listens for) never fired at all. Object mode
 * was the third state the one string carried: a malloc'd "" meaning "currentSrc is the empty string, go and
 * fetch the provider object".
 *
 * So the producer answers the MODE, the candidate rides with it, and the caller cannot conflate two outcomes
 * because they are no longer one value. The three failure LABELS the standard writes are three stages, and
 * which one a failed load reaches is the MODE's to say — failed with media provider and failed with attribute
 * run the dedicated media source failure steps at the media element, and failed with elements does something
 * else entirely (it fires at the candidate and never touches `error` or the play promises).
 *
 * HOW THIS ALGORITHM'S SUB-STEPS ARE CITED, STATED ONCE HERE BECAUSE STEP 14 HOLDS THREE SIBLING LISTS. The
 * algorithm itself is one list of FOURTEEN top-level steps; step 14 is "Run the appropriate steps from the
 * following list:" over a description list with three terms — object, attribute and children — so each of the
 * three modes owns a list that restarts at 1 and a bare `14.2` names three different steps. Every citation
 * below therefore says which MODE it is in ("step 14's children mode step 16"), never a bare sub-number.
 * Children mode's own list is ONE list of TWENTY-SIX top-level steps, counted with list depth tracked: step 1
 * defines `pointer`, steps 2-7 are Process candidate, 8-9 the fetch, 10 Failed with elements, 11 the await, 12
 * the forget, 13-17 Find next candidate and its Search loop, 18-20 Waiting, 21 the end of the synchronous
 * section, 22 the wait itself, 23 its await, and 24-26 the continuation that ends the wait.
 *
 * A NAMED RESIDUAL: THIS ELEMENT NEVER DELAYS ITS DOCUMENT'S LOAD EVENT. Children mode step 20 is "queue a
 * media element task given the media element to set the element's delaying-the-load-event flag to false" and
 * step 24 is "set the element's delaying-the-load-event flag back to true"; NEITHER IS PERFORMED HERE, because
 * the flag has no consumer — core/dom/document.c's §13.2.7 The end step 10 spin names this very flag as one of
 * the three sources its predicate does not carry, and says the honest place for its absence is the element's own
 * component rather than a guess in its own `||` chain. WHAT IS NOT COVERED: the media element is never a
 * delayer, at any point of this algorithm, in either direction. WHAT THE NEXT DIFF BUILDS: the per-element
 * flag on the state record beside `sourceWait`, raised through document.c's `document_load_event_delayed`
 * predicate so a document with a loading media element spins at §13.2.7 The end step 10 — grep that entry before
 * building to this clause, because it is a claim about a file this component does not own. HOW ITS ABSENCE
 * WOULD SHOW: a document whose only outstanding work is a `<video>` still walking its `source` children
 * reaches `load` while the walk is running, so a page listening for `load` and then reading `currentSrc` sees
 * the empty string where a real browser has already picked a resource. */
enum { MEDIA_MODE_NONE = 0, MEDIA_MODE_OBJECT, MEDIA_MODE_ATTRIBUTE, MEDIA_MODE_CHILDREN };

typedef struct {
    JSStepHdr hdr;
    JSValue   over;   /* the media resource the fork is asked about (owned across the ask) */
    /* §4.8.11.5's `candidate`, which is also the node BEFORE its `pointer`: the find next candidate step walks
       the sibling chain forward from it. A raw lexbor node, exactly as core/dom/element.c's tree-steps buffer
       holds two, because the tree a parked flow names is that flow's own through the DOM COW delta — there is
       no reference to take and the fork's byte copy is the whole contract. */
    lxb_dom_node_t *candidate;
    /* §4.8.11.5 step 14's CHILDREN MODE step 1's `pointer`, HELD AS ITS NODE-BEFORE AND NEVER AS AN INDEX.
       The standard defines it as a position rather than a node — "let pointer be a position defined by two
       adjacent nodes in the media element's child list", "treating the start of the list before the first
       child in the list, if any, and end of the list after the last child in the list, if any, as nodes in
       their own right" — so NULL here IS that start-of-list node, which is the one endpoint a page cannot
       remove, and is not an absent value.
       ONE ENDPOINT IS ENOUGH BECAUSE TWO OF STEP 1'S THREE UPDATE RULES PRESERVE THIS ONE. "If a new node is
       inserted or moved between the two nodes that define pointer, let pointer be the point between the node
       before pointer and the new node" leaves the node BEFORE pointer where it was, and so does "if the node
       after pointer is removed, let pointer be the point between the node before pointer and the node after
       the node before pointer". So the node AFTER pointer is not state at all — it is this node's `next`, READ
       AT THE STEP THAT ASKS (media_pointer_after), which is also what makes a `source` that arrives between
       two rest points visible to the search loop instead of stepped over. The rule that does move this
       endpoint is "if the node before pointer is removed, let pointer be the point between the node after
       pointer and the node before the node after pointer", and that one is what MEDIA_POINTER_RESOLVE names.
       IT IS NOT `candidate`, AND THE TWO WERE ONE FIELD. Children mode step 16 advances pointer over EVERY
       node the search loop passes while step 15 sets candidate only for a `source`, so the two disagree the
       moment a media element holds any non-`source` child after its last `source` — and a waiting step whose
       pointer is the last SOURCE is at a different position from one at the end of the list, which is a
       different set of insertions to be woken by. */
    lxb_dom_node_t *before;
    /* The content attribute value the mode's resource steps ask about — attribute mode's `src`, or the
       candidate's — exactly as the attribute chokepoint answers it: JS_NULL for absent, a string, or the
       unknown itself. Owned; JS_UNDEFINED outside those steps. */
    JSValue   src;
    /* The predicate the current ask is over (owned), JS_UNDEFINED when none is held. It is held across the ask
       because the ask can fork, and both entries a fork produces re-ask the same value. */
    JSValue   pred;
    uint8_t   ask;    /* which of MEDIA_ASK_* the resource steps stand at */
    uint8_t   mode;
} MediaSelect;

/* THE QUESTIONS §4.8.11.5'S RESOURCE STEPS ASK OF AN ATTRIBUTE VALUE, in the order children mode's process
   candidate asks them; attribute mode asks the first and the third. Each is a predicate over the value with
   the spec's own partition, asked as §7.1.2 ToBoolean through step_tobool_run, so an unknown value forks into
   every outcome its domain permits and a known one answers with no fork. */
enum { MEDIA_ASK_SRC = 0, MEDIA_ASK_MEDIA, MEDIA_ASK_URL, MEDIA_ASK_TYPE, MEDIA_ASK_N };
static const char *const MEDIA_ASK_OP[MEDIA_ASK_N] = {
    "HTML §4.8.11.5 Loading the media resource — the src attribute is present and its value is not the empty "
    "string",
    "HTML §4.8.11.5 Loading the media resource — the candidate's media attribute matches the environment",
    "HTML §4.8.11.5 Loading the media resource — urlRecord is not failure",
    "HTML §4.8.11.5 Loading the media resource — the candidate's type is not one the user agent knows it cannot "
    "render",
};

/* THE STAGES ARE THE STANDARD'S OWN SYNCHRONOUS SECTIONS, AND THAT IS WHAT DECIDES WHERE THEY MAY DIVIDE.
   A stage boundary is a rest point, and a rest point here is not merely an engine convenience: this machine's
   siblings on the frontier include ITS OWN queued media element tasks, so a rest between two ⌛ steps runs the
   page's `loadstart` listener inside a span the standard declares atomic — and `video.removeAttribute('src')`
   from that listener would land between step 9's mode selection and step 14's read of the same attribute. So
   the span from step 5 to each mode's "end the synchronous section" is ONE stage, not because the page happens
   to be quiet across it (which JSTrampStepDef::steps rightly calls a cap wearing a justification) but because
   the standard forbids the page from running there at all. Every boundary below is an "end the synchronous
   section", an "await a stable state", or the fetch — except the two that begin the per-mode resource steps.
   MS_ATTRIBUTE and MS_CANDIDATE are reached by STEP_JUMP inside a synchronous section and are never rested
   at: they are stages because their asks can fork, a fork re-enters the machine at its stage, and the
   re-entry has to land after the `loadstart` was queued and the search loop advanced, not before. A fork is
   no rest point: the sibling is this flow's snapshot at the ask, so no page code runs in its world between
   the ask and the answer. */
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

/* THE TITLE BESIDE THE NUMBER, and the phrase that was standing in for it kept as what it is. §4.8.11.5 is
   titled "Loading the media resource"; "the media data processing steps list" is a phrase INSIDE it, and a
   citation of the form "§N <phrase>" reads as a title claim, which is the one form §Browser half says must
   survive an edition the number does not. This string is also the decision-site label every `forkedAt`
   histogram prints, so it is read far more often than the code around it. */
#define MEDIA_FETCH_OP "HTML §4.8.11.5 Loading the media resource — the media data processing steps list "\
                       "(is the resource usable)"

static void media_select_visit(JSContext *ctx, void *stp, JSStepVisit *v)
{
    MediaSelect *s = stp;

    v->val(ctx, &s->over);
    v->val(ctx, &s->src);
    v->val(ctx, &s->pred);
}

/* "Take pending play promises and queue a media element task given the media element to run the DEDICATED
   MEDIA SOURCE FAILURE STEPS with the result" — the whole of what the two `src`-side failure labels do. The
   steps themselves run inside the task (media_task_step's MTA_FAILURE arm), which is where the standard puts
   them and which is what makes `v.error` null for every turn until it executes. */
static void media_failure(JSContext *ctx, JSValueConst el, JSValueConst st)
{
    static const char *const ERROR_EV[] = { "error" };

    media_queue_task(ctx, el, media_event_list(ctx, ERROR_EV, 1), media_take_play_promises(ctx, st),
                     MTA_FAILURE);
}

/* §4.8.11.5's STEPS 6-11 — the MODE, and the children mode's first candidate with it. Two answers, because
   they are two questions: the mode decides which of step 14's three branches runs AND which failure label a
   failed load reaches, and neither is recoverable from a string. Step 11's "otherwise" is its own value
   (MEDIA_MODE_NONE) rather than an absent one, which is the whole of the defect this replaces. */
static int media_select_mode(JSContext *ctx, JSValueConst el, JSValueConst st, lxb_dom_node_t **candidate)
{
    JSValue obj = JS_GetPropertyStr(ctx, st, "srcObject");
    bool has_object = !JS_IsNull(obj) && !JS_IsUndefined(obj);

    JS_FreeValue(ctx, obj);
    *candidate = NULL;                                                          /* step 7 */
    if (has_object) return MEDIA_MODE_OBJECT;                                   /* step 8 */
    /* Step 9: "otherwise, if the media element has a src attribute, then set mode to attribute" — PRESENCE,
       never the value. `<video src="">` HAS one, and the empty string is answered five steps later, after the
       loadstart, by the failed with attribute step. Presence is a fact of the attribute list in every world,
       so an unknown value decides nothing here. */
    if (element_attr_present(ctx, el, "src")) return MEDIA_MODE_ATTRIBUTE;
    /* Step 10: "otherwise, if the media element has a source element child, then set mode to children and set
       candidate to the first source element child in tree order" — again PRESENCE. Whether that child names a
       resource is step 14's question and it is answered by FAILING at the candidate, not by looking past it. */
    *candidate = media_first_source(lxb_dom_interface_node(element_of_value(el)));
    if (*candidate) return MEDIA_MODE_CHILDREN;
    return MEDIA_MODE_NONE;                                                     /* step 11 */
}

/* THE NODE AFTER §4.8.11.5 step 14's children mode step 1's `pointer`, or NULL for the standard's "end of the
   list". DERIVED AND NEVER STORED — MediaSelect::before carries the other endpoint and step 1's update rules
   keep that one true across an insertion at pointer and across the removal of this one, so asking here is how
   the algorithm sees a child the page added between two of its rest points. */
static lxb_dom_node_t *media_pointer_after(const MediaSelect *s, const lxb_dom_node_t *parent)
{
    DCHECK(parent != NULL, "§4.8.11.5's pointer was asked for its node-after with no media element to be a "
                           "position inside");
    return s->before ? s->before->next : parent->first_child;
}

/* STEP 1'S THIRD UPDATE RULE, WHICH IS THE ONE THIS ENGINE CANNOT PERFORM: "if the node before pointer is
   removed, let pointer be the point between the node after pointer and the node before the node after
   pointer". Performing it needs to know WHEN the removal happened, which is the DOM mutation chokepoint and
   not anything a stage can ask afterwards — so this is where its absence is named, at each of the two rest
   points children mode resumes across.
   IT IS A MACRO SO THE ABORT NAMES THE STAGE THAT LOST THE POINTER: a function here would stamp one line for
   both callers and its remedy would name an action with no object.
   THE RELEASE ARM IS THE ONE THE STANDARD ALREADY DEFINES FOR A POINTER AT THE END OF A LIST, and it is
   chosen so the two builds disagree about the diagnostic and never about where the algorithm goes: putting
   the pointer at the end of the list sends the search loop straight to the waiting step, which is the state
   this element was already in, rather than walking the sibling chain of a node the page has detached. */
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

/* HTML §2.3.10 "Media queries"' matches the environment, over a `source` element's `media` attribute. An
   empty and a whitespace-only value both parse to a list of no queries, which MQ4 §3.1 makes a list that
   matches everything, so the grammar already has those arms. It is the question `<source media>` under
   `<picture>` and an `@media` rule ask (core/html/image_source_set.c, the cascade), answered through the
   same media_query_matches_now: C takes the arm this flow has committed to, and an unknown value's own fork
   is the ask in media_value_pred. */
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

/* Children mode step 6's "a type that the user agent knows it cannot render", negated — §4.8.11.3's own
   question, which the modelled device answers, and the empty string is what "knows it cannot render" means
   there. */
static bool media_type_renderable(JSContext *ctx, const char *type)
{
    (void)ctx;
    return device_can_play(type)[0] != 0;
}

/* A PREDICATE OVER A PRESENT CONTENT ATTRIBUTE'S VALUE `v` (borrowed): `test` run on the value's bytes, or,
   for an unknown, the derivation `op` of it whose example is `test` run on its example and which carries no
   example where it has none. Owned. */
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
    return concolic_builtin_hook(ctx, v, op, answer);   /* consumes `answer` as the example */
}

/* HTML §2.4.2 "Parsing URLs"' encoding-parse a URL over the attribute value `v` (borrowed), relative to
   `node`'s node document: §2.4.3's document base URL and the URL parser. The encoding steps are not
   performed because the encoding decides how a query is percent-encoded and never whether the parse fails.
   Answers whether urlRecord is not failure, or with `serialize` the URL serializer's output, which is asked
   only of a parse that is not failure. An unknown `v` answers the derivations url.c composes for the same
   algorithm — `URL.canParse(v, base)` and `new URL(v, base).href` — so the fork here and a page's own gate
   are one predicate. Owned.
   Named residual. Not covered: the base is the document's now, where attribute mode step 2 and children mode
   step 4 resolve "relative to the ... node document when the src attribute was last changed". Next diff
   builds: the base URL recorded beside the value at §4.9's attribute change steps. How its absence shows: a
   `<base href>` inserted between a `src` write and the selection's stable state moves currentSrc where a
   browser keeps the base the write saw. */
static JSValue media_url_parse(JSContext *ctx, const lxb_dom_node_t *node, JSValueConst v, bool serialize)
{
    const char *base = document_base_url_of(node->owner_document);
    UrlRecord u, b;
    const char *c;
    size_t len = 0;
    bool have_base, parsed;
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
    url_record_init(&u);
    url_record_init(&b);
    have_base = base && *base && url_parse(&b, base, strlen(base), NULL);
    parsed = url_parse(&u, c, len, have_base ? &b : NULL);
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
    url_record_free(&u);   /* owned either way — a failed parse leaves the partial record to release */
    url_record_free(&b);
    return r;
}

/* Asks `s->pred` as MEDIA_ASK_OP[s->ask]: 0 with `*holds` its answer and the predicate released, or the
   fork's code for the caller to return with the predicate still held. */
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

/* The end of the resource steps' hold on the attribute value, on every exit from them. */
static void media_forget_src(JSContext *ctx, MediaSelect *s)
{
    JS_FreeValue(ctx, s->src);
    s->src = JS_UNDEFINED;
}

/* §4.8.11.5 step 14's CHILDREN MODE steps 13-17, "Find next candidate" and its "Search loop" — the span both
   of the mode's resuming synchronous sections reach, and a function because it is shared: step 12's forget
   belongs to one of those two sections and step 26's jump target is step 13, so the two stages share this
   span and differ in what precedes it. Answers true with s->candidate set when the
   search loop jumps back to the process candidate step, and false when it has reached the waiting step.
   THE WALK IS THE STANDARD'S OWN AND RESTS NOWHERE INSIDE IT: every step from 12 to 20 is ⌛-marked, so a rest
   between two of them would run the page inside a span the standard declares atomic. Its length is the media
   element's child list, which the standard walks synchronously for the same reason. */
static bool media_find_next_candidate(MediaSelect *s, JSValueConst el)
{
    lxb_dom_node_t *parent = lxb_dom_interface_node(element_of_value(el));
    lxb_dom_node_t *cand;

    DCHECK(s->mode == MEDIA_MODE_CHILDREN,
           "§4.8.11.5 step 14's find next candidate step ran in another mode — the search loop and its pointer "
           "are children mode's and are declared by that mode's step 1");
    cand = NULL;                          /* Step 13: "Find next candidate: let candidate be null." */
    for (;;) {
        lxb_dom_node_t *after = media_pointer_after(s, parent);

        /* Step 14: "Search loop: if the node after pointer is the end of the list, then jump to the waiting
           step below." */
        if (after == NULL) return false;
        /* Step 15: "If the node after pointer is a source element, let candidate be that element." */
        if (media_source_is(after)) cand = after;
        /* Step 16: "Advance pointer so that the node before pointer is now the node that was after pointer,
           and the node after pointer is the node after the node that used to be after pointer, if any" — the
           second half is not written because the node after pointer is not stored; see MediaSelect::before. */
        s->before = after;
        /* Step 17: "If candidate is null, jump back to the search loop step. Otherwise, jump back to the
           process candidate step." */
        if (cand != NULL) {
            s->candidate = cand;
            return true;
        }
    }
}

/* §4.8.11.5 step 14's CHILDREN MODE steps 18-20, "Waiting" — the same three steps whichever synchronous
   section's search loop reached them, so they are written once.
   AND THE FLOW ENDS HERE RATHER THAN SPINNING. Step 22 is "wait until the node after pointer is a node other
   than the end of the list", of which the standard itself says "this step might wait forever": no code in
   this flow can change that condition, so a JS_STEP_YIELD loop over it would be a monopolizer and not a park.
   What the wait IS, is recorded where its waker can read it — and the record is `sourceWait` and nothing
   else, because at this step the pointer is provably the END OF THE CHILD LIST and stays there under every
   one of step 1's update rules that is not the wake itself. The search loop only reaches here with the node
   after pointer being the end of the list; removing the node before pointer leaves pointer between the new
   last child and the end of the list; the node after pointer is not a node and so cannot be removed; and an
   insertion anywhere but at pointer moves nothing. The one rule left is "if a new node is inserted or moved
   between the two nodes that define pointer" — "in other words, insertions at pointer go after pointer" —
   which is the wake. So there is no position to record and no ordinal to go stale: media_element_source_
   inserted below asks the one question this leaves open, which is whether an insertion landed at the end. */
static void media_waiting_step(JSContext *ctx, JSValueConst st)
{
    st_set_int(ctx, st, "networkState", NETWORK_NO_SOURCE);   /* step 18 */
    st_set_bool(ctx, st, "showPoster", true);                 /* step 19 */
    /* Step 20's queued task is the delaying-the-load-event flag, which this component does not carry — the
       named residual at this algorithm's banner says what is not covered and how its absence shows. */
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

    /* THE ENTRY IS A DISPATCH AND PERFORMS NO STEP. Two things reach this machine — an invocation, which is
       step 3's await-a-stable-state microtask and begins at step 4, and a RESUMPTION of step 14's children
       mode step 22 wait, which is step 23's await-a-stable-state microtask and begins at step 24. The driver
       enters every machine at its first stage, so which of the two this is has to be asked here; it is asked
       of an ARGUMENT rather than of the element, because by the time this microtask runs the element's own
       state has moved on and the answer would be a different one. What it crosses is an arm boundary and one
       O(1) assignment, which is the one thing STEP_JUMP is for. */
    STEP_ARM(MS_ENTRY); {
        JSValueConst resume = step_arg(&s->hdr, 1);

        /* FIRST, before anything that can throw: the teardown frees exactly what the state holds. */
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
        /* A RESUMPTION. THE MODE IS CARRIED AND NOT RE-DERIVED, and that is the whole of why it is a field:
           step 26 jumps back INSIDE children mode, so re-running steps 6-11 here would let a `src` attribute
           the page added while this element was waiting flip the mode to attribute — a mode change the
           standard reaches only by starting the algorithm again, which media_invoke_selection does and this
           does not. Only the children mode waiting step can park, so `sourceWait` was the carried mode and
           media_element_source_inserted consumed it. */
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
        /* Step 5: "if the media element's blocked-on-parser flag is false, then populate the list of pending
           text tracks." */
        realm_awaits(ctx, "HTMLMediaElement.prototype.textTracks",
                     "HTML §4.8.11.5 step 5 must POPULATE THE LIST OF PENDING TEXT TRACKS when the media "
                     "element's blocked-on-parser flag is false — write that step here");
        s->mode = (uint8_t)media_select_mode(ctx, el, st, &s->candidate);
        if (s->mode == MEDIA_MODE_NONE) {
            /* Step 11: NETWORK_EMPTY, and the algorithm ENDS with no `loadstart`. That is the ONLY outcome
               that ends here, and telling it apart from a mode whose candidate cannot be USED is the whole of
               what this stage's producer had to start answering. */
            st_set_int(ctx, st, "networkState", NETWORK_EMPTY);
            JS_FreeValue(ctx, st);
            return JS_STEP_DONE;
        }
        /* Steps 12-13, which EVERY mode reaches — that is what the standard's numbering says, and what the old
           producer's single NULL denied to `<video src="">` and to a `<video>` whose sources are unusable. */
        st_set_int(ctx, st, "networkState", NETWORK_LOADING);
        media_queue_fire(ctx, el, "loadstart");
        if (s->mode == MEDIA_MODE_CHILDREN) {
            /* Step 14's children mode step 1: "initially let pointer be the position between the candidate
               node and the next node, if there are any, or the end of the list if it is the last node" — the
               node BEFORE pointer is the candidate step 10 chose, and the node after it is not stored. */
            s->before = s->candidate;
            s->ask = MEDIA_ASK_SRC;
            STEP_GOTO(s->hdr.stage, MS_CANDIDATE, NULL);
            STEP_JUMP(MS_CANDIDATE);
        }
        if (s->mode == MEDIA_MODE_ATTRIBUTE) {
            /* THE ATTRIBUTE IS READ HERE AND NOT AT STEP 9, and nothing rests in between, which is what makes
               this assert an invariant rather than a race: step 9 picked attribute mode from the attribute's
               PRESENCE, and both reads are inside the one synchronous section. */
            s->src = element_attr_get_value(ctx, el, "src");
            DCHECK(!JS_IsNull(s->src) && !JS_IsException(s->src),
                   "§4.8.11.5 is in attribute mode on an element with no `src` attribute — step 9 chooses "
                   "that mode from the attribute's presence, and no step between the two ends the "
                   "synchronous section, so nothing can have removed it");
            s->ask = MEDIA_ASK_SRC;
            STEP_GOTO(s->hdr.stage, MS_ATTRIBUTE, NULL);
            STEP_JUMP(MS_ATTRIBUTE);
        }
        /* Object mode step 1: "set the currentSrc attribute to the empty string" — an assigned media provider
           object has no URL, and the empty string is what the page reads back. */
        JS_SetPropertyStr(ctx, st, "currentSrc", JS_NewString(ctx, ""));
        s->over = media_resource_value(ctx, st);
        STEP_GOTO(s->hdr.stage, MS_FETCH, NULL);
        JS_FreeValue(ctx, st);
        return JS_STEP_YIELD;   /* "End the synchronous section" — an arm ends in a return */
    }

    STEP_ARM(MS_ATTRIBUTE); {
        int holds;

        DCHECK(s->mode == MEDIA_MODE_ATTRIBUTE && !JS_IsNull(s->src) && !JS_IsUndefined(s->src),
               "§4.8.11.5's attribute mode steps ran without attribute mode's `src` value in hand");
        if (s->ask == MEDIA_ASK_SRC) {
            /* Attribute mode step 1: "if the src attribute's value is the empty string, then end the
               synchronous section, and jump down to the failed with attribute step below" — BELOW, which is
               after the `loadstart` MS_SELECT has already queued. §7.1.2 ToBoolean of a String is false for
               the empty string alone, so the value is its own predicate. */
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
        /* Step 2: "let urlRecord be the result of encoding-parsing a URL given the src attribute's value". */
        if (JS_IsUndefined(s->pred))
            s->pred = media_url_parse(ctx, lxb_dom_interface_node(element_of_value(el)), s->src, false);
        if ((rc = media_ask(ctx, s, &holds))) { JS_FreeValue(ctx, st); return rc; }
        if (holds) {
            /* Step 3: "if urlRecord is not failure, then set the currentSrc attribute to the result of applying
               the URL serializer to urlRecord". */
            JS_SetPropertyStr(ctx, st, "currentSrc",
                              media_url_parse(ctx, lxb_dom_interface_node(element_of_value(el)), s->src, true));
            s->over = media_resource_value(ctx, st);
        }
        media_forget_src(ctx, s);
        /* Step 5 runs the fetch only "if urlRecord is not failure", and step 6, failed with attribute, is
           where a failure lands: "the media resource failed to load or ... urlRecord is failure". */
        STEP_GOTO(s->hdr.stage, holds ? MS_FETCH : MS_FAILED_SRC, NULL);
        JS_FreeValue(ctx, st);
        return JS_STEP_YIELD;   /* Step 4: "End the synchronous section" */
    }

    /* §4.8.11.5 step 14's CHILDREN MODE steps 2-7, "Process candidate" — the stage the find next candidate
       step jumps back into from both of the mode's resuming synchronous sections, so it is written once. */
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
                    /* Step 2: "if candidate does not have a src attribute, or if its src attribute's value is
                       the empty string, then end the synchronous section, and jump down to the failed with
                       elements step below". Absence reads JS_NULL, and §7.1.2 ToBoolean answers false for it
                       and for the empty string alone. */
                    DCHECK(JS_IsUndefined(s->src), "§4.8.11.5's process candidate began holding the previous "
                                                   "candidate's src — every exit from it releases the value");
                    s->src = element_attr_get_value(ctx, cand, "src");
                    CHECK(!JS_IsException(s->src), "§4.8.11.5: OOM reading a candidate's src attribute");
                    s->pred = JS_DupValue(ctx, s->src);
                    break;
                case MEDIA_ASK_MEDIA:
                    /* Step 3: "if candidate has a media attribute whose value does not match the environment,
                       then end the synchronous section, and jump down to the failed with elements step". */
                    attr = element_attr_get_value(ctx, cand, "media");
                    s->pred = JS_IsNull(attr) ? JS_TRUE
                            : media_value_pred(ctx, attr, "HTML §2.3.10 Media queries matches the environment",
                                               media_matches_environment);
                    JS_FreeValue(ctx, attr);
                    break;
                case MEDIA_ASK_URL:
                    /* Steps 4-5: urlRecord, and "if urlRecord is failure, then end the synchronous section,
                       and jump down to the failed with elements step below". */
                    s->pred = media_url_parse(ctx, s->candidate, s->src, false);
                    break;
                default:
                    /* Step 6: "if candidate has a type attribute whose value, when parsed as a MIME type ...,
                       represents a type that the user agent knows it cannot render, then end the synchronous
                       section, and jump down to the failed with elements step below". */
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
        /* Step 7: "set the currentSrc attribute to the result of applying the URL serializer to urlRecord". */
        JS_SetPropertyStr(ctx, st, "currentSrc", media_url_parse(ctx, s->candidate, s->src, true));
        media_forget_src(ctx, s);
        s->over = media_resource_value(ctx, st);
        STEP_GOTO(s->hdr.stage, MS_FETCH, NULL);
        JS_FreeValue(ctx, st);
        return JS_STEP_YIELD;   /* Step 8: "End the synchronous section" */
    }

    STEP_ARM(MS_FETCH);
        /* THE ONE UNKNOWABLE: whether the bytes at this address are a resource this user agent can render.
           Outcome 0 is the ordinary completion — the resource IS usable — because that is the arm a run with
           no forking policy takes and the one an @S candidate re-fire must not be diverted from. */
        if (concolic_is(s->over)) {
            rc = step_fork_run(ctx, &s->hdr, s->over, MEDIA_FETCH_OP, 2, JS_OUTCOME_REAL_UNSTATED, &arm);
            if (rc) { JS_FreeValue(ctx, st); return rc; }
        }
        JS_FreeValue(ctx, s->over);
        s->over = JS_UNDEFINED;
        if (arm != 0) {
            /* "If that algorithm returns without aborting this one, then the load failed" — and WHICH failure
               step that is belongs to the MODE, which is the second reason the mode had to survive step 11. */
            STEP_GOTO(s->hdr.stage, s->mode == MEDIA_MODE_CHILDREN ? MS_FAILED_EL : MS_FAILED_SRC, NULL);
            JS_FreeValue(ctx, st);
            return JS_STEP_YIELD;
        }
        /* The media data processing steps' "once enough of the media data has been fetched to determine the
           duration of the media resource": establish the timeline, set both positions to the earliest possible
           position, update the duration, and walk the ready state up to HAVE_ENOUGH_DATA — which is what a
           device with the whole resource available reports. Each transition queues its own events. */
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
        /* "Failed with media provider" / "Failed with attribute": "Take pending play promises and queue a
           media element task given the media element to run the dedicated media source failure steps with the
           result." Then "wait for the task queued by the previous step to have executed" and "return. The
           element won't attempt to load another resource until this algorithm is triggered again" — this
           machine has nothing after the wait, so the wait and the return are the same instruction. */
        media_failure(ctx, el, st);
        JS_FreeValue(ctx, st);
        return JS_STEP_DONE;

    STEP_ARM(MS_FAILED_EL); {
        JSValue cand;

        DCHECK(media_source_is(s->candidate),
               "§4.8.11.5's failed with elements step has no `source` element to fire at");
        /* "Failed with elements: Queue a media element task given the media element to fire an event named
           error AT CANDIDATE." At the `source` element, and the DEDICATED MEDIA SOURCE FAILURE STEPS DO NOT
           RUN: children mode never sets the media element's `error`, never rejects its play promises, and
           never ends the algorithm here — it goes looking for the next candidate. Conflating this label with
           the other two would report a `<video>` with one unusable `<source>` as MEDIA_ERR_SRC_NOT_SUPPORTED,
           and a page's `video.onerror` fallback would fire where a real browser fires `source.onerror`. */
        cand = element_wrap(ctx, lxb_dom_interface_element(s->candidate));
        media_queue_fire(ctx, cand, "error");
        JS_FreeValue(ctx, cand);
        STEP_GOTO(s->hdr.stage, MS_RESELECT, NULL);
        JS_FreeValue(ctx, st);
        return JS_STEP_YIELD;   /* "Await a stable state." */
    }

    STEP_ARM(MS_RESELECT); {
        /* Step 12: "forget the media element's media-resource-specific tracks" — the step that belongs to
           THIS synchronous section and not to the one step 26 jumps into, which is why MS_WAKE below does not
           share this arm. */
        realm_awaits(ctx, "HTMLMediaElement.prototype.textTracks",
                     "HTML §4.8.11.5 step 14's children mode step 12 must FORGET the media element's "
                     "media-resource-specific tracks before it looks for the next candidate — write that "
                     "step here");
        /* The `error` step 10 queued at the candidate has a listener, and step 11's await let it run — so the
           pointer is resolved against step 1's update rules before the search loop reads it. THIS ASSERTION
           USED TO BE ABOUT `candidate`, and the argument it carried — that the removable node is the one the
           `error` fired at — is retired rather than deleted: the node the search loop walks from is the node
           BEFORE POINTER, which after a candidate has been processed IS that candidate but after a run of
           non-`source` children is not, so the old assert was silent about exactly the positions this arm can
           actually be standing at. */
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

    /* STEP 22'S WAIT HAS ENDED AND STEP 23 HAS AWAITED A STABLE STATE — this is the synchronous section that
       resumes the algorithm, and the flow standing in it is a member of the ONE frontier like any other: it
       was enqueued by media_resume_selection as step 23's microtask, and nothing drove it here.
       WHAT THIS ARM MAY NOT DO IS RE-READ THE ELEMENT. Every field it needs was fixed when the wait ended and
       is carried: the MODE (children, set at the entry, because step 26 jumps back inside children mode and
       re-deriving it would let a `src` added during the wait change it), and the POINTER (the node before it,
       handed over as an argument, because what pointer stood before was the element's last child AT THE
       INSTANT the insertion landed, and that is a different node by the time this microtask runs). */
    STEP_ARM(MS_WAKE); {
        /* Step 24: "set the element's delaying-the-load-event flag back to true" — the second half of this
           algorithm's named residual; see the banner. */
        /* Step 25: "set the networkState back to NETWORK_LOADING". */
        st_set_int(ctx, st, "networkState", NETWORK_LOADING);
        MEDIA_POINTER_RESOLVE(s, lxb_dom_interface_node(element_of_value(el)));
        /* Step 26: "jump back to the find next candidate step above" — step 13, which is where this span
           starts and is why step 12's forget is NOT in it. */
        if (!media_find_next_candidate(s, el)) {
            /* The search loop reached the waiting step again, which is what the standard does when the node
               that ended the wait is not a usable `source`: the element re-parks at the end of its child
               list and waits for the next insertion there. */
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

/* "Invoke the media element's resource selection algorithm."
 *
 * STEPS 1-2 RUN HERE, IN THE INVOKING TASK, and the job is what step 3's "await a stable state" awaits. That
 * is what the algorithm's own first paragraph says — "one of the first steps in the algorithm is to return and
 * continue running the remaining steps in parallel", and the step that returns is step 3, not step 1.
 *
 * AND THE PLACEMENT IS LOAD-BEARING, NOT A TIDY-UP. §4.8.2's source element insertion steps invoke this only
 * "if parent is a media element that has no src attribute and whose networkState has the value NETWORK_EMPTY",
 * so `<video><source src=a><source src=b></video>` must invoke it from the FIRST child's insertion and not
 * from the second. With step 1 inside the enqueued job the network state was still NETWORK_EMPTY when the
 * second child arrived, and one element would have run two resource selection algorithms over one tree —
 * §scheduler's double-load, arriving for the same reason it always does: a step that became a work item was
 * read at the wrong time.
 *
 * AND THE JOB IS A MICROTASK, WHICH IS THE ONE THING ABOUT THIS FUNCTION THAT MUST NOT BE "CORRECTED". Step 3
 * is "AWAIT A STABLE STATE, allowing the task that invoked this algorithm to continue", and HTML §8.1.7.3
 * defines that in one sentence: "when an algorithm running in parallel is to AWAIT A STABLE STATE, the user
 * agent must QUEUE A MICROTASK that runs the following steps". It is not §4.8.11's media element task source —
 * that source is media_queue_task above, and it IS a task. The two are one algorithm apart and they are
 * different queues, so making this one a task would run the synchronous section behind every task already
 * standing (an expired timer, a delivered message) instead of at the next checkpoint, and `loadstart` would
 * reach the page after them rather than before. */
static void media_invoke_selection(JSContext *ctx, JSValueConst el)
{
    JSValueConst argv[2];
    JSValue fn, st = media_state(ctx, el);

    DCHECK(g_select_stepid >= 0, "§4.8.11.5 was invoked before its machine was registered");
    /* §4.8.11.5'S "ALWAYS INVOKED AS PART OF A TASK" IS NOW TRUE HERE BY CONSTRUCTION, AND THE ASSERTION THAT
       SAID OTHERWISE IS GONE WITH THE TWO THINGS IT NAMED. It stood here because step 3's await-a-stable-state
       is, per §8.1.7.3, a microtask the USER AGENT queues from an algorithm running in parallel — and
       §4.8.11.2's "if a media element is created with a src attribute, the user agent must IMMEDIATELY invoke
       the media element's resource selection algorithm" brought every `<video src>` in a page's own markup
       through media_element_parsed's walk, inside qjs_init, before the frontier exists. quickjs's platform enqueue
       routed an ownerless callback to the baseline list only when it was a TASK, so the microtask fell onto the
       global job list this engine never drains and qjs_begin aborted on it.
       Both halves this comment asked for have landed: the routing condition no longer asks `is_task`, and the
       adoption loop no longer asserts the list holds tasks only — it hands the hook the entry's own `is_task`,
       so a microtask is adopted onto the first flow as the microtask it was queued as. This line is deleted
       rather than relaxed: the invariant it protected is now established by the mechanism instead of by a
       caller remembering, which is the only reason an assertion may go. */
    st_set_int(ctx, st, "networkState", NETWORK_NO_SOURCE);   /* step 1 */
    st_set_bool(ctx, st, "showPoster", true);                 /* step 2 */
    /* A new run of the algorithm is not the run that parked at step 14's children mode waiting step, so the
       pointer that run was waiting on is not this one's to be woken at. */
    st_set_bool(ctx, st, "sourceWait", false);
    JS_FreeValue(ctx, st);
    fn = JS_NewCFunction2(ctx, NULL, "mediaResourceSelection", 2, JS_CFUNC_step, g_select_stepid);
    CHECK(!JS_IsException(fn), "§4.8.11.5: the resource selection task's callee could not be allocated");
    /* THE SECOND ARGUMENT IS THE ENTRY'S QUESTION, and undefined is an INVOCATION rather than an absent
       value: this machine has two entries and the other one is media_resume_selection's resumption, which
       passes a pointer there. A machine that had to ask the ELEMENT which it was would be asking at the wrong
       time — by the time this microtask runs the element's state has moved on. */
    argv[0] = el;
    argv[1] = JS_UNDEFINED;
    JS_EnqueueCallJob(ctx, fn, 2, argv);
    JS_FreeValue(ctx, fn);
}

/* THE OTHER ENTRY: §4.8.11.5 step 14's children mode step 23, "await a stable state", once step 22's "wait
 * until the node after pointer is a node other than the end of the list" has ended. It is the SAME algorithm
 * continuing — the same mode, the same pointer, the same element — and the flow it seeds is a work item on the
 * ONE frontier, ranked, preemptible and parkable exactly like the flow the invocation seeds. There is no
 * second queue here and no driver: this enqueues, and the scheduler decides.
 *
 * IT IS A MICROTASK FOR media_invoke_selection'S REASON, WHICH IS THE STANDARD'S. Step 23 is an AWAIT A
 * STABLE STATE, and HTML §8.1.7.3 "Processing model" defines that as a queued microtask — not §4.8.11's media
 * element task source, which is what media_queue_task is and which would put this behind every task already
 * standing.
 *
 * `before` IS THE NODE BEFORE POINTER AND IS CARRIED BECAUSE IT IS READ AT THE WRONG TIME OTHERWISE. At the
 * instant the insertion landed, pointer was between the element's then-last-child and the end of the list, so
 * the node before pointer is the inserted node's previous sibling AS IT WAS THEN; asking for the media
 * element's last child inside the microtask names the inserted node itself, or something appended after it
 * since, and the search loop would then start PAST the very node that ended the wait. NULL is not an absent
 * value here either: it is the standard's start-of-the-list node, which is what a media element that had no
 * children at all before this insertion leaves behind. */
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

/* ---- §4.8.11.5's MEDIA ELEMENT LOAD ALGORITHM ------------------------------------------------------------- */
static void media_load_algorithm(JSContext *ctx, JSValueConst el, JSValueConst st)
{
    int network = st_int(ctx, st, "networkState");

    /* Step 5: an abort event when the element was already fetching. */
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
            /* "Take pending play promises and reject pending play promises with the result and an AbortError"
               — a task with no fires at all, which is what an empty event list is. */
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
        /* "Update the duration attribute to NaN. The user agent will not fire a durationchange event for this
           particular change of the duration." */
        st_set_num(ctx, st, "duration", NAN);
    }
    st_set_num(ctx, st, "rate", st_num(ctx, st, "defaultRate"));
    JS_SetPropertyStr(ctx, (JSValue)st, "error", JS_NULL);
    st_set_bool(ctx, st, "canAutoplay", true);
    st_set_bool(ctx, st, "loadedData", false);
    media_invoke_selection(ctx, el);
}

/* ---- §4.8.11.2's TWO TRIGGERS, which are two ALGORITHMS at two MOMENTS ---------------------------------------
 *
 * "If a media element is created with a src attribute, the user agent must immediately invoke the media
 * element's resource selection algorithm. If a src attribute of a media element is set or changed, the user
 * agent must invoke the media element's media element load algorithm. (Removing the src attribute does not do
 * this, even if there are source elements present.)"
 *
 * Those are two sentences and they are not interchangeable: the first runs the RESOURCE SELECTION algorithm at
 * CREATION and the second runs the MEDIA ELEMENT LOAD algorithm on a CHANGE — the load algorithm aborts a
 * running selection, fires `abort` and `emptied`, rejects the pending play promises and only then invokes
 * selection, all of which is exactly wrong for an element that was created a moment ago and has none of it.
 * Every SCRIPTED entry to this file was already built and none of these two were, so a media element that
 * script never touched never loaded anything: `<video src=x>` with an `onerror` listener sat at NETWORK_EMPTY
 * forever, and the outcome fork §4.8.11.5 holds — the whole reason this component exists to the solver — was
 * reachable only from a bundle that assigned `.src` itself.
 *
 * INSERTION IS NOT THE MOMENT, AND THAT IS THE STANDARD'S OWN DISTINCTION RATHER THAN A READING OF IT. DOM
 * §4.2.3 defines INSERTION STEPS as a named hook ("Specifications may define insertion steps for all or some
 * nodes"), HTML uses it for exactly this family one element over — HTML §4.8.2 The source element's "The
 * source HTML element insertion steps, given insertedNode, are: … If parent is a media element that has no src
 * attribute and whose networkState has the value NETWORK_EMPTY, then invoke that media element's resource
 * selection algorithm." — and for the media
 * element itself it says CREATED instead. The difference is observable in both directions: a `<video src=x>`
 * built by `createElement` + `setAttribute` and never inserted still loads, and a `<video>` created with no
 * `src` that is later moved into a document does not. Hooking insertion would get both backwards.
 *
 * WHICH LEAVES ONE QUESTION FOR THIS ENGINE: WHERE AN ELEMENT IS CREATED WITH ITS ATTRIBUTES. Two places, and
 * only two. A SCRIPT-created element is created bare and gains `src` through §4.9's attribute change steps,
 * which is the chokepoint below. A PARSER-created one is created with its attributes inside lexbor — HTML
 * §13.2.6.1's "create an element for a token" ends by appending "each attribute in the given token to element"
 * — and lexbor's tree builder has no per-token hook, so this engine takes the parse BOUNDARY, which is the
 * seam html_script_parsed and declarative_shadow_parsed already stand at and is unobservable for their
 * reason: no page code runs between the start tag that created the element and the end of the parse that
 * produced it (a child navigable's load is the exception: core/dom/document.h's document_parsed residual). */

/* §4.9's ATTRIBUTE CHANGE STEPS for `src`, registered on element.c's element_attr_changed beside
   custom_elements_attribute_changed and slot_attribute_changed — the chokepoint every attribute write reaches,
   which is why the invocation is HERE and not in the reflection's setter: `v.src = url`, `v.setAttribute('src',
   url)` and `v.attributes.src.value = url` are one write of one attribute, and a setter-side call answers for
   the first spelling only.
   `val` IS THE OPERATION'S INPUT AND NOTHING ELSE READS IT: the parenthetical is a rule about the CHANGE, so
   presence of a new value is what decides whether an algorithm runs at all, while the address that algorithm
   loads is read at its own step 6 off the element, which is where §4.8.11.5 puts that read. */
void media_element_attr_changed(JSContext *ctx, lxb_dom_element_t *el, const char *ns, const char *local,
                                const char *val)
{
    JSValue wrap, st;

    if (!media_is_node(lxb_dom_interface_node(el))) return;
    if (ns != NULL || !local || strcmp(local, "src")) return;   /* the `src` CONTENT attribute, null namespace */
    if (!val) return;                    /* "(Removing the src attribute does not do this …)" */
    DCHECK(g_ready, "a media element's `src` changed before §4.8.11 was declared — the load algorithm it must "
                    "invoke lives on a state record this agent has no key for");
    wrap = node_wrap(ctx, lxb_dom_interface_node(el));
    st = media_state(ctx, wrap);
    media_load_algorithm(ctx, wrap, st);
    JS_FreeValue(ctx, st);
    JS_FreeValue(ctx, wrap);
}

/* §4.8.11.2's "CREATED WITH A SRC ATTRIBUTE", for the elements a PARSE created — the document's, from
 * document_install, and every fragment's, from element.c's markup machine.
 *
 * WHAT IT COSTS PER ELEMENT, WHICH IS THE REASON IT IS A WALK AND NOT A CREATION HOOK. This engine mints an
 * element wrapper LAZILY, and that is load-bearing rather than incidental: a hook that handed every created
 * element to C would put a wrapper in node.c's identity map for every node of every page, which is a per-node
 * heap cost on documents whose DOM already outweighs their heap by an order of magnitude and therefore a
 * paging cost on the cold tier. So the question is asked of the NODE: media_is_node is three integer compares
 * against interned ids, and the `src` test is lexbor's own attribute lookup on the element — no allocation, no
 * wrapper, and nothing retained. The walk is shadow-including, which adds one node_wrap_peek (a hash probe
 * that never mints) per element to ask whether it hosts a shadow root; a `<video src>` written inside a
 * `<template shadowrootmode>` is created by the parser exactly like any other, into the shadow tree, where the
 * plain child walk cannot see it.
 * ONLY a media element that actually carries `src` allocates: one wrapper, one state record, one job.
 *
 * AND WHAT IT ENQUEUES IS A JOB, NOT A DRIVE. media_invoke_selection is "invoke the media element's resource
 * selection algorithm" as the task §4.8.11.5's own first paragraph says it is ("This algorithm is always
 * invoked as part of a task"), so a parsed document with fifty `<video src>` elements adds fifty work items to
 * the one frontier and runs none of them here — each is a flow that forks at the media data processing steps
 * on its own turn, and the walk that seeded them returns in O(nodes) with no page code having run.
 *
 * PRESENCE, NOT VALUE, is the condition: `<video src="">` IS created with a src attribute, and §4.8.11.5's
 * attribute mode is where the empty string is answered — with a `loadstart` and an `error`, which is exactly
 * what a producer that could not tell an empty `src` from no candidate at all used to deny it.
 *
 * AND IT CARRIES §4.8.2's SOURCE ELEMENT INSERTION STEPS FOR THE SAME PARSE, because those are what start a
 * `<video>` that has no `src` and only `<source>` children — the shape every page that ships more than one
 * codec is written in. A parser-inserted `<source>` reaches no mutation chokepoint, so the insertion steps
 * that would have invoked the algorithm from the FIRST such child never ran and that whole family of elements
 * sat at NETWORK_EMPTY exactly as `<video src>` did before 09849674. Asking it here rather than per `<source>`
 * is the same statement in one place: media_invoke_selection's step 1 leaves the element at NETWORK_NO_SOURCE,
 * which is precisely the condition under which those steps decline to invoke it a second time. */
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

/* ---- §4.8.2 The source element's SOURCE ELEMENT INSERTION STEPS ---------------------------------------------
 *
 * "The source HTML element insertion steps, given insertedNode, are: Let parent be insertedNode's parent. If
 * parent is a media element that has no src attribute and whose networkState has the value NETWORK_EMPTY, then
 * invoke that media element's resource selection algorithm. …"
 *
 * THE ELLIPSIS IS A THIRD STEP AND NOT A TRIM FOR WIDTH: "If parent is a picture element, then for each child
 * of parent's children, if child is an img element, then count this as a relevant mutation for child." It is
 * BUILT, one component over — core/html/html_image.c runs it from the same drain entry, one line after this
 * one — so the quotation stops here because the step belongs to that file and not because nothing does it.
 * This banner carried §4.8.12 for eight of its ten citations, which is HTML §4.8.12 The map element; the one
 * site below that spelled it §4.8.2 with the section's own title beside it was the file's only correct one,
 * and diffing the siblings against each other is what found the other eight.
 *
 * It runs from DOM §4.2.3's drain, as every HTML element insertion steps entry does (html_script_prepare,
 * iframe_create_navigable): the drain runs in the inserted node's document realm rather than in whichever
 * realm performed the write, per node at a rest point that can yield and fork. */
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
        /* THE OTHER CONSUMER OF THIS EVENT, which the standard states inside §4.8.11.5 rather than here:
           §4.8.11.5 step 14's children mode step 22, "wait until the node after pointer is a node other than
           the end of the list". This element is parked at that step, and this insertion is the only thing
           that can end it.
           WHAT THE PARKED POINTER IS, AND WHY THERE IS NOTHING RECORDED TO COMPARE AGAINST. The search loop
           reaches step 18 only when the node after pointer is the end of the list, and step 1's update rules
           keep it there: removing the node before pointer leaves pointer between the new last child and the
           end of the list, the end of the list is not a node and so cannot be removed, and an insertion
           anywhere else moves nothing. So the pointer of a WAITING media element is the END OF ITS CHILD
           LIST, and `sourceWait` alone states it — there is no ordinal here to be renamed by a page that
           mutates the list, which is the one thing a recorded position could not have survived.
           SO THE WAKE CONDITION IS ONE QUESTION: DID THIS INSERTION LAND AT THE POINTER. Step 1's remaining
           rule is "if a new node is inserted or moved between the two nodes that define pointer, let pointer
           be the point between the node before pointer and the new node" — "in other words, insertions at
           pointer go after pointer" — and the two nodes defining pointer here are the last child and the end
           of the list, so an insertion between them is exactly an insertion that becomes the last child. A
           `source` inserted anywhere else leaves the node after pointer the end of the list and the standard
           goes on waiting, which is why this is a test and not an unconditional resume.
           `sourceWait` IS CLEARED HERE, SYNCHRONOUSLY, AND NOT IN THE RESUMED FLOW. The wait has ended at
           this instant; leaving the flag up until the microtask ran would let a second `source` appended in
           this same task seed a SECOND resumption of ONE algorithm — media_invoke_selection's banner records
           the same defect one step up, and it is the same defect: a step that became a work item read at the
           wrong time.
           A NAMED RESIDUAL. WHAT IS NOT COVERED: step 22 waits for the node after pointer to be "a node other
           than the end of the list" and says NODE, so appending a `<div>` to a waiting media element ends the
           wait too — the search loop then walks past it, finds no `source`, and re-parks, having queued step
           20's task and flickered networkState through NETWORK_LOADING on the way. This function is §4.8.2's
           SOURCE element insertion steps, so it never sees that insertion. WHAT THE NEXT DIFF BUILDS: the
           same call from the insertion steps of any node whose parent is a media element, which is a question
           for the node-insertion drain core/dom/element.c owns rather than for this entry — grep that drain
           before building to this clause. HOW ITS ABSENCE WOULD SHOW: a page that appends a non-`source`
           child to a waiting `<video>` and reads `networkState` on the next turn sees NETWORK_NO_SOURCE where
           a real browser has already been through NETWORK_LOADING and back. */
        lxb_dom_node_t *ins = lxb_dom_interface_node(el);

        if (ins->next == NULL) {
            st_set_bool(ctx, st, "sourceWait", false);
            media_resume_selection(ctx, wrap, ins->prev);
        }
    }
    JS_FreeValue(ctx, st);
    JS_FreeValue(ctx, wrap);
}

/* ---- the members ------------------------------------------------------------------------------------------- */

/* MAGICS for the getters that share one body — a getter is one C function over the state record's fields. */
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
    /* §4.8.11.8: "a media element is muted if … its muted state is true, or its muted state is `default` and
       it has a muted content attribute" — three states, one boolean answer. */
    case MG_MUTED: {
        int m = st_int(ctx, st, "muted");
        bool muted;

        if (m == MUTED_DEFAULT) {
            muted = element_attr_present(ctx, this_val, "muted");
        } else {
            muted = m == MUTED_TRUE;
        }
        out = JS_NewBool(ctx, muted);
        break;
    }
    /* §4.8.11.8's ENDED PLAYBACK. The modelled resource is unbounded, so the current playback position can
       never be the end of it — which is the same answer a real browser gives for a live stream. */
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

/* §4.8.11.6's `duration`: the modelled device's own answer, carried as the EXAMPLE of a concolic keyed on the
   resource — so `if (v.duration > 60)` forks into the world where the resource is long instead of collapsing
   onto one modelled number. concolic_source_wrap hands back the plain double where no source overlay is
   installed, which is what keeps this component testable against the standard. */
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

/* §4.8.11.6's `currentTime` getter: "the media element's default playback start position, unless that is zero,
   in which case the element's official playback position". */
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

/* §4.8.11.9's SEEK, which the currentTime setter and fastSeek() both perform. The seekable ranges are one
   range over the whole timeline once the metadata is known, so a position at or after zero is always in one;
   with no metadata there are no ranges at all and step 8 sets `seeking` back to false and returns. */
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
    /* The media data for the new position is available the moment the position moves — the modelled device
       holds the whole resource — so the synchronous section runs with nothing to wait for. */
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

/* §4.8.11.9's `fastSeek(time)`: "seek to the time given by time, with the approximate-for-speed flag set". The
   flag lets a user agent snap to a nearby key frame; the modelled device has no frames to snap to, so the
   adjusted position is the requested one — which the spec's own constraint (the adjustment must stay on the
   same side of the current position) permits exactly. */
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

/* §4.8.11.6's `getStartDate()`: "return a new Date object representing the current timeline offset". The
   modelled resource declares no start date, so the offset is NaN and the Date is an invalid one — which is
   exactly what a real browser answers for a file with no explicit time and date. */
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

/* The three TimeRanges getters — each mints a NEW object, which §4.8.11.8 enshrines ("returning a new object
   each time is a bad pattern … only enshrined here as it would be costly to change it"). */
enum { MR_BUFFERED = 0, MR_SEEKABLE, MR_PLAYED };

static JSValue js_media_ranges(JSContext *ctx, JSValueConst this_val, int magic)
{
    JSValue st = media_state_of(ctx, this_val, "a TimeRanges attribute"), out;

    if (JS_IsException(st)) return st;
    out = media_ranges_for(ctx, st, magic == MR_PLAYED);
    JS_FreeValue(ctx, st);
    return out;
}

/* §4.8.11.2's `srcObject` setter: "set this's assigned media provider object to the given value. Invoke this's
   media element load algorithm." The IDL type is `(MediaStream or MediaSource or Blob)?`, and of those three
   only Blob exists in this build — so a page can only ever hand over a Blob or null, and the value is stored
   as it arrives rather than brand-checked against two interfaces that are honestly absent. */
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

/* §4.8.11.13 User interface's `volume` setter: "If the given value is not in the range 0.0 to 1.0 inclusive,
   then throw an `IndexSizeError` DOMException." — then set the playback volume, which fires `volumechange`
   when the value CHANGES and does nothing at all when it does not. */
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

/* §4.8.11.13's `muted` setter: "set the muted state of this to the given value", which is the three-valued
   state going to true or false and a `volumechange` when it changed. */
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

/* §4.8.11.8's two playback rates. Both fire `ratechange` when they change value; `playbackRate` additionally
   throws a NotSupportedError for a rate this user agent does not support, and this one supports every finite
   rate because it renders no audio to resample. */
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

/* §4.8.11.8's `preservesPitch`: "the setter steps are to correspondingly switch the pitch-preserving algorithm
   on or off". There is no audio to pitch-shift, so what the flag switches is the value the getter reads back,
   which is the whole of what a page can observe. */
static JSValue js_media_set_pitch(JSContext *ctx, JSValueConst this_val, JSValueConst val, int magic)
{
    JSValue st = media_state_of(ctx, this_val, "preservesPitch");

    (void)magic;
    if (JS_IsException(st)) return st;
    st_set_bool(ctx, st, "preservesPitch", JS_ToBool(ctx, val) != 0);
    JS_FreeValue(ctx, st);
    return JS_UNDEFINED;
}

/* §4.8.11.3's `canPlayType(type)`. */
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
    /* An UNKNOWN type is still a type: concolic_name_cstr gives the SHAPE, which is a real, stable string, and
       the answer for a container nobody recognises is the empty string — the honest answer for a type nobody
       has pinned, and the same rule matchMedia applies to an unknown query. */
    type = concolic_name_cstr(ctx, argv[0]);
    if (!type) return JS_EXCEPTION;
    out = JS_NewString(ctx, device_can_play(type));
    JS_FreeCString(ctx, type);
    return out;
}

/* §4.8.11.5's `load()`. */
static JSValue js_media_load(JSContext *ctx, JSValueConst this_val, int argc, JSValueConst *argv, int magic)
{
    JSValue st = media_state_of(ctx, this_val, "load");

    (void)argc; (void)argv; (void)magic;
    if (JS_IsException(st)) return st;
    media_load_algorithm(ctx, this_val, st);
    JS_FreeValue(ctx, st);
    return JS_UNDEFINED;
}

/* §4.8.11.8's `play()` and its INTERNAL PLAY STEPS. The promise is created here and appended to the list of
   pending play promises; every settlement of it happens in a queued task, which is what the spec says and what
   keeps a resolve out of this C body. */
static JSValue js_media_play(JSContext *ctx, JSValueConst this_val, int argc, JSValueConst *argv, int magic)
{
    JSValue st = media_state_of(ctx, this_val, "play"), promise, error, pair, list;
    JSValue funcs[2];
    int ready;

    (void)argc; (void)argv; (void)magic;
    if (JS_IsException(st)) return st;

    /* Step 2: "if the media element's error attribute is not null and its code is
       MEDIA_ERR_SRC_NOT_SUPPORTED, then return a promise rejected with a NotSupportedError". */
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
            /* A promise REJECTED WITH a value. The resolving function is called AS A CALL-ROOT FLOW, never as
               a C activation: JS_Call from here has no flow base under it, which is what every other host
               delivery in this engine avoids for the same reason. */
            if (JS_CallAsFlow(ctx, funcs[1], rejected) < 0) JS_FreeValue(ctx, JS_GetException(ctx));
            JS_FreeValue(ctx, funcs[0]);
            JS_FreeValue(ctx, funcs[1]);
            JS_FreeValue(ctx, rejected);
            return promise;
        }
    }
    JS_FreeValue(ctx, error);

    /* Step 5: "let promise be a new promise and append promise to the list of pending play promises". */
    promise = JS_NewPromiseCapability(ctx, funcs);
    if (JS_IsException(promise)) { JS_FreeValue(ctx, st); return promise; }
    pair = JS_NewArray(ctx);
    CHECK(!JS_IsException(pair), "§4.8.11.8: OOM appending a pending play promise");
    JS_SetPropertyUint32(ctx, pair, 0, funcs[0]);
    JS_SetPropertyUint32(ctx, pair, 1, funcs[1]);
    list = JS_GetPropertyStr(ctx, st, "playPromises");
    JS_SetPropertyUint32(ctx, list, arr_len(ctx, list), pair);
    JS_FreeValue(ctx, list);

    /* The INTERNAL PLAY STEPS. */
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
        /* "The media element is already playing": take the pending play promises and queue a task to resolve
           them, with no event at all. */
        static const char *const NONE[] = { "" };

        media_queue_task(ctx, this_val, media_event_list(ctx, NONE, 0), media_take_play_promises(ctx, st),
                         MTA_RESOLVE);
    }
    st_set_bool(ctx, st, "canAutoplay", false);
    JS_FreeValue(ctx, st);
    return promise;
}

/* §4.8.11.8's `pause()` and its INTERNAL PAUSE STEPS. */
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

/* ---- declare / install --------------------------------------------------------------------------------------- */

/* §4.8.11's REFLECTIONS, which the IDL puts on HTMLMediaElement and not on the two interfaces that inherit
   them. They were on HTMLAudioElement.prototype and HTMLVideoElement.prototype — two copies of one member,
   which is what `Object.getOwnPropertyDescriptor(HTMLVideoElement.prototype, 'src')` returning a descriptor
   makes visible in this engine and undefined in a browser.
   `src` IS here now. It was excluded on the grounds that its setter carries a step no plain reflection can —
   "if a src attribute of a media element is set or changed, invoke the media element load algorithm" — and
   that is not the SETTER's step: it is §4.9's attribute change steps, which media_element_attr_changed already
   owns so that `v.setAttribute('src', u)` loads too. What actually kept it out is that the IDL says
   `[CEReactions, ReflectURL] attribute USVString src` and the registry had no URL kind, so the hand-written
   getter answered the RAW attribute — `<video src="/a.mp4">` read back `/a.mp4` where every browser answers
   the absolute URL. Both bodies are deleted; the kind carries it. */
/* §4.8.11.5's `preload`. Its EMPTY value default is the Automatic state, and its missing and invalid value
   defaults are the one place in this file where the standard hands the decision over: "The attribute's missing
   value default and invalid value default are both implementation-defined, though the Metadata state is
   suggested as a compromise between reducing server load and providing an optimal user experience." So Metadata
   is the section's OWN suggestion taken, not a guess — and it is observable, since §2.6.1's getter answers
   `<video>.preload` with that state's keyword. */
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
    /* §4.8.11's `loading`, WHICH WAS A HAND-WRITTEN ACCESSOR PAIR IN THIS FILE. Its getter already knew it had
       to answer a canonical keyword — it said so, citing §2.6.1 — and implemented that by comparing the raw
       attribute against "lazy" with a private ASCII fold, which is a third copy of §2.3.3 and could not be
       reached by the `<img>` and `<iframe>` reflections of the same attribute. Both bodies are deleted; the
       kind carries it, and core/html/lazy_loading_attribute.c carries §2.5.7's table for all three. */
    { "loading",     "loading",     REFLECT_ENUM, .en = &LAZY_LOADING_ATTRIBUTE },
    { "autoplay",    "autoplay",    REFLECT_BOOL },
    { "loop",        "loop",        REFLECT_BOOL },
    { "controls",    "controls",    REFLECT_BOOL },
    { "defaultMuted", "muted",      REFLECT_BOOL },
};

/* §4.8.11's constants. Web IDL puts a `const` on BOTH the interface object and the prototype. */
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

/* The four members of §4.8.11.10 and §4.8.11.11 this build does not have, asserted absent per realm rather
   than left as a silence the auditor and the next reader each have to re-derive. */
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
    /* `element`, THE ROW THAT RELEASES THIS, and never this file — core/platform.c's list is a list of
       DECLAREs and RELEASEs that file itself calls, and this component has neither: its declaration is
       reached from element_init (the `element` row's declare column) and its release from element_free
       (that row's release column), so `element` is whose release gives this slot back. A sub-component
       names the row that releases it — core/agent_state.h. */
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
    /* HTML §4.8.11.8 Playing the media resource: `Promise<undefined> play()`. Web IDL §3.7.7 Operations'
       create an operation function rejects for the whole call, and js_media_play does that for exactly ONE of
       its two failures: step 2's NotSupportedError is already a rejected promise there, while the receiver
       check it opens with returns JS_EXCEPTION, so `HTMLMediaElement.prototype.play.call({})` threw where a
       browser rejects. Declaring the return type is what makes the two answer alike, rather than teaching the
       body a second copy of the rule. */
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

    /* MediaError.prototype and TimeRanges.prototype first — neither inherits from anything but Object, and
       both are minted by algorithms on the media element's own prototype. */
    proto = JS_NewObject(ctx);
    CHECK(!JS_IsException(proto), "MediaError.prototype could not be allocated");
    idl_interface_tag(ctx, proto, "MediaError");
    JS_SetPropertyFunctionList(ctx, proto, ERROR_CONSTS,
                               (int)(sizeof(ERROR_CONSTS) / sizeof(ERROR_CONSTS[0])));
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

    /* §4.8.11's `interface HTMLMediaElement : HTMLElement`. */
    proto = JS_NewObjectProto(ctx, html_proto);
    CHECK(!JS_IsException(proto), "HTMLMediaElement.prototype could not be allocated");
    idl_interface_tag(ctx, proto, "HTMLMediaElement");
    JS_SetPropertyFunctionList(ctx, proto, MEDIA_CONSTS,
                               (int)(sizeof(MEDIA_CONSTS) / sizeof(MEDIA_CONSTS[0])));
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
    /* HTMLMediaElement's interface object goes up through the DOM's installer, which is what every other
       element interface object in this build uses — so `HTMLVideoElement` and `HTMLMediaElement` sit on the
       same [[Prototype]] rather than one of them being reachable a different way. The CONSTANTS are placed on
       it before it goes, because Web IDL puts a `const` on the interface object as well as the prototype. */
    proto = media_element_proto(ctx);
    ctor = idl_interface_object(ctx, "HTMLMediaElement", proto);
    CHECK(!JS_IsException(ctor), "the HTMLMediaElement interface object could not be allocated");
    JS_SetPropertyFunctionList(ctx, ctor, MEDIA_CONSTS,
                               (int)(sizeof(MEDIA_CONSTS) / sizeof(MEDIA_CONSTS[0])));
    node_install_interface_ctor(ctx, global, "HTMLMediaElement", proto, ctor);
    JS_FreeValue(ctx, proto);

    proto = JS_GetClassProto(ctx, g_error_class);
    DCHECK(!JS_IsNull(proto), "MediaError was installed in a realm with no prototype for it");
    ctor = idl_interface_object(ctx, "MediaError", proto);
    CHECK(!JS_IsException(ctor), "the MediaError interface object could not be allocated");
    JS_SetPropertyFunctionList(ctx, ctor, ERROR_CONSTS,
                               (int)(sizeof(ERROR_CONSTS) / sizeof(ERROR_CONSTS[0])));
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
    /* The prototypes are the REALMS' — each goes with its context. */
    JS_FreeAtomRT(rt, g_atom_state);
    g_atom_state = JS_ATOM_NULL;
    JS_FreeValueRT(rt, g_state_key);
    g_state_key = JS_UNDEFINED;
    g_refl_base = g_id_load = g_id_can_play = g_id_play = g_id_pause = g_id_fast_seek = -1;
    g_id_start_date = g_id_range_start = g_id_range_end = -1;
    g_set_src_object = g_set_current_time = g_set_volume = g_set_muted = -1;
    g_set_rate = g_set_default_rate = g_set_pitch = -1;
    /* BELOW THE GUARD ABOVE, AND THAT IS THE CONTRACT: this says THE SLOTS THIS FILE DECLARED have been
       given back, so a component whose init never ran has nothing to say here and agent_state_reached
       refuses a file with no declarations under the row. */
    /* AND THE CASCADE REACHED THIS FILE — the claim that entitles element_free's last line to put this
       file's class back, and which that line REFUSES to proceed without. The class id is NOT reset here:
       the undo is the one reset, computed from the registry that already holds this slot's address and
       kind, and a line here as well would be the second resetter it exists to stop being kept by hand.
       See core/agent_state.h's agent_state_reached. */
    agent_state_reached("element");
}
