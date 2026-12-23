/* HTML §3.2.2 "Elements in the DOM": HTMLElement, the interface of each HTML element, and what is on their
   prototypes.

   The local name decides the interface. The pairs are generated from the standard into element_interfaces.h by
   engine/elemgen.mjs. The reflections are written here, one table per interface, and joined to the pairs by
   interface name. A member whose getter or setter has steps of its own is not a reflection: the component that
   owns the steps installs it on the prototype it is handed here. */

/* Named residual. Not covered: the members engine/idlgen.mjs lists as absent on these interfaces. Next diff
   builds: the constraint validation members on the controls and the form, over constraint_validation.c. Absence
   shows as: a TypeError from `form.checkValidity()`. */
#include <string.h>

#include <lexbor/html/html.h>   /* <template>'s content */

#include "check.h"
#include "quickjs.h"
#include "core/agent_state.h"
#include "core/idl_args.h"
#include "core/realm.h"
#include "core/dom/node.h"
#include "core/dom/document.h"   /* the document an event handler's target acts for */
#include "core/frame/window.h"
#include "core/frame/window_proxy.h"
#include "core/scripting.h"   /* whether scripting is disabled for a node */
#include "core/dom/element.h"
#include "core/dom/dom_token_list.h"
#include "core/html/hyperlink.h"
#include "core/html/html_iframe.h"
#include "core/html/html_style_element.h"
#include "core/html/html_script.h"
#include "core/html/html_image.h"
#include "core/html/image_input_type.h"
#include "core/html/html_audio.h"
#include "core/html/html_option.h"
#include "core/html/html_output.h"
#include "core/html/toggle_event_task.h"
#include "core/html/activation_behavior.h"
#include "core/html/html_link.h"
#include "core/html/element_load_event.h"
#include "core/html/html_base_element.h"
#include "core/html/autofill.h"   /* `autocomplete` */
#include "core/html/form_submission_attributes.h"   /* `action` and `formAction` */
#include "core/html/nonce_attribute.h"   /* `nonce` */
#include "core/html/html_meter.h"
#include "core/html/html_progress.h"
#include "core/html/html_select.h"
#include "core/html/html_table.h"
#include "core/events/event_target.h"
#include "core/html/constraint_validation.h"
#include "core/html/custom_elements.h"
#include "core/dom/slot.h"
#include "core/html/element_internals.h"
#include "core/html/focus.h"
#include "core/html/html_canvas_element.h"
#include "core/html/html_dialog.h"
#include "core/html/popover.h"
#include "core/html/popover_target.h"
#include "core/html/media_element.h"
#include "core/html/html_element.h"
#include "core/html/element_interfaces.h"   /* generated */
#include "core/css/css_style_declaration.h"
#include "core/html/form_data_event.h"
#include "core/html/html_form.h"
#include "core/html/dom_string_map.h"
#include "core/html/global_attributes.h"
#include "core/html/cors_settings_attribute.h"     /* `crossorigin` */
#include "core/html/lazy_loading_attribute.h"      /* `loading` */
#include "core/html/referrer_policy_attribute.h"   /* `referrerpolicy` */
#include "core/html/directionality.h"              /* `dir` */
#include "core/html/html_element_view.h"
#include "core/html/inner_text.h"
#include "core/html/declarative_shadow.h"

static JSClassID g_html_class;      /* HTMLElement, whose slot in each realm holds the prototype */
static JSClassID g_unknown_class;   /* HTMLUnknownElement, likewise */
static int g_html_ready;
static JSAtom  g_dataset_key = JS_ATOM_NULL;   /* the element's cached `dataset`, on its wrapper */

/* `inputmode` (§6.8.9). No defaults, so an absent or unknown value has no state and reflects "". */
enum { IM_NONE = 0, IM_TEXT, IM_TEL, IM_URL, IM_EMAIL, IM_NUMERIC, IM_DECIMAL, IM_SEARCH };
static const EnumeratedKeyword INPUTMODE_KW[] = {
    { "none", IM_NONE }, { "text", IM_TEXT }, { "tel", IM_TEL }, { "url", IM_URL },
    { "email", IM_EMAIL }, { "numeric", IM_NUMERIC }, { "decimal", IM_DECIMAL }, { "search", IM_SEARCH },
    { NULL, 0 }
};
static const EnumeratedAttribute INPUTMODE_ATTR = {
    INPUTMODE_KW, ENUMERATED_NO_STATE, ENUMERATED_NO_STATE, ENUMERATED_NO_STATE
};

/* `enterkeyhint` (§6.8.10), likewise without defaults. */
enum { EKH_ENTER = 0, EKH_DONE, EKH_GO, EKH_NEXT, EKH_PREVIOUS, EKH_SEARCH, EKH_SEND };
static const EnumeratedKeyword ENTERKEYHINT_KW[] = {
    { "enter", EKH_ENTER }, { "done", EKH_DONE }, { "go", EKH_GO }, { "next", EKH_NEXT },
    { "previous", EKH_PREVIOUS }, { "search", EKH_SEARCH }, { "send", EKH_SEND },
    { NULL, 0 }
};
static const EnumeratedAttribute ENTERKEYHINT_ATTR = {
    ENTERKEYHINT_KW, ENUMERATED_NO_STATE, ENUMERATED_NO_STATE, ENUMERATED_NO_STATE
};

/* `as` on `<link>` (§4.2.4): the preload destinations (§4.6.8.20) and the module preload destinations
   (§4.6.8.12), without defaults. Fetch's other destinations are not keywords here. */
enum { LINK_AS_FETCH = 0, LINK_AS_FONT, LINK_AS_IMAGE, LINK_AS_SCRIPT, LINK_AS_STYLE, LINK_AS_TRACK,
       LINK_AS_JSON, LINK_AS_TEXT, LINK_AS_AUDIOWORKLET, LINK_AS_PAINTWORKLET, LINK_AS_SERVICEWORKER,
       LINK_AS_SHAREDWORKER, LINK_AS_WORKER };
static const EnumeratedKeyword LINK_AS_KW[] = {
    { "fetch", LINK_AS_FETCH }, { "font", LINK_AS_FONT }, { "image", LINK_AS_IMAGE },
    { "script", LINK_AS_SCRIPT }, { "style", LINK_AS_STYLE }, { "track", LINK_AS_TRACK },
    { "json", LINK_AS_JSON }, { "text", LINK_AS_TEXT }, { "audioworklet", LINK_AS_AUDIOWORKLET },
    { "paintworklet", LINK_AS_PAINTWORKLET }, { "serviceworker", LINK_AS_SERVICEWORKER },
    { "sharedworker", LINK_AS_SHAREDWORKER }, { "worker", LINK_AS_WORKER },
    { NULL, 0 }
};
static const EnumeratedAttribute LINK_AS_ATTR = {
    LINK_AS_KW, ENUMERATED_NO_STATE, ENUMERATED_NO_STATE, ENUMERATED_NO_STATE
};

/* `decoding` on `<img>` (§4.8.4.3.4). Both defaults are Auto. */
enum { DECODING_AUTO = 0, DECODING_SYNC, DECODING_ASYNC };
static const EnumeratedKeyword DECODING_KW[] = {
    { "sync", DECODING_SYNC }, { "async", DECODING_ASYNC }, { "auto", DECODING_AUTO }, { NULL, 0 }
};
static const EnumeratedAttribute DECODING_ATTR = {
    DECODING_KW, DECODING_AUTO, DECODING_AUTO, DECODING_AUTO
};

/* `fetchpriority` (§2.5.9 "Fetch priority attributes"). Both defaults are Auto. */
enum { FETCH_PRIORITY_AUTO = 0, FETCH_PRIORITY_HIGH, FETCH_PRIORITY_LOW };
static const EnumeratedKeyword FETCH_PRIORITY_KW[] = {
    { "high", FETCH_PRIORITY_HIGH }, { "low", FETCH_PRIORITY_LOW }, { "auto", FETCH_PRIORITY_AUTO }, { NULL, 0 }
};
static const EnumeratedAttribute FETCH_PRIORITY_ATTR = {
    FETCH_PRIORITY_KW, FETCH_PRIORITY_AUTO, FETCH_PRIORITY_AUTO, FETCH_PRIORITY_AUTO
};

/* `scope` on `<td>` and `<th>` (§4.9.10 "The th element"). The Auto state, both defaults', has no keyword. */
enum { SCOPE_ROW = 0, SCOPE_COL, SCOPE_ROWGROUP, SCOPE_COLGROUP };
static const EnumeratedKeyword SCOPE_KW[] = {
    { "row", SCOPE_ROW }, { "col", SCOPE_COL }, { "rowgroup", SCOPE_ROWGROUP }, { "colgroup", SCOPE_COLGROUP },
    { NULL, 0 }
};
static const EnumeratedAttribute SCOPE_ATTR = {
    SCOPE_KW, ENUMERATED_NO_STATE, ENUMERATED_NO_STATE, ENUMERATED_NO_STATE
};

/* `kind` on `<track>` (§4.8.10). The missing value default is subtitles and the invalid value default metadata. */
enum { TRACK_SUBTITLES = 0, TRACK_CAPTIONS, TRACK_DESCRIPTIONS, TRACK_CHAPTERS, TRACK_METADATA };
static const EnumeratedKeyword TRACK_KIND_KW[] = {
    { "subtitles", TRACK_SUBTITLES }, { "captions", TRACK_CAPTIONS },
    { "descriptions", TRACK_DESCRIPTIONS }, { "chapters", TRACK_CHAPTERS },
    { "metadata", TRACK_METADATA }, { NULL, 0 }
};
static const EnumeratedAttribute TRACK_KIND_ATTR = {
    TRACK_KIND_KW, TRACK_SUBTITLES, TRACK_METADATA, TRACK_METADATA
};

