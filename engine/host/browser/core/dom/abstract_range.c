/* DOM §5.2 boundary points, §5.3 AbstractRange, §5.5 StaticRange. See abstract_range.h. */
#include <stdlib.h>
#include <stddef.h>
#include <string.h>

#include "check.h"
#include "quickjs.h"
#include "core/agent_state.h"
#include "core/dom/abstract_range.h"
#include "core/dom/node.h"
#include "core/idl_args.h"
#include "core/realm.h"
#include "solver/c_alloc.h"
#include "solver/cow.h"

static const uint16_t RANGE_BOUNDS_OFF[] = { (uint16_t)offsetof(RangeBounds, start_node),
                                             (uint16_t)offsetof(RangeBounds, end_node) };
const CowRecord RANGE_BOUNDS_REC = { sizeof(RangeBounds), RANGE_BOUNDS_OFF, 2 };

void range_bounds_release(JSRuntime *rt, RangeBounds *b)
{
    JS_FreeValueRT(rt, b->start_node);
    JS_FreeValueRT(rt, b->end_node);
}

void range_bounds_mark(JSRuntime *rt, RangeBounds *b, JS_MarkFunc *mark_func)
{
    JS_MarkValue(rt, b->start_node, mark_func);
    JS_MarkValue(rt, b->end_node, mark_func);
}

/* ---- §5.2 --------------------------------------------------------------------------------------------- */

/* TREE ORDER between two nodes of one tree: −1 if `a` comes first, 0 if they are the same node, +1 otherwise.
   §4.2's "preceding"/"following" are defined by exactly this, and §5.2 step 3 is the only caller that needs it
   — but writing it inline there would be a second tree-order rule beside compareDocumentPosition's.
   IT WALKS UP, NOT ACROSS: the ancestor chains meet at the common ancestor and the answer is the order of the
   two children of it that the chains passed through, which is O(depth + siblings) with no allocation. A walk
   forward from one node is O(tree) and is what a naive "is it following" costs. */
static int tree_order(lxb_dom_node_t *a, lxb_dom_node_t *b)
{
    lxb_dom_node_t *x, *y, *n;
    int da = 0, db = 0;

    if (a == b) return 0;
    for (x = a; x; x = x->parent) da++;
    for (y = b; y; y = y->parent) db++;
    x = a; y = b;
    /* Lift the deeper chain to the other's depth. If the lift LANDS on the other node, that node is an ancestor
       — and a descendant follows its ancestor in tree order. */
    while (da > db) { if (x->parent == b) return BP_AFTER;  x = x->parent; da--; }
    while (db > da) { if (y->parent == a) return BP_BEFORE; y = y->parent; db--; }
    if (x == b) return BP_AFTER;
    if (y == a) return BP_BEFORE;
    while (x->parent != y->parent) {
        x = x->parent;
        y = y->parent;
        DCHECK(x != NULL && y != NULL, "§5.2 compared two nodes that are not in the same tree — the standard "
                                       "asserts they share a root and every caller checks it first");
    }
    /* Same parent now: whichever of the two the sibling list reaches first is the earlier node. */
    for (n = x->prev; n; n = n->prev)
        if (n == y) return BP_AFTER;
    return BP_BEFORE;
}

