// DOM §4.2.3 Mutation algorithms, §4.4 Interface Node and the mixins, over trees made by hand.
function name(node) { return node === null ? "null" : node.nodeType === 3 ? "'" + node.data + "'" : node.nodeType === 8 ? "!" + node.data : node.id || node.nodeName; }
function show(node) { var line = name(node); if (node.firstChild) { line += "("; for (var c = node.firstChild; c; c = c.nextSibling) line += (c.previousSibling ? " " : "") + show(c); line += ")"; } return line; }
function tries(what, act) { try { var gives = act(); print(what, "gives", gives instanceof Node ? name(gives) : gives); } catch (error) { print(what, "throws", error.name, error.message); } }
function make(tag, id) { var element = document.createElement(tag); if (id) element.id = id; for (var i = 2; i < arguments.length; i++) element.append(arguments[i]); return element; }
var a = make("div", "a", "1", make("p", "p", "2"), document.createComment("c"), "3"), b = make("div", "b", make("i", "i"), make("u", "u"));
print(show(a), show(b));
tries("append its own parent", function () { return a.firstChild.nextSibling.appendChild(a); });
tries("insert before no child", function () { return a.insertBefore(make("b"), b.firstChild); });
tries("insert before itself", function () { return a.insertBefore(a.lastChild, a.lastChild); }); print(show(a));
tries("insert before the first", function () { return a.insertBefore(b.lastChild, a.firstChild); }); print(show(a), show(b));
tries("append what is there", function () { return a.appendChild(a.firstChild); }); print(show(a));
tries("into a text", function () { return a.firstChild.appendChild(make("b")); });
tries("a document into an element", function () { return a.appendChild(document); });
tries("a doctype into an element", function () { return a.appendChild(document.implementation.createDocumentType("x", "", "")); });
tries("replace", function () { return a.replaceChild(b, a.firstChild); }); print(show(a));
tries("replace no child", function () { return a.replaceChild(make("b"), document.createElement("i")); });
tries("replace with its next", function () { return a.replaceChild(a.childNodes[1], a.firstChild); }); print(show(a));
tries("replace with itself", function () { return a.replaceChild(a.firstChild, a.firstChild); }); print(show(a));
tries("remove no child", function () { return a.removeChild(b); });
tries("remove", function () { return a.removeChild(a.firstChild); }); print(show(a));
var fragment = document.createDocumentFragment(); fragment.append("x", make("b", "bold"), "y");
tries("a fragment", function () { return a.insertBefore(fragment, a.lastChild); }); print(show(a), show(fragment));
tries("the fragment again", function () { return a.appendChild(fragment); });
tries("prepend", function () { return a.prepend("0", make("q", "q")); }); print(show(a));
tries("append nothing", function () { return a.append(); }); print(a.childNodes.length);
tries("before", function () { return a.childNodes[1].before("n", a.childNodes[1], "m"); }); print(show(a));
tries("after", function () { return a.firstChild.after(a.lastChild, "z"); }); print(show(a));
tries("replaceWith", function () { return a.firstChild.replaceWith(a.childNodes[1], a.firstChild); }); print(show(a));
tries("replaceWith nothing", function () { return a.firstChild.replaceWith(); }); print(show(a));
tries("replaceChildren", function () { return a.replaceChildren(a.lastChild, "end", null, undefined, 5); }); print(show(a));
tries("remove()", function () { a.firstChild.remove(); return make("b").remove(); }); print(show(a));
a.append("", "s", "", make("em", "em", "t", "", "u")); a.normalize(); print(show(a), a.childNodes.length, a.lastChild.childNodes.length);
print(show(a.cloneNode()), show(a.cloneNode(true)), a.cloneNode(true).isEqualNode(a), a.cloneNode().isEqualNode(a), a.isEqualNode(null));
// The document takes one element and one doctype.
var doctype = document.implementation.createDocumentType("html", "p", "s"), html = make("html", "h");
tries("a text into the document", function () { return document.appendChild(document.createTextNode("t")); });
tries("the element", function () { return document.appendChild(html); });
tries("a second element", function () { return document.appendChild(make("html")); });
tries("a doctype behind it", function () { return document.appendChild(doctype); });
tries("a doctype before it", function () { return document.insertBefore(doctype, html); });
tries("an element before the doctype", function () { return document.replaceChild(html, doctype); });
print(show(document), document.doctype === doctype, doctype.name, doctype.publicId, doctype.systemId, doctype.nodeName, doctype.nodeValue, doctype.textContent);
tries("a comment before all", function () { return document.insertBefore(document.createComment("k"), doctype); });
tries("replace the element", function () { return document.replaceChild(make("html", "g"), html); }); print(show(document), show(html));
tries("two elements in a fragment", function () { document.removeChild(document.documentElement); var f = document.createDocumentFragment(); f.append(make("i"), make("u")); return document.appendChild(f); });
// Where a node stands.
var g = make("html", "g", make("head", "head"), make("body", "body", make("p", "p1", "one"), make("p", "p2", "two"))); document.append(g);
var one = g.lastChild.firstChild, two = g.lastChild.lastChild, parts = [document, g, one, one.firstChild, two, make("b")];
for (var i = 0; i < parts.length; i++) { var line = []; for (var j = 0; j < parts.length - 1; j++) line.push(parts[i].compareDocumentPosition(parts[j]) & ~6 | (parts[i] === parts[5] ? 0 : parts[i].compareDocumentPosition(parts[j]) & 6), parts[i].contains(parts[j])); print(line.join(" "), parts[i].isConnected, name(parts[i].getRootNode()), parts[i].ownerDocument === document); }
print(document.head === g.firstChild, document.body === g.lastChild, document.getElementById("p2") === two, document.getElementById(""), document.getElementById("none"));
document.body = make("body", "other"); print(show(document));
tries("no body", function () { document.body = make("p"); }); tries("null for a body", function () { document.body = null; });
print(g.firstElementChild === g.firstChild, g.lastElementChild === g.lastChild, g.childElementCount, one.nextElementSibling === two, two.previousElementSibling === one, one.previousElementSibling, one.parentElement === null, one.parentNode.id);
print(g.textContent === "", g.lastChild.textContent, document.textContent, one.firstChild.nodeValue, one.nodeValue);
one.textContent = "<b>"; print(show(one)); one.textContent = null; print(show(one)); one.nodeValue = "x"; print(show(one));
print(show(document.importNode(two, true)), show(document.importNode(two)), show(document.importNode(two, { selfOnly: false })));
tries("import a document", function () { return document.importNode(document); }); tries("adopt a document", function () { return document.adoptNode(document); });
var other = document.implementation.createHTMLDocument("title"); print(show(other), other.compatMode);
var moved = other.adoptNode(two); print(moved === two, two.parentNode, two.ownerDocument === other, two.firstChild.ownerDocument === other); g.appendChild(two); print(two.ownerDocument === document, two.firstChild.ownerDocument === document);

