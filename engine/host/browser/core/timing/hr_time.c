/* HIGH RESOLUTION TIME Level 3 §4. See hr_time.h for what this is and why the time origin is an environment
   field rather than a static, a document field or a concolic. */
#include <math.h>
#include <stdio.h>
#include <stdlib.h>

#include "check.h"
#include "quickjs.h"
#include "core/agent_state.h"
#include "core/frame/agent_cluster.h"
#include "core/realm.h"
#include "core/timing/event_loop.h"
#include "core/timing/hr_time.h"
#include "solver/concolic.h"   /* the clock is a MOMENT, so §4's operations run over unknown external input */
#include "solver/env_record.h" /* §4's wall clock, the one reading the environment record keeps for this agent */

/* §4's TIME RESOLUTION, in the millisecond unit DOMHighResTimeStamp is measured in. Step 1: "let time
   resolution be 100 microseconds, or a higher implementation-defined value". Step 2: "if
   crossOriginIsolatedCapability is true, set time resolution to be 5 microseconds, or a higher
   implementation-defined value". Both steps permit a COARSER value and this engine takes neither offer: a
   higher value is a worse answer to every question a page asks about its own timing, and the page can see the
   difference. Which of the two applies is the ENVIRONMENT'S question and is asked below, not chosen here. */
#define HR_TIME_RESOLUTION_MS          0.1
#define HR_TIME_RESOLUTION_ISOLATED_MS 0.005

/* §4's estimated monotonic time of the Unix epoch — "Each group of environment settings objects that could
 * possibly communicate in any way has an estimated monotonic time of the Unix epoch, a moment on the monotonic
 * clock". A group, so it is agent state and not realm state: an instance is one origin-keyed agent cluster and
 * every realm it builds shares one estimate, so a document and its same-origin child agree about when 1970 was.
 *
 * It is the one place the wall clock enters §4. Flags are the latches rather than a sentinel in the double,
 * because a legitimate estimate is a large negative number; g_epoch_known is the flag the release owes and
 * platform_agent_free checks, and g_wall_known says the reading below has been taken.
 *
 * The monotonic clock is the event loop's virtual clock and must stay so. The wall clock is read once per agent,
 * to place the monotonic clock's zero against the Unix epoch, and the reading is an input the environment record
 * keeps (solver/env_record.h), so a re-execution answers it rather than reading again. Not reading it would be a
 * fabrication: `new Date(performance.timeOrigin + performance.now())` would render January 1970. Date.now()
 * (hr_time_wall_now) and File §4.1's `lastModified` hand the page the same reading, so HR-TIME §9.2 Clock drift's
 * comparison of `performance.timeOrigin` against `Date.now() - performance.now()` finds the two agreeing. */
static int    g_epoch_known;         /* §4's "whose value is initialized by the following steps", once per agent */
static double g_epoch_estimate_ms;   /* defined ONLY while g_wall_known — see above for why no value can latch */
/* The first realm's monotonic moment, defined only while g_epoch_known, and the wall-clock reading placed against
   it: the environment record's (solver/env_record.h), read at the first ask and kept with the epoch estimate it
   initializes while g_wall_known. The record never changes an answered entry, so the pair cannot go stale. */
static double g_session_moment_ms;
static double g_session_wall_ms;
static int    g_wall_known;

/* §4 STEP 3's FLOOR, run on a number. The one arithmetic in this file, so that the known path and the example
   of the unknown path cannot drift apart — and so that every call of `coarsen time` this component makes rounds
   the same way, on either of the two grids §4 step 1 and step 2 name. It is ABOVE the install because the
   install is now a caller and is the EARLIEST one; it sat below while its only caller was hr_time_coarsen,
   which nothing runs before a realm has been built. */
static double hr_floor(double m, double resolution)
{
    return floor(m / resolution) * resolution;
}

