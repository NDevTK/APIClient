/* One instance of the shipped engine: the Memory64 WASM build (the production ABI link, qjs.wasm), compiled and
   instantiated by wasmtime's C API inside this host process. The instance is untrusted page code's sandbox: it
   reaches nothing but the imports engine_imports.c defines, and every pointer it hands back is checked against
   its own linear memory before the host reads through it. */
#ifndef APICLIENT_HOST_ENGINE_INSTANCE_H
#define APICLIENT_HOST_ENGINE_INSTANCE_H

#include <stddef.h>
#include <stdint.h>

#include <wasmtime.h>

typedef struct EngineInstance EngineInstance;

/* Compiles the module at `wasm_path`, defines every import it declares from engine_imports.c's table (refusing
   one the table does not name, or one whose type differs), instantiates it and runs its constructors. The
   caller owns the result. */
EngineInstance *engine_instance_new(const char *wasm_path);
void engine_instance_delete(EngineInstance *inst);

/* Calls the export `name`, whose type must be exactly `sig` (engine_imports.h's spelling, e.g. "i32(i64,i32)").
   A trap is the engine instance failing: its message and wasm backtrace are reported and the host process
   aborts, since this member hosts one instance and has nothing left to run. */
void engine_instance_call(EngineInstance *inst, const char *name, const char *sig,
                          const wasmtime_val_t *args, size_t nargs, wasmtime_val_t *results, size_t nresults);

/* `n` bytes and a guard NUL placed in a block of the instance's own malloc; the instance owns the block once
   the host hands it over, else the host frees it with engine_instance_release. Answers the guest address. */
uint64_t engine_instance_place(EngineInstance *inst, const void *bytes, size_t n);
void engine_instance_release(EngineInstance *inst, uint64_t p);

/* A copy, owned by the caller, of the NUL-terminated string at guest address `p`. A string that does not end
   inside the instance's memory is refused (CHECK): the address is the untrusted instance's answer. */
char *engine_instance_string(EngineInstance *inst, uint64_t p);

/* The instance's linear memory at [p, p + n) in the context `cx` (an import's caller context or the store's),
   valid until the instance next runs. Out of bounds is refused (CHECK) for the reason above. */
uint8_t *engine_instance_bytes(wasmtime_context_t *cx, const wasmtime_memory_t *memory, uint64_t p, uint64_t n,
                               const char *what);

#endif