int boundary_position(lxb_dom_node_t *a, uint32_t ao, lxb_dom_node_t *b, uint32_t bo)
{
    lxb_dom_node_t *child;

    DCHECK(a != NULL && b != NULL, "§5.2 was asked for the position of a boundary point with no node");
    /* STEP 1's assertion. */
    DCHECK(node_root(a) == node_root(b), "§5.2's boundary points are in different trees — every caller checks "
                                         "the roots first, so reaching here means one of them stopped");
    /* STEP 2. */
    if (a == b) return ao == bo ? BP_EQUAL : (ao < bo ? BP_BEFORE : BP_AFTER);
    /* STEP 3 — inverted rather than recursed: the standard states it as a recursion into the swapped pair, and
       the only thing that recursion can answer is the mirror of steps 4-5. */
    if (tree_order(a, b) == BP_AFTER) {
        int r = boundary_position(b, bo, a, ao);
        return r == BP_BEFORE ? BP_AFTER : (r == BP_AFTER ? BP_BEFORE : BP_EQUAL);
    }
    /* STEP 4 — a is an ancestor of b (strictly: step 2 handled equality). */
    if (node_is_inclusive_ancestor(a, b)) {
        child = b;
        while (child->parent != a) {
            child = child->parent;
            DCHECK(child != NULL, "§5.2 step 4 walked past the ancestor it was told it had");
        }
        if (node_index(child) < ao) return BP_AFTER;
    }
    /* STEP 5. */
    return BP_BEFORE;
}

/* ---- §5.3's GETTERS, OVER EITHER INTERFACE -------------------------------------------------------------- */

/* The classes whose instances carry a RangeBounds. Two: §5.5's and §5.6's. */
#define ABSTRACT_RANGE_CLASSES 2
static JSClassID g_bounds_classes[ABSTRACT_RANGE_CLASSES];
static int g_bounds_class_n;
/* ONE SENTENCE PER ENTRY, so a report from core/agent_state.h names the exact cell rather than the array. It
   says WHICH ENTRY and not which interface, because which interface is in which entry is a fact about the
   ORDER OF THE CLAIMS in another file — and a `what` that asserted it would be a claim this file cannot check,
   which is the stale-DFAIL shape written into an assert message. */
static const char *const ABSTRACT_RANGE_CLASS_WHAT[ABSTRACT_RANGE_CLASSES] = {
    "DOM §5.3's walk, entry 0 — the class of the first §5 interface to claim it",
    "DOM §5.3's walk, entry 1 — the class of the second §5 interface to claim it",
};

void abstract_range_claim_class(JSClassID cls)
{
    DCHECK(cls != 0, "a §5 interface claimed class 0");
    CHECK(g_bounds_class_n < ABSTRACT_RANGE_CLASSES,
          "a third §5 range interface claimed a class — AbstractRange's getters walk this list, so one it does "
          "not hold answers `startContainer` for an object that has one");
    g_bounds_classes[g_bounds_class_n++] = cls;
}

static RangeBounds *abstract_range_record(JSValueConst v)
{
    int i;
    for (i = 0; i < g_bounds_class_n; i++) {
        RangeBounds *b = JS_GetOpaque(v, g_bounds_classes[i]);
        if (b) return b;
    }
    return NULL;
}

const RangeBounds *abstract_range_of(JSValueConst v)
{
    return abstract_range_record(v);
}

RangeBounds *abstract_range_of_for_write(JSValueConst v)
{
    RangeBounds *b = abstract_range_record(v);

    /* A flow that moves a range's start must not move it for a sibling. */
    if (b) cow_capture_host_record(v, b, &RANGE_BOUNDS_REC);
    return b;
}

/* magic 0 = startContainer, 1 = startOffset, 2 = endContainer, 3 = endOffset, 4 = collapsed. */
static JSValue js_abstract_range_get(JSContext *ctx, JSValueConst this_val, int magic)
{
    const RangeBounds *b = abstract_range_of(this_val);

    if (!b) return JS_ThrowTypeError(ctx, "not an AbstractRange");
    switch (magic) {
    case 0: return JS_DupValue(ctx, b->start_node);
    case 1: return JS_NewUint32(ctx, b->start_off);
    case 2: return JS_DupValue(ctx, b->end_node);
    case 3: return JS_NewUint32(ctx, b->end_off);
    default:
        DCHECK(magic == 4, "an AbstractRange attribute ran with a magic §5.3 does not declare");
        /* §5.3: "collapsed if its start node is its end node and its start offset is its end offset". */
        return JS_NewBool(ctx, node_of(b->start_node) == node_of(b->end_node) && b->start_off == b->end_off);
    }
}

