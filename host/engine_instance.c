#include "engine_instance.h"

#include <errno.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#include "check.h"
#include "engine_imports.h"

struct EngineInstance {
    wasm_engine_t *engine;
    wasmtime_store_t *store;
    wasmtime_module_t *module;
    wasmtime_linker_t *linker;
    wasmtime_instance_t instance;
    wasmtime_memory_t memory;
};

static void report_error(const char *what, wasmtime_error_t *error, wasm_trap_t *trap)
{
    wasm_byte_vec_t msg;

    if (error != NULL) {
        wasmtime_error_message(error, &msg);
        wasmtime_error_delete(error);
    } else {
        wasm_trap_message(trap, &msg);
        wasm_trap_delete(trap);
    }
    fprintf(stderr, "[host] %s: %.*s\n", what, (int)msg.size, msg.data);
    fflush(stderr);
    wasm_byte_vec_delete(&msg);
}

static uint8_t *read_file(const char *path, size_t *n)
{
    FILE *f = fopen(path, "rb");
    uint8_t *b;
    long len;

    CHECKF(f != NULL, "the engine module %s could not be opened: %s", path, strerror(errno));
    CHECK(fseek(f, 0, SEEK_END) == 0 && (len = ftell(f)) > 0 && fseek(f, 0, SEEK_SET) == 0,
          "the engine module's length could not be read");
    b = malloc((size_t)len);
    CHECK(b != NULL, "OOM reading the engine module");
    CHECKF(fread(b, 1, (size_t)len, f) == (size_t)len, "the engine module %s was read short", path);
    fclose(f);
    *n = (size_t)len;
    return b;
}

/* Defines every import the module declares. An import with no host entry, or whose declared type differs from
   the entry's, refuses the instance: the module and the host disagree about the ABI. */
static void define_imports(EngineInstance *inst)
{
    wasm_importtype_vec_t imports;
    char sig[256];

    wasmtime_module_imports(inst->module, &imports);
    for (size_t i = 0; i < imports.size; i++) {
        const wasm_name_t *mod = wasm_importtype_module(imports.data[i]);
        const wasm_name_t *name = wasm_importtype_name(imports.data[i]);
        const wasm_externtype_t *ext = wasm_importtype_type(imports.data[i]);
        char m[64], n[128];
        const EngineImport *e;
        const wasm_functype_t *fty;
        wasmtime_error_t *error;

        CHECK(mod->size < sizeof m && name->size < sizeof n, "an engine import's name does not fit this host");
        memcpy(m, mod->data, mod->size);
        m[mod->size] = 0;
        memcpy(n, name->data, name->size);
        n[name->size] = 0;
        CHECKF(wasm_externtype_kind(ext) == WASM_EXTERN_FUNC,
               "the engine module imports %s.%s as an extern of kind %d; this host defines function imports only",
               m, n, (int)wasm_externtype_kind(ext));
        fty = wasm_externtype_as_functype_const(ext);
        engine_sig_spell(fty, sig, sizeof sig);
        e = engine_import_find(m, n);
        CHECKF(e != NULL, "the engine module imports %s.%s %s, which this host has no entry for; add it to "
                          "engine_imports.c, built or as an unbuilt DFAIL", m, n, sig);
        CHECKF(!strcmp(e->sig, sig), "the engine module imports %s.%s as %s and this host's entry is %s", m, n,
               sig, e->sig);
        error = wasmtime_linker_define_func(inst->linker, m, strlen(m), n, strlen(n), fty, e->cb, inst, NULL);
        if (error != NULL) {
            report_error("an import could not be defined", error, NULL);
            CHECK_FAIL("the linker refused an import whose type was read off the module itself");
        }
    }
    wasm_importtype_vec_delete(&imports);
}

EngineInstance *engine_instance_new(const char *wasm_path)
{
    EngineInstance *inst = calloc(1, sizeof *inst);
    wasm_config_t *config = wasm_config_new();
    wasmtime_error_t *error;
    wasm_trap_t *trap = NULL;
    wasmtime_extern_t memory;
    wasmtime_context_t *cx;
    uint8_t *bytes;
    size_t n;

    CHECK(inst != NULL && config != NULL, "OOM creating an engine instance");
    /* The link's target (engine/build.mjs's WASM_TARGET and WASM_SJLJ): Memory64 and the exception-handling
       proposal, which wasmtime gates on its gc feature. */
    wasmtime_config_wasm_memory64_set(config, true);
    wasmtime_config_wasm_exceptions_set(config, true);
    /* Cranelift without its optimizer and with its single-pass register allocator: the engine's interpreter
       loop is one function of about 1.9 MB of wasm code (JS_CallInternal), and the default pipeline's memory on
       it grows past what a host shares with page instances. Winch is not an option, since it compiles no GC
       types and the setjmp lowering (fg_write) holds an exnref. */
    wasmtime_config_cranelift_opt_level_set(config, WASMTIME_OPT_LEVEL_NONE);
    wasmtime_config_cranelift_flag_set(config, "regalloc_algorithm", "single_pass");
    inst->engine = wasm_engine_new_with_config(config);
    CHECK(inst->engine != NULL, "wasmtime refused its configuration");
    inst->store = wasmtime_store_new(inst->engine, inst, NULL);
    cx = wasmtime_store_context(inst->store);
    bytes = read_file(wasm_path, &n);
    error = wasmtime_module_new(inst->engine, bytes, n, &inst->module);
    free(bytes);
    if (error != NULL) {
        report_error("the engine module did not compile", error, NULL);
        CHECK_FAIL("the shipped engine module did not compile under this host's runtime configuration");
    }
    inst->linker = wasmtime_linker_new(inst->engine);
    define_imports(inst);
    error = wasmtime_linker_instantiate(inst->linker, cx, inst->module, &inst->instance, &trap);
    if (error != NULL || trap != NULL) {
        report_error("the engine module did not instantiate", error, trap);
        CHECK_FAIL("the engine module did not instantiate over imports whose types matched");
    }
    CHECK(wasmtime_instance_export_get(cx, &inst->instance, "memory", 6, &memory) &&
          memory.kind == WASMTIME_EXTERN_MEMORY,
          "the engine module exports no memory named `memory`, which every emscripten link does");
    inst->memory = memory.of.memory;
    engine_imports_bind_memory(&inst->memory);
    /* emscripten's initRuntime: the static constructors, before any export (INVOKE_RUN=0 runs no main). */
    engine_instance_call(inst, "__wasm_call_ctors", "()", NULL, 0, NULL, 0);
    return inst;
}

