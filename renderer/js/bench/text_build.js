(function () {
  var n = 0;
  for (var r = 0; r < 20; r++) {
    var s = '';
    for (var i = 0; i < 100000; i++) s += 'ab' + (i & 7);
    n += s.length;
  }
  print(n);
})();