/* ---- §5.5 StaticRange ----------------------------------------------------------------------------------- */

static JSClassID g_abstract_class, g_static_class;
static int g_id_static_ctor = -1;

/* THE COLLECTOR'S TWO ENTRIES READ NO STATIC THIS COMPONENT'S RELEASE RESETS — core/agent_state.h's rule.
   `abstract_range_free` is reached from range_free and so from element_free, which is on core/platform.h's
   release column, and a collection runs after that whole column: a StaticRange still live at teardown would be
   finalized with `g_static_class` already back at 0, so `JS_GetOpaque(val, 0)` would answer NULL, the record
   and its two counted node references would leak, and the unmarked children would be read by gc_scan as rooted
   from outside the heap. JS_GetAnyOpaque, because the collector dispatched here THROUGH the class. */
static void static_range_finalizer(JSRuntime *rt, JSValue val)
{
    JSClassID id = 0;
    RangeBounds *b = JS_GetAnyOpaque(val, &id);

    (void)id;
    /* NOT `if (!b) return;`. Both mints — static_range_new and js_static_range_ctor — allocate the record and
       JS_SetOpaque it with nothing in between that allocates in the JS heap, so there is no window in which an
       object of §5.5's class exists without one. */
    DCHECK(b != NULL, "a StaticRange was finalized with no bounds record — both of §5.5's mints set the record "
                      "with nothing in between that could collect, so this object was built somewhere else");
    range_bounds_release(rt, b);
    c_free_record(b);
}

static void static_range_gc_mark(JSRuntime *rt, JSValueConst val, JS_MarkFunc *mark_func)
{
    JSClassID id = 0;
    RangeBounds *b = JS_GetAnyOpaque(val, &id);

    (void)id;
    DCHECK(b != NULL, "a StaticRange was marked with no bounds record — its two node wrappers are counted "
                      "references and an unmarked child is read by gc_scan as rooted from outside the heap");
    range_bounds_mark(rt, b, mark_func);
}

bool static_range_is_value(JSContext *ctx, JSValueConst v)
{
    (void)ctx;
    DCHECK(g_static_class != 0, "a StaticRange brand was asked for before abstract_range_init declared the class");
    return JS_IsObject(v) && JS_GetClassID(v) == g_static_class;
}

JSValue static_range_new(JSContext *ctx, JSValueConst snode, uint32_t soff, JSValueConst enode, uint32_t eoff)
{
    JSValue obj, proto = JS_GetClassProto(ctx, g_static_class);
    lxb_dom_node_t *sn = node_of(snode), *en = node_of(enode);
    RangeBounds *b;

    DCHECK(!JS_IsNull(proto), "a StaticRange was built in a realm with no StaticRange.prototype");
    DCHECK(sn != NULL && en != NULL, "§5.5 was asked for a static range at a boundary point that is not a node");
    /* STEP 1, as the assertion it is for a caller that did not get its nodes from the page. */
    DCHECK(sn->type != LXB_DOM_NODE_TYPE_DOCUMENT_TYPE && sn->type != LXB_DOM_NODE_TYPE_ATTRIBUTE &&
           en->type != LXB_DOM_NODE_TYPE_DOCUMENT_TYPE && en->type != LXB_DOM_NODE_TYPE_ATTRIBUTE,
           "§5.5 step 1 refuses a DocumentType or an Attr as a boundary point, and this caller states points "
           "the tree gave it — so reaching here means an algorithm walked into one");
    obj = JS_NewObjectProtoClass(ctx, proto, g_static_class);
    JS_FreeValue(ctx, proto);
    if (JS_IsException(obj)) return obj;
    b = c_alloc_record(sizeof *b);   /* a record the capture opens to a flow's writes (solver/c_alloc.h) */
    b->start_node = JS_DupValue(ctx, snode);
    b->end_node = JS_DupValue(ctx, enode);
    b->start_off = soff;
    b->end_off = eoff;
    JS_SetOpaque(obj, b);
    return obj;
}

