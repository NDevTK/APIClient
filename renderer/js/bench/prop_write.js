(function () {
  var o = { a: 1, b: 2, c: 3, d: 4 };
  for (var i = 0; i < 20000000; i++) { o.b = i; o.d = o.b; }
  print(o.d);
})();
