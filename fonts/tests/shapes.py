#!/usr/bin/env python3
"""Writes shapes.txt: random strings of a few scripts in the product's own fonts, and what HarfBuzz makes of them.

Usage: python3 fonts/tests/shapes.py <directory>
  The directory holds Scripts.txt and PropertyValueAliases.txt of the Unicode version that ../../unicode has. It needs the Python package
  uharfbuzz, which was 0.57.0 with HarfBuzz 15.0.0 for what is there.
"""
import os
import random
import sys
import unicodedata

import uharfbuzz as hb

HERE = os.path.dirname(os.path.abspath(__file__))
FONTS = os.path.join(HERE, '../../host/src/lettering')
RUNS = [
    ('liberation_sans.ttf', 'Latn', 40, ''),
    ('liberation_sans.ttf', 'Hebr', 40, ''),
    ('liberation_sans.ttf', 'Cyrl', 20, 'kern=0'),
    ('dejavu_sans_mono.ttf', 'Arab', 80, ''),
    ('dejavu_sans_mono.ttf', 'Latn', 40, ''),
    ('dejavu_sans_mono.ttf', 'Grek', 20, 'liga=0,zero=1'),
]
FROM_RIGHT = {'Arab', 'Hebr'}
# Spaces, digits, a fraction slash, brackets, joiners and the circle of a mark without a letter.
SHARED = [0x20, 0x31, 0x32, 0x2044, 0x2E, 0x28, 0x29, 0x200D, 0x200C, 0x2013, 0xA0, 0x25CC]


def rows(directory, name):
    for line in open(os.path.join(directory, name), encoding='utf-8'):
        fields = [field.strip() for field in line.split('#')[0].split(';')]
        if len(fields) > 1:
            yield fields


def scripts(directory):
    short = {f[2]: f[1] for f in rows(directory, 'PropertyValueAliases.txt') if f[0] == 'sc'}
    of = {}
    for codes, name in rows(directory, 'Scripts.txt'):
        first, _, last = codes.partition('..')
        for c in range(int(first, 16), int(last or first, 16) + 1):
            of[c] = short[name]
    return of


def main():
    of = scripts(sys.argv[1])
    random.seed(1)
    out = []
    for name, script, count, features in RUNS:
        face = hb.Face(hb.Blob.from_file_path(os.path.join(FONTS, name)))
        font = hb.Font(face)
        # At this size a font unit is a pixel, so that nothing is rounded.
        font.scale = (face.upem * 65536,) * 2
        own = [c for c in sorted(face.unicodes) if of.get(c) == script]
        kind = {c: unicodedata.category(chr(c))[0] for c in own}
        marks = [c for c in own if kind[c] == 'M']
        marks += [c for c in face.unicodes if of.get(c) == 'Zinh' and c < 0x370]
        marks.sort()
        letters = [c for c in own if kind[c] in 'LN']
        for _ in range(count):
            text = []
            for _ in range(random.randint(1, 14)):
                which = random.random()
                text.append(random.choice(marks if which < 0.3 else SHARED if which < 0.45 else letters))
            is_rtl = random.random() < (0.9 if script in FROM_RIGHT else 0.05)
            buffer = hb.Buffer()
            buffer.add_codepoints(text)
            buffer.direction = 'rtl' if is_rtl else 'ltr'
            buffer.script = script
            asked = dict(feature.split('=') for feature in features.split(',') if feature)
            hb.shape(font, buffer, {tag: int(value) for tag, value in asked.items()})
            glyphs = [
                f'{info.codepoint}={info.cluster}@{pos.x_offset // 65536},{pos.y_offset // 65536}+{pos.x_advance // 65536}'
                for info, pos in zip(buffer.glyph_infos, buffer.glyph_positions)
            ]
            codes = ' '.join(f'{c:x}' for c in text)
            out.append('\t'.join([name, script, buffer.direction, features, codes, ' '.join(glyphs)]))
    with open(os.path.join(HERE, 'shapes.txt'), 'w', encoding='utf-8') as file:
        file.write('\n'.join(out) + '\n')


main()