/* THE OFFSET A `StaticRangeInit` CARRIES, REFUSED WHERE IT IS UNKNOWN — a MACRO so the abort stamps the
   member's own line, for the reason IDL_DCHECK_MEMBER is one.
   DOM §5.5 Interface StaticRange branches on neither offset. Its constructor has two steps, and the second is
   a pure set: "Set this’s start to (init["startContainer"], init["startOffset"]) and end to
   (init["endContainer"], init["endOffset"])". So an unknown `startOffset` is not a value this body needs a
   NUMBER for — it is a value this body should STORE, and a page that later reads `.startOffset` and branches
   on it should fork there. That makes this a CARRY, and the only thing stopping it is that RangeBounds spells
   its two offsets `uint32_t` because §5.6's live-range adjustment steps do arithmetic on them.
   WITHOUT THE REFUSAL THE COERCION ANSWERS FOR THE MEMBER AND NAMES NO SITE. Web IDL §3.2.17 Dictionary
   types' member loop rewrites a CONCOLIC member's declared type to IDL_ANY before its arm is asked — which is
   what idl_args.h's idl_concolic_rule says for every type it answers IDL_CONCOLIC_CROSSES for, and an
   `unsigned long` is one of them — so
   `new StaticRange({startOffset: <unknown>, …})` reaches this body still wearing the Object
   solver/concolic.c gives it, and JS_ToUint32 funnels it into ECMAScript §7.1.4 ToNumber's concolic arm —
   which aborts in dev naming the value's SHAPE and the PAGE's frames and no C address at all, one message
   shared with every coercion in the engine, and in release throws a TypeError this body used to drop on the
   floor and run past. Refusing here names the member and this file:line; testing the conversion's result is
   what stops a release build placing a zero nothing computed and returning a StaticRange with a live
   exception on the context.
   What the next diff builds: RangeBounds holding `start_off`/`end_off` as JSValues, with §5.6's adjustment
   steps and §5.3's `collapsed` (which compares the two) asking for the number they need at their own sites.
   A StaticRange never joins the live-range list — range_register is range.c's own and only §5.6's
   constructor reaches it — so the arithmetic and the carry do not meet on one object.
   HOW ITS ABSENCE SHOWS: this abort, on any page that builds a StaticRange out of a value it did not itself
   compute. */
#define SR_OFFSET_IS_CARRIED(v, member)                                                                       \
    DCHECKF(!concolic_is(v),                                                                                  \
            "StaticRangeInit's `%s` — declared `required unsigned long %s` by DOM §5.5 Interface StaticRange " \
            "— reached its body as UNKNOWN EXTERNAL INPUT, which Web IDL §3.2.17 Dictionary types' member "    \
            "loop CROSSED as itself before any type arm was asked. §5.5's constructor branches on it nowhere: "\
            "its step 2 SETS the boundary point and nothing more, so this member is owed a CARRY and not a "   \
            "number. This refusal is the INTERMEDIATE state and drops a world the run could have explored — "  \
            "build the carry (RangeBounds holding its two offsets as JSValues, §5.6's adjustment steps and "   \
            "§5.3's `collapsed` comparison each asking for the number at their own site), never a coercion "   \
            "here and never a weakening of this assert", (member), (member))

