/* The parser's text merge document. HTML §13.2.6.1 "Creating and inserting nodes": flush pending text appends to
   a Text node immediately before the insertion location with DOM §4.10's replace data, whose step 4 queues a
   characterData record. `w` merges the text of a second document.write() into the first one's Text node, which
   Chromium inserted at the end of the first write; `c` merges the parser's `C` into the Text node a script
   appended (the standard's own example under "insert a character").
   Chrome 155.0.8059.84 (headless, fresh profile) answers w1=AA same=1 data=AABB cd=1 old=AA and cn=3 cs=1 cdata=BC
   ccd=1 cold=B for this markup.
   One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which
   test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_PARSERMERGE_H
#define ENGINE_HOST_FIXTURE_PARSERMERGE_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_PARSERMERGE[] =
    "<!doctype html><html><body>"
    "<script>"
    "var r = {}, crecs = [];"
    "var mc = new MutationObserver(function (rs) { crecs = crecs.concat(rs); });"
    "</script>"
    "<div id=w><script>"
    "var w = document.getElementById('w');"
    "var mw = new MutationObserver(function () {});"
    "mw.observe(w, { subtree: true, characterData: true, characterDataOldValue: true });"
    "document.write('AA');"
    "var a = w.lastChild;"
    "r.w1 = a && a.nodeType === 3 ? a.data : 'none';"
    "document.write('BB');"
    "var b = w.lastChild;"
    "var wr = mw.takeRecords().filter(function (x) { return x.type === 'characterData'; });"
    "r.same = a === b ? 1 : 0;"
    "r.data = b && b.nodeType === 3 ? b.data : 'none';"
    "r.cd = wr.length;"
    "r.old = wr.length ? wr[0].oldValue : 'none';"
    "</script></div>"
    "<div id=c>A<script>"
    "var c = document.getElementById('c');"
    "mc.observe(c, { subtree: true, characterData: true, characterDataOldValue: true });"
    "var bn = document.createTextNode('B');"
    "c.appendChild(bn);"
    "</script>C</div>"
    "<script>"
    "requestAnimationFrame(function () {"
    "  var cr = crecs.filter(function (x) { return x.type === 'characterData'; });"
    "  r.cn = c.childNodes.length;"
    "  r.cs = c.lastChild === bn ? 1 : 0;"
    "  r.cdata = bn.data;"
    "  r.ccd = cr.length;"
    "  r.cold = cr.length ? cr[0].oldValue : 'none';"
    "  fetch('/api/parsermerge?' + Object.keys(r).map(function (k) { return k + '=' + r[k]; }).join('&'));"
    "});"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
