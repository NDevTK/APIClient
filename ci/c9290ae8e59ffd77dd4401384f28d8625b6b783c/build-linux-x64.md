# linux build
runner: Linux X64 (ubuntu24 20261129.29.1)
revision: c9290ae8e59ffd77dd4401384f28d8625b6b783c
run: https://github.com/NDevTK/APIClient/actions/runs/50914926945 attempt 1

## toolchain
command: bash -c clang --version | head -1; llvm-ar --version | grep -m1 version;
  engine/.work/emsdk/upstream/emscripten/emcc --version | head -1; rustc -vV; node --version; cmake --version | head -1;
  ninja --version
exit: 0
seconds: 6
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
seconds: 926
```
C      S| S                                                                                                                                                                                                              ~                                     ^~~~~~~~~~~~~~~_
UNIT_PX}}, .v = {.type = LXB_CSS_VALUE__LENGTH, .u.lengt/home/runner/work/APIClient/APIClient/engine/lexbor/source/lexbor/css/property/res.hh: 423=: 139{:. nwarning: uimplicit conversion from enumeration type 'lxb_css_unit_absolute_t' to different enumeration type 'lxb_css_unit_t' [-Wenum-conversion]m
 = 0, .is_float = false, .unit = LXB_CSS_U  N423I | T _ P X } }&}(,l xNbU_LcLs,s _0p,r oNpUeLrLt,y _NbUoLrLd,e rN_UtLoLp,_ l0e}f,t
_      r| a                                                                                                        ~                                     ^~~~~~~~~~~~~~~d
ius_t) {.h /home/runner/work/APIClient/APIClient/engine/lexbor/source/lexbor/css/property/res.h=: 379{:.248t:y pwarning: eimplicit conversion from enumeration type 'lxb_css_unit_absolute_t' to different enumeration type 'lxb_css_unit_t' [-Wenum-conversion] 
= LXB_CSS_VALUE__  L379E | N G T H ,  &.(ul.xlbe_ncgstsh_ p=r o{p.enrutmy _=b o0r,d e.ri_sb_oftltooamt_ l=e ffta_lrsaed,i u.su_nti)t  {=. hL X=B _{C.StSy_pUeN I=T _LPXXB}_}C,S S._vV A=L U{E._t_yLpEeN G=T HL,X B._uC.SlSe_nVgAtLhU E=_ _{L.EnNuGmT H=,  0.,u ..liesn_gftlho a=t  {=. nfuaml s=e ,0 ,. u.niist_ f=l oLaXtB _=C SfSa_lUsNeI,T _.PuXn}i}t,  =. vL X=B _{C.StSy_pUeN I=T _LPXXB}_}C}S,S _NVUALLLU,E _0_,L ENNUGLTLH,,  N.UuL.Ll,e nNgUtLhL ,=  0{}.,n
u      m|                                                                                                      ~                                     ^~~~~~~~~~~~~~~=
 0, .is_float = false, .unit = LXB_CSS_UNIT_PX}}}, NULL, 0, NULL, NULL, NULL, 0},
      |                                                                                                                                                                                                                  ~                                     ^~~~~~~~~~~~~~~
/home/runner/work/APIClient/APIClient/engine/lexbor/source/lexbor/css/property/res.h:379:142: warning: implicit conversion from enumeration type 'lxb_css_unit_absolute_t' to different enumeration type 'lxb_css_unit_t' [-Wenum-conversion]
/home/runner/work/APIClient/APIClient/engine/lexbor/source/lexbor/css/property/res.h  :379403 | : 845 :   warning:  implicit conversion from enumeration type 'lxb_css_unit_absolute_t' to different enumeration type 'lxb_css_unit_t' [-Wenum-conversion]&
(lxb_css_property_border_bottom_left_radius_t) {.h = {.type = LXB_CSS_VALUE__LENGTH, .u.length = {.num =   4030 | ,   . i s _&f(lloxabt_ c=s sf_aplrsoep,e r.tuyn_ibto r=d eLrX_Br_aCdSiSu_sU_NtI)T _{P.Xh} }=,  {.{v. t=y p{e. t=y pLeX B=_ CLSXSB__VCASLSU_EV_A_LLUEEN_G_TLHE,N G.TuH.,l e.nug.tlhe n=g t{h. n=u m{ .=n u0m,  =. i0s,_ f.liosa_tf l=o afta l=s ef,a l.suen,i t. u=n iLtX B=_ CLSXSB__UCNSIST__UPNXI}T}_,P X{}.}t}y,p eN U=L LL,X B0_,C SNSU_LVLA,L UNEU_L_LL,E NNGUTLHL,,  .0u}.,l
e      n| g                                                                                                       ~                                     ^~~~~~~~~~~~~~~t
h = {.num = 0, .is_float = fa/home/runner/work/APIClient/APIClient/engine/lexbor/source/lexbor/css/property/res.hl:s367e:,123 :. uwarning: nimplicit conversion from enumeration type 'lxb_css_unit_absolute_t' to different enumeration type 'lxb_css_unit_t' [-Wenum-conversion]i
t = LXB_C  S367S | _ U N I T _&P(Xl}x}b,_ c{s.st_yppreo p=e rLtXyB__bClSoSc_kV_AsLiUzEe___tL)E N{G.TtHy,p e. u=. lLeXnBg_tChS S=_ B{L.OnCuKm_ S=I Z0E,_ A.UiTsO_,f l.oua.tl e=n gftahl s=e ,{ ..nuunmi t=  =0 ,L X.Bi_sC_SfSl_oUaNtI T=_ PfXa}l}s,e ,{ ..tuynpiet  ==  LLXXBB__CCSSSS__VUANLIUTE__P_XL}E}N,G TNHU,L L.,u .0l,e nNgUtLhL ,=  N{U.LnLu,m  N=U L0L,,  .0i}s,_
f      l| o                                                                                    ~                                     ^~~~~~~~~~~~~~~a
t = false, .uni/home/runner/work/APIClient/APIClient/engine/lexbor/source/lexbor/css/property/res.ht: 361=: 129L:X Bwarning: _implicit conversion from enumeration type 'lxb_css_unit_absolute_t' to different enumeration type 'lxb_css_unit_t' [-Wenum-conversion]C
SS_UNIT_PX  }361} | } ,   . v  &=( l{x{b._tcyspse_ p=r oLpXeBr_tCyS_Sb_aVsAeLlUiEn_e__LsEhNiGfTtH_,t ). u{..lteynpget h=  =L X{B._nCuSmS _=V A0L,U E._i_sL_EfNlGoTaHt,  =. uf a=l s{e.,l e.nugntiht  ==  {L.XnBu_mC S=S _0U,N I.Ti_sP_Xf}l}o,a t{ .=t yfpael s=e ,L X.Bu_nCiStS _=V ALLXUBE__C_SLSE_NUGNTIHT,_ P.Xu}.}l}e,n gNtUhL L=,  {0.,n uNmU L=L ,0 ,N U.LiLs,_ fNlUoLaLt,  =0 }f,a
l      s| e                                                                                          ~                                     ^~~~~~~~~~~~~~~,
 .unit = LXB_CSS_UNIT_PX}}, {.type = LXB_CSS_VALUE__LENGTH, .u.length = {.num = 0, .is_float = false, .unit = LXB_CSS_UNIT_PX}}, {.type = LXB_CSS_VALUE__LENGTH, .u.length = {.num = 0, .is_float = false, .unit = LXB_CSS_UNIT_PX}}}},
      |                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                       ~                                     ^~~~~~~~~~~~~~~
/home/runner/work/APIClient/APIClient/engine/lexbor/source/lexbor/css/property/res.h:403:744: warning: implicit conversion from enumeration type 'lxb_css_unit_absolute_t' to different enumeration type 'lxb_css_unit_t' [-Wenum-conversion]
  403 |      &(lxb_css_property_border_radius_t) {.h = {{.type = LXB_CSS_VALUE__LENGTH, .u.length = {.num = 0, .is_float = false, .unit = LXB_CSS_UNIT_PX}}, {.type = LXB_CSS_VALUE__LENGTH, .u.length = {.num = 0, .is_float = false, .unit = LXB_CSS_UNIT_PX}}, {.type = LXB_CSS_VALUE__LENGTH, .u.length = {.num = 0, .is_float = false, .unit = LXB_CSS_UNIT_PX}}, {.type = LXB_CSS_VALUE__LENGTH, .u.length = {.num = 0, .is_float = false, .unit = LXB_CSS_UNIT_PX}}}, .v = {{.type = LXB_CSS_VALUE__LENGTH, .u.length = {.num = 0, .is_float = false, .unit = LXB_CSS_UNIT_PX}}, {.type = LXB_CSS_VALUE__LENGTH, .u.length = {.num = 0, .is_float = false, .unit = LXB_CSS_UNIT_PX}}, {.type = LXB_CSS_VALUE__LENGTH, .u.length = {.num = 0, .is_float = false, .unit = LXB_CSS_UNIT_PX}}, {.type = LXB_CSS_VALUE__LENGTH, .u.length = {.num = 0, .is_float = false, .unit = LXB_CSS_UNIT_PX}}}},
      |                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                  ~                                     ^~~~~~~~~~~~~~~
/home/runner/work/APIClient/APIClient/engine/lexbor/source/lexbor/css/property/res.h:403:643: warning: implicit conversion from enumeration type 'lxb_css_unit_absolute_t' to different enumeration type 'lxb_css_unit_t' [-Wenum-conversion]
  403 |      &(lxb_css_property_border_radius_t) {.h = {{.type = LXB_CSS_VALUE__LENGTH, .u.length = {.num = 0, .is_float = false, .unit = LXB_CSS_UNIT_PX}}, {.type = LXB_CSS_VALUE__LENGTH, .u.length = {.num = 0, .is_float = false, .unit = LXB_CSS_UNIT_PX}}, {.type = LXB_CSS_VALUE__LENGTH, .u.length = {.num = 0, .is_float = false, .unit = LXB_CSS_UNIT_PX}}, {.type = LXB_CSS_VALUE__LENGTH, .u.length = {.num = 0, .is_float = false, .unit = LXB_CSS_UNIT_PX}}}, .v = {{.type = LXB_CSS_VALUE__LENGTH, .u.length = {.num = 0, .is_float = false, .unit = LXB_CSS_UNIT_PX}}, {.type = LXB_CSS_VALUE__LENGTH, .u.length = {.num = 0, .is_float = false, .unit = LXB_CSS_UNIT_PX}}, {.type = LXB_CSS_VALUE__LENGTH, .u.length = {.num = 0, .is_float = false, .unit = LXB_CSS_UNIT_PX}}, {.type = LXB_CSS_VALUE__LENGTH, .u.length = {.num = 0, .is_float = false, .unit = LXB_CSS_UNIT_PX}}}},
      |                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                             ~                                     ^~~~~~~~~~~~~~~
/home/runner/work/APIClient/APIClient/engine/lexbor/source/lexbor/css/property/res.h:403:542: warning: implicit conversion from enumeration type 'lxb_css_unit_absolute_t' to different enumeration type 'lxb_css_unit_t' [-Wenum-conversion]
  403 |      &(lxb_css_property_border_radius_t) {.h = {{.type = LXB_CSS_VALUE__LENGTH, .u.length = {.num = 0, .is_float = false, .unit = LXB_CSS_UNIT_PX}}, {.type = LXB_CSS_VALUE__LENGTH, .u.length = {.num = 0, .is_float = false, .unit = LXB_CSS_UNIT_PX}}, {.type = LXB_CSS_VALUE__LENGTH, .u.length = {.num = 0, .is_float = false, .unit = LXB_CSS_UNIT_PX}}, {.type = LXB_CSS_VALUE__LENGTH, .u.length = {.num = 0, .is_float = false, .unit = LXB_CSS_UNIT_PX}}}, .v = {{.type = LXB_CSS_VALUE__LENGTH, .u.length = {.num = 0, .is_float = false, .unit = LXB_CSS_UNIT_PX}}, {.type = LXB_CSS_VALUE__LENGTH, .u.length = {.num = 0, .is_float = false, .unit = LXB_CSS_UNIT_PX}}, {.type = LXB_CSS_VALUE__LENGTH, .u.length = {.num = 0, .is_float = false, .unit = LXB_CSS_UNIT_PX}}, {.type = LXB_CSS_VALUE__LENGTH, .u.length = {.num = 0, .is_float = false, .unit = LXB_CSS_UNIT_PX}}}},
      |                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                        ~                                     ^~~~~~~~~~~~~~~
/home/runner/work/APIClient/APIClient/engine/lexbor/source/lexbor/css/property/res.h:403:434: warning: implicit conversion from enumeration type 'lxb_css_unit_absolute_t' to different enumeration type 'lxb_css_unit_t' [-Wenum-conversion]
  403 |      &(lxb_css_property_border_radius_t) {.h = {{.type = LXB_CSS_VALUE__LENGTH, .u.length = {.num = 0, .is_float = false, .unit = LXB_CSS_UNIT_PX}}, {.type = LXB_CSS_VALUE__LENGTH, .u.length = {.num = 0, .is_float = false, .unit = LXB_CSS_UNIT_PX}}, {.type = LXB_CSS_VALUE__LENGTH, .u.length = {.num = 0, .is_float = false, .unit = LXB_CSS_UNIT_PX}}, {.type = LXB_CSS_VALUE__LENGTH, .u.length = {.num = 0, .is_float = false, .unit = LXB_CSS_UNIT_PX}}}, .v = {{.type = LXB_CSS_VALUE__LENGTH, .u.length = {.num = 0, .is_float = false, .unit = LXB_CSS_UNIT_PX}}, {.type = LXB_CSS_VALUE__LENGTH, .u.length = {.num = 0, .is_float = false, .unit = LXB_CSS_UNIT_PX}}, {.type = LXB_CSS_VALUE__LENGTH, .u.length = {.num = 0, .is_float = false, .unit = LXB_CSS_UNIT_PX}}, {.type = LXB_CSS_VALUE__LENGTH, .u.length = {.num = 0, .is_float = false, .unit = LXB_CSS_UNIT_PX}}}},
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
68 warnings generated.
66 warnings generated.
[build] OK -> /home/runner/work/APIClient/APIClient/engine/host/out/qjs-native-none-release (head c9290ae8e59ffd77dd4401384f28d8625b6b783c, clean cone, release asserts; both entries: the fixture, and `--abi` over the shipped qjs_* ABI)
[rev] engine c9290ae8 (HEAD)
[rev] the compiled cone (engine/host, engine/qjs, engine/build.mjs, engine/build_targets.mjs, engine/stage_report.mjs, engine/gate_revision.mjs) is CLEAN at that revision — this number is quotable against it
[rev] the tree did not move under this build
[build] ── stages ──
[build]   renderer ABI list           [PASS     ]  source       PASS
[build]   smoke link                  [PASS     ]  wasm         PASS
[build]   production ABI link         [PASS     ]  wasm         PASS
[build]   native host (release)       [PASS     ]  wasm         PASS
[build]   native link (none-release)  [PASS     ]  native       PASS
[build] BUILD CLEAN — 0 DEFECT, 0 NOT ASKED, 0 CENSUS, 0 TERMINAL of 5 stage(s) — 5 PASS [verdict from the source + wasm + native stage(s)]
[objstore] prune /home/runner/work/APIClient/APIClient/engine/.work/obj: 377 MB -> 377 MB on disk (cap 3072 MB); evicted 0 of 6226 names; 0 pinned by live builds, 0 kept for a legacy build; removed 0 dead pin dir(s) and 0 dead temporaries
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
    throw new Error("the installed module is not this revision's clean release build"); /home/runner/work/APIClient/APIClient/engine/host/out/abi/qjs.mjs.build.json c9290ae8e59ffd77dd4401384f28d8625b6b783c
exit: 0
seconds: 0
```
{"head":"c9290ae8e59ffd77dd4401384f28d8625b6b783c","branch":"HEAD","assertRegime":"release","environment":{"defaultLocale":"en-US","systemTimeZone":"UTC","intlHost":{"host":"icu4c","icu":"78.2","cldr":"48.0","tz":"2026c"}},"dirty":[],"unasked":[],"cone":["engine/host","engine/qjs","engine/lexbor"],"at":"2026-12-21T22:37:22.770Z"}
```

## copy
command: cp engine/host/out/abi/qjs.wasm engine/host/out/abi/qjs.mjs.build.json engine/host/out/apiclient-host engine/host/out/apiclient-net-process /home/runner/work/_temp/built/
exit: 0
seconds: 0
```
```

## apiclient-host --version
command: bash -c [ "$("$1" --version)" = "$2 $3" ] - /home/runner/work/_temp/built/apiclient-host apiclient-host a75561e183dbce46e13ebae4088be41c134e781266f1ab8aad028256d95041c4
exit: 0
seconds: 0
```
```

## apiclient-net-process --version
command: bash -c [ "$("$1" --version)" = "$2 $3" ] - /home/runner/work/_temp/built/apiclient-net-process apiclient-net-process a75561e183dbce46e13ebae4088be41c134e781266f1ab8aad028256d95041c4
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
@PROCESS {"role":"engine","zone_pid":21241,"pids":[21245,21246]}
@ENDED {"role":"engine","zone_pid":21241,"pids":[21245,21246],"exit":"code","status":0}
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
