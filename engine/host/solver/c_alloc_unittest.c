#include "solver/c_alloc.h"

#include "check.h"
#include "quickjs.h"
#include "test_forced_selftest.h"

/* The release scopes' notes and closes over many scopes before a collection drains them: N scopes, each noting one
   release of an object born above its floor whose count a holder keeps positive. Inside a block watch
   (solver/c_alloc.h), the runtime's two queues (the noted references and the closed scopes) ask the allocator for no
   block over a page however many they hold. */
static void gc_scope_pages_selftest(void)
{
    enum { N = 3000 };
    JSRuntime *rt = JS_NewRuntime();
    JSContext *ctx;
    JSValue holder;
    CAllocBlockWatch outer;
    size_t block;
    bool done = false;

    CHECK(rt != NULL, "the release scopes' witness could not make a runtime");
    JS_SetGCThreshold(rt, (size_t)-1);   /* no collection but the one this test steps */
    ctx = JS_NewContext(rt);
    CHECK(ctx != NULL, "the release scopes' witness could not make a context");
    holder = JS_NewArray(ctx);
    CHECK(JS_IsObject(holder), "the release scopes' witness could not make its holder");
    JS_SetFlowGen(7);
    for (int i = 0; i < N; i++)
        CHECK(JS_SetPropertyUint32(ctx, holder, (uint32_t)i, JS_NewObject(ctx)) >= 0,
              "the release scopes' witness could not hold an object");
    /* Only the queues allocate inside the watch: each read takes a reference the holder outlives. */
    outer = c_alloc_block_watch_open(C_ALLOC_NO_CEILING, "the test's measurement");
    for (int i = 0; i < N; i++) {
        JSValue x = JS_GetPropertyUint32(ctx, holder, (uint32_t)i);

        CHECK(JS_IsObject(x), "the release scopes' witness lost a held object");
        JS_GCReleaseScopeBegin(rt, 3);
        JS_FreeValue(ctx, x);
        JS_GCReleaseScopeEnd(rt);
    }
    block = c_alloc_block_watch_take(outer);
    JS_SetFlowGen(0);
    printf("@GCSCOPEPAGES {\"scopes\":%d,\"block\":%zu,\"measured\":%d}\n", N, block, c_alloc_span_measured());
    CHECK(!c_alloc_span_measured() || block <= 4096,
          "noting and closing release scopes asked the allocator for one block over a page: a queue sized by the "
          "releases since the last collection, which at the RAM floor only new address space can answer");
    JS_GCBegin(rt);
    while (!done) done = JS_GCStep(rt, 64);
    JS_FreeValue(ctx, holder);
    JS_FreeContext(ctx);
    JS_FreeRuntime(rt);
}

TF_SELFTEST(gc_scope_pages_selftest);
