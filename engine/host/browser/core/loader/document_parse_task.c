/* See document_parse_task.h. */
#include "core/loader/document_parse_task.h"

#include <stdlib.h>

#include "check.h"
#include "core/dom/document.h"
#include "core/html/document_open.h"   /* the Document's parser record, shared with document.write */
#include "core/html/html_parse.h"
#include "core/html/script_blocking_style_sheet.h"
#include "core/loader/document_load_timing.h"
#include "solver/engine.h"   /* the reply clock a parse opens at, and the span its speculative parser's markup is read in */
#include "solver/flow.h"

void document_parse_task_open(JSContext *ctx, DocumentParseTask *t, lxb_html_document_t *dom, DocumentLoad *load)
{
    JSContext *realm;

    DCHECK(t != NULL && dom != NULL && load != NULL, "a parse task was opened with no Document or no load");
    realm = document_realm_of(lxb_dom_interface_node(dom));
    t->load = load;
    t->dom = dom;
    t->psnap = JS_UNDEFINED;
    t->pepoch = 0;
    t->kept = JS_UNDEFINED;
    t->opened_at = engine_reply_clock(flow_running());
    html_script_exec_init(&t->exec);
    t->running = t->task_owed = false;
    t->style = (StyleBlockUpdate)STYLE_BLOCK_UPDATE_NONE;
    document_load_arm_open(ctx, load, &t->psnap, &t->pepoch);
    document_load_parser_stand(realm, true);
    /* HTML §7.5.2 "Loading HTML documents": "create an HTML parser ... and associate it with document". An XML
       parser is not one, so §3.1.5 step 3 records no moment for an XML document. */
    if (document_load_is_html(load)) document_load_timing_parser_associated(realm);
}

/* HTML §13.2.6.4.8's insertion point "just before the next input character" and the nesting level raised, for
   the script the fill paused at: the load's record becomes the Document's, which that script's writes share. The
   XML arm's record is its load, and §8.4.3 throws for an XML document, so it publishes nothing. */
static void document_parse_task_publish(JSContext *ctx, DocumentParseTask *t)
{
    JSContext *realm = document_realm_of(lxb_dom_interface_node(t->dom));

    DCHECK(realm != NULL, "a parse task paused at a script of a Document with no realm");
    (void)ctx;
    if (!document_load_is_html(t->load)) return;
    document_parser_load_publish(realm, document_object(realm), &t->psnap, &t->pepoch, &t->kept);
}