/* HTMLElement's reflections. `autocapitalize` is global_attributes.c's. */
static const ElReflect R_HTML[] = {
    { "title", "title", REFLECT_STRING }, { "lang", "lang", REFLECT_STRING },
    { "dir", "dir", REFLECT_ENUM, .en = &DIR_ATTRIBUTE },
    { "accessKey", "accesskey", REFLECT_STRING },
    { "enterKeyHint", "enterkeyhint", REFLECT_ENUM, .en = &ENTERKEYHINT_ATTR },
    { "inputMode", "inputmode", REFLECT_ENUM, .en = &INPUTMODE_ATTR },
    { "popover", "popover", REFLECT_ENUM_NULLABLE, .en = &POPOVER_ATTRIBUTE },
    { "hidden", "hidden", REFLECT_BOOL }, { "inert", "inert", REFLECT_BOOL },
    /* clamped to 0 to 8 */
    { "headingOffset", "headingoffset", REFLECT_ULONG, 0, false, 0, 8, true },
    { "headingReset", "headingreset", REFLECT_BOOL },
};

/* HTMLOrSVGOrMathMLElement's one reflection. */
static const ElReflect R_HTML_OR_SVG_OR_MATHML[] = {
    { "autofocus", "autofocus", REFLECT_BOOL },
};

/* The reflections of each interface.

   Named residual. Not covered: `blocking` on `<link>`, `<script>` and `<style>` (a DOMTokenList), `<input>`'s `width` and `height`, whose getters answer the rendered or intrinsic size, and
   `<marquee>`'s `loop`. Next diff builds: the token lists beside `relList`, and the last three as members with steps of
   their own. Absence shows as: `link.blocking.add("render")` throwing a TypeError. */

/* `href` is hyperlink.c's. */
static const ElReflect R_ANCHOR[] = {
    { "target", "target", REFLECT_STRING },
    { "rel", "rel", REFLECT_STRING }, { "download", "download", REFLECT_STRING },
    { "ping", "ping", REFLECT_STRING },
    { "hreflang", "hreflang", REFLECT_STRING }, { "type", "type", REFLECT_STRING },
    { "referrerPolicy", "referrerpolicy", REFLECT_ENUM, .en = &REFERRER_POLICY_ATTRIBUTE },
    /* §16.3.3's */
    { "coords", "coords", REFLECT_STRING }, { "charset", "charset", REFLECT_STRING },
    { "name", "name", REFLECT_STRING }, { "rev", "rev", REFLECT_STRING },
    { "shape", "shape", REFLECT_STRING },
};
static const ElReflect R_AREA[] = {
    { "target", "target", REFLECT_STRING },
    { "rel", "rel", REFLECT_STRING }, { "alt", "alt", REFLECT_STRING },
    { "download", "download", REFLECT_STRING }, { "ping", "ping", REFLECT_STRING },
    { "referrerPolicy", "referrerpolicy", REFLECT_ENUM, .en = &REFERRER_POLICY_ATTRIBUTE },
    { "coords", "coords", REFLECT_STRING }, { "shape", "shape", REFLECT_STRING },
    /* §16.3.3's */
    { "noHref", "nohref", REFLECT_BOOL },
};
static const ElReflect R_LINK[] = {
    { "href", "href", REFLECT_URL }, { "rel", "rel", REFLECT_STRING },
    { "type", "type", REFLECT_STRING }, { "media", "media", REFLECT_STRING },
    { "as", "as", REFLECT_ENUM, .en = &LINK_AS_ATTR },
    { "crossOrigin", "crossorigin", REFLECT_ENUM_NULLABLE, .en = &CORS_SETTINGS_ATTRIBUTE },
    { "integrity", "integrity", REFLECT_STRING },
    { "referrerPolicy", "referrerpolicy", REFLECT_ENUM, .en = &REFERRER_POLICY_ATTRIBUTE },
    { "disabled", "disabled", REFLECT_BOOL },
    { "hreflang", "hreflang", REFLECT_STRING }, { "imageSrcset", "imagesrcset", REFLECT_STRING },
    { "imageSizes", "imagesizes", REFLECT_STRING },
    { "fetchPriority", "fetchpriority", REFLECT_ENUM, .en = &FETCH_PRIORITY_ATTR },
    /* §16.3.3's */
    { "charset", "charset", REFLECT_STRING }, { "rev", "rev", REFLECT_STRING },
    { "target", "target", REFLECT_STRING },
};
/* `async` is html_script.c's. */
static const ElReflect R_SCRIPT[] = {
    { "src", "src", REFLECT_URL }, { "type", "type", REFLECT_STRING },
    { "integrity", "integrity", REFLECT_STRING },
    { "crossOrigin", "crossorigin", REFLECT_ENUM_NULLABLE, .en = &CORS_SETTINGS_ATTRIBUTE },
    { "referrerPolicy", "referrerpolicy", REFLECT_ENUM, .en = &REFERRER_POLICY_ATTRIBUTE },
    { "defer", "defer", REFLECT_BOOL },
    { "noModule", "nomodule", REFLECT_BOOL },
    { "fetchPriority", "fetchpriority", REFLECT_ENUM, .en = &FETCH_PRIORITY_ATTR },
    /* §16.3.3's */
    { "charset", "charset", REFLECT_STRING }, { "event", "event", REFLECT_STRING },
    { "htmlFor", "for", REFLECT_STRING },
};
static const ElReflect R_IMG[] = {
    { "src", "src", REFLECT_URL }, { "srcset", "srcset", REFLECT_STRING },
    { "sizes", "sizes", REFLECT_STRING }, { "alt", "alt", REFLECT_STRING },
    { "useMap", "usemap", REFLECT_STRING },
    { "crossOrigin", "crossorigin", REFLECT_ENUM_NULLABLE, .en = &CORS_SETTINGS_ATTRIBUTE },
    { "referrerPolicy", "referrerpolicy", REFLECT_ENUM, .en = &REFERRER_POLICY_ATTRIBUTE },
    { "loading", "loading", REFLECT_ENUM, .en = &LAZY_LOADING_ATTRIBUTE },
    { "decoding", "decoding", REFLECT_ENUM, .en = &DECODING_ATTR }, { "isMap", "ismap", REFLECT_BOOL },
    { "fetchPriority", "fetchpriority", REFLECT_ENUM, .en = &FETCH_PRIORITY_ATTR },
    /* §16.3.3's */
    { "name", "name", REFLECT_STRING }, { "lowsrc", "lowsrc", REFLECT_URL },
    { "align", "align", REFLECT_STRING }, { "hspace", "hspace", REFLECT_ULONG },
    { "vspace", "vspace", REFLECT_ULONG }, { "longDesc", "longdesc", REFLECT_URL },
    { "border", "border", REFLECT_STRING_NULL_EMPTY },
};
/* `srcdoc`'s own steps are those of a reflected string, with the trusted type check that js_el_reflect_set
   makes for every row. */
static const ElReflect R_IFRAME[] = {
    { "src", "src", REFLECT_URL }, { "srcdoc", "srcdoc", REFLECT_STRING },
    { "name", "name", REFLECT_STRING }, { "allow", "allow", REFLECT_STRING },
    { "referrerPolicy", "referrerpolicy", REFLECT_ENUM, .en = &REFERRER_POLICY_ATTRIBUTE },
    { "loading", "loading", REFLECT_ENUM, .en = &LAZY_LOADING_ATTRIBUTE },
    { "allowFullscreen", "allowfullscreen", REFLECT_BOOL },
    { "width", "width", REFLECT_STRING }, { "height", "height", REFLECT_STRING },
    /* §16.3.3's */
    { "align", "align", REFLECT_STRING }, { "scrolling", "scrolling", REFLECT_STRING },
    { "frameBorder", "frameborder", REFLECT_STRING }, { "longDesc", "longdesc", REFLECT_URL },
    { "marginHeight", "marginheight", REFLECT_STRING_NULL_EMPTY },
    { "marginWidth", "marginwidth", REFLECT_STRING_NULL_EMPTY },
};
/* `action` and `formAction` are form_submission_attributes.c's. */
static const ElReflect R_FORM[] = {
    { "method", "method", REFLECT_ENUM, .en = &HTML_FORM_METHOD_ATTRIBUTE },
    { "name", "name", REFLECT_STRING }, { "target", "target", REFLECT_STRING },
    { "enctype", "enctype", REFLECT_ENUM, .en = &HTML_FORM_ENCTYPE_ATTRIBUTE },
    { "acceptCharset", "accept-charset", REFLECT_STRING },
    { "autocomplete", "autocomplete", REFLECT_ENUM, .en = &HTML_FORM_AUTOCOMPLETE_ATTRIBUTE },
    { "rel", "rel", REFLECT_STRING },
    { "noValidate", "novalidate", REFLECT_BOOL },
};
/* `autocomplete` on `<input>`, `<select>` and `<textarea>` is autofill.c's. The one on `<form>` is an
   enumerated attribute, in R_FORM. */
