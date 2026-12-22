/* UIEvent (UI Events §3.2.1 Interface UIEvent) and the two dictionaries its subclasses share. See ui_event.c. */
#ifndef ENGINE_HOST_BROWSER_CORE_EVENTS_UI_EVENT_H
#define ENGINE_HOST_BROWSER_CORE_EVENTS_UI_EVENT_H
#include <stdbool.h>
#include <stdint.h>

#include "quickjs.h"
#include "core/idl_args.h"
/* window_proxy_is_window, which UI_EVENT_INIT_MEMBERS names */
#include "core/frame/window_proxy.h"

void ui_event_init(JSContext *ctx);            /* the slot key and the declarations, once per agent */
void ui_event_install_protos(JSContext *ctx);  /* Web IDL §3.7: this realm's prototype and interface object */
/* Gives back what the agent holds; the prototypes go with their realms. Called by event_free. */
void ui_event_free(JSRuntime *rt);
/* `UIEvent.prototype` of this realm, which MouseEvent and KeyboardEvent inherit. Owned. */
JSValue ui_event_proto(JSContext *ctx);

/* DOM §2.5 create an event, using UIEvent: every attribute at its un-initialized value. For DOM §4.5's
   createEvent. Owned. */
JSValue ui_event_new(JSContext *ctx);

/* The Event and UIEvent halves of an event of an interface that inherits this one (DOM §2.5). `init` is the
   converted dictionary, or JS_UNDEFINED for un-initialized values, and `proto` is consumed. Owned; JS_EXCEPTION
   with the throw live. */
JSValue ui_event_new_derived(JSContext *ctx, JSValue proto, JSValueConst type, JSValueConst init, bool trusted);

/* Whether `v` is a UIEvent or of an interface that inherits it. */
bool ui_event_is(JSContext *ctx, JSValueConst v);

/* The realm of the event's `view`, out of which CSSOM View §10 answers pageX and pageY, or NULL for a null
   view, which says that the event has no Window. A child navigable's viewport and scroll offset are its own, so
   the reader's realm is never the answer. Borrowed. */
JSContext *ui_event_view_realm(JSContext *ctx, JSValueConst ev);

/* The steps the three legacy initializers begin with: DOM §2.2's initialize, then `view`, which is consumed and
   which the declaration has branded. False when the event is being dispatched, and then the caller writes
   nothing of its own either. */
bool ui_event_reinit(JSContext *ctx, JSValueConst ev, JSValueConst type, bool bubbles, bool cancelable,
                     JSValue view);

/* `detail`, for the initializers with a detailArg. initKeyboardEvent has none and leaves the value alone (UI
   Events §6.1.2). */
void ui_event_set_detail(JSContext *ctx, JSValueConst ev, int32_t detail);
/* UI Events §7.1.1's `which`, whose value the interface below UIEvent gives: a MouseEvent's button plus one and a
   KeyboardEvent's keyCode, as Chrome 159.0.8154.112 does, and 0 on every other UIEvent. `which` is consumed. */
void ui_event_set_which(JSContext *ctx, JSValueConst ev, JSValue which);

/* Sets or clears one modifier: a legacy initializer states each of its four either way. */
void ui_event_set_modifier_state(JSContext *ctx, JSValueConst ev, const char *name, bool on);

/* The key modifier state (Pointer Events 4 §11.2.2, UI Events §3.5.3): whether `name` is active, and
   getModifierState's body for MouseEvent and KeyboardEvent, whose caller has checked its own receiver. */
bool    ui_event_modifier_state(JSContext *ctx, JSValueConst ev, const char *name);
/* Writes `ev`'s `detail` and key modifier state onto `init`, a converted dictionary (idl_slots_new), as the members
   that initialize them. */
void    ui_event_state_to_init(JSContext *ctx, JSValueConst ev, JSValueConst init);
/* Writes the held modifiers and locks of a person's act (`held`, ENGINE_KEY_* bits) onto `init`, a converted
   dictionary, as the EventModifierInit members that initialize them. */
