/* THE ISREGEXP-OVER-UNKNOWN DOCUMENT: ECMAScript §7.2.6 IsRegExp ( arg ) step 3, "If matcher is not undefined,
   return ToBoolean(matcher)", asked of a matcher that is unknown input, by each built-in that calls IsRegExp.
   - ir-inc, ir-sw, ir-ew: includes, startsWith and endsWith over an absent global `typeof` narrowed to an
     Object, whose %Symbol.match% member is unknown: the regexp arm throws their step 5's TypeError and the other
     arm completes;
   - ir-ma, ir-ra: matchAll and replaceAll over a plain object whose %Symbol.match% getter answers an absent
     global: the regexp arm reads `flags` (matchAll's "g" passes; replaceAll's "i" throws §22.1.3.20
     String.prototype.replaceAll step 3.b.iii's TypeError), and both arms reach the delegated method, which
     reports whether `flags` was read;
   - ir-slot: includes over a RegExp whose %Symbol.match% getter answers that global: an undefined matcher
     falls to step 4's [[RegExpMatcher]] slot and throws, so only a defined falsy matcher completes.
   Every unknown is an absent global with no example. Each witness fetch carries a constant.
   One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which
   test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_ISREGEXPUNK_H
#define ENGINE_HOST_FIXTURE_ISREGEXPUNK_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_ISREGEXPUNK[] =
    "<!doctype html><html><body>"
    "<script>"
    "function irCall(name, fn, tail) {"
    "  var w;"
    "  try { w = fn(); } catch (e) { w = e instanceof TypeError ? 'irTYPE' : 'irOTHER'; }"
    "  fetch('/api/ir-' + name + '?w=' + w + (tail ? tail() : ''));"
    "}"
    "var irA = window.__tfIsReArg;"
    "if (irA !== null && typeof irA === 'object') {"
    "  irCall('inc', function () { 'abc'.includes(irA); return 'irDONE'; });"
    "  irCall('sw', function () { 'abc'.startsWith(irA); return 'irDONE'; });"
    "  irCall('ew', function () { 'abc'.endsWith(irA); return 'irDONE'; });"
    "}"
    "var irM = window.__tfIsReMatcher, irSaw = '';"
    "function irObj(flags) {"
    "  var o = { get flags() { irSaw = 'F'; return flags; } };"
    "  Object.defineProperty(o, Symbol.match, { get: function () { return irM; } });"
    "  o[Symbol.matchAll] = function () { return 'irMA' + irSaw; };"
    "  o[Symbol.replace] = function () { return 'irRA' + irSaw; };"
    "  return o;"
    "}"
    "irCall('ma', function () { irSaw = ''; return 'abc'.matchAll(irObj('g')); });"
    "irCall('ra', function () { irSaw = ''; return 'abc'.replaceAll(irObj('i'), 'x'); });"
    "var irR = /b/;"
    "Object.defineProperty(irR, Symbol.match, { get: function () { return irM; } });"
    "irCall('slot', function () { 'abc'.includes(irR); return 'irDONE'; },"
    "       function () { return irM === undefined ? 'U' : 'D'; });"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
