/* Blink's locale-to-script mapping for font selection (third_party/blink/renderer/platform/text/
 * locale_to_script_mapping.cc at Chromium 159.0.8154.112): the script a content language selects fonts for,
 * which the followed Chrome's per-character fallback passes on as its locale. Its two tables are that file's
 * kScriptNameCodeList and kLocaleScriptList, generated from the fetched source. */
#ifndef ENGINE_HOST_BROWSER_CORE_FONTS_LOCALE_TO_SCRIPT_MAPPING_H
#define ENGINE_HOST_BROWSER_CORE_FONTS_LOCALE_TO_SCRIPT_MAPPING_H

#include <stddef.h>

#include <unicode/uscript.h>

/* ScriptNameToCode: the script an ISO 15924 code names (ASCII case-insensitive), with Blink's families merged
   (hira, kana, hrkt and jpan are USCRIPT_KATAKANA_OR_HIRAGANA); USCRIPT_INVALID_CODE for any other name. */
UScriptCode script_name_to_code(const char *name, size_t len);

/* LocaleToScriptCodeForFontSelection over `locale[0, len)`, a BCP 47 tag ('_' read as '-'): the longest prefix
   of whole subtags the locale table names, or the last 4-letter subtag of a prefix that names a script, else
   USCRIPT_COMMON. */
UScriptCode locale_to_script_code_for_font_selection(const char *locale, size_t len);

#endif /* ENGINE_HOST_BROWSER_CORE_FONTS_LOCALE_TO_SCRIPT_MAPPING_H */
