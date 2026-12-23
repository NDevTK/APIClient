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
#include <stdint.h>
#include <string.h>

#include <lexbor/dom/dom.h>

#include "core/css/css_length.h"

/* The kinds. A label is display text for a DFAIL reason and never an identity anything matches on. `code`, where it is
   more than 1:
   - USED_VALUE_PX: the property (used_value_px_property). UV_SIZED: the axis, box type and cyclic-percentage pass
     (used_value.c's uv_sized_code); css-flexbox-1 §9.4 "Cross Size Determination" step 7 lays a flex item out as a
     block-level box, a different question about the same element.
   - BF_BOX and BF_WALK, the stack of children its body asks for: the baseline pass plus one.
   - GRID_AXIS: the axis, constraint and emptiness (grid_track.c's gt_code).
   - CONTENT_BOX and CB_EXTENT: 1 for the width and 2 for the height, which for CB_EXTENT may be indefinite.
   - SCROLLING_AREA: the axis, and whether the box is the viewport, which its document element names (scrolling_area.c's
     sa_code).
   - TABLE_WIDTHS and TABLE_HEIGHTS: 1 with the size a flex or grid container assigns and 2 without it, of a table
     named by core/layout/table_box.h's `table_ref_key`. */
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
    X(LAYOUT_Q_OFFSET, "CSS 2.1 §10.1's border-box offset of one box from the box that places it") \
    X(LAYOUT_Q_ORIGIN, "CSS 2 §8.1 \"Box dimensions\"' border-box origin of one box") \
    X(LAYOUT_Q_FLEX_MAIN_BLOCK, "css-flexbox-1 §9.9.1 \"Flex Container Intrinsic Main Sizes\"' block-axis size") \
    X(LAYOUT_Q_TABLE_WIDTHS, \
      "CSS 2.1 §17.5.2 \"Table width algorithms: the 'table-layout' property\"' used column widths") \
    X(LAYOUT_Q_TABLE_HEIGHTS, "CSS 2.1 §17.5.3 \"Table height algorithms\"' used row heights") \
    X(LAYOUT_Q_FLOAT_PLACE, "CSS 2.2 §9.5.1 \"Positioning the float: the float property\"' margin box of one float") \
    X(LAYOUT_Q_CB_EXTENT, "CSS 2.1 §10.1 \"Definition of 'containing block'\"' extent of a containing block") \
    X(LAYOUT_Q_PERCENTAGE_HEIGHT, "css-flexbox-1 §9.8 \"Definite and Indefinite Sizes\"' percentages below an item") \
    X(LAYOUT_Q_BASELINE, "css-align-3 §9.1 \"Determining the Baselines of a Box\"' first baseline of a container") \
    X(LAYOUT_Q_OVERFLOW_REACH, "css-overflow-3 §3.3's reach of what is in a box on one side") \
    X(LAYOUT_Q_OVERFLOWS, "whether a box's scrolling area is past its edge on one axis") \
    X(LAYOUT_Q_SCROLLING_AREA, "CSSOM VIEW §2 \"Terminology\"' scrolling area extent on one axis") \
    X(LAYOUT_Q_SCROLL_BARS, "css-overflow-3 §5.1 \"Scrollbar Contributions to Sizing\"' scroll bars of one container")

#define LAYOUT_QUESTION_ENUM(id, label) id,
#define LAYOUT_QUESTION_LABEL(id, label) label,
typedef enum { LAYOUT_QUESTIONS(LAYOUT_QUESTION_ENUM) LAYOUT_Q__COUNT } LayoutQuestionKind;

/* `code` is nonzero, so a kind whose parameter can be zero encodes it one-based. */
typedef struct {
    LayoutQuestionKind kind;
    lxb_dom_element_t *element;
    unsigned           code;
} LayoutQuestion;

static inline LayoutQuestion layout_question(LayoutQuestionKind kind, lxb_dom_element_t *element, unsigned code)
{
    LayoutQuestion q;

    q.kind = kind;
    q.element = element;
    q.code = code;
    return q;
}

bool layout_question_same(LayoutQuestion a, LayoutQuestion b);

/* What a stacked question answers, one member per kind (core/layout/layout_job.h). */
typedef union LayoutAnswer LayoutAnswer;

/* Two lengths by their examples, and two answers of one question of `kind`, for an assert that compares one derivation with
   a second. An example is no value to branch on: a layout reads a concolic length through css_length.h. A NaN is itself
   here, since one derivation run twice agrees with itself. */
bool layout_example_same(CssPx a, CssPx b);
/* Whether two answers name one box: a pseudo-element's record is its job's (core/dom/pseudo_element.h), so two jobs'
   are told by the pair they stand for. */
bool layout_node_same(const lxb_dom_node_t *a, const lxb_dom_node_t *b);
/* Two answers of one question of `kind`, compared so. */
bool layout_answer_same(LayoutQuestionKind kind, const LayoutAnswer *a, const LayoutAnswer *b);

/* A digest of `a`'s every bit, facts and forms with the numbers: two answers with one digest are one answer to what reads them
   (core/layout/layout_cost.h). */
uint64_t layout_answer_digest(LayoutQuestionKind kind, const LayoutAnswer *a);
/* `v` taken into digest `h`; a length; and a name. */
static inline uint64_t layout_digest_u64(uint64_t h, uint64_t v)
{
    h = (h ^ v) * 0x9E3779B97F4A7C15ull;
    return (h ^ h >> 32) * 0xD6E8FEB86659FD93ull ^ h >> 29;
}
static inline uint64_t layout_digest_px(uint64_t h, CssPx v)
{
    uint64_t bits;

    memcpy(&bits, &v.px, sizeof bits);
    h = layout_digest_u64(h, bits);
    if (v.env == CSS_ENV_NONE) return h;
    h = layout_digest_u64(layout_digest_u64(h, (uint64_t)v.env), (uint64_t)(v.env >> 64));
    return layout_digest_u64(layout_digest_u64(h, (uintptr_t)v.realm), (uintptr_t)v.form);
}
/* The same length, bit for bit. */
static inline bool layout_px_same(CssPx a, CssPx b)
{
    return memcmp(&a.px, &b.px, sizeof a.px) == 0 && a.env == b.env && a.realm == b.realm && a.form == b.form;
}

/* Buffer sizes for one rendered question and for a rendered chain. A chain that does not fit says so; this
   is a buffer on the aborting frame and not a limit on the chain. */
enum { LAYOUT_QUESTION_CHAIN_CAP = 512, LAYOUT_QUESTION_ASK_CAP = 224 };

/* One question, rendered into `buf`. Total: answers a sentence for a NULL buffer, a NULL element and an
   unknown kind. */
const char *layout_question_ask(LayoutQuestion q, char *buf, size_t cap);

#endif