/* §4: "Performance measurements report a duration from a moment early in the initialization of a relevant
 * environment settings object. That moment is stored in that settings object's time origin." The creator states
 * it (core/realm.h's realm_install_intrinsics, read back raw by realm_time_origin): HTML §7.3.2.1 reads
 * unsafeContextCreationTime when the browsing context is created, earlier than a deferred realm's build. This
 * install initializes only the group's estimate.
 * The raw moment is stored and coarsened at each read (hr_time_origin), for two reasons. `coarsen time`'s
 * resolution is the environment's cross-origin isolated capability, which HTML §7.2.2.6 defines over the
 * window's associated Document, and that does not exist during the realm's construction (core/platform.c
 * installs `document` last). And `relative high resolution coarse time` is the duration from the origin to a
 * coarse moment, so an origin off the grid would leave a sub-resolution remainder and go NEGATIVE for a moment
 * equal to it, which hr_time_relative asserts against; coarsening both ends at the read keeps every timestamp a
 * multiple of the resolution, as a browser reports, and the floor is a pure function of the stored moment. */
static void hr_time_install(JSContext *ctx)
{
    JSValue moment = realm_time_origin(ctx);

    /* §4's four steps that initialize the group's estimated monotonic time of the Unix epoch. Step 2's moment is
       taken at the first realm this agent builds: hr_time_init runs in core/platform.c's declare pass, before the
       event loop's record exists, and `event_loop_now` is per flow, so a later read would make an agent-wide fact
       one flow's. Step 1's reading is the environment record's, which is the instance's and no flow's, so it is
       read at the first ask (hr_time_wall_reading), where steps 3 and 4 run. */
    if (!g_epoch_known) {
        double monotonic_ms = 0;

        /* §4 step 2: "Let monotonic time be the monotonic clock's unsafe current time." It is the first realm's
           stated time origin, read once, so the estimate and that origin are placed by one moment. Before any flow
           has run the loop has reached no task source, so the moment is known. Step 1's wall clock is read by
           hr_time_wall_reading at the first ask, from the environment record, and steps 3 and 4 run there. */
        DCHECK(JS_IsNumber(moment),
               "HR-TIME §4's estimated monotonic time of the Unix epoch was initialized from a monotonic "
               "moment this run does not KNOW — the estimate is one fact for the whole agent, so a derivation "
               "here would hand every realm's `performance.timeOrigin` an unknown and fork every branch over "
               "it. BUILD the group fact where the group is created rather than at the first realm: carry the "
               "agent's starting moment on the agent (core/agent_state.h) and initialize this from that");
        JS_ToFloat64(ctx, &monotonic_ms, moment);
        g_session_moment_ms = monotonic_ms;
        g_epoch_known = 1;
    }
    JS_FreeValue(ctx, moment);
}

/* §4 steps 1, 3 and 4 at the first ask of either wall-clock reader: step 1's reading is the environment record's
   (solver/env_record.h), so a resumed residue, a re-fire recipe or a host's environment document that stated it
   answers here, and otherwise the record draws it. Step 4 passes no cross-origin isolated capability, so `coarsen
   time` takes its default of false and the grid is 100 microseconds; that is hr_floor and not hr_time_coarsen,
   whose contract is to ask an environment, which a group does not have. */
static void hr_time_wall_reading(void)
{
    const char *v;

    DCHECK(g_epoch_known, "the wall clock was asked before the first realm's install took §4's monotonic moment");
    if (g_wall_known) return;
    v = env_record_answer(ENV_WALL_CLOCK, 0);
    g_session_wall_ms = strtod(v, NULL);
    /* Step 3: "Let epoch time be monotonic time - (wall time - Unix epoch)", the epoch being the reading's zero. */
    g_epoch_estimate_ms = hr_floor(g_session_moment_ms - g_session_wall_ms, HR_TIME_RESOLUTION_MS);
    g_wall_known = 1;
}

JSValue hr_time_origin(JSContext *ctx)
{
    JSValue v = realm_time_origin(ctx), coarse;

    DCHECK(JS_IsNumber(v) || concolic_is(v),
           "an environment's TIME ORIGIN is neither a moment on the monotonic clock nor a derivation of one — "
           "HR-TIME §4 stores the clock's moment at this environment's creation, which its creator states to "
           "realm_install_intrinsics");
    /* §4's coarsen time, at the read — see hr_time_install for why it cannot be at the write. The stored
       moment is read back from the realm by this call and released here; what leaves is the coarsening. */
    coarse = hr_time_coarsen(ctx, v);
    JS_FreeValue(ctx, v);
    return coarse;
}