static const ElReflect R_INPUT[] = {
    { "name", "name", REFLECT_STRING },
    { "type", "type", REFLECT_ENUM, .en = &HTML_INPUT_TYPE_ATTRIBUTE },
    { "defaultValue", "value", REFLECT_STRING }, { "placeholder", "placeholder", REFLECT_STRING },
    { "pattern", "pattern", REFLECT_STRING }, { "accept", "accept", REFLECT_STRING },
    { "min", "min", REFLECT_STRING },
    { "max", "max", REFLECT_STRING }, { "step", "step", REFLECT_STRING },
    { "formMethod", "formmethod", REFLECT_ENUM, .en = &HTML_FORM_FORMMETHOD_ATTRIBUTE },
    { "formEnctype", "formenctype", REFLECT_ENUM, .en = &HTML_FORM_FORMENCTYPE_ATTRIBUTE },
    { "formTarget", "formtarget", REFLECT_STRING },
    { "popoverTargetAction", "popovertargetaction", REFLECT_ENUM, .en = &POPOVER_TARGET_ACTION_ATTRIBUTE },
    { "src", "src", REFLECT_URL }, { "alt", "alt", REFLECT_STRING },
    { "disabled", "disabled", REFLECT_BOOL }, { "required", "required", REFLECT_BOOL },
    { "readOnly", "readonly", REFLECT_BOOL }, { "multiple", "multiple", REFLECT_BOOL },
    { "defaultChecked", "checked", REFLECT_BOOL }, { "formNoValidate", "formnovalidate", REFLECT_BOOL },
    { "dirName", "dirname", REFLECT_STRING }, { "maxLength", "maxlength", REFLECT_LONG_NON_NEGATIVE },
    { "minLength", "minlength", REFLECT_LONG_NON_NEGATIVE },
    { "size", "size", REFLECT_ULONG_POSITIVE, 20, true },
    /* §16.3.3's */
    { "align", "align", REFLECT_STRING }, { "useMap", "usemap", REFLECT_STRING },
};
static const ElReflect R_BUTTON[] = {
    /* `type` is html_form.c's. */
    { "name", "name", REFLECT_STRING },
    { "value", "value", REFLECT_STRING },
    { "formMethod", "formmethod", REFLECT_ENUM, .en = &HTML_FORM_FORMMETHOD_ATTRIBUTE },
    { "popoverTargetAction", "popovertargetaction", REFLECT_ENUM, .en = &POPOVER_TARGET_ACTION_ATTRIBUTE },
    { "disabled", "disabled", REFLECT_BOOL },
    { "formEnctype", "formenctype", REFLECT_ENUM, .en = &HTML_FORM_FORMENCTYPE_ATTRIBUTE },
    { "formTarget", "formtarget", REFLECT_STRING }, { "formNoValidate", "formnovalidate", REFLECT_BOOL },
};
static const ElReflect R_TEXTAREA[] = {
    { "name", "name", REFLECT_STRING }, { "placeholder", "placeholder", REFLECT_STRING },
    { "wrap", "wrap", REFLECT_STRING },
    { "disabled", "disabled", REFLECT_BOOL }, { "required", "required", REFLECT_BOOL },
    { "readOnly", "readonly", REFLECT_BOOL },
    { "dirName", "dirname", REFLECT_STRING }, { "maxLength", "maxlength", REFLECT_LONG_NON_NEGATIVE },
    { "minLength", "minlength", REFLECT_LONG_NON_NEGATIVE },
    { "cols", "cols", REFLECT_ULONG_POSITIVE_FALLBACK, 20, true },
    { "rows", "rows", REFLECT_ULONG_POSITIVE_FALLBACK, 2, true },
};
static const ElReflect R_SELECT[] = {
    { "name", "name", REFLECT_STRING }, { "size", "size", REFLECT_ULONG },
    { "disabled", "disabled", REFLECT_BOOL }, { "multiple", "multiple", REFLECT_BOOL },
    { "required", "required", REFLECT_BOOL },
};
/* `label` is html_option.c's. */
static const ElReflect R_OPTION[] = {
    { "disabled", "disabled", REFLECT_BOOL }, { "defaultSelected", "selected", REFLECT_BOOL },
};
static const ElReflect R_LABEL[]  = { { "htmlFor", "for", REFLECT_STRING } };
static const ElReflect R_META[]   = {
    { "name", "name", REFLECT_STRING }, { "content", "content", REFLECT_STRING },
    { "httpEquiv", "http-equiv", REFLECT_STRING }, { "media", "media", REFLECT_STRING },
    /* §16.3.3's */
    { "scheme", "scheme", REFLECT_STRING },
};
/* `href` is html_base_element.c's. */
static const ElReflect R_BASE[]   = { { "target", "target", REFLECT_STRING } };
static const ElReflect R_SOURCE[] = {
    { "src", "src", REFLECT_URL }, { "type", "type", REFLECT_STRING },
    { "srcset", "srcset", REFLECT_STRING }, { "sizes", "sizes", REFLECT_STRING },
    { "media", "media", REFLECT_STRING },
    { "width", "width", REFLECT_ULONG }, { "height", "height", REFLECT_ULONG },
};
static const ElReflect R_TRACK[]  = {
    { "src", "src", REFLECT_URL }, { "srclang", "srclang", REFLECT_STRING },
    { "label", "label", REFLECT_STRING },
    { "kind", "kind", REFLECT_ENUM, .en = &TRACK_KIND_ATTR },
    { "default", "default", REFLECT_BOOL },
};
/* `<audio>` and `<video>` share the rest through HTMLMediaElement (media_element.c). */
static const ElReflect R_VIDEO[]  = {
    { "poster", "poster", REFLECT_URL }, { "playsInline", "playsinline", REFLECT_BOOL },
    { "width", "width", REFLECT_ULONG }, { "height", "height", REFLECT_ULONG },
};
static const ElReflect R_OBJECT[] = {
    { "data", "data", REFLECT_URL }, { "type", "type", REFLECT_STRING },
    { "name", "name", REFLECT_STRING },
    { "width", "width", REFLECT_STRING }, { "height", "height", REFLECT_STRING },
    /* §16.3.3's */
    { "align", "align", REFLECT_STRING }, { "archive", "archive", REFLECT_STRING },
    { "code", "code", REFLECT_STRING }, { "declare", "declare", REFLECT_BOOL },
    { "hspace", "hspace", REFLECT_ULONG }, { "standby", "standby", REFLECT_STRING },
    { "vspace", "vspace", REFLECT_ULONG }, { "codeBase", "codebase", REFLECT_URL },
    { "codeType", "codetype", REFLECT_STRING }, { "useMap", "usemap", REFLECT_STRING },
    { "border", "border", REFLECT_STRING_NULL_EMPTY },
};
static const ElReflect R_EMBED[] = {
    { "src", "src", REFLECT_URL }, { "type", "type", REFLECT_STRING },
    { "width", "width", REFLECT_STRING }, { "height", "height", REFLECT_STRING },
    /* §16.3.3's */
    { "align", "align", REFLECT_STRING }, { "name", "name", REFLECT_STRING },
};
/* `disabled` is html_style_element.c's: it is the style sheet's flag and no content attribute. */
static const ElReflect R_STYLE[] = {
    { "media", "media", REFLECT_STRING },
    /* §16.3.3's */
    { "type", "type", REFLECT_STRING },
};
/* `htmlFor` is a token list here (html_element_install_protos), and a string on `<label>`. */
static const ElReflect R_OUTPUT[] = { { "name", "name", REFLECT_STRING } };
static const ElReflect R_FIELDSET[] = { { "name", "name", REFLECT_STRING }, { "disabled", "disabled", REFLECT_BOOL } };
static const ElReflect R_OPTGROUP[] = { { "label", "label", REFLECT_STRING }, { "disabled", "disabled", REFLECT_BOOL } };
static const ElReflect R_MAP[]    = { { "name", "name", REFLECT_STRING } };
static const ElReflect R_TIME[]   = { { "dateTime", "datetime", REFLECT_STRING } };
static const ElReflect R_QUOTE[]  = { { "cite", "cite", REFLECT_URL } };
static const ElReflect R_MOD[]    = { { "cite", "cite", REFLECT_URL }, { "dateTime", "datetime", REFLECT_STRING } };
/* `start` defaults to 1, as its IDL says, and `<li>`'s `value` to 0. */
static const ElReflect R_OL[]     = {
    { "type", "type", REFLECT_STRING }, { "reversed", "reversed", REFLECT_BOOL },
    { "start", "start", REFLECT_LONG, 1, true },
    { "compact", "compact", REFLECT_BOOL },
};
/* A signed `long`: `<li value="-3">` is -3. */
static const ElReflect R_LI[]     = {
    { "type", "type", REFLECT_STRING }, { "value", "value", REFLECT_LONG },
};
/* §16.3.3 "Other elements, attributes and APIs"'s one member. */
static const ElReflect R_PRE[]    = { { "width", "width", REFLECT_LONG } };
static const ElReflect R_TABLE[] = {
    { "summary", "summary", REFLECT_STRING },
    /* §16.3.3's */
    { "align", "align", REFLECT_STRING }, { "border", "border", REFLECT_STRING },
    { "frame", "frame", REFLECT_STRING }, { "rules", "rules", REFLECT_STRING },
    { "width", "width", REFLECT_STRING }, { "bgColor", "bgcolor", REFLECT_STRING_NULL_EMPTY },
    { "cellPadding", "cellpadding", REFLECT_STRING_NULL_EMPTY },
    { "cellSpacing", "cellspacing", REFLECT_STRING_NULL_EMPTY },
};
/* `rowspan` may be 0, and both default to 1 for a value that does not parse. */
static const ElReflect R_TD[]     = {
    { "headers", "headers", REFLECT_STRING }, { "abbr", "abbr", REFLECT_STRING },
    { "colSpan", "colspan", REFLECT_ULONG, 1, true, 1, 1000, true },
    { "rowSpan", "rowspan", REFLECT_ULONG, 1, true, 0, 65534, true },
    { "scope", "scope", REFLECT_ENUM, .en = &SCOPE_ATTR },
    /* §16.3.3's */
    { "align", "align", REFLECT_STRING }, { "axis", "axis", REFLECT_STRING },
    { "height", "height", REFLECT_STRING }, { "width", "width", REFLECT_STRING },
    { "ch", "char", REFLECT_STRING }, { "chOff", "charoff", REFLECT_STRING },
    { "noWrap", "nowrap", REFLECT_BOOL }, { "vAlign", "valign", REFLECT_STRING },
    { "bgColor", "bgcolor", REFLECT_STRING_NULL_EMPTY },
};
static const ElReflect R_TR[] = {
    /* §16.3.3's */
    { "align", "align", REFLECT_STRING }, { "ch", "char", REFLECT_STRING },
    { "chOff", "charoff", REFLECT_STRING }, { "vAlign", "valign", REFLECT_STRING },
    { "bgColor", "bgcolor", REFLECT_STRING_NULL_EMPTY },
};
static const ElReflect R_SECTION[] = {
    /* §16.3.3's */
    { "align", "align", REFLECT_STRING }, { "ch", "char", REFLECT_STRING },
    { "chOff", "charoff", REFLECT_STRING }, { "vAlign", "valign", REFLECT_STRING },
};
static const ElReflect R_COL[] = {
    { "span", "span", REFLECT_ULONG, 1, true, 1, 1000, true },
    /* §16.3.3's */
    { "align", "align", REFLECT_STRING }, { "ch", "char", REFLECT_STRING },
    { "chOff", "charoff", REFLECT_STRING }, { "vAlign", "valign", REFLECT_STRING },
    { "width", "width", REFLECT_STRING },
};
/* §4.12.5's defaults, with no range. */
static const ElReflect R_CANVAS[] = {
    { "width",  "width",  REFLECT_ULONG, 300, true },
    { "height", "height", REFLECT_ULONG, 150, true },
};
static const ElReflect R_DIALOG[] = { { "open", "open", REFLECT_BOOL } };
static const ElReflect R_DETAILS[]= { { "name", "name", REFLECT_STRING }, { "open", "open", REFLECT_BOOL } };
static const ElReflect R_SLOT[]   = { { "name", "name", REFLECT_STRING } };
/* §16.3.2 "Frames". */
static const ElReflect R_FRAMESET[] = {
    { "cols", "cols", REFLECT_STRING }, { "rows", "rows", REFLECT_STRING },
};
/* `shadowRootMode` and `shadowRootSlotAssignment` are declarative_shadow.c's. */
static const ElReflect R_TEMPLATE[] = {
    { "shadowRootDelegatesFocus", "shadowrootdelegatesfocus", REFLECT_BOOL },
    { "shadowRootClonable",       "shadowrootclonable",       REFLECT_BOOL },
    { "shadowRootSerializable",   "shadowrootserializable",   REFLECT_BOOL },
    { "shadowRootCustomElementRegistry", "shadowrootcustomelementregistry", REFLECT_STRING },
};
static const ElReflect R_DATA[]   = { { "value", "value", REFLECT_STRING } };
/* §16.3.3 "Other elements, attributes and APIs". None of these is limited to only known values. */
static const ElReflect R_DIV[]     = { { "align", "align", REFLECT_STRING } };
static const ElReflect R_P[]       = { { "align", "align", REFLECT_STRING } };
static const ElReflect R_H[]       = { { "align", "align", REFLECT_STRING } };
static const ElReflect R_LEGEND[]  = { { "align", "align", REFLECT_STRING } };
static const ElReflect R_CAPTION[] = { { "align", "align", REFLECT_STRING } };
static const ElReflect R_BR[]      = { { "clear", "clear", REFLECT_STRING } };
static const ElReflect R_HR[]      = {
    { "align", "align", REFLECT_STRING }, { "color", "color", REFLECT_STRING },
    { "size", "size", REFLECT_STRING },   { "width", "width", REFLECT_STRING },
    { "noShade", "noshade", REFLECT_BOOL },
};
static const ElReflect R_DL[]      = { { "compact", "compact", REFLECT_BOOL } };
static const ElReflect R_DIR[]     = { { "compact", "compact", REFLECT_BOOL } };
static const ElReflect R_MENU[]    = { { "compact", "compact", REFLECT_BOOL } };
static const ElReflect R_UL[]      = {
    { "compact", "compact", REFLECT_BOOL }, { "type", "type", REFLECT_STRING },
};
static const ElReflect R_BODY[]    = {
    { "text", "text", REFLECT_STRING_NULL_EMPTY }, { "link", "link", REFLECT_STRING_NULL_EMPTY },
    { "vLink", "vlink", REFLECT_STRING_NULL_EMPTY }, { "aLink", "alink", REFLECT_STRING_NULL_EMPTY },
    { "bgColor", "bgcolor", REFLECT_STRING_NULL_EMPTY }, { "background", "background", REFLECT_STRING },
};
static const ElReflect R_HTMLHTML[] = { { "version", "version", REFLECT_STRING } };
static const ElReflect R_FONT[]    = {
    { "color", "color", REFLECT_STRING_NULL_EMPTY }, { "face", "face", REFLECT_STRING },
    { "size", "size", REFLECT_STRING },
};
static const ElReflect R_FRAME[]   = {
    { "name", "name", REFLECT_STRING }, { "scrolling", "scrolling", REFLECT_STRING },
    { "src", "src", REFLECT_URL }, { "frameBorder", "frameborder", REFLECT_STRING },
    { "longDesc", "longdesc", REFLECT_URL }, { "noResize", "noresize", REFLECT_BOOL },
    { "marginHeight", "marginheight", REFLECT_STRING_NULL_EMPTY },
    { "marginWidth", "marginwidth", REFLECT_STRING_NULL_EMPTY },
};
static const ElReflect R_PARAM[]   = {
    { "name", "name", REFLECT_STRING }, { "value", "value", REFLECT_STRING },
    { "type", "type", REFLECT_STRING }, { "valueType", "valuetype", REFLECT_STRING },
};
/* `loop` is not here: HTML §16.3.1 "The marquee element" gives its getter and setter steps of their own. */
static const ElReflect R_MARQUEE[] = {
    { "behavior", "behavior", REFLECT_STRING }, { "bgColor", "bgcolor", REFLECT_STRING },
    { "direction", "direction", REFLECT_STRING }, { "height", "height", REFLECT_STRING },
    { "width", "width", REFLECT_STRING }, { "hspace", "hspace", REFLECT_ULONG },
    { "vspace", "vspace", REFLECT_ULONG }, { "trueSpeed", "truespeed", REFLECT_BOOL },
    { "scrollAmount", "scrollamount", REFLECT_ULONG, 6, true },
    { "scrollDelay", "scrolldelay", REFLECT_ULONG, 85, true },
};
/* `<meter>` and `<progress>` have no row: html_meter.c and html_progress.c compute their numbers. */

