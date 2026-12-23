/* A local storage area read by property name: as a member, by a computed key and by `in`, each over an item no flow wrote,
   which an earlier visit may have stored. A name of Storage's own and an item of the session area are no such question. */
#ifndef ENGINE_HOST_FIXTURE_STOREDNAMED_H
#define ENGINE_HOST_FIXTURE_STOREDNAMED_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_STOREDNAMED[] =
    "<!doctype html><html><body><div id='snOut'></div><script>"
    "var snItem = localStorage.snItem;"
    "if (snItem) document.getElementById('snOut').innerHTML = snItem; else fetch('/api/sn-none?t=' + typeof snItem);"
    "var snKey = 'sn' + 'Run'; if (localStorage[snKey]) eval(localStorage[snKey]);"
    "fetch('/api/sn-in?has=' + ('snIn' in localStorage));"
    "localStorage.snMine = 'own'; fetch('/api/sn-mine?v=' + localStorage.snMine);"
    "fetch('/api/sn-own?g=' + typeof localStorage.getItem + '&s=' + typeof sessionStorage.snSession);"
    "</script>" TF_CANVAS_INK "</body></html>";

#endif
