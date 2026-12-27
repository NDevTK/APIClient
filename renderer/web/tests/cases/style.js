// The declarations of a style attribute as script sees them.
const html = document.appendChild(document.createElement("html"));
const e = html.appendChild(document.createElement("div"));
const s = e.style;
const show = (what, v) => print(what, "|", v, "|", s.cssText, "|", e.getAttribute("style"));
const from = text => { e.removeAttribute("style"); if (text !== undefined) e.setAttribute("style", text); };

print(Object.prototype.toString.call(s), e.style === s, s.parentRule, s.length, s.cssText === "");
print(Object.getOwnPropertyNames(CSSStyleDeclaration.prototype).sort());
const names = Object.getOwnPropertyNames(s);
print(names.length, names.slice(0, 12), names.slice(-8));
print(names.every(name => name in s && s[name] === ""));
let count = 0;
for (const name in s) count++;
print(count);

// What is read and what a change writes.
from("COLOR : RED;foo:bar;"); show("read", s.length + s[0] + s.color + (0 in s) + (1 in s));
s.width = "1px"; show("written", s.length);
from("foo:bar"); s.width = "zz"; show("refused", s.length);
from("foo:bar"); show("removes nothing", s.removeProperty("width"));
from("color:red;width:1px"); show("removes", s.removeProperty("COLOR"));
from("color:red"); s.color = ""; show("emptied", s.color);
from("color:red"); s.color = null; show("null", s.color);
from("color:red"); s.color = undefined; show("undefined", s.color);
from("color:red"); s.color = " "; show("a space", s.color);
from(); s.opacity = ""; show("nothing there", s.opacity);
from(); s.opacity = .5; s.zIndex = 5; show("numbers", typeof s.opacity);
from(); s.display = { toString() { return "block"; } }; show("an object", s.display);
from(); try { s.color = Symbol(); } catch (error) { print(error.name, error.message); }

// cssText, and `style` set to a text.
from("color:red"); s.cssText = "margin : 0 auto; color: BLUE !important"; show("cssText", s.margin);
s.cssText = null; show("cssText null", s.length);
e.style = "top:0;left:0"; show("forwarded", s.top);

// setProperty and what stands for a priority.
from(); s.setProperty("color", "red", "IMPORTANT"); show("important", s.getPropertyPriority("color"));
from(); s.setProperty("color", "red", "x"); show("no priority", s.getPropertyPriority("color"));
from(); s.setProperty("color", "red !important"); show("not in the value", s.color);
from(); s.setProperty("color", "red;"); show("no semicolon", s.color);
from("color:red!important;width:1px"); s.color = "blue"; show("no longer important", s[1]);
from("color:red;width:1px"); s.setProperty("color", "blue", "important"); print("in place", e.getAttribute("style"));
from("margin:1px !important"); show("of a shorthand", s.getPropertyPriority("margin") + s.getPropertyPriority("margin-top"));
from("margin:1px;margin-top:2px!important"); show("mixed", s.getPropertyPriority("margin") + "," + s.margin);
try { s.setProperty("color"); } catch (error) { print(error.name, error.message); }

// Shorthands and their longhands.
from("margin:1px;color:red"); s.marginTop = "2px"; show("a side", [...s]);
from("margin:1px;color:red"); s.marginTop = ""; show("a side less", s.margin);
from("margin-left:1px;color:red"); s.margin = "2px"; show("all sides", [...s].sort());
from("border:1px solid red"); show("border", [s.length, s.borderTop, s.borderWidth, s.borderImage]);
from("border:1px solid red;border-top:none"); show("one side of it", s.border);
from("background:url(a) no-repeat 0 0 / cover, red;"); show("background", [s.backgroundColor, s.backgroundPosition, s.backgroundSize]);
from("font:12px/1 Arial"); show("font", [s.fontSize, s.lineHeight, s.fontWeight, s.length]);
from("flex:1;transition:opacity .3s"); show("flex", [s.flexBasis, s.transitionDuration]);
from("all:initial"); show("all", [s.length, s.color, s.all]);

// Custom properties and var().
from("--a: 1px ;--B:{a:b}; --c:;--d: "); show("custom", [...s]);
print(s.getPropertyValue("--a"), s.getPropertyValue("--b") === "", s.getPropertyValue("--B"), "--a" in s);
from(); s.setProperty("--x", " 1px  2px "); show("custom set", s.getPropertyValue("--x"));
from(); s.setProperty("--x", "a;b"); show("custom refused", s.length);
from("margin:var(--a) 1px"); show("var", [s.margin, s.marginTop === "", s.length]);
from("width:1px;width:var(--x)"); show("var last", s.width);

// The names of the attributes.
from("float:left"); show("float", [s.cssFloat, s.float, s["float"]]);
s.cssFloat = "right"; show("cssFloat", s.float);
from(); s.webkitTransform = "none"; show("webkit", [s.WebkitTransform, s["-webkit-transform"], s["webkit-transform"], s.transform]);
from(); s["margin-top"] = "3px"; show("dashed", s.marginTop);
print(["src", "font-display", "Color", "marginTOP", "MozAppearance", "margin-Top", "MarginTop", "css-float", "all", "length", "-webkit-box-flex"].map(name => name in s));
s.src = "url(a)"; print(s.src === "", s.cssText);
s.fooBar = 1; print(s.fooBar, Object.keys(s).includes("fooBar"));
print(JSON.stringify(Object.getOwnPropertyDescriptor(s, "marginTop")), delete s.marginTop, s.marginTop);
print(JSON.stringify(Object.getOwnPropertyDescriptor(s, "0")), s.item(0), s.item(9) === "", s.item("a"));
const below = Object.create(s); below.color = "red"; print(s.color === "", Object.keys(below));

// What a page asks before it uses something.
print("borderRadius" in s, "WebkitAnimation" in s, "msTransform" in s, "MozTransform" in s, "OTransform" in s);
print(typeof document.createElementNS("http://www.w3.org/2000/svg", "g").style, typeof document.createElementNS("x", "g").style);
from("*zoom:1;_width:1px;filter:alpha(opacity=50);height:1px"); show("old tricks", s.length);
const copy = e.cloneNode(); copy.style.height = "2px"; print(copy.style.cssText, s.cssText);
