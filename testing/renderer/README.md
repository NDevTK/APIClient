# Pages measured in Chrome for the Rust renderer

What no engine of this repository does yet, with what Chrome 159.0.8154.112 answers. Nothing here is built or run by a gate.

Each `<name>.html` is a page and `<name>.tsv` its rows: a key, a tab, and the value the page sends as `v` to `/api/<path>/<key>`.
Width 1280, height 720, DejaVu Sans Mono for the text. `paintedFramePixel(x, y)` is the harness's: the colour, six hexadecimal
digits, of the page's last frame at that point.

| Page | Rows | What it asks |
|---|---|---|
| `displaylock` | 43 | css-contain-2 §4 `content-visibility: hidden` and css-sizing-4 §5.1 `contain-intrinsic-*`: sizes, `innerText`, focus, hit tests, `scrollIntoView`, `checkVisibility()` |
| `displaylockauto` | 28 | `content-visibility: auto` over frames: what skips, the remembered sizes, the events |
| `displaylockpaint` | 8 | what of a skipping box and its contents is painted |
| `backface` | 50 | css-transforms-2 §4.1.2 3D rendering contexts and §10 `backface-visibility`: which plane shows, which is nearest, what the hit test finds |

Chrome's use counters of 2026-12-21, by page loads: `backface-visibility` 27.0%, `transform-style` 17.9%, `content-visibility` 12.1%,
`contain-intrinsic-size` 10.9%.

A version of both in the C engine is on the branch `canvas1-bf2`, which does not land.

## content-visibility

- A box that skips its contents is sized as if it had none, or by its intrinsic size, explicit or remembered. What is in it still
  has boxes once a script asks for one of them: Chrome lays the skipped contents out for that question. A scroll bar they bring then
  stays, and makes the boxes beside it narrower; row `t10` of `displaylock` was made not to depend on it.
- `auto` skips from 1.5 viewports away. That is decided in the rendering step, and shown in the next frame, but in the same one for
  a box met for the first time.
- Focus, a selection and the top layer inside an `auto` box keep it open. `hidden` keeps focus and `scrollIntoView()` out.
- It is a question layout, paint, hit testing, animations, observers, `innerText` and counters all ask, so it is one predicate over
  the ancestors, and the list of `auto` boxes is made where styles change and not by walking the page each frame.
- `getComputedStyle()` of an element in skipped contents starts its transitions and animations in Chrome.
- `oncontentvisibilityautostatechange` is on every global event handler's object in Chrome, and in no specification.

## 3D and back faces

- A plane keeps its 4x4 map until it is composited. Flattening each box into the one around it, as 2D transforms allow, puts the
  faces of a cube in the wrong places and cannot tell which is in front.
- The planes of one 3D rendering context are drawn together, onto what is around the context, the farther first, and where they cut
  through each other the nearer wins pixel by pixel. A box that is a plane and holds planes is painted in parts, before and after them.
- Planes at one depth are in the order they are painted in.
- The hit test asks the same maps and depths as paint. Two computations of them will disagree.
- A static box of `backface-visibility: hidden` outside a context is painted by itself, above what is in flow and below level 0. It
  forms no stacking context, there or in a 3D rendering context: with `position: relative` on `C` in row `p33`'s page, with or
  without a `z-index`, Chrome paints `C` above `G` at all five points (`0000ff`, `C`), and not `G`.
- The opacity of a plane is an 8-bit alpha cut down, where a group's in 2D is rounded: 0.5 is 127 and 0.9 is 229, against 128 and 230.