/* Touch Events Level 2, "Extensions to the GlobalEventHandlers mixin": these four must not exist where the user
   agent does not expose the legacy touch event APIs, which this one does not, since TouchEvent, Touch and
   TouchList are absent. engine/idlgen.mjs reads the declaration, and idl_members_excluded asserts it in each
   realm. Building Touch Events deletes it. */
static const char *const TOUCH_EXCLUDED[] = { "ontouchstart", "ontouchend", "ontouchmove", "ontouchcancel" };

#define RL(a) (a), (int)(sizeof(a) / sizeof((a)[0]))

/* The tables by interface. engine/elemgen.mjs checks that some element has each interface named here. */
static const struct { const char *iface; const ElReflect *refl; int nrefl; } IFACE_REFL[] = {
    { "HTMLAnchorElement",     RL(R_ANCHOR) },
    { "HTMLAreaElement",       RL(R_AREA) },
    { "HTMLLinkElement",       RL(R_LINK) },
    { "HTMLScriptElement",     RL(R_SCRIPT) },
    { "HTMLImageElement",      RL(R_IMG) },
    { "HTMLIFrameElement",     RL(R_IFRAME) },
    { "HTMLFormElement",       RL(R_FORM) },
    { "HTMLInputElement",      RL(R_INPUT) },
    { "HTMLButtonElement",     RL(R_BUTTON) },
    { "HTMLTextAreaElement",   RL(R_TEXTAREA) },
    { "HTMLSelectElement",     RL(R_SELECT) },
    { "HTMLOptionElement",     RL(R_OPTION) },
    { "HTMLOptGroupElement",   RL(R_OPTGROUP) },
    { "HTMLLabelElement",      RL(R_LABEL) },
    { "HTMLOutputElement",     RL(R_OUTPUT) },
    { "HTMLFieldSetElement",   RL(R_FIELDSET) },
    { "HTMLMetaElement",       RL(R_META) },
    { "HTMLBaseElement",       RL(R_BASE) },
    { "HTMLSourceElement",     RL(R_SOURCE) },
    { "HTMLTrackElement",      RL(R_TRACK) },
    { "HTMLVideoElement",      RL(R_VIDEO) },
    { "HTMLObjectElement",     RL(R_OBJECT) },
    { "HTMLEmbedElement",      RL(R_EMBED) },
    { "HTMLStyleElement",      RL(R_STYLE) },
    { "HTMLMapElement",        RL(R_MAP) },
    { "HTMLTimeElement",       RL(R_TIME) },
    { "HTMLDataElement",       RL(R_DATA) },
    { "HTMLQuoteElement",      RL(R_QUOTE) },
    { "HTMLModElement",        RL(R_MOD) },
    { "HTMLOListElement",      RL(R_OL) },
    { "HTMLLIElement",         RL(R_LI) },
    { "HTMLPreElement",        RL(R_PRE) },
    { "HTMLTableElement",      RL(R_TABLE) },
    { "HTMLTableCellElement",  RL(R_TD) },
    { "HTMLTableColElement",   RL(R_COL) },
    { "HTMLTableRowElement",   RL(R_TR) },
    { "HTMLTableSectionElement", RL(R_SECTION) },
    { "HTMLCanvasElement",     RL(R_CANVAS) },
    { "HTMLDialogElement",     RL(R_DIALOG) },
    { "HTMLDetailsElement",    RL(R_DETAILS) },
    { "HTMLSlotElement",       RL(R_SLOT) },
    { "HTMLTemplateElement",   RL(R_TEMPLATE) },
    { "HTMLFrameSetElement",   RL(R_FRAMESET) },
    /* §16.3.3's */
    { "HTMLDivElement",        RL(R_DIV) },
    { "HTMLParagraphElement",  RL(R_P) },
    { "HTMLHeadingElement",    RL(R_H) },
    { "HTMLLegendElement",     RL(R_LEGEND) },
    { "HTMLTableCaptionElement", RL(R_CAPTION) },
    { "HTMLBRElement",         RL(R_BR) },
    { "HTMLHRElement",         RL(R_HR) },
    { "HTMLDListElement",      RL(R_DL) },
    { "HTMLDirectoryElement",  RL(R_DIR) },
    { "HTMLMenuElement",       RL(R_MENU) },
    { "HTMLUListElement",      RL(R_UL) },
    { "HTMLBodyElement",       RL(R_BODY) },
    { "HTMLHtmlElement",       RL(R_HTMLHTML) },
    { "HTMLFontElement",       RL(R_FONT) },
    { "HTMLFrameElement",      RL(R_FRAME) },
    { "HTMLParamElement",      RL(R_PARAM) },
    { "HTMLMarqueeElement",    RL(R_MARQUEE) },
};
#define IFACE_REFL_N ((int)(sizeof(IFACE_REFL) / sizeof(IFACE_REFL[0])))

