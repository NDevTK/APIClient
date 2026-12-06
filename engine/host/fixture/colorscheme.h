/* The colour scheme document (`colorscheme`): css-color-adjust-1 §2's used colour scheme and css-color-5 §7's
   light-dark(), read back through getComputedStyle. The page's second `<meta name=color-scheme>` is HTML
   §4.2.5.1's first valid one, so the page colour scheme is dark. `#c` and `#ci` inherit a light-dark() `color`
   resolved in their dark parent; `#l` reads the system colours in a light scheme and inherits the dark page's
   `color`; `#d`, `#b` and `#n` are an `only`, a two-scheme and an unsupported-scheme support; `#vc` substitutes
   a light-dark() and resolves it in its own scheme; `#kc` inherits `currentcolor` as the keyword; `#s` is the
   property's serialization; `#fc` inherits SVG 2 §13.2 `<paint>` colours resolved in its dark parent. Every
   expected value is Chrome for Testing 155.0.8059.84's on this page under a light preference
   (css6-chrome/cs-light-pref.txt). One of test_forced.c's exploring documents (its TF_DOCS table). It ends
   with TF_CANVAS_INK, which test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_COLORSCHEME_H
#define ENGINE_HOST_FIXTURE_COLORSCHEME_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_COLORSCHEME[] =
    "<!doctype html><html><head><meta name=color-scheme content=\"light, dark\"><meta name=color-scheme content=\"dark\"></head><body>"
    "<div id=p style=\"color-scheme:dark;color:light-dark(rgb(1, 2, 3), rgb(4, 5, 6))\"><div id=c style=\"color-scheme:light\"></div><div id=ci style=\"color-scheme:light;color:inherit\"></div></div>"
    "<div id=l style=\"color-scheme:light;background-color:Canvas;border-top-color:CanvasText\"></div>"
    "<div id=d style=\"color-scheme:only dark;background-color:light-dark(red, blue)\"></div>"
    "<div id=b style=\"color-scheme:light dark;background-color:light-dark(red, blue)\"></div>"
    "<div id=n style=\"color-scheme:foo;background-color:Canvas\"></div>"
    "<div id=v style=\"color-scheme:light;--x:light-dark(rgb(1, 2, 3), rgb(4, 5, 6))\"><div id=vc style=\"color-scheme:dark;color:var(--x)\"></div></div>"
    "<div id=k style=\"color-scheme:dark;border-top-color:currentcolor\"><div id=kc style=\"color-scheme:light;color:rgb(7, 8, 9);border-top-color:inherit\"></div></div>"
    "<div id=s style=\"color-scheme:only light dark\"></div>"
    "<div id=f style=\"color-scheme:dark;fill:light-dark(red, blue);stroke:url(#g) light-dark(red, blue)\"><div id=fc style=\"color-scheme:light\"></div></div>"
    "<script>"
    "function g(id, p) { return getComputedStyle(document.getElementById(id))[p].replace(/[ ()]/g, '').replace(/,/g, '_'); }"
    "var q = '/api/colorscheme?r=' + getComputedStyle(document.documentElement).color.replace(/[ ()]/g, '').replace(/,/g, '_') +"
    "  '&c=' + g('c', 'color') + '&ci=' + g('ci', 'color') + '&lb=' + g('l', 'backgroundColor') + '&lt=' + g('l', 'borderTopColor') +"
    "  '&lc=' + g('l', 'color') + '&d=' + g('d', 'backgroundColor') + '&b=' + g('b', 'backgroundColor') + '&n=' + g('n', 'backgroundColor') +"
    "  '&vc=' + g('vc', 'color') + '&kc=' + g('kc', 'borderTopColor') + '&ss=' + document.getElementById('s').style.colorScheme.replace(/ /g, '_') +"
    "  '&sc=' + getComputedStyle(document.getElementById('s')).colorScheme.replace(/ /g, '_') +"
    "  '&fc=' + g('fc', 'fill') + '&fs=' + g('fc', 'stroke').replace(/\"/g, '');"
    "fetch(q);</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