/* THE OPERATION'S NAME, one per resolution, because §4 takes the resolution as an argument and two
   environments coarsening the same moment on different grids produce two different values. decide.c keys a
   predicate by the identity of the value a branch tests, and a derivation's identity is composed from its
   operand and this name — so one name for both grids would make a narrowing decided in an isolated
   environment decide the same branch in one that is not. */
static const char HR_COARSEN_OP[] = "HR-TIME §4 Time Origin coarsen time (100us)";
static const char HR_COARSEN_OP_ISOLATED[] = "HR-TIME §4 Time Origin coarsen time (5us)";

JSValue hr_time_coarsen(JSContext *ctx, JSValueConst unsafe_moment)
{
    /* §4 steps 1-2, decided from THE ENVIRONMENT'S OWN cross-origin isolated capability. §4 does not name a
       constant: it takes `crossOriginIsolatedCapability` as an argument, and every caller passes "global's
       relevant settings object's cross-origin isolated capability" — HTML §7.2.2's field, computed by
       core/frame/agent_cluster.h. `ctx` IS that global, which is why this is asked per call and per realm and
       never once for the agent.
     *
     * IT IS A COMPONENT'S ANSWER AND NOT A PROBE OF THE GLOBAL. This asked `realm_awaits(ctx,
     * "crossOriginIsolated", ...)` while the capability had no C answer, and the member's arrival made the
     * probe fire on the first coarsen of every run — the stale-assertion failure, one turn after it was
     * written. Asking the component instead also removes the ordering hazard the probe carried: the answer
     * exists before any realm intrinsic is installed, so `hr_time_install` can coarsen the time origin itself. */
    int isolated = agent_cluster_cross_origin_isolated(ctx);
    double resolution = isolated ? HR_TIME_RESOLUTION_ISOLATED_MS : HR_TIME_RESOLUTION_MS;

    /* §4 step 3: "in an implementation-defined manner, coarsen AND POTENTIALLY JITTER timestamp such that its
       resolution will not exceed time resolution". This engine takes the coarsening and declines the jitter —
       see hr_time.h for why that is a design constraint and not a shortcut. Flooring onto the grid is then the
       whole of step 3, and it is MONOTONE (division, floor and multiplication all are), which is what makes
       hr_time_relative's non-negative duration an invariant rather than a hope. */
    if (!concolic_is(unsafe_moment)) {
        double m = 0;

        DCHECK(JS_IsNumber(unsafe_moment),
               "HR-TIME §4's coarsen time was given something that is neither a moment on the monotonic clock "
               "nor unknown external input — its argument is the event loop's virtual clock or a moment taken "
               "off it, and every producer of one writes one of the two");
        JS_ToFloat64(ctx, &m, unsafe_moment);
        DCHECK(m >= 0.0,
               "HR-TIME §4's coarsen time was given a moment BEFORE the agent's clock started — the unsafe "
               "shared current time in this engine is the event loop's virtual clock, which begins at zero and "
               "never runs backwards (core/timing/event_loop.h asserts the second half at every move)");
        return JS_NewFloat64(ctx, hr_floor(m, resolution));
    }
    /* §4 STEP 3 OVER AN UNKNOWN MOMENT IS THE SAME OPERATION, PERFORMED. It is a DERIVATION: the result names
       §4's algorithm as what produced it and carries the moment's own provenance, so a page branching on a
       coarsened moment branches on a value whose identity is (this operation, that moment) and not on a
       number this file chose. The EXAMPLE is the REAL floor run on the moment's own example — the engine
       running the actual operation on the concrete, which is what §Solver-half means by the example
       propagating, and not a label a hook derived. Where the moment has no example the derivation has none
       either: @H never invents. Nothing here is clamped and nothing reads the example to DECIDE anything. */
    {
        JSValue ex = concolic_example(ctx, unsafe_moment), out = JS_UNDEFINED;

        if (JS_IsNumber(ex)) {
            double m = 0;

            JS_ToFloat64(ctx, &m, ex);
            out = JS_NewFloat64(ctx, hr_floor(m, resolution));
        }
        JS_FreeValue(ctx, ex);
        return concolic_builtin_hook(ctx, unsafe_moment, isolated ? HR_COARSEN_OP_ISOLATED : HR_COARSEN_OP,
                                     out);
    }
}

