/* PERFORMING A CROSS-AGENT OPERATION — see remote_op.h for why this is one file and not one per host. */
#include <stdlib.h>
#include <string.h>

#include "check.h"
#include "quickjs.h"
#include "core/agent_state.h"
#include "core/frame/document_lifecycle.h"
#include "core/frame/remote_object.h"
#include "core/frame/remote_op.h"
/* §7.2.1.3.1 CrossOriginProperties ( O )'s list, asked rather than copied — a `windowproxy.get` names a member
   and this agent must not perform one the standard does not list. */
#include "core/frame/window_proxy.h"
#include "core/dom/node.h"   /* the container element a viewport intersection measures */
#include "core/intersection_observer/intersection_observer.h"
#include "core/realm.h"
#include "solver/world.h"    /* the child document a viewport intersection names */
#include <lexbor/core/base.h>   /* lexbor_realloc: the allocator the engine gives its refusal edge */
#include "solver/reclaim.h"

/* WHICH OPERATION A RECORD IS, and everything that is a fact about it, on one row. The verb, how many fields
   it carries and the program that performs it were three lists in the host this was hoisted out of, and the
   field count came back as the wrong one once already. */
enum { OP_WPGET, OP_WPCLOSE, OP_GET, OP_SET, OP_DELETE, OP_APPLY, OP_HAS,
       OP_WPBEFOREUNLOAD, OP_WPUNLOAD, OP_WPDESTROY, OP_WPBEFOREUNLOADED, OP_WPUNLOADED, OP_WPDESTROYED,
       OP_WPVIEWPORT, OP_N };

/* `need` is the MINIMUM: `object.apply` carries one field per argument and there is no ceiling on how many may
   cross — a bound on the argument count is a bound on which calls this engine can make.
   IT COUNTS THE TRANSPORT'S THREE FIELDS AS WELL AS THE OPERATION'S — the verb, the document, the asking
   world and the ADDRESSEE — because the reader below indexes the whole split and a count of operands alone
   would let a record short by a transport field through the one CHECK that stands between this parse and a
   read past the fields that did arrive. */
