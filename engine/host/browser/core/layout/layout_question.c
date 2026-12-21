/* The layout question and its formatter — see layout_question.h. Nothing here may assert: a DFAILF message
   reaches it, and box_subject.h states why such a helper answers with a sentence. */
#include <stdbool.h>
#include <stddef.h>
#include <stdio.h>

#include <lexbor/dom/dom.h>

#include "core/layout/box_subject.h"
#include "core/layout/layout_question.h"
#include "core/layout/used_value.h"

static const char *const LAYOUT_QUESTION_LABELS[] = { LAYOUT_QUESTIONS(LAYOUT_QUESTION_LABEL) };

static const char *layout_question_label(LayoutQuestionKind kind)
{
    if ((unsigned) kind >= (unsigned) LAYOUT_Q__COUNT) return "(a layout question of no declared kind)";
    return LAYOUT_QUESTION_LABELS[kind];
}

bool layout_question_same(LayoutQuestion a, LayoutQuestion b)
{
    return a.kind == b.kind && a.element == b.element && a.code == b.code;
}

const char *layout_question_ask(LayoutQuestion q, char *buf, size_t cap)
{
    char sbuf[160];
    char pbuf[96];
    int n;

    if (buf == NULL || cap == 0) return "(nowhere to compose a layout question)";
    if (q.kind == LAYOUT_Q_USED_VALUE_PX && used_value_px_property(q.code) != NULL)
        n = snprintf(pbuf, sizeof pbuf, " `%s`", used_value_px_property(q.code));
    else
        n = snprintf(pbuf, sizeof pbuf, " #%u", q.code);
    if (n < 0) pbuf[0] = '\0';
    n = snprintf(buf, cap, "%s%s of %s", layout_question_label(q.kind), pbuf,
                 box_subject(q.element, sbuf, sizeof sbuf));
    return n < 0 ? "(a layout question that could not be composed)" : buf;
}
