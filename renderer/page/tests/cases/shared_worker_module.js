import { a as imported } from "./worker_dependency.js";
onconnect = e => e.source.postMessage([typeof imported, import.meta.url, this === undefined, name]);
