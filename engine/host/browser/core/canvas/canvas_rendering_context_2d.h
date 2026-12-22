/* HTML §4.12.5.1 "The 2D rendering context" — the interface `getContext("2d")` returns, its output bitmap and
 * §4.12.5.1.16 "Pixel manipulation".
 *
 * WHY THIS LANDS AS ONE DIFF AND WHY IT STOPS WHERE IT DOES. §4.12.5's `getContext` table gives the `"2d"` row
 * NO supports-condition — the `"webgl"`, `"webgl2"` and `"webgpu"` rows carry one ("if the user agent supports
 * the WebGL feature in its current configuration") and fall to the unsupported-value row without it, and the
 * `"2d"` row has none — so a conformant agent has no null arm to take and MUST run the 2D context creation
 * algorithm. That algorithm's step 2 mints a `CanvasRenderingContext2D`, its step 4 shares the canvas's bitmap
 * and its step 5 *sets bitmap dimensions*, whose own step 1 is *reset the rendering context to its default
 * state* — which begins "Clear canvas's bitmap to transparent black". A context with no bitmap is therefore
 * not a smaller version of this; it is §NO-STUBS' own tell, a list of MEMBERS where the standard states STEPS.
 * The member, the algorithm, the bitmap and HTML §8.1.7.3 "Processing model"'s update-the-rendering step 13
 * are one landing for a reason that is checkable rather than argued: core/rendering/rendering.c asserted step
 * 13's absence through the Web IDL §3.8 property reference for THIS NAME, so the interface object and the step
 * land together or that probe is a liar — the rule core/fullscreen/fullscreen.h states for step 12.
 *
 * THE PIXEL-MANIPULATION ROAD IS SEPARABLE FROM THE DRAWING ROAD BY THE SPECIFICATION, AND §4.12.5.1.16 IS THE
 * STANDARD SAYING SO. Its own last paragraph is "The current path, transformation matrix, shadow attributes,
 * global alpha, the clipping region, and current compositing and blending operator must not affect the methods
 * described in this section." So `getImageData` and `putImageData` read and write the bitmap directly, and
 * nothing they do is a function of any drawing-state member. That is what makes a context carrying them
 * COMPLETE rather than narrow — every observable this interface installs is written by an algorithm inside
 * this file. THIS PARAGRAPH USED TO OPEN `WHAT IS DELIBERATELY NOT HERE IS THE DRAWING STATE` — backticked
 * rather than quoted, because a quoted run of THIS TREE'S prose standing beside a section number is read by
 * the citation auditor as a claim about that section. It is rewritten rather than deleted, because the
 * reasoning under it is sound and a reader who re-derives it will re-derive
 * the retired headline with it: §4.12.5.1.3's drawing state IS here now, and its being here takes nothing away
 * from the separability argument, which was always about §4.12.5.1.16 and never about what else the file has.
 *
 * AND THE ORDER IS FORCED BY WHAT A SILENT WRONG PIXEL WOULD COST. §A-FIELD-A-CONSUMER-DEFAULTS applies to a
 * bitmap exactly as it does to a field: a context that ACCEPTS a drawing call and reads back transparent black
 * manufactures a plausible datum, and the corpus is full of read-back capability probes that would believe it.
 * Every member that PAINTS is therefore ABSENT rather than present-and-inert — a page's `ctx.fillRect(…)`
 * raises Web IDL's TypeError for a missing member, which is an honest report and is §NO-STUBS' forcing
 * function. The one shape that is forbidden is the pair, and it is the pair this file does not contain:
 * `fillStyle` present beside an absent `fillRect` is harmless, and `fillRect` present beside an absent
 * `fillStyle` would paint BLACK where the page asked for a colour, because an assignment to a member that does
 * not exist creates an ordinary property and throws nothing. That pairing is why the drawing road's first diff
 * is not `fillRect` alone.
 *
 * AND THAT SENTENCE READ `EVERY DRAWING MEMBER` UNTIL §4.12.5.1.3's DRAWING STATE LANDED, WHICH IS A NARROWING
 * ITS OWN ARGUMENT ALREADY LICENSED RATHER THAN A HOLE IN IT. The harmless half of the pair above is a
 * drawing-state member standing beside an absent painter — that is `fillStyle` in its own example — so
 * `globalAlpha` and the `save()`/`restore()` stack that copies it are on the side this paragraph calls
 * harmless, and nothing they do can make a bitmap answer a pixel a page did not ask for. What the paragraph
 * forbids is a PAINTER without the state it reads, which is unchanged. The retired wording is kept here
 * because a reader who re-derives the pairing rule will re-derive the over-wide sentence with it, and would
 * then read a landed member as a violation of the rule that permitted it.
 *
 * AND THAT PARAGRAPH ENDED `is still why fillRect is not next`, WHICH READ AS A CLAIM THAT THE PAINTER
 * FOLLOWS ITS STATE AND IS THE ONE HALF OF IT THAT WAS WRONG. §4.12.5.1.10's fill style has landed and
 * `fillRect` is further away rather than nearer, because the pairing rule's own mechanism reaches MORE
 * members than the sentence counted: an absent METHOD is loud, so the transformation matrix and the clipping
 * region may be assumed at their initial values, while an absent ATTRIBUTE is silent — and §4.12.5.1.11 with
 * §4.12.5.1.22's drawing model make `globalCompositeOperation`, `filter` and §4.12.5.1.19's four shadow
 * attributes inputs to a filled rectangle, which is SIX and not the FIVE this sentence used to say. The number
 * is dropped rather than corrected and the LIST kept, because a count standing beside the enumeration it
 * counts is the one error a reader can catch with no tree and no fetch — both halves are in the sentence — and
 * because how many of the six are BUILT is a fact about the tree that moves: the four shadow attributes have
 * since landed, leaving the other two named at the residual. `clearRect` escapes all six by that section's
 * own exception and is blocked one
 * layer down instead, on a second span sink core/graphics/raster_surface.h says is a second landing. The
 * ordered decomposition is a named residual at canvas_rendering_context_2d.c's install, beside the clause it
 * corrects. */
