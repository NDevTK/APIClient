// Draws scenes on a canvas of real Chrome, without a graphics processor, and writes the pixels it reads back, the scenes of
// scenes.txt to scenes.chrome.txt or those of a file beside it. `scene/mod.rs` says what a scene is.
//
//   node raster/tests/chrome.mjs <chrome> [<file of scenes>]
import { execFileSync, spawn } from "node:child_process";
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";

const [chrome, file] = process.argv.slice(2);
const own = fileURLToPath(new URL("scenes.txt", import.meta.url));
const scenes = readFileSync(file ?? own, "utf8").split("\n").filter(line => line.startsWith("size"));
const version = execFileSync(chrome, ["--version"], { encoding: "utf8" }).trim();

const draw = scenes => scenes.map(text => {
  const words = text.trim().split(/\s+/);
  let at = 0;
  const number = () => +words[at++];
  const numbers = count => Array.from({ length: count }, number);
  const canvas = document.createElement("canvas");
  let context, alpha = 1, map = [1, 0, 0, 1, 0, 0], paint = "#000";
  const color = ([r, g, b, a]) => `rgba(${r},${g},${b},${a / 255})`;
  const stops = gradient => {
    for (let left = number(); left > 0; left--) gradient.addColorStop(number(), color(numbers(4)));
    return gradient;
  };
  const shape = word => {
    if (word === "rect") return { rect: numbers(4) };
    const rule = words[at++], path = new Path2D();
    for (;;) {
      switch (words[at++]) {
        case "M": path.moveTo(...numbers(2)); break;
        case "L": path.lineTo(...numbers(2)); break;
        case "Q": path.quadraticCurveTo(...numbers(4)); break;
        case "C": path.bezierCurveTo(...numbers(6)); break;
        case "A": {
          // Only data of a path say such an arc; a point that it goes on from is lost with it.
          let from = at - 1;
          while (words[from] !== rule) from--;
          const end = words.indexOf(";", at);
          at = end + 1;
          return { path: new Path2D(words.slice(from + 1, end).join(" ")), rule };
        }
        case "Z": path.closePath(); break;
        case ";": return { path, rule };
      }
    }
  };
  while (at < words.length) {
    const word = words[at++];
    switch (word) {
      case "size":
        [canvas.width, canvas.height] = numbers(2);
        context = canvas.getContext("2d", { willReadFrequently: true });
        context.save();
        break;
      case "back":
        context.fillStyle = color(numbers(4));
        context.fillRect(0, 0, canvas.width, canvas.height);
        break;
      case "map": context.setTransform(...(map = numbers(6))); break;
      case "open": context.restore(); context.save(); context.setTransform(...map); break;
      case "clip": {
        const of = shape(words[at++]);
        if (of.rect) {
          const path = new Path2D();
          path.rect(...of.rect);
          context.clip(path);
        } else context.clip(of.path, of.rule);
        break;
      }
      case "alpha": alpha = number(); break;
      case "color": paint = color(numbers(4)); break;
      case "linear": paint = stops(context.createLinearGradient(...numbers(4))); break;
      case "radial": {
        const [x, y, r] = numbers(3);
        paint = stops(context.createRadialGradient(x, y, 0, x, y, r));
        break;
      }
      case "conic": paint = stops(context.createConicGradient(...numbers(3))); break;
      case "shadow":
        [context.shadowOffsetX, context.shadowOffsetY, context.shadowBlur] = numbers(3);
        context.shadowColor = color(numbers(4));
        break;
      case "pen":
        context.lineWidth = number();
        [context.lineCap, context.lineJoin] = [words[at++], words[at++]];
        context.miterLimit = number();
        break;
      case "dash": context.setLineDash(numbers(number())); context.lineDashOffset = number(); break;
      case "mode": context.globalCompositeOperation = words[at++]; break;
      case "line":
        context.strokeStyle = paint;
        context.globalAlpha = typeof paint === "string" ? 1 : alpha;
        context.stroke(shape(word).path);
        break;
      case "frame":
        context.strokeStyle = paint;
        context.globalAlpha = typeof paint === "string" ? 1 : alpha;
        context.strokeRect(...numbers(4));
        break;
      default: {
        const of = shape(word);
        context.fillStyle = paint;
        context.globalAlpha = typeof paint === "string" ? 1 : alpha;
        if (of.rect) context.fillRect(...of.rect);
        else context.fill(of.path, of.rule);
      }
    }
  }
  const { data } = context.getImageData(0, 0, canvas.width, canvas.height);
  const pixels = new DataView(data.buffer);
  const runs = [];
  for (let i = 0; i < data.length;) {
    const of = pixels.getUint32(i);
    let end = i + 4;
    while (end < data.length && pixels.getUint32(end) === of) end += 4;
    runs.push(of.toString(16).padStart(8, "0") + (end - i > 4 ? `*${(end - i) / 4}` : ""));
    i = end;
  }
  return runs.join(" ");
});

const directory = mkdtempSync(join(tmpdir(), "raster-"));
try {
  writeFileSync(join(directory, "page.html"),
    `<!doctype html><pre></pre><script>document.querySelector("pre").textContent = (${draw})(${JSON.stringify(scenes)}).join("\\n");</script>`);
  const flags = ["--headless", "--no-sandbox", "--disable-gpu", "--disable-accelerated-2d-canvas", "--force-color-profile=srgb",
    `--user-data-dir=${join(directory, "profile")}`, "--host-resolver-rules=MAP * 127.0.0.1", "--dump-dom", `file://${join(directory, "page.html")}`];
  const child = spawn(chrome, flags, { stdio: ["ignore", "pipe", "ignore"] });
  const parts = [];
  for await (const part of child.stdout) parts.push(part);
  const text = Buffer.concat(parts).toString().match(/<pre>([^]*?)<\/pre>/)[1];
  writeFileSync(file ? `${file}.chrome` : own.replace(/txt$/, "chrome.txt"), (file ? "" : `# ${version}, drawn in software\n`) + text + "\n");
  console.log(`${scenes.length} scenes`);
} finally {
  rmSync(directory, { recursive: true, force: true });
}