static const struct { const char *verb; int need; const char *program; } OPS[OP_N] = {
    /* §7.2.1's member of THIS document's Window, read as the IDL getter it IS — §7.2.1.3.4
       CrossOriginGetOwnPropertyHelper ( O, P ) calls "an anonymous built-in function, created in the current
       realm, that performs the same steps as the getter of the IDL attribute P on object O", and this is that
       call. It was `globalThis[__apiclientKey]`, an ordinary [[Get]], which is a DIFFERENT operation: Web IDL
       §3.3.11 [Replaceable] makes `window.length = 5` create an own data property that "will shadow the
       accessor property", so a peer page could decide what this agent answered a cross-origin reader — and
       answer it with a plausible NUMBER, which no type test on the far side can tell from the real count.
       NEITHER OPERAND IS THE PAGE'S. The getter is window_proxy.c's per-realm capture, taken before any of
       this document's script ran; the receiver is JS_GetGlobalObject, not the `globalThis` binding, which is
       an ordinary writable data property of the global that a page may reassign like any other. */
    { "windowproxy.get", 6, "__apiclientOp(__apiclientGetter, __apiclientThis, __apiclientArgs)" },
    /* HTML §7.3.1.6 "Navigable destruction"'s close a top-level traversable on THIS document's traversable,
       asked by another agent's definitely-close task. The record has no operand: the document is the
       traversable. The callee is a C function made here, not the page's `close`, which a page may replace and
       which would re-decide §7.2.2.1 step 6 against this document as the incumbent. */
    { "windowproxy.close", 5, "__apiclientOp()" },
    /* ECMA-262 10.1.8 — pure syntax, so nothing the page owns is between the operation and its answer. */
    { "object.get",      7, "__apiclientLent[__apiclientKey]" },
    /* 10.1.9 through %Reflect.set%: an assignment expression completes with the VALUE, and 10.5.9 step 8 asks
       the trap for the BOOLEAN, which is a different fact and the only one that says whether the write took. */
    { "object.set",      8, "__apiclientOp(__apiclientLent, __apiclientKey, __apiclientVal)" },
    /* 10.1.10, SLOPPY MODE ON PURPOSE: `delete` yields the boolean here and THROWS for a false in strict mode,
       and the boolean is exactly what 10.5.10 step 8 asks the trap for. */
    { "object.delete",   7, "delete __apiclientLent[__apiclientKey]" },
    /* 10.2.1 through %Reflect.apply%, because a call needs its argument list SPREAD and `f.apply` is a property
       of the function that the page may replace. */
    { "object.apply",    7, "__apiclientOp(__apiclientLent, __apiclientThis, __apiclientArgs)" },
    /* 10.1.7 — pure syntax, like 10.1.8 above it and for the same reason. ECMA-262 13.10.1 Runtime Semantics:
       Evaluation gives `RelationalExpression : RelationalExpression in ShiftExpression` the steps "If
       rightValue is not an Object, throw a TypeError exception" and "Return ? HasProperty(rightValue, ?
       ToPropertyKey(leftValue))", so the operator IS the internal method and nothing the page owns sits
       between the two — where %Reflect.has% would be a global the page may replace, exactly as `Reflect.set`
       is for 10.1.9.
       THE OPERANDS ARE `object.delete`'s, IN THE SAME SLOTS, so this row needs no arm in remote_op_program:
       the receiver is `__apiclientLent` and the key is `__apiclientKey`, which the keyed branch below installs
       for every verb that is not OP_APPLY, and only OP_SET adds a third. A verb whose record shape is another
       verb's is a row here and nothing else, which is what the one-row-per-operation table is for. */
    { "object.has",      7, "__apiclientKey in __apiclientLent" },
    /* HTML §7.5.9 Unloading documents' and §7.5.10 Destroying documents' global task queued given a child
       navigable's active window, and §7.4.2.4's for each document whose beforeunload fires, asked by the agent
       holding the child's container: the subtree operation over THIS document's navigable. In LC_* order, as
       remote_op_program reads them. The check's operand is the asker's unloadPromptShown, `0` or `1`. */
    { "windowproxy.beforeunload",   6, "__apiclientOp(__apiclientKey)" },
    { "windowproxy.unload",         5, "__apiclientOp()" },
    { "windowproxy.destroy",        5, "__apiclientOp()" },
    /* The report of that operation from the child's agent (incrementUnloaded, incrementDestroyed, completedTasks),
       performed for the waiting walk of THIS document's child navigable. The operand is the asking world, whose
       document names the child; the check's report also carries the child subtree's §7.4.2.4 unloadPromptShown and
       whether it canceled, each `0` or `1`. In LC_* order. */
    { "windowproxy.beforeunloaded", 7, "__apiclientOp(__apiclientKey, __apiclientVal)" },
    { "windowproxy.unloaded",       5, "__apiclientOp(__apiclientKey)" },
    { "windowproxy.destroyed",      5, "__apiclientOp(__apiclientKey)" },
    /* Intersection Observer §2.2's implicit root for a local root under this document: what of the child
       navigable's viewport shows in this one, asked by the child's agent. The operand names the child's
       document. */
    { "windowproxy.viewportintersection", 6, "__apiclientOp(__apiclientKey)" },
};

struct RemoteOp { int op; char *text; char **f; int nf; };

/* The two runs of subtree verbs are one row per LC_* operation each, in its order. */
typedef char remote_op_lifecycle_rows[OP_WPDESTROY - OP_WPBEFOREUNLOAD + 1 == LC_OP_N &&
                                      OP_WPDESTROYED - OP_WPBEFOREUNLOADED + 1 == LC_OP_N ? 1 : -1];

/* The program's callee for `windowproxy.close`: `ctx` is the realm the function was made in, the named
   document's, so it names the traversable. Completes with undefined, as §7.3.1.6's algorithm returns nothing. */
static JSValue remote_op_close(JSContext *ctx, JSValueConst this_val, int argc, JSValueConst *argv)
{
    (void)this_val; (void)argc; (void)argv;
    document_lifecycle_close_traversable(ctx);
    return JS_UNDEFINED;
}

/* The WP_PROMPT_* bits (core/frame/window_proxy.h) a check's record states as `shown` and, for a report, `canceled`
   (NULL for an ask), or -1 when a field is not `0` or `1`: the record is another instance's text. */
