/* The sandboxed navigation document: HTML §7.4.2.4 Preventing navigation's "allowed by sandboxing to navigate",
   which §7.4.2.2 navigate step 6 asks of sourceDocument's node navigable. Same-origin frames (allow-same-origin,
   so the parent reads each) try five navigations under the sandboxed navigation and top-level navigation flags:
   `open(url, '_top')`, `open(url, 'sib')` naming a sibling, `top.location.href = url` (§7.2.4's sourceDocument is
   the incumbent's, the frame's), `top.location.hash = x` (step 6 comes before step 15's fragment arm), and a
   script click on a `target=_top` link; a frame
   with allow-top-navigation-by-user-activation clicks one too, so the observed run has no transient activation
   and steps 3.2-3.3 ask for it. A frame with allow-popups opens `open(url, 'sib')` too: §7.3.1.7 step 7 passes the
   sibling it may not navigate, so step 8's popup blocker answers null on the observed run and its activated arm
   opens a new window. An unsandboxed frame's `open(url, 'sib2')` is the control: the parent reports one record
   once every frame has run and sib2's navigated document has loaded, which a navigated top-level document would never reach.
   test_forced.c's probes_sbxnavigate holds Chrome 155.0.8059.84's answer for each key.
   One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which test_forced.c
   defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_SBXNAVIGATE_H
#define ENGINE_HOST_FIXTURE_SBXNAVIGATE_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_SBXNAVIGATE[] =
    "<!doctype html><html><body><script>var R = {};</script>"
    "<iframe name=sib id=sib srcdoc=\"<p id=mark>m</p>\"></iframe>"
    "<iframe name=sib2 id=sib2 srcdoc=\"<p id=mark>m</p>\"></iframe>"
    "<script>"
    "function marked(id) { return document.getElementById(id).contentDocument.getElementById('mark'); }"
    "function done() {"
    "  if (R.sibdoc || marked('sib2') || !R.sib2 || !R.link || !R.tlact || !R.sibp) return;"
    "  R.sibdoc = marked('sib') ? 'kept' : 'replaced';"
    "  var q = [];"
    "  for (var k in R) q.push(k + '=' + R[k]);"
    "  fetch('/api/sbxnav?' + q.join('&'));"
    "}"
    "document.getElementById('sib2').onload = done;"
    "</script>"
    "<iframe id=f0 srcdoc=\"<script>var w = open('/api/sbxland?k=sib2', 'sib2');"
    " parent.R.sib2 = w === null ? 'null' : w === parent.frames.sib2 ? 'sib2' : 'other'; parent.done();</script>\"></iframe>"
    "<iframe id=f1 sandbox='allow-scripts allow-same-origin' srcdoc=\"<a id=a href='/api/sbxland?k=link'"
    " target=_top>a</a><script>var w;"
    " try { w = open('/api/sbxland?k=top', '_top'); parent.R.top = w === null ? 'null' : 'win'; }"
    " catch (e) { parent.R.top = e.name; }"
    " try { w = open('/api/sbxland?k=sib', 'sib'); parent.R.sib = w === null ? 'null' : 'win'; }"
    " catch (e) { parent.R.sib = e.name; }"
    " try { top.location.href = '/api/sbxland?k=loc'; parent.R.loc = 'set'; } catch (e) { parent.R.loc = e.name; }"
    " try { top.location.hash = 'h'; parent.R.hash = 'set'; } catch (e) { parent.R.hash = e.name; }"
    " document.getElementById('a').click(); parent.R.link = 'clicked'; parent.done();</script>\"></iframe>"
    "<iframe id=f2 sandbox='allow-scripts allow-same-origin allow-top-navigation-by-user-activation'"
    " srcdoc=\"<a id=a href='/api/sbxland?k=tlact' target=_top>a</a>"
    "<script>document.getElementById('a').click(); parent.R.tlact = 'clicked'; parent.done();</script>\"></iframe>"
    "<iframe id=f3 sandbox='allow-scripts allow-same-origin allow-popups' srcdoc=\"<script>var w;"
    " try { w = open('/api/sbxland?k=sibp', 'sib');"
    " parent.R.sibp = w === null ? 'null' : w === parent.frames.sib ? 'sib' : 'other'; }"
    " catch (e) { parent.R.sibp = e.name; } parent.done();</script>\"></iframe>"
    TF_CANVAS_INK
    "</body></html>";

#endif
