(function () {
  function add(a, b) { return (a + b) | 0; }
  var s = 0;
  for (var i = 0; i < 20000000; i++) s = add(s, i);
  print(s);
})();
