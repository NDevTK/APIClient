/* The number a list item's marker shows. See list_item_ordinal.h. */
#include <limits.h>
#include <string.h>

#include <lexbor/core/base.h>
#include <lexbor/html/html.h>

#include "check.h"
#include "core/css/css_computed_value.h"
#include "core/css/css_display.h"
#include "core/dom/flat_tree.h"
#include "core/html/integer_microsyntax.h"
#include "core/layout/list_item_ordinal.h"

/* Blink's IsListElement. */
static bool lio_is_list(const lxb_dom_node_t *n)
{
    return n->type == LXB_DOM_NODE_TYPE_ELEMENT && n->ns == LXB_NS_HTML &&
           (n->local_name == LXB_TAG_OL || n->local_name == LXB_TAG_UL || n->local_name == LXB_TAG_MENU ||
            n->local_name == LXB_TAG_DIR);
}

/* Blink's EnclosingList; NULL for the document element alone. */
static lxb_dom_element_t *lio_enclosing(lxb_dom_element_t *el)
{
    lxb_dom_node_t *first = flat_tree_parent(lxb_dom_interface_node(el)), *p;

    for (p = first; p != NULL; p = flat_tree_parent(p))
        if (lio_is_list(p)) return lxb_dom_interface_element(p);
    return first != NULL && first->type == LXB_DOM_NODE_TYPE_ELEMENT ? lxb_dom_interface_element(first) : NULL;
}

/* `el`'s attribute `name` by HTML's rules for parsing integers, in the range of an int. */
static bool lio_integer(lxb_dom_element_t *el, const char *name, int *out)
{
    size_t len = 0;
    const lxb_char_t *v = lxb_dom_element_get_attribute(el, (const lxb_char_t *)name, strlen(name), &len);
    HtmlInteger n;

    if (v == NULL || !html_parse_integer((const char *)v, len, &n) || n.overflow || n.value < INT_MIN || n.value > INT_MAX)
        return false;
    *out = (int)n.value;
    return true;
}

static int lio_add(int a, int b)
{
    long long s = (long long)a + b;

    return s > INT_MAX ? INT_MAX : s < INT_MIN ? INT_MIN : (int)s;
}

static ListItemOrdinalList *lio_push(ListItemOrdinals *o, lxb_dom_element_t *list)
{
    ListItemOrdinalList *l;

    if (o->n == o->cap) {
        o->cap = o->cap ? o->cap * 2 : 4;
        o->lists = lexbor_realloc(o->lists, o->cap * sizeof *o->lists);
        CHECK(o->lists != NULL, "list items: OOM entering a list");
    }
    l = &o->lists[o->n++];
    l->list = list;
    l->next_base = 0;
    l->step = 1;
    return l;
}

void list_item_ordinals_enter(ListItemOrdinals *o, lxb_dom_element_t *el)
{
    lxb_dom_node_t *n = lxb_dom_interface_node(el);
    ListItemOrdinalList *l;
    int start;

    DCHECK(o->count_at == NULL, "the counters walk went on inside a reversed list whose items it has not counted");
    if (!lio_is_list(n)) return;
    l = lio_push(o, el);
    if (n->local_name != LXB_TAG_OL) return;
    if (lxb_dom_element_has_attribute(el, (const lxb_char_t *)"reversed", 8)) l->step = -1;
    if (lio_integer(el, "start", &start)) {
        l->next_base = lio_add(start, -l->step);
    } else if (l->step < 0) {
        o->count_at = n;
        o->count = 0;
    }
}

lxb_dom_element_t *list_item_ordinals_uncounted(const ListItemOrdinals *o)
{
    lxb_dom_node_t *root, *n = o->count_at;

    if (n == NULL) return NULL;
    root = lxb_dom_interface_node(o->lists[o->n - 1].list);
    do {
        /* A nested list's items are its own, and a subtree that generates no box holds none. */
        bool skip = n != root && n->type == LXB_DOM_NODE_TYPE_ELEMENT &&
                    (lio_is_list(n) || css_display_is_box(css_computed_display(lxb_dom_interface_element(n)), CSS_KEYWORD_NONE));

        n = flat_tree_next_in(n, root, skip);
    } while (n != NULL && n->type != LXB_DOM_NODE_TYPE_ELEMENT);
    return n != NULL ? lxb_dom_interface_element(n) : NULL;
}

void list_item_ordinals_count(ListItemOrdinals *o, lxb_dom_element_t *el)
{
    CssDisplay d;

    DCHECK(o->count_at != NULL && o->n > 0, "a list's item count went on with no count open");
    if (el == NULL) {   /* the list's end: its first item shows the count */
        o->lists[o->n - 1].next_base = lio_add(o->count, 1);
        o->count_at = NULL;
        return;
    }
    d = css_computed_display(el);
    if (d.kind == CSS_DISPLAY_PAIR && d.list_item) o->count++;
    o->count_at = lxb_dom_interface_node(el);
}

void list_item_ordinals_item(ListItemOrdinals *o, lxb_dom_element_t *el, const int *set, const int *increment)
{
    const lxb_dom_node_t *node = lxb_dom_interface_node(el);
    lxb_dom_element_t *list = lio_enclosing(el);
    ListItemOrdinalList *l = NULL;
    size_t i;
    int value;

    for (i = o->n; i > 0 && l == NULL; i--)
        if (o->lists[i - 1].list == list) l = &o->lists[i - 1];
    if (l == NULL) l = lio_push(o, list);
    if (node->ns == LXB_NS_HTML && node->local_name == LXB_TAG_LI && lio_integer(el, "value", &value)) {
    } else if (set != NULL) {
        value = *set;
    } else {
        value = lio_add(l->next_base, increment != NULL ? *increment : l->step);
    }
    l->next_base = value;
    o->item = el;
    o->value = value;
}

void list_item_ordinals_leave(ListItemOrdinals *o, lxb_dom_element_t *el)
{
    while (o->n > 0 && o->lists[o->n - 1].list == el) o->n--;
}

void list_item_ordinals_free(ListItemOrdinals *o)
{
    lexbor_free(o->lists);
    memset(o, 0, sizeof *o);
}
