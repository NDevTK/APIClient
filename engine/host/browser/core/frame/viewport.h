/* THE VIEWPORT — CSS 2.1 §9.1.1 "The viewport" and §10.1's INITIAL CONTAINING BLOCK, which is the one piece of
 * geometry every other geometric answer in the platform is measured against, and CSSOM VIEW §4's WINDOW
 * EXTENSIONS, which are how a page reads it.
 *
 * IT IS A MODELLED UA CHOICE, NOT AN UNKNOWN, and it is the same kind of choice as rendering.c's refresh rate.
 * CSS says the viewport is "a window or other viewing area on the screen through which users consult a
 * document" and that its size is the UA's; it does not say what the size IS, and a UA running with no display
 * still has to answer, because the ICB is what `width: auto` resolves against. §Headless's missing piece is a
 * physical device, and the size of the area a document is laid out in exists without one.
 *
 * SO EVERY MEMBER HAS A REAL COMPUTED ANSWER — AND THE ONES REPORTING THE CHOICE CARRY IT AS THE EXAMPLE OF A
 * CONCOLIC. What stood here said the opposite: that every member "answers with a CONCRETE number" because "a
 * concolic there would model an ignorance this engine does not have". That is the collapse CLAUDE.md's
 * §Headless line forbids in the same sentence that permits the example — "never collapse a modelable value to
 * bare-concrete either; that deletes the fork and its coverage" — and it put ONE fact under two opposite
 * policies, because media_query_list.c had already made it concolic: `matchMedia('(max-width: 768px)').matches`
 * forked while `innerWidth < 768` did not, and both read `viewport_width` below. `innerWidth` is at least as
 * common a mobile gate as `matchMedia`, and the arm a concrete answer deletes is a responsive bundle's entire
 * mobile world — its router, its asset host, frequently its API base.
 *
 * WHICH MEMBERS, AND WHY NOT ALL OF THEM. The test is whether the model PICKED one point out of a range the
 * environment leaves free, or DERIVED the only value the rest of the model permits:
 *   - PICKED, so an environment SOURCE: the viewport's size (`innerWidth`/`innerHeight`); the client window's
 *     size (`outerWidth`/`outerHeight` — a UA can present the same viewport inside more or less chrome, which
 *     is exactly what makes `outerHeight - innerHeight` a question with two answers, and it is its own source
 *     for the reason screen.c gives for `availHeight` beside `height`); the client window's position
 *     (`screenX`/`screenY`, where core/frame/display.h states the window sits); and `devicePixelRatio`, where `> 1` is
 *     the retina gate a bundle puts different assets and a different image host behind. AND THE READER'S
 *     DEFAULT FONT SIZE, which is not a member of this component and is a fact by this component's test:
 *     css-fonts-4 §2.5 (Font size: the font-size property) leaves what `medium` computes to entirely free —
 *     an `<absolute-size>` keyword "refers to an entry in a table of font sizes COMPUTED AND KEPT BY THE USER
 *     AGENT", and §2.5.1 (Absolute Size Keyword Mapping Table), which is that table, adds that "the user agent
 *     may fine-tune these values for different fonts or different types of display devices" — so nothing in
 *     the model derives it, and a `rem`-sized layout hangs its whole responsive ladder off the one number
 *     `parseFloat(getComputedStyle(document.documentElement).fontSize)` reports.
 *     core/css/font_size_functions.h picks it and owns the arithmetic; the row for it is in the seam below,
 *     because that seam's contract is WHICH facts exist and what each is called rather than where any of them
 *     is measured.
 *   - DERIVED, so CONCRETE: `scrollX`/`scrollY`, whose domain is a single point — with no layout the scrolling
 *     area IS the ICB, so the origin is the only valid scroll position, and forking it would run a page's
 *     scrolled code in a document that cannot scroll. It is also the half of this file that acquires a WRITER
 *     the moment there is a layout (CSSOM VIEW §3's perform-a-scroll), and a fact with a writer is per-flow
 *     STATE in the COW delta, never an environment source; minting one now would leave the writer and the
 *     source both answering it.
 *
 * THE C SIDE ANSWERS THE EXAMPLE, DELIBERATELY, and that is the media_query.h layering for the reason it gives:
 * a C `if` over a concolic silently picks one arm. Every geometry function below answers a `double` — the
 * modelled viewport — and the concolic is minted at the JS boundary, by `viewport_env_value`, which is the
 * only function here that returns a JSValue and the only place a fork can be born. So every assert in this
 * component is over the example, or over a property that holds for the whole domain (`vp_long`'s integrality
 * is one: the members it guards are IDL `long`, so no member of the domain is fractional).
 *
 * WHY IT IS A COMPONENT OF ITS OWN rather than a constant inside whoever needed it first: FOUR standards read
 * this one fact and each would otherwise carry its own copy. Media Queries §4 evaluates `width`, `height`,
 * `aspect-ratio` and `orientation` against it; CSSOM VIEW §4 answers `innerWidth`/`innerHeight` from it;
 * Intersection Observer §3.2 uses it as the implicit root's intersection rectangle; and CSS 2.1 §10.3.3
 * resolves the used width of the root element from it. One fact answered from four places is the defect
 * CLAUDE.md §per-realm names, in its plainest form.
 *
 * AND IT IS PER REALM, which is not pedantry here either. A child navigable's viewport is the viewport of ITS
 * document, and it is a different size from the top-level traversable's: HTML §15.3's UA stylesheet gives an
 * `iframe` no intrinsic dimensions, so CSS 2.1 §10.3.2's default replaced-element size — 300 x 150 — is what
 * the element's content box is, and that content box IS the child document's viewport. So a media query
 * `(min-width: 600px)` is TRUE in the top-level document and FALSE in an iframe of it, from the same page's
 * code, and a module static would answer both with whichever realm asked first.
 *
 * WHICH IS ALSO WHY §4's MEMBERS ARE INSTALLED BY THIS FILE and not by window.c. A C member runs in the realm
 * that DEFINED it — js_call_c_function takes `ctx` off the function object — so a member installed once would
 * answer every document's `innerWidth` out of whichever realm happened to build it first, and the whole point
 * of the paragraph above is that the answers DIFFER. They are declared once per agent and installed per realm,
 * through the ONE list in core/realm.h that every realm goes through, including the agent's first.
 *
 * WHAT STOOD HERE SAID "NOTHING IS INSTALLED ON THE GLOBAL BY THIS FILE", and named the
 * `step_awaits(docctx, "innerWidth", …)` in rendering.c as the two-sided assertion that said so — a probe that
 * stays silent while the producer is absent and FIRES at update-the-rendering step 8 the moment one arrives,
 * "because a viewport that a page can READ is a viewport whose CHANGES the page can observe". It did exactly
 * that. Step 8 is CSSOM VIEW §13.1's RESIZE STEPS, it is written now, and `viewport_resize_changed` below is
 * the half of it this component owns. The probe is GONE rather than relaxed, which is the whole point of the
 * mechanism: a probe that outlives the work it demanded goes on describing an absence that is not there. */
