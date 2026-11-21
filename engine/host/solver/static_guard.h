/* The browser component's module statics are read-only while a flow runs, so a flow's write to one faults at
 * its site (native dev build only).
 *
 * A flow owns only what its COW delta captures: heap slots, DOM nodes and component records reached through
 * cow_capture_host_record. A module static is none of these, so a value one flow writes there is read by every
 * other flow, and a per-realm fact kept there answers every realm with one value. The native dev link
 * (engine/build.mjs's nativeProgram) gathers every engine/host/browser object's .data and .bss into two
 * page-aligned output sections bounded by `__cowguard_{data,bss}_{start,stop}`, and this component maps them
 * read-only exactly while a delta is current (cow.c's capture route), which is when a flow's writes are
 * captured. A link without the sections (release, WASM, a sanitizer) leaves the guard unarmed and costs nothing.
 *
 * A fault in the range names the static and its writer. By default it is a DFAIL. With
 * `APICLIENT_STATIC_GUARD=census` in the environment the write is single-stepped through and recorded once per
 * (static, writing instruction) as one `@COWSTATIC` line on stderr, so one run states every gap it reaches. */
#ifndef ENGINE_HOST_SOLVER_STATIC_GUARD_H
#define ENGINE_HOST_SOLVER_STATIC_GUARD_H

/* Map the guarded statics read-only when `flow_running` is nonzero and writable otherwise. Called by cow.c at
   every change of the capture route; idempotent for an unchanged answer. */
void static_guard_route(int flow_running);

/* Whether the running binary carries the guarded sections and the guard is installed. */
int static_guard_armed(void);

/* Write the guard's probe, a static the linker script places in the guarded data: the positive control a fixture
   calls from inside a flow, which must fault (or, under census, print its `@COWSTATIC` line). */
void static_guard_probe_write(void);

#endif
