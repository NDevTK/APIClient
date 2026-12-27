// Writes collation.bin, which src/collate.rs reads: the collation elements of the root of CLDR, and what each language orders otherwise.
//
//   node renderer/locale/collation.mjs <common>
//
// The directory is `common` of core.zip of one version of CLDR, with `uca` and `collation`.
import { createHash } from "node:crypto";
import { readFileSync, readdirSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath } from "node:url";

const directory = process.argv[2];
const hash = createHash("sha256");
const read = path => {
  const bytes = readFileSync(join(directory, path));
  hash.update(`${path}\0`).update(bytes);
  return bytes.toString();
};
const nfd = text => text.normalize("NFD");

// An element is a primary, a secondary and a tertiary weight, each a node: a weight of the root, and behind it, in order, those that a
// language puts between it and the next one. A node of a primary has the secondaries that stand with it, and one of these the tertiaries.
class Node {
  constructor(of, list) {
    Object.assign(this, { of, list, below: new Map() });
  }
  /** The list that begins with a weight of the root below this node. */
  under(weight) {
    let list = this.below.get(weight);
    if (!list) this.below.set(weight, list = []), list.push(new Node(weight, list));
    return list;
  }
}
class Weights {
  primaries = new Map();
  primary(weight) {
    let list = this.primaries.get(weight);
    if (!list) this.primaries.set(weight, list = []), list.push(new Node(weight, list));
    return list;
  }
  element([p, s, t]) {
    const primary = this.primary(p)[0], secondary = primary.under(s)[0];
    return [primary, secondary, secondary.under(t)[0]];
  }
}

