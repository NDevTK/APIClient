/* MessagePort and MessageChannel — HTML §9.4.2 and §9.4.3. See message_port.c. */
#ifndef ENGINE_HOST_BROWSER_CORE_EVENTS_MESSAGE_PORT_H
#define ENGINE_HOST_BROWSER_CORE_EVENTS_MESSAGE_PORT_H
#include <stdbool.h>

#include "quickjs.h"

void message_port_init(JSContext *ctx);
/* §9.4.2/§9.4.3's two interface prototype objects AND their two §3.8 global property references, for ONE realm
   — declared into core/realm.h's list. ONE entry because Web IDL §3.8 `define the global property references`
   is given "target" and "a realm realm" and its step 1 population is "every interface that is exposed in
   realm": no Document appears in it. Both identifiers are `[Exposed=(Window,Worker)]`, so a WORKER realm owes
   both — and while the interface objects were installed from core/platform.c's per-document column, a worker
   realm, which reaches no platform_document_install, received neither. */
void message_port_install_realm(JSContext *ctx);
/* Agent teardown — core/platform.h's release column. It takes the RUNTIME because everything it gives back is
   the agent's: two class ids, three pool entries, the delivery callee, the per-realm slot, and HTML §8.1.7.2's
   handler-set hook, which this component claimed in core/events/event_target.c and must release before that
   component does. The per-realm prototypes go with their contexts. */
void message_port_free(JSRuntime *rt);

/* IS THIS A MessagePort? MessageEvent's `source` union and its `sequence<MessagePort> ports` both brand-test,
   and a transfer list has to recognise one before it can refuse or move it. */
bool message_port_is(JSValueConst v);

/* The destruction of the Document whose realm is `realm`: each port of that realm that is entangled in the
   running timeline is disentangled, as close() does, except a transferred one, whose entanglement travels with
   its data holder. HTML §7.5.10 "Destroying documents" has no port step, and §9.4.6 "Ports and garbage
   collection" keeps an entangled port alive; Chrome 155.0.8059.84 disentangles the ports instead (measured
   headless: after a srcless <iframe> holding a port entangled with one of its parent's is removed, a message
   posted through the frame's port does not reach the parent's). core/frame/document_lifecycle.c's destroy a
   Document calls it. */
void message_port_document_destroyed(JSContext *realm);

/* §9.4.3's two entangled ports, for a caller that is not the MessageChannel constructor — a transferred port
   pair, and every specification that hands a page one end of a channel it owns the other of. Answers port1
   (owned) and writes port2 (owned) through the out-parameter. */
JSValue message_port_pair(JSContext *ctx, JSValue *port2);

/* The pieces of §9.4.4 an interface that owns a port uses (HTML §10.2.6.3's Worker and §10.2.1.2's
   DedicatedWorkerGlobalScope): a new port in `realm`, its queue disabled (owned); the entangle of two free
   ports; the port's message event target, where its `message` events fire instead of at the port; the enable;
   and the message port post message steps, given postMessage's converted (message, transfer-or-options). */
JSValue message_port_new_in(JSContext *realm);
void message_port_entangle(JSContext *ctx, JSValueConst a, JSValueConst b);
void message_port_set_message_event_target(JSContext *ctx, JSValueConst port, JSValueConst target);
void message_port_enable(JSContext *ctx, JSValueConst port);
JSValue message_port_post_message(JSContext *ctx, JSValueConst port, int argc, JSValueConst *argv);

/* A MessagePort's data holder crossing to another instance (HTML §9.4.4's transfer steps, the holder leaving
   by a routed record): answers its wire form `<pair>:<e|n>:<messages>` (owned), `e` when the holder's
   [[RemotePort]] exists, and the port message queue's untaken messages as ';'-separated base64 examples. The
   kept [[RemotePort]] is entangled with `pair`, whose other end `peer_doc`'s instance receives. */
char *message_port_holder_ship(JSContext *ctx, JSValueConst holder, const char *pair, const char *peer_doc);
/* The receiving half: a data holder (owned) for §9.4.4's transfer-receiving steps, built from a wire form a
   routed record carried from `sender_doc`, whose [[RemotePort]] is the pair's end that document's instance
   kept. */
JSValue message_port_holder_landed(JSContext *ctx, const char *wire, const char *sender_doc);
/* §9.4.4 step 7's task arriving from another instance: `tail` is a routed `messageport.post` record's own
   fields, `<pair>\t<base64>`. The message joins the port message queue of the running timeline's end of
   `pair`, or waits for the port that timeline's transfer-receiving steps will make. Answers how many tasks it
   queued: 1 where that port's queue is enabled, else 0. */
int message_port_route(JSContext *ctx, const char *tail);
/* §9.4.4's disentangle steps arriving from another instance: `tail` is a routed `messageport.close` record's own
   field, `<pair>`. The running timeline's end of `pair` is no longer entangled, and a message routed on the pair
   from here on reaches no port. Queues no task. */
void message_port_route_close(JSContext *ctx, const char *tail);

#endif
