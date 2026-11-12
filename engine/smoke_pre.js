/* The fixture program's host realm (the smoke link's --pre-js; node, CommonJS): its disk tier, `Module.spillStore`
   (engine/host/solver/spill_js.h), is the trusted zone's own store, loaded on the first write
   (engine/spill_zone.mjs). This file sits in engine/ and the program in engine/host/out/. */
Module.spillStore = (function () {
  var store = null;
  function zone() {
    if (store === null) {
      var url = require("url").pathToFileURL(require("path").join(__dirname, "..", "..", "spill_zone.mjs")).href;
      store = import(url).then(function (m) { return m.fixtureSpillStore(); });
    }
    return store;
  }
  return {
    write: function (parts) { return zone().then(function (s) { return s.write(parts); }); },
    read: function (key, off, len) { return zone().then(function (s) { return s.read(key, off, len); }); },
    drop: function (key, len) { zone().then(function (s) { s.drop(key, len); }); },
  };
})();