#ifndef ENGINE_HOST_BROWSER_CORE_FRAME_VIEWPORT_H
#define ENGINE_HOST_BROWSER_CORE_FRAME_VIEWPORT_H

#include <stdbool.h>
#include "quickjs.h"
#include "core/css/css_length.h"
#include "core/dom/element_scrolling.h"
#include "core/dom/perform_scroll.h"
#include "core/idl_args.h"

/* Declared once per AGENT: the §4 members' names and the per-realm slot their §13.1 latch lives in. It also
   REGISTERS the per-realm install, so no host has a line to remember. */
void viewport_init(JSContext *ctx);
void viewport_free(void);

/* IS THERE A VIEWPORT — CSSOM VIEW §4's "or zero if there is no viewport", asked once here rather than by each
   member. A viewport is the viewing area a NAVIGABLE presents a document in, so a document that is no longer
   being presented — HTML §7.3.3 "Fully active documents"' NOT fully active, which is what a removed iframe's
   document becomes — has
   none, and `frame.contentWindow.innerWidth` after the removal is 0 rather than the size it used to be. */
bool viewport_exists(JSContext *ctx);

/* THE ONE SEAM a viewport-derived value crosses to become what the PAGE reads, and the ONE place its source
   key is spelled. `member` is the IDL name as a page writes it ("innerWidth", "visualViewport.width") and is
   the finding's SHAPE; `computed` is the modelled answer and is CONSUMED, becoming the concolic's EXAMPLE.
   The document is part of the key, for media_query_list.c's reason: a child navigable's viewport is its
   container's content box and the top-level traversable's the display's, so `innerWidth` is a different question
   in each and one key would let a branch taken in the parent decide the iframe's.
   Where no source overlay is installed — a conformance host — it hands `computed` back unchanged, which is
   what keeps these members testable against what CSSOM VIEW says a viewport of this size reports. */
