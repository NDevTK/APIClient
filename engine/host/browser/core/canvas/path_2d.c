/* HTML §4.12.5.1.7 "Path2D objects", and §4.12.5.1.6 "Building paths"'s mixin members placed on its
   prototype. See path_2d.h for why this is buildable with no rendering context. */
#include <math.h>
#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>
#include <stdlib.h>

#include "check.h"
#include "quickjs.h"
#include "core/agent_state.h"
#include "core/canvas/canvas_inputs.h"
#include "core/canvas/canvas_path.h"
#include "core/canvas/canvas_path_members.h"
#include "core/canvas/canvas_radii.h"
#include "core/canvas/path_2d.h"
#include "core/canvas/svg_path_data.h"
#include "core/geometry/dom_matrix.h"
#include "core/idl_args.h"
#include "core/realm.h"
#include "solver/cow.h"
#include <lexbor/core/base.h>   /* lexbor_malloc: the allocator the engine gives its refusal edge */

/* §4.12.5.1.6's "Objects that implement the CanvasPath interface have a path". One owned reference, behind the
   class opaque: the path is not exposed in any way, because the interface declares nothing that would. */
typedef struct {
    JSValue path;
} Path2DBox;

static JSClassID g_class;
static int g_id_ctor = -1;

/* §4.12.5.1.6's members are the MIXIN's — its list, its names, its arities, its declared types and its
   dispatch all live in core/canvas/canvas_path.h, which says why a second includer is what moved them there.
   THE THREE TABLES THAT STOOD HERE ARE DELETED RATHER THAN KEPT BESIDE IT: an enum, a name table and an argc
   table copied per includer are three facts free to disagree about an arity, and CLAUDE.md
   §A-superseded-system-is-DELETED-in-the-same-diff forbids the copy surviving the thing that replaced it.
   `roundRect` is outside the mixin's list, as a step machine of this file. */
static int g_id_m[CANVAS_PATH_M_COUNT];
static int g_id_add_path = -1, g_id_round_rect = -1;

/* The record is written once, by its mint, and never again, so it answers const and nothing captures it.
   The path array's own element writes are captured by the heap's delta, at JS_SetPropertyInternal2's head. */
static const Path2DBox *p2d_box(JSValueConst v)
{
    return JS_GetOpaque(v, g_class);
}

/* THE BRAND CHECK, AND IT IS A `TypeError` RATHER THAN AN ASSERT. `this` is whatever the page wrote —
   `Path2D.prototype.rect.call(null, 0, 0, 1, 1)` is one line — so CLAUDE.md §WHOSE-BYTES-STATE-THE-VALUE puts
   it outside what a DCHECK may stand on: asserting here would hand any page an abort switch for the engine,
   which this tree has already been caught on once. Web IDL §3.7.7 Operations' own answer is the TypeError. */
static JSValue p2d_path_of(JSContext *ctx, JSValueConst this_val)
{
    const Path2DBox *b = p2d_box(this_val);

    if (!b) return JS_ThrowTypeError(ctx, "a Path2D member was reached on something that is not a Path2D");
    DCHECK(JS_IsArray(b->path), "a Path2D's record held something that is not its path array");
    return b->path;
}

bool path_2d_is(JSValueConst v)
{
    return p2d_box(v) != NULL;
}

JSValueConst path_2d_path(JSValueConst v)
{
    DCHECK(path_2d_is(v), "a Path2D's path was asked of something else");
    return p2d_box(v)->path;
}

static void p2d_finalizer(JSRuntime *rt, JSValue val)
{
    JSClassID id = 0;
    Path2DBox *b = JS_GetAnyOpaque(val, &id);

    (void)id;
    if (!b) return;
    JS_FreeValueRT(rt, b->path);
    free(b);
}

static void p2d_gc_mark(JSRuntime *rt, JSValueConst val, JS_MarkFunc *mark_func)
{
    JSClassID id = 0;
    const Path2DBox *b = JS_GetAnyOpaque(val, &id);

    (void)id;
    DCHECK(b != NULL, "a Path2D was marked with no path — p2d_alloc attaches the record before the object can "
                      "reach a collection");
    JS_MarkValue(rt, b->path, mark_func);
}

/* A new Path2D over a freshly created path, minted in `ctx` — which Web IDL makes the relevant realm of
   whatever built it, so a child navigable's `new Path2D()` is an instance of the CHILD's Path2D. */