let titled = document.implementation.createHTMLDocument("  a \n\t title\f "), title = titled.querySelector("title");
print(JSON.stringify(titled.title), JSON.stringify(title.text), title.textContent.length);
title.append(document.createElement("b"), "\u00a0 more "); title.childNodes[1].append("not this"); print(escape(titled.title), escape(title.text));
titled.title = " new  one "; print(JSON.stringify(titled.title), title.childNodes.length, JSON.stringify(title.textContent)); titled.title = ""; print(title.childNodes.length, titled.title === "");
title.text = null; print(titled.title); title.remove(); print(titled.title === "", titled.head.childNodes.length); titled.title = "again"; print(titled.head.innerHTML);
titled.head.remove(); titled.title = "nowhere"; print(titled.title === "", titled.documentElement.outerHTML); titled.body.innerHTML = "<p><title>in the body</title><title>second</title>"; print(titled.title); titled.title = "x"; print(titled.body.innerHTML);
titled = document.implementation.createHTMLDocument(); print(titled.title === "", titled.head.childNodes.length);
var inside = function (r) { return Array.from(r.childNodes, function (of) { return of.namespaceURI + " " + of.nodeName + " " + of.textContent; }).join(); };
titled = document.implementation.createDocument("http://www.w3.org/2000/svg", "svg", null); titled.title = "drawn"; print(titled.title, inside(titled.documentElement));
titled.documentElement.prepend(titled.createElementNS("http://www.w3.org/1999/xhtml", "title")); titled.title = "over"; print(inside(titled.documentElement), titled.title);
titled = document.implementation.createDocument(null, "root", null); titled.title = "none"; print(titled.title === "", titled.documentElement.childNodes.length);
titled.documentElement.append(titled.createElementNS("http://www.w3.org/1999/xhtml", "title")); titled.documentElement.firstChild.append("of another"); print(titled.title); titled.title = "y"; print(titled.title);