DocumentParseFill document_parse_task_fill(JSContext *ctx, DocumentParseTask *t, JSStepHdr *hdr)
{
    JSContext *realm;
    lxb_status_t st;

    DCHECK(t != NULL && t->load != NULL && t->dom != NULL,
           "a parse task was filled with no load — §13.2.7 ends it, and nothing fills it after");
    DCHECK(!html_script_exec_owed(&t->exec),
           "a parse task was filled while the script it paused at is still owed — §13.2.6.4.8 runs that script "
           "with the insertion point before the next input character, so no byte is tokenized until it returns");
    realm = document_realm_of(lxb_dom_interface_node(t->dom));
    /* HTML §4.2.6's update a style block for the `style` the last fill popped, a rest unit of its sheet's build
       per item; the tokenizer reads on once the sheet is the element's. */
    if (t->style.owed) {
        if (!html_style_element_update_step(&t->style)) html_style_element_update_finish(&t->style);
        return DOCUMENT_PARSE_FILLED;
    }
    /* HTML §7.5.11 "Aborting a document load" step 4.2 aborted this parser since its last fill: abort a
       parser's steps 3 and 8 are this arm's, over its own record. The flag can name no other parser, since a
       load parses a Document §7.5.1 has just created.
       Named residual. Not covered: steps 3 and 8 run here, after step 9's readystatechange, where the standard
       runs them before it. Next diff builds: the load's per-arm parser record on the Document, shared with
       §8.4.3's writes, so §7.5.11 performs them in place. Absence shows as: a pop-time step (an `svg` element's
       load event) firing after the aborted Document's readiness became "complete". */
    if (document_active_parser_was_aborted(realm)) {
        DCHECK(!document_load_parser_standing(realm), "an aborted load parser still stands");
        document_load_abort_arm(ctx, t->load, &t->psnap, &t->pepoch);
        JS_FreeValue(ctx, t->kept);   /* the aborted parser's input stream goes with it */
        t->kept = JS_UNDEFINED;
        t->load = NULL;
        return DOCUMENT_PARSE_ABORTED;
    }
    if (t->task_owed) {
        t->task_owed = false;
        script_blocking_spin_task(ctx, realm, hdr);
        return DOCUMENT_PARSE_SPIN;
    }
    if (script_blocking_parser_held(realm)) {
        script_blocking_spin(ctx, realm, hdr);
        return DOCUMENT_PARSE_SPIN;
    }
    if (!document_load_ended(t->load) || !JS_IsUndefined(t->kept)) {
        ScriptImmediate imm = SCRIPT_IMMEDIATE_EMPTY;

        /* "Perform a microtask checkpoint", then prepare: HTML §13.2.6.4.8's step 1 for a "script" end tag, whose
           condition (the execution context stack is empty) step_checkpoint_run asks, and HTML §14.2's end-tag step. It
           runs what the parse's own inserts queued since the last checkpoint (a MutationObserver's notify), and
           the fill re-entered after it takes the step that prepares. */
        if (document_load_at_script_end(t->load) && step_checkpoint_run(ctx, hdr) != 0)
            return DOCUMENT_PARSE_CHECKPOINT;
        if (!JS_IsUndefined(t->kept)) {
            /* The written characters come first: they stand before the response's next byte in the stream. */
            size_t n = 0, used;
            const lxb_char_t *p = JS_GetArrayBuffer(ctx, &n, t->kept);
            JSValue rest;

            DCHECK(p != NULL && n > 0, "a parse task keeps written input that holds no bytes");
            used = document_load_step_input_to_script(ctx, t->load, &t->psnap, &t->pepoch, p, n, &imm);
            rest = used == n ? JS_UNDEFINED : JS_NewArrayBufferCopy(ctx, p + used, n - used);
            CHECK(!JS_IsException(rest), "OOM keeping a document.write's untokenized input");
            JS_FreeValue(ctx, t->kept);
            t->kept = rest;
        } else {
            /* HTML §13.2.8's speculative parser has the whole response from the open on, and reads HTML only. */
            engine_speculative_begin(document_load_is_html(t->load) ? t->opened_at : ENGINE_NOT_SPECULATED);
            document_load_step_to_script(ctx, t->load, &t->psnap, &t->pepoch, &imm);
            engine_speculative_end();
        }
        {
            lxb_dom_node_t *popped = document_load_take_popped_style(t->load);

            DCHECK(popped == NULL || !html_script_immediate_owed(&imm),
                   "one fill stopped both after a `style` pop and after a script's preparation");
            if (popped != NULL && html_style_element_update_begin(lxb_dom_interface_element(popped), &t->style))
                return DOCUMENT_PARSE_FILLED;
        }
        if (html_script_immediate_owed(&imm)) {
            html_script_exec_begin(&t->exec, &imm);
            return DOCUMENT_PARSE_PAUSED;
        }
        if (!document_load_ended(t->load) || !JS_IsUndefined(t->kept) || script_blocking_parser_held(realm))
            return DOCUMENT_PARSE_FILLED;
    }
    /* §13.2.7 "The end"'s EOF, in the item that filled the last byte, then HTML §13.2.6's steps for the elements
       the parse inserted that tree construction does not run at insertion (core/dom/document.h). The scripts the
       parse prepared that wait for it are rows of this flow's sequence behind this task. */
    DCHECK(JS_IsUndefined(t->kept), "a parse reached §13.2.7 with written input still ahead of the tokenizer");
    st = document_load_finish_arm(ctx, t->load, &t->psnap, &t->pepoch);
    t->load = NULL;
    CHECK(st == LXB_STATUS_OK, "a Document's §7.5 load did not parse");
    document_load_parser_stand(realm, false);   /* the parser has stopped */
    document_parsed(realm, t->dom);
    return DOCUMENT_PARSE_ENDED;
}

