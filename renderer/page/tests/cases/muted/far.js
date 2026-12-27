window.farThrows = () => { throw new Error("far"); };
window.farRejects = () => Promise.reject(new Error("far rejects"));
window.farCalls = f => f();
window.farTimer = () => setTimeout(() => { throw new Error("far timer"); });
window.farEval = () => eval("throw new Error('far eval')");
window.farFunction = new Function("throw new Error('far new Function')");
window.farHandler = b => b.setAttribute("onclick", "throw new Error('far attribute')");
throw new Error("at once");
