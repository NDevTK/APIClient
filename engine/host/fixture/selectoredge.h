/* The selector edge document (engine/lexbor/source/lexbor/css/selectors, core/dom/selector_match.h): what the selector parser
   and matcher decide at the edges of Selectors 4. Each value is Chrome 159.0.8154.112's for this page's own bytes.
   - `nth`: the elements an An+B expression selects, by its spellings and with `of S`.
   - `lists`: forgiving and unforgiving lists, which drop an item or fail whole.
   - `names`: escapes, namespaces, attribute operators and their case flags.
   - `open`: blocks, functions and strings the end of the text closes.
   - `weight`: pairs of selectors of one element, whether the first outweighs the later one.
   - `text`: the serialization of a rule's selector.
   One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which
   test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_SELECTOREDGE_H
#define ENGINE_HOST_FIXTURE_SELECTOREDGE_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_SELECTOREDGE[] =
    "<!doctype html><html><body><ul id=u><li class=a>1</li><li>2</li><li class='a b'>3</li><li class=b>4</li><li class=a>5</li>"
    "<li></li><li class='a:b'>7</li><li class='1x'>8</li></ul><div id=r><p lang=en title='A b' data-e=''></p><b>x</b><p></p>"
    "<svg viewBox='0 0 1 1' xlink:href='#x'><linearGradient id=lg></linearGradient><a class=a></a></svg><input type=CHECKBOX checked><input disabled>"
    "<a href=/ class=a></a><span class='&eacute;'></span><i id='-9'></i></div><div class='g h'><p class='a b' id=x title=t></p></div>"
    "<style id=st></style><script>"
    "var D=document,x=D.getElementById('x'),U=D.getElementById('u'),R=D.getElementById('r'),e=D.getElementById('st');"
    "function I(s){try{return [].map.call(U.querySelectorAll(s),function(n){return [].indexOf.call(U.children,n)+1}).join('')||'-'}"
    "catch(y){return 'E'}}"
    "function Q(s){try{return R.querySelectorAll(s).length}catch(y){return 'E'}}"
    "function W(l){return l.map(function(s){s=s.split('|');e.textContent=s[0]+'{z-index:7}'+s[1]+'{z-index:8}';"
    "return getComputedStyle(x).zIndex==7?1:0}).join('.')}"
    "fetch('/api/seledge/nth?v='+['2n','2n+1','odd','EVEN','-n+3','n','+n','3','+3','-3','0','0n+2','0n','-2n+5','2n-1','2N + 1',"
    "'+2n+ 1','2n +1','2n+-1','+ 2n','- n','n+0','-0n+1','n-2','n- 2','n -2','-n-1','3n+100','+odd','2.0','2n+1.0','1e1','','n of .a',"
    "'2 of .a','2n+1 of .a,.b','even of li:not(.a)','2 OF .a','1of .a','2 of','of .a','-n+2 of :is(.b)','n+ 3of .a','2n/\\u002a\\u002a/+1','2 x','2n of','3 of .a.b,.b',"
    "'\\\\6e'].map(function(a){return I('li:nth-child('+a+')')}).join('.')+'_'+['nth-last-child(2)','nth-last-child(-n+2 of .a)',"
    "'nth-of-type(3)','nth-last-of-type(2n+7)','nth-of-type(2 of .a)','first-child','last-child','only-child','first-of-type','empty',"
    "'nth-child(2):nth-last-child(7)','NTH-CHILD(2)','nth-child( 2 )','nth-child'].map(function(a){return I('li:'+a)}).join('.'));"
    "fetch('/api/seledge/lists?v='+['li:is(.a,:zz,.b)','li:is(:zz)','li:is()','li:is(,.a)','li:where(.a,::before)','li:not(.a,:zz)',"
    "'li:not()','li:not(.a,.b)','li:has(:zz)','li:has()','li,:zz','li,','li:is(.a','li:not(:is(.a,:zz))','li:is(ul>.a,ol>.b)',"
    "'li:not(ul .a)','li:is(.a.b,.b:not(.a))','li:has(+.b)','li:has(~ .b)','li:has(>b)','li:not(:has(+li))','li:is(:is(.a),:zz)',"
    "'li:is(*)','*:is(.a)','li:nth-child(1 of :zz)','li:nth-child(1 of .a,:zz)','li:is(> .a)','li:has(:has(b))','li:is(&)','li&',"
    "'li:not(*)','li:is(.a ,\\n.b )','li:matches(.a)','li:-webkit-any(.a,.b)','li:any(.a)','li::before','li:before','>li',"
    "'li>','li >> li','li+','.a.','li..a','li#','li[','li:','li::','li:is(.a),li:is(:zz)'].map(I).join('.'));"
    "fetch('/api/seledge/names?v='+['p[title=\"A b\"]','p[title=\"a B\"]','p[title=\"a B\" i]','p[title=\"a B\"i]','p[title=\"a B\" s]',"
    "'p[title=\"A b\" I]','p[title~=A]','p[title~=\"A b\"]','p[title~=\"\"]','p[title^=\"\"]','p[title$=b]','p[title*=\" \"]','[lang|=e]',"
    "'[lang|=en]','p[data-e]','p[data-e=\"\"]','p[data-e^=\"\"]','p[DATA-E]','[TYPE=checkbox]','[type=\"checkbox\" s]','input[type=TEXT]',"
    "'p[title=A b]','p[title=1]','p[title=\\'A b\\'','[title!=a]','[ title ]','[title ~= b]','[*|title]','[|title]','[a|title]','*|p','|p',"
    "'a|p','*|*','svg|a','lineargradient','linearGradient','LINEARGRADIENT','svg a','P','[viewbox]','[viewBox]','.\\u00e9','.\\\\e9',"
    "'.\\\\e9 ','.\\\\0000e9','.\\\\00000e9','.\\\\E9','#\\\\-9','#-9','#\\\\2d 9','#-\\\\39','#--9','.\\\\61','.\\\\a','a\\\\:b',"
    "'\\\\70','\\\\p','p\\\\','p/\\u002a*/','p/\\u002a*/[title]','p/\\u002a*/ [title]','p /\\u002a*/b','p/\\u002a*/b','p+b','p~p','p ~ svg','b||p',"
    "'a:link','a:any-link','input:checked','input:disabled','input:enabled','p:EMPTY','svg:root','p:lang(en)',"
    "'p:lang(EN)','p:lang(e)','p:lang(\"en\")','p:lang(en,fr)','svg:lang(en)',':lang()','p:dir(ltr)','p:dir(rtl)','p:dir(LTR)','p:dir(x)',"
    "'svg:dir(ltr)','[href]','[*|href]','p:-webkit-any(b,p)','p:-webkit-any(b,:zz)','p:-webkit-any()','[title','[title=\"A b\"','.\\u2603',"
    "'p:nth-child(2 x)'].map(Q).join('.')+'_'+"
    "[I('.a\\\\:b'),I('.\\\\31x'),I('.\\\\31 x'),I('.1x'),I('.\\\\000031x')].join('.'));"
    "fetch('/api/seledge/open?v='+[':is(p',':not(p',':nth-child(2',':lang(en',':nth-child(2n of p',':has(b',':dir(ltr',':where(p,q',"
    "':nth-child(2n+',':is(',':host(p',':is(p:not(q',':-webkit-any(p','p[title=\"A b','[title=A','[title=A i','[title=','[title|']"
    ".map(Q).join('.'));"
    "fetch('/api/seledge/weight?v='+W([':nth-child(1 of #x,.a)|.a.b.a.b',':nth-child(1 of .q,.a)|.a.b',':nth-last-child(1 of p)|p.a',"
    "':nth-of-type(1)|p',':where(.a.b:first-child) p|*',':where(.a)|*',':where(.a)|p',':is(:where(#x),p)|p',':not(:where(#x.z))|*',"
    "':is(.a,:zz)|p.a',':is(.a,:zz,#x)|.a.b',':is(.a,#zz)|.a.b.a',':has(q)|p',':not(:has(q))|p',':not(:has(#q))|.a.b',"
    "':not(p q,#z)|.a.b.a','[title]|p','[title][id]|.a','.a:not(*)|p','.a:not(q)|.b','*.a|.a','p:first-child:last-child|p.a',"
    "'div>p|p','html body div p|.a','.a|html body div p',':root .a|.a',':root .a|.b.a','.a.a.a|.a.b','#x|.a.b.a.b.a.b.a.b.a.b.a.b',"
    "'.a.a.a.a.a.a.a.a.a.a.a.a.a.a.a.a.a.a|#x',':is(p,.a)|p',':is(p,.a)|.a','\\\\.q,.a|p','p:only-child|p:not(q)',':-webkit-any(#x)|.a.b',':-webkit-any(p)|p',"
    "':dir(ltr)|p',':nth-last-of-type(1)|p']));"
    "e.textContent='';fetch('/api/seledge/text?v='+encodeURIComponent(['LI:Nth-Child( 2N + 1 )','li:nth-child(odd)','li:nth-child(EVEN)',"
    "'li:nth-child(+3)','li:nth-child(-n+0)','li:nth-child(n)','li:nth-child(0n+3)','li:nth-child(-0n-3)','li:nth-child(2n of .a , .b)',"
    "'li:is(.a,:zz , .b)','li:is(:zz)','li:not(.a , .b)','.a>.b','.a   .b','.a+.b~.c','a,b','*.a','*','*|a','*:hover','A::BEFORE',"
    "'a:before','a:AFTER','[ title = x ]','[title=\"x\" I]','[title=\\'q\"r\\']','[title=x s]','.\\\\31 a','#\\\\-','.a\\\\.b','.\\\\e9 q',"
    "':HOVER',':lang(EN)','.\\\\0','.\\\\d800','.a\\\\','::-webkit-Foo','a::first-letter','a:Is(B,C)','a:has(> b)','a:has(b , + c)',"
    "'.\\\\a b','.a\\\\/b','.\\\\-a','.-\\\\31 ','.--x','[*|t]','[|t]','a:where( )','a:-webkit-any(B , c)',':lang(e\\\\6e)',"
    "'linearGradient','|p','*|p','[|t=x]','a|b','|*',':dir(LTR)','INPUT[TYPE=Text]','li:nth-last-child(-2n-1)','.\\u2603','[t'].map(function(s){e.textContent=s+'{}';"
    "return e.sheet.cssRules.length?e.sheet.cssRules[0].selectorText:'E'}).join('\\t')));"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
