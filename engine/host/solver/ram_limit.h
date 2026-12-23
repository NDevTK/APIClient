/* The memory this instance may hold, as its platform states it now: the limit RAM pressure is a share of
 * (solver/engine.h's engine_set_ram_share), like `navigator.deviceMemory` is a fact the platform states to a page.
 * The wasm build's limit is its maximum linear memory, or less when the host states the platform's room: the heap
 * size the platform would grant now, its size at the last reading plus the room the host measured beside
 * everything the process holds then (a Chrome renderer's RLIMIT_DATA counts every private writable mapping, so
 * its allocator's and its compiler's holdings stand beside the linear memory). A native process is bounded by its
 * soft RLIMIT_DATA over the same private writable mappings (statm's data), by its soft RLIMIT_AS and by
 * every memory cgroup on its path. A cgroup is charged by every process in it, so what this process may hold
 * there is its own resident bytes plus the cgroup's headroom: the limit less the charges the kernel would not
 * reclaim before it kills (everything but the clean file cache, which its reclaim takes from the active list as
 * well as the inactive one). That headroom moves with the other
 * processes' charges, so the native limit is read again at every ask; the binding source is the smaller. Past a
 * cgroup's limit the kernel kills, and it refuses only past the address-space limit, so each native read also
 * lowers the soft RLIMIT_AS to what the cgroup leaves: the RAM floor is then a refusal the engine sees. */
#ifndef APICLIENT_SOLVER_RAM_LIMIT_H
#define APICLIENT_SOLVER_RAM_LIMIT_H

#include <stdint.h>

typedef enum {
    RAM_LIMIT_NONE = 0,
    RAM_LIMIT_WASM_HEAP_MAX,
    RAM_LIMIT_RLIMIT_AS,
    RAM_LIMIT_MEMCG,
    RAM_LIMIT_GROWTH_REFUSED,
    RAM_LIMIT_PLATFORM_ROOM,
    RAM_LIMIT_RLIMIT_DATA
} RamLimitSource;

typedef struct {
    RamLimitSource source;
    uint64_t bytes;     /* the limit; 0 exactly when `source` is RAM_LIMIT_NONE */
    uint64_t nonheap;   /* the part of `bytes` no heap block can use now; below `bytes` (CHECKed) */
    uint64_t ceiling;   /* the address space past which an allocation is refused now, 0 for none: the wasm
                           build's linear memory, or the soft RLIMIT_AS this read armed or found */
} RamLimit;

/* Reads the limit now, and natively under a memory cgroup arms its ceiling (the soft RLIMIT_AS). `heap_footprint`
   is the allocator's address space at this instant (solver/c_alloc.h's c_alloc_footprint): under RLIMIT_AS the
   non-heap part is the mapped size less it, under a cgroup the resident size less it, and in wasm the static data
   and stack below `__heap_base`. */
void ram_limit_read(RamLimit *out, uint64_t heap_footprint);

/* The platform refused to grow this instance's memory by `request` bytes, which the ceiling it states allowed (a
   Chrome renderer's RLIMIT_DATA counts every private writable mapping in the process, so its wasm instances meet
   it below their maximum linear memory). From then on ram_limit_read answers what the platform had granted at the
   last such refusal (the wasm build's linear memory, natively the private writable mappings), or the more it has
   granted since, when that leaves the heap less room than the stated limit, with source RAM_LIMIT_GROWTH_REFUSED.
   A refusal the stated ceiling explains is no reading. Allocates nothing, since it runs at the floor. */
void ram_limit_refused(uint64_t request);

/* Asks the host for room for `request` bytes more, where the platform refused them and this instance has nothing to give back:
   the host takes it from others of its own first, and this thread waits for its answer, which the next ram_limit_read reads.
   Nothing where the host states no such service. Allocates nothing. */
void ram_limit_want(uint64_t request);
/* The service of a native host, called with the bytes and answering once it made what room it can; at most once, before the
   first session. */
void ram_limit_want_host(void (*ask)(uint64_t bytes));

/* The sizes a refusal is read against, now, arming nothing: the address space mapped, the part of it resident,
   the private writable part not yet touched (charged to a memory cgroup only when first written), the least
   cgroup headroom on this process's path (UINT64_MAX with no cgroup limit) and the soft RLIMIT_AS (0 for none).
   In wasm the mapped and resident sizes are the linear memory, nothing is untouched, the headroom is what the
   maximum leaves and the ceiling is that maximum. Allocates nothing, since it is read at the floor. */
typedef struct {
    uint64_t mapped, resident, untouched, room, ceiling;
} RamSizes;
void ram_sizes_read(RamSizes *out);

/* The host's own address-space ceiling from now on, as the soft RLIMIT_AS the process stood under at the first read
   is: every later read arms the ceiling at or below it. `bytes` 0 states none. Returns the host ceiling it replaced
   (0 for none), so a host that lowers it for an act can give it back. The wasm build's ceiling is its linear
   memory, so there it answers 0 and changes nothing. */
uint64_t ram_limit_host_ceiling(uint64_t bytes);

/* The wasm host measures the platform's room from now on (rl_platform_room_js, host/engine/src/imports.rs), which
   it must state (a CHECK); a host that states none leaves the limit at the maximum linear memory. The reading is
   taken again once the heap has grown by a sixteenth of the room last measured, and is never above the maximum.
   Named residual. Not covered: the process's other holdings growing while the heap does not, which moves the
   room between readings. Next diff builds: a reading at the cadence of the host's own calls. Absence shows as:
   `ramLimitSource` `{"growth-refused":1}` on a run whose census read `{"platform-room":1}` before it. */
void ram_limit_platform_room_state(void);

/* The census arm naming `source`, as a one-arm object: `{"memcg":1}`. */
const char *ram_limit_source_json(RamLimitSource source);

#endif
