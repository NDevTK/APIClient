/* The CONCOLIC VALUE — the atom of the forced-execution solver.
 *
 * A concolic value is NOT a binary "opaque" sentinel. It is a triple:
 *   - SOURCE identity   : where the value came from (an attacker source "location.hash", a reply field, state)
 *   - CONSTRAINT domain : what the value can be, narrowed by every predicate the flow took (accumulated elsewhere)
 *   - EXAMPLE           : a concrete value when the code pins/computes/learns one (else absent)
 *
 * It is an object of the engine's own class JS_CLASS_CONCOLIC (quickjs.h's JS_NewConcolic), which the
 * interpreter tells apart by its class. This component owns the record the value carries and composes the
 * identity, provenance and display shape of each derivation, which the interpreter asks of it through
 * JSConcolicHooks. */
#ifndef ENGINE_HOST_SOLVER_CONCOLIC_H
#define ENGINE_HOST_SOLVER_CONCOLIC_H

#include "quickjs.h"
#include "quickjs-step.h"   /* JS_LANG_TYPE_*, which the type facet names */
#include "solver/rel_op.h"   /* the four relations a bound can be stated in — see concolic_bound */
#include "solver/mint_count.h"   /* the creation-ordinal count a mark holds */

/* The solver's agent bring-up: the metrics block, then the value class in ctx's runtime. */
void concolic_init(JSContext *ctx);
/* The behaviour of JS_CLASS_CONCOLIC in `rt` (its exotic methods, [[Call]] and record layout), registered once
   per runtime before any realm of it can mint a value, by every agent whose components mint one (a
   browser-only agent included). */
void concolic_value_class_init(JSRuntime *rt);
/* THE AGENT'S HALF, UNDONE — solver/engine.h's release column. What a C static holds here for the whole agent:
   the SOURCE REGISTRY's array (whose rows are the declaring components' claims, given back at their own
   releases, which this asserts and which it NAMES the delinquent component of) and the installed @S
   substitution. The value CLASS is deliberately not among them and the release says why at the line that
   checks it. */
void concolic_free(JSContext *ctx);
/* test_forced.c's @BOUND: two spellings differing past their bound keep two shapes and two identities. */
void concolic_bound_selftest(void);

/* WHOSE UNKNOWN A ROOT IS — the fourth fact a provenance holds, and a different question from all three
 * above it. `concolic_src_c` names WHERE A CANDIDATE IS INJECTED, `concolic_root_c` names WHICH COMPONENT
 * CARRIED THE BYTES IN, `concolic_ident_c` names WHICH VALUE THIS IS. None of them answers whether anything
 * outside this engine supplied the unknown at all, and that is the question solver/endpoint.h's address class
 * turns on (`unknown` against `unknown-unproven`). Two populations are undetermined and supplied by nobody
 * outside: bytes the served document holds, and holes this engine minted.
 *
 * IT IS A FACT ABOUT THE ROOT AND NEVER ABOUT THE COMPOSITION, which is the axis to get right because the
 * composition is the one the emitted rows invite and it is wrong in BOTH directions: `fetch(cfg.url)` emits a
 * single brace with no page literal around it and is entirely the page's, while an origin concatenated onto a
 * driven orphan's argument is a page-composed string around a hole this engine minted.
 *
 * STATED AT THE MINT AND CARRIED, NEVER RE-DERIVED. A spelling test over the root (a `{orphan` prefix) is the
 * count-of-a-spelling §RUN-DON'T-MATCH forbids and would answer for whatever a later diff renames the
 * identifier to; a registry keyed by source name is engine state rather than a fact on the value, so a
 * resumed flow finds it empty and one address grades two ways in two sessions. The mint is the one place the
 * answer is known and the record is the one place it survives a park.
 *
 * `UNSTATED` IS A POSITIVE STATEMENT AND NOT A HOLE, exactly as a NULL `concolic_ident_c` is: it says NO MINT
 * ON THIS VALUE'S PROVENANCE COULD SAY. TWO PRODUCERS REACH IT and they are one fact rather than two sharing
 * a bit: a value REBUILT from a record that does not carry the statement (core/structured_clone.c's §2.7.9
 * rebuild), and a DERIVATION NONE OF WHOSE OPERANDS CARRIED A ROOT, which becomes its own root and so has
 * one with nothing behind it to speak for. In both the answer is the same: nothing anywhere has stated whose
 * this unknown is. Neither is asserted to be a non-empty population.
 * It is a member with a BIT of its own rather than the empty mask, so "nothing stated" and "no root
 * at all" stay two different answers — the mask is zero exactly when `concolic_root_c` is NULL, which
 * concolic_alloc asserts beside the `src`/`root` pair it already asserts.
 *
 * ORDER IS NOT FREE AT THE LOW END: `UNSTATED` is first so the member that PROVES NOTHING is the one a
 * reader meets first, and the count is asserted against the mask width at init. */
#define CONCOLIC_ROOT_WHOSE(X) \
    /* No mint on this value's provenance stated whose unknown it is. */ \
    X(CONCOLIC_WHOSE_UNSTATED,   "unstated") \
    /* A document, a server, an attacker or the ENVIRONMENT supplied it, from outside the bytes this \
       engine was served: an injected global the document did NOT spell, a reply field, a declared \
       attacker source, a viewport or a clock. An undetermined address rooted here reads `unknown`. */ \
    X(CONCOLIC_WHOSE_WORLD,      "world") \
    /* The bytes STAND IN THE DOCUMENT this engine was served, and the value is minted unknown anyway, \
       deliberately and correctly, so that a gate over it FORKS rather than being decided for the whole \
       run. An address composed from one reads `unknown-unproven`. */ \
    X(CONCOLIC_WHOSE_SERVED,     "served") \
    /* THIS ENGINE minted the hole so that a drive could happen at all — a driven orphan's argument or \
       receiver, which stood in no byte anywhere because it was never in any byte. Nothing is LEARNED \
       about an address composed from it, because the hole is ours. */ \
    X(CONCOLIC_WHOSE_INSTRUMENT, "instrument")

#define CONCOLIC_WHOSE_ARM(id, word) id,
typedef enum { CONCOLIC_ROOT_WHOSE(CONCOLIC_WHOSE_ARM) CONCOLIC_WHOSE_COUNT } ConcolicRootWhose;
#undef CONCOLIC_WHOSE_ARM

/* A PROPERTY OVER A VALUE'S WHOLE ROOT SET — the two quantifiers, published because a root MAY NAME A SET and
 * the walk that makes that exact (`root_member`) and the one speller that unions it (`derived_root_join`) are
 * both static to solver/concolic.c. No sound form of the question is spellable from outside this file: a
 * consumer recovering the members by parsing the joined string is the matching §RUN-DON'T-MATCH forbids.
 *
 * TWO AND NOT ONE, because a claim and its negation are not each other's complement over a SET. `_any` is the
 * DISJUNCTION — one world root is enough to class an address `unknown` however many instrument roots stand
 * beside it, since the address rests on something supplied from outside. `_all` is the UNIVERSAL, which is what a
 * consumer refusing a claim needs: an address EVERY one of whose roots this engine minted rests on nothing
 * anybody supplied. A value whose roots are mixed answers 1 to `_any` and 0 to `_all` for the same `whose`,
 * and that is a third state rather than a tie to break here — the consumer decides, because what to do about
 * a half-ours address is a question about a report and not about a value.
 *
 * BOTH ANSWER 0 FOR A NON-CONCOLIC AND FOR A CONCOLIC WITH NO ROOT, which is the same positive statement
 * `concolic_root_c`'s NULL makes: these bytes entered through nothing this engine minted as a source, so no
 * root has any property. `_all` is therefore NOT vacuously true on the empty set — a vacuous 1 there would
 * answer "every root is this engine's own" for a value that has no root, which is the strongest possible
 * claim made from no evidence.
 *
 * Side-effect-free and allocation-free. */
int         concolic_root_whose_any(JSValueConst v, ConcolicRootWhose whose);
int         concolic_root_whose_all(JSValueConst v, ConcolicRootWhose whose);
/* The universal over a value's root members for a property the caller owns: 1 when `member` answers 1 for every
   member (a slice `p`/`n` of the root, not terminated), 0 for a value with no root, as `_all` answers. */
int         concolic_root_every(JSValueConst v, int (*member)(const char *p, size_t n));
/* The existential: 1 when `member` answers 1 for some member, 0 for a value with no root. */
int         concolic_root_some(JSValueConst v, int (*member)(const char *p, size_t n));

/* Mint a concolic value AT A SOURCE — the root of a derivation, where an unknown enters the program. `shape`
   is the @H/@S display form ("{location.hash}", "/api/{region}"); a DECLARED source's shape is its provenance
   in braces and concolic_source_wrap asserts that, so a component spells the pair from ONE token of its own
   (core/frame/location.h) and never two literals; `src` is the PROVENANCE (may equal shape), which is
   also this value's IDENTITY because nothing derived it AND its DELIVERY ROOT because a source read is where
   the bytes entered; `example` (consumed) is the concrete example or
   JS_UNDEFINED when none is known yet. Returns a new owned JSValue. A value produced BY an operation over an
   unknown is not minted here — the operator's own hook composes its identity from its operands.
   `whose` SAYS WHOSE UNKNOWN THIS IS (see ConcolicRootWhose) and is REQUIRED rather than defaulted,
   which is the whole of why it is a parameter and not a second door beside this one. Every caller knows
   the answer — a component reading its own member knows whether it read the environment, the served
   markup or a hole this engine minted — and a door that MEANT one of them by default would put a future
   instrument mint on §What-the-tool-produces' bar for forgetting, with nothing anywhere to say so. The
   compiler asking every caller is what makes that state unspellable rather than merely unlikely.
   IT IS EVALUATED PAST THE TWO ARMS THAT ANSWER A NON-CONCOLIC. A pin and an @S candidate re-fire each
   return a bare primitive with nowhere for a mark to live, so a caller stamping the fact AFTER this call
   would lose it for exactly that population and silently; stating it here puts the write past both
   returns, which is the same reason `src_self` is written by this mint and not by its callers. */
/* `types` is the set of ECMAScript language types (CONCOLIC_TYF_* bits) the value takes in every world, as the
   source's declaration fixes it: a Web IDL attribute's type through core/idl_lang_types.h, or the type an
   ECMAScript algorithm returns. Required for `whose`'s reason, since an unstated type keeps an arm no world
   takes at every equality and typeof test. CONCOLIC_TYF_ALL is the statement that nothing fixes one, and is
   refused for a world source holding a primitive example. The example is asserted to be of a stated type. */
JSValue concolic_new(JSContext *ctx, const char *shape, const char *src, ConcolicRootWhose whose,
                     unsigned types, JSValue example);
/* concolic_new for a value whose delivery root is not its own identity: a value that crossed §2.7
   StructuredSerialize as data and is rebuilt with the shape, source, root and identity (`ident`, NULL for a value
   this engine could not name) it was written with, so the receiving realm's sink names the source an attacker
   delivers at (the sender's). A source read is rebuilt as that read; any other value as the derivation its
   identity names, never as a read of its source. */
JSValue concolic_new_rooted(JSContext *ctx, const char *shape, const char *src, const char *root,
                            const char *ident, ConcolicRootWhose whose, unsigned types, JSValue example);

/* State that every reply could only make `v` a value ECMAScript §25.5.2.1 ParseJSON ( text ) produces: a
   String, Number, Boolean, null, or an object an Array or Object literal defines, whose own keys are Strings.
   A reader whose value is the reply's content says it of its own mint (a body's text() or json(), an
   XMLHttpRequest's text or json response, JSON.parse with no callable reviver). Its members carry the fact,
   and a Symbol-keyed read of one is answered by its type's intrinsic chain. `v` must be a concolic. */
void concolic_mark_json_value(JSValueConst v);
/* Whether `v` is an unknown concolic_mark_json_value or a member read off one marked. */
bool concolic_is_json_value(JSValueConst v);

/* Predicates + accessors — the ONLY concolic test is this domain-carrying one (never a binary know-nothing). */
int         concolic_is(JSValueConst v);              /* 1 iff v is a concolic value */
const char *concolic_shape_c(JSValueConst v);         /* display shape (NULL if not concolic) */
/* The name of the member read the unknown `v` is, or is computed from alone: `id` for `state.user.id`, for `String(m.id)`
   and for a byte of its encoding. NULL where it is no member's, or an array's item's. Borrowed. */
const char *concolic_read_name_c(JSValueConst v);
/* The spelling of that read, up to its name; NULL for no member's. Borrowed. */
const char *concolic_read_c(JSValueConst v);
/* Why a value's identity is absent: the kind of the operand no name source named, recorded on the value at its
   mint and carried to every value composed from it. */
typedef enum ConcolicNameless {
    CONCOLIC_NAMED,
    CONCOLIC_NAMELESS_SYMBOL,        /* a Symbol neither well-known nor registered: a page's `Symbol("x")` */
    CONCOLIC_NAMELESS_NO_COMPOSER,   /* an object of a class JS_CreationName composes no site for */
    CONCOLIC_NAMELESS_UNBUILT,       /* a RegExp its constructor has not yet attached to its pattern */
    CONCOLIC_NAMELESS_NO_ORDINAL,    /* an object made where no creation ordinal is minted */
    CONCOLIC_NAMELESS_UNSPELLED,     /* a primitive §7.1.19 ToString did not spell */
    CONCOLIC_NAMELESS_UNNOTED,       /* a mint handed no identity that no operand explains */
} ConcolicNameless;
/* `v`'s reason, and the creation-name class tag of the operand where one composes (static, else NULL). `v` is a
   concolic whose identity is absent. */
ConcolicNameless concolic_nameless(JSValueConst v, const char **tag);
/* That operand's class, "class N (Name)" or "a primitive", written into `buf` and returned, for a DFAIL's text. */
const char *concolic_nameless_class(JSContext *ctx, JSValueConst v, char *buf, size_t size);
/* `v`'s whole spelling, malloc'd: a §13.15.3 concatenation's is its operands' spellings in order, of which its
   display shape is a bounded name; every other value's is its display shape. `*mask` receives a malloc'd mask of
   as many bytes, 1 inside a hole and 0 for a byte the page's own string contributed; every non-concatenation's
   whole spelling is one hole, operators and joint separators included. A consumer that parses page syntax (a
   URL's `?`, `&`, `=` and `/`) reads the 0 bytes only. It costs the spelled length, which over operands shared
   by reference expands each use; consumers that need only the bytes before the first hole read
   concolic_page_prefix. NULL, and a NULL mask, for a value that is not concolic. */
char *concolic_shape_spell(JSValueConst v, unsigned char **mask);
/* The page's own bytes of `v`'s spelling before its first hole, malloc'd, their count in `*n`: none for a value
   whose whole spelling is one hole. The cost is the kept operands' depth plus those bytes. */
char *concolic_page_prefix(JSValueConst v, size_t *n);
/* The identity of the unknown whose hole is exactly the bytes `[start, end)` of `v`'s spelling: a
   concatenation's hole by the reference it keeps to the unknown spelled there, any other value's whole shape by
   its own identity. NULL where those bytes are no one hole, or the unknown there has no identity. Borrowed. */
const char *concolic_hole_ident(JSValueConst v, size_t start, size_t end);
/* The delivery root (concolic_root_c's spelling, a set where several) of the unknowns whose holes meet the bytes
   `[start, end)` of `v`'s spelling, malloc'd: a concatenation's by the references it keeps, any other
   value's whole shape by its own root. NULL where no unknown there entered through a minted source. */
char *concolic_shape_root(JSValueConst v, size_t start, size_t end);
const char *concolic_src_c(JSValueConst v);           /* INJECTION IDENTITY: which source (NULL if not concolic) */

/* THE DELIVERY ROOT — WHICH SOURCE'S COMPONENT PHYSICALLY CARRIED THESE BYTES IN, and the third fact this
 * record holds, because `src` was answering it and answering it WRONG.
 *
 * `src` is where an @S candidate is INJECTED, and a derivation is entitled to mint a new one: a field read of
 * an unknown object is an independently attacker-controlled datum, so concolic_exotic_get names `{state}.admin`
 * and a candidate substitutes exactly there. `root` is where the bytes ENTERED THE PROGRAM, and a derivation
 * can never change that: slicing a fragment does not stop it being the victim's own URL fragment.
 *
 * ONE FIELD ANSWERED BOTH, AND THE REPORT IT PRODUCED WAS FALSE IN THE WORST DIRECTION. A page doing
 * `eval("var t='" + location.hash.slice(1) + "';")` was fired by this engine on real Chrome at
 * `http://127.0.0.1:8781/#';W//` — one navigation, the one actually performed — and the popup's
 * reproduction envelope said "the engine declares no browser delivery for this source — ... there is no
 * navigation that reproduces it". `.slice` is a field read of the concolic, so concolic_exotic_get minted
 * `{location.hash}.slice`, the call minted `{location.hash}.slice()`, and the source registry — an exact
 * strcmp over the declared rows — matched neither. The consumer was right to read absence as a statement
 * (that is what a consumer owes a producer); the
 * producer had lost the fact.
 * IT ALSO DECIDED WHAT THE SEARCH DELIVERS, which is the half that is not a reporting bug: concolic_deliver
 * looks the encode set up too, so a breakout injected at a DERIVED identity was handed to the page RAW —
 * exactly the false-PoC generator the delivery declaration was introduced to end (see the declaration below),
 * re-created for every `location.hash.slice(1)` in the world.
 *
 * NEVER CHANGED AND NEVER INVENTED BY A DERIVATION, including the two that mint a new `src` — what a
 * derivation over SEVERAL operands does instead is UNION theirs, because bytes that arrived through two
 * components entered through two, and a root that named one of them would state that source's percent-encode
 * set and address component as the whole constraint on the pair. So a root may name a SET; root_member is the
 * walk, derived_root_join is the one speller, and a single-operand derivation composes to that operand's own
 * root byte for byte, which is why every currently-correct value is unmoved. NULL exactly when
 * `concolic_src_c` is NULL (concolic_alloc asserts the two are present together), and NULL means these bytes
 * entered through nothing this engine minted as a source — a positive statement, never a hole to fill. */
const char *concolic_root_c(JSValueConst v);

/* IDENTITY — WHICH VALUE THIS IS, and a different question from `concolic_src_c`'s WHERE IT IS INJECTED and
 * from `concolic_root_c`'s WHERE IT CAME FROM.
 *
 * Identity is COMPOSED at every derivation, because it is what the per-flow path constraint is keyed by and
 * a key must name the value a branch TESTS.
 * One field answered both for a long time, and the consequence was silent and in the one direction §Solver-half
 * forbids: `x`, `x*2`, `x < 700` and `x < 300` shared a provenance, so a flow's record of any of them DECIDED
 * the rest and feasible-refinement pruned arms nothing contradicts. A pruned arm emits nothing, so no gate
 * could ever see it.
 * NULL means this engine cannot spell the value exactly (a PAGE-CREATED object or symbol — an intrinsic is
 * named by the realm slot it occupies, see literal_ident — or a property name that would not convert). That is
 * a POSITIVE statement — never decide from it, keep both arms — and it is why absence is safe here while a
 * wrong identity is not. */
const char *concolic_ident_c(JSValueConst v);

/* THE PREDICATE A BRANCH OVER THIS VALUE IS ASKING ABOUT — a SECOND name, and a different question from the
 * identity above, which is why it is a second accessor rather than a refinement of one.
 *
 * `concolic_ident_c` names THIS VALUE and is what a DERIVATION composes from. This names the value whose truth
 * this one's truth is a function of, and is what the per-flow path constraint is keyed by. For everything that
 * is not a negation the two are the SAME string, and that is not a fallback filling a hole: a value IS the
 * predicate a branch over it tests. They part company at exactly one operator. `!p` is a new VALUE (a program
 * holds it, concatenates it, passes it — so `"" + !p` must not compose to `"" + p`'s key) and it is not a new
 * PREDICATE: `if (!p)` asks what `if (p)` asks, with the arms swapped, because §7.1.2 ToBoolean stands between
 * the value and the branch in both spellings alike. Giving the negation its own constraint key would make one
 * flow fork TWICE over one gate and then stand on two arms that contradict each other — sound, since it only
 * over-explores, and a real loss of the feasible-refinement that makes forced multi-path execution tractable.
 * So the polarity rides the ARM and never the key, and `concolic_branch_neg` is the half that carries it: 0 =
 * this value IS that predicate, 1 = its complement. `!!x`, `Boolean(x)` and `x` therefore reach ONE entry.
 * NULL/0 for an operand this engine cannot spell — no key, no polarity, both arms kept, which is the same
 * positive statement `concolic_ident_c`'s NULL makes. */
const char *concolic_branch_ident_c(JSValueConst v);
int         concolic_branch_neg(JSValueConst v);

/* THE ONE ENCODING every identity and every constraint key is written in — a TAG plus FIELDS, each written as
   `<byte length>:<bytes>`. Two different (tag, fields) sequences can never write the same string, so a
   collision is impossible BY CONSTRUCTION rather than detected: no field's contents can spell another field's
   boundary, and the length is measured and written by the same two lines so no buffer can truncate. Returns a
   heap string the caller frees, or NULL when any field is absent (the composition is then absent too).
   decide.c builds its constraint keys with this, which is why the solver has ONE speller and not three. */
char       *concolic_ident_compose(const char *tag, const char *const *fields, int n);
JSValue     concolic_example(JSContext *ctx, JSValueConst v);   /* the concrete example (dup'd) or JS_UNDEFINED */
/* 1 when `v` has bytes this flow may compute with — an example it holds (HELD) or a value it determined
   (DETERMINED), either of which may be `undefined` — and 0 otherwise, including for a value that is not a
   concolic. Side-effect-free.
   Named residual. Not covered: the browser components' own example reads (fetch's address, XHR, the DOM
   members) besides idl_args.c's numeric conversion and url.c's operands still test the example for
   `undefined`. Next diff builds: each component asking this, or concolic_example_string for a string
   operand, before running its algorithm on the example. Absence shows as: a component's result over an
   operand whose example is `undefined` carrying no example, where §7.1.19 or §7.1.4 over `undefined` would
   have computed one. */
int         concolic_example_present(JSValueConst v);
/* §7.1.19 ToString of the example the concolic `v` holds — the bytes a DOMString or USVString operand
   converts to — when it holds one whose ToString runs no page code (a primitive other than a Symbol), and
   JS_UNDEFINED otherwise. A new reference the caller frees. Asserts `v` is a concolic. */
JSValue     concolic_example_string(JSContext *ctx, JSValueConst v);
/* States that a freshly derived unknown is a String in every world: a derivation whose algorithm returns a
   string type, such as a body's text(). A source states its type at its mint (concolic_new). Once per value; a
   non-concolic `v` (a candidate re-fire's bytes) is left alone. */
void        concolic_state_string(JSValueConst v);
/* Whether `v` is an unknown whose stated type set is exactly String, so a runtime type test over it (a
   §3.2.25 union arm) has one answer in every world. Side-effect-free. */
