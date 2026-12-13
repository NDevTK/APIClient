/* THE CSS DOCUMENT: author sheets whose CSSOM answers each row reads, with no state and no fork.
   One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which
   test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_CSS_H
#define ENGINE_HOST_FIXTURE_CSS_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_CSS[] =
    "<!doctype html><html><head>"
    /* The rule `HTML_PLATFORM`'s first sheet carries, under which these trees were written: the rows ask the cascade
       and CSSOM, and a displayed `.nstmedia` grid box is laid out by the selftests' paint, where css-grid's
       intrinsic sizes are unbuilt (core/layout/intrinsic_size.c says so by name). */
    "<style>div { display: none }</style>"
    /* CSS Properties and Values API 1 §3's `@property`, in a SHEET OF ITS OWN (found by its id) so its
       rules sit at fixed indices. Five bodies, because §3 decides five different things about
       one: every descriptor declared; NONE, which is what exercises §3.1's initial `"*"`, §3.2's initial `true`
       and §3.3's initial (the guaranteed-invalid value, i.e. a null `initialValue`); only an UNKNOWN
       descriptor, which §3 says is "invalid and ignored, but do not invalidate the @property rule" — so the
       rule must still be in `cssRules`; a `syntax` whose string §5.4.3 refuses (`inherit` is not a
       `<custom-ident>`), which §3.1 says leaves the descriptor ignored and therefore the initial standing; and
       §3.3's own cross-descriptor condition, which is the last one below and is the shape a shipping site
       actually declares — developer.mozilla.org ships
       `@property --switch-position{syntax:"<percentage>";inherits:false;initial-value:0}`, and it is the rule
       that used to abort the whole document at stage `create` with zero flows run. */
    "<style id=propsheet>"
    "@property --pfull { syntax: \"<percentage>\"; inherits: false; initial-value: 0% }"
    "@property --pbare { }"
    "@property --podd { not-a-descriptor: 3 }"
    "@property --pbad { syntax: \"inherit\" }"
    /* §3.3's CROSS-DESCRIPTOR CONDITION, which is the one thing about this interface a page can only see
       through `initialValue`: `if specified, the value of the initial-value descriptor must successfully parse
       according to the rule's syntax descriptor, or else the descriptor is invalid and ignored`. `0` is a
       `<number-token>` and CSS Values §5.5 makes a `<percentage>` a `<percentage-token>`, so the descriptor is
       ignored and §3.3's initial — the guaranteed-invalid value — stands. THIS IS THE MDN RULE EXACTLY:
       developer.mozilla.org ships `@property --switch-position{syntax:"<percentage>";inherits:false;
       initial-value:0}`, and the rule above (`--pfull`) is the same declaration written with the `%` that
       makes it parse — so the two differ by one byte and must differ in `initialValue`. */
    "@property --pmiss { syntax: \"<percentage>\"; inherits: false; initial-value: 0 }"
    "</style>"
    /* §2.1's registration reaching computed values, in a sheet of its own so `propsheet`'s indices stand:
       an inheriting `<length>`, and one name registered twice, where the later rule wins. */
    "<style id=propsheet2>"
    "@property --pinh { syntax: \"<length>\"; inherits: true; initial-value: 3px }"
    "@property --plast { syntax: \"<length>\"; inherits: false; initial-value: 1px }"
    "@property --plast { syntax: \"<length>\"; inherits: false; initial-value: 2px }"
    "#pcvp { --pfull: 50%; --pinh: 5px } #pcvbad { --pinh: red }"
    "</style>"
    "</head><body>"
    /* ---- CSS Nesting Module Level 1 §3 "Nesting Style Rules" .. §6 "CSSOM" — the sheet, its tree, three claims.
       THE PARENT IS A SELECTOR LIST WHOSE MEMBERS DISAGREE ABOUT SPECIFICITY. CSS Nesting §4 "Nesting Selector:
       the & selector": "The specificity of the nesting selector is equal to the largest specificity among the
       complex selectors in the parent style rule's selector list (identical to the behavior of :is())". The host
       matches through `.nstcls`, never `#nstid`, so `& .nstkid` carries (1,1,0) where a FLATTENED `.nstcls
       .nstkid` carries (0,2,0) — and `.nstwrap .nstkid`, (0,2,0) written later, wins under the flattening and
       loses under the standard (§4's own worked example has this shape).
       ALL THREE §3.1 "Syntax" PRELUDE SHAPES ARE PRESENT, because each reaches this engine differently: the
       implied descendant (`.nstkid`, which the selector parser accepts and which is still relative), the
       nest-containing compound (`&.nstself`) and the leading combinator (`> .nstchild`), the last two refused
       by the selector parser. §6 requires all three to serialize ABSOLUTIZED — the second claim.
       The third is §3.3 "Nesting Other At-Rules", a nested group rule whose style rules take their nesting
       selector "from the nearest ancestor style rule"; it is its own endpoint because a nested `@media` that
       never becomes a rule is a separate capability from the cascade. */
    "<style id=nstsheet>"
    "#nstid, .nstcls { color: rgb(9, 9, 9);"
    "  .nstkid { display: block }"
    "  &.nstself { display: inline-block }"
    "  > .nstchild { display: flex }"
    "  .nstdeep { .nstdeeper { display: table } }"
    "  @media all { .nstmedia { display: grid } }"
    "}"
    ".nstwrap .nstkid { display: list-item }"
    "</style>"
    "<div class=nstwrap><div id=nsthost class=\"nstcls nstself\">"
    "<span id=nstkid class=nstkid></span><span id=nstchild class=nstchild></span>"
    "<span id=nstmedia class=nstmedia></span>"
    "<span class=nstdeep><span id=nstdeeper class=nstdeeper></span></span>"
    "</div></div>"
    "<script>var nsh = document.getElementById('nstsheet').sheet;"
    "var nsr = nsh.cssRules[0]; var nsc = nsr.cssRules;"
    "var nsel = nsc.length + '|' + nsc[0].selectorText + '|' + nsc[1].selectorText + '|' +"
    " nsc[2].selectorText + '|' + nsc[3].selectorText + '|' + nsc[3].cssRules[0].selectorText;"
    "fetch('/api/cssnestsel?v=' + (nsel === '5|& .nstkid|&.nstself|& > .nstchild|& .nstdeep|& .nstdeeper'"
    " ? 'NESTSELOK' : 'NESTSELBAD:' + nsel));"
    "var nsd = function(i){ return getComputedStyle(document.getElementById(i)).display; };"
    "var nsv = nsd('nstkid') + '|' + nsd('nsthost') + '|' + nsd('nstchild') + '|' + nsd('nstdeeper');"
    "fetch('/api/cssnest?v=' + (nsv === 'block|inline-block|flex|table' ? 'NESTOK' : 'NESTBAD:' + nsv));"
    "fetch('/api/cssnestmedia?v=' + (nsd('nstmedia') === 'grid' ? 'NESTMEDIAOK' : 'NESTMEDIABAD:'"
    " + nsd('nstmedia')));</script>"
    /* ---- Selectors 4 §3.6 "Pseudo-elements" and §16 "Grammar"'s <pseudo-element-selector>: each selector is
       inserted as a rule and its `selectorText` read back, `!` where insertRule threw. The expected string is
       Chrome 155.0.8059.84's for this page (measured), which departs from §3.6.3's "any pseudo-element [may be]
       followed by ... the user action pseudo-classes" (`::before:hover` is invalid there) and from CSSOM
       §5.2's universal selector (`*::before` reads back as `::before`). Then a compound naming a
       pseudo-element matches no element (§3.6.2): querySelector answers null, and the #pehost rules keep
       their sheet's three rules and change neither the element's position nor its z-index. */
    "<style id=pesheet></style><style id=pesheet2>#pehost::before { z-index: 4; position: relative }"
    " #pehost:before, #pehost::marker { z-index: 5; position: absolute } .peno, #pehost::after { z-index: 6;"
    " position: fixed }</style><div id=pehost>x</div><script>"
    "var pes = document.getElementById('pesheet').sheet, pel = [\"::before\",\"*::before\","
    "\"foo.bar[baz]::before\",\"::before *\",\":before\",\":BEFORE\",\"div:after\",\"div::before:hover\","
    "\"div::before:is(:hover)\",\"div::before:not(:hover)\",\"div::before.a\",\"div::before span\","
    "\"div::before::marker\",\"::marker::marker\",\"::before::after\",\"::placeholder\",\"::selection:hover\","
    "\"::file-selector-button:hover\",\"::file-selector-button:is(:hover, .a)\","
    "\"::file-selector-button:not(:hover)\",\"::file-selector-button::before\","
    "\"::-webkit-scrollbar-thumb:hover\",\"::-webkit-input-placeholder\",\"::-WEBKIT-FOO\","
    "\"::-moz-placeholder\",\"::inactive-selection\",\":is(::before)\",\":is(.a, ::before)\",\":not(::before)\","
    "\":has(::before)\",\"div ::before\",\"div>::before\",\"::before,div\",\":hover::before\","
    "\"::details-content::before\",\"::details-content:open\",\":marker\",\":: before\",\"::view-transition\","
    "\"::-internal-foo\",\".a::before, .b::after\",\"*.a\",\"*|*::before\",\":is(:foo)\",\":is()\"], peo = [];"
    "for (var pei = 0; pei < pel.length; pei++) { var pet; try { while (pes.cssRules.length)"
    " pes.deleteRule(0); pes.insertRule(pel[pei] + '{}'); pet = pes.cssRules[0].selectorText; } catch"
    " (e) { pet = '!'; } peo.push(pet); }"
    "var peq; try { peq = document.querySelector('div::before') === null &&"
    " !document.getElementById('pehost').matches('#pehost::before') ? 'null' : 'hit'; } catch (e) { peq"
    " = e.name; }"
    "var pev = peo.join('|') + '|' + peq + '|' +"
    " document.getElementById('pesheet2').sheet.cssRules.length + '|' +"
    " getComputedStyle(document.getElementById('pehost')).position + '|' +"
    " getComputedStyle(document.getElementById('pehost')).zIndex;"
    "fetch('/api/csspseudoel?v=' + (pev === '"
    "::before|::before|foo.bar[baz]::before|!|::before|::before|div::after|!|div::before:is()|!|!|!|"
    "div::before::marker|!|!|::placeholder|!|::file-selector-button:hover|"
    "::file-selector-button:is(:hover)|::file-selector-button:not(:hover)|!|"
    "::-webkit-scrollbar-thumb:hover|::-webkit-input-placeholder|::-webkit-foo|!|!|:is()|:is(.a)|!|!|"
    "div ::before|div > ::before|::before, div|:hover::before|::details-content::before|"
    "::details-content:open|!|!|::view-transition|!|.a::before, .b::after|.a|::before|:is()|:is()|null|3|"
    "static|auto' ? 'PSEUDOELOK' : 'PSEUDOELBAD:' + pev));</script>"
    /* CSSOM §7.2's getComputedStyle step 3 over css-pseudo-4 §4's style of a pseudo-element: matched on its
       originating element, inheriting from it, and blockified by its flex container. The expected string is
       Chrome 155.0.8059.84's for this page (css14-chrome/fx1.html in the lane scratchpad), whose departures
       from §7.2 (`before`, ::-webkit-foo, `::before `) css_style_declaration.c's cssd_gcs_obj states. */
    "<style id=gcsheet>#gcsh { color: rgb(0, 0, 255); z-index: 3; position: relative; font-size: 20px; di"
    "splay: flex; width: 50px } #gcsh::before { z-index: 4; color: rgb(255, 0, 0) } p#gcsh:before { posit"
    "ion: absolute; width: 1em } .gcsx::after, #gcsh::after { z-index: 6 } @scope (#gcsh) { :scope::after"
    " { width: 9px } } #gcsh span::before, #gcsh::after::marker { z-index: 99 } @media all { #gcsh::after"
    " { position: fixed } }</style><p id=gcsh><span>y</span></p><script>var gch = document.getElementById"
    "('gcsh'), gco = []; [\"::before\",\":before\",\"before\",\"::after\",\"::-webkit-foo\",\"::foo\",\"::before \",\":h"
    "over\",\"*::before\",\"\"].forEach(function (p) { var s = getComputedStyle(gch, p); gco.push(s.length > 0"
    " ? [s.zIndex, s.position, s.color, s.display, s.fontSize, s.width].join(',') : 'none'); }); gco.push"
    "(getComputedStyle(gch.firstChild, '::before').zIndex, getComputedStyle(gch, null).zIndex); var gcv ="
    " gco.join('|'); fetch('/api/cssgcspseudo?v=' + (gcv === '4,absolute,rgb(255, 0, 0),block,20px,20px|4"
    ",absolute,rgb(255, 0, 0),block,20px,20px|4,absolute,rgb(255, 0, 0),block,20px,20px|6,fixed,rgb(0, 0,"
    " 255),block,20px,9px|3,relative,rgb(0, 0, 255),flex,20px,50px|none|none|none|3,relative,rgb(0, 0, 25"
    "5),flex,20px,50px|3,relative,rgb(0, 0, 255),flex,20px,50px|99|3' ? 'GCSPSEUDOOK' : 'GCSPSEUDOBAD:' +"
    " gcv));</script>"
    /* CSS Generated Content 3 §1's `content`: its grammar (CSS.supports and the specified serialization) and its
       computed value on an element, ::before and ::after. The expected string is Chrome 155.0.8059.84's for this
       page (css14-chrome/fx2.html in the lane scratchpad). */
    "<p id=cnth>x</p><script> var cnh = document.getElementById('cnth'), cno = [], cns = document.createE"
    "lement('style'); document.head.appendChild(cns); ['normal','none','\"\"','\"x\"',\"'x'\",'\"a\"  \"b\"','\"\\\\41"
    "\"','\"a\\\\\"b\"','counter(c)','counter(c, upper-roman)','counter(c,decimal)','counters(c, \".\", lower-alp"
    "ha)','open-quote','no-close-quote','\"a\" / \"alt\" \"z\"','contents','foo','\"a\" foo','inherit','counter(c"
    ", none)','counter(C)','\"a\" counter(c) \"b\" \"c\"','\"a\" /'].forEach(function (v) {   cns.textContent = '"
    "#cnth::before { content: ' + v + ' } #cnth { content: ' + v + ' } #cnth::after {}';   var r = cns.sh"
    "eet.cssRules[0].style.content;   cno.push(CSS.supports('content', v) + ',' + r + ',' + getComputedSt"
    "yle(cnh, '::before').content + ',' + getComputedStyle(cnh).content + ',' + getComputedStyle(cnh, '::"
    "after').content); }); var cnv = cno.join('|'); fetch('/api/csscontent?v=' + (cnv === 'true,normal,no"
    "ne,normal,none|true,none,none,normal,none|true,\"\",\"\",\"\",none|true,\"x\",\"x\",\"x\",none|true,\"x\",\"x\",\"x\","
    "none|true,\"a\" \"b\",\"ab\",\"ab\",none|true,\"A\",\"A\",\"A\",none|true,\"a\\\\\"b\",\"a\\\\\"b\",\"a\\\\\"b\",none|true,counte"
    "r(c),counter(c),counter(c),none|true,counter(c, upper-roman),counter(c, upper-roman),counter(c, uppe"
    "r-roman),none|true,counter(c),counter(c),counter(c),none|true,counters(c, \".\", lower-alpha),counters"
    "(c, \".\", lower-alpha),counters(c, \".\", lower-alpha),none|true,open-quote,open-quote,open-quote,none|"
    "true,no-close-quote,no-close-quote,no-close-quote,none|true,\"a\" / \"alt\" \"z\",\"a\" / \"alt\" \"z\",\"a\" / \"a"
    "lt\" \"z\",none|false,,none,normal,none|false,,none,normal,none|false,,none,normal,none|true,inherit,no"
    "ne,normal,none|true,counter(c, none),counter(c, none),counter(c, none),none|true,counter(C),counter("
    "C),counter(C),none|true,\"a\" counter(c) \"b\" \"c\",\"a\" counter(c) \"bc\",\"a\" counter(c) \"bc\",none|false,,n"
    "one,normal,none' ? 'CSSCONTENTOK' : 'CSSCONTENTBAD:' + cnv));</script>"
    /* css-lists-3 §4.1 and §4.2's counter-reset, counter-increment and counter-set: their grammar (CSS.supports
       and the specified serialization) and their computed value. The expected string is Chrome 155.0.8059.84's
       for this page (css16-chrome/fxctr1.html in the lane scratchpad). */
    "<p id=ctrp>x</p><script> var ctp = document.getElementById('ctrp'), cto = [], cts = document.createE"
    "lement('style'); document.head.appendChild(cts); ['counter-reset','counter-increment','counter-set']"
    ".forEach(function (pr) { ['none','c','c 2','c -3 d','c d 4','reversed(c)','c 2.5','c calc(1 + 2)','n"
    "one c','c c','C','inherit','list-item 3','0','c +4','default','auto 1','c 2.0','c 1e1','c 9999999999"
    "9','c calc(1.5)','c calc(-1.5)','c calc(1/0)','c, d','\\\\31 x','c none'].forEach(function (v) { cts"
    ".textContent = '#ctrp { ' + pr + ': ' + v + ' }'; cto.push(CSS.supports(pr, v) + ',' + cts.sheet.css"
    "Rules[0].style.getPropertyValue(pr) + ',' + getComputedStyle(ctp).getPropertyValue(pr)); }); }); var"
    " ctv = cto.join('|'); fetch('/api/csscounter?v=' + (ctv === 'true,none,none|true,c 0,c 0|true,c 2,c "
    "2|true,c -3 d 0,c -3 d 0|true,c 0 d 4,c 0 d 4|false,,none|false,,none|true,c calc(3),c 3|false,,none"
    "|true,c 0 c 0,c 0 c 0|true,C 0,C 0|true,inherit,none|true,list-item 3,list-item 3|false,,none|true,c"
    " 4,c 4|false,,none|true,auto 1,auto 1|false,,none|false,,none|true,c 2147483647,c 2147483647|true,c "
    "calc(1.5),c 2|true,c calc(-1.5),c -1|true,c calc(infinity),c 2147483647|false,,none|true,\\\\31 x 0,"
    "\\\\31 x 0|false,,none|true,none,none|true,c 1,c 1|true,c 2,c 2|true,c -3 d 1,c -3 d 1|true,c 1 d 4,"
    "c 1 d 4|false,,none|false,,none|true,c calc(3),c 3|false,,none|true,c 1 c 1,c 1 c 1|true,C 1,C 1|tru"
    "e,inherit,none|true,list-item 3,list-item 3|false,,none|true,c 4,c 4|false,,none|true,auto 1,auto 1|"
    "false,,none|false,,none|true,c 2147483647,c 2147483647|true,c calc(1.5),c 2|true,c calc(-1.5),c -1|t"
    "rue,c calc(infinity),c 2147483647|false,,none|true,\\\\31 x 1,\\\\31 x 1|false,,none|true,none,none|"
    "true,c 0,c 0|true,c 2,c 2|true,c -3 d 0,c -3 d 0|true,c 0 d 4,c 0 d 4|false,,none|false,,none|true,c"
    " calc(3),c 3|false,,none|true,c 0 c 0,c 0 c 0|true,C 0,C 0|true,inherit,none|true,list-item 3,list-i"
    "tem 3|false,,none|true,c 4,c 4|false,,none|true,auto 1,auto 1|false,,none|false,,none|true,c 2147483"
    "647,c 2147483647|true,c calc(1.5),c 2|true,c calc(-1.5),c -1|true,c calc(infinity),c 2147483647|fals"
    "e,,none|true,\\\\31 x 0,\\\\31 x 0|false,,none' ? 'CSSCOUNTEROK' : 'CSSCOUNTERBAD:' + ctv));</script"
    ">"
    /* css-content-3 §4.1's `quotes`: its grammar (CSS.supports and the specified serialization) and its computed
       value on the element and, inherited, on its child. The expected string is Chrome 155.0.8059.84's for this
       page (css16-chrome/fxqt1.html in the lane scratchpad). */
    "<p id=qtp><span id=qtc>x</span></p><script> var qtp = document.getElementById('qtp'), qtc = document"
    ".getElementById('qtc'), qto = [], qts = document.createElement('style'); document.head.appendChild(q"
    "ts); ['auto','none','\"a\" \"b\"','\"a\" \"b\" \"c\" \"d\"','\"a\"','\"a\" \"b\" \"c\"','match-paren"
    "t','inherit','\"a\" b',\"'a' \\\"b\\\"\",'AUTO','none \"a\" \"b\"','\"\\\\201C\" \"\\\\201D\"'].forE"
    "ach(function (v) { qts.textContent = '#qtp { quotes: ' + v + ' }'; qto.push(CSS.supports('quotes', v"
    ") + ',' + qts.sheet.cssRules[0].style.getPropertyValue('quotes') + ',' + getComputedStyle(qtp).quote"
    "s + ',' + getComputedStyle(qtc).quotes); }); var qtv = qto.join('|'); fetch('/api/cssquotes?v=' + (q"
    "tv === 'true,auto,auto,auto|true,none,none,none|true,\"a\" \"b\",\"a\" \"b\",\"a\" \"b\"|true,\"a\" "
    "\"b\" \"c\" \"d\",\"a\" \"b\" \"c\" \"d\",\"a\" \"b\" \"c\" \"d\"|false,,auto,auto|false,,auto,auto|"
    "false,,auto,auto|true,inherit,auto,auto|false,,auto,auto|true,\"a\" \"b\",\"a\" \"b\",\"a\" \"b\"|tr"
    "ue,auto,auto,auto|false,,auto,auto|true,\"\342\200\234\" \"\342\200\235\",\"\342\200\234\" \"\342"
    "\200\235\",\"\342\200\234\" \"\342\200\235\"' ? 'CSSQUOTESOK' : 'CSSQUOTESBAD:' + qtv));</script>"
    /* The one CSS number serializer (core/css/css_length.c) where CSSOM §6.7.2 "Serializing CSS Values" and Chrome
       differ: 21.34375 is `21.3438`, 1234567 is `1.23457e+06`, 0.0000005 is `5e-07` and 123456.5 is `123456`
       (six significant digits; §6.7.2 rounds to six decimals and uses no exponent), over a specified and a
       computed length, opacity, a media feature and a Typed OM value. The expected string
       is Chrome 155.0.8059.84's for this page (css16-chrome/fxnum1.html in the lane scratchpad). */
    "<div id=nmh style=\"width:100px\"></div><script> var nmo = [], nmh = document.getElementById('nmh');"
    " ['21.34375px','1234567px','0.0000005px','0.000123px','123456.5px','-0px','33.3333333px','-21.34375p"
    "x'].forEach(function (v) { var d = document.createElement('div'); nmh.appendChild(d); d.style.margin"
    "Left = v; d.style.opacity = '0.1234567'; nmo.push(d.style.marginLeft + ',' + getComputedStyle(d).mar"
    "ginLeft + ',' + getComputedStyle(d).opacity); }); nmo.push(matchMedia('(min-width: 21.34375px)').med"
    "ia, CSS.px(1234567).toString()); var nmv = nmo.join('|'); fetch('/api/cssnumber?v=' + (nmv === '21.3"
    "438px,21.3438px,0.123457|1.23457e+06px,1.23457e+06px,0.123457|5e-07px,5e-07px,0.123457|0.000123px,0."
    "000123px,0.123457|123456px,123456px,0.123457|0px,0px,0.123457|33.3333px,33.3333px,0.123457|-21.3438p"
    "x,-21.3438px,0.123457|(min-width: 21.3438px)|1.23457e+06px' ? 'CSSNUMBEROK' : 'CSSNUMBERBAD:' + nmv)"
    ");</script>"
    /* css-counter-styles-3 §9.2's CSSCounterStyleRule: which `@counter-style` preludes make a rule, each
       descriptor's grammar and serialization, Blink's cssText order, the attributes and the §9.2 setters. The
       expected string is Chrome 155.0.8059.84's for this page (css17-chrome/fxcs1.html in the lane scratchpad). */
    "<script>var cst = document.createElement('style'), cso = []; document.head.appendChild(cst); ['@coun"
    "ter-style foo { system: cyclic; symbols: a b c; }', '@counter-style DECIMAL { }', '@counter-style Di"
    "sc { }', '@counter-style none { }', '@counter-style LOWER-ROMAN { }', '@counter-style \\'foo\\' { }', "
    "'@counter-style \\\\66oo { }', '@counter-style foo bar { }', '@counter-style inherit { }', '@counter-s"
    "tyle a { system: fixed; }', '@counter-style a { system: fixed calc(1 + 2); }', '@counter-style a { s"
    "ystem: extends DECIMAL; }', '@counter-style a { system: extends none; }', '@counter-style a { system"
    ": numeric 3; }', '@counter-style a { symbols: a \\'b\\' \\'c\\' x\\\\79 ; }', '@counter-style a { symbols:"
    " url(x.png) a; }', '@counter-style a { symbols: 1; }', '@counter-style a { symbols: none; }', '@coun"
    "ter-style a { symbols: inherit; }', '@counter-style a { additive-symbols: a 10, \\'b\\' 3; }', '@count"
    "er-style a { additive-symbols: 5 a, 5 b; }', '@counter-style a { additive-symbols: 1e1 a; }', '@coun"
    "ter-style a { additive-symbols: 0 z; }', '@counter-style a { negative: \\'(\\' \\')\\'; }', '@counter-st"
    "yle a { negative: a b c; }', '@counter-style a { range: 1 10, 20 infinite; }', '@counter-style a { r"
    "ange: 10 1; }', '@counter-style a { range: 99999999999 infinite; }', '@counter-style a { range: INFI"
    "NITE 3; }', '@counter-style a { range: AUTO; }', '@counter-style a { range: calc(1) 5; }', '@counter"
    "-style a { pad: \\'0\\' 3; }', '@counter-style a { pad: -1 \\'0\\'; }', '@counter-style a { pad: +3 \\'0\\'"
    "; }', '@counter-style a { speak-as: SPELL-OUT; }', '@counter-style a { speak-as: DECIMAL; }', '@coun"
    "ter-style a { speak-as: none; }', '@counter-style a { speak-as: AUTO; }', '@counter-style a { fallba"
    "ck: NONE; }', '@counter-style a { color: red; SYMBOLS: Q; symbols: a !important; }', '@counter-style"
    " a { fallback: x; speak-as: words; pad: 2 \\'z\\'; range: 1 2; suffix: \\'s\\'; prefix: \\'p\\'; negative:"
    " \\'n\\'; additive-symbols: 1 q; symbols: s; system: cyclic; }', '@counter-style a { symbols: \\'\\\\A\\';"
    " prefix: \\'\\\\9\\'; }', '@counter-style a;'].forEach(function (t) { cst.textContent = t; var l = cst.s"
    "heet.cssRules; cso.push(l.length ? l[0].cssText : '-'); }); [['@counter-style a { system: cyclic; sy"
    "mbols: x y; }', 'name', 'b'], ['@counter-style a { }', 'name', 'decimal'], ['@counter-style a { }', "
    "'name', 'LOWER-ROMAN'], ['@counter-style a { }', 'name', ' pad '], ['@counter-style a { }', 'name', "
    "'\\\\66 oo'], ['@counter-style a { }', 'name', 'NONE'], ['@counter-style a { system: cyclic; symbols: "
    "x y; }', 'system', 'numeric'], ['@counter-style a { system: fixed; symbols: x y; }', 'system', 'fixe"
    "d 5'], ['@counter-style a { system: extends decimal; }', 'system', 'extends lower-roman'], ['@counte"
    "r-style a { symbols: x; }', 'system', 'symbolic'], ['@counter-style a { symbols: x; }', 'system', 'c"
    "yclic'], ['@counter-style a { system: numeric; symbols: x y; }', 'symbols', 'q'], ['@counter-style a"
    " { system: numeric; symbols: x y; }', 'symbols', 'q r s'], ['@counter-style a { system: additive; ad"
    "ditive-symbols: 1 i; }', 'symbols', 'q'], ['@counter-style a { system: extends decimal; }', 'symbols"
    "', 'q'], ['@counter-style a { system: additive; additive-symbols: 1 i; }', 'additiveSymbols', '1 i, "
    "5 v'], ['@counter-style a { system: cyclic; symbols: x; }', 'additiveSymbols', '5 v'], ['@counter-st"
    "yle a { system: cyclic; symbols: x; }', 'prefix', '\\'<\\''], ['@counter-style a { system: cyclic; sym"
    "bols: x; }', 'prefix', '1'], ['@counter-style a { system: cyclic; symbols: x; }', 'prefix', ' \\'<\\' "
    " '], ['@counter-style a { system: cyclic; symbols: x; }', 'prefix', '\\'<\\';'], ['@counter-style a { "
    "system: cyclic; symbols: x; }', 'range', '5 1'], ['@counter-style a { system: cyclic; symbols: x; }'"
    ", 'pad', '\\'0\\' 4'], ['@counter-style a { system: cyclic; symbols: x; }', 'speakAs', 'Bullets'], ['@"
    "counter-style a { system: cyclic; symbols: x; }', 'fallback', 'UPPER-ROMAN']].forEach(function (c, i"
    ") { cst.textContent = '/*' + i + '*/' + c[0]; var r = cst.sheet.cssRules[0]; r[c[1]] = c[2]; cso.pus"
    "h(r.cssText); }); cst.textContent = '@counter-style a { fallback: x; speak-as: words; pad: 2 \"z\"; ra"
    "nge: 1 2; suffix: \"s\"; prefix: \"p\"; negative: \"n\"; additive-symbols: 1 q; symbols: s; system: cyclic"
    "; }'; var csr = cst.sheet.cssRules[0]; cso.push([csr.type, csr instanceof CSSCounterStyleRule, CSSRu"
    "le.COUNTER_STYLE_RULE, csr.name, csr.system, csr.symbols, csr.additiveSymbols, csr.negative, csr.pre"
    "fix, csr.suffix, csr.range, csr.pad, csr.speakAs, csr.fallback, Object.getOwnPropertyNames(CSSCounte"
    "rStyleRule.prototype).join(' ')].join(',')); var csv = cso.join('|'); fetch('/api/csscounterstyle?v="
    "' + (csv === '@counter-style foo { system: cyclic; symbols: a b c; }|-|-|-|@counter-style lower-roma"
    "n { }|-|@counter-style foo { }|-|-|@counter-style a { system: fixed 1; }|@counter-style a { system: "
    "fixed calc(3); }|@counter-style a { system: extends decimal; }|@counter-style a { }|@counter-style a"
    " { }|@counter-style a { symbols: a \"b\" \"c\" xy; }|@counter-style a { }|@counter-style a { }|@counter-"
    "style a { symbols: none; }|@counter-style a { }|@counter-style a { additive-symbols: 10 a, 3 \"b\"; }|"
    "@counter-style a { }|@counter-style a { }|@counter-style a { additive-symbols: 0 z; }|@counter-style"
    " a { negative: \"(\" \")\"; }|@counter-style a { }|@counter-style a { range: 1 10, 20 infinite; }|@count"
    "er-style a { }|@counter-style a { range: 2147483647 infinite; }|@counter-style a { range: infinite 3"
    "; }|@counter-style a { range: auto; }|@counter-style a { range: calc(1) 5; }|@counter-style a { pad:"
    " 3 \"0\"; }|@counter-style a { }|@counter-style a { pad: 3 \"0\"; }|@counter-style a { speak-as: SPELL-O"
    "UT; }|@counter-style a { speak-as: decimal; }|@counter-style a { }|@counter-style a { speak-as: auto"
    "; }|@counter-style a { }|@counter-style a { symbols: Q; }|@counter-style a { system: cyclic; symbols"
    ": s; additive-symbols: 1 q; negative: \"n\"; prefix: \"p\"; suffix: \"s\"; pad: 2 \"z\"; range: 1 2; fallbac"
    "k: x; speak-as: words; }|@counter-style a { symbols: \"\\\\a \"; prefix: \"\\\\9 \"; }|-|@counter-style b { "
    "system: cyclic; symbols: x y; }|@counter-style a { }|@counter-style lower-roman { }|@counter-style a"
    " { }|@counter-style foo { }|@counter-style a { }|@counter-style a { system: cyclic; symbols: x y; }|"
    "@counter-style a { system: fixed 5; symbols: x y; }|@counter-style a { system: extends lower-roman; "
    "}|@counter-style a { system: symbolic; symbols: x; }|@counter-style a { symbols: x; }|@counter-style"
    " a { system: numeric; symbols: x y; }|@counter-style a { system: numeric; symbols: q r s; }|@counter"
    "-style a { system: additive; symbols: q; additive-symbols: 1 i; }|@counter-style a { system: extends"
    " decimal; }|@counter-style a { system: additive; additive-symbols: 1 i; }|@counter-style a { system:"
    " cyclic; symbols: x; additive-symbols: 5 v; }|@counter-style a { system: cyclic; symbols: x; prefix:"
    " \"<\"; }|@counter-style a { system: cyclic; symbols: x; }|@counter-style a { system: cyclic; symbols:"
    " x; prefix: \"<\"; }|@counter-style a { system: cyclic; symbols: x; }|@counter-style a { system: cycli"
    "c; symbols: x; }|@counter-style a { system: cyclic; symbols: x; pad: 4 \"0\"; }|@counter-style a { sys"
    "tem: cyclic; symbols: x; speak-as: bullets; }|@counter-style a { system: cyclic; symbols: x; fallbac"
    "k: upper-roman; }|11,true,11,a,cyclic,s,1 q,\"n\",\"p\",\"s\",1 2,2 \"z\",words,x,name system symbols additi"
    "veSymbols negative prefix suffix range pad speakAs fallback constructor' ? 'CSSCOUNTERSTYLEOK' : 'CS"
    "SCOUNTERSTYLEBAD:' + csv));</script>"
    /* SVG 2's stroke-dasharray with css-values-4 §10 math functions as items: CSS.supports, the specified value (each
       math item as §10.13 writes it) and the computed value, in a sheet and a presentation attribute. The expected
       string is Chrome 155.0.8059.84's for this page (css17-chrome/fxda1.html in the lane scratchpad). */
    "<svg id=dsv style=\"font-size: 10px\" width=10 height=10><circle id=dsa r=4 stroke-dasharray=\"calc(12."
    "56) 25.12\"></circle><circle id=dsb r=4></circle></svg><script>var dss = document.createElement('styl"
    "e'), dso = [], dsb = document.getElementById('dsb'); document.head.appendChild(dss); dso.push(getCom"
    "putedStyle(document.getElementById('dsa')).strokeDasharray); ['calc(12.56) 25.12', 'calc(1px + 2px),"
    " 3', 'calc(50% - 1px) 2', 'calc(1em) calc(2)', '1 calc(-3)', 'calc(1) , 2', 'calc(2px * 3) calc(10% "
    "+ 2em)', 'calc(1px + 1s) 2', 'min(1px, 2px) max(3, 4)', 'calc(1 + 2) calc(3)', 'calc(infinity) 1', '"
    "calc(1.5)', '1 2 calc(3%)', 'calc(1) calc(2px)', '-1 2', 'calc(5deg) 1'].forEach(function (v) { dss."
    "textContent = '#dsb { stroke-dasharray: ' + v + ' }'; dso.push(CSS.supports('stroke-dasharray', v) +"
    " ',' + dss.sheet.cssRules[0].style.getPropertyValue('stroke-dasharray') + ',' + getComputedStyle(dsb"
    ").strokeDasharray); }); dss.textContent = ''; dsb.setAttribute('stroke-dasharray', 'calc(1px + 2px) "
    "calc(3) 4'); dso.push(getComputedStyle(dsb).strokeDasharray); dsb.setAttribute('stroke-dasharray', '"
    "calc(1px + 1s) 4'); dso.push(getComputedStyle(dsb).strokeDasharray); var dsv = dso.join('|'); fetch("
    "'/api/cssdasharray?v=' + (dsv === 'calc(12.56px), 25.12px|true,calc(12.56), 25.12,calc(12.56px), 25."
    "12px|true,calc(3px), 3,3px, 3px|true,calc(50% - 1px), 2,calc(50% - 1px), 2px|true,calc(1em), calc(2)"
    ",10px, calc(2px)|true,1, calc(-3),1px, calc(-3px)|true,calc(1), 2,calc(1px), 2px|true,calc(6px), cal"
    "c(10% + 2em),6px, calc(10% + 20px)|false,,none|true,calc(1px), calc(4),1px, calc(4px)|true,calc(3), "
    "calc(3),calc(3px), calc(3px)|true,calc(infinity), 1,calc(3.40282e+38px), 1px|true,calc(1.5),calc(1.5"
    "px)|true,1, 2, calc(3%),1px, 2px, 3%|true,calc(1), calc(2px),calc(1px), 2px|false,,none|false,,none|"
    "3px, calc(3px), 4px|none' ? 'CSSDASHARRAYOK' : 'CSSDASHARRAYBAD:' + dsv));</script>"
    /* ---- CSS Compatibility Standard §3.1 "CSS At-rules": the `-webkit-` prefixed at-rules "must be supported as
       aliases of the corresponding unprefixed at-rules" — a NAME RESOLUTION: the same interface, `type`,
       `<keyframes-name>` grammar and body, and the one thing that differs.
       SEVEN AT-RULES, EXACTLY TWO CSSOM RULES. `spin` is the alias and `spin2` the unprefixed rule beside it,
       so serialization is a comparison. `@-moz-keyframes` and `@-ms-viewport` are another vendor's extensions
       (CSS 2.1 §4.1.2.1 "Vendor-specific extensions" reserves them, §4.2 "Rules for handling parsing errors"
       ignores them); `@-webkit-keyframes none` meets §3's `<keyframes-name>` exclusion, so the alias resolves
       BEFORE the prelude is parsed. `@three-dee` (CSS 2.1 §4.2's own example, with its nested
       `@background-lighting`) and `@medium` are unprefixed at-keywords no specification defines, judged by CSS
       Syntax Level 3 §8 "CSS stylesheets": "any at-rule [that] is not recognized … discard that rule". Both
       bodies hold a rule that would be a CSSRule at top level, so a build that drops the head and keeps the
       contents moves the LENGTH, which the token's first field carries.
       THE EXPECTED STRINGS ARE REAL CHROME 148.0.7778.167's for this sheet: CSSOM §6.4's CSSKeyframesRule arm
       names the literal `"@keyframes "` and predates §3.1, so the serialization half is a measurement. */
    "<style id=kfsheet>"
    "@-webkit-keyframes spin { from { opacity: 0 } to { opacity: 1 } }"
    "@keyframes spin2 { 0%, 50% { opacity: 0 } }"
    "@-moz-keyframes spin3 { from { opacity: 0 } }"
    "@-webkit-keyframes none { from { opacity: 0 } }"
    "@-ms-viewport { width: device-width }"
    "@three-dee { @background-lighting { azimuth: 30deg; elevation: 190deg; } h1 { color: red } }"
    "@medium { .cs-bp { height: auto } }"
    "</style>"
    /* TWO ROWS BECAUSE THESE ARE TWO INDEPENDENT CLAIMS, the same arrangement `/api/cssprop` above takes: what
       the alias PRODUCES (one CSSKeyframesRule, §6.4.2's `type` 7, §6.3.2's `name`, its `<keyframe-block>`s
       canonicalised by §6.2.2 — `from` reads back as `0%`) and what §6.4 SERIALIZES. A build could get the
       object right and emit `@keyframes` for it, and one boolean over both would not say which. */
    "<script>var kfr = document.getElementById('kfsheet').sheet.cssRules;"
    "var kv = kfr.length + '|' + (kfr[0] instanceof CSSKeyframesRule) + '|' + kfr[0].type + '|' + kfr[0].name"
    " + '|' + kfr[0].cssRules.length + '|' + kfr[0].cssRules[0].keyText + '|' + kfr[1].name;"
    "fetch('/api/csswkkf?v=' + (kv === '2|true|7|spin|2|0%|spin2' ? 'WKKFOK' : 'WKKFBAD:' + kv));"
    "var kt = kfr[0].cssText + '~' + kfr[1].cssText;"
    "fetch('/api/csswkkfText?v=' + (kt === '@-webkit-keyframes spin { \\n  0% { opacity: 0; }\\n"
    "  100% { opacity: 1; }\\n}~@keyframes spin2 { \\n  0%, 50% { opacity: 0; }\\n}'"
    " ? 'WKKFTEXTOK' : 'WKKFTEXTBAD:' + kt));</script>"
    /* §6.1's FOUR ATTRIBUTES AND ITS SERIALIZATION, READ FROM THE PAGE. They are IDL getters, so the read is
       page code on the trampolined chain (a C activation has no flow base, and `JS_GetPropertyInternal`
       refuses to run a getter from one); `document.styleSheets`, `cssRules`, the indexed getter and the rule
       objects are the whole route, so a member missing from §6.1's prototype fails here.
       ONLY A TOKEN CROSSES THE URL: the query percent-encode set encodes space, `"`, `<` and `>`, so a syntax
       string shipped as a value is an assertion about the encoder. The expected bytes are JS literals, and the
       failing arm carries the actual value.
       TWO FETCHES, TWO CLAIMS — what the attributes ANSWER and what §6.1's serialization EMITS.
       NO FORK: every value is concrete. The joined string leads with the rule COUNT, because §3 says neither
       an unknown descriptor nor an unreadable syntax invalidates the rule (all five are in `cssRules`), and it
       ends with the two syntaxes that reach §3.1's initial by two routes. `type` is 0 because §6.4.2's table
       is frozen and this interface is not in it. */
    "<script>var pss = document.getElementById('propsheet').sheet.cssRules;"
    "var pv = pss.length + '|' + pss[0].name + '|' + pss[0].syntax + '|' + pss[0].inherits + '|' +"
    " pss[0].initialValue + '|' + pss[0].type + '|' + pss[1].syntax + '|' + pss[1].inherits + '|' +"
    " pss[1].initialValue + '|' + pss[2].syntax + '|' + pss[3].syntax + '|' + pss[4].initialValue;"
    "fetch('/api/cssprop?v=' + (pv === '5|--pfull|<percentage>|false|0%|0|*|true|null|*|*|null'"
    " ? 'CSSPROPOK' : 'CSSPROPBAD:' + pv));"
    "var pt = pss[0].cssText + '~' + pss[1].cssText;"
    "fetch('/api/csspropText?v=' + (pt === '@property --pfull { syntax: \"<percentage>\"; inherits: false;"
    " initial-value: 0%; }~@property --pbare { syntax: \"*\"; inherits: true; }'"
    " ? 'CSSTEXTOK' : 'CSSTEXTBAD:' + pt));</script>"
    /* THE THIRD CLAIM: computed values under a registration. A non-inheriting property's undeclared value is
       its initial (`--pfull` is `0%` under a parent declaring `50%`); an inheriting one takes the parent's;
       `red` fails `<length>` and is invalid at computed-value time, so it defaults as `unset`, which for an
       inheriting property is the parent's `5px`; an element with no declaring ancestor gets the initial `3px`;
       the later `--plast` rule wins; and `--pmiss`, whose initial-value §3.3 ignored, and the unregistered
       `--pnone` both read as the empty string. */
    "<div id=pcvp><div id=pcvc></div><div id=pcvbad></div></div><div id=pcvo></div>"
    "<script>var pcv = function(i, p){ return getComputedStyle(document.getElementById(i)).getPropertyValue(p); };"
    "var cv = [pcv('pcvc', '--pfull'), pcv('pcvc', '--pinh'), pcv('pcvbad', '--pinh'), pcv('pcvo', '--pinh'),"
    " pcv('pcvo', '--plast'), pcv('pcvo', '--pmiss'), pcv('pcvo', '--pnone')].join('|');"
    "fetch('/api/csspropCv?v=' + (cv === '0%|5px|5px|3px|2px||' ? 'CSSCVOK' : 'CSSCVBAD:' + cv));</script>"
    /* css-fonts-4 §2.7's system-font arm, against what Chrome 155 answers (measured, headless Linux): every
       one of the six computes to `16px Arial`, weight 400; the longhands stay pending, so `style.fontFamily`
       reads "" and the block serializes `font: menu;`; a later `font-weight` still wins its own longhand. */
    "<script>var sf = document.createElement('div'); sf.style.font = 'menu'; document.body.appendChild(sf);"
    "var sfb = document.createElement('div'); sfb.style.cssText = 'font: message-box; font-weight: bold';"
    " document.body.appendChild(sfb);"
    "var sfc = getComputedStyle(sf), sv = [sfc.fontFamily, sfc.fontSize, sfc.fontWeight, sfc.fontStyle,"
    " sf.style.fontFamily, sf.style.cssText, getComputedStyle(sfb).fontWeight].join('|');"
    "fetch('/api/csssysfont?v=' + (sv === 'Arial|16px|400|normal||font: menu;|700' ? 'CSSSYSOK' : 'CSSSYSBAD:' + sv));"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
