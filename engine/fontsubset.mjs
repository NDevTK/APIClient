/* THE INSTALLED FACES' TABLES, TURNED INTO BYTES THE ENGINE SHIPS.
 *
 * css-fonts-4 §5 "Font Matching Algorithm" leaves "the set of installed fonts available to the Font Matching
 * Algorithm" to the user agent. This one's set is the faces in FACES below, shipped in the binary, and
 * nothing else; which family and generic each answers is core/fonts/font_matching.c's table, and
 * core/css/font_metrics.h states why the bytes may not come from the host filesystem, the host realm's own text
 * measurement, or the network.
 *
 * This script produces one core/fonts/<face>.ttf per face — an sfnt carrying exactly the tables
 * REQUIRED and OPTIONAL name, as a binary file that core/fonts/installed_font_data.c embeds with `.incbin`. It
 * prints the kept and dropped tables and the face's facts on every run. It is a
 * GENERATOR AND NOT A ONE-OFF: it takes the upstream release file, refuses to run on any other bytes (the
 * SHA-256 below is checked, not recorded afterwards), and emits a file whose every byte is a function of that
 * input. Re-running it on the same input reproduces the output byte for byte.
 *
 *   node engine/fontsubset.mjs <face> <path-to-ttf>      (face: one of FACES' keys below)
 *
 * HOW TO OBTAIN THE INPUTS — the exact commands, so that "reproducible" is a thing a reader can do rather than a
 * claim they have to take. Each archive's SHA-256 is stated, and each face's own SHA-256 is checked by this script:
 *
 *   curl -sSLo dejavu-fonts-ttf-2.37.zip \
 *     https://sourceforge.net/projects/dejavu/files/dejavu/2.37/dejavu-fonts-ttf-2.37.zip/download
 *   # sha256 7576310b219e04159d35ff61dd4a4ec4cdba4f35c00e002a136f00e96a908b0a
 *   unzip -j dejavu-fonts-ttf-2.37.zip dejavu-fonts-ttf-2.37/ttf/DejaVuSans.ttf \
 *     dejavu-fonts-ttf-2.37/ttf/DejaVuSans-Bold.ttf
 *
 *   curl -sSLo fonts-liberation_2.1.5-3_all.deb \
 *     http://archive.ubuntu.com/ubuntu/pool/main/f/fonts-liberation/fonts-liberation_2.1.5-3_all.deb
 *   # sha256 065c2ab1abc9108b17d401016dc594b79750904390f095845c93bb06e1153acc
 *   dpkg-deb -x fonts-liberation_2.1.5-3_all.deb fonts-liberation
 *   # fonts-liberation/usr/share/fonts/truetype/liberation/Liberation{Serif,Sans}-{Regular,Bold,Italic,BoldItalic}.ttf
 *   # fonts-liberation/usr/share/doc/fonts-liberation/copyright is core/fonts/LICENSE.liberation, verbatim
 *
 *   curl -sSLo fonts-dejavu-mono_2.37-8_all.deb \
 *     http://archive.ubuntu.com/ubuntu/pool/main/f/fonts-dejavu/fonts-dejavu-mono_2.37-8_all.deb
 *   # sha256 8a599d6553307db7ecb795d2f0e5a301e03234afc75c7358b0ba43466454c89a
 *   dpkg-deb -x fonts-dejavu-mono_2.37-8_all.deb fonts-dejavu-mono
 *   # fonts-dejavu-mono/usr/share/fonts/truetype/dejavu/DejaVuSansMono{,-Bold,-Oblique,-BoldOblique}.ttf
 *
 * The three family faces come from Ubuntu 24.04's packages rather than the upstream archives because those are
 * the bytes the reference browser on this project's hosts renders the generic families with, so a comparison
 * against it is face for face. DejaVu Sans Mono's licence is DejaVu Sans's, so core/fonts/LICENSE.dejavu
 * covers both.
 *
 * WHICH FALLBACK FACE, AND WHY THIS ONE. DejaVu Sans 2.37. Three properties decided it and each is checkable:
 *   LICENCE. The Bitstream Vera Fonts Copyright (the release's own LICENSE file, shipped verbatim beside the
 *     generated data as core/fonts/LICENSE.dejavu) grants "the rights to use, copy, merge, publish, distribute,
 *     and/or sell copies of the Font Software" on two conditions this fork meets: the notice travels with the
 *     bytes, and a MODIFIED font must be "renamed to names not containing either the words 'Bitstream' or the
 *     word 'Vera'". The subset below drops the 'name' table outright, so it carries no font name at all; the
 *     only name attached to it is in prose, and "DejaVu Sans" contains neither reserved word.
 *   REPERTOIRE. 6253 glyphs — Latin, Greek, Cyrillic, Hebrew, Armenian, Georgian, IPA, punctuation, arrows and
 *     mathematical operators. Every codepoint a face does NOT cover is answered by .notdef (css-fonts-4 §5.2's
 *     "the missing character glyph from a default font"), and a .notdef answer is a real measurement of the
 *     wrong glyph. Breadth is therefore not a nicety: it is how many of a page's characters get measured as
 *     themselves. The other free faces to hand cover far less (Liberation Sans, 2620 glyphs), which is why it is
 *     the per-character fallback behind them rather than a family of its own.
 *   IT IS NOT MONOSPACED, because it is the face a codepoint no family covers falls to, and a monospaced
 *     fallback would give every such character one advance whatever its shape.
 * OpenType 'hmtx' — Horizontal Metrics Table's repeat rule ("the advance width value of the last record
 * applies to all remaining glyph IDs") is reached from a page through DejaVu Sans Mono, whose short-form table
 * gives most mapped glyphs the last record's advance; each generated file states its own face's case.
 *
 * WHAT IS DROPPED AND WHY DROPPING IT IS SOUND. The engine asks a face for `unitsPerEm`, a scalar value's glyph,
 * its advance and its SHAPE, which OpenType answers from 'head', 'cmap', 'hhea'+'hmtx'+'maxp' and 'glyf'+'loca',
 * and it shapes a run with HarfBuzz (engine/harfbuzz.mjs), whose OpenType shaper reads 'GDEF', 'GSUB'
 * and 'GPOS', and 'kern' for a face whose 'GPOS' has no kerning: those, plus 'vhea'/'vmtx' where a face has them
 * (none does, so a vertical advance is a NAMED unbuilt capability in open_type_metrics.c).
 *
 * A TABLE IS KEPT WHEN THE ENGINE ASKS A QUESTION ONLY THAT TABLE ANSWERS, and the list grows when the engine
 * learns to ask, never when a table looks useful.
 *
 * SO WHAT STILL GOES IS 'CFF '/'MATH'/'cvt '/'fpgm'/'prep'/'gasp' — the first because outlines that are not
 * TrueType are a form the sfntVersion pin above refuses outright, and the rest because they are HINTING:
 * instructions that grid-fit a rasterized result at a particular size, which this engine does not do (HarfBuzz's
 * draw API, core/fonts/glyph_outline.h, reads outlines unhinted). And 'name'/'FFTM' (identification). 'post'
 * is kept for the underline position (css-text-decor-3 §2), and 'OS/2' for usWeightClass, the weight
 * core/fonts/font_matching.c selects a family's face by, and fsSelection's ITALIC bit, which it selects the slanted faces
 * by, and USE_TYPO_METRICS, which core/css/font_metrics.c reads to choose a face's vertical metrics as Chrome's scaler does.
 *
 * WHAT THIS EDIT COSTS IS NOT STATED HERE, IT IS DERIVED. A size written into a comment is a number nobody
 * can re-run; the generator PRINTS the kept tables and their lengths on every run and the generated file's own
 * header carries them, so the cost of this decision is read off the artifact rather than taken on trust.
 * WHAT IT MAY NOT DO IS SHRINK THE GLYPH SET TO PAY FOR ITSELF. Every kept table here is copied BYTE FOR BYTE,
 * which is the whole justification for calling the result the same face; dropping glyphs would mean
 * renumbering glyph IDs and REWRITING 'cmap', 'hmtx', 'loca' and 'glyf', at which point the output is this
 * script's encoding of a face rather than the face, and every measurement the engine takes off it is this
 * script's arithmetic. If the size is unaffordable the answer is a different FACE or a different delivery,
 * never a mutilated one.
 * The only bytes this script AUTHORS are the table directory (whose offsets necessarily change) and
 * 'head'.checksumAdjustment (a whole-file checksum, which a subset invalidates), both named at their write site.
 */