int document_parse_task_run(DocumentParseTask *t, JSStepHdr *hdr, JSValue in, JSValue **out_cb, int *out_argc)
{
    JSContext *dctx, *realm;
    int r;

    DCHECK(t != NULL && t->load != NULL && html_script_exec_owed(&t->exec),
           "a parse task ran a script with no load or no script owed — only a paused fill begins one");
    realm = document_realm_of(lxb_dom_interface_node(t->dom));
    for (;;) {
        ScriptImmediate pending = SCRIPT_IMMEDIATE_EMPTY;

        dctx = document_realm_of(lxb_dom_interface_node(t->exec.el));
        DCHECK(dctx != NULL, "the script a parse paused at has no realm — the fill prepared it in that realm");
        if (!t->running) {
            /* The insertion point is undefined during the wait, so the record is published after it. */
            r = html_script_exec_wait(realm, &t->exec, hdr);
            if (r) return r;
            if (!html_script_exec_owed(&t->exec)) return 0;   /* dropped with its parser, or moved to another Document */
            document_parse_task_publish(realm, t);
            t->running = true;
        }
        r = html_script_exec_run(dctx, &t->exec, hdr, in, out_cb, out_argc);
        if (r) return r;
        in = JS_UNDEFINED;
        t->running = false;
        if (html_script_exec_spun(&t->exec)) t->task_owed = true;
        /* The script's end: the nesting level back to 0 and the insertion point undefined, then HTML §13.2.6.4.8's
           "At this stage, if the parser's Document's pending parsing-blocking script is not null", which at
           nesting level 0 executes it ("execute the pending parsing-blocking scripts"), the loop repeating while a
           script it executes leaves another. An aborted parser's is set to null instead (HTML §13.2.7's abort a
           parser), and the next fill aborts the arm. */
        if (!document_load_is_html(t->load)) return 0;
        document_parser_load_take(realm, document_object(realm), &t->psnap, &t->pepoch, &t->kept, &pending);
        if (!html_script_immediate_owed(&pending)) return 0;
        if (document_active_parser_was_aborted(realm)) {
            html_script_immediate_free(&pending);
            return 0;
        }
        html_script_exec_begin(&t->exec, &pending);
    }
}

void document_parse_task_visit(JSContext *ctx, DocumentParseTask *t, JSStepVisit *v)
{
    if (!t->load) return;
    v->tree(ctx, (void **)&t->load, NULL, 0, &document_load_step_ops);
    v->val(ctx, &t->psnap);
    v->val(ctx, &t->kept);
    html_script_exec_visit(ctx, &t->exec, v);
    html_style_element_update_visit(ctx, &t->style, v);
}

void document_parse_task_fini(JSContext *ctx, DocumentParseTask *t)
{
    if (t->load) html_script_exec_release(ctx, &t->exec);
}

/* Each document's open, taken on the baseline with no flow switched in: the arm every timeline starts from. A
   document's parse task runs in its Document's realm, which names the open it adopts. Appended as documents
   arrive (the root before the session, a joined one during it), released at the agent's end. */
typedef struct {
    JSContext           *realm;
    lxb_html_document_t *dom;
    DocumentLoad        *load;
    JSValue              snap;
    uint64_t             epoch;
} BaselineOpen;
static BaselineOpen *g_opens;
static int g_opens_n, g_opens_cap;
static int g_parse_stepid = -1;

static const BaselineOpen *baseline_open_of(JSContext *realm)
{
    for (int i = 0; i < g_opens_n; i++)
        if (g_opens[i].realm == realm) return &g_opens[i];
    return NULL;
}

typedef struct {
    JSStepHdr         hdr;
    DocumentParseTask parse;
} RootParseState;

