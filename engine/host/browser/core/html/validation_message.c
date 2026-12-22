/* See core/html/validation_message.h. */
#include <stdbool.h>
#include <stdio.h>
#include <string.h>

#include <lexbor/html/html.h>

#include "check.h"
#include "core/dom/attr_list.h"
#include "core/html/constraint_validation.h"
#include "core/html/html_form.h"
#include "core/html/input_number.h"
#include "core/html/validation_message.h"

#define VM_IS(flags, state) (((flags) & (1u << (state))) != 0)

/* The digits at `*p`, up to `max` of them; -1 for none. */
static int vm_digits(const char **p, int max)
{
    int v = 0, n = 0;

    for (; n < max && **p >= '0' && **p <= '9'; n++, (*p)++) v = v * 10 + (**p - '0');
    return n ? v : -1;
}

/* `YYYY-MM-DD` as MM/DD/YYYY. */
static void vm_date(const char **p, char *out, size_t cap)
{
    int y = vm_digits(p, 6), m, d;

    if (**p == '-') (*p)++;
    m = vm_digits(p, 2);
    if (**p == '-') (*p)++;
    d = vm_digits(p, 2);
    DCHECK(y > 0 && m > 0 && d > 0, "a date a number was converted to is no valid date string");
    snprintf(out, cap, "%02d/%02d/%04d", m, d, y);
}

/* `HH:MM[:SS[.sss]]` on the 12-hour clock. */
static void vm_time(const char *p, char *out, size_t cap)
{
    int h = vm_digits(&p, 2), m;

    if (*p == ':') p++;
    m = vm_digits(&p, 2);
    DCHECK(h >= 0 && m >= 0, "a time a number was converted to is no valid time string");
    /* What follows the minutes is the seconds, written as they stand. */
    snprintf(out, cap, "%d:%02d%s\xe2\x80\xaf%s", h % 12 ? h % 12 : 12, m, p, h < 12 ? "AM" : "PM");
}

/* `n` of state `st` as Blink's InputType::LocalizeValue writes it. */
static void vm_value(JSContext *ctx, HtmlInputState st, double n, char *out, size_t cap)
{
    static const char *const MONTH[] = { "January", "February", "March", "April", "May", "June", "July", "August",
                                         "September", "October", "November", "December" };
    JSValue v = input_number_to_string(ctx, st, n);
    const char *s = JS_IsUndefined(v) ? NULL : JS_ToCString(ctx, v), *p = s;
    char date[32], time[32];
    int y, m;

    out[0] = '\0';
    if (s == NULL) {
        JS_FreeValue(ctx, v);
        return;
    }
    switch (st) {
    case INPUT_STATE_DATE:
        vm_date(&p, out, cap);
        break;
    case INPUT_STATE_TIME:
        vm_time(p, out, cap);
        break;
    case INPUT_STATE_DATETIME_LOCAL:
        vm_date(&p, date, sizeof date);
        if (*p == 'T' || *p == ' ') p++;
        vm_time(p, time, sizeof time);
        snprintf(out, cap, "%s, %s", date, time);
        break;
    case INPUT_STATE_MONTH:
        y = vm_digits(&p, 6);
        if (*p == '-') p++;
        m = vm_digits(&p, 2);
        DCHECK(m >= 1 && m <= 12, "a month a number was converted to is no valid month string");
        snprintf(out, cap, "%s %d", MONTH[m - 1], y);
        break;
    case INPUT_STATE_WEEK:
        y = vm_digits(&p, 6);
        while (*p == '-' || *p == 'W') p++;
        m = vm_digits(&p, 2);
        snprintf(out, cap, "Week %02d, %d", m, y);
        break;
    default:
        snprintf(out, cap, "%s", s);
        break;
    }
    JS_FreeCString(ctx, s);
    JS_FreeValue(ctx, v);
}

