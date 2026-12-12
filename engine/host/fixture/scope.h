/* The scope document: CSS Cascade 6 §3.5 "Scoping Styles: the @scope rule" read back through CSSOM and the
   cascade. One sheet of `@scope` preludes, valid and invalid, whose rules, `start`, `end`, `cssText` and inner
   `selectorText` the page compares; one sheet of scoped style rules whose `z-index` it reads on elements that are
   in and out of scope: limits, a root its own `<scope-end>` matches, scope proximity across nested roots, nested
   `@scope` rules, `@scope` inside a style rule, `&`, a relative selector, specificity against an unscoped rule and
   an implicit root; and one sheet of CSS Nesting 1 §5 nested declarations rules in a style rule, a nested `@media`
   and an `@scope`, with insertRule's declaration fallback; and `matches()` of a nested pseudo-class at a combinator
   that walks candidates (descendant, subsequent-sibling, `:has()`'s), past a candidate it refuses, which every
   `@scope` and nested rule's `:is()` anchor relies on; and CSS Nesting 1 §4's `&` serialized in a `<scope-start>`,
   nested and top-level selectorText, and matched outside a nested rule as `:scope`. The expected answers are Chrome 155.0.8059.84's on the
   same page (css10 lane, profile paint6-chrome/fonts.conf).
   One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which
   test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_SCOPE_H
#define ENGINE_HOST_FIXTURE_SCOPE_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_SCOPE[] =
    "<!doctype html><html><head><style id=scS>\n"
    "@scope (.a>.b,div) to (> .c) { .foo { } :scope > .b { z-index: 1 } }\n"
    "@scope (&) { }\n"
    "@scope (> .a) { }\n"
    "@scope (.A  +  .B) { }\n"
    "@scope ( ) { }\n"
    "@scope (.a) to unknown (.b) { }\n"
    "@scope to (.e) { }\n"
    "@scope { }\n"
    "@scope (div::before) { }\n"
    "</style><style>\n"
    "@scope (.s1) { p { z-index: 1 } }\n"
    "@scope (.s2) to (.lim) { p { z-index: 2 } }\n"
    "@scope (.s3) { :scope { z-index: 3 } }\n"
    "@scope (.s4) to (:scope) { :scope { z-index: 4 } }\n"
    "@scope (.pa) { p.t1 { z-index: 1 } }\n"
    "@scope (.pm) { p.t1 { z-index: 2 } }\n"
    "@scope (.pm) { p.t2 { z-index: 2 } }\n"
    "@scope (.pa) { :where(:scope.po) p.t2 { z-index: 1 } }\n"
    "@scope (.k) { @scope (.j) { p.t4 { z-index: 1 } } }\n"
    "@scope (.k2) { @scope (:scope > .j) { p.t5 { z-index: 1 } } }\n"
    "@scope (.k3) to (.lim) { @scope (.j) { p.t6 { z-index: 1 } } }\n"
    "@scope (#scMain) { .sb { z-index: 1 } }\n"
    ":is(.sb) { z-index: 2 }\n"
    "@scope (#scMain2) { .sb2 { z-index: 1 } }\n"
    "div.sb2 { z-index: 2 }\n"
    ".na { @scope (.nb) { .nc { z-index: 1 } } }\n"
    "@scope (#amp) { & { z-index: 5 } }\n"
    "@scope (.rel) { > p { z-index: 6 } }\n"
    "</style><style id=ndS>\n"
    ".nd { color: red; & .ndb { } width: 1px; height: 2px; @media all { left: 1px; .ndc { } top: 2px } }\n"
    "@scope (.nde) { width: 3px; .ndf { } left: 2px; }\n"
    "@scope (.ndg) { }\n"
    "@media print { }\n"
    "</style><style id=amS>\n"
    "@scope (.a  >  &) { }\n"
    ".p { .c  &  { } &&.d { } & + & { } }\n"
    "&  .x { }\n"
    "& { z-index: 1 }\n"
    "html { z-index: 2 }\n"
    "</style></head><body>\n"
    "<div class=s1><p id=c1></p></div><p id=c1o></p>\n"
    "<div class=s2><p id=c2></p><div class=lim><p id=c2l></p></div></div>\n"
    "<div class=s3 id=c3></div>\n"
    "<div class=s4 id=c4></div>\n"
    "<div class=\"pa po\"><div class=pm><div class=pa><p id=q1 class=t1></p><p id=q2 class=t2></p></div></div></div>\n"
    "<div class=k><div class=j><div class=k><p id=q4 class=t4></p></div></div></div>\n"
    "<div class=k2><div><div class=j><p id=q5 class=t5></p></div></div></div>\n"
    "<div class=k3><div class=lim><div class=j><p id=q6 class=t6></p></div></div></div>\n"
    "<div id=scMain><div id=sb class=sb></div><div id=sb2 class=sb2></div></div>\n"
    "<div id=scMain2><div id=sb3 class=sb2></div></div>\n"
    "<div class=na><div class=nb><div id=nc class=nc></div></div><div id=nco class=nc></div></div>\n"
    "<div id=amp></div>\n"
    "<div class=rel><p id=rel1></p><div><p id=rel2></p></div></div>\n"
    "<div id=imp><style>@scope { :scope { z-index: 8 } p { z-index: 9 } }</style><p id=impp></p></div><p id=impo></p>\n"
    "<div class=nd id=nd><div class=ndb></div></div><div class=nde id=nde></div>\n"
    "<script>\n"
    "var d = [], N = document.getElementById('ndS').sheet.cssRules, t;\n"
    "t = N[0].cssRules[1];\n"
    "d.push(N[0].cssRules.length + (t instanceof CSSNestedDeclarations ? 'T' : 'F') + (t.cssText === 'width: 1px; height: 2px;' ? 'T' : 'F'));\n"
    "d.push(t.style === t.style && t.style.parentRule === t && t.type === 0 ? 'T' : 'F');\n"
    "d.push(N[0].cssRules[2].cssRules.length + '' + N[1].cssRules.length);\n"
    "d.push(N[1].cssText === '@scope (.nde) {\\n  width: 3px;\\n  .ndf { }\\n  left: 2px;\\n}' ? 'T' : 'F');\n"
    "['z-index: 3', 'bogus', ''].forEach(function (x) { [2, 3].forEach(function (i) {\n"
    "  try { N[i].insertRule(x); d.push('ok' + N[i].cssRules[0].constructor.name.length); } catch (e) { d.push(e.name); } }); });\n"
    "var ns = getComputedStyle(document.getElementById('nd')), es = getComputedStyle(document.getElementById('nde'));\n"
    "d.push(ns.width + ns.height + ns.left + ns.top + es.width + es.left);\n"
    "var o = [];\n"
    "var R = document.getElementById('scS').sheet.cssRules;\n"
    "o.push(R.length);\n"
    "o.push(R[0].cssText === \"@scope (.a > .b, div) to (> .c) {\\n  .foo { }\\n  :scope > .b { z-index: 1; }\\n}\" ? 'T' : 'F');\n"
    "o.push(R[0].start === '.a > .b, div' && R[0].end === '> .c' ? 'T' : 'F');\n"
    "o.push(R[1].start === '&' && R[1].end === null ? 'T' : 'F');\n"
    "o.push(R[2].start === '.A + .B' ? 'T' : 'F');\n"
    "o.push(R[3].start === null && R[3].end === '.e' && R[3].cssText === '@scope to (.e) {\\n}' ? 'T' : 'F');\n"
    "o.push(R[4].cssText === '@scope {\\n}' ? 'T' : 'F');\n"
    "o.push(R[0] instanceof CSSScopeRule && R[0] instanceof CSSGroupingRule && !(R[0] instanceof CSSConditionRule) ? 'T' : 'F');\n"
    "o.push(R[0].cssRules[0].selectorText + '|' + R[0].cssRules[1].selectorText);\n"
    "var z = function (id) { return getComputedStyle(document.getElementById(id)).zIndex; };\n"
    "['c1','c1o','c2','c2l','c3','c4','q1','q2','q4','q5','q6',\n"
    " 'sb','sb3','nc','nco','amp','rel1','rel2','imp','impp','impo'].forEach(function (id) {\n"
    "  o.push(id + '=' + z(id)); });\n"
    "var w = [], q2 = document.getElementById('q2'), M = function (e, s) { w.push(e.matches(s) ? 'T' : 'F'); };\n"
    "M(q2, ':is(.pm) p'); M(q2, ':not(.pa) p'); M(document.getElementById('impo'), ':is(.rel) ~ p');\n"
    "M(document.querySelector('.k'), ':has(:is(.t4))'); M(document.getElementById('scMain'), ':has(> :is(.sb2))');\n"
    "var A = document.getElementById('amS').sheet.cssRules, de = document.documentElement;\n"
    "var a = [A[0].start, A[1].cssRules[0].selectorText, A[1].cssRules[1].selectorText, A[1].cssRules[2].selectorText,\n"
    "  A[2].selectorText, A[3].selectorText, getComputedStyle(de).zIndex, de.matches('&'),\n"
    "  document.querySelector('&').tagName, document.querySelectorAll(':scope > body').length];\n"
    "fetch('/api/atscope?r=' + encodeURIComponent(o.join('_')) + '&d=' + encodeURIComponent(d.join('_')) +\n"
    "      '&w=' + w.join('') + '&a=' + encodeURIComponent(a.join('|')));\n"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
