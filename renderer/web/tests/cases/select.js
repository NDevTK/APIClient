// DOM §4.2.6 querySelector and querySelectorAll, §4.9 matches and closest, §4.2.10 a static NodeList.
const html = document.appendChild(document.createElement("html"));
const body = html.appendChild(document.createElement("body"));
body.innerHTML = `<div id=a class="x y"><p class=x>1</p><p id=b>2<span class=y></span></p></div>
<ul id=l><li>1<li class=x>2<li>3</ul><form><input id=i1 name=n type=checkbox checked><input id=i2 disabled>
<input id=i3 placeholder=p><input id=i4 required readonly><select id=s><option id=o1>1<option id=o2 selected>2</select>
<select id=t><option id=o3 disabled>1<option id=o4>2<option id=o5>3</select><textarea id=ta></textarea>
<fieldset disabled><legend><button id=b1></button></legend><button id=b2></button></fieldset><button id=b3 type=button></button></form>
<a id=h1 href=q>1</a><a id=h2>2</a><details id=d open></details><details id=e></details><progress id=p1></progress>
<progress id=p2 value=1></progress><x-y id=c1></x-y><input id=r1 type=radio name=g><input id=r2 type=radio name=g>
<input id=r3 type=radio name=k checked><video id=v></video><div id=ce contenteditable><b id=ci></b></div>
<svg id=g viewBox="0 0 1 1"><linearGradient id=lg></linearGradient><a id=sa href=z></a></svg>`;
const show = list => [...list].map(e => e.id || e.localName).join(",");
const attempt = run => { try { return run(); } catch (e) { return `${e.name} ${e.code} ${e.message} ${e instanceof DOMException}`; } };

print(document.querySelector("p").id === "", document.querySelector("#b").id, document.querySelector(".none"));
print(show(document.querySelectorAll("*")).slice(0, 60), document.querySelectorAll("*").length);
for (const of of ["p", ".x", "#a .x", "#a > p + p", "li:nth-child(2)", "li:last-child, #a", "li:not(.x)", "div:has(span)", "[class~=y]",
  ":root", ":scope", ":scope > body", "html > body > :first-child", "::before", "p::before, #b", ":host", "&", "& > body", "#a, #a, div",
  "input:checked", ":checked", ":disabled", ":enabled", ":required", ":optional", ":read-only", ":read-write", ":placeholder-shown",
  ":link", ":any-link", ":visited", ":hover", ":focus", ":active", ":target", ":default", ":indeterminate", ":defined", ":not(:defined)",
  "[open]", ":open", ":empty", ":paused", ":playing", ":muted", "linearGradient", "lineargradient", "[viewbox]", "svg a", ":modal", ":popover-open",
  ":fullscreen", ":-webkit-autofill", ":autofill", ":-webkit-any-link", "::-webkit-foo", ":first-child:last-child", "*|p", "|p"])
  print(of, "=>", show(document.querySelectorAll(of)), document.querySelector(of) === (document.querySelectorAll(of)[0] ?? null));

for (const of of ["", " ", "1", "#1", ".", "a,", ",a", "> a", "a >", "a:foo", ":not()", "[a", "[a=]", "[a=b", "a|b", "p::foo", "a{}", "\"", "a b\n", "#a:has(", ":is()", ":is(!)", "a\\",
  "!", null, undefined, 1, {}, [], ["p", "li"]])
  print(JSON.stringify(of), attempt(() => show(document.querySelectorAll(of))), "|", attempt(() => document.querySelector(of)?.localName));
print(attempt(() => document.querySelector()), attempt(() => document.querySelector(Symbol())));
print(attempt(() => document.querySelector({ toString() { return "#b"; } }).id), attempt(() => document.querySelector({ toString() { throw 7; } })));

const a = document.getElementById("a"), b = document.getElementById("b"), span = document.querySelector("span");
print(show(a.querySelectorAll("p")), show(a.querySelectorAll("div p")), show(a.querySelectorAll(":scope > p")), show(a.querySelectorAll("#a")));
print(show(a.querySelectorAll("& > p")), show(a.querySelectorAll(":scope")), show(b.querySelectorAll("body span")), a.querySelector("li"));
print(b.matches("p"), b.matches("#a > p"), b.matches(":scope"), b.matches(".x"), b.matches("div :scope"), b.webkitMatchesSelector("p"));
print(attempt(() => b.matches("")), "|", attempt(() => b.matches("!")), "|", attempt(() => b.closest("p,")), "|", attempt(() => b.webkitMatchesSelector("!")));
print(span.closest("div").id, span.closest("span") === span, span.closest(".x").id, span.closest(":scope") === span, span.closest("li"), span.closest(":not(:scope)").id);
print(span.closest("html > *").localName, span.closest(":scope > *"), span.closest(":has(p)").id);

const list = document.querySelectorAll("#a p");
print(list instanceof NodeList, list.length, list[0] === list.item(0), list[2], list.item(2), Object.keys(list).join());
a.append(document.createElement("p"));
print(list.length, document.querySelectorAll("#a p").length, document.querySelectorAll("p") === document.querySelectorAll("p"));
b.remove();
print(list.length, list[1] === b, b.querySelector("span") === span, b.matches("p"), b.matches("div p"), b.matches(":root"), show(b.querySelectorAll(":root span")));
print(show(b.querySelectorAll(":scope > span")), b.closest("div"));

const f = document.createDocumentFragment();
f.append(document.createElement("p"), b);
print(f.querySelectorAll("p").length, f.querySelector("p + p").id, f.querySelectorAll(":scope").length, f.querySelectorAll(":scope > p").length);
print(f.querySelectorAll("* > p").length, f.querySelectorAll(":root").length, f.querySelectorAll("p:first-child").length, f.querySelectorAll(":scope span").length);
print(b.closest(":scope"), f.querySelectorAll("& > p").length, f.querySelectorAll(":not(:scope) > p").length, f.querySelectorAll(":is(:scope, x) > p").length);
print(attempt(() => f.querySelector("!")), "|", attempt(() => a.querySelectorAll("!")), "|", attempt(() => a.querySelector("")));

const other = document.implementation.createHTMLDocument("t");
other.body.innerHTML = "<P CLASS='A b' ID=Q>";
print(other.querySelectorAll(".A").length, other.querySelectorAll(".a").length, other.querySelectorAll("P#Q").length, other.querySelectorAll("#q").length);
const xml = document.implementation.createDocument("urn:x", "R");
xml.documentElement.appendChild(xml.createElementNS("urn:x", "Aa"));
print(xml.querySelectorAll("Aa").length, xml.querySelectorAll("aa").length, xml.querySelectorAll("R > Aa").length, xml.querySelectorAll("|Aa").length, xml.querySelectorAll("*|Aa").length);
const upper = document.createElementNS("http://www.w3.org/1999/xhtml", "DIV");
a.append(upper);
print(a.querySelectorAll("div").length, a.querySelectorAll("DIV").length, document.createElement("DIV").matches("DIV"));
for (const name of ["querySelector", "querySelectorAll", "matches", "closest", "webkitMatchesSelector"])
  print(name, Element.prototype[name].length, name in Document.prototype, name in DocumentFragment.prototype, name in Node.prototype);