int         concolic_type_is_string(JSValueConst v);
/* Whether the unknown `v` is a String whose length facet proves it non-empty in every world, so §7.1.2
   ToBoolean ( argument ) answers true without a fork. Side-effect-free; asserts `v` is a concolic. */
int         concolic_string_nonempty(JSValueConst v);
/* The CONCOLIC_TYF_* types the unknown `v` may take in the running flow: its stated type set narrowed by its
   type facet, CONCOLIC_TYF_ALL for one neither states. Side-effect-free; asserts `v` is a concolic. */
unsigned    concolic_operand_types(JSValueConst v);
/* States the type set (CONCOLIC_TYF_* bits) a component's algorithm fixes for `v`, an unknown it just derived
   (concolic_builtin_hook, concolic_new_derived), as concolic_new's `types` does for a mint: Web IDL's numeric
   conversions answer a Number. Once per value; a derivation a pin answered with a concrete value states nothing.
   The macro passes the caller's site to the checks. */
#define concolic_type_fix(v, types) concolic_type_fix_at((v), (types), __FILE__, __LINE__)
void        concolic_type_fix_at(JSValueConst v, unsigned types, const char *file, int line);

/* WHY THAT ANSWER IS NOT ENOUGH, AND WHAT THE READ BELOW IS FOR. `concolic_example` spends JS_UNDEFINED on
 * FOUR distinct facts, and its callers each wrote down their own account of which one they were acting on
 * because there was no way to ask — so the accounts disagree, and the ones that are wrong are wrong in
 * different directions. The four:
 *   - the value carries no example at all, which is what genuinely external input and server-injected absent
 *     state look like by design and is the state that keeps BOTH arms of every branch;
 *   - the value carries one and THIS FLOW'S OWN ARM proved it wrong, so the run holds POSITIVE evidence the
 *     bytes are not what a real session sees, plus whatever exclusion, interval or predicate the gate that
 *     contradicted it recorded;
 *   - this flow's own equality DETERMINED the value and determined it to be `undefined` or a value that
 *     coerces to one — `x === undefined` is among the commonest gates a bundle writes, `concolic_pin` records
 *     it as CONCOLIC_LIT_UNDEFINED and `pin_of`'s own banner is explicit that "a source pinned to undefined
 *     must answer undefined, not 'unpinned'". That sentinel is kept one layer down and spent one layer up:
 *     the pin arrives here as JS_UNDEFINED, and every reader of this accessor takes JS_UNDEFINED for an
 *     absence. The STRONGEST determination this engine can make and the weakest thing it can say about a
 *     value report as one answer;
 *   - the operand is not a concolic at all.
 * §@H divides those by whether a VALUE WAS DETERMINED, and §A-SHAPE-STATES-TWO-FACTS by whether a DOMAIN was,
 * so collapsing them is a wrong report rather than a partial one: a determined value renders as a bare shape,
 * and a shape whose gate narrowed nothing renders the same way.
 *
 * IT IS DERIVED FROM THE ONE DECISION `concolic_example` ITSELF SWITCHES ON and is never a second reading of
 * the chain, so the two cannot answer differently about one value and no assert is needed to say so — which
 * is also why this takes no JSContext: it mints nothing, allocates nothing and is side-effect-free, so it may
 * stand in a DCHECK condition.
 *
 * WHAT A CALLER OWES EACH ANSWER. DETERMINED is a PROOF and may be acted on; HELD is an OBSERVATION; NONE and
 * CONTRADICTED are the two states in which this flow has no bytes to show, and they are NOT interchangeable —
 * NONE says nothing was ever computed, while CONTRADICTED says a gate on this very path disproved what was.
 * Reading either as a value is §@H's invention; reading DETERMINED as an absence is its mirror, and the
 * under-claim is the direction nobody discovers by acting on it. */
typedef enum {
    CONCOLIC_EX_NONE = 0,       /* no example, or the operand is not a concolic — both arms stay open */
    CONCOLIC_EX_HELD,           /* an example this flow has not contradicted, or its source's proposal */
    CONCOLIC_EX_DETERMINED,     /* concretize-on-pin: this flow's own equality proved the value */
    CONCOLIC_EX_CONTRADICTED    /* an example THIS path's own arm proved wrong */
} ConcolicExState;
ConcolicExState concolic_example_state(JSValueConst v);
/* 1 when `v` is a source's own read whose HELD example is the proposal this path's string domain filed for it
   (concolic_propose_step): bytes this engine chose, not ones the session observed. */
int concolic_example_proposed(JSValueConst v);
/* Gives a freshly minted source the example `undefined`, held: what this session's own read of it answers
   (absent.c's miss, §10.1.8.1 OrdinaryGet step 2.b). Every derivation then computes from it as from any held
   example. Asserts `v` is a concolic holding no example yet. */
void concolic_hold_undefined(JSValueConst v);
void        concolic_set_example(JSContext *ctx, JSValueConst v, JSValue example);   /* attach/replace (consumes example) */

/* WHAT THIS FLOW HAS *PROVED* THIS VALUE IS — CONCRETIZE-ON-PIN, asked of a VALUE and answered in BYTES.
 *
 * IT IS NOT THE EXAMPLE ABOVE AND THE SUBSTITUTION IS FORBIDDEN IN ONE DIRECTION. An example is what a
 * document or a server SUPPLIED, and §Solver-half is explicit that a loaded value "must NOT concretize the
 * gate"; this is what the flow's OWN predicate determined — `parsed.theme === 'dark'` taken true — which is a
 * fact the run established rather than one it read. §@H draws that line by whether a VALUE was determined, and
 * this is the determined side of it.
 * The direction: an example may not become a pin (a loaded `features.admin:false` answering a gate deletes the
 * admin endpoint's world), while a pin answering the example is what concolic_example does — the value stays
 * concolic, later branches still fork, and only the bytes the page's own concatenation computes change.
 *
 * WHY A CALLER MAY NOT SPELL THE KEY ITSELF, which is the whole reason this is value-keyed. A pin is stored
 * under `src`, and `src` is the INJECTION identity: a derivation inherits its first unknown operand's, so
 * `concolic_pin_bytes` over `'x-' + cfg.theme` keyed by hand would hand back `cfg.theme`'s pinned bytes as if
 * they were the concatenation's — a WRONG value where the absence of one merely leaves a caller where it was.
 * The record knows which of the two it is and a caller holding only a JSValue cannot, so the question is asked
 * of the value and the key is never exposed.
 *
 * WHY BYTES, WHERE THE IN-FILE READS ANSWER A JSValue. Those answer a VALUE: two of them are re-mints (a READ
 * of a source returns the pinned value) and the third is the example accessor, whose result an operator is
 * about to run §13.15.3 over — so each must be of the pinned value's TYPE and a caller handed bytes would
 * have to decide what they mean. This is asked by a consumer whose slot is a STRING by definition — DOM §4.9 "Interface
 * Element"'s attribute value, which `setAttribute` reaches through a Web IDL DOMString conversion — so the
 * §7.1.19 ToString of the pinned value IS the answer rather than a lossy rendering of it, and the store
 * already holds exactly that (literal_tok spells its token as the operand's ToString, and concolic_pin refuses
 * every kind that spelling could not round-trip). A consumer whose slot is NOT a string wants the JSValue
 * read and must not use this.
 * Where no source pin names the value, the answer is the ToString a holding engine test filed under its
 * identity (concolic_pin_tostring): the same slot's bytes, whatever the value's type or derivation.
 *
 * NULL is the positive statement that this flow has determined nothing about this value — not concolic, or
 * neither a pin under a `src` that names it nor a ToString under its identity — and never a failure. A caller
 * reads it as `the bytes I already have are all there is`, which for the cascade is the crash that says so.
 * BORROWED from the flow's constraint chain: valid until this flow pins again, is reset, or is switched away
 * from, none of which a caller running no page code can reach. */
const char *concolic_pin_bytes(JSValueConst v);

/* WHETHER THIS FLOW HAS DETERMINED A SOURCE, ASKED BY ITS PATH — the sibling above answered of a VALUE and a
 * caller holding only a source path had no way to ask at all.
 * THE TWO ARE NOT INTERCHANGEABLE AND THE DIFFERENCE IS WHOSE PRECONDITION IS BEING MET. `concolic_pin_bytes`
 * requires the value's own `src` to NAME it (`src_self`), so it answers NONE for a derived value whose record
 * legitimately carries its operand's `src` — which is correct for a caller that wants THIS value's bytes. A
 * caller at a BRANCH holds the comparison's result, not the subject, and `concolic_cmp` hands it the subject's
 * SOURCE PATH; asking the comparison for its own pin would answer about the wrong value, and asking it to be
 * `src_self` would exclude every ordinary `x === 'v'` there is.
 * IT ANSWERS ABOUT THE FLOW'S CONSTRAINT AND NOTHING ELSE. 1 means this flow's own equality pinned that path;
 * 0 is the positive statement that it has not, and is also the answer for a NULL path — a value with no
 * injection identity has nothing to be pinned under, so there is no third state to report.
 * SIDE-EFFECT-FREE AND ALLOCATION-FREE, so it may stand in a DCHECK condition and inside a branch hook, which
 * is where its first caller is. Its answer is valid until this flow pins again, is reset or is switched away
 * from — the same bound the sibling states, and for the same reason: both read one borrowed chain. */
int concolic_src_pinned(const char *src);

/* …AND WHETHER THE ONE MINT WILL ANSWER A PLAIN VALUE FOR IT RATHER THAN AN UNKNOWN. That is the question a
 * CONSUMER of `concolic_new` asks, neither sibling above answers it, and a consumer that asserted its NEGATION
 * aborted every dev run that rebuilt a determined source.
 * In an exploring host `concolic_new` has two arms that answer a non-concolic, both determinations (a host
 * that does not explore answers every source plainly). This flow PINNED the source: the value is what its own
 * equality proved (CONCRETIZE-ON-PIN; test_forced.c's `pin_kind_selftest` CHECKs the read-back's TYPE for
 * `undefined`, a number, a string, and a kind the store REFUSES, which stays concolic). Or an @S candidate is
 * substituting at it, so the value is the attacker's bytes, which is the whole of a candidate re-fire. The
 * example is FREED on both arms, so a value that comes back plain stands for the determination and never for
 * an example some other flow wrote.
 * IT IS THE DISJUNCTION ON PURPOSE AND THE NAME SAYS WHICH QUESTION IT ANSWERS. A caller that must tell a pin
 * from a substitution asks the two facts separately; a caller deciding whether a plain value is LEGITIMATE
 * here wants this one, and composing it at the call site would be a second copy of a rule that is free to
 * grow a third arm -- which is why it lives beside the arms instead.
 * THE MINT ASSERTS THE EQUIVALENCE rather than this sentence claiming it, so a route added later that answers
 * a plain value without a determination fires at `concolic_new` and not at whichever consumer read it next.
 * SIDE-EFFECT-FREE AND ALLOCATION-FREE, so it may stand in a DCHECK condition, and with the same bound as the
 * siblings: valid until this flow pins again, is reset, or is switched away from. */
int concolic_src_determined(const char *src);
/* Does the running flow answer a read of the source `src` with a delivery: an @S candidate's bytes, a witness
   verification's unknown whose example is the delivered bytes, a further delivery or a gate? A read so answered
   is not the observed address, whatever its example. Side-effect-free, with concolic_src_determined's bound. */
int concolic_src_delivering(const char *src);

/* INSTALL THE WHOLE HOOK SET. It exists because the set was written out as a struct literal at each entry —
   main.c and test_forced.c — and the two DRIFTED: the fixture harness installed three of the ten, so every
   targeted test in this repo ran against a weaker engine than the one that ships, and a relational compare on a
   concolic reached the ToNumber boundary's DCHECK instead of the .rel hook that answers it. A capability the
   solver owns is declared once BY the solver; an entry asks for it, it does not enumerate it. */
/* THE VALUE SEMANTICS of a concolic — how it adds, compares, coerces and reports its type. Install this in ANY
   host where a concolic can be reached: without it every operator falls through to the ordinary-object path
   and the first coercion throws "toPrimitive" out of an expression the page never wrote. */
void concolic_install_hooks(void);
/* Installs the table every runtime starts from: the members of quickjs.h's JS_CONCOLIC_REQUIRED (Math.random's
   path-derived generator and the visitor's clock) and no value semantics, so no value is unknown. Each host calls
   it before its first realm; concolic_install_hooks replaces it, and concolic_free returns to it. */
void concolic_install_required(void);
/* IS THIS HOST EXPLORING? Where concolic values COME FROM — a different decision from what they DO. A global
   that was never set becomes unknown server-injected input rather than a ReferenceError, and a browser value
   an attacker controls becomes a source rather than the plain value the spec computes. A conformance host
   wants the spec's answers and declines this; it still gets the value semantics above. Install after
   concolic_install_hooks — AND BEFORE THE AGENT'S FIRST REALM, which core/realm.c asserts. A per-realm
   intrinsic that mints through concolic_source_wrap freezes whatever answer is standing when the realm is
   built, so a host that installs this after platform_agent_init has a realm whose environment members are
   bare-concrete for the whole session and fork at none of their gates. */
void concolic_install_source_overlay(void);
/* …AND THE OTHER ANSWER, WHICH IS A STATEMENT AND NOT A SILENCE. A conformance host declares this instead, so
   that "nobody has decided yet" is a THIRD state a seam can crash on rather than a boolean's zero. Same
   position: before the agent's first realm. */
void concolic_declare_browser_only(void);
/* WHETHER EITHER OF THE TWO ABOVE HAS BEEN SAID. For the one caller that must refuse to proceed without an
   answer rather than take one — core/realm.c's realm_install_intrinsics, which is the moment a per-realm mint
   becomes permanent. */
int concolic_source_overlay_declared(void);
/* …AND THE SAME QUESTION, ASKED. A component that mints a source of its OWN — one that is not an attacker
   delivery, so concolic_source_wrap's registry and its read counter would both be a wrong answer about it —
   still owes the gate above, because a conformance host must get the spec's value and not an unknown. This is
   that gate as a predicate, so the decision lives in one place rather than being re-derived from whether some
   hook happens to be installed. */
int concolic_is_exploring(void);

/* THE PREDICATE AN ENUMERATION OF AN UNKNOWN KEY SET FORKS ON — one question, one speller, asked by the
 * CONSUMER because this class's own internal method cannot ask it and cannot answer it either.
 *
 * WHY THE FORK IS NOT AT [[OwnPropertyKeys]], WHICH IS A FACT ABOUT THE RETURN TYPE AND NOT A GAP IN THIS
 * FILE. ECMAScript §10.1.11 [[OwnPropertyKeys]] ( ) "takes no arguments and returns a normal completion
 * containing a List of property keys", and §6.1.7 The Object Type says what may be in that List: "A property
 * key is either a String or a Symbol." §6.1.7.3 Invariants of the Essential Internal Methods states the same
 * thing as a requirement on this method's own answer — "Each element of the returned List must be a property
 * key". THE ARM IS STILL EXPRESSIBLE AND THAT IS NOT WHY THE FORK MOVED — an earlier statement of this rule
 * said a member of unknown NAME had no representation in the returned List in any arrangement of it, and that
 * was wrong: an unknown key in this engine DENOTES a real String, its own shape (concolic_key_name_hook), which
 * is what makes `o[x] = 1` then `o[x]` find one slot, so a member named that way is an ordinary String key and
 * §6.1.7.3 is satisfied outright. What the internal method genuinely cannot do is FORK: it is reached from
 * inside a C activation with no flow base under it, so there is no resume point to snapshot a sibling at, and a
 * fork with no resume point is not a fork. That is the whole of why the question is asked at the CONSUMER —
 * a step machine's request has a suspension point and this method has none.
 *
 * THE TWO ARMS, AND WHY NEITHER OF THEM IS A DEFAULT. Arm 0 is the world in which the record holds no own
 * member this run can name — the empty List, which is a real world (the payload was `{}`) and is the world a
 * program branching on `Object.keys(x).length === 0` needs to have run. Arm 1 is the world in which it holds
 * one, and it is PERFORMED by concolic_own_key_mint below rather than answered here. The empty List is a wrong
 * answer only when it is stated as a FACT; as an arm this flow decided and recorded, it is the honest half of a
 * fork.
 *
 * SO THE CONSUMER ASKS AND THIS CLASS READS THE ANSWER BACK, over ONE key. Returns a predicate value to hand
 * to the seam that has a resume point — a step machine's `step_tobool_run` (quickjs-step.h), which is the
 * BRANCH seam and therefore keys by this value's own identity, which is the key `decide_value_arm` reads back
 * here; never the OUTCOME seam, which keys by (operand, operation, completion) and would file the same
 * question under a second name. JS_UNINITIALIZED when this enumeration has no question in it — an ordinary
 * object, or a record whose EXAMPLE holds the answer, whose own key set is an observation and not an unknown.
 * It carries no
 * `src` and no `root` for concolic_new_conj's reason exactly: it is a boolean this engine COMPUTED and it pins
 * nothing. It carries no EXAMPLE either, which is the same positive statement — nothing this run observed says
 * which arm is real, so both are explored and neither is marked forced. */
JSValue concolic_own_keys_pred(JSContext *ctx, JSValueConst record);

/* THE PREDICATE'S TRUE ARM, PERFORMED — JSConcolicHooks.own_key_mint, which states the contract. The record's
 * `n`-th unknown own member becomes an ORDINARY SLOT on it: the name is the shape of a derivation composed over
 * the record's own identity and `n` through concolic_new_derived — the one derivation speller, so nothing here
 * invents a name and nothing spells a second one — and the value is what concolic_exotic_get answers for that
 * name, so the member reads exactly as any other member of the record does and an @S candidate substituted for
 * it lands through the same door.
 *
 * WHY A SLOT AND NOT A KEY HANDED TO THE ENUMERATION. A slot is in the ordinary key walk, so §10.1.11's List
 * carries it with no consumer changed at all — §20.1.2.11.1 GetOwnPropertyKeys ( value, type )'s String/Symbol
 * filter classifies it correctly because it IS a String, and the enumerable-key cursor's per-key
 * [[GetOwnProperty]] re-check finds it rather than dropping it as gone between the snapshot and the read.
 * A slot is also what makes the arm PER-FLOW: an ordinary property creation is what the COW delta captures, so
 * the sibling that took the empty arm never sees the member.
 *
 * STRING AND NOT SYMBOL IS THE CHANNEL'S OWN RULE, not a coin toss over §6.1.7's two kinds: these records stand
 * for a server writing a record of fields into the page, and JS_AtomIsPublishedName states that a Symbol is not
 * on that channel.
 *
 * IDEMPOTENT IN `n`: the name is a function of the record and `n` alone, so a second enumeration in the same
 * flow replays the same answers and re-materialises the same members rather than growing the record. Returns 1
 * when the member is on the record, 0 when `record` is not one of this class's, -1 having thrown. */
int concolic_own_key_mint(JSContext *ctx, JSValueConst record, int n);

/* THE ONE SEAM a browser component hands a computed value through to become an attacker SOURCE. Returns
   `computed` unchanged where no source overlay is installed, and a concolic carrying it as the EXAMPLE where
   one is. `computed` is consumed either way. */
/* `types` is concolic_new's: the language types the member's declaration fixes. */
JSValue concolic_source_wrap(JSContext *ctx, const char *shape, const char *src, unsigned types, JSValue computed);
/* The seam's other half, asked by a component's reading machine before a read of declared sources `srcs`: 1 when
   the read must first rest so the solver can take a snapshot standing before it (solver/source_cut.h); the
   machine then returns JS_STEP_YIELD and asks again when re-entered, an entry that continues the step it rested
   in (JS_FlowStepReask, declared here) so the rest retires no work. 0 where no source overlay explores. */
int concolic_source_cut_due(const char *const *srcs, int n);

/* A VALUE THAT IS A JOINT FUNCTION OF SEVERAL SOURCES — ONE concolic, ONE identity, a domain over the SET.
 *
 * WHAT REACHES THIS. A `width: auto` box with a real border has a used content width of `containing block −
 * margins − paddings − snapped borders`, and css-values §6 snaps that border to a whole number of DEVICE
 * PIXELS: the number is a joint function of the initial containing block and of the device pixel ratio, and a
 * page comparing it against 700 is branching on the pair. `100vmin` is the same shape in one token (both
 * viewport axes are operands of §6.1.2.2's smaller-of), and three facts already meet where the two combine.
 * Neither operand's identity can answer for the result: keeping the first reports a narrowing over the ICB the
 * page never made, and keeping the largest, or the one that won a `max`, reports a dependence that reverses at
 * another viewport.
 *
 * THE IDENTITY IS THE MEMBERS' OWN, CANONICALLY ORDERED — sorted here, so the key is a property of the SET and
 * not of the arithmetic that assembled it. `cb - margins - borders` and `cb - borders - margins` are one
 * dependence, and two spellings of one identity would fork the same predicate twice; a caller-chosen order
 * would put that canonicalization in every caller, which is the one-fact-answered-from-many-places defect
 * CLAUDE.md §per-realm names. A duplicate member is a CRASH rather than a dedup: a set holds each member once,
 * and a key that counted how many times the arithmetic touched a fact would depend on the arithmetic again.
 *
 * IT IS A SET AND NOT AN EXPRESSION over the sources. An expression is the recorded transform §Re-execution
 * forbids — it cannot see interprocedural or shared-mutable state, and building one beside the sound
 * re-execution search is the cardinal misread of §Solver-half. What propagates is PROVENANCE (which inputs),
 * never the operation; the EXAMPLE is right because the engine ran the real arithmetic.
 *
 * SO A NARROWING OF THE JOINT NARROWS NOTHING ELSE, and that is the sound direction rather than a limitation.
 * Taking the true arm of `usedWidth < 700` records a fact about THIS relation; it does not pin the ICB (many
 * pairs give one width, and inverting the derivation is the banned expression again), and a flow that has
 * already decided `innerWidth < 768` does not decide this one. Both keep forking, which errs toward MORE
 * exploration exactly as §Headless requires.
 *
 * `shapes[i]` is member i's display form and `srcs[i]` its source identity, `n >= 1` of them; the degenerate
 * n == 1 composes to the member itself, so there is one path and no second spelling for a single source.
 * `computed` is CONSUMED and becomes the joint value's example. */
JSValue concolic_source_wrap_joint(JSContext *ctx, const char *const *shapes, const char *const *srcs,
                                   int n, unsigned types, JSValue computed);
/* The same joint provenance for a value derived from the facts: a function of them that is not one of them
 * (a length over the device pixel ratio is not the ratio), so it is minted as a derivation, never read as the
 * set's source, and a pin on a fact is never read back as it. `ident` (consumed) is its identity as the caller
 * composes it from the function it computes, NULL where the caller cannot spell that function. `types` and
 * `computed` (consumed) are as concolic_source_wrap_joint takes them. */
JSValue concolic_source_wrap_joint_derived(JSContext *ctx, const char *const *shapes, const char *const *srcs,
                                           int n, unsigned types, char *ident, JSValue computed);