static JSValue p2d_alloc(JSContext *ctx)
{
    JSValue proto, obj, path;
    Path2DBox *b;

    path = canvas_path_new(ctx);
    if (JS_IsException(path)) return path;

    /* Over this realm's Path2D.prototype. Web IDL §3.8's NewTarget prototype — a subclass's, or another
       realm's — is placed by the IDL member machine (idl_step_constructor). */
    proto = JS_GetClassProto(ctx, g_class);
    obj = JS_NewObjectProtoClass(ctx, proto, g_class);
    JS_FreeValue(ctx, proto);
    if (JS_IsException(obj)) { JS_FreeValue(ctx, path); return obj; }

    b = lexbor_calloc(1, sizeof(*b));
    CHECK(b != NULL, "a Path2D's path record could not be allocated");
    b->path = path;
    JS_SetOpaque(obj, b);
    return obj;
}

/* §4.12.5.1.7's `Path2D(path)` CONSTRUCTOR STEPS, in the standard's own order. */
static JSValue js_p2d_ctor(JSContext *ctx, JSValueConst new_target, int argc, JSValueConst *argv, int magic)
{
    JSValue out, dst, src;
    const Path2DBox *from;

    (void)magic; (void)new_target;
    out = p2d_alloc(ctx);                                               /* step 1 */
    if (JS_IsException(out)) return out;
    if (argc < 1 || JS_IsUndefined(argv[0])) return out;                /* step 2 */

    dst = p2d_path_of(ctx, out);
    if (JS_IsException(dst)) { JS_FreeValue(ctx, out); return dst; }

    /* Step 3 — "If path is a Path2D object, then add all subpaths of path to output and return output. (In
       other words, it returns a copy of the argument.)" The argument's `(Path2D or DOMString)` union is
       DECLARED (IDL_STRING_UNLESS_IFACE with this class branded), so by here the value is either a real
       Path2D or a real string and this component runs no §3.2.25 clause of its own.
       NOTE WHICH ARM DOES NOT TAKE STEP 7: the copy arm returns after adding, while the string arm below goes
       on to open a trailing one-point subpath. The asymmetry is the standard's and is kept. */
    from = JS_GetOpaque(argv[0], g_class);
    if (from) {
        src = p2d_path_of(ctx, argv[0]);
        if (JS_IsException(src)) { JS_FreeValue(ctx, out); return src; }
        canvas_path_add_all(ctx, dst, src);
        return out;
    }

    /* Steps 4 to 7 — parse the SVG path data, then add its subpaths and open a subpath at its last point. */
    {
        size_t len;
        const char *d = canvas_example_text(ctx, argv[0], &len);
        JSValue svg;
        double lx, ly;

        if (!d && !JS_HasException(ctx)) return out;   /* an unknown with no example adds no subpath */
        if (!d) { JS_FreeValue(ctx, out); return JS_EXCEPTION; }
        canvas_inputs_note(ctx, dst, canvas_inputs_add(ctx, JS_UNDEFINED, argv[0]));
        svg = canvas_path_new(ctx);
        if (JS_IsException(svg)) { JS_FreeCString(ctx, d); JS_FreeValue(ctx, out); return svg; }
        svg_path_data_parse(ctx, svg, d);                               /* step 4 */
        JS_FreeCString(ctx, d);

        /* Steps 5 to 7 run only where there IS a last point. SVG 2 §9.3.9 allows an empty path data string and its
           own error handling can leave a parse with no segment at all, and "Let (x, y) be the last point in
           svgPath" names nothing in that case — so an empty parse adds nothing and opens nothing, which is
           also the only reading under which step 7 does not invent a point. */
        if (!canvas_path_is_empty(ctx, svg)) {
            lx = canvas_path_header(ctx, svg, CANVAS_PATH_CUR_X);       /* step 5 */
            ly = canvas_path_header(ctx, svg, CANVAS_PATH_CUR_Y);
            canvas_path_add_all(ctx, dst, svg);                         /* step 6 */
            canvas_path_move_to(ctx, dst, lx, ly);                      /* step 7 */
        }
        JS_FreeValue(ctx, svg);
    }
    return out;                                                         /* step 8 */
}

