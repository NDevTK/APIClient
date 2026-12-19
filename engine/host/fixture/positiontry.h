/* THE POSITION-TRY DOCUMENT (`positiontry`): CSS Anchor Positioning 1 §6.4 "The @position-try Rule" and §8.1 "The
   CSSPositionTryRule interface" through the CSSOM: which preludes make a rule, where one is kept, which
   declarations its body accepts, its cssText, name and style, the descriptor attributes and their order, the
   [PutForwards] and setProperty writes, and insertRule. The expected string is Chrome 155.0.8059.84's reading of
   this page under the paint6 profile (css20-chrome/ptfx.html in the lane scratchpad). Values that need an anchor
   positioning grammar (anchor(), anchor-size(), anchor-center, position-anchor, position-area) are not in it.
   A second fetch reads §6.6.1's setProperty priority and cssText `!important` on an @position-try and a keyframe
   (css20-chrome/ptimp.html).
   One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which
   test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_POSITIONTRY_H
#define ENGINE_HOST_FIXTURE_POSITIONTRY_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_POSITIONTRY[] =
    "<!doctype html><html><head></head><body><style id=pts> @position-try --a { top: 1px; left: 2px; --x: 1px"
    "; color: red; margin: 2px !important; inset: 1px 2px; } @position-try --\\{ {} @position-try { top: 1px "
    "} @position-try foo { top: 1px } @position-try --a --b { top: 1px } @position-try --c; @position-try --D"
    " { margin-top: 1px; margin-bottom: 2px; place-self: center end; max-height: none; inset-inline: auto; bo"
    "ttom: revert; right: revert-layer; height: inherit } @media all { @position-try --m { top: 3px } } .x { "
    "@position-try --n { top: 4px } } @layer L { @position-try --l { top: 6px } } @position-try --e { top: 1p"
    "x; @media print { top: 2px } bottom: 3px; } @POSITION-TRY --up { top: 7px } @position-try -- { top: 1px "
    "} @position-try \\2d\\2d x { top: 2px } @position-try --g { margin-top: 1px; margin-right: 1px; margin-b"
    "ottom: 1px; margin-left: 1px; top: 0; right: 0; bottom: 0; left: 0 } @position-try --h { inset: 1px; ins"
    "et-block-start: 2px; place-self: center; justify-self: end } @position-try --i { margin: var(--m); top: "
    "var(--t, 1px); width: min-content; min-inline-size: 3em } </style> <script> var o = [], rules = document"
    ".getElementById('pts').sheet.cssRules, i, j; o.push(rules.length); for (i = 0; i < rules.length; i++) { "
    "  var r = rules[i], line = r.constructor.name + ':' + r.type + ':' + r.cssText;   if (r instanceof CSSPo"
    "sitionTryRule) line += ':' + r.name + ':' + r.style.length;   if (r.cssRules) for (j = 0; j < r.cssRules"
    ".length; j++) line += '[' + r.cssRules[j].cssText + ']';   o.push(line); } var pr = rules[0], d = pr.sty"
    "le; o.push(d.top + ',' + d.left + ',' + d.getPropertyValue('color') + ',' + typeof d.color + ',' + (d =="
    "= pr.style) + ',' + (d.parentRule === pr) + ',' + Object.prototype.toString.call(d)); d.setProperty('col"
    "or', 'blue'); o.push(d.cssText); d.setProperty('bottom', '9px'); o.push(d.cssText); d.setProperty('--y',"
    " '1'); o.push(d.cssText); d.cssText = 'color:red;top:10px;margin:1px 2px;'; o.push(d.cssText + ':' + d.l"
    "ength); pr.style = 'left: 3px'; o.push(pr.cssText); d.marginTop = '5px'; o.push(d.cssText); d.left = nul"
    "l; d.removeProperty('margin-top'); o.push(d.cssText); d['margin-left'] = '6px'; d.insetInlineStart = '7p"
    "x'; o.push(d.cssText + ':' + d.marginLeft + ':' + d['inset-inline-start']); d.setProperty('position', 'a"
    "bsolute'); d.setProperty('display', 'block'); o.push(d.cssText + ':' + d.getPropertyValue('display')); o"
    ".push(d.item(0) + ',' + d[0] + ',' + (0 in d) + ',' + Object.keys(d).length); pr.name = '--zz'; o.push(p"
    "r.name); o.push(Object.getOwnPropertyNames(CSSPositionTryDescriptors.prototype).join(',')); o.push(Objec"
    "t.getOwnPropertyNames(CSSPositionTryRule.prototype).join(',')); o.push(Object.getPrototypeOf(CSSPosition"
    "TryDescriptors.prototype) === CSSStyleDeclaration.prototype); o.push(Object.getPrototypeOf(CSSPositionTr"
    "yRule.prototype) === CSSRule.prototype); o.push(CSSPositionTryRule.prototype[Symbol.toStringTag] + ',' +"
    " CSSPositionTryDescriptors.prototype[Symbol.toStringTag]); o.push((function () { try { new CSSPositionTr"
    "yRule(); return 'ok'; } catch (e) { return e.name; } })()); var dd = Object.getOwnPropertyDescriptor(CSS"
    "PositionTryDescriptors.prototype, 'positionArea'); o.push(typeof dd.get + ',' + typeof dd.set + ',' + dd"
    ".enumerable + ',' + dd.configurable); var sh = new CSSStyleSheet(); ['@position-try --i { top: 1px }', '"
    "@position-try --j', '@position-try --k {}', '@position-try k {}'].forEach(function (t) {   try { sh.inse"
    "rtRule(t, sh.cssRules.length); o.push(sh.cssRules[sh.cssRules.length - 1].cssText); } catch (e) { o.push"
    "(e.name); } }); var pv = o.join('|'); </script><script>fetch('/api/positiontry?v=' + (pv === \"13|CSSPos"
    "itionTryRule:0:@position-try --a { inset: 1px 2px; }:--a:4|CSSPositionTryRule:0:@position-try --\\\\{ { "
    "}:--\\\\{:0|CSSPositionTryRule:0:@position-try --D { margin-top: 1px; margin-bottom: 2px; place-self: ce"
    "nter end; max-height: none; inset-inline: auto; bottom: revert; right: revert-layer; height: inherit; }:"
    "--D:10|CSSMediaRule:4:@media all {\\n  @position-try --m { top: 3px; }\\n}[@position-try --m { top: 3px;"
    " }]|CSSStyleRule:1:.x { }|CSSLayerBlockRule:0:@layer L {\\n  @position-try --l { top: 6px; }\\n}[@positi"
    "on-try --l { top: 6px; }]|CSSPositionTryRule:0:@position-try --e { top: 1px; bottom: 3px; }:--e:2|CSSPos"
    "itionTryRule:0:@position-try --up { top: 7px; }:--up:1|CSSPositionTryRule:0:@position-try -- { top: 1px;"
    " }:--:1|CSSPositionTryRule:0:@position-try --x { top: 2px; }:--x:1|CSSPositionTryRule:0:@position-try --"
    "g { margin: 1px; inset: 0px; }:--g:8|CSSPositionTryRule:0:@position-try --h { inset: 1px; inset-block-st"
    "art: 2px; place-self: center end; }:--h:7|CSSPositionTryRule:0:@position-try --i { margin: var(--m); top"
    ": var(--t, 1px); width: min-content; min-inline-size: 3em; }:--i:7|1px,2px,,undefined,true,true,[object "
    "CSSPositionTryDescriptors]|inset: 1px 2px;|inset: 1px 2px 9px;|inset: 1px 2px 9px;|top: 10px; margin: 1p"
    "x 2px;:5|@position-try --a { left: 3px; }|left: 3px; margin-top: 5px;|left: 3px;|left: 3px; margin-left:"
    " 6px; inset-inline-start: 7px;:6px:7px|left: 3px; margin-left: 6px; inset-inline-start: 7px;:|left,undef"
    "ined,false,0|--a|margin,marginTop,marginRight,marginBottom,marginLeft,marginBlock,marginBlockStart,margi"
    "nBlockEnd,marginInline,marginInlineStart,marginInlineEnd,margin-top,margin-right,margin-bottom,margin-le"
    "ft,margin-block,margin-block-start,margin-block-end,margin-inline,margin-inline-start,margin-inline-end,"
    "inset,insetBlock,insetBlockStart,insetBlockEnd,insetInline,insetInlineStart,insetInlineEnd,top,left,righ"
    "t,bottom,inset-block,inset-block-start,inset-block-end,inset-inline,inset-inline-start,inset-inline-end,"
    "width,minWidth,maxWidth,height,minHeight,maxHeight,blockSize,minBlockSize,maxBlockSize,inlineSize,minInl"
    "ineSize,maxInlineSize,min-width,max-width,min-height,max-height,block-size,min-block-size,max-block-size"
    ",inline-size,min-inline-size,max-inline-size,placeSelf,alignSelf,justifySelf,place-self,align-self,justi"
    "fy-self,positionAnchor,position-anchor,positionArea,position-area,constructor|name,style,constructor|tru"
    "e|true|CSSPositionTryRule,CSSPositionTryDescriptors|TypeError|function,function,true,true|@position-try "
    "--i { top: 1px; }|SyntaxError|@position-try --k { }|SyntaxError\" ? 'PTOK' : 'PTBAD:' + encodeURICompone"
    "nt(pv)));</script><style id=ptimp> @keyframes kimp { 50% { top: 1px; } } @position-try --imp { top: 1px;"
    " } </style> <script> var io = [], irules = document.getElementById('ptimp').sheet.cssRules; var ikr = ir"
    "ules[0].cssRules[0], ikf = ikr.style, ipr = irules[1], ipt = ipr.style; ipt.setProperty('left', '2px', '"
    "important'); io.push(ipr.cssText + ':' + ipt.getPropertyPriority('left') + ':' + ipt.length); ipt.setPro"
    "perty('left', '3px'); io.push(ipr.cssText); ipt.setProperty('bottom', '4px', 'important'); ipt.cssText ="
    " ipt.cssText; io.push(ipr.cssText); ipt.cssText = 'top: 5px !important; left: 6px'; io.push(ipr.cssText)"
    "; ikf.setProperty('left', '2px', 'important'); io.push(ikr.cssText + ':' + ikf.getPropertyPriority('left"
    "')); ikf.cssText = 'top: 5px !important; left: 6px'; io.push(ikr.cssText); irules[0].appendRule('60% { t"
    "op: 5px !important; left: 6px }'); io.push(irules[0].cssRules[1].cssText); var iv = io.join('|'); </scri"
    "pt><script>fetch('/api/positiontryimp?v=' + (iv === \"@position-try --imp { top: 1px; left: 2px !importa"
    "nt; }:important:2|@position-try --imp { top: 1px; left: 3px; }|@position-try --imp { top: 1px; left: 3px"
    "; }|@position-try --imp { left: 6px; }|50% { top: 1px; left: 2px !important; }:important|50% { left: 6px"
    "; }|60% { left: 6px; }\" ? 'PTIMPOK' : 'PTIMPBAD:' + encodeURIComponent(iv)));</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
