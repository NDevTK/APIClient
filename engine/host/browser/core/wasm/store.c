/* WebAssembly Core Specification (Release 3.0) §4.2.3 "Store". See store.h. */
#include "core/wasm/store.h"

#include <stdlib.h>
#include <string.h>

#include "check.h"
#include "core/agent_state.h"
#include "core/wasm/instance.h"
#include "core/wasm/linear_memory.h"
#include "core/wasm/module_record.h"
#include "core/wasm/reference_vector.h"
#include "solver/cow.h"
#include "solver/c_alloc.h"   /* the record arena the store and its list chunks are blocks of */
#include "solver/static_guard.h"   /* static_guard_record_share: a list's chunk table is every world's */

static JSClassID g_class;
static WasmTypeRegistry g_registry;

/* Each entry's layout, the JSValues it owns being what the finalizer and gc_mark release and walk. Zeroed storage
   is the integer 0, which owns nothing, so an entry captured before its first write restores as no value. */
static const uint16_t TABLE_VALS[] = { offsetof(WasmTableInstance, refs) };
static const uint16_t ELEM_VALS[] = { offsetof(WasmElemInstance, refs) };
static const uint16_t MEM_VALS[] = { 0 };
/* A record's place in its store, for its cross-session form (solver/cow.h's CowRecordCross): a list's count is
   the list's ordinal, an entry its address plus one. A count, a global (its value's bits and a type index) and a
   data segment (indices and a length) hold no pointer. */
static uint32_t list_place(const WasmList *l, const void *p, size_t size)
{
    for (size_t c = 0; c < l->n_chunks; c++) {
        const uint8_t *b = l->chunks[c];

        if ((const uint8_t *)p >= b && (const uint8_t *)p < b + WASM_LIST_CHUNK * size)
            return (uint32_t)(c * WASM_LIST_CHUNK + (size_t)((const uint8_t *)p - b) / size + 1);
    }
    return 0;
}
static uint32_t count_place(JSValueConst owner, const void *p)
{
    const WasmStore *s = wasm_store_of(owner);
    const WasmList *lists[] = { &s->funcs, &s->globals, &s->tables, &s->mems, &s->elems, &s->datas, &s->instances,
                                &s->types };

    for (size_t k = 0; k < sizeof lists / sizeof *lists; k++)
        if (p == &lists[k]->n) return (uint32_t)(k + 1);
    return 0;
}
static uint32_t global_place(JSValueConst owner, const void *p)
{
    return list_place(&wasm_store_of(owner)->globals, p, sizeof(WasmGlobalInstance));
}
static uint32_t data_place(JSValueConst owner, const void *p)
{
    return list_place(&wasm_store_of(owner)->datas, p, sizeof(WasmDataInstance));
}
static void *list_place_at(const WasmList *l, uint32_t place, size_t size)
{
    size_t k = (size_t)place - 1;

    return place >= 1 && k / WASM_LIST_CHUNK < l->n_chunks ? l->chunks[k / WASM_LIST_CHUNK] + k % WASM_LIST_CHUNK * size
                                                           : NULL;
}
static void *count_at(JSValueConst owner, uint32_t place)
{
    WasmStore *s = wasm_store_of(owner);
    WasmList *lists[] = { &s->funcs, &s->globals, &s->tables, &s->mems, &s->elems, &s->datas, &s->instances,
                          &s->types };

    return place >= 1 && place <= sizeof lists / sizeof *lists ? &lists[place - 1]->n : NULL;
}
static void *global_at(JSValueConst owner, uint32_t place)
{
    return list_place_at(&wasm_store_of(owner)->globals, place, sizeof(WasmGlobalInstance));
}
static void *data_at(JSValueConst owner, uint32_t place)
{
    return list_place_at(&wasm_store_of(owner)->datas, place, sizeof(WasmDataInstance));
}
static const CowRecordCross COUNT_CROSS = { "wasm store count", count_place, .at = count_at };
static const CowRecordCross GLOBAL_CROSS = { "wasm store global", global_place, .at = global_at };
static const CowRecordCross DATA_CROSS = { "wasm store data", data_place, .at = data_at };
static const CowRecord COUNT_REC = { sizeof(size_t), NULL, 0, .host = &COUNT_CROSS };
static const CowRecord FUNC_REC = { sizeof(WasmFuncInstance), NULL, 0 };
static const CowRecord GLOBAL_REC = { sizeof(WasmGlobalInstance), NULL, 0, .host = &GLOBAL_CROSS };
static const CowRecord TABLE_REC = { sizeof(WasmTableInstance), TABLE_VALS, 1 };
static const CowRecord MEM_REC = { sizeof(JSValue), MEM_VALS, 1 };
static const CowRecord INSTANCE_REC = { sizeof(JSValue), MEM_VALS, 1 };
static const CowRecord ELEM_REC = { sizeof(WasmElemInstance), ELEM_VALS, 1 };
static const CowRecord DATA_REC = { sizeof(WasmDataInstance), NULL, 0, .host = &DATA_CROSS };
static const uint16_t TYPES_VALS[] = { offsetof(WasmTypeSpace, keep) };
static const CowRecord TYPES_REC = { sizeof(WasmTypeSpace), TYPES_VALS, 1 };

