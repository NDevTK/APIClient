/* WebAssembly JavaScript Interface §5 "compile a WebAssembly module". See module_record.h. */
#include "core/wasm/module_record.h"

#include <stdlib.h>
#include <string.h>

#include "check.h"
#include "core/agent_state.h"
#include "core/wasm/store.h"

static JSClassID g_class;

/* The steps the copy takes: one a chunk. */
static size_t copy_steps(const WasmModuleRecord *r)
{
    return r->n / WASM_COPY_CHUNK + (r->n % WASM_COPY_CHUNK != 0);
}

static WasmModuleCompile *compile_new(const WasmModuleRecord *r)
{
    WasmModuleCompile *c = calloc(1, sizeof *c);

    CHECK(c != NULL, "a WebAssembly module's compile could not be allocated: out of memory");
    c->decoded = WASM_DECODE_MORE;
    c->validated = WASM_VALIDATE_MORE;
    wasm_module_decoder_init(&c->d, r->bytes, r->n);
    return c;
}

static void compile_release(JSRuntime *rt, void *p)
{
    WasmModuleCompile *c = p;

    (void)rt;
    wasm_module_validator_free(&c->v);
    wasm_module_decoder_free(&c->d);
    free(c);
}

/* The compile step after the copy that makes `steps` the frontier: §5's module_decode, then module_validate over
   its module. */
static WasmCompile compile_step(WasmModuleCompile *c, const uint8_t *bytes, size_t steps)
{
    if (c->decoded != WASM_DECODE_DONE) {
        c->decoded = wasm_module_decoder_step(&c->d);
        if (c->decoded == WASM_DECODE_MORE) return WASM_COMPILE_MORE;
        if (c->decoded != WASM_DECODE_DONE) return c->state = WASM_COMPILE_MALFORMED;
        c->decode_steps = steps;
        wasm_module_validator_init(&c->v, wasm_module_decoder_module(&c->d), bytes, wasm_agent_registry());
        return WASM_COMPILE_MORE;
    }
    c->validated = wasm_module_validator_step(&c->v);
    if (c->validated == WASM_VALIDATE_MORE) return WASM_COMPILE_MORE;
    return c->state = c->validated == WASM_VALIDATE_DONE ? WASM_COMPILE_DONE : WASM_COMPILE_INVALID;
}

/* The compile a rebuilt record's bytes and frontier derive, NULL when it answers before the frontier. */
static void *compile_rebuild(const void *rec)
{
    const WasmModuleRecord *r = rec;
    WasmModuleCompile *c = compile_new(r);

    for (size_t i = copy_steps(r); i < r->steps; i++) {
        if (c->state != WASM_COMPILE_MORE) {
            compile_release(NULL, c);
            return NULL;
        }
        compile_step(c, r->bytes, i + 1);
    }
    return c;
}

/* The record's layout: the bytes and the frontier, its compile derived from them. */
static uint32_t bytes_count(const void *rec)
{
    return (uint32_t)((const WasmModuleRecord *)rec)->n;
}
static const JSRecordCache COMPILE_CACHE = { compile_release, compile_rebuild };
static const JSRecordField RECORD_FIELDS[] = {
    { offsetof(WasmModuleRecord, bytes), JS_REC_POD_ARRAY, 1, bytes_count, NULL },
    { offsetof(WasmModuleRecord, c), JS_REC_CACHE, 0, NULL, NULL, NULL, &COMPILE_CACHE },
};
static const JSRecordLayout RECORD_LAYOUT = { sizeof(WasmModuleRecord), NULL, 0, RECORD_FIELDS, 2, NULL, true };

void wasm_module_record_class_init(JSContext *ctx)
{
    JSClassDef def = { .class_name = "WebAssemblyModuleRecord", .record = &RECORD_LAYOUT };

    DCHECK(g_class == 0, "wasm_module_record_class_init ran twice; the class is declared once per agent");
    JS_NewClassID(JS_GetRuntime(ctx), &g_class);
    JS_NewClass(JS_GetRuntime(ctx), g_class, &def);
    agent_state_class("wasm_module", &g_class, "JS API §5.1's [[Module]] and [[Bytes]] record class");
}

void wasm_module_record_class_free(void)
{
    g_class = 0;
}

WasmModuleRecord *wasm_module_record_of(JSValueConst owner)
{
    WasmModuleRecord *r = JS_GetOpaque(owner, g_class);

    DCHECK(r != NULL, "a WebAssembly module record was read from an object that owns none");
    return r;
}

