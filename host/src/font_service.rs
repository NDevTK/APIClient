//! The machine's fonts for the renderers, on a thread of its own: listing them reads every font file once, and a font's bytes are
//! millions, which no page and no person waits for on the session's thread. What is asked while the list is made is answered behind it.

use std::path::PathBuf;
use std::sync::mpsc::{Receiver, Sender, channel};

use apiclient_fonts::{FontTable, Refused};
use apiclient_messages::fonts::{File, Font, Question};
use apiclient_net_stack::json_object;
use apiclient_sandbox::pump::Waker;

use crate::solving::PageId;

/// What the renderer of a page asks.
#[derive(Debug)]
pub enum Asked {
    /// By the renderer's number of the question.
    Face(u32, Question),
    Bytes(File),
}

pub enum Answer {
    Face(u32, Result<Option<Font>, Refused>),
    /// None where the file is there no more.
    Bytes(File, Option<Vec<u8>>),
}

pub struct FontService {
    questions: Sender<(PageId, Asked)>,
    answers: Receiver<(PageId, Answer)>,
}

impl FontService {
    /// Lists the fonts, of which it keeps at `kept` what is in each file, and wakes `session` with each answer from then on.
    pub fn start(kept: PathBuf, session: Waker) -> FontService {
        let (questions, asked) = channel();
        let (answered, answers) = channel();
        let thread = std::thread::Builder::new().name("fonts".to_owned());
        let of = move || {
            let mut table = list(&kept);
            for (page, asked) in asked {
                let table = table.as_mut();
                let answer = match asked {
                    Asked::Face(ask, question) => {
                        Answer::Face(ask, table.map_or(Ok(None), |table| table.ask(&question)))
                    }
                    Asked::Bytes(file) => {
                        Answer::Bytes(file, table.and_then(|table| table.file(file)))
                    }
                };
                // The session may have ended.
                if answered.send((page, answer)).is_err() {
                    return;
                }
                session.wake();
            }
        };
        thread.spawn(of).expect("the OS refused the fonts' thread");
        FontService { questions, answers }
    }

    pub fn ask(&self, page: PageId, asked: Asked) {
        let asked = self.questions.send((page, asked));
        asked.expect("the fonts' thread ends behind the session");
    }

    pub fn answers(&self) -> impl Iterator<Item = (PageId, Answer)> + '_ {
        self.answers.try_iter()
    }
}

/// The machine's fonts, or none, with a record that says so.
fn list(kept: &std::path::Path) -> Option<FontTable> {
    match FontTable::of_the_machine(Some(kept)) {
        Ok(table) => {
            let made = &table.made;
            eprintln!(
                "[host] @FONTS {}",
                json_object!("files": made.files, "read": made.read, "skipped": made.skipped,
                             "fonts": made.fonts, "refused": made.refused.clone())
            );
            Some(table)
        }
        Err(why) => {
            eprintln!("[host] @FONTS {}", json_object!("none": why));
            None
        }
    }
}
