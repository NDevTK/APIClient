/* THE KEY-DOMAIN DOCUMENT: reads keyed by an unknown String whose leading bytes the page wrote, jQuery's expando
   shape (`"kd" + Math.random()`). On an object no link of whose chain holds a key in that domain the read misses
   in every world, so no arm reads it present (kd-a1, kd-a2). A slot written through the same key reads back
   what was written (kd-b3). An object holding a key the domain contains (`kdNear`), or a name spent on another
   unknown key (`window.name`), keeps both arms (kd-a4, kd-a5). The objects are built by `new Object()` so no
   published record is involved. The same holds of a Document and a WindowProxy, whose named properties are
   asked of the domain by a resting walk: no supported name or own key in it, so no hit arm (kd-a6, kd-a7, kd-a11);
   an `img` named in the domain keeps both (kd-a8, kd-a9), and so does a global whose name lies in it (kd-a10).
   No global variable of this page begins with a domain's prefix (`zq`, `zi`, `zg`). jQuery's own expando
   (`"jQuery" + ("3.7.1" + Math.random()).replace(/\D/g, "")`) is at least nine units long with only digits after
   its prefix, so the global `jQuery` (too short, kd-a12) and `znNotDigits` (a non-digit after `zn`, kd-a13) are
   outside it. The digits begin with the version's own `371`, which no match of /\D/g removes, so `jQuery123` is
   outside it too (kd-a14) and `jQuery3710123` keeps the hit arm (kd-a15). One of test_forced.c's exploring documents
   (TF_DOCS); it ends with TF_CANVAS_INK, which test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_KEYDOMAIN_H
#define ENGINE_HOST_FIXTURE_KEYDOMAIN_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

/* The rows after kd-a15. A name spent on `location.hash`, empty or `#` and more (HTML §7.2.4's hash getter), is
   outside the `kd` domain (kd-a16); read through `location.hash`, the key `#` alone or `#a b`, whose space the
   fragment percent-encode set takes, is no member (kd-a17, kd-a18) and `#x` is one (kd-b17). A write, `in` and
   `delete` through `kdKey` fork over the members the base holds: `kd0.5` is overwritten, held and deleted in one
   world and not in another (kd-b19 to kd-b24), and `zz`, outside the domain, is never written (kd-a25). The
   member a write through `kdKey` filled enumerates as `kdKey` itself, not its example's name (Object.keys,
   kd-b26 and kd-b27; for-in, kd-b28). hasOwnProperty and Object.hasOwn through `kdKey` fork over the own members
   the same way (kd-b29 to kd-b32), and a for-in over an object inheriting a member a write through `kdKey`
   filled on its prototype yields `kdKey` itself too (kd-b33, kd-b34). */