import { readFileSync, writeFileSync, mkdirSync } from "node:fs";
import { createHash } from "node:crypto";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const HERE = dirname(fileURLToPath(import.meta.url));

/* THE INPUTS, PINNED BY CONTENT. A generator that accepts whatever file it is pointed at produces output nobody
   can re-derive, which is the same defect as a measurement quoted without its revision. Each face names its
   output file; core/fonts/installed_font_data.c states each face's licence beside the bytes it embeds. */
const LIBERATION_DEB = "http://archive.ubuntu.com/ubuntu/pool/main/f/fonts-liberation/fonts-liberation_2.1.5-3_all.deb";
const DEJAVU_MONO_DEB = "http://archive.ubuntu.com/ubuntu/pool/main/f/fonts-dejavu/fonts-dejavu-mono_2.37-8_all.deb";
const FACES = {
  "dejavu-sans": {
    name: "DejaVu Sans 2.37 (dejavu-fonts-ttf-2.37/ttf/DejaVuSans.ttf)",
    url: "https://sourceforge.net/projects/dejavu/files/dejavu/2.37/dejavu-fonts-ttf-2.37.zip/download",
    sha256: "7da195a74c55bef988d0d48f9508bd5d849425c1770dba5d7bfc6ce9ed848954",
    out: "dejavu_sans.ttf",
  },
  "dejavu-sans-bold": {
    name: "DejaVu Sans Bold 2.37 (dejavu-fonts-ttf-2.37/ttf/DejaVuSans-Bold.ttf)",
    url: "https://sourceforge.net/projects/dejavu/files/dejavu/2.37/dejavu-fonts-ttf-2.37.zip/download",
    sha256: "e6476c1b80502924294eed40894c5b18e06c181444ca953e5334262df9c27724",
    out: "dejavu_sans_bold.ttf",
  },
  "dejavu-sans-mono": {
    name: "DejaVu Sans Mono 2.37 (Ubuntu fonts-dejavu-mono 2.37-8, DejaVuSansMono.ttf)",
    url: DEJAVU_MONO_DEB,
    sha256: "c805f9436dbc268644c1d9584f01a601a653e028e08fd74b9b949f6cf8304d88",
    out: "dejavu_sans_mono.ttf",
  },
  "dejavu-sans-mono-bold": {
    name: "DejaVu Sans Mono Bold 2.37 (Ubuntu fonts-dejavu-mono 2.37-8, DejaVuSansMono-Bold.ttf)",
    url: DEJAVU_MONO_DEB,
    sha256: "3a3c502eeff669a231549e80df9f7c49de109bafe303170409e905d0b31a38fe",
    out: "dejavu_sans_mono_bold.ttf",
  },
  "dejavu-sans-mono-oblique": {
    name: "DejaVu Sans Mono Oblique 2.37 (Ubuntu fonts-dejavu-mono 2.37-8, DejaVuSansMono-Oblique.ttf)",
    url: DEJAVU_MONO_DEB,
    sha256: "3d7955616e69721f7edb8e1b7a580f8fbd7d737111c6b54266ddc1d9ef13202f",
    out: "dejavu_sans_mono_oblique.ttf",
  },
  "dejavu-sans-mono-bold-oblique": {
    name: "DejaVu Sans Mono Bold Oblique 2.37 (Ubuntu fonts-dejavu-mono 2.37-8, DejaVuSansMono-BoldOblique.ttf)",
    url: DEJAVU_MONO_DEB,
    sha256: "a5251173370e30760e6919711dcd33e149d216ca4814eb74332bda03fcc7e834",
    out: "dejavu_sans_mono_bold_oblique.ttf",
  },
  "liberation-serif-italic": {
    name: "Liberation Serif Italic 2.1.5 (Ubuntu fonts-liberation 1:2.1.5-3, LiberationSerif-Italic.ttf)",
    url: LIBERATION_DEB,
    sha256: "eaeaf7f2b12544ecde64290c1fa7ec403ff70fd58b313637b265400b20249242",
    out: "liberation_serif_italic.ttf",
  },
  "liberation-serif-bold-italic": {
    name: "Liberation Serif Bold Italic 2.1.5 (Ubuntu fonts-liberation 1:2.1.5-3, LiberationSerif-BoldItalic.ttf)",
    url: LIBERATION_DEB,
    sha256: "379010e87421a883f7bbfa7936d23dfe0257a54ce850819b74556e9f2c615a8a",
    out: "liberation_serif_bold_italic.ttf",
  },
  "liberation-sans-italic": {
    name: "Liberation Sans Italic 2.1.5 (Ubuntu fonts-liberation 1:2.1.5-3, LiberationSans-Italic.ttf)",
    url: LIBERATION_DEB,
    sha256: "830c5fa600505fb4c1a271b4271c53c44bae43f492b2a240d0e98a3a7a380121",
    out: "liberation_sans_italic.ttf",
  },
  "liberation-sans-bold-italic": {
    name: "Liberation Sans Bold Italic 2.1.5 (Ubuntu fonts-liberation 1:2.1.5-3, LiberationSans-BoldItalic.ttf)",
    url: LIBERATION_DEB,
    sha256: "c80fa7f2ffa0e01d4d8dcd6a6d1e43eda665222d1b4db597dde1174c456006cf",
    out: "liberation_sans_bold_italic.ttf",
  },
  "liberation-serif": {
    name: "Liberation Serif 2.1.5 (Ubuntu fonts-liberation 1:2.1.5-3, LiberationSerif-Regular.ttf)",
    url: LIBERATION_DEB,
    sha256: "705903ae1382f0150f115d6f10a30f5b2f3d6ade649c474afe6366c39174fb65",
    out: "liberation_serif.ttf",
  },
  "liberation-serif-bold": {
    name: "Liberation Serif Bold 2.1.5 (Ubuntu fonts-liberation 1:2.1.5-3, LiberationSerif-Bold.ttf)",
    url: LIBERATION_DEB,
    sha256: "9e66c25e20868756bf12eb24a520a4552727c9cd108f577f7ae33e3c0110e39c",
    out: "liberation_serif_bold.ttf",
  },
  "liberation-sans": {
    name: "Liberation Sans 2.1.5 (Ubuntu fonts-liberation 1:2.1.5-3, LiberationSans-Regular.ttf)",
    url: LIBERATION_DEB,
    sha256: "4659bc0c58c5028dd488ec928d41d9265db43d9b669fc14ca8b0832daca7b144",
    out: "liberation_sans.ttf",
  },
  "liberation-sans-bold": {
    name: "Liberation Sans Bold 2.1.5 (Ubuntu fonts-liberation 1:2.1.5-3, LiberationSans-Bold.ttf)",
    url: LIBERATION_DEB,
    sha256: "3973aa5054fb467dd5627245d3dc82e37bf16fe075756156a570455871351582",
    out: "liberation_sans_bold.ttf",
  },
};

