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
 * A fault in the range names the static and its writer. By default it is a DFAIL. With
 * `APICLIENT_STATIC_GUARD=census` in the environment the write is single-stepped through and recorded once per
 * (static, writing instruction) as one `@COWSTATIC` line on stderr, so one run states every gap it reaches. */
#ifndef ENGINE_HOST_SOLVER_STATIC_GUARD_H
#define ENGINE_HOST_SOLVER_STATIC_GUARD_H

/* The two halves of "a flow's write": whether a capture route is current (cow.c, at every change of it) and
   whether a step is open (engine.c, at each change of its step depth). The statics are read-only while both
   hold; each call is idempotent for an unchanged answer. */
void static_guard_route(int current);
void static_guard_step(int open);

/* Whether the running binary carries the guarded sections and the guard is installed. */
int static_guard_armed(void);

/* Write the guard's probe, a static the linker script places in the guarded data: the positive control a fixture
   calls from inside a flow, which must fault (or, under census, print its `@COWSTATIC` line). */
void static_guard_probe_write(void);

#endif
