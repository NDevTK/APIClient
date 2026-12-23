/* THE EVENT LOOP'S OWN STATE — HTML §8.1.7. See event_loop.h for why it is a heap record and not three
   statics, and why it is per-agent while §8.7 Timers's map of active timers is per-global. */
#include <limits.h>
#include <math.h>
#include <string.h>

#include "check.h"
#include "quickjs.h"
#include "core/agent.h"
#include "core/agent_state.h"
#include "core/timing/event_loop.h"
#include "solver/concolic.h"   /* a moment can be unknown external input, and its ordering is a predicate */
#include "solver/decide.h"     /* …asked as a restartable branch, and read back by this file's invariants */
#include "solver/engine.h"     /* the delivery arm's deadline race is asked by the scheduler through its hooks */
#include "solver/flow.h"       /* the clock's second mover writes into the RUNNING flow's delta, and asserts it */
#include "solver/static_guard.h"   /* STATIC_INSTRUMENT, STATIC_ACTIVATION */

/* THE RECORD, held by each AGENT in its host slot `g_slot`: HTML §8.1.7.1 Definitions, "Each agent has an
   associated event loop, which is unique to that agent", so every realm of one agent answers from one record
   and a second agent (a dedicated worker's) answers from its own. What must not be shared is the TIMELINE, and
   that is answered by the object's properties riding the per-flow COW delta rather than by a second object. */
static int g_slot = -1;
static JSAtom  g_atom_now = JS_ATOM_NULL, g_atom_render = JS_ATOM_NULL, g_atom_seq = JS_ATOM_NULL,
               g_atom_nest = JS_ATOM_NULL, g_atom_at = JS_ATOM_NULL, g_atom_licence = JS_ATOM_NULL,
               g_atom_frames = JS_ATOM_NULL, g_atom_origin = JS_ATOM_NULL, g_atom_rendered_at = JS_ATOM_NULL,
               g_atom_queued = JS_ATOM_NULL, g_atom_input = JS_ATOM_NULL, g_atom_input_at = JS_ATOM_NULL,
               g_atom_input_before = JS_ATOM_NULL;

/* A FIELD OF THE RECORD, as the VALUE it is. OWNED. The two moments may be unknown external input; the
   insertion counter may not, and el_num_get below is where that half is asserted. */
/* The record of `ctx`'s agent, borrowed. */
static JSValueConst el_rec(JSContext *ctx)
{
    JSValueConst rec;

    DCHECK(g_slot >= 0, "the event loop's state was read before event_loop_init declared its slot");
    rec = JS_GetAgentSlot(JS_GetRealmAgent(ctx), g_slot);
    DCHECK(JS_IsObject(rec),
           "the event loop's state was read in an agent whose install never built it — core/agent.h's install "
           "column runs before the agent's first realm, so the record is in the baseline every flow of the agent "
           "is layered over");
    return rec;
}

static JSValue el_get(JSContext *ctx, JSAtom key)
{
    JSValue v;

    v = JS_GetProperty(ctx, el_rec(ctx), key);
    DCHECK(JS_IsNumber(v) || concolic_is(v),
           "the event loop's state holds a value that is neither a moment on its clock nor unknown external "
           "input — every field of it is one of those or a counter, and every writer here writes one");
    return v;
}

/* BORROWS `v`. */
static void el_set(JSContext *ctx, JSAtom key, JSValueConst v)
{
    JSValueConst rec = el_rec(ctx);

    DCHECK(JS_IsNumber(v) || concolic_is(v),
           "the event loop was asked to store something that is not a moment — a moment is a number or the "
           "unknown external input §8.7's `timeout` can carry into an expiry, and nothing else");
    JS_SetProperty(ctx, rec, key, JS_DupValue(ctx, v));
}

/* A COUNTER FIELD, which is the kind that can never be unknown — the INSERTION ORDER (§8.1.7 hands out a real
   number at every set, and a tie broken by an unknown would be a tie broken by nothing), §8.7 Timers's
   TIMER NESTING LEVEL of the currently running task (a count of nested invocations of one algorithm, which is
   something this engine performed rather than something a page supplied), and the RETIRED-WORK count that
   moves the clock inside a task (opcodes this flow executed — a fact about what the engine did, and the one
   field whose exactness the razor rests on, since a count folded into a float would make the moment depend on
   how the work was batched). */
static double el_num_get(JSContext *ctx, JSAtom key)
{
    JSValue v = el_get(ctx, key);
    double d = 0;

    DCHECK(JS_IsNumber(v),
           "a COUNTER on the event loop's record is not a number — the task insertion order breaks a tie "
           "between two sources' tasks due at the same moment and §8.7 Timers's timer nesting level counts "
           "nested invocations of the timer initialization steps, so an unknown in either is a tie or a "
           "clamp decided by nothing");
    JS_ToFloat64(ctx, &d, v);
    JS_FreeValue(ctx, v);
    return d;
}

static void el_num_set(JSContext *ctx, JSAtom key, double d)
{
    JSValue v = JS_NewFloat64(ctx, d);

    el_set(ctx, key, v);
    JS_FreeValue(ctx, v);
}

/* THE RELATION, NAMED BY THE CLAUSE IT COMES FROM. decide.c keys a predicate by the IDENTITY of the value a
   branch tests, and a relation's identity is composed from this name and BOTH operands — so this string is
   what makes two spellings of one question one key, and what would make one question two keys if a second
   component invented a name of its own. See event_loop.h's note on why there is exactly one of it. */
static const char EL_BEFORE[] = "HTML §8.1.7 Event loops: the event loop's clock, moment <";
static const char EL_SAME[]   = "HTML §8.1.7 Event loops: the event loop's clock, moment ==";

/* ARE THESE THE SAME MOMENT — by VALUE IDENTITY, which is decidable whether or not the moment is known and is
   therefore the only order question an invariant may ask. Two unknowns are the same moment when they are the
   same derivation; a value this engine cannot spell (concolic_ident_c NULL) is not the same as anything,
   which is the sound direction. */
static int el_identical(JSContext *ctx, JSValueConst a, JSValueConst b)
{
    /* THE SAME VALUE, which is the one answer that holds even for a moment this engine cannot spell — and
       that case is the reason this test is here rather than folded into the identity compare below: a
       derivation with no spellable identity would otherwise fork `a < a`, an arm with no world in it. */
    if (JS_VALUE_GET_TAG(a) == JS_VALUE_GET_TAG(b) && JS_VALUE_GET_PTR(a) == JS_VALUE_GET_PTR(b))
        return 1;
    if (concolic_is(a) != concolic_is(b))
        return 0;
    if (concolic_is(a)) {
        const char *ia = concolic_ident_c(a), *ib = concolic_ident_c(b);
        return ia != NULL && ib != NULL && strcmp(ia, ib) == 0;
    }
    {
        double x = 0, y = 0;
        JS_ToFloat64(ctx, &x, a);
        JS_ToFloat64(ctx, &y, b);
        return x == y;
    }
}

/* Both operands known: the comparison IS the answer, and no predicate is minted. */
static int el_num_before(JSContext *ctx, JSValueConst a, JSValueConst b)
{
    double x = 0, y = 0;

    JS_ToFloat64(ctx, &x, a);
    JS_ToFloat64(ctx, &y, b);
    return x < y;
}