/* The element interfaces. `step` is the step of §3.2.2's algorithm that decided the row, and the rows are in
   the order of its steps. */
static const struct { const char *tag; const char *iface; int step; } HTML_IFACE[] = {
#define X(tag, iface, step) { tag, iface, step },
    HTML_ELEMENT_INTERFACES(X)
#undef X
};
#define HTML_IFACE_N ((int)(sizeof(HTML_IFACE) / sizeof(HTML_IFACE[0])))

/* One class per interface, shared by the rows that name it. A realm's prototype is in the class's slot. */
static JSClassID g_iface_class[HTML_IFACE_N];
/* Each row's reflections: the index of the first one declared, the table, and its length. */
static int g_iface_refl_base[HTML_IFACE_N];
static const ElReflect *g_iface_refl[HTML_IFACE_N];
static int g_iface_nrefl[HTML_IFACE_N];
static int g_html_refl_base;
static int g_mixin_refl_base;   /* R_HTML_OR_SVG_OR_MATHML's */

/* 1 for HTMLElement and 2 for HTMLUnknownElement, whose prototypes and interface objects are built by name; 0
   for the rest. */
static int iface_is_base(const char *iface)
{
    if (!strcmp(iface, "HTMLElement")) return 1;
    if (!strcmp(iface, "HTMLUnknownElement")) return 2;
    return 0;
}

/* The element interface for a name, as the realm's prototype object. Owned. See html_element.h. */
JSValue html_element_interface_proto(JSContext *ctx, const char *name, size_t n)
{
    int i;

    /* Steps 1 to 4 are the rows. */
    for (i = 0; i < HTML_IFACE_N; i++)
        if (strlen(HTML_IFACE[i].tag) == n && memcmp(HTML_IFACE[i].tag, name, n) == 0)
            return JS_GetClassProto(ctx, g_iface_class[i]);
    /* Step 5: no specification built here defines another interface for an HTML element. Step 6. */
    if (custom_elements_name_is_valid(name, n))
        return JS_GetClassProto(ctx, g_html_class);
    return JS_GetClassProto(ctx, g_unknown_class);   /* step 7 */
}

/* The interface of an HTML element, for node.c, which asks each namespace's own resolver.

   Named residual. Not covered: MathMLElement. An element in the MathML namespace gets Element. Next diff
   builds: core/mathml/mathml_element.c with a resolver for LXB_NS_MATH, as core/svg/svg_element.c has one for
   LXB_NS_SVG. Absence shows as: a ReferenceError for the global `MathMLElement`. */
static JSValue html_proto_for(JSContext *ctx, lxb_dom_element_t *el)
{
    size_t n = 0;
    const lxb_char_t *tag = lxb_dom_element_local_name(el, &n);

    DCHECK(lxb_dom_interface_node(el)->ns == LXB_NS_HTML,
           "the HTML element-interface resolver was asked about an element in another namespace — node.c keys "
           "the resolvers by namespace, so this one is registered for LXB_NS_HTML alone");
    DCHECK(tag != NULL && n != 0,
           "an HTML-namespace element carries no local name — DOM §1.4 Name validation's valid element "
           "local name is one or more code points, so an element with an empty one was built by something "
           "that is not the parser and not createElement");
    return html_element_interface_proto(ctx, (const char *)tag, n);
}

/* The prototype of an interface, by its name. Owned. */
static JSValue html_iface_proto(JSContext *ctx, const char *iface)
{
    int i;
    for (i = 0; i < HTML_IFACE_N; i++)
        if (strcmp(HTML_IFACE[i].iface, iface) == 0) return JS_GetClassProto(ctx, g_iface_class[i]);
    DFAIL("an interface prototype was asked for by a name the element-interface table does not list");
    return JS_UNDEFINED;
}

JSValue html_element_proto(JSContext *ctx)
{
    JSValue proto = JS_GetClassProto(ctx, g_html_class);
    DCHECK(!JS_IsNull(proto), "HTMLElement.prototype was asked for in a realm that never ran its install");
    return proto;
}

JSValue html_unknown_element_proto(JSContext *ctx)
{
    JSValue proto = JS_GetClassProto(ctx, g_unknown_class);
    DCHECK(!JS_IsNull(proto), "HTMLUnknownElement.prototype was asked for in a realm that never ran its install");
    return proto;
}

/* `dataset`. [SameObject], so the map is kept on the element's wrapper, which is per flow. */
static JSValue js_html_dataset(JSContext *ctx, JSValueConst this_val, int magic)
{
    lxb_dom_node_t *n = node_of(this_val);
    JSValue cached;

    (void)magic;
    if (!n || n->type != LXB_DOM_NODE_TYPE_ELEMENT) return JS_UNDEFINED;
    if (JS_GetOwnSlot(ctx, &cached, this_val, g_dataset_key) > 0 && JS_IsObject(cached))
        return cached;
    JS_FreeValue(ctx, cached);
    cached = dom_string_map_new(ctx, lxb_dom_interface_element(n));
    JS_DefinePropertyValue(ctx, (JSValue)this_val, g_dataset_key, JS_DupValue(ctx, cached), 0);
    return cached;
}

/* `content` on `<template>`. */
static JSValue js_template_content(JSContext *ctx, JSValueConst this_val, int magic)
{
    lxb_dom_node_t *n = node_of(this_val);
    lxb_html_template_element_t *t;

    (void)magic;
    /* The receiver is the page's, since an accessor can be called on anything. */
    if (!n || n->type != LXB_DOM_NODE_TYPE_ELEMENT || !lxb_html_tree_node_is(n, LXB_TAG_TEMPLATE))
        return JS_ThrowTypeError(ctx, "HTMLTemplateElement.content read on something that is not a <template> "
                                      "element");
    t = lxb_html_interface_template(n);
    DCHECK(t->content != NULL, "a <template> element has no content fragment — lexbor builds one in the "
                               "template interface's constructor, so an element without it was made some "
                               "other way");
    /* Step 1. */
    DCHECK(t->declarative_shadow == NULL, "a template whose template contents are a declarative shadow root was "
                                          "reached by script — HTML §13.2.6.4.4 never inserts that template");
    return node_wrap(ctx, &t->content->node);
}

/* §8.1.8.1 "Event handlers": what its algorithms in event_target.c ask of the tree. The first three are
   determine the target's, and the rest get the current value's.

   A body or a frameset element, by its type: one that is not connected or is not `document.body` counts too. */
static bool eh_is_body_or_frameset(JSContext *ctx, JSValueConst target)
{
    lxb_dom_node_t *n = node_of(target);

    (void)ctx;
    return n != NULL && n->type == LXB_DOM_NODE_TYPE_ELEMENT &&
           (lxb_html_tree_node_is(n, LXB_TAG_BODY) || lxb_html_tree_node_is(n, LXB_TAG_FRAMESET));
}

/* Whether the element's node document is an active document. One from createHTMLDocument() is not. */
static bool eh_node_document_is_active(JSContext *ctx, JSValueConst target)
{
    lxb_dom_node_t *n = node_of(target);

    (void)ctx;
    DCHECK(n != NULL && n->owner_document != NULL,
           "§8.1.8.1's determine the target of an event handler reached step 3 for a node with no node "
           "document — step 1 has already established that this is a body or frameset ELEMENT, and every "
           "element lexbor builds carries the document that created it");
    return document_active_realm_of(lxb_dom_interface_node(n->owner_document)) != NULL;
}

/* The node document's Window, which need not be the running realm's. Borrowed. */
static JSValueConst eh_node_document_global(JSContext *ctx, JSValueConst target)
{
    lxb_dom_node_t *n = node_of(target);

    (void)ctx;
    return document_window_of(n);
}

