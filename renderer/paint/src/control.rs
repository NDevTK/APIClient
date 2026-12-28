//! HTML §15.5 Widgets and css-ui-4 §7.1 `appearance: auto`: what Chrome 159 draws for them itself, NativeThemeBase and ThemePainterDefault.
//!
//! Residual. Not covered: a meter, a colour, a range that goes down, its ticks, and a progress that moves since it does not say how far it
//! is. The next diff builds: the parts of a meter, and the clock of the page's frames. Absence shows as: a meter that is not there.

use crate::border::{Fill, luminance};
use crate::corners::Rounded;
use crate::line::pen;
use crate::style::{Color, color, has};
use raster::list::Shape;
use raster::matrix::Matrix;
use raster::path::{Path, Point, Rect, Rule};
use renderer_css::style::Style;
use renderer_layout::fields::{Drawn, Look, Touch};
use renderer_layout::stacking::is;
use renderer_layout::style::word;
use renderer_svg::figure::by_data;

/// A colour of a scheme for each `Touch`: as it is, under the pointer, pressed, and disabled.
type Colors = [Color; 4];

/// The colours of a scheme, kColorWebNativeControl*.
struct Palette {
    border: Colors,
    accent: Colors,
    ground: Colors,
    button: Colors,
    button_border: Colors,
    track: Colors,
    slider: Colors,
    slider_border: Colors,
    /// What is below one that is disabled.
    lighten: Color,
}

const fn of(argb: u32) -> Color {
    let [alpha, red, green, blue] = argb.to_be_bytes();
    [red, green, blue, alpha]
}

const fn all(argb: [u32; 4]) -> Colors {
    [of(argb[0]), of(argb[1]), of(argb[2]), of(argb[3])]
}

const LIGHT: Palette = Palette {
    border: all([0xFF76_7676, 0xFF4F_4F4F, 0xFF8D_8D8D, 0x4D76_7676]),
    accent: all([0xFF00_75FF, 0xFF00_5CC8, 0xFF37_93FF, 0x4D76_7676]),
    ground: all([0xFFFF_FFFF, 0xFFFF_FFFF, 0xFFFF_FFFF, 0x99FF_FFFF]),
    button: all([0xFFEF_EFEF, 0xFFE5_E5E5, 0xFFF5_F5F5, 0x4DEF_EFEF]),
    button_border: all([0xFF76_7676, 0xFF4F_4F4F, 0xFF8D_8D8D, 0x4D76_7676]),
    track: all([0xFFEF_EFEF, 0xFFE5_E5E5, 0xFFF5_F5F5, 0x4DEF_EFEF]),
    slider: all([0xFF00_75FF, 0xFF00_5CC8, 0xFF37_93FF, 0xFFCB_CBCB]),
    slider_border: all([0x8076_7676, 0x804F_4F4F, 0x808D_8D8D, 0x4D76_7676]),
    lighten: of(0x33A9_A9A9),
};
const DARK: Palette = Palette {
    border: all([0xFF85_8585, 0xFFAC_ACAC, 0xFF6E_6E6E, 0xFF62_6262]),
    accent: all([0xFF99_C8FF, 0xFFD1_E6FF, 0xFF61_A9FF, 0xFF75_7575]),
    ground: all([0xFF3B_3B3B; 4]),
    button: all([0xFF6B_6B6B, 0xFF7B_7B7B, 0xFF61_6161, 0xFF36_3636]),
    button_border: all([0xFF6B_6B6B, 0xFF7B_7B7B, 0xFF61_6161, 0xFF36_3636]),
    track: all([0xFF3B_3B3B, 0xFF3B_3B3B, 0xFF3B_3B3B, 0xFF36_3636]),
    slider: all([0xFF99_C8FF, 0xFFD1_E6FF, 0xFF61_A9FF, 0xFF75_7575]),
    slider_border: all([0xFF85_8585, 0xFFAC_ACAC, 0xFF6E_6E6E, 0xFF62_6262]),
    lighten: of(0xFF3B_3B3B),
};

