(function () {
  function P(x, y) { this.x = x; this.y = y; }
  var p = null, s = 0;
  for (var i = 0; i < 6000000; i++) { p = new P(i, s); s = (p.x + p.y) | 0; }
  print(s);
})();
