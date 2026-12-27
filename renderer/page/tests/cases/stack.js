// What `stack` says of errors that the browser makes and of calls that it makes: the addresses without what is before the file's name.
const say = (...given) => given.map(v => String(v).replace(/https?:[^ ]*\//g, "")).join(" ").split("\n").forEach(line => print(line));
const attempt = (name, f) => { try { f(); print(name); } catch (e) { say(name, e.stack, Object.getOwnPropertyNames(e), e instanceof Error); } };
function outer() { return new Error("here").stack; }
const p = document.getElementById("p"), made = new DOMException("dm", "AbortError");
say(made.stack, Object.getOwnPropertyNames(made).length);
attempt("select", () => document.querySelector("!")); attempt("element", () => document.createElement("")); attempt("append", () => p.appendChild(p.parentNode));
const copy = structuredClone(new RangeError("copied")); say(copy.stack, Object.getOwnPropertyNames(copy));
p.onclick = function () { say("handler", outer()); }; p.click();
p.addEventListener("own", { handleEvent() { say("object", outer()); } }); p.dispatchEvent(new Event("own"));
p.addEventListener("own", function named() { say("named", outer()); }); p.dispatchEvent(new Event("own"));
{ const script = document.createElement("script"); script.textContent = "say('inline', outer());\nfunction inside() { return outer(); }\nsay('inline', inside())"; document.head.append(script); }
class Own extends HTMLElement { constructor() { super(); say("constructed", outer()); } connectedCallback() { say("connected", outer()); } }
customElements.define("o-n", Own); document.body.append(new Own);
Promise.resolve().then(function job() { say("job", outer()); });
queueMicrotask(function micro() { say("microtask", outer()); });
requestAnimationFrame(function frame() { say("frame", outer()); });
setTimeout(function timer() { say("timer", outer()); }, 30); setTimeout("say('text', outer())", 40);
addEventListener("error", event => { say("error", event.error.stack, event.lineno, event.colno); event.preventDefault(); });
setTimeout(() => { null.x; }, 60); setTimeout(() => { throw new Error("thrown"); }, 80);
// A document's lines are its parser's to say.
p.onclick = null; p.setAttribute("onclick", "\n  say('attribute', outer().replace(/html:[0-9]+/, 'html'))"); p.click();