/* HTML §8.1.2.1 create an agent step 4, "Set agent's event loop to a new event loop": this agent's record. */
static void event_loop_agent_install(JSContext *ctx, JSAgentRecord *agent)
{
    /* NULL-PROTOTYPED, like §8.12 Animation frames's map: this is the loop's own storage and never the page's
       object, so it carries no members a page could have replaced. */
    JSValue rec = JS_NewObjectProto(ctx, JS_NULL);

    CHECK(!JS_IsException(rec), "event loop: the loop's own state could not be allocated");
    JS_SetProperty(ctx, rec, g_atom_now, JS_NewFloat64(ctx, 0));
    JS_SetProperty(ctx, rec, g_atom_render, JS_NewFloat64(ctx, 0));
    JS_SetProperty(ctx, rec, g_atom_seq, JS_NewFloat64(ctx, 0));
    /* §8.1.7 Event loops: "Each event loop has a currently running task, which is either a task or null.
       Initially, this is null." Null is level 0 here — see event_loop.h on why 0 is the positive statement
       and not an absence. */
    JS_SetProperty(ctx, rec, g_atom_nest, JS_NewFloat64(ctx, 0));
    /* The reply clock where the base was set, and at this agent's origin, where the clock reads 0: the running
       flow's (solver/engine.h's engine_loop_clock) where an agent is created inside one (a worker), the baseline's
       0 otherwise. The clock reads the base itself until the reply clock moves (event_loop_now). */
    {
        double r = (double)engine_loop_clock();

        JS_SetProperty(ctx, rec, g_atom_at, JS_NewFloat64(ctx, r));
        JS_SetProperty(ctx, rec, g_atom_origin, JS_NewFloat64(ctx, r));
        JS_SetProperty(ctx, rec, g_atom_rendered_at, JS_NewFloat64(ctx, r));
    }
    /* 1 between event_loop_deadline_first answering that a deadline comes before the owed replies and the move
       to it; a per-flow fact, so it rides the delta like the clock. */
    JS_SetProperty(ctx, rec, g_atom_licence, JS_NewFloat64(ctx, 0));
    /* The rendering opportunities this timeline has taken, which names the next frame's deadline in the race
       against an arrival (event_loop_render_opportunities). */
    JS_SetProperty(ctx, rec, g_atom_frames, JS_NewFloat64(ctx, 0));
    /* What the person did since a frame (event_loop_input_since_frame), and whether one is queued. */
    JS_SetProperty(ctx, rec, g_atom_queued, JS_NewFloat64(ctx, 0));
    JS_SetProperty(ctx, rec, g_atom_input, JS_NewFloat64(ctx, INPUT_SINCE_FRAME_NONE));
    JS_SetProperty(ctx, rec, g_atom_input_at, JS_NewFloat64(ctx, 0));
    JS_SetProperty(ctx, rec, g_atom_input_before, JS_NewFloat64(ctx, 0));
    /* THE CLOCK STARTS AT A KNOWN MOMENT and becomes unknown only where a task source's own due moment is —
       which is what makes HIGH RESOLUTION TIME Level 3 §4 Time Origin, stamped from this clock at every
       realm's creation, a real number for every document created before the first such task fires. */
    JS_SetAgentSlot(agent, g_slot, rec);
}

/* The clock-driven sources' records, each claimed and given back by its component. */
static const EventLoopDeadlineOps *g_deadline_ops[EVENT_LOOP_DEADLINE_N];
static EngineDeadlineRace event_loop_race_arrival_hook(JSContext *ctx, int stamped);

void event_loop_init(JSContext *ctx)
{
    DCHECK(g_slot < 0, "event_loop_init ran twice in one runtime — its slot is registration every agent shares");
    g_atom_now = JS_NewAtom(ctx, "eventLoopNow");
    g_atom_render = JS_NewAtom(ctx, "lastRenderOpportunityTime");
    g_atom_rendered_at = JS_NewAtom(ctx, "replyClockAtRendering");
    g_atom_seq = JS_NewAtom(ctx, "taskInsertionOrder");
    g_atom_nest = JS_NewAtom(ctx, "runningTimerNestingLevel");
    g_atom_at = JS_NewAtom(ctx, "replyClockAtBase");
    g_atom_origin = JS_NewAtom(ctx, "replyClockOrigin");
    g_atom_licence = JS_NewAtom(ctx, "deadlineBeforeReplies");
    g_atom_frames = JS_NewAtom(ctx, "renderOpportunitiesTaken");
    g_atom_queued = JS_NewAtom(ctx, "renderingTaskQueued");
    g_atom_input = JS_NewAtom(ctx, "inputSinceFrame");
    g_atom_input_at = JS_NewAtom(ctx, "replyClockAtInputEnd");
    g_atom_input_before = JS_NewAtom(ctx, "inputBeforeFrame");
    CHECK(g_atom_now != JS_ATOM_NULL && g_atom_render != JS_ATOM_NULL && g_atom_seq != JS_ATOM_NULL
          && g_atom_nest != JS_ATOM_NULL && g_atom_at != JS_ATOM_NULL && g_atom_licence != JS_ATOM_NULL
          && g_atom_frames != JS_ATOM_NULL && g_atom_origin != JS_ATOM_NULL && g_atom_rendered_at != JS_ATOM_NULL
          && g_atom_queued != JS_ATOM_NULL && g_atom_input != JS_ATOM_NULL && g_atom_input_at != JS_ATOM_NULL
          && g_atom_input_before != JS_ATOM_NULL,
          "event loop: the record's own keys could not be interned");
    g_slot = JS_NewAgentSlot(JS_GetRuntime(ctx));
    agent_declare_install(event_loop_agent_install);
    engine_set_deadline_race_hooks(event_loop_deadline_pending, event_loop_race_arrival_hook);
    /* WHAT THIS COMPONENT HOLDS FOR THE AGENT, DECLARED — core/agent_state.h. The slot id is this init's own
       latch (`g_slot < 0` above). */
    agent_state_id("event_loop", &g_slot,
                   "the agent host slot holding HTML §8.1.7 Event loops's own record — the virtual clock, §8.1.7.1's "
                   "last render opportunity time and the task insertion order — and this component's latch");
    agent_state_atom("event_loop", &g_atom_now,
                     "HTML §8.1.7 Event loops's virtual-clock key on that record");
    agent_state_atom("event_loop", &g_atom_render,
                     "HTML §8.1.7.1 Definitions' last-render-opportunity-time key on that record");
    agent_state_atom("event_loop", &g_atom_rendered_at,
                     "the key on that record naming the reply clock where rendering last had its turn");
    agent_state_atom("event_loop", &g_atom_seq,
                     "HTML §8.1.7 Event loops's task-insertion-order key on that record");
    agent_state_atom("event_loop", &g_atom_nest,
                     "HTML §8.7 Timers's timer-nesting-level-of-the-currently-running-task key on that record");
    agent_state_atom("event_loop", &g_atom_at,
                     "the key on that record naming the reply clock where the base was set, from which the clock's "
                     "second mover counts");
    agent_state_atom("event_loop", &g_atom_origin,
                     "the key on that record naming the reply clock at the agent's origin, where the clock reads 0");
    agent_state_atom("event_loop", &g_atom_licence,
                     "the key on that record licensing one move to a deadline that came before the owed replies");
    agent_state_atom("event_loop", &g_atom_frames,
                     "the key on that record counting the rendering opportunities this timeline has taken");
    agent_state_atom("event_loop", &g_atom_queued, "the key on that record stating a queued rendering task");
    agent_state_atom("event_loop", &g_atom_input, "the key on that record stating the person's acts since a frame");
    agent_state_atom("event_loop", &g_atom_input_at,
                     "the key on that record naming the reply clock where the person's last act ended");
    agent_state_atom("event_loop", &g_atom_input_before,
                     "the key on that record counting the person's acts that go before the next frame");
}

/* THE RUNTIME, NOT A REALM, and it is core/platform.c's release column that calls it — see core/platform.h.
   The record is a live JS object a C static holds for the AGENT, so what it is released against is the agent;
   taking a JSContext is what made it a line each of three hosts had to remember, and a host that forgot it
   would end on JS_FreeRuntime's gc_obj_list walk with this component's null-prototyped record still in it. */
void event_loop_free(JSRuntime *rt)
{
    /* NOT `if (g_slot < 0) return;`. The release is the inverse of the DECLARATION and rides the
       same row of core/platform.c's one list, whose declare pass is unconditional and whose table asserts that
       a release row has a declare — so an early return here would silently absorb a teardown reached without
       an init instead of naming it. */
    DCHECK(g_slot >= 0,
           "HTML §8.1.7 Event loops's records were released in a runtime that never declared their slot — "
           "event_loop_init is what declares it");
    engine_set_deadline_race_hooks(NULL, NULL);
    for (int k = 0; k < EVENT_LOOP_DEADLINE_N; k++)
        DCHECK(g_deadline_ops[k] == NULL,
               "a clock-driven source was still claimed when the event loop was released — the timer and "
               "rendering components give their slots back at their own release, which runs first");
    JS_FreeAgentSlot(rt, g_slot);   /* every agent's record */
    g_slot = -1;
    JS_FreeAtomRT(rt, g_atom_now);
    JS_FreeAtomRT(rt, g_atom_render);
    JS_FreeAtomRT(rt, g_atom_rendered_at);
    JS_FreeAtomRT(rt, g_atom_seq);
    JS_FreeAtomRT(rt, g_atom_nest);
    JS_FreeAtomRT(rt, g_atom_at);
    JS_FreeAtomRT(rt, g_atom_licence);
    JS_FreeAtomRT(rt, g_atom_frames);
    JS_FreeAtomRT(rt, g_atom_origin);
    JS_FreeAtomRT(rt, g_atom_queued);
    JS_FreeAtomRT(rt, g_atom_input);
    JS_FreeAtomRT(rt, g_atom_input_at);
    JS_FreeAtomRT(rt, g_atom_input_before);
    g_atom_now = g_atom_render = g_atom_seq = g_atom_nest = g_atom_at = g_atom_licence = JS_ATOM_NULL;
    g_atom_frames = g_atom_origin = g_atom_rendered_at = JS_ATOM_NULL;
    g_atom_queued = g_atom_input = g_atom_input_at = g_atom_input_before = JS_ATOM_NULL;
}