/* HR-TIME §4 Time Origin's UNSAFE SHARED CURRENT TIME — verbatim: "must return the unsafe current time of the
 * monotonic clock". IT IS ITS OWN OPERATION AND NOT A LINE INSIDE `current high resolution time`, because §4
 * gives it two readers (`current high resolution time` and `coarsened shared current time`) and because it is
 * the ONE place in this engine that reads the monotonic clock — the day the clock's own definition changes,
 * there is one site to change and no second answer to disagree with it.
 *
 * WHICH CLOCK IT IS. There is no wall clock in a headless run, and a second time source would order a timestamp
 * against the queue that runs the listeners observing it differently from the queue itself. So the monotonic
 * clock here IS the event loop's virtual clock (core/timing/event_loop.h), which is per-flow, time-travels with
 * the flow that reads it, and never decreases — HR-TIME §2.1 Clocks' one hard requirement on the monotonic
 * clock ("The monotonic clock's unsafe current time never decreases"), asserted at its own origin by
 * event_loop_advance_to.
 *
 * IT COUNTS WHILE A TASK RUNS, AND WHAT IT COUNTS IS WORK. §2.1's other sentence — "All clocks on the web
 * platform attempt to count 1 millisecond of clock time per 1 millisecond of real-world time, but they differ
 * in how they handle cases where they can't be exactly correct" — is answered here by the clock's SECOND
 * MOVER: the opcodes the running flow retired, divided once by core/timing/event_loop.h's rate. §2.1 states
 * that as an ATTEMPT and names the differing as the interesting part, and an engine with no real time to
 * attempt it against is such a case; what §2.1 makes a REQUIREMENT of the monotonic clock is only that its
 * unsafe current time never decreases and that it exists within one execution of the user agent, and both hold
 * (event_loop_advance_to asserts the first at its origin; a virtual clock is the second by construction).
 *
 * THIS PARAGRAPH USED TO BE A NAMED RESIDUAL SAYING THE OPPOSITE, and deleting it is the point of the diff
 * that deleted it rather than tidying after one. It said the clock moves only when a task source becomes due,
 * that every duration inside one task is exactly zero, and that the work-derived mover is what THE NEXT DIFF
 * BUILDS in core/timing/event_loop.c. That diff landed, in that file, and this text did not go with it — so
 * for the interval it stood it was the stale-DFAIL failure in its purest form: accurate about the SPEC,
 * authoritative in tone, and wrong about THIS TREE, telling the next reader to build what was already
 * standing. The cost was paid rather than hypothesised: a lane was dispatched to BUILD the second mover, and
 * its whole assignment was to re-derive a design that was already landed in the file this text named. When a
 * mechanism lands, the prose that described its absence is part of the mechanism's diff.
 *
 * WHAT A READ ACTUALLY OBSERVES, stated precisely enough to be falsifiable, because "the clock advances" is
 * not the same claim as "the clock advances at this opcode". Retired work is BANKED at the interpreter's yield
 * poll (quickjs.h's JSFlowControlHooks `work`, relayed to event_loop_work_advance), and the poll runs where a
 * yield request is standing — a loop back-edge, a call, a fork, a host request. So a read answers the base
 * plus the work banked at the LAST poll, not the work retired up to this instruction. The lag is bounded by
 * the span to the next raise, and a read of this clock through §7.1's now() is ITSELF a call, so two reads
 * always have a poll between them: consecutive reads inside one task differ, and differ by the work the flow
 * did between the two polls that bracket them. That is what makes `while (performance.now() - t0 < 8)` a loop
 * with an exit — the spin's own iterations are what move its deadline closer.
 *
 * THE REMAINING NARROWNESS IS THE BASELINE, AND IT IS NAMED WHERE THE MOVER IS (core/timing/event_loop.h's
 * residual on event_loop_work_advance), not restated here: work retired with no flow running is discarded,
 * because banking it would write the SHARED baseline and move every sibling's clock by an amount none of their
 * paths produced. Nothing inside a task is affected by it. */
static JSValue hr_time_unsafe_shared_current(JSContext *ctx)
{
    return event_loop_now(ctx);
}