/* …AND THE SAME JOINT DOMAIN FOR A VALUE WHOSE AFFINE FORM THE COMPONENT KNOWS: `computed` is `c + T`, where
 * `T` is an integer-valued function of the facts named by `term`, an identity the caller composes canonically
 * so that two values over one function of the facts name one term. Provenance and display are the joint's.
 * The value carries an affine facet (concolic.c's ConcolicAffine), so a difference of two such values over one
 * term is the constant between them in every world, and a comparison between them is decided.
 * IT IS A DERIVATION AND NOT A SOURCE READ: the value is a function of the facts, so a pin this flow holds on a
 * fact is never read back as this value, and its identity is its form rather than the facts' own key.
 * `c` and `computed` are integers within 2^31 (a Web IDL `long` and the integer part of its constant), which
 * bounds the term within 2^32. `computed` is CONSUMED. */
JSValue concolic_source_wrap_joint_affine(JSContext *ctx, const char *const *shapes, const char *const *srcs,
                                          int n, const char *term, double c, JSValue computed);

/* §22.1.3.5 String.prototype.concat over two strings a component holds (`a` and `b` consumed, each a String or an
   unknown), through the same derivation the page's own concatenation takes, so the result records which unknown
   owns which units (the pieces concolic_piece_slice reads). Owned. */
JSValue     concolic_string_concat(JSContext *ctx, JSValue a, JSValue b);
/* The units `[from, to)` of `s`'s example when they lie inside one piece: the piece's unknown itself for the whole
   piece, else §22.1.3.22 String.prototype.slice's derivation of it with `example` (consumed) as its example; and
   `example` itself, the page's own bytes, when the range meets no piece. JS_UNINITIALIZED where `s` records no
   pieces or the range is empty or crosses a piece's edge. */
JSValue     concolic_piece_slice(JSContext *ctx, JSValueConst s, uint32_t from, uint32_t to, JSValue example);
/* The UTF-16 code units the UTF-8 `s` (`n` bytes, as JS_ToCStringLen writes a String) spells: the unit a piece's
   offsets count in. A four-byte sequence is a surrogate pair, every other lead byte one unit. */
uint32_t    concolic_utf8_units(const char *s, size_t n);
/* Propagation through a CONCATENATION — installed as JSConcolicHooks.add (JS_SetConcolicHooks). `op` names
   which spec algorithm the caller is performing, because 13.15.3's `+` has a numeric arm and 22.1.3.5's
   String.prototype.concat does not; see JSConcolicAddOp in quickjs.h. */
int         concolic_add_hook(JSContext *ctx, JSValue *sp, JSConcolicAddOp op);
/* Whether an ask now is one solver/metrics/concolic.def's rows count: one made by no flow or by a flow that is not
   a driven orphan. An orphan drive runs code the document never called, which is API learning and no part of
   what the document's own run computed over unknown input. */
int         concolic_census_counts(void);

/* @S candidate injection for the running flow: the search identified by `src`, over the delivery root `root`,
   tries `payload`. Every read of the root's declared source returns the payload through that source's real
   transform, a keyed root's as its tuple in the parent component, so one delivered value answers every read in
   the world. A root no component declares (or NULL, a witness verification) substitutes at `src` itself.
   `head` (concolic_compose_head's value, or NULL) goes before the bytes the base source answers. `lead` filler units go
   before the payload itself, for a derivation of the page's that removes that many before the sink (solve.c's
   search_learn_lead). NULL src and payload clear it. */
void        concolic_set_candidate(const char *src, const char *root, const char *payload, const char *head,
                                   int lead);
/* A composition of a URL component's value, captured from the running flow's facets and composed later as some
   flow's own work (solver/delivery_compose.h): the string domain's searches are its state, which rests between
   any two of their units and is plain bytes. */
typedef struct ConcolicCompose ConcolicCompose;
/* The value a URL-carried base source of `root` begins with, so that every facet the running flow filed on its
   read holds whatever follows (concolic_search_facet, concolic_match_facet), captured: the string domain's
   shortest head, then each tuple the path holds its list to carry (concolic_tuple_facet) as `name=value&`, its
   value meeting the facets filed on what get(name) answered, the payload to follow. `at` is the injection identity
   the payload is delivered at (NULL for none), whose own facets the payload meets. Without the component's
   prefix; owned. NULL where the base is not URL-carried or nothing is filed; composed, none where the facets
   admit no such head. A candidate, decided by re-execution and the fire.
   Named residual: not covered — facets on a derivation of the base (`location.search.slice(1).indexOf(t)`)
   and a token or a tuple the payload must also keep out; next diff — map a derivation's facets back through its slice
   offset, and refuse a payload carrying an excluded token; absence shows as a parked search with
   `substituted` > 0 and `sinkStrings` 0 behind such a gate. */
ConcolicCompose *concolic_compose_head(const char *root, const char *at);
/* The value of a URL-carried base source of `root` that holds a payload in its middle, so that every facet the running
   flow filed on its read holds of the whole: a template concolic_compose_payload puts each payload in, owned. NULL
   where no program (concolic_match_facet) is filed on the read, whose facets a head with an open tail meets as well.
   `*captured` is 1 where `at` reads a numbered capture off the match of one of those programs, which then reads the
   payload whole: only such a value delivers it there.
   Named residual. Not covered: a path that also holds its list to carry a tuple. Next diff builds: the tuples' values
   searched beside the payload's place. Absence shows as: a parked search with `substituted` over 0 and `sinkStrings` 0
   behind a match of the address and a parameter of it. */
ConcolicCompose *concolic_compose_around(const char *root, const char *at, int *captured);
/* The template `tmpl` with `payload` behind `lead` filler units as the component delivers it, to be composed: its result
   is a head for that payload alone (concolic_head_is_payloads). NULL where the component delivers it as units a string
   domain cannot spell. Owned. */
ConcolicCompose *concolic_compose_payload(const ConcolicCompose *tmpl, const char *root, const char *payload, int lead);
/* Whether `head` (NULL for none) holds the place of one payload, and what follows it. */
int concolic_head_is_payloads(const char *head);
/* The whole value a URL-carried base source of `root` holds so that every facet the running flow filed on its
   read holds, a program facet among them, captured: the string domain's witness with each held tuple, without
   the component's prefix. NULL where no program facet is filed on the read or a member holds a unit the
   component's alphabet cannot spell. A proposal, decided by re-execution. */
ConcolicCompose *concolic_compose_value(const char *root);
/* The compositions of an origin the attacker can own that meets what the running flow filed on its read of the
   principal `src` (a message's `origin`), a match against a RegExp among it, each handed to `cb` in the order they are
   to be tried, owned by it: a host under the attacker's site, then a registrable domain with a letter the page's own
   program names nowhere, so its check admits that domain beside the one it was written for; under `https:`, then
   `http:`. Answers how many: 0, calling nothing, where no program is filed there.
   Named residual. Not covered: a public suffix of more than one label (`example.co.uk`), whose last two labels no
   one registers. Next diff builds: the registrable domain read off the Public Suffix List the host already holds.
   Absence shows as: a message proof posted from a two-label name that is a public suffix. */
int         concolic_path_origins(const char *src, void (*cb)(void *ud, ConcolicCompose *c), void *ud);
/* Runs `c`'s next units as the running flow's work, each charged (THREAD_WORK_STRING_DOMAIN) and followed by a
   rest offer: 1 composed, 0 when the policy took the thread. Asserts `c` is not composed. */
int         concolic_compose_step(ConcolicCompose *c);
int         concolic_compose_done(const ConcolicCompose *c);
/* A composed `c`'s value, owned: NULL where its facets admit none over the component's units; the empty value
   (the lead alone) as itself. */
char       *concolic_compose_result(const ConcolicCompose *c);
/* The identity of what `c` was captured with, owned ("" for NULL): asserts `c` has not stepped. */
char       *concolic_compose_ident(const ConcolicCompose *c);
/* `c`'s whole state appended to `*buf` (`*len` bytes, grown); asserts `c` is not composed. */
void        concolic_compose_write(const ConcolicCompose *c, uint8_t **buf, size_t *len);
/* The composition concolic_compose_write wrote at `*p` (before `end`), advancing `*p`; CHECKs the bytes are
   one, since they are the host's own record. Its next unit is the one the written one would run. */
ConcolicCompose *concolic_compose_read(const uint8_t **p, const uint8_t *end);
size_t      concolic_compose_bytes(const ConcolicCompose *c);
void        concolic_compose_free(ConcolicCompose *c);
/* The running flow's path holds the list `list` (an unknown URLSearchParams list, as §6.2's get(name) and
   has(name) ask it through the name chain) to carry a tuple named `name` (URL §5.2-serialized) or not to:
   filed on the base address row its bytes come from, where a keyed row would be (concolic_new_urlencoded_value),
   with `value`, the unknown get(name) answered on the present arm (JS_UNDEFINED for has() and the absent arm),
   whose facets are the tuple value's domain. concolic_compose_head and concolic_path_heads capture from it.
   Nothing where no row is named. */
void        concolic_tuple_facet(JSValueConst list, const char *name, int holds, JSValueConst value);
/* The branch over a comparison of a search result (an occurrence index, JS_FunctionSearchResult) with a Number,
   on its arm `arm`: narrows the result's set on this path and files what the set proves about the receiver. */
void        concolic_search_facet(JSValueConst cond, int arm);
/* The branch over `cond` was decided, `against` the arm its example takes or with no example: the value it asks of is listed
   among the pieces of the source it was computed from, with what it was found equal to where the arm says so (`eq_holds`) and
   the place of the test. */
void        concolic_pieces_asked(JSContext *ctx, JSValueConst cond, int against, int eq_holds);
/* Asked after the two above, on an arm this visit's values do not take: the String the search or the match was over, where
   it is derived of browser state (concolic_declare_source_state), is what a proof's state step must hold, so the state
   is composed from it. */
void        concolic_state_asked(JSValueConst cond, int arm);
/* The branch over the truthiness of a builtin's type test (`cond`, or its negation: Number.isInteger, Array.isArray), on its
   arm `arm`: the true arm narrows the types of the value tested to those that pass. */
void        concolic_type_test_facet(JSValueConst cond, int arm);
/* The branch over the truthiness of a RegExp match's result (`cond`, or its negation), on its arm `arm`: files
   the compiled program on the subject as matching it on the true arm and as not matching it on the false arm
   (none for a match begun at a lastIndex the page set), the string domain's members (concolic_compose_head). */
void        concolic_match_facet(JSValueConst cond, int arm);
/* The branch over the truthiness of what a page's own parameter reader slices out after a token (`q.slice(q.indexOf(
   'x=') + 2).split('&')[0]`, decoded or not), on its arm `arm`: the true arm files on the sliced String that a unit
   which does not end the piece follows the token. */
void        concolic_cut_facet(JSContext *ctx, JSValueConst cond, int arm);
/* The running flow's further deliveries (flow.h's `cand_dsrc`/`cand_dval`), installed after its candidate at
   every switch-in: each a cross-document message's data or origin source whose read answers the value its JSON
   text spells, the payload's own delivery included where the search injects inside that message. */
void        concolic_set_deliveries(char *const *srcs, char *const *vals, int n);
/* The attacker sources other than `root`'s own that the running flow's path pinned by a holding strict equality
   under the source's own identity, each handed to `cb` with the String it was pinned to (borrowed until the
   constraint next grows); answers how many. A principal is excluded (its pin is a sender demand,
   concolic_principal_pins), as is a message's data or origin (the message composition states those), and a
   keyed row's null pin, which an address that does not carry the tuple meets. `composable` is 0 for a pin this
   file cannot deliver: a value that is not a String, a row on the payload's own base other than a tuple beside
   the payload's own tuple, or a mechanism other than the address and the navigable's name. `cb` may be NULL to
   ask only the count.
   Named residual. Not covered: an equality over a derivation of a second source (`location.hash.slice(1) ===
   x`), which pins nothing under the source. Next diff builds: the determination of the source's value from the
   derivation's inverse where its operation has one. Absence shows as: a fired PoC whose path gated on a
   derivation of a second source's read stating no value for that source. */
int         concolic_path_gates(const char *root,
                                void (*cb)(void *ud, const char *src, const char *equals, int composable), void *ud);
/* Each base source other than `root`'s of whose read the running path asked nothing, but of values it computed from it, where
   an arm went against the visit's own: its tests, handed to `cb` to own (input_map.h). Answers how many such sources.
   Named residual. Not covered: tests of a value computed from one parameter of a list (`parseInt(q.get('p'))`). Next diff
   builds: the probe read as that parameter's value. Absence shows as: an `input-arm` over such a value among a search's
   `missing`. */
typedef struct InputAsk InputAsk;
typedef struct InputProbe InputProbe;
int         concolic_path_asks(const char *root, void (*cb)(void *ud, InputAsk *ask), void *ud);
/* The running world reads each of the `n` components `srcs` (borrowed, as concolic_path_asks names them) as the probe, its
   example, still an unknown to the page, and reports what it computes and tests to `p` (borrowed; NULL for none, where the
   session holds no asks of its route). 0 components end it. */
void        concolic_set_probed(char *const *srcs, int n, InputProbe *p);
/* `p` is about to be freed: a world still reporting to it reports to none. */
void        concolic_probe_gone(const InputProbe *p);
/* The attacker sources other than `root`'s base whose whole value a gate can carry (an address component or
   the navigable's name) that the running flow filed facets on (a substring facet on the read, a tuple facet on
   its list) and pinned no whole value of, each handed to `cb` with the composition of the value that meets those
   facets, captured as concolic_compose_head captures one, every tuple the path holds carried with its value (a
   pinned tuple's String among them); owned by `cb`, NULL where the facets admit no value without a search.
   Answers how many. A delivery is composed from every constraint the path holds over the attacker's input, so
   the values are gates as a pin is. */
int         concolic_path_heads(const char *root, void (*cb)(void *ud, const char *src, ConcolicCompose *c),
                                void *ud);
/* The minimal input class of one attacker source on the running flow's path: the weakest constraint the path holds
   over the source's own read, in strength order. EXACT is a pin or a held ToString determination; DOMAIN a string
   or value domain (an exclusion, a loose equality, a bound, a call predicate, a substring, regexp or tuple facet,
   a language); TYPE a type facet alone; ANY none. A base row and its getter row (the getter the page reads) are
   one source, named by the getter. */
typedef enum { CONCOLIC_INPUT_ANY = 0, CONCOLIC_INPUT_TYPE, CONCOLIC_INPUT_DOMAIN, CONCOLIC_INPUT_EXACT }
    ConcolicInputClass;
/* The one spelling of an input class a record states: `any`, `type`, `domain`, `exact`. */
const char *concolic_input_token(ConcolicInputClass cls);
/* The declared attacker sources (a principal aside) whose read answered the running flow an example its string domain
   proposed and whose bytes this world does not deliver, each handed to `cb` with the example (borrowed) and with
   `composable` as concolic_path_gates hands it; answers how many. One the path pinned since is a gate of
   concolic_path_gates and is not among them. The example met every arm the path took, so delivered as a gate it
   leads a browser there; undelivered, it is the engine's choice, and no proof rests on it. */
int         concolic_path_proposals(const char *root,
                                    void (*cb)(void *ud, const char *src, const char *equals, int composable),
                                    void *ud);
/* The running path took an arm over a value of root `root` that its own run did not: each attacker's source among the
   root's members then has a value the path needs. */
void        concolic_note_needed(const char *root);
/* Each such source, handed to `cb` (NULL to count alone); answers how many. None is a path an attacker who opens the page as
   this run did stands on. */
int         concolic_needs_each(void (*cb)(void *ud, const char *src), void *ud);
/* The class of the declared source `src` (asserted declared), its base's for a getter row. */
ConcolicInputClass concolic_input_class(const char *src);
/* The class of source path `src`, declared or not (an act's source a drive names without declaring it): a declared
   one's concolic_input_class, else its own read's, either raised to DOMAIN where a member read filed under it
   (concolic_members_each) is constrained. */
ConcolicInputClass concolic_input_class_of(const char *src);
/* Every declared attacker source (a principal and a getter row aside) whose class is not ANY, handed to `cb`
   with it; answers how many. */
int         concolic_input_constrained_each(void (*cb)(void *ud, const char *src, ConcolicInputClass cls), void *ud);
/* Whether the running candidate's bytes enter as the whole value of a source an attack's step sets: a declared
   delivery's, a browser state's, or a member's of the state the application holds. */
int         concolic_candidate_stated(void);
/* Whether every member of `root` that names state this visit lacks (concolic_member_absent_state) is one this world
   delivers. */
int         concolic_absent_state_delivered(const char *root);
/* The running flow's gates: further deliveries of the attacker sources its search's path pinned (`srcs` and the
   Strings `vals` they were pinned to, concolic_path_gates), or a witness verification's further sources
   (concolic_gate_beside), installed after its candidate and its deliveries at every switch-in. Each is composed
   onto its row's base: a keyed row's tuple joins the base's other tuples (the payload's own, where they share a
   base), a base no earlier gate placed begins with `heads[i]` (concolic_compose_head's value there, or NULL; `heads`
   may be NULL), and every read of a gated base answers the composed bytes through the base's real transform. */
void        concolic_set_gates(char *const *srcs, char *const *vals, char *const *heads, int n);
/* The value concolic_set_gates takes for a gate on the declared source `src` beside a delivery at the declared
   member `own`, when the attacker writes `payload` there: the tuple's value for a keyed row, the component with
   its prefix for a whole one; owned. NULL where no gate composes there: a mechanism other than the address and
   the navigable's name, a named-access or JSON row, or a row on `own`'s base other than a tuple beside `own`'s
   own tuple. */
char       *concolic_gate_beside(const char *own, const char *src, const char *payload);
/* The running candidate world's deliveries at declared base sources and at the state's own member a precondition
   root's payload is delivered at (token `state`): the candidate's own base, then each gated
   base, each handed to `cb` with its delivery token (emit_delivery's grammar) and the bytes a read of it answers
   (`read`, borrowed for the call), computed by the function those reads call. Answers how many. */
int         concolic_delivered_each(void (*cb)(void *ud, const char *src, const char *kind, const char *read),
                                    void *ud);
/* The installed gates as given, each handed to `cb` in installation order; answers how many. */
int         concolic_gates_each(void (*cb)(void *ud, const char *src, const char *equals), void *ud);
/* The base rows of `root`'s declared members other than `own`'s base whose whole value a gate can carry (an
   address component or the navigable's name), each handed to `cb`; answers how many. A value joined from
   several attacker sources is searched at one member (`own`), and these are the others it is a function of. */
int         concolic_root_cobases(const char *root, const char *own, void (*cb)(void *ud, const char *src), void *ud);
/* The running flow's co-sources (concolic_root_cobases of its search's value), installed with its gates at
   every switch-in. A co-source no candidate, delivery or gate answers is read as the bytes it holds in this
   world, pinned: a delivery composed from every declared source the value depends on, the others left as an
   attacker's reproduction leaves them. */
void        concolic_set_cosources(char *const *srcs, int n);
/* The running flow decided the branch `cond`, whose value a declared principal's bytes reach (a message's
   origin): latched in its constraint, so concolic_principal_decided answers whether this world asked anything of
   a principal however the predicate was spelled (`origin.indexOf(x) === -1` pins and gates nothing). */
void        concolic_note_principal_branch(JSValueConst cond);
int         concolic_principal_decided(void);
/* The String operands the running flow passed to methods it called over the declared principal `src`, each
   handed to `cb` once (borrowed until the constraint next grows). */
void        concolic_principal_tokens_each(const char *src, void (*cb)(void *ud, const char *tok), void *ud);
/* Whether the installed candidate is delivered at `root`'s declared source read (its parent's, for a keyed root)
   and its bytes have entered the program: the one delivery a fired PoC over a declared root may have. */
int         concolic_candidate_at_root(const char *root);
/* Whose value a decision was over, as one 32-bit column a decision slot carries (solver/decide.c): which sources
   the value's root members ride, never what was computed from them. With CONCOLIC_ROOT_SIG_WHOLE set, every
   member rides one declared base and the low 31 bits are a hash of its name; clear, the bits are a Bloom set of
   every member's base (or undeclared) name. 0 is no root. */
#define CONCOLIC_ROOT_SIG_WHOLE 0x80000000u
uint32_t    concolic_root_sig(JSValueConst v);
/* What the running flow's deliveries say about a slot with signature `sig`: DELIVERED when the slot was over one
   declared base whose every read this flow answers with delivered bytes (a co-source's pinned bytes among them),
   so the decision was answered by running the real predicate on them and asked nothing; TOUCHES when a delivered
   base may be among its members (a joint root, a Bloom hit, a hash two declared bases share); NONE when no
   delivered source is among them. */
#define CONCOLIC_ROOT_SIG_NONE      0
#define CONCOLIC_ROOT_SIG_TOUCHES   1
#define CONCOLIC_ROOT_SIG_DELIVERED 2
int         concolic_root_sig_delivered(uint32_t sig);

/* …AND WHETHER THAT SUBSTITUTION HAS ACTUALLY HAPPENED YET IN THE RUNNING FLOW. Installing a substitution says
   what a source read WILL return; this says whether one has been reached. They are different facts and only
   the second one makes the payload's bytes exist in the page's program.
   IT IS THE PRECONDITION OF EVERY OBSERVATION ABOUT A CANDIDATE'S BYTES — see the definition in concolic.c for
   the measurement it was being taken without, and §@S for why a rung whose zero and whose absence read alike
   is the defect. Per flow, carried by a fork, and RE-EARNED across a park rather than resumed, because a
   resumed candidate replays the document and reaches its own source read again.
   IT IS NOT MONOTONE, AND THIS LINE USED TO SAY IT WAS ("a payload cannot leave a program"). A payload cannot
   leave the program it entered, but a flow can be given a DIFFERENT program: decide_enter clears this
   component's per-flow state for a flow entered fresh, so a candidate RESTARTED rather than resumed reads 0
   again and is right to — its bytes are not in the replay it is now running, and a sink entry that believed
   otherwise would measure the page's own text for the second time this fact exists to prevent.
   THE MONOTONE QUANTITY IS THE OTHER ONE, AND THE TWO ARE DELIBERATELY NOT COLLAPSED: §@S's ladder records the
   same event as flow.h's FLOW_RUNG_DELIVERED, where it must NEVER be lowered, because a comparator that a
   restart demotes lets a flow lose rank for being re-entered. One event, two quantities, opposite reset rules;
   concolic.c's writer states the split at the site.
   A `0` IS A POSITIVE STATEMENT: nothing in this program is this flow's, so any string that resembles the
   candidate is the page's own text. */
int         concolic_candidate_delivered(void);

/* A SOURCE'S BROWSER DELIVERY — what the browser does to the attacker's bytes before the page ever reads them,
   declared by the component that owns the source.
   This was MISSING, and its absence is a false-PoC generator rather than a gap. The solver invents a breakout
   and hands it to the source RAW, so a candidate containing `<` looked like it broke out of an HTML sink fed
   from `location.hash` — when a real browser percent-encodes `<` in a fragment, so the page would have read
   `%3C` and nothing would have happened. CLAUDE.md states the consequence directly: a raw-hash HTML breakout is
   a FALSE PoC unless the app decodes it, while a JS-context one (`';W//`) is REAL, because the fragment set
   encodes backtick and NOT the apostrophe. Those two outcomes are the same candidate through the same source;
   only the delivery tells them apart.
   `encode` lists the bytes this component percent-encodes (C0 controls and DEL are always encoded, so they are
   not listed); `prefix` is the character the component's value carries — `#` for a fragment, `?` for a query,
   0 for none. Data rather than code, because that is what differs between sources. */