#define ROOT_PARSE_ALGORITHM "HTML §7.5.2 \"Loading HTML documents\", §7.5.3 \"Loading XML documents\" or §7.5.4 " \
                             "\"Loading text documents\"'s parse of a document the host loaded"
#define ROOT_PARSE_STAGES(X) \
    X(ROOT_PARSE_ADOPT, "this timeline's arm of the open the host made on the baseline") \
    X(ROOT_PARSE_FILL, "HTML §7.5.2: fill the parser's input byte stream, one rest unit per entry, then §13.2.7") \
    X(ROOT_PARSE_RUN, "HTML §13.2.6.4.8 'The \"text\" insertion mode' (immediately execute the script element " \
                      "the parser paused after, or §13.2.7's execute the pending parsing-blocking scripts)")
enum { ROOT_PARSE_STAGES(JS_STEP_STAGE_ENUM) };
static const char *const ROOT_PARSE_STEPS[] = { ROOT_PARSE_STAGES(JS_STEP_STAGE_LABEL) NULL };

static int js_root_parse_step(JSContext *ctx, void *st, JSValue cb_result, JSValue **out_cb, int *out_argc)
{
    RootParseState *s = st;
    int r;

    if (s->hdr.stage != ROOT_PARSE_RUN) {
        DCHECK(!JS_IsException(cb_result), "the root's parse was handed a throw in a stage that asked for nothing");
        JS_FreeValue(ctx, cb_result);
        cb_result = JS_UNDEFINED;
    }
    STEP_DISPATCH(ROOT_PARSE_STAGES, s->hdr.stage, ROOT_PARSE_ALGORITHM, JS_STEP_ABRUPT);

    STEP_ARM(ROOT_PARSE_ADOPT);
    {
        const BaselineOpen *o = baseline_open_of(ctx);

        DCHECK(o != NULL, "a document's parse task ran in a realm with no baseline open — the host queues it at the "
                          "open, in the Document's realm");
        s->parse.load = document_load_step_ops.clone(ctx, o->load, NULL, 0);
        s->parse.dom = o->dom;
        s->parse.psnap = JS_DupValue(ctx, o->snap);
        s->parse.pepoch = o->epoch;
        s->parse.kept = JS_UNDEFINED;
        s->parse.opened_at = engine_reply_clock(flow_running());
    }
    html_script_exec_init(&s->parse.exec);
    s->parse.running = s->parse.task_owed = false;
    s->parse.style = (StyleBlockUpdate)STYLE_BLOCK_UPDATE_NONE;
    /* The parser stands from the baseline open (document_parse_task_new), so a timeline that has not reached its
       parse yet reads its Document mid-parse; only §7.5.11 lowers it before this arm's first fill. */
    DCHECK(document_load_parser_standing(ctx) || document_active_parser_was_aborted(ctx),
           "a timeline adopted a document's baseline open with no load parser standing and none aborted — the "
           "open raised it on the baseline, and only §13.2.7 and §7.5.11 lower it");
    STEP_GOTO(s->hdr.stage, ROOT_PARSE_FILL, NULL);
    STEP_JUMP(ROOT_PARSE_FILL);

    STEP_ARM(ROOT_PARSE_FILL);
    switch (document_parse_task_fill(ctx, &s->parse, &s->hdr)) {
    case DOCUMENT_PARSE_FILLED:
        return JS_STEP_YIELD;
    case DOCUMENT_PARSE_SPIN:
        return JS_STEP_SPIN;
    case DOCUMENT_PARSE_CHECKPOINT:
        return JS_STEP_CHECKPOINT;   /* re-entered at this stage once the microtask queue is empty */
    case DOCUMENT_PARSE_PAUSED:
        STEP_GOTO(s->hdr.stage, ROOT_PARSE_RUN, NULL);
        return JS_STEP_YIELD;
    case DOCUMENT_PARSE_ENDED:
    case DOCUMENT_PARSE_ABORTED:
        break;
    }
    return JS_STEP_DONE;

    STEP_ARM(ROOT_PARSE_RUN);
    r = document_parse_task_run(&s->parse, &s->hdr, cb_result, out_cb, out_argc);
    if (r) return r;
    STEP_GOTO(s->hdr.stage, ROOT_PARSE_FILL, NULL);
    return JS_STEP_YIELD;
}