/* The store's record, by which the runtime frees and marks it and a flow graph writes it by content: its
   context as a realm, its owner, and each list's chunks, every chunk laid out as WASM_LIST_CHUNK entries of its
   list. A type space's identities are named by the module record they are borrowed from. */
_Static_assert(WASM_LIST_CHUNK == 64, "a chunk's layout below states 64 entries");
#define R8(M, k) M((k)) M((k) + 1) M((k) + 2) M((k) + 3) M((k) + 4) M((k) + 5) M((k) + 6) M((k) + 7)
#define R64(M) R8(M, 0) R8(M, 8) R8(M, 16) R8(M, 24) R8(M, 32) R8(M, 40) R8(M, 48) R8(M, 56)
#define TABLE_VAL(k) (uint16_t)((k) * sizeof(WasmTableInstance) + offsetof(WasmTableInstance, refs)),
#define ELEM_VAL(k) (uint16_t)((k) * sizeof(WasmElemInstance) + offsetof(WasmElemInstance, refs)),
#define VALUE_VAL(k) (uint16_t)((k) * sizeof(JSValue)),
#define TYPES_VAL(k) (uint16_t)((k) * sizeof(WasmTypeSpace) + offsetof(WasmTypeSpace, keep)),
#define TYPES_FIELD(k) \
    { (uint16_t)((k) * sizeof(WasmTypeSpace) + offsetof(WasmTypeSpace, types)), JS_REC_BORROWED, 0, NULL, NULL, \
      &TYPES_BORROW },
static uint32_t types_name(const void *rec, const void *field)
{
    const WasmTypeSpace *e = (const void *)((const uint8_t *)field - offsetof(WasmTypeSpace, types));

    (void)rec;
    return e->types == wasm_module_record_part(e->keep, WASM_RECORD_TYPES) ? WASM_RECORD_TYPES : 0;
}
static void *types_resolve(const void *rec, const void *field, uint32_t name)
{
    const WasmTypeSpace *e = (const void *)((const uint8_t *)field - offsetof(WasmTypeSpace, types));

    (void)rec;
    return name == WASM_RECORD_TYPES ? (void *)wasm_module_record_part(e->keep, name) : NULL;
}
static const JSRecordBorrow TYPES_BORROW = { "wasm type space", types_name, types_resolve };
static const uint16_t TABLE_CHUNK_VALS[] = { R64(TABLE_VAL) };
static const uint16_t ELEM_CHUNK_VALS[] = { R64(ELEM_VAL) };
static const uint16_t VALUE_CHUNK_VALS[] = { R64(VALUE_VAL) };
static const uint16_t TYPES_CHUNK_VALS[] = { R64(TYPES_VAL) };
static const JSRecordField TYPES_CHUNK_FIELDS[] = { R64(TYPES_FIELD) };
static const JSRecordLayout FUNC_CHUNK = { WASM_LIST_CHUNK * sizeof(WasmFuncInstance), NULL, 0,
                                           .allocator = &c_record_allocator };
static const JSRecordLayout GLOBAL_CHUNK = { WASM_LIST_CHUNK * sizeof(WasmGlobalInstance), NULL, 0,
                                           .allocator = &c_record_allocator };
static const JSRecordLayout TABLE_CHUNK = { WASM_LIST_CHUNK * sizeof(WasmTableInstance), TABLE_CHUNK_VALS, 64,
                                           .allocator = &c_record_allocator };
static const JSRecordLayout VALUE_CHUNK = { WASM_LIST_CHUNK * sizeof(JSValue), VALUE_CHUNK_VALS, 64,
                                           .allocator = &c_record_allocator };
static const JSRecordLayout ELEM_CHUNK = { WASM_LIST_CHUNK * sizeof(WasmElemInstance), ELEM_CHUNK_VALS, 64,
                                           .allocator = &c_record_allocator };
