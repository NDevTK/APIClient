/* The CSS UI document: css-ui-4's properties, read through the grammar (CSS.supports and a rule's specified
   serialization) and getComputedStyle on an element and, inherited, on its child.
   The `cursor` paragraph (css-ui-4 §5.1.1 "Styling the Cursor: the cursor property") uses absolute and data urls
   only, since a relative url's resolution is core/css/css_computed_value.c's named residual. The expected string
   is Chrome for Testing 155.0.8059.84's for this page's own bytes, with fetch mocked.
   The fork paragraph reads a computed `cursor`, then branches on a storage read the page never stored, so the
   value is unknown and the branch forks two worlds; each sets its own inline `cursor` and reads the element's
   and its child's computed value again. A world reports W or G where all three reads are Chrome's for its arm
   (measured with the storage item set to `w` and unset), so a world reading the other world's value, or a
   value read before the style change, reports BAD.
   One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which test_forced.c
   defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_CSSUI_H
#define ENGINE_HOST_FIXTURE_CSSUI_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_CSSUI[] =
    "<!doctype html><html><head></head><body>"
    "<p id=cup><span id=cuc>x</span></p><script>var cp = document.getElementById('cup'), cc = document.getEleme"
    "ntById('cuc'), cs = document.createElement('style'), co = []; document.head.appendChild(cs); ['auto', 'POI"
    "NTER', 'grab', '-webkit-grab', '-WebKit-Zoom-Out', 'nwse-resize', 'hand', 'url(https://a.example/a.png), a"
    "uto', 'url(\"https://a.example/b.cur\") 1 2, pointer', 'url(https://a.example/a.png) 1, auto', 'url(https:"
    "//a.example/a.png)', 'url(https://a.example/a.png) -1.5 2.9, url(data:image/png;base64,AA) 0 0, -webkit-gr"
    "abbing', 'url(https://a.example/a.png) calc(1 + 1) 2, auto', 'url(https://a.example/a.png) 1px 2, auto', '"
    "url(https://a.example/a.png) calc(10 * sign(2px)) calc(-0.5), auto', 'url(https://a.example/a.png) calc(1e"
    "m / 1px) 0, auto', 'pointer, auto', 'linear-gradient(red, blue), auto', 'url(https://a.example/a.png) 1 2 "
    "3, auto', 'default pointer', 'inherit', 'light-dark(url(https://a.example/l.png), url(\"https://a.example/"
    "d.png\")) 5 6, grab', 'light-dark(url(https://a.example/l.png)), auto', 'light-dark(linear-gradient(red), "
    "none), pointer', 'url(https://a.example/a.png) /**/ 3 /**/ 4 /**/, help'].forEach(function (v) {   cs.text"
    "Content = '#cup { cursor: ' + v + ' }';   co.push(CSS.supports('cursor', v) + ',' + cs.sheet.cssRules[0].s"
    "tyle.getPropertyValue('cursor') + ',' + getComputedStyle(cp).cursor + ',' + getComputedStyle(cc).cursor); "
    "}); cs.textContent = ''; co.push(getComputedStyle(cp).cursor + ',' + ('cursor' in document.body.style)); v"
    "ar cuv = co.join('|'); fetch('/api/csscursor?v=' + (cuv === 'true,auto,auto,auto|true,pointer,pointer,poin"
    "ter|true,grab,grab,grab|true,-webkit-grab,grab,grab|true,-webkit-zoom-out,zoom-out,zoom-out|true,nwse-resi"
    "ze,nwse-resize,nwse-resize|false,,auto,auto|true,url(\"https://a.example/a.png\"), auto,url(\"https://a.ex"
    "ample/a.png\"), auto,url(\"https://a.example/a.png\"), auto|true,url(\"https://a.example/b.cur\") 1 2, poi"
    "nter,url(\"https://a.example/b.cur\") 1 2, pointer,url(\"https://a.example/b.cur\") 1 2, pointer|false,,au"
    "to,auto|false,,auto,auto|true,url(\"https://a.example/a.png\") -1 2, url(\"data:image/png;base64,AA\") 0 0"
    ", -webkit-grabbing,url(\"https://a.example/a.png\") -1 2, url(\"data:image/png;base64,AA\") 0 0, grabbing,"
    "url(\"https://a.example/a.png\") -1 2, url(\"data:image/png;base64,AA\") 0 0, grabbing|true,url(\"https://"
    "a.example/a.png\") 2 2, auto,url(\"https://a.example/a.png\") 2 2, auto,url(\"https://a.example/a.png\") 2"
    " 2, auto|false,,auto,auto|true,url(\"https://a.example/a.png\") 10 0, auto,url(\"https://a.example/a.png\""
    ") 10 0, auto,url(\"https://a.example/a.png\") 10 0, auto|false,,auto,auto|false,,auto,auto|false,,auto,aut"
    "o|false,,auto,auto|false,,auto,auto|true,inherit,auto,auto|true,light-dark(url(\"https://a.example/l.png\""
    "), url(\"https://a.example/d.png\")) 5 6, grab,url(\"https://a.example/l.png\") 5 6, grab,url(\"https://a."
    "example/l.png\") 5 6, grab|false,,auto,auto|false,,auto,auto|true,url(\"https://a.example/a.png\") 3 4, he"
    "lp,url(\"https://a.example/a.png\") 3 4, help,url(\"https://a.example/a.png\") 3 4, help|auto,true' ? 'CSS"
    "CURSOROK' : 'CSSCURSORBAD:' + cuv));</script>"
    "<p id=cfe><span id=cfc>x</span></p><script>var cfe = document.getElementById('cfe'), cfc = document.getEle"
    "mentById('cfc'), cfv = localStorage.getItem('cursor'), cfr = getComputedStyle(cfe).cursor + '|'; if (cfv ="
    "== 'w') cfe.style.cursor = 'wait'; else cfe.style.cursor = 'light-dark(url(https://a.example/l.png), url(h"
    "ttps://a.example/d.png)) 1 2, -webkit-grab'; cfr += getComputedStyle(cfe).cursor + '|' + getComputedStyle("
    "cfc).cursor; fetch('/api/cssuifork?r=' + (cfr === 'auto|wait|wait' ? 'W' : cfr === 'auto|url(\"https://a.e"
    "xample/l.png\") 1 2, grab|url(\"https://a.example/l.png\") 1 2, grab' ? 'G' : 'BAD'));</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