/* The tables the engine reads. 'GDEF', 'GSUB', 'GPOS' and 'kern' are kept when present: HarfBuzz shapes a face
   without them with its characters' own glyphs and advances, as it does in Chrome. 'vhea'/'vmtx' are kept when
   present and are not required: OpenType makes them
   optional, and css-writing-modes-4 §5.1.1 "Vertical Typesetting and Font Features" says the UA "must
   synthesize vertical font metrics for fonts that lack them" while defining no heuristic for doing so — so
   their absence is a capability to build, stated at the lookup, not a hole to paper over here.
   'glyf' AND 'loca' ARE REQUIRED AND NOT OPTIONAL, which is a statement about this generator's input rather
   than about faces in general: the sfntVersion pin above accepts only the TrueType-outline form, and a face
   of that form with no outline table is not a face with outlines somewhere else, it is a broken one. A face
   with CFF outlines is not subset: core/fonts/installed_font_data.c embeds it unmodified. */
const REQUIRED = ["OS/2", "cmap", "glyf", "head", "hhea", "hmtx", "loca", "maxp", "post"];
const OPTIONAL = ["GDEF", "GPOS", "GSUB", "kern", "vhea", "vmtx"];

const FACE = FACES[process.argv[2]];
const input = process.argv[3];
if (!FACE || !input) {
  console.error(`usage: node engine/fontsubset.mjs <${Object.keys(FACES).join("|")}> <path-to-ttf>`);
  console.error("       see this file's header for the exact commands that obtain each input");
  process.exit(1);
}
const OUT = join(HERE, "host", "browser", "core", "fonts", FACE.out);
const SOURCE_NAME = FACE.name, SOURCE_URL = FACE.url, SOURCE_SHA256 = FACE.sha256;
const src = readFileSync(input);
const got = createHash("sha256").update(src).digest("hex");
if (got !== SOURCE_SHA256) {
  console.error(`[fontsubset] ${input} is not ${SOURCE_NAME}`);
  console.error(`[fontsubset]   expected sha256 ${SOURCE_SHA256}`);
  console.error(`[fontsubset]   got             ${got}`);
  console.error(`[fontsubset]   obtain it from ${SOURCE_URL} — see this file's header.`);
  process.exit(1);
}

