#include "test_forced_rows.h"

/* The rows of the `operation` document (fixture/operation.h). */
static void probes_operation(const char *js, Probe *tab, int *n) {
    static const struct { const char *stated, *why; } OPERATION[] = {
        { "\"operations\":[{\"member\":\"operationName\",\"value\":\"oprA\"}]", "a GraphQL operationName is not stated" },
        { "\"operations\":[{\"member\":\"operationName\",\"value\":\"oprA\"},{\"member\":\"operationName\",\"value\":\"oprB\"}]",
          "a batch does not state both its operations" },
        { "\"operations\":[{\"member\":\"query\",\"value\":\"oprC\"}]", "a GraphQL document's own operation is not stated" },
        { "\"operations\":[{\"member\":\"sha256Hash\",\"value\":\"oprhash\"}]", "a persisted query's hash is not stated" },
        { "\"operations\":[{\"member\":\"method\",\"value\":\"opr_rpc\"}]", "a JSON-RPC method is not stated" },
    };
    const char *why = NULL;
    int ok = 1;

    /* Each operation's name is in this document's one record of it. */
    for (size_t i = 0; i < COUNTOF(OPERATION); i++)
        fold_row(&ok, &why, strstr(js, OPERATION[i].stated) != NULL, OPERATION[i].why);
    fold_row(&ok, &why, strstr(js, "\"operations\":[{\"member\":\"operationName\",\"value\":\"oprGet\"}]") != NULL,
             "a GET's operationName is not stated");
    /* Seven records: A, B, the batch of the two, C, the hash, the method and the GET. A drive of oprSend over an argument
       of its own is an eighth, at the address's own endpoint. */
    fold_row(&ok, &why, strstr(js, "\"kind\":\"group\",\"asks\":8,\"paid\":7,") != NULL ||
                            strstr(js, "\"kind\":\"group\",\"asks\":7,\"paid\":6,") != NULL,
             "six operations did not earn six points, or a batch of two known ones earned one");
    const Probe rows[] = { { "operation", ok, "/opr/", SESS_EXPLORE, why } };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_operation);
