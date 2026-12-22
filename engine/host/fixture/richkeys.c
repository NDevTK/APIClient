#include "test_forced_rows.h"
#include "test_forced_host.h"
#include "fixture/richkeys.h"

static size_t g_rich_handed;

static void richkeys_act(JSContext *ctx) {
    person_keys_hand(ctx, "rich", RICHKEYS_KEYS, COUNTOF(RICHKEYS_KEYS), &g_rich_handed);
}

/* The rows of the `richkeys` document (fixture/richkeys.h), one a case of the page's list: the keys a person presses in an editing host. */
static void probes_richkeys(const char *js, Probe *tab, int *n) {
    static const char *const R[] = {
        "a%7C%230DIV1%7Cb11%40e.insertText%3Da(e0-e0)%7Ci5%40e.insertText%3Da_"
        "ab%7C%230DIV2%7Cb11%40e.insertText%3Db(%230DIV1-%230DIV1)%7Ci5%40e.insertText%3Db_"
        "a%7C%230DIV1%7Cb11%40e.deleteContentBackward(%230DIV1-%230DIV2)%7Ci5%40e.deleteContentBackward_"
        "%3Cbr%3E%7Ce0%7Cb11%40e.deleteContentBackward(%230DIV0-%230DIV1)%7Ci5%40e.deleteContentBackward_"
        "c%7C%230DIV1%7Cb11%40e.insertText%3Dc(e0-e0)%7Ci5%40e.insertText%3Dc",
        "hexllo%7C%230DIV3%7Cb11%40e.insertText%3Dx(%230DIV2-%230DIV2)%7Ci5%40e.insertText%3Dx_"
        "hex%20llo%7C%230DIV4%7Cb11%40e.insertText%3D%20(%230DIV3-%230DIV3)%7Ci5%40e.insertText%3D%20_"
        "hex%26nbsp%3B%20llo%7C%230DIV5%7Cb11%40e.insertText%3D%20(%230DIV4-%230DIV4)%7Ci5%40e.insertText%3D%20_"
        "hex%26nbsp%3B%20yllo%7C%230DIV6%7Cb11%40e.insertText%3Dy(%230DIV5-%230DIV5)%7Ci5%40e.insertText%3Dy_"
        "hex%26nbsp%3B%20llo%7C%230DIV5%7Cb11%40e.deleteContentBackward(%230DIV5-%230DIV6)%7Ci5%40e.deleteContent"
        "Backward",
        "ab%26nbsp%3B%7C%230DIV3%7Cb11%40e.insertText%3D%20(%230DIV2-%230DIV2)%7Ci5%40e.insertText%3D%20_"
        "ab%26nbsp%3B%26nbsp%3B%7C%230DIV4%7Cb11%40e.insertText%3D%20(%230DIV3-%230DIV3)%7Ci5%40e.insertText%3D%2"
        "0_"
        "ab%26nbsp%3B%20%26nbsp%3B%7C%230DIV5%7Cb11%40e.insertText%3D%20(%230DIV4-%230DIV4)%7Ci5%40e.insertText%3"
        "D%20_"
        "ab%26nbsp%3B%20%26nbsp%3Bc%7C%230DIV6%7Cb11%40e.insertText%3Dc(%230DIV5-%230DIV5)%7Ci5%40e.insertText%3D"
        "c",
        "%26nbsp%3Bab%7C%230DIV1%7Cb11%40e.insertText%3D%20(%230DIV0-%230DIV0)%7Ci5%40e.insertText%3D%20_"
        "%26nbsp%3B%20ab%7C%230DIV2%7Cb11%40e.insertText%3D%20(%230DIV1-%230DIV1)%7Ci5%40e.insertText%3D%20_"
        "%26nbsp%3Bab%7C%230DIV1%7Cb11%40e.deleteContentBackward(%230DIV1-%230DIV2)%7Ci5%40e.deleteContentBackwar"
        "d",
        "he%3Cdiv%3Ello%3C%2Fdiv%3E%7C%230DIV0%7Cb11%40e.insertParagraph(%230DIV2-%230DIV2)%7Ci5%40e.insertParagr"
        "aph_"
        "he%3Cdiv%3Exllo%3C%2Fdiv%3E%7C%230DIV1%7Cb11%40e.insertText%3Dx(%230DIV0-%230DIV0)%7Ci5%40e.insertText%3"
        "Dx_"
        "he%3Cdiv%3Ex%3C%2Fdiv%3E%3Cdiv%3Ello%3C%2Fdiv%3E%7C%230DIV0%7Cb11%40e.insertParagraph(%230DIV1-%230DIV1)"
        "%7Ci5%40e.insertParagraph_"
        "he%3Cdiv%3Ex%3C%2Fdiv%3E%3Cdiv%3E%3Cbr%3E%3C%2Fdiv%3E%3Cdiv%3Ello%3C%2Fdiv%3E%7C%230DIV0%7Cb11%40e.inser"
        "tParagraph(%230DIV0-%230DIV0)%7Ci5%40e.insertParagraph_"
        "he%3Cdiv%3Ex%3C%2Fdiv%3E%3Cdiv%3E%3Cbr%3E%3C%2Fdiv%3E%3Cdiv%3Eyllo%3C%2Fdiv%3E%7C%230DIV1%7Cb11%40e.inse"
        "rtText%3Dy(%230DIV0-%230DIV0)%7Ci5%40e.insertText%3Dy_"
        "he%3Cdiv%3Ex%3C%2Fdiv%3E%3Cdiv%3E%3Cbr%3E%3C%2Fdiv%3E%3Cdiv%3Ello%3C%2Fdiv%3E%7C%230DIV0%7Cb11%40e.delet"
        "eContentBackward(%230DIV0-%230DIV1)%7Ci5%40e.deleteContentBackward_"
        "he%3Cdiv%3Ex%3C%2Fdiv%3E%3Cdiv%3Ello%3C%2Fdiv%3E%7C%230DIV0%7Cb11%40e.deleteContentBackward(DIV0-DIV0)%7"
        "Ci5%40e.deleteContentBackward_"
        "he%3Cdiv%3Exllo%3C%2Fdiv%3E%7C%230DIV1%7Cb11%40e.deleteContentBackward(%230DIV1-DIV0)%7Ci5%40e.deleteCon"
        "tentBackward_"
        "he%3Cdiv%3Ello%3C%2Fdiv%3E%7C%230DIV0%7Cb11%40e.deleteContentBackward(%230DIV0-%230DIV1)%7Ci5%40e.delete"
        "ContentBackward_"
        "hello%7C%230DIV2%7Cb11%40e.deleteContentBackward(%230DIV2-DIV0)%7Ci5%40e.deleteContentBackward",
        "hello%3Cdiv%3E%3Cbr%3E%3C%2Fdiv%3E%7CDIV0%7Cb11%40e.insertParagraph(%230DIV5-%230DIV5)%7Ci5%40e.insertPa"
        "ragraph_"
        "hello%3Cdiv%3Ex%3C%2Fdiv%3E%7C%230DIV1%7Cb11%40e.insertText%3Dx(DIV0-DIV0)%7Ci5%40e.insertText%3Dx_"
        "hello%3Cdiv%3Ex%3Cbr%3E%3Cbr%3E%3C%2Fdiv%3E%7CDIV2%7Cb11%40e.insertLineBreak(%230DIV1-%230DIV1)%7Ci5%40e"
        ".insertLineBreak_"
        "hello%3Cdiv%3Ex%3Cbr%3Ey%3C%2Fdiv%3E%7C%232DIV1%7Cb11%40e.insertText%3Dy(DIV2-DIV2)%7Ci5%40e.insertText%"
        "3Dy_"
        "hello%3Cdiv%3Ex%3Cbr%3Ey%3Cbr%3E%3Cbr%3E%3C%2Fdiv%3E%7CDIV4%7Cb11%40e.insertLineBreak(%232DIV1-%232DIV1)"
        "%7Ci5%40e.insertLineBreak_"
        "hello%3Cdiv%3Ex%3Cbr%3Ey%3Cbr%3E%3Cbr%3E%3Cbr%3E%3C%2Fdiv%3E%7CDIV5%7Cb11%40e.insertLineBreak(DIV4-DIV4)"
        "%7Ci5%40e.insertLineBreak_"
        "hello%3Cdiv%3Ex%3Cbr%3Ey%3Cbr%3E%3Cbr%3Ez%3C%2Fdiv%3E%7C%235DIV1%7Cb11%40e.insertText%3Dz(DIV5-DIV5)%7Ci"
        "5%40e.insertText%3Dz_"
        "hello%3Cdiv%3Ex%3Cbr%3Ey%3Cbr%3E%3Cbr%3E%3Cbr%3E%3C%2Fdiv%3E%7CDIV5%7Cb11%40e.deleteContentBackward(%235"
        "DIV0-%235DIV1)%7Ci5%40e.deleteContentBackward_"
        "hello%3Cdiv%3Ex%3Cbr%3Ey%3Cbr%3E%3Cbr%3E%3C%2Fdiv%3E%7CDIV4%7Cb11%40e.deleteContentBackward(DIV4-DIV5)%7"
        "Ci5%40e.deleteContentBackward",
        "%3Cp%3Eone%3C%2Fp%3E%3Cp%3E%26nbsp%3Btwo%3C%2Fp%3E%3Cp%3Ethree%3C%2Fp%3E%7C%230P0%7Cb11%40e.insertParagr"
        "aph(%230P3-%230P3)%7Ci5%40e.insertParagraph_"
        "%3Cp%3Eone%20two%3C%2Fp%3E%3Cp%3Ethree%3C%2Fp%3E%7C%230P3%7Cb11%40e.deleteContentBackward(%230P3-P0)%7Ci"
        "5%40e.deleteContentBackward_"
        "%3Cp%3Eonetwo%3C%2Fp%3E%3Cp%3Ethree%3C%2Fp%3E%7C%230P3%7Cb11%40e.deleteContentForward(%230P3-%230P4)%7Ci"
        "5%40e.deleteContentForward_"
        "%3Cp%3Eonewo%3C%2Fp%3E%3Cp%3Ethree%3C%2Fp%3E%7C%230P3%7Cb11%40e.deleteContentForward(%230P3-%230P4)%7Ci5"
        "%40e.deleteContentForward",
        "%3Cp%3Eone%3C%2Fp%3E%3Cp%3E%3Cbr%3E%3C%2Fp%3E%3Cp%3Etwo%3C%2Fp%3E%7CP0%7Cb11%40e.insertParagraph(%230P3-"
        "%230P3)%7Ci5%40e.insertParagraph_"
        "%3Cp%3Eone%3C%2Fp%3E%3Cp%3Ex%3C%2Fp%3E%3Cp%3Etwo%3C%2Fp%3E%7C%230P1%7Cb11%40e.insertText%3Dx(P0-P0)%7Ci5"
        "%40e.insertText%3Dx_"
        "%3Cp%3Eone%3C%2Fp%3E%3Cp%3E%3Cbr%3E%3C%2Fp%3E%3Cp%3Etwo%3C%2Fp%3E%7CP0%7Cb11%40e.deleteContentBackward(%"
        "230P0-%230P1)%7Ci5%40e.deleteContentBackward_"
        "%3Cp%3Eone%3C%2Fp%3E%3Cp%3Etwo%3C%2Fp%3E%7C%230P3%7Cb11%40e.deleteContentBackward(%230P3-P0)%7Ci5%40e.de"
        "leteContentBackward_"
        "%3Cp%3Eonetwo%3C%2Fp%3E%7C%230P3%7Cb11%40e.deleteContentForward(%230P3-P0)%7Ci5%40e.deleteContentForward",
        "%3Cp%3Eonetwo%3C%2Fp%3E%7C%230P3%7Cb11%40e.deleteContentBackward(%230P3-P0)%7Ci5%40e.deleteContentBackwa"
        "rd_%3Cp%3Eonextwo%3C%2Fp%3E%7C%230P4%7Cb11%40e.insertText%3Dx(%230P3-%230P3)%7Ci5%40e.insertText%3Dx",
        "a%3Cb%3Eboxld%3C%2Fb%3Ec%7C%230B3%7Cb11%40e.insertText%3Dx(%230B2-%230B2)%7Ci5%40e.insertText%3Dx_"
        "a%3Cb%3Ebox%3C%2Fb%3E%3Cdiv%3E%3Cb%3Eld%3C%2Fb%3Ec%3C%2Fdiv%3E%7C%230B0%7Cb11%40e.insertParagraph(%230B3"
        "-%230B3)%7Ci5%40e.insertParagraph_"
        "a%3Cb%3Ebox%3C%2Fb%3E%3Cdiv%3E%3Cb%3Eyld%3C%2Fb%3Ec%3C%2Fdiv%3E%7C%230B1%7Cb11%40e.insertText%3Dy(%230B0"
        "-%230B0)%7Ci5%40e.insertText%3Dy",
        "a%3Cb%3Eboldx%3C%2Fb%3Ec%7C%230B5%7Cb11%40e.insertText%3Dx(%230B4-%230B4)%7Ci5%40e.insertText%3Dx",
        "%3Cp%3Eoxo%3C%2Fp%3E%7C%230P2%7Cb11%40e.insertText%3Dx(%230P1-%230P2)%7Ci5%40e.insertText%3Dx",
        "%7C%230P0-%230P3_"
        "%3Cp%3E%3Cbr%3E%3C%2Fp%3E%7CP0%7Cb11%40e.deleteContentForward(%230P0-%230P3)%7Ci5%40e.deleteContentForwa"
        "rd_%3Cp%3Ex%3C%2Fp%3E%7C%230P1%7Cb11%40e.insertText%3Dx(P0-P0)%7Ci5%40e.insertText%3Dx",
        "ac%7C%230DIV1%7Cb11%40e.deleteContentBackward(%230B0-%230B1)%7Ci5%40e.deleteContentBackward",
        "%3Cul%3E%3Cli%3Eone%3C%2Fli%3E%3Cli%3E%3Cbr%3E%3C%2Fli%3E%3Cli%3Etwo%3C%2Fli%3E%3C%2Ful%3E%7CLI0%7Cb11%4"
        "0e.insertParagraph(%230LI3-%230LI3)%7Ci5%40e.insertParagraph_"
        "%3Cul%3E%3Cli%3Eone%3C%2Fli%3E%3Cli%3Ex%3C%2Fli%3E%3Cli%3Etwo%3C%2Fli%3E%3C%2Ful%3E%7C%230LI1%7Cb11%40e."
        "insertText%3Dx(LI0-LI0)%7Ci5%40e.insertText%3Dx_"
        "%3Cul%3E%3Cli%3Eone%3C%2Fli%3E%3Cli%3Ex%3C%2Fli%3E%3Cli%3E%3Cbr%3E%3C%2Fli%3E%3Cli%3Etwo%3C%2Fli%3E%3C%2"
        "Ful%3E%7CLI0%7Cb11%40e.insertParagraph(%230LI1-%230LI1)%7Ci5%40e.insertParagraph_"
        "%3Cul%3E%3Cli%3Eone%3C%2Fli%3E%3Cli%3Ex%3C%2Fli%3E%3C%2Ful%3E%3Cdiv%3E%3Cbr%3E%3C%2Fdiv%3E%3Cul%3E%3Cli%"
        "3Etwo%3C%2Fli%3E%3C%2Ful%3E%7CDIV0%7Cb11%40e.insertParagraph(LI0-LI0)%7Ci5%40e.insertParagraph_"
        "%3Cul%3E%3Cli%3Eone%3C%2Fli%3E%3Cli%3Ex%3C%2Fli%3E%3C%2Ful%3E%3Cdiv%3Ey%3C%2Fdiv%3E%3Cul%3E%3Cli%3Etwo%3"
        "C%2Fli%3E%3C%2Ful%3E%7C%230DIV1%7Cb11%40e.insertText%3Dy(DIV0-DIV0)%7Ci5%40e.insertText%3Dy",
        "one%20two%26nbsp%3B%7C%230DIV8%7Cb11%40e.deleteWordBackward(%230DIV8-%230DIV13)%7Ci5%40e.deleteWordBackw"
        "ard_one%26nbsp%3B%7C%230DIV4%7Cb11%40e.deleteWordBackward(%230DIV4-%230DIV8)%7Ci5%40e.deleteWordBackward",
        "ab%7C%230DIV1%7Cb11%40e.deleteContentBackward(e1-e2)%7Ci5%40e.deleteContentBackward",
        "a%7C%230DIV1%7Cb11%40e.insertText%3Da(e0-e0)%7Ci5%40e.insertText%3Da_"
        "a%3Cdiv%3E%3Cbr%3E%3C%2Fdiv%3E%7CDIV0%7Cb11%40e.insertParagraph(%230DIV1-%230DIV1)%7Ci5%40e.insertParagr"
        "aph_a%3Cdiv%3Eb%3C%2Fdiv%3E%7C%230DIV1%7Cb11%40e.insertText%3Db(DIV0-DIV0)%7Ci5%40e.insertText%3Db_"
        "%7Ce0%7Cb11%40e.historyUndo(%230DIV1-%230DIV1)%7Ci5%40e.historyUndo_%7Ce0_"
        "a%3Cdiv%3Eb%3C%2Fdiv%3E%7C%230DIV1%7Cb11%40e.historyRedo(e0-e0)%7Ci5%40e.historyRedo",
        "%3Cdiv%3E%3Cbr%3E%3C%2Fdiv%3Ehello%7C%231DIV0%7Cb11%40e.insertParagraph(%230DIV0-%230DIV0)%7Ci5%40e.inse"
        "rtParagraph_"
        "%3Cdiv%3E%3Cbr%3E%3C%2Fdiv%3Exhello%7C%231DIV1%7Cb11%40e.insertText%3Dx(%231DIV0-%231DIV0)%7Ci5%40e.inse"
        "rtText%3Dx",
        "a%3Cdiv%3Eb%3Cbr%3Ecd%3C%2Fdiv%3E%7C%230DIV0%7Cb11%40e.insertParagraph(%230DIV1-%230DIV1)%7Ci5%40e.inser"
        "tParagraph",
        "ab%3Cbr%3Ec%3Cdiv%3Ed%3C%2Fdiv%3E%7C%230DIV0%7Cb11%40e.insertParagraph(%232DIV1-%232DIV1)%7Ci5%40e.inser"
        "tParagraph",
        "%3Ch1%3Eone%3C%2Fh1%3E%3Cdiv%3E%3Cbr%3E%3C%2Fdiv%3E%7CDIV0%7Cb11%40e.insertParagraph(%230H13-%230H13)%7C"
        "i5%40e.insertParagraph_"
        "%3Ch1%3Eone%3C%2Fh1%3E%3Cdiv%3Ex%3C%2Fdiv%3E%7C%230DIV1%7Cb11%40e.insertText%3Dx(DIV0-DIV0)%7Ci5%40e.ins"
        "ertText%3Dx",
        "%3Ch1%3Eo%3C%2Fh1%3E%3Ch1%3Ene%3C%2Fh1%3E%7C%230H10%7Cb11%40e.insertParagraph(%230H11-%230H11)%7Ci5%40e."
        "insertParagraph",
        "%3Cp%20id%3D%22q%22%20class%3D%22k%22%3Eo%3C%2Fp%3E%3Cp%20id%3D%22q%22%20class%3D%22k%22%3Ene%3C%2Fp%3E%"
        "7C%230P0%7Cb11%40e.insertParagraph(%230P1-%230P1)%7Ci5%40e.insertParagraph",
        "%7C%230P0%7Cb11%40e.deleteContentBackward(%230P0-%230P0)",
        "%7Ce0%7Cb11%40e.deleteContentBackward(e0-e0)_%7Ce0%7Cb11%40e.deleteContentForward(e0-e0)_"
        "%3Cdiv%3E%3Cbr%3E%3C%2Fdiv%3E%3Cdiv%3E%3Cbr%3E%3C%2Fdiv%3E%7CDIV0%7Cb11%40e.insertParagraph(e0-e0)%7Ci5%"
        "40e.insertParagraph_"
        "%3Cdiv%3E%3Cbr%3E%3C%2Fdiv%3E%3Cdiv%3E%3Cbr%3E%3C%2Fdiv%3E%3Cdiv%3E%3Cbr%3E%3C%2Fdiv%3E%7CDIV0%7Cb11%40e"
        ".insertParagraph(DIV0-DIV0)%7Ci5%40e.insertParagraph_"
        "%3Cdiv%3E%3Cbr%3E%3C%2Fdiv%3E%3Cdiv%3E%3Cbr%3E%3C%2Fdiv%3E%3Cdiv%3Ex%3C%2Fdiv%3E%7C%230DIV1%7Cb11%40e.in"
        "sertText%3Dx(DIV0-DIV0)%7Ci5%40e.insertText%3Dx",
        "aone%7C%230DIV1%7Cb11%40e.deleteContentBackward(%230DIV1-LI0)%7Ci5%40e.deleteContentBackward",
        "%3Cp%3Etwo%3C%2Fp%3E%7C%230P0%7Cb11%40e.deleteContentBackward(P0-P0)%7Ci5%40e.deleteContentBackward",
        "%3Cp%3Eo%3Cbr%3Ene%3C%2Fp%3E%7C%232P0%7Cb11%40e.insertLineBreak(%230P1-%230P1)%7Ci5%40e.insertLineBreak_"
        "%3Cp%3Eo%3Cbr%3Exne%3C%2Fp%3E%7C%232P1%7Cb11%40e.insertText%3Dx(%232P0-%232P0)%7Ci5%40e.insertText%3Dx_"
        "%3Cp%3Eo%3Cbr%3Ene%3C%2Fp%3E%7C%232P0%7Cb11%40e.deleteContentBackward(%232P0-%232P1)%7Ci5%40e.deleteCont"
        "entBackward_"
        "%3Cp%3Eone%3C%2Fp%3E%7C%230P1%7Cb11%40e.deleteContentBackward(P1-P2)%7Ci5%40e.deleteContentBackward",
        "%3Cp%3Etwo%3C%2Fp%3E%7C%230P0%7Cc3%40P%7Cb11%40P.deleteByCut(%230P0-%230P4)%7Ci5%40e.deleteByCut_"
        "%7C%230P3_"
        "%3Cp%3Etwoone%26nbsp%3B%3C%2Fp%3E%7C%230P7%7Cp5%40P%7Cb11%40P.insertFromPaste.dt(%230P3-%230P3)%7Ci5%40e"
        ".insertFromPaste.dt_"
        "%3Cp%3Etwo%3C%2Fp%3E%7C%230P3%7Cb11%40e.historyUndo(%230P7-%230P7)%7Ci5%40e.historyUndo_"
        "%3Cp%3Eone%20two%3C%2Fp%3E%7C%230P0-%230P4%7Cb11%40e.historyUndo(%230P3-%230P3)%7Ci5%40e.historyUndo",
        "%3Cp%3Eone%20%3Cb%3Ex%3C%2Fb%3E%20three%3C%2Fp%3E%7C%230B1%7Cb11%40e.insertText%3Dx(%230B0-%230B3)%7Ci5%"
        "40e.insertText%3Dx",
        "a%3Cdiv%3E%3Cbr%3E%3Cdiv%3Eb%3C%2Fdiv%3E%3C%2Fdiv%3E%7CDIV0%7Cb11%40e.insertParagraph(%230DIV1-%230DIV1)"
        "%7Ci5%40e.insertParagraph_"
        "a%3Cdiv%3Ex%3Cbr%3E%3Cdiv%3Eb%3C%2Fdiv%3E%3C%2Fdiv%3E%7C%230DIV1%7Cb11%40e.insertText%3Dx(DIV0-DIV0)%7Ci"
        "5%40e.insertText%3Dx",
        "%3Cul%3E%3Cli%3Eone%3C%2Fli%3E%3Cli%3E%3Cbr%3E%3Cul%3E%3Cli%3Ein%3C%2Fli%3E%3C%2Ful%3E%3C%2Fli%3E%3C%2Fu"
        "l%3E%7CLI0%7Cb11%40e.insertParagraph(%230LI3-%230LI3)%7Ci5%40e.insertParagraph_"
        "%3Cul%3E%3Cli%3Eone%3C%2Fli%3E%3Cli%3Ex%3Cbr%3E%3Cul%3E%3Cli%3Ein%3C%2Fli%3E%3C%2Ful%3E%3C%2Fli%3E%3C%2F"
        "ul%3E%7C%230LI1%7Cb11%40e.insertText%3Dx(LI0-LI0)%7Ci5%40e.insertText%3Dx",
        "%3Cdiv%3E%3Cbr%3E%3C%2Fdiv%3E%7CDIV0%7Cb11%40e.insertParagraph(LI0-LI0)%7Ci5%40e.insertParagraph_"
        "%3Cdiv%3Ex%3C%2Fdiv%3E%7C%230DIV1%7Cb11%40e.insertText%3Dx(DIV0-DIV0)%7Ci5%40e.insertText%3Dx",
        "%3Cul%3E%3Cli%3Eone%3C%2Fli%3E%3Cul%3E%3Cli%3Ein%3C%2Fli%3E%3C%2Ful%3E%3Cli%3E%3Cbr%3E%3C%2Fli%3E%3Cli%3"
        "Ez%3C%2Fli%3E%3C%2Ful%3E%7CLI0%7Cb11%40e.insertParagraph(LI0-LI0)%7Ci5%40e.insertParagraph",
        "%3Cp%3Eonetwo%3C%2Fp%3Ethree%7C%230P3%7Cb11%40e.deleteContentBackward(%230P3-%231DIV0)%7Ci5%40e.deleteCo"
        "ntentBackward",
        "%3Cp%3Eone%3Cb%3Ex%3C%2Fb%3E%3C%2Fp%3E%3Cp%3E%3Cb%3Ey%3C%2Fb%3E%3C%2Fp%3E%7C%230P3%7Cb11%40e.deleteConte"
        "ntBackward(%230P3-P0)%7Ci5%40e.deleteContentBackward",
        "%3Cp%3E%3Cbr%3E%3C%2Fp%3E%7CP0%7Cb11%40e.deleteContentBackward(%230P0-%230P1)%7Ci5%40e.deleteContentBack"
        "ward_%7Ce0%7Cb11%40e.deleteContentBackward(P0-P0)%7Ci5%40e.deleteContentBackward_"
        "x%7C%230DIV1%7Cb11%40e.insertText%3Dx(e0-e0)%7Ci5%40e.insertText%3Dx",
        "%3Cdiv%3E%3Cp%3Eab%3C%2Fp%3E%3C%2Fdiv%3E%3Cdiv%3E%3Cp%3Ec%3C%2Fp%3E%3C%2Fdiv%3E%7C%230P1%7Cb11%40e.delet"
        "eContentBackward(%230P1-P0)%7Ci5%40e.deleteContentBackward",
        "%3Cp%3Ea%3Cb%3Eb%3C%2Fb%3E%3C%2Fp%3E%3Cp%3E%3Cb%3E%3Cbr%3E%3C%2Fb%3E%3C%2Fp%3E%7CB0%7Cb11%40e.insertPara"
        "graph(%230B1-%230B1)%7Ci5%40e.insertParagraph_"
        "%3Cp%3Ea%3Cb%3Eb%3C%2Fb%3E%3C%2Fp%3E%3Cp%3E%3Cb%3Ex%3C%2Fb%3E%3C%2Fp%3E%7C%230B1%7Cb11%40e.insertText%3D"
        "x(B0-B0)%7Ci5%40e.insertText%3Dx",
        "%3Cp%3E%3Ca%20href%3D%22x%22%3Eb%3C%2Fa%3Ex%3C%2Fp%3E%7C%231P1%7Cb11%40e.insertText%3Dx(%230A1-%230A1)%7"
        "Ci5%40e.insertText%3Dx",
        "%3Cp%3Eqx%3Ca%20href%3D%22x%22%3Eb%3C%2Fa%3E%3C%2Fp%3E%7C%230P2%7Cb11%40e.insertText%3Dx(%230P1-%230P1)%"
        "7Ci5%40e.insertText%3Dx",
        "%3Cpre%3Ea%3Cbr%3Eb%3C%2Fpre%3E%7C%232PRE0%7Cb11%40e.insertParagraph(%230PRE1-%230PRE1)%7Ci5%40e.insertP"
        "aragraph_"
        "%3Cpre%3Ea%3Cbr%3Exb%3C%2Fpre%3E%7C%232PRE1%7Cb11%40e.insertText%3Dx(%232PRE0-%232PRE0)%7Ci5%40e.insertT"
        "ext%3Dx",
        "%3Cdiv%20style%3D%22white-space%3Apre-wrap%22%3Eab%20%3C%2Fdiv%3E%7C%230DIV3%7Cb11%40e.insertText%3D%20("
        "%230DIV2-%230DIV2)%7Ci5%40e.insertText%3D%20_"
        "%3Cdiv%20style%3D%22white-space%3Apre-wrap%22%3Eab%20%20%3C%2Fdiv%3E%7C%230DIV4%7Cb11%40e.insertText%3D%"
        "20(%230DIV3-%230DIV3)%7Ci5%40e.insertText%3D%20_"
        "%3Cdiv%20style%3D%22white-space%3Apre-wrap%22%3Eab%20%20c%3C%2Fdiv%3E%7C%230DIV5%7Cb11%40e.insertText%3D"
        "c(%230DIV4-%230DIV4)%7Ci5%40e.insertText%3Dc_"
        "%3Cdiv%20style%3D%22white-space%3Apre-wrap%22%3Eab%20%20c%3C%2Fdiv%3E%3Cdiv%20style%3D%22white-space%3Ap"
        "re-wrap%22%3E%3Cbr%3E%3C%2Fdiv%3E%7CDIV0%7Cb11%40e.insertParagraph(%230DIV5-%230DIV5)%7Ci5%40e.insertPar"
        "agraph_"
        "%3Cdiv%20style%3D%22white-space%3Apre-wrap%22%3Eab%20%20c%3C%2Fdiv%3E%3Cdiv%20style%3D%22white-space%3Ap"
        "re-wrap%22%3E%20%3C%2Fdiv%3E%7C%230DIV1%7Cb11%40e.insertText%3D%20(DIV0-DIV0)%7Ci5%40e.insertText%3D%20_"
        "%3Cdiv%20style%3D%22white-space%3Apre-wrap%22%3Eab%20%20c%3C%2Fdiv%3E%3Cdiv%20style%3D%22white-space%3Ap"
        "re-wrap%22%3E%20%0A%0A%3C%2Fdiv%3E%7C%232DIV0%7Cb11%40e.insertLineBreak(%230DIV1-%230DIV1)%7Ci5%40e.inse"
        "rtLineBreak_"
        "%3Cdiv%20style%3D%22white-space%3Apre-wrap%22%3Eab%20%20c%3C%2Fdiv%3E%3Cdiv%20style%3D%22white-space%3Ap"
        "re-wrap%22%3E%20%0Ad%3C%2Fdiv%3E%7C%232DIV1%7Cb11%40e.insertText%3Dd(%232DIV0-%232DIV0)%7Ci5%40e.insertT"
        "ext%3Dd",
        "%7C%230TD0%7Cb11%40e.deleteContentBackward(%230TD2-TD0)",
        "a%26nbsp%3B%20c%7C%230DIV2%7Cb11%40e.deleteContentBackward(%230DIV2-%230DIV3)%7Ci5%40e.deleteContentBack"
        "ward_a%20d%20c%7C%230DIV3%7Cb11%40e.insertText%3Dd(%230DIV2-%230DIV2)%7Ci5%40e.insertText%3Dd",
        "a%26nbsp%3B%3Cdiv%3Eb%3C%2Fdiv%3E%7C%230DIV0%7Cb11%40e.insertParagraph(%230DIV2-%230DIV2)%7Ci5%40e.inser"
        "tParagraph",
        "%3Cp%3Ex%3C%2Fp%3E%3Cdiv%3E%3Cbr%3E%3C%2Fdiv%3Etail%7C%232DIV0%7Cb11%40e.insertParagraph(%231DIV0-%231DI"
        "V0)%7Ci5%40e.insertParagraph_"
        "%3Cp%3Ex%3C%2Fp%3E%3Cdiv%3E%3Cbr%3E%3C%2Fdiv%3Eytail%7C%232DIV1%7Cb11%40e.insertText%3Dy(%232DIV0-%232DI"
        "V0)%7Ci5%40e.insertText%3Dy",
        "a%3Cbr%3E%3Cbr%3E%3Cdiv%3Eb%3C%2Fdiv%3E%7C%230DIV0%7Cb11%40e.insertParagraph(%232DIV0-%232DIV0)%7Ci5%40e"
        ".insertParagraph_"
        "a%3Cbr%3E%3Cbr%3E%3Cdiv%3Eyb%3C%2Fdiv%3E%7C%230DIV1%7Cb11%40e.insertText%3Dy(%230DIV0-%230DIV0)%7Ci5%40e"
        ".insertText%3Dy",
        "%3Cp%3Ea%3Cbr%3E%3Cbr%3E%3Cbr%3Ec%3C%2Fp%3E%7CP3%7Cb11%40e.insertParagraph(P2-P2)%7Ci5%40e.insertParagra"
        "ph_"
        "%3Cp%3Ea%3Cbr%3E%3Cbr%3Ey%3Cbr%3Ec%3C%2Fp%3E%7C%233P1%7Cb11%40e.insertText%3Dy(P3-P3)%7Ci5%40e.insertTex"
        "t%3Dy",
        "%3Cp%3Ea%3Cbr%3E%3Cbr%3Ec%3C%2Fp%3E%7CP2%7Cb11%40e.deleteContentBackward(%232P0-%232P1)%7Ci5%40e.deleteC"
        "ontentBackward_"
        "%3Cp%3Ea%3Cbr%3Ey%3Cbr%3Ec%3C%2Fp%3E%7C%232P1%7Cb11%40e.insertText%3Dy(P2-P2)%7Ci5%40e.insertText%3Dy",
        "%0A%20%3Cp%3Eabcd%3C%2Fp%3E%0A%7C%230P2%7Cb11%40e.deleteContentBackward(%230P2-P0)%7Ci5%40e.deleteConten"
        "tBackward",
        "%3Cp%3Eab%3C%2Fp%3E%7C%230P1%7Cb11%40e.deleteContentBackward(%230P1-P0)%7Ci5%40e.deleteContentBackward_"
        "%3Cp%3Eaxb%3C%2Fp%3E%7C%230P2%7Cb11%40e.insertText%3Dx(%230P1-%230P1)%7Ci5%40e.insertText%3Dx_"
        "%3Cp%3Ea%3C%2Fp%3E%3Cp%3Eb%3C%2Fp%3E%7C%230P0%7Cb11%40e.historyUndo(%230P2-%230P2)%7Ci5%40e.historyUndo_"
        "%7C%230P0_%3Cp%3Eaxb%3C%2Fp%3E%7C%230P2%7Cb11%40e.historyRedo(%230P0-%230P0)%7Ci5%40e.historyRedo",
        "%3Cp%3Ea%3C%2Fp%3E%3Cp%3Eb%3C%2Fp%3E%7C%230P0%7Cb11%40e.insertParagraph(%230P1-%230P1)%7Ci5%40e.insertPa"
        "ragraph_"
        "%3Cp%3Ea%3C%2Fp%3E%3Cp%3E%3Cbr%3E%3C%2Fp%3E%7CP0%7Cb11%40e.deleteContentForward(%230P0-%230P1)%7Ci5%40e."
        "deleteContentForward_%3Cp%3Eab%3C%2Fp%3E%7C%230P1%7Cb11%40e.historyUndo(P0-P0)%7Ci5%40e.historyUndo",
    };
    static char name[COUNTOF(R)][24], addr[COUNTOF(R)][24];
    Probe rows[COUNTOF(R)];

    for (size_t i = 0; i < COUNTOF(R); i++) {
        const char *w = NULL;
        int t = 1;

        snprintf(name[i], sizeof name[i], "rich-%zu", i);
        snprintf(addr[i], sizeof addr[i], "/api/rich/%zu", i);
        fold_row(&t, &w, g_rich_handed > 0, "NOT REACHED: the document never asked for the person's first key");
        fold_row(&t, &w, param_value_only_undriven(js, addr[i], "v", R[i]), "a case's events or values are not Chrome's");
        rows[i] = (Probe){ name[i], t, "/api/rich/", SESS_EXPLORE, w };
    }
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_richkeys);
TF_HOST(richkeys, .docs = TF_HOST_DOCS("richkeys"), .person_world = true, .act = richkeys_act);