/* Whether the target is an element. A Document is neither that nor a Window. */
static bool eh_is_element(JSContext *ctx, JSValueConst target)
{
    lxb_dom_node_t *n = node_of(target);

    (void)ctx;
    return n != NULL && n->type == LXB_DOM_NODE_TYPE_ELEMENT;
}

/* The element's node document, which need not be the running realm's. Owned. */
static JSValue eh_node_document(JSContext *ctx, JSValueConst target)
{
    lxb_dom_node_t *n = node_of(target);

    (void)ctx;
    DCHECK(n != NULL && n->owner_document != NULL,
           "§8.1.8.1 step 3.1's `document` was asked of a node with no node document — the caller has already "
           "established this is an ELEMENT, and every element lexbor builds carries the document that "
           "created it");
    return node_wrap(ctx, lxb_dom_interface_node(n->owner_document));
}

/* The element's form owner, or JS_NULL. Only a form-associated element has one. */
static JSValue eh_form_owner(JSContext *ctx, JSValueConst target)
{
    lxb_dom_node_t *n = node_of(target);

    if (n == NULL || !html_form_maybe_associated(n))
        return JS_NULL;
    return html_form_owner_of(ctx, target);
}

/* Whether scripting is disabled for the document that step 3.1 takes from the target: the element's node
   document, or the Window's Document. */
static bool eh_scripts_refused(JSContext *ctx, JSValueConst target)
{
    lxb_dom_node_t *n = node_of(target);

    if (n == NULL && window_proxy_is(target)) {
        DCHECK(!window_proxy_is_remote(target),
               "§8.1.8.1 step 3.1 was asked of a WindowProxy whose active Window a peer instance holds — a raw "
               "uncompiled handler is set by a content attribute in this agent's tree");
        n = node_of(document_object(window_proxy_realm(ctx, target)));
    } else if (n == NULL) {
        DCHECK(window_is(target), "§8.1.8.1 step 3.1 was asked of a target that is neither an element nor a Window");
        n = node_of(document_object(realm_of_global(ctx, target)));
    } else {
        DCHECK(n->type == LXB_DOM_NODE_TYPE_ELEMENT,
               "§8.1.8.1 step 3.1 was asked of a node that is no element — a raw uncompiled handler is set by "
               "an element's content attribute, on that element or on its Window");
    }
    return scripting_disabled_for_node(n);
}

static const lxb_dom_element_t *eh_element_of(JSContext *ctx, JSValueConst target)
{
    return eh_is_element(ctx, target) ? lxb_dom_interface_element(node_of(target)) : NULL;
}

static const EventHandlerTerms EH_TERMS = {
    eh_is_body_or_frameset, eh_node_document_is_active, eh_node_document_global,
    eh_is_element, eh_node_document, eh_form_owner, eh_scripts_refused, eh_element_of,
};

/* §6.5 "Activation behavior of elements", click() step 1: a form control that is disabled. Both are asked,
   since a `<div>` in a disabled `<fieldset>` counts as disabled and is no form control. */
static bool html_element_is_disabled_form_control(JSContext *ctx, JSValueConst el)
{
    return html_form_is_submittable(ctx, el) && html_form_control_is_disabled(ctx, el);
}

void html_element_init(JSContext *ctx)
{
    JSClassDef hd = { "HTMLElement" }, ud = { "HTMLUnknownElement" };
    int i, j;

    DCHECK(!g_html_ready, "html_element_init ran twice — the interfaces are declared once per AGENT");
    JS_NewClassID(JS_GetRuntime(ctx), &g_html_class);
    JS_NewClass(JS_GetRuntime(ctx), g_html_class, &hd);
    JS_NewClassID(JS_GetRuntime(ctx), &g_unknown_class);
    JS_NewClass(JS_GetRuntime(ctx), g_unknown_class, &ud);
    /* Under `element`, whose release calls html_element_free. */
    agent_state_class("element", &g_html_class, "HTML §3.2.2's HTMLElement class");
    agent_state_class("element", &g_unknown_class, "HTML §3.2.2's HTMLUnknownElement class");
    /* A name in two rows would never reach the second. */
    for (i = 0; i < HTML_IFACE_N; i++)
        for (j = 0; j < i; j++)
            DCHECK(strcmp(HTML_IFACE[j].tag, HTML_IFACE[i].tag) != 0,
                   "one local name has two rows in the element-interface table, so §3.2.2's ordered steps 1-4 "
                   "collapse to whichever row comes first and the other is unreachable");
    /* The rows that name one interface share its class, or `instanceof` would be false for all but one of them. */
    for (i = 0; i < HTML_IFACE_N; i++) {
        int base = iface_is_base(HTML_IFACE[i].iface);
        if (base) { g_iface_class[i] = base == 1 ? g_html_class : g_unknown_class; continue; }
        for (j = 0; j < i; j++)
            if (strcmp(HTML_IFACE[j].iface, HTML_IFACE[i].iface) == 0) break;
        if (j < i) { g_iface_class[i] = g_iface_class[j]; continue; }
        {
            JSClassDef d = { HTML_IFACE[i].iface };
            JS_NewClassID(JS_GetRuntime(ctx), &g_iface_class[i]);
            JS_NewClass(JS_GetRuntime(ctx), g_iface_class[i], &d);
            /* Only a class minted here is declared. The arms above copy one that already is. */
            agent_state_class("element", &g_iface_class[i], HTML_IFACE[i].iface);
        }
    }
    /* Every table must be for an interface that some element has. */
    for (i = 0; i < IFACE_REFL_N; i++) {
        for (j = 0; j < HTML_IFACE_N; j++)
            if (strcmp(HTML_IFACE[j].iface, IFACE_REFL[i].iface) == 0) break;
        DCHECK(j < HTML_IFACE_N,
               "a reflection set is declared for an interface no element-interface row wears, so its members "
               "would be installed on a prototype no element can ever have");
        DCHECK(!iface_is_base(IFACE_REFL[i].iface),
               "a reflection set is declared for HTMLElement or HTMLUnknownElement under the per-interface "
               "join — HTMLElement's own reflections are R_HTML, declared once below, and HTMLUnknownElement "
               "adds none");
    }
    /* html_form.c's control rows pair an interface with the one tag its brand check asks for, so each must be
       that interface's only tag. */
    for (i = 0; i < FC_COUNT; i++) {
        int hits = 0;

        for (j = 0; j < HTML_IFACE_N; j++)
            if (strcmp(HTML_IFACE[j].iface, HTML_FORM_CONTROL_IFACES[i].iface) == 0) {
                hits++;
                DCHECKF(strcmp(HTML_IFACE[j].tag, HTML_FORM_CONTROL_IFACES[i].tag) == 0,
                        "§4.10.2's control row for %s names tag <%s>, and HTML §3.2.2's generated table "
                        "gives that interface to <%s> — the brand check would refuse the very element whose "
                        "prototype carries the member",
                        HTML_FORM_CONTROL_IFACES[i].iface, HTML_FORM_CONTROL_IFACES[i].tag,
                        HTML_IFACE[j].tag);
            }
        DCHECKF(hits == 1,
                "HTML §3.2.2's generated table gives %s to %d tag(s) and §4.10.2's control row names one, "
                "so an element carrying that member on its own prototype would not pass its brand check",
                HTML_FORM_CONTROL_IFACES[i].iface, hits);
    }
    for (i = 0; i < HTML_IFACE_N; i++) {
        g_iface_refl[i] = NULL;
        g_iface_nrefl[i] = 0;
        for (j = 0; j < IFACE_REFL_N; j++)
            if (strcmp(IFACE_REFL[j].iface, HTML_IFACE[i].iface) == 0) {
                g_iface_refl[i] = IFACE_REFL[j].refl;
                g_iface_nrefl[i] = IFACE_REFL[j].nrefl;
                break;
            }
    }
    nonce_attribute_init(ctx);
    form_submission_attributes_init(ctx);
    autofill_init(ctx);
    /* Each table is declared once per agent. The installs name its rows by the base index. */
    g_html_refl_base = element_declare_reflections(ctx, "HTMLElement", R_HTML,
                                                  (int)(sizeof(R_HTML) / sizeof(R_HTML[0])));
    g_mixin_refl_base = element_declare_reflections(
        ctx, "HTMLOrSVGOrMathMLElement", R_HTML_OR_SVG_OR_MATHML,
        (int)(sizeof(R_HTML_OR_SVG_OR_MATHML) / sizeof(R_HTML_OR_SVG_OR_MATHML[0])));
    for (i = 0; i < HTML_IFACE_N; i++) {
        for (j = 0; j < i; j++)
            if (g_iface_class[j] == g_iface_class[i]) break;
        g_iface_refl_base[i] = (j < i) ? g_iface_refl_base[j]
                             : (g_iface_nrefl[i]
                                    ? element_declare_reflections(ctx, HTML_IFACE[i].iface,
                                                                  g_iface_refl[i], g_iface_nrefl[i])
                                    : -1);
    }
    /* The components whose members go on these prototypes. Each owns its members' steps; the installs are per
       realm. */
    hyperlink_declare(ctx);
    activation_behavior_declare();
    iframe_declare(ctx);
    html_form_declare(ctx);
    html_dialog_declare(ctx);
    html_canvas_element_declare(ctx);
    toggle_event_task_declare(ctx);
    popover_declare(ctx);
    html_output_declare(ctx);
    media_element_declare(ctx);
    html_image_declare(ctx);
    image_input_declare(ctx);
    html_audio_declare(ctx);
    html_option_declare(ctx);
    html_link_declare(ctx);
    element_load_event_init(ctx);
    html_meter_declare(ctx);
    html_progress_declare(ctx);
    html_select_declare(ctx);
    html_table_declare(ctx);
    element_internals_declare(ctx);
    declarative_shadow_init(ctx);
    global_attributes_declare(ctx);
    dom_string_map_init(ctx);
    g_dataset_key = JS_NewPrivateAtom(ctx, "datasetSlot");
    CHECK(g_dataset_key != JS_ATOM_NULL, "the dataset slot key could not be interned");
    html_element_view_init(ctx);
    inner_text_declare(ctx);
    g_html_ready = 1;
    /* Both ask what only this file's table knows. html_element_free takes them back. */
    event_target_set_handler_terms(&EH_TERMS);
    event_target_set_click_terms(html_element_is_disabled_form_control);
    realm_declare_intrinsic(html_element_install_protos);
    node_set_element_resolver(LXB_NS_HTML, html_proto_for);
}

