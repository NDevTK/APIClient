/* The bytes of this user agent's installed faces (core/fonts/installed_font_data.h), embedded from the binary files
 * beside this source by the assembler's `.incbin`, which resolves the path through the compiler's include roots.
 * Each `#if !__has_include` puts its file in the compiler's dependency list, so the build's object cache keys this
 * unit on the faces' bytes as it does on a header's.
 *
 * The '.ttf' files are subsets written by engine/fontsubset.mjs, whose header carries the inputs pinned by
 * sha256, the commands that obtain them and why each dropped table is sound to drop. Each subset drops 'name', so
 * none carries a font name: a Modified Version of an SIL Open Font License face may not use a Reserved Font Name
 * (Liberation's is "Liberation"), and the Bitstream Vera licence requires a modified font to drop "Bitstream" and
 * "Vera". The licences ship beside the data: LICENSE.dejavu (the DejaVu faces) and LICENSE.liberation. */
#include "core/fonts/installed_font_data.h"

#if !__has_include("core/fonts/liberation_serif.ttf") || !__has_include("core/fonts/liberation_sans.ttf") || \
    !__has_include("core/fonts/dejavu_sans_mono.ttf") || !__has_include("core/fonts/dejavu_sans.ttf") || \
    !__has_include("core/fonts/liberation_serif_bold.ttf") || !__has_include("core/fonts/liberation_sans_bold.ttf") || \
    !__has_include("core/fonts/dejavu_sans_mono_bold.ttf") || !__has_include("core/fonts/dejavu_sans_bold.ttf") || \
    !__has_include("core/fonts/liberation_serif_italic.ttf") || !__has_include("core/fonts/liberation_serif_bold_italic.ttf") || \
    !__has_include("core/fonts/liberation_sans_italic.ttf") || !__has_include("core/fonts/liberation_sans_bold_italic.ttf") || \
    !__has_include("core/fonts/dejavu_sans_mono_oblique.ttf") || !__has_include("core/fonts/dejavu_sans_mono_bold_oblique.ttf") || \
    !__has_include("core/fonts/noto_sans_cjk_regular.ttc") || !__has_include("core/fonts/noto_sans_cjk_bold.ttc")
#error "an installed face's file is missing beside core/fonts/installed_font_data.c"
#endif

/* The data section's spelling is the object format's; the directives after it are common to both. */
#if defined(__wasm__)
#define INSTALLED_FONT_SECTION(sym) ".section .rodata." #sym ",\"\",@\n"
#elif defined(__ELF__)
#define INSTALLED_FONT_SECTION(sym) ".section .rodata." #sym ",\"a\",@progbits\n"
#else
#error "installed_font_data.c names the data section of wasm and ELF objects only"
#endif

/* Defines `sym` (the file's bytes, 16-byte aligned) and `sym_LEN` (their count, computed by the assembler). The
   audit regime emits IR that is never linked, and its bitcode writer parses module asm without the include roots
   `.incbin` resolves through, so there the faces are left undefined. */
#if defined(APICLIENT_DCHECK_AUDIT) && APICLIENT_DCHECK_AUDIT
#define INSTALLED_FONT_EMBED(sym, file) extern const unsigned char sym[]
#else
#define INSTALLED_FONT_EMBED(sym, file)                                                         \
    __asm__(INSTALLED_FONT_SECTION(sym) ".globl " #sym "\n.type " #sym ",@object\n.p2align 4\n" \
            #sym ":\n.incbin \"" file "\"\n.L" #sym "_end:\n.size " #sym ", .L" #sym "_end-" #sym "\n"     \
            INSTALLED_FONT_SECTION(sym) ".globl " #sym "_LEN\n.type " #sym "_LEN,@object\n.p2align 2\n" \
            #sym "_LEN:\n.4byte .L" #sym "_end-" #sym "\n.size " #sym "_LEN, 4\n")
#endif

INSTALLED_FONT_EMBED(LIBERATION_SERIF_SFNT, "core/fonts/liberation_serif.ttf");
INSTALLED_FONT_EMBED(LIBERATION_SANS_SFNT, "core/fonts/liberation_sans.ttf");
INSTALLED_FONT_EMBED(DEJAVU_SANS_MONO_SFNT, "core/fonts/dejavu_sans_mono.ttf");
INSTALLED_FONT_EMBED(DEJAVU_SANS_SFNT, "core/fonts/dejavu_sans.ttf");
INSTALLED_FONT_EMBED(LIBERATION_SERIF_BOLD_SFNT, "core/fonts/liberation_serif_bold.ttf");
INSTALLED_FONT_EMBED(LIBERATION_SANS_BOLD_SFNT, "core/fonts/liberation_sans_bold.ttf");
INSTALLED_FONT_EMBED(DEJAVU_SANS_MONO_BOLD_SFNT, "core/fonts/dejavu_sans_mono_bold.ttf");
INSTALLED_FONT_EMBED(DEJAVU_SANS_BOLD_SFNT, "core/fonts/dejavu_sans_bold.ttf");
INSTALLED_FONT_EMBED(LIBERATION_SERIF_ITALIC_SFNT, "core/fonts/liberation_serif_italic.ttf");
INSTALLED_FONT_EMBED(LIBERATION_SERIF_BOLD_ITALIC_SFNT, "core/fonts/liberation_serif_bold_italic.ttf");
INSTALLED_FONT_EMBED(LIBERATION_SANS_ITALIC_SFNT, "core/fonts/liberation_sans_italic.ttf");
INSTALLED_FONT_EMBED(LIBERATION_SANS_BOLD_ITALIC_SFNT, "core/fonts/liberation_sans_bold_italic.ttf");
INSTALLED_FONT_EMBED(DEJAVU_SANS_MONO_OBLIQUE_SFNT, "core/fonts/dejavu_sans_mono_oblique.ttf");
INSTALLED_FONT_EMBED(DEJAVU_SANS_MONO_BOLD_OBLIQUE_SFNT, "core/fonts/dejavu_sans_mono_bold_oblique.ttf");
/* Noto Sans CJK 2.004's Regular OpenType Collection, unmodified and whole (no evidence picks a coverage subset):
   ten faces, five regions in Sans and Mono, sharing one 'CFF ' table. Pinned as
     https://raw.githubusercontent.com/notofonts/noto-cjk/Sans2.004/Sans/OTC/NotoSansCJK-Regular.ttc
     19484784 bytes, sha256 b76b0433203017ca80401b2ee0dd69350349871c4b19d504c34dbdd80541690a
   the bytes of Ubuntu 24.04's fonts-noto-cjk 1:20230817+repack1-3, which Chrome renders these scripts with there.
   SIL Open Font License 1.1, the release's LICENSE verbatim as LICENSE.noto; it names no Reserved Font Name. */
INSTALLED_FONT_EMBED(NOTO_SANS_CJK_SFNT, "core/fonts/noto_sans_cjk_regular.ttc");
/* Its Bold sibling, the same ten faces in the same order, unmodified and whole. Pinned as
     https://raw.githubusercontent.com/notofonts/noto-cjk/Sans2.004/Sans/OTC/NotoSansCJK-Bold.ttc
     20050760 bytes, sha256 faa5f3656a78b2e2d450d27fe8382c778bc2b6bb5ea29c986664a6a435056ceb
   the bytes of the same fonts-noto-cjk package, under the same licence. */
INSTALLED_FONT_EMBED(NOTO_SANS_CJK_BOLD_SFNT, "core/fonts/noto_sans_cjk_bold.ttc");