static void js_root_parse_visit(JSContext *ctx, void *st, JSStepVisit *v)
{
    document_parse_task_visit(ctx, &((RootParseState *)st)->parse, v);
}

static JSValue js_root_parse_fini(JSContext *ctx, void *st, bool take_result)
{
    (void)take_result;
    document_parse_task_fini(ctx, &((RootParseState *)st)->parse);
    return JS_UNDEFINED;
}

/* Plain past what the visit names (the style block update's included): counts, cursors and stages, and three
   pointers whose targets outlive the arm in this process, the one a flow graph's bytes are read back in. `dom` is
   the Document the baseline open made (freed at document_parse_task_free_all), `exec.el` a node the flow's DOM
   delta keeps (a sale moves the delta's head to the stub and frees no node), and `exec.text` is NULL at every
   rest (html_script_exec_visit asserts). */
static const JSTrampStepDef js_root_parse_def = { sizeof(RootParseState), js_root_parse_step, js_root_parse_fini, 0,
                                                  .catches_abrupt = 1,   /* the paused script's throw is reported */
                                                  .visit = js_root_parse_visit,
                                                  .algorithm = ROOT_PARSE_ALGORITHM,
                                                  .steps = ROOT_PARSE_STEPS,
                                                  .plain_rest = 1,
                                                  .host_steps = 1 /* minted only as a seeded task's callee */ };

JSValue document_parse_task_new(JSContext *ctx, lxb_html_document_t *dom, DocumentLoad *load)
{
    BaselineOpen *o;
    JSValue fn;

    DCHECK(dom != NULL && load != NULL, "a document's parse was opened with no Document or no load");
    DCHECK(baseline_open_of(ctx) == NULL, "a second parse was opened for one realm's Document — a host load "
                                          "creates the Document it parses");
    DCHECK(document_realm_of(lxb_dom_interface_node(dom)) == ctx,
           "a parse task was made in a realm that is not its Document's — the task runs in the realm that defined "
           "it, and §13.2.6.4.8's scripts run in the Document's");
    if (g_opens_n == g_opens_cap) {
        int cap = g_opens_cap ? 2 * g_opens_cap : 2;
        BaselineOpen *grown = realloc(g_opens, (size_t)cap * sizeof *grown);

        CHECK(grown != NULL, "OOM recording a document's baseline open");
        g_opens = grown;
        g_opens_cap = cap;
    }
    o = &g_opens[g_opens_n++];
    *o = (BaselineOpen){ ctx, dom, load, JS_UNDEFINED, 0 };
    document_load_arm_open(ctx, load, &o->snap, &o->epoch);
    document_load_parser_stand(ctx, true);   /* the baseline's write: every timeline starts mid-parse */
    if (g_parse_stepid < 0) {
        g_parse_stepid = JS_RegisterStepDef(JS_GetRuntime(ctx), &js_root_parse_def);
        CHECK(g_parse_stepid >= 0, "the document parse task could not be registered with this runtime");
    }
    fn = JS_NewCFunction2(ctx, NULL, "parse", 0, JS_CFUNC_step, g_parse_stepid);
    CHECK(!JS_IsException(fn), "a document's parse task's callee could not be allocated");
    return fn;
}

void document_parse_task_free_all(JSContext *ctx)
{
    for (int i = 0; i < g_opens_n; i++) {
        document_load_step_ops.destroy(ctx, g_opens[i].load);
        JS_FreeValue(ctx, g_opens[i].snap);
    }
    free(g_opens);
    g_opens = NULL;
    g_opens_n = g_opens_cap = 0;
    g_parse_stepid = -1;   /* an index into this runtime's step table, which goes with it */
}
