/* RFC 7932 Appendix A "Static Dictionary Data": 122,784 bytes, brotli's c/common/dictionary.bin, embedded from the file
 * beside this source as core/fonts/installed_font_data.c embeds a face, whose comment says why the check below stands. */
#if !__has_include("core/compression/brotli_dictionary.bin")
#error "the Brotli dictionary is missing beside core/compression/brotli_dictionary.c"
#endif

#if defined(APICLIENT_DCHECK_AUDIT) && APICLIENT_DCHECK_AUDIT
extern const unsigned char BROTLI_DICTIONARY[];
#else
#if defined(__wasm__)
#define BROTLI_SECTION ".section .rodata.BROTLI_DICTIONARY,\"\",@\n"
#define BROTLI_SECTION_END ""
#elif defined(__ELF__)
#define BROTLI_SECTION ".section .rodata.BROTLI_DICTIONARY,\"a\",@progbits\n"
#define BROTLI_SECTION_END ".previous\n"
#else
#error "brotli_dictionary.c names the data section of wasm and ELF objects only"
#endif
__asm__(BROTLI_SECTION ".globl BROTLI_DICTIONARY\n.type BROTLI_DICTIONARY,@object\n.p2align 4\nBROTLI_DICTIONARY:\n"
        ".incbin \"core/compression/brotli_dictionary.bin\"\n.Lbrotli_dictionary_end:\n"
        ".size BROTLI_DICTIONARY, .Lbrotli_dictionary_end-BROTLI_DICTIONARY\n" BROTLI_SECTION_END);
#endif
