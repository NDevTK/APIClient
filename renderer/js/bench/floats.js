(function () {
  var v = { x: 0.5, y: 1.5 }, t = 0;
  for (var i = 0; i < 10000000; i++) { t = t * 0.5 + v.x * v.y; v.x = v.x + 0.25; }
  print(t);
})();
