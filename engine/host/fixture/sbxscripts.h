/* The sandboxed scripts document: HTML §8.1.3.4 "Enabling and disabling scripting" in documents whose active
   sandboxing flag set has the sandboxed scripts browsing context flag (`<iframe sandbox="allow-same-origin">`, so
   the parent can read each frame), beside allow-scripts controls (keys ending in `c`). The keys are the gates:
   an inline, a parent-inserted and a module script; the getters of content-attribute handlers on an element and
   on the Window, and one the parent sets and clicks; a callback assigned through the IDL attribute; the frame's
   setTimeout with a function and a string (/api/sbxtimer records, with allow-scripts controls); the frame's
   eval; `<noscript>` parsed by the document's parser and through innerHTML; javascript: URLs in a clicked link
   and assigned to a frame's location; and a `sandbox` attribute rewritten before a srcdoc navigation, which
   §7.4.2.1's snapshot reads. Every frame is markup, created once by the parse, and the parent reports one
   record after a timer later than every timer it arms.
   test_forced.c's probes_sbxscripts holds Chrome 155.0.8059.84's answer for each key.
   One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which test_forced.c
   defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_SBXSCRIPTS_H
#define ENGINE_HOST_FIXTURE_SBXSCRIPTS_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_SBXSCRIPTS[] =
    "<!doctype html><html><body>"
    "<iframe id=s1 sandbox=allow-same-origin srcdoc=\"<script>document.title='ran'</script>\"></iframe>"
    "<iframe id=s1c sandbox='allow-same-origin allow-scripts' srcdoc=\"<script>document.title='ran'</script>\">"
    "</iframe>"
    "<iframe id=s2 sandbox=allow-same-origin srcdoc=\"<script type=module>document.title='mod'</script>\">"
    "</iframe>"
    "<iframe id=s3 sandbox=allow-same-origin srcdoc=\"<body onload=&quot;document.title='l'&quot;>"
    "<img id=i onerror=&quot;document.title='e'&quot;><p id=p>x</p>"
    "<a id=a href=&quot;javascript:document.title='jsa'&quot;>a</a></body>\"></iframe>"
    "<iframe id=s5 sandbox=allow-same-origin srcdoc=\"<noscript><p id=ns>x</p></noscript>\"></iframe>"
    "<iframe id=s5c sandbox='allow-same-origin allow-scripts' srcdoc=\"<noscript><p id=ns>x</p></noscript>\">"
    "</iframe>"
    "<iframe id=s6 sandbox=allow-same-origin srcdoc=\"<p>x</p>\"></iframe>"
    "<iframe id=s6c sandbox='allow-same-origin allow-scripts' srcdoc=\"<p>x</p>\"></iframe>"
    "<iframe id=s7 sandbox=allow-same-origin srcdoc=\"<p>x</p>\"></iframe>"
    "<iframe id=s8 sandbox='allow-same-origin allow-scripts' srcdoc=\"<p>x</p>\"></iframe>"
    "<script>"
    "var R = {};"
    "function fr(id) { return document.getElementById(id); }"
    "function title(id) { return fr(id).contentDocument.title || 'none'; }"
    "function hv(v) { return v === null ? 'null' : typeof v; }"
    "window.onload = function () {"
    "  var d3 = fr('s3').contentDocument, w6 = fr('s6').contentWindow, d6 = fr('s6').contentDocument;"
    "  var p = d3.getElementById('p');"
    "  R.hget = hv(d3.getElementById('i').onerror);"
    "  R.wget = hv(fr('s3').contentWindow.onload);"
    "  p.setAttribute('onclick', \"document.title='attr'\");"
    "  R.aget = hv(p.onclick);"
    "  p.click();"
    "  R.arun = d3.title || 'none';"
    "  p.removeAttribute('onclick');"
    "  R.idl = 'none'; p.onclick = function () { R.idl = 'ran'; }; p.click();"
    "  d3.getElementById('a').click();"
    "  w6.location.href = \"javascript:'<p id=jl>js</p>'\";"
    "  R.resnap = 'none'; R.resnapc = 'none';"
    "  fr('s7').setAttribute('sandbox', 'allow-same-origin allow-scripts');"
    "  fr('s7').srcdoc = \"<script>parent.R.resnap = 'ran'<\\/script>\";"
    "  fr('s8').setAttribute('sandbox', 'allow-same-origin');"
    "  fr('s8').srcdoc = \"<script>parent.R.resnapc = 'ran'<\\/script>\";"
    "  var s = d6.createElement('script'); s.textContent = \"document.title='dyn'\"; d6.body.appendChild(s);"
    "  R.dyn = d6.title || 'none';"
    "  var w6c = fr('s6c').contentWindow;"
    "  w6.setTimeout(function () { fetch('/api/sbxtimer?k=fn'); }, 0);"
    "  w6.setTimeout(\"fetch('/api/sbxtimer?k=str')\", 0);"
    "  w6c.setTimeout(function () { fetch('/api/sbxtimer?k=fnc'); }, 0);"
    "  w6c.setTimeout(\"fetch('/api/sbxtimer?k=strc')\", 0);"
    "  w6.eval(\"document.body.setAttribute('data-ev', 'ev')\");"
    "  R.eval = d6.body.getAttribute('data-ev') || 'none';"
    "  var di = fr('s5').contentDocument.createElement('div');"
    "  di.innerHTML = '<noscript><p id=ns2>y</p></noscript>';"
    "  R.nsi = di.querySelector('#ns2') ? 'markup' : 'text';"
    "  var dc = fr('s5c').contentDocument.createElement('div');"
    "  dc.innerHTML = '<noscript><p id=ns2>y</p></noscript>';"
    "  R.nsic = dc.querySelector('#ns2') ? 'markup' : 'text';"
    "  setTimeout(function () {"
    "    R.script = title('s1'); R.scriptc = title('s1c'); R.module = title('s2');"
    "    R.jhref = d3.title || 'none';"
    "    R.jloc = fr('s6').contentDocument.getElementById('jl') ? 'replaced' : 'kept';"
    "    R.ns = fr('s5').contentDocument.getElementById('ns') ? 'markup' : 'text';"
    "    R.nsc = fr('s5c').contentDocument.getElementById('ns') ? 'markup' : 'text';"
    "    var q = [];"
    "    for (var k in R) q.push(k + '=' + R[k]);"
    "    fetch('/api/sbxscripts?' + q.join('&'));"
    "  }, 100);"
    "};"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
