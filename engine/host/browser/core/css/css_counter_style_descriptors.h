/* css-counter-styles-3 §3 "Defining Custom Counter Styles: the @counter-style rule"'s prelude and descriptors:
 * §2.1 "Counter Style Names"' <counter-style-name>, and the grammars of §3.1 "Counter algorithms: the system
 * descriptor" through §3.9 "Speech Synthesis: the speak-as descriptor", as Chrome 155.0.8059.84 parses them
 * (Blink's at_rule_counter_style_descriptor_parser.cc): an <image> symbol is refused, `speak-as` takes no
 * `spell-out` keyword (a <counter-style-name> spelled so is kept as a name), and an integer past the 32-bit
 * range is clamped to it. A value outside a grammar is ignored and leaves the rule valid (§3: "they do not make
 * the @counter-style rule invalid"), so every false or NULL answer here is a dropped declaration. */
#ifndef ENGINE_HOST_BROWSER_CORE_CSS_CSS_COUNTER_STYLE_DESCRIPTORS_H
#define ENGINE_HOST_BROWSER_CORE_CSS_CSS_COUNTER_STYLE_DESCRIPTORS_H

#include <stdbool.h>
#include <stddef.h>

/* The ten descriptors, in the order Blink's CSSCounterStyleRule::cssText writes them. */
typedef enum {
    CSS_CS_SYSTEM = 0,
    CSS_CS_SYMBOLS,
    CSS_CS_ADDITIVE_SYMBOLS,
    CSS_CS_NEGATIVE,
    CSS_CS_PREFIX,
    CSS_CS_SUFFIX,
    CSS_CS_PAD,
    CSS_CS_RANGE,
    CSS_CS_FALLBACK,
    CSS_CS_SPEAK_AS,
    CSS_CS_DESCRIPTOR_N
} CssCounterStyleDescriptor;

/* The descriptor's name (`additive-symbols`), and the descriptor `name` names, ASCII case-insensitively;
   -1 for a name that is none of the ten. */
const char *css_counter_style_descriptor_name(CssCounterStyleDescriptor d);
int css_counter_style_descriptor_of(const char *name);

/* §3.1's algorithms; `EXTENDS` is §3.1.7's, before the extended style is resolved. */
typedef enum {
    CSS_CS_SYSTEM_CYCLIC,
    CSS_CS_SYSTEM_NUMERIC,
    CSS_CS_SYSTEM_ALPHABETIC,
    CSS_CS_SYSTEM_SYMBOLIC,
    CSS_CS_SYSTEM_ADDITIVE,
    CSS_CS_SYSTEM_FIXED,
    CSS_CS_SYSTEM_EXTENDS
} CssCounterStyleSystemKind;

/* §3.8's <symbol>: a <string> or a <custom-ident>, its text unescaped. */
typedef struct {
    char *text;
    bool  ident;
} CssCounterSymbol;

/* One descriptor's parsed value. Which fields carry it is the descriptor's: `system` the kind with `first`
   (fixed's first symbol value) and `name` (extends' style); `symbols`, `negative`, `prefix` and `suffix` the
   symbols; `additive-symbols` the symbols with `ints` their weights; `pad` one symbol with `ints[0]` its length;
   `range` `ints` as lower and upper bound pairs (INT_MIN and INT_MAX for `infinite`), none for `auto`;
   `fallback` `name`; `speak-as` `name` (a keyword when `keyword`). `text` is the value serialized. All owned. */
typedef struct {
    CssCounterStyleSystemKind system;
    int                       first;
    CssCounterSymbol         *symbols;
    size_t                    n_symbols;
    int                      *ints;
    size_t                    n_ints;
    char                     *name;
    bool                      keyword;
    char                     *text;
} CssCounterStyleValue;

/* Parses `value` as descriptor `d`'s grammar; false (and nothing allocated) for a value outside it. */
bool css_counter_style_value_parse(CssCounterStyleDescriptor d, const char *value, size_t len,
                                   CssCounterStyleValue *out);
void css_counter_style_value_free(CssCounterStyleValue *v);

/* Blink's StyleRuleCounterStyle::HasValidSymbols: whether a rule of `system` with `symbols` symbols and
   `additive` additive tuples (-1 for a descriptor not declared) defines a counter style — §3.1's per-system
   minimums, and §3.1.7's "it must not contain a symbols or additive-symbols descriptor". */
bool css_counter_style_symbols_define(CssCounterStyleSystemKind system, long symbols, long additive);

/* The serialized value of descriptor `name` (lowercased by the caller) over the page's `value` span, or NULL
   for a value outside its grammar. Owned. */
char *css_counter_style_descriptor_value(const char *name, const char *value, size_t len);

/* §3's prelude, one <counter-style-name> that is not a non-overridable style (§3: "decimal or any of the
   predefined symbolic counter styles"), with nothing else but whitespace around it when `trim`, and nothing at
   all otherwise (CSSCounterStyleRule's `name` setter, Blink's ConsumeCounterStyleNameInPrelude then AtEnd). A
   predefined name is lowercased (§2.1). Owned; NULL outside the grammar. */
char *css_counter_style_prelude_name(const char *text, size_t len, bool trim);

#endif /* ENGINE_HOST_BROWSER_CORE_CSS_CSS_COUNTER_STYLE_DESCRIPTORS_H */