/* The states of InputType::IsSteppable's controls, in its order. */
static JSValue vm_range(JSContext *ctx, lxb_dom_element_t *el, HtmlInputState st, const char *value, size_t len)
{
    InputStepRange r;
    char lo[64] = "", hi[64] = "", out[256];
    double x, up, down;
    bool number = st == INPUT_STATE_NUMBER || st == INPUT_STATE_RANGE, up_in, down_in;

    if (!input_number_from_string(st, value, len, &x)) return JS_NewString(ctx, "");
    input_step_range_of(el, st, &r);
    if (r.has_min) vm_value(ctx, st, r.min, lo, sizeof lo);
    if (r.has_max) vm_value(ctx, st, r.max, hi, sizeof hi);
    if (r.has_min && r.has_max && r.min > r.max && !r.reversed) {
        snprintf(out, sizeof out, number ? "Minimum value (%s) must be less than the maximum value (%s)."
                                         : "Minimum date (%s) must come before Maximum date (%s).", lo, hi);
    } else if (r.reversed && x < r.min && x > r.max) {
        snprintf(out, sizeof out, "Value must be between %s and %s.", lo, hi);
    } else if (r.has_min && r.has_max && r.min == r.max && x != r.min) {
        snprintf(out, sizeof out, "Value must be %s.", lo);
    } else if (r.has_min && !r.reversed && x < r.min) {
        snprintf(out, sizeof out, number ? "Value must be greater than or equal to %s." : "Value must be %s or later.",
                 lo);
    } else if (r.has_max && !r.reversed && x > r.max) {
        snprintf(out, sizeof out, number ? "Value must be less than or equal to %s." : "Value must be %s or earlier.",
                 hi);
    } else if (input_step_mismatch(x, &r)) {
        up = input_step_align_up(x, &r);
        down = input_step_align_down(x, &r);
        up_in = !r.has_max || up <= r.max;
        down_in = !r.has_min || down >= r.min;
        vm_value(ctx, st, down, lo, sizeof lo);
        vm_value(ctx, st, up, hi, sizeof hi);
        if (up_in && down_in)
            snprintf(out, sizeof out, "Please enter a valid value. The two nearest valid values are %s and %s.", lo, hi);
        else
            snprintf(out, sizeof out, "Please enter a valid value. The nearest valid value is %s.", down_in ? lo : hi);
    } else {
        out[0] = '\0';
    }
    return JS_NewString(ctx, out);
}

static bool vm_is_space(char c)
{
    return c == ' ' || c == '\t' || c == '\n' || c == '\f' || c == '\r';
}

/* The first character of `s[0, n)` that a local part, or a domain, may not hold, `*len` its bytes; NULL for none. */
static const char *vm_bad_character(const char *s, size_t n, bool domain, size_t *len)
{
    size_t i;

    for (i = 0; i < n; i++) {
        unsigned char c = (unsigned char)s[i];
        bool alnum = (c >= '0' && c <= '9') || ((c | 0x20) >= 'a' && (c | 0x20) <= 'z');

        if (alnum || c == '.' || c == '-' || (!domain && c != 0 && strchr("!#$%&'*+/=?^_`{|}~", c) != NULL)) continue;
        for (*len = 1; i + *len < n && ((unsigned char)s[i + *len] & 0xC0) == 0x80; (*len)++) {}
        return s + i;
    }
    return NULL;
}

