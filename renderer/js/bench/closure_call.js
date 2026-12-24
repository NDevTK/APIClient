(function () {
  function counter() { var n = 0; return function () { n = (n + 1) | 0; return n; }; }
  var f = counter(), s = 0;
  for (var i = 0; i < 20000000; i++) s = f();
  print(s);
})();
