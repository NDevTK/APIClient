/* The production ABI (engine/host/qjs_abi.h) as the host calls it: each entry the host drives is defined here
   over the bound engine instance's export of the same name, compiled against the header's own prototype, so a
   parameter added to an entry and not here is a compile error, and the export's wasm type is checked against
   this file's spelling of it at every call (engine_instance_call). A pointer parameter is an i64 guest address
   (Memory64); a string argument is placed in the instance's malloc for the call and freed after it unless the
   entry keeps it, which mojom.js's `retained` declarations state per parameter; a returned string is copied out
   and owned by the entry here until its next call, the lifetime the engine's own buffer has. */
#include <stdlib.h>
#include <string.h>

#include "check.h"
#include "engine_abi.h"
#include "qjs_abi.h"

static EngineInstance *g_inst;

void engine_abi_bind(EngineInstance *inst)
{
    CHECK(g_inst == NULL, "a second engine instance was bound in a host that drives one; the instance registry "
                          "that routes the ABI to one of several is not built");
    g_inst = inst;
}

void engine_abi_unbind(void)
{
    CHECK(g_inst != NULL, "the engine instance was unbound twice");
    g_inst = NULL;
}

#define I32(v) ((wasmtime_val_t){ .kind = WASMTIME_I32, .of.i32 = (int32_t)(v) })
#define I64(v) ((wasmtime_val_t){ .kind = WASMTIME_I64, .of.i64 = (int64_t)(v) })

static wasmtime_val_t str_arg(const char *s)
{
    CHECK(s != NULL, "a NULL string was passed to an ABI entry, which takes every string as a C string");
    return I64(engine_instance_place(g_inst, s, strlen(s)));
}

static void release_args(const wasmtime_val_t *args, size_t n)
{
    for (size_t i = 0; i < n; i++)
        if (args[i].kind == WASMTIME_I64) engine_instance_release(g_inst, (uint64_t)args[i].of.i64);
}

/* A returned string: the copy the previous call of the same entry answered is freed here. */
static const char *str_result(char **slot, const wasmtime_val_t *r)
{
    free(*slot);
    *slot = engine_instance_string(g_inst, (uint64_t)r->of.i64);
    return *slot;
}

static void call(const char *name, const char *sig, const wasmtime_val_t *a, size_t n, wasmtime_val_t *r, size_t nr)
{
    CHECKF(g_inst != NULL, "the ABI entry %s was called with no engine instance bound", name);
    engine_instance_call(g_inst, name, sig, a, n, r, nr);
}

int qjs_init(const char *html, unsigned html_len, const char *url, const char *doc_id,
             const char *headers, const char *top_level_url,
             const char *inherited_csp, const char *inherited_csp_report_only,
             const char *inherited_csp_self_origin,
             const char *inherited_coep, const char *inherited_coep_endpoint,
             const char *inherited_coep_report_only,
             const char *inherited_coep_report_only_endpoint,
             const char *inherited_referrer_policy,
             const char *parent_navigable, const char *opener_navigable,
             const char *container_policy,
             const char *ancestor_origins, const char *frame_owner,
             const char *creation_sandbox_flags)
{
    /* The document is retained (mojom.js DOCUMENT: the engine keeps the block for the instance's lifetime);
       every other operand is copied or consumed within the call. */
    wasmtime_val_t doc = I64(engine_instance_place(g_inst, html, html_len)), r;
    wasmtime_val_t a[20] = {
        doc, I32(html_len), str_arg(url), str_arg(doc_id), str_arg(headers), str_arg(top_level_url),
        str_arg(inherited_csp), str_arg(inherited_csp_report_only), str_arg(inherited_csp_self_origin),
        str_arg(inherited_coep), str_arg(inherited_coep_endpoint), str_arg(inherited_coep_report_only),
        str_arg(inherited_coep_report_only_endpoint), str_arg(inherited_referrer_policy),
        str_arg(parent_navigable), str_arg(opener_navigable), str_arg(container_policy),
        str_arg(ancestor_origins), str_arg(frame_owner), str_arg(creation_sandbox_flags),
    };

    call("qjs_init", "i32(i64,i32,i64,i64,i64,i64,i64,i64,i64,i64,i64,i64,i64,i64,i64,i64,i64,i64,i64,i64)",
         a, 20, &r, 1);
    release_args(a + 2, 18);
    return r.of.i32;
}

int qjs_load(void)
{
    wasmtime_val_t r;

    call("qjs_load", "i32()", NULL, 0, &r, 1);
    return r.of.i32;
}

void qjs_set_referenced(int referenced)
{
    wasmtime_val_t a = I32(referenced);

    call("qjs_set_referenced", "(i32)", &a, 1, NULL, 0);
}

int qjs_referenced(void)
{
    wasmtime_val_t r;

    call("qjs_referenced", "i32()", NULL, 0, &r, 1);
    return r.of.i32;
}

void qjs_set_arrival(const char *arrival)
{
    wasmtime_val_t a = str_arg(arrival);

    call("qjs_set_arrival", "(i64)", &a, 1, NULL, 0);
    release_args(&a, 1);
}

void qjs_begin(const char *recipes, const char *writer)
{
    wasmtime_val_t a[2] = { str_arg(recipes), str_arg(writer) };

    call("qjs_begin", "(i64,i64)", a, 2, NULL, 0);
    release_args(a, 2);
}

int qjs_step(void)
{
    wasmtime_val_t r;

    call("qjs_step", "i32()", NULL, 0, &r, 1);
    return r.of.i32;
}

void qjs_request_park(void)
{
    call("qjs_request_park", "()", NULL, 0, NULL, 0);
}

#define STRING_ENTRY(fn)                                  \
    const char *fn(void)                                  \
    {                                                     \
        static char *slot;                                \
        wasmtime_val_t r;                                 \
        call(#fn, "i64()", NULL, 0, &r, 1);               \
        return str_result(&slot, &r);                     \
    }

STRING_ENTRY(qjs_pending)
STRING_ENTRY(qjs_host_requests)
STRING_ENTRY(qjs_host_notices)
STRING_ENTRY(qjs_result)
STRING_ENTRY(qjs_result_next)

void qjs_teardown(void)
{
    call("qjs_teardown", "()", NULL, 0, NULL, 0);
}
