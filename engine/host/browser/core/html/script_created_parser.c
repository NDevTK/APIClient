/* See script_created_parser.h. */
#include "core/html/script_created_parser.h"

#include "check.h"
#include "core/dom/document.h"
#include "core/dom/node.h"
#include "core/html/document_open.h"
#include "core/html/html_script.h"
#include "core/html/script_blocking_style_sheet.h"
#include "quickjs-step.h"

static int g_stepid = -1;

#define SCRIPT_CREATED_STAGES(X) \
    X(SCP_READ, "HTML §13.2.7 \"The end\"'s execute the pending parsing-blocking scripts (the wait), and HTML " \
                "§8.4.3 step 11 (process the input stream up to the insertion point)") \
    X(SCP_RUN,  "HTML §13.2.7 \"The end\"'s execute the pending parsing-blocking scripts (execute the script " \
                "element the script)")
enum { SCRIPT_CREATED_STAGES(JS_STEP_STAGE_ENUM) };
static const char *const SCRIPT_CREATED_STEPS[] = { SCRIPT_CREATED_STAGES(JS_STEP_STAGE_LABEL) NULL };
#define SCRIPT_CREATED_ALGORITHM "HTML §8.4.3 \"document.write()\"'s parser, continued in its own task"

typedef struct {
    JSStepHdr  hdr;         /* first: the driver writes through it */
    bool       started;
    bool       task_owed;   /* a script the parser waited for has run: it reads on in a task of its own */
    int64_t    old_ip;      /* the insertion point the executing script's end restores */
    ScriptExec exec;
} ScriptCreatedParser;

static void scp_visit(JSContext *ctx, void *st, JSStepVisit *v)
{
    ScriptCreatedParser *s = st;

    if (s->started) html_script_exec_visit(ctx, &s->exec, v);
}

/* Whether the task's parser is still the Document's in this flow: §8.4.1 step 16 replaces it, and an abort (HTML
   §7.5.11 "Aborting a document load") and an end drop its record. */
static bool scp_parser_stands(JSContext *ctx, JSValueConst doc_obj, JSValueConst rec)
{
    JSValue now = document_parser_record(ctx, doc_obj);
    bool same = JS_IsObject(now) && JS_VALUE_GET_PTR(now) == JS_VALUE_GET_PTR(rec);

    JS_FreeValue(ctx, now);
    return same;
}

static int scp_step(JSContext *ctx, void *st, JSValue cb_result, JSValue **out_cb, int *out_argc)
{
    ScriptCreatedParser *s = st;
    JSValueConst doc_obj = step_arg(&s->hdr, 0), rec = step_arg(&s->hdr, 1);
    lxb_dom_document_t *dom = lxb_dom_interface_document(node_of(doc_obj));
    JSContext *realm = document_active_realm_of(node_of(doc_obj));
    int r;

    if (!s->started) {
        s->started = true;
        html_script_exec_init(&s->exec);
    }
    if (s->hdr.stage != SCP_RUN) {
        JS_FreeValue(ctx, cb_result);
        cb_result = JS_UNDEFINED;
    }
    STEP_DISPATCH(SCRIPT_CREATED_STAGES, s->hdr.stage, SCRIPT_CREATED_ALGORITHM, JS_STEP_ABRUPT);

    STEP_ARM(SCP_READ);
    {
        ScriptImmediate imm = SCRIPT_IMMEDIATE_EMPTY;

        if (realm == NULL) return JS_STEP_DONE;
        /* A replaced parser's script is waited for too, and dropped: its fetch runs on (§8.4.1 step 16 cancels
           none), and this task holds its park. */
        if (!html_script_exec_owed(&s->exec)) {
            document_parser_take_pending(ctx, rec, &imm);
            if (html_script_immediate_owed(&imm)) html_script_exec_begin(&s->exec, &imm);
        }
        if (html_script_exec_owed(&s->exec)) {
            r = html_script_exec_wait(realm, &s->exec, &s->hdr);
            if (r) return r;
            if (!scp_parser_stands(ctx, doc_obj, rec)) return JS_STEP_DONE;
            if (html_script_exec_owed(&s->exec)) {
                s->old_ip = document_parser_script_enter(ctx, doc_obj);
                s->hdr.stage = SCP_RUN;
                STEP_JUMP(SCP_RUN);
            }
            return JS_STEP_YIELD;
        }
        if (!scp_parser_stands(ctx, doc_obj, rec)) return JS_STEP_DONE;
        if (s->task_owed) {
            s->task_owed = false;
            return script_blocking_spin_task(ctx, realm, &s->hdr);
        }
        if (script_blocking_parser_held(realm)) return script_blocking_spin(ctx, realm, &s->hdr);
        document_parser_process(ctx, doc_obj, dom, &imm);
        if (html_script_immediate_owed(&imm)) {
            html_script_exec_begin(&s->exec, &imm);
            /* An inline script's source text may not cross a rest (html_script_exec_visit), so it runs in this
               entry. */
            STEP_JUMP(SCP_READ);
        }
        if (script_blocking_parser_held(realm)) return JS_STEP_YIELD;
        /* The tokenizer has reached the insertion point, or the explicit EOF character. */
        document_parser_set_paused(ctx, doc_obj, false);
        if (document_parser_eof_due(ctx, doc_obj)) document_close_input_stream(ctx, doc_obj, dom);
        return JS_STEP_DONE;
    }

    STEP_ARM(SCP_RUN);
    {
        JSContext *dctx = document_realm_of(lxb_dom_interface_node(s->exec.el));

        DCHECK(dctx != NULL, "a script-created parser's script has no realm — its preparation ran in that realm");
        r = html_script_exec_run(dctx, &s->exec, &s->hdr, cb_result, out_cb, out_argc);
        if (r) return r;
        if (html_script_exec_spun(&s->exec)) s->task_owed = true;
        if (scp_parser_stands(ctx, doc_obj, rec)) document_parser_script_leave(ctx, doc_obj, s->old_ip);
        s->hdr.stage = SCP_READ;
        return JS_STEP_YIELD;
    }
}

