// Runs the body of an async function in a page of real Chrome, and gives its result. `at`: the host and the path of the page. `scripts`: what its server
// has at other paths.
import { spawn } from "node:child_process";
import { mkdtempSync, rmSync } from "node:fs";
import { createServer } from "node:http";
import { tmpdir } from "node:os";
import { join } from "node:path";

export async function ask(chrome, body, at = "127.0.0.1/", scripts = {}) {
  const [, host, path] = at.match(/^([^/]*)(.*)$/);
  const page = `<!doctype html><meta charset=utf-8><body><script>(async () => {
    let answer;
    try { answer = { result: await (async () => {${body}})() }; } catch (error) { answer = { threw: String(error.stack) }; }
    await fetch("/answer", { method: "POST", body: JSON.stringify(answer) });
  })()</script>`;
  let answered;
  const answer = new Promise(resolve => { answered = resolve; });
  const server = createServer((request, response) => {
    if (request.method !== "POST") {
      const script = scripts[request.url];
      response.setHeader("content-type", script ? "text/javascript" : "text/html");
      if (script) return response.end(script);
      return response.end(request.url === path ? page : "<!doctype html><body>");
    }
    const parts = [];
    request.on("data", part => parts.push(part)).on("end", () => {
      response.end();
      answered(JSON.parse(Buffer.concat(parts)));
    });
  });
  await new Promise(resolve => server.listen(0, "127.0.0.1", resolve));
  const profile = mkdtempSync(join(tmpdir(), "renderer-web-"));
  const browser = spawn(chrome, ["--headless=new", "--no-sandbox", "--no-proxy-server", "--host-resolver-rules=MAP * 127.0.0.1",
    `--user-data-dir=${profile}`, `http://${host}:${server.address().port}${path}`], { stdio: "ignore" });
  const ended = new Promise(resolve => browser.on("exit", () => resolve({ threw: "Chrome ended without an answer" })));
  const { result, threw } = await Promise.race([answer, ended]);
  browser.kill();
  await ended;
  server.closeAllConnections();
  server.close();
  try { rmSync(profile, { recursive: true, force: true, maxRetries: 20, retryDelay: 100 }); } catch { /* Chrome still writes there. */ }
  if (threw) throw new Error(threw);
  return result;
}
