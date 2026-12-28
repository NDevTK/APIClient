const says = f => { try { return String(f()); } catch (e) { return `${e.name}: ${e.message}`; } };
const all = [], say = (...of) => all.push(of.join(" "));
say(typeof window, typeof document, self === globalThis, this === self, self.constructor.name, Object.prototype.toString.call(self));
const chain = [];
for (let of = self; of; of = Object.getPrototypeOf(of)) chain.push(of.constructor.name);
say(...chain);
say(self instanceof SharedWorkerGlobalScope, self instanceof WorkerGlobalScope, typeof DedicatedWorkerGlobalScope);
say(["postMessage", "close", "name", "onmessage", "onconnect", "fetch", "requestAnimationFrame"].map(name => `${name} ${Object.hasOwn(self, name)}`));
say(Object.getOwnPropertyNames(SharedWorkerGlobalScope.prototype).filter(name => !/^[PT]E/.test(name)));
say(name, location.href, location, origin, isSecureContext, crossOriginIsolated, typeof onconnect);
say(says(() => new SharedWorkerGlobalScope()));
say(typeof Worker, typeof SharedWorker, typeof MessageChannel, typeof postMessage, typeof localStorage, typeof indexedDB, typeof caches);
say(says(() => { importScripts("shared_worker_imported.js"); return imported; }));
let last;
onconnect = function (e) {
  say("connect", this === self, e.type, e.constructor.name, e.data, e.origin === "", e.source === e.ports[0], e.ports.length, Object.isFrozen(e.ports), e.lastEventId === "", e.bubbles, e.cancelable, e.isTrusted, e.target === self);
  const port = e.source;
  port.onmessage = ({ data }) => {
    if (data === "others") return last?.postMessage("from another");
    if (data === "wait") { last = port; return port.postMessage("waits"); }
    if (data === "throw") { port.postMessage("throws"); throw new Error("nobody hears"); }
    if (data === "close") { close(); return port.postMessage("closed"); }
    if (data === "fetch") return fetch("shared_worker_imported.js").then(r => port.postMessage(`${r.status} ${r.url}`));
    port.postMessage(["had", data]);
  };
  port.postMessage(all.splice(0));
};
