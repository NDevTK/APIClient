(function () {
  function f(i) { if (i & 1) throw i; return i; }
  var s = 0;
  for (var i = 0; i < 2000000; i++) { try { s = (s + f(i)) | 0; } catch (e) { s = (s - e) | 0; } }
  print(s);
})();
