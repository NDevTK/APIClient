/* A directory of a gitiles repository at a revision, pinned by its git tree id: an in-tree third_party library
 * of the followed Chromium (libpng, zlib), which Chromium's DEPS does not clone from a repository of its own, or a
 * directory of a repository the DEPS pins (Skia's modules/skcms). The id is checked twice: gitiles' listing of the
 * parent directory at the revision must name it, and the files the `+archive` tarball holds must hash back to it
 * (git's tree object format over their blobs, modes and names), so the bytes compiled are the directory the
 * followed Chromium builds. */

import { spawnSync } from "node:child_process";
import { createHash } from "node:crypto";
import { mkdirSync, readFileSync, rmSync, symlinkSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { gunzipSync } from "node:zlib";

const ENGINE = dirname(fileURLToPath(import.meta.url));
const CHROMIUM = "https://chromium.googlesource.com/chromium/src/+";

export const followedChromium = () =>
  JSON.parse(readFileSync(join(ENGINE, "followed_chromium.json"), "utf8")).fullVersion;

/* The bytes curl fetches from `url`, its failure naming `what`. */
export function curl(url, what) {
  const r = spawnSync("curl", ["-fsSL", "--retry", "5", "--retry-all-errors", url],
                      { maxBuffer: 1 << 30 });
  if (r.status !== 0)
    throw new Error("[chromium_dir] curl " + what + " failed (rc=" + r.status + ")\n" + String(r.stderr).slice(-2000));
  return r.stdout;
}

/* A gitiles reply's JSON, which gitiles prefixes with `)]}'` and a newline against cross-site script inclusion. */
export const gitilesJson = (bytes) => JSON.parse(bytes.toString("utf8").replace(/^\)\]\}'\n/, ""));

/* The git tree id gitiles' JSON listing of `path`'s parent at revision `rev` of repository `repo` (its `+` URL)
   gives for `path`. */
function listedTree(repo, rev, path) {
  const parent = dirname(path), name = path.slice(parent.length + 1);
  const json = gitilesJson(curl(repo + "/" + rev + "/" + parent + "/?format=JSON", "the listing of " + parent));
  const entry = json.entries.find((e) => e.name === name);
  if (!entry || entry.type !== "tree")
    throw new Error("[chromium_dir] " + repo + " at " + rev + "'s " + parent + " lists no directory " + name);
  return entry.id;
}

/* The files of a git-archive tar (POSIX ustar with pax extended headers): { path, mode, link, data } for each
   regular file and symbolic link, directories implied. */
function untar(buf) {
  const files = [];
  let pax = {}, at = 0;
  const str = (o, n) => buf.toString("utf8", o, o + n).replace(/\0[\s\S]*$/, "");
  while (at + 512 <= buf.length) {
    if (buf.subarray(at, at + 512).every((x) => x === 0)) break;
    const size = parseInt(str(at + 124, 12).trim() || "0", 8), type = String.fromCharCode(buf[at + 156] || 48);
    const prefix = str(at + 345, 155), name = (prefix ? prefix + "/" : "") + str(at + 0, 100);
    const mode = parseInt(str(at + 100, 8).trim() || "0", 8), data = buf.subarray(at + 512, at + 512 + size);
    const linkname = str(at + 157, 100);
    at += 512 + Math.ceil(size / 512) * 512;
    if (type === "g") continue;
    if (type === "x") {
      pax = {};
      for (let s = data.toString("utf8"); s.length;) {
        const sp = s.indexOf(" "), len = parseInt(s.slice(0, sp), 10), rec = s.slice(sp + 1, len - 1);
        pax[rec.slice(0, rec.indexOf("="))] = rec.slice(rec.indexOf("=") + 1);
        s = s.slice(len);
      }
      continue;
    }
    const path = (pax.path || name).replace(/^\.\//, "").replace(/\/$/, ""), link = pax.linkpath || linkname;
    pax = {};
    if (type === "5" || path === "" || path === ".") continue;
    if (type === "0") files.push({ path, mode: mode & 0o111 ? "100755" : "100644", data });
    else if (type === "2") files.push({ path, mode: "120000", data: Buffer.from(link, "utf8") });
    else throw new Error("[chromium_dir] the archive holds " + path + " as tar type " + type + ", which git archive writes for nothing");
  }
  return files;
}

const sha1 = (...parts) => { const h = createHash("sha1"); for (const p of parts) h.update(p); return h.digest(); };

/* Git's tree id of every directory of `files` ({ path, mode, id }, `id` the blob's), by its path ("" is the root):
   a tree per directory, entries ordered as git orders them (a directory's name compared as if it ended in `/`). */
export function treeIds(files) {
  const root = new Map(), ids = new Map();
  for (const f of files) {
    const parts = f.path.split("/");
    let dir = root;
    for (const p of parts.slice(0, -1)) { if (!dir.has(p)) dir.set(p, new Map()); dir = dir.get(p); }
    dir.set(parts.at(-1), f);
  }
  const hash = (dir, path) => {
    const entries = [...dir.entries()].map(([name, v]) => v instanceof Map
      ? { key: name + "/", head: "40000 " + name, id: hash(v, path === "" ? name : path + "/" + name) }
      : { key: name, head: v.mode + " " + name, id: v.id });
    entries.sort((a, b) => Buffer.compare(Buffer.from(a.key), Buffer.from(b.key)));
    const body = Buffer.concat(entries.flatMap((e) => [Buffer.from(e.head + "\0", "utf8"), Buffer.from(e.id, "hex")]));
    const id = sha1("tree " + body.length + "\0", body).toString("hex");
    ids.set(path, id);
    return id;
  };
  hash(root, "");
  return ids;
}

const treeOf = (files) => treeIds(files.map((f) =>
  ({ path: f.path, mode: f.mode, id: sha1("blob " + f.data.length + "\0", f.data).toString("hex") }))).get("");

/* `path` of repository `repo` (its gitiles `+` URL) at revision `rev` into `dest` (replaced), refused unless the
   revision's listing names `tree` and the archive's files hash to it. Symbolic links are written as links. */
export function gitilesDir(repo, rev, path, tree, dest) {
  const listed = listedTree(repo, rev, path);
  if (listed !== tree)
    throw new Error("[chromium_dir] " + repo + " at " + rev + "'s " + path + " is tree " + listed + "; the pin is " + tree);
  const files = untar(gunzipSync(curl(repo + "archive/" + rev + "/" + path + ".tar.gz", path)));
  const got = treeOf(files);
  if (got !== tree) throw new Error("[chromium_dir] the archive of " + path + " hashes to tree " + got + ", not " + tree);
  rmSync(dest, { recursive: true, force: true });
  for (const f of files) {
    const to = join(dest, f.path);
    mkdirSync(dirname(to), { recursive: true });
    if (f.mode === "120000") symlinkSync(f.data.toString("utf8"), to);
    else writeFileSync(to, f.data, { mode: f.mode === "100755" ? 0o755 : 0o644 });
  }
  return { files: files.length };
}

/* Chromium's `path` at the followed tag into `dest`, as gitilesDir fetches it. */
export function chromiumDir(path, tree, dest) {
  const tag = followedChromium();
  return { tag, ...gitilesDir(CHROMIUM, "refs/tags/" + tag, path, tree, dest) };
}
