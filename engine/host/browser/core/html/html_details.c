/* HTML §4.11.1 The details element and §4.11.2 The summary element. See html_details.h. The open state is the
   `open` content attribute, so it is per flow as every attribute is. */
#include <string.h>

#include "check.h"
#include "core/html/html_details.h"

#include "core/dom/attr_list.h"
#include "core/dom/node.h"
#include "core/html/toggle_event_task.h"
#include "core/timing/thread_work.h"
#include "solver/dom_cow.h"

static bool el_is(const lxb_dom_node_t *n, lxb_tag_id_t tag)
{
    return n != NULL && n->type == LXB_DOM_NODE_TYPE_ELEMENT && n->ns == LXB_NS_HTML && n->local_name == tag;
}

static bool details_is_open(lxb_dom_element_t *el)
{
    return dom_attr_get_ns(el, NULL, "open") != NULL;
}

/* The element's name, or NULL where it is absent or empty and the element is in no group of more than itself. */
static const lxb_char_t *details_name(lxb_dom_element_t *el, size_t *len)
{
    lxb_dom_attr_t *a = dom_attr_get_ns(el, NULL, "name");
    const lxb_char_t *v = a ? lxb_dom_attr_value(a, len) : NULL;

    return v && *len ? v : NULL;
}

/* The first other element of `el`'s details name group, in tree order, that is open; NULL for none. */
static lxb_dom_element_t *details_open_group_member(lxb_dom_element_t *el)
{
    lxb_dom_node_t *root = node_root(lxb_dom_interface_node(el)), *n;
    size_t len = 0, nlen = 0;
    const lxb_char_t *name = details_name(el, &len), *v;
    uint64_t walked = 0;

    if (!name) return NULL;
    for (n = root; n; n = node_next_in(n, root)) {
        walked++;
        if (!el_is(n, LXB_TAG_DETAILS) || n == lxb_dom_interface_node(el) ||
            !details_is_open(lxb_dom_interface_element(n)))
            continue;
        v = details_name(lxb_dom_interface_element(n), &nlen);
        if (v && nlen == len && memcmp(v, name, len) == 0) break;
    }
    thread_work_charge(THREAD_WORK_DOM_WALK, walked);
    return n ? lxb_dom_interface_element(n) : NULL;
}

/* "Ensure details exclusivity by closing the given element if needed." */
static void details_close_given(lxb_dom_element_t *el)
{
    if (details_is_open(el) && details_open_group_member(el) != NULL) dom_cow_remove_attribute(el, "open");
}

/* "Queue a details toggle event task" for a change from `was_open`. */
static void details_queue_toggle(JSContext *ctx, lxb_dom_element_t *el, bool was_open)
{
    JSValue w = node_wrap(ctx, lxb_dom_interface_node(el));

    toggle_event_task_queue(ctx, w, TOGGLE_TASK_DETAILS, was_open ? "open" : "closed", was_open ? "closed" : "open",
                            JS_NULL);
    JS_FreeValue(ctx, w);
}

void html_details_attr_changed(JSContext *ctx, lxb_dom_element_t *el, const char *ns, const char *local,
                               const char *old_val, const char *val)
{
    if (!el_is(lxb_dom_interface_node(el), LXB_TAG_DETAILS)) return;
    if (ns != NULL) return;                                                       /* step 1 */
    if (!strcmp(local, "name")) details_close_given(el);                          /* step 2 */
    if (strcmp(local, "open")) return;                                            /* step 3 */
    if ((old_val == NULL) != (val == NULL)) details_queue_toggle(ctx, el, old_val != NULL);   /* step 4 */
    if (old_val == NULL && val != NULL) {
        /* Step 5: "ensure details exclusivity by closing other elements if needed", whose group has one open
           member at most, since each opening closes the one before it. */
        lxb_dom_element_t *other = details_open_group_member(el);

        if (other) dom_cow_remove_attribute(other, "open");
    }
}

void html_details_insertion_steps(JSContext *ctx, lxb_dom_element_t *el)
{
    (void)ctx;
    if (el_is(lxb_dom_interface_node(el), LXB_TAG_DETAILS)) details_close_given(el);
}

void html_details_parser_attributes(JSContext *ctx, lxb_dom_node_t *n)
{
    if (el_is(n, LXB_TAG_DETAILS) && details_is_open(lxb_dom_interface_element(n)))
        details_queue_toggle(ctx, lxb_dom_interface_element(n), false);
}

void html_details_parsed(JSContext *ctx, lxb_dom_node_t *root)
{
    lxb_dom_node_t *n;

    for (n = root; n; n = node_next_in(n, root)) html_details_parser_attributes(ctx, n);
}

bool html_summary_is_for_parent_details(const lxb_dom_node_t *n)
{
    const lxb_dom_node_t *c;

    if (!el_is(n, LXB_TAG_SUMMARY) || !el_is(n->parent, LXB_TAG_DETAILS)) return false;   /* steps 1 to 3 */
    for (c = n->parent->first_child; c && !el_is(c, LXB_TAG_SUMMARY); c = c->next)        /* step 4 */
        ;
    return c == n;
}

/* Whether a click at `target` belongs to a control or a link inside `summary`, on which Chrome 159.0.8154.112 does
   not toggle the details. HTML states no such exception. */
static bool summary_click_is_descendants(const lxb_dom_node_t *summary, const lxb_dom_node_t *target)
{
    static const lxb_tag_id_t CONTROL[] = { LXB_TAG_BUTTON, LXB_TAG_FIELDSET, LXB_TAG_INPUT, LXB_TAG_SELECT,
                                            LXB_TAG_TEXTAREA, LXB_TAG_OUTPUT, LXB_TAG_EMBED, LXB_TAG_LABEL };
    const lxb_dom_node_t *n;
    size_t i;

    for (n = target; n && n != summary; n = n->parent) {
        for (i = 0; i < sizeof CONTROL / sizeof CONTROL[0]; i++)
            if (el_is(n, CONTROL[i])) return true;
        if (el_is(n, LXB_TAG_A) && dom_attr_get_ns(lxb_dom_interface_element((lxb_dom_node_t *)n), NULL, "href"))
            return true;
    }
    return false;
}

void html_details_reveal(lxb_dom_element_t *details)
{
    if (!details_is_open(details)) dom_cow_set_attribute(details, "open", "", 0, JS_UNDEFINED);
}

void html_summary_activate(lxb_dom_node_t *summary, const lxb_dom_node_t *target)
{
    lxb_dom_element_t *details;

    if (!html_summary_is_for_parent_details(summary)) return;                             /* step 1 */
    if (summary_click_is_descendants(summary, target)) return;
    details = lxb_dom_interface_element(summary->parent);                                 /* step 2 */
    if (details_is_open(details)) dom_cow_remove_attribute(details, "open");              /* step 3 */
    else dom_cow_set_attribute(details, "open", "", 0, JS_UNDEFINED);
}
