(function () {
  var s = '', h = 0;
  for (var i = 0; i < 20000; i++) s += 'text number ' + i + ', ';
  for (var i = 0; i < 5000000; i++) h = (h * 31 + s.charCodeAt(i % s.length)) | 0;
  print(h);
})();