const u16 = (b, o) => b.readUInt16BE(o);
const u32 = (b, o) => b.readUInt32BE(o);

/* OpenType "The OpenType Font File" §Organization of an OpenType Font — Table Directory: `sfntVersion`,
   `numTables`, `searchRange`, `entrySelector`, `rangeShift`, then one TableRecord{`tableTag`, `checksum`,
   `offset`, `length`} per table. */
const sfntVersion = u32(src, 0);
if (sfntVersion !== 0x00010000) {
  console.error(`[fontsubset] sfntVersion ${sfntVersion.toString(16)} — this generator reads the TrueType-outline`);
  console.error("[fontsubset]   form (0x00010000) it pins above; an 'OTTO' input would need its own pin.");
  process.exit(1);
}
const numTables = u16(src, 4);
const dir = new Map();
for (let i = 0; i < numTables; i++) {
  const o = 12 + 16 * i;
  dir.set(src.subarray(o, o + 4).toString("latin1"), { offset: u32(src, o + 8), length: u32(src, o + 12) });
}

const keep = REQUIRED.concat(OPTIONAL.filter((t) => dir.has(t)));
for (const t of REQUIRED) {
  if (!dir.has(t)) {
    console.error(`[fontsubset] the input has no '${t}' table — it is not a face this engine can measure`);
    process.exit(1);
  }
}
/* "The records in the array must be sorted in ascending order by tag" — OpenType, §Organization of an OpenType
   Font. Sorting by the TAG BYTES (not by a locale collation) is what that sentence means, and the parser
   asserts the same order on the way back in, so the two statements are one. */