/* The moment of reply-clock unit `u` past an agent's origin, in ms: one division of the whole count, so a unit
   names one double whichever path reached it. A unit is 1e-5 ms (10 ns), finer than any time a page reads: HIGH
   RESOLUTION TIME Level 3 §4 Time Origin's coarsen time floors to 100 us, or 5 us when cross-origin isolated
   (core/timing/hr_time.c), as Chrome clamps performance.now(). So a jump rounded up to a unit is never seen. */
static double el_unit_ms(int64_t u)
{
    return (double)u / EVENT_LOOP_WORK_PER_MS;
}

/* The first unit whose moment is at or after `ms`: where a jump to `ms` puts the reply clock. */
static int64_t el_unit_at_or_after(double ms)
{
    int64_t u;

    DCHECKF(ms >= 0 && ms * EVENT_LOOP_WORK_PER_MS < 9007199254740992.0,
            "a moment of %.17g ms past the agent's origin has no exact unit on the reply clock", ms);
    u = (int64_t)ceil(ms * EVENT_LOOP_WORK_PER_MS);
    while (u > 0 && el_unit_ms(u - 1) >= ms) u--;
    while (el_unit_ms(u) < ms) u++;
    return u;
}

static int el_example_ms(JSContext *ctx, JSValueConst m, double *out);

/* The record's base is the moment of the reply-clock unit `u` past the origin it was set at: exactly for a known
   base. An unknown one keeps its identity and example across a jump, which rounds the example up to a unit, or
   further where the path's arms put the moment later than its example (event_loop_advance_to). */
static void el_base_on_unit(JSContext *ctx, JSValueConst base, int64_t u)
{
    double ms = 0;

    if (JS_IsNumber(base)) {
        JS_ToFloat64(ctx, &ms, base);
        DCHECKF(ms == el_unit_ms(u),
                "the event loop's known base is %.17g ms, set at reply unit %lld, whose moment is %.17g ms — a "
                "writer set the base without the reply clock it stands at", ms, (long long)u, el_unit_ms(u));
    } else if (el_example_ms(ctx, base, &ms)) {
        DCHECKF(ms * EVENT_LOOP_WORK_PER_MS - (double)u < 1.0,
                "the event loop's unknown base has the example %.17g ms, past the reply unit %lld it was set at — a "
                "writer set the base without the reply clock it stands at", ms, (long long)u);
    }
}

/* See event_loop.h. The clock is a function of the reply clock R (solver/engine.h's engine_loop_clock): the base
   itself where R is the clock the base was set at, so a moment the clock was moved to reads back as that value
   and not a sum equal to it (over an unknown, `M + 0` is a derivation whose identity is not `M`'s, and an order
   asked over the two would fork where they are one moment); otherwise a known clock is R's unit moment past the
   origin, and an unknown one the base plus the units since it, one division of an exact count, so the moment
   does not depend on how the work was batched. An arm placed below the coordinate its record was copied at
   (engine.c's engine_arm_rereaches) reads the base less the units it stands below it. */
JSValue event_loop_now(JSContext *ctx)
{
    return event_loop_moment_at(ctx, engine_loop_clock());
}

JSValue event_loop_moment_at(JSContext *ctx, int64_t r)
{
    int64_t at = (int64_t)el_num_get(ctx, g_atom_at),
            origin = (int64_t)el_num_get(ctx, g_atom_origin);
    JSValue base = el_get(ctx, g_atom_now), elapsed, sum;

    DCHECKF(r >= origin && at >= origin,
            "the event loop's clock was read at reply clock %lld with its base set at %lld, before its agent's "
            "origin at %lld — the agent's record and the running flow belong to different timelines", (long long)r,
            (long long)at, (long long)origin);
    el_base_on_unit(ctx, base, at - origin);
    if (r == at)
        return base;
    if (JS_IsNumber(base)) {
        JS_FreeValue(ctx, base);
        return JS_NewFloat64(ctx, el_unit_ms(r - origin));
    }
    elapsed = JS_NewFloat64(ctx, el_unit_ms(r - at));
    sum = event_loop_moment_plus(ctx, base, elapsed);
    JS_FreeValue(ctx, elapsed);
    JS_FreeValue(ctx, base);
    return sum;
}

/* THE ORDER THIS CLOCK TAKES IN A SESSION THAT EXPLORES NOTHING — HTML §8.1.7.3 Processing model step 2.1's
 * own freedom, exercised on the only facts the moments carry.
 *
 * A session may declare that it does not fork (the person's observed world, one timeline). The two arms of this
 * order are then not two worlds to explore but one world to be in, and the seam will not choose between them —
 * see solver/decide.h.
 * What this file has to choose from is what a moment IS: a number, or unknown external input carrying the
 * concrete EXAMPLE the code computed for it (§8.7's `startTime plus milliseconds`, run by
 * event_loop_moment_plus as the real `+` over the operands' own examples). Where both moments have one, the
 * order is the REAL comparison on those two numbers — nothing is invented and nothing is picked, it is the
 * order the page's own values produce, which is exactly the order a real browser puts these tasks in: with one
 * world available, take the one the concrete says you are in.
 *
 * WHERE A MOMENT HAS NO EXAMPLE THERE IS NO ORDER, AND THIS SAYS SO RATHER THAN INVENTING ONE. An unknown with
 * no example is a moment NOTHING COMPUTED — its domain is the whole of Web IDL §3.2.4.5 long and both orders are
 * feasible — so any answer here decides which of the page's two programs runs by nothing at all, and the tie
 * would not even be §8.1.7's insertion order, which breaks a tie between moments that are EQUAL rather than
 * unknown. SOLVER_NO_NONFORKING_ARM is the positive statement of that, and the seam crashes on it naming this
 * relation and both moments. The fix such a crash names is never here: it is whatever put a moment with no
 * example onto this clock in a session that cannot explore its way out of it. */
static int el_rel_nonforking(JSContext *ctx, JSValueConst a, JSValueConst b, const char *op)
{
    JSValue ea = concolic_is(a) ? concolic_example(ctx, a) : JS_DupValue(ctx, a);
    JSValue eb = concolic_is(b) ? concolic_example(ctx, b) : JS_DupValue(ctx, b);
    int r = SOLVER_NO_NONFORKING_ARM;

    if (JS_IsNumber(ea) && JS_IsNumber(eb)) {
        double x = 0, y = 0;

        JS_ToFloat64(ctx, &x, ea);
        JS_ToFloat64(ctx, &y, eb);
        /* `==` and not el_identical: two moments are being compared as NUMBERS here, which is what an example
           is, and el_identical's first test is a VALUE-identity one that answers a different question. */
        r = (op == EL_BEFORE) ? (x < y) : (x == y);
    }
    JS_FreeValue(ctx, ea);
    JS_FreeValue(ctx, eb);
    return r;
}

/* A moment's example in milliseconds: the number itself, or an unknown's computed example. 0 when it has none. */
static int el_example_ms(JSContext *ctx, JSValueConst m, double *out)
{
    JSValue e = concolic_is(m) ? concolic_example(ctx, m) : JS_DupValue(ctx, m);
    int ok = JS_IsNumber(e);

    DCHECK(ok || JS_IsUndefined(e),
           "a moment's example is not a number — a moment on this clock is a number or an unknown whose example "
           "the real `+` computed over numbers");
    if (ok) JS_ToFloat64(ctx, out, e);
    JS_FreeValue(ctx, e);
    return ok;
}

