#include "test_forced_rows.h"

/* The rows of the `mathnumber` document (fixture/mathnumber.h), one a statement of the page's. */
static void probes_mathnumber(const char *js, Probe *tab, int *n) {
    static const char *const R[][2] = {
        { "l0", "calc(3)%7C60px%7C30px%7C30" },
        { "l1", "var(--l)%7C28.5714px%7C14.2857px%7C14" },
        { "l2", "calc(1.42857)%7C28.5714px%7C14.2857px%7C14" },
        { "l3", "calc(-1)%7C0px%7C0px%7C0" },
        { "l4", "calc(0)%7C0px%7C0px%7C0" },
        { "l5", "calc(1.5)%7C30px%7C15px%7C15" },
        { "l6", "calc(1em%20%2F%2010px)%7C40px%7C20px%7C20" },
        { "l7", "calc(2em)%7C40px%7C40px%7C40" },
        { "l8", "calc(50%25%20%2B%2010px)%7C20px%7C20px%7C20" },
        { "l9", "calc(1.2)%7C24px%7C12px%7C12" },
        { "l10", "%7Cnormal%7Cnormal%7C11" },
        { "l11", "sign(1em%20-%201px)%7C20px%7C10px%7C10" },
        { "l12", "calc(var(--z)%20*%201)%7C40px%7C20px%7C20" },
        { "l13", "1.5%7C30px%7C15px%7C15" },
        { "l14", "calc(1.5em)%7C30px%7C30px%7C30" },
        { "p0", "z-index%3A%20calc(3)%3B%7C3" },
        { "p1", "z-index%3A%20calc(var(--z)%20*%20-1)%3B%7C-2" },
        { "p2", "z-index%3A%20calc(1.5)%3B%7C2" },
        { "p3", "z-index%3A%20calc(2.5)%3B%7C3" },
        { "p4", "order%3A%20calc(-2)%3B%7C-2" },
        { "p5", "flex-grow%3A%20calc(0.5)%3B%7C0.5" },
        { "p6", "flex-grow%3A%20calc(-1)%3B%7C0" },
        { "p7", "flex-shrink%3A%20calc(var(--z)%20%2F%204)%3B%7C0.5" },
        { "p8", "opacity%3A%20calc(0.75)%3B%7C0.75" },
        { "p9", "opacity%3A%20calc(25%25)%3B%7C0.25" },
        { "p10", "tab-size%3A%20calc(4)%3B%7C4" },
        { "p11", "tab-size%3A%20calc(4px)%3B%7C4px" },
        { "p12", "font-weight%3A%20calc(700)%3B%7C700" },
        { "p13", "column-count%3A%20calc(2)%3B%7C2" },
        { "p14", "flex%3A%20calc(2)%201%200px%3B%7C2%201%200px" },
        { "p15", "animation-iteration-count%3A%20calc(2)%3B%7C2" },
        { "p16", "-webkit-line-clamp%3A%20calc(2)%3B%7C2" },
        { "p17", "fill-opacity%3A%20calc(0.5)%3B%7C0.5" },
        { "p18", "aspect-ratio%3A%20calc(1.77778)%20%2F%201%3B%7C1.77778%20%2F%201" },
        { "p19", "aspect-ratio%3A%20calc(16)%20%2F%20calc(9)%3B%7C16%20%2F%209" },
        { "p20", "font-size%3A%20calc(1em%20*%20var(--l))%3B%7C22.8571px" },
        { "p21", "grid-row-start%3A%20calc(2)%3B%7C2" },
        { "p22", "grid-column%3A%20span%20calc(2)%20%2F%204%3B%7Cspan%202%20%2F%204" },
        { "p23", "letter-spacing%3A%20calc(0.1em)%3B%7C2px" },
        { "p24", "scale%3A%20calc(0.5)%3B%7C0.5" },
        { "p25", "font-stretch%3A%20calc(75%25)%3B%7C75%25" },
        { "p26", "transition-duration%3A%20calc(0.5s)%3B%7C0.5s" },
    };
    static char name[COUNTOF(R)][32], addr[COUNTOF(R)][32];
    Probe rows[COUNTOF(R)];

    for (size_t i = 0; i < COUNTOF(R); i++) {
        const char *w = NULL;
        int t = 1;

        snprintf(name[i], sizeof name[i], "mathnumber-%s", R[i][0]);
        snprintf(addr[i], sizeof addr[i], "/api/mnb/%s", R[i][0]);
        fold_row(&t, &w, param_value_only_undriven(js, addr[i], "v", R[i][1]), "a math function of a number is read or computed otherwise than Chrome does");
        rows[i] = (Probe){ name[i], t, "/api/mnb/", SESS_EXPLORE, w };
    }
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_mathnumber);