/* HR-TIME §2.2 Moments and Durations' DURATION FROM ONE MOMENT TO ANOTHER, which is the shape of every value
 * §4 returns: `relative high resolution coarse time` is "the duration from ... time origin to coarseTime" and
 * `get time origin timestamp` is "the duration from the estimated monotonic time of the Unix epoch to
 * timeOrigin". TWO callers, ONE subtraction, because the operand ORDER is the half of this that is easy to get
 * backwards and a second copy is a second chance to get it backwards independently.
 *
 * THE SUBTRACTION IS ECMAScript §13.8.2 The Subtraction Operator ( - ), RUN — which §13.15.3
 * ApplyStringOrNumericBinaryOperator performs, the same abstract operation `+` reaches. Its result's identity is
 * composed from the operator and BOTH operands, which is why it goes through the operator rather than through a
 * derivation named for one clause: two environments subtracting two different origins from one coarsened moment
 * must not compose one key. The hook's stack effect is the interpreter's — both operands freed, the result
 * placed in sp[-2] — so both are handed over here. BOTH ARGUMENTS ARE CONSUMED either way. */
static JSValue hr_duration(JSContext *ctx, JSValue from, JSValue to)
{
    JSValue sp[2];

    if (!concolic_is(from) && !concolic_is(to)) {
        double f = 0, t = 0;

        JS_ToFloat64(ctx, &f, from);
        JS_ToFloat64(ctx, &t, to);
        JS_FreeValue(ctx, from);
        JS_FreeValue(ctx, to);
        return JS_NewFloat64(ctx, t - f);
    }
    sp[0] = to;
    sp[1] = from;
    if (!concolic_arith_hook(ctx, sp + 2, JS_CARITH_SUB, 2))
        DFAIL("§13.8.2 The Subtraction Operator ( - ) declined an operand this component has already "
              "established is UNKNOWN — the "
              "concolic value semantics are not installed in this host, so every operator over an unknown "
              "falls through to the ordinary-object path and the next coercion throws out of an expression "
              "the page never wrote (solver/concolic.h: concolic_install_hooks)");
    return sp[0];
}

/* HR-TIME §4 Time Origin's GET TIME ORIGIN TIMESTAMP. §7.2's `timeOrigin` is its only reader, and this is why
 * hr_time.h has said since it was written that the day this engine has a `performance` object it becomes §4's
 * second reader of the origin — it is a DIFFERENT operation over the same stored moment, not the same one.
 *
 * IT TAKES THE STORED MOMENT AND NOT hr_time_origin's COARSENING, and the two-line difference is the spec's.
 * §4 step 1 is "Let timeOrigin be global's relevant settings object's time origin" — the moment as stored, with
 * no coarsening in this algorithm at all — because the coarsening that protects this value has ALREADY happened
 * at the other end: step 4 of the estimate's own initialization coarsened it, so the duration is a moment minus
 * a value on the 100-microsecond grid. hr_time_origin coarsens because ITS reader (`relative high resolution
 * coarse time`) subtracts the origin from a COARSENED moment and both ends have to be on one grid; that reason
 * does not exist here and borrowing its answer would be applying one algorithm's step inside another. */
JSValue hr_time_origin_timestamp(JSContext *ctx)
{
    JSValue origin = realm_time_origin(ctx);

    DCHECK(g_epoch_known,
           "HR-TIME §7.2's `timeOrigin` was read before §4's estimated monotonic time of the Unix epoch was "
           "initialized — the estimate is stamped by the FIRST realm this agent builds and this attribute is "
           "reachable only THROUGH a realm, so the two cannot come apart unless the install stopped running");
    DCHECK(JS_IsNumber(origin) || concolic_is(origin),
           "an environment's TIME ORIGIN is neither a moment on the monotonic clock nor a derivation of one — "
           "HR-TIME §4 stores the clock's moment at this environment's creation, which its creator states to "
           "realm_install_intrinsics");
    hr_time_wall_reading();
    env_record_note_read(ENV_WALL_CLOCK);
    /* §4 step 3: "Return the duration from the estimated monotonic time of the Unix epoch to timeOrigin." */
    return hr_duration(ctx, JS_NewFloat64(ctx, g_epoch_estimate_ms), origin);   /* consumes both */
}

