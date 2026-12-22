/* A WebSocket under Content Security Policy, the values from Chrome 159.0.8154.112 on the same page: `connect-src https:`
   refuses a wss: socket, which is constructed CLOSED with its subprotocols unread and fires `error` alone, and a ws:
   socket the policy admits throws on an https page. */
#ifndef ENGINE_HOST_FIXTURE_WSCSP_H
#define ENGINE_HOST_FIXTURE_WSCSP_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_WSCSP[] =
    "<!doctype html><html><head>\n"
    "<meta http-equiv='Content-Security-Policy' content=\"connect-src 'self' https: ws://insec.test\">\n"
    "</head><body>\n"
    "<script>\n"
    "var wcV = [], wcL = [], wcE = '', wcS;\n"
    "document.addEventListener('securitypolicyviolation', function (e) { wcV.push(e.effectiveDirective + '|' + e.blockedURI); });\n"
    "wcS = new WebSocket('wss://other.test/s', ['a', 'a']);\n"
    "wcL.push(wcS.url + ':' + wcS.readyState);\n"
    "wcS.onerror = function () { wcL.push('error' + wcS.readyState); };\n"
    "wcS.onclose = function () { wcL.push('close'); };\n"
    "try { new WebSocket('ws://insec.test/s'); } catch (e) { wcE = e.name + e.code; }\n"
    "setTimeout(function () {\n"
    "  fetch('/api/wc-done?log=' + wcL.join(',') + '&e=' + wcE + '&v=' + wcV.join(','));\n"
    "}, 100);\n"
    "</script>\n"
    TF_CANVAS_INK
    "</body></html>";

#endif
