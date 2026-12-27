const below = new Worker("worker_echo.js", { name: "below" });
below.onmessage = e => { postMessage(`below said ${e.data}`); below.terminate(); postMessage("end"); };
below.postMessage("hello");