JSValue hr_time_relative(JSContext *ctx, JSValueConst unsafe_moment)
{
    JSValue coarse, origin;

    /* §4's argument is "an unsafe moment FROM THE MONOTONIC CLOCK", and §2.1 Clocks says what a clock reports:
       "the unsafe current time that an algorithm step is executing". A moment this clock has not reached was
       reported by nothing, so it is not a moment of this clock at all — it is a moment some caller COMPUTED
       (§8.1.7.3's next rendering opportunity is one) and handed to the wrong operation, and the timestamp that
       came back would let a page observe an occurrence before the event loop reached it.
       READ, NEVER ASKED, for the reason the negative-duration invariant below is: over an unknown moment a
       comparison is an arm to take rather than a fact to test, so this fires on a DECIDED contradiction and
       stays silent on uncertainty. The clock READ is inside the guard because it is the assertion's operand
       and nothing else's — DCHECKs are free in release, and one that left a property read behind would not be. */
#if APICLIENT_DEV
    APICLIENT_UNPRICED_BLOCK {
        JSValue now = hr_time_unsafe_shared_current(ctx);

        DCHECK(event_loop_before_decided(ctx, now, unsafe_moment) != 1,
               "HR-TIME §4's relative high resolution time was given a moment the monotonic clock HAS NOT "
               "REACHED — §2.1 Clocks reports the moment an algorithm step is executing, so a later moment is "
               "one this caller computed rather than one the clock handed it, and the timestamp would date an "
               "occurrence into the event loop's future");
        JS_FreeValue(ctx, now);
    }
#endif

    coarse = hr_time_coarsen(ctx, unsafe_moment);
    origin = hr_time_origin(ctx);

    /* §4: "the duration from global's relevant settings object's time origin to coarseTime". A NEGATIVE
       duration would be a moment this environment can observe that precedes the environment's own creation.
       A deferred child realm (core/frame/window_proxy.h) is handed its navigable's creation moment, HTML
       §7.3.2.1's unsafeContextCreationTime, rather than the later moment it is built at, so this holds for it
       too; a clamp here would report a page's own first frame as moment zero.
       IT IS READ FROM THE CLOCK'S OWN ORDER AND NOT RE-COMPUTED. Over two known moments this is exactly the
       `coarse >= origin` that stood here; over an unknown one a comparison is an arm to take rather than a
       fact to test, so the invariant asks what this flow ALREADY DECIDED (event_loop_before_decided never
       forks) and fires on a decided contradiction. Re-evaluating it would mint a sibling flow whose only
       content is the violated invariant, which is the assertion manufacturing the world in which it holds. */
    DCHECK(event_loop_before_decided(ctx, coarse, origin) != 1,
           "HR-TIME §4's relative high resolution time is NEGATIVE — this environment was asked about a moment "
           "earlier than its own TIME ORIGIN — a creator stated a moment later than the environment's creation "
           "(HTML §7.3.2.1's unsafeContextCreationTime, §10.2.4's unsafeWorkerCreationTime)");
    return hr_duration(ctx, origin, coarse);
}