/* `types` is the member's declared type as concolic_new takes it (core/idl_lang_types.h). */
JSValue viewport_env_value(JSContext *ctx, const char *member, unsigned types, JSValue computed);
/* Which measurement of this realm's viewport is current, for a source key that names a function of its size: the
   display reading the client window shows and, for a child navigable, its container's box (window_proxy_container_box). */
#define VIEWPORT_READING_MAX 24
void viewport_reading_spell(JSContext *ctx, char out[VIEWPORT_READING_MAX]);

/* THIS REALM's viewport, in CSS pixels — the MODELLED ANSWER, which is the example the member above carries.
   Answered for the realm passed, never for a remembered one. */
double viewport_width(JSContext *ctx);
double viewport_height(JSContext *ctx);
/* CSSOM VIEW §4's `devicePixelRatio` — the ratio of device pixels to CSS pixels, which Media Queries §4.7's
   `resolution` feature reports as `dppx`. A modelled 1.0 is a UA with a non-HiDPI display, chosen for the same
   reason the size is. */
double viewport_device_pixel_ratio(JSContext *ctx);

/* CSS 2.1 §10.1's INITIAL CONTAINING BLOCK — "the containing block in which the root element lives is a
   rectangle called the initial containing block. For continuous media, IT HAS THE DIMENSIONS OF THE VIEWPORT
   and is anchored at the canvas origin". So this is not a second geometry beside the two above, it IS them,
   stated in §10's own vocabulary because that is the vocabulary a layout asks in: core/layout/used_value.h's
   containing-block chain is a recursion, and it bottoms out here and nowhere else.
   IT IS ITS OWN ENVIRONMENT SOURCE ALL THE SAME, by element_view.h's test rather than in spite of it.
   `innerWidth` INCLUDES a rendered scroll bar and the ICB does not, so
   `innerWidth - parseInt(getComputedStyle(document.documentElement).width)` is a bundle measuring the scroll
   bar — a question with two answers. These are the rectangle with no bar, which media queries and `vw` read;
   core/layout/scroll_bars.h's scroll_bars_window_extent_ask is the one layout is in. */
CssPx viewport_icb_width(JSContext *ctx);
CssPx viewport_icb_height(JSContext *ctx);

/* css-values-4 §6.1.2.1 "The Large, Small, and Dynamic Viewport Sizes"' SMALL and DYNAMIC viewport sizes — the
   rectangles `sv*` and `dv*` are one percent of. THE LARGE ONE IS NOT HERE, because §6.1.2.1 gives it to the
   DEFAULT family too ("The large viewport-percentage units (lv*) and default viewport-percentage units (v*)
   are defined with respect to the large viewport size"), so it is the ICB pair above and asking for it twice
   is how the two answers get to disagree.
   THESE REPORT THE SAME NUMBER AS THE ICB AND ARE STILL SEPARATE FACTS, by exactly the test this header
   applies to `innerWidth` against the ICB one paragraph up: §6.1.2.1 distinguishes the three by what each
   assumes about UA interfaces "that are dynamically expanded and retracted", this model has none, so its
   "three (possibly identical) notions of the viewport size" are identical HERE — and `100dvh === 100lvh` is
   a question a page can still ask, so each answer carries its own row in the seam below and the comparison
   forks instead of being decided on the shared example. The day a retractable interface is modelled these
   stop agreeing and nothing above them has to change. */