keep.sort();

/* THE LAYOUT. Table data is 4-byte aligned and zero padded, which is the assumption OpenType's own checksum
   routine states ("this function assumes that the length of any table is a multiple of four bytes, or that
   tables are padded with zero to four-byte aligned offsets"); the RECORDED length is the true length, "actual
   table lengths recorded in the table directory should not include padding". */
const pad4 = (n) => (n + 3) & ~3;
const headerLen = 12 + 16 * keep.length;
let cursor = headerLen;
const placed = [];
for (const tag of keep) {
  const { offset, length } = dir.get(tag);
  if (offset + length > src.length) {
    console.error(`[fontsubset] the input's '${tag}' record runs past the end of the file`);
    process.exit(1);
  }
  placed.push({ tag, at: cursor, length, bytes: src.subarray(offset, offset + length) });
  cursor += pad4(length);
}
const out = Buffer.alloc(cursor, 0);

/* searchRange / entrySelector / rangeShift are DERIVED, never copied — the spec's own recommendation, and it
   gives the reason: "incorrect values could potentially be used as an attack vector against some
   implementations. Since these values can be derived from the numTables field when the file is parsed, it is
   strongly recommended that parsing implementations not rely on [them] ... but derive them independently".
   A generator that derives them and a parser that derives them are the same statement made twice. */