/// css-ui-4 §6.1 Widget Accent Colors: that of the style, laid on `Canvas` where it can be seen through.
fn accent(style: &Style) -> Option<Color> {
    let own = style.named("accent-color");
    if is(own, "auto") {
        return None;
    }
    let [red, green, blue, alpha] = color(style, "accent-color")?;
    let ground = if style.is_dark { 0x12 } else { 0xFF };
    let part = |part: u8| {
        let sum = u32::from(part) * u32::from(alpha) + ground * (255 - u32::from(alpha));
        ((sum + 127) / 255) as u8
    };
    Some([part(red), part(green), part(blue), 255])
}

/// GetAccentOrControlColorForState: an accent under the pointer or pressed is lighter or darker by so much of HSL's lightness, its hue and
/// its saturation as they are.
fn touched(accent: Color, touch: Touch, is_dark: bool) -> Color {
    const STEP: f32 = 0.11;
    let step = match touch {
        Touch::Pressed => STEP,
        Touch::Hovered => -STEP,
        Touch::None | Touch::Disabled => return accent,
    };
    let [red, green, blue, alpha] = accent;
    let parts = [red, green, blue].map(|part| f32::from(part) / 255.0);
    let [least, most] = [
        parts.iter().copied().fold(1.0, f32::min),
        parts.iter().copied().fold(0.0, f32::max),
    ];
    let old = f32::midpoint(least, most);
    let new = (old + if is_dark { -step } else { step }).clamp(0.0, 1.0);
    // How far the parts may be from the lightness, in the middle the most.
    let reach = |lightness: f32| 1.0 - (2.0 * lightness - 1.0).abs();
    let by = if most > least {
        reach(new) / reach(old)
    } else {
        0.0
    };
    let [red, green, blue] = parts.map(|part| ((new + (part - old) * by) * 255.0).round() as u8);
    [red, green, blue, alpha]
}

/// CalculateColorSchemeForAccentColor: whether it is the dark scheme on whose ground the accent is seen.
fn is_dark_with(accent: Color, is_dark: bool, [light, dark]: [Color; 2]) -> bool {
    // color_utils::kMinimumVisibleContrastRatio.
    const LEAST: f32 = 3.0;
    let own = luminance(accent);
    let on = |ground: Color| {
        let ground = luminance(ground);
        (own.max(ground) + 0.05) / (own.min(ground) + 0.05)
    };
    let [light, dark] = [on(light), on(dark)];
    match is_dark {
        true => dark >= LEAST || dark >= light,
        false => light < LEAST && light < dark,
    }
}

/// LayoutTheme::IsControlStyled: whether the page left the background and the borders as the browser's sheet has them, without which the
/// control is a box of its style.
pub fn is_own(kind: Drawn, style: &Style) -> bool {
    match kind {
        Drawn::Button | Drawn::Progress | Drawn::Calendar | Drawn::Clock => !style.is_styled,
        Drawn::Field | Drawn::Select => !style.is_styled && is(style.named("box-shadow"), "none"),
        Drawn::Checkbox | Drawn::Radio | Drawn::Range => true,
    }
}

/// GetBorderRadiusForPart: how round the corners of a control are that Chrome draws itself, which its focus ring has as well.
pub fn radius(look: Look, style: &Style, area: Rect) -> Option<f32> {
    let is_drawn = is_own(look.kind, style);
    match look.kind {
        Drawn::Radio => Some((area.right - area.left).max(area.bottom - area.top) / 2.0),
        Drawn::Checkbox => Some(round(style)),
        Drawn::Button | Drawn::Field => is_drawn.then_some(round(style)),
        Drawn::Select | Drawn::Range | Drawn::Progress => None,
        Drawn::Calendar | Drawn::Clock => None,
    }
}

/// NativeThemeBase's AdjustBorderWidthByZoom and AdjustBorderRadiusByZoom: how wide a line of a control is and how round its corners are.
fn wide(style: &Style) -> f32 {
    (style.zoom as f32).floor().max(1.0)
}

fn round(style: &Style) -> f32 {
    (2.0 * style.zoom as f32).floor().max(2.0)
}

