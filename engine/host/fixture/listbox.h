/* The list box document: HTML §15.5.16 "The select element"'s list box as Chrome for Testing 159.0.8154.112 lays it out
   and styles it (core/layout/list_box.h). Each group compares the select's rectangle and its items', or their computed
   colors, with Chrome's; a drop-down box's options have no box. Then a fork on the fragment sizes the box by its
   `size` or by a taller option.
   One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which
   test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_LISTBOX_H
#define ENGINE_HOST_FIXTURE_LISTBOX_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_LISTBOX[] =
    "<!doctype html><html><body><script>"
    "var box=document.createElement('div');box.style.cssText='position:absolute;left:0;top:0;width:600px;heig"
    "ht:300px';document.body.appendChild(box);function lb(h,look){box.innerHTML=h;var s=box.firstChild,r=s.ge"
    "tBoundingClientRect(),o=[],a=[s].concat([].slice.call(s.querySelectorAll('*')));a.forEach(function(e){va"
    "r q=e.getBoundingClientRect(),c=getComputedStyle(e);o.push(look?[c.color,c.backgroundColor,c.fontWeight,"
    "c.whiteSpace,c.overflowX,c.overflowY,c.borderTopLeftRadius,c.borderTopColor,c.opacity].join('_'):e.getCl"
    "ientRects().length?[q.x-r.x,q.y-r.y,q.width,q.height].join('_'):'none')});if(!look)o.push(s.clientHeight"
    ",s.scrollHeight);return o.join('|')}"
    "function ck(k,t){var b=[],i;for(i=0;i<t.length;i+=2)if(t[i]!==t[i+1])b.push(i/2+':'+t[i]+'=>'+t[i+1]);fe"
    "tch('/api/lb/'+k+'?v='+(b.length?'BAD:'+b.join(';'):'OK'+t.length/2))}"
    "ck('size',[lb('<select multiple><option>one<option>two two<option>three</select>'),'0_0_51.1875_70|1_1_4"
    "9.1875_17|1_18_49.1875_17|1_35_49.1875_17|68|68',lb('<select multiple></select>'),'0_0_2_66|64|64',lb('<"
    "select size=3><option>one<option>two two<option>three</select>'),'0_0_51.1875_53|1_1_49.1875_17|1_18_49."
    "1875_17|1_35_49.1875_17|51|51',lb('<select multiple size=2><option>one<option>two two<option>three</sele"
    "ct>'),'0_0_51.1875_36|1_1_49.1875_17|1_18_49.1875_17|1_35_49.1875_17|34|51',lb('<select size=0 multiple>"
    "<option>one<option>two two<option>three</select>'),'0_0_51.1875_70|1_1_49.1875_17|1_18_49.1875_17|1_35_4"
    "9.1875_17|68|68']);"
    "ck('style',[lb('<select multiple style=\"width:100px;height:50px\"><option>one<option>two two<option>three"
    "</select>'),'0_0_100_50|1_1_98_17|1_18_98_17|1_35_98_17|48|51',lb('<select multiple style=\"padding:5px;b"
    "order:3px solid\"><option style=\"padding:4px\">one<option></select>'),'0_0_46.25_112|8_8_30.25_24|8_32_30."
    "25_17|106|106',lb('<select multiple style=\"font:20px Liberation Serif\"><option>one<option>two two<option"
    ">three</select>'),'0_0_71_102|1_1_69_25|1_26_69_25|1_51_69_25|100|100',lb('<select multiple style=\"appea"
    "rance:none\"><option>one<option>two two<option>three</select>'),'0_0_51.1875_70|1_1_49.1875_17|1_18_49.18"
    "75_17|1_35_49.1875_17|68|68',lb('<select multiple style=\"contain:size\"><option>one<option>two two<option"
    ">three</select>'),'0_0_2_66|1_1_4_17|1_18_4_17|1_35_4_17|64|64',lb('<select multiple style=\"display:bloc"
    "k;line-height:40px\"><option>one<option>two two<option>three</select>'),'0_0_51.1875_70|1_1_49.1875_17|1_"
    "18_49.1875_17|1_35_49.1875_17|68|68']);"
    "ck('items',[lb('<select multiple size=2><option hidden>one<option>two</select>'),'0_0_26.75_36|none|1_1_"
    "24.75_17|34|34',lb('<select multiple><option label=\"lab el\">one<option label=\"\">two</select>'),'0_0_37.8"
    "75_70|1_1_35.875_17|1_18_35.875_17|68|68',lb('<select multiple><optgroup label=\"Group name\"><option>one<"
    "option>two</optgroup><hr><option>x</select>'),'0_0_84.5_70|1_1_82.5_51|1_18_82.5_17|1_35_82.5_17|1_58.65"
    "625_82.5_0|1_58.65625_82.5_17|68|75',lb('<select multiple><optgroup><option>one</select>'),'0_0_46.25_70"
    "|1_1_44.25_34|1_18_44.25_17|68|68']);"
    "ck('drop',[lb('<select><option>one<option>two</select>'),'0_0_45_19|none|none|17|17',lb('<select multipl"
    "e size=1><option>one<option>two</select>'),'0_0_83_19|none|none|17|17']);"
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
    "box.innerHTML='<select multiple><option>one<option>two</select>';var s=box.firstChild;if(location.hash.l"
    "ength>4)s.size=2;else s.options[0].style.height='30px';fetch('/api/lbFork/'+(s.size?'size':'item')+'?v='"
    "+s.offsetHeight);"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