CssPx viewport_small_width(JSContext *ctx);
CssPx viewport_small_height(JSContext *ctx);
CssPx viewport_dynamic_width(JSContext *ctx);
CssPx viewport_dynamic_height(JSContext *ctx);

/* CSS 2.1 §2.3.1 "The canvas"'s RENDERED REGION for this realm's document, written to `out` as an x, y, width
   and height in the CLIENT coordinates a display list's rectangles are stated in.
   IT IS NOT A THIRD GEOMETRY BESIDE THE TWO ABOVE, it is those two plus an ORIGIN. CSS 2.1 §2.3.1 says "The
   canvas is infinite for each dimension of the space, but rendering generally occurs within a finite region
   of the canvas, established by the user agent according to the target medium", and for continuous media
   CSS 2.1 §10.1 establishes it by giving the initial containing block "the dimensions of the viewport"
   anchored at the canvas origin. It is HERE and not in whoever paints because every operand is this
   component's and a second assembly of the same four numbers is a second answer free to disagree with what
   `innerWidth` reports about the same viewport.
   THE ORIGIN IS (0, 0) WHATEVER THE SCROLL POSITION, which is a fact about the coordinates rather than an
   approximation: client coordinates are the viewport's own, and the area the region is a window onto is
   infinite, so whichever part of it the viewport shows is inside. Nothing here reads a scroll offset because
   there is no question for one to answer.
   ANSWERS FALSE, LEAVING `out` UNTOUCHED, where this realm's document is presented by no navigable — CSS 2.1
   §10.1's ICB has the dimensions of the VIEWPORT and `viewport_exists` above is where that is decided, so no
   region was ever established and there is no rectangle to fill rather than one this component could pick —
   and where the viewport has no area: a child navigable whose container is not being rendered, or not yet laid
   out (HTML §15.3.2), renders nothing. */
bool viewport_canvas_region(JSContext *ctx, CssPx out[4]);

/* THE ONE SEAM A VALUE DERIVED FROM THIS COMPONENT'S FACTS CROSSES to become what the page reads, and the ONE
   table over `CssEnvFact` — so a length that crosses to JS anywhere in this engine mints its domain here or
   not at all. The facts are the ICB's two dimensions and the DEVICE PIXEL RATIO, which css-values §6's
   snap-a-length-as-a-line-width divides a computed `border-*-width` by, so a page measuring a border is asking
   a question over the fact `devicePixelRatio > 1` asks about, and the value carries that fact's provenance.
   A LENGTH IS A FUNCTION OF A SET OF THEM, AND THE SET IS ONE DOMAIN. The used content width of a `width: auto`
   box with a real border is `containing block − margins − paddings − snapped borders`, so it moves with the ICB
   AND with the ratio, and `100vmin` takes both viewport axes as operands in a single token. Each fact in the
   set contributes one member of solver/concolic.h's JOINT source identity, which is where the ordering and the
   set's own invariants live; this seam contributes only WHICH facts and what each is called — including §4's
   "or zero if there is no viewport", which is asked PER FACT because a rectangle a navigable presents and an
   output device's ratio are absent under different conditions.
   `computed` is the SERIALIZED example the member's own IDL type demanded (CSSOM §6.7.2's `1264px` for a
   resolved value, §6's `long` for a client extent) and is CONSUMED. A length whose `env` is CSS_ENV_NONE is
   handed back unchanged — that is the positive statement css_length.h describes, not a missing domain. */
/* The value is a function of the facts and not one of them, so it is minted as a derivation whose identity is
   `op`, the crossing that makes `computed` from the length (VIEWPORT_LENGTH_NUMBER for the number itself; a
   serialization names itself and every concrete operand it reads, by value), over the length's form: two
   lengths are one value exactly where their forms are one function. A length whose form is not known has no
   identity, so a branch over it keeps both arms. `types` is the declared type of the member `computed`
   serializes for, as concolic_new takes it. */
