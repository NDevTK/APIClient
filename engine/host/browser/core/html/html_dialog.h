/* HTML §4.11.4 "The dialog element". See html_dialog.c. */
#ifndef ENGINE_HOST_BROWSER_CORE_HTML_HTML_DIALOG_H
#define ENGINE_HOST_BROWSER_CORE_HTML_HTML_DIALOG_H

#include <stdbool.h>

#include <lexbor/dom/dom.h>

#include "quickjs.h"
#include "quickjs-step.h"

/* Declare once per agent, before the install; install on each realm's HTMLDialogElement.prototype, which
   html_element.c makes; free with the agent. */
void html_dialog_declare(JSContext *ctx);
void html_dialog_install(JSContext *ctx, JSValueConst dialog_proto);
void html_dialog_free(JSRuntime *rt);

/* Whether the node is a `dialog` element. NULL is not one. */
bool html_dialog_is_dialog(const lxb_dom_node_t *n);

/* The dialog command steps' three algorithms, close, request to close and show a modal dialog, as functions of this
   realm on no prototype: called on the dialog with the result (a string or null) and the source element. Owned. */
typedef enum { DIALOG_COMMAND_CLOSE = 0, DIALOG_COMMAND_REQUEST_CLOSE, DIALOG_COMMAND_SHOW_MODAL,
               DIALOG_COMMAND_N } DialogCommand;
JSValue html_dialog_command_function(JSContext *ctx, DialogCommand command);

/* Close the dialog, as a run its caller drives, since steps 2 and 12.3 fire events at the page's listeners.

   The caller holds the run in its own state and releases it when the run has finished. Its visit names the run,
   which covers a machine torn down before that. `*slot` starts NULL. `result` is a string or JS_NULL and
   `source` an element's wrapper or JS_NULL; the run keeps its own references. */
typedef struct DialogCloseRun DialogCloseRun;

void html_dialog_close_visit(JSContext *ctx, DialogCloseRun **slot, JSStepVisit *v);
void html_dialog_close_release(JSContext *ctx, DialogCloseRun **slot);

/* Answers a positive code for the caller to return, -1 with a throw live, or 0 when the dialog is closed. `in`
   is the caller's re-entry value and is consumed. */
int html_dialog_close_run(JSContext *ctx, DialogCloseRun **slot, JSValueConst subject, JSValueConst result,
                          JSValueConst source, JSValue in, JSValue **out_cb, int *out_argc);

/* The dialog focusing steps, which popover.c runs too. A run held as DialogCloseRun is. `hdr` is the calling
   machine's header, which step 1 forks at. Answers a positive code for the caller to return, or 0 when
   finished; `in` is consumed. */
typedef struct DialogFocusingRun DialogFocusingRun;

void html_dialog_focusing_visit(JSContext *ctx, DialogFocusingRun **slot, JSStepVisit *v);
void html_dialog_focusing_release(JSContext *ctx, DialogFocusingRun **slot);
int  html_dialog_focusing_run(JSContext *ctx, JSStepHdr *hdr, DialogFocusingRun **slot, JSValueConst subject,
                              JSValue in, JSValue **out_cb, int *out_argc);

/* Whether the element is a `dialog` whose is modal is true. */
bool html_dialog_is_modal(JSContext *ctx, JSValueConst el);

/* The previously focused element of an HTML element. show(), showModal() and showPopover() write it, and a
   `<dialog popover>` can be shown by one and closed by the other, so it is one field. The read is owned and
   JS_NULL for null; JS_NULL clears it. */
JSValue html_dialog_previously_focused_element(JSContext *ctx, JSValueConst el);
void html_dialog_set_previously_focused_element(JSContext *ctx, JSValueConst el, JSValueConst v);

/* The request close return value and source element, which the dialog's close action reads when it runs. Owned,
   JS_NULL for null. */
JSValue html_dialog_request_close_return_value(JSContext *ctx, JSValueConst dialog);
JSValue html_dialog_request_close_source_element(JSContext *ctx, JSValueConst dialog);

/* The get enabled state of a dialog's close watcher. */
bool html_dialog_close_watcher_enabled(JSContext *ctx, JSValueConst dialog);

/* The dialog that blocks the Document (§6.3.1 "Modal dialogs and inert subtrees"), owned, or JS_NULL. Read off
   the top layer, so nothing sets it. html_dialog.c has a residual on which dialogs count. */
JSValue html_dialog_blocked_by_modal_dialog(JSContext *ctx, JSValueConst document);

/* Whether that dialog makes the node inert: the node is connected and is neither the dialog nor a flat tree
   descendant of it. */
bool html_dialog_node_is_blocked_by_modal_dialog(JSContext *ctx, const lxb_dom_node_t *n);

/* The attribute change steps, called for every attribute of every element. `val` is NULL for a removal and
   `old_val` for an attribute that was not there: the steps turn on `open` being added or removed, not on its
   value. */
void html_dialog_attr_changed(JSContext *ctx, lxb_dom_element_t *el, const char *ns, const char *local,
                              const char *old_val, const char *val);

/* The insertion steps. They run no page code. */
void html_dialog_insertion_steps(JSContext *ctx, JSValueConst el);

/* The insertion steps for each dialog of a tree that was parsed before its Document had a realm
   (core/dom/document.h's document_parsed_unstepped). Shadow-including, since a declarative shadow root is
   attached by then. */
void html_dialog_parsed(JSContext *ctx, lxb_dom_node_t *root);

/* The removing steps. */
void html_dialog_removing_steps(JSContext *ctx, JSValueConst el);

#endif
