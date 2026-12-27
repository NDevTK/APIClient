//! HTML §15.5 Widgets and css-ui-4 §7.1 `appearance: auto`: what Chrome 159 draws for them itself, NativeThemeBase and ThemePainterDefault.
//!
//! Residual. Not covered: other looks under the pointer, a meter, a colour, a range that goes down, its ticks, and a progress that moves
//! since it does not say how far it is. The next diff builds: the look by the pointer's state, the parts of a meter, and the clock of the
//! page's frames. Absence shows as: a meter that is not there, and a button that looks the same while it is pressed.

use crate::border::{Fill, luminance};
use crate::corners::Rounded;
use crate::line::pen;
use crate::style::{Color, color, has};
use raster::list::Shape;
use raster::path::{Path, Point, Rect};
use renderer_css::style::Style;
use renderer_layout::fields::{Drawn, Look};
use renderer_layout::stacking::is;
use renderer_layout::style::word;

/// The colours of a scheme, kColorWebNativeControl*, each for one that is enabled and for one that is not.
struct Palette {
    border: [Color; 2],
    accent: [Color; 2],
    ground: [Color; 2],
    button: [Color; 2],
    button_border: [Color; 2],
    track: [Color; 2],
    slider: [Color; 2],
    slider_border: [Color; 2],
    /// What is below one that is not enabled.
    lighten: Color,
}

const fn of(argb: u32) -> Color {
    let [alpha, red, green, blue] = argb.to_be_bytes();
    [red, green, blue, alpha]
}

const LIGHT: Palette = Palette {
    border: [of(0xFF76_7676), of(0x4D76_7676)],
    accent: [of(0xFF00_75FF), of(0x4D76_7676)],
    ground: [of(0xFFFF_FFFF), of(0x99FF_FFFF)],
    button: [of(0xFFEF_EFEF), of(0x4DEF_EFEF)],
    button_border: [of(0xFF76_7676), of(0x4D76_7676)],
    track: [of(0xFFEF_EFEF), of(0x4DEF_EFEF)],
    slider: [of(0xFF00_75FF), of(0xFFCB_CBCB)],
    slider_border: [of(0x8076_7676), of(0x4D76_7676)],
    lighten: of(0x33A9_A9A9),
};
const DARK: Palette = Palette {
    border: [of(0xFF85_8585), of(0xFF62_6262)],
    accent: [of(0xFF99_C8FF), of(0xFF75_7575)],
    ground: [of(0xFF3B_3B3B), of(0xFF3B_3B3B)],
    button: [of(0xFF6B_6B6B), of(0xFF36_3636)],
    button_border: [of(0xFF6B_6B6B), of(0xFF36_3636)],
    track: [of(0xFF3B_3B3B), of(0xFF36_3636)],
    slider: [of(0xFF99_C8FF), of(0xFF75_7575)],
    slider_border: [of(0xFF85_8585), of(0xFF62_6262)],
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
        Drawn::Button | Drawn::Progress => !style.is_styled,
        Drawn::Field | Drawn::Select => !style.is_styled && is(style.named("box-shadow"), "none"),
        Drawn::Checkbox | Drawn::Radio | Drawn::Range => true,
    }
}

