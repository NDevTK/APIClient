// Writes src/orthographies.txt from the .orth files of a fontconfig source tree, as its fc-lang/fc-lang.py reads them:
//   node host/fonts/orthographies.mjs <fontconfig>/fc-lang > host/fonts/src/orthographies.txt
// A row is a language and the characters its text is written in: ranges in hexadecimal, each start stated from the end of the
// range before it, `.` before the last one's count past its start. A row with the characters of an earlier one names it.
import { readFileSync, readdirSync } from 'node:fs';
import { join } from 'node:path';

const dir = process.argv[2];

function lines(file) {
  return readFileSync(join(dir, file), 'utf8').split('\n').flatMap((line) => {
    if (line.startsWith('include ')) return lines(line.slice(8).trim());
    const text = line.split('#')[0].trim().split('\t')[0].trim();
    return text === '' ? [] : [text];
  });
}

function row(file) {
  const chars = new Set();
  for (const line of lines(file)) {
    const drop = line.startsWith('-');
    const ends = (drop ? line.slice(1) : line).split(/-|\.\./).map((v) => parseInt(v, 16));
    if (ends.length > 2 || ends.some(Number.isNaN)) throw new Error(`${file}: ${line}`);
    for (let c = ends[0]; c <= ends.at(-1); c++) drop ? chars.delete(c) : chars.add(c);
  }
  const ranges = [];
  for (const c of [...chars].sort((a, b) => a - b)) {
    if (ranges.length > 0 && ranges.at(-1)[1] === c - 1) ranges.at(-1)[1] = c;
    else ranges.push([c, c]);
  }
  let end = 0;
  return ranges.map(([a, b]) => {
    const text = (a - end).toString(16) + (b > a ? '.' + (b - a).toString(16) : '');
    end = b;
    return text;
  }).join(' ');
}

const known = new Map();
// By the bytes of the file's name, which puts a language before its territories.
for (const file of readdirSync(dir).filter((f) => f.endsWith('.orth')).sort()) {
  const lang = file.slice(0, -5).replaceAll('_', '-').toLowerCase();
  const chars = row(file);
  process.stdout.write(`${lang} ${known.has(chars) ? '=' + known.get(chars) : chars}\n`);
  if (!known.has(chars)) known.set(chars, lang);
}