static JSValue scp_fini(JSContext *ctx, void *st, bool take_result)
{
    ScriptCreatedParser *s = st;

    (void)take_result;
    if (s->started) html_script_exec_release(ctx, &s->exec);
    return JS_UNDEFINED;
}

/* `exec`'s element is a node the flow's DOM delta keeps, as a load's parse task's is
   (core/loader/document_parse_task.c). */
static const JSTrampStepDef scp_def = {
    sizeof(ScriptCreatedParser), scp_step, scp_fini, 0,
    .catches_abrupt = 1,   /* the script's throw is reported (HTML §8.1.4.4 step 8) */
    .visit = scp_visit,
    .algorithm = SCRIPT_CREATED_ALGORITHM,
    .steps = SCRIPT_CREATED_STEPS,
    .plain_rest = 1,
    .host_steps = 1   /* only ever a queued task's callee */
};

void script_created_parser_pause(JSContext *ctx, JSValueConst doc_obj)
{
    JSContext *realm = document_active_realm_of(node_of(doc_obj));
    JSValue argv[2], fn;

    DCHECK(realm != NULL && g_stepid >= 0 && document_parser_nesting(ctx, doc_obj) == 0,
           "a script-created parser was paused in a Document with no realm, or while it executes a script");
    if (document_parser_paused(ctx, doc_obj)) return;
    document_parser_set_paused(ctx, doc_obj, true);
    fn = JS_NewCFunction2(realm, NULL, "parse", 2, JS_CFUNC_step, g_stepid);
    argv[0] = JS_DupValue(ctx, doc_obj);
    argv[1] = document_parser_record(ctx, doc_obj);
    CHECK(!JS_IsException(fn), "OOM queueing a script-created parser's task");
    JS_EnqueueCallTask(realm, fn, 2, (JSValueConst *)argv, TASK_SOURCE_NETWORKING);
    JS_FreeValue(ctx, fn);
    JS_FreeValue(ctx, argv[0]);
    JS_FreeValue(ctx, argv[1]);
}

void script_created_parser_init(JSContext *ctx)
{
    DCHECK(g_stepid < 0, "script_created_parser_init ran twice — the machine is the agent's");
    g_stepid = JS_RegisterStepDef(JS_GetRuntime(ctx), &scp_def);
    CHECK(g_stepid >= 0, "the script-created parser's task could not be registered with this runtime");
}

void script_created_parser_free(void) { g_stepid = -1; }
