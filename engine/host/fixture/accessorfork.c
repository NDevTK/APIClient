#include "test_forced_rows.h"

/* The rows of the `accessorfork` document (fixture/accessorfork.h). */
static void probes_accessorfork(const char *js, Probe *tab, int *n) {
    const char *bootfork_why = NULL;
    int bootfork_tt = 1;
    const int bootfork_decided = tf_boot_fork(&bootfork_tt, &bootfork_why);
    /* A ladder, lowest rung first: the record exists, one arm's value is concrete, both are, and each stands once. */
    int getter_url = strstr(js, "\"url\":\"/api/getfork\"") != NULL;
    int getter_concrete = (param_value_is(js, "/api/getfork", "v", "gxADMIN") ||
                           param_value_is(js, "/api/getfork", "v", "gxPUBLIC"));
    int getter_fork = (param_value_is(js, "/api/getfork", "v", "gxADMIN") &&
                       param_value_is(js, "/api/getfork", "v", "gxPUBLIC"));
    int getter_arms = (param_value_count_of(js, "/api/getfork", "v", "gxADMIN") == 1 &&
                       param_value_count_of(js, "/api/getfork", "v", "gxPUBLIC") == 1);
    const char *base_fork_why = NULL;
    int base_fork = 1;
    {
        const int adm   = param_value_count_of(js, "/api/getbase", "v", "gbADMIN");
        const int pub   = param_value_count_of(js, "/api/getbase", "v", "gbPUBLIC");
        const int n     = param_value_count(js, "/api/getbase", "v");
        const int other = n - adm - pub;
        DCHECK(other >= 0,
               "this statement's `v` entries matching the two arm literals OUTNUMBER its entries: "
               "param_value_count and param_value_count_of walk one validValues array with one entry reader, "
               "so the parts cannot exceed the total unless one of them has stopped counting what the other "
               "counts, after which every rung of this ladder is arithmetic over a residue that is not a count");
        fold_row(&base_fork, &base_fork_why, n > 0,
                 "NOT REACHED: `/api/getbase` carries no `v` at all, so the control statement never ran. The "
                 "`getter-*` ladder above cannot be read as being about the accessor OR about the fixture "
                 "until this one does — a control that did not execute isolates nothing");
        fold_row(&base_fork, &base_fork_why, adm || pub,
                 "`/api/getbase` was emitted and its `v` is NEITHER arm's value: this control asks for whole-"
                 "value equality on purpose (a shape could satisfy a laxer test while the claim above could "
                 "not), so a `v` that is some third thing means the statement ran and produced a value this "
                 "row cannot recognise, which is a claim about the fixture and not about the engine");
        fold_row(&base_fork, &base_fork_why, other == 0,
                 "`/api/getbase` carries an arm's literal AND at least one `v` that is neither arm's, so more "
                 "than one thing reached this sink and only some of them are values this row can name. THIS "
                 "IS NOT THE RUNG BELOW: a ternary that was DECIDED emits one arm and nothing else, so a "
                 "third entry says the branch FORKED and a sibling's value never became a literal — a "
                 "concretization failure, which is one mechanism further on than a gate that never forked and "
                 "is fixed somewhere else. Read the unnamed entry itself: `param_value_count` counts it, no "
                 "row prints it, and whether it is a derived display shape or a duplicate of the arm beside "
                 "it is the question that decides which of the two mechanisms this is");
        fold_row(&base_fork, &base_fork_why, !bootfork_decided,
                 "an arm is missing and the branch BOTH of this control's arms come from was DECIDED rather "
                 "than forked — `boot-fork` on this same line carries the diagnosis. This statement forks "
                 "nothing of its own, so it has nothing to add to that finding and is not a second one. "
                 "EXACTLY ONE ARM IS ENTAILED AND NOT ASSUMED: the rung above has established that no entry "
                 "here is anything but an arm's literal, which is what a membership test could not say");
        FORK_ROW(js, &base_fork, &base_fork_why, "/api/getbase", "v",
                 "the rest of the document", "gbADMIN", "gbPUBLIC");
        fold_row(&base_fork, &base_fork_why, adm == 1 && pub == 1,
                 "BOTH arms reached the sink and one of them reached it MORE THAN ONCE: every `v` is an arm's "
                 "literal and the two do not appear once each, so a flow got to this statement some way the "
                 "fixture does not describe. That is a finding rather than a stronger pass, and it is the "
                 "claim `getter-arms` makes about the accessor asked of the control — a control that "
                 "accepts a document its subject's own ladder would refuse isolates nothing");
    }
    const Probe rows[] = {
        { "getter-url", getter_url, "_gx.x", SESS_EXPLORE },
        { "getter-concrete", getter_concrete, "_gx.x", SESS_EXPLORE },
        { "getter-fork", getter_fork, "_gx.x", SESS_EXPLORE },
        { "getter-arms", getter_arms, "_gx.x", SESS_EXPLORE },
        { "base-fork", base_fork, "gbADMIN", SESS_EXPLORE, base_fork_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_accessorfork);
