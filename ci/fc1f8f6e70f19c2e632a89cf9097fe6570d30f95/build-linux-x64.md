# linux build
runner: Linux X64 (ubuntu24 20261129.29.1)
revision: fc1f8f6e70f19c2e632a89cf9097fe6570d30f95
run: https://github.com/NDevTK/APIClient/actions/runs/50906633595 attempt 1

## toolchain
command: bash -c clang --version | head -1; llvm-ar --version | grep -m1 version;
  engine/.work/emsdk/upstream/emscripten/emcc --version | head -1; rustc -vV; node --version; cmake --version | head -1;
  ninja --version
exit: 0
seconds: 0
```
Ubuntu clang version 18.1.3 (1ubuntu1)
Ubuntu LLVM version 18.1.3
shared:INFO: (Emscripten: Running sanity checks)
emcc (Emscripten gcc/clang-like replacement + linker emulating GNU ld) 6.0.13 (e13ee988ce3d87a738dd8f3661d02223308c412a)
rustc 1.97.0 (2d8144b78 2026-07-07)
binary: rustc
commit-hash: 2d8144b7880597b6e6d3dfd63a9a9efae3f533d3
commit-date: 2026-07-07
host: x86_64-unknown-linux-gnu
release: 1.97.0
LLVM version: 22.1.6
v22.23.5
cmake version 3.31.6
1.13.2
```

