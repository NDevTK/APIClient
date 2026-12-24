// Media queries, CSS.supports() and CSS.escape().
const html = document.appendChild(document.createElement("html"));
const QUERIES = ["", "all", "SCREEN and (min-width:1PX)", "print", "not all", "not screen", "only screen and (color)",
  "screen and (color) and (width)", "screen and (color) or (width)", "screen or (color)", "(color) or (width)",
  "(color) and (width) or (grid)", "not (color)", "not screen and (color)", "foo", "foo and (color)", "screen, print", "screen,",
  "screen and", "and", "or", "not", "only", "only (color)", "not not screen", "screen and not (color)", "(color) and not (width)",
  "(width>=1px)", "(1px<=width<=  2px)", "( min-width : 100px )", "(foo)", "(foo:bar baz)", "foo(bar)", "screen;print", "(", "(width",
  "{", '"a"', "(min-width:1.50em)", "(min-width:calc(1px + 2px))", "(aspect-ratio:16/900)", "(aspect-ratio: 16)",
  "screen and (min-width: 1px) and (max-width: 2px), not print", "layer", "(foo", "not (foo) and (color)", "((color) and (width))",
  "(min-width: 10.0px)", "all and (color)", "not all and (color)", "only all and (color)", "(-webkit-min-device-pixel-ratio:1.5)",
  "(prefers-color-scheme:DARK)", "(  FOO  : Bar )", "screen and (foo;bar)", "screen /**/ and /**/ (color)", "((foo) or (color))",
  "((foo) and (color) or (width))", "(not (not (color)))", "((((width))))", "(1px < width > 9px)", "(1px = width)", "(width = 3px)",
  "(min-width > 1px)", "(min-width:1)", "(min-width:-1px)", "(min-width:1%)", "(aspect-ratio > 1)", "(resolution:1dppx)",
  "(min-resolution:96dpi)", "(color:8)", "(grid:0)", "(monochrome:0)", 
  "(prefers-reduced-motion)", "(prefers-reduced-motion: reduce)", "(orientation:landscape)", "(orientation > portrait)",
  "(width: 1px 2px)", "(width:)", "(WIDTH:3PX)", "(display-mode: standalone)", "(color-gamut: srgb)", "(color-gamut: p3)",
  "(max-width: 767.98px)", "(min-width: 8em)", "(min-width: 100vw)", "(-webkit-transform-3d)", "(scan)", "(scan: none)", "\\73 creen"];
for (const query of QUERIES) {
  const list = matchMedia(query);
  print(JSON.stringify(query), "|", list.media, "|", list.matches);
}
const list = matchMedia("(width)");
print(Object.prototype.toString.call(list), list instanceof EventTarget, list.onchange, matchMedia("(width)") === list);
const listener = () => {};
print(list.addListener(listener), list.removeListener(listener), list.addListener(null), list.addEventListener("change", listener));
list.onchange = listener; print(list.onchange === listener);
try { matchMedia(); } catch (error) { print(error.name, error.message); }

const PAIRS = [["display", "grid"], ["display", "foo"], ["display", ""], ["display", " grid "], ["display", "grid !important"], ["DISPLAY", "grid"],
  ["color", "inherit"], ["--a", "x"], ["--a", ""], ["width", "var(--a)"], ["foo", "bar"], ["-webkit-transform", "none"], ["position", "-webkit-sticky"],
  ["position", "sticky"], ["backdrop-filter", "blur(1px)"], ["gap", "1px"], ["color", "color(display-p3 1 1 1)"], ["height", "100dvh"]];
print(PAIRS.map(([name, value]) => CSS.supports(name, value)));
const CONDITIONS = ["display: grid", "(display: grid)", "(--a: 0)", "selector(:has(a))", "selector(:foo)", "selector(a, b)", "font-tech(color-COLRv1)",
  "font-format(woff2)", "not (display:foo)", "(display:grid) and (not (display:foo))", "display:grid !important", "(a) or (display:grid)", "foo(a)", "",
  "at-rule(@media)", "(display:grid) or (color:red) and (width:1px)", "((display:grid))", "not (foo(a))", "(display:grid) and foo(a)", "display"];
print(CONDITIONS.map(condition => CSS.supports(condition)));
print(Object.prototype.toString.call(CSS), typeof CSS.supports, CSS.supports.length, CSS.escape.length);
print(["0a-b\0 é\"", "-", "--a", "", "-0", "a.b:c/d", "\x01\x7f", 5, null, "\ud800"].map(text => CSS.escape(text)).join("|") === "\\30 a-b\ufffd\\ é\\\"|\\-|--a||-\\30 |a\\.b\\:c\\/d|\\1 \\7f |\\35 |null|\ud800");
try { CSS.escape(); } catch (error) { print(error.name, error.message); }
try { CSS.supports(); } catch (error) { print(error.name, error.message); }
