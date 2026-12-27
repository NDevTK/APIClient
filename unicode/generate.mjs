// Writes src/tables.bin and src/names.rs from the Unicode Character Database: the properties ECMA-262 §22.2.2.9.7
// UnicodeMatchProperty names, the two case mappings of §22.2.2.7.3 Canonicalize, the full ones of The Unicode Standard §3.13
// Default Case Algorithms, the data of UAX #15 Unicode Normalization Forms, and that of UTS #46 Unicode IDNA Compatibility
// Processing, the line breaking classes of UAX #14 Unicode Line Breaking Algorithm, the classes of UAX #29 Unicode Text
// Segmentation, and what the shaping of a text and UAX #9 Unicode Bidirectional Algorithm ask of a character.
//
// Every set of code points is Chrome 159.0.8154.112's own, compared by asking it `\p{…}` of every code point.
//
// Usage: node unicode/generate.mjs <directory>
//   The directory holds the files of INPUTS, fetched from https://www.unicode.org/Public/17.0.0/<path>; one whose
//   bytes are not the pinned ones is refused.
"use strict";
import { createHash } from 'node:crypto';
import { readFileSync, writeFileSync } from 'node:fs';
import { basename, dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

const INPUTS = {
  'ucd/DerivedCoreProperties.txt': '24c7fed1195c482faaefd5c1e7eb821c5ee1fb6de07ecdbaa64b56a99da22c08',
  'ucd/PropList.txt': '130dcddcaadaf071008bdfce1e7743e04fdfbc910886f017d9f9ac931d8c64dd',
  'ucd/extracted/DerivedBinaryProperties.txt': '13dd09d35a9377e33eb388a01e6581d4bfec6b2685316078c341982fa444071a',
  'ucd/emoji/emoji-data.txt': '2cb2bb9455cda83e8481541ecf5b6dfda66a3bb89efa3fa7c5297eccf607b72b',
  'ucd/DerivedNormalizationProps.txt': '71fd6a206a2c0cdd41feb6b7f656aa31091db45e9cedc926985d718397f9e488',
  'ucd/UnicodeData.txt': '2e1efc1dcb59c575eedf5ccae60f95229f706ee6d031835247d843c11d96470c',
  'ucd/Scripts.txt': '9f5e50d3abaee7d6ce09480f325c706f485ae3240912527e651954d2d6b035bf',
  'ucd/ScriptExtensions.txt': 'ec2107e58825a1586acee8e0911ce18260394ac8b87e535ca325f1ccbeb06bc6',
  'ucd/PropertyValueAliases.txt': '64e9a5f76f7a1e8b5a47d6a1f9a26522a251208f5276bdfa1559dac7cf2e827a',
  'ucd/CaseFolding.txt': 'ff8d8fefbf123574205085d6714c36149eb946d717a0c585c27f0f4ef58c4183',
  'ucd/SpecialCasing.txt': 'efc25faf19de21b92c1194c111c932e03d2a5eaf18194e33f1156e96de4c9588',
  'ucd/extracted/DerivedBidiClass.txt': '4867b4b7f0731ed1bfcd34cc6251211ff1542541fce0734b6fbda139ee80b3a4',
  'ucd/extracted/DerivedJoiningType.txt': 'f39ebe974825d6736aee15582250307aa532b2cfab3caf3f86bd23fddc9c5c4d',
  'ucd/ArabicShaping.txt': '39afa01e680e27d0fd10b67a9b27be13fbaa3d0efecfb5be45991de9a0d267d0',
  'ucd/BidiMirroring.txt': 'a2f16fb873ab4fcdf3221cb1a8a85a134ddd6ed03603181823ff5206af3741ce',
  'ucd/BidiBrackets.txt': 'dadbaf38a0d0246e5b805bf8725cb81b7c621f93d030595635f5ba2c2f179428',
  'ucd/LineBreak.txt': 'e6a18fa91f8f6a6f8e534b1d3f128c21ada45bfe152eb6b1bcc5e15fd8ac92e6',
  'ucd/EastAsianWidth.txt': 'ea7ce50f3444a050333448dffef1cadd9325af55cbb764b4a2280faf52170a33',
  'ucd/auxiliary/GraphemeBreakProperty.txt': 'd6b51d1d2ae5c33b451b7ed994b48f1f4dc62b2272a5831e7fd418514a6bae89',
  'ucd/auxiliary/WordBreakProperty.txt': '72274cac1e6b919507db35655c3e175aa27274668a1ece95c28d2069f2ad9852',
  'ucd/auxiliary/SentenceBreakProperty.txt': '871c0c985ad95125e25b302414065a10839d068970bceb383ecec138f22a0a18',
  'idna/IdnaMappingTable.txt': '87f05505dc026fdb2bff16132bdc68a8014675836882a9a2b1844540ad3be382',
  'emoji/emoji-sequences.txt': '12cc8267dc33cbd11ed32bcf6fc5dc2ad9c7a77bae1bdfba2f41b1b9b3ead8dd',
  'emoji/emoji-zwj-sequences.txt': '5b25441daed2322b068c5e70cda522946a4f0274df864445a1965a92e5fc5cad',
};
// ECMA-262 Table 66: Binary Unicode property aliases, each with the names a pattern may use.
const BINARY = `ASCII_Hex_Digit AHex|Alphabetic Alpha|Bidi_Control Bidi_C|Bidi_Mirrored Bidi_M|Case_Ignorable CI|Cased|
Changes_When_Casefolded CWCF|Changes_When_Casemapped CWCM|Changes_When_Lowercased CWL|Changes_When_NFKC_Casefolded CWKCF|
Changes_When_Titlecased CWT|Changes_When_Uppercased CWU|Dash|Default_Ignorable_Code_Point DI|Deprecated Dep|Diacritic Dia|
Emoji|Emoji_Component EComp|Emoji_Modifier EMod|Emoji_Modifier_Base EBase|Emoji_Presentation EPres|Extended_Pictographic ExtPict|
Extender Ext|Grapheme_Base Gr_Base|Grapheme_Extend Gr_Ext|Hex_Digit Hex|IDS_Binary_Operator IDSB|IDS_Trinary_Operator IDST|
ID_Continue IDC|ID_Start IDS|Ideographic Ideo|Join_Control Join_C|Logical_Order_Exception LOE|Lowercase Lower|Math|
Noncharacter_Code_Point NChar|Pattern_Syntax Pat_Syn|Pattern_White_Space Pat_WS|Quotation_Mark QMark|Radical|
Regional_Indicator RI|Sentence_Terminal STerm|Soft_Dotted SD|Terminal_Punctuation Term|Unified_Ideograph UIdeo|Uppercase Upper|
Variation_Selector VS|White_Space space|XID_Continue XIDC|XID_Start XIDS`.replace(/\n/g, '').split('|').map((r) => r.split(' '));
// Table 67: Binary Unicode properties of strings. RGI_Emoji is all the others together.
const STRINGS = ['Basic_Emoji', 'Emoji_Keycap_Sequence', 'RGI_Emoji_Flag_Sequence', 'RGI_Emoji_Modifier_Sequence',
  'RGI_Emoji_Tag_Sequence', 'RGI_Emoji_ZWJ_Sequence'];
const END = 0x110000;

const dir = process.argv[2];
if (!dir) throw new Error('usage: generate.mjs <directory>');
const files = {}, missing = {};
for (const [path, sha256] of Object.entries(INPUTS)) {
  const bytes = readFileSync(join(dir, basename(path)));
  const got = createHash('sha256').update(bytes).digest('hex');
  if (got !== sha256) throw new Error(`${path} has the digest ${got}, not the pinned one`);
  // The lines that say what a code point has which the file does not name.
  missing[basename(path, '.txt')] = [...bytes.toString('utf8').matchAll(/^# @missing: ([0-9A-F.]+); (\w+)/gm)];
  files[basename(path, '.txt')] = bytes.toString('utf8').split('\n').map((l) => l.split('#')[0].split(';').map((f) => f.trim()))
    .filter((f) => f.length > 1);
}
const hex = (s) => parseInt(s, 16);
const range = (s) => { const [a, b] = s.split('..').map(hex); return [a, b ?? a]; };

// A set is a byte for each code point while it is made, and its ranges once it is written.
const sets = new Map();
const setOf = (name) => sets.get(name) ?? sets.set(name, new Uint8Array(END)).get(name);
const put = (name, [a, b]) => setOf(name).fill(1, a, b + 1);
const all = (name, f) => { const s = setOf(name); for (let c = 0; c < END; c++) s[c] = f(c) ? 1 : 0; };

for (const file of ['DerivedCoreProperties', 'PropList', 'DerivedBinaryProperties', 'emoji-data', 'DerivedNormalizationProps']) {
  for (const [codes, property, value] of files[file]) {
    if (value === undefined && BINARY.some(([n]) => n === property)) put(`b:${property}`, range(codes));
  }
}
put('b:ASCII', [0, 0x7F]);
put('b:Any', [0, END - 1]);

const category = new Array(END).fill('Cn');
const upper = new Map();
for (let i = 0; i < files.UnicodeData.length; i++) {
  const [code, name, gc, , , , , , , , , , up] = files.UnicodeData[i];
  const first = hex(code), last = name.endsWith(', First>') ? hex(files.UnicodeData[++i][0]) : first;
  category.fill(gc, first, last + 1);
  if (up) upper.set(first, hex(up));
}
all('b:Assigned', (c) => category[c] !== 'Cn');

const aliases = { gc: [], sc: [] };
for (const [property, ...names] of files.PropertyValueAliases) {
  // Hrkt, a value no code point has, is one §22.2.1.1 Early Errors takes and Chrome 159.0.8154.112 refuses.
  if (property in aliases && names[0] !== 'Hrkt') aliases[property].push([...new Set(names)]);
}
// The groups of UAX #44 §5.7.1 General Category Values, which the file's comments state.
const GROUPS = { C: /^C/, L: /^L/, LC: /^L[ltu]$/, M: /^M/, N: /^N/, P: /^P/, S: /^S/, Z: /^Z/ };
for (const [short] of aliases.gc) all(`gc:${short}`, (c) => (GROUPS[short] ? GROUPS[short].test(category[c]) : category[c] === short));

const script = new Array(END).fill('Unknown');
for (const [codes, name] of files.Scripts) script.fill(name, range(codes)[0], range(codes)[1] + 1);
const extensions = new Map();
for (const [codes, names] of files.ScriptExtensions) {
  const [a, b] = range(codes);
  for (let c = a; c <= b; c++) extensions.set(c, new Set(names.split(' ')));
}
for (const [short, long] of aliases.sc) {
  all(`sc:${short}`, (c) => script[c] === (long ?? short));
  all(`scx:${short}`, (c) => (extensions.has(c) ? extensions.get(c).has(short) : script[c] === (long ?? short)));
}

// §22.2.2.7.3 Canonicalize where neither `u` nor `v` is given: the default uppercase, taken only where it is one unit and
// does not lead from outside ASCII into it. A code point past the BMP is two characters there, and no letter.
const wider = new Set(files.SpecialCasing.filter((f) => f[4] === '' || f.length === 4).filter((f) => f[3].includes(' ')).map((f) => hex(f[0])));
const uppercase = [...upper].filter(([c, u]) => c < 0x10000 && u < 0x10000 && !wider.has(c) && !(c >= 128 && u < 128));
// …and where one is: simple case folding, the file's statuses C and S.
const fold = files.CaseFolding.filter(([, status]) => status === 'C' || status === 'S').map(([c, , to]) => [hex(c), hex(to)]);

// UnicodeData's own mappings, and what SpecialCasing.txt says of a character whatever stands around it.
const special = files.SpecialCasing.filter((f) => f[4] === '' || f.length === 4);
const full = (field, column) => {
  const to = new Map(files.UnicodeData.filter((f) => f[field]).map((f) => [hex(f[0]), [hex(f[field])]]));
  for (const f of special) to.set(hex(f[0]), f[column].split(' ').map(hex));
  return [...to].filter(([c, [a, ...more]]) => more.length || a !== c);
};
// The title case, where it is not the uppercase: that of a letter that is two, and of one that stays as it is.
const titles = new Map(files.UnicodeData.filter((f) => f[14] || f[12]).map((f) => [hex(f[0]), [hex(f[14] || f[12])]]));
for (const f of special) titles.set(hex(f[0]), f[2].split(' ').map(hex));
const uppers = new Map(full(12, 3));
const title = [...titles].filter(([c, to]) => `${uppers.get(c) ?? c}` !== `${to}`);

// UAX #15: what a character comes apart into, all the way, and which two become one.
const apart = new Map(), compatible = new Set();
for (const f of files.UnicodeData) {
  if (!f[5]) continue;
  const [, tag, codes] = /^(<\w+> )?(.*)$/.exec(f[5]);
  apart.set(hex(f[0]), codes.split(' ').map(hex));
  if (tag) compatible.add(hex(f[0]));
}
const whole = (c, all) => (apart.has(c) && (all || !compatible.has(c)) ? apart.get(c).flatMap((d) => whole(d, all)) : [c]);
const canonical = [...apart.keys()].filter((c) => !compatible.has(c)).map((c) => [c, whole(c, false)]);
const compatibility = [...apart.keys()].map((c) => [c, whole(c, true)]).filter(([c, to]) => String(to) !== String(whole(c, false)));
// The same one step at a time.
const steps = [...apart].filter(([c]) => !compatible.has(c));
const excluded = new Uint8Array(END);
for (const [codes, property] of files.DerivedNormalizationProps) {
  if (property === 'Full_Composition_Exclusion') excluded.fill(1, range(codes)[0], range(codes)[1] + 1);
}
const pairs = [...apart].filter(([c, to]) => to.length === 2 && !compatible.has(c) && !excluded[c]).map(([c, [a, b]]) => [a, b, c]);
const classes = files.UnicodeData.filter((f) => f[3] !== '0').map((f) => [hex(f[0]), [Number(f[3])]]);

// UTS #46 §5 IDNA Mapping Table: what is neither named here nor disallowed stands as it is.
const idna = [];
for (const [codes, status, to] of files.IdnaMappingTable) {
  if (status === 'disallowed') put('idna:disallowed', range(codes));
  if (status !== 'mapped' && status !== 'ignored') continue;
  const [a, b] = range(codes);
  for (let c = a; c <= b; c++) idna.push([c, status === 'mapped' ? to.split(' ').map(hex) : []]);
}
const LONG = { Left_To_Right: 'L', Right_To_Left: 'R', Arabic_Letter: 'AL', European_Terminator: 'ET', Boundary_Neutral: 'BN' };
const bidi = new Array(END).fill('L');
for (const [, codes, name] of missing.DerivedBidiClass) bidi.fill(LONG[name] ?? name, range(codes)[0], range(codes)[1] + 1);
for (const [codes, name] of files.DerivedBidiClass) bidi.fill(name, range(codes)[0], range(codes)[1] + 1);
const RIGHT = ['R', 'AL'], NEUTRAL = ['ES', 'CS', 'ET', 'ON', 'BN', 'NSM'];
const directions = { L: ['L'], R: RIGHT, AN: ['AN'], EN: ['EN'], NEUTRAL, NSM: ['NSM'] };
for (const [name, of] of Object.entries(directions)) all(`bidi:${name}`, (c) => of.includes(bidi[c]));
for (const [codes, type] of files.DerivedJoiningType) {
  if ('LD'.includes(type)) put('join:BEFORE', range(codes));
  if ('RD'.includes(type)) put('join:AFTER', range(codes));
  if (type === 'T') put('join:THROUGH', range(codes));
}

// UAX #14 §6: the class of each code point as rule LB1 resolves it, and what the rules ask beside it. Runs of a class and a length.
const WIDE = { Wide: 'W', Neutral: 'N' };
const width = new Array(END).fill('N');
for (const [, codes, name] of missing.EastAsianWidth) width.fill(WIDE[name] ?? name, range(codes)[0], range(codes)[1] + 1);
for (const [codes, name] of files.EastAsianWidth) width.fill(name, range(codes)[0], range(codes)[1] + 1);
const LINE = { Ideographic: 'ID', Prefix_Numeric: 'PR', Unknown: 'XX' };
const line = new Array(END).fill('XX');
for (const [, codes, name] of missing.LineBreak) line.fill(LINE[name] ?? name, range(codes)[0], range(codes)[1] + 1);
for (const [codes, name] of files.LineBreak) line.fill(name, range(codes)[0], range(codes)[1] + 1);
const BREAKS = ['AK', 'AL', 'AP', 'AS', 'B2', 'BA', 'BB', 'BK', 'CB', 'CL', 'CM', 'CP', 'CR', 'EB', 'EM', 'EX', 'GL', 'H2', 'H3', 'HH', 'HL',
  'HY', 'ID', 'IN', 'IS', 'JL', 'JT', 'JV', 'LF', 'NL', 'NS', 'NU', 'OP', 'PO', 'PR', 'QU', 'RI', 'SP', 'SY', 'VF', 'VI', 'WJ', 'ZW', 'ZWJ',
  'QUPi', 'QUPf', 'IDCn', 'ALCn', 'Dotted'];
const breaks = (c) => {
  const gc = category[c], own = line[c];
  if (own === 'QU' && (gc === 'Pi' || gc === 'Pf')) return own + gc;
  if (gc === 'Cn' && setOf('b:Extended_Pictographic')[c]) return own === 'ID' ? 'IDCn' : 'ALCn';
  if (c === 0x25CC) return 'Dotted';
  if (own === 'SA') return gc === 'Mn' || gc === 'Mc' ? 'CM' : 'AL';
  return { AI: 'AL', SG: 'AL', XX: 'AL', CJ: 'NS' }[own] ?? own;
};
const runs = (names, name, more = (c, of) => of) => {
  const all = [];
  for (let c = 0; c < END; c++) {
    const of = names.indexOf(name(c));
    if (of < 0) throw new Error(`the class of U+${c.toString(16)} is ${name(c)}`);
    const row = more(c, of);
    if (all.at(-1)?.[0] === row) all.at(-1)[1]++; else all.push([row, 1]);
  }
  return all;
};
const lines = runs(BREAKS, breaks, (c, of) => of * 2 + ('FWH'.includes(width[c]) ? 1 : 0));

// UAX #29: the classes of each of its three algorithms, in the order of segment.rs.
const propertyOf = (file) => {
  const own = new Array(END).fill('Other');
  for (const [codes, name] of files[file]) own.fill(name, range(codes)[0], range(codes)[1] + 1);
  return own;
};
const [cluster, word, sentence] = ['GraphemeBreakProperty', 'WordBreakProperty', 'SentenceBreakProperty'].map(propertyOf);
const conjunct = new Array(END).fill('None');
for (const [codes, property, value] of files.DerivedCoreProperties) {
  if (property === 'InCB') conjunct.fill(value, range(codes)[0], range(codes)[1] + 1);
}
const GRAPHEMES = ['Other', 'CR', 'LF', 'Control', 'Extend', 'ZWJ', 'Regional_Indicator', 'Prepend', 'SpacingMark', 'L', 'V', 'T', 'LV', 'LVT',
  'Pictographic', 'Consonant', 'Linker', 'Mark'];
const graphemes = runs(GRAPHEMES, (c) => {
  const own = cluster[c], of = conjunct[c];
  if (own === 'Extend') return { Extend: 'Extend', Linker: 'Linker', None: 'Mark' }[of];
  if (of !== 'None' && !(own === 'Other' && of === 'Consonant') && own !== 'ZWJ') throw new Error(`U+${c.toString(16)} is ${own} and ${of}`);
  if (own !== 'Other') return own;
  return of === 'Consonant' ? of : setOf('b:Extended_Pictographic')[c] ? 'Pictographic' : own;
});
const WORDS = ['Other', 'CR', 'LF', 'Newline', 'Extend', 'ZWJ', 'Format', 'Regional_Indicator', 'WSegSpace', 'ALetter', 'Hebrew_Letter',
  'Numeric', 'ExtendNumLet', 'Single_Quote', 'Double_Quote', 'MidNumLet', 'MidLetter', 'MidNum', 'Katakana', 'Ideograph', 'Complex',
  'Pictographic', 'PictographicLetter', 'Iteration', 'Sign'];
const words = runs(WORDS, (c) => {
  const own = word[c], isPicture = setOf('b:Extended_Pictographic')[c];
  if (own === 'ALetter' && isPicture) return 'PictographicLetter';
  const isIdeograph = setOf('b:Ideographic')[c];
  if (script[c] === 'Han') return isIdeograph ? 'Ideograph' : 'Iteration';
  if (own !== 'Other') return own;
  if (script[c] === 'Hiragana') return 'Ideograph';
  if (isIdeograph) return 'Sign';
  if (line[c] === 'SA') return 'Complex';
  return isPicture ? 'Pictographic' : own;
});
const SENTENCES = ['Other', 'CR', 'LF', 'Sep', 'Extend', 'Format', 'Sp', 'Lower', 'Upper', 'OLetter', 'Numeric', 'ATerm', 'SContinue', 'STerm',
  'Close'];
const sentences = runs(SENTENCES, (c) => sentence[c]);

// What a text's shaping asks: the category of a character, its script, and how it joins with those beside it. A letter of the groups that
// ArabicShaping.txt has for Syriac's own forms is of a class for itself.
const CATEGORIES = aliases.gc.map(([short]) => short).filter((short) => !GROUPS[short]).sort();
const categories = runs(CATEGORIES, (c) => category[c]);
const SCRIPTS = aliases.sc.map(([short]) => short).sort();
const shortOf = new Map(aliases.sc.map(([short, long]) => [long ?? short, short]));
const scripts = runs(SCRIPTS, (c) => shortOf.get(script[c]));
const alsoOf = [...extensions].map(([c, names]) => [c, [...names].map((name) => SCRIPTS.indexOf(name)).sort((a, b) => a - b)]);
const JOINS = ['U', 'T', 'L', 'R', 'D', 'C', 'ALAPH', 'DALATH RISH'];
const joining = new Array(END).fill('U');
for (const [codes, type] of files.DerivedJoiningType) joining.fill(type, range(codes)[0], range(codes)[1] + 1);
for (const [code, , , group] of files.ArabicShaping) if (JOINS.includes(group)) joining[hex(code)] = group;
const joins = runs(JOINS, (c) => joining[c]);
const mirrors = files.BidiMirroring.map(([c, to]) => [hex(c), hex(to)]);
const BIDI = ['L', 'R', 'AL', 'EN', 'ES', 'ET', 'AN', 'CS', 'NSM', 'BN', 'B', 'S', 'WS', 'ON', 'LRE', 'LRO', 'RLE', 'RLO', 'PDF', 'LRI', 'RLI',
  'FSI', 'PDI'];
const bidis = runs(BIDI, (c) => bidi[c]);
// Twice its other half, one more for one that opens.
const brackets = files.BidiBrackets.map(([c, to, kind]) => [hex(c), [hex(to) * 2 + (kind === 'o' ? 1 : 0)]]);

const sequences = new Map(STRINGS.map((n) => [n, []]));
for (const [codes, kind] of [...files['emoji-sequences'], ...files['emoji-zwj-sequences']]) {
  if (codes.includes('..')) { const [a, b] = range(codes); for (let c = a; c <= b; c++) sequences.get(kind).push([c]); }
  else sequences.get(kind).push(codes.split(' ').map(hex));
}
sequences.set('RGI_Emoji', STRINGS.flatMap((n) => sequences.get(n)));

// The file: numbers in seven bits a byte, the lowest first, the high bit set where more follow.
const bytes = [];
const number = (n) => { for (; n > 127; n >>>= 7) bytes.push((n & 127) | 128); bytes.push(n); };
const places = new Map();
const place = (name, write) => { places.set(name, bytes.length); write(); };
const written = new Map();   // most scripts have one set under both properties
for (const [name, set] of sets) {
  const runs = [];
  for (let c = 0; c < END; c++) if (set[c]) { const a = c; while (c < END && set[c]) c++; runs.push([a, c]); }
  const key = runs.join(' ');
  if (written.has(key)) { places.set(name, written.get(key)); continue; }
  written.set(key, bytes.length);
  place(name, () => { number(runs.length); let at = 0; for (const [a, b] of runs) { number(a - at); number(b - a); at = b; } });
}
const mapping = (pairs) => {
  number(pairs.length);
  let at = 0;
  for (const [c, to] of pairs.sort((x, y) => x[0] - y[0])) { number(c - at); number(to > c ? (to - c) * 2 : (c - to) * 2 + 1); at = c; }
};
place('UPPERCASE', () => mapping(uppercase));
place('FOLD', () => mapping(fold));
const texts = (rows) => {
  number(rows.length);
  let at = 0;
  for (const [c, to] of rows.sort((x, y) => x[0] - y[0])) { number(c - at); number(to.length); to.forEach(number); at = c; }
};
place('LOWER', () => texts(full(13, 1)));
place('UPPER', () => texts(full(12, 3)));
place('TITLE', () => texts(title));
place('CANONICAL', () => texts(canonical));
place('COMPATIBILITY', () => texts(compatibility));
place('CLASSES', () => texts(classes));
place('IDNA', () => texts(idna));
place('BREAKS', () => { number(lines.length); for (const run of lines) run.forEach(number); });
for (const [name, all] of Object.entries({ GRAPHEMES: graphemes, WORDS: words, SENTENCES: sentences })) {
  place(name, () => { number(all.length); for (const run of all) run.forEach(number); });
}
for (const [name, all] of Object.entries({ CATEGORY: categories, SCRIPT: scripts, JOINS: joins, BIDI: bidis })) {
  place(name, () => { number(all.length); for (const run of all) run.forEach(number); });
}
place('ALSO', () => texts(alsoOf));
place('STEPS', () => texts(steps));
place('BRACKETS', () => texts(brackets));
place('MIRRORS', () => mapping(mirrors));
place('PAIRS', () => { number(pairs.length); for (const pair of pairs) pair.forEach(number); });
for (const [name, list] of sequences) place(name, () => { number(list.length); for (const s of list) { number(s.length); s.forEach(number); } });

const out = join(dirname(fileURLToPath(import.meta.url)), 'src');
const named = (rows) => rows.flat().sort((a, b) => (a[0] < b[0] ? -1 : 1)).map(([n, p]) => `    ("${n}", ${p}),\n`).join('');
const under = (prefix, rows) => named(rows.map((names) => names.map((n) => [n, places.get(prefix + names[0])])));
const table = (doc, name, rows) => `/// ${doc}\npub(crate) static ${name}: &[(&str, u32)] = &[\n${rows}];\n\n`;
writeFileSync(join(out, 'tables.bin'), Buffer.from(bytes));
writeFileSync(join(out, 'names.rs'), `//! Written by ../generate.mjs from the Unicode Character Database 17.0.0. Each table is in the order of its names, and gives
//! where in tables.bin its name's entry begins.

${table('General_Category values.', 'CATEGORIES', under('gc:', aliases.gc))}${
  table('Script values.', 'SCRIPTS', under('sc:', aliases.sc))}${
  table('Script values, as Script_Extensions takes them.', 'SCRIPT_EXTENSIONS', under('scx:', aliases.sc))}${
  table('Binary properties.', 'BINARY', under('b:', [...BINARY, ['ASCII'], ['Any'], ['Assigned']]))}${
  table('Binary properties of strings.', 'STRINGS', named([...sequences.keys()].map((n) => [[n, places.get(n)]])))}pub(crate) const UPPERCASE: u32 = ${places.get('UPPERCASE')};
pub(crate) const FOLD: u32 = ${places.get('FOLD')};
/// Of these, each code point has a sequence of others.
pub(crate) const LOWER: u32 = ${places.get('LOWER')};
pub(crate) const UPPER: u32 = ${places.get('UPPER')};
pub(crate) const TITLE: u32 = ${places.get('TITLE')};
pub(crate) const CANONICAL: u32 = ${places.get('CANONICAL')};
pub(crate) const COMPATIBILITY: u32 = ${places.get('COMPATIBILITY')};
pub(crate) const CLASSES: u32 = ${places.get('CLASSES')};
pub(crate) const IDNA: u32 = ${places.get('IDNA')};
/// Two code points and the one they become.
pub(crate) const PAIRS: u32 = ${places.get('PAIRS')};
/// Runs of code points: twice the number of a line breaking class, one more for East Asian ones, and how many.
pub(crate) const BREAKS: u32 = ${places.get('BREAKS')};
/// Runs of the classes of UAX #29, and how many code points each has.
pub(crate) const GRAPHEMES: u32 = ${places.get('GRAPHEMES')};
pub(crate) const WORDS: u32 = ${places.get('WORDS')};
pub(crate) const SENTENCES: u32 = ${places.get('SENTENCES')};
/// Runs of what character.rs and bidi.rs have, and how many code points each has.
pub(crate) const CATEGORY: u32 = ${places.get('CATEGORY')};
pub(crate) const SCRIPT: u32 = ${places.get('SCRIPT')};
pub(crate) const JOINS: u32 = ${places.get('JOINS')};
pub(crate) const BIDI: u32 = ${places.get('BIDI')};
/// The scripts of a character that has several, by their numbers.
pub(crate) const ALSO: u32 = ${places.get('ALSO')};
/// The other half of a bracket: twice the code point, one more where this one opens.
pub(crate) const BRACKETS: u32 = ${places.get('BRACKETS')};
/// What a code point is apart in one canonical step: one, or two.
pub(crate) const STEPS: u32 = ${places.get('STEPS')};
pub(crate) const MIRRORS: u32 = ${places.get('MIRRORS')};
/// ISO 15924's codes of the scripts, by their numbers.
pub(crate) static SCRIPT_CODES: &[[u8; 4]] = &[
${SCRIPTS.map((code) => `    *b"${code}",\n`).join('')}];
/// Sets.
pub(crate) const DISALLOWED: u32 = ${places.get('idna:disallowed')};
${Object.keys(directions).map((n) => `pub(crate) const BIDI_${n}: u32 = ${places.get(`bidi:${n}`)};\n`).join('')}${
  ['BEFORE', 'AFTER', 'THROUGH'].map((n) => `pub(crate) const JOINS_${n}: u32 = ${places.get(`join:${n}`)};\n`).join('')}`);
console.log(`${written.size} sets, ${uppercase.length} and ${fold.length} mappings, ${bytes.length} bytes`);
