import { b } from "./b.js"; print("c.js", (function () { try { return b; } catch (error) { return error.name; } })());
