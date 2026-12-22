/* ECMAScript §7.4.11 IteratorClose while its `return` method is on the stack: the method forks, runs across the work
   quantum and leaves enough cycles for a collection, under each kind of close: a `break` (OP_iterator_close, whose
   iterator is the loop's own operand), a throw out of the loop, a constructor that rejects an entry, and an iterator
   helper that has taken all it takes. Each arm finishes its own close and the statement after it.
   One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which
   test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_ITERCLOSE_H
#define ENGINE_HOST_FIXTURE_ITERCLOSE_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_ITERCLOSE[] =
    "<!doctype html><html><body>"
    "<script>"
    "function icOf() {"
    "  return { arm: '', [Symbol.iterator]() { return this; }, next() { return { value: 5, done: false }; },"
    "    return() {"
    "      for (var i = 0, a = null; i < 12000; i++) { a = { up: a }; if (i % 8 === 0) { a.self = a; a = null; } }"
    "      this.arm = location.hash.length > 2 ? 'long' : 'short';"
    "      for (i = 0; i < 12000; i++) { a = {}; a.self = a; }"
    "      return {};"
    "    } };"
    "}"
    "var icBreak = icOf(), icThrow = icOf(), icMap = icOf(), icTake = icOf();"
    "for (var v of icBreak) break;"
    "fetch('/api/ic/break?arm=' + icBreak.arm);"
    "try { for (v of icThrow) throw 1; } catch (e) { fetch('/api/ic/throw?arm=' + icThrow.arm); }"
    "try { new Map(icMap); } catch (e) { fetch('/api/ic/map?arm=' + icMap.arm); }"
    "[...Iterator.prototype.take.call(icTake, 1)];"
    "fetch('/api/ic/take?arm=' + icTake.arm);"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
