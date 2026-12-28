//! What a script says of how a window is to stand: the features that `open()` is given, by HTML §7.2.2.1 "Opening and closing windows", and CSSOM
//! View §4 "Extensions to the Window Interface": `moveTo()`, `moveBy()`, `resizeTo()`, `resizeBy()`. All of it is a wish. What the window came to
//! says who runs the page (`window::resize`); until then a script reads what it asked for, as it does in Chrome 159.
//!
//! Residual. Not covered: a feature that is an unknown, of which the example is read; and several screens, of which the one is taken that the
//! opener is on. The next diff builds: a question for each feature with an unknown part, and the screens beside `visit::Window::screen`. Absence
//! shows as: no path on which a size of the address opens a tab, and a window that a script cannot bring to the second screen.

use crate::member::{Built, does};
use crate::reflect::parse_integer;
use crate::visit::{self, Bounds, Happened, Window};
use crate::{frames, window};
use renderer_heap::Value;
use renderer_js::builtins::Call;

/// How much higher the window of a popup is than its page, which has the address above it: Chrome 159 on Linux.
const HEAD: u32 = 34;
/// The least that the page of a popup measures, and a window that a script moves or resizes.
const LEAST_PAGE: [u32; 2] = [180, 100];
const LEAST: u32 = 100;
/// How far below its opener and beside it a popup stands that has no place of its own.
const BESIDE: i32 = 10;

/// "Tokenize the features argument".
pub struct Features(Vec<(String, String)>);

impl Features {
    pub fn of(all: &str) -> Features {
        let is_space = |c: char| c.is_ascii_whitespace();
        let separates = |c: char| is_space(c) || matches!(c, '=' | ',');
        let mut found: Vec<(String, String)> = Vec::new();
        let mut rest = all.trim_start_matches(separates);
        while !rest.is_empty() {
            let (name, behind) = rest.split_at(rest.find(separates).unwrap_or(rest.len()));
            let behind = behind.trim_start_matches(is_space);
            let (value, behind) = match behind.strip_prefix('=') {
                Some(behind) => {
                    let behind = behind.trim_start_matches(|c| is_space(c) || c == '=');
                    behind.split_at(behind.find(separates).unwrap_or(behind.len()))
                }
                None => ("", behind),
            };
            let name = name.to_ascii_lowercase();
            let name = match &name[..] {
                "screenx" => "left",
                "screeny" => "top",
                "innerwidth" => "width",
                "innerheight" => "height",
                name => name,
            };
            found.retain(|of| of.0 != name);
            found.push((name.to_owned(), value.to_ascii_lowercase()));
            rest = behind.trim_start_matches(separates);
        }
        Features(found)
    }

    /// The feature as a number, by which "parse a boolean feature" goes too.
    fn number(&self, name: &str) -> Option<f64> {
        let (_, value) = self.0.iter().find(|of| of.0 == name)?;
        let units: Vec<u16> = value.encode_utf16().collect();
        Some(match &value[..] {
            "" | "yes" | "true" => 1.0,
            _ => parse_integer(&units).unwrap_or(0.0),
        })
    }

    /// "Check if a window feature is set".
    pub fn has(&self, name: &str) -> bool {
        self.number(name).is_some_and(|of| of != 0.0)
    }

    /// "Check if a popup window is requested". `noopener` and `noreferrer` are none of the features by then.
    pub fn is_popup(&self) -> bool {
        let mut names = self.0.iter().map(|of| &of.0[..]);
        if !names.any(|name| !matches!(name, "noopener" | "noreferrer")) {
            return false;
        }
        if let Some(popup) = self.number("popup") {
            return popup != 0.0;
        }
        let is_whole = (self.has("location") || self.has("toolbar"))
            && ["menubar", "scrollbars", "status"]
                .iter()
                .all(|of| self.has(of))
            && self.number("resizable") != Some(0.0);
        !is_whole
    }

    /// Where the popup is to stand, and how large it is with what is around its page, if one is asked for: CSSOM View §4 "set up browsing
    /// context features", as Chrome 159 has them. The place counts for one with a size alone.
    pub fn popup(&self, opener: &Window) -> Option<Bounds> {
        if !self.is_popup() {
            return None;
        }
        let side = |name| self.number(name).unwrap_or(0.0);
        let page = ["width", "height"].map(side);
        let asked = match page.contains(&0.0) {
            true => Bounds {
                at: opener.bounds.at.map(|at| at.saturating_add(BESIDE)),
                size: [opener.bounds.size[0], opener.bounds.size[1] + HEAD],
            },
            false => {
                let page = [0, 1].map(|axis| (page[axis] as u32).max(LEAST_PAGE[axis]));
                Bounds {
                    at: ["left", "top"].map(|name| side(name) as i32),
                    size: [page[0], page[1].saturating_add(HEAD)],
                }
            }
        };
        Some(asked.on(opener.screen))
    }
}

/// A new popup of these bounds, by the window of its opener.
pub fn stands(opener: Window, bounds: Bounds) -> Window {
    Window {
        view: [bounds.size[0], bounds.size[1].saturating_sub(HEAD)]
            .map(|side| pixels(&opener, side)),
        bounds,
        is_popup: true,
        ..opener
    }
}

/// So many of the screen's own pixels as the page has them.
fn pixels(of: &Window, side: u32) -> u32 {
    (f64::from(side) * of.scale).round() as u32
}

