#!/usr/bin/env node
// Checks core/css/css_property_consumer.c's table against the code: a row's consumer names the property, or calls the row's
// reader, in its own sources. A row that claims a consumer the code does not have is a declaration with no effect that no run
// reports. A row that claims to reach no layout is not named where layout reads (core/css/css_property_consumer.h).
//
//   node engine/propconsumergate.mjs [root]
//
// The scan is textual, over sources without their comments and assertions, so a pass says that the consumer reads the value and
// not that what it does with it is right.
import { readFileSync, readdirSync, statSync } from 'node:fs';
import { dirname, join, relative } from 'node:path';
import { fileURLToPath } from 'node:url';

const root = process.argv[2] ?? join(dirname(fileURLToPath(import.meta.url)), '..');
const core = join(root, 'engine/host/browser/core');
const TABLE = 'css/css_property_consumer.c';

// Each consumer's sources, as path prefixes under core/.
const SOURCES = {
  LAYOUT: ['layout/', 'svg/', 'dom/element_view.c'],
  PAINT: ['paint/'],
  HIT_TEST: ['layout/hit_test.c'],
  INPUT: ['input/', 'editing/', 'rendering/', 'dom/element_scrolling.c'],
  FONT: ['fonts/', 'css/css_font_selector.c'],
  ANIMATION: ['animation/css_animations.c', 'animation/css_transitions.c'],
  STYLE: ['css/css_container.c', 'css/container_selector.c'],
};
// The sources whose answers a layout job keeps across a change of ink (core/layout/layout_job.h).
SOURCES.LAID = ['layout/', 'dom/element_view.c'];
const HIT_TEST = 'layout/hit_test.c';   // reads the styles as they are when it is asked, and is kept by nothing
// Named there for another reason than its computed value.
const BACKGROUND = ['attachment', 'clip', 'color', 'image', 'origin', 'position', 'size'].map((s) => `background-${s}`);
const SIDES = ['top', 'right', 'bottom', 'left'];
const APART = new Map([
  // layout_theme.c: whether the author's origin declares one takes a control's theme away. No animated value does.
  ...[...BACKGROUND, ...SIDES.map((s) => `border-${s}-color`)].map((n) => [n, 'layout_theme.c']),
  // used_value.c works a radius out for painting and the hit test.
  ...['top-left', 'top-right', 'bottom-left', 'bottom-right'].map((c) => [`border-${c}-radius`, 'used_value.c']),
  // layout_theme.c: css_property_effect_reach answers for the fields it is read of.
  ['box-shadow', 'layout_theme.c'],
  // table_wrapper.c: which of a table's two boxes a property is of.
  ['opacity', 'table_wrapper.c'],
]);
const UNREAD = new Set(['PLATFORM', 'NONE_YET']);

function* files(dir) {
  for (const e of readdirSync(dir)) {
    const p = join(dir, e);
    if (statSync(p).isDirectory()) yield* files(p);
    else if (p.endsWith('.c') && !p.endsWith('_unittest.c')) yield p;
  }
}

/* The source without its comments and without its assertions and gaps, which name a property they do not apply. */
function code(source) {
  const s = source.replace(/\/\*[\s\S]*?\*\//g, ' ');
  const out = [];
  let from = 0;
  for (const m of s.matchAll(/\b(?:DCHECK|DFAIL|CHECK|CHECK_FAIL)\w*\s*\(/g)) {
    if (m.index < from) continue;
    out.push(s.slice(from, m.index));
    let depth = 0;
    for (from = m.index + m[0].length - 1; from < s.length; from++) {
      const c = s[from];
      if (c === '"' || c === "'") for (from++; s[from] !== c; from++) from += s[from] === '\\' ? 1 : 0;
      else if (c === '(') depth++;
      else if (c === ')' && --depth === 0) break;
    }
    from++;
  }
  return out.concat(s.slice(from)).join(' ');
}

const text = new Map();
for (const f of files(core)) text.set(relative(core, f), code(readFileSync(f, 'utf8')));

function reads(consumer, token, apart) {
  for (const [f, s] of text)
    if (SOURCES[consumer].some((p) => f.startsWith(p)) && !(consumer === 'LAID' && (f === HIT_TEST || f === `layout/${apart}`)) &&
        token.test(s)) return true;
  return false;
}

const escaped = (s) => s.replace(/[-]/g, '\\-');
const tokenOf = (name, reader) =>
  reader ? new RegExp(`\\b${reader}\\s*\\(`)
         : new RegExp(`"${escaped(name)}"|\\bCSS_PROPERTY_${name.toUpperCase().replace(/-/g, '_')}\\b`);

const rows = [...(text.get(TABLE) ?? '').matchAll(/\{ "([a-z-]+)", CSS_CONSUMER_([A-Z_]+), CSS_REACH_([A-Z]+), (?:NULL|"(\w+)"), (?:true|false) \}/g)];
const failures = [];
if (rows.length === 0) failures.push(`${TABLE} has no row this gate can read`);
// The gate's own controls: a property layout reads is found there, and an invented one nowhere.
if (!reads('LAYOUT', tokenOf('width'))) failures.push('the armed control failed: no layout source names `width`');
if (reads('LAYOUT', tokenOf('invented-property'))) failures.push('the negative control failed: `invented-property` was found');
for (let i = 1; i < rows.length; i++)
  if (rows[i - 1][1] >= rows[i][1]) failures.push(`the rows are not in byte order at \`${rows[i][1]}\``);
for (const [, name, consumer, reach, reader] of rows) {
  if (reach !== 'LAYOUT' && reach !== 'PLANE' && reads('LAID', tokenOf(name, reader), APART.get(name)))
    failures.push(`\`${name}\` claims to reach no layout, and a layout source ${reader ? `calls ${reader}()` : 'names it'}`);
  if (UNREAD.has(consumer)) continue;
  if (!SOURCES[consumer]) failures.push(`\`${name}\` names ${consumer}, which this gate has no sources for`);
  else if (!reads(consumer, tokenOf(name, reader)))
    failures.push(`\`${name}\` claims ${consumer}, and no source there ${reader ? `calls ${reader}()` : 'names it'}`);
}
const none = rows.filter((r) => r[2] === 'NONE_YET').map((r) => r[1]);
console.log(`[propconsumergate] ${rows.length} properties, ${none.length} with no effect built: ${none.join(' ')}`);
for (const f of failures) console.log(`[propconsumergate] ${f}`);
console.log(`[propconsumergate] ${failures.length ? 'FAIL' : 'PASS'}`);
process.exit(failures.length ? 1 : 0);
