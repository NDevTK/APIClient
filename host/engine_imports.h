/* The imports the shipped engine module declares, defined by the host in C. Each entry is either built (a native
   implementation of what emscripten's JS library or an EM_JS site answers in a browser) or unbuilt, whose
   callback is a DFAIL naming the import and what to build, with a trap as its release arm. */
#ifndef APICLIENT_HOST_ENGINE_IMPORTS_H
#define APICLIENT_HOST_ENGINE_IMPORTS_H

#include <wasmtime.h>

/* A function type spelled "<results>(<params>)" over i32, i64, f32, f64, with an empty result list for none:
   "i32(i64,i32)", "(i64)". Both an import's declared type and a host entry's are spelled so, and compared. */
void engine_sig_spell(const wasm_functype_t *ty, char *out, size_t cap);

typedef struct EngineImport {
    const char *module;
    const char *name;
    const char *sig;
    wasmtime_func_callback_t cb;
} EngineImport;

/* The entry for (module, name), or NULL where the host defines none. */
const EngineImport *engine_import_find(const char *module, const char *name);

/* The instance's exported memory, which the import callbacks read and grow. Set once, after instantiation and
   before the first export call (engine_instance.c). */
void engine_imports_bind_memory(const wasmtime_memory_t *memory);

#endif
