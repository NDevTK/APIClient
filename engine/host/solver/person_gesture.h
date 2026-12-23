/* The person's acts a path performed, as the steps another person performs to do them again: a click is one step and not
 * the moves, press and release a window relays. See person_gesture.c. */
#ifndef ENGINE_HOST_SOLVER_PERSON_GESTURE_H
#define ENGINE_HOST_SOLVER_PERSON_GESTURE_H

#include <stdbool.h>

#include "quickjs.h"

/* What a gesture is so far. A press takes the moves before it into its step, and its release on the element pressed makes it a
   click. */
typedef enum { GESTURE_NONE, GESTURE_MOVE, GESTURE_PRESS, GESTURE_CLICK, GESTURE_RELEASE, GESTURE_KEYS, GESTURE_WHEEL,
               GESTURE_OTHER } GestureKind;

/* Whether an act of `kind` on the element of the gesture's newest act (`same`) goes on with a gesture that is `*g`, which it
   then makes what it is; else it begins one, `*g`. */
bool person_gesture_extends(GestureKind *g, const char *kind, bool same);

/* One gesture of a path: what it is, its newest target's recipe name (solver/recipe.h's `A`), its element's locator and frames
   as listener_act.h states them (`frames` the array's elements, NULL for the top document), its text (what keys typed, or another act's detail,
   JSON), and how many drives and modelled acts the path had performed before it. Its strings are owned. */
typedef struct PersonGesture { GestureKind g; char *target, *kind, *locator, *frames, *text; int drives, modelled; } PersonGesture;
typedef struct { PersonGesture *v; int n; } PersonGestures;

/* Adds the act the person performed in the realm `ctx`, whose arguments are borrowed. */
void  person_gestures_add(JSContext *ctx, PersonGestures *l, const char *kind, const char *target, const char *locator,
                          const char *detail, int drives, int modelled);
/* `dst`, which holds none, takes a copy of `src`'s; and gives them back. */
void  person_gestures_copy(PersonGestures *dst, const PersonGestures *src);
void  person_gestures_release(PersonGestures *l);
/* Whether one is more than a move of the pointer: something the person chose to do. */
bool  person_gestures_acted(const PersonGestures *l);
/* `p` as an act of an act list (listener_act.h's grammar), malloc'd. */
char *person_gesture_json(const PersonGesture *p);

#endif