static int op_prompt_bits(const char *shown, const char *canceled)
{
    int bits = 0;

    if (strcmp(shown, "0") && strcmp(shown, "1")) return -1;
    if (canceled && strcmp(canceled, "0") && strcmp(canceled, "1")) return -1;
    if (*shown == '1') bits |= WP_PROMPT_SHOWN;
    if (canceled && *canceled == '1') bits |= WP_PROMPT_CANCELED;
    return bits;
}

/* A check's WP_PROMPT_* bits as remote_op_program handed them: a number, or undefined for a record whose fields are
   not `0` or `1`, which throws the TypeError this returns -1 for. */
static int op_bits_arg(JSContext *ctx, int argc, JSValueConst *argv, int at)
{
    if (argc > at && JS_IsNumber(argv[at])) return JS_VALUE_GET_INT(argv[at]);
    JS_ThrowTypeError(ctx, "a check's record states unloadPromptShown or canceled as neither 0 nor 1");
    return -1;
}

/* The callees of the six subtree-operation verbs: `magic` is the operation (document_lifecycle.h's LC_*), and
   `ctx` the named document's realm. Both complete with undefined; a report's completion only acknowledges it. A
   check's ask takes the asker's WP_PROMPT_* bits, and its report the child subtree's, as one more argument. */
static JSValue remote_op_subtree(JSContext *ctx, JSValueConst this_val, int argc, JSValueConst *argv, int magic)
{
    int bits = 0;

    (void)this_val;
    if (magic == LC_BEFOREUNLOAD && (bits = op_bits_arg(ctx, argc, argv, 0)) < 0) return JS_EXCEPTION;
    document_lifecycle_peer_subtree(ctx, magic, bits);
    return JS_UNDEFINED;
}

static JSValue remote_op_reported(JSContext *ctx, JSValueConst this_val, int argc, JSValueConst *argv, int magic)
{
    const char *world;
    int bits = 0;

    (void)this_val;
    DCHECK(argc >= 1 && JS_IsString(argv[0]),
           "a subtree report's program passed no asking world — remote_op_program hands it as __apiclientKey");
    if (magic == LC_BEFOREUNLOAD && (bits = op_bits_arg(ctx, argc, argv, 1)) < 0) return JS_EXCEPTION;
    world = JS_ToCString(ctx, argv[0]);
    CHECK(world != NULL, "remote op: OOM reading a subtree report's asking world");
    document_lifecycle_peer_reported(ctx, magic, world, bits);
    JS_FreeCString(ctx, world);
    return JS_UNDEFINED;
}

/* The program's callee for `windowproxy.viewportintersection`: `ctx` is the named document's realm and argv[0] the
   asking child's document name, another instance's text. Completes with "x y w h" in the child viewport's
   coordinates or "none" (intersection_observer_frame_shown), and throws a TypeError for a document that is not
   a peer's child of this one. */
static JSValue remote_op_viewport(JSContext *ctx, JSValueConst this_val, int argc, JSValueConst *argv)
{
    const char *name;
    JSValue kid = JS_UNDEFINED, el;
    double r[4];
    char out[128];
    bool shown = false;

    (void)this_val;
    DCHECK(argc == 1 && JS_IsString(argv[0]),
           "a viewport intersection's program passed no child document — remote_op_program hands it as __apiclientKey");
    name = JS_ToCString(ctx, argv[0]);
    CHECK(name != NULL, "remote op: OOM reading a viewport intersection's child document");
    if (*name) kid = window_proxy_remote_child(ctx, world_doc_intern(name));
    JS_FreeCString(ctx, name);
    if (JS_IsUndefined(kid))
        return JS_ThrowTypeError(ctx, "the viewport intersection names no child navigable of this document");
    el = window_proxy_container(ctx, kid);
    JS_FreeValue(ctx, kid);
    if (!JS_IsNull(el)) shown = intersection_observer_frame_shown(ctx, lxb_dom_interface_element(node_of(el)), r);
    JS_FreeValue(ctx, el);
    if (!shown) return JS_NewString(ctx, "none");
    CHECK(snprintf(out, sizeof out, "%.17g %.17g %.17g %.17g", r[0], r[1], r[2], r[3]) < (int)sizeof out,
          "remote op: a viewport intersection's answer did not fit");
    return JS_NewString(ctx, out);
}

/* ---- THE TWO INTRINSICS, PER REALM ----------------------------------------------------------------------- */

