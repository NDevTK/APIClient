# test262 on the renderer's JavaScript engine
revision: 8c2e65c8682a3bf44348f609073e55b76ed7eee4
corpus: 07dbcbca04c5ac73eefd752eb0a67a893c159374
run: https://github.com/NDevTK/APIClient/actions/runs/52192749811 attempt 1

  1752/101043 errors

```
53428 files, 101037 runs, 874 left out, 99291 passed
    276 Test262
    390 gap
      1 no ReferenceError
   1079 threw
0 runs panicked

With a rest and a fork at every step:
6678 files, 12634 runs, 106 left out, 12275 passed
     33 Test262
     54 gap
      1 no ReferenceError
    137 threw
    134 unfinished
0 runs panicked
```

## Not passing, by directory

| directory | not passing | runs |
|---|---|---|
| language/statements | 296 | 17982 |
| built-ins/AsyncDisposableStack | 208 | 208 |
| built-ins/Array | 208 | 6115 |
| built-ins/DisposableStack | 186 | 186 |
| language/expressions | 142 | 20530 |
| staging/explicit-resource-management | 91 | 105 |
| built-ins/Function | 80 | 893 |
| staging/sm | 74 | 2631 |
| built-ins/Error | 70 | 186 |
| annexB/built-ins | 68 | 482 |
| intl402/DateTimeFormat | 64 | 488 |
| built-ins/SuppressedError | 44 | 44 |
| annexB/language | 36 | 895 |
| intl402/NumberFormat | 32 | 498 |
| language/arguments-object | 20 | 460 |
| built-ins/AsyncIteratorPrototype | 18 | 26 |
| language/global-code | 17 | 75 |
| intl402/PluralRules | 14 | 106 |
| built-ins/ThrowTypeError | 11 | 28 |
| intl402/Temporal | 10 | 4058 |
| built-ins/String | 10 | 2443 |
| intl402/Intl | 8 | 132 |
| intl402/String | 4 | 38 |
| intl402/Segmenter | 4 | 158 |
| intl402/FallbackSymbol | 4 | 4 |
| built-ins/WeakRef | 4 | 58 |
| built-ins/FinalizationRegistry | 4 | 94 |
| }», | 2 | 2 |
| this.message | 2 | 2 |
| intl402/Locale | 2 | 336 |
| intl402/DurationFormat | 2 | 220 |
| intl402/Collator | 2 | 130 |
| if | 2 | 2 |
| built-ins/TypedArray | 2 | 2860 |
| built-ins/Proxy | 2 | 607 |
| built-ins/Object | 2 | 6802 |
| built-ins/GeneratorFunction | 2 | 46 |
| built-ins/Date | 2 | 1188 |
| language/identifier-resolution | 1 | 22 |
| language/function-code | 1 | 281 |
| language/destructuring | 1 | 37 |

## The commonest reasons

