(function () {
  function P(x) { this.x = x; }
  P.prototype.get = function () { return this.x; };
  var p = new P(3), s = 0;
  for (var i = 0; i < 20000000; i++) s = (s + p.get()) | 0;
  print(s);
})();