/* THE TWO HALVES OF THE ORDER QUESTION — the ask, which forks, and the read, which never does. They share the
   relation's NAME, which is the whole reason the read can discharge what the ask decided. */
static int el_rel(JSContext *ctx, JSValueConst a, const char *a_name, JSValueConst b, const char *op, int ask)
{
    JSValue pred;
    int d, real;

    DCHECK(op == EL_BEFORE || op == EL_SAME,
           "the event loop's clock was asked a relation that is neither of the two its order is composed of — "
           "the name is what the constraint is keyed by, so a third one would be a third predicate over the "
           "same pair of moments");
    /* ASSERTED AT THE ORIGIN rather than left to a silent ToNumber. A moment is a number or unknown external
       input; anything else converts to NaN here, and a NaN comparison is FALSE for both orders at once — a
       pair of answers no arm could be standing on, and nothing downstream would ever report it. */
    DCHECK((JS_IsNumber(a) || concolic_is(a)) && (JS_IsNumber(b) || concolic_is(b)),
           "the event loop's clock was asked to order something that is not a moment — every operand of this "
           "order comes off its clock or out of §8.7's map of active timers, and both of those hold a number "
           "or unknown external input");
    /* Reflexivity first, and for both relations: a moment is not before itself and does coincide with itself,
       whatever it is. Asking either would mint a predicate with one feasible answer and — on the ask path —
       park a sibling exploring a world that cannot happen. */
    if (el_identical(ctx, a, b))
        return op == EL_SAME;
    if (!concolic_is(a) && !concolic_is(b))
        return op == EL_BEFORE ? el_num_before(ctx, a, b) : 0;   /* identical was handled above, so == is 0 */
    pred = a_name ? concolic_new_rel_named(ctx, op, a_name, a, b) : concolic_new_rel(ctx, op, a, b);
    /* The relation over the two moments' examples is the predicate's example, so the arm a session carrying
       those values takes is the primary one and the other is priced as an assumption (decide.c's real arm).
       concolic_new_rel attaches none because it holds the relation's name and not its semantics. */
    real = el_rel_nonforking(ctx, a, b, op);
    if (real != SOLVER_NO_NONFORKING_ARM) concolic_set_example(ctx, pred, JS_NewBool(ctx, real));
    if (!ask) {
        d = decide_value_arm(pred);
        JS_FreeValue(ctx, pred);
        return d;                                               /* 1 / 0 / -1 not decided by this flow */
    }
    /* THE SEAM BUILDS THE SIBLING BEFORE ANSWERING, so the FORKED bit never comes back here — see decide.h,
       and see event_loop.h for why every caller of the ask is between a flow's tasks and can promise it. */
    d = a_name ? solver_decide_order(ctx, pred, real) : solver_decide_restartable(ctx, pred, real);
    JS_FreeValue(ctx, pred);
    DCHECK(d >= 0,
           "the event loop's clock was asked to order two moments and the solver answered that neither is "
           "unknown — the branch seam answers -1 for an ordinary value and for a flow that is not running, and "
           "this clock is only ever ordered from inside a flow's own scheduler step");
    DCHECK(SOLVER_ARM(d) == 0 || SOLVER_ARM(d) == 1,
           "a two-armed decision answered with an arm that is neither of them");
    return SOLVER_ARM(d) == 1;
}

int event_loop_before(JSContext *ctx, JSValueConst a, JSValueConst b)
{
    return el_rel(ctx, a, NULL, b, EL_BEFORE, 1);
}

int event_loop_before_decided(JSContext *ctx, JSValueConst a, JSValueConst b)
{
    return el_rel(ctx, a, NULL, b, EL_BEFORE, 0);
}

int event_loop_coincident(JSContext *ctx, JSValueConst a, JSValueConst b)
{
    return el_rel(ctx, a, NULL, b, EL_SAME, 1);
}

JSValue event_loop_moment_plus(JSContext *ctx, JSValueConst moment, JSValueConst delta)
{
    JSValue sp[2];

    if (!concolic_is(moment) && !concolic_is(delta)) {
        double m = 0, d = 0;

        DCHECK(JS_IsNumber(moment) && JS_IsNumber(delta),
               "the event loop was asked to add something that is neither a moment nor a duration — both "
               "operands of ECMAScript §13.15.3 ApplyStringOrNumericBinaryOperator here are numbers on this "
               "clock or unknown external input");
        JS_ToFloat64(ctx, &m, moment);
        JS_ToFloat64(ctx, &d, delta);
        return JS_NewFloat64(ctx, m + d);
    }
    sp[0] = JS_DupValue(ctx, moment);
    sp[1] = JS_DupValue(ctx, delta);
    /* The hook's stack effect is js_add_slow's: both operands freed, the result placed in sp[-2]. */
    CHECK(!concolic_add_hook(ctx, sp + 2, JS_CONCOLIC_ADD_PLUS),
          "a sum of two times threw: both are Numbers, and only the String arm can throw");
    return sp[0];
}

/* HOW OFTEN THE LICENCE BELOW WAS ASKED FOR AND REFUSED, WHICH PARTITIONS A NUMBER ALREADY PUBLISHED RATHER
   THAN RESPELLING ONE. solver/result.c's clock suffix sums give `stepReachedIdleLife` as exactly the descents
   the TIMER rung declined, and that count is TWO reasons: no source became due, or a source WAS due and this
   function refused to manufacture its dueness. Those take opposite work — the first is a fact about the page's
   own timers, the second is this engine substituting a jump for a wait it cannot represent — and no row
   anywhere could tell them apart, so `fire-due-timer: 0` stayed two findings after the ask rows had already
   separated it from a third.
   RAISED HERE AND NOT AT THE TWO REFUSING ARMS, which is a change of recording point from the one this
   function's own callers would suggest and is the §AN-AUDITOR-DERIVES-THE-RULE choice: the arms are in
   core/timing/timer.c and core/rendering/rendering.c, two files that would each need their own counter and
   could then come to disagree about what the licence answered. The DECISION is here, so the count is here and
   cannot drift from it. What that costs is the per-rung attribution, and the rung is already readable from the
   suffix sums beside these — so the loss is a subtraction a reader can do and the gain is that no second
   spelling of the predicate exists.
   BOTH OR NEITHER at the accessor, for engine_orphan_census's reason: a refusal count with no ask count beside
   it cannot say whether the licence was ever wanted, which is the difference between a page with no timers and
   an engine declining every one it had.
   NEVER RESET, to match the scope of the clock asks they are read against (solver/engine.h's
   `clock_render_asks`: lifetime per instance, released by nothing). A per-session reset here would make the
   containment false from the first session close onward, which is the mismatch that file names as the wrong
   precedent to copy.
   A REPORT AND NEVER A BOUND (§NO BOUNDS): nothing branches on either, and the licence's answer is unchanged. */
STATIC_INSTRUMENT static long g_advance_asked, g_advance_declined, g_deadline_race_asked, g_deadline_arrival_asked;

void event_loop_deadline_race_census(long *idle_asked, long *arrival_asked)
{
    DCHECK(idle_asked != NULL && arrival_asked != NULL,
           "the deadline race's census was asked with nowhere to put one of its two counts");
    *idle_asked = g_deadline_race_asked;
    *arrival_asked = g_deadline_arrival_asked;
}

/* The replies' arrival, as a source: the network states it and nothing in this engine computed it. */
static const char EL_ARRIVAL[] = "HTML §8.1.7.3 Processing model: the arrival of the replies in flight";
#define EL_ARRIVAL_WHAT_MAX 48

/* A register entry's arrival name and its example: the first one its path computed, which the entry holds
   (pending_arrival_example), since it is one moment. */
static JSValue el_entry_arrival(uint32_t entry, JSValue example, char *what, size_t cap)
{
    DCHECK(entry != 0, "a deadline was raced against the arrival of no register entry — the entry names it");
    snprintf(what, cap, "entry %u", (unsigned)entry);
    return pending_arrival_example(flow_running()->pending, entry, example);
}

/* Whether an arrival from outside the running flow `f`'s own program is still to come: a reply in flight
   (pending_arrival_outstanding), or a peer's record or operation due past its reply clock
   (engine_peer_arrival_ahead). Either can queue a task ahead of a deadline the clock would jump to. */
static int el_arrival_outstanding(const Flow *f)
{
    char what[EL_ARRIVAL_WHAT_MAX];
    int64_t due;

    return pending_arrival_outstanding(f->pending) || engine_peer_arrival_ahead(f, &due, what, sizeof what);
}

