/* A flow's write to a module static of engine/host/browser, engine/qjs or lexbor faults at its site (native dev
 * build only). A static is no part of a flow's COW delta, so what one flow writes there every flow reads, and a
 * per-realm fact there answers every realm alike. The native dev link (engine/build.mjs) gathers each component's
 * .data and .bss into page-aligned sections, `__cowguard_<part>_{data,bss}_{start,stop}`, mapped read-only while
 * a step is open (engine.c, flow_step through its end-of-checkpoint hook) with a capture route current (cow.c).
 * engine/host/solver is outside: its statics are the scheduler's session state, shared by design.
 *
 * `APICLIENT_STATIC_GUARD` picks the mode, `abort` (a DFAIL naming the static and its writer, and the mode when
 * the variable is unset), `census` (the write stepped through, one `@COWSTATIC` line per static and writing
 * instruction) or `off` (nothing protected, the link's coverage still asserted), optionally followed by
 * `:browser,qjs,lexbor,record` to arm only those. */
/* Component records allocated by c_alloc_record (solver/c_alloc.h) are guarded beside the statics, as the part
 * `record`: the arena is read-only while a step is open, and cow_capture_host_record (or the record's creation in
 * that step, or static_guard_record_share for a span every world shares) opens a record's pages to the running
 * flow until the step closes.
 * A record quickjs frees by its layout is in the arena when the layout names c_record_allocator (solver/c_alloc.h).
 * An opening makes the record's pages writable, which uncovers its page neighbours; the guard keeps each such page's
 * bytes as the armed window opened it and, when the window ends, refuses a change outside every opened extent.
 * Named residual. Not covered: a write into malloc'd tables reached through a static (a lexbor hash). Next diff
 * builds: those tables allocated from a guarded arena of their own, opened by the same capture. Absence shows as: a
 * sibling arm reading a table entry its own timeline never wrote, in a document whose census names no `part=record`
 * row. */
#ifndef ENGINE_HOST_SOLVER_STATIC_GUARD_H
#define ENGINE_HOST_SOLVER_STATIC_GUARD_H

#include <stddef.h>
#include "check.h"   /* APICLIENT_DEV */

/* Four kinds of browser static a flow may write, declared at the definition and outside the guarded range.
 * STATIC_INSTRUMENT: a process-lifetime census count, read by census rows and by no flow.
 * STATIC_ACTIVATION: a value one C activation sets and clears before it returns, an activation that cannot park;
 * the guard asserts it holds its initial value at every step boundary.
 * STATIC_REGISTRY: a table of live or interned records whose members are immutable and the same in every world,
 * or each record its creating timeline and are read only through a filter on the asking one, or are read only by
 * the session and the collector. The definition states which, and names the two-arm fixture that fails on a leak.
 * STATIC_TOKEN: a monotone counter every reader compares for equality against a value it stored itself, so another
 * flow's advance can only turn a hit into a miss; the definition states why that miss is one the reader has anyway.
 * Anything else a flow writes is per-flow or per-realm state and belongs in a record. */
#if APICLIENT_DEV && !defined(__EMSCRIPTEN__) && defined(__linux__) && defined(__x86_64__)
#define STATIC_INSTRUMENT __attribute__((section("cowguard_instrument")))
#define STATIC_ACTIVATION __attribute__((section("cowguard_activation")))
#define STATIC_REGISTRY __attribute__((section("cowguard_registry")))
#define STATIC_TOKEN __attribute__((section("cowguard_token")))
#else
#define STATIC_INSTRUMENT
#define STATIC_ACTIVATION
#define STATIC_REGISTRY
#define STATIC_TOKEN
#endif

/* The two halves of "a flow's write": whether a capture route is current (cow.c, at every change of it) and
   whether a step is open (engine.c, at each change of its step depth). The statics are read-only while both
   hold; each call is idempotent for an unchanged answer. */
void static_guard_route(int current);
void static_guard_step(int open);

/* Open a component record to the running flow's writes until the step closes: cow_capture_host_record calls it
   before a flow writes the record, and c_alloc_record for a record a step creates. While a step is open the
   record arena (solver/c_alloc.h) is read-only and any other write to a record faults like a static's. */
void static_guard_record_open(const void *p, size_t n);
/* Open the span [p, p + n) of one component record to the running flow's write without capturing it: the record
   arena's STATIC_REGISTRY, for a chunk table every world shares, which only grows and whose chunks a flow reads
   only below a count of its own that cow_capture_host_record captures. The definition of the span states why
   every world reads it alike. An arena span must lie inside one record (asserted). */
void static_guard_record_share(const void *p, size_t n);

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