static const JSRecordLayout DATA_CHUNK = { WASM_LIST_CHUNK * sizeof(WasmDataInstance), NULL, 0,
                                           .allocator = &c_record_allocator };
static const JSRecordLayout TYPES_CHUNK = { WASM_LIST_CHUNK * sizeof(WasmTypeSpace), TYPES_CHUNK_VALS, 64,
                                            TYPES_CHUNK_FIELDS, 64, .allocator = &c_record_allocator };
#define LIST_CAP(l) \
    static uint32_t l##_cap(const void *rec) { return (uint32_t)((const WasmStore *)rec)->l.cap_chunks; }
LIST_CAP(funcs) LIST_CAP(globals) LIST_CAP(tables) LIST_CAP(mems) LIST_CAP(elems) LIST_CAP(datas)
LIST_CAP(instances) LIST_CAP(types)
#define LIST_FIELD(l, chunk) { offsetof(WasmStore, l.chunks), JS_REC_PTR_ARRAY, 0, l##_cap, &chunk },
static const JSRecordField STORE_FIELDS[] = {
    { offsetof(WasmStore, ctx), JS_REC_REALM, 0, NULL, NULL },
    { offsetof(WasmStore, owner), JS_REC_OWNER, 0, NULL, NULL },
    LIST_FIELD(funcs, FUNC_CHUNK) LIST_FIELD(globals, GLOBAL_CHUNK) LIST_FIELD(tables, TABLE_CHUNK)
    LIST_FIELD(mems, VALUE_CHUNK) LIST_FIELD(elems, ELEM_CHUNK) LIST_FIELD(datas, DATA_CHUNK)
    LIST_FIELD(instances, VALUE_CHUNK) LIST_FIELD(types, TYPES_CHUNK)
};
/* A rebuilt store's bytes: each list's chunks are its first `n_chunks` slots, and its entries fit them; every
   address an entry holds names an entry of its list. */
static bool list_valid(const WasmList *l)
{
    if (l->n_chunks > l->cap_chunks || l->n > l->n_chunks * WASM_LIST_CHUNK ||
        (l->cap_chunks != 0) != (l->chunks != NULL))
        return false;
    for (size_t c = 0; c < l->cap_chunks; c++)
        if ((l->chunks[c] != NULL) != (c < l->n_chunks)) return false;
    return true;
}
static bool store_valid(const void *rec)
{
    const WasmStore *s = rec;
    const WasmList *lists[] = { &s->funcs, &s->globals, &s->tables, &s->mems, &s->elems, &s->datas, &s->instances,
                                &s->types };

    if (s->ctx == NULL) return false;
    for (size_t k = 0; k < sizeof lists / sizeof *lists; k++)
        if (!list_valid(lists[k])) return false;
    for (size_t i = 0; i < s->funcs.n; i++) {
        const WasmFuncInstance *f = wasm_store_func(s, i);

        if ((!f->is_host && f->inst >= s->instances.n) || f->types >= s->types.n) return false;
    }
    for (size_t i = 0; i < s->datas.n; i++)
        if (wasm_store_data(s, i)->inst >= s->instances.n) return false;
    return true;
}
static const JSRecordLayout STORE_LAYOUT = { sizeof(WasmStore), NULL, 0, STORE_FIELDS,
                                             (int)(sizeof STORE_FIELDS / sizeof *STORE_FIELDS), .valid = store_valid,
                                             .allocator = &c_record_allocator };

/* Entry `i` of `l`, of `size` bytes, which must exist. */
static void *list_at(const WasmList *l, size_t i, size_t size, const char *what)
{
    DCHECKF(i < l->n, "a WebAssembly store has no %s at address %zu (it has %zu)", what, i, l->n);
    return l->chunks[i / WASM_LIST_CHUNK] + (i % WASM_LIST_CHUNK) * size;
}

/* A new zeroed entry of layout `rec` at the end of `l`, in a new chunk when the last is full. The chunk table (the
   list's fields before its count) is shared by every flow and only grows, and a flow reads it only below its own
   count; the count and the entry are the running flow's, captured before they are written. */
_Static_assert(offsetof(WasmList, chunks) == 0 && offsetof(WasmList, n_chunks) < offsetof(WasmList, n) &&
               offsetof(WasmList, cap_chunks) < offsetof(WasmList, n), "a list's chunk table is its fields before "
               "its count");
