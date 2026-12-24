// Web IDL §3.2 JavaScript type mapping and §3.7 Interfaces, as every member has them.
function tries(what, act) { try { var gives = act(); print(what, "gives", typeof gives, gives); } catch (error) { print(what, "throws", error.name, error.message); } }
var log = []; function says(name, value) { return { toString() { log.push(name); return value; }, valueOf() { log.push(name + " as a number"); return value; } }; }
var e = document.createElement("p"), text = new Text("abcdef");
e.setAttribute(says("name", "k"), says("value", "v")); print(log.join(), e.getAttribute("k")); log = [];
tries("a throw in the second", function () { return e.setAttribute(says("first", "a"), { toString() { throw new RangeError("stop"); } }); }); print(log.join(), e.hasAttribute("a")); log = [];
print(text.substringData(says("offset", 1), says("count", 2)), log.join()); log = [];
print(text.substringData(-4294967295, 4294967298), text.substringData(1.9, NaN) === "", text.substringData("2", 100), text.substringData(null, true));
tries("a symbol", function () { return e.getAttribute(Symbol("s")); }); tries("a bigint", function () { return text.substringData(1n, 1); }); tries("nothing", function () { return e.setAttribute("a"); });
tries("null for a node", function () { return e.appendChild(null); }); tries("undefined for one that may be null", function () { return e.insertBefore(document.createElement("i"), undefined).tagName; }); tries("one that is missing", function () { return e.insertBefore(document.createElement("i")); });
tries("a text for a node", function () { return e.insertBefore(document.createElement("i"), "x"); });
tries("a call of the constructor", function () { return Text("a"); }); tries("an interface without one", function () { return new Element(); }); tries("an HTML one", function () { return new HTMLDivElement(); });
tries("a method on nothing", function () { return Node.prototype.hasChildNodes.call(undefined); }); tries("a getter on another", function () { return Object.getOwnPropertyDescriptor(Node.prototype, "firstChild").get.call({}); });
tries("a method on the wrong interface", function () { return Element.prototype.getAttribute.call(text, "a"); }); tries("a setter on the wrong interface", function () { Object.getOwnPropertyDescriptor(CharacterData.prototype, "data").set.call(e, "a"); });
var d = Object.getOwnPropertyDescriptor(Node.prototype, "appendChild"); print(d.enumerable, d.configurable, d.writable, d.value.length, d.value.name); d = Object.getOwnPropertyDescriptor(Node.prototype, "nodeValue"); print(d.enumerable, d.configurable, d.get.name, d.set.name, d.get.length, d.set.length);
d = Object.getOwnPropertyDescriptor(Node, "ELEMENT_NODE"); print(d.enumerable, d.configurable, d.writable, d.value); d = Object.getOwnPropertyDescriptor(this, "Node"); print(d.enumerable, d.configurable, d.writable, d.value.length, d.value.name); d = Object.getOwnPropertyDescriptor(Node, "prototype"); print(d.enumerable, d.configurable, d.writable);
print(Object.getPrototypeOf(HTMLDivElement) === HTMLElement, Object.getPrototypeOf(HTMLElement) === Element, Object.getPrototypeOf(Node) === EventTarget, Object.getPrototypeOf(EventTarget) === Function.prototype, Object.getPrototypeOf(DOMException.prototype) === Error.prototype);
print(String(Node), Node.prototype[Symbol.toStringTag], Object.keys(Element.prototype[Symbol.unscopables]).sort().join(), NodeList.prototype[Symbol.iterator] === Array.prototype.values, NodeList.prototype.forEach === Array.prototype.forEach);
d = new DOMException("m", "AbortError"); print(d.name, d.message, d.code, d.ABORT_ERR, DOMException.ABORT_ERR, String(d), new DOMException().name, new DOMException("a", "b").code, Object.prototype.toString.call(d));
print(typeof document.createElement("p").appendChild, "appendChild" in e, e.hasOwnProperty("appendChild"), Object.keys(e).length); e.own = 1; print(e.own, Object.keys(e).join(), e.cloneNode().own); delete e.own; print("own" in e);
Node.prototype.shared = 2; print(e.shared, text.shared); delete Node.prototype.shared; Object.setPrototypeOf(e, null); print(e.tagName, Object.getOwnPropertyDescriptor(Element.prototype, "tagName").get.call(e));
var frozen = Object.freeze(document.createElement("b")); frozen.id = "still"; frozen.append("x"); print(frozen.id, frozen.childNodes.length, Object.isFrozen(frozen));
