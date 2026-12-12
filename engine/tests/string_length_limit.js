/*---
description: >
  A String longer than 2^29 - 24 code units is a RangeError "Invalid string length" on every route that builds
  one, as V8's 64-bit String::kMaxLength makes it in Chromium (measured in Chrome for Testing 155.0.8059.84).
  ECMA-262 §6.1.4 The String Type admits up to 2^53 - 1 elements, which is why this is here and not in test262.
---*/
var MAX = 536870888;
var s = "a".repeat(MAX);
assert.sameValue(s.length, MAX, "the longest String is made");

function overLimit(f, what) {
  try {
    f();
  } catch (e) {
    assert.sameValue(e.constructor, RangeError, what + " throws a RangeError");
    assert.sameValue(e.message, "Invalid string length", what + " states Chromium's message");
    return;
  }
  throw new Test262Error(what + " made a String past the limit");
}
overLimit(function () { return "a".repeat(MAX + 1); }, "repeat");
overLimit(function () { return s + "b"; }, "the + operator");
overLimit(function () { return s.concat("b"); }, "String.prototype.concat");
overLimit(function () { return [s, "b"].join(""); }, "Array.prototype.join");
overLimit(function () { return "".padEnd(MAX + 1); }, "String.prototype.padEnd");
