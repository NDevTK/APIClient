# test262 on the renderer's JavaScript engine
revision: cfae56c3269495abdfb1a1a155bd6abe8eee93cc
corpus: 07dbcbca04c5ac73eefd752eb0a67a893c159374
run: https://github.com/NDevTK/APIClient/actions/runs/52096689370 attempt 1

  15690/100357 errors

```
53428 files, 100351 runs, 1219 left out, 84667 passed
    276 Test262
    616 gap
      6 harness
      1 no ReferenceError
  14785 threw
0 runs panicked

With a rest and a fork at every step:
6678 files, 12537 runs, 152 left out, 10451 passed
     29 Test262
     79 gap
   1840 threw
    138 unfinished
0 runs panicked
```

## Not passing, by directory

| directory | not passing | runs |
|---|---|---|
| built-ins/Temporal | 9206 | 9206 |
| intl402/Temporal | 4058 | 4058 |
| language/statements | 296 | 17980 |
| built-ins/Atomics | 276 | 276 |
| intl402/DateTimeFormat | 232 | 488 |
| intl402/DurationFormat | 214 | 220 |
| built-ins/AsyncDisposableStack | 208 | 208 |
| built-ins/Array | 208 | 6115 |
| built-ins/DisposableStack | 186 | 186 |
| language/expressions | 142 | 20528 |
| staging/explicit-resource-management | 91 | 105 |
| built-ins/Function | 80 | 893 |
| staging/sm | 78 | 2629 |
| built-ins/Error | 70 | 186 |
| annexB/built-ins | 68 | 482 |
| built-ins/SuppressedError | 44 | 44 |
| annexB/language | 36 | 895 |
| intl402/NumberFormat | 32 | 498 |
| language/arguments-object | 20 | 460 |
| built-ins/Date | 18 | 1188 |
| built-ins/AsyncIteratorPrototype | 18 | 26 |
| language/global-code | 17 | 75 |
| intl402/PluralRules | 14 | 106 |
| built-ins/ThrowTypeError | 11 | 28 |
| intl402/Intl | 10 | 132 |
| built-ins/String | 10 | 2443 |
| staging/Temporal | 4 | 4 |
| intl402/String | 4 | 38 |
| intl402/Segmenter | 4 | 158 |
| intl402/FallbackSymbol | 4 | 4 |
| built-ins/WeakRef | 4 | 58 |
| built-ins/FinalizationRegistry | 4 | 94 |
| }», | 2 | 2 |
| this.message | 2 | 2 |
| intl402/Locale | 2 | 336 |
| intl402/Date | 2 | 24 |
| intl402/Collator | 2 | 130 |
| if | 2 | 2 |
| built-ins/TypedArray | 2 | 2846 |
| built-ins/Proxy | 2 | 607 |
| built-ins/Object | 2 | 6800 |
| built-ins/GeneratorFunction | 2 | 46 |
| language/identifier-resolution | 1 | 22 |
| language/function-code | 1 | 281 |
| language/destructuring | 1 | 37 |

## The commonest reasons

```
  12342 threw ReferenceError: Temporal is not defined
    270 gap: `using` is not compiled yet: disposal where a scope ends
    238 threw Test262Error: Calling as constructor Expected a TypeError but got a ReferenceError
    188 threw ReferenceError: DisposableStack is not defined
    154 gap: a constructor of Intl that is not built
    146 threw ReferenceError: AsyncDisposableStack is not defined
    128 Test262:AsyncTestFailure:TypeError: Array.fromAsync is not a function
    122 threw ReferenceError: Atomics is not defined
    118 threw Test262Error: Expected a RangeError but got a ReferenceError
    114 threw Test262Error: Expected a TypeError to be thrown but no exception was thrown at all
     96 gap: a range of dates or numbers in a format of Intl
     70 threw Test262Error: Expected a TypeError but got a ReferenceError
     68 Test262:AsyncTestFailure:ReferenceError: AsyncDisposableStack is not defined
     54 threw ReferenceError: SharedArrayBuffer is not defined
     54 gap: a date in a calendar that is not built
     48 threw Test262Error: Expected a ReferenceError to be thrown but no exception was thrown at all
     38 threw TypeError: Cannot read properties of undefined (reading 'set')
     38 threw ReferenceError: SuppressedError is not defined
     36 threw Test262Error: reject minus zero as extended year Expected a RangeError but got a ReferenceError
     32 threw TypeError: Cannot read properties of undefined (reading 'get')
     30 threw Test262Error: empty string is not a valid calendar ID Expected a RangeError but got a ReferenceError
     30 threw Test262Error: Expected true but got false
     28 threw Test262Error: Expected a Test262Error but got a ReferenceError
     20 threw TypeError: Object.getOwnPropertyDescriptor called on null or undefined
     18 threw Test262Error: Expected SameValue(«1», «2») to be true
     18 threw ReferenceError: Atomics is not defined (Testing with BigInt64Array and makeArrayBuffer.)
     18 gap: a constructor of Intl called as a method of one of its objects
     16 threw Test262Error: no argument Expected a TypeError but got a ReferenceError
     16 threw Test262Error: Missing year throws TypeError before month/monthCode conflict throws RangeError Expected a TypeError but got a ReferenceError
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
     10 gap: a new.target whose `prototype` runs code
      8 threw Test262Error: variant minus sign: 1976-11-18T15:23:30.12−02:00 (first argument) Expected a RangeError but got a ReferenceError
      8 threw Test262Error: undefined does not convert to a valid ISO string (first argument) Expected a TypeError but got a ReferenceError
      8 threw Test262Error: reject more than one time zone annotation: 1970-01-01T00:00[UTC][UTC] Expected a RangeError but got a ReferenceError
      8 threw Test262Error: reject more than one calendar annotation if any critical: 1970-01-01[u-ca=iso8601][!u-ca=iso8601] Expected a RangeError but got a ReferenceE
```