#ifndef ENGINE_HOST_BROWSER_CORE_CANVAS_CANVAS_RENDERING_CONTEXT_2D_H
#define ENGINE_HOST_BROWSER_CORE_CANVAS_CANVAS_RENDERING_CONTEXT_2D_H

#include <stdbool.h>

#include "quickjs.h"
#include "core/idl_args.h"   /* IdlDictMember — §4.12.5.1.2's settings dictionary is declared once, below */

/* Declared once per AGENT: the class and every member id. REGISTERS the per-realm install. */
void canvas_rendering_context_2d_init(JSContext *ctx);
void canvas_rendering_context_2d_install_realm(JSContext *ctx);
void canvas_rendering_context_2d_free(JSRuntime *rt);

/* §4.12.5.1.2's `dictionary CanvasRenderingContext2DSettings` and §4.12.5.1's `enum CanvasColorType`, declared
   HERE and not in the body that reads them, because the member which CONVERTS one is `HTMLCanvasElement`'s
   `getContext` — see canvas_rendering_context_2d.c for why step 1's conversion belongs at that argument
   boundary. One table, so the converter and the reader cannot disagree about a default or about the order Web
   IDL §3.2.18 Enumeration types numbers a fork's outcomes by. Both outlive every declaration, which is what
   `idl_method_id_dict` requires of the members it keeps a pointer to. */
#define CTX2D_SETTINGS_N 5
extern const IdlDictMember CTX2D_SETTINGS[CTX2D_SETTINGS_N];
extern const char *const CANVAS_COLOR_TYPES[];

/* §4.12.5's 2D CONTEXT CREATION ALGORITHM, steps 2 to 7 — "which is passed a target (a canvas element) and
   options". `settings` is step 1's ALREADY-CONVERTED dictionary, which `getContext`'s own declaration built.
   Returns the new context or an exception. The CALLER sets the canvas's context mode, which is §4.12.5's own
   split: the algorithm returns a context and `getContext`'s table cell is what moves the mode. */
JSValue canvas_rendering_context_2d_create(JSContext *ctx, JSValueConst target, JSValueConst settings);

/* §4.12.5.1's set bitmap dimensions on `context`, a canvas's context object, whose canvas's content attributes changed. */
void canvas_rendering_context_2d_dimensions_changed(JSContext *ctx, JSValueConst context);

/* HTML §8.1.7.3's update-the-rendering STEP 13, for core/rendering/rendering.c — see its definition for why
   this agent's answer is that the condition is FALSE and why that is a performed step rather than an elided
   one. */
void canvas_rendering_context_2d_step_13(JSContext *ctx);

#endif /* ENGINE_HOST_BROWSER_CORE_CANVAS_CANVAS_RENDERING_CONTEXT_2D_H */
