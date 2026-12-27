onmessage = e => {
  if (e.data === "take") { e.ports[0].onmessage = m => e.ports[0].postMessage(`${m.data}, back`); return; }
  postMessage(e.data);
};
