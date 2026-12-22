/* Web IDL's conversions that iterate a page's object, as cursors a step machine drives (§3.2.21 sequence<T>,
   §3.2.23 record<K, V>), and the default iterator objects of an interface with an `iterable`, `setlike` or
   `maplike` declaration (§3.7.9.1). */
#ifndef ENGINE_HOST_BROWSER_CORE_IDL_ITER_H
#define ENGINE_HOST_BROWSER_CORE_IDL_ITER_H
#include <stdbool.h>
#include "check.h"
#include "quickjs.h"
#include "quickjs-step.h"

/* A cursor over a JavaScript iterable, one element per call (Web IDL §3.2.21.1 Creating a sequence from an
   iterable). Each step of the iterator protocol is the page's code, so each is a request. A
   `sequence<sequence<T>>` uses two cursors, one over the outer value and one over each element. */
typedef struct {
    uint8_t phase;
    uint8_t cphase;                    /* the call request's own phase */
    JSValue iterfn, iter, next_fn, res, value;   /* owned */
    JSValue cb[2];                     /* [this, function]; the protocol's calls take no arguments */
    int     done;
} IterCursor;

/* ECMA-262 §7.3.10 GetMethod steps 2-4. Step 1's read is a request, so the caller's machine issues it and
   passes the answer as `method`, which stays the caller's to release on every outcome. `what` names the read in
   step 3's TypeError ("... is not callable").

   Returns 1 when `method` is callable, 0 when there is no method (undefined or null), or -1 with the TypeError
   live. A union (Web IDL §3.2.25) reads the 0 as its next arm; a sequence, which needs the method, as its own
   TypeError. */
int idl_get_method(JSContext *ctx, JSValueConst method, const char *what);

/* The body of iter_cursor_init, which is the entry to call: it states the invariant at the caller's line. */
void iter_cursor_plant(IterCursor *c);
/* Whether the cursor holds no reference. A never-used one inside a zeroed state holds the integer 0 in each
   slot and a released one JS_UNDEFINED, and both are empty. */
bool iter_cursor_empty(const IterCursor *c);

/* Plants a cursor at the start of the protocol. It overwrites the slots without releasing them, so the cursor
   must be empty: one that answered `done` has released itself, and one abandoned mid-walk is released by
   whoever abandons it. A macro, so the assert names the caller's line. */
#define iter_cursor_init(cur_)                                                                      \
    do {                                                                                            \
        IterCursor *iter_cursor_init_c_ = (cur_);                                                   \
        DCHECK(iter_cursor_empty(iter_cursor_init_c_),                                              \
               "a `sequence<T>` cursor was planted over one that still held its iterator — planting "\
               "MEMSETS, so this line is dropping the iterator, its `next`, the last iterator result "\
               "and the last element pulled, with nothing left that can free them. A cursor that "   \
               "answered `done` releases itself (Web IDL §3.2.21.1 Creating a sequence from an "     \
               "iterable step 3.2 returns and never looks at the record again), so one arriving here "\
               "loaded was ABANDONED mid-walk: release it at the site that abandoned it");           \
        iter_cursor_plant(iter_cursor_init_c_);                                                      \
    } while (0)

void iter_cursor_visit(JSContext *ctx, IterCursor *c, JSStepVisit *v);
void iter_cursor_release(JSContext *ctx, IterCursor *c);
/* Pulls the next element of `src`, which the caller has checked is an Object (§3.2.21 step 1). On 0, `c->done`
   says the iteration ended, and otherwise `c->value` holds the element, owned by the cursor. Returns >0 (the
   caller returns it), 0, or -1 with a throw live.

   A cursor that answered `done` holds nothing and is not run again (§3.2.21.1 step 3.2 returns there). One
   abandoned mid-walk is released by its owner's visit. */
int  iter_cursor_run(JSContext *ctx, JSStepHdr *h, IterCursor *c, JSValueConst src,
                     JSValue in, JSValue **out_cb, int *out_argc);

/* Plants a cursor at the call of `method`, which it consumes (ECMA-262 §7.4.3 GetIteratorFromMethod). A union
   that holds a sequence type reads @@iterator to choose its arm and creates the sequence from that method (Web
   IDL §3.2.25 step 11.2); a second read would be one more [[Get]] that the page's accessor or Proxy sees.
   `method` is callable, as idl_get_method answered. */
void iter_cursor_init_from_method(JSContext *ctx, IterCursor *c, JSValue method);

/* A cursor over a JavaScript object as a `record<K, V>` (Web IDL §3.2.23): [[OwnPropertyKeys]], then a
   [[GetOwnProperty]] and a [[Get]] per key, each a request because each is a Proxy's trap.

   `key_ok` is step 4.2.1's conversion of the key, which comes before the value's [[Get]]. It is handed `key`, a
   String, a Symbol or the unknown a minted name stands for, and runs none of the page's code. It returns 0, -1 with
   a throw live, or >0 for a request, such as a fork over an unknown key; the cursor returns that and calls `key_ok`
   again with the same key. Step 4.2.4, where two keys that convert to one replace each other, is the consumer's. */