const root = new Map(), variables = new Set();
for (const line of read("uca/allkeys_CLDR.txt").split("\n")) {
  const found = line.match(/^([0-9A-F ]+?) *; ([^#]+)/);
  if (!found) continue;
  const text = String.fromCodePoint(...found[1].split(" ").map(code => parseInt(code, 16)));
  const elements = [...found[2].matchAll(/\[([.*])([0-9A-F]{4})\.([0-9A-F]{4})\.([0-9A-F]{4})\]/g)].map(([, kind, ...weights]) => {
    const element = weights.map(weight => parseInt(weight, 16));
    if (kind === "*") variables.add(element[0]);
    return element;
  });
  // What NFD takes apart is never asked for.
  if (nfd(text) === text) root.set(text, elements);
}
const lastVariable = Math.max(...variables);
const rootPrimaries = [...new Set([...root.values()].flat().map(([p]) => p))].sort((a, b) => a - b);

/** UTS #10 §10.1.3 Implicit Weights of what the table does not have. */
const isUnified = code => /\p{Unified_Ideograph}/u.test(String.fromCodePoint(code));
const implicit = code => {
  if (code >= 0xd800 && code < 0xe000) return [[0xfffd, 0x20, 2]];
  const core = code >= 0x4e00 && code <= 0x9fff || code >= 0xf900 && code <= 0xfaff;
  const [base, offset] = /\p{Script=Tangut}/u.test(String.fromCodePoint(code)) ? [0xfb00, code - 0x17000]
    : /\p{Script=Nushu}/u.test(String.fromCodePoint(code)) ? [0xfb01, code - 0x1b170]
    : /\p{Script=Khitan_Small_Script}/u.test(String.fromCodePoint(code)) ? [0xfb02, code - 0x18b00]
    : [(isUnified(code) ? (core ? 0xfb40 : 0xfb80) : 0xfbc0) + (code >> 15), code & 0x7fff];
  return [[base, 0x20, 2], [offset | 0x8000, 0, 0]];
};

/** The rules of a type of a file, with what they import. */
const files = new Map();
const rulesOf = (tag, type) => {
  const file = tag.replaceAll("-", "_") || "root";
  if (!files.has(file)) files.set(file, read(`collation/${file}.xml`).replace(/<!--[^]*?-->/g, ""));
  // ICU has the short orders of Han, of the characters that are in use.
  const all = [...files.get(file).matchAll(/<collation\s([^>]*)>([^]*?)<\/collation\s*>/g)].filter(([, attributes]) => !attributes.includes("proposed"));
  const mine = all.filter(([, attributes]) => attributes.match(/type=["']([^"']+)/)[1] === type);
  const found = mine.find(([, attributes]) => attributes.includes("short")) ?? mine[0];
  if (!found) return undefined;
  const rules = found[2].match(/<cr>\s*(?:<!\[CDATA\[)?([^]*?)(?:\]\]>)?\s*<\/cr>/)?.[1] ?? "";
  return rules;
};
const LONG = { phonebk: "phonebook", trad: "traditional" };
const imported = name => {
  const [tag, type = "standard"] = name.split("-u-co-");
  return rulesOf(tag === "und" ? "" : tag, LONG[type] ?? type);
};

/** UTS #35 Part 5 §3.2 Rule Syntax: what the rules say, one after the other. */
const parsed = given => {
  const rules = given.replace(/\\u([0-9a-fA-F]{4})|\\U([0-9a-fA-F]{8})/g, (_, short, long, place) => {
    const text = String.fromCodePoint(parseInt(short ?? long, 16)).replace("'", "''");
    const isQuoted = given.slice(0, place).split("'").length % 2 === 0;
    return isQuoted ? text : `'${text}'`;
  });
  const out = [];
  let at = 0;
  const skip = () => {
    for (;;) {
      if (/[\s\u200e\u200f]/.test(rules[at] ?? "")) at++;
      else if (rules[at] === "#") while (at < rules.length && rules[at] !== "\n") at++;
      else return;
    }
  };
  const text = () => {
    let out = "";
    for (;;) {
      skip();
      const c = rules[at];
      if (c === undefined) return out;
      if (c === "'") {
        if (rules[at + 1] === "'") out += "'", at += 2;
        else {
          const end = rules.indexOf("'", at + 1);
          out += rules.slice(at + 1, end), at = end + 1;
        }
      } else if (c === "\\") {
        out += rules[at + 1], at += 2;
      } else if (/[!-\/:-@\[-`{-~]/.test(c)) return out;
      else out += c, at++;
    }
  };
  const special = () => {
    // A set in brackets has brackets of its own.
    let depth = 0, end = at;
    do {
      if (rules[end] === "[") depth++;
      if (rules[end] === "]") depth--;
      end++;
    } while (depth);
    const inner = rules.slice(at + 1, end - 1).trim().replace(/\s+/g, " ");
    at = end;
    return inner;
  };
  for (;;) {
    skip();
    if (at >= rules.length) return out;
    if (rules[at] === "[") out.push({ option: special() });
    else if (rules[at] === "&") {
      at++, skip();
      let before = 0;
      if (rules.startsWith("[before", at)) before = +special().split(" ")[1], skip();
      out.push(rules[at] === "[" ? { reset: special(), before, isPlace: true } : { reset: text(), before });
    } else {
      const sign = rules.slice(at).match(/^(<{1,4}|=)(\*?)/);
      if (!sign) throw new Error(`no rule at ${rules.slice(at, at + 40)}`);
      at += sign[0].length;
      const strength = sign[1] === "=" ? 0 : sign[1].length;
      let of = text(), prefix = "", more = "";
      if (sign[2]) {
        const all = [...of], list = [];
        while (rules[at] === "-") {
          at++;
          const next = [...text()];
          for (let code = all.at(-1).codePointAt(0) + 1; code <= next[0].codePointAt(0); code++) all.push(String.fromCodePoint(code));
          all.push(...next.slice(1));
        }
        for (const one of all) list.push(one);
        for (const one of list) out.push({ strength, of: one });
        continue;
      }
      for (;;) {
        if (rules[at] === "|") at++, prefix = of, of = text();
        else if (rules[at] === "/") at++, more = text();
        else if (rules[at] === "-" && of === "") throw new Error("a range without a star");
        else break;
      }
      out.push({ strength, of, prefix, more });
    }
  }
};

/** A primary before all of Han's, whose place more than 65536 characters are put behind: they go on under the next ones. */
const HAN = 0xfb3c;
const LEVEL = { COMMON: [0, 0x20, 2] };
/** What a language orders otherwise, and the options that its rules set. */
const tailored = rules => {
  const weights = new Weights(), own = new Map(), options = [];
  const suppressed = [];
  const longest = Math.max(...[...root.keys()].map(text => text.length));
  const elements = text => {
    const chars = nfd(text), out = [];
    let at = 0;
    while (at < chars.length) {
      let found, end;
      for (end = Math.min(chars.length, at + 24); end > at; end--) {
        const part = chars.slice(at, end);
        found = own.get(part) ?? (part.length <= longest && !suppressed.some(set => set.test(part[0]) && [...part].length > 1) ? root.get(part)?.map(of => weights.element(of)) : undefined);
        if (found) break;
      }
      if (!found) {
        const code = chars.codePointAt(at);
        end = at + (code > 0xffff ? 2 : 1);
        found = implicit(code).map(of => weights.element(of));
      }
      out.push(...found);
      at = end;
    }
    return out;
  };
  const strengthOf = ([p, s, t]) => (p.of ? 1 : s.of ? 2 : t.of ? 3 : 5);
  let now;
  const apply = rules => {
    for (const rule of parsed(rules)) {
      if (rule.option !== undefined) {
        const [name, ...words] = rule.option.split(" ");
        if (name === "import") {
          const more = imported(words[0]);
          if (more === undefined) throw new Error(`nothing to import: ${words[0]}`);
          apply(more);
        } else if (name === "suppressContractions") suppressed.push(new RegExp(words.join(""), "u")), options.push(rule.option);
        else if (!["normalization", "optimize"].includes(name)) options.push(rule.option);
        continue;
      }
      if (rule.reset !== undefined) {
        if (rule.isPlace) {
          const places = {
            // ICU has it as the place before all characters of Han.
            "last regular": () => [HAN, 0x20, 2],
            "last variable": () => [lastVariable, 0x20, 2],
            "last primary ignorable": () => [0, Math.max(...[...root.values()].flat().filter(([p]) => !p).map(([, s]) => s)), 2],
            "first secondary ignorable": () => [0, 0, 0],
            "last secondary ignorable": () => [0, 0, 0],
            "last tertiary ignorable": () => [0, 0, 0],
            "first primary ignorable": () => [0, Math.min(...[...root.values()].flat().filter(([p, s]) => !p && s).map(([, s]) => s)), 2],
          };
          if (!places[rule.reset]) throw new Error(`no place: ${rule.reset}`);
          now = [weights.element(places[rule.reset]())];
        } else now = elements(rule.reset);
        if (rule.before) {
          // The one before the last element that has a weight of the strength.
          while (now.length > 1 && strengthOf(now.at(-1)) > rule.before) now.pop();
          const last = now.at(-1);
          const node = last[rule.before - 1];
          let index = node.list.indexOf(node) - 1, list = node.list;
          if (index < 0) {
            if (rule.before === 1) list = weights.primary(rootPrimaries.findLast(p => p < node.of));
            else {
              // A weight of the root, or one below all of them.
              const all = rule.before === 2 ? [...new Set([...root.values()].flat().map(([, s]) => s))] : [2, 3, 4];
              const least = Math.max(1, ...all.filter(of => of < node.of && of));
              const above = last[rule.before - 2];
              list = above.under(rule.before === 2 && node.of === 0x20 ? 0x1f : rule.before === 3 && node.of === 2 ? 1 : least);
            }
            index = list.length - 1;
          }
          const before = [...last];
          before[rule.before - 1] = list[index];
          for (let level = rule.before; level < 3; level++) before[level] = before[level - 1].under(LEVEL.COMMON[level])[0];
          now = [...now.slice(0, -1), before];
        }
        continue;
      }
      let { strength, of, prefix = "", more = "" } = rule;
      if (strength === 4) strength = 0;
      if (strength) {
        while (now.length > 1 && strengthOf(now.at(-1)) > strength) now = now.slice(0, -1);
        const last = [...now.at(-1)], node = last[strength - 1];
        const next = new Node(node.of, node.list);
        node.list.splice(node.list.indexOf(node) + 1, 0, next);
        last[strength - 1] = next;
        for (let level = strength; level < 3; level++) last[level] = last[level - 1].under(LEVEL.COMMON[level])[0];
        now = [...now.slice(0, -1), last];
      }
      const all = more ? [...now, ...elements(more)] : now;
      const text = nfd(of);
      if (prefix) own.set(nfd(prefix) + text, [...elements(prefix), ...all]);
      else own.set(text, all);
    }
  };
  apply(rules);
  return { own, options, suppressed };
};


/** The part of the root that a primary belongs to: a script, or what comes before all letters. */
const segments = [];
{
  const scripts = "Latn Grek Copt Cyrl Glag Perm Geor Armn Hebr Phnx Samr Arab Syrc Mand Thaa Nkoo Tfng Ethi Deva Beng Guru Gujr Orya Taml Telu Knda Mlym Sinh Mtei Thai Laoo Tibt Mymr Khmr Mong Cher Hang Bopo Yiii Kana Hira".split(" ");
  const tests = scripts.map(script => [script === "Hira" ? "Kana" : script, new RegExp(`\\p{Script=${script}}`, "u")]);
  const of = new Map();
  for (const [text, [[p]]] of root) if (!of.has(p) && [...text].length === 1) of.set(p, text);
  const first = root.get("a")[0][0], digit = root.get("0")[0][0];
  for (const p of [...rootPrimaries, HAN]) {
    const text = of.get(p) ?? "";
    let script = p === HAN ? "Hani" : p < digit ? "before" : p < first ? "digit" : tests.find(([, test]) => test.test(text))?.[0] ?? "";
    // Signs that several scripts share stand among those of one.
    if (!script && /[\p{Script=Common}\p{Script=Inherited}]/u.test(text) || !text && p !== HAN) script = segments.at(-1).script;
    if (segments.at(-1)?.script !== script) segments.push({ script, from: p });
  }
  // What no version of Unicode has yet stands behind all and stays there.
  segments.push({ script: "none", from: 0xfbc0 });
  for (const [i, segment] of segments.entries()) segment.to = i + 1 < segments.length ? segments[i + 1].from - 1 : 0xffff;
}
/** The segments as `[reorder …]` puts them. */
const reordered = scripts => {
  const place = script => segments.filter(segment => segment.script === script);
  const listed = scripts.flatMap(script => (script === "others" ? [undefined] : place(script)));
  if (!listed.includes(undefined)) listed.push(undefined);
  const own = new Set(listed);
  const others = segments.filter(segment => !own.has(segment) && !["before", "none"].includes(segment.script) && (segment.script !== "digit" || scripts.includes("digit")));
  const before = segments.filter(segment => segment.script === "before" || segment.script === "digit" && !scripts.includes("digit"));
  return [...before, ...listed.flatMap(segment => segment ?? others), segments.at(-1)];
};

const UPPER = new Set([8, 9, 0xa, 0xb, 0xc, 0xe, 0x11, 0x12, 0x1d]);
const bytes = [];
let length = 0;
const push = part => {
  const at = length;
  bytes.push(part), length += part.length;
  const rest = (4 - (length % 4)) % 4;
  if (rest) bytes.push(Buffer.alloc(rest)), length += rest;
  return at;
};
const u32 = all => Buffer.from(Uint32Array.from(all).buffer);

// Of each table: the characters in order, each with bit 31 where its value is a primary weight alone and with the common others, their
// values, then the texts of several characters with theirs. Another value is the place of its first element and how many there are.
const table = map => {
  const elements = [], singles = [], several = [];
  const value = all => {
    const at = elements.length / 3;
    if (all.length > 31) throw new Error("a text of more elements than 31");
    for (const [p, sub, s, t, upper] of all) elements.push((p << 16 | sub) >>> 0, s, (t << 2 | upper) >>> 0);
    return (all.length << 27 | at) >>> 0;
  };
  for (const [text, all] of map) {
    const isPlain = all.length === 1 && all[0][2] === 0x20 << 16 && all[0][3] === 2 << 16 && all[0][4] === 0;
    const code = text.codePointAt(0);
    if ([...text].length > 1) several.push([text, value(all)]);
    else singles.push(isPlain ? [code, (code | 0x80000000) >>> 0, (all[0][0] << 16 | all[0][1]) >>> 0] : [code, code, value(all)]);
  }
  singles.sort((a, b) => a[0] - b[0]);
  const codes = text => [...text].map(c => c.codePointAt(0));
  several.sort(([a], [b]) => {
    const [x, y] = [codes(a), codes(b)];
    for (let i = 0; i < Math.min(x.length, y.length); i++) if (x[i] !== y[i]) return x[i] - y[i];
    return x.length - y.length;
  });
  const texts = several.map(([text]) => codes(text));
  const starts = [];
  for (const text of texts) starts.push((starts.at(-1) ?? 0) + text.length);
  return [singles.length, several.length, push(u32(singles.map(of => of[1]))), push(u32(singles.map(of => of[2]))), push(u32([0, ...starts])), push(u32(texts.flat())), push(u32(several.map(of => of[1]))), push(u32(elements))];
};

const own = [];
{
  const map = new Map();
  for (const [text, all] of root) map.set(text, all.map(([p, s, t]) => [p, 0, s << 16, t << 16, UPPER.has(t) ? 2 : 0]));
  own.push(["", "", table(map), "", []]);
}
const wanted = new Set(["standard", "search", "compat", "emoji", "eor", "phonebook", "pinyin", "searchjl", "stroke", "traditional", "zhuyin"]);
const SHORT = Object.fromEntries(Object.entries(LONG).map(([short, long]) => [long, short]));
for (const file of readdirSync(join(directory, "collation")).sort()) {
  const tag = file.slice(0, -4).replace("root", "").replaceAll("_", "-");
  rulesOf(tag, "standard");
  const text = files.get(tag.replaceAll("-", "_") || "root");
  for (const [, attributes] of text.matchAll(/<collation\s([^>]*)>/g)) {
    const type = attributes.match(/type=["']([^"']+)/)[1];
    if (/alt=/.test(attributes) || !wanted.has(type)) continue;
    const rules = rulesOf(tag, type);
    if (rules === undefined) throw new Error(`${tag} ${type} has no rules`);
    const { own: map, options, suppressed } = tailored(rules);
    if (!map.size && !options.length) continue;
    const number = ([p, s, t]) => {
      const sub = [p, s, t].map(node => node.list.indexOf(node));
      const more = p.of === HAN ? sub[0] >> 16 : 0;
      sub[0] -= more << 16;
      if (sub.some(sub => sub > 0xffff)) throw new Error(`${tag} ${type}: too many between two weights`);
      // UTS #10 §3.3 Well-Formedness: what is only a tertiary weight has a greater one than all others have.
      const third = t.of || !sub[2] ? t.of : 0x3f;
      return [p.of + more, sub[0], s.of << 16 | sub[1], third << 16 | sub[2]];
    };
    const cased = (text, all) => {
      // Each character is as large as the root has it, and those that stand for more elements together are of both.
      const cases = [...text].map(c => root.get(c)?.[0]).filter(of => !of || of[0]).map(of => (of && UPPER.has(of[2]) ? 2 : 0));
      const whole = cases.every(of => of === cases[0]) ? cases[0] ?? 0 : 1;
      return all.map((of, i) => [...number(of), all.length === cases.length ? cases[i] : whole]);
    };
    const made = new Map([...map].map(([text, all]) => [text, cased(text, all)]));
    const flags = [], order = [];
    for (const option of options) {
      const [name, ...words] = option.split(" ");
      if (name === "reorder") order.splice(0, order.length, ...reordered(words).flatMap(({ from, to }) => [from, to]));
      else if (name === "caseFirst") flags.splice(0, flags.length, ...flags.filter(flag => flag !== "U"), ...(words[0] === "upper" ? ["U"] : []));
      else if (option === "alternate shifted") flags.push("S");
      else if (option === "backwards 2") flags.push("B");
      else if (option === "caseLevel on") flags.push("L");
      else if (option !== "strength 3" && name !== "suppressContractions") throw new Error(`an option that is not known: ${option}`);
    }
    // What the root has of several characters goes where a language wants it as single ones.
    const lost = [...root.keys()].filter(text => [...text].length > 1 && suppressed.some(set => set.test(text)) && !made.has(text)).map(text => text.codePointAt(0));
    own.push([tag, SHORT[type] ?? type, table(made), flags.join(""), order, [...new Set(lost)]]);
  }
}
const names = own.map(([tag, type]) => `${tag}/${type}`);
const rows = own.map(([, , table, flags, order, lost = []]) => [...table, push(Buffer.from(flags)), flags.length, push(u32(order)), order.length, push(u32(lost)), lost.length]);
const list = Buffer.from([`CLDR collation, SHA-256 ${hash.digest("hex")}, last variable ${lastVariable}`, ...names].join("\n"));
const at = push(list), rowsAt = push(u32(rows.flat()));
const head = u32([rows.length, rowsAt, at, list.length, lastVariable, root.get("0")[0][0]]);
writeFileSync(fileURLToPath(new URL("src/collation.bin", import.meta.url)), Buffer.concat([head, ...bytes]));
console.log(`${rows.length} orders, ${head.length + length} bytes`);
