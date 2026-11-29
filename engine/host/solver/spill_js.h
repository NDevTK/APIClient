/* The WASM host's disk tier (solver/engine.h's EngineSpillStore), answered by the realm that instantiated this
 * module: its `Module.spillStore`, three functions over a store of that realm (engine/spill_zone.mjs for the wasm
 * smoke program), or the native host's imports (host/engine/src/imports.rs, spill_store.rs).
 * `write(parts)` answers a promise of the entry's key, a positive integer, or null for a refusal; `read(key, off,
 * len)` a promise of exactly `len` bytes; `drop(key, len)` nothing. A write and a read are EM_ASYNC_JS imports,
 * which the JSPI link wraps in WebAssembly.Suspending, so the stack that asked waits where it asked while the zone
 * stores or reads the bytes, and goes on from the same statement. That needs a promising export beneath it:
 * each one enters `spill_js_suspend_enter` for its duration (they nest: the fixture's main holds `qjs_step`), and a
 * read or write asserts that one has wherever the host states its store suspends (spill_js_suspends); the native
 * host answers both imports in place, so any of its entries may reach the tier. */
#ifndef APICLIENT_SOLVER_SPILL_JS_H
#define APICLIENT_SOLVER_SPILL_JS_H

#include "solver/engine.h"

#if defined(__EMSCRIPTEN__)
/* The store over `Module.spillStore`, which the host realm must state (a CHECK). */
const EngineSpillStore *spill_js_store(void);
/* Entered and left by a promising entry around its body. */
void spill_js_suspend_enter(void);
void spill_js_suspend_leave(void);
#endif

#endif
