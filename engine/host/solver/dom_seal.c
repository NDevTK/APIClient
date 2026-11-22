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

/* The born names the same way: `g_born_nodes[k - 1]` is the node named DOM_SEAL_BORN + k, NULL once destroyed;
   `g_born_used` counts the slots ever filled since the last rehash, stale ones included, so the table is rebuilt
   from the live names before it is half full. */
static lxb_dom_node_t **g_born_nodes;
static uint32_t g_born_n, g_born_nodes_cap;
static DomSealSlot *g_born_slots;
static uint32_t g_born_cap, g_born_used;

static uint32_t dom_seal_hash(const lxb_dom_node_t *n, uint32_t cap)
{
    return (uint32_t)(((uintptr_t)n * 0x9E3779B97F4A7C15ull) >> 17) & (cap - 1);
}
static uint32_t dom_seal_home(const lxb_dom_node_t *n) { return dom_seal_hash(n, g_seal_cap); }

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
    CHECK(count < DOM_SEAL_BORN, "the sealed document holds more nodes than a seal name holds");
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

/* `n`'s born name, 0 for none: a slot is confirmed against the live names, since a slot outlives its name. */
static uint32_t dom_seal_born_name(const lxb_dom_node_t *n)
{
    if (!g_born_cap) return 0;
    for (uint32_t h = dom_seal_hash(n, g_born_cap); g_born_slots[h].n; h = (h + 1) & (g_born_cap - 1)) {
        uint32_t k = g_born_slots[h].name;

        if (g_born_slots[h].n == n && k <= g_born_n && g_born_nodes[k - 1] == n) return DOM_SEAL_BORN + k;
    }
    return 0;
}

uint32_t dom_seal_name(const lxb_dom_node_t *n)
{
    if (!n) return 0;
    for (uint32_t h = g_seal_cap ? dom_seal_home(n) : 0; g_seal_cap && g_seal_slots[h].n; h = (h + 1) & (g_seal_cap - 1))
        if (g_seal_slots[h].n == n)
            return g_seal_nodes[g_seal_slots[h].name - 1] == n ? g_seal_slots[h].name : 0;
    return dom_seal_born_name(n);
}

lxb_dom_node_t *dom_seal_node(uint32_t name)
{
    if (name > DOM_SEAL_BORN) return name - DOM_SEAL_BORN <= g_born_n ? g_born_nodes[name - DOM_SEAL_BORN - 1] : NULL;
    return name >= 1 && name <= g_seal_n ? g_seal_nodes[name - 1] : NULL;
}

static void dom_seal_born_slot(const lxb_dom_node_t *n, uint32_t k)
{
    uint32_t h = dom_seal_hash(n, g_born_cap);

    while (g_born_slots[h].n) h = (h + 1) & (g_born_cap - 1);
    g_born_slots[h] = (DomSealSlot){ n, k };
    g_born_used++;
}

uint32_t dom_seal_born(const lxb_dom_node_t *n)
{
    DCHECK(n != NULL && dom_seal_name(n) == 0, "a born name was given to no node, or to a node a name names");
    CHECK(g_born_n < UINT32_MAX - DOM_SEAL_BORN, "a park document describes more nodes than a born name holds");
    if (g_born_n == g_born_nodes_cap) {
        g_born_nodes_cap = g_born_nodes_cap ? g_born_nodes_cap * 2 : 256;
        g_born_nodes = realloc(g_born_nodes, sizeof *g_born_nodes * g_born_nodes_cap);
        CHECK(g_born_nodes != NULL, "OOM naming a node a park document describes");
    }
    g_born_nodes[g_born_n++] = (lxb_dom_node_t *)(uintptr_t)n;
    if ((g_born_used + 1) * 2 > g_born_cap) {
        uint32_t cap = 256;

        while (cap < (g_born_n + 1) * 4) cap *= 2;
        free(g_born_slots);
        g_born_slots = calloc(cap, sizeof *g_born_slots);
        CHECK(g_born_slots != NULL, "OOM indexing the nodes a park document describes");
        g_born_cap = cap;
        g_born_used = 0;
        for (uint32_t k = 1; k < g_born_n; k++)
            if (g_born_nodes[k - 1]) dom_seal_born_slot(g_born_nodes[k - 1], k);
    }
    dom_seal_born_slot(n, g_born_n);
    return DOM_SEAL_BORN + g_born_n;
}

uint32_t dom_seal_born_count(void) { return g_born_n; }

void dom_seal_born_truncate(uint32_t count)
{
    DCHECK(count <= g_born_n, "born names were taken back to a count above the names given");
    g_born_n = count;
}

void dom_seal_forget(const lxb_dom_node_t *n)
{
    uint32_t name = dom_seal_name(n);

    if (name > DOM_SEAL_BORN) g_born_nodes[name - DOM_SEAL_BORN - 1] = NULL;
    else if (name) g_seal_nodes[name - 1] = NULL;
}

void dom_seal_free(void)
{
    free(g_seal_nodes);
    free(g_seal_slots);
    free(g_born_nodes);
    free(g_born_slots);
    g_seal_nodes = NULL;
    g_seal_slots = NULL;
    g_born_nodes = NULL;
    g_born_slots = NULL;
    g_seal_n = g_seal_cap = 0;
    g_born_n = g_born_nodes_cap = g_born_cap = g_born_used = 0;
}
