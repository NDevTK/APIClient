#include "test_forced_rows.h"

static void probes_worker(const char *js, Probe *tab, int *n) {
    const char *papa_why = NULL, *pdf_why = NULL, *mod_why = NULL, *err_why = NULL;
    int papa = 1, pdf = 1, mod = 1, err = 1;

    fold_row(&papa, &papa_why, param_undriven_count(js, "/api/wkpapa", "n", "2") > 0,
             "no undriven /api/wkpapa?n=2: the Worker's message never reached the page. Read in order: the blob "
             "script's fetch (run a worker's delivery), the worker agent's program (another-agent-resume-program), "
             "its onmessage on the inside port, and its postMessage back through the outside port");
    fold_row(&papa, &papa_why, param_undriven_count(js, "/api/wkpapa", "c", "2") > 0 &&
                               param_undriven_count(js, "/api/wkpapa", "id", "7") > 0,
             "/api/wkpapa arrived without the parsed cell `2` or the id `7`: the posted object did not survive "
             "StructuredSerialize in one of the two directions");
    fold_row(&pdf, &pdf_why, param_undriven_count(js, "/api/wkpdf", "len", "4") > 0 &&
                             param_undriven_count(js, "/api/wkpdf", "sum", "255") > 0,
             "no undriven /api/wkpdf?len=4&sum=255: the transferred ArrayBuffer did not reach the worker with its "
             "four bytes, or the worker's result did not come back");
    fold_row(&pdf, &pdf_why, param_undriven_count(js, "/api/wkpdf", "det", "true") > 0,
             "/api/wkpdf reports the page's buffer still attached after postMessage(buf, [buf]) — HTML §2.7.8's "
             "transfer steps detach the transferred ArrayBuffer");
    fold_row(&mod, &mod_why, param_undriven_count(js, "/api/wkmod", "v", "s42") > 0,
             "no undriven /api/wkmod?v=s42: the module worker's root did not run with its static import "
             "resolved, or its message posted during evaluation never left the disabled outside port");
    fold_row(&mod, &mod_why, param_undriven_count(js, "/api/wkmod", "v", "a42") > 0,
             "no undriven /api/wkmod?v=a42: the module worker's dynamic import of its chunk on a message did not "
             "settle in the worker's realm, or its answer did not come back");
    fold_row(&err, &err_why, param_undriven_count(js, "/api/wkerr", "v", "fired") > 0,
             "no /api/wkerr: a worker whose script does not parse fired no `error` at its Worker (run a worker's "
             "onComplete step 1)");
    const Probe rows[] = {
        { "worker-papaparse-shape", papa, "/api/wkpapa", SESS_EXPLORE, papa_why },
        { "worker-pdfjs-shape", pdf, "/api/wkpdf", SESS_EXPLORE, pdf_why },
        { "worker-module-imports", mod, "/api/wkmod", SESS_EXPLORE, mod_why },
        { "worker-script-error", err, "/api/wkerr", SESS_EXPLORE, err_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_worker);
