/* The aspect-ratio document: css-sizing-4 §4.1 "Preferred Aspect Ratios: the aspect-ratio property"'s grammar and
   computed value, and its layout on non-replaced boxes: §4.2's ratio-dependent height from the used width (on
   the content box or the box-sizing box, §4.1), its width from a definite height, §4.3's automatic minimum in
   either axis (lifted by a scroll container or a set minimum), §4.4's transfers of `min-height` and
   `max-height`, §4.2.1's margin collapsing, and a child's percentage height against the ratio's size, on block,
   float, inline-block, flex and grid container boxes; and css-flexbox-1 §9's flex items on both axes of `row` and
   `column` containers, css-grid-1 §6.2's grid items, replaced elements, absolutely positioned boxes, contributions to
   a containing block's intrinsic sizes and tables, each case in its own absolutely positioned 200px box. Each
   section reports its elements' border boxes, which its table below expects as Chrome for Testing 155.0.8059.84 gives
   them for this page's own bytes with fetch answered. The fork paragraph runs first and branches on a storage read the
   page never stored: one world sets `2` and one `4 / 1`, and each reports W or A where its height is its own arm's, and
   BAD otherwise. One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which
   test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_ASPECTRATIO_H
#define ENGINE_HOST_FIXTURE_ASPECTRATIO_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

/* The expected border box of each element of a section, WxH or WxH_X_Y over its case box. */
typedef struct { const char *key, *want; } AspectRatioWant;

static const AspectRatioWant ASPECTRATIO_FLEX[] = {
    { "f1", "100x50_0_0" }, { "f2", "200x100_0_0" }, { "f3", "100x50_0_0" }, { "f4", "200x100_0_0" },
    { "f5", "200x100_0_0" }, { "f6", "200x60_0_0" }, { "f7", "80x80_0_0" }, { "f8", "100x80_0_0" },
    { "f9", "80x80_0_0" }, { "f10", "60x30_0_0" }, { "f11", "60x50_0_0" }, { "f12", "80x40_0_0" },
    { "f13", "40x20_0_0" }, { "f14", "100x30_0_0" }, { "f15", "100x50_0_0" }, { "f16", "95x95_0_0" },
    { "f16b", "95x95_105_0" }, { "f17", "100x100_0_0" }, { "f17b", "100x100_100_0" }, { "f17c", "60x60_0_100" },
    { "f18", "100x50_50_0" }, { "f19", "100x50_50_0" }, { "f20", "60x30_70_0" }, { "f21", "80x40_60_0" },
    { "f21b", "80x40_60_0" }, { "f22", "200x300_0_0" }, { "f23", "200x100_0_0" }, { "f24", "120x70_0_0" },
    { "f25", "100x50_0_0" }, { "f25b", "100x60_100_0" }, { "f26", "0x50_0_0" }, { "f27", "200x100_0_0" },
    { "f27c", "200x50_0_0" }, { "f28", "100x50_0_0" }, { "f28c", "100x25_0_0" }, { "f29", "200x100_0_0" },
    { "f29c", "200x50_0_0" }, { "f30", "100x100_0_0" }, { "f31", "100x50_0_0" }, { "f32", "60x30_0_0" },
    { "f33", "100x50_0_0" }, { "f34", "100x50_0_0" }, { "f35", "80x80_0_0" }, { "f36", "200x100_0_0" },
    { "f37", "200x50_0_0" }, { "f37b", "200x50_0_0" }, { "f38", "20x10_0_0" }, { "f39", "100x100_0_0" },
    { "f40", "80x80_0_0" }, { "f41", "30x30_0_0" }, { "f42", "80x40_0_0" }, { "f43", "200x150_0_0" },
    { "f44", "200x150_0_0" }, { "f45", "180x90_10_0" }, { "f47", "80x80_0_0" }, { "f47b", "60x60_110_0" },
    { "f47s", "95x60_0_0" }, { "f47t", "105x70_95_0" }, { "f48", "80x80_0_0" }, { "f49", "60x30_0_0" },
    { "f50", "100x100_0_0" }, { "f50b", "100x100_100_0" }, { "f51", "150x150_0_0" }, { "f51b", "150x150_150_0" },
    { "f52", "50x50_75_0" }, { "f52b", "50x50_75_50" }, { "f53", "60x30_0_30" }, { "f53b", "60x60_60_0" },
    { "f55", "200x50_0_0" }, { "f56", "100x100_0_0" }, { "f57", "200x300_0_0" }, { "f57c", "200x150_0_0" },
    { "f58", "50x50_0_0" }, { "f59", "100x100_0_0" }, { "f60", "200x160_0_0" }, { "f61", "60x30_0_0" },
    { "f62", "80x40_0_5" }, { "f63", "0x0_0_25" }, { "f64", "90x50_0_0" }, { "f65", "20x50_0_0" },
    { "f66", "40x60_0_0" }, { "f67", "200x100_0_0" }, { "f68", "200x100_0_0" }, { "f69", "50x25_0_0" },
    { "f70", "20x20_0_0" }, { "f71", "30x30_0_0" }, { "f72", "40x20_0_0" }, { "f73", "80x40_0_0" },
    { "f74", "80x40_0_0" }, { "f75", "0x50_0_0" }, { "f76", "200x100_0_0" }, { "f77", "400x100_0_0" },
    { "f78", "60x60_0_0" }, { "f78c", "60x60_0_0" }, { "f79", "45x45_77.5_0" }, { "f79b", "45x45_77.5_55" },
    { "f80", "160x80_0_0" }, { "f81", "50x50_0_0" }, { "f82", "50x80_0_0" }, { "f83", "100x80_0_0" },
    { "f84", "50x80_0_0" }, { "f85", "60x30_0_0" }, { "f86", "80x50_0_0" }, { "f87", "100x50_0_0" },
    { "f87b", "100x50_100_0" }, { "f89", "50x50_0_0" }, { "f90", "200x100_0_0" }, { "f91", "200x60_0_0" },
    { "f92", "100x80_0_0" }, { "f93", "100x100_0_0" }, { "f94", "120x120_40_0" }, { "f95", "95x95_0_0" },
    { "f95b", "95x95_105_0" }, { "f95c", "95x95_0_105" }, { "f96", "60x60_0_0" }, { "f96c", "60x60_0_0" },
    { "f97", "20x50_0_0" }, { "f98", "60x70_0_0" }, { "f99", "20x50_0_0" }, { "f100", "80x80_0_0" },
    { "f101", "100x80_0_0" }, { "pf1", "200x50" }, { "pf2", "200x100" }, { "pf3", "200x50" }, { "pf4", "200x100" },
    { "pf5", "200x60" }, { "pf6", "200x60" }, { "pf7", "200x80" }, { "pf8", "200x80" }, { "pf9", "200x80" },
    { "pf10", "200x30" }, { "pf11", "200x50" }, { "pf12", "200x40" }, { "pf13", "200x20" }, { "pf14", "200x30" },
    { "pf15", "200x50" }, { "pf16", "200x95" }, { "pf17", "200x160" }, { "pf18", "200x50" }, { "pf19", "200x50" },
    { "pf20", "200x30" }, { "pf21", "200x40" }, { "pf21b", "200x40" }, { "pf22", "200x300" }, { "pf23", "200x100" },
    { "pf24", "200x70" }, { "pf25", "200x60" }, { "pf26", "200x50" }, { "pf27", "200x100" }, { "pf28", "200x50" },
    { "pf29", "200x100" }, { "pf30", "200x100" }, { "pf31", "100x50" }, { "pf32", "60x30" }, { "pf33", "100x50" },
    { "pf34", "100x50" }, { "pf35", "200x80" }, { "pf36", "200x100" }, { "pf37", "200x50" }, { "pf37b", "200x50" },
    { "pf38", "200x10" }, { "pf39", "200x100" }, { "pf40", "200x80" }, { "pf41", "200x30" }, { "pf42", "200x40" },
    { "pf43", "200x150" }, { "pf44", "200x150" }, { "pf45", "200x90" }, { "pf47", "200x100" }, { "pf47s", "200x100" },
    { "pf48", "200x80" }, { "pf49", "60x30" }, { "pf50", "200x100" }, { "pf51", "200x150" }, { "pf52", "200x100" },
    { "pf53", "200x60" }, { "pf55", "200x50" }, { "pf56", "200x100" }, { "pf57", "200x300" }, { "pf58", "200x50" },
    { "pf59", "200x100" }, { "pf60", "200x200" }, { "pf61", "200x50" }, { "pf62", "200x50" }, { "pf63", "200x50" },
    { "pf64", "200x50" }, { "pf65", "200x50" }, { "pf66", "200x60" }, { "pf67", "200x100" }, { "pf68", "200x100" },
    { "pf69", "200x25" }, { "pf70", "20x20" }, { "pf71", "30x60" }, { "pf72", "40x20" }, { "pf73", "80x40" },
    { "pf74", "80x40" }, { "pf75", "0x50" }, { "pf76", "200x100" }, { "pf77", "200x100" }, { "pf78", "200x60" },
    { "pf79", "200x100" }, { "pf80", "200x80" }, { "pf81", "200x50" }, { "pf82", "200x80" }, { "pf83", "200x80" },
    { "pf84", "200x80" }, { "pf85", "60x30" }, { "pf86", "200x50" }, { "pf87", "200x50" }, { "pf89", "50x50" },
    { "pf90", "200x100" }, { "pf91", "200x60" }, { "pf92", "200x80" }, { "pf93", "200x80" }, { "pf94", "200x120" },
    { "pf95", "200x200" }, { "pf96", "60x60" }, { "pf97", "200x50" }, { "pf98", "200x70" }, { "pf99", "200x50" },
    { "pf100", "200x80" }, { "pf101", "200x80" },
};

static const AspectRatioWant ASPECTRATIO_GRID[] = {
    { "g1", "200x100_0_0" }, { "g2", "100x100_0_0" }, { "g2b", "100x100_100_0" }, { "g3", "95x95_0_0" },
    { "g3b", "95x95_105_0" }, { "g3c", "95x0_0_105" }, { "g4", "200x100_0_0" }, { "g5", "200x100_0_0" },
    { "g6", "200x100_0_0" }, { "g7", "120x60_0_0" }, { "g8", "200x60_0_0" }, { "g9", "60x30_0_0" },
    { "g10", "60x30_70_0" }, { "g11", "80x40_60_30" }, { "g12", "80x40_0_0" }, { "g13", "200x40_0_0" },
    { "g14", "80x40_0_0" }, { "g15", "40x40_0_0" }, { "g15b", "160x10_40_0" }, { "g17", "200x50_0_0" },
    { "g18", "200x50_0_0" }, { "g19", "60x30_0_0" }, { "g20", "300x150_0_0" }, { "g21", "160x80_0_0" },
    { "g24", "200x110_0_0" }, { "g25", "200x100_0_0" }, { "g25b", "200x110_0_100" }, { "g26", "60x30_70_0" },
    { "g27", "200x100_0_0" }, { "g28", "200x100_0_0" }, { "g28b", "100x100_0_100" }, { "g29", "100x100_0_0" },
    { "g29b", "100x100_100_0" }, { "g30", "200x200_0_0" }, { "g31", "200x200_0_0" }, { "g32", "60x30_0_0" },
    { "g33", "100x50_0_0" }, { "g34", "100x100_0_0" }, { "g35", "100x100_0_0" }, { "g35b", "100x60_100_0" },
    { "g36", "100x100_0_0" }, { "g36b", "40x40_100_60" }, { "g37", "150x75_0_0" }, { "g37b", "50x50_150_0" },
    { "g38", "130x65_0_0" }, { "g38b", "70x50_130_0" }, { "g39", "80x40_0_0" }, { "g40", "70x70_0_0" },
    { "g40b", "70x70_70_0" }, { "g40c", "70x70_140_0" }, { "g40d", "70x70_0_70" }, { "g41", "200x100_0_0" },
    { "g41c", "100x100_0_0" }, { "g42", "100x50_0_0" }, { "g42c", "100x50_0_0" }, { "g42b", "100x10_100_0" },
    { "g43", "60x30_70_0" }, { "g44", "60x30_70_0" }, { "g46", "100x50_0_30" }, { "g46b", "100x80_100_0" },
    { "g47", "160x80_0_0" }, { "g48", "100x80_0_0" }, { "g49", "50x50_0_0" }, { "g51", "100x40_0_0" },
    { "g52", "80x80_0_0" }, { "g53", "200x150_0_0" }, { "g53b", "200x0_0_150" }, { "g54", "200x20_0_70" },
    { "g54b", "200x10_0_90" }, { "g55", "200x50_0_0" }, { "g55b", "200x50_0_50" }, { "g56", "200x50_0_0" },
    { "g56b", "200x25_0_50" }, { "g57", "200x20_0_80" }, { "g57b", "200x7_0_100" }, { "pg1", "200x100" },
    { "pg2", "200x100" }, { "pg3", "200x105" }, { "pg4", "200x100" }, { "pg5", "200x100" }, { "pg6", "200x60" },
    { "pg7", "200x60" }, { "pg8", "200x60" }, { "pg9", "200x30" }, { "pg10", "200x30" }, { "pg11", "200x100" },
    { "pg12", "200x40" }, { "pg13", "200x40" }, { "pg14", "200x40" }, { "pg15", "200x40" }, { "pg17", "200x50" },
    { "pg18", "200x50" }, { "pg19", "200x30" }, { "pg20", "200x150" }, { "pg21", "200x80" }, { "pg24", "200x110" },
    { "pg25", "200x210" }, { "pg26", "200x30" }, { "pg27", "200x60" }, { "pg28", "200x200" }, { "pg29", "200x100" },
    { "pg30", "200x100" }, { "pg31", "200x100" }, { "pg32", "60x30" }, { "pg33", "100x50" }, { "pg34", "200x100" },
    { "pg35", "200x100" }, { "pg36", "200x100" }, { "pg37", "200x75" }, { "pg38", "200x65" }, { "pg39", "200x40" },
    { "pg40", "210x140" }, { "pg41", "200x100" }, { "pg42", "200x50" }, { "pg43", "200x30" }, { "pg44", "200x30" },
    { "pg46", "200x80" }, { "pg47", "200x80" }, { "pg48", "200x80" }, { "pg49", "200x80" }, { "pg51", "200x40" },
    { "pg52", "200x80" }, { "pg53", "200x150" }, { "pg54", "200x100" }, { "pg55", "200x100" }, { "pg56", "200x100" },
    { "pg57", "200x107" },
};

