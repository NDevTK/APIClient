/* The zone's operations: the notices `clipboard.write {"text":…}` and, for PRIMARY, `selection.write {"text":…}`, and the
   request `clipboard.read`, with {"selection":"primary"} for that one, answered by {"text":…} or null. The zone answers a
   paste of the person's alone, once: a solving world that performs the act again is refused, so one asks
   nothing and its paste enters nothing. */
#include <stdlib.h>

#include "check.h"
#include "quickjs-step.h"
#include "core/clipboard/system_clipboard.h"
#include "core/json_buf.h"
#include "solver/concolic.h"
#include "solver/engine.h"

void system_clipboard_write_text(JSContext *ctx, SystemClipboard which, JSValueConst text)
{
    JsonBuf b = { 0 };
    const char *s;
    size_t n = 0;
    char *record, *op;

    if (engine_session_forks()) return;
    DCHECK(!concolic_is(text), "the person's world holds no unknown, and a copy put one on the clipboard");
    s = JS_ToCStringLen(ctx, &n, text);
    CHECK(s != NULL, "system clipboard: a copied text could not be read");
    json_buf_raw(&b, "{");
    json_buf_key(&b, "text");
    json_buf_str_n(&b, s, n);
    json_buf_raw(&b, "}");
    JS_FreeCString(ctx, s);
    record = json_buf_take(&b);
    {
        const char *const fields[] = { record };

        op = engine_notice_build(which == SYSTEM_CLIPBOARD_PRIMARY ? "selection.write" : "clipboard.write", fields, 1);
    }
    engine_host_notify(ctx, op);
    free(op);
    free(record);
}

int system_clipboard_read_text_run(JSContext *ctx, SystemClipboard which, uint32_t *req, JSValue *text)
{
    int completion = ENGINE_COMPLETION_NORMAL;
    JSValue answer;

    if (engine_session_forks()) {
        *text = JS_NewString(ctx, "");
        CHECK(!JS_IsException(*text), "system clipboard: OOM making an empty text");
        return 0;
    }
    if (*req == 0) {
        *req = engine_host_request(ctx, which == SYSTEM_CLIPBOARD_PRIMARY ? "clipboard.read\t{\"selection\":\"primary\"}"
                                                                          : "clipboard.read");
        return JS_STEP_YIELD;
    }
    if (!engine_host_answered(*req, NULL)) return JS_STEP_YIELD;
    answer = engine_host_take(ctx, *req, &completion);
    *req = 0;
    *text = completion == ENGINE_COMPLETION_NORMAL && JS_IsObject(answer) ? JS_GetPropertyStr(ctx, answer, "text")
                                                                          : JS_NewString(ctx, "");
    CHECK(JS_IsString(*text), "the zone answered clipboard.read with an object that holds no text");
    JS_FreeValue(ctx, answer);
    return 0;
}
