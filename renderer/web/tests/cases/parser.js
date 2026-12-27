// HTML §8.5.1 The DOMParser interface, of HTML: Chrome 159's answers.
var parser = new DOMParser(), d = parser.parseFromString("<!DOCTYPE html><title>t</title><p id=p>one<script>print('never')<\/script><noscript><i>x</i></noscript><img src=never>", "text/html");
print(d.constructor.name, d.title, d.compatMode,  d.defaultView, d.readyState, d.doctype.name, d.getElementById("p").childNodes.length, d.querySelector("noscript").innerHTML, d.documentElement.outerHTML);
d = parser.parseFromString("text", "text/html"); print(d.compatMode, d.documentElement.outerHTML, d.body.firstChild.ownerDocument === d, d === document, d.scripts.length);
d = parser.parseFromString("", "text/html"); print(d.documentElement.outerHTML, Object.prototype.toString.call(parser), DOMParser.length, parser.parseFromString.length);
var moved = parser.parseFromString("<b id=moved>m</b>", "text/html").body.firstChild; document.body && document.body.append(moved); print(moved.ownerDocument === document);
[function () { parser.parseFromString("x"); }, function () { DOMParser(); }].forEach(function (run) { try { run(); print("no throw"); } catch (error) { print(error.name, error.message); } });