static const char HTML_KEYDOMAIN[] =
    "<!doctype html><html><body>"
    "<img name=\"ziNamedImageWhoseNameLiesInTheDomainOfTheKey\">"
    "<script>"
    "var kdKey = 'kd' + Math.random();"
    "var kdPlain = new Object();"
    "if (kdPlain[kdKey]) fetch('/api/kd-a1'); else fetch('/api/kd-b1');"
    "var kdEl = document.createElement('div');"
    "if (kdEl[kdKey]) fetch('/api/kd-a2'); else fetch('/api/kd-b2');"
    "var kdHeld = new Object(); kdHeld[kdKey] = 1;"
    "if (kdHeld[kdKey]) fetch('/api/kd-b3'); else fetch('/api/kd-a3');"
    "var kdNear = new Object(); kdNear.kdNear = 1;"
    "if (kdNear[kdKey]) fetch('/api/kd-a4'); else fetch('/api/kd-b4');"
    "var kdMissKey = 'zq' + Math.random();"
    "if (document[kdMissKey]) fetch('/api/kd-a6'); else fetch('/api/kd-b6');"
    "if (window[kdMissKey]) fetch('/api/kd-a7'); else fetch('/api/kd-b7');"
    "var kdImgKey = 'zi' + Math.random();"
    "if (document[kdImgKey]) fetch('/api/kd-a8'); else fetch('/api/kd-b8');"
    "if (window[kdImgKey]) fetch('/api/kd-a9'); else fetch('/api/kd-b9');"
    "var kdGlobKey = 'zg' + Math.random();"
    "window.zgGlobalWhoseNameLiesInTheDomainOfTheKey = 1;"
    "if (window[kdGlobKey]) fetch('/api/kd-a10'); else fetch('/api/kd-b10');"
    "if (document[kdGlobKey]) fetch('/api/kd-a11'); else fetch('/api/kd-b11');"
    "var kdJqKey = 'jQuery' + ('3.7.1' + Math.random()).replace(/\\D/g, '');"
    "window.jQuery = 1;"
    "if (window[kdJqKey]) fetch('/api/kd-a12'); else fetch('/api/kd-b12');"
    "var kdClsKey = 'zn' + ('3.7.1' + Math.random()).replace(/\\D/g, '');"
    "window.znNotDigits = 1;"
    "if (window[kdClsKey]) fetch('/api/kd-a13'); else fetch('/api/kd-b13');"
    "window.jQuery123 = 1;"
    "if (window[kdJqKey]) fetch('/api/kd-a14'); else fetch('/api/kd-b14');"
    "window.jQuery3710123 = 1;"
    "if (window[kdJqKey]) fetch('/api/kd-a15'); else fetch('/api/kd-b15');"
    "var kdOther = new Object(); kdOther[window.name] = 1;"
    "if (kdOther[kdKey]) fetch('/api/kd-a5'); else fetch('/api/kd-b5');"
    "var kdHashed = new Object(); kdHashed[location.hash] = 1;"
    "if (kdHashed[kdKey]) fetch('/api/kd-a16'); else fetch('/api/kd-b16');"
    "var kdBare = new Object(); kdBare['#'] = 1; kdBare['#x'] = 2; kdBare['#a b'] = 3;"
    "if (kdBare[location.hash] === 1) fetch('/api/kd-a17');"
    "if (kdBare[location.hash] === 2) fetch('/api/kd-b17');"
    "if (kdBare[location.hash] === 3) fetch('/api/kd-a18');"
    "var kdW = new Object(); kdW['kd0.5'] = 'old'; kdW.zz = 'old'; kdW[kdKey] = 'new';"
    "if (kdW['kd0.5'] === 'new') fetch('/api/kd-b19'); else fetch('/api/kd-b20');"
    "if (kdW.zz === 'new') fetch('/api/kd-a25');"
    "var kdIn = new Object(); kdIn['kd0.5'] = 1;"
    "if (kdKey in kdIn) fetch('/api/kd-b21'); else fetch('/api/kd-b22');"
    "var kdDel = new Object(); kdDel['kd0.5'] = 1; delete kdDel[kdKey];"
    "if (kdDel['kd0.5'] === undefined) fetch('/api/kd-b23'); else fetch('/api/kd-b24');"
    "var kdTwo = new Object(); kdTwo[kdKey] = 'one'; var kdE = Object.keys(kdTwo)[0];"
    "if (kdE === 'kd0.5') fetch('/api/kd-b26'); else fetch('/api/kd-b27');"
    "for (var kdF in kdTwo) if (kdF === 'kd0.5') fetch('/api/kd-b28');"
    "var kdOwn = new Object(); kdOwn['kd0.5'] = 1;"
    "if (kdOwn.hasOwnProperty(kdKey)) fetch('/api/kd-b29'); else fetch('/api/kd-b30');"
    "if (Object.hasOwn(kdOwn, kdKey)) fetch('/api/kd-b31'); else fetch('/api/kd-b32');"
    "var kdProto = new Object(); kdProto[kdKey] = 'up'; var kdKid = Object.create(kdProto);"
    "for (var kdG in kdKid) if (kdG === 'kd0.5') fetch('/api/kd-b33'); else fetch('/api/kd-b34');"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