/* `new StaticRange(init)` — §5.5. */
static JSValue js_static_range_ctor(JSContext *ctx, JSValueConst this_val, int argc, JSValueConst *argv,
                                    int magic)
{
    JSValueConst init = argc > 0 ? argv[0] : JS_UNDEFINED;
    JSValue sc, ec, obj, proto;
    lxb_dom_node_t *sn, *en;
    RangeBounds *b;
    uint32_t so = 0, eo = 0;

    (void)this_val; (void)magic;
    sc = idl_dict_get(ctx, init, "startContainer");
    ec = idl_dict_get(ctx, init, "endContainer");
    sn = node_of(sc);
    en = node_of(ec);
    /* TWO MEMBERS, TWO REFUSALS, because a joint one names neither: `sn == NULL` and `en == NULL` are separate
       facts and the message that fires has to say which container it is about. Both are declared IDL_INTERFACE
       and REQUIRED, so the only shapes that reach here are a branded node and an unknown the §3.2.17 member
       loop crossed past the brand arm — everything else is §3.2.15's TypeError before this body is entered. */
    IDL_DCHECK_MEMBER(sn != NULL, sc, "startContainer",
                      "`required Node startContainer` by DOM §5.5 Interface StaticRange");
    IDL_DCHECK_MEMBER(en != NULL, ec, "endContainer",
                      "`required Node endContainer` by DOM §5.5 Interface StaticRange");
    /* STEP 1. A doctype or an Attr cannot be a boundary point's node. */
    if (sn->type == LXB_DOM_NODE_TYPE_DOCUMENT_TYPE || sn->type == LXB_DOM_NODE_TYPE_ATTRIBUTE ||
        en->type == LXB_DOM_NODE_TYPE_DOCUMENT_TYPE || en->type == LXB_DOM_NODE_TYPE_ATTRIBUTE) {
        JS_FreeValue(ctx, sc);
        JS_FreeValue(ctx, ec);
        return JS_ThrowDOMException(ctx, "InvalidNodeTypeError",
                                    "a StaticRange boundary point cannot be a DocumentType or an Attr");
    }
    {
        JSValue v = idl_dict_get(ctx, init, "startOffset");
        int r;

        SR_OFFSET_IS_CARRIED(v, "startOffset");
        r = JS_ToUint32(ctx, &so, v);
        JS_FreeValue(ctx, v);
        if (r < 0) { JS_FreeValue(ctx, sc); JS_FreeValue(ctx, ec); return JS_EXCEPTION; }
        v = idl_dict_get(ctx, init, "endOffset");
        SR_OFFSET_IS_CARRIED(v, "endOffset");
        r = JS_ToUint32(ctx, &eo, v);
        JS_FreeValue(ctx, v);
        if (r < 0) { JS_FreeValue(ctx, sc); JS_FreeValue(ctx, ec); return JS_EXCEPTION; }
    }
    proto = JS_GetClassProto(ctx, g_static_class);
    DCHECK(!JS_IsNull(proto), "a StaticRange was built in a realm with no StaticRange.prototype");
    obj = JS_NewObjectProtoClass(ctx, proto, g_static_class);
    JS_FreeValue(ctx, proto);
    if (JS_IsException(obj)) { JS_FreeValue(ctx, sc); JS_FreeValue(ctx, ec); return obj; }
    b = c_alloc_record(sizeof *b);   /* a record the capture opens to a flow's writes (solver/c_alloc.h) */
    /* STEP 2. A static range is exactly what it was constructed with — it never tracks the tree, which is the
       whole of what makes it different from §5.6's. */
    b->start_node = sc;
    b->end_node = ec;
    b->start_off = so;
    b->end_off = eo;
    JS_SetOpaque(obj, b);
    return obj;
}

/* §5.5's `StaticRangeInit`, in LEXICOGRAPHIC order — Web IDL §3.2.17 reads a dictionary's members that way and the page
   observes which getter runs first. All four are `required`, which is part of the type. */
static const IdlDictMember STATIC_RANGE_INIT[] = {
    { "endContainer",   IDL_INTERFACE,      true },
    { "endOffset",      IDL_UNSIGNED_LONG,  true },
    { "startContainer", IDL_INTERFACE,      true },
    { "startOffset",    IDL_UNSIGNED_LONG,  true },
};

