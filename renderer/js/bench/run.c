/* The C interpreter's half of compare.mjs: runs each script given as one flow, as the engine runs a page's, with no
   scheduler hook installed, and writes the processor time it took. */
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <time.h>
#include "quickjs.h"

static JSValue print(JSContext *ctx, JSValueConst this_val, int argc, JSValueConst *argv)
{
    for (int i = 0; i < argc; i++) {
        const char *text = JS_ToCString(ctx, argv[i]);
        printf(i ? " %s" : "%s", text ? text : "?");
        JS_FreeCString(ctx, text);
    }
    puts("");
    return JS_UNDEFINED;
}

static JSValue random_value(JSContext *ctx) { return JS_NewFloat64(ctx, 0.5); }
static JSValue clock_value(JSContext *ctx) { return JS_NewFloat64(ctx, 0); }

static double processor(void)
{
    struct timespec t;
    clock_gettime(CLOCK_PROCESS_CPUTIME_ID, &t);
    return t.tv_sec * 1e3 + t.tv_nsec / 1e6;
}

int main(int argc, char **argv)
{
    static const JSConcolicHooks hooks = { .random = random_value, .clock = clock_value };
    static char source[1 << 20];

    JS_SetConcolicHooks(&hooks);
    for (int i = 1; i < argc; i++) {
        FILE *f = fopen(argv[i], "rb");
        size_t length = f ? fread(source, 1, sizeof source - 1, f) : 0;
        JSContext *ctx = JS_NewContext(JS_NewRuntime());
        JSValue global = JS_GetGlobalObject(ctx), result = JS_UNDEFINED;

        if (!length)
            return 1;
        fclose(f);
        source[length] = 0;
        JS_SetPropertyStr(ctx, global, "print", JS_NewCFunction(ctx, print, "print", 1));
        double before = processor();
        JSValue *flow = JS_FlowNew(ctx, source, length, argv[i], 0);
        while (JS_FlowResume(ctx, flow, &result))
            ;
        double after = processor();
        if (JS_IsException(result))
            printf("threw %s\n", JS_ToCString(ctx, JS_GetException(ctx)));
        printf("%.1f ms\n", after - before);
    }
    return 0;
}
