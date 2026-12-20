/* The unknown-navigation document: a reply member that a forced equality arm leaves holding no example, made a
   String by a typeof arm and narrowed by a regular expression's arm, is HTML §7.2.2.1's window open steps' url and
   HTML §7.2.4's `href` setter's and `assign()`'s value, so each arrival asks the member's string domain for the
   address's bytes (core/dom/document.h's document_address_propose) and navigates to the proposal, and a page
   literal concatenated with such a member navigates to the concatenation derived again over the member's
   proposal; the observed run takes every `observed` arm and then navigates to a member's observed example. A
   world that navigated returns first, since a later navigation of the same navigable aborts an ongoing one.
   One of test_forced.c's exploring documents (its TF_DOCS table); it ends with TF_CANVAS_INK, which
   test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_UNKNAV_H
#define ENGINE_HOST_FIXTURE_UNKNAV_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_UNKNAV[] =
    "<!doctype html><html><body>"
    "<script>"
    "(async function () {"
    "  var u = await (await fetch('/api/unknavrec')).json();"
    "  if (u.o !== '/a' && typeof u.o === 'string' && /^\\/unknav\\/open/.test(u.o)) {"
    "    window.open(u.o); fetch('/api/unopenforced');"
    "  } else fetch('/api/unopenobserved');"
    "  if (u.h !== '/a' && typeof u.h === 'string' && /^\\/unknav\\/href/.test(u.h)) {"
    "    location.href = u.h; fetch('/api/unhrefforced'); return;"
    "  } else fetch('/api/unhrefobserved');"
    "  if (u.a !== '/a' && typeof u.a === 'string' && /^\\/unknav\\/assign/.test(u.a)) {"
    "    location.assign(u.a); fetch('/api/unassignforced'); return;"
    "  } else fetch('/api/unassignobserved');"
    "  if (u.c !== '/a') { location.href = '/unknav/cat/' + u.c; fetch('/api/uncatforced'); return; }"
    "  else fetch('/api/uncatobserved');"
    "  location.assign(u.g);"
    "})();"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
