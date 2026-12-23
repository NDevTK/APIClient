/* An address whose host the page leaves unfinished: the page's own origin, then a fragment's or a query value's
   bytes, then a path. The unknown bytes continue the host, so the attacker moves the request to its own site
   (`.attacker.example` after the origin, `@attacker.example` after a port's `:` too, which makes the page's host
   credentials). A script loads that server's program, a request-class finding and an eval one; a fetch and an image
   are the request class alone. A value after the origin's `/` and a Number after a `:` move no host: their requests
   are API records. The page's own origin check over such an address has both answers, and one over an address whose
   authority its own bytes or location.pathname end has the one. */
#ifndef ENGINE_HOST_FIXTURE_HOSTAPPEND_H
#define ENGINE_HOST_FIXTURE_HOSTAPPEND_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_HOSTAPPEND[] =
    "<!doctype html><html><body><script>"
    "var hapTo = document.location.hash.substr(1), hapQ = new URLSearchParams(location.search);"
    "var hapEl = document.createElement('script');"
    "hapEl.src = location.origin + hapTo + '/script.js';"
    "document.body.appendChild(hapEl);"
    "var hapF = hapQ.get('f');"
    "if (hapF !== null) fetch(location.origin + hapF + '/ha-fetch', { credentials: 'omit' });"
    "var hapP = hapQ.get('p');"
    "if (hapP !== null) { var hapFx = document.createElement('script'); hapFx.src = location.origin + '/' + hapP + '/ha-path.js';"
    "                    document.body.appendChild(hapFx); }"
    "function hapImg(u) { new Image().src = u; }"
    "var hapO = hapQ.get('o'), hapU = hapQ.get('u'), hapN = hapQ.get('n'), hapC = hapQ.get('c');"
    "if (hapO !== null) hapImg('https://ha-port.test:' + hapO + '/ha-port.png');"
    "if (hapU !== null) hapImg('https://ha@' + hapU + '/ha-user.png');"
    "if (hapN !== null) hapImg('https://ha-num.test:' + (+hapN) + '/ha-num.png');"
    "function hapSame(u) { try { return new URL(u).origin === location.origin; } catch (e) { return null; } }"
    "if (hapC !== null) {"
    "  var hapOpen = hapSame(location.origin + hapC);"
    "  if (hapOpen === true) fetch('/ha-open-same'); else if (hapOpen === false) fetch('/ha-open-other');"
    "  fetch(hapSame(location.origin + '/' + hapC) ? '/ha-slash-same' : '/ha-slash-other');"
    "}"
    "fetch(hapSame(location.origin + location.pathname) ? '/ha-path-same' : '/ha-path-other');"
    "</script>" TF_CANVAS_INK "</body></html>";

#endif
