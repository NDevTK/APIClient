/* The operand shapes document: a rejected `for await` head, a rest parameter over a step builtin's callback
   arguments, and a construct after a caught construct-time throw. Each is a path whose operand shape is not the one
   its site records first, and none of them forks.
   One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which
   test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_OPERANDS_H
#define ENGINE_HOST_FIXTURE_OPERANDS_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_OPERANDS[] =
    "<!doctype html><html>"
    "<body>"
    /* ECMAScript §14.7.5.7 ForIn/OfBodyEvaluation over a `next()` whose promise rejects: the throw arrives through the
       head's await, at the operand depth its handler was compiled for, and `after` is computed in the same frame. */
    "<script>"
    "(async function(){"
    " var _fawi = {}; _fawi[Symbol.asyncIterator] = function(){"
    "   return { next: function(){ return Promise.reject(new Error('fawREJ')); } }; };"
    " var _fawv = 'noreject';"
    " try { for await (var _fawx of _fawi) { _fawv = 'body' + _fawx; } } catch (_fawe) { _fawv = _fawe.message; }"
    " fetch('/api/faw?v=' + _fawv + '&after=' + ((1 + 2) * (3 + 4)));"
    "})();"
    /* forEach passes three arguments, and the rest parameter builds its array from the callback frame's own slots. */
    "[1,2].forEach(function(..._fr){"
    " fetch('/api/rest?n=' + _fr.length + '&e=' + _fr[0] + '&t=' + (typeof _fr[2])); });"
    /* §10.1.14 GetPrototypeFromConstructor's GetFunctionRealm throws over a revoked proxy behind a bound new.target; the
       construct after it in the same frame pops its own two operands. */
    "var _rvk = Proxy.revocable(function(){}, {});"
    " var _cnt = Function.prototype.bind.call(_rvk.proxy);"
    " _rvk.revoke();"
    " function _CShape(a, b){ this.s = '' + a + b; }"
    " var _cst = 'nothrow';"
    " try { Reflect.construct(function(){}.bind(null), [], _cnt); } catch (_cse) { _cst = 'threw'; }"
    " fetch('/api/conshape?c=' + _cst + '&s=' + new _CShape(1, 2).s);"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