static JSClassID g_set_slot = JS_INVALID_CLASS_ID, g_apply_slot = JS_INVALID_CLASS_ID;

/* CAPTURED BEFORE THIS REALM'S SCRIPTS RUN, which is what makes them the intrinsics rather than whatever the
   page has left on `Reflect` by the time a peer asks. Both reads are ordinary data properties of objects the
   runtime built moments ago, so nothing here runs page code — there is none yet to run. */
static void remote_op_install(JSContext *ctx)
{
    JSValue g = JS_GetGlobalObject(ctx);
    JSValue reflect = JS_GetPropertyStr(ctx, g, "Reflect");
    JSValue set, apply;

    DCHECK(JS_IsObject(reflect),
           "a realm was built without %Reflect% — a peer performs a cross-agent [[Set]] and [[Call]] through "
           "its two intrinsics, and a realm without them can answer neither");
    set = JS_GetPropertyStr(ctx, reflect, "set");
    apply = JS_GetPropertyStr(ctx, reflect, "apply");
    CHECK(JS_IsFunction(ctx, set) && JS_IsFunction(ctx, apply),
          "%Reflect.set% / %Reflect.apply% are not functions in a realm this agent just built — a peer would "
          "perform a cross-agent write or call through something that is not the internal method");
    realm_value_set(ctx, g_set_slot, set);
    realm_value_set(ctx, g_apply_slot, apply);
    JS_FreeValue(ctx, reflect);
    JS_FreeValue(ctx, g);
}

void remote_op_init(JSContext *ctx)
{
    DCHECK(ctx != NULL, "the cross-agent operation performer was declared into no realm");
    g_set_slot = realm_value_declare(ctx, "%Reflect.set%, the intrinsic a peer performs a cross-agent [[Set]] "
                                          "through");
    g_apply_slot = realm_value_declare(ctx, "%Reflect.apply%, the intrinsic a peer performs a cross-agent "
                                            "[[Call]] through");
    /* WHAT THIS COMPONENT HOLDS FOR THE AGENT, DECLARED — core/agent_state.h. Two slot NUMBERS into a
       realm-value pool that is itself the agent's, and this row's release column was empty because its file
       already had a `_free` and the name was TAKEN: `remote_op_free` frees ONE parsed record, per operation.
       A name collision is not a release, and the pairing in core/platform.c could not see the difference —
       the row declared nothing and released nothing, which is the arm that passes in silence. */
    agent_state_realm_slot("remote_op", &g_set_slot,
                           "the realm-value slot holding %Reflect.set%, the intrinsic a peer performs a cross-agent "
                           "[[Set]] through");
    agent_state_realm_slot("remote_op", &g_apply_slot,
                           "the realm-value slot holding %Reflect.apply%, the intrinsic a peer performs a cross-agent "
                           "[[Call]] through");
    realm_declare_intrinsic(remote_op_install);
}

/* THE AGENT HALF, UNDONE — and it is named `_agent_free` because `remote_op_free` below is a DIFFERENT
   operation on a DIFFERENT lifetime: it frees one parsed record, once per operation performed. The two halves
   of `document` are named the same way and for the same reason. What this owes is the two slot NUMBERS: the
   VALUES they hold are each realm's own and go with their contexts, and the POOL is released by
   realm_intrinsics_free — so a carried number is an index into a pool the next agent has not built yet, read
   by remote_op_program at the first cross-agent [[Set]] or [[Call]] that agent is asked to perform. */
void remote_op_agent_free(void)
{
    DCHECK(g_set_slot != JS_INVALID_CLASS_ID && g_apply_slot != JS_INVALID_CLASS_ID,
           "the cross-agent operation performer was released in an agent that never declared it");
    g_set_slot = g_apply_slot = JS_INVALID_CLASS_ID;
}

/* ---- THE RECORD ------------------------------------------------------------------------------------------ */

/* SPLIT ONCE AND WITHOUT A CEILING. This was a fixed array of eight, which is a cap on how many ARGUMENTS may
   cross, and the ninth field would have been read as part of the eighth. `line` is modified in place. */
