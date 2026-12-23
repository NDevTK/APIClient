//! An OS whose fonts have no backend yet (the crate's residual).

use crate::{Found, Style};

pub enum Machine {}

impl Machine {
    pub fn open() -> Option<Machine> {
        None
    }

    pub fn state(&self, _part: &mut dyn FnMut(&[u8])) {
        match *self {}
    }

    pub fn family(&self, _name: &str, _style: Style) -> Option<Found> {
        match *self {}
    }

    pub fn character(&mut self, _c: u32, _locale: &str) -> Option<Found> {
        match *self {}
    }

    pub fn unique(&self, _name: &str) -> Option<Found> {
        match *self {}
    }
}
