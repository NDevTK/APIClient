/* An algorithm's "If x is an Object" (ECMAScript §6.1.7 The Object Type) asked of a value that may be an unknown
   carrier. A concolic is an Object only as its carrier; the value it stands for takes the types its set states on
   the running flow. So the test partitions those types: no Object among them answers false in every world, only
   Objects answers true, and both is two completions, forked with the example's as the real one. A step machine
   asks this wherever its algorithm tests an argument's type, never JS_IsObject. */

/* The test's completions as a fork numbers them. */
enum { JS_OBJECT_ARM_NOT = 0, JS_OBJECT_ARM_IS = 1 };

/* The completion the unknown `v`'s example reaches, or JS_OUTCOME_REAL_UNSTATED where it holds none. */
static int js_object_test_real(JSContext *ctx, JSValueConst v)
{
    JSValue ex;
    int real;

    if (!js_concolic_held(v)) return JS_OUTCOME_REAL_UNSTATED;
    ex = js_concolic_operand(ctx, v);
    real = JS_IsObject(ex) ? JS_OBJECT_ARM_IS : JS_OBJECT_ARM_NOT;
    JS_FreeValue(ctx, ex);
    return real;
}

/* The test of `v` (borrowed, reachable from the machine's visit while a fork is outstanding) from a step machine:
   0 with the answer in `*is_object`, or the fork's request, after which the driver re-enters the machine at the
   same stage and the stage asks again. `op` names the fork and is the same text on every ask. */
static int js_step_is_object(JSContext *ctx, JSStepHdr *h, JSValueConst v, const char *op, bool *is_object)
{
    const unsigned objects = JS_LANG_TYPE_OBJECT | JS_LANG_TYPE_FUNCTION;
    unsigned ty;
    int arm, r;

    if (!js_value_is_concolic(v)) {
        *is_object = JS_IsObject(v);
        return 0;
    }
    if (!step_fork_pending(h)) {
        ty = g_concolic.lang_types(v);
        DCHECK(ty != 0, "an unknown's type set on the running flow is empty — a flow whose arms excluded every "
                        "type is one the solver should have pruned before this value was read");
        if (!(ty & objects)) { *is_object = false; return 0; }
        if (!(ty & ~objects)) { *is_object = true; return 0; }
    }
    r = step_fork_run(ctx, h, v, op, 2, js_object_test_real(ctx, v), &arm);
    if (r) return r;
    *is_object = arm == JS_OBJECT_ARM_IS;
    return 0;
}