static char **op_split(char *line, int *pn)
{
    char **f = NULL, *q = line;
    int n = 0, cap = 0;

    for (;;) {
        char *t = strchr(q, '\t');
        if (n == cap) {
            cap = cap ? cap * 2 : 8;
            f = lexbor_realloc(f, (size_t)cap * sizeof *f);
            CHECK(f != NULL, "remote op: OOM splitting a cross-agent record");
        }
        f[n++] = q;
        if (!t) break;
        *t = 0;
        q = t + 1;
    }
    *pn = n;
    return f;
}

static int op_of(const char *verb)
{
    int i;
    for (i = 0; i < OP_N; i++)
        if (!strcmp(verb, OPS[i].verb)) return i;
    DFAIL("a cross-instance record named an operation this agent does not perform — an unanswered record parks "
          "the asking flow forever, so the operation has to be built rather than ignored");
    return OP_WPGET;
}

int remote_op_names_operation(const char *record)
{
    size_t n;
    int i;

    DCHECK(record != NULL, "a record was asked whether it is a cross-agent operation, and there is no record");
    n = strcspn(record, "\t");
    for (i = 0; i < OP_N; i++)
        if (strlen(OPS[i].verb) == n && !strncmp(record, OPS[i].verb, n)) return 1;
    return 0;
}

