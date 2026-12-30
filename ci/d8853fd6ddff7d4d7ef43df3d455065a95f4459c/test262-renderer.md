# test262 on the renderer's JavaScript engine
revision: d8853fd6ddff7d4d7ef43df3d455065a95f4459c
corpus: 07dbcbca04c5ac73eefd752eb0a67a893c159374
run: https://github.com/NDevTK/APIClient/actions/runs/52647001757 attempt 1

  507/101045 errors

```
53428 files, 101037 runs, 874 left out, 100538 passed
      4 Test262
    110 gap
      1 no ReferenceError
    384 threw
0 runs panicked

With a rest and a fork at every step:
6679 files, 12628 runs, 109 left out, 12442 passed
      2 Test262
     16 gap
     52 threw
    116 unfinished
0 runs panicked
```

## Not passing, by directory

| directory | not passing | runs |
|---|---|---|
| language/expressions | 94 | 20530 |
| built-ins/Error | 70 | 186 |
| annexB/built-ins | 68 | 482 |
| intl402/DateTimeFormat | 64 | 488 |
| annexB/language | 36 | 895 |
| intl402/NumberFormat | 32 | 498 |
| staging/sm | 28 | 2631 |
| language/statements | 19 | 17982 |
| built-ins/Function | 16 | 893 |
| language/global-code | 15 | 75 |
| intl402/PluralRules | 14 | 106 |
| intl402/Temporal | 10 | 4058 |
| intl402/Intl | 8 | 132 |
| intl402/String | 4 | 38 |
| intl402/Segmenter | 4 | 158 |
| intl402/FallbackSymbol | 4 | 4 |
| }», | 3 | 3 |
| built-ins/ThrowTypeError | 3 | 28 |
| this.message | 2 | 2 |
| intl402/Locale | 2 | 336 |
| intl402/DurationFormat | 2 | 220 |
| intl402/Collator | 2 | 130 |
| if | 2 | 2 |
| built-ins/TypedArray | 2 | 2860 |
| yield | 1 | 1 |
| language/identifier-resolution | 1 | 22 |
| language/destructuring | 1 | 37 |

## The commonest reasons