static void *list_append(WasmStore *s, WasmList *l, const CowRecord *rec)
{
    size_t size = rec->size;
    void *e;

    DCHECK(l->n <= l->n_chunks * WASM_LIST_CHUNK, "a WebAssembly store list counts more entries than its chunks");
    if (l->n == l->n_chunks * WASM_LIST_CHUNK) {
        static_guard_record_share(l, offsetof(WasmList, n));
        if (l->n_chunks == l->cap_chunks) {
            size_t cap = l->cap_chunks ? l->cap_chunks * 2 : 4;
            uint8_t **grown;

            /* The layout's count is a uint32 (STORE_FIELDS). */
            CHECK(cap <= UINT32_MAX && cap <= SIZE_MAX / sizeof *grown,
                  "a WebAssembly store list could not grow: out of memory");
            grown = realloc(l->chunks, cap * sizeof *grown);
            CHECK(grown != NULL, "a WebAssembly store list could not grow: out of memory");
            memset(grown + l->cap_chunks, 0, (cap - l->cap_chunks) * sizeof *grown);
            l->chunks = grown;
            l->cap_chunks = cap;
        }
        l->chunks[l->n_chunks] = c_alloc_record(WASM_LIST_CHUNK * size);
        l->n_chunks++;
    }
    e = l->chunks[l->n / WASM_LIST_CHUNK] + (l->n % WASM_LIST_CHUNK) * size;
    cow_capture_host_record(s->owner, &l->n, &COUNT_REC);
    cow_capture_host_record(s->owner, e, rec);
    l->n++;
    return e;
}

const WasmFuncInstance *wasm_store_func(const WasmStore *s, size_t a)
{
    return list_at(&s->funcs, a, sizeof(WasmFuncInstance), "function");
}

const WasmGlobalInstance *wasm_store_global(const WasmStore *s, size_t a)
{
    return list_at(&s->globals, a, sizeof(WasmGlobalInstance), "global");
}

const WasmTableInstance *wasm_store_table(const WasmStore *s, size_t a)
{
    return list_at(&s->tables, a, sizeof(WasmTableInstance), "table");
}

JSValueConst wasm_store_mem(const WasmStore *s, size_t a)
{
    return *(JSValue *)list_at(&s->mems, a, sizeof(JSValue), "memory");
}

const WasmElemInstance *wasm_store_elem(const WasmStore *s, size_t a)
{
    return list_at(&s->elems, a, sizeof(WasmElemInstance), "element segment");
}

const WasmDataInstance *wasm_store_data(const WasmStore *s, size_t a)
{
    return list_at(&s->datas, a, sizeof(WasmDataInstance), "data segment");
}

WasmInstance *wasm_store_instance(const WasmStore *s, size_t a)
{
    return wasm_instance_of(*(JSValue *)list_at(&s->instances, a, sizeof(JSValue), "module instance"));
}

const WasmTypes *wasm_store_types(const WasmStore *s, size_t a)
{
    return ((const WasmTypeSpace *)list_at(&s->types, a, sizeof(WasmTypeSpace), "type space"))->types;
}

void wasm_global_set(WasmStore *s, size_t a, WasmValue v)
{
    WasmGlobalInstance *g = list_at(&s->globals, a, sizeof *g, "global");

    cow_capture_host_record(s->owner, g, &GLOBAL_REC);
    g->value = v;
}

void wasm_data_drop(WasmStore *s, size_t a)
{
    WasmDataInstance *d = list_at(&s->datas, a, sizeof *d, "data segment");

    cow_capture_host_record(s->owner, d, &DATA_REC);
    d->n = 0;
}

size_t wasm_store_add_func(WasmStore *s, WasmFuncInstance f)
{
    *(WasmFuncInstance *)list_append(s, &s->funcs, &FUNC_REC) = f;
    return s->funcs.n - 1;
}

size_t wasm_store_add_global(WasmStore *s, WasmGlobalInstance g)
{
    *(WasmGlobalInstance *)list_append(s, &s->globals, &GLOBAL_REC) = g;
    return s->globals.n - 1;
}

/* §4.7.1's alloctable: `min` null references (calloc's zeros); an initializer's other value is instance.c's to
   fill. The count is the page's input, so storage a size_t cannot count answers SIZE_MAX (JS API §5's
   RangeError), never a CHECK. */
size_t wasm_store_add_table(WasmStore *s, const WasmLimits *type, WasmStoreValType elem)
{
    JSValue refs = wasm_refs_new(s->ctx, type->min);
    WasmTableInstance *t;

    if (JS_IsNull(refs)) return SIZE_MAX;
    t = list_append(s, &s->tables, &TABLE_REC);
    t->type = *type;
    t->elem = elem;
    cow_record_set(s->ctx, s->owner, t, &TABLE_REC, &t->refs, refs);
    return s->tables.n - 1;
}

