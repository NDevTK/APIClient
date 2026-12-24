#include "test_forced_rows.h"

/* The rows of the `typetag` document (fixture/typetag.h). */
static void probes_typetag(const char *js, Probe *tab, int *n) {
    const char *num_why = NULL, *str_why = NULL, *arm_why = NULL;
    int num_tt = 1, str_tt = 1, arm_tt = 1;

    fold_row(&num_tt, &num_why, param_value_count_of(js, "/api/ty-time", "tag", "%5Bobject%20Number%5D") > 0,
             "the tag of a Number no byte fixes is not [object Number]");
    fold_row(&num_tt, &num_why, emitted_record_has(js, "/api/ty-int", "\"provenance\":\"derived\""),
             "the page's own run did not find the time it read to be an integer");
    fold_row(&str_tt, &str_why, emitted_record_has(js, "/api/ty-str", "\"door\":\"fetch\""),
             "NOT REACHED: no flow asked the tag of get()'s found arm");
    fold_row(&str_tt, &str_why, !strstr(js, "\"/api/ty-strno\""), "a String was a Number, or had another type's tag");
    fold_row(&arm_tt, &arm_why, emitted_record_has(js, "/api/ty-arr", "\"door\":\"fetch\"") &&
                                    emitted_record_has(js, "/api/ty-num", "\"door\":\"fetch\"") &&
                                    emitted_record_has(js, "/api/ty-rest", "\"door\":\"fetch\""),
             "the tag of a parsed value lost one of its arms");
    fold_row(&arm_tt, &arm_why, param_value_count_of(js, "/api/ty-num", "is", "string") == 0,
             "a value whose tag is a Number's was a String");
    fold_row(&arm_tt, &arm_why, !strstr(js, "\"/api/ty-numno\""), "a value whose tag is no Number's was a Number");
    fold_row(&arm_tt, &arm_why, param_value_count_of(js, "/api/ty-yes", "is", "number") > 0,
             "NOT REACHED: no flow found the parsed value to be an integer");
    fold_row(&arm_tt, &arm_why, param_value_count_of(js, "/api/ty-yes", "is", "other") == 0,
             "a value that is an integer was no Number");
    fold_row(&str_tt, &str_why, emitted_record_has(js, "/api/ty-is", "{\"source\":\"{location.search}[v]\",\"class\":\"exact\"}") &&
                                    emitted_record_has(js, "/api/ty-isnot", "\"door\":\"fetch\""),
             "Object.is over an unknown String lost an arm, or did not fix the String it holds for");
    fold_row(&num_tt, &num_why, emitted_record_has(js, "/api/ty-right", "\"provenance\":\"derived\""),
             "the page's own run found the time it read to be NaN, a buffer's view or no value of itself");
    const Probe rows[] = {
        { "type-tag-number", num_tt, "/api/ty-int", SESS_EXPLORE, num_why },
        { "type-tag-string", str_tt, "/api/ty-str", SESS_EXPLORE, str_why },
        { "type-tag-arms", arm_tt, "/api/ty-num", SESS_EXPLORE, arm_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_typetag);
