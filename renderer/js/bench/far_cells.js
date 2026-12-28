var total = 0;
(function () {
  var o = {};
  for (var i = 0; i < 40; i++) o["p" + i] = i;
  for (var i = 0; i < 5000000; i++) { o.p30 = i; total = o.p35 + o.p39; }
  print(total, o.p30, Math.max(total, 1));
})();
