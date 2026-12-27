(function () {
  var words = ['alpha', 'beta', 'gamma', 'delta'], n = 0;
  for (var i = 0; i < 3000000; i++) {
    var w = words[i & 3].slice(0, 3);
    if (w === 'bet' || w === 'gam') n++;
  }
  print(n);
})();
