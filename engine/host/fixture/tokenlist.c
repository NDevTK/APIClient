#include "test_forced_rows.h"

/* The rows of the `tokenlist` document. */
static void probes_tokenlist(const char *js, Probe *tab, int *n) {
    /* DOM §7.1's `value` setter: §4.9's plain set rather than the update steps, and the source it carries.
       TWO ROWS, because the two halves fail for different reasons in different components — one is the early
       return belonging to a caller the standard gives none, the other is the concolic value's write — and a
       single marker would report both as one silence. */
    int clsetempty_tt = 1;
    const char *clsetempty_why = NULL;
    fold_row(&clsetempty_tt, &clsetempty_why, !!strstr(js, "\"/api/clsetempty\""),
             "NOT REACHED: the §7.1 `value` setter statement emitted nothing, so this row says nothing about "
             "whether the setter is §4.9's plain set. The assignment itself cannot throw -- the empty string "
             "needs no coercion -- so an absence here is the statements above it having ended the program");
    fold_row(&clsetempty_tt, &clsetempty_why, param_value_is(js, "/api/clsetempty", "v", "created"),
             "§7.1's `value` setter assigned \"\" to an element with NO `class` attribute and created none. The "
             "setter steps are \"set an attribute value for this's element using this's attribute name and the "
             "given value\" and have no early return; §7.1's UPDATE STEPS do, and their step 1 is what returns "
             "for an absent attribute and an empty token set. A shared body gives the setter a guard the "
             "standard does not, so `hasAttribute(\"class\")` reads false where a browser reads true");
    int cltaint_tt = 1;
    const char *cltaint_why = NULL;
    fold_row(&cltaint_tt, &cltaint_why, param_value_is(js, "/api/cltaint", "v", "other"),
             "NOT REACHED: the unknown-input `value` setter statement emitted neither arm, so this row says "
             "nothing about the concolic value. An unknown reaching the setter is converted by token_bytes to "
             "its SHAPE rather than through a raw coercion, so this is not the C-boundary abort -- it is the "
             "statement not having run");
    fold_row(&cltaint_tt, &cltaint_why, param_value_is(js, "/api/cltaint", "v", "fork"),
             "`el.classList.value = <an unknown>` ran and the attribute read back CONCRETE: the comparison was "
             "DECIDED where this flow should have forked, so the attribute's concolic value holds no source "
             "for this write. §7.1's setter writes ONE value and it is the whole of the attribute, so the "
             "attribute's one concolic value is the right shape here -- the mutation family's is not, and "
             "the residual at core/dom/dom_token_list.c's update steps says why. HOW THIS COSTS A FINDING: a "
             "sink fed from the attribute afterwards reports concrete bytes with no source, so no @S search "
             "starts for a breakout that is real");
    /* …AND THE MUTATION FAMILY'S OWN COMPOSITION, IN TWO ROWS, because the two halves run different code in
       one function and a single marker would report both as one silence. `tokenlist-add-taint' is the
       one-token write, where the serialized value IS the argument's shape and the composition has nothing to
       concatenate; `tokenlist-add-taint-joint' is a concrete run FOLLOWED BY the shape, which is the call
       shape that actually reaches the engine's own concatenation. NEITHER GATES THE OTHER and that is a
       refusal rather than an omission: a gate declares that its row's 0 ENTAILS this one's, and the one-token
       path can fail while the composed path works (they share only the frame that calls them), so declaring
       one would assert an implication this fixture cannot establish — which the table's own declaration check
       is right to abort on. Each row's own control rung carries the not-reached reading instead. */
    int cladd_tt = 1;
    const char *cladd_why = NULL;
    fold_row(&cladd_tt, &cladd_why, param_value_is(js, "/api/claddtaint", "v", "flat"),
             "NOT REACHED: the one-token `classList.add(<an unknown>)` statement emitted neither arm, so this "
             "row says nothing about the mutation family's provenance. An unknown reaching `add` is converted "
             "by token_bytes to its SHAPE rather than through a raw coercion, so this is not the C-boundary "
             "abort -- it is the statement not having run");
    fold_row(&cladd_tt, &cladd_why, param_value_is(js, "/api/claddtaint", "v", "lone"),
             "`el.classList.add(<an unknown>)` ran on an element with no `class` attribute and the attribute "
             "read back CONCRETE: the comparison was DECIDED where this flow should have forked, so §7.1's "
             "update steps wrote the argument's shape and no source beside it. The serialized value here is "
             "that ONE argument's bytes, so there is nothing to compose -- the provenance is the source "
             "itself, which makes this the rung that separates `the taint does not reach the write at all' "
             "from `the composition is wrong'. HOW THIS COSTS A FINDING: a sink fed from the attribute "
             "afterwards reports concrete bytes with no source, so no @S search starts for a breakout that "
             "is real");
    int claddj_tt = 1;
    const char *claddj_why = NULL;
    fold_row(&claddj_tt, &claddj_why, param_value_is(js, "/api/claddtaint", "v", "bare"),
             "NOT REACHED: the `setAttribute` + `classList.add(<an unknown>)` pair emitted neither arm, so "
             "this row says nothing about the composition. The statements above it are what did not run");
    fold_row(&claddj_tt, &claddj_why, param_value_is(js, "/api/claddtaint", "v", "pair"),
             "`el.classList.add(<an unknown>)` over an element ALREADY CARRYING a concrete token read back "
             "CONCRETE where the one-token rung above it forked, so the write reached §7.1's update steps and "
             "the COMPOSITION is what did not: the serialized value is a concrete run followed by the "
             "argument's shape, and the provenance of it is that run concatenated with the source through "
             "the interpreter's own `+` (solver/concolic.h's add hook, installed as JSConcolicHooks.add). A "
             "value whose SHAPE is the attribute's bytes and whose IDENTITY names the source is what a sink "
             "reading the whole attribute needs; a concrete read here means it was not minted, or was minted "
             "and refused for a run whose round trip is not faithful");
    const Probe rows[] = {
        /* §7.1's `value` setter, keyed on the control arm for the taint row and on the claim for the other:
           `clsetempty` has ONE arm, so its endpoint IS its claim, while `cltaint` has two and the key names
           the one whose absence means the statement did not run. */
        { "tokenlist-value-creates", clsetempty_tt, "/api/clsetempty", SESS_EXPLORE, clsetempty_why },
        { "tokenlist-value-taint", cltaint_tt, "cltaint?v=other", SESS_EXPLORE, cltaint_why },
        { "tokenlist-add-taint", cladd_tt, "claddtaint?v=flat", SESS_EXPLORE, cladd_why },
        { "tokenlist-add-taint-joint", claddj_tt, "claddtaint?v=bare", SESS_EXPLORE, claddj_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_tokenlist);
