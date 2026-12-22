/* MessageEvent (HTML §9.1 The MessageEvent interface). See message_event.c. */
#ifndef ENGINE_HOST_BROWSER_CORE_EVENTS_MESSAGE_EVENT_H
#define ENGINE_HOST_BROWSER_CORE_EVENTS_MESSAGE_EVENT_H
#include <stdbool.h>

#include "quickjs.h"

void message_event_init(JSContext *ctx);
/* Gives back what the agent holds; the prototypes go with their realms. Called by event_free. */
void message_event_free(JSRuntime *rt);

/* `MessageEvent.prototype` of this realm. Owned. */
JSValue message_event_proto(JSContext *ctx);
/* This realm's prototype and interface object, in a Window's realm and in a worker's (Web IDL §3.7, §3.8). */
void message_event_install_realm(JSContext *ctx);

/* Whether `v` is a MessageEvent: the brand of the members. */
bool message_event_is(JSContext *ctx, JSValueConst v);

/* A trusted event the user agent fires, which neither bubbles nor is cancelable. The arguments are HTML §9.1's
   attributes in its order, borrowed: `origin` and `last_event_id` are strings, or unknown (a cross-origin
   sender's origin, an event stream's id); `source` is null, a Window or a MessagePort; `ports` is an Array, as
   from message_event_ports_of, or JS_UNDEFINED for none. Owned; JS_EXCEPTION with the throw live.

   Named residual. Not covered: `data` of a messageerror, whose value is the IDL's null (HTML §9.3.3, §9.4.4)
   and for which the callers pass JS_UNDEFINED. Next diff builds: JS_NULL at those three calls
   (window_message.c, message_port.c, broadcast_channel.c). Absence shows as: `e.data === null` answering false
   in a messageerror listener. */
JSValue message_event_new(JSContext *ctx, const char *type, JSValueConst data, JSValueConst origin,
                          JSValueConst last_event_id, JSValueConst source, JSValueConst ports);

/* HTML §9.3.3's and §9.4.4's newPorts: the MessagePorts of [[TransferredValues]], in order. A transferred
   ArrayBuffer is delivered in the data and is left out. A new owned Array, which message_event_new freezes. */
JSValue message_event_ports_of(JSContext *ctx, JSValueConst transferred);

#endif
