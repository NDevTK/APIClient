//! What the boxes of a page ask for beside its elements: css-images-3 §2.1, the images that styles name, and css-fonts-4 §4.8.1 "Font loading
//! guidelines", the faces that texts are written in. As in Chrome 159 nothing is asked for that no box shows, and all that one does, be it
//! hidden, empty or far below.
//!
//! Residual. Not covered: the images in `image-set()` and `cross-fade()`, `shape-outside`, and what no box is made for, as `::marker` and
//! `::first-letter`. The next diffs build: each with what draws it. Absence shows as: a picture that is not asked for.

use crate::boxes;
use crate::member::thread;
use crate::rendering;
use crate::sheets::Styled;
use crate::{fonts, image, request};
use renderer_heap::{Mem, Value};
use renderer_js::interpret::Interpreter;
use renderer_js::machine::{Next, Step};
use renderer_js::store::Store;
use renderer_js::text;

/// Whether some style of the document may name an image or a face of its own, for which the boxes are made in a frame that nothing else
/// needs them in.
pub fn may_ask(interpreter: &mut Interpreter<'_>, mem: &mut Mem) -> bool {
    let frames = rendering::of(interpreter, mem);
    mem.get(frames).names != 0 || crate::sheets::styled(interpreter, mem).names()
}

/// An element has a `style` attribute with this text.
pub fn said(interpreter: &Interpreter<'_>, mem: &mut Mem, given: Value) {
    let frames = rendering::of(interpreter, mem);
    let store: &Store = interpreter.store;
    if mem.get(frames).names == 0 {
        let given = text::whole(store, mem, given).to_string();
        if given.to_ascii_lowercase().contains("url(") {
            mem.edit(frames).names = 1;
        }
    }
}

/// Asks for all that the boxes show which is not there and was not asked for yet.
pub fn ask(s: &mut Step<'_, '_>, styled: &Styled) -> Result<(), Next> {
    let Some(wants) = styled.boxes.wants() else {
        return Ok(());
    };
    for (address, by_cors) in &wants.images {
        let sheet = styled.rules().names(address);
        let sheet = request::by_number(s.interpreter, s.mem, sheet);
        image::of_style(s.interpreter, s.mem, address, *by_cors, sheet);
    }
    let mut asked = Vec::new();
    let mut waits = false;
    if let Some(mut faces) = thread(s.interpreter).faces.take() {
        for (style, characters) in &wants.texts {
            for c in characters {
                match faces.wants(style, *c) {
                    None => waits = true,
                    Some(Some(face)) if !asked.contains(&face) => asked.push(face),
                    Some(_) => {}
                }
            }
        }
        thread(s.interpreter).faces = Some(faces);
    }
    for face in asked {
        fonts::wanted(s.interpreter, s.mem, face);
    }
    match waits {
        true => Err(Next::Outside),
        false => {
            styled.boxes.has_asked();
            Ok(())
        }
    }
}

/// The frame's part of it: what the page shows is found out where some style may ask for something.
pub fn frame(s: &mut Step<'_, '_>) -> Result<(), Next> {
    if may_ask(s.interpreter, s.mem) {
        boxes::styles_ready(s)?;
        let styled = crate::sheets::styled(s.interpreter, s.mem);
        ask(s, &styled)?;
    }
    Ok(())
}