/* `when` < the arrival named `what`, the one predicate both halves ask. A reply's arrival is named by the entry
   whose answer it is (solver/pending.h's PEND_ENTRY), a path ordinal, so a race asked again after the entry left
   the register (taken by a parse, cancelled, refused) is asked of the entry now next and never decided by an
   answer about another arrival; a peer's record or operation is named by the key its take lands under
   (engine_peer_arrival_ahead). The deadline is named by
   `name` (its source's EventLoopDeadlineName), not by `when`: the moment comes off the work clock, so a
   re-execution whose delivery changed the work before the timer was armed asks the same race at another moment,
   and the key must name the race for the record to answer it. A second ask of one pair on a path is decided by
   the first. `example` (consumed) is the arrival's example, JS_UNDEFINED for none. */
static int el_deadline_before_arrival_ask(JSContext *ctx, JSValueConst when, const char *name, const char *what,
                                          JSValue example, int ask)
{
    char src[sizeof EL_ARRIVAL + EL_ARRIVAL_WHAT_MAX + 2], shape[sizeof src + 2];
    JSValue arrival;
    int first;

    DCHECK(what != NULL && what[0] != '\0' && strlen(what) < EL_ARRIVAL_WHAT_MAX,
           "a deadline was raced against an arrival with no name, or one longer than its key holds");
    snprintf(src, sizeof src, "%s, %s", EL_ARRIVAL, what);
    snprintf(shape, sizeof shape, "{%s}", src);   /* a source's shape is its provenance in braces */
    arrival = concolic_new(ctx, shape, src, CONCOLIC_WHOSE_WORLD, CONCOLIC_TYF_NUMBER, example);
    DCHECK(name != NULL && name[0] != '\0',
           "a deadline was raced against an arrival with no name — the name is the race's key, and its moment "
           "depends on the work done before it was armed");
    first = el_rel(ctx, when, name, arrival, EL_BEFORE, ask);
    JS_FreeValue(ctx, arrival);
    return first;
}

static int el_deadline_before_arrival_of(JSContext *ctx, JSValueConst when, const char *name, const char *what,
                                         JSValue example)
{
    return el_deadline_before_arrival_ask(ctx, when, name, what, example, 1);
}

/* The clock's example, owned: an answered arrival came no later than the clock. */
static JSValue el_answered_arrival_example(JSContext *ctx)
{
    JSValue now = event_loop_now(ctx), example = JS_UNDEFINED;
    double at = 0;

    if (el_example_ms(ctx, now, &at)) example = JS_NewFloat64(ctx, at);
    JS_FreeValue(ctx, now);
    return example;
}

/* The idle half's arrival example, for the entry pending_next_arrival chose with due point `due`: one still
   ahead is the moment of its reply-clock unit (exactly that unit's on a known clock, the clock's example plus the
   units ahead on an unknown one), and one already landed (`due` 0) is the clock's. */
static JSValue el_owed_arrival_example(JSContext *ctx, int64_t due)
{
    JSValue now, example = JS_UNDEFINED;
    double at = 0;

    if (due == 0) return el_answered_arrival_example(ctx);
    now = event_loop_now(ctx);
    if (el_example_ms(ctx, now, &at)) {
        int64_t ahead = due - engine_loop_clock();

        if (ahead <= 0)
            example = JS_NewFloat64(ctx, at);
        else if (JS_IsNumber(now))
            example = JS_NewFloat64(ctx, el_unit_ms(due - (int64_t)el_num_get(ctx, g_atom_origin)));
        else
            example = JS_NewFloat64(ctx, at + el_unit_ms(ahead));
    }
    JS_FreeValue(ctx, now);
    return example;
}

/* The entry the delivery arm is about to deliver, whose arrival its half of the race asks about. */
static uint32_t el_delivered_entry(void)
{
    JSValueConst reg = flow_running()->pending;
    int i = pending_next_deliverable(reg);

    DCHECK(i >= 0, "the delivery arm raced a deadline against an arrival while its register delivers nothing");
    return pending_entry_ordinal(reg, i);
}

/* The arrival the idle half races a deadline against, the earlier of the two kinds (a register entry already landed,
   `due` 0, is the earliest), named into `what`, and its example, owned. `*ahead` (when given) is the register
   entry's ordinal when the arrival is one still to land, else 0. Asked only where the clock may not advance, so one is
   outstanding. */
static JSValue el_next_arrival_example(JSContext *ctx, char *what, size_t cap, uint32_t *ahead)
{
    int64_t due = 0, peer_due = 0;
    uint32_t entry;
    int peer, replies;
    JSValue example;

    peer = engine_peer_arrival_ahead(flow_running(), &peer_due, what, cap);
    replies = pending_arrival_outstanding(flow_running()->pending);
    entry = replies ? pending_next_arrival(flow_running()->pending, &due) : 0;
    DCHECK(!replies || entry != 0, "a reply is outstanding and no register entry is next to arrive — "
                                   "pending_arrival_outstanding and pending_next_arrival read different entries");
    DCHECK(replies || peer, "the clock may not advance (event_loop_may_advance) and no arrival is outstanding — "
                            "el_arrival_outstanding and this ask read different sources");
    if (ahead != NULL) *ahead = 0;
    if (entry != 0 && (!peer || due <= peer_due)) {
        if (due > 0 && ahead != NULL) *ahead = entry;
        return el_entry_arrival(entry, el_owed_arrival_example(ctx, due), what, cap);
    }
    /* A peer arrival is a source, minted once with its first ask's example and read from the record after: on
       an unknown clock the example is the clock's plus the units ahead, which a later ask sums another way. */
    {
        double at;

        if (engine_peer_arrival_held(flow_running(), what, &at)) {
            example = JS_NewFloat64(ctx, at);
        } else {
            example = el_owed_arrival_example(ctx, peer_due);
            if (JS_IsNumber(example) && JS_ToFloat64(ctx, &at, example) == 0)
                engine_peer_arrival_hold(flow_running(), what, at);
        }
    }
    return example;
}

/* The arrival-first arm of the race between a deadline and the register entry `entry`'s arrival still to land: its
   premise is an arrival no later than the deadline, so the arrival is not left at its modelled due point, which can
   lie past the deadline, and a clock moving there would contradict the arm (the deadline's task would then run
   late, before every arrival the move passed). The arrival takes the earliest moment the premise admits, the next
   reply-clock unit: every later moment before the deadline is reached by the races the deadline and the other
   arrivals ask from there, which a later example would close.
   Named residual. Not covered: a peer's record or operation on that arm keeps its due point, which can lie past
   the deadline. Next diff builds: the same placement for a peer arrival, at its sender's clock where that is
   later. Absence shows as: a frame or timer raced against a peer arrival running after it on the arm that put
   the arrival first. */
static void el_arrival_first(JSContext *ctx, EventLoopDeadline which, uint32_t entry)
{
    DCHECK(!event_loop_race_commutes(ctx, which),
           "a race whose two orders were taken as one outcome bounded an arrival — the bound moves the point the "
           "reply's resource timing entry ends at, so the orders are two outcomes and the race owes its fork");
    pending_arrival_by(flow_running()->pending, entry, engine_loop_clock() + 1);
}

int event_loop_deadline_first(JSContext *ctx, EventLoopDeadline which, JSValueConst when, const char *name)
{
    char what[EL_ARRIVAL_WHAT_MAX];
    uint32_t ahead;
    JSValue example;
    int first;

    if (event_loop_may_advance()) return 1;
    g_deadline_race_asked++;
    example = el_next_arrival_example(ctx, what, sizeof what, &ahead);
    first = el_deadline_before_arrival_of(ctx, when, name, what, example);
    if (first) el_num_set(ctx, g_atom_licence, 1);
    else if (ahead != 0) el_arrival_first(ctx, which, ahead);
    return first;
}