/* AND `deliver` IS THE OTHER HALF OF THE SAME DECLARATION — the half a REPRODUCTION needs where `encode` and
   `prefix` are the half a BREAKOUT needs. §S(d) requires every emitted PoC to carry its reproduction envelope,
   and the envelope's two hardest facts — is this a TWO-STAGE plant-then-load PoC (§S(b)), and can a delivery
   layer perform the delivery at all — are facts about the SOURCE, so they are stated by the component that
   OWNS the source and never re-derived from its name by whoever renders the report. That re-derivation is not
   hypothetical: the offscreen matched `/\{(hash|search|pm|reply)\}/` against a display shape the engine has
   never emitted, so live verify could not build a PoC for any finding this engine produces, and the taxonomy
   it invented had a `pm` entry for a source no component declares.
   ONE ROW PER MECHANISM, not one row per source: what differs between two sources carried in the victim's own
   address is only the component `prefix` already names. */
/* The two address mechanisms are named as the PAIR they are — whose address carries the payload — because that
   is the whole difference between them and because `navigation` is already a word the FIRING vocabulary uses
   for something else (`firesOn`), and one word meaning two things across two vocabularies on one record is how
   the last set of names went wrong. */
typedef enum {
    SRC_DELIVER_ADDRESS = 0,          /* the payload rides the VICTIM'S OWN address, at `prefix`'s component */
    SRC_DELIVER_REFERRING_ADDRESS,    /* the payload rides the address the victim ARRIVES FROM */
    SRC_DELIVER_USER_FILE,            /* the user hands the document a file whose bytes the attacker chose */
    /* THE ATTACKER POSTS IT — HTML §9.3.3 "Posting messages", the window post message steps. It is its own
       mechanism and not a plant, because the two differ in exactly the way §S(b) cares about: a plant is
       written BEFORE the victim's load and read back on it, while this is delivered to a document that is
       ALREADY RUNNING, by a document the attacker holds open beside it (the victim in the attacker's iframe,
       or opened as a popup). The reproduction is therefore neither a URL nor a two-stage load: it is a second
       document, live at the same time, and the envelope has to say so.
       IT CARRIES NO PERCENT-ENCODE SET, and that is a measured property of the mechanism rather than an
       unfilled column: §9.3.3 step 7 hands the message to StructuredSerializeWithTransfer and step 8.4
       deserializes it, and neither transforms a string — so the bytes the attacker writes are the bytes the
       handler reads. That is precisely why postMessage breakouts reproduce where a raw-fragment one does not. */
    SRC_DELIVER_CROSS_DOCUMENT_MESSAGE,
    /* The person types the attacker's text into a text control: HTML §4.10.5 The input element's dirty value
       flag "must be set to true whenever the user interacts with the control in a way that changes the value".
       No address or document carries it, so a PoC over it reproduces only where the person types the text into
       the control its typing act names. Carried verbatim: the control's own value sanitization runs over the
       typed text at the edit (core/html/input_value.c), which is where §4.10.5.1.2's "User agents must not
       allow users to insert U+000A LINE FEED (LF) or U+000D CARRIAGE RETURN (CR) characters" is applied. */
    SRC_DELIVER_USER_INPUT,
    /* The attacker names the victim's navigable: HTML §7.2.2.1's name is the navigable's target name, set by
       the document that opens it (`open(url, name)`), by an embedder's iframe `name`, or by a page that assigns
       `window.name` and then navigates that navigable to the victim. The string is carried as written. */
    SRC_DELIVER_NAVIGABLE_NAME,
    /* The attacker's server answers a request the page sends to an origin the attacker chose (Fetch §4.1 Main
       fetch's same-origin test answered false over an address whose host the attacker's bytes decide): the
       reply's body is whatever bytes that server writes, so it is a source of its own, named by the request.
       Carried verbatim: a body reader decodes the bytes the server sent and nothing transforms them on the way.
       The PoC states it as a serve act, the request and the bytes the attacker's server answers it with. */
    SRC_DELIVER_ATTACKER_SERVER,
    /* No one delivers it to the victim: state of the victim's browser that must already stand when the attack opens
       the page (concolic_declare_source_state). A candidate is delivered at the state's read, so that every check of
       the page's runs on the whole value, and the attack states those bytes as a state step (attack.h). */
    SRC_DELIVER_STATE,
} SourceDeliverKind;
/* AND EVERY ROW NAMES ITS CLAIMANT — the declare, the give-back and the ask-first below are one mechanism
   around that one field. A declaration here is core/platform.h's FOURTH paragraph exactly: the STORAGE is this component's array and
   the CLAIM is the declaring component's agent state, so the claimant gives it back at its own release and the
   holder asserts at its own that nothing is left pointing into it. `component` is that claimant — the same
   name core/platform.c's row and core/agent_state.h's slots use, and stored as the pointer for the reason that
   file stores it that way: a component name is a static string that outlives the agent it names.
   IT IS A FIELD RATHER THAN A CONVENTION BECAUSE THE GIVE-BACK IS KEYED BY IT. The alternative — a give-back
   naming each SOURCE — reads well for the two components whose rows are fixed and fails for the one whose rows
   are not: core/file/file_system.c declares `file:NAME` per file the device holds, so a by-name release forces
   that component to keep its own parallel list of what it declared, which is a SECOND copy of this array that
   must agree with it. One list, here, with the owner on the row: nothing to drift, and the holder's assert can
   NAME the component that did not finish instead of reciting a list of files that goes stale. */
void        concolic_declare_source(const char *component, const char *src, const char *encode, char prefix,
                                    SourceDeliverKind deliver);
/* A SOURCE WHOSE VALUE IS THE ATTACKER'S OWN PRINCIPAL — the second half of a row, declared by the component
 * that owns it, and the reason `event.origin` is a different KIND of attacker input from `event.data`.
 *
 * WHAT IT MEANS. Every other declared source is a value the attacker WRITES: any byte string the search solves
 * for is one the attacker can put there, so an equality gate on it (`hash === "admin"`) is SOLVED and the pin
 * is the answer. A principal is a value the attacker NAMES BY OWNING: HTML §9.3.2.2 "User agents" states the
 * whole basis of this API — "the integrity of this API is based on the inability for scripts of one origin to
 * post arbitrary events … to objects in other origins" — so the browser stamps `event.origin` and the attacker
 * chooses it only by registering the domain it names. §9.3.2.1 "Authors" is the other side of the same fact:
 * checking `origin` is what the standard tells a page to do, and it works precisely because the value cannot
 * be written.
 *
 * What it decides. An equality against a concrete token pins the source (decide.c's concretize-on-pin), and a
 * pin on a principal is a demand an attacker cannot meet from a document of their own: the sender must be a
 * document at the pinned origin. A flow that reached a sink through one is a real code path whose sender is a
 * gadget, a document at that origin that itself posts attacker-influenced bytes, so the finding parks with the
 * pin as its sender demand (`concolic_principal_pins`) and is never dropped. A forgeable check
 * (endsWith/includes/startsWith) is solved directly and needs nothing here: a prefix or substring predicate
 * PINS NOTHING (concolic_cmp answers OPCMP_NONE for it), so it never reaches this rule and the search
 * proceeds, reached by the pin's own semantics rather than by a test enumerating the string builtins; its
 * candidates deliver origins composed from the constants the path compared it with (message_compose_origins).
 *
 * IT IS A PROPERTY OF THE SOURCE AND NOT OF THE SINK, which is why it is declared beside the delivery and not
 * asked at the emission: the same fact decides every finding rooted there, and a consumer that re-derived it
 * from the source's NAME would be the `{hash}|{search}|{pm}` taxonomy solver/concolic.h already records as a
 * table matching shapes this engine never emitted.
 * The component must already own `src`; a principal declared for a row nobody holds is a claim with no
 * claimant, which is the one thing the registry's give-back cannot express. */
void        concolic_declare_source_principal(const char *component, const char *src);
/* `src` is the value of one event in a sequence the person performs at one target (the Nth typing into one
   control), and `event` names that target's events without the ordinal: what the product calls this source.
   The component must already own `src`. */
void        concolic_declare_source_event(const char *component, const char *src, const char *event);
/* The name the product knows source `src` by: the event identity its row declares, the same member of that
   identity where `src` is a member read under such a row (concolic_members_each), else `src` itself. Two
   ordinals of one event sequence are one source to the product, so an identity built over it (solve.c's search
   and finding identities) does not pay a listener's next event as new output. Borrowed.
   Named residual. Not covered: a routed message (window_message_deliver_remote), whose record carries no
   sequence, so each post a peer routes is a source of its own to the product. Next diff builds: the trusted
   zone's sequence name carried with the routed record and declared here. Absence shows as: a document receiving
   a peer's repeated posts opening one @S search per post, with @WFQ's creditsPaidLifetime growing with them. */
const char *concolic_source_identity(const char *src);
/* `src`'s identity with each index into a list an unknown String was split into (`….split(…).3`) spelled `*`, malloc'd: a
   page that walks such a list hands every element to one use, and its length is unknown, so the elements are one
   sequence of values to a search (solve.c's sighting_of_search), whatever the finding is named by. */
char       *concolic_source_sequence(const char *src);
/* `text`, a display, with each name of the event `src` is delivered by spelled as its sequence (concolic_source_identity) and
   the digest of a cut one left out, malloc'd, so the writes two events of one sequence reach the same way spell alike. NULL where
   it names another event of that sequence; `text` itself for a `src` that is no event. */
char       *concolic_event_normal(const char *text, const char *src);
/* One pin this flow made on a principal: the sender identity a delivery must present. `tok` and `kind` are the
   operand the page compared against, `loose` whether the equality was §7.2.13 IsLooselyEqual ( x, y ) rather
   than §7.2.14 IsStrictlyEqual ( x, y ). `subject` is the injection identity of the value compared, which is the
   principal's own `src` for `event.origin === X` and a derived identity for `event.origin.toLowerCase() === X`;
   NULL when the compared value was a derivation owning no identity (concolic_pin's `cmp_src_own` 0). */
typedef struct { char *subject; char *tok; signed char kind; signed char loose; } ConcolicPrincipalPin;
void        concolic_principal_pin_copy(ConcolicPrincipalPin *dst, const ConcolicPrincipalPin *src);
void        concolic_principal_pin_release(ConcolicPrincipalPin *p);
/* The pins the running flow made on each declared principal, asked where an attacker value arrives at a sink,
   the last point at which the flow that reached it still exists. Calls `cb` once per principal carrying pins
   with that principal's `src` and its pins (borrowed until the constraint next grows), and answers how many
   principals it called back for; `cb` may be NULL to ask only that count. A pin made on a derived spelling is
   filed under the pinned value's root members (concolic_pin_store), so it is found here. 0 for a flow that only
   tested a principal without pinning it. */
int         concolic_principal_pins(void (*cb)(void *user, const char *src, const ConcolicPrincipalPin *pin, int n),
                                    void *user);
/* THE CLAIM, GIVEN BACK — called from the claimant's own `_free`, once, whatever number of rows it declared,
   and concolic_free asserts the registry is empty afterwards. It removes THIS component's rows and no others,
   which is what keeps that assert falsifiable: a claimant that forgot leaves its rows behind and is named. A
   call that emptied the registry outright would be a release undoing a declaration it did not make — the shape
   core/platform.c's own table check forbids one column up — and "everyone gave their rows back" and "one
   claimant forgot and the wipe covered it" would then be the same state. */
void        concolic_undeclare_sources(const char *component);
/* DOES THIS COMPONENT ALREADY OWN A ROW FOR THIS SOURCE? The question a claimant whose rows are DYNAMIC has,
   asked of the one registry rather than of a private copy of it — `concolic_source_encodes(src)` is the wrong
   question for it, because that reads the whole registry and answers "yes" for a row another component
   declared. Aborts if the source is declared by somebody else: one source is owned by one component. */
int         concolic_source_declared_by(const char *component, const char *src);
/* A SOURCE NO ATTACKER WRITES FROM OUTSIDE THE VICTIM'S OWN STATE, declared by the component that mints it so
   a finding rooted there is labelled with what must already hold rather than reported as an attacker PoC.
   The same claimant contract as a delivery row (given back by concolic_undeclare_sources); one source is
   either an attacker source or a precondition, never both. */
typedef enum {
    /* "same-origin": a value in one of the origin's own stores (Storage, IndexedDB), which only script of that
       origin writes — they are per origin, shared with no subdomain, and partitioned in a third-party context. */
    SRC_PRE_SAME_ORIGIN_STORE = 0,
    /* "application-state": a member of the state a server injects into the page for a visitor, which only the
       application's own write path changes. */
    SRC_PRE_APPLICATION_STATE,
} SourcePreconditionKind;
void        concolic_declare_source_precondition(const char *component, const char *src,
                                                 SourcePreconditionKind kind);
/* As concolic_declare_source_precondition, for state of the victim's browser that a string sets (a cookie, a storage
   item): a candidate is delivered at its read, and so is a value the path pinned or proposed for it, as a gate. The
   source stays one no attacker delivers for every question of who writes it. `refuses` names the units the state cannot
   hold. */
void        concolic_declare_source_state(const char *component, const char *src, SourcePreconditionKind kind,
                                          const char *refuses);
/* The claimant of state rows it declares as a page reads them (a storage item of any key): `claim` declares the row of
   the source `src` where it is one of its own. A world built from a record delivers at the state before its page has
   read it, so the row is claimed where the delivery is installed. NULL gives the claim back. */
void        concolic_set_state_claimant(void (*claim)(const char *src));
/* As concolic_declare_source_precondition, for state whose value the observed world holds (a reply's bytes, which
   a server answered): a sink over it is that precondition's result (concolic_source_precondition), and an arm
   against its example takes nothing as present, so it is no input a witness lists (concolic_root_assumable_any),
   is priced as an environment unknown's
   (concolic_member_environment). It is never marked absent. */
void        concolic_declare_observed_precondition(const char *component, const char *src,
                                                   SourcePreconditionKind kind);
int         concolic_source_precondition_declared_by(const char *component, const char *src);
/* Marks the precondition row `component` declared for `src` as application state the observed world lacks: the
   unknown's example is that absence, so an arm against the example takes the state as present. Idempotent; the
   mark goes with the row at the claimant's release. */
void        concolic_source_precondition_absent(const char *component, const char *src);
/* Does the member slice `p`/`n` name a precondition row so marked? The member property concolic_root_every asks
   to learn whether an arm against a value's example rests on assumed application state (decide.c). */
int         concolic_member_absent_state(const char *p, size_t n);
/* …or a row the observed world's application state holds a value of (a server's cookie): neither marked absent nor
   an environment unknown's. */
int         concolic_member_held_state(const char *p, size_t n);
/* The attacker's own site and page: the host the person verifying controls, stated by the host that provisions
   this instance (concolic_set_attacker_site) before any document runs, which states a name no victim lists
   (RFC 2606's `.test`, `attacker.test`) where the person configured none; read before that, it CHECKs. A referring-address delivery serves the page as concolic_attacker_page() + payload under
   `unsafe-url`, and its URL less its fragment (Referrer Policy §8.3 "Determine request's Referrer", §8.4 "Strip
   url for use as a referrer") is what the victim reads; a cross-document-message delivery frames or opens the
   victim from it; a request breakout and a composed message origin reach a host under the site. */
void        concolic_set_attacker_site(const char *host);
/* Whether `h`/`n` is a host name of letter-digit-hyphen labels, lowercase: RFC 1035 §2.3.1 Preferred name syntax
   as RFC 1123 §2.1 Host Names and Numbers relaxes its first character to a letter or a digit, each label at most
   63 and the name at most 255 octets on the wire (RFC 1035 §2.3.4 Size limits), so 253 characters spelled. A
   string that is anything else spells no host label: no userinfo, port, path, fragment or empty label passes. */
int         concolic_host_ldh(const char *h, size_t n);
/* Whether the NUL-terminated `h` is such a host and the URL parser (URL §4.4 basic URL parser) reads it as that
   same domain: a name whose last label ends in a number (URL §3.5 Host parsing's ends in a number checker) is
   parsed as an IPv4 address instead, and is no domain an origin can be composed over. */
int         concolic_host_domain(const char *h);
const char *concolic_attacker_site(void);
const char *concolic_attacker_page(void);
#define REFERRER_ATTACKER_POLICY "unsafe-url"
/* Chrome reduces a referrer longer than this many bytes to its origin, beyond what §8.3 states (measured on
   Chrome for Testing 155.0.8059.84, the version testing/harness.js drives). */
#define REFERRER_CHROME_LIMIT    4096
/* concolic_attacker_page() for a root whose declared mechanism is a referring address, NULL for every other. */
const char *concolic_source_attacker_page(const char *root);
/* The precondition token of the first precondition member of `root`, or NULL when no member declares one. */
const char *concolic_source_precondition(const char *root);
/* Whether `v` is unknown only through state no attacker writes: its root has members and none names an attacker
   source (concolic_member_delivered), so each is a precondition row or an environment unknown. */
int         concolic_value_unattacked(JSValueConst v);

/* THE DECLARED DELIVERY as a report states it: the mechanism's TOKEN and the address component the payload
   rides (0 for every mechanism that is not an address). Returns 0 when this source declared none — which is a
   FACT, not a default: server-injected page state (`window.__FLAGS`) is written by the attacker directly and
   no component transforms or carries it, so there is nothing to declare and a consumer must say exactly that
   rather than guess a vector. */
/* BOTH OF THESE ARE ASKED ABOUT A `root`, NEVER ABOUT A `src`, AND THE PARAMETER IS NAMED FOR IT. A DERIVED
   identity matches no declared row and the answer comes back as the silence that means "this source declared
   none" — which is a different fact wearing the same shape. That is how a fire-verified fragment XSS was
   reported as having no navigation that reproduces it. Ask concolic_root_c, whose whole reason for existing is
   to be the argument here.
   AND A ROOT MAY NAME A SET, so neither is a strcmp over the whole of it any more. A joint provenance is its
   members joined (concolic_source_wrap_joint), and matching the joined string against the rows found nothing
   and answered that same silence — the defaulted-field defect standing exactly where a wrong answer becomes a
   wrong PoC. They now walk the members: a joint whose only DECLARING member is one source answers that
   member's declaration, which is the ordinary case: joints over ENVIRONMENT facts declare nothing at all, and a
   joint over attacker sources usually reaches one declaring member because its other operand is server-injected
   page state, which no component transforms or carries.
   AND DERIVATIONS MINT THEM NOW, not only concolic_source_wrap_joint's callers — every `a + b`, every arithmetic
   over two unknowns and every spec algorithm over an operand list composes its root this way, so this walk is
   reached by the whole solver rather than by three browser components.
   A root with TWO declaring members has no single honest answer — each carries its
   own percent-encode set and its own address component — so it CRASHES rather than presenting one source's
   constraint as the whole of one; the mechanism to build is one candidate per declaring member, each with its
   own envelope, and the one that fires is the one emitted. */
int         concolic_source_delivery(const char *root, const char **kind, char *prefix);
/* Does the member slice `p`/`n` name no delivery, no principal and no precondition but an observed one
   (concolic_declare_observed_precondition)? The member property concolic_root_every asks to learn that a value
   is an environment unknown: no party is declared to set it, or the observed world holds it. */
int         concolic_member_environment(const char *p, size_t n);
/* Does the member slice `p`/`n` name a source declared with a browser delivery (an attacker source)? */
int         concolic_member_delivered(const char *p, size_t n);
/* Does any member of `root` name a precondition row whose value the observed world does not hold, so that an arm
   over it may take state as present the victim lacks? 0 for NULL. */
int         concolic_root_assumable_any(const char *root);
/* Does any member of `root` name a reply's bytes (concolic_declare_observed_precondition)? 0 for NULL. */
int         concolic_root_reply_any(const char *root);
/* Whether `root` names one source alone. */
int         concolic_root_lone(const char *root);
/* Does any member of `root` name a source declared with a browser delivery? 0 for NULL. The quantifier a record
   asks to learn whether an attacker source roots it at all, so two declaring members answer 1 rather than
   crashing as concolic_source_delivery does, which must name one member's envelope. */
int         concolic_root_delivered_any(const char *root);
/* Does any member name one whose bytes an attacker's page supplies? A delivered member but typed text
   (SRC_DELIVER_USER_INPUT): a person types what they like, never the attacker's bytes (docs/spec/attacker-sources.md). */
int         concolic_root_attackers_any(const char *root);
/* Declares the sources whose identity begins with `prefix` (static text) as ones the person's acts decide: every value
   is what some act the path states, or its absence, makes so, and the claimant states the act where an arm needs it.
   An arm over such a source alone (concolic_root_acts_only) rests on no condition beside those acts. Idempotent.
   Named residual. Not covered: a dialog's answer, a picker's choice and a permission prompt's, whose arms state no act.
   Next diff builds: each answer as an act of the person's (solver/act_record.h). Absence shows as: a fire behind
   `confirm()` kept as a search whose `missing` names the dialog. */
void        concolic_declare_source_acts(const char *prefix);
int         concolic_root_acts_only(const char *root);
/* Calls `cb` with each member of `root` that names a declared source (a delivery, a precondition or a principal),
   as a slice of `root`, in root order; answers how many. 0 for NULL. */
int         concolic_root_declared_each(const char *root, void (*cb)(void *ud, const char *p, size_t n), void *ud);
/* How many members of `root` are declared attacker sources, each with its own delivery; a search's envelope
   states one. Side-effect-free. */
int         concolic_root_declared_sources(const char *root);
/* Whether injection identity `src` is the source the member slice `p`/`n` names, or a hole over it: an identity
   spelled `{member}` followed by its path, or, for a member that is itself a hole, that member followed by its path. */
int         concolic_src_within(const char *src, const char *p, size_t n);
/* …and is every member such a source? 0 for NULL, never vacuously 1: an address all of whose bytes an attacker
   delivers, where a member from app state means the app chose that part. */
int         concolic_root_delivered_all(const char *root);
/* The URL §5.2 serialization of the tuple name a root's payload rides as the value of, or NULL where the
   payload is the component's own bytes (concolic_new_urlencoded_value). */
const char *concolic_source_delivery_key(const char *root);
/* The bytes this source's component percent-encodes, or NULL if the source declared no delivery (it is handed
   over as-is). A PARKED @S search reports it because it is the constraint every candidate had to survive, and
   it is a FACT read from the declaration rather than a guess at why nothing fired. */
const char *concolic_source_encodes(const char *root);
/* The declared base source a root's candidate is delivered at (concolic_set_candidate's walk), or NULL for a root
   no component declares. Borrowed from the registry. */