RemoteOp *remote_op_parse(const char *record)
{
    RemoteOp *o;

    DCHECK(record != NULL && *record, "a cross-agent operation arrived with no text to perform");
    o = lexbor_calloc(1, sizeof *o);
    CHECK(o != NULL, "remote op: OOM receiving a cross-agent operation");
    o->text = reclaim_strdup(record);
    CHECK(o->text != NULL, "remote op: OOM copying a cross-agent operation");
    o->f = op_split(o->text, &o->nf);
    o->op = op_of(o->f[0]);
    /* A `CHECK` AND NOT A DCHECK. A short record is the writer and this reader disagreeing about the grammar,
       which is a dev-only defect — but the release build would then READ A FIELD THAT IS NOT THERE, so this is
       one of the invariants that must hold in production as well. Answering from the fields that did arrive
       answers a different question, and reading past them answers with whatever is next in memory. */
    CHECK(o->nf >= OPS[o->op].need,
          "a cross-agent operation arrived with fewer fields than the operation carries — the instance that "
          "wrote it and this one disagree about the record's grammar");
    /* AND A `windowproxy.get` NAMES A MEMBER HTML §7.2.1.3.1 CrossOriginProperties ( O ) LISTS — asserted HERE,
       where the record is BORN in this agent, rather than where its operand is used.
       IT IS THE SAME KIND OF INVARIANT AS THE FIELD COUNT ABOVE and belongs beside it: both are facts about
       whether this record is well-formed at all, and neither is answerable anywhere else. The ASKING half of
       this seam cannot emit an unlisted name — window_proxy.c builds the record out of `PROXY_MEMBER[magic]`,
       an index into a fixed table — but that is a fact about one writer, and what arrives here is TEXT from
       another instance, relayed by a zone whose contract is that it does not read what it routes and could not
       judge this if it did (remote_op.h: "only an engine knows what a name means"). SECURITY.md makes every
       WASM instance untrusted, so this field is attacker-reachable, and an unlisted one becomes
       `globalThis[k]` — a CROSS-ORIGIN READ of this document's own global (`document`, `cookie`, anything it
       carries) computed by this agent and relayed to the asker as an ordinary completion. Nothing downstream
       can tell that answer from a listed member's: it is a real value of this document's, which is the
       defaulted-field failure with an origin boundary under it.
       AT THE PARSE AND NOT AT THE PROGRAM, because a record is parsed by TWO callers and only one of them goes
       on to build a program — the arrival path parses the record, asserts what it names, and frees it, so a
       check at the use site would let a malformed record through the entry that receives it. Both callers
       reach this line.
       A CHECK AND NOT A DCHECK, for the reason the field count above is one and one step stronger: this is
       §Offensive-programming's security boundary, so the release build must not perform the read either. There
       is deliberately nothing to fall back to — a record naming an unlisted member was not written by this
       engine's asking half, and answering it at all is the defect. */
    CHECK(o->op != OP_WPGET || window_proxy_cross_origin_property(o->f[5]) != NULL,
          "a cross-agent record asked this agent to read a Window member HTML §7.2.1.3.1 CrossOriginProperties "
          "( O ) does not list among the cross-origin accessible window property names — performing it would "
          "compute a cross-origin read of this document's own global and relay it to the asking instance as an "
          "ordinary answer. AND ONE EMITTER IN THIS ENGINE REACHES IT: §7.3.1.3 Child navigables' content "
          "document, whose cross-instance arm in core/html/html_iframe.c names the member `document` after "
          "filtering for same origin-domain. That read is legitimate and this refusal is still right, because "
          "the RECORD carries no claim about who is asking and a receiver cannot tell that emitter from an "
          "untrusted instance naming the same member. WHAT IT NEEDS IS A VERB OF ITS OWN, and that is the "
          "whole of what it needs: this clause used to end \"a Document is an OBJECT, which crosses only "
          "once core/frame/remote_object.c can name one\", and remote_object.c NAMES ONE — `o`/`f`/`c` as "
          "`<document>:<generation>:<id>`, minted by remote_object_export, with remote_completion_encode "
          "layering a completion over it. A next-diff clause is a claim about THIS TREE and it had gone "
          "stale in the direction that gets EXECUTED: the one reader it has is someone who has already "
          "decided to do the work, and it would have sent them to build the ANSWER, which exists, instead "
          "of the QUESTION, which does not. §7.3.1.3 \"Child navigables\"' content document cannot borrow "
          "this verb either — it filters on same origin-DOMAIN rather than on the list above, and yields a "
          "Document rather than a window member — so it takes a row of its own in OPS whose program runs "
          "§7.3.1.3 steps 2-4 here. core/html/html_iframe.c now DFAILs at the emitter rather than sending a "
          "record this line must kill an agent over");
    /* AND THAT THE ENTRY IS §7.2.1.3.4's ACCESSOR BRANCH, ASKED IN THE SAME BREATH AND OFF THE SAME LOOKUP.
       §7.2.1.3.1 writes each entry with its [[NeedsGetter]] and [[NeedsSetter]], and the lookup above returns
       the RECORD rather than a boolean precisely so the second question needs no second table. An entry with
       neither flag — `{ [[Property]]: "close" }`, and `focus`, `blur`, `postMessage` beside it — is
       §7.2.1.3.4's OPERATION branch, whose answer is an anonymous function and not a getter's result, and this
       engine's `windowproxy.get` performs the accessor branch only.
       A DCHECK AND NOT A CHECK, which is the one place this differs from the field count and the listed-member
       CHECK above: both of those are memory or a security boundary, and this is neither. The name IS on
       §7.2.1.3.1's list, so answering it leaks nothing the standard withholds — the release build simply runs
       %Reflect.apply% over an absent getter and hands back a TypeError, which is a wrong answer rather than an
       unsafe one. BUILD THE OPERATION BRANCH and this goes: it needs a function to be nameable across the
       seam, which is core/frame/remote_object.c's remote-object handle. */
    DCHECK(o->op != OP_WPGET || window_proxy_cross_origin_property(o->f[5])->needs_get,
           "a cross-agent record asked this agent for a Window member whose HTML §7.2.1.3.1 "
           "CrossOriginProperties ( O ) record carries neither [[NeedsGetter]] nor [[NeedsSetter]] — that is "
           "HTML §7.2.1.3.4 CrossOriginGetOwnPropertyHelper's OPERATION branch, whose answer is \"an anonymous "
           "built-in function, created in the current realm, that performs the same steps as the IDL operation "
           "P on object O\", and this "
           "seam performs the getter branch only. The two members window_proxy.c's proxy_get_step can emit are "
           "`length` and `closed`, both accessor entries, so a record naming an operation was written by "
           "something other than that step machine");
    return o;
}

const char *remote_op_worlds(const RemoteOp *op)
{
    DCHECK(op != NULL, "the world of a cross-agent operation that was never parsed");
    return op->f[2];
}

const char *remote_op_doc(const RemoteOp *op)
{
    DCHECK(op != NULL, "the target document of a cross-agent operation that was never parsed");
    return op->f[1];
}

const char *remote_op_marks_field(const RemoteOp *op)
{
    DCHECK(op != NULL, "the path marks of a cross-agent operation that was never parsed");
    return op->f[3];
}

