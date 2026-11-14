/* The seal's names for the root document's nodes — see dom_seal.h. */
#include <stdlib.h>
#include "check.h"
#include "solver/dom_seal.h"

/* `nodes[k - 1]` is the node named k, NULL once it was destroyed; `slots` maps a node's address to its name, by
   open addressing with no deletion, so a lookup is confirmed against `nodes` (a destroyed node's address is
   reused). */
typedef struct { const lxb_dom_node_t *n; uint32_t name; } DomSealSlot;
static lxb_dom_node_t **g_seal_nodes;
static uint32_t g_seal_n;
static DomSealSlot *g_seal_slots;
static uint32_t g_seal_cap;   /* a power of two, at least twice g_seal_n */

static uint32_t dom_seal_home(const lxb_dom_node_t *n)
{
    return (uint32_t)(((uintptr_t)n * 0x9E3779B97F4A7C15ull) >> 17) & (g_seal_cap - 1);
}

void dom_seal_tree(lxb_dom_node_t *root)
{
    uint32_t count = 0, cap_nodes = 0;

    DCHECK(g_seal_n == 0 && g_seal_nodes == NULL, "the root document's tree was sealed twice in one session — its "
                                                  "names are the first seal's");
    DCHECK(root != NULL, "the seal was handed no root document");
    for (lxb_dom_node_t *n = root; n != NULL;) {
        if (count == cap_nodes) {
            cap_nodes = cap_nodes ? cap_nodes * 2 : 256;
            g_seal_nodes = realloc(g_seal_nodes, sizeof *g_seal_nodes * cap_nodes);
            CHECK(g_seal_nodes != NULL, "OOM naming the sealed document's nodes");
        }
        g_seal_nodes[count++] = n;
        if (n->first_child != NULL) { n = n->first_child; continue; }
        while (n != root && n->next == NULL) n = n->parent;
        n = n == root ? NULL : n->next;
    }
    g_seal_n = count;
    for (g_seal_cap = 256; g_seal_cap < count * 2; g_seal_cap *= 2) ;
    g_seal_slots = calloc(g_seal_cap, sizeof *g_seal_slots);
    CHECK(g_seal_slots != NULL, "OOM indexing the sealed document's nodes");
    for (uint32_t k = 0; k < count; k++) {
        uint32_t h = dom_seal_home(g_seal_nodes[k]);
        while (g_seal_slots[h].n) {
            DCHECK(g_seal_slots[h].n != g_seal_nodes[k], "the sealed tree reached one node twice in tree order");
            h = (h + 1) & (g_seal_cap - 1);
        }
        g_seal_slots[h] = (DomSealSlot){ g_seal_nodes[k], k + 1 };
    }
}

uint32_t dom_seal_name(const lxb_dom_node_t *n)
{
    if (!g_seal_cap || !n) return 0;
    for (uint32_t h = dom_seal_home(n); g_seal_slots[h].n; h = (h + 1) & (g_seal_cap - 1))
        if (g_seal_slots[h].n == n)
            return g_seal_nodes[g_seal_slots[h].name - 1] == n ? g_seal_slots[h].name : 0;
    return 0;
}

lxb_dom_node_t *dom_seal_node(uint32_t name)
{
    return name >= 1 && name <= g_seal_n ? g_seal_nodes[name - 1] : NULL;
}

void dom_seal_forget(const lxb_dom_node_t *n)
{
    uint32_t name = dom_seal_name(n);

    if (name) g_seal_nodes[name - 1] = NULL;
}

void dom_seal_free(void)
{
    free(g_seal_nodes);
    free(g_seal_slots);
    g_seal_nodes = NULL;
    g_seal_slots = NULL;
    g_seal_n = g_seal_cap = 0;
}
