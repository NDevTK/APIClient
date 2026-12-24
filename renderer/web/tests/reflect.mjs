// Writes cases/reflect.js: every attribute that the table of renderer/idl says reflects, on an element of its interface, read
// with each of a row of content attributes and written with each of a row of values. Chrome then says what each gives.
//
//   node renderer/web/tests/reflect.mjs && node renderer/web/tests/chrome.mjs <chrome> reflect
import { readFileSync, writeFileSync } from "node:fs";
import { fileURLToPath } from "node:url";

const table = readFileSync(new URL("../../idl/src/table.rs", import.meta.url), "utf8");
const tags = {};
const names = readFileSync(new URL("../../dom/src/interface.rs", import.meta.url), "utf8");
const store = readFileSync(new URL("../../content/src/store.rs", import.meta.url), "utf8");
for (const [, home, list] of names.matchAll(/\(\s*Home::(\w+),\s*&\[([^\]]*)\]/g)) {
  const name = /N::(\w+)/.exec(list)[1];
  tags[home] = new RegExp(`^    ${name} = "([^"]+)"`, "m").exec(store)[1];
}
Object.assign(tags, { Element: "span", HTMLElement: "span", HTMLMediaElement: "video" });
const rows = [];
for (const part of table.split("\nInterface {\n    name: ").slice(1)) {
  const home = /^"(\w+)"/.exec(part)[1];
  if (!tags[home]) continue;
  for (const [, name, , content, how, reads] of part.matchAll(
    /Member \{ name: "(\w+)", flags: [^,]*, what: Attribute\(([^)]*\)\]), \w+(?:\("\w+"\))?, Some\(Reflect \{ content: "([^"]+)", how: How::(\w+).*?reads: (\w+) \}\)\)/g)) {
    // One that reads its own way is another algorithm's.
    if (["Url", "Tokens", "Element", "Elements"].includes(how) || reads === "false") continue;
    const words = how === "Known" ? [...new RegExp(`name: "${name}".*?words: &\\[(.*?)\\]`).exec(part)[1].matchAll(/"([^"]*)"/g)].map(of => of[1]) : [];
    rows.push([tags[home], name, content, ...words]);
  }
}
writeFileSync(fileURLToPath(new URL("cases/reflect.js", import.meta.url)), `// Written by reflect.mjs from the table of renderer/idl.
var reads = [null, "", "x", " 5 ", "+5", "-3", "0", "7", "1001", "2147483647", "2147483648", "1.5", ".5e1x", "1e400", "ZZ"];
var writes = ["a", 5, -1, 0, null, true, 1.5, undefined, 4294967296, "2147483648"];
function quoted(text) { return text === null ? 'null' : '"' + text + '"'; }
var rows = ${JSON.stringify(rows).replaceAll("],", "],\n")};
for (var i = 0; i < rows.length; i++) {
  var row = rows[i], line = [], element = document.createElement(row[0]), name = row[1], content = row[2];
  if (!(name in element)) { print(row[0], name, "none"); continue; }
  var values = reads.concat(row.slice(3).map(function (word) { return word.toUpperCase(); }));
  for (var j = 0; j < values.length; j++) {
    if (values[j] === null) element.removeAttribute(content); else element.setAttribute(content, values[j]);
    line.push(typeof element[name] === "string" ? quoted(element[name]) : element[name]);
  }
  line.push("|");
  for (var j = 0; j < writes.length; j++) {
    element.removeAttribute(content);
    try { element[name] = writes[j]; line.push(quoted(element.getAttribute(content))); } catch (error) { line.push(error.name); }
  }
  print(row[0], name, line.join(" "));
}
`);
console.log(`${rows.length} attributes`);
