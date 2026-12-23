/* solver/person_gesture.c — the person's acts of a path as steps (see person_gesture.h). */
#include <stdlib.h>
#include <string.h>

#include "check.h"
#include "core/events/listener_act.h"
#include "core/json_buf.h"
#include "solver/person_gesture.h"
#include "solver/reclaim.h"

bool person_gesture_extends(GestureKind *g, const char *kind, bool same)
{
    const GestureKind was = *g;

    if (!strcmp(kind, "move") || !strcmp(kind, "pointer-leave")) {
        if (was == GESTURE_PRESS) return true;
        *g = GESTURE_MOVE;
        return was == GESTURE_MOVE;
    }
    if (!strcmp(kind, "press")) {
        *g = GESTURE_PRESS;
        return was == GESTURE_MOVE;
    }
    if (!strcmp(kind, "release")) {
        *g = was == GESTURE_PRESS && same ? GESTURE_CLICK : GESTURE_RELEASE;
        return *g == GESTURE_CLICK;
    }
    *g = !strcmp(kind, "key") ? GESTURE_KEYS : !strcmp(kind, "wheel") ? GESTURE_WHEEL : GESTURE_OTHER;
    return *g == was && *g != GESTURE_OTHER && same;
}

static char *copied(const char *s)
{
    char *out = s ? reclaim_strdup(s) : NULL;

    CHECK(!s || out, "person gesture: OOM keeping a gesture");
    return out;
}

/* What a key of `detail` typed, or its name in brackets where it typed none, malloc'd; empty for its release. */
static char *key_text(JSContext *ctx, const char *detail)
{
    JSValue d = JS_ParseJSON(ctx, detail, strlen(detail), "<key act>"), v;
    const char *text, *key;
    JsonBuf b = { 0 };
    char *out;

    CHECK(!JS_IsException(d), "person gesture: a key act's detail is no JSON object");
    v = JS_GetPropertyStr(ctx, d, "pressed");
    if (!JS_ToBool(ctx, v)) {
        JS_FreeValue(ctx, d);
        return copied("");
    }
    text = JS_ToCString(ctx, v = JS_GetPropertyStr(ctx, d, "text"));
    JS_FreeValue(ctx, v);
    key = JS_ToCString(ctx, v = JS_GetPropertyStr(ctx, d, "key"));
    JS_FreeValue(ctx, v);
    CHECK(text && key, "person gesture: OOM reading a key act");
    if (*text && (unsigned char)*text >= 0x20) json_buf_raw(&b, text);
    else { json_buf_raw(&b, "<"); json_buf_raw(&b, key); json_buf_raw(&b, ">"); }
    JS_FreeCString(ctx, text);
    JS_FreeCString(ctx, key);
    JS_FreeValue(ctx, d);
    out = json_buf_take(&b);
    CHECK(out, "person gesture: OOM reading a key act");
    return out;
}

void person_gestures_add(JSContext *ctx, PersonGestures *l, const char *kind, const char *target, const char *locator,
                         const char *detail, int drives, int modelled)
{
    PersonGesture *p = l->n ? &l->v[l->n - 1] : NULL;
    GestureKind g = p ? p->g : GESTURE_NONE;
    char *text = NULL;

    if (!person_gesture_extends(&g, kind, p && !strcmp(p->target, target)) || p->drives != drives ||
        p->modelled != modelled) {
        PersonGesture *grown = reclaim_realloc(l->v, (size_t)(l->n + 1) * sizeof *grown);

        CHECK(grown, "person gesture: OOM keeping a gesture");
        l->v = grown;
        p = &l->v[l->n++];
        *p = (PersonGesture){ .drives = drives, .modelled = modelled };
        /* One that another act stands between is begun anew. */
        g = GESTURE_NONE;
        (void)person_gesture_extends(&g, kind, false);
    }
    p->g = g;
    if (g == GESTURE_KEYS) {
        char *more = key_text(ctx, detail);
        size_t n = p->text ? strlen(p->text) : 0;

        text = reclaim_malloc(n + strlen(more) + 1);
        CHECK(text, "person gesture: OOM keeping what keys typed");
        if (n) memcpy(text, p->text, n);
        strcpy(text + n, more);
        free(more);
    } else if (g == GESTURE_OTHER) text = copied(detail);
    /* A move inside a press leaves the element pressed the gesture's. */
    if (g != GESTURE_PRESS || !strcmp(kind, "press")) {
        char *f = listener_act_frames(ctx);

        free(p->target); free(p->locator); free(p->frames); free(p->kind);
        p->target = copied(target);
        p->locator = copied(locator);
        p->kind = copied(kind);
        p->frames = *f ? copied(f) : NULL;
        free(f);
    }
    free(p->text);
    p->text = text;
}

