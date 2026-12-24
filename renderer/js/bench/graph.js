(function () {
  function N(v, next) { this.v = v; this.next = next; this.a = 0; this.b = 0; }
  var head = null;
  for (var i = 0; i < 20000; i++) head = new N(i, head);
  var s = 0;
  for (var r = 0; r < 500; r++) for (var n = head; n !== null; n = n.next) { s = (s + n.v) | 0; n.a = s; }
  print(s);
})();