void html_or_svg_or_mathml_element_install(JSContext *ctx, JSValueConst proto)
{
    DCHECK(g_html_ready, "HTMLOrSVGOrMathMLElement's members were installed before their interfaces were declared");
    element_install_reflections(ctx, proto, g_mixin_refl_base,
                                (int)(sizeof(R_HTML_OR_SVG_OR_MATHML) / sizeof(R_HTML_OR_SVG_OR_MATHML[0])));
    idl_install_accessor(ctx, proto, "dataset", js_html_dataset, 0, -1);
    nonce_attribute_install(ctx, proto);
    focus_install_html_members(ctx, proto);
}

void html_element_install_protos(JSContext *ctx)
{
    JSValue html_p, unknown_p, base, prev;
    int i, j;

    DCHECK(g_html_ready, "a realm asked for HTMLElement.prototype before the interfaces were declared");
    prev = JS_GetClassProto(ctx, g_html_class);
    DCHECK(JS_IsNull(prev), "html_element_install_protos ran twice in one realm");
    JS_FreeValue(ctx, prev);

    base = element_proto(ctx);
    html_p = JS_NewObjectProto(ctx, base);
    JS_FreeValue(ctx, base);
    CHECK(!JS_IsException(html_p), "HTMLElement.prototype could not be allocated");
    idl_interface_tag(ctx, html_p, "HTMLElement");
    element_install_reflections(ctx, html_p, g_html_refl_base, (int)(sizeof(R_HTML) / sizeof(R_HTML[0])));
    event_target_install_handlers(ctx, html_p, EH_GLOBAL);
    idl_members_excluded(ctx, html_p, "HTMLElement", TOUCH_EXCLUDED,
                         (int)(sizeof(TOUCH_EXCLUDED) / sizeof(TOUCH_EXCLUDED[0])),
                         "Touch Events Level 2, `Extensions to the GlobalEventHandlers mixin`: \"For user "
                         "agents where expose legacy touch event APIs is false, this mixin must not be "
                         "implemented.\" This agent's `expose legacy touch event APIs` is false — TouchEvent, "
                         "Touch and TouchList are absent, so a touch handler would have nothing to be handed");
    event_target_install_click(ctx, html_p);
    cssom_install_style_attribute(ctx, html_p);
    global_attributes_install(ctx, html_p);
    element_internals_install_html_members(ctx, html_p);
    html_or_svg_or_mathml_element_install(ctx, html_p);
    html_element_view_install(ctx, html_p);
    inner_text_install(ctx, html_p);
    popover_install(ctx, html_p);
    JS_SetClassProto(ctx, g_html_class, JS_DupValue(ctx, html_p));

    /* Before the loop, whose `<audio>` and `<video>` rows inherit from it. */
    media_element_install_proto(ctx, html_p);

    unknown_p = JS_NewObjectProto(ctx, html_p);
    CHECK(!JS_IsException(unknown_p), "HTMLUnknownElement.prototype could not be allocated");
    idl_interface_tag(ctx, unknown_p, "HTMLUnknownElement");
    JS_SetClassProto(ctx, g_unknown_class, unknown_p);

    for (i = 0; i < HTML_IFACE_N; i++) {
        JSValue p;
        /* Built above. */
        if (iface_is_base(HTML_IFACE[i].iface)) continue;
        /* Built by an earlier row of the same interface. */
        for (j = 0; j < i; j++)
            if (g_iface_class[j] == g_iface_class[i]) break;
        if (j < i) continue;
        {
            bool media = !strcmp(HTML_IFACE[i].iface, "HTMLAudioElement") ||
                         !strcmp(HTML_IFACE[i].iface, "HTMLVideoElement");
            JSValue parent = media ? media_element_proto(ctx) : JS_DupValue(ctx, html_p);

            p = JS_NewObjectProto(ctx, parent);
            JS_FreeValue(ctx, parent);
        }
        CHECK(!JS_IsException(p), "a per-tag interface prototype could not be allocated");
        idl_interface_tag(ctx, p, HTML_IFACE[i].iface);
        if (g_iface_nrefl[i])
            element_install_reflections(ctx, p, g_iface_refl_base[i], g_iface_nrefl[i]);
        /* The members with steps of their own, by the interface whose IDL declares them. */
        if (!strcmp(HTML_IFACE[i].iface, "HTMLAnchorElement") ||
            !strcmp(HTML_IFACE[i].iface, "HTMLAreaElement"))
            hyperlink_install(ctx, p);
        if (!strcmp(HTML_IFACE[i].iface, "HTMLAnchorElement")) hyperlink_install_text(ctx, p);
        if (!strcmp(HTML_IFACE[i].iface, "HTMLIFrameElement") || !strcmp(HTML_IFACE[i].iface, "HTMLFrameElement"))
            iframe_install(ctx, p);
        if (!strcmp(HTML_IFACE[i].iface, "HTMLStyleElement"))
            html_style_element_install(ctx, p);
        if (!strcmp(HTML_IFACE[i].iface, "HTMLScriptElement")) {
            html_script_install(ctx, p);
            inner_text_install_script(ctx, p);
        }
        if (!strcmp(HTML_IFACE[i].iface, "HTMLImageElement"))
            html_image_install(ctx, p);
        if (!strcmp(HTML_IFACE[i].iface, "HTMLBaseElement"))
            html_base_element_install(ctx, p);
        if (!strcmp(HTML_IFACE[i].iface, "HTMLFormElement"))
            form_submission_attributes_install(ctx, p, "action");
        if (!strcmp(HTML_IFACE[i].iface, "HTMLInputElement") ||
            !strcmp(HTML_IFACE[i].iface, "HTMLButtonElement"))
            form_submission_attributes_install(ctx, p, "formAction");
        if (!strcmp(HTML_IFACE[i].iface, "HTMLInputElement") ||
            !strcmp(HTML_IFACE[i].iface, "HTMLSelectElement") ||
            !strcmp(HTML_IFACE[i].iface, "HTMLTextAreaElement"))
            autofill_install(ctx, p);
        if (!strcmp(HTML_IFACE[i].iface, "HTMLSelectElement"))
            html_select_install(ctx, p);
        html_table_install(ctx, p, HTML_IFACE[i].iface);
        if (!strcmp(HTML_IFACE[i].iface, "HTMLMeterElement"))
            html_meter_install(ctx, p);
        if (!strcmp(HTML_IFACE[i].iface, "HTMLProgressElement"))
            html_progress_install(ctx, p);
        /* The DOMTokenList reflections. */
        if (!strcmp(HTML_IFACE[i].iface, "HTMLAnchorElement") ||
            !strcmp(HTML_IFACE[i].iface, "HTMLAreaElement") ||
            !strcmp(HTML_IFACE[i].iface, "HTMLLinkElement") ||
            !strcmp(HTML_IFACE[i].iface, "HTMLFormElement"))
            dom_token_list_install_reflection(ctx, p, "relList");
        if (!strcmp(HTML_IFACE[i].iface, "HTMLLinkElement")) {
            dom_token_list_install_reflection(ctx, p, "sizes");
            html_link_install(ctx, p);
        }
        if (!strcmp(HTML_IFACE[i].iface, "HTMLIFrameElement"))
            dom_token_list_install_reflection(ctx, p, "sandbox");
        if (!strcmp(HTML_IFACE[i].iface, "HTMLOutputElement"))
            dom_token_list_install_reflection(ctx, p, "htmlFor");
        if (!strcmp(HTML_IFACE[i].iface, "HTMLOutputElement")) html_output_install(ctx, p);
        constraint_validation_install(ctx, HTML_IFACE[i].iface, p);
        /* §8.1.8.2's Window event handlers. HTMLElement already has the others that a body acts on for its Window. */
        if (!strcmp(HTML_IFACE[i].iface, "HTMLBodyElement") ||
            !strcmp(HTML_IFACE[i].iface, "HTMLFrameSetElement"))
            event_target_install_handlers(ctx, p, EH_WINDOW);
        JS_SetClassProto(ctx, g_iface_class[i], p);
    }
    JS_FreeValue(ctx, html_p);

    /* `content`, on `<template>` alone. */
    {
        /* JS_DefinePropertyGetSet borrows the atom. */
        JSAtom a = JS_NewAtom(ctx, "content");
        JSValue tpl = html_iface_proto(ctx, "HTMLTemplateElement");
        char nb[IDL_ACCESSOR_NAME_MAX];
        CHECK(a != JS_ATOM_NULL, "the `content` attribute name could not be interned");
        /* The getter's own name is "get content" (Web IDL §3.7.6 "Attributes"). */
        JS_DefinePropertyGetSet(ctx, tpl, a,
                                JS_NewCFunctionMagic(ctx, (JSCFunctionMagic *)js_template_content,
                                                     idl_accessor_name(nb, sizeof nb, "content",
                                                                       IDL_ACCESSOR_GET), 0,
                                                     JS_CFUNC_getter_magic, 0),
                                JS_UNDEFINED, JS_PROP_CONFIGURABLE | JS_PROP_ENUMERABLE);
        JS_FreeAtom(ctx, a);
        declarative_shadow_install_template_members(ctx, tpl);
        JS_FreeValue(ctx, tpl);
    }

    {
        JSValue sp = html_iface_proto(ctx, "HTMLSlotElement");
        slot_install_slot_members(ctx, sp);
        JS_FreeValue(ctx, sp);
    }

    {
        JSValue f = html_iface_proto(ctx, "HTMLFormElement"), in = html_iface_proto(ctx, "HTMLInputElement");
        JSValue ta = html_iface_proto(ctx, "HTMLTextAreaElement"), op = html_iface_proto(ctx, "HTMLOptionElement");
        JSValue bt = html_iface_proto(ctx, "HTMLButtonElement");
        html_form_install(ctx, f, in, ta, op, bt);
        html_option_install_members(ctx, op);
        JS_FreeValue(ctx, f); JS_FreeValue(ctx, in); JS_FreeValue(ctx, ta); JS_FreeValue(ctx, op);
        JS_FreeValue(ctx, bt);
    }

    /* `form` and `labels`. Each prototype is named by a literal, since engine/idlgen.mjs reads which object a
       member lands on. */
    {
        JSValue bt2 = html_iface_proto(ctx, "HTMLButtonElement");
        JSValue fs2 = html_iface_proto(ctx, "HTMLFieldSetElement");
        JSValue in2 = html_iface_proto(ctx, "HTMLInputElement");
        JSValue ob2 = html_iface_proto(ctx, "HTMLObjectElement");
        JSValue ou2 = html_iface_proto(ctx, "HTMLOutputElement");
        JSValue se2 = html_iface_proto(ctx, "HTMLSelectElement");
        JSValue ta2 = html_iface_proto(ctx, "HTMLTextAreaElement");

        html_form_install_control_members(ctx, bt2, fs2, in2, ob2, ou2, se2, ta2);
        JS_FreeValue(ctx, bt2); JS_FreeValue(ctx, fs2); JS_FreeValue(ctx, in2); JS_FreeValue(ctx, ob2);
        JS_FreeValue(ctx, ou2); JS_FreeValue(ctx, se2); JS_FreeValue(ctx, ta2);
    }

    {
        JSValue lb2 = html_iface_proto(ctx, "HTMLLabelElement");
        html_form_install_label_members(ctx, lb2);
        JS_FreeValue(ctx, lb2);
    }

    {
        JSValue lg2 = html_iface_proto(ctx, "HTMLLegendElement");
        html_form_install_legend_members(ctx, lg2);
        JS_FreeValue(ctx, lg2);
    }

    {
        JSValue dp = html_iface_proto(ctx, "HTMLDialogElement");
        html_dialog_install(ctx, dp);
        JS_FreeValue(ctx, dp);
    }

    {
        JSValue cp = html_iface_proto(ctx, "HTMLCanvasElement");
        html_canvas_install(ctx, cp);
        JS_FreeValue(ctx, cp);
    }
}

