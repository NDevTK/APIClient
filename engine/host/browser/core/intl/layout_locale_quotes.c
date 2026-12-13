/* Blink's LayoutLocale::GetQuotesData over ICU's ulocdata. See layout_locale_quotes.h. */
#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>
#include <string.h>

#include <unicode/uenum.h>
#include <unicode/uloc.h>
#include <unicode/ulocdata.h>

#include "check.h"
#include "core/intl/layout_locale_quotes.h"

const uint16_t LAYOUT_LOCALE_BASIC_QUOTES[4] = { 0x201c, 0x201d, 0x2018, 0x2019 };

/* Blink's GetQuotesDataForIcuLocale: ICU locale `loc`'s quotation start and end, then its alternate pair, each
   exactly one UTF-16 code unit (Blink's QuotesData holds one per mark). */
static bool llq_icu_locale(const char *loc, uint16_t marks[4])
{
    static const ULocaleDataDelimiterType TYPES[4] = {
        ULOCDATA_QUOTATION_START, ULOCDATA_QUOTATION_END, ULOCDATA_ALT_QUOTATION_START, ULOCDATA_ALT_QUOTATION_END,
    };
    UErrorCode st = U_ZERO_ERROR;
    ULocaleData *uld = ulocdata_open(loc, &st);
    bool ok = U_SUCCESS(st);
    size_t i;

    for (i = 0; ok && i < 4; i++) {
        UChar mark[1];
        int32_t n = ulocdata_getDelimiter(uld, TYPES[i], mark, 1, &st);

        ok = U_SUCCESS(st) && n == 1;
        if (ok) marks[i] = mark[0];
    }
    if (uld != NULL) ulocdata_close(uld);
    return ok;
}

/* Blink's GetQuotesDataForLanguage: the first of ICU's available locales whose name equals `lang[0, len)`
   ignoring ASCII case, whose delimiters answer; false where none is named or the one named has none. */
static bool llq_language(const char *lang, size_t len, uint16_t marks[4])
{
    UErrorCode st = U_ZERO_ERROR;
    UEnumeration *locs = uloc_openAvailableByType(ULOC_AVAILABLE_DEFAULT, &st);
    const char *loc;
    bool found = false, ok = false;

    CHECKF(U_SUCCESS(st), "ICU cannot enumerate its available locales: %s", u_errorName(st));
    while (!found && (loc = uenum_next(locs, NULL, &st)) != NULL && U_SUCCESS(st)) {
        size_t i;

        if (strlen(loc) != len) continue;
        for (i = 0; i < len; i++) {
            char a = loc[i], b = lang[i];

            if (a >= 'A' && a <= 'Z') a = (char)(a - 'A' + 'a');
            if (b >= 'A' && b <= 'Z') b = (char)(b - 'A' + 'a');
            if (a != b) break;
        }
        if (i == len) {
            found = true;
            ok = llq_icu_locale(loc, marks);
        }
    }
    uenum_close(locs);
    return ok;
}

bool layout_locale_quotes(const char *lang, size_t len, uint16_t marks[4])
{
    char norm[128];
    size_t i, at = len;

    DCHECK(lang != NULL || len == 0, "a content language's quotation marks were asked of no language");
    /* A tag longer than any ICU locale name equals none of them, nor does any prefix that keeps a subtag
       past the buffer, so only the prefixes that fit are tried. */
    while (at > sizeof norm - 1) {
        while (at > 0 && lang[at - 1] != '-' && lang[at - 1] != '_') at--;
        if (at > 0) at--;
    }
    /* "BCP 47 uses '-' as the delimiter but ICU uses '_'." */
    for (i = 0; i < at; i++) norm[i] = lang[i] == '-' ? '_' : lang[i];
    norm[at] = '\0';
    /* "Try the exact locale first, then remove subtags one at a time." */
    while (at > 0) {
        if (llq_language(norm, at, marks)) return true;
        while (at > 0 && norm[at - 1] != '_') at--;
        if (at == 0) break;
        at--;
    }
    return false;
}
