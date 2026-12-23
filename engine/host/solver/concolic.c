/* The concolic value's record and the solver's half of its semantics (see concolic.h); the value kind itself is
   the engine's JS_CLASS_CONCOLIC. */
#include "solver/concolic.h"
#include "quickjs-step.h"
#include "libregexp.h"        /* the string domain a delivery is composed from (domain_of) */
#include "solver/absent.h"
#include "solver/driven_function.h"
#include "solver/flow.h"
#include "solver/hash_index.h"
#include "solver/pending.h"   /* the session's context, which a JSON row's quoting runs in (json_row_compose) */
#include "solver/decide.h"    /* the one speller of a constraint key */
#include "solver/solve.h"     /* the search is told when a candidate substitution happens (concolic_deliver) */
#include "solver/reclaim.h"   /* the engine's own allocations ask for a flow back before they fail */
#include "solver/engine.h"    /* the disk tier a frozen segment's entries move to (engine_spill_*) */
#include "solver/endpoint.h"  /* the @H surface is told which globals a program names (`.global_named`) */
#include "solver/rung_entry.h" /* the scheduler is told the arms a program asks for by name */
#include "solver/metrics.h"   /* the attacker-source mint raises `_sourceReads`, each dispatched hook its `_concolic*` row */
#include "solver/source_cut.h" /* the attacker-source mint records the read on the flow's history */
#include "core/timing/thread_work.h"   /* a constraint probe is priced by the bytes it hashes */
#include "core/timing/hr_time.h"       /* the current time the engine asks for (`.clock`) */
#include "core/crypto/secure_hash.h"   /* a long identity is the digest of its spelling */
#include "core/url/url.h"              /* a host name is the domain the URL parser reads it as */
#include "core/platform_object_name.h"  /* a DOM node or a realm's singleton as an operand */
#include "solver/c_alloc.h"   /* a parked constraint's own blocks, for the RAM floor's census */
#include "solver/input_map.h"
#include "solver/mint_examples.h"   /* a dev build checks each identity names one example per path */
#include "solver/mint_count.h"      /* the creation ordinals a path has minted, per stem */
#include "check.h"
#include <stdarg.h>
#include <stdlib.h>
#include <string.h>
#include <math.h>
#include <stdio.h>
#include "solver/bookkeeping.h"   /* what an enumeration of the constraint walks, in dev builds */
#include "solver/witness_set.h"   /* a record's witness, kept per frozen segment (concolic_witness_set) */

/* The per-value state hung off the JSObject via JS_SetOpaque.
 *
 * `src`, `root` and `ident` are three different facts:
 *   `src` is the injection identity: the source an @S candidate substitutes at. Two derivations mint a new one,
 *   because a field read of an unknown object (`{state}.admin`) and the result of calling an unknown are
 *   independently controlled data.
 *   `root` is the delivery provenance: the set of sources whose components physically carried the bytes in. A
 *   derivation never invents one; it unions its operands' roots (derived_root_join), so a derivation over one
 *   unknown keeps that operand's root. `location.hash.slice(1)` is no longer the fragment for injection but still
 *   is for delivery, which is what a reproduction envelope and a percent-encode set ask about.
 *   `ident` says which value this is. It is composed at every derivation and keys the per-flow path constraint,
 *   so `x`, `x*2` and `x < 700` are distinct facts and deciding one never prunes an arm over another.
 * `ident` is NULL where this engine cannot spell the value exactly (an object or symbol operand, a property name
 * that does not convert). Such a value is never decided from another value's record, so both arms of every
 * branch over it stay: absence costs forks, a wrong identity costs the arm. */
/* Marks a predicate that is not an equality. It is not a JSConcolicEqOp: reusing LOOSE's zero would make
   `x < 700` claim the page wrote `==`, and a negative value cannot collide with a future member of that enum. */
enum { CMP_ALGO_NONE = -1 };
/* The affine facet of a numeric value: `value = c + Σ k[i]·T(term[i])` in every world, where each term is an
   integer-valued unknown named by its identity, bounded by AFF_TERM_MAX, and the whole is bounded by
   AFF_EXACT_MAX. Within that bound every value the form takes is an integer a double holds exactly, so the
   engine's real IEEE operation on the example and the form's arithmetic agree in every world, and a form
   whose terms cancel is the constant `c`. It is a domain fact about the value and is never inverted to
   determine a term. `term` is strcmp-sorted and distinct, `k` holds non-zero integers, `c` is an integer, and
   `n >= 1`: a form with no terms is a concrete number and never stored. `disp[i]` is term i's display, and `lo[i]`
   an integer the term is at least in every world (-AFF_TERM_MAX where none is stated). */
typedef struct {
    int     n;
    char  **term;
    char  **disp;
    double *k;
    double *lo;
    double  c;
} ConcolicAffine;
/* A long concatenation's kept lead, the bytes shape_bounded_led reads to cut its display (its head and the byte
   after it), and its digest's length (cat_compose). */
#define CAT_LEAD_BYTES (CONCOLIC_SHAPE_SPELL_MAX - 40 + 1)
#define CAT_DIG_BYTES 32
/* A set of UTF-16 code units: `n` sorted, disjoint, non-adjacent inclusive ranges `r[2i]..r[2i + 1]`. */
typedef struct {
    int      n;
    uint16_t r[];
} UnitClass;
typedef struct {
    char *shape;        /* @H/@S display form */
    /* The SHA-256 state after `shape`'s first SHAPE_MID_BYTES, where a cut computed it or a lead's shape gave it
       (shape_bounded_led); NULL otherwise. Derived from `shape` alone, so a flow graph rebuilds it. */
    SecureHash *shape_mid;
    char *src;          /* injection identity: the source an @S candidate substitutes at; NULL where it is
                           the shape (`src_is_shape`). Read through CSRC, never directly */
    /* Whether `src` names this value itself. A derivation inherits its first unknown operand's `src`
       (concolic_add_hook), so in general `src` is where a candidate is injected, not a name for the value. The
       pin is keyed by `src`, so a pin may be read back only where this is 1. Set by pin_src_names_self at the
       two mints that establish it and carried by nothing: a negation copies the predicate observations
       (pred_carry_through_not) but not this, so a value that got here by any other route reads 0. */
    signed char src_self;
    /* Whether `src` is this value's own injection identity rather than one inherited from an operand: a source
       read (`src_self`), and any value whose `src` is its own shape (a member read, a call result, a `typeof`),
       written at concolic_alloc. An arithmetic, concatenation, coercion or builtin derivation carries its first
       unknown operand's `src` and reads 0. An equality pins under `src` only for a subject that owns it. */
    signed char src_own;
    /* Whether `src` is byte-equal to `shape` and so kept once, as the shape (CSRC answers it): a member read, a
       call result, a `typeof`, and a derivation no operand gave a `src` to. Written once, at the mint. */
    uint8_t src_is_shape;
    char *root;         /* delivery provenance: where the bytes entered. A derivation unions its operands'
                           (one member = unchanged); a set, walked by root_member. NULL exactly when `src` is */
    /* Whose unknown each member of `root` is: a mask over ConcolicRootWhose, because `root` is a set and one
       world root is enough to class an address `unknown` however many instrument roots stand beside it. The mask
       answers both quantifiers from one fact: `concolic_root_whose_any` tests a bit, `_all` tests that the mask
       is exactly that bit. Maintained only where the root is joined (derived_root_whose, beside
       derived_root_join). Zero exactly when `root` is NULL, which concolic_alloc asserts.
       CONCOLIC_WHOSE_UNSTATED is a bit of its own, not that zero: "no mint could say whose this is" and "there
       is no root" are different answers. */
    unsigned root_whose;
    char *ident;        /* identity: this exact value, composed below. NULL = this engine cannot spell it */
    /* Where `ident` is NULL, why (ConcolicNameless) and the creation-name tag of the operand no source named
       (an index into NAMELESS_TAGS); both 0 where `ident` is present. Written at the mint and never after. */
    uint8_t nameless, nameless_tag;
    /* …and that operand's class (0 for a primitive), for the DFAIL's text only: a host class's id is this build's. */
    uint16_t nameless_class;
    /* Which predicate a branch over this value asks about, and with what polarity. `ident` names this value
       and is what a derivation composes from (`"" + !p` and `"" + p` must not collide); `br_key` names the
       value whose truth this one's truth is a function of, and keys the path constraint. For a negation that
       is the operand: §7.1.2 ToBoolean applies to `if (p)` and `if (!p)` alike, so both spellings share one
       constraint entry and a flow that decided `p` decides `!p` without forking again.
       NULL = this value's own `ident` is the key (every non-negation). Both are written together at the one
       mint that produces them (the ToBoolean mint) and asserted at their readers; `br_neg` is 1 only where
       `br_key` is set. */
    char *br_key;
    signed char br_neg; /* 1 = this value is the logical complement of the predicate `br_key` names */
    JSValue example;    /* concrete example, meaningful only where `ex_has` says one is held */
    /* Whether an example is held at all. `undefined` is a value a real read produces — a member the record the
       visitor was served does not have — so absence is this bit and never the field's value. 1 wherever the mint
       was handed bytes (concolic_alloc), and on a member read whose parent's example lacks the member. */
    uint8_t ex_has;
    /* The example's type as a type facet bit (CONCOLIC_TYF_*), written with `example`: §13.5.3.1 tells a
       callable Object apart, which needs the realm, so it is read where a context is in hand. */
    uint16_t ex_tyf;
    /* This value's own [[Prototype]] (§10.1.1 [[GetPrototypeOf]] ( )), derived once and held so the answer has
       an identity: `Object.getPrototypeOf(x) === Object.getPrototypeOf(x)` must be true, and §10.4.7.2
       SetImmutablePrototype ( obj, proto ) step 2 compares by SameValue against what step 1 returned.
       JS_UNINITIALIZED = not yet asked, written at concolic_alloc rather than left as the allocator's zero.
       Not per-flow state and never captured: the prototype is a pure function of the value, so two flows asking
       mint one answer. What the page then writes through it is an ordinary property write the COW delta
       carries. */
    JSValue proto;
    int cmp_op;         /* for an equality result: OPCMP_EQ, `src === cmp_tok` (else OPCMP_NONE) */
    char *cmp_tok;      /* the concrete side of the equality, spelled (§7.1.19 ToString of the operand) */
    signed char cmp_kind;  /* what `cmp_tok` spells (ConcolicLit). Never separable from it: without the kind
                              decide.c pins nine characters where the page wrote `undefined`. Written with
                              `cmp_tok` at pred_new, carried with it by pred_carry_through_not. */
    /* Which equality the page wrote, which says what an arm may conclude. A `===` that held determines the
       operand (§7.2.14 IsStrictlyEqual ( x, y ) step 1 is false unless the types match); §7.2.13
       IsLooselyEqual ( x, y ) coerces, so its holding arm leaves a set (concolic.h's concolic_pin). Written with
       `cmp_op` at pred_new and carried with it through a negation, because decide.c reads both at one line.
       CMP_ALGO_NONE for a predicate that is not an equality. */
    signed char cmp_algo;
    char *cmp_subj;     /* the identity of the unknown side (concolic_cmp_subject). cmp_op, cmp_tok, cmp_kind,
                           cmp_algo and this are one observation: written and asserted together at pred_new,
                           read together by decide.c, which pins on one arm and excludes on the other. */
    /* The unknown operand whose example the contradicting arm proves wrong, the key concolic_contradict_example
       files under. Written by pred_set_subject_ident beside `cmp_subj`; a component's own member comparison
       (concolic_new_cmp) has a domain subject and no minted operand, so it has none. Absent when both sides
       are unknown: `x === y` over two examples proves on the contradicting arm that one
       of them is wrong but never which, so naming either would invent a fact. The pin and the exclusion refuse
       that case for the same reason. */
    char *cmp_subj_ident;
    /* For an equality, its subject's `src_own`, stated at the mint: 1 the subject is the value `src` names, 0 it
       is derived from it, -1 unstated (concolic_alloc's value, which concolic_pin refuses). Carried through a
       negation with the rest of the observation. */
    signed char cmp_src_own;
    /* For a §13.5.3.1 typeof result, the `src` of the operand it was taken of, where that operand owns its
       `src` (a source or member read); NULL otherwise. For an equality whose subject is such a result, the
       same operand's `src` (`cmp_typeof_of`), carried through a negation with the rest of the observation:
       decide.c files the arm as that operand's type facet (concolic_equality_facet) rather than a pin. Owned. */
    char *typeof_of;
    char *cmp_typeof_of;
    /* Which name of its operand's type this value is (a TYPE_NAME_* kind, `is_typeof`), or the one an equality's subject is
       (`cmp_typeof`), 0 for neither, whatever the operand: a typeof outcome is a fact about its operand's type, never a value to pin. */
    signed char is_typeof, cmp_typeof;
    /* The CONCOLIC_TYF_* types its mint states the compared value takes (`subj_types`, on an equality; for a
       typeof subject, its operand's), and on a typeof result its operand's (`typeof_types`): what §13.15.3's
       concatenation or a String-valued builtin fixes, which a derivation owning no `src` has no facet to
       hold. 0 on any value that is neither; written at the equality mints and the typeof hook, and carried
       through a negation with the rest of the observation. */
    unsigned short cmp_subj_types, typeof_types;
    /* The ordering's own fields, kept apart from the equality's: an equality determines a value on one arm, an
       ordering a bound on both. `rel_op` is normalised subject-on-the-left (`5 < x` arrives as `x > 5`), so
       decide.c reads a relation without knowing which operand the page wrote first. */
    RelOp rel_op;       /* for an ordering result: the relation, subject-left (else REL_NONE)  */
    char *rel_tok;      /* the concrete side spelled: the page's own §6.1.6.1.20 Number::toString ( x, radix ) */
    double rel_num;     /* …and its value, which is what a merge orders two bounds by */
    char *rel_subj;     /* …and the identity of the unknown side. All four written together by pred_set_bound */
    /* On an ordering of a one-term affine value against an integer (pred_set_ordinal): the predicate a branch over it
       asks is `T >= ord_at`, `ord_term` naming T, so every such ordering of one term is a fact about one interval. */
    char *ord_term;
    double ord_at, ord_lo;   /* `ord_lo`: an integer T is at least in every world */
    /* A value that is `step_n` successive increments or successive decrements of an operand with no affine form, and
       that operand's identity and display, so a loop's counter is named by its count and not by its history. */
    int64_t step_n;
    char *step_ident, *step_shape;
    int step_op;        /* JS_CARITH_INC or JS_CARITH_DEC, read while step_n > 0 */
    /* The property name this value was read under, written only by concolic_exotic_get, so it is present
       exactly on a member read of an unknown. The call handler names the invoked method from it; recovering
       the name from the display shape would parse a string composed for a human, and a `.` in a property name
       would decide it wrong. */
    char *member;
    /* The member read this value is, or is computed from alone, and where in it the read's name begins, 0 for none: `read`
       is its spelling (owned), NULL where `src` is that (READ_SRC). Carried by read_name_carry. */
    char *read;
    uint32_t read_at;
    /* On a member read, the parent's `src` where the parent owns it, so a call through the member can narrow
       the parent's type facet (concolic_call_hook); on an ordering whose subject owns its `src`, that `src`,
       narrowed on the arm (concolic_ordering_facet); on a type test, the value tested (`true_types`). NULL
       otherwise. Owned. */
    char *facet_src;
    /* The types (CONCOLIC_TYF_*) the value `facet_src` names takes wherever this predicate is truthy, as a type test's
       operand does; 0 for no such predicate. */
    unsigned short true_types;
    /* The call predicate's fields, a third class beside the equality's and the ordering's: a call determines
       neither a value nor an interval and still narrows. Written together by pred_set_strpred and read together
       by concolic_strpred; `sp_meth` is the presence test, as `rel_op != REL_NONE` is the ordering's. */
    char *sp_meth;      /* the method the page called on the unknown: c->member of the callee */
    char **sp_args;     /* every argument spelled, all of them or (when one is unspellable) none at all */
    int   sp_nargs;
    int   sp_test;      /* the callee's JS_STRING_TEST_*, ConcolicCallPred's `test` */
    char *sp_subj;      /* …and the identity of the receiver, which its domain row is filed under */
    /* The conjuncts this value's truth is the conjunction of: a set sorted by identity with each member once,
       so `p ∧ q` and `q ∧ p` compose one key. Recorded as a fact and never parsed back out of `ident`, which
       composes the same members under the conjunction tag; the one reader is the mint, which flattens a
       conjunct that is itself a conjunction.
       `conj_n >= 2` exactly where this value is a conjunction this engine could name, 0 elsewhere: on a
       conjunction with an unspellable member (its `ident` is NULL, so any parent is unspellable too) and on a
       negation of one, because `!(p ∧ q)` is not a conjunction. */
    char **conj;
    int    conj_n;
    /* The atom this value was spent on as a property key, written once by keyname_atom: its shape named by its
       identity, or, where the identity is absent (an Object or Symbol operand), by the site of the first
       purchase. NULL until the value is first spent as a key.
       Memoised because a site atom is composed from where the page stood at the first purchase: recomputing
       would buy a value written under one key on two lines two atoms. A field makes the atom a pure function of
       the value, which the keyname table's declaration relies on.
       Owned, and released by CONCOLIC_LAYOUT. The record has one mint (concolic_alloc, through reclaim_calloc,
       so the never-purchased state is the zero) and no field-by-field clone. */
    char *key_atom;
    /* The identity and shape of the value `x` this one is the string form of, else NULL: a concatenation with
       the empty String (`x + ""`, `"" + x`, a template's `"".concat(x)`) or §22.1.1.1 String ( value ). As a
       property key it is the key `x` is, so concolic_key_name_hook names its slot and records its identity from
       these (str_of_record says in which worlds). Written together once at the mint; both owned. */
    char *str_of;
    char *str_of_shape;
    /* The affine facet, or NULL. Written once, at the mint, by aff_attach; owned. */
    ConcolicAffine *aff;
    /* The code units every unit of this String may be: stated by an algorithm that fixes them (a replace's unit
       map, a slice, a URL component's getter) on a value that is no concatenation, and composed at a
       concatenation as the union of its holes' and its page bytes' (cat_install). `tail_class`, a
       concatenation's only, is the class of every unit after the page bytes before its first hole. NULL states
       nothing. Owned. */
    UnitClass *unit_class;
    UnitClass *tail_class;
    /* A §13.15.3 string concatenation's spelling, kept as its operands rather than as their bytes, so a value
       derived from itself shares its operands as the program's own rope does. Side `i` is the owned concolic
       operand `cat_op[i]` where bit `i` of `cat_val` is set, else the concrete operand's spelling `cat_lit`
       (owned). The spelling is side 0's then side 1's, `shape_len` bytes: a non-concatenation operand spells
       its display shape and is one hole, a concrete one its bytes, which are the page's. Where the spelling is
       longer than CONCOLIC_SHAPE_SPELL_MAX, `cat_lead` holds its first CAT_LEAD_BYTES and `cat_dig` its
       CAT_DIG_BYTES digest (cat_compose), from which the display is cut. All written at the mint and never
       after; `cat_val` is 0 on every other value. */
    JSValue cat_op[2];
    char *cat_lit;
    char *cat_lead;
    uint8_t *cat_dig;
    size_t shape_len;
    uint8_t cat_val;
    /* A concatenation's holes are its non-concatenation concolic leaves, found by walking the kept operands, never
       listed. What is asked of them in aggregate is composed at the mint: `cat_plen` page bytes before the first
       hole, `cat_slen` after the last, `cat_pbytes` in all, and `cat_hole_class` the union of the holes' classes
       (NULL where one states none). */
    size_t cat_plen, cat_slen, cat_pbytes;
    UnitClass *cat_hole_class;
    /* Which unknown owns which units of `example`: `piece_n` runs in order (JSUnknownPiece, the shape a buffer's
       runs take, here in UTF-16 code units), each owned by the operand whose example spells it. Written at a
       string concatenation whose operands' examples are both held, and on no other value; units in no piece
       are the page's own. An unknown whose example is empty owns a run of no units at its place, since its bytes
       in another world lie there. A run starts `image_pos` units into its unknown's example. Also written on a slice
       whose range crosses pieces (pieces_clip). A slice inside one piece answers that piece's derivation
       (concolic_piece_slice). `piece_known` says the table was written, so a concatenation whose units no
       unknown owns (`piece_n` 0) is told from a value that records none. Owned, the unknowns with it. */
    JSUnknownPiece *piece;
    int piece_n;
    uint8_t piece_known;
    /* A concatenation's pieces are its kept operands', found by walking them (pieces_each), never listed in
       `piece`: `cat_units` holds each side's example units at the mint and `cat_pieces` how many runs there are,
       saturating. */
    uint32_t cat_units[2];
    uint64_t cat_pieces;
    /* A lower bound, in every world, on the String's length in code units: the facet ECMAScript §7.1.2
       ToBoolean ( argument ) asks of a String. Written once, at a concatenation whose String arm is taken in
       every world, as the sum of its operands' (a concrete String's own length); 0, which states nothing, on
       every other value. A slice's piece table cannot answer it: an unknown's example length is one world's. */
    uint32_t len_lo;
    /* §22.1.3.23 String.prototype.split ( separator, substringLimit ) over a string with pieces, by a separator
       String, written where `split_rec` is set: `split_of` is that string (owned) and element i is its units
       [split_pos[2i], split_pos[2i+1]), placed at the split from the example array it returned, so a later write
       to the array (which takes the member out of the example) moves no other element. `split_n` elements;
       `split_pos` owned. */
    JSValue split_of;
    uint32_t *split_pos;
    uint32_t split_n;
    uint8_t split_rec;
    /* The search an occurrence index answers (JS_FunctionSearchResult): `search_recv` is the receiver's identity,
       `search_tok` its String argument 0, `search_last` whether the last occurrence is asked, `search_start`
       the index the search starts from (search_start_of), `search_of` the receiver's injection identity. Written on the call result and copied onto a
       comparison of it with a Number (search_carry). Owned. */
    char *search_recv, *search_tok, *search_of;
    uint8_t search_last;
    double search_start;
    /* A Number that is the first occurrence of `pos_tok` in the String `pos_recv` plus `pos_off` in every world
       (pos_shift). Owned. */
    char *pos_recv, *pos_tok;
    double pos_off;
    /* A String that is not empty exactly where the first occurrence of `cut_tok` in the String `cut_recv` has a unit
       after it, other than `cut_stop` where that is not 0: what a page's own parameter reader slices out after
       `name=` (cut_record). `cut_list` marks the split whose element 0 is that String. Owned. */
    char *cut_recv, *cut_tok;
    uint16_t cut_stop;
    uint8_t cut_list;
    /* The match a RegExp program's result answers (concolic_match_program_hook): `match_recv` is the subject's
       identity and `match_prog` the compiled program (`match_prog_len` bytes), which matches the subject from
       some index where the result is truthy, and from no index where it is falsy unless `match_from_index`
       (the match began at a lastIndex the page set); `match_of` is the subject's injection identity, and
       `match_name` is the shape the result was given, which a
       capture read off it begins with. Written on the result and carried through a negation. Owned. */
    char *match_recv, *match_name, *match_of;
    uint8_t *match_prog;
    uint32_t match_prog_len;
    uint8_t match_from_index;
    /* A derivation whose operands are kept (concolic_new_derived_kept): `kept_op` its operation and `kept` its
       `kept_n` operands, all owned, `kept_op` NULL on every other value. */
    char *kept_op;
    JSValue *kept;
    int kept_n;
    /* On a text JSON.stringify wrote with one structure in every world, what it wrote with each unknown as its example or
       null (JSConcolicHooks.json_template), a String; JS_UNINITIALIZED on every other value. */
    JSValue json_text;
    /* ECMAScript §6.1 ECMAScript Language Types: the set of types this value takes in every world, as CTY_*
       bits. Stated only by a mint whose algorithm fixes its result's type (concolic_type_state), and asserted
       there against the example; 0 is unstated, never "no type", so a value no mint typed stays unknown-typed. */
    uint8_t ty;
    /* Whether every reply could only make this a value ECMAScript §25.5.2.1 ParseJSON ( text ) produces, or
       `undefined` where a member is absent: a String, Number, Boolean or null, or an object an ObjectLiteral
       (ECMAScript §13.2.5.5 Runtime Semantics: Evaluation) or an ArrayLiteral (ECMAScript §13.2.4.2 Runtime
       Semantics: Evaluation) defines. Such an object's
       own keys are all Strings (ECMAScript §13.2.5.6 Runtime Semantics: PropertyDefinitionEvaluation makes
       `__proto__` an own data property under ParseJSON) and its [[Prototype]] is its type's intrinsic, so a
       read the own members cannot answer is a read of an intrinsic chain (json_chain_member). Written by
       concolic_mark_json_value at a reply's mint and by concolic_exotic_get on a member; 0 says nothing. */
    uint8_t json_value;
    /* Whether this value is a link of such a value's prototype chain: one of json_type_class's intrinsics or null. */
    uint8_t json_link;
    /* Whether this value is an Array exotic object (ECMAScript §10.4.2) in every world, made by ArrayCreate with
       this realm's %Array.prototype% and holding no own property but its indices and `length`: §22.1.3.23
       String.prototype.split's CreateArrayFromList, written by concolic_call_hook where step 3 dispatches to no
       method of the separator. `ty` is CTY_OBJECT wherever it is set; 0 says nothing. */
    uint8_t is_array;
    /* Whether this value is a module namespace exotic object (ECMAScript §10.4.6) of a module whose evaluation
       completed normally, in every world: written by concolic_import_namespace. `ty` is CTY_OBJECT wherever it is
       set; 0 says nothing. */
    uint8_t module_namespace;
    /* The unit every value of a URL component's getter begins with unless it is empty, the value then holding at
       least one unit more (HTML §7.2.4's and URL §6.1's search and hash getters answer "" for an empty
       component), or as `lead_kind` says (concolic.h's UrlLead). Written with its class by concolic_state_url_component; 0 states nothing. */
    uint8_t lead;
    uint8_t lead_kind;
} Concolic;

/* Whether `c` is a concatenation kept by its operands, and the page's bytes of its spelling before its first
   hole, owned (both defined with the spelling). */
static int cat_is(const Concolic *c);
static char *cat_prefix(const Concolic *c);
/* A value's piece runs: how many, and each meeting a window of units (defined with the concatenation's). */
typedef int (*PieceFn)(void *ud, const JSUnknownPiece *p);
static uint64_t piece_count(const Concolic *c);
static int pieces_each(const Concolic *c, uint32_t from, uint32_t to, PieceFn fn, void *ud);

/* The value's injection identity, wherever the record keeps it. */
#define CSRC(c) ((c)->src_is_shape ? (c)->shape : (c)->src)
#define READ_SRC(c) ((c)->read ? (c)->read : CSRC(c))

/* The record's layout (quickjs.h's JSRecordLayout): the runtime releases and marks a Concolic by it, so a field
   this record owns is named here and nowhere else. */
static uint32_t aff_n(const void *r) { return (uint32_t)((const ConcolicAffine *)r)->n; }
static const JSRecordField AFF_FIELDS[] = {
    { offsetof(ConcolicAffine, term), JS_REC_CSTR_ARRAY, 0, aff_n, NULL },
    { offsetof(ConcolicAffine, disp), JS_REC_CSTR_ARRAY, 0, aff_n, NULL },
    { offsetof(ConcolicAffine, k), JS_REC_POD_ARRAY, sizeof(double), aff_n, NULL },
    { offsetof(ConcolicAffine, lo), JS_REC_POD_ARRAY, sizeof(double), aff_n, NULL },
};
static const JSRecordLayout AFF_LAYOUT = {
    sizeof(ConcolicAffine), NULL, 0, AFF_FIELDS, (int)(sizeof AFF_FIELDS / sizeof AFF_FIELDS[0]), NULL
};
static size_t unit_class_size(const void *r)
{
    return sizeof(UnitClass) + (size_t)2 * (size_t)((const UnitClass *)r)->n * sizeof(uint16_t);
}
static const JSRecordLayout UNIT_CLASS_LAYOUT = { sizeof(UnitClass), NULL, 0, NULL, 0, unit_class_size };
static const uint16_t PIECE_VALS[] = { offsetof(JSUnknownPiece, unknown) };
static const JSRecordField PIECE_FIELDS[] = { { offsetof(JSUnknownPiece, codec), JS_REC_INTERNED, 0, NULL, NULL } };
static const JSRecordLayout PIECE_LAYOUT = { sizeof(JSUnknownPiece), PIECE_VALS, 1, PIECE_FIELDS, 1, NULL };
static uint32_t c_sp_nargs(const void *r) { return (uint32_t)((const Concolic *)r)->sp_nargs; }
static uint32_t c_conj_n(const void *r) { return (uint32_t)((const Concolic *)r)->conj_n; }
static uint32_t c_cat_op0(const void *r) { return ((const Concolic *)r)->cat_val & 1u; }
static uint32_t c_cat_op1(const void *r) { return ((const Concolic *)r)->cat_val >> 1 & 1u; }
static uint32_t c_cat_dig(const void *r) { return ((const Concolic *)r)->cat_dig ? CAT_DIG_BYTES : 0; }
static uint32_t c_piece_n(const void *r) { return (uint32_t)((const Concolic *)r)->piece_n; }
static uint32_t c_split_rec(const void *r) { return ((const Concolic *)r)->split_rec; }
static uint32_t c_split_bounds(const void *r) { return 2 * ((const Concolic *)r)->split_n; }
static uint32_t c_kept_n(const void *r) { return (uint32_t)((const Concolic *)r)->kept_n; }
static void shape_mid_release(JSRuntime *rt, void *mid) { (void)rt; free(mid); }
static void *shape_mid_rebuild(const void *r);
static const JSRecordCache SHAPE_MID_CACHE = { shape_mid_release, shape_mid_rebuild };
static uint32_t c_match_prog_len(const void *r) { return ((const Concolic *)r)->match_prog_len; }
#define C_CSTR(f) { offsetof(Concolic, f), JS_REC_CSTR, 0, NULL, NULL }
static const JSRecordField CONCOLIC_FIELDS[] = {
    C_CSTR(shape), C_CSTR(src), C_CSTR(root), C_CSTR(ident), C_CSTR(br_key), C_CSTR(cmp_tok), C_CSTR(cmp_subj),
    C_CSTR(cmp_subj_ident), C_CSTR(typeof_of), C_CSTR(cmp_typeof_of), C_CSTR(rel_tok), C_CSTR(rel_subj),
    C_CSTR(ord_term), C_CSTR(step_ident), C_CSTR(step_shape),
    C_CSTR(member), C_CSTR(read), C_CSTR(facet_src), C_CSTR(sp_meth), C_CSTR(sp_subj), C_CSTR(key_atom), C_CSTR(str_of),
    C_CSTR(str_of_shape), C_CSTR(search_recv), C_CSTR(search_tok), C_CSTR(search_of), C_CSTR(match_recv), C_CSTR(match_name), C_CSTR(match_of), C_CSTR(kept_op),
    C_CSTR(pos_recv), C_CSTR(pos_tok), C_CSTR(cut_recv), C_CSTR(cut_tok),
    C_CSTR(cat_lit), C_CSTR(cat_lead),
    { offsetof(Concolic, cat_op[0]), JS_REC_VALUE_IF, 0, c_cat_op0, NULL },
    { offsetof(Concolic, cat_op[1]), JS_REC_VALUE_IF, 0, c_cat_op1, NULL },
    { offsetof(Concolic, cat_dig), JS_REC_POD_ARRAY, 1, c_cat_dig, NULL },
    { offsetof(Concolic, sp_args), JS_REC_CSTR_ARRAY, 0, c_sp_nargs, NULL },
    { offsetof(Concolic, conj), JS_REC_CSTR_ARRAY, 0, c_conj_n, NULL },
    { offsetof(Concolic, aff), JS_REC_RECORD, 0, NULL, &AFF_LAYOUT },
    { offsetof(Concolic, unit_class), JS_REC_RECORD, 0, NULL, &UNIT_CLASS_LAYOUT },
    { offsetof(Concolic, tail_class), JS_REC_RECORD, 0, NULL, &UNIT_CLASS_LAYOUT },
    { offsetof(Concolic, cat_hole_class), JS_REC_RECORD, 0, NULL, &UNIT_CLASS_LAYOUT },
    { offsetof(Concolic, piece), JS_REC_INLINE_ARRAY, 0, c_piece_n, &PIECE_LAYOUT },
    { offsetof(Concolic, split_of), JS_REC_VALUE_IF, 0, c_split_rec, NULL },
    { offsetof(Concolic, split_pos), JS_REC_POD_ARRAY, sizeof(uint32_t), c_split_bounds, NULL },
    { offsetof(Concolic, kept), JS_REC_VALUE_ARRAY, 0, c_kept_n, NULL },
    { offsetof(Concolic, shape_mid), JS_REC_CACHE, 0, NULL, NULL, NULL, &SHAPE_MID_CACHE },
    { offsetof(Concolic, match_prog), JS_REC_POD_ARRAY, 1, c_match_prog_len, NULL },
};
#undef C_CSTR
static const uint16_t CONCOLIC_VALS[] = { offsetof(Concolic, example), offsetof(Concolic, proto),
                                         offsetof(Concolic, json_text) };
static const JSRecordLayout CONCOLIC_LAYOUT = {
    sizeof(Concolic), CONCOLIC_VALS, 3, CONCOLIC_FIELDS, (int)(sizeof CONCOLIC_FIELDS / sizeof CONCOLIC_FIELDS[0]),
    NULL
};

/* §6.1's eight language types, one bit each, so a mint can state a set (`x - 1` is a Number or a BigInt). */
enum {
    CTY_UNDEFINED = 1u << 0, CTY_NULL = 1u << 1, CTY_BOOLEAN = 1u << 2, CTY_STRING = 1u << 3,
    CTY_SYMBOL = 1u << 4, CTY_NUMBER = 1u << 5, CTY_BIGINT = 1u << 6, CTY_OBJECT = 1u << 7,
    CTY_NUMERIC = CTY_NUMBER | CTY_BIGINT,
};
/* A mint's statement of its result's type set, defined below. */
static void concolic_type_state_at(JSValueConst r, unsigned ty, const char *file, int line);
#define concolic_type_state(r, ty) concolic_type_state_at((r), (ty), __FILE__, __LINE__)

/* One disposer for an owned list of spelled strings, shared by every record that holds one (a call predicate's
   arguments on the value and on ConcolicPred, a conjunction's conjuncts). These are C strings outside the GC
   walk, so a list freed at only some of its sites leaks. */
static void ident_list_free(char **args, int n) {
    int i;
    for (i = 0; i < n; i++) free(args[i]);
    free(args);
}

void concolic_pred_copy(ConcolicPred *dst, const ConcolicPred *src) {
    int k;
    dst->method = reclaim_strdup(src->method);
    CHECK(dst->method, "concolic: OOM copying the method a flow's own gate called");
    dst->nargs = src->nargs;
    dst->holds = src->holds;
    dst->test = src->test;
    dst->args = NULL;
    if (!src->nargs) return;
    dst->args = reclaim_malloc((size_t)src->nargs * sizeof(char *));
    CHECK(dst->args, "concolic: OOM copying a gate's argument list");
    for (k = 0; k < src->nargs; k++) {
        dst->args[k] = reclaim_strdup(src->args[k]);
        CHECK(dst->args[k], "concolic: OOM copying an argument a flow's own gate passed");
    }
}

void concolic_pred_release(ConcolicPred *p) {
    free(p->method);
    ident_list_free(p->args, p->nargs);
    p->method = NULL; p->args = NULL; p->nargs = 0;
}

/* ── The loose equality's holding arm, as a row ──────────────────────────────────────────────────────────────
 * concolic.h says what the row is and why it is not a ConcolicPred. These three functions are its whole
 * ownership contract: several holders keep sets of rows, so a field added to the struct has one place it is
 * copied and one where it is released. */
int concolic_looseeq_same(const ConcolicLooseEq *p, ConcolicLit kind, const char *tok) {
    /* The kind is half the comparison: §7.1.19 ToString ( arg ) maps `undefined`, `null`, `0` and `false` onto
       text that is also a legal String operand, so comparing spellings alone would merge `x == undefined` with
       `x == "undefined"`. pred_new asserts the same pair and concolic_pin refuses to split it. */
    return p->kind == (signed char)kind && !strcmp(p->tok, tok);
}

void concolic_looseeq_copy(ConcolicLooseEq *dst, const ConcolicLooseEq *src) {
    dst->kind = src->kind;
    dst->tok = reclaim_strdup(src->tok);
    CHECK(dst->tok, "concolic: OOM copying the operand a flow's own loose equality held against");
}

void concolic_looseeq_release(ConcolicLooseEq *p) {
    free(p->tok);
    p->tok = NULL; p->kind = (signed char)CONCOLIC_LIT_NONE;
}

/* The kind as a report names it (concolic.h says why this is not lit_tag). The switch has no `default`, so a
   kind added to ConcolicLit draws a -Wswitch warning here and reaches the DFAIL below at run time. */
const char *concolic_lit_report_name(ConcolicLit k)
{
    switch (k) {
    case CONCOLIC_LIT_STRING:    return "string";
    case CONCOLIC_LIT_NUMBER:    return "number";
    case CONCOLIC_LIT_BOOL:      return "boolean";
    case CONCOLIC_LIT_NULL:      return "null";
    case CONCOLIC_LIT_UNDEFINED: return "undefined";
    case CONCOLIC_LIT_BIGINT:    return "bigint";
    case CONCOLIC_LIT_NONE:      break;
    }
    DFAILF("a domain row reached the emission carrying a kind this file has no report word for (%d) — a row is "
           "written only where the operand HAS a spelling, and a reviewer reading `== undefined` must be able "
           "to tell the value from the nine-character string, which is exactly what the kind says", (int)k);
    return NULL;
}

/* ── The one encoding ───────────────────────────────────────────────────────────────────────────────────────
 * Every identity this file composes and every constraint key decide.c builds is a tag plus a sequence of
 * fields, each written `<byte length>:<bytes>`:
 *   - no field's contents can spell another field's boundary, so two different sequences never write the same
 *     string. A separator with a forbidden byte (concolic_source_wrap_joint's scheme) cannot work here: a
 *     member is often a property name, which a page may spell with any byte.
 *   - the length is measured and written by the same function, so no buffer can truncate; a truncated key is
 *     two predicates under one name.
 * An absent member makes the whole composition absent (see the struct above).
 * A spelling longer than CONCOLIC_IDENT_SPELL_MAX is replaced by its digest (ident_digest), so every identity is
 * bounded: a member is itself a composition, and a loop that derives a value from itself twice per iteration
 * (`src = src.substring(re.exec(src)[0].length)`) would otherwise double its identity at every iteration. */
#define CONCOLIC_IDENT_SPELL_MAX 256

/* A field's `<byte length>:` prefix, written into the end of `pre` in decimal; answers where it starts. */
static size_t ident_field_prefix(char pre[24], size_t l)
{
    size_t at = 23;

    pre[at] = ':';
    do {
        pre[--at] = (char)('0' + l % 10);
        l /= 10;
    } while (l);
    return at;
}

static size_t ident_field_len(const char *f)
{
    char pre[24];
    size_t l = strlen(f);

    return 24 - ident_field_prefix(pre, l) + l;
}

static size_t ident_field_put(char *out, size_t at, const char *f)
{
    char pre[24];
    size_t l = strlen(f), from = ident_field_prefix(pre, l);

    memcpy(out + at, pre + from, 24 - from);
    memcpy(out + at + (24 - from), f, l);
    return at + (24 - from) + l;
}

/* The identity of a spelling too long to keep: the composition `#` over the first 128 bits of the spelling's
   SHA-256, in hex. No other composition uses the tag, so a digest never equals a spelled identity, and two
   spellings share one only by a 128-bit collision. It is a function of the spelling alone, so it is the same on
   the minting flow, on a cold-tier resume and in the next session. Takes ownership of `spelled`. */
static char *ident_digest(char *spelled, size_t len)
{
    static const char HEX[] = "0123456789abcdef";
    uint8_t d[SECURE_HASH_MAX_DIGEST];
    char hex[33];
    const char *f[1];
    SecureHash h;
    char *out;
    int i;

    secure_hash_init(&h, SECURE_HASH_SHA256);
    secure_hash_update(&h, (const uint8_t *)spelled, len);
    secure_hash_finish(&h, d, sizeof d);
    free(spelled);
    for (i = 0; i < 16; i++) {
        hex[2 * i] = HEX[d[i] >> 4];
        hex[2 * i + 1] = HEX[d[i] & 15];
    }
    hex[32] = '\0';
    f[0] = hex;
    out = concolic_ident_compose("#", f, 1);
    DCHECK(out != NULL && strlen(out) <= CONCOLIC_IDENT_SPELL_MAX,
           "an identity's digest was itself longer than the bound it replaces a spelling under");
    return out;
}

/* The probe the running world reads components as (input_map.h), borrowed; NULL outside a probe's run. */
static InputProbe *g_probed;

char *concolic_ident_compose(const char *tag, const char *const *fields, int n)
{
    size_t len, at;
    char *out;
    int i;

    DCHECK(tag != NULL,
           "an identity was composed with no TAG — the tag is what keeps a field read, a call, an arithmetic "
           "result and a comparison over the same operands four different values");
    DCHECK(n == 0 || fields != NULL, "an identity was composed with a member count and no members");
    for (i = 0; i < n; i++)
        if (!fields[i]) return NULL;   /* an unspellable member makes the whole identity absent */
    len = ident_field_len(tag);
    for (i = 0; i < n; i++) len += ident_field_len(fields[i]);
    out = reclaim_malloc(len + 1);
    CHECK(out, "concolic: OOM composing an identity — a value whose identity could not be spelled would be "
               "decided by whatever constraint another value left under the key it fell back to");
    at = ident_field_put(out, 0, tag);
    for (i = 0; i < n; i++) at = ident_field_put(out, at, fields[i]);
    out[at] = '\0';
    DCHECK(at == len, "an identity was composed to a different length than it was measured for");
    if (len > CONCOLIC_IDENT_SPELL_MAX) out = ident_digest(out, len);
    if (g_probed) input_probe_composed(g_probed, out, fields, n);
    return out;
}

/* The canonical order over a set of identity strings, kept with the encoding because it is the second half of
   the same rule: the encoding gives two sequences two keys, this gives two spellings of one set (a joint
   provenance's sources, a conjunction's conjuncts) one key, so a flow that decided under one spelling does not
   fork again under another. It orders by `strcmp` alone, and identities are text composed from program facts,
   so the order is the same on the minting flow, on a cold-tier resume and in the next session. Insertion sort;
   `order` receives indices and the members are never moved. */
static void ident_set_order(const char *const *idents, int n, int *order)
{
    int i, j;

    for (i = 0; i < n; i++) order[i] = i;
    for (i = 1; i < n; i++) {
        int cur = order[i];
        for (j = i; j > 0 && strcmp(idents[order[j - 1]], idents[cur]) > 0; j--) order[j] = order[j - 1];
        order[j] = cur;
    }
}

/* A display shape that formats a number, sized from its parts; one assembled from strings alone is shape_cat's.
   concolic_exotic_get's shape is also the field path an @S candidate is injected at, so a truncated shape would
   give two sources one provenance. Measured once, written once, freed by the caller. */
static char *shapef(const char *fmt, ...)
{
    va_list ap;
    int n, m;
    char *out;

    va_start(ap, fmt);
    n = vsnprintf(NULL, 0, fmt, ap);
    va_end(ap);
    CHECK(n >= 0, "concolic: a display shape could not be measured");
    out = reclaim_malloc((size_t)n + 1);
    CHECK(out, "concolic: OOM building a display shape");
    va_start(ap, fmt);
    m = vsnprintf(out, (size_t)n + 1, fmt, ap);
    va_end(ap);
    DCHECK(m == n, "a display shape was written to a different length than it was measured for");
    (void)m;
    return out;
}

/* A display shape that is its parts written one after another: `n` borrowed NUL-terminated strings, measured
   once and copied once, so a shape assembled from strings is never formatted. Freed by the caller. A NULL part
   is a caller that skipped its `? :` default; the release arm spells it as shapef's printf did. */
static char *shape_cat_parts(const char *const *parts, size_t n)
{
    size_t total = 0, at = 0, i;
    char *out;

    for (i = 0; i < n; i++) {
        DCHECK(parts[i] != NULL, "a display shape was assembled from an absent part; its caller writes the "
                                 "`{}` or `?` that stands for an operand with no shape");
        total += strlen(parts[i] ? parts[i] : "(null)");
    }
    out = reclaim_malloc(total + 1);
    CHECK(out, "concolic: OOM building a display shape");
    for (i = 0; i < n; i++) {
        const char *p = parts[i] ? parts[i] : "(null)";
        size_t l = strlen(p);
        memcpy(out + at, p, l);
        at += l;
    }
    out[at] = '\0';
    return out;
}
#define shape_cat(...)                                                                                     \
    shape_cat_parts((const char *const[]){ __VA_ARGS__ },                                                  \
                    sizeof((const char *const[]){ __VA_ARGS__ }) / sizeof(const char *))

/* Which kind of concrete operand this is, and whether this engine may spell it at all. Asked here and nowhere
   else, because a comparison spells its other operand twice (as half the predicate's identity and as the value
   the taken arm pins to) and two classifications could disagree. An Object or a Symbol is unspellable:
   §7.1.19 ToString ( arg ) sends an Object to ToPrimitive, which would run the page's own valueOf/toString from
   a C activation with no flow base under it, and throws a TypeError for a Symbol. */
static ConcolicLit operand_kind(JSValueConst v)
{
    if (JS_IsString(v))    return CONCOLIC_LIT_STRING;
    if (JS_IsNumber(v))    return CONCOLIC_LIT_NUMBER;
    if (JS_IsBool(v))      return CONCOLIC_LIT_BOOL;
    if (JS_IsNull(v))      return CONCOLIC_LIT_NULL;
    if (JS_IsUndefined(v)) return CONCOLIC_LIT_UNDEFINED;
    if (JS_IsBigInt(v))    return CONCOLIC_LIT_BIGINT;
    /* An Object or a Symbol: no ConcolicLit spelling. That is about the value, not about whether it can be
       named; an intrinsic is named by its realm slot, which literal_ident reaches separately. */
    return CONCOLIC_LIT_NONE;
}

/* The kind's one-letter field in a composed identity. One speller, because the identity a page's `x === 5`
   composes and the identity a component's declared member composes must be byte-identical, or they are two
   constraint entries over one predicate, each forking the other's settled gate (page_visibility.h relies on
   this). */
static const char *lit_tag(ConcolicLit k)
{
    switch (k) {
    case CONCOLIC_LIT_STRING:    return "s";
    case CONCOLIC_LIT_NUMBER:    return "n";
    case CONCOLIC_LIT_BOOL:      return "b";
    case CONCOLIC_LIT_NULL:      return "z";
    case CONCOLIC_LIT_UNDEFINED: return "u";
    case CONCOLIC_LIT_BIGINT:    return "g";
    case CONCOLIC_LIT_NONE:      break;
    }
    DFAILF("a concrete operand was spelled under a kind this file does not name (%d) — the kind is composed "
           "into the predicate's identity, so an unnamed one either composes no key at all or shares the key "
           "of a comparison against a different type", (int)k);
    return NULL;
}

/* The pinned value, back: the one place a stored (kind, spelling) pair becomes a JSValue again, so the read
   sites cannot disagree about what a pin means. It mints the real value, not a display of it: concretize-on-pin
   decides later branches by running the real predicate, which needs the value the flow proved. A Number comes
   back through §7.1.4 ToNumber ( arg ), the inverse of the §7.1.19 ToString ( arg ) that spelled it, run on
   a String primitive so no page code runs. -0 comes back as +0, which is a witness and not a fabrication:
   §6.1.6.1.20 Number::toString ( x, radix ) spells both zeroes "0" and §7.2.14 IsStrictlyEqual ( x, y ) holds
   for `-0 === 0`. */
static JSValue pin_mint(JSContext *ctx, ConcolicLit kind, const char *val)
{
    DCHECK(val != NULL, "a pinned value was minted from no spelling — the kind and the text are written "
                        "together at concolic_pin, so a kind with no text is an entry whose own writer did "
                        "not know what it had pinned");
    switch (kind) {
    case CONCOLIC_LIT_STRING:    return JS_NewString(ctx, val);
    case CONCOLIC_LIT_NULL:      return JS_NULL;
    case CONCOLIC_LIT_UNDEFINED: return JS_UNDEFINED;
    case CONCOLIC_LIT_BOOL:
        DCHECK(!strcmp(val, "true") || !strcmp(val, "false"),
               "a Boolean pin was spelled as something §7.1.19 ToString of a Boolean never produces — the "
               "spelling is the operand the page's own predicate wrote, so anything else is a token minted "
               "somewhere that does not go through literal_tok");
        return JS_NewBool(ctx, !strcmp(val, "true"));
    case CONCOLIC_LIT_NUMBER: {
        JSValue s = JS_NewString(ctx, val), n;
        if (JS_IsException(s)) return s;
        n = JS_ToNumber(ctx, s);
        JS_FreeValue(ctx, s);
        DCHECK(!JS_IsException(n),
               "§7.1.4 ToNumber ( arg ) threw over a String primitive — its String arm is §7.1.4.1 ToNumber "
               "Applied to the String Type, which has no abrupt completion, so an exception here is a value "
               "that is not the string this line just minted");
        return n;
    }
    case CONCOLIC_LIT_BIGINT:
    case CONCOLIC_LIT_NONE:
        break;
    }
    DFAILF("a pin was stored under a kind the read-back cannot mint (%d) — concolic_pin refuses exactly the "
           "kinds this switch cannot answer, so reaching here means the store accepted one it may not hold "
           "and every later read of that source is about to compute a value of the wrong type", (int)kind);
    return JS_UNDEFINED;
}

/* The operand spelled: its §7.1.19 ToString ( arg ), owned by the caller, NULL where it has none. This is also
   the value an equality pins to, and must be: `""+x` is what a pinned source contributes to a URL the page
   builds, so the pin and the identity must be the same bytes.
   The kind comes back with the spelling (`pkind` may be NULL) as an out-parameter, so the caller cannot ask
   operand_kind a second time and hold two classifications of one value. */
static char *literal_tok(JSContext *ctx, JSValueConst v, ConcolicLit *pkind)
{
    ConcolicLit kind = operand_kind(v);
    const char *s;
    char *r;

    if (pkind) *pkind = kind;
    if (kind == CONCOLIC_LIT_NONE) return NULL;
    s = JS_ToCString(ctx, v);
    if (!s) return NULL;
    r = reclaim_strdup(s);
    CHECK(r, "concolic: OOM spelling a concrete operand");
    JS_FreeCString(ctx, s);
    return r;
}

/* An intrinsic's name, owned by the caller. The one speller, because the name is spent as an operand's identity
   and as its display shape. The registry is QuickJS's (JS_IntrinsicNameAny over JS_IntrinsicName): each realm's
   class_proto/class_ctor arrays, definitions and global object, qualified by the realm where a flow made it, and the
   well-known symbols below JS_ATOM_END. Each is fixed at its definition, so
   the name is reproducible by the replay a resumed flow performs, which an address is not (addresses are reused
   and no park carries one).
   NULL where the value is no intrinsic. A page-created closure, RegExp or ordinary object is named by
   creation_name; literal_ident's named residual lists the classes that have no name source yet. */
static char *intrinsic_name(JSContext *ctx, JSValueConst v)
{
    char buf[JS_INTRINSIC_NAME_MAX];
    int n = JS_IntrinsicNameAny(ctx, v, buf, sizeof buf);
    char *r;

    if (n < 0) return NULL;
    DCHECK(n < (int)sizeof buf,
           "an intrinsic's name did not fit the buffer quickjs.h's own bound sizes for it — the two are tied "
           "by a _Static_assert there, so this fires only if that bound was widened past this buffer, and a "
           "TRUNCATED name is two intrinsics under one constraint key and one property atom");
    r = reclaim_strdup(buf);
    CHECK(r, "concolic: OOM copying an intrinsic's name");
    return r;
}

/* A registered symbol's key, owned by the caller; one speller for intrinsic_name's reason. The registry is the
   standard's (JS_SymbolRegistryKey): §20.4.2.4 Symbol.for ( key ) returns the symbol already registered under a
   key and only otherwise appends one, so the registry is 1:1 and the key is the symbol's whole name, with no
   ordinal needed.
   A key with an embedded NUL is refused, not asserted: the key is page bytes, and a NUL-terminated copy would
   truncate, putting two symbols under one name. Refusing answers absent, so both arms of every branch over
   that symbol stay. The length JS_ToCStringLen returns is what detects it.
   NULL where the value is not a registered symbol: a well-known symbol is intrinsic_name's, and a page's
   `Symbol("x")` is named by its creation (creation_name). */
static char *registry_key(JSContext *ctx, JSValueConst v)
{
    JSValue k = JS_SymbolRegistryKey(ctx, v);
    const char *s;
    size_t len;
    char *r;

    if (JS_IsUndefined(k)) return NULL;
    DCHECK(JS_IsString(k),
           "the symbol registry answered with something that is not the key's String — the atom struct IS "
           "that string, so a value of any other type here was composed somewhere other than the registry "
           "and the name about to be built from it names nothing");
    s = JS_ToCStringLen(ctx, &len, k);
    JS_FreeValue(ctx, k);
    if (!s) return NULL;
    if (len != strlen(s)) {   /* an embedded NUL — see above; absent rather than a truncated name */
        JS_FreeCString(ctx, s);
        return NULL;
    }
    r = reclaim_strdup(s);
    CHECK(r, "concolic: OOM copying a registered symbol's key");
    JS_FreeCString(ctx, s);
    return r;
}

/* A page-created value's creation name, owned by the caller; one speller for intrinsic_name's reason. Unlike
   the sources above it needs an ordinal: a function body is 1:1 with its position (JS_OrphanHash), but a
   factory called three times is one site and three closures, and naming them alike would let iteration 1's
   constraint refine 2 and 3 and lose arms. The ordinal is the running flow's count of the name's tag and site,
   minted at the value's creation (JSConcolicHooks.mint_ordinal, installed below) and carried by the object.
   One question over several classes, asked once: the per-class site composer lives in the engine (a closure's
   body locator, a RegExp's source and flags, an object's creating code position) and the class namespace rides
   the returned name (`fn@`, `re@`, `ob@`, `ar@`, `ta@`, `cf@`, `xo@`, `pl@`, `sy@`), so this file keeps no
   list of classes. NULL where the engine has no creation name: a class with no site composer, a session that mints no
   ordinals, and a value made at host time. */
/* Whether `s` spells a creation name: one or more printable ASCII bytes other than space, which every spelling
   above is (a class tag, hex, `#`, decimal, `@`, `%`). An identity's fields are length-prefixed bytes the
   host reads back as UTF-8, so a name that is not this was never composed by a speller. */
static bool creation_name_spelled(const char *s)
{
    if (!*s) return false;
    for (; *s; s++)
        if ((unsigned char)*s < 0x21 || (unsigned char)*s > 0x7e) return false;
    return true;
}

static char *creation_name(JSContext *ctx, JSValueConst v)
{
    char buf[JS_CREATION_NAME_MAX];
    char *r = platform_object_name(ctx, v);
    int n;

    /* A platform object the host names (an element by its creation, a realm's singleton by its slot) takes that
       name over its wrapper's creation, which a collected and remade wrapper does not keep; the spellings (`el@`,
       `parse#`, `%document%`) share no prefix with the engine's. */
    if (r) {
        DCHECKF(creation_name_spelled(r), "a platform object's name `%s` is not a creation name's spelling", r);
        return r;
    }
    n = JS_CreationName(ctx, v, buf, sizeof buf);
    if (n < 0) return NULL;   /* no creation name: JS_CreationName wrote nothing into `buf` */
    DCHECK(n < (int)sizeof buf,
           "a creation name did not fit the buffer quickjs.h's own bound sizes for it — the two are tied by "
           "an assert at the composition there, so this fires only if that bound was widened past this "
           "buffer, and a TRUNCATED name is two page-created values under one constraint key and one "
           "property atom");
    DCHECK(creation_name_spelled(buf), "JS_CreationName answered a length over a buffer that holds no name");
    r = reclaim_strdup(buf);
    CHECK(r, "concolic: OOM copying a creation name");
    return r;
}

/* A concrete operand's identity is its value, and its type is part of that: `x === 5` and `x === "5"` are two
   predicates whose operands print alike. An Object or a Symbol has no identity in that sense (its address does
   not survive a park, and coercing it would run page code from C) unless a name source below can name it;
   otherwise its identity is absent and both arms of a branch over it stay. */
/* Why the last operand an identity was composed from had none, its creation-name tag and its class, for the next
   mint (concolic_alloc_shaped), which records them on a value whose identity is absent and clears them. Diagnostic
   state of the instance: what a decision reads is the value's own record. */
static uint8_t g_nameless_note, g_nameless_note_tag;
static uint16_t g_nameless_note_class;

/* The creation-name class tags JS_CreationNameAbsence answers, indexed by a value's `nameless_tag` (0 is none). An
   index rather than the tag's address, so a record parked by one build reads the same in another. */
static const char *const NAMELESS_TAGS[] = { NULL, "ob", "xo", "pl", "cf", "ar", "ag", "ta", "dv", "re", "fn" };

static uint8_t nameless_tag_index(const char *tag)
{
    uint8_t i;

    if (!tag) return 0;
    for (i = 1; i < sizeof NAMELESS_TAGS / sizeof NAMELESS_TAGS[0]; i++)
        if (!strcmp(NAMELESS_TAGS[i], tag)) return i;
    DFAILF("a creation-name tag `%s` is not in NAMELESS_TAGS — JS_CreationName gained a class this list does not "
           "name; add it", tag);
    return 0;
}

static void concolic_nameless_note(JSContext *ctx, JSValueConst v, ConcolicNameless why)
{
    const char *tag = NULL;

    g_nameless_note = (uint8_t)why;
    g_nameless_note_tag = 0;
    g_nameless_note_class = 0;
    if (!JS_IsObject(v)) return;
    switch (JS_CreationNameAbsence(ctx, v, &tag)) {
    case JS_CREATION_ABSENT_NO_COMPOSER: g_nameless_note = CONCOLIC_NAMELESS_NO_COMPOSER; break;
    case JS_CREATION_ABSENT_UNBUILT:     g_nameless_note = CONCOLIC_NAMELESS_UNBUILT; break;
    case JS_CREATION_ABSENT_NO_ORDINAL:  g_nameless_note = CONCOLIC_NAMELESS_NO_ORDINAL; break;
    case JS_CREATION_ABSENT_NOT_OBJECT:
    case JS_CREATION_NAMED:
        DFAIL("an object operand no name source named has a creation name, or is no object, by "
              "JS_CreationNameAbsence — creation_name and it ask one class question, so they disagree only if "
              "one of them stopped asking it");
        break;
    }
    g_nameless_note_tag = nameless_tag_index(tag);
    g_nameless_note_class = (uint16_t)JS_GetClassID(v);
}

/* A nameless value's reason, noted for the value about to be composed from it: every read of another value's
   identity (concolic_ident_c, concolic_branch_ident_c) carries it, so the composed value states the operand's
   reason rather than UNNOTED. */
static void nameless_carry(const Concolic *c)
{
    g_nameless_note = c->nameless;
    g_nameless_note_tag = c->nameless_tag;
    g_nameless_note_class = c->nameless_class;
}

ConcolicNameless concolic_nameless(JSValueConst v, const char **tag)
{
    Concolic *c = JS_GetConcolicRecord(v);

    DCHECK(c != NULL && c->ident == NULL, "a value's nameless class was asked of a value with an identity");
    DCHECK(c->nameless != CONCOLIC_NAMED, "a value with no identity records no reason for it — every mint passes "
                                          "concolic_alloc_shaped, which writes one wherever `ident` is NULL");
    *tag = NAMELESS_TAGS[c->nameless_tag];
    return (ConcolicNameless)c->nameless;
}

const char *concolic_nameless_class(JSContext *ctx, JSValueConst v, char *buf, size_t size)
{
    Concolic *c = JS_GetConcolicRecord(v);
    JSAtom a;
    const char *s;

    DCHECK(c != NULL && c->ident == NULL, "a value's nameless class was asked of a value with an identity");
    if (c->nameless_class == 0) {
        snprintf(buf, size, "a primitive");
        return buf;
    }
    a = JS_GetClassName(JS_GetRuntime(ctx), c->nameless_class);   /* owned */
    s = a != JS_ATOM_NULL ? JS_AtomToCString(ctx, a) : NULL;
    snprintf(buf, size, "class %u (%s)", (unsigned)c->nameless_class, s ? s : "unregistered");
    if (s) JS_FreeCString(ctx, s);
    JS_FreeAtom(ctx, a);
    return buf;
}

static char *literal_ident(JSContext *ctx, JSValueConst v)
{
    ConcolicLit kind = operand_kind(v);
    const char *f[2];
    char *tok, *r;

    if (kind == CONCOLIC_LIT_NONE) {
        /* An intrinsic is a singleton of its realm and is named by the slot it occupies, so
           `while (n !== Object.prototype)`, the end of every prototype walk, is a branch with an identity. The
           tag is `i`, not `k`: `k` composes a spelled ConcolicLit, and one tag over both would let the string
           `"%Array%"` and %Array% share a constraint key. No pin follows from any name in this arm: literal_tok
           answers NULL, and §7.2.14 IsStrictlyEqual ( x, y ) step 1 is false for every string the solver could
           substitute. A name lets concolic_branch_decided collapse a repeated question; N distinct named
           operands still owe N questions. */
        /* Named residual. Not covered: an object or a Symbol made where no creation ordinal is minted (host
           time, a compile stint, a fork's assembly, a realization no definition names); a branch over one has no
           key, which decide_arm refuses. Next diff: a name for each such creation the census reaches. How its
           absence shows: a rendered shape with `?` at an operand position and decide_arm's keyless DFAIL for
           that reason; at the sharpest, concolic_exotic_own_names' `!c->ident` arm aborting on a record whose
           shape is spelled except for one `?` argument, since an absent argument makes the whole call identity
           absent.
           An object built inside a C builtin (every record `JSON.parse` returns) shares the site of the call,
           so its ordinal does all the naming: locality is lost there, no arm is. */
        char *nm = intrinsic_name(ctx, v);
        const char *nf[1];
        if (nm) {
            nf[0] = nm;
            r = concolic_ident_compose("i", nf, 1);
            free(nm);
            return r;
        }
        /* The tag is the registry's own name, not `i`: a shared tag would let %Symbol.iterator% and a page's
           `Symbol.for("Symbol.iterator")` compose one constraint key. */
        nm = registry_key(ctx, v);
        if (nm) {
            nf[0] = nm;
            r = concolic_ident_compose("Symbol.for", nf, 1);
            free(nm);
            return r;
        }
        /* A page-created value: the first arm whose name is not 1:1 with anything the program states, so it
           carries an ordinal taken at creation (creation_name, JS_CreationName). A value is flow-private when
           made, so the ordinal is the running flow's; an ask-time mint would let two arms of one fork stamp a
           shared value from two counters.
           The tag `fn` covers every class JS_CreationName composes a site for; the class rides the returned
           name (`fn@…#n`, `re@…#n`, `ob@…#n`, `ar@…#n`), so classes cannot collide. It is not renamed to
           something class-neutral because decide.c's decision vector stores the asked question as a content
           hash of this string and parked flows carry it across the cold tier: a rename would orphan every
           parked arm over a page-created value. */
        nm = creation_name(ctx, v);
        if (!nm) {
            concolic_nameless_note(ctx, v, JS_VALUE_GET_TAG(v) == JS_TAG_SYMBOL ? CONCOLIC_NAMELESS_SYMBOL
                                                                                 : CONCOLIC_NAMELESS_NO_COMPOSER);
            return NULL;
        }
        nf[0] = nm;
        r = concolic_ident_compose("fn", nf, 1);
        free(nm);
        return r;
    }
    tok = literal_tok(ctx, v, NULL);   /* the kind is this function's own, read and gated on above */
    if (!tok) {
        concolic_nameless_note(ctx, v, CONCOLIC_NAMELESS_UNSPELLED);
        return NULL;
    }
    f[0] = lit_tag(kind); f[1] = tok;
    r = concolic_ident_compose("k", f, 2);
    free(tok);
    return r;
}

/* An operand's identity whichever kind it is, always owned by the caller (NULL = unspellable). */
static char *ident_of_operand(JSContext *ctx, JSValueConst v)
{
    if (concolic_is(v)) {
        const char *id = concolic_ident_c(v);
        char *r;
        if (!id) return NULL;   /* concolic_ident_c noted the operand's reason */
        r = reclaim_strdup(id);   /* a running flow's allocation: it sells the frontier's tail before it fails */
        CHECK(r, "concolic: OOM copying an operand's identity");
        return r;
    }
    return literal_ident(ctx, v);
}

/* A string operand, rendered as the page wrote it. The quotes matter: §7.1.19 ToString ( arg ) spells the
   Number 5 and the String "5" alike, and the display must not be coarser than the identity beside it. The two
   characters that could close the rendering early are escaped, so `f("a\"", "b")` and `f("a", "\"b")` differ.
   Owned. */
static char *shape_quote(const char *s)
{
    size_t i, j, n = strlen(s), extra = 0;
    char *out;

    for (i = 0; i < n; i++) if (s[i] == '"' || s[i] == '\\') extra++;
    out = reclaim_malloc(n + extra + 3);
    CHECK(out, "concolic: OOM quoting a string operand for a display shape");
    out[0] = '"';
    j = 1;
    for (i = 0; i < n; i++) {
        if (s[i] == '"' || s[i] == '\\') out[j++] = '\\';
        out[j++] = s[i];
    }
    out[j++] = '"';
    out[j] = '\0';
    return out;
}

/* A literal operand as a shape: the token a page writes for it, quoted for a String and suffixed `n` for a
   BigInt, so two operands the identity separates by kind are two shapes. `tok` is borrowed; owned result. */
static char *lit_shape(ConcolicLit kind, const char *tok)
{
    char *r = NULL;

    DCHECK(tok != NULL && kind != CONCOLIC_LIT_NONE,
           "a literal was shaped with no token or no kind — literal_tok answers both or neither, and an operand "
           "with neither renders `?` at its caller");
    switch (kind) {
    case CONCOLIC_LIT_STRING: r = shape_quote(tok); break;
    /* §6.1.6.2 The BigInt Type spells 5n as "5", the Number's spelling, so the `n` keeps the two apart as the
       identity's kind does. */
    case CONCOLIC_LIT_BIGINT: r = shape_cat(tok, "n"); break;
    case CONCOLIC_LIT_NUMBER:
    case CONCOLIC_LIT_BOOL:
    case CONCOLIC_LIT_NULL:
    case CONCOLIC_LIT_UNDEFINED:
        /* §7.1.19 ToString ( arg ) of each of these is the literal a page writes for it, and no two of the
           four spell one token, so the token alone separates what the identity separates. */
        r = shape_cat(tok);
        break;
    /* Refused above. Listed so the switch has no `default` and a kind added to ConcolicLit draws a -Wswitch
       warning; the release arm is the same "?" the unspellable path answers. */
    case CONCOLIC_LIT_NONE:
        r = shape_cat("?");
        break;
    }
    return r;
}

/* One operand's display: the shape twin of ident_of_operand. An unknown renders as its hole shape, a concrete
   operand as the literal the page wrote, an intrinsic as its %-name, and an operand this engine cannot spell as
   "?" (its identity is already absent by concolic_ident_compose's unspellable-member rule).
   Invariant: a shape separates every pair of operands its identity separates. keyname_record spends a shape to
   buy a property atom, so a coarser shape makes two distinct unknowns one slot on the page's object, and its
   assert catches that. Hence the kind is rendered (a quoted String, a BigInt's `n`): `f(x, 5)` and
   `f(x, "5")` are owed two shapes. literal_tok rather than JS_ToCString, for operand_kind's reason. Owned by
   the caller. */
static char *derived_operand_shape(JSContext *ctx, JSValueConst v)
{
    ConcolicLit kind;
    char *tok, *r;

    if (concolic_is(v)) {
        const char *sh = concolic_shape_c(v);
        return shape_cat(sh ? sh : "{}");
    }
    tok = literal_tok(ctx, v, &kind);
    /* An intrinsic renders as the name literal_ident composed its identity from, in §6.1.7.4 Well-Known
       Intrinsic Objects notation (`%Array.prototype%`), which a reader of the fork census can act on. */
    if (!tok) {
        char *nm = intrinsic_name(ctx, v);
        char *q;
        if (nm) { r = shape_cat(nm); free(nm); return r; }
        /* A registered symbol renders as the call the page wrote, from the key literal_ident composed its
           identity from. The key is quoted by shape_quote, so the shape separates every pair of keys the
           identity does, and `Symbol.for("k")` stays clear of a String operand's `"k"`. */
        q = registry_key(ctx, v);
        if (q) {
            char *quoted = shape_quote(q);
            r = shape_cat("Symbol.for(", quoted, ")");
            free(quoted); free(q);
            return r;
        }
        /* A page-created value renders as the creation name literal_ident composed its identity from. The name
           carries its class namespace (`fn@`, `re@`, `ob@`, `ar@`), so it cannot read as an intrinsic, a registered
           symbol, a String or a Number, and a class added to JS_CreationName moves both halves at once. */
        {
            char *cn = creation_name(ctx, v);
            if (cn && JS_VALUE_GET_TAG(v) == JS_TAG_SYMBOL) {
                /* A page Symbol renders as the call that made it, `Symbol("d")@<site>#<ordinal>`: its description,
                   quoted by shape_quote, for the reader, and its creation name after the tag, so the shape still
                   separates every pair of Symbols the identity does. */
                JSAtom a = JS_ValueToAtom(ctx, v);
                const char *d = a != JS_ATOM_NULL ? JS_AtomToCString(ctx, a) : NULL;
                char *quoted;

                CHECK(d != NULL, "concolic: OOM spelling a Symbol's description");
                DCHECKF(!strncmp(cn, "sy@", 3), "a Symbol's creation name `%s` is not spelled under its tag", cn);
                quoted = shape_quote(d);
                r = shape_cat("Symbol(", quoted, ")", cn + 2);
                free(quoted);
                JS_FreeCString(ctx, d);
                JS_FreeAtom(ctx, a);
                free(cn);
                return r;
            }
            if (cn) { r = shape_cat(cn); free(cn); return r; }
        }
        return shape_cat("?");
    }
    r = lit_shape(kind, tok);
    free(tok);
    return r;
}

static uint32_t concolic_mint_ordinal_hook(JSContext *ctx, uint64_t stem);
static uint64_t member_hash(const char *s);

/* A RegExp operand named by the value an algorithm reads off it (QuickJS's JS_RegExpValueName), owned; NULL
   where it has none, and its creation name stands. ECMAScript §13.2.7.3 Runtime Semantics: Evaluation makes a
   new object each time a literal is evaluated, so a creation name asks one test over one unknown again at every
   evaluation, and the second fork's arms can contradict the first's.
   Named residual. Not covered: a global or sticky expression's lastIndex, which §22.2.7.2 RegExpBuiltinExec
   ( regexp, string ) step 2 reads; the derivation is named after the example's run has written it, so each call
   spends one of this flow's ordinals of the value name and is a name of its own. Next diff builds: the lastIndex
   each such operand held where the machine met the unknown, kept on the step header and named in the ordinal's
   place. Absence shows as: one `g` test repeated at one lastIndex over one unknown forking at each call. */
static char *regexp_value_name(JSContext *ctx, JSValueConst v)
{
    int stateful = 0;
    JSValue nm = JS_RegExpValueName(ctx, v, &stateful);
    const char *s;
    size_t len;
    char *r;

    if (JS_IsUndefined(nm)) return NULL;
    CHECK(!JS_IsException(nm), "concolic: OOM spelling a regular expression's value name");
    s = JS_ToCStringLen(ctx, &len, nm);
    JS_FreeValue(ctx, nm);
    CHECK(s != NULL, "concolic: OOM copying a regular expression's value name");
    /* A source holding a NUL is page bytes a NUL-terminated copy would truncate onto another's name. */
    if (len != strlen(s)) { JS_FreeCString(ctx, s); return NULL; }
    r = stateful ? shapef("%s#%u", s, (unsigned)concolic_mint_ordinal_hook(ctx, member_hash(s))) : shape_cat(s);
    JS_FreeCString(ctx, s);
    return r;
}

/* An operand of a derivation or of a call over an unknown: `*ident` (NULL where unspellable) and `*shape`,
   both owned. The result is a function of the operation and of what it reads off each operand, so a RegExp is
   named by its value where it has a value name; a comparison's operand is an object's identity and takes
   ident_of_operand. The two are composed from one name, since a stateful expression's spends an ordinal.
   Named residual. Not covered: a plain object or an Array, named by its creation, so one written between two
   calls is one name and two of equal content are two. Next diff builds: no name for an operand whose content the
   algorithm reads and this file cannot spell, its branches forking by code site. Absence shows as: a member
   taking an arm its example contradicts with no fork, on a key naming an `ob@` or `ar@` operand. */
static void derived_operand_name(JSContext *ctx, JSValueConst v, char **ident, char **shape)
{
    char *vn = JS_IsRegExp(v) ? regexp_value_name(ctx, v) : NULL;

    if (vn) {
        const char *f[1] = { vn };

        *ident = concolic_ident_compose("re", f, 1);
        *shape = vn;
        return;
    }
    *ident = ident_of_operand(ctx, v);
    *shape = derived_operand_shape(ctx, v);
}

/* Mint a value derived from an unknown one. `ident` and `example` are consumed, and the candidate substitution
   applies as it does to a source read (see concolic_new). */
static JSValue concolic_derived(JSContext *ctx, const char *shape, const char *src, const char *root,
                                unsigned root_whose, char *ident, JSValue example);
/* …with `lead` stated (concolic_alloc_shaped). */
static JSValue concolic_derived_shaped(JSContext *ctx, const char *shape, const char *src, const char *root,
                                       unsigned root_whose, char *ident, JSValue example, JSValueConst lead);
/* …and the same without the substitution, for a value that is not a source read: a comparison result is a
   boolean the operator computed, and handing the attacker's payload back in its place would answer a predicate
   with a string. */
static JSValue concolic_alloc(JSContext *ctx, const char *shape, const char *src, const char *root,
                              unsigned root_whose, char *ident, JSValue example);

/* The per-flow path constraint: one map holding every fact this flow has learned about the unknown input it
   read. Concrete execution grounds all shared and interprocedural state, so only input variables are symbolic.
   Facts are keyed by what they are about: a pin by the source's `src` (what a later read of that source looks
   up), a decided truth by the predicate's key (decide.c composes it from the tested value's identity, the
   operator and both operands), and a domain row, an example contradiction and a ToString determination by the
   value's identity. One entry holds
   whatever its key names; every field is per-flow and travels with the entry, so a fork, a suspend and a
   resume carry one map. */
/* val, valkind: an EQ gate pinned the source to a concrete value on its true arm, so later reads compute the
   real @H value (`/api/admin`, never `/api/{state}.role`): concretize-on-pin. `valkind` is what the bytes
   spell, since §7.1.19 ToString ( arg ) alone cannot tell `undefined` from the nine-character string; pin_mint
   reads the pair, and the two are written and copied together.
   truth: a predicate was already decided in this flow. `if (cfg.admin)` pins nothing but fixes truthiness for
   this flow, and bundles test one flag repeatedly; without this N tests cost 2^N flows whose siblings are
   contradicted. It prunes only a branch on the same predicate the flow already fixed.
   truth_seen: `truth` was taken on the arm an example of the run gave for this key (concolic_constrain_branch).
   ex_contra: this flow took an arm the value's own example says a real session does not take
   (concolic_contradict_example).
   val_assumed: the arm that wrote `val` is one no example of this run confirmed (concolic_pin_note_assumed), so
   the pin is an assumption rather than an observation; written and copied with `val`.
   tostr: the §7.1.19 ToString ( arg ) of the value at this identity, determined by an engine test over that
   ToString which held (concolic_pin_tostring). It is not `val`: it states the String the value converts to,
   which an Object or a derivation can produce without being that String. */
/* ppin: the pins this flow made on values rooted at this key, kept only where the key is a declared
   principal. `event.origin`, `event.origin.toLowerCase()` and `String(event.origin)` are three identities and
   one demand on the attacker's principal. It is not `val`: writing the lowercased token under `message.origin`
   would make a later read of `event.origin` answer it, a fabricated value. A §7.2.13 IsLooselyEqual ( x, y )
   gate makes the demand without a determination, because its holding arm bounds the operand to a set.
   ptok: the String operands this flow passed to methods it called over the principal at this key, the constants
   message_compose_origins builds the flow's candidate origins from. A path fact, so a fork inherits it and a
   sibling's tests never reach it. */
/* The domain rows, each keyed by its value's identity (domain_key) and accumulated by conjunction within one flow:
   excl: the tokens an equality gate proved the value is not, on the arm `val` does not cover. Forced
   multi-path runs both arms of every `x === "admin"`, so this is the second flow's report of its parameter.
   pred: the call predicates branched on, each as the method name, the arguments and the arm taken. A call
   determines neither a value nor an interval, so it shares a record with neither.
   bnd: the interval an ordering gate narrowed the value to. A pointer, because most entries carry none. The two
   sides conjoin: `x > 5 && x < 100` keeps both, each narrowed (max for lo, min for hi), and a tie between an
   inclusive and an exclusive bound keeps the exclusive one.
   leq: the loose equalities that held, each as the operand the page wrote and its kind. A strict equality's
   holding arm determines a value (`val`); a loose one's (§7.2.13 IsLooselyEqual ( x, y )) bounds the operand
   to a set only that algorithm can read; both failing arms are `excl`. An exact repeat adds nothing. */
/* lang_in, lang_out: the recognizers (bits over g_langs) whose language this flow decided the source's String is
   in, and is not in (concolic_lang_file). */
/* types_out: the types (CONCOLIC_TYF_* bits) this flow proved the source at this key does not take — its type
   facet, filed on the operand's own key by concolic_equality_facet from a typeof equality's row or from the steps
   of §7.2.13 IsLooselyEqual / §7.2.14 IsStrictlyEqual over the token; cty_of_operand narrows by it. */
/* adec, adec_what, adec_arm, adec_neg: this flow took an arm no observation of the run established (its
   example contradicts it, or it has none) at the decision this key names, and the arm determined no value (a pin states the ones that did). `adec` is the decision as the
   page wrote it; for a branch `adec_arm` is the predicate's arm and `adec_neg` the polarity `adec` reads it in,
   for an outcome `adec_arm` is the completion; `adec_over` its subject's ConcolicOver bits, and `adec_open` one past the
   index in COND_KIND of the condition a proof states it by, 0 for none. Written once per key
   by concolic_note_assumed_branch/_outcome. */
/* One side of an interval, with its spelling. The number is what a merge orders bounds by; the text is the
   page's own §6.1.6.1.20 Number::toString ( x, radix ) of the literal, so nothing re-spells a double and
   reports a bound the source does not contain. */
typedef struct { double num; char *txt; signed char present; signed char inclusive; } BoundSide;
typedef struct { BoundSide lo, hi; } Bound;
/* srange: the set an occurrence index (a search result) is narrowed to on this path, keyed by its identity: the
   integers [lo, hi] less `ex`, inside the result's output domain {-1} ∪ [0, ∞). Each branch over the result
   narrows it by its own numeric fact (concolic_search_facet). sub: what those sets prove about the searched
   receiver, keyed by the receiver's identity and the search's `start`: `tok` occurs (holds 1) with its first
   occurrence at or after `start`, or `last` one at or before it, at [lo, hi], or no occurrence lies there
   (holds 0). `start` is 0 for a first occurrence and INFINITY for a last one that search the whole String. A
   tuple facet (concolic_tuple_facet) is one too: `tok` the tuple's
   name, `holds` its presence, and `vid` the identity of the value get(name) answered on the present arm, whose
   own facets are the value's domain; NULL for a substring facet and for a tuple no get read. */
typedef struct { double lo, hi; double *ex; int nex; } SearchRange;
typedef struct { char *tok; signed char holds, last; double lo, hi, start; char *vid; } SubFacet;
/* rx: the compiled RegExp programs a branch over a match of the receiver decided, keyed with `sub` by the
   receiver's identity: `prog` (`len` bytes, header included) matches the receiver from some index (holds 1)
   or from none (holds 0). The string domain composes a value from them (domain_compose). `of` is NULL for those, and
   for a program concolic_cut_facet wrote the injection identity of the String whose bytes it speaks of: a payload
   delivered there meets it by itself. `name` is the shape of the match's result (Concolic's `match_name`), NULL for
   a program no match of the page's ran. */
typedef struct { uint8_t *prog; uint32_t len; signed char holds; char *of, *name; } RxFacet;
typedef struct { char *key; char *val; signed char valkind; signed char val_assumed; char **excl; int nexcl;
                 Bound *bnd;
                 ConcolicPred *pred; int npred; ConcolicLooseEq *leq; int nleq;
                 ConcolicPrincipalPin *ppin; int nppin; char **ptok; int nptok;
                 signed char truth; signed char truth_seen; signed char ex_contra;
                 char *adec; int adec_arm; signed char adec_what; signed char adec_neg; unsigned char adec_over; signed char adec_open;
                 signed char needed;   /* the key is an attacker's source, and this path needs a value of it (concolic_needs_each) */
                 char *tostr;
                 char *prop;   /* the example the source at this key's string domain proposed (concolic_propose_step) */
                 /* …and the last one this path filed here, which a later question's prop_drop leaves: values the
                    path computed from it may reach a later sighting, so its witness names it. */
                 char *prop_chose;
                 unsigned short types_out, lang_in, lang_out;
                 SearchRange *srange; SubFacet *sub; int nsub; RxFacet *rx; int nrx; } Cons;

/* Whether a sighting's witness lists this entry: it holds a pin, an assumed decision over more than the world, or a chosen proposal, the
   three facts that raise or accompany flow_mark_pinned_value and the assumed notes (concolic_witness_set). */
static int cons_witnessed(const Cons *e)
{
    return e->val || (e->adec && (e->adec_over & ~(unsigned)CONCOLIC_OVER_WORLD)) || e->prop_chose;
}

static void bound_side_free(BoundSide *s) { free(s->txt); s->txt = NULL; s->present = 0; }
/* The one copy of one side, used by the fork's copy-up; a field added to BoundSide must be copied here or a
   sibling inherits half a fact. */
static void bound_side_copy(BoundSide *d, const BoundSide *s) {
    DCHECK(!s->present == !s->txt,
           "a bound side's presence and its spelling disagree — the two are written by one line, and a side "
           "that is present with no text is a bound the emission would read as a number it cannot print");
    *d = *s;
    d->txt = NULL;
    if (s->present) {
        d->txt = reclaim_strdup(s->txt);
        CHECK(d->txt, "concolic: OOM copying an inherited bound's spelling");
    }
}

/* One free for one entry, shared by the live head and a frozen segment, so a field added to the struct is freed
   in both. */
static void cons_entry_free(Cons *e) {
    int i;
    free(e->key);
    free(e->val);
    for (i = 0; i < e->nexcl; i++) free(e->excl[i]);
    free(e->excl);
    if (e->bnd) { bound_side_free(&e->bnd->lo); bound_side_free(&e->bnd->hi); free(e->bnd); }
    for (i = 0; i < e->npred; i++) concolic_pred_release(&e->pred[i]);
    free(e->pred);
    for (i = 0; i < e->nleq; i++) concolic_looseeq_release(&e->leq[i]);
    free(e->leq);
    for (i = 0; i < e->nppin; i++) concolic_principal_pin_release(&e->ppin[i]);
    free(e->ppin);
    for (i = 0; i < e->nptok; i++) free(e->ptok[i]);
    free(e->ptok);
    free(e->adec);
    free(e->tostr);
    free(e->prop);
    free(e->prop_chose);
    if (e->srange) { free(e->srange->ex); free(e->srange); }
    for (i = 0; i < e->nsub; i++) { free(e->sub[i].tok); free(e->sub[i].vid); }
    free(e->sub);
    for (i = 0; i < e->nrx; i++) { free(e->rx[i].prog); free(e->rx[i].of); free(e->rx[i].name); }
    free(e->rx);
}
/* …and one measurement: the freeze's byte census reads exactly the fields the free above disposes of. */
static long cons_entry_bytes(const Cons *e) {
    long n = (long)strlen(e->key) + 1 + (e->val ? (long)strlen(e->val) + 1 : 0);
    int i;
    n += (long)e->nexcl * (long)sizeof(char *);
    for (i = 0; i < e->nexcl; i++) n += (long)strlen(e->excl[i]) + 1;
    if (e->bnd) {
        n += (long)sizeof(Bound);
        if (e->bnd->lo.txt) n += (long)strlen(e->bnd->lo.txt) + 1;
        if (e->bnd->hi.txt) n += (long)strlen(e->bnd->hi.txt) + 1;
    }
    n += (long)e->npred * (long)sizeof(ConcolicPred);
    for (i = 0; i < e->npred; i++) {
        int k;
        n += (long)strlen(e->pred[i].method) + 1;
        n += (long)e->pred[i].nargs * (long)sizeof(char *);
        for (k = 0; k < e->pred[i].nargs; k++) n += (long)strlen(e->pred[i].args[k]) + 1;
    }
    n += (long)e->nleq * (long)sizeof(ConcolicLooseEq);
    for (i = 0; i < e->nleq; i++) n += (long)strlen(e->leq[i].tok) + 1;
    n += (long)e->nppin * (long)sizeof(ConcolicPrincipalPin);
    for (i = 0; i < e->nppin; i++)
        n += (long)strlen(e->ppin[i].tok) + 1 + (e->ppin[i].subject ? (long)strlen(e->ppin[i].subject) + 1 : 0);
    n += (long)e->nptok * (long)sizeof(char *);
    for (i = 0; i < e->nptok; i++) n += (long)strlen(e->ptok[i]) + 1;
    if (e->adec) n += (long)strlen(e->adec) + 1;
    if (e->tostr) n += (long)strlen(e->tostr) + 1;
    if (e->prop) n += (long)strlen(e->prop) + 1;
    if (e->prop_chose) n += (long)strlen(e->prop_chose) + 1;
    if (e->srange) n += (long)sizeof(SearchRange) + (long)e->srange->nex * (long)sizeof(double);
    n += (long)e->nsub * (long)sizeof(SubFacet);
    for (i = 0; i < e->nsub; i++)
        n += (long)strlen(e->sub[i].tok) + 1 + (e->sub[i].vid ? (long)strlen(e->sub[i].vid) + 1 : 0);
    n += (long)e->nrx * (long)sizeof(RxFacet);
    for (i = 0; i < e->nrx; i++) n += (long)e->rx[i].len + (e->rx[i].of ? (long)strlen(e->rx[i].of) + 1 : 0) +
             (e->rx[i].name ? (long)strlen(e->rx[i].name) + 1 : 0);
    return n;
}

/* The constraint is a mutable head over immutable, refcounted, structurally shared segments: the same
   primitive as cow.c's `CowSeg` and dom_cow.c's `DomSeg`. A frozen segment is never written again, so a fork
   hands the sibling the parent's whole knowledge by taking one reference on the chain (O(1)), and what each
   flow learns afterwards lives in its own head. A fork therefore costs what the arm has learned, not its whole
   history. A write to a key the chain already holds copies that entry up into the head (`cons_entry`), never
   writing through into a segment a sibling reads. */
/* `bytes` is the segment's cost, computed once at the freeze, so a census is not O(chain). The cold tier reads
   it, counting a shared segment once for the whole frontier, never once per flow. */
/* `serial` names the segment for the life of the process, never reused, so a table keyed by it (solver/cold.c's
   park document) cannot mistake a later segment for a freed one at the same address. */
/* `reach` counts the resident holders standing on the segment: the running flow's chain, each blob of a member
   that is not a written stub (concolic_pins_blob_rest), and each segment above it with a reach of its own. A
   segment no holder reaches has only written stubs above it, so its entries may move to the disk tier (`out`, the
   tier's key for `out_len` bytes in the cross-session form, `e` and `hash` NULL) until a restore reaches it. */
/* `depth` is the segment's height in its chain, 1 at the bottom. A segment at depth d spans the lowbit(d) segments
   from itself down (itself included), and `span` indexes the nearest copy of every key those segments hold, so a
   chain lookup probes one index per set bit of the depth rather than one per segment, and `span_below` is the
   segment under the span. The span is a cache over immutable segments, built at the first lookup that reaches it
   (cons_seg_span_build) and dropped when the segment's entries move to the disk tier; a span of one segment is the
   segment's own index and builds nothing. A slot names a segment and an entry index, which survive the members'
   moves to the disk tier and back, where an entry's address does not. */
typedef struct { struct ConsSeg *seg; int idx; } ConsSpanSlot;
/* `wit` lists, in entry order, the entries that carry a pin or an assumed decision (what a record's witness reads),
   and `wit_at` is the nearest segment from this one down whose list is not empty, so an enumeration of those
   (concolic_witness_set) steps over every segment that has none. Both are built where the segment is (cons_seg_wit)
   and survive the entries' moves to the disk tier, which keep the entry order. `wit_at` names an ancestor, which
   `base` keeps alive. `wit_set` (solver/witness_set.h) is the witnessed entries of the chain from here down as one
   persistent set, one reference, built at the first witness a flow standing here asks for (concolic_witness_set)
   and shed when the entries move to the disk tier: a cache over immutable entries, which a set built on it shares
   rather than copies. */
typedef struct ConsSeg { Cons *e; int n; int *hash; int hash_cap; struct ConsSeg *base; int refcount; long bytes;
                         uint64_t serial; int reach; uint64_t out; size_t out_len;
                         int depth; ConsSpanSlot *span; int span_cap; struct ConsSeg *span_below;
                         int *wit; int wit_n; struct ConsSeg *wit_at; WitSet *wit_set; } ConsSeg;
static uint64_t g_cons_seg_serial;
/* The frozen constraint chain's own census, the twin of cow.c's and dom_cow.c's, counted where a segment's
   lifetime begins and ends. */
static long g_cons_seg_live, g_cons_seg_entries_live, g_cons_seg_bytes_live;
/* …and the heads parked flows hold in their blobs (concolic_pins_park), counted with the segments' entries. */
static long g_cons_parked_entries_live, g_cons_parked_bytes_live;
/* …and of the segments, those whose entries are on the disk tier with the bytes they hold there, and the moves each
   way (concolic_pins_chain_spill, concolic_pins_blob_wake). `g_cons_seg_bytes_live` counts only resident bytes. */
static long g_cons_seg_out, g_cons_seg_out_bytes, g_cons_seg_spills, g_cons_seg_fills;
void concolic_chain_out_stats(long *segs, long *bytes, long *spills, long *fills) {
    *segs = g_cons_seg_out;
    *bytes = g_cons_seg_out_bytes;
    *spills = g_cons_seg_spills;
    *fills = g_cons_seg_fills;
}
/* A holder's reach over a chain: a segment whose count leaves or reaches zero passes the change to the one below. */
static void cons_seg_reach_add(ConsSeg *s) {
    for (; s; s = s->base)
        if (s->reach++ > 0) return;
}
static void cons_seg_reach_drop(ConsSeg *s) {
    for (; s; s = s->base) {
        DCHECK(s->reach > 0, "a path-constraint holder's reach was dropped from a segment it does not reach");
        if (--s->reach > 0) return;
    }
}
void concolic_chain_stats(long *segs, long *entries, long *bytes) {
    if (segs) *segs = g_cons_seg_live;
    if (entries) *entries = g_cons_seg_entries_live + g_cons_parked_entries_live;
    if (bytes) *bytes = g_cons_seg_bytes_live + g_cons_parked_bytes_live;
}

static Cons    *g_pins = NULL;  static int g_pins_n = 0, g_pins_cap = 0;   /* the running flow's head */
static int     *g_pins_hash = NULL; static int g_pins_hash_cap = 0;        /* …and its index (key -> idx+1) */
static ConsSeg *g_pins_base = NULL;                                        /* the frozen chain under it */
/* The head's witness list: ConsSeg's `wit` for the head, the indices of the head entries that carry a pin or an
   assumed decision, in entry order. Kept where an entry gains either (cons_head_wit_insert), so a record's
   witness reads what is witnessed and not the whole head. */
static int     *g_pins_wit = NULL;  static int g_pins_wit_n = 0, g_pins_wit_cap = 0;
/* Whether the running flow's path has contradicted an example: a one-way latch over the path, inherited at a fork
   and carried by the blob like `mint` (cold.c's empty blob clears it and the replay raises it again). It
   spares every example read (two per `+` over an unknown) a cons_find, which is charged as work, so it answers
   for this path only: an agent-wide latch would charge a
   flow for what another flow did, at whatever point the schedule interleaved the two. */
static int g_ex_contra_any;
/* Whether the running flow's path has pinned a value: the sibling latch, for the same cost and carried the same
   way. concolic_example asks concretize-on-pin of every value whose `src` names it. Set at the one line that
   writes a pin value; every entry this flow can read was written on its path, so a set entry under a clear latch
   cannot exist. */
static int g_pin_any;
/* …and the type facet latch (tyf_out_of). */
static int g_type_facet_any;
/* …and the proposal latch: this path has filed a `prop` (concolic_propose_step). */
static int g_prop_any;
/* The running flow's proposal still to compose (concolic_propose) and the base row's source it is for, both
   owned. Per flow, carried by the blob, so it is composed in the world that asked for it. `g_prop_read` is the
   identity of a source's own read a proposal is for (concolic_propose_present), whose exclusions the result is
   checked against; NULL for an address component's, whose read is base_read_ident's. */
static ConcolicCompose *g_prop_pending;
static char *g_prop_src;
static char *g_prop_read;
static ConcolicCompose *prop_pending_copy(const ConcolicCompose *c);

/* FNV-1a over a constraint key. */
static uint32_t cons_hash(const char *k) {
    uint32_t h = 2166136261u;
    while (*k) { h ^= (unsigned char)*k++; h *= 16777619u; }
    return h;
}
/* The one probe, over the head's index or a segment's (a segment's index is the head's, handed over unchanged
   at the freeze), with `kh` the key's cons_hash. Returns the entry index or -1. */
static int cons_index_find(const Cons *e, const int *hash, int cap, const char *key, uint32_t kh) {
    uint32_t m, h;
    if (!hash) return -1;
    m = (uint32_t)cap - 1; h = kh & m;
    while (hash[h]) {
        if (!strcmp(e[hash[h] - 1].key, key)) return hash[h] - 1;
        h = (h + 1) & m;
    }
    return -1;
}
static void cons_hash_put(int idx) {   /* insert head entry idx; caller guarantees room */
    uint32_t m = (uint32_t)g_pins_hash_cap - 1, h = cons_hash(g_pins[idx].key) & m;
    while (g_pins_hash[h]) h = (h + 1) & m;
    g_pins_hash[h] = idx + 1;
}
static void cons_hash_rebuild(void) {   /* size to >= 2*n (power of two), re-insert every head entry */
    int i, nc = 16;
    int *nh;
    /* Sized in a local and published after: the allocation can sell a flow (solver/reclaim.h), and a `cap`
       advertising the new size over the old table would be an out-of-bounds read for a pin lookup made during
       the sale. */
    while (nc < g_pins_n * 2) nc *= 2;
    nh = reclaim_realloc(g_pins_hash, (size_t)nc * sizeof(int));
    CHECK(nh, "concolic: OOM path-constraint index");
    g_pins_hash = nh; g_pins_hash_cap = nc;
    memset(g_pins_hash, 0, (size_t)g_pins_hash_cap * sizeof(int));
    for (i = 0; i < g_pins_n; i++) cons_hash_put(i);
}
/* Room for one more index in the head's witness list. Grown into a local and published after, as the index is:
   the allocation can sell a flow (solver/reclaim.h), and the list must stay whole for an enumeration the sale
   makes. Called before the write that witnesses an entry, so the insert after it allocates nothing. */
static void cons_head_wit_reserve(void) {
    int nc;
    int *nw;

    if (g_pins_wit_n < g_pins_wit_cap) return;
    nc = g_pins_wit_cap ? g_pins_wit_cap * 2 : 8;
    nw = reclaim_malloc((size_t)nc * sizeof *nw);
    CHECK(nw, "concolic: OOM listing the path-constraint head's witnessed entries");
    if (g_pins_wit_n) memcpy(nw, g_pins_wit, (size_t)g_pins_wit_n * sizeof *nw);
    free(g_pins_wit);
    g_pins_wit = nw; g_pins_wit_cap = nc;
}
/* Head entry `i` has just gained a pin or an assumed decision and carried neither before: listed in entry order.
   The insertion moves only the listed entries above `i`, which an enumeration of the list visits anyway. */
static void cons_head_wit_insert(int i) {
    int k = g_pins_wit_n;

    DCHECKF(i >= 0 && i < g_pins_n && cons_witnessed(&g_pins[i]) && g_pins_wit_n < g_pins_wit_cap,
            "head entry %d was listed as witnessed while it carries no pin, assumed decision or proposal, is outside the "
            "head (%d entries), or with no room reserved", i, g_pins_n);
    while (k > 0 && g_pins_wit[k - 1] > i) { g_pins_wit[k] = g_pins_wit[k - 1]; k--; }
    DCHECKF(k == 0 || g_pins_wit[k - 1] != i, "head entry %d was listed as witnessed twice — the caller lists an "
            "entry only on its first pin or assumed decision", i);
    g_pins_wit[k] = i;
    g_pins_wit_n++;
}
/* The head's witness list rebuilt from its entries, for a head that arrives whole (a cross-session restore). */
static void cons_head_wit_build(const Cons *e, int n, int **wit, int *wit_n, int *wit_cap) {
    int m = 0;

    for (int i = 0; i < n; i++) m += cons_witnessed(&e[i]);
    *wit = m ? reclaim_malloc((size_t)m * sizeof **wit) : NULL;
    CHECK(!m || *wit, "concolic: OOM listing a restored path-constraint head's witnessed entries");
    *wit_n = 0; *wit_cap = m;
    for (int i = 0; i < n; i++)
        if (cons_witnessed(&e[i])) (*wit)[(*wit_n)++] = i;
}
static int cons_seg_span_len(const ConsSeg *s) { return s->depth & -s->depth; }
/* The witness list of `s` and its `wit_at` (see the struct), over entries that are here, with `base` linked. */
static void cons_seg_wit(ConsSeg *s) {
    int n = 0;

    DCHECK(s->out == 0 && s->e != NULL, "a segment's witness list was built over entries that are not here");
    for (int i = 0; i < s->n; i++) n += cons_witnessed(&s->e[i]);
    s->wit = n ? reclaim_malloc((size_t)n * sizeof *s->wit) : NULL;
    CHECK(!n || s->wit, "concolic: OOM listing a path-constraint segment's witnessed entries");
    s->wit_n = 0;
    for (int i = 0; i < s->n; i++)
        if (cons_witnessed(&s->e[i])) s->wit[s->wit_n++] = i;
    s->wit_at = n ? s : s->base ? s->base->wit_at : NULL;
    s->wit_set = NULL;
    g_cons_seg_bytes_live += (long)n * (long)sizeof *s->wit;
}
static long cons_seg_span_bytes(const ConsSeg *s) { return (long)s->span_cap * (long)sizeof(ConsSpanSlot); }
/* The span index of `s` (see the struct), over segments the running flow's chain reaches, so their entries are
   here. Built into locals and published after: the allocation can sell a flow (solver/reclaim.h), and a lookup the
   sale makes may build this span first, in which case that one stands and this one is freed. */
static void cons_seg_span_build(ConsSeg *s) {
    int len = cons_seg_span_len(s), total = 0, cap = 16, k;
    ConsSeg *t = s;
    ConsSpanSlot *slot;
    uint32_t m;

    DCHECK(len > 1 && s->span == NULL, "a span index was built for a one-segment span or built twice");
    for (k = 0; k < len; k++, t = t->base) {
        DCHECK(t != NULL && t->out == 0 && t->reach > 0,
               "a span index reaches below its chain's bottom, or over a segment whose entries are not here");
        total += t->n;
    }
    DCHECK(t ? t->depth == s->depth - len : s->depth == len,
           "a constraint segment's depth is not one more than the depth of the segment under it");
    while (cap < total * 2) cap *= 2;
    slot = reclaim_calloc((size_t)cap, sizeof *slot);
    CHECK(slot != NULL, "concolic: OOM building a path-constraint span index");
    if (s->span) { free(slot); return; }
    m = (uint32_t)cap - 1;
    for (t = s, k = 0; k < len; k++, t = t->base)
        for (int i = 0; i < t->n; i++) {
            const char *key = t->e[i].key;
            uint32_t h = cons_hash(key) & m;

            while (slot[h].seg && strcmp(slot[h].seg->e[slot[h].idx].key, key)) h = (h + 1) & m;
            if (!slot[h].seg) slot[h] = (ConsSpanSlot){ t, i };   /* a nearer segment's copy stands */
        }
    s->span = slot; s->span_cap = cap; s->span_below = t;
    g_cons_seg_bytes_live += cons_seg_span_bytes(s);
}
static void cons_seg_span_drop(ConsSeg *s) {
    g_cons_seg_bytes_live -= cons_seg_span_bytes(s);
    free(s->span);
    s->span = NULL; s->span_cap = 0; s->span_below = NULL;
}
/* The whole constraint this flow can see, nearest-first: the head, then the frozen chain from the newest segment
   down, one span at a time. A head entry shadows the segment entry it was copied up from, so the fact this arm
   narrowed answers. */
static const Cons *cons_chain_find(const char *key, uint32_t kh) {
    ConsSeg *s = g_pins_base;
    while (s) {
        DCHECK(s->out == 0 && s->reach > 0, "the running flow's constraint chain holds a segment no holder reaches "
                                            "or whose entries are on the disk tier");
        if (cons_seg_span_len(s) == 1) {
            int i = cons_index_find(s->e, s->hash, s->hash_cap, key, kh);

            if (i >= 0) return &s->e[i];
            s = s->base;
            continue;
        }
        if (!s->span) cons_seg_span_build(s);
        {
            uint32_t m = (uint32_t)s->span_cap - 1, h = kh & m;

            for (; s->span[h].seg; h = (h + 1) & m) {
                const ConsSpanSlot *q = &s->span[h];

                DCHECK(q->seg->out == 0, "a span index names a segment whose entries are on the disk tier");
                if (!strcmp(q->seg->e[q->idx].key, key)) return &q->seg->e[q->idx];
            }
        }
        s = s->span_below;
    }
    return NULL;
}
/* The visible entry for `key`. An ask is the solver's bookkeeping, so it charges nothing: which asks a branch makes
   follows what the solver tracks, not what the page ran. It hashes one key, which concolic_ident_compose keeps short
   however long the path that spelled it, and probes the head and one index per span of the chain. A domain's search
   reads what the page grew, and is charged where it runs (THREAD_WORK_STRING_DOMAIN). */
static const Cons *cons_find_hashed(const char *key, uint32_t kh) {
    int i = cons_index_find(g_pins, g_pins_hash, g_pins_hash_cap, key, kh);
    if (i >= 0) return &g_pins[i];
    return cons_chain_find(key, kh);
}
static const Cons *cons_find(const char *key) { return cons_find_hashed(key, cons_hash(key)); }
/* The writable entry for `key`: the head's, copying the chain's fact up into the head the first time this flow
   narrows one it inherited. Every field copies up: a fact dropped here would vanish whenever a context switch
   fell between the gate that proved it and the request that carries the value. */
static Cons *cons_entry(const char *key) {
    const Cons *below;
    uint32_t kh;
    int i;

    kh = cons_hash(key);
    i = cons_index_find(g_pins, g_pins_hash, g_pins_hash_cap, key, kh);
    if (i >= 0) return &g_pins[i];
    below = cons_chain_find(key, kh);   /* the head misses, so this is the chain's entry or nothing */
    if (below && cons_witnessed(below)) cons_head_wit_reserve();
    if (g_pins_n >= g_pins_cap) {
        int nc = g_pins_cap ? g_pins_cap * 2 : 8;
        Cons *np = reclaim_realloc(g_pins, (size_t)nc * sizeof(Cons));
        CHECK(np, "concolic: OOM path constraint");
        g_pins = np; g_pins_cap = nc;   /* published after the ask — see cons_hash_rebuild */
    }
    g_pins[g_pins_n].key = reclaim_strdup(key); CHECK(g_pins[g_pins_n].key, "concolic: OOM constraint key");
    g_pins[g_pins_n].val = (below && below->val) ? reclaim_strdup(below->val) : NULL;
    CHECK(!(below && below->val) || g_pins[g_pins_n].val, "concolic: OOM copying an inherited pin value");
    /* The kind with the bytes, under the same condition: a copy-up without it would hand the sibling a spelling
       pin_mint reads back as CONCOLIC_LIT_NONE, which it refuses. */
    g_pins[g_pins_n].valkind = (below && below->val) ? below->valkind : (signed char)CONCOLIC_LIT_NONE;
    g_pins[g_pins_n].val_assumed = (below && below->val) ? below->val_assumed : 0;
    /* The exclusions, the facts below, and every later field copy up for the reason stated above. */
    g_pins[g_pins_n].excl = NULL;
    g_pins[g_pins_n].nexcl = 0;
    if (below && below->nexcl) {
        int k;
        g_pins[g_pins_n].excl = reclaim_malloc((size_t)below->nexcl * sizeof(char *));
        CHECK(g_pins[g_pins_n].excl, "concolic: OOM copying an inherited exclusion set");
        for (k = 0; k < below->nexcl; k++) {
            g_pins[g_pins_n].excl[k] = reclaim_strdup(below->excl[k]);
            CHECK(g_pins[g_pins_n].excl[k], "concolic: OOM copying an inherited excluded value");
        }
        g_pins[g_pins_n].nexcl = below->nexcl;
    }
    g_pins[g_pins_n].bnd = NULL;
    if (below && below->bnd) {
        Bound *nb = reclaim_malloc(sizeof *nb);
        CHECK(nb, "concolic: OOM copying an inherited bound");
        bound_side_copy(&nb->lo, &below->bnd->lo);
        bound_side_copy(&nb->hi, &below->bnd->hi);
        g_pins[g_pins_n].bnd = nb;
    }
    g_pins[g_pins_n].pred = NULL;
    g_pins[g_pins_n].npred = 0;
    if (below && below->npred) {
        int k;
        g_pins[g_pins_n].pred = reclaim_malloc((size_t)below->npred * sizeof(ConcolicPred));
        CHECK(g_pins[g_pins_n].pred, "concolic: OOM copying an inherited call-predicate set");
        for (k = 0; k < below->npred; k++)
            concolic_pred_copy(&g_pins[g_pins_n].pred[k], &below->pred[k]);
        g_pins[g_pins_n].npred = below->npred;
    }
    g_pins[g_pins_n].leq = NULL;
    g_pins[g_pins_n].nleq = 0;
    if (below && below->nleq) {
        int k;
        g_pins[g_pins_n].leq = reclaim_malloc((size_t)below->nleq * sizeof(ConcolicLooseEq));
        CHECK(g_pins[g_pins_n].leq, "concolic: OOM copying an inherited loose-equality set");
        for (k = 0; k < below->nleq; k++)
            concolic_looseeq_copy(&g_pins[g_pins_n].leq[k], &below->leq[k]);
        g_pins[g_pins_n].nleq = below->nleq;
    }
    g_pins[g_pins_n].ppin = NULL;
    g_pins[g_pins_n].nppin = 0;
    if (below && below->nppin) {
        int k;
        g_pins[g_pins_n].ppin = reclaim_malloc((size_t)below->nppin * sizeof(ConcolicPrincipalPin));
        CHECK(g_pins[g_pins_n].ppin, "concolic: OOM copying an inherited principal pin set");
        for (k = 0; k < below->nppin; k++)
            concolic_principal_pin_copy(&g_pins[g_pins_n].ppin[k], &below->ppin[k]);
        g_pins[g_pins_n].nppin = below->nppin;
    }
    g_pins[g_pins_n].ptok = NULL;
    g_pins[g_pins_n].nptok = 0;
    if (below && below->nptok) {
        int k;
        g_pins[g_pins_n].ptok = reclaim_malloc((size_t)below->nptok * sizeof(char *));
        CHECK(g_pins[g_pins_n].ptok, "concolic: OOM copying an inherited principal operand set");
        for (k = 0; k < below->nptok; k++) {
            g_pins[g_pins_n].ptok[k] = reclaim_strdup(below->ptok[k]);
            CHECK(g_pins[g_pins_n].ptok[k], "concolic: OOM copying an inherited principal operand");
        }
        g_pins[g_pins_n].nptok = below->nptok;
    }
    g_pins[g_pins_n].truth = below ? below->truth : -1;
    g_pins[g_pins_n].truth_seen = below ? below->truth_seen : 0;
    g_pins[g_pins_n].ex_contra = below ? below->ex_contra : 0;
    g_pins[g_pins_n].adec = (below && below->adec) ? reclaim_strdup(below->adec) : NULL;
    CHECK(!(below && below->adec) || g_pins[g_pins_n].adec, "concolic: OOM copying an inherited assumed decision");
    g_pins[g_pins_n].adec_what = below ? below->adec_what : (signed char)CONCOLIC_DECISION_NONE;
    g_pins[g_pins_n].adec_arm = below ? below->adec_arm : 0;
    g_pins[g_pins_n].adec_neg = below ? below->adec_neg : 0;
    g_pins[g_pins_n].adec_over = below ? below->adec_over : 0;
    g_pins[g_pins_n].adec_open = below ? below->adec_open : 0;
    g_pins[g_pins_n].needed = below ? below->needed : 0;
    g_pins[g_pins_n].tostr = (below && below->tostr) ? reclaim_strdup(below->tostr) : NULL;
    CHECK(!(below && below->tostr) || g_pins[g_pins_n].tostr,
          "concolic: OOM copying an inherited ToString determination");
    g_pins[g_pins_n].prop = (below && below->prop) ? reclaim_strdup(below->prop) : NULL;
    CHECK(!(below && below->prop) || g_pins[g_pins_n].prop, "concolic: OOM copying an inherited proposal");
    g_pins[g_pins_n].prop_chose = (below && below->prop_chose) ? reclaim_strdup(below->prop_chose) : NULL;
    CHECK(!(below && below->prop_chose) || g_pins[g_pins_n].prop_chose,
          "concolic: OOM copying an inherited chosen proposal");
    g_pins[g_pins_n].types_out = below ? below->types_out : 0;
    g_pins[g_pins_n].lang_in = below ? below->lang_in : 0;
    g_pins[g_pins_n].lang_out = below ? below->lang_out : 0;
    g_pins[g_pins_n].srange = NULL;
    if (below && below->srange) {
        SearchRange *r = reclaim_malloc(sizeof *r);

        CHECK(r, "concolic: OOM copying an inherited search range");
        *r = *below->srange;
        r->ex = NULL;
        if (r->nex) {
            r->ex = reclaim_malloc((size_t)r->nex * sizeof *r->ex);
            CHECK(r->ex, "concolic: OOM copying an inherited search range's exclusions");
            memcpy(r->ex, below->srange->ex, (size_t)r->nex * sizeof *r->ex);
        }
        g_pins[g_pins_n].srange = r;
    }
    g_pins[g_pins_n].sub = NULL;
    g_pins[g_pins_n].nsub = 0;
    if (below && below->nsub) {
        int k;

        g_pins[g_pins_n].sub = reclaim_malloc((size_t)below->nsub * sizeof(SubFacet));
        CHECK(g_pins[g_pins_n].sub, "concolic: OOM copying an inherited substring facet set");
        for (k = 0; k < below->nsub; k++) {
            g_pins[g_pins_n].sub[k] = below->sub[k];
            g_pins[g_pins_n].sub[k].tok = reclaim_strdup(below->sub[k].tok);
            g_pins[g_pins_n].sub[k].vid = below->sub[k].vid ? reclaim_strdup(below->sub[k].vid) : NULL;
            CHECK(g_pins[g_pins_n].sub[k].tok && (!below->sub[k].vid || g_pins[g_pins_n].sub[k].vid),
                  "concolic: OOM copying an inherited substring facet");
        }
        g_pins[g_pins_n].nsub = below->nsub;
    }
    g_pins[g_pins_n].rx = NULL;
    g_pins[g_pins_n].nrx = 0;
    if (below && below->nrx) {
        g_pins[g_pins_n].rx = reclaim_malloc((size_t)below->nrx * sizeof(RxFacet));
        CHECK(g_pins[g_pins_n].rx, "concolic: OOM copying an inherited program facet set");
        for (int k = 0; k < below->nrx; k++) {
            g_pins[g_pins_n].rx[k] = below->rx[k];
            g_pins[g_pins_n].rx[k].prog = reclaim_malloc(below->rx[k].len);
            CHECK(g_pins[g_pins_n].rx[k].prog, "concolic: OOM copying an inherited program facet");
            memcpy(g_pins[g_pins_n].rx[k].prog, below->rx[k].prog, below->rx[k].len);
            if (below->rx[k].name) {
                g_pins[g_pins_n].rx[k].name = reclaim_strdup(below->rx[k].name);
                CHECK(g_pins[g_pins_n].rx[k].name, "concolic: OOM copying an inherited program facet's match");
            }
            if (!below->rx[k].of) continue;
            g_pins[g_pins_n].rx[k].of = reclaim_strdup(below->rx[k].of);
            CHECK(g_pins[g_pins_n].rx[k].of, "concolic: OOM copying an inherited program facet's subject");
        }
        g_pins[g_pins_n].nrx = below->nrx;
    }
    g_pins_n++;
    if (cons_witnessed(&g_pins[g_pins_n - 1])) cons_head_wit_insert(g_pins_n - 1);
    if (!g_pins_hash || g_pins_hash_cap < g_pins_n * 2) cons_hash_rebuild();
    else cons_hash_put(g_pins_n - 1);
    DCHECK(cons_index_find(g_pins, g_pins_hash, g_pins_hash_cap, key, kh) == g_pins_n - 1,
           "a constraint entry is not findable through the index that was just given it — a later read of the "
           "same fact would fork a branch this flow has already decided");
    return &g_pins[g_pins_n - 1];
}
/* Member `i` of a root, and whether a member is a declared principal: defined with the registry below,
   declared here because the pin is their first reader. */
static int root_member(const char *root, int i, const char **p, size_t *n);
static int src_principal(const char *p, size_t n);

/* The principal pin's ownership contract (concolic.h): one copy and one release, shared by the constraint
   head's copy-up and solve.c's search record. */
void concolic_principal_pin_copy(ConcolicPrincipalPin *dst, const ConcolicPrincipalPin *src) {
    DCHECK(src->tok != NULL && src->kind != (signed char)CONCOLIC_LIT_NONE,
           "a principal pin with no operand was copied — the store writes one only where the operand is spelled");
    dst->tok = reclaim_strdup(src->tok);
    CHECK(dst->tok, "concolic: OOM copying the origin a flow pinned a principal to");
    dst->subject = src->subject ? reclaim_strdup(src->subject) : NULL;
    CHECK(!src->subject || dst->subject, "concolic: OOM copying the identity a principal pin compared");
    dst->kind = src->kind;
    dst->loose = src->loose;
}

void concolic_principal_pin_release(ConcolicPrincipalPin *p) {
    free(p->tok);
    free(p->subject);
    p->tok = NULL; p->subject = NULL;
}

/* One pin on one principal member's entry, appended unless the flow already made exactly this demand. */
static void principal_pin_add(const char *member, const char *subject, ConcolicLit kind, const char *tok,
                              int loose) {
    Cons *c = cons_entry(member);
    ConcolicPrincipalPin *a;
    int i;

    for (i = 0; i < c->nppin; i++) {
        const ConcolicPrincipalPin *q = &c->ppin[i];
        if (q->kind == (signed char)kind && q->loose == loose && !strcmp(q->tok, tok) &&
            (q->subject ? subject && !strcmp(q->subject, subject) : !subject))
            return;
    }
    a = reclaim_realloc(c->ppin, (size_t)(c->nppin + 1) * sizeof *a);
    CHECK(a, "concolic: OOM recording a pin on an attacker's principal");
    c->ppin = a;
    a[c->nppin].tok = reclaim_strdup(tok);
    a[c->nppin].subject = subject ? reclaim_strdup(subject) : NULL;
    CHECK(a[c->nppin].tok && (!subject || a[c->nppin].subject),
          "concolic: OOM recording a pin on an attacker's principal");
    a[c->nppin].kind = (signed char)kind;
    a[c->nppin].loose = (signed char)loose;
    c->nppin++;
}

/* The pin, and the principal mark beside it (see concolic.h). They are written together because nothing
   downstream can recover the mark: by the time a value reaches a sink the pinned identity is gone and only the
   root survives the derivations. The root is marked even when it equals the identity (`event.origin === X`,
   the spelling bundles write); the second write is then a no-op through `cons_entry`. */
int concolic_pin_store(const char *src, const char *root, ConcolicLit kind, const char *val,
                       JSConcolicEqOp algo) {
    Cons *c;
    int wrote = 0;
    /* The two writes are one act and two decisions, separated by the algorithm (concolic.h reads §7.2.13
       IsLooselyEqual ( x, y ) step by step). A holding `===` determines the operand (§7.2.14 IsStrictlyEqual
       ( x, y ) step 1: "If SameType(x, y) is false, return false"); a holding `==` leaves a set, so pinning it
       would pick a witness that concretize-on-pin then decides every later branch from.
       The demand survives both, so this is not an early return. `e.origin == TRUSTED` is still a demand on the
       principal, unforgeable cross-origin because two Strings go straight to §7.2.14 by §7.2.13's step 1;
       refusing the pin would hand every loose origin check to a delivery from an attacker origin. */
    DCHECK(algo == JS_CONCOLIC_EQ_LOOSE || algo == JS_CONCOLIC_EQ_STRICT ||
           algo == JS_CONCOLIC_EQ_SAME_VALUE_ZERO,
           "an arm recorded an equality observation naming an algorithm quickjs.h does not declare — §7.2.13 "
           "and §7.2.14 differ on exactly whether the holding arm determined a value, so an unnamed one has "
           "no answer to the only question this function asks of it");
    /* The kind is asserted at the mint, where the store can still refuse: a reader meeting a spelling with no
       kind could only guess "string" and compute nine characters for `x === undefined`. The kind travels from
       operand_kind through pred_new and concolic_cmp so this line has a fact to check. */
    DCHECK(kind != CONCOLIC_LIT_NONE,
           "an arm pinned a source to an operand this engine cannot spell — literal_tok answers NULL for an "
           "Object and a Symbol and the hook mints no token for one, so a pin arriving here with no kind is a "
           "token composed somewhere that does not go through that classification");
    /* Kinds the store may not hold leave no entry at all: the store accepts exactly what pin_mint can hand back,
       which makes that function's DFAILF unreachable. The guard is code, not behind the DCHECK, so a release
       build refuses too. BIGINT is concolic.h's named residual; NONE is the dev abort above.
       This refusal precedes the root mark as well: the store cannot express the operand at all, so a mark alone
       would record a demand for a principal nothing could later name. The loose case below differs: the token
       is expressible and the demand observed; only the determination is missing. */
    if (kind == CONCOLIC_LIT_BIGINT || kind == CONCOLIC_LIT_NONE) return 0;
    /* The determination, which only §7.2.14 makes. §7.2.13's holding arm leaves the operand in a set
       (`x == undefined` admits null by step 2, `x == 0` admits a numeric-looking String by step 6 and a Boolean
       by step 9, and an Object reaches the page's own ToPrimitive by step 12), so writing one member here
       would be choosing a witness. @H never invents a value.
       The narrowing is not lost: a pin is keyed by `src`, what a later read concretizes through, while the loose
       fact is a domain keyed by the operand's identity (concolic_cmp_subject), which decide.c files through
       `concolic_looseeq` on the same arm. An unpinned source forks again at its next gate, which is sound. */
    /* A concolic carries a provenance and a root together (concolic_alloc asserts it), and the root says whose
       bytes were demanded, which the unforgeable-origin rule decides by. Asked above the split, because both
       algorithms make the demand. */
    DCHECK(root != NULL, "an equality pinned an attacker value that carries no delivery ROOT — the root is "
                         "what says WHOSE bytes were demanded, and §Attacker-sources' unforgeable-origin rule "
                         "is decided by exactly that");
    /* §7.2.10 SameValueZero ( x, y ) has §7.2.14's step 1 and differs only over NaN, so it determines too. */
    if ((algo == JS_CONCOLIC_EQ_STRICT || algo == JS_CONCOLIC_EQ_SAME_VALUE_ZERO) && src) {   /* NULL: the demand alone */
        int listed;

        c = cons_entry(src);
        listed = cons_witnessed(c);
        if (!listed) cons_head_wit_reserve();
        free(c->val); c->val = reclaim_strdup(val); CHECK(c->val, "concolic: OOM pin value");
        if (!listed) cons_head_wit_insert((int)(c - g_pins));
        c->valkind = (signed char)kind;
        c->val_assumed = 0;   /* concolic_pin_note_assumed raises it for an arm no example confirmed */
        g_pin_any = 1;   /* the one write of a pin value, so the one place the latch can be raised */
        wrote = 1;
        /* `c` is dead from here: cons_entry may grow the head by realloc, so nothing below reaches through it. */
    }
    /* Filed on every principal member, because a root may name a set. concolic_principal_pins looks each
       declared principal up by its own name, so a pin under a joint key would leave `message.origin` unpinned
       for a flow that pinned a value derived from it, and the finding would offer a delivery from an
       attacker-owned origin that cannot fire. A member that is no principal carries nothing: the attacker
       writes it, and its pin is the ordinary solved case. `cons_entry` may grow the head, so nothing holds
       its result across calls. */
    if (root) {
        const char *mp;
        size_t mn;
        int mi;

        for (mi = 0; root_member(root, mi, &mp, &mn); mi++) {
            char *one;

            if (!src_principal(mp, mn)) continue;
            one = reclaim_malloc(mn + 1);
            CHECK(one, "concolic: OOM naming a member of a pinned value's delivery ROOT — a member that "
                       "could not be spelled is a principal demand this flow made and nothing can answer for");
            memcpy(one, mp, mn);
            one[mn] = '\0';
            principal_pin_add(one, src, kind, val, algo == JS_CONCOLIC_EQ_LOOSE);
            free(one);
        }
    }
    return wrote;
}
/* Whether `s` is one identity concolic_ident_compose wrote: fields `<byte length>:<bytes>` that end exactly at
   the string's end. A display shape or a brace-stripped spelling of one is not, so a domain filed under either
   fails here. */
static int ident_wellformed(const char *s)
{
    size_t at = 0, n = strlen(s);
    int fields = 0;

    while (at < n) {
        size_t len = 0, d = at;

        while (d < n && s[d] >= '0' && s[d] <= '9' && d - at < 20) len = len * 10 + (size_t)(s[d++] - '0');
        if (d == at || d >= n || s[d] != ':' || len > n - d - 1) return 0;
        at = d + 1 + len;
        fields++;
    }
    return fields > 0;
}

/* The constraint key a domain row of class `tag` lives under for the value whose identity is `ident`. Each class
   has its own tag because `!= "admin"`, `> 5`, `startsWith("/api")` and `== 0` are four claims about one value,
   and the map also holds raw `src` keys and branch identities, which the tagged encoding keeps apart. Asserted
   to be an identity at the store, so every filer and reader keys by the value and none by a spelling of it.
   Caller frees. */
static char *domain_key(const char *tag, const char *ident, const char *file, int line)
{
    const char *f[1] = { ident };
    char *key;

    DCHECKF(ident != NULL && ident_wellformed(ident),
            "%s:%d: a domain row was keyed by `%s`, which is not a value identity — a domain is a fact about one "
            "value and is filed and read under that value's composed identity (concolic_ident_c), never under "
            "a display shape or a spelling derived from one", file, line, ident ? ident : "(null)");
    key = concolic_ident_compose(tag, f, 1);
    CHECK(key, "concolic: OOM composing a domain row's key");
    return key;
}
#define DOMAIN_KEY(tag, ident) domain_key((tag), (ident), __FILE__, __LINE__)

/* The injection identity of `v`, malloc'd, or NULL where it has none. */
static char *src_copy(JSValueConst v)
{
    const Concolic *c = JS_GetConcolicRecord(v);
    char *r = c && CSRC(c) ? reclaim_strdup(CSRC(c)) : NULL;

    CHECK(r || !c || !CSRC(c), "concolic: OOM copying a value's injection identity");
    return r;
}

/* The identity a domain row about `v` is filed under, malloc'd, or NULL where this engine cannot spell `v`. */
static char *domain_subject(JSValueConst v)
{
    const char *id = concolic_ident_c(v);
    char *r;

    if (!id) return NULL;
    r = reclaim_strdup(id);
    CHECK(r, "concolic: OOM naming the value a domain row is a fact about");
    return r;
}

/* The negative half of the equality observation (see concolic.h). The token is the concrete side of a predicate
   the page wrote, so nothing is chosen: this records that the flow took the arm where the value is not it. */
void concolic_exclude(const char *ident, const char *tok) {
    Cons *c;
    char **a;
    char *key;
    int i;

    DCHECK(tok != NULL,
           "an equality's false arm named no TOKEN to exclude — the token is the concrete side the page's own "
           "predicate wrote, and without it there is no fact, only the knowledge that some fact existed");
    key = DOMAIN_KEY("excl", ident);
    c = cons_entry(key);
    free(key);
    for (i = 0; i < c->nexcl; i++) if (!strcmp(c->excl[i], tok)) return;   /* the same gate, tested again */
    a = realloc(c->excl, (size_t)(c->nexcl + 1) * sizeof(char *));
    CHECK(a, "concolic: OOM recording a value this flow proved its input is not");
    c->excl = a;
    c->excl[c->nexcl] = reclaim_strdup(tok);
    CHECK(c->excl[c->nexcl], "concolic: OOM copying a value this flow proved its input is not");
    c->nexcl++;
}

const char *const *concolic_excluded(const char *ident, int *n) {
    const Cons *c = NULL;

    DCHECK(n != NULL, "the exclusion set was asked for with nowhere to put its SIZE — a borrowed array with no "
                      "count is an array the caller has to guess the end of");
    if (ident) {
        char *key = DOMAIN_KEY("excl", ident);
        c = cons_find(key);
        free(key);
    }
    if (!c || !c->nexcl) { *n = 0; return NULL; }
    *n = c->nexcl;
    return (const char *const *)c->excl;
}

/* The holding arm of a loose equality (see concolic.h). Nothing is chosen: the operand is the concrete side the
   page wrote and the arm is the one this run took, so this records that the page's `==` held of this value. No
   value is determined. */
void concolic_looseeq(const char *ident, ConcolicLit kind, const char *tok) {
    Cons *c;
    ConcolicLooseEq *a;
    char *key;
    int i;

    DCHECK(tok != NULL,
           "a loose equality's holding arm named no OPERAND — the operand is the concrete side the page's own "
           "predicate wrote, and without it there is no fact, only the knowledge that some fact existed");
    /* The operand and its kind are one argument, asserted where they meet as concolic_pin does: `x == undefined`
       and `x == "undefined"` spell alike but their holding sets under §7.2.13 IsLooselyEqual ( x, y ) share
       nothing (the first admits undefined by step 1 and null by step 2, the second neither). Unlike
       concolic_pin this accepts a BigInt: that refusal exists because a pin must be minted back into a value,
       and a row is only printed. */
    DCHECK(kind != CONCOLIC_LIT_NONE,
           "a loose equality's holding arm was recorded for an operand this engine cannot spell — literal_tok "
           "answers NULL for an Object and a Symbol and the hook mints no token for one, so a row arriving "
           "here with no kind is a token composed somewhere that does not go through that classification");
    key = DOMAIN_KEY("looseeq", ident);
    c = cons_entry(key);
    free(key);
    for (i = 0; i < c->nleq; i++)
        if (concolic_looseeq_same(&c->leq[i], kind, tok)) return;   /* the same gate, tested again */
    a = realloc(c->leq, (size_t)(c->nleq + 1) * sizeof(ConcolicLooseEq));
    CHECK(a, "concolic: OOM recording a loose equality this flow's own run proved of its input");
    c->leq = a;
    {   /* The one deep copy, through concolic_looseeq_copy like every other holder; the row is assembled on
           the stack so the copy has one shape to take. */
        ConcolicLooseEq in;
        in.tok = (char *)tok;
        in.kind = (signed char)kind;
        concolic_looseeq_copy(&c->leq[c->nleq], &in);
    }
    c->nleq++;
}

const ConcolicLooseEq *concolic_looseeq_read(const char *ident, int *n) {
    const Cons *c = NULL;

    DCHECK(n != NULL, "the loose-equality set was asked for with nowhere to put its SIZE — a borrowed array "
                      "with no count is an array the caller has to guess the end of");
    if (ident) {
        char *key = DOMAIN_KEY("looseeq", ident);
        c = cons_find(key);
        free(key);
    }
    if (!c || !c->nleq) { *n = 0; return NULL; }
    *n = c->nleq;
    return c->leq;
}

/* One side narrowed. Within one flow the observations conjoin (`x > 5 && x < 100`), and each side keeps the
   tighter of what it held and what arrived. At the same number an exclusive bound beats an inclusive one,
   because `x > 5` says strictly more than `x >= 5`. */
static void bound_side_narrow(BoundSide *s, int is_lower, double num, int inclusive, const char *txt) {
    if (s->present) {
        int tighter = is_lower ? (num > s->num) : (num < s->num);
        if (!tighter) {
            if (num != s->num) return;                     /* the looser fact adds nothing */
            if (inclusive || !s->inclusive) return;        /* same number: only exclusive-over-inclusive wins */
        }
        bound_side_free(s);
    }
    s->num = num;
    s->inclusive = (signed char)(inclusive ? 1 : 0);
    s->txt = reclaim_strdup(txt);
    CHECK(s->txt, "concolic: OOM copying the spelling of a bound a flow observed");
    s->present = 1;
}

void concolic_bound(const char *ident, RelOp rel, double num, const char *txt) {
    Cons *c;
    char *key;

    DCHECK(rel != REL_NONE,
           "an ordering gate was recorded with no RELATION — `x < 5` and `x > 5` are the two answers this "
           "field distinguishes, so a bound with neither is a number filed under a claim nobody made");
    DCHECK(txt && *txt,
           "an ordering gate was recorded with no SPELLING for its bound — the text is the page's own literal "
           "and the only thing a report may print, because re-spelling the double here would state a number "
           "the source file does not contain");
    key = DOMAIN_KEY("bound", ident);
    c = cons_entry(key);
    free(key);
    if (!c->bnd) {
        c->bnd = reclaim_calloc(1, sizeof *c->bnd);
        CHECK(c->bnd, "concolic: OOM recording the interval a flow narrowed its input to");
    }
    if (rel == REL_GT || rel == REL_GE)
        bound_side_narrow(&c->bnd->lo, 1, num, rel == REL_GE, txt);
    else
        bound_side_narrow(&c->bnd->hi, 0, num, rel == REL_LE, txt);
}

int concolic_bound_read(const char *ident, ConcolicBound *out) {
    const Cons *c = NULL;

    DCHECK(out != NULL, "the interval was asked for with nowhere to put it — a bound returned only as a "
                        "yes/no is a constraint the caller cannot state");
    out->has_lo = out->has_hi = 0;
    out->lo_incl = out->hi_incl = 0;
    out->lo = out->hi = 0;
    out->lo_txt = out->hi_txt = NULL;
    if (ident) {
        char *key = DOMAIN_KEY("bound", ident);
        c = cons_find(key);
        free(key);
    }
    if (!c || !c->bnd) return 0;
    if (c->bnd->lo.present) {
        out->has_lo = 1; out->lo = c->bnd->lo.num;
        out->lo_incl = c->bnd->lo.inclusive; out->lo_txt = c->bnd->lo.txt;
    }
    if (c->bnd->hi.present) {
        out->has_hi = 1; out->hi = c->bnd->hi.num;
        out->hi_incl = c->bnd->hi.inclusive; out->hi_txt = c->bnd->hi.txt;
    }
    DCHECK(out->has_lo || out->has_hi,
           "a value carries a bound record with neither side present — concolic_bound allocates the record "
           "only as it writes a side, so an empty one is a narrowing that was allocated and then not made");
    return 1;
}

int concolic_pred_same(const ConcolicPred *p, const char *method, int test, const char *const *args, int nargs,
                       int holds) {
    int i;
    if (p->holds != (signed char)(holds ? 1 : 0) || p->test != test || p->nargs != nargs ||
        strcmp(p->method, method))
        return 0;
    for (i = 0; i < nargs; i++) if (strcmp(p->args[i], args[i])) return 0;
    return 1;
}

void concolic_strpred_file(const char *ident, const char *method, int test, const char *const *args, int nargs,
                           int holds) {
    Cons *c;
    ConcolicPred *a;
    char *key;
    int i;

    DCHECK(method && *method,
           "a call predicate was recorded with no METHOD — the name is the whole of what the page's own test "
           "WAS, and a domain that cannot say which predicate held is a claim nobody made");
    DCHECK(nargs == 0 || args != NULL,
           "a call predicate was recorded with an argument COUNT and no arguments — the two are written by "
           "one line at the mint, so a count without a list is an argument this run cannot spell arriving "
           "as one it can");
    DCHECK(holds == 0 || holds == 1,
           "a call predicate was recorded for an arm that is neither taken nor not-taken — the arm IS the "
           "fact here (a page's own test answered true, or it answered false), so a third value is a "
           "decision seam that answered something else");
    key = DOMAIN_KEY("strpred", ident);
    c = cons_entry(key);
    free(key);
    for (i = 0; i < c->npred; i++)
        if (concolic_pred_same(&c->pred[i], method, test, args, nargs, holds)) return;  /* the same gate, again */
    a = realloc(c->pred, (size_t)(c->npred + 1) * sizeof(ConcolicPred));
    CHECK(a, "concolic: OOM recording a predicate this flow's own run proved of its input");
    c->pred = a;
    {   /* The one deep copy, through concolic_pred_copy like every other holder; the borrowed row is
           assembled on the stack so the copy has one shape to take. */
        ConcolicPred in;
        in.method = (char *)method;
        in.args = (char **)args;
        in.nargs = nargs;
        in.holds = (signed char)(holds ? 1 : 0);
        in.test = (signed char)test;
        concolic_pred_copy(&c->pred[c->npred], &in);
    }
    c->npred++;
}

const ConcolicPred *concolic_strpred_read(const char *ident, int *n) {
    const Cons *c = NULL;

    DCHECK(n != NULL, "the call-predicate set was asked for with nowhere to put its SIZE — a borrowed array "
                      "with no count is an array the caller has to guess the end of");
    if (ident) {
        char *key = DOMAIN_KEY("strpred", ident);
        c = cons_find(key);
        free(key);
    }
    if (!c || !c->npred) { *n = 0; return NULL; }
    *n = c->npred;
    return c->pred;
}

/* The substring facets this flow filed on the receiver whose identity is `recv` (concolic_search_facet),
   borrowed; `*n` 0 with NULL where none. */
static const SubFacet *sub_read(const char *recv, int *n)
{
    char *key = DOMAIN_KEY("substr", recv);
    const Cons *c;

    c = cons_find(key);
    free(key);
    *n = c ? c->nsub : 0;
    return *n ? c->sub : NULL;
}

/* File one facet on `recv`, replacing the earlier one about the same token, occurrence and start: a range only
   narrows on one path, so the newer facet implies the older. */
static void sub_file(const char *recv, const char *tok, int holds, int last, double start, double lo, double hi)
{
    char *key = DOMAIN_KEY("substr", recv);
    Cons *c;
    SubFacet *a;
    int i;

    c = cons_entry(key);
    free(key);
    for (i = 0; i < c->nsub; i++)
        if (!strcmp(c->sub[i].tok, tok) && c->sub[i].last == last && c->sub[i].start == start) break;
    if (i == c->nsub) {
        a = realloc(c->sub, (size_t)(c->nsub + 1) * sizeof *a);
        CHECK(a, "concolic: OOM recording a substring facet");
        c->sub = a;
        c->sub[i].tok = reclaim_strdup(tok);
        c->sub[i].vid = NULL;
        CHECK(c->sub[i].tok, "concolic: OOM recording a substring facet's token");
        c->nsub++;
    } else {
        DCHECK(c->sub[i].holds == holds,
               "a search's range moved from proving its token occurs to proving it does not on one path — the "
               "range only narrows, and an empty one files nothing");
    }
    c->sub[i].holds = (signed char)holds;
    c->sub[i].last = (signed char)last;
    c->sub[i].lo = lo;
    c->sub[i].hi = hi;
    c->sub[i].start = start;
}


void concolic_constrain_branch(const char *key, int truth, int seen) {
    Cons *e = cons_entry(key);
    const signed char t = (signed char)(truth ? 1 : 0);

    DCHECK(seen == 0 || seen == 1, "a decided truth was filed as neither seen nor unseen");
    if (e->truth != t) e->truth_seen = 0;
    e->truth = t;
    if (seen) e->truth_seen = 1;
}
int concolic_branch_decided(const char *key) {
    const Cons *c = cons_find(key);
    return c ? c->truth : -1;
}
int concolic_branch_seen(const char *key) {
    const Cons *c = cons_find(key);
    return c && c->truth >= 0 && c->truth_seen;
}

/* Drop a chain reference: refcount--, free the segment's entries at zero, continue into its base. A loop, not
   recursion: the chain's depth is the fork depth, which an unknown-length walk makes as deep as the walk is
   long, and C stack cannot be parked. The twin of cow_seg_unref / dom_seg_unref. */
static void cons_seg_unref(ConsSeg *s) {
    while (s && --s->refcount <= 0) {
        ConsSeg *base = s->base;
        int i;
        DCHECK(s->reach == 0, "a path-constraint segment was freed while a holder still reaches it");
        g_cons_seg_live--; g_cons_seg_entries_live -= s->n;
        if (s->out) {
            g_cons_seg_out--; g_cons_seg_out_bytes -= (long)s->out_len;
            g_cons_seg_bytes_live -= (long)sizeof *s;
            engine_spill_drop(s->out, s->out_len);
        } else {
            g_cons_seg_bytes_live -= s->bytes;
            for (i = 0; i < s->n; i++) cons_entry_free(&s->e[i]);
        }
        if (s->span) cons_seg_span_drop(s);
        wit_set_unref(s->wit_set);
        g_cons_seg_bytes_live -= (long)s->wit_n * (long)sizeof *s->wit;
        free(s->wit);
        free(s->e); free(s->hash); free(s);
        s = base;
    }
}

/* Whether the running flow's own candidate bytes have entered the program yet (concolic.h says what this is a
   precondition of). Set only by concolic_deliver. Per flow like the pins, and carried at four points in this
   file: concolic_pins_suspend copies it into the blob (so a fork's sibling starts from the parent's value at
   the branch), concolic_pins_resume installs a parked one, concolic_pins_blob_empty answers 0, and
   concolic_clear_pins resets it for a fresh flow.
   It does not cross the cold tier: cold.c gives a resumed candidate an empty blob because the flow replays the
   document from the baseline (park_rec_cand parks a recipe, not a frame chain) and re-earns this at its own
   source read. */
static int g_cand_delivered;

/* The creation ordinals this flow has minted, per stem (solver/mint_count.h): the ordinal half of a page-created
   value's name (QuickJS's JSConcolicHooks.mint_ordinal / JS_CreationName), one reference.
   Per flow, because it is a fact about the executed prefix: a replay reproduces it by reproducing the prefix, so a
   name means the same on the flow that minted it and on the flow the cold tier resumes. Per stem, because a count
   over one tag and site is extended only by that population's creations, so a build that mints another population
   names this one alike, as a count over every value the engine creates would not.
   One flow never mints one ordinal of a stem twice. Two siblings minting the same one is not a collision: a value
   is flow-private at creation, and a value created before the fork carries one name in both arms. */
static MintCount *g_mint_count;
/* The environment values (solver/env_record.h's EnvApi bits) this flow's path has read, so its recipe states the
   ones it depends on and no other. Carried by the blob like `mint`; a replay raises it again. */
static unsigned g_env_read;
/* How many times this flow's path has called each environment API (concolic.h's ConcolicEnvCall): the call half
   of each call's name. A count over one API's calls, which only the page's own execution extends, so a build that
   runs the same path names each call the same, as a count over every value the engine creates would not. Carried
   like `mint`. */
static uint32_t g_env_calls[CONCOLIC_ENV_CALL_N];

/* The per-flow concolic state's clear, not only the pins'. Callers: decide_enter gives a fresh flow an empty
   state, flow.c's teardown clears when no flow is left to own it, and concolic_pins_resume clears before
   installing a parked one. Each means "nothing this component holds is this flow's yet", so every per-flow fact
   of this component is reset here. The name says `pins` after flow.h's `pin_blob` slot. */
void concolic_clear_pins(void) {
    int i;
    for (i = 0; i < g_pins_n; i++) cons_entry_free(&g_pins[i]);
    free(g_pins); g_pins = NULL; g_pins_n = g_pins_cap = 0;
    free(g_pins_hash); g_pins_hash = NULL; g_pins_hash_cap = 0;
    free(g_pins_wit); g_pins_wit = NULL; g_pins_wit_n = g_pins_wit_cap = 0;
    if (g_pins_base) cons_seg_reach_drop(g_pins_base);
    cons_seg_unref(g_pins_base); g_pins_base = NULL;
    g_cand_delivered = 0;
    /* The mint count too: left set, a flow would mint an ordinal a sibling already spent and put two values under
       one name. A fresh flow has created nothing. */
    mint_count_release(g_mint_count);
    g_mint_count = NULL;
    g_env_read = 0;
    memset(g_env_calls, 0, sizeof g_env_calls);
    g_ex_contra_any = g_pin_any = g_type_facet_any = g_prop_any = 0;
    concolic_compose_free(g_prop_pending);
    free(g_prop_src);
    free(g_prop_read);
    g_prop_pending = NULL;
    g_prop_src = NULL;
    g_prop_read = NULL;
    mint_examples_clear();
}

void concolic_note_env_read(unsigned api_bit) { g_env_read |= api_bit; }
unsigned concolic_env_read(void) { return g_env_read; }

/* Per-flow constraint state is swappable so interleaved flows keep their own narrowing: suspend freezes the
   live head onto the chain and returns a reference to it, the sibling's whole starting knowledge at a fork;
   park moves a switched-out flow's head into its blob; resume installs either as the live state.
   It carries every per-flow fact this component holds: the chain (`seg`), `delivered`, and `mint`, so the
   sibling inherits the parent's count at the branch and the two arms mint forward independently. The struct
   is named after flow.h's `pin_blob` slot; its content is this component's. `head` is a parked flow's head
   (NULL in a fork's blob), with its `head_bytes` as the census counts them. */
typedef struct {
    ConsSeg *seg; int delivered; MintCount *mint; uint32_t env_calls[CONCOLIC_ENV_CALL_N]; unsigned env_read;
    uint8_t ex_contra_any, pin_any, type_facet_any, prop_any;
    ConcolicCompose *prop_pending; char *prop_src, *prop_read;   /* the pending proposal, owned (concolic_propose) */
    Cons *head; int head_n, head_cap; int *head_hash; int head_hash_cap; long head_bytes;
    int *head_wit; int head_wit_n, head_wit_cap;   /* the head's witness list, with the head */
    int rest;   /* a written stub's: it holds no reach on `seg` (concolic_pins_blob_rest) */
    MintExamples *mx;   /* the path's mint examples, one reference (NULL for none, and in a release build) */
} PinBlob;
size_t concolic_pins_blob_blocks(const void *blob) {
    const PinBlob *b = blob;

    return c_alloc_block(b) + c_alloc_block(b->head) + c_alloc_block(b->head_hash) + c_alloc_block(b->head_wit) +
           (b->prop_pending ? concolic_compose_bytes(b->prop_pending) : 0) + c_alloc_block(b->prop_src) +
           c_alloc_block(b->prop_read);
}

void *concolic_pins_suspend(void) {
    PinBlob *b = reclaim_malloc(sizeof *b);
    CHECK(b, "concolic: the path constraint could not be parked — the frontier never drops a work item, and a "
             "flow whose constraint is lost would re-fork every branch it has already decided");
    /* Taken, not moved: the parent keeps holding what it had. */
    b->head = NULL; b->head_n = b->head_cap = b->head_hash_cap = 0; b->head_hash = NULL; b->head_bytes = 0;
    b->head_wit = NULL; b->head_wit_n = b->head_wit_cap = 0;
    b->rest = 0;
    b->mx = mint_examples_take();
    b->delivered = g_cand_delivered;
    b->mint = mint_count_ref(g_mint_count);   /* taken, not moved, for the same reason */
    memcpy(b->env_calls, g_env_calls, sizeof b->env_calls);
    b->env_read = g_env_read;
    b->ex_contra_any = (uint8_t)g_ex_contra_any; b->pin_any = (uint8_t)g_pin_any;
    b->type_facet_any = (uint8_t)g_type_facet_any; b->prop_any = (uint8_t)g_prop_any;
    b->prop_pending = prop_pending_copy(g_prop_pending);
    b->prop_src = b->prop_read = NULL;
    if (g_prop_src) { b->prop_src = reclaim_strdup(g_prop_src); CHECK(b->prop_src, "concolic: OOM forking a proposal"); }
    if (g_prop_read) { b->prop_read = reclaim_strdup(g_prop_read); CHECK(b->prop_read, "concolic: OOM forking a proposal"); }
    if (g_pins_n == 0) {
        /* Nothing learned since the last freeze: the blob is one more reference on the chain the flow
           already stands on, so two forks with no write between push no empty segment. */
        b->seg = g_pins_base;
        if (b->seg) { b->seg->refcount++; cons_seg_reach_add(b->seg); }
        return b;
    }
    DCHECK(g_pins_hash != NULL, "a non-empty constraint head is being frozen with no index — every read of the "
                                "frozen segment would miss and the fact would be re-forked");
    {
        ConsSeg *s = reclaim_malloc(sizeof *s);
        CHECK(s, "concolic: OOM freezing the path constraint into a shared segment");
        /* The segment keeps its entry count, not the head's doubled capacity: a frozen segment is never appended
           to and every flow standing on it holds it. The head already moves when it grows, so no reader holds
           an entry's address across this; a shrink asks nothing to sell, and one the allocator refuses leaves
           the head as it was. */
        if (g_pins_n < g_pins_cap) {
            Cons *fit = realloc(g_pins, (size_t)g_pins_n * sizeof *fit);
            if (fit) { g_pins = fit; g_pins_cap = g_pins_n; }
        }
        s->e = g_pins; s->n = g_pins_n; s->hash = g_pins_hash; s->hash_cap = g_pins_hash_cap;
        s->base = g_pins_base; s->refcount = 2;   /* the running flow + this blob */
        s->depth = s->base ? s->base->depth + 1 : 1;
        s->span = NULL; s->span_cap = 0; s->span_below = NULL;
        s->serial = ++g_cons_seg_serial;
        /* Both holders reach the new segment, which reaches its base, so the running flow's direct hold on the base
           moves up to it. */
        s->reach = 0; s->out = 0; s->out_len = 0;
        cons_seg_reach_add(s);
        cons_seg_reach_add(s);
        if (s->base) cons_seg_reach_drop(s->base);
        {   /* what this segment costs, measured where it is frozen — see the struct */
            int k;
            s->bytes = (long)sizeof *s + (long)s->n * (long)sizeof(Cons)
                     + (long)s->hash_cap * (long)sizeof(int);
            for (k = 0; k < s->n; k++)
                s->bytes += cons_entry_bytes(&s->e[k]);
            g_cons_seg_live++; g_cons_seg_entries_live += s->n; g_cons_seg_bytes_live += s->bytes;
            cons_seg_wit(s);
        }
        g_pins = NULL; g_pins_n = g_pins_cap = 0;
        g_pins_hash = NULL; g_pins_hash_cap = 0;
        DCHECKF(s->wit_n == g_pins_wit_n, "the head's witness list held %d entries and its freeze lists %d — an "
                "entry gained a pin or an assumed decision at a write that did not list it", g_pins_wit_n, s->wit_n);
        free(g_pins_wit); g_pins_wit = NULL; g_pins_wit_n = g_pins_wit_cap = 0;   /* cons_seg_wit listed them */
        g_pins_base = s;                          /* the running flow continues on top of what it just froze */
        b->seg = s;
    }
    return b;
}
/* A park: the flow stands still while others run and nothing else reads its head, so the head moves into the
   blob whole and is not frozen. The chain's depth stays the fork depth, a function of the path, and so does what
   a lookup probes and a write copies up; a freeze here would put a segment wherever a slice happened to end. */
void *concolic_pins_park(void) {
    PinBlob *b = reclaim_malloc(sizeof *b);
    CHECK(b, "concolic: the path constraint could not be parked — the frontier never drops a work item, and a "
             "flow whose constraint is lost would re-fork every branch it has already decided");
    b->delivered = g_cand_delivered;
    b->mint = g_mint_count;   /* moved */
    g_mint_count = NULL;
    memcpy(b->env_calls, g_env_calls, sizeof b->env_calls);
    b->env_read = g_env_read;
    b->ex_contra_any = (uint8_t)g_ex_contra_any; b->pin_any = (uint8_t)g_pin_any;
    b->type_facet_any = (uint8_t)g_type_facet_any; b->prop_any = (uint8_t)g_prop_any;
    b->prop_pending = g_prop_pending; b->prop_src = g_prop_src; b->prop_read = g_prop_read;   /* moved */
    g_prop_pending = NULL; g_prop_src = NULL; g_prop_read = NULL;
    DCHECK(g_pins != NULL || (g_pins_n == 0 && g_pins_hash == NULL),
           "the running flow's constraint head holds entries or an index with no entry array");
    b->seg = g_pins_base;                      /* the flow's reference and reach on its chain, moved */
    b->rest = 0;
    b->head = g_pins; b->head_n = g_pins_n; b->head_cap = g_pins_cap;
    b->head_hash = g_pins_hash; b->head_hash_cap = g_pins_hash_cap;
    b->head_wit = g_pins_wit; b->head_wit_n = g_pins_wit_n; b->head_wit_cap = g_pins_wit_cap;
    b->head_bytes = 0;
    for (int k = 0; k < g_pins_n; k++) b->head_bytes += cons_entry_bytes(&g_pins[k]);
    g_cons_parked_entries_live += g_pins_n; g_cons_parked_bytes_live += b->head_bytes;
    g_pins = NULL; g_pins_n = g_pins_cap = 0;
    g_pins_hash = NULL; g_pins_hash_cap = 0;
    g_pins_wit = NULL; g_pins_wit_n = g_pins_wit_cap = 0;
    g_pins_base = NULL;
    b->mx = mint_examples_take();   /* moved: the take and the clear are one move */
    mint_examples_clear();
    return b;
}
void concolic_pins_resume(void *blob) {
    PinBlob *b = blob;
    DCHECK(b != NULL, "a flow was resumed with no parked path constraint — it would re-fork every branch it "
                      "had already decided, on a decision vector that replays the old answers");
    concolic_clear_pins();                 /* the live head and chain belong to the flow that just parked */
    DCHECK(!b->rest, "a written stub's path constraint was resumed before its restore woke it");
    g_pins_base = b->seg;
    /* the blob keeps its own reference and reach until it is freed */
    if (g_pins_base) { g_pins_base->refcount++; cons_seg_reach_add(g_pins_base); }
    /* A parked head comes back whole; a fork's blob holds none, and its empty head installs as one. */
    g_pins = b->head; g_pins_n = b->head_n; g_pins_cap = b->head_cap;
    g_pins_hash = b->head_hash; g_pins_hash_cap = b->head_hash_cap;
    g_pins_wit = b->head_wit; g_pins_wit_n = b->head_wit_n; g_pins_wit_cap = b->head_wit_cap;
    g_cons_parked_entries_live -= b->head_n; g_cons_parked_bytes_live -= b->head_bytes;
    b->head = NULL; b->head_n = b->head_cap = b->head_hash_cap = 0; b->head_hash = NULL; b->head_bytes = 0;
    b->head_wit = NULL; b->head_wit_n = b->head_wit_cap = 0;
    /* After the clear, which resets every per-flow fact this component holds and would erase a restore made
       before it. */
    g_cand_delivered = b->delivered;
    g_mint_count = mint_count_ref(b->mint);   /* the blob keeps its own reference until it is freed */
    memcpy(g_env_calls, b->env_calls, sizeof g_env_calls);
    g_env_read = b->env_read;
    g_ex_contra_any = b->ex_contra_any; g_pin_any = b->pin_any; g_type_facet_any = b->type_facet_any;
    g_prop_any = b->prop_any;
    /* Copied, as `seg` keeps its reference: a fork's blob is resumed by each flow it seeds. */
    g_prop_pending = prop_pending_copy(b->prop_pending);
    if (b->prop_src) { g_prop_src = reclaim_strdup(b->prop_src); CHECK(g_prop_src, "concolic: OOM resuming a proposal"); }
    if (b->prop_read) { g_prop_read = reclaim_strdup(b->prop_read); CHECK(g_prop_read, "concolic: OOM resuming a proposal"); }
    mint_examples_install(b->mx);   /* the blob keeps its own reference until it is freed, as it does `seg` */
}
/* A constraint that has learned nothing, for a flow that resumes without having run in this session (the cold
   tier's). Such a flow is not fresh (it stands on a recorded decision chain, so it is resumed, not entered)
   and holds no knowledge (it re-derives every fact as it replays the gates that produced it). The resume path
   rightly asserts a blob exists; this satisfies it with an empty chain rather than a NULL. */
void *concolic_pins_blob_empty(void) {
    PinBlob *b = reclaim_malloc(sizeof *b);
    CHECK(b, "concolic: a resumed flow's empty path constraint could not be allocated");
    b->seg = NULL;
    b->rest = 0;
    b->mx = NULL;   /* the replay mints every value again */
    b->head = NULL; b->head_n = b->head_cap = b->head_hash_cap = 0; b->head_hash = NULL; b->head_bytes = 0;
    b->head_wit = NULL; b->head_wit_n = b->head_wit_cap = 0;
    /* Nothing delivered either: the flow replays from the baseline and the substitution happens again in this
       session. */
    b->delivered = 0;
    b->ex_contra_any = b->pin_any = b->type_facet_any = b->prop_any = 0;   /* the replay raises them again */
    b->prop_pending = NULL; b->prop_src = b->prop_read = NULL;   /* …and proposes again at the arm that asked */
    /* Nothing minted: the replay re-creates every value it named in the same order, so a carried count would
       shift every name off the one it recorded and every replayed question would miss its key. */
    b->mint = NULL;
    memset(b->env_calls, 0, sizeof b->env_calls);
    b->env_read = 0;   /* the replay reads the environment again */
    return b;
}

void concolic_pins_blob_free(void *blob) {
    PinBlob *b = blob; if (!b) return;
    for (int k = 0; k < b->head_n; k++) cons_entry_free(&b->head[k]);   /* a flow torn down while parked */
    g_cons_parked_entries_live -= b->head_n; g_cons_parked_bytes_live -= b->head_bytes;
    free(b->head); free(b->head_hash); free(b->head_wit);
    if (b->seg && !b->rest) cons_seg_reach_drop(b->seg);
    cons_seg_unref(b->seg);
    mint_examples_release(b->mx);
    mint_count_release(b->mint);
    concolic_compose_free(b->prop_pending);
    free(b->prop_src);
    free(b->prop_read);
    free(b);
}

/* The path constraint in the cross-session form (concolic.h). Every Cons field is written in declaration order,
   so a field added to Cons is written in pin_cons, read in pin_gcons and freed in cons_entry_free. A string is
   its length plus one (0 for NULL) and its bytes; a number is its bytes, since only the build that wrote them
   reads them. An index is written as the slots it holds, so a resumed lookup probes what the parked one would. */
/* `bad` is a refused growth: the writer stops, and a caller that may not decline (the cold tier's park) CHECKs it. */
typedef struct { uint8_t *b; size_t n, cap; int bad; } PinBytes;
static void pin_put(PinBytes *o, const void *p, size_t n) {
    if (o->bad) return;
    if (o->n + n > o->cap) {
        size_t c = o->cap ? o->cap : 256;
        uint8_t *g;
        while (c < o->n + n) c *= 2;
        g = realloc(o->b, c);
        if (g == NULL) { o->bad = 1; return; }
        o->b = g; o->cap = c;
    }
    memcpy(o->b + o->n, p, n);
    o->n += n;
}
#define PIN_PUT(o, v) pin_put((o), &(v), sizeof (v))
static void pin_str(PinBytes *o, const char *s) {
    uint32_t l = s ? (uint32_t)strlen(s) + 1 : 0;
    PIN_PUT(o, l);
    if (l) pin_put(o, s, l - 1);
}
static void pin_side(PinBytes *o, const BoundSide *s) {
    PIN_PUT(o, s->num); pin_str(o, s->txt); PIN_PUT(o, s->present); PIN_PUT(o, s->inclusive);
}
static void pin_cons(PinBytes *o, const Cons *e) {
    uint8_t has;
    pin_str(o, e->key); pin_str(o, e->val); PIN_PUT(o, e->valkind); PIN_PUT(o, e->val_assumed);
    PIN_PUT(o, e->nexcl);
    for (int i = 0; i < e->nexcl; i++) pin_str(o, e->excl[i]);
    has = e->bnd != NULL; PIN_PUT(o, has);
    if (has) { pin_side(o, &e->bnd->lo); pin_side(o, &e->bnd->hi); }
    PIN_PUT(o, e->npred);
    for (int i = 0; i < e->npred; i++) {
        pin_str(o, e->pred[i].method); PIN_PUT(o, e->pred[i].nargs);
        for (int k = 0; k < e->pred[i].nargs; k++) pin_str(o, e->pred[i].args[k]);
        PIN_PUT(o, e->pred[i].holds);
        PIN_PUT(o, e->pred[i].test);
    }
    PIN_PUT(o, e->nleq);
    for (int i = 0; i < e->nleq; i++) { pin_str(o, e->leq[i].tok); PIN_PUT(o, e->leq[i].kind); }
    PIN_PUT(o, e->nppin);
    for (int i = 0; i < e->nppin; i++) {
        pin_str(o, e->ppin[i].subject); pin_str(o, e->ppin[i].tok);
        PIN_PUT(o, e->ppin[i].kind); PIN_PUT(o, e->ppin[i].loose);
    }
    PIN_PUT(o, e->nptok);
    for (int i = 0; i < e->nptok; i++) pin_str(o, e->ptok[i]);
    PIN_PUT(o, e->truth); PIN_PUT(o, e->truth_seen); PIN_PUT(o, e->ex_contra);
    pin_str(o, e->adec); PIN_PUT(o, e->adec_arm); PIN_PUT(o, e->adec_what); PIN_PUT(o, e->adec_neg);
    PIN_PUT(o, e->adec_over); PIN_PUT(o, e->adec_open); PIN_PUT(o, e->needed);
    pin_str(o, e->tostr);
    pin_str(o, e->prop);
    pin_str(o, e->prop_chose);
    PIN_PUT(o, e->types_out); PIN_PUT(o, e->lang_in); PIN_PUT(o, e->lang_out);
    has = e->srange != NULL; PIN_PUT(o, has);
    if (has) {
        PIN_PUT(o, e->srange->lo); PIN_PUT(o, e->srange->hi); PIN_PUT(o, e->srange->nex);
        if (e->srange->nex) pin_put(o, e->srange->ex, (size_t)e->srange->nex * sizeof(double));
    }
    PIN_PUT(o, e->nsub);
    for (int i = 0; i < e->nsub; i++) {
        pin_str(o, e->sub[i].tok); PIN_PUT(o, e->sub[i].holds); PIN_PUT(o, e->sub[i].last);
        PIN_PUT(o, e->sub[i].lo); PIN_PUT(o, e->sub[i].hi); PIN_PUT(o, e->sub[i].start); pin_str(o, e->sub[i].vid);
    }
    PIN_PUT(o, e->nrx);
    for (int i = 0; i < e->nrx; i++) {
        PIN_PUT(o, e->rx[i].len); pin_put(o, e->rx[i].prog, e->rx[i].len); PIN_PUT(o, e->rx[i].holds);
        pin_str(o, e->rx[i].of);
        pin_str(o, e->rx[i].name);
    }
}
static void pin_entries(PinBytes *o, const Cons *e, int n, const int *hash, int hash_cap) {
    PIN_PUT(o, n);
    for (int i = 0; i < n; i++) pin_cons(o, &e[i]);
    PIN_PUT(o, hash_cap);
    if (hash_cap) pin_put(o, hash, (size_t)hash_cap * sizeof(int));
}

/* The reader's side: the bytes are input (a residue the trusted zone stored), so a short or malformed field
   refuses the whole record and nothing it built survives. */
typedef struct { const uint8_t *p, *end; int bad; } PinIn;
static void pin_get(PinIn *in, void *d, size_t n) {
    if (in->bad || (size_t)(in->end - in->p) < n) { in->bad = 1; memset(d, 0, n); return; }
    memcpy(d, in->p, n);
    in->p += n;
}
#define PIN_GET(in, v) pin_get((in), &(v), sizeof (v))
static void *pin_zalloc(PinIn *in, size_t n) {
    void *p;
    if (in->bad || n == 0) return NULL;
    p = reclaim_malloc(n);
    CHECK(p != NULL, "concolic: OOM reading a path constraint in the cross-session form");
    memset(p, 0, n);
    return p;
}
/* A count of items each at least `unit` bytes long, refused when the rest of the record cannot hold them. */
static int pin_count(PinIn *in, size_t unit) {
    int n;
    PIN_GET(in, n);
    if (n < 0 || (size_t)n > (size_t)(in->end - in->p) / unit) { in->bad = 1; return 0; }
    return n;
}
static char *pin_gstr(PinIn *in) {
    uint32_t l;
    char *s;
    PIN_GET(in, l);
    if (in->bad || l == 0) return NULL;
    if ((size_t)(in->end - in->p) < (size_t)l - 1) { in->bad = 1; return NULL; }
    s = pin_zalloc(in, l);
    memcpy(s, in->p, l - 1);
    in->p += l - 1;
    if (strlen(s) != l - 1) in->bad = 1;
    return s;
}
static void pin_gside(PinIn *in, BoundSide *s) {
    PIN_GET(in, s->num); s->txt = pin_gstr(in); PIN_GET(in, s->present); PIN_GET(in, s->inclusive);
    if (!s->present != !s->txt) in->bad = 1;
}
static void pin_gcons(PinIn *in, Cons *e) {
    uint8_t has;
    e->key = pin_gstr(in); e->val = pin_gstr(in); PIN_GET(in, e->valkind); PIN_GET(in, e->val_assumed);
    if (!e->key) in->bad = 1;
    e->nexcl = pin_count(in, 4); e->excl = pin_zalloc(in, (size_t)e->nexcl * sizeof(char *));
    for (int i = 0; i < e->nexcl && !in->bad; i++) if (!(e->excl[i] = pin_gstr(in))) in->bad = 1;
    PIN_GET(in, has);
    if (has && !in->bad) {
        e->bnd = pin_zalloc(in, sizeof *e->bnd);
        pin_gside(in, &e->bnd->lo); pin_gside(in, &e->bnd->hi);
    }
    e->npred = pin_count(in, 10); e->pred = pin_zalloc(in, (size_t)e->npred * sizeof *e->pred);
    for (int i = 0; i < e->npred && !in->bad; i++) {
        if (!(e->pred[i].method = pin_gstr(in))) in->bad = 1;
        e->pred[i].nargs = pin_count(in, 4);
        e->pred[i].args = pin_zalloc(in, (size_t)e->pred[i].nargs * sizeof(char *));
        for (int k = 0; k < e->pred[i].nargs && !in->bad; k++)
            if (!(e->pred[i].args[k] = pin_gstr(in))) in->bad = 1;
        PIN_GET(in, e->pred[i].holds);
        PIN_GET(in, e->pred[i].test);
    }
    e->nleq = pin_count(in, 5); e->leq = pin_zalloc(in, (size_t)e->nleq * sizeof *e->leq);
    for (int i = 0; i < e->nleq && !in->bad; i++) {
        if (!(e->leq[i].tok = pin_gstr(in))) in->bad = 1;
        PIN_GET(in, e->leq[i].kind);
    }
    e->nppin = pin_count(in, 10); e->ppin = pin_zalloc(in, (size_t)e->nppin * sizeof *e->ppin);
    for (int i = 0; i < e->nppin && !in->bad; i++) {
        e->ppin[i].subject = pin_gstr(in);
        if (!(e->ppin[i].tok = pin_gstr(in))) in->bad = 1;
        PIN_GET(in, e->ppin[i].kind); PIN_GET(in, e->ppin[i].loose);
    }
    e->nptok = pin_count(in, 4); e->ptok = pin_zalloc(in, (size_t)e->nptok * sizeof(char *));
    for (int i = 0; i < e->nptok && !in->bad; i++) if (!(e->ptok[i] = pin_gstr(in))) in->bad = 1;
    PIN_GET(in, e->truth); PIN_GET(in, e->truth_seen); PIN_GET(in, e->ex_contra);
    e->adec = pin_gstr(in); PIN_GET(in, e->adec_arm); PIN_GET(in, e->adec_what); PIN_GET(in, e->adec_neg);
    PIN_GET(in, e->adec_over); PIN_GET(in, e->adec_open); PIN_GET(in, e->needed);
    e->tostr = pin_gstr(in);
    e->prop = pin_gstr(in);
    e->prop_chose = pin_gstr(in);
    PIN_GET(in, e->types_out); PIN_GET(in, e->lang_in); PIN_GET(in, e->lang_out);
    PIN_GET(in, has);
    if (has && !in->bad) {
        e->srange = pin_zalloc(in, sizeof *e->srange);
        PIN_GET(in, e->srange->lo); PIN_GET(in, e->srange->hi);
        e->srange->nex = pin_count(in, sizeof(double));
        e->srange->ex = pin_zalloc(in, (size_t)e->srange->nex * sizeof(double));
        if (e->srange->nex && !in->bad) pin_get(in, e->srange->ex, (size_t)e->srange->nex * sizeof(double));
    }
    e->nsub = pin_count(in, 10); e->sub = pin_zalloc(in, (size_t)e->nsub * sizeof *e->sub);
    for (int i = 0; i < e->nsub && !in->bad; i++) {
        if (!(e->sub[i].tok = pin_gstr(in))) in->bad = 1;
        PIN_GET(in, e->sub[i].holds); PIN_GET(in, e->sub[i].last);
        PIN_GET(in, e->sub[i].lo); PIN_GET(in, e->sub[i].hi); PIN_GET(in, e->sub[i].start);
        e->sub[i].vid = pin_gstr(in);
    }
    e->nrx = pin_count(in, 5); e->rx = pin_zalloc(in, (size_t)e->nrx * sizeof *e->rx);
    for (int i = 0; i < e->nrx && !in->bad; i++) {
        PIN_GET(in, e->rx[i].len);
        if (!e->rx[i].len || (size_t)(in->end - in->p) < e->rx[i].len) { in->bad = 1; break; }
        e->rx[i].prog = pin_zalloc(in, e->rx[i].len);
        pin_get(in, e->rx[i].prog, e->rx[i].len);
        PIN_GET(in, e->rx[i].holds);
        e->rx[i].of = pin_gstr(in);
        e->rx[i].name = pin_gstr(in);
    }
}
/* Entries and their index, as pin_entries wrote them. The index must be a power of two with a free slot and name
   every entry exactly once, or a probe would loop or answer an entry it does not hold. */
static Cons *pin_gentries(PinIn *in, int *n_out, int **hash_out, int *cap_out) {
    int n = pin_count(in, 4), cap, *hash = NULL, seen = 0;
    Cons *e = pin_zalloc(in, (size_t)n * sizeof(Cons));
    int got = 0;
    uint8_t *mark;

    for (; got < n && !in->bad; got++) pin_gcons(in, &e[got]);
    cap = pin_count(in, sizeof(int));
    if (!in->bad && (cap ? (cap & (cap - 1)) || cap <= n : n != 0)) in->bad = 1;
    hash = pin_zalloc(in, (size_t)cap * sizeof(int));
    if (cap && !in->bad) pin_get(in, hash, (size_t)cap * sizeof(int));
    mark = pin_zalloc(in, (size_t)n + 1);
    for (int i = 0; i < cap && !in->bad; i++) {
        if (hash[i] < 0 || hash[i] > n || (hash[i] && mark[hash[i]]++)) in->bad = 1;
        seen += hash[i] != 0;
    }
    free(mark);
    if (!in->bad && seen != n) in->bad = 1;
    if (in->bad) {
        for (int i = 0; i < got && e; i++) cons_entry_free(&e[i]);
        free(e); free(hash);
        return NULL;
    }
    *n_out = n; *hash_out = hash; *cap_out = cap;
    return e;
}

const void *concolic_pins_blob_chain(const void *blob) { return ((const PinBlob *)blob)->seg; }
const void *concolic_pins_seg_below(const void *seg) { return ((const ConsSeg *)seg)->base; }
uint64_t concolic_pins_seg_serial(const void *seg) { return ((const ConsSeg *)seg)->serial; }

uint8_t *concolic_pins_seg_write(const void *seg, size_t *len) {
    const ConsSeg *s = seg;
    PinBytes o = { 0 };

    /* A segment on the disk tier is held there in this form already. */
    if (s->out) {
        uint8_t *b = malloc(s->out_len);

        CHECK(b != NULL, "concolic: OOM writing a path constraint in the cross-session form");
        engine_spill_read(s->out, 0, b, s->out_len);
        *len = s->out_len;
        return b;
    }
    pin_entries(&o, s->e, s->n, s->hash, s->hash_cap);
    CHECK(!o.bad, "concolic: OOM writing a path constraint in the cross-session form");
    *len = o.n;
    return o.b;
}

/* A mint count's stems in its written form: the stem count, then each stem and its ordinals in the trie's order. */
static void pin_mint_stems(void *ud, uint64_t stem, uint32_t ordinals) {
    (void)stem; (void)ordinals;
    (*(uint32_t *)ud)++;
}
static void pin_mint_stem(void *ud, uint64_t stem, uint32_t ordinals) {
    PIN_PUT((PinBytes *)ud, stem);
    PIN_PUT((PinBytes *)ud, ordinals);
}
static void pin_mint_count(PinBytes *o, const MintCount *m) {
    uint32_t stems = 0;

    mint_count_each(m, pin_mint_stems, &stems);
    PIN_PUT(o, stems);
    mint_count_each(m, pin_mint_stem, o);
}
/* The count pin_mint_count wrote, NULL for an empty one; a stem written twice or with no ordinals is refused. */
static MintCount *pin_gmint_count(PinIn *in) {
    uint32_t stems = 0;
    MintCount *m = NULL;

    PIN_GET(in, stems);
    for (uint32_t i = 0; i < stems && !in->bad; i++) {
        uint64_t stem = 0;
        uint32_t ordinals = 0;

        PIN_GET(in, stem);
        PIN_GET(in, ordinals);
        if (in->bad || ordinals == 0 || mint_count_of(m, stem) != 0) { in->bad = 1; break; }
        mint_count_enter(&m, stem, ordinals);
    }
    return m;
}

uint8_t *concolic_pins_blob_write(const void *blob, size_t *len) {
    const PinBlob *b = blob;
    PinBytes o = { 0 };
    PIN_PUT(&o, b->delivered); pin_mint_count(&o, b->mint); PIN_PUT(&o, b->env_calls); PIN_PUT(&o, b->env_read);
    PIN_PUT(&o, b->ex_contra_any); PIN_PUT(&o, b->pin_any); PIN_PUT(&o, b->type_facet_any);
    PIN_PUT(&o, b->prop_any);
    pin_str(&o, b->prop_src);
    pin_str(&o, b->prop_read);
    if (b->prop_pending) {
        uint8_t *cb = NULL;
        size_t cn = 0;
        uint32_t l;

        concolic_compose_write(b->prop_pending, &cb, &cn);
        l = (uint32_t)cn;
        CHECK((size_t)l == cn, "concolic: a pending proposal is too large to write");
        PIN_PUT(&o, l);
        pin_put(&o, cb, cn);
        free(cb);
    }
    PIN_PUT(&o, b->head_cap);
    pin_entries(&o, b->head, b->head_n, b->head_hash, b->head_hash_cap);
    CHECK(!o.bad, "concolic: OOM writing a path constraint in the cross-session form");
    *len = o.n;
    return o.b;
}

/* See concolic.h. The walk ends at the first segment a holder reaches: every segment below it is reached too. */
int concolic_pins_chain_spill(const void *blob) {
    const PinBlob *b = blob;
    int moved = 0;

    DCHECK(b != NULL && b->rest, "a path constraint's chain was moved to the disk tier for a blob that is not a "
                                 "written stub's");
    for (ConsSeg *s = b->seg; s != NULL && s->reach == 0; s = s->base) {
        PinBytes o = { 0 };
        EngineSpillPart part;

        if (s->out) continue;
        pin_entries(&o, s->e, s->n, s->hash, s->hash_cap);
        part = (EngineSpillPart){ o.b, o.n };
        if (o.bad || engine_spill_write(&part, 1, &s->out) != 0) {   /* a declined move leaves it as it was */
            s->out = 0;
            free(o.b);
            break;
        }
        free(o.b);
        for (int i = 0; i < s->n; i++) cons_entry_free(&s->e[i]);
        free(s->e); free(s->hash);
        s->e = NULL; s->hash = NULL;
        if (s->span) cons_seg_span_drop(s);
        wit_set_unref(s->wit_set);
        s->wit_set = NULL;
        s->out_len = o.n;
        g_cons_seg_bytes_live -= s->bytes - (long)sizeof *s;
        g_cons_seg_out++; g_cons_seg_out_bytes += (long)o.n; g_cons_seg_spills++;
        moved++;
    }
    return moved;
}

/* A segment's entries read back from the disk tier into the segment, which every holder above it names. */
static void cons_seg_fill(ConsSeg *s) {
    uint8_t *buf = reclaim_malloc(s->out_len);
    PinIn in;
    Cons *e;
    int n = 0, cap = 0, *hash = NULL;

    CHECK(buf != NULL, "concolic: OOM reading a frozen path-constraint segment back from the disk tier");
    engine_spill_read(s->out, 0, buf, s->out_len);
    in = (PinIn){ buf, buf + s->out_len, 0 };
    e = pin_gentries(&in, &n, &hash, &cap);
    CHECK(e != NULL && in.p == in.end && n == s->n && cap == s->hash_cap,
          "concolic: the disk tier gave back a path-constraint segment that is not the one written there");
    free(buf);
    engine_spill_drop(s->out, s->out_len);
    g_cons_seg_out--; g_cons_seg_out_bytes -= (long)s->out_len; g_cons_seg_fills++;
    g_cons_seg_bytes_live += s->bytes - (long)sizeof *s;
    s->e = e; s->hash = hash;
    s->out = 0; s->out_len = 0;
}

void concolic_pins_blob_rest(void *blob) {
    PinBlob *b = blob;

    DCHECK(b != NULL && !b->rest, "a path constraint was set at rest twice, or with no blob");
    b->rest = 1;
    if (b->seg) cons_seg_reach_drop(b->seg);
}

/* The reach is taken first, so no move the fill's own allocations fund takes a segment this walk reads back. The
   walk ends where the reach was already held: a reached segment's entries are here. */
void concolic_pins_blob_wake(void *blob) {
    PinBlob *b = blob;

    DCHECK(b != NULL && b->rest, "a path constraint was woken that is not at rest");
    b->rest = 0;
    for (ConsSeg *s = b->seg; s != NULL; s = s->base) {
        if (s->reach++ > 0) {
            DCHECK(s->out == 0, "a reached path-constraint segment's entries are on the disk tier");
            break;
        }
        if (s->out) cons_seg_fill(s);
    }
}

void *concolic_pins_seg_read(const uint8_t *bytes, size_t len, void *below) {
    PinIn in = { bytes, bytes + len, 0 };
    ConsSeg *s;
    int n = 0, cap = 0, *hash = NULL;
    Cons *e = pin_gentries(&in, &n, &hash, &cap);

    /* A segment is frozen only over a head holding entries (concolic_pins_suspend), so an empty one is refused. */
    if (in.bad || in.p != in.end || n == 0) {
        if (e) { for (int i = 0; i < n; i++) cons_entry_free(&e[i]); free(e); free(hash); }
        return NULL;
    }
    s = reclaim_malloc(sizeof *s);
    CHECK(s != NULL, "concolic: OOM rebuilding a frozen path constraint segment");
    s->e = e; s->n = n; s->hash = hash; s->hash_cap = cap;
    s->base = below; s->refcount = 1;
    s->depth = below ? ((ConsSeg *)below)->depth + 1 : 1;
    s->span = NULL; s->span_cap = 0; s->span_below = NULL;
    s->serial = ++g_cons_seg_serial;
    s->reach = 0; s->out = 0; s->out_len = 0;   /* its holders are the blobs and segments built over it */
    if (below) ((ConsSeg *)below)->refcount++;
    s->bytes = (long)sizeof *s + (long)n * (long)sizeof(Cons) + (long)cap * (long)sizeof(int);
    for (int k = 0; k < n; k++) s->bytes += cons_entry_bytes(&e[k]);
    g_cons_seg_live++; g_cons_seg_entries_live += n; g_cons_seg_bytes_live += s->bytes;
    cons_seg_wit(s);
    return s;
}

void concolic_pins_seg_release(void *seg) { cons_seg_unref(seg); }

void *concolic_pins_blob_read(const uint8_t *bytes, size_t len, void *seg) {
    PinIn in = { bytes, bytes + len, 0 };
    PinBlob *b = reclaim_malloc(sizeof *b);
    int n = 0, cap = 0, *hash = NULL;
    Cons *e;

    CHECK(b != NULL, "concolic: OOM rebuilding a parked path constraint");
    memset(b, 0, sizeof *b);
    PIN_GET(&in, b->delivered); b->mint = pin_gmint_count(&in); PIN_GET(&in, b->env_calls); PIN_GET(&in, b->env_read);
    PIN_GET(&in, b->ex_contra_any); PIN_GET(&in, b->pin_any); PIN_GET(&in, b->type_facet_any);
    PIN_GET(&in, b->prop_any);
    b->prop_src = pin_gstr(&in);
    b->prop_read = pin_gstr(&in);
    if (b->prop_src && !in.bad) {
        uint32_t l = 0;
        const uint8_t *cp;

        PIN_GET(&in, l);
        if (in.bad || (size_t)(in.end - in.p) < l) {
            in.bad = 1;
        } else {
            cp = in.p;
            b->prop_pending = concolic_compose_read(&cp, in.p + l);
            in.p += l;
        }
    }
    PIN_GET(&in, b->head_cap);
    e = pin_gentries(&in, &n, &hash, &cap);
    if (in.bad || in.p != in.end || b->head_cap < n) {
        if (e) { for (int i = 0; i < n; i++) cons_entry_free(&e[i]); free(e); free(hash); }
        concolic_compose_free(b->prop_pending);
        free(b->prop_src);
        free(b->prop_read);
        mint_count_release(b->mint);
        free(b);
        return NULL;
    }
    /* At the capacity the parked head had, so the head grows when the parked one would have. */
    if (b->head_cap > n) {
        Cons *g = reclaim_realloc(e, (size_t)b->head_cap * sizeof(Cons));
        CHECK(g != NULL, "concolic: OOM rebuilding a parked path constraint's head");
        e = g;
    }
    b->head = e; b->head_n = n; b->head_hash = hash; b->head_hash_cap = cap;
    cons_head_wit_build(e, n, &b->head_wit, &b->head_wit_n, &b->head_wit_cap);
    for (int k = 0; k < n; k++) b->head_bytes += cons_entry_bytes(&e[k]);
    g_cons_parked_entries_live += n; g_cons_parked_bytes_live += b->head_bytes;
    b->seg = seg;
    if (seg) { ((ConsSeg *)seg)->refcount++; cons_seg_reach_add(seg); }
    return b;
}

/* The ordinal half of a creation name, answered at the engine's creation seam (JSConcolicHooks.mint_ordinal): the
   running flow's next ordinal of `stem`, from 1, since QuickJS reads 0 as "no creation name". Apart from the
   per-flow reset and restore points above and concolic_mint_rewind, this is the count's only writer. */
static uint32_t concolic_mint_ordinal_hook(JSContext *ctx, uint64_t stem) {
    (void)ctx;
    return mint_count_next(&g_mint_count, stem);
}
/* See concolic.h. */
MintCount *concolic_mint_mark(void) { return mint_count_ref(g_mint_count); }
void concolic_mint_rewind(MintCount *mark) {
    DCHECKF(mint_count_total(mark) <= mint_count_total(g_mint_count),
            "a creation-ordinal count was rewound to a mark of %llu ordinals, past its own %llu — a mark is taken "
            "earlier on the same flow and the count only climbs", (unsigned long long)mint_count_total(mark),
            (unsigned long long)mint_count_total(g_mint_count));
    mint_count_release(g_mint_count);
    g_mint_count = mark;
}
/* ECMAScript §21.3.2.28 Math.random ( ) (JSConcolicHooks.random): an environment value, named by its API and
   its call, the count of this path's earlier calls (`Math.random()#k`), so a replay and a later build name it
   again; the address shape (`{Math.random()}`) is one for every call. The example is a function of the name,
   SplitMix64 over the call scaled onto [+0, 1) by its high 53 bits, so every instance answers a call alike and
   the environment record holds nothing for it. A host that does not explore answers the example itself. */
uint32_t concolic_env_call(ConcolicEnvCall api) {
    DCHECK((unsigned)api < CONCOLIC_ENV_CALL_N, "an environment call was counted for an API outside the list");
    DCHECKF(g_env_calls[api] != UINT32_MAX, "a flow's call count of environment API %d reached its last value, so "
            "the next call would wrap onto the first call's name; widen the count", (int)api);
    return ++g_env_calls[api];
}

static JSValue concolic_random_hook(JSContext *ctx) {
    uint32_t call;
    uint64_t z;
    char src[32];
    int w;
    double ex;

    call = concolic_env_call(CONCOLIC_ENV_CALL_MATH_RANDOM);
    z = (uint64_t)call * 0x9E3779B97F4A7C15ull;
    z = (z ^ (z >> 30)) * 0xBF58476D1CE4E5B9ull;
    z = (z ^ (z >> 27)) * 0x94D049BB133111EBull;
    z ^= z >> 31;
    ex = (double)(z >> 11) * 0x1p-53;
    DCHECK(ex >= 0.0 && ex < 1.0, "Math.random's example left [+0, 1)");
    if (!concolic_is_exploring())
        return JS_NewFloat64(ctx, ex);
    w = snprintf(src, sizeof src, "Math.random()#%u", call);
    DCHECK(w > 0 && (size_t)w < sizeof src, "a Math.random call's provenance did not fit its buffer");
    (void)w;
    /* §21.3.2.28 Math.random ( ) returns a Number. */
    return concolic_new(ctx, "{Math.random()}", src, CONCOLIC_WHOSE_WORLD, CONCOLIC_TYF_NUMBER,
                        JS_NewFloat64(ctx, ex));
}

/* The pin this flow holds for `src`, as the value it is. The in-file read sites take a JSValue, never bytes, so
   they cannot decide differently what bytes mean. JS_UNINITIALIZED = no pin, distinct from a pin of
   `undefined`, which must answer undefined. */
static JSValue pin_of(JSContext *ctx, const char *src) {
    const Cons *c = cons_find(src);
    if (!c || !c->val) return JS_UNINITIALIZED;
    return pin_mint(ctx, (ConcolicLit)c->valkind, c->val);
}

/* The private key an object example's in-place record hangs off (example_note_written): minted by concolic_init
   and given back by concolic_free, once per agent. */
static JSAtom g_written_key = JS_ATOM_NULL;

typedef struct { ConcolicRecordBytes *out; size_t (*block)(const void *p); } ConcolicRecordWalk;
static void concolic_record_visit(const void *rec, size_t owned, void *ud)
{
    ConcolicRecordWalk *w = ud;
    const Concolic *c = rec;
    size_t shape = w->block(c->shape), src = w->block(c->src), root = w->block(c->root), ident = w->block(c->ident);

    DCHECKF(owned >= shape + src + root + ident, "a value's layout owns %zu bytes beneath it, fewer than the %zu "
            "its four spelled strings hold: CONCOLIC_LAYOUT no longer names a string the record owns", owned,
            shape + src + root + ident);
    w->out->records++;
    w->out->rec += w->block(rec);
    w->out->shape += shape;
    w->out->src += src;
    w->out->root += root;
    w->out->ident += ident;
    w->out->other += owned - (shape + src + root + ident);
}

void concolic_records_census(JSRuntime *rt, size_t (*block)(const void *p), ConcolicRecordBytes *out)
{
    ConcolicRecordWalk w = { out, block };

    memset(out, 0, sizeof *out);
    JS_RecordsOfClassEach(rt, JS_CLASS_CONCOLIC, block, concolic_record_visit, &w);
}


static int root_declared_row(const char *root);
static int root_declared_count(const char *root);
static int row_is_state(int row);
static int row_base(int row);
static int cobase_row(int row);
static char *base_read_ident(int row);

/* This path decided something of a value `recv`, of injection identity `of`, that it derived of a source an attack or the
   visit's state gives one text (`root`'s row): listed once under that source's read in filing order, as entries whose `tok`
   is `of`, `vid` is `recv`, `holds` whether an arm went against the visit's own (`against`), and `lo` and `hi` the two halves
   of the place it was first asked at (`site`, the call path's hash). Browser state is
   composed from them (compose_capture): a page reads a cookie as one piece of
   `document.cookie`, so what it asks is asked of the piece. A component of the address has them where nothing was asked of
   the read itself (concolic_path_asks). */
static void piece_file(const char *root, const char *recv, const char *of, int against, uint64_t site)
{
    int row = root && root_declared_count(root) == 1 ? root_declared_row(root) : -1, n;
    char *ident, *key;
    Cons *c;
    SubFacet *a;

    if (row < 0 || !recv || !of || !(row_is_state(row) || cobase_row(row_base(row)))) return;
    ident = base_read_ident(row_base(row));
    key = DOMAIN_KEY("pieces", ident);
    free(ident);
    c = cons_entry(key);
    free(key);
    for (n = 0; n < c->nsub; n++)
        if (!strcmp(c->sub[n].vid, recv)) { c->sub[n].holds |= against; return; }
    a = realloc(c->sub, (size_t)(n + 1) * sizeof *a);
    CHECK(a, "concolic: OOM recording a derived String's facet");
    c->sub = a;
    a[n] = (SubFacet){ .tok = reclaim_strdup(of), .holds = against, .vid = reclaim_strdup(recv),
                       .lo = (double)(uint32_t)(site >> 32), .hi = (double)(uint32_t)site };
    CHECK(a[n].tok && a[n].vid, "concolic: OOM recording a derived String's facet");
    c->nsub++;
}

/* The Strings piece_file listed under the state row `row`'s read, borrowed; `*n` 0 with NULL where none. */
static const SubFacet *pieces_filed(int row, int *n)
{
    char *ident = base_read_ident(row), *key = DOMAIN_KEY("pieces", ident);
    const Cons *c = cons_find(key);

    free(ident);
    free(key);
    *n = c ? c->nsub : 0;
    return *n ? c->sub : NULL;
}

/* The place piece_file filed `p` under. */
static uint64_t piece_site(const SubFacet *p) { return (uint64_t)p->lo << 32 | (uint64_t)p->hi; }

void concolic_pieces_asked(JSContext *ctx, JSValueConst cond, int against, int eq_holds)
{
    const Concolic *c = JS_GetConcolicRecord(cond);
    const char *of;
    uint64_t site = 0;
    int row;

    if (!c || !c->root) return;
    row = root_declared_count(c->root) == 1 ? row_base(root_declared_row(c->root)) : -1;
    if (!cobase_row(row)) return;
    (void)JS_RunningCallPathHash(ctx, &site);
    of = c->rel_op != REL_NONE     ? c->rel_subj
         : c->cmp_op != OPCMP_NONE ? c->cmp_subj
         : c->match_recv           ? c->match_recv
                                   : concolic_ident_c(cond);
    if (g_probed && of) input_probe_tested(g_probed, concolic_delivery_base(c->root), of, site);
    piece_file(c->root, of, c->match_recv ? c->match_of : CSRC(c), against, site);
    if (eq_holds && c->cmp_subj && c->cmp_tok) {
        char *key = DOMAIN_KEY("piece equals", c->cmp_subj);
        Cons *e = cons_entry(key);

        free(key);
        if (e->nsub) return;
        e->sub = reclaim_calloc(1, sizeof *e->sub);
        CHECK(e->sub, "concolic: OOM recording what a tested value equals");
        e->sub[0] = (SubFacet){ .tok = reclaim_strdup(c->cmp_tok), .holds = 1 };
        CHECK(e->sub[0].tok, "concolic: OOM recording what a tested value equals");
        e->nsub = 1;
    }
}

void concolic_state_asked(JSValueConst cond, int arm)
{
    const Concolic *c = JS_GetConcolicRecord(cond);
    int n = 0;

    if (c && c->match_recv && arm) piece_file(c->root, c->match_recv, c->match_of, 1, 0);
    if (c && c->search_recv) {
        const SubFacet *fs = sub_read(c->search_recv, &n);

        for (int i = 0; i < n; i++)
            if (fs[i].holds) { piece_file(c->root, c->search_recv, c->search_of, 1, 0); break; }
    }
}

void concolic_search_facet(JSValueConst cond, int arm)
{
    const Concolic *c = JS_GetConcolicRecord(cond);
    const char *subj;
    SearchRange *r;
    char *key;
    Cons *e;
    int moved = 1;

    if (!c || !c->search_recv) return;
    DCHECK(arm == 0 || arm == 1, "a search's range was narrowed by an arm that is neither taken nor not-taken");
    subj = c->rel_op != REL_NONE ? c->rel_subj : c->cmp_subj;
    if (!subj) return;   /* a comparison whose concrete side this engine could not spell */
    key = DOMAIN_KEY("srange", subj);
    e = cons_entry(key);
    free(key);
    if (!e->srange) {
        e->srange = reclaim_calloc(1, sizeof *e->srange);
        CHECK(e->srange, "concolic: OOM recording a search range");
        e->srange->lo = -1;               /* the output domain: -1, or an index */
        e->srange->hi = INFINITY;
    }
    r = e->srange;
    /* The branch's own fact over the index, an integer: an ordering by §7.2.12, a numeric equality by §7.2.14
       or §7.2.13 (a Number token compares numerically under both). */
    if (c->rel_op != REL_NONE) {
        double n = c->rel_num;

        switch (arm ? c->rel_op : rel_op_negate(c->rel_op)) {
        case REL_LT: r->hi = fmin(r->hi, ceil(n) - 1); break;
        case REL_LE: r->hi = fmin(r->hi, floor(n)); break;
        case REL_GT: r->lo = fmax(r->lo, floor(n) + 1); break;
        case REL_GE: r->lo = fmax(r->lo, ceil(n)); break;
        default: DFAIL("a search's ordering negated to no relation"); return;
        }
    } else if (c->cmp_op == OPCMP_EQ && c->cmp_kind == CONCOLIC_LIT_NUMBER) {
        double v = strtod(c->cmp_tok, NULL);

        if (arm) {
            r->lo = fmax(r->lo, v);
            r->hi = fmin(r->hi, v);
            if (v != floor(v)) r->hi = r->lo - 1;   /* no index equals a fraction */
        } else {
            double *g = realloc(r->ex, (size_t)(r->nex + 1) * sizeof *g);

            CHECK(g, "concolic: OOM recording a search range's exclusion");
            r->ex = g;
            r->ex[r->nex++] = v;
        }
    } else {
        return;
    }
    while (moved) {
        moved = 0;
        for (int i = 0; i < r->nex; i++) {
            if (r->ex[i] == r->lo) { r->lo++; moved = 1; }
            if (r->ex[i] == r->hi) { r->hi--; moved = 1; }
        }
    }
    /* The facet the set proves, by the search's own result: no -1 means the token occurs, at an index in the
       set, which lies at or after the search's start (at or before it for the last occurrence); only -1 means
       no occurrence lies there. An empty set is an arm no world takes, and files nothing. */
    if (r->lo > r->hi) return;
    if (r->lo >= 0) {
        double lo = c->search_last ? r->lo : fmax(r->lo, c->search_start);
        double hi = c->search_last ? fmin(r->hi, c->search_start) : r->hi;

        if (lo <= hi) sub_file(c->search_recv, c->search_tok, 1, c->search_last, c->search_start, lo, hi);
    } else if (r->hi <= -1) {
        sub_file(c->search_recv, c->search_tok, 0, c->search_last, c->search_start, -1, -1);
    }
}

/* File the program `prog` (`len` bytes) on `recv` as matching it (holds 1) or not (holds 0), once. One program
   asked through two methods (exec and test) is two decisions, so a path may hold it both ways, and the domain
   then admits no value. `of` and `name` as RxFacet states them, copied. */
static void rx_file(const char *recv, const uint8_t *prog, uint32_t len, int holds, const char *of,
                    const char *name)
{
    char *key = DOMAIN_KEY("substr", recv);
    Cons *c = cons_entry(key);
    RxFacet *a;

    free(key);
    for (int i = 0; i < c->nrx; i++)
        if (c->rx[i].holds == holds && c->rx[i].len == len && !memcmp(c->rx[i].prog, prog, len) &&
            !c->rx[i].of == !of && (!of || !strcmp(c->rx[i].of, of)) &&
            !c->rx[i].name == !name && (!name || !strcmp(c->rx[i].name, name)))
            return;
    a = realloc(c->rx, (size_t)(c->nrx + 1) * sizeof *a);
    CHECK(a, "concolic: OOM recording a program facet");
    c->rx = a;
    a[c->nrx].prog = reclaim_malloc(len);
    CHECK(a[c->nrx].prog, "concolic: OOM recording a program facet's program");
    memcpy(a[c->nrx].prog, prog, len);
    a[c->nrx].len = len;
    a[c->nrx].holds = (signed char)holds;
    a[c->nrx].of = of ? reclaim_strdup(of) : NULL;
    a[c->nrx].name = name ? reclaim_strdup(name) : NULL;
    CHECK((!of || a[c->nrx].of) && (!name || a[c->nrx].name), "concolic: OOM recording a program facet's subject");
    c->nrx++;
}

/* The program facets this flow filed on the receiver `recv` (rx_file), borrowed; `*n` 0 with NULL where none. */
static const RxFacet *rx_read(const char *recv, int *n)
{
    char *key = DOMAIN_KEY("substr", recv);
    const Cons *c = cons_find(key);

    free(key);
    *n = c ? c->nrx : 0;
    return *n ? c->rx : NULL;
}

void concolic_match_facet(JSValueConst cond, int arm)
{
    const Concolic *c = JS_GetConcolicRecord(cond);

    if (!c || !c->match_recv) return;
    DCHECK(arm == 0 || arm == 1, "a match's facet was filed for an arm that is neither taken nor not-taken");
    if (arm || !c->match_from_index) rx_file(c->match_recv, c->match_prog, c->match_prog_len, arm, NULL, c->match_name);
}

/* The occurrence `v` stands at: the first of `*tok` in `*recv`, plus `*off`. */
static int pos_of(const Concolic *c, const char **recv, const char **tok, double *off)
{
    if (!c) return 0;
    if (c->pos_recv) { *recv = c->pos_recv; *tok = c->pos_tok; *off = c->pos_off; return 1; }
    if (!c->search_recv || c->search_last || c->search_start != 0 || c->rel_op != REL_NONE ||
        c->cmp_op != OPCMP_NONE || c->br_key)
        return 0;   /* a comparison and its negation carry the search too (search_carry) */
    *recv = c->search_recv; *tok = c->search_tok; *off = 0;
    return 1;
}

/* `res` is `a + b`, or `a - b` where `minus`: one of them an occurrence and the other a Number the page wrote. */
static void pos_shift(JSValueConst res, JSValueConst a, JSValueConst b, int minus)
{
    const Concolic *ca = JS_GetConcolicRecord(a), *cb = JS_GetConcolicRecord(b);
    Concolic *r = JS_GetConcolicRecord(res);
    const char *recv, *tok;
    double off, by;
    JSValueConst k = ca ? b : a;

    if (!r || !ca == !cb || (minus && !ca) || !pos_of(ca ? ca : cb, &recv, &tok, &off)) return;
    if (JS_VALUE_GET_TAG(k) == JS_TAG_INT) by = JS_VALUE_GET_INT(k);
    else if (JS_TAG_IS_FLOAT64(JS_VALUE_GET_TAG(k))) by = JS_VALUE_GET_FLOAT64(k);
    else return;
    DCHECK(r->pos_recv == NULL, "a sum was given two occurrences");
    r->pos_recv = reclaim_strdup(recv);
    r->pos_tok = reclaim_strdup(tok);
    CHECK(r->pos_recv && r->pos_tok, "concolic: OOM recording an occurrence's offset");
    r->pos_off = minus ? off - by : off + by;
}

static void cut_record(Concolic *r, const char *recv, const char *tok, uint16_t stop, int list)
{
    DCHECK(r->cut_recv == NULL, "a String was recorded as two readings after a token");
    r->cut_recv = reclaim_strdup(recv);
    r->cut_tok = reclaim_strdup(tok);
    CHECK(r->cut_recv && r->cut_tok, "concolic: OOM recording what follows a token");
    r->cut_stop = stop;
    r->cut_list = (uint8_t)list;
}

/* `res`, a String empty exactly where the String `from` is, or the element 0 of the split `from`. */
static void cut_carry(JSValueConst res, JSValueConst from)
{
    Concolic *r = JS_GetConcolicRecord(res);
    const Concolic *c = JS_GetConcolicRecord(from);

    if (r && c && c->cut_recv) cut_record(r, c->cut_recv, c->cut_tok, c->cut_stop, 0);
}

/* A builtin call's `res` over the String `recv`: a slice, substring or substr from the end of an occurrence in it
   (to its own end, or to an index, which leaves the fact weaker and true), or a split of such a String by one
   ASCII unit.
   Named residual. Not covered: a reader that matches a pattern and takes a group (`/[?&]name=([^&]*)/`), and one that
   replaces before it decodes. Next diff builds: a group's text recorded as the program's own capture, and a
   replacement that keeps a String non-empty carried like a decode. Absence shows as: a candidate behind
   `param('x') || other` of such a reader taking the other arm. */
static void cut_call(JSContext *ctx, JSValueConst res, JSValueConst recv, int slices, int splits, int argc,
                     JSValueConst *argv)
{
    Concolic *r = JS_GetConcolicRecord(res);
    const Concolic *c = JS_GetConcolicRecord(recv);
    const char *of, *tok, *id = concolic_ident_c(recv);
    double off;

    if (!r || !c || argc < 1) return;
    if (slices && id && pos_of(JS_GetConcolicRecord(argv[0]), &of, &tok, &off) && !strcmp(of, id) &&
        off == concolic_utf8_units(tok, strlen(tok)))
        cut_record(r, of, tok, 0, 0);
    if (splits && c->cut_recv && !c->cut_list && c->cut_stop == 0 && JS_IsString(argv[0])) {
        size_t n;
        const char *sep = JS_ToCStringLen(ctx, &n, argv[0]);

        CHECK(sep != NULL, "concolic: OOM reading a split's separator");
        if (n == 1 && (unsigned char)sep[0] < 0x80 && sep[0])
            cut_record(r, c->cut_recv, c->cut_tok, (unsigned char)sep[0], 1);
        JS_FreeCString(ctx, sep);
    }
}

void concolic_cut_facet(JSContext *ctx, JSValueConst cond, int arm)
{
    const Concolic *c = JS_GetConcolicRecord(cond);
    ThreadWorkAnalysis span;
    char *pat, err[64];
    uint8_t *prog;
    size_t n, at = 0;
    int len;

    if (!c || !c->cut_recv || c->cut_list || arm != 1 || !CSRC(c)) return;
    n = strlen(c->cut_tok);
    pat = reclaim_malloc(4 * n + 16);
    CHECK(pat, "concolic: OOM spelling what follows a token");
    for (size_t i = 0; i < n; i++) {
        if ((unsigned char)c->cut_tok[i] >= 0x80) { free(pat); return; }   /* the domain spells ASCII tokens alone */
        at += (size_t)snprintf(pat + at, 5, "\\x%02x", (unsigned char)c->cut_tok[i]);
    }
    at += (size_t)(c->cut_stop ? snprintf(pat + at, 16, "[^\\x%02x]", c->cut_stop) : snprintf(pat + at, 16, "[^]"));
    thread_work_analysis_begin(&span);   /* the solver's own compile, no work of the path */
    prog = lre_compile(&len, err, sizeof err, pat, at, 0, ctx);
    thread_work_analysis_end(&span);
    CHECKF(prog != NULL, "concolic: the program of what follows a token did not compile: %s", err);
    rx_file(c->cut_recv, prog, (uint32_t)len, 1, CSRC(c), NULL);
    js_free(ctx, prog);
    free(pat);
}

/* JSConcolicHooks.match_program (quickjs.h states the contract): the program on `r`, filed by a branch over it
   (concolic_match_facet). A subject with no identity has no row to file under. */
static void concolic_match_program_hook(JSContext *ctx, JSValueConst r, JSValueConst subject, const uint8_t *bc,
                                        size_t len, int from_index)
{
    Concolic *c = JS_GetConcolicRecord(r);

    (void)ctx;
    DCHECK(c != NULL && concolic_is(subject) && bc && len > 0 && len <= UINT32_MAX,
           "a match's program was stated on a value that is not an unknown, over a subject that is not one, or "
           "with no program");
    DCHECK(c->match_recv == NULL, "a match result was given a second program");
    c->match_recv = domain_subject(subject);
    if (!c->match_recv) return;
    c->match_name = reclaim_strdup(c->shape);
    c->match_of = src_copy(subject);
    c->match_prog = reclaim_malloc(len);
    CHECK(c->match_prog && c->match_name, "concolic: OOM recording a match's program");
    memcpy(c->match_prog, bc, len);
    c->match_prog_len = (uint32_t)len;
    c->match_from_index = (uint8_t)!!from_index;
}

/* The whose-mask of an operand: the one in-file read, spelled once because every derivation that threads a root
   threads this beside it. Zero for a non-concolic, like concolic_root_c's NULL: a concrete operand contributes
   no root, so a union over a mixed operand list needs no per-operand guard. */
static unsigned root_whose_of(JSValueConst v)
{
    const Concolic *c = JS_GetConcolicRecord(v);
    return c ? c->root_whose : 0u;
}

/* The mask for a derivation whose root fell back to its own shape. Four derivations below spell their root as
   `root ? root : shape`: no operand carried a provenance, so the value is its own root, concolic_alloc's pair
   assert requires a nonzero mask, and the operands' union is empty. UNSTATED is the true answer there: nothing
   has stated whose this unknown is (the structured-clone rebuild gives the same answer for the same reason). */
static unsigned root_whose_or_unstated(unsigned m)
{
    return m ? m : (1u << CONCOLIC_WHOSE_UNSTATED);
}

/* ---- the affine facet (ConcolicAffine) ---------------------------------------------------------------------- */

/* A term is at most 2^32 in magnitude: it is minted from a Web IDL `long` (2^31) less an integer the mint asserts
   is within 2^31, or it is a String's length (below 2^30). A form whose bound exceeds 2^53 leaves the integers a
   double holds exactly. */
#define AFF_TERM_MAX  4294967296.0
#define AFF_EXACT_MAX 9007199254740992.0

static void aff_free(ConcolicAffine *a)
{
    int i;

    if (!a) return;
    for (i = 0; i < a->n; i++) { free(a->term[i]); free(a->disp[i]); }
    free(a->term);
    free(a->disp);
    free(a->k);
    free(a->lo);
    free(a);
}

/* A form with room for `n` terms and none filed. */
static ConcolicAffine *aff_new(int n)
{
    ConcolicAffine *a = reclaim_calloc(1, sizeof *a);

    CHECK(a, "concolic: OOM recording an affine form");
    a->term = reclaim_malloc((size_t)(n + 1) * sizeof *a->term);
    a->disp = reclaim_malloc((size_t)(n + 1) * sizeof *a->disp);
    a->k = reclaim_malloc((size_t)(n + 1) * sizeof *a->k);
    a->lo = reclaim_malloc((size_t)(n + 1) * sizeof *a->lo);
    CHECK(a->term && a->disp && a->k && a->lo, "concolic: OOM recording an affine form's terms");
    return a;
}

/* Files the next term of `a`, its strings copied. */
static void aff_term_push(ConcolicAffine *a, const char *term, const char *disp, double k, double lo)
{
    DCHECK(term != NULL && disp != NULL && k != 0.0 && lo >= -AFF_TERM_MAX && lo == trunc(lo),
           "an affine term was filed with no name or display, a zero coefficient, or a least value that is no integer "
           "of its range");
    a->term[a->n] = reclaim_strdup(term);
    a->disp[a->n] = reclaim_strdup(disp);
    CHECK(a->term[a->n] && a->disp[a->n], "concolic: OOM copying an affine term");
    a->k[a->n] = k;
    a->lo[a->n++] = lo;
}

/* The form `T + c` of one term. */
static ConcolicAffine *aff_unit(const char *term, const char *disp, double lo, double c)
{
    ConcolicAffine *a = aff_new(1);

    aff_term_push(a, term, disp, 1.0, lo);
    a->c = c;
    return a;
}

/* The display of a form that is one term and a constant, `T`, `T+c` or `T-c`: heap string the caller owns, or NULL for
   any other form. */
static char *aff_shape(const ConcolicAffine *a)
{
    if (a->n != 1 || a->k[0] != 1.0) return NULL;
    if (a->c == 0.0) return shapef("%s", a->disp[0]);
    return shapef("%s%c%.17g", a->disp[0], a->c < 0.0 ? '-' : '+', fabs(a->c));
}

static const ConcolicAffine *aff_of(JSValueConst v)
{
    const Concolic *c = JS_GetConcolicRecord(v);

    return c ? c->aff : NULL;
}

/* One operand of an affine combination: a value carrying the facet, or a concrete Number that is an integer
   the bound admits. Anything else (a String, a concolic with no facet, a fraction) has no affine form.
   No value with a form is ever -0, which is what makes a cancelled form exactly `c`: §6.1.6.1.7 Number::add
   gives -0 only for two -0 operands and Number::subtract only for -0 less +0. So -0 is no operand here, and
   the operators that turn +0 into -0 (negation, a product by a negative number) leave no form. */
typedef struct { const ConcolicAffine *form; double c; } AffOperand;

static int aff_operand(JSContext *ctx, JSValueConst v, AffOperand *o)
{
    double d = 0.0;

    o->form = NULL;
    o->c = 0.0;
    if (concolic_is(v)) return (o->form = aff_of(v)) != NULL;
    if (!JS_IsNumber(v) || JS_ToFloat64(ctx, &d, v) != 0) return 0;
    if (!isfinite(d) || d != trunc(d) || fabs(d) > AFF_EXACT_MAX || (d == 0.0 && signbit(d))) return 0;
    o->c = d;
    return 1;
}

/* `ka·a + kb·b`, both integers. Returns 1 with `*out` set to the new form, 0 with `*out` NULL and `*konst` set
   when every term cancels, and -1 when the result leaves the bound. The term lists are sorted, so this is a
   merge. */
static int aff_lin(const AffOperand *a, double ka, const AffOperand *b, double kb, ConcolicAffine **out,
                   double *konst)
{
    int na = a->form ? a->form->n : 0, nb = b->form ? b->form->n : 0, i = 0, j = 0;
    double c = ka * (a->form ? a->form->c : a->c) + kb * (b->form ? b->form->c : b->c), bound;
    ConcolicAffine *r;

    DCHECK(ka == trunc(ka) && kb == trunc(kb), "an affine combination was asked for a fractional coefficient");
    *out = NULL;
    *konst = 0.0;
    bound = fabs(c);
    r = aff_new(na + nb);
    while (i < na || j < nb) {
        int cmp = i >= na ? 1 : j >= nb ? -1 : strcmp(a->form->term[i], b->form->term[j]);
        const ConcolicAffine *of = cmp <= 0 ? a->form : b->form;
        const int at = cmp <= 0 ? i : j;
        double k = (cmp <= 0 ? ka * a->form->k[i++] : 0.0) + (cmp >= 0 ? kb * b->form->k[j++] : 0.0);

        if (k == 0.0) continue;
        aff_term_push(r, of->term[at], of->disp[at], k, of->lo[at]);
        bound += fabs(k) * AFF_TERM_MAX;
    }
    r->c = c;
    if (bound > AFF_EXACT_MAX) { aff_free(r); return -1; }
    if (r->n == 0) { aff_free(r); *konst = c; return 0; }
    *out = r;
    return 1;
}

/* The identity of a value with a form: the form itself, so two derivations of one function name one value.
   Heap string the caller owns. */
static char *aff_ident(const ConcolicAffine *a)
{
    const char **f = reclaim_malloc((size_t)(2 * a->n + 1) * sizeof *f);
    char **owned = reclaim_malloc((size_t)(a->n + 1) * sizeof *owned);
    char *id;
    int i;

    CHECK(f && owned, "concolic: OOM naming an affine form");
    owned[a->n] = shapef("%.17g", a->c);
    f[0] = owned[a->n];
    for (i = 0; i < a->n; i++) {
        owned[i] = shapef("%.17g", a->k[i]);
        f[1 + 2 * i] = a->term[i];
        f[2 + 2 * i] = owned[i];
    }
    id = concolic_ident_compose("aff", f, 2 * a->n + 1);
    for (i = 0; i <= a->n; i++) free(owned[i]);
    free(owned);
    free(f);
    return id;
}

/* Hang `a` on `v`'s record, consumed. `v` may be a plain value — a candidate re-fire delivers one — and the form
   is then dropped with nothing to describe. */
static void aff_attach(JSValueConst v, ConcolicAffine *a)
{
    Concolic *c = JS_GetConcolicRecord(v);

    if (!c) { aff_free(a); return; }
    DCHECK(c->aff == NULL, "an affine form was attached twice to one value — the facet is written at the mint");
    c->aff = a;
}

/* The affine term naming the length of the String `s`: §6.1.4's count of its code units, one integer per value,
   so it is keyed by the value's identity. A length is below 2^30 here (JS_STRING_LEN_MAX), inside AFF_TERM_MAX.
   NULL where `s` has no identity. Owned. */
static char *string_length_term(JSValueConst s)
{
    const char *f[1];

    f[0] = concolic_ident_c(s);
    return f[0] ? concolic_ident_compose("String length", f, 1) : NULL;
}

/* The form `1·length(s)` for the length read `r` of the unknown String `s`, attached to `r`. */
static void string_length_attach(JSValueConst r, JSValueConst s)
{
    char *term = string_length_term(s);

    if (!term) return;
    aff_attach(r, aff_unit(term, concolic_shape_c(r) ? concolic_shape_c(r) : "{}", 0.0, 0.0));
    free(term);
}

/* The form of `r`, the `length` read of an Array exotic object: §10.4.2 keeps it an integer below 2^32 in every world.
   The Array can change between two reads, so the term is this read's own value and not the Array's.
   Named residual. Not covered: a split by a separator that is not empty returns at least one element. Next diff builds:
   that least length, kept until a write to the Array. Absence shows as: a world where such a split was empty. */
static void array_length_attach(JSValueConst r)
{
    const char *f[1] = { concolic_ident_c(r) };
    char *term;

    if (!f[0]) return;
    term = concolic_ident_compose("Array length", f, 1);
    aff_attach(r, aff_unit(term, concolic_shape_c(r) ? concolic_shape_c(r) : "{}", 0.0, 0.0));
    free(term);
}

static unsigned cty_of_operand(JSValueConst v);
static uint32_t example_units(JSContext *ctx, JSValueConst ex);
/* JSConcolicHooks.string_length_reached: `s` is a String in every world and `v`'s form is `1·length(s) + c` with
   `c >= 0`. The examples, where both are held, agree. */
int concolic_string_length_reached(JSContext *ctx, JSValueConst v, JSValueConst s)
{
    AffOperand o;
    char *term;
    int r;

    if (!concolic_is(s) || cty_of_operand(s) != CTY_STRING) return 0;
    if (!aff_operand(ctx, v, &o) || !o.form || o.form->n != 1 || o.form->k[0] != 1.0 || o.form->c < 0.0)
        return 0;
    term = string_length_term(s);
    r = term && !strcmp(term, o.form->term[0]);
    free(term);
#if APICLIENT_DEV
    APICLIENT_UNPRICED_BLOCK
    if (r && concolic_example_present(s) && concolic_example_present(v)) {
        JSValue se = concolic_example(ctx, s), ve = concolic_example(ctx, v);
        double d = -1.0;

        DCHECKF(!JS_IsString(se) || !JS_IsNumber(ve) ||
                (JS_ToFloat64(ctx, &d, ve) == 0 && d >= (double)example_units(ctx, se)),
                "a value whose form reaches a String's own length has the example %.17g, short of the String's "
                "example's length", d);
        JS_FreeValue(ctx, se);
        JS_FreeValue(ctx, ve);
    }
#endif
    return r;
}

/* The concrete Number a cancelled form stands for. `example`, when the operands carried one, is the real
   operation the engine ran, and it must be that constant: the operands' forms say so for every world. */
static JSValue aff_constant(JSContext *ctx, double konst, JSValueConst example, const char *op)
{
    double ex = 0.0;

    if (!JS_IsUndefined(example)) {
        int ok = JS_ToFloat64(ctx, &ex, example) == 0;

        DCHECKF(ok && ex == konst,
                "the operands of `%s` carry affine forms whose terms cancel to %.17g, and the operation run on "
                "their examples gave %.17g — one operand's form is not the function its example was computed by",
                op, konst, ex);
    }
    return JS_NewInt64(ctx, (int64_t)konst);
}

/* Mark that this value's `src` names this value (`src_self`). Called only from the two mints that read a pin
   under `src`: a source read (through concolic_derived) and a member read (through concolic_alloc). A function
   because a candidate re-fire makes the mint return the attacker's bytes from concolic_deliver, not a concolic,
   and then there is no record to stamp. */
static void pin_src_names_self(JSValueConst v) {
    Concolic *c = JS_GetConcolicRecord(v);
    if (!c) return;   /* a candidate re-fire delivered a plain value here — there is no record to stamp */
    /* A source with no provenance is a real state, so this is a guard: concolic_new keeps such a source without
       an identity, and its pin arm spells the same case. With no key there is no determination to read back,
       so the flag stays 0. */
    if (!CSRC(c)) return;
    c->src_self = 1;
    c->src_own = 1;
#if APICLIENT_DEV
    if (c->ty) APICLIENT_UNPRICED_BLOCK { mint_examples_note_types(CSRC(c), c->ty, __FILE__, __LINE__); }
#endif
}

/* An equality's statement of whether its subject owns `src`, written once at the two equality mints. */
static void pred_set_src_own(JSValueConst pred, int own) {
    Concolic *c = JS_GetConcolicRecord(pred);

    DCHECK(c != NULL && c->cmp_op != OPCMP_NONE && c->cmp_src_own == -1 && (own == 0 || own == 1),
           "a subject's ownership of `src` was stated on something that is not a fresh equality result, or "
           "stated twice, or stated as neither");
    c->cmp_src_own = (signed char)own;
}

/* An equality's statement of the types its subject's mint fixes, written once at the two equality mints. */
static void pred_set_subject_types(JSValueConst pred, unsigned types) {
    Concolic *c = JS_GetConcolicRecord(pred);

    DCHECK(c != NULL && c->cmp_op != OPCMP_NONE && c->cmp_subj_types == 0 && types != 0,
           "a subject's type set was stated on something that is not a fresh equality result, or stated twice, "
           "or stated empty");
    c->cmp_subj_types = (unsigned short)types;
}

/* See concolic.h. Concretize-on-pin names the value the equality compared and nothing it was derived from:
   `'x-' + t === 'x-dark'` determines the concatenation, and writing `x-dark` under `t`'s `src` would make every
   later read of `t` answer bytes `t` never held. So only a subject that owns `src` is pinned there. A derived
   subject's equality pins nothing (its arm is the branch decision decide.c records, and an assumption the
   witness states); the demand on the root is made either way. */
void concolic_entail(JSValueConst eq)
{
    const char *f[1] = { concolic_branch_ident_c(eq) };
    char *key;
    int had, pinned;

    DCHECK(concolic_is(eq) && f[0] != NULL && !concolic_branch_neg(eq),
           "an entailed equality is not a predicate this engine can key, or is a negation");
    key = concolic_ident_compose("branch", f, 1);
    CHECK(key, "concolic: OOM composing an entailed equality's branch key");
    had = concolic_branch_decided(key);
    DCHECK(had != 0, "an equality this flow's own predicates entail was decided false on this flow's path");
    if (had == 1) { free(key); return; }                     /* already filed on this flow's path */
    concolic_constrain_branch(key, 1, 0);
    free(key);
    pinned = concolic_pin(eq);
    DCHECK(pinned, "an entailed equality pinned nothing: its subject is a derivation, not a value with a source");
    (void)pinned;
}

void concolic_pin_note_assumed(JSValueConst cmp) {
    const Concolic *c = JS_GetConcolicRecord(cmp);
    Cons *e;

    DCHECK(c != NULL && CSRC(c) != NULL && c->cmp_src_own == 1,
           "an assumed pin was noted off a comparison that pinned no source of its own — decide.c notes one only "
           "where concolic_pin wrote a value");
    e = cons_entry(CSRC(c));
    DCHECK(e->val != NULL, "an assumed pin was noted under a source that holds no pin value");
    e->val_assumed = 1;
}

int concolic_pin(JSValueConst cmp) {
    const Concolic *c = JS_GetConcolicRecord(cmp);

    DCHECK(c != NULL && c->cmp_op != OPCMP_NONE && c->cmp_tok != NULL && CSRC(c) != NULL,
           "an equality's holding arm was pinned off a value that records no equality with a token and a "
           "provenance — decide.c pins only where concolic_cmp answered all three");
    DCHECK(c->cmp_src_own == 0 || c->cmp_src_own == 1,
           "an equality reached the pin without stating whether its subject is the value its `src` names — the "
           "two equality mints state it, so this result came through a third, and its pin would be filed "
           "under a source the subject may only have been derived from");
    return concolic_pin_store(c->cmp_src_own ? CSRC(c) : NULL, c->root, (ConcolicLit)c->cmp_kind, c->cmp_tok,
                              (JSConcolicEqOp)c->cmp_algo);
}

/* Whether a Number or a BigInt could spell `s` under §6.1.6.1.20 Number::toString ( x, radix ) or
   §6.1.6.2.21 BigInt::toString ( x, radix ) with radix 10: digits, a sign, a point and an exponent, or one of
   the two non-finite names. A wider test only refuses more pins. */
static int tostring_numeric_spelling(const char *s)
{
    size_t i;

    if (strcmp(s, "NaN") == 0 || strcmp(s, "Infinity") == 0 || strcmp(s, "-Infinity") == 0) return 1;
    if (s[0] == '\0') return 0;
    for (i = 0; s[i] != '\0'; i++)
        if (!strchr("0123456789.-+e", s[i])) return 0;
    return 1;
}

static unsigned tyf_of_cty(unsigned ty);

int concolic_pin_tostring(JSValueConst v, const char *s)
{
    const Concolic *c = JS_GetConcolicRecord(v);
    Cons *e;
    unsigned ty;
    int pinned;

    DCHECK(c != NULL && c->ident != NULL && s != NULL,
           "a ToString determination was asked of a value that is not unknown input, of one this engine cannot "
           "name, or of no spelling — the attribute seam forks only on a value with an identity");
    e = cons_entry(c->ident);
    DCHECKF(e->tostr == NULL || strcmp(e->tostr, s) == 0,
            "a holding ToString test determined `%s` for a value this flow already determined to be `%s` — the "
            "attribute seam reads the determination before it forks, so a second test over these bytes is "
            "decided and never asks", s, e->tostr);
    if (e->tostr == NULL) {
        e->tostr = reclaim_strdup(s);
        CHECK(e->tostr, "concolic: OOM recording a ToString determination");
    }
    /* `e` is dead from here: concolic_pin_store may grow the head by realloc. */
    if (!c->src_self || !CSRC(c)) return 0;
    ty = tyf_of_cty(c->ty) & concolic_types(CSRC(c));
    if (ty & (CONCOLIC_TYF_OBJECT | CONCOLIC_TYF_FUNCTION)) return 0;
    if ((ty & CONCOLIC_TYF_NULL) && strcmp(s, "null") == 0) return 0;
    if ((ty & CONCOLIC_TYF_UNDEFINED) && strcmp(s, "undefined") == 0) return 0;
    if ((ty & CONCOLIC_TYF_BOOLEAN) && (strcmp(s, "true") == 0 || strcmp(s, "false") == 0)) return 0;
    if ((ty & (CONCOLIC_TYF_NUMBER | CONCOLIC_TYF_BIGINT)) && tostring_numeric_spelling(s)) return 0;
    if (!(ty & CONCOLIC_TYF_STRING)) return 0;
    pinned = concolic_pin_store(CSRC(c), c->root, CONCOLIC_LIT_STRING, s, JS_CONCOLIC_EQ_STRICT);
    DCHECK(pinned, "a String pin under a strict equality was refused, and the store refuses only a BigInt, an "
                   "unspelled kind or a loose equality");
    return pinned;
}

/* The bytes this flow has proved this value holds (concolic.h says who may read it and why it answers bytes
   where the in-file reads answer a JSValue). */
const char *concolic_pin_bytes(JSValueConst v) {
    Concolic *c = JS_GetConcolicRecord(v);
    const Cons *e;

    if (!c) return NULL;
    /* The source's pin is read only where the value's own `src` names it, and that precondition is checked, not
       asserted: a derived value is ordinary page code (`el.setAttribute('t', 'x-' + cfg.theme)` carries
       `cfg.theme`'s `src`), so its pin is its operand's and answers nothing here. */
    if (c->src_self && CSRC(c)) {
        e = cons_find(CSRC(c));
        if (e && e->val) return e->val;
    }
    /* What any value with an identity can have instead: its ToString, determined by a holding test over it. */
    e = c->ident ? cons_find(c->ident) : NULL;
    /* Both answers are borrowed from the constraint entry, which bounds how long they may be held: only
       concolic_pin, concolic_clear_pins and concolic_pins_resume replace or release one (a write, a fresh flow,
       a context switch), none of which happens inside a caller that runs no page code and reaches no rest
       point. A caller keeping one longer copies it. */
    return e ? e->tostr : NULL;
}

/* The same question asked of a source path rather than a value (concolic.h says which to reach for). The same
   lookup and test as `pin_of`, spelled once so a caller outside this file gets the mint's answer. */
int concolic_src_pin(const char *src, ConcolicLit *kind, const char **val) {
    const Cons *e = src ? cons_find(src) : NULL;

    if (!e || !e->val) return 0;
    *kind = (ConcolicLit)e->valkind;
    *val = e->val;
    return 1;
}

int concolic_src_pinned(const char *src) {
    const Cons *e;

    if (!src) return 0;
    e = cons_find(src);
    return (e && e->val) ? 1 : 0;
}
/* One entry of an enumeration over the constraint (concolic.h's concolic_truths_each). `e` is entry `i` of the segment whose index is `hash`; the head is one such
   segment. The visible copy of a key is the one cons_find answers, so a shadowed entry is skipped and its
   key is visited where the nearer copy stands. Asserts the store's invariants on every entry it reads. */
typedef void (*ConsVisit)(const Cons *e, void *ud);
static void cons_each_entry(const Cons *seg, int i, const int *hash, int cap, ConsVisit visit, void *ud) {
    const Cons *e = &seg[i];
    const Cons *seen;

    DCHECK(e->key != NULL, "a constraint entry holds no key — cons_entry writes the key before anything else");
    DCHECKF(cons_index_find(seg, hash, cap, e->key, cons_hash(e->key)) == i,
            "the constraint key `%s` is not the entry its own segment's index answers — a key held twice in one "
            "segment is two facts about one value, and a lookup answers whichever the probe reaches first",
            e->key);
    DCHECKF(!e->val == (e->valkind == (signed char)CONCOLIC_LIT_NONE),
            "the pin under `%s` and its kind disagree about whether a value is pinned — concolic_pin writes the "
            "two together and cons_entry copies them up together", e->key);
    DCHECKF(e->valkind != (signed char)CONCOLIC_LIT_BIGINT,
            "the store holds a BigInt pin under `%s`, a kind concolic_pin refuses because pin_mint cannot mint "
            "it back", e->key);
    DCHECK(!e->val || g_pin_any, "a pin is stored while the flow's pin latch says its path never pinned one");
    DCHECKF(!e->adec == (e->adec_what == (signed char)CONCOLIC_DECISION_NONE),
            "the assumed decision under `%s` and its kind disagree about whether one is recorded — the note "
            "writes both", e->key);
    DCHECKF(!e->adec == !e->adec_over && e->adec_over < 1u << CONCOLIC_OVER_COUNT,
            "the assumed decision under `%s` and the population it is over disagree about whether one is recorded, "
            "or the population is none of concolic.h's — the note writes both", e->key);
    DCHECKF(e->adec_what != (signed char)CONCOLIC_DECISION_BRANCH ||
            ((e->adec_arm == 0 || e->adec_arm == 1) && (e->adec_neg == 0 || e->adec_neg == 1) &&
             e->truth == e->adec_arm),
            "the assumed branch under `%s` states an arm the constraint's own truth for that key does not — "
            "decide_arm records the truth before the note, and nothing rewrites either", e->key);
    DCHECKF(e->adec_what != (signed char)CONCOLIC_DECISION_OUTCOME || (e->adec_arm >= 0 && e->truth == 1),
            "the assumed outcome under `%s` names a completion its key's settled truth denies — outcome_settle "
            "records truth 1 under the completion's key before the note", e->key);
    seen = cons_find(e->key);
    if (seen != e) {
        DCHECKF(!e->val || (seen && seen->val),
                "a nearer copy of `%s` dropped the pin the entry under it holds — cons_entry's copy-up carries "
                "the value, and nothing clears one", e->key);
        DCHECKF(!e->adec || (seen && seen->adec),
                "a nearer copy of `%s` dropped the assumed decision the entry under it holds", e->key);
        DCHECKF(!e->tostr || (seen && seen->tostr && strcmp(seen->tostr, e->tostr) == 0),
                "a nearer copy of `%s` dropped or changed the ToString determination the entry under it holds — "
                "cons_entry's copy-up carries it and concolic_pin_tostring never rewrites one", e->key);
        return;
    }
    visit(e, ud);
}

static void cons_each(ConsVisit visit, void *ud) {
    const ConsSeg *s;
    int i;
    BookSpan span;

    BOOK_BEGIN(&span, BOOK_CONS_EACH);
    BOOK_UNITS(&span, g_pins_n);
    for (i = 0; i < g_pins_n; i++) cons_each_entry(g_pins, i, g_pins_hash, g_pins_hash_cap, visit, ud);
    for (s = g_pins_base; s; s = s->base) {
        BOOK_UNITS(&span, s->n);
        for (i = 0; i < s->n; i++) cons_each_entry(s->e, i, s->hash, s->hash_cap, visit, ud);
    }
    BOOK_END(&span);
}

/* The witnessed entries of `e` (`n` of them at the indices `wit` lists) added to `set`, which is taken and whose
   successor is answered. A nearer segment's are added after a farther one's, so a pin a nearer copy rewrote
   replaces the one under it, as the nearest copy answers a lookup; an assumed decision is never rewritten. */
static WitSet *cons_wit_set_add(WitSet *set, const Cons *e, const int *wit, int n, long *visited) {
    for (int j = 0; j < n; j++) {
        const Cons *c = &e[wit[j]];
        WitSet *nx;

        DCHECKF(cons_witnessed(c), "the constraint entry `%s` is listed as witnessed and carries no pin, "
                "assumed decision or proposal", c->key);
        /* A proposal is the example this path chose for the source, so it is stated as that source's pin on an
           arm no example confirmed; a pin the path took over the same source supersedes it. */
        if (c->val || c->prop_chose) {
            nx = c->val ? wit_set_with(set, WIT_PIN, c->key, c->val, (ConcolicLit)c->valkind, 0, c->val_assumed, 0)
                        : wit_set_with(set, WIT_PIN, c->key, c->prop_chose, CONCOLIC_LIT_STRING, 0, 1, 0);
            wit_set_unref(set);
            set = nx;
        }
        if (c->adec && (c->adec_over & ~(unsigned)CONCOLIC_OVER_WORLD)) {
            int branch = c->adec_what == (signed char)CONCOLIC_DECISION_BRANCH;

            DCHECKF(branch || c->adec_what == (signed char)CONCOLIC_DECISION_OUTCOME,
                    "the assumed decision under `%s` is neither a branch nor an outcome", c->key);
            nx = wit_set_with(set, branch ? WIT_BRANCH : WIT_OUTCOME, c->adec, NULL, CONCOLIC_LIT_NONE,
                              branch ? (c->adec_arm ^ c->adec_neg) : c->adec_arm, 0, c->adec_over);
            wit_set_unref(set);
            set = nx;
        }
    }
    *visited += n;
    return set;
}

/* See concolic.h. The segments from the top down to the first that holds its set are given theirs bottom up, so
   each segment's entries are added once however many witnesses its flows file; the head's are added per call. */
WitSet *concolic_witness_set(long *visited) {
    ConsSeg **todo = NULL, *s;
    int n = 0, cap = 0;
    WitSet *set;
    BookSpan span;

    *visited = 0;
    BOOK_BEGIN(&span, BOOK_CONS_WIT);
    for (s = g_pins_base ? g_pins_base->wit_at : NULL; s && !s->wit_set; s = s->base ? s->base->wit_at : NULL) {
        DCHECK(s->out == 0 && s->reach > 0 && s->wit_n > 0,
               "the running flow's witnessed segment has no entries here, no holder, or no witnessed entry");
        if (n == cap) {
            ConsSeg **grown;

            cap = cap ? 2 * cap : 16;
            grown = reclaim_realloc(todo, (size_t)cap * sizeof *grown);
            CHECK(grown, "concolic: OOM listing the segments a witness is built over");
            todo = grown;
        }
        todo[n++] = s;
    }
    set = wit_set_ref(s ? s->wit_set : NULL);
    while (n > 0) {
        s = todo[--n];
        set = cons_wit_set_add(set, s->e, s->wit, s->wit_n, visited);
        s->wit_set = wit_set_ref(set);
    }
    free(todo);
    set = cons_wit_set_add(set, g_pins, g_pins_wit, g_pins_wit_n, visited);
    BOOK_UNITS(&span, *visited);
    BOOK_END(&span);
    return set;
}

typedef struct { ConcolicTruthVisit visit; void *ud; } TruthsEach;
static void truths_each_one(const Cons *e, void *ud) {
    const TruthsEach *t = ud;
    if (e->truth >= 0) t->visit(e->key, e->truth, e->truth_seen, t->ud);
}

void concolic_truths_each(ConcolicTruthVisit visit, void *ud) {
    TruthsEach t;

    DCHECK(visit != NULL, "the decided truths were enumerated with no visitor");
    t.visit = visit; t.ud = ud;
    cons_each(truths_each_one, &t);
}

const char *concolic_over_word(int bit) {
    static const char *const word[] = {
#define CONCOLIC_OVER_WORD(id, w) w,
        CONCOLIC_DECISION_OVER(CONCOLIC_OVER_WORD)
#undef CONCOLIC_OVER_WORD
    };

    CHECK(bit >= 0 && bit < CONCOLIC_OVER_COUNT, "concolic: a decision's population bit is none of concolic.h's");
    return word[bit];
}

static const char *const COND_KIND[] = { "held-arm", "unread-arm", "input-arm", "request-failed", "request-answered" };
static signed char cond_kind_index(const char *open)
{
    if (!open) return 0;
    for (size_t i = 0; i < sizeof COND_KIND / sizeof *COND_KIND; i++)
        if (!strcmp(COND_KIND[i], open)) return (signed char)(i + 1);
    DFAILF("`%s` is no condition a proof states (concolic_conditions_each)", open);
    return 2;
}

void concolic_note_assumed_branch(const char *key, const char *shape, int arm, int neg, unsigned over,
                                  const char *open) {
    Cons *c;
    int listed;

    DCHECK(key != NULL && shape != NULL, "an assumed branch was noted with no key or no spelling");
    DCHECK((arm == 0 || arm == 1) && (neg == 0 || neg == 1), "an assumed branch was noted with no arm");
    DCHECKF(over != 0 && over < 1u << CONCOLIC_OVER_COUNT,
            "an assumed branch under `%s` was noted over no population an assumption is about (%u)", key, over);
    c = cons_entry(key);
    DCHECKF(c->truth == arm,
            "an assumed branch was noted under `%s` for an arm the constraint does not hold — decide_arm records "
            "the arm before decide_branch notes it", key);
    if (c->adec) {
        DCHECKF(c->adec_what == (signed char)CONCOLIC_DECISION_BRANCH && c->adec_arm == arm,
                "a branch noted assumed under `%s` was noted again for a different decision", key);
        return;   /* `if (p)` and `if (!p)` are one decision; the first spelling states it */
    }
    listed = cons_witnessed(c) || !(over & ~(unsigned)CONCOLIC_OVER_WORLD);
    if (!listed) cons_head_wit_reserve();
    c->adec = reclaim_strdup(shape);
    CHECK(c->adec, "concolic: OOM recording an assumed decision");
    c->adec_over = (unsigned char)over;   /* what the witness list below reads */
    if (!listed) cons_head_wit_insert((int)(c - g_pins));
    c->adec_what = (signed char)CONCOLIC_DECISION_BRANCH;
    c->adec_arm = arm;
    c->adec_neg = (signed char)neg;
    c->adec_open = cond_kind_index(open);
}

void concolic_note_assumed_outcome(const char *key, const char *op, const char *operand_shape, int completion,
                                   unsigned over, const char *open) {
    Cons *c;
    char *spelled;
    int listed;

    DCHECK(key != NULL && op != NULL, "an assumed outcome was noted with no key or no operation");
    DCHECK(completion >= 0, "an assumed outcome was noted with no completion");
    DCHECKF(over != 0 && over < 1u << CONCOLIC_OVER_COUNT,
            "an assumed outcome under `%s` was noted over no population an assumption is about (%u)", key, over);
    /* Spelled before the entry is taken: shape_cat allocates through reclaim, and cons_entry's result is dead
       across anything that may grow the head. */
    spelled = shape_cat(op, "(", operand_shape ? operand_shape : "{}", ")");
    c = cons_entry(key);
    DCHECKF(c->truth == 1,
            "an assumed outcome was noted under `%s`, a completion the constraint has not settled — outcome_settle "
            "runs before the note", key);
    if (c->adec) {
        DCHECKF(c->adec_what == (signed char)CONCOLIC_DECISION_OUTCOME && c->adec_arm == completion,
                "an outcome noted assumed under `%s` was noted again for a different completion", key);
        free(spelled);
        return;
    }
    listed = cons_witnessed(c) || !(over & ~(unsigned)CONCOLIC_OVER_WORLD);
    if (!listed) cons_head_wit_reserve();
    c->adec = spelled;
    c->adec_over = (unsigned char)over;
    if (!listed) cons_head_wit_insert((int)(c - g_pins));
    c->adec_what = (signed char)CONCOLIC_DECISION_OUTCOME;
    c->adec_arm = completion;
    c->adec_neg = 0;
    c->adec_open = cond_kind_index(open);
}

void concolic_note_unsent(const char *request, int answered)
{
    const char *f[1] = { request };
    char *key = concolic_ident_compose("unsent", f, 1);
    Cons *c;

    DCHECK(request && *request && (answered == 0 || answered == 1), "an unsent request was noted with no request or outcome");
    CHECK(key, "concolic: OOM naming an unsent request");
    c = cons_entry(key);
    free(key);
    if (c->adec) return;   /* the same request, unsent again */
    c->adec = reclaim_strdup(request);
    CHECK(c->adec, "concolic: OOM recording an unsent request");
    c->adec_what = (signed char)CONCOLIC_DECISION_REQUEST;
    c->adec_arm = answered;
    c->adec_neg = 0;
    c->adec_over = (unsigned char)CONCOLIC_OVER_WORLD;
    c->adec_open = cond_kind_index(answered ? "request-answered" : "request-failed");
}

/* @S candidate injection: during a verification re-run, every read of the source g_cand_at returns
   g_cand_bytes instead of a concolic, so the real code builds the exploit and it fires. g_cand_src and
   g_cand_payload are the search's identity and breakout as the running flow carries them; concolic_set_candidate
   derives the other two from the search's root. */
static char *g_cand_src = NULL, *g_cand_payload = NULL, *g_cand_at = NULL, *g_cand_bytes = NULL;
/* The search's delivery root as installed, read only by concolic_root_sig_delivered's conservative half. */
static char *g_cand_root = NULL;

/* Whether this source is the one a candidate re-fire substitutes. One spelling, because it is asked at every
   mint a source can be reached through, including a source installed as a plain property value (see
   concolic_derived). */
static int cand_matches(const char *src) {
    return g_cand_at && src && !strcmp(src, g_cand_at);
}

/* Is the running candidate a witness verification? Its delivery is the source's value as an unknown whose
   example is the delivered bytes, so the run's derivations keep the source's root and the request it reaches
   states which of its pieces the value rooted (solver/endpoint.c's observation); an @S candidate's delivery is
   the bytes themselves, which its sink parses. */
static int cand_verifying(void) {
    const Flow *f = flow_running();

    return f && f->fire.kind == FIRE_REQUEST;
}

/* Is the value being minted the source `src`'s own read, whose shape is the source in braces? A derivation
   inherits `src` from an operand (a concatenation, concolic_add_hook) and spells a longer shape. Under a
   verification the delivered read is an unknown, so its derivations reach the mint with the source's `src`, and
   only the read itself is the delivery. */
static int mint_is_source_read(const char *shape, const char *src) {
    size_t n = strlen(src);

    return shape && shape[0] == '{' && !strncmp(shape + 1, src, n) && shape[n + 1] == '}' && !shape[n + 2];
}

/* Whether the mint will answer a plain value for a source (concolic.h says why it is this disjunction). Both
   arms are this file's: the pin is `concolic_new`'s early return and the substitution is `concolic_derived`'s,
   so a consumer composing the pair would copy a rule it cannot see change. */
/* The running flow's further deliveries (concolic_set_deliveries): the candidate row's other sources, each
   answering the structured value its JSON text spells. Copies, replaced at every switch-in. */
static char **g_dl_src, **g_dl_val;
static int g_dl_n;

static int deliv_find(const char *src) {
    for (int i = 0; src && i < g_dl_n; i++) if (!strcmp(g_dl_src[i], src)) return i;
    return -1;
}

/* The running flow's gates (concolic_set_gates): `g_gate_src`/`g_gate_val` as installed, and the bases they
   compose onto, each with the bytes an attacker writes there (`g_gbase_bytes`, before the base's transform). A
   base the payload rides is not among them: its gates join the payload's bytes. Copies, replaced at every
   switch-in. */
static char **g_gate_src, **g_gate_val, **g_gbase_src, **g_gbase_bytes;
static int g_gate_n, g_gbase_n;

static int gbase_find(const char *src) {
    for (int i = 0; src && i < g_gbase_n; i++) if (!strcmp(g_gbase_src[i], src)) return i;
    return -1;
}

/* The running flow's co-sources (concolic_set_cosources): base rows its search's value is also a function of.
   Copies, replaced at every switch-in. */
static char **g_co_src;
static int g_co_n;

static int co_find(const char *src) {
    for (int i = 0; src && i < g_co_n; i++) if (!strcmp(g_co_src[i], src)) return i;
    return -1;
}

/* Whether a source read answers a delivered value rather than an unknown: the search's own bytes, a further
   delivery or a gate. A verification's candidate and gates are read as unknowns with the delivered bytes as their
   examples (cand_verifying). */
static int src_delivered(const char *src) {
    return ((cand_matches(src) || gbase_find(src) >= 0) && !cand_verifying()) || deliv_find(src) >= 0;
}

int concolic_src_delivering(const char *src) {
    return cand_matches(src) || deliv_find(src) >= 0 || gbase_find(src) >= 0;
}

int concolic_src_determined(const char *src) {
    return src_delivered(src) || concolic_src_pinned(src);
}

/* The declared sources and what their component does to an attacker's bytes. A source that declares nothing
   delivers as-is, which is right for injected server state (`window.__STATE`): the attacker writes that JSON
   directly and no component transforms it.
   Every row carries its claimant: the array is this component's storage, but each row is another component's
   agent state (core/platform.h), so `concolic_undeclare_sources` is keyed by it, the duplicate assert names
   the owner from it, and concolic_free names it when a release did not finish. The pointer is the caller's
   static component name, which outlives the agent it names (as in core/agent_state.h). */
/* `principal` is a column of the same row, not a second registry: whether the attacker writes this value or
   merely owns it (concolic.h states the pair; HTML §9.3.2.2 "User agents" states why one exists). The
   claimant's release then takes the property with the row. */
/* A derived row carries `parent`, the declared row whose bytes carry its value, and one transform from its own
   value to its parent's: `key` (with `serialize`) for a tuple of an application/x-www-form-urlencoded list,
   `path` for an element reached by named access over unknown markup, `json` for the member at that path of
   a JSON text ("" for the whole value), or `getter` for a getter whose answer its component owner computes from
   the parent's read (a payload is solved as the component's bytes, so the transform is the identity). A row whose payload is the component's own bytes has none of them. A
   candidate walks the chain to its base (concolic_set_candidate). */
typedef struct { const char *component; char *src; char *encode; char prefix; SourceDeliverKind deliver;
                 int principal; char *key; char *parent; char *(*serialize)(const char *s, size_t n);
                 char *path; char *json; char *event; int getter;
                 const char *refuses;   /* the units a state row's store cannot hold; static, NULL for none */
                 struct ReadKeys *read;   /* read_keys of `src`, made at the first ask; owned */ }
        SourceDelivery;
/* The keys of the constraint entries that state what a path asked of source `src`'s reads: the path of the source, its
   read's identity (the one its mint composes), the domain rows about that identity and its tuple. Each with its hash,
   since a sighting asks every declared source for all of them. */
enum { READ_SRC, READ_IDENT, READ_TUPLE, READ_EXCL, READ_LOOSEEQ, READ_BOUND, READ_STRPRED, READ_SUBSTR, READ_KEYS };
typedef struct ReadKeys { char *key[READ_KEYS]; uint32_t hash[READ_KEYS]; } ReadKeys;

static ReadKeys *read_keys(const char *src)
{
    const char *f[1] = { src };
    ReadKeys *k = reclaim_calloc(1, sizeof *k);

    CHECK(k, "concolic: OOM naming a source's read");
    k->key[READ_SRC] = reclaim_strdup(src);
    k->key[READ_IDENT] = concolic_ident_compose("s", f, 1);
    k->key[READ_TUPLE] = concolic_ident_compose("tuple", f, 1);
    CHECK(k->key[READ_SRC] && k->key[READ_IDENT] && k->key[READ_TUPLE], "concolic: OOM naming a source's read");
    k->key[READ_EXCL] = DOMAIN_KEY("excl", k->key[READ_IDENT]);
    k->key[READ_LOOSEEQ] = DOMAIN_KEY("looseeq", k->key[READ_IDENT]);
    k->key[READ_BOUND] = DOMAIN_KEY("bound", k->key[READ_IDENT]);
    k->key[READ_STRPRED] = DOMAIN_KEY("strpred", k->key[READ_IDENT]);
    k->key[READ_SUBSTR] = DOMAIN_KEY("substr", k->key[READ_IDENT]);
    for (int i = 0; i < READ_KEYS; i++) k->hash[i] = cons_hash(k->key[i]);
    return k;
}

static void read_keys_free(ReadKeys *k)
{
    for (int i = 0; k && i < READ_KEYS; i++) free(k->key[i]);
    free(k);
}

static SourceDelivery *g_srcs;
static int g_srcs_n, g_srcs_cap;
/* The rows by the FNV-1a hash of `src`, open addressing over a power of two at least twice the rows: one past the row's
   index, 0 for an empty slot. A page's message acts each declare a source of their own. */
static int *g_src_ix;
static size_t g_src_ix_cap;

static size_t src_slot(const char *p, size_t n)
{
    uint64_t h = 14695981039346656037ULL;
    size_t i;

    for (size_t k = 0; k < n; k++) h = (h ^ (unsigned char)p[k]) * 1099511628211ULL;
    for (i = (size_t)(h ^ h >> 32) & (g_src_ix_cap - 1); g_src_ix[i]; i = (i + 1) & (g_src_ix_cap - 1)) {
        const char *s = g_srcs[g_src_ix[i] - 1].src;

        if (!strncmp(s, p, n) && s[n] == '\0') break;
    }
    return i;
}

/* The declared row for one member, matched over the slice whole: `location.hash` is no row of `location.hashish`. */
static int src_row(const char *p, size_t n)
{
    return g_srcs_n ? g_src_ix[src_slot(p, n)] - 1 : -1;
}

/* Indexes the rows afresh, where one left or the table is to grow. */
static void src_index(void)
{
    while (g_src_ix_cap < (size_t)(g_srcs_n + 1) * 2) g_src_ix_cap = g_src_ix_cap ? g_src_ix_cap * 2 : 32;
    g_src_ix = reclaim_realloc(g_src_ix, g_src_ix_cap * sizeof *g_src_ix);
    CHECK(g_src_ix != NULL, "concolic: OOM indexing the declared sources");
    memset(g_src_ix, 0, g_src_ix_cap * sizeof *g_src_ix);
    for (int i = 0; i < g_srcs_n; i++) g_src_ix[src_slot(g_srcs[i].src, strlen(g_srcs[i].src))] = i + 1;
}

/* The operation concolic_new_component_serialized keeps its component read under. */
#define COMPONENT_SERIALIZED_OP "URL §4.5 component"
/* The precondition rows (concolic.h): a second array beside the delivery rows rather than a column of them,
   because every delivery reader (the encode set, the prefix, the carrier, concolic_deliver) matches a row by
   source and would otherwise read a precondition as a mechanism. Same claimant and give-back as g_srcs.
   `absent` is concolic_source_precondition_absent's mark; `observed` is concolic_declare_observed_precondition's
   row, whose value the observed world holds. */
typedef struct { const char *component; char *src; SourcePreconditionKind kind; int absent; int observed; }
    SourcePrecondition;
static SourcePrecondition *g_pres;
static int g_pres_n, g_pres_cap;


/* The joint domain's separator (concolic.h says what reaches it, why the identity is the set and not an
   expression over it, and why narrowing the joint narrows no member). It is part of the identity, so a member
   containing it would let two sets compose one key; the mint asserts no member does. Declared above the
   registry, its second reader. */
#define CONCOLIC_JOINT_SEP " & "

/* Member `i` of a root, as a slice of it. A root is one source's name or several joined by the separator above,
   and the mint asserts no member contains the separator, which makes this walk exact. `*p`/`*n` point into
   `root` and are never copied; nothing here outlives the call. Answers 0 past the last member, so a caller
   loops and never first asks whether the root is joint: a single source answers at i == 0 and stops. */
static int root_member(const char *root, int i, const char **p, size_t *n)
{
    size_t seplen = strlen(CONCOLIC_JOINT_SEP);
    const char *at = root, *s;

    if (!root) return 0;
    for (; i > 0; i--) {
        if (!(s = strstr(at, CONCOLIC_JOINT_SEP))) return 0;
        at = s + seplen;
    }
    s = strstr(at, CONCOLIC_JOINT_SEP);
    *p = at;
    *n = s ? (size_t)(s - at) : strlen(at);
    return 1;
}

/* Whether row `row`'s bytes are browser state the attack finds standing (SRC_DELIVER_STATE) and no attacker's
   delivery. */
static int row_is_state(int row) { return row >= 0 && g_srcs[row].deliver == SRC_DELIVER_STATE; }

/* The declared row of an attacker's delivery one member names, or -1. */
static int attacker_row(const char *p, size_t n)
{
    int row = src_row(p, n);

    return row_is_state(row) ? -1 : row;
}

/* The named-access row (concolic_declare_named_source) a whole root is, or -1: a member read extends that row's
   path only off the named value itself, and a joint root is a derivation over several operands, never that
   value. Asked apart from root_declared_row, which answers which source carries a value's bytes. */
static int root_named_access_row(const char *root)
{
    int row = src_row(root, strlen(root));

    return row >= 0 && g_srcs[row].path ? row : -1;
}

/* Which declared source a root names, over a root that may name several: the one walk both registry readers
 * below share. An exact strcmp would match no row for a joint root and answer 0 / NULL, which the report reads
 * as the positive statement "no component carries these bytes".
 *
 * A joint with one declaring member answers with that member: `location.search` joined with the viewport width
 * carries attacker bytes only through the query. That is the ordinary case, since most joints are over
 * environment facts that declare nothing.
 *
 * A state row answers only where no member is an attacker's and it is the one state member: browser state is no
 * envelope, so beside an attacker's source it is a precondition, and a value over two states is delivered at neither.
 *
 * Two declaring members have no single true answer (each has its own percent-encode set and address
 * component), so that crashes. What to build is the per-member emission: one candidate seeded per declaring
 * member, each with its own envelope, emitting the one that fires. */
static int root_declared_row(const char *root)
{
    const char *p;
    size_t n;
    int i, row, found = -1, state = -1, states = 0;

    for (i = 0; root_member(root, i, &p, &n); i++) {
        if ((row = src_row(p, n)) < 0) continue;
        if (row_is_state(row)) { state = row; states++; continue; }
        DCHECK(found < 0,
               "a value's delivery ROOT names TWO declared attacker sources, and a report can state one "
               "percent-encode set and one address component. Answering with either would present one "
               "source's constraint as the whole constraint on bytes that arrived through both — the "
               "envelope would name the component the payload did not ride. Seed one candidate per declaring "
               "member, each carrying its own envelope, and emit the one that fires");
        found = row;
    }
    return found >= 0 || states != 1 ? found : state;
}

/* How many members of `root` a component declares: root_declared_row's question, asked without its refusal of
   a second, by a caller whose answer for several is a derivation that names no row. */
static int root_declared_count(const char *root)
{
    const char *p;
    size_t n;
    int i, row, found = 0, states = 0;

    for (i = 0; root && root_member(root, i, &p, &n); i++)
        if ((row = src_row(p, n)) >= 0) {
            if (row_is_state(row)) states++;
            else found++;
        }
    return found ? found : states;
}

/* Composed below, beside the mint whose identity rule it states; declared here because the derivations that
   read it run above it. */
static char *concolic_joint_join(const char *const *parts, const int *order, int n);

/* The delivery root of a value derived from several operands: the set of roots its unknown operands entered
 * through. The one speller for concolic_arith_hook, concolic_add_hook and concolic_new_derived.
 *
 * A set, because bytes that arrived through two components entered through two: `location.hash +
 * location.search` rides half in the fragment and half in the query, which location.c declares with different
 * percent-encode sets and address components. Naming either alone would make the reproduction envelope name a
 * component the payload did not ride. One member is the ordinary case and composes to itself byte for byte
 * (`x.slice(1) + x.slice(2)`).
 * Flattened, because an operand may already carry a joint root: `(cookie + search) + hash` and
 * `(cookie + hash) + search` must name one set. Deduplicated rather than asserted, unlike
 * concolic_source_wrap_joint, because a repeated member is the common case here. Canonically ordered through
 * ident_set_order, so `a + b` and `b + a` share one root.
 * This does not answer `src` (see concolic.h): a candidate is injected at one source read.
 * NULL when no operand carries a root, which concolic_alloc reads as the other half of a NULL `src`. The
 * operands are borrowed; the returned string is owned by the caller. */
/* …and whose unknown that joined set is: the OR of the operands' masks, kept at the join so a property over a
 * whole root set is one field read. Never recovered from the joined string, which says nothing about whose each
 * member is; that fact is stated at the mint and carried. Answers 0 exactly when derived_root_join answers
 * NULL, so concolic_alloc's `!!root == !!root_whose` holds by construction. */
static unsigned derived_root_whose(const JSValueConst *operands, int n)
{
    unsigned m = 0u;
    int i;

    for (i = 0; i < n; i++) m |= root_whose_of(operands[i]);
    return m;
}

/* The member read the unknowns among `ops` are computed from, carried onto `r`, derived from them: nothing where one is of
   none or two are of different reads, since `r` is then no one member's value. */
static void read_name_carry(JSValueConst r, const JSValueConst *ops, int n)
{
    Concolic *rc = JS_GetConcolicRecord(r);
    const Concolic *of = NULL;

    if (!rc) return;
    for (int i = 0; i < n; i++) {
        const Concolic *c = JS_GetConcolicRecord(ops[i]);

        if (!c) continue;
        if (!c->read_at || (of && strcmp(READ_SRC(of), READ_SRC(c)))) return;
        of = c;
    }
    if (!of) return;
    DCHECK(rc->read == NULL && rc->read_at == 0, "a value was said to be computed from a member read twice");
    if (!CSRC(rc) || strcmp(CSRC(rc), READ_SRC(of))) {
        rc->read = reclaim_strdup(READ_SRC(of));
        CHECK(rc->read, "concolic: OOM recording the member a value is computed from");
    }
    rc->read_at = of->read_at;
}

static char *derived_root_join(const JSValueConst *operands, int n)
{
    const char **view;
    char **mem;
    int *order;
    int cap = 0, cnt = 0, i, j, k;
    char *out;

    /* Sized from the operands' own member counts, not a constant, so there is no cap on how many sources a
       value may be a function of. Two walks, because the count is unknown until the first is made. */
    for (i = 0; i < n; i++) {
        const char *root = concolic_root_c(operands[i]);
        const char *p;
        size_t len;

        if (!root) continue;   /* NULL for a concrete operand and for an unknown that entered through nothing */
        for (j = 0; root_member(root, j, &p, &len); j++) cap++;
    }
    if (!cap) return NULL;
    mem   = reclaim_malloc((size_t)cap * sizeof *mem);
    view  = reclaim_malloc((size_t)cap * sizeof *view);
    order = reclaim_malloc((size_t)cap * sizeof *order);
    CHECK(mem && view && order,
          "concolic: OOM composing the delivery ROOT of a value derived from several operands — a value whose "
          "root could not be spelled reports that no component carries its bytes to the victim");
    for (i = 0; i < n; i++) {
        const char *root = concolic_root_c(operands[i]);
        const char *p;
        size_t len;

        if (!root) continue;
        for (j = 0; root_member(root, j, &p, &len); j++) {
            /* The terminator test is half the comparison, as at src_row; `&&` short-circuits, so a shorter
               member is never indexed past its own NUL. */
            for (k = 0; k < cnt; k++)
                if (!strncmp(mem[k], p, len) && mem[k][len] == '\0') break;
            if (k < cnt) continue;   /* a set holds each member once */
            mem[cnt] = reclaim_malloc(len + 1);
            CHECK(mem[cnt], "concolic: OOM naming a member of a derived value's delivery ROOT");
            memcpy(mem[cnt], p, len);
            mem[cnt][len] = '\0';
            view[cnt] = mem[cnt];
            cnt++;
        }
    }
    DCHECK(cnt >= 1 && cnt <= cap,
           "the two walks over one operand list disagreed about how many members its roots hold — they ask "
           "root_member the same question over the same strings, so a count that moved between them means the "
           "operands were mutated in between and the array about to be joined is not the one that was sized");
    ident_set_order(view, cnt, order);
    out = concolic_joint_join(view, order, cnt);
    for (k = 0; k < cnt; k++) free(mem[k]);
    free(mem);
    free((void *)view);
    free(order);
    return out;
}

/* The token a report carries for a mechanism, spelled once so the engine owns the source vocabulary: the
   declaration side is the enum, the emission side is this, and a delivery layer switches on what comes out. */
static const char *deliver_token(SourceDeliverKind k)
{
    switch (k) {
    case SRC_DELIVER_ADDRESS:           return "address";
    case SRC_DELIVER_REFERRING_ADDRESS: return "referring-address";
    case SRC_DELIVER_USER_FILE:         return "user-file";
    case SRC_DELIVER_CROSS_DOCUMENT_MESSAGE: return "cross-document-message";
    case SRC_DELIVER_USER_INPUT:        return "user-input";
    case SRC_DELIVER_NAVIGABLE_NAME:    return "navigable-name";
    case SRC_DELIVER_ATTACKER_SERVER:   return "attacker-server";
    case SRC_DELIVER_STATE:             return "state";
    }
    DFAIL("a source declared a delivery mechanism with no report token — the token is what the reproduction "
          "envelope states and what the delivery layer switches on, so the mechanism would cross as nothing");
    return NULL;
}

void concolic_declare_source(const char *component, const char *src, const char *encode, char prefix,
                             SourceDeliverKind deliver)
{
    int i;
    CHECK(src != NULL, "a source was declared with no identity");
    DCHECK(component != NULL && *component,
           "an attacker source was declared by no component — the row is a CLAIM whose claimant gives it back "
           "at its own release, so a row with no owner is a row nobody can release and a registry whose "
           "emptiness asserts nothing about anybody");
    /* The two halves of one declaration must agree: a value carried in the victim's own address has the
       component it is carried at, and any other mechanism has none. A `#` beside a `plant` would prepend a
       character no browser puts there. */
    DCHECK((deliver == SRC_DELIVER_ADDRESS) == (prefix != 0),
           "a source's delivery mechanism and its address component disagree — only a value carried in the "
           "victim's own address has a component, and it always has one");
    if ((i = src_row(src, strlen(src))) >= 0) {
        /* Who already owns it says what went wrong: the same component twice is a declaration that ran
           twice or a dynamic claimant that did not ask first; a different component is two claimants
           over one source, either of whose release takes a row it does not own. */
        DFAILF("a source declared its browser delivery twice — `%s` is already declared by %s, and one "
               "component owns one source in BOTH directions. A second declaration by that same "
               "component is a claimant with dynamic rows that did not ask concolic_source_declared_by "
               "first; a declaration by any other is two claimants over one row, whichever of them "
               "releases first taking a row it does not own", src, g_srcs[i].component);
        return;
    }
    if (g_srcs_n == g_srcs_cap) {
        int c = g_srcs_cap ? g_srcs_cap * 2 : 8;
        SourceDelivery *a = reclaim_realloc(g_srcs, (size_t)c * sizeof *a);
        CHECK(a != NULL, "concolic: OOM declaring a source's delivery");
        g_srcs = a; g_srcs_cap = c;
    }
    g_srcs[g_srcs_n].component = component;
    g_srcs[g_srcs_n].src = reclaim_strdup(src);
    g_srcs[g_srcs_n].encode = reclaim_strdup(encode ? encode : "");
    g_srcs[g_srcs_n].prefix = prefix;
    g_srcs[g_srcs_n].deliver = deliver;
    /* A source the attacker writes, which nearly every source is. The exception says so with its own call
       (concolic_declare_source_principal); written here at the mint so the column is never uninitialized. */
    g_srcs[g_srcs_n].principal = 0;
    g_srcs[g_srcs_n].key = NULL;
    g_srcs[g_srcs_n].parent = NULL;
    g_srcs[g_srcs_n].serialize = NULL;
    g_srcs[g_srcs_n].path = NULL;
    g_srcs[g_srcs_n].json = NULL;
    g_srcs[g_srcs_n].event = NULL;
    g_srcs[g_srcs_n].getter = 0;
    g_srcs[g_srcs_n].refuses = NULL;
    g_srcs[g_srcs_n].read = NULL;
    CHECK(g_srcs[g_srcs_n].src && g_srcs[g_srcs_n].encode, "concolic: OOM declaring a source's delivery");
    g_srcs_n++;
    if (g_src_ix_cap < (size_t)g_srcs_n * 2) src_index();
    else g_src_ix[src_slot(src, strlen(src))] = g_srcs_n;
}

/* The claim, given back by the component that made it (core/platform.h): a declared row's storage is this
 * array and its claim is the declaring component's, so the claimant removes its own rows at its release and
 * concolic_free asserts at this component's release that none are left.
 *
 * Keyed by the claimant, not the source: core/file/file_system.c declares `file:NAME` per file the device has
 * held, and a release naming each source would force it to keep a parallel list of what it declared.
 *
 * Not a bulk reset: removing exactly the caller's rows is what makes `g_srcs_n == 0` a fact about the claimants
 * and lets the assert name the one that did not finish. Zero rows is a legitimate answer for a component whose
 * rows are dynamic. */
void concolic_undeclare_sources(const char *component)
{
    int i = 0, removed = 0;

    DCHECK(component != NULL && *component,
           "the source registry was asked to give back the claims of no component — the claim is keyed by its "
           "claimant, and a release with no name would either take every row or none");
    while (i < g_srcs_n) {
        if (strcmp(g_srcs[i].component, component) != 0) { i++; continue; }
        free(g_srcs[i].src);
        free(g_srcs[i].encode);
        free(g_srcs[i].key);
        free(g_srcs[i].parent);
        free(g_srcs[i].path);
        free(g_srcs[i].json);
        free(g_srcs[i].event);
        read_keys_free(g_srcs[i].read);
        /* The order of the rest is preserved rather than closed with a swap: lookups are by identity, but a
           walk's order must not depend on which unrelated component released first. */
        memmove(&g_srcs[i], &g_srcs[i + 1], (size_t)(g_srcs_n - i - 1) * sizeof *g_srcs);
        g_srcs_n--;
        removed = 1;
    }
    if (removed) src_index();
    /* …and its precondition rows, the same claim in the second array. */
    i = 0;
    while (i < g_pres_n) {
        if (strcmp(g_pres[i].component, component) != 0) { i++; continue; }
        free(g_pres[i].src);
        memmove(&g_pres[i], &g_pres[i + 1], (size_t)(g_pres_n - i - 1) * sizeof *g_pres);
        g_pres_n--;
    }
}

int concolic_source_declared_by(const char *component, const char *src)
{
    int i;

    DCHECK(component != NULL && *component && src != NULL,
           "the source registry was asked whether a component owns a row, with no component or no source — "
           "the answer decides whether a claimant declares a second time, so a half-formed question would "
           "either drop a source or trip the duplicate assert");
    if ((i = src_row(src, strlen(src))) >= 0) {
        /* The duplicate assert seen from the other end: a claimant asking about a source another component
           declared is about to skip a declaration it owes or give back a row it does not own. */
        DCHECK(strcmp(g_srcs[i].component, component) == 0,
               "a component asked whether it owns an attacker source that a DIFFERENT component declared "
               "— one source is owned by one component in both directions, so this is either a source "
               "identity two components spell the same way or a claimant reaching into another's rows");
        return 1;
    }
    return 0;
}

/* The second half of a row (concolic.h says what a principal is and decides). A separate call rather than a
 * sixth argument, so only the exception spells it (core/platform.h's rule for optional claim properties). It
 * refuses a row this component does not own, and a row that does not exist yet. */
void concolic_declare_source_principal(const char *component, const char *src)
{
    int i;

    DCHECK(component != NULL && *component && src != NULL,
           "a source was declared a PRINCIPAL by no component, or with no identity — the property rides the "
           "row, and the row is a claim whose claimant releases it");
    if ((i = src_row(src, strlen(src))) >= 0) {
        DCHECK(strcmp(g_srcs[i].component, component) == 0,
               "a component declared an attacker source a PRINCIPAL that a DIFFERENT component owns — one "
               "source is owned by one component in both directions, and a property written onto another "
               "claimant's row outlives every release this component makes");
        g_srcs[i].principal = 1;
        return;
    }
    DFAIL("a source was declared a PRINCIPAL before its delivery was declared. The property is a COLUMN of the "
          "delivery row, so there is nothing here to write it onto — and a registry that grew a row for it "
          "would hold a source whose browser delivery nothing states, which the reproduction envelope reads as "
          "\"no component carries these bytes to the victim\". Call concolic_declare_source first");
}

void concolic_declare_source_event(const char *component, const char *src, const char *event)
{
    int row;

    DCHECK(component != NULL && *component && src != NULL && event != NULL && *event,
           "a source was declared one event of a sequence by no component, with no identity or with no event "
           "identity");
    row = src_row(src, strlen(src));
    DCHECK(row >= 0 && strcmp(g_srcs[row].component, component) == 0 && g_srcs[row].event == NULL,
           "a source was declared one event of a sequence before its delivery was declared, by a component "
           "that does not own its row, or twice — the event identity is a column of the claimant's row");
    if (row < 0) return;
    g_srcs[row].event = reclaim_strdup(event);
    CHECK(g_srcs[row].event != NULL, "concolic: OOM declaring a source's event identity");
}

/* The pins this flow made on each attacker principal (see concolic.h). A walk of the registry rather than a
 * keyed lookup, because the flow must not be taught which sources are principals; this array is the one place
 * that knows. O(declared principals), one indexed chain probe each. */
int concolic_principal_pins(void (*cb)(void *user, const char *src, const ConcolicPrincipalPin *pin, int n),
                            void *user)
{
    int i, found = 0;

    for (i = 0; i < g_srcs_n; i++) {
        const Cons *c;
        if (!g_srcs[i].principal) continue;
        c = cons_find(g_srcs[i].src);
        if (!c || !c->nppin) continue;
        DCHECK(c->ppin != NULL, "a principal's pin count stands over no pins");
        found++;
        if (cb) cb(user, g_srcs[i].src, c->ppin, c->nppin);
    }
    return found;
}

/* The principal answering a root member, matched over the slice like src_row. */
static int src_principal(const char *p, size_t n)
{
    int row = src_row(p, n);
    return row >= 0 && g_srcs[row].principal;
}

static int row_base(int row);

/* Whether a member slice names a declared precondition source (the g_pres rows), matched as src_row matches; a row
   derived of a state row is its base's. */
static int pre_row(const char *p, size_t n)
{
    int row;

    for (int j = 0; j < g_pres_n; j++)
        if (!strncmp(g_pres[j].src, p, n) && g_pres[j].src[n] == '\0') return j;
    row = src_row(p, n);
    if (!row_is_state(row) || !g_srcs[row].parent) return -1;
    row = row_base(row);
    return pre_row(g_srcs[row].src, strlen(g_srcs[row].src));
}

int concolic_member_absent_state(const char *p, size_t n)
{
    int j = pre_row(p, n);
    return j >= 0 && g_pres[j].absent;
}

int concolic_member_held_state(const char *p, size_t n)
{
    int j = pre_row(p, n);
    return j >= 0 && !g_pres[j].absent && !g_pres[j].observed && attacker_row(p, n) < 0;
}

int concolic_member_environment(const char *p, size_t n)
{
    int j = pre_row(p, n);

    return src_row(p, n) < 0 && (j < 0 || g_pres[j].observed);   /* a principal is a column of a delivery row */
}

int concolic_member_delivered(const char *p, size_t n)
{
    return attacker_row(p, n) >= 0;
}

int concolic_root_reply_any(const char *root)
{
    const char *p;
    size_t n;

    for (int i = 0; root_member(root, i, &p, &n); i++) {
        int j = pre_row(p, n);

        if (j >= 0 && g_pres[j].observed) return 1;
    }
    return 0;
}

int concolic_root_assumable_any(const char *root)
{
    const char *p;
    size_t n;

    for (int i = 0; root_member(root, i, &p, &n); i++) {
        int j = pre_row(p, n);

        if (j >= 0 && !g_pres[j].observed) return 1;
    }
    return 0;
}

int concolic_root_declared_sources(const char *root)
{
    const char *p;
    size_t n;
    int found = 0;

    for (int i = 0; root && root_member(root, i, &p, &n); i++) found += attacker_row(p, n) >= 0;
    return found;
}

int concolic_root_declared_each(const char *root, void (*cb)(void *ud, const char *p, size_t n), void *ud)
{
    const char *p;
    size_t n;
    int found = 0;

    DCHECK(cb != NULL, "a root's declared members were walked with nowhere to hand them");
    for (int i = 0; root_member(root, i, &p, &n); i++)
        if (src_row(p, n) >= 0 || pre_row(p, n) >= 0) { found++; cb(ud, p, n); }
    return found;
}

int concolic_src_within(const char *src, const char *p, size_t n)
{
    DCHECK(src != NULL && p != NULL && n > 0, "an injection identity was matched against no member");
    if (strlen(src) == n && !strncmp(src, p, n)) return 1;
    /* A member that is already a hole (`{state}`) spells its own braces, and its closing brace ends the name, so
       a derivation over it is that spelling followed by a path (`{state}.code`). */
    if (p[0] == '{') return p[n - 1] == '}' && !strncmp(src, p, n);
    return src[0] == '{' && !strncmp(src + 1, p, n) && src[n + 1] == '}';
}

int concolic_root_lone(const char *root)
{
    const char *p;
    size_t n;

    return root_member(root, 0, &p, &n) && !root_member(root, 1, &p, &n);
}

static const char *g_acts_prefix[4];
static int g_acts_prefix_n;

void concolic_declare_source_acts(const char *prefix)
{
    for (int i = 0; i < g_acts_prefix_n; i++)
        if (!strcmp(g_acts_prefix[i], prefix)) return;
    CHECK(g_acts_prefix_n < (int)(sizeof g_acts_prefix / sizeof *g_acts_prefix),
          "concolic: more components declare a source the person's acts decide than its table holds");
    g_acts_prefix[g_acts_prefix_n++] = prefix;
}

int concolic_root_acts_only(const char *root)
{
    const char *p;
    size_t n;
    int i;

    for (i = 0; root_member(root, i, &p, &n); i++) {
        int declared = 0;

        for (int k = 0; !declared && k < g_acts_prefix_n; k++) {
            size_t m = strlen(g_acts_prefix[k]);

            declared = n >= m && !strncmp(p, g_acts_prefix[k], m);
        }
        if (!declared) return 0;
    }
    return i > 0;
}

int concolic_root_delivered_any(const char *root)
{
    const char *p;
    size_t n;

    for (int i = 0; root_member(root, i, &p, &n); i++)
        if (attacker_row(p, n) >= 0) return 1;
    return 0;
}

int concolic_root_attackers_any(const char *root)
{
    const char *p;
    size_t n;
    int row;

    for (int i = 0; root_member(root, i, &p, &n); i++)
        if ((row = attacker_row(p, n)) >= 0 && g_srcs[row].deliver != SRC_DELIVER_USER_INPUT) return 1;
    return 0;
}

int concolic_root_delivered_all(const char *root)
{
    const char *p;
    size_t n;
    int i;

    for (i = 0; root_member(root, i, &p, &n); i++)
        if (attacker_row(p, n) < 0) return 0;
    return i > 0;
}

int concolic_source_delivery(const char *root, const char **kind, char *prefix)
{
    int row = root_declared_row(root);

    DCHECK(kind != NULL && prefix != NULL, "a source's declared delivery was asked for with nowhere to put it");
    if (row < 0 || row_is_state(row)) return 0;
    *kind = deliver_token(g_srcs[row].deliver);
    *prefix = g_srcs[row].prefix;
    return 1;
}

const char *concolic_source_delivery_key(const char *root)
{
    int row = root_declared_row(root);

    while (row >= 0 && !g_srcs[row].key && g_srcs[row].parent)
        row = src_row(g_srcs[row].parent, strlen(g_srcs[row].parent));
    return row < 0 ? NULL : g_srcs[row].key;
}

static const char *precondition_token(SourcePreconditionKind k)
{
    switch (k) {
    case SRC_PRE_SAME_ORIGIN_STORE: return "same-origin";
    case SRC_PRE_APPLICATION_STATE: return "application-state";
    }
    DFAIL("a source declared a precondition with no report token");
    return NULL;
}

static void precondition_declare(const char *component, const char *src, SourcePreconditionKind kind, int observed)
{
    int i;

    CHECK(src != NULL, "a precondition source was declared with no identity");
    DCHECK(component != NULL && *component, "a precondition source was declared by no component — the row is a "
                                            "claim its claimant gives back at its own release");
    for (i = 0; i < g_srcs_n; i++)
        DCHECKF(strcmp(g_srcs[i].src, src) != 0 || row_is_state(i), "`%s` was declared a precondition source and %s already "
                "declared it an attacker source — a source either has a browser delivery or names what must "
                "already hold, never both", src, g_srcs[i].component);
    for (i = 0; i < g_pres_n; i++)
        DCHECKF(strcmp(g_pres[i].src, src) != 0, "the precondition source `%s` was declared twice (by %s first) "
                "— a claimant with dynamic rows asks concolic_source_precondition_declared_by first", src,
                g_pres[i].component);
    if (g_pres_n == g_pres_cap) {
        int c = g_pres_cap ? g_pres_cap * 2 : 8;
        SourcePrecondition *a = reclaim_realloc(g_pres, (size_t)c * sizeof *a);
        CHECK(a != NULL, "concolic: OOM declaring a precondition source");
        g_pres = a; g_pres_cap = c;
    }
    g_pres[g_pres_n].component = component;
    g_pres[g_pres_n].src = reclaim_strdup(src);
    g_pres[g_pres_n].kind = kind;
    g_pres[g_pres_n].absent = 0;
    g_pres[g_pres_n].observed = observed;
    CHECK(g_pres[g_pres_n].src != NULL, "concolic: OOM declaring a precondition source");
    g_pres_n++;
}

void concolic_declare_source_precondition(const char *component, const char *src, SourcePreconditionKind kind)
{
    precondition_declare(component, src, kind, 0);
}

void concolic_declare_source_state(const char *component, const char *src, SourcePreconditionKind kind,
                                   const char *refuses)
{
    concolic_declare_source(component, src, "", 0, SRC_DELIVER_STATE);
    g_srcs[g_srcs_n - 1].refuses = refuses;
    precondition_declare(component, src, kind, 0);
}

static void (*g_state_claim)(const char *src);

void concolic_set_state_claimant(void (*claim)(const char *src))
{
    DCHECK(!claim || !g_state_claim, "a second component registered as the claimant of state rows");
    g_state_claim = claim;
}

/* The members of `root` no component has declared, offered to the claimant of the rows a page's read declares. */
static void state_rows_claim(const char *root)
{
    const char *p;
    size_t n;

    for (int i = 0; g_state_claim && root_member(root, i, &p, &n); i++) {
        char *src;

        if (src_row(p, n) >= 0) continue;
        src = reclaim_strndup(p, n);
        CHECK(src, "concolic: OOM claiming a state's row");
        g_state_claim(src);
        free(src);
    }
}

void concolic_declare_observed_precondition(const char *component, const char *src, SourcePreconditionKind kind)
{
    precondition_declare(component, src, kind, 1);
}

int concolic_source_precondition_declared_by(const char *component, const char *src)
{
    int i;

    DCHECK(component != NULL && *component && src != NULL,
           "the precondition registry was asked whether a component owns a row, with no component or no source");
    for (i = 0; i < g_pres_n; i++)
        if (!strcmp(g_pres[i].src, src)) {
            DCHECK(strcmp(g_pres[i].component, component) == 0,
                   "a component asked whether it owns a precondition source a DIFFERENT component declared");
            return 1;
        }
    return 0;
}

void concolic_source_precondition_absent(const char *component, const char *src)
{
    DCHECK(component != NULL && src != NULL, "a precondition row was marked absent with no claimant or no source");
    for (int i = 0; i < g_pres_n; i++)
        if (!strcmp(g_pres[i].src, src)) {
            DCHECKF(strcmp(g_pres[i].component, component) == 0, "%s marked the precondition source `%s` "
                    "absent, and %s declared it — one source is described by the component that mints it",
                    component, src, g_pres[i].component);
            DCHECKF(!g_pres[i].observed, "the observed precondition source `%s` was marked absent — its value is "
                    "what the observed world holds, so no arm takes it as present", src);
            g_pres[i].absent = 1;
            return;
        }
    DCHECKF(0, "%s marked `%s` absent before declaring it a precondition source — the mark is a column of the "
               "row, so there is no row to carry it", component, src);
}

const char *concolic_source_precondition(const char *root)
{
    const char *p;
    size_t n;
    int i, j;

    for (i = 0; root_member(root, i, &p, &n); i++)
        if ((j = pre_row(p, n)) >= 0) return precondition_token(g_pres[j].kind);
    return NULL;
}

int concolic_value_unattacked(JSValueConst v)
{
    const char *root = concolic_root_c(v), *p;
    size_t n;
    int i;

    if (!root) return 0;
    for (i = 0; root_member(root, i, &p, &n); i++)
        if (attacker_row(p, n) >= 0) return 0;
    return i > 0;
}

/* The attacker's site and page (concolic.h), per process: the host states it before any document runs, and the
   empty string is a site no host has stated. */
static char g_attacker_site[254];
static char g_attacker_page[sizeof g_attacker_site + 10];

int concolic_host_ldh(const char *h, size_t n)
{
    size_t label = 0;

    if (!h || n == 0 || n > 253) return 0;
    for (size_t i = 0; i < n; i++) {
        char c = h[i];

        if (c == '.') {
            if (label == 0 || h[i - 1] == '-') return 0;
            label = 0;
            continue;
        }
        if (!((c >= 'a' && c <= 'z') || (c >= '0' && c <= '9') || c == '-')) return 0;
        if (c == '-' && label == 0) return 0;
        if (++label > 63) return 0;
    }
    return label > 0 && h[n - 1] != '-';
}

int concolic_host_domain(const char *h)
{
    size_t n = strlen(h), m = n + sizeof "https:///";
    char *in;
    UrlRecord u;
    int ok;

    if (!concolic_host_ldh(h, n)) return 0;
    in = reclaim_malloc(m);
    CHECK(in, "concolic: OOM spelling a host to parse");
    snprintf(in, m, "https://%s/", h);
    url_record_init(&u);
    ok = url_parse(&u, in, strlen(in), NULL) && u.host.kind == URL_HOST_DOMAIN && !strcmp(u.host.domain, h);
    url_record_free(&u);
    free(in);
    return ok;
}

void concolic_set_attacker_site(const char *host)
{
    size_t n = host ? strlen(host) : 0;

    CHECK(n < sizeof g_attacker_site && host && concolic_host_domain(host) && strchr(host, '.'),
          "concolic: the attacker site is not a lowercase domain of at least two labels");
    memcpy(g_attacker_site, host, n + 1);
    snprintf(g_attacker_page, sizeof g_attacker_page, "https://%s/", host);
}

const char *concolic_attacker_site(void)
{
    CHECK(g_attacker_site[0] != '\0', "concolic: the attacker site was read before the host stated it "
                                       "(concolic_set_attacker_site, before the first document runs)");
    return g_attacker_site;
}
const char *concolic_attacker_page(void)
{
    CHECK(g_attacker_page[0] != '\0', "concolic: the attacker page was read before the host stated its site");
    return g_attacker_page;
}

const char *concolic_source_attacker_page(const char *root)
{
    int row = root_declared_row(root);

    return row >= 0 && g_srcs[row].deliver == SRC_DELIVER_REFERRING_ADDRESS ? concolic_attacker_page() : NULL;
}

const char *concolic_source_encodes(const char *root)
{
    int row = root_declared_row(root);

    return row < 0 || row_is_state(row) ? NULL : g_srcs[row].encode;
}

/* What the mechanism itself does to a byte nobody declared: the other half of a delivery.
 *
 * A declared `encode` set states only what distinguishes one component from its siblings (location.c declares
 * the backtick for the fragment, the apostrophe and `#` for the query); the part every URL component shares is
 * the standard's, and `bytes_probe` addresses each declared byte by one index character, so it could not hold
 * that set anyway. The shared part is asked of the `deliver` column, so a mechanism added
 * later must answer the question (the switch has no default, so the compiler warns).
 *
 * Two answers. A payload serialized into a URL inherits URL §1.3 "Percent-encoded bytes"'s C0 control
 * percent-encode set ("C0 controls and all code points greater than U+007E (~)"), of which the fragment, query
 * and special-query sets are supersets. A payload carried verbatim inherits nothing: HTML §9.3.3 "Posting
 * messages" step 7 serializes and step 8.4 deserializes without transforming a string, file_system.c reads a
 * file verbatim, and §7.2.2.1's name is the string the attacker gave it. */
typedef enum { CARRIER_URL = 0, CARRIER_VERBATIM } CarrierKind;

static CarrierKind root_carrier(const char *root)
{
    int row = root_declared_row(root);

    /* A root with no row is a state the one caller has already excluded (it returns the payload untouched when
       neither the root nor the injection point declares, and asserts they name the same source otherwise), so
       reaching here means the two facts were threaded from different operands. */
    if (row < 0) {
        DFAIL("a candidate's delivery ROOT declares no source while its injection point declares one — the "
              "encode set and the carrier are the two halves of ONE row's answer, so a root with no row means "
              "the payload is about to be delivered under a mechanism nothing in this registry states for it");
        return CARRIER_VERBATIM;   /* release only — dev stops at the assert above */
    }
    switch (g_srcs[row].deliver) {
    case SRC_DELIVER_ADDRESS:                return CARRIER_URL;        /* the victim's own address */
    case SRC_DELIVER_REFERRING_ADDRESS:      return CARRIER_URL;        /* the address the victim arrives from */
    case SRC_DELIVER_USER_FILE:              return CARRIER_VERBATIM;   /* file_system.c: read verbatim */
    case SRC_DELIVER_CROSS_DOCUMENT_MESSAGE: return CARRIER_VERBATIM;   /* HTML §9.3.3 steps 7/8.4 */
    case SRC_DELIVER_USER_INPUT:             return CARRIER_VERBATIM;   /* input_value.c sanitizes at the edit */
    case SRC_DELIVER_NAVIGABLE_NAME:         return CARRIER_VERBATIM;   /* HTML §7.2.2.1: the name as written */
    case SRC_DELIVER_ATTACKER_SERVER:        return CARRIER_VERBATIM;   /* the body as the server writes it */
    case SRC_DELIVER_STATE:                  return CARRIER_VERBATIM;   /* the store answers what was put in it */
    }
    DFAIL("a source declared a delivery mechanism that does not say what it does to an UNDECLARED byte — the "
          "declared set is only the part that distinguishes one component from its siblings, so every "
          "mechanism must also state whether it serializes its payload into a URL (and so inherits URL §1.3 "
          "\"Percent-encoded bytes\"'s C0 control percent-encode set) or carries it verbatim. Without that a candidate is delivered under whichever answer this "
          "switch was written for first");
    return CARRIER_VERBATIM;
}

/* The bytes no row declares and every mechanism must answer for, read by the delivery loop below.
   `< 0x20` is Infra's C0 control ("a code point in the range U+0000 NULL to U+001F INFORMATION SEPARATOR ONE,
   inclusive"); `> 0x7E` is URL §1.3 "Percent-encoded bytes"'s "all code points greater than U+007E (~)", so DEL
   needs no clause of its own. Byte-wise `%XX` over a UTF-8 payload is §1.3's UTF-8 percent-encode, which
   percent-encodes "each byte of encodeOutput". */
static int carrier_shared_byte(unsigned char b) { return b < 0x20 || b > 0x7E; }

/* JSConcolicHooks.lead: the value's lead facet (concolic_state_url_component), for a builtin deciding whether
   one of its completions is feasible. Only a URL component's getter states it: a derivation begins wherever its
   own bytes do (`'{"u":"' + location.href`, `location.hash.slice(1)`) and answers 0, which bounds nothing. */
static int concolic_lead_hook(JSValueConst v)
{
    const Concolic *c = JS_GetConcolicRecord(v);

    return c ? c->lead : 0;
}

/* The candidate as the page reads it. The solver's payload is what the attacker puts in the URL; this is what
 * the browser hands the page, the only thing a breakout can be decided against.
 *
 * The two halves of the declaration are asked with different keys, because only one survives a derivation.
 *   The encode set is a fact about the root: the browser percent-encoded the bytes on the way into the address
 *   and `location.hash.slice(1)` does not decode them, so a candidate substituted at the slice's result is
 *   still the encoded form. Asked of `src`, it would go missing for every derivation and a `<` would fire in
 *   the model that Chrome encodes in a fragment.
 *   The prefix is a fact about the injection point: slicing removes the `#` (see concolic_lead_hook), so it
 *   comes off `src`'s own row, which a derived identity does not have.
 * When `src` has a row it is the root's row: a value carrying a declared source's name as its identity
 * inherited the root unchanged too. Asserted, because the two are threaded from an operand each. */
/* The candidate's own bytes entering the program, observed for the running flow `f` (concolic_deliver's
   precondition checks are the caller's): the live fact, the arrival rung, the search's substitution count and
   the marks that its addresses may rest on bytes this engine chose. */
static void cand_observe_delivery(Flow *f)
{
    g_cand_delivered = 1;
    /* The bottom ladder rung, written here because this is its site. Every other rung reports at a sink,
       and each rung needs an observation site strictly before what it measures; without this a candidate
       that replayed many gates without reaching its source read would rank with one never served. It
       states only that the bytes are in the program, which needs no taint tracker; recorded at solve.c's
       sink entries it would add nothing the sink rungs do not carry.
       It is not `g_cand_delivered`: that flag is the live answer for this replay, cleared by
       concolic_clear_pins when a restarted candidate replays from the baseline, so solve.c's sinks see 0.
       The rung is the comparator and monotone; flow_observe_rung's early return makes re-delivery free. */
    flow_observe_rung(f, FLOW_RUNG_DELIVERED);
    DCHECK(f->fire.kind != FIRE_NONE,
           "an @S substitution is being delivered for a flow whose fire target says it is no candidate");
    /* The same event counted on the search, the one unit a reader sees; it orders nothing and outlives the
       flows. It lets a parked report tell "bytes never entered" from "entered and reached no sink" and from
       "sinks ran carrying none", which otherwise all read `turns:N,reached:0,survived:0`. Not a credit:
       solve.c raises a counter and moves no ordering. */
    if (f->fire.kind == FIRE_SINK) solve_observe_substitution(f);   /* a verification is no search's (solve_flow_begin) */
    /* Every candidate delivers bytes this engine chose (a breakout, or the value a witness's pin chose), so
       from here an address the run composes may rest on them, and its requests say so (flow.h's
       `path_forced` and `path_pinned`). Whose act the run is, which holds from its first opcode, is the
       separate fact flow_path_driven answers. */
    flow_mark_forced_arm(FLOW_FORCED_DELIVERY);
    flow_mark_pinned_value();
}

/* `payload` as the page reads it after the browser carried it: a referrer's whole attacker page, then each byte
   percent-encoded where `encode` names it or the carrier serializes it into a URL. An address row's read is its
   component (URL §4.1), which carries no delimiter; the getters that add one are their owner's transforms. Owned; its
   length in `*len`. */
static char *deliver_bytes(const SourceDelivery *at, const char *encode, CarrierKind carrier, const char *payload,
                           size_t *len)
{
    const unsigned char *p;
    char *out;
    size_t o = 0, n;

    n = strlen(payload);
    out = reclaim_malloc(n * 3 + 2 + strlen(concolic_attacker_page()) + 1);
    CHECK(out != NULL, "concolic: OOM delivering a candidate");
    /* A referrer is the attacker page's whole URL, its address before the payload included. */
    if (at && at->deliver == SRC_DELIVER_REFERRING_ADDRESS) {
        o = strlen(concolic_attacker_page());
        memcpy(out, concolic_attacker_page(), o);
    }
    for (p = (const unsigned char *)payload; *p; p++) {
        /* A byte outside printable US-ASCII is the mechanism's to answer for, not the row's (root_carrier). */
        int shared = carrier_shared_byte(*p);

        if ((shared && carrier == CARRIER_URL) || strchr(encode, (char)*p)) {
            static const char HEX[] = "0123456789ABCDEF";
            out[o++] = '%'; out[o++] = HEX[*p >> 4]; out[o++] = HEX[*p & 15];
        } else {
            out[o++] = (char)*p;
        }
    }
    out[o] = 0;
    /* Chrome hands a referrer longer than its limit as the attacker page's origin, so such a candidate arrives
       without its payload. */
    if (at && at->deliver == SRC_DELIVER_REFERRING_ADDRESS && o > REFERRER_CHROME_LIMIT)
        o = strlen(concolic_attacker_page());
    out[o] = 0;
    *len = o;
    return out;
}

/* The bytes a read of the declared source `src` answers in a candidate world when `payload` is delivered there
   under `root`'s declaration: concolic_deliver's answer without its observation. Owned; length in `*len`. */
static char *deliver_value(const char *src, const char *root, const char *payload, size_t *len)
{
    const SourceDelivery *at = NULL;   /* the injection point's row, if it has one: the component's prefix */
    const char *encode;                /* …and the root's percent-encode set, which every derivation inherits */
    char *out;

    if (src && src_row(src, strlen(src)) >= 0) at = &g_srcs[src_row(src, strlen(src))];
    encode = concolic_source_encodes(root);
    /* The root's declaring member, not the whole root, because a root may name a set: `location.hash +
       {state}.region` has two members of which only the fragment declares anything, and a whole-string
       comparison would abort on that ordinary composition. A root with two declaring members never reaches
       here (root_declared_row refuses first). */
    DCHECK(!at || (root && root_declared_row(root) >= 0 && &g_srcs[root_declared_row(root)] == at),
           "a candidate is being delivered at an injection point that names a DECLARED source while its "
           "delivery root's DECLARING MEMBER names a different one — the two are threaded from an operand "
           "each, so this value took them from two, and the payload would be percent-encoded for one source "
           "and prefixed for the other");
    if (!at && !encode) {                /* nothing carries these bytes: delivered as itself */
        out = reclaim_strdup(payload);
        CHECK(out != NULL, "concolic: OOM delivering a candidate");
        *len = strlen(out);
        return out;
    }
    DCHECK(!at || !at->parent, "a candidate was delivered at a derived row's own read — concolic_set_candidate "
                               "delivers it at the chain's base component, whose real parse yields the row");
    /* The carrier is asked with the same key as the encode set: the declared and the shared halves of one row's
       answer, so reading them from different rows would apply one mechanism's rule to another's bytes. */
    return deliver_bytes(at, encode ? encode : "", root_carrier(root), payload, len);
}

static JSValue concolic_deliver(JSContext *ctx, const char *src, const char *root, const char *payload)
{
    char *bytes;
    size_t n;
    JSValue r;

    /* The one point at which the attacker's bytes become a value in the page's program, so it is the
     * observation site for concolic_candidate_delivered. Both callers reach here through cand_matches, so there
     * is no second door.
     * The payload is checked, not defaulted: an empty-string delivery would have every rung measure a
     * zero-length payload. CHECK, not DCHECK, because it is dereferenced below.
     * The bytes belong to the flow credited for them: concolic_set_candidate asserts the match at switch-in,
     * and this asks again as the bytes enter, because the rungs and any PoC are recorded against
     * `flow_running()`. */
    {
        Flow *f = flow_running();
        CHECK(payload != NULL,
              "concolic: an @S candidate is being delivered with no payload — the substitution is (src,payload) "
              "as one identity and solve.c refuses to seed a flow holding half of it, so a NULL here is an "
              "installation that skipped concolic_set_candidate's own pairing; delivered as the empty string "
              "it would read as a source the page composed nothing out of");
        /* CHECKed, not only DCHECKed: the ladder write below dereferences it in every build. */
        CHECK(f != NULL,
              "concolic: an @S candidate's bytes are entering the program with no flow running — a delivery is "
              "an observation ABOUT a flow (its ladder rung, its survival fraction, its PoC), so a delivery "
              "belonging to nobody is a substitution installed outside the scheduler's switch");
        DCHECK(f->cand_payload != NULL && g_cand_payload != NULL && !strcmp(f->cand_payload, g_cand_payload) &&
               g_cand_bytes != NULL && !strcmp(payload, g_cand_bytes),
               "an @S candidate's bytes are entering the program under a flow that is not carrying them — the "
               "survival and arrival rungs, and any PoC, are recorded against the RUNNING flow, so this "
               "delivery is about to be credited to a flow whose own payload is a different string");
        cand_observe_delivery(f);
    }
    bytes = deliver_value(src, root, payload, &n);
    r = JS_NewStringLen(ctx, bytes, n);
    free(bytes);
    return r;
}
/* The installed substitution belongs to the running flow: asserted here, where it is installed by its only
   caller, the scheduler. A mismatch would have an exploring flow read an attacker payload where its concolic
   source belongs, silently stop forking and stop being a detectable sink. Two-sided: a candidate flow must
   have its payload installed, and any other flow must have none. */
/* The markup composer the claimant of named-access rows registers (concolic_set_markup_composer). */
static const char *g_markup_component;
static char *(*g_markup_compose)(const char *path, const char *href);

static char *json_row_compose(const char *path, const char *bytes);

/* One row's transform from its value to its parent's: the tuple `key=<serialized bytes>`, the JSON text whose
   value at `json` is `bytes`, or the markup whose parse makes the named access along `path` reach `bytes`.
   Owned; NULL where the composer refuses the path. */
static char *row_transform(int row, const char *bytes)
{
    char *out = NULL;

    if (g_srcs[row].getter) {
        out = reclaim_strdup(bytes);
        CHECK(out != NULL, "concolic: OOM carrying a candidate to a getter's component");
    } else if (g_srcs[row].key) {
        char *v = g_srcs[row].serialize(bytes, strlen(bytes));
        size_t n;

        CHECK(v != NULL, "concolic: OOM serializing a candidate as a tuple's value");
        n = strlen(g_srcs[row].key) + strlen(v) + 2;
        out = reclaim_malloc(n);
        CHECK(out != NULL, "concolic: OOM composing a candidate's tuple");
        snprintf(out, n, "%s=%s", g_srcs[row].key, v);
        free(v);
    } else if (g_srcs[row].json) {
        out = json_row_compose(g_srcs[row].json, bytes);
    } else {
        DCHECK(g_srcs[row].path && g_markup_compose, "a derived row has no key, no JSON path and no composable path");
        out = g_markup_compose(g_srcs[row].path, bytes);
    }
    return out;
}

/* Walk `root`'s chain from `bytes` (consumed) toward its base, applying each row's transform, and stop at the
   base, or before the first keyed row when `stop_at_key`. Answers the row reached and the bytes there (owned,
   NULL when a composer refused a path); -1 and the bytes unchanged for a root no component declares. */
static int row_chain_walk(const char *root, char **bytes, int stop_at_key)
{
    int row = root ? root_declared_row(root) : -1;

    while (row >= 0 && g_srcs[row].parent && *bytes && !(stop_at_key && g_srcs[row].key)) {
        char *next = row_transform(row, *bytes);

        free(*bytes);
        *bytes = next;
        row = src_row(g_srcs[row].parent, strlen(g_srcs[row].parent));
        DCHECK(row >= 0, "a derived row's parent is no declared row");
    }
    return row;
}

/* The base of the declared source `src` where its read is that base's whole value, or -1. */
static int src_whole_base(const char *src)
{
    const int row = src_row(src, strlen(src));

    return row < 0 || g_srcs[row].key || g_srcs[row].path || g_srcs[row].json || g_srcs[row].principal ? -1 : row_base(row);
}

int concolic_same_component(const char *a, const char *b)
{
    const int base = src_whole_base(a);

    return base >= 0 && base == src_whole_base(b);
}

int concolic_same_gate(const char *a, const char *b) { return !strcmp(a, b) || concolic_same_component(a, b); }

const char *concolic_delivery_base(const char *root)
{
    int row = root ? root_declared_row(root) : -1;

    while (row >= 0 && g_srcs[row].parent) {
        row = src_row(g_srcs[row].parent, strlen(g_srcs[row].parent));
        DCHECK(row >= 0, "a derived row's parent is no declared row");
    }
    return row >= 0 ? g_srcs[row].src : NULL;
}

/* Where a composed head holds the payload, when what follows it is the head's too (concolic_compose_payload): a unit no
   string domain proposes (domain_of's alphabet is the printable ones). Without it the payload follows the head. */
#define HEAD_PAYLOAD_SLOT '\x01'

int concolic_head_is_payloads(const char *head)
{
    return head != NULL && strchr(head, HEAD_PAYLOAD_SLOT) != NULL;
}

static char *json_quote(JSContext *ctx, const char *s, size_t n);

/* Whether the base's own bytes, which `root`'s chain composed, are a JSON object's text. */
static int root_writes_json_object(const char *root)
{
    int row = root ? root_declared_row(root) : -1, last = -1;

    for (; row >= 0 && g_srcs[row].parent; row = src_row(g_srcs[row].parent, strlen(g_srcs[row].parent)))
        if (!g_srcs[row].getter) last = row;
    return last >= 0 && g_srcs[last].json && *g_srcs[last].json;
}

/* `bytes` (consumed), delivered for `root`, at the composed `head`'s place for them where the walk reached the base
   row, owned. No text before a JSON object leaves it one, so a head that ends in tuples goes in a member of the
   object's own, between the `&` that divide it from the text around it (URL §5.1). */
static char *head_join(const char *head, const char *root, int row, char *bytes)
{
    const char *slot;
    char *out;
    size_t hn, bn;

    if (!head || !bytes || row < 0 || g_srcs[row].parent) return bytes;
    slot = strchr(head, HEAD_PAYLOAD_SLOT);
    if (*head && !slot && head[strlen(head) - 1] == '&' && root_writes_json_object(root)) {
        char *amp = shape_cat("&", head), *q = json_quote(pending_ctx(), amp, strlen(amp));

        bn = strlen(bytes);
        DCHECK(bn > 2 && bytes[0] == '{' && bytes[bn - 1] == '}', "a JSON row composed no object's text");
        bytes[bn - 1] = 0;
        out = shape_cat(bytes, ",\"x\":", q, "}");
        free(amp);
        free(q);
        free(bytes);
        return out;
    }
    hn = slot ? (size_t)(slot - head) : strlen(head);
    bn = strlen(bytes);
    out = reclaim_malloc(hn + bn + (slot ? strlen(slot + 1) : 0) + 1);
    CHECK(out != NULL, "concolic: OOM composing a candidate around its head");
    memcpy(out, head, hn);
    memcpy(out + hn, bytes, bn);
    strcpy(out + hn + bn, slot ? slot + 1 : "");
    free(bytes);
    return out;
}

/* `payload` behind `lead` filler units, owned: the bytes a candidate with a lead delivers. The filler is
   concolic_compose_head's. */
static char *lead_join(int lead, const char *payload)
{
    size_t pn = strlen(payload);
    char *out;

    DCHECK(lead >= 0, "a candidate's lead is a count of units");
    out = reclaim_malloc((size_t)lead + pn + 1);
    CHECK(out != NULL, "concolic: OOM composing a candidate behind its lead");
    memset(out, 'x', (size_t)lead);
    memcpy(out + lead, payload, pn + 1);
    return out;
}

char *concolic_candidate_poc(const char *root, const char *payload, const char *head, int lead)
{
    char *bytes = lead_join(lead, payload);
    int row;

    row = row_chain_walk(root, &bytes, 1);
    DCHECK(bytes != NULL, "a fired PoC's markup could not be composed from the path its candidate was delivered by");
    return head_join(head, root, row, bytes);
}

static const SubFacet *tuple_read(const char *base, int *n);
/* Whether a candidate over `root` delivers the tuple `name` of the base row `base` itself: `root`'s own keyed
   row, or a keyed row of the base the running flow's path pinned. */
static int tuple_delivered(const char *root, int base, const char *name)
{
    const char *own = concolic_source_delivery_key(root);

    if (own && !strcmp(own, name)) return 1;
    for (int i = 0; i < g_srcs_n; i++) {
        const Cons *c;

        if (!g_srcs[i].key || !g_srcs[i].parent || strcmp(g_srcs[i].parent, g_srcs[base].src) ||
            strcmp(g_srcs[i].key, name))
            continue;
        c = cons_find(g_srcs[i].src);
        if (c && c->val) return 1;
    }
    return 0;
}

/* A composed value: `len` units of `cap` in `b`, NUL-terminated. */
typedef struct { char *b; size_t len, cap; } HeadBuf;

/* The agent's first context (concolic_init), borrowed while the agent lives: what this file's own patterns compile in. */
static JSContext *g_agent_ctx;

static void head_reserve(HeadBuf *h, size_t n)
{
    while (h->cap < h->len + n + 1) h->cap *= 2;
    h->b = reclaim_realloc(h->b, h->cap);
    CHECK(h->b, "concolic: OOM composing a URL component");
}

/* The string domain over the receiver whose identity is `recv`: its program facets (rx_read) and substring
   facets (sub_read) as members of one product (libregexp.h's lre_domain_*), over the units `pairs` (`npairs`
   sorted inclusive pairs) a delivery carries unchanged, those of `pref` tried first and in its order, beginning with
   `lead` (LRE_DOMAIN_NO_LEAD for none).
   Owned; NULL where a token holds a unit the alphabet cannot spell. A program the domain cannot read is left
   out of the product, to be decided by running it on the proposal, and so is one that speaks of the String a payload
   is delivered in, `at` its injection identity (RxFacet's `of`; NULL where none is).
   Named residual. Not covered: a program with a lookaround or a backreference, and a token or a pair past
   ASCII. Next diff builds: lookarounds as alternating members of the product, and an alphabet of the class
   representatives of every unit the source carries. Absence shows as: a verification of a witness gated by
   such a program never raised to verified.
   With `cap`, the member whose match's result `at` reads a numbered capture off is stated there. */
typedef struct { int prog, group; } DomainCapture;
static int capture_of(const char *at, const char *name)
{
    size_t n = name ? strlen(name) : 0;
    char *end;
    long g;

    if (!n || strncmp(at, name, n) || at[n] != '.' || at[n + 1] < '0' || at[n + 1] > '9') return -1;
    g = strtol(at + n + 1, &end, 10);
    return g < INT_MAX && (*end == 0 || *end == '.' || *end == '[') ? (int)g : -1;
}
/* The filler a reader expects: letters, then digits. */
static const char DOMAIN_UNITS[] = "xabcdefghijklmnopqrstuvwyz0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZ";
static LREDomain *domain_of(const char *recv, uint32_t lead, int open_tail, const uint32_t *pairs, int npairs,
                            const char *pref, int *unread, const char *at, DomainCapture *cap)
{
    const size_t npref = strlen(pref);
    const SubFacet *fs = NULL;
    const RxFacet *rx = NULL;
    LREDomain *d = lre_domain_new(lead, open_tail != 0);
    uint32_t alpha[128];
    int n = 0, nr = 0, na = 0, added = 0;

    CHECK(d, "concolic: OOM beginning a string domain");
    if (cap) *cap = (DomainCapture){ -1, 0 };
    if (recv) { fs = sub_read(recv, &n); rx = rx_read(recv, &nr); }
    for (int i = 0; i < nr; i++) {
        int r;

        if (at && rx[i].of && !strncmp(at, rx[i].of, strlen(rx[i].of))) continue;
        r = lre_domain_add_program(d, rx[i].prog, (int)rx[i].len, rx[i].holds);

        CHECK(r >= 0, "concolic: OOM adding a program to a string domain");
        if (!r && unread) (*unread)++;
        if (r && cap && at && rx[i].holds && capture_of(at, rx[i].name) >= 0)
            *cap = (DomainCapture){ added, capture_of(at, rx[i].name) };
        added += r;
    }
    for (int i = 0; i < n; i++) {
        uint32_t u[256], k = 0;
        const unsigned char *t = (const unsigned char *)fs[i].tok;

        for (; *t && k < 256; t++, k++) {
            if (*t >= 0x80) { lre_domain_free(d); return NULL; }
            u[k] = *t;
        }
        if (*t || !k) { lre_domain_free(d); return NULL; }
        CHECK(lre_domain_add_token(d, u, (int)k, fs[i].holds, fs[i].last,
                                   fs[i].start >= UINT32_MAX ? UINT32_MAX : (uint32_t)fs[i].start,
                                   fs[i].holds ? (uint32_t)fmax(0, fs[i].lo) : 0,
                                   !fs[i].holds || !isfinite(fs[i].hi) ? UINT32_MAX : (uint32_t)fs[i].hi) >= 0,
              "concolic: OOM adding a token to a string domain");
    }
    for (int pass = 0; pass < 2; pass++)
        for (uint32_t u = pass ? 0 : 1; pass ? u < 0x80 : u <= npref; u++) {
            uint32_t c = pass ? u : (uint32_t)(unsigned char)pref[u - 1];
            int carried = 0, seen = 0;

            for (int k = 0; k < npairs; k++) carried |= c >= pairs[2 * k] && c <= pairs[2 * k + 1];
            for (int k = 0; k < na; k++) seen |= alpha[k] == c;
            if (carried && !seen && c >= 0x20) alpha[na++] = c;
        }
    CHECK(lre_domain_set_alphabet(d, alpha, na) >= 0, "concolic: OOM setting a string domain's alphabet");
    /* An equality's failing arm against "" is the one exclusion the product holds as a member. */
    if (recv) {
        int ne = 0;
        const char *const *ex = concolic_excluded(recv, &ne);

        for (int i = 0; i < ne; i++)
            if (!*ex[i]) { lre_domain_set_nonempty(d); break; }
    }
    return d;
}

/* The units a delivery through base row `row` carries unchanged: a URL component's, as its getter states them
   (frame/location.c), else every printable ASCII unit. Answers the pair count. */
static int row_units(int row, uint32_t pairs[2 * URL_COMPONENT_UNIT_PAIRS])
{
    if (row >= 0 && g_srcs[row].refuses && !strcmp(g_srcs[row].refuses, ";")) {
        pairs[0] = 0x21; pairs[1] = ';' - 1; pairs[2] = ';' + 1; pairs[3] = 0x7E;
        return 2;
    }
    switch (row >= 0 ? g_srcs[row].prefix : 0) {
    case '#': return url_component_units(URL_SET_FRAGMENT, pairs);
    case '?': return url_component_units(URL_SET_SPECIAL_QUERY, pairs);
    case '/': return url_component_units(URL_SET_SPECIAL_PATH, pairs);
    default: pairs[0] = 0x20; pairs[1] = 0x7E; return 1;
    }
}

static char *(*g_tuple_serialize)(const char *s, size_t n);   /* concolic_set_tuple_serializer's, below */

/* The row whose reads the page compares for base row `row`: the getter row its component owner derives from it
   (whose answer begins with the component's delimiter), else `row` itself. */
static int facet_row(int row)
{
    for (int i = 0; i < g_srcs_n; i++)
        if (g_srcs[i].getter && !strcmp(g_srcs[i].parent, g_srcs[row].src)) return i;
    return row;
}

/* The component's own read of base row `row`, by the identity its mint (concolic_new) composes. Owned. */
static char *base_read_ident(int row)
{
    const char *f[1] = { g_srcs[facet_row(row)].src };
    char *ident = concolic_ident_compose("s", f, 1);

    CHECK(ident, "concolic: OOM naming a URL component's read");
    return ident;
}

/* The witness `d`'s search found, UTF-8 and owned. */
static char *domain_spelled(const LREDomain *d)
{
    const uint32_t *u;
    int n = lre_domain_witness(d, &u);
    char *out = reclaim_malloc((size_t)n + 1);

    CHECK(out, "concolic: OOM spelling a string domain's witness");
    for (int i = 0; i < n; i++) {
        if (u[i] == LRE_DOMAIN_PAYLOAD) { out[i] = HEAD_PAYLOAD_SLOT; continue; }
        DCHECK(u[i] >= 0x20 && u[i] < 0x80, "a string domain over an ASCII alphabet proposed a unit past it");
        out[i] = (char)u[i];
    }
    out[n] = 0;
    return out;
}

/* One tuple a composition carries as `name=value&`: its value URL §5.2 application/x-www-form-urlencoded
   serialized (the urlencoded percent-encode set over it), or, until that is known, the domain it is searched in.
   Both owned. */
typedef struct { char *name; char *val; LREDomain *dom; } ComposeTuple;

/* A value a URL component holds so that every facet a flow filed on its read holds (compose_capture states
   which), captured from that flow's facets and composed by searching: the base's domain, then each tuple's, then the
   assembly, whose bytes the base's domain checks again one unit a step. Its state is its members' and its
   searches', and is plain bytes (concolic_compose_write), so a composition rests between any two of its units
   and resumes from those bytes. */
struct ConcolicCompose {
    char pre;             /* the component's prefix, the base domain's lead; 0 for none */
    int stage;            /* 0 the base's search, 1 + i tuple i's, 1 + ntup the assembly, 2 + ntup composed */
    int none;             /* a search found no witness, or the assembly was refused: no value */
    LREDomain *base;      /* owned until the assembly */
    char *head;           /* the base's witness once found, owned */
    ComposeTuple *tup;
    int ntup;
    char *asmb;           /* the assembled bytes, prefix included, owned, while the base's domain checks them */
    char *out;            /* the composed value without the prefix, owned, once composed */
    DomainCapture cap;    /* a template's alone (concolic_compose_around): the capture its payload is read by */
};

/* Whether injection identity `at` is derived of the String whose own is `of`: a source's name, or a derivation's shape. */
static int derived_of(const char *at, const char *of)
{
    size_t n = strlen(of);

    return !strncmp(at, of, n) || concolic_src_within(at, of, n);
}

static InputFact input_fact_of(const char *src, const char *ident);
static int g_probed_n;
static int probed_row(const char *src);
static void probed_read(const char *src);
static void probed_see(JSContext *ctx, const char *ident, JSValueConst example);
/* The text the comparisons the path made of a tuple's value `vid` ask it to have (solver/input_text.h), malloc'd; NULL where it
   made none that an empty value fails, or asked a program or a search of it too, which its string domain answers. */
static char *tuple_value_asked(const char *vid)
{
    int n = 0, nr = 0;
    InputFact f;
    char *text;

    if (!vid || sub_read(vid, &n) || rx_read(vid, &nr)) return NULL;
    f = input_fact_of("", vid);
    text = input_text_of(&f, 1, 0);
    if (text && !*text) { free(text); return NULL; }
    return text;
}

/* The identity of the String base row `row` is composed as: its own read, or for a state row the first of its pieces
   (piece_file), with `at` the longest that `at` is derived of. Owned. */
static char *composed_read_ident(int row, const char *at)
{
    char *ident = base_read_ident(row), *out;
    const SubFacet *ps = NULL;
    int n = 0, best = -1;

    if (row_is_state(row)) ps = pieces_filed(row, &n);
    for (int i = 0; i < n; i++) {
        size_t len = strlen(ps[i].tok);

        if (at && !derived_of(at, ps[i].tok)) continue;
        if (best < 0 || (at && len > strlen(ps[best].tok))) best = i;
    }
    if (best < 0) return ident;
    free(ident);
    out = reclaim_strdup(ps[best].vid);
    CHECK(out, "concolic: OOM naming a composed String");
    return out;
}

void concolic_compose_free(ConcolicCompose *c)
{
    if (!c) return;
    lre_domain_free(c->base);
    for (int i = 0; i < c->ntup; i++) { free(c->tup[i].name); free(c->tup[i].val); lre_domain_free(c->tup[i].dom); }
    free(c->tup);
    free(c->head);
    free(c->asmb);
    free(c->out);
    free(c);
}

/* The value base row `row` must hold so that every facet the running flow filed on its read holds, without the
   component's prefix, captured to be composed (concolic_compose_step): the string domain's witness (domain_of), a
   head an unknown continuation follows where `open_tail`, else the whole value; then each tuple the path holds
   its list to carry as `name=value&`, its value the String a keyed row of that name is pinned to, else one meeting
   the facets the path filed on the value get(name) answered (`vid`), else a filler. With a `root` the payload
   rides this base, so a tuple the delivery itself carries is left out (tuple_delivered); with none, every held
   tuple is composed. NULL where a member holds a unit the alphabet cannot spell, which admits no value.
   Browser state (SRC_DELIVER_STATE) is composed as one String its path asked something of that this visit's state does
   not answer (composed_read_ident): the state standing as that piece alone.
   Named residual. Not covered: state of which the path asks two pieces (two cookies, two members of one item). Next
   diff builds: the store's own separator between their compositions. Absence shows as: a search over a cookie, with
   `substituted` over 0 and `sinkStrings` 0, on a page that reads two. */
static ConcolicCompose *compose_capture(int row, const char *root, int open_tail, int *unread, const char *at,
                                        DomainCapture *cap)
{
    int nt = 0;
    const SubFacet *ts;
    char pre = g_srcs[row].prefix, *ident = composed_read_ident(row, at);
    uint32_t pairs[2 * URL_COMPONENT_UNIT_PAIRS];
    /* A path's `/` is in every value, so it is a unit the String must begin with; the other delimiters are the
       domain's lead, which an empty component leaves out. */
    LREDomain *d = domain_of(ident, pre && pre != '/' ? (uint32_t)(unsigned char)pre : LRE_DOMAIN_NO_LEAD, open_tail,
                             pairs, row_units(row, pairs), DOMAIN_UNITS, unread, at, cap);
    ConcolicCompose *c;

    free(ident);
    if (!d) return NULL;
    if (pre == '/') {
        const uint32_t slash = '/';

        CHECK(lre_domain_add_token(d, &slash, 1, /*holds*/ 1, /*last*/ 0, /*start*/ 0, 0, 0) >= 0,
              "concolic: OOM beginning a path's string domain");
    }
    c = reclaim_calloc(1, sizeof *c);
    CHECK(c, "concolic: OOM capturing a composition");
    c->pre = pre;
    c->base = d;
    ts = tuple_read(g_srcs[row].src, &nt);
    /* URL §5.1's parse yields one tuple per `&`-separated sequence, so a `&` follows the last one and the
       payload is the next. §6.2's get answers the first tuple of a name, so a filler ahead of a delivered tuple
       would shadow the delivered value. */
    for (int i = 0; i < nt; i++) {
        const Cons *pin = NULL;
        ComposeTuple *t;

        if (!ts[i].holds || (root && tuple_delivered(root, row, ts[i].tok))) continue;
        c->tup = reclaim_realloc(c->tup, (size_t)(c->ntup + 1) * sizeof *c->tup);
        CHECK(c->tup, "concolic: OOM capturing a composition's tuples");
        t = &c->tup[c->ntup++];
        *t = (ComposeTuple){ reclaim_strdup(ts[i].tok), NULL, NULL };
        CHECK(t->name, "concolic: OOM capturing a composition's tuple");
        for (int k = 0; k < g_srcs_n && !pin; k++)
            if (g_srcs[k].key && g_srcs[k].parent && !strcmp(g_srcs[k].parent, g_srcs[row].src) &&
                !strcmp(g_srcs[k].key, ts[i].tok))
                pin = cons_find(g_srcs[k].src);
        char *asked = pin && pin->val ? NULL : tuple_value_asked(ts[i].vid);
        const char *text = pin && pin->val && pin->valkind == (signed char)CONCOLIC_LIT_STRING ? pin->val : asked;

        if (text) {
            DCHECK(g_tuple_serialize != NULL, "a tuple was composed with no URL §5.2 serializer registered");
            t->val = g_tuple_serialize(text, strlen(text));
            CHECK(t->val, "concolic: OOM serializing a tuple's value");
            free(asked);
        } else {
            /* The serializer encodes every unit, so the value's own alphabet is every printable one. */
            const uint32_t any[2] = { 0x20, 0x7E };

            if (!(t->dom = domain_of(ts[i].vid, LRE_DOMAIN_NO_LEAD, 0, any, 1, DOMAIN_UNITS, unread, NULL, NULL))) {
                concolic_compose_free(c);
                return NULL;
            }
        }
    }
    return c;
}

/* The assembly: the base's witness, the lead alone where it is empty, then each tuple. Anything after the lead
   is checked against the base's domain again (lre_domain_check_begin), since a tuple's bytes follow the head the
   search proposed; answers whether a check was begun, else the value is composed. */
static int compose_assemble(ConcolicCompose *c)
{
    size_t len = strlen(c->head), cap = len + 2, pl = c->pre ? 1u : 0u;
    char *b;

    for (int i = 0; i < c->ntup; i++) cap += strlen(c->tup[i].name) + strlen(c->tup[i].val) + 3;
    b = reclaim_malloc(cap);
    CHECK(b, "concolic: OOM composing a URL component");
    memcpy(b, c->head, len + 1);
    if (c->pre && !len) { b[len++] = c->pre; b[len] = 0; }
    for (int i = 0; i < c->ntup; i++) {
        size_t tn = strlen(c->tup[i].name), vn = strlen(c->tup[i].val);

        if (len > pl && b[len - 1] != '&') b[len++] = '&';
        memcpy(b + len, c->tup[i].name, tn);
        len += tn;
        b[len++] = '=';
        memcpy(b + len, c->tup[i].val, vn);
        len += vn;
        b[len++] = '&';
        b[len] = 0;
    }
    c->asmb = b;
    /* The search read the payload in its place, which the text does not hold. */
    if (len > pl && !concolic_head_is_payloads(b)) {
        uint32_t *u = reclaim_malloc(len * sizeof *u);

        CHECK(u, "concolic: OOM reading a composed value into a string domain");
        for (size_t i = 0; i < len; i++) u[i] = (unsigned char)b[i];
        CHECK(lre_domain_check_begin(c->base, u, (int)len) == 0, "concolic: OOM checking a composed value");
        free(u);
        return 1;
    }
    return 0;
}

/* The composed value, once the check (where one was begun) answered `holds`. */
static void compose_finish(ConcolicCompose *c, int holds)
{
    if (holds) {
        c->out = reclaim_strdup(c->asmb + (c->pre ? 1 : 0));
        CHECK(c->out, "concolic: OOM composing a URL component");
    } else {
        c->none = 1;
    }
    free(c->asmb);
    c->asmb = NULL;
    lre_domain_free(c->base);
    c->base = NULL;
    c->stage = c->ntup + 2;
}

/* `words` of a composition's search charged to the running flow's clock, counted with the span's own CPU. */
static void compose_charge(ThreadWorkSpan *tw, uint64_t words)
{
    thread_work_end(tw, THREAD_WORK_STRING_DOMAIN, words);
    thread_work_charge(THREAD_WORK_STRING_DOMAIN, words);
}

/* Runs `c` one unit at a time until it is composed: a search's unit (lre_domain_step), a found witness taken, or
   a unit of the assembly. Each unit's work is the running flow's and a rest is offered after it; 1 composed, 0
   when the policy took the thread. */
static int compose_run(ConcolicCompose *c)
{
    while (c->stage <= c->ntup + 1 && !c->none) {
        LREDomain *d = c->stage == 0 ? c->base : c->stage <= c->ntup ? c->tup[c->stage - 1].dom : NULL;
        ThreadWorkSpan tw;
        uint64_t w0;
        int r;

        if (c->stage > 0 && c->stage <= c->ntup && !d) { c->stage++; continue; }   /* a pinned tuple's value */
        thread_work_begin(&tw);
        if (!d) {
            /* The assembly's units: the bytes and the check's begin, then one unit of the check a step. */
            w0 = lre_domain_work(c->base);
            r = c->asmb ? lre_domain_check_step(c->base) : compose_assemble(c) ? LRE_RET_YIELD : 1;
            compose_charge(&tw, lre_domain_work(c->base) - w0);
            CHECK(r != LRE_RET_MEMORY_ERROR, "concolic: OOM checking a composed value");
            if (r != LRE_RET_YIELD) { compose_finish(c, r); break; }
            if (JS_FlowCompileOffer()) return 0;
            continue;
        }
        w0 = lre_domain_work(d);
        r = lre_domain_step(d);
        compose_charge(&tw, lre_domain_work(d) - w0);
        CHECK(r != LRE_RET_MEMORY_ERROR, "concolic: OOM searching a string domain");
        if (r == LRE_RET_YIELD) {
            if (JS_FlowCompileOffer()) return 0;
            continue;
        }
        if (r == 0) { c->none = 1; break; }
        if (c->stage == 0) {
            c->head = domain_spelled(d);
        } else {
            ComposeTuple *t = &c->tup[c->stage - 1];
            char *v = domain_spelled(d);

            if (!*v) { free(v); v = reclaim_strdup("x"); CHECK(v, "concolic: OOM composing a tuple's value"); }
            DCHECK(g_tuple_serialize != NULL, "a tuple was composed with no URL §5.2 serializer registered");
            t->val = g_tuple_serialize(v, strlen(v));
            CHECK(t->val, "concolic: OOM serializing a tuple's value");
            free(v);
            lre_domain_free(t->dom);
            t->dom = NULL;
        }
        c->stage++;
    }
    return 1;
}

int concolic_compose_step(ConcolicCompose *c)
{
    DCHECK(c != NULL && c->stage <= c->ntup + 1 && !c->none, "a composition was stepped that is composed");
    return compose_run(c);
}

int concolic_compose_done(const ConcolicCompose *c)
{
    return c->none || c->stage > c->ntup + 1;
}

char *concolic_compose_result(const ConcolicCompose *c)
{
    char *out;

    DCHECK(concolic_compose_done(c), "a composition's value was asked before it was composed");
    if (c->none) return NULL;
    out = reclaim_strdup(c->out);
    CHECK(out, "concolic: OOM handing out a composed value");
    return out;
}

/* ---- A composition's state as bytes: the members and searches lre_domain_write spells, the tuples, the stage. */

static void compose_put(uint8_t **b, size_t *n, const void *p, size_t k)
{
    uint8_t *g = reclaim_realloc(*b, *n + k + 1);

    CHECK(g, "concolic: OOM writing a composition's state");
    memcpy(g + *n, p, k);
    *n += k;
    *b = g;
}

static void compose_put32(uint8_t **b, size_t *n, uint32_t v)
{
    uint8_t w[4] = { (uint8_t)v, (uint8_t)(v >> 8), (uint8_t)(v >> 16), (uint8_t)(v >> 24) };

    compose_put(b, n, w, 4);
}

/* A string, or its absence (UINT32_MAX). */
static void compose_put_str(uint8_t **b, size_t *n, const char *s)
{
    compose_put32(b, n, s ? (uint32_t)strlen(s) : UINT32_MAX);
    if (s) compose_put(b, n, s, strlen(s));
}

static void compose_put_dom(uint8_t **b, size_t *n, const LREDomain *d)
{
    compose_put32(b, n, d != NULL);
    if (d) CHECK(lre_domain_write(d, b, n) == 0, "concolic: OOM writing a string domain's state");
}

void concolic_compose_write(const ConcolicCompose *c, uint8_t **buf, size_t *len)
{
    DCHECK(c && !concolic_compose_done(c), "a composed composition was written as a state to resume");
    compose_put32(buf, len, 0x504D4343u);   /* "CCMP" */
    compose_put32(buf, len, (uint32_t)(unsigned char)c->pre);
    compose_put32(buf, len, (uint32_t)c->stage);
    compose_put_dom(buf, len, c->base);
    compose_put_str(buf, len, c->head);
    compose_put_str(buf, len, c->asmb);
    compose_put32(buf, len, (uint32_t)c->ntup);
    for (int i = 0; i < c->ntup; i++) {
        compose_put_str(buf, len, c->tup[i].name);
        compose_put_str(buf, len, c->tup[i].val);
        compose_put_dom(buf, len, c->tup[i].dom);
    }
}

/* The state is the host's own record of a composition, written by this file: bytes it did not write are a
   corrupted record, not input. */
static uint32_t compose_get32(const uint8_t **p, const uint8_t *end)
{
    uint32_t v;

    CHECK(end - *p >= 4, "concolic: a composition's state ends inside a field");
    v = (uint32_t)(*p)[0] | (uint32_t)(*p)[1] << 8 | (uint32_t)(*p)[2] << 16 | (uint32_t)(*p)[3] << 24;
    *p += 4;
    return v;
}

static char *compose_get_str(const uint8_t **p, const uint8_t *end)
{
    uint32_t n = compose_get32(p, end);
    char *s;

    if (n == UINT32_MAX) return NULL;
    CHECK((size_t)(end - *p) >= n, "concolic: a composition's state ends inside a string");
    s = reclaim_malloc((size_t)n + 1);
    CHECK(s, "concolic: OOM reading a composition's state");
    memcpy(s, *p, n);
    s[n] = 0;
    *p += n;
    return s;
}

static LREDomain *compose_get_dom(const uint8_t **p, const uint8_t *end)
{
    LREDomain *d;
    int err;

    if (!compose_get32(p, end)) return NULL;
    d = lre_domain_read(p, end, &err);
    CHECK(d || err != LRE_RET_MEMORY_ERROR, "concolic: OOM reading a string domain's state");
    CHECK(d, "concolic: a composition's state holds a string domain lre_domain_write did not write");
    return d;
}

ConcolicCompose *concolic_compose_read(const uint8_t **p, const uint8_t *end)
{
    ConcolicCompose *c = reclaim_calloc(1, sizeof *c);
    uint32_t n;

    CHECK(c, "concolic: OOM reading a composition's state");
    CHECK(compose_get32(p, end) == 0x504D4343u, "concolic: bytes read as a composition's state are not one");
    c->pre = (char)compose_get32(p, end);
    c->stage = (int)compose_get32(p, end);
    c->base = compose_get_dom(p, end);
    c->head = compose_get_str(p, end);
    c->asmb = compose_get_str(p, end);
    n = compose_get32(p, end);
    CHECK(n <= (uint32_t)(end - *p) / 12, "concolic: a composition's state counts more tuples than it holds");
    c->ntup = (int)n;
    c->tup = reclaim_calloc(n ? n : 1, sizeof *c->tup);
    CHECK(c->tup, "concolic: OOM reading a composition's state");
    for (uint32_t i = 0; i < n; i++) {
        c->tup[i].name = compose_get_str(p, end);
        c->tup[i].val = compose_get_str(p, end);
        c->tup[i].dom = compose_get_dom(p, end);
        CHECK(c->tup[i].name && !c->tup[i].val != !c->tup[i].dom,
              "concolic: a composition's tuple holds no name, or both or neither of a value and a domain");
    }
    CHECK(c->stage >= 0 && c->stage <= c->ntup + 1 && !!c->base && (c->stage == 0) == !c->head &&
              (!c->asmb || c->stage == c->ntup + 1),
          "concolic: a composition's state stands at no unit it has, or without the base it reads");
    return c;
}

size_t concolic_compose_bytes(const ConcolicCompose *c)
{
    size_t n = c_alloc_block(c) + c_alloc_block(c->tup) + c_alloc_block(c->head) + c_alloc_block(c->asmb) +
               c_alloc_block(c->out);

    if (c->base) n += lre_domain_bytes(c->base);
    for (int i = 0; i < c->ntup; i++) {
        n += c_alloc_block(c->tup[i].name) + c_alloc_block(c->tup[i].val);
        if (c->tup[i].dom) n += lre_domain_bytes(c->tup[i].dom);
    }
    return n;
}

/* A copy of the composition `c` (NULL for none), unstepped or not, through its written state. */
static ConcolicCompose *prop_pending_copy(const ConcolicCompose *c)
{
    uint8_t *b = NULL;
    size_t n = 0;
    const uint8_t *p;
    ConcolicCompose *out;

    if (!c) return NULL;
    concolic_compose_write(c, &b, &n);
    p = b;
    out = concolic_compose_read(&p, b + n);
    CHECK(p == b + n, "concolic: a proposal's state read back short of what was written");
    free(b);
    return out;
}

/* Whether base row `row` is a component of the victim's own address that a getter reads (§7.2.4's search and
   hash): the rows whose string domain proposes. */
static int propose_base(int row)
{
    return row >= 0 && !g_srcs[row].parent && g_srcs[row].deliver == SRC_DELIVER_ADDRESS && g_srcs[row].prefix &&
           facet_row(row) != row;
}

/* The base row whose getter read is the value with identity `read`, or -1. */
static int propose_row(const char *read)
{
    for (int row = 0; row < g_srcs_n; row++) {
        char *ident;
        int hit;

        if (!propose_base(row)) continue;
        ident = base_read_ident(row);
        hit = !strcmp(ident, read);
        free(ident);
        if (hit) return row;
    }
    return -1;
}

/* A component the world delivers answers its delivery; every other read of a candidate's world takes the proposal its
   exploring flow took, as concolic_propose_present's does, since the candidate replays that flow's path. */
char *concolic_propose_read(JSValueConst v)
{
    const Concolic *c = JS_GetConcolicRecord(v);
    const char *base;
    int row;

    if (!c || !c->root || !flow_running() || root_declared_count(c->root) != 1) return NULL;
    base = concolic_delivery_base(c->root);
    row = base ? src_row(base, strlen(base)) : -1;
    return propose_base(row) && !concolic_src_delivering(g_srcs[row].src) ? base_read_ident(row) : NULL;
}

int concolic_read_facets(const char *read)
{
    int ns = 0, nr = 0;

    sub_read(read, &ns);
    rx_read(read, &nr);
    return ns + nr;
}

/* The proposal this path filed for `src`, dropped. */
static void prop_drop(const char *src)
{
    const Cons *e = cons_find(src);
    Cons *w;

    if (!e || !e->prop) return;
    w = cons_entry(src);
    free(w->prop);
    w->prop = NULL;
}

/* `val` (consumed) filed as `src`'s proposal, and as the proposal its path chose, which a sighting's witness lists
   from here (the caller marks the path pinned). */
static void prop_file(const char *src, char *val)
{
    Cons *e = cons_entry(src);
    int listed = cons_witnessed(e);
    char *chose;

    if (!listed) cons_head_wit_reserve();
    chose = reclaim_strdup(val);
    CHECK(chose, "concolic: OOM recording a chosen proposal");
    free(e->prop);
    e->prop = val;
    free(e->prop_chose);
    e->prop_chose = chose;
    if (!listed) cons_head_wit_insert((int)(e - g_pins));
}

/* The composition is captured here, from every facet this path filed on the read, and searched later as the flow's
   own work. Named residual. Not covered: a program the domain cannot read (a lookaround, a backreference), and a
   facet this path filed on a derivation of the read (`location.hash.slice(1)`), neither of which the witness is
   checked against without re-running the program that read it. Next diff builds: the proposal delivered at the
   component from the baseline, so the page's own operations decide every arm. Absence shows as: a read with such a
   facet answers no example on the arm, and core/dom/document.c's unknown-address DFAIL names an address over it. */
void concolic_propose(const char *read, int nonempty)
{
    int row = propose_row(read), unread = 0;
    ConcolicCompose *c;

    DCHECKF(row >= 0, "a proposal was asked over `%s`, which is no getter read of an address component", read);
    if (row < 0) return;
    prop_drop(g_srcs[row].src);
    prop_drop(g_srcs[facet_row(row)].src);
    concolic_compose_free(g_prop_pending);
    free(g_prop_src);
    free(g_prop_read);
    g_prop_pending = NULL;
    g_prop_src = NULL;
    g_prop_read = NULL;
    c = compose_capture(row, NULL, 0, &unread, NULL, NULL);
    if (c && nonempty) lre_domain_set_nonempty(c->base);
    if (!c || unread) {
        concolic_compose_free(c);
        return;
    }
    g_prop_pending = c;
    g_prop_src = reclaim_strdup(g_srcs[row].src);
    CHECK(g_prop_src, "concolic: OOM naming a proposal's component");
}

/* See concolic.h. The read's identity is the source's own (`s` over its src), whose facets and exclusions the
   string domain reads, over every printable ASCII unit; the composition has no lead and no tuples. */
int concolic_propose_present(JSValueConst v)
{
    const uint32_t any[2] = { 0x20, 0x7E };
    const Concolic *c = JS_GetConcolicRecord(v);
    const Flow *f = flow_running();
    ConcolicExState st;
    ConcolicCompose *comp;
    LREDomain *d;
    int unread = 0;

    DCHECK(c != NULL && c->src_self && CSRC(c) && c->ident,
           "a present arm's proposal was asked of a value that is not a source's own read — only a read names the "
           "source whose example a proposal replaces");
    /* A source the world delivers answers its delivery; every other read of a candidate's world takes the
       proposal its exploring flow took, since the candidate replays that flow's path. */
    if (!c || !c->src_self || !CSRC(c) || !c->ident || !f || concolic_src_delivering(CSRC(c))) return 0;
    st = concolic_example_state(v);
    if ((st != CONCOLIC_EX_NONE && st != CONCOLIC_EX_CONTRADICTED) || !(concolic_operand_types(v) & CONCOLIC_TYF_STRING))
        return 0;
    prop_drop(CSRC(c));
    concolic_compose_free(g_prop_pending);
    free(g_prop_src);
    free(g_prop_read);
    g_prop_pending = NULL;
    g_prop_src = NULL;
    g_prop_read = NULL;
    d = domain_of(c->ident, LRE_DOMAIN_NO_LEAD, 0, any, 1, DOMAIN_UNITS, &unread, NULL, NULL);
    if (!d || unread) {
        lre_domain_free(d);
        return 0;
    }
    comp = reclaim_calloc(1, sizeof *comp);
    CHECK(comp, "concolic: OOM capturing a present arm's proposal");
    comp->base = d;
    g_prop_pending = comp;
    g_prop_src = reclaim_strdup(CSRC(c));
    g_prop_read = reclaim_strdup(c->ident);
    CHECK(g_prop_src && g_prop_read, "concolic: OOM naming a proposal's source");
    return 1;
}

int concolic_reads_source(JSValueConst v)
{
    const Concolic *c = JS_GetConcolicRecord(v);

    return c && c->src_self && CSRC(c) && c->ident;
}

int concolic_propose_pending(void) { return g_prop_pending != NULL; }

/* For an address component the getter answers the component's prefix and value, or "" for an empty query or fragment
   (§7.2.4's search and hash getters step 2); any other source (concolic_propose_present) answers the value itself. A
   witness the path excluded by an equality is refused: the domain holds no member for a whole value the String
   must not be, "" apart. Filing it is the engine choosing bytes, so the path is marked pinned as a pin's is. */
int concolic_propose_step(void)
{
    char *val, *got, *read;
    const char *const *ex;
    int row, n = 0, excluded = 0;
    size_t vn;

    DCHECK(g_prop_pending != NULL && g_prop_src != NULL, "a proposal was stepped with none pending");
    if (!concolic_compose_step(g_prop_pending)) return 0;
    val = concolic_compose_result(g_prop_pending);
    concolic_compose_free(g_prop_pending);
    g_prop_pending = NULL;
    row = src_row(g_prop_src, strlen(g_prop_src));
    if (val && !propose_base(row)) {
        DCHECK(g_prop_read != NULL, "a source's proposal was stepped with no read to check its exclusions against");
        ex = concolic_excluded(g_prop_read, &n);
        for (int i = 0; i < n; i++) excluded |= !strcmp(ex[i], val);
        if (!excluded) {
            prop_file(g_prop_src, val);
            val = NULL;
            g_prop_any = 1;
            flow_mark_pinned_value();
        }
    } else if (val) {
        vn = strlen(val);
        got = reclaim_malloc(vn + 2);
        CHECK(got, "concolic: OOM spelling a proposal's getter read");
        got[0] = 0;
        if (vn || g_srcs[row].prefix == '/') got[0] = g_srcs[row].prefix;   /* a path's `/` is never left out */
        memcpy(got + (got[0] ? 1 : 0), val, vn + 1);
        read = base_read_ident(row);
        ex = concolic_excluded(read, &n);
        for (int i = 0; i < n; i++) excluded |= !strcmp(ex[i], got);
        free(read);
        if (!excluded) {
            prop_file(g_srcs[row].src, val);
            prop_file(g_srcs[facet_row(row)].src, got);
            val = got = NULL;
            g_prop_any = 1;
            flow_mark_pinned_value();
        }
        free(got);
    }
    free(val);
    free(g_prop_src);
    free(g_prop_read);
    g_prop_src = NULL;
    g_prop_read = NULL;
    return 1;
}

#if APICLIENT_DEV
/* Whether `a` and `b` are both Strings of the same code units. */
static int str_value_eq(JSContext *ctx, JSValueConst a, JSValueConst b)
{
    const char *x, *y;
    size_t xn, yn;
    int eq;

    if (!JS_IsString(a) || !JS_IsString(b)) return 0;
    x = JS_ToCStringLen(ctx, &xn, a);
    y = JS_ToCStringLen(ctx, &yn, b);
    CHECK(x && y, "concolic: OOM comparing two Strings");
    eq = xn == yn && !memcmp(x, y, xn);
    JS_FreeCString(ctx, x);
    JS_FreeCString(ctx, y);
    return eq;
}
#endif

/* The example `src`'s proposal gives a read of it, or JS_UNINITIALIZED where this path filed none. */
static JSValue prop_of(JSContext *ctx, const char *src)
{
    const Cons *e;
    JSValue v;

    if (!g_prop_any || !src || !(e = cons_find(src)) || !e->prop) return JS_UNINITIALIZED;
    v = JS_NewString(ctx, e->prop);
    CHECK(!JS_IsException(v), "concolic: OOM spelling a proposal");
    return v;
}

char *concolic_compose_ident(const ConcolicCompose *c)
{
    static const char hex[] = "0123456789abcdef";
    uint8_t *b = NULL;
    size_t n = 0;
    char *h, *out;
    const char *f[1];

    if (!c) return reclaim_strdup("");
    DCHECK(c->stage == 0 && !c->head && lre_domain_work(c->base) == 0,
           "a composition's identity was asked after it stepped — it names the members it was captured with");
    concolic_compose_write(c, &b, &n);
    h = reclaim_malloc(2 * n + 1);
    CHECK(h, "concolic: OOM naming a composition");
    for (size_t i = 0; i < n; i++) { h[2 * i] = hex[b[i] >> 4]; h[2 * i + 1] = hex[b[i] & 15]; }
    h[2 * n] = 0;
    free(b);
    f[0] = h;
    out = concolic_ident_compose("compose", f, 1);
    free(h);
    return out;
}

/* Whether the running flow filed any facet on the String base row `row` is composed as (`*prog` set where a program is among
   them) or on its list's tuples. */
static int base_faceted(int row, int *prog)
{
    char *ident = composed_read_ident(row, NULL);
    int n = 0, nr = 0, nt = 0, np = 0;

    (void)sub_read(ident, &n);
    (void)rx_read(ident, &nr);
    free(ident);
    (void)tuple_read(g_srcs[row].src, &nt);
    if (prog) *prog = nr > 0;
    if (row_is_state(row)) return pieces_filed(row, &np) != NULL;
    return n || nr || nt;
}

/* The base row a URL-carried `root`, or one over browser state, is delivered through, or -1. */
static int url_base_row(const char *root)
{
    int row = root ? root_declared_row(root) : -1;

    while (row >= 0 && g_srcs[row].parent) row = src_row(g_srcs[row].parent, strlen(g_srcs[row].parent));
    return row >= 0 && (root_carrier(root) == CARRIER_URL || row_is_state(row)) ? row : -1;
}

ConcolicCompose *concolic_compose_head(const char *root, const char *at)
{
    int row = url_base_row(root);

    return row >= 0 && base_faceted(row, NULL) ? compose_capture(row, root, 1, NULL, at, NULL) : NULL;
}

ConcolicCompose *concolic_compose_around(const char *root, const char *at, int *captured)
{
    int row = url_base_row(root), prog = 0;
    DomainCapture cap = { -1, 0 };
    ConcolicCompose *c;

    *captured = 0;
    if (row < 0 || !base_faceted(row, &prog) || !prog) return NULL;
    c = compose_capture(row, root, 0, NULL, at, &cap);
    if (c && c->ntup) { concolic_compose_free(c); c = NULL; }
    if (!c) return NULL;
    c->cap = cap;
    *captured = cap.prog >= 0;
    return c;
}

ConcolicCompose *concolic_compose_payload(const ConcolicCompose *tmpl, const char *root, const char *payload, int lead)
{
    char *bytes = lead_join(lead, payload), *read = NULL;
    int row = row_chain_walk(root, &bytes, 0), n = 0;
    size_t len = 0, at;
    ConcolicCompose *c = NULL;
    uint32_t *u;

    DCHECK(row >= 0 && !g_srcs[row].parent && tmpl != NULL, "a payload was composed for a root no address carries");
    if (bytes) read = deliver_value(g_srcs[row].src, g_srcs[row].src, bytes, &len);
    at = len && g_srcs[row].prefix && read[0] == g_srcs[row].prefix;
    u = reclaim_malloc((len + 1) * sizeof *u);
    CHECK(u, "concolic: OOM reading a payload into a string domain");
    for (; at < len && (unsigned char)read[at] < 0x80; at++) u[n++] = (unsigned char)read[at];
    if (n && at == len) {   /* the page reads ASCII, which the component's encoding answers */
        c = prop_pending_copy(tmpl);
        CHECK(lre_domain_set_payload(c->base, u, n, tmpl->cap.prog, tmpl->cap.group) == 0,
              "concolic: OOM putting a payload in a string domain");
    }
    free(u);
    free(read);
    free(bytes);
    return c;
}

ConcolicCompose *concolic_compose_value(const char *root)
{
    int row = url_base_row(root), prog = 0;

    return row >= 0 && base_faceted(row, &prog) && prog ? compose_capture(row, NULL, 0, NULL, NULL, NULL) : NULL;
}

/* Adds the pattern `pat` to `d`, a member a value must match, or must not where `holds` is 0. */
static void domain_add_pattern(LREDomain *d, const char *pat, int holds)
{
    ThreadWorkAnalysis span;
    char err[64];
    uint8_t *prog;
    int len, r;

    thread_work_analysis_begin(&span);   /* the solver's own compile, no work of the path */
    prog = lre_compile(&len, err, sizeof err, pat, strlen(pat), 0, g_agent_ctx);
    thread_work_analysis_end(&span);
    CHECKF(prog != NULL, "concolic: the pattern `%s` of a string domain did not compile: %s", pat, err);
    r = lre_domain_add_program(d, prog, len, holds);
    CHECK(r >= 0, "concolic: OOM adding a pattern to a string domain");
    DCHECKF(r == 1, "the pattern `%s` this file wrote is one a regular automaton cannot read", pat);
    js_free(g_agent_ctx, prog);
}

/* Appends `tok` to the pattern `pat` as the units it is. */
static void pattern_units(HeadBuf *pat, const char *tok)
{
    for (; *tok; tok++) {
        head_reserve(pat, 4);
        pat->len += (size_t)snprintf(pat->b + pat->len, 5, "\\x%02x", (unsigned char)*tok);
    }
}

/* Adds to `d` the §22.1.3 String.prototype predicates (startsWith, endsWith, includes) the running flow decided on the
   String whose identity is `ident`. */
static void domain_add_predicates(LREDomain *d, const char *ident)
{
    int n;
    const ConcolicPred *p = concolic_strpred_read(ident, &n);

    for (int i = 0; i < n; i++) {
        int start = !strcmp(p[i].method, "startsWith"), end = !strcmp(p[i].method, "endsWith");
        HeadBuf pat = { reclaim_malloc(16), 0, 16 };

        CHECK(pat.b, "concolic: OOM spelling a predicate's pattern");
        if ((start || end || !strcmp(p[i].method, "includes")) && p[i].nargs == 1 && p[i].args[0]) {
            if (start) pat.b[pat.len++] = '^';
            pat.b[pat.len] = 0;
            pattern_units(&pat, p[i].args[0]);
            head_reserve(&pat, 1);
            if (end) pat.b[pat.len++] = '$';
            pat.b[pat.len] = 0;
            domain_add_pattern(d, pat.b, p[i].holds);
        }
        free(pat.b);
    }
}

/* A letter no RegExp among the programs `rx` names, nor any predicate over `ident`, or 0: an admitted value holds it
   only where the check leaves that unit open. */
static char origin_free_letter(const char *ident, const RxFacet *rx, int nrx)
{
    int np;
    const ConcolicPred *p = concolic_strpred_read(ident, &np);

    for (const char *l = "xqzjkvwyubfghdplcnmrstaoie"; *l; l++) {
        const char both[3] = { *l, (char)(*l - 32), 0 };
        int named = 0;

        for (int i = 0; i < nrx && !named; i++) named = !rx[i].name || strpbrk(rx[i].name, both) != NULL;
        for (int i = 0; i < np && !named; i++)
            for (int k = 0; k < p[i].nargs && !named; k++) named = p[i].args[k] && strpbrk(p[i].args[k], both);
        if (!named) return *l;
    }
    return 0;
}

int concolic_path_origins(const char *src, void (*cb)(void *ud, ConcolicCompose *c), void *ud)
{
    static const char LABELS[] = "([a-z0-9]([a-z0-9-]*[a-z0-9])?\\.)*";
    static const char *const SCHEME[] = { "https", "http" };
    /* The units of a serialized tuple origin with a domain host (HTML §7.1.1 Origins), a `.` tried first where a check
       leaves a unit open, as its own unescaped one was meant. */
    static const char UNITS[] = ".xabcdefghijklmnopqrstuvwyz0123456789";
    static const uint32_t carried[4] = { '-', ':', 'a', 'z' };
    int row = src_row(src, strlen(src)), nrx = 0, found = 0;
    const RxFacet *rx;
    char *ident, letter;

    DCHECKF(row >= 0 && g_srcs[row].principal && cb, "the origins of `%s` were asked, which no component declares a "
                                                     "principal, or for no one to take them", src);
    ident = base_read_ident(row);
    rx = rx_read(ident, &nrx);
    letter = nrx ? origin_free_letter(ident, rx, nrx) : 0;
    for (int i = 0; nrx && i < 4; i++) {
        HeadBuf pat = { reclaim_malloc(256), 0, 256 };
        ConcolicCompose *c;
        LREDomain *d;

        CHECK(pat.b, "concolic: OOM spelling an attacker's origin");
        if (i & 1 && !letter) { free(pat.b); continue; }
        pat.len = (size_t)snprintf(pat.b, pat.cap, "^%s:\\/\\/%s", SCHEME[i / 2], LABELS);
        if (i & 1) {
            head_reserve(&pat, 64);
            pat.len += (size_t)snprintf(pat.b + pat.len, 64, "([a-z0-9][a-z0-9-]*)?%c([a-z0-9-]*[a-z0-9])?\\.[a-z]{2,}$",
                                        letter);
        } else {
            pattern_units(&pat, concolic_attacker_site());
            head_reserve(&pat, 1);
            pat.b[pat.len++] = '$';
            pat.b[pat.len] = 0;
        }
        d = domain_of(ident, LRE_DOMAIN_NO_LEAD, 0, carried, 2, UNITS, NULL, NULL, NULL);
        if (d) {
            domain_add_predicates(d, ident);
            domain_add_pattern(d, pat.b, 1);
            c = reclaim_calloc(1, sizeof *c);
            CHECK(c, "concolic: OOM capturing an origin's composition");
            c->base = d;
            cb(ud, c);
            found++;
        }
        free(pat.b);
    }
    free(ident);
    return found;
}


/* Whether the store of row `row` can hold `bytes`: anything, but for a state row's refused units. */
static int state_holds(int row, const char *bytes)
{
    return !row_is_state(row) || !g_srcs[row].refuses || !strpbrk(bytes, g_srcs[row].refuses);
}

void concolic_set_candidate(const char *src, const char *root, const char *payload, const char *head, int lead) {
    int row;

    free(g_cand_src); free(g_cand_payload); free(g_cand_at); free(g_cand_bytes); free(g_cand_root);
    g_cand_src = g_cand_payload = g_cand_at = g_cand_bytes = g_cand_root = NULL;
    DCHECK(!!src == !!payload, "an @S substitution was installed with an identity and no payload, or the reverse");
    if (src) state_rows_claim(root);
    if (src && root) {
        g_cand_root = reclaim_strdup(root);
        CHECK(g_cand_root != NULL, "concolic: OOM installing an @S candidate's root");
    }
    if (src) {
        g_cand_src = reclaim_strdup(src);
        g_cand_payload = reclaim_strdup(payload);
        CHECK(g_cand_src && g_cand_payload, "concolic: OOM installing an @S candidate");
        /* One delivery per source per world: the payload enters at the root's declared base source read,
           through each derived row's transform on the way (a tuple, URL §5.2; markup for a named access), so
           every read of that source answers it and every derivation re-runs on it. A root no component
           declares (a precondition) substitutes at the identity. A path the composer refuses delivers nothing,
           and the candidate cannot fire. */
        g_cand_bytes = lead_join(lead, payload);
        row = row_chain_walk(root, &g_cand_bytes, 0);
        g_cand_bytes = head_join(head, root, row, g_cand_bytes);
        if (g_cand_bytes && row >= 0 && g_srcs[row].prefix == '/' && !url_path_kept(g_cand_bytes)) {
            free(g_cand_bytes);   /* the URL parser removes a dot segment, so no address reads back as these bytes */
            g_cand_bytes = NULL;
        }
        if (g_cand_bytes && !state_holds(row, g_cand_bytes)) { free(g_cand_bytes); g_cand_bytes = NULL; }
        if (g_cand_bytes) {
            g_cand_at = reclaim_strdup(row >= 0 ? g_srcs[row].src : src);
            CHECK(g_cand_at != NULL, "concolic: OOM installing an @S candidate's delivery");
        }
    }
    {
        const Flow *f = flow_running();
        /* A flow still composing its delivery delivers nothing, and runs no page code until it does. */
        DCHECK(!!src == !!(f && f->cand_payload && !f->compose) &&
                   (!f || !!f->cand_src == (f->cand_payload || f->compose)),
               "the installed @S substitution does not match the running flow — an exploring flow would read "
               "the previous candidate's payload in place of its concolic source");
    }
}

void concolic_set_deliveries(char *const *srcs, char *const *vals, int n) {
    const Flow *f = flow_running();

    for (int i = 0; i < g_dl_n; i++) { free(g_dl_src[i]); free(g_dl_val[i]); }
    free(g_dl_src); free(g_dl_val);
    g_dl_src = g_dl_val = NULL;
    g_dl_n = 0;
    DCHECK(n == (f && !f->compose ? f->cand_dn : 0) && (n == 0 || g_cand_src),
           "the installed deliveries are not the running flow's, or ride no candidate");
    if (n == 0) return;
    g_dl_src = reclaim_malloc((size_t)n * sizeof *g_dl_src);
    g_dl_val = reclaim_malloc((size_t)n * sizeof *g_dl_val);
    CHECK(g_dl_src && g_dl_val, "concolic: OOM installing a candidate's deliveries");
    for (int i = 0; i < n; i++) {
        int row = src_row(srcs[i], strlen(srcs[i]));

        /* A re-fire installs its recipe's deliveries before its page declares their sources, so the source's
           declaration is asserted where the delivery is read (concolic_derived_shaped). */
        DCHECK(deliv_find(srcs[i]) < 0 && (row < 0 || g_srcs[row].deliver == SRC_DELIVER_CROSS_DOCUMENT_MESSAGE),
               "a further delivery names a source twice, or a source that is not a cross-document message's: "
               "only a message's data and origin are delivered this way");
        (void)row;
        g_dl_src[i] = reclaim_strdup(srcs[i]);
        g_dl_val[i] = reclaim_strdup(vals[i]);
        CHECK(g_dl_src[i] && g_dl_val[i], "concolic: OOM installing a candidate's delivery");
        g_dl_n = i + 1;
    }
}

/* The structured value a further delivery posts: HTML §9.3.3 step 8.4's StructuredDeserializeWithTransfer
   of what the attacker document serialized, which for the JSON-expressible value a composition spells is
   ParseJSON over its text in this realm. Where the search injects inside this message, the payload rides in
   the value and the delivery is the candidate's own (cand_observe_delivery); otherwise it is bytes this engine
   chose. */
static JSValue deliver_structured(JSContext *ctx, int i) {
    Flow *f = flow_running();
    JSValue v;

    CHECK(f != NULL, "concolic: a candidate's delivery is entering the program with no flow running");
    if (g_cand_at && !strcmp(g_cand_at, g_dl_src[i])) {
        cand_observe_delivery(f);
    } else {
        flow_mark_forced_arm(FLOW_FORCED_DELIVERY);
        flow_mark_pinned_value();
    }
    v = JS_ParseJSONRecord(ctx, g_dl_val[i], strlen(g_dl_val[i]), "<delivery>");
    CHECK(!JS_IsException(v), "concolic: a delivery's composed JSON did not parse — message_compose writes it");
    return v;
}

/* A row's base: the declared row whose own read carries its bytes. */
static int row_base(int row)
{
    while (row >= 0 && g_srcs[row].parent) row = src_row(g_srcs[row].parent, strlen(g_srcs[row].parent));
    return row;
}

/* Whether a gate's whole value is delivered at row `row`'s base: the victim's address, the navigable's name, or the
   browser's state. */
static int row_carries_gate(int row)
{
    return g_srcs[row].deliver == SRC_DELIVER_ADDRESS || g_srcs[row].deliver == SRC_DELIVER_NAVIGABLE_NAME ||
           row_is_state(row);
}

/* Whether this file can deliver a pinned value at `row` as the page reads it: a String at a row whose mechanism
   carries one (row_carries_gate), with no markup or JSON composition between it and its base.
   Named residual. Not covered: a pin on a member of a JSON text the payload's own JSON row also composes,
   which belongs in the same object as the payload's member. Next diff builds: the gate's member joined into the
   payload's JSON text, as tuple_join joins a tuple. Absence shows as: a fire behind a check on a sibling JSON
   member counted under `firedUngated` with no verification run. */
static int gate_deliverable(int row)
{
    return !g_srcs[row].path && !g_srcs[row].json && row_carries_gate(row);
}
static int gate_composable(int row, const Cons *c)
{
    return c->valkind == (signed char)CONCOLIC_LIT_STRING && gate_deliverable(row);
}

/* Whether a gate at `row` composes beside a payload at `own_row`: on the payload's own base only a tuple beside
   the payload's own tuple does, since a whole component the payload rides, or one it is a tuple of, is the
   payload's bytes and never a second value. */
static int gate_beside(int row, int own_row)
{
    return row_base(row) != row_base(own_row) || (g_srcs[row].key && own_row >= 0 && g_srcs[own_row].key);
}

int concolic_path_gates(const char *root,
                        void (*cb)(void *ud, const char *src, const char *equals, int composable), void *ud)
{
    int own_row = root ? root_declared_row(root) : -1, found = 0;

    for (int i = 0; i < g_srcs_n; i++) {
        const Cons *c;
        const char *p;
        size_t n;
        int own = 0;

        if (g_srcs[i].principal || g_srcs[i].deliver == SRC_DELIVER_CROSS_DOCUMENT_MESSAGE) continue;
        for (int m = 0; root_member(root, m, &p, &n); m++) own |= src_row(p, n) == i;
        if (own) continue;
        c = cons_find(g_srcs[i].src);
        if (!c || !c->val) continue;
        /* URL §5.1's parse yields no tuple for a name the list does not carry, which `get` answers null; a null
           component (URL §4.1) is one the reproduction's address leaves absent, as the observed one is. So is a
           state no store holds: a storage item's null, or no cookie. */
        if ((g_srcs[i].key || (g_srcs[i].deliver == SRC_DELIVER_ADDRESS && !g_srcs[i].parent) || row_is_state(i)) &&
            c->valkind == (signed char)CONCOLIC_LIT_NULL)
            continue;
        if (row_is_state(i) && (!c->val_assumed || (g_srcs[i].refuses && !*c->val))) continue;
        found++;
        if (cb) cb(ud, g_srcs[i].src, c->val, gate_composable(i, c) && gate_beside(i, own_row));
    }
    return found;
}

int concolic_path_proposals(const char *root,
                            void (*cb)(void *ud, const char *src, const char *equals, int composable), void *ud)
{
    int own_row = root ? root_declared_row(root) : -1, found = 0;

    for (int i = 0; i < g_srcs_n; i++) {
        const Cons *c = cons_find(g_srcs[i].src), *b = cons_find(g_srcs[row_base(i)].src);
        int row = i, delivered = 0;

        if (g_srcs[i].principal || !c || !c->prop_chose) continue;
        if (row_base(i) != i && b && b->prop_chose) continue;   /* the component's own row states the same bytes */
        if (concolic_src_pinned(g_srcs[i].src) || concolic_src_pinned(g_srcs[facet_row(row_base(i))].src)) continue;
        while (row >= 0 && !(delivered = concolic_src_delivering(g_srcs[row].src)))
            row = g_srcs[row].parent ? src_row(g_srcs[row].parent, strlen(g_srcs[row].parent)) : -1;
        if (delivered) continue;
        found++;
        if (cb) cb(ud, g_srcs[i].src, c->prop_chose, gate_deliverable(i) && gate_beside(i, own_row));
    }
    return found;
}

/* Whether the domain row `which` of a source's read states anything. An uncharged read: the input class is bookkeeping
   a record takes, not the flow's work. */
static int read_row_states(const ReadKeys *k, int which)
{
    const Cons *c = cons_find_hashed(k->key[which], k->hash[which]);

    return c && (c->nexcl || c->nleq || c->bnd || c->npred || c->nsub || c->nrx);
}

/* The class of the reads of the source `k` names on the running flow's path, raised from `cls`. */
static ConcolicInputClass read_class(const ReadKeys *k, ConcolicInputClass cls)
{
    const Cons *e = cons_find_hashed(k->key[READ_SRC], k->hash[READ_SRC]);
    const Cons *t = cons_find_hashed(k->key[READ_IDENT], k->hash[READ_IDENT]);

    if ((e && e->val) || (t && t->tostr)) return CONCOLIC_INPUT_EXACT;
    if (cls < CONCOLIC_INPUT_DOMAIN &&
        ((e && (e->lang_in || e->lang_out)) || read_row_states(k, READ_EXCL) || read_row_states(k, READ_LOOSEEQ) ||
         read_row_states(k, READ_BOUND) || read_row_states(k, READ_STRPRED) || read_row_states(k, READ_SUBSTR) ||
         ((t = cons_find_hashed(k->key[READ_TUPLE], k->hash[READ_TUPLE])) && t->nsub)))
        return CONCOLIC_INPUT_DOMAIN;
    return cls < CONCOLIC_INPUT_TYPE && e && e->types_out ? CONCOLIC_INPUT_TYPE : cls;
}

/* read_class of source path `src`, which need not be a declared row. */
static ConcolicInputClass src_read_class(const char *src, ConcolicInputClass cls)
{
    ReadKeys *k = read_keys(src);

    cls = read_class(k, cls);
    read_keys_free(k);
    return cls;
}

/* read_class of declared row `row`'s source. */
static ConcolicInputClass row_read_class(int row, ConcolicInputClass cls)
{
    if (!g_srcs[row].read) g_srcs[row].read = read_keys(g_srcs[row].src);
    return read_class(g_srcs[row].read, cls);
}

/* The class of the read of row `row`'s own source on the running flow's path (see concolic.h). */
static ConcolicInputClass row_input_class(int row)
{
    const int facet = facet_row(row);
    ConcolicInputClass cls = row_read_class(row, CONCOLIC_INPUT_ANY);

    return facet == row ? cls : row_read_class(facet, cls);
}

/* A member read under a structured source that the path constrained makes the whole value's class a domain at
   least: the value must carry that member (concolic_input_class_of). */
static void member_class_visit(const char *src, const char *ident, const char *const *path, int n, int parse,
                               void *ud)
{
    ConcolicInputClass *cls = ud;

    (void)ident; (void)path; (void)n; (void)parse;
    if (*cls < CONCOLIC_INPUT_DOMAIN && src_read_class(src, CONCOLIC_INPUT_ANY) != CONCOLIC_INPUT_ANY)
        *cls = CONCOLIC_INPUT_DOMAIN;
}

ConcolicInputClass concolic_input_class_of(const char *src)
{
    int row = src_row(src, strlen(src));
    ConcolicInputClass cls;

    cls = row >= 0 ? concolic_input_class(src) : src_read_class(src, CONCOLIC_INPUT_ANY);
    if (cls < CONCOLIC_INPUT_DOMAIN) concolic_members_each(src, member_class_visit, &cls);
    return cls;
}

/* Named residual. Not covered: a constraint over a derivation of the source (`location.hash.slice(1) === x`),
   filed under the derivation's identity, which reads as `any` here; and an arm the observed example takes, which
   reads as a constraint though the witness needed nothing of the attacker there. Next diff builds the derivation's
   facets mapped back through its operation, as concolic_path_gates' residual maps an equality's, and a facet's
   arm marked as the example's. Absence shows as: a record reached only behind a check on a derived read whose
   class reads `any`, or one the observed load reaches whose class reads stronger than `any`. */
const char *concolic_input_token(ConcolicInputClass cls)
{
    switch (cls) {
    case CONCOLIC_INPUT_ANY:    return "any";
    case CONCOLIC_INPUT_TYPE:   return "type";
    case CONCOLIC_INPUT_DOMAIN: return "domain";
    case CONCOLIC_INPUT_EXACT:  return "exact";
    }
    CHECK_FAIL("an input class outside ConcolicInputClass was spelled");
}

ConcolicInputClass concolic_input_class(const char *src)
{
    int row = src_row(src, strlen(src));

    DCHECKF(row >= 0, "the input class of `%s` was asked, which no component declares", src);
    if (row >= 0 && g_srcs[row].getter) row = src_row(g_srcs[row].parent, strlen(g_srcs[row].parent));
    return row >= 0 ? row_input_class(row) : CONCOLIC_INPUT_ANY;
}

int concolic_input_constrained_each(void (*cb)(void *ud, const char *src, ConcolicInputClass cls), void *ud)
{
    int found = 0;

    for (int i = 0; i < g_srcs_n; i++) {
        ConcolicInputClass cls;

        if (g_srcs[i].principal || g_srcs[i].getter || row_is_state(i)) continue;   /* a getter row is its base's read */
        if ((cls = row_input_class(i)) == CONCOLIC_INPUT_ANY) continue;
        found++;
        cb(ud, g_srcs[facet_row(i)].src, cls);   /* named as the record names it: the getter the page read */
    }
    return found;
}

/* Whether `row` is a base row a co-source may name: one whose whole value a gate can carry (concolic_set_gates'
   own precondition), so the pin its read makes becomes a delivery the PoC states. */
static int cobase_row(int row)
{
    return row >= 0 && !g_srcs[row].parent && !g_srcs[row].path && !g_srcs[row].json && !g_srcs[row].principal &&
           (g_srcs[row].deliver == SRC_DELIVER_ADDRESS || g_srcs[row].deliver == SRC_DELIVER_NAVIGABLE_NAME);
}

int concolic_path_heads(const char *root, void (*cb)(void *ud, const char *src, ConcolicCompose *c), void *ud)
{
    int own = row_base(root ? root_declared_row(root) : -1), found = 0;

    DCHECK(cb != NULL, "the other bases' compositions were captured for no one to take them");

    for (int i = 0; i < g_srcs_n; i++) {
        const Cons *c;

        if (i == own || (!cobase_row(i) && (!row_is_state(i) || g_srcs[i].parent)) || !base_faceted(i, NULL)) continue;
        c = cons_find(g_srcs[i].src);
        if (c && c->val) continue;   /* a whole pin, a gate concolic_path_gates hands out */
        c = cons_find(g_srcs[facet_row(i)].src);
        if (c && c->val) continue;   /* …or one on the getter row the page compared */
        /* A base row's gate is its component's bytes, which its composition answers. */
        found++;
        cb(ud, g_srcs[i].src, compose_capture(i, NULL, 0, NULL, NULL, NULL));
    }
    return found;
}

/* What the running path decided of the value `ident`, whose injection identity is `src`; its strings borrowed from the
   constraint. */
static InputFact input_fact_of(const char *src, const char *ident)
{
    InputFact f = { INPUT_TEXT, concolic_value_truth(ident) };
    const Cons *pin = cons_find(src);
    ConcolicBound b;
    char *key;

    f.not_equal = concolic_excluded(ident, &f.n_not_equal);
    if (concolic_bound_read(ident, &b)) {
        f.has_lo = b.has_lo; f.lo_incl = b.lo_incl; f.lo = b.lo;
        f.has_hi = b.has_hi; f.hi_incl = b.hi_incl; f.hi = b.hi;
        f.read = INPUT_NUMBER;   /* §7.2.12 compares it with a Number */
    }
    if (pin && pin->val) f.equals = pin->val;
    key = DOMAIN_KEY("piece equals", ident);
    if (!f.equals && (pin = cons_find(key)) && pin->nsub) f.equals = pin->sub[0].tok;
    free(key);
    return f;
}

int concolic_path_asks(const char *root, void (*cb)(void *ud, InputAsk *ask), void *ud)
{
    const int own = row_base(root ? root_declared_row(root) : -1);
    const uint32_t any[2] = { 0x20, 0x7E };
    int found = 0;

    DCHECK(cb != NULL, "the tests a path made of other sources' pieces were taken for no one");
    for (int i = 0; i < g_srcs_n; i++) {
        const SubFacet *ps;
        const char *src = g_srcs[facet_row(i)].src;
        InputAsk a = { .lead = g_srcs[facet_row(i)].getter ? g_srcs[i].prefix : 0 };
        int n = 0, against = 0;

        if (i == own || !cobase_row(i) || base_faceted(i, NULL) || concolic_src_pinned(src) ||
            concolic_src_pinned(g_srcs[i].src) || !(ps = pieces_filed(i, &n)))
            continue;
        for (int k = 0; k < n; k++) against |= ps[k].holds;
        if (!against) continue;   /* the visit's own text takes these arms */
        a.src = reclaim_strdup(src);
        a.base = reclaim_strdup(g_srcs[i].src);
        a.p = reclaim_calloc((size_t)n, sizeof *a.p);
        CHECK(a.src && a.base && a.p, "concolic: OOM taking the tests of a component");
        for (; a.n < n; a.n++) {
            InputPiece *p = &a.p[a.n];
            int ns = 0, nr = 0, unread = 0;
            LREDomain *d;

            p->ident = reclaim_strdup(ps[a.n].vid);
            CHECK(p->ident, "concolic: OOM naming a tested value");
            p->against = ps[a.n].holds;
            p->site = piece_site(&ps[a.n]);
            p->f = input_fact_of(ps[a.n].tok, ps[a.n].vid);
            input_piece_own(p);
            (void)sub_read(p->ident, &ns);
            (void)rx_read(p->ident, &nr);
            if (!(p->searched = ns || nr) || p->f.equals) continue;
            d = domain_of(p->ident, LRE_DOMAIN_NO_LEAD, 0, any, 1, DOMAIN_UNITS, &unread, NULL, NULL);
            if (!d || unread) { lre_domain_free(d); continue; }
            p->compose = reclaim_calloc(1, sizeof *p->compose);
            CHECK(p->compose, "concolic: OOM capturing a tested value's text");
            p->compose->base = d;
        }
        found++;
        cb(ud, &a);
    }
    return found;
}

static char *const *g_probed_src;

void concolic_set_probed(char *const *srcs, int n, InputProbe *p)
{
    g_probed_src = srcs;
    g_probed_n = n;
    g_probed = n ? p : NULL;
}

void concolic_probe_gone(const InputProbe *p) { if (g_probed == p) g_probed = NULL; }

/* The base row of the probed component `src` is the read of or the getter's answer to, or -1. */
static int probed_row(const char *src)
{
    int row = src ? src_row(src, strlen(src)) : -1;

    if (row >= 0) row = row_base(row);
    for (int i = 0; row >= 0 && i < g_probed_n; i++)
        if ((!strcmp(g_srcs[row].src, src) || !strcmp(g_srcs[facet_row(row)].src, src)) &&
            !strcmp(g_probed_src[i], g_srcs[facet_row(row)].src))
            return row;
    return -1;
}

/* `src` is about to be read: where it is a probed component, the probe is filed as its example, for its read and its
   getter's alike (concolic_propose_step's own filing). */
static void probed_read(const char *src)
{
    const int row = probed_row(src);
    const Cons *e = row >= 0 ? cons_find(g_srcs[row].src) : NULL;
    char *text;

    if (row < 0 || (e && e->prop)) return;
    text = input_probe_read(0);
    prop_file(g_srcs[row].src, text);
    if (facet_row(row) != row) prop_file(g_srcs[facet_row(row)].src, input_probe_read(g_srcs[row].prefix));
    g_prop_any = 1;
    flow_mark_pinned_value();
}

/* A value was minted in a probe's run. */
static void probed_see(JSContext *ctx, const char *ident, JSValueConst example)
{
    const char *text = JS_IsString(example) ? JS_ToCString(ctx, example) : NULL;
    double number = 0;

    CHECK(text || !JS_IsString(example), "concolic: OOM reading a tested value");
    if (!text && (!JS_IsNumber(example) || JS_ToFloat64(ctx, &number, example) < 0)) return;
    input_probe_made(g_probed, ident, text, number);
    if (text) JS_FreeCString(ctx, text);
}

char *concolic_gate_beside(const char *own, const char *src, const char *payload)
{
    int own_row = root_declared_row(own), row = src_row(src, strlen(src));
    char *val;

    DCHECK(own_row >= 0 && row >= 0 && row != own_row && payload && *payload,
           "a gate beside a delivery was asked for a member that is no declared row, for the delivery's own "
           "member, or with no payload");
    if (row < 0 || g_srcs[row].principal || g_srcs[row].path || g_srcs[row].json ||
        !row_carries_gate(row) || !gate_beside(row, own_row))
        return NULL;
    /* A keyed row's read is its tuple's value and a base row's its component; a getter row's is the getter's
       answer, delimiter included, which concolic_set_gates takes off again. */
    val = !g_srcs[row].getter ? reclaim_strdup(payload) : shapef("%c%s", g_srcs[row].prefix, payload);
    CHECK(val != NULL, "concolic: OOM composing a gate's value");
    return val;
}

static void needed_visit(void *ud, const char *p, size_t n)
{
    int row = attacker_row(p, n);
    const Cons *c;

    (void)ud;
    /* What a person types is their own text, which no attacker gives a value (attacker-sources.md). */
    if (row < 0 || g_srcs[row].principal || g_srcs[row].deliver == SRC_DELIVER_USER_INPUT) return;
    c = cons_find(g_srcs[row].src);
    if (!c || !c->needed) cons_entry(g_srcs[row].src)->needed = 1;
}

void concolic_note_needed(const char *root) { concolic_root_declared_each(root, needed_visit, NULL); }

int concolic_needs_each(void (*cb)(void *ud, const char *src), void *ud)
{
    int found = 0;

    for (int i = 0; i < g_srcs_n; i++) {
        const Cons *c = g_srcs[i].principal || row_is_state(i) ? NULL : cons_find(g_srcs[i].src);

        if (!c || !c->needed) continue;
        found++;
        if (cb) cb(ud, g_srcs[i].src);
    }
    return found;
}

typedef struct { void (*cb)(void *ud, const char *kind, const char *name); void *ud; } ConditionsEach;
/* Whether the running path tested the value whose display is `src` as one computed from an address component. */
static int piece_of_attacker(const char *src)
{
    for (int i = 0; i < g_srcs_n; i++) {
        int n = 0;
        const SubFacet *ps = cobase_row(i) ? pieces_filed(i, &n) : NULL;

        for (int k = 0; k < n; k++) if (!strcmp(ps[k].tok, src)) return 1;
    }
    return 0;
}

static void conditions_each_one(const Cons *e, void *ud)
{
    const ConditionsEach *t = ud;
    char *name = NULL;

    if (e->adec && e->adec_open) {
        int taken = e->adec_arm ^ e->adec_neg;

        name = e->adec_what == (signed char)CONCOLIC_DECISION_REQUEST ? shape_cat(e->adec)
             : e->adec_what == (signed char)CONCOLIC_DECISION_BRANCH ? shape_cat(e->adec, taken ? " is true" : " is false")
             : shapef("%s completes %d", e->adec, e->adec_arm);
        CHECK(name, "concolic: OOM spelling a proof's condition");
        t->cb(t->ud, COND_KIND[e->adec_open - 1], name);
        free(name);
    }
    if (e->val && e->val_assumed && attacker_row(e->key, strlen(e->key)) < 0) {
        int j = pre_row(e->key, strlen(e->key));

        /* A delivered state is a step, and one this visit lacks is a priced decision (flow_priced_each). */
        if (j >= 0 && !g_pres[j].observed && (g_pres[j].absent || concolic_src_delivering(g_pres[j].src))) return;
        name = shape_cat(e->key, " is `", e->val, "`");
        CHECK(name, "concolic: OOM spelling a proof's condition");
        t->cb(t->ud, j >= 0 && !g_pres[j].observed ? "held-arm" : j < 0 && piece_of_attacker(e->key) ? "input-arm" : "unread-arm",
              name);
        free(name);
    }
}

/* FNV-1a 64 of `s` and its terminator, on `h`. */
static uint64_t arm_hash(uint64_t h, const char *s)
{
    do h = (h ^ (unsigned char)*s) * 1099511628211ull; while (*s++);
    return h;
}
typedef struct { const char *src; uint64_t sum; } ArmsDigest;
/* The digest of the decision `text` (concolic_event_normal), 0 for one over another event than the digest's own. */
static uint64_t arm_text_hash(const ArmsDigest *d, const char *text)
{
    char *own = concolic_event_normal(text, d->src);
    uint64_t h = own ? arm_hash(14695981039346656037ull, own) : 0;

    free(own);
    return h;
}
static void attacker_arm_one(const Cons *e, void *ud)
{
    ArmsDigest *d = ud;
    uint64_t h;

    /* A sum over the entries, since two paths may have come to the same decisions in another order. */
    if (e->adec && e->adec_over & CONCOLIC_OVER_ATTACKER && (h = arm_text_hash(d, e->adec)))
        d->sum += arm_hash(h ^ (uint64_t)(e->adec_arm ^ e->adec_neg), "arm");
    if (e->val && pre_row(e->key, strlen(e->key)) < 0 && (h = arm_text_hash(d, e->key)))
        d->sum += arm_hash(arm_hash(h, e->val) ^ (uint64_t)e->valkind, "pin");
}

uint64_t concolic_attacker_arms(const char *src)
{
    ArmsDigest d = { src, 0 };

    cons_each(attacker_arm_one, &d);
    return d.sum;
}

void concolic_conditions_each(void (*cb)(void *ud, const char *kind, const char *name), void *ud)
{
    ConditionsEach t = { cb, ud };

    DCHECK(cb != NULL, "a proof's conditions were enumerated with no visitor");
    cons_each(conditions_each_one, &t);
}

/* Whether the running candidate is delivered at a read of precondition row `j`'s state or of a member path of it: a
   value the state holds, where an identity that spells a call is a derivation of one. */
static int cand_at_state(int j)
{
    const char *src = g_pres[j].src;
    size_t n = strlen(src);

    return g_cand_at && g_cand_bytes && src_row(g_cand_at, strlen(g_cand_at)) < 0 &&
           concolic_src_within(g_cand_at, src, n) && !strchr(g_cand_at + n, '(');
}

/* Whether precondition row `j`'s state stands in this world as bytes it delivers. */
static int pre_delivered(int j)
{
    return g_pres[j].observed || concolic_src_delivering(g_pres[j].src) || cand_at_state(j);
}

int concolic_candidate_stated(void)
{
    if (g_cand_at && src_row(g_cand_at, strlen(g_cand_at)) >= 0) return 1;
    for (int j = 0; j < g_pres_n; j++) if (cand_at_state(j)) return 1;
    return 0;
}

int concolic_absent_state_delivered(const char *root)
{
    const char *p;
    size_t n;

    for (int i = 0; root_member(root, i, &p, &n); i++) {
        int j = pre_row(p, n);

        if (j >= 0 && g_pres[j].absent && !pre_delivered(j)) return 0;
    }
    return 1;
}

static void gates_clear(void)
{
    for (int i = 0; i < g_gate_n; i++) { free(g_gate_src[i]); free(g_gate_val[i]); }
    for (int i = 0; i < g_gbase_n; i++) { free(g_gbase_src[i]); free(g_gbase_bytes[i]); }
    free(g_gate_src); free(g_gate_val); free(g_gbase_src); free(g_gbase_bytes);
    g_gate_src = g_gate_val = g_gbase_src = g_gbase_bytes = NULL;
    g_gate_n = g_gbase_n = 0;
}

/* `*list` followed by `&` and `tuple` (consumed), URL §5.2 application/x-www-form-urlencoded serializing: "If
   output is not the empty string, then append U+0026 (&) to output." */
static void tuple_join(char **list, char *tuple)
{
    char *out = **list ? shape_cat(*list, "&", tuple) : reclaim_strdup(tuple);

    CHECK(out != NULL, "concolic: OOM joining a gate's tuple onto its base");
    free(*list);
    free(tuple);
    *list = out;
}

void concolic_set_gates(char *const *srcs, char *const *vals, char *const *heads, int n)
{
    gates_clear();
    DCHECK(n == 0 || g_cand_src, "gates were installed for a flow carrying no candidate");
    if (n == 0) return;
    g_gate_src = reclaim_malloc((size_t)n * sizeof *g_gate_src);
    g_gate_val = reclaim_malloc((size_t)n * sizeof *g_gate_val);
    g_gbase_src = reclaim_malloc((size_t)n * sizeof *g_gbase_src);
    g_gbase_bytes = reclaim_malloc((size_t)n * sizeof *g_gbase_bytes);
    CHECK(g_gate_src && g_gate_val && g_gbase_src && g_gbase_bytes, "concolic: OOM installing a flow's gates");
    for (int i = 0; i < n; i++) {
        state_rows_claim(srcs[i]);
        g_gate_src[i] = reclaim_strdup(srcs[i]);
        g_gate_val[i] = reclaim_strdup(vals[i]);
        CHECK(g_gate_src[i] && g_gate_val[i], "concolic: OOM installing a flow's gate");
        g_gate_n = i + 1;
    }
    /* A whole component's value decides every tuple parsed from it, so whole components are placed first
       (`whole` of them) and a tuple on a base one of them holds is not composed: re-execution decides the tuple
       over the whole. */
    for (int pass = 0, whole = 0; pass < 2; whole = g_gbase_n, pass++)
        for (int i = 0; i < n; i++) {
            int row = src_row(srcs[i], strlen(srcs[i])), base, k;
            const char *v = vals[i];
            char *bytes;

            DCHECK(row >= 0 && !g_srcs[row].path && !g_srcs[row].principal && row_carries_gate(row),
                   "a gate names a row concolic_path_gates does not call composable");
            if (!!g_srcs[row].key != pass) continue;
            if (g_srcs[row].key) {
                bytes = reclaim_strdup(v);
                CHECK(bytes != NULL, "concolic: OOM composing a gate's tuple");
                base = row_chain_walk(srcs[i], &bytes, 0);
                CHECK(bytes != NULL, "concolic: OOM composing a gate's tuple");
            } else {
                /* A gate on a getter's row is the getter's answer, and its component is that answer without the
                   delimiter the getter put before it (HTML §7.2.4's search and hash getters step 2). */
                base = row_base(row);
                bytes = reclaim_strdup(g_srcs[row].getter && v[0] == g_srcs[row].prefix ? v + 1 : v);
                CHECK(bytes != NULL, "concolic: OOM composing a gate's component");
            }
            DCHECK(base >= 0 && !g_srcs[base].parent, "a gate's chain ends at no base row");
            if (g_cand_at && !strcmp(g_cand_at, g_srcs[base].src)) {
                DCHECK(g_srcs[row].key && g_cand_bytes, "a gate replaces the whole component the payload rides");
                tuple_join(&g_cand_bytes, bytes);
            } else if ((k = gbase_find(g_srcs[base].src)) >= 0) {
                DCHECK(g_srcs[row].key, "two gates are each a whole component of one base");
                if (k >= whole) tuple_join(&g_gbase_bytes[k], bytes);
                else free(bytes);
            } else {
                g_gbase_src[g_gbase_n] = reclaim_strdup(g_srcs[base].src);
                CHECK(g_gbase_src[g_gbase_n] != NULL, "concolic: OOM installing a gate's base");
                /* The base's head goes first, as the candidate's does (concolic_set_candidate); a gate joining
                   a base already placed shares that base's head. */
                g_gbase_bytes[g_gbase_n++] = head_join(heads ? heads[i] : NULL, srcs[i], base, bytes);
            }
        }
}

int concolic_gates_each(void (*cb)(void *ud, const char *src, const char *equals), void *ud)
{
    for (int i = 0; cb && i < g_gate_n; i++) cb(ud, g_gate_src[i], g_gate_val[i]);
    return g_gate_n;
}

static void cosources_clear(void)
{
    for (int i = 0; i < g_co_n; i++) free(g_co_src[i]);
    free(g_co_src);
    g_co_src = NULL;
    g_co_n = 0;
}

int concolic_root_cobases(const char *root, const char *own, void (*cb)(void *ud, const char *src), void *ud)
{
    /* -1 where the search is delivered through a precondition row (concolic_declare_source_precondition), which
       has no base an attacker source shares. */
    int own_base = row_base(root_declared_row(own)), found = 0;
    const char *p;
    size_t n;

    DCHECK(root && own, "co-sources were asked of no root or beside no member");
    for (int i = 0; root_member(root, i, &p, &n); i++) {
        int base = row_base(src_row(p, n));

        if (base == own_base || !cobase_row(base)) continue;
        found++;
        if (cb) cb(ud, g_srcs[base].src);
    }
    return found;
}

void concolic_set_cosources(char *const *srcs, int n)
{
    cosources_clear();
    DCHECK(n == 0 || g_cand_src, "co-sources were installed for a flow carrying no candidate");
    if (n == 0) return;
    g_co_src = reclaim_malloc((size_t)n * sizeof *g_co_src);
    CHECK(g_co_src, "concolic: OOM installing a flow's co-sources");
    for (int i = 0; i < n; i++) {
        DCHECK(cobase_row(src_row(srcs[i], strlen(srcs[i]))),
               "a co-source names a row that is not a base an address or navigable-name gate can carry — "
               "concolic_root_cobases hands out no other");
        g_co_src[i] = reclaim_strdup(srcs[i]);
        CHECK(g_co_src[i], "concolic: OOM installing a flow's co-source");
        g_co_n = i + 1;
    }
}

/* What a read of gated base `k` answers: its composed bytes through the base's own transform, as
   concolic_deliver delivers a candidate at its own base. Owned; length in `*len`. */
static char *gate_value(int k, size_t *len)
{
    char *out;

    if (*g_gbase_bytes[k]) return deliver_value(g_gbase_src[k], g_gbase_src[k], g_gbase_bytes[k], len);
    out = reclaim_strdup("");
    CHECK(out != NULL, "concolic: OOM reading a gated base");
    *len = 0;
    return out;
}

int concolic_delivered_each(void (*cb)(void *ud, const char *src, const char *kind, const char *read), void *ud)
{
    int found = 0;
    size_t n;

    DCHECK(cb != NULL, "a candidate world's deliveries were walked with nowhere to hand them");
    if (g_cand_at && g_cand_bytes && src_row(g_cand_at, strlen(g_cand_at)) >= 0) {
        int row = src_row(g_cand_at, strlen(g_cand_at));
        char *read = deliver_value(g_cand_at, g_cand_at, g_cand_bytes, &n);

        found++;
        cb(ud, g_cand_at, deliver_token(g_srcs[row].deliver), read);
        free(read);
    }
    for (int j = 0; j < g_pres_n; j++)
        if (cand_at_state(j)) {
            found++;
            cb(ud, g_cand_at, deliver_token(SRC_DELIVER_STATE), g_cand_bytes);
            break;
        }
    for (int k = 0; k < g_gbase_n; k++) {
        int row = src_row(g_gbase_src[k], strlen(g_gbase_src[k]));
        char *read = gate_value(k, &n);

        found++;
        cb(ud, g_gbase_src[k], deliver_token(g_srcs[row].deliver), read);
        free(read);
    }
    return found;
}

/* A gated base's read: the composed bytes through the base's own transform. These are bytes this engine chose,
   as a further delivery's are. */
static JSValue gate_read(JSContext *ctx, int k)
{
    int row = src_row(g_gbase_src[k], strlen(g_gbase_src[k]));

    CHECK(row >= 0, "concolic: a gated base names no declared row");
    flow_mark_forced_arm(FLOW_FORCED_DELIVERY);
    flow_mark_pinned_value();
    {
        size_t n;
        char *bytes = gate_value(k, &n);
        JSValue r = JS_NewStringLen(ctx, bytes, n);

        free(bytes);
        return r;
    }
}

/* Whether the running flow's own candidate bytes have entered the program (the static above says where the
   fact lives and how it travels). It is the precondition of every observation about a candidate's bytes:
   solve.c's sink entries test `concolic_is(arg)`, which is true of every literal the page writes, so without
   this the survival rung would measure the longest run of candidate bytes in strings the page built itself,
   and a breakout is punctuation (`'><svg onload=W>`) found in almost any markup.
   0 is not "not yet": it states that nothing in this program is this flow's, so a string that looks like the
   candidate's is the page's own. Read at the sink, never latched by a reader.
   It is not FLOW_RUNG_DELIVERED (flow.h), the WFQ's monotone comparator coordinate: this is the live answer
   and is cleared for a flow entered fresh, because a restarted candidate's bytes are not in its replay. See
   the writer in concolic_deliver for why the opposite reset rules are both needed. */
int concolic_candidate_at_root(const char *root) {
    int row = root ? root_declared_row(root) : -1;

    while (row >= 0 && g_srcs[row].parent) row = src_row(g_srcs[row].parent, strlen(g_srcs[row].parent));
    if (row < 0 || !g_cand_at) return 0;
    return !strcmp(g_cand_at, g_srcs[row].src) && g_cand_delivered;
}

/* A source name's 31-bit FNV-1a, the unit both halves of a root signature are built from. */
static uint32_t root_name_hash(const char *p, size_t n) {
    uint32_t h = 2166136261u;

    while (n--) {
        h ^= (unsigned char)*p++;
        h *= 16777619u;
    }
    return h & ~CONCOLIC_ROOT_SIG_WHOLE;
}

/* The declared base row a member's bytes ride, its parent chain walked as concolic_candidate_at_root walks it,
   or -1 for a member no component declares. */
static int member_base_row(const char *p, size_t n) {
    int row = src_row(p, n);

    while (row >= 0 && g_srcs[row].parent) row = src_row(g_srcs[row].parent, strlen(g_srcs[row].parent));
    return row;
}

/* See concolic.h. Each member is named by its declared base, or by its own text when undeclared. */
uint32_t concolic_root_sig(JSValueConst v) {
    const char *root = concolic_root_c(v), *p;
    size_t n;
    uint32_t bloom = 0;
    int base = -1, whole = 1;

    for (int i = 0; root_member(root, i, &p, &n); i++) {
        int row = member_base_row(p, n);
        const char *name = row >= 0 ? g_srcs[row].src : p;
        size_t len = row >= 0 ? strlen(name) : n;

        bloom |= 1u << (root_name_hash(name, len) % 31u);
        if (row < 0 || (base >= 0 && strcmp(g_srcs[base].src, g_srcs[row].src))) whole = 0;
        if (row >= 0) base = row;
    }
    DCHECK(!root || bloom != 0, "a value's root walked to no member — root_member answers member 0 of every "
                                "non-NULL root, so its signature would read as no root at all");
    if (root && whole && base >= 0)
        return CONCOLIC_ROOT_SIG_WHOLE | root_name_hash(g_srcs[base].src, strlen(g_srcs[base].src));
    return bloom;
}

/* Whether a declared base other than `name` hashes to `h`: the registry alone can make the whole half's
   equality ambiguous, so an ambiguous match is answered as uncertain rather than as a consumption. */
static int root_hash_shared(uint32_t h, const char *name) {
    for (int i = 0; i < g_srcs_n; i++) {
        int row = member_base_row(g_srcs[i].src, strlen(g_srcs[i].src));

        if (row >= 0 && strcmp(g_srcs[row].src, name) &&
            root_name_hash(g_srcs[row].src, strlen(g_srcs[row].src)) == h)
            return 1;
    }
    return 0;
}

/* One delivered source's verdict against `sig`, by its declared base's name (its own text when undeclared). */
static int root_sig_against(uint32_t sig, const char *src) {
    int row = member_base_row(src, strlen(src));
    const char *name = row >= 0 ? g_srcs[row].src : src;
    uint32_t h = root_name_hash(name, strlen(name));

    if (sig & CONCOLIC_ROOT_SIG_WHOLE) {
        if (row < 0 || (sig & ~CONCOLIC_ROOT_SIG_WHOLE) != h) return CONCOLIC_ROOT_SIG_NONE;
        return root_hash_shared(h, name) ? CONCOLIC_ROOT_SIG_TOUCHES : CONCOLIC_ROOT_SIG_DELIVERED;
    }
    return (sig & (1u << (h % 31u))) ? CONCOLIC_ROOT_SIG_TOUCHES : CONCOLIC_ROOT_SIG_NONE;
}

/* See concolic.h. The delivered sources are src_delivered's own population, the candidate's read, the gate bases
   and the further deliveries, and the co-sources, whose reads answer the bytes the world holds pinned
   (concolic_set_cosources): a delivery too, so a recorded decision over one is answered by the real predicate on
   those bytes. A candidate delivered at its identity, its root declared by no component, joins its root's members to
   the partial half, so a slot over one of them is never read as untouched; one delivered at a declared base's read
   leaves its root's other members the unknowns they are on the path. */
int concolic_root_sig_delivered(uint32_t sig) {
    const char *p;
    size_t n;
    int best = CONCOLIC_ROOT_SIG_NONE, v;

    if (!sig) return CONCOLIC_ROOT_SIG_NONE;
#define ROOT_SIG_TAKE(x) do { if ((x) && src_delivered(x) && (v = root_sig_against(sig, (x))) > best) best = v; } while (0)
    ROOT_SIG_TAKE(g_cand_at);
    for (int i = 0; i < g_gbase_n; i++) ROOT_SIG_TAKE(g_gbase_src[i]);
    for (int i = 0; i < g_dl_n; i++) ROOT_SIG_TAKE(g_dl_src[i]);
#undef ROOT_SIG_TAKE
    for (int i = 0; i < g_co_n; i++)
        if ((v = root_sig_against(sig, g_co_src[i])) > best) best = v;
    if (best == CONCOLIC_ROOT_SIG_NONE && !(sig & CONCOLIC_ROOT_SIG_WHOLE) && g_cand_at && src_delivered(g_cand_at) &&
        member_base_row(g_cand_at, strlen(g_cand_at)) < 0)
        for (int i = 0; root_member(g_cand_root, i, &p, &n); i++)
            if (sig & (1u << (root_name_hash(p, n) % 31u))) return CONCOLIC_ROOT_SIG_TOUCHES;
    return best;
}

/* The constraint key under which a flow records that one of its branches was decided over a declared
   principal (concolic_note_principal_branch). Not a branch identity: concolic_ident_compose's tag keeps it apart
   from every `branch` key. */
#define PRINCIPAL_DECIDED_TAG "principal-decided"

/* The String operands of a method the page called over a declared principal (an origin), filed on each
   principal member of the receiver's root in the running flow's constraint (Cons.ptok), once each. */
static void principal_tokens_note(JSContext *ctx, JSValueConst recv, int argc, JSValueConst *argv) {
    const char *root = concolic_root_c(recv), *p;
    size_t n;

    for (int i = 0; root_member(root, i, &p, &n); i++) {
        char *member;

        if (!src_principal(p, n)) continue;
        member = reclaim_strndup(p, n);
        CHECK(member, "concolic: OOM naming a principal's operand set");
        for (int a = 0; a < argc; a++) {
            const char *tok;
            Cons *c;
            int dup = 0;

            if (!JS_IsString(argv[a])) continue;
            tok = JS_ToCString(ctx, argv[a]);
            CHECK(tok, "concolic: OOM reading a principal's operand");
            c = cons_entry(member);
            for (int k = 0; k < c->nptok && !dup; k++) dup = !strcmp(c->ptok[k], tok);
            if (!dup && *tok) {
                char **grown = reclaim_realloc(c->ptok, (size_t)(c->nptok + 1) * sizeof *grown);

                CHECK(grown, "concolic: OOM recording a principal's operand");
                c->ptok = grown;
                c->ptok[c->nptok] = reclaim_strdup(tok);
                CHECK(c->ptok[c->nptok], "concolic: OOM recording a principal's operand");
                c->nptok++;
            }
            JS_FreeCString(ctx, tok);
        }
        free(member);
    }
}

void concolic_principal_tokens_each(const char *src, void (*cb)(void *ud, const char *tok), void *ud) {
    const Cons *c;

    DCHECK(src && cb, "a principal's operands were enumerated with no principal or no visitor");
    c = cons_find(src);
    if (!c) return;
    for (int i = 0; i < c->nptok; i++) cb(ud, c->ptok[i]);
}

/* Whether a declared principal's bytes reach `v`. */
static bool root_names_principal(JSValueConst v)
{
    const char *root = concolic_root_c(v), *p;
    size_t n;

    for (int i = 0; root_member(root, i, &p, &n); i++)
        if (src_principal(p, n)) return true;
    return false;
}

void concolic_note_principal_branch(JSValueConst cond) {
    const char *f[1] = { "" };
    char *key;

    if (!root_names_principal(cond)) return;
    key = concolic_ident_compose(PRINCIPAL_DECIDED_TAG, f, 1);
    CHECK(key, "concolic: OOM naming a principal decision");
    cons_entry(key)->truth = 1;
    free(key);
}

int concolic_principal_decided(void) {
    const char *f[1] = { "" };
    char *key = concolic_ident_compose(PRINCIPAL_DECIDED_TAG, f, 1);
    const Cons *c;

    CHECK(key, "concolic: OOM naming a principal decision");
    c = cons_find(key);
    free(key);
    return c && c->truth == 1;
}

int concolic_candidate_delivered(void) {
    DCHECK(!g_cand_delivered || g_cand_payload != NULL,
           "a flow is recorded as having delivered its @S payload while no substitution is installed — the "
           "delivery is set at concolic_deliver, which cand_matches only reaches with one installed, so the "
           "two have come apart and every sink observation below this is about to be attributed on a fact "
           "belonging to a candidate that is no longer running");
    return g_cand_delivered;
}

/* The member's own example, computed by running the real read on the parent's example.
 *
 * A concolic whose example is a record is what the real codec hands back:
 * §25.5.2 JSON.parse ( text [ , reviver ] ) over an unknown text runs the engine's own JSON.parse on the
 * source's example, so a loaded config's `region` reaches an @H parameter with the value the run had. A member the record does not hold
 * yields no example, which keeps the gate over it forking instead of inventing a value.
 *
 * Not [[Get]] but JS_GetOwnSlotDesc, which runs none of the page's code: a prototype walk would answer
 * `hasOwnProperty` for members no server wrote, a getter is page code with no flow base under this C
 * activation, and whether the record holds the member is [[GetOwnProperty]]'s question. An accessor therefore
 * answers no example; JSON.parse builds only data properties, so the only route to one is a reviver, which
 * §25.5.2 step 9 hands the walk to. */
/* §10.4.3.5 StringGetOwnProperty ( string, propertyKey ): the own members of a value whose example is a
 * String (§10.4.3 String Exotic Objects is the one primitive wrapper with own properties). Answering them runs
 * the real op on a value the flow had (§6.1.4 The String Type's indexing and `length`) and only fills the
 * derived member's example; the member stays unknown.
 * The attributes are §10.4.3's: step 10 gives an index { [[Writable]]: false, [[Enumerable]]: true,
 * [[Configurable]]: false } and §10.4.3.4 StringCreate ( value, proto ) step 8 makes `length` all false, so
 * the internal methods that write ask JS_IsString first.
 * Step 2's CanonicalNumericIndexString makes `01`, `1.0`, `+1`, ` 1` and `-0` names, not indices; a
 * digits-only test with no leading zero is that intersected with steps 3, 4 and 8.
 * The value comes from the engine's own read, which answers `length` and an in-range index before the
 * page-patchable prototype is consulted; an index at or past the end, the read that would reach the
 * prototype, is answered here as step 8 does.
 * 1 = the string holds this own member; `*out_value` is owned and `*out_flags` is its C/W/E. 0 = none. */
/* How many code units a String example holds: §6.1.4 The String Type's count, the `length` §10.4.3.4 step 8
   defines and the bound §10.4.3.5 step 8 tests an index against. Read through the engine's O(1) answer for a
   String primitive, for the reason above. */
static int64_t string_example_units(JSContext *ctx, JSValueConst example)
{
    JSValue lv;
    int64_t len = 0;

    DCHECK(JS_IsString(example), "the code units of a non-String example were counted — every caller asks "
                                 "JS_IsString first, so this is a walk that reached a record whose example is "
                                 "something else entirely");
    lv = JS_GetPropertyStr(ctx, example, "length");
    DCHECK(JS_IsNumber(lv),
           "a String primitive answered its own `length` with something that is not a Number — the read is "
           "§10.4.3.4 StringCreate ( value, proto ) step 8's own property and the engine answers it off the "
           "string's own count before any prototype is consulted, so a non-Number here is a read that went "
           "somewhere else");
    JS_ToInt64(ctx, &len, lv);
    JS_FreeValue(ctx, lv);
    return len;
}

static int string_example_slot(JSContext *ctx, JSValueConst example, JSAtom atom,
                               JSValue *out_value, int *out_flags)
{
    const char *name;
    int64_t len, i;
    uint64_t idx = 0;
    int is_len, is_idx = 0;

    if (!JS_IsString(example))
        return 0;
    name = JS_AtomToCString(ctx, atom);
    if (!name)
        return 0;   /* a name that would not convert names no member of a String */
    is_len = !strcmp(name, "length");
    if (!is_len && name[0] >= '0' && name[0] <= '9' && !(name[0] == '0' && name[1] != '\0')) {
        /* Ten digits cover every index (2^32-2 has ten); a longer run leaves `name[i]` non-NUL and answers
           "not a member", as step 8 does for an index past the end. The bound also keeps the accumulate inside
           uint64_t. */
        for (i = 0; name[i] && i < 10; i++) {
            if (name[i] < '0' || name[i] > '9') break;
            idx = idx * 10 + (uint64_t)(name[i] - '0');
        }
        is_idx = (name[i] == '\0');
    }
    JS_FreeCString(ctx, name);
    if (!is_len && !is_idx)
        return 0;
    len = string_example_units(ctx, example);
    if (is_len) {
        *out_value = JS_NewInt64(ctx, len);
        *out_flags = 0;                    /* §10.4.3.4 step 8: not W, not E, not C */
        return 1;
    }
    if (idx >= (uint64_t)len)
        return 0;                          /* §10.4.3.5 step 8: an index at or past the end holds nothing */
    *out_value = JS_GetPropertyUint32(ctx, example, (uint32_t)idx);
    DCHECK(JS_IsString(*out_value),
           "a String primitive answered an IN-RANGE index with something that is not a String — the engine "
           "answers one off the string's own code units and returns before the primitive's prototype is "
           "reached, so a non-String here is a read that fell through to String.prototype, which the page "
           "owns and which this internal method has no flow base to run");
    *out_flags = JS_PROP_ENUMERABLE;       /* §10.4.3.5 step 10: E only */
    return 1;
}

/* One read of the example's own slot, answering both questions asked about a member: what it holds and whether
   it holds it, with its attributes. They are one §6.2.6 The Property Descriptor Specification Type value, so
   one read answers both. 1 = the example holds an own slot for `atom`; `*out_value` is owned (JS_UNDEFINED for
   an accessor) and `*out_flags` is the slot's C/W/E. 0 = it holds none. */
static int example_slot(JSContext *ctx, JSValueConst parent_example, JSAtom atom,
                        JSValue *out_value, int *out_flags)
{
    JSPropertyDescriptor pd;
    int has;

    *out_value = JS_UNDEFINED;
    *out_flags = 0;
    /* A primitive example has the members §10.4.3 gives it and no others, which for everything but a String is
       none (see string_example_slot). */
    if (!JS_IsObject(parent_example))
        return string_example_slot(ctx, parent_example, atom, out_value, out_flags);
    has = JS_GetOwnSlotDesc(ctx, &pd, parent_example, atom);
    DCHECK(has >= 0,
           "reading a member off a concolic's own example threw — JS_GetOwnSlotDesc runs none of the page's "
           "code and aborts on a Proxy rather than trapping, so the only completion it has is a value, and an "
           "exception raised here would be left on a context with no flow base to hand it to");
    if (has <= 0)
        return 0;
    *out_flags = pd.flags;
    if (pd.flags & JS_PROP_GETSET) {
        JS_FreeValue(ctx, pd.getter);
        JS_FreeValue(ctx, pd.setter);
        return 1;
    }
    *out_value = pd.value;
    return 1;
}

/* The members of an object example a define changed in place. A non-configurable member cannot be moved onto the
   record (§10.1.10.1 OrdinaryDelete step 4 keeps it on the example), so the record's own slots cannot say that
   the page wrote it; the example's in-place record does, under a private key no reflection lists. Both live in
   the example's own slots, so the COW delta isolates them per flow like any other write to it. */
static int concolic_has_own_slot(JSContext *ctx, JSValueConst obj, JSAtom atom);
static JSValue example_written_record(JSContext *ctx, JSValueConst ex)
{
    JSPropertyDescriptor d;
    int r;

    DCHECK(g_written_key != JS_ATOM_NULL, "an example's written members were asked for before concolic_init");
    r = JS_GetOwnSlotDesc(ctx, &d, ex, g_written_key);
    DCHECK(r >= 0, "a slot read of an example's in-place record threw — a shape lookup has no completion but OOM");
    if (r <= 0)
        return JS_UNDEFINED;
    DCHECK(!(d.flags & JS_PROP_GETSET) && JS_IsObject(d.value),
           "an example's in-place record is not the null-prototype object example_note_written hangs there");
    return d.value;
}

/* Whether the page's own define wrote the object example's member `atom` in place. */
static int example_written(JSContext *ctx, JSValueConst ex, JSAtom atom)
{
    JSValue rec = example_written_record(ctx, ex);
    int w = JS_IsObject(rec) && concolic_has_own_slot(ctx, rec, atom);

    JS_FreeValue(ctx, rec);
    return w;
}

/* Records that a define wrote the object example's member `atom` in place: a read of it is then the page's
   value in every world, not the source's. `was` is JS_TRUE, or for a `length` a write past the end raised the unknown length
   that stood before (length_raised). The record has a null prototype, so its own defines reach no page
   code (core/idl_slots.h states the rule). */
static void example_note_written(JSContext *ctx, JSValueConst ex, JSAtom atom, JSValueConst was)
{
    JSValue rec = example_written_record(ctx, ex);

    if (!JS_IsObject(rec)) {
        rec = JS_NewObjectProto(ctx, JS_NULL);
        CHECK(!JS_IsException(rec), "concolic: OOM making an example's in-place record");
        CHECK(JS_DefinePropertyValue(ctx, ex, g_written_key, JS_DupValue(ctx, rec),
                                     JS_PROP_CONFIGURABLE | JS_PROP_WRITABLE) == 1,
              "concolic: an example refused its in-place record, which a private key's define cannot do but on OOM");
    }
    CHECK(JS_DefinePropertyValue(ctx, rec, atom, JS_DupValue(ctx, was), JS_PROP_C_W_E) == 1,
          "concolic: OOM noting a member written in place");
    JS_FreeValue(ctx, rec);
}

static int record_example(JSContext *ctx, const Concolic *c, JSValue *out);

/* The member's example, read off the parent's by §10.1.8.1 OrdinaryGet ( obj, propertyKey, receiver ): 1 with
   `*out` owned (`undefined` included) where one is held, 0 where none is. The walk decides where the member is:
   the parent's own slot, then each [[Prototype]], a primitive's being its realm's %Number.prototype% and kin
   (§6.2.5.5 GetValue ( refRecord ) step 3.a, §7.1.20 ToObject ( arg )). A data property found anywhere is its
   value, so `x.toFixed` over a Number example carries %Number.prototype.toFixed% for the call over it to run.
   A member no object on the chain holds is `undefined`, step 2.b's answer at a null prototype. An accessor
   holds none: step 7 would call the page's getter, which this read has no flow to run. A Proxy link holds none
   for the same reason; it is refused rather than asserted because a primitive's chain is the page's to change. */
static int example_member(JSContext *ctx, JSValueConst parent_example, JSAtom atom, JSValue *out)
{
    JSValue o, proto;
    int flags = 0, found, held;

    *out = JS_UNDEFINED;
    if (JS_IsUndefined(parent_example) || JS_IsNull(parent_example))
        return 0;   /* GetValue step 3.a's ToObject throws here: a real read has no member to answer */
    found = example_slot(ctx, parent_example, atom, out, &flags);
    o = found ? JS_NULL : JS_GetPrototype(ctx, parent_example);
    while (!found && JS_IsObject(o)) {
        if (JS_IsProxy(o)) {
            JS_FreeValue(ctx, o);
            return 0;
        }
        found = example_slot(ctx, o, atom, out, &flags);
        proto = found ? JS_NULL : JS_GetPrototype(ctx, o);
        JS_FreeValue(ctx, o);
        o = proto;
    }
    CHECK(!JS_IsException(o), "concolic: an example's prototype could not be read");
    /* Where the walk stopped and what the presence bit will say are one fact: a held example is a data
       property's value or the chain's end, never an accessor, and the chain's end holds `undefined`. */
    held = !found || !(flags & JS_PROP_GETSET);
    /* An example the real operation computed over a page's own list holds that list's elements, which may be unknown
       themselves (`names.slice(0, n)` over a split): the member's bytes are then the element's. */
    if (held && concolic_is(*out)) {
        JSValue el = *out;

        held = record_example(ctx, JS_GetConcolicRecord(el), out);
        JS_FreeValue(ctx, el);
        return held;
    }
    DCHECK(held ? (found || JS_IsUndefined(*out)) : JS_IsUndefined(*out),
           "a member's example disagrees with where OrdinaryGet found the member — an accessor must hold no "
           "bytes and a member absent along the whole chain must hold `undefined`, or the presence bit the "
           "mint sets from this answer states a value the walk never read");
    return held;
}

/* The [[Prototype]] of each type a ParseJSON value can have, as this realm's intrinsic: an ObjectLiteral's
   %Object.prototype% (ECMAScript §13.2.5.5 Runtime Semantics: Evaluation), an ArrayLiteral's ArrayCreate
   default %Array.prototype% (ECMAScript §10.4.2.2 ArrayCreate ( length [ , proto ] ) step 2), and what
   ECMAScript §7.1.20 ToObject ( arg ) wraps a String, Number or Boolean base in. null has no chain: ECMAScript
   §6.2.5.5 GetValue ( refRecord ) step 3.a throws first. */
static const JSClassID json_type_class[] = {
    JS_CLASS_OBJECT, JS_CLASS_ARRAY, JS_CLASS_STRING, JS_CLASS_NUMBER, JS_CLASS_BOOLEAN,
};

/* §10.1.8.1 OrdinaryGet ( obj, propertyKey, receiver ) for a key no own member of a JSON value holds, asked of
   every type the value can have, since a reply decides the type. 1 with `*out` owned when every chain answers
   the same data value (SameValue; `undefined` where no link holds the key): the read's answer whichever type
   the reply sends. 0 when two chains disagree, or one holds an accessor or a Proxy, whose answer is the
   page's code. `own_length` leaves out the Array and String chains, whose own `length` answers first. */
static int json_chain_member(JSContext *ctx, JSAtom atom, int own_length, JSValue *out)
{
    JSValue first = JS_UNINITIALIZED;
    size_t i;

    *out = JS_UNDEFINED;
    for (i = 0; i < sizeof json_type_class / sizeof json_type_class[0]; i++) {
        JSClassID id = json_type_class[i];
        JSValue proto, v;
        int held, same;

        if (own_length && (id == JS_CLASS_ARRAY || id == JS_CLASS_STRING))
            continue;
        proto = JS_GetClassProto(ctx, id);
        DCHECK(JS_IsObject(proto), "a realm answered a JSON type's intrinsic prototype with no object — the "
                                   "realm is built with all five, so this one was built without one");
        held = example_member(ctx, proto, atom, &v);
        JS_FreeValue(ctx, proto);
        if (!held) {
            JS_FreeValue(ctx, first);
            return 0;
        }
        if (JS_IsUninitialized(first)) {
            first = v;
            continue;
        }
        same = JS_IsSameValue(ctx, first, v);
        JS_FreeValue(ctx, v);
        if (!same) {
            JS_FreeValue(ctx, first);
            return 0;
        }
    }
    DCHECK(!JS_IsUninitialized(first), "no JSON type's chain was asked — at least the Object chain always is");
    *out = first;
    return 1;
}

/* What a Symbol-keyed read of a JSON value stands on, asserted of its example, which is the parse's own
   output: it holds no own member under `atom`, and its [[Prototype]] is this realm's %Object.prototype% or
   %Array.prototype%, so the realm json_chain_member reads intrinsics from is the one that parsed it. */
static void json_value_assert_read(JSContext *ctx, const Concolic *c, JSAtom atom)
{
#if APICLIENT_DEV
    JSValue proto, op, ap, ev;
    int eflags, own;

    if (!c->ex_has)
        return;
    own = example_slot(ctx, c->example, atom, &ev, &eflags);
    JS_FreeValue(ctx, ev);
    DCHECK(!own, "a JSON value's example holds a Symbol-keyed own member — ParseJSON keys every member by a "
                 "String, so this example was built by something other than the parse that minted the value");
    if (!JS_IsObject(c->example))
        return;
    proto = JS_GetPrototype(ctx, c->example);
    op = JS_GetClassProto(ctx, JS_CLASS_OBJECT);
    ap = JS_GetClassProto(ctx, JS_CLASS_ARRAY);
    DCHECK(JS_IsSameValue(ctx, proto, op) || JS_IsSameValue(ctx, proto, ap),
           "a JSON value's example has a [[Prototype]] that is neither this realm's %Object.prototype% nor its "
           "%Array.prototype% — it was parsed in another realm, and the chains json_chain_member reads are this "
           "one's. Carry the parsing realm on the value and read that realm's intrinsics");
    JS_FreeValue(ctx, proto);
    JS_FreeValue(ctx, op);
    JS_FreeValue(ctx, ap);
#else
    (void)ctx; (void)c; (void)atom;
#endif
}

/* Whether a property key is a Symbol: the one key kind no ParseJSON object holds. */
static int atom_is_symbol(JSContext *ctx, JSAtom atom)
{
    JSValue k = JS_AtomToValue(ctx, atom);
    int sym = JS_IsSymbol(k);

    JS_FreeValue(ctx, k);
    return sym;
}

/* Exotic [[Get]]: reading any field of a concolic value yields a derived concolic carrying the field-path
   identity ("{state}.admin"), which is also the @S injection identity. This lets `if (state.admin)` fork and
   lets a candidate inject at a precise source. The derived value carries the parent's example read through,
   so a field the record holds arrives with the server's bytes; either way it stays opaque for control flow,
   because a loaded `features.admin:false` must not concretize the gate or the admin endpoint is lost. */
/* JSConcolicHooks.base_nullish (quickjs.h): this path's own value, where it holds one. */
static int concolic_base_nullish_hook(JSContext *ctx, JSValueConst base)
{
    JSValue bex;
    int nullish;

    DCHECK(concolic_is(base), "a property operator's base was asked of a value that is not unknown input");
    if (!concolic_example_present(base)) return 0;
    bex = concolic_example(ctx, base);
    nullish = JS_IsUndefined(bex) || JS_IsNull(bex);
    JS_FreeValue(ctx, bex);
    return nullish;
}

/* JSConcolicHooks.global_bound and global_unbound (quickjs.h). */
static int concolic_global_bound_hook(JSContext *ctx, JSValueConst value)
{
    (void)ctx;
    return concolic_value_truth(concolic_branch_ident_c(value)) == 1;
}

static void concolic_global_unbound_hook(JSContext *ctx, JSValueConst value)
{
    const char *f[1] = { concolic_branch_ident_c(value) };
    char *key = concolic_ident_compose("branch", f, 1);

    DCHECK(concolic_is(value) && !concolic_branch_neg(value), "an unbound global's value is a negation");
    CHECK(key, "concolic: OOM composing an unbound global's branch key");
    concolic_constrain_branch(key, 0, concolic_base_nullish_hook(ctx, value));
    free(key);
}

/* THE MEMBER STRUCTURE OF A ROOT: which member path of which declared root each member read is, by its `src` and
   its identity. It is a fact about naming, not about a world: a member read's `src` and identity are a pure
   function of its parent's and the field, so one session-wide table answers every flow, and nothing reads a
   structure back out of a spelling. Filled at the member mint; a root's own row (path length 0) is filed with
   its first member. A `parse` row is ECMAScript §25.5.2.1 ParseJSON's value over its parent's String rather than
   a member of it, its last path segment naming the operation. `name` is the member's name to the product under
   its root's event identity (concolic_source_identity), owned, NULL until asked. */
typedef struct { char *src, *ident, *root; char **path; int n; uint8_t parse; char *name; } MemberRow;
static MemberRow *g_members;
static int g_members_n, g_members_cap;
static int *g_members_ix, g_members_ix_cap;   /* open addressing over `src`, -1 empty; at most half full */

static uint64_t member_hash(const char *s)
{
    uint64_t h = 1469598103934665603ull;

    for (; *s; s++) { h ^= (unsigned char)*s; h *= 1099511628211ull; }
    return h;
}

static int member_row_of(const char *src)
{
    if (!g_members_ix_cap) return -1;
    for (uint64_t i = member_hash(src) & (uint64_t)(g_members_ix_cap - 1);; i = (i + 1) & (uint64_t)(g_members_ix_cap - 1)) {
        int r = g_members_ix[i];
        if (r < 0) return -1;
        if (!strcmp(g_members[r].src, src)) return r;
    }
}

static void member_ix_put(int row)
{
    uint64_t i = member_hash(g_members[row].src) & (uint64_t)(g_members_ix_cap - 1);

    while (g_members_ix[i] >= 0) i = (i + 1) & (uint64_t)(g_members_ix_cap - 1);
    g_members_ix[i] = row;
}

static void member_ix_grow(void)
{
    int nc = g_members_ix_cap ? g_members_ix_cap * 2 : 64;
    int *ix = reclaim_malloc((size_t)nc * sizeof *ix);

    CHECK(ix, "concolic: OOM growing the member structure index");
    for (int i = 0; i < nc; i++) ix[i] = -1;
    free(g_members_ix);
    g_members_ix = ix;
    g_members_ix_cap = nc;
    for (int r = 0; r < g_members_n; r++) member_ix_put(r);
}

static int member_row_add(const char *src, const char *ident, const char *root, const char *const *path, int n,
                          int parse)
{
    MemberRow *r;

    if (g_members_n == g_members_cap) {
        int nc = g_members_cap ? g_members_cap * 2 : 16;
        MemberRow *g = realloc(g_members, (size_t)nc * sizeof *g);
        CHECK(g, "concolic: OOM growing the member structure table");
        g_members = g; g_members_cap = nc;
    }
    r = &g_members[g_members_n];
    r->src = reclaim_strdup(src);
    r->ident = ident ? reclaim_strdup(ident) : NULL;
    r->root = reclaim_strdup(root);
    r->n = n;
    r->parse = (uint8_t)parse;
    r->name = NULL;
    r->path = n ? reclaim_malloc((size_t)n * sizeof *r->path) : NULL;
    CHECK(r->src && r->root && (!ident || r->ident) && (!n || r->path), "concolic: OOM filing a member's structure");
    for (int i = 0; i < n; i++) {
        r->path[i] = reclaim_strdup(path[i]);
        CHECK(r->path[i], "concolic: OOM filing a member path");
    }
    g_members_n++;
    if (g_members_n * 2 > g_members_ix_cap) member_ix_grow();
    else member_ix_put(g_members_n - 1);
    return g_members_n - 1;
}

/* Files the member read `src` (identity `ident`) of the parent `c` under field `field`, or for `parse` the
   ParseJSON value `src` of the String `c`, where the parent is a declared root's own read or a node already
   filed. The parent must be the value its `src` names: a derivation carries its operand's `src`, and its
   members are not its operand's. */
static void member_row_file(const Concolic *c, const char *src, const char *ident, const char *field, int parse)
{
    int p;

    if (!CSRC(c) || !c->root || !field || c->src_own != 1) return;
    p = member_row_of(CSRC(c));
    if (p < 0 && strcmp(CSRC(c), c->root)) return;   /* neither a root's own read nor a filed member */
    if (member_row_of(src) >= 0) return;
    if (p < 0 && !strcmp(CSRC(c), c->root) && root_declared_row(c->root) >= 0)
        p = member_row_add(CSRC(c), c->ident, c->root, NULL, 0, 0);
    if (p < 0) return;
    {
        int n = g_members[p].n + 1;
        const char **path = reclaim_malloc((size_t)n * sizeof *path);

        CHECK(path, "concolic: OOM composing a member path");
        for (int i = 0; i < n - 1; i++) path[i] = g_members[p].path[i];
        path[n - 1] = field;
        member_row_add(src, ident, g_members[p].root, path, n, parse);
        free(path);
    }
}

void concolic_members_each(const char *root, ConcolicMemberVisit visit, void *ud)
{
    for (int i = 0; i < g_members_n; i++)
        if (!strcmp(g_members[i].root, root))
            visit(g_members[i].src, g_members[i].ident, (const char *const *)g_members[i].path, g_members[i].n,
                  g_members[i].parse, ud);
}

int concolic_member_of_root(const char *src, const char *root)
{
    int r = src ? member_row_of(src) : -1;

    return r >= 0 && !strcmp(g_members[r].root, root);
}

int concolic_value_truth(const char *ident)
{
    const char *f[1] = { ident };
    char *key;
    int arm;

    if (!ident) return -1;
    key = concolic_ident_compose("branch", f, 1);
    CHECK(key, "concolic: OOM composing a value's branch key");
    arm = concolic_branch_decided(key);
    free(key);
    return arm;
}
static char *row_segment(const char *name);

/* See concolic.h. A member of a root that is one event of a sequence is that member of the sequence: the
   event identity with the member path, each segment spelled as a row segment. */
const char *concolic_source_identity(const char *src)
{
    int row, m;

    DCHECK(src != NULL, "a source's identity was asked of no source");
    row = src_row(src, strlen(src));
    if (row >= 0) return g_srcs[row].event ? g_srcs[row].event : src;
    m = member_row_of(src);
    row = m >= 0 && g_members[m].n > 0 ? src_row(g_members[m].root, strlen(g_members[m].root)) : -1;
    if (row < 0 || !g_srcs[row].event) return src;
    if (!g_members[m].name) {
        char *name = reclaim_strdup(g_srcs[row].event);

        CHECK(name != NULL, "concolic: OOM naming a member of an event sequence");
        for (int i = 0; i < g_members[m].n; i++) {
            char *seg = row_segment(g_members[m].path[i]), *grown = shape_cat(name, ".", seg);

            free(seg);
            free(name);
            name = grown;
        }
        g_members[m].name = name;
    }
    return g_members[m].name;
}

/* What a cut display holds before its digest (shape_cut): U+2026 HORIZONTAL ELLIPSIS, then a brace no other display opens so. */
#define SHAPE_CUT_MARK "\xe2\x80\xa6{#"

/* The row of the event `src` is delivered by, or -1 for a source that is none. */
static int event_row(const char *src)
{
    int row = src_row(src, strlen(src)), m;

    if (row < 0 && (m = member_row_of(src)) >= 0) row = src_row(g_members[m].root, strlen(g_members[m].root));
    while (row >= 0 && !g_srcs[row].event && g_srcs[row].parent) row = src_row(g_srcs[row].parent, strlen(g_srcs[row].parent));
    return row >= 0 && g_srcs[row].event ? row : -1;
}

char *concolic_event_normal(const char *text, const char *src)
{
    const int row = event_row(src);
    const char *own = row >= 0 ? g_srcs[row].src : NULL, *event = row >= 0 ? g_srcs[row].event : NULL, *cut;
    size_t common = 0, on = own ? strlen(own) : 0, en = own ? strlen(event) : 0, n = 0;
    char *out;

    if (!own) { out = reclaim_strdup(text); CHECK(out, "concolic: OOM spelling an event's display"); return out; }
    while (own[common] && own[common] == event[common]) common++;
    while (common && own[common - 1] != ':') common--;   /* what every event of the sequence begins with */
    DCHECKF(common > 0, "the event `%s` and its sequence `%s` begin with no name of their own", own, event);
    out = reclaim_malloc(strlen(text) * (en > on ? en : on) / on + en + 1);
    CHECK(out, "concolic: OOM spelling an event's display");
    cut = strstr(text, SHAPE_CUT_MARK);
    while (*text && text != cut) {
        if (strncmp(text, own, common)) { out[n++] = *text++; continue; }
        if (strncmp(text, own, on)) { free(out); return NULL; }
        memcpy(out + n, event, en);
        n += en;
        text += on;
    }
    out[n] = 0;
    return out;
}

/* The injection identities of the lists unknown Strings were split into, each in concolic_source_sequence's spelling, once:
   agent state, released with it. */
static char **g_lists;
static int g_lists_n, g_lists_cap;
static HashIndex g_lists_index = HASH_INDEX_INIT;

static int list_noted(const char *src, size_t n)
{
    char *k = reclaim_strndup(src, n);
    int found = 0;

    CHECK(k, "concolic: OOM reading a list's identity");
    for (int i = hash_index_first(&g_lists_index, hash_mix_text(HASH_SEED, k)); i && !found; i = hash_index_next(&g_lists_index, i))
        found = !strcmp(g_lists[i - 1], k);
    free(k);
    return found;
}

char *concolic_source_sequence(const char *src)
{
    const char *s = concolic_source_identity(src);
    char *out = reclaim_malloc(strlen(s) + 1);
    size_t n = 0;

    CHECK(out, "concolic: OOM naming a sequence of values");
    while (*s) {
        size_t digits = n && out[n - 1] == ')' && *s == '.' ? strspn(s + 1, "0123456789") : 0;

        if (digits && (!s[1 + digits] || strchr(".[(", s[1 + digits])) && list_noted(out, n)) {
            out[n++] = '.';
            out[n++] = '*';
            s += 1 + digits;
            continue;
        }
        out[n++] = *s++;
    }
    out[n] = 0;
    return out;
}

/* `v` is the list an unknown String was split into. */
static void list_note(JSValueConst v)
{
    const Concolic *c = JS_GetConcolicRecord(v);
    char *k;

    if (!c || !CSRC(c)) return;
    k = concolic_source_sequence(CSRC(c));
    if (list_noted(k, strlen(k))) { free(k); return; }
    if (g_lists_n == g_lists_cap) {
        int cap = g_lists_cap ? 2 * g_lists_cap : 16;
        char **g = reclaim_realloc(g_lists, (size_t)cap * sizeof *g);

        CHECK(g, "concolic: OOM listing the lists Strings were split into");
        g_lists = g;
        g_lists_cap = cap;
    }
    g_lists[g_lists_n++] = k;
    hash_index_add(&g_lists_index, hash_mix_text(HASH_SEED, k));
}

static uint32_t example_units(JSContext *ctx, JSValueConst ex);
JSValue concolic_piece_slice(JSContext *ctx, JSValueConst s, uint32_t from, uint32_t to, JSValue example);
static void pieces_clip(JSContext *ctx, JSValueConst r, JSValueConst s, uint32_t from, uint32_t to);

/* Element `atom` of a recorded split (Concolic.split_of) while the example array still holds it: its range of
   the split string (split_record) answered as that range's slice (concolic_piece_slice), or JS_UNINITIALIZED
   where it is not one piece's or the page's own. */
static JSValue split_element(JSContext *ctx, const Concolic *c, JSAtom atom)
{
    uint32_t idx;
    JSValue ex, el;

    if (!c->split_rec || !JS_AtomIsIndex(ctx, &idx, atom) || idx >= c->split_n)
        return JS_UNINITIALIZED;
    if (!record_example(ctx, c, &ex) || !JS_IsArray(ex)) {
        JS_FreeValue(ctx, ex);
        return JS_UNINITIALIZED;
    }
    el = JS_GetPropertyUint32(ctx, ex, idx);
    JS_FreeValue(ctx, ex);
    if (!JS_IsString(el)) { JS_FreeValue(ctx, el); return JS_UNINITIALIZED; }
    DCHECKF(example_units(ctx, el) == c->split_pos[2 * idx + 1] - c->split_pos[2 * idx],
            "element %u of a split's example array is not the range the split placed it at", idx);
    return concolic_piece_slice(ctx, c->split_of, c->split_pos[2 * idx], c->split_pos[2 * idx + 1], el);
}

/* `r` is §22.1.3.23 split of `s` by a separator of `sep` units, with no limit, its example the array the real
   split returned: steps 15-17 place element i after elements 0..i-1 and a separator after each, and step 10
   (the empty separator) places code unit i alone. Records each element's range of `s`. */
static void split_record(JSContext *ctx, JSValueConst r, JSValueConst s, uint32_t sep)
{
    Concolic *rc = JS_GetConcolicRecord(r);
    JSValue ex = concolic_example(ctx, r), sx = concolic_example(ctx, s);
    uint32_t start = 0, total = JS_IsString(sx) ? example_units(ctx, sx) : 0;
    int64_t n = 0;

    DCHECK(rc != NULL && !rc->split_rec, "a split was recorded on a value that is no concolic, or twice");
    DCHECK(JS_IsArray(ex) && JS_IsString(sx), "a split's example is not an Array, or its receiver's not a String");
    CHECK(JS_GetLength(ctx, ex, &n) >= 0 && n <= UINT32_MAX, "concolic: a split's example array has no length");
    rc->split_pos = reclaim_malloc((size_t)(n ? n : 1) * 2 * sizeof *rc->split_pos);
    CHECK(rc->split_pos, "concolic: OOM recording a split's element ranges");
    for (uint32_t j = 0; j < (uint32_t)n; j++) {
        JSValue e = JS_GetPropertyUint32(ctx, ex, j);
        uint32_t len;

        DCHECK(JS_IsString(e), "the array a split returned holds a non-String — §22.1.3.23 appends substrings");
        len = example_units(ctx, e);
        DCHECKF(sep > 0 || len == 1, "element %u of a split by the empty separator is %u code units — "
                "§22.1.3.23 step 10 makes each element one code unit", j, len);
        rc->split_pos[2 * j] = start;
        rc->split_pos[2 * j + 1] = start + len;
        start += len + sep;
        JS_FreeValue(ctx, e);
    }
    DCHECKF(n == 0 || rc->split_pos[2 * n - 1] == total, "a split's elements end at unit %u of a %u-unit receiver",
            n ? rc->split_pos[2 * n - 1] : 0, total);
    rc->split_n = (uint32_t)n;
    rc->split_of = JS_DupValue(ctx, s);
    rc->split_rec = 1;
    JS_FreeValue(ctx, ex);
    JS_FreeValue(ctx, sx);
}

/* Whether `atom` may name an own property of an Array exotic object holding only its indices and `length`. */
static int array_own_key(JSContext *ctx, JSAtom atom)
{
    JSAtom length = JS_NewAtom(ctx, "length");
    uint32_t idx;
    int own;

    CHECK(length != JS_ATOM_NULL, "concolic: OOM naming `length`");
    own = atom == length || JS_AtomIsIndex(ctx, &idx, atom);
    JS_FreeAtom(ctx, length);
    return own;
}

/* The member `atom` of the unknown `v` with no example, where its type set in this flow is one primitive type:
   §6.2.5.5 GetValue ( refRecord ) step 3.a's ToObject wraps it in an object whose own keys are a String's
   indices and `length` (§10.4.3.5 StringGetOwnProperty) or none, so any other key is read off the realm's
   %T.prototype% chain in every world. 1 with `*out` owned where that read holds a value (example_member), 0
   otherwise. */
static int primitive_chain_member(JSContext *ctx, JSValueConst v, JSAtom atom, JSValue *out)
{
    static const struct { unsigned ty; JSClassID id; } ROW[] = {
        { CTY_STRING, JS_CLASS_STRING }, { CTY_NUMBER, JS_CLASS_NUMBER }, { CTY_BOOLEAN, JS_CLASS_BOOLEAN },
        { CTY_SYMBOL, JS_CLASS_SYMBOL }, { CTY_BIGINT, JS_CLASS_BIG_INT },
    };
    unsigned ty = cty_of_operand(v);

    *out = JS_UNDEFINED;
    if (ty == CTY_STRING && array_own_key(ctx, atom))
        return 0;
    for (size_t i = 0; i < sizeof ROW / sizeof ROW[0]; i++) {
        if (ROW[i].ty == ty) {
            JSValue proto = JS_GetClassProto(ctx, ROW[i].id);
            int held = example_member(ctx, proto, atom, out);

            JS_FreeValue(ctx, proto);
            return held;
        }
    }
    return 0;
}

/* Whether the running path decided that the unknown length `ident` is over `k - 1`: 1 it is, 0 it is not, -1 undecided. A walk
   asks one position after the other (quickjs-step-request-length.inc.h), so its answers are 1s and then a 0. */
static int length_reaches(const char *ident, uint32_t k)
{
    uint32_t lo = 0, hi = k;
    ConcolicBound b;

    while (lo < hi) {
        const uint32_t at = hi == k ? k - 1 : lo + (hi - lo) / 2;
        char op[48], *key;
        int longer;

        snprintf(op, sizeof op, "LengthOfArrayLike>%u", at);
        key = solver_outcome_key_of(ident, op, 1);
        longer = key ? concolic_branch_decided(key) : -1;
        free(key);
        if (longer == 0) return 0;
        if (longer > 0 && at == k - 1) return 1;
        if (longer > 0) lo = at + 1;
        else hi = at;
    }
    if (!concolic_bound_read(ident, &b)) return -1;
    if (b.has_lo && (b.lo_incl ? b.lo >= k : b.lo >= (double)k - 1)) return 1;
    return b.has_hi && (b.hi_incl ? b.hi < k : b.hi <= k) ? 0 : -1;
}

/* A read of the unknown list `c`'s `length` once a define past the end raised it (ECMAScript §10.4.2.1 [[DefineOwnProperty]]
   ( propertyKey, propertyDesc ) step 2.k): the larger of `was`, the unknown length before, and `k`, one past the highest such
   define. What the path decided of `was` answers which, else the larger is an unknown of its own. */
static JSValue length_raised(JSContext *ctx, const Concolic *c, JSValueConst was, uint32_t k)
{
    const Concolic *w = JS_GetConcolicRecord(was);
    const int reaches = w->ident ? length_reaches(w->ident, k) : -1;
    char num[16], *shape, *ident;
    const char *f[2] = { w->ident, num };

    DCHECK(k > 0, "a define past the end of a list left it empty");
    if (reaches == 1) return JS_DupValue(ctx, was);
    if (reaches == 0) return JS_NewUint32(ctx, k);
    snprintf(num, sizeof num, "%u", k);
    shape = shape_cat("Math.max(", w->shape, ", ", num, ")");
    ident = concolic_ident_compose("length raised to", f, 2);
    if (!w->ident) nameless_carry(w);
    {
        JSValue r = concolic_alloc(ctx, shape, shape, c->root, c->root_whose, ident, JS_NewUint32(ctx, k));

        free(shape);
        return r;
    }
}
static int array_example_length(JSContext *ctx, JSValueConst ex, uint32_t *len);

static JSValue concolic_exotic_get(JSContext *ctx, JSValueConst obj, JSAtom atom, JSValueConst receiver) {
    (void)receiver;
    Concolic *c = JS_GetConcolicRecord(obj);
    const char *field, *f[2];
    char *shape, *ident;
    JSValue r;

    if (!c) return JS_UNDEFINED;
    /* A member the page's own define wrote in place holds the page's value in every world, so no source read
       answers it: neither the candidate below nor the member mint. */
    {
        JSValue wex, wv;
        int wflags;

        if (record_example(ctx, c, &wex) && JS_IsObject(wex) && example_written(ctx, wex, atom)) {
            int held = example_slot(ctx, wex, atom, &wv, &wflags);

            DCHECK(held && !(wflags & JS_PROP_GETSET),
                   "a member noted as written in place is not a data property of the example — the note is made "
                   "only after the example's own define accepted a value for it, and it is never deleted");
            {
                JSValue rec = example_written_record(ctx, wex), was = JS_GetProperty(ctx, rec, atom);
                uint32_t k;

                JS_FreeValue(ctx, rec);
                if (concolic_is(was)) {
                    JS_FreeValue(ctx, wv);
                    (void)array_example_length(ctx, wex, &k);
                    wv = length_raised(ctx, c, was, k);
                }
                JS_FreeValue(ctx, was);
            }
            JS_FreeValue(ctx, wex);
            return wv;
        }
        JS_FreeValue(ctx, wex);
    }
    field = JS_AtomToCString(ctx, atom);
    shape = shape_cat(c->shape ? c->shape : "{}", ".", field ? field : "?");
    f[0] = c->ident; f[1] = field;                           /* a name that would not convert -> no identity */
    ident = concolic_ident_compose(".", f, 2);
    member_row_file(c, shape, ident, field, 0);
    if (field) JS_FreeCString(ctx, field);
    if (cand_matches(shape)) {                               /* candidate run: this source -> the concrete breakout */
        DCHECK(!cand_verifying(), "a witness verification was delivered at a member read — its root is one "
                                  "delivered through the address, whose base is a source read");
        r = concolic_deliver(ctx, shape, c->root, g_cand_bytes);
        free(shape); free(ident);
        return r;
    }
    r = pin_of(ctx, shape);                                  /* an EQ gate pinned this source -> the real value */
    if (!JS_IsUninitialized(r)) {
        free(shape); free(ident);
        return r;
    }
    r = split_element(ctx, c, atom);
    if (!JS_IsUninitialized(r)) {
        free(shape); free(ident);
        return r;
    }
    /* An Array exotic object in every world owns only its indices and `length`, so any other key is read off
       %Array.prototype%'s chain (§10.1.8.1 OrdinaryGet step 2), which is concrete. An accessor or Proxy there
       answers by the page's code, which this read has no flow to run, and leaves the unknown member below. */
    if (c->is_array && !array_own_key(ctx, atom)) {
        JSValue proto = JS_GetClassProto(ctx, JS_CLASS_ARRAY);
        int held = example_member(ctx, proto, atom, &r);

        JS_FreeValue(ctx, proto);
        if (held) {
            free(shape); free(ident);
            return r;
        }
    }
    /* Ties the arm above to the predicate, while both spellings of one question are in hand: `pin_of` and
       `concolic_src_pinned` each test the same chain, and a divergence would be silent in both directions.
       The candidate arm has already returned, so no substitution disjunct is needed here (concolic_new's copy
       needs one because its candidate path falls through). This goes when `pin_of` is routed through the
       predicate, making the divergence unspellable. */
    DCHECK(!concolic_src_pinned(shape),
           "a source this flow had PINNED reached the ordinary member mint — `pin_of` answered NO PIN for a "
           "path `concolic_src_pinned` says is pinned, so the two spellings of one question over one chain "
           "have diverged. Every later read of this member composes a value this flow has already proved "
           "otherwise, and decide.c's fork-over-pinned row counts a fork the mint was to have decided");
    /* A JSON value's own keys are Strings, so a Symbol names none of them and the read is its type's chain.
       Where every type's chain agrees, that answer is the read's whatever the reply sends: concrete, with no
       unknown to fork on or to deliver a candidate at.
       Named residual. Not covered: chains that disagree (Array and String hold @@iterator; Object, Number and
       Boolean do not) leave the read the unknown member below. Next diff: ask the type through the branch seam
       and answer each arm from its own chain. How its absence shows: a flow that decided `Array.isArray(x)`
       still forks a branch over `x[Symbol.iterator]`. */
    if (c->json_value && atom_is_symbol(ctx, atom)) {
        JSValue v;

        json_value_assert_read(ctx, c, atom);
        if (json_chain_member(ctx, atom, 0, &v)) {
            free(shape); free(ident);
            return v;
        }
    }
    /* src = the field path (a precise @S injection point); root = the parent's, unchanged. A field of an
       unknown object is controlled separately, hence the new injection identity, but arrives by the same route
       as the object's bytes, and a report must say so. */
    {
        JSValue pex, mex = JS_UNDEFINED;
        int held = record_example(ctx, c, &pex) ? example_member(ctx, pex, atom, &mex)
                                                : primitive_chain_member(ctx, obj, atom, &mex);
        int nrow = c->root ? root_named_access_row(c->root) : -1;
        char *nsrc = NULL;

        /* A member of an element named access reached over unknown markup is reached along a longer path, so
           it roots at its own named-access row: the markup that makes this member the payload differs. */
        if (nrow >= 0 && g_srcs[nrow].path && !atom_is_symbol(ctx, atom)) {
            const char *mname = JS_AtomToCString(ctx, atom);

            CHECK(mname != NULL, "concolic: OOM reading a member's name");
            {
                char *seg = row_segment(mname), *path = shape_cat(g_srcs[nrow].path, ".", mname);

                nsrc = shape_cat(g_srcs[nrow].src, ".", seg);
                concolic_declare_named_source(nsrc, g_srcs[nrow].parent, path);
                free(seg);
                free(path);
            }
            JS_FreeCString(ctx, mname);
        }
        /* A member of a JSON value rooted at a JSON row is the member one segment further into the same text. */
        int jrow = c->json_value && c->root ? src_row(c->root, strlen(c->root)) : -1;

        if (jrow >= 0 && g_srcs[jrow].json && !atom_is_symbol(ctx, atom)) {
            const char *mname = JS_AtomToCString(ctx, atom);

            CHECK(mname != NULL, "concolic: OOM reading a member's name");
            {
                char *seg = row_segment(mname);
                char *path = *g_srcs[jrow].json ? shape_cat(g_srcs[jrow].json, ".", seg) : shape_cat(seg);

                DCHECK(nsrc == NULL, "a member read extended a named-access row and a JSON row at once");
                nsrc = shape_cat(g_srcs[jrow].src, ".", seg);
                concolic_declare_json_source(nsrc, g_srcs[jrow].parent, path);
                free(seg);
                free(path);
            }
            JS_FreeCString(ctx, mname);
        }
        JS_FreeValue(ctx, pex);
        /* The identity above was composed from the parent's own field, so a nameless parent's reason is carried
           here, at the mint that consumes it. */
        if (!c->ident) nameless_carry(c);
        r = nsrc ? concolic_alloc(ctx, nsrc, nsrc, nsrc, c->root_whose, ident, held ? mex : JS_UNDEFINED)
                 : concolic_alloc(ctx, shape, shape, c->root, c->root_whose, ident, held ? mex : JS_UNDEFINED);
        {
            /* A source longer than its bound is kept as its lead and a digest, whose end is no name. */
            Concolic *rc = JS_GetConcolicRecord(r);
            const char *whole = nsrc ? nsrc : shape;

            DCHECK(rc != NULL, "a member read was minted as something that is not a concolic value");
            if (!atom_is_symbol(ctx, atom) && !strcmp(CSRC(rc), whole)) {
                const char *mname = JS_AtomToCString(ctx, atom);
                char *seg = mname ? (nsrc ? row_segment(mname) : reclaim_strdup(mname)) : NULL;

                CHECK(seg != NULL, "concolic: OOM reading a member's name");
                JS_FreeCString(ctx, mname);
                if (*seg) rc->read_at = (uint32_t)(strlen(whole) - strlen(seg));
                free(seg);
            }
        }
        free(nsrc);
        if (held) {
            Concolic *rc = JS_GetConcolicRecord(r);

            DCHECK(rc != NULL, "a member read was minted as something that is not a concolic value");
            rc->ex_has = 1;
        }
    }
    /* A String-keyed member of a JSON value is an own member, itself a JSON value, or absent, when the read
       goes to the type's chain. Where no chain holds the key, the absent read is `undefined` and the member is
       a JSON value too. An Array's or String's own `length` answers before its chain, so that chain is not
       asked for it. */
    if (c->json_value && !atom_is_symbol(ctx, atom)) {
        Concolic *rc = JS_GetConcolicRecord(r);
        const char *name = JS_AtomToCString(ctx, atom);
        int is_len = name && !strcmp(name, "length");
        JSValue v;

        if (name) JS_FreeCString(ctx, name);
        DCHECK(rc != NULL, "a member read was minted as something that is not a concolic value");
        if (json_chain_member(ctx, atom, is_len, &v)) {
            rc->json_value = JS_IsUndefined(v);
            JS_FreeValue(ctx, v);
        }
    }
    /* A member read's `src` is its own shape, so it names this value: the precondition the `pin_of` arm above
       stands on. Recorded for readers other than this mint, such as the CSS cascade asking about a value
       `el.setAttribute('t', cfg.theme)` stashed in the DOM, which have only the JSValue. */
    pin_src_names_self(r);
    /* The name this read went through, kept on the value: the one true source for the method name the call
       handler reports, since a property may be called `a.b` and parsing `{x}.a.b` would answer `b`. Re-asked
       of the atom because `field` was freed above. A name that would not convert leaves this NULL, like the
       identity: a call over it states no predicate and both arms stay. */
    {
        const char *name = JS_AtomToCString(ctx, atom);
        if (name) {
            Concolic *rc = JS_GetConcolicRecord(r);
            DCHECK(rc != NULL, "a member read was minted as something that is not a concolic value");
            DCHECK(rc->member == NULL,
                   "a member read was given a second property name — a value is read under ONE name, so a "
                   "second write is two reads wearing one value and the call over it would report whichever "
                   "of the two landed last");
            rc->member = reclaim_strdup(name);
            CHECK(rc->member, "concolic: OOM recording the name a member read went through");
            if (c->src_own == 1 && CSRC(c)) {
                rc->facet_src = reclaim_strdup(CSRC(c));
                CHECK(rc->facet_src, "concolic: OOM naming a member read's parent");
            }
            JS_FreeCString(ctx, name);
        }
    }
    /* §10.4.3.4 step 8's own `length` of an unknown String is one integer of that String in every world: the
       affine facet names it, so a value computed from it can be compared with the String's own length. */
    if (c->ty == CTY_STRING && concolic_is(r) && !aff_of(r)) {
        const char *name = JS_AtomToCString(ctx, atom);

        if (name && !strcmp(name, "length")) string_length_attach(r, obj);
        if (name) JS_FreeCString(ctx, name);
    }
    /* §10.4.2's own `length` of an Array exotic object is a Number in every world.
       Named residual. Not covered: an element of a split, a String in every world (§22.1.3.23 appends
       substrings), states no type. Next diff builds: the elements' type on the record, written beside is_array.
       Absence shows as: a String method called on a split's element with no example derives an untyped value. */
    if (c->is_array && concolic_is(r)) {
        const char *name = JS_AtomToCString(ctx, atom);

        if (c->cut_list && name && !strcmp(name, "0")) cut_carry(r, obj);
        if (name && !strcmp(name, "length")) {
            concolic_type_state(r, CTY_NUMBER);
            if (!aff_of(r)) array_length_attach(r);
        }
        if (name) JS_FreeCString(ctx, name);
    }
    free(shape);
    return r;
}

/* The type bit of a value that is not an unknown. */
static unsigned cty_of_concrete(JSValueConst v)
{
    if (JS_IsUndefined(v)) return CTY_UNDEFINED;
    if (JS_IsNull(v)) return CTY_NULL;
    if (JS_IsBool(v)) return CTY_BOOLEAN;
    if (JS_IsString(v)) return CTY_STRING;
    if (JS_IsSymbol(v)) return CTY_SYMBOL;
    if (JS_IsNumber(v)) return CTY_NUMBER;
    if (JS_IsBigInt(v)) return CTY_BIGINT;
    DCHECK(JS_IsObject(v), "a value of none of ECMAScript §6.1's eight language types was asked its type");
    return CTY_OBJECT;
}

/* The type facet bit of a value that is not an unknown: its §6.1 type, with an Object split by [[Call]]. */
static unsigned tyf_of_example(JSContext *ctx, JSValueConst v)
{
    unsigned ty = cty_of_concrete(v);

    if (ty != CTY_OBJECT) return tyf_of_cty(ty);
    return JS_IsFunction(ctx, v) ? CONCOLIC_TYF_FUNCTION : CONCOLIC_TYF_OBJECT;
}

/* A SOURCE'S TYPE FACET is a set of CONCOLIC_TYF_* bits: §6.1's eight language types with Object split by
   [[Call]], since §13.5.3.1 typeof tells the two apart. */
#define TYF_OBJECTS (CONCOLIC_TYF_OBJECT | CONCOLIC_TYF_FUNCTION)

/* §13.5.3.1's table: the types each string it answers covers, 0 for a string it never answers. */
static unsigned tyf_of_typeof(const char *name)
{
    static const struct { const char *name; unsigned tyf; } ROW[] = {
        { "undefined", CONCOLIC_TYF_UNDEFINED }, { "object", CONCOLIC_TYF_NULL | CONCOLIC_TYF_OBJECT },
        { "boolean", CONCOLIC_TYF_BOOLEAN }, { "string", CONCOLIC_TYF_STRING }, { "symbol", CONCOLIC_TYF_SYMBOL },
        { "number", CONCOLIC_TYF_NUMBER }, { "bigint", CONCOLIC_TYF_BIGINT }, { "function", CONCOLIC_TYF_FUNCTION },
    };

    for (size_t i = 0; i < sizeof ROW / sizeof ROW[0]; i++) if (!strcmp(ROW[i].name, name)) return ROW[i].tyf;
    return 0;
}

/* What names a value's type in a String. */
enum { TYPE_NAME_TYPEOF = 1, TYPE_NAME_TAG };   /* §13.5.3 typeof; §20.1.3.6 Object.prototype.toString */

/* The types with a value whose name of `kind` is `name`, and in `*only` those whose every value has it. A tag's Object may
   be any, since a page names its @@toStringTag, and a primitive's is its own type's.
   Named residual. Not covered: a page that writes @@toStringTag into a primitive's prototype, whose tag is then not its
   type's. Next diff builds: the realm's @@toStringTag of that prototype read into the name. Absence shows as: an arm of a
   tag's equality on a page that defines Symbol.toStringTag on Number.prototype that no value takes. */
static unsigned tyf_of_name(int kind, const char *name, unsigned *only)
{
    static const struct { const char *tag; unsigned tyf; } PRIMITIVE[] = {
        { "[object Undefined]", CONCOLIC_TYF_UNDEFINED }, { "[object Null]", CONCOLIC_TYF_NULL },
        { "[object Boolean]", CONCOLIC_TYF_BOOLEAN }, { "[object String]", CONCOLIC_TYF_STRING },
        { "[object Symbol]", CONCOLIC_TYF_SYMBOL }, { "[object Number]", CONCOLIC_TYF_NUMBER },
        { "[object BigInt]", CONCOLIC_TYF_BIGINT },
    };
    size_t n = strlen(name);

    if (kind == TYPE_NAME_TYPEOF) return *only = tyf_of_typeof(name);
    DCHECK(kind == TYPE_NAME_TAG, "a type's name was read under no kind");
    *only = 0;
    for (size_t i = 0; i < sizeof PRIMITIVE / sizeof PRIMITIVE[0]; i++)
        if (!strcmp(PRIMITIVE[i].tag, name)) *only = PRIMITIVE[i].tyf;
    return *only | (!strncmp(name, "[object ", 8) && name[n - 1] == ']' ? TYF_OBJECTS : 0u);
}

/* The facet bits a type set covers (every bit for the empty set, which states nothing), and back. */
static unsigned tyf_of_cty(unsigned ty)
{
    unsigned r = 0;

    if (!ty) return CONCOLIC_TYF_ALL;
    if (ty & CTY_UNDEFINED) r |= CONCOLIC_TYF_UNDEFINED;
    if (ty & CTY_NULL) r |= CONCOLIC_TYF_NULL;
    if (ty & CTY_BOOLEAN) r |= CONCOLIC_TYF_BOOLEAN;
    if (ty & CTY_STRING) r |= CONCOLIC_TYF_STRING;
    if (ty & CTY_SYMBOL) r |= CONCOLIC_TYF_SYMBOL;
    if (ty & CTY_NUMBER) r |= CONCOLIC_TYF_NUMBER;
    if (ty & CTY_BIGINT) r |= CONCOLIC_TYF_BIGINT;
    if (ty & CTY_OBJECT) r |= TYF_OBJECTS;
    return r;
}

static unsigned cty_of_tyf(unsigned tyf)
{
    unsigned ty = 0;

    if (tyf & CONCOLIC_TYF_UNDEFINED) ty |= CTY_UNDEFINED;
    if (tyf & CONCOLIC_TYF_NULL) ty |= CTY_NULL;
    if (tyf & CONCOLIC_TYF_BOOLEAN) ty |= CTY_BOOLEAN;
    if (tyf & CONCOLIC_TYF_STRING) ty |= CTY_STRING;
    if (tyf & CONCOLIC_TYF_SYMBOL) ty |= CTY_SYMBOL;
    if (tyf & CONCOLIC_TYF_NUMBER) ty |= CTY_NUMBER;
    if (tyf & CONCOLIC_TYF_BIGINT) ty |= CTY_BIGINT;
    if (tyf & TYF_OBJECTS) ty |= CTY_OBJECT;
    return ty;
}

/* Has the running flow's path filed a type facet? A gate on the lookup below only, carried with the pin latch
   (concolic_pins_suspend): a facet lives in the constraint, so this answers "may one exist", never which. */

/* The types this flow proved `c`'s source does not take: its type facet (Cons.types_out). Only a value that owns
   its `src` is that source; a derivation carries its operand's `src` and is not it. */
static unsigned tyf_out_of(const Concolic *c)
{
    const Cons *e;

    if (!g_type_facet_any || !c || c->src_own != 1 || !CSRC(c)) return 0;
    e = cons_find(CSRC(c));
    return e ? e->types_out : 0;
}

/* The types an operand takes: a concrete value's one, an unknown's stated set narrowed by its type facet in the
   running flow, 0 for an unknown neither a mint nor a facet typed. */
static unsigned cty_of_operand(JSValueConst v)
{
    const Concolic *c = JS_GetConcolicRecord(v);
    unsigned out;

    if (!c) return cty_of_concrete(v);
    out = tyf_out_of(c);
    return out ? cty_of_tyf(tyf_of_cty(c->ty) & ~out) : c->ty;
}

/* The facet bits a record's mint states: its type set, less [[Call]] for an Array exotic object (§10.4.2 defines
   none), which §13.5.3.1 typeof tells apart. */
static unsigned tyf_stated(const Concolic *c)
{
    return c->is_array ? CONCOLIC_TYF_OBJECT : tyf_of_cty(c->ty);
}

/* §13.5.3.1 typeof's answer where the operand's remaining types fall in one row of its table: its type set and
   its type facet in the running flow. NULL when more than one row remains. */
static const char *tyf_typeof_fixed(JSValueConst v)
{
    static const char *const NAME[] = { "undefined", "object", "boolean", "string", "symbol", "number", "bigint",
                                        "function" };
    const Concolic *c = JS_GetConcolicRecord(v);
    unsigned tyf = c ? tyf_stated(c) & ~tyf_out_of(c) : tyf_of_cty(cty_of_concrete(v));

    for (size_t i = 0; i < sizeof NAME / sizeof NAME[0]; i++) {
        unsigned row = tyf_of_typeof(NAME[i]);
        if (tyf && !(tyf & ~row)) return NAME[i];
    }
    return NULL;
}

/* The types x may take for §7.2.13 IsLooselyEqual ( x, y ) to answer `holds` against the concrete operand `y`
   (kind `kind`, spelled `tok`), each type decided by the step that answers for it. `num` is ! ToNumber ( y )
   for a String `y` (NaN where it has no numeric value), and `big` whether StringToBigInt ( y ) is defined.
   On the holding arm a type is admitted when some value of it makes the steps answer true; on the failing arm
   when some value makes them answer false, which every type with more than one value does. */
static unsigned tyf_loose(ConcolicLit kind, const char *tok, double num, int big, int holds)
{
    unsigned t = 0;
    double n = kind == CONCOLIC_LIT_NUMBER ? strtod(tok, NULL) : kind == CONCOLIC_LIT_STRING ? num : 0;
    int nan = (kind == CONCOLIC_LIT_NUMBER && (!strcmp(tok, "NaN"))) || (kind == CONCOLIC_LIT_STRING && n != n);
    int zero_one = !nan && (n == 0 || n == 1);

    if (!holds) {
        /* Null and Undefined each hold one value, so the steps decide them outright: steps 2-3 (or step 1 for
           the same type) answer true against null or undefined and false against anything else. */
        t = CONCOLIC_TYF_ALL & ~(CONCOLIC_TYF_NULL | CONCOLIC_TYF_UNDEFINED);
        if (kind != CONCOLIC_LIT_NULL && kind != CONCOLIC_LIT_UNDEFINED)
            t |= CONCOLIC_TYF_NULL | CONCOLIC_TYF_UNDEFINED;
        return t;
    }
    switch (kind) {
    case CONCOLIC_LIT_NULL: case CONCOLIC_LIT_UNDEFINED:
        /* Steps 1-3, and step 4's [[IsHTMLDDA]] object (the host is a web browser). */
        return CONCOLIC_TYF_NULL | CONCOLIC_TYF_UNDEFINED | CONCOLIC_TYF_OBJECT;
    case CONCOLIC_LIT_NUMBER:
        if (nan) return 0;   /* step 1's IsStrictlyEqual and every conversion answer false against NaN */
        t = CONCOLIC_TYF_NUMBER | CONCOLIC_TYF_STRING | TYF_OBJECTS;   /* steps 1, 6, 12 */
        if (zero_one) t |= CONCOLIC_TYF_BOOLEAN;                         /* step 9: ToNumber(x) is 0 or 1 */
        if (isfinite(n) && n == floor(n)) t |= CONCOLIC_TYF_BIGINT;      /* step 13: an integral value */
        return t;
    case CONCOLIC_LIT_STRING:
        t = CONCOLIC_TYF_STRING | TYF_OBJECTS;                           /* steps 1 and 12 */
        if (!nan) t |= CONCOLIC_TYF_NUMBER;                              /* step 5 */
        if (zero_one) t |= CONCOLIC_TYF_BOOLEAN;                         /* steps 9 then 5 */
        if (big) t |= CONCOLIC_TYF_BIGINT;                               /* step 7 */
        return t;
    case CONCOLIC_LIT_BOOL:
        /* Step 10 makes y a Number, 0 or 1, which every type step 1, 6, 12 or 13 relates to it admits. */
        return CONCOLIC_TYF_BOOLEAN | CONCOLIC_TYF_NUMBER | CONCOLIC_TYF_STRING | CONCOLIC_TYF_BIGINT | TYF_OBJECTS;
    case CONCOLIC_LIT_BIGINT:
        t = CONCOLIC_TYF_BIGINT | CONCOLIC_TYF_NUMBER | CONCOLIC_TYF_STRING | TYF_OBJECTS;   /* steps 1, 8, 12, 13 */
        if (!strcmp(tok, "0") || !strcmp(tok, "1")) t |= CONCOLIC_TYF_BOOLEAN;           /* step 9 */
        return t;
    default:
        return CONCOLIC_TYF_ALL;
    }
}

/* The types x may take for §7.2.14 IsStrictlyEqual ( x, y ) to answer `holds` against the concrete `y`: step 1
   makes the holding arm y's own type, and on the failing arm only a one-value type equal to y is excluded. */
static unsigned tyf_strict(ConcolicLit kind, const char *tok, int holds)
{
    unsigned own = kind == CONCOLIC_LIT_STRING ? CONCOLIC_TYF_STRING : kind == CONCOLIC_LIT_NUMBER ? CONCOLIC_TYF_NUMBER
                 : kind == CONCOLIC_LIT_BOOL ? CONCOLIC_TYF_BOOLEAN : kind == CONCOLIC_LIT_NULL ? CONCOLIC_TYF_NULL
                 : kind == CONCOLIC_LIT_UNDEFINED ? CONCOLIC_TYF_UNDEFINED : kind == CONCOLIC_LIT_BIGINT ? CONCOLIC_TYF_BIGINT
                 : 0;

    if (!own) return CONCOLIC_TYF_ALL;
    if (holds) return kind == CONCOLIC_LIT_NUMBER && !strcmp(tok, "NaN") ? 0 : own;   /* step 2's Number::equal */
    return own & (CONCOLIC_TYF_NULL | CONCOLIC_TYF_UNDEFINED) ? CONCOLIC_TYF_ALL & ~own : CONCOLIC_TYF_ALL;
}

/* A facet left with no type is a world no value produces: an equality's emptied arm is refined away before it
   is filed (concolic_equality_outcome), so the narrowings that can reach it are an operation that throws a
   TypeError for every remaining type, a throw arm its hook does not fork. `file`/`line` are the narrowing's. */
#define type_facet_narrow(src, admitted) type_facet_narrow_at((src), (admitted), __FILE__, __LINE__)
static void type_facet_narrow_at(const char *src, unsigned admitted, const char *file, int line)
{
    Cons *e = cons_entry(src);

    e->types_out |= (unsigned short)(CONCOLIC_TYF_ALL & ~admitted);
    g_type_facet_any = 1;
    DCHECKF(e->types_out != CONCOLIC_TYF_ALL,
            "%s:%d left %s no type: the operation throws a TypeError in every world this flow admits — build "
            "its throw arm as a forked completion, as a throwing builtin forks one", file, line, src);
}

/* The types whose values hold a callable under the property `name`, as the running realm's intrinsic chains
   stand: Undefined and Null hold none (§6.2.5.5 GetValue ( refRecord ) step 3.a's ToObject throws), a
   primitive type holds one where its %T.prototype% chain does (an accessor or a Proxy link answers by the
   page's code, so it keeps the type), and an Object or a function may hold its own. */
static unsigned tyf_callable_member(JSContext *ctx, const char *name)
{
    static const struct { JSClassID id; unsigned tyf; } PRIM[] = {
        { JS_CLASS_BOOLEAN, CONCOLIC_TYF_BOOLEAN }, { JS_CLASS_STRING, CONCOLIC_TYF_STRING },
        { JS_CLASS_SYMBOL, CONCOLIC_TYF_SYMBOL }, { JS_CLASS_NUMBER, CONCOLIC_TYF_NUMBER },
        { JS_CLASS_BIG_INT, CONCOLIC_TYF_BIGINT },
    };
    JSAtom atom = JS_NewAtom(ctx, name);
    unsigned t = TYF_OBJECTS;

    CHECK(atom != JS_ATOM_NULL, "concolic: OOM naming a called member");
    for (size_t i = 0; i < sizeof PRIM / sizeof PRIM[0]; i++) {
        JSValue proto = JS_GetClassProto(ctx, PRIM[i].id), v;

        DCHECK(JS_IsObject(proto), "a realm answered a primitive type's intrinsic prototype with no object");
        if (!example_member(ctx, proto, atom, &v) || JS_IsFunction(ctx, v)) t |= PRIM[i].tyf;
        JS_FreeValue(ctx, v);
        JS_FreeValue(ctx, proto);
    }
    JS_FreeAtom(ctx, atom);
    return t;
}

void concolic_type_facet_file(JSValueConst v, unsigned admitted)
{
    const Concolic *c = JS_GetConcolicRecord(v);

    DCHECK(c != NULL && admitted != 0 && !(admitted & ~CONCOLIC_TYF_ALL),
           "a type facet was filed on a value that is not unknown input, or with an empty or foreign type set");
    if (c->src_own == 1 && CSRC(c)) type_facet_narrow(CSRC(c), admitted);
}

void concolic_ordering_facet(JSValueConst cond, int holds)
{
    const Concolic *c = JS_GetConcolicRecord(cond);

    DCHECK(c != NULL && c->rel_op != REL_NONE, "an ordering facet was asked of a value that records no ordering");
    /* Against a finite Number: §7.2.12 IsLessThan ( x, y, leftFirst ) steps 7-8's ToNumeric throws for a Symbol,
       and an Undefined x is NaN, for which step 9.a's Number::lessThan answers undefined, which every §13.10.1
       relational production returns as false. */
    if (c->facet_src)
        type_facet_narrow(c->facet_src, CONCOLIC_TYF_ALL & ~CONCOLIC_TYF_SYMBOL &
                                        ~(holds ? CONCOLIC_TYF_UNDEFINED : 0u));
}

/* JSConcolicHooks.true_only_of. */
static void concolic_true_only_of_hook(JSValueConst r, JSValueConst subject, unsigned lang_types)
{
    Concolic *p = JS_GetConcolicRecord(r);
    const Concolic *c = JS_GetConcolicRecord(subject);

    DCHECK(p != NULL && c != NULL && lang_types != 0, "a type test over no unknown, or one no type passes, was stated");
    DCHECK(p->facet_src == NULL, "a type test was stated on a value that is an ordering or a member's read");
    if (c->src_own != 1 || !CSRC(c)) return;
    p->facet_src = reclaim_strdup(CSRC(c));
    CHECK(p->facet_src, "concolic: OOM naming a type test's subject");
    p->true_types = (unsigned short)lang_types;
}

void concolic_type_test_facet(JSValueConst cond, int arm)
{
    const Concolic *c = JS_GetConcolicRecord(cond);

    if (arm && c && c->true_types) type_facet_narrow(c->facet_src, c->true_types);
}

/* The types the equality `c` admits for the value it compares on the arm where it `holds`, and in `*subject`
   the `src` whose facet holds that value's types (NULL where it owns none): a type's name by the types that have
   it (tyf_of_name), a `==` by §7.2.13, any other equality by §7.2.14. */
static unsigned eq_admitted(JSContext *ctx, const Concolic *c, int holds, const char **subject)
{
    double num = 0;
    int big = 0;

    *subject = NULL;
    if (c->cmp_typeof) {
        unsigned only = 0, some = c->cmp_kind == CONCOLIC_LIT_STRING ? tyf_of_name(c->cmp_typeof, c->cmp_tok, &only) : 0;

        *subject = c->cmp_typeof_of;
        return holds ? some : CONCOLIC_TYF_ALL & ~only;
    }
    if (c->cmp_src_own == 1 && CSRC(c)) *subject = CSRC(c);
    if (c->cmp_algo != JS_CONCOLIC_EQ_LOOSE) return tyf_strict((ConcolicLit)c->cmp_kind, c->cmp_tok, holds);
    if (c->cmp_kind == CONCOLIC_LIT_STRING) {
        JSValue str = JS_NewString(ctx, c->cmp_tok);
        double d;

        CHECK(!JS_IsException(str), "concolic: OOM converting an equality's token");
        CHECK(JS_ToFloat64(ctx, &d, str) == 0, "concolic: ToNumber of a String token threw");
        num = d;
        big = JS_StringToBigIntDefined(ctx, str);
        CHECK(big >= 0, "concolic: StringToBigInt of a String token threw");
        JS_FreeValue(ctx, str);
    }
    return tyf_loose((ConcolicLit)c->cmp_kind, c->cmp_tok, num, big, holds);
}

int concolic_equality_facet(JSContext *ctx, JSValueConst cond, int holds)
{
    const Concolic *c = JS_GetConcolicRecord(cond);
    const char *subject;
    unsigned admitted;

    DCHECK(c != NULL && c->cmp_op != OPCMP_NONE && c->cmp_tok != NULL,
           "an equality facet was asked of a value that records no equality with a token");
    admitted = eq_admitted(ctx, c, holds, &subject);
    if (subject) type_facet_narrow(subject, admitted);
    return c->cmp_typeof != 0;
}

/* The recognizers a language facet names, in the order the agent first filed them: a bit is an index here. They
   are code, the same in every flow, so the table is the agent's and only the bits are a flow's. */
static const ConcolicLang *g_langs[16];
static int g_nlangs;

void concolic_lang_file(JSValueConst v, const ConcolicLang *lang, int member)
{
    const Concolic *c = JS_GetConcolicRecord(v);
    Cons *e;
    int b;

    DCHECK(c != NULL && lang != NULL && lang->in != NULL && (member == 0 || member == 1),
           "a language facet was filed on a value that is not unknown input, or with no language or arm");
    if (c->src_own != 1 || !CSRC(c)) return;
    for (b = 0; b < g_nlangs && g_langs[b] != lang; b++) {}
    if (b == g_nlangs) {
        CHECK(g_nlangs < (int)(sizeof g_langs / sizeof g_langs[0]),
              "concolic: more language recognizers than a facet has bits");
        DCHECKF(lang->in(lang->member, strlen(lang->member)) && !lang->in(lang->nonmember, strlen(lang->nonmember)),
                "a language's exemplars disagree with its recognizer: member \"%s\", nonmember \"%s\"",
                lang->member, lang->nonmember);
        g_langs[g_nlangs++] = lang;
    }
    e = cons_entry(CSRC(c));
    if (member) e->lang_in |= (unsigned short)(1u << b);
    else e->lang_out |= (unsigned short)(1u << b);
    DCHECKF(!(e->lang_in & e->lang_out), "%s is both in and out of one language on this flow's path — a "
            "component forked over membership it had already decided", CSRC(c));
}

int concolic_lang_admits(const char *subject, const char *tok)
{
    const Cons *e = subject && g_nlangs ? cons_find(subject) : NULL;
    size_t len = strlen(tok);
    int b;

    if (!e) return 1;
    for (b = 0; b < g_nlangs; b++) {
        unsigned bit = 1u << b;

        if (!((e->lang_in | e->lang_out) & bit)) continue;
        if (!g_langs[b]->in(tok, len) != !(e->lang_in & bit)) return 0;
    }
    return 1;
}

int concolic_lang_exemplars(const char *src, const char **out, int cap)
{
    const Cons *e = src && g_nlangs ? cons_find(src) : NULL;
    int b, n = 0;

    for (b = 0; e && b < g_nlangs && n < cap; b++) {
        unsigned bit = 1u << b;

        if (e->lang_in & bit) out[n++] = g_langs[b]->member;
        else if (e->lang_out & bit) out[n++] = g_langs[b]->nonmember;
    }
    return n;
}

int concolic_equality_outcome(JSContext *ctx, JSValueConst cond)
{
    const Concolic *c = JS_GetConcolicRecord(cond);
    const char *subject;
    unsigned can_hold, can_fail, types;

    if (!c || c->cmp_op == OPCMP_NONE || !c->cmp_tok) return -1;
    DCHECK(c->cmp_subj_types != 0, "an equality reached its outcome with no stated subject type set — both "
                                   "equality mints state one");
    can_hold = eq_admitted(ctx, c, 1, &subject);
    can_fail = eq_admitted(ctx, c, 0, &subject);
    /* A strict equality with a String holds only for that String, which is its own ToString; a loose one
       compares through ToNumber and is left to the type facet. */
    if (!c->cmp_typeof && c->cmp_algo != JS_CONCOLIC_EQ_LOOSE && c->cmp_kind == CONCOLIC_LIT_STRING &&
        !concolic_lang_admits(subject, c->cmp_tok))
        can_hold = 0;
    types = c->cmp_subj_types & (subject ? concolic_types(subject) : CONCOLIC_TYF_ALL);
    DCHECKF(types & (can_hold | can_fail),
            "an equality against %s (typeof subject %d) over %s admits types 0x%x holding and 0x%x failing, and "
            "its subject takes only 0x%x (stated 0x%x): every arm is a world no value produces", c->cmp_tok,
            c->cmp_typeof, subject ? subject : "(no src)", can_hold, can_fail, types, c->cmp_subj_types);
    if ((types & can_hold) && (types & can_fail)) return -1;
    return (types & can_hold) != 0;
}

int concolic_cmp_is_typeof(JSValueConst cond)
{
    const Concolic *c = JS_GetConcolicRecord(cond);

    return c && c->cmp_typeof;
}

unsigned concolic_types(const char *src)
{
    const Cons *e = src && g_type_facet_any ? cons_find(src) : NULL;

    return CONCOLIC_TYF_ALL & ~(e ? e->types_out : 0u);
}

/* State a fresh mint's type set: what its algorithm fixes the result's type to. Once per value, and the
   example the mint attached (if any) is one of those types. A candidate re-fire's mint answers the attacker's
   bytes, a real value with no record, and states nothing. `file`/`line` are the mint's. */
static void concolic_type_state_at(JSValueConst r, unsigned ty, const char *file, int line)
{
    Concolic *c;

    if (!concolic_is(r)) return;
    c = JS_GetConcolicRecord(r);
    DCHECKF(ty != 0 && c->ty == 0, "%s:%d stated a type set that is empty, or stated one twice", file, line);
    DCHECKF(!c->ex_has || (cty_of_concrete(c->example) & ty),
            "%s:%d minted a value whose example is of a type outside the set its algorithm fixes", file, line);
    c->ty = (uint8_t)ty;
#if APICLIENT_DEV
    if (c->src_own == 1 && CSRC(c)) APICLIENT_UNPRICED_BLOCK { mint_examples_note_types(CSRC(c), ty, file, line); }
#endif
}

/* JSConcolicHooks.type_fix: the set the standard fixes for a value the engine just derived. */
static void concolic_type_fix_hook(JSContext *ctx, JSValueConst v, unsigned lang_types)
{
    (void)ctx;
    DCHECK(concolic_is(v), "a type was fixed for a value that is not an unknown");
    concolic_type_state(v, cty_of_tyf(lang_types));
}

/* JSConcolicHooks.type_facet: an engine algorithm's fork over `v`'s type took the `admitted` arm. */
static void concolic_type_facet_hook(JSContext *ctx, JSValueConst v, unsigned admitted)
{
    (void)ctx;
    concolic_type_facet_file(v, admitted);
}

/* JSConcolicHooks.result_types: the set a built-in's definition declares for the completion `v`. */
static void concolic_result_types_hook(JSContext *ctx, JSValueConst v, unsigned lang_types)
{
    Concolic *c = JS_GetConcolicRecord(v);

    (void)ctx;
    DCHECK(c != NULL && lang_types != 0, "a completion's types were declared for no unknown, or as the empty set");
    if (!c->ty) { concolic_type_state(v, cty_of_tyf(lang_types)); return; }
    DCHECKF(tyf_of_cty(c->ty) & lang_types,
            "a built-in whose definition declares the completion types 0x%x completed with `%s`, whose own "
            "mint states 0x%x: the two share no type, so one of the declarations is wrong", lang_types,
            c->shape ? c->shape : "{}", tyf_of_cty(c->ty));
}

/* The equality algorithms, spelled once: the identity's operator field. concolic_new_cmp composes the same
   field for a component whose IDL member is a comparison, and the two must agree exactly or a page writing
   the comparison the component declares would fork again over the same predicate. There is no inequality
   spelling: concolic_cmp_hook mints `!=` and `!==` as negations of these. */
static const char *cmp_op_ident(JSConcolicEqOp op) {
    if (op == JS_CONCOLIC_EQ_STRICT) return "===";
    /* Not `===`'s spelling: the two answer NaN differently, so one key would let either decide the other. */
    if (op == JS_CONCOLIC_EQ_SAME_VALUE_ZERO) return "SameValueZero";
    DCHECK(op == JS_CONCOLIC_EQ_LOOSE,
           "an equality was spelled for an algorithm quickjs.h does not declare — the identity would name a "
           "predicate no operator produces, and two real ones would compose under it");
    return "==";
}

/* Mint a comparison result: the boolean `if (x === 'admin')` and `if (x < 700)` branch on. Its identity is
 * the operator and both operands, the whole predicate, so to decide.c it is an ordinary derived value.
 * `ia`/`ib` are the operands' identities in composition order and are consumed. `eq_kind` and `tok` are the
 * pin, which only an equality against a concrete side has; an ordering narrows a domain and determines no
 * value. `shape` is the predicate as the page wrote it, each operand spelled by derived_operand_shape, and is
 * consumed: it is what a report states a decision over this result as. */
static JSValue pred_new(JSContext *ctx, const char *op, const char *src, const char *root,
                        unsigned root_whose, char *ia, char *ib,
                        int eq_kind, int algo, ConcolicLit tok_kind, const char *tok, const char *subj,
                        char *shape)
{
    const char *f[3];
    char *ident;
    JSValue r;
    Concolic *c;

    DCHECK(op != NULL,
           "a comparison result was minted with no OPERATOR. The operator is half the predicate: without it "
           "`x < 700` and `x > 700` compose to one identity, the flow's record of either DECIDES the other, "
           "and the arm it deletes is one nothing contradicts");
    /* The pin is three fields: the operator says an arm determines something, the token says what, and the
       subject says which value's domain it files under; decide.c reads all three at one line, pinning on one
       arm and excluding on the other. Only the subject may be absent: an operand with no identity has nothing to
       file a domain under. The pin is unaffected; it is keyed by `src`. */
    DCHECK(eq_kind == OPCMP_NONE ? (tok == NULL && subj == NULL) : (tok != NULL),
           "a comparison result's operator and pin token disagree about whether its arms determine anything "
           "— the two are written together at this mint and read together by decide.c, which pins on one arm "
           "and records the exclusion on the other");
    /* The token and its kind are one argument, asserted where they meet: without the kind decide.c would pin
       nine characters for `undefined`, and a kind with no spelling states a type about nothing. Neither is
       recoverable downstream, where only the pair is left. */
    DCHECK((tok != NULL) == (tok_kind != CONCOLIC_LIT_NONE),
           "a comparison result's pin token and its KIND disagree about whether the concrete side can be "
           "spelled at all — the two come from one classification (operand_kind, through literal_tok), so a "
           "value carrying one without the other is a pin whose own mint cannot say what type it pinned");
    /* The algorithm too, for the same reason: it says what the holding arm may conclude. An ordering has
       none; an equality may not omit it, because JS_CONCOLIC_EQ_LOOSE is zero and an omission would claim the
       page wrote `==`. */
    DCHECK(eq_kind == OPCMP_NONE ? algo == CMP_ALGO_NONE
                                 : (algo == JS_CONCOLIC_EQ_LOOSE || algo == JS_CONCOLIC_EQ_STRICT ||
                                    algo == JS_CONCOLIC_EQ_SAME_VALUE_ZERO),
           "a comparison result's operator and its equality ALGORITHM disagree about whether it is an equality "
           "at all — an ordering carrying an algorithm names a §7.2.13/§7.2.14 reading of a predicate neither "
           "defines, and an equality without one is a pin whose arm cannot say whether it determined a value "
           "or merely bounded it");
    DCHECK(shape != NULL, "a comparison result was minted with no display shape");
    f[0] = op; f[1] = ia; f[2] = ib;
    ident = concolic_ident_compose("?", f, 3);
    free(ia); free(ib);
    /* Not a source read, so no candidate substitution (see concolic_alloc's declaration). */
    r = concolic_alloc(ctx, shape, src, root, root_whose, ident, JS_UNDEFINED);
    free(shape);
    c = JS_GetConcolicRecord(r);
    DCHECK(c != NULL, "a comparison result was minted as something that is not a concolic value");
    c->cmp_op = eq_kind;
    c->cmp_tok = tok ? reclaim_strdup(tok) : NULL;
    CHECK(!tok || c->cmp_tok, "concolic: OOM recording the value an equality pins to");
    c->cmp_kind = (signed char)tok_kind;
    c->cmp_algo = (signed char)algo;   /* what the arm may conclude; written with `cmp_op` */
    c->cmp_subj = subj ? reclaim_strdup(subj) : NULL;
    CHECK(!subj || c->cmp_subj, "concolic: OOM recording the value an equality is a fact about");
    concolic_type_state(r, CTY_BOOLEAN);   /* §7.2.13, §7.2.14 and §7.2.12 IsLessThan each answer a Boolean */
    return r;
}

/* The unknown operand's own identity, stamped on a predicate pred_new has just minted; a second call for
   pred_set_bound's reason. Only the equality hook has an operand value to name: concolic_new_cmp's operand is
   a component's own member (HTML §6.2 Page visibility's `hidden`), so no minted operand exists to file an
   example against. Asserted equal to the domain subject: both name one operand. */
static void pred_set_subject_ident(JSValueConst pred, const char *ident) {
    Concolic *c = JS_GetConcolicRecord(pred);

    DCHECK(c != NULL, "an operand identity was stamped on something that is not a comparison result");
    DCHECK(c->cmp_subj != NULL && !strcmp(c->cmp_subj, ident),
           "a predicate's contradiction subject is not the value its domain rows are filed under — both name "
           "the one unknown operand, so a pair that differs files the exclusion and the degrade on two values");
    DCHECK(c->cmp_subj_ident == NULL,
           "a comparison result was given a second subject identity — a predicate is about ONE unknown "
           "operand, so a second write is two values wearing one predicate");
    c->cmp_subj_ident = reclaim_strdup(ident);
    CHECK(c->cmp_subj_ident, "concolic: OOM recording the value an equality is a fact about");
}

/* …and the same identity for an ordering whose other side is known: §7.2.12 IsLessThan's example was run on
   this operand's example and a constant, so an arm contradicting it contradicts the operand's example, as an
   equality's does. */
static void pred_set_order_subject(JSValueConst pred, const char *ident) {
    Concolic *c = JS_GetConcolicRecord(pred);

    DCHECK(c != NULL && c->cmp_op == OPCMP_NONE,
           "an ordering's operand identity was stamped on something that is not an ordering result");
    DCHECK(c->cmp_subj_ident == NULL, "an ordering was given a second subject identity");
    c->cmp_subj_ident = reclaim_strdup(ident);
    CHECK(c->cmp_subj_ident, "concolic: OOM recording the value an ordering is a fact about");
}

/* The ordering's observation, stamped on a predicate pred_new has just minted. A second call rather than four
   more parameters, because only the ordering hook has one and every other caller would spell `REL_NONE, NULL,
   0, NULL`. The facts are written here together, so the one-observation assert has a single site. */
static void pred_set_bound(JSValueConst pred, RelOp rel, const char *tok, double num, const char *subj) {
    Concolic *c = JS_GetConcolicRecord(pred);

    DCHECK(c != NULL, "an ordering's bound was stamped on something that is not a comparison result");
    DCHECK(rel != REL_NONE && tok != NULL && subj != NULL,
           "an ordering's relation, token and subject were not all present at the one line that writes them — "
           "decide.c reads all three at once to state a bound, so a result carrying some of them is a "
           "constraint that can be observed and never reported");
    DCHECK(c->rel_op == REL_NONE, "a comparison result was given a second bound — a predicate is one relation "
                                  "over one pair, so a second write is two facts wearing one identity");
    c->rel_op = rel;
    c->rel_num = num;
    c->rel_tok = reclaim_strdup(tok);
    CHECK(c->rel_tok, "concolic: OOM recording the literal an ordering bounds a value by");
    c->rel_subj = reclaim_strdup(subj);
    CHECK(c->rel_subj, "concolic: OOM recording the value an ordering is a fact about");
}

/* The ordinal of an ordering's subject, stamped on a predicate pred_new has just minted: `rel` of the one-term form
   `f` against the finite `num`, as `T >= ord_at` or its complement. A form's value is an integer in every world, so
   each of §13.10.1's four relations is one of the two, whatever number it is against. Answers the polarity (0 or 1),
   or -1 where the bound leaves the integers a double holds and nothing is stamped. */
static int pred_set_ordinal(JSValueConst pred, const ConcolicAffine *f, RelOp rel, double num)
{
    Concolic *c = JS_GetConcolicRecord(pred);
    int neg = rel == REL_LT || rel == REL_LE;
    /* `k*T + c >= at`, complemented where `neg`. */
    double at = rel == REL_GE || rel == REL_LT ? ceil(num) : floor(num) + 1.0, v = at - f->c, k = f->k[0], m;
    char *spelled;
    const char *key[2];

    DCHECK(c != NULL && f->n == 1 && c->ident != NULL && c->br_key == NULL,
           "an ordinal was stamped on a value that is no ordering of a one-term form, or on one that names another "
           "predicate");
    if (fabs(at) > AFF_EXACT_MAX || fabs(v) > AFF_EXACT_MAX) return -1;
    {
        const int64_t iv = (int64_t)v, ik = (int64_t)k;
        int64_t q = iv / ik;                              /* toward zero */
        const int inexact = iv % ik != 0, down = (iv < 0) != (ik < 0);

        if (inexact && down) q--;                         /* floor(v / k) */
        if (ik > 0) m = (double)(q + inexact);            /* T >= ceil(v / k) */
        else { m = (double)(q + 1); neg = !neg; }         /* T <= floor(v / k), the complement of T >= floor + 1 */
    }
    spelled = shapef("%.17g", m);
    key[0] = f->term[0]; key[1] = spelled;
    c->br_key = concolic_ident_compose("at least", key, 2);
    c->br_neg = (signed char)neg;
    c->ord_term = reclaim_strdup(f->term[0]);
    CHECK(c->ord_term, "concolic: OOM recording an ordering's term");
    c->ord_at = m;
    c->ord_lo = f->lo[0];
    free(spelled);
    return neg;
}

/* What this path's orderings of the same term leave of `cond` (pred_set_ordinal), in the predicate's terms: 1 or 0, or
   -1 where both arms stay open. A principal's always do, as concolic_strpred_outcome's. */
int concolic_ordinal_outcome(JSValueConst cond)
{
    const Concolic *c = JS_GetConcolicRecord(cond);
    ConcolicBound b;

    if (!c || !c->ord_term || root_names_principal(cond)) return -1;
    if (c->ord_at <= c->ord_lo) return 1;
    if (!concolic_bound_read(c->ord_term, &b)) return -1;
    if (b.has_lo && c->ord_at <= b.lo) return 1;
    if (b.has_hi && c->ord_at >= b.hi) return 0;
    return -1;
}

/* The arm this path took of `cond`, filed on its term: inclusive below and exclusive above, both integers. */
void concolic_ordinal_file(JSValueConst cond, int arm)
{
    const Concolic *c = JS_GetConcolicRecord(cond);
    char *txt;

    if (!c || !c->ord_term) return;
    DCHECK(arm == 0 || arm == 1, "an ordinal was filed for an arm that is neither taken nor not-taken");
    txt = shapef("%.17g", c->ord_at);
    concolic_bound(c->ord_term, arm ? REL_GE : REL_LT, c->ord_at, txt);
    free(txt);
}

/* The call predicate's observation, stamped on the result concolic_call_hook has just minted; a second call for
   pred_set_bound's reason. The facts are written here together. `args` is consumed (the array and every
   string), because the caller has just built the only copy. */
static void pred_set_strpred(JSValueConst v, const char *method, char **args, int nargs, const char *subj,
                             int test) {
    Concolic *c = JS_GetConcolicRecord(v);

    DCHECK(c != NULL, "a call predicate was stamped on something that is not a concolic value");
    DCHECK(method != NULL && subj != NULL,
           "a call predicate's method and subject were not both present at the one line that writes them — "
           "decide.c reads them together to state a domain, so a result carrying one of them is a constraint "
           "that can be observed and never reported");
    DCHECK(nargs == 0 || args != NULL,
           "a call predicate was stamped with an argument COUNT and no list — the caller builds both or "
           "neither, so a count alone is an unspellable argument arriving as a spellable one");
    DCHECK(c->sp_meth == NULL,
           "a call result was given a second call predicate — a call is one method over one receiver, so a "
           "second write is two predicates wearing one identity");
    c->sp_meth = reclaim_strdup(method);
    CHECK(c->sp_meth, "concolic: OOM recording the method a gate called on an unknown");
    c->sp_args = args;   /* consume */
    c->sp_nargs = nargs;
    c->sp_test = test;
    c->sp_subj = reclaim_strdup(subj);
    CHECK(c->sp_subj, "concolic: OOM recording the value a call predicate is a fact about");
}

/* Carry a predicate's observation onto its negation, unchanged.
 *
 * decide.c reads the equality, the ordering and the call predicate together with the arm: it pins on the arm
 * that makes the equality true and excludes on the other, states `rel` or `rel_op_negate(rel)` by the arm, and
 * files `holds` as the arm. So the negation lives in the arm (one XOR via `br_neg`), not in the record, which
 * would need three kinds of negation, one of which does not exist: a call predicate has no paired method.
 * This is not a derivation's inversion: `!p` and `p` are the same boolean read through §7.1.2 ToBoolean ( arg ),
 * so nothing is undone (unlike carrying `x.slice(1).startsWith("/api")` onto `x`, which would undo `slice`).
 *
 * `c->member` is not carried: a negation reads no property, and the call handler reports from that field.
 * `c->conj` is not carried either: `!(p ∧ q)` is not a conjunction, and copying the list would let
 * `(!(p ∧ q)) ∧ r` flatten into `p ∧ q ∧ r`, a different proposition. The negation enters a parent set as
 * one opaque member. */
/* The search facts of `s` onto `d`, a comparison over it or its negation. */
static void search_carry_fields(Concolic *d, const Concolic *s) {
    if (!s->search_recv) return;
    DCHECK(d->search_recv == NULL, "a comparison was given the search facts of two operands");
    d->search_recv = reclaim_strdup(s->search_recv);
    d->search_tok = reclaim_strdup(s->search_tok);
    d->search_of = s->search_of ? reclaim_strdup(s->search_of) : NULL;
    CHECK(d->search_recv && d->search_tok && (d->search_of || !s->search_of),
          "concolic: OOM carrying a search's receiver onto its comparison");
    d->search_last = s->search_last;
    d->search_start = s->search_start;
}

/* The match facts of `s` onto `d`, its negation. */
static void match_carry_fields(Concolic *d, const Concolic *s) {
    if (!s->match_recv) return;
    DCHECK(d->match_recv == NULL, "a negation was given the match facts of two operands");
    d->match_recv = reclaim_strdup(s->match_recv);
    d->match_name = reclaim_strdup(s->match_name);
    d->match_of = s->match_of ? reclaim_strdup(s->match_of) : NULL;
    d->match_prog = reclaim_malloc(s->match_prog_len);
    CHECK(d->match_recv && d->match_name && d->match_prog && (d->match_of || !s->match_of),
          "concolic: OOM carrying a match's subject through a negation");
    memcpy(d->match_prog, s->match_prog, s->match_prog_len);
    d->match_prog_len = s->match_prog_len;
    d->match_from_index = s->match_from_index;
}

/* A comparison `res` of the unknown `opq` with the concrete `other`: a search result compared with a Number
   carries the search, which decide.c's branch narrows (concolic_search_facet). */
static void search_carry(JSValueConst res, JSValueConst opq, JSValueConst other) {
    Concolic *d = JS_GetConcolicRecord(res);
    const Concolic *s = JS_GetConcolicRecord(opq);

    if (d && s && !concolic_is(other) && JS_IsNumber(other)) search_carry_fields(d, s);
}

static void pred_carry_through_not(JSValueConst dst, JSValueConst src) {
    Concolic *d = JS_GetConcolicRecord(dst);
    Concolic *s = JS_GetConcolicRecord(src);
    int k;

    DCHECK(d != NULL && s != NULL, "a predicate was carried through a negation between values that are not "
                                   "both concolic — the record read from and the record written to are the "
                                   "same class or there is no observation to carry");
    DCHECK(d->cmp_op == OPCMP_NONE && d->rel_op == REL_NONE && d->sp_meth == NULL,
           "a negation was given a second predicate — a value negates ONE operand, so a record that already "
           "holds an observation is two predicates wearing one identity and decide.c's own asserts would then "
           "fire naming a defect one mint away from here");
    DCHECK(d->conj_n == 0,
           "a negation was minted onto a record that already names a set of CONJUNCTS — a negation is not a "
           "conjunction (`!(p ∧ q)` is a disjunction of two negations), so a parent conjunction would flatten "
           "this value's members into its own set and compose the key of a proposition nothing here states");
    d->cmp_op = s->cmp_op;
    if (s->cmp_tok) {
        d->cmp_tok = reclaim_strdup(s->cmp_tok);
        CHECK(d->cmp_tok, "concolic: OOM carrying an equality's token through a negation");
    }
    d->cmp_kind = s->cmp_kind;   /* the token's other half, carried with it */
    d->cmp_src_own = s->cmp_src_own;   /* …and where its determination may be filed */
    d->cmp_algo = s->cmp_algo;   /* …and what the arm may conclude: `!(x == L)` is `x == L` read the other way
                                    round, so dropping it would make a `==` look like a predicate with no
                                    algorithm. */
    if (s->cmp_subj) {
        d->cmp_subj = reclaim_strdup(s->cmp_subj);
        CHECK(d->cmp_subj, "concolic: OOM carrying an equality's subject through a negation");
    }
    if (s->cmp_subj_ident) {
        d->cmp_subj_ident = reclaim_strdup(s->cmp_subj_ident);
        CHECK(d->cmp_subj_ident, "concolic: OOM carrying an equality's subject identity through a negation");
    }
    if (s->cmp_typeof_of) {
        d->cmp_typeof_of = reclaim_strdup(s->cmp_typeof_of);
        CHECK(d->cmp_typeof_of, "concolic: OOM carrying a typeof equality's operand through a negation");
    }
    d->cmp_typeof = s->cmp_typeof;
    d->cmp_subj_types = s->cmp_subj_types;
    search_carry_fields(d, s);
    match_carry_fields(d, s);
    if (s->cut_recv && !s->cut_list) cut_record(d, s->cut_recv, s->cut_tok, s->cut_stop, 0);
    d->rel_op  = s->rel_op;
    d->rel_num = s->rel_num;
    if ((s->rel_op != REL_NONE || s->true_types) && s->facet_src) {
        d->facet_src = reclaim_strdup(s->facet_src);
        CHECK(d->facet_src, "concolic: OOM carrying a predicate's subject through a negation");
        d->true_types = s->true_types;
    }
    if (s->rel_tok) {
        d->rel_tok = reclaim_strdup(s->rel_tok);
        CHECK(d->rel_tok, "concolic: OOM carrying an ordering's token through a negation");
    }
    if (s->ord_term) {
        d->ord_term = reclaim_strdup(s->ord_term);
        CHECK(d->ord_term, "concolic: OOM carrying an ordering's term through a negation");
        d->ord_at = s->ord_at;
        d->ord_lo = s->ord_lo;
    }
    if (s->rel_subj) {
        d->rel_subj = reclaim_strdup(s->rel_subj);
        CHECK(d->rel_subj, "concolic: OOM carrying an ordering's subject through a negation");
    }
    if (s->sp_meth) {
        d->sp_meth = reclaim_strdup(s->sp_meth);
        CHECK(d->sp_meth, "concolic: OOM carrying a call predicate's method through a negation");
    }
    if (s->sp_subj) {
        d->sp_subj = reclaim_strdup(s->sp_subj);
        CHECK(d->sp_subj, "concolic: OOM carrying a call predicate's subject through a negation");
    }
    d->sp_nargs = s->sp_nargs;
    d->sp_test = s->sp_test;
    if (s->sp_nargs) {
        DCHECK(s->sp_args != NULL,
               "a call predicate carries an argument COUNT with no list — the mint writes both or neither, so "
               "the negation is about to read a list its own operand does not have");
        d->sp_args = reclaim_malloc((size_t)s->sp_nargs * sizeof(char *));
        CHECK(d->sp_args, "concolic: OOM carrying a gate's argument list through a negation");
        for (k = 0; k < s->sp_nargs; k++) {
            d->sp_args[k] = reclaim_strdup(s->sp_args[k]);
            CHECK(d->sp_args[k], "concolic: OOM carrying an argument a gate passed through a negation");
        }
    }
}

/* A comparison-result bool carrying `src <op> tok`, for a component whose IDL member is a comparison over its
   own source (HTML §6.2 Page visibility's `document.hidden` is `visibilityState === "hidden"`). It composes the
   identity the page's own `x === tok` composes, which makes the two one constraint entry (page_visibility.h
   relies on this). */
JSValue concolic_new_cmp(JSContext *ctx, const char *src, int op, ConcolicLit kind, const char *tok) {
    const char *sf[1], *kf[2];
    JSValue r;
    char *shape, *ts, *subj;

    DCHECK(op == OPCMP_EQ,
           "a comparison result was declared with an operator that is not an equality — an inequality is the "
           "negation of one (the caller negates this result), and an ordering is minted by the relational hook");
    /* The component states the kind: only the caller knows it. A member comparing against a number must
       compose the key the page's `x === 5` composes, not the key of a comparison against the string of its
       digits. */
    DCHECK(kind != CONCOLIC_LIT_NONE,
           "a component declared its member as a comparison against an operand this engine cannot spell — an "
           "Object or a Symbol has no identity that survives the park a resumed flow replays through, so a "
           "member whose IDL says it compares against one is stating a predicate no key can name");
    sf[0] = src;
    kf[0] = lit_tag(kind); kf[1] = tok;
    ts = lit_shape(kind, tok);
    shape = shape_cat("{", src ? src : "", "}", cmp_op_ident(JS_CONCOLIC_EQ_STRICT), ts);
    free(ts);
    /* The strict spelling, which makes this one entry with the page's own test: these members are defined as
       strict string equalities (HTML §6.2 Page visibility: "The `hidden` getter steps are to return true if
       this's visibility state is "hidden", otherwise false"), so a page writing the comparison out reaches
       concolic_cmp_hook with JS_CONCOLIC_EQ_STRICT. A loose IDL comparison would have to say so here.
       The member is a source read, so it is its own root, as concolic_new's is, and its domain rows are filed
       under the identity of that read, `s` over `src`, as concolic_new composes it.
       Whose unknown it is is stated here rather than asked of callers, because this entry's contract fixes it:
       a browser component's own declared member, which a person, a server or the environment drives. A door
       whose callers are not all one kind takes the word as a parameter; this one does not. */
    subj = concolic_ident_compose("s", sf, 1);
    CHECK(subj, "concolic: OOM naming the member a component's comparison is about");
    r = pred_new(ctx, cmp_op_ident(JS_CONCOLIC_EQ_STRICT), src, src,
                 src ? (1u << CONCOLIC_WHOSE_WORLD) : 0u,
                 concolic_ident_compose("s", sf, 1), concolic_ident_compose("k", kf, 2),
                 op, JS_CONCOLIC_EQ_STRICT, kind, tok, subj, shape);
    free(subj);
    /* The member compares its own source, so its subject is the value `src` names, typed by its facet alone. */
    pred_set_src_own(r, 1);
    pred_set_subject_types(r, CONCOLIC_TYF_ALL);
    return r;
}
/* …and the twin for a relation over two live values, for a component whose own algorithm compares two
 * operands either of which may be unknown (HTML §8.7 Timers orders one expiry against another).
 * It keeps one speller of the key: concolic_rel_hook takes the interpreter's own opcode, which QuickJS does
 * not export, and decide.c keys by the value's identity so the format lives in one place. The component names
 * the spec relation it performs and this file composes the identity, as it composes `rel%d` for the
 * interpreter; length-prefixed fields keep the two namespaces apart.
 * It pins nothing: an ordering determines no value, and an equality whose other side is unknown has no
 * concrete value to pin to. Both operands are borrowed. `a_name`, where given, stands for `a`'s identity and
 * shape (concolic_new_rel_named); `a` still gives the example and, when unknown, the root. */
static JSValue rel_new(JSContext *ctx, const char *op, const char *a_name, JSValueConst a, JSValueConst b) {
    JSValueConst opq;
    char *sa, *sb, *shape, *ia;

    DCHECK(op != NULL,
           "a component asked for a relation over two values without naming the RELATION — the operator is "
           "half the predicate, so two different comparisons of one pair would compose to one identity and "
           "the flow's record of either would decide the other");
    DCHECK(concolic_is(a) || concolic_is(b),
           "a component asked the solver to relate two values NEITHER of which is unknown — a relation over "
           "two concrete operands is decided by running it, and minting a predicate for it would put a fork "
           "in the frontier over a question the engine can already answer");
    opq = concolic_is(a) ? a : b;
    if (a_name) {
        sa = shape_cat("{", a_name, "}");
        ia = concolic_ident_compose("named", &a_name, 1);
        CHECK(ia, "concolic: OOM composing a named operand's identity");
    } else {
        sa = derived_operand_shape(ctx, a);
        ia = ident_of_operand(ctx, a);
    }
    sb = derived_operand_shape(ctx, b);
    shape = shape_cat(op, "(", sa, ", ", sb, ")");
    free(sa); free(sb);
    return pred_new(ctx, op, concolic_src_c(opq), concolic_root_c(opq), root_whose_of(opq),
                    ia, ident_of_operand(ctx, b),
                    OPCMP_NONE, CMP_ALGO_NONE, CONCOLIC_LIT_NONE, NULL, NULL, shape);
}

JSValue concolic_new_rel(JSContext *ctx, const char *op, JSValueConst a, JSValueConst b) {
    return rel_new(ctx, op, NULL, a, b);
}

JSValue concolic_new_rel_named(JSContext *ctx, const char *op, const char *a_name, JSValueConst a,
                               JSValueConst b) {
    DCHECK(a_name != NULL && a_name[0] != '\0',
           "a relation over a named operand was minted with no name — the name is the operand's whole identity "
           "in the key, so an empty one would make every such operand one question");
    return rel_new(ctx, op, a_name, a, b);
}

/* The tag that puts a conjunction in its own namespace. Length-prefixed fields keep any tag from spelling
   another's boundary, and the bitwise `&` (carith_name) is a different string anyway. Spelled once because
   the identity and the record's invariant are both about it. */
#define CONCOLIC_CONJ_TAG "&&"

/* The conjunction's example: the real `&&` on the conjuncts' examples, attached only when both carry one.
   Read through concolic_example, never off the record, so an example the running flow has proved wrong is
   withheld and the conjunction arrives with none, and decide.c marks neither arm primary rather than the
   wrong one. */
static JSValue conj_example(JSContext *ctx, JSValueConst a, JSValueConst b)
{
    JSValue exa = concolic_example(ctx, a), exb = concolic_example(ctx, b), r = JS_UNDEFINED;

    if (!JS_IsUndefined(exa) && !JS_IsUndefined(exb)) {
        DCHECK(JS_IsBool(exa) && JS_IsBool(exb),
               "a conjunct carries a concrete example that is not a BOOLEAN — a predicate's example is the "
               "answer the comparison gave on the operands' own examples, so a third kind here is a value "
               "that was minted as a predicate by something that computed something else");
        r = JS_NewBool(ctx, JS_ToBool(ctx, exa) && JS_ToBool(ctx, exb));
    }
    JS_FreeValue(ctx, exa);
    JS_FreeValue(ctx, exb);
    return r;
}

/* …and the mint over two predicates (concolic.h says why a component cannot answer this, why the identity is
 * the set of conjuncts, and why a duplicate is deduplicated here where a joint provenance's crashes). Both
 * operands are borrowed; the result is owned. */
JSValue concolic_new_conj(JSContext *ctx, JSValueConst a, JSValueConst b)
{
    Concolic *side[2], *c;
    const char **members, **sorted;
    int *order;
    int n = 0, u, i, k;
    char *ident, *shape;
    JSValue res;

    DCHECK(concolic_is(a) && concolic_is(b),
           "a conjunction was minted over an operand that is NOT unknown — a decided boolean is one the "
           "caller folds away by handing back the other operand, and composing a key over it would put a "
           "fork in the frontier over a question this engine has already answered by running it");

    side[0] = JS_GetConcolicRecord(a);
    side[1] = JS_GetConcolicRecord(b);
    /* The conjunction as written, which is what a report states a decision over it as. The identity is the
       set and the shape the order the page gave; one set may have two shapes, never one shape two sets. */
    shape = shape_cat(concolic_shape_c(a) ? concolic_shape_c(a) : "{}", "&&",
                      concolic_shape_c(b) ? concolic_shape_c(b) : "{}");
    /* The members, flattened: a conjunct that is itself a conjunction contributes its members, so
       `(p ∧ q) ∧ r` and `p ∧ (q ∧ r)` are one set and one key. */
    for (i = 0; i < 2; i++) {
        DCHECK(side[i] != NULL,
               "a conjunct passed concolic_is and carries no record — the class and its opaque are written "
               "together at the one mint every value goes through");
        DCHECK(side[i]->conj_n == 0 || (side[i]->conj_n >= 2 && side[i]->conj != NULL),
               "a value names a CONJUNCT COUNT that is not a set: a conjunction holds at least two distinct "
               "members and a list to hold them, because a one-member set IS its member and this mint hands "
               "that member back rather than composing a second key for it");
        n += side[i]->conj_n ? side[i]->conj_n : 1;
    }
    members = reclaim_malloc((size_t)n * sizeof *members);
    order   = reclaim_malloc((size_t)n * sizeof *order);
    CHECK(members && order, "concolic: OOM composing a conjunction's identity — a predicate whose key could "
                            "not be spelled would be decided by whatever constraint another value left under "
                            "the key it fell back to");
    for (i = 0, k = 0; i < 2; i++) {
        if (side[i]->conj_n) { int j; for (j = 0; j < side[i]->conj_n; j++) members[k++] = side[i]->conj[j]; }
        else members[k++] = side[i]->ident;
    }
    DCHECK(k == n, "a conjunction collected a different number of members than it measured for — the two "
                   "loops read the same two records one after the other, so a mismatch is a record mutated "
                   "between them");

    /* An unspellable member makes the whole conjunction unspellable: a value with no name is never decided
       from another value's record, so both arms of every branch over it stay. */
    for (i = 0; i < n; i++)
        if (!members[i]) {
            free(members); free(order);
            res = concolic_alloc(ctx, shape, NULL, NULL, 0u, NULL, conj_example(ctx, a, b));
            free(shape);
            concolic_type_state(res, CTY_BOOLEAN);
            return res;
        }

    ident_set_order(members, n, order);
    /* Deduplicated, where a joint provenance's duplicate crashes (concolic.h says which caller could have
       known). `order[u - 1]` is the last member kept and `order[i]` is not yet written, since `u <= i`. */
    for (i = 1, u = 1; i < n; i++)
        if (strcmp(members[order[u - 1]], members[order[i]]) != 0) order[u++] = order[i];
    DCHECK(u >= 1 && u <= n, "a conjunction's set came back with a member count outside the multiset it was "
                             "compacted from");
    n = u;

    if (n == 1) {
        /* `p ∧ p` is `p`, so the answer is that predicate, not a second key for it. Only two atoms can collapse
           this far: a conjunction operand contributes at least two distinct members. */
        DCHECK(side[0]->conj_n == 0 && side[1]->conj_n == 0,
               "a conjunction over a set that collapsed to ONE member had a conjunction as an operand — that "
               "operand's own members are distinct by construction, so this is a set that was stored without "
               "going through this mint's deduplication");
        free(members); free(order); free(shape);
        return JS_DupValue(ctx, a);
    }

    sorted = reclaim_malloc((size_t)n * sizeof *sorted);
    CHECK(sorted, "concolic: OOM ordering a conjunction's conjuncts");
    for (i = 0; i < n; i++) sorted[i] = members[order[i]];
    ident = concolic_ident_compose(CONCOLIC_CONJ_TAG, sorted, n);
    DCHECK(ident != NULL, "a conjunction's identity came back absent over members this mint had already "
                          "established are all spellable — concolic_ident_compose answers NULL only for a "
                          "NULL member, and the scan above rejected every one of those");

    /* Not a source read (concolic_alloc, never concolic_derived): a conjunction is a boolean this engine
       computed, and an @S candidate substituted into it would answer a predicate with a payload. */
    res = concolic_alloc(ctx, shape, NULL, NULL, 0u, ident, conj_example(ctx, a, b));
    concolic_type_state(res, CTY_BOOLEAN);
    free(shape);
    c = JS_GetConcolicRecord(res);
    DCHECK(c != NULL, "a conjunction was minted as something that is not a concolic value");
    c->conj = reclaim_malloc((size_t)n * sizeof *c->conj);
    CHECK(c->conj, "concolic: OOM recording the conjuncts a predicate is the conjunction of");
    for (i = 0; i < n; i++) {
        c->conj[i] = reclaim_strdup(sorted[i]);
        CHECK(c->conj[i], "concolic: OOM copying a conjunct's identity");
    }
    c->conj_n = n;
    free(members); free(order); free(sorted);
    return res;
}

int concolic_cmp(JSValueConst v, const char **psrc, ConcolicLit *pkind, const char **ptok) {
    Concolic *c = JS_GetConcolicRecord(v);
    if (!c || c->cmp_op == OPCMP_NONE) {
        if (pkind) *pkind = CONCOLIC_LIT_NONE;
        return OPCMP_NONE;
    }
    /* The kind is answered wherever the token is; asserted here, the one place that still sees the value both
       were written on. A spelling with no kind would be pinned as a string. */
    DCHECK(c->cmp_tok == NULL || c->cmp_kind != (signed char)CONCOLIC_LIT_NONE,
           "a comparison result carries a pin token with no KIND — the two are written together at pred_new "
           "and asserted together there, so a value holding only the spelling is one minted somewhere that "
           "does not go through that mint, and its pin would concretize a source to the wrong type");
    if (psrc) *psrc = CSRC(c);
    if (pkind) *pkind = (ConcolicLit)c->cmp_kind;
    if (ptok) *ptok = c->cmp_tok;
    return c->cmp_op;
}

/* Which equality the page wrote (see concolic.h). A second read rather than an out-parameter on concolic_cmp
   for pred_set_subject_ident's reason: only the pinning arm asks it. A caller reaching it on a non-equality
   aborts rather than being given a default. */
JSConcolicEqOp concolic_cmp_algo(JSValueConst v) {
    Concolic *c = JS_GetConcolicRecord(v);

    DCHECK(c != NULL && c->cmp_op != OPCMP_NONE,
           "the equality ALGORITHM was asked of a value that records no equality — an ordering and a call "
           "predicate have none, so the only answer available here would be a §7.2.13/§7.2.14 reading of a "
           "predicate neither defines, and the caller would pin off it");
    DCHECK(c != NULL && (c->cmp_algo == JS_CONCOLIC_EQ_LOOSE || c->cmp_algo == JS_CONCOLIC_EQ_STRICT ||
                         c->cmp_algo == JS_CONCOLIC_EQ_SAME_VALUE_ZERO),
           "an equality result carries an algorithm quickjs.h does not declare — pred_new writes it beside "
           "`cmp_op` and asserts the pair there, so a value holding one without the other is minted somewhere "
           "that does not go through that mint");
    /* The release arm answers the refusing algorithm rather than dereferencing NULL, since both asserts above
       compile out. LOOSE is the arm that makes no pin: a release build standing where dev aborts loses one
       narrowing and the source forks again at its next gate, which is sound. STRICT would concretize a source
       off a record that could not say it determined anything. */
    if (!c || c->cmp_op == OPCMP_NONE) return JS_CONCOLIC_EQ_LOOSE;
    return (JSConcolicEqOp)c->cmp_algo;
}

RelOp concolic_rel(JSValueConst v, const char **ptok, double *pnum, const char **psubj) {
    Concolic *c = JS_GetConcolicRecord(v);
    if (!c || c->rel_op == REL_NONE) return REL_NONE;
    DCHECK(c->rel_tok != NULL && c->rel_subj != NULL,
           "an ordering result carries a relation with no token or no subject — the three are one observation, "
           "written together at the mint, so a result holding only some of them is a bound whose own producer "
           "does not know what it is about");
    if (ptok)  *ptok  = c->rel_tok;
    if (pnum)  *pnum  = c->rel_num;
    if (psubj) *psubj = c->rel_subj;
    return c->rel_op;
}

int concolic_strpred(JSValueConst v, ConcolicCallPred *out) {
    Concolic *c = JS_GetConcolicRecord(v);

    DCHECK(out != NULL, "a call predicate was asked for with nowhere to put it — a predicate returned only as "
                        "a yes/no is a constraint the caller cannot state");
    out->method = NULL; out->args = NULL; out->nargs = 0; out->subject = NULL; out->test = JS_STRING_TEST_NONE;
    if (!c || !c->sp_meth) return 0;
    DCHECK(c->sp_subj != NULL,
           "a call result carries a method with no subject — the two are one observation, written together at "
           "the mint, so a result holding only one is a predicate whose own producer cannot say what it is "
           "about");
    DCHECK(c->sp_nargs == 0 || c->sp_args != NULL,
           "a call result carries an argument COUNT with no list — the mint writes both or neither, so a "
           "count alone is a predicate the emission would print with an argument it does not have");
    out->method = c->sp_meth;
    out->args = (const char *const *)c->sp_args;
    out->nargs = c->sp_nargs;
    out->subject = c->sp_subj;
    out->test = c->sp_test;
    return 1;
}

/* Whether `s` holds a lone surrogate, WTF-8's ED A0..BF: the one spelling whose bytes and code units split differently. */
static bool holds_surrogate(const char *s)
{
    while ((s = strchr(s, '\xED')) != NULL)
        if ((unsigned char)*++s >= 0xA0) return true;
    return false;
}

/* Whether a String that answers `test` over `known` answers `test2` over `asked`: 1, 0, or -1 where some do and some do
   not. A prefix is held by a String that begins with a longer one, and two of which neither begins the other are not held
   together; a suffix alike; and what a prefix, a suffix or a substring contains is contained. */
static int string_test_implies(int test, const char *known, int test2, const char *asked)
{
    size_t kn = strlen(known), an = strlen(asked), n = kn < an ? kn : an;

    if (test2 == JS_STRING_TEST_CONTAINS) return strstr(known, asked) ? 1 : -1;
    if (test != test2) return -1;
    if (test == JS_STRING_TEST_PREFIX) return strncmp(known, asked, n) ? 0 : an <= kn ? 1 : -1;
    DCHECK(test == JS_STRING_TEST_SUFFIX, "a string test outside JS_STRING_TEST_* was asked what it implies");
    return memcmp(known + kn - n, asked + an - n, n) ? 0 : an <= kn ? 1 : -1;
}

int concolic_strpred_outcome(JSValueConst cond)
{
    ConcolicCallPred q;
    const ConcolicPred *r;
    int n;

    if (!concolic_strpred(cond, &q) || q.test == JS_STRING_TEST_NONE || q.nargs != 1 || holds_surrogate(q.args[0]) ||
        root_names_principal(cond))
        return -1;
    r = concolic_strpred_read(q.subject, &n);
    for (int i = 0; i < n; i++) {
        int says;

        if (r[i].test == JS_STRING_TEST_NONE || r[i].nargs != 1 || holds_surrogate(r[i].args[0])) continue;
        /* A test that failed says of the one asked what its holding would have contradicted. */
        says = r[i].holds ? string_test_implies(r[i].test, r[i].args[0], q.test, q.args[0])
                          : string_test_implies(q.test, q.args[0], r[i].test, r[i].args[0]) == 1 ? 0 : -1;
        if (says >= 0) return says;
    }
    return -1;
}

const char *concolic_cmp_subject(JSValueConst v) {
    Concolic *c = JS_GetConcolicRecord(v);
    if (!c || c->cmp_op == OPCMP_NONE) return NULL;
    return c->cmp_subj;   /* NULL = an operand this engine cannot name — see pred_new */
}

const char *concolic_cmp_subject_ident(JSValueConst v) {
    Concolic *c = JS_GetConcolicRecord(v);
    return c ? c->cmp_subj_ident : NULL;
}

/* JSConcolicCmpHook for == / === / != / !==: a concolic operand yields a concolic bool whose identity is the
   operator the page wrote and both operands, carrying the pin when one side is concrete. Matches the slow-eq
   stack effect (both operands freed, result in sp[-2]). `is_neq` flips EQ to NE; `op` names the algorithm. */
/* Whether an operator hook may run its algorithm over an example. No for an Object or a Symbol, which is a
   legitimate example for a value whose domain holds structured values (a routed message's `data`, a published
   record): §7.1.1 ToPrimitive over it runs the page's own code (valueOf, toString, @@toPrimitive), which a hook
   cannot run from C, and §7.2.14 IsStrictlyEqual ( x, y ) would compare the identity of an object this engine
   minted. Such an operand gives the result no example, so decide.c observes no arm and the domain, not the
   example's type, decides what runs. */
static int example_operable(JSValueConst v) {
    return !JS_IsObject(v) && !JS_IsSymbol(v);
}

static ConcolicExState example_state_of(const Concolic *c, const Cons **ppin);
static int record_example_held(const Concolic *c);
/* See concolic.h. concolic_example answers JS_UNDEFINED for absence too, so every site that runs an operation
   over a concolic operand's example — `"a" + x`, `x * 2`, String(x), !x, the engine's builtins through
   `example_held`, the IDL conversions — asks this rather than testing the example for `undefined`. */
int concolic_example_present(JSValueConst v) {
    const Concolic *c = JS_GetConcolicRecord(v);

    return record_example_held(c);
}

/* See concolic.h. The answer is a string or absent, so no caller can read a held `undefined` as absence. */
void concolic_state_string(JSValueConst v) { concolic_type_state(v, CTY_STRING); }

int concolic_type_is_string(JSValueConst v) { return concolic_is(v) && cty_of_operand(v) == CTY_STRING; }

void concolic_type_fix_at(JSValueConst v, unsigned types, const char *file, int line)
{
    concolic_type_state_at(v, cty_of_tyf(types), file, line);
}

unsigned concolic_operand_types(JSValueConst v)
{
    DCHECK(concolic_is(v), "an unknown's type set was asked of a value that is not unknown input — a concrete "
                           "value's type is its tag, which the caller reads itself");
    return tyf_of_cty(cty_of_operand(v));
}

JSValue concolic_example_string(JSContext *ctx, JSValueConst v) {
    JSValue ex, s;

    DCHECK(concolic_is(v), "an example's ToString was asked of a value that is not a concolic — a determined "
                           "operand is converted by the caller's own ToString, which may run page code");
    if (!concolic_example_present(v)) return JS_UNDEFINED;
    ex = concolic_example(ctx, v);
    if (!example_operable(ex)) { JS_FreeValue(ctx, ex); return JS_UNDEFINED; }
    s = JS_ToString(ctx, ex);
    JS_FreeValue(ctx, ex);
    CHECK(!JS_IsException(s), "OOM converting a concolic's primitive example with §7.1.19 ToString");
    return s;
}

/* Whether `op` over these two examples runs none of the page's code: two primitives, or §7.2.13 IsLooselyEqual
   against null or undefined, whose steps answer an Object or a Symbol there without a ToPrimitive. */
static int equality_operable(JSValueConst exa, JSValueConst exb, JSConcolicEqOp op) {
    if (example_operable(exa) && example_operable(exb)) return 1;
    return op == JS_CONCOLIC_EQ_LOOSE &&
           (JS_IsNull(exa) || JS_IsUndefined(exa) || JS_IsNull(exb) || JS_IsUndefined(exb));
}

/* The comparison's own example: the engine's real equality run over values the run already holds
 * (`JS_IsStrictEqual` is §7.2.14, `JS_IsEqual` is §7.2.13), never a re-implementation of either. The caller
 * states which algorithm through `op`, which matters because `"1" == 1` is true and `"1" === 1` is false.
 *
 * An operand with no example yields a result with no example: attacker input and server state read as a bare
 * identifier are example-free, and collapsing that to `false` would invent which arm a real session takes.
 * decide.c reads the absence as REAL_ARM_UNOBSERVED and leaves both arms unmarked.
 *
 * A concrete operand always has a value, including `undefined`, hence `hava`/`havb`: JS_UNDEFINED means "no
 * example" only on the concolic side, while `cfg.admin === undefined` compares against a real undefined. */
static JSValue cmp_example(JSContext *ctx, JSValueConst a, JSValueConst b, int ca, int cb,
                           int is_neq, JSConcolicEqOp op) {
    JSValue exa = ca ? concolic_example(ctx, a) : JS_DupValue(ctx, a);
    JSValue exb = cb ? concolic_example(ctx, b) : JS_DupValue(ctx, b);
    int hava = ca ? concolic_example_present(a) : 1;
    int havb = cb ? concolic_example_present(b) : 1;
    JSValue out = JS_UNDEFINED;

    if (hava && havb && equality_operable(exa, exb, op)) {
        int eq;
        DCHECK(!concolic_is(exa) && !concolic_is(exb),
               "an example that is itself a concolic value reached the real comparison — `JS_IsEqual` would "
               "re-enter this very hook, and a value whose example is another unknown is a producer having "
               "attached a symbol where a concrete stands");
        if (op == JS_CONCOLIC_EQ_STRICT) {
            eq = JS_IsStrictEqual(ctx, exa, exb) ? 1 : 0;
        } else if (op == JS_CONCOLIC_EQ_SAME_VALUE_ZERO) {
            eq = JS_IsSameValueZero(ctx, exa, exb) ? 1 : 0;
        } else {
            DCHECK(op == JS_CONCOLIC_EQ_LOOSE,
                   "an equality reached the concolic derivation naming an algorithm quickjs.h does not "
                   "declare — 7.2.13 and 7.2.14 disagree, so an unnamed caller has no answer here");
            eq = JS_IsEqual(ctx, exa, exb);
            /* §7.2.13's only failure is an abrupt ToPrimitive, which the operand test above makes unreachable;
               a -1 means the two disagree about the operands, and the pending throw would surface in the
               page's next statement as a TypeError it never wrote. */
            CHECK(eq >= 0, "concolic ==: 7.2.13 IsLooselyEqual refused two operands it needs no ToPrimitive for");
        }
        out = JS_NewBool(ctx, eq ^ (is_neq ? 1 : 0));
    } else if (hava && havb && op != JS_CONCOLIC_EQ_LOOSE &&
               (JS_IsObject(exa) != JS_IsObject(exb) || JS_IsSymbol(exa) != JS_IsSymbol(exb))) {
        /* §7.2.14 IsStrictlyEqual ( x, y ) and §7.2.10 SameValueZero ( x, y ) step 1: "If SameType(x, y) is
           false, return false." An Object or a Symbol against a value of another type is answered by type alone,
           with no identity compared and no code run. */
        out = JS_NewBool(ctx, is_neq ? 1 : 0);
    }
    JS_FreeValue(ctx, exa);
    JS_FreeValue(ctx, exb);
    return out;
}

static int strings_differ_by_class(JSContext *ctx, JSValueConst a, JSValueConst b);
static int strings_differ_by_affix(JSContext *ctx, JSValueConst a, JSValueConst b);
static int strings_differ_by_length(JSValueConst a, JSValueConst b);
static int strings_differ_by_lead(JSContext *ctx, JSValueConst a, JSValueConst b);
/* Whether every value of the type set `ty` (CTY_* bits) is a String, a Boolean, null or undefined; no for one nobody
   stated. */
static bool types_equal_themselves(unsigned ty)
{
    return ty && !(ty & ~(unsigned)(CTY_STRING | CTY_BOOLEAN | CTY_NULL | CTY_UNDEFINED));
}
void concolic_cmp_hook(JSContext *ctx, JSValue *sp, int is_neq, JSConcolicEqOp op) {
    JSValue a = sp[-2], b = sp[-1];
    int ca = concolic_is(a), cb = concolic_is(b);
    JSValueConst opq, other;
    const char *src, *root;
    char *tok = NULL, *iu, *io, *subj, *shape;
    ConcolicLit kind = CONCOLIC_LIT_NONE;
    JSValue res;

    CHECK(ca || cb, "the equality hook was asked of two operands neither of which is unknown; the engine asks it "
                    "only where an operand carries JS_TAG_CONCOLIC");
    /* Two Numbers whose forms differ by a constant are equal in every world or in none: §7.2.13 step 1 hands two
       Numbers to §7.2.14, which compares them by Number::equal, so both algorithms answer `a - b === 0`. */
    {
        AffOperand oa, ob;
        ConcolicAffine *d = NULL;
        double konst = 0.0;

        if (ca && cb && aff_operand(ctx, a, &oa) && aff_operand(ctx, b, &ob) &&
            aff_lin(&oa, 1.0, &ob, -1.0, &d, &konst) == 0) {
            JSValue ex = cmp_example(ctx, a, b, ca, cb, is_neq, op);
            int holds = (konst == 0.0) ^ (is_neq != 0);

            DCHECKF(JS_IsUndefined(ex) || JS_ToBool(ctx, ex) == holds,
                    "two values whose affine forms differ by the constant %.17g gave the opposite answer to "
                    "`%s` on their examples — one operand's form is not the function its example was computed "
                    "by", konst, is_neq ? "!=" : "==");
            JS_FreeValue(ctx, ex);
            JS_FreeValue(ctx, a); JS_FreeValue(ctx, b);
            sp[-2] = JS_NewBool(ctx, holds);
            return;
        }
        aff_free(d);
    }
    /* Two Strings in every world: §7.2.13 IsLooselyEqual step 1, §7.2.14 IsStrictlyEqual step 3 and §7.2.10
       SameValueZero step 3 each reach §7.2.11 SameValueNonNumber step 4, true only where both hold the same code
       units in the same positions. Units, a concatenation's page-written ends, lengths, or a URL component's lead
       that cannot coincide in any world decide it. */
    if (strings_differ_by_class(ctx, a, b) || strings_differ_by_affix(ctx, a, b) || strings_differ_by_length(a, b) ||
        strings_differ_by_lead(ctx, a, b)) {
        JSValue ex = cmp_example(ctx, a, b, ca, cb, 0, op);

        DCHECK(JS_IsUndefined(ex) || !JS_ToBool(ctx, ex), "two Strings whose code-unit classes or concatenated "
                                                          "ends cannot coincide were equal on their examples — a "
                                                          "facet does not hold its own value's example");
        JS_FreeValue(ctx, ex);
        JS_FreeValue(ctx, a); JS_FreeValue(ctx, b);
        sp[-2] = JS_NewBool(ctx, is_neq != 0);
        return;
    }
    opq = ca ? a : b; other = ca ? b : a;
    /* A Boolean in every world compared with a Boolean: §7.2.14 step 2 and §7.2.13 step 1 both reach
       SameValueNonNumber, true exactly when the two are the same Boolean, so `b === true` is ToBoolean(b) and
       `b === false` is its complement. Minted as that predicate, the two comparisons branch on one constraint
       entry and no flow takes both false arms. SameValueZero agrees for Booleans. */
    if (!concolic_is(other) && JS_IsBool(other) && cty_of_operand(opq) == CTY_BOOLEAN) {
        int negate = (!JS_ToBool(ctx, other)) ^ (is_neq != 0);
        JSValue res2 = concolic_tobool_hook(ctx, opq, negate);

        DCHECK(!JS_IsUninitialized(res2), "a Boolean-typed unknown was refused by ToBoolean's own mint");
        JS_FreeValue(ctx, a); JS_FreeValue(ctx, b);
        sp[-2] = res2;
        return;
    }
    src = concolic_src_c(opq);
    root = concolic_root_c(opq);   /* the same operand, or concolic_alloc's assert sees two facts about two values */
    /* The pin token is the other operand spelled, through literal_tok's classification, which also returns the
       kind: §7.1.19 ToString ( arg ) maps `undefined`, `null`, `0` and `false` onto text that is also a legal
       String operand, so the token must not travel without it. An Object or Symbol has no token, and that is
       correct: §7.2.14 step 1 makes no substituted string === an object, and §7.2.13 step 12 would run the page's
       own ToPrimitive. The predicate still forks over both identities; only the pin is absent. */
    if (!concolic_is(other)) tok = literal_tok(ctx, other, &kind);
    /* Equality is symmetric, so `x === 'a'` and `'a' === x` compose one identity: the unknown operand is
       written first, and where both are unknown the two identities are ordered between themselves. */
    iu = ident_of_operand(ctx, opq);
    io = ident_of_operand(ctx, other);
    /* The two spellings of one operand agree in the direction they must: a token with no identity would pin a
       source to a value no predicate key mentions. It is an implication, not a biconditional: an identity
       with no token is legitimate where the operand is named without a spelled value (an intrinsic, a
       registered symbol, a creation name), as in `n !== Object.prototype`, which names its predicate and pins
       nothing (§7.2.14 step 1). */
    DCHECK(concolic_is(other) ? tok == NULL : (tok == NULL || io != NULL),
           "an equality's other operand was spelled as a pin token with NO predicate identity beside it — the "
           "two come from one classification, so a token the identity speller cannot name is a pin filed under "
           "a key no branch over that source will ever look up");
    /* One identity is one value, so a primitive but a Number equals itself in every world: §7.2.11
       SameValueNonNumber. A Number may be NaN, one identity may stand for two Objects or two Symbols, and the messages of
       one modelled sender share an origin where an attacker may post them from two windows. */
    if (ca && cb && iu && io && !strcmp(iu, io) && !root_names_principal(a) &&
        types_equal_themselves(cty_of_operand(a)) && types_equal_themselves(cty_of_operand(b))) {
        JSValue ex = cmp_example(ctx, a, b, ca, cb, 0, op);

        DCHECKF(JS_IsUndefined(ex) || JS_ToBool(ctx, ex), "two reads of `%s`, which is one value, hold examples that "
                "differ: the source changed between them and its identity does not say so", iu);
        JS_FreeValue(ctx, ex);
        free(iu); free(io);
        JS_FreeValue(ctx, a); JS_FreeValue(ctx, b);
        sp[-2] = JS_NewBool(ctx, is_neq == 0);
        return;
    }
    if (ca && cb && iu && io && strcmp(iu, io) > 0) { char *t = iu; iu = io; io = t; }
    /* The operand's identity, which its domain rows are filed under. Minted only with a token: they are one
       observation. */
    subj = tok ? domain_subject(opq) : NULL;
    /* The algorithm in the identity is the one the page wrote: `x == '1'` and `x === '1'` are different
       predicates that §7.2.13 and §7.2.14 answer differently, and one key would let a flow that decided either
       decide the other. The algorithm also travels with the arm, because `cmp_op` only says which arm makes the
       equality hold; whether that arm determined the operand is §7.2.13 IsLooselyEqual ( x, y ) versus §7.2.14
       IsStrictlyEqual ( x, y ) (a held `x == undefined` leaves undefined or null). See concolic.h's
       concolic_pin. The equality is minted here and an inequality is its negation, below. */
    {
        char *sa = derived_operand_shape(ctx, a), *sb = derived_operand_shape(ctx, b);
        /* An operator is written between its operands; SameValueZero is an abstract operation, so a call. */
        shape = op == JS_CONCOLIC_EQ_SAME_VALUE_ZERO ? shape_cat("SameValueZero(", sa, ", ", sb, ")")
                                                     : shape_cat(sa, cmp_op_ident(op), sb);
        free(sa); free(sb);
    }
    res = pred_new(ctx, cmp_op_ident(op), src, root, root_whose_of(opq), iu, io,
                   tok ? OPCMP_EQ : OPCMP_NONE,
                   tok ? (int)op : CMP_ALGO_NONE, kind, tok, subj, shape);
    if (tok) search_carry(res, opq, other);
    /* Which value the predicate is about, by its own identity: read off `opq` (not `iu`, which is swapped when
       both operands are unknown), which is the domain subject. An operand this engine cannot spell gets
       neither; the predicate still forks and pins. */
    if (subj) pred_set_subject_ident(res, subj);
    /* …and whether the operand is the value its `src` names, or a derivation that carries its operand's: the
       pin is filed under `src` only in the first case (concolic_pin). */
    if (tok) pred_set_src_own(res, ((const Concolic *)JS_GetConcolicRecord(opq))->src_own == 1);
    /* …and, for a typeof result, the operand whose type facet the arm narrows. */
    if (tok) {
        const Concolic *oc = JS_GetConcolicRecord(opq);
        Concolic *rc = JS_GetConcolicRecord(res);

        if (rc) rc->cmp_typeof = oc->is_typeof;
        pred_set_subject_types(res, oc->is_typeof ? oc->typeof_types : tyf_of_cty(oc->ty));
        if (oc->typeof_of && rc) {
            rc->cmp_typeof_of = reclaim_strdup(oc->typeof_of);
            CHECK(rc->cmp_typeof_of, "concolic: OOM naming a typeof equality's operand");
        }
    }
    /* …and the result's own example, run rather than derived, attached after the mint (as page_visibility.c
       does) because pred_new's parameters are the predicate and the example is what this run computed it to
       be. */
    concolic_set_example(ctx, res, cmp_example(ctx, a, b, ca, cb, 0, op));
    free(subj);
    free(tok);
    JS_FreeValue(ctx, a); JS_FreeValue(ctx, b);
    /* ECMAScript §13.11.1 Runtime Semantics: Evaluation answers `!=` and `!==` by running the equality and
       returning its complement, so an inequality is the negation of the equality's value: the same predicate
       with the polarity on the arm (concolic_tobool_hook), and one constraint entry for `a !== b` and
       `a === b`. */
    if (is_neq) {
        JSValue neg = concolic_tobool_hook(ctx, res, 1);

        DCHECK(concolic_is(neg), "an equality's own predicate was refused by the negation mint");
        JS_FreeValue(ctx, res);
        res = neg;
    }
    sp[-2] = res;
}
static JSValue concolic_call_hook(JSContext *ctx, JSValueConst func_obj, JSValueConst this_val,
                                  int argc, JSValueConst *argv, JSValue example);

/* The page's `s.<name>(...argv)` over the unknown string `s`, minted as concolic_exotic_get and
   concolic_call_hook mint it, with `ex` (consumed) as its example. */
static JSValue concolic_string_method(JSContext *ctx, JSValueConst s, const char *name, int argc,
                                      JSValueConst *argv, JSValue ex)
{
    JSAtom atom = JS_NewAtom(ctx, name);
    JSValue member, r;

    CHECK(atom != JS_ATOM_NULL, "concolic: OOM interning a String method's name");
    member = concolic_exotic_get(ctx, s, atom, s);
    JS_FreeAtom(ctx, atom);
    DCHECK(concolic_is(member), "the member read under a minted String method answered a concrete value, so the "
                                "string it was read off is not the unknown its own example state says it is");
    r = concolic_call_hook(ctx, member, s, argc, argv, ex);
    JS_FreeValue(ctx, member);
    return r;
}

/* `s`'s example as C bytes when it holds a String one (*pdet: the flow determined it), else NULL. */
static const char *string_example_c(JSContext *ctx, JSValueConst s, size_t *plen, int *pdet)
{
    const char *r = NULL;

    *pdet = 0;
    if (concolic_example_present(s)) {
        JSValue e = concolic_example(ctx, s);

        if (JS_IsString(e)) {
            r = JS_ToCStringLen(ctx, plen, e);
            CHECK(r != NULL, "concolic: OOM reading a String example");
            *pdet = concolic_example_state(s) == CONCOLIC_EX_DETERMINED;
        }
        JS_FreeValue(ctx, e);
    }
    return r;
}

JSValue concolic_starts_with(JSContext *ctx, JSValueConst s, JSValueConst prefix)
{
    JSValue ex = JS_UNDEFINED;
    size_t el = 0, pl = 0;
    int det;
    const char *es, *ps;

    DCHECK(concolic_is(s) && JS_IsString(prefix), "a startsWith was minted over an operand that is not unknown, or "
                                                  "with a prefix that is not a String");
    es = string_example_c(ctx, s, &el, &det);
    if (es) {
        ps = JS_ToCStringLen(ctx, &pl, prefix);
        CHECK(ps != NULL, "concolic: OOM reading a startsWith's prefix");
        ex = JS_NewBool(ctx, pl <= el && !memcmp(es, ps, pl));
        JS_FreeCString(ctx, es); JS_FreeCString(ctx, ps);
        if (det) return ex;                                  /* the flow proved the bytes: the answer is theirs */
    }
    return concolic_string_method(ctx, s, "startsWith", 1, &prefix, ex);
}

JSValue concolic_split(JSContext *ctx, JSValueConst s, char sep)
{
    char sepstr[2] = { sep, 0 };
    JSValue sv = JS_NewString(ctx, sepstr), ex = JS_UNDEFINED, r;
    size_t el = 0, i, from = 0;
    uint32_t n = 0;
    int det;
    const char *es;

    DCHECK(concolic_is(s), "a split was minted over an operand that is not unknown");
    DCHECK((unsigned char)sep < 0x80, "a minted split's separator is not one UTF-8 byte");
    es = string_example_c(ctx, s, &el, &det);
    if (es) {
        ex = JS_NewArray(ctx);
        CHECK(!JS_IsException(ex), "concolic: OOM building a split's example");
        for (i = 0; i <= el; i++)
            if (i == el || es[i] == sep) {
                CHECK(JS_DefinePropertyValueUint32(ctx, ex, n++, JS_NewStringLen(ctx, es + from, i - from),
                                                   JS_PROP_C_W_E) >= 0, "concolic: OOM building a split's example");
                from = i + 1;
            }
        JS_FreeCString(ctx, es);
        if (det) { JS_FreeValue(ctx, sv); return ex; }      /* the flow proved the bytes: the answer is theirs */
    }
    r = concolic_string_method(ctx, s, "split", 1, (JSValueConst *)&sv, ex);
    JS_FreeValue(ctx, sv);
    return r;
}

JSValue concolic_slice(JSContext *ctx, JSValueConst s, uint32_t from, uint32_t to, JSValue example)
{
    const bool whole = to == UINT32_MAX;
    JSValue args[2] = { JS_NewUint32(ctx, from), JS_NewUint32(ctx, to) };

    DCHECK(concolic_is(s) && from <= to, "a slice was minted over an operand that is not unknown, or ends before it starts");
    DCHECK(JS_IsString(example) == (concolic_example_present(s) != 0), "a slice's example and its operand's do not stand "
                                                                       "together");
    if (JS_IsString(example) && concolic_example_state(s) == CONCOLIC_EX_DETERMINED) return example;
    return concolic_string_method(ctx, s, "slice", whole ? 1 : 2, (JSValueConst *)args, example);
}

JSValue concolic_strict_equal(JSContext *ctx, JSValueConst a, JSValueConst b) {
    JSValue sp[2];

    if (!concolic_is(a) && !concolic_is(b))
        return JS_NewBool(ctx, JS_IsStrictEqual(ctx, a, b));
    sp[0] = JS_DupValue(ctx, a);
    sp[1] = JS_DupValue(ctx, b);
    concolic_cmp_hook(ctx, sp + 2, 0, JS_CONCOLIC_EQ_STRICT);
    return sp[0];
}

JSValue concolic_less_than(JSContext *ctx, JSValueConst a, JSValueConst b) {
    JSValue sp[2];
    int holds;

    DCHECK((concolic_is(a) || !JS_IsObject(a)) && (concolic_is(b) || !JS_IsObject(b)),
           "an ordering was asked over an Object, whose ToPrimitive would run page code this caller cannot fork");
    if (!concolic_is(a) && !concolic_is(b)) {
        holds = JS_IsRelated(ctx, a, b, rel_op_opcode(REL_LT));
        CHECK(holds >= 0, "§7.2.12 IsLessThan refused two operands that carry no object");
        return JS_NewBool(ctx, holds);
    }
    sp[0] = JS_DupValue(ctx, a);
    sp[1] = JS_DupValue(ctx, b);
    concolic_rel_hook(ctx, sp + 2, rel_op_opcode(REL_LT));
    return sp[0];
}

/* Calling an unknown yields an unknown. `document.cookie.indexOf("role=admin")` reads a field off a concolic
   (another concolic) and calls it; a non-callable concolic would throw "not a function" and make every
   statement after the first method call on an unknown string unreachable. The result is concolic because
   nothing here knows what indexOf returns over a cookie jar this engine never saw, so the comparison after it
   forks. The arguments already ran: they are the page's own expressions. `example` is what quickjs.c's
   js_concolic_call_def got by running the callee's example on the operands' examples, or JS_UNDEFINED for
   none; it is consumed. */
static uint32_t example_units(JSContext *ctx, JSValueConst ex);

/* An argument's number where this flow holds one: a Number, or an unknown whose believed example is one, and
   undefined as `absent`. Answers 0 for anything else, which ToIntegerOrInfinity would coerce through the
   page's code or which no example states. */
static int piece_arg(JSContext *ctx, JSValueConst v, double *d, int *absent)
{
    JSValue ex;
    int ok;

    *absent = JS_IsUndefined(v);
    if (*absent) return 1;
    if (JS_IsNumber(v)) return JS_ToFloat64(ctx, d, v) == 0;
    if (!concolic_is(v) || !concolic_example_present(v)) return 0;
    ex = concolic_example(ctx, v);
    ok = JS_IsNumber(ex) && JS_ToFloat64(ctx, d, ex) == 0;
    JS_FreeValue(ctx, ex);
    return ok;
}

/* The range of `this`'s example (`len` units) that §22.1.3.22 String.prototype.slice ( start, end ) steps 4-8
   (`kind` JS_PIECE_RANGE_SLICE) or §22.1.3.25 String.prototype.substring ( start, end ) steps 4-10
   (JS_PIECE_RANGE_SUBSTRING) read, from arguments a flow holds numbers for; 0 where one is not. */
static int piece_call_range(JSContext *ctx, int kind, uint32_t len, int argc, JSValueConst *argv,
                            uint32_t *from, uint32_t *to)
{
    double a = 0, b = len, L = len;
    int na, nb;

    if (!piece_arg(ctx, argc > 0 ? argv[0] : JS_UNDEFINED, &a, &na) ||
        !piece_arg(ctx, argc > 1 ? argv[1] : JS_UNDEFINED, &b, &nb))
        return 0;
    DCHECK(kind == JS_PIECE_RANGE_SLICE || kind == JS_PIECE_RANGE_SUBSTRING,
           "a piece range was asked of a callee whose definition states none");
    a = na || isnan(a) ? 0 : trunc(a);
    b = nb ? L : isnan(b) ? 0 : trunc(b);
    if (kind == JS_PIECE_RANGE_SLICE) {
        a = a < 0 ? fmax(L + a, 0) : fmin(a, L);
        b = b < 0 ? fmax(L + b, 0) : fmin(b, L);
    } else {
        double lo, hi;

        a = fmin(fmax(a, 0), L);
        b = fmin(fmax(b, 0), L);
        lo = fmin(a, b); hi = fmax(a, b);
        a = lo; b = hi;
    }
    *from = (uint32_t)a;
    *to = (uint32_t)b;
    return 1;
}

/* The index a search starts from, by its position argument (`argv[1]` of `argc`) into `*start`: §22.1.3.9
   String.prototype.indexOf clamps ToIntegerOrInfinity(position) below at 0, an undefined position reading 0;
   §22.1.3.11 String.prototype.lastIndexOf reads a NaN ToNumber(position), an undefined one among them, as the
   whole String (INFINITY) and clamps the rest below at 0. The clamp above, at the String's length, moves no
   occurrence. 0 where the position is not spelled.
   Named residual. Not covered: a position that is an unknown or not a Number, as in a loop scanning with
   `s.indexOf(t, i + 1)` from an earlier search's result. Next diff builds: the position's own facts as a member
   relating the two searches' occurrences. Absence shows as: such a search filing no substring facet, so a
   delivery composed for it holds only the other searches' tokens. */
static int search_start_of(JSContext *ctx, int argc, JSValueConst *argv, int last, double *start)
{
    double p;

    if (argc < 2 || JS_IsUndefined(argv[1])) {
        *start = last ? INFINITY : 0;
        return 1;
    }
    if (concolic_is(argv[1]) || !JS_IsNumber(argv[1])) return 0;
    CHECK(JS_ToFloat64(ctx, &p, argv[1]) == 0, "concolic: a Number's ToNumber threw");
    if (isnan(p)) *start = last ? INFINITY : 0;
    else *start = fmax(trunc(p), 0);
    return 1;
}

static JSValue concolic_call_hook(JSContext *ctx, JSValueConst func_obj, JSValueConst this_val,
                                  int argc, JSValueConst *argv, JSValue example)
{
    Concolic *c = JS_GetConcolicRecord(func_obj);
    char *shape, *ident, **owned;
    const char **f;
    JSValue r;
    unsigned callable = 0;
    int i;

    DCHECK(c != NULL, "the concolic call handler ran on something that is not a concolic value");
    if (concolic_is(this_val)) principal_tokens_note(ctx, this_val, argc, argv);
    /* §13.3.6.2 EvaluateCall steps 4-5 over a member read off a parent whose remaining types hold no callable
       under the name: the call throws in every world this flow admits. Named residual. Not covered: a parent
       whose facet admits types on both sides, where the throwing types' arm is not forked (the narrowing below
       takes the completing one). Next diff builds: a throw arm forked beside the completion, as the machine's
       CCALL_OUTCOME forks an example run's throw. Absence shows as: a `catch` behind `x.m()` never reached
       while x's facet still admits a type lacking `m`. */
    if (c->member && c->facet_src) {
        callable = tyf_callable_member(ctx, c->member);
        if (!(concolic_types(c->facet_src) & callable)) {
            JS_FreeValue(ctx, example);
            return JS_ThrowTypeError(ctx, "%s is not a function", c->member);
        }
    }
    /* What the callee computes, where it is a builtin in every world this call admits: §7.3.3 GetV reads the
       member off %String.prototype% only where the receiver is a String in every world, and the callee's
       example is then the callee itself. Its definition states what it computes (piece_range, string_test,
       string_split), never the name the page read it under. */
    int crossing = 0, piece = JS_PIECE_RANGE_NONE, test = JS_STRING_TEST_NONE, builtin_split = 0;
    uint32_t cross_from = 0, cross_to = 0, split_sep = 0;
    int split_rec = 0;

    if (concolic_is(this_val) && cty_of_operand(this_val) == CTY_STRING) {
        JSValue fex = concolic_example(ctx, func_obj);

        piece = JS_FunctionPieceRange(fex);
        test = JS_FunctionStringTest(fex);
        builtin_split = JS_FunctionIsStringSplit(fex);
        JS_FreeValue(ctx, fex);
    }
    /* A slice or substring of a string an unknown was concatenated into, over a range inside one piece, is that
       piece's own derivation: the bytes are its owner's whatever the other pieces hold. */
    if (piece && concolic_example_present(this_val)) {
        JSValue tex = concolic_example(ctx, this_val);
        uint32_t from, to;
        int ranged = JS_IsString(tex) && piece_call_range(ctx, piece, example_units(ctx, tex), argc, argv, &from, &to);

        JS_FreeValue(ctx, tex);
        if (ranged) {
            crossing = 1;
            cross_from = from;
            cross_to = to;
            JSValue pr = concolic_piece_slice(ctx, this_val, from, to, JS_DupValue(ctx, example));

            if (!JS_IsUninitialized(pr)) {
                if (c->member && c->facet_src) type_facet_narrow(c->facet_src, callable);
                JS_FreeValue(ctx, example);
                return pr;
            }
        }
    }
    /* A split by a separator String, with no limit, of a string with pieces: its elements are ranges of it. */
    if (builtin_split && argc >= 1 && JS_IsString(argv[0]) && (argc < 2 || JS_IsUndefined(argv[1]))) {
        const Concolic *tc = JS_GetConcolicRecord(this_val);

        if (tc && tc->piece_known) {
            split_sep = example_units(ctx, argv[0]);
            split_rec = 1;
        }
    }
    /* The arguments are part of the call's identity and therefore of its shape. `x.startsWith("/api")` and
       `x.startsWith("javascript:")` are two gates over one source, and a shape is also the field path an @S
       candidate is injected at and the atom keyname_record buys: `h.slice(1)` and `h.slice(2)` must not share
       `{location.hash}.slice()`, or two distinct unknown keys land in one slot on the page's object. It is also
       the true display: the page wrote the argument. An argument this engine cannot spell (a plain object)
       makes the whole identity absent and renders "?", the one pair this rule cannot separate (see the named
       residual at keyname_record). */
    owned = reclaim_malloc((size_t)(argc + 1) * sizeof *owned);
    f = reclaim_malloc((size_t)(argc + 2) * sizeof *f);
    CHECK(owned && f, "concolic: OOM identifying a call over an unknown value");
    f[0] = c->ident;
    /* A nameless callee's reason, carried to the result; a nameless argument's, noted below, replaces it. */
    if (!c->ident) nameless_carry(c);
    {
        char *args = NULL;
        for (i = 0; i < argc; i++) {
            char *a, *next;

            derived_operand_name(ctx, argv[i], &owned[i], &a);
            f[i + 1] = owned[i];
            next = args ? shape_cat(args, ", ", a) : shape_cat(a);
            free(a);
            free(args);
            args = next;
        }
        shape = shape_cat(c->shape ? c->shape : "{}", "(", args ? args : "", ")");
        free(args);
    }
    ident = concolic_ident_compose("()", f, argc + 1);
    for (i = 0; i < argc; i++) free(owned[i]);
    free(owned); free(f);
    /* The result of calling an unknown is a new injection identity (nothing here knows what the call returned,
       so a candidate substitutes at the call), and not new bytes: whatever carried the callee's bytes in
       carried these. */
    r = concolic_derived(ctx, shape, shape, c->root, c->root_whose, ident, example);
    {
        int unknown = 0;

        for (i = 0; i < argc; i++) unknown |= concolic_is(argv[i]);
        if (!unknown) read_name_carry(r, &this_val, 1);
    }
    if (crossing && concolic_is(r)) pieces_clip(ctx, r, this_val, cross_from, cross_to);
    /* An occurrence index of a String argument in an unknown receiver: the result carries the search, by the
       callee's definition (a page's own `indexOf` declares none). Named residual: not covered — a non-String
       argument 0, whose §7.1.17 ToString this does not spell; next diff — spell it through literal_tok's
       classification; absence shows as `s.indexOf(5) >= 0` filing no substring facet. */
    if (concolic_is(r) && concolic_is(this_val) && argc >= 1 && JS_IsString(argv[0])) {
        JSValue fex = concolic_example(ctx, func_obj);
        int sr = JS_FunctionSearchResult(fex);
        double start = 0;
        char *recv = sr && search_start_of(ctx, argc, argv, sr == JS_SEARCH_RESULT_LAST, &start)
                         ? domain_subject(this_val) : NULL;

        JS_FreeValue(ctx, fex);
        if (recv) {
            Concolic *rc = JS_GetConcolicRecord(r);
            const char *t = JS_ToCString(ctx, argv[0]);

            CHECK(t != NULL, "concolic: OOM reading a search's argument");
            rc->search_recv = recv;
            rc->search_tok = reclaim_strdup(t);
            rc->search_of = src_copy(this_val);
            JS_FreeCString(ctx, t);
            CHECK(rc->search_tok, "concolic: OOM recording a search's argument");
            rc->search_last = sr == JS_SEARCH_RESULT_LAST;
            rc->search_start = start;
        }
    }
    if (concolic_is(this_val)) cut_call(ctx, r, this_val, piece != JS_PIECE_RANGE_NONE, builtin_split, argc, argv);
    if (builtin_split && concolic_is(this_val)) list_note(r);
    if (split_rec && concolic_is(r) && concolic_example_present(r)) split_record(ctx, r, this_val, split_sep);
    /* The result's type set where the callee's algorithm fixes it for these arguments (JSTrampStepDef's
       result_types and result_types_primitive_arg0: §22.1.3.22 String.prototype.slice returns a String). The
       callee's example is the callee in every world only where the receiver is one primitive type, since §7.3.3
       GetV reads the member off that type's prototype (primitive_chain_member states it where the receiver has no
       example); a receiver admitting Objects may hold its own member, so its call's result stays untyped. */
    if (concolic_is(r) && concolic_is(this_val)) {
        unsigned recv = cty_of_operand(this_val);

        if (recv == CTY_STRING || recv == CTY_NUMBER || recv == CTY_BOOLEAN || recv == CTY_SYMBOL ||
            recv == CTY_BIGINT) {
            JSValue fex = concolic_example(ctx, func_obj);
            unsigned rt = JS_FunctionResultTypes(fex, argc, argv);
            /* §22.1.3.23's every return past step 3 is CreateArrayFromList, an Array exotic object. */
            int arr = (rt & JS_LANG_TYPE_OBJECT) && JS_FunctionIsStringSplit(fex);

            JS_FreeValue(ctx, fex);
            if (rt) concolic_type_state(r, cty_of_tyf(rt));
            if (arr) {
                Concolic *rc = JS_GetConcolicRecord(r);

                DCHECK(!rc->ex_has || JS_IsArray(rc->example), "a split's result holds a non-Array example");
                rc->is_array = 1;
            }
        }
    }
    /* The call completed, so the member read under it found a callable (§13.3.6.2 EvaluateCall steps 4-5),
       which narrows the parent the member was read off. */
    if (c->member && c->facet_src) type_facet_narrow(c->facet_src, callable);
    /* …and the predicate the page just wrote, if this result can name one. `if (path.startsWith("/api"))`
       gates `path` as `path === "/api"` does, but determines no value, so it pins nothing and carries no bound.
       (A `!`-spelled gate reaches no branch here; concolic.h's residual beside concolic_strpred names why.)
       Each absence below is a positive statement: no `member` means the page called the unknown itself
       (`x("/api")`); a receiver that is not an unknown, or has no identity, has no domain to file under; and an
       unspellable argument makes the whole predicate absent, since a claim missing an operand is a different
       claim. Nothing here interprets the method: what travels is the name, the arguments and the arm the run
       took, a predicate that was evaluated rather than a rule for computing a value.
       A candidate re-fire is tested first (`concolic_is(r)`): concolic_derived hands back the attacker's
       payload, a real String with no record to stamp, and a verify run builds no @H domain (endpoint.c
       suppresses its requests for the same reason). */
    if (concolic_is(r) && c->member && concolic_is(this_val)) {
        char *subj = domain_subject(this_val);
        if (subj) {
            char **spelled = NULL;
            int ok = 1;
            /* Named residual: a regex gate files nothing. Dropping a predicate with an unspellable argument
               is right; what is narrow is the classification. operand_kind answers CONCOLIC_LIT_NONE for every
               Object, but a RegExp has a second name source, the pattern and flags the page wrote.
               Not covered: a call over an unknown receiver whose argument is a RegExp; the branch forks and the
               hole is named, but the observation is discarded, and endpoint.c's missing `predicates` reads as
               "no call predicate survived" (a pinned receiver runs the real builtin, so only unpinned ones lose).
               Next diff: an engine/qjs entry point answering a RegExp's [[OriginalSource]] and [[OriginalFlags]]
               off its internal slots, for operand_kind and literal_tok to spell; quickjs.h exports only
               JS_IsRegExp, and the slots are JSRegExp's private fields. regexp_site_hash reads the same slots
               but folds them into a 64-bit site, and a domain spelling is read by a person against the page's
               bytes. It must not go through a property Get: §22.2.6.17 RegExp.prototype.toString ( ) and
               §22.2.6.4 get RegExp.prototype.flags are Gets a subclass can override, running page code with no
               flow base. How its absence shows: an @H param with a named receiver hole renders `validValues`
               and no `predicates` key while the fork count moves at that branch. */
            if (argc) {
                spelled = reclaim_calloc((size_t)argc, sizeof *spelled);
                CHECK(spelled, "concolic: OOM spelling the arguments a gate passed over an unknown");
                for (i = 0; i < argc; i++) {
                    spelled[i] = literal_tok(ctx, argv[i], NULL);
                    if (!spelled[i]) { ok = 0; break; }
                }
            }
            if (ok) pred_set_strpred(r, c->member, spelled, argc, subj, test);   /* consumes `spelled` */
            else ident_list_free(spelled, argc);
            free(subj);
        }
    }
    free(shape);
    return r;
}

/* The class's [[Call]] entry, which only a C caller invoking an unknown off the trampoline reaches: the
   interpreter's dispatch runs the call as quickjs.c's js_concolic_call_def, whose run of the callee's example
   is a request this entry has no flow to park. The release arm answers the unknown without that example. */
static JSValue concolic_call_c_entry(JSContext *ctx, JSValueConst func_obj, JSValueConst this_val,
                                     int argc, JSValueConst *argv, int flags)
{
    DCHECK(!(flags & JS_CALL_FLAG_CONSTRUCTOR),
           "a concolic value was called as a constructor — this class never sets the constructor bit, so "
           "`this_val` here is the receiver, and a new.target in that slot would be filed as one");
    DFAIL("an unknown was called from C rather than through the interpreter's dispatch — its [[Call]] is "
          "js_concolic_call_def, reached through tramp_step_def_of; route this caller onto step_call_run");
    return concolic_call_hook(ctx, func_obj, this_val, argc, argv, JS_UNDEFINED);
}

/* Ordering over an unknown is unknown. < <= > >= coerce with ToPrimitive, which a concolic cannot satisfy, so
   without this `document.cookie.indexOf("role=admin") >= 0` would throw and explore neither arm. The result is
   a concolic bool that forks like an equality gate; it pins nothing, because an ordering narrows a domain.
   Its identity is the operator and both operands in the order written: `x < 700`, `x > 700` and `700 < x` are
   different predicates, and `parseInt(gCS(a).width) < 700` must not decide `parseInt(gCS(b).width) < 300`.
   It also states its bound, so a parameter gated by `> 5` is reported as bounded. It invents no value: what
   is recorded is the relation, the literal the page wrote and the arm taken; the emission stays a
   domain-annotated shape. */
void concolic_rel_hook(JSContext *ctx, JSValue *sp, int op) {
    JSValue a = sp[-2], b = sp[-1];
    int ca = concolic_is(a), cb = concolic_is(b);
    char opid[24];
    RelOp rel;
    int w;

    CHECK(ca || cb, "the relational hook was asked of two operands neither of which is unknown; the engine asks "
                    "it only where an operand carries JS_TAG_CONCOLIC");
    /* The operator arrives as the engine's own opcode (see the hook's contract in quickjs.h). The identity keeps
       the raw opcode, since the key only has to tell the four apart; the name comes from solver/rel_op.h,
       which reads the engine's opcode table. Asked on every ordering, not only beside the branch that uses it,
       because rel_op_of_opcode is what catches the host's copy of the opcode table drifting from quickjs.c's,
       and an assert under the numeric-operand test would fire only on bundles comparing against a literal. */
    rel = rel_op_of_opcode(op);
    w = snprintf(opid, sizeof opid, "rel%d", op);
    DCHECK(w > 0 && (size_t)w < sizeof opid, "a relational operator's id did not fit its own buffer");
    (void)w;
    /* Two Numbers whose forms differ by a constant are ordered the same way in every world: §7.2.12 IsLessThan
       compares two Numbers by Number::lessThan, so the relation is the constant's against zero. */
    {
        AffOperand oa, ob;
        ConcolicAffine *d = NULL;
        double konst = 0.0;

        if (ca && cb && aff_operand(ctx, a, &oa) && aff_operand(ctx, b, &ob) &&
            aff_lin(&oa, 1.0, &ob, -1.0, &d, &konst) == 0) {
            int holds = rel == REL_LT ? konst < 0.0 : rel == REL_LE ? konst <= 0.0
                      : rel == REL_GT ? konst > 0.0 : konst >= 0.0;
#if APICLIENT_DEV
            APICLIENT_UNPRICED_BLOCK {
            JSValue exa = concolic_example(ctx, a), exb = concolic_example(ctx, b);
            double da = 0.0, db = 0.0;

            if (!JS_IsUndefined(exa) && !JS_IsUndefined(exb) && example_operable(exa) && example_operable(exb) &&
                JS_ToFloat64(ctx, &da, exa) == 0 && JS_ToFloat64(ctx, &db, exb) == 0)
                DCHECKF(da - db == konst,
                        "two values whose affine forms differ by the constant %.17g have examples %.17g and "
                        "%.17g — one operand's form is not the function its example was computed by", konst,
                        da, db);
            JS_FreeValue(ctx, exa); JS_FreeValue(ctx, exb);
            }
#endif
            JS_FreeValue(ctx, a); JS_FreeValue(ctx, b);
            sp[-2] = JS_NewBool(ctx, holds);
            return;
        }
        aff_free(d);
    }
    {
        JSValueConst opq = ca ? a : b, other = ca ? b : a;
        char *sa = derived_operand_shape(ctx, a), *sb = derived_operand_shape(ctx, b);
        char *shape = shape_cat(sa, rel_op_spelling(rel), sb);
        JSValue res;

        free(sa); free(sb);
        res = pred_new(ctx, opid, concolic_src_c(opq), concolic_root_c(opq), root_whose_of(opq),
                       ident_of_operand(ctx, a), ident_of_operand(ctx, b),
                       OPCMP_NONE, CMP_ALGO_NONE, CONCOLIC_LIT_NONE, NULL, NULL, shape);
        search_carry(res, opq, other);
        /* A bound exists only where the relation's meaning is determined, which §7.2.12 IsLessThan ( x, y,
           leftFirst ) decides: it compares as Strings only when both primitives are Strings, so a Number on
           the concrete side fixes the numeric path, while a String leaves the page performing a lexicographic
           or numeric comparison depending on the unknown. Stating a bound there would name which comparison
           the page ran, so it is absent. Non-finite likewise: `x < Infinity` narrows nothing, `x < NaN` is
           false for every x, and neither is a JSON number a report could carry. The predicate still forks;
           only the bound is absent. */
        /* The example: the real §13.10.1 operator on the operands' own examples, as cmp_example runs §7.2.13 or
           §7.2.14 for an equality, so `screen.width > 768` over a modelled width answers the arm this session
           takes. An operand with no bytes, or one that is an object or a Symbol, leaves the relation without one. */
        {
            JSValue exa = ca ? concolic_example(ctx, a) : JS_DupValue(ctx, a);
            JSValue exb = cb ? concolic_example(ctx, b) : JS_DupValue(ctx, b);

            if ((!ca || concolic_example_present(a)) && (!cb || concolic_example_present(b)) &&
                example_operable(exa) && example_operable(exb)) {
                int holds = JS_IsRelated(ctx, exa, exb, op);

                /* §7.2.12's only failure over two non-object, non-Symbol primitives is none: ToNumeric of a
                   String, a Boolean, undefined or null cannot throw, and a BigInt against a String compares or
                   answers false. */
                CHECK(holds >= 0, "concolic relation: §7.2.12 IsLessThan refused two primitives that carry no "
                                  "object and no Symbol");
                concolic_set_example(ctx, res, JS_NewBool(ctx, holds));
            }
            JS_FreeValue(ctx, exa);
            JS_FreeValue(ctx, exb);
        }
        if (!concolic_is(other) && concolic_ident_c(opq))
            pred_set_order_subject(res, concolic_ident_c(opq));
        if (!concolic_is(other) && JS_IsNumber(other)) {
            double num = 0;
            int gotn = JS_ToFloat64(ctx, &num, other);
            DCHECK(gotn == 0, "a Number operand did not convert to a double — §7.1.4 ToNumber over a value "
                              "JS_IsNumber has already answered for cannot fail, so this is the tag test and "
                              "the conversion disagreeing about what the operand is");
            if (gotn == 0 && isfinite(num)) {
                char *subj = domain_subject(opq);
                char *txt = subj ? literal_tok(ctx, other, NULL) : NULL;
                /* Normalised subject-left exactly once: `700 < x` is `x > 700`, so no consumer has to re-derive
                   which operand the page wrote first. */
                if (txt) {
                    const RelOp on = ca ? rel : rel_op_mirror(rel);
                    const ConcolicAffine *f = aff_of(opq);
                    int neg = f && f->n == 1 ? pred_set_ordinal(res, f, on, num) : 0;

                    /* The bound is stated in the terms of the predicate a branch asks, which the ordinal may be the
                       complement of (decide.c's `neg`). */
                    pred_set_bound(res, neg == 1 ? rel_op_negate(on) : on, txt, num, subj);
                }
                if (txt && ((const Concolic *)JS_GetConcolicRecord(opq))->src_own == 1 &&
                    concolic_src_c(opq)) {
                    Concolic *rc = JS_GetConcolicRecord(res);

                    rc->facet_src = reclaim_strdup(concolic_src_c(opq));
                    CHECK(rc->facet_src, "concolic: OOM naming an ordering's subject");
                }
                free(txt);
                free(subj);
            }
        }
        JS_FreeValue(ctx, a); JS_FreeValue(ctx, b);
        sp[-2] = res;
    }
}

static char *cstr_dup(JSContext *ctx, JSValueConst v);   /* defined with the + hook below */

/* §7.1.4 ToNumber ( arg ) and §7.1.19 ToString ( arg ) over unknown input, answered where the operator
 * computes, never at the conversion boundary, which owes C a real primitive. The result keeps the source, so
 * `-location.hash` still forks a later branch and solves at a later sink: opacity survives coercion. The
 * example propagates by running the real op on the operands' examples; when an operand has none, the result
 * has none. */
static const char *carith_name(int op, int *unary)
{
    *unary = (op <= JS_CARITH_DEC);
    switch (op) {
    case JS_CARITH_NEG:  return "-";
    case JS_CARITH_PLUS: return "+";
    case JS_CARITH_NOT:  return "~";
    case JS_CARITH_INC:  return "++";
    case JS_CARITH_DEC:  return "--";
    case JS_CARITH_SUB:  return "-";
    case JS_CARITH_MUL:  return "*";
    case JS_CARITH_DIV:  return "/";
    case JS_CARITH_MOD:  return "%";
    case JS_CARITH_POW:  return "**";
    case JS_CARITH_AND:  return "&";
    case JS_CARITH_OR:   return "|";
    case JS_CARITH_XOR:  return "^";
    case JS_CARITH_SHL:  return "<<";
    case JS_CARITH_SAR:  return ">>";
    case JS_CARITH_SHR:  return ">>>";
    default: DFAIL("concolic arithmetic with an unknown operator id"); return "?";
    }
}

/* The affine form of `a op b` (aff_lin's three answers; -1 also for an operator that has none). §6.1.6.1's
   unary plus, increment and decrement keep the operand's form; a difference combines two; a product keeps one
   only when the other operand is a positive integer, since a product by 0 is ±0 by the sign of the unknown and
   one by a negative number turns +0 into -0. */
static int aff_arith(JSContext *ctx, int op, int nops, JSValueConst a, JSValueConst b, ConcolicAffine **out,
                     double *konst)
{
    AffOperand oa, ob, one = { NULL, 1.0 };

    *out = NULL;
    *konst = 0.0;
    if (!aff_operand(ctx, a, &oa) || (nops == 2 && !aff_operand(ctx, b, &ob))) return -1;
    switch (op) {
    case JS_CARITH_PLUS: return aff_lin(&oa, 1.0, &one, 0.0, out, konst);
    case JS_CARITH_INC:  return aff_lin(&oa, 1.0, &one, 1.0, out, konst);
    case JS_CARITH_DEC:  return aff_lin(&oa, 1.0, &one, -1.0, out, konst);
    case JS_CARITH_SUB:  return aff_lin(&oa, 1.0, &ob, -1.0, out, konst);
    case JS_CARITH_MUL:
        if (!oa.form && ob.form && oa.c > 0.0) return aff_lin(&ob, oa.c, &one, 0.0, out, konst);
        if (oa.form && !ob.form && ob.c > 0.0) return aff_lin(&oa, ob.c, &one, 0.0, out, konst);
        return -1;
    default: return -1;
    }
}

/* The types an arithmetic result takes. Each operator applies ToNumeric to its operands and then a Number or a
   BigInt operation, throwing a TypeError where the two numeric types differ (§13.15.3 step 4 for the binary
   ones), so a binary result is a Number where either operand cannot be a BigInt. Unary plus is ToNumber, which
   throws for a BigInt (§13.5.4.1), and §6.1.6.2.11 BigInt::unsignedRightShift always throws, so those two
   answer a Number. An operand that is unknown-typed, or an Object whose ToPrimitive is the page's, may be
   either. */
static unsigned carith_result_types(int op, int nops, JSValueConst a, JSValueConst b)
{
    unsigned ta = cty_of_operand(a), tb = nops == 2 ? cty_of_operand(b) : 0;
    int a_bigint = !ta || (ta & (CTY_BIGINT | CTY_OBJECT));
    int b_bigint = nops == 1 || !tb || (tb & (CTY_BIGINT | CTY_OBJECT));

    if (op == JS_CARITH_PLUS || op == JS_CARITH_SHR) return CTY_NUMBER;
    return (a_bigint && b_bigint) ? CTY_NUMERIC : CTY_NUMBER;
}

/* Whether `a` is a run of the step `op` that `op a` lengthens by one. */
static int step_run(JSValueConst a, int op)
{
    const Concolic *c = JS_GetConcolicRecord(a);

    return c && c->step_n > 0 && c->step_op == op;
}

/* Records on `r`, which is `op a` for an increment or a decrement, the run it is of. */
static void step_attach(JSValueConst r, JSValueConst a, int op)
{
    Concolic *c = JS_GetConcolicRecord(r);
    const Concolic *ac = JS_GetConcolicRecord(a);
    const int run = step_run(a, op);
    const char *of = run ? ac->step_ident : ac ? concolic_ident_c(a) : NULL;
    const char *sh = run ? ac->step_shape : ac ? concolic_shape_c(a) : NULL;

    if (!c || !of) return;
    c->step_op = op;
    c->step_n = run ? ac->step_n + 1 : 1;
    c->step_ident = reclaim_strdup(of);
    c->step_shape = reclaim_strdup(sh ? sh : "{}");
    CHECK(c->step_ident && c->step_shape, "concolic: OOM recording a run of steps");
}

const char *concolic_read_c(JSValueConst v)
{
    const Concolic *c = JS_GetConcolicRecord(v);

    return c && c->read_at ? READ_SRC(c) : NULL;
}

const char *concolic_read_name_c(JSValueConst v)
{
    const Concolic *c = JS_GetConcolicRecord(v);
    const char *name;

    if (!c || !c->read_at) return NULL;
    DCHECKF(READ_SRC(c) && c->read_at < strlen(READ_SRC(c)), "a member read's name is said to begin at %u of its spelling, "
            "past its end", c->read_at);
    name = READ_SRC(c) + c->read_at;
    return name[strspn(name, "0123456789")] ? name : NULL;
}

void concolic_arith_hook(JSContext *ctx, JSValue *sp, int op, int nops) {
    JSValue a = sp[-nops], b = nops == 2 ? sp[-1] : JS_UNDEFINED;
    int ca = concolic_is(a), cb = nops == 2 && concolic_is(b);
    const char *name;
    int unary = 0;
    char *shape, *ident, *root;
    const char *src;
    JSValueConst ops[2];
    JSValue example = JS_UNDEFINED, res;

    CHECK(ca || cb, "the arithmetic hook was asked of operands none of which is unknown; the engine asks it only "
                    "where an operand carries JS_TAG_CONCOLIC");
    DCHECK(nops == 1 || nops == 2,
           "a concolic arithmetic hook was handed an arity no ECMAScript operator has — the operand window is "
           "sp[-nops..sp[-1]] and the result is written to sp[-nops], so a third arity has no stack shape");
    name = carith_name(op, &unary);
    DCHECK(unary == (nops == 1),
           "the operator's declared arity disagrees with the operand count the interpreter pushed — the two "
           "are one fact (JS_CARITH_*'s unary ids come first) and the identity composition reads the arity "
           "from carith_name while the stack effect reads it from nops");
    src = ca ? concolic_src_c(a) : concolic_src_c(b);
    /* The set of the operands' roots (derived_root_join). `src` stays the first unknown operand's, a different
       fact: a candidate is injected at one source read. */
    ops[0] = a;
    ops[1] = b;   /* JS_UNDEFINED for a unary operator, which carries no root and is skipped by the walk */
    root = derived_root_join(ops, nops);

    /* The operator and its operands are the identity, and so is the arity: `carith_name` spells negation and
       subtraction both `-`, and a one-member composition never writes a two-member one's bytes. */
    if (unary && step_run(a, op)) {
        const Concolic *ra = JS_GetConcolicRecord(a);
        char *count = shapef("%lld", (long long)ra->step_n + 1);
        const char *f[2] = { ra->step_ident, count };

        shape = shape_cat(ra->step_shape, op == JS_CARITH_INC ? "+" : "-", count);
        ident = concolic_ident_compose(name, f, 2);
        free(count);
    } else if (unary) {
        const char *f[1];
        char *ia = ident_of_operand(ctx, a);
        shape = shape_cat(name, concolic_shape_c(a) ? concolic_shape_c(a) : "{}");
        f[0] = ia;
        ident = concolic_ident_compose(name, f, 1);
        free(ia);
    } else {
        const char *f[2];
        char *ia = ident_of_operand(ctx, a), *ib = ident_of_operand(ctx, b);
        /* derived_operand_shape, the one speller, rather than a hand-rolled JS_ToCString: that would run the
           page's own valueOf from C for `x * obj` (§7.1.19 ToString ( arg ) sends an Object to ToPrimitive),
           and it would render `x * 2` and `x * "2"` alike. An operand this engine refuses to spell renders `?`. */
        char *sa = derived_operand_shape(ctx, a);
        char *sb = derived_operand_shape(ctx, b);
        shape = shape_cat(sa, name, sb);
        free(sa); free(sb);
        f[0] = ia; f[1] = ib;
        ident = concolic_ident_compose(name, f, 2);
        free(ia); free(ib);
    }

    /* Run the real op on the examples when there are any: the concrete half of the triple. */
    {
        JSValue exa = ca ? concolic_example(ctx, a) : JS_DupValue(ctx, a);
        JSValue exb = nops == 2 ? (cb ? concolic_example(ctx, b) : JS_DupValue(ctx, b)) : JS_UNDEFINED;

        /* Every conversion below is §7.1.4 ToNumber ( arg ), whose object case runs ToPrimitive and so the page's
           valueOf from this C frame. A concrete Object operand is the operator's to convert on its ToPrimitive
           trampoline before this hook; a concolic one's structured example gives the result none
           (example_operable). */
        DCHECK((ca || !JS_IsObject(exa)) && (cb || nops == 1 || !JS_IsObject(exb)),
               "a CONCRETE Object operand reached the arithmetic hook unconverted — §7.1.4 ToNumber over it runs "
               "the page's valueOf, which belongs on the operator's ToPrimitive trampoline before the hook");

        /* The interpreter's own operator on the examples (JS_ApplyArith), so a BigInt pair computes by §6.1.6.2
           The BigInt Type's operation and a Number pair by §6.1.6.1's. A throw is the example's world's TypeError
           (a BigInt beside a Number, unary plus over a BigInt): that world reaches no result, so the result has
           no example and the throw is not the page's. */
        if ((!ca || concolic_example_present(a)) && (nops == 1 || !cb || concolic_example_present(b)) &&
            example_operable(exa) && (nops == 1 || example_operable(exb))) {
            JSValue r = JS_ApplyArith(ctx, op, exa, exb);

            if (JS_IsException(r)) JS_FreeValue(ctx, JS_GetException(ctx));
            else example = r;
        }
        JS_FreeValue(ctx, exa); JS_FreeValue(ctx, exb);
    }

    /* The affine facet: a sum, a difference or a product by a positive integer of values with forms has one,
       and one whose terms cancel is the constant they cancel to in every world. */
    {
        ConcolicAffine *af = NULL;
        double konst = 0.0;
        int got = aff_arith(ctx, op, nops, a, b, &af, &konst);

        if (got == 0) {
            JSValue k = aff_constant(ctx, konst, example, name);

            JS_FreeValue(ctx, example);
            free(shape); free(root); free(ident);
            JS_FreeValue(ctx, sp[-nops]);
            if (nops == 2) JS_FreeValue(ctx, sp[-1]);
            sp[-nops] = k;
            return;
        }
        if (got == 1) {
            char *s = aff_shape(af);

            free(ident); ident = aff_ident(af);
            if (s) { free(shape); shape = s; }
        }
        res = concolic_derived_shaped(ctx, shape, src ? src : shape, root ? root : shape,
                                      root_whose_or_unstated(derived_root_whose(ops, nops)), ident, example,
                                      unary ? JS_UNDEFINED : a);
        read_name_carry(res, ops, nops);
        if (af) aff_attach(res, af);
        else if (op == JS_CARITH_INC || op == JS_CARITH_DEC) step_attach(res, a, op);
        if (op == JS_CARITH_SUB) pos_shift(res, a, b, 1);
    }
    concolic_type_state(res, carith_result_types(op, nops, a, b));
    free(shape);
    free(root);
    JS_FreeValue(ctx, sp[-nops]);
    if (nops == 2) JS_FreeValue(ctx, sp[-1]);
    sp[-nops] = res;
}

/* Records on `r` that it is the string form of the unknown `u`, so as a property key it is `u`'s key (str_of).
   §7.1.21 ToPropertyKey ( arg ) is ToString(ToPrimitive(arg, string)). §22.1.1.1 String ( value ) and
   §22.1.3.5 String.prototype.concat (a template literal) convert with that same hint, so for them this is exact
   for every value but a Symbol, which concolic_key_name_hook already names with a String like every unknown
   key. `u + ""` passes no hint (§7.1.1's "default"), and is the same string wherever ToPrimitive
   hands `u` back unchanged, which JS_ToPrimitiveFree does for an unknown under every hint; its named residual
   is the world where it does not. A chain records the innermost value, so `String(u + "")` names `u`. An
   unknown with no identity, or an `r` a pin made concrete, records nothing. */
static void str_of_record(JSValueConst r, JSValueConst u)
{
    Concolic *rc = JS_GetConcolicRecord(r);
    Concolic *uc = JS_GetConcolicRecord(u);
    const char *of, *sh;

    if (!rc || !uc) return;
    of = uc->str_of ? uc->str_of : uc->ident;
    sh = uc->str_of ? uc->str_of_shape : uc->shape;
    if (!of) return;
    DCHECK(rc->str_of == NULL && rc->str_of_shape == NULL,
           "a value was recorded as the string form of a second unknown — str_of is written once, at the mint");
    DCHECK(!uc->str_of || uc->str_of_shape, "a string form recorded an identity without the shape naming its slot");
    rc->str_of = reclaim_strdup(of);
    rc->str_of_shape = reclaim_strdup(sh ? sh : "{}");
    CHECK(rc->str_of && rc->str_of_shape, "concolic: OOM recording which value a string form is the string of");
}

/* §7.1.19 ToString ( arg ) over unknown input: unknown, source kept, example computed by stringifying the
   example when there is one. It is the answer for §22.1.1.1 String ( value ) only, whose result is the
   coercion; a builtin that merely consumes the string derives its own result named by its own operation
   (concolic_builtin_hook, reached from the engine's shared ToString sub-sequence, JS_STEP_UNKNOWN). */
JSValue concolic_tostr_hook(JSContext *ctx, JSValueConst v) {
    const char *src, *root, *sh, *f[1];
    char *shape, *ident;
    JSValue ex, example = JS_UNDEFINED, r;

    if (!concolic_is(v)) return JS_UNINITIALIZED;
    /* §7.1.19 ToString ( arg ) step 1: "If arg is a String, return arg." A String in every world is its own
       string form, so it keeps its one record and every domain filed on it. */
    if (cty_of_operand(v) == CTY_STRING) return JS_DupValue(ctx, v);
    src = concolic_src_c(v);
    root = concolic_root_c(v);
    sh = concolic_shape_c(v);
    shape = shape_cat("String(", sh ? sh : "{}", ")");
    f[0] = concolic_ident_c(v);
    ident = concolic_ident_compose("String", f, 1);
    ex = concolic_example(ctx, v);
    /* §7.1.19 over an Object or a Symbol example runs ToPrimitive or throws, so the result has none. */
    if (concolic_example_present(v) && example_operable(ex)) {
        const char *p = JS_ToCString(ctx, ex);
        if (p) { example = JS_NewString(ctx, p); JS_FreeCString(ctx, p); }
    }
    JS_FreeValue(ctx, ex);
    r = concolic_derived(ctx, shape, src ? src : shape, root ? root : shape,
                         root_whose_or_unstated(root_whose_of(v)), ident, example);
    free(shape);
    concolic_type_state(r, CTY_STRING);   /* §22.1.1.1 String ( value ) answers a String */
    str_of_record(r, v);
    read_name_carry(r, &v, 1);
    return r;
}

/* §7.1.2 ToBoolean ( arg ) over unknown input, and §13.5.7 Logical NOT Operator ( ! ) with it (quickjs.h's
 * hook contract says why the operator answers at all).
 *
 * The result is a new value with an old predicate. A new value, because a program holds and concatenates it,
 * so `"" + !p` and `"" + p` need different identities (`ident`). An old predicate, because `if (!p)` is
 * `if (p)` with the arms swapped (`br_key`/`br_neg`), so a flow that decided `p` decides `!p` instead of
 * forking again. `!!x` composes back: the inner call gives `br_key = ident(x), br_neg = 1`, the outer
 * `br_neg = 0`, so `if (!!x)`, `if (Boolean(x))` and `if (x)` are one constraint entry.
 *
 * The example is the real operation on the operand's; §7.1.2 has no ToPrimitive step, so it re-enters
 * nothing. No example in, none out, which decide_real_arm reads as "nothing observed says which arm is real".
 * Minted through concolic_alloc, not concolic_derived, for pred_new's reason: this is a computed boolean. */
JSValue concolic_tobool_hook(JSContext *ctx, JSValueConst v, int negate) {
    const char *src, *root, *sh, *bkey, *f[2];
    char *shape, *ident;
    Concolic *rc;
    JSValue ex, example = JS_UNDEFINED, r;

    DCHECK(concolic_is(v), "concolic_tobool_hook was asked of a value that is not unknown; the engine asks it only on "
                           "JS_TAG_CONCOLIC");
    /* A String the length facet proves non-empty is true in every world, so no predicate is minted. */
    if (concolic_string_nonempty(v)) return JS_NewBool(ctx, !negate);
    DCHECK(negate == 0 || negate == 1,
           "§7.1.2 ToBoolean was asked for with a polarity that is neither the value nor its complement — the "
           "parameter is one bit and a third value would compose an identity no operator produces");
    src  = concolic_src_c(v);
    root = concolic_root_c(v);
    sh   = concolic_shape_c(v);
    shape = negate ? shape_cat("!", sh ? sh : "{}") : shape_cat("Boolean(", sh ? sh : "{}", ")");
    /* The polarity is in the identity, because `!p` and `Boolean(p)` are opposite values, and not in the
       branch key, which is the same predicate for both. */
    f[0] = negate ? "!" : "ToBoolean"; f[1] = concolic_ident_c(v);
    ident = concolic_ident_compose("tb", f, 2);
    ex = concolic_example(ctx, v);
    if (concolic_example_present(v)) {
        int b = JS_ToBool(ctx, ex);
        DCHECK(b == 0 || b == 1,
               "§7.1.2 ToBoolean over a concolic's example answered neither true nor false — it answers -1 "
               "only for an exception value, so a producer has attached a pending throw to a value as its "
               "example");
        example = JS_NewBool(ctx, b ^ negate);
    }
    JS_FreeValue(ctx, ex);
    r = concolic_alloc(ctx, shape, src, root, root_whose_of(v), ident, example);
    free(shape);
    concolic_type_state(r, CTY_BOOLEAN);   /* §7.1.2 and §13.5.7 answer a Boolean */
    rc = JS_GetConcolicRecord(r);
    DCHECK(rc != NULL, "a ToBoolean result was minted as something that is not a concolic value");
    /* The branch key and its polarity, written together: the operand's own branch key, so a chain of negations
       keys the innermost predicate. An operand this engine cannot spell leaves both absent, and every branch
       over the result keeps both arms. */
    bkey = concolic_branch_ident_c(v);
    if (bkey) {
        rc->br_key = reclaim_strdup(bkey);
        CHECK(rc->br_key, "concolic: OOM recording the predicate a negation is the complement of");
        rc->br_neg = (signed char)(concolic_branch_neg(v) ^ negate);
    }
    /* …and the observation the operand carries, verbatim (pred_carry_through_not says why the negation lives in
       the arm). */
    pred_carry_through_not(r, v);
    return r;
}


/* See concolic.h: the value twin of concolic_new_rel, over an ordered operand list. concolic_builtin_hook is its
   n == 1 case. The shape records which operation produced the value, so an @H shape reads as the expression
   the page wrote. It derives from the operands and attaches whatever example the caller hands it, JS_UNDEFINED
   included; it never computes one. */
JSValue concolic_new_derived(JSContext *ctx, const char *op, const JSValueConst *operands, int n,
                             JSValue example)
{
    const char *src, **fields;
    char **parts, *shape, *args = NULL, *ident, *root;
    JSValue r;
    int i, first = -1;

    DCHECK(op != NULL,
           "a component derived an unknown result without naming the OPERATION it was performing — the "
           "operation is what tells two derivations over one operand list apart, and a value that dropped it "
           "would be decided by whichever of them this flow reached first");
    DCHECK(n >= 1, "a derivation was minted over NO operands — a value derived from nothing is a source read, "
                   "which is concolic_new's question and carries a provenance this entry has no operand to "
                   "take one from");
    DCHECK(operands != NULL, "a derivation was minted with an operand count and no operands");
    /* An object example is accepted: this function runs no coercion, it only stores the example. A record's
       example is legitimately an object (concolic_new attaches one for server-injected state, and §25.5.2
       JSON.parse ( text [ , reviver ] ) over an unknown text attaches the parsed record), which example_slot,
       concolic_exotic_own_names and concolic_exotic_delete then model. The coercions (concolic_arith_hook, the
       `+` hook, the String hook, cmp_example) give such an operand's result no example (example_operable). */
    for (i = 0; i < n; i++)
        if (concolic_is(operands[i])) { first = i; break; }
    /* No operand is unknown, so the caller already has the answer (as concolic_builtin_hook says for a known
       operand): a derivation over concrete operands would put a fork in the frontier over an answerable
       question. */
    if (first < 0) { JS_FreeValue(ctx, example); return JS_UNINITIALIZED; }
    /* `src` is the first unknown operand's (see concolic.h), concolic_arith_hook's rule. */
    src = concolic_src_c(operands[first]);
    /* `root` is the set of all operands' roots (derived_root_join), a different fact: a candidate is injected
       at one source read. */
    root = derived_root_join(operands, n);

    parts = reclaim_malloc((size_t)n * sizeof *parts);
    fields = reclaim_malloc(((size_t)n + 1) * sizeof *fields);
    CHECK(parts != NULL && fields != NULL, "concolic: OOM composing a derivation over several operands");
    /* fields[i] is owned; NULL is an unspellable operand. */
    for (i = 0; i < n; i++) derived_operand_name(ctx, operands[i], (char **)&fields[i], &parts[i]);
    /* The operation is the last field and the operands come first, so concolic_builtin_hook's n == 1 call
       composes `(ident, op)` and the two entries share one namespace. */
    fields[n] = op;
    ident = concolic_ident_compose("b", fields, n + 1);
    /* The shape: one operand renders as a method on it; two or more render as the operation applied to them,
       since no one operand is the subject. */
    if (n == 1) {
        shape = shape_cat(parts[0], ".", op, "()");
    } else {
        /* One pass over the operands' shapes: a machine's operand list is as long as the page's call made it. */
        size_t len = 0, at = 0;

        for (i = 0; i < n; i++) len += strlen(parts[i]) + 2;
        args = reclaim_malloc(len + 1);
        CHECK(args != NULL, "concolic: OOM joining a derivation's operand shapes");
        for (i = 0; i < n; i++) {
            size_t pl = strlen(parts[i]);

            if (i) { memcpy(args + at, ", ", 2); at += 2; }
            memcpy(args + at, parts[i], pl);
            at += pl;
        }
        args[at] = '\0';
        shape = shape_cat(op, "(", args, ")");
    }
    /* `example` is what the caller got by running the real operation on the operands' own examples. */
    r = concolic_derived(ctx, shape, src ? src : shape, root ? root : shape,
                         root_whose_or_unstated(derived_root_whose(operands, n)), ident, example);
    read_name_carry(r, operands, n);
    free(root);
    for (i = 0; i < n; i++) { free(parts[i]); free((char *)fields[i]); }
    free(parts);
    free((void *)fields);
    free(args);
    free(shape);
    return r;
}

JSValue concolic_new_derived_kept(JSContext *ctx, const char *op, const JSValueConst *operands, int n,
                                  JSValue example)
{
    JSValue r = concolic_new_derived(ctx, op, operands, n, example);
    Concolic *rc = JS_GetConcolicRecord(r);

    /* A candidate run answers the delivered bytes at the mint, which keep nothing. */
    if (!rc) return r;
    DCHECK(rc->kept_op == NULL, "a fresh derivation already keeps operands");
    rc->kept_op = reclaim_strdup(op);
    rc->kept = reclaim_malloc((size_t)n * sizeof *rc->kept);
    CHECK(rc->kept_op && rc->kept, "concolic: OOM keeping a derivation's operands");
    for (int i = 0; i < n; i++) rc->kept[i] = JS_DupValue(ctx, operands[i]);
    rc->kept_n = n;
    return r;
}

int concolic_kept_operands(JSValueConst v, const char *op, const JSValue **out)
{
    const Concolic *c = JS_GetConcolicRecord(v);

    DCHECK(op != NULL && out != NULL, "a derivation's kept operands were asked with no operation or no out");
    if (!c || !c->kept_op || strcmp(c->kept_op, op)) return 0;
    *out = c->kept;
    return c->kept_n;
}

/* JSConcolicHooks' json_template_set and json_template. */
static void concolic_json_template_set(JSValueConst v, JSValue text)
{
    Concolic *c = JS_GetConcolicRecord(v);

    DCHECK(c && c->kept_op && !strcmp(c->kept_op, "JSON.stringify") && JS_IsString(text) && !JS_IsString(c->json_text),
           "a text's structure was stated of a value JSON.stringify did not just write");
    c->json_text = text;
}

static int concolic_json_template(JSValueConst v, JSValueConst *text, const JSValue **ops)
{
    const Concolic *c = JS_GetConcolicRecord(v);

    if (!c || !JS_IsString(c->json_text)) return 0;
    *text = c->json_text;
    return concolic_kept_operands(v, "JSON.stringify", ops);
}

int concolic_concat_sides(JSValueConst v, JSValueConst side[2], const char **lit)
{
    const Concolic *c = JS_GetConcolicRecord(v);

    if (!c || !c->cat_val) return 0;
    for (int i = 0; i < 2; i++) side[i] = c->cat_val >> i & 1 ? c->cat_op[i] : JS_UNDEFINED;
    *lit = c->cat_lit;
    return 1;
}

/* JSConcolicHooks' `derived`, and every derivation by a named operation: a serializer's result keeps what it was written
   from, which a request body's structure is read off (solver/body_text.h). */
static JSValue concolic_derived_hook(JSContext *ctx, const char *op, const JSValueConst *operands, int n,
                                     JSValue example)
{
    static const char *const SERIALIZER[] = { "JSON.stringify", "URLSearchParams.toString", "encodeURIComponent" };

    for (size_t i = 0; i < sizeof SERIALIZER / sizeof *SERIALIZER; i++)
        if (!strcmp(op, SERIALIZER[i])) return concolic_new_derived_kept(ctx, op, operands, n, example);
    return concolic_new_derived(ctx, op, operands, n, example);
}

/* Whether `v` is one whole read of a declared address component, with it in `*p`: a component's own read, its getter's,
   or URL §4.5's step 6 or 7 over it (concolic_new_component_serialized). Only a path's own read has no `prefix`. */
static int component_part(JSValueConst v, ConcolicPart *p)
{
    const Concolic *c = JS_GetConcolicRecord(v);
    const JSValue *ops;
    int row, serialized = concolic_kept_operands(v, COMPONENT_SERIALIZED_OP, &ops) == 1;

    if (serialized) {
        v = ops[0];
        c = JS_GetConcolicRecord(v);
    }
    if (!c || !c->src_self || !c->root || strcmp(c->root, CSRC(c))) return 0;
    row = src_row(c->root, strlen(c->root));
    if (row < 0 || g_srcs[row].deliver != SRC_DELIVER_ADDRESS || (g_srcs[row].parent && !g_srcs[row].getter)) return 0;
    *p = (ConcolicPart){ v, g_srcs[row].prefix, serialized || g_srcs[row].getter, NULL };
    return p->led || p->prefix == '/';
}

/* The claimant of keyed rows and its URL §5.2 value serializer (concolic_set_tuple_serializer). */
static const char *g_tuple_component;
static char *(*g_tuple_serialize)(const char *s, size_t n);

void concolic_set_tuple_serializer(const char *component, char *(*serialize)(const char *s, size_t n))
{
    DCHECK(!component == !serialize, "a tuple serializer was registered without its claimant, or the reverse");
    DCHECK(!component || !g_tuple_component, "a second component registered the URL §5.2 tuple serializer");
    g_tuple_component = component;
    g_tuple_serialize = serialize;
}

void concolic_declare_keyed_source(const char *src, const char *parent, const char *key)
{
    int prow = -1, i;

    DCHECK(g_tuple_component && src && parent && key && *key,
           "a keyed row was declared with no registered claimant, or with no identity, parent or key");
    for (i = 0; i < g_srcs_n; i++)
        if (!strcmp(g_srcs[i].src, parent)) { prow = i; break; }
    DCHECK(prow >= 0 && !g_srcs[prow].key, "a keyed row names a parent that is not a declared component");
    if (prow < 0 || concolic_source_declared_by(g_tuple_component, src)) return;
    concolic_declare_source(g_tuple_component, src, "", g_srcs[prow].prefix, g_srcs[prow].deliver);
    g_srcs[g_srcs_n - 1].key = reclaim_strdup(key);
    g_srcs[g_srcs_n - 1].parent = reclaim_strdup(parent);
    g_srcs[g_srcs_n - 1].serialize = g_tuple_serialize;
    CHECK(g_srcs[g_srcs_n - 1].key && g_srcs[g_srcs_n - 1].parent, "concolic: OOM declaring a tuple's key");
}

void concolic_set_markup_composer(const char *component, char *(*compose)(const char *path, const char *href))
{
    DCHECK(!component == !compose, "a markup composer was registered without its claimant, or the reverse");
    DCHECK(!component || !g_markup_component, "a second component registered the named-access markup composer");
    g_markup_component = component;
    g_markup_compose = compose;
}

void concolic_declare_named_source(const char *src, const char *parent, const char *path)
{
    int prow;

    DCHECK(g_markup_component && src && parent && path && *path,
           "a named-access row was declared with no registered claimant, or with no identity, parent or path");
    prow = src_row(parent, strlen(parent));
    DCHECK(prow >= 0 && !g_srcs[prow].path, "a named-access row names a parent that is not a markup row");
    if (prow < 0 || concolic_source_declared_by(g_markup_component, src)) return;
    concolic_declare_source(g_markup_component, src, "", g_srcs[prow].prefix, g_srcs[prow].deliver);
    g_srcs[g_srcs_n - 1].parent = reclaim_strdup(parent);
    g_srcs[g_srcs_n - 1].path = reclaim_strdup(path);
    CHECK(g_srcs[g_srcs_n - 1].parent && g_srcs[g_srcs_n - 1].path, "concolic: OOM declaring a named-access row");
}

void concolic_declare_getter_source(const char *component, const char *src, const char *parent)
{
    int prow = src_row(parent, strlen(parent));

    DCHECK(prow >= 0 && !g_srcs[prow].parent && g_srcs[prow].component == component,
           "a getter row names a parent that is not a base row its own component declared");
    if (prow < 0) return;
    concolic_declare_source(component, src, g_srcs[prow].encode, g_srcs[prow].prefix, g_srcs[prow].deliver);
    g_srcs[g_srcs_n - 1].parent = reclaim_strdup(parent);
    g_srcs[g_srcs_n - 1].getter = 1;
    CHECK(g_srcs[g_srcs_n - 1].parent, "concolic: OOM declaring a getter row");
}

/* A page-supplied name as one segment of a row's identity: bytes outside [A-Za-z0-9_-] percent-encoded, so no
   name can spell the joint separator or a brace. Owned. */
static char *row_segment(const char *name)
{
    static const char HEX[] = "0123456789ABCDEF";
    size_t n = strlen(name), o = 0, i;
    char *out = reclaim_malloc(n * 3 + 1);

    CHECK(out != NULL, "concolic: OOM spelling a row segment");
    for (i = 0; i < n; i++) {
        unsigned char c = (unsigned char)name[i];
        if ((c >= 'A' && c <= 'Z') || (c >= 'a' && c <= 'z') || (c >= '0' && c <= '9') || c == '_' || c == '-')
            out[o++] = (char)c;
        else { out[o++] = '%'; out[o++] = HEX[c >> 4]; out[o++] = HEX[c & 15]; }
    }
    out[o] = 0;
    return out;
}

/* The derived rows from `row` to its base, appended to `*out`. */
static void source_chain_put(int row, char **out, size_t *len)
{
    /* A getter row and its component are declared by their owner at its init, so the chain stops there. */
    while (row >= 0 && g_srcs[row].parent && !g_srcs[row].getter) {
        const char *kind = g_srcs[row].key ? "k" : g_srcs[row].json ? "j" : "n";
        const char *param = g_srcs[row].key ? g_srcs[row].key : g_srcs[row].json ? g_srcs[row].json : g_srcs[row].path;
        size_t add = strlen(g_srcs[row].src) + strlen(g_srcs[row].parent) + strlen(param) + 6;
        char *grown = realloc(*out, *len + add + 1);

        CHECK(grown != NULL, "concolic: OOM spelling a row chain");
        *out = grown;
        *len += (size_t)snprintf(*out + *len, add + 1, "%s%s\x1f%s\x1f%s\x1f%s", *len ? "\x1e" : "", kind,
                                 g_srcs[row].src, g_srcs[row].parent, param);
        row = src_row(g_srcs[row].parent, strlen(g_srcs[row].parent));
    }
}

char *concolic_source_chain(const char *root, char *const *more, int n)
{
    char *out = NULL;
    size_t len = 0;

    if (root) source_chain_put(root_declared_row(root), &out, &len);
    for (int i = 0; i < n; i++) source_chain_put(src_row(more[i], strlen(more[i])), &out, &len);
    return out;
}

void concolic_declare_source_chain(const char *chain)
{
    char *copy = reclaim_strdup(chain), **rec;
    int n = 0, i;

    for (const char *p = chain; p; p = strchr(p, '\x1e'), p = p ? p + 1 : NULL) n++;
    rec = reclaim_malloc((size_t)n * sizeof *rec);
    CHECK(copy != NULL && rec != NULL, "concolic: OOM re-declaring a row chain");
    n = 0;
    for (char *p = copy; p; ) {
        char *e = strchr(p, '\x1e');
        rec[n++] = p;
        if (e) *e++ = 0;
        p = e;
    }
    /* From the last row back: each chain runs source to base, and a row's parent is declared before it. */
    for (i = n - 1; i >= 0; i--) {
        char *f[4], *p = rec[i];
        int k;

        for (k = 0; k < 4; k++) { f[k] = p; p = p ? strchr(p, '\x1f') : NULL; if (p) *p++ = 0; }
        DCHECK(f[3] && (!strcmp(f[0], "k") || !strcmp(f[0], "j") || !strcmp(f[0], "n")),
               "a parked row chain holds a malformed row");
        if (!f[3]) continue;
        state_rows_claim(f[2]);
        if (!strcmp(f[0], "k")) concolic_declare_keyed_source(f[1], f[2], f[3]);
        else if (!strcmp(f[0], "j")) concolic_declare_json_source(f[1], f[2], f[3]);
        else concolic_declare_named_source(f[1], f[2], f[3]);
    }
    free(rec);
    free(copy);
}

JSValue concolic_new_named_access(JSContext *ctx, JSValueConst markup, JSValueConst name, const char *name_c)
{
    JSValueConst ops[2] = { markup, name };
    const char *root = concolic_root_c(markup);
    /* A path extends one declared row; markup two declared sources carry is a derivation over both, which the
       derived arm below states without naming a row. */
    int row = root && root_declared_count(root) == 1 ? root_declared_row(root) : -1;
    char *seg, *src, *ident;
    const char *fields[3];
    JSValue r;
    int i;

    DCHECK(concolic_is(markup) && name_c && *name_c, "a named access over markup was minted with no markup or name");
    if (row < 0 || g_srcs[row].path || !g_markup_component)
        return concolic_new_derived(ctx, "HTML §7.2.2.3 named access", ops, 2, JS_UNDEFINED);
    seg = row_segment(name_c);
    src = shape_cat(g_srcs[row].src, ".named(", seg, ")");
    concolic_declare_named_source(src, g_srcs[row].src, name_c);
    for (i = 0; i < 2; i++) fields[i] = ident_of_operand(ctx, ops[i]);
    fields[2] = "HTML §7.2.2.3 named access";
    ident = concolic_ident_compose("b", fields, 3);
    r = concolic_derived(ctx, src, src, src, root_whose_or_unstated(derived_root_whose(ops, 2)), ident,
                         JS_UNDEFINED);
    for (i = 0; i < 2; i++) free((char *)fields[i]);
    free(seg);
    free(src);
    return r;
}


/* The claimant of JSON rows. They are this component's own claims, given back at concolic_free. */
#define JSON_ROW_COMPONENT "ECMAScript JSON"

void concolic_declare_json_source(const char *src, const char *parent, const char *path)
{
    int prow;

    DCHECK(src && parent && path, "a JSON row was declared with no identity, parent or path");
    prow = src_row(parent, strlen(parent));
    DCHECK(prow >= 0 && !g_srcs[prow].path && g_srcs[prow].deliver != SRC_DELIVER_CROSS_DOCUMENT_MESSAGE,
           "a JSON row names a parent that is not a declared row concolic_deliver composes through");
    if (prow < 0 || concolic_source_declared_by(JSON_ROW_COMPONENT, src)) return;
    concolic_declare_source(JSON_ROW_COMPONENT, src, g_srcs[prow].encode, g_srcs[prow].prefix, g_srcs[prow].deliver);
    g_srcs[g_srcs_n - 1].parent = reclaim_strdup(parent);
    g_srcs[g_srcs_n - 1].json = reclaim_strdup(path);
    CHECK(g_srcs[g_srcs_n - 1].parent && g_srcs[g_srcs_n - 1].json, "concolic: OOM declaring a JSON row");
}

/* A row segment's bytes: row_segment's percent-encoding undone. Owned. */
static char *row_segment_name(const char *seg, size_t n)
{
    char *out = reclaim_malloc(n + 1);
    size_t o = 0;

    CHECK(out != NULL, "concolic: OOM reading a row segment");
    for (size_t i = 0; i < n; i++) {
        if (seg[i] == '%') {
            unsigned v = 0;

            DCHECK(i + 2 < n, "a row segment ends inside a percent-encoded byte — row_segment writes two digits");
            for (int k = 1; k <= 2; k++) {
                char h = seg[i + k];
                v = v * 16 + (unsigned)(h <= '9' ? h - '0' : h - 'A' + 10);
            }
            out[o++] = (char)v;
            i += 2;
        } else {
            out[o++] = seg[i];
        }
    }
    out[o] = 0;
    return out;
}

/* ECMAScript §25.5.4.3 QuoteJSONString of `s` (n bytes, UTF-8), by the engine's serializer. Owned. */
static char *json_quote(JSContext *ctx, const char *s, size_t n)
{
    JSValue str = JS_NewStringLen(ctx, s, n), q;
    const char *c;
    char *out;

    CHECK(!JS_IsException(str), "concolic: OOM quoting a JSON row's String");
    q = JS_QuoteJSONString(ctx, str);
    JS_FreeValue(ctx, str);
    CHECK(!JS_IsException(q), "concolic: OOM quoting a JSON row's String");
    c = JS_ToCString(ctx, q);
    JS_FreeValue(ctx, q);
    CHECK(c != NULL, "concolic: OOM quoting a JSON row's String");
    out = reclaim_strdup(c);
    JS_FreeCString(ctx, c);
    CHECK(out != NULL, "concolic: OOM quoting a JSON row's String");
    return out;
}

/* The JSON text whose value at `path` is the String `bytes`: §25.5.4.3 QuoteJSONString of the bytes, inside
   §25.5.4.5 SerializeJSONObject's one-member form with an empty gap ("{", QuoteJSONString(key), ":", member,
   "}") once per path segment, outermost first — what JSON.stringify writes for that structure. Owned. */
static char *json_row_compose(const char *path, const char *bytes)
{
    JSContext *ctx = pending_ctx();
    char *head = reclaim_strdup(""), *tail = reclaim_strdup(""), *v, *out;

    DCHECK(ctx != NULL, "a JSON row was composed with no session context to run the serializer's quoting in");
    CHECK(head && tail, "concolic: OOM composing a JSON row");
    for (const char *p = path; *p;) {
        const char *dot = strchr(p, '.');
        size_t n = dot ? (size_t)(dot - p) : strlen(p);
        char *name = row_segment_name(p, n), *q = json_quote(ctx, name, strlen(name)),
             *h = shape_cat(head, "{", q, ":"), *t = shape_cat("}", tail);

        free(name); free(q); free(head); free(tail);
        head = h; tail = t;
        p += n + (dot ? 1 : 0);
    }
    v = json_quote(ctx, bytes, strlen(bytes));
    out = shape_cat(head, v, tail);
    free(head); free(tail); free(v);
    return out;
}

/* See concolic.h. The text's own bytes or a derivation of a base component parse to the JSON text through the
   page's own transform, which the candidate's re-run applies and its fire verifies. A cross-document message's
   data is a structured-clone value the attacker writes whole (HTML §9.3.3 Posting messages, step 8.4), so a
   text that is the data or one of its members is a node of the message's member structure, whose ParseJSON
   value message_compose composes with every facet the flow filed on its members and writes back as the String.
   Named residual. Not covered: a text derived from a message's data (`JSON.parse(e.data.trim())`), which takes
   the derivation below and files no member structure. Next diff builds: the parse node filed under the
   derivation's operand node, the composed text re-run through the page's transform. Absence shows as: an @S
   record over a member of `JSON.parse()` of a derivation of `message.data` whose search delivers nothing. */
JSValue concolic_new_json_parse(JSContext *ctx, JSValueConst text, JSValue value)
{
    const Concolic *tc = JS_GetConcolicRecord(text);
    const char *root = concolic_root_c(text), *tsrc = concolic_src_c(text), *fields[2];
    int row = root && root_declared_count(root) == 1 ? root_declared_row(root) : -1;
    int message = row >= 0 && g_srcs[row].deliver == SRC_DELIVER_CROSS_DOCUMENT_MESSAGE;
    int node = message && tc && tc->src_own == 1 && tsrc && tc->root &&
               (!strcmp(tsrc, tc->root) || concolic_member_of_root(tsrc, tc->root));
    char *part, *src, *ident;
    JSValue r;

    DCHECK(concolic_is(text) && tc != NULL,
           "JSON.parse's unknown-text value was minted over a text that is not unknown");
    if (row < 0 || g_srcs[row].path || (message && !node) ||
        (g_srcs[row].parent && !g_srcs[row].getter && !(tsrc && !strcmp(tsrc, g_srcs[row].src)))) {
        r = concolic_new_derived(ctx, "JSON.parse", &text, 1, value);
        if (concolic_is(r)) concolic_mark_json_value(r);   /* a pin on the text's source answers its value */
        return r;
    }
    part = derived_operand_shape(ctx, text);
    src = shape_cat(part, ".JSON.parse()");
    if (!node) concolic_declare_json_source(src, g_srcs[row].src, "");
    fields[0] = ident_of_operand(ctx, text);
    fields[1] = "JSON.parse";
    ident = concolic_ident_compose("b", fields, 2);
    if (node) {
        member_row_file(tc, src, ident, "JSON.parse()", 1);
        DCHECK(member_row_of(src) >= 0, "a message's JSON text was filed with no ParseJSON node under it");
    }
    r = concolic_derived(ctx, src, src, node ? tc->root : src, root_whose_or_unstated(derived_root_whose(&text, 1)),
                         ident, value);
    if (concolic_is(r)) concolic_mark_json_value(r);
    free((char *)fields[0]);
    free(part);
    free(src);
    return r;
}

/* See concolic.h. */
/* The declared base row whose tuples URL §5.1's parse of the unknown list `list` yields, or -1. The row is keyed over
   the address component the list's bytes come from, and a candidate rides it as `key=<value>` behind the
   component's prefix. URL §6.2's constructor strips a leading `?`, so a declared query's own bytes parse to that
   tuple; a derivation of a component (`location.hash.slice(1)`, the fragment parsed without its `#`) parses to it
   through the page's own transform, which the candidate's re-run applies and its fire verifies. The fragment's own
   bytes are excluded, since their first name begins with `#`, and so are a derived row's and a derivation of them (a
   tuple's value parsed as a list of its own), since a keyed row's parent is a base component. A list rooted at two declaring components names no row, nor does one parsed
   from the path, whose units no `&` divides.
   Named residual. Not covered: a derivation that is not the component's body after its prefix
   (`location.hash.split("?")[1]`), whose delivery needs the transform inverted. Next diff builds: the delivery
   composed through the derivation's recorded operation. Absence shows as: an @S record over such a tuple whose
   search never fires. */
static int tuple_base_row(JSValueConst list)
{
    const char *root = concolic_root_c(list), *psrc = concolic_src_c(list);
    int row, own;

    if (!root || root_declared_count(root) > 1) return -1;
    row = root_declared_row(root);
    own = row >= 0 && psrc && !strcmp(psrc, g_srcs[row].src);
    if (row < 0 || !psrc || g_srcs[row].deliver != SRC_DELIVER_ADDRESS || g_srcs[row].prefix == '/' ||
        (own && g_srcs[row].prefix != '?') ||
        (g_srcs[row].parent && !g_srcs[row].getter))
        return -1;
    /* A getter's answer is its component's bytes behind the `?` §6.2's constructor strips, so the tuples ride
       the component. */
    return row_base(row);
}

/* The tuples the running flow's path holds a base row's list to carry or not to (concolic_tuple_facet), keyed by
   the row's src under "tuple", as SubFacet entries: `tok` the name as URL §5.2 serializes it, `holds`. Borrowed. */
static const SubFacet *tuple_read(const char *base, int *n)
{
    const char *f[1] = { base };
    char *key = concolic_ident_compose("tuple", f, 1);
    const Cons *c;

    CHECK(key, "concolic: OOM composing a tuple facet key");
    c = cons_find(key);
    free(key);
    *n = c ? c->nsub : 0;
    return *n ? c->sub : NULL;
}

void concolic_tuple_facet(JSValueConst list, const char *name, int holds, JSValueConst value)
{
    int row = tuple_base_row(list), i;
    const char *f[1];
    char *key;
    Cons *c;
    SubFacet *a;

    DCHECK(name != NULL && (holds == 0 || holds == 1), "a tuple facet was filed with no name or no outcome");
    DCHECK(holds || JS_IsUndefined(value), "a tuple facet's absent arm names a value get() answered");
    if (row < 0) return;
    f[0] = g_srcs[row].src;
    key = concolic_ident_compose("tuple", f, 1);
    CHECK(key, "concolic: OOM composing a tuple facet key");
    c = cons_entry(key);
    free(key);
    for (i = 0; i < c->nsub; i++)
        if (!strcmp(c->sub[i].tok, name)) break;
    if (i < c->nsub) {
        DCHECK(c->sub[i].holds == holds, "one path held a list to carry a tuple and not to carry it — the name "
                                         "chain asks each name once per list and a path takes one arm");
    } else {
        a = realloc(c->sub, (size_t)(c->nsub + 1) * sizeof *a);
        CHECK(a, "concolic: OOM recording a tuple facet");
        c->sub = a;
        c->sub[i] = (SubFacet){ reclaim_strdup(name), (signed char)holds, 0, 0, 0, 0, NULL };
        CHECK(c->sub[i].tok, "concolic: OOM recording a tuple facet's name");
        c->nsub++;
    }
    /* The first value get() answered names the value's domain; a has() files the presence alone. */
    if (!c->sub[i].vid && concolic_is(value)) c->sub[i].vid = domain_subject(value);
}

JSValue concolic_new_urlencoded_value(JSContext *ctx, const char *op, JSValueConst list, JSValueConst name,
                                      const char *key, JSValue example)
{
    JSValueConst ops[2] = { list, name };
    const char *fields[3];
    int row, i;
    char *src, *ident;
    JSValue r;

    DCHECK(concolic_is(list) && !concolic_is(name) && key != NULL && *key,
           "a tuple's value was minted over a list that is not unknown, a name that is, or no spelled key");
    /* Named residual. Not covered: a list parsed from a query whose bytes are two sources' reads, or a read and known
       bytes (`new URL("?a=1&" + location.search.slice(1), u)`), which url.c derives from the whole record. Next diff
       builds: the members of an unknown record over such an input rooted at the components their bytes are parsed
       from. Absence shows as: an @S record over a `URL().query()` tuple naming both sources, whose search never
       fires. */
    row = tuple_base_row(list);
    if (row < 0) return concolic_new_derived(ctx, op, ops, 2, example);
    src = shape_cat(concolic_shape_c(list), "[", key, "]");
    concolic_declare_keyed_source(src, g_srcs[row].src, key);
    for (i = 0; i < 2; i++) fields[i] = ident_of_operand(ctx, ops[i]);
    fields[2] = op;
    ident = concolic_ident_compose("b", fields, 3);
    r = concolic_derived(ctx, src, src, src, root_whose_or_unstated(derived_root_whose(ops, 2)), ident, example);
    for (i = 0; i < 2; i++) free((char *)fields[i]);
    free(src);
    return r;
}

JSValue concolic_component_getter(JSContext *ctx, JSValueConst component)
{
    const char *csrc = concolic_src_c(component);
    int base = csrc ? src_row(csrc, strlen(csrc)) : -1, row;
    uint32_t pairs[2 * URL_COMPONENT_UNIT_PAIRS];
    JSValue ex, r;
    char *shape;

    DCHECKF(base >= 0, "a getter was read over `%s`, which is no declared address component", csrc ? csrc : "(no src)");
    if (g_srcs[base].getter) return JS_DupValue(ctx, component);
    row = facet_row(base);
    DCHECKF(row != base, "a getter was read over the component `%s`, over which none is declared", csrc);
    ex = concolic_example(ctx, component);
    if (JS_IsNull(ex) || JS_IsString(ex)) {
        const char *b = JS_IsString(ex) ? JS_ToCString(ctx, ex) : NULL;
        char *led = b && (*b || g_srcs[row].prefix == '/') ? shapef("%c%s", g_srcs[row].prefix, b) : reclaim_strdup("");

        CHECK(led != NULL && (b || JS_IsNull(ex)), "concolic: OOM spelling a component getter's example");
        if (b) JS_FreeCString(ctx, b);
        JS_FreeValue(ctx, ex);
        ex = JS_NewString(ctx, led);
        CHECK(!JS_IsException(ex), "concolic: OOM spelling a component getter's example");
        free(led);
    }
    shape = shapef("{%s}", g_srcs[row].src);
    CHECK(shape != NULL, "concolic: OOM naming a component getter");
    r = concolic_new(ctx, shape, g_srcs[row].src, CONCOLIC_WHOSE_WORLD, CONCOLIC_TYF_STRING, ex);
    free(shape);
    if (concolic_is(r))
        concolic_state_url_component(ctx, r, g_srcs[row].prefix,
                                     g_srcs[row].prefix == '/' ? URL_LEAD_ALWAYS : URL_LEAD_GETTER, pairs,
                                     row_units(base, pairs));
    return r;
}

JSValue concolic_getter_pin(JSContext *ctx, const char *src)
{
    int row = src_row(src, strlen(src));

    DCHECKF(row >= 0 && g_srcs[row].getter, "a getter's pin was asked of `%s`, which is no getter row", src);
    return pin_of(ctx, src);
}

JSValue concolic_new_component_serialized(JSContext *ctx, JSValueConst component, JSValue example)
{
    JSValue r = concolic_new_derived_kept(ctx, COMPONENT_SERIALIZED_OP, &component, 1, example);

    DCHECK(concolic_is(r) && component_part(r, &(ConcolicPart){ 0 }),
           "a component's serialization was minted over a value that is not a declared address component's read");
    return r;
}

/* See concolic.h. */
JSValue concolic_new_derived_list(JSContext *ctx, const char *op, JSValueConst list, JSValue example)
{
    int64_t n = 0, i;
    JSValue *ops, r;

    CHECK(JS_GetLength(ctx, list, &n) == 0, "concolic: an operand list's length could not be read");
    DCHECK(n >= 1 && n <= INT32_MAX, "a derivation's operand list is empty or longer than a call can carry");
    ops = js_malloc(ctx, (size_t)n * sizeof *ops);
    CHECK(ops != NULL, "concolic: OOM unpacking a derivation's operand list");
    for (i = 0; i < n; i++)
        ops[i] = JS_GetPropertyUint32(ctx, list, (uint32_t)i);
    r = concolic_derived_hook(ctx, op, (const JSValueConst *)ops, (int)n, example);
    for (i = 0; i < n; i++)
        JS_FreeValue(ctx, ops[i]);
    js_free(ctx, ops);
    return r;
}

/* See concolic.h. */
JSValue concolic_buffer_run(JSContext *ctx, const JSUnknownPiece *u, const uint8_t *window)
{
    JSValueConst ops[3];
    JSValue r, ex = JS_UNDEFINED;
    char op[96];

    if (!u->codec)
        return JS_DupValue(ctx, u->unknown);
    ops[0] = u->unknown;
    ops[1] = JS_NewInt64(ctx, u->image_pos);
    ops[2] = JS_NewInt32(ctx, (int32_t)u->length);
    if (u->length == 1)
        ex = JS_NewInt32(ctx, window[u->offset]);
    snprintf(op, sizeof op, "%s[]", u->codec);
    r = concolic_new_derived(ctx, op, ops, 3, ex);
    DCHECK(!JS_IsUninitialized(r), "a codec image's run named an operand that is not unknown — the engine "
                                   "records an image only over an unknown");
    return r;
}

/* One concrete run of a window, spelled for an identity: its length and FNV-1a 64 digest. */
static JSValue buffer_concrete_run(JSContext *ctx, const uint8_t *p, size_t n)
{
    uint64_t h = 0xcbf29ce484222325ull;
    char buf[64];
    size_t i;

    for (i = 0; i < n; i++) { h ^= p[i]; h *= 0x100000001b3ull; }
    snprintf(buf, sizeof buf, "bytes(%zu):%016llx", n, (unsigned long long)h);
    return JS_NewString(ctx, buf);
}

/* See concolic.h. */
JSValue concolic_buffer_operands(JSContext *ctx, JSValueConst src, const uint8_t *window, size_t len,
                                 bool always, bool *example)
{
    JSUnknownPiece *u = NULL;
    int n = JS_BufferSourceUnknowns(ctx, src, &u), i;
    uint32_t k = 0;
    size_t at = 0;
    JSValue ops;

    *example = true;
    if (n == 0 && !always)
        return JS_UNDEFINED;
    ops = JS_NewArray(ctx);
    CHECK(!JS_IsException(ops), "concolic: OOM listing a buffer source's operands");
    for (i = 0; i <= n; i++) {
        size_t end = i < n ? u[i].offset : len;

        DCHECK(end >= at && end <= len, "a buffer source's unknown runs are out of order or outside the window "
                                        "whose bytes the caller copied");
        if (end > at)
            CHECK(JS_DefinePropertyValueUint32(ctx, ops, k++, buffer_concrete_run(ctx, window + at, end - at),
                                               JS_PROP_C_W_E) >= 0,
                  "concolic: OOM listing a buffer source's operands");
        if (i == n)
            break;
        CHECK(JS_DefinePropertyValueUint32(ctx, ops, k++, concolic_buffer_run(ctx, &u[i], window), JS_PROP_C_W_E) >= 0,
              "concolic: OOM listing a buffer source's operands");
        if (!u[i].example)
            *example = false;
        at = (size_t)u[i].offset + u[i].length;
    }
    JS_FreeBufferUnknowns(ctx, u, n);
    if (k == 0)
        CHECK(JS_DefinePropertyValueUint32(ctx, ops, k++, buffer_concrete_run(ctx, window, 0), JS_PROP_C_W_E) >= 0,
              "concolic: OOM listing a buffer source's operands");
    return ops;
}

JSValue concolic_builtin_hook(JSContext *ctx, JSValueConst v, const char *op, JSValue example) {
    if (!concolic_is(v)) { JS_FreeValue(ctx, example); return JS_UNINITIALIZED; }
    /* One operand, through the one speller: a component calling concolic_new_derived with one operand and one
       calling this compose the same key. */
    example = concolic_derived_hook(ctx, op, &v, 1, example);
    /* URI decoding (ECMAScript §19.2.6) and §B.2.1.2 unescape answer "" for "" alone. */
    if (!strcmp(op, "decodeURIComponent") || !strcmp(op, "decodeURI") || !strcmp(op, "unescape")) cut_carry(example, v);
    return example;
}

/* JSConcolicHooks.predicate (quickjs.h states the contract): the value derived from the subject and the
   arguments, its predicate stamped as concolic_call_hook stamps a method's, over the subject's domain identity.
   A subject with no identity has no row to file under, so the result carries no predicate. */
static JSValue concolic_predicate_hook(JSContext *ctx, JSValueConst subject, const char *op, const char *const *args,
                                      int n, JSValueConst at, JSValue example)
{
    JSValue r, *ops;
    char *subj, **spelled = NULL;
    int nops = n + 1 + !JS_IsUninitialized(at);

    DCHECK(concolic_is(subject) && op != NULL && n >= 0 && (n == 0 || args != NULL),
           "a builtin's predicate was asked over a subject that is not an unknown, or with no operation or args");
    ops = reclaim_malloc((size_t)nops * sizeof *ops);
    CHECK(ops, "concolic: OOM listing a builtin predicate's operands");
    ops[0] = JS_DupValue(ctx, subject);
    for (int i = 0; i < n; i++) {
        ops[i + 1] = JS_NewString(ctx, args[i]);
        CHECK(!JS_IsException(ops[i + 1]), "concolic: OOM spelling a builtin predicate's argument");
    }
    if (nops > n + 1) ops[n + 1] = JS_DupValue(ctx, at);
    r = concolic_new_derived(ctx, op, (const JSValueConst *)ops, nops, example);
    for (int i = 0; i < nops; i++) JS_FreeValue(ctx, ops[i]);
    free(ops);
    if (!concolic_is(r)) return r;
    subj = domain_subject(subject);
    if (!subj) return r;
    if (n) {
        spelled = reclaim_calloc((size_t)n, sizeof *spelled);
        CHECK(spelled, "concolic: OOM spelling the arguments of a builtin's predicate");
        for (int i = 0; i < n; i++) {
            spelled[i] = reclaim_strdup(args[i]);
            CHECK(spelled[i], "concolic: OOM spelling an argument of a builtin's predicate");
        }
    }
    pred_set_strpred(r, op, spelled, n, subj, JS_STRING_TEST_NONE);   /* consumes `spelled` */
    free(subj);
    return r;
}

/* The bytes a DOM member needs from an argument that may be unknown: a selector, an attribute name, a class
   token, an element id. The IDL boundary passes unknown input through as itself, so a bare JS_ToCString would
   crash `document.querySelector(location.hash)`. An unknown name denotes its shape: a real string, stable per
   source, so two lookups through one source agree. Owned either way, so the call site keeps one free path.
   Where the identity is absent the shape is 1:N, so two sources can collide here (keyname_atom, which
   .key_name spends for that population, is not used by this accessor).
   Named residual. Not covered: `el.setAttribute(h.slice({}), "a")` and `el.setAttribute(h.slice({z:1}), "b")`
   compose one shape, so the element carries one attribute. Next diff: route this accessor through
   keyname_atom so a name and a property key from one value are the same bytes; separate because a name here
   is parsed (a selector, a class token), so the discriminating byte must be shown not to change the parse.
   How its absence shows: a document whose attribute name or selector is derived through an Object or Symbol
   operand reports fewer attributes than it set, while the property-key half reports the number it wrote. */
const char *concolic_name_cstr(JSContext *ctx, JSValueConst v) {
    if (concolic_is(v)) {
        const char *sh = concolic_shape_c(v);
        JSValue s = JS_NewString(ctx, sh ? sh : "{}");
        const char *r = JS_ToCString(ctx, s);
        JS_FreeValue(ctx, s);
        return r;
    }
    return JS_ToCString(ctx, v);
}

/* The names this file has spent an unknown on, which makes the inverse below possible. `concolic_key_name_hook`
   buys an atom with a value's provenance and domain, because §6.1.7 The Object Type says "A property key is
   either a String or a Symbol." That is right where bytes were wanted (a lookup, an atom a builtin consumes,
   a `@WHY` display) and a loss where an enumeration hands the name back to the page: a real string forks
   nothing and reports itself as computed. So the mint records what it spent, and the inverse re-mints it.
   Strings only, no JSValue: a table of live values would be a GC root this component does not own and would
   revert nothing at a context switch. The fields are what `concolic_alloc` takes, so the restore re-mints
   through the one derivation door.
   Not per-flow state and never captured: the map from a value to its name is a pure function of the value, so
   two flows minting one unknown record one entry. The slot the name goes on is an ordinary property write the
   COW delta carries. Agent state, released at concolic_free. */
/* The atom and the shape answer two questions: the atom is the bytes the page holds (what an enumeration hands
   back and the inverse looks up), the shape is the @H provenance a report renders. keyname_atom names the
   atom by the value's identity, since a shape may render two identities alike. `root_whose` is a column because the re-mint cannot recover it: an empty mask beside a real root
   fails concolic_alloc's pair assert, and UNSTATED would deny a provenance this row holds. `lead`, `lead_kind` and
   `cls` are a URL component's facet (concolic_state_url_component), which the re-mint states again; 0 and NULL
   elsewhere. */
typedef struct {
    char *atom, *shape, *src, *root, *ident;
    unsigned root_whose;
    uint8_t lead, lead_kind;
    UnitClass *cls;
} KeyName;
static KeyName *g_keynames; static int g_keynames_n, g_keynames_cap;
static int *g_keynames_hash; static int g_keynames_hash_cap;   /* the index (atom -> idx+1) */

/* Keyed on the atom, not the shape: the one caller that looks anything up (concolic_key_value_hook) has only
   the page's bytes, and two values may share a shape while the atom exists so they do not share one. */
static int keyname_find(const char *atom) {
    uint32_t m, h;
    if (!g_keynames_hash) return -1;
    m = (uint32_t)g_keynames_hash_cap - 1; h = cons_hash(atom) & m;
    while (g_keynames_hash[h]) {
        if (!strcmp(g_keynames[g_keynames_hash[h] - 1].atom, atom)) return g_keynames_hash[h] - 1;
        h = (h + 1) & m;
    }
    return -1;
}
static void keyname_hash_put(int idx) {   /* caller guarantees room */
    uint32_t m = (uint32_t)g_keynames_hash_cap - 1, h = cons_hash(g_keynames[idx].atom) & m;
    while (g_keynames_hash[h]) h = (h + 1) & m;
    g_keynames_hash[h] = idx + 1;
}
static void keyname_hash_rebuild(void) {
    int i, nc = 16;
    int *nh;
    /* Sized in a local and published after, for cons_hash_rebuild's reason: the allocation can sell a flow
       (solver/reclaim.h). */
    while (nc < g_keynames_n * 2) nc *= 2;
    nh = reclaim_realloc(g_keynames_hash, (size_t)nc * sizeof(int));
    CHECK(nh, "concolic: OOM indexing the names spent on unknown keys");
    g_keynames_hash = nh; g_keynames_hash_cap = nc;
    memset(g_keynames_hash, 0, (size_t)g_keynames_hash_cap * sizeof(int));
    for (i = 0; i < g_keynames_n; i++) keyname_hash_put(i);
}
/* Absent on both sides is one fact, not a miss: `src` and `root` are NULL together for a value with no
   provenance and `ident` is NULL for one this engine cannot spell, so NULL must equal NULL or the assertion
   below fires on agreement. Compiled only with its one reader: a release DCHECK is `(void)sizeof(cond)`, which
   still needs the name to resolve but emits no call, and -Wunneeded-internal-declaration would report the
   unused static. */
#if APICLIENT_DEV
static int keyname_str_same(const char *a, const char *b) { return a ? (b && !strcmp(a, b)) : !b; }
#endif

static UnitClass *uc_dup(const UnitClass *k);
static void keyname_record(const char *atom, const char *shape, const char *src, const char *root,
                           unsigned root_whose,
                           const char *ident, const Concolic *facet)
{
    KeyName *e;
    int i = keyname_find(atom);

    if (i >= 0) {
        /* One atom, one value: the claim the slot model rests on (quickjs.h's .key_name: "two writes through the
           same unknown source land in the SAME slot, two different sources in different ones"), asserted where
           a second value can arrive under a name the first holds. An invariant, because the restore is a
           function of the atom: two values under one name would mis-attribute a sink reached through the
           second source to the first, and solve its candidate at an address that never fed it.
           If it fires, the fix is at whichever speller composed the value. The rule every speller owes:
           a shape separates every pair of operands its identity separates, wherever the shape is an
           expression. concolic_add_hook's string arm is not an expression but the string the concatenation
           produced (`/api/{x}`); its other arm is. The expression spellers are concolic_call_hook,
           derived_operand_shape, concolic_key_read_hook, concolic_typeof_hook, concolic_arith_hook and
           concolic_add_hook's numeric arm, all routed through derived_operand_shape and ident_of_operand. */
        /* Named residual: the assert is blind where the identity is absent (an Object or Symbol operand):
           every field it compares agrees, yet the values differ. keyname_atom separates most of that
           population by first-purchase site. Not covered: two unspellable values first purchased at one site,
           a loop writing `o[f(a[i])]`. Next diff: the per-flow ordinal beside the site (keyname_atom's
           residual). How its absence shows: a page writing an unknown key inside a loop loses members off its
           own object (`Object.keys(o).length` short by one per collision) while this assert stays silent. */
#if APICLIENT_DEV
        DCHECKF(keyname_str_same(g_keynames[i].shape, shape) &&
                keyname_str_same(g_keynames[i].src, src) &&
                keyname_str_same(g_keynames[i].root, root) &&
                keyname_str_same(g_keynames[i].ident, ident),
                "two different unknowns bought one property name — fix the speller that composed them, so the "
                "shape separates what the identity separates. atom=[%s] stored: shape=[%s] src=[%s] root=[%s] "
                "ident=[%s]; incoming: shape=[%s] src=[%s] root=[%s] ident=[%s]",
                atom, g_keynames[i].shape, g_keynames[i].src ? g_keynames[i].src : "(null)",
                g_keynames[i].root ? g_keynames[i].root : "(null)",
                g_keynames[i].ident ? g_keynames[i].ident : "(null)", shape, src ? src : "(null)",
                root ? root : "(null)", ident ? ident : "(null)");
#endif
        return;
    }
    if (g_keynames_n == g_keynames_cap) {
        int nc = g_keynames_cap ? g_keynames_cap * 2 : 16;
        KeyName *nv = reclaim_realloc(g_keynames, (size_t)nc * sizeof *nv);
        CHECK(nv, "concolic: OOM recording the name spent on an unknown key");
        g_keynames = nv; g_keynames_cap = nc;
    }
    e = &g_keynames[g_keynames_n];
    e->atom = reclaim_strdup(atom);
    CHECK(e->atom, "concolic: OOM copying the name spent on an unknown key");
    e->shape = reclaim_strdup(shape);
    CHECK(e->shape, "concolic: OOM copying an unknown key's display shape");
    e->src   = src   ? reclaim_strdup(src)   : NULL;
    CHECK(!src   || e->src,   "concolic: OOM copying an unknown key's provenance");
    e->root  = root  ? reclaim_strdup(root)  : NULL;
    CHECK(!root  || e->root,  "concolic: OOM copying an unknown key's delivery root");
    e->root_whose = root_whose;   /* one fact with the root above — see the column */
    e->ident = ident ? reclaim_strdup(ident) : NULL;
    CHECK(!ident || e->ident, "concolic: OOM copying an unknown key's identity");
    e->lead = facet ? facet->lead : 0;
    e->lead_kind = facet ? facet->lead_kind : 0;
    e->cls = e->lead ? uc_dup(facet->unit_class) : NULL;
    g_keynames_n++;
    if (g_keynames_hash_cap < g_keynames_n * 2) keyname_hash_rebuild();
    else keyname_hash_put(g_keynames_n - 1);
}

/* The one byte that puts a discriminated atom in its own namespace: US (0x1f), produced by no speller in this
   file, for decide.c's FORK_SITE_PREFIX reason: a shape carries the page's own text, so no printable separator
   is this file's to reserve. A shape already carrying it is refused, not asserted, since a page may write
   \x1f: such a purchase keeps its plain shape atom (an absence, not a wrong name), and if the two populations
   ever meet under one string, keyname_record's assert reports it, because `src`, `root` or `ident` differ. */
#define KEYNAME_SITE_SEP '\x1f'

/* The atom an unknown key is spent on: its shape, the separator, and a 64-bit FNV-1a digest of the identity the
 * key is named by (`ident`: the value's, or for a string form the value it is the string form of). A shape is a
 * display and may render two identities alike (every `Math.random()` call is its own root, `Math.random()#<n>`,
 * under one shape), so the name is the identity's: equal identities share one slot, different ones never do.
 * Where the identity is absent, the shape plus where the page's code stood when the value first bought one
 * (JS_RunningSiteHash, a program fact, so a replay composes the same bytes); with no page frame standing that
 * purchase keeps its shape. Memoised on the value; borrowed from it (or the caller's `sh`), never owned here.
 * Named residual. Not covered: two identity-less values first purchased at one site (`o[f(a[i])]` over
 * unnameable `a[i]`). Next diff: the creating flow's count of prior purchases at this site beside the site,
 * riding the PinBlob as the mint count does, keyed by site, with the name a fact of the path: here the first world to buy
 * one names it for all. How its absence shows: a document writing an unknown key in a loop reports fewer own property
 * names than it wrote, with one keyname entry; the audit (solver/cow_audit.h) names an unknown's record. */
static const char *keyname_atom(JSContext *ctx, JSValueConst key, const char *sh, const char *ident)
{
    Concolic *c = JS_GetConcolicRecord(key);
    uint64_t site, h = 0xcbf29ce484222325ull;
    const unsigned char *p;

    if (!c) return sh;
    if (c->key_atom) return c->key_atom;
    if (strchr(sh, KEYNAME_SITE_SEP)) return sh;      /* the page's own bytes — see the separator */
    if (ident) {
        for (p = (const unsigned char *)ident; *p; p++) { h ^= *p; h *= 0x100000001b3ull; }
        c->key_atom = shapef("%s%c%016llx", sh, KEYNAME_SITE_SEP, (unsigned long long)h);
        cow_memo_filled(key);
    } else {
        if (!JS_RunningSiteHash(ctx, &site)) return sh;   /* no page frame: there is no site to name it by */
        c->key_atom = shapef("%s%c%016llx", sh, KEYNAME_SITE_SEP, (unsigned long long)site);
    }
    return c->key_atom;
}

/* The name an unknown key denotes: its shape (or the shape of the value it is the string form of) as a real
   string, stable per source, so every key-taking operation agrees (see the contract at JS_ToPropertyKeyInternal). */
bool concolic_key_environment_hook(JSContext *ctx, JSValueConst key)
{
    (void)ctx;
    DCHECK(concolic_is(key), "a key's environment was asked of a key that is not an unknown");
    return concolic_root_whose_all(key, CONCOLIC_WHOSE_WORLD) && concolic_root_every(key, concolic_member_environment);
}

/* §7.1.21 ToPropertyKey ( arg ) of the example an environment unknown holds, or JS_UNINITIALIZED for any other
   key. No party sets a key every root member of which is an environment unknown (concolic_member_environment),
   so the running world is its example's until this flow takes an arm against it, and an element access through
   it is the real access at that key. A read is the fork over the base's keys (quickjs.c js_key_partition_read),
   whose arm at the example's key is the observed one. Owned.
   A write, `in`, `delete`, hasOwnProperty and Object.hasOwn are the same fork (concolic_key_environment_hook).
   Named residual. Not covered: the worlds where Reflect's key-taking members or Object's descriptor members name
   another member than the example's. Next diff builds: those builtins asking the partition at their own step
   machine, as the hasOwn machine does. Absence shows as: `Reflect.has(o, k)` through a Math.random() key
   answering only the example's member. */
static JSValue key_of_example(JSContext *ctx, JSValueConst key)
{
    JSValue name;

    if (!concolic_key_environment_hook(ctx, key)) return JS_UNINITIALIZED;
    if (concolic_example_state(key) != CONCOLIC_EX_HELD) return JS_UNINITIALIZED;
    name = concolic_example_string(ctx, key);
    return JS_IsUndefined(name) ? JS_UNINITIALIZED : name;
}

JSValue concolic_key_name_hook(JSContext *ctx, JSValueConst key) {
    const char *sh, *atom, *ident;
    Concolic *kc;

    CHECK(concolic_is(key), "the key-name hook was asked of a key that is not unknown; the engine asks it only "
                            "where the key carries JS_TAG_CONCOLIC");
    /* The example's key is a real name, never one this file spent an unknown on, so it is not recorded. */
    {
        JSValue ek = key_of_example(ctx, key);

        if (!JS_IsUninitialized(ek)) return ek;
    }
    kc = JS_GetConcolicRecord(key);
    /* The KEY's identity and slot, §7.1.21 ToPropertyKey ( arg ): a string form of `x` (str_of_record) is the
       key `x` is, so `o[x]`, `o[String(x)]` and `o[x + ""]` name one slot under `x`'s identity. */
    sh = kc && kc->str_of ? kc->str_of_shape : concolic_shape_c(key);
    ident = kc && kc->str_of ? kc->str_of : concolic_ident_c(key);
    /* …and the atom is named by that identity (keyname_atom). */
    atom = keyname_atom(ctx, key, sh ? sh : "{}", ident);
    /* What this trade costs is recorded as it is spent, the one place it can be undone. The atom is recorded,
       not the shape, because concolic_key_value_hook inverts by the bytes the page hands back. */
    keyname_record(atom, sh ? sh : "{}", concolic_src_c(key), concolic_root_c(key), root_whose_of(key), ident,
                   kc && !kc->str_of && kc->lead ? kc : NULL);
    return JS_NewString(ctx, atom);
}

/* JSConcolicHooks.key_value: the trade above, undone where a property name is handed back to the program as a
   value (that member says why the engine asks). */
JSValue concolic_key_value_hook(JSContext *ctx, JSValueConst name)
{
    const char *s;
    char *ident;
    JSValue r;
    Concolic *rc;
    int i;

    if (!JS_IsString(name)) return JS_UNINITIALIZED;
    s = JS_ToCString(ctx, name);
    /* Checked, not taken for a miss: a NULL is an allocation failure over a value that is a string, and it
       would read exactly like "no unknown was minted under this name", silently de-tainting the key. */
    CHECK(s != NULL,
          "concolic: the bytes of a delivered property name could not be read — a name this file minted for "
          "an unknown key would then answer as an ordinary string and the key's provenance and domain would "
          "be gone with nothing anywhere to say so");
    i = keyname_find(s);
    JS_FreeCString(ctx, s);
    if (i < 0) return JS_UNINITIALIZED;
    ident = g_keynames[i].ident ? reclaim_strdup(g_keynames[i].ident) : NULL;
    CHECK(!g_keynames[i].ident || ident, "concolic: OOM re-minting an unknown key's identity");
    /* Through concolic_derived, not concolic_alloc, because that is the door every source mint goes through:
       a name restored while a substitution is installed for its source delivers the payload as the original
       read did, and otherwise re-mints the value the read produced. Example-free: which property the attacker
       names is exactly what is not known (concolic_key_read_hook states the same of the value it reads). */
    r = concolic_derived(ctx, g_keynames[i].shape, g_keynames[i].src, g_keynames[i].root,
                         g_keynames[i].root_whose, ident, JS_UNDEFINED);
    rc = g_keynames[i].lead ? JS_GetConcolicRecord(r) : NULL;
    if (rc) {
        DCHECK(!cat_is(rc) && !rc->unit_class && !rc->lead, "a re-minted key already states a domain");
        if (!rc->ty) concolic_type_state(r, CTY_STRING);
        rc->unit_class = uc_dup(g_keynames[i].cls);
        rc->lead = g_keynames[i].lead;
        rc->lead_kind = g_keynames[i].lead_kind;
    }
    return r;
}

/* `obj[x]` with an unknown key. Nothing about x says which slot was meant, so the result is a concolic that
   keeps the key's source: a gate on the value still forks, and a sink still solves for the key that would
   reach it. Example-free on purpose: which property the attacker names is what is not known. */
/* Whether §10.1.8.1 OrdinaryGet ( obj, propertyKey, receiver ) over the primitive `base` misses for every key
   that begins with `prefix`: no own key of its §7.1.20 ToObject wrapper (a String's `length` and indices) and
   no own String key of any link of its realm's intrinsic chain begins so. 0 where it cannot say: a prefix a
   String index could begin, or a link that is not an ordinary object or a primitive's own prototype. */
static int primitive_chain_misses_prefix(JSContext *ctx, JSValueConst base, const char *prefix, size_t plen)
{
    JSClassID id = JS_IsString(base) ? JS_CLASS_STRING : JS_IsNumber(base) ? JS_CLASS_NUMBER
                 : JS_IsBool(base) ? JS_CLASS_BOOLEAN : JS_IsBigInt(base) ? JS_CLASS_BIG_INT
                 : JS_IsSymbol(base) ? JS_CLASS_SYMBOL : 0;
    JSValue o;
    int misses = 1;

    if (!id || plen == 0) return 0;
    if (id == JS_CLASS_STRING && (strncmp("length", prefix, plen < 6 ? plen : 6) == 0 ||
                                  (prefix[0] >= '0' && prefix[0] <= '9')))
        return 0;
    for (o = JS_GetClassProto(ctx, id); misses && JS_IsObject(o);) {
        JSClassID oid = JS_GetClassID(o);
        JSPropertyEnum *tab;
        uint32_t n, i;
        JSValue next;

        if (oid != JS_CLASS_OBJECT && oid != id) { misses = 0; break; }
        CHECK(JS_GetOwnPropertyNames(ctx, &tab, &n, o, JS_GPN_STRING_MASK) == 0,
              "concolic: an ordinary prototype's own keys could not be listed");
        for (i = 0; i < n && misses; i++) {
            const char *name = JS_AtomToCString(ctx, tab[i].atom);

            CHECK(name, "concolic: OOM spelling a prototype's own key");
            misses = strncmp(name, prefix, plen) != 0;
            JS_FreeCString(ctx, name);
        }
        JS_FreePropertyEnum(ctx, tab, n);
        next = JS_GetPrototype(ctx, o);
        CHECK(!JS_IsException(next), "concolic: an intrinsic prototype's [[Prototype]] could not be read");
        JS_FreeValue(ctx, o);
        o = next;
    }
    JS_FreeValue(ctx, o);
    return misses;
}

/* A bitmap over the 65536 code units, the working form a UnitClass is composed in. */
typedef struct { uint64_t w[1024]; } UnitBits;

static UnitBits *ub_new(void)
{
    UnitBits *b = reclaim_calloc(1, sizeof *b);

    CHECK(b != NULL, "concolic: OOM composing a code-unit class");
    return b;
}

static void ub_add(UnitBits *b, uint32_t lo, uint32_t hi)
{
    if (hi > 0xFFFF) hi = 0xFFFF;
    while (lo <= hi) {
        uint32_t end = (lo | 63) < hi ? (lo | 63) : hi;

        b->w[lo >> 6] |= end - lo == 63 ? ~0ull : ((1ull << (end - lo + 1)) - 1) << (lo & 63);
        lo = end + 1;
    }
}

static int ub_has(const UnitBits *b, uint32_t u)
{
    return u <= 0xFFFF && (b->w[u >> 6] >> (u & 63) & 1);
}

static void ub_add_class(UnitBits *b, const UnitClass *k)
{
    for (int i = 0; i < k->n; i++) ub_add(b, k->r[2 * i], k->r[2 * i + 1]);
}

/* The first unit at or after `u` whose bit is `bit`, or 0x10000. */
static uint32_t ub_next(const UnitBits *b, uint32_t u, int bit)
{
    while (u <= 0xFFFF) {
        uint64_t w = (bit ? b->w[u >> 6] : ~b->w[u >> 6]) >> (u & 63);

        if (w) return u + (uint32_t)__builtin_ctzll(w);
        u = (u | 63) + 1;
    }
    return 0x10000;
}

/* The class the bitmap holds, or NULL where it holds every unit and so states nothing. */
static UnitClass *uc_of_bits(const UnitBits *b)
{
    UnitClass *k;
    uint32_t lo, hi;
    int n = 0;

    for (lo = ub_next(b, 0, 1); lo <= 0xFFFF; lo = ub_next(b, hi, 1), n++) hi = ub_next(b, lo, 0);
    if (n == 1 && ub_has(b, 0) && ub_next(b, 0, 0) == 0x10000) return NULL;
    k = reclaim_malloc(sizeof *k + sizeof k->r[0] * 2 * (size_t)n);
    CHECK(k != NULL, "concolic: OOM recording a code-unit class");
    k->n = n;
    n = 0;
    for (lo = ub_next(b, 0, 1); lo <= 0xFFFF; lo = ub_next(b, hi, 1), n++) {
        hi = ub_next(b, lo, 0);
        k->r[2 * n] = (uint16_t)lo;
        k->r[2 * n + 1] = (uint16_t)(hi - 1);
    }
    return k;
}

static int uc_has(const UnitClass *k, uint32_t u)
{
    int a = 0, z = k->n - 1;

    while (a <= z) {
        int m = (a + z) / 2;

        if (u < k->r[2 * m]) z = m - 1;
        else if (u > k->r[2 * m + 1]) a = m + 1;
        else return 1;
    }
    return 0;
}

static UnitClass *uc_dup(const UnitClass *k)
{
    size_t sz = sizeof *k + sizeof k->r[0] * 2 * (size_t)k->n;
    UnitClass *d = reclaim_malloc(sz);

    CHECK(d != NULL, "concolic: OOM copying a code-unit class");
    memcpy(d, k, sz);
    return d;
}

/* The code units the WTF-8 bytes at `s[*i]` spell for one character (one unit, or a surrogate pair), written to
   `u`; answers how many and advances `*i` past the character. */
static int wtf8_units(const char *s, size_t n, size_t *i, uint32_t u[2])
{
    unsigned char b = (unsigned char)s[*i];
    int len = b < 0x80 ? 1 : b < 0xE0 ? 2 : b < 0xF0 ? 3 : 4, k;
    uint32_t cp = len == 1 ? b : (uint32_t)(b & (0x7F >> len));

    DCHECKF(*i + (size_t)len <= n, "a WTF-8 character starting at byte %zu runs past the %zu bytes it lies in",
            *i, n);
    for (k = 1; k < len; k++) cp = cp << 6 | ((unsigned char)s[*i + (size_t)k] & 0x3F);
    *i += (size_t)len;
    if (cp < 0x10000) { u[0] = cp; return 1; }
    cp -= 0x10000;
    u[0] = 0xD800 | cp >> 10;
    u[1] = 0xDC00 | (cp & 0x3FF);
    return 2;
}

/* Whether every code unit of the WTF-8 bytes `s` (`n` of them) lies in `k`. */
static int uc_holds_all(const UnitClass *k, const char *s, size_t n)
{
    uint32_t u[2];
    size_t i = 0;

    while (i < n) {
        int m = wtf8_units(s, n, &i, u);

        if (!uc_has(k, u[0]) || (m == 2 && !uc_has(k, u[1]))) return 0;
    }
    return 1;
}

/* The domain a String key's facets state: every value begins with the `cat_plen` bytes of its spelling the page
   wrote before its first hole, is at least `len_lo` code units long, and every unit after those bytes lies in
   `tail_class` where it is stated. Stated where those bytes are not empty; NULL otherwise. */
static const Concolic *key_domain_of(JSValueConst key)
{
    const Concolic *kc = JS_GetConcolicRecord(key);

    return kc && kc->ty == CTY_STRING && cat_is(kc) && kc->cat_plen > 0 ? kc : NULL;
}

bool concolic_key_domain_stated(JSContext *ctx, JSValueConst key)
{
    (void)ctx;
    return key_domain_of(key) != NULL;
}

/* A name lies in the domain when it is one spent on an unknown key (keyname_find: its value is that unknown's,
   so any), or when its bytes begin with the prefix, it is at least `len_lo` code units long and its units after
   the prefix lie in the tail class. */
bool concolic_key_domain_holds(JSContext *ctx, JSValueConst key, const char *s, size_t n)
{
    const Concolic *kc = key_domain_of(key);
    size_t plen;
    char buf[128], *z;
    bool spent;

    (void)ctx;
    DCHECK(kc != NULL && s != NULL, "a name was tested against the domain of a key whose facets state none");
    plen = kc->cat_plen;
    if (n >= plen && concolic_utf8_units(s, n) >= kc->len_lo &&
        (!kc->tail_class || uc_holds_all(kc->tail_class, s + plen, n - plen))) {
        char *pre = cat_prefix(kc);
        bool held = memcmp(s, pre, plen) == 0;

        free(pre);
        if (held) return true;
    }
    if (!g_keynames_n) return false;
    z = n < sizeof buf ? buf : malloc(n + 1);
    CHECK(z != NULL, "concolic: OOM spelling a name against an unknown key's domain");
    memcpy(z, s, n);
    z[n] = 0;
    spent = keyname_find(z) >= 0;
    if (z != buf) free(z);
    return spent;
}

/* §10.1.8.1 OrdinaryGet decided its miss over the domain: the key's facets state it, and the key's example, where
   the flow holds one, lies in it, since a domain this run's own world is outside would decide a miss over keys
   no world reads. */
void concolic_key_domain_missed(JSContext *ctx, JSValueConst key)
{
#if APICLIENT_DEV
    const Concolic *kc = key_domain_of(key);

    DCHECK(kc != NULL, "a read decided a miss over a key whose facets state no domain");
    APICLIENT_UNPRICED_BLOCK
    if (concolic_example_state(key) == CONCOLIC_EX_HELD) {
        JSValue ex = concolic_example(ctx, key);
        size_t n = 0, plen = kc->cat_plen;
        const char *t = JS_IsString(ex) ? JS_ToCStringLen(ctx, &n, ex) : NULL;
        char *pre = cat_prefix(kc);

        DCHECKF(t != NULL && n >= plen && memcmp(t, pre, plen) == 0 && example_units(ctx, ex) >= kc->len_lo &&
                (!kc->tail_class || uc_holds_all(kc->tail_class, t + plen, n - plen)),
                "a String key's domain does not hold its own example: prefix `%s` of %zu bytes, length "
                "bound %u, tail class %s, example %s", pre, plen, (unsigned)kc->len_lo,
                kc->tail_class ? "stated" : "none", t ? t : "(not a String)");
        free(pre);
        if (t) JS_FreeCString(ctx, t);
        JS_FreeValue(ctx, ex);
    }
#else
    (void)ctx; (void)key;
#endif
}

static JSValue key_read_derived(JSContext *ctx, JSValueConst obj, JSValueConst key);

JSValue concolic_key_read_hook(JSContext *ctx, JSValueConst obj, JSValueConst key) {
    CHECK(concolic_is(key), "the key-read hook was asked of a key that is not unknown; the engine asks it only "
                            "where the key carries JS_TAG_CONCOLIC");
    /* A String key whose leading bytes are the page's own (a concatenation's prefix before its first hole)
       names no member of a primitive whose chain holds no key so beginning: the read is the chain's miss. */
    {
        const Concolic *kc = JS_GetConcolicRecord(key);

        if (!JS_IsObject(obj) && kc->ty == CTY_STRING && cat_is(kc) && kc->cat_plen > 0) {
            char *pre = cat_prefix(kc);
            bool missed = primitive_chain_misses_prefix(ctx, obj, pre, kc->cat_plen);

            free(pre);
            if (missed) return JS_UNDEFINED;
        }
    }
    return key_read_derived(ctx, obj, key);
}

/* JSConcolicHooks.key_owner (quickjs.h states the contract): the name keyname_atom gives the key's identity,
   which key_name would spend were the example not this flow's world. Not recorded in the keyname table, since no
   slot is named by it. */
JSValue concolic_key_owner_hook(JSContext *ctx, JSValueConst key)
{
    const char *sh, *ident;
    Concolic *kc;
    JSValue ek;

    DCHECK(concolic_is(key), "a slot's owner was asked of a key that is not an unknown");
    ek = key_of_example(ctx, key);
    if (JS_IsUninitialized(ek)) return JS_UNINITIALIZED;
    JS_FreeValue(ctx, ek);
    kc = JS_GetConcolicRecord(key);
    sh = kc && kc->str_of ? kc->str_of_shape : concolic_shape_c(key);
    ident = kc && kc->str_of ? kc->str_of : concolic_ident_c(key);
    return JS_NewString(ctx, keyname_atom(ctx, key, sh ? sh : "{}", ident));
}

/* The unknown a read of `obj` at unknown `key` answers, example-free. */
static JSValue key_read_derived(JSContext *ctx, JSValueConst obj, JSValueConst key)
{
    const char *src, *root, *f[2];
    char *shape, *ident, *io, *ik;
    JSValue r;

    src = concolic_src_c(key);
    root = concolic_root_c(key);
    /* Which object was read is half the identity and half the shape: `a[x]` and `b[x]` are two reads, and two
       unknown records read with one key (`__FLAGS[k]`, `__NEXT_DATA__[k]`) must not share one shape or they
       buy one atom. An object with no name source has no identity, so the composition is absent there and
       every branch over the result keeps both arms. derived_operand_shape is the speller, twin of the
       ident_of_operand call below: such an object renders `?`, the one pair the shape rule cannot separate. */
    io = ident_of_operand(ctx, obj);
    ik = ident_of_operand(ctx, key);
    { char *os = derived_operand_shape(ctx, obj);
      shape = shape_cat(os, "[", concolic_shape_c(key) ? concolic_shape_c(key) : "{}", "]");
      free(os); }
    f[0] = io; f[1] = ik;
    ident = concolic_ident_compose("[]", f, 2);
    free(io); free(ik);
    r = concolic_derived(ctx, shape, src ? src : shape, root ? root : shape,
                         root_whose_or_unstated(root_whose_of(key)), ident, JS_UNDEFINED);
    free(shape);
    return r;
}

static JSValue type_name_mint(JSContext *ctx, JSValueConst v, int kind, JSValue example);

/* `typeof` an unknown is unknown. A concolic is a host object of a callable class (so `x.indexOf(...)` works),
   so a plain typeof would answer "function" and `typeof x === "function"` would take an arm decided by the
   solver's representation. The answer is a concolic carrying the operand's root, so the comparison after it
   forks. Its example is the operator run on the operand's example, where the operand holds one this flow has
   not contradicted: a session sending that value gets that type, and an address composed from it is sent. */
JSValue concolic_typeof_hook(JSContext *ctx, JSValueConst v) {
    JSValue example = JS_UNDEFINED;
    ConcolicExState st;

    DCHECK(concolic_is(v), "concolic_typeof_hook was asked of a value that is not unknown; the engine asks it only on "
                           "JS_TAG_CONCOLIC");
    /* An operand whose type set fixes §13.5.3.1's row is answered by the row: `typeof !x` is "boolean" in
       every world, so nothing here is unknown and nothing forks over it. */
    {
        const char *fixed = tyf_typeof_fixed(v);

        if (fixed) return JS_NewString(ctx, fixed);
    }
    st = concolic_example_state(v);
    if (st == CONCOLIC_EX_HELD || st == CONCOLIC_EX_DETERMINED) {
        JSValue ex = concolic_example(ctx, v);

        DCHECK(!concolic_is(ex), "an unknown's example is itself an unknown — concolic_example answers bytes");
        example = JS_TypeOf(ctx, ex);
        JS_FreeValue(ctx, ex);
        CHECK(!JS_IsException(example), "concolic: OOM spelling the type of an unknown's example");
    }
    return type_name_mint(ctx, v, TYPE_NAME_TYPEOF, example);
}

/* JSConcolicHooks.type_tag. */
static JSValue concolic_type_tag_hook(JSContext *ctx, JSValueConst v, JSValue text)
{
    DCHECK(concolic_is(v), "Object.prototype.toString's tag was asked over a value that is not unknown");
    return type_name_mint(ctx, v, TYPE_NAME_TAG, text);
}

/* The unknown String naming the type of `v` as `kind` does, `example` (consumed) its value over v's example or
   JS_UNDEFINED. */
static JSValue type_name_mint(JSContext *ctx, JSValueConst v, int kind, JSValue example)
{
    const char *sh, *f[1];
    char *shape, *ident;
    JSValue r;

    /* The operand's shape, not its src: every derivation off one source inherits the src, so `typeof (x+1)`
       and `typeof (x+2)` would share a shape over two identities, and the page wrote typeof of the derived
       value. */
    sh = concolic_shape_c(v);
    shape = kind == TYPE_NAME_TYPEOF ? shape_cat("typeof ", sh ? sh : "{}")
                                     : shape_cat("Object.prototype.toString.call(", sh ? sh : "{}", ")");
    f[0] = concolic_ident_c(v);
    ident = concolic_ident_compose(kind == TYPE_NAME_TYPEOF ? "typeof" : "typeTag", f, 1);
    r = concolic_derived(ctx, shape, shape, concolic_root_c(v), root_whose_of(v), ident, example);
    free(shape);
    concolic_type_state(r, CTY_STRING);
    {
        const Concolic *oc = JS_GetConcolicRecord(v);
        Concolic *rc = JS_GetConcolicRecord(r);

        if (rc) rc->is_typeof = (signed char)kind;
        if (rc) rc->typeof_types = (unsigned short)tyf_stated(oc);
        if (rc && oc->src_own == 1 && CSRC(oc)) {
            rc->typeof_of = reclaim_strdup(CSRC(oc));
            CHECK(rc->typeof_of, "concolic: OOM naming a typeof result's operand");
        }
    }
    return r;
}

/* §7.2.2 IsArray ( argument ) over an unknown is unknown, as `typeof` is: the engine's class test sees the host
   object and answers false. The answer is a boolean derived from the operand, whose example is IsArray of the
   operand's example where this flow holds one (an example is bytes, never a Proxy, so the class test is the
   whole algorithm), so a branch over it forks and its real arm is the one the reply takes. */
JSValue concolic_isarray_hook(JSContext *ctx, JSValueConst v) {
    const char *sh, *f[1];
    char *shape, *ident;
    JSValue r, example = JS_UNDEFINED;
    ConcolicExState st;
    unsigned ty;

    DCHECK(concolic_is(v), "concolic_isarray_hook was asked of a value that is not unknown; the engine asks it only on "
                           "JS_TAG_CONCOLIC");
    /* §7.2.2 step 1: an argument that is not an Object is not an Array. Where the operand's type set in this flow
       (its stated types less its type facet) holds no Object, that step answers in every world. */
    ty = cty_of_operand(v);
    if (ty && !(ty & CTY_OBJECT)) {
#if APICLIENT_DEV
        APICLIENT_UNPRICED_BLOCK
        if (concolic_example_present(v)) {
            JSValue ex = concolic_example(ctx, v);

            DCHECKF(!JS_IsObject(ex), "an unknown whose type set 0x%x holds no Object holds an Object as its "
                                      "example", ty);
            JS_FreeValue(ctx, ex);
        }
#endif
        return JS_FALSE;
    }
    /* An Array exotic object in every world answers step 2 true in every world. */
    if (((const Concolic *)JS_GetConcolicRecord(v))->is_array) {
#if APICLIENT_DEV
        APICLIENT_UNPRICED_BLOCK
        if (concolic_example_present(v)) {
            JSValue ex = concolic_example(ctx, v);

            DCHECK(JS_IsArray(ex), "an unknown stated to be an Array in every world holds a non-Array example");
            JS_FreeValue(ctx, ex);
        }
#endif
        return JS_TRUE;
    }
    st = concolic_example_state(v);
    if (st == CONCOLIC_EX_HELD || st == CONCOLIC_EX_DETERMINED) {
        JSValue ex = concolic_example(ctx, v);

        DCHECK(!concolic_is(ex), "an unknown's example is itself an unknown — concolic_example answers bytes");
        example = JS_NewBool(ctx, JS_IsArray(ex));
        JS_FreeValue(ctx, ex);
    }
    sh = concolic_shape_c(v);
    shape = shape_cat("Array.isArray(", sh ? sh : "{}", ")");
    f[0] = concolic_ident_c(v);
    ident = concolic_ident_compose("isArray", f, 1);
    r = concolic_alloc(ctx, shape, concolic_src_c(v), concolic_root_c(v), root_whose_of(v), ident, example);
    free(shape);
    concolic_true_only_of_hook(r, v, CONCOLIC_TYF_OBJECT);
    return r;
}

/* JSConcolicHooks.link_enumerates_nothing: whatever type a reply gives a JSON value, its chain is that type's intrinsics, so
   a for-in past its own keys finds none unless the page gave one of them an enumerable String key. */
static int concolic_link_enumerates_nothing(JSContext *ctx, JSValueConst link)
{
    const Concolic *c = JS_GetConcolicRecord(link);

    if (c == NULL || !c->json_link) return 0;
    for (size_t i = 0; i < COUNTOF(json_type_class); i++) {
        JSValue at = JS_GetClassProto(ctx, json_type_class[i]);
        uint32_t n = 0;

        while (n == 0 && !JS_IsNull(at)) {
            JSPropertyEnum *tab = NULL;
            JSValue up;

            if (JS_IsProxy(at) || concolic_is(at)) { n = 1; break; }   /* the page set it: its keys are not listed here */
            CHECK(JS_GetOwnPropertyNames(ctx, &tab, &n, at, JS_GPN_STRING_MASK | JS_GPN_ENUM_ONLY) >= 0,
                  "concolic: OOM listing an intrinsic prototype's keys");
            JS_FreePropertyEnum(ctx, tab, n);
            up = JS_GetPrototype(ctx, at);
            JS_FreeValue(ctx, at);
            at = up;
        }
        JS_FreeValue(ctx, at);
        if (n > 0) return 0;
    }
    return 1;
}

/* JSConcolicHooks.member_never_callable: a JSON value's own members are JSON values and never callable, so where
   no slot the page wrote holds `key` and every type's intrinsic chain answers it with a data value that is not
   callable, IsCallable(Get(v, key)) is false whatever the reply sends. An accessor or a Proxy on a chain is the
   page's code, and answers 0. */
static int concolic_has_own_slot(JSContext *ctx, JSValueConst obj, JSAtom atom);
static int concolic_member_never_callable(JSContext *ctx, JSValueConst v, JSAtom key) {
    Concolic *c = JS_GetConcolicRecord(v);
    size_t i;

    if (!c || !c->json_value || concolic_has_own_slot(ctx, v, key))
        return 0;
    for (i = 0; i < sizeof json_type_class / sizeof json_type_class[0]; i++) {
        JSValue proto = JS_GetClassProto(ctx, json_type_class[i]), x;
        int held = example_member(ctx, proto, key, &x), callable = held && JS_IsFunction(ctx, x);

        JS_FreeValue(ctx, proto);
        JS_FreeValue(ctx, x);
        if (!held || callable)
            return 0;
    }
    return 1;
}

/* JSConcolicHooks.member_get_never_throws: ECMAScript §10.4.6.8 [[Get]] of a module namespace answers a String
   key its exports do not list with undefined, and one they list with a namespace or with its binding's value,
   whose only throw is a binding not yet initialized or an environment not yet made. ContinueDynamicImport hands
   the namespace over only once Evaluate's promise fulfilled, when every module of the graph has run its body
   (so has an environment and has initialized every top-level binding), so no such read throws. A Symbol key is
   OrdinaryGet over the namespace's own properties, which are data properties. */
static int concolic_member_get_never_throws(JSContext *ctx, JSValueConst v, JSAtom key) {
    Concolic *c = JS_GetConcolicRecord(v);

    (void)ctx; (void)key;
    return c && c->module_namespace;
}

/* JSConcolicHooks.import_namespace: ECMAScript §13.3.10.3 ContinueDynamicImport's GetModuleNamespace(module) for
   an import() of the unknown `specifier`, derived from it as the operation "import". */
static JSValue concolic_import_namespace(JSContext *ctx, JSValueConst specifier) {
    JSValue r = concolic_builtin_hook(ctx, specifier, "import", JS_UNDEFINED);
    Concolic *c = JS_GetConcolicRecord(r);

    DCHECK(c != NULL, "an import() namespace was asked of a specifier that is not unknown, or its derivation "
                      "answered a value that is not one");
    if (!c) return r;
    concolic_type_state(r, CTY_OBJECT);   /* §10.4.6: an exotic object, never callable */
    c->module_namespace = 1;
    return r;
}

void concolic_mark_json_value(JSValueConst v) {
    Concolic *c = JS_GetConcolicRecord(v);

    DCHECK(c != NULL, "a value was marked as ParseJSON's that is not a concolic — the reply readers mark what "
                      "their own mint returned, and a pin or a candidate answers bytes, which they do not mark");
    if (c) c->json_value = 1;
}

bool concolic_is_json_value(JSValueConst v) {
    const Concolic *c = JS_GetConcolicRecord(v);

    return c != NULL && c->json_value != 0;
}

/* §7.3.12 HasProperty ( O, P ) over an example, by §10.1.7.1 OrdinaryHasProperty's walk of own slots, which runs
   none of the page's code: 1 with *has set, or 0 where a link is a Proxy, whose `has` trap is the page's. */
static int example_has(JSContext *ctx, JSValueConst ex, JSAtom atom, int *has)
{
    JSValue o = JS_DupValue(ctx, ex), ev, proto;
    int flags;

    *has = 0;
    while (JS_IsObject(o)) {
        if (JS_IsProxy(o)) { JS_FreeValue(ctx, o); return 0; }
        if (example_slot(ctx, o, atom, &ev, &flags)) {
            JS_FreeValue(ctx, ev);
            JS_FreeValue(ctx, o);
            *has = 1;
            return 1;
        }
        proto = JS_GetPrototype(ctx, o);
        JS_FreeValue(ctx, o);
        o = proto;
    }
    CHECK(!JS_IsException(o), "concolic: an example's prototype could not be read");
    return 1;
}

JSValue concolic_has_property_hook(JSContext *ctx, JSValueConst obj, JSValueConst key) {
    JSValueConst ops[2] = { obj, key };
    JSValue example = JS_UNDEFINED;
    ConcolicExState st;

    CHECK(concolic_is(obj), "the `in` hook was asked of an object that is not unknown; the engine asks it only of "
                            "a value carrying JS_TAG_CONCOLIC");
    /* §10.1.7.1 OrdinaryHasProperty steps 1-2: a slot the record holds (a member this flow wrote, or one it
       materialised) is found by [[GetOwnProperty]] in this flow's world, so the answer is true, not a question. */
    if (!concolic_is(key)) {
        JSAtom a = JS_ValueToAtom(ctx, key);
        int held;

        CHECK(a != JS_ATOM_NULL, "concolic: OOM naming an `in` key");
        held = concolic_has_own_slot(ctx, obj, a);
        JS_FreeAtom(ctx, a);
        if (held) return JS_TRUE;
    }
    st = concolic_example_state(obj);
    if (st == CONCOLIC_EX_HELD || st == CONCOLIC_EX_DETERMINED) {
        JSValue ex = concolic_example(ctx, obj);
        JSValue kx = concolic_is(key) ? concolic_example(ctx, key) : JS_DupValue(ctx, key);
        int has;

        /* `in` over an example that is not an Object throws, and a key with no bytes names no member. */
        if (JS_IsObject(ex) && (!concolic_is(key) || concolic_example_present(key)) && example_operable(kx)) {
            JSAtom a = JS_ValueToAtom(ctx, kx);

            CHECK(a != JS_ATOM_NULL, "concolic: OOM naming an `in` key's example");
            if (example_has(ctx, ex, a, &has)) example = JS_NewBool(ctx, has);
            JS_FreeAtom(ctx, a);
        }
        JS_FreeValue(ctx, kx);
        JS_FreeValue(ctx, ex);
    }
    return concolic_new_derived(ctx, "in", ops, 2, example);
}

/* Whether `target` is `ex` or on its chain, by the walk §7.3.21 step 6 runs, over an example, which runs none of
   the page's code: 1 with *holds set, or 0 where a link is a Proxy, whose [[GetPrototypeOf]] is the page's. */
static int example_chain_holds(JSContext *ctx, JSValueConst ex, JSValueConst target, int *holds)
{
    JSValue o = JS_DupValue(ctx, ex), proto;

    *holds = 0;
    while (JS_IsObject(o)) {
        if (JS_IsProxy(o)) { JS_FreeValue(ctx, o); return 0; }
        if (JS_VALUE_GET_PTR(o) == JS_VALUE_GET_PTR(target)) { JS_FreeValue(ctx, o); *holds = 1; return 1; }
        proto = JS_GetPrototype(ctx, o);
        JS_FreeValue(ctx, o);
        o = proto;
    }
    CHECK(!JS_IsException(o), "concolic: an example's prototype could not be read");
    return 1;
}

JSValue concolic_chain_holds_hook(JSContext *ctx, JSValueConst link, JSValueConst target) {
    JSValueConst ops[2] = { link, target };
    JSValue example = JS_UNDEFINED, r;
    ConcolicExState st;

    if (!concolic_is(link)) return JS_UNINITIALIZED;
    DCHECK(JS_IsObject(target), "a prototype chain was asked whether it holds something that is not an Object — "
                                "§7.3.21 step 5 and §20.1.3.3 step 2 each make the target an Object first");
    st = concolic_example_state(link);
    if (!concolic_is(target) && (st == CONCOLIC_EX_HELD || st == CONCOLIC_EX_DETERMINED)) {
        JSValue ex = concolic_example(ctx, link);
        int holds;

        /* A null link ends the walk (step 6.b); a primitive example is no link [[GetPrototypeOf]] answers. */
        if (JS_IsNull(ex)) example = JS_FALSE;
        else if (JS_IsObject(ex) && example_chain_holds(ctx, ex, target, &holds)) example = JS_NewBool(ctx, holds);
        JS_FreeValue(ctx, ex);
    }
    r = concolic_new_derived(ctx, "[[GetPrototypeOf]] chain holds", ops, 2, example);
    concolic_type_state(r, CTY_BOOLEAN);   /* §7.3.21 and §20.1.3.3 each return a Boolean */
    return r;
}

/* ── The record's own surface ────────────────────────────────────────────────────────────────────────────────
 * [[Get]] and [[HasProperty]] are handed a name the page wrote, so a derived unknown is the true answer
 * (`if (blk.props.pageProps.user)` forks toward the logged-in arm). §10.1.11 [[OwnPropertyKeys]] ( ) asks with
 * no name, so the own surface is the example's, the record the server sent this visitor; any other key would
 * be a fabricated field.
 * [[GetOwnProperty]] is installed beside it because every consumer needs both: §7.3.23
 * EnumerableOwnProperties ( obj, kind ) (Object.keys, for-in), §7.3.25 CopyDataProperties ( target, source,
 * excludedItems ) and §20.1.2.1 Object.assign ( target, ...sources ) take the keys, then test [[Enumerable]].
 * The value is the one [[Get]] answers, never the example's bytes, or `Object.getOwnPropertyDescriptor` would
 * concretize a loaded `features.admin:false`. §6.1.7.3 Invariants of the Essential Internal Methods sets the
 * attributes: a data property whose value may differ over time must be [[Writable]] or [[Configurable]], and
 * each read mints afresh, so both are set; only [[Enumerable]] comes from the example. A concolic has no Proxy
 * handler; it maintains §6.1.7.3 directly, as required of implementation-provided exotic objects. */

/* Whether `obj` carries a real own slot for `atom`, the ordinary layer under this class's own surface:
   JS_GetOwnSlotDesc reads storage and never this class's hook, which answers for an example member too. Runs
   in every build: the unknown-member materialisation and the disjointness assert both ask it. */
static int concolic_has_own_slot(JSContext *ctx, JSValueConst obj, JSAtom atom)
{
    JSPropertyDescriptor d;
    int r = JS_GetOwnSlotDesc(ctx, &d, obj, atom);

    DCHECK(r >= 0, "a slot read on a concolic record threw — a shape lookup has no completion but OOM");
    if (r > 0) { JS_FreeValue(ctx, d.value); JS_FreeValue(ctx, d.getter); JS_FreeValue(ctx, d.setter); }
    return r > 0;
}

/* §10.1.5 [[GetOwnProperty]] ( propertyKey ) over the record, reached only after QuickJS's ordinary lookup
   found no slot, so a member the flow has materialised (see the define below) never arrives here. */
static int concolic_exotic_get_own(JSContext *ctx, JSPropertyDescriptor *desc, JSValueConst obj, JSAtom atom)
{
    Concolic *c = JS_GetConcolicRecord(obj);
    JSValue ex, ev;
    int eflags;

    if (!c || !record_example(ctx, c, &ex))
        return 0;
    if (!example_slot(ctx, ex, atom, &ev, &eflags)) {
        JS_FreeValue(ctx, ex);
        return 0;
    }
    if (!desc) {
        JS_FreeValue(ctx, ev);
        JS_FreeValue(ctx, ex);
        return 1;
    }
    /* The example's own bytes are not the answer: they ride the derivation as its example. An accessor member
       has no value (example_slot) and is still reported as a data property, since what the getter would
       compute is unknown. */
    JS_FreeValue(ctx, ev);
    /* The attributes are the example's own: a String's members are fixed (§10.4.3.5 step 10, §10.4.3.4 step 8)
       and an Array's `length` is writable and neither enumerable nor configurable (§10.4.2), and the define below
       refuses or applies a write by them. An accessor is reported writable, since what its setter does is
       unknown, with its own enumerability and configurability. */
    desc->flags = (eflags & (JS_PROP_ENUMERABLE | JS_PROP_CONFIGURABLE))
                  | ((eflags & JS_PROP_GETSET) ? JS_PROP_WRITABLE : (eflags & JS_PROP_WRITABLE));
    JS_FreeValue(ctx, ex);
    desc->getter = JS_UNDEFINED;
    desc->setter = JS_UNDEFINED;
    desc->value = concolic_exotic_get(ctx, obj, atom, obj);
    return 1;
}

/* The enumeration's question, minted once (concolic.h says why the fork cannot live at the internal method).
   The identity is the record's own under §10.1.11's name, so two consumers asking about one record ask one
   question. A record this engine cannot spell composes no identity, and the internal method says so at its
   own site. */
static JSValue own_keys_pred(JSContext *ctx, const Concolic *c)
{
    const char *f[1];
    char *ident;

    f[0] = c->ident;
    ident = concolic_ident_compose("[[OwnPropertyKeys]]", f, 1);
    if (!ident)
        return JS_UNINITIALIZED;
    /* Not a source read (concolic_alloc, never concolic_derived): a boolean about the record. */
    {
        JSValue r = concolic_alloc(ctx, "{cmp}", NULL, NULL, 0u, ident, JS_UNDEFINED);
        concolic_type_state(r, CTY_BOOLEAN);
        return r;
    }
}

/* Whether the record's type set in this flow decides its own keys to be none. ECMAScript §20.1.2.19 Object.keys
   ( obj ) reaches [[OwnPropertyKeys]] only past ToObject, which throws for undefined and null, and the wrapper it
   makes of a Boolean, Number, BigInt or Symbol is an ordinary object with no own property (§20.3.4 Properties of
   Boolean Instances and its three siblings). A String's wrapper lists its indices, so only a set holding neither
   an Object nor a String is answered. */
static int own_keys_typed_empty(JSValueConst record)
{
    unsigned ty = cty_of_operand(record);

    return ty && !(ty & (CTY_OBJECT | CTY_STRING));
}

JSValue concolic_own_keys_pred(JSContext *ctx, JSValueConst record)
{
    Concolic *c = JS_GetConcolicRecord(record);

    CHECK(c, "the own-keys hook was asked of a record that is not unknown; the engine asks it only of a value "
             "carrying JS_TAG_CONCOLIC");
    /* No question for a record with an example (its key set is the example's, answered by the internal method
       below) or one whose type set leaves it none. Only an example-free record that may be an Object or a
       String has an unknown key set; the condition matches the method's so the asker and the reader agree. */
    if (record_example_held(c) || own_keys_typed_empty(record))
        return JS_UNINITIALIZED;
    return own_keys_pred(ctx, c);
}

/* The name of the record's n-th unknown own member (see concolic.h). The identity and display come from
   concolic_new_derived and the conversion to a property key is the engine's JS_ValueToAtom, where §7.1.21
   ToPropertyKey ( arg )'s answer for an unknown key lives (its shape, through .key_name); composing the string
   here would copy both rules. `#n`, not `>n`: the engine spells the per-position question
   `[[OwnPropertyKeys]]>n`, and what the member is called is a different question about the same position.
   A candidate run may answer a String here (concolic_derived substitutes the payload), and a member named by
   the payload is what the re-fire is for; JS_ValueToAtom takes either. */
static JSAtom own_member_atom(JSContext *ctx, JSValueConst record, int n)
{
    char op[40];
    JSValue key;
    JSAtom atom;
    int w = snprintf(op, sizeof op, "[[OwnPropertyKeys]]#%d", n);

    CHECK(w > 0 && (size_t)w < sizeof op,
          "concolic: an unknown member's name did not fit its operation buffer — a truncated one names two "
          "positions with one string, so the record would hold one member where the flow decided two");
    key = concolic_new_derived(ctx, op, &record, 1, JS_UNDEFINED);
    /* Asserted, not branched past: both callers establish that `record` is this class's value, and
       concolic_new_derived answers JS_UNINITIALIZED only when no operand is unknown. */
    DCHECK(!JS_IsUninitialized(key),
           "an unknown member was named over a value this class does not hold — the callers are the "
           "enumeration's own-member chain and its own arm-1 assertion, both of which run only for a record "
           "whose own-key-set predicate this file minted");
    atom = JS_ValueToAtom(ctx, key);
    JS_FreeValue(ctx, key);
    return atom;
}

int concolic_own_key_mint(JSContext *ctx, JSValueConst record, int n)
{
    Concolic *c = JS_GetConcolicRecord(record);
    JSAtom atom;
    JSValue val;
    int r;

    if (!c)
        return 0;
    /* The same condition as concolic_own_keys_pred, written the same way: a record with an example has an
       observed key set, so no question was minted for the caller to stand on. */
    DCHECK(!record_example_held(c),
           "a record whose example holds its key set was asked to materialise an UNKNOWN member — its key set "
           "is an observation about the payload this visitor was served, so the caller forked over a question "
           "concolic_own_keys_pred never minted");
    DCHECK(!own_keys_typed_empty(record),
           "a record whose type set leaves it no own key (no Object, no String) was asked to materialise an "
           "UNKNOWN member, over a question concolic_own_keys_pred does not mint for it");
    DCHECK(n >= 0, "an unknown member was asked for at a negative position — the chain's cursor is a count");
    atom = own_member_atom(ctx, record, n);
    if (atom == JS_ATOM_NULL)
        return -1;
    /* Already materialised is the ordinary case: the name is a function of the record and `n`, so a second
       enumeration in this flow replays the same arms to the same member. Re-defining it would replace a value
       the page may have written since, and a frozen record would refuse it.
       Named residual. Not covered: a [[Delete]] of a materialised member (configurable, per §6.1.7.3) is undone
       by the next enumeration in the same flow, because the chain replays its recorded answers from position 0.
       Next diff: a per-flow count of this record's unknown members already performed, so the chain resumes past
       them; it must live where the COW delta already carries state, since this class keeps no delta-captured C
       state (nothing here calls cow_capture_host_record). How its absence shows: `for (k in x) delete x[k]`
       followed by a second enumeration lists the deleted member again, and `k in x` answers true. */
    if (concolic_has_own_slot(ctx, record, atom)) {
        JS_FreeAtom(ctx, atom);
        return 1;
    }
    /* The member's value is the one a read of that name answers, through the same entry: `for (k in r) r[k]`
       and a later `r[<that name>]` are one value, and a candidate substituted for the member reaches both. */
    val = concolic_exotic_get(ctx, record, atom, record);
    /* JS_PROP_NO_EXOTIC because this is the class's own materialisation, which must not ask this class what it
       reports about a member it is making. The attributes are those concolic_exotic_get_own reports, as §6.1.7.3
       Invariants of the Essential Internal Methods requires of a data property that "may return different
       values over time".
       JS_PROP_MATERIALIZE because the member is not added here, only named: in the world this flow decided, the
       record held it from the start. ECMAScript §7.3.15 SetIntegrityLevel ( obj, level ) runs
       obj.[[PreventExtensions]]() at step 1 and obj.[[OwnPropertyKeys]]() at step 3, so `Object.freeze(r)`
       enumerates a record that is already non-extensible, and its members must be named for steps 4-5 to fix. */
    r = JS_DefinePropertyValue(ctx, record, atom, val, JS_PROP_C_W_E | JS_PROP_NO_EXOTIC | JS_PROP_MATERIALIZE);
    JS_FreeAtom(ctx, atom);
    if (r < 0)
        return -1;
    DCHECK(r == 1,
           "materialising an unknown member was refused on a record that did not already hold it — "
           "JS_PROP_MATERIALIZE answers [[Extensible]], and no other refusal applies to a name the record lacks");
    return 1;
}

/* §10.1.11 [[OwnPropertyKeys]] ( ) over the record. QuickJS merges this list with the object's ordinary keys and
   dedups neither, so the two must be disjoint (§6.1.7.3 Invariants of the Essential Internal Methods: "The
   returned List must not contain any duplicate entries"). The define below maintains that by taking a member
   out of the example as it materialises it, and the tail asserts it. */
static int concolic_exotic_own_names(JSContext *ctx, JSPropertyEnum **ptab, uint32_t *plen, JSValueConst obj)
{
    Concolic *c = JS_GetConcolicRecord(obj);
    JSPropertyEnum *tab = NULL;
    JSValue ex;
    uint32_t n = 0;
    int held;

    *ptab = NULL;
    *plen = 0;
    if (!c)
        return 0;
    held = record_example(ctx, c, &ex);
    if (!held && own_keys_typed_empty(obj))
        return 0;   /* the type set decides it in every world: a primitive's wrapper holds no own property */
    if (!held) {
        /* No example is not an empty record: answering the empty List as a fact would decide
           `Object.keys(x).length === 0` for a record the run never saw. So it is answered as the flow's own arm.
           The question (`concolic_own_keys_pred`) is asked by the consumer, which has a resume point to fork at;
           this internal method, reached from a C activation, reads the recorded answer back: concretize on the
           decision. It hands over the value and never rebuilds the key, whose format lives in one file
           (decide.h's decide_value_arm). */
        JSValue pred = own_keys_pred(ctx, c);
        int arm = decide_value_arm(pred);

        JS_FreeValue(ctx, pred);
        if (arm == 0)
            return 0;   /* this flow's decided world: the record holds no own member this run can name */
        if (arm == 1) {
            /* The arm where the record holds members also answers the empty exotic list: there is no example,
               and the members the flow decided on are ordinary slots by now (concolic_own_key_mint), already
               listed by QuickJS's key walk; listing them again would duplicate them. Not asserted: on correct
               runs `delete x[k]` can leave the record with none while this arm stands, and naming member 0
               would mint a derivation at the site where an @S delivery is recorded. The engine's own chain
               asserts the arm at every position. */
            return 0;
        } else {
            /* -1: this flow has not been asked, a fact about the consumer: whatever reached this internal
               method did not first fork on the record's key set (the engine's own-keys step machine does,
               through JSConcolicHooks.own_keys_pred). `c->ident` says which of two states this is, read the
               way own_keys_pred reads it. (i) Named: the question would have been minted, so a consumer
               reached here without the step machine and must be routed onto it. (ii) Unnamed: the seam
               correctly declined to fork a question with no key, so the arm is absent by construction; what is
               missing is a name source for the record's class (literal_ident's named residual). */
            if (!c->ident) {
                /* (ii) The record cannot be spelled: no predicate, nothing for the seam to fork. */
                DFAILF("an unknown with NO EXAMPLE was asked to enumerate itself and THIS ENGINE CANNOT SPELL "
                       "THE RECORD (its identity is absent), so concolic_own_keys_pred minted no predicate and "
                       "the own-keys seam correctly declined to fork a question with no key. The empty List "
                       "would state that the record holds nothing, which is a fact this run never observed. "
                       "THIS IS NOT A ROUTING GAP and a second fork would not reach it: what is missing is the "
                       "NAME, which is literal_ident's named residual — a page-created object is named by its "
                       "creation site (quickjs already composes one at JS_OrphanHash) PLUS the creating flow's "
                       "own count of prior creations at that site, since one `{}` in a loop is one site and a "
                       "thousand objects. Build BOTH halves: the site alone names three iterations of one loop "
                       "as one object and LOSES arms. This record reads shape=%s root=%s",
                       c->shape ? c->shape : "(none)", c->root ? c->root : "(none)");
            } else {
                /* (i) The record is named, so the question was never asked; a fact about the consumer. */
                DFAILF("an unknown with NO EXAMPLE was asked to enumerate itself and this flow holds no ARM "
                       "for its enumeration, THOUGH THE RECORD IS NAMED (%s) — so concolic_own_keys_pred "
                       "would have minted the predicate, and whatever reached this internal method did so "
                       "without asking it. The fork is NOT missing and a second one must not be built: "
                       "step_ownkeys_run asks JSConcolicHooks.own_keys_pred, forks the boolean through the "
                       "step driver, runs the unknown-member chain on the true arm and only then issues "
                       "request 11. ROUTE THE CONSUMER ONTO IT — AND DERIVE WHICH ONE RATHER THAN READING A "
                       "LIST, because an earlier form of this message listed the two routes step_request_check "
                       "names and was short by a whole SHAPE. THE PROPERTY, WHICH DOES NOT ROT AS THE ENGINE "
                       "GAINS CONSUMERS: the seam asks its question about the object THE CONSUMER NAMED, and "
                       "the keyed entry walks `fwd ? gp_fwd : gp_obj` — so this line is reached with no arm "
                       "exactly when the object FINALLY WALKED is not the object a step_ownkeys_run call was "
                       "handed. That has two shapes and a list of REQUESTERS can only express one. (1) The "
                       "request was issued elsewhere, so step_request_check never judged it: "
                       "PerformPromiseAllKeyed step 1 asks under its own step code, and the proxy invariant "
                       "driver asks from JS_CallInternal under no step code at all. (2) The request PASSED "
                       "step_request_check and its OPERAND was replaced afterwards — which no strengthening "
                       "of that assert can ever reach, because the request did come from this wrapper and "
                       "only the object changed. ECMAScript §10.5.11 \"[[OwnPropertyKeys]] ( )\" holds one "
                       "of each, and only its step 11, \"Let targetKeys be ? target.[[OwnPropertyKeys]]()\", "
                       "was named here. ITS STEP 6 IS THE OTHER SHAPE AND IS WHY THIS CRASH MEETS ORDINARY "
                       "PAGES: \"If trap is undefined, then Return ? target.[[OwnPropertyKeys]]()\" is "
                       "performed INLINE as gp_fwd over a trapless proxy's target, so a page that wraps an "
                       "unknown in `new Proxy(x, {})` and enumerates it lands here with the seam having "
                       "asked its question about the PROXY. SO RUN BOTH GREPS AND NEVER "
                       "ONE: `git grep -n 'gp_op = GP_OWNKEYS' -- engine/qjs` names every REQUESTER, "
                       "`git grep -n 'gp_fwd =' -- engine/qjs` names every SUBSTITUTION, and the "
                       "requester grep alone is what missed shape (2)",
                       c->ident);
            }
        }
        return 0;
    }
    if (JS_IsString(ex)) {
        /* §10.4.3.3 [[OwnPropertyKeys]] ( ) over a String example: step 5, "For each integer i such that
           0 ≤ i < length, in ascending order", then the other own string keys, of which a String has one,
           `length`. The empty List would be false for a non-empty string. No ordinary slot can collide: the
           define below refuses every member of a String example (§10.4.3.5 makes them non-configurable), and
           the tail assertion checks it on every walk. */
        int64_t units = string_example_units(ctx, ex), k;

        n = (uint32_t)(units + 1);
        tab = js_malloc(ctx, (size_t)n * sizeof *tab);
        CHECK(tab != NULL, "concolic: OOM enumerating the own members of a String example");
        for (k = 0; k < units; k++) {
            tab[k].atom = JS_NewAtomUInt32(ctx, (uint32_t)k);
            CHECK(tab[k].atom != JS_ATOM_NULL, "concolic: OOM naming a String example's index member");
            tab[k].is_enumerable = 1;      /* §10.4.3.5 step 10 */
        }
        tab[units].atom = JS_NewAtom(ctx, "length");
        CHECK(tab[units].atom != JS_ATOM_NULL, "concolic: OOM naming a String example's `length`");
        tab[units].is_enumerable = 0;      /* §10.4.3.4 step 8 */
        goto have_keys;
    }
    if (!JS_IsObject(ex))
        return 0;   /* a number/boolean/bigint/null record has no own keys — `Object.keys(5)` is [] */
    DCHECK(!JS_IsProxy(ex),
           "a concolic's example is a Proxy — enumerating it is that Proxy's `ownKeys` trap, which is the "
           "page's code, and an internal method reached from C has no flow base to run one on");
    if (JS_GetOwnPropertyNames(ctx, &tab, &n, ex, JS_GPN_STRING_MASK | JS_GPN_SYMBOL_MASK) < 0) {
        JS_FreeValue(ctx, ex);
        return -1;
    }
have_keys:
    JS_FreeValue(ctx, ex);
#if APICLIENT_DEV
    {
    uint32_t i;
    for (i = 0; i < n; i++)
        DCHECK(!concolic_has_own_slot(ctx, obj, tab[i].atom),
               "a member is BOTH an own slot of the unknown and a member of its example — quickjs appends this "
               "list to the object's ordinary keys and dedups neither, so the key would be enumerated twice "
               "and §6.1.7.3 Invariants of the Essential Internal Methods' rule for [[OwnPropertyKeys]] "
               "broken; the define that materialised it did not take it out of the example");
    }
#endif
    *ptab = tab;
    *plen = n;
    return 0;
}

/* Whether `atom` is `length`. */
static int atom_is_length(JSContext *ctx, JSAtom atom)
{
    JSAtom length = JS_NewAtom(ctx, "length");
    int is;

    CHECK(length != JS_ATOM_NULL, "concolic: OOM naming `length`");
    is = atom == length;
    JS_FreeAtom(ctx, length);
    return is;
}

/* An Array example's own `length`: its value into *len and whether it is writable. The record never holds a
   `length` slot of its own (the define below keeps it on the example), so the example's is the record's. */
static int array_example_length(JSContext *ctx, JSValueConst ex, uint32_t *len)
{
    JSAtom length = JS_NewAtom(ctx, "length");
    JSValue v;
    int flags, held;

    CHECK(length != JS_ATOM_NULL, "concolic: OOM naming `length`");
    held = example_slot(ctx, ex, length, &v, &flags);
    JS_FreeAtom(ctx, length);
    DCHECK(held && JS_IsNumber(v), "an Array example holds no Number `length` of its own (§10.4.2)");
    CHECK(JS_ToUint32(ctx, len, v) == 0, "concolic: an Array example's `length` did not convert");
    JS_FreeValue(ctx, v);
    return (flags & JS_PROP_WRITABLE) != 0;
}

/* Writes `len` to the Array example's `length` through the example's own §10.4.2.4 ArraySetLength, with
   [[Writable]] false where `freeze`. Every index member left on the example is configurable, because any define
   of one moves it onto the record, so the example's walk deletes all it reaches and the write succeeds. */
static void array_example_length_put(JSContext *ctx, JSValueConst ex, uint32_t len, int freeze)
{
    JSAtom length = JS_NewAtom(ctx, "length");
    int r;

    CHECK(length != JS_ATOM_NULL, "concolic: OOM naming `length`");
    r = JS_DefineProperty(ctx, ex, length, JS_NewUint32(ctx, len), JS_UNDEFINED, JS_UNDEFINED,
                          JS_PROP_HAS_VALUE | (freeze ? JS_PROP_HAS_WRITABLE : 0));
    JS_FreeAtom(ctx, length);
    DCHECK(r == 1, "an Array example refused a `length` write the record's own steps had validated — an index "
                   "member left on the example is non-configurable, which only a define that did not move it "
                   "onto the record can make it");
}

/* ECMAScript §10.4.2.4 ArraySetLength ( array, propertyDesc ) over a record whose example is an Array: the
   array's index members are the example's and the ones the flow materialised onto the record, and its `length`
   is the example's. `flags` is the caller's descriptor and throw rule. */
static int array_set_length_over_record(JSContext *ctx, JSValueConst obj, JSValueConst ex, JSValueConst val,
                                        JSValueConst getter, JSValueConst setter, int flags)
{
    JSAtom length = JS_NewAtom(ctx, "length");
    JSPropertyEnum *tab;
    uint32_t new_len, old_len, n, i, idx, stop = 0;
    double number_len;
    int r, new_writable, has_stop = 0;

    CHECK(length != JS_ATOM_NULL, "concolic: OOM naming `length`");
    /* Step 1: no [[Value]], so OrdinaryDefineOwnProperty over the example's own `length`. */
    if (!(flags & JS_PROP_HAS_VALUE)) {
        r = JS_DefineProperty(ctx, ex, length, JS_UNDEFINED, getter, setter, flags);
        JS_FreeAtom(ctx, length);
        return r;
    }
    JS_FreeAtom(ctx, length);
    /* Steps 3-5 coerce V twice, which for an Object is the page's valueOf; the keyed write routes that case
       through the interpreter's ArraySetLength sequence (arr_len_write_needs_toprim), which arrives here with
       the validated number. A primitive's conversions run no page code. */
    DCHECK(!JS_IsObject(val), "a length write with an Object value reached the record's ArraySetLength — route it "
                              "through CONT_ARRAY_LEN, as arr_len_write_needs_toprim does for the keyed write");
    if (JS_ToUint32(ctx, &new_len, val) < 0 || JS_ToFloat64(ctx, &number_len, val) < 0)
        return -1;
    if (number_len != (double)new_len) {
        JS_ThrowRangeError(ctx, "invalid array length");
        return -1;
    }
    /* Steps 7-12: the new length at or past the old one deletes nothing. */
    if (!array_example_length(ctx, ex, &old_len)) {
        /* Step 13 refuses a shrink; a write at or past the old length is the example's own define, which
           refuses a change of a non-writable value and accepts a restatement. */
        if (new_len < old_len)
            return JS_RefuseOrThrowTypeError(ctx, flags, "array length is not writable");
    }
    if (new_len >= old_len) {
        length = JS_NewAtom(ctx, "length");
        CHECK(length != JS_ATOM_NULL, "concolic: OOM naming `length`");
        r = JS_DefineProperty(ctx, ex, length, JS_NewUint32(ctx, new_len), JS_UNDEFINED, JS_UNDEFINED, flags);
        if (r > 0)
            example_note_written(ctx, ex, length, JS_TRUE);
        JS_FreeAtom(ctx, length);
        return r;
    }
    /* Step 16's OrdinaryDefineOwnProperty over a writable, non-enumerable, non-configurable `length` refuses only
       by §10.1.6.3 ValidateAndApplyPropertyDescriptor steps 5.a and 5.b. */
    if (((flags & JS_PROP_HAS_CONFIGURABLE) && (flags & JS_PROP_CONFIGURABLE)) ||
        ((flags & JS_PROP_HAS_ENUMERABLE) && (flags & JS_PROP_ENUMERABLE)))
        return JS_RefuseOrThrowTypeError(ctx, flags, "property is not configurable");
    /* Steps 14-15. */
    new_writable = !((flags & JS_PROP_HAS_WRITABLE) && !(flags & JS_PROP_WRITABLE));
    /* Step 18 deletes in descending index order and stops at the first member it cannot delete. The example's
       index members are all configurable (array_example_length_put says why), so that member is the highest
       non-configurable index slot of the record at or past the new length. */
    if (JS_GetOwnPropertyNames(ctx, &tab, &n, obj, JS_GPN_STRING_MASK | JS_GPN_NO_EXOTIC) < 0)
        return -1;
    for (i = 0; i < n; i++) {
        JSPropertyDescriptor d;

        if (!JS_AtomIsIndex(ctx, &idx, tab[i].atom) || idx < new_len)
            continue;
        r = JS_GetOwnSlotDesc(ctx, &d, obj, tab[i].atom);
        DCHECK(r > 0, "a key the record's own key walk listed holds no slot of the record");
        JS_FreeValue(ctx, d.value); JS_FreeValue(ctx, d.getter); JS_FreeValue(ctx, d.setter);
        if (!(d.flags & JS_PROP_CONFIGURABLE) && (!has_stop || idx > stop)) {
            stop = idx;
            has_stop = 1;
        }
    }
    for (i = 0; i < n; i++) {
        if (!JS_AtomIsIndex(ctx, &idx, tab[i].atom) || idx < new_len || (has_stop && idx <= stop))
            continue;
        r = JS_DeleteProperty(ctx, obj, tab[i].atom, 0);
        DCHECK(r == 1, "a configurable index slot of the record above the deletion walk's stop refused its "
                       "[[Delete]] — an own slot's OrdinaryDelete refuses only a non-configurable one");
    }
    JS_FreePropertyEnum(ctx, tab, n);
    /* Step 18.b sets the length one past the member that stayed; step 19 clears [[Writable]] after the walk. */
    array_example_length_put(ctx, ex, has_stop ? stop + 1 : new_len, !new_writable);
    length = JS_NewAtom(ctx, "length");
    CHECK(length != JS_ATOM_NULL, "concolic: OOM naming `length`");
    example_note_written(ctx, ex, length, JS_TRUE);
    JS_FreeAtom(ctx, length);
    return has_stop ? JS_RefuseOrThrowTypeError(ctx, flags, "array element is not configurable") : 1;
}

/* ECMAScript §10.4.2.1 [[DefineOwnProperty]] ( propertyKey, propertyDesc ) step 2 for an index member neither the
   record nor its Array example holds: a define at or past the length raises it, and is refused where the
   length is not writable. Any other member the record does not hold is an ordinary define onto the record. */
static int define_absent_member(JSContext *ctx, const Concolic *c, JSValueConst obj, JSAtom prop, JSValueConst val,
                                JSValueConst getter, JSValueConst setter, int flags)
{
    JSValue ex;
    uint32_t idx, len;
    int writable, r;

    if (!c || !record_example(ctx, c, &ex))
        return JS_DefineProperty(ctx, obj, prop, val, getter, setter, flags | JS_PROP_NO_EXOTIC);
    if (!JS_IsArray(ex) || !JS_AtomIsIndex(ctx, &idx, prop)) {
        JS_FreeValue(ctx, ex);
        return JS_DefineProperty(ctx, obj, prop, val, getter, setter, flags | JS_PROP_NO_EXOTIC);
    }
    writable = array_example_length(ctx, ex, &len);
    if (idx >= len && !writable) {                                            /* step 2.h */
        JS_FreeValue(ctx, ex);
        return JS_RefuseOrThrowTypeError(ctx, flags, "array length is not writable");
    }
    r = JS_DefineProperty(ctx, obj, prop, val, getter, setter, flags | JS_PROP_NO_EXOTIC);     /* steps 2.i-j */
    if (r > 0 && idx >= len) {                                                /* step 2.k */
        JSAtom length = JS_NewAtom(ctx, "length");

        CHECK(length != JS_ATOM_NULL, "concolic: OOM naming `length`");
        if (!example_written(ctx, ex, length)) {
            JSValue was = concolic_exotic_get(ctx, obj, length, obj);

            if (concolic_is(was)) example_note_written(ctx, ex, length, was);
            JS_FreeValue(ctx, was);
        }
        JS_FreeAtom(ctx, length);
        array_example_length_put(ctx, ex, idx + 1, 0);
    }
    JS_FreeValue(ctx, ex);
    return r;
}

/* §10.1.6 [[DefineOwnProperty]] ( propertyKey, propertyDesc ), reached only when the ordinary own-property scan
 * found nothing: §10.1.6.3 ValidateAndApplyPropertyDescriptor with `current` = what this class reported, so
 * attributes the incoming descriptor does not restate are current's, not false.
 *
 * Needed by the write path: §10.1.9.2 OrdinarySetWithOwnDescriptor ( obj, propertyKey, value, receiver,
 * ownDesc ) step 2.h performs `receiver.[[DefineOwnProperty]](propertyKey, valueDesc)` with only a [[Value]],
 * and without a `current` to merge against, `cfg.region = "x"` on a held member would make it
 * non-enumerable, non-writable and non-configurable.
 *
 * Materialising takes the member out of the example, which keeps the two key lists disjoint. The example is
 * the record's concrete state, and a page overwriting a member changed it. The removal is an ordinary property
 * delete, so the COW delta captures it and a context switch restores it with the slot. A non-configurable
 * member, an Array example's `length` among them, cannot be removed, so its define is the example's own. */
static int concolic_exotic_define_own(JSContext *ctx, JSValueConst obj, JSAtom prop, JSValueConst val,
                                      JSValueConst getter, JSValueConst setter, int flags)
{
    Concolic *c = JS_GetConcolicRecord(obj);
    JSPropertyDescriptor cur;
    JSValue ex;
    int ret, nf = flags;

    if (!c || !concolic_exotic_get_own(ctx, &cur, obj, prop))
        return define_absent_member(ctx, c, obj, prop, val, getter, setter, flags);
    /* The member was reported from this example, and nothing between the two reads writes a constraint. */
    ret = record_example(ctx, c, &ex);
    DCHECK(ret, "a member was reported from an example this flow, one line later, holds none");

    /* A String example's own members are not materialisable, so the define is refused. §10.4.3.2
       [[DefineOwnProperty]] ( propertyKey, propertyDesc ) step 2 sends such a member to
       IsCompatiblePropertyDescriptor, which for a non-configurable, non-writable current accepts only a define
       that changes nothing, and current's [[Value]] here is a fresh derived unknown no incoming value equals.
       There is also no character to delete from a String primitive. It throws or answers false by the caller's
       rule (JS_PROP_THROW, JS_PROP_THROW_STRICT), which JS_RefuseOrThrowTypeError answers.
       Named residual. Not covered: a define that restates only attributes the member already has
       (`Object.defineProperty(x, "0", {enumerable: true})`), which IsCompatiblePropertyDescriptor accepts.
       Next diff: that comparison over `cur.flags` and `flags`, accepting where every stated field matches, the
       `nf` merge below read as a test. How its absence shows: that call throwing a TypeError where a browser
       returns the object; never for a define carrying a value. */
    if (JS_IsString(ex)) {
        JS_FreeValue(ctx, cur.value);
        JS_FreeValue(ctx, ex);
        return JS_RefuseOrThrowTypeError(ctx, flags, "property is not configurable");
    }
    DCHECK(!(cur.flags & JS_PROP_GETSET),
           "this class reported one of its own members as an ACCESSOR — every one of them is a data property "
           "carrying a derived unknown, so a getter here is a descriptor built somewhere this file does not "
           "know about");
    if (JS_IsArray(ex) && atom_is_length(ctx, prop)) {
        JS_FreeValue(ctx, cur.value);
        ret = array_set_length_over_record(ctx, obj, ex, val, getter, setter, flags);
        JS_FreeValue(ctx, ex);
        return ret;
    }
    /* A non-configurable member stays on the example (§10.1.10.1 OrdinaryDelete step 4), so the define is the
       example's own §10.1.6.3 ValidateAndApplyPropertyDescriptor over its real attributes, and a value it
       accepts is the page's from then on. */
    if (!(cur.flags & JS_PROP_CONFIGURABLE)) {
        JS_FreeValue(ctx, cur.value);
        ret = JS_DefineProperty(ctx, ex, prop, val, getter, setter, flags);
        if (ret > 0 && (flags & JS_PROP_HAS_VALUE))
            example_note_written(ctx, ex, prop, JS_TRUE);
        JS_FreeValue(ctx, ex);
        return ret;
    }
    if (!(nf & JS_PROP_HAS_CONFIGURABLE))
        nf |= JS_PROP_HAS_CONFIGURABLE | (cur.flags & JS_PROP_CONFIGURABLE);
    if (!(nf & JS_PROP_HAS_ENUMERABLE))
        nf |= JS_PROP_HAS_ENUMERABLE | (cur.flags & JS_PROP_ENUMERABLE);
    if (!(nf & (JS_PROP_HAS_GET | JS_PROP_HAS_SET))) {
        if (!(nf & JS_PROP_HAS_WRITABLE))
            nf |= JS_PROP_HAS_WRITABLE | (cur.flags & JS_PROP_WRITABLE);
        /* A define that restates no value keeps current's: `Object.defineProperty(cfg, "region",
           {enumerable:false})` must not turn a held member into `undefined`. */
        if (!(nf & JS_PROP_HAS_VALUE)) {
            nf |= JS_PROP_HAS_VALUE;
            val = cur.value;
        }
    }
    /* Out of the example before into the shape, so no window exists in which both lists name it. */
    ret = JS_DeleteProperty(ctx, ex, prop, 0);
    JS_FreeValue(ctx, ex);
    DCHECK(ret > 0, "a member this class reported configurable could not be removed from the example it was "
                    "read out of — the report is the example's own slot's attributes, read one call ago");
    if (ret > 0)
        ret = JS_DefineProperty(ctx, obj, prop, val, getter, setter, nf | JS_PROP_NO_EXOTIC);
    JS_FreeValue(ctx, cur.value);
    return ret;
}

/* §10.1.10 [[Delete]] ( propertyKey ), reached only when the ordinary own-property scan found nothing. This
   class reports members as configurable, so §10.1.10.1 OrdinaryDelete ( obj, propertyKey ) step 3 requires a
   member the example holds to be removed, and the example is the only place it exists; otherwise `delete
   cfg.region` would answer true while Object.keys still listed `region`. */
static int concolic_exotic_delete(JSContext *ctx, JSValueConst obj, JSAtom prop)
{
    Concolic *c = JS_GetConcolicRecord(obj);
    JSValue ex, ev;
    int eflags, ret;

    if (!c || !record_example(ctx, c, &ex))
        return 1;   /* nothing there to remove, which [[Delete]] reports as success */
    if (!example_slot(ctx, ex, prop, &ev, &eflags)) {
        JS_FreeValue(ctx, ex);
        return 1;
    }
    JS_FreeValue(ctx, ev);
    /* §10.1.10.1 step 4: a non-configurable member is not removed and the answer is false. Every own member of
       a String example is one (§10.4.3.5 step 10, §10.4.3.4 step 8), and a String primitive has no property to
       delete, so this is asked before the removal below. A bare false, not a throw: §13.5.1.2 Runtime
       Semantics: Evaluation step 4.f ("If deleteStatus is false and ref.[[Strict]] is true, throw a TypeError
       exception") raises the strict-mode TypeError from the operator. */
    if (JS_IsString(ex)) {
        JS_FreeValue(ctx, ex);
        return 0;
    }
    DCHECK(!JS_IsProxy(ex),
           "a concolic's example is a Proxy — removing a member is that Proxy's `deleteProperty` trap, which "
           "is the page's code, and an internal method reached from C has no flow base to run one on");
    ret = JS_DeleteProperty(ctx, ex, prop, 0);
    JS_FreeValue(ctx, ex);
    DCHECK(ret >= 0, "removing a member from a concolic's example threw — the example holds only the slots "
                     "JSON.parse and the reply decoders build and this call runs none of the page's code");
    return ret;
}

/* §10.1.1 [[GetPrototypeOf]] ( ) over an unknown. This class registers no class_proto, so without this entry
 * its objects would answer JS_NULL, a claim nothing observed and the one answer that makes a prototype walk
 * throw instead of fork. The answer is a derivation over the receiver, memoised (see the `proto` field).
 * A chain of derived unknowns never satisfies §7.3.21 OrdinaryHasInstance ( ctor, instance ) step 6.b "If
 * instance is null, return false" or 6.c "If SameValue(proto, instance) is true, return true" in C, so the walk
 * asks at its first unknown link whether `proto` is that link or on its chain, one fact over the two
 * (concolic_chain_holds_hook), and returns it.
 * §10.4.7.2 SetImmutablePrototype ( obj, proto ), reached from JS_SetPrototypeInternal, DCHECKs rather than
 * answering: step 2's SameValue between Objects never holds for a derived `current`, so any answer would
 * refuse a write Chrome accepts; the check names the ask to build (step 6.c's two-completion question).
 * It runs no page code, as the entry's contract requires: JS_GetPrototype's C callers have no flow base. */
static JSValue concolic_exotic_get_prototype(JSContext *ctx, JSValueConst obj) {
    Concolic *c = JS_GetConcolicRecord(obj);

    DCHECK(c != NULL, "§10.1.1 [[GetPrototypeOf]] ( ) was dispatched to this class's entry for an object that "
                      "carries none of its state — the exotic table is reached through the class id, so an "
                      "object answering to it with no record is one this file did not mint");
    if (!c)
        return JS_NULL;
    /* A link the page wrote (prototype_slot_settable below): the record is minted with a null link, so a
       non-null one is a set this flow made, and it is the answer. A set to null keeps the derived answer. */
    {
        JSValue slot = JS_GetPrototypeSlot(ctx, obj);

        if (!JS_IsNull(slot))
            return slot;
    }
    /* ArrayCreate's step 2 default, the link of an Array exotic object in every world. */
    if (c->is_array)
        return JS_GetClassProto(ctx, JS_CLASS_ARRAY);
    /* Derived once and held. The operand is the receiver, so the answer's identity is composed from this
       value's own, and two asks about one record are one question here and at the link walk's seam. */
    if (JS_IsUninitialized(c->proto)) {
        JSValue ex, link = JS_UNDEFINED;
        uint32_t born, running;

        /* The example's own link, a primitive's being its wrapper's (§7.1.20 ToObject); a Proxy's is the page's code. */
        if (record_example(ctx, c, &ex) && !JS_IsUndefined(ex) && !JS_IsNull(ex) && !JS_IsProxy(ex))
            link = JS_GetPrototype(ctx, ex);
        JS_FreeValue(ctx, ex);
        CHECK(!JS_IsException(link), "concolic: an example's prototype could not be read");
        /* The first world to ask makes it for every one that reads the value, so it is no path's birth and as old as
           the value. */
        born = JS_ObjFlowGen(obj);
        running = JS_FlowRealizeBegin(born);
        c->proto = concolic_new_derived(ctx, "[[GetPrototypeOf]]", &obj, 1, link);
        if ((c->json_value || c->json_link) && concolic_is(c->proto))
            ((Concolic *)JS_GetConcolicRecord(c->proto))->json_link = 1;
        JS_FlowRealizeEnd(born, running);
        cow_memo_filled(obj);
    }
    /* concolic_new_derived answers JS_UNINITIALIZED only when no operand is unknown, and the receiver reached
       this entry through this class's own exotic table; said here because JS_GetPrototype's own check would
       report only that the answer is neither an Object nor null. */
    DCHECK(!JS_IsUninitialized(c->proto),
           "the derivation of an unknown's prototype answered the no-unknown-operand sentinel over a receiver "
           "this class's own exotic table dispatched on");
    /* A new reference: [[GetPrototypeOf]]'s callers own what it returns (JS_GetPrototype's, and §10.4.7.2 step
       1's). The memo keeps its own. */
    return JS_DupValue(ctx, c->proto);
}

static JSClassExoticMethods g_concolic_exotic = {
    .get_own_property = concolic_exotic_get_own,
    .get_own_property_names = concolic_exotic_own_names,
    .delete_property = concolic_exotic_delete,
    .define_own_property = concolic_exotic_define_own,
    .get_property = concolic_exotic_get,
    .get_prototype = concolic_exotic_get_prototype,
    /* An unknown denotes a value whose [[SetPrototypeOf]] is the ordinary one (only a WindowProxy or a Location is
       an immutable prototype exotic object): where it is extensible its prototype is V after the set whichever
       arm step 2's SameValue takes, so the ordinary path writes V to the record's own link. */
    .prototype_slot_settable = true,
    /* The lookup is a slot read of this value's own example and a derivation composed in this file, so it runs
       no page code by construction, which lets the engine's accessor walk and COW slot read run it from C. */
    .get_own_property_no_user_code = true,
    /* get_prototype_walkable is not declared: each link of a derived chain is a new unknown, so a walk run from C
       that took it would never end.
       Named residual. Not covered: an ordinary [[Set]] or accessor walk that misses on an unknown stops there, as
       at null, and never asks whether an ancestor holds a setter or getter. Next diff builds: that walk's three
       completions as a fork, as js_instanceof_step declares them. Absence shows as: a write through an unknown's
       chain landing on the receiver in every flow, with no flow in which an inherited setter runs. */
};

int concolic_census_counts(void)
{
    const Flow *f = flow_running();

    return f == NULL || !f->orphan;
}

void concolic_init(JSContext *ctx) {
    JSRuntime *rt = JS_GetRuntime(ctx);
    /* Every host calls this once per agent before anything can mint a source or reach a sink, so the metrics
       block is brought up here and released by solver_agent_free. A document joining through `qjs_join`
       calls no `_init` and sums into the same rows, which is right for an origin-keyed agent cluster. */
    metrics_agent_init();
    g_agent_ctx = ctx;
    /* The whose-mask holds one bit per declared member, and the record's field bounds how many there may be: a
       member past its width would shift out and answer no for a provenance a mint stated. Checked once per
       agent, where both are in hand. */
    DCHECK(CONCOLIC_WHOSE_COUNT <= (int)(sizeof(unsigned) * 8),
           "concolic.h's CONCOLIC_ROOT_WHOSE declares more members than the Concolic record's `root_whose` "
           "mask has bits — the member past the width would shift out, so concolic_root_whose_any would answer "
           "NO for a provenance its own mint stated and that population would silently stop being "
           "distinguishable from every other. Widen the field with the list");
    concolic_value_class_init(rt);
    DCHECK(g_written_key == JS_ATOM_NULL, "concolic_init ran twice for one agent: the written-member key stands");
    g_written_key = JS_NewPrivateAtom(ctx, "concolicWrittenMembers");
    CHECK(g_written_key != JS_ATOM_NULL, "concolic: OOM interning the written-member key");
}

void concolic_value_class_init(JSRuntime *rt)
{
    JSClassDef def = { "Concolic", .call = concolic_call_c_entry, .exotic = &g_concolic_exotic,
                       .record = &CONCOLIC_LAYOUT };

    DCHECK(!JS_IsRegisteredClass(rt, JS_CLASS_CONCOLIC), "the concolic class was registered twice in one runtime");
    CHECK(JS_NewClass(rt, JS_CLASS_CONCOLIC, &def) == 0, "concolic: JS_NewClass failed — cannot register the "
                                                        "solver's value type");
}

/* The holder's end of the source registry: solver/engine.h's release column, run after the whole platform.
 *
 * The rows are not freed here. Each is a claim its claimant gives back at its own release, on core/platform.h's
 * release column, which platform_agent_free runs before the solver's, so an empty registry here is a checked
 * statement about the claimants. The assert names the component from the row, so this file names nobody.
 *
 * The array under them is this component's and is freed, not merely emptied: `g_srcs` is a plain malloc no
 * leak detector here sees (not a GC object, not an atom, not counted by JS_DUMP_LEAKS's js_malloc_rt count),
 * and a kept buffer would be sized by a dead runtime's reclaim allocator. The count goes with it because a
 * release build compiles the assert out, and a count over a freed array would be a use-after-free. */
static void source_overlay_withdraw(void);

void concolic_free(JSContext *ctx)
{
    /* A record that holds the key keeps its own reference, so the agent's is given back while the runtime the
       atom belongs to still stands; the runtime's atom census reports one left behind. */
    JS_FreeAtom(ctx, g_written_key);
    g_written_key = JS_ATOM_NULL;
    g_agent_ctx = NULL;
    g_acts_prefix_n = 0;
    for (int i = 0; i < g_members_n; i++) {
        free(g_members[i].src); free(g_members[i].ident); free(g_members[i].root); free(g_members[i].name);
        for (int k = 0; k < g_members[i].n; k++) free(g_members[i].path[k]);
        free(g_members[i].path);
    }
    free(g_members);
    g_members = NULL;
    g_members_n = g_members_cap = 0;
    free(g_members_ix);
    g_members_ix = NULL;
    g_members_ix_cap = 0;
    int i;

    source_overlay_withdraw();
    /* absent.c is this component's own: its published-namespace paths name records of a document that is gone,
       and its precondition rows are claims in the registry below, so it is released before that registry's
       emptiness is asserted. */
    absent_free();
    driven_functions_release();
    concolic_undeclare_sources(JSON_ROW_COMPONENT);   /* this component's own claims (concolic_declare_json_source) */
#if APICLIENT_DEV
    if (g_srcs_n != 0)
        DFAILF("%s did not give back the attacker SOURCE `%s` before the solver's agent state was released. "
               "Each row is a claim in this component's array whose claimant releases it at its own "
               "concolic_undeclare_sources, on core/platform.h's release column, which platform_agent_free "
               "runs before this call. A row left behind is not only a leaked pair of strings: it describes "
               "a browser delivery for a document that is gone, and it is what the next agent's declaration "
               "of the same source collides with", g_srcs[0].component, g_srcs[0].src);
#endif
    for (int i = 0; i < g_lists_n; i++) free(g_lists[i]);
    free(g_lists);
    g_lists = NULL;
    g_lists_n = g_lists_cap = 0;
    hash_index_free(&g_lists_index);
    free(g_srcs);
    free(g_src_ix);
    g_src_ix = NULL;
    g_src_ix_cap = 0;
    g_srcs = NULL;
    g_srcs_n = g_srcs_cap = 0;
#if APICLIENT_DEV
    if (g_pres_n != 0)
        DFAILF("%s did not give back the precondition SOURCE `%s` before the solver's agent state was released "
               "— its claimant releases it at its own concolic_undeclare_sources", g_pres[0].component,
               g_pres[0].src);
#endif
    free(g_pres);
    g_pres = NULL;
    g_pres_n = g_pres_cap = 0;
    /* The installed @S substitution is this component's own copy: concolic_set_candidate strdups it from the
       running flow at every switch, so the last flow leaves a pair that flow_registry_free (which frees the
       flow's strings) cannot reach. Freed, not asserted null, since nothing orders the last switch against
       this call. */
    free(g_cand_src);
    free(g_cand_payload);
    free(g_cand_at);
    free(g_cand_bytes);
    free(g_cand_root);
    g_cand_src = g_cand_payload = g_cand_at = g_cand_bytes = g_cand_root = NULL;
    gates_clear();
    cosources_clear();
    /* The delivery fact goes with the pair it is about: concolic_candidate_delivered asserts a 1 never stands
       beside a NULL payload. This is the running flow's live copy; parked copies went with their blobs. */
    g_cand_delivered = 0;
    /* The names spent on unknown keys: each row describes a value of a document that is gone, keyed by
       sources the next agent declares afresh, so a row left standing would answer the next document's
       enumeration with the last one's provenance. */
    for (i = 0; i < g_keynames_n; i++) {
        free(g_keynames[i].atom);  free(g_keynames[i].shape);
        free(g_keynames[i].src);   free(g_keynames[i].root);
        free(g_keynames[i].ident);
        free(g_keynames[i].cls);
    }
    free(g_keynames);      g_keynames = NULL;      g_keynames_n = g_keynames_cap = 0;
    free(g_keynames_hash); g_keynames_hash = NULL; g_keynames_hash_cap = 0;
    /* The running flow's three latches and its mint examples, which no flow holds once the agent ends. */
    g_ex_contra_any = g_pin_any = g_type_facet_any = g_prop_any = 0;
    concolic_compose_free(g_prop_pending);
    free(g_prop_src);
    free(g_prop_read);
    g_prop_pending = NULL;
    g_prop_src = NULL;
    g_prop_read = NULL;
    mint_examples_clear();
}

/* The longest display shape (and shape-spelled provenance) a value keeps in full. A derived shape is composed over
   its operands' shapes, so a value derived from itself twice per iteration doubles it as an identity spelling
   would (concolic_ident_compose); past this length the shape is its first bytes, cut on a UTF-8 boundary, then
   `…{#`, the first 128 bits of the whole spelling's SHA-256 and `}`. The head keeps the root's hole readable, and
   the digest keeps two different spellings two different names, as an unknown name must be; it is braced as every
   hole's name is, since a head of the page's bytes alone names none (solver/endpoint.c's hole mask reads it). A
   function of the spelling alone (a concatenation's, of its operands: cat_compose), so it is the same in every flow and
   session. A representation constant, not a bound: it decides which name a long spelling gets, never what
   runs. Caller frees. */
#define CONCOLIC_SHAPE_SPELL_MAX 1024
/* A cut shape's first SHAPE_MID_BYTES, whole SHA-256 blocks inside every cut's head, are the first bytes of a
   spelling composed with it leading (`x + 1` over a cut `x`), so the state after them (Concolic.shape_mid) lets
   that spelling's digest hash only its tail. */
#define SHAPE_MID_BYTES 960
_Static_assert(SHAPE_MID_BYTES % 64 == 0 && SHAPE_MID_BYTES + 40 + 3 <= CONCOLIC_SHAPE_SPELL_MAX,
               "the kept state covers whole SHA-256 blocks of every cut shape's head");

/* The display of a spelling longer than CONCOLIC_SHAPE_SPELL_MAX: its first bytes up to the head, cut back to a
   UTF-8 boundary (so `lead` holds at least CAT_LEAD_BYTES), then `…{#`, the first 128 bits of `d` and `}`. */
static char *shape_cut(const char *lead, const uint8_t *d)
{
    static const char HEX[] = "0123456789abcdef";
    size_t head = CONCOLIC_SHAPE_SPELL_MAX - 40;
    char *out;
    int i;

    while (head > 0 && ((unsigned char)lead[head] & 0xC0) == 0x80)
        head--;
    out = reclaim_malloc(head + 5 + 32 + 2);
    if (!out) return NULL;
    memcpy(out, lead, head);
    memcpy(out + head, SHAPE_CUT_MARK, 5);
    for (i = 0; i < 16; i++) {
        out[head + 5 + 2 * i] = HEX[d[i] >> 4];
        out[head + 5 + 2 * i + 1] = HEX[d[i] & 15];
    }
    out[head + 5 + 32] = '}';
    out[head + 5 + 32 + 1] = '\0';
    return out;
}

/* shape_bounded's cut, given `lead`, a value whose shape may lead `spelled` (NULL for none), and `mid`, which
   receives the state after SHAPE_MID_BYTES of `spelled` where the cut computed it or the lead held it (owned,
   else NULL), or NULL. An uncut spelling keeps its lead's state so the cut a later derivation makes resumes it:
   `(x | 0) + i` over a cut `x` cuts at the sum, not at `x | 0`. */
static char *shape_bounded_led(const char *spelled, const Concolic *lead, SecureHash **mid)
{
    size_t len = strlen(spelled);
    uint8_t d[SECURE_HASH_MAX_DIGEST];
    SecureHash h;
    const SecureHash *from;

    DCHECK(!lead || !lead->shape_mid || strlen(lead->shape) > SHAPE_MID_BYTES,
           "a value holds the hash state of its shape's first bytes and its shape is shorter than them");
    from = lead && lead->shape_mid && len > SHAPE_MID_BYTES && !memcmp(spelled, lead->shape, SHAPE_MID_BYTES)
               ? lead->shape_mid : NULL;
    if (mid) *mid = NULL;
    if (len <= CONCOLIC_SHAPE_SPELL_MAX) {
        if (mid && from) {
            *mid = reclaim_malloc(sizeof **mid);
            CHECK(*mid, "concolic: OOM keeping a shape's hash state");
            **mid = *from;
        }
        return reclaim_strdup(spelled);
    }
    if (from) {
        h = *from;
    } else {
        secure_hash_init(&h, SECURE_HASH_SHA256);
        secure_hash_update(&h, (const uint8_t *)spelled, SHAPE_MID_BYTES);
    }
    if (mid) {
        *mid = reclaim_malloc(sizeof h);
        CHECK(*mid, "concolic: OOM keeping a cut shape's hash state");
        **mid = h;
    }
    secure_hash_update(&h, (const uint8_t *)spelled + SHAPE_MID_BYTES, len - SHAPE_MID_BYTES);
    secure_hash_finish(&h, d, sizeof d);
    return shape_cut(spelled, d);
}

static char *shape_bounded(const char *spelled)
{
    return shape_bounded_led(spelled, NULL, NULL);
}

/* ── A String concatenation's spelling, kept as its operands ──────────────────────────────────────────────────
 * A concatenation's spelling is its operands' spellings in order (Concolic.cat_op). Everything a concatenation
 * records about its bytes is composed at the mint from its operands' records, so a mint costs a constant and the
 * page's literal, never the spelled length, and a byte window is found by descending kept lengths. */

/* Whether `c` is a concatenation kept by its operands. */
static int cat_is(const Concolic *c)
{
    return c && c->cat_val;
}

/* A spelled length past the host's size type is SIZE_MAX, which states "at least": a value derived from itself in
   a loop that runs without end (the world where its unknown is empty keeps the loop's test true) spells more bytes
   than any host holds, so such a spelling is read only by windows at its ends, never whole. */
static size_t size_sat_add(size_t x, size_t y)
{
    return x > SIZE_MAX - y ? SIZE_MAX : x + y;
}

/* The byte length of `c`'s spelling: a concatenation's kept length, any other value's display shape. */
static size_t spell_len(const Concolic *c)
{
    return cat_is(c) ? c->shape_len : strlen(c->shape);
}

/* One side of a concatenation: a concolic operand's record, or the page's bytes. */
typedef struct { const Concolic *c; const char *lit; } CatSide;

static size_t side_len(CatSide s)
{
    return s.c ? spell_len(s.c) : strlen(s.lit);
}

/* At least the first min(side_len, CAT_LEAD_BYTES) bytes of the side's spelling, borrowed: the whole spelling of
   a literal, of a value that is no concatenation and of a concatenation no longer than CONCOLIC_SHAPE_SPELL_MAX
   (its display), else a long concatenation's kept lead. */
static const char *side_lead(CatSide s)
{
    if (!s.c) return s.lit;
    return s.c->cat_lead ? s.c->cat_lead : s.c->shape;
}

/* The side's CAT_DIG_BYTES digest into `out`: a long concatenation's kept one, else SHA-256 of its whole
   spelling, which side_lead then holds. */
static void side_dig(CatSide s, uint8_t *out)
{
    SecureHash h;

    if (s.c && s.c->cat_dig) { memcpy(out, s.c->cat_dig, CAT_DIG_BYTES); return; }
    secure_hash_init(&h, SECURE_HASH_SHA256);
    secure_hash_update(&h, (const uint8_t *)side_lead(s), side_len(s));
    secure_hash_finish(&h, out, CAT_DIG_BYTES);
}

/* The display of the concatenation of `a` then `b`, owned, with its spelled length in `*len`. Where that length
   is at most CONCOLIC_SHAPE_SPELL_MAX the display is the spelling itself and `*lead` and `*dig` are NULL; past it
   `*lead` receives the spelling's first CAT_LEAD_BYTES and `*dig` the digest SHA-256(0x01, len(a) as eight
   big-endian bytes, dig(a), dig(b)), both owned, and the display is the lead cut by shape_cut over that digest.
   A side no longer than the constant digests as its spelling, so two groupings of one spelling share a display
   up to it. */
static char *cat_compose(CatSide a, CatSide b, size_t *len, char **lead, uint8_t **dig)
{
    size_t la = side_len(a), lb = side_len(b), n, m;
    uint8_t hdr[9], da[CAT_DIG_BYTES], db[CAT_DIG_BYTES];
    SecureHash h;
    char *out;
    int i;

    *len = size_sat_add(la, lb);
    *lead = NULL;
    *dig = NULL;
    if (*len <= CONCOLIC_SHAPE_SPELL_MAX) {
        out = reclaim_malloc(*len + 1);
        CHECK(out, "concolic: OOM composing a concatenation's display");
        memcpy(out, side_lead(a), la);
        memcpy(out + la, side_lead(b), lb);
        out[*len] = '\0';
        return out;
    }
    *lead = reclaim_malloc(CAT_LEAD_BYTES + 1);
    *dig = reclaim_malloc(CAT_DIG_BYTES);
    CHECK(*lead && *dig, "concolic: OOM keeping a long concatenation's lead and digest");
    n = la < CAT_LEAD_BYTES ? la : CAT_LEAD_BYTES;
    memcpy(*lead, side_lead(a), n);
    m = CAT_LEAD_BYTES - n < lb ? CAT_LEAD_BYTES - n : lb;
    memcpy(*lead + n, side_lead(b), m);
    DCHECKF(n + m == CAT_LEAD_BYTES, "a concatenation of %zu bytes kept a lead of %zu", *len, n + m);
    (*lead)[n + m] = '\0';
    hdr[0] = 1;
    for (i = 0; i < 8; i++) hdr[1 + i] = (uint8_t)((uint64_t)la >> (56 - 8 * i));
    side_dig(a, da);
    side_dig(b, db);
    secure_hash_init(&h, SECURE_HASH_SHA256);
    secure_hash_update(&h, hdr, sizeof hdr);
    secure_hash_update(&h, da, sizeof da);
    secure_hash_update(&h, db, sizeof db);
    secure_hash_finish(&h, *dig, CAT_DIG_BYTES);
    out = shape_cut(*lead, *dig);
    CHECK(out, "concolic: OOM composing a concatenation's display");
    return out;
}

/* A walk's pending items: a kept operand, or the page's bytes. */
typedef struct { JSValueConst v; const char *lit; } CatItem;
typedef struct { CatItem *it; size_t n, cap; } CatStack;

/* Pushes `c`'s two sides so that side 0 pops first. */
static void cat_push_sides(CatStack *st, const Concolic *c)
{
    if (st->n + 2 > st->cap) {
        st->cap = st->cap ? 2 * st->cap : 32;
        st->it = reclaim_realloc(st->it, st->cap * sizeof *st->it);
        CHECK(st->it, "concolic: OOM walking a concatenation's operands");
    }
    for (int i = 1; i >= 0; i--) {
        CatItem *t = &st->it[st->n++];

        t->v = c->cat_val >> i & 1 ? c->cat_op[i] : JS_UNDEFINED;
        t->lit = c->cat_val >> i & 1 ? NULL : c->cat_lit;
    }
}

/* Bytes `[start, end)` of `c`'s spelling, owned and NUL-terminated, found by descending kept lengths: subtrees
   wholly outside the window are stepped over, so the cost is the depth plus the window. Where `mask` is not NULL
   it receives a byte per spelled byte, 1 inside a hole and 0 for the page's. */
static char *spell_range(const Concolic *c, size_t start, size_t end, unsigned char *mask)
{
    CatStack st = { NULL, 0, 0 };
    size_t at = 0, w = 0;
    char *out;

    DCHECKF(start <= end && end <= spell_len(c), "a spelling window [%zu, %zu) lies outside a %zu-byte spelling",
            start, end, spell_len(c));
    out = reclaim_malloc(end - start + 1);
    CHECK(out, "concolic: OOM spelling a window of a value's shape");
    if (!cat_is(c)) {
        memcpy(out, c->shape + start, end - start);
        out[end - start] = '\0';
        if (mask) memset(mask, 1, end - start);
        return out;
    }
    cat_push_sides(&st, c);
    while (st.n && at < end) {
        CatItem t = st.it[--st.n];
        const Concolic *k = t.lit ? NULL : JS_GetConcolicRecord(t.v);
        const char *p = t.lit ? t.lit : k->shape;
        size_t l = t.lit ? strlen(t.lit) : spell_len(k), lo, hi;

        if (at <= start && l <= start - at) { at += l; continue; }
        if (cat_is(k)) { cat_push_sides(&st, k); continue; }
        lo = start > at ? start - at : 0;
        hi = end - at < l ? end - at : l;
        memcpy(out + w, p + lo, hi - lo);
        if (mask) memset(mask + w, !t.lit, hi - lo);
        w += hi - lo;
        at += l;
    }
    free(st.it);
    DCHECKF(w == end - start, "a spelling window of %zu bytes was spelled as %zu", end - start, w);
    out[w] = '\0';
    return out;
}

int concolic_component_parts(JSValueConst v, ConcolicPart *parts, int cap)
{
    CatStack st = { NULL, 0, 0 };
    const Concolic *c = JS_GetConcolicRecord(v);
    int n = 0, met = 0;   /* `met` a hole: what precedes the first is the page's prefix */

    DCHECK(c != NULL && parts != NULL && cap > 0, "a known value's parts were asked, or nowhere given to put them");
    if (!cat_is(c)) return component_part(v, &parts[0]) ? 1 : -1;
    cat_push_sides(&st, c);
    while (st.n) {
        CatItem t = st.it[--st.n];
        ConcolicPart *last = n ? &parts[n - 1] : NULL;

        if (!t.lit && cat_is(JS_GetConcolicRecord(t.v))) { cat_push_sides(&st, JS_GetConcolicRecord(t.v)); continue; }
        if (t.lit && (!met || !*t.lit)) continue;
        if (t.lit && last && last->bytes) {
            char *joined = shape_cat(last->bytes, t.lit);

            free(last->bytes);
            last->bytes = joined;
            continue;
        }
        met = 1;
        if (n == cap || (!t.lit && !component_part(t.v, &parts[n]))) {
            concolic_parts_free(parts, n);
            n = -1;
            break;
        }
        if (t.lit) {
            parts[n] = (ConcolicPart){ JS_UNDEFINED, 0, 0, reclaim_strdup(t.lit) };
            CHECK(parts[n].bytes, "concolic: OOM spelling the known bytes between two component reads");
        }
        n++;
    }
    free(st.it);
    return n;
}

ConcolicRest concolic_rest_after_prefix(JSValueConst v, const char *delims)
{
    CatStack st = { NULL, 0, 0 };
    ConcolicRest r = CONCOLIC_REST_ENDS;
    int met = 0;   /* a hole: what precedes the first is the page's prefix */

    DCHECK(concolic_is(v) && delims != NULL && *delims, "what follows a prefix was asked of a known value");
    st.it = reclaim_malloc(sizeof *st.it);
    CHECK(st.it, "concolic: OOM walking a concatenation's operands");
    st.it[0] = (CatItem){ v, NULL };
    st.n = st.cap = 1;
    while (st.n && r != CONCOLIC_REST_ANY) {
        CatItem t = st.it[--st.n];
        ConcolicPart part;

        if (t.lit) {
            if (!met || !*t.lit) continue;
            if (!strchr(delims, *t.lit)) r = CONCOLIC_REST_ANY;
            break;
        }
        if (cat_is(JS_GetConcolicRecord(t.v))) { cat_push_sides(&st, JS_GetConcolicRecord(t.v)); continue; }
        met = 1;
        if (component_part(t.v, &part) && part.led && strchr(delims, part.prefix)) {
            if (part.prefix == '/') break;   /* never empty; a query's or a fragment's may be */
        } else if (cty_of_operand(t.v) == CTY_NUMBER) {
            r = CONCOLIC_REST_NUMBER;
        } else {
            r = CONCOLIC_REST_ANY;
        }
    }
    free(st.it);
    return r;
}

void concolic_parts_free(ConcolicPart *parts, int n)
{
    for (int i = 0; i < n; i++) free(parts[i].bytes);
}

/* A walk's table of the distinct nodes it met, keyed by address, each with its index in the walk. */
typedef struct { const void **key; size_t *val; size_t cap, n; } PtrMap;

static size_t ptrmap_slot(const PtrMap *m, const void *k)
{
    size_t i = (size_t)(((uintptr_t)k >> 4) * 0x9E3779B97F4A7C15ull) & (m->cap - 1);

    while (m->key[i] && m->key[i] != k) i = (i + 1) & (m->cap - 1);
    return i;
}

static int ptrmap_get(const PtrMap *m, const void *k, size_t *v)
{
    size_t i;

    if (!m->cap) return 0;
    i = ptrmap_slot(m, k);
    if (!m->key[i]) return 0;
    *v = m->val[i];
    return 1;
}

static void ptrmap_put(PtrMap *m, const void *k, size_t v)
{
    size_t i;

    if (2 * (m->n + 1) > m->cap) {
        PtrMap g = { NULL, NULL, m->cap ? 2 * m->cap : 64, 0 };

        g.key = reclaim_calloc(g.cap, sizeof *g.key);
        g.val = reclaim_malloc(g.cap * sizeof *g.val);
        CHECK(g.key && g.val, "concolic: OOM indexing a concatenation's distinct operands");
        for (size_t j = 0; j < m->cap; j++)
            if (m->key[j]) { i = ptrmap_slot(&g, m->key[j]); g.key[i] = m->key[j]; g.val[i] = m->val[j]; g.n++; }
        free(m->key);
        free(m->val);
        *m = g;
    }
    i = ptrmap_slot(m, k);
    DCHECK(!m->key[i], "a walk indexed one node twice");
    m->key[i] = k;
    m->val[i] = v;
    m->n++;
}

/* The distinct concatenations `root` keeps, `root` first and each once, ordered so that a node comes before every
   node it keeps, with how many times each is spelled in `root`'s spelling (`mult`, saturating at UINT64_MAX).
   The cost is the number of distinct nodes, however often the spelling repeats them. Owned arrays. */
typedef struct { const Concolic **node; uint64_t *mult; size_t n; } CatDag;
static void cat_dag(const Concolic *root, CatDag *d)
{
    typedef struct { const Concolic *c; int next; } Frame;
    Frame *st = NULL;
    size_t sn = 0, scap = 0, post = 0, i, j;
    PtrMap seen = { NULL, NULL, 0, 0 };

    DCHECK(cat_is(root), "a concatenation's operand graph was asked of a value that is no concatenation");
    d->node = NULL;
    d->n = 0;
#define CAT_DAG_ENTER(k)                                                                              \
    do {                                                                                              \
        if (sn == scap) {                                                                             \
            scap = scap ? 2 * scap : 32;                                                              \
            st = reclaim_realloc(st, scap * sizeof *st);                                              \
            CHECK(st, "concolic: OOM walking a concatenation's operand graph");                       \
        }                                                                                             \
        ptrmap_put(&seen, (k), 0);                                                                    \
        st[sn].c = (k);                                                                               \
        st[sn++].next = 0;                                                                            \
    } while (0)
    CAT_DAG_ENTER(root);
    while (sn) {
        Frame *f = &st[sn - 1];
        size_t dummy;

        if (f->next < 2) {
            int side = f->next++;
            const Concolic *k = f->c->cat_val >> side & 1 ? JS_GetConcolicRecord(f->c->cat_op[side]) : NULL;

            if (cat_is(k) && !ptrmap_get(&seen, k, &dummy)) CAT_DAG_ENTER(k);
            continue;
        }
        d->node = reclaim_realloc(d->node, (post + 1) * sizeof *d->node);
        CHECK(d->node, "concolic: OOM ordering a concatenation's operand graph");
        d->node[post++] = f->c;
        sn--;
    }
#undef CAT_DAG_ENTER
    free(st);
    d->n = post;
    for (i = 0; i < post / 2; i++) {   /* post-order reversed: every node before the nodes it keeps */
        const Concolic *t = d->node[i];

        d->node[i] = d->node[post - 1 - i];
        d->node[post - 1 - i] = t;
    }
    for (i = 0; i < post; i++) seen.val[ptrmap_slot(&seen, d->node[i])] = i;
    d->mult = reclaim_calloc(post ? post : 1, sizeof *d->mult);
    CHECK(d->mult, "concolic: OOM counting a concatenation's repeated operands");
    d->mult[0] = 1;
    for (i = 0; i < post; i++)
        for (j = 0; j < 2; j++) {
            const Concolic *k = d->node[i]->cat_val >> j & 1 ? JS_GetConcolicRecord(d->node[i]->cat_op[j]) : NULL;
            size_t at;

            if (!cat_is(k)) continue;
            CHECK(ptrmap_get(&seen, k, &at) && at > i, "concolic: a concatenation's operand graph is not ordered");
            d->mult[at] = d->mult[at] > UINT64_MAX - d->mult[i] ? UINT64_MAX : d->mult[at] + d->mult[i];
        }
    free(seen.key);
    free(seen.val);
}

static void cat_dag_free(CatDag *d)
{
    free(d->node);
    free(d->mult);
}

/* The last `k` bytes of `c`'s spelling, owned and NUL-terminated, walked from its right end, so the cost is the
   depth plus `k` and a spelling too long to index (size_sat_add) still answers. */
static char *spell_suffix(const Concolic *c, size_t k)
{
    size_t pos = k;
    char *out = reclaim_malloc(k + 1);

    CHECK(out, "concolic: OOM spelling the end of a value's shape");
    out[k] = '\0';
    if (!cat_is(c)) {
        size_t n = strlen(c->shape);

        DCHECKF(k <= n, "the last %zu bytes were asked of a %zu-byte spelling", k, n);
        memcpy(out, c->shape + n - k, k);
        return out;
    }
    {
        typedef struct { JSValueConst v; const char *lit; } RItem;
        RItem *rs = NULL;
        size_t rn = 0, rcap = 0;

#define SUFFIX_PUSH(V, L)                                                                             \
        do {                                                                                          \
            if (rn == rcap) {                                                                         \
                rcap = rcap ? 2 * rcap : 32;                                                          \
                rs = reclaim_realloc(rs, rcap * sizeof *rs);                                          \
                CHECK(rs, "concolic: OOM walking the end of a concatenation");                        \
            }                                                                                         \
            rs[rn].v = (V); rs[rn++].lit = (L);                                                       \
        } while (0)
#define SUFFIX_SIDES(K)                                                                               \
        do {                                                                                          \
            for (int i_ = 0; i_ < 2; i_++)                                                            \
                SUFFIX_PUSH((K)->cat_val >> i_ & 1 ? (K)->cat_op[i_] : JS_UNDEFINED,                  \
                            (K)->cat_val >> i_ & 1 ? NULL : (K)->cat_lit);                            \
        } while (0)
        SUFFIX_SIDES(c);
        while (rn && pos) {
            RItem t = rs[--rn];
            const Concolic *q = t.lit ? NULL : JS_GetConcolicRecord(t.v);
            const char *p;
            size_t l, take;

            if (cat_is(q)) { SUFFIX_SIDES(q); continue; }
            p = t.lit ? t.lit : q->shape;
            l = strlen(p);
            take = l < pos ? l : pos;
            memcpy(out + pos - take, p + l - take, take);
            pos -= take;
        }
#undef SUFFIX_SIDES
#undef SUFFIX_PUSH
        free(rs);
    }
    DCHECKF(pos == 0, "the last %zu bytes of a spelling ran out %zu bytes short", k, pos);
    return out;
}

static char *cat_prefix(const Concolic *c)
{
    DCHECK(cat_is(c), "a page prefix was asked of a value that is no concatenation");
    return spell_range(c, 0, c->cat_plen, NULL);
}

static void *shape_mid_rebuild(const void *r)
{
    const Concolic *c = r;
    SecureHash *mid;

    DCHECK(c->shape && strlen(c->shape) > SHAPE_MID_BYTES,
           "a value's shape hash state was present over a shape shorter than the bytes it covers");
    mid = reclaim_malloc(sizeof *mid);
    CHECK(mid, "concolic: OOM rebuilding a cut shape's hash state");
    secure_hash_init(mid, SECURE_HASH_SHA256);
    secure_hash_update(mid, (const uint8_t *)c->shape, SHAPE_MID_BYTES);
    return mid;
}

/* @BOUND, the negative control on both bounds: two spellings that share their first 2000 bytes and differ only
   after them must keep two names. Each composition is bounded at its own level over members already bounded, so
   a bounded name is a hash over the operator and its members' bounded names and the full spelling of a
   self-derived value is never built. */
void concolic_bound_selftest(void)
{
    char a[2101], b[2101];
    const char *fa[1] = { a }, *fb[1] = { b };
    char *sa, *sb, *ia, *ib;

    memset(a, 'x', 2100); memset(b, 'x', 2100);
    a[2099] = 'A'; b[2099] = 'B';
    a[2100] = b[2100] = '\0';
    sa = shape_bounded(a); sb = shape_bounded(b);
    ia = concolic_ident_compose("t", fa, 1); ib = concolic_ident_compose("t", fb, 1);
    CHECK(sa && sb && ia && ib, "concolic: OOM in the bound selftest");
    printf("@BOUND {\"shapeLen\":%zu,\"shapesDiffer\":%d,\"identLen\":%zu,\"identsDiffer\":%d}\n",
           strlen(sa), strcmp(sa, sb) != 0, strlen(ia), strcmp(ia, ib) != 0);
    CHECK(strlen(sa) <= CONCOLIC_SHAPE_SPELL_MAX && strlen(sb) <= CONCOLIC_SHAPE_SPELL_MAX,
          "a bounded display shape is longer than its bound");
    CHECK(memcmp(sa, a, 900) == 0, "a bounded display shape lost the head of its spelling");
    CHECK(strcmp(sa, sb) != 0, "two display shapes that differ past their kept head were bounded to one name");
    CHECK(strcmp(ia, ib) != 0, "two identities that differ past the bound were digested to one key");
    /* A lead's kept hash state answers the digest the whole spelling gives, and a lead whose shape does not
       lead the spelling is not used. */
    {
        Concolic la = { 0 }, ly = { 0 };
        char y[2101], *xa, *plain, *led, *wrong;

        memset(y, 'y', 2100);
        y[2100] = '\0';
        la.shape = shape_bounded_led(a, NULL, &la.shape_mid);
        ly.shape = shape_bounded_led(y, NULL, &ly.shape_mid);
        CHECK(la.shape && la.shape_mid && ly.shape && ly.shape_mid, "concolic: OOM in the bound selftest");
        xa = shape_cat(la.shape, "+1");
        plain = shape_bounded(xa);
        led = shape_bounded_led(xa, &la, NULL);
        wrong = shape_bounded_led(xa, &ly, NULL);
        CHECK(plain && led && wrong, "concolic: OOM in the bound selftest");
        CHECK(!strcmp(plain, led) && !strcmp(plain, wrong),
              "a cut shape's digest resumed from its lead's hash state differs from the whole spelling's");
        free(xa); free(plain); free(led); free(wrong);
        /* An uncut spelling over `la` (`la.shape` is under the bound by more than "|0") keeps la's state, and a
           cut over that resumes from it to the same digest. */
        {
            Concolic lu = { 0 };
            lu.shape = shape_bounded_led((xa = shape_cat(la.shape, "|0")), &la, &lu.shape_mid);
            CHECK(lu.shape && !strcmp(lu.shape, xa) && lu.shape_mid, "an uncut led shape kept no hash state");
            free(xa);
            xa = shape_cat(lu.shape, "+123456");
            plain = shape_bounded(xa);
            led = shape_bounded_led(xa, &lu, NULL);
            CHECK(plain && led && !strcmp(plain, led),
                  "a cut resumed from an uncut lead's kept hash state differs from the whole spelling's");
            free(xa); free(plain); free(led); free(lu.shape); free(lu.shape_mid);
        }
        free(la.shape); free(la.shape_mid); free(ly.shape); free(ly.shape_mid);
    }
    free(sa); free(sb); free(ia); free(ib);
}

/* Whether a pin on this path may have replaced the example of a value with provenance `src` and root `root`:
   concolic_example answers a held source value with its pin, so a derivation after the pin computes from the
   pinned bytes while one before it computed from the observed ones, and both are one identity. Uncharged. */
static int mint_example_pinned(const char *src, const char *root) {
    const char *p;
    size_t n;
    const Cons *e;

    if (!g_pin_any && !g_prop_any) return 0;
    if (!root) return 1;   /* no member to ask about, so any pin on the path may be one of its operands' */
    if (src && (e = cons_find(src)) && (e->val || e->prop)) return 1;
    for (int i = 0; root_member(root, i, &p, &n); i++) {
        char *one = malloc(n + 1);
        int pinned;

        CHECK(one, "concolic: OOM naming a root member for the mint-example record");
        memcpy(one, p, n);
        one[n] = '\0';
        pinned = (e = cons_find(one)) && (e->val || e->prop);
        free(one);
        if (pinned) return 1;
    }
    return 0;
}

/* mint_examples.h's record, asked at both places a concolic's example is set. */
static void mint_example_note(JSContext *ctx, const Concolic *c, const char *file, int line) {
    if (!c->ident || !c->ex_has || mint_example_pinned(CSRC(c), c->root)) return;
    mint_examples_note(ctx, c->ident, c->example, file, line);
}

/* The shape is bounded by shape_bounded_led, `lead` being an operand whose shape may lead it (JS_UNDEFINED for
   none); a wrong lead costs only the hash it would have spared. */
static JSValue concolic_alloc_shaped(JSContext *ctx, const char *shape, const char *src, const char *root,
                                     unsigned root_whose, char *ident, JSValue example, JSValueConst lead)
{
    JSValue obj;
    Concolic *c;

    DCHECK(JS_IsRegisteredClass(JS_GetRuntime(ctx), JS_CLASS_CONCOLIC),
           "a concolic value was minted in a runtime its value class is not registered in — the agent's "
           "bring-up calls concolic_value_class_init before its first realm mints one");
    /* `src` and `root` are present together or absent together: a value with a provenance is a source read
       (its own root) or derived from something that had one. A `src` with no `root` would be a report naming a
       source and stating that no navigation delivers it. */
    DCHECK(!!src == !!root,
           "a concolic value carries a provenance without a delivery ROOT, or a root with no provenance — the "
           "two are one fact about where the bytes came from and every derivation inherits the second while "
           "some of them re-mint the first, so a mismatch is a derivation that forgot to thread it");
    /* …and the mask with the root, for the same reason: a root with an empty mask would make
       `concolic_root_whose_any` answer no for every member, and the address class could not tell a hole this
       engine minted from one a server supplied. The mask goes wherever the root goes, and a derivation that
       forgets crashes here. CONCOLIC_WHOSE_UNSTATED is a bit, so "no mint could say" passes and only "nobody
       threaded anything" fails. */
    DCHECK(!!root == !!root_whose,
           "a concolic value carries a delivery ROOT with no statement of WHOSE unknown it is, or such a "
           "statement with no root — the two are one fact about where the bytes came from, so a mismatch is a "
           "derivation that threaded the root string and dropped the mask beside it. Every root-threading mint "
           "passes root_whose_of(the operand) or derived_root_whose(the operand list); a value no mint could "
           "speak for is CONCOLIC_WHOSE_UNSTATED, which is a bit of its own and not this empty mask");
    c = reclaim_calloc(1, sizeof *c);
    CHECK(c, "concolic_new: OOM allocating value state — a dropped concolic corrupts the flow's domain");
    c->shape = shape_bounded_led(shape ? shape : "{}", JS_GetConcolicRecord(lead), &c->shape_mid);
    CHECK(c->shape, "concolic: OOM copying a display shape");
    c->src = src ? shape_bounded(src) : NULL;
    CHECK(!src || c->src, "concolic: OOM copying a source's provenance");
    if (c->src && !strcmp(c->src, c->shape)) {
        free(c->src);
        c->src = NULL;
        c->src_is_shape = 1;
    }
    /* A value whose injection identity is its own display shape names itself by it: a member read, a call
       result, a `typeof`. A source read names itself under a src that is not its shape (pin_src_names_self);
       a derivation that inherited an operand's src does not. */
    c->src_own = (signed char)c->src_is_shape;
    c->root = root ? reclaim_strdup(root) : NULL;
    CHECK(!root || c->root, "concolic: OOM copying a value's delivery root");
    c->root_whose = root_whose;   /* one fact with the root above — see the field and the assert */
    c->ident = ident;       /* consume — NULL means this engine cannot spell the value; see the struct */
    /* Why, where it cannot: the note the operand that had no name left, else a mint handed no identity that no
       operand explains. The note is consumed here either way, so a later mint never reads an earlier one's. */
    c->nameless = ident ? CONCOLIC_NAMED : g_nameless_note ? g_nameless_note : CONCOLIC_NAMELESS_UNNOTED;
    c->nameless_tag = ident ? 0 : g_nameless_note_tag;
    c->nameless_class = ident ? 0 : g_nameless_note_class;
    g_nameless_note = 0;
    g_nameless_note_tag = 0;
    g_nameless_note_class = 0;
    c->example = example;   /* consume */
    c->ex_has = !JS_IsUndefined(example);
    c->ex_tyf = (uint16_t)tyf_of_example(ctx, example);
    c->cmp_op = OPCMP_NONE;
    /* The algorithm is the one field here reclaim_calloc cannot set: "not an equality" is CMP_ALGO_NONE, and
       its zero would be JS_CONCOLIC_EQ_LOOSE, claiming the page wrote `==` over a non-predicate. */
    c->cmp_algo = CMP_ALGO_NONE;
    c->cmp_src_own = -1;   /* unstated until an equality mint states it */
    /* Nobody has asked for this value's prototype yet, a state rather than a zero (see the field), written at
       the one mint every concolic goes through. */
    c->proto = JS_UNINITIALIZED;
    c->json_text = JS_UNINITIALIZED;
    c->rel_op = REL_NONE;   /* reclaim_calloc already zeroes it; stated beside cmp_op so the two stay one act */
    if (g_probed && ident) probed_see(ctx, ident, example);
    obj = JS_NewConcolic(ctx, c);
    CHECK(!JS_IsException(obj), "concolic: the value object could not be allocated — a dropped concolic "
                                "collapses a branch to a concrete arm and deletes everything behind the other");
#if APICLIENT_DEV
    APICLIENT_UNPRICED_BLOCK { mint_example_note(ctx, c, __FILE__, __LINE__); }
#endif
    return obj;
}

static JSValue concolic_alloc(JSContext *ctx, const char *shape, const char *src, const char *root,
                              unsigned root_whose, char *ident, JSValue example)
{
    return concolic_alloc_shaped(ctx, shape, src, root, root_whose, ident, example, JS_UNDEFINED);
}

static JSValue concolic_derived(JSContext *ctx, const char *shape, const char *src, const char *root,
                                unsigned root_whose, char *ident, JSValue example)
{
    return concolic_derived_shaped(ctx, shape, src, root, root_whose, ident, example, JS_UNDEFINED);
}

static JSValue concolic_derived_shaped(JSContext *ctx, const char *shape, const char *src, const char *root,
                                       unsigned root_whose, char *ident, JSValue example, JSValueConst lead)
{
    /* A candidate run substitutes one source with a breakout. Checked here, at the one place every source mint
       goes through, so a source installed as a plain property value (location.hash, document.cookie) is
       substituted too. */
    if (deliv_find(src) >= 0) {   /* a further delivery, before the search's bytes: it carries them inside */
        int row = src_row(src, strlen(src));

        DCHECK(row >= 0 && g_srcs[row].deliver == SRC_DELIVER_CROSS_DOCUMENT_MESSAGE,
               "a further delivery was read at a source no component declared a cross-document message's: only a "
               "message's data and origin are delivered this way");
        (void)row;
        JS_FreeValue(ctx, example);
        free(ident);
        return deliver_structured(ctx, deliv_find(src));
    }
    if (gbase_find(src) >= 0 && (!cand_verifying() || mint_is_source_read(shape, src))) {
        /* A base the path's gates compose onto, which the payload does not ride; under a verification the
           read is the source with those bytes as its example, as the candidate's is. */
        JS_FreeValue(ctx, example);
        if (cand_verifying())
            return concolic_alloc_shaped(ctx, shape, src, root, root_whose, ident, gate_read(ctx, gbase_find(src)),
                                         lead);
        free(ident);
        return gate_read(ctx, gbase_find(src));
    }
    if (cand_matches(src) && (!cand_verifying() || mint_is_source_read(shape, src))) {
        /* `example` is owned by this call whichever value comes back, and the payload replaces it: a source
           under substitution reads the attacker's bytes, not what the address held. A verification's read is
           the source itself with those bytes as its example (cand_verifying). */
        JS_FreeValue(ctx, example);
        if (cand_verifying())
            return concolic_alloc_shaped(ctx, shape, src, root, root_whose, ident,
                                         concolic_deliver(ctx, src, root, g_cand_bytes), lead);
        free(ident);
        return concolic_deliver(ctx, src, root, g_cand_bytes);
    }
    return concolic_alloc_shaped(ctx, shape, src, root, root_whose, ident, example, lead);
}

/* A source read, the root of every identity. Its identity is its provenance, because nothing derived it. A
   source with no provenance has no identity either, which keeps both arms of every branch over it. */
/* Whether this host explores. One statement, because every consequence is one decision: an unset global
   becomes unknown server-injected input rather than a ReferenceError, and a browser value the attacker
   controls becomes a source rather than the plain string the address computed. A host that does not explore
   gets the browser's own answers, as a conformance run checks. The value semantics are installed regardless;
   this decides only whether a source is minted.
   "Not declared yet" is a third state, not a default: a value minted once for a realm's lifetime (the
   Navigator members) keeps whichever answer stood when the realm's intrinsics ran, so a host must declare
   before it builds a realm, and a seam reached earlier crashes by name instead of silently deciding gates
   that should fork. */
enum { SOURCE_OVERLAY_UNDECLARED = 0, SOURCE_OVERLAY_BROWSER_ONLY, SOURCE_OVERLAY_EXPLORING };
static int g_source_overlay;

static JSValue source_mint(JSContext *ctx, const char *shape, const char *src, const char *root,
                          ConcolicRootWhose whose, unsigned types, JSValue example) {
    const char *f[1];

    /* The one place a source decides whether it mints, so no source carries its own copy of the rule: a host
       that does not explore (the person's observed world, a conformance run) reads the value the browser
       computed, which is the example, and mints nothing. A source with no concrete value is one only a solving
       instance composes (an orphan drive's argument, a forced reply, the tool's typing), so it is asserted. */
    DCHECK(g_source_overlay != SOURCE_OVERLAY_UNDECLARED,
           "a source was minted before this host said whether it explores — see concolic_source_wrap");
    if (g_source_overlay != SOURCE_OVERLAY_EXPLORING) {
        DCHECKF(!JS_IsUndefined(example), "the source `%s` was read in a host that does not explore with no value "
                "the browser computed: only a solving instance composes a source no world supplies", src);
        return example;
    }

    DCHECKF(types != 0 && !(types & ~(unsigned)CONCOLIC_TYF_ALL),
            "the source `%s` was minted with the type set 0x%x, which is empty or holds a bit that is no "
            "ECMAScript language type", src ? src : "(no src)", types);
    /* A primitive example is what a declared algorithm computed, and that declaration fixes its type. */
    DCHECKF(types != CONCOLIC_TYF_ALL || whose != CONCOLIC_WHOSE_WORLD || JS_IsUndefined(example) ||
                JS_IsObject(example),
            "the environment value `%s` was minted holding a primitive example and stating every type, so each "
            "equality and typeof test over it forks an arm no world takes. State the types its declaration "
            "fixes: core/idl_lang_types.h answers a Web IDL member, and an ECMAScript algorithm names its own",
            src ? src : "(no src)");

    /* A source's shape names a hole, in braces, asserted at the one mint every source goes through: the
       address scan tells an unknown's bytes from the page's by them (endpoint.c's kv_has_hole), so an unbraced
       source would be read as the page's literal. */
    DCHECK(shape != NULL && strchr(shape, '{') != NULL,
           "a SOURCE was minted with a display shape that names no hole — a shape carries its provenance in "
           "braces, which is how the address scan tells an unknown from the page's bytes. Spell the shape as "
           "the src in braces (core/frame/location.h is the pattern); a shape that is not simply `{src}` is "
           "fine as long as it names its hole");
    /* Concretize-on-pin, at the mint where `src` is the value's own identity, which is what makes it one of the
       two places a pin may be read: a later read of a pinned source returns the pinned bytes, so a later branch
       on it is decided by running the real predicate. concolic_derived must not ask, because an arithmetic or
       builtin result carries its operand's `src`, and `+location.hash` would get the operand's string. An
       injected-state member is minted at every read, so without this the arm that proved
       `__FLAGS.role === "admin"` would keep composing `/api/user` from the logged-out example. The other read
       site is concolic_example, for a value the page already holds, under the same `src_self` precondition.
       After the candidate test: a re-fire delivering the attacker's bytes at this source must not be shadowed
       by a pin. */
    if (!src_delivered(src)) {
        JSValue pv = JS_UNINITIALIZED;

        if (g_probed_n) probed_read(src);
        if (src) pv = pin_of(ctx, src);
        if (!JS_IsUninitialized(pv)) {
            JS_FreeValue(ctx, example);
            return pv;
        }
        /* A proposed source stays unknown and reads its proposal as its example. A getter computed its example
           from its component's read, which answered the component's proposal: the two are one witness. */
        pv = prop_of(ctx, src);
        if (!JS_IsUninitialized(pv)) {
#if APICLIENT_DEV
            APICLIENT_UNPRICED_BLOCK {
                int row = src_row(src, strlen(src));

                DCHECKF(row < 0 || !g_srcs[row].getter || str_value_eq(ctx, pv, example),
                        "the getter `%s` computed an example from its component's proposal that is not the "
                        "proposal the string domain filed for its read", src);
            }
#endif
            JS_FreeValue(ctx, example);
            example = pv;
        }
        /* A co-source of the candidate's search answers the bytes it holds in this world: the value an
           attacker's reproduction leaves it at. Pinned, so every later read and branch agrees with them, and so
           the fire states them as a gate and verifies under it (solve.c's fire_observed). A co-source the path
           pinned, or filed substring or tuple facets on, is a gate already (concolic_path_gates,
           concolic_path_heads) and never reaches here.
           Named residual. Not covered: a co-source whose path filed only a bound (a relational comparison of
           the String), which is read here as its example. Next diff builds: the composition (compose_capture) composing a value
           inside the bound. Absence shows as: a parked search with co-sources whose candidates' runway stops at a
           relational branch over a co-source. */
        if (co_find(src) >= 0 && (!g_probed_n || probed_row(src) < 0)) {
            size_t len;
            const char *b;
            int wrote;

            /* An absent component (URL §4.1's null query or fragment) is what the reproduction's address
               leaves it at too. */
            if (JS_IsNull(example)) {
                wrote = concolic_pin_store(src, src, CONCOLIC_LIT_NULL, "null", JS_CONCOLIC_EQ_STRICT);
                DCHECK(wrote, "a co-source's strict null pin wrote nothing");
                return pin_of(ctx, src);
            }
            DCHECK(JS_IsString(example),
                   "a co-source's read carries an example that is neither null nor a String — cobase_row admits "
                   "address components and the navigable's name only, which are null or Strings");
            b = JS_ToCStringLen(ctx, &len, example);
            CHECK(b != NULL, "concolic: OOM reading a co-source's bytes");
            DCHECK(strlen(b) == len, "a co-source's bytes hold a NUL, which a pin's spelling cannot carry");
            wrote = concolic_pin_store(src, src, CONCOLIC_LIT_STRING, b, JS_CONCOLIC_EQ_STRICT);
            JS_FreeCString(ctx, b);
            DCHECK(wrote, "a co-source's strict String pin wrote nothing");
            (void)wrote;
            JS_FreeValue(ctx, example);
            return pin_of(ctx, src);
        }
    }
    /* The tie `concolic_exotic_get`'s pin arm asserts. A candidate re-fire skips the arm deliberately, so a
       pinned source then reaches the mint and concolic_derived returns the attacker's bytes. */
    DCHECK(src_delivered(src) || !src || !concolic_src_pinned(src),
           "a source this flow had PINNED reached the ordinary source mint on a path no candidate is "
           "substituting — `pin_of` answered NO PIN for a path `concolic_src_pinned` says is pinned, so the "
           "two tests over one chain have diverged and this read is about to mint an unknown for a value the "
           "flow has already determined");
    /* The pin arm answers a bare primitive, so an address composed from a source re-read after its pin is not
       concolic and endpoint.h's bar reads it as concrete, while the same source held in a page variable stays
       concolic. Deleting the arm is not the fix: the primitive concretizes every later operation, not only
       branches, and decide.c's refinement is keyed by the predicate, so a later `x === "guest"` is still forked.
       `concrete` is the right class for such an address: the pin's bytes are a literal the page's own predicate
       spelled, which a parse can state (endpoint.h's ENDPOINT_WITNESS_CLASSES banner), so the work that banner
       poses is the solver keeping more values unknown. */
    /* Named residual. Not covered: a pin whose operand is concrete by this engine's design rather than spelled
       by the page (the principal, `location.origin`, is concrete for URL building), whose bytes no parse of the
       bundle states. Next diff: a mark at `literal_tok` separating an operand this engine models as concrete
       from one the page spelled, carried through `concolic_pin`'s `kind` pair rather than as a value class.
       How its absence shows: an emitted address resting on a pin whose bytes occur in no script the run
       fetched. The population is unmeasured. */
    f[0] = src;
    /* A source read is its own root, stated once here rather than spelled by every component that owns a
       source. `whose`, by contrast, is a parameter because it cannot be derived here: `{orphan…}` and
       `{__FLAGS.role}` reach this line identically, and only the reading component knows which it is. */
    {
    /* Whose unknown this is, stated after both arms that answer a non-concolic (the pin above, the candidate
       substitution in concolic_derived), since a mark before them would have no record. It rides the root,
       `src` itself here, so the mask is empty exactly when the root is NULL. */
        JSValue r = concolic_derived(ctx, shape, src, root, src ? (1u << whose) : 0u,
                                     concolic_ident_compose("s", f, 1), example);
        /* Every type is the unstated set (`ty` 0), so one representation says a value takes any type. */
        if (types != CONCOLIC_TYF_ALL) concolic_type_state(r, cty_of_tyf(types));
        /* …and its own identity, the precondition the pin arm above stands on, recorded as `src_self` so a seam
           that holds the value long after the mint (the CSS cascade, reading an attribute's concolic value) can ask. */
        pin_src_names_self(r);
#if APICLIENT_DEV
        /* …and that the write happened: `example_state_of`'s DETERMINED arm stands on `src_self`, and a source
           mint that did not set it would answer CONCOLIC_EX_NONE for a value this flow later pins. The writer
           returns void and both its guards are legitimate states, so the check is here, where the uncovered case
           is in hand. */
        {
            const Concolic *rc = JS_GetConcolicRecord(r);
            DCHECK(!rc || !CSRC(rc) || rc->src_self,
                   "a SOURCE read was minted carrying its own provenance and no claim that the provenance "
                   "NAMES it — `src_self` is what concolic_example's DETERMINED arm tests, so this value will "
                   "answer NONE for a pin taken over its own source and every address composed from it will "
                   "report a shape where this flow proved a literal");
        }
        /* …and that a non-concolic answer is one of the two determinations (a pin or a candidate substitution),
           the contract every consumer reads off the return; the two early returns are invisible in the
           signature, so a consumer must not assert that a source mint is always concolic. Stated over the whole
           function rather than this path, so it survives a reordering of the arms. */
        DCHECK(concolic_is(r) || src_delivered(src) || concolic_src_pinned(src),
               "the source mint answered a value that is not concolic for a source this flow has NEITHER "
               "pinned NOR substituted a candidate at — the two early returns above are the only arms "
               "entitled to answer a plain value, so this is a derivation that lost the triple and every "
               "branch over it is about to be DECIDED where both worlds are still open");
#endif
        return r;
    }
}

JSValue concolic_new(JSContext *ctx, const char *shape, const char *src, ConcolicRootWhose whose,
                     unsigned types, JSValue example) {
    return source_mint(ctx, shape, src, src, whose, types, example);
}

JSValue concolic_new_rooted(JSContext *ctx, const char *shape, const char *src, const char *root,
                            const char *ident, ConcolicRootWhose whose, unsigned types, JSValue example) {
    const char *f[1] = { src };
    char *read = concolic_ident_compose("s", f, 1);
    JSValue r;

    DCHECK(root != NULL && *root, "a rebuilt source was minted with no delivery root");
    CHECK(read != NULL, "concolic: OOM naming a rebuilt value's source read");
    /* The sent value's own read of `src` is that source again, pins and all. A derivation of it is the datum
       its identity names, never a read of the source it was derived from, so it is rebuilt as that
       derivation: one identity, one example along the path. */
    if (ident && !strcmp(ident, read)) {
        free(read);
        return source_mint(ctx, shape, src, root, whose, types, example);
    }
    free(read);
    read = ident ? reclaim_strdup(ident) : NULL;
    CHECK(!ident || read, "concolic: OOM copying a rebuilt value's identity");
    r = concolic_derived(ctx, shape, src, root, src ? (1u << whose) : 0u, read, example);
    if (concolic_is(r) && types != CONCOLIC_TYF_ALL) concolic_type_state(r, cty_of_tyf(types));
    return r;
}

int concolic_is(JSValueConst v) {
    return JS_IsConcolic(v);
}

const char *concolic_shape_c(JSValueConst v) {
    Concolic *c = JS_GetConcolicRecord(v);
    return c ? c->shape : NULL;
}

const char *concolic_src_c(JSValueConst v) {
    Concolic *c = JS_GetConcolicRecord(v);
    return c ? CSRC(c) : NULL;
}

/* A property over the whole root set (concolic.h has the two questions). The walk is paid at the join:
 * `derived_root_whose` unions the operands' masks wherever `derived_root_join` unions their names, so this is a
 * field read, and whose each member is is never recovered from its name.
 *
 * `_all` is not vacuously true on the empty set: a value with no root has mask 0, and `0 == (1u << whose)` is
 * false, which is the only sound answer. Spelled as equality with the single bit, because "no other bit set" is
 * true of the empty mask. */
int concolic_root_whose_any(JSValueConst v, ConcolicRootWhose whose) {
    DCHECK(whose >= 0 && whose < CONCOLIC_WHOSE_COUNT,
           "a property over a value's root set was asked about a provenance that is not a member of "
           "concolic.h's CONCOLIC_ROOT_WHOSE — the mask carries one bit per member, so a question outside the "
           "list reads a bit no mint can ever set and answers NO for every value in the program");
    return (root_whose_of(v) & (1u << whose)) ? 1 : 0;
}

int concolic_root_whose_all(JSValueConst v, ConcolicRootWhose whose) {
    DCHECK(whose >= 0 && whose < CONCOLIC_WHOSE_COUNT,
           "a property over a value's root set was asked about a provenance that is not a member of "
           "concolic.h's CONCOLIC_ROOT_WHOSE — the mask carries one bit per member, so a question outside the "
           "list reads a bit no mint can ever set and answers NO for every value in the program");
    return root_whose_of(v) == (1u << whose) ? 1 : 0;
}

const char *concolic_root_c(JSValueConst v) {
    Concolic *c = JS_GetConcolicRecord(v);
    return c ? c->root : NULL;
}

int concolic_root_every(JSValueConst v, int (*member)(const char *p, size_t n)) {
    const char *root = concolic_root_c(v), *p;
    size_t n;
    int i;

    DCHECK(member != NULL, "a property over a value's root members was asked with no property");
    if (!root) return 0;
    for (i = 0; root_member(root, i, &p, &n); i++)
        if (!member(p, n)) return 0;
    return 1;
}

int concolic_root_some(JSValueConst v, int (*member)(const char *p, size_t n)) {
    const char *root = concolic_root_c(v), *p;
    size_t n;

    DCHECK(member != NULL, "a property over a value's root members was asked with no property");
    if (!root) return 0;
    for (int i = 0; root_member(root, i, &p, &n); i++)
        if (member(p, n)) return 1;
    return 0;
}

const char *concolic_ident_c(JSValueConst v) {
    Concolic *c = JS_GetConcolicRecord(v);
    if (c && !c->ident) nameless_carry(c);
    return c ? c->ident : NULL;
}

/* The predicate a branch over this value asks about (see the field). The fallback to the value's own identity
   is the answer, not a default: every non-negation is the predicate a branch over it tests. */
const char *concolic_branch_ident_c(JSValueConst v) {
    Concolic *c = JS_GetConcolicRecord(v);
    if (!c) return NULL;
    DCHECK(c->br_key == NULL || c->ident != NULL,
           "a value names another predicate as its branch key while having no identity of its own — the two "
           "are composed from the same operand at one mint, so one present without the other is a negation "
           "whose own derivations would collide with something else's");
    if (!c->ident) nameless_carry(c);
    return c->br_key ? c->br_key : c->ident;
}

/* …and the polarity: 0 = this value is that predicate, 1 = its complement. Applied to the arm, never to the
   key, so `if (p)` and `if (!p)` are one constraint entry with two answers. */
int concolic_branch_neg(JSValueConst v) {
    Concolic *c = JS_GetConcolicRecord(v);
    if (!c) return 0;
    DCHECK(c->br_neg == 0 || c->br_neg == 1,
           "a value carries a branch polarity that is neither itself nor its complement — the field is one "
           "bit written at one mint, so a third value is a record some other write reached");
    DCHECK(c->br_neg == 0 || c->br_key != NULL,
           "a value carries a polarity against NO predicate — a complement is a fact about something, so a "
           "1 with no key would flip the arm of a branch keyed by this value's own identity and answer every "
           "later test of it backwards");
    return c->br_neg;
}


/* The example this flow may still believe: where the forced sibling drops a contradicted example, so only
 * gate-dependent values degrade to a shape while gate-independent ones stay concrete.
 *
 * What is dropped is the value the branch tested and nothing behind it: `if (cfg.admin)` over a loaded `false`,
 * taken true, says nothing about what `cfg.admin` was computed from. So the fact is keyed by the value's
 * `ident`, not its `src`, which a derived value shares with its operand. It is checked here, not at the mint,
 * because a value built before the branch has an example correct for both arms; a value built after reads
 * through here on the contradicting arm and gets none. A value this engine cannot spell keeps its example:
 * there is nowhere to file a per-flow fact (its arm is still marked FORCED).
 *
 * A proof outranks an observation, so concretize-on-pin is asked first: a value materialised into a page
 * variable before its gate (`var role = q("role"); if (role === "admin") fetch("…?role=" + role)`) is never
 * re-minted. This is a pin answering the example, not an example becoming a pin: the value stays concolic and
 * every later branch still forks. The pin must be this flow's and about this value (`src_self`), as at
 * concolic_pin_bytes. Where nothing is pinned the cost is two predicates (`g_pin_any`, `src_self`). */
/* Which of the four the accessor will answer: one decision, read by `concolic_example` to mint and by
   `concolic_example_state` to report, so the value and the fact about it cannot disagree (concolic.h says
   what each answer obliges). The pin entry is handed back from the same `cons_find` that decided DETERMINED.
   What this flow has proved is asked before what it was handed. No candidate guard is needed: a substituted
   source is never a concolic (concolic_deliver returns plain bytes), so there is no record to ask about.
   `*ppin` is borrowed from the constraint chain and dead at the next `cons_entry` (the head grows by realloc);
   the one caller mints from it on the next line, and pin_mint writes no constraint and runs no page code. */
static ConcolicExState example_state_of(const Concolic *c, const Cons **ppin)
{
    *ppin = NULL;
    if (!c) return CONCOLIC_EX_NONE;
    if (g_pin_any && c->src_self && CSRC(c)) {
        const Cons *p = cons_find(CSRC(c));
        /* `val` is the determination and `ppin` is not: concolic_pin files a loose equality's holding
           arm without writing a value, so an entry is often present with nothing pinned (`pin_of`'s test). */
        if (p && p->val) { *ppin = p; return CONCOLIC_EX_DETERMINED; }
    }
    /* A source this path's string domain proposed an example for answers it in place of the one it contradicted
       (concolic_propose_step), handed back as the entry holding it. */
    if (g_prop_any && c->src_self && CSRC(c)) {
        const Cons *p = cons_find(CSRC(c));

        if (p && p->prop) { *ppin = p; return CONCOLIC_EX_HELD; }
    }
    if (!c->ex_has) return CONCOLIC_EX_NONE;
    if (g_ex_contra_any && c->ident) {
        const Cons *e = cons_find(c->ident);
        if (e && e->ex_contra) return CONCOLIC_EX_CONTRADICTED;
    }
    /* The source's type facet is this path's proof too: a gate that excluded the example's type disproved it. */
    if (tyf_out_of(c) & c->ex_tyf) return CONCOLIC_EX_CONTRADICTED;
    return CONCOLIC_EX_HELD;
}

void concolic_hold_undefined(JSValueConst v) {
    Concolic *c = JS_GetConcolicRecord(v);

    DCHECK(c != NULL, "an undefined example was held on a value that is not a concolic");
    DCHECK(c != NULL && !c->ex_has && JS_IsUndefined(c->example),
           "an undefined example was held on a source that already holds one — the absent mint is the one "
           "caller and mints with none, so a held example here is a second producer stating what one read "
           "answered");
    if (!c) return;
    c->ex_has = 1;   /* `example` is already JS_UNDEFINED: the presence bit is the whole write */
    c->ex_tyf = CONCOLIC_TYF_UNDEFINED;
}

/* The record's example as this flow may believe it: 1 with `*out` owned where the decision carries bytes (HELD,
   DETERMINED), 0 with `*out` = JS_UNDEFINED where it has none (NONE, CONTRADICTED). A held `undefined` answers 1,
   so presence is the return and never the value. Every reader of a record's example goes through here; the
   field itself is read only by this switch and by asserts about what a mint stored. */
static int record_example(JSContext *ctx, const Concolic *c, JSValue *out)
{
    const Cons *pin;

    *out = JS_UNDEFINED;
    switch (example_state_of(c, &pin)) {
    /* The two dereferencing arms are asserted across the seam: their operands come from example_state_of, so
       an edit there answering DETERMINED with no entry, or HELD with no record, aborts here naming the arm. */
    case CONCOLIC_EX_DETERMINED:
        DCHECK(pin != NULL,
               "the example state answered DETERMINED and handed back no constraint entry — the pin's bytes "
               "and the claim that there is one come out of ONE lookup precisely so the mint below cannot be "
               "asked to spell a determination nobody found");
        *out = pin_mint(ctx, (ConcolicLit)pin->valkind, pin->val);
        return 1;
    case CONCOLIC_EX_HELD:
        DCHECK(c != NULL,
               "the example state answered HELD for a value that carries no concolic record — HELD is a claim "
               "about a record's own `example` field, so an operand with no record can only be NONE and this "
               "arm would be reading one that does not exist");
        if (pin) {
            DCHECK(pin->prop != NULL, "the example state answered HELD with an entry that holds no proposal");
            *out = JS_NewString(ctx, pin->prop);
            CHECK(!JS_IsException(*out), "concolic: OOM spelling a proposal");
            return 1;
        }
        *out = JS_DupValue(ctx, c->example);
        return 1;
    /* No bytes to show. NONE (nothing was computed) and CONTRADICTED (a gate on this path disproved it) owe a
       caller different work, which is why concolic_example_state exists; absence is the sound value for both. */
    case CONCOLIC_EX_NONE:
    case CONCOLIC_EX_CONTRADICTED:
        break;
    }
    return 0;
}

/* …and its presence alone, minting nothing, for a reader that needs no bytes. */
static int record_example_held(const Concolic *c)
{
    const Cons *pin;
    ConcolicExState st = example_state_of(c, &pin);

    return st == CONCOLIC_EX_HELD || st == CONCOLIC_EX_DETERMINED;
}

JSValue concolic_example(JSContext *ctx, JSValueConst v) {
    Concolic *c = JS_GetConcolicRecord(v);
    JSValue ex;

    record_example(ctx, c, &ex);
    return ex;
}

/* …and the same decision, reported (concolic.h has the four answers and what each obliges). */
ConcolicExState concolic_example_state(JSValueConst v) {
    const Concolic *c = JS_GetConcolicRecord(v);
    const Cons *pin;

    return example_state_of(c, &pin);
}

/* See concolic.h. example_state_of hands back an entry with HELD only from its proposal arm. */
int concolic_example_proposed(JSValueConst v) {
    const Concolic *c = JS_GetConcolicRecord(v);
    const Cons *pin;

    return example_state_of(c, &pin) == CONCOLIC_EX_HELD && pin != NULL;
}

/* This flow took an arm the value's own example says a real session does not take (see the accessor above for
   the cost, and decide.c for who says so). It shares the map with the pins but is keyed by a
   concolic_ident_compose output rather than a plain source path. The two are disjoint in every spelling this
   engine produces, though only by encoding, not by a byte a path cannot contain; a collision would set
   `ex_contra` on another name's entry, degrading that value to a shape, never fabricating one, and never
   touching `val`, `excl` or `bnd`. Idempotent: a path cannot un-take an arm. */
void concolic_contradict_example(const char *ident) {
    DCHECK(ident != NULL,
           "a contradicted example was recorded against a value with no identity — there would be nowhere to "
           "file a PER-FLOW fact, and filing it under anything else would silence a value in flows that never "
           "proved anything about it. The caller checks for the identity and leaves the example alone");
    cons_entry(ident)->ex_contra = 1;
    g_ex_contra_any = 1;
}

void concolic_set_example(JSContext *ctx, JSValueConst v, JSValue example) {
    Concolic *c = JS_GetConcolicRecord(v);
    if (!c) { JS_FreeValue(ctx, example); return; }
    DCHECK(!c->ty || JS_IsUndefined(example) || (cty_of_concrete(example) & c->ty),
           "an example of a type outside the value's stated type set was attached after its mint — the mint's "
           "algorithm fixes the type in every world, this run's world among them");
    JS_FreeValue(ctx, c->example);
    c->example = example;   /* consume */
    c->ex_has = !JS_IsUndefined(example);
    c->ex_tyf = (uint16_t)tyf_of_example(ctx, example);
#if APICLIENT_DEV
    APICLIENT_UNPRICED_BLOCK { mint_example_note(ctx, c, __FILE__, __LINE__); }
#endif
}

static char *cstr_dup(JSContext *ctx, JSValueConst v) {   /* concrete operand -> its string form (heap copy) */
    const char *s = JS_ToCString(ctx, v);
    char *r = reclaim_strdup(s ? s : "");
    if (s) JS_FreeCString(ctx, s);
    return r;
}

/* The example of a sum or concatenation: the interpreter's own `+` (JS_ApplyAdd, js_add_slow) run on the two
   examples, which example_operable has made primitives, so it runs no page code. §13.15.3
   ApplyStringOrNumericBinaryOperator decides its own arm (step 1.c); §22.1.3.5 String.prototype.concat has
   ToString'd its pieces (steps 3 and 5.a), so for it both are §7.1.19 ToString'd first and the `+` takes the
   string arm. A TypeError (a BigInt beside a Number, ToString of a Symbol) is the example's world reaching no
   answer: the result has no example and the throw is not the page's. Borrowed operands; owned result, or
   JS_UNDEFINED for "no example". */
static JSValue example_add(JSContext *ctx, JSConcolicAddOp op, JSValueConst exa, JSValueConst exb)
{
    JSValue a, b, r;

    if (op == JS_CONCOLIC_ADD_CONCAT) {
        a = JS_ToString(ctx, exa);
        b = JS_IsException(a) ? JS_EXCEPTION : JS_ToString(ctx, exb);
    } else {
        a = JS_DupValue(ctx, exa);
        b = JS_DupValue(ctx, exb);
    }
    r = JS_IsException(a) || JS_IsException(b) ? JS_EXCEPTION : JS_ApplyAdd(ctx, a, b);
    JS_FreeValue(ctx, a);
    JS_FreeValue(ctx, b);
    if (!JS_IsException(r)) return r;
    JS_FreeValue(ctx, JS_GetException(ctx));
    return JS_UNDEFINED;
}

/* A concatenation where either operand is concolic yields a derived concolic. `op` names which spec algorithm
   is concatenating (JSConcolicAddOp in quickjs.h); matches js_add_slow's stack effect (both operands freed,
   result in sp[-2]).
   The shape is display(a)++display(b) for both arms, a function of the operand shapes alone, because .key_name
   spells an unknown property key with it: `obj[x+1] = v` must write the slot `obj[x+1]` later reads, whether
   or not an example is known in that flow.
   The example applies §13.15.3's step 1.c test to the examples, which are concrete values this engine
   computed, so `concolic(5) + 3` gives 8, not "53". Steps 1.a and 1.b are not performed here (js_add_slow
   calls this before any coercion); the assert inside names the trampoline that owes them. The concolic result
   is the same either way: provenance, shape and identity, and a later branch still forks. */
uint32_t concolic_utf8_units(const char *s, size_t n)
{
    uint32_t u = 0;

    for (size_t i = 0; i < n; i++) {
        unsigned char b = (unsigned char)s[i];

        if ((b & 0xC0) != 0x80) u += b >= 0xF0 ? 2 : 1;
    }
    return u;
}

/* The code units of ToString of an example this engine holds (a String, Number, Boolean, null or undefined:
   example_operable's set, which runs no page code). */
static uint32_t example_units(JSContext *ctx, JSValueConst ex)
{
    size_t n = 0;
    const char *t;
    uint32_t u;

    /* A String's code units are its length (§6.1.4 The String Type), read without flattening it. */
    if (JS_IsString(ex)) return JS_StringUnits(ex);
    t = JS_ToCStringLen(ctx, &n, ex);

    CHECK(t != NULL, "concolic: an example's string form could not be read");
    u = concolic_utf8_units(t, n);
    JS_FreeCString(ctx, t);
    return u;
}

/* How many runs `c`'s piece table holds: a concatenation's kept count, any other value's list. */
static uint64_t piece_count(const Concolic *c)
{
    return cat_is(c) ? c->cat_pieces : (uint64_t)c->piece_n;
}

/* `r` is the string concatenation of `a` (whose example is `ua` code units) and `b` (`ub`): its pieces are theirs,
   in order, found through the operands it keeps (pieces_each): a concolic with recorded pieces gives them, any
   other concolic is one piece of its units owned by itself (a run of no units where its example is empty), and a
   concrete operand gives none. Only a concolic `r` holds them; a candidate re-fire's plain String carries none. */
static void pieces_concat(JSValueConst r, JSValueConst a, uint32_t ua, JSValueConst b, uint32_t ub)
{
    Concolic *c = JS_GetConcolicRecord(r);
    uint64_t n = 0;

    if (!c) return;
    DCHECK(cat_is(c) && !c->piece_known, "a concatenation's pieces were recorded twice, or over no operands");
    for (int i = 0; i < 2; i++) {
        const Concolic *k = JS_GetConcolicRecord(i ? b : a);
        uint64_t m = !k ? 0 : k->piece_known ? piece_count(k) : 1;

        n = n > UINT64_MAX - m ? UINT64_MAX : n + m;
    }
    c->cat_units[0] = ua;
    c->cat_units[1] = ub;
    c->cat_pieces = n;
    c->piece_known = 1;
}

/* Each run of `c`'s piece table that meets units `[from, to]`, in order and with its offset in `c`'s example, to
   `fn`, until `fn` answers nonzero, which is returned: a run of units where it overlaps `[from, to)`, an empty run
   where it lies in `[from, to]`. Operands wholly outside the window are stepped over by their kept units, so the
   cost is the depth plus the runs met. `c` has recorded pieces. */
static int pieces_each(const Concolic *c, uint32_t from, uint32_t to, PieceFn fn, void *ud)
{
    typedef struct { JSValueConst v; const Concolic *k; uint32_t base, units; } PieceItem;
    PieceItem *st = NULL;
    size_t n = 0, cap = 0;
    int stop = 0;

    DCHECK(c && c->piece_known, "a piece walk was asked of a value that records no pieces");
#define PIECES_PUSH(V, K, B, U)                                                                       \
    do {                                                                                              \
        if (n == cap) {                                                                               \
            cap = cap ? 2 * cap : 32;                                                                 \
            st = reclaim_realloc(st, cap * sizeof *st);                                               \
            CHECK(st, "concolic: OOM walking a concatenation's pieces");                              \
        }                                                                                             \
        st[n].v = (V); st[n].k = (K); st[n].base = (B); st[n++].units = (U);                          \
    } while (0)
    PIECES_PUSH(JS_UNDEFINED, c, 0, cat_is(c) ? c->cat_units[0] + c->cat_units[1] : 0);
    while (n && !stop) {
        PieceItem t = st[--n];
        JSUnknownPiece p;

        if (t.k && t.k->piece_known && cat_is(t.k)) {
            uint32_t at = t.base + t.k->cat_units[0];

            DCHECKF(t.k == c || t.k->cat_units[0] + t.k->cat_units[1] <= t.units, "an operand's pieces end at unit %u, "
                    "past the %u its example spelled where it was kept", t.k->cat_units[0] + t.k->cat_units[1], t.units);
            if (t.k != c && (t.base > to || t.base + t.units < from)) continue;
            for (int i = 1; i >= 0; i--) {
                const Concolic *s = t.k->cat_val >> i & 1 ? JS_GetConcolicRecord(t.k->cat_op[i]) : NULL;

                if (s) PIECES_PUSH(t.k->cat_op[i], s, i ? at : t.base, t.k->cat_units[i]);
            }
            continue;
        }
        if (t.k && t.k->piece_known) {   /* a slice's own list */
            for (int i = 0; i < t.k->piece_n && !stop; i++) {
                p = t.k->piece[i];
                p.offset += t.base;
                if (p.length ? p.offset < to && from < p.offset + p.length : from <= p.offset && p.offset <= to)
                    stop = fn(ud, &p);
            }
            continue;
        }
        memset(&p, 0, sizeof p);
        p.example = true;
        p.offset = t.base;
        p.length = t.units;
        p.unknown = t.v;   /* borrowed: a receiver that keeps it duplicates it */
        if (p.length ? p.offset < to && from < p.offset + p.length : from <= p.offset && p.offset <= to)
            stop = fn(ud, &p);
    }
#undef PIECES_PUSH
    free(st);
    return stop;
}

/* An operand's own length lower bound in a concatenation: a concolic's facet, a concrete String's length, and 0
   for a concrete non-String, whose ToString this does not compute. */
static uint32_t len_lo_operand(JSContext *ctx, JSValueConst v)
{
    const Concolic *c = JS_GetConcolicRecord(v);

    if (c) return c->len_lo;
    return JS_IsString(v) ? example_units(ctx, v) : 0;
}

/* `r` is the concatenation of `a` and `b` in every world: its bound is the sum of theirs, saturated. */
static void len_lo_concat(JSContext *ctx, JSValueConst r, JSValueConst a, JSValueConst b)
{
    Concolic *c = JS_GetConcolicRecord(r);
    uint64_t lo;

    if (!c) return;
    DCHECK(c->len_lo == 0, "a concatenation's length bound was written twice");
    lo = (uint64_t)len_lo_operand(ctx, a) + len_lo_operand(ctx, b);
    c->len_lo = lo > UINT32_MAX ? UINT32_MAX : (uint32_t)lo;
#if APICLIENT_DEV
    APICLIENT_UNPRICED_BLOCK
    if (concolic_example_present(r)) {
        JSValue ex = concolic_example(ctx, r);

        DCHECKF(!JS_IsString(ex) || example_units(ctx, ex) >= c->len_lo,
                "a concatenation's length bound %u exceeds its own example's %u code units — the bound holds in "
                "every world, this run's included", c->len_lo, JS_IsString(ex) ? example_units(ctx, ex) : 0);
        JS_FreeValue(ctx, ex);
    }
#endif
}

int concolic_string_nonempty(JSValueConst v)
{
    const Concolic *c = JS_GetConcolicRecord(v);

    DCHECK(c != NULL, "a String's length facet was asked of a value that is not a concolic");
    return c != NULL && c->len_lo > 0 && cty_of_operand(v) == CTY_STRING;
}

/* The code units of an unknown's example, or UINT32_MAX where this flow holds none (a run then never covers
   it whole). */
static uint32_t unknown_units(JSContext *ctx, JSValueConst u)
{
    JSValue ex;
    uint32_t n;

    if (!concolic_is(u)) return JS_IsString(u) ? example_units(ctx, u) : UINT32_MAX;
    if (!concolic_example_present(u)) return UINT32_MAX;
    ex = concolic_example(ctx, u);
    n = JS_IsString(ex) ? example_units(ctx, ex) : UINT32_MAX;
    JS_FreeValue(ctx, ex);
    return n;
}

/* `r` is the slice [from, to) of `s`, a range crossing pieces: its pieces are `s`'s clipped to the range and
   shifted to it, a partly covered run keeping its unknown at a later `image_pos`. */
typedef struct { JSContext *ctx; JSUnknownPiece *pc; int n; uint32_t from, to; } PieceClip;
static int piece_clip_one(void *ud, const JSUnknownPiece *q)
{
    PieceClip *k = ud;
    uint32_t lo = q->offset > k->from ? q->offset : k->from;
    uint32_t hi = q->offset + q->length < k->to ? q->offset + q->length : k->to;
    JSUnknownPiece *g = realloc(k->pc, (size_t)(k->n + 1) * sizeof *g);

    CHECK(g, "concolic: OOM recording which unknown owns which units of a slice");
    k->pc = g;
    memset(&g[k->n], 0, sizeof g[k->n]);
    g[k->n].example = true;
    g[k->n].offset = lo - k->from;
    g[k->n].length = hi - lo;
    g[k->n].image_pos = q->image_pos + (lo - q->offset);
    g[k->n].unknown = JS_DupValue(k->ctx, q->unknown);
    k->n++;
    return 0;
}

static void pieces_clip(JSContext *ctx, JSValueConst r, JSValueConst s, uint32_t from, uint32_t to)
{
    Concolic *rc = JS_GetConcolicRecord(r);
    const Concolic *sc = JS_GetConcolicRecord(s);
    PieceClip k = { ctx, NULL, 0, from, to };

    if (!rc || !sc || !sc->piece_known) return;
    DCHECK(!rc->piece_known, "a slice's pieces were recorded twice");
    /* Named residual: a slice lists the runs its range meets. Not covered: a slice of a concatenation derived
       from itself holds a list as long as the runs its range meets, not the operands it spans. Next diff: a slice
       keeps its receiver and range, and its runs are the receiver's walked over the range. How its absence
       shows: memory per slice that grows with the runs of a long range. */
    pieces_each(sc, from, to, piece_clip_one, &k);
    rc->piece = k.pc;
    rc->piece_n = k.n;
    rc->piece_known = 1;
}

/* The class every code unit of `c`'s String lies in (Concolic.unit_class), owned. NULL where it states none. */
static UnitClass *value_unit_class(const Concolic *c)
{
    return c->unit_class ? uc_dup(c->unit_class) : NULL;
}

/* Whether two classes share no code unit. */
static int uc_disjoint(const UnitClass *x, const UnitClass *y)
{
    int i = 0, j = 0;

    while (i < x->n && j < y->n) {
        if (x->r[2 * i + 1] < y->r[2 * j]) i++;
        else if (y->r[2 * j + 1] < x->r[2 * i]) j++;
        else return 0;
    }
    return 1;
}

/* Whether `a` and `b`, at least one an unknown, are Strings in every world that hold different code units in
   every world: a String with a unit outside the other's class, or two classes that share no unit where one of
   the two is never empty. */
static int strings_differ_by_class(JSContext *ctx, JSValueConst a, JSValueConst b)
{
    const Concolic *ca = JS_GetConcolicRecord(a);
    const Concolic *cb = JS_GetConcolicRecord(b);
    UnitClass *ka, *kb;
    int differ = 0;

    DCHECK(ca || cb, "a class comparison was asked of two values neither of which is unknown");
    if ((ca ? cty_of_operand(a) != CTY_STRING : !JS_IsString(a)) ||
        (cb ? cty_of_operand(b) != CTY_STRING : !JS_IsString(b)))
        return 0;
    ka = ca ? value_unit_class(ca) : NULL;
    kb = cb ? value_unit_class(cb) : NULL;
    if (ca && cb) {
        differ = ka && kb && uc_disjoint(ka, kb) && (ca->len_lo > 0 || cb->len_lo > 0);
    } else if (ka || kb) {
        size_t n = 0;
        const char *t = JS_ToCStringLen(ctx, &n, ca ? b : a);

        CHECK(t != NULL, "concolic: OOM reading a String compared with an unknown");
        differ = !uc_holds_all(ka ? ka : kb, t, n);
        JS_FreeCString(ctx, t);
    }
    free(ka);
    free(kb);
    return differ;
}

/* The page's own bytes of a String concatenation's spelling: the `*plen` before its first hole into `*pre` and the
   `*slen` after its last into `*suf`, both owned windows (spell_range). ECMAScript §13.15.3
   ApplyStringOrNumericBinaryOperator step 1.c.iii returns the string-concatenation of the operands' Strings, so
   every value of `c` begins with the first run and ends with the second. 0 where `c` is no concatenation, or
   where a run holds a WTF-8 surrogate, whose units the UTF-8 spelling of a compared String does not reproduce. */
static int concat_affixes(const Concolic *c, char **pre, size_t *plen, char **suf, size_t *slen)
{
    size_t n, i;

    if (!c || c->ty != CTY_STRING || !cat_is(c)) return 0;
    n = spell_len(c);
    *plen = c->cat_plen;
    *slen = c->cat_slen;
    DCHECKF(*plen <= n && *slen <= n - *plen, "a concatenation's page bytes before its first hole (%zu) and after "
            "its last (%zu) overlap in its %zu-byte spelling", *plen, *slen, n);
    *pre = spell_range(c, 0, *plen, NULL);
    *suf = spell_suffix(c, *slen);
    for (i = 0; i < *plen; i++)
        if ((unsigned char)(*pre)[i] == 0xED) goto surrogate;
    for (i = 0; i < *slen; i++)
        if ((unsigned char)(*suf)[i] == 0xED) goto surrogate;
    return 1;
surrogate:
    free(*pre);
    free(*suf);
    return 0;
}

/* Whether `a` and `b`, at least one a String concatenation over an unknown, hold different code units in every
   world because their page-written ends disagree: a concrete String that does not begin with the concatenation's
   first run, does not end with its last, or is shorter than the two together; or two concatenations whose first
   runs, or whose last runs, disagree over the bytes both hold. §7.2.11 SameValueNonNumber step 4 is then false in
   every world. */
static int strings_differ_by_affix(JSContext *ctx, JSValueConst a, JSValueConst b)
{
    const Concolic *ca = JS_GetConcolicRecord(a);
    const Concolic *cb = JS_GetConcolicRecord(b);
    size_t ap = 0, as = 0, bp = 0, bs = 0, n = 0, p, s;
    char *pa = NULL, *sa = NULL, *pb = NULL, *sb = NULL;
    int ha = concat_affixes(ca, &pa, &ap, &sa, &as), hb = concat_affixes(cb, &pb, &bp, &sb, &bs), differ = 0;
    const char *t;

    if (ha && hb) {
        p = ap < bp ? ap : bp;
        s = as < bs ? as : bs;
        differ = memcmp(pa, pb, p) != 0 || memcmp(sa + as - s, sb + bs - s, s) != 0;
    } else if (ha ? !cb && JS_IsString(b) : hb && !ca && JS_IsString(a)) {
        const char *pre = ha ? pa : pb, *suf = ha ? sa : sb;

        p = ha ? ap : bp;
        s = ha ? as : bs;
        t = JS_ToCStringLen(ctx, &n, ha ? b : a);
        CHECK(t != NULL, "concolic: OOM reading a String compared with a concatenation");
        differ = n < p + s || memcmp(t, pre, p) != 0 || memcmp(t + n - s, suf, s) != 0;
        JS_FreeCString(ctx, t);
    }
    if (ha) { free(pa); free(sa); }
    if (hb) { free(pb); free(sb); }
    return differ;
}

/* The identity a String names as a property key: the value it is the string form of (str_of), else its own. */
static const char *string_form_ident(const Concolic *c)
{
    return c->str_of ? c->str_of : c->ident;
}

/* Whether `a` and `b`, Strings in every world, differ in length in every world: one is a concatenation spelling
   the other in a hole beside bytes of the page's own, so each of its values is the other's with at least one more
   code unit (§13.15.3 ApplyStringOrNumericBinaryOperator step 1.c.iii's string-concatenation), and §7.2.11
   SameValueNonNumber step 4 is false in every world. */
static int strings_differ_by_length(JSValueConst a, JSValueConst b)
{
    const Concolic *ca = JS_GetConcolicRecord(a);
    const Concolic *cb = JS_GetConcolicRecord(b);

    if (!ca || !cb || cty_of_operand(a) != CTY_STRING || cty_of_operand(b) != CTY_STRING) return 0;
    for (int side = 0; side < 2; side++) {
        const Concolic *c = side ? cb : ca, *u = side ? ca : cb;
        int spelled = 0;
        CatDag d;

        /* Page bytes beside the holes, and a hole (a leaf of the distinct operands) spelling `u`. */
        if (!cat_is(c) || !string_form_ident(u) || c->cat_pbytes == 0) continue;
        cat_dag(c, &d);
        for (size_t i = 0; i < d.n && !spelled; i++)
            for (int j = 0; j < 2 && !spelled; j++) {
                const Concolic *h = d.node[i]->cat_val >> j & 1 ? JS_GetConcolicRecord(d.node[i]->cat_op[j]) : NULL;

                spelled = h && !cat_is(h) && string_form_ident(h) &&
                          strcmp(string_form_ident(h), string_form_ident(u)) == 0;
            }
        cat_dag_free(&d);
        if (spelled) return 1;
    }
    return 0;
}

/* Whether `a` and `b`, Strings in every world, differ in every world because one states a lead
   (concolic_state_url_component) and the other is none of its values: a concrete String the lead's kind excludes
   (not beginning with the lead, the lead alone, or empty), or an unknown never
   empty whose page-written first unit is another, or whose class holds no unit equal to the lead. §7.2.11
   SameValueNonNumber step 4 is then false. */
static int strings_differ_by_lead(JSContext *ctx, JSValueConst a, JSValueConst b)
{
    for (int side = 0; side < 2; side++) {
        JSValueConst uv = side ? b : a, ov = side ? a : b;
        const Concolic *u = JS_GetConcolicRecord(uv);
        const Concolic *o = JS_GetConcolicRecord(ov);
        size_t p = 0, sl = 0, tn = 0;
        const char *t;
        UnitClass *k;
        int differ;

        if (!u || !u->lead || cty_of_operand(uv) != CTY_STRING) continue;
        if (!o) {
            if (!JS_IsString(ov)) continue;
            t = JS_ToCStringLen(ctx, &tn, ov);
            CHECK(t != NULL, "concolic: OOM reading a String compared with a URL component");
            differ = tn == 0 ? u->lead_kind == URL_LEAD_ALWAYS
                             : (unsigned char)t[0] != u->lead || (tn == 1 && u->lead_kind == URL_LEAD_GETTER);
            JS_FreeCString(ctx, t);
            if (differ) return 1;
            continue;
        }
        if (cty_of_operand(ov) != CTY_STRING) continue;
        {
            char *pre = NULL, *suf = NULL;
            int has = concat_affixes(o, &pre, &p, &suf, &sl), led = has && p > 0;

            differ = led && (unsigned char)pre[0] != u->lead;
            if (has) { free(pre); free(suf); }
            if (differ) return 1;
            if (!led && o->len_lo == 0) continue;
        }
        k = value_unit_class(o);
        differ = k && !uc_has(k, u->lead);
        free(k);
        if (differ) return 1;
    }
    return 0;
}

/* `r` is a slice of the String `u`, so each of its code units is one of `u`'s: it lies in `u`'s class. */
static void slice_class_state(JSContext *ctx, JSValueConst r, JSValueConst u)
{
    Concolic *c = JS_GetConcolicRecord(r);
    const Concolic *uc = JS_GetConcolicRecord(u);
    UnitClass *k = uc ? value_unit_class(uc) : NULL;

    if (!c || !k) { free(k); return; }
    DCHECK(!cat_is(c) && c->unit_class == NULL, "a slice's class was stated twice, or over holes");
    c->unit_class = k;
#if APICLIENT_DEV
    APICLIENT_UNPRICED_BLOCK
    if (concolic_example_present(r)) {
        JSValue ex = concolic_example(ctx, r);
        size_t n = 0;
        const char *e = JS_IsString(ex) ? JS_ToCStringLen(ctx, &n, ex) : NULL;

        DCHECKF(e != NULL && uc_holds_all(k, e, n), "a slice's example %s has a code unit outside the class of the "
                "String it was sliced from", e ? e : "(not a String)");
        if (e) JS_FreeCString(ctx, e);
        JS_FreeValue(ctx, ex);
    }
#else
    (void)ctx;
#endif
}

/* What concolic_piece_slice's range meets: an empty run inside it, a run it overlaps without lying inside, or the
   one run it lies inside. The walk stops at the first two, which decide the answer alone. */
typedef struct { uint32_t from, to; int empty, partial; JSUnknownPiece inside; int has_inside; } PieceRange;
static int piece_range_one(void *ud, const JSUnknownPiece *p)
{
    PieceRange *r = ud;

    if (!p->length) { r->empty = 1; return 1; }
    if (r->from < p->offset || r->to > p->offset + p->length) { r->partial = 1; return 1; }
    r->inside = *p;
    r->has_inside = 1;
    return 0;
}

JSValue concolic_piece_slice(JSContext *ctx, JSValueConst s, uint32_t from, uint32_t to, JSValue example)
{
    const Concolic *c = JS_GetConcolicRecord(s);
    PieceRange m = { from, to, 0, 0, { 0 }, 0 };
    const JSUnknownPiece *p = &m.inside;
    JSValueConst ops[3];
    JSValue r;

    if (!c || !c->piece_known || to <= from) { JS_FreeValue(ctx, example); return JS_UNINITIALIZED; }
    /* An unknown whose example is empty lies in the range where its place does, either end included: its bytes
       in another world are among the range's, so the range is neither one piece's nor the page's own. A run the
       range overlaps without lying inside makes it no one piece's either. */
    pieces_each(c, from, to, piece_range_one, &m);
    if (m.empty || m.partial) { JS_FreeValue(ctx, example); return JS_UNINITIALIZED; }
    /* Units no piece owns are the page's own bytes, so a range of them alone is those bytes. */
    if (!m.has_inside) {
        if (JS_IsString(example)) return example;
        JS_FreeValue(ctx, example);
        return JS_UNINITIALIZED;
    }
    DCHECK(p->offset <= from && to <= p->offset + p->length,
           "a slice was answered by a piece its range does not lie inside");
    if (p->image_pos == 0 && from == p->offset && to == p->offset + p->length &&
        p->length == unknown_units(ctx, p->unknown)) {
        JS_FreeValue(ctx, example);
        return JS_DupValue(ctx, p->unknown);
    }
    ops[0] = p->unknown;
    ops[1] = JS_NewInt32(ctx, (int32_t)(p->image_pos + from - p->offset));
    ops[2] = JS_NewInt32(ctx, (int32_t)(p->image_pos + to - p->offset));
    r = concolic_new_derived(ctx, "§22.1.3.22 String.prototype.slice", ops, 3, example);
    if (concolic_is(r)) {
        concolic_type_state(r, CTY_STRING);
        slice_class_state(ctx, r, p->unknown);
    }
    return r;
}

/* The union of two classes, owned; NULL where either states nothing. */
static UnitClass *uc_union(const UnitClass *x, const UnitClass *y)
{
    UnitBits *b;
    UnitClass *k;

    if (!x || !y) return NULL;
    b = ub_new();
    ub_add_class(b, x);
    ub_add_class(b, y);
    k = uc_of_bits(b);
    free(b);
    return k;
}

/* The class of the units the WTF-8 bytes `p` spell, owned; NULL where that is every unit. */
static UnitClass *uc_of_wtf8(const char *p)
{
    UnitBits *b = ub_new();
    size_t n = strlen(p), at = 0;
    uint32_t u[2];
    UnitClass *k;

    while (at < n) {
        int m = wtf8_units(p, n, &at, u);

        ub_add(b, u[0], u[0]);
        if (m == 2) ub_add(b, u[1], u[1]);
    }
    k = uc_of_bits(b);
    free(b);
    return k;
}

/* One side's aggregate facts, as cat_facts composes them: a page literal (owned `all`), a hole (a value that is no
   concatenation: one hole of its whole shape), or a concatenation's own. */
typedef struct { size_t len, plen, slen, pbytes; int holes; const UnitClass *all, *tail, *hcls; UnitClass *own; } CatFacts;
static CatFacts cat_side_facts(const Concolic *c, int i)
{
    CatFacts f = { 0, 0, 0, 0, 0, NULL, NULL, NULL, NULL };
    const Concolic *k = c->cat_val >> i & 1 ? JS_GetConcolicRecord(c->cat_op[i]) : NULL;

    if (!k) {
        f.len = f.plen = f.slen = f.pbytes = strlen(c->cat_lit);
        f.all = f.own = uc_of_wtf8(c->cat_lit);
        return f;
    }
    f.holes = 1;
    f.len = spell_len(k);
    f.all = k->unit_class;
    if (!cat_is(k)) {
        f.tail = f.hcls = k->unit_class;
        return f;
    }
    f.plen = k->cat_plen;
    f.slen = k->cat_slen;
    f.pbytes = k->cat_pbytes;
    f.tail = k->tail_class;
    f.hcls = k->cat_hole_class;
    return f;
}

/* A concatenation's aggregate facts over its holes and page bytes, from its sides' (Concolic.cat_plen and the
   classes beside it): a constant per mint, never a walk. A class is NULL where it states nothing, which a union
   keeps. */
static void cat_facts(Concolic *c)
{
    CatFacts a = cat_side_facts(c, 0), b = cat_side_facts(c, 1);

    DCHECK(a.holes || b.holes, "a concatenation has no hole: one operand is concolic");
    c->cat_plen = a.holes ? a.plen : size_sat_add(a.len, b.plen);
    c->cat_slen = b.holes ? b.slen : size_sat_add(a.slen, b.len);
    c->cat_pbytes = size_sat_add(a.pbytes, b.pbytes);
    c->unit_class = uc_union(a.all, b.all);
    c->tail_class = a.holes ? uc_union(a.tail, b.all) : b.tail ? uc_dup(b.tail) : NULL;
    c->cat_hole_class = !a.holes ? (b.hcls ? uc_dup(b.hcls) : NULL)
                        : !b.holes ? (a.hcls ? uc_dup(a.hcls) : NULL) : uc_union(a.hcls, b.hcls);
    free(a.own);
    free(b.own);
}

/* `r` is the string concatenation of `a` and `b` whose display cat_compose composed as `shape`, `len` spelled bytes
   with `lead` and `dig` (consumed): it keeps its concolic operands by reference and the concrete one's spelling
   `lit`. Written at the mint, before `r` is reachable by anything but its hook, and never after. */
static void cat_install(JSContext *ctx, JSValueConst r, JSValueConst a, JSValueConst b, const char *lit,
                        const char *shape, size_t len, char *lead, uint8_t *dig)
{
    Concolic *c = JS_GetConcolicRecord(r);

    if (!c) {   /* a candidate re-fire delivered the attacker's bytes, a plain String */
        free(lead);
        free(dig);
        return;
    }
    DCHECK(!c->cat_val && !c->cat_lit && !c->cat_lead && !c->cat_dig && !c->unit_class && !c->tail_class,
           "a concatenation's operands were installed twice, or onto a value its own mint did not make");
    DCHECKF(!strcmp(c->shape, shape), "a concatenation was minted with the display `%s`, not the composed `%s`",
            c->shape, shape);
    DCHECK(concolic_is(a) || concolic_is(b), "a concatenation was installed over two concrete operands");
    DCHECK(!!lit == !(concolic_is(a) && concolic_is(b)),
           "a concatenation's page bytes were given where both operands are concolic, or withheld where one is not");
    if (concolic_is(a)) { c->cat_op[0] = JS_DupValue(ctx, a); c->cat_val |= 1; }
    if (concolic_is(b)) { c->cat_op[1] = JS_DupValue(ctx, b); c->cat_val |= 2; }
    if (lit) {
        c->cat_lit = reclaim_strdup(lit);
        CHECK(c->cat_lit, "concolic: OOM keeping a concatenation's page bytes");
    }
    c->shape_len = len;
    c->cat_lead = lead;
    c->cat_dig = dig;
    DCHECKF(len <= CONCOLIC_SHAPE_SPELL_MAX ? !lead && !dig && strlen(c->shape) == len : lead && dig,
            "a concatenation of %zu spelled bytes keeps its lead and digest exactly when it is longer than its "
            "display may spell", len);
    cat_facts(c);
}

/* One page literal of a replace's receiver: each unit kept or replaced into `out`, its units counted into `*own`
   and the units they become into `*bound`. */
static void unit_map_page(const char *p, UnitBits *del, UnitBits *out, uint32_t rlen, int unicode, uint64_t *own,
                          uint64_t *bound)
{
    size_t i = 0, n = strlen(p);
    uint32_t u[2];
    int k, j;

    *own = *bound = 0;
    while (i < n) {
        k = wtf8_units(p, n, &i, u);
        for (j = 0; j < k; j++, (*own)++) {
            if (unicode && u[j] >= 0xD800 && u[j] <= 0xDFFF) ub_add(out, u[j], u[j]);
            else if (ub_has(del, u[j])) *bound += rlen;
            else { ub_add(out, u[j], u[j]); (*bound)++; }
        }
    }
}

/* `x + y * m` over counts, saturating at UINT64_MAX. */
static uint64_t count_madd(uint64_t x, uint64_t y, uint64_t m)
{
    if (y && m > (UINT64_MAX - x) / y) return UINT64_MAX;
    return x + y * m;
}

/* JSConcolicHooks.string_unit_map. Each character of `recv` in the set becomes `rep`, every other is kept, so a
   unit of `r` is one of `rep`'s, one of `recv`'s own bytes outside the set, or one a hole's class holds outside
   it. Under the u or v flag a match is a code point, so a surrogate unit may be half of a pair the set does not
   hold and only the set's other units are certain to be replaced. The length bound counts `recv`'s own units
   (each kept, or replaced by `rep`'s) and its holes' (`len_lo` less its own units), these where every hole unit
   is kept or becomes at least one unit. The call is the replace only where the receiver is a String in every
   world, since §7.3.3 GetV reads the method off that type's prototype. */
void concolic_string_unit_map(JSContext *ctx, JSValueConst r, JSValueConst recv, const uint32_t *pairs, int n,
                              int unicode, JSValueConst rep)
{
    Concolic *c = JS_GetConcolicRecord(r);
    const Concolic *rc = JS_GetConcolicRecord(recv);
    UnitBits *del, *out, *hk;
    uint32_t u[2], rlen;
    uint64_t own = 0, bound = 0, holes_lo;
    const UnitClass *hc;
    const char *t;
    size_t tn = 0, i;
    int k, j, keep = 1;

    if (!c || !rc || cty_of_operand(recv) != CTY_STRING) return;
    DCHECK(!cat_is(c) && c->unit_class == NULL && c->len_lo == 0,
           "a replace's result was minted with holes, a class or a length bound before its unit map stated them");
    del = ub_new();
    out = ub_new();
    for (k = 0; k < n; k++) {
        uint32_t lo = pairs[2 * k], hi = pairs[2 * k + 1];

        DCHECKF(lo <= hi && (k == 0 || pairs[2 * k - 1] < lo), "the character set's pair %d is not sorted", k);
        if (!unicode) ub_add(del, lo, hi);
        else {
            if (lo <= 0xD7FF) ub_add(del, lo, hi < 0xD7FF ? hi : 0xD7FF);
            if (hi >= 0xE000) ub_add(del, lo > 0xE000 ? lo : 0xE000, hi);
        }
    }
    t = JS_ToCStringLen(ctx, &tn, rep);
    CHECK(t != NULL, "concolic: OOM reading a replacement String");
    rlen = concolic_utf8_units(t, tn);
    for (i = 0; i < tn;) {
        k = wtf8_units(t, tn, &i, u);
        for (j = 0; j < k; j++) ub_add(out, u[j], u[j]);
    }
    JS_FreeCString(ctx, t);
    /* The page's units: each distinct literal of the receiver's operands once, counted as often as it is spelled. */
    if (cat_is(rc)) {
        CatDag d;

        cat_dag(rc, &d);
        for (size_t q = 0; q < d.n; q++) {
            uint64_t lo, lb;

            if (!d.node[q]->cat_lit) continue;
            unit_map_page(d.node[q]->cat_lit, del, out, rlen, unicode, &lo, &lb);
            own = count_madd(own, lo, d.mult[q]);
            bound = count_madd(bound, lb, d.mult[q]);
        }
        cat_dag_free(&d);
    }
    /* The holes' units: one class for them all, the union a concatenation keeps or the value's own. */
    hc = cat_is(rc) ? rc->cat_hole_class : rc->unit_class;
    hk = ub_new();
    if (hc) ub_add_class(hk, hc);
    else ub_add(hk, 0, 0xFFFF);
    for (j = 0; j < 1024; j++) {
        keep &= !(hk->w[j] & del->w[j]);
        out->w[j] |= hk->w[j] & ~del->w[j];
    }
    if (unicode && ub_next(hk, 0xD800, 1) <= 0xDFFF) keep = 0;
    free(hk);
    holes_lo = rc->len_lo > own ? rc->len_lo - own : 0;
    if (keep || (!unicode && rlen >= 1)) bound = count_madd(bound, holes_lo, 1);
    /* A lower bound past a count's width is cut to it, which still bounds below. */
    c->len_lo = bound > UINT32_MAX ? UINT32_MAX : (uint32_t)bound;
    c->unit_class = uc_of_bits(out);
    free(del);
    free(out);
    if (!c->ty) concolic_type_state(r, CTY_STRING);
    DCHECKF(c->ty == CTY_STRING, "a replace's result over a String receiver was typed %u", (unsigned)c->ty);
#if APICLIENT_DEV
    APICLIENT_UNPRICED_BLOCK
    if (concolic_example_present(r)) {
        JSValue ex = concolic_example(ctx, r);
        const char *e = JS_IsString(ex) ? JS_ToCStringLen(ctx, &tn, ex) : NULL;

        DCHECKF(e != NULL && example_units(ctx, ex) >= c->len_lo &&
                (!c->unit_class || uc_holds_all(c->unit_class, e, tn)),
                "a replace's unit map does not hold its own example: length bound %u, class %s, example %s",
                c->len_lo, c->unit_class ? "stated" : "none", e ? e : "(not a String)");
        if (e) JS_FreeCString(ctx, e);
        JS_FreeValue(ctx, ex);
    }
#endif
}

/* JSConcolicHooks.string_domain: the domain key_domain_of states, the prefix spelled from the shape's bytes
   before its first hole and the tail from `tail_class` (every unit where it states none); or, for a String
   whose whole shape is one hole with a stated class, no prefix and that class. A prefix holding a WTF-8
   surrogate is refused, since its units would not survive the UTF-8 decode that spells it. */
int concolic_string_domain(JSContext *ctx, JSValueConst v, JSValue *prefix, uint64_t tail_ascii[2], int *tail_wide)
{
    const Concolic *c = key_domain_of(v);
    const UnitClass *tail;
    size_t n = 0, i;
    char *pre = NULL;

    *prefix = JS_UNDEFINED;
    if (c) {
        n = c->cat_plen;
        tail = c->tail_class;
    } else {
        c = JS_GetConcolicRecord(v);
        if (!c || c->ty != CTY_STRING || cat_is(c) || !c->unit_class) return 0;
        tail = c->unit_class;
    }
    if (n) pre = cat_prefix(c);
    for (i = 0; i < n; i++)
        if ((unsigned char)pre[i] == 0xED) { free(pre); return 0; }
    *prefix = JS_NewStringLen(ctx, pre ? pre : "", n);
    free(pre);
    CHECK(JS_IsString(*prefix), "concolic: OOM spelling a String domain's prefix");
    tail_ascii[0] = tail_ascii[1] = 0;
    *tail_wide = 0;
    if (!tail) {
        tail_ascii[0] = tail_ascii[1] = ~0ull;
        *tail_wide = 1;
        return 1;
    }
    for (int k = 0; k < tail->n; k++) {
        uint32_t lo = tail->r[2 * k], hi = tail->r[2 * k + 1], u;

        for (u = lo; u <= hi && u < 0x80; u++) tail_ascii[u >> 6] |= 1ull << (u & 63);
        if (hi >= 0x80) *tail_wide = 1;
    }
    return 1;
}

/* JSConcolicHooks.string_class: `r`, minted by an algorithm whose every result lies in the `n` sorted inclusive
   code-unit pairs, is a String in every world whose one hole holds only those units. */
void concolic_string_class(JSContext *ctx, JSValueConst r, const uint32_t *pairs, int n)
{
    Concolic *c = JS_GetConcolicRecord(r);
    UnitBits *b;

    (void)ctx;
    DCHECK(c != NULL && !cat_is(c) && c->unit_class == NULL,
           "a String class was stated of a value that is not a fresh derivation, or stated twice");
    b = ub_new();
    for (int k = 0; k < n; k++) ub_add(b, pairs[2 * k], pairs[2 * k + 1]);
    c->unit_class = uc_of_bits(b);
    free(b);
    if (!c->ty) concolic_type_state(r, CTY_STRING);
    DCHECKF(c->ty == CTY_STRING, "a String class was stated of a value typed %u", (unsigned)c->ty);
#if APICLIENT_DEV
    APICLIENT_UNPRICED_BLOCK
    if (concolic_example_present(r) && c->unit_class) {
        JSValue ex = concolic_example(ctx, r);
        size_t tn = 0;
        const char *e = JS_IsString(ex) ? JS_ToCStringLen(ctx, &tn, ex) : NULL;

        DCHECKF(!JS_IsString(ex) || (e && uc_holds_all(c->unit_class, e, tn)),
                "an algorithm's result lies outside the code-unit class it states: example %s", e ? e : "?");
        if (e) JS_FreeCString(ctx, e);
        JS_FreeValue(ctx, ex);
    }
#endif
}

void concolic_state_url_component(JSContext *ctx, JSValueConst v, char lead, UrlLead kind, const uint32_t *pairs,
                                  int n)
{
    Concolic *c = JS_GetConcolicRecord(v);
    UnitBits *b;

    DCHECK(c != NULL && !cat_is(c) && c->unit_class == NULL && !c->lead,
           "a URL component's domain was stated of a value that is not a fresh unknown, or stated twice");
    if (!c->ty) concolic_type_state(v, CTY_STRING);
    DCHECKF(c->ty == CTY_STRING, "a URL component's domain was stated of a value typed %u", (unsigned)c->ty);
    b = ub_new();
    for (int k = 0; k < n; k++) ub_add(b, pairs[2 * k], pairs[2 * k + 1]);
    DCHECK(ub_has(b, (unsigned char)lead), "a URL component's lead is a unit its own percent-encode set takes");
    c->unit_class = uc_of_bits(b);
    free(b);
    c->lead = (uint8_t)lead;
    c->lead_kind = (uint8_t)kind;
#if APICLIENT_DEV
    APICLIENT_UNPRICED_BLOCK
    if (concolic_example_present(v)) {
        JSValue ex = concolic_example(ctx, v);
        size_t tn = 0;
        const char *e = JS_IsString(ex) ? JS_ToCStringLen(ctx, &tn, ex) : NULL;

        DCHECKF(e && (tn == 0 ? kind != URL_LEAD_ALWAYS
                              : tn >= (kind == URL_LEAD_GETTER ? 2u : 1u) && e[0] == lead &&
                                    uc_holds_all(c->unit_class, e, tn)),
                "a URL component's example `%s` is no value of a component of kind %d after `%c`",
                e ? e : "(not a String)", (int)kind, lead);
        if (e) JS_FreeCString(ctx, e);
        JS_FreeValue(ctx, ex);
    }
#else
    (void)ctx;
#endif
}

/* The byte length of the first `k` code units of the WTF-8 bytes `s` (`n` of them), or (size_t)-1 where the
   k-th unit is the first half of a pair or `s` holds fewer. */
static size_t wtf8_units_prefix(const char *s, size_t n, uint32_t k)
{
    size_t i = 0;
    uint32_t got = 0, u[2];

    while (got < k && i < n) got += (uint32_t)wtf8_units(s, n, &i, u);
    return got == k ? i : (size_t)-1;
}

/* JSConcolicHooks.string_keep_prefix: the page's first `k` units of `recv`'s domain prefix, concatenated with
   §22.1.3.22 String.prototype.slice's derivation of `r` from `k`, whose example is the same slice of `r`'s. */
JSValue concolic_string_keep_prefix(JSContext *ctx, JSValue r, JSValueConst recv, uint32_t k)
{
    const Concolic *c = key_domain_of(recv);
    JSValue kv = JS_NewUint32(ctx, k), ex = JS_UNDEFINED, rest, page, out;
    size_t pb, en = 0, eb;
    const char *e = NULL;
    char *pre;
    Concolic *rc;

    DCHECK(c != NULL && concolic_is(r), "a replace's kept prefix was asked of a receiver that states no domain");
    pre = cat_prefix(c);
    pb = wtf8_units_prefix(pre, c->cat_plen, k);
    if (pb == (size_t)-1) { free(pre); return r; }
    if (concolic_example_present(r)) {
        JSValue rx = concolic_example(ctx, r);

        e = JS_IsString(rx) ? JS_ToCStringLen(ctx, &en, rx) : NULL;
        JS_FreeValue(ctx, rx);
        eb = e ? wtf8_units_prefix(e, en, k) : (size_t)-1;
        DCHECKF(!e || (eb != (size_t)-1 && eb == pb && !memcmp(e, pre, pb)),
                "a replace's example does not begin with the %u units its receiver's domain fixes", (unsigned)k);
        if (e && eb != (size_t)-1) ex = JS_NewStringLen(ctx, e + eb, en - eb);
        if (e) JS_FreeCString(ctx, e);
    }
    rest = concolic_string_method(ctx, r, "slice", 1, (JSValueConst *)&kv, ex);
    rc = JS_GetConcolicRecord(rest);
    if (rc && !rc->ty) concolic_type_state(rest, CTY_STRING);
    /* §22.1.3.22 slice from `k`: each unit of the rest is one of `r`'s, and it is `k` units shorter. */
    if (rc) {
        const Concolic *whole = JS_GetConcolicRecord(r);

        slice_class_state(ctx, rest, r);
        DCHECK(rc->len_lo == 0, "a replace's kept rest was minted with a length bound");
        rc->len_lo = whole->len_lo > k ? whole->len_lo - k : 0;
    }
    page = JS_NewStringLen(ctx, pre, pb);
    free(pre);
    CHECK(JS_IsString(page), "concolic: OOM spelling a replace's kept prefix");
    out = concolic_string_concat(ctx, page, rest);
    JS_FreeValue(ctx, r);
    return out;
}

const char *concolic_hole_ident(JSValueConst v, size_t start, size_t end)
{
    const Concolic *c = JS_GetConcolicRecord(v);
    size_t at = 0;

    if (!c) return NULL;
    DCHECK(start <= end && end <= spell_len(c), "a hole's identity was asked of bytes outside the value's spelling");
    if (!cat_is(c)) return start == 0 && end == spell_len(c) ? concolic_ident_c(v) : NULL;
    /* Descend into the side whose bytes hold the window, by kept lengths, to the leaf whose bytes it is. */
    for (;;) {
        const Concolic *next = NULL;

        for (int i = 0; i < 2; i++) {
            const Concolic *k = c->cat_val >> i & 1 ? JS_GetConcolicRecord(c->cat_op[i]) : NULL;
            size_t l = k ? spell_len(k) : strlen(c->cat_lit);

            if (at <= start && end - at <= l) {
                if (k && !cat_is(k)) return at == start && end - at == l ? concolic_ident_c(c->cat_op[i]) : NULL;
                next = k;
                break;
            }
            at = size_sat_add(at, l);
        }
        if (!next) return NULL;
        c = next;
    }
}

char *concolic_shape_root(JSValueConst v, size_t start, size_t end)
{
    const Concolic *c = JS_GetConcolicRecord(v);
    JSValueConst *met = NULL;
    size_t n = 0, cap = 0, at = 0;
    char *out;

    DCHECK(c != NULL && start < end && end <= spell_len(c),
           "a shape's root was asked of a value that is not concolic, or of bytes outside its spelling");
    if (!cat_is(c)) {
        out = c->root ? reclaim_strdup(c->root) : NULL;
        CHECK(!c->root || out, "concolic: OOM copying a shape's root");
        return out;
    }
    /* The window meets whole operands, whose kept root is the join of their holes', and at most two partly at each
       depth, which are descended: the cost is the depth, never the holes. */
    {
        typedef struct { const Concolic *c; size_t at; } Part;
        Part *part = NULL;
        size_t pn = 0, pcap = 0;

#define SHAPE_ROOT_ROOM(arr, len, capv)                                                               \
        do {                                                                                          \
            if ((len) == (capv)) {                                                                    \
                (capv) = (capv) ? 2 * (capv) : 16;                                                    \
                (arr) = reclaim_realloc((arr), (capv) * sizeof *(arr));                               \
                CHECK((arr), "concolic: OOM collecting the holes a spelling's bytes meet");           \
            }                                                                                         \
        } while (0)
        SHAPE_ROOT_ROOM(part, pn, pcap);
        part[pn].c = c;
        part[pn++].at = 0;
        while (pn) {
            Part p = part[--pn];

            at = p.at;
            for (int i = 0; i < 2; i++) {
                const Concolic *k = p.c->cat_val >> i & 1 ? JS_GetConcolicRecord(p.c->cat_op[i]) : NULL;
                size_t l = k ? spell_len(k) : strlen(p.c->cat_lit);

                if (k && at < end && (at > start || l > start - at)) {
                    if (!cat_is(k) || (start <= at && l <= end - at)) {
                        SHAPE_ROOT_ROOM(met, n, cap);
                        met[n++] = p.c->cat_op[i];
                    } else {
                        SHAPE_ROOT_ROOM(part, pn, pcap);
                        part[pn].c = k;
                        part[pn++].at = at;
                    }
                }
                at = size_sat_add(at, l);
            }
        }
#undef SHAPE_ROOT_ROOM
        free(part);
    }
    out = derived_root_join(met, (int)n);
    free(met);
    return out;
}

char *concolic_shape_spell(JSValueConst v, unsigned char **mask)
{
    const Concolic *c = JS_GetConcolicRecord(v);
    size_t n;

    if (!c) { *mask = NULL; return NULL; }
    n = spell_len(c);
    /* Named residual: the address is spelled whole. Not covered: an address derived from a value doubled in a
       loop without end spells more than the host's size type, and this CHECK stops the engine. Next diff:
       endpoint.c lists an address's page pairs and segments over the kept operands, once per distinct leaf
       with its multiplicity, so no consumer spells it whole. How its absence shows: this CHECK on a page that
       sends a request whose address such a loop built. */
    CHECK(n < SIZE_MAX, "concolic: a spelling longer than the host's size type was asked for whole");
    *mask = reclaim_calloc(n + 1, 1);
    CHECK(*mask, "concolic: OOM marking which bytes of a spelling an unknown spells");
    return spell_range(c, 0, n, *mask);
}

char *concolic_page_prefix(JSValueConst v, size_t *n)
{
    const Concolic *c = JS_GetConcolicRecord(v);
    char *out;

    DCHECK(c != NULL, "a page prefix was asked of a value that is not concolic");
    if (cat_is(c)) {
        *n = c->cat_plen;
        return cat_prefix(c);
    }
    *n = 0;
    out = reclaim_strdup("");
    CHECK(out, "concolic: OOM spelling an empty page prefix");
    return out;
}

int concolic_add_hook(JSContext *ctx, JSValue *sp, JSConcolicAddOp op) {
    JSValue a = sp[-2], b = sp[-1];
    int ca = concolic_is(a), cb = concolic_is(b);
    DCHECK(op == JS_CONCOLIC_ADD_PLUS || op == JS_CONCOLIC_ADD_CONCAT,
           "a concatenation reached the concolic derivation without naming which spec algorithm it is — "
           "13.15.3 and 22.1.3.5 disagree about the numeric arm, so an unnamed caller has no answer here");
    CHECK(ca || cb, "the + hook was asked of two operands neither of which is unknown; the engine asks it only "
                    "where an operand carries JS_TAG_CONCOLIC");
    /* §13.15.3 ApplyStringOrNumericBinaryOperator ( leftValue, opText, rightValue ) step 1 over the empty String
       and a String in every world: ToPrimitive and §7.1.19 ToString return a String unchanged, and the
       string-concatenation with no code units is that String, so the result is the unknown operand itself
       and keeps its one record. §22.1.3.5 String.prototype.concat over the same operands is the same String. */
    if (ca != cb && cty_of_operand(ca ? a : b) == CTY_STRING && JS_IsString(ca ? b : a)) {
        JSValueConst u = ca ? a : b;
        size_t kn = 0;
        const char *ks = JS_ToCStringLen(ctx, &kn, ca ? b : a);

        CHECK(ks, "concolic +: OOM reading the concrete operand of a concatenation");
        JS_FreeCString(ctx, ks);
        if (kn == 0) {
            JSValue same = JS_DupValue(ctx, u);

            JS_FreeValue(ctx, a); JS_FreeValue(ctx, b);
            sp[-2] = same;
            return 0;
        }
    }
    /* The string arm taken in every world builds a String of at least the operands' bounds summed, and one past
       JS_STRING_LEN_MAX is a RangeError, so where the bounds already pass it every world throws. Named residual:
       a world whose operands outrun their bounds can cross the limit where the bounds do not; the next diff
       states an upper length bound at the sources (a URL component's, window.name's) and forks the throw where
       it can be reached; until then a concatenation whose held examples pass the limit continues with no
       example (example_add's exception arm) where Chromium throws. */
    if ((op == JS_CONCOLIC_ADD_CONCAT || cty_of_operand(a) == CTY_STRING || cty_of_operand(b) == CTY_STRING) &&
        (uint64_t)len_lo_operand(ctx, a) + len_lo_operand(ctx, b) > JS_STRING_LEN_MAX) {
        JS_FreeValue(ctx, a); JS_FreeValue(ctx, b);
        sp[-2] = sp[-1] = JS_UNDEFINED;
        JS_ThrowStringLengthError(ctx);
        return -1;
    }

    char *shape, *lit = NULL, *lead = NULL;
    uint8_t *dig = NULL;
    size_t slen = 0;
    const char *src = ca ? concolic_src_c(a) : concolic_src_c(b);
    JSValueConst ops[2];
    char *root;
    /* The set of the operands' roots (derived_root_join); `src` stays the first unknown operand's, a different
       fact. */
    ops[0] = a;
    ops[1] = b;
    root = derived_root_join(ops, 2);

    JSValue exa = ca ? concolic_example(ctx, a) : JS_DupValue(ctx, a);
    JSValue exb = cb ? concolic_example(ctx, b) : JS_DupValue(ctx, b);
    /* A concrete operand always has a value, including `undefined`, as in cmp_example: `"a" + undefined` is
       `"aundefined"` and `1 + undefined` is NaN, so absence is asked of the concolic side only. A concolic
       operand's structured example is absent here too: steps 1.a and 1.b would run §7.1.1 ToPrimitive over it,
       which is the page's code (example_operable). */
    int hava = ca ? concolic_example_present(a) && example_operable(exa) : 1;
    int havb = cb ? concolic_example_present(b) && example_operable(exb) : 1;
    JSValue example = JS_UNDEFINED;
    /* A concrete operand is a primitive by the time it reaches here: §7.1.1 over a raw Object runs the page's
       valueOf/toString, which belongs on the ToPrimitive trampoline (do_toprim_tramp)
       before the arm is chosen — `x + {valueOf(){return 5}}` is an addition. */
    DCHECK((ca || example_operable(exa)) && (cb || example_operable(exb)),
           "§13.15.3 steps 1.a and 1.b ToPrimitive both operands first, and a CONCRETE operand reached the "
           "concatenation hook unconverted — it belongs on the ToPrimitive trampoline before the arm is chosen");
    if (hava && havb)
        example = example_add(ctx, op, exa, exb);
    /* Step 1.c is a disjunction, so one String operand decides the string arm whether or not the other has an
       example; the result's shape is then the page's bytes around its operands' holes. */
    /* Whether the string arm is taken in every world, which is what the result's type states: §22.1.3.5's, or
       §13.15.3 step 1.c with an operand that is a String in every world. An example decides the arm for this
       run's shape and not the type in the others. */
    unsigned ta = cty_of_operand(a), tb = cty_of_operand(b);
    int string_fixed = op == JS_CONCOLIC_ADD_CONCAT || ta == CTY_STRING || tb == CTY_STRING;
    int string_arm = string_fixed || (hava && JS_IsString(exa)) || (havb && JS_IsString(exb));
    /* The units each operand's example spells in the result, where both are held: the pieces are placed by
       them. */
    uint32_t ua = string_arm && hava && havb ? example_units(ctx, exa) : 0;
    uint32_t ub = string_arm && hava && havb ? example_units(ctx, exb) : 0;
    JS_FreeValue(ctx, exa); JS_FreeValue(ctx, exb);
    /* The shape, by the arm. On the string arm it is the string the concatenation produced, so
       `"/api/" + cfg.region` renders `/api/{cfg.region}`, the @H provenance the endpoint surface is built from
       (quoting would spell `"/api/"{cfg.region}`). Elsewhere (§13.15.3's numeric arm, or an arm no example
       decides) it is the expression, through derived_operand_shape like every other operator, so a sum
       `0 + {a} + {b}` keeps its operators and `x + 5` stays apart from `x + "5"`. */
    if (string_arm) {
        /* The concrete operand as a concatenation renders it: its own bytes, unquoted. The concolic operands are
           kept by reference (cat_install), so the spelling is composed, not copied. */
        CatSide sa = { NULL, NULL }, sb = { NULL, NULL };

        if (!ca || !cb) {
            lit = cstr_dup(ctx, ca ? b : a);
            CHECK(lit, "concolic +: OOM spelling the concrete operand of a concatenation");
        }
        if (ca) sa.c = JS_GetConcolicRecord(a); else sa.lit = lit;
        if (cb) sb.c = JS_GetConcolicRecord(b); else sb.lit = lit;
        shape = cat_compose(sa, sb, &slen, &lead, &dig);
    } else {
        char *ea = derived_operand_shape(ctx, a), *eb = derived_operand_shape(ctx, b);

        shape = shape_cat(ea, "+", eb);
        free(ea); free(eb);
    }

    char *ident;
    { const char *f[2]; char *ia = ident_of_operand(ctx, a), *ib = ident_of_operand(ctx, b);
      f[0] = ia; f[1] = ib; ident = concolic_ident_compose("+", f, 2); free(ia); free(ib); }

    /* §13.15.3's numeric arm over two values with affine forms (aff_operand admits Numbers only, so step 1.c's
       String test is false for both): the forms add, and a sum whose terms cancel is that constant. */
    ConcolicAffine *af = NULL;
    double konst = 0.0;
    int got = -1;
    {
        AffOperand oa, ob;

        if (op == JS_CONCOLIC_ADD_PLUS && aff_operand(ctx, a, &oa) && aff_operand(ctx, b, &ob))
            got = aff_lin(&oa, 1.0, &ob, 1.0, &af, &konst);
    }
    if (got == 0) {
        JSValue k = aff_constant(ctx, konst, example, "+");

        JS_FreeValue(ctx, example);
        free(ident); free(lit); free(lead); free(dig); free(shape); free(root);
        JS_FreeValue(ctx, a); JS_FreeValue(ctx, b);
        sp[-2] = k;
        return 0;
    }
    if (got == 1) { free(ident); ident = aff_ident(af); }

    JSValue result = concolic_derived_shaped(ctx, shape, src, root, derived_root_whose(ops, 2), ident, example,
                                             string_arm ? JS_UNDEFINED : a);   /* consumes example and ident */
    /* A sum or concatenation is never the source it inherits `src` from, though `x + ""` spells exactly x's
       shape, which concolic_alloc reads as owning: an equality over it must not pin or narrow x. */
    if (concolic_is(result)) ((Concolic *)JS_GetConcolicRecord(result))->src_own = 0;
    read_name_carry(result, ops, 2);
    if (af) aff_attach(result, af);
    if (op == JS_CONCOLIC_ADD_PLUS && !string_arm) pos_shift(result, a, b, 0);
    if (string_arm) {
        cat_install(ctx, result, a, b, lit, shape, slen, lead, dig);   /* consumes lead and dig */
    }
    if (string_arm && hava && havb) pieces_concat(result, a, ua, b, ub);
    if (string_fixed) len_lo_concat(ctx, result, a, b);
    /* §13.15.3 answers a String, a Number or a BigInt; the numeric arm is a Number unless both operands may be
       BigInts (carith_result_types's reading of step 4), and is reached only when neither may be a String. */
    {
        int a_str = !ta || (ta & (CTY_STRING | CTY_OBJECT)), b_str = !tb || (tb & (CTY_STRING | CTY_OBJECT));
        int a_big = !ta || (ta & (CTY_BIGINT | CTY_OBJECT)), b_big = !tb || (tb & (CTY_BIGINT | CTY_OBJECT));
        unsigned numeric = (a_big && b_big) ? CTY_NUMERIC : CTY_NUMBER;

        concolic_type_state(result, string_fixed ? CTY_STRING : (a_str || b_str) ? (CTY_STRING | numeric) : numeric);
    }
    /* `x + ""` and `"" + x`: §13.15.3 step 1.c returns ToString(ToPrimitive(x)) concatenated with nothing, so
       the result is the string form of the one unknown operand. Recorded through a chain, so `(x + "") + ""`
       names `x` too. */
    if (string_arm && ca != cb) {
        JSValueConst u = ca ? a : b, k = ca ? b : a;

        if (JS_IsString(k)) {
            size_t kn = 0;
            const char *ks = JS_ToCStringLen(ctx, &kn, k);

            CHECK(ks, "concolic +: OOM reading the concrete operand of a concatenation");
            if (kn == 0) str_of_record(result, u);
            JS_FreeCString(ctx, ks);
        }
    }
    free(lit); free(shape); free(root);
    JS_FreeValue(ctx, a); JS_FreeValue(ctx, b);
    sp[-2] = result;
    return 0;
}

JSValue concolic_string_concat(JSContext *ctx, JSValue a, JSValue b)
{
    JSValue sp[2] = { a, b }, r;

    DCHECK(JS_IsString(a) || concolic_is(a), "a component concatenated something that is not a string");
    DCHECK(JS_IsString(b) || concolic_is(b), "a component concatenated something that is not a string");
    if (concolic_is(a) || concolic_is(b)) {
        CHECK(!concolic_add_hook(ctx, sp + 2, JS_CONCOLIC_ADD_CONCAT),
              "concolic: a component's concatenation passed the String length limit in every world");
        return sp[0];
    }
    /* Two Strings: §13.15.3 step 1.c's string-concatenation, run by the interpreter's own `+`. */
    r = JS_ApplyAdd(ctx, a, b);
    JS_FreeValue(ctx, a);
    JS_FreeValue(ctx, b);
    CHECK(JS_IsString(r), "concolic: a component's concatenation of two strings could not be allocated");
    return r;
}

/* One concatenation of a walk over kept operands (concolic_propose_hole, concolic_rederive): the record, the side
   the walk is at, and the re-derived side 0 once it is (owned; JS_UNDEFINED before). */
typedef struct { const Concolic *c; int side; JSValue acc; } CatWalk;

static CatWalk *cat_walk_push(CatWalk *st, size_t *n, size_t *cap, const Concolic *c)
{
    if (*n == *cap) {
        *cap = *cap ? 2 * *cap : 8;
        st = reclaim_realloc(st, *cap * sizeof *st);
        CHECK(st, "concolic: OOM walking a concatenation's kept operands");
    }
    st[(*n)++] = (CatWalk){ c, 0, JS_UNDEFINED };
    return st;
}

/* Whether the walk descends into `c`: a concatenation holding no example of its own, whose holes answer for it. */
static int cat_walk_into(const Concolic *c)
{
    return cat_is(c) && !record_example_held(c);
}

/* See concolic.h. The holes in spelling order, numbered across every call by `*next`. */
int concolic_propose_hole(JSValueConst v, unsigned *next)
{
    const Concolic *c = JS_GetConcolicRecord(v);
    CatWalk *st = NULL;
    size_t n = 0, cap = 0;
    unsigned at = 0;
    int got = 0;

    if (!c || record_example_held(c)) return 0;
    if (!cat_is(c)) {
        if (*next > 0) return 0;
        *next = 1;
        return concolic_reads_source(v) && concolic_propose_present(v);
    }
    st = cat_walk_push(st, &n, &cap, c);
    while (n && !got) {
        CatWalk *w = &st[n - 1];
        JSValueConst k;
        const Concolic *kc;

        if (w->side == 2) { n--; continue; }
        if (!(w->c->cat_val >> w->side & 1)) { w->side++; continue; }
        k = w->c->cat_op[w->side++];
        kc = JS_GetConcolicRecord(k);
        if (cat_walk_into(kc)) { st = cat_walk_push(st, &n, &cap, kc); continue; }
        if (cat_is(kc) || at++ < *next) continue;
        *next = at;
        got = !record_example_held(kc) && concolic_reads_source(k) && concolic_propose_present(k);
    }
    free(st);
    return got;
}

/* See concolic.h. Bottom-up over the kept operands, each concatenation run again by concolic_string_concat. */
JSValue concolic_rederive(JSContext *ctx, JSValueConst v)
{
    const Concolic *c = JS_GetConcolicRecord(v);
    CatWalk *st = NULL;
    size_t n = 0, cap = 0;
    JSValue r = JS_UNDEFINED;

    if (!cat_walk_into(c)) return JS_DupValue(ctx, v);
    st = cat_walk_push(st, &n, &cap, c);
    for (;;) {
        CatWalk *w = &st[n - 1];
        JSValue side;

        if (w->c->cat_val >> w->side & 1) {
            const Concolic *kc = JS_GetConcolicRecord(w->c->cat_op[w->side]);

            if (cat_walk_into(kc)) { st = cat_walk_push(st, &n, &cap, kc); continue; }
            side = JS_DupValue(ctx, w->c->cat_op[w->side]);
        } else {
            side = JS_NewString(ctx, w->c->cat_lit);
            CHECK(!JS_IsException(side), "concolic: OOM spelling a concatenation's page bytes");
        }
        /* The side is whole: it is side 0 of the top concatenation, or its side 1, which completes it and is in
           turn a side of the one below. */
        for (;;) {
            w = &st[n - 1];
            if (w->side == 0) { w->acc = side; w->side = 1; break; }
            side = concolic_string_concat(ctx, w->acc, side);   /* consumes both */
            n--;
            if (!n) { r = side; break; }
        }
        if (!n) break;
    }
    free(st);
    return r;
}

/* The hook tables are two sets because they answer two questions. What a concolic value does once it exists
   (how it adds, compares, coerces, reports its type) is the value class's semantics and is installed wherever
   a concolic can be reached; without it `"x" + document.cookie` throws "toPrimitive" from an expression the
   page never wrote. Where a concolic comes from is an exploration choice: absent_read_hook mints one out of an
   unset global or a field the record does not hold, while a conformance run wants a ReferenceError and
   `undefined`. So a host can take the first without the second. */
/* The compile-time global-name report has two consumers, listed here where the table is assembled (this file
   already points the table at solver/absent.c's `.absent`, `.present` and `.publish`). solver/endpoint.c grades
   it against a door's ask rows, which endpoint_init resets; solver/rung_entry.c against an arm of
   `stepUnitRuns`, which nothing resets. Neither may forward to the other, and their order means nothing: they
   report over disjoint name tables.
   Exactly one answers the engine: QuickJS orders its orphan candidates (JS_OrphanWalkStep) by whether driving a
   body could reach a network door, which endpoint.c's edges answer; a rung's entry (`requestAnimationFrame`,
   `setTimeout`, `requestIdleCallback`) composes no address. So it is not `a || b`: OR-ing would prefer every
   body that touches a timer, most of a real bundle, and the order would be the heap order again. */
/* Which names denote this realm's own global object: the one statement of it on the consumer side of
   `.global_member_named`, held here because this file owns the table and both consumers are reached through it.
   A source-text test by necessity: quickjs.h's hook takes no `JSContext`, because what is reported is a fact
   about source, so the realm cannot be asked; the residual's next diff has the installers lend the set
   (browser/core/frame/window.c binds three of these, the interpreter's intrinsics the fourth). `parent` and `top`
   are absent: HTML §7.2.2 The Window object's `parent` and `top` are the navigable's and may denote another
   window, and excluding them can only cost a consumer a miss. */
static const char *const GLOBAL_SELF_NAMES[] = { "window", "self", "globalThis", "frames", NULL };

static int base_is_global(const char *base) {
    for (int i = 0; GLOBAL_SELF_NAMES[i]; i++)
        if (strcmp(GLOBAL_SELF_NAMES[i], base) == 0) return 1;
    return 0;
}

/* `<free identifier>.<member>` where the identifier denotes the global: the receiver test is made once, here,
   so neither consumer judges a `base`. A wrapper's own member, a bundler's `(0,o.requestIdleCallback)` shim and
   an `api.fetch` each read a property of a receiver that is not the global, and would raise a denominator
   neither census owes. Only the endpoint consumer answers the engine, for the reason above. */
static int compile_global_member_dispatch(const char *base, const char *member) {
    int net;

    if (!base || !member) return 0;
    if (!base_is_global(base)) return 0;
    net = endpoint_compile_global_member(member);
    rung_entry_compile_global_member(member);
    return net;
}

static int compile_global_named_dispatch(const char *name, int typeof_only) {
    int net = endpoint_compile_global_named(name, typeof_only);

    rung_entry_compile_global_named(name, typeof_only);
    return net;
}

/* The census of the engine's own asks (solver/metrics/concolic.def): each member the engine dispatches through
   JSConcolicHooks is counted here, before the hook: the table is where the page's program asks. A host
   component's own derivation (hr_time's load-timing sum, console's and document.write's concatenations) is the
   browser computing a value, not a question the page asked, so it calls the hook directly and is never routed
   through this table. */
#define CENSUS(row) do { if (concolic_census_counts()) METRIC_ADD(row, 1); } while (0)
static int census_add(JSContext *ctx, JSValue *sp, JSConcolicAddOp op)
{ CENSUS(concolic_add); return concolic_add_hook(ctx, sp, op); }
static void census_cmp(JSContext *ctx, JSValue *sp, int is_neq, JSConcolicEqOp op)
{ CENSUS(concolic_eq); concolic_cmp_hook(ctx, sp, is_neq, op); }
static void census_rel(JSContext *ctx, JSValue *sp, int op)
{ CENSUS(concolic_rel); concolic_rel_hook(ctx, sp, op); }
static void census_arith(JSContext *ctx, JSValue *sp, int op, int nops)
{ CENSUS(concolic_arith); concolic_arith_hook(ctx, sp, op, nops); }
static JSValue census_type_of(JSContext *ctx, JSValueConst v)
{ CENSUS(concolic_type_of); return concolic_typeof_hook(ctx, v); }
static JSValue census_has(JSContext *ctx, JSValueConst obj, JSValueConst key)
{ CENSUS(concolic_has); return concolic_has_property_hook(ctx, obj, key); }
static JSValue census_to_bool(JSContext *ctx, JSValueConst v, int negate)
{ CENSUS(concolic_to_bool); return concolic_tobool_hook(ctx, v, negate); }
static JSValue census_to_str(JSContext *ctx, JSValueConst v)
{ CENSUS(concolic_to_str); return concolic_tostr_hook(ctx, v); }
static JSValue census_key_read(JSContext *ctx, JSValueConst obj, JSValueConst key)
{ CENSUS(concolic_key_read); return concolic_key_read_hook(ctx, obj, key); }
static JSValue census_key_name(JSContext *ctx, JSValueConst key)
{ CENSUS(concolic_key_name); return concolic_key_name_hook(ctx, key); }
static JSValue census_builtin(JSContext *ctx, JSValueConst v, const char *op, JSValue example)
{ CENSUS(concolic_builtin); return concolic_builtin_hook(ctx, v, op, example); }
static JSValue census_call(JSContext *ctx, JSValueConst callee, JSValueConst this_val, int argc, JSValueConst *argv,
                           JSValue example)
{ CENSUS(concolic_call); return concolic_call_hook(ctx, callee, this_val, argc, argv, example); }
#undef CENSUS

static JSConcolicHooks g_hooks = {
    .add = census_add, .cmp = census_cmp,
    .rel = census_rel, .type_of = census_type_of, .is_array = concolic_isarray_hook, .type_tag = concolic_type_tag_hook,
    .true_only_of = concolic_true_only_of_hook,
    .json_template_set = concolic_json_template_set, .json_template = concolic_json_template,
    .json_parse = concolic_new_json_parse, .member_never_callable = concolic_member_never_callable,
    .link_enumerates_nothing = concolic_link_enumerates_nothing,
    .member_get_never_throws = concolic_member_get_never_throws, .import_namespace = concolic_import_namespace,
    .has_property = census_has, .chain_holds = concolic_chain_holds_hook,
    .arith = census_arith, .to_str = census_to_str,
    .to_bool = census_to_bool,
    .key_read = census_key_read,
    .key_owner = concolic_key_owner_hook,
    .key_environment = concolic_key_environment_hook,
    .key_domain_stated = concolic_key_domain_stated,
    .key_domain_holds = concolic_key_domain_holds,
    .key_domain_missed = concolic_key_domain_missed,
    .string_unit_map = concolic_string_unit_map,
    .string_domain = concolic_string_domain,
    .string_class = concolic_string_class,
    .string_length_reached = concolic_string_length_reached,
    .string_keep_prefix = concolic_string_keep_prefix,
    .base_nullish = concolic_base_nullish_hook,
    .global_bound = concolic_global_bound_hook,
    .global_unbound = concolic_global_unbound_hook,
    .key_name = census_key_name,
    /* …and the inverse, which is not optional beside it: `key_name` is the only mechanism turning an unknown
       into bytes, so a host without this would hand an enumerating page a real string where its model says an
       unknown stands, and the taint that makes the sink behind it visible would be gone. */
    .key_value = concolic_key_value_hook,
    .builtin = census_builtin,
    .predicate = concolic_predicate_hook,
    .match_program = concolic_match_program_hook,
    .example = concolic_example,
    .call = census_call,
    .derived = concolic_derived_hook,
    .type_fix = concolic_type_fix_hook,
    .type_facet = concolic_type_facet_hook,
    .result_types = concolic_result_types_hook,
    .example_held = concolic_example_present,
    .lang_types = concolic_operand_types,
    /* The ordinal half of a page-created value's name. With the member NULL the engine stamps 0,
       JS_CreationName answers absent for every value, and literal_ident's creation-name arm returns NULL: a host
       declining the edge, byte-identical to a build without the seam. */
    .mint_ordinal = concolic_mint_ordinal_hook,
    .random = concolic_random_hook,
    .clock = hr_time_wall_now,
    /* §10.1.11 [[OwnPropertyKeys]] ( ) asked: the engine's step_ownkeys_run asks this on the branch seam and
       the record hands its enumeration to decide_value_arm. With the member NULL, decide_value_arm answers -1
       for ever and concolic_exotic_own_names crashes naming a consumer that exists. Its own member, not
       `.builtin`: this predicate composes ("[[OwnPropertyKeys]]", {operand}) while the builtin hook composes
       ("b", {operand, op}), which would file one question under a second key, and `.builtin` carries src/root,
       which this predicate must not. */
    .own_keys_pred = concolic_own_keys_pred,
    /* …and its true arm, not optional beside it: a host that asks whether the record holds a member and cannot
       perform the answer would decide one exists and enumerate nothing. The engine says so at its own site. */
    .own_key_mint = concolic_own_key_mint,
    /* What the compiler saw: the one member here not about a value, installed with the value set because it
       decides nothing. `.absent`, `.present` and `.publish` (installed with the source overlay) are a decision
       a conformance host must be able to decline; this is a void report of a fact about source text, raised
       once per free identifier resolved against the global object, changing no arm. It is what lets the
       engine say a door was never asked because no flow reached a call the program plainly spells. Routed to
       the consumers (solver/endpoint.c, solver/rung_entry.c), which know which identifiers are door entries. */
    .global_named = compile_global_named_dispatch,
    /* …and the property spelling of the same fact, through the dispatch above, which applies the global-
       receiver test. Whether a bundle spells a door's entry name only as a property is a property of real
       bundles, not argued here. It decides nothing, like its sibling. */
    .global_member_named = compile_global_member_dispatch,
    .lead = concolic_lead_hook };

/* Concolic value propagation stays installed across scheduling and verification, because taint must flow
   during a candidate re-fire too; the exploration hooks (branch/fork/preempt) are the scheduler's. */
void concolic_install_hooks(void)
{
    JS_SetConcolicHooks(&g_hooks);
}

void concolic_install_required(void)
{
    static const JSConcolicHooks required = { .random = concolic_random_hook, .clock = hr_time_wall_now };

    JS_SetConcolicHooks(&required);
}


/* Whether an agent explores, and the exploration overlay that answers it (quickjs.h's absent,
   absent_unresolved, present, publish, unit_seq), are that agent's, but the engine's hook table is
   process-wide: a later agent would otherwise read this one's records through them. concolic_free withdraws
   the overlay and the declaration; the next agent declares again. The value semantics stay installed: any
   agent's realm intrinsics mint unknowns (Screen's members, Location's sources), and JS_NewConcolic refuses a
   mint under a table without them. */
static void source_overlay_withdraw(void)
{
    g_hooks.absent = NULL;
    g_hooks.absent_unresolved = NULL;
    g_hooks.present = NULL;
    g_hooks.publish = NULL;
    g_hooks.unit_seq = NULL;
    g_source_overlay = SOURCE_OVERLAY_UNDECLARED;
    JS_SetConcolicHooks(&g_hooks);
}
/* The same answer, for a component that mints a source of its own (see the header). Not folded into
   concolic_source_wrap, which also files the value in the attacker-delivery registry and counts it as attacker
   input: a data block (HTML §4.12.1 The script element) is neither, and counting it would report a page that
   read no attacker source as one that did. */
int concolic_is_exploring(void) { return g_source_overlay == SOURCE_OVERLAY_EXPLORING; }
/* …and whether the host has answered at all, which the answer cannot say. Read by core/realm.c at the one call
   every realm's intrinsics go through, the moment a lifetime member freezes the standing answer. */
int concolic_source_overlay_declared(void) { return g_source_overlay != SOURCE_OVERLAY_UNDECLARED; }

/* A host that wants the spec's own answers says so rather than getting them by silence. A conformance run
   reaches concolic values (location.c's two sources exist for any document) and needs the value semantics,
   but an unset global must stay a ReferenceError because the corpus tests it. Declaring makes "nobody has
   decided" distinguishable from "decided: no", which is what lets the assert below exist. */
void concolic_declare_browser_only(void)
{
    DCHECK(g_source_overlay != SOURCE_OVERLAY_EXPLORING,
           "a host declared itself browser-only AFTER installing the source overlay — the two answers are one "
           "fact about one process, and a realm built between them holds whichever was standing, so the "
           "document would fork at some of its gates and decide at the others with nothing to say which");
    g_source_overlay = SOURCE_OVERLAY_BROWSER_ONLY;
}

void concolic_install_source_overlay(void)
{
    DCHECK(g_hooks.add != NULL, "the source overlay was installed over a hook set with no value semantics — a "
                                "source that cannot be added or coerced is a value the page's first expression "
                                "throws on");
    DCHECK(g_source_overlay != SOURCE_OVERLAY_BROWSER_ONLY,
           "a host installed the source overlay AFTER declaring itself browser-only — see the DCHECK in "
           "concolic_declare_browser_only for why the two answers cannot both stand in one process");
    g_source_overlay = SOURCE_OVERLAY_EXPLORING;
    g_hooks.absent = absent_read_hook;
    /* …and the spelling of that same miss that never performs a [[Get]], installed with it and never without
       it: `typeof X` on an unresolved name is answered at the opcode (§13.5.3.1 Runtime Semantics: Evaluation
       step 2.a, under §13.5.3 The typeof Operator), so `.absent` is never asked, and a census with only one
       would depend on which opcode the bundle used. It records and decides nothing. */
    g_hooks.absent_unresolved = absent_unresolved_note;
    /* …and the hit half of the same question, installed with it: a published record's members are unknown
       whether or not the record holds them, since the server chose its extent against this visitor's
       credentials, and answering one spelling symbolically and the other concretely would lose the surface the
       other half reports as reached. */
    g_hooks.present = absent_present_hook;
    /* The two ends of one channel, installed together: `.publish` marks the records a document injects and
       `.absent` is the only reader of those marks. */
    g_hooks.publish = absent_publish_hook;
    /* …and the unit the running flow is in, which makes the engine latch a published record's program writes, so
       absent_present_hook can tell a member the page itself just wrote from the served one. */
    g_hooks.unit_seq = flow_running_unit_seq;
    JS_SetConcolicHooks(&g_hooks);
}

/* The one seam between a value the browser computed and the solver's view of it. The browser half computes
   what the spec says the member is (`location.search` is the address's query); the solver half decides an
   attacker controls it, so it is also a symbolic source that forks control flow. One call, so a component
   need not mint a concolic itself, which a non-exploring host could not use. `computed` is consumed and
   becomes the source's example: opaque for control flow, still knowing its concrete value. */
/* A declared source's two halves must agree, asserted at the mint: its provenance (`location.hash`, what an
   @S record names and concolic_declare_source registers) and its display shape (`{location.hash}`, what the
   @H surface prints) are the first in braces, for every declaring component (location's two, document.cookie,
   document.referrer, file_system's `{file:NAME}`). A consumer spelling the source another way reads a
   mechanism as broken. Scoped to declared sources: an undeclared one may carry a shape that is not its name
   (`{hidden|visible}` is a domain, `navigator.userAgent` a member path), since a shape states what the value
   can be. */
JSValue concolic_source_wrap(JSContext *ctx, const char *shape, const char *src, unsigned types, JSValue computed)
{
    DCHECK(!JS_FlowInCompileStint(),
           "a source was read inside a compile stint — a compile reads the source bytes and no input of any "
           "world, so a component ran inside the parse");
    /* The host must have answered before this seam is asked: the answer decides whether the value forks, and a
       caller minting for a realm's lifetime cannot ask again (see the three states above). */
    DCHECK(g_source_overlay != SOURCE_OVERLAY_UNDECLARED,
           "a browser component minted an attacker source before this host said whether it EXPLORES — the "
           "answer decides whether the value forks control flow, so a mint taken here silently gets the "
           "browser-only one. The host declares once, before it builds its agent's first realm: "
           "concolic_install_source_overlay for a solver host, concolic_declare_browser_only for a "
           "conformance one");
    if (g_source_overlay != SOURCE_OVERLAY_EXPLORING)
        return computed;
    /* The one point at which this document's run acquires attacker-controlled input, counted there: every
       component owning an attacker source mints through this call. An empty @S surface has four readings
       with opposite actions: no attacker source read; read but nothing tainted reached a code-execution sink;
       reached one behind an unforgeable check, parked on a sender demand; or no sink ran. The last three are
       counted at the arrival (solve.c's detect_sink); this is the first. Counted after the overlay gate, so it
       counts values minted: a conformance host's run would otherwise report attacker input it never acquired. */
    METRIC_ADD(source_reads, 1);
#if APICLIENT_DEV
    if (src && concolic_source_encodes(src)) {
        char *hole = shape_cat("{", src, "}");

        DCHECKF(shape && !strcmp(shape, hole),
                "the attacker source `%s` was minted with the display shape `%s`, and the one its own "
                "declaration spells is `%s`. A declared source's shape is its provenance in braces — that is "
                "what makes it a hole an @H param and an @S envelope can both name — so this is a second "
                "spelling of one fact, and the consumer that reads the other one reports a mechanism as "
                "broken forever. Spell both halves from the component's own token (core/frame/location.h)",
                src, shape ? shape : "(none)", hole);
        free(hole);
    }
#endif
    /* A declared row's read is one a later delivery could not re-answer, so the flow's history records it
       (solver/source_cut.h): a snapshot taken after it serves no candidate of this source. */
    if (src && src_row(src, strlen(src)) >= 0) source_read_note(src);
    /* A declared attacker source is the world's: its component models a channel a person or a server drives,
       from outside the bytes this engine was served. This seam is that population's one door. */
    return concolic_new(ctx, shape, src, CONCOLIC_WHOSE_WORLD, types, computed);
}

/* Asked by Location's search, hash and href getters, Window's name getter, Document's referrer getter, and the
   posted message task before a routed message's data is minted. */
int concolic_source_cut_due(const char *const *srcs, int n)
{
    DCHECK(g_source_overlay != SOURCE_OVERLAY_UNDECLARED,
           "a reading machine asked for a cut before this host said whether it explores");
    if (g_source_overlay != SOURCE_OVERLAY_EXPLORING) return 0;
    /* A cut's candidates leave the path here, and an arm starts with no layout. */
    flow_running_layout_drop();
    for (int i = 0; i < n; i++)
        DCHECK(src_row(srcs[i], strlen(srcs[i])) >= 0,
               "a reading machine asked for a cut before a source no component declares — the snapshot serves a "
               "delivery, and only a declared row has one");
    if (!source_cut_ask(srcs, n)) return 0;
    /* The rest is the scheduler's snapshot, which a path that takes no cut (a candidate, a replay from the
       baseline) does not make, so the machine's next entry is this step continued. */
    JS_FlowStepReask();
    return 1;
}

/* Join `parts` in the given `order` with the joint separator, so the composed string is a property of the set
   (the caller computes `order` with ident_set_order, and must use the same order for shape and key). Owned by
   the caller. */
static char *concolic_joint_join(const char *const *parts, const int *order, int n)
{
    size_t seplen = strlen(CONCOLIC_JOINT_SEP), len = 1, at = 0;
    char *out;
    int i;

    for (i = 0; i < n; i++) len += strlen(parts[order[i]]) + (i ? seplen : 0);
    /* Sized from the members, not a fixed buffer: a truncated identity would be two domains under one key. */
    out = reclaim_malloc(len);
    CHECK(out, "concolic: OOM composing a JOINT source identity — a value whose domain could not be spelled "
               "would cross to the page as a bare number with every arm behind it deleted");
    for (i = 0; i < n; i++) {
        if (i) { memcpy(out + at, CONCOLIC_JOINT_SEP, seplen); at += seplen; }
        memcpy(out + at, parts[order[i]], strlen(parts[order[i]]));
        at += strlen(parts[order[i]]);
    }
    out[at] = '\0';
    DCHECK(at + 1 == len, "a joint identity was composed to a different length than it was measured for");
    return out;
}

/* The joint shape and provenance of a fact set, composed in the set's canonical order (owned by the caller). */
static void joint_compose(const char *const *shapes, const char *const *srcs, int n, char **shape, char **src)
{
    int *order;
    int i;

    DCHECK(n >= 1 && shapes != NULL && srcs != NULL,
           "a joint domain was minted over NO members — a value derived from nothing is one the cascade and "
           "the layout determined, and its caller must hand back the computed value rather than ask for a "
           "domain over an empty set");
    for (i = 0; i < n; i++) {
        DCHECK(shapes[i] != NULL && srcs[i] != NULL,
               "a member of a joint domain arrived with no display shape or no source identity — every member "
               "is one row of its component's own seam, so a NULL is a row that was never filled in");
        DCHECK(strstr(srcs[i], CONCOLIC_JOINT_SEP) == NULL && strstr(shapes[i], CONCOLIC_JOINT_SEP) == NULL,
               "a member's own identity contains the separator a joint identity is composed with, so two "
               "DIFFERENT sets of facts would compose to the same key — and a branch over one would then be "
               "decided by a branch the flow took over the other. Give the composition a separator this "
               "component's identities cannot contain");
    }
    order = reclaim_malloc((size_t)n * sizeof *order);
    CHECK(order, "concolic: OOM ordering a joint domain's members");
    ident_set_order(srcs, n, order);
    for (i = 1; i < n; i++)
        DCHECK(strcmp(srcs[order[i - 1]], srcs[order[i]]) < 0,
               "the SAME source appears twice in one joint domain. A set holds each member once, so this key "
               "would count how many times the arithmetic touched a fact rather than name which facts the "
               "value is a function of — and the same dependence assembled by a different route would carry a "
               "different identity and fork a predicate this flow has already decided");
    *shape = concolic_joint_join(shapes, order, n);
    *src = concolic_joint_join(srcs, order, n);
    free(order);
}

JSValue concolic_source_wrap_joint(JSContext *ctx, const char *const *shapes, const char *const *srcs,
                                   int n, unsigned types, JSValue computed)
{
    char *shape, *src;
    JSValue out;

    if (!g_source_overlay)
        return computed;
    joint_compose(shapes, srcs, n, &shape, &src);
    out = concolic_source_wrap(ctx, shape, src, types, computed);
    free(shape); free(src);
    return out;
}

/* See concolic.h. Minted beside the source mint and not through it, for the affine variant's reason below. */
JSValue concolic_source_wrap_joint_derived(JSContext *ctx, const char *const *shapes, const char *const *srcs,
                                           int n, unsigned types, char *ident, JSValue computed)
{
    char *shape, *src;
    JSValue out;

    DCHECKF(types != 0 && !(types & ~(unsigned)CONCOLIC_TYF_ALL),
            "a value derived from environment facts was minted with the type set 0x%x, which is empty or holds a "
            "bit that is no ECMAScript language type", types);
    if (g_source_overlay != SOURCE_OVERLAY_EXPLORING) {
        free(ident);
        return computed;
    }
    METRIC_ADD(source_reads, 1);
    joint_compose(shapes, srcs, n, &shape, &src);
    out = concolic_derived(ctx, shape, src, src, 1u << CONCOLIC_WHOSE_WORLD, ident, computed);
    if (types != CONCOLIC_TYF_ALL) concolic_type_state(out, cty_of_tyf(types));
    free(shape); free(src);
    return out;
}

/* See concolic.h. The value is derived from the facts rather than read as one, so it is minted beside the
   source mint and not through it: a pin this flow holds on a fact names the fact, never this function of it. */
JSValue concolic_source_wrap_joint_affine(JSContext *ctx, const char *const *shapes, const char *const *srcs,
                                          int n, const char *term, double c, JSValue computed)
{
    ConcolicAffine *af;
    char *shape, *src;
    double ex = 0.0;
    JSValue out;

    DCHECK(g_source_overlay != SOURCE_OVERLAY_UNDECLARED,
           "a browser component minted an environment-derived value before this host said whether it "
           "EXPLORES — see concolic_source_wrap");
    if (g_source_overlay != SOURCE_OVERLAY_EXPLORING)
        return computed;
    DCHECK(term != NULL && JS_IsNumber(computed),
           "an affine environment value was minted with no term or with an example that is not a Number");
    JS_ToFloat64(ctx, &ex, computed);
    DCHECKF(c == trunc(c) && fabs(c) <= AFF_TERM_MAX / 2 && ex == trunc(ex) && fabs(ex) <= AFF_TERM_MAX / 2,
            "an affine environment value `%.17g + T` with example %.17g: the constant and the example must be "
            "integers within 2^31, so the term is an integer within 2^32 (AFF_TERM_MAX)", c, ex);
    METRIC_ADD(source_reads, 1);
    joint_compose(shapes, srcs, n, &shape, &src);
    af = aff_unit(term, shape, -AFF_TERM_MAX, c);
    out = concolic_derived(ctx, shape, src, src, 1u << CONCOLIC_WHOSE_WORLD, aff_ident(af), computed);
    concolic_type_state(out, CTY_NUMBER);   /* `c + T` over integers is a Number in every world */
    aff_attach(out, af);
    free(shape); free(src);
    return out;
}
