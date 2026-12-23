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
    "<!doctype html><html><body><style>select{font:15px Arial}</style><script>"
    "var box=document.createElement('div');box.style.cssText='position:absolute;left:0;top:0;width:600px;heig"
    "ht:300px';document.body.appendChild(box);function lb(h,look){box.innerHTML=h;if(look==2)return box.first"
    "Child.selectedIndex+'/'+box.firstChild.offsetHeight;var s=box.firstChild,r=s.getBoundingClientRect(),o=["
    "],a=[s].concat([].slice.call(s.querySelectorAll('*')));a.forEach(function(e){var q=e.getBoundingClientRe"
    "ct(),c=getComputedStyle(e);o.push(look?[c.color,c.backgroundColor,c.fontWeight,c.whiteSpace,c.overflowX,"
    "c.overflowY,c.borderTopLeftRadius,c.borderTopColor,c.opacity].join('_'):e.getClientRects().length?[q.x-r"
    ".x,q.y-r.y,q.width,q.height].join('_'):'none')});if(!look)o.push(s.clientHeight,s.scrollHeight);return o"
    ".join('|')}"
    "function ck(k,t){var b=[],i;for(i=0;i<t.length;i+=2)if(t[i]!==t[i+1])b.push(i/2+':'+t[i]+'=>'+t[i+1]);fe"
    "tch('/api/lb/'+k+'?v='+(b.length?'BAD:'+b.join(';'):'OK'+t.length/2))}"
    "ck('size',[lb('<select multiple><option>one<option>two two<option>three</select>'),'0_0_56.859375_78|1_1"
    "_54.859375_19|1_20_54.859375_19|1_39_54.859375_19|76|76',lb('<select multiple></select>'),'0_0_2_74|72|7"
    "2',lb('<select size=3><option>one<option>two two<option>three</select>'),'0_0_56.859375_59|1_1_54.859375"
    "_19|1_20_54.859375_19|1_39_54.859375_19|57|57',lb('<select multiple size=2><option>one<option>two two<op"
    "tion>three</select>'),'0_0_56.859375_40|1_1_54.859375_19|1_20_54.859375_19|1_39_54.859375_19|38|57',lb('"
    "<select size=0 multiple><option>one<option>two two<option>three</select>'),'0_0_56.859375_78|1_1_54.8593"
    "75_19|1_20_54.859375_19|1_39_54.859375_19|76|76']);"
    "ck('style',[lb('<select multiple style=\"width:100px;height:50px\"><option>one<option>two two<option>three"
    "</select>'),'0_0_100_50|1_1_98_19|1_20_98_19|1_39_98_19|48|57',lb('<select multiple style=\"padding:5px;b"
    "order:3px solid\"><option style=\"padding:4px\">one<option></select>'),'0_0_49.03125_120|8_8_33.03125_26|8_"
    "34_33.03125_19|114|114',lb('<select multiple style=\"font:20px Liberation Serif\"><option>one<option>two t"
    "wo<option>three</select>'),'0_0_71_102|1_1_69_25|1_26_69_25|1_51_69_25|100|100',lb('<select multiple sty"
    "le=\"appearance:none\"><option>one<option>two two<option>three</select>'),'0_0_56.859375_78|1_1_54.859375_"
    "19|1_20_54.859375_19|1_39_54.859375_19|76|76',lb('<select multiple style=\"contain:size\"><option>one<opti"
    "on>two two<option>three</select>'),'0_0_2_74|1_1_4_19|1_20_4_19|1_39_4_19|72|72',lb('<select multiple st"
    "yle=\"display:block;line-height:40px\"><option>one<option>two two<option>three</select>'),'0_0_56.859375_7"
    "8|1_1_54.859375_19|1_20_54.859375_19|1_39_54.859375_19|76|76']);"
    "ck('items',[lb('<select multiple size=2><option hidden>one<option>two</select>'),'0_0_29.34375_40|none|1"
    "_1_27.34375_19|38|38',lb('<select multiple><option label=\"lab el\">one<option label=\"\">two</select>'),'0_"
    "0_41.859375_78|1_1_39.859375_19|1_20_39.859375_19|76|76',lb('<select multiple><optgroup label=\"Group nam"
    "e\"><option>one<option>two</optgroup><hr><option>x</select>'),'0_0_94.359375_78|1_1_92.359375_57|1_20_92."
    "359375_19|1_39_92.359375_19|1_65.5_92.359375_0|1_65.5_92.359375_19|76|84',lb('<select multiple><optgroup"
    "><option>one</select>'),'0_0_49.03125_78|1_1_47.03125_38|1_20_47.03125_19|76|76']);"
    "ck('drop',[lb('<select><option>one<option>two</select>'),'0_0_48_21|none|none|19|19',lb('<select multipl"
    "e size=1><option>one<option>two</select>'),'0_0_91_21|none|none|19|19']);"
    "ck('look',[lb('<select multiple><option selected>one<option>two</select>',1),'rgb(0, 0, 0)_rgb(255, 255,"
    " 255)_400_nowrap_hidden_scroll_2px_rgb(118, 118, 118)_1|rgb(16, 16, 16)_rgb(206, 206, 206)_400_nowrap_vi"
    "sible_visible_0px_rgb(16, 16, 16)_1|rgb(0, 0, 0)_rgba(0, 0, 0, 0)_400_nowrap_visible_visible_0px_rgb(0, "
    "0, 0)_1',lb('<select multiple disabled><option selected>one<option>two</select>',1),'rgb(128, 128, 128)_"
    "rgb(255, 255, 255)_400_nowrap_hidden_scroll_2px_rgba(118, 118, 118, 0.3)_0.7|rgb(128, 128, 128)_rgb(206,"
    " 206, 206)_400_nowrap_visible_visible_0px_rgb(128, 128, 128)_1|rgb(128, 128, 128)_rgba(0, 0, 0, 0)_400_n"
    "owrap_visible_visible_0px_rgb(128, 128, 128)_1',lb('<select multiple><option selected disabled>one<optio"
    "n disabled>two</select>',1),'rgb(0, 0, 0)_rgb(255, 255, 255)_400_nowrap_hidden_scroll_2px_rgb(118, 118, "
    "118)_1|rgb(128, 128, 128)_rgb(206, 206, 206)_400_nowrap_visible_visible_0px_rgb(128, 128, 128)_1|rgb(128"
    ", 128, 128)_rgba(0, 0, 0, 0)_400_nowrap_visible_visible_0px_rgb(128, 128, 128)_1',lb('<select multiple><"
    "optgroup label=g disabled><option selected>one<option>two</select>',1),'rgb(0, 0, 0)_rgb(255, 255, 255)_"
    "400_nowrap_hidden_scroll_2px_rgb(118, 118, 118)_1|rgb(128, 128, 128)_rgba(0, 0, 0, 0)_700_nowrap_visible"
    "_visible_0px_rgb(128, 128, 128)_1|rgb(128, 128, 128)_rgb(206, 206, 206)_400_nowrap_visible_visible_0px_r"
    "gb(128, 128, 128)_1|rgb(128, 128, 128)_rgba(0, 0, 0, 0)_400_nowrap_visible_visible_0px_rgb(128, 128, 128"
    ")_1',lb('<select disabled><option>one</select>',1),'rgb(128, 128, 128)_rgb(239, 239, 239)_400_pre_clip_c"
    "lip_0px_rgba(118, 118, 118, 0.3)_0.7|rgb(128, 128, 128)_rgba(0, 0, 0, 0)_400_nowrap_visible_visible_0px_"
    "rgb(128, 128, 128)_1']);"
    "ck('parse',[lb('<select size=\"0\" ><option>one<option>two two<option>three</select>',2),'0/21',lb('<selec"
    "t size=\"0\" multiple><option>one<option>two two<option>three</select>',2),'-1/78',lb('<select size=\"\" ><o"
    "ption>one<option>two two<option>three</select>',2),'0/21',lb('<select size=\"\" multiple><option>one<optio"
    "n>two two<option>three</select>',2),'-1/78',lb('<select size=\"3px\" ><option>one<option>two two<option>th"
    "ree</select>',2),'-1/59',lb('<select size=\"3px\" multiple><option>one<option>two two<option>three</select"
    ">',2),'-1/59',lb('<select size=\"+2\" ><option>one<option>two two<option>three</select>',2),'-1/40',lb('<s"
    "elect size=\"+2\" multiple><option>one<option>two two<option>three</select>',2),'-1/40',lb('<select size=\""
    " 2\" ><option>one<option>two two<option>three</select>',2),'-1/40',lb('<select size=\" 2\" multiple><option"
    ">one<option>two two<option>three</select>',2),'-1/40',lb('<select size=\"-1\" ><option>one<option>two two<"
    "option>three</select>',2),'0/21',lb('<select size=\"-1\" multiple><option>one<option>two two<option>three<"
    "/select>',2),'-1/78',lb('<select size=\"x\" ><option>one<option>two two<option>three</select>',2),'0/21',l"
    "b('<select size=\"x\" multiple><option>one<option>two two<option>three</select>',2),'-1/78',lb('<select si"
    "ze=\"1\" ><option>one<option>two two<option>three</select>',2),'0/21',lb('<select size=\"1\" multiple><optio"
    "n>one<option>two two<option>three</select>',2),'-1/21',lb('<select size=\"99999999999\" ><option>one<optio"
    "n>two two<option>three</select>',2),'0/21',lb('<select size=\"99999999999\" multiple><option>one<option>tw"
    "o two<option>three</select>',2),'-1/78']);"
    "box.innerHTML='<select multiple><option>one<option>two</select>';var s=box.firstChild;if(location.hash.l"
    "ength>4)s.size=2;else s.options[0].style.height='30px';fetch('/api/lbFork/'+(s.size?'size':'item')+'?v='"
    "+s.offsetHeight);"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
