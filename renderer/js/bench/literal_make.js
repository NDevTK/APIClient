(function () {
  var s = 0;
  for (var i = 0; i < 6000000; i++) { var p = { x: i, y: s, z: 1 }; s = (p.x + p.y + p.z) | 0; }
  print(s);
})();
