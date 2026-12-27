/* Writes src/tables.bin from the Encoding Standard's indexes, which https://encoding.spec.whatwg.org/indexes.json has together:
 *
 *   node encoding/generate.mjs <indexes.json>
 *
 * The file is 16-bit numbers in little endian, in the order of `INDEXES`, 0 where a pointer has no code point. Behind the last index stand a
 * bit for each pointer of Big5, set where its code point lies in plane 2, and the ranges of gb18030, each a pointer and a code point of 32
 * bits. */
import { readFileSync, writeFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';

const INDEXES = ['ibm866', 'iso-8859-2', 'iso-8859-3', 'iso-8859-4', 'iso-8859-5', 'iso-8859-6', 'iso-8859-7', 'iso-8859-8', 'iso-8859-10', 'iso-8859-13',
  'iso-8859-14', 'iso-8859-15', 'iso-8859-16', 'koi8-r', 'koi8-u', 'macintosh', 'windows-874', 'windows-1250', 'windows-1251', 'windows-1252', 'windows-1253',
  'windows-1254', 'windows-1255', 'windows-1256', 'windows-1257', 'windows-1258', 'x-mac-cyrillic', 'big5', 'euc-kr', 'gb18030', 'jis0208', 'jis0212',
  'iso-2022-jp-katakana'];
const LENGTHS = { big5: 19782, 'euc-kr': 23940, gb18030: 23940, jis0208: 11280, jis0212: 8836, 'iso-2022-jp-katakana': 63 };

const all = JSON.parse(readFileSync(process.argv[2], 'utf8')), units = [];
const check = (is, what) => { if (!is) throw new Error(what); };
for (const name of INDEXES) {
  const index = all[name];
  check(index.length === (LENGTHS[name] ?? 128), `${name} has ${index.length} pointers`);
  for (const code of index) {
    check(code !== 0 && (code === null || code < 0x10000 || name === 'big5' && code >> 16 === 2), `${name} has the code point ${code}`);
    units.push((code ?? 0) & 0xFFFF);
  }
}
const far = new Uint8Array(Math.ceil(all.big5.length / 8));
all.big5.forEach((code, i) => { if (code >= 0x10000) far[i >> 3] |= 1 << (i & 7); });
const ranges = all['gb18030-ranges'];
check(ranges.length === 207, `gb18030 has ${ranges.length} ranges`);
writeFileSync(fileURLToPath(new URL('src/tables.bin', import.meta.url)),
  Buffer.concat([new Uint8Array(new Uint16Array(units).buffer), far, new Uint8Array(new Uint32Array(ranges.flat()).buffer)]));
