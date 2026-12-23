/* The live objects of one kind that the tree's algorithms adjust: DOM §5.6's live ranges and §6.1's NodeIterators
 * (Blink's Document::ranges_ and node_iterators_, both sets of weak members). A member is borrowed and its finalizer
 * takes it out, so the set keeps nothing alive.
 *
 * One set serves every world, so each row states the timeline that made its object, and a walk asks live_set_here of
 * each row: an object another timeline made is absent in the asking one, and its record would take that world's
 * adjustment uncaptured, since a delta holds nothing of an object younger than its own flow's fork. An owner declares
 * its set STATIC_REGISTRY (solver/static_guard.h). */
#ifndef ENGINE_HOST_BROWSER_CORE_DOM_LIVE_SET_H
#define ENGINE_HOST_BROWSER_CORE_DOM_LIVE_SET_H

#include <stdbool.h>

#include "quickjs.h"
#include "solver/flow.h"   /* FlowCreation */

typedef struct { JSValueConst obj; FlowCreation creator; } LiveRow;
typedef struct { LiveRow *rows; int n, cap; } LiveSet;

void live_set_add(LiveSet *s, JSValueConst obj);
void live_set_remove(LiveSet *s, JSValueConst obj);
/* Whether row `i` is an object of the asking timeline that no standing collection is about to free. */
bool live_set_here(JSContext *ctx, const LiveSet *s, int i);
/* Gives the rows' storage back; the set must be empty. */
void live_set_drop(LiveSet *s);

#endif