JSValue viewport_env_derived(CssPx len, const char *op, unsigned types, JSValue computed);
/* The same seam for a value that is a function of the `n` lengths at `lens` (a track listing, a resolved matrix), whose
   domain is the union of their facts: `op` names the crossing and every other operand of it by value. Handed back
   unchanged where no length derives from a fact. CONSUMES `computed`. */
JSValue viewport_env_derived_joint(const CssPx *lens, size_t n, const char *op, unsigned types, JSValue computed);
/* The crossing of a length as its own number of CSS pixels. */
#define VIEWPORT_LENGTH_NUMBER "the length in CSS pixels"

/* Environment fact `fact`'s value in `realm`: the one number a length minted from it carries as its example and
   a form is evaluated at (core/css/css_length.h). A form names the fact rather than copying its value, so a
   viewport fact that moves while the realm lives (a resize) moves every form over it; an atom's recorded value
   is re-recorded at the next mint over moved facts. */
double viewport_env_fact_value(JSContext *realm, CssEnvFact fact);
/* …FOR A LENGTH THAT CROSSES AS A WEB IDL `long`, where `computed` is `len` rounded to the nearest integer
   (core/dom/element_view.h). Where `len`'s form is known (css_length.h's CssPxForm, `c + P(facts)`), the
   rounding is `floor(c) + round(P + frac(c))`, so the value is minted with an affine facet over that rounded
   term: two lengths over one non-constant part and one fractional constant differ by an integer in every
   world, and the page's own subtraction of them is that integer. An opaque length crosses as
   viewport_env_derived does.
   CONSUMES `computed`. */
JSValue viewport_env_derived_long(CssPx len, JSValue computed);

/* CSSOM VIEW §4's `scrollX`/`scrollY` — "the x-coordinate, relative to the initial containing block origin, of
   the left of the viewport". STORED, not derived: CSSOM VIEW §3.1 "Scrolling"'s perform a scroll writes it
   through `viewport_set_scroll_position` below and nothing else may, so these are the read of what §3.1 wrote.
   IT IS PER-FLOW STATE, held on a per-realm record whose writes are ordinary property writes — so the COW delta
   captures it, two flows that scrolled one document differently read back different numbers, and a parked flow
   resumes standing where it was. viewport.c states why a `double` in a static could not be any of those.
   THE DERIVATION THAT USED TO STAND HERE IS RETIRED and is restated in capitals so nobody re-derives it: NO BOX
   IN THIS MODEL HAS GEOMETRY EXCEPT THE ICB, SO NOTHING EXTENDS §2's SCROLLING AREA OF A VIEWPORT PAST IT, AND
   A SCROLLING BOX WHOSE SCROLLING AREA IS ITS OWN SIZE HAS ONE VALID SCROLL POSITION. §2's viewport row and
   §3.1 retired the two halves of that in turn.
   VisualViewport's `pageLeft`/`pageTop` are the second reader, which is why this is exported rather than
   written into the member. */
double viewport_scroll_x(JSContext *ctx);
double viewport_scroll_y(JSContext *ctx);

/* CSSOM VIEW §3.1's INSTANT SCROLL OF THIS REALM'S VIEWPORT — the ONE writer of the position above, and it is
   exported for exactly one caller (core/dom/perform_scroll.c). It is not `viewport_scroll_measured` below:
   that is §4's thirteen steps, which ask §4's own questions and END here; this is the write those steps
   decided on, and §6.1's route reaches it through the same §3.1 without going through §4 at all.
   `x`/`y` ARE ALREADY CLAMPED by whichever of the two algorithms decided them — they are the same four rows
   over one fact (core/dom/element_scrolling.h) — and the postcondition of that clamp is asserted here against
   `b`, the measured viewport box the caller clamped into, rather than the clamp or the walk being re-run. */
void viewport_set_scroll_position(JSContext *ctx, double x, double y, const ElementScrollingBox *b);