/* §4.12.5.1.6's members. THE BODY, THE COORDINATE READ AND THE NINE-ARM SWITCH THAT STOOD HERE ARE DELETED
   AND ROUTED to core/canvas/canvas_path.h's `canvas_path_member`, because a second interface now includes the
   same mixin and a copy of one dispatch per includer is the two-right-answers shape. What is left here is the
   only part that is genuinely this interface's: WHICH PATH the members build, which `p2d_path_of` answers
   through the class opaque and with the Web IDL §3.7.7 TypeError a page-supplied receiver is owed.
   THE COORDINATE READ WENT FURTHER THAN THE MIXIN: it was a local spelling of `core/idl_args.h`'s
   `idl_number_of`, which is this engine's canonical answer for what a converted numeric argument denotes and
   has several other callers, so the mixin routes to THAT rather than carrying the copy forward. */
static JSValue js_p2d_member(JSContext *ctx, JSValueConst this_val, int argc, JSValueConst *argv, int magic)
{
    JSValue path = p2d_path_of(ctx, this_val);

    if (JS_IsException(path)) return path;
    return canvas_path_member(ctx, path, magic, argc, argv) < 0 ? JS_EXCEPTION : JS_UNDEFINED;
}

/* §4.12.5.1.7's addPath(path, transform): a matrix with an element that is no finite number adds nothing (step 3). */
static JSValue js_p2d_add_path(JSContext *ctx, JSValueConst this_val, int argc, JSValueConst *argv, int magic)
{
    JSValue dst = p2d_path_of(ctx, this_val);
    double m[6];
    int i;

    (void)magic;
    if (JS_IsException(dst)) return dst;
    if (dom_matrix_init_2d(ctx, argc > 1 ? argv[1] : JS_UNDEFINED, m) < 0) return JS_EXCEPTION;
    for (i = 0; i < 6; i++)
        if (!isfinite(m[i])) return JS_UNDEFINED;
    canvas_path_add_mapped(ctx, dst, path_2d_path(argv[0]), m);
    return JS_UNDEFINED;
}

static void p2d_round_rect_visit(JSContext *ctx, void *st, JSStepVisit *v)
{
    canvas_radii_visit(ctx, st, v);
}

#define P2D_ROUND_RECT_STAGES(X) X(P2D_ROUND_RECT, "HTML §4.12.5.1.6 roundRect() — its radii converted, then its steps")
enum { IDL_STEP_STAGE_BASE(P2D_ROUND_RECT_STAGES) P2D_ROUND_RECT_STAGES(JS_STEP_STAGE_ENUM) };
static const char *const P2D_ROUND_RECT_STEPS[] = { P2D_ROUND_RECT_STAGES(JS_STEP_STAGE_LABEL) NULL };

static int js_p2d_round_rect(JSContext *ctx, JSStepHdr *hdr, void *state, int argc, JSValueConst *argv, JSValue cb_result,
                             JSValue *presult, JSValue **out_cb, int *out_argc)
{
    static const double IDENTITY[6] = { 1, 0, 0, 1, 0, 0 };
    CanvasRadiiWork *w = state;
    JSValue path;
    double a[4];
    int r = canvas_radii_run(ctx, hdr, w, argc > 4 ? argv[4] : JS_UNDEFINED, &cb_result, out_cb, out_argc), i;

    if (r > 0) return r;
    if (r < 0) return JS_STEP_ABRUPT;
    path = p2d_path_of(ctx, hdr->this_val);
    if (JS_IsException(path)) return JS_STEP_ABRUPT;
    for (i = 0; i < 4; i++)
        if (!idl_number_of(ctx, IDL_UNRESTRICTED_DOUBLE, argv[i], &a[i])) a[i] = NAN;
    for (i = 0; i < 4; i++) canvas_inputs_note(ctx, path, canvas_inputs_add(ctx, JS_UNDEFINED, argv[i]));
    if (canvas_path_round_rect(ctx, path, a, &w->radii, IDENTITY) < 0) return JS_STEP_ABRUPT;
    *presult = JS_UNDEFINED;
    return JS_STEP_DONE;
}

static const IdlStepDecl P2D_ROUND_RECT_DECL = {
    js_p2d_round_rect, sizeof(CanvasRadiiWork), p2d_round_rect_visit, NULL, "HTML §4.12.5.1.6 Path2D's roundRect()",
    P2D_ROUND_RECT_STEPS
};

/* ---- the declaration and the per-realm install ------------------------------------------------------------ */

