/* The navigation-destination document: HTML §7.2.6.10.3's NavigationDestination url and §7.2.7.3's
   HashChangeEvent newURL hold the address value a page computed. The page pushes a route read out of a reply and
   assigns a reply's member to `location.hash`; its `navigate` listener branches on the destination's URL and its
   `hashchange` listener on the new URL, each of which forks over the reply as `location` does. Chrome for
   Testing 155.0.8059.84, headless, with the reply {"route":"/a","hash":"h"}: ndsame, then hcsame.
   One of test_forced.c's exploring documents (its TF_DOCS table); it ends with TF_CANVAS_INK, which
   test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_NAVDEST_H
#define ENGINE_HOST_FIXTURE_NAVDEST_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_NAVDEST[] =
    "<!doctype html><html><body>"
    "<script>"
    "(async function () {"
    "  var u = await (await fetch('/api/navdestrec')).json();"
    "  navigation.addEventListener('navigate', function (e) {"
    "    fetch(e.destination.url.endsWith('/a') ? '/api/ndsame' : '/api/ndother');"
    "  }, {once: true});"
    "  addEventListener('hashchange', function (e) {"
    "    fetch(e.newURL.endsWith('#h') ? '/api/hcsame' : '/api/hcother');"
    "  });"
    "  history.pushState(null, '', u.route);"
    "  location.hash = u.hash;"
    "})();"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