void abstract_range_init(JSContext *ctx)
{
    JSClassDef ad = { "AbstractRange" };
    JSClassDef sd = { "StaticRange", static_range_finalizer, static_range_gc_mark };
    static const IdlArgType CTOR[1] = { IDL_DICT };
    int k;

    if (g_static_class) return;   /* one AGENT, one class and one set of pool entries */
    JS_NewClassID(JS_GetRuntime(ctx), &g_abstract_class);
    JS_NewClass(JS_GetRuntime(ctx), g_abstract_class, &ad);
    JS_NewClassID(JS_GetRuntime(ctx), &g_static_class);
    JS_NewClass(JS_GetRuntime(ctx), g_static_class, &sd);
    abstract_range_claim_class(g_static_class);

    g_id_static_ctor = idl_method_id_dict(ctx, CTOR, 1, STATIC_RANGE_INIT,
                                          (int)(sizeof(STATIC_RANGE_INIT) / sizeof(STATIC_RANGE_INIT[0])),
                                          js_static_range_ctor, 0);
    idl_iface_brand(node_class_id());

    /* WHAT THIS COMPONENT HOLDS FOR THE AGENT, DECLARED — core/agent_state.h, and its release gave back not
       one of these six. DECLARED UNDER `element`, BECAUSE THE NAME IS THE ROW'S AND NOT THE FILE'S: nothing
       declares this component but range_init and nothing releases it but range_free, which element_free
       reaches — so `element` is the row whose release column these are the inverse of, one level further down
       than core/dom/range.c's own twenty-four.
       §5.3's WALK IS DECLARED AS SLOTS TOO, and it is the one a reader would leave out. `g_bounds_classes` is
       not a cache: it is where §5.5's and §5.6's classes ANSWER FROM, and a stale entry is a class id from a
       dead runtime that abstract_range_of hands to JS_GetOpaque on every getter of the next agent — which
       either answers NULL for a real range or answers a record out of whatever class inherited that number.
       The count beside it is what makes a second claim of the SAME class read as a third interface. */
    agent_state_class("element", &g_abstract_class, "DOM §5.3's AbstractRange class");
    agent_state_class("element", &g_static_class,
                      "DOM §5.5's StaticRange class, and this component's declaration latch");
    agent_state_id("element", &g_id_static_ctor, "DOM §5.5's StaticRange constructor declaration");
    for (k = 0; k < ABSTRACT_RANGE_CLASSES; k++)
        agent_state_class("element", &g_bounds_classes[k], ABSTRACT_RANGE_CLASS_WHAT[k]);
    agent_state_flag("element", &g_bounds_class_n,
                     "DOM §5.3's count of interfaces whose instances carry a RangeBounds");
    realm_declare_intrinsic(abstract_range_install_protos);
}

void abstract_range_install_protos(JSContext *ctx)
{
    JSValue ap, sp, prev;

    DCHECK(g_abstract_class != 0, "a realm asked for AbstractRange.prototype before the interface was declared");
    prev = JS_GetClassProto(ctx, g_abstract_class);
    DCHECK(JS_IsNull(prev), "abstract_range_install_protos ran twice in one realm");
    JS_FreeValue(ctx, prev);

    ap = JS_NewObject(ctx);
    CHECK(!JS_IsException(ap), "AbstractRange.prototype could not be allocated");
    idl_interface_tag(ctx, ap, "AbstractRange");
    /* §5.3's five getters live HERE and nowhere else. Both derived interfaces inherit them, which is what the
       IDL's `StaticRange : AbstractRange` and `Range : AbstractRange` mean — installing them on each derived
       prototype instead would be two implementations of `collapsed`. */
    idl_install_accessor(ctx, ap, "startContainer", js_abstract_range_get, 0, -1);
    idl_install_accessor(ctx, ap, "startOffset",    js_abstract_range_get, 1, -1);
    idl_install_accessor(ctx, ap, "endContainer",   js_abstract_range_get, 2, -1);
    idl_install_accessor(ctx, ap, "endOffset",      js_abstract_range_get, 3, -1);
    idl_install_accessor(ctx, ap, "collapsed",      js_abstract_range_get, 4, -1);
    JS_SetClassProto(ctx, g_abstract_class, ap);

    sp = JS_NewObjectProto(ctx, ap);
    CHECK(!JS_IsException(sp), "StaticRange.prototype could not be allocated");
    idl_interface_tag(ctx, sp, "StaticRange");
    JS_SetClassProto(ctx, g_static_class, sp);
}

