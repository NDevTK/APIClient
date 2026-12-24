// Runs each case of this directory in real Chrome, in a document with nothing in it, and writes what it prints beside it: what
// `cargo test -p renderer-web` then expects of this crate. A case whose first line is `// at <host><path>` runs at that address.
//
//   node renderer/web/tests/chrome.mjs <chrome> [<name>...]
import { execFileSync } from "node:child_process";
import { readFileSync, readdirSync, writeFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { ask } from "../../idl/ask.mjs";

const [chrome, ...names] = process.argv.slice(2);
const cases = fileURLToPath(new URL("cases/", import.meta.url));
const version = execFileSync(chrome, ["--version"], { encoding: "utf8" }).trim();
for (const name of readdirSync(cases).filter(name => name.endsWith(".js"))) {
  if (names.length && !names.includes(name.slice(0, -3))) continue;
  const source = readFileSync(`${cases}${name}`, "utf8");
  const at = source.match(/^\/\/ at (\S+)\n/)?.[1];
  // The case runs as a classic script, whose declarations are the global's.
  const lines = await ask(chrome, `
    const lines = [];
    window.print = (...values) => { lines.push(values.map(String).join(" ")); };
    onerror = message => { lines.push(message); return true; };
    const script = document.createElement("script");
    script.textContent = "while (document.firstChild) document.removeChild(document.firstChild);\\n" + ${JSON.stringify(source).replaceAll("</", "<\\/").replaceAll("<!--", "<\\!--")};
    document.head.append(script);
    return lines;`, at);
  writeFileSync(`${cases}${name.slice(0, -3)}.txt`, `${[`# ${version}`, ...lines].join("\n")}\n`);
  console.log(`${name}: ${lines.length} lines`);
}