static const AspectRatioWant ASPECTRATIO_REPLACED[] = {
    { "r1", "100x100_0_0" }, { "r2", "80x80_0_0" }, { "r3", "80x40_0_0" }, { "r4", "80x80_0_0" },
    { "r5", "100x100_0_0" }, { "r6", "200x100_0_0" }, { "r7", "200x100_0_0" }, { "r8", "100x25_0_0" },
    { "r9", "60x60_0_0" }, { "r10", "60x60_0_0" }, { "r11", "150x150_0_0" }, { "r12", "150x150_0_0" },
    { "r13", "200x60_0_0" }, { "r14", "120x120_0_0" }, { "r15", "100x100_0_0" }, { "r16", "100x50_0_0" },
    { "r17", "140x140_0_0" }, { "r18", "100x100_0_0" }, { "r19", "80x80_0_0" }, { "r20", "100x100_0_0" },
    { "r21", "80x80_0_0" }, { "r22", "100x100_0_0" }, { "r23", "100x100_0_0" }, { "r24", "80x80_0_0" },
    { "r25", "80x80_0_0" }, { "r26", "200x200_0_0" }, { "r27", "200x200_0_0" }, { "r28", "100x100_0_0" },
    { "r29", "200x100_0_0" }, { "r30", "60x60_0_0" }, { "r31", "100x100_0_0" }, { "r32", "200x200_0_0" },
    { "r33", "100x100_0_0" }, { "r33b", "100x50_100_0" }, { "r34", "60x60_70_0" }, { "r35", "200x100_0_0" },
    { "r36", "100x50_0_0" }, { "r37", "100x50_0_0" }, { "r38", "80x40_0_0" }, { "r39", "50x50_0_0" },
    { "r40", "200x100_0_0" }, { "r41", "200x100_0_0" }, { "r42", "100x50_0_0" }, { "r43", "200x100_0_0" },
    { "r44", "0x0_0_0" }, { "r45", "80x40_0_0" }, { "r46", "100x50_0_0" }, { "r47", "200x100_0_0" },
    { "r48", "100x100_0_0" }, { "r49", "60x60_0_0" }, { "r50", "60x60_0_0" }, { "r51", "200x100_0_0" },
    { "r52", "160x80_0_0" }, { "r53", "100x50_0_0" }, { "r54", "240x80_0_0" }, { "r55", "80x40_0_0" },
    { "r56", "200x60_0_0" }, { "r57", "200x200_0_0" }, { "r58", "200x200_0_0" }, { "r59", "200x80_0_0" },
    { "r60", "40x40_0_0" }, { "r61", "0x0_0_0" }, { "r62", "50x25_0_0" }, { "r63", "200x100_0_0" },
    { "r64", "100x50_0_0" }, { "r65", "60x30_0_0" }, { "r66", "80x80_0_0" }, { "r67", "200x100_0_0" },
    { "r68", "0x0_0_0" }, { "r70", "200x100_0_0" }, { "r71", "200x100_0_0" }, { "r72", "200x200_0_0" },
    { "r72b", "200x200_200_0" }, { "r73", "200x100_0_0" }, { "pr1", "200x100" }, { "pr2", "200x80" },
    { "pr3", "200x40" }, { "pr4", "200x80" }, { "pr5", "200x100" }, { "pr6", "200x100" }, { "pr7", "200x100" },
    { "pr8", "200x25" }, { "pr9", "200x60" }, { "pr10", "200x60" }, { "pr11", "200x150" }, { "pr12", "200x150" },
    { "pr13", "200x60" }, { "pr14", "200x120" }, { "pr15", "200x100" }, { "pr16", "200x50" }, { "pr17", "200x140" },
    { "pr18", "200x100" }, { "pr19", "80x80" }, { "pr20", "100x100" }, { "pr21", "80x80" }, { "pr22", "200x100" },
    { "pr23", "200x100" }, { "pr24", "200x80" }, { "pr25", "200x80" }, { "pr26", "200x200" }, { "pr27", "200x200" },
    { "pr28", "200x100" }, { "pr29", "200x100" }, { "pr30", "200x60" }, { "pr31", "200x100" }, { "pr32", "200x200" },
    { "pr33", "200x100" }, { "pr34", "200x60" }, { "pr35", "200x100" }, { "pr36", "200x50" }, { "pr37", "200x50" },
    { "pr38", "200x40" }, { "pr39", "200x100" }, { "pr40", "200x100" }, { "pr41", "200x100" }, { "pr42", "200x50" },
    { "pr43", "200x100" }, { "pr44", "0x0" }, { "pr45", "80x40" }, { "pr46", "200x50" }, { "pr47", "200x100" },
    { "pr48", "200x0" }, { "pr49", "200x60" }, { "pr50", "200x60" }, { "pr51", "200x100" }, { "pr52", "200x80" },
    { "pr53", "200x50" }, { "pr54", "200x80" }, { "pr55", "200x40" }, { "pr56", "200x60" }, { "pr57", "200x200" },
    { "pr58", "200x200" }, { "pr59", "200x80" }, { "pr60", "200x40" }, { "pr61", "0x0" }, { "pr62", "50x25" },
    { "pr63", "200x100" }, { "pr64", "200x50" }, { "pr65", "200x30" }, { "pr66", "200x80" }, { "pr67", "200x100" },
    { "pr68", "0x0" }, { "pr70", "200x100" }, { "pr71", "200x100" }, { "pr72", "200x200" }, { "pr73", "200x100" },
};

static const AspectRatioWant ASPECTRATIO_ABS[] = {
    { "a1", "100x50_0_0" }, { "a2", "200x100_0_0" }, { "a3", "200x100_0_0" }, { "a4", "60x30_0_0" },
    { "a5", "80x40_0_0" }, { "a6", "200x200_0_0" }, { "a7", "100x100_50_0" }, { "a8", "50x50_75_25" },
    { "a9", "70x50_65_25" }, { "a10", "80x40_120_60" }, { "a11", "40x20_150_70" }, { "a12", "60x30_0_70" },
    { "a13", "80x50_0_0" }, { "a14", "80x20_0_0" }, { "a15", "50x30_0_0" }, { "a16", "30x30_0_0" },
    { "a17", "60x30_0_0" }, { "a18", "60x30_0_0" }, { "a19", "60x30_100_50" }, { "a20", "200x100_0_0" },
    { "a21", "100x50_0_0" }, { "a22", "120x70_0_0" }, { "a23", "100x50_0_0" }, { "a24", "100x50_0_0" },
    { "a24c", "100x25_0_0" }, { "a25", "200x100_0_0" }, { "a25c", "200x50_0_0" }, { "a26", "100x100_0_0" },
    { "a27", "100x100_50_0" }, { "a28", "200x100_0_0" }, { "a29", "170x170_15_5" }, { "a30", "80x40_0_0" },
    { "a31", "80x40_0_0" }, { "a31c", "40x40_0_0" }, { "pa1", "200x100" }, { "pa2", "200x100" }, { "pa3", "200x100" },
    { "pa4", "200x100" }, { "pa5", "200x100" }, { "pa6", "200x100" }, { "pa7", "200x100" }, { "pa8", "200x100" },
    { "pa9", "200x100" }, { "pa10", "200x100" }, { "pa11", "200x100" }, { "pa12", "200x100" }, { "pa13", "200x100" },
    { "pa14", "200x100" }, { "pa15", "200x100" }, { "pa16", "200x100" }, { "pa17", "200x100" }, { "pa18", "200x100" },
    { "pa19", "200x100" }, { "pa20", "200x100" }, { "pa21", "200x100" }, { "pa22", "200x100" }, { "pa23", "200x100" },
    { "pa24", "200x100" }, { "pa25", "200x100" }, { "pa26", "200x100" }, { "pa27", "200x100" }, { "pa28", "200x100" },
    { "pa29", "200x100" }, { "pa30", "200x100" }, { "pa31", "200x100" },
};

static const AspectRatioWant ASPECTRATIO_CONTRIB[] = {
    { "k1", "80x80_0_0" }, { "k2", "100x80_0_0" }, { "k3", "60x30_0_0" }, { "k4", "60x30_0_0" },
    { "k5", "50x50_0_0" }, { "k6c", "25x50_0_0" }, { "k6", "25x25_0_0" }, { "k7", "80x80_0_0" },
    { "k8", "80x40_0_0" }, { "k9", "50x80_0_0" }, { "k10", "100x80_0_0" }, { "k11", "60x60_10_5" },
    { "k12", "120x60_0_0" }, { "k13", "100x60_0_0" }, { "k14", "30x30_0_0" }, { "k15", "80x80_0_0" },
    { "k16", "50x30_0_0" }, { "k17", "40x40_0_0" }, { "k18", "20x20_0_0" }, { "k19", "60x30_0_0" },
    { "k20", "40x20_0_0" }, { "k21", "50x50_0_0" }, { "k22", "30x30_0_0" }, { "k22b", "60x30_30_0" },
    { "k23", "36x30_0_0" }, { "k24", "40x40_0_0" }, { "k25", "80x40_0_0" }, { "k26", "80x40_0_0" },
    { "pk1", "80x80" }, { "pk2", "100x80" }, { "pk3", "60x30" }, { "pk4", "60x30" }, { "pk5", "50x100" },
    { "pk6", "25x100" }, { "pk7", "80x80" }, { "pk8", "80x40" }, { "pk9", "50x80" }, { "pk10", "100x80" },
    { "pk11", "80x70" }, { "pk12", "120x60" }, { "pk13", "100x60" }, { "pk14", "30x30" }, { "pk15", "200x80" },
    { "pk16", "200x30" }, { "pk17", "40x40" }, { "pk18", "20x20" }, { "pk19", "200x30" }, { "pk20", "200x20" },
    { "pk21", "50x100" }, { "pk22", "90x30" }, { "pk23", "30x30" }, { "pk24", "200x40" }, { "pk25", "80x40" },
    { "pk26", "80x40" },
};

static const AspectRatioWant ASPECTRATIO_TABLE[] = {
    { "t1", "200x100_0_0" }, { "t2", "100x50_0_0" }, { "t3", "100x50_0_0" }, { "t3c", "100x50_0_0" },
    { "t4", "100x50_0_0" }, { "t4c", "100x50_0_0" }, { "t5", "60x30_0_0" }, { "t5c", "60x30_0_0" },
    { "t6", "60x40_0_0" }, { "t6c", "60x40_0_0" }, { "t7", "40x40_0_0" }, { "t7c", "40x40_0_0" },
    { "t8", "200x100_0_0" }, { "t8a", "200x50_0_0" }, { "t8b", "200x50_0_50" }, { "t9", "80x40_0_0" },
    { "t10", "120x60_0_0" }, { "t13", "100x50_0_0" }, { "pt1", "200x100" }, { "pt2", "200x50" }, { "pt3", "200x50" },
    { "pt4", "200x50" }, { "pt5", "200x30" }, { "pt6", "200x40" }, { "pt7", "200x40" }, { "pt8", "200x100" },
    { "pt9", "80x40" }, { "pt10", "200x60" }, { "pt13", "200x50" },
};

