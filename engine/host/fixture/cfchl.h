/* The Cloudflare challenge document: a page that rewrites its own address to the challenge's query and keeps
   the attacker's fragment after it, as a challenge page writes `/?__cf_chl_rt_tk=…` + location.hash through
   HTML §7.2.5 The History interface's replaceState. The fragment component is either empty or begins with
   "#", so the query the URL parser builds ends where the fragment begins and is the page's own `?tk=1` in
   every world. Chrome for Testing 155.0.8059.84, headless: at https://x.test/p s=%3Ftk%3D1, p=%2Fcf, h=empty;
   at https://x.test/p#ab the same s and p with h=set.
   One of test_forced.c's exploring documents (its TF_DOCS table); it ends with TF_CANVAS_INK, which
   test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_CFCHL_H
#define ENGINE_HOST_FIXTURE_CFCHL_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_CFCHL[] =
    "<!doctype html><html><body>"
    "<script>"
    "history.replaceState(null, '', '/cf?tk=1' + location.hash);"
    "fetch('/api/cfchl?s=' + encodeURIComponent(location.search) + '&p=' + encodeURIComponent(location.pathname) +"
    "      '&h=' + (location.hash === '' ? 'empty' : 'set'));"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
