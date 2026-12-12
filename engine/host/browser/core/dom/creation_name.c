/* An element's creation name as text. See creation_name.h. */
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#include "check.h"
#include "core/dom/creation_name.h"
#include "core/dom/shadow_root.h"

char *element_creation_name(const lxb_dom_element_t *el)
{
    const lxb_dom_element_creation_t *c = &el->creation;
    char buf[48];
    char *out;

    switch (c->kind) {
    case LXB_DOM_ELEMENT_CREATION_NONE:
        return NULL;
    case LXB_DOM_ELEMENT_CREATION_PARSE:
        snprintf(buf, sizeof buf, "parse#%u", (unsigned)c->ord);
        break;
    case LXB_DOM_ELEMENT_CREATION_SCRIPT:
        snprintf(buf, sizeof buf, "el@%016llx#%u", (unsigned long long)c->site, (unsigned)c->ord);
        break;
    default:
        DFAIL("an element's creation name is of a kind lexbor's lxb_dom_element_creation_kind_t does not have");
        return NULL;
    }
    DCHECK(c->ord != 0, "an element was named with ordinal 0, which no parse or mint gives");
    out = strdup(buf);
    CHECK(out != NULL, "creation name: OOM spelling an element's name");
    return out;
}

/* A decimal from 1 with no leading zero that fits 32 bits, running to the end of `s`. */
static bool ordinal_well_formed(const char *s)
{
    size_t n = strspn(s, "0123456789");

    return n > 0 && n <= 10 && s[n] == 0 && s[0] != '0' && strtoull(s, NULL, 10) <= 0xffffffffULL;
}

bool element_creation_name_well_formed(const char *s)
{
    if (!strncmp(s, "parse#", 6)) return ordinal_well_formed(s + 6);
    if (strncmp(s, "el@", 3) || strspn(s + 3, "0123456789abcdef") != 16 || s[19] != '#') return false;
    return ordinal_well_formed(s + 20);
}

/* `s`, a well-formed name, as the creation record it names. */
static lxb_dom_element_creation_t creation_of_name(const char *s)
{
    lxb_dom_element_creation_t c = { 0 };

    DCHECK(element_creation_name_well_formed(s), "an element was looked up by a name no creation spells");
    if (!strncmp(s, "parse#", 6)) {
        c.kind = LXB_DOM_ELEMENT_CREATION_PARSE;
        c.ord = (uint32_t)strtoul(s + 6, NULL, 10);
    } else {
        c.kind = LXB_DOM_ELEMENT_CREATION_SCRIPT;
        c.site = strtoull(s + 3, NULL, 16);
        c.ord = (uint32_t)strtoul(s + 20, NULL, 10);
    }
    return c;
}

lxb_dom_element_t *element_by_creation_name(JSContext *ctx, const lxb_dom_node_t *root, const char *name)
{
    const lxb_dom_element_creation_t want = creation_of_name(name);
    /* The trees still to walk: `root`'s, then each shadow root's as its host is passed. Iterative, since a page
       grows the tree's depth. */
    const lxb_dom_node_t **trees = malloc(sizeof *trees);
    size_t n = 1, cap = 1;

    CHECK(trees != NULL, "creation name: OOM walking a tree");
    trees[0] = root;
    while (n > 0) {
        const lxb_dom_node_t *top = trees[--n], *at = top->first_child;

        while (at != NULL) {
            if (at->type == LXB_DOM_NODE_TYPE_ELEMENT) {
                lxb_dom_element_t *el = lxb_dom_interface_element((lxb_dom_node_t *)at);
                const lxb_dom_node_t *shadow = shadow_root_of_element(ctx, el);

                if (el->creation.kind == want.kind && el->creation.ord == want.ord && el->creation.site == want.site) {
                    free(trees);
                    return el;
                }
                if (shadow != NULL) {
                    if (n == cap) {
                        const lxb_dom_node_t **grown = realloc(trees, 2 * cap * sizeof *grown);

                        CHECK(grown != NULL, "creation name: OOM walking a tree");
                        trees = grown;
                        cap *= 2;
                    }
                    trees[n++] = shadow;
                }
            }
            if (at->first_child != NULL) {
                at = at->first_child;
                continue;
            }
            while (at != top && at->next == NULL) at = at->parent;
            at = at == top ? NULL : at->next;
        }
    }
    free(trees);
    return NULL;
}