const char *concolic_delivery_base(const char *root);
/* Whether `a` and `b` name reads of one base whole, its own row or a getter's over it (`url.query` and
   `location.search`): a value delivered at one is the other's too, so a delivery holds one of them. */
int concolic_same_component(const char *a, const char *b);
/* Whether a gate on `a` and one on `b` set one value: one source, or one component. Asked wherever a gate joins a list
   (solve.c's search, endpoint.c's delivery, witness_verify.c's queue), whose first one stands. */
int concolic_same_gate(const char *a, const char *b);

/* Comparison constraint domain: `x === 'admin'` on a concolic must FORK (not collapse to concrete false), and
   the taken arm pins/negates. An inequality is the negation of its equality (concolic_cmp_hook), so no
   predicate carries a negated operator. */
enum { OPCMP_NONE = 0, OPCMP_EQ = 1 };
/* WHAT KIND OF PRIMITIVE A COMPARISON'S CONCRETE SIDE IS — carried BESIDE its spelling everywhere the spelling
   goes, because a spelling alone is not a value and the pin store's whole job is to hand a later read the
   VALUE back.
   THE DEFECT IT CLOSES IS NOT A PARTIAL ANSWER, IT IS A CONFIDENT WRONG ONE. §Solver-half's CONCRETIZE-ON-PIN
   argues that "once `x==='admin'` pins the value, a later READ of that source returns the pinned bytes, so a
   later branch on it is decided by RUNNING the real predicate on a real string and does not fork at all" —
   and that argument holds exactly while the pinned bytes ARE the value. A pin token is §7.1.19 ToString of the
   operand the page wrote, so `x === undefined` spelled `"undefined"` and a read that answered with those nine
   CHARACTERS handed the interpreter a truthy string where the flow had proved the value falsy: `typeof x`
   answered "string", `if (x)` took the arm the gate had just disproved, and `x + 1` composed "undefined1".
   That is worse than having no pin at all — an absent pin FORKS and explores both worlds, while a wrongly
   typed one decides one arm and is never contradicted. `x === undefined` and `x === 0` are among the most
   common predicates a minified bundle writes, so the type is not an edge of this mechanism, it is half of it.
   THE STORE HOLDS TEXT AND MUST GO ON HOLDING IT, which is why this is a tag beside the spelling rather than a
   value: a pin rides a per-flow constraint that is FROZEN into structurally-shared segments at every fork and
   parked while another flow runs, and a live JSValue crosses neither a fork's freeze, an instance, a session
   nor a park. (tag, §7.1.19 spelling) is a total encoding of every primitive this engine may name, and the
   read-back is the spec's own inverse — §7.1.4 ToNumber for a Number, run by the engine rather than by a
   hand-rolled parser. */
typedef enum {
    CONCOLIC_LIT_NONE = 0,   /* an Object or a Symbol: no spelling this engine may take — see literal_tok */
    CONCOLIC_LIT_STRING,
    CONCOLIC_LIT_NUMBER,
    CONCOLIC_LIT_BOOL,
    CONCOLIC_LIT_NULL,
    CONCOLIC_LIT_UNDEFINED,
    CONCOLIC_LIT_BIGINT
} ConcolicLit;
/* A comparison-result bool for a component whose IDL member IS a comparison. `kind` is what the member
   compares against and is STATED rather than assumed: it composes the predicate's key beside `tok`, so a
   component that compared against a number while this entry spelled a string would compose the key of a
   comparison against the string `"5"` — a different predicate, decided independently of the one the page's
   own `x === 5` decides, and pinning the source to two characters. */
JSValue     concolic_new_cmp(JSContext *ctx, const char *src, int op, ConcolicLit kind, const char *tok);
/* …AND ITS TWIN FOR A RELATION OVER TWO LIVE VALUES, either of which may be unknown — for a browser component
   whose own algorithm compares two operands (HTML §8.7's timer task source orders one expiry against another,
   and the expiry of a timer set with unknown external input is unknown). `op` NAMES THE SPEC RELATION being
   performed, because the interpreter's entry (concolic_rel_hook) takes quickjs's own opcode for the operator
   and quickjs exports no such number — a component that invented one would be spelling a second opcode
   namespace. The identity is composed HERE from that name and BOTH operands, so decide.c stays the one speller
   of a constraint key. The result is a predicate value to hand to solver_decide; it pins nothing (an ordering
   determines no value, and an equality against an unknown has none to pin to). Operands are BORROWED. */
JSValue     concolic_new_rel(JSContext *ctx, const char *op, JSValueConst a, JSValueConst b);
/* …and the same relation where the component names operand `a` by the question it stands for rather than by its
   value: a deadline on the event loop's clock, whose moment depends on how much work preceded it while the
   question (which timer or frame, against which arrival) does not. The key holds `a_name`; the example is still
   run over `a`'s value. `a_name` is borrowed and non-empty. */
JSValue     concolic_new_rel_named(JSContext *ctx, const char *op, const char *a_name, JSValueConst a,
                                   JSValueConst b);
/* …AND THE MINT OVER TWO PREDICATES, for a component whose own algorithm answers ONE boolean whose truth is
 * the conjunction of two undecided comparisons over DIFFERENT operand pairs — CSS Typed OM 1 §4.3.1 Common
 * Numeric Operations, and the CSSNumericValue Superclass's `equals`, over two items whose `value` internal
 * slots are two different unknowns. Binary; a fold over the pair gives the N-ary case, and this mint's set
 * semantics are what make the fold's shape not matter.
 *
 * WHY THE COMPONENT CANNOT ANSWER THIS ITSELF. It must hand ONE value back for the page's own `if` to fork
 * on. Deciding either comparison inside the member would fork from a plain C activation, which has no flow
 * base under it for a sibling to be snapshotted at, and would fork over a value the page may never branch on
 * at all. Deriving the answer from ONE operand through the builtin seam is worse: it would file the pair's
 * question under one conjunct's key, so `p ∧ q` and `p ∧ r` would be one constraint entry and the flow's
 * record of either would decide the other — the collapse §Solver-half's "keyed by the PREDICATE's own
 * identity … so the flow's record of one predicate decides that predicate and never its neighbour" forbids.
 *
 * THE IDENTITY IS THE SET OF CONJUNCTS, CANONICALLY ORDERED AND FLATTENED — the same rule
 * concolic_source_wrap_joint states for a joint provenance, and for the same reason. `∧` is commutative and
 * associative over booleans, so `p ∧ q`, `q ∧ p`, `(p ∧ q) ∧ r` and `p ∧ (q ∧ r)` name at most two
 * propositions between them and must name at most two keys. Without that, ONE flow could take the true arm
 * of `p ∧ q` and the false arm of `q ∧ p` — one proposition, two keys, a world holding both answers, every
 * arm in range and every assert on the path satisfied. The order is `strcmp` over the members' identities,
 * which are TEXT composed from program facts, so it is the same order on the flow that minted it, on the
 * flow that resumes it from the cold tier, and in the next session.
 *
 * A DUPLICATE IS DEDUPLICATED HERE WHERE A JOINT PROVENANCE'S IS A CRASH, AND THE DIFFERENCE IS WHO COULD
 * HAVE KNOWN. A joint domain's members are a list its caller ASSEMBLED, so a repeat is that caller having
 * lost track of its own inventory. These two are VALUES, and whether they are the same proposition is a
 * question about their identities that only this mint holds both of — pushing it back would put the
 * comparison in every caller, which is the one-fact-answered-from-many-places defect, and a fold over N
 * items is exactly the caller that cannot answer it. `p ∧ p` IS `p`, so a set that collapses to one member
 * comes back as that predicate rather than as a second key naming it.
 *
 * IT DECOMPOSES NOTHING, WHICH IS THE SOUND DIRECTION AND NOT A LIMITATION. The true arm of `p ∧ q` proves
 * both conjuncts and the false arm proves neither, and this engine files ONE entry for the conjunction and
 * reasons inside none of them: propagating the true arm into `p`'s own entry would need the SAT layer
 * §Re-execution forbids, and `p ∧ ¬p` therefore forks over a question that is unsatisfiable — which errs
 * toward MORE exploration, exactly the direction §Headless requires.
 *
 * IT CARRIES NO `src` AND NO `root`, AND THAT IS A POSITIVE STATEMENT RATHER THAN A DROPPED FIELD. Both are
 * facts about where BYTES entered and where an @S candidate substitutes; a conjunction is a boolean this
 * engine COMPUTED from two predicates that may be about two different holes, so there is no single answer
 * and naming one operand's would state half a provenance as the whole of it. The other predicate mints carry
 * them only because a PIN needs them, and a conjunction pins nothing.
 *
 * Both operands are BORROWED and must be unknown (an already-decided boolean is one the caller folds away by
 * handing back the other). The example is the real `&&` run on the two examples where both have one. */
JSValue     concolic_new_conj(JSContext *ctx, JSValueConst a, JSValueConst b);
/* THE PIN A TAKEN ARM CAN PERFORM, and nothing else — OPCMP_EQ/NE with the source and the concrete token, or
   OPCMP_NONE. An ordering answers NONE because it pins nothing (`x > 5` narrows a domain and determines no
   value; §Solver-half keeps that a domain-annotated shape rather than inventing a 6), and so does an equality
   whose OTHER side is also unknown, because there is no concrete value to pin to. The PREDICATE itself is not
   read through here: it lives in the value's identity, composed from the operator and both operands, which is
   what decide.c keys the constraint by.
   `pkind` IS THE TOKEN'S OTHER HALF and is answered wherever `ptok` is: a caller that took the spelling and
   not the kind is about to pin nine characters where the page proved `undefined`. It answers
   CONCOLIC_LIT_NONE exactly when the result is OPCMP_NONE. */
int         concolic_cmp(JSValueConst v, const char **psrc, ConcolicLit *pkind, const char **ptok);
/* …AND WHICH EQUALITY THE PAGE WROTE FOR IT, WHICH IS A FIFTH FACT ABOUT THE SAME OBSERVATION AND NOT A
   SPELLING OF THE OPERATOR. The four above say an arm determines something, what it determines, what that
   spells and which hole it is about; this says under WHICH ALGORITHM, and the answer changes what an arm is
   entitled to conclude. Asked only of a value `concolic_cmp` has just answered OPCMP_EQ for — a
   predicate that is not an equality has no algorithm and this aborts rather than inventing one, so "not an
   equality" is unrepresentable in the return type instead of being encoded as a member of it.
   IT IS NOT READ OFF THE IDENTITY. `cmp_op_ident` composes `==`/`===` into the predicate's key, so the
   algorithm is recoverable from that string — by MATCHING it, which is what §RUN-DON'T-MATCH forbids and what
   a key-format change would silently break. The fact is recorded as a fact. */
JSConcolicEqOp concolic_cmp_algo(JSValueConst v);
/* JSConcolicHooks.cmp — `op` names WHICH equality the program wrote (quickjs.h's JSConcolicEqOp), because
   §7.2.13 IsLooselyEqual and §7.2.14 IsStrictlyEqual disagree and this hook does two things that need the
   answer: it composes the operator into the predicate's IDENTITY (so `x == '1'` and `x === '1'` are two
   constraint entries rather than one deciding the other), and it RUNS the comparison on the operands' concrete
   examples to give the result its own. */
void        concolic_cmp_hook(JSContext *ctx, JSValue *sp, int is_neq, JSConcolicEqOp op);
/* §7.2.14 IsStrictlyEqual ( x, y ) for a component whose own algorithm tests an equality a page can also write:
   the predicate the page's `a === b` mints (concolic_cmp_hook), so the two are one constraint entry. A Boolean
   when neither operand is unknown. Operands borrowed; owned result. */
JSValue     concolic_strict_equal(JSContext *ctx, JSValueConst a, JSValueConst b);
/* §7.2.12 IsLessThan ( x, y, true ) as `x < y`, for a component whose own algorithm orders two values a page
   can also order (URL §6.2's sort() by "code unit less than", which is IsLessThan over two Strings): the
   predicate the page's `a < b` mints (concolic_rel_hook), so the two are one constraint entry. A Boolean when
   neither operand is unknown. Operands borrowed, and neither is an Object; owned result. */
JSValue     concolic_less_than(JSContext *ctx, JSValueConst a, JSValueConst b);
/* ECMAScript §22.1.3.24 String.prototype.startsWith over the unknown string `s`, for a component whose own
   algorithm decides the same question over the string's code units (Indexed Database §7.1's split): the value
   the page's `s.startsWith(prefix)` mints (concolic.c's member read and call), so the two are one constraint
   entry, with no page code run. Its example is the operation on `s`'s example. Operands borrowed; owned
   result, a Boolean where `s`'s example is determined. */
JSValue     concolic_starts_with(JSContext *ctx, JSValueConst s, JSValueConst prefix);
/* ECMAScript §22.1.3.23 String.prototype.split over the unknown string `s` with a one-byte separator, for the
   same kind of caller (Indexed Database §7.2's strictly split): the value the page's `s.split(sep)` mints, so
   its `length` and its elements are the members the page's own reads of that result name. Its example is the
   split of `s`'s example; an Array where that example is determined. Owned result. */
JSValue     concolic_split(JSContext *ctx, JSValueConst s, char sep);
/* ECMAScript §22.1.3.22 String.prototype.slice over the unknown string `s`, for a component that reads a part of a text it was
   given: the value the page's own `s.slice(from, to)` mints, in UTF-16 code units, `to` UINT32_MAX for the end. `example`
   (consumed) is that part of `s`'s example, or JS_UNDEFINED where it has none; the answer itself where the flow proved it.
   Owned. */
JSValue     concolic_slice(JSContext *ctx, JSValueConst s, uint32_t from, uint32_t to, JSValue example);
/* JSConcolicHooks.rel for < <= > >= — the ordering twin of cmp, and it composes its operator and BOTH operands
   into the result's identity exactly as the equality hook does. It composed neither, which made every ordering
   over one source ONE predicate: `parseInt(gCS(a).width) < 700` decided `parseInt(gCS(b).width) < 300`. */
void        concolic_rel_hook(JSContext *ctx, JSValue *sp, int op);
/* JSConcolicHooks.type_of — `typeof` an unknown is an unknown string, so the comparison forks. */
JSValue     concolic_typeof_hook(JSContext *ctx, JSValueConst v);   /* typeof of an unknown `v` */
JSValue     concolic_isarray_hook(JSContext *ctx, JSValueConst v);  /* IsArray of an unknown `v` */
/* `key in obj` and [[HasProperty]] over an unknown `obj` (JSConcolicHooks.has_property): an unknown Boolean */
JSValue     concolic_has_property_hook(JSContext *ctx, JSValueConst obj, JSValueConst key);
/* Whether `target` is the unknown `link` or on its chain (JSConcolicHooks.chain_holds); JS_UNINITIALIZED = `link`
   is not concolic. */
JSValue     concolic_chain_holds_hook(JSContext *ctx, JSValueConst link, JSValueConst target);
/* JSConcolicHooks.arith / .to_str — §7.1.4 ToNumber ( arg ) and §7.1.19 ToString ( arg ) over unknown input,
   answered by the OPERATOR (the conversion boundary owes C a real primitive). The result keeps the source; the
   example is the REAL op run on the operands' examples, or absent when there is nothing concrete to run.
   `.to_str` IS 22.1.1.1 String ( value ) AND NOT ToString EVERYWHERE, and the distinction is what keeps this
   from becoming a second name for concolic_builtin_hook: `String(x)` is the algorithm whose result IS the
   coercion, while every builtin that merely CONSUMES the string derives ITS OWN result from the operand, named
   by its own operation. The engine reaches that second derivation from the one sub-sequence all of them coerce
   through (step_tostring_run's JS_STEP_UNKNOWN), so there is one derivation per question rather than one hook
   per call site. */
void        concolic_arith_hook(JSContext *ctx, JSValue *sp, int op, int nops);
JSValue     concolic_tostr_hook(JSContext *ctx, JSValueConst v);
/* JSConcolicHooks.to_bool — §7.1.2 ToBoolean ( arg ) over unknown input, and §13.5.7's Logical NOT with
   it (`negate`). Same rule as .arith and .to_str: the operator answers because the conversion boundary owes C
   a real boolean, and for a concolic that boundary answers from the REPRESENTATION — an ordinary object, so
   `true`. The result carries the operand's own predicate as its BRANCH KEY with the polarity beside it, which
   is what makes `if (p)` and `if (!p)` one constraint entry; see concolic_branch_ident_c. */
JSValue     concolic_tobool_hook(JSContext *ctx, JSValueConst v, int negate);
/* JSConcolicHooks.key_read — `obj[x]` with an unknown key reads an unknown property. */
JSValue     concolic_key_read_hook(JSContext *ctx, JSValueConst obj, JSValueConst key);
JSValue     concolic_key_owner_hook(JSContext *ctx, JSValueConst key);
/* JSConcolicHooks.key_environment: whether every root member of the unknown `key` is an environment unknown
   (concolic_member_environment), which no party sets. */
bool        concolic_key_environment_hook(JSContext *ctx, JSValueConst key);
/* JSConcolicHooks.key_domain_stated / key_domain_holds / key_domain_missed — the String key domain an unknown
   key's facets state (leading bytes before its first hole, a length bound), whether a name lies in it, and the
   check made where an Object base's read is decided a miss over it. A component answering whether a supported
   name lies in the domain (JSClassExoticMethods.key_domain) asks key_domain_holds. */
bool        concolic_key_domain_stated(JSContext *ctx, JSValueConst key);
bool        concolic_key_domain_holds(JSContext *ctx, JSValueConst key, const char *s, size_t n);
void        concolic_key_domain_missed(JSContext *ctx, JSValueConst key);
/* JSConcolicHooks.string_unit_map: a replace of a set of characters over the unknown String `recv` states its
   result's type, code-unit class and length bound. */
/* JSConcolicHooks.string_domain, string_keep_prefix, string_class and string_length_reached (quickjs.h). */
int         concolic_string_domain(JSContext *ctx, JSValueConst v, JSValue *prefix, uint64_t tail_ascii[2],
                                   int *tail_wide);
JSValue     concolic_string_keep_prefix(JSContext *ctx, JSValue r, JSValueConst recv, uint32_t k);
void        concolic_string_class(JSContext *ctx, JSValueConst r, const uint32_t *pairs, int n);
/* States that the fresh unknown `v` is a URL component spelled with its delimiter `lead`: a String that is empty, or
   `lead` followed by at least one unit, as HTML §7.2.4's and URL §6.1's search and hash getters answer it, every unit
   lying in the `n` sorted inclusive pairs (url.h's url_component_units). With URL_LEAD_BARE `lead` alone is a value too,
   as URL §4.5's steps 6 and 7 serialize an empty component; with URL_LEAD_ALWAYS it also is, and the empty String is
   not, as an HTTP(S) URL's path. Asserts the example lies in that domain. */
typedef enum { URL_LEAD_GETTER = 0, URL_LEAD_BARE, URL_LEAD_ALWAYS } UrlLead;
void        concolic_state_url_component(JSContext *ctx, JSValueConst v, char lead, UrlLead kind,
                                         const uint32_t *pairs, int n);
int         concolic_string_length_reached(JSContext *ctx, JSValueConst v, JSValueConst s);
void        concolic_string_unit_map(JSContext *ctx, JSValueConst r, JSValueConst recv, const uint32_t *pairs,
                                     int n, int unicode, JSValueConst rep);
/* JSConcolicHooks.key_name — the real string an unknown key denotes (its shape), stable per source. */
JSValue     concolic_key_name_hook(JSContext *ctx, JSValueConst key);
/* JSConcolicHooks.key_value — that trade UNDONE, where a property NAME is handed back to the program as a
 * VALUE. `key_name` spends an unknown's provenance and domain to buy an atom, which is the honest price of
 * ECMAScript §6.1.7 The Object Type's "A property key is either a String or a Symbol." — an atom cannot carry
 * an unknown. It is the right price at every site that wanted BYTES (a lookup, a `@WHY`'s display form,
 * concolic_name_cstr's selector), and a LOSS at an ENUMERATION, which is the one site that wanted a VALUE:
 * `for (k in o)` and `Object.keys(o)` hand the composed bytes to the page, so `k === "admin"` is decided by
 * comparing two concrete strings and PRUNES an arm nothing contradicts, and `fetch("/api/" + k)` emits a
 * concrete path segment no run computed — §@H's wrong report rather than a partial one, one step worse than
 * the case it names, because nothing marks these bytes as a shape at all. §solver bans this shape by name in
 * the JSON.stringify case: taint is preserved, never a de-tainting placeholder.
 * Answers JS_UNINITIALIZED for every string this file did not mint for an unknown key, which is every atom the
 * parser, the bytecode and the engine's own vocabulary produce.
 *
 * NAMED RESIDUAL — NOT COVERED: four other conversions of a property name to a value the program observes.
 * §10.5.11 [[OwnPropertyKeys]] ( )'s CreateArrayFromList over a validated `ownKeys` trap result; the same
 * List built for a non-Proxy (`Object.getOwnPropertyNames`, `Reflect.ownKeys`); the `prop` ARGUMENT a Proxy
 * handler is called with; and §25.5.4 JSON.stringify ( value [ , replacer [ , space ] ] )'s key argument to a
 * replacer. Each still takes JS_AtomToValue, so each delivers the composed bytes. This entry is CORRECT for
 * what it covers and narrower than the rule, because the three §7.3.23 EnumerableOwnProperties ( obj, kind )
 * and §14.7.5.10.2.1 %ForInIteratorPrototype%.next ( ) seams hand their result straight to the page while the
 * ownKeys List re-enters §10.5.11 steps 7-22's own invariant checks, which read it back as keys — so routing it is a
 * question about that machine and not one line.
 * WHAT THE NEXT DIFF BUILDS: those four sites take quickjs.c's `js_enum_key_value` — the one speller the three
 * covered seams already route through — with §10.5.11's List asserted to survive its own re-read as the same
 * atom, since a restored unknown must spell the name it was minted from or the invariant check is comparing
 * two vocabularies.
 * HOW ITS ABSENCE SHOWS: `o[location.hash] = 1; Object.getOwnPropertyNames(o).forEach(k => fetch("/a/" + k))`
 * emits a concrete `@H` path segment carrying the shape text, where the same program written with
 * `Object.keys` emits a domain-annotated one. */
