# test262 on the renderer's JavaScript engine
revision: 4730b923a6b35e33b57f63b520d7fe0145adcc35
corpus: 07dbcbca04c5ac73eefd752eb0a67a893c159374
run: https://github.com/NDevTK/APIClient/actions/runs/51775172397 attempt 1

  16306/100357 errors

```
53428 files, 100351 runs, 1219 left out, 84051 passed
    278 Test262
      1 endless
    708 gap
      6 harness
      1 no ReferenceError
  15306 threw
0 runs panicked

With a rest and a fork at every step:
6678 files, 12532 runs, 155 left out, 10371 passed
     38 Test262
     87 gap
      2 harness
   1911 threw
    123 unfinished
0 runs panicked
```

## Not passing, by directory

| directory | not passing | runs |
|---|---|---|
| built-ins/Temporal | 9206 | 9206 |
| intl402/Temporal | 4058 | 4058 |
| language/statements | 296 | 17980 |
| built-ins/Atomics | 276 | 276 |
| built-ins/Array | 240 | 6115 |
| intl402/DateTimeFormat | 234 | 488 |
| intl402/DurationFormat | 214 | 220 |
| staging/sm | 211 | 2629 |
| built-ins/AsyncDisposableStack | 208 | 208 |
| built-ins/DisposableStack | 186 | 186 |
| language/expressions | 166 | 20528 |
| intl402/DisplayNames | 108 | 114 |
| built-ins/Function | 100 | 893 |
| staging/explicit-resource-management | 93 | 105 |
| built-ins/Error | 76 | 186 |
| built-ins/Proxy | 73 | 607 |
| annexB/built-ins | 68 | 482 |
| annexB/language | 52 | 895 |
| built-ins/TypedArrayConstructors | 44 | 1334 |
| built-ins/SuppressedError | 44 | 44 |
| intl402/NumberFormat | 34 | 498 |
| built-ins/Symbol | 34 | 192 |
| built-ins/RegExp | 24 | 3756 |
| built-ins/Date | 22 | 1188 |
| language/global-code | 21 | 75 |
| language/arguments-object | 20 | 460 |
| built-ins/AsyncIteratorPrototype | 18 | 26 |
| intl402/PluralRules | 16 | 106 |
| built-ins/String | 16 | 2443 |
| intl402/Intl | 14 | 132 |
| built-ins/ThrowTypeError | 13 | 28 |
| built-ins/NativeErrors | 12 | 188 |
| intl402/Segmenter | 8 | 158 |
| built-ins/WeakRef | 6 | 58 |
| built-ins/GeneratorFunction | 6 | 46 |
| built-ins/FinalizationRegistry | 6 | 94 |
| staging/Temporal | 4 | 4 |
| language/types | 4 | 211 |
| intl402/String | 4 | 38 |
| intl402/FallbackSymbol | 4 | 4 |
| intl402/Collator | 4 | 130 |
| harness | 4 | 232 |
| built-ins/Object | 4 | 6800 |
| built-ins/JSON | 4 | 330 |
| built-ins/AsyncGeneratorFunction | 4 | 46 |
| }», | 2 | 2 |
| this.message | 2 | 2 |
| language/eval-code | 2 | 454 |
| intl402/RelativeTimeFormat | 2 | 160 |
| intl402/Locale | 2 | 336 |
| intl402/ListFormat | 2 | 162 |
| intl402/Date | 2 | 24 |
| if | 2 | 2 |
| built-ins/WeakSet | 2 | 170 |
| built-ins/WeakMap | 2 | 281 |
| built-ins/TypedArray | 2 | 2846 |
| built-ins/Set | 2 | 764 |
| built-ins/Promise | 2 | 1274 |
| built-ins/Number | 2 | 680 |
| built-ins/Map | 2 | 405 |

## The commonest reasons

