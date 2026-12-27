// prints what Chrome writes for each counter style and number: node counters.mjs <chrome>
import { spawn } from 'node:child_process'; import { mkdtempSync, rmSync, writeFileSync } from 'node:fs'; import { tmpdir } from 'node:os'; import { join } from 'node:path';
const styles = (process.argv[3] ?? 'decimal decimal-leading-zero arabic-indic lower-armenian upper-armenian hebrew georgian lower-roman upper-roman lower-alpha upper-alpha lower-greek cjk-decimal cjk-earthly-branch cjk-heavenly-stem hiragana katakana-iroha japanese-informal japanese-formal korean-hangul-formal korean-hanja-informal korean-hanja-formal simp-chinese-informal simp-chinese-formal trad-chinese-informal trad-chinese-formal cjk-ideographic ethiopic-numeric ethiopic-halehame hangul hangul-consonant nobody disc').split(' ');
const values = [-1234567, -11, -1, 0, 1, 2, 7, 9, 10, 11, 12, 15, 16, 19, 20, 21, 24, 26, 27, 28, 47, 49, 99, 100, 101, 110, 111, 120, 199, 200, 999, 1000, 1001, 1010, 1100, 1111, 1987, 3999, 4000, 5015, 6001, 7000, 9999, 10000, 10001, 10010, 10100, 11000, 20019, 78010092, 100000000, 100010001, 780100000092 % 2 ** 31, 2147483647, -2147483648];
const html = '<!doctype html><style>b{counter-set:n var(--v)}b::before{white-space:pre;content:counter(n,var(--s))}' + styles.map((s) => `.s-${s}::before{content:counter(n,${s})}`).join('') + '</style>' + styles.map((s) => values.map((v) => `<p><b class="s-${s}" style="counter-set:n ${v}"></b></p>`).join('')).join('');
const dir = mkdtempSync(join(tmpdir(), 'pictures-')); writeFileSync(join(dir, 'a.html'), html);
const c = spawn(process.argv[2], ['--headless', '--no-sandbox', '--disable-gpu', '--remote-debugging-pipe', `--user-data-dir=${dir}/p`, 'about:blank'], { stdio: ['ignore', 'ignore', 'ignore', 'pipe', 'pipe'] });
let buf = '', id = 0; const w = new Map(); c.stdio[4].on('data', (d) => { buf += d; for (let i; (i = buf.indexOf('\0')) >= 0; buf = buf.slice(i + 1)) { const m = JSON.parse(buf.slice(0, i)); w.get(m.id)?.(m.result ?? m.error); } });
const send = (method, params = {}, sessionId) => new Promise((r) => { w.set(++id, r); c.stdio[3].write(JSON.stringify({ id, method, params, sessionId }) + '\0'); });
const { targetId } = await send('Target.createTarget', { url: 'file://' + join(dir, 'a.html') }); const { sessionId } = await send('Target.attachToTarget', { targetId, flatten: true });
await new Promise((r) => setTimeout(r, 1500));
const snap = await send('DOMSnapshot.captureSnapshot', { computedStyles: [] }, sessionId);
const { layout } = snap.documents[0], texts = layout.text.filter((t) => t >= 0).map((t) => snap.strings[t]);
c.kill(); rmSync(dir, { recursive: true, force: true, maxRetries: 9, retryDelay: 100 });
if (texts.length !== styles.length * values.length) console.log('texts', texts.length, 'of', styles.length * values.length);
let at = 0; for (const s of styles) for (const v of values) console.log([s, v, texts[at++]].join('\t'));