JSValue     concolic_key_value_hook(JSContext *ctx, JSValueConst name);
JSValue     concolic_builtin_hook(JSContext *ctx, JSValueConst v, const char *op, JSValue example);
/* …AND THE SAME DERIVATION OVER SEVERAL OPERANDS AT ONCE — the VALUE twin of concolic_new_rel, for a component
 * whose own algorithm COMPUTES a result from more than one operand and cannot say which of them decided it.
 *
 * IT EXISTS BECAUSE ONE-OPERAND DERIVATION IS THE WRONG ANSWER AND WAS WRITTEN DOWN AS SUCH. concolic_builtin_hook
 * composes `(operand, operation)`, so a component with two unknown operands had to pick one and name it, and two
 * flows differing only in the operand it did NOT pick then share a derivation identity — one constraint entry
 * for two propositions, so the second flow's gate is decided by the first's record. That is not a hypothesis:
 * core/html/html_progress.c and core/html/html_meter.c each carried a named residual asking for exactly this
 * entry, and CSS Typed OM 1 §4.3.1's arithmetic reaches it on its first line (`CSS.px(x).add(CSS.px(y))` is
 * defined as "the sum of the value internal slots", over two slots either of which may be unknown).
 *
 * THE IDENTITY IS THE OPERANDS **IN ORDER**, WHICH IS WHERE THIS PARTS COMPANY WITH concolic_new_conj. That mint
 * composes a flattened, sorted, deduplicated SET, and it is right to, because `∧` is commutative and
 * associative so `p ∧ q` and `q ∧ p` name ONE proposition. An arithmetic or spec-algorithm derivation is not:
 * `a - b` and `b - a` are two values, `min(a, b)` and `min(b, a)` are one value only for operations the caller
 * happens to know are commutative, and a mint that sorted would answer BOTH subtractions from one key — the
 * two-arms-of-one-proposition defect with the halves swapped. So the order the caller passes is the order the
 * key states, and a caller whose operation IS commutative gains nothing by sorting: two orderings of one
 * commutative operation are two keys for one value, which costs an extra frontier entry and decides nothing
 * wrongly, where one key for two values decides a gate the flow never asked about.
 *
 * IT IS ONE SPELLER WITH concolic_builtin_hook AND NOT A SECOND ONE. That entry is this composition at n == 1 —
 * `(ident, op)` under the same tag — and it now calls this, so a derivation named through either spelling
 * composes the same bytes and no existing constraint key moves. n MUST BE AT LEAST 1 and the DISPLAY shape is
 * the only thing that branches on it: `{x}.op()` reads as a method on the operand and is what every existing
 * one-operand derivation already renders as, while `op({x}, {y})` is the only honest rendering of a result
 * neither operand is the subject of.
 *
 * `op` NAMES THE SPEC ALGORITHM, not the C operator, for concolic_new_rel's reason: the name IS half the key,
 * so two different operations over one operand list must not compose to one identity.
 *
 * `src` COMES FROM THE FIRST UNKNOWN OPERAND, which is the rule concolic_arith_hook already applies to the
 * interpreter's own `x + y`. Matching it is the point: a component performing an addition and a page performing
 * the same addition must state the same provenance, or one @H record splits into two that do not compare.
 *
 * `root` IS THE SET OF THE UNKNOWN OPERANDS' ROOTS (derived_root_join), AND THIS SENTENCE USED TO SAY IT CAME
 * FROM THE FIRST ONE TOO. The two are different facts and the first-operand rule was right about only one of
 * them: `src` is where an @S candidate is INJECTED and a candidate is injected at ONE source read, while `root`
 * is where the bytes ENTERED and a value assembled from two sources entered through both. All three derivation
 * sites answer the root question one way, for the same reason the `src` rule gives — a component and a page
 * performing one addition must state one provenance. A derivation over ONE unknown composes to that operand's
 * root byte for byte, so nothing that was right has moved.
 *
 * The operands are BORROWED; `example` is CONSUMED and is the REAL operation run by the CALLER on the operands'
 * own examples (concolic_example) — never predicted here, and JS_UNDEFINED where any operand has none, because
 * @H never invents. Answers JS_UNINITIALIZED when NO operand is unknown, exactly as concolic_builtin_hook does
 * for a known operand: the caller already computed the answer and there is nothing to derive. */
JSValue     concolic_new_derived(JSContext *ctx, const char *op, const JSValueConst *operands, int n,
                                 JSValue example);
/* concolic_new_derived, keeping the operands for concolic_kept_operands: for a component that states an identity
   of its own algorithm over them (URL §4.4 URL parsing maps §4.5 URL serializing's output back to its record)
   or decides a fact from them, never for an example, which the caller computes. Borrowed operands, consumed
   `example`. */
JSValue     concolic_new_derived_kept(JSContext *ctx, const char *op, const JSValueConst *operands, int n,
                                      JSValue example);
/* The operands `v` was derived from where concolic_new_derived_kept minted it by `op`, in `*out` (borrowed,
   `v`'s), answering their count; 0 for any other value. Side-effect-free. */
int         concolic_kept_operands(JSValueConst v, const char *op, const JSValue **out);
/* Whether `v` is a §13.15.3 string concatenation, with its two sides in `side` (borrowed, `v`'s): a concolic, or
   undefined for the one side that is the page's own bytes, which `*lit` names. */
int         concolic_concat_sides(JSValueConst v, JSValueConst side[2], const char **lit);
/* A run of a value's units after the page's own bytes at its start: `read` (borrowed) a whole read of a declared
   address component, or of its getter, whose value begins with `prefix` (`/` the path, `?` the query, `#` the
   fragment) or, for the last two, is empty; `led` is 0 for a path without its first `/`. With `read` undefined, the
   `bytes` (UTF-8, owned) every world holds there. */
typedef struct { JSValueConst read; char prefix; char led; char *bytes; } ConcolicPart;
/* The unknown `v`'s spelling after the page's own bytes at its start (concolic_page_prefix) as parts, back to back and
   in order, whether or not it holds an example; answers how many, and -1, holding nothing, where it has more than `cap`
   of them or holds any other unknown (a slice, another source). concolic_parts_free frees the parts' bytes. */
int         concolic_component_parts(JSValueConst v, ConcolicPart *parts, int cap);
void        concolic_parts_free(ConcolicPart *parts, int n);
/* What an unknown's value holds after the page's own bytes at its start (concolic_page_prefix), in every world: its end
   or a unit of `delims` (ASCII), the same behind the spelling of one or more Numbers, or in some world other units. */
typedef enum { CONCOLIC_REST_ENDS, CONCOLIC_REST_NUMBER, CONCOLIC_REST_ANY } ConcolicRest;
ConcolicRest concolic_rest_after_prefix(JSValueConst v, const char *delims);
/* The value of the first tuple named `name` in the application/x-www-form-urlencoded list (URL §5.1) parsed from
   the unknown string `list`, as `op` reads it. Where `list` is a declared query's own bytes or a derivation of an
   address component, the value is its own identity and delivery root, `<list's shape>[key]`, a keyed row
   (concolic_declare_keyed_source) over that component: the payload rides it as that tuple's value, `key` being
   the name's URL §5.2 serialization. Otherwise it is concolic_new_derived over (list, name). Operands borrowed, `example` consumed. */
JSValue     concolic_new_urlencoded_value(JSContext *ctx, const char *op, JSValueConst list, JSValueConst name,
                                          const char *key, JSValue example);
/* The component that claims keyed rows and its URL §5.2 tuple-value serializer, which a candidate's delivery
   runs; registered once per agent, cleared with NULL, NULL at the claimant's release. */
void        concolic_set_tuple_serializer(const char *component, char *(*serialize)(const char *s, size_t n));
/* Declare the getter row `src` over the base row `parent` its own `component` declared: a getter whose answer that
   component computes from the parent's read (HTML §7.2.4's search over URL §4.1's query). A candidate solved at
   the row is delivered at the parent, its payload being the component's bytes, and the row inherits the parent's
   encode set, delimiter and mechanism. Given back with the component's other rows. */
void        concolic_declare_getter_source(const char *component, const char *src, const char *parent);
/* The read of the getter declared over the address component `component` is the unknown read of (borrowed): "" for a
   null or empty query or fragment, else the delimiter and the component's bytes (HTML §7.2.4's and URL §6.1's pathname,
   search and hash getters). It is a source read of the getter's row, one value however the page reached it, so a pin,
   a facet and a record name it as they name any source. A getter's own read answers itself. */
JSValue     concolic_component_getter(JSContext *ctx, JSValueConst component);
/* The value the running flow pinned the getter row `src` to (concretize-on-pin), or JS_UNINITIALIZED for none:
   the component owner answers its component's read with the pin's preimage under the getter, so every getter over
   that component agrees with the pinned one. Owned. */
JSValue     concolic_getter_pin(JSContext *ctx, const char *src);
/* URL §4.5 "URL serializing"'s step 6 or 7 over the unknown read `component` of a declared address component:
   a derivation that concolic_component_parts names as that component's whole read. Borrowed `component`,
   consumed `example` (the step run on the component's example). */
JSValue     concolic_new_component_serialized(JSContext *ctx, JSValueConst component, JSValue example);
/* Declare the keyed row `src`: the tuple named `key` (serialized) in the declared component `parent`. A row is a
   derivation of its root's identity, its parent and its key, so a cold-resumed candidate re-declares it from
   those before it is installed; declaring an existing row is a no-op. */
void        concolic_declare_keyed_source(const char *src, const char *parent, const char *key);
/* The component that claims named-access rows and its composer: the markup whose parse makes HTML §7.2.2.3's
   named access along `path` (dot-joined: the named object, then each member read off it) reach a value that
   stringifies to `href`; owned, or NULL for a path it refuses. Registered once per agent, cleared with NULL. */
void        concolic_set_markup_composer(const char *component, char *(*compose)(const char *path, const char *href));
/* Declare the named-access row `src`: the element named along `path` in the markup carried by the declared row
   `parent`. A derivation of those three, re-declared for a cold-resumed candidate; existing rows are a no-op. */
void        concolic_declare_named_source(const char *src, const char *parent, const char *path);
/* The found arm of a named access for `name_c` (the String `name`) over the unknown `markup`: rooted at a
   named-access row where the markup's root is a declared, non-named row, else a derivation over (markup,
   name). A member read off it (concolic_exotic_get) roots at the row one member longer. Borrowed operands. */
JSValue     concolic_new_named_access(JSContext *ctx, JSValueConst markup, JSValueConst name, const char *name_c);
/* Declare the JSON row `src`: the JSON text carried by the declared row `parent` whose value at `path` (members
   joined by `.`, each spelled as a row segment; "" for the whole value) is the payload String. A derivation of
   those three, re-declared for a cold-resumed candidate; existing rows are a no-op. */
void        concolic_declare_json_source(const char *src, const char *parent, const char *path);
/* JSConcolicHooks.json_parse: ECMAScript §25.5.2 JSON.parse ( text [ , reviver ] ) step 4's value over the
   unknown `text` (borrowed) with no callable reviver, `value` (consumed) its example. Where `text` is a
   cross-document message's data or a member of it, the value is the ParseJSON node of that member structure
   (concolic_members_each), rooted at the message. Where `text`'s root otherwise declares one source its delivery
   composes (a derived row only as `text`'s own bytes), the value roots at a JSON row over that source, and a
   member read off it (concolic_exotic_get) roots at the row one member longer. Otherwise it is
   concolic_new_derived over `text`. Either way it is a JSON value (concolic_mark_json_value). */
JSValue     concolic_new_json_parse(JSContext *ctx, JSValueConst text, JSValue value);
/* The derived rows of `root` and of each of the `n` further sources `more` (concolic_set_gates' sources), each
   chain source to base, as text concolic_declare_source_chain re-declares (owned), or NULL where none has any.
   What a parked delivery or a recipe carries, so the rows it is composed through exist before it is installed. */
char       *concolic_source_chain(const char *root, char *const *more, int n);
void        concolic_declare_source_chain(const char *chain);
/* `payload` behind `lead` filler units, composed through `root`'s derived rows down to its first keyed row or its
   base, behind `head` where it reached the base: the bytes a PoC states beside its deliveryKey. Owned. */
char       *concolic_candidate_poc(const char *root, const char *payload, const char *head, int lead);
/* concolic_new_derived over the elements of the array `list`, which is borrowed. */
JSValue     concolic_new_derived_list(JSContext *ctx, const char *op, JSValueConst list, JSValue example);
struct JSUnknownPiece;
/* The value one unknown run of a buffer source stands for (quickjs-step.h's JS_BufferSourceUnknowns): a codec
   image's run is derived from (unknown, position, length) through `<codec>[]` — at length 1 the element read's
   own derivation, with the byte for its example — and any other run is its span's unknown. `window` is the
   source's window bytes. Owned. */
JSValue     concolic_buffer_run(JSContext *ctx, const struct JSUnknownPiece *u, const uint8_t *window);
/* The operands a derivation over the bytes of the buffer source `src` is keyed on, as an array in byte order:
   each unknown run's concolic_buffer_run value, and each concrete run as a string naming its length and
   digest, so two windows differing in any byte compose two identities. JS_UNDEFINED when no byte is unknown,
   unless `always`, which answers the concrete runs alone. `*example` says every unknown run's bytes in
   `window` (the `len` bytes of src's window) are its example. Owned. */
JSValue     concolic_buffer_operands(JSContext *ctx, JSValueConst src, const uint8_t *window, size_t len,
                                     bool always, bool *example);
/* THE BYTES A DOM MEMBER NEEDS FROM AN ARGUMENT THAT MAY BE UNKNOWN — a selector, an attribute name, a class
   token, an id. An unknown denotes its SHAPE (a real string, stable per source, the key_name rule); anything
   else converts normally. OWNED either way: free with JS_FreeCString. */
const char *concolic_name_cstr(JSContext *ctx, JSValueConst v);
/* EQ true-arm: `src` now reads `val` (a real @H value) FOR THIS FLOW; concolic_pin's store (NULL `src`: demand).
   `root` IS RECORDED BESIDE IT AND IS A DIFFERENT FACT — where the pinned bytes ENTERED the program, which a
   derivation never changes (solver/concolic.h's `concolic_root_c`). The pin itself is keyed by the value's own
   identity, because that is what a later read of THAT value concretizes through; the root is written as a
   separate mark under the root's own key so a question about the SOURCE — has this flow demanded a particular
   value of it — is answerable without walking the chain and without a second reading of the pin. The two must
   not be one entry: `event.origin.toLowerCase() === X` pins the DERIVED value, and writing `X` under
   `message.origin` would make a later read of `event.origin` itself answer the lowercased token.
   `kind` SAYS WHAT `val` SPELLS, and the two are one argument in two halves — see ConcolicLit. The store may
   only hold what the read-back can mint back as the REAL value, so this refuses a kind it cannot reproduce
   rather than recording a spelling for it: a source that is not pinned simply forks again at its next gate,
   which is sound and is what the engine did before any pin existed.

   `algo` NAMES WHICH EQUALITY HELD, AND IT DECIDES ONLY ONE OF THE TWO WRITES ABOVE. They are one ACT and
   they are not one DECISION: the value pin is a DETERMINATION, and the root mark is a DEMAND.
   UNDER `===` THE HOLDING ARM DETERMINES THE VALUE. §7.2.14 IsStrictlyEqual ( x, y ) step 1 is "If
   SameType(x, y) is false, return false", so the arm is reachable only where the operand IS the token.
   UNDER `==` IT DETERMINES NOTHING, FOR EVERY KIND THIS STORE CAN SPELL, and that is a reading of §7.2.13
   IsLooselyEqual ( x, y )'s fourteen steps rather than a caution. Step 2 is "If x is null and y is undefined,
   return true" and step 3 its converse, so `x == undefined` holds for BOTH of two values. Steps 5 and 6 admit
   a String against a Number token and the reverse; steps 9 and 10 send a Boolean through ToNumber; steps 7 and
   13 admit a BigInt. And step 12 — "If x is an Object and y is either a String, a Number, a BigInt, or a
   Symbol, return ! IsLooselyEqual(? ToPrimitive(x), y)" — admits an OBJECT against every token kind there is,
   by running the PAGE's own valueOf. So the holding arm leaves a SET in every case, and pinning one member of
   it picks a WITNESS: §@H's line is whether a VALUE was determined, never whether a constraint was, and
   choosing `undefined` out of {undefined, null} is the same fabrication as inventing 6 for `x > 5`.
   IT IS WORSE THAN A WRONG REPORT BECAUSE OF CONCRETIZE-ON-PIN. A pinned source reads back as the pinned
   value, so every LATER branch over it is decided by running the real predicate instead of forking — the
   witness does not merely get emitted, it deletes the sibling world the run never contradicted. An absent pin
   forks and explores both; a wrong one decides an arm nothing downstream can contradict.
   THE DEMAND IS MADE UNDER BOTH, AND REFUSING IT WOULD MANUFACTURE A FALSE PoC. `if (e.origin == TRUSTED)` is
   a spelling real handlers write, and a principal is a String while the token is a String — so §7.2.13 step 1
   ("If SameType(x, y) is true, then … Return IsStrictlyEqual(x, y)") hands that comparison straight to
   §7.2.14, and the check is exactly as unforgeable cross-origin as `===`. `concolic_principal_pins` reads
   this mark and solve.c parks the finding on it as a sender demand, so gating the mark on the algorithm too
   would hand every loose origin check to a delivery from an attacker-owned origin, a PoC that cannot fire.
   The demand is that the flow required a particular value OF the principal; that a loose
   equality bounds rather than determines it does not make it less of a demand.
   AN UNSTATED ALGORITHM TAKES THE REFUSED ARM. JS_CONCOLIC_EQ_LOOSE is quickjs.h's zero, so a caller that
   forgets refuses the value and keeps the demand — forgetting is not a way to be exempted.
   THE NARROWING THE LOOSE ARM DID OBSERVE IS FILED ELSEWHERE, and this function is not where a reader should
   look for it. Refusing the VALUE is the whole of what this line does; the SET §7.2.13 leaves is a real fact
   the flow observed and `concolic_looseeq` below records it, keyed by the operand's identity rather than
   by the `src` a read concretizes through — which is the reason it is a separate recorder and not a third
   state here. So the two arms of one loose gate now state one thing each: the failing arm an exclusion, the
   holding arm the predicate that held.
   NAMED RESIDUAL — A BIGINT IS NOT PINNED. What is not covered: `x === 5n` on its true arm records nothing, so
   a bundle gating on a BigInt literal re-forks every later branch over that source instead of deciding it.
   What the next diff builds: a quickjs export that mints a BigInt from its §6.1.6.2.21
   BigInt::toString ( x, radix ) spelling — §7.1.16 StringToBigInt ( string )'s own inverse. The widest thing
   quickjs.h exports toward a BigInt is JS_NewBigInt64, so an arbitrary-precision literal has no route back
   into a value at all and the int64-only half-route would make the pin depend on the literal's MAGNITUDE,
   which is a value-dependent behaviour split rather than a narrower mechanism. How its absence would show: two
   sibling flows for every repeated `===` against one BigInt-valued source, where a string-valued source
   produces one; the fork census names the predicate. */
int         concolic_pin_store(const char *src, const char *root, ConcolicLit kind, const char *val,
                               JSConcolicEqOp algo);   /* 1 when the value was written, 0 when refused */
/* THE PIN A HOLDING EQUALITY MAKES, asked of the comparison result `cmp` on the arm where it holds (decide.c).
   It names the value the page compared and nothing that value was derived from: a subject that owns its `src`
   (a source read, a member read, a call result) is pinned under `src` through concolic_pin_store above, while
   a derivation (`'x-' + t === 'x-dark'`, `x * 2 === 10`) pins nothing, so no read of `t` or `x` answers the
   derivation's token. The demand on the root is made in both cases. Asserts the comparison stated which of the
   two its subject is. Answers concolic_pin_store's 1 where a value was written, 0 otherwise. Only this and the
   store's own selftests call concolic_pin_store, because only they know `src` names the compared value. */
int         concolic_pin(JSValueConst cmp);
/* The pin concolic_pin just wrote off `cmp` stands on an arm no example of this run confirmed (decide.c), so it is
   an assumption: concolic_witness_set states it with `assumed` set. */
void        concolic_pin_note_assumed(JSValueConst cmp);
/* What a holding test over a value's §7.1.19 ToString ( arg ) determines, where the test is the engine's rather
   than the page's: an attribute holds the ToString of the value written into it (DOM §4.9 through Web IDL
   §3.2.10 DOMString's "Let x be ? ToString(V)"), and Selectors 4 §6.1's `[att=val]` holding says that ToString
   is exactly `s`. That is filed under the value's identity, for every value, and concolic_pin_bytes reads it.
   It determines the value itself only where one member of its type set spells `s`: never for an Object or a
   Function (§7.1.19's ToPrimitive reaches the value's own methods, and an Array's join spells any string), and
   not where `s` is a spelling a Null, Undefined, Boolean, Number or BigInt in the set could produce; where it
   does, the value's own `src` is also pinned to the String `s` under §7.2.14's determination. A derivation
   owns no `src` and pins nothing. Answers 1 where the source pin was written, 0 otherwise. Asserts `v` is a
   concolic with an identity, and that the flow had not determined another ToString for it.
   Named residual. Not covered: the page's own equalities do not read the identity's determination, so after
   `[a="dark"]` holds over a value whose type set admits an Object, `v === "light"` still forks a holding arm
   the determination contradicts. Next diff: concolic_cmp's strict equality against a String literal decided
   false by a ToString determination that differs from it. Absence shows as: a world whose attribute matched
   one string while its page's own equality held for another. */
int         concolic_pin_tostring(JSValueConst v, const char *s);
/* AN EQUALITY THIS FLOW'S OWN DECIDED PREDICATES ENTAIL, filed as holding without a fork: its branch key decided
   true and its pin written (concolic_pin), so every later read of the compared value answers the literal —
   concretize-on-pin, as decide.c's holding arm files it. For a component whose algorithm knows the entailment
   (Indexed Database §7.2: a decided `path.startsWith("a.")` makes `path.split(".")[0]` "a"). `eq` is what
   concolic_strict_equal minted against a literal; asserts the flow had not decided it false. */
void        concolic_entail(JSValueConst eq);
/* The pin itself: 1 with the literal's kind and spelling (borrowed from the constraint until it next changes),
   0 when the running flow pinned nothing at `src`. */
int concolic_src_pin(const char *src, ConcolicLit *kind, const char **val);
/* A SOURCE'S TYPE FACET: the types (CONCOLIC_TYF_* bits, §6.1's language types with Object split by [[Call]] as
   §13.5.3.1 typeof splits it) the running flow has not proved its value cannot take. An equality's outcome
   narrows it on both arms where the compared value owns its `src` (a source or member read): a typeof result's
   equality by §13.5.3.1's row for its operand, a `==` by the steps of §7.2.13 IsLooselyEqual ( x, y ) over the
   token, a `===` by §7.2.14 IsStrictlyEqual ( x, y ). decide.c files each equality arm through
   concolic_equality_facet, which answers 1 for a typeof outcome, never itself pinned or excluded; the facet is
   per flow, lives in the constraint under the source's `src`, and narrows every later reading of its type (a
   typeof answers once one row remains). concolic_types answers the facet for `src`. */
enum { CONCOLIC_TYF_UNDEFINED = JS_LANG_TYPE_UNDEFINED, CONCOLIC_TYF_NULL = JS_LANG_TYPE_NULL,
       CONCOLIC_TYF_BOOLEAN = JS_LANG_TYPE_BOOLEAN, CONCOLIC_TYF_STRING = JS_LANG_TYPE_STRING,
       CONCOLIC_TYF_SYMBOL = JS_LANG_TYPE_SYMBOL, CONCOLIC_TYF_NUMBER = JS_LANG_TYPE_NUMBER,
       CONCOLIC_TYF_BIGINT = JS_LANG_TYPE_BIGINT, CONCOLIC_TYF_OBJECT = JS_LANG_TYPE_OBJECT,
       CONCOLIC_TYF_FUNCTION = JS_LANG_TYPE_FUNCTION, CONCOLIC_TYF_ALL = JS_LANG_TYPE_ALL };
