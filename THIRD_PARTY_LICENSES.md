# Third-party licenses

APIClient is licensed under the GNU General Public License version 3 (`LICENSE`). This file collects the
licenses of the work it draws on, with the revision used and where in this tree it is used.

## Code and test data

The network stack in `host/net_stack` is this project's own Rust, written from the sources below so that it
behaves as Chrome 159.0.8154.112 does. The test data those projects publish is carried unchanged in the
`testdata` directories beside the code that reads it.

| Work | Revision | Used in | License |
|---|---|---|---|
| Chromium | 159.0.8154.112 | `host/fonts/src/windows.rs`'s families of a character, from `third_party/blink/renderer/platform/fonts/win/{font_fallback_win,font_cache_skia_win}.cc`, and with `macos.rs` those of the generic families, from `chrome/app/resources/locale_settings_{win,mac}.grd`; `host/net_stack/src`: `base`, `cert`, `components`, `dns`, `filter`, `http`, `quic`, `services`, `socket`, `spdy`, `ssl` (net/ssl), `test`, `websockets`, and their test data; `host/net_stack/fuzz/dict`, from net/data/fuzzer_dictionaries; `host/net/src`'s ports of net/dns and net/socket; `host/sandbox/src`'s of sandbox/win, sandbox/policy and sandbox/mac; `host/net_process/src`'s ports of net/socket, net/spdy, net/url_request and base's message pump; `renderer/paint/src`: `background.rs`'s place and size of a layer, from `third_party/blink/renderer/core/paint/box_background_paint_context.cc` and `background_image_geometry.cc`, `control.rs`'s shapes and colours, from `ui/native_theme/native_theme_base.cc`, `shadow.rs`'s order and areas, from `third_party/blink/renderer/core/paint/box_painter_base.cc`, `svg.rs` and `renderer/svg/src`, from `core/paint/svg_{root,shape,object}_painter.cc`, `core/layout/svg/{svg_text_layout_algorithm,svg_layout_support}.cc`, `core/svg/svg_length_context.cc`, `core/svg/svg_{path_builder,rect_element,ellipse_element,preserve_aspect_ratio}.cc` and `core/paint/clip_path_clipper.cc` there, and `server.rs`, from `core/layout/svg/layout_svg_resource_gradient.cc` there | BSD-3-Clause |
| Chromium | 159.0.8154.112 | `renderer/paint/src/filter_element.rs`, after `third_party/blink/renderer/core/svg/graphics/filters/svg_filter_builder.cc`, `third_party/blink/renderer/core/paint/filter_effect_builder.cc` and `third_party/blink/renderer/platform/graphics/filters`; `renderer/css/src/easing.rs`'s Bézier curve beyond its ends, after `ui/gfx/geometry/cubic_bezier.cc`; `renderer/canvas/src/{path,draw}.rs` and `renderer/web/src/canvas`'s calls of a context as Skia gets them, after `third_party/blink/renderer/modules/canvas/canvas2d/base_rendering_context_2d.cc` and `third_party/blink/renderer/platform/graphics/path.cc`; from `third_party/blink/renderer/core`: `renderer/css/src/counter_style.rs`'s systems with an algorithm of their own and `counters.css`, from `css/counter_style.cc` and `css/predefined_counter_styles.css`, `renderer/layout/src/{counters,lists}.rs`'s scopes, numbers and places of markers, from `layout/list/{list_marker,list_item_ordinal,unpositioned_list_marker}.cc` and `css/counters_attachment_context.cc`, and `renderer/paint/src/marks.rs`, from `paint/text_fragment_painter.cc`; `renderer/layout/src/tree.rs`'s place of an image that is missing, from `html/html_image_fallback_helper.cc` there, and `renderer/paint/src/broken_image.rgba`, which is `third_party/blink/public/default_100_percent/blink/broken_image.png` | BSD-3-Clause |
| Chromium | 159.0.8154.112 | `host/images/src/color.rs`'s choice of a colour space, from `skia/ext/color_profile.cc`; `host/images/src/{jpeg,exif}.rs`'s order of a decode and density-corrected size, from `third_party/blink/renderer/platform/image-decoders/{image_decoder,jpeg/jpeg_image_decoder}.cc`; `host/window/src/x11_key_code.rs`, from `ui/events/keycodes/keyboard_code_conversion_x.cc`; `host/window/src/windows_keys.rs`, from `ui/events/keycodes/platform_key_map_win.cc`, `ui/events/keycodes/dom/dom_code_data.inc`, `ui/events/win/events_win_utils.cc` and `ui/events/blink/web_input_event_builders_win.cc`; `host/src/signs.rs`, from `components/vector_icons/{globe_old,add_old}.icon` and `chrome/app/vector_icons/close_tab_chrome_refresh_old.icon`, and `host/src/toolbar.rs`'s shape of a tab, from `chrome/browser/ui/tabs/tab_style.cc` and `chrome/browser/ui/views/tabs/common/horizontal_tab_style_views.cc`; `host/window/src/x11_frame.rs`'s choice of who draws a frame, from `ui/base/x/x11_util.cc` and `ui/ozone/platform/x11/x11_window.cc`; `host/src/process_singleton.rs`, after `chrome/browser/{process_singleton.h,process_singleton_posix.cc}`; `engine/lexbor`'s scroll bar pseudo-classes, from `third_party/blink/renderer/core/css/selector_checker.cc`; `renderer/paint/src`, from `third_party/blink/renderer/core/paint`: `outline.rs`, from `outline_painter.cc` and `third_party/blink/renderer/platform/graphics/platform_focus_ring.cc`, with `renderer/layout/src/outline.rs`, from `../layout/{physical_box_fragment,layout_box_model_object}.cc`, `paint.rs`'s fieldset, from `{fieldset_painter,fieldset_paint_info}.cc`, with `renderer/layout/src/fieldset.rs`, from `../layout/forms/{fieldset_layout_algorithm,layout_fieldset}.cc`, `border.rs`, from `box_border_painter.cc`, `third_party/blink/renderer/platform/graphics/graphics_context.cc`, `box_decoration_data.cc`, `../style/border_edge.cc` and the shades of `third_party/blink/renderer/platform/graphics/color.cc`, `line.rs`, from `box_border_painter.cc` and `styled_stroke_data.cc` in that `graphics`, `corners.rs`, from `contoured_border_geometry.cc`, `gradient.rs`'s stops, from `../css/css_gradient_value.cc`, `control.rs`, from `theme_painter_default.cc` and `ui/native_theme/native_theme_base.cc`, `decoration.rs`, from `{text_decoration_info,text_decoration_offset,decoration_line_painter,text_painter}.cc`, `paint.rs`'s group of a mask, from `css_mask_painter.cc` and `paint_property_tree_builder.cc`, and its folding of an opacity, from `cc/paint/paint_op_buffer_iterator.cc`; `host/fonts/src/matching.rs`, from `ui/gfx/font_fallback_linux.cc` and `components/services/font/fontconfig_matching.cc`; `renderer/xml/src/{lib,tree}.rs`'s making of the tree and its page of faults, from `third_party/blink/renderer/core/xml/parser/{xml_document_parser_rs,xml_errors}.cc` | BSD-3-Clause |
| Chromium | 159.0.8154.112 | from `third_party/blink/renderer/core/html/forms`: `renderer/web/src/picker.rs`, from `internal_popup_menu.cc` and `resources/{list_picker,picker_common}.{js,css}`, `picker/dates.{rs,css}` there, from `resources/{calendar_picker,month_picker,time_picker,datetimelocal_picker}.{js,css}`, `picker/choices.{rs,css}` there, from `resources/suggestion_picker.{js,css}`, `picker/slides.rs` there, from `resources/calendar_picker.js`, `picker/colours.{rs,css}` there, from `resources/{color_picker,color_picker_common,color_suggestion_picker}.{js,css}` and `color_input_type.cc`, and `temporal.rs` there, from `{multiple_fields_temporal_input_type_view,date_time_edit_element,date_time_field_elements}.cc` and `resources/input_multiple_fields.css` | BSD-3-Clause |
| Chromium | 159.0.8154.112 | `host/src/elide_url.rs`, from `components/url_formatter/elide_url.cc` and `base/strings/escape.cc`, with cases of `elide_url_unittest.cc` there; `host/src/status_bubble.rs`, from `chrome/browser/ui/views/status_bubble_views.cc`; `host/src/tooltip.rs`, from `ui/views/corewm/{tooltip_aura,tooltip_view_aura,tooltip_controller}.cc` | BSD-3-Clause |
| Chromium | 159.0.8154.112 | `host/zone/src/orb.rs`, from `services/network/public/cpp/orb/{orb_impl,orb_mimetypes,orb_sniffers}.cc` and `net/base/mime_sniffer.cc`, and its cases, from `orb_impl_unittest.cc` there | BSD-3-Clause |
| Chromium | 159.0.8154.112 | `host/zone/src/strict_transport.rs`, from `net/http/{transport_security_state,http_security_headers}.cc`, with cases of `http_security_headers_unittest.cc` there, and `host/zone/src/strict_transport/hosts.txt`, which are the hosts of `net/http/transport_security_state_static.json` | BSD-3-Clause |
| Chromium | 159.0.8154.112 | `renderer/web/src/smil`, from `third_party/blink/renderer/core/svg/animation/{smil_time,smil_time_container,svg_smil_element,smil_animation_sandwich}.cc` and `third_party/blink/renderer/core/svg/svg_{animation,animate,animate_motion,animate_transform}_element.cc` | BSD-3-Clause |
| Chromium | 159.0.8154.112 | `audio/src`, from `third_party/blink/renderer/platform/audio` (its buses, filters, convolvers, samplers, compressor, panners and delays, with their loops for SSE2 and AVX) and `third_party/blink/renderer/modules/webaudio` (the handlers of the nodes, `periodic_wave_handler.cc`, `audio_param_handler.cc`, `realtime_analyser.cc`); `renderer/web/src/audio`'s limits, refusals and order, from the nodes and contexts of the second | BSD-3-Clause, and of some files BSD-2-Clause: see "Chromium `third_party/blink/renderer/platform/audio`" |
| Chromium | 159.0.8154.112 | `renderer/web/src/media_types.rs`'s rules for the names of codecs, from `media/base/{mime_util_internal,video_codec_string_parsers}.cc` | BSD-3-Clause |
| Chromium | 159.0.8154.112 | `media/src/isobmff/{movie,fragment}.rs`, from `media/formats/mp4/{box_definitions,track_run_iterator}.cc` | BSD-3-Clause |
| Chromium | 159.0.8154.112 | `renderer/web/src/media_source/coded.rs`, from `media/filters/{frame_processor,source_buffer_stream,source_buffer_range}.cc`, and the messages and limits of `buffer.rs` and `mod.rs` there, from `media/base/demuxer_memory_limit_default.cc` and `third_party/blink/renderer/modules/mediasource/{media_source,source_buffer}.cc` | BSD-3-Clause |
| RustFFT | 6.4.1 | `audio/src/fft.rs`'s plans and butterflies, from `src/avx` | MIT |
| V8 | ac27cdef9f6b34eb0df0842974001cc4fcca4dbc, at Chromium 159.0.8154.112 | `renderer/js/src/date.rs`'s reading of the dates that are not in the standard's format, from `src/date/{dateparser-inl.h,dateparser.cc,dateparser.h}` | BSD-3-Clause |
| Skia | 9512aca3e71f1f5b9d8148e3936b43e7213d3c91, at Chromium 159.0.8154.112 | `fonts/src/lib.rs`'s `Made`, from `src/core/{SkScalerContext.cpp,SkTextFormatParams.h}`, and `raster/src/stroke.rs`'s thickened path, from `src/core/SkStroke.cpp`; `host/fonts/src/matching.rs`'s family matching, from `src/ports/SkFontConfigInterface_direct.cpp`, and `style.rs`'s scales, from `src/ports/SkFontMgr_fontconfig.cpp`; `host/images/src`: `png.rs`'s frame and colours, from `src/codec/{SkPngRustCodec,SkPngCodecBase}.cpp` and `rust/png/FFI.rs`, `exif.rs`, from `rust/exif`, `jpeg.rs`'s metadata, from `src/codec/SkJpegMetadataDecoderImpl.cpp`, `color.rs`, from `src/core/SkColorSpace.cpp` and `src/codec/{SkCodecColorProfile,SkCodecColorProfileRust}.cpp`, `color/icc.rs`, from `rust/icc`, `bmp.rs`'s cut files, from `src/codec/SkBmpRustCodec.cpp` and `rust/bmp/FFI.rs`, `ico.rs`, from `experimental/rust_ico`; `fonts/src`: `drawing.rs`'s pen, from `src/ports/fontations/src/verbs_points_pen.rs`, and `strikes.rs`, from `src/ports/fontations/src/bitmap.rs`; `raster/src`: `filter.rs`, `filter/color.rs` and `filter/effect.rs`, from `src/effects/imagefilters`, `src/effects/colorfilters`, `src/core/{SkBlurEngine,SkImageFilterTypes}.cpp` and `src/opts/SkRasterPipeline_opts.h`, `fixed.rs`, from `include/private/SkFixed.h` and `src/core/SkFDot6.h`, `matrix.rs`, from `src/core/SkMatrix.cpp`, `curve.rs`, from `src/core/SkGeometry.cpp`, `cut.rs`, from `src/core/{SkEdgeClipper,SkLineClipper}.cpp`, `root.rs`, from `src/core/{SkCubics,SkQuads,SkBezierCurves}.cpp`, `path.rs`'s convexity, from `src/core/SkPathPriv.cpp`, `edge.rs`, from `src/core/{SkAnalyticEdge,SkEdgeBuilder}.cpp`, `fill.rs` and `rows.rs`, from `src/core/{SkScan_AAAPath,SkBlitter}.cpp`, `sort.rs`, from `src/core/SkTSort.h`, `rect.rs` and `hair.rs`, from `src/core/{SkScan_Antihair,SkScan_Hairline}.cpp`, `stroke.rs`, from `src/core/{SkStroke,SkStrokerPriv}.cpp`, `bend.rs`, from `src/core/SkGeometry.cpp`, `arc.rs`, from `src/core/SkPathBuilder.cpp`, `clip.rs`, from `src/core/{SkRasterClip,SkAAClip}.cpp`, `gradient.rs`, from `src/shaders/gradients/{SkGradientBaseShader,SkLinearGradient,SkRadialGradient,SkSweepGradient}.cpp` and `src/opts/SkRasterPipeline_opts.h`, `rounded.rs`, from `src/core/{SkRRect,SkPathRawShapes}.cpp` and `src/core/SkScaleToSides.h`, `text.rs`, from `src/core/SkMaskGamma.cpp`, `tile.rs`, from `src/core/{SkBlitter_ARGB32,SkRasterPipelineBlitter}.cpp`, `src/core/SkColorData.h` and `src/opts/SkBlitMask_opts.h`, `shadow.rs`, from `src/core/{SkBlurMask,SkMaskBlurFilter,SkGaussFilter}.cpp`, `repeat.rs` and `pattern.rs`, from `src/shaders/SkPictureShader.cpp`, `mode.rs`, from `src/core/SkBlendMode.cpp` and `src/opts/SkRasterPipeline_opts.h`, `region.rs`, from `src/core/{SkRegion,SkRegion_path}.cpp` and `src/effects/SkCornerPathEffect.cpp`, `dash.rs`, from `src/utils/SkDashPath.cpp` and `src/core/SkContourMeasure.cpp`, `circles.rs`, from `src/shaders/gradients/SkConicalGradient.cpp`, `middle.rs`, from `src/core/{SkScan_Path,SkEdge}.cpp`, `tiled.rs` and `image.rs`'s smaller copies, from `src/core/{SkMipmap,SkBitmapProcState}.cpp`, and `holds.rs`, from `src/core/SkPath.cpp`; `renderer/canvas/src/arcs.rs`, from `src/core/{SkGeometry,SkPath}.cpp`; `renderer/paint/src/glyphs.rs`'s place of a glyph, from `src/core/SkGlyph.cpp`; `renderer/css/src/color_space.rs`'s matrices and curves of colour spaces, from `include/core/SkColorSpace.h` | BSD-3-Clause |
| fdlibm, as V8 carries it | V8 ac27cdef9f6b34eb0df0842974001cc4fcca4dbc, at Chromium 159.0.8154.112 | `math/src/lib.rs`'s asinh, acosh and atanh, from `src/base/ieee754.cc` | Sun's, below |
| emoji-segmenter | 0.4.0 | `renderer/faces/src/emoji.rs`, whose grammar is `emoji_presentation_scanner.rl`'s | Apache-2.0, as BoringSSL's text below |
| HarfBuzz | 15.0.0 | `fonts/src/shape.rs` and `fonts/src/shape`, for what the OpenType specification leaves to a shaper: the stages, the fallbacks for a font without marks or tables, and the limits, from `src/hb-ot-{map,shape}.cc`, `src/hb-ot-shape-{normalize,fallback}.cc`, `src/hb-ot-shaper-{arabic,hangul,hebrew,thai}.cc` and `src/hb-ot-layout-gsubgpos.hh`; the glyphs in `fonts/tests/shapes.txt` are its answers | Old MIT |
| Chromium | 159.0.8154.112 | `renderer/faces/src/runs.rs`'s scripts of a text, from `third_party/blink/renderer/platform/fonts/script_run_iterator.cc`; `renderer/faces/src/lib.rs`'s `Wish`, from `third_party/blink/renderer/platform/fonts/{skia/font_cache_skia,linux/font_cache_linux}.cc` and `third_party/blink/renderer/core/css/css_segmented_font_face.cc`; `renderer/layout/src/caret.rs`'s caret where two directions meet, from `third_party/blink/renderer/core/editing/bidi_adjustment.cc`; from `third_party/blink/renderer`: `renderer/layout/src/ellipsis.rs`, from `core/layout/inline/line_truncator.cc`, `justify.rs`, from `core/layout/inline/justification_utils.cc`, `platform/text/{justification_opportunity.cc,character_property_data.h}` and `platform/fonts/shaping/shape_result_spacing.cc`, `stops.rs`, from `core/layout/inline/line_breaker.cc` and `platform/fonts/font.cc`, and `renderer/paint/src/through.rs`, after `core/paint/{box_painter_base,box_fragment_painter}.cc` | BSD-3-Clause |
| skcms, as Skia carries it | Skia 9512aca3e71f1f5b9d8148e3936b43e7213d3c91, at Chromium 159.0.8154.112 | `host/images/src/color/{convert,curve,matrix}.rs`, whose arithmetic follows `modules/skcms/{skcms.cc,src/Transform_inl.h}`, and the sample bytes of `host/images/src/color.rs`'s `TRIED` | BSD-3-Clause |
| fontconfig | 2.15.0 | `host/fonts/src/{face,folding,font_list,languages,matching,pattern,rules,settings,sfnt,text}.rs`, from `src/{fccfg,fcdefault,fcdir,fcfreetype,fclang,fclist,fcmatch,fcname,fcstr,fcweight,fcxml}.c`; `host/fonts/src/orthographies.txt`, made from `fc-lang/*.orth` | fontconfig's, below |
| The Web IDL files of the web's standards, as W3C's `@webref/idl` extracts them | 3.81.3 | `renderer/idl/src/table.rs`, which `renderer/idl/idl.mjs` writes from them | WHATWG's: BSD-3-Clause for code; W3C's: the W3C Software and Document License, both under the texts below |
| The definitions of properties of the CSS Working Group's and other W3C groups' drafts, as W3C's `@webref/css` extracts them | 8.8.4 | `renderer/css/src/properties.rs` and `renderer/css/src/types.rs`, whose syntaxes begin from theirs | the W3C Software and Document License, whose text is below |
| HTML Living Standard, §15 Rendering | fetched 2026-12-24 | `renderer/css/src/browser.css`, whose rules are the section's, and `renderer/css/src/hints.rs` | BSD-3-Clause, as WHATWG licenses what goes into source code; the notice is below |
| Encoding Standard: its table of names and labels and its indexes, as its `encodings.json` and `indexes.json` hold them | fetched 2026-12-27 | `encoding/src/tables.bin`, which `encoding/generate.mjs` writes from them, and the labels of `encoding/src/lib.rs` | BSD-3-Clause, as WHATWG licenses what goes into source code; the notice is below |
| Chromium | 159.0.8154.112 | `renderer/html/src/encoding.rs`, from `third_party/blink/renderer/core/html/parser/{html_meta_charset_parser,text_resource_decoder}.cc` | BSD-3-Clause |
| Chromium | 159.0.8154.112 | `host/films/src/sound/stretcher.rs`, from `media/filters/{audio_renderer_algorithm,wsola_internals}.cc`, and the shares of channels in `host/films/src/sound/track.rs`, from `media/base/channel_mixing_matrix.cc` | BSD-3-Clause |
| CSS Color Module Level 4, §19 Sample code for Color Conversions | fetched 2026-12-24 | the conversions of `renderer/css/src/color_space.rs` | the W3C Software and Document License, whose text is below |
| WOFF File Format 2.0, §4.1 Table directory format and §5.2 Decoding of variable-length X and Y coordinates: its known table tags and the encoding of points | fetched 2026-12-26 | `fonts/src/unpack.rs` | the W3C Software and Document License, whose text is below |
| Ahem (Todd Fahrner and Myles C. Maxfield), as web-platform-tests carries it | 1.50 | `renderer/layout/tests/Ahem.ttf` | public domain; CC0-1.0 where that is not recognised, as the font says itself |
| Liberation Sans, regular | 2.1.5 | `host/src/lettering/liberation_sans.ttf` | OFL-1.1 |
| DejaVu Sans Mono | 2.37 | `host/src/lettering/dejavu_sans_mono.ttf` | Bitstream Vera and Arev, its changes in the public domain |
| Fontations | skrifa 0.49.0 and read-fonts 0.46.0, which Chromium 159.0.8154.112 carries | `fonts/src`: `lib.rs`'s rounding of advances and its measures, `fixed.rs`, `variations.rs`, from `src/tables/{fvar,avar,gvar,gvar/deltas,variations}.rs`, `glyf.rs`, from `src/outline/glyf/mod.rs` and `src/tables/glyf/outline/path.rs`, `cff.rs` and `charstring.rs`, from `src/outline/cff/mod.rs` and `src/ps` | MIT OR Apache-2.0, of which MIT is taken |
| css-parsing-tests (Simon Sapin) | 203ce36bffd617db7f118c551e32794561fb273d | `renderer/css/tests/css-parsing-tests` | CC0-1.0, its `LICENSE` beside it |
| quiche | ac027f3065b8dcdf268386040785a5dc759f79a9 | `host/net_stack/src/quiche` | BSD-3-Clause |
| BoringSSL | 7968531b8f882e3ab4c38fac8d8674231f40442e | `crypto/`; `host/net_stack/src`: `pki`, `ssl` (the handshake); and their test data; `testing/native/bogo_shim.rs`, `testing/bogo_config.json` | Apache-2.0, with the notices for its support code |
| Fiat Cryptography, as BoringSSL carries it | 6ccc6638716d4632304baf1adbb5c47c3a12ea6f | `crypto/src/third_party/fiat` | MIT OR Apache-2.0 OR BSD-1-Clause |
| Brotli | cfa184a997ac19454d5a3ae97f6d600aac2445a6 | `host/compression/src/brotli` and its test data | MIT |
| png (the image-rs crate) | 0.18.1, at Chromium 159.0.8154.112 | `host/images/src/png`, whose reading of damaged and cut files follows `src/decoder/{mod,stream,zlib,unfiltering_buffer}.rs` and `src/adam7.rs` | MIT OR Apache-2.0; used under MIT |
| xml (the crate, formerly xml-rs), with the changes that Chromium carries to it | 1.4.0, at Chromium 159.0.8154.112 | `renderer/xml/src/{lexer,reader,tag,declaration,doctype}.rs`, from `src/reader/{lexer,parser}.rs` and `src/reader/parser/*.rs` | MIT |
| zlib, as Chromium carries it (with its contrib/optimizations and contrib/tests/infcover.cc) | 1.4 (99623ef7097352da7993ba614161fd6a311e046e), at Chromium 159.0.8154.112 | `host/compression/src/zlib` | Zlib; Chromium's own additions BSD-3-Clause |
| libjpeg-turbo (the Independent JPEG Group's library), as Chromium carries it | 3.1.0 (640f254ad0fa03f6b1f29f89b7dd9366f2f6e533), at Chromium 159.0.8154.112 | `host/images/src/jpeg`, whose reading of whole, cut and damaged files follows `src/{jdapimin,jdapistd,jdcoefct,jdcolor,jddiffct,jdhuff,jdinput,jdlhuff,jdlossls,jdmainct,jdmarker,jdmaster,jdphuff,jdsample,jstdhuff}.c` and `simd/x86_64/jidctint-avx2.asm` | IJG |
| AV1 Bitstream & Decoding Process Specification (Alliance for Open Media) | version 1.0.0 with errata 1, fetched 2026-12-27 | `video/src/av1`, written from it: the numbers of `defaults.rs`, `quantizers.rs`, `quantizer_matrices.bin`, `gaussian.rs` and of the tables in `intra.rs`, `transform.rs`, `superres.rs`, `restoration.rs`, `inter.rs`, `warp.rs`, `masks.rs` and `mixes.rs` are its | BSD-2-Clause, as the same tables of libaom are, with the Alliance for Open Media Patent License 1.0 |
| OpenH264, as Chromium's port of it to Rust carries it | openh264rs 2449f95940a399df7dc6369b71341b7588dfda8c, at Chromium 159.0.8154.112 | `video/src/h264/tables.rs`, the numbers of the standard's tables, from `encoder/vlc_encoder.rs`, `decoder/{dec_golomb,parse_mb_syn_cabac,decode_slice,nalu}.rs` and `common/{cabac_tables,common_tables,deblocking_common}.rs` | BSD-2-Clause; what the port adds BSD-3-Clause, as Chromium's text below |
| PacketVideo's AAC decoder of Android 2.2 (opencore) | froyo-release of platform/frameworks/base, `media/libstagefright/codecs/aacdec` | `sound/src/aac/tables.rs`, `sound/src/aac/ps/tables.rs`, the codes in `sound/src/aac/sbr/tables.rs` and the table of first bands in `sound/src/aac/sbr/bands.rs`: the numbers of ISO/IEC 14496-3; how `sound/src/aac` reads the bits, and its limiter bands, after `extractframeinfo.cpp`, `sbr_get_*.cpp`, `ps_read_data.cpp` and `sbr_create_limiter_bands.cpp` | Apache-2.0, as BoringSSL's text below; Copyright (C) 1998-2009 PacketVideo |
| JAAD (as DV8FromTheWorld/JAADec carries it) | master, fetched 2026-12-30 | the digits of the window and of the noise in `sound/src/aac/sbr/tables.rs`, and the codes of the phases in `sound/src/aac/ps/tables.rs`: the numbers of ISO/IEC 14496-3, the first two compared with those that PacketVideo's decoder rounds; no code | public domain, by its own words |
| minimp3 (lieff) | master, fetched 2026-12-30 | `sound/src/mp3`, written after it, and the numbers of its tables | CC0-1.0 |
| PulseAudio | master, fetched 2026-12-30 | `host/loudspeaker/src/pulse.rs`, written from what `src/pulsecore/{native-common.h,protocol-native.c,tagstruct.c}` and `src/pulse/stream.c` say of its protocol: the numbers of the commands and the order of their values; no code | LGPL-2.1-or-later |
| The reference code of IETF RFC 6716, Definition of the Opus Audio Codec | RFC 6716, September 2012 | `sound/src/opus`, written from the RFC, whose decoder is that code, with RFC 8251's changes: the arithmetic of `silk` and `celt`, and the numbers of their `tables.rs` | BSD-3-Clause |
| Vorbis I specification (Xiph.Org Foundation) | 4 July 2020 | `sound/src/vorbis`, written from it, with the numbers of its floor1_inverse_dB_table | Xiph.Org's terms, below |
| libvpx | v1.15.0 | `video/src/vp9/tables.rs`: the numbers of the VP9 Bitstream & Decoding Process Specification (Google), version 0.7, from which `video/src/vp9` is written, as `vp9/common/vp9_{entropy,entropymode,entropymv,filter,mvref_common,quant_common,scan}` and `vp9/decoder/vp9_dsubexp.c` have them; no code | BSD-3-Clause, with its patent grant |
| Chromium | 159.0.8154.112 | `media/src/matroska/stream.rs` and the durations of WebM in `renderer/web/src/media_source/buffer.rs`, from `media/formats/webm/{webm_stream_parser,webm_cluster_parser,webm_tracks_parser}.cc` | BSD-3-Clause |
| libyuv | 1e2e3a35993609da1d89ac170b907719d555f4b3, at Chromium 159.0.8154.112 | `host/images/src/avif/rgb.rs`'s constants and arithmetic of whole numbers, from `source/{row_common,scale_common}.cc` | BSD-3-Clause |
| libavif | as CrabbyAvif c6cd4481e0da25645fdaa5cfa8c76ebfbd7c3b66 at Chromium 159.0.8154.112 follows it | `host/images/src/avif/rgb.rs`'s arithmetic of floats and its choice between the two, after `src/{reformat,reformat_libyuv}.c` | BSD-2-Clause |
| image (image-rs) | 0.25.10, as Chromium 159.0.8154.112 carries it | `host/images/src/bmp.rs` and `bmp/field.rs`, whose reading of headers, masks, runs and damaged files follows `src/codecs/bmp/decoder.rs` | MIT OR Apache-2.0; used under MIT |
| jxl-rs | 0.8, as Chromium 159.0.8154.112 carries it | `host/images/src/jxl.rs` and `jxl`: how a file is read, the order and the arithmetic of what makes its samples, and the limits past which a file is none, after the crates `jxl` and `jxl_transforms`; the tables that ISO/IEC 18181-1 states are as they stand there | BSD-3-Clause |
| "Perfect best blue noise" 32 by 32 (PBBN_32T, by DZgas) | as jxl-rs 0.8 carries it | `host/images/src/jxl/grain.bin` | CC BY, of a version that jxl-rs does not state; credited here and at the use |
| web-platform-tests, `jpegxl/resources` | as Chromium 159.0.8154.112 carries it | the cases `wpt-` of `host/images/src/jxl/testdata/cases.txt`, whole and cut, and some of `host/net_stack/fuzz/corpus/jxl_decoder` | BSD-3-Clause |
| libwebp, as Chromium carries it | 68dd1c3040d500f56fe7ffb754b1813fb64b5887, at Chromium 159.0.8154.112 | `host/images/src/webp`, whose arithmetic and reading of damaged and cut files follow `src/dec`, `src/dsp`, `src/utils` and `src/demux/demux.c`, and `tables.rs`, whose numbers are those files' | BSD-3-Clause, with its patent grant |
| Zstandard (zstd, with its xxHash), as Chromium's DEPS pins it | 10da6ba6de05e29169261fa4b68eb99239f770dd, at Chromium 159.0.8154.112 | `host/compression/src/zstd` | BSD-3-Clause OR GPL-2.0-only; used under BSD-3-Clause |
| serde_json_lenient | 0.2.4 (ec5b6e7782647f8e165e3d2e619dbe4541071cf7) | `host/net_stack/src/third_party/serde_json_lenient` | MIT OR Apache-2.0 |
| GNU C Library `resolv/inet_ntop.c` and `resolv/inet_pton.c` | glibc-2.39 | `host/net_stack/src/quiche/common/quiche_ip_address.rs` | ISC; `inet_pton.c` also LGPL-2.1-or-later |
| GNU C Library `resolv/resolv.h` and `resolv/bits/types/res_state.h`: the option bits and limits res_ninit uses | glibc-2.39 | `host/net_stack/src/dns/public/res_state.rs` | LGPL-2.1-or-later |
| Linux man-pages, resolv.conf(5) | man-pages-6.20 | `host/net_stack/src/dns/public/res_state.rs`, written from its description of the format | BSD-4-Clause-UC-style (the man page's PERMISSIVE_MISC notice, below) |
| IETF RFC 7914, The scrypt Password-Based Key Derivation Function: its C code of the Salsa20/8 core and its test vectors | RFC 7914, August 2016 | `crypto/src/scrypt.rs` | BSD-2-Clause (the IETF Trust Legal Provisions' Simplified BSD License for Code Components) |
| IETF RFC 9001 Appendix A, Sample Packet Protection (its test vectors) | RFC 9001, May 2021 | `host/net_stack/src/quiche/quic/core/quic_framer_test.rs`, `host/net_stack/src/quiche/quic/core/crypto/crypto_utils_test.rs` | BSD-3-Clause (the IETF Trust Legal Provisions' Revised BSD License for Code Components) |
| The Unicode CLDR | 48.1 | `renderer/locale/src/collation.bin`, from `common/uca` and `common/collation` of core.zip | Unicode-3.0 |
| The Unicode CLDR, in the npm packages cldr-core, cldr-bcp47, cldr-numbers-full, cldr-dates-full, cldr-units-full, cldr-misc-full and cldr-cal-{buddhist,chinese,coptic,dangi,ethiopic,hebrew,indian,islamic,japanese,persian,roc}-full, and `common/main/root.xml` of its repository | 48.1.0 | `renderer/locale/src/data.bin` | Unicode-3.0 |
| ICU | as Chromium 159.0.8154.112 carries it | `renderer/locale/src`: `pattern.rs`'s distances and order of patterns, after `i18n/dtptngen.cpp`, the order of `date.rs`'s and `number.rs`'s choices, after `i18n/smpdtfmt.cpp` and `i18n/number_*.cpp`, `range.rs`, after `i18n/dtitvfmt.cpp` and `i18n/dtitvinf.cpp`, and `calendar/moon.rs`, after `i18n/astro.cpp`, `i18n/chnsecal.cpp`, `i18n/dangical.cpp` and `i18n/islamcal.cpp` | Unicode-3.0 |
| The Unicode Character Database, with its emoji sequences and its IDNA mapping table | 17.0.0 | `unicode/src`: `tables.bin` and `names.rs` | Unicode-3.0 |

## Specification text

`tools/specindex` holds the text of the specifications the engine cites, reduced to lowercase words for
searching; each file names its specification, its address and the date it was fetched. This software includes
material copied from or derived from the documents below.

### WHATWG

16 living standards, each under this notice:

> Copyright © WHATWG (Apple, Google, Mozilla, Microsoft). This work is licensed under a Creative Commons Attribution 4.0 International License. To the extent portions of it are incorporated into source code, such portions in the source code are licensed under the BSD 3-Clause License instead.

The license is at <https://creativecommons.org/licenses/by/4.0/>.

- Compression Standard, <https://compression.spec.whatwg.org/> (fetched 2026-11-11)
- Cookie Store API, <https://cookiestore.spec.whatwg.org/> (fetched 2026-09-05)
- DOM Standard, <https://dom.spec.whatwg.org/> (fetched 2026-11-22)
- Encoding Standard, <https://encoding.spec.whatwg.org/> (fetched 2026-09-03)
- Fetch Standard, <https://fetch.spec.whatwg.org/> (fetched 2026-09-03)
- File System Standard, <https://fs.spec.whatwg.org/> (fetched 2026-09-03)
- Fullscreen API Standard, <https://fullscreen.spec.whatwg.org/> (fetched 2026-09-03)
- HTML Living Standard, <https://html.spec.whatwg.org/multipage/> (fetched 2026-11-22)
- MIME Sniffing Standard, <https://mimesniff.spec.whatwg.org/> (fetched 2026-09-06)
- Storage Standard, <https://storage.spec.whatwg.org/> (fetched 2026-12-29)
- Streams Standard, <https://streams.spec.whatwg.org/> (fetched 2026-09-03)
- URL Pattern Standard, <https://urlpattern.spec.whatwg.org/> (fetched 2026-12-29)
- URL Standard, <https://url.spec.whatwg.org/> (fetched 2026-09-03)
- Web IDL Standard, <https://webidl.spec.whatwg.org/> (fetched 2026-09-03)
- WebSockets Standard, <https://websockets.spec.whatwg.org/> (fetched 2026-11-11)
- XMLHttpRequest Standard, <https://xhr.spec.whatwg.org/> (fetched 2026-09-03)

### W3C drafts

82 drafts of the CSS Working Group and other W3C groups, each
under the W3C Software and Document License, <https://www.w3.org/copyright/software-license-2023/>.
Copyright © 2026 World Wide Web Consortium.

- Compositing and Blending Level 1, <https://drafts.csswg.org/compositing-1/> (fetched 2026-12-26)
- Content Security Policy Level 3, <https://w3c.github.io/webappsec-csp/> (fetched 2026-09-03)
- CSS Anchor Positioning Module Level 1, <https://drafts.csswg.org/css-anchor-position-1/> (fetched 2026-09-07)
- CSS Animations Level 1, <https://drafts.csswg.org/css-animations-1/> (fetched 2026-12-24)
- CSS Animations Level 2, <https://drafts.csswg.org/css-animations-2/> (fetched 2026-12-24)
- CSS Backgrounds and Borders Module Level 3, <https://drafts.csswg.org/css-backgrounds-3/> (fetched 2026-09-03)
- CSS Basic User Interface Module Level 4, <https://drafts.csswg.org/css-ui-4/> (fetched 2026-10-11)
- CSS Box Alignment Module Level 3, <https://drafts.csswg.org/css-align-3/> (fetched 2026-10-31)
- CSS Box Sizing Module Level 3, <https://drafts.csswg.org/css-sizing-3/> (fetched 2026-10-11)
- CSS Box Sizing Module Level 4, <https://drafts.csswg.org/css-sizing-4/> (fetched 2026-12-26)
- CSS Cascading and Inheritance Level 5, <https://drafts.csswg.org/css-cascade-5/> (fetched 2026-09-03)
- CSS Color Adjustment Module Level 1, <https://drafts.csswg.org/css-color-adjust-1/> (fetched 2026-09-07)
- CSS Color Module Level 4, <https://drafts.csswg.org/css-color-4/> (fetched 2026-11-15)
- CSS Conditional Rules Module Level 3, <https://drafts.csswg.org/css-conditional-3/> (fetched 2026-09-06)
- CSS Conditional Rules Module Level 5, <https://drafts.csswg.org/css-conditional-5/> (fetched 2026-09-06)
- CSS Containment Module Level 2, <https://drafts.csswg.org/css-contain-2/> (fetched 2026-12-24)
- CSS Custom Functions and Mixins Module Level 1, <https://drafts.csswg.org/css-mixins-1/> (fetched 2026-09-07)
- CSS Display Module Level 3, <https://drafts.csswg.org/css-display-3/> (fetched 2026-09-03)
- CSS Display Module Level 4, <https://drafts.csswg.org/css-display-4/> (fetched 2026-12-24)
- CSS Easing Functions Level 2, <https://drafts.csswg.org/css-easing-2/> (fetched 2026-12-24)
- CSS Extensions Module Level 1, <https://drafts.csswg.org/css-extensions-1/> (fetched 2026-09-07)
- CSS Flexible Box Layout Module Level 1, <https://drafts.csswg.org/css-flexbox-1/> (fetched 2026-09-03)
- CSS Fonts Module Level 4, <https://drafts.csswg.org/css-fonts-4/> (fetched 2026-09-03)
- CSS Fragmentation Module Level 3, <https://drafts.csswg.org/css-break-3/> (fetched 2026-12-27)
- CSS Grid Layout Module Level 1, <https://drafts.csswg.org/css-grid-1/> (fetched 2026-09-07)
- CSS Grid Layout Module Level 2, <https://drafts.csswg.org/css-grid-2/> (fetched 2026-09-07)
- CSS Images Module Level 3, <https://drafts.csswg.org/css-images-3/> (fetched 2026-09-03)
- CSS Images Module Level 4, <https://drafts.csswg.org/css-images-4/> (fetched 2026-09-13)
- CSS Inline Layout Module Level 3, <https://drafts.csswg.org/css-inline-3/> (fetched 2026-09-03)
- CSS Lists and Counters Module Level 3, <https://drafts.csswg.org/css-lists-3/> (fetched 2026-10-03)
- CSS Logical Properties and Values Module Level 1, <https://drafts.csswg.org/css-logical-1/> (fetched 2026-09-19)
- CSS Masking Module Level 1, <https://drafts.csswg.org/css-masking-1/> (fetched 2026-12-24)
- CSS Multi-column Layout Module Level 1, <https://drafts.csswg.org/css-multicol-1/> (fetched 2026-12-27)
- CSS Nesting Module Level 1, <https://drafts.csswg.org/css-nesting-1/> (fetched 2026-09-06)
- CSS Object Model (CSSOM), <https://drafts.csswg.org/cssom/> (fetched 2026-09-03)
- CSS Overflow Module Level 3, <https://drafts.csswg.org/css-overflow-3/> (fetched 2026-09-03)
- CSS Positioned Layout Module Level 3, <https://drafts.csswg.org/css-position-3/> (fetched 2026-09-03)
- CSS Positioned Layout Module Level 4, <https://drafts.csswg.org/css-position-4/> (fetched 2026-09-03)
- CSS Properties and Values API Level 1, <https://drafts.css-houdini.org/css-properties-values-api-1/> (fetched 2026-09-06)
- CSS Shadow Module Level 1, <https://drafts.csswg.org/css-shadow-1/> (fetched 2026-09-06)
- CSS Shapes Module Level 1, <https://drafts.csswg.org/css-shapes-1/> (fetched 2026-12-24)
- CSS Syntax Module Level 3, <https://drafts.csswg.org/css-syntax-3/> (fetched 2026-09-03)
- CSS Table Module Level 3, <https://drafts.csswg.org/css-tables-3/> (fetched 2026-10-11)
- CSS Text Module Level 3, <https://drafts.csswg.org/css-text-3/> (fetched 2026-09-03)
- CSS Text Module Level 4, <https://drafts.csswg.org/css-text-4/> (fetched 2026-09-03)
- CSS Transforms Module Level 1, <https://drafts.csswg.org/css-transforms-1/> (fetched 2026-09-03)
- CSS Transforms Module Level 2, <https://drafts.csswg.org/css-transforms-2/> (fetched 2026-12-24)
- CSS Transitions Level 1, <https://drafts.csswg.org/css-transitions-1/> (fetched 2026-12-24)
- CSS Transitions Level 2, <https://drafts.csswg.org/css-transitions-2/> (fetched 2026-12-24)
- CSS Typed OM Level 1, <https://drafts.css-houdini.org/css-typed-om-1/> (fetched 2026-09-06)
- CSS Values and Units Module Level 4, <https://drafts.csswg.org/css-values-4/> (fetched 2026-09-07)
- CSS Writing Modes Level 4, <https://drafts.csswg.org/css-writing-modes-4/> (fetched 2026-09-03)
- CSSOM View Module, <https://drafts.csswg.org/cssom-view/> (fetched 2026-09-06)
- DOM Parsing and Serialization, <https://w3c.github.io/DOM-Parsing/> (fetched 2026-09-06)
- File API, <https://w3c.github.io/FileAPI/> (fetched 2026-09-06)
- Filter Effects Module Level 1, <https://drafts.csswg.org/filter-effects-1/> (fetched 2026-12-24)
- Filter Effects Module Level 2, <https://drafts.csswg.org/filter-effects-2/> (fetched 2026-12-27)
- Geometry Interfaces Module Level 1, <https://drafts.csswg.org/geometry-1/> (fetched 2026-12-24)
- High Resolution Time, <https://w3c.github.io/hr-time/> (fetched 2026-09-03)
- Indexed Database API, <https://w3c.github.io/IndexedDB/> (fetched 2026-09-03)
- Mixed Content, <https://w3c.github.io/webappsec-mixed-content/> (fetched 2026-09-06)
- Navigation Timing, <https://w3c.github.io/navigation-timing/> (fetched 2026-09-04)
- Performance Timeline, <https://w3c.github.io/performance-timeline/> (fetched 2026-09-04)
- Permissions, <https://w3c.github.io/permissions/> (fetched 2026-09-03)
- Permissions Policy, <https://w3c.github.io/webappsec-permissions-policy/> (fetched 2026-09-03)
- Reporting API, <https://w3c.github.io/reporting/> (fetched 2026-09-06)
- Scroll-driven Animations Module Level 1, <https://drafts.csswg.org/scroll-animations-1/> (fetched 2026-12-28)
- Secure Contexts, <https://w3c.github.io/webappsec-secure-contexts/> (fetched 2026-09-06)
- Selectors Level 4, <https://drafts.csswg.org/selectors-4/> (fetched 2026-09-20)
- Selectors Level 5, <https://drafts.csswg.org/selectors-5/> (fetched 2026-09-20)
- Service Workers, <https://w3c.github.io/ServiceWorker/> (fetched 2026-09-28)
- Subresource Integrity, <https://w3c.github.io/webappsec-subresource-integrity/> (fetched 2026-09-06)
- Trusted Types, <https://w3c.github.io/trusted-types/dist/spec/> (fetched 2026-10-25)
- UI Events, <https://w3c.github.io/uievents/> (fetched 2026-09-06)
- User Timing, <https://w3c.github.io/user-timing/> (fetched 2026-09-04)
- Web Animations Module Level 1, <https://drafts.csswg.org/web-animations-1/> (fetched 2026-09-28)
- Web Animations Module Level 2, <https://drafts.csswg.org/web-animations-2/> (fetched 2026-12-24)
- Web Cryptography API Level 2, <https://w3c.github.io/webcrypto/> (fetched 2026-09-06)
- Web Locks API, <https://w3c.github.io/web-locks/> (fetched 2026-12-29)
- WebAssembly Core Specification, <https://webassembly.github.io/spec/core/bikeshed/> (fetched 2026-12-27)
- WebAssembly JavaScript Interface, <https://webassembly.github.io/spec/js-api/> (fetched 2026-12-27)
- WebAssembly Web API, <https://webassembly.github.io/spec/web-api/> (fetched 2026-12-27)

The license's notice:

```text
This work is being provided by the copyright holders under the following license.

License

By obtaining and/or copying this work, you (the licensee) agree that you have read, understood, and will comply with the following terms and conditions.

Permission to copy, modify, and distribute this work, with or without modification, for any purpose and without fee or royalty is hereby granted, provided that you include the following on ALL copies of the work or portions thereof, including modifications:

- The full text of this NOTICE in a location viewable to users of the redistributed or derivative work.

- Any pre-existing intellectual property disclaimers, notices, or terms and conditions. If none exist, the W3C software and document short notice should be included.

- Notice of any changes or modifications, through a copyright statement on the new code or document such as "This software or document includes material copied from or derived from [title and URI of the W3C document]. Copyright © [$year-of-document] World Wide Web Consortium. https://www.w3.org/copyright/software-license-2023/"

Disclaimers

THIS WORK IS PROVIDED "AS IS," AND COPYRIGHT HOLDERS MAKE NO REPRESENTATIONS OR WARRANTIES, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED TO, WARRANTIES OF MERCHANTABILITY OR FITNESS FOR ANY PARTICULAR PURPOSE OR THAT THE USE OF THE SOFTWARE OR DOCUMENT WILL NOT INFRINGE ANY THIRD PARTY PATENTS, COPYRIGHTS, TRADEMARKS OR OTHER RIGHTS.

COPYRIGHT HOLDERS WILL NOT BE LIABLE FOR ANY DIRECT, INDIRECT, SPECIAL OR CONSEQUENTIAL DAMAGES ARISING OUT OF ANY USE OF THE SOFTWARE OR DOCUMENT.

The name and trademarks of copyright holders may NOT be used in advertising or publicity pertaining to the work without specific, written prior permission. Title to copyright in this work will at all times remain with copyright holders.
```

### W3C technical reports

4 documents from <https://www.w3.org/TR/>, under the W3C Document License,
<https://www.w3.org/copyright/document-license-2023/>, with their own copyright notices:

- Cascading Style Sheets Level 2 Revision 1 (CSS 2.1) Specification, <https://www.w3.org/TR/CSS2/>. Copyright © 2011
  W3C® (MIT, ERCIM, Keio), All Rights Reserved. Status: W3C Recommendation.
- Cascading Style Sheets Level 2 Revision 2 (CSS 2.2) Specification, <https://www.w3.org/TR/CSS22/>. Copyright ©
  2016 W3C® (MIT, ERCIM, Keio, Beihang). Status: W3C First Public Working Draft.
- Extensible Markup Language (XML) 1.0 (Fifth Edition), <https://www.w3.org/TR/xml/>. Copyright © 2008 W3C® (MIT,
  ERCIM, Keio), All Rights Reserved. Status: W3C Recommendation.
- Portable Network Graphics (PNG) Specification (Third Edition), <https://www.w3.org/TR/png-3/>. Copyright © 1996-2025
  World Wide Web Consortium. Status: W3C Recommendation.

The license's notice:

```text
Public documents on the W3C site are provided by the copyright holders under the following license.

License

By using and/or copying this document, or the W3C document from which this statement is linked, you (the licensee) agree that you have read, understood, and will comply with the following terms and conditions:

Permission to copy, and distribute the contents of this document, or the W3C document from which this statement is linked, in any medium for any purpose and without fee or royalty is hereby granted, provided that you include the following on ALL copies of the document, or portions thereof, that you use:

- A link or URL to the original W3C document.

- The pre-existing copyright notice of the original author, or if it doesn't exist, a notice (hypertext is preferred, but a textual representation is permitted) of the form: "Copyright © [$date-of-document] World Wide Web Consortium. https://www.w3.org/copyright/document-license-2023/"

- If it exists, the STATUS of the W3C document.

When space permits, inclusion of the full text of this NOTICE should be provided. We request that authorship attribution be provided in any software, documents, or other items or products that you create pursuant to the implementation of the contents of this document, or any portion thereof.

No right to create modifications or derivatives of W3C documents is granted pursuant to this license, except as follows: To facilitate implementation of the technical specifications set forth in this document, anyone may prepare and distribute derivative works and portions of this document in software, in supporting materials accompanying software, and in documentation of software, PROVIDED that all such works include the notice below. HOWEVER, the publication of derivative works of this document for use as a technical specification is expressly prohibited.

In addition, "Code Components" —Web IDL in sections clearly marked as Web IDL; and W3C-defined markup (HTML, CSS, etc.) and computer programming language code clearly marked as code examples— are licensed under the W3C Software License.

The notice is:

"Copyright © 2023 W3C®. This software or document includes material copied from or derived from [title and URI of the W3C document]."

Disclaimers

THIS DOCUMENT IS PROVIDED "AS IS," AND COPYRIGHT HOLDERS MAKE NO REPRESENTATIONS OR WARRANTIES, EXPRESS OR IMPLIED, INCLUDING, BUT NOT LIMITED TO, WARRANTIES OF MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE, NON-INFRINGEMENT, OR TITLE; THAT THE CONTENTS OF THE DOCUMENT ARE SUITABLE FOR ANY PURPOSE; NOR THAT THE IMPLEMENTATION OF SUCH CONTENTS WILL NOT INFRINGE ANY THIRD PARTY PATENTS, COPYRIGHTS, TRADEMARKS OR OTHER RIGHTS.

COPYRIGHT HOLDERS WILL NOT BE LIABLE FOR ANY DIRECT, INDIRECT, SPECIAL OR CONSEQUENTIAL DAMAGES ARISING OUT OF ANY USE OF THE DOCUMENT OR THE PERFORMANCE OR IMPLEMENTATION OF THE CONTENTS THEREOF.

The name and trademarks of copyright holders may NOT be used in advertising or publicity pertaining to this document or its contents without specific, written prior permission. Title to copyright in this document will at all times remain with copyright holders.
```

### WICG

2 Community Group reports, under the W3C Community Contributor License Agreement,
<https://www.w3.org/community/about/agreements/cla/>:

- File System Access, <https://wicg.github.io/file-system-access/>. Copyright © 2026 the Contributors to the File
  System Access Specification, published by the Web Platform Incubator Community Group.
- Observable, <https://wicg.github.io/observable/>. Copyright © 2026 the Contributors to the Observable
  Specification, published by the Web Platform Incubator Community Group.

### Ecma International

This document includes material copied from or derived from ECMAScript® 2027 Language Specification
<https://tc39.es/ecma262/>, from the ECMAScript® 2027 Internationalization API Specification
<https://tc39.es/ecma402/>, and from the proposals Temporal <https://tc39.es/proposal-temporal/> and Intl era and
monthCode <https://tc39.es/proposal-intl-era-monthcode/>. Copyright © Ecma International.

```text
Copyright Notice

ALTERNATIVE COPYRIGHT NOTICE AND COPYRIGHT LICENSE

© 2026 Ecma International

By obtaining and/or copying this work, you (the licensee) agree that you
have read, understood, and will comply with the following terms and
conditions.

Permission under Ecma’s copyright to copy, modify, prepare derivative works
of, and distribute this work, with or without modification, for any purpose
and without fee or royalty is hereby granted, provided that you include the
following on ALL copies of the work or portions thereof, including
modifications:

- The full text of this COPYRIGHT NOTICE AND COPYRIGHT LICENSE in a location viewable to
users of the redistributed or derivative work.

- Any pre-existing intellectual property disclaimers, notices, or terms and conditions. If
none exist, the Ecma alternative copyright notice should be included.

- Notice of any changes or modifications, through a copyright statement on the document
such as “This document includes material copied from or derived from ECMAScript® 2027 Language Specification https://tc39.es/ecma262/.

Copyright © Ecma International.”

Disclaimers

THIS WORK IS PROVIDED “AS IS,” AND COPYRIGHT HOLDERS MAKE NO REPRESENTATIONS
OR WARRANTIES, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED TO, WARRANTIES
OF MERCHANTABILITY OR FITNESS FOR ANY PARTICULAR PURPOSE OR THAT THE USE OF
THE DOCUMENT WILL NOT INFRINGE ANY THIRD PARTY PATENTS, COPYRIGHTS,
TRADEMARKS OR OTHER RIGHTS.

COPYRIGHT HOLDERS WILL NOT BE LIABLE FOR ANY DIRECT, INDIRECT, SPECIAL OR
CONSEQUENTIAL DAMAGES ARISING OUT OF ANY USE OF THE DOCUMENT.

The name and trademarks of copyright holders may NOT be used in advertising
or publicity pertaining to the work without specific, written prior
permission. Title to copyright in this work will at all times remain with
copyright holders.

Software License

All Software contained in this document ("Software") is protected by copyright and is being made available under the "BSD License", included below. This Software may be subject to third party rights (rights from parties other than Ecma International), including patent rights, and no licenses under such third party rights are granted under this license even if the third party concerned is a member of Ecma International. SEE THE ECMA CODE OF CONDUCT IN PATENT MATTERS AVAILABLE AT https://ecma-international.org/memento/codeofconduct.htm FOR INFORMATION REGARDING THE LICENSING OF PATENT CLAIMS THAT ARE REQUIRED TO IMPLEMENT ECMA INTERNATIONAL STANDARDS.

Redistribution and use in source and binary forms, with or without modification, are permitted provided that the following conditions are met:

- Redistributions of source code must retain the above copyright notice, this list of conditions and the following disclaimer.

- Redistributions in binary form must reproduce the above copyright notice, this list of conditions and the following disclaimer in the documentation and/or other materials provided with the distribution.

- Neither the name of the authors nor Ecma International may be used to endorse or promote products derived from this software without specific prior written permission.

THIS SOFTWARE IS PROVIDED BY THE ECMA INTERNATIONAL "AS IS" AND ANY EXPRESS OR IMPLIED WARRANTIES, INCLUDING, BUT NOT LIMITED TO, THE IMPLIED WARRANTIES OF MERCHANTABILITY AND FITNESS FOR A PARTICULAR PURPOSE ARE DISCLAIMED. IN NO EVENT SHALL ECMA INTERNATIONAL BE LIABLE FOR ANY DIRECT, INDIRECT, INCIDENTAL, SPECIAL, EXEMPLARY, OR CONSEQUENTIAL DAMAGES (INCLUDING, BUT NOT LIMITED TO, PROCUREMENT OF SUBSTITUTE GOODS OR SERVICES; LOSS OF USE, DATA, OR PROFITS; OR BUSINESS INTERRUPTION) HOWEVER CAUSED AND ON ANY THEORY OF LIABILITY, WHETHER IN CONTRACT, STRICT LIABILITY, OR TORT (INCLUDING NEGLIGENCE OR OTHERWISE) ARISING IN ANY WAY OUT OF THE USE OF THIS SOFTWARE, EVEN IF ADVISED OF THE POSSIBILITY
OF SUCH DAMAGE.
```

## License texts

### Chromium

```text
// Copyright 2015 The Chromium Authors
//
// Redistribution and use in source and binary forms, with or without
// modification, are permitted provided that the following conditions are
// met:
//
//    * Redistributions of source code must retain the above copyright
// notice, this list of conditions and the following disclaimer.
//    * Redistributions in binary form must reproduce the above
// copyright notice, this list of conditions and the following disclaimer
// in the documentation and/or other materials provided with the
// distribution.
//    * Neither the name of Google LLC nor the names of its
// contributors may be used to endorse or promote products derived from
// this software without specific prior written permission.
//
// THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND CONTRIBUTORS
// "AS IS" AND ANY EXPRESS OR IMPLIED WARRANTIES, INCLUDING, BUT NOT
// LIMITED TO, THE IMPLIED WARRANTIES OF MERCHANTABILITY AND FITNESS FOR
// A PARTICULAR PURPOSE ARE DISCLAIMED. IN NO EVENT SHALL THE COPYRIGHT
// OWNER OR CONTRIBUTORS BE LIABLE FOR ANY DIRECT, INDIRECT, INCIDENTAL,
// SPECIAL, EXEMPLARY, OR CONSEQUENTIAL DAMAGES (INCLUDING, BUT NOT
// LIMITED TO, PROCUREMENT OF SUBSTITUTE GOODS OR SERVICES; LOSS OF USE,
// DATA, OR PROFITS; OR BUSINESS INTERRUPTION) HOWEVER CAUSED AND ON ANY
// THEORY OF LIABILITY, WHETHER IN CONTRACT, STRICT LIABILITY, OR TORT
// (INCLUDING NEGLIGENCE OR OTHERWISE) ARISING IN ANY WAY OUT OF THE USE
// OF THIS SOFTWARE, EVEN IF ADVISED OF THE POSSIBILITY OF SUCH DAMAGE.
```

### Chromium `third_party/blink/renderer/platform/audio`

```text
/*
 * Copyright (C) 2011 Google Inc. All rights reserved.
 *
 * Redistribution and use in source and binary forms, with or without
 * modification, are permitted provided that the following conditions
 * are met:
 *
 * 1.  Redistributions of source code must retain the above copyright
 *     notice, this list of conditions and the following disclaimer.
 * 2.  Redistributions in binary form must reproduce the above copyright
 *     notice, this list of conditions and the following disclaimer in the
 *     documentation and/or other materials provided with the distribution.
 * 3.  Neither the name of Apple Computer, Inc. ("Apple") nor the names of
 *     its contributors may be used to endorse or promote products derived
 *     from this software without specific prior written permission.
 *
 * THIS SOFTWARE IS PROVIDED BY APPLE AND ITS CONTRIBUTORS "AS IS" AND ANY
 * EXPRESS OR IMPLIED WARRANTIES, INCLUDING, BUT NOT LIMITED TO, THE IMPLIED
 * WARRANTIES OF MERCHANTABILITY AND FITNESS FOR A PARTICULAR PURPOSE ARE
 * DISCLAIMED. IN NO EVENT SHALL APPLE OR ITS CONTRIBUTORS BE LIABLE FOR ANY
 * DIRECT, INDIRECT, INCIDENTAL, SPECIAL, EXEMPLARY, OR CONSEQUENTIAL DAMAGES
 * (INCLUDING, BUT NOT LIMITED TO, PROCUREMENT OF SUBSTITUTE GOODS OR SERVICES;
 * LOSS OF USE, DATA, OR PROFITS; OR BUSINESS INTERRUPTION) HOWEVER CAUSED AND
 * ON ANY THEORY OF LIABILITY, WHETHER IN CONTRACT, STRICT LIABILITY, OR TORT
 * (INCLUDING NEGLIGENCE OR OTHERWISE) ARISING IN ANY WAY OUT OF THE USE OF
 * THIS SOFTWARE, EVEN IF ADVISED OF THE POSSIBILITY OF SUCH DAMAGE.
 */
```

And of `realtime_analyser.cc`, `delay.cc` and others there:

```text
/*
 * Copyright (C) 2010, Google Inc. All rights reserved.
 *
 * Redistribution and use in source and binary forms, with or without
 * modification, are permitted provided that the following conditions
 * are met:
 * 1.  Redistributions of source code must retain the above copyright
 *    notice, this list of conditions and the following disclaimer.
 * 2.  Redistributions in binary form must reproduce the above copyright
 *    notice, this list of conditions and the following disclaimer in the
 *    documentation and/or other materials provided with the distribution.
 *
 * THIS SOFTWARE IS PROVIDED BY APPLE INC. AND ITS CONTRIBUTORS ``AS IS'' AND
 * ANY EXPRESS OR IMPLIED WARRANTIES, INCLUDING, BUT NOT LIMITED TO, THE
 * IMPLIED WARRANTIES OF MERCHANTABILITY AND FITNESS FOR A PARTICULAR PURPOSE
 * ARE DISCLAIMED. IN NO EVENT SHALL APPLE INC. OR ITS CONTRIBUTORS BE LIABLE
 * FOR ANY DIRECT, INDIRECT, INCIDENTAL, SPECIAL, EXEMPLARY, OR CONSEQUENTIAL
 * DAMAGES (INCLUDING, BUT NOT LIMITED TO, PROCUREMENT OF SUBSTITUTE GOODS OR
 * SERVICES; LOSS OF USE, DATA, OR PROFITS; OR BUSINESS INTERRUPTION) HOWEVER
 * CAUSED AND ON ANY THEORY OF LIABILITY, WHETHER IN CONTRACT, STRICT
 * LIABILITY, OR TORT (INCLUDING NEGLIGENCE OR OTHERWISE) ARISING IN ANY WAY
 * OUT OF THE USE OF THIS SOFTWARE, EVEN IF ADVISED OF THE POSSIBILITY OF SUCH
 * DAMAGE.
 */
```

### RustFFT

```text
Copyright (c) 2015 The RustFFT Developers

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
```

### V8

```text
Copyright 2006-2011, the V8 project authors. All rights reserved.
Redistribution and use in source and binary forms, with or without
modification, are permitted provided that the following conditions are
met:

    * Redistributions of source code must retain the above copyright
      notice, this list of conditions and the following disclaimer.
    * Redistributions in binary form must reproduce the above
      copyright notice, this list of conditions and the following
      disclaimer in the documentation and/or other materials provided
      with the distribution.
    * Neither the name of Google Inc. nor the names of its
      contributors may be used to endorse or promote products derived
      from this software without specific prior written permission.

THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND CONTRIBUTORS
"AS IS" AND ANY EXPRESS OR IMPLIED WARRANTIES, INCLUDING, BUT NOT
LIMITED TO, THE IMPLIED WARRANTIES OF MERCHANTABILITY AND FITNESS FOR
A PARTICULAR PURPOSE ARE DISCLAIMED. IN NO EVENT SHALL THE COPYRIGHT
OWNER OR CONTRIBUTORS BE LIABLE FOR ANY DIRECT, INDIRECT, INCIDENTAL,
SPECIAL, EXEMPLARY, OR CONSEQUENTIAL DAMAGES (INCLUDING, BUT NOT
LIMITED TO, PROCUREMENT OF SUBSTITUTE GOODS OR SERVICES; LOSS OF USE,
DATA, OR PROFITS; OR BUSINESS INTERRUPTION) HOWEVER CAUSED AND ON ANY
THEORY OF LIABILITY, WHETHER IN CONTRACT, STRICT LIABILITY, OR TORT
(INCLUDING NEGLIGENCE OR OTHERWISE) ARISING IN ANY WAY OUT OF THE USE
OF THIS SOFTWARE, EVEN IF ADVISED OF THE POSSIBILITY OF SUCH DAMAGE.
```

### fdlibm

```text
Copyright (C) 1993-2004 by Sun Microsystems, Inc. All rights reserved.

Developed at SunSoft, a Sun Microsystems, Inc. business.
Permission to use, copy, modify, and distribute this
software is freely granted, provided that this notice
is preserved.
```

### Skia

```text
Copyright (c) 2011 Google Inc. All rights reserved.

Redistribution and use in source and binary forms, with or without
modification, are permitted provided that the following conditions are
met:

  * Redistributions of source code must retain the above copyright
    notice, this list of conditions and the following disclaimer.

  * Redistributions in binary form must reproduce the above copyright
    notice, this list of conditions and the following disclaimer in
    the documentation and/or other materials provided with the
    distribution.

  * Neither the name of the copyright holder nor the names of its
    contributors may be used to endorse or promote products derived
    from this software without specific prior written permission.

THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND CONTRIBUTORS
"AS IS" AND ANY EXPRESS OR IMPLIED WARRANTIES, INCLUDING, BUT NOT
LIMITED TO, THE IMPLIED WARRANTIES OF MERCHANTABILITY AND FITNESS FOR
A PARTICULAR PURPOSE ARE DISCLAIMED. IN NO EVENT SHALL THE COPYRIGHT
OWNER OR CONTRIBUTORS BE LIABLE FOR ANY DIRECT, INDIRECT, INCIDENTAL,
SPECIAL, EXEMPLARY, OR CONSEQUENTIAL DAMAGES (INCLUDING, BUT NOT
LIMITED TO, PROCUREMENT OF SUBSTITUTE GOODS OR SERVICES; LOSS OF USE,
DATA, OR PROFITS; OR BUSINESS INTERRUPTION) HOWEVER CAUSED AND ON ANY
THEORY OF LIABILITY, WHETHER IN CONTRACT, STRICT LIABILITY, OR TORT
(INCLUDING NEGLIGENCE OR OTHERWISE) ARISING IN ANY WAY OUT OF THE USE
OF THIS SOFTWARE, EVEN IF ADVISED OF THE POSSIBILITY OF SUCH DAMAGE.
```

### Fontations

```text
Copyright (c) 2019 Fontations Developers

Permission is hereby granted, free of charge, to any
person obtaining a copy of this software and associated
documentation files (the "Software"), to deal in the
Software without restriction, including without
limitation the rights to use, copy, modify, merge,
publish, distribute, sublicense, and/or sell copies of
the Software, and to permit persons to whom the Software
is furnished to do so, subject to the following
conditions:

The above copyright notice and this permission notice
shall be included in all copies or substantial portions
of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF
ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED
TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A
PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT
SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY
CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION
OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR
IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER
DEALINGS IN THE SOFTWARE.
```

### Liberation fonts

```text
Digitized data copyright (c) 2010 Google Corporation with Reserved Font Arimo, Tinos and Cousine.
Copyright (c) 2012 Red Hat, Inc. with Reserved Font Name Liberation.

This Font Software is licensed under the SIL Open Font License,
Version 1.1.

This license is copied below, and is also available with a FAQ at:
http://scripts.sil.org/OFL

SIL OPEN FONT LICENSE Version 1.1 - 26 February 2007

PREAMBLE The goals of the Open Font License (OFL) are to stimulate
worldwide development of collaborative font projects, to support the font
creation efforts of academic and linguistic communities, and to provide
a free and open framework in which fonts may be shared and improved in
partnership with others.

The OFL allows the licensed fonts to be used, studied, modified and
redistributed freely as long as they are not sold by themselves.
The fonts, including any derivative works, can be bundled, embedded,
redistributed and/or sold with any software provided that any reserved
names are not used by derivative works.  The fonts and derivatives,
however, cannot be released under any other type of license.  The
requirement for fonts to remain under this license does not apply to
any document created using the fonts or their derivatives.

DEFINITIONS
"Font Software" refers to the set of files released by the Copyright
Holder(s) under this license and clearly marked as such.
This may include source files, build scripts and documentation.

"Reserved Font Name" refers to any names specified as such after the
copyright statement(s).

"Original Version" refers to the collection of Font Software components
as distributed by the Copyright Holder(s).

"Modified Version" refers to any derivative made by adding to, deleting,
or substituting ? in part or in whole ?
any of the components of the Original Version, by changing formats or
by porting the Font Software to a new environment.

"Author" refers to any designer, engineer, programmer, technical writer
or other person who contributed to the Font Software.

PERMISSION & CONDITIONS

Permission is hereby granted, free of charge, to any person obtaining a
copy of the Font Software, to use, study, copy, merge, embed, modify,
redistribute, and sell modified and unmodified copies of the Font
Software, subject to the following conditions:

1) Neither the Font Software nor any of its individual components,in
   Original or Modified Versions, may be sold by itself.

2) Original or Modified Versions of the Font Software may be bundled,
   redistributed and/or sold with any software, provided that each copy
   contains the above copyright notice and this license. These can be
   included either as stand-alone text files, human-readable headers or
   in the appropriate machine-readable metadata fields within text or
   binary files as long as those fields can be easily viewed by the user.

3) No Modified Version of the Font Software may use the Reserved Font
   Name(s) unless explicit written permission is granted by the
   corresponding Copyright Holder. This restriction only applies to the
   primary font name as presented to the users.

4) The name(s) of the Copyright Holder(s) or the Author(s) of the Font
   Software shall not be used to promote, endorse or advertise any
   Modified Version, except to acknowledge the contribution(s) of the
   Copyright Holder(s) and the Author(s) or with their explicit written
   permission.

5) The Font Software, modified or unmodified, in part or in whole, must
   be distributed entirely under this license, and must not be distributed
   under any other license. The requirement for fonts to remain under
   this license does not apply to any document created using the Font
   Software.

TERMINATION
This license becomes null and void if any of the above conditions are not met.

DISCLAIMER
THE FONT SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND,
EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED TO ANY WARRANTIES OF
MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT
OF COPYRIGHT, PATENT, TRADEMARK, OR OTHER RIGHT.  IN NO EVENT SHALL THE
COPYRIGHT HOLDER BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER LIABILITY,
INCLUDING ANY GENERAL, SPECIAL, INDIRECT, INCIDENTAL, OR CONSEQUENTIAL
DAMAGES, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING
FROM, OUT OF THE USE OR INABILITY TO USE THE FONT SOFTWARE OR FROM OTHER
DEALINGS IN THE FONT SOFTWARE.
```

### DejaVu fonts

```text
Fonts are (c) Bitstream (see below). DejaVu changes are in public domain.
Glyphs imported from Arev fonts are (c) Tavmjong Bah (see below)


Bitstream Vera Fonts Copyright
------------------------------

Copyright (c) 2003 by Bitstream, Inc. All Rights Reserved. Bitstream Vera is
a trademark of Bitstream, Inc.

Permission is hereby granted, free of charge, to any person obtaining a copy
of the fonts accompanying this license ("Fonts") and associated
documentation files (the "Font Software"), to reproduce and distribute the
Font Software, including without limitation the rights to use, copy, merge,
publish, distribute, and/or sell copies of the Font Software, and to permit
persons to whom the Font Software is furnished to do so, subject to the
following conditions:

The above copyright and trademark notices and this permission notice shall
be included in all copies of one or more of the Font Software typefaces.

The Font Software may be modified, altered, or added to, and in particular
the designs of glyphs or characters in the Fonts may be modified and
additional glyphs or characters may be added to the Fonts, only if the fonts
are renamed to names not containing either the words "Bitstream" or the word
"Vera".

This License becomes null and void to the extent applicable to Fonts or Font
Software that has been modified and is distributed under the "Bitstream
Vera" names.

The Font Software may be sold as part of a larger software package but no
copy of one or more of the Font Software typefaces may be sold by itself.

THE FONT SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS
OR IMPLIED, INCLUDING BUT NOT LIMITED TO ANY WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT OF COPYRIGHT, PATENT,
TRADEMARK, OR OTHER RIGHT. IN NO EVENT SHALL BITSTREAM OR THE GNOME
FOUNDATION BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER LIABILITY, INCLUDING
ANY GENERAL, SPECIAL, INDIRECT, INCIDENTAL, OR CONSEQUENTIAL DAMAGES,
WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF
THE USE OR INABILITY TO USE THE FONT SOFTWARE OR FROM OTHER DEALINGS IN THE
FONT SOFTWARE.

Except as contained in this notice, the names of Gnome, the Gnome
Foundation, and Bitstream Inc., shall not be used in advertising or
otherwise to promote the sale, use or other dealings in this Font Software
without prior written authorization from the Gnome Foundation or Bitstream
Inc., respectively. For further information, contact: fonts at gnome dot
org.

Arev Fonts Copyright
------------------------------

Copyright (c) 2006 by Tavmjong Bah. All Rights Reserved.

Permission is hereby granted, free of charge, to any person obtaining
a copy of the fonts accompanying this license ("Fonts") and
associated documentation files (the "Font Software"), to reproduce
and distribute the modifications to the Bitstream Vera Font Software,
including without limitation the rights to use, copy, merge, publish,
distribute, and/or sell copies of the Font Software, and to permit
persons to whom the Font Software is furnished to do so, subject to
the following conditions:

The above copyright and trademark notices and this permission notice
shall be included in all copies of one or more of the Font Software
typefaces.

The Font Software may be modified, altered, or added to, and in
particular the designs of glyphs or characters in the Fonts may be
modified and additional glyphs or characters may be added to the
Fonts, only if the fonts are renamed to names not containing either
the words "Tavmjong Bah" or the word "Arev".

This License becomes null and void to the extent applicable to Fonts
or Font Software that has been modified and is distributed under the 
"Tavmjong Bah Arev" names.

The Font Software may be sold as part of a larger software package but
no copy of one or more of the Font Software typefaces may be sold by
itself.

THE FONT SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND,
EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED TO ANY WARRANTIES OF
MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT
OF COPYRIGHT, PATENT, TRADEMARK, OR OTHER RIGHT. IN NO EVENT SHALL
TAVMJONG BAH BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER LIABILITY,
INCLUDING ANY GENERAL, SPECIAL, INDIRECT, INCIDENTAL, OR CONSEQUENTIAL
DAMAGES, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING
FROM, OUT OF THE USE OR INABILITY TO USE THE FONT SOFTWARE OR FROM
OTHER DEALINGS IN THE FONT SOFTWARE.

Except as contained in this notice, the name of Tavmjong Bah shall not
be used in advertising or otherwise to promote the sale, use or other
dealings in this Font Software without prior written authorization
from Tavmjong Bah. For further information, contact: tavmjong @ free
. fr.
```

### skcms

```text
Copyright (c) 2018 Google LLC All rights reserved.

Redistribution and use in source and binary forms, with or without
modification, are permitted provided that the following conditions are
met:

   * Redistributions of source code must retain the above copyright
notice, this list of conditions and the following disclaimer.
   * Redistributions in binary form must reproduce the above
copyright notice, this list of conditions and the following disclaimer
in the documentation and/or other materials provided with the
distribution.
   * Neither the name of Google LLC nor the names of its
contributors may be used to endorse or promote products derived from
this software without specific prior written permission.

THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND CONTRIBUTORS
"AS IS" AND ANY EXPRESS OR IMPLIED WARRANTIES, INCLUDING, BUT NOT
LIMITED TO, THE IMPLIED WARRANTIES OF MERCHANTABILITY AND FITNESS FOR
A PARTICULAR PURPOSE ARE DISCLAIMED. IN NO EVENT SHALL THE COPYRIGHT
OWNER OR CONTRIBUTORS BE LIABLE FOR ANY DIRECT, INDIRECT, INCIDENTAL,
SPECIAL, EXEMPLARY, OR CONSEQUENTIAL DAMAGES (INCLUDING, BUT NOT
LIMITED TO, PROCUREMENT OF SUBSTITUTE GOODS OR SERVICES; LOSS OF USE,
DATA, OR PROFITS; OR BUSINESS INTERRUPTION) HOWEVER CAUSED AND ON ANY
THEORY OF LIABILITY, WHETHER IN CONTRACT, STRICT LIABILITY, OR TORT
(INCLUDING NEGLIGENCE OR OTHERWISE) ARISING IN ANY WAY OUT OF THE USE
OF THIS SOFTWARE, EVEN IF ADVISED OF THE POSSIBILITY OF SUCH DAMAGE.
```

### fontconfig

```text
Copyright © 2000,2001,2002,2003,2004,2006,2007 Keith Packard
Copyright © 2005 Patrick Lam
Copyright © 2007 Dwayne Bailey and Translate.org.za
Copyright © 2009 Roozbeh Pournader
Copyright © 2008,2009,2010,2011,2012,2013,2014,2015,2016,2017,2018,2019,2020 Red Hat, Inc.
Copyright © 2008 Danilo Šegan
Copyright © 2012 Google, Inc.


Permission to use, copy, modify, distribute, and sell this software and its
documentation for any purpose is hereby granted without fee, provided that
the above copyright notice appear in all copies and that both that
copyright notice and this permission notice appear in supporting
documentation, and that the name of the author(s) not be used in
advertising or publicity pertaining to distribution of the software without
specific, written prior permission.  The authors make no
representations about the suitability of this software for any purpose.  It
is provided "as is" without express or implied warranty.

THE AUTHOR(S) DISCLAIMS ALL WARRANTIES WITH REGARD TO THIS SOFTWARE,
INCLUDING ALL IMPLIED WARRANTIES OF MERCHANTABILITY AND FITNESS, IN NO
EVENT SHALL THE AUTHOR(S) BE LIABLE FOR ANY SPECIAL, INDIRECT OR
CONSEQUENTIAL DAMAGES OR ANY DAMAGES WHATSOEVER RESULTING FROM LOSS OF USE,
DATA OR PROFITS, WHETHER IN AN ACTION OF CONTRACT, NEGLIGENCE OR OTHER
TORTIOUS ACTION, ARISING OUT OF OR IN CONNECTION WITH THE USE OR
PERFORMANCE OF THIS SOFTWARE.
```

The orthographies carry the same terms, with these copyrights besides:

```text
Copyright © 2006 Danis Jacquerye
Copyright © 2008 Neskie Manuel
Copyright © 2009 Reşat SABIQ
Copyright © 2011 Akira TAGOH
Copyright © 2012 Parag Nemade
Copyright © 2012 Pravin Satpute <psatpute@redhat.com>
Copyright © 2014 Abel Cheung
Copyright © 2017 Red Hat, Inc.
Copyright © 2022 Mike FABIAN
```

### Chromium `url/third_party/mozilla`

```text
Copyright 2007, Google Inc.
All rights reserved.

Redistribution and use in source and binary forms, with or without
modification, are permitted provided that the following conditions are
met:

    * Redistributions of source code must retain the above copyright
notice, this list of conditions and the following disclaimer.
    * Redistributions in binary form must reproduce the above
copyright notice, this list of conditions and the following disclaimer
in the documentation and/or other materials provided with the
distribution.
    * Neither the name of Google Inc. nor the names of its
contributors may be used to endorse or promote products derived from
this software without specific prior written permission.

THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND CONTRIBUTORS
"AS IS" AND ANY EXPRESS OR IMPLIED WARRANTIES, INCLUDING, BUT NOT
LIMITED TO, THE IMPLIED WARRANTIES OF MERCHANTABILITY AND FITNESS FOR
A PARTICULAR PURPOSE ARE DISCLAIMED. IN NO EVENT SHALL THE COPYRIGHT
OWNER OR CONTRIBUTORS BE LIABLE FOR ANY DIRECT, INDIRECT, INCIDENTAL,
SPECIAL, EXEMPLARY, OR CONSEQUENTIAL DAMAGES (INCLUDING, BUT NOT
LIMITED TO, PROCUREMENT OF SUBSTITUTE GOODS OR SERVICES; LOSS OF USE,
DATA, OR PROFITS; OR BUSINESS INTERRUPTION) HOWEVER CAUSED AND ON ANY
THEORY OF LIABILITY, WHETHER IN CONTRACT, STRICT LIABILITY, OR TORT
(INCLUDING NEGLIGENCE OR OTHERWISE) ARISING IN ANY WAY OUT OF THE USE
OF THIS SOFTWARE, EVEN IF ADVISED OF THE POSSIBILITY OF SUCH DAMAGE.

-------------------------------------------------------------------------------

The file url_parse.cc is based on nsURLParsers.cc from Mozilla. This file is
licensed separately as follows:

The contents of this file are subject to the Mozilla Public License Version
1.1 (the "License"); you may not use this file except in compliance with
the License. You may obtain a copy of the License at
http://www.mozilla.org/MPL/

Software distributed under the License is distributed on an "AS IS" basis,
WITHOUT WARRANTY OF ANY KIND, either express or implied. See the License
for the specific language governing rights and limitations under the
License.

The Original Code is mozilla.org code.

The Initial Developer of the Original Code is
Netscape Communications Corporation.
Portions created by the Initial Developer are Copyright (C) 1998
the Initial Developer. All Rights Reserved.

Contributor(s):
  Darin Fisher (original author)

Alternatively, the contents of this file may be used under the terms of
either the GNU General Public License Version 2 or later (the "GPL"), or
the GNU Lesser General Public License Version 2.1 or later (the "LGPL"),
in which case the provisions of the GPL or the LGPL are applicable instead
of those above. If you wish to allow use of your version of this file only
under the terms of either the GPL or the LGPL, and not to allow others to
use your version of this file under the terms of the MPL, indicate your
decision by deleting the provisions above and replace them with the notice
and other provisions required by the GPL or the LGPL. If you do not delete
the provisions above, a recipient may use your version of this file under
the terms of any one of the MPL, the GPL or the LGPL.
```

### web-platform-tests

```text
# The 3-Clause BSD License

Copyright © web-platform-tests contributors

Redistribution and use in source and binary forms, with or without modification, are permitted provided that the following conditions are met:

1. Redistributions of source code must retain the above copyright notice, this list of conditions and the following disclaimer.
2. Redistributions in binary form must reproduce the above copyright notice, this list of conditions and the following disclaimer in the documentation and/or other materials provided with the distribution.
3. Neither the name of the copyright holder nor the names of its contributors may be used to endorse or promote products derived from this software without specific prior written permission.

THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND CONTRIBUTORS "AS IS" AND ANY EXPRESS OR IMPLIED WARRANTIES, INCLUDING, BUT NOT LIMITED TO, THE IMPLIED WARRANTIES OF MERCHANTABILITY AND FITNESS FOR A PARTICULAR PURPOSE ARE DISCLAIMED. IN NO EVENT SHALL THE COPYRIGHT HOLDER OR CONTRIBUTORS BE LIABLE FOR ANY DIRECT, INDIRECT, INCIDENTAL, SPECIAL, EXEMPLARY, OR CONSEQUENTIAL DAMAGES (INCLUDING, BUT NOT LIMITED TO, PROCUREMENT OF SUBSTITUTE GOODS OR SERVICES; LOSS OF USE, DATA, OR PROFITS; OR BUSINESS INTERRUPTION) HOWEVER CAUSED AND ON ANY THEORY OF LIABILITY, WHETHER IN CONTRACT, STRICT LIABILITY, OR TORT (INCLUDING NEGLIGENCE OR OTHERWISE) ARISING IN ANY WAY OUT OF THE USE OF THIS SOFTWARE, EVEN IF ADVISED OF THE POSSIBILITY OF SUCH DAMAGE.
```

### quiche

```text
// Copyright 2015 The Chromium Authors. All rights reserved.
//
// Redistribution and use in source and binary forms, with or without
// modification, are permitted provided that the following conditions are
// met:
//
//    * Redistributions of source code must retain the above copyright
// notice, this list of conditions and the following disclaimer.
//    * Redistributions in binary form must reproduce the above
// copyright notice, this list of conditions and the following disclaimer
// in the documentation and/or other materials provided with the
// distribution.
//    * Neither the name of Google Inc. nor the names of its
// contributors may be used to endorse or promote products derived from
// this software without specific prior written permission.
//
// THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND CONTRIBUTORS
// "AS IS" AND ANY EXPRESS OR IMPLIED WARRANTIES, INCLUDING, BUT NOT
// LIMITED TO, THE IMPLIED WARRANTIES OF MERCHANTABILITY AND FITNESS FOR
// A PARTICULAR PURPOSE ARE DISCLAIMED. IN NO EVENT SHALL THE COPYRIGHT
// OWNER OR CONTRIBUTORS BE LIABLE FOR ANY DIRECT, INDIRECT, INCIDENTAL,
// SPECIAL, EXEMPLARY, OR CONSEQUENTIAL DAMAGES (INCLUDING, BUT NOT
// LIMITED TO, PROCUREMENT OF SUBSTITUTE GOODS OR SERVICES; LOSS OF USE,
// DATA, OR PROFITS; OR BUSINESS INTERRUPTION) HOWEVER CAUSED AND ON ANY
// THEORY OF LIABILITY, WHETHER IN CONTRACT, STRICT LIABILITY, OR TORT
// (INCLUDING NEGLIGENCE OR OTHERWISE) ARISING IN ANY WAY OUT OF THE USE
// OF THIS SOFTWARE, EVEN IF ADVISED OF THE POSSIBILITY OF SUCH DAMAGE.
```

### BoringSSL

```text

                                 Apache License
                           Version 2.0, January 2004
                        http://www.apache.org/licenses/

   TERMS AND CONDITIONS FOR USE, REPRODUCTION, AND DISTRIBUTION

   1. Definitions.

      "License" shall mean the terms and conditions for use, reproduction,
      and distribution as defined by Sections 1 through 9 of this document.

      "Licensor" shall mean the copyright owner or entity authorized by
      the copyright owner that is granting the License.

      "Legal Entity" shall mean the union of the acting entity and all
      other entities that control, are controlled by, or are under common
      control with that entity. For the purposes of this definition,
      "control" means (i) the power, direct or indirect, to cause the
      direction or management of such entity, whether by contract or
      otherwise, or (ii) ownership of fifty percent (50%) or more of the
      outstanding shares, or (iii) beneficial ownership of such entity.

      "You" (or "Your") shall mean an individual or Legal Entity
      exercising permissions granted by this License.

      "Source" form shall mean the preferred form for making modifications,
      including but not limited to software source code, documentation
      source, and configuration files.

      "Object" form shall mean any form resulting from mechanical
      transformation or translation of a Source form, including but
      not limited to compiled object code, generated documentation,
      and conversions to other media types.

      "Work" shall mean the work of authorship, whether in Source or
      Object form, made available under the License, as indicated by a
      copyright notice that is included in or attached to the work
      (an example is provided in the Appendix below).

      "Derivative Works" shall mean any work, whether in Source or Object
      form, that is based on (or derived from) the Work and for which the
      editorial revisions, annotations, elaborations, or other modifications
      represent, as a whole, an original work of authorship. For the purposes
      of this License, Derivative Works shall not include works that remain
      separable from, or merely link (or bind by name) to the interfaces of,
      the Work and Derivative Works thereof.

      "Contribution" shall mean any work of authorship, including
      the original version of the Work and any modifications or additions
      to that Work or Derivative Works thereof, that is intentionally
      submitted to Licensor for inclusion in the Work by the copyright owner
      or by an individual or Legal Entity authorized to submit on behalf of
      the copyright owner. For the purposes of this definition, "submitted"
      means any form of electronic, verbal, or written communication sent
      to the Licensor or its representatives, including but not limited to
      communication on electronic mailing lists, source code control systems,
      and issue tracking systems that are managed by, or on behalf of, the
      Licensor for the purpose of discussing and improving the Work, but
      excluding communication that is conspicuously marked or otherwise
      designated in writing by the copyright owner as "Not a Contribution."

      "Contributor" shall mean Licensor and any individual or Legal Entity
      on behalf of whom a Contribution has been received by Licensor and
      subsequently incorporated within the Work.

   2. Grant of Copyright License. Subject to the terms and conditions of
      this License, each Contributor hereby grants to You a perpetual,
      worldwide, non-exclusive, no-charge, royalty-free, irrevocable
      copyright license to reproduce, prepare Derivative Works of,
      publicly display, publicly perform, sublicense, and distribute the
      Work and such Derivative Works in Source or Object form.

   3. Grant of Patent License. Subject to the terms and conditions of
      this License, each Contributor hereby grants to You a perpetual,
      worldwide, non-exclusive, no-charge, royalty-free, irrevocable
      (except as stated in this section) patent license to make, have made,
      use, offer to sell, sell, import, and otherwise transfer the Work,
      where such license applies only to those patent claims licensable
      by such Contributor that are necessarily infringed by their
      Contribution(s) alone or by combination of their Contribution(s)
      with the Work to which such Contribution(s) was submitted. If You
      institute patent litigation against any entity (including a
      cross-claim or counterclaim in a lawsuit) alleging that the Work
      or a Contribution incorporated within the Work constitutes direct
      or contributory patent infringement, then any patent licenses
      granted to You under this License for that Work shall terminate
      as of the date such litigation is filed.

   4. Redistribution. You may reproduce and distribute copies of the
      Work or Derivative Works thereof in any medium, with or without
      modifications, and in Source or Object form, provided that You
      meet the following conditions:

      (a) You must give any other recipients of the Work or
          Derivative Works a copy of this License; and

      (b) You must cause any modified files to carry prominent notices
          stating that You changed the files; and

      (c) You must retain, in the Source form of any Derivative Works
          that You distribute, all copyright, patent, trademark, and
          attribution notices from the Source form of the Work,
          excluding those notices that do not pertain to any part of
          the Derivative Works; and

      (d) If the Work includes a "NOTICE" text file as part of its
          distribution, then any Derivative Works that You distribute must
          include a readable copy of the attribution notices contained
          within such NOTICE file, excluding those notices that do not
          pertain to any part of the Derivative Works, in at least one
          of the following places: within a NOTICE text file distributed
          as part of the Derivative Works; within the Source form or
          documentation, if provided along with the Derivative Works; or,
          within a display generated by the Derivative Works, if and
          wherever such third-party notices normally appear. The contents
          of the NOTICE file are for informational purposes only and
          do not modify the License. You may add Your own attribution
          notices within Derivative Works that You distribute, alongside
          or as an addendum to the NOTICE text from the Work, provided
          that such additional attribution notices cannot be construed
          as modifying the License.

      You may add Your own copyright statement to Your modifications and
      may provide additional or different license terms and conditions
      for use, reproduction, or distribution of Your modifications, or
      for any such Derivative Works as a whole, provided Your use,
      reproduction, and distribution of the Work otherwise complies with
      the conditions stated in this License.

   5. Submission of Contributions. Unless You explicitly state otherwise,
      any Contribution intentionally submitted for inclusion in the Work
      by You to the Licensor shall be under the terms and conditions of
      this License, without any additional terms or conditions.
      Notwithstanding the above, nothing herein shall supersede or modify
      the terms of any separate license agreement you may have executed
      with Licensor regarding such Contributions.

   6. Trademarks. This License does not grant permission to use the trade
      names, trademarks, service marks, or product names of the Licensor,
      except as required for reasonable and customary use in describing the
      origin of the Work and reproducing the content of the NOTICE file.

   7. Disclaimer of Warranty. Unless required by applicable law or
      agreed to in writing, Licensor provides the Work (and each
      Contributor provides its Contributions) on an "AS IS" BASIS,
      WITHOUT WARRANTIES OR CONDITIONS OF ANY KIND, either express or
      implied, including, without limitation, any warranties or conditions
      of TITLE, NON-INFRINGEMENT, MERCHANTABILITY, or FITNESS FOR A
      PARTICULAR PURPOSE. You are solely responsible for determining the
      appropriateness of using or redistributing the Work and assume any
      risks associated with Your exercise of permissions under this License.

   8. Limitation of Liability. In no event and under no legal theory,
      whether in tort (including negligence), contract, or otherwise,
      unless required by applicable law (such as deliberate and grossly
      negligent acts) or agreed to in writing, shall any Contributor be
      liable to You for damages, including any direct, indirect, special,
      incidental, or consequential damages of any character arising as a
      result of this License or out of the use or inability to use the
      Work (including but not limited to damages for loss of goodwill,
      work stoppage, computer failure or malfunction, or any and all
      other commercial damages or losses), even if such Contributor
      has been advised of the possibility of such damages.

   9. Accepting Warranty or Additional Liability. While redistributing
      the Work or Derivative Works thereof, You may choose to offer,
      and charge a fee for, acceptance of support, warranty, indemnity,
      or other liability obligations and/or rights consistent with this
      License. However, in accepting such obligations, You may act only
      on Your own behalf and on Your sole responsibility, not on behalf
      of any other Contributor, and only if You agree to indemnify,
      defend, and hold each Contributor harmless for any liability
      incurred by, or claims asserted against, such Contributor by reason
      of your accepting any such warranty or additional liability.

   END OF TERMS AND CONDITIONS

   APPENDIX: How to apply the Apache License to your work.

      To apply the Apache License to your work, attach the following
      boilerplate notice, with the fields enclosed by brackets "[]"
      replaced with your own identifying information. (Don't include
      the brackets!)  The text should be enclosed in the appropriate
      comment syntax for the file format. We also recommend that a
      file or class name and description of purpose be included on the
      same "printed page" as the copyright notice for easier
      identification within third-party archives.

   Copyright [yyyy] [name of copyright owner]

   Licensed under the Apache License, Version 2.0 (the "License");
   you may not use this file except in compliance with the License.
   You may obtain a copy of the License at

       http://www.apache.org/licenses/LICENSE-2.0

   Unless required by applicable law or agreed to in writing, software
   distributed under the License is distributed on an "AS IS" BASIS,
   WITHOUT WARRANTIES OR CONDITIONS OF ANY KIND, either express or implied.
   See the License for the specific language governing permissions and
   limitations under the License.


Licenses for support code
-------------------------

Parts of the TLS test suite are under the Go license. This code is not included
in BoringSSL (i.e. libcrypto and libssl) when compiled, however, so
distributing code linked against BoringSSL does not trigger this license:

Copyright (c) 2009 The Go Authors. All rights reserved.

Redistribution and use in source and binary forms, with or without
modification, are permitted provided that the following conditions are
met:

   * Redistributions of source code must retain the above copyright
notice, this list of conditions and the following disclaimer.
   * Redistributions in binary form must reproduce the above
copyright notice, this list of conditions and the following disclaimer
in the documentation and/or other materials provided with the
distribution.
   * Neither the name of Google Inc. nor the names of its
contributors may be used to endorse or promote products derived from
this software without specific prior written permission.

THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND CONTRIBUTORS
"AS IS" AND ANY EXPRESS OR IMPLIED WARRANTIES, INCLUDING, BUT NOT
LIMITED TO, THE IMPLIED WARRANTIES OF MERCHANTABILITY AND FITNESS FOR
A PARTICULAR PURPOSE ARE DISCLAIMED. IN NO EVENT SHALL THE COPYRIGHT
OWNER OR CONTRIBUTORS BE LIABLE FOR ANY DIRECT, INDIRECT, INCIDENTAL,
SPECIAL, EXEMPLARY, OR CONSEQUENTIAL DAMAGES (INCLUDING, BUT NOT
LIMITED TO, PROCUREMENT OF SUBSTITUTE GOODS OR SERVICES; LOSS OF USE,
DATA, OR PROFITS; OR BUSINESS INTERRUPTION) HOWEVER CAUSED AND ON ANY
THEORY OF LIABILITY, WHETHER IN CONTRACT, STRICT LIABILITY, OR TORT
(INCLUDING NEGLIGENCE OR OTHERWISE) ARISING IN ANY WAY OUT OF THE USE
OF THIS SOFTWARE, EVEN IF ADVISED OF THE POSSIBILITY OF SUCH DAMAGE.
```

### png

```text
Copyright (c) 2015 nwin

Permission is hereby granted, free of charge, to any
person obtaining a copy of this software and associated
documentation files (the "Software"), to deal in the
Software without restriction, including without
limitation the rights to use, copy, modify, merge,
publish, distribute, sublicense, and/or sell copies of
the Software, and to permit persons to whom the Software
is furnished to do so, subject to the following
conditions:

The above copyright notice and this permission notice
shall be included in all copies or substantial portions
of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF
ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED
TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A
PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT
SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY
CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION
OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR
IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER
DEALINGS IN THE SOFTWARE.
```

### xml

```text
The MIT License (MIT)

Copyright (c) 2014 Vladimir Matveev

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
```

### Fiat Cryptography

BoringSSL's `third_party/fiat/LICENSE`:

```text
The Apache License, Version 2.0 (Apache-2.0)

Copyright 2015-2020 the fiat-crypto authors (see the AUTHORS file)

Licensed under the Apache License, Version 2.0 (the "License");
you may not use this file except in compliance with the License.
You may obtain a copy of the License at

    http://www.apache.org/licenses/LICENSE-2.0

Unless required by applicable law or agreed to in writing, software
distributed under the License is distributed on an "AS IS" BASIS,
WITHOUT WARRANTIES OR CONDITIONS OF ANY KIND, either express or implied.
See the License for the specific language governing permissions and
limitations under the License.
```

fiat-crypto's `COPYRIGHT`:

```text
SPDX-License-Identifier: MIT OR Apache-2.0 OR BSD-1-Clause

Fiat Cryptography is licensed under the MIT License <LICENSE-MIT> or
<http://opensource.org/licenses/MIT>, the Apache License, Version 2.0
<LICENSE-APACHE> or <http://www.apache.org/licenses/LICENSE-2.0>, or
the BSD 1-Clause License <LICENSE-BSD-1> or
<https://spdx.org/licenses/BSD-1-Clause.html>, at your option.
```

### Brotli

```text
Copyright (c) 2009, 2010, 2013-2016 by the Brotli Authors.

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in
all copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT.  IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN
THE SOFTWARE.
```

### zlib

```text
Copyright notice:

 (C) 1995-2026 Jean-loup Gailly and Mark Adler

  This software is provided 'as-is', without any express or implied
  warranty.  In no event will the authors be held liable for any damages
  arising from the use of this software.

  Permission is granted to anyone to use this software for any purpose,
  including commercial applications, and to alter it and redistribute it
  freely, subject to the following restrictions:

  1. The origin of this software must not be misrepresented; you must not
     claim that you wrote the original software. If you use this software
     in a product, an acknowledgment in the product documentation would be
     appreciated but is not required.
  2. Altered source versions must be plainly marked as such, and must not be
     misrepresented as being the original software.
  3. This notice may not be removed or altered from any source distribution.

  Jean-loup Gailly        Mark Adler
  jloup@gzip.org          madler@alumni.caltech.edu
```

### libjpeg-turbo

This software is based in part on the work of the Independent JPEG Group.

```text
The authors make NO WARRANTY or representation, either express or implied,
with respect to this software, its quality, accuracy, merchantability, or
fitness for a particular purpose.  This software is provided "AS IS", and you,
its user, assume the entire risk as to its quality and accuracy.

This software is copyright (C) 1991-2010, Thomas G. Lane, Guido Vollbeding.
All Rights Reserved except as specified below.

Permission is hereby granted to use, copy, modify, and distribute this
software (or portions thereof) for any purpose, without fee, subject to these
conditions:
(1) If any part of the source code for this software is distributed, then this
README file must be included, with this copyright and no-warranty notice
unaltered; and any additions, deletions, or changes to the original files
must be clearly indicated in accompanying documentation.
(2) If only executable code is distributed, then the accompanying
documentation must state that "this software is based in part on the work of
the Independent JPEG Group".
(3) Permission for use of this software is granted only if the user accepts
full responsibility for any undesirable consequences; the authors accept
NO LIABILITY for damages of any kind.

These conditions apply to any software derived from or based on the IJG code,
not just to the unmodified library.  If you use our work, you ought to
acknowledge us.

Permission is NOT granted for the use of any IJG author's name or company name
in advertising or publicity relating to this software or products derived from
it.  This software may be referred to only as "the Independent JPEG Group's
software".

We specifically permit and encourage the use of this software as the basis of
commercial products, provided that all warranty or liability claims are
assumed by the product vendor.
```

### libwebp

```
Copyright (c) 2010, Google Inc. All rights reserved.

Redistribution and use in source and binary forms, with or without
modification, are permitted provided that the following conditions are
met:

  * Redistributions of source code must retain the above copyright
    notice, this list of conditions and the following disclaimer.

  * Redistributions in binary form must reproduce the above copyright
    notice, this list of conditions and the following disclaimer in
    the documentation and/or other materials provided with the
    distribution.

  * Neither the name of Google nor the names of its contributors may
    be used to endorse or promote products derived from this software
    without specific prior written permission.

THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND CONTRIBUTORS
"AS IS" AND ANY EXPRESS OR IMPLIED WARRANTIES, INCLUDING, BUT NOT
LIMITED TO, THE IMPLIED WARRANTIES OF MERCHANTABILITY AND FITNESS FOR
A PARTICULAR PURPOSE ARE DISCLAIMED. IN NO EVENT SHALL THE COPYRIGHT
HOLDER OR CONTRIBUTORS BE LIABLE FOR ANY DIRECT, INDIRECT, INCIDENTAL,
SPECIAL, EXEMPLARY, OR CONSEQUENTIAL DAMAGES (INCLUDING, BUT NOT
LIMITED TO, PROCUREMENT OF SUBSTITUTE GOODS OR SERVICES; LOSS OF USE,
DATA, OR PROFITS; OR BUSINESS INTERRUPTION) HOWEVER CAUSED AND ON ANY
THEORY OF LIABILITY, WHETHER IN CONTRACT, STRICT LIABILITY, OR TORT
(INCLUDING NEGLIGENCE OR OTHERWISE) ARISING IN ANY WAY OUT OF THE USE
OF THIS SOFTWARE, EVEN IF ADVISED OF THE POSSIBILITY OF SUCH DAMAGE.
```

```
Additional IP Rights Grant (Patents)
------------------------------------

"These implementations" means the copyrightable works that implement the WebM
codecs distributed by Google as part of the WebM Project.

Google hereby grants to you a perpetual, worldwide, non-exclusive, no-charge,
royalty-free, irrevocable (except as stated in this section) patent license to
make, have made, use, offer to sell, sell, import, transfer, and otherwise
run, modify and propagate the contents of these implementations of WebM, where
such license applies only to those patent claims, both currently owned by
Google and acquired in the future, licensable by Google that are necessarily
infringed by these implementations of WebM. This grant does not include claims
that would be infringed only as a consequence of further modification of these
implementations. If you or your agent or exclusive licensee institute or order
or agree to the institution of patent litigation or any other patent
enforcement activity against any entity (including a cross-claim or
counterclaim in a lawsuit) alleging that any of these implementations of WebM
or any code incorporated within any of these implementations of WebM
constitute direct or contributory patent infringement, or inducement of
patent infringement, then any patent rights granted to you under this License
for these implementations of WebM shall terminate as of the date such
litigation is filed.
```

### libaom

```text
Copyright (c) 2016, Alliance for Open Media. All rights reserved.

Redistribution and use in source and binary forms, with or without
modification, are permitted provided that the following conditions
are met:

1. Redistributions of source code must retain the above copyright
   notice, this list of conditions and the following disclaimer.

2. Redistributions in binary form must reproduce the above copyright
   notice, this list of conditions and the following disclaimer in
   the documentation and/or other materials provided with the
   distribution.

THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND CONTRIBUTORS
"AS IS" AND ANY EXPRESS OR IMPLIED WARRANTIES, INCLUDING, BUT NOT
LIMITED TO, THE IMPLIED WARRANTIES OF MERCHANTABILITY AND FITNESS
FOR A PARTICULAR PURPOSE ARE DISCLAIMED. IN NO EVENT SHALL THE
COPYRIGHT HOLDER OR CONTRIBUTORS BE LIABLE FOR ANY DIRECT, INDIRECT,
INCIDENTAL, SPECIAL, EXEMPLARY, OR CONSEQUENTIAL DAMAGES (INCLUDING,
BUT NOT LIMITED TO, PROCUREMENT OF SUBSTITUTE GOODS OR SERVICES;
LOSS OF USE, DATA, OR PROFITS; OR BUSINESS INTERRUPTION) HOWEVER
CAUSED AND ON ANY THEORY OF LIABILITY, WHETHER IN CONTRACT, STRICT
LIABILITY, OR TORT (INCLUDING NEGLIGENCE OR OTHERWISE) ARISING IN
ANY WAY OUT OF THE USE OF THIS SOFTWARE, EVEN IF ADVISED OF THE
POSSIBILITY OF SUCH DAMAGE.
```

```text
Alliance for Open Media Patent License 1.0

1. License Terms.

1.1. Patent License. Subject to the terms and conditions of this License, each
     Licensor, on behalf of itself and successors in interest and assigns,
     grants Licensee a non-sublicensable, perpetual, worldwide, non-exclusive,
     no-charge, royalty-free, irrevocable (except as expressly stated in this
     License) patent license to its Necessary Claims to make, use, sell, offer
     for sale, import or distribute any Implementation.

1.2. Conditions.

1.2.1. Availability. As a condition to the grant of rights to Licensee to make,
       sell, offer for sale, import or distribute an Implementation under
       Section 1.1, Licensee must make its Necessary Claims available under
       this License, and must reproduce this License with any Implementation
       as follows:

       a. For distribution in source code, by including this License in the
          root directory of the source code with its Implementation.

       b. For distribution in any other form (including binary, object form,
          and/or hardware description code (e.g., HDL, RTL, Gate Level Netlist,
          GDSII, etc.)), by including this License in the documentation, legal
          notices, and/or other written materials provided with the
          Implementation.

1.2.2. Additional Conditions. This license is directly from Licensor to
       Licensee.  Licensee acknowledges as a condition of benefiting from it
       that no rights from Licensor are received from suppliers, distributors,
       or otherwise in connection with this License.

1.3. Defensive Termination. If any Licensee, its Affiliates, or its agents
     initiates patent litigation or files, maintains, or voluntarily
     participates in a lawsuit against another entity or any person asserting
     that any Implementation infringes Necessary Claims, any patent licenses
     granted under this License directly to the Licensee are immediately
     terminated as of the date of the initiation of action unless 1) that suit
     was in response to a corresponding suit regarding an Implementation first
     brought against an initiating entity, or 2) that suit was brought to
     enforce the terms of this License (including intervention in a third-party
     action by a Licensee).

1.4. Disclaimers. The Reference Implementation and Specification are provided
     "AS IS" and without warranty. The entire risk as to implementing or
     otherwise using the Reference Implementation or Specification is assumed
     by the implementer and user. Licensor expressly disclaims any warranties
     (express, implied, or otherwise), including implied warranties of
     merchantability, non-infringement, fitness for a particular purpose, or
     title, related to the material. IN NO EVENT WILL LICENSOR BE LIABLE TO
     ANY OTHER PARTY FOR LOST PROFITS OR ANY FORM OF INDIRECT, SPECIAL,
     INCIDENTAL, OR CONSEQUENTIAL DAMAGES OF ANY CHARACTER FROM ANY CAUSES OF
     ACTION OF ANY KIND WITH RESPECT TO THIS LICENSE, WHETHER BASED ON BREACH
     OF CONTRACT, TORT (INCLUDING NEGLIGENCE), OR OTHERWISE, AND WHETHER OR
     NOT THE OTHER PARTY HAS BEEN ADVISED OF THE POSSIBILITY OF SUCH DAMAGE.

2. Definitions.

2.1. Affiliate.  "Affiliate" means an entity that directly or indirectly
     Controls, is Controlled by, or is under common Control of that party.

2.2. Control. "Control" means direct or indirect control of more than 50% of
     the voting power to elect directors of that corporation, or for any other
     entity, the power to direct management of such entity.

2.3. Decoder.  "Decoder" means any decoder that conforms fully with all
     non-optional portions of the Specification.

2.4. Encoder.  "Encoder" means any encoder that produces a bitstream that can
     be decoded by a Decoder only to the extent it produces such a bitstream.

2.5. Final Deliverable.  "Final Deliverable" means the final version of a
     deliverable approved by the Alliance for Open Media as a Final
     Deliverable.

2.6. Implementation.  "Implementation" means any implementation, including the
     Reference Implementation, that is an Encoder and/or a Decoder. An
     Implementation also includes components of an Implementation only to the
     extent they are used as part of an Implementation.

2.7. License. "License" means this license.

2.8. Licensee. "Licensee" means any person or entity who exercises patent
     rights granted under this License.

2.9. Licensor.  "Licensor" means (i) any Licensee that makes, sells, offers
     for sale, imports or distributes any Implementation, or (ii) a person
     or entity that has a licensing obligation to the Implementation as a
     result of its membership and/or participation in the Alliance for Open
     Media working group that developed the Specification.

2.10. Necessary Claims.  "Necessary Claims" means all claims of patents or
      patent applications, (a) that currently or at any time in the future,
      are owned or controlled by the Licensor, and (b) (i) would be an
      Essential Claim as defined by the W3C Policy as of February 5, 2004
      (https://www.w3.org/Consortium/Patent-Policy-20040205/#def-essential)
      as if the Specification was a W3C Recommendation; or (ii) are infringed
      by the Reference Implementation.

2.11. Reference Implementation. "Reference Implementation" means an Encoder
      and/or Decoder released by the Alliance for Open Media as a Final
      Deliverable.

2.12. Specification. "Specification" means the specification designated by
      the Alliance for Open Media as a Final Deliverable for which this
      License was issued.
```

### OpenH264

```text
Copyright (c) 2013, Cisco Systems
All rights reserved.

Redistribution and use in source and binary forms, with or without modification,
are permitted provided that the following conditions are met:

* Redistributions of source code must retain the above copyright notice, this
  list of conditions and the following disclaimer.

* Redistributions in binary form must reproduce the above copyright notice, this
  list of conditions and the following disclaimer in the documentation and/or
  other materials provided with the distribution.

THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND CONTRIBUTORS "AS IS" AND
ANY EXPRESS OR IMPLIED WARRANTIES, INCLUDING, BUT NOT LIMITED TO, THE IMPLIED
WARRANTIES OF MERCHANTABILITY AND FITNESS FOR A PARTICULAR PURPOSE ARE
DISCLAIMED. IN NO EVENT SHALL THE COPYRIGHT HOLDER OR CONTRIBUTORS BE LIABLE FOR
ANY DIRECT, INDIRECT, INCIDENTAL, SPECIAL, EXEMPLARY, OR CONSEQUENTIAL DAMAGES
(INCLUDING, BUT NOT LIMITED TO, PROCUREMENT OF SUBSTITUTE GOODS OR SERVICES;
LOSS OF USE, DATA, OR PROFITS; OR BUSINESS INTERRUPTION) HOWEVER CAUSED AND ON
ANY THEORY OF LIABILITY, WHETHER IN CONTRACT, STRICT LIABILITY, OR TORT
(INCLUDING NEGLIGENCE OR OTHERWISE) ARISING IN ANY WAY OUT OF THE USE OF THIS
SOFTWARE, EVEN IF ADVISED OF THE POSSIBILITY OF SUCH DAMAGE.
```

### IETF RFC 6716

```text
Copyright 1994-2011 IETF Trust, Xiph.Org, Skype Limited, Octasic,
                    Jean-Marc Valin, Timothy B. Terriberry,
                    CSIRO, Gregory Maxwell, Mark Borgerding,
                    Erik de Castro Lopo. All rights reserved.

This file is extracted from RFC6716. Please see that RFC for additional
information.

Redistribution and use in source and binary forms, with or without
modification, are permitted provided that the following conditions
are met:

- Redistributions of source code must retain the above copyright
notice, this list of conditions and the following disclaimer.

- Redistributions in binary form must reproduce the above copyright
notice, this list of conditions and the following disclaimer in the
documentation and/or other materials provided with the distribution.

- Neither the name of Internet Society, IETF or IETF Trust, nor the
names of specific contributors, may be used to endorse or promote
products derived from this software without specific prior written
permission.

THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND CONTRIBUTORS
``AS IS'' AND ANY EXPRESS OR IMPLIED WARRANTIES, INCLUDING, BUT NOT
LIMITED TO, THE IMPLIED WARRANTIES OF MERCHANTABILITY AND FITNESS FOR
A PARTICULAR PURPOSE ARE DISCLAIMED. IN NO EVENT SHALL THE COPYRIGHT OWNER
OR CONTRIBUTORS BE LIABLE FOR ANY DIRECT, INDIRECT, INCIDENTAL, SPECIAL,
EXEMPLARY, OR CONSEQUENTIAL DAMAGES (INCLUDING, BUT NOT LIMITED TO,
PROCUREMENT OF SUBSTITUTE GOODS OR SERVICES; LOSS OF USE, DATA, OR
PROFITS; OR BUSINESS INTERRUPTION) HOWEVER CAUSED AND ON ANY THEORY OF
LIABILITY, WHETHER IN CONTRACT, STRICT LIABILITY, OR TORT (INCLUDING
NEGLIGENCE OR OTHERWISE) ARISING IN ANY WAY OUT OF THE USE OF THIS
SOFTWARE, EVEN IF ADVISED OF THE POSSIBILITY OF SUCH DAMAGE.
```

### Vorbis I specification

```text
Ogg Vorbis is the first Ogg audio CODEC. Anyone may freely use and distribute the Ogg and
Vorbis specification, whether in a private, public or corporate capacity. However, the Xiph.Org
Foundation and the Ogg project (xiph.org) reserve the right to set the Ogg Vorbis specification
and certify specification compliance.

Ogg, Vorbis, Xiph.Org Foundation and their logos are trademarks (tm) of the Xiph.Org
Foundation. These pages are copyright (C) 1994-2015 Xiph.Org Foundation. All rights
reserved.
```

### libvpx

```text
Copyright (c) 2010, The WebM Project authors. All rights reserved.

Redistribution and use in source and binary forms, with or without
modification, are permitted provided that the following conditions are
met:

  * Redistributions of source code must retain the above copyright
    notice, this list of conditions and the following disclaimer.

  * Redistributions in binary form must reproduce the above copyright
    notice, this list of conditions and the following disclaimer in
    the documentation and/or other materials provided with the
    distribution.

  * Neither the name of Google, nor the WebM Project, nor the names
    of its contributors may be used to endorse or promote products
    derived from this software without specific prior written
    permission.

THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND CONTRIBUTORS
"AS IS" AND ANY EXPRESS OR IMPLIED WARRANTIES, INCLUDING, BUT NOT
LIMITED TO, THE IMPLIED WARRANTIES OF MERCHANTABILITY AND FITNESS FOR
A PARTICULAR PURPOSE ARE DISCLAIMED. IN NO EVENT SHALL THE COPYRIGHT
HOLDER OR CONTRIBUTORS BE LIABLE FOR ANY DIRECT, INDIRECT, INCIDENTAL,
SPECIAL, EXEMPLARY, OR CONSEQUENTIAL DAMAGES (INCLUDING, BUT NOT
LIMITED TO, PROCUREMENT OF SUBSTITUTE GOODS OR SERVICES; LOSS OF USE,
DATA, OR PROFITS; OR BUSINESS INTERRUPTION) HOWEVER CAUSED AND ON ANY
THEORY OF LIABILITY, WHETHER IN CONTRACT, STRICT LIABILITY, OR TORT
(INCLUDING NEGLIGENCE OR OTHERWISE) ARISING IN ANY WAY OUT OF THE USE
OF THIS SOFTWARE, EVEN IF ADVISED OF THE POSSIBILITY OF SUCH DAMAGE.
```

```text
Additional IP Rights Grant (Patents)
------------------------------------

"These implementations" means the copyrightable works that implement the WebM
codecs distributed by Google as part of the WebM Project.

Google hereby grants to you a perpetual, worldwide, non-exclusive, no-charge,
royalty-free, irrevocable (except as stated in this section) patent license to
make, have made, use, offer to sell, sell, import, transfer, and otherwise
run, modify and propagate the contents of these implementations of WebM, where
such license applies only to those patent claims, both currently owned by
Google and acquired in the future, licensable by Google that are necessarily
infringed by these implementations of WebM. This grant does not include claims
that would be infringed only as a consequence of further modification of these
implementations. If you or your agent or exclusive licensee institute or order
or agree to the institution of patent litigation or any other patent
enforcement activity against any entity (including a cross-claim or
counterclaim in a lawsuit) alleging that any of these implementations of WebM
or any code incorporated within any of these implementations of WebM
constitute direct or contributory patent infringement, or inducement of
patent infringement, then any patent rights granted to you under this License
for these implementations of WebM shall terminate as of the date such
litigation is filed.
```

### libyuv

```text
Copyright 2011 The LibYuv Project Authors. All rights reserved.

Redistribution and use in source and binary forms, with or without
modification, are permitted provided that the following conditions are
met:

  * Redistributions of source code must retain the above copyright
    notice, this list of conditions and the following disclaimer.

  * Redistributions in binary form must reproduce the above copyright
    notice, this list of conditions and the following disclaimer in
    the documentation and/or other materials provided with the
    distribution.

  * Neither the name of Google nor the names of its contributors may
    be used to endorse or promote products derived from this software
    without specific prior written permission.

THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND CONTRIBUTORS
"AS IS" AND ANY EXPRESS OR IMPLIED WARRANTIES, INCLUDING, BUT NOT
LIMITED TO, THE IMPLIED WARRANTIES OF MERCHANTABILITY AND FITNESS FOR
A PARTICULAR PURPOSE ARE DISCLAIMED. IN NO EVENT SHALL THE COPYRIGHT
HOLDER OR CONTRIBUTORS BE LIABLE FOR ANY DIRECT, INDIRECT, INCIDENTAL,
SPECIAL, EXEMPLARY, OR CONSEQUENTIAL DAMAGES (INCLUDING, BUT NOT
LIMITED TO, PROCUREMENT OF SUBSTITUTE GOODS OR SERVICES; LOSS OF USE,
DATA, OR PROFITS; OR BUSINESS INTERRUPTION) HOWEVER CAUSED AND ON ANY
THEORY OF LIABILITY, WHETHER IN CONTRACT, STRICT LIABILITY, OR TORT
(INCLUDING NEGLIGENCE OR OTHERWISE) ARISING IN ANY WAY OUT OF THE USE
OF THIS SOFTWARE, EVEN IF ADVISED OF THE POSSIBILITY OF SUCH DAMAGE.
```

### libavif

```text
Copyright 2019 Joe Drago. All rights reserved.

Redistribution and use in source and binary forms, with or without
modification, are permitted provided that the following conditions are met:

1. Redistributions of source code must retain the above copyright notice, this
list of conditions and the following disclaimer.

2. Redistributions in binary form must reproduce the above copyright notice,
this list of conditions and the following disclaimer in the documentation
and/or other materials provided with the distribution.

THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND CONTRIBUTORS "AS IS"
AND ANY EXPRESS OR IMPLIED WARRANTIES, INCLUDING, BUT NOT LIMITED TO, THE
IMPLIED WARRANTIES OF MERCHANTABILITY AND FITNESS FOR A PARTICULAR PURPOSE ARE
DISCLAIMED. IN NO EVENT SHALL THE COPYRIGHT HOLDER OR CONTRIBUTORS BE LIABLE
FOR ANY DIRECT, INDIRECT, INCIDENTAL, SPECIAL, EXEMPLARY, OR CONSEQUENTIAL
DAMAGES (INCLUDING, BUT NOT LIMITED TO, PROCUREMENT OF SUBSTITUTE GOODS OR
SERVICES; LOSS OF USE, DATA, OR PROFITS; OR BUSINESS INTERRUPTION) HOWEVER
CAUSED AND ON ANY THEORY OF LIABILITY, WHETHER IN CONTRACT, STRICT LIABILITY,
OR TORT (INCLUDING NEGLIGENCE OR OTHERWISE) ARISING IN ANY WAY OUT OF THE USE
OF THIS SOFTWARE, EVEN IF ADVISED OF THE POSSIBILITY OF SUCH DAMAGE.
```

### jxl-rs

```text
Copyright (c) the JPEG XL Project Authors.
All rights reserved.

Redistribution and use in source and binary forms, with or without
modification, are permitted provided that the following conditions are met:

1. Redistributions of source code must retain the above copyright notice, this
   list of conditions and the following disclaimer.

2. Redistributions in binary form must reproduce the above copyright notice,
   this list of conditions and the following disclaimer in the documentation
   and/or other materials provided with the distribution.

3. Neither the name of the copyright holder nor the names of its
   contributors may be used to endorse or promote products derived from
   this software without specific prior written permission.

THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND CONTRIBUTORS "AS IS"
AND ANY EXPRESS OR IMPLIED WARRANTIES, INCLUDING, BUT NOT LIMITED TO, THE
IMPLIED WARRANTIES OF MERCHANTABILITY AND FITNESS FOR A PARTICULAR PURPOSE ARE
DISCLAIMED. IN NO EVENT SHALL THE COPYRIGHT HOLDER OR CONTRIBUTORS BE LIABLE
FOR ANY DIRECT, INDIRECT, INCIDENTAL, SPECIAL, EXEMPLARY, OR CONSEQUENTIAL
DAMAGES (INCLUDING, BUT NOT LIMITED TO, PROCUREMENT OF SUBSTITUTE GOODS OR
SERVICES; LOSS OF USE, DATA, OR PROFITS; OR BUSINESS INTERRUPTION) HOWEVER
CAUSED AND ON ANY THEORY OF LIABILITY, WHETHER IN CONTRACT, STRICT LIABILITY,
OR TORT (INCLUDING NEGLIGENCE OR OTHERWISE) ARISING IN ANY WAY OUT OF THE USE
OF THIS SOFTWARE, EVEN IF ADVISED OF THE POSSIBILITY OF SUCH DAMAGE.
```

### image

```text
MIT License

Permission is hereby granted, free of charge, to any
person obtaining a copy of this software and associated
documentation files (the "Software"), to deal in the
Software without restriction, including without
limitation the rights to use, copy, modify, merge,
publish, distribute, sublicense, and/or sell copies of
the Software, and to permit persons to whom the Software
is furnished to do so, subject to the following
conditions:

The above copyright notice and this permission notice
shall be included in all copies or substantial portions
of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF
ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED
TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A
PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT
SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY
CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION
OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR
IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER
DEALINGS IN THE SOFTWARE.
```

### Zstandard

```text
BSD License

For Zstandard software

Copyright (c) Meta Platforms, Inc. and affiliates. All rights reserved.

Redistribution and use in source and binary forms, with or without modification,
are permitted provided that the following conditions are met:

 * Redistributions of source code must retain the above copyright notice, this
   list of conditions and the following disclaimer.

 * Redistributions in binary form must reproduce the above copyright notice,
   this list of conditions and the following disclaimer in the documentation
   and/or other materials provided with the distribution.

 * Neither the name Facebook, nor Meta, nor the names of its contributors may
   be used to endorse or promote products derived from this software without
   specific prior written permission.

THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND CONTRIBUTORS "AS IS" AND
ANY EXPRESS OR IMPLIED WARRANTIES, INCLUDING, BUT NOT LIMITED TO, THE IMPLIED
WARRANTIES OF MERCHANTABILITY AND FITNESS FOR A PARTICULAR PURPOSE ARE
DISCLAIMED. IN NO EVENT SHALL THE COPYRIGHT HOLDER OR CONTRIBUTORS BE LIABLE FOR
ANY DIRECT, INDIRECT, INCIDENTAL, SPECIAL, EXEMPLARY, OR CONSEQUENTIAL DAMAGES
(INCLUDING, BUT NOT LIMITED TO, PROCUREMENT OF SUBSTITUTE GOODS OR SERVICES;
LOSS OF USE, DATA, OR PROFITS; OR BUSINESS INTERRUPTION) HOWEVER CAUSED AND ON
ANY THEORY OF LIABILITY, WHETHER IN CONTRACT, STRICT LIABILITY, OR TORT
(INCLUDING NEGLIGENCE OR OTHERWISE) ARISING IN ANY WAY OUT OF THE USE OF THIS
SOFTWARE, EVEN IF ADVISED OF THE POSSIBILITY OF SUCH DAMAGE.
```

### serde_json_lenient

`LICENSE-MIT` (its `LICENSE-APACHE` is the Apache License 2.0 text given under BoringSSL above):

```text
Permission is hereby granted, free of charge, to any
person obtaining a copy of this software and associated
documentation files (the "Software"), to deal in the
Software without restriction, including without
limitation the rights to use, copy, modify, merge,
publish, distribute, sublicense, and/or sell copies of
the Software, and to permit persons to whom the Software
is furnished to do so, subject to the following
conditions:

The above copyright notice and this permission notice
shall be included in all copies or substantial portions
of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF
ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED
TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A
PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT
SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY
CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION
OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR
IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER
DEALINGS IN THE SOFTWARE.
```

### GNU C Library

`resolv/inet_ntop.c`:

```text
/*
 * Copyright (c) 1996-1999 by Internet Software Consortium.
 *
 * Permission to use, copy, modify, and distribute this software for any
 * purpose with or without fee is hereby granted, provided that the above
 * copyright notice and this permission notice appear in all copies.
 *
 * THE SOFTWARE IS PROVIDED "AS IS" AND INTERNET SOFTWARE CONSORTIUM DISCLAIMS
 * ALL WARRANTIES WITH REGARD TO THIS SOFTWARE INCLUDING ALL IMPLIED WARRANTIES
 * OF MERCHANTABILITY AND FITNESS. IN NO EVENT SHALL INTERNET SOFTWARE
 * CONSORTIUM BE LIABLE FOR ANY SPECIAL, DIRECT, INDIRECT, OR CONSEQUENTIAL
 * DAMAGES OR ANY DAMAGES WHATSOEVER RESULTING FROM LOSS OF USE, DATA OR
 * PROFITS, WHETHER IN AN ACTION OF CONTRACT, NEGLIGENCE OR OTHER TORTIOUS
 * ACTION, ARISING OUT OF OR IN CONNECTION WITH THE USE OR PERFORMANCE OF THIS
 * SOFTWARE.
 */
```

`resolv/inet_pton.c`:

```text
/* Copyright (C) 1996-2024 Free Software Foundation, Inc.
   This file is part of the GNU C Library.

   The GNU C Library is free software; you can redistribute it and/or
   modify it under the terms of the GNU Lesser General Public
   License as published by the Free Software Foundation; either
   version 2.1 of the License, or (at your option) any later version.

   The GNU C Library is distributed in the hope that it will be useful,
   but WITHOUT ANY WARRANTY; without even the implied warranty of
   MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE.  See the GNU
   Lesser General Public License for more details.

   You should have received a copy of the GNU Lesser General Public
   License along with the GNU C Library; if not, see
   <https://www.gnu.org/licenses/>.  */

/*
 * Copyright (c) 1996,1999 by Internet Software Consortium.
 *
 * Permission to use, copy, modify, and distribute this software for any
 * purpose with or without fee is hereby granted, provided that the above
 * copyright notice and this permission notice appear in all copies.
 *
 * THE SOFTWARE IS PROVIDED "AS IS" AND INTERNET SOFTWARE CONSORTIUM DISCLAIMS
 * ALL WARRANTIES WITH REGARD TO THIS SOFTWARE INCLUDING ALL IMPLIED WARRANTIES
 * OF MERCHANTABILITY AND FITNESS. IN NO EVENT SHALL INTERNET SOFTWARE
 * CONSORTIUM BE LIABLE FOR ANY SPECIAL, DIRECT, INDIRECT, OR CONSEQUENTIAL
 * DAMAGES OR ANY DAMAGES WHATSOEVER RESULTING FROM LOSS OF USE, DATA OR
 * PROFITS, WHETHER IN AN ACTION OF CONTRACT, NEGLIGENCE OR OTHER TORTIOUS
 * ACTION, ARISING OUT OF OR IN CONNECTION WITH THE USE OR PERFORMANCE OF THIS
 * SOFTWARE.
 */
```

### Linux man-pages resolv.conf(5)

```text
Copyright 1986, The Regents of the University of California.
Copyright, the authors of the Linux man-pages project

Redistribution and use in source and binary forms are permitted
provided that the above copyright notice and this paragraph are
duplicated in all such forms and that any documentation,
advertising materials, and other materials related to such
distribution and use acknowledge that the software was developed
by the University of California, Berkeley.  The name of the
University may not be used to endorse or promote products derived
from this software without specific prior written permission.
THIS SOFTWARE IS PROVIDED ``AS IS'' AND WITHOUT ANY EXPRESS OR
IMPLIED WARRANTIES, INCLUDING, WITHOUT LIMITATION, THE IMPLIED
WARRANTIES OF MERCHANTABILITY AND FITNESS FOR A PARTICULAR PURPOSE.
```

### IETF RFC 7914

The Salsa20/8 core and the test vectors are Code Components of RFC 7914, "The scrypt Password-Based Key Derivation Function", licensed under the
Simplified BSD License of Section 4.e of the IETF Trust Legal Provisions Relating to IETF Documents. This code was derived from IETF RFC 7914.

```text
Copyright (c) 2016 IETF Trust and the persons identified as authors of the
code. All rights reserved.

Redistribution and use in source and binary forms, with or without
modification, are permitted provided that the following conditions are met:

- Redistributions of source code must retain the above copyright notice, this
  list of conditions and the following disclaimer.
- Redistributions in binary form must reproduce the above copyright notice,
  this list of conditions and the following disclaimer in the documentation
  and/or other materials provided with the distribution.

THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND CONTRIBUTORS "AS IS"
AND ANY EXPRESS OR IMPLIED WARRANTIES, INCLUDING, BUT NOT LIMITED TO, THE
IMPLIED WARRANTIES OF MERCHANTABILITY AND FITNESS FOR A PARTICULAR PURPOSE ARE
DISCLAIMED. IN NO EVENT SHALL THE COPYRIGHT OWNER OR CONTRIBUTORS BE LIABLE
FOR ANY DIRECT, INDIRECT, INCIDENTAL, SPECIAL, EXEMPLARY, OR CONSEQUENTIAL
DAMAGES (INCLUDING, BUT NOT LIMITED TO, PROCUREMENT OF SUBSTITUTE GOODS OR
SERVICES; LOSS OF USE, DATA, OR PROFITS; OR BUSINESS INTERRUPTION) HOWEVER
CAUSED AND ON ANY THEORY OF LIABILITY, WHETHER IN CONTRACT, STRICT LIABILITY,
OR TORT (INCLUDING NEGLIGENCE OR OTHERWISE) ARISING IN ANY WAY OUT OF THE USE
OF THIS SOFTWARE, EVEN IF ADVISED OF THE POSSIBILITY OF SUCH DAMAGE.
```

### IETF RFC 9001

The test vectors are Code Components of RFC 9001, "Using TLS to Secure QUIC", licensed under the Revised BSD
License of Section 4.c of the IETF Trust Legal Provisions Relating to IETF Documents
(https://trustee.ietf.org/license-info), version 5.0, in effect when RFC 9001 was published. This code was
derived from IETF RFC 9001.

```text
Copyright (c) 2021 IETF Trust and the persons identified as authors of the
code. All rights reserved.

Redistribution and use in source and binary forms, with or without
modification, are permitted provided that the following conditions are met:

- Redistributions of source code must retain the above copyright notice, this
  list of conditions and the following disclaimer.
- Redistributions in binary form must reproduce the above copyright notice,
  this list of conditions and the following disclaimer in the documentation
  and/or other materials provided with the distribution.
- Neither the name of Internet Society, IETF or IETF Trust, nor the names of
  specific contributors, may be used to endorse or promote products derived
  from this software without specific prior written permission.

THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND CONTRIBUTORS "AS IS"
AND ANY EXPRESS OR IMPLIED WARRANTIES, INCLUDING, BUT NOT LIMITED TO, THE
IMPLIED WARRANTIES OF MERCHANTABILITY AND FITNESS FOR A PARTICULAR PURPOSE ARE
DISCLAIMED. IN NO EVENT SHALL THE COPYRIGHT OWNER OR CONTRIBUTORS BE LIABLE
FOR ANY DIRECT, INDIRECT, INCIDENTAL, SPECIAL, EXEMPLARY, OR CONSEQUENTIAL
DAMAGES (INCLUDING, BUT NOT LIMITED TO, PROCUREMENT OF SUBSTITUTE GOODS OR
SERVICES; LOSS OF USE, DATA, OR PROFITS; OR BUSINESS INTERRUPTION) HOWEVER
CAUSED AND ON ANY THEORY OF LIABILITY, WHETHER IN CONTRACT, STRICT LIABILITY,
OR TORT (INCLUDING NEGLIGENCE OR OTHERWISE) ARISING IN ANY WAY OUT OF THE USE
OF THIS SOFTWARE, EVEN IF ADVISED OF THE POSSIBILITY OF SUCH DAMAGE.
```

### Unicode

```text
UNICODE LICENSE V3

COPYRIGHT AND PERMISSION NOTICE

Copyright © 1991-2026 Unicode, Inc.

NOTICE TO USER: Carefully read the following legal agreement. BY
DOWNLOADING, INSTALLING, COPYING OR OTHERWISE USING DATA FILES, AND/OR
SOFTWARE, YOU UNEQUIVOCALLY ACCEPT, AND AGREE TO BE BOUND BY, ALL OF THE
TERMS AND CONDITIONS OF THIS AGREEMENT. IF YOU DO NOT AGREE, DO NOT
DOWNLOAD, INSTALL, COPY, DISTRIBUTE OR USE THE DATA FILES OR SOFTWARE.

Permission is hereby granted, free of charge, to any person obtaining a
copy of data files and any associated documentation (the "Data Files") or
software and any associated documentation (the "Software") to deal in the
Data Files or Software without restriction, including without limitation
the rights to use, copy, modify, merge, publish, distribute, and/or sell
copies of the Data Files or Software, and to permit persons to whom the
Data Files or Software are furnished to do so, provided that either (a)
this copyright and permission notice appear with all copies of the Data
Files or Software, or (b) this copyright and permission notice appear in
associated Documentation.

THE DATA FILES AND SOFTWARE ARE PROVIDED "AS IS", WITHOUT WARRANTY OF ANY
KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF
MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT OF
THIRD PARTY RIGHTS.

IN NO EVENT SHALL THE COPYRIGHT HOLDER OR HOLDERS INCLUDED IN THIS NOTICE
BE LIABLE FOR ANY CLAIM, OR ANY SPECIAL INDIRECT OR CONSEQUENTIAL DAMAGES,
OR ANY DAMAGES WHATSOEVER RESULTING FROM LOSS OF USE, DATA OR PROFITS,
WHETHER IN AN ACTION OF CONTRACT, NEGLIGENCE OR OTHER TORTIOUS ACTION,
ARISING OUT OF OR IN CONNECTION WITH THE USE OR PERFORMANCE OF THE DATA
FILES OR SOFTWARE.

Except as contained in this notice, the name of a copyright holder shall
not be used in advertising or otherwise to promote the sale, use or other
dealings in these Data Files or Software without prior written
authorization of the copyright holder.
```

### HarfBuzz

```text
HarfBuzz is licensed under the so-called "Old MIT" license.  Details follow.
For parts of HarfBuzz that are licensed under different licenses see individual
files names COPYING in subdirectories where applicable.

Copyright © 2010-2022  Google, Inc.
Copyright © 2015-2020  Ebrahim Byagowi
Copyright © 2019,2020  Facebook, Inc.
Copyright © 2012,2015  Mozilla Foundation
Copyright © 2011  Codethink Limited
Copyright © 2008,2010  Nokia Corporation and/or its subsidiary(-ies)
Copyright © 2009  Keith Stribley
Copyright © 2011  Martin Hosken and SIL International
Copyright © 2007  Chris Wilson
Copyright © 2005,2006,2020,2021,2022,2023  Behdad Esfahbod
Copyright © 2004,2007,2008,2009,2010,2013,2021,2022,2023  Red Hat, Inc.
Copyright © 1998-2005  David Turner and Werner Lemberg
Copyright © 2016  Igalia S.L.
Copyright © 2022  Matthias Clasen
Copyright © 2018,2021  Khaled Hosny
Copyright © 2018,2019,2020  Adobe, Inc
Copyright © 2013-2015  Alexei Podtelezhnikov

For full copyright notices consult the individual files in the package.


Permission is hereby granted, without written agreement and without
license or royalty fees, to use, copy, modify, and distribute this
software and its documentation for any purpose, provided that the
above copyright notice and the following two paragraphs appear in
all copies of this software.

IN NO EVENT SHALL THE COPYRIGHT HOLDER BE LIABLE TO ANY PARTY FOR
DIRECT, INDIRECT, SPECIAL, INCIDENTAL, OR CONSEQUENTIAL DAMAGES
ARISING OUT OF THE USE OF THIS SOFTWARE AND ITS DOCUMENTATION, EVEN
IF THE COPYRIGHT HOLDER HAS BEEN ADVISED OF THE POSSIBILITY OF SUCH
DAMAGE.

THE COPYRIGHT HOLDER SPECIFICALLY DISCLAIMS ANY WARRANTIES, INCLUDING,
BUT NOT LIMITED TO, THE IMPLIED WARRANTIES OF MERCHANTABILITY AND
FITNESS FOR A PARTICULAR PURPOSE.  THE SOFTWARE PROVIDED HEREUNDER IS
ON AN "AS IS" BASIS, AND THE COPYRIGHT HOLDER HAS NO OBLIGATION TO
PROVIDE MAINTENANCE, SUPPORT, UPDATES, ENHANCEMENTS, OR MODIFICATIONS.
```