const entrySelector = Math.floor(Math.log2(keep.length));
const searchRange = 2 ** entrySelector * 16;
out.writeUInt32BE(sfntVersion, 0);
out.writeUInt16BE(keep.length, 4);
out.writeUInt16BE(searchRange, 6);
out.writeUInt16BE(entrySelector, 8);
out.writeUInt16BE(keep.length * 16 - searchRange, 10);

/* OpenType §Organization of an OpenType Font — "Calculating Checksums": sum the table's bytes as big-endian
   uint32, modulo 2^32, over a length padded to a multiple of four. */
function checksum(buf, at, len) {
  let sum = 0;
  for (let i = 0; i < pad4(len); i += 4) sum = (sum + buf.readUInt32BE(at + i)) >>> 0;
  return sum;
}
for (const p of placed) p.bytes.copy(out, p.at);

/* THE ONE FIELD OF A KEPT TABLE THIS SCRIPT AUTHORS, AND THE ORDER OpenType STATES FOR WRITING IT. 'head' —
   Font Header Table's `checksumAdjustment` is defined over the WHOLE file, so the input's value is a statement
   about a file this is a subset of and is false of these bytes. Nothing in this engine reads it — a checksum
   is not a security control, since an attacker supplying a face computes it too — but leaving a field that is
   knowably wrong is how a plausible datum gets born, so it is recomputed, and the shipped blob is then a
   self-consistent sfnt an independent tool can validate.
   §Calculating Checksums gives the sequence and every step of it matters: "Set the checksumAdjustment field to
   0. Calculate the checksum for all tables including the 'head' table and enter the value for each table into
   the corresponding record in the table directory. Calculate the checksum for the entire font. Subtract that
   value from 0xB1B0AFBA. Store the result in the 'head' table checksumAdjustment field." Zeroing FIRST is what
   makes the recorded 'head' checksum the one a verifier recomputes — the same section says a verifier
   "should calculate the checksum for that table assuming that the checksumAdjustment value is zero, rather
   than the actual value in the font". Compute it before the zeroing and every tool reports the shipped face's
   'head' as corrupt. */
const headAt = placed.find((p) => p.tag === "head").at;
out.writeUInt32BE(0, headAt + 8);
placed.forEach((p, i) => {
  const o = 12 + 16 * i;
  out.write(p.tag, o, 4, "latin1");
  out.writeUInt32BE(checksum(out, p.at, p.length), o + 4);
  out.writeUInt32BE(p.at, o + 8);
  out.writeUInt32BE(p.length, o + 12);
});
let whole = 0;
for (let i = 0; i < out.length; i += 4) whole = (whole + out.readUInt32BE(i)) >>> 0;
out.writeUInt32BE((0xb1b0afba - whole) >>> 0, headAt + 8);

/* What the face answers, read back out of the output so a subset that lost a table cannot describe itself as one
   that kept it, and printed with the kept and dropped tables. */
const maxpAt = placed.find((p) => p.tag === "maxp").at;
const hheaAt = placed.find((p) => p.tag === "hhea").at;
const dropped = [...dir.keys()].filter((t) => !keep.includes(t)).sort();

mkdirSync(dirname(OUT), { recursive: true });
writeFileSync(OUT, out);
console.log(`[fontsubset] ${OUT}`);
console.log(`[fontsubset]   ${out.length} bytes, sha256 ${createHash("sha256").update(out).digest("hex")}`);
console.log(`[fontsubset]   tables ${keep.join(" ")}, dropped ${dropped.join(" ")}`);
console.log(`[fontsubset]   unitsPerEm ${u16(out, headAt + 18)} numGlyphs ${u16(out, maxpAt + 4)} ` +
            `numberOfHMetrics ${u16(out, hheaAt + 34)}`);
