import("./worker_dependency.js").then(({ a }) => { postMessage([a, typeof importScripts]); return import("a"); }).catch(e => {
    postMessage([e.name, e.message]);
    postMessage("end");
});