## apparmor profile
command: sudo bash host/sandbox/apparmor/install.sh /home/runner/work/APIClient/APIClient/engine/host/out/** /home/runner/work/_temp/built/*
exit: 0
seconds: 0
```
```

## build
command: node engine/build.mjs release native-host
exit: 0
seconds: 1424
```
P      X| }                                                                                                                                                                                                 ~                                     ^~~~~~~~~~~~~~~}
, {.ty/home/runner/work/APIClient/APIClient/engine/lexbor/source/lexbor/css/property/res.hp:e403 :=131 :L Xwarning: Bimplicit conversion from enumeration type 'lxb_css_unit_absolute_t' to different enumeration type 'lxb_css_unit_t' [-Wenum-conversion]_
CSS_VALUE__LENGTH, .u.length = {.n  u403m |   =   0 ,  &.(ilsx_bf_lcosast_ p=r ofpaelrstey,_ b.ourndietr _=r aLdXiBu_sC_StS)_ U{N.IhT _=P X{}{}.,t y{p.et y=p eL X=B _LCXSBS__CVSASL_UVEA_L_ULEE_N_GLTEHN,G T.Hu,. l.eun.gltehn g=t h{ .=n u{m. n=u m0 ,=  .0i,s _.filso_aftl o=a tf a=l sfea,l s.eu,n i.tu n=i tL X=B _LCXSBS__CUSNSI_TU_NPIXT}_}P,X }{}.}t}y,p
e       | =                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                 ~                                     ^~~~~~~~~~~~~~~ 
LXB_C/home/runner/work/APIClient/APIClient/engine/lexbor/source/lexbor/css/property/res.hS:S403_:V643A:L Uwarning: Eimplicit conversion from enumeration type 'lxb_css_unit_absolute_t' to different enumeration type 'lxb_css_unit_t' [-Wenum-conversion]_
_LENGTH, .u.length = {.num = 0, .is  _403f | l o a t   =& (flaxlbs_ec,s s._upnriotp e=r tLyX_Bb_oCrSdSe_rU_NrIaTd_iPuXs}_}t,)  {{..thy p=e  {={ .LtXyBp_eC S=S _LVXABL_UCES_S__LVEANLGUTEH_,_ L.EuN.GlTeHn,g t.hu .=l e{n.gntuhm  ==  {0.,n u.mi s=_ f0l,o a.ti s=_ fflaolaste ,=  .fuanliste ,=  .LuXnBi_tC S=S _LUXNBI_TC_SPSX_}U}N,I T{_.PtXy}p}e,  ={ .LtXyBp_eC S=S _LVXABL_UCES_S__LVEANLGUTEH_,_ L.EuN.GlTeHn,g t.hu .=l e{n.gntuhm  ==  {0.,n u.mi s=_ f0l,o a.ti s=_ fflaolaste ,=  .fuanliste ,=  .LuXnBi_tC S=S _LUXNBI_TC_SPSX_}U}N}I,T _.PvX }=} ,{ {{..ttyyppee  ==  LLXXBB__CCSSSS__VVAALLUUEE____LLEENNGGTTHH,,  ..uu..lleennggtthh  ==  {{..nnuumm  ==  00,,  ..iiss__ffllooaatt  ==  ffaallssee,,  ..uunniitt  ==  LLXXBB__CCSSSS__UUNNIITT__PPXX}}}},,  {{..ttyyppee  ==  LLXXBB__CCSSSS__VVAALLUUEE____LLEENNGGTTHH,,  ..uu..lleennggtthh  ==  {{..nnuumm  ==  00,,  ..iiss__ffllooaatt  ==  ffaallssee,,  ..uunniitt  ==  LLXXBB__CCSSSS__UUNNIITT__PPXX}}}},} ,{ ..tvy p=e  {={ .LtXyBp_eC S=S _LVXABL_UCES_S__LVEANLGUTEH_,_ L.EuN.GlTeHn,g t.hu .=l e{n.gntuhm  ==  {0.,n u.mi s=_ f0l,o a.ti s=_ fflaolaste ,=  .fuanliste ,=  .LuXnBi_tC S=S _LUXNBI_TC_SPSX_}U}N,I T{_.PtXy}p}e,  ={ .LtXyBp_eC S=S _LVXABL_UCES_S__LVEANLGUTEH_,_ L.EuN.GlTeHn,g t.hu .=l e{n.gntuhm  ==  {0.,n u.mi s=_ f0l,o a.ti s=_ fflaolaste ,=  .fuanliste ,=  .LuXnBi_tC S=S _LUXNBI_TC_SPSX_}U}N}I}T,_
P      X| }                                                                                            ~                                     ^~~~~~~~~~~~~~~}
, {.type = LXB_CSS_VALUE__/home/runner/work/APIClient/APIClient/engine/lexbor/source/lexbor/css/property/res.hL:E382N:G249T:H ,warning:  implicit conversion from enumeration type 'lxb_css_unit_absolute_t' to different enumeration type 'lxb_css_unit_t' [-Wenum-conversion].
u.length = {.n  u382m |   =   0 ,  &.(ilsx_bf_lcosast_ p=r ofpaelrstey,_ b.ourndietr _=b oLtXtBo_mC_SrSi_gUhNtI_Tr_aPdXi}u}s,_ t{). t{y.phe  ==  {L.XtBy_pCeS S=_ VLAXLBU_EC_S_SL_EVNAGLTUHE,_ _.LuE.NlGeTnHg,t h. u=. l{e.nngutmh  ==  0{,. n.uims _=f l0o,a t. i=s _ffallosaet,  =. ufnailts e=,  L.XuBn_iCtS S=_ ULNXIBT__CPSXS}_}U}N}I,T
_      P| X                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                            ~                                     ^~~~~~~~~~~~~~~}
}, .v/home/runner/work/APIClient/APIClient/engine/lexbor/source/lexbor/css/property/res.h :=403 :{542.:t ywarning: pimplicit conversion from enumeration type 'lxb_css_unit_absolute_t' to different enumeration type 'lxb_css_unit_t' [-Wenum-conversion]e
 = LXB_CSS_VALUE__LENGTH, .u.length   403= |   { . n u m& (=l x0b,_ c.siss__pfrloopaetr t=y _fbaolrsdee,r _.ruandiitu s=_ tL)X B{_.ChS S=_ U{N{I.Tt_yPpXe} }=} ,L XNBU_LCLS,S _0V,A LNUUEL_L_,L ENNUGLTLH,,  N.UuL.Ll,e n0g}t,h
       =|                                                                                                                                                                                                                    ~                                     ^~~~~~~~~~~~~~~{
.num =/home/runner/work/APIClient/APIClient/engine/lexbor/source/lexbor/css/property/res.h :0382,: 143.:i swarning: _implicit conversion from enumeration type 'lxb_css_unit_absolute_t' to different enumeration type 'lxb_css_unit_t' [-Wenum-conversion]f
loat = false,   382. | u n i t   =& (LlXxBb__CcSsSs__UpNrIoTp_ePrXt}y}_,b o{r.dteyrp_eb o=t tLoXmB__rCiSgSh_tV_ArLaUdEi_u_sL_EtN)G T{H.,h  .=u .{l.etnygpteh  ==  L{X.Bn_uCmS S=_ V0A,L U.Ei_s__LfElNoGaTtH ,=  .fua.llseen,g t.hu n=i t{ .=n uLmX B=_ C0S,S _.UiNsI_Tf_lPoXa}t} ,=  {f.atlyspee,  =. uLnXiBt_ C=S SL_XVBA_LCUSES___ULNEINTG_TPHX,} }.,u ..lve n=g t{h. t=y p{e. n=u mL X=B _0C,S S._iVsA_LfUlEo_a_tL E=N GfTaHl,s e.,u ..luennigtt h=  =L X{B._nCuSmS _=U N0I,T _.PiXs}_}f,l o{a.tt y=p ef a=l sLeX,B _.CuSnSi_tV A=L ULEX_B__LCESNSG_TUHN,I T._uP.Xl}e}n}g,t hN U=L L{,. n0u,m  N=U L0L,,  .NiUsL_Lf,l oNaUtL L=,  f0a}l,s
e      ,|                                                                                                          ~                                     ^~~~~~~~~~~~~~~.
unit /home/runner/work/APIClient/APIClient/engine/lexbor/source/lexbor/css/property/res.h=: 379L:X248B:_ Cwarning: Simplicit conversion from enumeration type 'lxb_css_unit_absolute_t' to different enumeration type 'lxb_css_unit_t' [-Wenum-conversion]S
_UNIT_PX}}},   .379v |   =   { { .&t(ylpxeb _=c sLsX_Bp_rCoSpSe_rVtAyL_UbEo_r_dLeErN_GbToHt,t o.mu_.lleefntg_trha d=i u{s._ntu)m  {=. h0 ,=  .{i.st_yfpleo a=t  L=X Bf_aClSsSe_,V A.LuUnEi_t_ L=E NLGXTBH_,C S.Su_.UlNeInTg_tPhX }=} ,{ .{n.utmy p=e  0=,  L.XiBs__CfSlSo_aVtA L=U Ef_a_lLsEeN,G T.Hu,n i.tu .=l eLnXgBt_hC S=S _{U.NnIuTm_ P=X }0},,  ..ivs _=f l{o.atty p=e  f=a lLsXeB,_ C.SuSn_iVtA L=U EL_X_BL_ECNSGST_HU,N I.Tu_.PlXe}n}g,t h{ .=t y{p.en u=m  L=X B0_,C S.Si_sV_AfLlUoEa_t_ L=E NfGaTlHs,e ,. u..ulneintg t=h  L=X B{_.CnSuSm_ U=N I0T,_ P.Xi}s}_}f,l oNaUtL L=,  f0a,l sNeU,L L.,u nNiUtL L=,  LNXUBL_LC,S S0_}U,N
I      T| _                                                                                                                                                                                                                 ~                                     ^~~~~~~~~~~~~~~P
X}},/home/runner/work/APIClient/APIClient/engine/lexbor/source/lexbor/css/property/res.h :{379.:t142y:p ewarning:  implicit conversion from enumeration type 'lxb_css_unit_absolute_t' to different enumeration type 'lxb_css_unit_t' [-Wenum-conversion]=
 LXB_CSS_VAL  U379E | _ _ L E N G&T(Hl,x b._uc.slse_npgrtohp e=r t{y._nbuomr d=e r0_,b o.titso_mf_lloeaftt _=r afdailusse_,t ). u{n.iht  ==  {L.XtBy_pCeS S=_ ULNXIBT__CPSXS}_}V}A}L,U
E      _| _                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                       ~                                     ^~~~~~~~~~~~~~~L
ENGTH, /home/runner/work/APIClient/APIClient/engine/lexbor/source/lexbor/css/property/res.h.:u403.:l434e:n gwarning: timplicit conversion from enumeration type 'lxb_css_unit_absolute_t' to different enumeration type 'lxb_css_unit_t' [-Wenum-conversion]h
 = {.num = 0, .is_float = false, .u  n403i | t   =   L X&B(_lCxSbS__cUsNsI_Tp_rPoXp}e}r,t y._vb o=r d{e.rt_yrpaed i=u sL_XtB)_ C{S.Sh_ V=A L{U{E._t_yLpEeN G=T HL,X B._uC.SlSe_nVgAtLhU E=_ _{L.EnNuGmT H=,  0.,u ..liesn_gftlho a=t  {=. nfuaml s=e ,0 ,. u.niist_ f=l oLaXtB _=C SfSa_lUsNeI,T _.PuXn}i}t} ,=  NLUXLBL_,C S0S,_ UNNUILTL_,P XN}U}L,L ,{ .NtUyLpLe,  =0 }L,X
B      _| C                                                                                                       ~                                     ^~~~~~~~~~~~~~~S
S_VALUE__LENGTH, .u/home/runner/work/APIClient/APIClient/engine/lexbor/source/lexbor/css/property/res.h.:l367e:n123g:t hwarning:  implicit conversion from enumeration type 'lxb_css_unit_absolute_t' to different enumeration type 'lxb_css_unit_t' [-Wenum-conversion]=
 {.num =   0367, |   . i s _ f&l(olaxtb _=c sfsa_lpsreo,p e.rutnyi_tb l=o cLkX_Bs_iCzSeS__tU)N I{T._tPyXp}e} ,=  {L.XtBy_pCeS S=_ BLLXOBC_KC_SSSI_ZVEA_LAUUET_O_,L E.NuG.TlHe,n g.tuh. l=e n{g.tnhu m=  ={ .0n,u m. i=s _0f,l o.aits _=f lfoaalts e=,  f.aulnsiet,  =. uLnXiBt_ C=S SL_XUBN_ICTS_SP_XU}N}I,T _NPUXL}L},,  0{,. tNyUpLeL ,=  NLUXLBL_,C SNSU_LVLA,L U0E}_,_
L      E| N                                                                                    ~                                     ^~~~~~~~~~~~~~~G
TH, .u.leng/home/runner/work/APIClient/APIClient/engine/lexbor/source/lexbor/css/property/res.ht:h361 :=129 :{ .warning: nimplicit conversion from enumeration type 'lxb_css_unit_absolute_t' to different enumeration type 'lxb_css_unit_t' [-Wenum-conversion]u
m = 0, .i  s361_ | f l o a t  &=( lfxabl_sces,s _.purnoipte r=t yL_XbBa_sCeSlSi_nUeN_IsTh_iPfXt}_}t}),  {..vt y=p e{ {=. tLyXpBe_ C=S SL_XVBA_LCUSES___VLAELNUGET_H_,L E.NuG T=H ,{ ..lue.nlgetnhg t=h  {=. n{u.mn u=m  0=,  0.,i s._ifsl_ofalto a=t  f=a lfsael,s e.,u n.iutn i=t  L=X BL_XCBS_SC_SUSN_IUTN_IPTX_}P}X}},} ,N U{L.Lt,y p0e,  =N ULLXLB,_ CNSUSL_LV,A LNUUEL_L_,L E0N}G,T
H      ,|                                                                                            ~                                     ^~~~~~~~~~~~~~~.
u.length = {.num = 0, .is_float = false, .unit = LXB_CSS_UNIT_PX}}, {.type = LXB_CSS_VALUE__LENGTH, .u.length = {.num = 0, .is_float = false, .unit = LXB_CSS_UNIT_PX}}, {.type = LXB_CSS_VALUE__LENGTH, .u.length = {.num = 0, .is_float = false, .unit = LXB_CSS_UNIT_PX}}}},
      |                                                                                                                                                                                                                                                                                                                                                                                                            ~                                     ^~~~~~~~~~~~~~~
/home/runner/work/APIClient/APIClient/engine/lexbor/source/lexbor/css/property/res.h:403:333: warning: implicit conversion from enumeration type 'lxb_css_unit_absolute_t' to different enumeration type 'lxb_css_unit_t' [-Wenum-conversion]
  403 |      &(lxb_css_property_border_radius_t) {.h = {{.type = LXB_CSS_VALUE__LENGTH, .u.length = {.num = 0, .is_float = false, .unit = LXB_CSS_UNIT_PX}}, {.type = LXB_CSS_VALUE__LENGTH, .u.length = {.num = 0, .is_float = false, .unit = LXB_CSS_UNIT_PX}}, {.type = LXB_CSS_VALUE__LENGTH, .u.length = {.num = 0, .is_float = false, .unit = LXB_CSS_UNIT_PX}}, {.type = LXB_CSS_VALUE__LENGTH, .u.length = {.num = 0, .is_float = false, .unit = LXB_CSS_UNIT_PX}}}, .v = {{.type = LXB_CSS_VALUE__LENGTH, .u.length = {.num = 0, .is_float = false, .unit = LXB_CSS_UNIT_PX}}, {.type = LXB_CSS_VALUE__LENGTH, .u.length = {.num = 0, .is_float = false, .unit = LXB_CSS_UNIT_PX}}, {.type = LXB_CSS_VALUE__LENGTH, .u.length = {.num = 0, .is_float = false, .unit = LXB_CSS_UNIT_PX}}, {.type = LXB_CSS_VALUE__LENGTH, .u.length = {.num = 0, .is_float = false, .unit = LXB_CSS_UNIT_PX}}}},
      |                                                                                                                                                                                                                                                                                                       ~                                     ^~~~~~~~~~~~~~~
/home/runner/work/APIClient/APIClient/engine/lexbor/source/lexbor/css/property/res.h:403:232: warning: implicit conversion from enumeration type 'lxb_css_unit_absolute_t' to different enumeration type 'lxb_css_unit_t' [-Wenum-conversion]
  403 |      &(lxb_css_property_border_radius_t) {.h = {{.type = LXB_CSS_VALUE__LENGTH, .u.length = {.num = 0, .is_float = false, .unit = LXB_CSS_UNIT_PX}}, {.type = LXB_CSS_VALUE__LENGTH, .u.length = {.num = 0, .is_float = false, .unit = LXB_CSS_UNIT_PX}}, {.type = LXB_CSS_VALUE__LENGTH, .u.length = {.num = 0, .is_float = false, .unit = LXB_CSS_UNIT_PX}}, {.type = LXB_CSS_VALUE__LENGTH, .u.length = {.num = 0, .is_float = false, .unit = LXB_CSS_UNIT_PX}}}, .v = {{.type = LXB_CSS_VALUE__LENGTH, .u.length = {.num = 0, .is_float = false, .unit = LXB_CSS_UNIT_PX}}, {.type = LXB_CSS_VALUE__LENGTH, .u.length = {.num = 0, .is_float = false, .unit = LXB_CSS_UNIT_PX}}, {.type = LXB_CSS_VALUE__LENGTH, .u.length = {.num = 0, .is_float = false, .unit = LXB_CSS_UNIT_PX}}, {.type = LXB_CSS_VALUE__LENGTH, .u.length = {.num = 0, .is_float = false, .unit = LXB_CSS_UNIT_PX}}}},
      |                                                                                                                                                                                                  ~                                     ^~~~~~~~~~~~~~~
/home/runner/work/APIClient/APIClient/engine/lexbor/source/lexbor/css/property/res.h:403:131: warning: implicit conversion from enumeration type 'lxb_css_unit_absolute_t' to different enumeration type 'lxb_css_unit_t' [-Wenum-conversion]
  403 |      &(lxb_css_property_border_radius_t) {.h = {{.type = LXB_CSS_VALUE__LENGTH, .u.length = {.num = 0, .is_float = false, .unit = LXB_CSS_UNIT_PX}}, {.type = LXB_CSS_VALUE__LENGTH, .u.length = {.num = 0, .is_float = false, .unit = LXB_CSS_UNIT_PX}}, {.type = LXB_CSS_VALUE__LENGTH, .u.length = {.num = 0, .is_float = false, .unit = LXB_CSS_UNIT_PX}}, {.type = LXB_CSS_VALUE__LENGTH, .u.length = {.num = 0, .is_float = false, .unit = LXB_CSS_UNIT_PX}}}, .v = {{.type = LXB_CSS_VALUE__LENGTH, .u.length = {.num = 0, .is_float = false, .unit = LXB_CSS_UNIT_PX}}, {.type = LXB_CSS_VALUE__LENGTH, .u.length = {.num = 0, .is_float = false, .unit = LXB_CSS_UNIT_PX}}, {.type = LXB_CSS_VALUE__LENGTH, .u.length = {.num = 0, .is_float = false, .unit = LXB_CSS_UNIT_PX}}, {.type = LXB_CSS_VALUE__LENGTH, .u.length = {.num = 0, .is_float = false, .unit = LXB_CSS_UNIT_PX}}}},
      |                                                                                             ~                                     ^~~~~~~~~~~~~~~
/home/runner/work/APIClient/APIClient/engine/lexbor/source/lexbor/css/property/res.h:382:249: warning: implicit conversion from enumeration type 'lxb_css_unit_absolute_t' to different enumeration type 'lxb_css_unit_t' [-Wenum-conversion]
  382 |      &(lxb_css_property_border_bottom_right_radius_t) {.h = {.type = LXB_CSS_VALUE__LENGTH, .u.length = {.num = 0, .is_float = false, .unit = LXB_CSS_UNIT_PX}}, .v = {.type = LXB_CSS_VALUE__LENGTH, .u.length = {.num = 0, .is_float = false, .unit = LXB_CSS_UNIT_PX}}}, NULL, 0, NULL, NULL, NULL, 0},
      |                                                                                                                                                                                                                   ~                                     ^~~~~~~~~~~~~~~
/home/runner/work/APIClient/APIClient/engine/lexbor/source/lexbor/css/property/res.h:382:143: warning: implicit conversion from enumeration type 'lxb_css_unit_absolute_t' to different enumeration type 'lxb_css_unit_t' [-Wenum-conversion]
  382 |      &(lxb_css_property_border_bottom_right_radius_t) {.h = {.type = LXB_CSS_VALUE__LENGTH, .u.length = {.num = 0, .is_float = false, .unit = LXB_CSS_UNIT_PX}}, .v = {.type = LXB_CSS_VALUE__LENGTH, .u.length = {.num = 0, .is_float = false, .unit = LXB_CSS_UNIT_PX}}}, NULL, 0, NULL, NULL, NULL, 0},
      |                                                                                                         ~                                     ^~~~~~~~~~~~~~~
/home/runner/work/APIClient/APIClient/engine/lexbor/source/lexbor/css/property/res.h:379:248: warning: implicit conversion from enumeration type 'lxb_css_unit_absolute_t' to different enumeration type 'lxb_css_unit_t' [-Wenum-conversion]
  379 |      &(lxb_css_property_border_bottom_left_radius_t) {.h = {.type = LXB_CSS_VALUE__LENGTH, .u.length = {.num = 0, .is_float = false, .unit = LXB_CSS_UNIT_PX}}, .v = {.type = LXB_CSS_VALUE__LENGTH, .u.length = {.num = 0, .is_float = false, .unit = LXB_CSS_UNIT_PX}}}, NULL, 0, NULL, NULL, NULL, 0},
      |                                                                                                                                                                                                                  ~                                     ^~~~~~~~~~~~~~~
/home/runner/work/APIClient/APIClient/engine/lexbor/source/lexbor/css/property/res.h:379:142: warning: implicit conversion from enumeration type 'lxb_css_unit_absolute_t' to different enumeration type 'lxb_css_unit_t' [-Wenum-conversion]
  379 |      &(lxb_css_property_border_bottom_left_radius_t) {.h = {.type = LXB_CSS_VALUE__LENGTH, .u.length = {.num = 0, .is_float = false, .unit = LXB_CSS_UNIT_PX}}, .v = {.type = LXB_CSS_VALUE__LENGTH, .u.length = {.num = 0, .is_float = false, .unit = LXB_CSS_UNIT_PX}}}, NULL, 0, NULL, NULL, NULL, 0},
      |                                                                                                        ~                                     ^~~~~~~~~~~~~~~
/home/runner/work/APIClient/APIClient/engine/lexbor/source/lexbor/css/property/res.h:367:123: warning: implicit conversion from enumeration type 'lxb_css_unit_absolute_t' to different enumeration type 'lxb_css_unit_t' [-Wenum-conversion]
  367 |      &(lxb_css_property_block_size_t) {.type = LXB_CSS_BLOCK_SIZE_AUTO, .u.length = {.num = 0, .is_float = false, .unit = LXB_CSS_UNIT_PX}}, NULL, 0, NULL, NULL, NULL, 0},
      |                                                                                     ~                                     ^~~~~~~~~~~~~~~
/home/runner/work/APIClient/APIClient/engine/lexbor/source/lexbor/css/property/res.h:361:129: warning: implicit conversion from enumeration type 'lxb_css_unit_absolute_t' to different enumeration type 'lxb_css_unit_t' [-Wenum-conversion]
  361 |      &(lxb_css_property_baseline_shift_t) {.type = LXB_CSS_VALUE__LENGTH, .u = {.length = {.num = 0, .is_float = false, .unit = LXB_CSS_UNIT_PX}}}, NULL, 0, NULL, NULL, NULL, 0},
      |                                                                                           ~                                     ^~~~~~~~~~~~~~~
/home/runner/work/APIClient/APIClient/engine/lexbor/source/lexbor/css/property/state.c:107:28: warning: implicit conversion from enumeration type 'lxb_css_unit_absolute_t' to different enumeration type 'lxb_css_unit_t' [-Wenum-conversion]
  107 |             length->unit = LXB_CSS_UNIT_PX;
      |                          ~ ^~~~~~~~~~~~~~~
/home/runner/work/APIClient/APIClient/engine/lexbor/source/lexbor/css/property/state.c:229:33: warning: implicit conversion from enumeration type 'lxb_css_unit_absolute_t' to different enumeration type 'lxb_css_unit_t' [-Wenum-conversion]
  229 |             lp->u.length.unit = LXB_CSS_UNIT_PX;
      |                               ~ ^~~~~~~~~~~~~~~
66 warnings generated.
68 warnings generated.
[build] OK -> /home/runner/work/APIClient/APIClient/engine/host/out/qjs-native-none-release (head fc1f8f6e70f19c2e632a89cf9097fe6570d30f95, clean cone, release asserts; both entries: the fixture, and `--abi` over the shipped qjs_* ABI)
[rev] engine fc1f8f6e (HEAD)
[rev] the compiled cone (engine/host, engine/qjs, engine/build.mjs, engine/build_targets.mjs, engine/stage_report.mjs, engine/gate_revision.mjs) is CLEAN at that revision — this number is quotable against it
[rev] the tree did not move under this build
[build] ── stages ──
[build]   renderer ABI list           [PASS     ]  source       PASS
[build]   smoke link                  [PASS     ]  wasm         PASS
[build]   production ABI link         [PASS     ]  wasm         PASS
[build]   native host (release)       [PASS     ]  wasm         PASS
[build]   native link (none-release)  [PASS     ]  native       PASS
[build] BUILD CLEAN — 0 DEFECT, 0 NOT ASKED, 0 CENSUS, 0 TERMINAL of 5 stage(s) — 5 PASS [verdict from the source + wasm + native stage(s)]
[objstore] prune /home/runner/work/APIClient/APIClient/engine/.work/obj: 377 MB -> 377 MB on disk (cap 3072 MB); evicted 0 of 6222 names; 0 pinned by live builds, 0 kept for a legacy build; removed 0 dead pin dir(s) and 0 dead temporaries
```

## no probe feature
command: bash -c t="$(cd host && cargo tree --locked -e features -p apiclient-host \
  -p apiclient-net-process -i apiclient-sandbox)" && ! grep -F "feature \"probe\"" <<< "$t"
exit: 0
seconds: 0
```
```

## engine stamp
command: node -e 
  const s = require(process.argv[1]), head = process.argv[2];
  console.log(JSON.stringify(s));
  if (!head.startsWith(s.head) || s.assertRegime !== "release" || s.dirty.length !== 0 ||
      s.unasked.length !== 0)
    throw new Error("the installed module is not this revision's clean release build"); /home/runner/work/APIClient/APIClient/engine/host/out/abi/qjs.mjs.build.json fc1f8f6e70f19c2e632a89cf9097fe6570d30f95
exit: 0
seconds: 0
```
{"head":"fc1f8f6e70f19c2e632a89cf9097fe6570d30f95","branch":"HEAD","assertRegime":"release","environment":{"defaultLocale":"en-US","systemTimeZone":"UTC","intlHost":{"host":"icu4c","icu":"78.2","cldr":"48.0","tz":"2026c"}},"dirty":[],"unasked":[],"cone":["engine/host","engine/qjs","engine/lexbor"],"at":"2026-12-21T21:54:57.146Z"}
```

## copy
command: cp engine/host/out/abi/qjs.wasm engine/host/out/abi/qjs.mjs.build.json engine/host/out/apiclient-host engine/host/out/apiclient-net-process /home/runner/work/_temp/built/
exit: 0
seconds: 0
```
```

## apiclient-host --version
command: bash -c [ "$("$1" --version)" = "$2 $3" ] - /home/runner/work/_temp/built/apiclient-host apiclient-host 44f37d7a82ad98b761949e1f45819f71bcb1d7493de488f1a3f81f0e422de011
exit: 0
seconds: 0
```
```

## apiclient-net-process --version
command: bash -c [ "$("$1" --version)" = "$2 $3" ] - /home/runner/work/_temp/built/apiclient-net-process apiclient-net-process 44f37d7a82ad98b761949e1f45819f71bcb1d7493de488f1a3f81f0e422de011
exit: 0
seconds: 0
```
```

## sandbox selftest
command: /home/runner/work/_temp/built/apiclient-host --sandbox-selftest --net-process /home/runner/work/_temp/built/apiclient-net-process
exit: 0
seconds: 0
```
sandbox selftest: network role: socket=1 lookup=Uncategorized | zone socket and lookup of example.com: ok | Code(0) | holds
@PROCESS {"role":"engine","zone_pid":20606,"pids":[20610,20611]}
@ENDED {"role":"engine","zone_pid":20606,"pids":[20610,20611],"exit":"code","status":0}
sandbox selftest: the engine role started, sealed and ended Code(0)
```

## glibc floor
command: bash -c objdump -T "$@" | grep -o "GLIBC_[0-9.]*" | sort -u -V | tail -1 - /home/runner/work/_temp/built/apiclient-host /home/runner/work/_temp/built/apiclient-net-process
exit: 0
seconds: 0
```
GLIBC_2.39
```

red steps: 0
