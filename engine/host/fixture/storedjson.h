/* JSON.parse of a text the page wrote by JSON.stringify and stored: its structure is the page's and only the values it took from
   outside are unknown (ECMAScript §25.5.4.3 QuoteJSONString quotes them). A text the page joined together by hand holds
   whatever structure the unknown spells, so it keeps every completion. One of test_forced.c's exploring documents (TF_DOCS). */
#ifndef ENGINE_HOST_FIXTURE_STOREDJSON_H
#define ENGINE_HOST_FIXTURE_STOREDJSON_H

static const char HTML_STOREDJSON[] =
    "<!doctype html><html><body><script>"
    "var sjH = location.hash, sjU;"
    "try { sjU = JSON.parse(sjH.slice(1)).z; } catch (e) {}"
    "localStorage.setItem('sjs', JSON.stringify({ url: sjH, at: Date.now(), list: [{ u: sjH, n: 1 }, 'x'], none: {} }));"
    "for (var i = 0; i < 3; i++) {"
    "  var sjS = JSON.parse(localStorage.getItem('sjs') || '{}');"
    "  sjS.list = sjS.list.concat([{ u: sjS.url, n: i }]);"
    "  localStorage.setItem('sjs', JSON.stringify(sjS));"
    "}"
    "var sjN = 0; for (var k in sjS) sjN++;"
    "fetch('/api/sjs-kept?n=' + sjN + '&len=' + sjS.list.length + '&t=' + typeof sjS.url + '&last=' + sjS.list[4].n"
    "      + '&same=' + (sjS.list[4].u === sjH) + '&at=' + (typeof sjS.at === 'number'));"
    "fetch('/api/sjs-one?n=' + Object.keys(JSON.parse(JSON.stringify({ z: sjU || null, y: 1 }))).length);"
    "try {"
    "  var sjO = JSON.parse('{\"a\":\"' + sjH.slice(1) + '\"}');"
    "  if (Object.keys(sjO).length > 1) fetch('/api/sjs-injected');"
    "} catch (e) { fetch('/api/sjs-threw'); }"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