/// A rectangle so far inside of another one, with round corners.
fn inside(area: Rect, by: f32, radius: f32) -> Rounded {
    let Rect {
        left,
        top,
        right,
        bottom,
    } = area;
    let area = Rect::new(left + by, top + by, right - by, bottom - by);
    Rounded::alike(area, radius)
}

/// What is drawn for the control in its box, and whether that stands for the background and the borders of its style. `inner`: its content
/// box, whose sides may be between pixels.
pub fn shapes(look: Look, style: &Style, [area, inner]: [Rect; 2]) -> (bool, Vec<Fill>) {
    let own = is_own(look.kind, style);
    if let Drawn::Calendar | Drawn::Clock = look.kind {
        return (own, sign(look.kind, style, inner).filter(|_| own).collect());
    }
    let is_disabled = look.touch == Touch::Disabled;
    let accent = accent(style).filter(|_| !is_disabled);
    let grounds = match look.kind {
        Drawn::Range | Drawn::Progress => Some([LIGHT.track[0], DARK.track[0]]),
        _ => look.is_on.then_some([LIGHT.ground[0], DARK.ground[0]]),
    };
    let is_dark = match accent.zip(grounds) {
        Some((accent, grounds)) => is_dark_with(accent, style.is_dark, grounds),
        None => style.is_dark,
    };
    let accent = accent.map(|accent| touched(accent, look.touch, is_dark));
    let palette = if is_dark { DARK } else { LIGHT };
    if let (Drawn::Range | Drawn::Progress, true) = (look.kind, own) {
        return (own, gauge(look, style, [area, inner], (&palette, accent)));
    }
    let zoom = style.zoom as f32;
    // ApplyZoomToRect: a box to check is drawn as if nothing were zoomed, and the whole of it larger.
    let (one, round) = match look.kind {
        Drawn::Checkbox | Drawn::Radio => (zoom, 2.0 * zoom),
        _ => (wide(style), round(style)),
    };
    let mut shapes = Vec::new();
    let pick = |of: Colors| of[look.touch as usize];
    let accent = accent.unwrap_or(pick(palette.accent));
    // The ground and the line around it.
    let mut framed = |area: Rect, [by, radius]: [f32; 2], ground: Colors, edge: Option<Color>| {
        let whole = inside(area, by, radius).shape();
        if is_disabled {
            shapes.push((whole.clone(), palette.lighten));
        }
        shapes.push((whole, pick(ground)));
        if let Some(edge) = edge {
            shapes.push((line(inside(area, 0.5 * one, radius), one), edge));
        }
    };
    match look.kind {
        Drawn::Button | Drawn::Field | Drawn::Select if !own => {}
        Drawn::Range | Drawn::Progress | Drawn::Calendar | Drawn::Clock => {}
        Drawn::Button => {
            let edge = Some(pick(palette.button_border));
            framed(area, [0.5 * one, round], palette.button, edge);
        }
        Drawn::Field | Drawn::Select => {
            // Chrome stretches a small picture of a field, by which the four pixels at its corners alone are left out.
            if is_disabled {
                shapes.push((inside(area, 0.5 * one, round).shape(), palette.lighten));
            }
            shapes.push((inside(area, one, 0.0).shape(), pick(palette.ground)));
            let Rect {
                left,
                top,
                right,
                bottom,
            } = area;
            for side in [
                Rect::new(left + one, top, right - one, top + one),
                Rect::new(right - one, top + one, right, bottom - one),
                Rect::new(left + one, bottom - one, right - one, bottom),
                Rect::new(left, top + one, left + one, bottom - one),
            ] {
                shapes.push((Shape::Rect(side), pick(palette.border)));
            }
        }
        Drawn::Checkbox | Drawn::Radio => {
            // PaintCheckboxRadioCommon: the largest square in the middle.
            let own = |side: f32| (side / zoom).trunc() * zoom;
            let [width, height] = [own(area.right - area.left), own(area.bottom - area.top)];
            let side = width.min(height);
            let [left, top] = [
                area.left + (width - side) / 2.0,
                area.top + (height - side) / 2.0,
            ];
            let square = Rect::new(left, top, left + side, top + side);
            let at = |x: f32, y: f32| Point::new(left + side * x, top + side * y);
            let is_box = look.kind == Drawn::Checkbox;
            let radius = if is_box { round } else { side / 2.0 };
            let edge = if look.is_on {
                accent
            } else {
                pick(palette.border)
            };
            let is_marked = look.is_on || look.is_mixed;
            let edge = (!(is_box && is_marked)).then_some(edge);
            framed(square, [0.2 * one, radius], palette.ground, edge);
            if is_box && is_marked {
                shapes.push((Rounded::alike(square, radius).shape(), accent));
                shapes.push(match look.is_mixed {
                    true => {
                        let [from, to] = [at(2.5 / 13.0, 5.5 / 13.0), at(10.5 / 13.0, 7.5 / 13.0)];
                        let dash = Rounded::alike(Rect::of(from, to), radius);
                        (dash.shape(), pick(palette.ground))
                    }
                    false => {
                        let mut mark = Path::new();
                        mark.move_to(at(0.2, 0.5));
                        mark.line_to(at(0.4, 0.7));
                        mark.line_to(at(0.8, 0.2));
                        (
                            Shape::Line(mark, pen(side * 0.16, true)),
                            pick(palette.ground),
                        )
                    }
                });
            } else if look.is_on {
                let dot = inside(square, side * 0.2, radius);
                shapes.push((dot.shape(), accent));
            }
        }
    }
    if look.kind == Drawn::Select {
        let edge = |name| match own {
            true => one,
            false => {
                let width = style.named(name).number();
                width.map_or(0.0, |(width, _)| width.floor() as f32)
            }
        };
        let [x, y] = [
            match word(style, "direction") {
                "rtl" => area.left + edge("border-left-width") + 7.0 * zoom,
                _ => area.right - edge("border-right-width") - 8.0 * zoom,
            },
            ((area.top + area.bottom) / 2.0).floor(),
        ];
        let mut arrow = Path::new();
        let (half, high) = (4.0 * zoom, 2.0 * zoom);
        arrow.move_to(Point::new(x - half, y - high));
        arrow.line_to(Point::new(x, y + high));
        arrow.line_to(Point::new(x + half, y - high));
        let ink = color(style, "color").unwrap_or([0, 0, 0, 255]);
        shapes.push((Shape::Line(arrow, pen(high, true)), ink));
    }
    let fill = |(shape, color)| Fill {
        clips: Vec::new(),
        shape,
        color,
    };
    (own, shapes.into_iter().map(fill).collect())
}

