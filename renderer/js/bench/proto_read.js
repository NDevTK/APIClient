(function () {
  function A() { this.x = 1; }
  A.prototype.k = 7;
  function B() { this.y = 2; }
  B.prototype = new A();
  var o = new B(), s = 0;
  for (var i = 0; i < 20000000; i++) s = (s + o.k) | 0;
  print(s);
})();