const void *wasm_module_record_part(JSValueConst keep, uint32_t part)
{
    const WasmModuleRecord *r = JS_GetOpaque(keep, g_class);

    if (r == NULL) return NULL;
    switch (part) {
    case WASM_RECORD_MODULE: return wasm_module_decoder_module(&r->c->d);
    case WASM_RECORD_BYTES: return r->bytes;
    case WASM_RECORD_SIDE: return wasm_module_validator_side_table(&r->c->v);
    case WASM_RECORD_TYPES: return &r->c->v.ctx.types;
    default: return NULL;
    }
}

JSValue wasm_module_record_new(JSContext *ctx, size_t n)
{
    WasmModuleRecord *r;
    JSValue owner;

    DCHECK(g_class != 0, "a WebAssembly module record was made before its class was declared");
    /* The layout's count is a uint32 (bytes_count); larger bytes than a host can hold are out of memory. */
    CHECK(n <= UINT32_MAX, "a WebAssembly module's bytes could not be copied: out of memory");
    r = js_mallocz(ctx, sizeof *r);
    CHECK(r != NULL, "a WebAssembly module record could not be allocated: out of memory");
    r->bytes = js_mallocz(ctx, n ? n : 1);
    CHECK(r->bytes != NULL, "a WebAssembly module's bytes could not be copied: out of memory");
    r->n = n;
    r->c = compile_new(r);
    owner = JS_NewObjectProtoClass(ctx, JS_NULL, g_class);
    CHECK(!JS_IsException(owner), "a WebAssembly module record's owner could not be allocated: out of memory");
    JS_SetOpaque(owner, r);
    return owner;
}

bool wasm_module_record_copied(const WasmModuleRecord *r, size_t at)
{
    DCHECKF(at <= r->steps, "a WebAssembly module record's holder stands at step %zu of a compile that has taken "
            "%zu", at, r->steps);
    return at >= copy_steps(r);
}

bool wasm_module_record_decoded(const WasmModuleRecord *r, size_t at)
{
    DCHECKF(at <= r->steps, "a WebAssembly module record's holder stands at step %zu of a compile that has taken "
            "%zu", at, r->steps);
    return r->c->decoded == WASM_DECODE_DONE && at >= r->c->decode_steps;
}

WasmCompile wasm_module_record_step(WasmModuleRecord *r, size_t *at, const uint8_t *src, size_t n)
{
    size_t i = *at;

    /* A holder ahead of the frontier, or at the frontier of an answered compile, would step the decoder or the
       validator past its answer, which neither survives in a release build. */
    CHECK(i < r->steps || (i == r->steps && r->c->state == WASM_COMPILE_MORE),
          "a WebAssembly module record was stepped past its frontier or after its compile answered");
    JS_FlowRetireWork(1);
    *at = i + 1;
    if (i < copy_steps(r)) {
        size_t from = i * WASM_COPY_CHUNK, k = r->n - from < WASM_COPY_CHUNK ? r->n - from : WASM_COPY_CHUNK;

        DCHECKF(src != NULL && n == r->n, "a WebAssembly module's source bytes were %zu while their copy was "
                "taken, then %zu", r->n, n);
        if (i < r->steps) {
            DCHECKF(memcmp(r->bytes + from, src + from, k) == 0, "two holders of one WebAssembly module record "
                    "read different source bytes at %zu; a fork's copy of the machine reads what the machine "
                    "read", from);
            return WASM_COMPILE_MORE;
        }
        memcpy(r->bytes + from, src + from, k);
        r->steps++;
        return WASM_COMPILE_MORE;
    }
    /* A step another holder performed answers what it answered there: the compile's answer at the last one. */
    if (i < r->steps) return i + 1 == r->steps ? r->c->state : WASM_COMPILE_MORE;
    r->steps++;
    return compile_step(r->c, r->bytes, r->steps);
}

void wasm_module_record_message(const WasmModuleRecord *r, char *buf, size_t cap)
{
    DCHECK(r->c->state == WASM_COMPILE_MALFORMED || r->c->state == WASM_COMPILE_INVALID, "a WebAssembly module "
           "record's message was asked of a compile that refused nothing");
    if (r->c->state == WASM_COMPILE_MALFORMED) wasm_module_decoder_message(&r->c->d, r->c->decoded, buf, cap);
    else wasm_module_validator_message(&r->c->v, r->c->validated, buf, cap);
}