void engine_instance_delete(EngineInstance *inst)
{
    wasmtime_linker_delete(inst->linker);
    wasmtime_module_delete(inst->module);
    wasmtime_store_delete(inst->store);
    wasm_engine_delete(inst->engine);
    free(inst);
}

void engine_instance_call(EngineInstance *inst, const char *name, const char *sig,
                          const wasmtime_val_t *args, size_t nargs, wasmtime_val_t *results, size_t nresults)
{
    wasmtime_context_t *cx = wasmtime_store_context(inst->store);
    wasmtime_extern_t f;
    wasm_functype_t *ty;
    wasmtime_error_t *error;
    wasm_trap_t *trap = NULL;
    char have[256];

    CHECKF(wasmtime_instance_export_get(cx, &inst->instance, name, strlen(name), &f) &&
           f.kind == WASMTIME_EXTERN_FUNC, "the engine module exports no function `%s`", name);
    ty = wasmtime_func_type(cx, &f.of.func);
    engine_sig_spell(ty, have, sizeof have);
    wasm_functype_delete(ty);
    CHECKF(!strcmp(have, sig), "the engine export `%s` is %s and this host calls it as %s — qjs_abi.h's prototype "
                               "and the link disagree", name, have, sig);
    error = wasmtime_func_call(cx, &f.of.func, args, nargs, results, nresults, &trap);
    if (error != NULL || trap != NULL) {
        char what[160];

        snprintf(what, sizeof what, "the engine instance failed inside `%s`", name);
        report_error(what, error, trap);
        abort();
    }
}

uint8_t *engine_instance_bytes(wasmtime_context_t *cx, const wasmtime_memory_t *memory, uint64_t p, uint64_t n,
                               const char *what)
{
    size_t size = wasmtime_memory_data_size(cx, memory);

    CHECKF(p <= size && n <= size - p, "the engine instance named %s at [%llu, +%llu), outside its %zu-byte "
                                       "memory", what, (unsigned long long)p, (unsigned long long)n, size);
    return wasmtime_memory_data(cx, memory) + p;
}

uint64_t engine_instance_place(EngineInstance *inst, const void *bytes, size_t n)
{
    wasmtime_val_t arg = { .kind = WASMTIME_I64, .of.i64 = (int64_t)(n + 1) }, res;
    uint8_t *at;

    engine_instance_call(inst, "malloc", "i64(i64)", &arg, 1, &res, 1);
    CHECK(res.of.i64 != 0, "the engine instance's malloc refused a block for a host argument");
    at = engine_instance_bytes(wasmtime_store_context(inst->store), &inst->memory, (uint64_t)res.of.i64, n + 1,
                               "the block its malloc answered");
    memcpy(at, bytes, n);
    at[n] = 0;
    return (uint64_t)res.of.i64;
}

void engine_instance_release(EngineInstance *inst, uint64_t p)
{
    wasmtime_val_t arg = { .kind = WASMTIME_I64, .of.i64 = (int64_t)p };

    engine_instance_call(inst, "free", "(i64)", &arg, 1, NULL, 0);
}

char *engine_instance_string(EngineInstance *inst, uint64_t p)
{
    wasmtime_context_t *cx = wasmtime_store_context(inst->store);
    size_t size = wasmtime_memory_data_size(cx, &inst->memory);
    const uint8_t *base = wasmtime_memory_data(cx, &inst->memory), *end;
    char *s;

    CHECKF(p != 0 && p < size, "the engine instance answered the string address %llu, outside its %zu-byte memory",
           (unsigned long long)p, size);
    end = memchr(base + p, 0, size - p);
    CHECKF(end != NULL, "the engine instance answered a string at %llu that does not end inside its memory",
           (unsigned long long)p);
    s = strndup((const char *)base + p, (size_t)(end - (base + p)));
    CHECK(s != NULL, "OOM copying a string the engine instance answered");
    return s;
}
