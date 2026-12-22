/* The validity document: HTML §4.10.21.3 "The constraint validation API" as Chrome for Testing 159.0.8154.112 answers it.
   Each group compares its controls' ValidityState, validationMessage, willValidate and checkValidity() with Chrome's;
   then a form's checkValidity() and reportValidity() with the events they fire and the control the report focuses, a
   report whose event is canceled, and a required control whose unknown value forks over whether it is missing.
   One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which
   test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_VALIDITY_H
#define ENGINE_HOST_FIXTURE_VALIDITY_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_VALIDITY[] =
    "<!doctype html><html><body><script>"
    "function vm(h,c){var d=document.createElement('div'),e,v,k,f=[];d.innerHTML=h;box.appendChild(d);e=d.fir"
    "stChild;if(c)e.setCustomValidity(c);v=e.validity;for(k in v)if(v[k]===true)f.push(k);k=f.join()+'|'+e.va"
    "lidationMessage+'|'+e.willValidate+'|'+e.checkValidity();d.remove();return k}var box=document.body.appen"
    "dChild(document.createElement('div'));box.hidden=true;"
    "function ck(k,t){var b=[],i;for(i=0;i<t.length;i+=2)if(t[i]!==t[i+1])b.push(i/2+':'+t[i]+'=>'+t[i+1]);fe"
    "tch('/api/vm/'+k+'?v='+(b.length?'BAD:'+b.join(';'):'OK'+t.length/2))}"
    "ck('states',[vm('<input required>'),'valueMissing|Please fill out this field.|true|false',vm('<input typ"
    "e=url value=a>'),'typeMismatch|Please enter a URL.|true|false',vm('<input pattern=\"b\" value=a>'),'patter"
    "nMismatch|Please match the requested format.|true|false',vm('<input pattern=\"b\" title=\"tt\" value=a>'),'p"
    "atternMismatch|Please match the requested format.|true|false',vm('<input type=number min=3 value=1>'),'r"
    "angeUnderflow|Value must be greater than or equal to 3.|true|false',vm('<input type=number max=3 value=5"
    ">'),'rangeOverflow|Value must be less than or equal to 3.|true|false',vm('<input type=number step=2 valu"
    "e=5>'),'valid||true|true',vm('<input type=number step=2 min=1 max=4 value=2>'),'stepMismatch|Please ente"
    "r a valid value. The two nearest valid values are 1 and 3.|true|false',vm('<input type=number min=5 max="
    "3 value=4>'),'rangeUnderflow,rangeOverflow|Minimum value (5) must be less than the maximum value (3).|tr"
    "ue|false',vm('<input type=checkbox required>'),'valueMissing|Please check this box if you want to procee"
    "d.|true|false',vm('<input type=radio required name=q>'),'valueMissing|Please select one of these options"
    ".|true|false',vm('<input type=file required>'),'valueMissing|Please select a file.|true|false',vm('<sele"
    "ct required></select>'),'valueMissing|Please select an item in the list.|true|false',vm('<select require"
    "d><option value=\"\">x</select>'),'valueMissing|Please select an item in the list.|true|false',vm('<select"
    " required multiple><option>x</select>'),'valueMissing|Please select an item in the list.|true|false',vm("
    "'<textarea required></textarea>'),'valueMissing|Please fill out this field.|true|false',vm('<input requi"
    "red disabled>'),'valid||false|true',vm('<input type=color required>'),'valid||true|true',vm('<input type"
    "=range min=1 max=3 value=9>'),'valid||true|true',vm('<input type=number required value=abc>'),'valueMiss"
    "ing|Please fill out this field.|true|false',vm('<input readonly required>'),'valid||false|true',vm('<inp"
    "ut maxlength=1 value=abc>'),'valid||true|true',vm('<input type=number step=0.3 value=1>'),'valid||true|t"
    "rue',vm('<input type=number min=1.5 value=1>'),'rangeUnderflow,stepMismatch|Value must be greater than o"
    "r equal to 1.5.|true|false',vm('<input type=number min=1 max=1 value=2>'),'rangeOverflow|Value must be 1"
    ".|true|false']);"
    "ck('email',[vm('<input type=email value=a>'),'typeMismatch|Please include an \\'@\\' in the email address."
    " \\'a\\' is missing an \\'@\\'.|true|false',vm('<input type=email value=\"a@\">'),'typeMismatch|Please enter a"
    " part following \\'@\\'. \\'a@\\' is incomplete.|true|false',vm('<input type=email value=\"@b\">'),'typeMismat"
    "ch|Please enter a part followed by \\'@\\'. \\'@b\\' is incomplete.|true|false',vm('<input type=email value="
    "\"a b@c\">'),'typeMismatch|A part followed by \\'@\\' should not contain the symbol \\' \\'.|true|false',vm('<"
    "input type=email multiple value=\"a,b@c\">'),'typeMismatch|Please include an \\'@\\' in the email address. "
    "\\'a\\' is missing an \\'@\\'.|true|false',vm('<input type=email required value=\"\">'),'valueMissing|Please f"
    "ill out this field.|true|false',vm('<input type=email value=\"a@b..c\">'),'typeMismatch|\\'.\\' is used at a"
    " wrong position in \\'b..c\\'.|true|false',vm('<input type=email value=\"a@.c\">'),'typeMismatch|\\'.\\' is us"
    "ed at a wrong position in \\'.c\\'.|true|false',vm('<input type=email value=\"a@b@c\">'),'typeMismatch|A par"
    "t following \\'@\\' should not contain the symbol \\'@\\'.|true|false',vm('<input type=email value=\"a@-b\">')"
    ",'typeMismatch|Please enter an email address.|true|false',vm('<input type=email value=\"\\u00e9@b\">'),'typ"
    "eMismatch|A part followed by \\'@\\' should not contain the symbol \\'\\u00e9\\'.|true|false']);"
    "ck('dates',[vm('<input type=date min=2020-01-02 value=2019-01-01>'),'rangeUnderflow|Value must be 01/02/"
    "2020 or later.|true|false',vm('<input type=date max=2020-01-02 value=2021-01-01>'),'rangeOverflow|Value "
    "must be 01/02/2020 or earlier.|true|false',vm('<input type=time min=21:00 max=06:00 value=12:00>'),'rang"
    "eUnderflow,rangeOverflow|Value must be between 9:00\\u202fPM and 6:00\\u202fAM.|true|false',vm('<input typ"
    "e=date step=2 value=1970-01-02>'),'valid||true|true',vm('<input type=week required>'),'valueMissing|Plea"
    "se fill out this field.|true|false',vm('<input type=time max=06:00 value=12:00>'),'rangeOverflow|Value m"
    "ust be 6:00\\u202fAM or earlier.|true|false',vm('<input type=time step=7 value=12:00>'),'valid||true|true"
    "',vm('<input type=month max=2020-01 value=2021-01>'),'rangeOverflow|Value must be January 2020 or earlie"
    "r.|true|false',vm('<input type=week max=2020-W01 value=2021-W01>'),'rangeOverflow|Value must be Week 01,"
    " 2020 or earlier.|true|false',vm('<input type=datetime-local max=2020-01-01T00:00 value=2021-01-01T00:00"
    ">'),'rangeOverflow|Value must be 01/01/2020, 12:00\\u202fAM or earlier.|true|false']);"
    "ck('custom',[vm('<button>x</button>','hey'),'customError|hey|true|false',vm('<button type=button>x</butt"
    "on>','hey'),'customError||false|true',vm('<input required>','a\\r\\nb'),'valueMissing,customError|a\\nb|tru"
    "e|false',vm('<fieldset></fieldset>','zz'),'customError||false|true',vm('<output></output>','zz'),'custom"
    "Error||false|true',vm('<object></object>','zz'),'customError||false|true']);"
    "var f=document.createElement('form'),ev=[];f.innerHTML='<input name=a required><input name=b><select required></select>';"
    "document.body.appendChild(f);f.addEventListener('invalid',function(e){ev.push(e.target.localName+e.cancelable+e.bubbles)},true);"
    "var c=[f.checkValidity(),document.activeElement.localName,f.reportValidity(),document.activeElement.name,ev.length,ev[1]];"
    "fetch('/api/vm/form?v='+c.join('_')+'_'+(f[0].validity===f[0].validity)+f[1].checkValidity());"
    "f[0].addEventListener('invalid',function(e){e.preventDefault()});f[1].focus();f[0].reportValidity();"
    "fetch('/api/vm/canceled?v='+document.activeElement.name);"
    "f[1].required=true;f[1].value=location.hash;"
    "if(f[1].validity.valid)fetch('/api/vmFork/valid?v='+f[1].checkValidity());else fetch('/api/vmFork/missing?v='+f[1].validationMessage.length+f[1].checkValidity());"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
