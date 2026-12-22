/* HTML §4.4.5 The ol element's and §4.4.8 The li element's ordinal value, the number a list item's marker shows, as
 * Blink's ListItemOrdinal under its own name gives it to every box that is a list item. An item counts on from the one
 * before it in its enclosing list (the nearest `ol`, `ul`, `menu` or `dir` ancestor, or its parent where there is none):
 * an `li`'s `value` states it, and css-lists-3 §4's `counter-set` and `counter-increment` of `list-item` set and step it.
 * Chrome 159.0.8154.112's marker reads this and not the `list-item` counter, which ignores `li[value]`.
 *
 * It is state of the counters walk (core/layout/counters_attachment_context.c), which enters and leaves the elements in
 * box-tree order, so an item's number costs one step. A reversed list without a `start` begins at its item count, which
 * the walk takes one descendant at a time when it enters the list. */
#ifndef ENGINE_HOST_BROWSER_CORE_LAYOUT_LIST_ITEM_ORDINAL_H
#define ENGINE_HOST_BROWSER_CORE_LAYOUT_LIST_ITEM_ORDINAL_H

#include <stdbool.h>
#include <stddef.h>

#include <lexbor/dom/dom.h>

typedef struct {
    lxb_dom_element_t *list;   /* the enclosing list, an ancestor of where the walk stands */
    int  next_base;            /* what the next item steps from */
    int  step;                 /* 1, or -1 in a reversed `ol` */
} ListItemOrdinalList;

typedef struct {
    ListItemOrdinalList *lists;   /* the enclosing lists the walk is in, innermost last; owned */
    size_t n, cap;
    lxb_dom_element_t *item;      /* the list item entered last, and its number */
    int value;
    lxb_dom_node_t *count_at;     /* the last descendant of the innermost list counted, NULL while none is counted */
    int count;
} ListItemOrdinals;

void list_item_ordinals_free(ListItemOrdinals *o);

/* The walk enters element `el`, whether or not it generates a box: a list becomes the innermost. */
void list_item_ordinals_enter(ListItemOrdinals *o, lxb_dom_element_t *el);
/* …enters list item `el`, whose `counter-set` of `list-item` is `*set` (NULL for none) and whose `counter-increment` of it
   is `*increment` (NULL for none). */
void list_item_ordinals_item(ListItemOrdinals *o, lxb_dom_element_t *el, const int *set, const int *increment);
/* …and leaves `el`. */
void list_item_ordinals_leave(ListItemOrdinals *o, lxb_dom_element_t *el);

/* The next descendant a count begun by list_item_ordinals_enter takes, whose style the walk asks before it hands it back;
   NULL when no count is open. */
lxb_dom_element_t *list_item_ordinals_uncounted(const ListItemOrdinals *o);
void list_item_ordinals_count(ListItemOrdinals *o, lxb_dom_element_t *el);

#endif
