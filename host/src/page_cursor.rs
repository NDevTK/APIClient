//! What a document says the person's pointer looks like over it: the engine's `cursor` notice
//! (core/input/pointer_cursor.c), read as untrusted input.

use std::str::FromStr;
use std::sync::Arc;

use apiclient_window::{Cursor, CursorIcon, CursorImage};
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;

/// The largest cursor image in CSS pixels a side, Chromium's; the engine offers none larger.
const LARGEST: f64 = 128.0;
/// The largest one that may reach out of the area it is a cursor of, where a page could draw over the browser's own
/// surfaces with it.
const LARGEST_ANYWHERE: f64 = 32.0;

/// The cursor a notice states, with the document it is over, named as the instance names it: None for a record that is not
/// its fields. `ratio` is the device pixels a CSS pixel.
pub fn parse(record: &str, ratio: f64) -> Option<(String, Cursor)> {
    let v: serde_json::Value = serde_json::from_str(record).ok()?;
    let document = v.get("document")?.as_str()?.to_owned();
    let keyword = v.get("cursor")?.as_str()?;
    let named = match keyword {
        "none" => Cursor::Hidden,
        k => Cursor::Named(CursorIcon::from_str(k).ok()?),
    };
    let image = v.get("image")?;
    if image.is_null() {
        return Some((document, named));
    }
    let n = |name: &str| u16::try_from(image.get(name)?.as_u64()?).ok();
    let (width, height, hot) = (n("width")?, n("height")?, (n("x")?, n("y")?));
    let rgba = STANDARD.decode(image.get("rgba")?.as_str()?).ok()?;
    let most = (LARGEST * ratio).ceil();
    let whole = usize::from(width) * usize::from(height) * 4;
    let fits = width > 0 && height > 0 && f64::from(width.max(height)) <= most;
    if !fits || hot.0 >= width || hot.1 >= height || rgba.len() != whole {
        return None;
    }
    let image = CursorImage {
        width,
        height,
        hot,
        rgba,
    };
    Some((document, Cursor::Image(Arc::new(image))))
}

/// `cursor` where it may be shown at `at` within an area `width` by `height`, all in window pixels, and the arrow for a large
/// image that would reach out of the area.
pub fn within(cursor: &Cursor, at: (f64, f64), (width, height): (f64, f64), ratio: f64) -> Cursor {
    if let Cursor::Image(i) = cursor
        && f64::from(i.width.max(i.height)) > (LARGEST_ANYWHERE * ratio).ceil()
    {
        let (x, y) = (at.0 - f64::from(i.hot.0), at.1 - f64::from(i.hot.1));
        let ends = (x + f64::from(i.width), y + f64::from(i.height));
        if x < 0.0 || y < 0.0 || ends.0 > width || ends.1 > height {
            return Cursor::Named(CursorIcon::Default);
        }
    }
    cursor.clone()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn image(width: u16, height: u16, hot: (u16, u16)) -> String {
        let rgba = STANDARD.encode(vec![7u8; usize::from(width) * usize::from(height) * 4]);
        let (x, y) = hot;
        serde_json::json!({"document": "", "cursor": "move", "image":
            {"width": width, "height": height, "x": x, "y": y, "rgba": rgba}})
        .to_string()
    }

    #[test]
    fn a_notice_states_a_predefined_cursor_or_an_image() {
        let plain =
            |k: &str| serde_json::json!({"document": "/1", "cursor": k, "image": null}).to_string();
        let icon = Cursor::Named(CursorIcon::NeswResize);
        assert_eq!(
            parse(&plain("nesw-resize"), 1.0),
            Some(("/1".to_owned(), icon))
        );
        assert_eq!(
            parse(&plain("none"), 1.0),
            Some(("/1".to_owned(), Cursor::Hidden))
        );
        let (_, drawn) = parse(&image(24, 20, (5, 7)), 1.0).expect("an image");
        let Cursor::Image(i) = drawn else {
            panic!("{drawn:?}")
        };
        assert_eq!((i.width, i.height, i.hot), (24, 20, (5, 7)));
    }

    #[test]
    fn a_record_that_is_no_cursor_is_refused() {
        for bad in [
            serde_json::json!({"document": "", "cursor": "auto", "image": null}).to_string(),
            serde_json::json!({"document": "", "cursor": "text"}).to_string(),
            image(24, 24, (24, 0)),
            image(129, 24, (0, 0)),
            image(24, 24, (0, 0)).replace("\"width\":24", "\"width\":23"),
        ] {
            assert_eq!(parse(&bad, 1.0), None, "{bad}");
        }
        assert!(parse(&image(129, 24, (0, 0)), 2.0).is_some());
    }

    #[test]
    fn a_large_image_never_reaches_out_of_its_area() {
        let of = |w, h| parse(&image(w, h, (0, 0)), 1.0).expect("an image").1;
        let arrow = Cursor::Named(CursorIcon::Default);
        let area = (200.0, 100.0);
        assert_eq!(within(&of(64, 64), (180.0, 10.0), area, 1.0), arrow);
        assert_eq!(within(&of(64, 64), (100.0, 10.0), area, 1.0), of(64, 64));
        assert_eq!(within(&of(32, 32), (190.0, 90.0), area, 1.0), of(32, 32));
    }
}