void path_2d_init(JSContext *ctx)
{
    JSClassDef def = { "Path2D", p2d_finalizer, p2d_gc_mark };
    static const IdlArgType CTOR[1] = { IDL_STRING_UNLESS_IFACE };
    static const IdlArgType ADD_PATH[2] = { IDL_INTERFACE, IDL_DICT };
    static const IdlArgType ROUND_RECT[5] = { IDL_UNRESTRICTED_DOUBLE, IDL_UNRESTRICTED_DOUBLE, IDL_UNRESTRICTED_DOUBLE,
                                              IDL_UNRESTRICTED_DOUBLE, IDL_ANY };
    int i;

    DCHECK(g_class == 0, "path_2d_init ran twice — §4.12.5.1.7's class is declared once per AGENT");
    JS_NewClassID(JS_GetRuntime(ctx), &g_class);
    JS_NewClass(JS_GetRuntime(ctx), g_class, &def);

    /* `constructor(optional (Path2D or DOMString) path)`. The union is DECLARED: an object of this class
       crosses as itself and everything else is converted to a DOMString, which is exactly §3.2.25's brand
       clause followed by its string one — so `new Path2D(123)` parses the path data "123" (and finds no
       leading moveto) rather than throwing, and the page's own `toString` runs AT the conversion boundary
       rather than from inside a C activation of this file. */
    g_id_ctor = idl_method_id(ctx, CTOR, 1, js_p2d_ctor, 0);
    idl_iface_brand(g_class);
    idl_optional_from(0);

    /* The mixin's own tables answer every position, every arity and every optional cursor, so this loop states
       which interface is being declared and nothing about what CanvasPath IS. */
    for (i = 0; i < CANVAS_PATH_M_COUNT; i++) {
        int opt;

        g_id_m[i] = idl_method_id(ctx, canvas_path_member_types(i), CANVAS_PATH_M_ARGC[i], js_p2d_member, i);
        opt = canvas_path_member_optional_from(i);
        if (opt >= 0) idl_optional_from(opt);
    }

    g_id_add_path = idl_method_id_dict(ctx, ADD_PATH, 2, DOM_MATRIX_INIT_DECL.members, DOM_MATRIX_INIT_DECL.n,
                                       js_p2d_add_path, 0);
    idl_iface_brand(g_class);
    idl_optional_from(1);
    g_id_round_rect = idl_method_id_step(ctx, ROUND_RECT, 5, NULL, 0, &P2D_ROUND_RECT_DECL, 0);
    idl_this_iface(path_2d_is, "Path2D");
    idl_optional_from(4);

    agent_state_class("path_2d", &g_class, "§4.12.5.1.7's Path2D class, and the declaration latch");
    agent_state_id("path_2d", &g_id_ctor, "§4.12.5.1.7's constructor declaration");
    realm_declare_intrinsic(path_2d_install_realm);
}

/* Web IDL §3.7.3's interface prototype object for §4.12.5.1.7 Path2D objects, its §3.7.1 interface object, and
   §3.8's property reference for the one name — for ONE realm.
 */
