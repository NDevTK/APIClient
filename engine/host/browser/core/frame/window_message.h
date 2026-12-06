/* window.postMessage — HTML §9.3.3 "Posting messages", the WINDOW POST MESSAGE STEPS. See window_message.c.
   THE NUMBER WAS §9.4.4 ON EVERY LINE OF THIS HEADER, AND §9.4.4 IS "Message ports" — a whole section away,
   and the one core/events/message_port.c legitimately cites. §9.4 is "Channel messaging"; the window steps are
   in §9.3 "Cross-document messaging". The .c beside this file was corrected and the header was not, which is
   the failure mode a title beside the number exists to make visible: a reader who looked up §9.4.4 from here
   landed in MessagePort's algorithm and found a `postMessage` there to agree with. */
#ifndef ENGINE_HOST_BROWSER_CORE_FRAME_WINDOW_MESSAGE_H
#define ENGINE_HOST_BROWSER_CORE_FRAME_WINDOW_MESSAGE_H
#include <stdint.h>

#include "quickjs.h"

/* THIS COMPONENT'S NAME, spelled once and used for both things a name is used for here: the slots it declares
   to core/agent_state.h and the rows it claims in solver/concolic.c's source registry. The registry's
   give-back is keyed by it, so a declaration and a release naming two different owners is the one way that can
   go wrong — and a literal typed out five times is how it would. */
#define WM_COMPONENT "window_message"

/* The stems of this component's attacker sources, spelled once, each named `<stem>:<16 hex digits>`. A routed
   delivery's data is a source of its own, because two messages are two attacker inputs and a pin on one must
   not decide the other. Its origin is its sending document's (HTML §9.3.3 Posting messages, the window post
   message steps' step 8.2: "Let origin be incumbentSettings's origin"), so every message one document posts
   reads one origin source. A source's display shape is its name in braces, which solver/concolic.c asserts at
   the mint. A
   consumer uses these stems and never a literal of its own. They are `message.*` and not `postMessage.*`
   because the receiver reads them: a handler holds a §9.1 MessageEvent and branches on `event.data` and
   `event.origin`.
   window_message_delivery_sources names the pair for `record` (a routed record's whole text) posted by
   `sender` (the sending document's name) into `data_src`/`origin_src` and declares both rows, the origin as a
   principal, on first sight. `sequence` is the record of the first post of the sequence `record` belongs to
   (a driven listener's posts at every chain position), whose data source names the sequence to the product
   (concolic_declare_source_event); NULL for a routed record, which carries no sequence. */
#define MESSAGE_DATA_SRC     "message.data"
#define MESSAGE_ORIGIN_SRC   "message.origin"
void window_message_delivery_sources(const char *record, const char *sequence, const char *sender, char *data_src,
                                     char *origin_src, size_t cap);
/* The pair's names alone, declaring neither: what a reader states about a delivery not yet made. */
void window_message_delivery_source_names(const char *record, const char *sender, char *data_src, char *origin_src,
                                          size_t cap);
/* A routed record's identity: FNV-1a 64 over its whole text, as 16 hex digits and a NUL. The receiver names a
   delivery's sources by it and the sender its routed-post index record (solver/post_index.h). */
void window_message_record_id(const char *record, char out[17]);
/* Whether `src` is spelled as window_message_delivery_sources names a delivery's data or origin source: the
   prefix, a colon and a record id's sixteen lower-case hex digits. A name read off another instance's recipe is
   asked this before it is installed, since that instance's page declared it and this one's has not yet. */
bool window_message_delivery_source_named(const char *src);

/* Installs `postMessage` on the global and mints this navigable's one WindowProxy. `origin` is this document's
   serialized origin — the value every message this window sends carries as `event.origin`, and the one a
   page's handler checks before trusting `event.data`. */
/* THE AGENT'S HALF: §9.3.3's `postMessage`, declared once and installed on the shared WindowProxy prototype. */
void window_message_init(JSContext *ctx);
/* §9.3.3's postMessage on ONE realm's WindowProxy prototype — declared into core/realm.h's list above. */
void window_message_install_proto(JSContext *ctx);

void window_message_install(JSContext *ctx, JSValueConst global, const char *origin);

/* §9.3.3 STEP 8 FROM ANOTHER INSTANCE — the host routed it here and stamped the sender's origin, which the
   engine may not do for itself. `target_origin` is what the SENDER asked for ("*" or NULL for any); the check
   against it happens at delivery, here, because the target may have navigated since the post.
   THE STEP NUMBER WAS 7, WHICH IS THE SERIALIZE. §9.3.3 has eight top-level steps and only the LAST is the
   queued task ("Queue a global task on the posted message task source given targetWindow"); step 7 is
   StructuredSerializeWithTransfer, which happens in the SENDER at the call and has already happened by the
   time this is reached. Pointing the reader at 7 pointed them at the half this function is the other side of.
   AND THIS IS WHERE STEP 8 IS QUEUED FOR A ROUTED MESSAGE, which is what makes the two branches of
   js_window_post agree rather than differ: the local branch enqueues the delivery task in this instance, and
   the remote branch emits a transport notice whose task is enqueued HERE, in the instance that holds
   targetWindow — which is the event loop step 8 names. Neither branch fires the event at the call. */
void window_message_deliver_remote(JSContext *ctx, const char *record, const char *sender_doc,
                                   const char *sender_origin, const char *target_origin, const uint8_t *bytes,
                                   size_t len, JSValue holders);
/* THE WIRE HALF of the above: take apart the part of a routed `windowproxy.post` record that belongs to this
   file (`<targetOrigin>\t<base64>\t<ports>`, ports `-` or the transferred MessagePorts' wire forms joined by ',')
   and deliver it. The transport's own fields — which instance, whose world —
   are the router's and are already consumed by the time this is called. One reader, beside the writer. */
void window_message_route(JSContext *ctx, const char *record, const char *tail, const char *sender_doc,
                          const char *sender_origin);
void window_message_free(JSRuntime *rt);


#endif
