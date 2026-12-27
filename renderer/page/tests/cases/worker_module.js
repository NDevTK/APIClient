import { a, met } from "./worker_dependency.js";
import * as again from "./worker_dependency.js";
const tail = url => url.slice(url.lastIndexOf("/") + 1);
const failed = f => { try { return f(); } catch (e) { return `${e.name}: ${e.message}`; } };
postMessage([a, tail(met), tail(import.meta.url), tail(location.href), self.name, again.a === a, this === undefined]);
postMessage(failed(() => importScripts("worker_imported.js")));
postMessage([typeof document, typeof import.meta.resolve, failed(() => tail(import.meta.resolve("./b.js")))]);
self.onmessage = async e => {
    postMessage(`heard ${e.data}`);
    if (e.data !== "second") return;
    const later = await import("./worker_dependency.js");
    postMessage(["later", later === again, later.count()]);
    postMessage(await import("./worker_not_there.js").catch(e => [e.name, e.message.replace(/ http.*\//, " ")]));
    postMessage("end");
};
