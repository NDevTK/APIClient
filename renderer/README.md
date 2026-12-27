# The renderer

The page engine, the JavaScript engine and the solver in Rust, on one heap made for many worlds. `docs/renderer-design.md` is
the design and holds its marks; this page says what lies where.

    cargo test -p 'renderer-*' && cargo clippy -p 'renderer-*' --all-targets -- -D warnings && cargo fmt --all --check
    node tools/recgate.mjs --renderer                            # no function reaches itself over what a page can grow
    cargo run --release -p renderer-js --example bench -- renderer/js/bench/*.js       # the processor time of small scripts, one a line
    cargo run -p renderer-js --example test262 -- <test262> <results> [part]...  # the standard's own tests: what ran, passed and was left out;
                                                                  # with --rests also at every rest, on forks
    node renderer/regexp/tests/chrome.mjs <chrome>                # a million patterns and their matches, as Chrome has them
    node renderer/regexp/tests/test262.mjs <chrome> <test262>     # every search test262's regular expression tests make
    node renderer/html/tests/chrome.mjs <chrome> <out.dat> ...    # Chrome's trees of files and random markup, for `--example trees`
    node renderer/idl/idl.mjs --check                             # the tables of the interfaces are what the Web IDL files say
    node renderer/idl/idl.mjs --ask <chrome>                      # which members Chrome lacks, asked anew for a new version
    node renderer/web/tests/chrome.mjs <chrome> [<case>]...       # what Chrome prints for the cases `cargo test -p renderer-web` runs
    cargo run --release -p renderer-html --example parse -- <page.html>...         # the processor time of a page's parse
    node renderer/page/tests/chrome.mjs <chrome> [<page>]...      # what Chrome prints for the pages `cargo test -p renderer-page` loads
    node renderer/locale/cldr.mjs <packages> <chrome>             # the table of the locales and the time zones, from the npm packages of CLDR and its root.xml
    node renderer/locale/tests/chrome.mjs <chrome> <numbers|dates|ranges> <file> [<count> <seed>] # what Chrome writes in formats at random; the file of NUMBERS, DATES or RANGES is what the crate's tests read
    node renderer/locale/tests/years.mjs <chrome>                 # the years of every calendar as Chrome's Temporal has them, and the tables of those that no rule gives
    node renderer/locale/collation.mjs <common>                   # the orders of texts, from `common` of core.zip of CLDR
    node renderer/locale/tests/order.mjs <chrome> <file> <count> <seed>                           # how Chrome orders texts at random; the file of ORDER is what the crate's test reads
    node renderer/layout/tests/places.mjs <chrome> <built examples/places> <page.html>,<sheet.css>...   # each element's rectangles beside Chrome's
    node renderer/layout/tests/places.mjs <chrome> --cases        # what Chrome says of the pages `cargo test -p renderer-layout` lays out
    node renderer/paint/tests/pictures.mjs <chrome> <built examples/picture> <page.html>,<sheet.css>...   # a page's picture beside Chrome's
    node renderer/paint/tests/pictures.mjs <chrome> --cases       # Chrome's pictures of the pages `cargo test -p renderer-paint` draws
    cargo run --release --example open -p renderer-page     # what a page costs before its first byte: its realm, and a fork of it

`unsafe` stands in `heap` alone; every other crate begins with `#![forbid(unsafe_code)]`. Four crates come from
outside this directory, because the zone and the host read the same with them: `cookies`, the rules of a cookie that is set; `url`,
the URL Standard's addresses, percent-encoding and forms; `unicode`, the Unicode Character Database's properties, case
mappings, normalization forms and UTS #46; and `math`, the functions of ECMAScript's Math object that give approximations, the same on
every system. `fonts`, which reads a font's bytes, and `raster`, which draws a display list, lie there too, since the window's own
drawing uses them. Their own checks beside Chrome:

    node math/tests/chrome.mjs <chrome> <file> <count> <seed>     # results of Chrome's Math, which `CASES=<file> cargo test -p math` compares
    cargo build -p url --example rows
    node url/wpt.mjs <wpt> <the rows example> <chrome>            # the web platform tests' addresses and random ones, as Chrome has them

| Crate | Holds | Uses |
|---|---|---|
| `base` | checks (`dfail!`), work (`Work`), text (`Text`), the list threads read without a lock (`Shelf`) | `math` |
| `heap` | blocks, the table, `record!`, `Ref`, `Value`, `List`, the call stack, `World` and `Root`, the trace, and `Derived`, a map of what was derived of a world's records | nothing |
| `content` | the store: names and compiled code, with the bytecode (`code.rs`) | `base`, `heap` |
| `compile` | from the text of a script to its code: lexer, parser, compiler | `base`, `content`, `heap` |
| `js` | objects, shapes, unknowns, the interpreter, ECMAScript's built-in objects | `base`, `compile`, `content`, `heap`, `math`, `regexp`, `unicode`, `wasm` |
| `wasm` | a module of WebAssembly from its bytes: the validator, and the instructions over registers that `js` runs | `base` |
| `string_domain` | texts that answer a path's questions about one string as the path did, or the proof that none does | `base`, `regexp` |
| `solver` | which worlds run next, the texts that lead them where a page's questions ask, and attacks that a page itself runs | `base`, `content`, `heap`, `html`, `js`, `page`, `regexp`, `string_domain` |
| `regexp` | a pattern's syntax and early errors, its program, and the matcher; all resumable, a match in progress a plain value | `base`, `unicode` |
| `idl` | the web's interfaces as the Web IDL files declare them, but for what Chrome lacks: written by `idl.mjs` | nothing |
| `dom` | nodes, which are objects of script, their attributes, changes to trees, and what a document remembers of them | `base`, `content`, `heap`, `idl`, `js` |
| `html` | the UTF-8 decoder, the tokenizer and the tree builder, one machine that rests anywhere in its input | `base`, `content`, `dom`, `heap`, `js` |
| `css` | style sheets: the tokenizer, the parser, the rules of a sheet and their selectors, the index of rules, and matching; the table of properties, their values and calculations, and declaration blocks; the cascade and computed styles, with the browser's own sheet; each a machine that rests | `base`, `content`, `dom`, `heap`, `js`, `math`, `url` |
| `layout` | boxes from the tree and its styles, block layout and lines of text, and where the boxes of an element are; each a machine that rests | `base`, `content`, `css`, `dom`, `heap`, `js`, `unicode` |
| `locale` | locales without a page: tags, the formats of numbers, dates, ranges, durations and lists, the years of the calendars, and the order of texts, with the tables of what CLDR and Chrome say of each locale and time zone, which `cldr.mjs` and `collation.mjs` write | `math`, `unicode` |
| `temporal` | Temporal without a page: dates, times and durations, what their texts say, their rounding, and the calendars and zones that they are of | `locale`, `math` |
| `paint` | the display list of a page's boxes, in the order of CSS 2 Appendix E, for `raster/` | `base`, `css`, `dom`, `faces`, `heap`, `layout` |
| `web` | the interfaces as a page finds them: Web IDL's functions, and the algorithm of each member that is built | `base`, `content`, `css`, `dom`, `heap`, `html`, `idl`, `js`, `layout`, `math`, `url` |
| `page` | a document that runs: its parser and its scripts in one world, and what the host does for them | `base`, `compile`, `dom`, `heap`, `html`, `js`, `web` |

A crate of its own for each part that can be tested alone.

## The shared pieces

- **Checks.** `debug_assert!` is DCHECK, `assert!` and `panic!` are CHECK, `renderer_base::dfail!` is DFAIL.
- **Work.** A machine has `step(&mut self, work: &mut Work)`. It does a piece, calls `work.charge(units)` for it by its input, and
  returns with its state complete once `work.is_done()`. It never charges by what the instance happened to have made already: what
  is derived, styles and boxes, is charged by the question that asks for it, and its making ends a turn with `work.rest()`.
- **Text.** `Text` is Latin-1 bytes or 16-bit units, always the bytes where they suffice, so equal texts are equal bytes.
- **Where a text came from.** For any range of its units a text of the page's gives runs: a place here and a length, the unknown,
  the place and the length in that unknown's text, and whether the units were made anew from those (decoded, case-mapped). Never
  which operation did it. Joining and cutting move runs and look at no unit; a text no unknown has a part in carries nothing.
  A run may have no units: another text of the unknown would have some there. How a text was put together says the same of any
  text of the unknown (`js/src/origin.rs`): what stands beside its units, and between which places it was cut,
  counted from an end or by the units that part it. A number that is such a place says so too (`js/src/measure.rs`), and what a
  page asks with the native functions of a text is said in these terms (`js/src/reads.rs`).
- **The store.** What a content names is written once and found by what it is. Its numbers depend on what other worlds stored
  first, so a number decides no order and no result that a path can see, and a park for another session writes what it names.
- **State of a path** is records and nothing else. Declare one with `record!`, make it with `mem.make`, read it with `mem.get`,
  write it with `mem.edit`. Handles are only good inside a step: whoever holds one over a rest puts it into a record that the
  world's anchor or a frame leads to, because a trace may run at any rest.

- **Names of elements and attributes** are one number, the store's with the namespace in its top three bits (`dom::QName`), so a
  name of the store stays below 2^29. The names HTML's rules ask for are known ones, and `html/src/kinds.rs` has what they have in
  common in a table by number.
- **A parser** (`html::Parser`) is a record. `Html::parse` goes on with it and says why it rests: its work is done, it wants more input,
  a script is whole, or the tree is. `Parser::write` puts text at the insertion point while a script runs.

## The bytecode, not fixed yet

One instruction is eight bytes and one unit of work (`content/src/code.rs`). It names cells of the frame by a byte, so a frame has
at most 256; what does not fit lives in an environment.

| Cell | Holds |
|---|---|
| 0 | the stack's link to the caller's frame |
| 1 | where the function goes on, while it does not run |
| 2 | the environment |
| 3 | the function |
| 4 | `this` |
| 5 on | parameters, then the other bindings, then temporaries |

- A call has the function, `this` and the arguments in cells in a row, which become the new frame's cells from 3 on. Missing
  arguments are undefined. The result goes to the cell that the caller's instruction before its resting place names.
- A binding that an inner function uses lives in an environment record, one for each scope that has such a binding, and is named by
  how many environments up it lies and its index. A hole is a binding without its first value.
- A property is named by a site, a number counted from the code's first. A thread remembers per site the shape and the cell it met
  last. Shapes are contents and hold the keys; the prototype is the object's own.
- Throws go through the code's table of handlers, inner ones first.
- An unknown is a value like any other: a handle to a record of its source and its example (`js/src/unknown.rs`). An operation
  finds it where it asks for the kind of a value that is no number, and the match over `operate::Kind` does not compile without
  it. An instruction that asks what the path has not settled rests with `Rest::Fork`, and runs again once the driver, who
  forked the world, gave each side its answer.
- A text made at run time is a row of units, or a join, a cut or a part that names others (`js/src/text.rs`). A part says which
  units of which unknown it is, so `text::runs` finds where any unit came from. A long text is laid flat by a machine before a
  unit of it is found by its index.
- What calls the page or walks what a page can grow is a machine (`js/src/machine.rs`): a frame like a function's, with a stage and
  its operands in cells, driven by the interpreter's loop. An instruction that starts one gets its result as its own.
- A function that rests in its middle, a generator or an asynchronous one, is taken off the stack into a `Row` of its cells
  (`js/src/generator.rs`), and a job of a promise is a machine that the path's list of jobs names.
- A module (`js/src/modules.rs`) is code whose first part makes its bindings and its hoisted functions and rests at `Linked`; its
  record holds what it asks for, how far it is, and its environment, and an import reads the cell of the module that exports.
  Whoever loads makes it (`new_module`), answers each of its requests with another module (`requests_of`, `answer_request`), and
  runs it (`enter_module`); `outcome` says how it ended once the jobs are done. `kept_module` and `keep_module` are the path's
  map of modules by a name the loader chooses. After each run `take_import` gives an `import()` that waits for its module, and
  `enter_import` answers it. A script that may use `import()` is entered with its address (`enter_script`).
- What is not built is refused by its name with `Rest::Gap`, at the function that needs it and not at the script's text.
- An instruction that makes a record ends with it: the interpreter may rest for a trace right behind it.

## Objects and built-in functions

- A property key is an array index or a name of the store, and a symbol is a name with its highest bit set (`property::Key`). A
  symbol a path makes is numbered by the path, so its order says nothing of other worlds.
- An object has a shape, or a map of its own once it has many keys or loses some; its elements are a list, or a map once they lie
  far apart (`js/src/property.rs`). `own`, `get`, `put`, `define` and `delete` run no code of the page: a getter, a setter or a
  proxy that is met is told to the caller, and a machine calls it.
- What an object is beyond that is its `Class` (`js/src/object.rs`), with a fixed number of cells of its own.
- A built-in function is a line of a table (`js/src/builtins/`): whose property it is, what its arguments are converted to
  before it runs, and the function, which gives its result in one step (`now`) or is a machine (`steps`). One whose result follows
  from its converted arguments alone is run on the examples of unknown ones, and gives an unknown.
- `Step` has what a machine calls the page with: `get`, `put`, `call`, `construct`, `convert`, `catch_at`. Each names the cell for
  the result and the stage that follows.