const char *remote_op_addressee(const RemoteOp *op)
{
    DCHECK(op != NULL, "the addressee of a cross-agent operation that was never parsed");
    /* NOT JUDGED HERE — see remote_op.h. The field is handed back as text and what it MEANS is asked where
       this agent's flows are, because "which of these two timelines is the other continued" is a fact about
       the world forest and reading it here would be a second reader of that grammar. The one thing this line
       can state is that a field ARRIVED, which is the transport's own invariant and is what the parse's
       field-count CHECK has already established. */
    return op->f[4];
}

/* THE MEMBER — the sixth field, and ONLY for a `windowproxy.get`: the five `object.*` verbs put
   `<generation>:<id>` in that slot (see the record grammar in remote_op.h), so the field's MEANING is a
   function of the verb and not of its position. NULL rather than a DCHECK for the reason the header gives: the
   caller is asking which operation arrived, and the absence is the answer to that. */
const char *remote_op_member(const RemoteOp *op)
{
    DCHECK(op != NULL, "the member of a cross-agent operation that was never parsed");
    if (op->op != OP_WPGET) return NULL;
    /* THE FIELD IS THERE BY THE PARSE'S OWN `CHECK`: OPS[OP_WPGET].need is 6, so indices 0..5 arrived or no
       record got this far — which is why this reads the slot rather than re-counting the fields. */
    return op->f[5];
}

/* One operand handed to the operation's program as a global, defined: a [[Set]] on a Window global walks into
   WindowProperties' named lookup, which no C activation asks. Takes `v`. */
static void remote_op_hand(JSContext *ctx, JSValueConst g, const char *name, JSValue v)
{
    CHECK(JS_DefinePropertyValueStr(ctx, g, name, v, JS_PROP_C_W_E) >= 0,
          "remote op: an operand could not be handed to the operation's program");
}

