#include "test_forced_rows.h"

/* The rows of the `maskimage` document (fixture/maskimage.h), one a statement of the page's. */
static void probes_maskimage(const char *js, Probe *tab, int *n) {
    static const char *const R[][2] = {
        { "marks", "00f%200f0%7C00f%200f0%7C00f%200f0%200f0%200f0%7C00f%200f0%2000f%200f0%7C0f0%2000f%200f0%7C00f%20"
          "0f0%7C0f0%2000f%7C00f%200f0%7C00f%200f0%7C00f%200f0%200f0%200f0%7C0f0%200f0%2000f%200f0%7C00f%20"
          "00f%2000f%200f0%7C00f%200f0%7C00f%2000f%7C078%7C0c3%7Cf00%200f0%200f0%2000f%7C00f%7C00f%200f0%7C"
          "0f0%7C0c3%200f0%7Cf00%200f0%200f0%200f0%7Cf00%200f0%200f0%7C00f%200f0%7Cfff%20000%200f0%7C00f%20"
          "0f0%7Cf00%200f0%20f00%7C00f%200f0%2000f%2000f" },
        { "values", "mask-image%3A%20none%2C%20url(%22https%3A%2F%2Fx.test%2Fa%22)%3B%23none%2C%20url(%22https%3A%2F%"
          "2Fx.test%2Fa%22)%7Cmask-position%3A%200px%20center%3B%230px%2050%25%7Cmask-position%3A%20right%2"
          "03px%20bottom%204px%3B%23calc(100%25%20-%203px)%20calc(100%25%20-%204px)%7Cmask-size%3A%2010px%2"
          "0auto%3B%2310px%20auto%7Cmask-size%3A%20auto%3B%23auto%7C%23auto%7Cmask-repeat%3A%20repeat-x%3B%"
          "23repeat-x%7Cmask-repeat%3A%20space%3B%23space%7C%23border-box%7Cmask-clip%3A%20no-clip%3B%23no-"
          "clip%7Cmask-composite%3A%20add%2C%20exclude%3B%23add%7Cmask-mode%3A%20luminance%3B%23luminance%7"
          "Cmask-composite%3A%20source-in%3B%23source-in%7Cmask-composite%3A%20xor%3B%23xor%7Cmask-clip%3A%"
          "20content%3B%23content-box%7Cmask-image%3A%20linear-gradient(red%2C%20blue)%3B%23linear-gradient"
          "(rgb(255%2C%200%2C%200)%2C%20rgb(0%2C%200%2C%20255))%7Cmask%3A%20none%3B%23none%7Cmask%3A%20url("
          "%22https%3A%2F%2Fx.test%2Fa%22)%20center%20center%20%2F%20cover%3B%23url(%22https%3A%2F%2Fx.test"
          "%2Fa%22)%2050%25%2050%25%20%2F%20cover%7Cmask%3A%20url(%22https%3A%2F%2Fx.test%2Fa%22)%20content"
          "-box%20no-clip%3B%23url(%22https%3A%2F%2Fx.test%2Fa%22)%20content-box%20no-clip%7Cmask%3A%20url("
          "%22https%3A%2F%2Fx.test%2Fa%22)%3B%23url(%22https%3A%2F%2Fx.test%2Fa%22)%7Cmask%3A%20url(%22http"
          "s%3A%2F%2Fx.test%2Fa%22)%20intersect%20alpha%2C%20url(%22https%3A%2F%2Fx.test%2Fb%22)%3B%23url(%"
          "22https%3A%2F%2Fx.test%2Fa%22)%20intersect%20alpha%2C%20url(%22https%3A%2F%2Fx.test%2Fb%22)%7Cma"
          "sk%3A%20url(%22https%3A%2F%2Fx.test%2Fa%22)%200px%200px%20%2F%2010px%2010px%20repeat-x%20luminan"
          "ce%3B%23url(%22https%3A%2F%2Fx.test%2Fa%22)%200px%200px%20%2F%2010px%2010px%20repeat-x%20luminan"
          "ce%7C%23none%7Cmask%3A%20url(%22https%3A%2F%2Fx.test%2Fa%22)%20view-box%3B%23url(%22https%3A%2F%"
          "2Fx.test%2Fa%22)%20view-box%7Cmask%3A%20no-repeat%3B%23no-repeat%7Cmask%3A%20inherit%3B%23none%7"
          "Cmask%3A%20url(%22https%3A%2F%2Fx.test%2Fa%22)%20center%20center%20%2F%2020px%20auto%20no-repeat"
          "%3B%23url(%22https%3A%2F%2Fx.test%2Fa%22)%2050%25%2050%25%20%2F%2020px%20auto%20no-repeat%7Cback"
          "ground-size%3A%20auto%3B%23auto%7Cbackground-size%3A%2010px%20auto%3B%2310px%20auto%7Cbackground"
          "-repeat%3A%20repeat-y%3B%23repeat-y" },
        { "parts", "mask%3A%20url(%22a%22)%200%25%200%25%20%2F%203px%20auto%3B%7Cborder-box%7Curl(%22a%22)%200%25%20"
          "0%25%20%2F%203px%20auto%7Cnone%2Cnone%2Cborder-box%2Cmatch-source" },
    };
    static char name[COUNTOF(R)][24], addr[COUNTOF(R)][24];
    Probe rows[COUNTOF(R)];

    for (size_t i = 0; i < COUNTOF(R); i++) {
        const char *w = NULL;
        int t = 1;

        snprintf(name[i], sizeof name[i], "msk-%s", R[i][0]);
        snprintf(addr[i], sizeof addr[i], "/api/msk/%s", R[i][0]);
        fold_row(&t, &w, param_value_only_undriven(js, addr[i], "v", R[i][1]), "a masked box, or a mask's value, is not Chrome's");
        rows[i] = (Probe){ name[i], t, "/api/msk/", SESS_EXPLORE, w };
    }
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_maskimage);
