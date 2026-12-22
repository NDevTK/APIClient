/* HTML §6.4 Tracking user activation: each Window's last activation timestamp, has history-action activation and
   has sticky activation, the three states asked of them, the notification and the consumptions, and the
   UserActivation interface.

   The values are the realm's record, which no page reaches. A field is written as a property, so the heap delta
   takes it and one arm's consumption is not its sibling's.

   A Window's initial timestamp is a source: whether the person has interacted is unknown, both answers reach code
   worth running, and its example is positive infinity, never activated. What this engine performs is no longer
   unknown: core/input's clicks and keys and an activating picker write a real time, and a consumption writes
   negative infinity. A host with no source overlay starts from plain positive infinity and forks nothing. */
#ifndef ENGINE_HOST_BROWSER_CORE_HTML_USER_ACTIVATION_H
#define ENGINE_HOST_BROWSER_CORE_HTML_USER_ACTIVATION_H

#include <stdbool.h>
#include <stdint.h>

#include "quickjs.h"
#include "quickjs-step.h"

/* Declared once per agent, from html_form_declare. The realm's half declares itself with core/realm.h. */
void user_activation_init(JSContext *ctx);
void user_activation_free(void);

/* Writes the initial values of `ctx`'s Window, whose document the world registry names `doc`: its activation
   unknown, identified by that name. Once per realm, from core/platform.c's document column. */
void user_activation_install_document(JSContext *ctx, uint32_t doc);

/* HTML §6.4.1's three states of `ctx`'s Window. Sticky: the person has interacted with it at least once, which
   no consumption undoes. Transient: within the transient activation duration, and not consumed since.
   History-action: an interaction no history-action-consuming API has spent, with no time limit.

   Each is a request, because a question over an unknown forks (step_fork_run): JS_STEP_FORK, which the caller
   returns and is entered here again, or 0 with *out set. `phase` is a byte of the calling machine's state, zero
   at first and left at zero with every answer; transient asks sticky first and "recently" only of the activated
   arm, so there is no world of "recently but never". Each question needs a stage of its own in the caller: `h`
   remembers one outstanding fork, so two in a stage would ask the first again on every entry. */
int user_activation_sticky_run(JSContext *ctx, JSStepHdr *h, uint8_t *phase, bool *out);
int user_activation_transient_run(JSContext *ctx, JSStepHdr *h, uint8_t *phase, bool *out);
int user_activation_history_action_run(JSContext *ctx, JSStepHdr *h, uint8_t *phase, bool *out);

/* §6.4.2's activation notification steps, given the Document whose realm is `ctx`, which is fully active. The
   caller performs them before it dispatches an activation triggering input event: a trusted keydown whose key
   is not Esc nor a reserved shortcut, a mousedown, a mouse's pointerdown, any other pointer's pointerup, or a
   touchend. They activate this Window, the ancestor navigables' and the same-origin descendant navigables'. */
void user_activation_notify(JSContext *ctx);

/* The notification crossing an instance: the routed record's verb (ua_post_ancestor), and the receiving half,
   given the realm of the ancestor the record names and the fields after its marks (`<child's
   document>\t<activated document>`). It performs step 5 there and step 3's walk from there on. */
#define USER_ACTIVATION_ROUTED_OP "useractivation.notify"
void user_activation_route(JSContext *rctx, const char *tail);

/* §6.4.2's two consumptions, given the Window whose realm is `ctx`, over every navigable of its page. The first
   ends transient activation and leaves sticky; the second ends history-action activation.

   Neither asks a question. Where a Window's sticky activation is unknown, both answers leave it without
   transient activation, so the first writes negative infinity and keeps the unknown. */
void user_activation_consume(JSContext *ctx);

/* Whether a read of `wctx`'s Window's history-action activation would ask the sticky question with no answer
   settled on the running flow, so that its activated arm notifies the Window's close watcher manager at the
   read. Forks nothing. */
bool user_activation_unsettled(JSContext *wctx);
void user_activation_consume_history_action(JSContext *ctx);

/* §6.4.2's writes to a Window made while its realm was deferred, handed to `rctx` once it is built
   (core/frame/window_proxy.c's proxy_realm): the stored timestamp, borrowed (JS_UNDEFINED, the notification's
   unsafe moment, or negative infinity after a consumption), and the byte beside it, as
   window_proxy_deferred_activation reads them. */
void user_activation_adopt(JSContext *rctx, JSValueConst last, uint8_t flags);

/* HTML §6.4.4's UserActivation of this realm's Window, for navigator.userActivation. It is made with the realm,
   so [SameObject] holds and no flow's first read makes it. Owned. */
JSValue user_activation_object(JSContext *ctx);

#endif
