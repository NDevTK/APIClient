//! What the renderer's table of faces asks of the zone, and the answers, in the terms of each side.

use apiclient_messages::fonts::{File, Font, Generic, Look, Question, Slant};
use apiclient_messages::{Str, ToHost, ToRenderer};
use renderer_faces::{Ask, FaceTable, Font as Own, Look as OwnLook, Question as OwnQuestion};

fn look(of: OwnLook) -> Look {
    Look {
        weight: of.weight.into(),
        width: of.width.into(),
        slant: match of.is_italic {
            true => Slant::Italic,
            false => Slant::Upright,
        },
    }
}

/// None for a name that is longer than any font's.
fn question(of: OwnQuestion) -> Option<Question> {
    Some(match of {
        OwnQuestion::Family(name, own) => Question::Family {
            name: Str::new(name)?,
            look: look(own),
        },
        OwnQuestion::Generic(name, own) => {
            let look = look(own);
            let kind = match name {
                "serif" => Generic::Serif,
                "sans-serif" => Generic::SansSerif,
                "monospace" => Generic::Monospace,
                "cursive" => Generic::Cursive,
                "fantasy" => Generic::Fantasy,
                "math" => Generic::Math,
                "system-ui" => Generic::SystemUi,
                _ => Generic::Standard,
            };
            Question::Generic { kind, look }
        }
        OwnQuestion::Character(c, is_emoji) => Question::Character {
            character: c.into(),
            language: Str::new(if is_emoji { Question::EMOJI } else { "" }).expect("it is short"),
        },
    })
}

/// The messages for what was asked since this was called last.
pub fn asks(table: &mut FaceTable) -> Vec<ToHost> {
    let mut messages = Vec::new();
    for ask in table.asks() {
        match ask {
            Ask::File(file) => messages.push(ToHost::AskFont { file: File(file) }),
            Ask::Question(ask, of) => match question(of) {
                Some(question) => messages.push(ToHost::AskFace { ask, question }),
                None => table.answered(ask, None),
            },
        }
    }
    messages
}

/// Takes an answer of the zone's. Any other message comes back.
pub fn hear(table: &mut FaceTable, message: ToRenderer) -> Option<ToRenderer> {
    match message {
        ToRenderer::Face { ask, font } => {
            let own = |Font { file, instance, .. }| Own {
                file: file.0,
                instance,
            };
            table.answered(ask, font.map(own));
            None
        }
        ToRenderer::FontBytes { file, bytes, last } => {
            table.came(file.0, &bytes, last);
            None
        }
        message => Some(message),
    }
}
