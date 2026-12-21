/* HTML §4.10.5's CHECKEDNESS of an `input` element, its dirty checkedness flag and indeterminateness, and
   §4.10.5.1.16's radio button group, which keeps one member's checkedness true at most. */
#ifndef ENGINE_HOST_BROWSER_CORE_HTML_INPUT_CHECKEDNESS_H
#define ENGINE_HOST_BROWSER_CORE_HTML_INPUT_CHECKEDNESS_H

#include <lexbor/dom/dom.h>
#include <stdbool.h>

#include "quickjs.h"

/* The state, for an `input` of any type. */
bool input_checkedness(const lxb_dom_element_t *el);
bool input_indeterminateness(const lxb_dom_element_t *el);

/* The checkedness part of §4.10.5's reset algorithm: the dirty checkedness flag back to false, and the checkedness
   to whether the element has a `checked` content attribute. */
void input_checkedness_reset(JSContext *ctx, lxb_dom_element_t *el);

/* The moments that change the state or the group beside the IDL attribute: the attribute change steps for `checked`,
   `name`, `form` and `type`; the element becoming connected; its form owner changing; and §4.10.5's cloning steps.
   Each takes any element. */
void input_checkedness_attr_changed(JSContext *ctx, lxb_dom_element_t *el, const char *ns, const char *local,
                                    const char *old_val, const char *val);
void input_checkedness_group_changed(JSContext *ctx, lxb_dom_element_t *el);
void input_checkedness_cloned(JSContext *ctx, lxb_dom_node_t *src, lxb_dom_node_t *copy);

/* §4.10.5's legacy-pre-activation behavior of `el`, an `input` in the Checkbox or Radio Button state: it changes the
   state and returns what the other two need (owned), which JS_UNDEFINED for any other element says it did not run.
   input_checkedness_cancel is the legacy-canceled-activation behavior. */
JSValue input_checkedness_pre_activate(JSContext *ctx, JSValueConst el);
void input_checkedness_cancel(JSContext *ctx, JSValueConst el, JSValueConst pre_state);
/* Whether the activation behavior of the click that left `pre_state` fires `input` and `change`. */
bool input_checkedness_activation_fires(JSContext *ctx, JSValueConst el, JSValueConst pre_state);

/* A walk of the other members of `el`'s radio button group, in tree order. radio_group_begin answers false for an
   element in no group of more than itself; radio_group_next answers NULL at the end; radio_group_end releases it in
   every case. */
typedef struct {
    lxb_dom_element_t *el;
    lxb_dom_node_t *root, *cursor;
    JSValue owner;   /* the element's form owner (owned) */
    const lxb_char_t *name;
    size_t name_len;
} RadioGroupWalk;
bool radio_group_begin(JSContext *ctx, RadioGroupWalk *w, lxb_dom_element_t *el);
lxb_dom_element_t *radio_group_next(JSContext *ctx, RadioGroupWalk *w);
void radio_group_end(JSContext *ctx, RadioGroupWalk *w);

/* `checked` and `indeterminate` of HTMLInputElement: declared once per agent, installed on each realm's prototype. */
void input_checkedness_declare(JSContext *ctx);
void input_checkedness_install(JSContext *ctx, JSValueConst input_proto);
void input_checkedness_free(void);

#endif