void person_gestures_copy(PersonGestures *dst, const PersonGestures *src)
{
    DCHECK(dst->n == 0, "a path's gestures were copied over ones it already had");
    if (!src->n) return;
    dst->v = reclaim_malloc((size_t)src->n * sizeof *dst->v);
    CHECK(dst->v, "person gesture: OOM copying a path's gestures");
    for (int i = 0; i < src->n; i++) {
        PersonGesture *p = &dst->v[i];

        *p = src->v[i];
        p->target = copied(p->target); p->kind = copied(p->kind); p->locator = copied(p->locator);
        p->frames = copied(p->frames); p->text = copied(p->text);
    }
    dst->n = src->n;
}

void person_gestures_release(PersonGestures *l)
{
    for (int i = 0; i < l->n; i++) {
        PersonGesture *p = &l->v[i];

        free(p->target); free(p->kind); free(p->locator); free(p->frames); free(p->text);
    }
    free(l->v);
    *l = (PersonGestures){ 0 };
}

bool person_gestures_acted(const PersonGestures *l)
{
    for (int i = 0; i < l->n; i++) if (l->v[i].g != GESTURE_MOVE) return true;
    return false;
}

char *person_gesture_json(const PersonGesture *p)
{
    /* A move, press or release alone is the event a listener of it runs on. */
    static const char *const TYPE[] = { [GESTURE_MOVE] = "mouseover", [GESTURE_PRESS] = "mousedown", [GESTURE_CLICK] = "click",
                                        [GESTURE_RELEASE] = "mouseup" };
    const char *type = p->g == GESTURE_MOVE || p->g == GESTURE_PRESS || p->g == GESTURE_CLICK || p->g == GESTURE_RELEASE
                           ? TYPE[p->g] : NULL;
    JsonBuf b = { 0 };
    char *out;

    DCHECK(p->g != GESTURE_NONE, "a gesture of no act was stated");
    json_buf_raw(&b, "{"); json_buf_key(&b, "kind");
    json_buf_str(&b, p->g == GESTURE_CLICK ? "click" : type ? "dispatch" : p->g == GESTURE_KEYS ? "keys" : p->kind);
    json_buf_raw(&b, ","); json_buf_key(&b, "target"); json_buf_str(&b, p->locator);
    if (type) { json_buf_raw(&b, ","); json_buf_key(&b, "type"); json_buf_str(&b, type); }
    if (p->g == GESTURE_KEYS) { json_buf_raw(&b, ","); json_buf_key(&b, "text"); json_buf_str(&b, p->text); }
    if (p->g == GESTURE_OTHER) { json_buf_raw(&b, ","); json_buf_key(&b, "detail"); json_buf_raw(&b, p->text); }
    if (p->frames) { json_buf_raw(&b, ","); json_buf_key(&b, "frames"); json_buf_raw(&b, "["); json_buf_raw(&b, p->frames); json_buf_raw(&b, "]"); }
    json_buf_raw(&b, ","); json_buf_key(&b, "by"); json_buf_str(&b, "person");
    json_buf_raw(&b, "}");
    out = json_buf_take(&b);
    CHECK(out, "person gesture: OOM stating a gesture");
    return out;
}
