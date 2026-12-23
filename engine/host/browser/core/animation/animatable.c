/* Web Animations Level 1 §6.8 and §6.10's getAnimations(). See animatable.h. */
#include <stdbool.h>
#include <stdint.h>

#include "check.h"
#include "quickjs.h"
#include "core/agent_state.h"
#include "core/animation/animatable.h"
#include "core/animation/animation.h"
#include "core/animation/animation_holder.h"
#include "core/animation/css_transitions.h"
#include "core/animation/css_animations.h"
#include "core/animation/document_animations.h"
#include "core/animation/keyframe_effect.h"
#include "core/animation/style_change_event.h"
#include "core/dom/document.h"
#include "core/dom/element.h"
#include "core/dom/node.h"
#include "core/dom/shadow_root.h"
#include "core/idl_args.h"

static int g_id_element = -1, g_id_root = -1;
static uint32_t an_len(JSContext *ctx, JSValueConst arr)
{
    JSValue len = JS_GetPropertyStr(ctx, arr, "length");
    uint32_t n = 0;

    JS_ToUint32(ctx, &n, len);
    JS_FreeValue(ctx, len);
    return n;
}

/* Is the animation's associated effect's target `root` or below it (an inclusive descendant when `inclusive`,
   §4.6.7's two definitions)? A subtree has the pseudo-elements that generate boxes. */
static bool targets_within(JSContext *ctx, JSValueConst animation, lxb_dom_node_t *root, bool inclusive,
                           bool subtree)
{
    JSValue slots = animation_slots(ctx, animation), fx = JS_GetPropertyStr(ctx, slots, "effect"), t, of;
    lxb_dom_node_t *n;
    bool within = false, pseudo;

    JS_FreeValue(ctx, slots);
    if (!JS_IsObject(fx)) { JS_FreeValue(ctx, fx); return false; }
    t = JS_GetPropertyStr(ctx, fx, "target");
    of = JS_GetPropertyStr(ctx, fx, "pseudo");
    JS_FreeValue(ctx, fx);
    n = node_of(t);
    pseudo = JS_IsString(of);
    if (pseudo) {
        JSValue holder = animation_holder_for(ctx, t, of, false);

        if (!JS_IsObject(holder) || !css_transitions_found_rendered(ctx, holder)) n = NULL;
        JS_FreeValue(ctx, holder);
    }
    JS_FreeValue(ctx, of);
    JS_FreeValue(ctx, t);
    if (n == NULL) return false;
    if (n == root) within = inclusive && (!pseudo || subtree);
    else if (subtree)
        for (n = n->parent; n != NULL && !within; n = n->parent) within = n == root;
    return within;
}

/* §4.6.7's relevant animations for `root`, sorted by §5.4.2's composite order (an insertion sort, so stable).
   Named residual: this pass over the Document's animations runs in one activation. The next diff takes it into the
   machine's own stage, an animation per item, with a merge sort over the answer. Its absence shows as a
   getAnimations() on a document holding thousands of animations retiring more than a work quantum at its end. */
static JSValue relevant_animations(JSContext *ctx, lxb_dom_node_t *root, bool inclusive, bool subtree)
{
    JSValue all = document_animations_all(ctx), out = JS_NewArray(ctx);
    uint32_t i, j, n = an_len(ctx, all), m = 0;

    CHECK(!JS_IsException(out), "getAnimations' answer could not be allocated");
    for (i = 0; i < n; i++) {
        JSValue a = JS_GetPropertyUint32(ctx, all, i);

        if (!targets_within(ctx, a, root, inclusive, subtree) || !animation_relevant(ctx, a)) {
            JS_FreeValue(ctx, a);
            continue;
        }
        for (j = m++; j > 0; j--) {
            JSValue prev = JS_GetPropertyUint32(ctx, out, j - 1);

            if (animation_composite_order(ctx, prev, a) <= 0) { JS_FreeValue(ctx, prev); break; }
            JS_DefinePropertyValueUint32(ctx, out, j, prev, JS_PROP_C_W_E);
        }
        JS_DefinePropertyValueUint32(ctx, out, j, a, JS_PROP_C_W_E);
    }
    JS_FreeValue(ctx, all);
    return out;
}

/* §6.8 and §6.10's getAnimations() as one step machine: the style change event over the target's Document
   (core/animation/style_change_event.h), then the relevant animations. */
#define GA_STAGES(X) \
    X(GA_WALK, "Web Animations §6.8 getAnimations() / §6.10 getAnimations() (the style change event over the " \
               "target's Document under a resting drive, then the relevant animations in composite order)")