int event_loop_deadline_first_commuting(JSContext *ctx, JSValueConst when, const char *name)
{
    char what[EL_ARRIVAL_WHAT_MAX];
    JSValue example;
    int first;

    if (event_loop_may_advance()) return 1;
    g_deadline_race_asked++;
    example = el_next_arrival_example(ctx, what, sizeof what, NULL);
    /* A race this path already decided over the pair (the delivery arm's, event_loop_race_arrival, whose deadline-
       first arm runs this source's step) is answered by that decision, so the step runs what the race put first. */
    first = el_deadline_before_arrival_ask(ctx, when, name, what, JS_DupValue(ctx, example), 0);
    if (first < 0) first = el_rel_nonforking(ctx, when, example, EL_BEFORE);
    JS_FreeValue(ctx, example);
    /* With no example on either side no order is computed, and the orders are one outcome, so the deadline is
       taken: the clock moves and the arrivals follow it. */
    if (first == SOLVER_NO_NONFORKING_ARM) first = 1;
    if (first) el_num_set(ctx, g_atom_licence, 1);
    return first;
}

int event_loop_deadline_before_arrival(JSContext *ctx, JSValueConst when, const char *name)
{
    char what[EL_ARRIVAL_WHAT_MAX];
    JSValue example;
    int first;

    g_deadline_arrival_asked++;
    example = el_entry_arrival(el_delivered_entry(), el_answered_arrival_example(ctx), what, sizeof what);
    first = el_deadline_before_arrival_of(ctx, when, name, what, example);
    if (first) el_num_set(ctx, g_atom_licence, 1);
    return first;
}

/* The order of the timer task the stamps queued ahead of the answered reply about to be delivered. HTML §8.7
   Timers's run steps after a timeout performs its completion steps, which queue the task, once the wait
   completes, and the reply's task is queued when it arrives, both in parallel with the task that carried the
   clock past them; so whichever came first is the reply's unknown arrival against the expiry `when`. It can
   precede `when` only if the reply was asked for before it (solver/pending.h's PEND_ASKED_AT); otherwise, and
   for an entry with no ask moment, the timer task is first. The arrival's example is the point the reply landed at
   (PEND_LANDED), so the run carrying the examples keeps the stamps' order and the arrival-first arm is an
   assumption. No clock moves, so no licence is raised. */
static int el_stamped_before_arrival(JSContext *ctx, JSValueConst when, const char *name)
{
    int64_t landed;
    JSValue asked = pending_ready_next_asked_at(flow_running()->pending, &landed);
    int first = 1;

    if (!JS_IsUndefined(asked) && event_loop_before(ctx, asked, when)) {
        char what[EL_ARRIVAL_WHAT_MAX];
        double at = 0;
        JSValue moment = event_loop_moment_at(ctx, landed);
        JSValue example = el_example_ms(ctx, moment, &at) ? JS_NewFloat64(ctx, at) : JS_UNDEFINED;

        JS_FreeValue(ctx, moment);

        g_deadline_arrival_asked++;
        example = el_entry_arrival(el_delivered_entry(), example, what, sizeof what);
        first = el_deadline_before_arrival_of(ctx, when, name, what, example);
    }
    JS_FreeValue(ctx, asked);
    return first;
}

int event_loop_deadline_before_arrival_commuting(JSContext *ctx, JSValueConst when, const char *name)
{
    char what[EL_ARRIVAL_WHAT_MAX];
    JSValue example;
    int first;

    g_deadline_arrival_asked++;
    example = el_entry_arrival(el_delivered_entry(), el_answered_arrival_example(ctx), what, sizeof what);
    first = el_deadline_before_arrival_ask(ctx, when, name, what, JS_DupValue(ctx, example), 0);
    if (first < 0) first = el_rel_nonforking(ctx, when, example, EL_BEFORE);
    JS_FreeValue(ctx, example);
    if (first == SOLVER_NO_NONFORKING_ARM) first = 1;
    if (first) el_num_set(ctx, g_atom_licence, 1);
    return first;
}

int event_loop_race_commutes(JSContext *ctx, EventLoopDeadline which)
{
    DCHECK(which < EVENT_LOOP_DEADLINE_N && g_deadline_ops[which] != NULL,
           "a race was asked whether it commutes for a source the event loop does not hold");
    return !g_deadline_ops[which]->runs_page_code(ctx) && !engine_arrivals_run_page_code(ctx);
}

void event_loop_deadline_source_set(EventLoopDeadline which, const EventLoopDeadlineOps *ops)
{
    DCHECK(which < EVENT_LOOP_DEADLINE_N, "a deadline source claimed a slot the event loop does not hold");
    DCHECK(ops == NULL || g_deadline_ops[which] == NULL,
           "a second component claimed one of the event loop's clock-driven sources — one per event loop");
    DCHECK(ops == NULL || (ops->pending != NULL && ops->deadline != NULL && ops->run != NULL &&
                           ops->runs_page_code != NULL),
           "a deadline source was claimed without one of its four answers");
    g_deadline_ops[which] = ops;
}

int event_loop_deadline_pending(JSContext *ctx)
{
    int k;

    for (k = 0; k < EVENT_LOOP_DEADLINE_N; k++)
        if (g_deadline_ops[k] != NULL && g_deadline_ops[k]->pending(ctx)) return 1;
    return 0;
}

/* The earliest deadline any source holds, in `*best` (owned by the caller, JS_UNDEFINED on entry) and `*best_name`: its
   source, or -1. A later source wins only strictly before an earlier one, the order the idle ladder asks them in. */
static int el_earliest_deadline(JSContext *ctx, JSValue *best, EventLoopDeadlineName *best_name)
{
    int src = -1, k;

    for (k = 0; k < EVENT_LOOP_DEADLINE_N; k++) {
        JSValue when = JS_UNDEFINED;
        EventLoopDeadlineName name;

        if (g_deadline_ops[k] != NULL && g_deadline_ops[k]->deadline(ctx, &when, &name) &&
            (src < 0 || event_loop_before(ctx, when, *best))) {
            JS_FreeValue(ctx, *best);
            *best = when;
            *best_name = name;
            src = k;
        } else {
            JS_FreeValue(ctx, when);
        }
    }
    return src;
}

/* Whether the host still holds the clock before `when`, which is ahead of it. An unknown moment waits for its example,
   and one with none for nothing, since it names no moment real time could reach. */
static bool el_paced_holds(JSContext *ctx, JSValueConst when)
{
    double ms;

    return el_example_ms(ctx, when, &ms) && engine_paced_holds(ms);
}

/* Whether the arrival next on the running flow's reply clock is already at hand (a peer's record or operation, or an
   answer the host has given) and due before `when`: nothing in it waits for real time, so its task comes first. */
static bool el_arrival_at_hand_before(JSContext *ctx, JSValueConst when)
{
    const Flow *f = flow_running();
    char what[EL_ARRIVAL_WHAT_MAX];
    int64_t due = 0, reply = pending_next_due(f->pending);
    int peer = engine_peer_arrival_ahead(f, &due, what, sizeof what);
    double ms;

    if (reply > 0 && (!peer || reply <= due)) {
        if (pending_next_due_owed(f->pending)) return false;
        due = reply;
    } else if (!peer) {
        return false;
    }
    return el_example_ms(ctx, when, &ms) && due - (int64_t)el_num_get(ctx, g_atom_origin) < el_unit_at_or_after(ms);
}

bool event_loop_paced_wait(JSContext *ctx)
{
    JSValue best = JS_UNDEFINED, now;
    EventLoopDeadlineName name;
    bool holds = false;
    const int asked = decide_cursor();
    const bool recorded = flow_deliver_came(flow_running(), asked, INT_MAX);
    int src;

    if (!engine_clock_paced() && !recorded) return false;
    if ((src = el_earliest_deadline(ctx, &best, &name)) >= 0) {
        now = event_loop_now(ctx);
        holds = event_loop_before(ctx, now, best);
        /* An arrival at hand is due first by its example, and the path may be the one whose arm puts the deadline
           first: the race the source's step would ask is asked here, so that arm waits too. A replay asks it here
           where its recorded path rested past that ask, for a record handed to it there. */
        if (holds && (recorded || el_arrival_at_hand_before(ctx, best)))
            holds = event_loop_race_commutes(ctx, (EventLoopDeadline)src)
                  ? event_loop_deadline_first_commuting(ctx, best, name.s)
                  : event_loop_deadline_first(ctx, (EventLoopDeadline)src, best, name.s);
        holds = holds && (el_paced_holds(ctx, best) || flow_deliver_came(flow_running(), asked, decide_cursor()));
        JS_FreeValue(ctx, now);
    }
    JS_FreeValue(ctx, best);
    return holds;
}

