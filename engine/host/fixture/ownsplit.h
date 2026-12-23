/* The values the page's own run reads and holds: it walks document.cookie the ways shipping parsers do, asks
   document.referrer and location.search, and calls one endpoint at the end. The jar's string, the empty referrer and
   the empty query are what a browser would read here, so every question about them has an answer the page's own run
   takes, and it stays one world to its last call, throwing where a browser throws. One of test_forced.c's exploring documents (its TF_DOCS table); it
   ends with TF_CANVAS_INK, which test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_OWNSPLIT_H
#define ENGINE_HOST_FIXTURE_OWNSPLIT_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_OWNSPLIT[] =
    "<!doctype html><html><body><script id='osblock' type='application/json'>{\"a\":{\"b\":1},\"l\":[1]}</script><script>"
    "document.cookie = 'osr=' + Math.random().toString(36).slice(2);"
    /* A split on a regexp, an index of '=', the quoted value and the first-wins table. */
    "function osPairs(s) { var o = {}, p = s.split(/; */);"
    "  for (var i = 0; i < p.length; i++) { var c = p[i], e = c.indexOf('='); if (e < 0) continue;"
    "    var k = c.substr(0, e).trim(), v = c.substr(++e, c.length).trim(); if ('\"' == v[0]) v = v.slice(1, -1);"
    "    if (undefined == o[k]) o[k] = v; } return o; }"
    /* A walk by indexOf over one string. */
    "function osWalk(s) { var o = {}, i = 0, n = s.length; if (n < 2) return o;"
    "  do { var e = s.indexOf('=', i); if (e === -1) break; var t = s.indexOf(';', i), z = t === -1 ? n : t;"
    "    if (e > z) { i = s.lastIndexOf(';', e - 1) + 1; continue; }"
    "    var k = s.slice(i, e).trim(); if (o[k] === undefined) o[k] = s.slice(e + 1, z).trim(); i = z + 1;"
    "  } while (i < n); return o; }"
    /* A split on '; ', the rest joined, a decoded name compared. */
    "function osGet(name) { var p = document.cookie ? document.cookie.split('; ') : [];"
    "  for (var i = 0; i < p.length; i++) { var a = p[i].split('='), v = a.slice(1).join('=');"
    "    try { if (decodeURIComponent(a[0]) === name) return v; } catch (e) {} } }"
    "var osa = osPairs(document.cookie), osb = osWalk(document.cookie), osc = osGet('osnone');"
    "var osd = document.cookie.match(/(^| )osnone=([^;]+)/);"
    "var ose = osa.osnone ? 1 : 0, osf = osb.osnone ? 1 : 0;"
    "try { var osu = new URL(document.referrer), osh = osu.hostname.match(/([^.]+\\.[^.]+)$/);"
    "  if (osh && osh[1] === 'x.test') ose++; if (osu.href == null) ose++; } catch (e) {}"
    "var osq = {}; location.search.replace('?', '').split('&').forEach(function (s) {"
    "  var [k, v] = s.split('='); k = decodeURIComponent(k.replace(/\\+/g, ' '));"
    "  if (k === 'osdebug' || k instanceof URL) ose++; if (!osq[k]) osq[k] = v; });"
    /* An enumeration of a record parsed out of the jar, whose chain is that of any parsed object. */
    "var osj = JSON.parse('{\"s\":\"' + document.cookie.slice(0, 3) + '\"}');"
    "for (var osk in osj) ose++;"
    /* The document's own data, an object asked whether it is null as `==`, `?.` and `??` ask. */
    "var osx = JSON.parse(document.getElementById('osblock').textContent);"
    "if (osx == null || null != osx.a?.c || osx?.a?.b != 1 || (osx.l ?? 0) === 0) ose++;"
    /* A locale's subtags, copied to the length the list states and compared. */
    "var osl = navigator.language.toLowerCase().split('-'), osm = osl.slice(0, osl.length);"
    "if (osm[1] === 'osx' || osm[1] === 'osy') ose++;"
    /* Reads, a write and a call this page guards, which throw where nothing injected the state they name. */
    "var ost = 0; [function () { return document.cookie.split('; ')[99].length; },"
    "  function () { return window.__osState.user; }, function () { window.__osState.user = 1; },"
    "  function () { return window.__osBoot(); }, function () { return __osGlobal; }, function () { return document.cookie.split('; ')[99][0]; }"
    "].forEach(function (f) { try { f(); } catch (e) { ost++; } });"
    "fetch('/api/osend?caught=' + ost);"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
