// Asks real Chrome about many patterns and compares the crate's answers: which are wrong and with which message, and what the
// right ones match.
//
// Usage: node renderer/regexp/tests/chrome.mjs <chrome> [--syntax | --matches | --questions <file>]
//   --syntax asks what is wrong with every text of up to three pieces of the grammar, alone and inside what gives them another
//   meaning, and with random longer ones. --matches asks for the match of random patterns in random texts, with the bounds of
//   every group. --questions asks what the file holds, a JSON list of [pattern, flags] and [pattern, flags, text, lastIndex].
//   Without one of them it is --syntax and then --matches.
"use strict";
import { readFileSync } from 'node:fs';
import { answer, ask, compare } from './oracle.mjs';

const [chrome, mode, file] = process.argv.slice(2);
if (!chrome || !(mode === undefined || (mode === '--questions' && file) || mode === '--syntax' || mode === '--matches')) {
  throw new Error('usage: chrome.mjs <chrome> [--syntax | --matches | --questions <file>]');
}

const LETTERS = [...'ab|()?:*+{}1,2[]^-\\&<>=!kcu08xq/.$dpi'];
const FRAMES = [['', ''], ['[', ']'], ['[^', ']'], ['[a-', ']'], ['(?<a>.)', ''], ['(?<', '>.)'], ['a{', '}'], ['\\u{', '}'], ['\\p{', '}'],
  ['[\\q{', '}]'], ['(?=a)', ''], ['(?<=', ')'], ['(?', ')'], ['[a&&', ']'], ['[a--', ']'], ['(a)\\', '']];
const FRAGMENTS = [...LETTERS, '(?:', '(?=', '(?!', '(?<=', '(?<!', '(?<a>', '(?<b>', '(?i:', '(?-s:', '(?m-i:', '\\k<a>', '\\k<b>', '\\1', '\\2',
  '\\b', '\\B', '\\d', '\\W', '\\p{L}', '\\P{Lu}', '\\p{RGI_Emoji}', '\\p{sc=Grek}', '\\u0061', '\\u{61}', '\\ud83d', '\\ude00', '\u{1F600}',
  '\ud83d', '\\x41', '\\cA', '\\c', '\\07', '\\377', '\\400', '{1,2}', '{2,1}', '{3}', '{0,}', '*?', '+?', '[a-z]', '[^', '[]', '&&', '--', '\\q{ab|c}',
  '\\q{x}', '\\-', '\\/', '\\&', '!!', '\u00e9', '\u4e00', '\n'];

function* patterns() {
  for (const a of ['', ...LETTERS]) for (const b of a ? ['', ...LETTERS] : ['']) for (const c of b ? ['', ...LETTERS] : ['']) {
    for (const [i, [before, after]] of FRAMES.entries()) if (i < 3 || !c) yield before + a + b + c + after;
  }
  const { of } = random(1);
  for (let i = 0; i < 150000; i++) yield of(FRAGMENTS, 2, 10);
}

// The same choices on every run: a linear congruential generator, and no more random than the choice of fragments needs.
function random(seed) {
  const below = (n) => (seed = (Math.imul(seed, 1103515245) + 12345) >>> 0, (seed >>> 8) % n);
  const pick = (list) => list[below(list.length)];
  return { below, pick, of: (list, least, most) => Array.from({ length: least + below(most - least + 1) }, () => pick(list)).join('') };
}

const ATOMS = ['a', 'b', 'A', 'k', '1', ' ', '.', '\\w', '\\W', '\\d', '\\s', '\\S', '[ab]', '[^a]', '[a-k]', '[A-K1]', '\\1', '\\2', '\\u212a', '\u017f', '\u00df',
  '\u00e9', '\n', '\\ud83d', '\\ude00', '\u{1F600}', '[\u{1F600}-\u{1F610}]', '[^\\W]', '[]', '[^]',
  '[a\\d]', '[^\\sA-K]', '[\\Sa]'];
const CODE_POINT_ATOMS = [...ATOMS, '\\p{L}', '\\P{Lu}', '\\p{Lu}', '[^\\p{Ll}]', '[\\W\\d]', '[\\S\\p{sc=Latn}]'];
const SET_ATOMS = [...CODE_POINT_ATOMS, '[\\q{ab|a|bk}]', '[\\w--[a-b]]', '[\\w&&[^k]]', '\\p{RGI_Emoji}', '[\\q{ab|}a]', '[^[^a]b]', '[\\p{L}--\\p{Lu}]'];
const ASSERTIONS = ['\\b', '\\B', '^', '$'];
const OPENERS = ['(', '(', '(?:', '(?=', '(?!', '(?<=', '(?<!', '(?i:', '(?-i:', '(?s:', '(?m:'];
const COUNTS = ['', '', '', '*', '+', '?', '*?', '+?', '??', '{2}', '{1,2}', '{2,}', '{0,2}?', '{2,}?', '{0}'];
const TEXTS = [...'aaabbbkkAK1 ,\n', 'ab', '\u{1F600}', '\u{1F600}', '\ud83d', '\ude00', '\u212a', '\u017f', 's', 'S', '\u00df', '\u00e9', '\u00c9', '\u2028'];

function* matches(count, seed) {
  const { below, pick, of } = random(seed);
  const pattern = (atoms, depth) => {
    const terms = Array.from({ length: 1 + below(3) }, () => {
      if (below(9) === 0) return pick(ASSERTIONS);
      if (!depth || below(3)) return pick(atoms) + pick(COUNTS);
      const opener = pick(OPENERS), look = /[=!]/.test(opener);
      return opener + pattern(atoms, depth - 1) + ')' + (look ? '' : pick(COUNTS));
    }).join('');
    return below(4) === 0 ? `${terms}|${depth ? pattern(atoms, depth - 1) : pick(atoms)}` : terms;
  };
  for (let i = 0; i < count; i++) {
    const mode = pick(['', 'u', 'v']), atoms = { '': ATOMS, u: CODE_POINT_ATOMS, v: SET_ATOMS }[mode];
    const flags = ['i', 'm', 's'].filter(() => below(3) === 0).join('') + mode + (below(8) ? '' : 'y');
    const text = of(TEXTS, 0, 10);
    yield [pattern(atoms, 3), flags, text, below(4) ? 0 : below(text.length + 1)];
  }
}

// What takes the crate too long is not asked of Chrome, whose own search would take as long.
async function check(all) {
  const answers = answer(all), questions = all.filter((_, i) => answers[i] !== 'long');
  if (questions.length < all.length) console.log(`${all.length - questions.length} searches too long to finish`);
  return compare(questions, await ask(chrome, questions), answers.filter((a) => a !== 'long'));
}

let same = true;
if (mode === '--questions') same = await check(JSON.parse(readFileSync(file, 'utf8')));
if (!mode || mode === '--syntax') same = await check([...patterns()].flatMap((p) => ['', 'u', 'v'].map((f) => [p, f])));
if (!mode || mode === '--matches') same = await check([...matches(60000, 1)]) && same;
process.exit(same ? 0 : 1);
