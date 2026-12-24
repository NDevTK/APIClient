// DOM §4.9 Interface Element: its names, its attributes, and what finds elements by theirs.
function tries(what, act) { try { print(what, "gives", act()); } catch (error) { print(what, "throws", error.name, error.message); } }
var XLINK = "http://www.w3.org/1999/xlink", SVG = "http://www.w3.org/2000/svg", HTML = "http://www.w3.org/1999/xhtml";
var a = document.createElement("a"); document.appendChild(a);
a.setAttribute("HREF", "x"); a.setAttribute("data-A", 1); a.setAttribute("b:c", "d"); print(a.getAttributeNames().join(), a.getAttribute("hReF"), a.getAttribute("none"), a.hasAttribute("DATA-a"), a.hasAttributes());
a.setAttributeNS(XLINK, "xlink:href", "1"); a.setAttributeNS(XLINK, "y:href", "2"); a.setAttributeNS(null, "UP", "3"); a.setAttributeNS("u:v", "q:w", "4"); a.setAttributeNS("", "e", "5");
print(a.getAttributeNames().join(), a.getAttribute("xlink:href"), a.getAttribute("UP"), a.getAttributeNS(null, "UP"), a.getAttributeNS("u:v", "w"), a.getAttribute("q:w"), a.getAttributeNS("", "e"), a.hasAttributeNS(XLINK, "href"), a.hasAttributeNS(XLINK, "xlink:href"));
a.setAttribute("xlink:href", "6"); print(a.getAttributeNS(XLINK, "href"), a.getAttributeNames().length);
a.removeAttribute("HREF"); a.removeAttributeNS("u:v", "w"); a.removeAttributeNS("u:v", "none"); print(a.getAttributeNames().join());
print(a.toggleAttribute("Open"), a.getAttribute("open") === "", a.toggleAttribute("open"), a.toggleAttribute("open", false), a.toggleAttribute("open", true), a.toggleAttribute("open", true), a.toggleAttribute("open", false), a.hasAttribute("open"));
["", "a b", "a=b", "a>b", "1", "é", "a/b", "<", '"'].forEach(function (name) { tries("setAttribute " + name, function () { return document.createElement("i").setAttribute(name, ""); }); });
["", "a b", "1a", "a<b", "a=b", ":", "_x", "-x", "é", "a:b:c", "a/b"].forEach(function (name) { tries("createElement " + name, function () { return document.createElement(name).localName; }); });
[[null, "a:b"], ["u", "a:"], ["u", ":b"], ["u", "a:b"], ["u", "xml:b"], ["u", "xmlns"], ["u", "xmlns:b"], ["http://www.w3.org/2000/xmlns/", "b"], ["http://www.w3.org/2000/xmlns/", "xmlns:b"], ["u", "a:b:c"], ["u", "0:a"], ["u", "a:0"], ["", "b"], [HTML, "h:DIV"], [SVG, "SVG"]].forEach(function (of) {
  tries("createElementNS " + of, function () { var e = document.createElementNS(of[0], of[1]); return [e.namespaceURI, e.prefix, e.localName, e.tagName, e.nodeName, e instanceof HTMLElement].join(); });
});
print(document.createElement("DiV").tagName, document.createElementNS(HTML, "DiV").tagName, document.createElementNS(SVG, "foreignObject").tagName, document.createElementNS(null, "a").constructor === Element);
var many = document.createElement("p"); for (var i = 0; i < 40; i++) many.setAttribute("n" + i, i); many.removeAttribute("n7"); many.setAttribute("n30", "x"); print(many.getAttributeNames().length, many.getAttribute("n30"), many.getAttribute("n39"), many.cloneNode().isEqualNode(many));
// What a clone or an element shares, neither sees the other write.
var one = document.createElement("b"); one.id = "i"; var two = one.cloneNode(); two.id = "j"; one.className = "k"; print(one.id, two.id, two.className === "", one.className);
// The collections are alive.
var root = document.createElement("div"); a.append(root); var tags = root.getElementsByTagName("I"), all = root.getElementsByTagName("*"), classes = root.getElementsByClassName(" x  y "), kids = root.children, nodes = root.childNodes, spaces = root.getElementsByTagNameNS(SVG, "*"), names = document.getElementsByName("n");
print(tags.length, all.length, classes.length, kids.length, nodes.length, spaces.length, names.length, tags[0], tags.item(0), nodes[0]);
var i1 = document.createElement("i"); i1.className = "y z\tx"; i1.id = "first"; root.append("t", i1); var s1 = document.createElementNS(SVG, "I"); i1.append(s1); s1.setAttribute("name", "n"); var i2 = document.createElement("i"); i2.setAttribute("name", "n"); root.append(i2);
print(tags.length, all.length, classes.length, kids.length, nodes.length, spaces.length, names.length, tags[1] === i2, tags.item(2), nodes[1] === i1, all[1] === s1, kids.first === i1, kids.namedItem("n") === i2, kids.none, "0" in kids, 3 in kids, "first" in kids, "length" in kids);
i1.className = "x"; i2.remove(); print(tags.length, classes.length, kids.length, [...nodes].length, Object.keys(nodes).join(), Object.keys(kids).join()); 
var seen = []; for (var key in kids) seen.push(key); print(seen.join()); nodes.forEach(function (node, index, list) { print(index, node.nodeName, list === nodes); });
print(root.children === root.children, root.childNodes === root.childNodes, String(nodes), String(kids), nodes instanceof NodeList, typeof kids.forEach);
nodes[0] = 1; print(nodes[0].data); try { (function () { "use strict"; nodes[0] = 1; })(); } catch (error) { print(error.name); } tries("a delete", function () { return delete nodes[0]; }); tries("item without an index", function () { return nodes.item(); });
tries("insertAdjacentElement", function () { return [i1.insertAdjacentElement("beforeBegin", document.createElement("b")).tagName, i1.insertAdjacentElement("afterend", document.createElement("u")).tagName, document.createElement("i").insertAdjacentElement("afterend", i2), i1.insertAdjacentText("afterbegin", "t"), root.childNodes.length].join(); });
tries("insertAdjacentElement nowhere", function () { return i1.insertAdjacentElement("here", i2); });
// Names that are declared.
a.setAttributeNS("http://www.w3.org/2000/xmlns/", "xmlns:p", "of p"); print(root.lookupNamespaceURI("p"), root.lookupPrefix("of p"), root.lookupNamespaceURI(null), root.lookupNamespaceURI("xml"), root.isDefaultNamespace(HTML), s1.isDefaultNamespace(SVG), document.lookupNamespaceURI("p"), root.lookupPrefix(HTML), document.createTextNode("").lookupNamespaceURI("p"));
// The collections of a document.
while (document.firstChild) document.firstChild.remove(); document.append(document.createElement("html")); document.documentElement.innerHTML = "<head><script>1</script></head><body><img><form name=f></form><a name=n>1</a><a href=h>2</a><embed><script></script><a href=i name=m></a><svg><a href=k></a><script/></svg></body>";
print(["images", "embeds", "links", "forms", "scripts", "anchors"].map(function (name) { return name + document[name].length + (document[name] === document[name]) + document[name]; }).join(" ")); var scripts = document.scripts; document.body.append(document.createElement("script")); print(scripts.length, scripts[0].text, document.links[1].name, document.forms.f === document.forms[0]); document.documentElement.remove();