/* THE `scrollX`/`scrollY` ATTRIBUTES' OWN ANSWER — the derivation above plus §4's own "or zero if there is no
   viewport", which is a DIFFERENT question from the derivation and belongs to the MEMBER. `vertical` false is
   the x axis.
   IT IS HERE BECAUSE THREE ALGORITHMS INVOKE THE ATTRIBUTE BY NAME AND §2 SAYS THEY MUST: "when a method or an
   attribute is said to call another method or attribute, the user agent must invoke its INTERNAL API for that
   attribute" (CSSOM VIEW §2 Terminology). §4's own member is one caller, four steps of §6's scroll members are
   the second, and §10's `pageX`/`pageY` step 2 — "let offset be the value of the scrollX attribute of the
   event's associated Window object, if there is one, or zero otherwise" — is the third. The `viewport_exists`
   test written once per caller is ONE fact with three spellings, and the third spelling is where it goes
   wrong; it had two already. */
double viewport_window_scroll(JSContext *ctx, bool vertical);

/* CSSOM VIEW §4's `scroll()` steps 7 to 13 over this realm's viewport, measured in `m` — the internal
   algorithm §2 says a member "said to call another method or attribute" invokes, so a page overriding
   `window.scroll` cannot change what `el.scrollTop = 10` on the root element does. Steps 1 to 6 are the
   caller's: the requested position read and normalized, step 4's "if there is no viewport" answered, and the
   viewport's box measured (core/dom/element_scrolling.h's ElementScrollingMeasure, walked to completion).
   `x`/`y` are the requested position as a `ScrollRequest` because step 7 is the first step that reads it, so
   an unknown one is decided there. `behavior` is §4's `ScrollBehavior` keyword, which step 12 hands to §3.1;
   it is `auto` for the `scrollTop`/`scrollLeft` setter's window arms, which carry no options. Steps 7 and 8
   clamp into the viewport scrolling area, step 10 aborts when the clamped position is the current one, and
   steps 11 to 13 perform a scroll of the viewport (core/dom/perform_scroll.h). */
void viewport_scroll_measured(const ElementScrollingMeasure *m, ScrollRequest x, ScrollRequest y,
                              const char *behavior);

/* `window.scroll` as a function of this realm's own, whatever the page did to its global's: called with (0, 0) it is §3's
   "scroll to the beginning of the document". OWNED. */
JSValue viewport_scroll_function(JSContext *ctx);

/* CSSOM VIEW §4's OWN ENUMERATION AND DICTIONARY, DECLARED WHERE §4 IS.
 *
 *     enum ScrollBehavior { "auto", "instant", "smooth" };
 *     dictionary ScrollOptions { ScrollBehavior behavior = "auto"; };
 *     dictionary ScrollToOptions : ScrollOptions { unrestricted double left; unrestricted double top; };
 *
 * THEY ARE EXPORTED BECAUSE TWO SECTIONS' MEMBERS TAKE THEM AND ONE DECLARATION IS WHAT KEEPS THEM ONE. §4's
 * three Window scroll members are declared in this file; §6 "Extensions to the Element Interface" declares the
 * same three over an element's box, and §6's `ScrollIntoViewOptions` inherits `ScrollBehavior` — so
 * core/dom/element_view.c reads these rather than restating them. A second member list would be free to
 * disagree about §3.2.17 Dictionary types' READ ORDER, which is the inherited dictionary's members first and
 * each dictionary's own lexicographically among themselves (`behavior` at level 0, then `left` and `top` at
 * level 1) and is the order a page's getters observe.
 * NEITHER `left` NOR `top` HAS A DEFAULT, and that is the whole of how §4 step 1 can say "or the viewport's
 * current scroll position on the x axis otherwise": a member with no `= …` does not EXIST on the converted
 * dictionary when the page did not write it, so absence is a state the body can read (core/dom/
 * perform_scroll.h's `scroll_request_member` is the one reader of that state). Giving either one a `= 0` would
 * turn `window.scrollTo({top: 40})` into a horizontal scroll to the origin.
 * THE COUNT TRAVELS WITH THE LIST. A caller computing `sizeof … / sizeof …[0]` over an `extern` array cannot —
 * the array's size is not in scope — and a caller that typed the number instead would be the second copy this
 * export exists to prevent. */
