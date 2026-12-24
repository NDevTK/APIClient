// Writes chrome/rules.txt: what Chrome says of the text of each rule of the sheets below, one behind `= ` and a line for each of its
// rules, as JSON.
//
//   node renderer/css/tests/rules.mjs <chrome>
import { execFileSync } from "node:child_process";
import { writeFileSync } from "node:fs";
import { ask } from "../../idl/ask.mjs";

const SHEETS = String.raw`
.a{color:red}
.a , .b>c{}
.a{color:red;margin:1px 2px;color:blue!important;--x: 1 ;foo:bar}
.a{color:red; & .b{top:1px} left:2px; .c &{right:1px}}
.a{.b{}}
.a{@media (min-width:1px){color:red; .b{top:0}}}
.a{.b{.c{.d{top:1px} top:2px}}}
@media screen and (min-width: 100px),PRINT{.a{color:red}.b{}}
@media{}
@media print{}
@media (width>=100px) and (not (color)){a{}}
@media not all{a{}}
@media only screen and (max-width:10PX){a{}}
@media (foo){a{}}
@media foo(bar),print{a{}}
@media print{@media screen{a{top:0}}}
@supports (display:grid) and (not (foo:bar)){a{top:0}}
@supports not (  display : grid  ){}
@layer a.b , c;
@layer a.b{a{top:0}}
@layer{a{}}
@import url(x.css);
@import 'x.css' layer screen;
@import 'x.css' layer(a.b) supports(display:grid) screen,print;
@import url( 'x.css' ) supports( (top:0) ) ;
@namespace svg url(http://x/);
@namespace 'http://y/';
@keyframes x{from{top:0}50%,60%{top:1px!important;left:2px}to{top:2px}}
@keyframes y{12.5%{top:0}33.333333%{}}
@-webkit-keyframes 'none'{0%{}}
@keyframes "a b"{}
@scope (.a) to (.b){:scope{top:0} color:red; img{left:0}}
@scope{a{}}
@starting-style{a{top:0}}
@container foo{a{}}
@container (min-width: 100px){a{top:0}}
@page{margin:1cm}
@page :first{margin:1cm}
@position-try --p{top:1px;left:anchor(right)}
@property --x{syntax:'<length>';inherits:true;initial-value:1px}
@font-face{}
@view-transition{navigation:auto;types:a b}
a::before{content:'\201C'}
a:hover:not(.b,.c):nth-child(2n+1){top:0}
a{background:url(x.png) no-repeat,red;font:12px/1 a,b}
a{color:var(--x,red);width:calc(1px + 2%);transform:translate( 1px )}
a{all:unset}
a{margin:var(--m)}
a{color:red} b{top:1px
a{.b{top:1px;.c{left:2px
@layer a
.\31 a, #\#, [x="a\"b"]{top:0}
`.trim().split("\n");

const chrome = process.argv[2];
const found = await ask(chrome, `
  return ${JSON.stringify(SHEETS)}.map(text => {
    const style = document.createElement("style");
    style.textContent = text;
    document.head.append(style);
    return [...style.sheet.cssRules].map(rule => JSON.stringify(rule.cssText));
  });`);
const version = execFileSync(chrome, ["--version"], { encoding: "utf8" }).trim();
const cases = SHEETS.map((sheet, i) => `= ${sheet}\n${found[i].map(line => line + "\n").join("")}`);
writeFileSync(new URL("chrome/rules.txt", import.meta.url), `# ${version}\n${cases.join("")}`);
console.log(`${SHEETS.length} sheets`);