typedef struct {
    uint8_t phase;
    int     i, n;               /* the position in the key list, and its length */
    JSValue keys, name, value;  /* owned; `name` is the property key the cursor looks up */
    JSValue key;                /* owned; step 4.2.1's key as a value, which is what a consumer reads */
    int     done;
} RecordCursor;

void record_cursor_init(RecordCursor *c);
void record_cursor_visit(JSContext *ctx, RecordCursor *c, JSStepVisit *v);
/* Reads the next pair. On 0, `c->done` says the keys are exhausted, and otherwise `c->key` and `c->value` hold
   it, owned by the cursor. Returns >0 (the caller returns it), 0, or -1 with a throw live. */
int  record_cursor_run(JSContext *ctx, JSStepHdr *h, RecordCursor *c, JSValueConst src, JSValue in,
                       int (*key_ok)(JSContext *ctx, JSStepHdr *h, JSValueConst key, void *user), void *user,
                       JSValue **out_cb, int *out_argc);

/* The entries of a setlike or maplike in insertion order: an Array of the engine's own, held in the interface's
   slot. An iterator over them keeps its place while entries come and go, as ECMA-262's Set and Map do (Web IDL
   §3.7.12.2, §3.7.11.2), so each entry carries the stamp of its insertion, ascending along the list and never
   given twice. Every insertion and removal is one of these. */
JSValue  idl_entries_new(JSContext *ctx);                                        /* owned */
uint32_t idl_entries_count(JSContext *ctx, JSValueConst items);
void     idl_entries_append(JSContext *ctx, JSValueConst items, JSValue entry);   /* consumes `entry` */
void     idl_entries_remove(JSContext *ctx, JSValueConst items, uint32_t at);
void     idl_entries_clear(JSContext *ctx, JSValueConst items);

/* The default iterator object (Web IDL §3.7.9.1) and the five members keys(), values(), entries(), forEach()
   and @@iterator (§3.7.9), for an interface that supplies its pairs. The pairs are read again at each step, so
   `count` and `pair` answer for the list as it is now. `count` returns -1 when `target` is not an instance of
   the interface, which is the receiver check. */
typedef struct {
    int  (*count)(JSContext *ctx, JSValueConst target);
    /* Fills *key and *value (owned by the caller). Only called with 0 <= i < count. */
    void (*pair)(JSContext *ctx, JSValueConst target, int i, JSValue *key, JSValue *value);
    const char *iface;   /* the interface's identifier, for the class string and the error messages */
    /* The interface is declared `setlike<V>`: its @@iterator is `values` (§3.7.12.2) where an `iterable<K,
       V>`'s is `entries` (§3.7.9 step 2.1), and its iterators inherit %SetIteratorPrototype%. */
    bool setlike;
    /* The interface is declared `maplike<K, V>`: its iterators inherit %MapIteratorPrototype% (§3.7.11.2). Only
       the five shared members are installed here; `size`, `get`, `has`, `set`, `delete` and `clear` are the
       interface's own. */
    bool maplike;
    /* The entries (idl_entries_new) of a setlike's or maplike's `target`, owned; NULL for an iterable, whose
       iterator counts by index. */
    JSValue (*entries)(JSContext *ctx, JSValueConst target);
    /* The unknown external input `target`'s pairs derive from, borrowed, or JS_UNDEFINED while they are known;
       NULL for an interface whose pairs never do. While it is set the pairs' number is unknown too, so `next`
       and `forEach` ask IDL_PAIR_ITER_PREDICATE over it at each index and not `count`. `*example_n` is the
       number of pairs the unknown's example holds, or -1 without one. */
    JSValueConst (*unknown)(JSContext *ctx, JSValueConst target, int *example_n);
    /* The i-th pair of a target whose `unknown` is set, as derivations over it (owned by the caller). Asked
       only on an arm where that pair exists, at any index. */
    void (*unknown_pair)(JSContext *ctx, JSValueConst target, int i, JSValue *key, JSValue *value);
} IdlPairIterOps;

/* Declares one interface's iterator class, `next`, forEach machine and member ids for the agent, and returns
   its handle. `component` is core/platform.c's row that releases the interface: the class id is declared under
   it, since this file has no row. */
int  idl_pair_iter_declare(JSContext *ctx, const char *component, const IdlPairIterOps *ops);
/* Gives the declaration back. The owning row's release calls it before its agent_state_undo, which resets the
   class id; this records that the release reached this file, and resets the handle table when the last
   interface is given back. */
void idl_pair_iter_release(int handle);
/* Installs keys, values, entries, forEach and @@iterator on the interface's prototype. @@iterator is the same
   function object as `entries`, or as `values` for a setlike. */
void idl_pair_iter_install(JSContext *ctx, JSValueConst proto, int handle);
/* Named residual. Not covered: core/agent_state.h's check of this file's handle table; only the class ids are
   declared to it, and idl_pair_iter_release resets the count by hand. The count belongs to every declared
   interface's row, so none can declare it. Next diff builds: a core/platform.c row for this file, whose release
   resets the table. Absence shows as: a second agent in one process whose first such interface gets a handle
   other than 0. */

/* Builds every declared interface's iterator prototype object in one realm. In core/realm.h's list, put there
   by the first idl_pair_iter_declare. */
void idl_pair_iter_install_protos(JSContext *ctx);

#endif
