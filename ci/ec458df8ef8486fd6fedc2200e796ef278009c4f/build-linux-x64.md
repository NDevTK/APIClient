# linux build
runner: Linux X64 (ubuntu24 20261129.29.1)
revision: ec458df8ef8486fd6fedc2200e796ef278009c4f
run: https://github.com/NDevTK/APIClient/actions/runs/50920607290 attempt 1

## toolchain
command: bash -c clang --version | head -1; llvm-ar --version | grep -m1 version;
  engine/.work/emsdk/upstream/emscripten/emcc --version | head -1; rustc -vV; node --version; cmake --version | head -1;
  ninja --version
exit: 0
seconds: 5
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
seconds: 938
```
       =|                                                                                                                                                                                                                                                                                                                                                                                                             ~                                     ^~~~~~~~~~~~~~~f
alse, .unit /home/runner/work/APIClient/APIClient/engine/lexbor/source/lexbor/css/property/res.h=: 403L:X333B:_ Cwarning: Simplicit conversion from enumeration type 'lxb_css_unit_absolute_t' to different enumeration type 'lxb_css_unit_t' [-Wenum-conversion]S
_UNIT_PX}}, {.type = LXB_CSS_VALUE__LENGTH, .u.length = {.num = 0, .is  _403f | l o a t   =& (flaxlbs_ec,s s._upnriotp e=r tLyX_Bb_oCrSdSe_rU_NrIaTd_iPuXs}_}t,)  {{..thy p=e  {={ .LtXyBp_eC S=S _LVXABL_UCES_S__LVEANLGUTEH_,_ L.EuN.GlTeHn,g t.hu .=l e{n.gntuhm  ==  {0.,n u.mi s=_ f0l,o a.ti s=_ fflaolaste ,=  .fuanliste ,=  .LuXnBi_tC S=S _LUXNBI_TC_SPSX_}U}N}I}T,_
P      X| }                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                       ~                                     ^~~~~~~~~~~~~~~}
, {.type /home/runner/work/APIClient/APIClient/engine/lexbor/source/lexbor/css/property/res.h=: 403L:X434B:_ Cwarning: Simplicit conversion from enumeration type 'lxb_css_unit_absolute_t' to different enumeration type 'lxb_css_unit_t' [-Wenum-conversion]S
_VALUE__LENGTH, .u.length = {.num = 0, .is_float = false, .unit = LXB  _403C | S S _ U N I&T(_lPxXb}_}c,s s{_.ptryoppee r=t yL_XbBo_rCdSeSr__VrAaLdUiEu_s__LtE)N G{T.Hh,  =. u{.{l.etnygpteh  ==  L{X.Bn_uCmS S=_ V0A,L U.Ei_s__LfElNoGaTtH ,=  .fua.llseen,g t.hu n=i t{ .=n uLmX B=_ C0S,S _.UiNsI_Tf_lPoXa}t} ,=  {f.atlyspee,  =. uLnXiBt_ C=S SL_XVBA_LCUSES___ULNEINTG_TPHX,} }.,u .{l.etnygpteh  ==  L{X.Bn_uCmS S=_ V0A,L U.Ei_s__LfElNoGaTtH ,=  .fua.llseen,g t.hu n=i t{ .=n uLmX B=_ C0S,S _.UiNsI_Tf_lPoXa}t} }=,  f.avl s=e ,{ {..utnyipte  ==  LLXXBB__CCSSSS__UVNAILTU_EP_X_}L}E,N G{T.Ht,y p.eu .=l eLnXgBt_hC S=S _{V.AnLuUmE _=_ L0E,N G.TiHs,_ f.luo.alte n=g tfha l=s e{,. n.uumn i=t  0=,  L.XiBs__CfSlSo_aUtN I=T _fPaXl}s}e,,  {..utnyipte  ==  LLXXBB__CCSSSS__UVNAILTU_EP_X_}L}E,N G{T.Ht,y p.eu .=l eLnXgBt_hC S=S _{V.AnLuUmE _=_ L0E,N G.TiHs,_ f.luo.alte n=g tfha l=s e{,. n.uumn i=t  0=,  L.XiBs__CfSlSo_aUtN I=T _fPaXl}s}e,,  {..utnyipte  ==  LLXXBB__CCSSSS__UVNAILTU_EP_X_}L}E}N,G T.Hv,  =. u{.{l.etnygpteh  ==  L{X.Bn_uCmS S=_ V0A,L U.Ei_s__LfElNoGaTtH ,=  .fua.llseen,g t.hu n=i t{ .=n uLmX B=_ C0S,S _.UiNsI_Tf_lPoXa}t} ,=  {f.atlyspee,  =. uLnXiBt_ C=S SL_XVBA_LCUSES___ULNEINTG_TPHX,} }.,u .{l.etnygpteh  ==  L{X.Bn_uCmS S=_ V0A,L U.Ei_s__LfElNoGaTtH ,=  .fua.llseen,g t.hu n=i t{ .=n uLmX B=_ C0S,S _.UiNsI_Tf_lPoXa}t} }=} ,f
a      l| s                                                                                                                                                                                                                                                                                                      ~                                     ^~~~~~~~~~~~~~~e
, .unit = LXB/home/runner/work/APIClient/APIClient/engine/lexbor/source/lexbor/css/property/res.h_:C403S:S232_:U Nwarning: Iimplicit conversion from enumeration type 'lxb_css_unit_absolute_t' to different enumeration type 'lxb_css_unit_t' [-Wenum-conversion]T
_PX}}, {.type = LXB_CSS_VALUE__LENGTH, .u.length = {.num = 0, .is_floa  t403  | =   f a l s&e(,l x.bu_ncists _=p rLoXpBe_rCtSyS__bUoNrIdTe_rP_Xr}a}d,i u{s._tty)p e{ .=h  L=X B{_{C.StSy_pVeA L=U EL_X_BL_ECNSGST_HV,A L.UuE._l_eLnEgNtGhT H=,  {..un.ulme n=g t0h,  =. i{s._nfulmo a=t  0=,  f.ailss_ef,l o.autn i=t  f=a lLsXeB,_ C.SuSn_iUtN I=T _LPXXB}_}C}S}S,_
U      N| I                                                                                                                                                                                                                                                                                                                                                                                                           ~                                     ^~~~~~~~~~~~~~~T
_PX}}, {.typ/home/runner/work/APIClient/APIClient/engine/lexbor/source/lexbor/css/property/res.he: 403=: 333L:X Bwarning: _implicit conversion from enumeration type 'lxb_css_unit_absolute_t' to different enumeration type 'lxb_css_unit_t' [-Wenum-conversion]C
SS_VALUE__LENGTH, .u.length = {.num = 0, .is_float = false, .unit = LX  B403_ | C S S _ U N&I(Tl_xPbX_}c}s,s _{p.rtoyppeer t=y _LbXoBr_dCeSrS__rVaAdLiUuEs___tL)E N{G.ThH ,=  .{u{..lteynpget h=  =L X{B._nCuSmS _=V A0L,U E._i_sL_EfNlGoTaHt,  =. uf.allesneg,t h. u=n i{t. n=u mL X=B _0C,S S._iUsN_IfTl_oPaXt} }=,  f{a.ltsyep,e  .=u nLiXtB _=C SLSX_BV_ACLSUSE__U_NLIETN_GPTXH},} ,. u{..lteynpget h=  =L X{B._nCuSmS _=V A0L,U E._i_sL_EfNlGoTaHt,  =. uf.allesneg,t h. u=n i{t. n=u mL X=B _0C,S S._iUsN_IfTl_oPaXt} }=} ,f a.lvs e=,  {.{u.ntiytp e=  =L XLBX_BC_SCSS_SU_NVIATL_UPEX_}_}L,E N{G.TtHy,p e. u=. lLeXnBg_tChS S=_ V{A.LnUuEm_ _=L E0N,G T.Hi,s _.ful.olaetn g=t hf a=l s{e.,n u.mu n=i t0 ,=  .LiXsB__fClSoSa_tU N=I Tf_aPlXs}e},,  .{u.ntiytp e=  =L XLBX_BC_SCSS_SU_NVIATL_UPEX_}_}L,E N{G.TtHy,p e. u=. lLeXnBg_tChS S=_ V{A.LnUuEm_ _=L E0N,G T.Hi,s _.ful.olaetn g=t hf a=l s{e.,n u.mu n=i t0 ,=  .LiXsB__fClSoSa_tU N=I Tf_aPlXs}e},,  .{u.ntiytp e=  =L XLBX_BC_SCSS_SU_NVIATL_UPEX_}_}L}E,N G.TvH ,=  .{u{..lteynpget h=  =L X{B._nCuSmS _=V A0L,U E._i_sL_EfNlGoTaHt,  =. uf.allesneg,t h. u=n i{t. n=u mL X=B _0C,S S._iUsN_IfTl_oPaXt} }=,  f{a.ltsyep,e  .=u nLiXtB _=C SLSX_BV_ACLSUSE__U_NLIETN_GPTXH},} ,. u{..lteynpget h=  =L X{B._nCuSmS _=V A0L,U E._i_sL_EfNlGoTaHt,  =. uf.allesneg,t h. u=n i{t. n=u mL X=B _0C,S S._iUsN_IfTl_oPaXt} }=} }f,a
l      s| e                                                                                                                                                                                                 ~                                     ^~~~~~~~~~~~~~~,
 .unit =/home/runner/work/APIClient/APIClient/engine/lexbor/source/lexbor/css/property/res.h :L403X:B131_:C Swarning: Simplicit conversion from enumeration type 'lxb_css_unit_absolute_t' to different enumeration type 'lxb_css_unit_t' [-Wenum-conversion]_
UNIT_PX}}, {.type = LXB_CSS_VALUE__LENGTH, .u.length = {.num = 0, .is_  f403l | o a t   =  &f(allxsbe_,c s.su_npirto p=e rLtXyB__bCoSrSd_eUrN_IrTa_dPiXu}s}_,t ){ .{t.yhp e=  ={ {L.XtBy_pCeS S=_ VLAXLBU_EC_S_SL_EVNAGLTUHE,_ _.LuE.NlGeTnHg,t h. u=. l{e.nngutmh  ==  0{,. n.uims _=f l0o,a t. i=s _ffallosaet,  =. ufnailts e=,  L.XuBn_iCtS S=_ ULNXIBT__CPSXS}_}U}N}I,T
_      P| X                                                                                                                                                                                                                                                                                                      ~                                     ^~~~~~~~~~~~~~~}
}, {.type/home/runner/work/APIClient/APIClient/engine/lexbor/source/lexbor/css/property/res.h :=403 :L232X:B _warning: Cimplicit conversion from enumeration type 'lxb_css_unit_absolute_t' to different enumeration type 'lxb_css_unit_t' [-Wenum-conversion]S
S_VALUE__LENGTH, .u.length = {.num = 0, .is_float = false, .unit = LX  B403_ | C S S _ U N&I(Tl_xPbX_}c}s,s _{p.rtoyppeer t=y _LbXoBr_dCeSrS__rVaAdLiUuEs___tL)E N{G.ThH ,=  .{u{..lteynpget h=  =L X{B._nCuSmS _=V A0L,U E._i_sL_EfNlGoTaHt,  =. uf.allesneg,t h. u=n i{t. n=u mL X=B _0C,S S._iUsN_IfTl_oPaXt} }=,  f{a.ltsyep,e  .=u nLiXtB _=C SLSX_BV_ACLSUSE__U_NLIETN_GPTXH},} ,. u{..lteynpget h=  =L X{B._nCuSmS _=V A0L,U E._i_sL_EfNlGoTaHt,  =. uf.allesneg,t h. u=n i{t. n=u mL X=B _0C,S S._iUsN_IfTl_oPaXt} }=} ,f a.lvs e=,  {.{u.ntiytp e=  =L XLBX_BC_SCSS_SU_NVIATL_UPEX_}_}L,E N{G.TtHy,p e. u=. lLeXnBg_tChS S=_ V{A.LnUuEm_ _=L E0N,G T.Hi,s _.ful.olaetn g=t hf a=l s{e.,n u.mu n=i t0 ,=  .LiXsB__fClSoSa_tU N=I Tf_aPlXs}e},,  .{u.ntiytp e=  =L XLBX_BC_SCSS_SU_NVIATL_UPEX_}_}L,E N{G.TtHy,p e. u=. lLeXnBg_tChS S=_ V{A.LnUuEm_ _=L E0N,G T.Hi,s _.ful.olaetn g=t hf a=l s{e.,n u.mu n=i t0 ,=  .LiXsB__fClSoSa_tU N=I Tf_aPlXs}e},,  .{u.ntiytp e=  =L XLBX_BC_SCSS_SU_NVIATL_UPEX_}_}L}E,N G.TvH ,=  .{u{..lteynpget h=  =L X{B._nCuSmS _=V A0L,U E._i_sL_EfNlGoTaHt,  =. uf.allesneg,t h. u=n i{t. n=u mL X=B _0C,S S._iUsN_IfTl_oPaXt} }=,  f{a.ltsyep,e  .=u nLiXtB _=C SLSX_BV_ACLSUSE__U_NLIETN_GPTXH},} ,. u{..lteynpget h=  =L X{B._nCuSmS _=V A0L,U E._i_sL_EfNlGoTaHt,  =. uf.allesneg,t h. u=n i{t. n=u mL X=B _0C,S S._iUsN_IfTl_oPaXt} }=} }f,a
l      s| e                                                                                            ~                                     ^~~~~~~~~~~~~~~,
 .unit = LXB_CSS_UNIT_PX}}, {.type = LXB_CSS_VALUE__LE/home/runner/work/APIClient/APIClient/engine/lexbor/source/lexbor/css/property/res.hN:G382T:H249,:  .warning: uimplicit conversion from enumeration type 'lxb_css_unit_absolute_t' to different enumeration type 'lxb_css_unit_t' [-Wenum-conversion].
length = {.num = 0, .is_flo  a382t |   =   f a l&s(el,x b._ucnsist_ p=r oLpXeBr_tCyS_Sb_oUrNdIeTr__PbXo}t}t,o m{_.rtiygphet _=r aLdXiBu_sC_StS)_ V{A.LhU E=_ _{L.EtNyGpTeH ,=  .LuX.Bl_eCnSgSt_hV A=L U{E._n_uLmE N=G T0H,,  ..ius._lfelnogatth  ==  f{a.lnsuem,  =. u0n,i t. i=s _LfXlBo_aCtS S=_ UfNaIlTs_eP,X }.}u}n}i,t
       =|                                                                                                                                                                                                   ~                                     ^~~~~~~~~~~~~~~L
XB_CSS_UNIT_P/home/runner/work/APIClient/APIClient/engine/lexbor/source/lexbor/css/property/res.hX:}403}:,131 :. vwarning:  implicit conversion from enumeration type 'lxb_css_unit_absolute_t' to different enumeration type 'lxb_css_unit_t' [-Wenum-conversion]=
 {.type = LXB_CSS_VALUE__LENGTH, .u.length = {.num = 0, .is_float = fa  l403s | e ,   . u n&i(tl x=b _LcXsBs__CpSrSo_pUeNrItTy__PbXo}r}d}e,r _NrUaLdLi,u s0_,t )N U{L.Lh,  =N U{L{L.,t yNpUeL L=,  L0X}B,_
C      S| S                                                                                                                                                                                                                  ~                                     ^~~~~~~~~~~~~~~_
VALUE__LENGT/home/runner/work/APIClient/APIClient/engine/lexbor/source/lexbor/css/property/res.hH:,382 :.143u:. lwarning: eimplicit conversion from enumeration type 'lxb_css_unit_absolute_t' to different enumeration type 'lxb_css_unit_t' [-Wenum-conversion]n
gth = {.num = 0, .is_float   382= |   f a l s e&,( l.xubn_icts s=_ pLrXoBp_eCrStSy__UbNoIrTd_ePrX_}b}o,t t{o.mt_yrpieg h=t _LrXaBd_iCuSsS__tV)A L{U.Eh_ _=L E{N.GtTyHp,e  .=u .LlXeBn_gCtShS _=V A{L.UnEu_m_ L=E N0G,T H.,i s._uf.lloeantg t=h  f=a l{s.en,u m. u=n i0t,  =. iLsX_Bf_lCoSaSt_ U=N IfTa_lPsXe},} ,. u{n.itty p=e  L=X BL_XCBS_SC_SUSN_IVTA_LPUXE}_}_,L E.NvG T=H ,{ ..tuy.plee n=g tLhX B=_ C{S.Sn_uVmA L=U E0_,_ L.EiNsG_TfHl,o a.tu .=l efnagltshe ,=  .{u.nniutm  ==  L0X,B _.CiSsS__fUlNoIaTt_ P=X }f}a,l s{e.,t y.puen i=t  L=X BL_XCBS_SC_SVSA_LUUNEI_T__LPEXN}G}T}H,,  N.UuL.Ll,e n0g,t hN U=L L{,. nNuUmL L=,  0N,U L.Li,s _0f}l,o
a      t|                                                                                                          ~                                     ^~~~~~~~~~~~~~~=
 false, .unit /home/runner/work/APIClient/APIClient/engine/lexbor/source/lexbor/css/property/res.h=: 379L:X248B:_ Cwarning: Simplicit conversion from enumeration type 'lxb_css_unit_absolute_t' to different enumeration type 'lxb_css_unit_t' [-Wenum-conversion]S
_UNIT_PX}}}, .v = {{.type   =379  | L X B _ C S&S(_lVxAbL_UcEs_s__LpErNoGpTeHr,t y._ub.olrednegrt_hb o=t t{o.mn_ulme f=t _0r,a d.iiuss__ftl)o a{t. h=  =f a{l.stey,p e. u=n iLtX B=_ CLSXSB__VCASLSU_EU_N_ILTE_NPGXT}H},,  .{u..tlyepneg t=h  L=X B{_.CnSuSm_ V=A L0U,E _._iLsE_NfGlToHa,t  .=u .flaelnsget,h  .=u n{i.tn u=m  L=X B0_,C S.Si_sU_NfIlTo_aPtX }=} ,f a.lvs e=,  {..utnyipte  ==  LLXXBB__CCSSSS__UVNAILTU_EP_X_}L}E,N G{T.Ht,y p.eu .=l eLnXgBt_hC S=S _{V.AnLuUmE _=_ L0E,N G.TiHs,_ f.luo.alte n=g tfha l=s e{,. n.uumn i=t  0=,  L.XiBs__CfSlSo_aUtN I=T _fPaXl}s}e},,  .NuUnLiLt,  =0 ,L XNBU_LCLS,S _NUUNLILT,_ PNXU}L}L,,  {0.}t,y
p      e|                                                                                                                                                                                                                   ~                                     ^~~~~~~~~~~~~~~=
 LXB_CSS/home/runner/work/APIClient/APIClient/engine/lexbor/source/lexbor/css/property/res.h_:V379A:L142U:E _warning: _implicit conversion from enumeration type 'lxb_css_unit_absolute_t' to different enumeration type 'lxb_css_unit_t' [-Wenum-conversion]L
ENGTH, .u.length = {.num =   3790 | ,   . i s _&f(lloxabt_ c=s sf_aplrsoep,e r.tuyn_ibto r=d eLrX_Bb_oCtStSo_mU_NlIeTf_tP_Xr}a}d}i}u,s
_      t| )                                                                                            ~                                     ^~~~~~~~~~~~~~~ 
{.h = {.type = LXB_CSS_VALUE__LENGTH, .u.length =/home/runner/work/APIClient/APIClient/engine/lexbor/source/lexbor/css/property/res.h :{382.:n249u:m  warning: =implicit conversion from enumeration type 'lxb_css_unit_absolute_t' to different enumeration type 'lxb_css_unit_t' [-Wenum-conversion] 
0, .is_float = false, .u  n382i | t   =   L X&B(_lCxSbS__cUsNsI_Tp_rPoXp}e}r,t y._vb o=r d{e.rt_ybpoet t=o mL_XrBi_gChStS__rVaAdLiUuEs___tL)E N{G.ThH ,=  .{u..tlyepneg t=h  L=X B{_.CnSuSm_ V=A L0U,E _._iLsE_NfGlToHa,t  .=u .flaelnsget,h  .=u n{i.tn u=m  L=X B0_,C S.Si_sU_NfIlTo_aPtX }=} }f,a lNsUeL,L ,. u0n,i tN U=L LL,X BN_UCLSLS,_ UNNUILTL_,P X0}}},,
       .| v                                                                                                       ~                                     ^~~~~~~~~~~~~~~ 
= {.type = LXB_CSS_VALUE__LENGTH, .u.length/home/runner/work/APIClient/APIClient/engine/lexbor/source/lexbor/css/property/res.h :=367 :{123.:n uwarning: mimplicit conversion from enumeration type 'lxb_css_unit_absolute_t' to different enumeration type 'lxb_css_unit_t' [-Wenum-conversion] 
= 0, .is_float =   f367a | l s e ,   .&u(nlixtb _=c sLsX_Bp_rCoSpSe_rUtNyI_Tb_lPoXc}k}_}s,i zNeU_LtL),  {0.,t yNpUeL L=,  LNXUBL_LC,S SN_UBLLLO,C K0_}S,I
Z      E| _                                                                                                                                                                                                                  ~                                     ^~~~~~~~~~~~~~~A
UTO, .u.leng/home/runner/work/APIClient/APIClient/engine/lexbor/source/lexbor/css/property/res.ht:h382 :=143 :{ .warning: nimplicit conversion from enumeration type 'lxb_css_unit_absolute_t' to different enumeration type 'lxb_css_unit_t' [-Wenum-conversion]u
m = 0, .is_float = false, .  u382n | i t   =   L&X(Bl_xCbS_Sc_sUsN_IpTr_oPpXe}r}t,y _NbUoLrLd,e r0_,b oNtUtLoLm,_ rNiUgLhLt,_ rNaUdLiLu,s _0t}), 
{      .| h                                                                                    ~                                     ^~~~~~~~~~~~~~~ 
= {.type = LXB_CSS_VALU/home/runner/work/APIClient/APIClient/engine/lexbor/source/lexbor/css/property/res.hE:_361_:L129E:N Gwarning: Timplicit conversion from enumeration type 'lxb_css_unit_absolute_t' to different enumeration type 'lxb_css_unit_t' [-Wenum-conversion]H
, .u.length = {.  n361u | m   =   0 ,& (.lixsb__fclsosa_tp r=o pfearltsye_,b a.suenliitn e=_ sLhXiBf_tC_StS)_ U{N.ItTy_pPeX }=} ,L X.Bv_ C=S S{_.VtAyLpUeE _=_ LLEXNBG_TCHS,S _.VuA L=U E{_._lLeEnNgGtThH ,=  .{u..nluemn g=t h0 ,=  .{i.sn_ufml o=a t0 ,=  .fiasl_sfel,o a.tu n=i tf a=l sLeX,B _.CuSnSi_tU N=I TL_XPBX_}C}S}S,_ UNNUILTL_,P X0},} }N,U LNLU,L LN,U L0L,,  NNUULLLL,,  N0U}L,L
,       | N                                                                                          ~                                     ^~~~~~~~~~~~~~~U
LL, 0},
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
[build] OK -> /home/runner/work/APIClient/APIClient/engine/host/out/qjs-native-none-release (head ec458df8ef8486fd6fedc2200e796ef278009c4f, clean cone, release asserts; both entries: the fixture, and `--abi` over the shipped qjs_* ABI)
[rev] engine ec458df8 (HEAD)
[rev] the compiled cone (engine/host, engine/qjs, engine/build.mjs, engine/build_targets.mjs, engine/stage_report.mjs, engine/gate_revision.mjs) is CLEAN at that revision — this number is quotable against it
[rev] the tree did not move under this build
[build] ── stages ──
[build]   renderer ABI list           [PASS     ]  source       PASS
[build]   smoke link                  [PASS     ]  wasm         PASS
[build]   production ABI link         [PASS     ]  wasm         PASS
[build]   native host (release)       [PASS     ]  wasm         PASS
[build]   native link (none-release)  [PASS     ]  native       PASS
[build] BUILD CLEAN — 0 DEFECT, 0 NOT ASKED, 0 CENSUS, 0 TERMINAL of 5 stage(s) — 5 PASS [verdict from the source + wasm + native stage(s)]
[objstore] prune /home/runner/work/APIClient/APIClient/engine/.work/obj: 378 MB -> 378 MB on disk (cap 3072 MB); evicted 0 of 6230 names; 0 pinned by live builds, 0 kept for a legacy build; removed 0 dead pin dir(s) and 0 dead temporaries
```

