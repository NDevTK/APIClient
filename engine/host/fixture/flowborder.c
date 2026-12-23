#include "test_forced_rows.h"

/* The rows of the `flowborder` document (fixture/flowborder.h), one a statement of the page's. */
static void probes_flowborder(const char *js, Probe *tab, int *n) {
    static const char *const R[][2] = {
        { "s0", "border-inline%3A%201px%20solid%20red%3B%7C1px%20solid%20red%7C0px%20none%20rgb(0%2C%200%2C%200)%"
          "7C1px%20solid%20rgb(255%2C%200%2C%200)%7C0px%20none%20rgb(0%2C%200%2C%200)%7C1px%20solid%20rgb(2"
          "55%2C%200%2C%200)%7C1px%20solid%20rgb(255%2C%200%2C%200)" },
        { "s1", "border-inline%3A%20solid%3B%7Csolid%7C0px%20none%20rgb(0%2C%200%2C%200)%7C3px%20solid%20rgb(0%2C"
          "%200%2C%200)%7C0px%20none%20rgb(0%2C%200%2C%200)%7C3px%20solid%20rgb(0%2C%200%2C%200)%7C3px%20so"
          "lid%20rgb(0%2C%200%2C%200)" },
        { "s2", "border-inline%3A%202px%3B%7C2px%7C0px%20none%20rgb(0%2C%200%2C%200)%7C0px%20none%20rgb(0%2C%200%"
          "2C%200)%7C0px%20none%20rgb(0%2C%200%2C%200)%7C0px%20none%20rgb(0%2C%200%2C%200)%7C0px%20none%20r"
          "gb(0%2C%200%2C%200)" },
        { "s3", "border-inline%3A%20thick%20red%3B%7Cthick%20red%7C0px%20none%20rgb(0%2C%200%2C%200)%7C0px%20none"
          "%20rgb(255%2C%200%2C%200)%7C0px%20none%20rgb(0%2C%200%2C%200)%7C0px%20none%20rgb(255%2C%200%2C%2"
          "00)%7C0px%20none%20rgb(255%2C%200%2C%200)" },
        { "s4", "%7C%7C0px%20none%20rgb(0%2C%200%2C%200)%7C0px%20none%20rgb(0%2C%200%2C%200)%7C0px%20none%20rgb(0"
          "%2C%200%2C%200)%7C0px%20none%20rgb(0%2C%200%2C%200)%7C0px%20none%20rgb(0%2C%200%2C%200)" },
        { "s5", "border-block-start%3A%20calc(2px)%20dashed%20rgb(1%2C%202%2C%203)%3B%7Ccalc(2px)%20dashed%20rgb("
          "1%2C%202%2C%203)%7C2px%20dashed%20rgb(1%2C%202%2C%203)%7C0px%20none%20rgb(0%2C%200%2C%200)%7C0px"
          "%20none%20rgb(0%2C%200%2C%200)%7C0px%20none%20rgb(0%2C%200%2C%200)%7C2px%20dashed%20rgb(1%2C%202"
          "%2C%203)" },
        { "s6", "border-block-end%3A%20none%3B%7Cnone%7C0px%20none%20rgb(0%2C%200%2C%200)%7C0px%20none%20rgb(0%2C"
          "%200%2C%200)%7C0px%20none%20rgb(0%2C%200%2C%200)%7C0px%20none%20rgb(0%2C%200%2C%200)%7C0px%20non"
          "e%20rgb(0%2C%200%2C%200)" },
        { "s7", "border-inline-end%3A%20thick%20dotted%20red%3B%7Cthick%20dotted%20red%7C0px%20none%20rgb(0%2C%20"
          "0%2C%200)%7C5px%20dotted%20rgb(255%2C%200%2C%200)%7C0px%20none%20rgb(0%2C%200%2C%200)%7C0px%20no"
          "ne%20rgb(0%2C%200%2C%200)%7C5px%20dotted%20rgb(255%2C%200%2C%200)" },
        { "s8", "border-block-width%3A%201px%202px%3B%7C1px%202px%7C0px%20none%20rgb(0%2C%200%2C%200)%7C0px%20non"
          "e%20rgb(0%2C%200%2C%200)%7C0px%20none%20rgb(0%2C%200%2C%200)%7C0px%20none%20rgb(0%2C%200%2C%200)"
          "%7C0px" },
        { "s9", "border-block-width%3A%20thin%3B%7Cthin%7C0px%20none%20rgb(0%2C%200%2C%200)%7C0px%20none%20rgb(0%"
          "2C%200%2C%200)%7C0px%20none%20rgb(0%2C%200%2C%200)%7C0px%20none%20rgb(0%2C%200%2C%200)%7C0px" },
        { "s10", "%7C%7C0px%20none%20rgb(0%2C%200%2C%200)%7C0px%20none%20rgb(0%2C%200%2C%200)%7C0px%20none%20rgb(0"
          "%2C%200%2C%200)%7C0px%20none%20rgb(0%2C%200%2C%200)%7C0px" },
        { "s11", "border-inline-style%3A%20solid%20dashed%3B%7Csolid%20dashed%7C0px%20none%20rgb(0%2C%200%2C%200)%"
          "7C3px%20dashed%20rgb(0%2C%200%2C%200)%7C0px%20none%20rgb(0%2C%200%2C%200)%7C3px%20solid%20rgb(0%"
          "2C%200%2C%200)%7Csolid%20dashed" },
        { "s12", "border-inline-style%3A%20solid%3B%7Csolid%7C0px%20none%20rgb(0%2C%200%2C%200)%7C3px%20solid%20rg"
          "b(0%2C%200%2C%200)%7C0px%20none%20rgb(0%2C%200%2C%200)%7C3px%20solid%20rgb(0%2C%200%2C%200)%7Cso"
          "lid" },
        { "s13", "border-inline-color%3A%20red%3B%7Cred%7C0px%20none%20rgb(0%2C%200%2C%200)%7C0px%20none%20rgb(255"
          "%2C%200%2C%200)%7C0px%20none%20rgb(0%2C%200%2C%200)%7C0px%20none%20rgb(255%2C%200%2C%200)%7Crgb("
          "255%2C%200%2C%200)" },
        { "s14", "border-inline-color%3A%20red%20rgb(0%2C%20255%2C%200)%3B%7Cred%20rgb(0%2C%20255%2C%200)%7C0px%20"
          "none%20rgb(0%2C%200%2C%200)%7C0px%20none%20rgb(0%2C%20255%2C%200)%7C0px%20none%20rgb(0%2C%200%2C"
          "%200)%7C0px%20none%20rgb(255%2C%200%2C%200)%7Crgb(255%2C%200%2C%200)%20rgb(0%2C%20255%2C%200)" },
        { "s15", "border-inline-color%3A%20currentcolor%20transparent%3B%7Ccurrentcolor%20transparent%7C0px%20none"
          "%20rgb(0%2C%200%2C%200)%7C0px%20none%20rgba(0%2C%200%2C%200%2C%200)%7C0px%20none%20rgb(0%2C%200%"
          "2C%200)%7C0px%20none%20rgb(0%2C%200%2C%200)%7Crgb(0%2C%200%2C%200)%20rgba(0%2C%200%2C%200%2C%200"
          ")" },
        { "s16", "border-block-color%3A%20rgb(calc(1)%202%203)%20var(--x%2Cblue)%3B%7Crgb(calc(1)%202%203)%20var(-"
          "-x%2Cblue)%7C0px%20none%20rgb(1%2C%202%2C%203)%7C0px%20none%20rgb(0%2C%200%2C%200)%7C0px%20none%"
          "20rgb(0%2C%200%2C%20255)%7C0px%20none%20rgb(0%2C%200%2C%200)%7Crgb(1%2C%202%2C%203)%20rgb(0%2C%2"
          "00%2C%20255)" },
        { "s17", "border-block-start-width%3A%205px%3B%7C5px%7C0px%20none%20rgb(0%2C%200%2C%200)%7C0px%20none%20rg"
          "b(0%2C%200%2C%200)%7C0px%20none%20rgb(0%2C%200%2C%200)%7C0px%20none%20rgb(0%2C%200%2C%200)%7C0px" },
        { "s18", "border-block-start-style%3A%20dotted%3B%7Cdotted%7C3px%20dotted%20rgb(0%2C%200%2C%200)%7C0px%20n"
          "one%20rgb(0%2C%200%2C%200)%7C0px%20none%20rgb(0%2C%200%2C%200)%7C0px%20none%20rgb(0%2C%200%2C%20"
          "0)%7Cdotted" },
        { "s19", "border-block-start-color%3A%20rgb(170%2C%20187%2C%20204)%3B%7Crgb(170%2C%20187%2C%20204)%7C0px%2"
          "0none%20rgb(170%2C%20187%2C%20204)%7C0px%20none%20rgb(0%2C%200%2C%200)%7C0px%20none%20rgb(0%2C%2"
          "00%2C%200)%7C0px%20none%20rgb(0%2C%200%2C%200)%7Crgb(170%2C%20187%2C%20204)" },
        { "s20", "%7C%7C0px%20none%20rgb(0%2C%200%2C%200)%7C0px%20none%20rgb(0%2C%200%2C%200)%7C0px%20none%20rgb(0"
          "%2C%200%2C%200)%7C0px%20none%20rgb(0%2C%200%2C%200)%7Crgb(0%2C%200%2C%200)" },
        { "s21", "border-inline%3A%20inherit%3B%7Cinherit%7C0px%20none%20rgb(0%2C%200%2C%200)%7C0px%20none%20rgb(0"
          "%2C%200%2C%200)%7C0px%20none%20rgb(0%2C%200%2C%200)%7C0px%20none%20rgb(0%2C%200%2C%200)%7C0px%20"
          "none%20rgb(0%2C%200%2C%200)" },
        { "s22", "border-inline%3A%20var(--b%2C1px%20solid%20red)%3B%7Cvar(--b%2C1px%20solid%20red)%7C0px%20none%2"
          "0rgb(0%2C%200%2C%200)%7C1px%20solid%20rgb(255%2C%200%2C%200)%7C0px%20none%20rgb(0%2C%200%2C%200)"
          "%7C1px%20solid%20rgb(255%2C%200%2C%200)%7C1px%20solid%20rgb(255%2C%200%2C%200)" },
        { "s23", "border-block%3A%200px%20groove%20rgb(255%2C%200%2C%200)%3B%7C0px%20groove%20rgb(255%2C%200%2C%20"
          "0)%7C0px%20groove%20rgb(255%2C%200%2C%200)%7C0px%20none%20rgb(0%2C%200%2C%200)%7C0px%20groove%20"
          "rgb(255%2C%200%2C%200)%7C0px%20none%20rgb(0%2C%200%2C%200)%7C0px%20groove%20rgb(255%2C%200%2C%20"
          "0)" },
        { "s24", "border-inline-start%3A%201px%20solid%3B%7C1px%20solid%7C0px%20none%20rgb(0%2C%200%2C%200)%7C0px%"
          "20none%20rgb(0%2C%200%2C%200)%7C0px%20none%20rgb(0%2C%200%2C%200)%7C1px%20solid%20rgb(0%2C%200%2"
          "C%200)%7C1px%20solid%20rgb(0%2C%200%2C%200)" },
        { "s25", "border-block-end-color%3A%20light-dark(red%2C%20blue)%3B%7Clight-dark(red%2C%20blue)%7C0px%20non"
          "e%20rgb(0%2C%200%2C%200)%7C0px%20none%20rgb(0%2C%200%2C%200)%7C0px%20none%20rgb(255%2C%200%2C%20"
          "0)%7C0px%20none%20rgb(0%2C%200%2C%200)%7Crgb(255%2C%200%2C%200)" },
        { "s26", "border-inline-end-width%3A%200px%3B%7C0px%7C0px%20none%20rgb(0%2C%200%2C%200)%7C0px%20none%20rgb"
          "(0%2C%200%2C%200)%7C0px%20none%20rgb(0%2C%200%2C%200)%7C0px%20none%20rgb(0%2C%200%2C%200)%7C0px" },
        { "s27", "border-inline-end-width%3A%20calc(2px)%3B%7Ccalc(2px)%7C0px%20none%20rgb(0%2C%200%2C%200)%7C0px%"
          "20none%20rgb(0%2C%200%2C%200)%7C0px%20none%20rgb(0%2C%200%2C%200)%7C0px%20none%20rgb(0%2C%200%2C"
          "%200)%7C0px" },
        { "m0", "border-inline-start%3A%201px%20solid%20red%3B%20border-inline-end%3A%202px%20solid%20red%3B%7C0p"
          "x%20none%20rgb(0%2C%200%2C%200)%7C2px%20solid%20rgb(255%2C%200%2C%200)%7C0px%20none%20rgb(0%2C%2"
          "00%2C%200)%7C1px%20solid%20rgb(255%2C%200%2C%200)%7C0px%2C0px%2C0px%2C0px%2C0px%2C0px%2C0px%2C0p"
          "x" },
        { "m1", "border-inline-start%3A%201px%20solid%20red%3B%20border-inline-end%3A%203px%20solid%20red%3B%7C0p"
          "x%20none%20rgb(0%2C%200%2C%200)%7C3px%20solid%20rgb(255%2C%200%2C%200)%7C0px%20none%20rgb(0%2C%2"
          "00%2C%200)%7C1px%20solid%20rgb(255%2C%200%2C%200)%7C0px%2C0px%2C0px%2C0px%2C0px%2C0px%2C0px%2C0p"
          "x" },
        { "m2", "border%3A%201px%20solid%20red%3B%20border-inline-start%3A%200px%3B%7C1px%20solid%20rgb(255%2C%20"
          "0%2C%200)%7C1px%20solid%20rgb(255%2C%200%2C%200)%7C1px%20solid%20rgb(255%2C%200%2C%200)%7C0px%20"
          "none%20rgb(0%2C%200%2C%200)%7C0px%2C0px%2C0px%2C0px%2C0px%2C0px%2C0px%2C0px" },
        { "m3", "border-inline-start%3A%203px%20solid%20red%3B%20border-left%3A%200px%3B%7C0px%20none%20rgb(0%2C%"
          "200%2C%200)%7C0px%20none%20rgb(0%2C%200%2C%200)%7C0px%20none%20rgb(0%2C%200%2C%200)%7C0px%20none"
          "%20rgb(0%2C%200%2C%200)%7C0px%2C0px%2C0px%2C0px%2C0px%2C0px%2C0px%2C0px" },
        { "m4", "border-left%3A%200px%3B%20border-inline-start%3A%203px%20solid%20red%3B%7C0px%20none%20rgb(0%2C%"
          "200%2C%200)%7C0px%20none%20rgb(0%2C%200%2C%200)%7C0px%20none%20rgb(0%2C%200%2C%200)%7C3px%20soli"
          "d%20rgb(255%2C%200%2C%200)%7C0px%2C0px%2C0px%2C0px%2C0px%2C0px%2C0px%2C0px" },
        { "m5", "border-inline-start%3A%203px%20solid%20red%3B%20direction%3A%20rtl%3B%7C0px%20none%20rgb(0%2C%20"
          "0%2C%200)%7C3px%20solid%20rgb(255%2C%200%2C%200)%7C0px%20none%20rgb(0%2C%200%2C%200)%7C0px%20non"
          "e%20rgb(0%2C%200%2C%200)%7C0px%2C0px%2C0px%2C0px%2C0px%2C0px%2C0px%2C0px" },
        { "m6", "border-inline%3A%203px%20solid%20red%3B%20writing-mode%3A%20vertical-rl%3B%20display%3A%20none%3"
          "B%7C3px%20solid%20rgb(255%2C%200%2C%200)%7C0px%20none%20rgb(0%2C%200%2C%200)%7C3px%20solid%20rgb"
          "(255%2C%200%2C%200)%7C0px%20none%20rgb(0%2C%200%2C%200)%7C0px%2C0px%2C0px%2C0px%2C0px%2C0px%2C0p"
          "x%2C0px" },
        { "m7", "border-block-start%3A%203px%20solid%20red%3B%20border-inline-start%3A%201px%20dotted%20blue%3B%2"
          "0writing-mode%3A%20vertical-rl%3B%20display%3A%20none%3B%7C1px%20dotted%20rgb(0%2C%200%2C%20255)"
          "%7C3px%20solid%20rgb(255%2C%200%2C%200)%7C0px%20none%20rgb(0%2C%200%2C%200)%7C0px%20none%20rgb(0"
          "%2C%200%2C%200)%7C0px%2C0px%2C0px%2C0px%2C0px%2C0px%2C0px%2C0px" },
        { "m8", "border-start-start-radius%3A%205px%3B%7C0px%20none%20rgb(0%2C%200%2C%200)%7C0px%20none%20rgb(0%2"
          "C%200%2C%200)%7C0px%20none%20rgb(0%2C%200%2C%200)%7C0px%20none%20rgb(0%2C%200%2C%200)%7C5px%2C0p"
          "x%2C0px%2C0px%2C5px%2C0px%2C0px%2C0px" },
        { "m9", "border-start-end-radius%3A%205px%206px%3B%7C0px%20none%20rgb(0%2C%200%2C%200)%7C0px%20none%20rgb"
          "(0%2C%200%2C%200)%7C0px%20none%20rgb(0%2C%200%2C%200)%7C0px%20none%20rgb(0%2C%200%2C%200)%7C0px%"
          "2C5px%206px%2C0px%2C0px%2C0px%2C5px%206px%2C0px%2C0px" },
        { "m10", "border-end-start-radius%3A%205px%3B%7C0px%20none%20rgb(0%2C%200%2C%200)%7C0px%20none%20rgb(0%2C%"
          "200%2C%200)%7C0px%20none%20rgb(0%2C%200%2C%200)%7C0px%20none%20rgb(0%2C%200%2C%200)%7C0px%2C0px%"
          "2C0px%2C5px%2C0px%2C0px%2C0px%2C5px" },
        { "m11", "border-end-end-radius%3A%205px%3B%7C0px%20none%20rgb(0%2C%200%2C%200)%7C0px%20none%20rgb(0%2C%20"
          "0%2C%200)%7C0px%20none%20rgb(0%2C%200%2C%200)%7C0px%20none%20rgb(0%2C%200%2C%200)%7C0px%2C0px%2C"
          "5px%2C0px%2C0px%2C0px%2C5px%2C0px" },
        { "m12", "border-start-start-radius%3A%205px%3B%20border-end-end-radius%3A%207px%3B%20direction%3A%20rtl%3"
          "B%7C0px%20none%20rgb(0%2C%200%2C%200)%7C0px%20none%20rgb(0%2C%200%2C%200)%7C0px%20none%20rgb(0%2"
          "C%200%2C%200)%7C0px%20none%20rgb(0%2C%200%2C%200)%7C0px%2C5px%2C0px%2C7px%2C5px%2C0px%2C7px%2C0p"
          "x" },
        { "m13", "border-start-start-radius%3A%205px%206px%3B%20border-start-end-radius%3A%207px%3B%20border-end-s"
          "tart-radius%3A%208px%3B%20border-end-end-radius%3A%209px%3B%20writing-mode%3A%20vertical-rl%3B%2"
          "0display%3A%20none%3B%7C0px%20none%20rgb(0%2C%200%2C%200)%7C0px%20none%20rgb(0%2C%200%2C%200)%7C"
          "0px%20none%20rgb(0%2C%200%2C%200)%7C0px%20none%20rgb(0%2C%200%2C%200)%7C8px%2C5px%206px%2C7px%2C"
          "9px%2C5px%206px%2C7px%2C9px%2C8px" },
        { "m14", "border-radius%3A%201px%3B%20border-start-start-radius%3A%205px%3B%7C0px%20none%20rgb(0%2C%200%2C"
          "%200)%7C0px%20none%20rgb(0%2C%200%2C%200)%7C0px%20none%20rgb(0%2C%200%2C%200)%7C0px%20none%20rgb"
          "(0%2C%200%2C%200)%7C5px%2C1px%2C1px%2C1px%2C5px%2C1px%2C1px%2C1px" },
        { "m15", "border-start-start-radius%3A%205px%3B%20border-radius%3A%201px%3B%7C0px%20none%20rgb(0%2C%200%2C"
          "%200)%7C0px%20none%20rgb(0%2C%200%2C%200)%7C0px%20none%20rgb(0%2C%200%2C%200)%7C0px%20none%20rgb"
          "(0%2C%200%2C%200)%7C1px%2C1px%2C1px%2C1px%2C1px%2C1px%2C1px%2C1px" },
        { "m16", "border-start-start-radius%3A%20calc(10%25%20%2B%201px)%202px%3B%7C0px%20none%20rgb(0%2C%200%2C%2"
          "00)%7C0px%20none%20rgb(0%2C%200%2C%200)%7C0px%20none%20rgb(0%2C%200%2C%200)%7C0px%20none%20rgb(0"
          "%2C%200%2C%200)%7Ccalc(10%25%20%2B%201px)%202px%2C0px%2C0px%2C0px%2Ccalc(10%25%20%2B%201px)%202p"
          "x%2C0px%2C0px%2C0px" },
        { "m17", "%7C0px%20none%20rgb(0%2C%200%2C%200)%7C0px%20none%20rgb(0%2C%200%2C%200)%7C0px%20none%20rgb(0%2C"
          "%200%2C%200)%7C0px%20none%20rgb(0%2C%200%2C%200)%7C0px%2C0px%2C0px%2C0px%2C0px%2C0px%2C0px%2C0px" },
        { "m18", "border-start-start-radius%3A%203px%3B%7C0px%20none%20rgb(0%2C%200%2C%200)%7C0px%20none%20rgb(0%2"
          "C%200%2C%200)%7C0px%20none%20rgb(0%2C%200%2C%200)%7C0px%20none%20rgb(0%2C%200%2C%200)%7C3px%2C0p"
          "x%2C0px%2C0px%2C3px%2C0px%2C0px%2C0px" },
        { "sh", "12.8px%202px%7C3px%2016px%7C1px%20solid%20rgb(0%2C%200%2C%200)%7C12.8px%202px" },
        { "box", "58%2C27%2C4%2C7" },
    };
    static char name[COUNTOF(R)][32], addr[COUNTOF(R)][32], msg[COUNTOF(R)][800], got[700];
    Probe rows[COUNTOF(R)];

    for (size_t i = 0; i < COUNTOF(R); i++) {
        const char *w = NULL;
        int t = 1;

        snprintf(name[i], sizeof name[i], "flowborder-%s", R[i][0]);
        snprintf(addr[i], sizeof addr[i], "/api/lbd/%s", R[i][0]);
        if (!param_value_only_undriven(js, addr[i], "v", R[i][1])) {
            param_undriven_values(js, addr[i], "v", got, sizeof got);
            snprintf(msg[i], sizeof msg[i], "a flow-relative border or radius is read otherwise than Chrome reads it: `%s`", got);
            fold_row(&t, &w, 0, msg[i]);
        }
        rows[i] = (Probe){ name[i], t, "/api/lbd/", SESS_EXPLORE, w };
    }
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_flowborder);