/* The types of a value ECMAScript §25.5.2.1 ParseJSON ( text ) produces: null, a Boolean, a Number, a String or
   an Object an array or object literal defines. */
#define CONCOLIC_TYF_JSON (CONCOLIC_TYF_NULL | CONCOLIC_TYF_BOOLEAN | CONCOLIC_TYF_NUMBER | CONCOLIC_TYF_STRING | \
                           CONCOLIC_TYF_OBJECT)
int         concolic_equality_facet(JSContext *ctx, JSValueConst cond, int holds);
/* Whether the equality `cond` records holds, as far as the compared value's facet decides it: 1 or 0 where the
   facet leaves only one arm's types (`typeof d === 'string'` once `d == null` held answers 0), -1 where both
   arms stay open or the compared value owns no `src`. Runs no page code. */
int         concolic_equality_outcome(JSContext *ctx, JSValueConst cond);
/* A SOURCE'S LANGUAGE FACET: a component's algorithm decided, by forking over unknown input, whether the String
   it converted the source to is a member of a language that algorithm defines (a valid key path, a valid
   suffix). The language is the component's recognizer over UTF-8 bytes with one String in it and one not, which
   the @S composer draws from; `member` is the arm the flow took. Filed on `v`'s own src in the running flow's
   constraint, where concolic_equality_outcome reads it: a strict equality against a String the facet excludes
   takes only its failing arm. Up to 16 languages per agent.
   Named residual. Not covered: a value that does not own its src (a derivation) files nothing. Next diff: a
   derivation files under its own identity. How its absence shows: a strict equality over a value derived from
   such a source keeps an arm the source's language excludes. */
typedef struct {
    bool       (*in)(const char *s, size_t len);
    const char  *member, *nonmember;
} ConcolicLang;
void        concolic_lang_file(JSValueConst v, const ConcolicLang *lang, int member);
/* Whether `tok` can be `src`'s String under the language facet the running flow filed on it (1 where none is). */
int         concolic_lang_admits(const char *src, const char *tok);
/* The exemplar of each language the running flow filed `src` in or out of, in filing order: its member where
   the flow filed it in, its nonmember where out. Borrowed; returns how many were written, at most `cap`. */
int         concolic_lang_exemplars(const char *src, const char **out, int cap);
/* An ordering against a finite Number narrows its subject's type facet on the arm the flow took (`holds`): no
   arm admits a Symbol and a holding one no Undefined (§7.2.12 IsLessThan ( x, y, leftFirst )). A call through a
   member read narrows the parent at the call itself (concolic.c's tyf_callable_member). */
void        concolic_ordering_facet(JSValueConst cond, int holds);
/* A component's own fork over an unknown's type (Web IDL §3.2.25's arms) narrows its type facet on the arm the
   flow took to `admitted` (CONCOLIC_TYF_* bits), where the value owns its src. */
void        concolic_type_facet_file(JSValueConst v, unsigned admitted);
int         concolic_cmp_is_typeof(JSValueConst cond);
unsigned    concolic_types(const char *src);
/* A DECLARED ROOT'S MEMBER STRUCTURE, as the member reads this session minted: every read under `root` with its
   `src`, its identity and its member path from the root (the root's own row has length 0). `parse` marks a
   node that is ECMAScript §25.5.2.1 ParseJSON's value over its parent's String (concolic_new_json_parse), its
   last path segment naming the operation rather than a member. A fact about naming rather than a world, so it
   answers every flow; what one flow decided about each read is asked of the constraint by its `src` (a pin,
   concolic_typeof_rows) or its identity (concolic_value_truth). Borrowed for the visit, in filing order. */
typedef void (*ConcolicMemberVisit)(const char *src, const char *ident, const char *const *path, int n, int parse,
                                    void *ud);
void        concolic_members_each(const char *root, ConcolicMemberVisit visit, void *ud);
/* Is `src` a member read filed under `root` in that structure? */
int         concolic_member_of_root(const char *src, const char *root);
/* The truthiness the running flow decided for the value with identity `ident` (a branch on it, or on its
   negation, which shares its key): 1, 0, or -1 when undecided. */
int         concolic_value_truth(const char *ident);
/* What the running flow assumed, as solver/witness_set.h's persistent set, a new reference: every pin (the source
   path it is keyed under, the §7.1.19 ToString ( argument ) spelling of the operand the page's equality wrote, its
   kind, and whether its arm is one no example of this run confirmed, concolic_pin_note_assumed) and every assumed
   decision, each as its nearest copy states it. Frozen segments keep their sets, so a call adds the head's entries
   and those of segments no earlier call reached; `*visited` is how many entries it added. Must not be called while
   no flow's constraint is installed. */
struct WitSet *concolic_witness_set(long *visited);
/* AN ASSUMED DECISION THAT DETERMINED NO VALUE — the other half of what a flow assumed. A pin states an arm
   that determined a value; an ordering, a failed or loose equality, a call predicate, a truthiness test or a
   native operation's completion determines none, and an arm no observation of this run established (the
   flow's own example contradicts it, or there is no example) is an assumption the pin store cannot state. It
   is recorded as the decision taken, never as a value.
   BRANCH: `spelling` is the condition's shape and `taken` its §7.1.2 ToBoolean ( argument ) on this path.
   OUTCOME: `spelling` is `op(operand)` and `taken` the completion index the asking machine declared.
   REQUEST: a request nobody sent, `spelling` its `METHOD address`, and `taken` 0 where the path went on as if it had
   failed, 1 as if a server had answered; a condition alone (concolic_conditions_each). */
typedef enum { CONCOLIC_DECISION_NONE = 0, CONCOLIC_DECISION_BRANCH, CONCOLIC_DECISION_OUTCOME,
               CONCOLIC_DECISION_REQUEST } ConcolicDecision;
/* What an assumed decision is over: one bit per population some member of its subject's root belongs to, so a
   mixed root states each. `state` is a precondition the observed world does not hold (concolic_root_assumable_any),
   `attacker` a declared delivery (concolic_root_delivered_any), `driven` a hole a drive of code the page never
   called minted (CONCOLIC_WHOSE_INSTRUMENT: an argument, the receiver or a closure binding), and `world` where it is
   over none of the three: what this visit held or nothing read an example of. A witness lists no decision over `world`
   alone, which is a condition a proof states (concolic_conditions_each). */
#define CONCOLIC_DECISION_OVER(X) \
    X(CONCOLIC_OVER_STATE,    "state") \
    X(CONCOLIC_OVER_ATTACKER, "attacker") \
    X(CONCOLIC_OVER_DRIVEN,   "driven") \
    X(CONCOLIC_OVER_WORLD,    "world")
#define CONCOLIC_OVER_BIT(id, word) id##_BIT,
enum { CONCOLIC_DECISION_OVER(CONCOLIC_OVER_BIT) CONCOLIC_OVER_COUNT };
#undef CONCOLIC_OVER_BIT
#define CONCOLIC_OVER_MASK(id, word) id = 1u << id##_BIT,
typedef enum { CONCOLIC_DECISION_OVER(CONCOLIC_OVER_MASK) } ConcolicOver;
#undef CONCOLIC_OVER_MASK
/* The report word of population bit `bit` (below CONCOLIC_OVER_COUNT, asserted). */
const char *concolic_over_word(int bit);
/* decide.c's note on an unobserved or contradicted branch arm that pinned nothing: `key` is the branch's constraint key,
   whose truth decide_arm has recorded as `arm` (asserted), `shape` the condition's display shape, `neg`
   the polarity between the condition and its predicate and `over` its ConcolicOver bits (nonzero, asserted). The
   first spelling of one key is kept, with its population. `open` is the condition kind a proof states the arm by
   (concolic_conditions_each), a static string, or NULL for an arm the path's priced decisions state or an earlier
   one implies. */
void concolic_note_assumed_branch(const char *key, const char *shape, int arm, int neg, unsigned over,
                                  const char *open);
/* …and on an outcome walk that settled on a completion other than the machine's declared real one (or the
   machine declared none): `key` is the settled completion's outcome key, whose truth outcome_settle has
   recorded as 1 (asserted). */
void concolic_note_assumed_outcome(const char *key, const char *op, const char *operand_shape, int completion,
                                   unsigned over, const char *open);
/* …and on a request nobody sent, which the path went on over (engine.c): `request` its `METHOD address`. */
void concolic_note_unsent(const char *request, int answered);
/* The running path's decisions over attackers' sources, the arms it assumed of them and the values it pinned them to, as one
   digest: equal for two paths that decided the same of them, in whatever order. For a `src` that is one event of a sequence
   its own event is read as the sequence (concolic_event_normal) and the other events' decisions are left out. */
uint64_t    concolic_attacker_arms(const char *src);
/* The conditions a proof on the running flow's path holds under beside its priced decisions (flow_priced_each): every arm
   no observation of this visit picked, by the kind noted with it, and every value the path pinned on such an arm at a
   source no gate delivers. `name` is
   the condition as the page wrote it with the arm the path took. Kinds: `held-arm` (against what this visit
   holds), `unread-arm` (nothing this visit read tells which way), `input-arm` (an attacker's source the world does not
   deliver), `request-failed` and `request-answered`. */
void concolic_conditions_each(void (*cb)(void *ud, const char *kind, const char *name), void *ud);
/* Visits every decided truth the running flow's constraint holds, once per key: the head and every frozen segment
   under it, where an entry a nearer copy of its key shadows is visited only as that copy, in the chain's order.
   Hands over the key, its truth, and whether it was taken on its example's arm (concolic_branch_seen), borrowed
   for the visit, and asserts the store's own invariants on every entry it reads. The visitor must not write the
   constraint. */
typedef void (*ConcolicTruthVisit)(const char *key, int truth, int seen, void *ud);
void concolic_truths_each(ConcolicTruthVisit visit, void *ud);
/* The subject of a comparison result: the identity (concolic_ident_c) of the unknown operand the predicate is
   about, borrowed: the key every domain row about that operand is filed and read under, so a check reaches
   every later read of the same value whichever variable, parameter or property holds it, and two values whose
   display shapes coincide (`o["a.b"]` and `o.a.b`) never share a row. Present exactly when the pin is
   (concolic_cmp answers something other than OPCMP_NONE) and the operand has an identity. */
const char *concolic_cmp_subject(JSValueConst v);
/* The same operand as the value whose example the contradicting arm proves wrong (concolic_contradict_example's
   key): equal to concolic_cmp_subject on an equality hook's result, and NULL on a component's own member
   comparison, which has no minted operand, and when both sides are unknown (the contradicting arm proves one
   example wrong and never which). Borrowed. */
const char *concolic_cmp_subject_ident(JSValueConst v);
/* THE NEGATIVE HALF OF THE EQUALITY OBSERVATION — the arm concolic_pin does NOT cover, and it is an
   OBSERVATION rather than an absence.
   Forced multi-path execution runs BOTH arms of every equality gate, so each `x === "admin"` in a bundle
   produces exactly one pinned flow and exactly one flow that has PROVEN `x != "admin"`. The pin rides the
   value as its example; the negation had nowhere to go, so the arm the tool exists to explore — the one that
   is not the value the code happened to test for — reported its parameter with the SAME BYTES as a parameter
   nothing constrained at all. §Solver-half calls that a wrong report and not a partial one, because the
   report's silence about the gate is read as the positive statement "anything goes".
   It is keyed by the value's identity (concolic_cmp_subject), not by its `src`.
   `tok` is the concrete side of the equality — a value the code WROTE, never one this engine chose, so
   recording it invents nothing. Repeats are idempotent.
   IT DOES NOT TRAVEL THROUGH A DERIVATION, AND THAT IS THE ANSWER RATHER THAN THE GAP. A gate over `x` is a
   fact about `x`; the request may carry `encodeURIComponent(x)`, which is a different value with a different
   identity and therefore a different key, so nothing is filed under it. Propagating the parent's exclusion onto
   the child would be a claim the run never made — `x.length !== 3` says nothing whatever about `x` — and it
   is exactly the recorded transform-expression §Re-execution forbids, arriving as a convenience. The
   constraint on the transformed value is observed the only way it can be: by the flow branching on IT. */
void        concolic_exclude(const char *ident, const char *tok);
/* THIS FLOW TOOK AN ARM THE VALUE'S OWN EXAMPLE CONTRADICTS, so the value answers with no example on this
   path — §Learning-from-replies' "the forced sibling drops the contradicted example, so only gate-DEPENDENT
   values degrade to a shape while gate-independent values stay concrete". `ident` is the VALUE's identity
   (concolic_ident_c), never its source: a derived value carries its OPERAND's `src`, so keying by source would
   silence the operand too, which is the chain-inversion §Re-execution forbids arrived at by accident. The fact
   is per-flow and rides the same constraint chain as a pin — inherited by a fork, carried across a freeze, and
   re-derived by a replay, because a resumed flow re-reaches the branch that proved it.
   IT DOES NOT REACH BACK. A value computed BEFORE the branch baked its example in on a prefix both arms share
   and keeps it; only reads TAKEN AFTER the gate degrade, which is what makes the sentence above true of
   gate-dependent values and false of gate-independent ones. */
void        concolic_contradict_example(const char *ident);
/* The identity of the read whose string domain answers for `v`: the getter read of the one URL-carried address
   component `v`'s root declares, when no candidate delivers that component in this world. Owned; NULL otherwise. */
char       *concolic_propose_read(JSValueConst v);
/* How many substring and program facets this flow has filed on the read whose identity is `read`. */
int         concolic_read_facets(const char *read);
/* This flow took an arm its source's example contradicts, over the read whose identity is `read`
   (concolic_propose_read), and every fact that arm proved about the read is filed on it: the string domain of
   that read proposes the component's example, composed as the flow's next work (concolic_propose_step) before
   its next opcode; `nonempty` where the arm proved the read is not "". Clears the example an earlier proposal
   gave the component. */
void        concolic_propose(const char *read, int nonempty);
/* This flow took the arm where the source read `v` is present against an example of `undefined` (Web IDL §3.2.17
   step 4.1.4's present arm over an absent member), so it holds no bytes: where its type facet admits a String,
   the string domain of the read proposes its example, pending as concolic_propose's is. 1 when a proposal is
   pending; 0 where none is made (a source the world delivers, an example still held, or no String in the
   facet). */
int         concolic_propose_present(JSValueConst v);
/* 1 when `v` is a source's own read with an identity, the value concolic_propose_present proposes for. */
int         concolic_reads_source(JSValueConst v);
/* The holes of `v`, a value holding no example, in spelling order: `v` itself where it is no concatenation, else
   the leaves of its kept operands (a concatenation holding its own example is one side and no hole). The first
   hole numbered `*next` or later that is a source's own read holding no example has concolic_propose_present asked
   of it, and `*next` passes it, so a caller asking again goes on to the next. 1 when a proposal is pending. */
int         concolic_propose_hole(JSValueConst v, unsigned *next);
/* `v` derived again, owned: a §13.15.3 string concatenation holding no example is run again through
   concolic_string_concat over its kept sides (the page's bytes as its spelling keeps them, each concatenation
   holding none derived again the same way, every other value as itself), so its example is the real operation's
   over the examples its holes hold now, a proposal among them, and it spells `v`'s shape. Any other value is
   `v`. */
JSValue     concolic_rederive(JSContext *ctx, JSValueConst v);
int         concolic_propose_pending(void);
/* Runs the pending proposal's next units as the running flow's work: 1 once composed and installed, 0 when the
   policy took the thread. Installed, every read of the component and of its getter, and every value this flow
   holds of either, answers the proposal as its example (CONCOLIC_EX_HELD). */
int         concolic_propose_step(void);
/* What this flow has proven the value whose identity is `ident` is not — borrowed, valid until the running flow's
   constraint next grows, and `*n` is 0 with a NULL return when the flow proved nothing about it. That is a
   positive statement (no equality gate over this value took its false arm on the path that built this request). */
const char *const *concolic_excluded(const char *ident, int *n);
/* THE EQUALITY'S THIRD ARM — WHAT A **LOOSE** EQUALITY'S HOLDING ARM ESTABLISHES, which `concolic_pin` refuses
 * to record and `concolic_exclude` is the wrong polarity for.
 *
 * §7.2.14 IsStrictlyEqual ( x, y ) step 1 is "If SameType(x, y) is false, return false", so a `===` that HELD
 * determined the operand and the pin IS the record of it. §7.2.13 IsLooselyEqual ( x, y ) coerces instead, so
 * its holding arm leaves a SET — and `concolic_pin` therefore writes no value for it, which is right and
 * leaves the fact unfiled. That silence is the defect: §@H's shape states PROVENANCE and DOMAIN, and "the
 * failure is asymmetric — a shape carrying provenance alone renders an UNCONSTRAINED parameter and a
 * range-gated one with identical bytes, so its silence about the gate is read as the positive statement
 * 'anything goes'". The true arm of `x == 0` emitted its parameter with the same bytes as a parameter nothing
 * ever tested, while its own SIBLING carried an exclusion — two arms of one observation disagreeing about
 * whether a gate was seen at all.
 *
 * IT INVENTS NOTHING, WHICH IS THE WHOLE OF WHY IT IS NOT THE PIN UNDER ANOTHER NAME. §@H's line is "whether a
 * VALUE was determined, never whether a CONSTRAINT was": the operand is the concrete side the PAGE wrote, the
 * arm is the arm this flow took, and no member of the set is chosen. A pin says "the value IS this"; this says
 * "the page's own `==` against this answered true here", which is a fact about the PREDICATE and not about the
 * value.
 *
 * WHAT THE HOLDING SET *IS* DEPENDS ON THE TOKEN'S KIND, AND THAT IS EXACTLY WHY THIS RECORD DOES NOT STATE
 * IT. Under §7.2.13 an `undefined` token admits {undefined, null} (steps 2 and 3, plus step 4's [[IsHTMLDDA]]
 * object in a web host); a Number token admits every String whose §7.1.4 ToNumber is that number (step 6),
 * `false`/`true` through steps 9 and 10, a BigInt through step 13, and — step 12 — every Object whose
 * ToPrimitive lands there, which runs the PAGE'S OWN valueOf; a String token admits Numbers and BigInts that
 * spell it (steps 5, 7 and 8) and objects again. Six kinds, six different readings, and the Object arm of every
 * one of them is decided by code that is not running by the time a report is composed. So a consumer that
 * rendered the SET would be re-implementing §7.2.13's fourteen steps beside the engine that already runs
 * them — a second copy of the spec's own table, and the one thing §RUN-DON'T-MATCH forbids most plainly. What
 * is carried is the PREDICATE the page wrote, and the reader reads it as JavaScript: `== 0` says what `== 0`
 * says. ONE recorder therefore serves every kind, and the kind is a FIELD OF THE ROW rather than a choice of
 * recorder.
 *
 * `kind` IS NOT DECORATION ON `tok` — IT IS THE HALF THAT MAKES THE ROW A DIFFERENT DEMAND. `x == undefined`
 * demands a value that is null or undefined, which for a query parameter is the demand that it be ABSENT;
 * `x == "undefined"` demands the nine characters. §7.1.19 ToString flattens the two onto one spelling, exactly
 * as it does for the pin, so a row that carried the spelling alone would state one of them and mean the other.
 * It is the same pair `concolic_pin` takes and it is asserted the same way.
 *
 * IT IS NOT `concolic_strpred_file`, AND THE THREE REASONS ARE WHY THIS IS A THIRD RECORDER RATHER THAN A
 * FOURTH KIND OF ROW IN THAT ONE. (1) `ConcolicCallPred.method` is "the property NAME the page read off the
 * unknown — an atom, never a guess", and `==` is an OPERATOR: nothing was read off the value, so a row spelling
 * `==` there states of the program a thing the program does not contain. (2) The two classes' ARMS are filed
 * differently — a call predicate files BOTH arms into its own set, while a loose equality's failing arm is
 * already `concolic_exclude`'s, so a `holds:false` equality row is a value no producer can ever emit and would
 * be a dead branch in every consumer of it. (3) This row must carry its operand's KIND, which is meaningless
 * for a call and would put a field on every call-predicate row that answers a question that row is never
 * asked — §A-PREDICATE-THAT-ANSWERS-TWO-QUESTIONS, manufactured rather than met.
 *
 * IT IS ALSO NOT `concolic_bound`, WHICH IS THE NEAR MISS. An interval is a claim about a NUMBER, and
 * `x == 0` holding is not one: it admits `""`, `false` and `[]`, so writing lo=hi=0 would state that the value
 * IS the number zero — the WITNESS this whole rule exists to refuse, arriving through a different recorder.
 * And `x == undefined` has no double to file at all, which `concolic_bound`'s own `txt && *txt` assert says.
 *
 * A BIGINT TOKEN IS RECORDED HERE THOUGH `concolic_pin` REFUSES ONE, and the two are consistent rather than in
 * tension: the pin's read-back must MINT the value again (`pin_mint`, which quickjs.h exports no route to for
 * an arbitrary-precision literal), while this must only PRINT it. A row states a fact; a pin answers a read.
 *
 * Keyed by the operand's identity (`concolic_cmp_subject`). Within one flow the observations CONJOIN and
 * accumulate (`if (x == 0 && x == "")` is two facts about one parameter); an exact repeat — same kind, same
 * spelling — is idempotent. Across sightings of one endpoint the merge is the OPPOSITE and lives in
 * endpoint.c, for the reason stated there.
 * IT DOES NOT TRAVEL THROUGH A DERIVATION, for the reason `concolic_exclude` and `concolic_bound` give:
 * `x.length == 0` is a fact about the LENGTH, and carrying it onto `x` would be the recorded
 * transform-expression §Re-execution forbids. */
typedef struct { char *tok; signed char kind; } ConcolicLooseEq;
void        concolic_looseeq(const char *ident, ConcolicLit kind, const char *tok);
/* What this flow's own loose equalities held of the value `ident` names — borrowed, valid until the running
   flow's constraint next grows, `*n` 0 with a NULL return when the flow proved nothing. That zero is a positive
   statement (no loose equality over this value held on the path that built this request). */
const ConcolicLooseEq *concolic_looseeq_read(const char *ident, int *n);
/* IS `p` THE SAME OBSERVATION AS (kind, tok)? ONE SPELLER, for `concolic_pred_same`'s reason exactly: it is
   asked at both ends of the pipeline — this file dedups a repeat WITHIN a flow, endpoint.c intersects sets
   ACROSS sightings — and an intersection using a stricter rule than the dedup drops from the record a claim
   every observed path obeyed. The KIND is half the comparison: `x == 0` and `x == "0"` are two gates. */
int         concolic_looseeq_same(const ConcolicLooseEq *p, ConcolicLit kind, const char *tok);
/* WHAT ONE ROW OWNS, COPIED AND RELEASED BY ONE PAIR OF LINES EACH — `concolic_pred_copy`'s rule over this
   row's own fields, and here for the same reason: three holders keep a set of these (the flow's constraint
   head, its copy-up from an inherited segment, and endpoint.c's per-request row and merged param), so a field
   added to the struct must have nowhere else it could be written. */
