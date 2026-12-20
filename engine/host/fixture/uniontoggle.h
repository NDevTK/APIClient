/* The togglePopover union document: Web IDL §3.2.25 Union types over `(TogglePopoverOptions or boolean)` at HTML
   §6.12 The popover attribute's togglePopover, declared IDL_BOOL_OR_DICT. Its two arms move different subsets of a
   popover's transitions, so the page runs one sequence of seven calls from a hidden popover and sends step 8's
   answers ('T' or 'F'; '?' for any other return, '!' and the error's name for a throw). §3.2.25 answers
   "TFFTFTF": (1) an omitted argument is step 4's dictionary arm, `force` absent, so step 6 shows; (2) `{}` is
   step 11's dictionary arm and hides; (3) `false` is step 12's boolean arm, so step 6's "if force is null or
   true" is not met and step 7 leaves it hidden; (4) `true` shows; (5) `0` reaches step 18's `boolean` and hides;
   (6) `null` is step 4's dictionary arm and shows; (7) an omitted argument on a showing popover hides.
   A page of its own because showing a popover establishes a close watcher (HTML §6.10.2) and queues a toggle
   event task in its document's realm, which test_forced.c's pre-boot selftests share with every fixture document.
   One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which test_forced.c
   defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_UNIONTOGGLE_H
#define ENGINE_HOST_FIXTURE_UNIONTOGGLE_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_UNIONTOGGLE[] =
    "<!doctype html><html><body><div id=ut popover=auto>ut</div>"
    "<script>"
    "var el = document.getElementById('ut'), g = '';"
    "function t(f) { var r; try { r = f(); } catch (e) { return '!' + e.name; }"
    " return r === true ? 'T' : r === false ? 'F' : '?'; }"
    "g += t(function () { return el.togglePopover(); });"
    "g += t(function () { return el.togglePopover({}); });"
    "g += t(function () { return el.togglePopover(false); });"
    "g += t(function () { return el.togglePopover(true); });"
    "g += t(function () { return el.togglePopover(0); });"
    "g += t(function () { return el.togglePopover(null); });"
    "g += t(function () { return el.togglePopover(); });"
    "fetch('/api/uniontoggle?g=' + g);"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
