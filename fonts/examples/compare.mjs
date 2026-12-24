// Whether Chrome paints a font's characters as `outlines` draws them: `node compare.mjs <font file> <text> [tag=value]...`. Each is painted
// twice by Chrome, as text of 320 pixels, which it makes of the outline at 64, and as the path that `outlines` prints for 64. A
// character that the font does not have comes from another font there, and is said to differ.
import { execFileSync } from 'node:child_process';
import { readFileSync } from 'node:fs';
import { createRequire } from 'node:module';
const puppeteer = createRequire(import.meta.url)('puppeteer-core');

const [file, text, ...axes] = process.argv.slice(2);
const cargo = ['run', '-q', '--manifest-path', new URL('../Cargo.toml', import.meta.url).pathname, '--example', 'outlines', '--'];
const rows = execFileSync('cargo', [...cargo, file, '64', text, ...axes], { encoding: 'utf8', maxBuffer: 1 << 28 }).trimEnd().split('\n');
const place = axes.map((axis) => axis.replace(/(.*)=(.*)/, '"$1" $2')).join(', ');

const browser = await puppeteer.launch({
  executablePath: process.env.CHROME ?? '/opt/chrome-for-testing-159.0.8154.112/chrome',
  args: ['--no-sandbox', '--host-resolver-rules=MAP * 127.0.0.1'],
});
const page = await browser.newPage();
const differ = await page.evaluate(async (font, rows, place) => {
  const bytes = Uint8Array.from(atob(font), (c) => c.charCodeAt(0));
  const face = new FontFace('ours', bytes, place ? { variationSettings: place } : {});
  document.fonts.add(await face.load());
  const [one, two] = [0, 1].map(() => {
    const canvas = Object.assign(document.createElement('canvas'), { width: 700, height: 700 });
    return canvas.getContext('2d', { willReadFrequently: true });
  });
  const differ = [];
  for (const row of rows) {
    const [code, , ...path] = row.split(' ');
    const c = String.fromCodePoint(code);
    for (const context of [one, two]) {
      context.resetTransform();
      context.clearRect(0, 0, 700, 700);
    }
    one.font = '320px ours';
    one.fillText(c, 120, 460);
    two.setTransform(5, 0, 0, 5, 120, 460);
    two.fill(new Path2D(path.join(' ')));
    const [a, b] = [one, two].map((context) => context.getImageData(0, 0, 700, 700).data);
    const count = a.reduce((count, v, i) => count + (v !== b[i]), 0);
    if (count) differ.push(`${c} (${code}): ${count}`);
  }
  return differ;
}, readFileSync(file).toString('base64'), rows, place);
await browser.close();
console.log(`${rows.length - differ.length} of ${rows.length} the same`);
if (differ.length) console.log(differ.join('\n'));