void        concolic_looseeq_copy(ConcolicLooseEq *dst, const ConcolicLooseEq *src);
void        concolic_looseeq_release(ConcolicLooseEq *p);
/* THE KIND AS A REPORT NAMES IT — "string", "number", "boolean", "null", "undefined", "bigint".
   IT IS NOT `lit_tag`, AND THE TWO ARE NOT A DUPLICATED TABLE: that one is the kind's one-letter field in a
   composed constraint IDENTITY, where the only property that matters is that two kinds never write one byte,
   and this is the word a reviewer reads. One fact, two questions asked of it. Both switch over the whole enum
   with no default, so a kind added to `ConcolicLit` reddens both rather than silently taking one's fallthrough.
   Aborts on CONCOLIC_LIT_NONE: a row is written only where the operand HAS a spelling, so a kindless one
   reaching an emission is a record whose own producer could not say what type the page compared against. */
const char *concolic_lit_report_name(ConcolicLit k);
/* THE ORDERING'S HALF OF THE SAME RULE — the exclusion's twin over an ORDERED domain, and the second-largest
   gate class a real minified bundle contains.
   An equality determines a VALUE on one arm and an exclusion on the other. An ordering determines NO value on
   either arm and a BOUND on both, which is why it needs its own recorder rather than a third state on the pin:
   §@H forbids inventing `6` for `x > 5` and requires stating `{int>5}`, and those two sentences are the same
   sentence — the line between a pin and a domain is whether a VALUE was determined, never whether a constraint
   was. `rel` is normalised SUBJECT-ON-THE-LEFT by the hook, `num` is the literal the page wrote, and `txt` is
   that literal's own §6.1.6.1.20 Number::toString, kept so no consumer re-spells a double into a number the
   source file does not contain.
   WITHIN ONE FLOW REPEATED OBSERVATIONS CONJOIN. `if (x > 5 && x < 100)` is two facts about one parameter and
   a record holding only one of them is a wrong report by this rule's own terms, so the two sides are stored
   apart and each keeps the TIGHTER of what it held and what arrived (an exclusive bound beating an inclusive
   one at the same number). Across flows and across sightings of one endpoint the merge is the OPPOSITE and
   lives in endpoint.c, for the reason stated there.
   IT DOES NOT TRAVEL THROUGH A DERIVATION, for the reason concolic_exclude gives: `x.length < 3` is a fact
   about the LENGTH, and carrying it onto `x` would be the recorded transform-expression §Re-execution
   forbids. */
void        concolic_bound(const char *ident, RelOp rel, double num, const char *txt);
/* The interval this flow narrowed the value `ident` names to. Returns 1 and fills `*out` when some side was
   observed, 0 with every field of `*out` cleared when none was — and that zero is a positive statement (no
   ordering gate over this value ran on the path that built this request), never a gap to fill with a guess.
   `lo_txt`/`hi_txt` are BORROWED and valid until the running flow's constraint next grows. */
typedef struct {
    int has_lo, has_hi;         /* whether each side was observed at all */
    double lo, hi;              /* the numbers, for ordering two bounds against each other */
    int lo_incl, hi_incl;       /* 1 = `>=` / `<=` (inclusive), 0 = `>` / `<` (exclusive) */
    const char *lo_txt, *hi_txt;/* …and the page's own spelling of each, which is what a report prints */
} ConcolicBound;
int         concolic_bound_read(const char *ident, ConcolicBound *out);
/* THE ORDERING A COMPARISON RESULT CARRIES — the relation subject-left, its concrete side both spelled and as
   a double, and the identity of the value the bound is a fact ABOUT. REL_NONE when this result is not an ordering over a
   concrete finite Number, which is a positive statement: the predicate still forks, and only the bound is
   absent (see concolic_rel_hook for the two ways that happens and why each is the honest answer).
   All four are ONE observation, written together at the mint and asserted together here. */
RelOp       concolic_rel(JSValueConst v, const char **ptok, double *pnum, const char **psubj);

/* THE THIRD PREDICATE CLASS — A METHOD CALL OVER AN UNKNOWN WHOSE RESULT A BRANCH TESTS, AND THE HEADLINE
 * SHAPE §@H NAMES (`{startsWith:/api}`).
 *
 * An equality determines a VALUE on one arm; an ordering determines a BOUND on both; a call determines
 * NEITHER and still narrows — `if (!path.startsWith("/api")) return;` proves, of the arm that reaches the
 * request, that the page's own `startsWith("/api")` answered true of it, and proves the negation of exactly
 * that on the sibling. Both are facts the run OBSERVED, in the same sense a pin is: the method name is the
 * atom the page read, the arguments are the literals the page passed, and the arm is the arm this flow took.
 * §@H's line is whether a VALUE was determined, never whether a constraint was, so nothing here is invented
 * and nothing is a member of anything.
 *
 * IT ENUMERATES NO BUILTIN, WHICH IS WHAT KEEPS IT ON THE RIGHT SIDE OF §RUN-DON'T-MATCH. The record does not
 * ask what `startsWith` MEANS and no consumer of it re-implements one: what is carried is the page's own
 * predicate, spelled, plus the answer the run got. A test that had to recognise the string builtins is what
 * the principal rule at the top of this header declines to build, for the same reason, and this is the other
 * half of that sentence — the forgeable half needs no recogniser HERE either.
 *
 * IT DOES NOT TRAVEL THROUGH A DERIVATION, exactly as concolic_exclude and concolic_bound do not, and here
 * that is the whole distance between this and the recorded transform-expression §Re-execution forbids.
 * `x.slice(1).startsWith("/api")` is a fact about `x.slice(1)` — a different hole with a different key — and
 * carrying it up onto `x` would be an INVERSION of `slice`, which is the banned thing under its own name.
 * Nothing composes, nothing is inverted, nothing derives a value: one predicate is observed, filed under the
 * receiver it was called on, and read once at the emission.
 *
 * A PINNED RECEIVER NEVER REACHES HERE, which is CONCRETIZE-ON-PIN doing its own work rather than a case this
 * has to handle: concolic_exotic_get answers a pinned source with the real bytes, so `x.startsWith("/api")`
 * on a pinned `x` runs the REAL §22.1.3.23 builtin over a real String and the branch does not fork at all.
 *
 * A NEGATED GATE RECORDS THE SAME FACT AS ITS POSITIVE SPELLING, AND THE MECHANISM THAT MAKES IT SO IS NOT
 * HERE. `if (!x.startsWith("/api"))` is the shape a real bundle writes most often, and it used to record
 * nothing at all — not because this side was wrong, but because §7.1.2 ToBoolean answered the branch before
 * the branch was asked: `!` compiles to OP_lnot, whose interpreter body coerces its operand, and the coercion
 * of a concolic is a coercion of its REPRESENTATION, which is an ordinary object and therefore `true`. So
 * `!unknown` was the concrete `false` and the fork never happened. The defect shape is worth keeping because
 * it recurs wherever a value class rides an engine's own tag: a coercion that answers from the representation
 * is not a coarse answer, it is a DECIDED one, and it deletes an arm with nothing to say so.
 * The operator answers now (quickjs.h's JSConcolicHooks.to_bool, concolic_tobool_hook), and the arm — never
 * the constraint key — carries the polarity, so ONE entry serves both spellings. What this file therefore
 * does NOT do, and must not be made to do, is negate the observation: an equality's OPCMP_EQ/NE, an ordering's
 * relation and a call's `holds` would each need their own inversion, and the third has none — §RUN-DON'T-MATCH
 * forbids deciding what `startsWith` MEANS, so there is no paired method to flip to. The arm is one XOR and is
 * the same statement for all three. See concolic_branch_ident_c for the key, and pred_carry_through_not for
 * why the record travels verbatim.
 *
 * NAMED RESIDUAL — NOT COVERED: a gate that puts an OPERATOR between the derivation and the branch. The
 * headline above says a call is filed WHOSE RESULT A BRANCH TESTS, and that is exact: the subject of every
 * domain fact this engine files is the value the branch was over, so where the page writes an operator in
 * between, the fact is filed under the DERIVATION's key. The property, which is what generalises past any
 * list of spellings: a domain fact whose subject is a derivation of a hole is filed under a key NO EMITTED
 * ADDRESS NAMES, so the observation is made and is unreachable. It is not a missing fork and not a missing
 * observation — both arms run and the constraint is recorded; it is a record nothing can look up.
 * IT IS NOT THE INVERSION THE PARAGRAPH ABOVE REFUSES, AND THAT REFUSAL IS RIGHT. Carrying a claim about
 * `x.slice(1)` up onto `x` would mean knowing what `slice` does, which §RUN-DON'T-MATCH forbids. What is
 * missing is narrower and needs no meaning: the branch evaluated `indexOf(t) === 0`, and BOTH halves of that
 * were run, so the transcript this record already carries — the name the page wrote, the arguments it
 * passed, the arm the flow took — simply stops one operator short of the thing the page actually tested.
 * WHAT THE NEXT DIFF BUILDS: a predicate record that states the COMPARISON the branch was over beside the
 * call it was over the result of, filed under the RECEIVER's hole — `{method, arguments, compare, operand,
 * holds}` where today there is `{method, arguments, holds}` — and the same for the ORDERING class, whose
 * `length` case is a property READ rather than a call and so is a second producer rather than this one
 * widened. Nothing is inverted, nothing is invented, and no consumer learns what a method MEANS: the
 * operator and its operand are two more things the run observed, spelled the way `args` already are.
 * HOW ITS ABSENCE WOULD SHOW: a `@H` parameter whose record carries none of `predicates`, `bounds`,
 * `excludes` or `looselyEquals` — which the emission states as "nothing narrowed this on any observed path"
 * — on a run whose own fork census shows the flow taking both arms of a branch over that source. The
 * surface's silence and the census's forks disagree about one gate, with nothing joining them.
 * MEASURED, five gates over one source in one document, driving the built engine: `startsWith` and
 * `includes` tested DIRECTLY each file their predicate, while `indexOf(t) === 0`, `charAt(0) === c` and
 * `length > 3` file nothing onto the parameter the request carries. The first two are the ES5 and the
 * pre-`String.prototype.startsWith` spelling of the first gate, and the third is the commonest validation a
 * bundle writes, so the uncovered half is not an edge of this class — it is most of it.
 * RETIREMENT: this record goes when a branch over a comparison of a call result files a domain fact under
 * the receiver's hole. */
typedef struct {
    const char *method;         /* the property NAME the page read off the unknown — an atom, never a guess —
                                   or a builtin's own operation over it (JSConcolicHooks.predicate) */
    const char *const *args;    /* every argument, each as the page's own §7.1.19 ToString of it */
    int nargs;                  /* …and how many; 0 is a real answer (`x.trim()` tested as a condition) */
    const char *subject;        /* the identity of the RECEIVER — what its domain row is filed under */
    int test;                   /* the callee's string_test (JS_FunctionStringTest) where it is the builtin in
                                   every world the receiver admits, else JS_STRING_TEST_NONE: what the predicate
                                   computes, which the name the page read does not state */
} ConcolicCallPred;
/* What a CALL RESULT records about the predicate it IS — the twin of concolic_rel, read at the branch.
   Returns 1 and fills `*out` when this value is a call over an unknown whose method, receiver-hole and EVERY
   argument this engine could spell; 0 with `*out` cleared otherwise, which is a POSITIVE statement: an
   argument that is a plain object or a function has no spelling, so the predicate is unnameable and the
   branch forks with no domain rather than filing a claim missing one of its operands. All of it is ONE
   observation, written together at the mint and asserted together there. Borrowed from the value. */
int         concolic_strpred(JSValueConst v, ConcolicCallPred *out);
/* ONE SUCH PREDICATE, AS THE FLOW'S CONSTRAINT HOLDS IT. `holds` is the arm — 1 where the page's own call
   answered true on this path, 0 where it answered false — and the false one is not an absence but the half
   forced multi-path produces at exactly the same rate as the true one. */
typedef struct { char *method; char **args; int nargs; signed char holds, test; } ConcolicPred;
/* Whether `p` is the same observation as (method, test, args, holds): method, test, arm and every argument.
   `x.startsWith("/api")` beside `x.startsWith("/admin")` is two gates and not one repeat, and the true and false
   arms of one gate are two facts. One speller, because it is asked at both ends of the pipeline: this file dedups
   a repeat within a flow, endpoint.c intersects sets across sightings, and an intersection using a stricter rule
   than the dedup drops from the record a claim every observed path obeyed. */
int         concolic_pred_same(const ConcolicPred *p, const char *method, int test, const char *const *args,
                               int nargs, int holds);
/* WHAT ONE ROW OWNS, COPIED AND RELEASED BY ONE PAIR OF LINES EACH. Three holders keep a set of these — the
   flow's constraint head, its copy-up from an inherited segment, and endpoint.c's per-request row and merged
   param — so a field added to the struct creates an obligation at every one of them, and the only way to make
   that impossible to miss is for there to be nowhere else it could be written. `concolic_pred_copy` deep-copies
   INTO an uninitialised `*dst`; `concolic_pred_release` frees what a row holds and leaves the row itself to
   whoever owns the array it sits in — which is what a mid-array `free()` would get wrong. */
void        concolic_pred_copy(ConcolicPred *dst, const ConcolicPred *src);
void        concolic_pred_release(ConcolicPred *p);
/* FILE ONE — the twin of concolic_bound, keyed by the receiver's identity. Within one
   flow the observations CONJOIN and accumulate (`x.startsWith("/api") && !x.includes("..")` is two facts
   about one parameter, and a record holding one of them is a wrong report by this header's own rule); an
   exact repeat is idempotent. Across sightings of one endpoint the merge is the OPPOSITE and lives in
   endpoint.c, for the reason stated there. */
void        concolic_strpred_file(const char *ident, const char *method, int test, const char *const *args,
                                  int nargs, int holds);
/* What this flow's own calls proved about the value `ident` names — borrowed, valid until the running flow's
   constraint next grows, `*n` 0 with a NULL return when the flow proved nothing. That zero is a positive
   statement (no call over this value was branched on along the path that built this request). */
const ConcolicPred *concolic_strpred_read(const char *ident, int *n);
/* Whether the String test `cond` records (startsWith, endsWith or includes, with no position) holds, as far as the tests
   this path took on the same receiver decide it: 1 or 0, or -1 where both arms stay open, which a test over a principal
   always leaves: two messages may come from two senders. Runs no page code.
   Named residual. Not covered: an equality, a regular expression or an occurrence index over the receiver beside such a
   test. Next diff builds: the receiver's string domain (domain_of) with the test as a member, asked whether each arm
   admits a String. Absence shows as: `p === 'a'` forking after `p.startsWith('b')` held. */
int         concolic_strpred_outcome(JSValueConst cond);
/* An ordering of a one-term affine value against a number is a question about that term's interval: what the
   orderings this path took of the same term leave of it (1, 0, or -1 for both arms), and the arm taken, filed on the
   term. Both in the terms of the predicate the branch asks. */
int         concolic_ordinal_outcome(JSValueConst cond);
void        concolic_ordinal_file(JSValueConst cond, int arm);
/* THE OTHER HALF OF THE PATH CONSTRAINT. A predicate that pins nothing still narrows: taking the true arm of
   `if (cfg.admin)` says the value is truthy FOR THIS FLOW, and a bundle tests the same flag over and over. The
   branch records its outcome under `key` — which decide.c composes from the IDENTITY of the value the branch
   tests, and a comparison result's identity already carries its operator and BOTH its operands — and a later
   branch on the SAME key is DECIDED rather than forked. That is feasible-refinement, and it is sound ONLY
   while the key names one predicate: it may prune an arm the flow's own constraint contradicts and never one
   whose domain still permits both. It is what keeps N tests of one flag from costing 2^N flows. -1 = not yet
   decided in this flow, which is also what an unspellable value answers for ever. */
void        concolic_constrain_branch(const char *key, int truth, int seen);
int         concolic_branch_decided(const char *key);
/* `seen` says the flow took `truth` on the arm an example of the run gave for the key, and concolic_branch_seen
   answers whether the decided truth was ever filed so: an example answering the other arm under that key later
   on the path is then a second value under one name. An entailed or unobserved truth is filed unseen. */
int         concolic_branch_seen(const char *key);
void        concolic_clear_pins(void);                        /* per-flow: clear the whole constraint */
/* The environment APIs whose calls a path counts, so each call's unknown is named by its API and its call. */
typedef enum {
    /* The random APIs, drawn from core/crypto/random_source.h. */
    CONCOLIC_ENV_CALL_MATH_RANDOM,        /* ECMAScript §21.3.2.28 Math.random ( ) */
    CONCOLIC_ENV_CALL_RANDOM_VALUES,      /* Web Cryptography §10.1.1 The getRandomValues method */
    CONCOLIC_ENV_CALL_RANDOM_UUID,        /* Web Cryptography §10.1.2 The randomUUID method */
    CONCOLIC_ENV_CALL_AES_KEY,            /* Web Cryptography §29.4.3 Generate Key, step 3's key material */
    CONCOLIC_ENV_CALL_LOCKS_CLIENT_ID,    /* Web Locks §3.2.2's clientId of an environment */
    CONCOLIC_ENV_CALL_NAVIGATION_ID,      /* Performance Timeline §2's current navigation id */
    CONCOLIC_ENV_CALL_HISTORY_ENTRY_UUID, /* HTML §7.4.1.1's navigation API key and ID */
    CONCOLIC_ENV_CALL_BLOB_URL,           /* File API §8.1's UUID of a blob URL */
    CONCOLIC_ENV_CALL_FORM_BOUNDARY,      /* HTML §4.10.22.8's multipart/form-data boundary */
    CONCOLIC_ENV_CALL_MEMORY_GROW,   /* WebAssembly Core §4.7.1 growmem's success */
    CONCOLIC_ENV_CALL_TABLE_GROW,    /* WebAssembly Core §4.7.1 growtable's success */
    CONCOLIC_ENV_CALL_N
} ConcolicEnvCall;
/* The running flow's next call of `api` on its path, from 1: the count is per flow, inherited by a fork, carried
   by a park and restarted by a rebuild, which calls again in the same order. */
uint32_t    concolic_env_call(ConcolicEnvCall api);
/* The running flow's environment reads: raise `api_bit` (1u << EnvApi), and the bits its path has raised. */
void        concolic_note_env_read(unsigned api_bit);
unsigned    concolic_env_read(void);
/* The running flow's creation-ordinal count (solver/mint_count.h) as a mark, one reference, and its rewind to a mark
   taken earlier on the same flow, which consumes the mark. An act's arm whose base flow is made on the parent's turn
   takes the count past the base's creations at its fork (concolic_pins_suspend), and the parent goes back to the
   mark, so those ordinals are the arm's alone. */
MintCount  *concolic_mint_mark(void);
void        concolic_mint_rewind(MintCount *mark);
/* Swap the per-flow pin map when the scheduler interleaves flows: suspend freezes the head for a fork, which both
   arms then share; park moves it into the blob for a switch-out, unfrozen; resume restores either. */
void       *concolic_pins_suspend(void);
void       *concolic_pins_park(void);
void        concolic_pins_resume(void *blob);
void        concolic_pins_blob_free(void *blob);
/* A parked path constraint's own blocks in c_alloc_live's unit (solver/c_alloc.h): the blob and its head's entry
   and index arrays. The head entries' strings are concolic_chain_stats's. */
size_t      concolic_pins_blob_blocks(const void *blob);
/* A written stub's constraint (flow.c's flow_sale_begin) holds no reach on its chain, so the segments only stubs
   stand on may move to the disk tier: concolic_pins_chain_spill moves each such segment of `blob`'s chain, from the
   top, in the cross-session form, and answers how many moved, stopping at a refused write or allocation, which
   leaves the segment as it was. concolic_pins_blob_wake takes the reach back at the stub's restore and reads its
   chain's moved segments back through the refusal edge, before the restore resumes it.
   Named residual. Not covered: a segment whose last resident holder left by release rather than sale after every
   stub above it had its bytes moved, which no later move reads. Next diff builds: a list of the segments no holder
   reaches whose entries are here, read at the floor after the heap chain's. Absence shows as: `pinSegKiB` at the
   floor above zero with `floorStubs` equal to `floorStubsSpilled`. */
void        concolic_pins_blob_rest(void *blob);
void        concolic_pins_blob_wake(void *blob);
int         concolic_pins_chain_spill(const void *blob);
/* The segments on the disk tier, the bytes they hold there, and the moves out and back (lifetime). */
void        concolic_chain_out_stats(long *segs, long *bytes, long *spills, long *fills);
/* The empty one, for a flow the COLD TIER resumed: it stands on a recorded decision chain (so the scheduler
   resumes rather than enters it) and has learned nothing yet in this session — it re-derives every pin and every
   decided predicate as it replays the gates that produced them. See the definition. */
void       *concolic_pins_blob_empty(void);
/* A parked flow's path constraint in the cross-session form (solver/cold.c's 'q' and 'n' records): its frozen
   segments, each written once per document over the segment below it, and its blob's per-flow facts and head
   over its top segment. The bytes hold no address, so another process of the same build reads them; only that
   build does, since numbers are written as their bytes. Writers return malloc'd bytes the caller frees. The
   readers take input bytes and answer NULL when they are malformed; each takes a reference on the segment it is
   built over, and a segment read is released with concolic_pins_seg_release, a blob with concolic_pins_blob_free. */
const void *concolic_pins_blob_chain(const void *blob);
const void *concolic_pins_seg_below(const void *seg);
uint64_t    concolic_pins_seg_serial(const void *seg);   /* nonzero, unique to the segment for the process's life */
uint8_t    *concolic_pins_seg_write(const void *seg, size_t *len);
uint8_t    *concolic_pins_blob_write(const void *blob, size_t *len);
void       *concolic_pins_seg_read(const uint8_t *bytes, size_t len, void *below);
void       *concolic_pins_blob_read(const uint8_t *bytes, size_t len, void *seg);
void        concolic_pins_seg_release(void *seg);
/* WHAT THE FROZEN CONSTRAINT CHAIN IS HOLDING — the third of the three chains built on cow.c's refcounted
   immutable segment, reported beside the other two for the reason they are reported beside each other: a
   per-flow allocation nobody released looks identical from any one of them, and only the number that CLIMBS
   names which. A fork's blob is one pointer at a segment and a parked flow's blob holds its head, and both costs
   are here (the head's in `entries` and `bytes`), not in its per-flow rows. */
void        concolic_chain_stats(long *segs, long *entries, long *bytes);
/* The live values' records and the C blocks they own, measured by `block` (c_alloc_block's unit): the records
   themselves, then the blocks under the display shape, the provenance, the delivery root and the identity, and
   every other block the record's layout owns. One walk of the runtime's objects; allocates nothing. */
typedef struct { long records; size_t rec, shape, src, root, ident, other; } ConcolicRecordBytes;
void        concolic_records_census(JSRuntime *rt, size_t (*block)(const void *p), ConcolicRecordBytes *out);

#endif