enum { IDL_STEP_STAGE_BASE(GA_STAGES) GA_STAGES(JS_STEP_STAGE_ENUM) };
static const char *const GA_STEPS[] = { GA_STAGES(JS_STEP_STAGE_LABEL) NULL };

typedef struct {
    StyleChangeWalk *walk;   /* the style change event's walk, a cache; NULL before the first activation */
} GaState;

static void ga_visit(JSContext *ctx, void *st, JSStepVisit *v)
{
    GaState *s = st;

    v->cache(ctx, (void **)&s->walk, style_change_walk_destroy);
}

enum { GA_ELEMENT = 0, GA_ROOT = 1 };

static int js_get_animations_step(JSContext *ctx, JSStepHdr *hdr, void *st, int argc, JSValueConst *argv,
                                  JSValue cb_result, JSValue *presult, JSValue **out_cb, int *out_argc)
{
    GaState *s = st;
    bool root_form = idl_step_magic(hdr) == GA_ROOT, self = !root_form, subtree = root_form;
    lxb_dom_node_t *target = node_of(hdr->this_val);
    int rc;

    (void)cb_result; (void)out_cb; (void)out_argc;
    STEP_DISPATCH(GA_STAGES, hdr->stage, hdr->def->algorithm, JS_STEP_ABRUPT);

    STEP_ARM(GA_WALK);
    if (root_form) {
        if (target == NULL || (target->type != LXB_DOM_NODE_TYPE_DOCUMENT && !shadow_root_is(target))) {
            JS_ThrowTypeError(ctx, "'getAnimations' called on an object that is not a Document or ShadowRoot");
            return JS_STEP_ABRUPT;
        }
    } else {
        DCHECK(target != NULL && target->type == LXB_DOM_NODE_TYPE_ELEMENT,
               "Element.getAnimations ran on a receiver the declaration's brand did not refuse");
        subtree = idl_dict_bool(ctx, argc > 0 ? argv[0] : JS_UNDEFINED, "subtree");
    }
    rc = style_change_event_run_for(ctx, hdr, &s->walk, target);
    if (rc) return rc;
    *presult = relevant_animations(ctx, target, self, subtree);
    return JS_STEP_DONE;
}

static const IdlStepDecl GA_DECL = {
    js_get_animations_step, sizeof(GaState), ga_visit, NULL,
    "Web Animations §6.8 getAnimations() / §6.10 getAnimations()", GA_STEPS
};

void animatable_install_element_members(JSContext *ctx, JSValueConst element_proto)
{
    DCHECK(g_id_element >= 0, "Element.getAnimations was installed before Web Animations was declared");
    keyframe_effect_install_element_members(ctx, element_proto);
    idl_install_method(ctx, element_proto, "getAnimations", g_id_element);
}

void animatable_install_document_or_shadow_root_members(JSContext *ctx, JSValueConst proto)
{
    DCHECK(g_id_root >= 0, "DocumentOrShadowRoot.getAnimations was installed before Web Animations was declared");
    idl_install_method(ctx, proto, "getAnimations", g_id_root);
}

void animatable_init(JSContext *ctx)
{
    static const IdlArgType ARGS[1] = { IDL_DICT };
    /* GetAnimationsOptions' `boolean subtree = false`. §6.8 has a `pseudoElement` beside it, which Chrome 159.0.8154.112 does not
       read. */
    static const IdlDictMember OPTIONS[] = {
        { "subtree", IDL_BOOLEAN, false, NULL, 0, NULL, IDL_DEFAULT_FALSE },
    };

    DCHECK(g_id_element < 0, "animatable_init ran twice — §6.8's member is declared once per agent");
    g_id_element = idl_method_id_step(ctx, ARGS, 1, OPTIONS, 1, &GA_DECL, GA_ELEMENT);
    idl_optional_from(0);   /* `optional GetAnimationsOptions options = {}` */
    idl_this_iface(element_is, "Element");
    g_id_root = idl_method_id_step(ctx, NULL, 0, NULL, 0, &GA_DECL, GA_ROOT);
    agent_state_id("animation", &g_id_element, "Web Animations §6.8 Element.getAnimations declaration");
    agent_state_id("animation", &g_id_root, "Web Animations §6.10 DocumentOrShadowRoot.getAnimations declaration");
}

void animatable_free(void)
{
    agent_state_reached("animation");   /* animation_free undoes the row's slots, these included */
}
