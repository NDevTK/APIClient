#include "test_forced_rows.h"

/* The rows of the `operands` document (fixture/operands.h). */
static void probes_operands(const char *js, Probe *tab, int *n) {
    int faw_handler = param_value_only_all(js, "/api/faw", "v", "fawREJ");
    int faw_depth = param_value_only_all(js, "/api/faw", "after", "21");
    int rest_args = (param_value_only_all(js, "/api/rest", "n", "3") &&
                     param_value_only_all(js, "/api/rest", "t", "object"));
    int rest_loop = (param_value_count(js, "/api/rest", "e") == 2);
    int con_threw = param_value_only_all(js, "/api/conshape", "c", "threw");
    int con_s_one = (param_value_count(js, "/api/conshape", "s") == 1);
    int con_shape = param_value_only_all(js, "/api/conshape", "s", "12");
    const Probe rows[] = {
        { "faw-handler", faw_handler, "fawREJ", SESS_EXPLORE },
        { "faw-depth", faw_depth, "fawREJ", SESS_EXPLORE },
        { "rest-args", rest_args, "_fr.length", SESS_EXPLORE },
        { "rest-loop", rest_loop, "_fr.length", SESS_EXPLORE },
        { "con-threw", con_threw, "_CShape", SESS_EXPLORE },
        { "con-s-one", con_s_one, "_CShape", SESS_EXPLORE },
        { "con-shape", con_shape, "_CShape", SESS_EXPLORE },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_operands);