/// Blink's calendar_icon.svg and time_icon.svg, which its sheet has as the background of the sign: contained in it, at its first corner.
fn sign(kind: Drawn, style: &Style, inner: Rect) -> impl Iterator<Item = Fill> {
    const CALENDAR: [&str; 1] = [
        "M20 3h-1V1h-2v2H7V1H5v2H4c-1.1 0-2 .9-2 2v16c0 1.1.9 2 2 2h16c1.1 0 2-.9 2-2V5c0-1.1-.9-2-2-2zm0 18H4V8h16v13z",
    ];
    const CLOCK: [&str; 2] = [
        "M11.99 2C6.47 2 2 6.48 2 12s4.47 10 9.99 10C17.52 22 22 17.52 22 12S17.52 2 11.99 2zM12 20c-4.42 0-8-3.58-8-8s3.58-8 8-8 8 3.58 8 8-3.58 8-8 8z",
        "M12.5 7H11v6l5.25 3.15.75-1.23-4.5-2.67z",
    ];
    let (paths, sides): (&[&str], [f32; 2]) = match kind {
        Drawn::Clock => (&CLOCK, [14.0; 2]),
        _ => (&CALENDAR, [16.0, 15.0]),
    };
    let whole = |side: f32| (side + 0.5).floor();
    let [left, top] = [inner.left, inner.top].map(whole);
    let room = [whole(inner.right) - left, whole(inner.bottom) - top];
    // As with every image that is contained, the side that is not filled is a whole number of pixels.
    let by = [0, 1].map(|axis: usize| room[axis] / sides[axis]);
    let size = match by[0] < by[1] {
        true => [room[0], (sides[1] * by[0]).round().max(1.0)],
        false => [(sides[0] * by[1]).round().max(1.0), room[1]],
    };
    // Its `viewBox` in the middle of that.
    const VIEW: f32 = 24.0;
    let scale = size[0].min(size[1]) / VIEW;
    let by = size.map(|side| (side - VIEW * scale) / 2.0);
    let place = Matrix {
        a: scale,
        b: 0.0,
        c: 0.0,
        d: scale,
        e: left + by[0],
        f: top + by[1],
    };
    let color = if style.is_dark {
        [255; 4]
    } else {
        [0, 0, 0, 255]
    };
    paths.iter().map(move |data| Fill {
        clips: Vec::new(),
        shape: Shape::Path(by_data(data).mapped(&place), Rule::NonZero),
        color,
    })
}

