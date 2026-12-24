(function () {
  var o = { a: 1, b: 2, c: 3, d: 4 }, s = 0;
  for (var i = 0; i < 20000000; i++) s = (s + o.a + o.c) | 0;
  print(s);
})();