static const char HTML_ASPECTRATIO[] =
    "<!doctype html><html><head><style>body{margin:0}</style></head><body><div style=\"width:200px\"><div id=k></div>"
    "</div><div id=pb1 style=\"width:200px;\"><div id=b1 style=\"aspect-ratio:2\"></div></div><div style=\"clear:both\"><"
    "/div><div id=pb2 style=\"width:200px;\"><div id=b2 style=\"aspect-ratio:2/1;padding:10px;border:5px solid\"></div>"
    "</div><div style=\"clear:both\"></div><div id=pb3 style=\"width:200px;\"><div id=b3 style=\"aspect-ratio:2/1;paddin"
    "g:10px;border:5px solid;box-sizing:border-box\"></div></div><div style=\"clear:both\"></div><div id=pb4 style=\"wi"
    "dth:200px;\"><div id=b4 style=\"aspect-ratio:auto 2/1;padding:10px;border:5px solid;box-sizing:border-box\"></div"
    "></div><div style=\"clear:both\"></div><div id=pb5 style=\"width:200px;\"><div id=b5 style=\"aspect-ratio:4/1\"><div"
    " style=\"height:100px\"></div></div></div><div style=\"clear:both\"></div><div id=pb6 style=\"width:200px;\"><div id"
    "=b6 style=\"aspect-ratio:4/1;overflow:auto\"><div style=\"height:100px\"></div></div></div><div style=\"clear:both\""
    "></div><div id=pb7 style=\"width:200px;\"><div id=b7 style=\"aspect-ratio:4/1;min-height:0\"><div style=\"height:10"
    "0px\"></div></div></div><div style=\"clear:both\"></div><div id=pb8 style=\"width:200px;\"><div id=b8 style=\"aspect"
    "-ratio:2;max-height:30px\"></div></div><div style=\"clear:both\"></div><div id=pb9 style=\"width:200px;\"><div id=b"
    "9 style=\"aspect-ratio:1/0\"><div style=\"height:100px\"></div></div></div><div style=\"clear:both\"></div><div id=p"
    "b10 style=\"width:200px;\"><div id=b10 style=\"aspect-ratio:2\"><div id=b10c style=\"height:50%\"></div></div></div>"
    "<div style=\"clear:both\"></div><div id=pb11 style=\"width:200px;\"><div id=b11 style=\"aspect-ratio:2;height:50px\""
    "></div></div><div style=\"clear:both\"></div><div id=pb12 style=\"width:200px;\"><div id=b12 style=\"aspect-ratio:2"
    ";float:left\"><div style=\"width:60px;height:5px\"></div></div></div><div style=\"clear:both\"></div><div id=pb13 s"
    "tyle=\"width:200px;\"><div id=b13 style=\"aspect-ratio:2;display:inline-block;vertical-align:top\"><div style=\"wid"
    "th:60px;height:5px\"></div></div></div><div style=\"clear:both\"></div><div id=pb14 style=\"width:200px;\"><div id="
    "b14 style=\"aspect-ratio:2;min-height:150px\"></div></div><div style=\"clear:both\"></div><div id=pb15 style=\"widt"
    "h:200px;\"><div id=b15 style=\"aspect-ratio:calc(1/2)\"></div></div><div style=\"clear:both\"></div><div id=pb16 st"
    "yle=\"width:200px;\"><div id=b16 style=\"aspect-ratio:2;width:50%\"></div></div><div style=\"clear:both\"></div><div"
    " id=pb17 style=\"width:200px;\"><div id=b17 style=\"aspect-ratio:2;max-width:60px\"></div></div><div style=\"clear:"
    "both\"></div><div id=pb18 style=\"width:200px;\"><div id=b18 style=\"aspect-ratio:2;height:50px;min-width:150px\"><"
    "/div></div><div style=\"clear:both\"></div><div id=pb19 style=\"width:200px;\"><div id=b19 style=\"aspect-ratio:4/1"
    ";overflow:hidden\"><div style=\"height:100px\"></div></div></div><div style=\"clear:both\"></div><div id=pb20 style"
    "=\"width:200px;\"><div id=b20 style=\"aspect-ratio:0/1\"><div style=\"height:100px\"></div></div></div><div style=\"c"
    "lear:both\"></div><div id=pb21 style=\"width:200px;height:300px\"><div id=b21 style=\"aspect-ratio:2;height:50%\"><"
    "/div></div><div style=\"clear:both\"></div><div id=pb22 style=\"width:200px;\"><div id=b22 style=\"aspect-ratio:2;h"
    "eight:50%\"><div style=\"height:100px\"></div></div></div><div style=\"clear:both\"></div><div id=pc1 style=\"width:"
    "200px;\"><div id=c1 style=\"aspect-ratio:2;float:left;height:50px\"></div></div><div style=\"clear:both\"></div><di"
    "v id=pc2 style=\"width:200px;\"><div id=c2 style=\"aspect-ratio:2;display:inline-block;vertical-align:top;height:"
    "50px\"></div></div><div style=\"clear:both\"></div><div id=pc3 style=\"width:200px;\"><div id=c3 style=\"aspect-rati"
    "o:2;float:left\"><div style=\"width:60px;height:16px\"></div><div id=c3c style=\"height:50%\"></div></div></div><di"
    "v style=\"clear:both\"></div><div id=pc4 style=\"width:200px;\"><div id=c4 style=\"aspect-ratio:1;height:100px\"><di"
    "v style=\"width:50px;height:5px\"></div><div style=\"width:150px;height:5px\"></div></div></div><div style=\"clear:"
    "both\"></div><div id=pc5 style=\"width:200px;\"><div id=c5 style=\"aspect-ratio:1;height:100px;min-width:0\"><div s"
    "tyle=\"width:50px;height:5px\"></div><div style=\"width:150px;height:5px\"></div></div></div><div style=\"clear:bot"
    "h\"></div><div id=pc6 style=\"width:200px;\"><div id=c6 style=\"aspect-ratio:1;height:100px;overflow:auto\"><div st"
    "yle=\"width:50px;height:5px\"></div><div style=\"width:150px;height:5px\"></div></div></div><div style=\"clear:both"
    "\"></div><div id=pc7 style=\"width:200px;\"><div id=c7 style=\"aspect-ratio:4/1;max-height:60px\"><div style=\"heigh"
    "t:100px\"></div></div></div><div style=\"clear:both\"></div><div id=pc17 style=\"width:200px;\"><div id=c17 style=\""
    "aspect-ratio:2;height:50px;padding:10px\"></div></div><div style=\"clear:both\"></div><div id=pc18 style=\"width:2"
    "00px;\"><div id=c18 style=\"aspect-ratio:2;height:50px;padding:10px;box-sizing:border-box\"></div></div><div styl"
    "e=\"clear:both\"></div><div id=pc19 style=\"width:200px;\"><div id=c19 style=\"aspect-ratio:2;height:50px;max-width"
    ":60px\"></div></div><div style=\"clear:both\"></div><div id=pc20 style=\"width:200px;\"><div id=c20 style=\"aspect-r"
    "atio:2;width:100px;max-height:30px\"></div></div><div style=\"clear:both\"></div><div id=pc21 style=\"width:200px;"
    "\"><div id=c21 style=\"aspect-ratio:2\"><div style=\"margin-bottom:30px;height:10px\"></div></div></div><div style="
    "\"clear:both\"></div><div id=pc23 style=\"width:200px;\"><div id=c23 style=\"aspect-ratio:4/1\"><div style=\"height:1"
    "00px\"></div><div id=c23c style=\"height:50%\"></div></div></div><div style=\"clear:both\"></div><div id=pc24 style"
    "=\"width:200px;\"><div id=c24 style=\"aspect-ratio:2;width:100px;min-height:150px\"></div></div><div style=\"clear:"
    "both\"></div><div id=pc26 style=\"width:200px;\"><div id=c26 style=\"aspect-ratio:2;display:flex\"></div></div><div"
    " style=\"clear:both\"></div><div id=pc27 style=\"width:200px;\"><div id=c27 style=\"aspect-ratio:2;display:grid\"></"
    "div></div><div style=\"clear:both\"></div><div id=pc32 style=\"width:200px;\"><div id=c32 style=\"aspect-ratio:2;di"
    "splay:inline-block;vertical-align:top\"></div></div><div style=\"clear:both\"></div><div id=pc33 style=\"width:200"
    "px;\"><div id=c33 style=\"aspect-ratio:2;float:left;min-height:40px\"></div></div><div style=\"clear:both\"></div><"
    "div id=pc34 style=\"width:200px;\"><div id=c34 style=\"aspect-ratio:2;min-width:300px\"></div></div><div style=\"cl"
    "ear:both\"></div><div id=pc35 style=\"width:200px;\"><div id=c35 style=\"aspect-ratio:2;max-width:60px;min-height:"
    "50px\"></div></div><div style=\"clear:both\"></div><div id=pc36 style=\"width:200px;\"><div id=c36 style=\"aspect-ra"
    "tio:2;margin:0 20px\"></div></div><div style=\"clear:both\"></div><div id=pc37 style=\"width:200px;\"><div id=c37 s"
    "tyle=\"aspect-ratio:2;height:50px;margin-left:10px\"></div></div><div style=\"clear:both\"></div><div id=pc38 styl"
    "e=\"width:200px;\"><div id=c38 style=\"aspect-ratio:1/2;max-height:150px\"><div style=\"height:100px\"></div><div st"
    "yle=\"height:100px\"></div></div></div><div style=\"clear:both\"></div><div id=pc39 style=\"width:200px;height:300p"
    "x\"><div id=c39 style=\"aspect-ratio:2;height:50%;padding:5px\"></div></div><div style=\"clear:both\"></div><div id"
    "=pc40 style=\"width:200px;\"><div id=c40 style=\"aspect-ratio:2;overflow:hidden;height:50px\"><div style=\"width:15"
    "0px;height:5px\"></div></div></div><div style=\"clear:both\"></div><script>var k = document.getElementById('k'); "
    "k.style.aspectRatio = localStorage.getItem('ar') === 'w' ? '2' : '4 / 1'; var kh = k.getBoundingClientRect().h"
    "eight; fetch('/api/aspectratiofork?r=' + (kh === 100 ? 'W' : kh === 50 ? 'A' : 'BAD')); var o = []; ['b1', 'b2"
    "', 'b3', 'b4', 'b5', 'b6', 'b7', 'b8', 'b9', 'b10', 'b11', 'b12', 'b13', 'b14', 'b15', 'b16', 'b17', 'b18', 'b"
    "19', 'b20', 'b21', 'b22', 'c1', 'c2', 'c3', 'c4', 'c5', 'c6', 'c7', 'c17', 'c18', 'c19', 'c20', 'c21', 'c23', "
    "'c24', 'c26', 'c27', 'c32', 'c33', 'c34', 'c35', 'c36', 'c37', 'c38', 'c39', 'c40', 'b10c', 'c3c', 'c23c'].for"
    "Each(function (i) { var e = document.getElementById(i), r = e.getBoundingClientRect(), p = e.parentNode.getBou"
    "ndingClientRect(); o.push(i + '=' + r.width + 'x' + r.height + '@' + (r.left - p.left) + ',' + (r.top - p.top)"
    "); }); o.push(document.getElementById('pc21').getBoundingClientRect().height); o.push(getComputedStyle(documen"
    "t.getElementById('c23')).height + ';' + getComputedStyle(document.getElementById('c4')).width + ';' + getCompu"
    "tedStyle(document.getElementById('c4')).minWidth + ';' + getComputedStyle(document.getElementById('b2')).aspec"
    "tRatio + ';' + getComputedStyle(document.getElementById('b4')).aspectRatio + ';' + getComputedStyle(document.g"
    "etElementById('b15')).aspectRatio); o.push(['2', 'auto 1/2', '1 / 2 auto', '-1', '1/-2', 'auto auto', '0', 'ca"
    "lc(1/2)', '2px'].map(function (v) { return CSS.supports('aspect-ratio', v) ? 1 : 0; }).join('') + ';' + ('aspe"
    "ctRatio' in k.style)); var ov = o.join('|'); fetch('/api/aspectratio?v=' + (ov === 'b1=200x100@0,0|b2=200x115@"
    "0,0|b3=200x100@0,0|b4=200x115@0,0|b5=200x100@0,0|b6=200x50@0,0|b7=200x50@0,0|b8=60x30@0,0|b9=200x100@0,0|b10=2"
    "00x100@0,0|b11=100x50@0,0|b12=60x30@0,0|b13=60x30@0,0|b14=300x150@0,0|b15=200x400@0,0|b16=100x50@0,0|b17=60x30"
    "@0,0|b18=150x50@0,0|b19=200x50@0,0|b20=200x100@0,0|b21=300x150@0,0|b22=200x100@0,0|c1=100x50@0,0|c2=100x50@0,0"
    "|c3=60x31@0,0|c4=150x100@0,0|c5=100x100@0,0|c6=100x100@0,0|c7=200x60@0,0|c17=120x70@0,0|c18=100x50@0,0|c19=60x"
    "50@0,0|c20=100x30@0,0|c21=200x100@0,0|c23=200x125@0,0|c24=100x150@0,0|c26=200x100@0,0|c27=200x100@0,0|c32=0x0@"
    "0,0|c33=80x40@0,0|c34=300x150@0,0|c35=60x50@0,0|c36=160x80@20,0|c37=100x50@10,0|c38=75x150@0,0|c39=310x160@0,0"
    "|c40=100x50@0,0|b10c=200x50@0,0|c3c=60x15@0,16|c23c=200x25@0,100|100|125px;150px;0px;2 / 1;auto 2 / 1;0.5 / 1|"
    "111000110;true' ? 'ASPECTRATIOOK' : 'ASPECTRATIOBAD:' + encodeURIComponent(ov)));</script><!--items--><style>."
    "w{position:absolute;top:0;left:0;width:200px;overflow:hidden;visibility:hidden}</style><div class=w><div id=pf"
    "1 style=\"width:200px;display:flex;\"><div id=f1 style=\"aspect-ratio:2;width:100px\"></div></div></div><div class"
    "=w><div id=pf2 style=\"width:200px;display:flex;\"><div id=f2 style=\"aspect-ratio:2;flex:1\"></div></div></div><d"
    "iv class=w><div id=pf3 style=\"width:200px;display:flex;height:50px\"><div id=f3 style=\"aspect-ratio:2\"></div></"
    "div></div><div class=w><div id=pf4 style=\"width:200px;display:flex;flex-direction:column\"><div id=f4 style=\"as"
    "pect-ratio:2\"></div></div></div><div class=w><div id=pf5 style=\"width:200px;display:flex;flex-direction:column"
    ";height:60px\"><div id=f5 style=\"aspect-ratio:2\"></div></div></div><div class=w><div id=pf6 style=\"width:200px;"
    "display:flex;flex-direction:column;height:60px\"><div id=f6 style=\"aspect-ratio:2;min-height:0\"></div></div></d"
    "iv><div class=w><div id=pf7 style=\"width:200px;display:flex;\"><div id=f7 style=\"aspect-ratio:1;height:80px\"></"
    "div></div></div><div class=w><div id=pf8 style=\"width:200px;display:flex;\"><div id=f8 style=\"aspect-ratio:1;he"
    "ight:80px\"><div style=\"width:100px;height:5px\"></div></div></div></div><div class=w><div id=pf9 style=\"width:2"
    "00px;display:flex;align-items:center\"><div id=f9 style=\"aspect-ratio:1;height:80px\"></div></div></div><div cla"
    "ss=w><div id=pf10 style=\"width:200px;display:flex;align-items:flex-start\"><div id=f10 style=\"aspect-ratio:2\"><"
    "div style=\"width:60px;height:5px\"></div></div></div></div><div class=w><div id=pf11 style=\"width:200px;display"
    ":flex;\"><div id=f11 style=\"aspect-ratio:2\"><div style=\"width:60px;height:5px\"></div></div><div style=\"width:20"
    "px;height:50px\"></div></div></div><div class=w><div id=pf12 style=\"width:200px;display:flex;align-items:flex-s"
    "tart\"><div id=f12 style=\"aspect-ratio:2;min-height:40px\"></div></div></div><div class=w><div id=pf13 style=\"wi"
    "dth:200px;display:flex;align-items:flex-start\"><div id=f13 style=\"aspect-ratio:2;max-height:20px\"><div style=\""
    "width:60px;height:5px\"></div></div></div></div><div class=w><div id=pf14 style=\"width:200px;display:flex;align"
    "-items:flex-start\"><div id=f14 style=\"aspect-ratio:2;width:100px;max-height:30px\"></div></div></div><div class"
    "=w><div id=pf15 style=\"width:200px;display:flex;\"><div id=f15 style=\"aspect-ratio:2;width:50%\"></div></div></d"
    "iv><div class=w><div id=pf16 style=\"width:200px;display:flex;gap:10px\"><div id=f16 style=\"aspect-ratio:1;flex:"
    "1\"></div><div id=f16b style=\"aspect-ratio:1;flex:1\"></div></div></div><div class=w><div id=pf17 style=\"width:2"
    "00px;display:flex;flex-wrap:wrap\"><div id=f17 style=\"aspect-ratio:1;width:100px\"></div><div id=f17b style=\"asp"
    "ect-ratio:2;width:100px\"></div><div id=f17c style=\"aspect-ratio:1;width:60px\"></div></div></div><div class=w><"
    "div id=pf18 style=\"width:200px;display:flex;flex-direction:column;align-items:center\"><div id=f18 style=\"aspec"
    "t-ratio:2;width:100px\"></div></div></div><div class=w><div id=pf19 style=\"width:200px;display:flex;flex-direct"
    "ion:column;align-items:center\"><div id=f19 style=\"aspect-ratio:2;height:50px\"></div></div></div><div class=w><"
    "div id=pf20 style=\"width:200px;display:flex;flex-direction:column;align-items:center\"><div id=f20 style=\"aspec"
    "t-ratio:2\"><div style=\"width:60px;height:5px\"></div></div></div></div><div class=w><div id=pf21 style=\"width:2"
    "00px;display:flex;flex-direction:column;align-items:center;height:40px\"><div id=f21 style=\"aspect-ratio:2;heig"
    "ht:80px\"></div></div></div><div class=w><div id=pf21b style=\"width:200px;display:flex;flex-direction:column;al"
    "ign-items:center;height:40px\"><div id=f21b style=\"aspect-ratio:2;height:80px;min-height:0\"></div></div></div><"
    "div class=w><div id=pf22 style=\"width:200px;display:flex;flex-direction:column;height:300px\"><div id=f22 style"
    "=\"aspect-ratio:2;flex:1\"></div></div></div><div class=w><div id=pf23 style=\"width:200px;display:flex;flex-dire"
    "ction:column;height:100px;align-items:flex-start\"><div id=f23 style=\"aspect-ratio:2;flex:1\"><div style=\"width:"
    "30px;height:5px\"></div></div></div></div><div class=w><div id=pf24 style=\"width:200px;display:flex;\"><div id=f"
    "24 style=\"aspect-ratio:2;width:100px;padding:10px\"></div></div></div><div class=w><div id=pf25 style=\"width:20"
    "0px;display:flex;align-items:flex-start\"><div id=f25 style=\"aspect-ratio:2;width:100px;padding:10px;box-sizing"
    ":border-box\"></div><div id=f25b style=\"aspect-ratio:auto 2;width:100px;padding:10px;box-sizing:border-box\"></d"
    "iv></div></div><div class=w><div id=pf26 style=\"width:200px;display:flex;min-height:50px\"><div id=f26 style=\"a"
    "spect-ratio:2\"></div></div></div><div class=w><div id=pf27 style=\"width:200px;display:flex;\"><div id=f27 style"
    "=\"aspect-ratio:2;flex:1\"><div id=f27c style=\"height:50%\"></div></div></div></div><div class=w><div id=pf28 sty"
    "le=\"width:200px;display:flex;height:50px\"><div id=f28 style=\"aspect-ratio:2\"><div id=f28c style=\"height:50%\"><"
    "/div></div></div></div><div class=w><div id=pf29 style=\"width:200px;display:flex;flex-direction:column\"><div i"
    "d=f29 style=\"aspect-ratio:2\"><div id=f29c style=\"height:50%\"></div></div></div></div><div class=w><div id=pf30"
    " style=\"width:200px;display:flex;aspect-ratio:2\"><div id=f30 style=\"aspect-ratio:1\"></div></div></div><div cla"
    "ss=w><div id=pf31 style=\"width:200px;display:inline-flex;width:auto;vertical-align:top\"><div id=f31 style=\"asp"
    "ect-ratio:2;height:50px\"></div></div></div><div class=w><div id=pf32 style=\"width:200px;display:flex;float:lef"
    "t;width:auto\"><div id=f32 style=\"aspect-ratio:2\"><div style=\"width:60px;height:5px\"></div></div></div></div><d"
    "iv class=w><div id=pf33 style=\"width:200px;display:inline-flex;width:auto;flex-direction:column;vertical-align"
    ":top\"><div id=f33 style=\"aspect-ratio:2;height:50px\"></div></div></div><div class=w><div id=pf34 style=\"width:"
    "200px;display:inline-flex;width:auto;height:50px;vertical-align:top\"><div id=f34 style=\"aspect-ratio:2\"></div>"
    "</div></div><div class=w><div id=pf35 style=\"width:200px;display:flex;\"><div id=f35 style=\"aspect-ratio:1;heig"
    "ht:80px;overflow:hidden\"><div style=\"width:100px;height:5px\"></div></div></div></div><div class=w><div id=pf36"
    " style=\"width:200px;display:flex;\"><div id=f36 style=\"aspect-ratio:4/1;flex:1\"><div style=\"width:20px;height:1"
    "00px\"></div></div></div></div><div class=w><div id=pf37 style=\"width:200px;display:flex;\"><div id=f37 style=\"a"
    "spect-ratio:4/1;flex:1;overflow:hidden\"><div style=\"width:20px;height:100px\"></div></div></div></div><div clas"
    "s=w><div id=pf37b style=\"width:200px;display:flex;\"><div id=f37b style=\"aspect-ratio:4/1;flex:1;min-height:0\">"
    "<div style=\"width:20px;height:100px\"></div></div></div></div><div class=w><div id=pf38 style=\"width:200px;disp"
    "lay:flex;\"><div id=f38 style=\"aspect-ratio:2;flex:0 0 0px\"><div style=\"width:20px;height:5px\"></div></div></di"
    "v></div><div class=w><div id=pf39 style=\"width:200px;display:flex;\"><div id=f39 style=\"aspect-ratio:1;flex:0 0"
    " 50%\"></div></div></div><div class=w><div id=pf40 style=\"width:200px;display:flex;height:80px\"><div id=f40 sty"
    "le=\"aspect-ratio:1;height:100%\"></div></div></div><div class=w><div id=pf41 style=\"width:200px;display:flex;\">"
    "<div id=f41 style=\"aspect-ratio:1;height:100%\"><div style=\"width:30px;height:5px\"></div></div></div></div><div"
    " class=w><div id=pf42 style=\"width:200px;display:flex;flex-direction:column\"><div id=f42 style=\"aspect-ratio:2"
    ";max-width:80px\"></div></div></div><div class=w><div id=pf43 style=\"width:200px;display:flex;flex-direction:co"
    "lumn\"><div id=f43 style=\"aspect-ratio:2;min-height:150px\"></div></div></div><div class=w><div id=pf44 style=\"w"
    "idth:200px;display:flex;flex-direction:column\"><div id=f44 style=\"aspect-ratio:2\"><div style=\"width:20px;heigh"
    "t:150px\"></div></div></div></div><div class=w><div id=pf45 style=\"width:200px;display:flex;flex-direction:colu"
    "mn\"><div id=f45 style=\"aspect-ratio:2;margin:0 10px\"></div></div></div><div class=w><div id=pf47 style=\"width:"
    "200px;display:flex;flex-flow:column wrap;height:100px\"><div id=f47 style=\"aspect-ratio:1;width:80px\"></div><di"
    "v id=f47b style=\"aspect-ratio:1;width:60px\"></div></div></div><div class=w><div id=pf47s style=\"width:200px;di"
    "splay:flex;flex-flow:column wrap;height:100px\"><div id=f47s style=\"aspect-ratio:1\"><div style=\"width:60px;heig"
    "ht:5px\"></div></div><div id=f47t style=\"aspect-ratio:1;height:70px\"></div></div></div><div class=w><div id=pf4"
    "8 style=\"width:200px;display:flex;\"><div id=f48 style=\"aspect-ratio:1;height:80px;width:max-content\"></div></d"
    "iv></div><div class=w><div id=pf49 style=\"width:200px;display:flex;float:left;width:auto;flex-direction:column"
    "\"><div id=f49 style=\"aspect-ratio:2\"><div style=\"width:60px;height:5px\"></div></div></div></div><div class=w><"
    "div id=pf50 style=\"width:200px;display:flex;\"><div id=f50 style=\"aspect-ratio:1;width:150px\"></div><div id=f50"
    "b style=\"aspect-ratio:1;width:150px\"></div></div></div><div class=w><div id=pf51 style=\"width:200px;display:fl"
    "ex;\"><div id=f51 style=\"aspect-ratio:1;height:150px\"></div><div id=f51b style=\"aspect-ratio:1;height:150px\"></"
    "div></div></div><div class=w><div id=pf52 style=\"width:200px;display:flex;flex-direction:column;height:100px;a"
    "lign-items:center\"><div id=f52 style=\"aspect-ratio:1;height:80px\"></div><div id=f52b style=\"aspect-ratio:1;hei"
    "ght:80px\"></div></div></div><div class=w><div id=pf53 style=\"width:200px;display:flex;align-items:baseline\"><d"
    "iv id=f53 style=\"aspect-ratio:2;width:60px\"></div><div id=f53b style=\"aspect-ratio:1;width:60px\"></div></div><"
    "/div><div class=w><div id=pf55 style=\"width:200px;display:flex;\"><div id=f55 style=\"aspect-ratio:16/9;flex:1;m"
    "ax-height:50px\"></div></div></div><div class=w><div id=pf56 style=\"width:200px;display:flex;flex-direction:col"
    "umn\"><div id=f56 style=\"aspect-ratio:1;flex:0 0 auto;width:50%\"></div></div></div><div class=w><div id=pf57 st"
    "yle=\"width:200px;display:flex;flex-direction:column;height:300px\"><div id=f57 style=\"aspect-ratio:2;flex:1 0 a"
    "uto\"><div id=f57c style=\"height:50%\"></div></div></div></div><div class=w><div id=pf58 style=\"width:200px;disp"
    "lay:flex;align-items:flex-start\"><div id=f58 style=\"aspect-ratio:1;min-width:0;height:50px\"><div style=\"width:"
    "80px;height:5px\"></div></div></div></div><div class=w><div id=pf59 style=\"width:200px;display:flex;height:100p"
    "x;align-items:center\"><div id=f59 style=\"aspect-ratio:1;height:100%\"></div><div style=\"width:20px;height:20px\""
    "></div></div></div><div class=w><div id=pf60 style=\"width:200px;display:flex;flex-direction:column;height:200p"
    "x\"><div id=f60 style=\"aspect-ratio:1;min-height:0;flex:0 1 auto\"><div style=\"width:20px;height:20px\"></div></d"
    "iv><div style=\"width:20px;height:50px\"></div></div></div><div class=w><div id=pf61 style=\"width:200px;display:"
    "flex;height:50px\"><div id=f61 style=\"aspect-ratio:2;max-height:30px\"></div></div></div><div class=w><div id=pf"
    "62 style=\"width:200px;display:flex;height:50px\"><div id=f62 style=\"aspect-ratio:2;margin:5px 0\"></div></div></"
    "div><div class=w><div id=pf63 style=\"width:200px;display:flex;height:50px\"><div id=f63 style=\"aspect-ratio:2;m"
    "argin:auto 0\"></div></div></div><div class=w><div id=pf64 style=\"width:200px;display:flex;height:50px\"><div id"
    "=f64 style=\"aspect-ratio:2;padding:5px\"></div></div></div><div class=w><div id=pf65 style=\"width:200px;display"
    ":flex;height:50px;flex-wrap:wrap\"><div id=f65 style=\"aspect-ratio:2\"><div style=\"width:20px;height:5px\"></div>"
    "</div></div></div><div class=w><div id=pf66 style=\"width:200px;display:flex;\"><div id=f66 style=\"aspect-ratio:"
    "1;flex:0 0 40px\"></div><div style=\"width:20px;height:60px\"></div></div></div><div class=w><div id=pf67 style=\""
    "width:200px;display:flex;flex-direction:column\"><div id=f67 style=\"aspect-ratio:2;flex:1\"><div style=\"width:20"
    "px;height:10px\"></div></div></div></div><div class=w><div id=pf68 style=\"width:200px;display:flex;flex-directi"
    "on:column\"><div id=f68 style=\"aspect-ratio:2;overflow:hidden\"><div style=\"width:20px;height:150px\"></div></div"
    "></div></div><div class=w><div id=pf69 style=\"width:200px;display:flex;flex-direction:column\"><div id=f69 styl"
    "e=\"aspect-ratio:2;align-self:flex-start;min-width:50px\"></div></div></div><div class=w><div id=pf70 style=\"wid"
    "th:200px;display:flex;width:auto;float:left\"><div id=f70 style=\"aspect-ratio:1;height:50%\"><div style=\"width:2"
    "0px;height:20px\"></div></div></div></div><div class=w><div id=pf71 style=\"width:200px;display:flex;width:auto;"
    "float:left;height:60px\"><div id=f71 style=\"aspect-ratio:1;height:50%\"></div></div></div><div class=w><div id=p"
    "f72 style=\"width:200px;display:flex;width:auto;float:left\"><div id=f72 style=\"aspect-ratio:2;max-height:20px\">"
    "<div style=\"width:60px;height:5px\"></div></div></div></div><div class=w><div id=pf73 style=\"width:200px;displa"
    "y:flex;width:auto;float:left\"><div id=f73 style=\"aspect-ratio:2;min-height:40px\"><div style=\"width:60px;height"
    ":5px\"></div></div></div></div><div class=w><div id=pf74 style=\"width:200px;display:flex;width:auto;float:left;"
    "flex-direction:column\"><div id=f74 style=\"aspect-ratio:2;min-height:40px\"><div style=\"width:60px;height:5px\"><"
    "/div></div></div></div><div class=w><div id=pf75 style=\"width:200px;display:inline-flex;width:auto;height:50px"
    ";vertical-align:top;flex-direction:column\"><div id=f75 style=\"aspect-ratio:2;flex:1\"></div></div></div><div cl"
    "ass=w><div id=pf76 style=\"width:200px;display:flex;flex-direction:column\"><div id=f76 style=\"aspect-ratio:2;fl"
    "ex:0 0 40px\"></div></div></div><div class=w><div id=pf77 style=\"width:200px;display:flex;flex-direction:column"
    ";align-items:flex-start\"><div id=f77 style=\"aspect-ratio:4/1\"><div style=\"width:20px;height:100px\"></div></div"
    "></div></div><div class=w><div id=pf78 style=\"width:200px;display:flex;height:60px\"><div id=f78 style=\"display"
    ":flex\"><div id=f78c style=\"aspect-ratio:1\"></div></div></div></div><div class=w><div id=pf79 style=\"width:200p"
    "x;display:flex;flex-direction:column;height:100px;align-items:center;gap:10px\"><div id=f79 style=\"aspect-ratio"
    ":1;flex:1\"></div><div id=f79b style=\"aspect-ratio:1;flex:1\"></div></div></div><div class=w><div id=pf80 style="
    "\"width:200px;display:flex;flex-direction:column;height:80px;align-items:flex-start\"><div id=f80 style=\"aspect-"
    "ratio:2;flex-grow:1\"><div style=\"width:30px;height:5px\"></div></div></div></div><div class=w><div id=pf81 styl"
    "e=\"width:200px;display:flex;aspect-ratio:4/1\"><div id=f81 style=\"aspect-ratio:1\"><div style=\"width:20px;height"
    ":70px\"></div></div></div></div><div class=w><div id=pf82 style=\"width:200px;display:flex;\"><div id=f82 style=\""
    "aspect-ratio:1;height:80px;max-width:50px\"></div></div></div><div class=w><div id=pf83 style=\"width:200px;disp"
    "lay:flex;\"><div id=f83 style=\"aspect-ratio:1;height:80px;width:50%\"></div></div></div><div class=w><div id=pf8"
    "4 style=\"width:200px;display:flex;flex-direction:column;align-items:flex-start\"><div id=f84 style=\"aspect-rati"
    "o:1;height:80px;max-width:50px\"></div></div></div><div class=w><div id=pf85 style=\"width:200px;display:flex;wi"
    "dth:auto;float:left;flex-direction:column\"><div id=f85 style=\"aspect-ratio:2;width:60px;flex:none\"></div></div"
    "></div><div class=w><div id=pf86 style=\"width:200px;display:flex;height:50px\"><div id=f86 style=\"aspect-ratio:"
    "1\"><div style=\"width:80px;height:5px\"></div></div></div></div><div class=w><div id=pf87 style=\"width:200px;dis"
    "play:flex;height:50px\"><div id=f87 style=\"aspect-ratio:1;flex:1\"></div><div id=f87b style=\"aspect-ratio:1;flex"
    ":1\"></div></div></div><div class=w><div id=pf89 style=\"width:200px;display:flex;width:auto;float:left\"><div id"
    "=f89 style=\"aspect-ratio:auto 1;height:50px;padding:5%;box-sizing:border-box\"></div></div></div><div class=w><"
    "div id=pf90 style=\"width:200px;display:flex;flex-direction:column\"><div id=f90 style=\"aspect-ratio:2;min-heigh"
    "t:0\"><div style=\"width:20px;height:150px\"></div></div></div></div><div class=w><div id=pf91 style=\"width:200px"
    ";display:flex;flex-direction:column\"><div id=f91 style=\"aspect-ratio:2;max-height:60px\"><div style=\"width:20px"
    ";height:150px\"></div></div></div></div><div class=w><div id=pf92 style=\"width:200px;display:flex;flex-directio"
    "n:column;align-items:flex-start\"><div id=f92 style=\"aspect-ratio:1;height:80px\"><div style=\"width:100px;height"
    ":5px\"></div></div></div></div><div class=w><div id=pf93 style=\"width:200px;display:flex;flex-direction:column;"
    "align-items:flex-start;height:80px\"><div id=f93 style=\"aspect-ratio:1;flex:1\"><div style=\"width:100px;height:5"
    "px\"></div></div></div></div><div class=w><div id=pf94 style=\"width:200px;display:flex;flex-direction:column\"><"
    "div id=f94 style=\"aspect-ratio:1;min-width:120px;align-self:center\"><div style=\"width:20px;height:5px\"></div><"
    "/div></div></div><div class=w><div id=pf95 style=\"width:200px;display:flex;flex-wrap:wrap;gap:10px\"><div id=f9"
    "5 style=\"aspect-ratio:1;flex:0 0 calc(50% - 5px)\"></div><div id=f95b style=\"aspect-ratio:1;flex:0 0 calc(50% -"
    " 5px)\"></div><div id=f95c style=\"aspect-ratio:1;flex:0 0 calc(50% - 5px)\"></div></div></div><div class=w><div "
    "id=pf96 style=\"width:200px;display:flex;width:auto;float:left;height:60px\"><div id=f96 style=\"display:flex\"><d"
    "iv id=f96c style=\"aspect-ratio:1\"></div></div></div></div><div class=w><div id=pf97 style=\"width:200px;display"
    ":flex;aspect-ratio:4/1\"><div id=f97 style=\"\"><div style=\"width:20px;height:70px\"></div></div></div></div><div "
    "class=w><div id=pf98 style=\"width:200px;display:flex;aspect-ratio:4/1;align-items:flex-start\"><div id=f98 styl"
    "e=\"aspect-ratio:1;width:60px\"><div style=\"width:20px;height:70px\"></div></div></div></div><div class=w><div id"
    "=pf99 style=\"width:200px;display:flex;aspect-ratio:4/1;min-height:0\"><div id=f99 style=\"\"><div style=\"width:20"
    "px;height:70px\"></div></div></div></div><div class=w><div id=pf100 style=\"width:200px;display:flex;flex-direct"
    "ion:column;align-items:flex-start;height:80px\"><div id=f100 style=\"aspect-ratio:1;flex:1;min-height:0\"><div st"
    "yle=\"width:100px;height:5px\"></div></div></div></div><div class=w><div id=pf101 style=\"width:200px;display:fle"
    "x;flex-direction:column;align-items:flex-start;height:80px\"><div id=f101 style=\"aspect-ratio:1;height:100px;mi"
    "n-height:0\"><div style=\"width:100px;height:5px\"></div></div></div></div><script>(function(){var o=[];['f1', 'f"
    "2', 'f3', 'f4', 'f5', 'f6', 'f7', 'f8', 'f9', 'f10', 'f11', 'f12', 'f13', 'f14', 'f15', 'f16', 'f16b', 'f17', "
    "'f17b', 'f17c', 'f18', 'f19', 'f20', 'f21', 'f21b', 'f22', 'f23', 'f24', 'f25', 'f25b', 'f26', 'f27', 'f27c', "
    "'f28', 'f28c', 'f29', 'f29c', 'f30', 'f31', 'f32', 'f33', 'f34', 'f35', 'f36', 'f37', 'f37b', 'f38', 'f39', 'f"
    "40', 'f41', 'f42', 'f43', 'f44', 'f45', 'f47', 'f47b', 'f47s', 'f47t', 'f48', 'f49', 'f50', 'f50b', 'f51', 'f5"
    "1b', 'f52', 'f52b', 'f53', 'f53b', 'f55', 'f56', 'f57', 'f57c', 'f58', 'f59', 'f60', 'f61', 'f62', 'f63', 'f64"
    "', 'f65', 'f66', 'f67', 'f68', 'f69', 'f70', 'f71', 'f72', 'f73', 'f74', 'f75', 'f76', 'f77', 'f78', 'f78c', '"
    "f79', 'f79b', 'f80', 'f81', 'f82', 'f83', 'f84', 'f85', 'f86', 'f87', 'f87b', 'f89', 'f90', 'f91', 'f92', 'f93"
    "', 'f94', 'f95', 'f95b', 'f95c', 'f96', 'f96c', 'f97', 'f98', 'f99', 'f100', 'f101'].forEach(function(i){var e"
    "=document.getElementById(i),r=e.getBoundingClientRect(),w=e;while(w.className!='w')w=w.parentNode;var p=w.getB"
    "oundingClientRect();o.push(i+'='+r.width+'x'+r.height+'_'+(r.left-p.left)+'_'+(r.top-p.top));});['pf1', 'pf2',"
    " 'pf3', 'pf4', 'pf5', 'pf6', 'pf7', 'pf8', 'pf9', 'pf10', 'pf11', 'pf12', 'pf13', 'pf14', 'pf15', 'pf16', 'pf1"
    "7', 'pf18', 'pf19', 'pf20', 'pf21', 'pf21b', 'pf22', 'pf23', 'pf24', 'pf25', 'pf26', 'pf27', 'pf28', 'pf29', '"
    "pf30', 'pf31', 'pf32', 'pf33', 'pf34', 'pf35', 'pf36', 'pf37', 'pf37b', 'pf38', 'pf39', 'pf40', 'pf41', 'pf42'"
    ", 'pf43', 'pf44', 'pf45', 'pf47', 'pf47s', 'pf48', 'pf49', 'pf50', 'pf51', 'pf52', 'pf53', 'pf55', 'pf56', 'pf"
    "57', 'pf58', 'pf59', 'pf60', 'pf61', 'pf62', 'pf63', 'pf64', 'pf65', 'pf66', 'pf67', 'pf68', 'pf69', 'pf70', '"
    "pf71', 'pf72', 'pf73', 'pf74', 'pf75', 'pf76', 'pf77', 'pf78', 'pf79', 'pf80', 'pf81', 'pf82', 'pf83', 'pf84',"
    " 'pf85', 'pf86', 'pf87', 'pf89', 'pf90', 'pf91', 'pf92', 'pf93', 'pf94', 'pf95', 'pf96', 'pf97', 'pf98', 'pf99"
    "', 'pf100', 'pf101'].forEach(function(i){var r=document.getElementById(i).getBoundingClientRect();o.push(i+'='"
    "+r.width+'x'+r.height);});fetch('/api/aspectratioflex?'+o.join('&'));})();</script><div class=w><div id=pg1 st"
    "yle=\"width:200px;display:grid;\"><div id=g1 style=\"aspect-ratio:2\"></div></div></div><div class=w><div id=pg2 s"
    "tyle=\"width:200px;display:grid;grid-template-columns:1fr 1fr\"><div id=g2 style=\"aspect-ratio:1\"></div><div id="
    "g2b style=\"aspect-ratio:1\"></div></div></div><div class=w><div id=pg3 style=\"width:200px;display:grid;grid-tem"
    "plate-columns:1fr 1fr;gap:10px\"><div id=g3 style=\"aspect-ratio:1\"></div><div id=g3b style=\"aspect-ratio:1\"></d"
    "iv><div id=g3c style=\"\"></div></div></div><div class=w><div id=pg4 style=\"width:200px;display:grid;align-items"
    ":stretch\"><div id=g4 style=\"aspect-ratio:2\"></div></div></div><div class=w><div id=pg5 style=\"width:200px;disp"
    "lay:grid;justify-items:stretch\"><div id=g5 style=\"aspect-ratio:2\"></div></div></div><div class=w><div id=pg6 s"
    "tyle=\"width:200px;display:grid;grid-template-rows:60px\"><div id=g6 style=\"aspect-ratio:2\"></div></div></div><d"
    "iv class=w><div id=pg7 style=\"width:200px;display:grid;grid-template-rows:60px;align-items:stretch\"><div id=g7"
    " style=\"aspect-ratio:2\"></div></div></div><div class=w><div id=pg8 style=\"width:200px;display:grid;grid-templa"
    "te-rows:60px;place-items:stretch\"><div id=g8 style=\"aspect-ratio:2\"></div></div></div><div class=w><div id=pg9"
    " style=\"width:200px;display:grid;justify-items:start\"><div id=g9 style=\"aspect-ratio:2\"><div style=\"width:60px"
    ";height:5px\"></div></div></div></div><div class=w><div id=pg10 style=\"width:200px;display:grid;place-items:cen"
    "ter\"><div id=g10 style=\"aspect-ratio:2\"><div style=\"width:60px;height:5px\"></div></div></div></div><div class="
    "w><div id=pg11 style=\"width:200px;display:grid;place-items:center;height:100px\"><div id=g11 style=\"aspect-rati"
    "o:2;width:80px\"></div></div></div><div class=w><div id=pg12 style=\"width:200px;display:grid;\"><div id=g12 styl"
    "e=\"aspect-ratio:2;height:40px\"></div></div></div><div class=w><div id=pg13 style=\"width:200px;display:grid;\"><"
    "div id=g13 style=\"aspect-ratio:2;height:40px;justify-self:stretch\"></div></div></div><div class=w><div id=pg14"
    " style=\"width:200px;display:grid;grid-template-columns:auto auto;justify-content:start\"><div id=g14 style=\"asp"
    "ect-ratio:2;height:40px\"></div><div style=\"width:20px;height:20px\"></div></div></div><div class=w><div id=pg15"
    " style=\"width:200px;display:grid;grid-template-columns:auto 1fr\"><div id=g15 style=\"aspect-ratio:1;height:40px"
    "\"></div><div id=g15b style=\"height:10px\"></div></div></div><div class=w><div id=pg17 style=\"width:200px;displa"
    "y:grid;\"><div id=g17 style=\"aspect-ratio:4/1;overflow:hidden\"><div style=\"width:20px;height:100px\"></div></div"
    "></div></div><div class=w><div id=pg18 style=\"width:200px;display:grid;\"><div id=g18 style=\"aspect-ratio:4/1;m"
    "in-height:0\"><div style=\"width:20px;height:100px\"></div></div></div></div><div class=w><div id=pg19 style=\"wid"
    "th:200px;display:grid;\"><div id=g19 style=\"aspect-ratio:2;max-height:30px\"></div></div></div><div class=w><div"
    " id=pg20 style=\"width:200px;display:grid;\"><div id=g20 style=\"aspect-ratio:2;min-height:150px\"></div></div></d"
    "iv><div class=w><div id=pg21 style=\"width:200px;display:grid;grid-template-columns:100px\"><div id=g21 style=\"a"
    "spect-ratio:2;min-height:80px\"></div></div></div><div class=w><div id=pg24 style=\"width:200px;display:grid;\"><"
    "div id=g24 style=\"aspect-ratio:2;padding:10px\"></div></div></div><div class=w><div id=pg25 style=\"width:200px;"
    "display:grid;\"><div id=g25 style=\"aspect-ratio:2;padding:10px;box-sizing:border-box\"></div><div id=g25b style="
    "\"aspect-ratio:auto 2;padding:10px;box-sizing:border-box\"></div></div></div><div class=w><div id=pg26 style=\"wi"
    "dth:200px;display:grid;\"><div id=g26 style=\"aspect-ratio:2;margin:0 auto\"><div style=\"width:60px;height:5px\"><"
    "/div></div></div></div><div class=w><div id=pg27 style=\"width:200px;display:grid;grid-template-rows:60px\"><div"
    " id=g27 style=\"aspect-ratio:2;margin:auto 0\"></div></div></div><div class=w><div id=pg28 style=\"width:200px;di"
    "splay:grid;grid-template-columns:repeat(2,1fr)\"><div id=g28 style=\"aspect-ratio:2;grid-column:span 2\"></div><d"
    "iv id=g28b style=\"aspect-ratio:1\"></div></div></div><div class=w><div id=pg29 style=\"width:200px;display:grid;"
    "grid-template-columns:repeat(2,1fr);grid-auto-rows:50px\"><div id=g29 style=\"aspect-ratio:1\"></div><div id=g29b"
    " style=\"aspect-ratio:1;grid-row:span 2\"></div></div></div><div class=w><div id=pg30 style=\"width:200px;display"
    ":grid;height:100px\"><div id=g30 style=\"aspect-ratio:1\"></div></div></div><div class=w><div id=pg31 style=\"widt"
    "h:200px;display:grid;height:100px;align-items:stretch\"><div id=g31 style=\"aspect-ratio:1\"></div></div></div><d"
    "iv class=w><div id=pg32 style=\"width:200px;display:grid;float:left;width:auto\"><div id=g32 style=\"aspect-ratio"
    ":2\"><div style=\"width:60px;height:5px\"></div></div></div></div><div class=w><div id=pg33 style=\"width:200px;di"
    "splay:grid;float:left;width:auto\"><div id=g33 style=\"aspect-ratio:2;height:50px\"></div></div></div><div class="
    "w><div id=pg34 style=\"width:200px;display:grid;\"><div id=g34 style=\"aspect-ratio:1;width:50%\"></div></div></di"
    "v><div class=w><div id=pg35 style=\"width:200px;display:grid;grid-template-columns:100px 100px\"><div id=g35 sty"
    "le=\"aspect-ratio:1;height:100%\"></div><div id=g35b style=\"height:60px\"></div></div></div><div class=w><div id="
    "pg36 style=\"width:200px;display:grid;aspect-ratio:2;grid-template-columns:1fr 1fr\"><div id=g36 style=\"\"></div>"
    "<div id=g36b style=\"aspect-ratio:1;align-self:end;width:40px\"></div></div></div><div class=w><div id=pg37 styl"
    "e=\"width:200px;display:grid;grid-template-columns:minmax(0,1fr) auto\"><div id=g37 style=\"aspect-ratio:2\"></div"
    "><div id=g37b style=\"aspect-ratio:1;height:50px\"></div></div></div><div class=w><div id=pg38 style=\"width:200p"
    "x;display:grid;grid-template-columns:1fr auto\"><div id=g38 style=\"aspect-ratio:2\"><div style=\"width:20px;heigh"
    "t:5px\"></div></div><div id=g38b style=\"aspect-ratio:1;height:50px\"><div style=\"width:70px;height:5px\"></div></"
    "div></div></div><div class=w><div id=pg39 style=\"width:200px;display:grid;\"><div id=g39 style=\"aspect-ratio:2;"
    "max-width:80px\"></div></div></div><div class=w><div id=pg40 style=\"width:200px;display:grid;width:210px;grid-t"
    "emplate-columns:repeat(auto-fill,minmax(60px,1fr))\"><div id=g40 style=\"aspect-ratio:1;overflow:auto\"></div><di"
    "v id=g40b style=\"aspect-ratio:1;overflow:auto\"></div><div id=g40c style=\"aspect-ratio:1;overflow:auto\"></div><"
    "div id=g40d style=\"aspect-ratio:1;overflow:auto\"></div></div></div><div class=w><div id=pg41 style=\"width:200p"
    "x;display:grid;\"><div id=g41 style=\"aspect-ratio:2;display:flex\"><div id=g41c style=\"aspect-ratio:1\"></div></d"
    "iv></div></div><div class=w><div id=pg42 style=\"width:200px;display:grid;grid-template-columns:1fr 1fr\"><div i"
    "d=g42 style=\"aspect-ratio:2;display:grid\"><div id=g42c style=\"\"></div></div><div id=g42b style=\"height:10px\"><"
    "/div></div></div><div class=w><div id=pg43 style=\"width:200px;display:grid;justify-items:center\"><div id=g43 s"
    "tyle=\"aspect-ratio:2;max-height:30px\"><div style=\"width:100px;height:5px\"></div></div></div></div><div class=w"
    "><div id=pg44 style=\"width:200px;display:grid;justify-items:center\"><div id=g44 style=\"aspect-ratio:2;min-heig"
    "ht:30px\"><div style=\"width:10px;height:5px\"></div></div></div></div><div class=w><div id=pg46 style=\"width:200"
    "px;display:grid;align-items:end;grid-template-columns:1fr 1fr\"><div id=g46 style=\"aspect-ratio:2\"></div><div i"
    "d=g46b style=\"height:80px\"></div></div></div><div class=w><div id=pg47 style=\"width:200px;display:grid;grid-te"
    "mplate-rows:80px;justify-items:start\"><div id=g47 style=\"aspect-ratio:2;align-self:stretch\"></div></div></div>"
    "<div class=w><div id=pg48 style=\"width:200px;display:grid;grid-template-rows:80px;justify-items:start\"><div id"
    "=g48 style=\"aspect-ratio:1;align-self:stretch\"><div style=\"width:100px;height:5px\"></div></div></div></div><di"
    "v class=w><div id=pg49 style=\"width:200px;display:grid;grid-template-rows:80px;justify-items:start\"><div id=g4"
    "9 style=\"aspect-ratio:1;align-self:stretch;max-height:50px\"></div></div></div><div class=w><div id=pg51 style="
    "\"width:200px;display:grid;justify-items:start\"><div id=g51 style=\"aspect-ratio:1;height:40px\"><div style=\"widt"
    "h:100px;height:5px\"></div></div></div></div><div class=w><div id=pg52 style=\"width:200px;display:grid;grid-tem"
    "plate-columns:50px\"><div id=g52 style=\"aspect-ratio:1;height:80px\"></div></div></div><div class=w><div id=pg53"
    " style=\"width:200px;display:grid;aspect-ratio:2;grid-template-rows:1fr 1fr\"><div id=g53 style=\"height:150px\"><"
    "/div><div id=g53b style=\"\"></div></div></div><div class=w><div id=pg54 style=\"width:200px;display:grid;aspect-"
    "ratio:2;align-content:end\"><div id=g54 style=\"height:20px\"></div><div id=g54b style=\"height:10px\"></div></div>"
    "</div><div class=w><div id=pg55 style=\"width:200px;display:grid;aspect-ratio:2\"><div id=g55 style=\"\"></div><di"
    "v id=g55b style=\"\"></div></div></div><div class=w><div id=pg56 style=\"width:200px;display:grid;aspect-ratio:2;"
    "grid-template-rows:50% 25%\"><div id=g56 style=\"\"></div><div id=g56b style=\"\"></div></div></div><div class=w><d"
    "iv id=pg57 style=\"width:200px;display:grid;aspect-ratio:2;grid-template-rows:repeat(auto-fill,20px);grid-auto-"
    "rows:7px;grid-auto-flow:column\"><div id=g57 style=\"grid-row:5\"></div><div id=g57b style=\"grid-row:6\"></div></d"
    "iv></div><script>(function(){var o=[];['g1', 'g2', 'g2b', 'g3', 'g3b', 'g3c', 'g4', 'g5', 'g6', 'g7', 'g8', 'g"
    "9', 'g10', 'g11', 'g12', 'g13', 'g14', 'g15', 'g15b', 'g17', 'g18', 'g19', 'g20', 'g21', 'g24', 'g25', 'g25b',"
    " 'g26', 'g27', 'g28', 'g28b', 'g29', 'g29b', 'g30', 'g31', 'g32', 'g33', 'g34', 'g35', 'g35b', 'g36', 'g36b', "
    "'g37', 'g37b', 'g38', 'g38b', 'g39', 'g40', 'g40b', 'g40c', 'g40d', 'g41', 'g41c', 'g42', 'g42c', 'g42b', 'g43"
    "', 'g44', 'g46', 'g46b', 'g47', 'g48', 'g49', 'g51', 'g52', 'g53', 'g53b', 'g54', 'g54b', 'g55', 'g55b', 'g56'"
    ", 'g56b', 'g57', 'g57b'].forEach(function(i){var e=document.getElementById(i),r=e.getBoundingClientRect(),w=e;"
    "while(w.className!='w')w=w.parentNode;var p=w.getBoundingClientRect();o.push(i+'='+r.width+'x'+r.height+'_'+(r"
    ".left-p.left)+'_'+(r.top-p.top));});['pg1', 'pg2', 'pg3', 'pg4', 'pg5', 'pg6', 'pg7', 'pg8', 'pg9', 'pg10', 'p"
    "g11', 'pg12', 'pg13', 'pg14', 'pg15', 'pg17', 'pg18', 'pg19', 'pg20', 'pg21', 'pg24', 'pg25', 'pg26', 'pg27', "
    "'pg28', 'pg29', 'pg30', 'pg31', 'pg32', 'pg33', 'pg34', 'pg35', 'pg36', 'pg37', 'pg38', 'pg39', 'pg40', 'pg41'"
    ", 'pg42', 'pg43', 'pg44', 'pg46', 'pg47', 'pg48', 'pg49', 'pg51', 'pg52', 'pg53', 'pg54', 'pg55', 'pg56', 'pg5"
    "7'].forEach(function(i){var r=document.getElementById(i).getBoundingClientRect();o.push(i+'='+r.width+'x'+r.he"
    "ight);});fetch('/api/aspectratiogrid?'+o.join('&'));})();</script><div class=w><div id=pr1 style=\"width:200px;"
    "\"><canvas id=r1 width=100 height=50 style=\"display:block;aspect-ratio:1\"></canvas></div></div><div class=w><di"
    "v id=pr2 style=\"width:200px;\"><canvas id=r2 width=100 height=50 style=\"display:block;aspect-ratio:1;width:80px"
    "\"></canvas></div></div><div class=w><div id=pr3 style=\"width:200px;\"><canvas id=r3 width=100 height=50 style=\""
    "display:block;aspect-ratio:auto 1/1;width:80px\"></canvas></div></div><div class=w><div id=pr4 style=\"width:200"
    "px;\"><canvas id=r4 width=100 height=50 style=\"display:block;aspect-ratio:1;height:80px\"></canvas></div></div><"
    "div class=w><div id=pr5 style=\"width:200px;\"><canvas id=r5 width=100 height=50 style=\"aspect-ratio:1;vertical-"
    "align:top\"></canvas></div></div><div class=w><div id=pr6 style=\"width:200px;\"><video id=r6 style=\"display:bloc"
    "k;aspect-ratio:2\"></video></div></div><div class=w><div id=pr7 style=\"width:200px;\"><video id=r7 style=\"displa"
    "y:block;aspect-ratio:2;width:100%\"></video></div></div><div class=w><div id=pr8 style=\"width:200px;\"><video id"
    "=r8 style=\"display:block;aspect-ratio:auto 4/1;width:100px\"></video></div></div><div class=w><div id=pr9 style"
    "=\"width:200px;\"><canvas id=r9 width=100 height=50 style=\"display:block;aspect-ratio:1;max-width:60px\"></canvas"
    "></div></div><div class=w><div id=pr10 style=\"width:200px;\"><canvas id=r10 width=100 height=50 style=\"display:"
    "block;aspect-ratio:1;max-height:60px\"></canvas></div></div><div class=w><div id=pr11 style=\"width:200px;\"><can"
    "vas id=r11 width=100 height=50 style=\"display:block;aspect-ratio:1;min-width:150px\"></canvas></div></div><div "
    "class=w><div id=pr12 style=\"width:200px;\"><canvas id=r12 width=100 height=50 style=\"display:block;aspect-ratio"
    ":1;min-height:150px\"></canvas></div></div><div class=w><div id=pr13 style=\"width:200px;\"><canvas id=r13 width="
    "100 height=50 style=\"display:block;aspect-ratio:2;width:100%;height:auto;max-height:60px\"></canvas></div></div"
    "><div class=w><div id=pr14 style=\"width:200px;\"><canvas id=r14 width=100 height=50 style=\"display:block;aspect"
    "-ratio:1;width:100px;padding:10px\"></canvas></div></div><div class=w><div id=pr15 style=\"width:200px;\"><canvas"
    " id=r15 width=100 height=50 style=\"display:block;aspect-ratio:1;width:100px;padding:10px 20px;box-sizing:borde"
    "r-box\"></canvas></div></div><div class=w><div id=pr16 style=\"width:200px;\"><canvas id=r16 width=100 height=50 "
    "style=\"display:block;aspect-ratio:auto 1;width:100px;padding:10px 20px;box-sizing:border-box\"></canvas></div><"
    "/div><div class=w><div id=pr17 style=\"width:200px;\"><canvas id=r17 width=100 height=50 style=\"display:block;as"
    "pect-ratio:1;padding:10px 20px;box-sizing:border-box\"></canvas></div></div><div class=w><div id=pr18 style=\"wi"
    "dth:200px;\"><canvas id=r18 width=100 height=50 style=\"display:block;aspect-ratio:1;height:100px;padding:10px 2"
    "0px;box-sizing:border-box\"></canvas></div></div><div class=w><div id=pr19 style=\"width:200px;float:left;width:"
    "auto\"><canvas id=r19 width=100 height=50 style=\"display:block;aspect-ratio:1;height:80px\"></canvas></div></div"
    "><div class=w><div id=pr20 style=\"width:200px;float:left;width:auto\"><canvas id=r20 width=100 height=50 style="
    "\"aspect-ratio:1;vertical-align:top\"></canvas></div></div><div class=w><div id=pr21 style=\"width:200px;float:le"
    "ft;width:auto\"><canvas id=r21 width=100 height=50 style=\"aspect-ratio:1;height:80px;padding:10px 20px;box-sizi"
    "ng:border-box;vertical-align:top\"></canvas></div></div><div class=w><div id=pr22 style=\"width:200px;display:fl"
    "ex;\"><canvas id=r22 width=100 height=50 style=\"aspect-ratio:1\"></canvas></div></div><div class=w><div id=pr23 "
    "style=\"width:200px;display:flex;align-items:flex-start\"><canvas id=r23 width=100 height=50 style=\"aspect-ratio"
    ":1\"></canvas></div></div><div class=w><div id=pr24 style=\"width:200px;display:flex;align-items:flex-start\"><ca"
    "nvas id=r24 width=100 height=50 style=\"aspect-ratio:1;width:80px\"></canvas></div></div><div class=w><div id=pr"
    "25 style=\"width:200px;display:flex;align-items:flex-start\"><canvas id=r25 width=100 height=50 style=\"aspect-ra"
    "tio:1;height:80px\"></canvas></div></div><div class=w><div id=pr26 style=\"width:200px;display:flex;align-items:"
    "flex-start\"><canvas id=r26 width=100 height=50 style=\"aspect-ratio:1;flex:1\"></canvas></div></div><div class=w"
    "><div id=pr27 style=\"width:200px;display:flex;flex-direction:column\"><canvas id=r27 width=100 height=50 style="
    "\"aspect-ratio:1\"></canvas></div></div><div class=w><div id=pr28 style=\"width:200px;display:flex;flex-direction"
    ":column;align-items:flex-start\"><canvas id=r28 width=100 height=50 style=\"aspect-ratio:1\"></canvas></div></div"
    "><div class=w><div id=pr29 style=\"width:200px;display:flex;flex-direction:column\"><canvas id=r29 width=100 hei"
    "ght=50 style=\"aspect-ratio:2;width:100%\"></canvas></div></div><div class=w><div id=pr30 style=\"width:200px;dis"
    "play:flex;height:60px\"><canvas id=r30 width=100 height=50 style=\"aspect-ratio:1\"></canvas></div></div><div cla"
    "ss=w><div id=pr31 style=\"width:200px;display:grid;\"><canvas id=r31 width=100 height=50 style=\"aspect-ratio:1\">"
    "</canvas></div></div><div class=w><div id=pr32 style=\"width:200px;display:grid;\"><canvas id=r32 width=100 heig"
    "ht=50 style=\"aspect-ratio:1;width:100%\"></canvas></div></div><div class=w><div id=pr33 style=\"width:200px;disp"
    "lay:grid;grid-template-columns:1fr 1fr\"><canvas id=r33 width=100 height=50 style=\"aspect-ratio:1;width:100%\"><"
    "/canvas><video id=r33b style=\"aspect-ratio:2;width:100%\"></video></div></div><div class=w><div id=pr34 style=\""
    "width:200px;display:grid;place-items:center\"><canvas id=r34 width=100 height=50 style=\"aspect-ratio:1;max-widt"
    "h:60px\"></canvas></div></div><div class=w><div id=pr35 style=\"width:200px;display:grid;justify-items:stretch\">"
    "<canvas id=r35 width=100 height=50 style=\"aspect-ratio:2\"></canvas></div></div><div class=w><div id=pr36 style"
    "=\"width:200px;\"><canvas id=r36 width=100 height=50 style=\"display:block;aspect-ratio:1/0\"></canvas></div></div"
    "><div class=w><div id=pr37 style=\"width:200px;\"><canvas id=r37 width=100 height=50 style=\"display:block;aspect"
    "-ratio:auto\"></canvas></div></div><div class=w><div id=pr38 style=\"width:200px;\"><video id=r38 style=\"display:"
    "block;aspect-ratio:2;height:40px\"></video></div></div><div class=w><div id=pr39 style=\"width:200px;height:100p"
    "x\"><canvas id=r39 width=100 height=50 style=\"display:block;aspect-ratio:1;height:50%\"></canvas></div></div><di"
    "v class=w><div id=pr40 style=\"width:200px;\"><iframe id=r40 style=\"display:block;aspect-ratio:2;border:0\"></ifr"
    "ame></div></div><div class=w><div id=pr41 style=\"width:200px;\"><iframe id=r41 style=\"display:block;aspect-rati"
    "o:2;width:100%;border:0\"></iframe></div></div><div class=w><div id=pr42 style=\"width:200px;\"><svg id=r42 viewB"
    "ox=\"0 0 10 10\" style=\"display:block;aspect-ratio:2;width:100px\"></svg></div></div><div class=w><div id=pr43 st"
    "yle=\"width:200px;\"><svg id=r43 viewBox=\"0 0 10 10\" style=\"display:block;aspect-ratio:2\"></svg></div></div><div"
    " class=w><div id=pr44 style=\"width:200px;float:left;width:auto\"><video id=r44 style=\"display:block;aspect-rati"
    "o:2\"></video></div></div><div class=w><div id=pr45 style=\"width:200px;float:left;width:auto\"><video id=r45 sty"
    "le=\"display:block;aspect-ratio:2;width:80px\"></video></div></div><div class=w><div id=pr46 style=\"width:200px;"
    "display:flex;\"><video id=r46 style=\"aspect-ratio:2;width:50%\"></video></div></div><div class=w><div id=pr47 st"
    "yle=\"width:200px;display:flex;align-items:flex-start\"><video id=r47 style=\"aspect-ratio:2;flex:1\"></video></di"
    "v></div><div class=w><div id=pr48 style=\"width:200px;\"><canvas id=r48 width=100 height=50 style=\"float:left;as"
    "pect-ratio:1;max-width:100%\"></canvas></div></div><div class=w><div id=pr49 style=\"width:200px;\"><video id=r49"
    " style=\"position:relative;aspect-ratio:1;width:60px;vertical-align:top\"></video></div></div><div class=w><div "
    "id=pr50 style=\"width:200px;display:grid;grid-template-columns:auto auto;justify-content:start\"><canvas id=r50 "
    "width=100 height=50 style=\"aspect-ratio:1;height:60px\"></canvas><div style=\"width:10px;height:10px\"></div></di"
    "v></div><div class=w><div id=pr51 style=\"width:200px;display:flex;flex-direction:column\"><canvas id=r51 width="
    "100 height=50 style=\"\"></canvas></div></div><div class=w><div id=pr52 style=\"width:200px;display:flex;height:8"
    "0px\"><canvas id=r52 width=100 height=50 style=\"\"></canvas></div></div><div class=w><div id=pr53 style=\"width:2"
    "00px;display:flex;flex-direction:column;align-items:flex-start\"><canvas id=r53 width=100 height=50 style=\"\"></"
    "canvas></div></div><div class=w><div id=pr54 style=\"width:200px;display:flex;height:80px;align-items:center\"><"
    "canvas id=r54 width=100 height=50 style=\"height:100%;width:auto;aspect-ratio:3\"></canvas></div></div><div clas"
    "s=w><div id=pr55 style=\"width:200px;display:flex;flex-direction:column\"><canvas id=r55 width=100 height=50 sty"
    "le=\"max-width:80px\"></canvas></div></div><div class=w><div id=pr56 style=\"width:200px;display:flex;flex-direct"
    "ion:column\"><canvas id=r56 width=100 height=50 style=\"aspect-ratio:1;max-height:60px\"></canvas></div></div><di"
    "v class=w><div id=pr57 style=\"width:200px;display:flex;\"><canvas id=r57 width=100 height=50 style=\"aspect-rati"
    "o:1;width:300px\"></canvas></div></div><div class=w><div id=pr58 style=\"width:200px;display:flex;\"><canvas id=r"
    "58 width=100 height=50 style=\"aspect-ratio:1;max-width:100%;width:300px;min-width:0\"></canvas></div></div><div"
    " class=w><div id=pr59 style=\"width:200px;\"><canvas id=r59 width=100 height=50 style=\"display:block;aspect-rati"
    "o:2;width:100%;padding:10px;box-sizing:border-box;max-height:80px\"></canvas></div></div><div class=w><div id=p"
    "r60 style=\"width:200px;\"><canvas id=r60 width=100 height=50 style=\"display:block;aspect-ratio:1;max-width:60px"
    ";max-height:40px;padding:5px;box-sizing:border-box\"></canvas></div></div><div class=w><div id=pr61 style=\"widt"
    "h:200px;float:left;width:auto\"><svg id=r61 viewBox=\"0 0 10 10\" style=\"display:block\"></svg></div></div><div cl"
    "ass=w><div id=pr62 style=\"width:200px;float:left;width:auto\"><video id=r62 style=\"display:block;aspect-ratio:2"
    ";min-width:50px\"></video></div></div><div class=w><div id=pr63 style=\"width:200px;display:grid;justify-items:s"
    "tretch\"><canvas id=r63 width=100 height=50 style=\"\"></canvas></div></div><div class=w><div id=pr64 style=\"widt"
    "h:200px;display:flex;\"><canvas id=r64 width=100 height=50 style=\"max-width:100%\"></canvas></div></div><div cla"
    "ss=w><div id=pr65 style=\"width:200px;display:grid;\"><canvas id=r65 width=100 height=50 style=\"max-width:60px\">"
    "</canvas></div></div><div class=w><div id=pr66 style=\"width:200px;display:grid;align-items:stretch;grid-templa"
    "te-rows:80px\"><canvas id=r66 width=100 height=50 style=\"aspect-ratio:1\"></canvas></div></div><div class=w><div"
    " id=pr67 style=\"width:200px;display:flex;\"><video id=r67 style=\"aspect-ratio:2\"></video></div></div><div class"
    "=w><div id=pr68 style=\"width:200px;display:flex;float:left;width:auto\"><video id=r68 style=\"aspect-ratio:2\"></"
    "video></div></div><div class=w><div id=pr70 style=\"width:200px;display:grid;\"><video id=r70 style=\"aspect-rati"
    "o:2\"></video></div></div><div class=w><div id=pr71 style=\"width:200px;display:flex;flex-direction:column;align"
    "-items:flex-start\"><video id=r71 style=\"aspect-ratio:2\"></video></div></div><div class=w><div id=pr72 style=\"w"
    "idth:200px;display:flex;\"><video id=r72 style=\"aspect-ratio:2\"></video><video id=r72b style=\"aspect-ratio:1\"><"
    "/video></div></div><div class=w><div id=pr73 style=\"width:200px;display:grid;justify-items:start\"><video id=r7"
    "3 style=\"aspect-ratio:2\"></video></div></div><script>(function(){var o=[];['r1', 'r2', 'r3', 'r4', 'r5', 'r6',"
    " 'r7', 'r8', 'r9', 'r10', 'r11', 'r12', 'r13', 'r14', 'r15', 'r16', 'r17', 'r18', 'r19', 'r20', 'r21', 'r22', "
    "'r23', 'r24', 'r25', 'r26', 'r27', 'r28', 'r29', 'r30', 'r31', 'r32', 'r33', 'r33b', 'r34', 'r35', 'r36', 'r37"
    "', 'r38', 'r39', 'r40', 'r41', 'r42', 'r43', 'r44', 'r45', 'r46', 'r47', 'r48', 'r49', 'r50', 'r51', 'r52', 'r"
    "53', 'r54', 'r55', 'r56', 'r57', 'r58', 'r59', 'r60', 'r61', 'r62', 'r63', 'r64', 'r65', 'r66', 'r67', 'r68', "
    "'r70', 'r71', 'r72', 'r72b', 'r73'].forEach(function(i){var e=document.getElementById(i),r=e.getBoundingClient"
    "Rect(),w=e;while(w.className!='w')w=w.parentNode;var p=w.getBoundingClientRect();o.push(i+'='+r.width+'x'+r.he"
    "ight+'_'+(r.left-p.left)+'_'+(r.top-p.top));});['pr1', 'pr2', 'pr3', 'pr4', 'pr5', 'pr6', 'pr7', 'pr8', 'pr9',"
    " 'pr10', 'pr11', 'pr12', 'pr13', 'pr14', 'pr15', 'pr16', 'pr17', 'pr18', 'pr19', 'pr20', 'pr21', 'pr22', 'pr23"
    "', 'pr24', 'pr25', 'pr26', 'pr27', 'pr28', 'pr29', 'pr30', 'pr31', 'pr32', 'pr33', 'pr34', 'pr35', 'pr36', 'pr"
    "37', 'pr38', 'pr39', 'pr40', 'pr41', 'pr42', 'pr43', 'pr44', 'pr45', 'pr46', 'pr47', 'pr48', 'pr49', 'pr50', '"
    "pr51', 'pr52', 'pr53', 'pr54', 'pr55', 'pr56', 'pr57', 'pr58', 'pr59', 'pr60', 'pr61', 'pr62', 'pr63', 'pr64',"
    " 'pr65', 'pr66', 'pr67', 'pr68', 'pr70', 'pr71', 'pr72', 'pr73'].forEach(function(i){var r=document.getElement"
    "ById(i).getBoundingClientRect();o.push(i+'='+r.width+'x'+r.height);});fetch('/api/aspectratioreplaced?'+o.join"
    "('&'));})();</script><div class=w><div id=pa1 style=\"width:200px;position:relative;height:100px\"><div id=a1 st"
    "yle=\"position:absolute;aspect-ratio:2;width:100px\"></div></div></div><div class=w><div id=pa2 style=\"width:200"
    "px;position:relative;height:100px\"><div id=a2 style=\"position:absolute;aspect-ratio:2;left:0;right:0\"></div></"
    "div></div><div class=w><div id=pa3 style=\"width:200px;position:relative;height:100px\"><div id=a3 style=\"positi"
    "on:absolute;aspect-ratio:2;top:0;bottom:0\"></div></div></div><div class=w><div id=pa4 style=\"width:200px;posit"
    "ion:relative;height:100px\"><div id=a4 style=\"position:absolute;aspect-ratio:2\"><div style=\"width:60px;height:5"
    "px\"></div></div></div></div><div class=w><div id=pa5 style=\"width:200px;position:relative;height:100px\"><div i"
    "d=a5 style=\"position:absolute;aspect-ratio:2;height:40px\"></div></div></div><div class=w><div id=pa6 style=\"wi"
    "dth:200px;position:relative;height:100px\"><div id=a6 style=\"position:absolute;aspect-ratio:1;inset:0\"></div></"
    "div></div><div class=w><div id=pa7 style=\"width:200px;position:relative;height:100px\"><div id=a7 style=\"positi"
    "on:absolute;aspect-ratio:1;inset:0;margin:auto;width:50%\"></div></div></div><div class=w><div id=pa8 style=\"wi"
    "dth:200px;position:relative;height:100px\"><div id=a8 style=\"position:absolute;aspect-ratio:1;inset:0;margin:au"
    "to;height:50%\"></div></div></div><div class=w><div id=pa9 style=\"width:200px;position:relative;height:100px\"><"
    "div id=a9 style=\"position:absolute;aspect-ratio:1;inset:0;margin:auto;height:50%;width:auto\"><div style=\"width"
    ":70px;height:5px\"></div></div></div></div><div class=w><div id=pa10 style=\"width:200px;position:relative;heigh"
    "t:100px\"><div id=a10 style=\"position:absolute;aspect-ratio:2;width:80px;bottom:0;right:0\"></div></div></div><d"
    "iv class=w><div id=pa11 style=\"width:200px;position:relative;height:100px\"><div id=a11 style=\"position:absolut"
    "e;aspect-ratio:2;height:20px;bottom:10px;right:10px\"></div></div></div><div class=w><div id=pa12 style=\"width:"
    "200px;position:relative;height:100px\"><div id=a12 style=\"position:absolute;aspect-ratio:2;bottom:0\"><div style"
    "=\"width:60px;height:5px\"></div></div></div></div><div class=w><div id=pa13 style=\"width:200px;position:relativ"
    "e;height:100px\"><div id=a13 style=\"position:absolute;aspect-ratio:4/1;width:80px;top:0\"><div style=\"width:20px"
    ";height:50px\"></div></div></div></div><div class=w><div id=pa14 style=\"width:200px;position:relative;height:10"
    "0px\"><div id=a14 style=\"position:absolute;aspect-ratio:4/1;width:80px;top:0;overflow:hidden\"><div style=\"width"
    ":20px;height:50px\"></div></div></div></div><div class=w><div id=pa15 style=\"width:200px;position:relative;heig"
    "ht:100px\"><div id=a15 style=\"position:absolute;aspect-ratio:1;height:30px;left:0\"><div style=\"width:50px;heigh"
    "t:5px\"></div></div></div></div><div class=w><div id=pa16 style=\"width:200px;position:relative;height:100px\"><d"
    "iv id=a16 style=\"position:absolute;aspect-ratio:1;height:30px;left:0;overflow:hidden\"><div style=\"width:50px;h"
    "eight:5px\"></div></div></div></div><div class=w><div id=pa17 style=\"width:200px;position:relative;height:100px"
    "\"><div id=a17 style=\"position:absolute;aspect-ratio:2;left:0;right:0;max-height:30px\"></div></div></div><div c"
    "lass=w><div id=pa18 style=\"width:200px;position:relative;height:100px\"><div id=a18 style=\"position:absolute;as"
    "pect-ratio:2;left:0;min-height:30px\"></div></div></div><div class=w><div id=pa19 style=\"width:200px;position:r"
    "elative;height:100px\"><div id=a19 style=\"position:absolute;aspect-ratio:2;left:50%;top:50%;width:60px\"></div><"
    "/div></div><div class=w><div id=pa20 style=\"width:200px;position:relative;height:100px\"><div id=a20 style=\"pos"
    "ition:absolute;aspect-ratio:2;top:0;bottom:0;right:0\"></div></div></div><div class=w><div id=pa21 style=\"width"
    ":200px;position:relative;height:100px\"><div id=a21 style=\"position:absolute;aspect-ratio:2;top:0;bottom:0;left"
    ":0;right:0;width:100px\"></div></div></div><div class=w><div id=pa22 style=\"width:200px;position:relative;heigh"
    "t:100px\"><div id=a22 style=\"position:absolute;aspect-ratio:2;left:0;width:100px;padding:10px\"></div></div></di"
    "v><div class=w><div id=pa23 style=\"width:200px;position:relative;height:100px\"><div id=a23 style=\"position:abs"
    "olute;aspect-ratio:2;left:0;width:100px;padding:10px;box-sizing:border-box\"></div></div></div><div class=w><di"
    "v id=pa24 style=\"width:200px;position:relative;height:100px\"><div id=a24 style=\"position:absolute;aspect-ratio"
    ":2;left:0;width:100px\"><div id=a24c style=\"height:50%\"></div></div></div></div><div class=w><div id=pa25 style"
    "=\"width:200px;position:relative;height:100px\"><div id=a25 style=\"position:absolute;aspect-ratio:2;top:0;bottom"
    ":0\"><div id=a25c style=\"height:50%\"></div></div></div></div><div class=w><div id=pa26 style=\"width:200px;posit"
    "ion:relative;height:100px\"><canvas id=a26 width=100 height=50 style=\"position:absolute;aspect-ratio:1;left:0;t"
    "op:0\"></canvas></div></div><div class=w><div id=pa27 style=\"width:200px;position:relative;height:100px\"><canva"
    "s id=a27 width=100 height=50 style=\"position:absolute;aspect-ratio:1;inset:0;width:50%;margin:auto\"></canvas><"
    "/div></div><div class=w><div id=pa28 style=\"width:200px;position:relative;height:100px\"><div id=a28 style=\"pos"
    "ition:absolute;aspect-ratio:1;inset:0;width:100%;height:auto;max-height:100%\"></div></div></div><div class=w><"
    "div id=pa29 style=\"width:200px;position:relative;height:100px\"><div id=a29 style=\"position:absolute;aspect-rat"
    "io:1;left:10px;right:10px;margin:0 5px;top:5px\"></div></div></div><div class=w><div id=pa30 style=\"width:200px"
    ";position:relative;height:100px;display:flex\"><div id=a30 style=\"position:absolute;aspect-ratio:2;width:80px\">"
    "</div></div></div><div class=w><div id=pa31 style=\"width:200px;position:relative;height:100px\"><div id=a31 sty"
    "le=\"position:absolute;aspect-ratio:2;display:flex;width:80px\"><div id=a31c style=\"aspect-ratio:1\"></div></div>"
    "</div></div><script>(function(){var o=[];['a1', 'a2', 'a3', 'a4', 'a5', 'a6', 'a7', 'a8', 'a9', 'a10', 'a11', "
    "'a12', 'a13', 'a14', 'a15', 'a16', 'a17', 'a18', 'a19', 'a20', 'a21', 'a22', 'a23', 'a24', 'a24c', 'a25', 'a25"
    "c', 'a26', 'a27', 'a28', 'a29', 'a30', 'a31', 'a31c'].forEach(function(i){var e=document.getElementById(i),r=e"
    ".getBoundingClientRect(),w=e;while(w.className!='w')w=w.parentNode;var p=w.getBoundingClientRect();o.push(i+'="
    "'+r.width+'x'+r.height+'_'+(r.left-p.left)+'_'+(r.top-p.top));});['pa1', 'pa2', 'pa3', 'pa4', 'pa5', 'pa6', 'p"
    "a7', 'pa8', 'pa9', 'pa10', 'pa11', 'pa12', 'pa13', 'pa14', 'pa15', 'pa16', 'pa17', 'pa18', 'pa19', 'pa20', 'pa"
    "21', 'pa22', 'pa23', 'pa24', 'pa25', 'pa26', 'pa27', 'pa28', 'pa29', 'pa30', 'pa31'].forEach(function(i){var r"
    "=document.getElementById(i).getBoundingClientRect();o.push(i+'='+r.width+'x'+r.height);});fetch('/api/aspectra"
    "tioabs?'+o.join('&'));})();</script><div class=w><div id=pk1 style=\"width:200px;float:left;width:auto;\"><div i"
    "d=k1 style=\"aspect-ratio:1;height:80px\"></div></div></div><div class=w><div id=pk2 style=\"width:200px;float:le"
    "ft;width:auto;\"><div id=k2 style=\"aspect-ratio:1;height:80px\"><div style=\"width:100px;height:5px\"></div></div>"
    "</div></div><div class=w><div id=pk3 style=\"width:200px;float:left;width:auto;\"><div id=k3 style=\"aspect-ratio"
    ":2;max-height:30px\"><div style=\"width:100px;height:5px\"></div></div></div></div><div class=w><div id=pk4 style"
    "=\"width:200px;float:left;width:auto;\"><div id=k4 style=\"aspect-ratio:2;min-height:30px\"><div style=\"width:10px"
    ";height:5px\"></div></div></div></div><div class=w><div id=pk5 style=\"width:200px;float:left;width:auto;height:"
    "100px\"><div id=k5 style=\"aspect-ratio:1;height:50%\"></div></div></div><div class=w><div id=pk6 style=\"width:20"
    "0px;float:left;width:auto;height:100px\"><div id=k6c style=\"height:50%\"><div id=k6 style=\"aspect-ratio:1;height"
    ":50%\"></div></div></div></div><div class=w><div id=pk7 style=\"width:200px;float:left;width:auto;\"><div id=k7 s"
    "tyle=\"aspect-ratio:1;height:80px;overflow:hidden\"><div style=\"width:100px;height:5px\"></div></div></div></div>"
    "<div class=w><div id=pk8 style=\"width:200px;float:left;width:auto;\"><div id=k8 style=\"aspect-ratio:2;height:40"
    "px;display:inline-block;vertical-align:top\"></div></div></div><div class=w><div id=pk9 style=\"width:200px;floa"
    "t:left;width:auto;\"><div id=k9 style=\"aspect-ratio:1;height:80px;max-width:50px\"></div></div></div><div class="
    "w><div id=pk10 style=\"width:200px;float:left;width:auto;\"><div id=k10 style=\"aspect-ratio:1;height:80px;min-wi"
    "dth:100px\"></div></div></div><div class=w><div id=pk11 style=\"width:200px;float:left;width:auto;\"><div id=k11 "
    "style=\"aspect-ratio:1;height:60px;margin:5px 10px\"></div></div></div><div class=w><div id=pk12 style=\"width:20"
    "0px;float:left;width:auto;\"><div id=k12 style=\"aspect-ratio:2;height:60px;padding:10px;box-sizing:border-box\">"
    "</div></div></div><div class=w><div id=pk13 style=\"width:200px;float:left;width:auto;\"><div id=k13 style=\"aspe"
    "ct-ratio:auto 2;height:60px;padding:10px;box-sizing:border-box\"></div></div></div><div class=w><div id=pk14 st"
    "yle=\"width:200px;float:left;width:auto;width:min-content\"><div id=k14 style=\"aspect-ratio:1;height:30px\"><div "
    "style=\"width:20px;height:5px\"></div></div></div></div><div class=w><div id=pk15 style=\"width:200px;\"><div id=k"
    "15 style=\"aspect-ratio:1;height:80px;width:max-content\"><div style=\"width:20px;height:5px\"></div></div></div><"
    "/div><div class=w><div id=pk16 style=\"width:200px;\"><div id=k16 style=\"aspect-ratio:1;height:30px;width:min-co"
    "ntent\"><div style=\"width:50px;height:5px\"></div></div></div></div><div class=w><div id=pk17 style=\"width:200px"
    ";display:table;width:auto\"><div style=\"display:table-cell\"><div id=k17 style=\"aspect-ratio:1;height:40px\"></di"
    "v></div></div></div><div class=w><div id=pk18 style=\"width:200px;float:left;width:auto;\"><div id=k18 style=\"as"
    "pect-ratio:1;height:calc(50% + 10px)\"><div style=\"width:20px;height:5px\"></div></div></div></div><div class=w>"
    "<div id=pk19 style=\"width:200px;\"><div id=k19 style=\"aspect-ratio:2;width:fit-content\"><div style=\"width:60px;"
    "height:5px\"></div></div></div></div><div class=w><div id=pk20 style=\"width:200px;\"><div id=k20 style=\"aspect-r"
    "atio:2;width:fit-content;height:20px\"><div style=\"width:20px;height:5px\"></div></div></div></div><div class=w>"
    "<div id=pk21 style=\"width:200px;float:left;width:auto;height:100px\"><div id=k21 style=\"aspect-ratio:1;max-heig"
    "ht:50%\"><div style=\"width:90px;height:5px\"></div></div></div></div><div class=w><div id=pk22 style=\"width:200p"
    "x;float:left;width:auto;\"><div id=k22 style=\"aspect-ratio:1;float:left;height:30px\"></div><div id=k22b style=\""
    "aspect-ratio:2;float:left;height:30px\"></div></div></div><div class=w><div id=pk23 style=\"width:200px;float:le"
    "ft;width:auto;\"><div id=k23 style=\"aspect-ratio:1;height:30px;padding:0 10%\"></div></div></div><div class=w><d"
    "iv id=pk24 style=\"width:200px;\"><div id=k24 style=\"aspect-ratio:1;height:40px;min-width:max-content\"><div styl"
    "e=\"width:70px;height:5px\"></div></div></div></div><div class=w><div id=pk25 style=\"width:200px;float:left;widt"
    "h:auto;\"><div id=k25 style=\"display:flex;aspect-ratio:2;height:40px\"></div></div></div><div class=w><div id=pk"
    "26 style=\"width:200px;float:left;width:auto;\"><div id=k26 style=\"display:grid;aspect-ratio:2;height:40px\"></di"
    "v></div></div><script>(function(){var o=[];['k1', 'k2', 'k3', 'k4', 'k5', 'k6c', 'k6', 'k7', 'k8', 'k9', 'k10'"
    ", 'k11', 'k12', 'k13', 'k14', 'k15', 'k16', 'k17', 'k18', 'k19', 'k20', 'k21', 'k22', 'k22b', 'k23', 'k24', 'k"
    "25', 'k26'].forEach(function(i){var e=document.getElementById(i),r=e.getBoundingClientRect(),w=e;while(w.class"
    "Name!='w')w=w.parentNode;var p=w.getBoundingClientRect();o.push(i+'='+r.width+'x'+r.height+'_'+(r.left-p.left)"
    "+'_'+(r.top-p.top));});['pk1', 'pk2', 'pk3', 'pk4', 'pk5', 'pk6', 'pk7', 'pk8', 'pk9', 'pk10', 'pk11', 'pk12',"
    " 'pk13', 'pk14', 'pk15', 'pk16', 'pk17', 'pk18', 'pk19', 'pk20', 'pk21', 'pk22', 'pk23', 'pk24', 'pk25', 'pk26"
    "'].forEach(function(i){var r=document.getElementById(i).getBoundingClientRect();o.push(i+'='+r.width+'x'+r.hei"
    "ght);});fetch('/api/aspectratiocontrib?'+o.join('&'));})();</script><div class=w><div id=pt1 style=\"width:200p"
    "x;\"><div id=t1 style=\"display:table;aspect-ratio:2;width:200px\"></div></div></div><div class=w><div id=pt2 sty"
    "le=\"width:200px;\"><div id=t2 style=\"display:table;aspect-ratio:2;height:50px\"></div></div></div><div class=w><"
    "div id=pt3 style=\"width:200px;\"><div id=t3 style=\"display:table;aspect-ratio:2;width:100px\"><div id=t3c style="
    "\"display:table-cell\"><div style=\"width:10px;height:5px\"></div></div></div></div></div><div class=w><div id=pt4"
    " style=\"width:200px;\"><div id=t4 style=\"display:table;aspect-ratio:4;width:100px\"><div id=t4c style=\"display:t"
    "able-cell\"><div style=\"width:10px;height:50px\"></div></div></div></div></div><div class=w><div id=pt5 style=\"w"
    "idth:200px;\"><div id=t5 style=\"display:table;aspect-ratio:2\"><div id=t5c style=\"display:table-cell\"><div style"
    "=\"width:60px;height:5px\"></div></div></div></div></div><div class=w><div id=pt6 style=\"width:200px;\"><div id=t"
    "6 style=\"display:table;aspect-ratio:1;height:40px\"><div id=t6c style=\"display:table-cell\"><div style=\"width:60"
    "px;height:5px\"></div></div></div></div></div><div class=w><div id=pt7 style=\"width:200px;\"><div id=t7 style=\"d"
    "isplay:table;aspect-ratio:1;height:40px\"><div id=t7c style=\"display:table-cell\"><div style=\"width:10px;height:"
    "5px\"></div></div></div></div></div><div class=w><div id=pt8 style=\"width:200px;\"><table id=t8 cellspacing=0 st"
    "yle=\"aspect-ratio:2;width:100%\"><tr><td id=t8a style=\"padding:0\"><div style=\"width:10px;height:10px\"></div><tr"
    "><td id=t8b style=\"padding:0\"><div style=\"width:10px;height:10px\"></div></table></div></div><div class=w><div "
    "id=pt9 style=\"width:200px;float:left;width:auto\"><div id=t9 style=\"display:table;aspect-ratio:2;height:40px\"><"
    "/div></div></div><div class=w><div id=pt10 style=\"width:200px;\"><div id=t10 style=\"display:table;aspect-ratio:"
    "2;width:100px;padding:10px\"></div></div></div><div class=w><div id=pt13 style=\"width:200px;display:flex\"><div "
    "id=t13 style=\"display:table;aspect-ratio:2;width:100px\"></div></div></div><script>(function(){var o=[];['t1', "
    "'t2', 't3', 't3c', 't4', 't4c', 't5', 't5c', 't6', 't6c', 't7', 't7c', 't8', 't8a', 't8b', 't9', 't10', 't13']"
    ".forEach(function(i){var e=document.getElementById(i),r=e.getBoundingClientRect(),w=e;while(w.className!='w')w"
    "=w.parentNode;var p=w.getBoundingClientRect();o.push(i+'='+r.width+'x'+r.height+'_'+(r.left-p.left)+'_'+(r.top"
    "-p.top));});['pt1', 'pt2', 'pt3', 'pt4', 'pt5', 'pt6', 'pt7', 'pt8', 'pt9', 'pt10', 'pt13'].forEach(function(i"
    "){var r=document.getElementById(i).getBoundingClientRect();o.push(i+'='+r.width+'x'+r.height);});fetch('/api/a"
    "spectratiotable?'+o.join('&'));})();</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