const char *remote_op_program(JSContext *ctx, const RemoteOp *op)
{
    JSValue g;

    DCHECK(op != NULL, "the program of a cross-agent operation that was never parsed");
    g = JS_GetGlobalObject(ctx);
    if (op->op == OP_WPGET) {
        /* THE MEMBER NAME IS NOT AN ENCODED VALUE. HTML §7.2.1.3.1 CrossOriginProperties ( O ) names THIRTEEN
           cross-origin accessible window property names, and they are this engine's own spelling
           (window_proxy.c's PROXY_MEMBER), so the member crosses as itself rather than through
           remote_object.c's value grammar. It never reaches the PROGRAM now — it selects a captured getter
           here, in C, and the program has no name in it at all. */
        /* THAT IT IS ONE OF THE THIRTEEN, AND THAT ITS ENTRY CARRIES [[NeedsGetter]], ARE ALREADY TRUE HERE —
           remote_op_parse asserts both where the record is born, which is the only place BOTH callers of the
           parse reach. Neither is re-asked at this line: a second CHECK of one invariant is a second copy of
           it, and the copy that drifts is the one further from the record. */
        JSValue args = JS_NewArray(ctx);

        CHECK(!JS_IsException(args),
              "remote op: the empty argument list for §7.2.1.3.4's getter could not be allocated");
        remote_op_hand(ctx, g, "__apiclientGetter", window_proxy_cross_origin_getter(ctx, op->f[5]));
        /* §7.2.1.3.4 runs the getter's steps ON O, and O is the peer document's Window — this realm's global
           object, taken from the runtime rather than read out of the realm under whatever name. */
        remote_op_hand(ctx, g, "__apiclientThis", JS_GetGlobalObject(ctx));
        remote_op_hand(ctx, g, "__apiclientArgs", args);
        remote_op_hand(ctx, g, "__apiclientOp", realm_value_get(ctx, g_apply_slot));
    } else if (op->op >= OP_WPBEFOREUNLOAD && op->op <= OP_WPDESTROYED) {
        const int report = op->op >= OP_WPBEFOREUNLOADED;
        const int lc = op->op - (report ? OP_WPBEFOREUNLOADED : OP_WPBEFOREUNLOAD);
        JSValue fn = report ? JS_NewCFunctionMagic(ctx, remote_op_reported, OPS[op->op].verb, 1,
                                                   JS_CFUNC_generic_magic, lc)
                            : JS_NewCFunctionMagic(ctx, remote_op_subtree, OPS[op->op].verb, 0,
                                                   JS_CFUNC_generic_magic, lc);

        CHECK(!JS_IsException(fn), "remote op: the callee of a cross-agent subtree operation could not be allocated");
        remote_op_hand(ctx, g, "__apiclientOp", fn);
        if (report) {
            JSValue w = JS_NewString(ctx, op->f[2]);

            CHECK(!JS_IsException(w), "remote op: OOM handing a subtree report its asking world");
            remote_op_hand(ctx, g, "__apiclientKey", w);
        }
        /* A check's operands, by the parse's field count: the ask's f[5], the report's f[5] and f[6]. */
        if (lc == LC_BEFOREUNLOAD) {
            int bits = op_prompt_bits(op->f[5], report ? op->f[6] : NULL);

            remote_op_hand(ctx, g, report ? "__apiclientVal" : "__apiclientKey",
                           bits < 0 ? JS_UNDEFINED : JS_NewInt32(ctx, bits));
        }
    } else if (op->op == OP_WPVIEWPORT) {
        JSValue fn = JS_NewCFunction(ctx, remote_op_viewport, "viewportintersection", 1);
        JSValue doc = JS_NewString(ctx, op->f[5]);

        CHECK(!JS_IsException(fn) && !JS_IsException(doc),
              "remote op: OOM handing a viewport intersection its callee and child document");
        remote_op_hand(ctx, g, "__apiclientOp", fn);
        remote_op_hand(ctx, g, "__apiclientKey", doc);
    } else if (op->op == OP_WPCLOSE) {
        JSValue fn = JS_NewCFunction(ctx, remote_op_close, "close", 0);

        CHECK(!JS_IsException(fn), "remote op: the callee of a cross-agent close could not be allocated");
        remote_op_hand(ctx, g, "__apiclientOp", fn);
    } else {
        /* THE OBJECT IS NAMED BY (GENERATION, ID) — see remote_object.h. An id alone is an index into
           whichever of this document's sessions happens to be running when the record lands, and it is IN
           RANGE in every one of them, so a name from a session that parked would resolve to an unrelated
           object. A CHECK and not a DCHECK for the reason the field count above is one: the release build
           would read past the field rather than answer a different question. */
        const char *idf = op->f[5], *sep = strchr(idf, ':');
        JSValueConst held;

        CHECK(sep != NULL,
              "a cross-agent operation named an object by an id with no GENERATION — an export id is an index "
              "into ONE session's table, so the instance that wrote this record and this one disagree about "
              "what names an object");
        held = remote_object_by_id((uint32_t)strtoul(idf, NULL, 10), (uint32_t)strtoul(sep + 1, NULL, 10));

        DCHECK(!JS_IsUndefined(held),
               "a peer named an object this agent never lent — the name it used was minted somewhere else, or "
               "the export table was lost between the lend and the operation");
        remote_op_hand(ctx, g, "__apiclientLent", JS_DupValue(ctx, held));
        if (op->op == OP_APPLY) {
            JSValue args = JS_NewArray(ctx);
            int i;
            /* THE ARGUMENT LIST IS FLAT ON THE WIRE — one field per argument, in the one grammar — so there is
               no second grammar for a list and no ceiling on how many may cross. */
            for (i = 7; i < op->nf; i++)
                JS_DefinePropertyValueUint32(ctx, args, (uint32_t)(i - 7), remote_object_decode(ctx, op->f[i]),
                                             JS_PROP_C_W_E);
            remote_op_hand(ctx, g, "__apiclientThis", remote_object_decode(ctx, op->f[6]));
            remote_op_hand(ctx, g, "__apiclientArgs", args);
            remote_op_hand(ctx, g, "__apiclientOp", realm_value_get(ctx, g_apply_slot));
        } else {
            remote_op_hand(ctx, g, "__apiclientKey", remote_object_decode(ctx, op->f[6]));
            if (op->op == OP_SET) {
                remote_op_hand(ctx, g, "__apiclientVal", remote_object_decode(ctx, op->f[7]));
                remote_op_hand(ctx, g, "__apiclientOp", realm_value_get(ctx, g_set_slot));
            }
        }
    }
    JS_FreeValue(ctx, g);
    return OPS[op->op].program;
}

void remote_op_free(RemoteOp *op)
{
    if (!op) return;
    free(op->f);
    free(op->text);
    free(op);
}
