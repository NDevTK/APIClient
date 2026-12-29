/* The hosts that Chromium never asks by plain HTTP, from its own list (net/http/transport_security_state_static.json), as
 * host/zone/src/strict_transport/hosts.txt has them: the first line names the version and the day of its tag, and each behind it a host, in the order of
 * its letters, with a `+` where those below it are meant too.
 *
 *   node tools/strict_hosts.mjs                        writes that of the followed Chromium
 *   node tools/strict_hosts.mjs <version> --to <file>  writes that of another version to a file, and says how it differs from ours */

import { readFileSync, writeFileSync } from "node:fs";
import { resolve } from "node:path";
import { curl, followedChromium, gitilesJson } from "./chromium_dir.mjs";

const OURS = resolve(import.meta.dirname, "../host/zone/src/strict_transport/hosts.txt");
const [named, , to] = process.argv.slice(2);
const version = named ?? followedChromium();
const at = "https://chromium.googlesource.com/chromium/src/+/refs/tags/" + version;
const fail = (why) => { console.error("[strict_hosts] " + why); process.exit(2); };
if (!/^\d+(\.\d+){3}$/.test(version) || (named && !to)) fail("usage: [<version> --to <file>]");

const day = new Date(gitilesJson(curl(at + "?format=JSON", "the tag of " + version)).committer.time + " UTC").toISOString().slice(0, 10);
const text = Buffer.from(curl(at + "/net/http/transport_security_state_static.json?format=TEXT", "the list of " + version).toString("utf8"), "base64").toString("utf8");
/* The file has lines of comments, which JSON has none of. */
const { entries } = JSON.parse(text.split("\n").filter((line) => !line.trimStart().startsWith("//")).join("\n"));
const hosts = entries.filter((of) => of.mode === "force-https").map((of) => of.name + (of.include_subdomains ? " +" : ""));
if (hosts.length < 50000) fail(`only ${hosts.length} hosts: the file has another form`);
for (const host of hosts) if (!/^[a-z0-9_-]+(\.[a-z0-9_-]+)*( \+)?$/.test(host)) fail(`${host} is no host`);
const order = (a, b) => (a < b ? -1 : a > b ? 1 : 0);
const lines = [`# Chromium ${version} ${day}`, ...hosts.sort(order)];
writeFileSync(to ?? OURS, lines.join("\n") + "\n");
if (to) {
  const [was, is] = [readFileSync(OURS, "utf8").trim().split("\n"), lines].map((of) => new Set(of.slice(1)));
  const count = (all, other) => [...all].filter((of) => !other.has(of)).length;
  console.log(`${count(is, was)} hosts that ours has not, ${count(was, is)} that it has no more`);
}
console.log(`${hosts.length} hosts of Chromium ${version}, whose tag is of ${day}`);