JSValue abstract_range_proto(JSContext *ctx)
{
    JSValue proto = JS_GetClassProto(ctx, g_abstract_class);
    DCHECK(!JS_IsNull(proto), "AbstractRange.prototype was asked for in a realm that never ran its install");
    return proto;   /* OWNED */
}

void abstract_range_install(JSContext *ctx, JSValueConst global)
{
    JSValue proto = abstract_range_proto(ctx), sctor;

    /* §5.3 declares no constructor: the interface object exists to be what `instanceof` names. */
    idl_define_global_property_reference(ctx, global, "AbstractRange",
                                         idl_interface_object(ctx, "AbstractRange", proto));
    JS_FreeValue(ctx, proto);

    proto = JS_GetClassProto(ctx, g_static_class);
    DCHECK(!JS_IsNull(proto), "StaticRange was installed in a realm that never ran its prototype install");
    sctor = idl_step_constructor(ctx, "StaticRange", g_id_static_ctor);
    JS_SetConstructor(ctx, sctor, proto);
    idl_interface_object_inherit(ctx, sctor, proto);   /* `interface StaticRange : AbstractRange` */
    JS_FreeValue(ctx, proto);
    idl_define_global_property_reference(ctx, global, "StaticRange", sctor);
}

void abstract_range_free(JSRuntime *rt)
{
    (void)rt;   /* the prototypes are the REALMS' — released with their contexts */
    DCHECK(g_static_class != 0, "§5.5's StaticRange was released in an agent that never declared it");
    /* THE SIX SLOTS ARE NOT GIVEN BACK HERE ANY MORE, and this release frees nothing, so it is now the assert
       above and that fact. They are declared under `element` — this is a sub-component of that row, reached
       from range_free and so from element_free — and element_free's last line undoes the whole row from the
       registry that already holds every one of their addresses and kinds. The enumeration that stood here was
       the same six names written a second time, one function away from the six agent_state_class/_flag/_id
       calls in abstract_range_init, kept in step by whoever remembered; core/agent_state.h's agent_state_undo
       says why that is the defect and not the clerical error it produces.
       WHAT THE ENUMERATION ARGUED IS UNCHANGED AND IS WHY IT COSTS NOTHING TO MOVE. The two CLASSES still go
       back to 0 before the next agent — a class is registered in a RUNTIME, and `g_static_class` is this
       component's latch, so a carried id would make the next abstract_range_init return before re-registering
       EITHER class. What moves is only WHEN, and it moves LATER: §5.3's walk is now emptied after
       element_free's cascade rather than in the middle of it, which is the direction that matters, because
       every entry in it is an id abstract_range_of hands to JS_GetOpaque on every getter and §5.6's
       range_pre_remove DCHECKs that the record it gets back is not NULL. Emptying it here left that walk
       answering NULL for every live range while element_free still had a dozen releases and node_free's
       wrapper walk to run — a guaranteed false `@WHY` for any range still live at teardown, which range.c's
       own comment says is every document.createRange() and every Selection's range. */
    /* AND THE CASCADE REACHED THIS FILE, which is the other half of the paragraph above: the reset is at
       element_free's last line BECAUSE it may not be here, and this is what lets that line put these six
       back without having to know that range_free ran. See core/agent_state.h's agent_state_reached. */
    agent_state_reached("element");
}