```
    270 gap: `using` is not compiled yet: disposal where a scope ends
    188 threw ReferenceError: DisposableStack is not defined
    146 threw ReferenceError: AsyncDisposableStack is not defined
    128 Test262:AsyncTestFailure:TypeError: Array.fromAsync is not a function
    114 threw Test262Error: Expected a TypeError to be thrown but no exception was thrown at all
     68 Test262:AsyncTestFailure:ReferenceError: AsyncDisposableStack is not defined
     48 threw Test262Error: Expected a ReferenceError to be thrown but no exception was thrown at all
     42 gap: a date with the generic name of its time zone
     38 threw TypeError: Cannot read properties of undefined (reading 'set')
     38 threw ReferenceError: SuppressedError is not defined
     38 gap: a range of numbers in a format of Intl
     32 threw TypeError: Cannot read properties of undefined (reading 'get')
     32 threw Test262Error: Expected true but got false
     18 threw Test262Error: Expected SameValue(«1», «2») to be true
     18 gap: a constructor of Intl called as a method of one of its objects
     14 threw TypeError: Object.defineProperty called on non-object
     14 threw Test262Error: Expected SameValue(«1», «0») to be true
     12 Test262:AsyncTestFailure:ReferenceError: SuppressedError is not defined
     10 threw Test262Error: null value Expected a TypeError to be thrown but no exception was thrown at all
     10 threw Test262Error: #1: scope.x === 2. Actual: undefined
     10 threw Test262Error: #1: scope.x === 1. Actual: undefined
     10 gap: a new.target whose `prototype` runs code
      8 threw TypeError: Object.getOwnPropertyDescriptor called on null or undefined
      8 threw Test262Error: output for hour12: false should include 00:00:00 Expected SameValue(«false», «true») to be true
      8 threw Test262Error: Expected SameValue(«true», «false») to be true
      8 Test262:AsyncTestFailure:TypeError: Cannot read properties of undefined (reading 'call')
      8 Test262:AsyncTestFailure:Test262Error: Test262Error: Expected SameValue(«0», «1») to be true
      6 threw TypeError: Cannot read properties of undefined (reading 'detachArrayBuffer')
      6 threw Test262Error: Expected SameValue(«false», «true») to be true
      6 threw Test262Error: #1: scope.x === 3. Actual: undefined
      6 Test262:AsyncTestFailure:Test262Error: Test262Error: Promise should be rejected Expected a CatchError to be thrown asynchronously but the function threw synchro
      6 Test262:AsyncTestFailure:Test262Error: Test262Error: Promise rejected if defining element fails Expected a TypeError to be thrown asynchronously but the functio
      5 threw Test262Error: #1: innerScope.x === 2. Actual: undefined
      5 threw Test262Error: #1: innerScope.x === 1. Actual: undefined
      4 threw Test262Error: onDispose is not callable Expected a TypeError but got a ReferenceError
      4 threw Test262Error: length descriptor should not be configurable
      4 threw Test262Error: brandNew descriptor should not be configurable
      4 threw Test262Error: baz() throws a TypeError exception Expected a TypeError to be thrown but no exception was thrown at all
      4 threw Test262Error: Expected a TypeError but got a ReferenceError
      4 threw Test262Error: Expected a Test262Error but got a ReferenceError
      4 threw Test262Error: Expected SameValue(«"undefined"», «"function"») to be true
      4 threw Test262Error: Conforms to NativeFunction Syntax: "static /* before */set /* a */ f /* b */ ( /* c */ a /* d */ ) /* e */ { /* f */ }" (set /* a */ f /* b 
      4 threw Test262Error: Conforms to NativeFunction Syntax: "static /* before */get /* a */ f /* b */ ( /* c */ ) /* d */ { /* e */ }" (get /* a */ f /* b */ ( /* c 
      4 threw Test262Error: Conforms to NativeFunction Syntax: "static /* before */f /* a */ ( /* b */ ) /* c */ { /* d */ }" (f /* a */ ( /* b */ ) /* c */ { /* d */ }
      4 threw Test262Error: Conforms to NativeFunction Syntax: "static /* before */async f /* a */ ( /* b */ ) /* c */ { /* d */ }" (async f /* a */ ( /* b */ ) /* c */
      4 threw Test262Error: Conforms to NativeFunction Syntax: "static /* before */async /* a */ * /* b */ f /* c */ ( /* d */ ) /* e */ { /* f */ }" (async /* a */ * /
      4 threw Test262Error: Conforms to NativeFunction Syntax: "static #f /* a */ ( /* b */ ) /* c */ { /* d */ }" (#f /* a */ ( /* b */ ) /* c */ { /* d */ })
      4 threw Test262Error: Actual [length, constructor, length, 0, 1, 2, 3, length, 0, 1, 4] and expected [length, constructor, 0, 1, 2, 3, length, 0, 1, 4] should hav
      4 threw Test262Error: #1: scope.x === 6. Actual: undefined
      4 threw Test262Error: #1: innerX === 2. Actual: 4
      4 threw ReferenceError: unresolved is not defined
      4 gap: a word that Intl.Segmenter finds in a dictionary
      4 gap: a letter case of Lithuanian
      4 Test262:AsyncTestFailure:Test262Error: Test262Error: sync mapfn throwing should cause fromAsync to reject Expected a Error to be thrown asynchronously but the f
      4 Test262:AsyncTestFailure:Test262Error: Test262Error: async mapfn rejecting should cause fromAsync to reject Expected a Error to be thrown asynchronously but the
      4 Test262:AsyncTestFailure:Test262Error: Test262Error: Expected a Test262Error to be thrown asynchronously but the function threw synchronously
      3 threw Test262Error: ok Expected SameValue(«true», «false») to be true
      3 threw Test262Error: Expected a SyntaxError to be thrown but no exception was thrown at all
      3 threw Test262Error: Expected SameValue(«undefined», «null») to be true
      3 threw Test262Error: Expected SameValue(«2», «1») to be true
```
