/* The control state document (core/html/control_pseudo_class.h): HTML §4.16.3 "Pseudo-classes" over the state of a form
   control, an editable element and a media element. Each value is Chrome 159.0.8154.112's for this page's own bytes.
   - `controls`: which pseudo-classes each control matches, one hexadecimal number of bits a control.
   - `edits`: the `z-index` that rules by such states give, after each write of the state.
   - `known`: which pseudo-class names are valid.
   One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which
   test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_CONTROLSTATE_H
#define ENGINE_HOST_FIXTURE_CONTROLSTATE_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_CONTROLSTATE[] =
    "<!doctype html><html><head><style>input:invalid,.x{z-index:1}input:valid{z-index:2}input:placeholder-shown{z-index:3}"
    "input:out-of-range{z-index:4}input:disabled:invalid{z-index:5}input:read-only{z-index:6}form:invalid{z-index:7}"
    "form:valid{z-index:8}</style></head><body><form id=f><input><input required><input required value=a><input type=hidden required>"
    "<input type=email value=a><input type=email value=a@b><input type=url value=a><input type=number min=2 max=4 value=5>"
    "<input type=number min=2 max=4 value=3><input type=number min=2 max=4><input type=number value=3><input type=number step=2 value=3>"
    "<input type=range><input type=range min=2 max=1><input placeholder=a><input placeholder=''><input placeholder=a value=b>"
    "<input type=checkbox placeholder=a required><input type=checkbox checked><input type=radio name=r required>"
    "<input type=radio name=r checked><input readonly required><input disabled required><textarea required></textarea>"
    "<textarea placeholder=a></textarea><textarea readonly>a</textarea><select required><option value=''>a</select>"
    "<select><option>a<option selected>b</select><select multiple required></select><button type=button></button><button></button>"
    "<input type=submit><input type=file required><input type=color><input type=date value=2020-01-01 min=2021-01-01>"
    "<fieldset><input required></fieldset><fieldset><input></fieldset><fieldset disabled><input required></fieldset><output></output>"
    "<object></object></form><form><input value=a></form><form></form><form><button disabled></button><input type=image></form>"
    "<div contenteditable><b></b><input readonly></div><progress></progress><video></video><video muted></video><audio></audio>"
    "<form id=g><input id=i placeholder=p></form><script>"
    "var P='valid invalid in-range out-of-range default placeholder-shown read-write read-only required optional user-valid user-invalid "
    "enabled disabled checked indeterminate paused playing muted seeking'.split(' '),t=[],D=document;"
    "D.querySelectorAll('form,form *,div,div *,progress,video,audio').forEach(function(e){var n=0;P.forEach(function(p,k){"
    "if(e.matches(':'+p))n+=Math.pow(2,k)});t.push(n.toString(16))});fetch('/api/ctlst/controls?v='+t.join('.'));"
    "var i=D.getElementById('i'),g=D.getElementById('g');t=[];function Z(e){return getComputedStyle(e).zIndex}function A(){t.push(Z(i)+"
    "'_'+Z(g))}A();[function(){i.value='x'},function(){i.value=''},function(){i.required=true},function(){i.value='y'},function(){"
    "i.setCustomValidity('no')},function(){i.setCustomValidity('')},function(){i.type='email'},function(){i.value='a@b'},function(){"
    "i.type='number'},function(){i.max=3;i.value=9},function(){i.value=2},function(){i.disabled=true},function(){i.value=9},function(){"
    "i.disabled=false},function(){i.readOnly=true},function(){i.readOnly=false},function(){i.remove()},function(){g.append(i)},"
    "function(){i.max=10},function(){g.reset()}].forEach(function(f){f();A()});fetch('/api/ctlst/edits?v='+t.join('.'));"
    "fetch('/api/ctlst/known?v='+(':target :target-within :valid :invalid :user-valid :user-invalid :in-range :out-of-range :default "
    ":fullscreen :-webkit-full-screen :autofill :-webkit-autofill :-webkit-any-link :local-link :current :past :future :playing :paused "
    ":muted :seeking :stalled :buffering :volume-locked :picture-in-picture :has-slotted :active-view-transition :closed :blank :warning "
    ":-moz-focusring :-webkit-drag :-webkit-full-page-media :window-inactive :horizontal :vertical :start :end :increment :decrement "
    ":single-button :double-button :no-button :corner-present :xr-overlay :target-current :target-before :target-after :nope "
    ":lexbor-contains(a) :-webkit-autofill:hover').split(' ').map(function(s){try{D.querySelector(s);return 1}catch(y){return 0}})"
    ".join(''));</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