JSValue hr_time_wall_now(JSContext *ctx)
{
    JSValue elapsed, start, sp[2];

    hr_time_wall_reading();
    env_record_note_read(ENV_WALL_CLOCK);
    elapsed = hr_duration(ctx, JS_NewFloat64(ctx, g_session_moment_ms), hr_time_unsafe_shared_current(ctx));
    /* §21.4.1.1 Time Values and Time Range: millisecond precision, so the elapsed part is floored. */
    if (!concolic_is(elapsed)) {
        double e = 0;

        JS_ToFloat64(ctx, &e, elapsed);
        DCHECK(e >= 0, "the monotonic clock read earlier than the first realm's install");
        elapsed = JS_NewFloat64(ctx, floor(e));
    } else {
        JSValue ex = concolic_example(ctx, elapsed), fl;
        double e = 0;

        if (JS_IsNumber(ex)) JS_ToFloat64(ctx, &e, ex);
        fl = concolic_builtin_hook(ctx, elapsed, "ECMAScript §21.4.1.1 Time Values and Time Range "
                                   "(millisecond precision)", JS_IsNumber(ex) ? JS_NewFloat64(ctx, floor(e))
                                                                              : JS_UNDEFINED);
        JS_FreeValue(ctx, ex);
        JS_FreeValue(ctx, elapsed);
        elapsed = fl;
    }
    start = concolic_is_exploring()
          ? concolic_new(ctx, "{Date.now()}", "Date.now()", CONCOLIC_WHOSE_WORLD, CONCOLIC_TYF_NUMBER,
                         JS_NewFloat64(ctx, g_session_wall_ms))
          : JS_NewFloat64(ctx, g_session_wall_ms);
    if (!concolic_is(start) && !concolic_is(elapsed)) {
        double e = 0;

        JS_ToFloat64(ctx, &e, elapsed);
        return JS_NewFloat64(ctx, g_session_wall_ms + e);
    }
    sp[0] = start;
    sp[1] = elapsed;
    CHECK(concolic_add_hook(ctx, sp + 2, JS_CONCOLIC_ADD_PLUS),
          "§13.15.3's + declined an unknown operand, so the concolic value semantics are not installed");
    return sp[0];
}

double hr_time_current_time_value(JSContext *ctx)
{
    JSValue now = hr_time_wall_now(ctx);
    JSValue ex = concolic_is(now) ? concolic_example(ctx, now) : JS_DupValue(ctx, now);
    double t = 0;

    DCHECK(JS_IsNumber(ex), "ECMAScript's current time carries no Number example — hr_time_wall_now mints the "
                            "session start with its reading and adds an elapsed time that is a Number or an "
                            "unknown with a Number example");
    JS_ToFloat64(ctx, &t, ex);
    JS_FreeValue(ctx, ex);
    JS_FreeValue(ctx, now);
    return t;
}

double hr_time_session_start(void)
{
    hr_time_wall_reading();
    return g_session_wall_ms;
}

void hr_time_session_start_adopt(double wall_ms)
{
    char v[24];
    const char *why;

    DCHECK(!env_record_answered(ENV_WALL_CLOCK, 0),
           "a resumed residue handed back its session's start time after a flow had already read the current time "
           "against this session's reading — the two reads would disagree about when the session began");
    DCHECK(wall_ms == floor(wall_ms) && wall_ms >= 0, "a recorded session start is not a whole millisecond");
    snprintf(v, sizeof v, "%.0f", wall_ms);
    why = env_record_refusal("wall-clock", 0, v);
    DCHECKF(why == NULL, "a resumed residue's session start was refused by the environment record: %s",
            why ? why : "");
    env_record_adopt("wall-clock", 0, v);
}

JSValue hr_time_current(JSContext *ctx)
{
    /* §4's CURRENT HIGH RESOLUTION TIME, in its own words: "the result of relative high resolution time given
       unsafe shared current time and current global". Both halves are the named operations above, so this
       clause is the composition the standard writes and holds no arithmetic of its own. */
    JSValue now = hr_time_unsafe_shared_current(ctx), r = hr_time_relative(ctx, now);

    JS_FreeValue(ctx, now);
    return r;
}

void hr_time_init(JSContext *ctx)
{
    DCHECK(!g_epoch_known, "hr_time_init ran twice — §4's estimated monotonic time of the Unix epoch is the "
                           "GROUP's, so a second agent starting on the first one's estimate would place its "
                           "clock's zero against a wall-clock reading taken in a process that is gone");
    agent_state_flag("hr_time", &g_epoch_known,
                     "HR-TIME §4's estimated monotonic time of the Unix epoch, and the latch that says the "
                     "first realm's install has stamped it");
    realm_declare_intrinsic(hr_time_install);
}

void hr_time_free(void)
{
    /* §4's estimate is the GROUP's and this group is over. The double goes back with its latch rather than
       being left to be read under a `g_epoch_known` a later agent has re-raised: it names a moment on a
       monotonic clock that no longer runs, and the pair is one fact. */
    g_epoch_known = 0;
    g_epoch_estimate_ms = 0.0;
    g_session_moment_ms = 0.0;
    g_session_wall_ms = 0.0;
    g_wall_known = 0;
}