impl Bounds {
    /// The same on a screen: no larger, and not over its edges.
    fn on(self, screen: [u32; 2]) -> Bounds {
        let size = [0, 1].map(|axis| self.size[axis].min(screen[axis].max(1)));
        let most = [0, 1].map(|axis| i32::try_from(screen[axis] - size[axis]).unwrap_or(i32::MAX));
        Bounds {
            at: [0, 1].map(|axis| self.at[axis].clamp(0, most[axis])),
            size,
        }
    }
}

/// The window of the realm that runs is to stand so. One in a frame has none of its own, and that of a tab stays as it is, which a script sees in
/// the task that says what became of it.
fn goes(call: &mut Call<'_, '_>, to: impl FnOnce(Bounds) -> Bounds) {
    let (interpreter, mem) = (&mut *call.interpreter, &mut *call.mem);
    let own = frames::current(interpreter, mem);
    if frames::parent(mem, own) != own {
        return;
    }
    let was = window::sizes(interpreter, mem);
    let to = to(was.bounds);
    let asked = Bounds {
        size: to.size.map(|side| side.max(LEAST)),
        ..to
    };
    let asked = asked.on(was.screen);
    let stood = window::is_asked(interpreter, mem, asked);
    let became = match was.is_popup {
        false => Window {
            bounds: stood,
            ..was
        },
        true => {
            let whole = was.bounds.size.map(|side| pixels(&was, side));
            let around = [0, 1].map(|axis| whole[axis].saturating_sub(was.view[axis]));
            let size = [asked.size[0].max(LEAST_PAGE[0]), asked.size[1]];
            let bounds = Bounds { size, ..asked }.on(was.screen);
            Window {
                view: [0, 1]
                    .map(|axis| pixels(&was, bounds.size[axis]).saturating_sub(around[axis])),
                bounds,
                ..was
            }
        }
    };
    window::resize(interpreter, mem, became);
    if was.is_popup {
        visit::happened(interpreter, mem, || Happened::Places(became.bounds));
    }
}

/// The arguments, which are numbers of 32 bits by now.
fn pair(call: &mut Call<'_, '_>) -> [i32; 2] {
    [0, 1].map(|i| call.number(i) as i32)
}

fn sized(of: Bounds, size: [i64; 2]) -> Bounds {
    let size = size.map(|side| u32::try_from(side.max(0)).unwrap_or(u32::MAX));
    Bounds { size, ..of }
}

pub const WINDOW: &[Built] = &[
    does("moveTo", |call| {
        let at = pair(call);
        goes(call, |was| Bounds { at, ..was });
        Ok(Value::UNDEFINED)
    }),
    does("moveBy", |call| {
        let by = pair(call);
        goes(call, |was| Bounds {
            at: [0, 1].map(|axis| was.at[axis].saturating_add(by[axis])),
            ..was
        });
        Ok(Value::UNDEFINED)
    }),
    does("resizeTo", |call| {
        let size = pair(call).map(i64::from);
        goes(call, |was| sized(was, size));
        Ok(Value::UNDEFINED)
    }),
    does("resizeBy", |call| {
        let by = pair(call).map(i64::from);
        goes(call, |was| {
            sized(was, [0, 1].map(|axis| i64::from(was.size[axis]) + by[axis]))
        });
        Ok(Value::UNDEFINED)
    }),
];

#[cfg(test)]
mod tests {
    use super::*;

    /// By Chrome 159, whose window stands at 10, 10 with 1050 by 1180 on a screen of 1600 by 1200.
    #[test]
    fn a_popup_stands_as_the_features_say() {
        let opener = Window {
            view: [1050, 980],
            bounds: Bounds {
                at: [10, 10],
                size: [1050, 1180],
            },
            screen: [1600, 1200],
            ..Window::default()
        };
        let whole = Some([20, 0, 1050, 1200]);
        let small = |left, top| Some([left, top, 300, 234]);
        for (features, bounds) in [
            ("", None),
            ("width=300,height=200", small(0, 0)),
            ("width=300", whole),
            ("left=50,top=60", whole),
            ("width=0,height=0", whole),
            ("width=50,height=40", Some([0, 0, 180, 134])),
            ("width=-5,height=200", Some([0, 0, 180, 234])),
            ("innerwidth=300,innerheight=210", Some([0, 0, 300, 244])),
            ("width=300.7,height=200.2", small(0, 0)),
            ("width=3e2", whole),
            ("width=abc,height=200", whole),
            ("width=5000,height=4000", Some([0, 0, 1600, 1200])),
            ("left=-100,top=-50,width=300,height=200", small(0, 0)),
            ("left=5000,top=5000,width=300,height=200", small(1300, 966)),
            ("screenx=70,left=20,width=300,height=200", small(20, 0)),
            ("popup", whole),
            ("popup=true", whole),
            ("popup=0,width=300", None),
            ("popup=abc", None),
            ("menubar=yes", whole),
            (
                "toolbar=yes,menubar=yes,scrollbars=yes,resizable=yes,status=yes",
                None,
            ),
            ("location=yes,menubar,scrollbars,status", None),
            ("location=no", whole),
            ("noopener", None),
            ("noopener,noreferrer=1", None),
            ("noopener,foo", whole),
            (" width = 300 , height = 200 ", small(0, 0)),
            ("width==300,height= =200", small(0, 0)),
            ("width:300;height:200", whole),
            ("width 300 height 200", Some([0, 0, 180, 134])),
            ("WIDTH=300,HEIGHT=200", small(0, 0)),
            ("width=,300,height=200", Some([0, 0, 180, 234])),
        ] {
            let found = Features::of(features).popup(&opener);
            let found = found.map(|of| {
                let [width, height] = of.size.map(|side| side as i32);
                [of.at[0], of.at[1], width, height]
            });
            assert_eq!(found, bounds, "{features:?}");
        }
    }
}
