//! Which interface an element is of: HTML §3.2.2 Elements in the DOM, and what the other standards say of theirs.

use crate::name::{QName, Space};
use renderer_base::Text;
use renderer_content::store::{Name, Store};
use renderer_idl::Home;

/// The interface of an HTML element, by its known name.
const BY_TAG: [Home; Name::KNOWN] = {
    const fn mark(tags: &mut [Home; Name::KNOWN], home: Home, names: &[Name]) {
        let mut i = 0;
        while i < names.len() {
            tags[names[i].0 as usize] = home;
            i += 1;
        }
    }
    type N = Name;
    let mut tags = [Home::HTMLUnknownElement; Name::KNOWN];
    // Those without an interface of their own that Chrome 159 makes a plain HTMLElement.
    #[rustfmt::skip]
    mark(&mut tags, Home::HTMLElement, &[
        N::ABBR, N::ACRONYM, N::ADDRESS, N::ARTICLE, N::ASIDE, N::B, N::BASEFONT, N::BDI, N::BDO, N::BIG, N::CENTER,
        N::CITE, N::CODE, N::DD, N::DFN, N::DT, N::EM, N::FIGCAPTION, N::FIGURE, N::FOOTER, N::HEADER, N::HGROUP,
        N::I, N::KBD, N::LAYER, N::MAIN, N::MARK, N::NAV, N::NOBR, N::NOEMBED, N::NOFRAMES, N::NOLAYER, N::NOSCRIPT,
        N::PLAINTEXT, N::RB, N::RP, N::RT, N::RTC, N::RUBY, N::S, N::SAMP, N::SEARCH, N::SECTION, N::SMALL, N::STRIKE,
        N::STRONG, N::SUB, N::SUMMARY, N::SUP, N::TT, N::U, N::VAR, N::WBR,
    ]);
    #[rustfmt::skip]
    let own: &[(Home, &[Name])] = &[
        (Home::HTMLAnchorElement, &[N::A]),
        (Home::HTMLAreaElement, &[N::AREA]),
        (Home::HTMLAudioElement, &[N::AUDIO]),
        (Home::HTMLBaseElement, &[N::BASE]),
        (Home::HTMLQuoteElement, &[N::BLOCKQUOTE, N::Q]),
        (Home::HTMLBodyElement, &[N::BODY]),
        (Home::HTMLBRElement, &[N::BR]),
        (Home::HTMLButtonElement, &[N::BUTTON]),
        (Home::HTMLCanvasElement, &[N::CANVAS]),
        (Home::HTMLTableCaptionElement, &[N::CAPTION]),
        (Home::HTMLTableColElement, &[N::COL, N::COLGROUP]),
        (Home::HTMLDataElement, &[N::DATA]),
        (Home::HTMLDataListElement, &[N::DATALIST]),
        (Home::HTMLModElement, &[N::DEL, N::INS]),
        (Home::HTMLDetailsElement, &[N::DETAILS]),
        (Home::HTMLDialogElement, &[N::DIALOG]),
        (Home::HTMLDirectoryElement, &[N::DIR]),
        (Home::HTMLDivElement, &[N::DIV]),
        (Home::HTMLDListElement, &[N::DL]),
        (Home::HTMLEmbedElement, &[N::EMBED]),
        (Home::HTMLFieldSetElement, &[N::FIELDSET]),
        (Home::HTMLFontElement, &[N::FONT]),
        (Home::HTMLFormElement, &[N::FORM]),
        (Home::HTMLFrameElement, &[N::FRAME]),
        (Home::HTMLFrameSetElement, &[N::FRAMESET]),
        (Home::HTMLHeadingElement, &[N::H1, N::H2, N::H3, N::H4, N::H5, N::H6]),
        (Home::HTMLHeadElement, &[N::HEAD]),
        (Home::HTMLHRElement, &[N::HR]),
        (Home::HTMLHtmlElement, &[N::HTML]),
        (Home::HTMLIFrameElement, &[N::IFRAME]),
        (Home::HTMLImageElement, &[N::IMG]),
        (Home::HTMLInputElement, &[N::INPUT]),
        (Home::HTMLLabelElement, &[N::LABEL]),
        (Home::HTMLLegendElement, &[N::LEGEND]),
        (Home::HTMLLIElement, &[N::LI]),
        (Home::HTMLLinkElement, &[N::LINK]),
        (Home::HTMLPreElement, &[N::LISTING, N::PRE, N::XMP]),
        (Home::HTMLMapElement, &[N::MAP]),
        (Home::HTMLMarqueeElement, &[N::MARQUEE]),
        (Home::HTMLMenuElement, &[N::MENU]),
        (Home::HTMLMetaElement, &[N::META]),
        (Home::HTMLMeterElement, &[N::METER]),
        (Home::HTMLObjectElement, &[N::OBJECT]),
        (Home::HTMLOListElement, &[N::OL]),
        (Home::HTMLOptGroupElement, &[N::OPTGROUP]),
        (Home::HTMLOptionElement, &[N::OPTION]),
        (Home::HTMLOutputElement, &[N::OUTPUT]),
        (Home::HTMLParagraphElement, &[N::P]),
        (Home::HTMLParamElement, &[N::PARAM]),
        (Home::HTMLPictureElement, &[N::PICTURE]),
        (Home::HTMLProgressElement, &[N::PROGRESS]),
        (Home::HTMLScriptElement, &[N::SCRIPT]),
        (Home::HTMLSelectElement, &[N::SELECT]),
        (Home::HTMLSelectedContentElement, &[N::SELECTEDCONTENT]),
        (Home::HTMLSlotElement, &[N::SLOT]),
        (Home::HTMLSourceElement, &[N::SOURCE]),
        (Home::HTMLSpanElement, &[N::SPAN]),
        (Home::HTMLStyleElement, &[N::STYLE]),
        (Home::HTMLTableElement, &[N::TABLE]),
        (Home::HTMLTableSectionElement, &[N::TBODY, N::TFOOT, N::THEAD]),
        (Home::HTMLTableCellElement, &[N::TD, N::TH]),
        (Home::HTMLTemplateElement, &[N::TEMPLATE]),
        (Home::HTMLTextAreaElement, &[N::TEXTAREA]),
        (Home::HTMLTimeElement, &[N::TIME]),
        (Home::HTMLTitleElement, &[N::TITLE]),
        (Home::HTMLTableRowElement, &[N::TR]),
        (Home::HTMLTrackElement, &[N::TRACK]),
        (Home::HTMLUListElement, &[N::UL]),
        (Home::HTMLVideoElement, &[N::VIDEO]),
    ];
    let mut i = 0;
    while i < own.len() {
        mark(&mut tags, own[i].0, own[i].1);
        i += 1;
    }
    tags
};