/* §4.7.1's allocmem; storage the page's type asks for that cannot be had answers SIZE_MAX. */
size_t wasm_store_add_mem(WasmStore *s, const WasmLimits *type)
{
    JSValue mem = wasm_memory_new(s->ctx, type);
    JSValue *slot;

    if (JS_IsNull(mem)) return SIZE_MAX;
    slot = list_append(s, &s->mems, &MEM_REC);
    cow_record_set(s->ctx, s->owner, slot, &MEM_REC, slot, mem);
    return s->mems.n - 1;
}

size_t wasm_store_add_elem(WasmStore *s, uint64_t n)
{
    JSValue refs = wasm_refs_new(s->ctx, n);
    WasmElemInstance *e;

    if (JS_IsNull(refs)) return SIZE_MAX;
    e = list_append(s, &s->elems, &ELEM_REC);
    cow_record_set(s->ctx, s->owner, e, &ELEM_REC, &e->refs, refs);
    return s->elems.n - 1;
}

size_t wasm_store_add_data(WasmStore *s, WasmDataInstance d)
{
    DCHECK(d.inst < s->instances.n, "a WebAssembly data instance names no module instance");
    *(WasmDataInstance *)list_append(s, &s->datas, &DATA_REC) = d;
    return s->datas.n - 1;
}

size_t wasm_store_add_instance(WasmStore *s, JSValueConst owner)
{
    JSValue *slot;

    DCHECK(wasm_instance_store(wasm_instance_of(owner)) == s, "a WebAssembly module instance was added to a store "
           "not its own");
    slot = list_append(s, &s->instances, &INSTANCE_REC);
    cow_record_set(s->ctx, s->owner, slot, &INSTANCE_REC, slot, JS_DupValue(s->ctx, owner));
    return s->instances.n - 1;
}

size_t wasm_store_add_types(WasmStore *s, const WasmTypes *types, JSValueConst keep)
{
    WasmTypeSpace *e;

    DCHECK(types != NULL && types->registry == &g_registry, "a WebAssembly type space was added to a store and is "
           "not interned in the agent's type registry");
    DCHECK(JS_IsUndefined(keep) || wasm_module_record_part(keep, WASM_RECORD_TYPES) == types, "a WebAssembly type "
           "space was added with a keeper that does not hold it");
    e = list_append(s, &s->types, &TYPES_REC);
    e->types = types;
    cow_record_set(s->ctx, s->owner, e, &TYPES_REC, &e->keep, JS_DupValue(s->ctx, keep));
    return s->types.n - 1;
}

WasmTypeRegistry *wasm_agent_registry(void)
{
    DCHECK(g_class != 0, "the agent's WebAssembly type registry was asked for outside the store class's life");
    return &g_registry;
}

WasmStore *wasm_store_new(JSContext *ctx)
{
    WasmStore *s;

    DCHECK(ctx != NULL && g_class != 0, "a WebAssembly store was made before wasm_store_class_init declared its "
           "class");
    s = c_alloc_record(sizeof *s);
    s->ctx = ctx;
    s->owner = JS_NewObjectProtoClass(ctx, JS_NULL, g_class);
    CHECK(!JS_IsException(s->owner), "a WebAssembly store's owner object could not be allocated: out of memory");
    JS_SetOpaque(s->owner, s);
    return s;
}

WasmStore *wasm_store_of(JSValueConst owner)
{
    return JS_GetOpaque(owner, g_class);
}

void wasm_store_release(WasmStore *s)
{
    DCHECK(s != NULL, "a WebAssembly store was released with no store");
    JS_FreeValue(s->ctx, s->owner);
}

void wasm_store_class_init(JSContext *ctx)
{
    JSClassDef def = { .class_name = "WebAssemblyStore", .record = &STORE_LAYOUT };

    DCHECK(g_class == 0, "wasm_store_class_init ran twice; the store's class is declared once per agent");
    JS_NewClassID(JS_GetRuntime(ctx), &g_class);
    JS_NewClass(JS_GetRuntime(ctx), g_class, &def);
    agent_state_class("wasm_store", &g_class, "§4.2.3's store class");
    cow_record_cross_declare(&COUNT_REC);
    cow_record_cross_declare(&GLOBAL_REC);
    cow_record_cross_declare(&DATA_REC);
    wasm_type_registry_init(&g_registry);
    agent_state_zeroed("wasm_store", g_registry, "§3.2.11's agent type registry");
}

void wasm_store_class_free(void)
{
    wasm_type_registry_free(&g_registry);
    g_class = 0;
}