void path_2d_install_realm(JSContext *ctx)
{
    JSValue proto, prev, ctor, global;

    DCHECK(g_class != 0, "a realm asked for Path2D.prototype before the interface was declared");
    prev = JS_GetClassProto(ctx, g_class);
    DCHECK(JS_IsNull(prev), "path_2d_install_realm ran twice in one realm");
    JS_FreeValue(ctx, prev);

    proto = JS_NewObject(ctx);
    CHECK(!JS_IsException(proto), "Path2D.prototype could not be allocated");
    idl_interface_tag(ctx, proto, "Path2D");
    /* `Path2D includes CanvasPath` — Web IDL §3.7.3 gives a mixin no prototype of its own, so its members are
       placed on the INCLUDER's, which is why flattening them here is the standard's own shape and not this
       engine's shortcut. */
    /* THE NAME IS WRITTEN AS A LITERAL AT EVERY ONE, AND THE LOOP THAT STOOD HERE IS DELETED FOR A MEASURED
       REASON RATHER THAN A STYLISTIC ONE. `engine/idlgen.mjs` is this project's GAP AUDITOR: it reads the real
       `.idl` and diffs it against what each component INSTALLS, by reading the install's name statically. A
       `CANVAS_PATH_M_NAMES[i]` there is a table in ANOTHER FILE, which it reports as an install construct whose
       member name could not be resolved — so it credits none of the nine and lists every one of them as a GAP.
       Measured on the diff that moved these tables: Path2D's row went from ABSENT 2 to ABSENT 11 and the 2D
       context's kept all nine, eighteen rows of a queue naming members that are installed and answering. That
       is §A-COUNT-OVER-SOURCE-TEXT-IS-A-COUNT-OF-A-SPELLING in the ACCUSING direction, in the one instrument a
       coordinator scopes a canvas lane from.
       THE COPY IS NOT FREE TO DISAGREE, WHICH IS WHAT MAKES IT A SPELLING AND NOT A SECOND FACT: the loop below
       asserts every name the MIXIN declares is on this prototype, so a member added to `CANVAS_PATH_M_NAMES`
       and left out here aborts the realm rather than going quietly missing, and the arity, the declared types
       and the body are still the mixin's alone. */
    idl_install_method(ctx, proto, "closePath",        g_id_m[CANVAS_PATH_M_CLOSE_PATH]);
    idl_install_method(ctx, proto, "moveTo",           g_id_m[CANVAS_PATH_M_MOVE_TO]);
    idl_install_method(ctx, proto, "lineTo",           g_id_m[CANVAS_PATH_M_LINE_TO]);
    idl_install_method(ctx, proto, "quadraticCurveTo", g_id_m[CANVAS_PATH_M_QUADRATIC_CURVE_TO]);
    idl_install_method(ctx, proto, "bezierCurveTo",    g_id_m[CANVAS_PATH_M_BEZIER_CURVE_TO]);
    idl_install_method(ctx, proto, "arcTo",            g_id_m[CANVAS_PATH_M_ARC_TO]);
    idl_install_method(ctx, proto, "rect",             g_id_m[CANVAS_PATH_M_RECT]);
    idl_install_method(ctx, proto, "arc",              g_id_m[CANVAS_PATH_M_ARC]);
    idl_install_method(ctx, proto, "ellipse",          g_id_m[CANVAS_PATH_M_ELLIPSE]);
    idl_install_method(ctx, proto, "roundRect",        g_id_round_rect);
    idl_install_method(ctx, proto, "addPath",          g_id_add_path);
#if APICLIENT_DEV
    /* Every name the mixin declares, placed. A loop and therefore a `#if` block: a DCHECK's condition must be
       side-effect-free and these reads allocate — and the cursor is declared INSIDE it, because a declaration
       outside is a variable the release build carries and uses nowhere. */
    {
        int i;

        for (i = 0; i < CANVAS_PATH_M_COUNT; i++) {
            JSValue m = JS_GetPropertyStr(ctx, proto, CANVAS_PATH_M_NAMES[i]);
            bool placed = JS_IsFunction(ctx, m);

            JS_FreeValue(ctx, m);
            DCHECKF(placed, "§4.12.5.1.6 declares `%s` and Path2D.prototype does not carry it — the mixin's "
                            "member list grew and this includer's install did not, which "
                            "core/canvas/canvas_path_members.h says is the one thing a shared list cannot "
                            "prevent by itself", CANVAS_PATH_M_NAMES[i]);
        }
    }
#endif

    global = JS_GetGlobalObject(ctx);
    DCHECK(g_id_ctor >= 0, "Path2D's interface object was built before path_2d_init declared its constructor");
    ctor = idl_step_constructor(ctx, "Path2D", g_id_ctor);
    CHECK(!JS_IsException(ctor), "the Path2D interface object could not be allocated");
    JS_SetConstructor(ctx, ctor, proto);
    idl_define_global_property_reference(ctx, global, "Path2D", ctor);
    JS_FreeValue(ctx, global);

    JS_SetClassProto(ctx, g_class, proto);      /* the realm owns it from here */
}

void path_2d_free(void)
{
    int i;

    /* The prototype is the REALMS' and the pool entries are the agent's. THE CLASS ID COMES BACK TOO, because
       path_2d_init consults it to decide whether it has anything to do — leaving it set would make a second
       agent's Path2D a class registered in a runtime that no longer exists. See core/agent_state.h. */
    g_class = 0;
    g_id_ctor = g_id_add_path = g_id_round_rect = -1;
    for (i = 0; i < CANVAS_PATH_M_COUNT; i++) g_id_m[i] = -1;
}