```
     42 gap: a date with the generic name of its time zone
     38 threw TypeError: Cannot read properties of undefined (reading 'set')
     38 gap: a range of numbers in a format of Intl
     32 threw Test262Error: Expected true but got false
     26 threw TypeError: Cannot read properties of undefined (reading 'get')
     26 threw Test262Error: Expected a TypeError to be thrown but no exception was thrown at all
     18 gap: a constructor of Intl called as a method of one of its objects
     14 threw TypeError: Object.defineProperty called on non-object
     12 threw Test262Error: Expected SameValue(«1», «0») to be true
     10 threw Test262Error: #1: scope.x === 2. Actual: undefined
     10 threw Test262Error: #1: scope.x === 1. Actual: undefined
      8 threw Test262Error: output for hour12: false should include 00:00:00 Expected SameValue(«false», «true») to be true
      6 threw TypeError: Cannot read properties of undefined (reading 'detachArrayBuffer')
      6 threw Test262Error: #1: scope.x === 3. Actual: undefined
      5 threw Test262Error: Expected SameValue(«true», «false») to be true
      5 threw Test262Error: #1: innerScope.x === 2. Actual: undefined
      5 threw Test262Error: #1: innerScope.x === 1. Actual: undefined
      4 threw Test262Error: brandNew descriptor should not be configurable
      4 threw Test262Error: #1: scope.x === 6. Actual: undefined
      4 threw Test262Error: #1: innerX === 2. Actual: 4
      4 threw ReferenceError: unresolved is not defined
      4 gap: a word that Intl.Segmenter finds in a dictionary
      4 gap: a letter case of Lithuanian
      3 threw Test262Error: Expected a SyntaxError to be thrown but no exception was thrown at all
      3 threw Test262Error: Expected SameValue(«2», «1») to be true
      3 threw Test262Error: #1: innerX === 2. Actual: 5
      3 threw Test262Error: #1: innerScope.x === 3. Actual: undefined
      3 threw ReferenceError: test262let is not defined
      2 threw TypeError: Class extends value does not have valid prototype property undefined
      2 threw TypeError: Cannot set properties of null (setting 'prop')
      2 threw TypeError: Cannot perform ArrayBuffer.prototype.transfer on a detached ArrayBuffer (Testing with Float64Array and makePassthrough.)
      2 threw Test262Error: variable Expected a SyntaxError to be thrown but no exception was thrown at all
      2 threw Test262Error: toString calls for obj[p]++ Expected SameValue(«2», «1») to be true
      2 threw Test262Error: non-continental timezone Etc/GMT+1 is not supported
      2 threw Test262Error: no valid fallback for 'islamic' calendar option Expected SameValue(«false», «true») to be true
      2 threw Test262Error: newTarget.prototype is undefined Expected SameValue(«[object Intl.Locale]», «[object Intl.Locale]») to be true
      2 threw Test262Error: islamic-civil eras (Anno Hegirae,Anno Hegirae) should be unique Expected SameValue(«1», «2») to be true
      2 threw Test262Error: date = 2030-03-03[u-ca=chinese], day Expected SameValue(«30», «29») to be true
      2 threw Test262Error: byteLength weirdness should have thrown Expected a TypeError but got a RangeError
      2 threw Test262Error: arguments.get Expected SameValue(«function () { [native code] }», «function get arguments() { [native code] }») to be true
      2 threw Test262Error: `set` property Expected SameValue(«function set rightContext() { [native code] }», «undefined») to be true
      2 threw Test262Error: `set` property Expected SameValue(«function set leftContext() { [native code] }», «undefined») to be true
      2 threw Test262Error: `set` property Expected SameValue(«function set lastParen() { [native code] }», «undefined») to be true
      2 threw Test262Error: `set` property Expected SameValue(«function set lastMatch() { [native code] }», «undefined») to be true
      2 threw Test262Error: `let` binding Expected a SyntaxError to be thrown but no exception was thrown at all
      2 threw Test262Error: Time zone name Etc/GMT should be preserved and not canonicalized to 'UTC' Expected SameValue(«"UTC"», «"Etc/GMT"») to be true
      2 threw Test262Error: Time zone name Australia/Canberra should be preserved and not canonicalized to Australia/Sydney Expected SameValue(«"Australia/Sydney"», «"A
      2 threw Test262Error: Time zone created from string "America/Argentina/Buenos_Aires" Expected SameValue(«"America/Buenos_Aires"», «"America/Argentina/Buenos_Aires
      2 threw Test262Error: SameValue with `undefined` Expected SameValue(«true», «false») to be true
      2 threw Test262Error: RegExp.rightContext getter throws for subclass receiver Expected a TypeError to be thrown but no exception was thrown at all
      2 threw Test262Error: RegExp.rightContext getter throws for property descriptor receiver Expected a TypeError to be thrown but no exception was thrown at all
      2 threw Test262Error: RegExp.rightContext getter throws for cross-realm receiver Expected a TypeError to be thrown but no exception was thrown at all
      2 threw Test262Error: RegExp.leftContext getter throws for subclass receiver Expected a TypeError to be thrown but no exception was thrown at all
      2 threw Test262Error: RegExp.leftContext getter throws for property descriptor receiver Expected a TypeError to be thrown but no exception was thrown at all
      2 threw Test262Error: RegExp.leftContext getter throws for cross-realm receiver Expected a TypeError to be thrown but no exception was thrown at all
      2 threw Test262Error: RegExp.lastParen getter throws for subclass receiver Expected a TypeError to be thrown but no exception was thrown at all
      2 threw Test262Error: RegExp.lastParen getter throws for property descriptor receiver Expected a TypeError to be thrown but no exception was thrown at all
      2 threw Test262Error: RegExp.lastParen getter throws for cross-realm receiver Expected a TypeError to be thrown but no exception was thrown at all
      2 threw Test262Error: RegExp.lastMatch getter throws for subclass receiver Expected a TypeError to be thrown but no exception was thrown at all
      2 threw Test262Error: RegExp.lastMatch getter throws for property descriptor receiver Expected a TypeError to be thrown but no exception was thrown at all
```
