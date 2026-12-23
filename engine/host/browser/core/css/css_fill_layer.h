/* The grammar `background` and `mask` share: a comma-separated list of layers (css-backgrounds-3 §2.10 "Backgrounds Shorthand: the
 * background property", css-masking-1 §7.9 "Mask Shorthand: the mask property"), whose image, position, size and repeat terms are
 * one grammar under two names. Blink's FillLayer. Each term's text is its specified value as Chrome 159.0.8154.112 writes it, and
 * every string answered is OWNED. */
#ifndef ENGINE_HOST_BROWSER_CORE_CSS_CSS_FILL_LAYER_H
#define ENGINE_HOST_BROWSER_CORE_CSS_CSS_FILL_LAYER_H

#include <stdbool.h>
#include <stddef.h>

/* More component values than the longest layer either grammar admits. */
#define CSS_FILL_LAYER_MAX_WORDS 16

char *css_fill_layer_strdup(const char *s);
char *css_fill_layer_dupn(const char *s, size_t n);

/* The canonical spelling in `set` of the word `w`, borrowed, or NULL. */
const char *css_fill_layer_keyword(const char *const *set, unsigned n, const char *w, size_t len);

/* The next top-level comma group of `text` from `*pos`, which starts at 0; a trailing comma leaves a last empty group. */
bool css_fill_layer_next_group(const char *text, size_t len, size_t *pos, const char **out, size_t *out_len);

/* The `k`th comma group of `text`, trimmed, or NULL past the last; `*count` (which may be NULL) receives how many there are. */
char *css_fill_layer_group_at(const char *text, unsigned k, unsigned *count);

/* The component values of one group into `w` and `wl`, a top-level `/` one of them; -1 past `max`. */
int css_fill_layer_words(const char *v, size_t n, const char **w, size_t *wl, int max);

/* How many of the `n` words from `w` are the term, 0 for none, with its text in `*out`. */
unsigned css_fill_layer_match_image(const char *const *w, const size_t *wl, unsigned n, char **out);
unsigned css_fill_layer_match_position(const char *const *w, const size_t *wl, unsigned n, char **out);
unsigned css_fill_layer_match_size(const char *const *w, const size_t *wl, unsigned n, char **out);
unsigned css_fill_layer_match_repeat(const char *const *w, const size_t *wl, unsigned n, char **out);

/* A text under construction; `s` is the caller's to free or to keep. */
typedef struct { char *s; size_t n, cap; } CssFillLayerBuf;
void css_fill_layer_buf_init(CssFillLayerBuf *b);
void css_fill_layer_buf_add(CssFillLayerBuf *b, const char *p, size_t n);
void css_fill_layer_buf_addz(CssFillLayerBuf *b, const char *p);

#endif