/// DOM §4.9 "element interface" for the name and namespace of an element.
pub fn element_interface(store: &Store, name: QName) -> Home {
    if name.space() == Space::Other && name.is_in_html(store) {
        return html_interface(store, name.local_name(store));
    }
    match name.space() {
        Space::Html => html_interface(store, name.local()),
        Space::Svg => svg_interface(store, name.local()),
        Space::MathMl => Home::MathMLElement,
        _ => Home::Element,
    }
}

fn html_interface(store: &Store, name: Name) -> Home {
    match BY_TAG.get(name.0 as usize) {
        Some(Home::HTMLUnknownElement) | None if is_custom_name(store, name) => Home::HTMLElement,
        Some(home) => *home,
        None => Home::HTMLUnknownElement,
    }
}

/// SVG 2, filter-effects-1, css-masking-1 and svg-animations-1: the interface of an element by its name.
fn svg_interface(store: &Store, name: Name) -> Home {
    let Text::Latin1(name) = store.text(name) else {
        return Home::SVGElement;
    };
    match &name[..] {
        b"a" => Home::SVGAElement,
        b"animate" => Home::SVGAnimateElement,
        b"animateMotion" => Home::SVGAnimateMotionElement,
        b"animateTransform" => Home::SVGAnimateTransformElement,
        b"circle" => Home::SVGCircleElement,
        b"clipPath" => Home::SVGClipPathElement,
        b"defs" => Home::SVGDefsElement,
        b"desc" => Home::SVGDescElement,
        b"ellipse" => Home::SVGEllipseElement,
        b"feBlend" => Home::SVGFEBlendElement,
        b"feColorMatrix" => Home::SVGFEColorMatrixElement,
        b"feComponentTransfer" => Home::SVGFEComponentTransferElement,
        b"feComposite" => Home::SVGFECompositeElement,
        b"feConvolveMatrix" => Home::SVGFEConvolveMatrixElement,
        b"feDiffuseLighting" => Home::SVGFEDiffuseLightingElement,
        b"feDisplacementMap" => Home::SVGFEDisplacementMapElement,
        b"feDistantLight" => Home::SVGFEDistantLightElement,
        b"feDropShadow" => Home::SVGFEDropShadowElement,
        b"feFlood" => Home::SVGFEFloodElement,
        b"feFuncA" => Home::SVGFEFuncAElement,
        b"feFuncB" => Home::SVGFEFuncBElement,
        b"feFuncG" => Home::SVGFEFuncGElement,
        b"feFuncR" => Home::SVGFEFuncRElement,
        b"feGaussianBlur" => Home::SVGFEGaussianBlurElement,
        b"feImage" => Home::SVGFEImageElement,
        b"feMerge" => Home::SVGFEMergeElement,
        b"feMergeNode" => Home::SVGFEMergeNodeElement,
        b"feMorphology" => Home::SVGFEMorphologyElement,
        b"feOffset" => Home::SVGFEOffsetElement,
        b"fePointLight" => Home::SVGFEPointLightElement,
        b"feSpecularLighting" => Home::SVGFESpecularLightingElement,
        b"feSpotLight" => Home::SVGFESpotLightElement,
        b"feTile" => Home::SVGFETileElement,
        b"feTurbulence" => Home::SVGFETurbulenceElement,
        b"filter" => Home::SVGFilterElement,
        b"foreignObject" => Home::SVGForeignObjectElement,
        b"g" => Home::SVGGElement,
        b"image" => Home::SVGImageElement,
        b"line" => Home::SVGLineElement,
        b"linearGradient" => Home::SVGLinearGradientElement,
        b"marker" => Home::SVGMarkerElement,
        b"mask" => Home::SVGMaskElement,
        b"metadata" => Home::SVGMetadataElement,
        b"mpath" => Home::SVGMPathElement,
        b"path" => Home::SVGPathElement,
        b"pattern" => Home::SVGPatternElement,
        b"polygon" => Home::SVGPolygonElement,
        b"polyline" => Home::SVGPolylineElement,
        b"radialGradient" => Home::SVGRadialGradientElement,
        b"rect" => Home::SVGRectElement,
        b"script" => Home::SVGScriptElement,
        b"set" => Home::SVGSetElement,
        b"stop" => Home::SVGStopElement,
        b"style" => Home::SVGStyleElement,
        b"svg" => Home::SVGSVGElement,
        b"switch" => Home::SVGSwitchElement,
        b"symbol" => Home::SVGSymbolElement,
        b"text" => Home::SVGTextElement,
        b"textPath" => Home::SVGTextPathElement,
        b"title" => Home::SVGTitleElement,
        b"tspan" => Home::SVGTSpanElement,
        b"use" => Home::SVGUseElement,
        b"view" => Home::SVGViewElement,
        _ => Home::SVGElement,
    }
}

/// HTML §4.13.2 "valid custom element name".
pub fn is_custom_name(store: &Store, name: Name) -> bool {
    const TAKEN: [&str; 8] = [
        "annotation-xml",
        "color-profile",
        "font-face",
        "font-face-src",
        "font-face-uri",
        "font-face-format",
        "font-face-name",
        "missing-glyph",
    ];
    let text = store.text(name);
    let first = text.unit(0).unwrap_or(0);
    if !(u16::from(b'a')..=u16::from(b'z')).contains(&first)
        || !text.units().any(|unit| unit == u16::from(b'-'))
    {
        return false;
    }
    let ends = |unit: u16| {
        matches!(unit, 0 | 9 | 10 | 12 | 13 | 0x20 | 0x2F | 0x3E) || (0x41..=0x5A).contains(&unit)
    };
    !text.units().any(ends) && !TAKEN.contains(&text.to_string().as_str())
}