int event_loop_race_arrival(JSContext *ctx, int stamped)
{
    JSValue best = JS_UNDEFINED, now;
    EventLoopDeadlineName best_name;
    const int asked = decide_cursor();
    int src = -1, first = 0, ran, ahead;
    bool holds;

    if (stamped) {
        /* The timer source's task is queued ahead of the arrival by the stamps: its deadline is the one asked. */
        DCHECK(g_deadline_ops[EVENT_LOOP_DEADLINE_TIMER] != NULL,
               "the arrival was raced against a stamped timer task with no timer source claimed");
        if (g_deadline_ops[EVENT_LOOP_DEADLINE_TIMER]->deadline(ctx, &best, &best_name))
            src = EVENT_LOOP_DEADLINE_TIMER;
        DCHECK(src >= 0, "the stamps queued a timer task ahead of the arrival and the timer source holds no "
                         "deadline — timer_due_stamp and timer_deadline walked to different maps");
    }
    if (!stamped) src = el_earliest_deadline(ctx, &best, &best_name);
    if (src < 0) return 0;
    now = event_loop_now(ctx);
    ahead = event_loop_before(ctx, now, best);
    DCHECK(!(stamped && ahead), "a timer task the stamps queued has a deadline ahead of the clock — "
                                "timer_due_stamp stamps an entry only once the clock has reached its expiry");
    /* Named residual. Not covered: a deadline the clock has reached whose task the stamps put behind the reply
       (the reply landed first) is not asked, so the arrival goes first. Next diff builds: the same predicate
       asked there for every source, beside the measured family size its rendering opportunities add. Absence
       shows as: a reply that landed during a long task always delivered before a timer or frame the task
       also reached, when the reply was asked for before that deadline. */
    first = !ahead ? stamped && el_stamped_before_arrival(ctx, best, best_name.s)
          : event_loop_race_commutes(ctx, (EventLoopDeadline)src)
          ? event_loop_deadline_before_arrival_commuting(ctx, best, best_name.s)
          : event_loop_deadline_before_arrival(ctx, best, best_name.s);
    holds = first && ahead &&
            (el_paced_holds(ctx, best) || flow_deliver_came(flow_running(), asked, decide_cursor()));
    JS_FreeValue(ctx, now);
    JS_FreeValue(ctx, best);
    /* A candidate whose delivery contradicted its recorded path at that ask has no timeline from here: the
       source's step would ask again, and nothing more is asked of it (solver/decide.c's decide_arm). */
    if (!first || flow_running()->delivery_contradicted) return 0;
    if (holds) return -1;
    ran = g_deadline_ops[src]->run(ctx);
    DCHECK(ran, "the source whose deadline the race put before the next arrival did not run its task — its "
                "deadline answer and its idle step walked to different entries, or read the race differently");
    (void)ran;
    return 1 + src;
}

/* The race as the scheduler's ladder names its answer. */
static EngineDeadlineRace event_loop_race_arrival_hook(JSContext *ctx, int stamped)
{
    static const EngineDeadlineRace unit[EVENT_LOOP_DEADLINE_N] = {
        [EVENT_LOOP_DEADLINE_RENDERING] = ENGINE_RACE_RENDERING,
        [EVENT_LOOP_DEADLINE_TIMER] = ENGINE_RACE_TIMER,
    };
    int ran = event_loop_race_arrival(ctx, stamped);

    return ran < 0 ? ENGINE_RACE_PACED : ran == 0 ? ENGINE_RACE_ARRIVAL_FIRST : unit[ran - 1];
}

void event_loop_advance_census(long *asked, long *declined)
{
    DCHECK(asked != NULL && declined != NULL,
           "the clock licence's census was asked for one of its two numbers — a refusal count with no ask "
           "count beside it cannot say whether the licence was ever wanted, which is the difference between a "
           "page that armed no timer and an engine that refused every one it had");
    *asked = g_advance_asked; *declined = g_advance_declined;
}

/* THE JUMP'S PREMISE — see event_loop.h for the whole of why this is a question and what falsifies it.
   IT TAKES NO CONTEXT because it is not a question about a realm: the clock is the AGENT's and the debt is
   the RUNNING FLOW's, and neither is reached through a JSContext. */
int event_loop_may_advance(void)
{
    Flow *f = flow_running();
    int may;

    /* ASKED ONLY BETWEEN A FLOW'S TASKS, which is where both callers stand — the scheduler's idle ladder,
       inside a flow's own step. With no flow running there is no timeline to move and no register to ask, so
       an answer here would be a claim about nobody's clock.
       A `CHECK` AND NOT A `DCHECK`, because this operation is the FIRST RELEASE DEREFERENCE of the running
       flow in this file. event_loop_work_reach asserts the same pointer non-null and never follows it, so a
       DCHECK was the whole guard there; here the pointer is followed to its register, and the callers reach
       this through ordinary control flow rather than through an assert — so in a release build a DCHECK would
       be compiled out in exactly the build where the dereference happens, trading a dev abort for a segfault. */
    CHECK(f != NULL,
          "the event loop was asked whether its clock may jump with NO FLOW RUNNING — the clock's fields ride "
          "the per-flow COW delta and the debt that licenses the jump is the running flow's own register, so "
          "outside a flow this question has no timeline to be about and no register to read it from");
    /* COUNTED AT THE ASK, AHEAD OF THE ANSWER, so the pair is a partition of one event rather than two
       writers agreeing — `declined <= asked` is then true by construction and not by inspection. */
    g_advance_asked++;
    may = !el_arrival_outstanding(f);
    if (!may) g_advance_declined++;
    return may;
}