```
  12342 threw ReferenceError: Temporal is not defined
    527 threw TypeError: $262.createRealm is not a function
    270 gap: `using` is not compiled yet: disposal where a scope ends
    248 gap: a constructor of Intl that is not built
    238 threw Test262Error: Calling as constructor Expected a TypeError but got a ReferenceError
    186 threw ReferenceError: DisposableStack is not defined
    144 threw ReferenceError: AsyncDisposableStack is not defined
    128 Test262:AsyncTestFailure:TypeError: Array.fromAsync is not a function
    122 threw ReferenceError: Atomics is not defined
    118 threw Test262Error: Expected a RangeError but got a ReferenceError
    106 threw Test262Error: Expected a TypeError to be thrown but no exception was thrown at all
     96 gap: a range of dates or numbers in a format of Intl
     70 threw Test262Error: Expected a TypeError but got a ReferenceError
     68 Test262:AsyncTestFailure:ReferenceError: AsyncDisposableStack is not defined
     54 threw ReferenceError: SharedArrayBuffer is not defined
     54 gap: a date in a calendar that is not built
     48 threw Test262Error: Expected a ReferenceError to be thrown but no exception was thrown at all
     38 threw TypeError: Cannot read properties of undefined (reading 'set')
     36 threw Test262Error: reject minus zero as extended year Expected a RangeError but got a ReferenceError
     36 threw ReferenceError: SuppressedError is not defined
     33 threw TypeError: $262.evalScript is not a function
     32 threw TypeError: Cannot read properties of undefined (reading 'get')
     30 threw Test262Error: empty string is not a valid calendar ID Expected a RangeError but got a ReferenceError
     30 threw Test262Error: Expected true but got false
     28 threw Test262Error: Expected a Test262Error but got a ReferenceError
     22 threw TypeError: Object.getOwnPropertyDescriptor called on null or undefined
     18 threw ReferenceError: Atomics is not defined (Testing with BigInt64Array and makeArrayBuffer.)
     18 gap: a constructor of Intl called as a method of one of its objects
     16 threw TypeError: Cannot read properties of undefined (reading 'resolvedOptions')
     16 threw Test262Error: no argument Expected a TypeError but got a ReferenceError
     16 threw Test262Error: Missing year throws TypeError before month/monthCode conflict throws RangeError Expected a TypeError but got a ReferenceError
     16 threw Test262Error: Expected SameValue(«1», «2») to be true
     16 threw ReferenceError: Atomics is not defined (Testing with Int32Array and makeArrayBuffer.)
     14 threw TypeError: Object.defineProperty called on non-object
     14 threw Test262Error: variant minus sign: 1976-11-18T15:23:30.12−02:00 Expected a RangeError but got a ReferenceError
     14 threw Test262Error: null does not convert to a valid ISO string Expected a TypeError but got a ReferenceError
     14 threw Test262Error: no more than 9 decimal places are allowed Expected a RangeError but got a ReferenceError
     14 threw Test262Error: bare date-time string is not a time zone Expected a RangeError but got a ReferenceError
     14 threw Test262Error: TypeError on wrong options type object Expected a TypeError but got a ReferenceError
     14 threw Test262Error: Fractional minutes not allowed in time string Expected a RangeError but got a ReferenceError
     14 threw Test262Error: Expected SameValue(«1», «0») to be true
     12 threw Test262Error: xyz is not a valid era in calendar buddhist Expected a RangeError but got a ReferenceError
     12 threw Test262Error: empty string is not a valid calendar ID (first argument) Expected a RangeError but got a ReferenceError
     12 threw Test262Error: Fractional minutes not allowed in time string (first argument) Expected a RangeError but got a ReferenceError
     12 Test262:AsyncTestFailure:ReferenceError: SuppressedError is not defined
     10 threw TypeError: Cannot read properties of undefined (reading 'formatToParts')
     10 threw TypeError: Cannot read properties of undefined (reading 'format')
     10 threw Test262Error: year property cannot be Infinity (overflow constrain Expected a RangeError but got a ReferenceError
     10 threw Test262Error: null value Expected a TypeError to be thrown but no exception was thrown at all
     10 threw Test262Error: fallback for calendar ID 'islamic-rgsa' only supported in Intl.DateTimeFormat constructor, not Temporal Expected a RangeError but got a Refe
     10 threw Test262Error: fallback for calendar ID 'islamic' only supported in Intl.DateTimeFormat constructor, not Temporal Expected a RangeError but got a Reference
     10 threw Test262Error: exception thrown when month code is invalid for calendar Expected a RangeError but got a ReferenceError
     10 threw Test262Error: bangla is not yet supported Expected a RangeError but got a ReferenceError
     10 threw Test262Error: bangla is not yet supported (string) Expected a RangeError but got a ReferenceError
     10 threw Test262Error: Expected SameValue(«"undefined"», «"function"») to be true
     10 threw Test262Error: -12:12:59.9 is not a valid time zone string Expected a RangeError but got a ReferenceError
     10 threw Test262Error: #1: scope.x === 2. Actual: undefined
     10 threw Test262Error: #1: scope.x === 1. Actual: undefined
      8 threw Test262Error: variant minus sign: 1976-11-18T15:23:30.12−02:00 (first argument) Expected a RangeError but got a ReferenceError
      8 threw Test262Error: undefined does not convert to a valid ISO string (first argument) Expected a TypeError but got a ReferenceError
```
