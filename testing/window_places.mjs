// Where the parts of the host's window are for a --scripted-window script, in a window of the scale 1: host/src/{toolbar,screen}.rs lay them out.

// The first pixel below the toolbar, where the page and the panel begin, and the width that the panel has by itself.
export const TOP = 80;
const PANEL = 720;
// A cell of the panel's text.
const [ACROSS, DOWN] = [8, 19];

export const click = (x, y) => [`move ${x} ${y}`, 'press', 'release'];
const bar = (x) => click(x, 58);
export const BACK = bar(25), RELOAD = bar(93), ADDRESS = bar(300);
export const type = (text) => [...text].map((c) => `key ${c} Unidentified 0 ${c}`);
export const go = (address) => [...ADDRESS, ...type(address), 'key Enter Enter 13'];

// The panel of a window so wide: its edge, and a click on a cell of it.
export function panel(width) {
  const first = Math.floor((width - PANEL) / ACROSS) + 1;
  return { edge: first * ACROSS - ACROSS / 2, click: (column, line) => click((first + column) * ACROSS + 4, TOP + line * DOWN + 9) };
}
