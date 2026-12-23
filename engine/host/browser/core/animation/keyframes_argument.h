/* Web Animations Level 1 §6.6.3 "Processing a keyframes argument": the page's keyframes object read into a keyframe list, as a
 * part of the step machine that takes the argument. Every read and every conversion is the page's code. */
#ifndef ENGINE_HOST_BROWSER_CORE_ANIMATION_KEYFRAMES_ARGUMENT_H
#define ENGINE_HOST_BROWSER_CORE_ANIMATION_KEYFRAMES_ARGUMENT_H

#include <stdbool.h>
#include <stdint.h>

#include "quickjs.h"
#include "quickjs-step.h"
#include "core/animation/keyframe_list.h"
#include "core/idl_iter.h"

typedef struct {
    IterCursor items;     /* the array form's keyframes */
    IterCursor values;    /* the values of one member of the object form */
    JSValue    src;       /* the keyframe-like object being read (owned) */
    JSValue    names;     /* its members to read, as property keys: an array of the engine's own */
    JSValue    frame;     /* what was read of it: css property name -> value, or -> an array of them */
    JSValue    frames;    /* the array form's finished keyframes */
    JSValue    seq;       /* the member's sequence, while `values` walks it */
    JSValue    raw, list; /* the value being converted, and the member's converted so far */
    JSValue    keys;      /* the own keys being tested */
    uint32_t   i, n, list_n, frames_n;
    uint8_t    phase;
    uint8_t    lists;     /* §6.6.3's allow lists: the object form */
} KeyframesArgument;

/* An argument not yet read, in a state whose storage holds nothing. */
void keyframes_argument_begin(KeyframesArgument *a);
void keyframes_argument_visit(JSContext *ctx, KeyframesArgument *a, JSStepVisit *v);
/* Reads `object` (an Object) on: >0 a request the caller returns, 0 when the whole argument is read, or -1 with a throw live. */
int keyframes_argument_run(JSContext *ctx, JSStepHdr *hdr, KeyframesArgument *a, JSValueConst object, JSValue in,
                           JSValue **out_cb, int *out_argc);
/* §6.6.3's keyframes of what was read, into `out`: their properties as declared, shorthands kept, a keyframe the page gave no
   offset marked automatic with its computed one. False with a TypeError live. The caller releases the list. */
bool keyframes_argument_take(JSContext *ctx, KeyframesArgument *a, KeyframeList *out);

/* §5.3.3 "Calculating computed keyframes"' "compute missing keyframe offsets" over `l`'s automatic keyframes. */
void keyframes_compute_offsets(KeyframeList *l);

#endif
