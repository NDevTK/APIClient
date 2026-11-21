/* The browser component's module statics are read-only while a flow runs, so a flow's write to one faults at
 * its site (native dev build only).
 *
 * A flow owns only what its COW delta captures: heap slots, DOM nodes and component records reached through
 * cow_capture_host_record. A module static is none of these, so a value one flow writes there is read by every
 * other flow, and a per-realm fact kept there answers every realm with one value. The native dev link
 * (engine/build.mjs's nativeProgram) gathers every engine/host/browser object's .data and .bss into two
 * page-aligned output sections bounded by `__cowguard_{data,bss}_{start,stop}`, and this component maps them
 * read-only exactly while a flow steps (engine.c's step, from flow_step through its end-of-checkpoint hook)
 * with its capture route current (cow.c): the writes the flow's delta captures. The scheduler's own work
 * around a step, and an engine-bookkeeping or compile bracket inside one, are not a flow's writes. A link without the sections (release, WASM, a sanitizer) leaves the guard unarmed and costs nothing.
 *
 * `APICLIENT_STATIC_GUARD` in the environment picks the mode. `abort`: a fault in the range is a DFAIL naming the
 * static and its writer. `census`: the write is single-stepped through and recorded once per (static, writing
 * instruction) as one `@COWSTATIC` line on stderr, so one run states every gap it reaches. Unset: the guard is
 * linked and its coverage asserted, and nothing is protected.
 * Named residual. Not covered: a dev run without the variable traps nothing. Next diff builds: `abort` as the
 * default, once the census over the native fixture set has no rows. Absence shows as: `@COWSTATIC` rows in a
 * census run of a fixture document. */
#ifndef ENGINE_HOST_SOLVER_STATIC_GUARD_H
#define ENGINE_HOST_SOLVER_STATIC_GUARD_H

#include "check.h"   /* APICLIENT_DEV */

/* Two kinds of browser static a flow may write, declared at the definition and outside the guarded range.
 * STATIC_INSTRUMENT: a process-lifetime census count, read by census rows and by no flow.
 * STATIC_ACTIVATION: a value one C activation sets and clears before it returns, an activation that cannot park;
 * the guard asserts it holds its initial value at every step boundary.
 * Anything else a flow writes is per-flow or per-realm state and belongs in a record. */
#if APICLIENT_DEV && !defined(__EMSCRIPTEN__) && defined(__linux__) && defined(__x86_64__)
#define STATIC_INSTRUMENT __attribute__((section("cowguard_instrument")))
#define STATIC_ACTIVATION __attribute__((section("cowguard_activation")))
#else
#define STATIC_INSTRUMENT
#define STATIC_ACTIVATION
#endif

/* The two halves of "a flow's write": whether a capture route is current (cow.c, at every change of it) and
   whether a step is open (engine.c, at each change of its step depth). The statics are read-only while both
   hold; each call is idempotent for an unchanged answer. */
void static_guard_route(int current);
void static_guard_step(int open);

/* Whether the running binary carries the guarded sections and the guard is installed. */
int static_guard_armed(void);

typedef enum { STATIC_GUARD_OFF, STATIC_GUARD_ABORT, STATIC_GUARD_CENSUS } StaticGuardMode;
/* The mode the environment chose, and a change of it outside every step (static_guard_selftest arms its own
   controls); answers the previous mode. */
StaticGuardMode static_guard_mode(void);
StaticGuardMode static_guard_set_mode(StaticGuardMode mode);

/* Write the guard's probe, a static the linker script places in the guarded data: the positive control a fixture
   calls from inside a flow, which must fault (or, under census, print its `@COWSTATIC` line). */
void static_guard_probe_write(void);
/* Set the guard's STATIC_ACTIVATION probe: nonzero across a step boundary must fault the idle assert. */
void static_guard_activation_probe_set(int v);

#endif
