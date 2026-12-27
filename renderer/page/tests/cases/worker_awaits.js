addEventListener("message", e => { postMessage(`heard ${e.data}`); });
postMessage("before");
setTimeout(() => postMessage("a timer"), 0);
await new Promise(done => setTimeout(done, 50));
postMessage("behind");
setTimeout(() => postMessage("end"), 20);
