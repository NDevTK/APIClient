# test262 on the renderer's JavaScript engine
revision: 97945a5c2adaf838cc36494d1b44bbf6e2623817
corpus: 07dbcbca04c5ac73eefd752eb0a67a893c159374
run: https://github.com/NDevTK/APIClient/actions/runs/51524202531 attempt 1

  22000/100357 errors

```
53428 files, 100351 runs, 1219 left out, 78357 passed
    276 Test262
      4 endless
   4093 gap
      6 harness
      1 no ReferenceError
  17614 threw
0 runs panicked
```

## Not passing, by directory

| directory | not passing | runs |
|---|---|---|
| built-ins/Temporal | 9206 | 9206 |
| intl402/Temporal | 4058 | 4058 |
| language/expressions | 1334 | 20528 |
| language/statements | 857 | 17980 |
| staging/sm | 604 | 2629 |
| language/module-code | 595 | 597 |
| intl402/NumberFormat | 498 | 498 |
| intl402/DateTimeFormat | 488 | 488 |
| annexB/language | 367 | 895 |
| language/eval-code | 354 | 454 |
| intl402/Locale | 336 | 336 |
| built-ins/Atomics | 276 | 276 |
| built-ins/Array | 240 | 6115 |
| intl402/DurationFormat | 220 | 220 |
| built-ins/AsyncDisposableStack | 208 | 208 |
| built-ins/DisposableStack | 186 | 186 |
| intl402/ListFormat | 162 | 162 |
| intl402/RelativeTimeFormat | 160 | 160 |
| intl402/Segmenter | 158 | 158 |
| intl402/Intl | 132 | 132 |
| intl402/Collator | 130 | 130 |
| intl402/DisplayNames | 114 | 114 |
| built-ins/Function | 109 | 893 |
| intl402/PluralRules | 106 | 106 |
| staging/explicit-resource-management | 93 | 105 |
| built-ins/Proxy | 83 | 607 |
| language/statementList | 80 | 160 |
| built-ins/Error | 74 | 186 |
| annexB/built-ins | 72 | 482 |
| language/literals | 53 | 1037 |
| built-ins/String | 51 | 2443 |
| built-ins/TypedArrayConstructors | 46 | 1334 |
| intl402 | 44 | 44 |
| built-ins/SuppressedError | 44 | 44 |
| built-ins/RegExp | 38 | 3756 |
| built-ins/Symbol | 34 | 192 |
| language/white-space | 32 | 134 |
| intl402/String | 26 | 38 |
| language/arguments-object | 22 | 460 |
| built-ins/Date | 22 | 1188 |
| language/global-code | 21 | 75 |
| language/line-terminators | 18 | 82 |
| built-ins/AsyncIteratorPrototype | 18 | 26 |
| language/import | 16 | 16 |
| built-ins/global | 16 | 56 |
| language/function-code | 15 | 281 |
| language/types | 13 | 211 |
| built-ins/ThrowTypeError | 13 | 28 |
| language/comments | 12 | 81 |
| built-ins/NativeErrors | 12 | 188 |
| language/directive-prologue | 10 | 62 |
| intl402/BigInt | 10 | 22 |
| intl402/Number | 8 | 14 |
| intl402/Date | 8 | 24 |
| language/identifier-resolution | 6 | 22 |
| built-ins/WeakRef | 6 | 58 |
| built-ins/GeneratorFunction | 6 | 46 |
| built-ins/FinalizationRegistry | 6 | 94 |
| staging/Temporal | 4 | 4 |
| intl402/FallbackSymbol | 4 | 4 |

## The commonest reasons

