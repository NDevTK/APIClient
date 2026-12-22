/* THE FRAMED-FOCUS DOCUMENT: rooted as a cross-origin child (its parent another instance's), whose exploring
   session re-executes a person's world that clicked a plain div, then one input, then another. Chrome 155 focused
   the frame on the click on a non-focusable spot (its Window's `focus`, hasFocus() true, activeElement the body)
   and the input on the click on it; the question is whether HTML §6.6.4's focus chain ends where the document's
   parent is another instance's and the frame keeps its own focus state, so the second input's focus blurs the
   first.
   One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which
   test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_FRAMEFOCUS_H
#define ENGINE_HOST_FIXTURE_FRAMEFOCUS_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif
#include "fixture/person_click.h"

/* The div, the inputs: the parse's fourth, fifth and sixth elements (html, head, body first). */
static const char HTML_FRAMEFOCUS[] =
    "<!doctype html><html><body>"
    "<div id='ffDiv'>ffBody</div>"
    "<input id='ffIn1'><input id='ffIn2'>"
    "<script>"
    "function ffState() {"
    "  var a = document.activeElement;"
    "  return 'ae=' + (a ? (a.id || a.tagName) : 'null') + '&hf=' + document.hasFocus();"
    "}"
    "addEventListener('focus', function ffWinFocus(e) {"
    "  if (e.target === window) fetch('/api/ff-winfocus?' + ffState());"
    "});"
    "document.getElementById('ffIn1').addEventListener('focus', function ffFocus1() {"
    "  fetch('/api/ff-focus1?' + ffState());"
    "});"
    "document.getElementById('ffIn1').addEventListener('blur', function ffBlur1(e) {"
    "  fetch('/api/ff-blur1?rel=' + (e.relatedTarget ? e.relatedTarget.id : 'null'));"
    "});"
    "document.getElementById('ffIn2').addEventListener('focus', function ffFocus2() {"
    "  fetch('/api/ff-focus2?' + ffState());"
    "});"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

/* The person's three clicks as the person's world states them (`person.act`'s fields), each after the document
   completed and due on no reply. */
#define TF_FRAMEFOCUS_DIV TF_PERSON_CLICK("parse#4", "20", "10", "220", "110", "1", "2")
#define TF_FRAMEFOCUS_IN1 TF_PERSON_CLICK("parse#5", "20", "30", "220", "130", "3", "4")
#define TF_FRAMEFOCUS_IN2 TF_PERSON_CLICK("parse#6", "200", "30", "400", "130", "5", "6")

#endif
