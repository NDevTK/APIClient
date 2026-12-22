/* What a click on a link does besides loading a page: HTML §4.6.7's hyperlink auditing, §4.6.6's download, and a
   followed href computed from unknown input, whose component setters keep what it was computed from (§4.6.3). The
   values are what Chrome 159.0.8154.112 gives for the same page.
   Two of test_forced.c's exploring documents (its TF_DOCS table). Each ends with TF_CANVAS_INK, which test_forced.c
   defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_LINKFOLLOW_H
#define ENGINE_HOST_FIXTURE_LINKFOLLOW_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

/* The pings and the download are recorded, the canceled download is not, and the document stays. */
static const char HTML_LINKFOLLOW[] =
    "<!doctype html><html><body>"
    "<a id='lfPing' href='#lf' ping='/api/lf/ping1 http://y.test/api/lf/ping2 ftp://x.test/lf'>a</a>"
    "<a id='lfDown' href='/api/lf/file' download='a.txt'>b</a>"
    "<a id='lfStop' href='/api/lf/stopped' download>c</a>"
    "<script>"
    "var lfLog = [], lfKey = location.hash;"
    "navigation.addEventListener('navigate', function (e) {"
    "  lfLog.push(e.sourceElement.id + '_' + e.downloadRequest + '_' + e.navigationType + '_' + e.hashChange);"
    "  if (e.sourceElement.id === 'lfStop') e.preventDefault();"
    "});"
    "['lfPing', 'lfDown', 'lfStop'].forEach(function (i) { document.getElementById(i).click(); });"
    "fetch('/api/lf/log?l=' + lfLog.join('.') + '&h=' + location.hash.slice(1) + '&p=' + lfDown.ping.length);"
    /* One world's link has another fragment, and each world's click moves that world's own address. */
    "lfPing.ping = ''; if (lfKey.length > 3) lfPing.hash = 'other';"
    "setTimeout(function () {"
    "  lfPing.click(); fetch('/api/lf/world?h=' + lfPing.hash.slice(1) + '_' + location.hash.slice(1));"
    "}, 0);"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

/* A link whose href holds the page's hash is followed to the address the run's example makes, and a component setter
   on it leaves the parts the page wrote known and the hash's part unknown. */
static const char HTML_LINKUNK[] =
    "<!doctype html><html><body><iframe name='luF'></iframe>"
    "<script>"
    "var luHash = location.hash.slice(1);"
    "var luSet = document.createElement('a'); luSet.href = '/api/lu/set?q=' + luHash; luSet.hash = 'z';"
    "fetch('/api/lu/parts?p=' + luSet.pathname + '&h=' + luSet.hash.slice(1) + '&s=' + luSet.search.slice(3));"
    "if (luHash.length > 2) luSet.hash = 'w';"
    "fetch('/api/lu/world?h=' + luSet.hash.slice(1) + '&s=' + luSet.search.slice(3));"
    "var luAny = document.createElement('a'); luAny.href = luHash; luAny.click(); fetch('/api/lu/any?r=ran');"
    /* In a frame, since a navigation of this document would cancel the `javascript:` one of the link before, and from
       another source, since a candidate ends at its search's second write (solver/solve.c's candidate_measured). */
    "var luGo = document.createElement('a'); luGo.href = '/api/lu/page?q=' + location.search.slice(1);"
    "luGo.target = 'luF'; luGo.click();"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
