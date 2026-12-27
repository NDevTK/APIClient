// header Content-Security-Policy: connect-src 'none'
let said = [];
addEventListener("securitypolicyviolation", e => said.push([e.effectiveDirective, e.blockedURI, e.target === self].join(" ")));
try { said.push(eval("1")); } catch (e) { said.push(e.name); }
fetch("http://b.test:1/").catch(e => said.push(String(e)));
setTimeout(() => postMessage(said.join("; ")), 300);
