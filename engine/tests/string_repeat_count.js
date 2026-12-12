/*---
description: >
  §22.1.3.18 String.prototype.repeat ( count ) refuses only n < 0 and n = +∞, so the empty String repeats any
  finite count to itself, however large. test262 asks this only up to 2^31 - 1, where a count saturated to an
  int32 or int64 still answers right.
---*/
assert.sameValue("".repeat(2 ** 31), "", "a count past int32");
assert.sameValue("".repeat(2 ** 64), "", "a count past int64");
assert.sameValue("".repeat(1e308), "", "the largest finite count");
assert.throws(RangeError, function () { "".repeat(Infinity); }, "+∞ is refused");
assert.throws(RangeError, function () { "".repeat(-1); }, "a negative count is refused");
assert.sameValue("ab".repeat(-0.5), "", "ToIntegerOrInfinity(-0.5) is 0");
assert.throws(RangeError, function () { "a".repeat(2 ** 31); }, "a non-empty String past the length limit");
