/* An element's creation name as text. See creation_name.h. */
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#include "check.h"
#include "core/dom/creation_name.h"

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