```
  12272 threw ReferenceError: Temporal is not defined
   2302 threw ReferenceError: Intl is not defined
   1678 gap: a direct eval is not compiled yet: its text's names
    737 gap: import(): modules
    712 gap: modules
    524 threw TypeError: $262.createRealm is not a function
    348 gap: a name in a `with` or beside a sloppy direct eval is not compiled yet
    313 gap: `with` is not compiled yet: names that are asked of an object first
    256 gap: `using` is not compiled yet: disposal where a scope ends
    242 threw Test262Error: Calling as constructor Expected a TypeError but got a ReferenceError
    186 threw ReferenceError: DisposableStack is not defined
    144 threw ReferenceError: AsyncDisposableStack is not defined
    128 threw Test262Error: Expected a RangeError but got a ReferenceError
    128 Test262:AsyncTestFailure:TypeError: Array.fromAsync is not a function
    122 threw ReferenceError: Atomics is not defined
    106 threw Test262Error: Expected a TypeError to be thrown but no exception was thrown at all
     86 threw Test262Error: Expected a TypeError but got a ReferenceError
     68 Test262:AsyncTestFailure:ReferenceError: AsyncDisposableStack is not defined
     54 threw ReferenceError: SharedArrayBuffer is not defined
     52 threw Test262Error: Expected a Test262Error but got a ReferenceError
     46 threw Test262Error: Expected a ReferenceError to be thrown but no exception was thrown at all
     38 threw TypeError: Cannot read properties of undefined (reading 'set')
     36 threw Test262Error: reject minus zero as extended year Expected a RangeError but got a ReferenceError
     36 threw ReferenceError: SuppressedError is not defined
     32 threw TypeError: Cannot read properties of undefined (reading 'get')
     30 threw Test262Error: empty string is not a valid calendar ID Expected a RangeError but got a ReferenceError
     30 threw Test262Error: Expected true but got false
     29 threw TypeError: $262.evalScript is not a function
     18 threw ReferenceError: Atomics is not defined (Testing with BigInt64Array and makeArrayBuffer.)
     16 threw Test262Error: no argument Expected a TypeError but got a ReferenceError
     16 threw Test262Error: Missing year throws TypeError before month/monthCode conflict throws RangeError Expected a TypeError but got a ReferenceError
     16 threw Test262Error: Expected SameValue(«1», «2») to be true
     16 threw ReferenceError: Atomics is not defined (Testing with Int32Array and makeArrayBuffer.)
     14 threw TypeError: Object.defineProperty called on non-object
     14 threw Test262Error: variant minus sign: 1976-11-18T15:23:30.12−02:00 Expected a RangeError but got a ReferenceError
     14 threw Test262Error: null does not convert to a valid ISO string Expected a TypeError but got a ReferenceError
     14 threw Test262Error: no more than 9 decimal places are allowed Expected a RangeError but got a ReferenceError
     14 threw Test262Error: from toString Expected a Test262Error but got a ReferenceError
     14 threw Test262Error: bare date-time string is not a time zone Expected a RangeError but got a ReferenceError
     14 threw Test262Error: TypeError on wrong options type object Expected a TypeError but got a ReferenceError
     14 threw Test262Error: Fractional minutes not allowed in time string Expected a RangeError but got a ReferenceError
     14 threw Test262Error: Expected SameValue(«1», «0») to be true
     14 gap: `delete` of a super property is not compiled yet: its ReferenceError
     12 threw TypeError: Object.getOwnPropertyDescriptor called on null or undefined
     12 threw Test262Error: xyz is not a valid era in calendar buddhist Expected a RangeError but got a ReferenceError
     12 threw Test262Error: empty string is not a valid calendar ID (first argument) Expected a RangeError but got a ReferenceError
     12 threw Test262Error: Fractional minutes not allowed in time string (first argument) Expected a RangeError but got a ReferenceError
     12 Test262:AsyncTestFailure:ReferenceError: SuppressedError is not defined
     10 threw Test262Error: year property cannot be Infinity (overflow constrain Expected a RangeError but got a ReferenceError
     10 threw Test262Error: null value Expected a TypeError to be thrown but no exception was thrown at all
     10 threw Test262Error: fallback for calendar ID 'islamic-rgsa' only supported in Intl.DateTimeFormat constructor, not Temporal Expected a RangeError but got a Refe
     10 threw Test262Error: fallback for calendar ID 'islamic' only supported in Intl.DateTimeFormat constructor, not Temporal Expected a RangeError but got a Reference
     10 threw Test262Error: exception thrown when month code is invalid for calendar Expected a RangeError but got a ReferenceError
     10 threw Test262Error: bangla is not yet supported Expected a RangeError but got a ReferenceError
     10 threw Test262Error: bangla is not yet supported (string) Expected a RangeError but got a ReferenceError
     10 threw Test262Error: -12:12:59.9 is not a valid time zone string Expected a RangeError but got a ReferenceError
     10 gap: String.prototype.normalize beyond ASCII: the decompositions' table
      8 threw Test262Error: variant minus sign: 1976-11-18T15:23:30.12−02:00 (first argument) Expected a RangeError but got a ReferenceError
      8 threw Test262Error: undefined does not convert to a valid ISO string (first argument) Expected a TypeError but got a ReferenceError
      8 threw Test262Error: reject more than one time zone annotation: 1970-01-01T00:00[UTC][UTC] Expected a RangeError but got a ReferenceError
```
