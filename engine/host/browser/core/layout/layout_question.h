/* A layout question: the (kind, element, parameter) tuple layout's recursion is over, as a value.
 *
 * Layout is one strongly connected call graph across core/layout, entered both descending (a box asks its
 * children) and ascending (a box asks its containing block). Its recursion is over (element, question) pairs,
 * so repetition, not depth, is the invariant: an arbitrarily deep box tree is a legitimate document, while a
 * pair asked again while the identical pair is still open is a rule reading a term it is a term of.
 *
 * A question is what core/layout/layout_job.h stacks, memoizes and resumes. This header holds only the value
 * and its formatter. The formatter is total and must not assert: box_subject.h states why a helper reached
 * from a DFAILF message must answer with a sentence rather than abort. */
#ifndef ENGINE_HOST_BROWSER_CORE_LAYOUT_LAYOUT_QUESTION_H
#define ENGINE_HOST_BROWSER_CORE_LAYOUT_LAYOUT_QUESTION_H
#include <stdbool.h>
#include <stddef.h>

#include <lexbor/dom/dom.h>

/* The kinds. A kind is an entry the cluster re-enters by name, admitted only where arrival is an ask that is its
   own input (a kind whose re-entry is legitimate would abort a working engine); its label is display text for a
   DFAIL reason and never an identity anything matches on. Parameters, per kind (`name` NULL unless stated):
   - LAYOUT_Q_USED_VALUE_PX: `code` the property, one-based in used_value.c's order (used_value_px_property).
   - LAYOUT_Q_UV_SIZED: `name` is the axis as the property naming it; `code` is the box type plus one, part of
     the question because css-flexbox-1 §9.4 "Cross Size Determination" step 7 lays a flex item out as a
     block-level box, a different question about the same element.
   - LAYOUT_Q_BF_BOX: `code` is the baseline pass plus one, so `BF_BASELINE_NONE` (0) still renders as a
     parameter. LAYOUT_Q_BF_WALK, the stack of children its body asks for whatever `height` says: the same.
   - LAYOUT_Q_GRID_AXIS: a grid container; `code` the axis, constraint and emptiness (grid_track.c's).
   - The four flex kinds (a flex container), LAYOUT_Q_INTRINSIC_INLINE and LAYOUT_Q_ORIGIN (any element with a
     box): `code` 1. LAYOUT_Q_CONTENT_BOX: the same, `code` 1 horizontal and 2 vertical.
   - LAYOUT_Q_TABLE_WIDTHS and LAYOUT_Q_TABLE_HEIGHTS: a table box named by core/layout/table_box.h's
     `table_ref_key`; `code` 1 with the size a flex or grid container assigns and 2 without it.
   - LAYOUT_Q_FLOAT_PLACE: a float; `code` 1. */
#define LAYOUT_QUESTIONS(X) \
    X(LAYOUT_Q_USED_VALUE_PX, "CSS 2.1 §6.1.3 \"Used values\"' used box-model length") \
    X(LAYOUT_Q_UV_SIZED, \
      "CSS 2.1 §10.4 \"Minimum and maximum widths: 'min-width' and 'max-width'\"'/§10.7's final pass") \
    X(LAYOUT_Q_BF_BOX, "CSS 2.1 §9.4.1 \"Block formatting contexts\"' stack contribution") \
    X(LAYOUT_Q_BF_WALK, "CSS 2.1 §9.4.1 \"Block formatting contexts\"' stack of a container's children") \
    X(LAYOUT_Q_GRID_AXIS, "css-grid-1 §11.3 \"Track Sizing Algorithm\"' tracks of one axis") \
    X(LAYOUT_Q_FLEX_CROSS, "css-flexbox-1 §9.6 \"Cross-Axis Alignment\"' content-based cross size") \
    X(LAYOUT_Q_FLEX_LINES, "css-flexbox-1 §9.3 \"Main Size Determination\"' lines and used main sizes") \
    X(LAYOUT_Q_FLEX_PLACE, "css-flexbox-1 §9.5 \"Main-Axis Alignment\"' and §9.6's operands of every item") \
    X(LAYOUT_Q_INTRINSIC_INLINE, "css-sizing-3 §5.1 \"Intrinsic Sizes\"' inline sizes of one box") \
    X(LAYOUT_Q_CONTENT_BOX, "CSS 2.1 §8.1 \"Box dimensions\"' content extent of one box on one axis") \
    X(LAYOUT_Q_ORIGIN, "CSS 2 §8.1 \"Box dimensions\"' border-box origin of one box") \
    X(LAYOUT_Q_FLEX_MAIN_BLOCK, "css-flexbox-1 §9.9.1 \"Flex Container Intrinsic Main Sizes\"' block-axis size") \
    X(LAYOUT_Q_TABLE_WIDTHS, \
      "CSS 2.1 §17.5.2 \"Table width algorithms: the 'table-layout' property\"' used column widths") \
    X(LAYOUT_Q_TABLE_HEIGHTS, "CSS 2.1 §17.5.3 \"Table height algorithms\"' used row heights") \
    X(LAYOUT_Q_FLOAT_PLACE, "CSS 2.2 §9.5.1 \"Positioning the float: the float property\"' margin box of one float")

#define LAYOUT_QUESTION_ENUM(id, label) id,
#define LAYOUT_QUESTION_LABEL(id, label) label,
typedef enum { LAYOUT_QUESTIONS(LAYOUT_QUESTION_ENUM) LAYOUT_Q__COUNT } LayoutQuestionKind;

/* Equality is over all four fields; `name` compares by value. `name` is borrowed from the asking frame, which
   is sound because the only questions that outlive their asking frame (a suspended question on a job's
   stack) carry no name. `code` encodes zero as "no numeric parameter", which is why a kind whose
   parameter can be zero encodes it one-based. */
typedef struct {
    LayoutQuestionKind kind;
    lxb_dom_element_t *element;
    const char        *name;
    unsigned           code;
} LayoutQuestion;

static inline LayoutQuestion layout_question(LayoutQuestionKind kind, lxb_dom_element_t *element,
                                             const char *name, unsigned code)
{
    LayoutQuestion q;

    q.kind = kind;
    q.element = element;
    q.name = name;
    q.code = code;
    return q;
}

bool layout_question_same(LayoutQuestion a, LayoutQuestion b);

/* What a stacked question answers, one member per kind (core/layout/layout_job.h). */
typedef union LayoutAnswer LayoutAnswer;

/* Buffer sizes for one rendered question and for a rendered chain. A chain that does not fit says so; this
   is a buffer on the aborting frame and not a limit on the chain. */
enum { LAYOUT_QUESTION_CHAIN_CAP = 512, LAYOUT_QUESTION_ASK_CAP = 224 };

/* One question, rendered into `buf`. Total: answers a sentence for a NULL buffer, a NULL element and an
   unknown kind. */
const char *layout_question_ask(LayoutQuestion q, char *buf, size_t cap);

#endif