/* EmailInputType::TypeMismatchText for the address `s[0, n)`. */
static JSValue vm_address(JSContext *ctx, const char *s, size_t n, bool multiple)
{
    const char *at = n ? memchr(s, '@', n) : NULL, *bad, *domain;
    size_t local, dn, bad_n = 0, cap = n + 128;
    char *out = js_malloc(ctx, cap);
    bool dots;
    JSValue v;

    CHECK(out != NULL, "out of memory wording a validation message");
    local = at ? (size_t)(at - s) : n;
    domain = at ? at + 1 : s + n;
    dn = n - (size_t)(domain - s);
    dots = dn != 0 && (domain[0] == '.' || domain[dn - 1] == '.');
    for (size_t i = 0; i + 1 < dn; i++) dots = dots || (domain[i] == '.' && domain[i + 1] == '.');
    if (n == 0)
        snprintf(out, cap, "Please enter a non-empty email address.");
    else if (!at)
        snprintf(out, cap, "Please include an '@' in the email address. '%.*s' is missing an '@'.", (int)n, s);
    else if (local == 0)
        snprintf(out, cap, "Please enter a part followed by '@'. '%.*s' is incomplete.", (int)n, s);
    else if (dn == 0)
        snprintf(out, cap, "Please enter a part following '@'. '%.*s' is incomplete.", (int)n, s);
    else if ((bad = vm_bad_character(s, local, false, &bad_n)) != NULL)
        snprintf(out, cap, "A part followed by '@' should not contain the symbol '%.*s'.", (int)bad_n, bad);
    else if ((bad = vm_bad_character(domain, dn, true, &bad_n)) != NULL)
        snprintf(out, cap, "A part following '@' should not contain the symbol '%.*s'.", (int)bad_n, bad);
    else if (dots)
        snprintf(out, cap, "'.' is used at a wrong position in '%.*s'.", (int)dn, domain);
    else
        snprintf(out, cap, multiple ? "Please enter a comma separated list of email addresses."
                                    : "Please enter an email address.");
    v = JS_NewString(ctx, out);
    js_free(ctx, out);
    return v;
}

/* The message about the first address that is not valid. */
static JSValue vm_email(JSContext *ctx, lxb_dom_element_t *el, const char *s, size_t len)
{
    size_t start = 0, i, a, b;

    if (dom_attr_get_ns(el, NULL, "multiple") == NULL) return vm_address(ctx, s, len, false);
    for (i = 0; i <= len; i++) {
        if (i != len && s[i] != ',') continue;
        for (a = start, b = i; a < b && vm_is_space(s[a]); a++) {}
        while (b > a && vm_is_space(s[b - 1])) b--;
        if (!constraint_validation_is_valid_email(s + a, b - a)) return vm_address(ctx, s + a, b - a, true);
        start = i + 1;
    }
    return JS_NewString(ctx, "");
}

JSValue validation_message_of(JSContext *ctx, lxb_dom_element_t *el, uint32_t flags, const char *value, size_t len)
{
    lxb_dom_node_t *n = lxb_dom_interface_node(el);
    HtmlInputState st;

    if (lxb_html_tree_node_is(n, LXB_TAG_SELECT))
        return JS_NewString(ctx, VM_IS(flags, CV_VALUE_MISSING) ? "Please select an item in the list." : "");
    if (!lxb_html_tree_node_is(n, LXB_TAG_INPUT))
        return JS_NewString(ctx, VM_IS(flags, CV_VALUE_MISSING) ? "Please fill out this field." : "");
    st = html_form_input_state(n);
    if (VM_IS(flags, CV_BAD_INPUT))
        return JS_NewString(ctx, st == INPUT_STATE_NUMBER ? "Please enter a number." : "Invalid value.");
    if (VM_IS(flags, CV_VALUE_MISSING)) {
        switch (st) {
        case INPUT_STATE_CHECKBOX: return JS_NewString(ctx, "Please check this box if you want to proceed.");
        case INPUT_STATE_RADIO:    return JS_NewString(ctx, "Please select one of these options.");
        case INPUT_STATE_FILE:
            return JS_NewString(ctx, dom_attr_get_ns(el, NULL, "multiple") ? "Please select one or more files."
                                                                           : "Please select a file.");
        default:                   return JS_NewString(ctx, "Please fill out this field.");
        }
    }
    if (VM_IS(flags, CV_TYPE_MISMATCH))
        return st == INPUT_STATE_EMAIL ? vm_email(ctx, el, value, len) : JS_NewString(ctx, "Please enter a URL.");
    if (VM_IS(flags, CV_PATTERN_MISMATCH)) return JS_NewString(ctx, "Please match the requested format.");
    DCHECK(!VM_IS(flags, CV_TOO_LONG) && !VM_IS(flags, CV_TOO_SHORT),
           "a control suffers from being too long or too short, which has no message here: build Blink's "
           "ValidationMessageTooLongText and ValidationMessageTooShortText");
    return input_number_applies(st) ? vm_range(ctx, el, st, value, len) : JS_NewString(ctx, "");
}
