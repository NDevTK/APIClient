/* The object-fit document: css-images-3 §4.5 "Sizing Objects: the object-fit property", read through the grammar
   (CSS.supports, the inline specified value) and getComputedStyle, with HTML §15.4.1's `video { object-fit:
   contain }` and the property not inherited; then its paint: five `img`s of one 40x20 four-stripe PNG in 30x30
   boxes, one per keyword, a `2x` image under `scale-down` in a 50x50 box (painted at the image's own pixel size,
   as Chrome 155 paints it), and two 40x20 canvases filled through putImageData. The expected string is Chrome
   for Testing 155.0.8059.84's for this page's own bytes with fetch answered, and the sampled pixels are that
   Chrome's screenshot of it (paintedFramePixel stubbed there). The fork paragraph runs first and branches on a
   storage read the page never stored: one world declares `cover`, one `contain`, and each reports W or A where
   its computed value is its own arm's, and BAD otherwise.
   One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which test_forced.c
   defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_OBJECTFIT_H
#define ENGINE_HOST_FIXTURE_OBJECTFIT_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_OBJECTFIT[] =
    "<!doctype html><html><head></head><body style=\"margin:0\"><div id=d></div><div id=s><div id=b></div></div><vi"
    "deo id=v></video><div id=k></div><img src=\"data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAACgAAAAUCAIAAABwJOjs"
    "AAAAKUlEQVR42u3NQQ0AAAyDQPyb7hxgYCR8yTHQJvk6nQkODg4ODg4O/gMfegCrja4b/SUAAAAASUVORK5CYII=\" style=\"position:ab"
    "solute;left:10px;top:10px;width:30px;height:30px;background:#000;object-fit:fill\"><img src=\"data:image/png;b"
    "ase64,iVBORw0KGgoAAAANSUhEUgAAACgAAAAUCAIAAABwJOjsAAAAKUlEQVR42u3NQQ0AAAyDQPyb7hxgYCR8yTHQJvk6nQkODg4ODg4O/gMf"
    "egCrja4b/SUAAAAASUVORK5CYII=\" style=\"position:absolute;left:70px;top:10px;width:30px;height:30px;background:"
    "#000;object-fit:contain\"><img src=\"data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAACgAAAAUCAIAAABwJOjsAAAAKUl"
    "EQVR42u3NQQ0AAAyDQPyb7hxgYCR8yTHQJvk6nQkODg4ODg4O/gMfegCrja4b/SUAAAAASUVORK5CYII=\" style=\"position:absolute;"
    "left:130px;top:10px;width:30px;height:30px;background:#000;object-fit:cover\"><img src=\"data:image/png;base64"
    ",iVBORw0KGgoAAAANSUhEUgAAACgAAAAUCAIAAABwJOjsAAAAKUlEQVR42u3NQQ0AAAyDQPyb7hxgYCR8yTHQJvk6nQkODg4ODg4O/gMfegCrj"
    "a4b/SUAAAAASUVORK5CYII=\" style=\"position:absolute;left:190px;top:10px;width:30px;height:30px;background:#000"
    ";object-fit:none\"><img src=\"data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAACgAAAAUCAIAAABwJOjsAAAAKUlEQVR42u"
    "3NQQ0AAAyDQPyb7hxgYCR8yTHQJvk6nQkODg4ODg4O/gMfegCrja4b/SUAAAAASUVORK5CYII=\" style=\"position:absolute;left:25"
    "0px;top:10px;width:30px;height:30px;background:#000;object-fit:scale-down\"><img srcset=\"data:image/png;base6"
    "4,iVBORw0KGgoAAAANSUhEUgAAACgAAAAUCAIAAABwJOjsAAAAKUlEQVR42u3NQQ0AAAyDQPyb7hxgYCR8yTHQJvk6nQkODg4ODg4O/gMfegCr"
    "ja4b/SUAAAAASUVORK5CYII= 2x\" style=\"position:absolute;left:10px;top:60px;width:50px;height:50px;background:#"
    "000;object-fit:scale-down\"><canvas width=40 height=20 style=\"position:absolute;left:10px;top:130px;width:30p"
    "x;height:30px;background:#000;object-fit:contain\"></canvas><canvas width=40 height=20 style=\"position:absolu"
    "te;left:70px;top:130px;width:30px;height:30px;background:#000;object-fit:cover\"></canvas><script>var k = docu"
    "ment.getElementById('k'), kv = localStorage.getItem('fit'); k.style.objectFit = kv === 'w' ? 'cover' : 'contai"
    "n'; var kr = getComputedStyle(k).objectFit; fetch('/api/objectfitfork?r=' + (kr === 'cover' ? 'W' : kr === 'co"
    "ntain' ? 'A' : 'BAD')); var o = [], d = document.getElementById('d'); ['fill', 'contain', 'cover', 'none', 'sc"
    "ale-down', 'CONTAIN', 'contain scale-down', 'cover contain', 'auto', '', 'initial', 'inherit', 'unset', 'rever"
    "t', 'var(--x)', 'contain !important'].forEach(function (v) { d.style.objectFit = ''; d.style.setProperty('obje"
    "ct-fit', v); o.push(v + ';' + CSS.supports('object-fit', v) + ';' + d.style.objectFit + ';' + getComputedStyle"
    "(d).objectFit); }); document.getElementById('s').style.objectFit = 'cover'; o.push(getComputedStyle(document.g"
    "etElementById('b')).objectFit + ';' + getComputedStyle(document.getElementById('v')).objectFit + ';' + getComp"
    "utedStyle(document.getElementById('s')).objectFit + ';' + ('objectFit' in d.style)); var ov = o.join('|'); fet"
    "ch('/api/objectfit?v=' + (ov === 'fill;true;fill;fill|contain;true;contain;contain|cover;true;cover;cover|none"
    ";true;none;none|scale-down;true;scale-down;scale-down|CONTAIN;true;contain;contain|contain scale-down;false;;f"
    "ill|cover contain;false;;fill|auto;false;;fill|;false;;fill|initial;true;initial;fill|inherit;true;inherit;fil"
    "l|unset;true;unset;fill|revert;true;revert;fill|var(--x);true;var(--x);fill|contain !important;false;;fill|fil"
    "l;contain;cover;true' ? 'OBJECTFITOK' : 'OBJECTFITBAD:' + encodeURIComponent(ov))); var id = new ImageData(40,"
    " 20), cols = [[255, 0, 0], [255, 0, 255], [0, 0, 255], [255, 255, 0]]; for (var i = 0; i < 800; i++) { var c ="
    " cols[(i % 40) / 10 | 0]; id.data[i * 4] = c[0]; id.data[i * 4 + 1] = c[1]; id.data[i * 4 + 2] = c[2]; id.data"
    "[i * 4 + 3] = 255; } [].forEach.call(document.querySelectorAll('canvas'), function (cv) { cv.getContext('2d')."
    "putImageData(id, 0, 0); }); var q = [[13,25],[21,25],[29,25],[37,25],[73,13],[73,25],[97,25],[73,37],[133,25],"
    "[157,25],[127,25],[192,25],[200,25],[210,25],[218,25],[200,12],[187,25],[222,25],[253,13],[253,25],[20,85],[12"
    ",85],[52,85],[35,65],[13,133],[13,145],[73,145],[97,145]], left = document.images.length; function paint() { r"
    "equestAnimationFrame(function () { setTimeout(function () { fetch('/api/objectfitpaint?' + q.map(function (p, "
    "i) { return 'p' + i + '=' + paintedFramePixel(p[0], p[1]); }).join('&')); }, 0); }); } [].forEach.call(documen"
    "t.images, function (im) { if (im.complete) { if (--left === 0) paint(); } else im.onload = function () { if (-"
    "-left === 0) paint(); }; });</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
