/* The list box document: HTML §15.5.16 "The select element"'s list box as Chrome for Testing 159.0.8154.112 lays it out
   and styles it (core/layout/list_box.h). Each group compares the select's rectangle and its items', or their computed
   colors, with Chrome's; a drop-down box's options have no box. The last group is the display size of a `size` that is
   0 or no number. The document states the selects' font, because the user agent's own is a setting the page does not
   know and each comparison with a length from it would fork. Then a fork on the fragment sizes the box by its `size`
   or by a taller option.
   One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which
   test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_LISTBOX_H
#define ENGINE_HOST_FIXTURE_LISTBOX_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_LISTBOX[] =
    "<!doctype html><html><body><style>select{font:15px Arial}</style><script>var box=document.createElement('div');b"
    "ox.style.cssText='position:absolute;left:0;top:0;width:600px;height:300px';document.body.appendChild(box);functi"
    "on lb(h,look){box.innerHTML=h;if(look==2)return box.firstChild.selectedIndex+'/'+box.firstChild.offsetHeight;var"
    " s=box.firstChild,r=s.getBoundingClientRect(),o=[],a=[s].concat([].slice.call(s.querySelectorAll('*')));a.forEac"
    "h(function(e){var q=e.getBoundingClientRect(),c=getComputedStyle(e);o.push(look?[c.color,c.backgroundColor,c.fon"
    "tWeight,c.whiteSpace,c.overflowX,c.overflowY,c.borderTopLeftRadius,c.borderTopColor,c.opacity].join('_'):e.getCl"
    "ientRects().length?[q.x-r.x,q.y-r.y,q.width,q.height].join('_'):'none')});if(!look)o.push(s.clientHeight,s.scrol"
    "lHeight);return o.join('|')}function ck(k,t){var b=[],i;for(i=0;i<t.length;i+=2)if(t[i]!==t[i+1])b.push(i/2+':'+"
    "t[i]+'=>'+t[i+1]);fetch('/api/lb/'+k+'?v='+(b.length?'BAD:'+b.join(';'):'OK'+t.length/2))}ck('size',[lb('<select"
    " multiple><option>one<option>two two<option>three</select>'),'0_0_71.859375_78|1_1_54.859375_19|1_20_54.859375_1"
    "9|1_39_54.859375_19|76|76',lb('<select multiple></select>'),'0_0_17_74|72|72',lb('<select size=3><option>one<opt"
    "ion>two two<option>three</select>'),'0_0_71.859375_59|1_1_54.859375_19|1_20_54.859375_19|1_39_54.859375_19|57|57"
    "',lb('<select multiple size=2><option>one<option>two two<option>three</select>'),'0_0_71.859375_40|1_1_54.859375"
    "_19|1_20_54.859375_19|1_39_54.859375_19|38|57',lb('<select size=0 multiple><option>one<option>two two<option>thr"
    "ee</select>'),'0_0_71.859375_78|1_1_54.859375_19|1_20_54.859375_19|1_39_54.859375_19|76|76']);ck('style',[lb('<s"
    "elect multiple style=\"width:100px;height:50px\"><option>one<option>two two<option>three</select>'),'0_0_100_50|"
    "1_1_83_19|1_20_83_19|1_39_83_19|48|57',lb('<select multiple style=\"padding:5px;border:3px solid\"><option style"
    "=\"padding:4px\">one<option></select>'),'0_0_64.03125_120|8_8_33.03125_26|8_34_33.03125_19|114|114',lb('<select "
    "multiple style=\"font:20px Liberation Serif\"><option>one<option>two two<option>three</select>'),'0_0_86_102|1_1"
    "_69_25|1_26_69_25|1_51_69_25|100|100',lb('<select multiple style=\"appearance:none\"><option>one<option>two two<"
    "option>three</select>'),'0_0_71.859375_78|1_1_54.859375_19|1_20_54.859375_19|1_39_54.859375_19|76|76',lb('<selec"
    "t multiple style=\"contain:size\"><option>one<option>two two<option>three</select>'),'0_0_17_74|1_1_4_19|1_20_4_"
    "19|1_39_4_19|72|72',lb('<select multiple style=\"display:block;line-height:40px\"><option>one<option>two two<opt"
    "ion>three</select>'),'0_0_71.859375_78|1_1_54.859375_19|1_20_54.859375_19|1_39_54.859375_19|76|76']);ck('items',"
    "[lb('<select multiple size=2><option hidden>one<option>two</select>'),'0_0_44.34375_40|none|1_1_27.34375_19|38|3"
    "8',lb('<select multiple><option label=\"lab el\">one<option label=\"\">two</select>'),'0_0_56.859375_78|1_1_39.8"
    "59375_19|1_20_39.859375_19|76|76',lb('<select multiple><optgroup label=\"Group name\"><option>one<option>two</op"
    "tgroup><hr><option>x</select>'),'0_0_109.359375_78|1_1_92.359375_57|1_20_92.359375_19|1_39_92.359375_19|1_65.5_9"
    "2.359375_0|1_65.5_92.359375_19|76|84',lb('<select multiple><optgroup><option>one</select>'),'0_0_64.03125_78|1_1"
    "_47.03125_38|1_20_47.03125_19|76|76']);ck('drop',[lb('<select><option>one<option>two</select>'),'0_0_48_21|none|"
    "none|19|19',lb('<select multiple size=1><option>one<option>two</select>'),'0_0_91_21|none|none|19|19']);ck('look"
    "',[lb('<select multiple><option selected>one<option>two</select>',1),'rgb(0, 0, 0)_rgb(255, 255, 255)_400_nowrap"
    "_hidden_scroll_2px_rgb(118, 118, 118)_1|rgb(16, 16, 16)_rgb(206, 206, 206)_400_nowrap_visible_visible_0px_rgb(16"
    ", 16, 16)_1|rgb(0, 0, 0)_rgba(0, 0, 0, 0)_400_nowrap_visible_visible_0px_rgb(0, 0, 0)_1',lb('<select multiple di"
    "sabled><option selected>one<option>two</select>',1),'rgb(128, 128, 128)_rgb(255, 255, 255)_400_nowrap_hidden_scr"
    "oll_2px_rgba(118, 118, 118, 0.3)_0.7|rgb(128, 128, 128)_rgb(206, 206, 206)_400_nowrap_visible_visible_0px_rgb(12"
    "8, 128, 128)_1|rgb(128, 128, 128)_rgba(0, 0, 0, 0)_400_nowrap_visible_visible_0px_rgb(128, 128, 128)_1',lb('<sel"
    "ect multiple><option selected disabled>one<option disabled>two</select>',1),'rgb(0, 0, 0)_rgb(255, 255, 255)_400"
    "_nowrap_hidden_scroll_2px_rgb(118, 118, 118)_1|rgb(128, 128, 128)_rgb(206, 206, 206)_400_nowrap_visible_visible_"
    "0px_rgb(128, 128, 128)_1|rgb(128, 128, 128)_rgba(0, 0, 0, 0)_400_nowrap_visible_visible_0px_rgb(128, 128, 128)_1"
    "',lb('<select multiple><optgroup label=g disabled><option selected>one<option>two</select>',1),'rgb(0, 0, 0)_rgb"
    "(255, 255, 255)_400_nowrap_hidden_scroll_2px_rgb(118, 118, 118)_1|rgb(128, 128, 128)_rgba(0, 0, 0, 0)_700_nowrap"
    "_visible_visible_0px_rgb(128, 128, 128)_1|rgb(128, 128, 128)_rgb(206, 206, 206)_400_nowrap_visible_visible_0px_r"
    "gb(128, 128, 128)_1|rgb(128, 128, 128)_rgba(0, 0, 0, 0)_400_nowrap_visible_visible_0px_rgb(128, 128, 128)_1',lb("
    "'<select disabled><option>one</select>',1),'rgb(128, 128, 128)_rgb(239, 239, 239)_400_pre_clip_clip_0px_rgba(118"
    ", 118, 118, 0.3)_0.7|rgb(128, 128, 128)_rgba(0, 0, 0, 0)_400_nowrap_visible_visible_0px_rgb(128, 128, 128)_1']);"
    "ck('parse',[lb('<select size=\"0\" ><option>one<option>two two<option>three</select>',2),'0/21',lb('<select size"
    "=\"0\" multiple><option>one<option>two two<option>three</select>',2),'-1/78',lb('<select size=\"\" ><option>one<"
    "option>two two<option>three</select>',2),'0/21',lb('<select size=\"\" multiple><option>one<option>two two<option"
    ">three</select>',2),'-1/78',lb('<select size=\"3px\" ><option>one<option>two two<option>three</select>',2),'-1/5"
    "9',lb('<select size=\"3px\" multiple><option>one<option>two two<option>three</select>',2),'-1/59',lb('<select si"
    "ze=\"+2\" ><option>one<option>two two<option>three</select>',2),'-1/40',lb('<select size=\"+2\" multiple><option"
    ">one<option>two two<option>three</select>',2),'-1/40',lb('<select size=\" 2\" ><option>one<option>two two<option"
    ">three</select>',2),'-1/40',lb('<select size=\" 2\" multiple><option>one<option>two two<option>three</select>',2"
    "),'-1/40',lb('<select size=\"-1\" ><option>one<option>two two<option>three</select>',2),'0/21',lb('<select size="
    "\"-1\" multiple><option>one<option>two two<option>three</select>',2),'-1/78',lb('<select size=\"x\" ><option>one"
    "<option>two two<option>three</select>',2),'0/21',lb('<select size=\"x\" multiple><option>one<option>two two<opti"
    "on>three</select>',2),'-1/78',lb('<select size=\"1\" ><option>one<option>two two<option>three</select>',2),'0/21"
    "',lb('<select size=\"1\" multiple><option>one<option>two two<option>three</select>',2),'-1/21',lb('<select size="
    "\"99999999999\" ><option>one<option>two two<option>three</select>',2),'0/21',lb('<select size=\"99999999999\" mu"
    "ltiple><option>one<option>two two<option>three</select>',2),'-1/78']);box.innerHTML='<select multiple><option>on"
    "e<option>two</select>';var s=box.firstChild;if(location.hash.length>4)s.size=2;else s.options[0].style.height='3"
    "0px';fetch('/api/lbFork/'+(s.size?'size':'item')+'?v='+s.offsetHeight);</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
