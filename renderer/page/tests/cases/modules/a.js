import { b, count } from "./b.js"; import data from "../data.json" with { type: "json" };
print("a.js", b, typeof data, document.currentScript, this, import.meta.url.split("/").slice(-2).join("/")); export let a = "a"; count();
