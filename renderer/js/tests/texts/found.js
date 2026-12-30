// What finds one text in another beside a loop that does the same, at lengths around the window that is read at once.
let seed = 7;
const random = n => (seed = (seed * 1103515245 + 12345) % 2147483648) % n;
const has = (s, what, at) => {
  for (let i = 0; i < what.length; i++) if (s.charCodeAt(at + i) !== what.charCodeAt(i)) return false;
  return at >= 0 && at + what.length <= s.length;
};
const forms = [s => s, s => Object.keys({ [s]: 1 })[0], s => ("(" + s + ")").slice(1, -1)];
let checked = 0;
for (; checked < 1200; checked++) {
  const n = [0, 1, 5, 15, 16, 17, 40, 127, 128, 129, 145, 511, 512, 513, 514, 1024, 1030, 1500][random(18)];
  let s = "";
  for (let i = 0; i < n; i++) s += random(300) ? "a" : "b";
  // Half of the texts have a unit that is no byte.
  if (n > 0 && random(2)) { const at = random(n); s = s.slice(0, at) + "\u0162" + s.slice(at + 1); }
  s = forms[random(3)](s);
  const what = ["", "a", "b", "ab", "ba", "aab", "\u0162", "a\u0162", "\u0162aa", "a".repeat(30) + "b", "b" + "a".repeat(140), "b" + "a".repeat(520)][random(12)];
  const at = [undefined, -1, 0, 3, n - 1, n, n + 5, random(n + 1), NaN][random(9)];
  const from = Math.min(Math.max(at || 0, 0), n);
  const end = at === undefined ? n : from, back = at === undefined || at !== at ? n : from;
  let first = -1, last = -1;
  for (let i = from; i + what.length <= n && first < 0; i++) if (has(s, what, i)) first = i;
  for (let i = back; i >= 0 && last < 0; i--) if (has(s, what, i)) last = i;
  const got = [s.indexOf(what, at), s.lastIndexOf(what, at), s.includes(what, at), s.startsWith(what, at), s.endsWith(what, at)].join();
  const expected = [first, last, first >= 0, has(s, what, from), has(s, what, end - what.length)].join();
  if (got !== expected) print(n, what.length, at, got, expected);
}
print(checked);