/// GetBorderRadiusForPart: how round the corners of a control are that Chrome draws itself, which its focus ring has as well.
pub fn radius(look: Look, style: &Style, area: Rect) -> Option<f32> {
    let is_drawn = is_own(look.kind, style);
    match look.kind {
        Drawn::Radio => Some((area.right - area.left).max(area.bottom - area.top) / 2.0),
        Drawn::Checkbox => Some(2.0),
        Drawn::Button | Drawn::Field => is_drawn.then_some(2.0),
        Drawn::Select | Drawn::Range | Drawn::Progress => None,
    }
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
/// box.
pub fn shapes(look: Look, style: &Style, [area, inner]: [Rect; 2]) -> (bool, Vec<Fill>) {
    let own = is_own(look.kind, style);
    let accent = accent(style).filter(|_| !look.is_disabled);
    let grounds = match look.kind {
        Drawn::Range | Drawn::Progress => Some([LIGHT.track[0], DARK.track[0]]),
        _ => look.is_on.then_some([LIGHT.ground[0], DARK.ground[0]]),
    };
    let is_dark = match accent.zip(grounds) {
        Some((accent, grounds)) => is_dark_with(accent, style.is_dark, grounds),
        None => style.is_dark,
    };
    let palette = if is_dark { DARK } else { LIGHT };
    if let (Drawn::Range | Drawn::Progress, true) = (look.kind, own) {
        return (own, gauge(look, style, [area, inner], (&palette, accent)));
    }
    let mut shapes = Vec::new();
    let pick = |of: [Color; 2]| of[usize::from(look.is_disabled)];
    let accent = accent.unwrap_or(pick(palette.accent));
    // The ground and the line around it.
    let mut framed =
        |area: Rect, [by, radius]: [f32; 2], ground: [Color; 2], edge: Option<Color>| {
            let whole = inside(area, by, radius).shape();
            if look.is_disabled {
                shapes.push((whole.clone(), palette.lighten));
            }
            shapes.push((whole, pick(ground)));
            if let Some(edge) = edge {
                shapes.push((line(inside(area, 0.5, radius)), edge));
            }
        };
    match look.kind {
        Drawn::Button | Drawn::Field | Drawn::Select if !own => {}
        Drawn::Range | Drawn::Progress => {}
        Drawn::Button => {
            let edge = Some(pick(palette.button_border));
            framed(area, [0.5, 2.0], palette.button, edge);
        }
        Drawn::Field | Drawn::Select => {
            // Chrome stretches a small picture of a field, by which the four pixels at its corners alone are left out.
            if look.is_disabled {
                shapes.push((inside(area, 0.5, 2.0).shape(), palette.lighten));
            }
            shapes.push((inside(area, 1.0, 0.0).shape(), pick(palette.ground)));
            let Rect {
                left,
                top,
                right,
                bottom,
            } = area;
            for side in [
                Rect::new(left + 1.0, top, right - 1.0, top + 1.0),
                Rect::new(right - 1.0, top + 1.0, right, bottom - 1.0),
                Rect::new(left + 1.0, bottom - 1.0, right - 1.0, bottom),
                Rect::new(left, top + 1.0, left + 1.0, bottom - 1.0),
            ] {
                shapes.push((Shape::Rect(side), pick(palette.border)));
            }
        }
        Drawn::Checkbox | Drawn::Radio => {
            // PaintCheckboxRadioCommon: the largest square in the middle.
            let [width, height] = [area.right - area.left, area.bottom - area.top];
            let side = width.min(height);
            let [left, top] = [
                area.left + (width - side) / 2.0,
                area.top + (height - side) / 2.0,
            ];
            let square = Rect::new(left, top, left + side, top + side);
            let at = |x: f32, y: f32| Point::new(left + side * x, top + side * y);
            let is_box = look.kind == Drawn::Checkbox;
            let radius = if is_box { 2.0 } else { side / 2.0 };
            let edge = if look.is_on {
                accent
            } else {
                pick(palette.border)
            };
            let is_marked = look.is_on || look.is_mixed;
            let edge = (!(is_box && is_marked)).then_some(edge);
            framed(square, [0.2, radius], palette.ground, edge);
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
            true => 1.0,
            false => {
                let width = style.named(name).number();
                width.map_or(0.0, |(width, _)| width.floor() as f32)
            }
        };
        let [x, y] = [
            match word(style, "direction") {
                "rtl" => area.left + edge("border-left-width") + 7.0,
                _ => area.right - edge("border-right-width") - 8.0,
            },
            ((area.top + area.bottom) / 2.0).floor(),
        ];
        let mut arrow = Path::new();
        arrow.move_to(Point::new(x - 4.0, y - 2.0));
        arrow.line_to(Point::new(x, y + 2.0));
        arrow.line_to(Point::new(x + 4.0, y - 2.0));
        let ink = color(style, "color").unwrap_or([0, 0, 0, 255]);
        shapes.push((Shape::Line(arrow, pen(2.0, true)), ink));
    }
    let fill = |(shape, color)| Fill {
        clips: Vec::new(),
        shape,
        color,
    };
    (own, shapes.into_iter().map(fill).collect())
}

/// PaintSliderTrack with PaintSliderThumb, and PaintProgressBar.
fn gauge(
    look: Look,
    style: &Style,
    [area, inner]: [Rect; 2],
    (palette, accent): (&Palette, Option<Color>),
) -> Vec<Fill> {
    // kSliderThumbThickness, of which the track has half.
    const THUMB: f32 = 16.0;
    const ROUND: f32 = 40.0;
    let pick = |of: [Color; 2]| of[usize::from(look.is_disabled)];
    let is_range = look.kind == Drawn::Range;
    let is_rtl = has(style, "direction", "rtl");
    let accent = accent.unwrap_or(match is_range {
        true => pick(palette.slider),
        false => palette.accent[0],
    });
    let Rect {
        left,
        top,
        right,
        bottom,
    } = area;
    let (width, middle) = (right - left, (top + bottom) / 2.0);
    let half = if is_range { THUMB } else { bottom - top } / 4.0;
    // Where the value ends, or from where to where one goes that does not say how far it is.
    let thumb = ((inner.right - inner.left - THUMB) * look.share.unwrap_or(0.0)).round();
    let [from, to] = match (is_range, look.share) {
        (true, _) => [0.0, inner.left - left + thumb + half],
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
    let beside = if is_range { 1.0 } else { 0.0 };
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
    all.push(plain(line(inside(track, 0.5, ROUND)), edge));
    if is_range {
        let start = match is_rtl {
            true => inner.right - thumb - THUMB,
            false => inner.left + thumb,
        };
        let top = ((inner.top + inner.bottom - THUMB) / 2.0).round();
        let thumb = Rect::new(start, top, start + THUMB, top + THUMB);
        all.push(plain(inside(thumb, 0.5, THUMB / 2.0).shape(), accent));
    }
    all
}

fn line(around: Rounded) -> Shape {
    Shape::Line(around.line(), pen(1.0, true))
}