void    ui_event_init_held(JSContext *ctx, JSValueConst init, uint32_t held);
JSValue ui_event_get_modifier_state(JSContext *ctx, JSValueConst ev, JSValueConst key_arg);

/* The two shared levels of the dictionaries, spliced into each derived list in Web IDL §3.2.17's read order: a
   member's level is its depth of inheritance, and an inheriting dictionary puts its own at level 3.
   sourceCapabilities is branded by the class each declaration names with idl_iface_brand, `view` by the
   predicate on its row, since a Window is a realm's global or a WindowProxy. UI Events §7.1.2's
   `which` is no member: Chrome 159.0.8154.112's UIEventInit has none and never reads it. */
#define UI_EVENT_INIT_MEMBERS                                                                             \
    { "bubbles", IDL_BOOLEAN }, { "cancelable", IDL_BOOLEAN }, { "composed", IDL_BOOLEAN },                \
    { "detail", IDL_LONG, false, NULL, 1 },                                                               \
    { "sourceCapabilities", IDL_INTERFACE_NULLABLE, false, NULL, 1, NULL, IDL_DEFAULT_NULL },             \
    { "view", IDL_INTERFACE_NULLABLE, false, NULL, 1, NULL, IDL_DEFAULT_NULL,                             \
      .iface_is = window_proxy_is_window, .iface_name = "Window" }
/* UI Events §3.5.3 Event Modifier Initializers */
#define EVENT_MODIFIER_INIT_MEMBERS                                                                   \
    { "altKey", IDL_BOOLEAN, false, NULL, 2 }, { "ctrlKey", IDL_BOOLEAN, false, NULL, 2 },            \
    { "metaKey", IDL_BOOLEAN, false, NULL, 2 },                                                       \
    { "modifierAltGraph", IDL_BOOLEAN, false, NULL, 2 },                                              \
    { "modifierCapsLock", IDL_BOOLEAN, false, NULL, 2 },                                              \
    { "modifierFn", IDL_BOOLEAN, false, NULL, 2 },                                                    \
    { "modifierFnLock", IDL_BOOLEAN, false, NULL, 2 },                                                \
    { "modifierHyper", IDL_BOOLEAN, false, NULL, 2 },                                                 \
    { "modifierNumLock", IDL_BOOLEAN, false, NULL, 2 },                                               \
    { "modifierScrollLock", IDL_BOOLEAN, false, NULL, 2 },                                            \
    { "modifierSuper", IDL_BOOLEAN, false, NULL, 2 },                                                 \
    { "modifierSymbol", IDL_BOOLEAN, false, NULL, 2 },                                                \
    { "modifierSymbolLock", IDL_BOOLEAN, false, NULL, 2 },                                            \
    { "shiftKey", IDL_BOOLEAN, false, NULL, 2 }

/* A converted numeric member as a C scalar, 0 when absent, for a caller that computes with it. Runs no page
   code. An unknown cannot be a scalar: the read refuses it. */
int32_t  ui_event_dict_i32(JSContext *ctx, JSValueConst init, const char *name);
uint32_t ui_event_dict_u32(JSContext *ctx, JSValueConst init, const char *name);
double   ui_event_dict_f64(JSContext *ctx, JSValueConst init, const char *name);

/* A converted numeric member as a value, for a caller that stores it: a Number, or an unknown derived from the
   page's input, which then forks where the page compares it. `uninitialized` is the attribute's value for an
   absent member; it is consumed. Owned. A macro, so a refusal names the reader's site. */
JSValue  ui_event_dict_num_at(JSContext *ctx, JSValueConst init, const char *name, JSValue uninitialized,
                              const char *file, int line);
#define ui_event_dict_num(ctx, init, name, uninitialized) \
    ui_event_dict_num_at((ctx), (init), (name), (uninitialized), __FILE__, __LINE__)

#endif