/// PaintSliderTrack with PaintSliderThumb, and PaintProgressBar.
fn gauge(
    look: Look,
    style: &Style,
    [area, inner]: [Rect; 2],
    (palette, accent): (&Palette, Option<Color>),
) -> Vec<Fill> {
    // kSliderThumbThickness, of which the track has half.
    let (thick, one) = (16.0 * style.zoom as f32, wide(style));
    const ROUND: f32 = 40.0;
    let pick = |of: Colors| of[look.touch as usize];
    let is_range = look.kind == Drawn::Range;
    let is_rtl = has(style, "direction", "rtl");
    let accent = accent.unwrap_or(match is_range {
        true => pick(palette.slider),
        false => pick(palette.accent),
    });
    let Rect {
        left,
        top,
        right,
        bottom,
    } = area;
    let (width, middle) = (right - left, (top + bottom) / 2.0);
    let half = if is_range { thick } else { bottom - top } / 4.0;
    // Where the value ends, or from where to where one goes that does not say how far it is.
    let before = (inner.right - inner.left - thick) * look.share.unwrap_or(0.0);
    let thumb = match is_rtl {
        true => (inner.right - before - thick + 0.5).floor(),
        false => (inner.left + before + 0.5).floor(),
    };
    let [from, to] = match (is_range, look.share) {
        (true, _) if is_rtl => [0.0, right - thumb - half],
        (true, _) => [0.0, thumb + half - left],
        (false, Some(share)) => match (width * share).trunc() {
            0.0 => [0.0; 2],
            long => [0.0, long.max(2.0)],
        },
        (false, None) => [0.0, (width / 5.0).trunc()],
    };
    let [from, to] = match is_rtl {
        true => [right - to, right - from],
        false => [left + from, left + to],
    };
    let beside = if is_range { one } else { 0.0 };
    let edges = [(middle - half).max(top), (middle + half).min(bottom)];
    let track = Rect::new(left + beside, edges[0], right - beside, edges[1]);
    let value = Rect::new(from, edges[0], to, edges[1]);
    let round = |area: Rect| Rounded::alike(area, ROUND).shape();
    let plain = |shape: Shape, color: Color| Fill {
        clips: Vec::new(),
        shape,
        color,
    };
    let mut all = vec![plain(round(track), pick(palette.track))];
    all.push(match look.share {
        None => plain(round(value), accent),
        Some(_) => Fill {
            clips: vec![Shape::Rect(value)],
            shape: round(track),
            color: accent,
        },
    });
    let edge = pick(palette.slider_border);
    all.push(plain(line(inside(track, 0.5 * one, ROUND), one), edge));
    if is_range {
        let top = ((inner.top + inner.bottom - thick + 1.0) / 2.0).floor();
        let thumb = Rect::new(thumb, top, thumb + thick, top + thick);
        all.push(plain(inside(thumb, 0.5 * one, thick / 2.0).shape(), accent));
    }
    all
}

fn line(around: Rounded, wide: f32) -> Shape {
    Shape::Line(around.line(), pen(wide, true))
}
