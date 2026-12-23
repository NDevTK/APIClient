/* HTML §7.2.2.1's stop() while a document is parsed, while a navigation is ongoing, and with
   nothing to stop, as Chrome 159.0.8154.112 performs it. */
#ifndef ENGINE_HOST_FIXTURE_STOPLOADING_H
#define ENGINE_HOST_FIXTURE_STOPLOADING_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_STOPLOADING[] =
    "<!doctype html><html><body>\n"
    "<iframe srcdoc=\"<script>var l=[document.readyState];document.onreadystatechange=function(){l.push('state '+document.readyState)};onload=function(){l.push('load')}</script>one<script>stop();l.push('stopped');setTimeout(function(){fetch('/api/stoploading/parse?v='+encodeURIComponent(l.join('~')))},30)</script><p>two<script>l.push('second')</script>\"></iframe>\n"
    "<iframe srcdoc=\"<script>var l=[document.readyState];document.onreadystatechange=function(){l.push('state '+document.readyState)};onload=function(){l.push('load')}</script><script>onload=function(){navigation.onnavigate=function(e){l.push('navigate');e.signal.onabort=function(){l.push('signal '+e.signal.reason.name)}};navigation.onnavigateerror=function(e){l.push('error '+e.error.name)};setTimeout(function(){location.href='/api/stoploading/other';l.push('asked');stop();l.push('stopped');setTimeout(function(){l.push(location.href);fetch('/api/stoploading/navigate?v='+encodeURIComponent(l.join('~')))},30)},0)}</script>\"></iframe>\n"
    "<iframe srcdoc=\"<script>var l=[document.readyState];document.onreadystatechange=function(){l.push('state '+document.readyState)};onload=function(){l.push('load')}</script><script>onload=function(){setTimeout(function(){l.push('call '+stop());fetch('/api/stoploading/idle?v='+encodeURIComponent(l.join('~')))},0)}</script>\"></iframe>\n"
    "<script>fetch('/api/stoploading/root')</script>\n"
    TF_CANVAS_INK
    "</body></html>";

#endif
