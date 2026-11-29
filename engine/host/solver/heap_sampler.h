/* The sampling heap profiler (dev builds, native x86-64 Linux): live C heap bytes by allocation site, with the
 * part no owner of the owner census claims, so the census's `unnamed` row is named by the code that allocated it.
 *
 * It samples as Chromium's PoissonAllocationSampler does: a Poisson process over allocated bytes with mean
 * APICLIENT_HEAP_SAMPLE bytes (unset or 0: off), so a block of n bytes is sampled with probability
 * 1 - exp(-n / mean) and stands for n / that probability bytes. A sampled block's site is the return addresses
 * of its allocation's frames (the unwinder's, from the call frame information), as offsets from the executable's
 * start, which `addr2line -f -i -e <binary>` reads. The random draw is seeded once, so one schedule samples the
 * same blocks.
 *
 * The owner census marks what it claims: between heap_sampler_mark_begin and _end every c_alloc_block of a
 * sampled block marks it, and a block the census did not mark is in the `unnamed` estimate. An owner the census
 * counts by a gauge rather than block by block (the JS runtime's backing requests) is unmarked too, and its
 * sites read as its allocator's.
 *
 * It decides nothing: no scheduling, ranking or accounting reads it. Its tables are mapped, never malloc'd, so
 * a sample never re-enters the family it observes. */
#ifndef ENGINE_HOST_SOLVER_HEAP_SAMPLER_H
#define ENGINE_HOST_SOLVER_HEAP_SAMPLER_H

#include <stddef.h>
#include <stdio.h>

/* Whether the profiler is sampling (APICLIENT_HEAP_SAMPLE was set in this build). */
int  heap_sampler_on(void);
/* c_alloc.c's three edges: a block of `chunk` bytes was handed out at `p`, the block at `p` was taken back, and
   the owner census measured the block at `p`. */
void heap_sampler_alloc(void *p, size_t chunk);
void heap_sampler_free(void *p);
void heap_sampler_named(const void *p);
/* The owner census's walk, bracketed so its block measurements mark what it claims. */
void heap_sampler_mark_begin(void);
void heap_sampler_mark_end(void);
/* The sites as one JSON object's members (no braces) on `out`: the estimate's totals and the `top` sites with
   the most unnamed bytes, each with its frames, after the last bracketed walk. */
void heap_sampler_print(FILE *out, int top);

#endif
