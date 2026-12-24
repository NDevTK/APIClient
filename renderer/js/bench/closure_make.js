(function () {
  function mk(n) { return function (m) { return (n + m) | 0; }; }
  var s = 0;
  for (var i = 0; i < 6000000; i++) s = mk(i)(s);
  print(s);
})();