/* The one element interface without [HTMLConstructor]: `new HTMLUnknownElement()` is a TypeError.
   engine/idlgen.mjs reads this list, since it cannot tell which rows the loop below skips. */
static const char *const HTML_IFACE_NO_CONSTRUCTOR[] = { "HTMLUnknownElement" };

void html_element_install(JSContext *ctx, JSValueConst global)
{
    int i, j;

    JSValue hp, up;

    DCHECK(g_html_ready, "the HTML interface objects were installed before their interfaces were declared");
    hp = JS_GetClassProto(ctx, g_html_class);
    up = JS_GetClassProto(ctx, g_unknown_class);
    DCHECK(!JS_IsNull(hp), "the HTML interface objects were installed in a realm with no HTMLElement.prototype");
    /* [HTMLConstructor] is custom_elements.c's. */
    node_install_interface_ctor(ctx, global, "HTMLElement", hp, custom_elements_html_constructor(ctx));
    dom_string_map_install(ctx, global);
    form_data_event_install(ctx, global);
    node_install_interface(ctx, global, "HTMLUnknownElement", up);
    media_element_install(ctx, global);
    JS_FreeValue(ctx, hp);
    JS_FreeValue(ctx, up);
    /* One interface object for each name. */
    for (i = 0; i < HTML_IFACE_N; i++) {
        JSValue p;
        /* Installed above. */
        if (iface_is_base(HTML_IFACE[i].iface)) continue;
        for (j = 0; j < i; j++)
            if (strcmp(HTML_IFACE[j].iface, HTML_IFACE[i].iface) == 0) break;
        DCHECK(j >= i || g_iface_class[j] == g_iface_class[i],
               "two rows of the element-interface table name one interface and were given different classes — "
               "`instanceof` would then answer false in every realm for one of the two tags, and this loop "
               "would install the interface object twice");
        if (j < i) continue;
        p = JS_GetClassProto(ctx, g_iface_class[i]);
        /* The same constructor for each. The implicit `super()` of a customized built-in element's class
           reaches it. */
        node_install_interface_ctor(ctx, global, HTML_IFACE[i].iface, p,
                                    custom_elements_element_constructor(ctx, HTML_IFACE[i].iface));
        /* The three legacy factory functions: `Image`, `Audio` and `Option`. Each has the interface's prototype
           object as its `prototype` and is not that object's `constructor`. */
        if (!strcmp(HTML_IFACE[i].iface, "HTMLImageElement"))
            html_image_install_global(ctx, global, p);
        if (!strcmp(HTML_IFACE[i].iface, "HTMLAudioElement"))
            html_audio_install_global(ctx, global, p);
        if (!strcmp(HTML_IFACE[i].iface, "HTMLOptionElement"))
            html_option_install_global(ctx, global, p);
        JS_FreeValue(ctx, p);
    }
    /* The loop skips rows and no name, which engine/idlgen.mjs cannot see in C. Asserted against the global in
       each realm. */
    idl_install_covers_column(ctx, global, IDL_NAME_COLUMN(HTML_IFACE, iface),
                              "the loop's two row filters remove ROWS and no NAME: the first is a "
                              "first-occurrence dedup on this same name column, and the second skips the rows "
                              "naming HTMLElement and HTMLUnknownElement, which this same function installs "
                              "above under those very names because one of them must carry §3.2.3's "
                              "[HTMLConstructor]");
    /* And every name but HTMLUnknownElement's can be constructed. */
    idl_install_constructs_column(ctx, global, IDL_NAME_COLUMN(HTML_IFACE, iface),
                                  HTML_IFACE_NO_CONSTRUCTOR,
                                  (int)(sizeof(HTML_IFACE_NO_CONSTRUCTOR) /
                                        sizeof(HTML_IFACE_NO_CONSTRUCTOR[0])),
                                  "the loop's two row filters move no name across §3.7.1's partition: the "
                                  "first is a first-occurrence dedup on this same name column, so an interface "
                                  "several tags share is minted by its first row, and the second skips the two "
                                  "rows naming the base interfaces — of which HTMLElement is minted with "
                                  "§3.2.3's [HTMLConstructor] by name above and HTMLUnknownElement is the one "
                                  "element interface the HTML Standard declares without it");
}

bool html_element_is(JSValueConst v)
{
    lxb_dom_node_t *n = node_of(v);

    return n != NULL && n->type == LXB_DOM_NODE_TYPE_ELEMENT && n->ns == LXB_NS_HTML;
}

bool html_or_svg_or_mathml_element_node_is(const lxb_dom_node_t *n)
{
    return n != NULL && n->type == LXB_DOM_NODE_TYPE_ELEMENT && (n->ns == LXB_NS_HTML || n->ns == LXB_NS_SVG);
}

bool html_or_svg_or_mathml_element_is(JSValueConst v)
{
    return html_or_svg_or_mathml_element_node_is(node_of(v));
}

void html_element_free(JSRuntime *rt)
{
    /* First what this file and hyperlink.c claimed in event_target.c and node.c, which assert at their own
       release that it is gone. */
    hyperlink_free();
    activation_behavior_free();
    node_set_element_resolver(LXB_NS_HTML, NULL);
    event_target_set_handler_terms(NULL);
    event_target_set_click_terms(NULL);
    dom_string_map_free(rt);
    nonce_attribute_free();
    form_submission_attributes_free();
    autofill_free();
    global_attributes_free();
    html_element_view_free();
    inner_text_free();
    declarative_shadow_free();
    html_form_free(rt);
    html_dialog_free(rt);
    html_canvas_element_free(rt);
    html_output_free();
    toggle_event_task_free();
    popover_free(rt);
    media_element_free(rt);
    image_input_free(rt);
    html_image_free(rt);
    html_audio_free(rt);
    html_option_free(rt);
    html_select_free();
    html_table_free();
    /* In the reverse of the order they were declared in. */
    html_progress_free();
    html_meter_free();
    html_link_free(rt);
    element_load_event_free();
    element_internals_free(rt);
    if (g_dataset_key != JS_ATOM_NULL) { JS_FreeAtomRT(rt, g_dataset_key); g_dataset_key = JS_ATOM_NULL; }
    /* The prototypes are the realms'. */
    g_html_ready = 0;
    /* The class ids are reset by element_free's last line, which asks that this was reached. */
    agent_state_reached("element");
}