void event_loop_advance_to(JSContext *ctx, JSValueConst when, JSValueConst due)
{
    /* AGAINST THE MOMENT THE LOOP STANDS AT, which is the base PLUS the work retired since it — not the bare
       base field. Reading the field here would compare a task source's due moment against a moment the loop
       left behind, and every timer whose expiry the running task overran would then look like a backwards
       move to an assert and like a forwards one to the caller.
       THE IDENTITY OF A COMPUTED MOMENT IS STABLE, which is what lets this read discharge what the CALLER's
       own ask decided over its own copy of the same sum: an operator's hook composes a derived value's
       identity from the operator and its operands' identities (solver/concolic.h), so two computations of
       `base + elapsed` over the same two fields are one identity and therefore one predicate key. */
    JSValue now = event_loop_now(ctx);

    /* READ, NEVER RE-EVALUATED. Over an unknown a comparison is an arm to take, and an assertion that forks
       would mint a sibling whose only content is the violated invariant. The caller reached this move by
       ASKING event_loop_before, so the answer is already in this flow's constraint; -1 (never asked) is
       uncertainty and keeps quiet, exactly as an undecided branch keeps both arms everywhere else. */
    DCHECK(event_loop_before_decided(ctx, when, now) != 1,
           "the event loop's clock was asked to move BACKWARDS — a moment already passed is a task that "
           "should have run before whatever is asking, and on a PER-FLOW clock it is also how a flow reading "
           "another timeline's clock announces itself");
    DCHECK(JS_IsUndefined(due) || event_loop_before_decided(ctx, due, when) != 1,
           "the event loop's clock was moved PAST a task source that is already due — a source that steps over "
           "an earlier one runs the page's work in an order the page did not write, which is exactly what "
           "virtual time makes easy to get wrong (a long timeout landing in the middle of the work it was set "
           "to outlast)");
    /* THE THIRD INVARIANT — THE JUMP'S PREMISE, READ THE SAME WAY THE OTHER TWO ARE. A move to a moment the
       clock ALREADY STANDS AT retires work and manufactures nothing, so it is always allowed; a move to a
       moment AHEAD of it is the substitution event_loop.h describes, and it is licensed only while nothing
       outside this flow's program can queue work into it. Which of the two this is comes from the CALLER's
       own ask (`now < when`), read and never re-evaluated: over an unknown expiry a comparison is an arm to
       take, and an assertion that forks manufactures the world in which it holds. -1 is "never asked", which
       is a caller that did not go through the ordering at all and is caught by the monotonicity read above. */
    DCHECK(event_loop_before_decided(ctx, now, when) != 1 || el_num_get(ctx, g_atom_licence) == 1 ||
           (flow_running() != NULL && !el_arrival_outstanding(flow_running())),
           "the event loop's clock was jumped FORWARD to a moment it has not reached while the host still "
           "owes this flow a reply — HTML has no step that moves a clock (every read of the unsafe shared "
           "current time in §8.1.7.3 Processing model is a read, and both task sources become due by a WAIT), "
           "so this jump is a SUBSTITUTION for that wait and it is sound only while nothing outside this "
           "flow's own program can put a task on one of its queues. With a reply in flight it is not a model "
           "of the wait but a decision of it, always the same way: a virtual deadline of any size arrives "
           "instantly and beats the network deterministically. The caller must not move the clock here — it "
           "reports NO SOURCE DUE (a task whose expiry the clock has not reached is not a runnable task under "
           "§8.1.7.3 step 2) and the flow parks host-owed until the host pays");
    /* The jump stands in for a wait, and the network spends it too: the running flow's reply clock moves to the
       first unit at or after `when`'s example, and a known `when` is replaced by that unit's moment, so the clock
       stays the reply clock's function (event_loop_now). An unknown `when` keeps its identity; its example is
       within the unit below. A moment with no example has no unit to move to. The move sets the base and the
       reply clock it stands at together, so the work the old base counted is subsumed rather than added. */
    {
        Flow *f = flow_running();
        int64_t origin = (int64_t)el_num_get(ctx, g_atom_origin), from = engine_loop_clock(), to = from;
        double b = 0;
        JSValue base = JS_DupValue(ctx, when);

        DCHECKF(f != NULL && f->pc.reask_slot == 0,
                "the event loop's clock was moved while its flow re-dispatches what precedes its re-ask at path "
                "work %lld — the clock stands at the ask there, and a move would be no move of its path",
                (long long)(f ? f->pc.reask_path : -1));
        if (el_identical(ctx, when, now)) {
            /* The moment the loop stands at: no unit is crossed. */
        } else if (el_example_ms(ctx, when, &b)) {
            /* Whether this path's arms, over an unknown on either side, put the deadline after the clock, or only
               not before it. */
            const int arms = concolic_is(when) || concolic_is(now),
                      after = arms && event_loop_before_decided(ctx, now, when) == 1,
                      reached = arms && event_loop_before_decided(ctx, when, now) == 0;

            to = origin + el_unit_at_or_after(b);
            /* Where the examples answer otherwise, the deadline is reached at the earliest moment the arms admit, the
               next unit or the one the clock is at. An unknown one keeps its identity, and with it the example its
               identity was minted with, so the loop's moment reads that example plus the work since. */
            if (to < from + after && (after || reached)) to = from + after;
            DCHECKF(to >= from,
                    "the event loop's clock jumped to %.17g ms, before the reply clock's unit %lld it stands at — "
                    "the monotonicity ask above decided otherwise", b, (long long)(from - origin));
            if (JS_IsNumber(when)) {
                JS_FreeValue(ctx, base);
                base = JS_NewFloat64(ctx, el_unit_ms(to - origin));
            }
            if (to > from) engine_reply_wait(f, to - from);
        } else {
            DFAIL("the event loop's clock jumped to a moment with no example, so the wait it stands in for has no "
                  "unit the reply clock can move to; build the unit from the deadline's domain");
        }
        engine_task_begins(f);
        el_num_set(ctx, g_atom_at, (double)to);
        el_set(ctx, g_atom_now, base);
        JS_FreeValue(ctx, base);
    }
    JS_FreeValue(ctx, now);
    el_num_set(ctx, g_atom_licence, 0);   /* the licence covers this one move */
}

void event_loop_reach(JSContext *ctx, JSValueConst when, JSValueConst due)
{
    /* The clock as it stands after the caller's asks, which are this path's work: the order is asked again over
       it, so advance_to's monotonicity read has this decision to discharge. */
    JSValue now = event_loop_now(ctx);
    int passed = event_loop_before(ctx, when, now);

    JS_FreeValue(ctx, now);
    if (passed) {
        el_num_set(ctx, g_atom_licence, 0);
        return;
    }
    event_loop_advance_to(ctx, when, due);
}

JSValue event_loop_last_render(JSContext *ctx) { return el_get(ctx, g_atom_render); }

int64_t event_loop_since_rendering(JSContext *ctx)
{
    int64_t at = (int64_t)el_num_get(ctx, g_atom_rendered_at), now = engine_loop_clock();

    DCHECKF(now >= at, "rendering last had its turn at reply clock %lld, past the running flow's %lld", (long long)at,
            (long long)now);
    return now - at;
}

void event_loop_rendering_turn(JSContext *ctx)
{
    el_num_set(ctx, g_atom_rendered_at, (double)engine_loop_clock());
    el_num_set(ctx, g_atom_queued, 0);
    if (event_loop_input_since_frame(ctx) != INPUT_SINCE_FRAME_NONE) el_num_set(ctx, g_atom_input, INPUT_SINCE_FRAME_NONE);
}

bool event_loop_frame_queued(JSContext *ctx) { return el_num_get(ctx, g_atom_queued) != 0; }

InputSinceFrame event_loop_input_since_frame(JSContext *ctx) { return (InputSinceFrame)el_num_get(ctx, g_atom_input); }

void event_loop_input_turn(JSContext *ctx, bool discrete)
{
    const InputSinceFrame since = event_loop_input_since_frame(ctx);

    el_num_set(ctx, g_atom_input_at, (double)engine_loop_clock());
    if (discrete && since != INPUT_SINCE_FRAME_DISCRETE) {
        el_num_set(ctx, g_atom_input, INPUT_SINCE_FRAME_DISCRETE);
        el_num_set(ctx, g_atom_input_before, (double)engine_person_acts_come());
    } else if (since == INPUT_SINCE_FRAME_NONE) {
        el_num_set(ctx, g_atom_input, INPUT_SINCE_FRAME_GATHERED);
    }
}

int64_t event_loop_input_before_frame(JSContext *ctx) { return (int64_t)el_num_get(ctx, g_atom_input_before); }

int64_t event_loop_since_input(JSContext *ctx)
{
    const int64_t frame = event_loop_since_rendering(ctx), act = engine_loop_clock() - (int64_t)el_num_get(ctx, g_atom_input_at);

    DCHECKF(act >= 0, "the person's last act ended %lld units past the running flow's reply clock", (long long)-act);
    return act < frame ? act : frame;
}

void event_loop_set_last_render(JSContext *ctx)
{
    /* THE CLOCK'S VALUE, not the base field — §8.1.7.3 Processing model's in-parallel list step 2 says "Set
       eventLoop's last render opportunity time to the unsafe shared current time", and the unsafe shared
       current time in this engine is what event_loop_now answers, work included. */
    JSValue now = event_loop_now(ctx);

    el_set(ctx, g_atom_render, now);
    el_num_set(ctx, g_atom_rendered_at, (double)engine_loop_clock());
    el_num_set(ctx, g_atom_queued, 1);
    JS_FreeValue(ctx, now);
    el_num_set(ctx, g_atom_frames, el_num_get(ctx, g_atom_frames) + 1);
}

double event_loop_render_opportunities(JSContext *ctx) { return el_num_get(ctx, g_atom_frames); }

/* HTML §8.7 Timers's timer initialization steps step 3, ASKED — see event_loop.h. */
int event_loop_timer_nesting(JSContext *ctx)
{
    double d = el_num_get(ctx, g_atom_nest);

    DCHECK(d >= 0 && d == (double)(int)d,
           "HTML §8.7 Timers's timer nesting level of the currently running task is not a non-negative "
           "integer — it starts at 0 for an event loop running no task of that algorithm and is only ever "
           "moved by step 11 (\"Set task's timer nesting level to nestingLevel\") to a value step 10 "
           "incremented, so anything else means a writer other than §8.7 Timers's own task reached this field");
    return (int)d;
}

/* HTML §8.1.7.3 Processing model steps 2.5 and 2.7 — see event_loop.h. */
void event_loop_set_timer_nesting(JSContext *ctx, int level)
{
    DCHECK(level >= 0,
           "HTML §8.1.7.3 Processing model step 2.5 was asked to make a task whose timer nesting level is "
           "NEGATIVE the currently running one — §8.7 Timers's step 10 increments from 0, so a task this "
           "algorithm created is at 1 or above and every other task is at 0");
    el_num_set(ctx, g_atom_nest, level);
}

double event_loop_task_seq_peek(JSContext *ctx) { return el_num_get(ctx, g_atom_seq); }

double event_loop_task_seq(JSContext *ctx)
{
    double seq = el_num_get(ctx, g_atom_seq);

    el_num_set(ctx, g_atom_seq, seq + 1);
    return seq;
}
