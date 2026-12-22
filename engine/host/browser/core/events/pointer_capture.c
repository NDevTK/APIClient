/* Pointer Events 4 §4 Extensions to the Element interface: hasPointerCapture. See pointer_capture.h. */
#include <stdbool.h>

#include <lexbor/dom/dom.h>

#include "check.h"
#include "quickjs.h"
#include "core/dom/element.h"
#include "core/events/pointer_capture.h"
#include "core/agent_state.h"
#include "core/idl_args.h"

/* hasPointerCapture's declaration, once per agent */
static int g_id_has_capture = -1;

/* False for every pointerId, since no algorithm here sets a pending pointer capture target override (Pointer
   Events 4 §4). The answer does not depend on the argument, so an unknown one is never made concrete.

   Named residual. Not covered: setPointerCapture and releasePointerCapture, and with them the override (Pointer
   Events 4 §8.2, §8.3, §8.5) and its promotion by process pending pointer capture (Pointer Events 4 §3.1.3.2).
   The person's click (core/input/mouse_event_manager.c) dispatches a pointerdown with pointerId 1, and a drag
   library's handler calls setPointerCapture first. In Chrome 159 the mouse is an active pointer throughout:
   setPointerCapture(1) never throws a NotFoundError and any other id does. A capture taken in pointerdown fires
   gotpointercapture and then pointerup, mouseup, lostpointercapture and click at the capturing element. Next
   diff builds: both members, the override in the flow's state, and those targets in the click. Absence shows
   as: a TypeError from a pointerdown handler of a clicked element. */
static JSValue js_pc_has_capture(JSContext *ctx, JSValueConst this_val, int argc, JSValueConst *argv, int magic)
{
    lxb_dom_element_t *el;
    (void)argv;
    (void)magic;

    DCHECK(argc >= 1, "Pointer Events 4 §4 \"Extensions to the Element interface\" declares `boolean "
                      "hasPointerCapture ( long pointerId )` — one REQUIRED position — and Web IDL §3.6 "
                      "\"Overload resolution algorithm\" refuses a shorter call in the prologue, so this body "
                      "is only ever entered with it");
    el = element_of_value(this_val);
    DCHECK(el != NULL, "hasPointerCapture ran on a receiver `element_is` admitted and `element_of_value` does "
                       "not — one interface answered two ways about what an Element is, and the declaration's "
                       "own brand test is the half that was supposed to have settled it");
    (void)el;
    return JS_FALSE;
}

void pointer_capture_init(JSContext *ctx)
{
    /* The conversion is Web IDL §3.2.4.5's `long`, and a value derived from unknown input reaches the body. */
    static const IdlArgType PC_1LONG[1] = { IDL_LONG };

    DCHECK(g_id_has_capture < 0,
           "pointer_capture_init ran twice — Pointer Events 4 §4's member is declared once per AGENT, and a "
           "second declaration would leave two ids for one member with the first's pool entry unreachable");
    g_id_has_capture = idl_method_id(ctx, PC_1LONG, 1, js_pc_has_capture, 0);
    /* The id indexes core/idl_args.c's member pool, which is emptied with the agent. It is declared under
       `element`, the row whose release resets it. */
    agent_state_id("element", &g_id_has_capture,
                   "Pointer Events 4 §4's `hasPointerCapture` pool entry");
    /* Web IDL §3.7.7: the receiver must be an Element. */
    idl_this_iface(element_is, "Element");
}

void pointer_capture_install(JSContext *ctx, JSValueConst proto)
{
    DCHECK(g_id_has_capture >= 0,
           "Pointer Events 4 §4's member was installed in a realm before pointer_capture_init declared it — "
           "the component declares once per agent and installs from the cached id");
    idl_install_method(ctx, proto, "hasPointerCapture", g_id_has_capture);
    /* The other two members are left out until they are built (js_pc_has_capture's residual): a page tests for
       them by name. */
}

/* Frees nothing: element_free resets the slot. It claims that the release reached this file, which
   agent_state_undo asks of every file that declares under the row (core/agent_state.h). */
void pointer_capture_free(void)
{
    agent_state_reached("element");
}