extern const char *const VIEWPORT_SCROLL_BEHAVIOR[];
extern const IdlDictMember VIEWPORT_SCROLL_TO_OPTIONS[];
extern const int VIEWPORT_SCROLL_TO_OPTIONS_N;

/* CSSOM VIEW §13.1 step 1, as the one question the resize steps ask: "has doc's viewport had its width or
   height changed since the last time these steps were run". LATCHES what it saw, so a caller that asks twice
   gets the change once — and the state it latches into is a per-realm record whose writes are ordinary property
   writes, so the COW delta captures them and each flow keeps its own timeline of the answer.
   A change is either of two facts. The person resized the client window since the steps last ran
   (viewport_window_resized), whether or not they ran before and whether or not the size came back: Chrome
   155.0.8059.84 fires `resize` at the first rendering update after a resize made before the document was
   revealed, and after a resize and its reverse within one frame (measured over CDP, headless). Otherwise the
   dimensions differ from the last run's, and a first run is no change: a realm's intrinsics are built before
   its navigable has a document, so there is no viewport to seed from, and seeding it later inside whichever
   flow got there first would make that flow's baseline everyone's. */
bool viewport_resize_changed(JSContext *ctx);
/* The same question without the latch. HTML §8.1.7.3 Processing model's Unnecessary rendering step asks it as a
   visible effect, so a resize alone makes the document's rendering opportunity due. */
bool viewport_resize_pending(JSContext *ctx);
/* The person resized the client window that shows `ctx`'s document, a top-level traversable's (asserted), to
   display reading `call` (window_proxy_set_display_call); the next resize steps for the document see a change. */
void viewport_window_resized(JSContext *ctx, uint32_t call);
/* The display reading the client window `ctx`'s document is in shows (window_proxy_display_call): a fact the
   person's resize moves names it in its source key. */
uint32_t viewport_display_call(JSContext *ctx);

/* HTML §15.3.2's size of a child navigable, which its embedder's layout writes. The embedder's half: at update the
   rendering step 22 for `docctx`'s document, its document-tree child navigable `nav` is given its container's content
   box; one whose active document a peer holds is stated the new size as the routed record VIEWPORT_RESIZE_ROUTED_OP. A
   container that is not being rendered leaves the size as it is, zero before the first (Chrome 159.0.8154.112: a frame
   under `display: none` reads `innerWidth` 0, and one hidden later keeps its size, as one under `visibility: hidden` has
   its own). Asked under a resting drive on the entered layout job: false where it must be asked again. The child's
   half: that record's arrival at the child's document `rctx`, `tail` being its fields after its marks
   (`<container's document>\t<width>,<height>`). The child's viewport answers from what was written, and its next
   resize steps compare it.
   Named residual. Not covered: a child navigable whose container is in a shadow tree is not sized, as the walk is
   §7.2.2.2's document-tree child navigables. Next diff walks the shadow-including descendants' containers. Its
   absence shows as a frame in a shadow root reporting `innerWidth` 0.
   Named residual. Not covered: Chrome lays the embedder out when a same-instance child's viewport is read, so
   `frame.contentWindow.innerWidth` is right before the next frame. Next diff has that read ask this function. Its absence
   shows as a frame just appended reporting `innerWidth` 0 until a rendering opportunity. */
#define VIEWPORT_RESIZE_ROUTED_OP "windowproxy.resize"
bool viewport_size_child(JSContext *docctx, JSValueConst nav);
/* The child navigable `nav`'s active document has just moved to a peer (window_proxy_navigate_to_peer): the peer is
   stated the box the embedder last laid out for it, which no later paint states while the box is unchanged. */
void viewport_peer_child_committed(JSContext *ctx, JSValueConst nav);
void viewport_peer_container_resized(JSContext *rctx, const char *tail);

#endif