## no probe feature
command: bash -c t="$(cd host && cargo tree --locked -e features -p apiclient-host \
  -p apiclient-net-process -i apiclient-sandbox)" && ! grep -F "feature \"probe\"" <<< "$t"
exit: 0
seconds: 1
```
```

## engine stamp
command: node -e 
  const s = require(process.argv[1]), head = process.argv[2];
  console.log(JSON.stringify(s));
  if (!head.startsWith(s.head) || s.assertRegime !== "release" || s.dirty.length !== 0 ||
      s.unasked.length !== 0)
    throw new Error("the installed module is not this revision's clean release build"); /home/runner/work/APIClient/APIClient/engine/host/out/abi/qjs.mjs.build.json ec458df8ef8486fd6fedc2200e796ef278009c4f
exit: 0
seconds: 0
```
{"head":"ec458df8ef8486fd6fedc2200e796ef278009c4f","branch":"HEAD","assertRegime":"release","environment":{"defaultLocale":"en-US","systemTimeZone":"UTC","intlHost":{"host":"icu4c","icu":"78.2","cldr":"48.0","tz":"2026c"}},"dirty":[],"unasked":[],"cone":["engine/host","engine/qjs","engine/lexbor"],"at":"2026-12-21T23:09:04.516Z"}
```

## copy
command: cp engine/host/out/abi/qjs.wasm engine/host/out/abi/qjs.mjs.build.json engine/host/out/apiclient-host engine/host/out/apiclient-net-process /home/runner/work/_temp/built/
exit: 0
seconds: 0
```
```

## apiclient-host --version
command: bash -c [ "$("$1" --version)" = "$2 $3" ] - /home/runner/work/_temp/built/apiclient-host apiclient-host e27e765d7a309c6644f332a269904261e3eec716cfd75ab0ec740e3435e6aa63
exit: 0
seconds: 0
```
```

## apiclient-net-process --version
command: bash -c [ "$("$1" --version)" = "$2 $3" ] - /home/runner/work/_temp/built/apiclient-net-process apiclient-net-process e27e765d7a309c6644f332a269904261e3eec716cfd75ab0ec740e3435e6aa63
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
@PROCESS {"role":"engine","zone_pid":21259,"pids":[21263,21264]}
@ENDED {"role":"engine","zone_pid":21259,"pids":[21263,21264],"exit":"code","status":0}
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
